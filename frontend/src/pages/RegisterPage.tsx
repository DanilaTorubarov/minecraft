import { useEffect, useState, type SubmitEvent } from 'react'
import { Link, useNavigate } from 'react-router'
import AuthProvenanceNote from '../components/AuthProvenanceNote'
import { ApiError, confirmRegistration, register, sharedMessage, type RegistrationChallenge } from '../lib/api'
import { playSound } from '../lib/sounds'
import { useAuth } from '../lib/auth-context'
import { useI18n } from '../lib/useI18n'

type FieldErrors = {
  login?: string
  password?: string
  confirm?: string
}

/** The panel counts characters the same way, so a pass here is a pass there. */
function codePointLength(value: string): number {
  return [...value].length
}

function RegisterPage() {
  const { signIn } = useAuth()
  const { locale, t } = useI18n()
  const navigate = useNavigate()

  const [displayedNickname, setDisplayedNickname] = useState('')
  const [login, setLogin] = useState('')
  const [email, setEmail] = useState('')
  const [password, setPassword] = useState('')
  const [confirm, setConfirm] = useState('')
  const [consentAccepted, setConsentAccepted] = useState(false)
  const [errors, setErrors] = useState<FieldErrors>({})
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const [challenge, setChallenge] = useState<RegistrationChallenge | null>(null)
  const [code, setCode] = useState('')
  const [expiresAt, setExpiresAt] = useState(0)
  const [resendAt, setResendAt] = useState(0)
  const [now, setNow] = useState(Date.now)

  function validateFields(): FieldErrors {
    const found: FieldErrors = {}
    if (login !== '' && !/^[A-Za-z0-9_!@]+$/.test(login)) {
      found.login = t('auth.errLoginChars')
    }
    const length = codePointLength(password)
    if (password !== '' && length < 6) {
      found.password = t('auth.errPasswordShort', { count: length })
    }
    if (confirm !== '' && password !== confirm) {
      found.confirm = t('auth.errPasswordMismatch')
    }
    return found
  }

  function messageFor(problem: unknown): string {
    if (problem instanceof ApiError) {
      const shared = sharedMessage(problem.status, locale)
      if (shared !== null) {
        return shared
      }
      if (problem.status === 503) return t('auth.errRegisterUnavailable')
      if (problem.status === 409) return t('auth.errRegisterConflict')
      if (problem.status === 400) return t('auth.errRegisterBadRequest')
    }
    return t('auth.errGeneric')
  }

  useEffect(() => {
    if (!challenge) return
    const timer = window.setInterval(() => setNow(Date.now()), 1000)
    return () => window.clearInterval(timer)
  }, [challenge])
  const secondsLeft = Math.max(0, Math.ceil((expiresAt - now) / 1000))
  const resendWait = Math.max(0, Math.ceil((resendAt - now) / 1000))

  async function sendCode() {
    setError('')
    setBusy(true)
    try {
      const result = await register({
        displayed_nickname: displayedNickname,
        login,
        email,
        password,
        locale,
        consent_accepted: consentAccepted,
      })
      const sentAt = Date.now()
      setChallenge(result)
      setCode('')
      setExpiresAt(sentAt + result.expires_in * 1000)
      setResendAt(sentAt + 60_000)
      setNow(sentAt)
    } catch (problem) { setError(messageFor(problem)) }
    finally { setBusy(false) }
  }

  async function onConfirm(event: SubmitEvent<HTMLFormElement>) {
    event.preventDefault()
    if (!challenge) return
    setError('')
    setBusy(true)
    try {
      await confirmRegistration(challenge.challenge, code)
      playSound('done')
      try {
        await signIn(email, password)
        navigate('/cabinet', { replace: true })
      } catch {
        navigate('/login', { replace: true, state: { securityNotice: t('auth.registerConfirmedNotice') } })
      }
      setPassword('')
      setConfirm('')
    } catch (problem) {
      setError(problem instanceof ApiError && problem.status === 400
        ? t('auth.errConfirmBadCode')
        : messageFor(problem))
    } finally { setBusy(false) }
  }

  async function onSubmit(event: SubmitEvent<HTMLFormElement>) {
    event.preventDefault()
    setError('')

    const found = validateFields()
    setErrors(found)
    if (Object.keys(found).length > 0) {
      return
    }
    if (!consentAccepted) {
      setError(locale === 'en'
        ? 'Please confirm consent to personal data processing to register.'
        : 'Подтвердите согласие на обработку персональных данных для регистрации.')
      return
    }

    await sendCode()
  }

  const expiryTimeStr = `${Math.floor(secondsLeft / 60)}:${String(secondsLeft % 60).padStart(2, '0')}`

  if (challenge) return <>
    <div className="page-head"><h1>{t('auth.confirmEmailTitle')}</h1>
      <p className="page-sub">{t('auth.confirmEmailSub', { email: email.toLowerCase() })}</p>
    </div>
    {challenge.email_delivery === 'preview' && <p className="note">{t('auth.previewMailpitPrefix')}<a href="http://localhost:8025" target="_blank" rel="noreferrer">Mailpit</a>{t('auth.previewMailpitSuffix')}</p>}
    {error && <p className="note" data-tone="error" role="alert">{error}</p>}
    <form className="form" onSubmit={onConfirm}>
      <div className="field">
        <label htmlFor="registration-code">{t('auth.confirmCodeLabel')}</label>
        <input id="registration-code" name="code" inputMode="numeric" autoComplete="one-time-code"
          pattern="[0-9]{6}" maxLength={6} value={code} required autoFocus
          aria-describedby="registration-code-hint" disabled={busy}
          onChange={event => setCode(event.target.value.replace(/\D/g, ''))} />
        <span className="field-hint" id="registration-code-hint">{secondsLeft > 0
          ? t('auth.codeExpiresIn', { time: expiryTimeStr })
          : t('auth.codeExpired')}</span>
      </div>
      <div className="btn-row">
        <button className="btn btn-primary" type="submit" disabled={busy || code.length !== 6 || secondsLeft === 0}>{busy ? t('auth.pleaseWait') : t('auth.confirmBtn')}</button>
        <button className="btn" type="button" disabled={busy || resendWait > 0} onClick={() => void sendCode()}>{resendWait > 0 ? t('auth.resendIn', { seconds: resendWait }) : t('auth.resendBtn')}</button>
      </div>
    </form>
    <p className="form-foot"><button className="btn btn-quiet" type="button" disabled={busy} onClick={() => { setChallenge(null); setCode(''); setError('') }}>{t('auth.changeDetailsBtn')}</button></p>
  </>

  return (
    <>
      <div className="page-head">
        <h1>{t('auth.registerTitle')}</h1>
        <p className="page-sub">
          {t('auth.registerSub')}
        </p>
      </div>

      <AuthProvenanceNote />

      {error !== '' && (
        <p className="note" data-tone="error" role="alert">
          {error}
        </p>
      )}

      <form className="form form-register" onSubmit={onSubmit}>
        <div className="field">
          <label htmlFor="displayed-nickname">{t('auth.nicknameLabel')}</label>
          <input
            id="displayed-nickname"
            name="displayed_nickname"
            autoComplete="nickname"
            value={displayedNickname}
            onChange={(event) => setDisplayedNickname(event.target.value)}
            required
          />
        </div>

        <div className="field">
          <label htmlFor="login">{t('auth.loginFieldLabel')}</label>
          <input
            id="login"
            name="login"
            autoComplete="username"
            value={login}
            onChange={(event) => setLogin(event.target.value)}
            aria-invalid={errors.login !== undefined}
            aria-describedby={errors.login === undefined ? undefined : 'login-error'}
            required
          />
          {errors.login === undefined ? (
            <span className="field-hint">{t('auth.loginFieldHint')}</span>
          ) : (
            <span className="field-error" id="login-error">
              {errors.login}
            </span>
          )}
        </div>

        <div className="field">
          <label htmlFor="email">{t('auth.emailLabel')}</label>
          <input
            id="email"
            name="email"
            type="email"
            autoComplete="email"
            value={email}
            onChange={(event) => setEmail(event.target.value)}
            required
          />
        </div>

        <div className="field">
          <label htmlFor="password">{t('auth.newPasswordLabel')}</label>
          <input
            id="password"
            name="password"
            type="password"
            autoComplete="new-password"
            value={password}
            onChange={(event) => setPassword(event.target.value)}
            aria-invalid={errors.password !== undefined}
            aria-describedby={errors.password === undefined ? undefined : 'password-error'}
            required
          />
          {errors.password === undefined ? (
            <span className="field-hint">{t('auth.newPasswordHint')}</span>
          ) : (
            <span className="field-error" id="password-error">
              {errors.password}
            </span>
          )}
        </div>

        <div className="field">
          <label htmlFor="confirm">{t('auth.repeatPasswordLabel')}</label>
          <input
            id="confirm"
            name="confirm"
            type="password"
            autoComplete="new-password"
            value={confirm}
            onChange={(event) => setConfirm(event.target.value)}
            aria-invalid={errors.confirm !== undefined}
            aria-describedby={errors.confirm === undefined ? undefined : 'confirm-error'}
            required
          />
          {errors.confirm !== undefined && (
            <span className="field-error" id="confirm-error">
              {errors.confirm}
            </span>
          )}
        </div>

        <div className="field consent-field">
          <label className="consent-checkbox-label" htmlFor="register-consent">
            <input
              id="register-consent"
              type="checkbox"
              checked={consentAccepted}
              onChange={(event) => setConsentAccepted(event.target.checked)}
              required
            />
            <span>
              {locale === 'en' ? (
                <>
                  I agree to the <Link to="/privacy">Privacy Policy</Link> (personal data processing) and{' '}
                  <Link to="/terms">Terms of Service</Link> (16+).
                </>
              ) : (
                <>
                  Я даю согласие на обработку персональных данных в соответствии с{' '}
                  <Link to="/privacy">Политикой обработки ПДн</Link> и принимаю{' '}
                  <Link to="/terms">Пользовательское соглашение</Link> (16+).
                </>
              )}
            </span>
          </label>
        </div>

        <div className="btn-row">
          <button type="submit" className="btn btn-primary" disabled={busy || !consentAccepted}>
            {busy ? t('auth.sendingCodeBtn') : t('auth.sendCodeBtn')}
          </button>
        </div>
      </form>

      <p className="form-foot">
        {t('auth.alreadyRegistered')} <Link to="/login">{t('account.login')}</Link>
      </p>
    </>
  )
}

export default RegisterPage
