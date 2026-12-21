import firewallOnIcon from '../assets/icons/vista-firewall-on.png'
import firewallOffIcon from '../assets/icons/vista-firewall-off.png'
import { useEffect, useRef, useState } from 'react'
import { useOutletContext } from 'react-router'
import {
  ApiError,
  formatCountdown,
  formatDate,
  getDiscordLink,
  getTelegramLink,
  listLinks,
  sharedMessage,
  startDiscordOAuth,
  startLink,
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
  const [telegramError, setTelegramError] = useState('')
  const [telegramBusy, setTelegramBusy] = useState(false)
  const accountsBeforeCode = useRef(new Set<string>())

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
    try {
      const issued = await startTelegramLink()
      setTelegramCode(issued)
    } catch (problem) {
      setTelegramError(messageFor(problem, t('cabinet.telegramActionError')))
    } finally {
      setTelegramBusy(false)
    }
  }

  async function disconnectTelegram() {
    setTelegramBusy(true)
    setTelegramError('')
    try {
      await unlinkTelegram()
      setTelegramCode(null)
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

  // The code's life belongs to the server; this clock only shows it. The deadline is
  // stored rather than the remaining seconds, so the countdown can never drift away
  // from the moment the code was actually issued.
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
      // Clipboard access can be refused; the code stays selectable either way.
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

  // RequireAuth already guarantees a session; this keeps the types honest.
  if (user === null) {
    return null
  }

  const linked = accounts.length > 0
  const names = accounts.map((account) => displayPlayerName(account.username))
  const since = linked ? formatDate(accounts[0].linked_at, locale) : ''
  const secondsLeft =
    code === null ? 0 : Math.max(0, Math.ceil((expiresAt - now) / 1000))
  const expired = code !== null && secondsLeft === 0

  return (
    <>
      <div className="page-head">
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
        <div className="cabinet-grid">
          <section className="entry" data-state={linked ? 'linked' : 'pending'}>
            <img className="status-icon" src={linked ? firewallOnIcon : firewallOffIcon} alt="" aria-hidden="true" />
            <div>
              <h2 className="entry-name">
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
              <p className="entry-motd">
                {linked
                  ? names.length === 1
                    ? t('cabinet.linkedSingle', { date: since })
                    : t('cabinet.linkedMulti', { date: since, count: names.length })
                  : t('cabinet.unlinkedHint')}
              </p>
            </div>
            <span className="entry-state">{linked ? t('cabinet.stateLinked') : t('cabinet.stateUnlinked')}</span>
          </section>

          {(!linked || linking) && accounts.length < ACCOUNT_LIMIT && (
            <section className="section">
              <div className="section-head">
                <h2>{linked ? t('cabinet.linkAnotherTitle') : t('cabinet.linkTitle')}</h2>
                {linked && (
                  <button
                    type="button"
                    className="btn btn-quiet section-action"
                    onClick={() => setLinking(false)}
                  >
                    {t('cabinet.cancel')}
                  </button>
                )}
              </div>

              <div className="claim">
                <p className="lede">
                  {t('cabinet.linkLede')}
                </p>

                {code === null || expired ? (
                  <div className="btn-row">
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
                        className="btn btn-quiet code-copy"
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
              </div>
            </section>
          )}

          {accounts.length >= ACCOUNT_LIMIT && <p className="note">{t('cabinet.limitReachedNote')}</p>}

          {linked && (
            <section className="section">
              <div className="section-head">
                <h2>{t('cabinet.linkedListTitle')}</h2>
                <span className="count">{accounts.length} / {ACCOUNT_LIMIT}</span>
                {!linking && accounts.length < ACCOUNT_LIMIT && (
                  <button
                    type="button"
                    className="btn btn-quiet section-action"
                    onClick={() => setLinking(true)}
                  >
                    {t('cabinet.linkAnotherBtn')}
                  </button>
                )}
              </div>

              <div className="panel">
                <ul className="rows">
                  {accounts.map((account) => {
                    const accPresence = presence?.accounts.find(
                      (a) => a.uuid.toLowerCase() === account.uuid.toLowerCase()
                    )
                    return (
                      <li className="row" key={account.uuid}>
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
                        <button
                          type="button"
                          className="btn btn-quiet btn-danger"
                          onClick={() => remove(account.uuid)}
                          disabled={removing === account.uuid}
                        >
                          {removing === account.uuid ? t('cabinet.unlinking') : t('cabinet.unlink')}
                        </button>
                      </li>
                    )
                  })}
                </ul>
              </div>
            </section>
          )}

          {linked && (
            <section className="section">
              <div className="section-head">
                <h2>{t('cabinet.bankTitle')}</h2>
              </div>
              <BankTransferCard
                accounts={stats?.accounts ?? []}
                bankCoins={stats?.bank_coins ?? user.bank_coins ?? 0}
              />
            </section>
          )}

          {discord !== null && (
            <section className="section">
              <div className="section-head">
                <h2>{t('cabinet.discordTitle')}</h2>
              </div>
              <div className="panel">
                {discordNotice !== null && (
                  <p className="note" data-tone={discordNotice.tone === 'error' ? 'error' : undefined} role={discordNotice.tone === 'error' ? 'alert' : 'status'}>
                    {discordNotice.text}
                  </p>
                )}
                {discord.account !== null ? (
                  <>
                    <p className="lede">
                      {t('cabinet.discordLinkedDesc', { name: discord.account.discord_username })}
                    </p>
                    <div className="btn-row">
                      <button
                        type="button"
                        className="btn btn-quiet btn-danger"
                        onClick={disconnectDiscord}
                        disabled={discordBusy}
                      >
                        {discordBusy ? t('cabinet.discordUnlinking') : t('cabinet.discordUnlink')}
                      </button>
                    </div>
                  </>
                ) : discord.oauth_enabled ? (
                  <>
                    <p className="lede">{t('cabinet.discordUnlinkedDesc')}</p>
                    <div className="btn-row">
                      <button
                        type="button"
                        className="btn btn-primary"
                        onClick={connectDiscord}
                        disabled={discordBusy}
                      >
                        {discordBusy ? t('cabinet.discordConnecting') : t('cabinet.discordConnect')}
                      </button>
                    </div>
                  </>
                ) : (
                  <p className="lede">{t('cabinet.discordUnavailable')}</p>
                )}
              </div>
            </section>
          )}

          {telegram !== null && (
            <section className="section">
              <div className="section-head">
                <h2>{t('cabinet.telegramTitle')}</h2>
              </div>
              <div className="panel">
                {telegramError !== '' && (
                  <p className="note" data-tone="error" role="alert">
                    {telegramError}
                  </p>
                )}
                {telegram.account !== null ? (
                  <>
                    <p className="lede">
                      {t('cabinet.telegramLinkedDesc', { name: telegram.account.telegram_username })}
                    </p>
                    <div className="btn-row">
                      <button
                        type="button"
                        className="btn btn-quiet btn-danger"
                        onClick={disconnectTelegram}
                        disabled={telegramBusy}
                      >
                        {telegramBusy ? t('cabinet.telegramUnlinking') : t('cabinet.telegramUnlink')}
                      </button>
                    </div>
                  </>
                ) : (
                  <>
                    <p className="lede">{t('cabinet.telegramUnlinkedDesc')}</p>
                    {telegramCode !== null ? (
                      <>
                        <p className="lede">
                          {t('cabinet.telegramCodeHint', { command: `/link ${telegramCode.code}` })}
                        </p>
                        <div className="btn-row">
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
                            className="btn"
                            onClick={issueTelegramCode}
                            disabled={telegramBusy}
                          >
                            {telegramBusy ? t('cabinet.telegramCreatingCode') : t('cabinet.telegramCreateCode')}
                          </button>
                        </div>
                      </>
                    ) : (
                      <div className="btn-row">
                        <button
                          type="button"
                          className="btn btn-primary"
                          onClick={issueTelegramCode}
                          disabled={telegramBusy}
                        >
                          {telegramBusy ? t('cabinet.telegramCreatingCode') : t('cabinet.telegramCreateCode')}
                        </button>
                      </div>
                    )}
                  </>
                )}
              </div>
            </section>
          )}

          <section className="section account-details">
            <div className="section-head">
              <h2>{t('cabinet.detailsTitle')}</h2>
            </div>
            <div className="panel">
              <dl className="fields">
                <div>
                  <dt>{t('cabinet.displayedNickname')}</dt>
                  <dd>
                    {user.displayed_nickname}
                  </dd>
                </div>
                <div>
                  <dt>{t('cabinet.login')}</dt>
                  <dd>{user.login_displayed}</dd>
                </div>
                <div>
                  <dt>{t('cabinet.email')}</dt>
                  <dd>{user.email}</dd>
                </div>
              </dl>
            </div>
          </section>
        </div>
      ) : loadError === '' ? (
        <p className="loading">{t('cabinet.loadingAccounts')}</p>
      ) : null}
    </>
  )
}

export default CabinetPage
