import { useEffect, useMemo, useState } from 'react'
import {
  ApiError,
  cancelAdminMailParcel,
  getAdminInventories,
  getAdminMailParcels,
  getAdminMarketListings,
  removeAdminMarketListing,
  searchAdminMailItems,
  sendAdminMailParcel,
  type AdminInventorySummary,
  type AdminMailItemOption,
  type AdminMailItemSpec,
  type AdminMailParcel,
  type AdminMarketListing,
} from '../lib/api'
import { formatDateTime, formatNumber } from '../lib/i18n'
import { MINECRAFT_ENCHANTMENT_NAMES, MINECRAFT_ITEM_NAMES } from '../lib/locales/minecraftNames'
import { formatCoinsLabel } from '../lib/minigames'
import { displayPlayerName } from '../lib/playerName'
import { playSound } from '../lib/sounds'
import { useI18n } from '../lib/useI18n'
import marketplaceIcon from '../assets/icons/vista-marketplace.png'
import messengerIcon from '../assets/icons/vista-messenger.png'
import stickyNotesIcon from '../assets/icons/vista-sticky-notes.png'

type Props = {
  visible: boolean
  onError: (msg: string) => void
  onSuccess: (msg: string) => void
}

type MarketSubTab = 'listings' | 'compose' | 'log'
type EnchantRow = { id: number; key: string; level: number }
type DraftParcelItem = AdminMailItemSpec & { id: number; icon: string | null }

export default function AdminMarketMailTab({ visible, onError, onSuccess }: Props) {
  const { locale, t } = useI18n()

  const [subTab, setSubTab] = useState<MarketSubTab>('listings')
  const [reloadSeq, setReloadSeq] = useState(0)

  // Listings moderation state
  const [listingsQuery, setListingsQuery] = useState('')
  const [appliedListingsQuery, setAppliedListingsQuery] = useState('')
  const [listingsStatus, setListingsStatus] = useState('active')
  const [listings, setListings] = useState<AdminMarketListing[]>([])
  const [listingsLoading, setListingsLoading] = useState(false)
  const [removingId, setRemovingId] = useState<string | null>(null)
  const [removeMode, setRemoveMode] = useState<'return' | 'confiscate'>('return')
  const [removeReason, setRemoveReason] = useState('')
  const [removeBusy, setRemoveBusy] = useState(false)

  // Mail compose state
  const [players, setPlayers] = useState<AdminInventorySummary[]>([])
  const [broadcastAll, setBroadcastAll] = useState(false)
  const [recipientUuid, setRecipientUuid] = useState('')
  const [coinsInput, setCoinsInput] = useState('')
  const [messageInput, setMessageInput] = useState('')
  const [attachItem, setAttachItem] = useState(true)
  const [itemSearch, setItemSearch] = useState('')
  const [itemResults, setItemResults] = useState<AdminMailItemOption[]>([])
  const [itemKey, setItemKey] = useState('minecraft:diamond')
  const [selectedIcon, setSelectedIcon] = useState<string | null>(null)
  const [itemAmount, setItemAmount] = useState(1)
  const [itemDisplayName, setItemDisplayName] = useState('')
  const [enchants, setEnchants] = useState<EnchantRow[]>([])
  const [nextEnchantRowId, setNextEnchantRowId] = useState(1)
  const [parcelItems, setParcelItems] = useState<DraftParcelItem[]>([])
  const [nextParcelItemId, setNextParcelItemId] = useState(1)
  const [sendingParcel, setSendingParcel] = useState(false)

  // Mail parcels log state
  const [logQuery, setLogQuery] = useState('')
  const [appliedLogQuery, setAppliedLogQuery] = useState('')
  const [logStatus, setLogStatus] = useState('all')
  const [logSource, setLogSource] = useState('admin')
  const [parcels, setParcels] = useState<AdminMailParcel[]>([])
  const [parcelsLoading, setParcelsLoading] = useState(false)
  const [cancellingId, setCancellingId] = useState<string | null>(null)

  const localizedEnchants = useMemo(() => {
    const dict = MINECRAFT_ENCHANTMENT_NAMES[locale] ?? MINECRAFT_ENCHANTMENT_NAMES.en
    return Object.entries(dict)
      .map(([bare, label]) => ({ key: `minecraft:${bare}`, label }))
      .sort((a, b) => a.label.localeCompare(b.label, locale))
  }, [locale])

  const localizedItemName = (rawKey: string, customName?: string | null) => {
    if (customName && customName.trim()) return customName
    const bare = rawKey.startsWith('minecraft:') ? rawKey.slice('minecraft:'.length) : rawKey
    return MINECRAFT_ITEM_NAMES[locale]?.[bare] ?? MINECRAFT_ITEM_NAMES.en?.[bare] ?? bare.replace(/_/g, ' ')
  }

  // Load Marketplace listings
  useEffect(() => {
    if (!visible || subTab !== 'listings') return
    let active = true
    const run = async () => {
      setListingsLoading(true)
      try {
        const list = await getAdminMarketListings({
          q: appliedListingsQuery || undefined,
          status: listingsStatus,
          limit: 60,
        })
        if (active) setListings(list)
      } catch {
        if (active) onError(t('admin.mkt.err.load'))
      } finally {
        if (active) setListingsLoading(false)
      }
    }
    void run()
    return () => {
      active = false
    }
  }, [visible, subTab, appliedListingsQuery, listingsStatus, reloadSeq, onError, t])

  // Load known players & matching item icons for Compose tab
  useEffect(() => {
    if (!visible || subTab !== 'compose') return
    let active = true
    const run = async () => {
      try {
        const [playerList, itemList] = await Promise.all([
          getAdminInventories(''),
          searchAdminMailItems(itemSearch, 24),
        ])
        if (!active) return
        setPlayers(playerList)
        setItemResults(itemList)
        const exact = itemList.find((it) => it.key === itemKey.trim().toLowerCase())
        if (exact) setSelectedIcon(exact.icon)
      } catch {
        // Keep compose form usable even if autocomplete fails temporarily
      }
    }
    void run()
    return () => {
      active = false
    }
  }, [visible, subTab, itemSearch, itemKey, reloadSeq])

  // Load Mail parcels log
  useEffect(() => {
    if (!visible || subTab !== 'log') return
    let active = true
    const run = async () => {
      setParcelsLoading(true)
      try {
        const list = await getAdminMailParcels({
          q: appliedLogQuery || undefined,
          status: logStatus,
          source: logSource,
          limit: 60,
        })
        if (active) setParcels(list)
      } catch {
        if (active) onError(t('admin.mkt.err.load'))
      } finally {
        if (active) setParcelsLoading(false)
      }
    }
    void run()
    return () => {
      active = false
    }
  }, [visible, subTab, appliedLogQuery, logStatus, logSource, reloadSeq, onError, t])

  const triggerRefresh = () => {
    setReloadSeq((n) => n + 1)
  }

  const handleConfirmRemoveListing = async (listingId: string) => {
    if (removeBusy) return
    playSound('click')
    onError('')
    onSuccess('')
    setRemoveBusy(true)
    try {
      await removeAdminMarketListing(listingId, {
        mode: removeMode,
        reason: removeReason.trim() || undefined,
      })
      playSound('done')
      onSuccess(removeMode === 'confiscate' ? t('admin.mkt.listings.okConfiscated') : t('admin.mkt.listings.okReturned'))
      setRemovingId(null)
      setRemoveReason('')
      triggerRefresh()
    } catch {
      onError(t('admin.mkt.err.action'))
    } finally {
      setRemoveBusy(false)
    }
  }

  const buildDraftItemSpec = (): DraftParcelItem | null => {
    const rawKey = itemKey.trim().toLowerCase()
    if (!rawKey) return null
    const enchantMap: Record<string, number> = {}
    for (const row of enchants) {
      const k = row.key.trim().toLowerCase()
      if (k) {
        enchantMap[k] = Math.max(1, Math.min(10, Math.floor(row.level || 1)))
      }
    }
    return {
      id: nextParcelItemId,
      key: rawKey.includes(':') ? rawKey : `minecraft:${rawKey}`,
      icon: selectedIcon,
      amount: Math.max(1, Math.min(100_000, Math.floor(itemAmount || 1))),
      display_name: itemDisplayName.trim() || undefined,
      enchantments: Object.keys(enchantMap).length > 0 ? enchantMap : undefined,
    }
  }

  const handleAddItemToParcel = () => {
    if (parcelItems.length >= 27) return
    const spec = buildDraftItemSpec()
    if (!spec) {
      onError(t('admin.mkt.compose.needPayload'))
      return
    }
    playSound('click')
    onError('')
    setParcelItems((prev) => [...prev, spec])
    setNextParcelItemId((n) => n + 1)
    setItemAmount(1)
    setItemDisplayName('')
    setEnchants([])
  }

  const handleSendParcel = async (e: React.FormEvent) => {
    e.preventDefault()
    if (sendingParcel) return
    onError('')
    onSuccess('')

    const coins = coinsInput.trim() === '' ? 0 : Math.floor(Number(coinsInput.trim()))
    if (!Number.isFinite(coins) || coins < 0 || coins > 1_000_000_000) {
      onError(t('admin.mkt.err.action'))
      return
    }

    const toSpec = (entry: DraftParcelItem): AdminMailItemSpec => ({
      key: entry.key,
      amount: entry.amount,
      display_name: entry.display_name,
      enchantments: entry.enchantments,
    })
    const specs: AdminMailItemSpec[] = parcelItems.map(toSpec)
    if (specs.length === 0 && attachItem) {
      const current = buildDraftItemSpec()
      if (current) {
        specs.push(toSpec(current))
      }
    }

    if (coins === 0 && specs.length === 0) {
      onError(t('admin.mkt.compose.needPayload'))
      return
    }
    if (!broadcastAll && !/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(recipientUuid.trim())) {
      onError(t('admin.mkt.compose.needRecipient'))
      return
    }

    playSound('click')
    setSendingParcel(true)
    try {
      const sentCount = await sendAdminMailParcel({
        broadcast_all: broadcastAll,
        recipient_uuid: broadcastAll ? undefined : recipientUuid.trim().toLowerCase(),
        coins,
        message: messageInput.trim(),
        items: specs.length > 0 ? specs : undefined,
      })
      playSound('done')
      onSuccess(t('admin.mkt.compose.okSent', { count: sentCount }))
      setCoinsInput('')
      setMessageInput('')
      setItemAmount(1)
      setItemDisplayName('')
      setEnchants([])
      setParcelItems([])
      triggerRefresh()
    } catch (error) {
      const status = error instanceof ApiError ? error.status : 0
      onError(t(
        status === 403 ? 'admin.mkt.err.mailOwnerOnly'
          : status === 429 ? 'admin.mkt.err.mailDaily'
            : 'admin.mkt.err.action',
      ))
    } finally {
      setSendingParcel(false)
    }
  }

  const handleCancelParcel = async (parcel: AdminMailParcel) => {
    if (!window.confirm(t('admin.mkt.log.confirmCancel', { recipient: displayPlayerName(parcel.recipient_username) }))) {
      return
    }
    playSound('click')
    onError('')
    onSuccess('')
    setCancellingId(parcel.id)
    try {
      const { returned } = await cancelAdminMailParcel(parcel.id)
      playSound('done')
      onSuccess(t(returned ? 'admin.mkt.log.okReturned' : 'admin.mkt.log.okCancelled'))
      triggerRefresh()
    } catch {
      onError(t('admin.mkt.err.action'))
    } finally {
      setCancellingId(null)
    }
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
      {/* Header */}
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
        <div>
          <h3 style={{ margin: 0, fontSize: 15, fontWeight: 700 }}>{t('admin.mkt.title')}</h3>
          <p style={{ margin: '2px 0 0', fontSize: 12, color: 'var(--muted)' }}>{t('admin.mkt.subtitle')}</p>
        </div>
        <button
          type="button"
          className="btn btn-secondary btn-sm"
          onClick={() => {
            playSound('click')
            triggerRefresh()
          }}
        >
          {t('admin.mkt.refreshBtn')}
        </button>
      </div>

      {/* Sub-tabs */}
      <div className="aero-tabs" role="tablist" aria-label={t('admin.mkt.title')}>
        {(
          [
            { id: 'listings', label: t('admin.mkt.subtab.listings'), icon: marketplaceIcon },
            { id: 'compose', label: t('admin.mkt.subtab.compose'), icon: stickyNotesIcon },
            { id: 'log', label: t('admin.mkt.subtab.log'), icon: messengerIcon },
          ] as const
        ).map((tab) => (
          <button
            key={tab.id}
            role="tab"
            type="button"
            aria-selected={subTab === tab.id}
            className="aero-tab"
            onClick={() => {
              playSound('click')
              setSubTab(tab.id)
            }}
          >
            <img src={tab.icon} alt="" style={{ width: 15, height: 15, objectFit: 'contain' }} />
            <span>{tab.label}</span>
          </button>
        ))}
      </div>

      {/* SUBTAB 1: AUCTION LISTINGS MODERATION */}
      {subTab === 'listings' && (
        <section
          style={{
            background: 'var(--surface)',
            border: '1px solid var(--frame)',
            borderRadius: 8,
            padding: 14,
            display: 'flex',
            flexDirection: 'column',
            gap: 12,
          }}
        >
          <form
            onSubmit={(e) => {
              e.preventDefault()
              playSound('click')
              setAppliedListingsQuery(listingsQuery.trim())
            }}
            style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}
          >
            <input
              type="text"
              value={listingsQuery}
              onChange={(e) => setListingsQuery(e.target.value)}
              placeholder={t('admin.mkt.listings.searchPlaceholder')}
              style={{
                flex: '1 1 240px',
                padding: '7px 12px',
                borderRadius: 6,
                border: '1px solid var(--frame)',
                background: 'var(--surface-soft)',
                color: 'var(--text)',
                fontSize: 13,
              }}
            />
            <select
              value={listingsStatus}
              onChange={(e) => {
                playSound('click')
                setListingsStatus(e.target.value)
              }}
              style={{
                padding: '7px 10px',
                borderRadius: 6,
                border: '1px solid var(--frame)',
                background: 'var(--surface-soft)',
                color: 'var(--text)',
                fontSize: 12,
              }}
            >
              <option value="active">{t('admin.mkt.listings.statusActive')}</option>
              <option value="closed">{t('admin.mkt.listings.statusClosed')}</option>
              <option value="all">{t('admin.mkt.listings.statusAll')}</option>
            </select>
            <button type="submit" className="btn btn-primary btn-sm">
              {t('admin.inv.searchBtn')}
            </button>
          </form>

          {listingsLoading ? (
            <div style={{ fontSize: 13, color: 'var(--muted)', padding: '12px 4px' }}>
              {t('admin.mkt.listings.loading')}
            </div>
          ) : listings.length === 0 ? (
            <div style={{ fontSize: 13, color: 'var(--muted)', padding: '12px 4px' }}>
              {t('admin.mkt.listings.empty')}
            </div>
          ) : (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              {listings.map((item) => {
                const isRemoving = removingId === item.id
                return (
                  <div
                    key={item.id}
                    style={{
                      padding: '10px 12px',
                      borderRadius: 8,
                      border: '1px solid var(--line)',
                      background: 'var(--surface-soft)',
                      display: 'flex',
                      flexDirection: 'column',
                      gap: 8,
                    }}
                  >
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
                      <div style={{ display: 'flex', alignItems: 'center', gap: 10, minWidth: 0 }}>
                        {item.icon && (
                          <img
                            src={item.icon}
                            alt=""
                            style={{ width: 32, height: 32, objectFit: 'contain', flexShrink: 0 }}
                          />
                        )}
                        <div style={{ minWidth: 0 }}>
                          <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
                            <strong style={{ fontSize: 13 }}>
                              {localizedItemName(item.item.key, item.item.display_name)}
                            </strong>
                            <code style={{ fontSize: 10, color: 'var(--muted)' }}>{item.item.key}</code>
                            <span
                              className="aero-badge"
                              data-tone={item.status === 'active' ? 'ok' : undefined}
                              style={{ fontSize: 10 }}
                            >
                              {item.status}
                            </span>
                          </div>
                          <div style={{ fontSize: 11, color: 'var(--muted)', display: 'flex', gap: 10, flexWrap: 'wrap', marginTop: 2 }}>
                            <span>{t('admin.mkt.listings.seller', { name: displayPlayerName(item.username) })}</span>
                            <span>{t('admin.mkt.listings.stock', { rem: item.remaining, qty: item.quantity })}</span>
                            {item.unit_price !== null && (
                              <span>{t('admin.mkt.listings.unitPrice', { price: formatCoinsLabel(item.unit_price, locale) })}</span>
                            )}
                            {item.lot_price !== null && (
                              <span>{t('admin.mkt.listings.lotPrice', { price: formatCoinsLabel(item.lot_price, locale) })}</span>
                            )}
                            <span>{formatDateTime(locale, item.created_at)}</span>
                          </div>
                        </div>
                      </div>

                      {item.status === 'active' && item.remaining > 0 && !isRemoving && (
                        <button
                          type="button"
                          className="btn btn-danger btn-sm"
                          onClick={() => {
                            playSound('click')
                            setRemovingId(item.id)
                            setRemoveMode('return')
                            setRemoveReason('')
                          }}
                        >
                          {t('admin.mkt.listings.removeBtn')}
                        </button>
                      )}
                    </div>

                    {isRemoving && (
                      <div
                        style={{
                          padding: '10px 12px',
                          borderRadius: 6,
                          background: 'var(--surface)',
                          border: '1px solid var(--frame)',
                          display: 'flex',
                          flexDirection: 'column',
                          gap: 8,
                        }}
                      >
                        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                          <button
                            type="button"
                            className={`btn btn-sm ${removeMode === 'return' ? 'btn-primary' : 'btn-secondary'}`}
                            onClick={() => setRemoveMode('return')}
                          >
                            {t('admin.mkt.listings.modeReturn')}
                          </button>
                          <button
                            type="button"
                            className={`btn btn-sm ${removeMode === 'confiscate' ? 'btn-danger' : 'btn-secondary'}`}
                            onClick={() => setRemoveMode('confiscate')}
                          >
                            {t('admin.mkt.listings.modeConfiscate')}
                          </button>
                        </div>
                        <input
                          type="text"
                          value={removeReason}
                          onChange={(e) => setRemoveReason(e.target.value)}
                          placeholder={t('admin.mkt.listings.reasonPlaceholder')}
                          maxLength={240}
                          style={{
                            padding: '6px 10px',
                            borderRadius: 6,
                            border: '1px solid var(--frame)',
                            background: 'var(--surface-soft)',
                            color: 'var(--text)',
                            fontSize: 12,
                          }}
                        />
                        <div style={{ display: 'flex', gap: 8, justifyContent: 'flex-end' }}>
                          <button
                            type="button"
                            className="btn btn-secondary btn-sm"
                            disabled={removeBusy}
                            onClick={() => setRemovingId(null)}
                          >
                            {t('admin.mkt.listings.cancelBtn')}
                          </button>
                          <button
                            type="button"
                            className="btn btn-danger btn-sm"
                            disabled={removeBusy}
                            onClick={() => void handleConfirmRemoveListing(item.id)}
                          >
                            {t('admin.mkt.listings.confirmBtn')}
                          </button>
                        </div>
                      </div>
                    )}
                  </div>
                )
              })}
            </div>
          )}
        </section>
      )}

      {/* SUBTAB 2: SYSTEM MAIL & ITEM BUILDER */}
      {subTab === 'compose' && (
        <form
          onSubmit={(e) => void handleSendParcel(e)}
          style={{
            background: 'var(--surface)',
            border: '1px solid var(--frame)',
            borderRadius: 8,
            padding: 16,
            display: 'flex',
            flexDirection: 'column',
            gap: 14,
          }}
        >
          {/* Recipient choice */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
            <strong style={{ fontSize: 12, textTransform: 'uppercase', color: 'var(--muted)' }}>
              {t('admin.mkt.compose.recipientMode')}
            </strong>
            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
              <button
                type="button"
                className={`btn btn-sm ${!broadcastAll ? 'btn-primary' : 'btn-secondary'}`}
                onClick={() => {
                  playSound('click')
                  setBroadcastAll(false)
                }}
              >
                {t('admin.mkt.compose.singlePlayer')}
              </button>
              <button
                type="button"
                className={`btn btn-sm ${broadcastAll ? 'btn-primary' : 'btn-secondary'}`}
                onClick={() => {
                  playSound('click')
                  setBroadcastAll(true)
                }}
              >
                {t('admin.mkt.compose.allPlayers')}
              </button>
            </div>

            {broadcastAll ? (
              <div style={{ fontSize: 12, color: 'var(--muted)' }}>{t('admin.mkt.compose.allHint')}</div>
            ) : (
              <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                <select
                  value={recipientUuid}
                  onChange={(e) => setRecipientUuid(e.target.value)}
                  style={{
                    flex: '1 1 220px',
                    padding: '7px 10px',
                    borderRadius: 6,
                    border: '1px solid var(--frame)',
                    background: 'var(--surface-soft)',
                    color: 'var(--text)',
                    fontSize: 13,
                  }}
                >
                  <option value="">{t('admin.mkt.compose.playerSelect')}</option>
                  {players.map((p) => (
                    <option key={p.uuid} value={p.uuid}>
                      {displayPlayerName(p.username)} ({p.uuid.slice(0, 8)})
                    </option>
                  ))}
                </select>
                <input
                  type="text"
                  value={recipientUuid}
                  onChange={(e) => setRecipientUuid(e.target.value)}
                  placeholder={t('admin.mkt.compose.uuidPlaceholder')}
                  style={{
                    flex: '1 1 260px',
                    padding: '7px 10px',
                    borderRadius: 6,
                    border: '1px solid var(--frame)',
                    background: 'var(--surface-soft)',
                    color: 'var(--text)',
                    fontSize: 12,
                    fontFamily: 'monospace',
                  }}
                />
              </div>
            )}
          </div>

          {/* Coins & Message */}
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(220px, 1fr))', gap: 12 }}>
            <label style={{ display: 'flex', flexDirection: 'column', gap: 5, fontSize: 12, fontWeight: 600 }}>
              <span>{t('admin.mkt.compose.coinsLabel')}</span>
              <input
                type="number"
                min={0}
                max={1000000000}
                value={coinsInput}
                onChange={(e) => setCoinsInput(e.target.value)}
                placeholder="0"
                style={{
                  padding: '7px 10px',
                  borderRadius: 6,
                  border: '1px solid var(--frame)',
                  background: 'var(--surface-soft)',
                  color: 'var(--text)',
                  fontSize: 13,
                }}
              />
            </label>
            <label style={{ display: 'flex', flexDirection: 'column', gap: 5, fontSize: 12, fontWeight: 600 }}>
              <span>{t('admin.mkt.compose.messageLabel')}</span>
              <input
                type="text"
                maxLength={300}
                value={messageInput}
                onChange={(e) => setMessageInput(e.target.value)}
                placeholder={t('admin.mkt.compose.messagePlaceholder')}
                style={{
                  padding: '7px 10px',
                  borderRadius: 6,
                  border: '1px solid var(--frame)',
                  background: 'var(--surface-soft)',
                  color: 'var(--text)',
                  fontSize: 13,
                }}
              />
            </label>
          </div>

          {/* Item Builder */}
          <div
            style={{
              padding: 12,
              borderRadius: 8,
              border: '1px solid var(--line)',
              background: 'var(--surface-soft)',
              display: 'flex',
              flexDirection: 'column',
              gap: 10,
            }}
          >
            <label style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 13, fontWeight: 700, cursor: 'pointer' }}>
              <input
                type="checkbox"
                checked={attachItem}
                onChange={(e) => setAttachItem(e.target.checked)}
              />
              <span>{t('admin.mkt.compose.attachItem')}</span>
            </label>

            {attachItem && (
              <>
                <input
                  type="text"
                  value={itemSearch}
                  onChange={(e) => setItemSearch(e.target.value)}
                  placeholder={t('admin.mkt.compose.itemSearch')}
                  style={{
                    padding: '7px 10px',
                    borderRadius: 6,
                    border: '1px solid var(--frame)',
                    background: 'var(--surface)',
                    color: 'var(--text)',
                    fontSize: 12,
                  }}
                />

                {itemResults.length > 0 && (
                  <div
                    style={{
                      display: 'grid',
                      gridTemplateColumns: 'repeat(auto-fill, minmax(145px, 1fr))',
                      gap: 6,
                      maxHeight: 170,
                      overflowY: 'auto',
                      padding: 4,
                      background: 'var(--surface)',
                      borderRadius: 6,
                      border: '1px solid var(--line)',
                    }}
                  >
                    {itemResults.map((opt) => {
                      const activeItem = itemKey.trim().toLowerCase() === opt.key
                      return (
                        <button
                          key={opt.key}
                          type="button"
                          onClick={() => {
                            playSound('click')
                            setItemKey(opt.key)
                            setSelectedIcon(opt.icon)
                          }}
                          style={{
                            display: 'flex',
                            alignItems: 'center',
                            gap: 6,
                            padding: '5px 7px',
                            borderRadius: 5,
                            border: activeItem ? '1px solid var(--link)' : '1px solid var(--line)',
                            background: activeItem ? 'rgba(14, 165, 233, 0.16)' : 'var(--surface-soft)',
                            color: 'var(--text)',
                            cursor: 'pointer',
                            textAlign: 'left',
                            fontSize: 11,
                            minWidth: 0,
                          }}
                        >
                          <img src={opt.icon} alt="" style={{ width: 22, height: 22, objectFit: 'contain', flexShrink: 0 }} />
                          <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                            {localizedItemName(opt.key)}
                          </span>
                        </button>
                      )
                    })}
                  </div>
                )}

                <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(190px, 1fr))', gap: 10, alignItems: 'end' }}>
                  <label style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: 12, fontWeight: 600 }}>
                    <span>{t('admin.mkt.compose.itemKey')}</span>
                    <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                      {selectedIcon && (
                        <img src={selectedIcon} alt="" style={{ width: 28, height: 28, objectFit: 'contain', flexShrink: 0 }} />
                      )}
                      <input
                        type="text"
                        required={parcelItems.length === 0}
                        value={itemKey}
                        onChange={(e) => setItemKey(e.target.value)}
                        style={{
                          flex: 1,
                          minWidth: 0,
                          padding: '7px 10px',
                          borderRadius: 6,
                          border: '1px solid var(--frame)',
                          background: 'var(--surface)',
                          color: 'var(--text)',
                          fontSize: 12,
                          fontFamily: 'monospace',
                        }}
                      />
                    </div>
                  </label>

                  <label style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: 12, fontWeight: 600 }}>
                    <span>{t('admin.mkt.compose.itemAmount')}</span>
                    <input
                      type="number"
                      min={1}
                      max={100000}
                      value={itemAmount}
                      onChange={(e) => setItemAmount(Math.max(1, Math.min(100_000, Number(e.target.value) || 1)))}
                      style={{
                        padding: '7px 10px',
                        borderRadius: 6,
                        border: '1px solid var(--frame)',
                        background: 'var(--surface)',
                        color: 'var(--text)',
                        fontSize: 13,
                      }}
                    />
                  </label>

                  <label style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: 12, fontWeight: 600 }}>
                    <span>{t('admin.mkt.compose.itemName')}</span>
                    <input
                      type="text"
                      maxLength={100}
                      value={itemDisplayName}
                      onChange={(e) => setItemDisplayName(e.target.value)}
                      placeholder={t('admin.mkt.compose.itemNamePlaceholder')}
                      style={{
                        padding: '7px 10px',
                        borderRadius: 6,
                        border: '1px solid var(--frame)',
                        background: 'var(--surface)',
                        color: 'var(--text)',
                        fontSize: 13,
                      }}
                    />
                  </label>
                </div>

                {/* Enchantments list */}
                <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8 }}>
                    <strong style={{ fontSize: 12 }}>{t('admin.mkt.compose.enchantsTitle')}</strong>
                    <button
                      type="button"
                      className="btn btn-secondary btn-sm"
                      disabled={enchants.length >= 16}
                      onClick={() => {
                        playSound('click')
                        const fallbackKey = localizedEnchants[0]?.key ?? 'minecraft:unbreaking'
                        setEnchants((prev) => [...prev, { id: nextEnchantRowId, key: fallbackKey, level: 1 }])
                        setNextEnchantRowId((n) => n + 1)
                      }}
                    >
                      {t('admin.mkt.compose.addEnchant')}
                    </button>
                  </div>

                  {enchants.map((row) => (
                    <div key={row.id} style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
                      <select
                        value={row.key}
                        onChange={(e) =>
                          setEnchants((prev) =>
                            prev.map((item) => (item.id === row.id ? { ...item, key: e.target.value } : item)),
                          )
                        }
                        style={{
                          flex: '1 1 220px',
                          padding: '6px 10px',
                          borderRadius: 6,
                          border: '1px solid var(--frame)',
                          background: 'var(--surface)',
                          color: 'var(--text)',
                          fontSize: 12,
                        }}
                      >
                        {localizedEnchants.map((opt) => (
                          <option key={opt.key} value={opt.key}>
                            {opt.label} ({opt.key})
                          </option>
                        ))}
                      </select>
                      <input
                        type="number"
                        min={1}
                        max={10}
                        value={row.level}
                        onChange={(e) =>
                          setEnchants((prev) =>
                            prev.map((item) =>
                              item.id === row.id
                                ? { ...item, level: Math.max(1, Math.min(10, Number(e.target.value) || 1)) }
                                : item,
                            ),
                          )
                        }
                        style={{
                          width: 72,
                          padding: '6px 8px',
                          borderRadius: 6,
                          border: '1px solid var(--frame)',
                          background: 'var(--surface)',
                          color: 'var(--text)',
                          fontSize: 12,
                        }}
                      />
                      <button
                        type="button"
                        className="btn btn-danger btn-sm"
                        onClick={() => setEnchants((prev) => prev.filter((item) => item.id !== row.id))}
                      >
                        {t('admin.mkt.compose.removeEnchant')}
                      </button>
                    </div>
                  ))}
                </div>

                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 8, paddingTop: 4 }}>
                  <span style={{ fontSize: 11, color: 'var(--muted)' }}>
                    {t('admin.mkt.compose.parcelQueueHint', { count: parcelItems.length, max: 27 })}
                  </span>
                  <button
                    type="button"
                    className="btn btn-secondary btn-sm"
                    disabled={parcelItems.length >= 27 || !itemKey.trim()}
                    onClick={handleAddItemToParcel}
                  >
                    {t('admin.mkt.compose.addToParcel')}
                  </button>
                </div>

                {parcelItems.length > 0 && (
                  <div
                    style={{
                      display: 'flex',
                      flexDirection: 'column',
                      gap: 6,
                      padding: 8,
                      borderRadius: 6,
                      background: 'var(--surface)',
                      border: '1px solid var(--line)',
                    }}
                  >
                    <strong style={{ fontSize: 12 }}>{t('admin.mkt.compose.parcelItemsTitle', { count: parcelItems.length })}</strong>
                    {parcelItems.map((entry) => (
                      <div
                        key={entry.id}
                        style={{
                          display: 'flex',
                          justifyContent: 'space-between',
                          alignItems: 'center',
                          gap: 8,
                          padding: '5px 8px',
                          borderRadius: 5,
                          background: 'var(--surface-soft)',
                          border: '1px solid var(--line)',
                          fontSize: 12,
                        }}
                      >
                        <div style={{ display: 'flex', alignItems: 'center', gap: 8, minWidth: 0, flexWrap: 'wrap' }}>
                          {entry.icon && (
                            <img src={entry.icon} alt="" style={{ width: 22, height: 22, objectFit: 'contain', flexShrink: 0 }} />
                          )}
                          <strong>{localizedItemName(entry.key, entry.display_name)}</strong>
                          <span>×{formatNumber(locale, entry.amount)}</span>
                          {entry.enchantments && Object.keys(entry.enchantments).length > 0 && (
                            <span style={{ fontSize: 11, color: 'var(--muted)' }}>
                              [{Object.entries(entry.enchantments).map(([k, lvl]) => `${k.replace('minecraft:', '')} ${lvl}`).join(', ')}]
                            </span>
                          )}
                        </div>
                        <button
                          type="button"
                          className="btn btn-danger btn-sm"
                          onClick={() => {
                            playSound('click')
                            setParcelItems((prev) => prev.filter((x) => x.id !== entry.id))
                          }}
                        >
                          {t('admin.mkt.compose.removeFromParcel')}
                        </button>
                      </div>
                    ))}
                  </div>
                )}
              </>
            )}
          </div>

          <div style={{ display: 'flex', justifyContent: 'flex-end' }}>
            <button type="submit" className="btn btn-primary btn-sm" disabled={sendingParcel}>
              {sendingParcel ? t('admin.mkt.compose.sending') : t('admin.mkt.compose.sendBtn')}
            </button>
          </div>
        </form>
      )}

      {/* SUBTAB 3: MAIL PARCELS LOG */}
      {subTab === 'log' && (
        <section
          style={{
            background: 'var(--surface)',
            border: '1px solid var(--frame)',
            borderRadius: 8,
            padding: 14,
            display: 'flex',
            flexDirection: 'column',
            gap: 12,
          }}
        >
          <form
            onSubmit={(e) => {
              e.preventDefault()
              playSound('click')
              setAppliedLogQuery(logQuery.trim())
            }}
            style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}
          >
            <input
              type="text"
              value={logQuery}
              onChange={(e) => setLogQuery(e.target.value)}
              placeholder={t('admin.mkt.log.searchPlaceholder')}
              style={{
                flex: '1 1 220px',
                padding: '7px 12px',
                borderRadius: 6,
                border: '1px solid var(--frame)',
                background: 'var(--surface-soft)',
                color: 'var(--text)',
                fontSize: 13,
              }}
            />
            <select
              value={logSource}
              onChange={(e) => {
                playSound('click')
                setLogSource(e.target.value)
              }}
              style={{
                padding: '7px 10px',
                borderRadius: 6,
                border: '1px solid var(--frame)',
                background: 'var(--surface-soft)',
                color: 'var(--text)',
                fontSize: 12,
              }}
            >
              <option value="admin">{t('admin.mkt.log.sourceAdmin')}</option>
              <option value="all">{t('admin.mkt.log.sourceAll')}</option>
            </select>
            <select
              value={logStatus}
              onChange={(e) => {
                playSound('click')
                setLogStatus(e.target.value)
              }}
              style={{
                padding: '7px 10px',
                borderRadius: 6,
                border: '1px solid var(--frame)',
                background: 'var(--surface-soft)',
                color: 'var(--text)',
                fontSize: 12,
              }}
            >
              <option value="all">{t('admin.mkt.log.statusAll')}</option>
              <option value="pending">{t('admin.mkt.log.statusPending')}</option>
              <option value="claimed">{t('admin.mkt.log.statusClaimed')}</option>
              <option value="cancelled">{t('admin.mkt.log.statusCancelled')}</option>
            </select>
            <button type="submit" className="btn btn-primary btn-sm">
              {t('admin.inv.searchBtn')}
            </button>
          </form>

          {parcelsLoading ? (
            <div style={{ fontSize: 13, color: 'var(--muted)', padding: '12px 4px' }}>
              {t('admin.mkt.log.loading')}
            </div>
          ) : parcels.length === 0 ? (
            <div style={{ fontSize: 13, color: 'var(--muted)', padding: '12px 4px' }}>
              {t('admin.mkt.log.empty')}
            </div>
          ) : (
            <div style={{ overflowX: 'auto' }}>
              <table style={{ width: '100%', borderCollapse: 'collapse', fontSize: 12 }}>
                <thead>
                  <tr style={{ borderBottom: '1px solid var(--line)', textAlign: 'left', color: 'var(--muted)' }}>
                    <th style={{ padding: '7px 8px', whiteSpace: 'nowrap' }}>{t('admin.mkt.log.colTime')}</th>
                    <th style={{ padding: '7px 8px' }}>{t('admin.mkt.log.colRoute')}</th>
                    <th style={{ padding: '7px 8px' }}>{t('admin.mkt.log.colContents')}</th>
                    <th style={{ padding: '7px 8px' }}>{t('admin.mkt.log.colMessage')}</th>
                    <th style={{ padding: '7px 8px', whiteSpace: 'nowrap' }}>{t('admin.mkt.log.colStatus')}</th>
                    <th style={{ padding: '7px 8px', textAlign: 'right', whiteSpace: 'nowrap' }}>{t('admin.mkt.log.colAction')}</th>
                  </tr>
                </thead>
                <tbody>
                  {parcels.map((p) => {
                    const itemList = p.item?.items && p.item.items.length > 0
                      ? p.item.items
                      : p.item && p.quantity > 0
                        ? [{ ...p.item, amount: p.item.amount ?? p.quantity }]
                        : []
                    return (
                      <tr key={p.id} style={{ borderBottom: '1px solid var(--line)', verticalAlign: 'top' }}>
                        <td style={{ padding: '7px 8px', whiteSpace: 'nowrap', color: 'var(--muted)' }}>
                          <div>{formatDateTime(locale, p.created_at)}</div>
                          {p.claimed_at && (
                            <div style={{ fontSize: 11 }}>{formatDateTime(locale, p.claimed_at)}</div>
                          )}
                        </td>
                        <td style={{ padding: '7px 8px', whiteSpace: 'nowrap' }}>
                          {t('admin.mkt.log.route', {
                            sender: displayPlayerName(p.sender_username),
                            recipient: displayPlayerName(p.recipient_username),
                          })}
                        </td>
                        <td style={{ padding: '7px 8px' }}>
                          <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
                            {p.coins > 0 && (
                              <span>{t('admin.mkt.log.coins', { amount: formatNumber(locale, p.coins) })}</span>
                            )}
                            {itemList.map((entry, idx) => (
                              <span key={`${p.id}-item-${idx}`}>
                                {localizedItemName(entry.key, entry.display_name)} ×{formatNumber(locale, entry.amount)}
                                {entry.enchantments && Object.keys(entry.enchantments).length > 0 && (
                                  <span style={{ color: 'var(--muted)', marginLeft: 4 }}>
                                    [{Object.entries(entry.enchantments).map(([k, lvl]) => `${k.replace('minecraft:', '')} ${lvl}`).join(', ')}]
                                  </span>
                                )}
                              </span>
                            ))}
                            {p.coins === 0 && itemList.length === 0 && <span style={{ color: 'var(--muted)' }}>—</span>}
                          </div>
                        </td>
                        <td style={{ padding: '7px 8px', color: 'var(--muted)', maxWidth: 240, overflowWrap: 'anywhere' }}>
                          {p.message || '—'}
                        </td>
                        <td style={{ padding: '7px 8px', whiteSpace: 'nowrap' }}>
                          <span
                            className="aero-badge"
                            data-tone={p.status === 'pending' ? 'warn' : p.status === 'claimed' ? 'ok' : undefined}
                            style={{ fontSize: 10 }}
                          >
                            {p.status}
                          </span>
                        </td>
                        <td style={{ padding: '7px 8px', textAlign: 'right', whiteSpace: 'nowrap' }}>
                          {p.status === 'pending' ? (
                            <button
                              type="button"
                              className="btn btn-danger btn-sm"
                              disabled={cancellingId === p.id}
                              onClick={() => void handleCancelParcel(p)}
                            >
                              {t('admin.mkt.log.cancelBtn')}
                            </button>
                          ) : (
                            <span style={{ color: 'var(--muted)' }}>—</span>
                          )}
                        </td>
                      </tr>
                    )
                  })}
                </tbody>
              </table>
            </div>
          )}
        </section>
      )}
    </div>
  )
}
