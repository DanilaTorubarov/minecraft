import { useEffect, useState, type SubmitEvent } from 'react'
import { useNavigate } from 'react-router'
import { ApiError, changePassword, getSecurity, requestEmailConfirmation, sharedMessage, type SecurityView } from '../lib/api'
import { useAuth } from '../lib/auth-context'
import { playSound } from '../lib/sounds'
import { useI18n } from '../lib/useI18n'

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

  return <>
    <div className="page-head"><h1>{t('security.title')}</h1><p className="page-sub">{t('security.subtitle')}</p></div>
    <div className="security-grid">
      <section className="section">
        <div className="section-head"><h2>{t('security.changePasswordTitle')}</h2></div>
        <p className="security-help">{t('security.changePasswordHelp')}</p>
        {passwordError && <p className="note" data-tone="error" role="alert">{passwordError}</p>}
        <form className="form" onSubmit={savePassword}>
          <div className="field"><label htmlFor="security-current-password">{t('security.currentPassword')}</label><input id="security-current-password" type="password" autoComplete="current-password" value={password} onChange={(e) => setPassword(e.target.value)} required /></div>
          <div className="field"><label htmlFor="security-new-password">{t('security.newPassword')}</label><input id="security-new-password" type="password" autoComplete="new-password" value={nextPassword} onChange={(e) => setNextPassword(e.target.value)} required /><span className="field-hint">{t('security.newPasswordHint')}</span></div>
          <div className="field"><label htmlFor="security-repeat-password">{t('security.repeatNewPassword')}</label><input id="security-repeat-password" type="password" autoComplete="new-password" value={repeat} onChange={(e) => setRepeat(e.target.value)} required /></div>
          <div className="btn-row"><button className="btn btn-primary" disabled={busy !== null}>{busy === 'password' ? t('security.changing') : t('security.changePasswordBtn')}</button></div>
        </form>
      </section>
      <section className="section">
        <div className="section-head"><h2>{t('security.emailTitle')}</h2></div>
        <p className="security-help">{t('security.currentEmail')} <strong>{user?.email}</strong><br />{security ? (security.email_verified ? t('security.verified') : t('security.notVerified')) : loadError || t('security.checkingVerification')}</p>
        {security?.email_delivery === 'preview' && <p className="note">{t('security.previewPrefix')}<a href="http://localhost:8025" target="_blank" rel="noreferrer">{t('security.previewLink')}</a>{t('security.previewSuffix')}</p>}
        {security?.email_delivery === 'unavailable' && <p className="note">{t('security.unavailableNote')}</p>}
        <p className="security-help">{t('security.emailHelp')}</p>
        {emailError && <p className="note" data-tone="error" role="alert">{emailError}</p>}
        {notice && <p className="note" data-tone="ok" role="status">{notice}</p>}
        <form className="form" onSubmit={saveEmail}>
          <div className="field"><label htmlFor="security-email">{t('security.emailToConfirm')}</label><input id="security-email" type="email" autoComplete="email" value={email} onChange={(e) => setEmail(e.target.value)} required /></div>
          <div className="field"><label htmlFor="security-email-password">{t('security.currentPassword')}</label><input id="security-email-password" type="password" autoComplete="current-password" value={emailPassword} onChange={(e) => setEmailPassword(e.target.value)} required /></div>
          <div className="btn-row"><button className="btn btn-primary" disabled={busy !== null || security === null || security.email_delivery === 'unavailable'}>{busy === 'email' ? t('security.sending') : t('security.sendConfirmation')}</button></div>
        </form>
      </section>
    </div>
  </>
}
