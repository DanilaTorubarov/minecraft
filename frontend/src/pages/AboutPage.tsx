import { Link } from 'react-router'
import { useAuth } from '../lib/auth-context'
import { useI18n } from '../lib/useI18n'

export default function AboutPage() {
  const { locale } = useI18n()
  const { user } = useAuth()
  const ru = locale !== 'en'

  return (
    <div className="legal-doc">
      <div className="split-row" style={{ alignItems: 'center', marginBottom: 12 }}>
        <div className="page-head" style={{ margin: 0 }}>
          <h1>{ru ? 'О проекте и лицензии' : 'About & Third-Party Credits'}</h1>
          <p className="page-sub">
            {ru
              ? 'Используемые ресурсы, музыка, шрифты и благодарности авторам.'
              : 'Third-party artwork, music, fonts, and license attributions.'}
          </p>
        </div>
        <Link className="btn btn-sm" to={user ? '/cabinet' : '/login'}>
          {ru ? 'Назад' : 'Back'}
        </Link>
      </div>

      <section className="aero-card legal-section">
        <h2>{ru ? 'Музыка (Creative Commons)' : 'Music (Creative Commons)'}</h2>
        <p>
          {ru
            ? 'Фоновые музыкальные композиции плеера (Lobby Time, Crinoline Dreams, Chill, Local Forecast, Airport Lounge, Inspired, Vibing Over Venus, Smooth Lovin, Pamgaea, Past Sadness, Backed Vibes Clean) — автор Kevin MacLeod (incompetech.com), лицензия Creative Commons: By Attribution 4.0 International (CC BY 4.0).'
            : 'Built-in music player tracks (Lobby Time, Crinoline Dreams, Chill, Local Forecast, Airport Lounge, Inspired, Vibing Over Venus, Smooth Lovin, Pamgaea, Past Sadness, Backed Vibes Clean) by Kevin MacLeod (incompetech.com), licensed under Creative Commons: By Attribution 4.0 International (CC BY 4.0).'}
        </p>
      </section>

      <section className="aero-card legal-section">
        <h2>{ru ? 'Иконки и графика интерфейса' : 'Icons & UI Artwork'}</h2>
        <ul>
          <li>
            <strong>Windows Vista Icons</strong> — {ru ? 'архивные иконки из каталога Frutiger Aero Archive; права на оригинальную графику принадлежат их правообладателям.' : 'archival icons sourced from the Frutiger Aero Archive; original artwork rights remain with their respective owners.'}
          </li>
          <li>
            <strong>KDE Oxygen Icons</strong> — {ru ? 'иконки настроек, профиля и уведомлений (лицензия LGPL-3.0).' : 'settings, profile, and notification icons (LGPL-3.0).'}
          </li>
          <li>
            <strong>Microsoft Fluent UI Emoji 3D</strong> — {ru ? 'иконка кирки для мини-игры (лицензия MIT).' : '3D pickaxe icon used in Minefall (MIT).'}
          </li>
          <li>
            <strong>Green (Aero) Cursors</strong> — {ru ? 'набор курсоров от Abbas (Public Domain).' : 'cursor set by Abbas (Public Domain).'}
          </li>
          <li>
            <strong>Open Sans</strong> — {ru ? 'шрифт интерфейса (SIL Open Font License 1.1).' : 'UI typeface (SIL Open Font License 1.1).'}
          </li>
        </ul>
      </section>

      <section className="aero-card legal-section">
        <h2>{ru ? 'Текстуры и скины Minecraft' : 'Minecraft Textures & Skins'}</h2>
        <p>
          {ru
            ? 'Текстуры предметов, блоков и стандартный скин Стива извлекаются из официальных игровых ресурсов клиента Minecraft. Права на графику Minecraft принадлежат Mojang Synergies AB. Oasis Aero — независимый некоммерческий проект, не аффилированный с Mojang AB или Microsoft.'
            : 'Item/block textures and the fallback Steve skin come from official Minecraft client assets. All Minecraft artwork rights belong to Mojang Synergies AB. Oasis Aero is an independent community project not affiliated with Mojang AB or Microsoft.'}
        </p>
      </section>
    </div>
  )
}
