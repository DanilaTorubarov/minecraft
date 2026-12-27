import { Link } from 'react-router'
import { useAuth } from '../lib/auth-context'
import { useI18n } from '../lib/useI18n'

export default function TermsPage() {
  const { locale } = useI18n()
  const { user } = useAuth()
  const ru = locale !== 'en'

  return (
    <div className="legal-doc">
      <div className="split-row" style={{ alignItems: 'center', marginBottom: 12 }}>
        <div className="page-head" style={{ margin: 0 }}>
          <h1>{ru ? 'Пользовательское соглашение' : 'Terms of Service'}</h1>
          <p className="page-sub">
            {ru
              ? 'Правила использования игрового сервера и веб-панели Oasis Aero (16+).'
              : 'Rules for using the Oasis Aero Minecraft server and web panel (16+).'}
          </p>
        </div>
        <Link className="btn btn-sm" to={user ? '/cabinet' : '/login'}>
          {ru ? 'Назад' : 'Back'}
        </Link>
      </div>

      <section className="aero-card legal-section">
        <h2>{ru ? '1. Общие положения и возрастное ограничение' : '1. General Terms & Age Rating'}</h2>
        <p>
          {ru
            ? 'Проект Oasis Aero является некоммерческим игровым сервером Minecraft и сопутствующей веб-панелью. Материалы и интерактивное общение на платформе предназначены для пользователей старше 16 лет (16+).'
            : 'Oasis Aero is a community Minecraft server and companion web panel. Interactive features and community chat are intended for users aged 16 and older (16+).'}
        </p>
      </section>

      <section className="aero-card legal-section">
        <h2>{ru ? '2. Внутриигровая валюта и мини-игры' : '2. Virtual Coins & Minigames'}</h2>
        <p>
          {ru
            ? 'Все игровые монеты, предметы, приваты и очки мини-игр (Игровой зал) являются исключительно виртуальными игровыми элементами, не имеют денежной стоимости, не продаются за реальные деньги и не могут быть выведены или обменены на реальные денежные средства.'
            : 'All in-game coins, items, private cores, and Game Hall minigame rewards are strictly virtual gameplay elements with no monetary value. They cannot be bought for real money or redeemed for real-world currency.'}
        </p>
      </section>

      <section className="aero-card legal-section">
        <h2>{ru ? '3. Правила поведения и модерация' : '3. Conduct & Moderation'}</h2>
        <ul>
          <li>{ru ? 'Запрещено использование читов, вредоносных модификаций, эксплуатация уязвимостей и спам.' : 'Cheats, malicious mods, exploit abuse, and spam are prohibited.'}</li>
          <li>{ru ? 'Запрещены оскорбления, угрозы, публикация чужих персональных данных и нарушение законодательства РФ.' : 'Harassment, threats, doxxing, and illegal content are strictly forbidden.'}</li>
          <li>{ru ? 'Администрация вправе ограничивать доступ к чату или серверу при нарушении правил.' : 'Staff may mute or suspend accounts that violate these rules.'}</li>
        </ul>
      </section>

      <section className="aero-card legal-section">
        <h2>{ru ? '4. Отказ от ответственности' : '4. Disclaimer'}</h2>
        <p>
          {ru
            ? 'Oasis Aero не является официальным продуктом Mojang AB или Microsoft. Все права на Minecraft принадлежат Mojang Synergies AB.'
            : 'Oasis Aero is not an official Minecraft product and is not approved by or associated with Mojang AB or Microsoft.'}
        </p>
      </section>
    </div>
  )
}
