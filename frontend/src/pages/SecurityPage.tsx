import { useEffect, useState, type SubmitEvent } from 'react'
import { useNavigate } from 'react-router'
import { ApiError, changePassword, getSecurity, requestEmailConfirmation, sharedMessage, type SecurityView } from '../lib/api'
import { useAuth } from '../lib/auth-context'
import { playSound } from '../lib/sounds'
import { useI18n } from '../lib/useI18n'
import firewallOnIcon from '../assets/icons/vista-firewall-on.png'
import firewallWarningIcon from '../assets/icons/vista-firewall-warning.png'

function LockGlyph() {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <rect x="4" y="11" width="16" height="10" rx="2" />
      <path d="M8 11V7a4 4 0 0 1 8 0v4" />
    </svg>
  )
}

function MailGlyph() {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <rect x="3" y="5" width="18" height="14" rx="2" />
      <path d="m3 7 9 6 9-6" />
    </svg>
  )
}

export default function SecurityPage() {
  const { user, refresh } = useAuth()
  const { locale, t } = useI18n()
  const navigate = useNavigate()
  const [security, setSecurity] = useState<SecurityView | null>(null)
  const [loadError, setLoadError] = useState('')
  const [password, setPassword] = useState('')
  const [nextPassword, setNextPassword] = useState('')
  const [repeat, setRepeat] = useState('')
  const [emailPassword, setEmailPassword] = useState('')
  const [email, setEmail] = useState(user?.email ?? '')
  const [passwordError, setPasswordError] = useState('')
  const [emailError, setEmailError] = useState('')
  const [notice, setNotice] = useState('')
  const [busy, setBusy] = useState<'password' | 'email' | null>(null)
  const ru = locale === 'ru'

  function problemMessage(problem: unknown): string {
    if (problem instanceof ApiError) {
      return sharedMessage(problem.status, locale) ?? ({
        400: t('security.err400'),
        401: t('security.err401'),
        403: t('security.err403'),
        409: t('security.err409'),
        503: t('security.err503'),
      } as Record<number, string>)[problem.status] ?? t('security.errGeneric')
    }
    return t('security.errGeneric')
  }

  useEffect(() => {
    let active = true
    getSecurity().then((result) => { if (active) setSecurity(result) })
      .catch(() => { if (active) setLoadError(t('security.statusLoadError')) })
    return () => { active = false }
  }, [t])

  async function savePassword(event: SubmitEvent<HTMLFormElement>) {
    event.preventDefault()
    setPasswordError('')
    const len = [...nextPassword].length
    if (len < 6) { setPasswordError(t('auth.errPasswordShort', { count: len })); return }
    if (nextPassword !== repeat) { setPasswordError(t('auth.errPasswordMismatch')); return }
    if (nextPassword === password) { setPasswordError(t('security.errSamePassword')); return }
    setBusy('password')
    try {
      await changePassword(password, nextPassword)
      setPassword(''); setNextPassword(''); setRepeat('')
      playSound('done')
      await refresh()
      navigate('/login', { replace: true, state: { securityNotice: t('security.passwordChangedNotice') } })
    } catch (problem) { setPasswordError(problemMessage(problem)) }
    finally { setBusy(null) }
  }

  async function saveEmail(event: SubmitEvent<HTMLFormElement>) {
    event.preventDefault()
    setEmailError(''); setNotice(''); setBusy('email')
    try {
      await requestEmailConfirmation(emailPassword, email)
      setEmailPassword('')
      setNotice(t('security.emailConfirmSent'))
      playSound('done')
    } catch (problem) { setEmailError(problemMessage(problem)) }
    finally { setBusy(null) }
  }

  const nextLen = [...nextPassword].length
  const ruleLength = nextLen >= 6
  const ruleMatch = nextPassword.length > 0 && nextPassword === repeat
  const ruleDifferent = nextPassword.length > 0 && (password.length === 0 || nextPassword !== password)
  const verified = Boolean(security?.email_verified)

  return (
    <div className="sec-shell">
      <div className="page-head" style={{ marginBottom: 0 }}>
        <h1>{t('security.title')}</h1>
        <p className="page-sub">{t('security.subtitle')}</p>
      </div>

      {/* Security Status Overview Banner */}
      <section className="sec-status-card">
        <img
          className="status-icon"
          src={verified ? firewallOnIcon : firewallWarningIcon}
          alt=""
          aria-hidden="true"
        />
        <div style={{ minWidth: 0 }}>
          <h2 className="acct-status-title" style={{ fontSize: 17 }}>
            {security
              ? verified
                ? (ru ? 'Почта подтверждена — аккаунт защищён' : 'Email verified — account protected')
                : (ru ? 'Подтвердите электронную почту' : 'Please verify your email address')
              : loadError || t('security.checkingVerification')}
          </h2>
          <p className="acct-status-sub">
            {t('security.currentEmail')} <strong>{user?.email}</strong>
          </p>
        </div>
        <span className="acct-pill" data-tone={security ? (verified ? 'success' : 'warn') : undefined}>
          {security ? (verified ? t('security.verified') : t('security.notVerified')) : '…'}
        </span>
      </section>

      <div className="sec-grid">
        {/* Password Change Card */}
        <section className="sec-card">
          <div className="acct-card-head">
            <div className="acct-card-title-group">
              <span className="sec-icon-well"><LockGlyph /></span>
              <h2>{t('security.changePasswordTitle')}</h2>
            </div>
          </div>
          <p className="acct-card-desc">{t('security.changePasswordHelp')}</p>
          {passwordError && <p className="note" data-tone="error" role="alert">{passwordError}</p>}
          <form className="form" onSubmit={savePassword}>
            <div className="field">
              <label htmlFor="security-current-password">{t('security.currentPassword')}</label>
              <input
                id="security-current-password"
                type="password"
                autoComplete="current-password"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                required
              />
            </div>
            <div className="field">
              <label htmlFor="security-new-password">{t('security.newPassword')}</label>
              <input
                id="security-new-password"
                type="password"
                autoComplete="new-password"
                value={nextPassword}
                onChange={(e) => setNextPassword(e.target.value)}
                required
              />
            </div>
            <div className="field">
              <label htmlFor="security-repeat-password">{t('security.repeatNewPassword')}</label>
              <input
                id="security-repeat-password"
                type="password"
                autoComplete="new-password"
                value={repeat}
                onChange={(e) => setRepeat(e.target.value)}
                required
              />
            </div>
            <div className="sec-rules" aria-live="polite">
              <span className="sec-rule" data-ok={ruleLength || undefined}>
                {ruleLength ? '✓' : '○'} {ru ? 'Минимум 6 символов' : 'At least 6 characters'}
              </span>
              <span className="sec-rule" data-ok={ruleMatch || undefined}>
                {ruleMatch ? '✓' : '○'} {ru ? 'Пароли совпадают' : 'Passwords match'}
              </span>
              <span className="sec-rule" data-ok={ruleDifferent || undefined}>
                {ruleDifferent ? '✓' : '○'} {ru ? 'Отличается от текущего' : 'Different from current'}
              </span>
            </div>
            <div className="btn-row">
              <button className="btn btn-primary" disabled={busy !== null}>
                {busy === 'password' ? t('security.changing') : t('security.changePasswordBtn')}
              </button>
            </div>
          </form>
        </section>

        {/* Email Confirmation / Change Card */}
        <section className="sec-card">
          <div className="acct-card-head">
            <div className="acct-card-title-group">
              <span className="sec-icon-well"><MailGlyph /></span>
              <h2>{t('security.emailTitle')}</h2>
            </div>
            <span className="acct-pill" data-tone={security ? (verified ? 'success' : 'warn') : undefined}>
              {security ? (verified ? t('security.verified') : t('security.notVerified')) : '…'}
            </span>
          </div>

          <div className="sec-email-box">
            <span style={{ color: 'var(--muted)' }}>{t('security.currentEmail')}</span>
            <strong style={{ overflowWrap: 'anywhere' }}>{user?.email}</strong>
          </div>

          {security?.email_delivery === 'preview' && (
            <p className="note">
              {t('security.previewPrefix')}
              <a href="http://localhost:8025" target="_blank" rel="noreferrer">{t('security.previewLink')}</a>
              {t('security.previewSuffix')}
            </p>
          )}
          {security?.email_delivery === 'unavailable' && (
            <p className="note">{t('security.unavailableNote')}</p>
          )}

          <p className="acct-card-desc">{t('security.emailHelp')}</p>
          {emailError && <p className="note" data-tone="error" role="alert">{emailError}</p>}
          {notice && <p className="note" data-tone="ok" role="status">{notice}</p>}

          <form className="form" onSubmit={saveEmail}>
            <div className="field">
              <label htmlFor="security-email">{t('security.emailToConfirm')}</label>
              <input
                id="security-email"
                type="email"
                autoComplete="email"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                required
              />
            </div>
            <div className="field">
              <label htmlFor="security-email-password">{t('security.currentPassword')}</label>
              <input
                id="security-email-password"
                type="password"
                autoComplete="current-password"
                value={emailPassword}
                onChange={(e) => setEmailPassword(e.target.value)}
                required
              />
            </div>
            <div className="btn-row">
              <button
                className="btn btn-primary"
                disabled={busy !== null || security === null || security.email_delivery === 'unavailable'}
              >
                {busy === 'email' ? t('security.sending') : t('security.sendConfirmation')}
              </button>
            </div>
          </form>
        </section>
      </div>
    </div>
  )
}
