import { useState } from 'react'
import type { StatsAccount, StatsView } from '../lib/api'
import { usePresence } from '../lib/usePresence'
import { displayPlayerName } from '../lib/playerName'
import { useI18n } from '../lib/useI18n'
import StatusBadge from './StatusBadge'
import StatisticsPage from '../pages/StatisticsPage'
import InventoryPage from '../pages/InventoryPage'
import SkinPage from '../pages/SkinPage'
import PrivatesPage from '../pages/PrivatesPage'
import MailPage from '../pages/MailPage'
import PlayerProfilePage from '../pages/PlayerProfilePage'
import type { MapFocusTarget } from '../lib/mapViews'

type Props = {
  account: StatsAccount
  stats: StatsView | null
  loadError: string
  onRetry: () => void
  onSelectAccount: (uuid: string) => void
  onGoToAccount: () => void
  open: boolean
  inventoryLaunch?: number
  onOpenMarketplace?: () => void
  onOpenMarketplaceSeller?: (username: string) => void
  onOpenChatConversation?: (conversationId: string) => void
  onOpenReportPlayer?: (username: string) => void
  onOpenMapAt?: (target: Omit<MapFocusTarget, 'activation'>) => void
}
export default function PlayerApp({
  account,
  stats,
  loadError,
  onRetry,
  onSelectAccount,
  onGoToAccount,
  open,
  inventoryLaunch = 0,
  onOpenMarketplace,
  onOpenMarketplaceSeller,
  onOpenChatConversation,
  onOpenReportPlayer,
  onOpenMapAt,
}: Props) {
  const { t } = useI18n()
  const { presence } = usePresence(open)
  const accPresence = presence?.accounts.find((a) => a.uuid.toLowerCase() === account.uuid.toLowerCase())
  const [seenLaunch, setSeenLaunch] = useState(inventoryLaunch)
  const [page, setPage] = useState<'statistics' | 'profile' | 'inventory' | 'privates' | 'mail' | 'skin'>(inventoryLaunch > 0 ? 'inventory' : 'statistics')
  const [profileVisited, setProfileVisited] = useState(false)
  const [inventoryVisited, setInventoryVisited] = useState(inventoryLaunch > 0)
  const [skinVisited, setSkinVisited] = useState(false)
  const [privatesVisited, setPrivatesVisited] = useState(false)
  const [mailVisited, setMailVisited] = useState(false)
  if (inventoryLaunch !== seenLaunch) {
    setSeenLaunch(inventoryLaunch)
    if (inventoryLaunch > 0) { setPage('inventory'); setInventoryVisited(true) }
  }
  // A Floodgate Bedrock name arrives as ".Kokochi7232"; the pages show the player
  // as Kokochi7232 while the account's UUID keeps identifying them.
  const playerName = displayPlayerName(account.username)
  return <>
    <div className="account-toolbar player-toolbar">
      <div style={{ display: 'flex', alignItems: 'center', gap: 8, minWidth: 0 }}>
        <span>{playerName}</span>
        {accPresence && (
          <StatusBadge
            status={accPresence.status}
            label={accPresence.status_label}
            ping={accPresence.ping}
            world={accPresence.world}
            compact
          />
        )}
      </div>
      <nav className="nav" aria-label={t('shell.playerPagesNav', { name: playerName })}>
      <button className="btn btn-quiet" aria-current={page === 'statistics' ? 'page' : undefined} onClick={() => setPage('statistics')}>{t('player.tab.statistics')}</button>
      <button className="btn btn-quiet" aria-current={page === 'profile' ? 'page' : undefined} onClick={() => { setPage('profile'); setProfileVisited(true) }}>{t('player.tab.profile')}</button>
      <button className="btn btn-quiet" aria-current={page === 'inventory' ? 'page' : undefined} onClick={() => { setPage('inventory'); setInventoryVisited(true) }}>{t('player.tab.inventory')}</button>
      <button className="btn btn-quiet" aria-current={page === 'privates' ? 'page' : undefined} onClick={() => { setPage('privates'); setPrivatesVisited(true) }}>{t('player.tab.privates')}</button>
      <button className="btn btn-quiet" aria-current={page === 'mail' ? 'page' : undefined} onClick={() => { setPage('mail'); setMailVisited(true) }}>{t('player.tab.mail')}</button>
      <button className="btn btn-quiet" aria-current={page === 'skin' ? 'page' : undefined} onClick={() => { setPage('skin'); setSkinVisited(true) }}>{t('player.tab.skin')}</button>
    </nav></div>
    <div className="workspace stats-workspace"><main className="main">
      <div hidden={page !== 'statistics'}><StatisticsPage scope={account.uuid} stats={stats} loadError={loadError} onRetry={onRetry} onSelectAccount={onSelectAccount} onGoToAccount={onGoToAccount} /></div>
      {profileVisited && (
        <div hidden={page !== 'profile'}>
          <PlayerProfilePage
            embedded
            visible={open && page === 'profile'}
            target={{ identifier: account.uuid, activation: 1 }}
            linkedAccounts={stats?.accounts ?? []}
            onSelectTarget={() => {}}
            onClearTarget={() => {}}
            onOpenChatConversation={onOpenChatConversation ?? (() => {})}
            onOpenMarketplaceSeller={onOpenMarketplaceSeller ?? (() => onOpenMarketplace?.())}
            onOpenReportPlayer={onOpenReportPlayer ?? (() => {})}
            onOpenPlayerControls={() => {}}
            onOpenAccount={onGoToAccount}
          />
        </div>
      )}
      {inventoryVisited && <div hidden={page !== 'inventory'}><InventoryPage uuid={account.uuid} username={playerName} visible={open && page === 'inventory'} /></div>}
      {privatesVisited && <div hidden={page !== 'privates'}><PrivatesPage uuid={account.uuid} username={playerName} visible={open && page === 'privates'} onOpenMarketplace={onOpenMarketplace} onOpenMapAt={onOpenMapAt} /></div>}
      {mailVisited && <div hidden={page !== 'mail'}><MailPage uuid={account.uuid} username={playerName} visible={open && page === 'mail'} onOpenInventory={() => { setPage('inventory'); setInventoryVisited(true) }} /></div>}
      {skinVisited && <div hidden={page !== 'skin'}><SkinPage uuid={account.uuid} username={playerName} visible={open && page === 'skin'} /></div>}
    </main></div>
  </>
}
