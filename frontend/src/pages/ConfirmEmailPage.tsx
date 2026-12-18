import { useState } from 'react'
import { Link, useLocation } from 'react-router'
import { ApiError, confirmEmail } from '../lib/api'
import { useAuth } from '../lib/auth-context'
import { playSound } from '../lib/sounds'
import { useI18n } from '../lib/useI18n'

export default function ConfirmEmailPage() {
  const location = useLocation()
  const { refresh } = useAuth()
  const { t } = useI18n()
  const [token] = useState(() => new URLSearchParams(location.hash.slice(1)).get('token') ?? '')
  const [busy, setBusy] = useState(false)
  const [complete, setComplete] = useState(false)
  const [error, setError] = useState('')

  async function confirm() {
    setBusy(true); setError('')
    try {
      await confirmEmail(token)
      setComplete(true)
      playSound('done')
      await refresh()
    } catch (problem) {
      setError(problem instanceof ApiError && problem.status === 409
        ? t('confirmEmail.conflict')
        : t('confirmEmail.invalid'))
    } finally { setBusy(false) }
  }

  return <>
    <div className="page-head"><h1>{complete ? t('confirmEmail.doneTitle') : t('confirmEmail.title')}</h1>
      <p className="page-sub">{complete ? t('confirmEmail.doneSub') : t('confirmEmail.sub')}</p>
    </div>
    {error && <p className="note" data-tone="error" role="alert">{error}</p>}
    {complete ? <Link className="btn btn-primary" to="/login">{t('account.login')}</Link> :
      <button className="btn btn-primary" onClick={confirm} disabled={busy || token === ''}>{busy ? t('confirmEmail.confirming') : t('confirmEmail.btn')}</button>}
    {!token && <p className="note">{t('confirmEmail.missingToken')}</p>}
  </>
}
