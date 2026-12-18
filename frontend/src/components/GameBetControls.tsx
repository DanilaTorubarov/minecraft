import { clampBet, formatCoinsLabel, type MinigameRules } from '../lib/minigames'
import { useI18n } from '../lib/useI18n'

export default function GameBetControls({ id, bet, balance, rules, disabled, onChange }: {
  id: string; bet: number; balance: number; rules: MinigameRules; disabled: boolean; onChange: (bet: number) => void
}) {
  const { locale, t } = useI18n()
  const maxBet = rules.max_bet
  const overMax = maxBet !== null && bet > maxBet
  const set = (value: number) => onChange(clampBet(value, rules.min_bet, maxBet, balance))
  return <fieldset className="game-stake" disabled={disabled}>
    <div className="field"><label htmlFor={id}>{t('games.bet.label')} <span className="muted">{t('games.bet.unitParen')}</span></label>
    <input id={id} type="text" inputMode="numeric" pattern="[0-9]*" placeholder="0" value={bet > 0 ? String(bet) : ''} aria-invalid={bet < rules.min_bet || overMax || bet > balance} aria-describedby={`${id}-hint`}
      onChange={(event) => {
        const digits = event.target.value.replace(/\D+/g, '').replace(/^0+/, '')
        onChange(digits === '' ? 0 : Math.max(0, Number.parseInt(digits, 10)))
      }} /></div>
    <div className="game-stake-presets" aria-label={t('games.bet.presetsAria')}>
      {[10, 50, 100, 250, 500].filter((value) => value >= rules.min_bet && (maxBet === null || value <= maxBet)).map((value) =>
        <button className="btn btn-quiet" type="button" key={value} disabled={value > balance} aria-pressed={bet === value} onClick={() => onChange(value)}>{value}</button>)}
      <button className="btn btn-quiet" type="button" onClick={() => set(bet / 2)} disabled={bet <= rules.min_bet}>{t('games.bet.half')}</button>
      <button className="btn btn-quiet" type="button" onClick={() => set(bet * 2)} disabled={bet * 2 > balance || (maxBet !== null && bet * 2 > maxBet)}>{t('games.bet.double')}</button>
      <button className="btn btn-quiet" type="button" onClick={() => set(balance)} disabled={balance < rules.min_bet}>{t('games.bet.max')}</button>
    </div>
    <small id={`${id}-hint`} className="muted">
      {bet < rules.min_bet
        ? t('games.bet.hintMin', { min: formatCoinsLabel(rules.min_bet, locale) })
        : overMax
          ? t('games.bet.hintMax', { max: formatCoinsLabel(maxBet, locale) })
          : bet > balance
            ? t('games.bet.hintInsufficient')
            : maxBet === null
              ? t('games.bet.hintUnlimited', { min: formatCoinsLabel(rules.min_bet, locale) })
              : t('games.bet.hintRange', { min: formatCoinsLabel(rules.min_bet, locale), max: formatCoinsLabel(maxBet, locale) })}
    </small>
  </fieldset>
}
