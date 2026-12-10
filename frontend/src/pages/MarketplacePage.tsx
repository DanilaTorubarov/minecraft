import { useEffect, useId, useRef, useState } from 'react'
import {
  ApiError,
  buyMarketListing,
  cancelMarketListing,
  getEconomyHistory,
  getMarketplace,
  giftMarketListing,
  type EconomyHistoryEntry,
  type MarketListing,
  type MarketPurchase,
  type MarketView,
  type StatsAccount,
} from '../lib/api'
import {
  filterAndSortListings,
  formatEconomyReason,
  type MarketCategory,
  type MarketSort,
} from '../lib/marketplace'
import ItemBubble from '../components/ItemBubble'
import { formatDateTime, formatNumber, plural } from '../lib/i18n'
import { durabilityText, itemName, slotDescription } from '../lib/inventory'
import { formatCoinsLabel } from '../lib/minigames'
import { displayPlayerName } from '../lib/playerName'
import { invalidateServerData } from '../lib/serverData'
import { playSound } from '../lib/sounds'
import { useI18n } from '../lib/useI18n'

const CATEGORY_OPTIONS: { id: MarketCategory; key: string }[] = [
  { id: 'all', key: 'market.cat.all' },
  { id: 'fuel', key: 'market.cat.fuel' },
  { id: 'tools', key: 'market.cat.tools' },
  { id: 'armor', key: 'market.cat.armor' },
  { id: 'blocks', key: 'market.cat.blocks' },
  { id: 'other', key: 'market.cat.other' },
]

export default function MarketplacePage({
  visible,
  accounts,
  onOpenInventory,
  initialSearch = null,
  onOpenProfile,
}: {
  visible: boolean
  accounts: StatsAccount[]
  onOpenInventory: (uuid: string) => void
  initialSearch?: { query: string; activation: number } | null
  onOpenProfile?: (identifier: string) => void
}) {
  const { locale, t } = useI18n()
  const [market, setMarket] = useState<MarketView | null>(null)
  const [loadError, setLoadError] = useState('')
  const [version, setVersion] = useState(0)
  const [search, setSearch] = useState(initialSearch?.query ?? '')
  const [cursors, setCursors] = useState<string[]>([])
  const cursor = cursors.at(-1)
  const [viewMode, setViewMode] = useState<'all' | 'mine' | 'history'>('all')
  const mine = viewMode === 'mine'
  const [category, setCategory] = useState<MarketCategory>('all')
  const [sort, setSort] = useState<MarketSort>('newest')
  const [ledgerFilter, setLedgerFilter] = useState<'all' | 'pocket' | 'bank'>('all')
  const [history, setHistory] = useState<EconomyHistoryEntry[] | null>(null)
  const [historyLoading, setHistoryLoading] = useState(false)
  const [historyError, setHistoryError] = useState('')
  const [historyRefreshKey, setHistoryRefreshKey] = useState(0)
  const [seenSearchActivation, setSeenSearchActivation] = useState(initialSearch?.activation ?? 0)
  if (initialSearch && initialSearch.activation !== seenSearchActivation) {
    setSeenSearchActivation(initialSearch.activation)
    setViewMode('all')
    setCategory('all')
    setCursors([])
    setSearch(initialSearch.query)
  }
  const [selection, setSelection] = useState<MarketListing | null>(null)
  const [buyer, setBuyer] = useState('')
  const [quantity, setQuantity] = useState('1')
  const [pricing, setPricing] = useState<'unit' | 'lot'>('unit')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [message, setMessage] = useState('')
  const [isGift, setIsGift] = useState(false)
  const [giftRecipient, setGiftRecipient] = useState('')
  const [giftMessage, setGiftMessage] = useState('')
  // Keep a failed network request's ID and exact quote for a safe retry, even if
  // the server committed it before the connection was lost.
  const [purchase, setPurchase] = useState<{ id: string; body: MarketPurchase } | null>(null)
  const heading = useRef<HTMLHeadingElement>(null)
  const returnFocus = useRef<HTMLElement | null>(null)
  const formId = useId()
  useEffect(() => { if (selection) heading.current?.focus() }, [selection])
  useEffect(() => {
    if (!visible) return
    let active = true, pending = false
    const refresh = async () => {
      if (pending || document.visibilityState !== 'visible') return
      pending = true
      try { const found = await getMarketplace({ mine, q: search, cursor }); if (active) { setMarket(found); setLoadError('') } }
      catch { if (active) setLoadError(t('market.errLoad')) }
      finally { pending = false }
    }
    void refresh()
    const timer = window.setInterval(() => { void refresh() }, 5000)
    const focus = () => { void refresh() }
    window.addEventListener('focus', focus)
    document.addEventListener('visibilitychange', focus)
    return () => { active = false; window.clearInterval(timer); window.removeEventListener('focus', focus); document.removeEventListener('visibilitychange', focus) }
  }, [visible, version, mine, search, cursor, t])

  useEffect(() => {
    if (!visible || viewMode !== 'history') return
    let active = true
    const load = async () => {
      try {
        const entries = await getEconomyHistory({ limit: 50, ledger: ledgerFilter })
        if (!active) return
        setHistory(entries)
        setHistoryError('')
      } catch {
        if (active) setHistoryError(t('market.errHistoryLoad'))
      } finally {
        if (active) setHistoryLoading(false)
      }
    }
    void load()
    return () => { active = false }
  }, [visible, viewMode, ledgerFilter, historyRefreshKey, version, t])
  const selected = purchase ? selection : market?.listings.find((listing) => listing.id === selection?.id) ?? selection
  const buyerAccount = accounts.find((account) => account.uuid === buyer) ?? accounts[0]
  const buyerPending = market?.deliveries.filter((d) => d.username === buyerAccount?.username && d.status === 'pending').length ?? 0
  const buyerQueueFull = !isGift && buyerPending >= 5
  const sellerPending = selected?.mine ? (market?.deliveries.filter((d) => d.username === selected.seller && d.status === 'pending').length ?? 0) : 0
  const sellerQueueFull = sellerPending >= 5
  const amount = pricing === 'lot' ? selected?.remaining ?? 0 : Number(quantity)
  const total = selected ? pricing === 'lot' ? selected.lot_price : selected.unit_price === null ? null : selected.unit_price * amount : null
  const valid = selected?.status === 'active' && amount >= 1 && amount <= selected.remaining && Number.isInteger(amount) && total !== null
  const choose = (listing: MarketListing) => {
    returnFocus.current = document.activeElement as HTMLElement
    setSelection(listing); setQuantity('1'); setPricing(listing.unit_price !== null ? 'unit' : 'lot'); setError(''); setMessage(''); setPurchase(null); setIsGift(false); setGiftRecipient(''); setGiftMessage('')
  }
  const dismiss = () => { setSelection(null); setPurchase(null); returnFocus.current?.focus() }
  const trade = async (cancel = false) => {
    if (!selected || busy || (!cancel && !buyerAccount)) return
    if (!cancel && isGift && !giftRecipient.trim()) {
      setError(t('market.errGiftRecipient'))
      return
    }
    setBusy(true); setError(''); setMessage('')
    try {
      if (cancel) await cancelMarketListing(selected.id)
      else if (isGift) {
        if (!valid || total === null) return
        await giftMarketListing(selected.id, {
          buyer_uuid: buyerAccount.uuid,
          recipient_username: giftRecipient.trim(),
          request_id: crypto.randomUUID(),
          quantity: amount,
          pricing,
          expected_total: total,
          expected_remaining: selected.remaining,
          message: giftMessage.trim() || undefined,
        })
        playSound('done')
        setMessage(t('market.okGiftSent', {
          recipient: displayPlayerName(giftRecipient.trim()),
          sender: displayPlayerName(buyerAccount.username),
        }))
        invalidateServerData('stats'); dismiss()
        return
      } else {
        if (!purchase && (!valid || total === null)) return
        const request = purchase ?? { id: selected.id, body: { request_id: crypto.randomUUID(), buyer_uuid: buyerAccount.uuid, quantity: amount, pricing, expected_total: total!, expected_remaining: selected.remaining } }
        setPurchase(request)
        await buyMarketListing(request.id, request.body)
      }
      playSound('done')
      setMessage(cancel ? t('market.okCancel') : t('market.okBuy'))
      invalidateServerData('stats'); dismiss()
    } catch (problem) {
      playSound('click')
      const status = problem instanceof ApiError ? problem.status : 0
      if (status !== 0 && status < 500) setPurchase(null)
      setError(
        status === 404 && isGift
          ? t('market.err404Gift')
          : status === 422
          ? t('market.err422Coins')
          : status === 429
          ? t('market.err429Queue')
          : status === 409
          ? t('market.err409Changed')
          : t('market.errConfirm')
      )
    } finally { setBusy(false); setVersion((value) => value + 1) }
  }
  const rawListings = market?.listings ?? []
  const listings = filterAndSortListings(rawListings, category, sort)
  return <>
    <div className="page-head"><h1>{t('market.title')}</h1><p className="page-sub">{t('market.subtitle')}</p></div>
    {market && <p className="note">{t('market.commissionBanner', { rate: market.commission_bps / 100 })}</p>}
    <div className="market-toolbar">
      {viewMode !== 'history' && (
        <label className="market-search">{t('market.searchLabel')}<input type="search" value={search} maxLength={128} onChange={(event) => { setSearch(event.target.value); setCursors([]) }} placeholder={t('market.searchPlaceholder')} /></label>
      )}
      <div className="inv-actions" role="group" aria-label={t('market.title')}>
        <button className="btn" aria-pressed={viewMode === 'all'} onClick={() => { playSound('click'); setViewMode('all'); setCursors([]) }}>{t('market.tab.browse')}</button>
        <button className="btn" aria-pressed={viewMode === 'mine'} onClick={() => { playSound('click'); setViewMode('mine'); setCursors([]) }}>{t('market.tab.mine')}</button>
        <button className="btn" aria-pressed={viewMode === 'history'} onClick={() => { playSound('click'); setHistoryLoading(true); setViewMode('history'); dismiss() }}>{t('market.tab.history')}</button>
      </div>
    </div>
    {viewMode !== 'history' && (
      <div style={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', justifyContent: 'space-between', gap: 10, marginBottom: 12 }}>
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6 }} role="group" aria-label={t('market.title')}>
          {CATEGORY_OPTIONS.map((opt) => (
            <button
              key={opt.id}
              type="button"
              className={category === opt.id ? 'btn btn-primary' : 'btn btn-quiet'}
              aria-pressed={category === opt.id}
              onClick={() => {
                playSound('click')
                setCategory(opt.id)
              }}
              style={{ fontSize: 12, padding: '4px 10px' }}
            >
              {t(opt.key)}
            </button>
          ))}
        </div>
        <label style={{ display: 'inline-flex', alignItems: 'center', gap: 6, fontSize: 12, fontWeight: 600 }}>
          <span>{t('market.sortLabel')}</span>
          <select
            aria-label={t('market.sortLabel')}
            value={sort}
            onChange={(event) => {
              playSound('click')
              setSort(event.target.value as MarketSort)
            }}
          >
            <option value="newest">{t('market.sort.newest')}</option>
            <option value="price_asc">{t('market.sort.price_asc')}</option>
            <option value="price_desc">{t('market.sort.price_desc')}</option>
          </select>
        </label>
      </div>
    )}
    {viewMode === 'history' ? (
      <section className="aero-card" style={{ padding: 16, display: 'grid', gap: 12 }} aria-label={t('market.historyTitle')}>
        <div style={{ display: 'flex', flexWrap: 'wrap', justifyContent: 'space-between', alignItems: 'center', gap: 10 }}>
          <div>
            <h2 style={{ margin: 0, fontSize: 16, fontWeight: 700 }}>{t('market.historyTitle')}</h2>
            <p className="muted" style={{ margin: '2px 0 0', fontSize: 12 }}>
              {t('market.historySubtitle')}
            </p>
          </div>
          <div style={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', gap: 6 }}>
            {(['all', 'pocket', 'bank'] as const).map((kind) => (
              <button
                key={kind}
                type="button"
                className={ledgerFilter === kind ? 'btn btn-primary' : 'btn btn-quiet'}
                aria-pressed={ledgerFilter === kind}
                onClick={() => {
                  playSound('click')
                  setHistoryLoading(true)
                  setLedgerFilter(kind)
                }}
                style={{ fontSize: 12, padding: '4px 10px' }}
              >
                {kind === 'all' ? t('market.historyAll') : kind === 'pocket' ? t('market.historyPocket') : t('market.historyBank')}
              </button>
            ))}
            <button
              type="button"
              className="btn btn-quiet"
              onClick={() => { setHistoryLoading(true); setHistoryRefreshKey((k) => k + 1) }}
              disabled={historyLoading}
              style={{ fontSize: 12, padding: '4px 10px' }}
            >
              {historyLoading ? t('market.historyRefreshing') : t('market.historyRefresh')}
            </button>
          </div>
        </div>

        {historyError && (
          <div className="note" data-tone="error" role="alert">
            <p>{historyError}</p>
          </div>
        )}
        {historyLoading && history === null && <p className="loading">{t('market.historyLoading')}</p>}
        {history && history.length === 0 && !historyLoading && (
          <p className="note" style={{ margin: 0 }}>{t('market.historyEmpty')}</p>
        )}
        {history && history.length > 0 && (
          <ul className="rows" style={{ margin: 0 }}>
            {history.map((entry) => {
              const positive = entry.delta >= 0
              const formattedDate = formatDateTime(locale, entry.created_at)
              return (
                <li
                  className="row"
                  key={entry.id}
                  style={{ display: 'flex', flexWrap: 'wrap', justifyContent: 'space-between', alignItems: 'center', gap: 10 }}
                >
                  <div style={{ minWidth: 0, flex: '1 1 240px' }}>
                    <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                      <strong>{formatEconomyReason(entry.reason, locale)}</strong>
                      <span className="aero-badge" style={{ fontSize: 11 }}>
                        {entry.ledger === 'bank' ? t('market.ledgerBank') : t('market.ledgerPocket')}
                      </span>
                      <span className="muted" style={{ fontSize: 12 }}>
                        {displayPlayerName(entry.account_name)}
                      </span>
                    </div>
                    <div className="muted" style={{ fontSize: 11, marginTop: 2 }}>
                      {formattedDate}
                      {entry.reference ? ` · ${t('market.refLabel', { ref: entry.reference })}` : ''}
                    </div>
                  </div>
                  <div style={{ textAlign: 'right', whiteSpace: 'nowrap' }}>
                    <strong style={{ color: positive ? '#16a34a' : '#dc2626', fontSize: 14 }}>
                      {positive ? '+' : '-'}{formatCoinsLabel(Math.abs(entry.delta), locale)}
                    </strong>
                    <div className="muted" style={{ fontSize: 11 }}>
                      {t('market.balanceAfter', { balance: formatNumber(locale, entry.balance) })}
                    </div>
                  </div>
                </li>
              )
            })}
          </ul>
        )}
      </section>
    ) : (
      <>
        {accounts.length > 0 ? <details className="market-sell"><summary>{t('market.sellSummary')}</summary><p>{t('market.sellHint')}</p><div className="inv-actions">{accounts.map((account) => <button key={account.uuid} className="btn" onClick={() => onOpenInventory(account.uuid)}>{t('market.playerInventoryBtn', { name: displayPlayerName(account.username) })}</button>)}</div></details> : <p className="note">{t('market.linkToTradeNote')}</p>}
        {loadError && <div className="note" data-tone="error" role="alert"><p>{loadError}</p><button className="btn" onClick={() => setVersion((value) => value + 1)}>{t('market.retryBtn')}</button></div>}
        {message && <p className="note" data-tone="success" role="status">{message}</p>}
        {selected && <section key={selected.id} className="note inv-selection" aria-labelledby={formId} onKeyDown={(event) => { if (event.key === 'Escape' && !busy) { event.stopPropagation(); dismiss() } }}>
          <h2 ref={heading} tabIndex={-1} id={formId}>{itemName(selected.item, locale)}</h2>
          <p>
            {slotDescription(selected.item, locale)} · {t('market.sellerPrefix')}{' '}
            {onOpenProfile ? (
              <button
                type="button"
                className="btn btn-quiet"
                style={{ padding: '1px 6px', minHeight: 0, fontSize: 'inherit', textDecoration: 'underline' }}
                onClick={() => onOpenProfile(selected.seller)}
              >
                {displayPlayerName(selected.seller)}
              </button>
            ) : (
              displayPlayerName(selected.seller)
            )}
          </p>
          <p>{t('market.sellerCommission', { rate: selected.commission_bps / 100 })}{selected.mine && t('market.sellerStats', { sold: formatCoinsLabel(selected.gross_sold, locale), fee: formatCoinsLabel(selected.fee_paid, locale) })}</p>
          {selected.status !== 'active' ? <p>{selected.status === 'pending' ? t('market.statusPendingNote') : selected.status === 'conflict' ? t('market.statusConflictNote') : t('market.statusClosedNote')}</p>
            : selected.mine ? <><p>{t('market.cancelExplanation', { count: selected.remaining, seller: displayPlayerName(selected.seller) })}</p>
              {sellerQueueFull && <p className="note" data-tone="error" role="alert">{t('market.queueFullBanner', { name: displayPlayerName(selected.seller) })}</p>}
              <button className="btn" disabled={busy || sellerQueueFull} onClick={() => { void trade(true) }}>{busy ? t('market.cancellingBtn') : t('market.cancelListingBtn')}</button></>
            : <form onSubmit={(event) => { event.preventDefault(); void trade() }}>
              <fieldset disabled={busy || purchase !== null} className="market-buy-fields">
                <div className="market-fields">
                  <label>{t('market.buyAsLabel')}<select value={buyerAccount?.uuid ?? ''} onChange={(event) => setBuyer(event.target.value)} required><option value="" disabled>{t('market.choosePlayerOpt')}</option>{accounts.map((account) => <option key={account.uuid} value={account.uuid}>{displayPlayerName(account.username)} · {formatCoinsLabel(account.coins, locale)}</option>)}</select></label>
                  <label>{t('market.priceOptionLabel')}<select value={pricing} onChange={(event) => setPricing(event.target.value as 'unit' | 'lot')}>
                    {selected.unit_price !== null && <option value="unit">{t('market.perItemOpt', { price: formatCoinsLabel(selected.unit_price, locale) })}</option>}
                    {selected.lot_price !== null && <option value="lot">{t('market.wholeLotOpt', { price: formatCoinsLabel(selected.lot_price, locale) })}</option>}
                  </select></label>
                  {pricing === 'unit' && <label>{t('market.quantityLabel')}<input type="number" min="1" max={selected.remaining} step="1" required value={quantity} onChange={(event) => setQuantity(event.target.value)} /></label>}
                </div>
                <div className="field" style={{ marginTop: '10px', paddingTop: '10px', borderTop: '1px solid var(--line)' }}>
                  <label style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: '8px', cursor: 'pointer', fontSize: '13px', fontWeight: 600 }}>
                    <input type="checkbox" checked={isGift} onChange={(e) => setIsGift(e.target.checked)} style={{ width: 'auto' }} />
                    <span>{t('market.deliverAsGift')}</span>
                  </label>
                  {isGift && (
                    <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(180px, 1fr))', gap: '8px', marginTop: '8px' }}>
                      <label className="field" style={{ fontSize: '12px' }}>
                        {t('market.giftRecipientLabel')}
                        <input type="text" required placeholder={t('market.giftRecipientPlaceholder')} value={giftRecipient} onChange={(e) => setGiftRecipient(e.target.value)} />
                      </label>
                      <label className="field" style={{ fontSize: '12px' }}>
                        {t('market.giftNoteLabel')}
                        <input type="text" maxLength={256} placeholder={t('market.giftNotePlaceholder')} value={giftMessage} onChange={(e) => setGiftMessage(e.target.value)} />
                      </label>
                    </div>
                  )}
                </div>
              </fieldset>
              <p className="market-total">
                {purchase
                  ? t('market.retryingPurchase', { qty: purchase.body.quantity, total: formatCoinsLabel(purchase.body.expected_total, locale) })
                  : valid
                    ? t('market.purchaseTotal', {
                        qty: amount,
                        itemWord: plural(locale, amount, {
                          one: locale === 'en' ? 'item' : 'предмет',
                          few: 'предмета',
                          many: 'предметов',
                          other: locale === 'en' ? 'items' : 'предметов',
                        }),
                        total: formatCoinsLabel(total ?? 0, locale),
                      })
                    : t('market.chooseValidQty')}
              </p>
              <p className="muted">
                {isGift
                  ? t('market.giftDebitHint', { name: displayPlayerName(buyerAccount?.username) || t('market.yourAccountFallback') })
                  : t('market.buyTransferHint', { name: displayPlayerName(buyerAccount?.username) || t('market.yourPlayerFallback') })}
              </p>
              {buyerQueueFull && <p className="note" data-tone="error" role="alert">{t('market.buyerQueueFullBanner', { name: displayPlayerName(buyerAccount?.username) })}</p>}
              <button className="btn btn-primary" type="submit" disabled={busy || buyerQueueFull || (!purchase && (!valid || !buyerAccount || (isGift && !giftRecipient.trim())))}>{busy ? t('market.confirmingBtn') : isGift ? t('market.dispatchGiftBtn') : purchase ? t('market.retryPurchaseBtn') : t('market.confirmPurchaseBtn')}</button>
            </form>}
          <button className="btn btn-secondary market-dismiss" disabled={busy} onClick={dismiss}>{t('market.closeDetailsBtn')}</button>
          {error && <p className="note" data-tone="error" role="alert">{error}</p>}
        </section>}
        {market === null && !loadError && <p className="loading">{t('market.loadingMarket')}</p>}
        {market && listings.length === 0 && <p className="note">{rawListings.length > 0 && category !== 'all' ? t('market.emptyCategory') : search ? t('market.emptySearch') : mine ? t('market.emptyMine') : t('market.emptyAll')}</p>}
        <ul className="market-listings" aria-label={mine ? t('market.ariaMine') : t('market.ariaAll')}>
          {listings.map((listing) => <li className="market-listing" key={listing.id}>
            <ItemBubble slot={listing.item} onSelect={() => choose(listing)} />
            <div className="market-listing-copy">
              <button className="market-item-name" onClick={() => choose(listing)}>
                {itemName(listing.item, locale)}
                {listing.item.damage !== null && listing.item.damage > 0 && durabilityText(listing.item) !== null && (
                  <span className="market-durability-pill">{t('market.durabilityPill', { text: durabilityText(listing.item) ?? '' })}</span>
                )}
              </button>
              <span>
                {t('market.availableSeller', { count: listing.remaining })}{' '}
                {listing.mine ? (
                  t('market.yourListing')
                ) : onOpenProfile ? (
                  <button
                    type="button"
                    onClick={() => onOpenProfile(listing.seller)}
                    style={{
                      background: 'none',
                      border: 0,
                      padding: 0,
                      color: 'var(--link)',
                      cursor: 'pointer',
                      font: 'inherit',
                      textDecoration: 'underline',
                    }}
                    title={t('market.viewProfileTitle', { name: displayPlayerName(listing.seller) })}
                  >
                    {displayPlayerName(listing.seller)}
                  </button>
                ) : (
                  displayPlayerName(listing.seller)
                )}
              </span>
              {listing.status === 'active' ? <span className="market-prices">{listing.unit_price !== null && <span>{t('market.unitPriceLine', { price: formatCoinsLabel(listing.unit_price, locale) })}</span>}{listing.lot_price !== null && <span>{t('market.lotPriceLine', { price: formatCoinsLabel(listing.lot_price, locale) })}</span>}</span> : <span>{listing.status === 'pending' ? t('market.statusPendingShort') : listing.status === 'conflict' ? t('market.statusConflictShort') : t('market.statusClosedShort')}</span>}
            </div>
          </li>)}
        </ul>
        {market && (cursors.length > 0 || market.next_cursor) && <nav className="inv-actions" aria-label={t('market.paginationAria')}>
          <button className="btn" disabled={cursors.length === 0} onClick={() => setCursors((pages) => pages.slice(0, -1))}>{t('market.prevPage')}</button>
          <button className="btn" disabled={!market.next_cursor} onClick={() => { if (market.next_cursor) setCursors((pages) => [...pages, market.next_cursor!]) }}>{t('market.nextPage')}</button>
        </nav>}
        {market && market.deliveries.length > 0 && <section className="market-deliveries"><h2>{t('market.deliveriesTitle')}</h2><p className="page-sub">{t('market.deliveriesSub')}</p><ul className="rows">{market.deliveries.map((delivery) => <li className="row" key={delivery.id}><span>{delivery.quantity} × {itemName(delivery.item, locale)} → {displayPlayerName(delivery.username)}</span><strong>{delivery.status === 'done' ? t('market.deliveryDone') : t('market.deliveryWaiting')}</strong></li>)}</ul></section>}
      </>
    )}
  </>
}
