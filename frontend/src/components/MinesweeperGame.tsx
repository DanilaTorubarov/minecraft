import { useEffect, useRef, useState } from 'react'
import tnt from '../assets/items/tnt.png'
import iron from '../assets/items/iron_ingot.png'
import gold from '../assets/items/gold_ingot.png'
import diamond from '../assets/items/diamond.png'
import icon from '../assets/icons/game-minesweeper.png'
import PayerSelect from './PayerSelect'
import GameBetControls from './GameBetControls'
import { ApiError, cashOutMines, getMinigameState, revealMines, startMines } from '../lib/api'
import { plural } from '../lib/i18n'
import { invalidateServerData } from '../lib/serverData'
import { demoCashOutMines, demoRevealMines, demoStartMines, type DemoMinesState } from '../lib/demoMinigames'
import { useI18n } from '../lib/useI18n'
import { useStakedBalance } from '../lib/useMinigames'
import { playSound } from '../lib/sounds'
import { clampBet, formatBoost, formatCoins, formatCoinsLabel, formatMultiplier, formatReturn, minigameFailure,
  revealedCells, safeCellsOpened, type MinigameRules, type MinesRound, type OreContent, type Payer } from '../lib/minigames'

const ITEMS: Record<OreContent, string> = { tnt, iron, gold, diamond }

export default function MinesweeperGame({ onBack, payer, accounts, onChoosePayer, rules, bankCoins, demo = false, onDemoBalanceChange }: {
  onBack: () => void; payer: Payer; accounts: Payer[]; onChoosePayer: (uuid: string) => void; rules: MinigameRules; bankCoins: number; demo?: boolean; onDemoBalanceChange?: (next: number) => void
}) {
  const { locale, t } = useI18n()
  const [round, setRound] = useState<MinesRound | null>(null)
  const demoStateRef = useRef<DemoMinesState | null>(null)
  const [bet, setBet] = useState(() => clampBet(50, rules.min_bet, rules.max_bet, bankCoins))
  const [mines, setMines] = useState(rules.mines.presets[0].mines)
  const [loading, setLoading] = useState(!demo)
  const [restoreError, setRestoreError] = useState('')
  const [attempt, setAttempt] = useState(0)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [showTable, setShowTable] = useState(false)
  const [history, setHistory] = useState<MinesRound[]>([])
  const sending = useRef(false)
  const playing = round?.status === 'active'
  const roundAccount = accounts.find((account) => account.uuid === round?.payer_uuid)
  const wallet = playing && round ? roundAccount ?? { uuid: round.payer_uuid, username: t('games.mines.unlinkedPlayer'), coins: round.balance } : payer
  const { balance, applySettled } = useStakedBalance('bank', bankCoins)
  const cells = round ? revealedCells(round) : new Map<number, OreContent>()
  const opened = round ? safeCellsOpened(round) : 0
  const preset = rules.mines.presets.find((value) => value.mines === mines) ?? rules.mines.presets[0]
  const validBet = Number.isSafeInteger(bet) && bet >= rules.min_bet && (rules.max_bet === null || bet <= rules.max_bet) && bet <= balance

  useEffect(() => {
    if (demo) return
    let active = true
    getMinigameState().then((found) => {
      if (!active) return
      if (found) { setRound(found); setBet(found.bet); setMines(found.mines) }
      setRestoreError('')
    }).catch((failure: unknown) => {
      if (active) setRestoreError(minigameFailure(failure instanceof ApiError ? failure.status : 0, locale).message)
    }).finally(() => { if (active) setLoading(false) })
    return () => { active = false }
  }, [attempt, demo, locale])

  const act = async (action: () => Promise<MinesRound>) => {
    if (sending.current) return
    sending.current = true; setBusy(true); setError('')
    try {
      const next = await action()
      setRound(next); setBet(next.bet); setMines(next.mines)
      if (demo) {
        onDemoBalanceChange?.(next.balance)
      } else {
        applySettled(next.balance, 'bank', bankCoins)
        if (accounts.some((account) => account.uuid === next.payer_uuid)) onChoosePayer(next.payer_uuid)
        invalidateServerData('stats')
      }
      if (next.status === 'settled') {
        setHistory((old) => [next, ...old.filter((entry) => entry.round_id !== next.round_id)].slice(0, 5))
        playSound(next.payout > 0 ? 'done' : 'close')
      } else playSound('click')
    } catch (failure) {
      if (failure instanceof ApiError && failure.status === 412) window.dispatchEvent(new Event('economy-policy-changed'))
      setError(minigameFailure(failure instanceof ApiError ? failure.status : 0, locale).message)
      if (!demo) invalidateServerData('stats')
    } finally { sending.current = false; setBusy(false) }
  }

  const boost = (ore: Exclude<OreContent, 'tnt'>) => preset[`boost_${ore}`]
  const focusCell = (index: number, key: string, container: HTMLElement) => {
    const offset = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -5, ArrowDown: 5 }[key]
    if (offset === undefined) return false
    const target = Math.max(0, Math.min(rules.mines.cells - 1, index + offset))
    container.querySelector<HTMLButtonElement>(`[data-cell="${target}"]`)?.focus()
    return true
  }

  if (loading) return <p className="loading">{t('games.mines.checkingRound')}</p>
  if (restoreError) return <div className="note" data-tone="error" role="alert"><p>{restoreError}</p><p>{t('games.mines.recoverBefore')}</p><button className="btn" onClick={() => { setLoading(true); setAttempt((value) => value + 1) }}>{t('games.mines.retryRecovery')}</button><button className="btn btn-quiet" onClick={onBack}>{t('games.allGamesBtn')}</button></div>

  const shownBalance = playing && round ? round.balance : balance
  const shownCoinWord = plural(locale, shownBalance, {
    one: locale === 'en' ? 'coin' : 'монета',
    few: 'монеты',
    many: 'монет',
    other: locale === 'en' ? 'coins' : 'монет',
  })

  return <div className="minigame-workspace mines-workspace">
    <div className="game-toolbar">
      <button className="btn btn-quiet" onClick={onBack} disabled={busy}>{t('games.allGamesBtn')}</button>
      <div className="chest-balance-pill casino-payer-pill" title={t('games.bankPillTitle')}>
        <span className="bank-pill-label">{t('games.bankPillLabel')}</span>
        <span className="chest-balance-num">{formatCoins(shownBalance, locale)}</span>
        <span className="chest-balance-label">{shownCoinWord}</span>
      </div>
      <PayerSelect payer={wallet} accounts={roundAccount || !playing ? accounts : [wallet, ...accounts]} onChoose={onChoosePayer} disabled={playing || busy} />
      <button className="btn btn-quiet" aria-expanded={showTable} onClick={() => setShowTable(!showTable)}>{t('games.mines.oreRewardsBtn')}</button>
    </div>
    <div className="page-head game-heading"><img src={icon} alt="" /><div><h1>{t('games.mines.title')}</h1><p className="page-sub">{t('games.mines.subtitle')}</p></div></div>
    {error && <p className="note" data-tone="error" role="alert">{t('games.mines.errorSuffix', { error })}</p>}
    <div className="game-layout mines-layout">
      <section className="mine-machine" aria-label={t('games.mines.gameAria')}>
        <div className="mine-scoreboard">
          <div><span>{t('games.mines.tntHeader')}</span><strong>{String(round?.mines ?? mines).padStart(2, '0')}</strong></div>
          <div className="mine-center-status"><strong>{playing ? formatMultiplier(round.multiplier_x100) : round ? round.outcome === 'paid' ? t('games.mines.cleared') : round.outcome === 'expired' ? t('games.mines.expired') : t('games.mines.tntHit') : t('games.mines.ready')}</strong><span>{playing ? t('games.mines.oresFound', { count: opened }) : t('games.mines.gridSize')}</span></div>
          <div><span>{playing ? t('games.mines.cashoutHeader') : t('games.mines.payoutHeader')}</span><strong>{formatCoins(playing ? round.cashout : round?.payout ?? 0, locale)}</strong></div>
        </div>
        {round ? <div className="mine-board" role="group" aria-label={t('games.mines.boardAria')} aria-busy={busy}>
          {Array.from({ length: rules.mines.cells }, (_, index) => {
            const content = cells.get(index)
            const available = playing && !busy && !content
            const name = content === 'tnt' ? t('games.mines.tntHeader') : content ? t(`games.mines.ore.${content}`) : t('games.mines.cellCovered')
            return <button key={index} type="button" data-cell={index} className={`mine-cell ${content ? `revealed ${content}` : 'covered'}`}
              aria-disabled={!available} aria-label={t('games.mines.cellAria', { row: Math.floor(index / 5) + 1, col: index % 5 + 1, name })}
              onKeyDown={(event) => { if (focusCell(index, event.key, event.currentTarget.parentElement!)) event.preventDefault() }}
              onClick={() => { if (available) void act(async () => { if (demo && demoStateRef.current) { const next = demoRevealMines(demoStateRef.current, index, rules); demoStateRef.current = next; return next.round } return revealMines(round.round_id, index) }) }}>
              {content && <><img src={ITEMS[content]} alt="" draggable={false} />{content !== 'tnt' && <span>{formatBoost(boost(content))}</span>}</>}
            </button>
          })}
        </div> : <div className="mine-ready"><img src={icon} alt="" /><h2>{t('games.mines.readyTitle')}</h2><p>{t('games.mines.readySub', { min: rules.mines.min_safe })}</p></div>}
        <div className="game-result" role="status">
          {playing ? <p>{opened < round.min_safe ? t('games.mines.needMoreOre', { count: round.min_safe - opened }) : t('games.mines.canCashOut', { amount: formatCoinsLabel(round.cashout, locale) })}</p>
            : round ? <p>{round.outcome === 'paid' ? t('games.mines.paidDesc', { payout: formatCoinsLabel(round.payout, locale) }) : round.outcome === 'expired' ? t('games.mines.expiredDesc') : t('games.mines.lostDesc', { bet: formatCoinsLabel(round.bet, locale) })}</p>
              : <p>{t('games.mines.idleRule')}</p>}
        </div>
        {playing ? <button className="btn btn-primary game-primary" disabled={busy || opened < round.min_safe} onClick={() => { void act(async () => { if (demo && demoStateRef.current) { const next = demoCashOutMines(demoStateRef.current); demoStateRef.current = next; return next.round } return cashOutMines(round.round_id) }) }}>{busy ? t('games.mines.checkingBtn') : t('games.mines.cashOutBtn', { amount: formatCoinsLabel(round.cashout, locale) })}</button>
          : <button className="btn btn-primary game-primary" disabled={busy || !validBet} onClick={() => { void act(async () => { if (demo) { const next = demoStartMines(rules, bet, mines, balance); demoStateRef.current = next; return next.round } return startMines({ uuid: payer.uuid, bet, mines, economy_level: rules.economy.level }) }) }}>{busy ? t('games.mines.dealingBtn') : round ? t('games.mines.playAgainBtn', { bet: formatCoinsLabel(bet, locale) }) : t('games.mines.startRoundBtn', { bet: formatCoinsLabel(bet, locale) })}</button>}
      </section>
      <div className="game-options">
        <fieldset className="game-difficulty" disabled={playing || busy}><legend>{t('games.mines.difficultyLegend')}</legend><div>{rules.mines.presets.map((value) => <button key={value.mines} className="btn btn-quiet" aria-pressed={mines === value.mines} onClick={() => setMines(value.mines)}>{t(`games.mines.preset.${value.mines}`)}<small>{t('games.mines.presetTnt', { count: value.mines })}</small></button>)}</div></fieldset>
        <GameBetControls id="mines-stake" bet={bet} balance={balance} rules={rules} disabled={playing || busy} onChange={setBet} />
        <p className="game-rules">{t('games.mines.rtpRules', { rtp: formatReturn(playing && round ? round.rtp_x10000 : preset.rtp_x10000) })}</p>
      </div>
    </div>
    {!playing && <p className="game-rules">{t('games.mines.adjustPrefix', { dist: preset.ore_adjustment === 'none' ? t('games.mines.adjustStandard') : t(preset.ore_adjustment === 'iron_to_gold' ? 'games.mines.adjustIronToGold' : 'games.mines.adjustGoldToIron', { chance: formatReturn(preset.ore_adjustment_chance_x10000) }) })}</p>}
    {showTable && <section className="game-paytable"><h2>{t('games.mines.tableTitle', { mines: preset.mines })}</h2><p className="page-sub">{t('games.mines.tableSub', { min: rules.mines.min_safe })}</p><table><thead><tr><th>{t('games.mines.colFind')}</th><th>{t('games.mines.colReward')}</th></tr></thead><tbody>
      {(['iron', 'gold', 'diamond'] as const).map((ore) => <tr key={ore}><th><img src={ITEMS[ore]} alt="" />{t(`games.mines.ore.${ore}`)}</th><td>{formatBoost(boost(ore))}</td></tr>)}
      <tr><th><img src={tnt} alt="" />{t('games.mines.tntHeader')}</th><td>{t('games.mines.tntRowLoss')}</td></tr>
    </tbody></table></section>}
    {history.length > 0 && <section className="game-history"><h2>{t('games.mines.recentRounds')}</h2><ul className="rows">{history.map((entry) => <li className="row" key={entry.round_id}><span>{t('games.mines.stakeSummary', { bet: formatCoins(entry.bet, locale), mines: entry.mines })}</span><strong>{t('games.chest.returned', { payout: formatCoinsLabel(entry.payout, locale) })}</strong></li>)}</ul></section>}
  </div>
}
