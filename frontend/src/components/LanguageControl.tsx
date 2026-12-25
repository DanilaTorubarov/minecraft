import globeIcon from '../assets/icons/vista-search-globe.webp'
import { setMyLocale } from '../lib/api'
import { useAuth } from '../lib/auth-context'
import { type Locale } from '../lib/i18n'
import { useI18n } from '../lib/useI18n'
import { playSound } from '../lib/sounds'

export default function LanguageControl() {
  const { locale, setLocale, t } = useI18n()
  const { user } = useAuth()

  return (
    <label className="theme-control">
      <img src={globeIcon} alt="" aria-hidden="true" />
      <span>{t('settings.languageLabel')}</span>
      <select
        value={locale}
        onChange={(event) => {
          const next: Locale = event.target.value === 'en' ? 'en' : 'ru'
          playSound('click')
          setLocale(next)
          if (user) {
            void setMyLocale(next).catch((err) => console.error('Failed to sync locale', err))
          }
        }}
      >
        <option value="ru">Русский (RU)</option>
        <option value="en">English (EN)</option>
      </select>
    </label>
  )
}
