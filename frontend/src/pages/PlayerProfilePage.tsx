import { useEffect, useState, type FormEvent } from 'react'
import {
  ApiError,
  createChatConversation,
  formatDate,
  formatDuration,
  getPlayerProfile,
  inviteClanMember,
  searchPlayers,
  sendParcel,
  type PlayerProfileView,
  type PlayerSearchEntry,
  type StatsAccount,
} from '../lib/api'
import { useAuth } from '../lib/auth-context'
import { displayPlayerName } from '../lib/playerName'
import { invalidateServerData } from '../lib/serverData'
import { playSound } from '../lib/sounds'
import { STAT_GROUPS, countersOf } from '../lib/statsFormat'
import PlayerHead from '../components/PlayerHead'
import StatusBadge from '../components/StatusBadge'
import coinIcon from '../assets/icons/coin.png'
import globeIcon from '../assets/icons/vista-search-globe.png'

interface Props {
  visible: boolean
  target: { identifier: string; activation: number } | null
  linkedAccounts: StatsAccount[]
  onSelectTarget: (identifier: string) => void
  onClearTarget: () => void
  onOpenChatConversation: (conversationId: string) => void
  onOpenMarketplaceSeller: (username: string) => void
  onOpenReportPlayer: (username: string) => void
  onOpenPlayerControls: (uuid: string) => void
  onOpenAccount: () => void
}

export default function PlayerProfilePage({
  visible,
  target,
  linkedAccounts,
  onSelectTarget,
  onClearTarget,
  onOpenChatConversation,
  onOpenMarketplaceSeller,
  onOpenReportPlayer,
  onOpenPlayerControls,
  onOpenAccount,
}: Props) {
  const { user } = useAuth()
  const [query, setQuery] = useState('')
  const [directoryState, setDirectoryState] = useState<{
    loaded: boolean
    players: PlayerSearchEntry[]
    error: string
  }>({ loaded: false, players: [], error: '' })

  const [profileState, setProfileState] = useState<{
    key: string
    data: PlayerProfileView | null
    error: string
  }>({ key: '', data: null, error: '' })
  const [reloadKey, setReloadKey] = useState(0)

  const [actionBusy, setActionBusy] = useState<string | null>(null)
  const [actionNotice, setActionNotice] = useState<{ tone: 'ok' | 'error'; text: string } | null>(null)

  const [mailOpen, setMailOpen] = useState(false)
  const [senderUuid, setSenderUuid] = useState('')
  const [parcelCoins, setParcelCoins] = useState('')
  const [parcelMessage, setParcelMessage] = useState('')

  const targetKey = target ? `${target.identifier}:${target.activation}:${reloadKey}` : ''
  const [seenTargetKey, setSeenTargetKey] = useState(targetKey)
  if (targetKey !== seenTargetKey) {
    setSeenTargetKey(targetKey)
    setActionNotice(null)
    setMailOpen(false)
  }

  const effectiveSenderUuid =
    linkedAccounts.find((acc) => acc.uuid === senderUuid)?.uuid ?? linkedAccounts[0]?.uuid ?? ''

  useEffect(() => {
    if (!visible) return
    let active = true
    const timer = window.setTimeout(async () => {
      try {
        const res = await searchPlayers(query, 24)
        if (active) {
          setDirectoryState({ loaded: true, players: res.players, error: '' })
        }
      } catch {
        if (active) {
          setDirectoryState((prev) => ({
            loaded: true,
            players: prev.players,
            error: 'Could not load players from the server.',
          }))
        }
      }
    }, query.trim() ? 180 : 0)

    return () => {
      active = false
      window.clearTimeout(timer)
    }
  }, [visible, query, reloadKey])

  useEffect(() => {
    if (!visible || !target) return
    let active = true
    const key = `${target.identifier}:${target.activation}:${reloadKey}`

    const load = async () => {
      try {
        const data = await getPlayerProfile(target.identifier)
        if (active) {
          setProfileState({ key, data, error: '' })
        }
      } catch (err) {
        if (!active) return
        const error =
          err instanceof ApiError && err.status === 404
            ? 'Player not found on this server yet.'
            : 'Could not load this player profile. Please try again.'
        setProfileState({ key, data: null, error })
      }
    }

    void load()
    return () => {
      active = false
    }
  }, [visible, target, reloadKey])

  const profileLoading = Boolean(target && profileState.key !== targetKey)
  const profile = target && profileState.key === targetKey ? profileState.data : null
  const profileError = target && profileState.key === targetKey ? profileState.error : ''

  const handleOpenDm = async () => {
    if (!profile) return
    if (!user) {
      onOpenAccount()
      return
    }
    if (!profile.chat_user_id) return
    setActionBusy('dm')
    setActionNotice(null)
    try {
      const conv = await createChatConversation('dm', null, [profile.chat_user_id])
      playSound('open')
      onOpenChatConversation(conv.id)
    } catch {
      playSound('click')
      setActionNotice({ tone: 'error', text: 'Could not open direct conversation.' })
    } finally {
      setActionBusy(null)
    }
  }

  const handleInviteClan = async () => {
    if (!profile) return
    if (!user) {
      onOpenAccount()
      return
    }
    setActionBusy('clan')
    setActionNotice(null)
    try {
      await inviteClanMember(profile.username)
      playSound('done')
      setActionNotice({
        tone: 'ok',
        text: `Clan invitation sent to ${displayPlayerName(profile.username)}.`,
      })
    } catch (err) {
      playSound('click')
      if (err instanceof ApiError && err.status === 403) {
        setActionNotice({
          tone: 'error',
          text: 'Only a clan leader or officer can send clan invitations.',
        })
      } else if (err instanceof ApiError && err.status === 409) {
        setActionNotice({
          tone: 'error',
          text: 'This player is already in a clan or already has an active invite.',
        })
      } else {
        setActionNotice({ tone: 'error', text: 'Could not send clan invitation.' })
      }
    } finally {
      setActionBusy(null)
    }
  }

  const handleSendMail = async (e: FormEvent) => {
    e.preventDefault()
    if (!profile || !effectiveSenderUuid) return
    const coinsNum = Number(parcelCoins)
    if (!Number.isFinite(coinsNum) || coinsNum <= 0 || !Number.isInteger(coinsNum)) {
      setActionNotice({ tone: 'error', text: 'Enter a valid whole number of coins.' })
      return
    }
    setActionBusy('mail')
    setActionNotice(null)
    try {
      await sendParcel({
        sender_uuid: effectiveSenderUuid,
        recipient_username: profile.username,
        coins: coinsNum,
        message: parcelMessage.trim() || undefined,
      })
      playSound('done')
      invalidateServerData('stats')
      setParcelCoins('')
      setParcelMessage('')
      setMailOpen(false)
      setActionNotice({
        tone: 'ok',
        text: `Sent ${coinsNum.toLocaleString()} coins by mail to ${displayPlayerName(profile.username)}. They can claim it in game with /mail claim.`,
      })
    } catch (err) {
      playSound('click')
      if (err instanceof ApiError && err.status === 422) {
        setActionNotice({ tone: 'error', text: 'Not enough coins on the selected sender account.' })
      } else if (err instanceof ApiError && err.status === 400) {
        setActionNotice({ tone: 'error', text: 'Cannot send a parcel to yourself or invalid input.' })
      } else {
        setActionNotice({ tone: 'error', text: 'Failed to send mail parcel. Try again.' })
      }
    } finally {
      setActionBusy(null)
    }
  }

  const friendlyName = profile ? displayPlayerName(profile.username) : ''
  const statValues = profile?.stats ? countersOf(profile.stats) : null

  return (
    <div className="workspace stats-workspace">
      <main className="main">
        <div className="aero-list" style={{ gap: 16 }}>
          <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
            <input
              type="search"
              placeholder="Search player by nickname…"
              value={query}
              onChange={(e) => {
                setQuery(e.target.value)
                if (target) onClearTarget()
              }}
              aria-label="Search players"
              style={{ flex: '1 1 220px', minWidth: 180 }}
            />
            {target && (
              <button
                type="button"
                className="btn btn-quiet"
                onClick={() => onClearTarget()}
              >
                ← All players
              </button>
            )}
            <button
              type="button"
              className="btn btn-quiet"
              onClick={() => setReloadKey((k) => k + 1)}
            >
              Refresh
            </button>
          </div>

          {!target ? (
            <>
              <div className="page-head" style={{ marginBottom: 4 }}>
                <h1 style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                  <img src={globeIcon} alt="" style={{ width: 24, height: 24, objectFit: 'contain' }} />
                  Player Profiles
                </h1>
                <p className="page-sub">
                  Pick any player to inspect their server statistics, clan, online status, and send a message, parcel, or invite.
                </p>
              </div>

              {directoryState.error && (
                <div className="note" data-tone="error" role="alert">
                  <p>{directoryState.error}</p>
                </div>
              )}

              {!directoryState.loaded ? (
                <p className="loading">Loading players…</p>
              ) : directoryState.players.length === 0 ? (
                <div className="note">
                  <p>{query.trim() ? `No players matched "${query}".` : 'No players found yet.'}</p>
                </div>
              ) : (
                <div
                  style={{
                    display: 'grid',
                    gridTemplateColumns: 'repeat(auto-fill, minmax(230px, 1fr))',
                    gap: 10,
                  }}
                >
                  {directoryState.players.map((entry) => (
                    <button
                      key={entry.uuid}
                      type="button"
                      className="aero-card"
                      data-ui-sound="open"
                      onClick={() => onSelectTarget(entry.uuid)}
                      style={{
                        display: 'flex',
                        alignItems: 'center',
                        gap: 12,
                        padding: '12px 14px',
                        textAlign: 'left',
                        cursor: 'pointer',
                        width: '100%',
                      }}
                    >
                      <PlayerHead username={entry.username} textureHash={entry.skin_hash} />
                      <div style={{ minWidth: 0, flex: 1 }}>
                        <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
                          <strong style={{ fontSize: 14, color: 'var(--text)', overflow: 'hidden', textOverflow: 'ellipsis' }}>
                            {displayPlayerName(entry.username)}
                          </strong>
                          {entry.clan_tag && (
                            <span className="badge" style={{ fontSize: 10 }}>[{entry.clan_tag}]</span>
                          )}
                        </div>
                        <div style={{ marginTop: 4, display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap', fontSize: 12, color: 'var(--muted)' }}>
                          <StatusBadge status={entry.status} label={entry.status_label} compact />
                          <span>{formatDuration(entry.play_seconds)}</span>
                        </div>
                      </div>
                    </button>
                  ))}
                </div>
              )}
            </>
          ) : profileLoading ? (
            <p className="loading">Loading player profile…</p>
          ) : profileError ? (
            <div className="note" data-tone="error" role="alert">
              <p>{profileError}</p>
              <button type="button" className="btn" onClick={() => onClearTarget()}>
                Browse all players
              </button>
            </div>
          ) : profile ? (
            <>
              <section className="aero-card" style={{ padding: 16 }}>
                <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 16, flexWrap: 'wrap' }}>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 14, minWidth: 0 }}>
                    <PlayerHead username={profile.username} textureHash={profile.skin_hash} />
                    <div style={{ minWidth: 0 }}>
                      <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                        <h1 style={{ margin: 0, fontSize: 20 }}>{friendlyName}</h1>
                        {profile.clan && (
                          <span className="badge">[{profile.clan.tag}] {profile.clan.name} · {profile.clan.role}</span>
                        )}
                        {profile.is_self && <span className="badge">You</span>}
                        {!profile.linked && <span className="badge">Unlinked MC</span>}
                      </div>
                      <div style={{ display: 'flex', alignItems: 'center', gap: 10, flexWrap: 'wrap', marginTop: 6 }}>
                        <StatusBadge
                          status={profile.presence.status}
                          label={profile.presence.status_label}
                          ping={profile.presence.ping}
                          world={profile.presence.world}
                        />
                        {profile.presence.world && (
                          <span style={{ fontSize: 12, color: 'var(--muted)' }}>
                            World: {profile.presence.world}
                          </span>
                        )}
                        <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4, fontSize: 13, fontWeight: 600 }}>
                          <img src={coinIcon} alt="" style={{ width: 15, height: 15 }} />
                          {profile.coins.toLocaleString()} coins
                        </span>
                      </div>
                      {profile.stats && (
                        <p style={{ margin: '6px 0 0', fontSize: 12, color: 'var(--muted)' }}>
                          First seen {formatDate(profile.stats.first_seen_at)} · Last seen {formatDate(profile.stats.last_seen_at)}
                        </p>
                      )}
                    </div>
                  </div>
                </div>

                <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', marginTop: 14, paddingTop: 12, borderTop: '1px solid var(--line)' }}>
                  {profile.is_self ? (
                    <button
                      type="button"
                      className="btn btn-primary"
                      onClick={() => onOpenPlayerControls(profile.uuid)}
                    >
                      Open Player Controls
                    </button>
                  ) : (
                    <>
                      <button
                        type="button"
                        className="btn btn-primary"
                        disabled={actionBusy === 'dm' || (user !== null && !profile.chat_user_id)}
                        title={
                          user === null
                            ? 'Log in to message players'
                            : !profile.chat_user_id
                              ? 'This player has not linked a website account yet'
                              : `Open direct chat with ${friendlyName}`
                        }
                        onClick={() => { void handleOpenDm() }}
                      >
                        {actionBusy === 'dm'
                          ? 'Opening chat…'
                          : !user
                            ? 'Log in to message'
                            : profile.chat_user_id
                              ? 'Message in Chat'
                              : 'Chat unavailable (not linked)'}
                      </button>

                      <button
                        type="button"
                        className="btn"
                        disabled={user !== null && linkedAccounts.length === 0}
                        title={
                          user === null
                            ? 'Log in to send mail'
                            : linkedAccounts.length === 0
                              ? 'Link a Minecraft account first to send coins by mail'
                              : `Send coins or a note to ${friendlyName}`
                        }
                        onClick={() => {
                          if (!user) {
                            onOpenAccount()
                            return
                          }
                          setMailOpen((v) => !v)
                          setActionNotice(null)
                        }}
                      >
                        {mailOpen ? 'Hide mail form' : 'Send Mail / Coins'}
                      </button>

                      {user !== null && !profile.clan && (
                        <button
                          type="button"
                          className="btn"
                          disabled={actionBusy === 'clan'}
                          onClick={() => { void handleInviteClan() }}
                        >
                          {actionBusy === 'clan' ? 'Inviting…' : 'Invite to Clan'}
                        </button>
                      )}
                    </>
                  )}

                  <button
                    type="button"
                    className="btn"
                    onClick={() => onOpenMarketplaceSeller(profile.username)}
                  >
                    Marketplace ({profile.active_listings})
                  </button>

                  {!profile.is_self && (
                    <button
                      type="button"
                      className="btn btn-quiet"
                      onClick={() => {
                        if (!user) {
                          onOpenAccount()
                          return
                        }
                        onOpenReportPlayer(profile.username)
                      }}
                    >
                      Report Player
                    </button>
                  )}
                </div>

                {actionNotice && (
                  <p
                    className="note"
                    data-tone={actionNotice.tone === 'error' ? 'error' : undefined}
                    role={actionNotice.tone === 'error' ? 'alert' : 'status'}
                    style={{ marginTop: 10, marginBottom: 0 }}
                  >
                    {actionNotice.text}
                  </p>
                )}

                {mailOpen && user && linkedAccounts.length > 0 && (
                  <form
                    onSubmit={(e) => { void handleSendMail(e) }}
                    style={{
                      marginTop: 12,
                      paddingTop: 12,
                      borderTop: '1px solid var(--line)',
                      display: 'grid',
                      gap: 10,
                    }}
                  >
                    <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap' }}>
                      {linkedAccounts.length > 1 && (
                        <label style={{ display: 'grid', gap: 4, flex: '1 1 180px' }}>
                          <span style={{ fontSize: 12, color: 'var(--muted)' }}>From account</span>
                          <select
                            value={effectiveSenderUuid}
                            onChange={(e) => setSenderUuid(e.target.value)}
                          >
                            {linkedAccounts.map((acc) => (
                              <option key={acc.uuid} value={acc.uuid}>
                                {displayPlayerName(acc.username)} ({acc.coins.toLocaleString()} coins)
                              </option>
                            ))}
                          </select>
                        </label>
                      )}
                      <label style={{ display: 'grid', gap: 4, flex: '1 1 140px' }}>
                        <span style={{ fontSize: 12, color: 'var(--muted)' }}>Coins</span>
                        <input
                          type="number"
                          min={1}
                          step={1}
                          required
                          placeholder="e.g. 100"
                          value={parcelCoins}
                          onChange={(e) => setParcelCoins(e.target.value)}
                        />
                      </label>
                      <label style={{ display: 'grid', gap: 4, flex: '2 1 220px' }}>
                        <span style={{ fontSize: 12, color: 'var(--muted)' }}>Message (optional)</span>
                        <input
                          type="text"
                          maxLength={140}
                          placeholder={`Note for ${friendlyName}…`}
                          value={parcelMessage}
                          onChange={(e) => setParcelMessage(e.target.value)}
                        />
                      </label>
                    </div>
                    <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
                      <button type="button" className="btn btn-quiet" onClick={() => setMailOpen(false)}>
                        Cancel
                      </button>
                      <button type="submit" className="btn btn-primary" disabled={actionBusy === 'mail'}>
                        {actionBusy === 'mail' ? 'Sending…' : `Send Parcel to ${friendlyName}`}
                      </button>
                    </div>
                  </form>
                )}
              </section>

              {statValues === null ? (
                <div className="note">
                  <p>No in-game statistics reported for {friendlyName} yet.</p>
                </div>
              ) : (
                STAT_GROUPS.map((group) => (
                  <section className="section" key={group.title}>
                    <div className="section-head"><h2>{group.title}</h2></div>
                    <div className="stat-grid">
                      {group.metrics.map((metric) => (
                        <div className="stat-card" key={metric.key}>
                          <span className="stat-value">{metric.format(statValues[metric.key])}</span>
                          <span className="stat-label">{metric.label}</span>
                        </div>
                      ))}
                    </div>
                  </section>
                ))
              )}
            </>
          ) : null}
        </div>
      </main>
    </div>
  )
}
