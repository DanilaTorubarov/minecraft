import coinIcon from '../assets/icons/coin.png'
import { plural } from '../lib/i18n'
import { formatCoins, type Payer } from '../lib/minigames'
import { displayPlayerName } from '../lib/playerName'
import { useI18n } from '../lib/useI18n'

type Props = {
  payer: Payer
  accounts: Payer[]
  onChoose: (uuid: string) => void
  /** Switching payer mid-round would move the stake to another account's coins. */
  disabled?: boolean
}

/**
 * The balance being staked and the account it belongs to. Coins live on a
 * Minecraft UUID, so a login with several linked accounts has to say which one
 * pays — the number next to the name is that account's, never a sum.
 */
export default function PayerSelect({ payer, accounts, onChoose, disabled = false }: Props) {
  const { locale, t } = useI18n()
  const coinWord = plural(locale, payer.coins, {
    one: locale === 'en' ? 'coin' : 'монета',
    few: 'монеты',
    many: 'монет',
    other: locale === 'en' ? 'coins' : 'монет',
  })
  return (
    <div className="chest-balance-pill casino-payer-pill">
      <img src={coinIcon} alt="" className="chest-coin-icon" />
      <span className="chest-balance-num">{formatCoins(payer.coins, locale)}</span>
      <span className="chest-balance-label">{coinWord}</span>
      {accounts.length > 1 ? (
        <select
          className="casino-payer-select"
          value={payer.uuid}
          onChange={(event) => onChoose(event.target.value)}
          disabled={disabled}
          aria-label={t('games.payerLabel')}
          title={t('games.payerLabel')}
        >
          {accounts.map((account) => (
            <option key={account.uuid} value={account.uuid}>
              {displayPlayerName(account.username)}
            </option>
          ))}
        </select>
      ) : (
        <span className="casino-payer-name">{displayPlayerName(payer.username)}</span>
      )}
    </div>
  )
}
