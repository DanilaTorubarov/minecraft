import { useEffect, useState, type FormEvent } from 'react'
import {
  ApiError,
  claimAllParcels,
  claimParcel,
  getParcels,
  sendParcel,
  type ClaimParcelsResult,
  type Parcel,
} from '../lib/api'
import { parcelSummary } from '../lib/parcels'
import { displayPlayerName } from '../lib/playerName'
import { invalidateServerData } from '../lib/serverData'
import ItemBubble from '../components/ItemBubble'
import { playSound } from '../lib/sounds'
import stickyNotesIcon from '../assets/icons/vista-sticky-notes.png'
import coinIcon from '../assets/icons/coin.png'

interface Props {
  uuid: string
  username: string
  visible: boolean
  onOpenInventory?: () => void
}

export default function MailPage({ uuid, username, visible, onOpenInventory }: Props) {
  const [parcels, setParcels] = useState<{ received: Parcel[]; sent: Parcel[] } | null>(null)
  const [loadError, setLoadError] = useState('')
  const [recipient, setRecipient] = useState('')
  const [coins, setCoins] = useState('')
  const [message, setMessage] = useState('')
  const [submitting, setSubmitting] = useState(false)
  const [claimingId, setClaimingId] = useState<string | 'all' | null>(null)
  const [actionSuccess, setActionSuccess] = useState('')
  const [actionError, setActionError] = useState('')

  const refresh = async () => {
    try {
      const data = await getParcels()
      setParcels(data)
      setLoadError('')
    } catch {
      setLoadError('Could not load mail and parcels. Try again shortly.')
    }
  }

  useEffect(() => {
    if (!visible) return
    let active = true
    const run = async () => {
      try {
        const data = await getParcels()
        if (active) {
          setParcels(data)
          setLoadError('')
        }
      } catch {
        if (active) setLoadError('Could not load mail and parcels. Try again shortly.')
      }
    }
    void run()
    const timer = window.setInterval(() => {
      if (document.visibilityState === 'visible') void run()
    }, 5000)
    return () => {
      active = false
      window.clearInterval(timer)
    }
  }, [visible])

  const handleSendCoinParcel = async (e: FormEvent) => {
    e.preventDefault()
    const coinsNum = Number(coins)
    if (!recipient.trim() || isNaN(coinsNum) || coinsNum <= 0) {
      setActionError('Please enter a recipient username and a valid coin amount.')
      return
    }
    setSubmitting(true)
    setActionError('')
    setActionSuccess('')
    try {
      await sendParcel({
        sender_uuid: uuid,
        recipient_username: recipient.trim(),
        coins: coinsNum,
        message: message.trim() || undefined,
      })
      playSound('done')
      invalidateServerData('stats')
      setActionSuccess(
        `Parcel sent to ${displayPlayerName(recipient.trim())} with ${coinsNum.toLocaleString()} coins! In game as ${username}, they can type /mail claim.`,
      )
      setRecipient('')
      setCoins('')
      setMessage('')
      await refresh()
    } catch (err) {
      playSound('click')
      if (err instanceof ApiError && err.status === 404) {
        setActionError('Recipient player not found. Make sure the username has joined the server.')
      } else if (err instanceof ApiError && err.status === 422) {
        setActionError('Insufficient coin balance to send this parcel.')
      } else if (err instanceof ApiError && err.status === 400) {
        setActionError('Cannot send parcel to yourself or invalid input.')
      } else {
        setActionError('Failed to send parcel. Please check connection and try again.')
      }
    } finally {
      setSubmitting(false)
    }
  }

  const formatClaimSummary = (res: ClaimParcelsResult) => {
    if (res.claimed_count === 0) {
      return 'No ready parcels to claim right now (items may still be preparing from the sender).'
    }
    const parts: string[] = []
    if (res.coins_claimed > 0) parts.push(`${res.coins_claimed.toLocaleString()} coins credited to your balance`)
    if (res.items_queued > 0) parts.push(`${res.items_queued} item delivery queued (will arrive automatically in-game)`)
    return `Claimed ${res.claimed_count} parcel${res.claimed_count === 1 ? '' : 's'}: ${parts.join(', ') || 'done'}.`
  }

  const handleClaimParcel = async (parcelId: string) => {
    setClaimingId(parcelId)
    setActionError('')
    setActionSuccess('')
    try {
      const res = await claimParcel(parcelId)
      playSound('done')
      invalidateServerData('stats')
      setActionSuccess(formatClaimSummary(res))
      await refresh()
    } catch (err) {
      playSound('click')
      if (err instanceof ApiError && err.status === 409) {
        setActionError("Item is still being prepared from the sender's inventory — try again in a few seconds.")
      } else if (err instanceof ApiError && err.status === 404) {
        setActionError('This parcel was already claimed.')
        await refresh()
      } else {
        setActionError('Failed to claim parcel. Check connection and try again.')
      }
    } finally {
      setClaimingId(null)
    }
  }

  const handleClaimAll = async () => {
    setClaimingId('all')
    setActionError('')
    setActionSuccess('')
    try {
      const res = await claimAllParcels(uuid)
      playSound('done')
      invalidateServerData('stats')
      setActionSuccess(formatClaimSummary(res))
      await refresh()
    } catch (err) {
      playSound('click')
      if (err instanceof ApiError && err.status === 409) {
        setActionError("Some items are still being prepared from the sender's inventory — try again in a few seconds.")
      } else {
        setActionError('Failed to claim parcels. Check connection and try again.')
      }
    } finally {
      setClaimingId(null)
    }
  }

  const myReceived = parcels?.received.filter((p) => p.recipient_uuid === uuid) ?? []
  const mySent = parcels?.sent.filter((p) => p.sender_uuid === uuid) ?? []
  const pendingReceived = myReceived.filter((p) => p.status === 'pending')

  return (
    <div className="aero-list" style={{ gap: 18 }}>
      <header className="aero-card-head" style={{ marginBottom: 0 }}>
        <div>
          <h2 style={{ display: 'flex', alignItems: 'center', gap: 8, margin: 0, fontSize: 18, fontWeight: 600 }}>
            <img src={stickyNotesIcon} alt="" style={{ width: 22, height: 22, objectFit: 'contain' }} />
            Offline Mail & Delivery Parcels
          </h2>
          <p className="page-sub" style={{ marginTop: 4 }}>
            Send and receive items or coins even while offline. Claim transfers right here on the website or type <code>/mail claim</code> in game.
          </p>
        </div>
        <span className="aero-badge" data-tone={pendingReceived.length > 0 ? 'info' : undefined}>
          Pending Deliveries: {pendingReceived.length}
        </span>
      </header>

      {actionSuccess && (
        <div className="note" data-tone="ok" role="status" style={{ margin: 0 }}>
          <p>{actionSuccess}</p>
        </div>
      )}

      {actionError && (
        <div className="note" data-tone="error" role="alert" style={{ margin: 0 }}>
          <p>{actionError}</p>
        </div>
      )}

      {loadError && (
        <div className="note" data-tone="error" role="alert" style={{ margin: 0 }}>
          <p>{loadError}</p>
          <button className="btn" onClick={() => void refresh()}>Retry</button>
        </div>
      )}

      <section className="aero-card">
        <div className="aero-card-head">
          <h3>Incoming Deliveries ({pendingReceived.length} Pending)</h3>
          {pendingReceived.length > 0 && (
            <button
              type="button"
              className="btn btn-primary"
              disabled={claimingId !== null}
              onClick={() => void handleClaimAll()}
            >
              {claimingId === 'all' ? 'Claiming…' : 'Claim All'}
            </button>
          )}
        </div>
        {pendingReceived.length > 0 ? (
          <>
            <p className="note" style={{ marginBottom: 12 }}>
              <strong>How to claim:</strong> Click <strong>Claim</strong> here to credit coins immediately and queue items for automatic in-game delivery to <strong>{username}</strong>, or type <code>/mail claim</code> in Minecraft.
            </p>
            <ul className="aero-list">
              {pendingReceived.map((p) => (
                <li key={p.id} className="aero-item-row" style={{ alignItems: 'center' }}>
                  {p.item ? (
                    <ItemBubble slot={p.item} onSelect={() => {}} />
                  ) : (
                    <img src={coinIcon} alt="" style={{ width: 32, height: 32, objectFit: 'contain' }} />
                  )}
                  <div className="aero-item-main">
                    <div className="aero-item-title">
                      <strong>{parcelSummary(p)}</strong>
                      <span className="aero-badge" data-tone="warn">Ready to claim</span>
                    </div>
                    <div className="aero-item-meta">
                      From <strong>{displayPlayerName(p.sender_username)}</strong> · Sent {new Date(p.created_at).toLocaleString()}
                      {p.message && <span> — "{p.message}"</span>}
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn btn-primary"
                    disabled={claimingId !== null}
                    onClick={() => void handleClaimParcel(p.id)}
                  >
                    {claimingId === p.id ? 'Claiming…' : 'Claim'}
                  </button>
                </li>
              ))}
            </ul>
          </>
        ) : (
          <p className="muted" style={{ fontSize: 13 }}>
            No pending deliveries awaiting collection. Deliveries sent to you from the web or other players will appear here.
          </p>
        )}
      </section>

      <section className="aero-card">
        <div className="aero-card-head">
          <h3>Send Currency Parcel</h3>
        </div>
        <p className="page-sub" style={{ marginTop: 0, marginBottom: 14 }}>
          Directly wire coins to any player on the server. If they are offline, they will receive a notification when they join.
        </p>

        <form onSubmit={(e) => void handleSendCoinParcel(e)} className="form">
          <div className="aero-grid-2">
            <div className="field">
              <label htmlFor="mail-recipient">Recipient Minecraft Username</label>
              <input
                id="mail-recipient"
                type="text"
                placeholder="e.g. Danila"
                required
                maxLength={32}
                value={recipient}
                onChange={(e) => setRecipient(e.target.value)}
              />
            </div>
            <div className="field">
              <label htmlFor="mail-coins">Coins to Send</label>
              <input
                id="mail-coins"
                type="number"
                min="1"
                placeholder="Amount in coins"
                required
                value={coins}
                onChange={(e) => setCoins(e.target.value)}
              />
            </div>
          </div>

          <div className="field">
            <label htmlFor="mail-message">Letter Message / Note (Optional)</label>
            <input
              id="mail-message"
              type="text"
              placeholder="e.g. Thanks for the help building the fort!"
              maxLength={256}
              value={message}
              onChange={(e) => setMessage(e.target.value)}
            />
          </div>

          <div className="btn-row" style={{ justifyContent: 'space-between' }}>
            <button type="submit" className="btn btn-primary" disabled={submitting}>
              {submitting ? 'Dispatching…' : 'Dispatch Coin Parcel'}
            </button>
            {onOpenInventory && (
              <button type="button" className="btn btn-quiet" onClick={onOpenInventory}>
                Send Items from Inventory →
              </button>
            )}
          </div>
        </form>
      </section>

      <section className="aero-card">
        <div className="aero-card-head">
          <h3>Sent Parcels ({mySent.length})</h3>
        </div>
        {mySent.length > 0 ? (
          <ul className="aero-list">
            {mySent.slice(0, 10).map((p) => (
              <li key={p.id} className="aero-item-row" style={{ alignItems: 'center' }}>
                <div className="aero-item-main">
                  <div className="aero-item-title">
                    <strong>{parcelSummary(p)}</strong>
                    <span className="muted" style={{ fontSize: 12 }}>to {displayPlayerName(p.recipient_username)}</span>
                  </div>
                  <div className="aero-item-meta">
                    Sent {new Date(p.created_at).toLocaleString()}
                    {p.message && <span> · "{p.message}"</span>}
                  </div>
                </div>
                <span
                  className="aero-badge"
                  data-tone={p.status === 'claimed' ? 'ok' : p.status === 'cancelled' ? 'danger' : 'warn'}
                >
                  {p.status === 'claimed' ? 'Claimed' : p.status === 'cancelled' ? 'Cancelled' : 'Waiting (/mail claim)'}
                </span>
              </li>
            ))}
          </ul>
        ) : (
          <p className="muted" style={{ fontSize: 13 }}>
            You haven't sent any parcels from this player yet.
          </p>
        )}
      </section>
    </div>
  )
}
