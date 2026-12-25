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
import { formatDateTime, plural } from '../lib/i18n'
import { formatCoinsLabel } from '../lib/minigames'
import { displayPlayerName } from '../lib/playerName'
import { invalidateServerData } from '../lib/serverData'
import { useI18n } from '../lib/useI18n'
import ItemBubble from '../components/ItemBubble'
import { playSound } from '../lib/sounds'
import stickyNotesIcon from '../assets/icons/vista-sticky-notes.webp'
import coinIcon from '../assets/icons/coin.webp'

interface Props {
  uuid: string
  username: string
  visible: boolean
  onOpenInventory?: () => void
}

export default function MailPage({ uuid, username, visible, onOpenInventory }: Props) {
  const { locale, t } = useI18n()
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
      setLoadError(t('mail.errLoad'))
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
        if (active) setLoadError(t('mail.errLoad'))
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
  }, [visible, t])

  const handleSendCoinParcel = async (e: FormEvent) => {
    e.preventDefault()
    const coinsNum = Number(coins)
    if (!recipient.trim() || isNaN(coinsNum) || coinsNum <= 0) {
      setActionError(t('mail.errFormInvalid'))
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
        t('mail.okSent', {
          recipient: displayPlayerName(recipient.trim()),
          coins: formatCoinsLabel(coinsNum, locale),
          username,
        }),
      )
      setRecipient('')
      setCoins('')
      setMessage('')
      await refresh()
    } catch (err) {
      playSound('click')
      if (err instanceof ApiError && err.status === 404) {
        setActionError(t('mail.errRecipient404'))
      } else if (err instanceof ApiError && err.status === 422) {
        setActionError(t('mail.errCoins422'))
      } else if (err instanceof ApiError && err.status === 400) {
        setActionError(t('mail.errSelf400'))
      } else {
        setActionError(t('mail.errSend'))
      }
    } finally {
      setSubmitting(false)
    }
  }

  const formatClaimSummary = (res: ClaimParcelsResult) => {
    if (res.claimed_count === 0) {
      return t('mail.claimNoneReady')
    }
    const parts: string[] = []
    if (res.coins_claimed > 0) parts.push(t('mail.claimCoinsPart', { coins: formatCoinsLabel(res.coins_claimed, locale) }))
    if (res.items_queued > 0) {
      const deliveryWord = plural(locale, res.items_queued, {
        one: locale === 'en' ? 'item delivery' : 'доставка предмета',
        few: 'доставки предметов',
        many: 'доставок предметов',
        other: locale === 'en' ? 'item deliveries' : 'доставок предметов',
      })
      parts.push(t('mail.claimItemsPart', { count: res.items_queued, deliveryWord }))
    }
    const parcelWord = plural(locale, res.claimed_count, {
      one: locale === 'en' ? 'parcel' : 'посылка',
      few: 'посылки',
      many: 'посылок',
      other: locale === 'en' ? 'parcels' : 'посылок',
    })
    return t('mail.claimSummary', {
      count: res.claimed_count,
      parcelWord,
      parts: parts.join(', ') || t('mail.claimDoneFallback'),
    })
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
        setActionError(t('mail.errClaim409'))
      } else if (err instanceof ApiError && err.status === 404) {
        setActionError(t('mail.errClaim404'))
        await refresh()
      } else {
        setActionError(t('mail.errClaim'))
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
        setActionError(t('mail.errClaimAll409'))
      } else {
        setActionError(t('mail.errClaimAll'))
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
            {t('mail.title')}
          </h2>
          <p className="page-sub" style={{ marginTop: 4 }}>{t('mail.sub')}</p>
        </div>
        <span className="aero-badge" data-tone={pendingReceived.length > 0 ? 'info' : undefined}>
          {t('mail.pendingBadge', { count: pendingReceived.length })}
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
          <button className="btn" onClick={() => void refresh()}>{t('mail.retry')}</button>
        </div>
      )}

      <section className="aero-card">
        <div className="aero-card-head">
          <h3>{t('mail.incomingTitle', { count: pendingReceived.length })}</h3>
          {pendingReceived.length > 0 && (
            <button
              type="button"
              className="btn btn-primary"
              disabled={claimingId !== null}
              onClick={() => void handleClaimAll()}
            >
              {claimingId === 'all' ? t('mail.claimingBtn') : t('mail.claimAllBtn')}
            </button>
          )}
        </div>
        {pendingReceived.length > 0 ? (
          <>
            <p className="note" style={{ marginBottom: 12 }}>
              {t('mail.claimHowTo', { username })}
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
                      <strong>{parcelSummary(p, locale)}</strong>
                      <span className="aero-badge" data-tone="warn">{t('mail.readyBadge')}</span>
                    </div>
                    <div className="aero-item-meta">
                      {t('mail.fromSender', {
                        sender: displayPlayerName(p.sender_username),
                        date: formatDateTime(locale, p.created_at),
                      })}
                      {p.message && <span> — "{p.message}"</span>}
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn btn-primary"
                    disabled={claimingId !== null}
                    onClick={() => void handleClaimParcel(p.id)}
                  >
                    {claimingId === p.id ? t('mail.claimingBtn') : t('mail.claimBtn')}
                  </button>
                </li>
              ))}
            </ul>
          </>
        ) : (
          <p className="muted" style={{ fontSize: 13 }}>{t('mail.incomingEmpty')}</p>
        )}
      </section>

      <section className="aero-card">
        <div className="aero-card-head">
          <h3>{t('mail.sendTitle')}</h3>
        </div>
        <p className="page-sub" style={{ marginTop: 0, marginBottom: 14 }}>{t('mail.sendSub')}</p>

        <form onSubmit={(e) => void handleSendCoinParcel(e)} className="form">
          <div className="aero-grid-2">
            <div className="field">
              <label htmlFor="mail-recipient">{t('mail.recipientLabel')}</label>
              <input
                id="mail-recipient"
                type="text"
                placeholder={t('mail.recipientPlaceholder')}
                required
                maxLength={32}
                value={recipient}
                onChange={(e) => setRecipient(e.target.value)}
              />
            </div>
            <div className="field">
              <label htmlFor="mail-coins">{t('mail.coinsLabel')}</label>
              <input
                id="mail-coins"
                type="number"
                min="1"
                placeholder={t('mail.coinsPlaceholder')}
                required
                value={coins}
                onChange={(e) => setCoins(e.target.value)}
              />
            </div>
          </div>

          <div className="field">
            <label htmlFor="mail-message">{t('mail.noteLabel')}</label>
            <input
              id="mail-message"
              type="text"
              placeholder={t('mail.notePlaceholder')}
              maxLength={256}
              value={message}
              onChange={(e) => setMessage(e.target.value)}
            />
          </div>

          <div className="btn-row" style={{ justifyContent: 'space-between' }}>
            <button type="submit" className="btn btn-primary" disabled={submitting}>
              {submitting ? t('mail.sendingBtn') : t('mail.sendBtn')}
            </button>
            {onOpenInventory && (
              <button type="button" className="btn btn-quiet" onClick={onOpenInventory}>
                {t('mail.openInventoryBtn')}
              </button>
            )}
          </div>
        </form>
      </section>

      <section className="aero-card">
        <div className="aero-card-head">
          <h3>{t('mail.sentTitle', { count: mySent.length })}</h3>
        </div>
        {mySent.length > 0 ? (
          <ul className="aero-list">
            {mySent.slice(0, 10).map((p) => (
              <li key={p.id} className="aero-item-row" style={{ alignItems: 'center' }}>
                <div className="aero-item-main">
                  <div className="aero-item-title">
                    <strong>{parcelSummary(p, locale)}</strong>
                    <span className="muted" style={{ fontSize: 12 }}>
                      {t('mail.sentTo', { recipient: displayPlayerName(p.recipient_username) })}
                    </span>
                  </div>
                  <div className="aero-item-meta">
                    {t('mail.sentAt', { date: formatDateTime(locale, p.created_at) })}
                    {p.message && <span> · "{p.message}"</span>}
                  </div>
                </div>
                <span
                  className="aero-badge"
                  data-tone={p.status === 'claimed' ? 'ok' : p.status === 'cancelled' ? 'danger' : 'warn'}
                >
                  {p.status === 'claimed'
                    ? t('mail.statusClaimed')
                    : p.status === 'cancelled'
                      ? t('mail.statusCancelled')
                      : t('mail.statusPending')}
                </span>
              </li>
            ))}
          </ul>
        ) : (
          <p className="muted" style={{ fontSize: 13 }}>{t('mail.sentEmpty')}</p>
        )}
      </section>
    </div>
  )
}
