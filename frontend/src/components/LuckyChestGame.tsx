import { useEffect, useRef, useState } from 'react'
import diamond from '../assets/items/diamond.png'
import heart from '../assets/items/heart_of_the_sea.png'
import trident from '../assets/items/trident.png'
import shell from '../assets/items/nautilus_shell.png'
import crystals from '../assets/items/prismarine_crystals.png'
import shard from '../assets/items/prismarine_shard.png'
import pufferfish from '../assets/items/pufferfish.png'
import fish from '../assets/items/tropical_fish.png'
import icon from '../assets/icons/game-lucky-chest.png'
import PayerSelect from './PayerSelect'
import { displayPlayerName } from '../lib/playerName'
import GameBetControls from './GameBetControls'
import { ApiError, spinChest } from '../lib/api'
import { readChestRequest, writeChestRequest, type ChestRequest } from '../lib/chestRetry'
import { plural } from '../lib/i18n'
import { invalidateServerData } from '../lib/serverData'
import { demoSpinLuckyChest } from '../lib/demoMinigames'
import { useI18n } from '../lib/useI18n'
import { useStakedBalance } from '../lib/useMinigames'
import { playSound } from '../lib/sounds'
import { clampBet, formatCoins, formatCoinsLabel, formatMultiplier, formatReturn, minigameFailure, newClientId, wait,
  type ChestSpin, type MinigameRules, type Payer } from '../lib/minigames'

const ITEMS: Record<string, string> = { diamond, heart_of_the_sea: heart, trident, nautilus_shell: shell,
  prismarine_crystals: crystals, prismarine_shard: shard, pufferfish, tropical_fish: fish }

/** The moving strip contains whole bubbles. Its last bubble is the server's result. */
function BubbleReel({ symbol, phase, index }: { symbol: string; phase: 'idle' | 'spinning' | 'settling'; index: number }) {
  const { t } = useI18n()
  const track = useRef<HTMLDivElement>(null)
  const motion = useRef<Animation | null>(null)
  const sequence = [...Object.keys(ITEMS), ...Object.keys(ITEMS), ...Object.keys(ITEMS), symbol]
  useEffect(() => {
    const element = track.current
    if (!element) return
    const step = element.firstElementChild?.getBoundingClientRect().height ?? 100
    const from = getComputedStyle(element).transform
    motion.current?.cancel()
    const end = `translateY(${-24 * step}px)`
    if (phase === 'idle' || matchMedia('(prefers-reduced-motion: reduce)').matches) {
      element.style.transform = end
      return
    }
    const animation = phase === 'spinning'
      ? element.animate([{ transform: 'translateY(0)' }, { transform: `translateY(${-8 * step}px)` }], { duration: 650, iterations: 12, fill: 'forwards' })
      : element.animate([{ transform: from === 'none' ? 'translateY(0)' : from }, { transform: end }], { duration: 1050 + index * 240, easing: 'cubic-bezier(.12,.65,.2,1)', fill: 'forwards' })
    motion.current = animation
    if (document.hidden || element.closest('[hidden]')) animation.pause()
  }, [phase, symbol, index])
  useEffect(() => {
    const observer = new ResizeObserver(() => {
      if (phase === 'idle' && track.current) {
        const step = track.current.firstElementChild?.getBoundingClientRect().height ?? 100
        track.current.style.transform = `translateY(${-24 * step}px)`
      }
    })
    if (track.current?.parentElement) observer.observe(track.current.parentElement)
    return () => observer.disconnect()
  }, [phase])
  useEffect(() => {
    const visibility = () => {
      if (document.hidden || track.current?.closest('[hidden]')) motion.current?.pause()
      else if (motion.current?.playState === 'paused') motion.current.play()
    }
    const window = track.current?.closest('.desktop-window')
    const observer = new MutationObserver(visibility)
    if (window) observer.observe(window, { attributes: true, attributeFilter: ['hidden'] })
    const preference = matchMedia('(prefers-reduced-motion: reduce)')
    const reduce = () => {
      if (preference.matches && track.current) {
        motion.current?.cancel()
        const step = track.current.firstElementChild?.getBoundingClientRect().height ?? 100
        track.current.style.transform = `translateY(${-24 * step}px)`
      }
    }
    preference.addEventListener('change', reduce)
    document.addEventListener('visibilitychange', visibility)
    return () => { observer.disconnect(); preference.removeEventListener('change', reduce); document.removeEventListener('visibilitychange', visibility); motion.current?.cancel() }
  }, [])
  return <div className="slot-reel" role="img" aria-label={phase === 'spinning' ? t('games.chest.reelSpinningAria', { index: index + 1 }) : t('games.chest.reelLabelAria', { index: index + 1, label: t(`games.chest.sym.${symbol}`) })}>
    <div className="slot-track" ref={track} aria-hidden="true">
      {sequence.map((item, position) => <div className="slot-row" key={position}>
        <div className="inv-bubble slot-bubble"><img src={ITEMS[item]} alt="" draggable={false} /></div>
      </div>)}
    </div>
  </div>
}

function tabStorage(): Storage | null { try { return sessionStorage } catch { return null } }

export default function LuckyChestGame({ onBack, payer, accounts, onChoosePayer, rules, userId, bankCoins, demo = false, onDemoBalanceChange }: {
  onBack: () => void; payer: Payer; accounts: Payer[]; onChoosePayer: (uuid: string) => void; rules: MinigameRules; userId: number; bankCoins: number; demo?: boolean; onDemoBalanceChange?: (next: number) => void
}) {
  const { locale, t } = useI18n()
  const requestKey = `minecraft-chest-pending:${userId}`
  const [pending, setPending] = useState<ChestRequest | null>(() => (demo ? null : readChestRequest(tabStorage(), requestKey)))
  const [bet, setBet] = useState(() => clampBet(50, rules.min_bet, rules.max_bet, bankCoins))
  const [phase, setPhase] = useState<'idle' | 'spinning' | 'settling'>('idle')
  const [error, setError] = useState('')
  const [result, setResult] = useState<(ChestSpin & { payerName: string }) | null>(null)
  const [history, setHistory] = useState<ChestSpin[]>([])
  const [symbols, setSymbols] = useState(['diamond', 'heart_of_the_sea', 'trident'])
  const [lines, setLines] = useState<string[][]>([
    ['nautilus_shell', 'prismarine_crystals', 'pufferfish'],
    ['diamond', 'heart_of_the_sea', 'trident'],
    ['tropical_fish', 'prismarine_shard', 'nautilus_shell'],
  ])
  const [showTable, setShowTable] = useState(false)
  const mounted = useRef(false)
  const sending = useRef(false)
  const selectedPayer = pending ? accounts.find((account) => account.uuid === pending.uuid) ?? payer : payer
  const { balance, applySettled } = useStakedBalance('bank', bankCoins)
  const busy = phase !== 'idle'
  const validBet = Number.isSafeInteger(bet) && bet >= rules.min_bet && (rules.max_bet === null || bet <= rules.max_bet) && bet <= balance
  useEffect(() => { mounted.current = true; return () => { mounted.current = false } }, [])

  const spin = async () => {
    if (sending.current || busy || (!pending && !validBet)) return
    sending.current = true
    const request = pending ?? { uuid: payer.uuid, bet, economy_level: rules.economy.level, client_id: newClientId() }
    setPending(request)
    if (!demo) writeChestRequest(tabStorage(), requestKey, request)
    setError(''); setResult(null); setPhase('spinning')
    try {
      const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches
      // Fast replies still get a full bubble cycle before the reels decelerate.
      const [next] = await Promise.all([
        demo ? Promise.resolve(demoSpinLuckyChest(rules, request.bet, balance)) : spinChest(request),
        wait(reduced ? 0 : 650),
      ])
      // Resolve storage even if the window was unmounted while awaiting HTTP.
      if (!demo) {
        writeChestRequest(tabStorage(), requestKey, null)
        invalidateServerData('stats')
      }
      if (!mounted.current) return
      setPending(null)
      const paidAccount = accounts.find((account) => account.uuid === request.uuid)
      if (!demo && paidAccount) { onChoosePayer(request.uuid) }
      if (demo) {
        onDemoBalanceChange?.(next.balance)
      } else {
        applySettled(next.balance, 'bank', bankCoins)
      }
      setSymbols(next.reels)
      if (next.lines && next.lines.length === 3) {
        setLines(next.lines)
      } else {
        setLines([lines[0], next.reels, lines[2]])
      }
      setPhase('settling')
      if (!reduced) await wait(1600)
      if (!mounted.current) return
      setResult({ ...next, payerName: demo ? t('games.demo.balanceLabel') : paidAccount?.username ?? 'Web Bank' }); setHistory((old) => [next, ...old.slice(0, 4)])
      playSound(next.payout > 0 ? 'done' : 'click')
    } catch (failure) {
      if (!mounted.current) return
      const status = failure instanceof ApiError ? failure.status : 0
      // Only a definitive validation/balance refusal permits a fresh stake.
      if (demo || status === 400 || status === 409 || status === 412) {
        setPending(null); if (!demo) writeChestRequest(tabStorage(), requestKey, null)
      }
      if (status === 412) window.dispatchEvent(new Event('economy-policy-changed'))
      setError(minigameFailure(status, locale).message)
      if (!demo) invalidateServerData('stats')
    } finally {
      sending.current = false
      if (mounted.current) setPhase('idle')
    }
  }

  const bankCoinWord = plural(locale, balance, {
    one: locale === 'en' ? 'coin' : 'монета',
    few: 'монеты',
    many: 'монет',
    other: locale === 'en' ? 'coins' : 'монет',
  })

  return <div className="minigame-workspace">
    <div className="game-toolbar">
      <button className="btn btn-quiet" onClick={onBack} disabled={busy}>{t('games.allGamesBtn')}</button>
      <div className="chest-balance-pill casino-payer-pill" title={t('games.bankPillTitle')}>
        <span className="bank-pill-label">{locale === 'en' ? 'Stake from Web Bank:' : 'Ставка с Web Bank:'}</span>
        <span className="chest-balance-num">{formatCoins(balance, locale)}</span>
        <span className="chest-balance-label">{bankCoinWord}</span>
      </div>
      <div style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
        <span className="muted" style={{ fontSize: 12 }}>{locale === 'en' ? 'Pocket:' : 'Карман:'}</span>
        {pending && !accounts.some((account) => account.uuid === pending.uuid) ? <span>{t('games.chest.recoverUnlinked')}</span> : <PayerSelect payer={selectedPayer} accounts={accounts} onChoose={onChoosePayer} disabled={busy || pending !== null} />}
      </div>
      <button className="btn btn-quiet" aria-expanded={showTable} onClick={() => setShowTable(!showTable)}>{t('games.chest.paytableBtn')}</button>
    </div>
    <div className="page-head game-heading"><img src={icon} alt="" /><div><h1>{t('games.chest.title')}</h1><p className="page-sub">{locale === 'en' ? '3×3 ocean slot · 3 horizontal paylines. Medium volatility.' : 'Слот 3×3 · 3 линии выплат. Средняя волатильность.'}</p></div></div>
    {error && <p className="note" data-tone="error" role="alert">{error}</p>}
    {pending && !busy && <p className="note">{t('games.chest.unresolvedNote', { player: displayPlayerName(accounts.find((account) => account.uuid === pending.uuid)?.username) || t('games.chest.prevPlayerFallback') })}</p>}
    <div className="game-layout">
      <section className="slot-machine" aria-label={t('games.chest.reelsAria')}>
        {phase === 'idle' ? (
          <div className="slot-grid-3x3" aria-label={t('games.chest.reelsAria')}>
            {lines.map((row, rowIdx) => {
              const lineMult = result?.line_multipliers_x100?.[rowIdx] ?? 0
              const isWin = lineMult > 0
              return (
                <div className={`slot-payline-row${isWin ? ' is-win' : ''}`} key={rowIdx}>
                  <span className="slot-payline-num">#{rowIdx + 1}</span>
                  <div className="slot-payline-cells">
                    {row.map((sym, colIdx) => (
                      <div className="inv-bubble slot-bubble slot-bubble-sm" key={colIdx} title={t(`games.chest.sym.${sym}`)}>
                        <img src={ITEMS[sym]} alt="" draggable={false} />
                      </div>
                    ))}
                  </div>
                  <span className="slot-payline-mult">{isWin ? formatMultiplier(lineMult) : '—'}</span>
                </div>
              )
            })}
          </div>
        ) : (
          <div className="slot-reels" aria-busy={busy}>
            {symbols.map((symbol, index) => <BubbleReel key={index} symbol={symbol} index={index} phase={phase} />)}
          </div>
        )}
        <div className="game-result" role="status">
          {busy ? <p>{phase === 'spinning' ? t('games.chest.openingStatus') : t('games.chest.findingStatus')}</p>
            : result ? <><strong>{result.payout > 0 ? t('games.chest.winTitle') : t('games.chest.lossTitle')}</strong><p>{result.payout > 0 ? t('games.chest.winDesc', { payout: formatCoinsLabel(result.payout, locale), mult: formatMultiplier(result.multiplier_x100) }) : t('games.chest.lossDesc', { bet: formatCoinsLabel(result.bet, locale) })}</p></>
              : <p>{locale === 'en' ? 'Match a pair or three of a kind on any of the 3 paylines.' : 'Соберите пару или тройку на любой из 3 линий выплат.'}</p>}
        </div>
        <button className="btn btn-primary game-primary" disabled={busy || (!pending && !validBet)} onClick={() => { void spin() }}>
          {busy ? t('games.chest.openingBtn') : pending ? t('games.chest.recoverBtn') : t('games.chest.openBtn', { bet: formatCoinsLabel(bet, locale) })}
        </button>
      </section>
      <div className="game-options">
        <GameBetControls id="chest-stake" bet={bet} balance={balance} rules={rules} disabled={busy || pending !== null} onChange={setBet} />
        <p className="game-rules">{t('games.chest.rtpRules', { rtp: formatReturn(rules.chest.rtp_x10000) })}</p>
        <div className="slot-mini-paytable">
          <div className="slot-mini-head">
            <strong>{t('games.chest.paytableTitle')}</strong>
            <button type="button" className="btn btn-quiet btn-sm" onClick={() => setShowTable(!showTable)}>
              {showTable ? (locale === 'en' ? 'Hide full' : 'Скрыть') : (locale === 'en' ? 'All payouts' : 'Все выплаты')}
            </button>
          </div>
          <ul className="slot-mini-list">
            {rules.chest.symbols.slice(0, 4).map((item) => (
              <li key={item.id}>
                <span className="slot-mini-sym"><img src={ITEMS[item.id]} alt="" />{t(`games.chest.sym.${item.id}`)}</span>
                <span className="slot-mini-mult">{formatMultiplier(item.pair_x100)} / <strong>{formatMultiplier(item.triple_x100)}</strong></span>
              </li>
            ))}
          </ul>
        </div>
        {history.length > 0 && (
          <div className="slot-mini-paytable">
            <div className="slot-mini-head">
              <strong>{t('games.chest.recentSpins')}</strong>
            </div>
            <ul className="slot-mini-list">
              {history.slice(0, 4).map((entry) => (
                <li key={entry.round_id}>
                  <span className="muted" style={{ fontSize: 12 }}>{formatCoinsLabel(entry.bet, locale)}</span>
                  <strong style={{ color: entry.payout > 0 ? '#16a34a' : 'var(--muted)' }}>
                    {entry.payout > 0 ? `+${formatCoinsLabel(entry.payout, locale)}` : '—'}
                  </strong>
                </li>
              ))}
            </ul>
          </div>
        )}
      </div>
    </div>
    {showTable && <section className="game-paytable"><h2>{t('games.chest.paytableTitle')}</h2><p className="page-sub">{t('games.chest.paytableSub')}</p>
      <table><thead><tr><th>{t('games.chest.colTreasure')}</th><th>{t('games.chest.colThree')}</th><th>{t('games.chest.colPair')}</th></tr></thead><tbody>
        {rules.chest.symbols.map((item) => <tr key={item.id}><th><img src={ITEMS[item.id]} alt="" />{t(`games.chest.sym.${item.id}`)}</th><td>{formatMultiplier(item.triple_x100)}</td><td>{formatMultiplier(item.pair_x100)}</td></tr>)}
        <tr><th>{t('games.chest.oneDiamond')}</th><td colSpan={2}>{formatMultiplier(rules.chest.single_diamond_x100)}</td></tr>
      </tbody></table>
    </section>}
  </div>
}
