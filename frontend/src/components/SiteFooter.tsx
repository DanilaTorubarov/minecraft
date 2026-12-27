import { Link } from 'react-router'
import { useI18n } from '../lib/useI18n'

/**
 * Shared Oasis Aero compliance footer: links to Privacy Policy, Terms of Service,
 * About/Credits, and the mandatory 16+ age rating badge (436-FZ).
 */
export default function SiteFooter() {
  const { locale } = useI18n()
  const ru = locale !== 'en'

  return (
    <footer className="site-legal-footer" aria-label={ru ? 'Правовая информация' : 'Legal information'}>
      <nav className="site-legal-links">
        <Link to="/privacy">{ru ? 'Политика обработки ПДн' : 'Privacy Policy'}</Link>
        <span aria-hidden="true">·</span>
        <Link to="/terms">{ru ? 'Пользовательское соглашение' : 'Terms of Service'}</Link>
        <span aria-hidden="true">·</span>
        <Link to="/about">{ru ? 'О проекте и лицензии' : 'About & Credits'}</Link>
      </nav>
      <span
        className="aero-badge site-age-badge"
        title={ru ? 'Информационная продукция для лиц старше 16 лет (436-ФЗ)' : 'Rated 16+'}
      >
        16+
      </span>
    </footer>
  )
}
