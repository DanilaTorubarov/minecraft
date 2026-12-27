import { useState } from 'react'
import { Link } from 'react-router'
import { useI18n } from '../lib/useI18n'

const STORAGE_KEY = 'oasis.cookieNotice.v1'

function isDismissed(): boolean {
  try {
    return window.localStorage.getItem(STORAGE_KEY) === '1'
  } catch {
    return false
  }
}

export default function CookieNotice() {
  const { locale } = useI18n()
  const ru = locale !== 'en'
  const [dismissed, setDismissed] = useState<boolean>(() => isDismissed())

  if (dismissed) return null

  function dismiss() {
    setDismissed(true)
    try {
      window.localStorage.setItem(STORAGE_KEY, '1')
    } catch {
      // Ignore storage failures in private browsing.
    }
  }

  return (
    <aside
      className="cookie-notice-bar"
      role="region"
      aria-label={ru ? 'Уведомление о cookie и локальном хранилище' : 'Cookie and localStorage notice'}
    >
      <p className="cookie-notice-text">
        {ru ? (
          <>
            Мы используем технический cookie <code>session</code> для авторизации и <code>localStorage</code> для сохранения темы, обоев и звука. Рекламные трекеры не используются.{' '}
            <Link to="/privacy">Подробнее</Link>
          </>
        ) : (
          <>
            We use a strictly necessary <code>session</code> cookie for sign-in and <code>localStorage</code> for theme, wallpaper, and sound preferences. No ad trackers.{' '}
            <Link to="/privacy">Learn more</Link>
          </>
        )}
      </p>
      <button type="button" className="btn btn-primary btn-sm" onClick={dismiss}>
        {ru ? 'Понятно' : 'Got it'}
      </button>
    </aside>
  )
}
