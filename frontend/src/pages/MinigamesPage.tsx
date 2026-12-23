import { useState } from 'react'
import chestIcon from '../assets/icons/game-lucky-chest.png'
import minesIcon from '../assets/icons/game-minesweeper.png'
import minefallIcon from '../assets/icons/game-minefall.png'
import coinIcon from '../assets/icons/coin.png'
import LuckyChestGame from '../components/LuckyChestGame'
import MinesweeperGame from '../components/MinesweeperGame'
import MinefallGame from '../components/MinefallGame'
import PayerSelect from '../components/PayerSelect'
import BankTransferCard from '../components/BankTransferCard'
import { useAuth } from '../lib/auth-context'
import { DEMO_INITIAL_BALANCE, DEMO_PAYER_UUID } from '../lib/demoMinigames'
import { plural } from '../lib/i18n'
import { useI18n } from '../lib/useI18n'
import { useStatistics } from '../lib/useStatistics'
import { useMinigameRules, usePayer } from '../lib/useMinigames'
import { formatCoins, type Payer } from '../lib/minigames'

type GameId = 'chest' | 'mines' | 'minefall'
type Volatility = 'low' | 'medium' | 'high'
type VolatilityFilter = 'all' | Volatility

interface GameCatalogItem {
  id: GameId
  icon: string
  volatility: Volatility
  title: string
  desc: string
  tag: string
  playLabel: string
}

export default function MinigamesPage({ onGoToAccount }: { onGoToAccount?: () => void }) {
  const { user, ready } = useAuth()
  const { locale, t } = useI18n()
  const { stats, loadError, retry } = useStatistics(user?.id)
  const { rules, error: rulesError, retry: retryRules } = useMinigameRules()
  const { payer, choose } = usePayer(stats?.accounts ?? [])
  const [game, setGame] = useState<GameId | null>(null)
  const [volatilityFilter, setVolatilityFilter] = useState<VolatilityFilter>('all')
  const [showBank, setShowBank] = useState(false)
  const [demoPreferred, setDemoPreferred] = useState(false)
  const [demoBalance, setDemoBalance] = useState(DEMO_INITIAL_BALANCE)

  if (!ready) return <p className="loading">{t('games.loading')}</p>
  if (!rules) {
    return rulesError
      ? <div className="note" data-tone="error" role="alert"><p>{rulesError}</p><button className="btn" onClick={retryRules}>{t('games.retryRules')}</button></div>
      : <p className="loading">{t('games.loadingRules')}</p>
  }

  const canPlayReal = user !== null && stats !== null && payer !== null
  const isDemo = !canPlayReal || demoPreferred

  const demoPayer: Payer = {
    uuid: DEMO_PAYER_UUID,
    username: t('games.demo.badge'),
    coins: demoBalance,
  }
  const accounts: Payer[] = isDemo
    ? [demoPayer]
    : stats.accounts.map(({ uuid, username, coins }) => ({ uuid, username, coins }))
  const activePayer = isDemo ? demoPayer : payer
  const bankCoins = isDemo ? demoBalance : (stats.bank_coins ?? user.bank_coins ?? 0)
  const props = {
    payer: activePayer,
    accounts,
    onChoosePayer: choose,
    rules,
    onBack: () => setGame(null),
    bankCoins,
    demo: isDemo,
    onDemoBalanceChange: setDemoBalance,
  }
  const rulesNotice = rulesError ? <div className="note" data-tone="error" role="alert"><p>{t('games.rulesRefreshNotice')}</p><button className="btn" onClick={retryRules}>{t('games.retryRules')}</button></div> : null

  const demoBanner = isDemo ? (
    <div className="games-demo-bar" role="status">
      <div style={{ display: 'flex', alignItems: 'center', gap: 8, minWidth: 0 }}>
        <span className="games-demo-pill">{t('games.demo.badge')}</span>
        <span className="games-demo-text">{t('games.demo.banner')}</span>
      </div>
      <div style={{ display: 'flex', gap: 6, flexShrink: 0 }}>
        <button type="button" className="btn btn-secondary btn-xs" onClick={() => setDemoBalance(DEMO_INITIAL_BALANCE)}>
          {t('games.demo.resetBtn')}
        </button>
        {canPlayReal ? (
          <button type="button" className="btn btn-primary btn-xs" onClick={() => { setDemoPreferred(false); setGame(null) }}>
            {t('games.demo.switchToReal')}
          </button>
        ) : onGoToAccount ? (
          <button type="button" className="btn btn-primary btn-xs" onClick={onGoToAccount}>
            {user ? t('games.linkBtn') : t('games.signInBtn')}
          </button>
        ) : null}
      </div>
    </div>
  ) : null

  if (game === 'chest') return <>{rulesNotice}{demoBanner}<LuckyChestGame key={isDemo ? 'demo' : user.id} {...props} userId={user?.id ?? 0} /></>
  if (game === 'mines') return <>{rulesNotice}{demoBanner}<MinesweeperGame key={isDemo ? 'demo' : user.id} {...props} /></>
  if (game === 'minefall') return <>{rulesNotice}{demoBanner}<MinefallGame key={isDemo ? 'demo' : user.id} {...props} /></>

  const bankCoinWord = plural(locale, bankCoins, {
    one: locale === 'en' ? 'coin' : 'монета',
    few: 'монеты',
    many: 'монет',
    other: locale === 'en' ? 'coins' : 'монет',
  })

  const volatilityLabel = (v: Volatility) => {
    if (v === 'low') return locale === 'en' ? 'Low risk' : 'Низкий риск'
    if (v === 'medium') return locale === 'en' ? 'Medium risk' : 'Средний риск'
    return locale === 'en' ? 'High risk' : 'Высокий риск'
  }

  const catalog: GameCatalogItem[] = [
    {
      id: 'chest',
      icon: chestIcon,
      volatility: 'medium',
      title: t('games.chest.title'),
      desc: t('games.chest.cardDesc'),
      tag: locale === 'en' ? '1×3 ocean slot' : 'Океанский слот 1×3',
      playLabel: t('games.chest.playBtn'),
    },
    {
      id: 'mines',
      icon: minesIcon,
      volatility: 'high',
      title: t('games.mines.title'),
      desc: t('games.mines.cardDesc'),
      tag: locale === 'en' ? `5×5 field · ${rules.mines.min_safe}+ ores` : `Поле 5×5 · от ${rules.mines.min_safe} руды`,
      playLabel: t('games.mines.playBtn'),
    },
    {
      id: 'minefall',
      icon: minefallIcon,
      volatility: 'low',
      title: t('games.minefall.title'),
      desc: t('games.minefall.cardDesc'),
      tag: locale === 'en' ? '10-column shaft' : 'Шахта · 10 колонок',
      playLabel: t('games.minefall.playBtn'),
    },
  ]

  const visibleGames = volatilityFilter === 'all'
    ? catalog
    : catalog.filter((item) => item.volatility === volatilityFilter)

  const filterOptions: Array<{ id: VolatilityFilter; label: string }> = [
    { id: 'all', label: locale === 'en' ? `All (${catalog.length})` : `Все (${catalog.length})` },
    { id: 'low', label: locale === 'en' ? 'Low' : 'Низкая' },
    { id: 'medium', label: locale === 'en' ? 'Medium' : 'Средняя' },
    { id: 'high', label: locale === 'en' ? 'High' : 'Высокая' },
  ]

  return <div className="minigame-workspace games-hub">
    <section className="games-hero">
      <div className="games-hero-main">
        <h1>{t('games.title')}</h1>
        <p className="page-sub">{t('games.hubSub')}</p>
      </div>
      <div className="games-hero-controls">
        <div className="chest-balance-pill casino-payer-pill web-bank-pill" title={isDemo ? t('games.demo.balanceLabel') : t('games.bankPillTitle')}>
          <img src={coinIcon} alt="" className="chest-coin-icon" />
          <span className="bank-pill-label">{isDemo ? t('games.demo.balanceLabel') : (locale === 'en' ? 'Web Bank:' : 'Web Bank:')}</span>
          <span className="chest-balance-num">{formatCoins(bankCoins, locale)}</span>
          <span className="chest-balance-label">{bankCoinWord}</span>
        </div>
        {!isDemo && (
          <div className="games-pocket-wrap">
            <span className="muted">{locale === 'en' ? 'Pocket:' : 'Карман:'}</span>
            <PayerSelect payer={activePayer} accounts={accounts} onChoose={choose} />
          </div>
        )}
        <div className="games-hero-actions">
          {!isDemo && stats && (
            <button
              type="button"
              className="btn btn-secondary btn-sm"
              aria-expanded={showBank}
              onClick={() => setShowBank((open) => !open)}
            >
              {showBank
                ? (locale === 'en' ? 'Hide bank' : 'Скрыть банк')
                : (locale === 'en' ? 'Deposit / Withdraw' : 'Пополнить / Вывести')}
            </button>
          )}
          {canPlayReal && !isDemo && (
            <button type="button" className="btn btn-quiet btn-sm" onClick={() => setDemoPreferred(true)}>
              {t('games.demo.switchToDemo')}
            </button>
          )}
        </div>
      </div>
    </section>
    {rulesNotice}
    {demoBanner}
    {user && !stats && loadError && (
      <div className="note" data-tone="error" role="alert"><p>{loadError}</p><button className="btn" onClick={retry}>{t('games.retryPlayers')}</button></div>
    )}
    {!isDemo && stats && showBank && (
      <section className="games-bank-drawer" aria-label={t('games.bankSectionTitle')}>
        <div className="section-head">
          <h2>{t('games.bankSectionTitle')}</h2>
          <p className="muted">{t('games.bankSectionSub')}</p>
        </div>
        <BankTransferCard
          accounts={stats.accounts}
          bankCoins={bankCoins}
          compact
        />
      </section>
    )}
    <div className="games-filter-bar" role="group" aria-label={locale === 'en' ? 'Filter games by volatility' : 'Фильтр игр по волатильности'}>
      <span className="muted games-filter-label">{locale === 'en' ? 'Volatility:' : 'Волатильность:'}</span>
      {filterOptions.map((opt) => (
        <button
          key={opt.id}
          type="button"
          className={`stats-filter-pill${volatilityFilter === opt.id ? ' is-active' : ''}`}
          aria-pressed={volatilityFilter === opt.id}
          onClick={() => setVolatilityFilter(opt.id)}
        >
          {opt.label}
        </button>
      ))}
    </div>
    <div className="games-catalog-grid">
      {visibleGames.map((item) => (
        <article className="game-card-aero" data-volatility={item.volatility} key={item.id}>
          <div className="game-card-top">
            <div className="game-card-icon-wrap">
              <img src={item.icon} alt="" draggable={false} />
            </div>
            <span className={`game-risk-badge is-${item.volatility}`}>
              {volatilityLabel(item.volatility)}
            </span>
          </div>
          <div className="game-card-body">
            <h2>{item.title}</h2>
            <p className="game-card-desc">{item.desc}</p>
          </div>
          <div className="game-card-footer">
            <span className="game-card-tag">{item.tag}</span>
            <button type="button" className="btn btn-primary" onClick={() => setGame(item.id)}>
              {item.playLabel}
            </button>
          </div>
        </article>
      ))}
    </div>
    <p className="game-rules">{t('games.hubRules')}</p>
  </div>
}
