import type { ReactNode } from 'react'
import { Navigate } from 'react-router'
import { useAuth } from '../lib/auth-context'
import { useI18n } from '../lib/useI18n'

function RequireAuth({ children }: { children: ReactNode }) {
  const { user, ready } = useAuth()
  const { t } = useI18n()

  // Waiting for the first answer beats redirecting a signed-in player to the login
  // page just because the session had not been read yet.
  if (!ready) {
    return <p className="loading">{t('shell.loadingAccount')}</p>
  }

  if (user === null) {
    return <Navigate to="/login" replace />
  }

  return <>{children}</>
}

export default RequireAuth
