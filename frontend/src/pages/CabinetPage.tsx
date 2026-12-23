import firewallOnIcon from '../assets/icons/vista-firewall-on.png'
import firewallOffIcon from '../assets/icons/vista-firewall-off.png'
import { useEffect, useRef, useState } from 'react'
import { useOutletContext } from 'react-router'
import {
  ApiError,
  confirmMcPasswordReset,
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

const ACCOUNT_LIMIT = 3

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
  const { user } = useAuth()
  const outlet = useOutletContext<{ openPlayer?: (uuid?: string) => void } | null>()
  const { locale, t } = useI18n()
  const { presence } = usePresence(true)
  const { stats } = useStatistics(user?.id)

  const [accounts, setAccounts] = useState<LinkedAccount[]>([])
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
    const timer = code === null ? undefined : window.setInterval(() => {
      if (document.visibilityState === 'visible' && Date.now() <= expiresAt + 5000) void refresh()
    }, 3000)
    return () => {
      active = false
      window.clearInterval(timer)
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
  const names = accounts.map((account) => displayPlayerName(account.username))
  const since = linked ? formatDate(accounts[0].linked_at, locale) : ''
  const secondsLeft =
    code === null ? 0 : Math.max(0, Math.ceil((expiresAt - now) / 1000))
  const expired = code !== null && secondsLeft === 0
  const initials = (user.displayed_nickname || user.login_displayed || '?').slice(0, 1).toUpperCase()
  const ru = locale === 'ru'

  return (
    <div className="acct-shell">
      <div className="page-head" style={{ marginBottom: 0 }}>
        <h1>{t('cabinet.title')}</h1>
        <p className="page-sub">
          {t('cabinet.signedInAs', { login: '' })}
          <strong>{user.login_displayed}</strong>
        </p>
      </div>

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
            {/* Minecraft Link Status Hero */}
            <section className="acct-card acct-status-card" data-state={linked ? 'linked' : 'pending'}>
              <img
                className="status-icon"
                src={linked ? firewallOnIcon : firewallOffIcon}
                alt=""
                aria-hidden="true"
              />
              <div style={{ minWidth: 0 }}>
                <h2 className="acct-status-title">
                  {linked ? (
                    accounts.map((account, index) => (
                      <span key={account.uuid}>
                        {index > 0 && <span aria-hidden="true"> · </span>}
                        <button
                          type="button"
                          className="account-name-link"
                          onClick={() => outlet?.openPlayer?.(account.uuid)}
                        >
                          {displayPlayerName(account.username)}
                        </button>
                      </span>
                    ))
                  ) : t('cabinet.noMcLinked')}
                </h2>
                <p className="acct-status-sub">
                  {linked
                    ? names.length === 1
                      ? t('cabinet.linkedSingle', { date: since })
                      : t('cabinet.linkedMulti', { date: since, count: names.length })
                    : t('cabinet.unlinkedHint')}
                </p>
              </div>
              <span className="acct-pill" data-tone={linked ? 'success' : undefined}>
                {linked ? t('cabinet.stateLinked') : t('cabinet.stateUnlinked')}
              </span>
            </section>

            {/* Step-by-step Minecraft Linking Card */}
            {(!linked || linking) && accounts.length < ACCOUNT_LIMIT && (
              <section className="acct-card">
                <div className="acct-card-head">
                  <h2>{linked ? t('cabinet.linkAnotherTitle') : t('cabinet.linkTitle')}</h2>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                    <span className="acct-pill">{accounts.length} / {ACCOUNT_LIMIT}</span>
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

            {accounts.length >= ACCOUNT_LIMIT && <p className="note">{t('cabinet.limitReachedNote')}</p>}

            {/* Linked Minecraft Accounts List */}
            {linked && (
              <section className="acct-card">
                <div className="acct-card-head">
                  <div className="acct-card-title-group">
                    <h2>{t('cabinet.linkedListTitle')}</h2>
                    <span className="acct-pill">{accounts.length} / {ACCOUNT_LIMIT}</span>
                  </div>
                  {!linking && accounts.length < ACCOUNT_LIMIT && (
                    <button
                      type="button"
                      className="btn btn-secondary btn-sm"
                      onClick={() => setLinking(true)}
                    >
                      {t('cabinet.linkAnotherBtn')}
                    </button>
                  )}
                </div>

                <ul className="rows" style={{ margin: 0 }}>
                  {accounts.map((account) => {
                    const accPresence = presence?.accounts.find(
                      (a) => a.uuid.toLowerCase() === account.uuid.toLowerCase(),
                    )
                    const isResetOpen = mcResetTarget === account.uuid
                    const isResetDone = mcResetSuccess?.uuid === account.uuid
                    const resetRemaining = Math.max(0, Math.ceil((mcResetExpiresAt - now) / 1000))
                    return (
                      <li className="row" key={account.uuid} style={{ flexWrap: 'wrap' }}>
                        <div>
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
                        </div>
                        <span className="row-date">{t('cabinet.linkedDate', { date: formatDate(account.linked_at, locale) })}</span>
                        <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                          <button
                            type="button"
                            className="btn btn-quiet"
                            onClick={() => openMcReset(account.uuid)}
                            disabled={removing === account.uuid}
                          >
                            {isResetOpen ? t('cabinet.mcResetCancel') : t('cabinet.mcResetBtn')}
                          </button>
                          <button
                            type="button"
                            className="btn btn-quiet btn-danger"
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
                              flexBasis: '100%',
                              marginTop: 10,
                              padding: '10px 12px',
                              borderRadius: 10,
                              background: 'var(--status-ok-bg, rgba(34, 197, 94, 0.12))',
                              border: '1px solid var(--status-ok-border, rgba(34, 197, 94, 0.35))',
                              fontSize: '0.88rem',
                            }}
                          >
                            {t('cabinet.mcResetSuccess', { name: displayPlayerName(mcResetSuccess.username) })}
                          </div>
                        )}

                        {isResetOpen && (
                          <div
                            style={{
                              flexBasis: '100%',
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
                                  <button type="submit" className="btn btn-primary" disabled={mcResetBusy || !mcResetPassword}>
                                    {mcResetBusy ? t('cabinet.mcResetSending') : t('cabinet.mcResetSendCode')}
                                  </button>
                                  <button type="button" className="btn btn-quiet" onClick={closeMcReset} disabled={mcResetBusy}>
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
                                    className="btn btn-primary"
                                    disabled={mcResetBusy || mcResetCode.length !== 6}
                                  >
                                    {mcResetBusy ? t('cabinet.mcResetConfirming') : t('cabinet.mcResetConfirm')}
                                  </button>
                                  <button type="button" className="btn btn-quiet" onClick={closeMcReset} disabled={mcResetBusy}>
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

            {/* Bank Transfer Card */}
            {linked && (
              <section className="acct-card">
                <div className="acct-card-head">
                  <h2>{t('cabinet.bankTitle')}</h2>
                </div>
                <BankTransferCard
                  accounts={stats?.accounts ?? []}
                  bankCoins={stats?.bank_coins ?? user.bank_coins ?? 0}
                />
              </section>
            )}

            {/* Compact Side-by-Side Discord & Telegram Integrations */}
            {(discord !== null || telegram !== null) && (
              <div className="acct-integrations-grid">
                {discord !== null && (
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

          {/* Right Profile Summary Card */}
          <aside className="acct-card acct-profile-card">
            <div className="acct-profile-hero">
              <div className="acct-avatar" aria-hidden="true">{initials}</div>
              <div style={{ minWidth: 0 }}>
                <div className="acct-profile-name">{user.displayed_nickname}</div>
                <div className="acct-profile-handle">@{user.login_displayed}</div>
              </div>
            </div>

            <dl className="acct-dl">
              <div className="acct-dl-row">
                <dt>{t('cabinet.displayedNickname')}</dt>
                <dd>{user.displayed_nickname}</dd>
              </div>
              <div className="acct-dl-row">
                <dt>{t('cabinet.login')}</dt>
                <dd>{user.login_displayed}</dd>
              </div>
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
                  {linked ? `${accounts.length}/${ACCOUNT_LIMIT}` : (ru ? 'Нет' : 'Off')}
                </span>
              </div>
              {discord !== null && (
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
        </div>
      ) : loadError === '' ? (
        <p className="loading">{t('cabinet.loadingAccounts')}</p>
      ) : null}
    </div>
  )
}

export default CabinetPage
