import { useEffect, useState } from 'react'
import {
  ApiError,
  depositPrivateFuel,
  withdrawPrivateFuel,
  updatePrivateMembers,
  getPlayerInventory,
  getPlayerPrivates,
  getTerritoryAlerts,
  type InventorySlot,
  type InventoryView,
  type PrivateBlockView,
  type TerritoryAlert,
} from '../lib/api'
import {
  clusterExpansionHint,
  clusterTierChunks,
  findClusterForBlock,
  groupPrivateClusters,
} from '../lib/privateClusters'
import {
  detectFuelCrystal,
  formatFuelTime,
  radiusToChunks,
  crystalsAvailable,
  FUEL_CRYSTAL_TYPES,
  PRIVATE_BLOCK_PRICES,
  type FuelCrystalInfo,
} from '../lib/fuel'
import { isFuelCriticallyLow } from '../lib/parcels'
import { formatCoinsLabel } from '../lib/minigames'
import { invalidateServerData } from '../lib/serverData'
import { playSound } from '../lib/sounds'
import { localizeTerritoryAlert } from '../lib/territoryAlerts'
import { useI18n } from '../lib/useI18n'
import { PROTECTION_CORE_ICON, getFuelTierIcon } from '../lib/customIconSources'
import { formatCoordinates, type MapFocusTarget } from '../lib/mapViews'
import firewallWarningIcon from '../assets/icons/vista-firewall-warning.png'
import firewallOnIcon from '../assets/icons/vista-firewall-on.png'
import firewallOffIcon from '../assets/icons/vista-firewall-off.png'
import marketplaceIcon from '../assets/icons/vista-marketplace.png'
import globeIcon from '../assets/icons/vista-search-globe.png'

interface Props {
  uuid: string
  username: string
  visible: boolean
  onOpenMarketplace?: () => void
  onOpenMapAt?: (target: Omit<MapFocusTarget, 'activation'>) => void
}

interface InventoryCrystal {
  slot: number
  item: NonNullable<InventorySlot>
  info: FuelCrystalInfo
}

export default function PrivatesPage({ uuid, username, visible, onOpenMarketplace, onOpenMapAt }: Props) {
  const { locale, t } = useI18n()
  const [blocks, setBlocks] = useState<PrivateBlockView[] | null>(null)
  const [inventory, setInventory] = useState<InventoryView | null>(null)
  const [alerts, setAlerts] = useState<TerritoryAlert[]>([])
  const [loadError, setLoadError] = useState('')
  const [actionError, setActionError] = useState('')
  const [actionMessage, setActionMessage] = useState('')
  const [submittingSlot, setSubmittingSlot] = useState<number | null>(null)
  const [withdrawingKey, setWithdrawingKey] = useState<string | null>(null)
  const [copiedKey, setCopiedKey] = useState<string | null>(null)
  const [memberInputs, setMemberInputs] = useState<Record<number, string>>({})
  const [memberBusyKey, setMemberBusyKey] = useState<string | null>(null)

  const handleMemberAction = async (blockIndex: number, action: 'add' | 'remove', target: string) => {
    const trimmed = target.trim()
    if (!trimmed) return
    playSound('click')
    setActionError('')
    setActionMessage('')
    const key = `${blockIndex}-${action}-${trimmed.toLowerCase()}`
    setMemberBusyKey(key)
    try {
      const res = await updatePrivateMembers(uuid, blockIndex, action, trimmed)
      setBlocks((prev) =>
        prev
          ? prev.map((b) =>
              b.block_index === blockIndex
                ? { ...b, members: res.members, member_profiles: res.member_profiles }
                : b,
            )
          : prev,
      )
      if (action === 'add') {
        setMemberInputs((prev) => ({ ...prev, [blockIndex]: '' }))
      }
      playSound('done')
      setActionMessage(
        action === 'add'
          ? t('privates.okMemberAdd', { index: blockIndex })
          : t('privates.okMemberRemove', { index: blockIndex }),
      )
    } catch (err) {
      const status = err instanceof ApiError ? err.status : 0
      setActionError(
        status === 404
          ? t('privates.errMember404', { name: trimmed })
          : status === 422
            ? t('privates.errMember422', { index: blockIndex })
            : status === 400
              ? t('privates.errMember400')
              : t('privates.errMemberGeneric'),
      )
    } finally {
      setMemberBusyKey(null)
    }
  }

  const handleCopyCoords = async (key: string, x: number, y: number, z: number) => {
    playSound('click')
    try {
      await navigator.clipboard.writeText(formatCoordinates(x, y, z))
      setCopiedKey(key)
      window.setTimeout(() => {
        setCopiedKey((cur) => (cur === key ? null : cur))
      }, 1800)
    } catch {
      /* clipboard unsupported */
    }
  }

  const refreshData = async () => {
    try {
      const [privates, inv, al] = await Promise.all([
        getPlayerPrivates(uuid),
        getPlayerInventory(uuid),
        getTerritoryAlerts().catch(() => []),
      ])
      setBlocks(privates)
      setInventory(inv)
      setAlerts(al.filter((a) => a.uuid === uuid))
      setLoadError('')
    } catch {
      setLoadError(t('privates.errLoad'))
    }
  }

  useEffect(() => {
    if (!visible) return
    let active = true
    const load = async () => {
      try {
        const [privates, inv, al] = await Promise.all([
          getPlayerPrivates(uuid),
          getPlayerInventory(uuid),
          getTerritoryAlerts().catch(() => []),
        ])
        if (active) {
          setBlocks(privates)
          setInventory(inv)
          setAlerts(al.filter((a) => a.uuid === uuid))
          setLoadError('')
        }
      } catch {
        if (active) setLoadError(t('privates.errLoad'))
      }
    }
    void load()
    const timer = window.setInterval(() => {
      if (document.visibilityState === 'visible') void load()
    }, 5000)
    return () => {
      active = false
      window.clearInterval(timer)
    }
  }, [uuid, visible, t])

  const hasPendingSync = inventory?.deletion?.status === 'pending' || inventory?.marketplace?.status === 'pending'
  const syncBusy = hasPendingSync || submittingSlot !== null || withdrawingKey !== null

  // Extract all fuel crystals currently present in the player's inventory
  const fuelCrystals: InventoryCrystal[] = []
  if (inventory?.slots) {
    for (let i = 0; i < 36; i++) {
      const it = inventory.slots[i]
      if (it) {
        const info = detectFuelCrystal(it)
        if (info) {
          fuelCrystals.push({ slot: i, item: it, info })
        }
      }
    }
  }

  const handleDeposit = async (blockIndex: number, slotIndex: number, crystalName: string, hours: number) => {
    if (syncBusy) return
    setSubmittingSlot(slotIndex)
    setActionError('')
    setActionMessage('')
    try {
      const result = await depositPrivateFuel(uuid, blockIndex, slotIndex)
      playSound('done')
      invalidateServerData('stats')
      if (result.status === 'pending') {
        setActionMessage(
          t('privates.okDepositPending', { crystal: crystalName, hours, index: blockIndex }),
        )
        window.setTimeout(() => { void refreshData() }, 2500)
      } else {
        setActionMessage(
          t('privates.okDepositDone', {
            crystal: crystalName,
            index: blockIndex,
            hours,
            added: Math.round(result.added_seconds / 3600),
            size: result.size,
          }),
        )
      }
      await refreshData()
    } catch (err) {
      playSound('click')
      if (err instanceof ApiError && err.status === 409) {
        setActionError(t('privates.errDeposit409'))
      } else if (err instanceof ApiError && err.status === 400) {
        setActionError(t('privates.errDeposit400'))
      } else {
        setActionError(t('privates.errDepositGeneric'))
      }
      await refreshData()
    } finally {
      setSubmittingSlot(null)
    }
  }

  const handleWithdraw = async (blockIndex: number, tier: number, crystalName: string, hours: number) => {
    const key = `${blockIndex}-${tier}`
    if (syncBusy) return
    setWithdrawingKey(key)
    setActionError('')
    setActionMessage('')
    try {
      await withdrawPrivateFuel(uuid, blockIndex, tier, 1)
      playSound('done')
      invalidateServerData('stats')
      setActionMessage(t('privates.okWithdraw', { crystal: crystalName, hours }))
      await refreshData()
    } catch (err) {
      playSound('click')
      if (err instanceof ApiError && err.status === 409) {
        setActionError(t('privates.errWithdraw409'))
      } else if (err instanceof ApiError && err.status === 400) {
        setActionError(t('privates.errWithdraw400', { tier }))
      } else {
        setActionError(t('privates.errWithdrawGeneric'))
      }
    } finally {
      setWithdrawingKey(null)
    }
  }

  if (loadError) {
    return (
      <div className="note" data-tone="error" role="alert">
        <p>{loadError}</p>
        <button className="btn" onClick={() => void refreshData()}>{t('privates.retry')}</button>
      </div>
    )
  }

  if (blocks === null || inventory === null) {
    return <p className="loading">{t('privates.loading')}</p>
  }

  const ownedMap = new Map<number, PrivateBlockView>()
  for (const b of blocks) {
    ownedMap.set(b.block_index, b)
  }
  const clusters = groupPrivateClusters(blocks)

  return (
    <div className="privates-page" style={{ display: 'grid', gap: '20px', paddingBottom: '24px' }}>
      <header className="privates-header" style={{ display: 'flex', flexWrap: 'wrap', justifyContent: 'space-between', alignItems: 'center', gap: '12px' }}>
        <div>
          <h2 style={{ fontSize: '18px', fontWeight: 700, margin: '0 0 4px', display: 'flex', alignItems: 'center', gap: '8px' }}>
            <img src={firewallOnIcon} alt="" style={{ width: '24px', height: '24px', objectFit: 'contain' }} />
            {t('privates.title')}
          </h2>
          <p style={{ margin: 0, color: 'var(--muted)', fontSize: '13px' }}>
            {t('privates.subtitle', { username })}
          </p>
        </div>
        <div style={{ padding: '6px 14px', background: 'var(--content-glass)', border: '1px solid var(--line)', borderRadius: '20px', fontWeight: 600, fontSize: '13px' }}>
          {t('privates.ownedBadge', { count: blocks.length })}
        </div>
      </header>

      {alerts.length > 0 && (
        <section className="territory-alerts-panel" style={{ background: 'rgba(239, 68, 68, 0.1)', border: '1px solid rgba(239, 68, 68, 0.4)', borderRadius: '8px', padding: '14px 16px', display: 'grid', gap: '10px' }}>
          <h3 style={{ margin: 0, fontSize: '14px', fontWeight: 700, color: '#ef4444', display: 'flex', alignItems: 'center', gap: '8px' }}>
            <img src={firewallWarningIcon} alt="" style={{ width: '20px', height: '20px' }} />
            {t('privates.alertsTitle', { count: alerts.length })}
          </h3>
          <ul style={{ listStyle: 'none', margin: 0, padding: 0, display: 'grid', gap: '8px' }}>
            {alerts.map((al) => {
              const localAlert = localizeTerritoryAlert(al, locale)
              return (
              <li key={al.id} style={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', justifyContent: 'space-between', gap: '10px', fontSize: '13px', background: 'rgba(0, 0, 0, 0.2)', padding: '8px 12px', borderRadius: '6px' }}>
                <div>
                  <strong>{localAlert.title}:</strong> {localAlert.message}
                </div>
                <div style={{ display: 'flex', alignItems: 'center', gap: '6px', flexWrap: 'wrap' }}>
                  {al.fuel_seconds !== undefined && isFuelCriticallyLow(al.fuel_seconds) && (
                    <span style={{ background: '#ef4444', color: '#fff', fontSize: '11px', fontWeight: 700, padding: '2px 8px', borderRadius: '4px', whiteSpace: 'nowrap' }}>
                      {t('privates.lowFuelBadge')}
                    </span>
                  )}
                  {al.x !== undefined && al.z !== undefined && (
                    <>
                      <button
                        type="button"
                        className="btn btn-quiet"
                        onClick={() => { void handleCopyCoords(`alert-${al.id}`, al.x!, al.y ?? 70, al.z!) }}
                        style={{ fontSize: '11px', padding: '2px 8px' }}
                      >
                        {copiedKey === `alert-${al.id}` ? t('privates.copiedCoords') : t('privates.copyCoords')}
                      </button>
                      {onOpenMapAt && (
                        <button
                          type="button"
                          className="btn btn-secondary"
                          onClick={() => {
                            playSound('click')
                            onOpenMapAt({ world: al.world, x: al.x!, y: al.y ?? 70, z: al.z!, label: localAlert.title })
                          }}
                          style={{ display: 'inline-flex', alignItems: 'center', gap: '4px', fontSize: '11px', padding: '2px 8px' }}
                        >
                          <img src={globeIcon} alt="" style={{ width: '13px', height: '13px', objectFit: 'contain' }} />
                          <span>{t('privates.mapShortBtn')}</span>
                        </button>
                      )}
                    </>
                  )}
                </div>
              </li>
              )
            })}
          </ul>
        </section>
      )}

      {hasPendingSync && (
        <div className="note" role="status" style={{ margin: 0 }}>
          <p>{t('privates.syncingBanner')}</p>
        </div>
      )}

      {actionMessage && (
        <div className="note" data-tone="success" role="status" style={{ margin: 0 }}>
          <p>{actionMessage}</p>
        </div>
      )}

      {actionError && (
        <div className="note" data-tone="error" role="alert" style={{ margin: 0 }}>
          <p>{actionError}</p>
        </div>
      )}

      {/* Fuel Inventory Section */}
      <section className="fuel-inventory-panel" style={{ background: 'var(--content-glass)', border: '1px solid var(--line)', borderRadius: '8px', padding: '16px', display: 'grid', gap: '12px' }}>
        <div style={{ display: 'flex', flexWrap: 'wrap', justifyContent: 'space-between', alignItems: 'center', gap: '8px' }}>
          <h3 style={{ margin: 0, fontSize: '15px', fontWeight: 600, display: 'flex', alignItems: 'center', gap: '6px' }}>
            <span>{t('privates.crystalsHeading')}</span>
            <span style={{ fontSize: '12px', fontWeight: 400, color: 'var(--muted)' }}>
              {t('privates.crystalsInInv', { count: fuelCrystals.reduce((sum, c) => sum + (c.item.amount || 1), 0) })}
            </span>
          </h3>
          {onOpenMarketplace && (
            <button className="btn btn-quiet" onClick={onOpenMarketplace} style={{ display: 'flex', alignItems: 'center', gap: '6px' }}>
              <img src={marketplaceIcon} alt="" style={{ width: '16px', height: '16px', objectFit: 'contain' }} />
              <span>{t('privates.marketplaceBtn')}</span>
            </button>
          )}
        </div>

        {fuelCrystals.length === 0 ? (
          <div className="aero-card" style={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', gap: '14px', padding: '14px' }}>
            <img src={firewallWarningIcon} alt="" style={{ width: '36px', height: '36px', flexShrink: 0, objectFit: 'contain' }} />
            <div style={{ flex: '1 1 240px' }}>
              <p style={{ margin: '0 0 4px', fontWeight: 600, fontSize: '13px' }}>{t('privates.noCrystalsTitle')}</p>
              <p style={{ margin: 0, fontSize: 12 }} className="muted">
                {t('privates.noCrystalsBody')}
              </p>
            </div>
            {onOpenMarketplace && (
              <button className="btn btn-secondary" onClick={onOpenMarketplace} style={{ flexShrink: 0 }}>
                {t('privates.buyFuelBtn')}
              </button>
            )}
          </div>
        ) : (
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(200px, 1fr))', gap: '10px' }}>
            {fuelCrystals.map(({ slot, item, info }) => (
              <div key={slot} className="aero-card" style={{ display: 'flex', alignItems: 'center', gap: '10px', padding: '8px 12px' }}>
                <img src={getFuelTierIcon(info.tier)} alt="" style={{ width: '28px', height: '28px', objectFit: 'contain', imageRendering: 'pixelated' }} />
                <div style={{ minWidth: 0, flex: 1 }}>
                  <div style={{ fontWeight: 600, fontSize: '13px', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                    {t(`privates.crystal.${info.tier}`)} <span className="muted" style={{ fontSize: '12px' }}>×{item.amount || 1}</span>
                  </div>
                  <div className="muted" style={{ fontSize: '11px' }}>
                    {t('privates.crystalTierSummary', {
                      tier: info.tier,
                      hours: info.hours,
                      footprint: t(`privates.footprint.${info.tier}`),
                    })}
                  </div>
                </div>
              </div>
            ))}
          </div>
        )}
      </section>

      {/* Multi-Core Clusters Overview */}
      {clusters.length > 0 && (
        <section
          className="aero-card"
          aria-label={t('privates.clustersAria')}
          style={{ padding: '14px 16px', display: 'grid', gap: '10px' }}
        >
          <div style={{ display: 'flex', flexWrap: 'wrap', justifyContent: 'space-between', alignItems: 'center', gap: '8px' }}>
            <strong style={{ fontSize: '14px' }}>
              {t('privates.clustersTitle', { count: clusters.length })}
            </strong>
            <span className="muted" style={{ fontSize: '12px' }}>
              {t('privates.clustersHint')}
            </span>
          </div>
          <div style={{ display: 'grid', gap: '8px' }}>
            {clusters.map((c) => (
              <div
                key={`${c.world}-${c.primaryIndex}`}
                style={{
                  display: 'flex',
                  flexWrap: 'wrap',
                  justifyContent: 'space-between',
                  alignItems: 'center',
                  gap: '8px',
                  padding: '8px 10px',
                  borderRadius: '6px',
                  background: 'var(--surface-soft)',
                  border: '1px solid var(--line)',
                  fontSize: '12px',
                }}
              >
                <div>
                  <strong>
                    {c.coreIndices.length > 1
                      ? t('privates.clusterMergedTitle', { indices: c.coreIndices.join(' + №') })
                      : t('privates.clusterStandaloneTitle', { index: c.primaryIndex })}
                  </strong>{' '}
                  <span className="muted">
                    {t('privates.clusterGeoMeta', {
                      world: c.world,
                      chunks: radiusToChunks(c.maxRadius),
                      size: c.maxSize,
                    })}
                  </span>
                  <div className="muted" style={{ fontSize: '11px', marginTop: '2px' }}>
                    {clusterExpansionHint(c.coreIndices.length, locale)}
                  </div>
                </div>
                <span className="aero-badge" data-tone={c.totalFuelSeconds > 0 ? 'ok' : 'danger'}>
                  {t('privates.sharedFuelBadge', {
                    time: c.totalFuelSeconds > 0 ? formatFuelTime(c.totalFuelSeconds, locale) : t('privates.dormantTimer'),
                  })}
                </span>
              </div>
            ))}
          </div>
        </section>
      )}

      {/* Private Blocks Slots 1, 2, 3 */}
      <section className="private-blocks-grid" style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(min(100%, 300px), 1fr))', gap: '16px' }}>
        {[1, 2, 3].map((index) => {
          const block = ownedMap.get(index)
          if (block) {
            const isPlaced = block.placed
            const cluster = findClusterForBlock(clusters, index)
            const isSecondaryInCluster =
              isPlaced && cluster !== undefined && cluster.coreIndices.length > 1 && cluster.primaryIndex !== index
            const effectiveFuel = block.effective_fuel_seconds ?? (cluster ? cluster.totalFuelSeconds : block.fuel_seconds)
            const effectiveRadius = block.effective_radius ?? (cluster ? cluster.maxRadius : block.radius)
            const effectiveSize = block.effective_size ?? (cluster ? cluster.maxSize : block.size)
            const isActive = isPlaced && effectiveFuel > 0
            return (
              <article
                key={index}
                className="aero-card"
                style={{
                  padding: '16px',
                  display: 'flex',
                  flexDirection: 'column',
                  gap: '14px',
                }}
              >
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', borderBottom: '1px solid var(--line)', paddingBottom: '10px' }}>
                  <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
                    <img
                      src={PROTECTION_CORE_ICON}
                      alt=""
                      style={{ width: '24px', height: '24px', objectFit: 'contain', imageRendering: 'pixelated' }}
                    />
                    <strong style={{ fontSize: '15px' }}>{t('privates.coreTitle', { index })}</strong>
                    <img
                      src={isActive ? firewallOnIcon : firewallOffIcon}
                      alt={isActive ? t('privates.shieldActiveTitle') : t('privates.shieldInactiveTitle')}
                      title={isActive ? t('privates.shieldActiveTitle') : t('privates.shieldInactiveTitle')}
                      style={{ width: '16px', height: '16px', objectFit: 'contain', opacity: 0.9 }}
                    />
                  </div>
                  <span
                    className="aero-badge"
                    data-tone={isActive ? 'ok' : isPlaced ? 'danger' : undefined}
                  >
                    {isActive
                      ? isSecondaryInCluster
                        ? t('privates.statusActiveLinked')
                        : t('privates.statusActive')
                      : isPlaced
                        ? t('privates.statusDormant')
                        : t('privates.statusNotPlaced')}
                  </span>
                </div>

                <dl style={{ margin: 0, display: 'grid', gridTemplateColumns: 'auto 1fr', gap: '8px 12px', fontSize: '13px' }}>
                  <dt style={{ color: 'var(--muted)' }}>{t('privates.footprintLabel')}</dt>
                  <dd style={{ margin: 0, fontWeight: 600 }}>
                    {t('privates.footprintValue', { chunks: radiusToChunks(effectiveRadius), size: effectiveSize })}{' '}
                    <span style={{ fontWeight: 400, color: 'var(--muted)' }}>{t('privates.fullWorldHeight')}</span>
                  </dd>

                  <dt style={{ color: 'var(--muted)' }}>{t('privates.locationLabel')}</dt>
                  <dd style={{ margin: 0, wordBreak: 'break-all', display: 'grid', gap: '6px' }}>
                    <span>{isPlaced ? `${block.world} (${block.x}, ${block.y}, ${block.z})` : t('privates.inInventoryLocation')}</span>
                    {isPlaced && (
                      <div style={{ display: 'flex', flexWrap: 'wrap', gap: '6px' }}>
                        <button
                          type="button"
                          className="btn btn-quiet"
                          onClick={() => { void handleCopyCoords(`core-${index}`, block.x, block.y, block.z) }}
                          style={{ fontSize: '11px', padding: '2px 8px' }}
                        >
                          {copiedKey === `core-${index}` ? t('privates.copiedCoords') : t('privates.copyCoords')}
                        </button>
                        {onOpenMapAt && (
                          <button
                            type="button"
                            className="btn btn-secondary"
                            onClick={() => {
                              playSound('click')
                              onOpenMapAt({
                                world: block.world,
                                x: block.x,
                                y: block.y,
                                z: block.z,
                                label: t('privates.coreTitle', { index }),
                              })
                            }}
                            style={{ display: 'inline-flex', alignItems: 'center', gap: '5px', fontSize: '11px', padding: '2px 8px' }}
                          >
                            <img src={globeIcon} alt="" style={{ width: '13px', height: '13px', objectFit: 'contain' }} />
                            <span>{t('privates.showOnMap')}</span>
                          </button>
                        )}
                      </div>
                    )}
                  </dd>

                  <dt style={{ color: 'var(--muted)' }}>{t('privates.membersLabel')}</dt>
                  <dd style={{ margin: 0, display: 'grid', gap: '8px' }}>
                    {(() => {
                      const profiles =
                        block.member_profiles && block.member_profiles.length > 0
                          ? block.member_profiles
                          : (Array.isArray(block.members) ? block.members : []).map((u) => ({ uuid: u, username: u }))
                      return (
                        <>
                          {profiles.length > 0 ? (
                            <div style={{ display: 'flex', flexWrap: 'wrap', gap: '6px' }}>
                              {profiles.map((m) => (
                                <span
                                  key={m.uuid}
                                  className="aero-badge"
                                  style={{ display: 'inline-flex', alignItems: 'center', gap: '5px', fontSize: '11px' }}
                                >
                                  <span>{m.username}</span>
                                  <button
                                    type="button"
                                    aria-label={t('privates.removeMemberAria', { name: m.username })}
                                    disabled={memberBusyKey !== null}
                                    onClick={() => { void handleMemberAction(index, 'remove', m.uuid) }}
                                    style={{
                                      background: 'none',
                                      border: 0,
                                      padding: '0 2px',
                                      color: 'inherit',
                                      cursor: 'pointer',
                                      fontWeight: 700,
                                      lineHeight: 1,
                                    }}
                                  >
                                    ×
                                  </button>
                                </span>
                              ))}
                            </div>
                          ) : (
                            <span style={{ color: 'var(--muted)' }}>{t('privates.membersNone')}</span>
                          )}
                          <form
                            onSubmit={(e) => {
                              e.preventDefault()
                              void handleMemberAction(index, 'add', memberInputs[index] ?? '')
                            }}
                            style={{ display: 'flex', gap: '6px', flexWrap: 'wrap' }}
                          >
                            <input
                              type="text"
                              placeholder={t('privates.addMemberPlaceholder')}
                              maxLength={32}
                              value={memberInputs[index] ?? ''}
                              onChange={(e) => setMemberInputs((prev) => ({ ...prev, [index]: e.target.value }))}
                              disabled={memberBusyKey !== null}
                              style={{ flex: '1 1 140px', minHeight: '28px', padding: '3px 8px', fontSize: '12px' }}
                            />
                            <button
                              type="submit"
                              className="btn btn-secondary"
                              disabled={memberBusyKey !== null || !(memberInputs[index] ?? '').trim()}
                              style={{ fontSize: '11px', padding: '3px 10px' }}
                            >
                              {memberBusyKey === `${index}-add-${(memberInputs[index] ?? '').trim().toLowerCase()}` ? t('privates.addingMemberBtn') : t('privates.addMemberBtn')}
                            </button>
                          </form>
                        </>
                      )
                    })()}
                  </dd>

                  {isPlaced && (
                    <>
                      <dt style={{ color: 'var(--muted)' }}>{t('privates.fastTravelLabel')}</dt>
                      <dd style={{ margin: 0 }}>
                        {isActive ? (
                          <div style={{ display: 'inline-flex', alignItems: 'center', gap: '6px', flexWrap: 'wrap', fontSize: '12px' }}>
                            <code style={{ fontWeight: 600, color: 'var(--link)', background: 'var(--surface-soft)', padding: '2px 6px', borderRadius: '4px', border: '1px solid var(--line)' }}>/ps tp {block.block_index}</code>
                            <span className="muted">{t('privates.orWord')}</span>
                            <code style={{ fontWeight: 600, color: 'var(--link)', background: 'var(--surface-soft)', padding: '2px 6px', borderRadius: '4px', border: '1px solid var(--line)' }}>/home {block.block_index}</code>
                            <span className="muted" style={{ fontSize: '11px' }}>{t('privates.fastTravelCost')}</span>
                          </div>
                        ) : (
                          <span style={{ fontSize: '12px', color: 'var(--danger)' }}>
                            {t('privates.fastTravelDisabled')}
                          </span>
                        )}
                      </dd>
                    </>
                  )}
                </dl>

                {/* Fuel Queue Breakdown */}
                {isPlaced && isSecondaryInCluster && cluster && (
                  <div style={{ background: 'var(--content-glass)', border: '1px solid var(--line)', borderRadius: '6px', padding: '10px', display: 'grid', gap: '6px', fontSize: '12px' }}>
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', fontWeight: 600, color: 'var(--text)' }}>
                      <span>{t('privates.clusterSharedPrimary', { index: cluster.primaryIndex })}</span>
                      <span style={{ color: isActive ? 'var(--success)' : 'var(--danger)' }}>{formatFuelTime(effectiveFuel, locale)}</span>
                    </div>
                    <span className="muted" style={{ fontSize: '11px' }}>
                      {t('privates.clusterSecondaryHint', { index: cluster.primaryIndex })}
                    </span>
                  </div>
                )}

                {isPlaced && !isSecondaryInCluster && (
                  <div style={{ background: 'var(--content-glass)', border: '1px solid var(--line)', borderRadius: '6px', padding: '10px', display: 'grid', gap: '8px', fontSize: '12px' }}>
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', fontWeight: 600, color: 'var(--text)' }}>
                      <span>{t('privates.fuelQueueLabel')}</span>
                      <span style={{ color: isActive ? 'var(--success)' : 'var(--danger)' }}>{formatFuelTime(effectiveFuel, locale)}</span>
                    </div>

                    <div style={{ display: 'grid', gap: '5px' }}>
                      {[4, 3, 2, 1].map((tier) => {
                        const info = FUEL_CRYSTAL_TYPES[tier]
                        const crystalLabel = t(`privates.crystal.${tier}`)
                        const sec = tier === 4 ? (block.tier_4_seconds ?? 0) : tier === 3 ? (block.tier_3_seconds ?? 0) : tier === 2 ? (block.tier_2_seconds ?? 0) : (block.tier_1_seconds ?? 0)
                        const isTierActive = tier === 4
                          ? sec > 0
                          : tier === 3
                          ? (block.tier_4_seconds ?? 0) === 0 && sec > 0
                          : tier === 2
                          ? (block.tier_4_seconds ?? 0) === 0 && (block.tier_3_seconds ?? 0) === 0 && sec > 0
                          : (block.tier_4_seconds ?? 0) === 0 && (block.tier_3_seconds ?? 0) === 0 && (block.tier_2_seconds ?? 0) === 0 && sec > 0

                        const canWithdraw = crystalsAvailable(sec, tier) > 0
                        const isWithdrawingThis = withdrawingKey === `${block.block_index}-${tier}`

                        return (
                          <div
                            key={tier}
                            style={{
                              display: 'flex',
                              alignItems: 'center',
                              justifyContent: 'space-between',
                              flexWrap: 'wrap',
                              gap: '6px',
                              padding: '5px 8px',
                              borderRadius: '4px',
                              background: isTierActive ? 'rgba(56, 189, 248, 0.12)' : 'var(--surface-soft)',
                              border: isTierActive ? '1px solid rgba(56, 189, 248, 0.35)' : '1px solid transparent',
                            }}
                          >
                            <div style={{ display: 'flex', alignItems: 'center', gap: '6px' }}>
                              <img src={getFuelTierIcon(tier)} alt="" style={{ width: '16px', height: '16px', objectFit: 'contain' }} />
                              <span style={{ fontWeight: 600, color: tier === 4 ? '#c084fc' : tier === 3 ? '#f87171' : tier === 2 ? '#38bdf8' : '#fb923c' }}>
                                {t('privates.tierLabel', { tier, chunks: clusterTierChunks(cluster?.coreIndices.length ?? 1, tier) })}
                              </span>{' '}
                              <span style={{ fontFamily: 'monospace', fontWeight: 600 }}>{formatFuelTime(sec, locale)}</span>
                              {isTierActive && (
                                <span style={{ marginLeft: '6px', fontSize: '10px', color: 'var(--success)', fontWeight: 700, textTransform: 'uppercase' }}>
                                  {t('privates.tierActiveBadge')}
                                </span>
                              )}
                              {!isTierActive && sec > 0 && (
                                <span style={{ marginLeft: '6px', fontSize: '10px', color: 'var(--muted)', fontWeight: 600 }}>
                                  {t('privates.tierQueuedBadge')}
                                </span>
                              )}
                            </div>

                            {canWithdraw && (
                              <button
                                type="button"
                                className="btn btn-quiet"
                                disabled={syncBusy}
                                onClick={() => void handleWithdraw(block.block_index, tier, crystalLabel, info.hours)}
                                style={{ minHeight: '24px', padding: '2px 8px', fontSize: '11px' }}
                                title={t('privates.withdrawTitle', { crystal: crystalLabel, hours: info.hours })}
                              >
                                {isWithdrawingThis ? t('privates.withdrawingBtn') : t('privates.withdrawBtn', { crystal: crystalLabel })}
                              </button>
                            )}
                          </div>
                        )
                      })}
                    </div>
                  </div>
                )}

                {isPlaced && !isSecondaryInCluster && isFuelCriticallyLow(effectiveFuel) && (
                  <div className="note" data-tone="error" style={{ margin: 0, padding: '8px 12px', fontSize: 12 }}>
                    {t('privates.criticalFuelNote')}
                  </div>
                )}

                {/* Fuel Deposit Area */}
                {isPlaced ? (
                  <div style={{ marginTop: 'auto', paddingTop: '12px', borderTop: '1px solid var(--line)', display: 'grid', gap: '8px' }}>
                    <span style={{ fontSize: '12px', fontWeight: 600, color: 'var(--text)' }}>
                      {t('privates.depositTitle')}
                    </span>
                    {fuelCrystals.length > 0 ? (
                      <div style={{ display: 'grid', gap: '6px' }}>
                        {fuelCrystals.map(({ slot, info }) => {
                          const crystalLabel = t(`privates.crystal.${info.tier}`)
                          return (
                          <button
                            key={slot}
                            className="btn btn-quiet"
                            disabled={syncBusy}
                            onClick={() => void handleDeposit(block.block_index, slot, crystalLabel, info.hours)}
                            style={{
                              display: 'flex',
                              justifyContent: 'space-between',
                              alignItems: 'center',
                              padding: '6px 10px',
                              fontSize: '12px',
                              textAlign: 'left',
                            }}
                          >
                            <span style={{ display: 'flex', alignItems: 'center', gap: '6px' }}>
                              <img src={getFuelTierIcon(info.tier)} alt="" style={{ width: '16px', height: '16px', objectFit: 'contain' }} />
                              <strong>{t('privates.depositPlus', { hours: info.hours })}</strong> {crystalLabel}
                            </span>
                            <span style={{ fontSize: '11px', color: 'var(--muted)' }}>
                              {submittingSlot === slot ? t('privates.depositingBtn') : t('privates.depositBtn')}
                            </span>
                          </button>
                          )
                        })}
                      </div>
                    ) : (
                      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '8px', fontSize: '12px' }}>
                        <span style={{ color: 'var(--muted)' }}>{t('privates.noCrystalsShort')}</span>
                        {onOpenMarketplace && (
                          <button className="btn btn-quiet" onClick={onOpenMarketplace} style={{ fontSize: '11px' }}>
                            {t('privates.buyMarketShort')}
                          </button>
                        )}
                      </div>
                    )}
                  </div>
                ) : (
                  <div style={{ marginTop: 'auto', paddingTop: '10px', borderTop: '1px solid var(--line)', fontSize: '12px', color: 'var(--muted)' }}>
                    {t('privates.unplacedHint')}
                  </div>
                )}
              </article>
            )
          }

          // Unpurchased Slot
          const price = PRIVATE_BLOCK_PRICES[index] || 500
          return (
            <article
              key={index}
              className="aero-card"
              style={{
                borderStyle: 'dashed',
                padding: '16px',
                display: 'flex',
                flexDirection: 'column',
                gap: '12px',
                opacity: 0.9,
              }}
            >
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
                  <img src={PROTECTION_CORE_ICON} alt="" style={{ width: '22px', height: '22px', objectFit: 'contain', opacity: 0.65, imageRendering: 'pixelated' }} />
                  <strong style={{ fontSize: '15px', color: 'var(--muted)' }}>{t('privates.coreTitle', { index })}</strong>
                </div>
                <span className="aero-badge">
                  {t('privates.unpurchasedBadge')}
                </span>
              </div>
              <p style={{ margin: 0, fontSize: '13px', color: 'var(--muted)' }}>
                {t('privates.unlockPriceLine', { index, price: formatCoinsLabel(price, locale) })}
              </p>
              <p style={{ margin: 0, fontSize: '12px', color: 'var(--muted)' }}>
                {t('privates.unlockCmdHint')}
              </p>
            </article>
          )
        })}
      </section>
    </div>
  )
}
