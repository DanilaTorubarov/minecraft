import { useEffect, useId, useRef, useState } from 'react'
import { ApiError, buyMarketListing, cancelMarketListing, getMarketplace, giftMarketListing, type MarketListing, type MarketPurchase, type MarketView, type StatsAccount } from '../lib/api'
import ItemBubble from '../components/ItemBubble'
import { durabilityText, itemName, slotDescription } from '../lib/inventory'
import { displayPlayerName } from '../lib/playerName'
import { invalidateServerData } from '../lib/serverData'
import { playSound } from '../lib/sounds'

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
  const [market, setMarket] = useState<MarketView | null>(null)
  const [loadError, setLoadError] = useState('')
  const [version, setVersion] = useState(0)
  const [search, setSearch] = useState(initialSearch?.query ?? '')
  const [cursors, setCursors] = useState<string[]>([])
  const cursor = cursors.at(-1)
  const [mine, setMine] = useState(false)
  const [seenSearchActivation, setSeenSearchActivation] = useState(initialSearch?.activation ?? 0)
  if (initialSearch && initialSearch.activation !== seenSearchActivation) {
    setSeenSearchActivation(initialSearch.activation)
    setMine(false)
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
      catch { if (active) setLoadError('Could not load Marketplace. Try again.') }
      finally { pending = false }
    }
    void refresh()
    const timer = window.setInterval(() => { void refresh() }, 5000)
    const focus = () => { void refresh() }
    window.addEventListener('focus', focus)
    document.addEventListener('visibilitychange', focus)
    return () => { active = false; window.clearInterval(timer); window.removeEventListener('focus', focus); document.removeEventListener('visibilitychange', focus) }
  }, [visible, version, mine, search, cursor])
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
      setError('Please enter a recipient player username.')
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
        setMessage(`Parcel sent to ${displayPlayerName(giftRecipient.trim())}! When they log into Minecraft, they will see: You received a delivery from ${displayPlayerName(buyerAccount.username)}! Type /mail claim.`)
        invalidateServerData('stats'); dismiss()
        return
      } else {
        if (!purchase && (!valid || total === null)) return
        const request = purchase ?? { id: selected.id, body: { request_id: crypto.randomUUID(), buyer_uuid: buyerAccount.uuid, quantity: amount, pricing, expected_total: total!, expected_remaining: selected.remaining } }
        setPurchase(request)
        await buyMarketListing(request.id, request.body)
      }
      playSound('done')
      setMessage(cancel ? 'Listing cancelled. Unsold items are queued for return to the seller’s inventory.' : 'Purchase confirmed. Your items are queued for delivery. Keep an empty storage slot for them.')
      invalidateServerData('stats'); dismiss()
    } catch (problem) {
      playSound('click')
      const status = problem instanceof ApiError ? problem.status : 0
      if (status !== 0 && status < 500) setPurchase(null)
      setError(
        status === 404 && isGift
          ? 'Recipient player not found. Make sure the username has joined the server.'
          : status === 422
          ? 'This player does not have enough coins. Choose another player or a smaller quantity.'
          : status === 429
          ? 'This player already has 5 items queued for delivery. Free inventory space in-game before adding more.'
          : status === 409
          ? 'This listing changed or the request is already being processed. Refresh and select it again.'
          : 'Could not confirm the request. Retry to check the same purchase safely.'
      )
    } finally { setBusy(false); setVersion((value) => value + 1) }
  }
  const listings = market?.listings ?? []
  return <>
    <div className="page-head"><h1>Marketplace</h1><p className="page-sub">Trade items with other players for coins. Every listing is backed by items the game server has received.</p></div>
    {market && <p className="note">Commission on new listings: {market.commission_bps / 100}%. Sellers keep their accepted rate for the life of each listing. Buyers pay the displayed price.</p>}
    <div className="market-toolbar">
      <label className="market-search">Find items or sellers<input type="search" value={search} maxLength={128} onChange={(event) => { setSearch(event.target.value); setCursors([]) }} placeholder="Search Marketplace" /></label>
      <div className="inv-actions" role="group" aria-label="Listings">
        <button className="btn" aria-pressed={!mine} onClick={() => { setMine(false); setCursors([]) }}>Browse</button>
        <button className="btn" aria-pressed={mine} onClick={() => { setMine(true); setCursors([]) }}>My listings</button>
      </div>
    </div>
    {accounts.length > 0 ? <details className="market-sell"><summary>Sell items from your inventory</summary><p>Open a player’s Inventory, select a bubble, then choose Send to Marketplace.</p><div className="inv-actions">{accounts.map((account) => <button key={account.uuid} className="btn" onClick={() => onOpenInventory(account.uuid)}>{displayPlayerName(account.username)}’s inventory</button>)}</div></details> : <p className="note">Link a Minecraft account in Account to sell items or buy with its coins.</p>}
    {loadError && <div className="note" data-tone="error" role="alert"><p>{loadError}</p><button className="btn" onClick={() => setVersion((value) => value + 1)}>Retry loading Marketplace</button></div>}
    {message && <p className="note" data-tone="success" role="status">{message}</p>}
    {selected && <section key={selected.id} className="note inv-selection" aria-labelledby={formId} onKeyDown={(event) => { if (event.key === 'Escape' && !busy) { event.stopPropagation(); dismiss() } }}>
      <h2 ref={heading} tabIndex={-1} id={formId}>{itemName(selected.item)}</h2>
      <p>
        {slotDescription(selected.item)} · Seller:{' '}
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
      <p>Seller commission: {selected.commission_bps / 100}%, included in the displayed price. {selected.mine && `${selected.gross_sold.toLocaleString()} coins sold · ${selected.fee_paid.toLocaleString()} coins commission charged.`}</p>
      {selected.status !== 'active' ? <p>{selected.status === 'pending' ? 'Waiting for the game server to transfer these items.' : selected.status === 'conflict' ? 'The stack changed or could not be transferred. Nothing was listed.' : 'This listing is closed.'}</p>
        : selected.mine ? <><p>{selected.remaining} unsold items. Cancel this listing to return them to {displayPlayerName(selected.seller)}’s inventory. Delivery waits for an empty storage slot.</p>
          {sellerQueueFull && <p className="note" data-tone="error" role="alert">{displayPlayerName(selected.seller)} already has 5 items queued for delivery. Free inventory space in-game before returning more items.</p>}
          <button className="btn" disabled={busy || sellerQueueFull} onClick={() => { void trade(true) }}>{busy ? 'Cancelling…' : 'Cancel listing & return items'}</button></>
        : <form onSubmit={(event) => { event.preventDefault(); void trade() }}>
          <fieldset disabled={busy || purchase !== null} className="market-buy-fields">
            <div className="market-fields">
              <label>Buy as<select value={buyerAccount?.uuid ?? ''} onChange={(event) => setBuyer(event.target.value)} required><option value="" disabled>Choose a linked player</option>{accounts.map((account) => <option key={account.uuid} value={account.uuid}>{displayPlayerName(account.username)} · {account.coins.toLocaleString()} coins</option>)}</select></label>
              <label>Price option<select value={pricing} onChange={(event) => setPricing(event.target.value as 'unit' | 'lot')}>
                {selected.unit_price !== null && <option value="unit">Per item · {selected.unit_price.toLocaleString()} coins each</option>}
                {selected.lot_price !== null && <option value="lot">Whole lot · {selected.lot_price.toLocaleString()} coins</option>}
              </select></label>
              {pricing === 'unit' && <label>Quantity<input type="number" min="1" max={selected.remaining} step="1" required value={quantity} onChange={(event) => setQuantity(event.target.value)} /></label>}
            </div>
            <div className="field" style={{ marginTop: '10px', paddingTop: '10px', borderTop: '1px solid var(--line)' }}>
              <label style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: '8px', cursor: 'pointer', fontSize: '13px', fontWeight: 600 }}>
                <input type="checkbox" checked={isGift} onChange={(e) => setIsGift(e.target.checked)} style={{ width: 'auto' }} />
                <span>Deliver as Parcel to another player (/mail claim)</span>
              </label>
              {isGift && (
                <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(180px, 1fr))', gap: '8px', marginTop: '8px' }}>
                  <label className="field" style={{ fontSize: '12px' }}>
                    Recipient Player Username
                    <input type="text" required placeholder="e.g. Danila" value={giftRecipient} onChange={(e) => setGiftRecipient(e.target.value)} />
                  </label>
                  <label className="field" style={{ fontSize: '12px' }}>
                    Gift Note / Message (optional)
                    <input type="text" maxLength={256} placeholder="e.g. Enjoy this item!" value={giftMessage} onChange={(e) => setGiftMessage(e.target.value)} />
                  </label>
                </div>
              )}
            </div>
          </fieldset>
          <p className="market-total">{purchase ? `Retrying the same purchase: ${purchase.body.quantity} items for ${purchase.body.expected_total.toLocaleString()} coins.` : valid ? `${amount} ${amount === 1 ? 'item' : 'items'} · ${total?.toLocaleString()} coins total` : 'Choose a valid quantity.'}</p>
          <p className="muted">{isGift ? `Coins debit from ${displayPlayerName(buyerAccount?.username) || 'your account'}. The recipient will receive an alert in Minecraft: "You received a delivery from ${displayPlayerName(buyerAccount?.username) || 'you'}! Type /mail claim."` : `Coins transfer immediately after purchase. Items arrive in ${displayPlayerName(buyerAccount?.username) || 'your player'}’s inventory once a storage slot is free, online or offline.`}</p>
          {buyerQueueFull && <p className="note" data-tone="error" role="alert">{displayPlayerName(buyerAccount?.username)} already has 5 items queued for delivery. Free inventory space in-game before buying more.</p>}
          <button className="btn btn-primary" type="submit" disabled={busy || buyerQueueFull || (!purchase && (!valid || !buyerAccount || (isGift && !giftRecipient.trim())))}>{busy ? 'Confirming…' : isGift ? 'Dispatch Parcel Gift' : purchase ? 'Retry purchase' : 'Confirm purchase'}</button>
        </form>}
      <button className="btn btn-secondary market-dismiss" disabled={busy} onClick={dismiss}>Close details</button>
      {error && <p className="note" data-tone="error" role="alert">{error}</p>}
    </section>}
    {market === null && !loadError && <p className="loading">Loading Marketplace…</p>}
    {market && listings.length === 0 && <p className="note">{search ? 'No listings match your search.' : mine ? 'You have no listings yet. Send items from a player’s Inventory to start selling.' : 'No items are for sale yet. Send items from your Inventory to make the first listing.'}</p>}
    <ul className="market-listings" aria-label={mine ? 'Your listings' : 'Items for sale'}>
      {listings.map((listing) => <li className="market-listing" key={listing.id}>
        <ItemBubble slot={listing.item} onSelect={() => choose(listing)} />
        <div className="market-listing-copy">
          <button className="market-item-name" onClick={() => choose(listing)}>
            {itemName(listing.item)}
            {listing.item.damage !== null && listing.item.damage > 0 && durabilityText(listing.item) !== null && (
              <span className="market-durability-pill"> ({durabilityText(listing.item)} durability)</span>
            )}
          </button>
          <span>
            {listing.remaining} available ·{' '}
            {listing.mine ? (
              'Your listing'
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
                title={`View ${displayPlayerName(listing.seller)}'s profile`}
              >
                {displayPlayerName(listing.seller)}
              </button>
            ) : (
              displayPlayerName(listing.seller)
            )}
          </span>
          {listing.status === 'active' ? <span className="market-prices">{listing.unit_price !== null && <span>{listing.unit_price.toLocaleString()} coins / item</span>}{listing.lot_price !== null && <span>{listing.lot_price.toLocaleString()} coins / whole lot</span>}</span> : <span>{listing.status === 'pending' ? 'Awaiting server transfer' : listing.status === 'conflict' ? 'Transfer unsuccessful' : 'Closed'}</span>}
        </div>
      </li>)}
    </ul>
    {market && (cursors.length > 0 || market.next_cursor) && <nav className="inv-actions" aria-label="Marketplace pages">
      <button className="btn" disabled={cursors.length === 0} onClick={() => setCursors((pages) => pages.slice(0, -1))}>Previous listings</button>
      <button className="btn" disabled={!market.next_cursor} onClick={() => { if (market.next_cursor) setCursors((pages) => [...pages, market.next_cursor!]) }}>More listings</button>
    </nav>}
    {market && market.deliveries.length > 0 && <section className="market-deliveries"><h2>Deliveries & returns</h2><p className="page-sub">Pending items wait safely for an empty storage slot. You can stay offline.</p><ul className="rows">{market.deliveries.map((delivery) => <li className="row" key={delivery.id}><span>{delivery.quantity} × {itemName(delivery.item)} → {displayPlayerName(delivery.username)}</span><strong>{delivery.status === 'done' ? 'Delivered' : 'Waiting for inventory space / server'}</strong></li>)}</ul></section>}
  </>
}
