import { useEffect, useState } from 'react'
import {
  ApiError,
  depositPrivateFuel,
  withdrawPrivateFuel,
  updatePrivateClanAccess,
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
  findClusterForBlock,
  groupPrivateClusters,
} from '../lib/privateClusters'
import {
  detectFuelCrystal,
  formatFuelTime,
  radiusToChunks,
  crystalsAvailable,
  crystalsThatFit,
  fillAmount,
  type FuelCrystalInfo,
} from '../lib/fuel'
import { isFuelCriticallyLow } from '../lib/parcels'
import { displayPlayerName } from '../lib/playerName'
import { formatCoinsLabel } from '../lib/minigames'
import { invalidateServerData } from '../lib/serverData'
import { playSound } from '../lib/sounds'
import { localizeTerritoryAlert } from '../lib/territoryAlerts'
import { useI18n } from '../lib/useI18n'
import { PROTECTION_CORE_ICON, getFuelTierIcon } from '../lib/customIconSources'
import { formatCoordinates, type MapFocusTarget } from '../lib/mapViews'
import firewallWarningIcon from '../assets/icons/vista-firewall-warning.webp'
import firewallOnIcon from '../assets/icons/vista-firewall-on.webp'
import firewallOffIcon from '../assets/icons/vista-firewall-off.webp'
import marketplaceIcon from '../assets/icons/vista-marketplace.webp'
import globeIcon from '../assets/icons/vista-search-globe.webp'
import { UNKNOWN, crystalHours, ruleVars, zoneBlocks, zoneChunks } from '../lib/rules'
import { useGameRules } from '../lib/useGameRules'
import { pollLive } from '../lib/live'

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
  const rules = useGameRules()
  const vars = ruleVars(rules, locale)
  const [blocks, setBlocks] = useState<PrivateBlockView[] | null>(null)
  const [inventory, setInventory] = useState<InventoryView | null>(null)
  const [alerts, setAlerts] = useState<TerritoryAlert[]>([])
  const [loadError, setLoadError] = useState('')
  const [actionError, setActionError] = useState('')
  const [actionMessage, setActionMessage] = useState('')
  const [submittingSlot, setSubmittingSlot] = useState<number | null>(null)
  /** What the player typed, by core and slot. Untouched means as many as fit. */
  const [fillAmounts, setFillAmounts] = useState<Record<string, string>>({})
  const [withdrawingKey, setWithdrawingKey] = useState<string | null>(null)
  const [copiedKey, setCopiedKey] = useState<string | null>(null)
  const [memberInputs, setMemberInputs] = useState<Record<number, string>>({})
  const [memberBusyKey, setMemberBusyKey] = useState<string | null>(null)
  const [clanAccessBusy, setClanAccessBusy] = useState<number | null>(null)

  const handleClanAccessToggle = async (
    blockIndex: number,
    nextBuild: boolean,
    nextContainers: boolean,
  ) => {
    setActionError('')
    setActionMessage('')
    setClanAccessBusy(blockIndex)
    try {
      const res = await updatePrivateClanAccess(uuid, blockIndex, {
        clan_can_build: nextBuild,
        clan_can_containers: nextContainers,
      })
      setBlocks((prev) =>
        prev
          ? prev.map((b) =>
              b.block_index === blockIndex
                ? { ...b, clan_can_build: res.clan_can_build, clan_can_containers: res.clan_can_containers }
                : b,
            )
          : prev,
      )
      setActionMessage(
        locale === 'en'
          ? 'Clan access settings updated.'
          : 'Права соклановцев для привата обновлены.',
      )
    } catch {
      setActionError(
        locale === 'en'
          ? 'Could not update clan access settings.'
          : 'Не удалось обновить права соклановцев.',
      )
    } finally {
      setClanAccessBusy(null)
    }
  }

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
    const stop = pollLive(['privates', 'inventory'], load, 5000)
    return () => {
      active = false
      stop()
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

  const handleDeposit = async (blockIndex: number, slotIndex: number, amount: number, crystalName: string, key: string) => {
    if (syncBusy) return
    setSubmittingSlot(slotIndex)
    setActionError('')
    setActionMessage('')
    try {
      const result = await depositPrivateFuel(uuid, blockIndex, slotIndex, amount)
      setFillAmounts((all) => Object.fromEntries(Object.entries(all).filter(([other]) => other !== key)))
      playSound('done')
      invalidateServerData('stats')
      if (result.status === 'pending') {
        setActionMessage(
          t('privates.okDepositPending', { count: result.amount ?? amount, crystal: crystalName, hours: result.added_seconds / 3600, index: blockIndex }),
        )
        window.setTimeout(() => { void refreshData() }, 2500)
      } else {
        setActionMessage(
          t('privates.okDepositDone', {
            crystal: crystalName,
            index: blockIndex,
            count: result.amount ?? amount,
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

  const handleWithdraw = async (blockIndex: number, tier: number, crystalName: string, hours: number | string) => {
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
          {t('privates.ownedBadge', { ...vars, count: blocks.length })}
        </div>
      </header>

      {alerts.length > 0 && (
        <section className="territory-alerts-panel" style={{ background: 'color-mix(in srgb, var(--danger) 10%, transparent)', border: '1px solid color-mix(in srgb, var(--danger) 40%, transparent)', borderRadius: '8px', padding: '14px 16px', display: 'grid', gap: '10px' }}>
          <h3 style={{ margin: 0, fontSize: '14px', fontWeight: 700, color: 'var(--danger)', display: 'flex', alignItems: 'center', gap: '8px' }}>
            <img src={firewallWarningIcon} alt="" style={{ width: '20px', height: '20px' }} />
            {t('privates.alertsTitle', { count: alerts.length })}
          </h3>
          <ul style={{ listStyle: 'none', margin: 0, padding: 0, display: 'grid', gap: '8px' }}>
            {alerts.map((al) => {
              const localAlert = localizeTerritoryAlert(al, locale)
              return (
              <li key={al.id} style={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', justifyContent: 'space-between', gap: '10px', fontSize: '13px', background: 'var(--panel-glass)', color: 'var(--text)', padding: '8px 12px', borderRadius: '6px' }}>
                <div>
                  <strong>{localAlert.title}:</strong> {localAlert.message}
                </div>
                <div style={{ display: 'flex', alignItems: 'center', gap: '6px', flexWrap: 'wrap' }}>
                  {al.fuel_seconds !== undefined && isFuelCriticallyLow(al.fuel_seconds) && (
                    <span className="aero-badge" data-tone="danger" style={{ whiteSpace: 'nowrap' }}>
                      {t('privates.lowFuelBadge')}
                    </span>
                  )}
                  {al.x !== undefined && al.z !== undefined && (
                    <>
                      <button
                        type="button"
                        className="btn btn-xs btn-quiet"
                        onClick={() => { void handleCopyCoords(`alert-${al.id}`, al.x!, al.y ?? 70, al.z!) }}
                      >
                        {copiedKey === `alert-${al.id}` ? t('privates.copiedCoords') : t('privates.copyCoords')}
                      </button>
                      {onOpenMapAt && (
                        <button
                          type="button"
                          className="btn btn-xs btn-secondary"
                          onClick={() => {
                            playSound('click')
                            onOpenMapAt({ world: al.world, x: al.x!, y: al.y ?? 70, z: al.z!, label: localAlert.title })
                          }}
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
        <div className="split-row" style={{ alignItems: 'center' }}>
          <h3 style={{ margin: 0, fontSize: '15px', fontWeight: 600, display: 'flex', alignItems: 'center', gap: '6px' }}>
            <span>{t('privates.crystalsHeading')}</span>
            <span style={{ fontSize: '12px', fontWeight: 400, color: 'var(--muted)' }}>
              {t('privates.crystalsInInv', { count: fuelCrystals.reduce((sum, c) => sum + (c.item.amount || 1), 0) })}
            </span>
          </h3>
          {onOpenMarketplace && (
            <button className="btn btn-quiet" onClick={onOpenMarketplace}>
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
                {t('privates.noCrystalsBody', vars)}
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
                      hours: crystalHours(rules, info.tier),
                      chunks: zoneChunks(rules, 1, info.tier),
                      blocks: zoneBlocks(rules, 1, info.tier),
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
                    {clusterExpansionHint(rules, c.coreIndices.length, locale)}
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
                          className="btn btn-xs btn-quiet"
                          onClick={() => { void handleCopyCoords(`core-${index}`, block.x, block.y, block.z) }}
                        >
                          {copiedKey === `core-${index}` ? t('privates.copiedCoords') : t('privates.copyCoords')}
                        </button>
                        {onOpenMapAt && (
                          <button
                            type="button"
                            className="btn btn-xs btn-secondary"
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
                                  <span>{displayPlayerName(m.username)}</span>
                                  <button
                                    type="button"
                                    aria-label={t('privates.removeMemberAria', { name: m.username })}
                                    disabled={memberBusyKey !== null}
                                    onClick={() => { void handleMemberAction(index, 'remove', m.uuid) }}
                                    style={{
                                      background: 'none',
                                      border: 0,
                                      padding: 0,
                                      width: 24,
                                      height: 24,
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
                              placeholder={t('privates.addMemberPlaceholder')} aria-label={t('privates.addMemberPlaceholder')}
                              maxLength={32}
                              value={memberInputs[index] ?? ''}
                              onChange={(e) => setMemberInputs((prev) => ({ ...prev, [index]: e.target.value }))}
                              disabled={memberBusyKey !== null}
                              style={{ flex: '1 1 140px' }}
                            />
                            <button
                              type="submit"
                              className="btn btn-xs btn-secondary"
                              disabled={memberBusyKey !== null || !(memberInputs[index] ?? '').trim()}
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
                      <dt>{locale === 'en' ? 'Clanmates access' : 'Доступ соклановцев'}</dt>
                      <dd style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                        <label style={{ display: 'inline-flex', alignItems: 'center', gap: 8, fontSize: 12.5, cursor: 'pointer' }}>
                          <input
                            type="checkbox"
                            checked={Boolean(block.clan_can_build)}
                            disabled={clanAccessBusy === index}
                            onChange={(e) => {
                              const nextBuild = e.target.checked
                              const nextContainers = nextBuild ? true : Boolean(block.clan_can_containers)
                              void handleClanAccessToggle(index, nextBuild, nextContainers)
                            }}
                          />
                          <span>{locale === 'en' ? 'Allow clanmates to build & break' : 'Разрешить соклановцам строить и ломать'}</span>
                        </label>
                        <label style={{ display: 'inline-flex', alignItems: 'center', gap: 8, fontSize: 12.5, cursor: 'pointer' }}>
                          <input
                            type="checkbox"
                            checked={Boolean(block.clan_can_containers || block.clan_can_build)}
                            disabled={clanAccessBusy === index || Boolean(block.clan_can_build)}
                            onChange={(e) => {
                              void handleClanAccessToggle(index, Boolean(block.clan_can_build), e.target.checked)
                            }}
                          />
                          <span>{locale === 'en' ? 'Allow clanmates to open chests & containers' : 'Разрешить соклановцам открывать сундуки'}</span>
                        </label>
                      </dd>
                      <dt style={{ color: 'var(--muted)' }}>{t('privates.fastTravelLabel')}</dt>
                      <dd style={{ margin: 0 }}>
                        {isActive ? (
                          <div style={{ display: 'inline-flex', alignItems: 'center', gap: '6px', flexWrap: 'wrap', fontSize: '12px' }}>
                            <code style={{ fontWeight: 600, color: 'var(--link)', background: 'var(--surface-soft)', padding: '2px 6px', borderRadius: '4px', border: '1px solid var(--line)' }}>/ps tp {block.block_index}</code>
                            <span className="muted">{t('privates.orWord')}</span>
                            <code style={{ fontWeight: 600, color: 'var(--link)', background: 'var(--surface-soft)', padding: '2px 6px', borderRadius: '4px', border: '1px solid var(--line)' }}>/home {block.block_index}</code>
                            <span className="muted" style={{ fontSize: '11px' }}>{t('privates.fastTravelCost', vars)}</span>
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
                        const hours = crystalHours(rules, tier)
                        const crystalLabel = t(`privates.crystal.${tier}`)
                        const sec = tier === 4 ? (block.tier_4_seconds ?? 0) : tier === 3 ? (block.tier_3_seconds ?? 0) : tier === 2 ? (block.tier_2_seconds ?? 0) : (block.tier_1_seconds ?? 0)
                        const isTierActive = tier === 4
                          ? sec > 0
                          : tier === 3
                          ? (block.tier_4_seconds ?? 0) === 0 && sec > 0
                          : tier === 2
                          ? (block.tier_4_seconds ?? 0) === 0 && (block.tier_3_seconds ?? 0) === 0 && sec > 0
                          : (block.tier_4_seconds ?? 0) === 0 && (block.tier_3_seconds ?? 0) === 0 && (block.tier_2_seconds ?? 0) === 0 && sec > 0

                        const canWithdraw = crystalsAvailable(rules, sec, tier) > 0
                        const isWithdrawingThis = withdrawingKey === `${block.block_index}-${tier}`

                        return (
                          <div
                            key={tier}
                            className="split-row" style={{ alignItems: 'center', padding: '5px 8px', borderRadius: '4px', background: isTierActive ? 'color-mix(in srgb, var(--link) 12%, transparent)' : 'var(--surface-soft)', border: isTierActive ? '1px solid color-mix(in srgb, var(--link) 35%, transparent)' : '1px solid transparent' }}
                          >
                            <div style={{ display: 'flex', alignItems: 'center', gap: '6px' }}>
                              <img src={getFuelTierIcon(tier)} alt="" style={{ width: '16px', height: '16px', objectFit: 'contain' }} />
                              <span style={{ fontWeight: 600 }}>
                                {t('privates.tierLabel', { tier, chunks: zoneChunks(rules, cluster?.coreIndices.length ?? 1, tier) })}
                              </span>{' '}
                              <span style={{ fontFamily: 'monospace', fontWeight: 600 }}>{formatFuelTime(sec, locale)}</span>
                              {isTierActive && (
                                <span style={{ marginLeft: '6px', fontSize: 11, color: 'var(--success)', fontWeight: 700, textTransform: 'uppercase' }}>
                                  {t('privates.tierActiveBadge')}
                                </span>
                              )}
                              {!isTierActive && sec > 0 && (
                                <span style={{ marginLeft: '6px', fontSize: 11, color: 'var(--muted)', fontWeight: 600 }}>
                                  {t('privates.tierQueuedBadge')}
                                </span>
                              )}
                            </div>

                            {canWithdraw && (
                              <button
                                type="button"
                                className="btn btn-xs btn-quiet"
                                disabled={syncBusy}
                                onClick={() => void handleWithdraw(block.block_index, tier, crystalLabel, hours)}
                                title={t('privates.withdrawTitle', { crystal: crystalLabel, hours })}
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
                        {fuelCrystals.map(({ slot, item, info }) => {
                          const crystalLabel = t(`privates.crystal.${info.tier}`)
                          // Cores that stand together share the tank of the first one.
                          const tank = ownedMap.get(cluster?.primaryIndex ?? index) ?? block
                          const stored = [tank.tier_1_seconds, tank.tier_2_seconds, tank.tier_3_seconds, tank.tier_4_seconds][info.tier - 1] ?? 0
                          const most = Math.min(item.amount || 1, crystalsThatFit(rules, stored, info.tier))
                          const key = `${index}-${slot}`
                          const typed = fillAmounts[key]
                          const amount = fillAmount(typed, most)
                          const perCrystal = crystalHours(rules, info.tier)
                          const hours = typeof perCrystal === 'number' && amount ? perCrystal * amount : UNKNOWN
                          return (
                            <div key={slot} className="fuel-fill">
                              <span className="fuel-fill-name">
                                <img src={getFuelTierIcon(info.tier)} alt="" />
                                <strong>{crystalLabel}</strong>
                                <span className="muted">×{item.amount || 1}</span>
                              </span>
                              {most === 0 ? (
                                <span className="muted">{t('privates.tankFull')}</span>
                              ) : (
                                <>
                                  <input
                                    type="number"
                                    inputMode="numeric"
                                    min={1}
                                    max={most}
                                    value={typed ?? most}
                                    disabled={syncBusy}
                                    aria-label={t('privates.fillAmount', { crystal: crystalLabel })}
                                    onChange={(event) => setFillAmounts((all) => ({ ...all, [key]: event.target.value }))}
                                  />
                                  <button
                                    type="button"
                                    className="btn"
                                    disabled={syncBusy || !amount}
                                    onClick={() => void handleDeposit(block.block_index, slot, amount, crystalLabel, key)}
                                  >
                                    {submittingSlot === slot
                                      ? t('privates.depositingBtn')
                                      : t('privates.fillBtn', { count: amount || UNKNOWN, hours })}
                                  </button>
                                </>
                              )}
                            </div>
                          )
                        })}
                      </div>
                    ) : (
                      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '8px', fontSize: '12px' }}>
                        <span style={{ color: 'var(--muted)' }}>{t('privates.noCrystalsShort')}</span>
                        {onOpenMarketplace && (
                          <button className="btn btn-xs btn-quiet" onClick={onOpenMarketplace}>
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
          const price = rules?.private.prices[index - 1]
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
                {t('privates.unlockPriceLine', { index, price: price === undefined ? UNKNOWN : formatCoinsLabel(price, locale) })}
              </p>
              <p style={{ margin: 0, fontSize: '12px', color: 'var(--muted)' }}>
                {t('privates.unlockCmdHint', vars)}
              </p>
            </article>
          )
        })}
      </section>
    </div>
  )
}
