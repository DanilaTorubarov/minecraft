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
  type PlayerActivityEvent,
  type PlayerProfileView,
  type PlayerSearchEntry,
  type StatsAccount,
} from '../lib/api'
import { useAuth } from '../lib/auth-context'
import { formatDateTime, formatNumber } from '../lib/i18n'
import { itemName } from '../lib/inventory'
import { formatCoinsLabel } from '../lib/minigames'
import { displayPlayerName } from '../lib/playerName'
import {
  badgeProgressPercent,
  countUnlockedBadges,
  formatContractProgressPercent,
} from '../lib/profileFeed'
import { invalidateServerData } from '../lib/serverData'
import { playSound } from '../lib/sounds'
import { STAT_GROUPS, countersOf } from '../lib/statsFormat'
import { useI18n } from '../lib/useI18n'
import PlayerHead from '../components/PlayerHead'
import StatusBadge from '../components/StatusBadge'
import coinIcon from '../assets/icons/coin.png'
import collabIcon from '../assets/icons/vista-collab.png'

interface Props {
  visible: boolean
  embedded?: boolean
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
  embedded = false,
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
  const { locale, t } = useI18n()
  const [query, setQuery] = useState('')
  const [directoryFilter, setDirectoryFilter] = useState<'all' | 'online' | 'game'>('all')
  const [directorySort, setDirectorySort] = useState<'online' | 'playtime' | 'name'>('online')
  const [profileTab, setProfileTab] = useState<'overview' | 'stats'>('overview')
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
    if (!visible || embedded) return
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
            error: t('profile.errDirectory'),
          }))
        }
      }
    }, query.trim() ? 180 : 0)

    return () => {
      active = false
      window.clearTimeout(timer)
    }
  }, [visible, embedded, query, reloadKey, t])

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
            ? t('profile.errNotFound')
            : t('profile.errLoad')
        setProfileState({ key, data: null, error })
      }
    }

    void load()
    return () => {
      active = false
    }
  }, [visible, target, reloadKey, t])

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
      setActionNotice({ tone: 'error', text: t('profile.errDm') })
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
        text: t('profile.okClanInvite', { name: displayPlayerName(profile.username) }),
      })
    } catch (err) {
      playSound('click')
      if (err instanceof ApiError && err.status === 403) {
        setActionNotice({
          tone: 'error',
          text: t('profile.errClanPerm'),
        })
      } else if (err instanceof ApiError && err.status === 409) {
        setActionNotice({
          tone: 'error',
          text: t('profile.errClanConflict'),
        })
      } else {
        setActionNotice({ tone: 'error', text: t('profile.errClanGeneric') })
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
      setActionNotice({ tone: 'error', text: t('profile.errInvalidCoins') })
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
        text: t('profile.okParcel', {
          coins: formatCoinsLabel(coinsNum, locale),
          name: displayPlayerName(profile.username),
        }),
      })
    } catch (err) {
      playSound('click')
      if (err instanceof ApiError && err.status === 422) {
        setActionNotice({ tone: 'error', text: t('profile.errParcelCoins') })
      } else if (err instanceof ApiError && err.status === 400) {
        setActionNotice({ tone: 'error', text: t('profile.errParcelInvalid') })
      } else {
        setActionNotice({ tone: 'error', text: t('profile.errParcelFail') })
      }
    } finally {
      setActionBusy(null)
    }
  }

  const friendlyName = profile ? displayPlayerName(profile.username) : ''
  const statValues = profile?.stats ? countersOf(profile.stats) : null

  const visiblePlayers = directoryState.players
    .filter((entry) => {
      if (directoryFilter === 'game') return entry.status === 'in_game'
      if (directoryFilter === 'online') return entry.status !== 'offline'
      return true
    })
    .slice()
    .sort((a, b) => {
      if (directorySort === 'playtime') return b.play_seconds - a.play_seconds
      if (directorySort === 'name') return a.username.localeCompare(b.username)
      const aRank = a.status === 'in_game' ? 2 : a.status !== 'offline' ? 1 : 0
      const bRank = b.status === 'in_game' ? 2 : b.status !== 'offline' ? 1 : 0
      if (bRank !== aRank) return bRank - aRank
      return b.play_seconds - a.play_seconds
    })

  const content = (
    <div className="aero-list" style={{ gap: 14 }}>
      {!embedded && (
        <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap', justifyContent: 'space-between' }}>
          <input
            type="search"
            className="players-search-input"
            placeholder={t('profile.searchPlaceholder')}
            value={query}
            onChange={(e) => {
              setQuery(e.target.value)
              if (target) onClearTarget()
            }}
            aria-label={t('profile.searchAria')}
            style={{ flex: '1 1 240px', maxWidth: 360, minWidth: 180 }}
          />
          <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
            {target && (
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                onClick={() => onClearTarget()}
              >
                {t('profile.allPlayers')}
              </button>
            )}
            <button
              type="button"
              className="btn btn-secondary btn-sm"
              onClick={() => setReloadKey((k) => k + 1)}
            >
              {t('profile.refresh')}
            </button>
          </div>
        </div>
      )}

          {!target ? (
            <>
              <div style={{ display: 'flex', alignItems: 'flex-end', justifyContent: 'space-between', gap: 12, flexWrap: 'wrap' }}>
                <div className="page-head" style={{ marginBottom: 0 }}>
                  <h1 style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                    <img src={collabIcon} alt="" style={{ width: 24, height: 24, objectFit: 'contain' }} />
                    {t('profile.title')}
                  </h1>
                  <p className="page-sub" style={{ marginBottom: 0 }}>{t('profile.subtitle')}</p>
                </div>
                <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                  <div className="stats-filter-bar" role="tablist" aria-label={locale === 'en' ? 'Filter players' : 'Фильтр игроков'}>
                    {(['all', 'online', 'game'] as const).map((f) => (
                      <button
                        key={f}
                        type="button"
                        role="tab"
                        aria-selected={directoryFilter === f}
                        className={`stats-filter-pill${directoryFilter === f ? ' is-active' : ''}`}
                        onClick={() => setDirectoryFilter(f)}
                      >
                        {f === 'all'
                          ? (locale === 'en' ? 'All' : 'Все')
                          : f === 'online'
                            ? (locale === 'en' ? 'Online' : 'Онлайн')
                            : (locale === 'en' ? 'In game' : 'В игре')}
                      </button>
                    ))}
                  </div>
                  <select
                    className="players-sort-select"
                    value={directorySort}
                    onChange={(e) => setDirectorySort(e.target.value as 'online' | 'playtime' | 'name')}
                    aria-label={locale === 'en' ? 'Sort players' : 'Сортировка игроков'}
                  >
                    <option value="online">{locale === 'en' ? 'Sort: Online' : 'Сортировка: онлайн'}</option>
                    <option value="playtime">{locale === 'en' ? 'Sort: Playtime' : 'Сортировка: время'}</option>
                    <option value="name">{locale === 'en' ? 'Sort: Name' : 'Сортировка: ник'}</option>
                  </select>
                </div>
              </div>

              {directoryState.error && (
                <div className="note" data-tone="error" role="alert">
                  <p>{directoryState.error}</p>
                </div>
              )}

              {!directoryState.loaded ? (
                <p className="loading">{t('profile.loadingList')}</p>
              ) : visiblePlayers.length === 0 ? (
                <div className="note">
                  <p>{query.trim() ? t('profile.noMatches', { query }) : t('profile.noneYet')}</p>
                </div>
              ) : (
                <div
                  style={{
                    display: 'grid',
                    gridTemplateColumns: 'repeat(auto-fill, minmax(265px, 1fr))',
                    gap: 10,
                  }}
                >
                  {visiblePlayers.map((entry) => (
                    <button
                      key={entry.uuid}
                      type="button"
                      className="aero-card player-dir-card"
                      data-ui-sound="open"
                      onClick={() => onSelectTarget(entry.uuid)}
                      style={{
                        display: 'flex',
                        alignItems: 'center',
                        gap: 10,
                        padding: '10px 12px',
                        textAlign: 'left',
                        cursor: 'pointer',
                        width: '100%',
                        minHeight: 64,
                      }}
                    >
                      <PlayerHead username={entry.username} textureHash={entry.skin_hash} />
                      <div style={{ minWidth: 0, flex: 1 }}>
                        <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'nowrap' }}>
                          <strong style={{ fontSize: 14, color: 'var(--text)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                            {displayPlayerName(entry.username)}
                          </strong>
                          {entry.clan_tag && (
                            <span className="badge" style={{ fontSize: 10, flex: 'none' }}>[{entry.clan_tag}]</span>
                          )}
                        </div>
                        <div style={{ marginTop: 4, display: 'flex', alignItems: 'center', gap: 6, justifyContent: 'space-between', flexWrap: 'nowrap', fontSize: 11.5, color: 'var(--muted)', minWidth: 0 }}>
                          <StatusBadge status={entry.status} label={entry.status_label} compact />
                          <span style={{ whiteSpace: 'nowrap', flex: 'none' }}>{formatDuration(entry.play_seconds, locale)}</span>
                        </div>
                      </div>
                    </button>
                  ))}
                </div>
              )}
            </>
          ) : profileLoading ? (
            <p className="loading">{t('profile.loadingProfile')}</p>
          ) : profileError ? (
            <div className="note" data-tone="error" role="alert">
              <p>{profileError}</p>
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                onClick={() => (embedded ? setReloadKey((k) => k + 1) : onClearTarget())}
              >
                {embedded ? t('profile.refresh') : t('profile.browseAll')}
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
                          <span className="badge">[{profile.clan.tag}] {profile.clan.name} · {t(`clan.role.${profile.clan.role}`)}</span>
                        )}
                        {profile.is_self && <span className="badge">{t('profile.you')}</span>}
                        {!profile.linked && <span className="badge">{t('profile.unlinked')}</span>}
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
                            {t('profile.world', { world: profile.presence.world })}
                          </span>
                        )}
                        <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4, fontSize: 13, fontWeight: 600 }}>
                          <img src={coinIcon} alt="" style={{ width: 15, height: 15 }} />
                          {formatCoinsLabel(profile.coins, locale)}
                        </span>
                      </div>
                      {profile.stats && (
                        <p style={{ margin: '6px 0 0', fontSize: 12, color: 'var(--muted)' }}>
                          {t('profile.seenMeta', {
                            first: formatDate(profile.stats.first_seen_at, locale),
                            last: formatDate(profile.stats.last_seen_at, locale),
                          })}
                        </p>
                      )}
                    </div>
                  </div>

                  <div className="profile-hero-actions">
                  {profile.is_self ? (
                    !embedded && (
                      <button
                        type="button"
                        className="btn btn-primary btn-sm"
                        onClick={() => onOpenPlayerControls(profile.uuid)}
                      >
                        {t('profile.openControls')}
                      </button>
                    )
                  ) : (
                    <>
                      <button
                        type="button"
                        className="btn btn-primary btn-sm"
                        disabled={actionBusy === 'dm' || (user !== null && !profile.chat_user_id)}
                        title={
                          user === null
                            ? t('profile.dmTitleLogin')
                            : !profile.chat_user_id
                              ? t('profile.dmTitleUnlinked')
                              : t('profile.dmTitleReady', { name: friendlyName })
                        }
                        onClick={() => { void handleOpenDm() }}
                      >
                        {actionBusy === 'dm'
                          ? t('profile.dmOpening')
                          : !user
                            ? t('profile.dmLogin')
                            : profile.chat_user_id
                              ? t('profile.dmSend')
                              : t('profile.dmUnavailable')}
                      </button>

                      <button
                        type="button"
                        className="btn btn-secondary btn-sm"
                        disabled={user !== null && linkedAccounts.length === 0}
                        title={
                          user === null
                            ? t('profile.mailTitleLogin')
                            : linkedAccounts.length === 0
                              ? t('profile.mailTitleNeedLink')
                              : t('profile.mailTitleReady', { name: friendlyName })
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
                        {mailOpen ? t('profile.hideMail') : t('profile.sendMail')}
                      </button>

                      {user !== null && !profile.clan && (
                        <button
                          type="button"
                          className="btn btn-secondary btn-sm"
                          disabled={actionBusy === 'clan'}
                          onClick={() => { void handleInviteClan() }}
                        >
                          {actionBusy === 'clan' ? t('profile.inviting') : t('profile.inviteClan')}
                        </button>
                      )}
                    </>
                  )}

                  <button
                    type="button"
                    className="btn btn-secondary btn-sm"
                    onClick={() => onOpenMarketplaceSeller(profile.username)}
                  >
                    {t('profile.marketplaceBtn', { count: formatNumber(locale, profile.active_listings) })}
                  </button>

                  {embedded && (
                    <button
                      type="button"
                      className="btn btn-secondary btn-sm"
                      onClick={() => setReloadKey((k) => k + 1)}
                    >
                      {t('profile.refresh')}
                    </button>
                  )}

                  {!profile.is_self && (
                    <button
                      type="button"
                      className="btn btn-secondary btn-sm"
                      onClick={() => {
                        if (!user) {
                          onOpenAccount()
                          return
                        }
                        onOpenReportPlayer(profile.username)
                      }}
                    >
                      {t('profile.reportBtn')}
                    </button>
                  )}
                  </div>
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
                    className="profile-mail-form"
                    onSubmit={(e) => { void handleSendMail(e) }}
                  >
                    <div className="profile-mail-fields">
                      {linkedAccounts.length > 1 && (
                        <label className="profile-mail-field">
                          <span>{t('profile.fromAccount')}</span>
                          <select
                            value={effectiveSenderUuid}
                            onChange={(e) => setSenderUuid(e.target.value)}
                          >
                            {linkedAccounts.map((acc) => (
                              <option key={acc.uuid} value={acc.uuid}>
                                {displayPlayerName(acc.username)} ({formatCoinsLabel(acc.coins, locale)})
                              </option>
                            ))}
                          </select>
                        </label>
                      )}
                      <label className="profile-mail-field">
                        <span>{t('profile.coinsLabel')}</span>
                        <input
                          type="number"
                          min={1}
                          step={1}
                          required
                          placeholder={t('profile.coinsPlaceholder')}
                          value={parcelCoins}
                          onChange={(e) => setParcelCoins(e.target.value)}
                        />
                      </label>
                      <label className="profile-mail-field" style={{ flex: '2 1 220px' }}>
                        <span>{t('profile.noteLabel')}</span>
                        <input
                          type="text"
                          maxLength={140}
                          placeholder={t('profile.notePlaceholder', { name: friendlyName })}
                          value={parcelMessage}
                          onChange={(e) => setParcelMessage(e.target.value)}
                        />
                      </label>
                    </div>
                    <div className="profile-mail-actions">
                      <button type="button" className="btn btn-secondary btn-sm" onClick={() => setMailOpen(false)}>
                        {t('profile.cancel')}
                      </button>
                      <button type="submit" className="btn btn-primary btn-sm" disabled={actionBusy === 'mail'}>
                        {actionBusy === 'mail' ? t('profile.sendingParcel') : t('profile.sendParcelBtn', { name: friendlyName })}
                      </button>
                    </div>
                  </form>
                )}
              </section>

              <div className="profile-tabs-bar" role="tablist" aria-label={locale === 'en' ? 'Profile sections' : 'Разделы профиля'}>
                <button
                  type="button"
                  role="tab"
                  aria-selected={profileTab === 'overview'}
                  className={`stats-filter-pill${profileTab === 'overview' ? ' is-active' : ''}`}
                  onClick={() => setProfileTab('overview')}
                >
                  {locale === 'en' ? 'Overview' : 'Обзор'}
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={profileTab === 'stats'}
                  className={`stats-filter-pill${profileTab === 'stats' ? ' is-active' : ''}`}
                  onClick={() => setProfileTab('stats')}
                >
                  {locale === 'en' ? 'Statistics' : 'Статистика'}
                </button>
              </div>

              {profileTab === 'overview' && profile.contracts && (
                <section className="section" aria-label={t('profile.contractsTitle')}>
                  <div className="section-head">
                    <h2>{t('profile.contractsTitle')}</h2>
                    <span className="aero-badge">
                      {t('profile.contractsCompleted', { count: formatNumber(locale, profile.contracts.completed_count) })}
                    </span>
                  </div>
                  <div className="aero-card profile-contracts-card">
                    {profile.contracts.active ? (
                      <>
                        <div className="profile-contract-top">
                          <strong>{t('profile.contractActive')}</strong>
                          <span className="muted">
                            {t('profile.contractReward', { reward: formatCoinsLabel(profile.contracts.active.reward, locale) })}
                          </span>
                        </div>
                        <div className="profile-progress-row">
                          <div className="profile-progress-track" role="progressbar" aria-valuenow={formatContractProgressPercent(profile.contracts.active.progress, profile.contracts.active.target)} aria-valuemin={0} aria-valuemax={100}>
                            <div
                              className="profile-progress-fill"
                              style={{ width: `${formatContractProgressPercent(profile.contracts.active.progress, profile.contracts.active.target)}%` }}
                            />
                          </div>
                          <span className="muted" style={{ fontSize: 12, whiteSpace: 'nowrap' }}>
                            {t('profile.contractProgress', {
                              progress: formatNumber(locale, profile.contracts.active.progress),
                              target: formatNumber(locale, profile.contracts.active.target),
                            })}
                          </span>
                        </div>
                      </>
                    ) : (
                      <p className="muted" style={{ margin: 0, fontSize: 13 }}>{t('profile.contractNone')}</p>
                    )}
                  </div>
                </section>
              )}

              {profileTab === 'overview' && profile.badges && profile.badges.length > 0 && (
                <section className="section" aria-label={t('profile.badgesTitle')}>
                  <div className="section-head">
                    <h2>{t('profile.badgesTitle')}</h2>
                    <span className="aero-badge">
                      {t('profile.badgesUnlocked', {
                        unlocked: countUnlockedBadges(profile.badges),
                        total: profile.badges.length,
                      })}
                    </span>
                  </div>
                  <div className="profile-badges-grid">
                    {profile.badges.map((badge) => {
                      const pct = badgeProgressPercent(badge.value, badge.target)
                      return (
                        <div
                          key={badge.id}
                          className="aero-card profile-badge-card"
                          data-unlocked={badge.unlocked ? 'true' : 'false'}
                        >
                          <div className="profile-badge-head">
                            <strong>{t(`profile.badge.${badge.id}.title`)}</strong>
                            {badge.unlocked && <span className="aero-badge">{t('profile.badgeUnlocked')}</span>}
                          </div>
                          <p className="muted" style={{ margin: 0, fontSize: 12 }}>
                            {t(`profile.badge.${badge.id}.desc`)}
                          </p>
                          <div className="profile-progress-row">
                            <div className="profile-progress-track">
                              <div className="profile-progress-fill" style={{ width: `${pct}%` }} />
                            </div>
                            <span className="muted" style={{ fontSize: 11 }}>{pct}%</span>
                          </div>
                        </div>
                      )
                    })}
                  </div>
                </section>
              )}

              {profileTab === 'overview' && profile.activity && (
                <section className="section" aria-label={t('profile.activityTitle')}>
                  <div className="section-head"><h2>{t('profile.activityTitle')}</h2></div>
                  {profile.activity.length === 0 ? (
                    <p className="note" style={{ margin: 0 }}>{t('profile.activityEmpty')}</p>
                  ) : (
                    <ul className="rows profile-activity-list" style={{ margin: 0 }}>
                      {profile.activity.map((event: PlayerActivityEvent) => {
                        const meta = event.meta ?? {}
                        let description = event.kind
                        if (event.kind === 'minigame_win') {
                          const rawGame = typeof meta.game === 'string' ? meta.game : 'lucky_chest'
                          const gameLabel = ['lucky_chest', 'minesweeper', 'minefall'].includes(rawGame)
                            ? t(`profile.game.${rawGame}`)
                            : rawGame
                          description = t('profile.activity.minigame_win', {
                            amount: formatCoinsLabel(event.amount ?? 0, locale),
                            game: gameLabel,
                          })
                        } else if (event.kind === 'market_buy' || event.kind === 'market_sell') {
                          const key = typeof meta.item_key === 'string' ? meta.item_key : 'minecraft:air'
                          const displayName = typeof meta.display_name === 'string' ? meta.display_name : null
                          const qty = typeof meta.quantity === 'number' ? meta.quantity : 1
                          const label = itemName({
                            key,
                            amount: qty,
                            damage: null,
                            max_damage: null,
                            display_name: displayName,
                            enchantments: {},
                            icon: null,
                            fingerprint: null,
                          }, locale)
                          description = t(`profile.activity.${event.kind}`, {
                            qty,
                            item: label,
                            amount: formatCoinsLabel(event.amount ?? 0, locale),
                          })
                        } else if (event.kind === 'contract_paid') {
                          const targetVal = typeof meta.target === 'number' ? meta.target : 0
                          description = t('profile.activity.contract_paid', {
                            target: formatNumber(locale, targetVal),
                            amount: formatCoinsLabel(event.amount ?? 0, locale),
                          })
                        } else if (event.kind === 'clan_join') {
                          description = t('profile.activity.clan_join', {
                            tag: typeof meta.tag === 'string' ? meta.tag : '',
                            name: typeof meta.name === 'string' ? meta.name : '',
                          })
                        }
                        return (
                          <li key={event.id} className="row profile-activity-row">
                            <span>{description}</span>
                            <span className="muted" style={{ fontSize: 11, whiteSpace: 'nowrap' }}>
                              {formatDateTime(locale, event.created_at)}
                            </span>
                          </li>
                        )
                      })}
                    </ul>
                  )}
                </section>
              )}

              {profileTab === 'stats' && (statValues === null ? (
                <div className="note">
                  <p>{t('profile.noStats', { name: friendlyName })}</p>
                </div>
              ) : (
                <div className="stats-groups">
                  {STAT_GROUPS.map((group) => (
                    <section className="stats-group-card" key={group.id}>
                      <div className="stats-group-head">
                        <h2>{t(`stats.group.${group.id}`)}</h2>
                        <span className="count">{group.metrics.length}</span>
                      </div>
                      <div className="stats-tile-grid">
                        {group.metrics.map((metric) => (
                          <div className="stats-tile" key={metric.key}>
                            <span className="stats-tile-value">{metric.format(statValues[metric.key], locale)}</span>
                            <span className="stats-tile-label">{t(`stats.metric.${metric.key}`)}</span>
                          </div>
                        ))}
                      </div>
                    </section>
                  ))}
                </div>
              ))}
            </>
          ) : null}
    </div>
  )

  return embedded ? (
    content
  ) : (
    <div className="workspace stats-workspace">
      <main className="main">{content}</main>
    </div>
  )
}
