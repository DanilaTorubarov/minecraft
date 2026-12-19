import { useState } from 'react'
import chestIcon from '../assets/icons/game-lucky-chest.png'
import minesIcon from '../assets/icons/game-minesweeper.png'
import minefallIcon from '../assets/icons/game-minefall.png'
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
import { formatCoins, formatReturn, type Payer } from '../lib/minigames'

export default function MinigamesPage({ onGoToAccount }: { onGoToAccount?: () => void }) {
  const { user, ready } = useAuth()
  const { locale, t } = useI18n()
  const { stats, loadError, retry } = useStatistics(user?.id)
  const { rules, error: rulesError, retry: retryRules } = useMinigameRules()
  const { payer, choose } = usePayer(stats?.accounts ?? [])
  const [game, setGame] = useState<'chest' | 'mines' | 'minefall' | null>(null)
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
    <div className="note" data-tone="info" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10, flexWrap: 'wrap', marginBottom: 12 }}>
      <span><strong>{t('games.demo.badge')}</strong> · {t('games.demo.banner')}</span>
      <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
        <button type="button" className="btn btn-secondary btn-sm" onClick={() => setDemoBalance(DEMO_INITIAL_BALANCE)}>
          {t('games.demo.resetBtn')}
        </button>
        {canPlayReal ? (
          <button type="button" className="btn btn-primary btn-sm" onClick={() => { setDemoPreferred(false); setGame(null) }}>
            {t('games.demo.switchToReal')}
          </button>
        ) : onGoToAccount ? (
          <button type="button" className="btn btn-primary btn-sm" onClick={onGoToAccount}>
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

  return <div className="minigame-workspace">
    <div className="page-head"><h1>{t('games.title')}</h1><p className="page-sub">{t('games.hubSub')}</p></div>
    {rulesNotice}
    {demoBanner}
    {user && !stats && loadError && (
      <div className="note" data-tone="error" role="alert"><p>{loadError}</p><button className="btn" onClick={retry}>{t('games.retryPlayers')}</button></div>
    )}
    <div className="game-toolbar">
      <div className="chest-balance-pill casino-payer-pill" title={isDemo ? t('games.demo.balanceLabel') : t('games.bankPillTitle')}>
        <span className="bank-pill-label">{isDemo ? t('games.demo.balanceLabel') : t('games.bankPillLabel')}</span>
        <span className="chest-balance-num">{formatCoins(bankCoins, locale)}</span>
        <span className="chest-balance-label">{bankCoinWord}</span>
      </div>
      {!isDemo && <PayerSelect payer={activePayer} accounts={accounts} onChoose={choose} />}
      {canPlayReal && !isDemo && (
        <button type="button" className="btn btn-secondary btn-sm" onClick={() => setDemoPreferred(true)}>
          {t('games.demo.switchToDemo')}
        </button>
      )}
    </div>
    <div className="game-library">
      <section className="game-library-entry"><img src={chestIcon} alt="" /><div><h2>{t('games.chest.title')}</h2><p>{t('games.chest.cardDesc')}</p><p className="muted">{t('games.chest.rtpLine', { rtp: formatReturn(rules.chest.rtp_x10000) })}</p><button className="btn btn-primary" onClick={() => setGame('chest')}>{t('games.chest.playBtn')}</button></div></section>
      <section className="game-library-entry"><img src={minesIcon} alt="" /><div><h2>{t('games.mines.title')}</h2><p>{t('games.mines.cardDesc')}</p><p className="muted">{t('games.mines.metaLine', { min: rules.mines.min_safe })}</p><button className="btn btn-primary" onClick={() => setGame('mines')}>{t('games.mines.playBtn')}</button></div></section>
      <section className="game-library-entry"><img src={minefallIcon} alt="" className="pixelated" /><div><h2>{t('games.minefall.title')}</h2><p>{t('games.minefall.cardDesc')}</p><p className="muted">{t('games.minefall.metaLine', { rtp: formatReturn(rules.minefall?.rtp_x10000 ?? 9400) })}</p><button className="btn btn-primary" onClick={() => setGame('minefall')}>{t('games.minefall.playBtn')}</button></div></section>
    </div>
    {!isDemo && stats && (
      <section className="section" style={{ marginTop: '24px' }}>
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
    <p className="game-rules">{t('games.hubRules')}</p>
  </div>
}
