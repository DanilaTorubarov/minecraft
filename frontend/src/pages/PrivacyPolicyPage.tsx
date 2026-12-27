import { Link } from 'react-router'
import { useAuth } from '../lib/auth-context'
import { useI18n } from '../lib/useI18n'

export default function PrivacyPolicyPage() {
  const { locale } = useI18n()
  const { user } = useAuth()
  const ru = locale !== 'en'

  return (
    <div className="legal-doc">
      <div className="split-row" style={{ alignItems: 'center', marginBottom: 12 }}>
        <div className="page-head" style={{ margin: 0 }}>
          <h1>{ru ? 'Политика обработки персональных данных' : 'Privacy Policy'}</h1>
          <p className="page-sub">
            {ru
              ? 'Редакция в соответствии с Федеральным законом № 152-ФЗ «О персональных данных».'
              : 'Personal Data Processing Policy for Oasis Aero (152-FZ compliant).'}
          </p>
        </div>
        <Link className="btn btn-sm" to={user ? '/cabinet' : '/login'}>
          {ru ? 'Назад' : 'Back'}
        </Link>
      </div>

      <section className="aero-card legal-section">
        <h2>{ru ? '1. Какие данные мы собираем' : '1. Data We Collect'}</h2>
        <p>
          {ru
            ? 'При регистрации и использовании платформы Oasis Aero обрабатываются только данные, необходимые для работы игрового аккаунта и веб-панели:'
            : 'When you register and use Oasis Aero, we process only the data needed to operate your account and game panel:'}
        </p>
        <ul>
          <li>{ru ? 'Логин, отображаемый никнейм, адрес электронной почты и криптографический хеш пароля (Argon2id).' : 'Login, display nickname, email address, and Argon2id password hash.'}</li>
          <li>{ru ? 'Привязанные Minecraft-аккаунты (UUID, никнейм), игровая статистика, инвентарь, скины и клановая принадлежность.' : 'Linked Minecraft accounts (UUID, username), gameplay statistics, inventory snapshots, skins, and clan membership.'}</li>
          <li>{ru ? 'Идентификаторы Discord и Telegram — исключительно при добровольной привязке пользователем.' : 'Discord and Telegram IDs — only when voluntarily linked by you.'}</li>
          <li>{ru ? 'Технические данные безопасности: cookie сессии (session) и записи журнала аудита для защиты от подбора паролей и нарушений.' : 'Security metadata: session cookie and audit logs used to prevent brute-force attempts and abuse.'}</li>
        </ul>
      </section>

      <section className="aero-card legal-section">
        <h2>{ru ? '2. Цели и хранение данных' : '2. Purpose & Storage'}</h2>
        <p>
          {ru
            ? 'Данные используются исключительно для аутентификации, синхронизации игрового сервера Minecraft с веб-панелью, отправки кодов подтверждения по почте и обеспечения безопасности. Мы не продаём персональные данные и не используем сторонние рекламные трекеры. Скины и головы персонажей проксируются через наш собственный сервер, чтобы браузер пользователя не передавал свой IP-адрес сторонним сервисам.'
            : 'Data is used solely for authentication, syncing the Minecraft server with the web panel, sending verification emails, and platform security. We never sell personal data or use third-party ad trackers. Character skins and heads are proxied through our own backend so your browser does not expose your IP address to foreign third-party hosts.'}
        </p>
      </section>

      <section className="aero-card legal-section">
        <h2>{ru ? '3. Cookies и localStorage' : '3. Cookies & localStorage'}</h2>
        <p>
          {ru
            ? 'Сайт использует один технический HttpOnly cookie `session` для поддержания входа в аккаунт, а также `localStorage` браузера для сохранения темы оформления, обоев, настроек звука и языка интерфейса.'
            : 'The site uses one strictly necessary HttpOnly `session` cookie to keep you signed in, plus browser `localStorage` for theme, wallpaper, sound, and language preferences.'}
        </p>
      </section>

      <section className="aero-card legal-section">
        <h2>{ru ? '4. Отзыв согласия и удаление аккаунта' : '4. Withdrawal of Consent & Account Deletion'}</h2>
        <p>
          {ru
            ? 'Вы можете в любой момент удалить свой аккаунт и персональные данные самостоятельно в разделе «Аккаунт → Удаление аккаунта» после подтверждения пароля. При удалении немедленно стираются e-mail, логин, хеш пароля, активные сессии, привязки Minecraft, Discord и Telegram.'
            : 'You can permanently delete your account and personal data at any time in Account → Delete Account after confirming your password. Deletion immediately removes your email, login, password hash, active sessions, and linked Minecraft, Discord, and Telegram accounts.'}
        </p>
      </section>
    </div>
  )
}
