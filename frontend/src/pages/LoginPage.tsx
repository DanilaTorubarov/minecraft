import { useState, type SubmitEvent } from 'react'
import { Link, useLocation, useNavigate, useSearchParams } from 'react-router'
import AuthProvenanceNote from '../components/AuthProvenanceNote'
import { ApiError, sharedMessage } from '../lib/api'
import { playSound } from '../lib/sounds'
import { useAuth } from '../lib/auth-context'
import { useI18n } from '../lib/useI18n'
import { type Locale } from '../lib/i18n'

function messageFor(error: unknown, t: (key: string) => string, locale: Locale): string {
  if (error instanceof ApiError) {
    const shared = sharedMessage(error.status, locale)
    if (shared !== null) {
      return shared
    }
    if (error.status === 401) {
      // The panel answers an unknown identifier and a wrong password identically, and so
      // does this copy: it must not hint at which accounts exist.
      return t('auth.errInvalidLogin')
    }
    if (error.status === 403) {
      return t('auth.errAccountBanned')
    }
  }
  return t('auth.errGeneric')
}

function LoginPage() {
  const { signIn } = useAuth()
  const { locale, t } = useI18n()
  const navigate = useNavigate()
  const location = useLocation()
  const securityNotice = typeof location.state?.securityNotice === 'string' ? location.state.securityNotice : ''
  const [params] = useSearchParams()
  const justRegistered = params.get('registered') === '1'

  const [identifier, setIdentifier] = useState('')
  const [password, setPassword] = useState('')
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  async function onSubmit(event: SubmitEvent<HTMLFormElement>) {
    event.preventDefault()
    setError('')
    setBusy(true)
    try {
      await signIn(identifier, password)
      playSound('done')
      navigate('/cabinet', { replace: true })
    } catch (problem) {
      setError(messageFor(problem, t, locale))
      setBusy(false)
    }
  }

  return (
    <>
      <div className="page-head">
        <h1>{t('auth.loginTitle')}</h1>
        <p className="page-sub">{t('auth.loginSub')}</p>
      </div>

      <AuthProvenanceNote />

      {justRegistered && (
        <p className="note" data-tone="ok">
          {t('auth.justRegistered')}
        </p>
      )}
      {securityNotice && <p className="note" data-tone="ok" role="status">{securityNotice}</p>}

      {error !== '' && (
        <p className="note" data-tone="error" role="alert">
          {error}
        </p>
      )}

      <form className="form" onSubmit={onSubmit}>
        <div className="field">
          <label htmlFor="identifier">{t('auth.identifierLabel')}</label>
          <input
            id="identifier"
            name="username"
            type="text"
            autoComplete="username"
            autoCapitalize="none"
            spellCheck={false}
            value={identifier}
            onChange={(event) => setIdentifier(event.target.value)}
            required
          />
        </div>

        <div className="field">
          <label htmlFor="password">{t('auth.passwordLabel')}</label>
          <input
            id="password"
            name="password"
            type="password"
            autoComplete="current-password"
            value={password}
            onChange={(event) => setPassword(event.target.value)}
            required
          />
          <span className="field-hint">{t('auth.passwordHint')}</span>
        </div>

        <div className="btn-row">
          <button type="submit" className="btn btn-primary" disabled={busy}>
            {busy ? t('auth.loggingInBtn') : t('auth.loginBtn')}
          </button>
          <Link to="/forgot-password" className="btn btn-quiet">
            {t('auth.forgotLink')}
          </Link>
        </div>
      </form>

      <p className="form-foot">
        {t('auth.noAccount')} <Link to="/register">{t('auth.registerLink')}</Link>{t('auth.noAccountTail')}
      </p>
    </>
  )
}

export default LoginPage
