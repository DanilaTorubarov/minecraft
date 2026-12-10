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

  if (!ready) return <p className="loading">{t('games.loading')}</p>
  if (!user) return <><div className="page-head"><h1>{t('games.title')}</h1><p className="page-sub">{t('games.guestSub')}</p></div><div className="note"><p>{t('games.guestPrompt')}</p><button className="btn btn-primary" onClick={onGoToAccount}>{t('games.signInBtn')}</button></div></>
  if (!stats) return loadError ? <div className="note" data-tone="error" role="alert"><p>{loadError}</p><button className="btn" onClick={retry}>{t('games.retryPlayers')}</button></div> : <p className="loading">{t('games.loadingPlayers')}</p>
  if (!payer) return <><div className="page-head"><h1>{t('games.title')}</h1></div><div className="note"><p>{t('games.linkPrompt')}</p><button className="btn btn-primary" onClick={onGoToAccount}>{t('games.linkBtn')}</button></div></>
  if (!rules) return rulesError ? <div className="note" data-tone="error" role="alert"><p>{rulesError}</p><button className="btn" onClick={retryRules}>{t('games.retryRules')}</button></div> : <p className="loading">{t('games.loadingRules')}</p>

  const accounts: Payer[] = stats.accounts.map(({ uuid, username, coins }) => ({ uuid, username, coins }))
  const bankCoins = stats.bank_coins ?? user.bank_coins ?? 0
  const props = { payer, accounts, onChoosePayer: choose, rules, onBack: () => setGame(null), bankCoins }
  const rulesNotice = rulesError ? <div className="note" data-tone="error" role="alert"><p>{t('games.rulesRefreshNotice')}</p><button className="btn" onClick={retryRules}>{t('games.retryRules')}</button></div> : null

  if (game === 'chest') return <>{rulesNotice}<LuckyChestGame key={user.id} {...props} userId={user.id} /></>
  if (game === 'mines') return <>{rulesNotice}<MinesweeperGame key={user.id} {...props} /></>
  if (game === 'minefall') return <>{rulesNotice}<MinefallGame key={user.id} {...props} /></>

  const bankCoinWord = plural(locale, bankCoins, {
    one: locale === 'en' ? 'coin' : 'монета',
    few: 'монеты',
    many: 'монет',
    other: locale === 'en' ? 'coins' : 'монет',
  })

  return <div className="minigame-workspace">
    <div className="page-head"><h1>{t('games.title')}</h1><p className="page-sub">{t('games.hubSub')}</p></div>
    {rulesNotice}
    <div className="game-toolbar">
      <div className="chest-balance-pill casino-payer-pill" title={t('games.bankPillTitle')}>
        <span className="bank-pill-label">{t('games.bankPillLabel')}</span>
        <span className="chest-balance-num">{formatCoins(bankCoins, locale)}</span>
        <span className="chest-balance-label">{bankCoinWord}</span>
      </div>
      <PayerSelect payer={payer} accounts={accounts} onChoose={choose} />
    </div>
    <div className="game-library">
      <section className="game-library-entry"><img src={chestIcon} alt="" /><div><h2>{t('games.chest.title')}</h2><p>{t('games.chest.cardDesc')}</p><p className="muted">{t('games.chest.rtpLine', { rtp: formatReturn(rules.chest.rtp_x10000) })}</p><button className="btn btn-primary" onClick={() => setGame('chest')}>{t('games.chest.playBtn')}</button></div></section>
      <section className="game-library-entry"><img src={minesIcon} alt="" /><div><h2>{t('games.mines.title')}</h2><p>{t('games.mines.cardDesc')}</p><p className="muted">{t('games.mines.metaLine', { min: rules.mines.min_safe })}</p><button className="btn btn-primary" onClick={() => setGame('mines')}>{t('games.mines.playBtn')}</button></div></section>
      <section className="game-library-entry"><img src={minefallIcon} alt="" className="pixelated" /><div><h2>{t('games.minefall.title')}</h2><p>{t('games.minefall.cardDesc')}</p><p className="muted">{t('games.minefall.metaLine', { rtp: formatReturn(rules.minefall?.rtp_x10000 ?? 9400) })}</p><button className="btn btn-primary" onClick={() => setGame('minefall')}>{t('games.minefall.playBtn')}</button></div></section>
    </div>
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
    <p className="game-rules">{t('games.hubRules')}</p>
  </div>
}
