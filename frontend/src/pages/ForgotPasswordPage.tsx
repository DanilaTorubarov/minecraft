import { useEffect, useState, type SubmitEvent } from 'react'
import { Link, useNavigate } from 'react-router'
import AuthProvenanceNote from '../components/AuthProvenanceNote'
import {
  ApiError,
  confirmPasswordReset,
  sharedMessage,
  startPasswordReset,
  type RegistrationChallenge,
} from '../lib/api'
import { useAuth } from '../lib/auth-context'
import { playSound } from '../lib/sounds'
import { useI18n } from '../lib/useI18n'

function ForgotPasswordPage() {
  const { refresh } = useAuth()
  const { locale, t } = useI18n()
  const navigate = useNavigate()

  const [identifier, setIdentifier] = useState('')
  const [challenge, setChallenge] = useState<RegistrationChallenge | null>(null)
  const [deadline, setDeadline] = useState(0)
  const [secondsLeft, setSecondsLeft] = useState(0)
  const [resendWait, setResendWait] = useState(0)
  const [code, setCode] = useState('')
  const [newPassword, setNewPassword] = useState('')
  const [confirmPassword, setConfirmPassword] = useState('')
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  function requestErrorMessage(problem: unknown): string {
    if (problem instanceof ApiError) {
      const shared = sharedMessage(problem.status, locale)
      if (shared !== null) return shared
      if (problem.status === 400) return t('forgot.errEmptyIdentifier')
      if (problem.status === 503) return t('forgot.errUnavailable')
    }
    return t('forgot.errSendFailed')
  }

  function confirmErrorMessage(problem: unknown): string {
    if (problem instanceof ApiError) {
      const shared = sharedMessage(problem.status, locale)
      if (shared !== null) return shared
      if (problem.status === 400) return t('forgot.errConfirmBad')
    }
    return t('forgot.errConfirmFailed')
  }

  useEffect(() => {
    if (!challenge) return
    const timer = window.setInterval(() => {
      setSecondsLeft(Math.max(0, Math.floor((deadline - Date.now()) / 1000)))
      setResendWait((left) => Math.max(0, left - 1))
    }, 1000)
    return () => window.clearInterval(timer)
  }, [challenge, deadline])

  async function sendCode() {
    setError('')
    setBusy(true)
    try {
      const next = await startPasswordReset(identifier)
      setChallenge(next)
      setDeadline(Date.now() + next.expires_in * 1000)
      setSecondsLeft(next.expires_in)
      setResendWait(60)
      setCode('')
      playSound('done')
    } catch (problem) {
      setError(requestErrorMessage(problem))
    } finally {
      setBusy(false)
    }
  }

  async function onStart(event: SubmitEvent<HTMLFormElement>) {
    event.preventDefault()
    if (!identifier.trim()) {
      setError(t('forgot.errEmptyIdentifier'))
      return
    }
    await sendCode()
  }

  async function onConfirm(event: SubmitEvent<HTMLFormElement>) {
    event.preventDefault()
    if (!challenge) return
    setError('')

    if (newPassword !== '') {
      if (newPassword.length < 6 || newPassword.length > 128) {
        setError(t('forgot.errPasswordRange'))
        return
      }
      if (newPassword !== confirmPassword) {
        setError(t('auth.errPasswordMismatch'))
        return
      }
    }

    setBusy(true)
    try {
      await confirmPasswordReset(challenge.challenge, code, newPassword || undefined)
      await refresh()
      playSound('done')
      navigate('/cabinet', { replace: true })
    } catch (problem) {
      setError(confirmErrorMessage(problem))
      setBusy(false)
    }
  }

  if (challenge) {
    const expiryTimeStr = `${Math.floor(secondsLeft / 60)}:${String(secondsLeft % 60).padStart(2, '0')}`
    return (
      <>
        <div className="page-head">
          <h1>{t('forgot.enterCodeTitle')}</h1>
          <p className="page-sub">
            {t('forgot.enterCodeSub', { identifier: identifier.trim() })}
          </p>
        </div>

        {challenge.email_delivery === 'preview' && (
          <p className="note">
            {t('auth.previewMailpitPrefix')}
            <a href="http://localhost:8025" target="_blank" rel="noreferrer">Mailpit</a>
            {t('forgot.previewCodeSuffix')}
          </p>
        )}

        {error !== '' && (
          <p className="note" data-tone="error" role="alert">
            {error}
          </p>
        )}

        <form className="form" onSubmit={onConfirm}>
          <div className="field">
            <label htmlFor="reset-code">{t('forgot.codeLabel')}</label>
            <input
              id="reset-code"
              name="code"
              inputMode="numeric"
              autoComplete="one-time-code"
              pattern="[0-9]{6}"
              maxLength={6}
              value={code}
              required
              autoFocus
              aria-describedby="reset-code-hint"
              disabled={busy}
              onChange={(event) => setCode(event.target.value.replace(/\D/g, ''))}
            />
            <span className="field-hint" id="reset-code-hint">
              {secondsLeft > 0
                ? t('forgot.codeExpiresShort', { time: expiryTimeStr })
                : t('auth.codeExpired')}
            </span>
          </div>

          <div className="field">
            <label htmlFor="reset-new-password">{t('forgot.newPasswordOptional')}</label>
            <input
              id="reset-new-password"
              type="password"
              autoComplete="new-password"
              minLength={6}
              maxLength={128}
              value={newPassword}
              disabled={busy}
              placeholder={t('forgot.newPasswordPlaceholder')}
              onChange={(event) => setNewPassword(event.target.value)}
            />
          </div>

          {newPassword !== '' && (
            <div className="field">
              <label htmlFor="reset-confirm-password">{t('forgot.confirmNewPassword')}</label>
              <input
                id="reset-confirm-password"
                type="password"
                autoComplete="new-password"
                minLength={6}
                maxLength={128}
                value={confirmPassword}
                disabled={busy}
                required
                onChange={(event) => setConfirmPassword(event.target.value)}
              />
            </div>
          )}

          <div className="btn-row">
            <button
              className="btn btn-primary"
              type="submit"
              disabled={busy || code.length !== 6 || secondsLeft === 0}
            >
              {busy
                ? t('auth.pleaseWait')
                : newPassword !== ''
                  ? t('forgot.submitWithPassword')
                  : t('forgot.submitCodeOnly')}
            </button>
            <button
              className="btn"
              type="button"
              disabled={busy || resendWait > 0}
              onClick={() => void sendCode()}
            >
              {resendWait > 0 ? t('auth.resendIn', { seconds: resendWait }) : t('auth.resendBtn')}
            </button>
          </div>
        </form>

        <p className="form-foot">
          <button
            className="btn btn-quiet"
            type="button"
            disabled={busy}
            onClick={() => {
              setChallenge(null)
              setCode('')
              setNewPassword('')
              setConfirmPassword('')
              setError('')
            }}
          >
            {t('forgot.tryAnother')}
          </button>
        </p>
      </>
    )
  }

  return (
    <>
      <div className="page-head">
        <h1>{t('auth.forgotTitle')}</h1>
        <p className="page-sub">
          {t('auth.forgotSub')}
        </p>
      </div>

      <AuthProvenanceNote />

      {error !== '' && (
        <p className="note" data-tone="error" role="alert">
          {error}
        </p>
      )}

      <form className="form" onSubmit={onStart}>
        <div className="field">
          <label htmlFor="forgot-identifier">{t('auth.identifierLabel')}</label>
          <input
            id="forgot-identifier"
            name="identifier"
            type="text"
            autoComplete="username"
            autoCapitalize="none"
            spellCheck={false}
            value={identifier}
            onChange={(event) => setIdentifier(event.target.value)}
            required
          />
        </div>

        <div className="btn-row">
          <button type="submit" className="btn btn-primary" disabled={busy}>
            {busy ? t('auth.sendingRecoveryBtn') : t('auth.sendRecoveryBtn')}
          </button>
          <Link to="/login" className="btn btn-quiet">
            {t('auth.backToLogin')}
          </Link>
        </div>
      </form>
    </>
  )
}

export default ForgotPasswordPage
