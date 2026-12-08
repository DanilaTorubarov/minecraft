import globeIcon from '../assets/icons/vista-search-globe.png'
import { type Locale } from '../lib/i18n'
import { useI18n } from '../lib/useI18n'
import { playSound } from '../lib/sounds'

export default function LanguageControl() {
  const { locale, setLocale, t } = useI18n()

  return (
    <label className="theme-control">
      <img src={globeIcon} alt="" aria-hidden="true" />
      <span>{t('settings.languageLabel')}</span>
      <select
        value={locale}
        onChange={(event) => {
          playSound('click')
          setLocale((event.target.value === 'en' ? 'en' : 'ru') as Locale)
        }}
      >
        <option value="ru">Русский (RU)</option>
        <option value="en">English (EN)</option>
      </select>
    </label>
  )
}
