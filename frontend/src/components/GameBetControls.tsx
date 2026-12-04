import { clampBet, type MinigameRules } from '../lib/minigames'

export default function GameBetControls({ id, bet, balance, rules, disabled, onChange }: {
  id: string; bet: number; balance: number; rules: MinigameRules; disabled: boolean; onChange: (bet: number) => void
}) {
  const maxBet = rules.max_bet
  const overMax = maxBet !== null && bet > maxBet
  const set = (value: number) => onChange(clampBet(value, rules.min_bet, maxBet, balance))
  return <fieldset className="game-stake" disabled={disabled}>
    <div className="field"><label htmlFor={id}>Stake <span className="muted">(coins)</span></label>
    <input id={id} type="number" min={rules.min_bet} max={maxBet ?? undefined} step="1" value={bet} aria-invalid={bet < rules.min_bet || overMax || bet > balance} aria-describedby={`${id}-hint`}
      onChange={(event) => onChange(Number.isFinite(event.target.valueAsNumber) ? Math.max(0, Math.floor(event.target.valueAsNumber)) : 0)} /></div>
    <div className="game-stake-presets" aria-label="Quick stakes">
      {[10, 50, 100, 250, 500].filter((value) => value >= rules.min_bet && (maxBet === null || value <= maxBet)).map((value) =>
        <button className="btn btn-quiet" type="button" key={value} disabled={value > balance} aria-pressed={bet === value} onClick={() => onChange(value)}>{value}</button>)}
      <button className="btn btn-quiet" type="button" onClick={() => set(bet / 2)} disabled={bet <= rules.min_bet}>Half</button>
      <button className="btn btn-quiet" type="button" onClick={() => set(bet * 2)} disabled={bet * 2 > balance || (maxBet !== null && bet * 2 > maxBet)}>Double</button>
      <button className="btn btn-quiet" type="button" onClick={() => set(balance)} disabled={balance < rules.min_bet}>Max</button>
    </div>
    <small id={`${id}-hint`} className="muted">{bet < rules.min_bet ? `Minimum stake: ${rules.min_bet} coins.` : overMax ? `Maximum stake: ${maxBet.toLocaleString()} coins.` : bet > balance ? 'Not enough Web Bank coins. Deposit coins from your player pocket.' : maxBet === null ? `Minimum ${rules.min_bet.toLocaleString()} coins, no maximum limit. Staked from your Web Bank.` : `${rules.min_bet.toLocaleString()}–${maxBet.toLocaleString()} coins per round. Staked from your Web Bank.`}</small>
  </fieldset>
}
