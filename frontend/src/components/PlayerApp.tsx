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
import PlayerProfilePage, { type PlayerProfileTab } from '../pages/PlayerProfilePage'
import type { MapFocusTarget } from '../lib/mapViews'

export type PlayerTab = 'statistics' | 'profile' | 'inventory' | 'privates' | 'mail' | 'skin'

type Props = {
  account: StatsAccount
  stats: StatsView | null
  loadError: string
  onRetry: () => void
  onSelectAccount: (uuid: string) => void
  onGoToAccount: () => void
  open: boolean
  inventoryLaunch?: number
  page?: PlayerTab
  onSelectPage?: (page: PlayerTab) => void
  profileTab?: PlayerProfileTab
  onProfileTabChange?: (tab: PlayerProfileTab) => void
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
  page: controlledPage,
  onSelectPage,
  profileTab,
  onProfileTabChange,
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
  const [internalPage, setInternalPage] = useState<PlayerTab>(inventoryLaunch > 0 ? 'inventory' : 'statistics')
  const page = controlledPage ?? internalPage
  const setPage = onSelectPage ?? setInternalPage
  const [profileVisited, setProfileVisited] = useState(page === 'profile')
  const [inventoryVisited, setInventoryVisited] = useState(inventoryLaunch > 0 || page === 'inventory')
  const [skinVisited, setSkinVisited] = useState(page === 'skin')
  const [privatesVisited, setPrivatesVisited] = useState(page === 'privates')
  const [mailVisited, setMailVisited] = useState(page === 'mail')
  if (page === 'profile' && !profileVisited) setProfileVisited(true)
  if (page === 'inventory' && !inventoryVisited) setInventoryVisited(true)
  if (page === 'skin' && !skinVisited) setSkinVisited(true)
  if (page === 'privates' && !privatesVisited) setPrivatesVisited(true)
  if (page === 'mail' && !mailVisited) setMailVisited(true)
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
            profileTab={profileTab}
            onProfileTabChange={onProfileTabChange}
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
