import firewallOnIcon from '../assets/icons/vista-firewall-on.webp'
import firewallOffIcon from '../assets/icons/vista-firewall-off.webp'
import { useEffect, useRef, useState } from 'react'
import { useNavigate, useOutletContext } from 'react-router'
import {
  ApiError,
  confirmMcPasswordReset,
  deleteMyAccount,
  deleteMyAvatar,
  formatCountdown,
  formatDate,
  getDiscordLink,
  getTelegramLink,
  listLinks,
  sharedMessage,
  startDiscordOAuth,
  startLink,
  startMcPasswordReset,
  startTelegramLink,
  unlink,
  unlinkDiscord,
  unlinkTelegram,
  updateMyProfile,
  uploadMyAvatar,
  type DiscordLinkStatus,
  type LinkCode,
  type LinkedAccount,
  type TelegramLinkCode,
  type TelegramLinkStatus,
} from '../lib/api'
import { useAuth } from '../lib/auth-context'
import { invalidateServerData } from '../lib/serverData'
import { playSound } from '../lib/sounds'
import { linkCommand } from '../lib/linkCommand'
import { displayPlayerName } from '../lib/playerName'
import { usePresence } from '../lib/usePresence'
import { useStatistics } from '../lib/useStatistics'
import { useI18n } from '../lib/useI18n'
import StatusBadge from '../components/StatusBadge'
import BankTransferCard from '../components/BankTransferCard'
import WindowToolbar from '../components/WindowToolbar'
import { UNKNOWN } from '../lib/rules'
import { useGameRules } from '../lib/useGameRules'
import { pollLive } from '../lib/live'


function DiscordGlyph() {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
      <path d="M20.317 4.37a19.79 19.79 0 0 0-4.885-1.515.074.074 0 0 0-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 0 0-5.487 0 12.64 12.64 0 0 0-.617-1.25.077.077 0 0 0-.079-.037A19.736 19.736 0 0 0 3.677 4.37a.07.07 0 0 0-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 0 0 .031.057 19.9 19.9 0 0 0 5.993 3.03.078.078 0 0 0 .084-.028c.462-.63.874-1.295 1.226-1.994a.076.076 0 0 0-.041-.106 13.1 13.1 0 0 1-1.872-.892.077.077 0 0 1-.008-.128 10.2 10.2 0 0 0 .372-.292.074.074 0 0 1 .077-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 0 1 .078.01c.12.098.246.198.373.292a.077.077 0 0 1-.006.127 12.3 12.3 0 0 1-1.873.892.077.077 0 0 0-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 0 0 .084.028 19.84 19.84 0 0 0 6.002-3.03.077.077 0 0 0 .032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 0 0-.031-.028zM8.02 15.33c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.956-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.956 2.418-2.157 2.418zm7.975 0c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.955-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.946 2.418-2.157 2.418z" />
    </svg>
  )
}

function TelegramGlyph() {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
      <path d="M11.944 0A12 12 0 0 0 0 12a12 12 0 0 0 12 12 12 12 0 0 0 12-12A12 12 0 0 0 12 0h-.056zm4.962 7.224c.1-.002.321.023.465.14a.506.506 0 0 1 .171.325c.016.093.036.306.02.472-.18 1.898-.962 6.502-1.36 8.627-.168.9-.499 1.201-.82 1.23-.696.065-1.225-.46-1.9-.902-1.056-.693-1.653-1.124-2.678-1.8-1.185-.78-.417-1.21.258-1.91.177-.184 3.247-2.977 3.307-3.23.007-.032.014-.15-.056-.212s-.174-.041-.249-.024c-.106.024-1.793 1.14-5.061 3.345-.48.33-.913.49-1.302.48-.428-.008-1.252-.241-1.865-.44-.752-.245-1.349-.374-1.297-.789.027-.216.325-.437.893-.663 3.498-1.524 5.83-2.529 6.998-3.014 3.332-1.386 4.025-1.627 4.476-1.635z" />
    </svg>
  )
}

function CabinetPage() {
  const { user, refresh: refreshAuth, signOut } = useAuth()
  const navigate = useNavigate()
  const outlet = useOutletContext<{ openPlayer?: (uuid?: string) => void } | null>()
  const { locale, t } = useI18n()
  const accountLimit = useGameRules()?.max_linked_accounts
  const { presence } = usePresence(true)
  const { stats } = useStatistics(user?.id)

  const [accounts, setAccounts] = useState<LinkedAccount[]>([])
  // Unknown yet: the server refuses one too many by itself.
  const canLinkMore = accountLimit === undefined || accounts.length < accountLimit
  const [loaded, setLoaded] = useState(false)
  const [loadError, setLoadError] = useState('')
  const [refreshVersion, setRefreshVersion] = useState(0)
  const [error, setError] = useState('')

  const [code, setCode] = useState<LinkCode | null>(null)
  const [expiresAt, setExpiresAt] = useState(0)
  const [now, setNow] = useState(0)
  const [issuing, setIssuing] = useState(false)
  const [copied, setCopied] = useState(false)
  const [copyFailed, setCopyFailed] = useState(false)
  const [editingProfile, setEditingProfile] = useState(false)
  const [editNickname, setEditNickname] = useState('')
  const [editBio, setEditBio] = useState('')
  const [profileSaving, setProfileSaving] = useState(false)
  const [avatarBusy, setAvatarBusy] = useState(false)
  const [profileNotice, setProfileNotice] = useState<{ tone: 'ok' | 'error'; text: string } | null>(null)
  const avatarInputRef = useRef<HTMLInputElement>(null)
  const [linking, setLinking] = useState(false)
  const [removing, setRemoving] = useState<string | null>(null)
  const [mcResetTarget, setMcResetTarget] = useState<string | null>(null)
  const [mcResetPassword, setMcResetPassword] = useState('')
  const [mcResetChallenge, setMcResetChallenge] = useState('')
  const [mcResetExpiresAt, setMcResetExpiresAt] = useState(0)
  const [mcResetCode, setMcResetCode] = useState('')
  const [mcResetBusy, setMcResetBusy] = useState(false)
  const [mcResetError, setMcResetError] = useState('')
  const [mcResetSuccess, setMcResetSuccess] = useState<{ uuid: string; username: string } | null>(null)
  const [discord, setDiscord] = useState<DiscordLinkStatus | null>(null)
  const [discordNotice, setDiscordNotice] = useState<{ tone: 'success' | 'error'; text: string } | null>(() => {
    const status = new URLSearchParams(window.location.search).get('discord')
    if (status === 'linked') return { tone: 'success', text: t('cabinet.discordNoticeLinked') }
    if (status === 'conflict') return { tone: 'error', text: t('cabinet.discordNoticeConflict') }
    if (status === 'error') return { tone: 'error', text: t('cabinet.discordNoticeError') }
    return null
  })
  const [discordBusy, setDiscordBusy] = useState(false)
  const [deleteOpen, setDeleteOpen] = useState(false)
  const [deletePassword, setDeletePassword] = useState('')
  const [deleteBusy, setDeleteBusy] = useState(false)
  const [deleteError, setDeleteError] = useState('')
  const [telegram, setTelegram] = useState<TelegramLinkStatus | null>(null)
  const [telegramCode, setTelegramCode] = useState<TelegramLinkCode | null>(null)
  const [telegramCopied, setTelegramCopied] = useState(false)
  const [telegramError, setTelegramError] = useState('')
  const [telegramBusy, setTelegramBusy] = useState(false)
  const accountsBeforeCode = useRef(new Set<string>())

  function closeMcReset() {
    setMcResetTarget(null)
    setMcResetPassword('')
    setMcResetChallenge('')
    setMcResetExpiresAt(0)
    setMcResetCode('')
    setMcResetError('')
  }

  function openMcReset(uuid: string) {
    if (mcResetTarget === uuid) {
      closeMcReset()
      return
    }
    setMcResetTarget(uuid)
    setMcResetPassword('')
    setMcResetChallenge('')
    setMcResetExpiresAt(0)
    setMcResetCode('')
    setMcResetError('')
    setMcResetSuccess(null)
  }

  async function handleMcResetStart(event: React.FormEvent, uuid: string) {
    event.preventDefault()
    if (!mcResetPassword || mcResetBusy) return
    setMcResetBusy(true)
    setMcResetError('')
    try {
      const res = await startMcPasswordReset(uuid, mcResetPassword)
      setMcResetChallenge(res.challenge)
      setMcResetExpiresAt(Date.now() + res.expires_in * 1000)
      setNow(Date.now())
      setMcResetPassword('')
      setMcResetCode('')
      playSound('open')
    } catch (problem) {
      if (problem instanceof ApiError) {
        if (problem.status === 401) setMcResetError(t('cabinet.mcResetBadPassword'))
        else if (problem.status === 429) setMcResetError(t('cabinet.mcResetCooldown'))
        else if (problem.status === 503) setMcResetError(t('cabinet.mcResetSmtpError'))
        else setMcResetError(messageFor(problem, t('cabinet.mcResetError')))
      } else {
        setMcResetError(t('cabinet.mcResetError'))
      }
    } finally {
      setMcResetBusy(false)
    }
  }

  async function handleMcResetConfirm(event: React.FormEvent, uuid: string) {
    event.preventDefault()
    if (!mcResetChallenge || mcResetCode.trim().length !== 6 || mcResetBusy) return
    setMcResetBusy(true)
    setMcResetError('')
    try {
      const queued = await confirmMcPasswordReset(uuid, mcResetChallenge, mcResetCode.trim())
      setMcResetSuccess({ uuid: queued.uuid, username: queued.username })
      closeMcReset()
      playSound('done')
    } catch (problem) {
      if (problem instanceof ApiError) {
        if (problem.status === 400) setMcResetError(t('cabinet.mcResetBadCode'))
        else if (problem.status === 429) setMcResetError(t('cabinet.mcResetCooldown'))
        else setMcResetError(messageFor(problem, t('cabinet.mcResetError')))
      } else {
        setMcResetError(t('cabinet.mcResetError'))
      }
    } finally {
      setMcResetBusy(false)
    }
  }

  function messageFor(problem: unknown, fallback: string): string {
    if (problem instanceof ApiError) {
      const shared = sharedMessage(problem.status, locale)
      if (shared !== null) {
        return shared
      }
    }
    return fallback
  }

  useEffect(() => {
    const params = new URLSearchParams(window.location.search)
    const status = params.get('discord')
    if (status !== null) {
      if (status === 'linked') playSound('done')
      params.delete('discord')
      const next = params.toString()
      window.history.replaceState(null, '', next ? `${window.location.pathname}?${next}` : window.location.pathname)
    }
  }, [])

  useEffect(() => {
    let active = true
    void (async () => {
      try {
        const status = await getDiscordLink()
        if (active) setDiscord(status)
      } catch {
        // Keep Discord section hidden/neutral if unavailable.
      }
    })()
    return () => { active = false }
  }, [refreshVersion])

  useEffect(() => {
    let active = true
    void (async () => {
      try {
        const status = await getTelegramLink()
        if (active) setTelegram(status)
      } catch {
        // Keep Telegram section hidden/neutral if unavailable.
      }
    })()
    return () => { active = false }
  }, [refreshVersion])

  async function issueTelegramCode() {
    setTelegramBusy(true)
    setTelegramError('')
    setTelegramCopied(false)
    try {
      const issued = await startTelegramLink()
      setTelegramCode(issued)
    } catch (problem) {
      setTelegramError(messageFor(problem, t('cabinet.telegramActionError')))
    } finally {
      setTelegramBusy(false)
    }
  }

  async function copyTelegramCommand() {
    if (!telegramCode) return
    try {
      await navigator.clipboard.writeText(`/link ${telegramCode.code}`)
      playSound('copy')
      setTelegramCopied(true)
    } catch {
      setTelegramCopied(false)
    }
  }

  async function disconnectTelegram() {
    setTelegramBusy(true)
    setTelegramError('')
    try {
      await unlinkTelegram()
      setTelegramCode(null)
      setTelegramCopied(false)
      setTelegram((prev) => (prev ? { ...prev, account: null } : prev))
    } catch (problem) {
      setTelegramError(messageFor(problem, t('cabinet.telegramActionError')))
    } finally {
      setTelegramBusy(false)
    }
  }

  async function connectDiscord() {
    setDiscordBusy(true)
    setDiscordNotice(null)
    try {
      const { url } = await startDiscordOAuth()
      window.location.assign(url)
    } catch (problem) {
      setDiscordNotice({
        tone: 'error',
        text: messageFor(problem, t('cabinet.discordActionError')),
      })
      setDiscordBusy(false)
    }
  }

  async function disconnectDiscord() {
    setDiscordBusy(true)
    setDiscordNotice(null)
    try {
      await unlinkDiscord()
      setDiscord((prev) => (prev ? { ...prev, account: null } : prev))
    } catch (problem) {
      setDiscordNotice({
        tone: 'error',
        text: messageFor(problem, t('cabinet.discordActionError')),
      })
    } finally {
      setDiscordBusy(false)
    }
  }

  useEffect(() => {
    let active = true
    let pending = false
    async function refresh() {
      if (pending) return
      pending = true
      try {
        const found = await listLinks()
        if (!active) return
        setAccounts(found)
        setLoadError('')
        setLoaded(true)
        if (code !== null && found.some((account) => !accountsBeforeCode.current.has(account.uuid))) {
          setCode(null)
          setLinking(false)
          playSound('done')
          invalidateServerData('stats')
        }
      } catch (problem) {
        if (active) {
          const shared = problem instanceof ApiError ? sharedMessage(problem.status, locale) : null
          setLoadError(shared ?? t('cabinet.loadError'))
        }
      } finally {
        pending = false
      }
    }
    void refresh()
    const onFocus = () => { void refresh() }
    const onVisible = () => {
      if (document.visibilityState === 'visible') void refresh()
    }
    window.addEventListener('focus', onFocus)
    document.addEventListener('visibilitychange', onVisible)
    const stop = code === null ? undefined : pollLive(['links'], () => {
      if (Date.now() <= expiresAt + 5000) void refresh()
    }, 3000)
    return () => {
      active = false
      stop?.()
      window.removeEventListener('focus', onFocus)
      document.removeEventListener('visibilitychange', onVisible)
    }
  }, [code, expiresAt, refreshVersion, locale, t])

  useEffect(() => {
    if (code === null) {
      return
    }
    const timer = window.setInterval(() => setNow(Date.now()), 1000)
    return () => window.clearInterval(timer)
  }, [code])

  async function issueCode() {
    setIssuing(true)
    setCopied(false)
    setCopyFailed(false)
    try {
      const issued = await startLink()
      accountsBeforeCode.current = new Set(accounts.map((account) => account.uuid))
      setCode(issued)
      setExpiresAt(Date.now() + issued.expires_in * 1000)
      setNow(Date.now())
      setError('')
    } catch (problem) {
      setError(
        problem instanceof ApiError && problem.status === 422
          ? t('cabinet.limitReachedError')
          : messageFor(problem, t('cabinet.codeCreateError')),
      )
    } finally {
      setIssuing(false)
    }
  }

  async function copyCommand() {
    if (code === null || Date.now() >= expiresAt) {
      return
    }
    try {
      await navigator.clipboard.writeText(linkCommand(code.code))
      playSound('copy')
      setCopied(true)
      setCopyFailed(false)
    } catch {
      setCopied(false)
      setCopyFailed(true)
    }
  }

  async function remove(uuid: string) {
    setRemoving(uuid)
    try {
      await unlink(uuid)
      playSound('done')
      setAccounts((current) => current.filter((account) => account.uuid !== uuid))
      invalidateServerData('stats')
      setRefreshVersion((version) => version + 1)
      setError('')
    } catch (problem) {
      setError(
        problem instanceof ApiError && problem.status === 409
          ? t('cabinet.unlinkBusyError')
          : messageFor(problem, t('cabinet.unlinkError')),
      )
    } finally {
      setRemoving(null)
    }
  }

  if (user === null) {
    return null
  }

  const linked = accounts.length > 0
  const secondsLeft =
    code === null ? 0 : Math.max(0, Math.ceil((expiresAt - now) / 1000))
  const expired = code !== null && secondsLeft === 0
  const initials = (user.displayed_nickname || user.login_displayed || '?').slice(0, 1).toUpperCase()
  const ru = locale === 'ru'

  return (
    <div className="acct-shell">
      <WindowToolbar
        title={t('cabinet.title')}
        status={<>{t('cabinet.signedInAs', { login: '' })}<strong>{user.login_displayed}</strong></>}
      />

      {error !== '' && (
        <p className="note" data-tone="error" role="alert">
          {error}
        </p>
      )}

      {loadError !== '' && (
        <div className="note" data-tone="error" role="alert">
          <p>{loadError}</p>
          <button type="button" className="btn" onClick={() => setRefreshVersion((version) => version + 1)}>
            {t('cabinet.retryLoad')}
          </button>
        </div>
      )}

      {loaded ? (
        <div className="acct-layout">
          <div className="acct-main">
            {/* Minecraft Link Status Hero (shown only when unlinked; merged into linked card otherwise) */}
            {!linked && (
              <section className="acct-card acct-status-card" data-state="pending">
                <img
                  className="status-icon"
                  src={firewallOffIcon}
                  alt=""
                  aria-hidden="true"
                />
                <div style={{ minWidth: 0 }}>
                  <h2 className="acct-status-title">{t('cabinet.noMcLinked')}</h2>
                  <p className="acct-status-sub">{t('cabinet.unlinkedHint')}</p>
                </div>
                <span className="acct-pill">{t('cabinet.stateUnlinked')}</span>
              </section>
            )}

            {/* Unified Linked Minecraft Accounts Card */}
            {linked && (
              <section className="acct-card">
                <div className="acct-card-head">
                  <div className="acct-card-title-group">
                    <img className="acct-shield-sm" src={firewallOnIcon} alt="" aria-hidden="true" />
                    <h2>{t('cabinet.linkedListTitle')}</h2>
                    <span className="acct-pill" data-tone="success">{accounts.length} / {(accountLimit ?? UNKNOWN)}</span>
                  </div>
                  {!linking && canLinkMore && (
                    <button
                      type="button"
                      className="btn btn-secondary btn-sm"
                      onClick={() => setLinking(true)}
                    >
                      {t('cabinet.linkAnotherBtn')}
                    </button>
                  )}
                </div>

                <ul style={{ listStyle: 'none', margin: 0, padding: 0 }}>
                  {accounts.map((account) => {
                    const accPresence = presence?.accounts.find(
                      (a) => a.uuid.toLowerCase() === account.uuid.toLowerCase(),
                    )
                    const isResetOpen = mcResetTarget === account.uuid
                    const isResetDone = mcResetSuccess?.uuid === account.uuid
                    const resetRemaining = Math.max(0, Math.ceil((mcResetExpiresAt - now) / 1000))
                    return (
                      <li className="acct-linked-row" key={account.uuid}>
                        <div style={{ minWidth: 0 }}>
                          <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                            <button
                              type="button"
                              className="row-name account-name-link"
                              onClick={() => outlet?.openPlayer?.(account.uuid)}
                            >
                              {displayPlayerName(account.username)}
                            </button>
                            <StatusBadge
                              status={accPresence?.status ?? 'offline'}
                              label={accPresence?.status_label}
                              ping={accPresence?.ping}
                              world={accPresence?.world}
                              compact
                            />
                          </div>
                          <span className="row-id" title={account.uuid}>
                            {account.uuid}
                          </span>
                          <span className="acct-linked-date">{t('cabinet.linkedDate', { date: formatDate(account.linked_at, locale) })}</span>
                        </div>
                        <div className="acct-linked-actions" style={{ flexWrap: 'wrap' }}>
                          <button
                            type="button"
                            className="btn btn-quiet btn-sm"
                            onClick={() => openMcReset(account.uuid)}
                            disabled={removing === account.uuid}
                          >
                            {isResetOpen ? t('cabinet.mcResetCancel') : t('cabinet.mcResetBtn')}
                          </button>
                          <button
                            type="button"
                            className="btn btn-quiet btn-danger btn-sm"
                            onClick={() => remove(account.uuid)}
                            disabled={removing === account.uuid}
                          >
                            {removing === account.uuid ? t('cabinet.unlinking') : t('cabinet.unlink')}
                          </button>
                        </div>

                        {isResetDone && !isResetOpen && (
                          <div
                            role="status"
                            style={{
                              gridColumn: '1 / -1',
                              marginTop: 10,
                              padding: '10px 12px',
                              borderRadius: 10,
                              background: 'var(--status-ok-bg, color-mix(in srgb, var(--success) 12%, transparent))',
                              border: '1px solid var(--status-ok-border, color-mix(in srgb, var(--success) 35%, transparent))',
                              fontSize: '0.88rem',
                            }}
                          >
                            {t('cabinet.mcResetSuccess', { name: displayPlayerName(mcResetSuccess.username) })}
                          </div>
                        )}

                        {isResetOpen && (
                          <div
                            style={{
                              gridColumn: '1 / -1',
                              marginTop: 12,
                              padding: 14,
                              borderRadius: 12,
                              background: 'var(--surface-well, rgba(255, 255, 255, 0.45))',
                              border: '1px solid var(--border-subtle, rgba(0, 0, 0, 0.1))',
                            }}
                          >
                            <div style={{ fontWeight: 600, marginBottom: 4 }}>
                              {t('cabinet.mcResetTitle', { name: displayPlayerName(account.username) })}
                            </div>
                            {!mcResetChallenge ? (
                              <form onSubmit={(e) => void handleMcResetStart(e, account.uuid)}>
                                <p style={{ margin: '0 0 10px', fontSize: '0.85rem', opacity: 0.85 }}>
                                  {t('cabinet.mcResetStep1Hint')}
                                </p>
                                <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
                                  <input
                                    type="password"
                                    className="input"
                                    value={mcResetPassword}
                                    onChange={(e) => setMcResetPassword(e.target.value)}
                                    placeholder={t('cabinet.mcResetPasswordLabel')}
                                    aria-label={t('cabinet.mcResetPasswordLabel')}
                                    autoComplete="current-password"
                                    required
                                    style={{ flex: '1 1 200px', minWidth: 0 }}
                                  />
                                  <button type="submit" className="btn btn-primary btn-sm" disabled={mcResetBusy || !mcResetPassword}>
                                    {mcResetBusy ? t('cabinet.mcResetSending') : t('cabinet.mcResetSendCode')}
                                  </button>
                                  <button type="button" className="btn btn-quiet btn-sm" onClick={closeMcReset} disabled={mcResetBusy}>
                                    {t('cabinet.mcResetCancel')}
                                  </button>
                                </div>
                              </form>
                            ) : (
                              <form onSubmit={(e) => void handleMcResetConfirm(e, account.uuid)}>
                                <p style={{ margin: '0 0 10px', fontSize: '0.85rem', opacity: 0.85 }}>
                                  {t('cabinet.mcResetStep2Hint', { time: formatCountdown(resetRemaining) })}
                                </p>
                                <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
                                  <input
                                    type="text"
                                    inputMode="numeric"
                                    pattern="[0-9]{6}"
                                    maxLength={6}
                                    className="input"
                                    value={mcResetCode}
                                    onChange={(e) => setMcResetCode(e.target.value.replace(/\D/g, '').slice(0, 6))}
                                    placeholder="000000"
                                    aria-label={t('cabinet.mcResetCodeLabel')}
                                    autoComplete="one-time-code"
                                    required
                                    style={{ flex: '0 1 140px', letterSpacing: '0.2em', textAlign: 'center' }}
                                  />
                                  <button
                                    type="submit"
                                    className="btn btn-primary btn-sm"
                                    disabled={mcResetBusy || mcResetCode.length !== 6}
                                  >
                                    {mcResetBusy ? t('cabinet.mcResetConfirming') : t('cabinet.mcResetConfirm')}
                                  </button>
                                  <button type="button" className="btn btn-quiet btn-sm" onClick={closeMcReset} disabled={mcResetBusy}>
                                    {t('cabinet.mcResetCancel')}
                                  </button>
                                </div>
                              </form>
                            )}
                            {mcResetError && (
                              <div className="field-error" role="alert" style={{ marginTop: 8 }}>
                                {mcResetError}
                              </div>
                            )}
                          </div>
                        )}
                      </li>
                    )
                  })}
                </ul>
              </section>
            )}

            {/* Step-by-step Minecraft Linking Card */}
            {(!linked || linking) && canLinkMore && (
              <section className="acct-card">
                <div className="acct-card-head">
                  <h2>{linked ? t('cabinet.linkAnotherTitle') : t('cabinet.linkTitle')}</h2>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                    <span className="acct-pill">{accounts.length} / {(accountLimit ?? UNKNOWN)}</span>
                    {linked && (
                      <button
                        type="button"
                        className="btn btn-quiet btn-sm"
                        onClick={() => setLinking(false)}
                      >
                        {t('cabinet.cancel')}
                      </button>
                    )}
                  </div>
                </div>

                <ol className="acct-steps">
                  <li className="acct-step">
                    <span className="acct-step-num">1</span>
                    <div>
                      <strong>{ru ? 'Создайте код' : 'Generate code'}</strong>
                      <span>{ru ? 'Действует 5 минут' : 'Valid for 5 minutes'}</span>
                    </div>
                  </li>
                  <li className="acct-step">
                    <span className="acct-step-num">2</span>
                    <div>
                      <strong>{ru ? 'Скопируйте команду' : 'Copy command'}</strong>
                      <span>{ru ? 'Одним кликом' : 'One-click copy'}</span>
                    </div>
                  </li>
                  <li className="acct-step">
                    <span className="acct-step-num">3</span>
                    <div>
                      <strong>{ru ? 'Введите в игре' : 'Run in game'}</strong>
                      <span><code>/website link</code></span>
                    </div>
                  </li>
                </ol>

                {code === null || expired ? (
                  <div className="btn-row" style={{ alignItems: 'center' }}>
                    <button
                      type="button"
                      className="btn btn-primary"
                      onClick={issueCode}
                      disabled={issuing}
                    >
                      {issuing
                        ? t('cabinet.creatingCode')
                        : expired
                          ? t('cabinet.createNewCode')
                          : t('cabinet.createCode')}
                    </button>
                    {expired && <span className="code-expiry">{t('cabinet.lastCodeExpired')}</span>}
                  </div>
                ) : (
                  <>
                    <div className="code">
                      <span className="code-label">{t('cabinet.linkCodeLabel')}</span>
                      <span className="code-value">{code.code}</span>
                      <span className="code-expiry">
                        {t('cabinet.expiresIn', { time: formatCountdown(secondsLeft) })}
                      </span>
                      <button
                        type="button"
                        className="btn btn-primary code-copy"
                        onClick={copyCommand}
                        data-ui-sound="none"
                      >
                        {copied ? t('cabinet.copiedCommand') : t('cabinet.copyCommand')}
                      </button>
                    </div>
                    <p className="code-hint">
                      {t('cabinet.pasteHint', { command: linkCommand(code.code) })}
                    </p>
                    <p className="visually-hidden" role="status">{copied ? t('cabinet.copiedAria') : ''}</p>
                    {copyFailed && <p className="code-hint" role="status">{t('cabinet.copyFailed')}</p>}
                  </>
                )}
              </section>
            )}

            {!canLinkMore && <p className="note">{t('cabinet.limitReachedNote')}</p>}

            {/* Compact Side-by-Side Discord & Telegram Integrations */}
            {((discord !== null && discord.enabled !== false) || telegram !== null) && (
              <div className="acct-integrations-grid">
                {discord !== null && discord.enabled !== false && (
                  <section className="acct-integration-card">
                    <div className="acct-integration-body">
                      <div className="acct-card-head">
                        <div className="acct-card-title-group">
                          <span className="acct-integration-icon" data-brand="discord">
                            <DiscordGlyph />
                          </span>
                          <h2>{t('cabinet.discordTitle')}</h2>
                        </div>
                        <span className="acct-pill" data-tone={discord.account ? 'success' : undefined}>
                          {discord.account
                            ? (ru ? 'Подключён' : 'Connected')
                            : (ru ? 'Не подключён' : 'Not linked')}
                        </span>
                      </div>

                      {discordNotice !== null && (
                        <p
                          className="note"
                          data-tone={discordNotice.tone === 'error' ? 'error' : undefined}
                          role={discordNotice.tone === 'error' ? 'alert' : 'status'}
                        >
                          {discordNotice.text}
                        </p>
                      )}

                      <p className="acct-card-desc">
                        {discord.account !== null
                          ? t('cabinet.discordLinkedDesc', { name: discord.account.discord_username })
                          : discord.oauth_enabled
                            ? t('cabinet.discordUnlinkedDesc')
                            : t('cabinet.discordUnavailable')}
                      </p>
                    </div>

                    <div className="btn-row">
                      {discord.account !== null ? (
                        <button
                          type="button"
                          className="btn btn-quiet btn-danger"
                          onClick={disconnectDiscord}
                          disabled={discordBusy}
                        >
                          {discordBusy ? t('cabinet.discordUnlinking') : t('cabinet.discordUnlink')}
                        </button>
                      ) : discord.oauth_enabled ? (
                        <button
                          type="button"
                          className="btn btn-primary"
                          onClick={connectDiscord}
                          disabled={discordBusy}
                        >
                          {discordBusy ? t('cabinet.discordConnecting') : t('cabinet.discordConnect')}
                        </button>
                      ) : null}
                    </div>
                  </section>
                )}

                {telegram !== null && (
                  <section className="acct-integration-card">
                    <div className="acct-integration-body">
                      <div className="acct-card-head">
                        <div className="acct-card-title-group">
                          <span className="acct-integration-icon" data-brand="telegram">
                            <TelegramGlyph />
                          </span>
                          <h2>{t('cabinet.telegramTitle')}</h2>
                        </div>
                        <span className="acct-pill" data-tone={telegram.account ? 'success' : undefined}>
                          {telegram.account
                            ? (ru ? 'Подключён' : 'Connected')
                            : (ru ? 'Не подключён' : 'Not linked')}
                        </span>
                      </div>

                      {telegramError !== '' && (
                        <p className="note" data-tone="error" role="alert">
                          {telegramError}
                        </p>
                      )}

                      <p className="acct-card-desc">
                        {telegram.account !== null
                          ? t('cabinet.telegramLinkedDesc', { name: telegram.account.telegram_username })
                          : t('cabinet.telegramUnlinkedDesc')}
                      </p>

                      {telegram.account === null && telegramCode !== null && (
                        <div className="acct-tg-code-box">
                          <code>/link {telegramCode.code}</code>
                          <button
                            type="button"
                            className="btn btn-quiet btn-sm"
                            onClick={copyTelegramCommand}
                          >
                            {telegramCopied ? (ru ? 'Скопировано' : 'Copied') : (ru ? 'Копировать' : 'Copy')}
                          </button>
                        </div>
                      )}
                    </div>

                    <div className="btn-row">
                      {telegram.account !== null ? (
                        <button
                          type="button"
                          className="btn btn-quiet btn-danger"
                          onClick={disconnectTelegram}
                          disabled={telegramBusy}
                        >
                          {telegramBusy ? t('cabinet.telegramUnlinking') : t('cabinet.telegramUnlink')}
                        </button>
                      ) : telegramCode !== null ? (
                        <>
                          {telegramCode.deep_link !== null && (
                            <a
                              className="btn btn-primary"
                              href={telegramCode.deep_link}
                              target="_blank"
                              rel="noreferrer"
                            >
                              {t('cabinet.telegramOpenBot')}
                            </a>
                          )}
                          <button
                            type="button"
                            className="btn btn-secondary"
                            onClick={issueTelegramCode}
                            disabled={telegramBusy}
                          >
                            {telegramBusy ? t('cabinet.telegramCreatingCode') : (ru ? 'Новый код' : 'New code')}
                          </button>
                        </>
                      ) : (
                        <button
                          type="button"
                          className="btn btn-primary"
                          onClick={issueTelegramCode}
                          disabled={telegramBusy}
                        >
                          {telegramBusy ? t('cabinet.telegramCreatingCode') : t('cabinet.telegramCreateCode')}
                        </button>
                      )}
                    </div>
                  </section>
                )}
              </div>
            )}
          </div>

          {/* Balanced Right Column: Compact Profile (no duplicate name/login) + Direct Bank Card */}
          <div className="acct-side">
            <aside className="acct-card acct-profile-card">
              <div className="acct-profile-hero">
                <div className="acct-avatar" aria-hidden="true">
                  {user.avatar_url ? (
                    <img src={user.avatar_url} alt="" className="acct-avatar-img" />
                  ) : (
                    initials
                  )}
                </div>
                <div style={{ minWidth: 0 }}>
                  <div className="acct-profile-name">{user.displayed_nickname}</div>
                  <div className="acct-profile-handle">@{user.login_displayed}</div>
                </div>
              </div>

              {user.bio && !editingProfile && (
                <p className="acct-profile-bio">{user.bio}</p>
              )}

              <div className="acct-avatar-actions">
                <input
                  ref={avatarInputRef}
                  type="file"
                  accept="image/png,image/jpeg,image/webp"
                  hidden
                  onChange={async (e) => {
                    const file = e.target.files?.[0]
                    e.target.value = ''
                    if (!file) return
                    setAvatarBusy(true)
                    setProfileNotice(null)
                    try {
                      const bmp = await createImageBitmap(file)
                      const size = 192
                      const canvas = document.createElement('canvas')
                      canvas.width = size
                      canvas.height = size
                      const ctx = canvas.getContext('2d')
                      if (!ctx) throw new Error('canvas')
                      const side = Math.min(bmp.width, bmp.height)
                      const sx = (bmp.width - side) / 2
                      const sy = (bmp.height - side) / 2
                      ctx.drawImage(bmp, sx, sy, side, side, 0, 0, size, size)
                      bmp.close()
                      const dataUrl = canvas.toDataURL('image/webp', 0.86)
                      await uploadMyAvatar(dataUrl.startsWith('data:image/webp;base64,') ? dataUrl : canvas.toDataURL('image/png'))
                      await refreshAuth()
                      setProfileNotice({ tone: 'ok', text: ru ? 'Аватар обновлён.' : 'Avatar updated.' })
                    } catch {
                      setProfileNotice({ tone: 'error', text: ru ? 'Не удалось загрузить аватар (PNG, JPEG или WebP).' : 'Could not upload avatar (PNG, JPEG, or WebP).' })
                    } finally {
                      setAvatarBusy(false)
                    }
                  }}
                />
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  disabled={avatarBusy}
                  onClick={() => avatarInputRef.current?.click()}
                >
                  {avatarBusy ? (ru ? 'Загрузка…' : 'Uploading…') : (ru ? 'Аватар' : 'Avatar')}
                </button>
                {user.avatar_url && (
                  <button
                    type="button"
                    className="btn btn-quiet btn-sm"
                    disabled={avatarBusy}
                    onClick={async () => {
                      setAvatarBusy(true)
                      setProfileNotice(null)
                      try {
                        await deleteMyAvatar()
                        await refreshAuth()
                        setProfileNotice({ tone: 'ok', text: ru ? 'Аватар удалён.' : 'Avatar removed.' })
                      } catch {
                        setProfileNotice({ tone: 'error', text: ru ? 'Не удалось удалить аватар.' : 'Could not remove avatar.' })
                      } finally {
                        setAvatarBusy(false)
                      }
                    }}
                  >
                    {ru ? 'Убрать' : 'Remove'}
                  </button>
                )}
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  onClick={() => {
                    setProfileNotice(null)
                    if (!editingProfile) {
                      setEditNickname(user.displayed_nickname)
                      setEditBio(user.bio ?? '')
                    }
                    setEditingProfile((v) => !v)
                  }}
                >
                  {editingProfile ? (ru ? 'Закрыть' : 'Close') : (ru ? 'Редактировать' : 'Edit profile')}
                </button>
              </div>

              {editingProfile && (
                <form
                  className="acct-profile-edit"
                  onSubmit={async (e) => {
                    e.preventDefault()
                    setProfileSaving(true)
                    setProfileNotice(null)
                    try {
                      await updateMyProfile({ displayed_nickname: editNickname, bio: editBio })
                      await refreshAuth()
                      setEditingProfile(false)
                      setProfileNotice({ tone: 'ok', text: ru ? 'Профиль сохранён.' : 'Profile saved.' })
                    } catch {
                      setProfileNotice({ tone: 'error', text: ru ? 'Проверьте ник (1–32 символа) и описание (до 280 символов).' : 'Check nickname (1–32 chars) and bio (up to 280 chars).' })
                    } finally {
                      setProfileSaving(false)
                    }
                  }}
                >
                  <label className="field">
                    <span>{ru ? 'Отображаемое имя' : 'Display name'}</span>
                    <input
                      type="text"
                      maxLength={32}
                      required
                      value={editNickname}
                      onChange={(e) => setEditNickname(e.target.value)}
                    />
                  </label>
                  <label className="field">
                    <span>{ru ? 'О себе' : 'Bio'} ({editBio.length}/280)</span>
                    <textarea
                      maxLength={280}
                      value={editBio}
                      onChange={(e) => setEditBio(e.target.value)}
                      placeholder={ru ? 'Коротко о себе…' : 'A short bio…'}
                    />
                  </label>
                  <div className="acct-avatar-actions">
                    <button type="submit" className="btn btn-primary btn-sm" disabled={profileSaving}>
                      {profileSaving ? (ru ? 'Сохранение…' : 'Saving…') : (ru ? 'Сохранить' : 'Save')}
                    </button>
                    <button type="button" className="btn btn-quiet btn-sm" onClick={() => setEditingProfile(false)}>
                      {ru ? 'Отмена' : 'Cancel'}
                    </button>
                  </div>
                </form>
              )}

              {profileNotice && (
                <div className="note" data-tone={profileNotice.tone} role={profileNotice.tone === 'error' ? 'alert' : 'status'}>
                  <p style={{ margin: 0, fontSize: 12 }}>{profileNotice.text}</p>
                </div>
              )}

              <dl className="acct-dl">
                <div className="acct-dl-row">
                  <dt>{t('cabinet.email')}</dt>
                  <dd>{user.email}</dd>
                </div>
              </dl>

              <div className="acct-checklist">
                <div className="acct-checklist-title">
                  {ru ? 'Подключённые сервисы' : 'Connected services'}
                </div>
                <div className="acct-check-row">
                  <span>Minecraft</span>
                  <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6, color: linked ? 'var(--success)' : 'var(--muted)' }}>
                    <span className="acct-check-dot" data-on={linked || undefined} />
                    {linked ? `${accounts.length}/${(accountLimit ?? UNKNOWN)}` : (ru ? 'Нет' : 'Off')}
                  </span>
                </div>
                {discord !== null && discord.enabled !== false && (
                  <div className="acct-check-row">
                    <span>Discord</span>
                    <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6, color: discord.account ? 'var(--success)' : 'var(--muted)' }}>
                      <span className="acct-check-dot" data-on={Boolean(discord.account) || undefined} />
                      {discord.account ? (ru ? 'Да' : 'On') : (ru ? 'Нет' : 'Off')}
                    </span>
                  </div>
                )}
                {telegram !== null && (
                  <div className="acct-check-row">
                    <span>Telegram</span>
                    <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6, color: telegram.account ? 'var(--success)' : 'var(--muted)' }}>
                      <span className="acct-check-dot" data-on={Boolean(telegram.account) || undefined} />
                      {telegram.account ? (ru ? 'Да' : 'On') : (ru ? 'Нет' : 'Off')}
                    </span>
                  </div>
                )}
              </div>
            </aside>

            {linked && (
              <BankTransferCard
                accounts={stats?.accounts ?? []}
                bankCoins={stats?.bank_coins ?? user.bank_coins ?? 0}
                compact
              />
            )}

            <section className="aero-card acct-danger-card" aria-label={ru ? 'Удаление аккаунта' : 'Delete account'}>
              <div className="split-row" style={{ alignItems: 'center', gap: 10 }}>
                <div style={{ minWidth: 0 }}>
                  <h2 style={{ margin: 0, fontSize: 13.5, color: 'var(--danger)' }}>
                    {ru ? 'Удаление аккаунта' : 'Delete account'}
                  </h2>
                  <p className="muted" style={{ margin: '3px 0 0', fontSize: 12 }}>
                    {ru
                      ? 'Отозвать согласие на обработку ПДн и безвозвратно удалить аккаунт, почту, сессии и привязки.'
                      : 'Withdraw personal data consent and permanently delete your account, email, sessions, and links.'}
                  </p>
                </div>
                <button
                  type="button"
                  className="btn btn-sm"
                  style={{ color: 'var(--danger)', flexShrink: 0 }}
                  onClick={() => {
                    setDeletePassword('')
                    setDeleteError('')
                    setDeleteOpen(true)
                  }}
                >
                  {ru ? 'Удалить аккаунт' : 'Delete account'}
                </button>
              </div>
            </section>
          </div>
        </div>
      ) : loadError === '' ? (
        <p className="loading">{t('cabinet.loadingAccounts')}</p>
      ) : null}

      {deleteOpen && (
        <div role="dialog" aria-modal="true" className="aero-modal-backdrop">
          <div className="aero-modal">
            <div className="split-row" style={{ alignItems: 'center' }}>
              <h3 style={{ margin: 0, fontSize: 15, fontWeight: 700, color: 'var(--danger)' }}>
                {ru ? 'Удалить аккаунт навсегда?' : 'Permanently delete account?'}
              </h3>
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                aria-label={ru ? 'Закрыть' : 'Close'}
                disabled={deleteBusy}
                onClick={() => setDeleteOpen(false)}
              >
                ×
              </button>
            </div>
            <p className="muted" style={{ margin: 0, fontSize: 12.5, lineHeight: 1.5 }}>
              {ru
                ? 'Это действие необратимо: будут удалены ваш e-mail, логин, профиль, активные сессии и привязки Minecraft/Discord/Telegram. Введите текущий пароль для подтверждения.'
                : 'This cannot be undone: your email, login, profile, sessions, and Minecraft/Discord/Telegram links will be permanently erased. Enter your current password to confirm.'}
            </p>
            {deleteError && (
              <p className="note" data-tone="error" role="alert" style={{ margin: 0 }}>
                {deleteError}
              </p>
            )}
            <form
              onSubmit={async (event) => {
                event.preventDefault()
                if (!deletePassword) return
                setDeleteBusy(true)
                setDeleteError('')
                try {
                  await deleteMyAccount(deletePassword)
                  playSound('close')
                  try { await signOut() } catch { /* session already cleared */ }
                  navigate('/login', { replace: true })
                } catch (err) {
                  if (err instanceof ApiError && err.status === 403) {
                    setDeleteError(ru ? 'Неверный пароль.' : 'Incorrect password.')
                  } else {
                    setDeleteError(ru ? 'Не удалось удалить аккаунт. Попробуйте позже.' : 'Could not delete account. Try again.')
                  }
                } finally {
                  setDeleteBusy(false)
                }
              }}
              style={{ display: 'flex', flexDirection: 'column', gap: 10 }}
            >
              <div className="field">
                <label htmlFor="delete-account-password">
                  {ru ? 'Текущий пароль' : 'Current password'}
                </label>
                <input
                  id="delete-account-password"
                  type="password"
                  autoComplete="current-password"
                  value={deletePassword}
                  onChange={(e) => setDeletePassword(e.target.value)}
                  disabled={deleteBusy}
                  required
                />
              </div>
              <div style={{ display: 'flex', gap: 8 }}>
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  style={{ flex: 1 }}
                  disabled={deleteBusy}
                  onClick={() => setDeleteOpen(false)}
                >
                  {ru ? 'Отмена' : 'Cancel'}
                </button>
                <button
                  type="submit"
                  className="btn btn-sm"
                  style={{ flex: 1, color: 'var(--danger)', fontWeight: 700 }}
                  disabled={deleteBusy || !deletePassword}
                >
                  {deleteBusy
                    ? (ru ? 'Удаление…' : 'Deleting…')
                    : (ru ? 'Удалить навсегда' : 'Delete permanently')}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  )
}

export default CabinetPage
