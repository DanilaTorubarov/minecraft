import { useState } from 'react'
import { ApiError, depositBank, withdrawBank, sharedMessage, type StatsAccount } from '../lib/api'
import { invalidateServerData } from '../lib/serverData'
import { playSound } from '../lib/sounds'
import { formatCoins } from '../lib/minigames'
import { displayPlayerName } from '../lib/playerName'

interface BankTransferCardProps {
  accounts: StatsAccount[]
  bankCoins: number
  compact?: boolean
}

export default function BankTransferCard({ accounts, bankCoins, compact = false }: BankTransferCardProps) {
  const [mode, setMode] = useState<'deposit' | 'withdraw'>('deposit')
  const [selectedUuid, setSelectedUuid] = useState<string>(() => accounts[0]?.uuid ?? '')
  const [amountStr, setAmountStr] = useState<string>('100')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [success, setSuccess] = useState('')

  const activeAccount = accounts.find((a) => a.uuid === selectedUuid) ?? accounts[0]
  const currentPocket = activeAccount?.coins ?? 0
  const parsedAmount = Math.max(0, parseInt(amountStr || '0', 10))

  const maxAvailable = mode === 'deposit' ? currentPocket : bankCoins
  const canSubmit = !busy && activeAccount && parsedAmount > 0 && parsedAmount <= maxAvailable

  const handleTransfer = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!canSubmit || !activeAccount) return

    setBusy(true)
    setError('')
    setSuccess('')

    try {
      if (mode === 'deposit') {
        const res = await depositBank(activeAccount.uuid, parsedAmount)
        setSuccess(`Deposited ${formatCoins(parsedAmount)} coins to your Web Bank! Pocket: ${formatCoins(res.pocket_coins)}, Bank: ${formatCoins(res.bank_coins)}`)
      } else {
        const res = await withdrawBank(activeAccount.uuid, parsedAmount)
        setSuccess(`Withdrew ${formatCoins(parsedAmount)} coins to ${displayPlayerName(activeAccount.username)}'s pocket! Pocket: ${formatCoins(res.pocket_coins)}, Bank: ${formatCoins(res.bank_coins)}`)
      }
      playSound('done')
      invalidateServerData('stats')
    } catch (err) {
      if (err instanceof ApiError) {
        if (err.status === 409) {
          setError(mode === 'deposit' ? 'Insufficient pocket coins on this player.' : 'Insufficient web bank balance.')
        } else {
          setError(sharedMessage(err.status) ?? 'Transfer failed. Please try again.')
        }
      } else {
        setError('Transfer failed. Please try again.')
      }
    } finally {
      setBusy(false)
    }
  }

  const setQuickAmount = (val: number) => {
    const clamped = Math.min(val, maxAvailable)
    setAmountStr(clamped.toString())
  }

  if (accounts.length === 0) {
    return (
      <div className="aero-card">
        <p className="muted">
          Link a Minecraft account to deposit or withdraw coins between your player pocket and web bank.
        </p>
      </div>
    )
  }

  return (
    <div className={`aero-card bank-transfer-card${compact ? ' bank-transfer-card--compact' : ''}`}>
      <div className="aero-card-head">
        <div>
          <span className="bank-balance-kicker">Web Bank Balance</span>
          <div className="bank-balance-value">
            {formatCoins(bankCoins)} <span className="bank-balance-unit">coins</span>
          </div>
        </div>

        <div className="aero-tabs" role="tablist" aria-label="Bank transfer direction">
          <button
            type="button"
            role="tab"
            aria-selected={mode === 'deposit'}
            className="aero-tab"
            onClick={() => { setMode('deposit'); setError(''); setSuccess('') }}
            disabled={busy}
          >
            Deposit to Bank
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={mode === 'withdraw'}
            className="aero-tab"
            onClick={() => { setMode('withdraw'); setError(''); setSuccess('') }}
            disabled={busy}
          >
            Withdraw to Pocket
          </button>
        </div>
      </div>

      <p className="page-sub" style={{ marginTop: 0, marginBottom: 14 }}>
        {mode === 'deposit'
          ? 'Transfer coins from your linked Minecraft player into your Web Bank for Minigames.'
          : 'Transfer your Web Bank winnings back to your linked Minecraft player for in-game spending.'}
      </p>

      {error && <div className="note" data-tone="error" role="alert"><p>{error}</p></div>}
      {success && <div className="note" data-tone="ok" role="status"><p>{success}</p></div>}

      <form onSubmit={handleTransfer} className="form">
        <div className={compact ? 'aero-list' : 'aero-grid-2'}>
          <div className="field">
            <label htmlFor="bank-player-select">Minecraft Player</label>
            <select
              id="bank-player-select"
              value={activeAccount?.uuid ?? ''}
              onChange={(e) => setSelectedUuid(e.target.value)}
              disabled={busy}
            >
              {accounts.map((acc) => (
                <option key={acc.uuid} value={acc.uuid}>
                  {displayPlayerName(acc.username)} ({formatCoins(acc.coins)} pocket coins)
                </option>
              ))}
            </select>
          </div>

          <div className="field">
            <label htmlFor="bank-amount-input">
              Amount <span className="muted">(Max: {formatCoins(maxAvailable)})</span>
            </label>
            <input
              id="bank-amount-input"
              type="number"
              min="1"
              max={maxAvailable}
              value={amountStr}
              onChange={(e) => setAmountStr(e.target.value)}
              disabled={busy}
            />
          </div>
        </div>

        <div className="bank-actions-bar">
          <div className="bank-quick-amounts">
            {[100, 500, 1000].map((amt) => (
              <button
                key={amt}
                type="button"
                className="btn btn-quiet"
                onClick={() => setQuickAmount(amt)}
                disabled={busy || maxAvailable < amt}
              >
                +{amt}
              </button>
            ))}
            <button
              type="button"
              className="btn btn-quiet"
              onClick={() => setQuickAmount(maxAvailable)}
              disabled={busy || maxAvailable <= 0}
            >
              All ({formatCoins(maxAvailable)})
            </button>
          </div>

          <button
            type="submit"
            className="btn btn-primary"
            disabled={!canSubmit}
          >
            {busy ? 'Processing…' : mode === 'deposit' ? `Deposit ${formatCoins(parsedAmount)} Coins` : `Withdraw ${formatCoins(parsedAmount)} Coins`}
          </button>
        </div>
      </form>
    </div>
  )
}
