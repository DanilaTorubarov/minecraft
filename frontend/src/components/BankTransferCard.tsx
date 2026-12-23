import { useState } from 'react'
import { ApiError, depositBank, withdrawBank, sharedMessage, type StatsAccount } from '../lib/api'
import { invalidateServerData } from '../lib/serverData'
import { playSound } from '../lib/sounds'
import { formatCoins } from '../lib/minigames'
import { displayPlayerName } from '../lib/playerName'
import { useI18n } from '../lib/useI18n'

interface BankTransferCardProps {
  accounts: StatsAccount[]
  bankCoins: number
  compact?: boolean
}

export default function BankTransferCard({ accounts, bankCoins, compact = false }: BankTransferCardProps) {
  const { locale, t } = useI18n()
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
        setSuccess(
          t('bank.depositSuccess', {
            amount: formatCoins(parsedAmount, locale),
            pocket: formatCoins(res.pocket_coins, locale),
            bank: formatCoins(res.bank_coins, locale),
          }),
        )
      } else {
        const res = await withdrawBank(activeAccount.uuid, parsedAmount)
        setSuccess(
          t('bank.withdrawSuccess', {
            amount: formatCoins(parsedAmount, locale),
            username: displayPlayerName(activeAccount.username),
            pocket: formatCoins(res.pocket_coins, locale),
            bank: formatCoins(res.bank_coins, locale),
          }),
        )
      }
      playSound('done')
      invalidateServerData('stats')
    } catch (err) {
      if (err instanceof ApiError) {
        if (err.status === 409) {
          setError(mode === 'deposit' ? t('bank.insufficientPocket') : t('bank.insufficientBank'))
        } else {
          setError(sharedMessage(err.status, locale) ?? t('bank.transferFailed'))
        }
      } else {
        setError(t('bank.transferFailed'))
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
        <p className="muted">{t('bank.linkRequired')}</p>
      </div>
    )
  }

  return (
    <div className={`aero-card bank-transfer-card${compact ? ' bank-transfer-card--compact' : ''}`}>
      <div className="aero-card-head">
        <div>
          <span className="bank-balance-kicker">{t('bank.balanceKicker')}</span>
          <div className="bank-balance-value">
            {formatCoins(bankCoins, locale)} <span className="bank-balance-unit">{t('bank.coinsUnit')}</span>
          </div>
        </div>

        <div className="aero-tabs" role="tablist" aria-label={t('bank.directionAria')}>
          <button
            type="button"
            role="tab"
            aria-selected={mode === 'deposit'}
            className="aero-tab"
            onClick={() => { setMode('deposit'); setError(''); setSuccess('') }}
            disabled={busy}
          >
            {t('bank.depositTab')}
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={mode === 'withdraw'}
            className="aero-tab"
            onClick={() => { setMode('withdraw'); setError(''); setSuccess('') }}
            disabled={busy}
          >
            {t('bank.withdrawTab')}
          </button>
        </div>
      </div>

      <p className="page-sub" style={{ marginTop: 0, marginBottom: compact ? 8 : 14, fontSize: compact ? 12.5 : undefined }}>
        {mode === 'deposit' ? t('bank.depositDesc') : t('bank.withdrawDesc')}
      </p>

      {error && <div className="note" data-tone="error" role="alert"><p>{error}</p></div>}
      {success && <div className="note" data-tone="ok" role="status"><p>{success}</p></div>}

      <form onSubmit={handleTransfer} className="form">
        <div className="aero-grid-2" style={compact ? { gap: 10 } : undefined}>
          <div className="field">
            <label htmlFor="bank-player-select">{t('bank.playerSelect')}</label>
            <select
              id="bank-player-select"
              value={activeAccount?.uuid ?? ''}
              onChange={(e) => setSelectedUuid(e.target.value)}
              disabled={busy}
            >
              {accounts.map((acc) => (
                <option key={acc.uuid} value={acc.uuid}>
                  {t('bank.playerOption', {
                    username: displayPlayerName(acc.username),
                    coins: formatCoins(acc.coins, locale),
                  })}
                </option>
              ))}
            </select>
          </div>

          <div className="field">
            <label htmlFor="bank-amount-input">
              {t('bank.amount')} <span className="muted">{t('bank.max', { max: formatCoins(maxAvailable, locale) })}</span>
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
              {t('bank.all', { max: formatCoins(maxAvailable, locale) })}
            </button>
          </div>

          <button
            type="submit"
            className="btn btn-primary"
            disabled={!canSubmit}
          >
            {busy
              ? t('bank.processing')
              : mode === 'deposit'
                ? t('bank.depositBtn', { amount: formatCoins(parsedAmount, locale) })
                : t('bank.withdrawBtn', { amount: formatCoins(parsedAmount, locale) })}
          </button>
        </div>
      </form>
    </div>
  )
}
