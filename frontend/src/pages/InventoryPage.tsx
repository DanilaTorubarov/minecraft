import { useEffect, useId, useRef, useState, type FormEvent } from 'react'
import {
  ApiError,
  getMarketQuote,
  type MarketQuote,
  sendInventoryToMarket,
  getPlayerInventory,
  type InventorySlot,
  type InventoryView,
  sendParcel,
} from '../lib/api'
import ItemBubble from '../components/ItemBubble'
import { getCustomItemIcon } from '../lib/customIconSources'
import {
  durabilityParts,
  enchantmentList,
  itemName,
  matchesInventoryFilter,
  summarizeInventorySlots,
  type InventoryFilter,
} from '../lib/inventory'
import { invalidateServerData } from '../lib/serverData'
import { playSound } from '../lib/sounds'
import { useI18n } from '../lib/useI18n'
import sidebarIcon from '../assets/icons/vista-sidebar-1.png'
import marketIcon from '../assets/icons/vista-marketplace.png'
import mailIcon from '../assets/icons/vista-messenger.png'

export default function InventoryPage({
  uuid,
  username,
  visible,
}: {
  uuid: string
  username: string
  visible: boolean
}) {
  const { t } = useI18n()
  const [inventory, setInventory] = useState<InventoryView | null>(null)
  const [loadError, setLoadError] = useState('')
  const [version, setVersion] = useState(0)
  const [selected, setSelected] = useState<{ index: number; item: NonNullable<InventorySlot> } | null>(null)
  const [submitting, setSubmitting] = useState(false)
  const [actionMessage, setActionMessage] = useState('')
  const [actionError, setActionError] = useState('')
  const [actionType, setActionType] = useState<'market' | 'parcel'>('market')
  const [filter, setFilter] = useState<InventoryFilter>('all')
  const [searchQuery, setSearchQuery] = useState('')
  const [quantity, setQuantity] = useState('1')
  const [unitPrice, setUnitPrice] = useState('')
  const [lotPrice, setLotPrice] = useState('')
  const [parcelRecipient, setParcelRecipient] = useState('')
  const [parcelCoins, setParcelCoins] = useState('')
  const [parcelMessage, setParcelMessage] = useState('')
  const [quote, setQuote] = useState<{ key: string; value: MarketQuote } | null>(null)

  const quoteKey = JSON.stringify([quantity, unitPrice, lotPrice])
  const currentQuote = quote?.key === quoteKey ? quote.value : null

  useEffect(() => {
    if (!selected || (!unitPrice && !lotPrice)) return
    let active = true
    const timer = window.setTimeout(() => {
      void getMarketQuote({
        quantity: Number(quantity),
        unit_price: unitPrice ? Number(unitPrice) : null,
        lot_price: lotPrice ? Number(lotPrice) : null,
      })
        .then((value) => {
          if (active) setQuote({ key: quoteKey, value })
        })
        .catch(() => {
          if (active) setQuote(null)
        })
    }, 250)
    return () => {
      active = false
      window.clearTimeout(timer)
    }
  }, [selected, quantity, unitPrice, lotPrice, quoteKey, version])

  const selectionId = useId()
  const selectionHeading = useRef<HTMLHeadingElement>(null)
  const returnFocus = useRef<HTMLElement | null>(null)

  useEffect(() => {
    if (selected) selectionHeading.current?.focus()
  }, [selected])

  const select = (index: number) => {
    const item = inventory?.slots?.[index]
    if (!item) return
    playSound('click')
    returnFocus.current = document.activeElement as HTMLElement
    setQuantity(String(item.amount))
    setUnitPrice('')
    setLotPrice('')
    setSelected({ index, item })
    setActionError('')
    setActionMessage('')
    setActionType('market')
    setParcelRecipient('')
    setParcelCoins('')
    setParcelMessage('')
  }

  const dismiss = () => {
    setSelected(null)
    returnFocus.current?.focus()
  }

  const sendAsParcel = async (event: FormEvent) => {
    event.preventDefault()
    if (!selected?.item.fingerprint || submitting) return
    if (!parcelRecipient.trim()) {
      setActionError('Enter a recipient player username.')
      return
    }
    const qty = Number(quantity)
    if (isNaN(qty) || qty < 1 || qty > selected.item.amount) {
      setActionError('Enter a valid quantity.')
      return
    }
    const extraCoins = parcelCoins.trim() ? Number(parcelCoins) : 0
    if (isNaN(extraCoins) || extraCoins < 0) {
      setActionError('Enter a valid coin amount.')
      return
    }
    setSubmitting(true)
    setActionError('')
    try {
      await sendParcel({
        sender_uuid: uuid,
        recipient_username: parcelRecipient.trim(),
        slot: selected.index,
        fingerprint: selected.item.fingerprint,
        quantity: qty,
        coins: extraCoins,
        message: parcelMessage.trim() || undefined,
      })
      playSound('done')
      invalidateServerData('stats')
      setActionMessage(
        `Parcel sent to ${parcelRecipient.trim()}! When they log into Minecraft, they will see: You received a delivery from ${username}! Type /mail claim.`,
      )
      dismiss()
    } catch (error) {
      playSound('click')
      setActionError(
        error instanceof ApiError && error.status === 404
          ? 'Recipient player not found. Make sure the username has joined the server.'
          : error instanceof ApiError && error.status === 422
            ? 'Insufficient coins to send this parcel.'
            : error instanceof ApiError && error.status === 409
              ? 'The stack changed or another transfer is pending. Refresh and try again.'
              : 'Could not send parcel. Check connection and try again.',
      )
    } finally {
      setSubmitting(false)
      setVersion((value) => value + 1)
    }
  }

  const sendToMarket = async (event: FormEvent) => {
    event.preventDefault()
    if (!selected?.item.fingerprint || !currentQuote || submitting) return
    setSubmitting(true)
    setActionError('')
    try {
      await sendInventoryToMarket(uuid, {
        expected_commission_bps: currentQuote.commission_bps,
        slot: selected.index,
        fingerprint: selected.item.fingerprint,
        quantity: Number(quantity),
        unit_price: unitPrice ? Number(unitPrice) : null,
        lot_price: lotPrice ? Number(lotPrice) : null,
      })
      playSound('done')
      setActionMessage(
        'Transfer requested. Your listing appears after the game server confirms the items were sent.',
      )
      dismiss()
    } catch (error) {
      setActionError(
        error instanceof ApiError && error.status === 412
          ? 'The commission changed. Review the refreshed proceeds and submit again.'
          : error instanceof ApiError && error.status === 409
            ? 'The stack changed or another inventory transfer is pending. Refresh and select the item again.'
            : error instanceof ApiError && error.status === 429
              ? 'You have reached the limit of 100 active listings for this player. Finish or cancel a listing first.'
              : 'Could not confirm the transfer request. Refresh before trying again.',
      )
    } finally {
      setSubmitting(false)
      setVersion((value) => value + 1)
    }
  }

  useEffect(() => {
    if (!visible) return
    let active = true
    let pending = false
    const refresh = async () => {
      if (pending || document.visibilityState !== 'visible') return
      pending = true
      try {
        const found = await getPlayerInventory(uuid)
        if (active) {
          setInventory(found)
          setLoadError('')
          if (found.marketplace) setActionMessage('')
        }
      } catch {
        if (active) setLoadError('Could not load this player’s inventory. Try again.')
      } finally {
        pending = false
      }
    }
    void refresh()
    const timer = window.setInterval(() => {
      void refresh()
    }, 5000)
    return () => {
      active = false
      window.clearInterval(timer)
    }
  }, [uuid, visible, version])

  const slots = inventory?.slots ?? null
  const updatedAt = inventory?.updated_at
  const updatedText = updatedAt
    ? new Date(updatedAt).toLocaleString(undefined, {
        day: 'numeric',
        month: 'short',
        year: 'numeric',
        hour: '2-digit',
        minute: '2-digit',
      })
    : null
  const telemetry = summarizeInventorySlots(slots)
  const capacityPct = Math.min(100, Math.round((telemetry.occupiedSlots / telemetry.totalSlots) * 100))
  const hasFilter = filter !== 'all' || searchQuery.trim() !== ''
  const isDimmed = (slot: InventorySlot) =>
    hasFilter && (slot === null || !matchesInventoryFilter(slot, filter, searchQuery))

  const slotLocationTag = (index: number) => {
    if (index === 39) return t('inv.armor.helmet')
    if (index === 38) return t('inv.armor.chestplate')
    if (index === 37) return t('inv.armor.leggings')
    if (index === 36) return t('inv.armor.boots')
    if (index === 40) return t('inv.armor.offhand')
    if (index >= 0 && index <= 8) return t('inv.slotTag.hotbar', { num: index + 1 })
    return t('inv.slotTag.storage', { num: index - 8 })
  }

  const selectedWear = selected ? durabilityParts(selected.item) : null
  const selectedEnchants = selected ? enchantmentList(selected.item) : []
  const selectedCustomIcon = selected ? getCustomItemIcon(selected.item) : null
  const selectedPreviewSrc = selected
    ? selectedCustomIcon ?? selected.item.icon ?? sidebarIcon
    : sidebarIcon

  return (
    <div className="inv-shell">
      <header className="inv-hero">
        <div className="inv-hero-top">
          <div className="inv-hero-id">
            <img className="inv-hero-icon" src={sidebarIcon} alt="" />
            <div>
              <div className="inv-hero-title-row">
                <h1>{t('inv.title')}</h1>
                <span className="inv-sync-pill">
                  {updatedText ? t('inv.lastSeen', { time: updatedText }) : t('inv.awaitingSync')}
                </span>
              </div>
              <p className="page-sub">{t('inv.subtitle', { username })}</p>
            </div>
          </div>

          <div className="inv-hero-stats">
            {slots !== null && (
              <div className="inv-capacity-card">
                <div className="inv-capacity-text">
                  <strong>
                    {t('inv.occupiedSlots', {
                      used: telemetry.occupiedSlots,
                      total: telemetry.totalSlots,
                    })}
                  </strong>
                  <span>{t('inv.totalItems', { count: telemetry.totalItems })}</span>
                </div>
                <div className="inv-liquid-track" aria-hidden="true">
                  <div className="inv-liquid-fill" style={{ width: `${capacityPct}%` }} />
                </div>
              </div>
            )}
            <button
              type="button"
              className="btn btn-secondary"
              onClick={() => {
                playSound('click')
                setVersion((v) => v + 1)
              }}
            >
              {t('inv.refresh')}
            </button>
          </div>
        </div>

        {slots !== null && (
          <div className="inv-controls">
            <div className="inv-search-wrap">
              <svg
                className="inv-search-ico"
                viewBox="0 0 20 20"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.8"
                aria-hidden="true"
              >
                <circle cx="9" cy="9" r="5.5" />
                <path d="M13.5 13.5L17 17" strokeLinecap="round" />
              </svg>
              <input
                type="search"
                className="inv-search-input"
                value={searchQuery}
                onChange={(event) => setSearchQuery(event.target.value)}
                placeholder={t('inv.searchPlaceholder')}
                aria-label={t('inv.searchPlaceholder')}
              />
            </div>

            <div className="inv-filter-pills" role="group" aria-label="Inventory filters">
              <button
                type="button"
                className="inv-filter-pill"
                aria-pressed={filter === 'all'}
                onClick={() => setFilter('all')}
              >
                {t('inv.filter.all')}
              </button>
              <button
                type="button"
                className="inv-filter-pill"
                aria-pressed={filter === 'gear'}
                onClick={() => setFilter('gear')}
              >
                {t('inv.filter.gear')}
              </button>
              <button
                type="button"
                className="inv-filter-pill"
                aria-pressed={filter === 'enchanted'}
                onClick={() => setFilter('enchanted')}
              >
                <span>{t('inv.filter.enchanted')}</span>
                {telemetry.enchantedCount > 0 && (
                  <span className="inv-filter-count">{telemetry.enchantedCount}</span>
                )}
              </button>
              <button
                type="button"
                className="inv-filter-pill"
                aria-pressed={filter === 'damaged'}
                onClick={() => setFilter('damaged')}
              >
                <span>{t('inv.filter.damaged')}</span>
                {telemetry.damagedCount > 0 && (
                  <span className="inv-filter-count">{telemetry.damagedCount}</span>
                )}
              </button>
              {hasFilter && (
                <button
                  type="button"
                  className="btn btn-quiet"
                  style={{ minHeight: '28px', padding: '2px 10px', fontSize: '12px' }}
                  onClick={() => {
                    setFilter('all')
                    setSearchQuery('')
                  }}
                >
                  {t('inv.clearFilter')}
                </button>
              )}
            </div>
          </div>
        )}
      </header>

      <div aria-live="polite">
        {actionMessage ? (
          <p className="note">{actionMessage}</p>
        ) : inventory?.marketplace?.status === 'pending' ? (
          <p className="note">
            Sending items to Marketplace. Waiting for the game server; the player can stay offline.
          </p>
        ) : inventory?.marketplace?.status === 'active' ? (
          <p className="note" data-tone="success">
            The game server confirmed the transfer. Your items are on Marketplace.
          </p>
        ) : inventory?.marketplace?.status === 'conflict' ? (
          <p className="note">
            The stack changed or could not be transferred. Nothing was sent. Refresh and select it again.
          </p>
        ) : null}
      </div>

      {loadError !== '' && (
        <div className="note" data-tone="error" role="alert">
          <p>{loadError}</p>
          <button className="btn" onClick={() => setVersion((value) => value + 1)}>
            {t('inv.retry')}
          </button>
        </div>
      )}

      {!loadError && inventory === null && <p className="loading">{t('inv.loading')}</p>}

      {!loadError && inventory !== null && slots === null && (
        <p className="note">{t('inv.noSnapshot')}</p>
      )}

      {slots !== null && (
        <div className="inv-workspace">
          <div className="inv-trays">
            <section className="inv-tray inv-tray-equipment" aria-labelledby="inventory-equipment">
              <div className="inv-tray-head">
                <h2 className="inv-section-title" id="inventory-equipment">
                  {t('inv.section.equipment')}
                </h2>
                <span className="inv-section-meta">
                  {t('inv.equippedBadge', { count: telemetry.equippedCount })}
                </span>
              </div>
              <div className="inv-equipment-row">
                <div className="inv-equipment-armor">
                  <ItemBubble
                    onSelect={() => select(39)}
                    slot={slots[39] ?? null}
                    label={t('inv.armor.helmet')}
                    slotKind="helmet"
                    selected={selected?.index === 39}
                    dimmed={isDimmed(slots[39] ?? null)}
                  />
                  <ItemBubble
                    onSelect={() => select(38)}
                    slot={slots[38] ?? null}
                    label={t('inv.armor.chestplate')}
                    slotKind="chestplate"
                    selected={selected?.index === 38}
                    dimmed={isDimmed(slots[38] ?? null)}
                  />
                  <ItemBubble
                    onSelect={() => select(37)}
                    slot={slots[37] ?? null}
                    label={t('inv.armor.leggings')}
                    slotKind="leggings"
                    selected={selected?.index === 37}
                    dimmed={isDimmed(slots[37] ?? null)}
                  />
                  <ItemBubble
                    onSelect={() => select(36)}
                    slot={slots[36] ?? null}
                    label={t('inv.armor.boots')}
                    slotKind="boots"
                    selected={selected?.index === 36}
                    dimmed={isDimmed(slots[36] ?? null)}
                  />
                </div>
                <div className="inv-equipment-sep" aria-hidden="true" />
                <div className="inv-equipment-hand">
                  <ItemBubble
                    onSelect={() => select(40)}
                    slot={slots[40] ?? null}
                    label={t('inv.armor.offhand')}
                    slotKind="offhand"
                    selected={selected?.index === 40}
                    dimmed={isDimmed(slots[40] ?? null)}
                  />
                </div>
              </div>
            </section>

            <section className="inv-tray inv-tray-storage" aria-labelledby="inventory-main">
              <div className="inv-tray-head">
                <h2 className="inv-section-title" id="inventory-main">
                  {t('inv.section.main')}
                </h2>
                <span className="inv-section-meta">{t('inv.section.mainMeta')}</span>
              </div>
              <div className="inv-grid inv-main-grid">
                {slots.slice(9, 36).map((slot, index) => (
                  <ItemBubble
                    key={`main-${index}`}
                    slot={slot}
                    onSelect={() => select(index + 9)}
                    selected={selected?.index === index + 9}
                    dimmed={isDimmed(slot)}
                  />
                ))}
              </div>

              <div className="inv-tray-divider" aria-hidden="true" />

              <div className="inv-tray-head">
                <h2 className="inv-section-title" id="inventory-hotbar">
                  {t('inv.section.hotbar')}
                </h2>
                <span className="inv-section-meta">{t('inv.section.hotbarMeta')}</span>
              </div>
              <div className="inv-grid inv-main-grid" aria-labelledby="inventory-hotbar">
                {slots.slice(0, 9).map((slot, index) => (
                  <ItemBubble
                    key={`hotbar-${index}`}
                    slot={slot}
                    badgeIndex={index + 1}
                    onSelect={() => select(index)}
                    selected={selected?.index === index}
                    dimmed={isDimmed(slot)}
                  />
                ))}
              </div>
            </section>
          </div>

          <aside className="inv-inspector-col">
            {selected ? (
              <form
                key={selected.index}
                className="inv-inspector-card inv-selection"
                aria-labelledby={selectionId}
                onSubmit={(event) => {
                  if (actionType === 'market') void sendToMarket(event)
                  else void sendAsParcel(event)
                }}
                onKeyDown={(event) => {
                  if (event.key === 'Escape' && !submitting) {
                    event.stopPropagation()
                    dismiss()
                  }
                }}
              >
                <div className="inv-inspector-head">
                  <div
                    className={`inv-bubble inv-preview-tile${selectedEnchants.length > 0 ? ' inv-enchanted' : ''}`}
                    aria-hidden="true"
                  >
                    <img
                      className="inv-icon"
                      src={selectedPreviewSrc}
                      alt=""
                      draggable={false}
                      style={selectedCustomIcon ? { imageRendering: 'pixelated' } : undefined}
                    />
                  </div>
                  <div className="inv-inspector-head-meta">
                    <span className="inv-slot-tag">{slotLocationTag(selected.index)}</span>
                    <h2 id={selectionId} ref={selectionHeading} tabIndex={-1}>
                      {itemName(selected.item)}
                    </h2>
                  </div>
                  <button
                    type="button"
                    className="inv-close-btn"
                    onClick={dismiss}
                    disabled={submitting}
                    aria-label={t('inv.cancel')}
                    title={t('inv.cancel')}
                  >
                    ×
                  </button>
                </div>

                <div className="inv-meta-grid">
                  <div className="inv-meta-row">
                    <span>{t('inv.inspector.stackSize')}</span>
                    <strong>×{selected.item.amount}</strong>
                  </div>
                  {selectedWear && (
                    <div className="inv-meta-row">
                      <span>{t('inv.inspector.durability')}</span>
                      <strong>
                        {selectedWear.remaining} / {selectedWear.max}
                      </strong>
                    </div>
                  )}
                  {selectedEnchants.length > 0 && (
                    <div style={{ display: 'grid', gap: 5 }}>
                      <span style={{ fontSize: 12, color: 'var(--muted)' }}>
                        {t('inv.inspector.enchantments')}
                      </span>
                      <div className="inv-ench-chips">
                        {selectedEnchants.map((ench) => (
                          <span key={ench.name} className="inv-ench-chip">
                            {ench.name} {ench.level}
                          </span>
                        ))}
                      </div>
                    </div>
                  )}
                </div>

                <div className="aero-tabs" role="tablist" aria-label="Item action">
                  <button
                    type="button"
                    role="tab"
                    aria-selected={actionType === 'market'}
                    className="aero-tab"
                    style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}
                    onClick={() => {
                      setActionType('market')
                      setActionError('')
                    }}
                  >
                    <img className="inv-tab-ico" src={marketIcon} alt="" />
                    <span>{t('inv.tab.market')}</span>
                  </button>
                  <button
                    type="button"
                    role="tab"
                    aria-selected={actionType === 'parcel'}
                    className="aero-tab"
                    style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}
                    onClick={() => {
                      setActionType('parcel')
                      setActionError('')
                    }}
                  >
                    <img className="inv-tab-ico" src={mailIcon} alt="" />
                    <span>{t('inv.tab.parcel')}</span>
                  </button>
                </div>

                {actionType === 'market' ? (
                  <>
                    <p style={{ fontSize: 12, color: 'var(--muted)' }}>
                      {t('inv.market.hint', { username })}
                    </p>
                    <div className="market-fields" style={{ marginBlock: 4 }}>
                      <label>
                        {t('inv.market.qty')}
                        <input
                          type="number"
                          min="1"
                          max={selected.item.amount}
                          step="1"
                          required
                          value={quantity}
                          onChange={(event) => setQuantity(event.target.value)}
                        />
                      </label>
                      <label>
                        {t('inv.market.unitPrice')}
                        <input
                          type="number"
                          min="1"
                          max="1000000000"
                          step="1"
                          value={unitPrice}
                          onChange={(event) => setUnitPrice(event.target.value)}
                          placeholder={t('inv.market.optional')}
                        />
                      </label>
                      <label>
                        {t('inv.market.lotPrice')}
                        <input
                          type="number"
                          min="1"
                          max="1000000000"
                          step="1"
                          value={lotPrice}
                          onChange={(event) => setLotPrice(event.target.value)}
                          placeholder={t('inv.market.optional')}
                        />
                      </label>
                    </div>
                    <p style={{ fontSize: 12, color: 'var(--muted)' }}>{t('inv.market.priceHint')}</p>
                    {!selected.item.fingerprint && (
                      <p className="note" data-tone="error">
                        This snapshot has no item fingerprint. Close and re-select after refresh.
                      </p>
                    )}
                    {(unitPrice || lotPrice) && (
                      <div className="inv-meta-grid" aria-live="polite">
                        {currentQuote ? (
                          <>
                            <span style={{ fontSize: 12, color: 'var(--muted)' }}>
                              {t('inv.market.commission', {
                                rate: currentQuote.commission_bps / 100,
                              })}
                            </span>
                            {currentQuote.unit && (
                              <strong style={{ fontSize: 12 }}>
                                {t('inv.market.unitProceeds', {
                                  proceeds: currentQuote.unit.proceeds.toLocaleString(),
                                  fee: currentQuote.unit.fee.toLocaleString(),
                                })}
                              </strong>
                            )}
                            {currentQuote.lot && (
                              <strong style={{ fontSize: 12 }}>
                                {t('inv.market.lotProceeds', {
                                  proceeds: currentQuote.lot.proceeds.toLocaleString(),
                                  fee: currentQuote.lot.fee.toLocaleString(),
                                })}
                              </strong>
                            )}
                          </>
                        ) : (
                          <span style={{ fontSize: 12, color: 'var(--muted)' }}>
                            Enter valid prices to load seller proceeds.{' '}
                            <button
                              type="button"
                              className="btn btn-quiet"
                              onClick={() => setVersion((value) => value + 1)}
                            >
                              {t('inv.retry')}
                            </button>
                          </span>
                        )}
                      </div>
                    )}
                    <div className="inv-actions">
                      <button
                        type="submit"
                        className="btn btn-primary"
                        disabled={
                          submitting ||
                          !currentQuote ||
                          !selected.item.fingerprint ||
                          (!unitPrice && !lotPrice) ||
                          inventory?.marketplace?.status === 'pending'
                        }
                      >
                        {submitting ? t('inv.market.submitting') : t('inv.market.submit')}
                      </button>
                      <button type="button" className="btn" disabled={submitting} onClick={dismiss}>
                        {t('inv.cancel')}
                      </button>
                    </div>
                  </>
                ) : (
                  <>
                    <p style={{ fontSize: 12, color: 'var(--muted)' }}>{t('inv.parcel.hint')}</p>
                    <div className="market-fields" style={{ marginBlock: 4 }}>
                      <label>
                        {t('inv.parcel.recipient')}
                        <input
                          type="text"
                          required
                          maxLength={32}
                          placeholder="e.g. Danila"
                          value={parcelRecipient}
                          onChange={(event) => setParcelRecipient(event.target.value)}
                        />
                      </label>
                      <label>
                        {t('inv.market.qty')}
                        <input
                          type="number"
                          min="1"
                          max={selected.item.amount}
                          step="1"
                          required
                          value={quantity}
                          onChange={(event) => setQuantity(event.target.value)}
                        />
                      </label>
                      <label>
                        {t('inv.parcel.coins')}
                        <input
                          type="number"
                          min="0"
                          placeholder="0"
                          value={parcelCoins}
                          onChange={(event) => setParcelCoins(event.target.value)}
                        />
                      </label>
                    </div>
                    <label style={{ display: 'grid', gap: '4px', fontSize: 13, fontWeight: 600 }}>
                      {t('inv.parcel.note')}
                      <input
                        type="text"
                        maxLength={256}
                        placeholder={t('inv.parcel.notePlaceholder')}
                        value={parcelMessage}
                        onChange={(event) => setParcelMessage(event.target.value)}
                      />
                    </label>
                    <div className="inv-actions">
                      <button
                        type="submit"
                        className="btn btn-primary"
                        disabled={submitting || !selected.item.fingerprint || !parcelRecipient.trim()}
                      >
                        {submitting ? t('inv.parcel.submitting') : t('inv.parcel.submit')}
                      </button>
                      <button type="button" className="btn" disabled={submitting} onClick={dismiss}>
                        {t('inv.cancel')}
                      </button>
                    </div>
                  </>
                )}
                {actionError && (
                  <p className="note" data-tone="error" role="alert">
                    {actionError}
                  </p>
                )}
              </form>
            ) : (
              <div className="inv-inspector-empty">
                <div className="inv-inspector-empty-icons">
                  <img src={marketIcon} alt="" />
                  <img src={mailIcon} alt="" />
                </div>
                <h2>{t('inv.inspector.emptyTitle')}</h2>
                <p>{t('inv.inspector.emptyBody')}</p>
                <div className="inv-meta-grid">
                  <span style={{ fontSize: 12, fontWeight: 700 }}>{t('inv.inspector.summaryTitle')}</span>
                  <div className="inv-meta-row">
                    <span>{t('inv.inspector.summaryUsed')}</span>
                    <strong>
                      {telemetry.occupiedSlots} / {telemetry.totalSlots}
                    </strong>
                  </div>
                  <div className="inv-meta-row">
                    <span>{t('inv.inspector.summaryEnchanted')}</span>
                    <strong>{telemetry.enchantedCount}</strong>
                  </div>
                  <div className="inv-meta-row">
                    <span>{t('inv.inspector.summaryWorn')}</span>
                    <strong>{telemetry.damagedCount}</strong>
                  </div>
                </div>
              </div>
            )}
          </aside>
        </div>
      )}
    </div>
  )
}
