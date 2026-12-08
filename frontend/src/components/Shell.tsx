import { useEffect, useRef, useState, type RefObject } from 'react'
import { NavLink, Outlet, useLocation, useNavigate } from 'react-router'
import { useAuth } from '../lib/auth-context'
import ThemeControl from './ThemeControl'
import PerformanceControl from './PerformanceControl'
import SoundControl from './SoundControl'
import { useLowPerformanceSetting } from '../lib/performanceSetting'
import MusicPlayer from './MusicPlayer'
import DesktopWindow from './DesktopWindow'
import LiveWallpaper from './LiveWallpaper'
import ClickWaves from './ClickWaves'
import PlayerApp from './PlayerApp'
import PlayerHead from './PlayerHead'
import { useStatistics } from '../lib/useStatistics'
import MarketplacePage from '../pages/MarketplacePage'
import StatisticsPage from '../pages/StatisticsPage'
import globeIcon from '../assets/icons/vista-search-globe.png'
import getStartedIcon from '../assets/icons/vista-get-started.png'
import bookIcon from '../assets/icons/vista-book-3.png'
import collabIcon from '../assets/icons/vista-collab.png'
import marketplaceIcon from '../assets/icons/vista-marketplace.png'
import messengerIcon from '../assets/icons/vista-messenger.png'
import warningIcon from '../assets/icons/vista-warning.png'
import netcenterIcon from '../assets/icons/vista-netcenter.png'
import pcIcon from '../assets/icons/vista-pc-1.png'
import adminIcon from '../assets/icons/vista-firewall-1.png'
import guideIcon from '../assets/icons/vista-accessibility.png'
import personalizationIcon from '../assets/icons/vista-personalization.png'
import perfCenterIcon from '../assets/icons/vista-perf-center.png'
import firewallOnIcon from '../assets/icons/vista-firewall-on.png'
import firewallWarningIcon from '../assets/icons/vista-firewall-warning.png'
import minigamesIcon from '../assets/icons/minigames-gamepad.png'
import MinigamesPage from '../pages/MinigamesPage'
import AdminPage from '../pages/AdminPage'
import ChatPage from '../pages/ChatPage'
import MapPage from '../pages/MapPage'
import ClanPage from '../pages/ClanPage'
import LeaderboardsPage from '../pages/LeaderboardsPage'
import ReportsPage from '../pages/ReportsPage'
import PlayerProfilePage from '../pages/PlayerProfilePage'
import GuidePage from '../pages/GuidePage'
import { dismissOnboardingBanner, readOnboardingState, writeOnboardingState } from '../lib/onboarding'
import { formatCoordinates, type MapFocusTarget } from '../lib/mapViews'
import {
  getChatConversations,
  getParcels,
  getTerritoryAlerts,
  markTerritoryAlertsRead,
  type TerritoryAlert,
} from '../lib/api'
import { playSound } from '../lib/sounds'
import {
  countPendingParcels,
  countUnreadChats,
  formatBadgeCount,
  shouldPlayNotificationSound,
} from '../lib/notifications'
import { usePresence } from '../lib/usePresence'
import { displayPlayerName } from '../lib/playerName'
import {
  dismissAlert,
  isAlertDismissed,
  readDismissedAlerts,
  writeDismissedAlerts,
  type DismissedAlerts,
} from '../lib/territoryAlerts'
import {
  activeWindowInStack,
  closeAllWindows,
  closeWindowInStack,
  focusWindowInStack,
  isWindowOpen,
  openWindowInStack,
  type DesktopWindowId,
} from '../lib/windowStack'

const INITIAL_ACTIVATIONS: Record<DesktopWindowId, number> = {
  account: 0,
  settings: 0,
  market: 0,
  stats: 0,
  casino: 0,
  admin: 0,
  chat: 0,
  map: 0,
  clan: 0,
  leaderboards: 0,
  reports: 0,
  player: 0,
  profile: 0,
  guide: 0,
}

function Shell() {
  const { user, signOut } = useAuth()
  const navigate = useNavigate()
  const location = useLocation()
  const authPage = location.pathname === '/login' || location.pathname === '/register'
  const [leaving, setLeaving] = useState(false)
  const [logoutError, setLogoutError] = useState('')
  const [openWindows, setOpenWindows] = useState<DesktopWindowId[]>(['account'])
  const [activations, setActivations] = useState<Record<DesktopWindowId, number>>(INITIAL_ACTIVATIONS)
  const marketDock = useRef<HTMLButtonElement>(null)
  const [inventoryLaunch, setInventoryLaunch] = useState<{ uuid: string; activation: number } | null>(null)
  const [profileTarget, setProfileTarget] = useState<{ identifier: string; activation: number } | null>(null)
  const [chatLaunch, setChatLaunch] = useState<{ id: string; activation: number } | null>(null)
  const [marketSearchLaunch, setMarketSearchLaunch] = useState<{ query: string; activation: number } | null>(null)
  const [reportPlayerLaunch, setReportPlayerLaunch] = useState<{ username: string; activation: number } | null>(null)
  const [mapFocusTarget, setMapFocusTarget] = useState<MapFocusTarget | null>(null)
  const [copiedAlertCoords, setCopiedAlertCoords] = useState(false)
  const active = activeWindowInStack(openWindows)
  const accountOpen = isWindowOpen(openWindows, 'account')
  const settingsOpen = isWindowOpen(openWindows, 'settings')
  const marketOpen = isWindowOpen(openWindows, 'market')
  const statsOpen = isWindowOpen(openWindows, 'stats')
  const casinoOpen = isWindowOpen(openWindows, 'casino')
  const adminOpen = isWindowOpen(openWindows, 'admin')
  const chatOpen = isWindowOpen(openWindows, 'chat')
  const mapOpen = isWindowOpen(openWindows, 'map')
  const clanOpen = isWindowOpen(openWindows, 'clan')
  const leaderboardsOpen = isWindowOpen(openWindows, 'leaderboards')
  const reportsOpen = isWindowOpen(openWindows, 'reports')
  const playerOpen = isWindowOpen(openWindows, 'player')
  const profileOpen = isWindowOpen(openWindows, 'profile')
  const guideOpen = isWindowOpen(openWindows, 'guide')
  const [onboardingDismissed, setOnboardingDismissed] = useState<boolean>(
    () => readOnboardingState().bannerDismissed,
  )
  const [mobileAppsOpen, setMobileAppsOpen] = useState(false)
  const [mobileMusicOpen, setMobileMusicOpen] = useState(false)
  const { stats, loadError, retry } = useStatistics(user?.id)
  const statsAccounts = stats?.accounts ?? []
  const [territoryAlerts, setTerritoryAlerts] = useState<TerritoryAlert[]>([])
  const [unreadChatCount, setUnreadChatCount] = useState(0)
  const [pendingParcelCount, setPendingParcelCount] = useState(0)
  const prevUnreadChatsRef = useRef<number | null>(null)
  const prevPendingParcelsRef = useRef<number | null>(null)
  const [alertDismissed, setAlertDismissed] = useState<DismissedAlerts>(() => readDismissedAlerts())
  const [lowPerf] = useLowPerformanceSetting()
  const { presence } = usePresence(Boolean(user))

  useEffect(() => {
    if (!user) {
      prevUnreadChatsRef.current = null
      prevPendingParcelsRef.current = null
      return
    }
    let active = true
    const pollBadges = async () => {
      if (document.visibilityState !== 'visible') return
      try {
        const [conversations, parcels] = await Promise.all([
          getChatConversations().catch(() => null),
          getParcels().catch(() => null),
        ])
        if (!active) return
        let playAlert = false
        if (conversations !== null) {
          const nextChats = countUnreadChats(conversations)
          if (shouldPlayNotificationSound(prevUnreadChatsRef.current, nextChats, chatOpen)) {
            playAlert = true
          }
          prevUnreadChatsRef.current = nextChats
          setUnreadChatCount(nextChats)
        }
        if (parcels !== null) {
          const nextParcels = countPendingParcels(parcels.received)
          if (shouldPlayNotificationSound(prevPendingParcelsRef.current, nextParcels, playerOpen)) {
            playAlert = true
          }
          prevPendingParcelsRef.current = nextParcels
          setPendingParcelCount(nextParcels)
        }
        if (playAlert) {
          playSound('done')
        }
      } catch {
        // quiet failure
      }
    }
    void pollBadges()
    const intervalMs = lowPerf ? 30000 : 10000
    const timer = window.setInterval(() => { void pollBadges() }, intervalMs)
    const onFocus = () => { void pollBadges() }
    window.addEventListener('focus', onFocus)
    document.addEventListener('visibilitychange', onFocus)
    return () => {
      active = false
      window.clearInterval(timer)
      window.removeEventListener('focus', onFocus)
      document.removeEventListener('visibilitychange', onFocus)
    }
  }, [user, lowPerf, chatOpen, playerOpen])

  useEffect(() => {
    if (!user || statsAccounts.length === 0) return
    let active = true
    const checkAlerts = async () => {
      if (document.visibilityState !== 'visible') return
      try {
        const al = await getTerritoryAlerts()
        if (active) setTerritoryAlerts(al)
      } catch {
        // quiet failure
      }
    }
    void checkAlerts()
    const intervalMs = lowPerf ? 24000 : 6000
    const timer = window.setInterval(() => { void checkAlerts() }, intervalMs)
    return () => { active = false; window.clearInterval(timer) }
  }, [user, statsAccounts.length, lowPerf])

  const activeAlerts = territoryAlerts.filter(
    (alert) => !alert.read && !isAlertDismissed(alertDismissed, alert.id, Date.now()),
  )
  const [playerSelection, setPlayerSelection] = useState<{ userId: number; uuid: string } | null>(null)
  const selectedPlayer = statsAccounts.find((account) => playerSelection?.userId === user?.id && account.uuid === playerSelection?.uuid) ?? statsAccounts[0]
  const accountDock = useRef<HTMLButtonElement>(null)
  const settingsDock = useRef<HTMLButtonElement>(null)
  const statsDock = useRef<HTMLButtonElement>(null)
  const playerDock = useRef<HTMLButtonElement>(null)
  const casinoDock = useRef<HTMLButtonElement>(null)
  const adminDock = useRef<HTMLButtonElement>(null)
  const chatDock = useRef<HTMLButtonElement>(null)
  const mapDock = useRef<HTMLButtonElement>(null)
  const clanDock = useRef<HTMLButtonElement>(null)
  const leaderboardsDock = useRef<HTMLButtonElement>(null)
  const reportsDock = useRef<HTMLButtonElement>(null)
  const profileDock = useRef<HTMLButtonElement>(null)
  const guideDock = useRef<HTMLButtonElement>(null)

  function openWindow(id: DesktopWindowId) {
    setOpenWindows((stack) => openWindowInStack(stack, id))
    setActivations((current) => ({ ...current, [id]: current[id] + 1 }))
  }

  function focusWindow(id: DesktopWindowId) {
    setOpenWindows((stack) => focusWindowInStack(stack, id))
  }

  function hideWindow(id: DesktopWindowId, dockRef?: RefObject<HTMLButtonElement | null>) {
    setOpenWindows((stack) => closeWindowInStack(stack, id))
    dockRef?.current?.focus()
  }

  function handleCloseAllWindows() {
    setOpenWindows(closeAllWindows())
  }

  function openPlayer(uuid?: string) {
    if (uuid === 'all') { openStats(); return }
    if (uuid && user) setPlayerSelection({ userId: user.id, uuid })
    openWindow('player')
  }
  function hidePlayer() { hideWindow('player', playerDock) }

  function openMarket() { openWindow('market') }
  function hideMarket() { hideWindow('market', marketDock) }
  function openInventory(uuid: string) { openPlayer(uuid); setInventoryLaunch((current) => ({ uuid, activation: (current?.activation ?? 0) + 1 })) }

  function openAccount() { openWindow('account') }
  function openSettings() { openWindow('settings') }
  function openStats() { openWindow('stats') }
  function openCasino() { openWindow('casino') }
  function openAdmin() { openWindow('admin') }
  function openChat() { openWindow('chat') }
  function openMap() { openWindow('map') }
  function openMapAt(target: Omit<MapFocusTarget, 'activation'>) {
    setMapFocusTarget((current) => ({
      ...target,
      activation: (current?.activation ?? 0) + 1,
    }))
    openWindow('map')
  }
  function openClan() { openWindow('clan') }
  function openLeaderboards() { openWindow('leaderboards') }
  function openReports() { openWindow('reports') }
  function openGuide() { openWindow('guide') }
  function hideAccount() { hideWindow('account', accountDock) }
  function hideSettings() { hideWindow('settings', settingsDock) }
  function hideStats() { hideWindow('stats', statsDock) }
  function hideCasino() { hideWindow('casino', casinoDock) }
  function hideAdmin() { hideWindow('admin', adminDock) }
  function hideChat() { hideWindow('chat', chatDock) }
  function hideMap() { hideWindow('map', mapDock) }
  function hideClan() { hideWindow('clan', clanDock) }
  function hideLeaderboards() { hideWindow('leaderboards', leaderboardsDock) }
  function hideReports() { hideWindow('reports', reportsDock) }
  function hideGuide() { hideWindow('guide', guideDock) }
  function openProfile(identifier?: string) {
    if (identifier) {
      setProfileTarget((current) => ({
        identifier,
        activation: (current?.activation ?? 0) + 1,
      }))
    }
    openWindow('profile')
  }
  function hideProfile() { hideWindow('profile', profileDock) }
  function openChatConversation(id: string) {
    setChatLaunch((current) => ({ id, activation: (current?.activation ?? 0) + 1 }))
    openChat()
  }
  function openMarketplaceSeller(username: string) {
    setMarketSearchLaunch((current) => ({ query: username, activation: (current?.activation ?? 0) + 1 }))
    openMarket()
  }
  function openReportPlayer(username: string) {
    setReportPlayerLaunch((current) => ({ username, activation: (current?.activation ?? 0) + 1 }))
    openReports()
  }

  async function handleSignOut() {
    setLeaving(true)
    setLogoutError('')
    try {
      await signOut()
      openAccount()
      navigate('/login', { replace: true })
    } catch {
      setLogoutError('Could not log out. Your session may still be active. Try again.')
      openAccount()
    } finally { setLeaving(false) }
  }

  useEffect(() => {
    if (!mobileAppsOpen) return
    const onKeyDown = (e: globalThis.KeyboardEvent) => {
      if (e.key === 'Escape') setMobileAppsOpen(false)
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [mobileAppsOpen])

  const unreadChatBadge = user ? formatBadgeCount(unreadChatCount) : ''
  const pendingParcelBadge = user ? formatBadgeCount(pendingParcelCount) : ''

  const mobileApps = [
    {
      id: 'account',
      title: 'Account',
      icon: <img src={getStartedIcon} alt="" />,
      isOpen: accountOpen,
      windowId: 'account-window',
      action: openAccount,
    },
    {
      id: 'stats',
      title: 'Global Statistics',
      icon: <img src={perfCenterIcon} alt="" />,
      isOpen: statsOpen,
      windowId: 'stats-window',
      action: openStats,
    },
    {
      id: 'leaderboards',
      title: 'Leaderboard Tables',
      icon: <img src={bookIcon} alt="" />,
      isOpen: leaderboardsOpen,
      windowId: 'leaderboards-window',
      action: openLeaderboards,
    },
    {
      id: 'profile',
      title: 'Players',
      icon: <img src={collabIcon} alt="" />,
      isOpen: profileOpen,
      windowId: 'profile-window',
      action: () => openProfile(),
    },
    {
      id: 'casino',
      title: 'Minigames',
      icon: <img src={minigamesIcon} alt="" />,
      isOpen: casinoOpen,
      windowId: 'casino-window',
      action: openCasino,
    },
    {
      id: 'market',
      title: 'Marketplace',
      icon: <img src={marketplaceIcon} alt="" />,
      isOpen: marketOpen,
      windowId: 'marketplace-window',
      action: openMarket,
    },
    {
      id: 'chat',
      title: 'Server Chat',
      icon: <img src={messengerIcon} alt="" />,
      badge: unreadChatBadge,
      isOpen: chatOpen,
      windowId: 'chat-window',
      action: openChat,
    },
    {
      id: 'reports',
      title: 'Reports',
      icon: <img src={warningIcon} alt="" />,
      isOpen: reportsOpen,
      windowId: 'reports-window',
      action: openReports,
    },
    {
      id: 'map',
      title: 'Live Map',
      icon: <img src={globeIcon} alt="" />,
      isOpen: mapOpen,
      windowId: 'map-window',
      action: openMap,
    },
    {
      id: 'clan',
      title: 'Clans',
      icon: <img src={netcenterIcon} alt="" />,
      isOpen: clanOpen,
      windowId: 'clan-window',
      action: openClan,
    },
    {
      id: 'player',
      title: 'Player Controls',
      icon: selectedPlayer ? (
        <PlayerHead username={selectedPlayer.username} textureHash={selectedPlayer.skin_hash} />
      ) : (
        <img src={pcIcon} alt="" />
      ),
      badge: pendingParcelBadge,
      isOpen: playerOpen,
      windowId: 'player-controls-window',
      action: () => openPlayer(),
    },
    {
      id: 'settings',
      title: 'Settings',
      icon: <img src={personalizationIcon} alt="" />,
      isOpen: settingsOpen,
      windowId: 'settings-window',
      action: openSettings,
    },
    {
      id: 'guide',
      title: 'Guide',
      icon: <img src={guideIcon} alt="" />,
      isOpen: guideOpen,
      windowId: 'guide-window',
      action: openGuide,
    },
    ...(user?.is_admin
      ? [
          {
            id: 'admin',
            title: 'Admin Panel',
            icon: <img src={adminIcon} alt="" />,
            isOpen: adminOpen,
            windowId: 'admin-window',
            action: openAdmin,
          },
        ]
      : []),
  ]

  return (
    <div className="shell desktop-shell">
      <LiveWallpaper />
      <ClickWaves />
      <a className="skip-link" href="#main-content" onClick={(event) => {
        event.preventDefault()
        openAccount()
        requestAnimationFrame(() => document.getElementById('main-content')?.focus())
      }}>Skip to content</a>
      <header className="desktop-menubar">
        <button className="desktop-brand" data-ui-sound={accountOpen ? 'click' : 'open'} onClick={openAccount}><img src={globeIcon} alt="" /><strong className="brand-wordmark">Oasis <span>Aero</span></strong></button>
        <nav className="desktop-menu" aria-label="Applications">
          <button onClick={openAccount} data-ui-sound={accountOpen ? 'click' : 'open'} aria-controls="account-window">Account</button>
          <button onClick={openStats} data-ui-sound={statsOpen ? 'click' : 'open'} aria-controls="stats-window">Global Statistics</button>
          <button onClick={openLeaderboards} data-ui-sound={leaderboardsOpen ? 'click' : 'open'} aria-controls="leaderboards-window">Leaderboard Tables</button>
          <button onClick={() => openProfile()} data-ui-sound={profileOpen ? 'click' : 'open'} aria-controls="profile-window">Players</button>
          <button onClick={openCasino} data-ui-sound={casinoOpen ? 'click' : 'open'} aria-controls="casino-window">Minigames</button>
          <button onClick={openMarket} data-ui-sound={marketOpen ? 'click' : 'open'} aria-controls="marketplace-window">Marketplace</button>
          <button onClick={openClan} data-ui-sound={clanOpen ? 'click' : 'open'} aria-controls="clan-window">Clans & Factions</button>
          <button onClick={openChat} data-ui-sound={chatOpen ? 'click' : 'open'} aria-controls="chat-window">Chat</button>
          <button onClick={openReports} data-ui-sound={reportsOpen ? 'click' : 'open'} aria-controls="reports-window">Reports</button>
          <button onClick={openMap} data-ui-sound={mapOpen ? 'click' : 'open'} aria-controls="map-window">Live Map</button>
          <button onClick={() => openPlayer()} data-ui-sound={playerOpen ? 'click' : 'open'} aria-controls="player-controls-window">Player Controls</button>
          <button onClick={openGuide} data-ui-sound={guideOpen ? 'click' : 'open'} aria-controls="guide-window">Guide</button>
          <button onClick={openSettings} data-ui-sound={settingsOpen ? 'click' : 'open'} aria-controls="settings-window">Settings</button>
          {user?.is_admin && (
            <button onClick={openAdmin} data-ui-sound={adminOpen ? 'click' : 'open'} aria-controls="admin-window">Admin Panel</button>
          )}
        </nav>
        {activeAlerts.length > 0 && (
          <button
            type="button"
            className="desktop-menu-alert-badge"
            onClick={() => {
              const targetUuid = activeAlerts[0]?.uuid
              if (targetUuid) openPlayer(targetUuid)
            }}
            title="Click to view territory defense in Player Controls"
            style={{
              display: 'flex',
              alignItems: 'center',
              gap: '6px',
              background: 'rgba(239, 68, 68, 0.25)',
              border: '1px solid rgba(239, 68, 68, 0.5)',
              color: '#ef4444',
              padding: '2px 10px',
              borderRadius: '12px',
              fontSize: '12px',
              fontWeight: 700,
              cursor: 'pointer',
              marginRight: '8px',
            }}
          >
            <img src={firewallWarningIcon} alt="" style={{ width: '16px', height: '16px' }} />
            <span>{activeAlerts.length} Alert{activeAlerts.length === 1 ? '' : 's'}</span>
          </button>
        )}
        {presence && user !== null && (
          <button
            type="button"
            className="desktop-menu-presence-pill"
            onClick={() => {
              if (presence.in_game_account) {
                openPlayer(presence.in_game_account.uuid)
              } else {
                openAccount()
              }
            }}
            title={
              presence.in_game_account
                ? `${displayPlayerName(presence.in_game_account.username)} is ${presence.in_game_account.status_label} (click to view)`
                : `${presence.user_status_label} (click to view)`
            }
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              gap: '6px',
              padding: '2px 9px',
              borderRadius: '12px',
              background: 'var(--surface-soft)',
              border: '1px solid var(--frame)',
              fontSize: '11px',
              fontWeight: 600,
              color: 'var(--text)',
              cursor: 'pointer',
              whiteSpace: 'nowrap',
              marginRight: '6px',
            }}
          >
            <span
              style={{
                width: '7px',
                height: '7px',
                borderRadius: '50%',
                backgroundColor:
                  presence.user_status === 'in_game'
                    ? '#22c55e'
                    : presence.user_status === 'sleeping'
                      ? '#a855f7'
                      : '#0284c7',
                boxShadow:
                  presence.user_status === 'in_game' ? '0 0 6px #22c55e' : undefined,
              }}
            />
            <span>
              {presence.in_game_account
                ? `${displayPlayerName(presence.in_game_account.username)}: ${presence.in_game_account.status_label}`
                : presence.user_status_label}
            </span>
          </button>
        )}
        <span className="desktop-menu-caption">Your world, connected.</span>
        {openWindows.length > 0 && (
          <button
            type="button"
            className="menu-logout"
            data-ui-sound="close"
            onClick={handleCloseAllWindows}
            title="Close all open windows"
            style={{ whiteSpace: 'nowrap' }}
          >
            Close all
          </button>
        )}
        {user !== null && <button className="menu-logout" onClick={handleSignOut} disabled={leaving}>{leaving ? 'Logging out…' : 'Log out'}</button>}
      </header>

      <div className="desktop-stage">
        {activeAlerts.length > 0 && (
          <aside
            className="territory-alert-toast"
            role="alert"
            style={{
              position: 'fixed',
              top: '52px',
              right: '20px',
              zIndex: 9999,
              width: '340px',
              background: 'var(--content-glass)',
              backdropFilter: 'blur(24px) saturate(145%)',
              border: '1px solid rgba(239, 68, 68, 0.5)',
              borderRadius: '10px',
              padding: '14px 16px',
              boxShadow: '0 8px 32px rgba(0, 0, 0, 0.35)',
              display: 'grid',
              gap: '8px',
            }}
          >
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: '8px', fontWeight: 700, color: '#ef4444', fontSize: '13px' }}>
                <img src={firewallWarningIcon} alt="" style={{ width: '18px', height: '18px' }} />
                <span>{activeAlerts[0].title}</span>
              </div>
              <button
                type="button"
                className="btn btn-quiet"
                onClick={() => {
                  const alert = activeAlerts[0]
                  setAlertDismissed((previous) => {
                    const next = dismissAlert(previous, alert.id, Date.now())
                    writeDismissedAlerts(next)
                    return next
                  })
                  void markTerritoryAlertsRead(alert.id).catch(() => {})
                }}
                style={{ fontSize: '11px', padding: '2px 6px' }}
              >
                Dismiss
              </button>
            </div>
            <p style={{ margin: 0, fontSize: '12px', lineHeight: 1.4, color: 'var(--text)' }}>
              {activeAlerts[0].message}
            </p>
            <div style={{ display: 'flex', flexWrap: 'wrap', justifyContent: 'flex-end', gap: '8px', marginTop: '4px' }}>
              {activeAlerts[0].x !== undefined && activeAlerts[0].z !== undefined && (
                <>
                  <button
                    type="button"
                    className="btn btn-quiet"
                    onClick={() => {
                      const a = activeAlerts[0]
                      void navigator.clipboard.writeText(formatCoordinates(a.x!, a.y ?? 70, a.z!))
                        .then(() => {
                          setCopiedAlertCoords(true)
                          window.setTimeout(() => setCopiedAlertCoords(false), 1800)
                        })
                        .catch(() => {})
                    }}
                    style={{ fontSize: '12px', padding: '4px 8px' }}
                  >
                    {copiedAlertCoords ? 'Copied!' : 'Copy coords'}
                  </button>
                  <button
                    type="button"
                    className="btn btn-secondary"
                    onClick={() => {
                      const a = activeAlerts[0]
                      openMapAt({ world: a.world, x: a.x!, y: a.y ?? 70, z: a.z!, label: a.title })
                    }}
                    style={{ fontSize: '12px', padding: '4px 8px' }}
                  >
                    Show on Map
                  </button>
                </>
              )}
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => {
                  openPlayer(activeAlerts[0].uuid)
                }}
                style={{ fontSize: '12px', padding: '4px 10px' }}
              >
                View in Player Controls →
              </button>
            </div>
          </aside>
        )}
        <DesktopWindow id="account-window" title="Account" icon={getStartedIcon} open={accountOpen} activation={activations.account} active={active === 'account'} onFocus={() => focusWindow('account')} onClose={hideAccount} onMinimize={hideAccount}>
          <div className="account-toolbar">
            <span>{user === null ? 'Welcome to your account' : 'Your Minecraft identity'}</span>
            <nav className="nav" aria-label="Account">
              {user === null ? <><NavLink to="/register" className="btn btn-quiet">Register</NavLink><NavLink to="/login" className="btn btn-quiet">Log in</NavLink></> : <><NavLink to="/cabinet" end className="btn btn-quiet">Overview</NavLink><NavLink to="/cabinet/security" className="btn btn-quiet">Security</NavLink></>}
            </nav>
          </div>
          <div className={`workspace ${authPage ? 'workspace-auth' : ''}`}>
            {authPage && <aside className="welcome-scene" aria-label="Welcome">
              <img className="welcome-icon" src={globeIcon} alt="" />
              <div><h2>Welcome to Oasis Aero.</h2><p>Connect your Minecraft account. Keep your next adventure close.</p></div>
              <div className="scene-caption"><img src={firewallOnIcon} alt="" /><div><strong>Your game password stays in the game.</strong><span>Link securely with a single-use code.</span></div></div>
            </aside>}
            <main className="main" id="main-content" tabIndex={-1}>
              {user !== null && stats !== null && statsAccounts.length === 0 && !onboardingDismissed && (
                <div
                  className="note"
                  role="region"
                  aria-label="Newcomer onboarding"
                  style={{
                    display: 'flex',
                    flexWrap: 'wrap',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    gap: 10,
                    marginBottom: 14,
                  }}
                >
                  <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                    <img src={guideIcon} alt="" style={{ width: 26, height: 26, objectFit: 'contain' }} />
                    <div>
                      <strong>New here?</strong>{' '}
                      <span>Open the interactive guide for a 5-step setup &amp; <code>/help</code> commands.</span>
                    </div>
                  </div>
                  <div style={{ display: 'flex', gap: 8 }}>
                    <button type="button" className="btn btn-primary" onClick={openGuide}>
                      Open Guide
                    </button>
                    <button
                      type="button"
                      className="btn btn-quiet"
                      onClick={() => {
                        setOnboardingDismissed(true)
                        writeOnboardingState(dismissOnboardingBanner(readOnboardingState()))
                      }}
                    >
                      Dismiss
                    </button>
                  </div>
                </div>
              )}
              {logoutError !== '' && <p className="note" data-tone="error" role="alert">{logoutError}</p>}
              <Outlet />
            </main>
          </div>
        </DesktopWindow>
        <DesktopWindow id="stats-window" title="Global Statistics" icon={perfCenterIcon} kind="stats" open={statsOpen} activation={activations.stats} active={active === 'stats'} onFocus={() => focusWindow('stats')} onClose={hideStats} onMinimize={hideStats}>
          <div className="workspace stats-workspace">
            <main className="main" id="stats-content">
              {user === null ? (
                <div className="note">
                  <p>Log in to see the statistics for your linked accounts.</p>
                  <button
                    type="button"
                    className="btn"
                    onClick={() => { navigate('/login', { replace: true }); openAccount() }}
                  >
                    Log in
                  </button>
                </div>
              ) : (
                <StatisticsPage
                  onGoToAccount={() => { navigate('/cabinet', { replace: true }); openAccount() }}
                  scope="all"
                  onSelectAccount={openPlayer}
                  stats={stats}
                  loadError={loadError}
                  onRetry={retry}
                />
              )}
            </main>
          </div>
        </DesktopWindow>
        <DesktopWindow id="marketplace-window" title="Marketplace" icon={marketplaceIcon} kind="marketplace" open={marketOpen} activation={activations.market} active={active === 'market'} onFocus={() => focusWindow('market')} onClose={hideMarket} onMinimize={hideMarket}>
          <div className="workspace stats-workspace"><main className="main">
            {user === null ? <div className="note"><p>Log in to browse Marketplace and trade with your linked players.</p><button className="btn" onClick={() => { navigate('/login'); openAccount() }}>Log in</button></div>
              : <MarketplacePage key={user.id} visible={marketOpen} accounts={statsAccounts} onOpenInventory={openInventory} initialSearch={marketSearchLaunch} onOpenProfile={openProfile} />}
          </main></div>
        </DesktopWindow>
        <DesktopWindow id="casino-window" title="Minigames" icon={minigamesIcon} kind="casino" open={casinoOpen} activation={activations.casino} active={active === 'casino'} onFocus={() => focusWindow('casino')} onClose={hideCasino} onMinimize={hideCasino}>
          <div className="workspace stats-workspace">
            <main className="main" id="casino-content">
              <MinigamesPage onGoToAccount={() => { navigate(user === null ? '/login' : '/cabinet', { replace: true }); openAccount() }} />
            </main>
          </div>
        </DesktopWindow>
        <DesktopWindow key={`player-controls-${user?.id ?? 'guest'}`} id="player-controls-window" title="Player Controls" icon={pcIcon} kind="player"
          titleContent={selectedPlayer ? <span className="player-account-picker"><PlayerHead username={selectedPlayer.username} textureHash={selectedPlayer.skin_hash} /><select aria-label="Player account" value={selectedPlayer.uuid} onChange={(event) => { if (user) setPlayerSelection({ userId: user.id, uuid: event.target.value }) }}>
            {statsAccounts.map((account) => <option key={account.uuid} value={account.uuid}>{displayPlayerName(account.username)}</option>)}
          </select></span> : undefined}
          open={playerOpen} activation={activations.player} active={active === 'player'}
          onFocus={() => focusWindow('player')} onClose={hidePlayer} onMinimize={hidePlayer}>
          {user === null ? <div className="workspace stats-workspace"><main className="main"><div className="note"><p>Log in to control your linked Minecraft accounts.</p><button className="btn" onClick={() => { navigate('/login'); openAccount() }}>Log in</button></div></main></div>
            : selectedPlayer ? statsAccounts.map((account) => <div key={`${user.id}-${account.uuid}`} className="player-account-content" hidden={account.uuid !== selectedPlayer.uuid}>
              <PlayerApp inventoryLaunch={inventoryLaunch?.uuid === account.uuid ? inventoryLaunch.activation : 0} account={account} stats={stats} loadError={loadError} onRetry={retry} onSelectAccount={openPlayer} open={playerOpen && account.uuid === selectedPlayer.uuid}
                onGoToAccount={() => { navigate('/cabinet', { replace: true }); openAccount() }}
                onOpenMarketplace={openMarket}
                onOpenMapAt={openMapAt} />
            </div>)
            : <div className="workspace stats-workspace"><main className="main">{loadError ? <div className="note" data-tone="error" role="alert"><p>{loadError}</p><button className="btn" onClick={retry}>Retry loading players</button></div>
              : stats === null ? <p className="loading">Loading your linked players…</p>
              : <div className="note"><p>Link a Minecraft account to use Player Controls. You can link up to four accounts.</p><button className="btn" onClick={() => { navigate('/cabinet'); openAccount() }}>Link an account</button></div>}</main></div>}
        </DesktopWindow>
        <DesktopWindow id="settings-window" title="Settings" icon={personalizationIcon} kind="settings" open={settingsOpen} activation={activations.settings} active={active === 'settings'} onFocus={() => focusWindow('settings')} onClose={hideSettings} onMinimize={hideSettings}>
          <div className="settings-content">
            <div className="settings-heading"><img src={personalizationIcon} alt="" /><div><h1>Settings</h1><p>Make this desktop yours.</p></div></div>
            <section className="settings-appearance" aria-labelledby="appearance-heading"><h2 id="appearance-heading">Appearance</h2><p>Choose a theme for the website. System follows your device’s appearance.</p><ThemeControl /></section>
            <section className="settings-appearance" aria-labelledby="performance-heading"><h2 id="performance-heading">Performance</h2><p>Optimize for gaming while Minecraft is running by pausing live WebGL shaders and disabling heavy blurs.</p><PerformanceControl /></section>
            <section className="settings-appearance" aria-labelledby="sound-heading"><h2 id="sound-heading">Sound</h2><p>Small interface sounds for windows, buttons, and confirmations. The music player beside the dock keeps its own volume.</p><SoundControl /></section>
            <p className="settings-footnote">Your choices are saved automatically in this browser.</p>
          </div>
        </DesktopWindow>
        {user?.is_admin && (
          <DesktopWindow id="admin-window" title="Admin Panel" icon={adminIcon} kind="admin" open={adminOpen} activation={activations.admin} active={active === 'admin'} onFocus={() => focusWindow('admin')} onClose={hideAdmin} onMinimize={hideAdmin}>
            <AdminPage visible={adminOpen} />
          </DesktopWindow>
        )}
        <DesktopWindow id="chat-window" title="Server Chat" icon={messengerIcon} kind="chat" open={chatOpen} activation={activations.chat} active={active === 'chat'} onFocus={() => focusWindow('chat')} onClose={hideChat} onMinimize={hideChat}>
          <ChatPage visible={chatOpen} onOpenAccount={openAccount} initialConversation={chatLaunch} onOpenProfile={openProfile} />
        </DesktopWindow>
        <DesktopWindow id="reports-window" title="Reports" icon={warningIcon} kind="reports" open={reportsOpen} activation={activations.reports} active={active === 'reports'} onFocus={() => focusWindow('reports')} onClose={hideReports} onMinimize={hideReports}>
          <ReportsPage key={user?.id ?? 'guest'} onOpenAccount={() => { if (user === null) navigate('/login', { replace: true }); openAccount() }} initialPlayerTarget={reportPlayerLaunch} />
        </DesktopWindow>
        <DesktopWindow id="map-window" title="Live World Map" icon={globeIcon} kind="map" open={mapOpen} activation={activations.map} active={active === 'map'} onFocus={() => focusWindow('map')} onClose={hideMap} onMinimize={hideMap}>
          <MapPage visible={mapOpen} focusTarget={mapFocusTarget} />
        </DesktopWindow>
        <DesktopWindow id="clan-window" title="Clans & Factions" icon={netcenterIcon} kind="clan" open={clanOpen} activation={activations.clan} active={active === 'clan'} onFocus={() => focusWindow('clan')} onClose={hideClan} onMinimize={hideClan}>
          <ClanPage visible={clanOpen} onOpenMap={openMap} onOpenProfile={openProfile} />
        </DesktopWindow>
        <DesktopWindow id="leaderboards-window" title="Leaderboard Tables" icon={bookIcon} kind="leaderboards" open={leaderboardsOpen} activation={activations.leaderboards} active={active === 'leaderboards'} onFocus={() => focusWindow('leaderboards')} onClose={hideLeaderboards} onMinimize={hideLeaderboards}>
          <LeaderboardsPage visible={leaderboardsOpen} onOpenPlayer={(uuid) => openPlayer(uuid)} onOpenProfile={openProfile} linkedUuids={statsAccounts.map((a) => a.uuid)} />
        </DesktopWindow>
        <DesktopWindow id="profile-window" title="Player Profile" icon={collabIcon} kind="profile" open={profileOpen} activation={activations.profile} active={active === 'profile'} onFocus={() => focusWindow('profile')} onClose={hideProfile} onMinimize={hideProfile}>
          <PlayerProfilePage
            visible={profileOpen}
            target={profileTarget}
            linkedAccounts={statsAccounts}
            onSelectTarget={(identifier) => openProfile(identifier)}
            onClearTarget={() => setProfileTarget(null)}
            onOpenChatConversation={openChatConversation}
            onOpenMarketplaceSeller={openMarketplaceSeller}
            onOpenReportPlayer={openReportPlayer}
            onOpenPlayerControls={(uuid) => openPlayer(uuid)}
            onOpenAccount={openAccount}
          />
        </DesktopWindow>
        <DesktopWindow id="guide-window" title="Server Guide" icon={guideIcon} kind="guide" open={guideOpen} activation={activations.guide} active={active === 'guide'} onFocus={() => focusWindow('guide')} onClose={hideGuide} onMinimize={hideGuide}>
          <GuidePage
            linkedCount={statsAccounts.length}
            onOpenAccount={openAccount}
            onOpenPlayer={() => openPlayer()}
            onOpenMarket={openMarket}
            onOpenClan={openClan}
            onOpenChat={openChat}
            onOpenMap={openMap}
            onOpenCasino={openCasino}
            onOpenLeaderboards={openLeaderboards}
          />
        </DesktopWindow>
      </div>
      <nav className="desktop-dock" aria-label="Dock">
        <button ref={accountDock} className="dock-app" data-ui-sound={accountOpen ? active === 'account' ? 'close' : 'click' : 'open'} onClick={accountOpen && active === 'account' ? hideAccount : openAccount} aria-controls="account-window" aria-expanded={accountOpen} data-open={accountOpen}><img src={getStartedIcon} alt="" /><span>Account</span></button>
        <button ref={statsDock} className="dock-app" data-ui-sound={statsOpen ? active === 'stats' ? 'close' : 'click' : 'open'} onClick={statsOpen && active === 'stats' ? hideStats : openStats} aria-controls="stats-window" aria-expanded={statsOpen} data-open={statsOpen}><img src={perfCenterIcon} alt="" /><span>Global Statistics</span></button>
        <button ref={leaderboardsDock} className="dock-app" data-ui-sound={leaderboardsOpen ? active === 'leaderboards' ? 'close' : 'click' : 'open'} onClick={leaderboardsOpen && active === 'leaderboards' ? hideLeaderboards : openLeaderboards} aria-controls="leaderboards-window" aria-expanded={leaderboardsOpen} data-open={leaderboardsOpen}><img src={bookIcon} alt="" /><span>Leaderboard Tables</span></button>
        <button ref={profileDock} className="dock-app" data-ui-sound={profileOpen ? active === 'profile' ? 'close' : 'click' : 'open'} onClick={profileOpen && active === 'profile' ? hideProfile : () => openProfile()} aria-controls="profile-window" aria-expanded={profileOpen} data-open={profileOpen}><img src={collabIcon} alt="" /><span>Players</span></button>
        <button ref={casinoDock} className="dock-app" data-ui-sound={casinoOpen ? active === 'casino' ? 'close' : 'click' : 'open'} onClick={casinoOpen && active === 'casino' ? hideCasino : openCasino} aria-controls="casino-window" aria-expanded={casinoOpen} data-open={casinoOpen}><img src={minigamesIcon} alt="" /><span>Minigames</span></button>
        <button ref={marketDock} className="dock-app" data-ui-sound={marketOpen ? active === 'market' ? 'close' : 'click' : 'open'} onClick={marketOpen && active === 'market' ? hideMarket : openMarket} aria-controls="marketplace-window" aria-expanded={marketOpen} data-open={marketOpen}><img src={marketplaceIcon} alt="" /><span>Marketplace</span></button>
        <button ref={chatDock} className="dock-app" data-ui-sound={chatOpen ? active === 'chat' ? 'close' : 'click' : 'open'} onClick={chatOpen && active === 'chat' ? hideChat : openChat} aria-controls="chat-window" aria-expanded={chatOpen} data-open={chatOpen} title={unreadChatBadge ? `${unreadChatCount} unread messages` : 'Chat'}><img src={messengerIcon} alt="" />{unreadChatBadge && <em className="dock-badge">{unreadChatBadge}</em>}<span>Chat</span></button>
        <button ref={reportsDock} className="dock-app" data-ui-sound={reportsOpen ? active === 'reports' ? 'close' : 'click' : 'open'} onClick={reportsOpen && active === 'reports' ? hideReports : openReports} aria-controls="reports-window" aria-expanded={reportsOpen} data-open={reportsOpen}><img src={warningIcon} alt="" /><span>Reports</span></button>
        <button ref={mapDock} className="dock-app" data-ui-sound={mapOpen ? active === 'map' ? 'close' : 'click' : 'open'} onClick={mapOpen && active === 'map' ? hideMap : openMap} aria-controls="map-window" aria-expanded={mapOpen} data-open={mapOpen}><img src={globeIcon} alt="" /><span>Live Map</span></button>
        <button ref={clanDock} className="dock-app" data-ui-sound={clanOpen ? active === 'clan' ? 'close' : 'click' : 'open'} onClick={clanOpen && active === 'clan' ? hideClan : openClan} aria-controls="clan-window" aria-expanded={clanOpen} data-open={clanOpen}><img src={netcenterIcon} alt="" /><span>Clans</span></button>
        <button ref={playerDock} className="dock-app" onClick={playerOpen && active === 'player' ? hidePlayer : () => openPlayer()} aria-controls="player-controls-window" aria-expanded={playerOpen} data-open={playerOpen} data-ui-sound={playerOpen ? active === 'player' ? 'close' : 'click' : 'open'} title={pendingParcelBadge ? `${pendingParcelCount} pending mail parcels` : 'Player Controls'}>{selectedPlayer ? <PlayerHead username={selectedPlayer.username} textureHash={selectedPlayer.skin_hash} /> : <img src={pcIcon} alt="" />}{pendingParcelBadge && <em className="dock-badge">{pendingParcelBadge}</em>}<span>Player Controls</span></button>
        {user?.is_admin && (
          <button ref={adminDock} className="dock-app" data-ui-sound={adminOpen ? active === 'admin' ? 'close' : 'click' : 'open'} onClick={adminOpen && active === 'admin' ? hideAdmin : openAdmin} aria-controls="admin-window" aria-expanded={adminOpen} data-open={adminOpen}><img src={adminIcon} alt="" /><span>Admin Panel</span></button>
        )}
        <span className="dock-divider" />
        <button ref={guideDock} className="dock-app" data-ui-sound={guideOpen ? active === 'guide' ? 'close' : 'click' : 'open'} onClick={guideOpen && active === 'guide' ? hideGuide : openGuide} aria-controls="guide-window" aria-expanded={guideOpen} data-open={guideOpen}><img src={guideIcon} alt="" /><span>Guide</span></button>
        <button ref={settingsDock} className="dock-app" data-ui-sound={settingsOpen ? active === 'settings' ? 'close' : 'click' : 'open'} onClick={settingsOpen && active === 'settings' ? hideSettings : openSettings} aria-controls="settings-window" aria-expanded={settingsOpen} data-open={settingsOpen}><img src={personalizationIcon} alt="" /><span>Settings</span></button>
      </nav>

      <div className="mobile-bottom-bar">
        <button
          type="button"
          className="mobile-apps-btn"
          data-ui-sound={mobileAppsOpen ? 'close' : 'open'}
          onClick={() => {
            setMobileAppsOpen((prev) => !prev)
            setMobileMusicOpen(false)
          }}
          aria-label="Applications Menu"
          aria-expanded={mobileAppsOpen}
        >
          <span className="mobile-hamburger" aria-hidden="true">
            <span />
            <span />
            <span />
          </span>
          <span className="mobile-apps-label">Apps</span>
        </button>

        <button
          type="button"
          className="mobile-music-btn"
          data-ui-sound={mobileMusicOpen ? 'close' : 'open'}
          onClick={() => {
            setMobileMusicOpen((prev) => !prev)
            setMobileAppsOpen(false)
          }}
          aria-label="Music player"
          aria-expanded={mobileMusicOpen}
        >
          <span className="mobile-music-icon" aria-hidden="true">♫</span>
          <span>{mobileMusicOpen ? 'Hide music' : 'Music'}</span>
        </button>
      </div>

      {mobileAppsOpen && (
        <div
          className="mobile-apps-overlay"
          role="dialog"
          aria-modal="true"
          aria-label="Applications"
          onClick={(e) => {
            if (e.target === e.currentTarget) setMobileAppsOpen(false)
          }}
        >
          <div className="mobile-apps-sheet">
            <div className="mobile-apps-header">
              <div className="mobile-apps-header-title">
                <span className="mobile-hamburger" aria-hidden="true">
                  <span />
                  <span />
                  <span />
                </span>
                <span>Applications</span>
              </div>
              <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
                {openWindows.length > 0 && (
                  <button
                    type="button"
                    className="btn btn-quiet"
                    data-ui-sound="close"
                    onClick={() => {
                      handleCloseAllWindows()
                      setMobileAppsOpen(false)
                    }}
                    style={{ fontSize: '12px', padding: '4px 10px' }}
                  >
                    Close all
                  </button>
                )}
                <button
                  type="button"
                  className="mobile-apps-close"
                  onClick={() => setMobileAppsOpen(false)}
                  aria-label="Close applications menu"
                >
                  ✕
                </button>
              </div>
            </div>

            <div className="mobile-apps-grid">
              {mobileApps.map((app) => (
                <button
                  key={app.id}
                  type="button"
                  className="mobile-app-item"
                  data-active={app.isOpen}
                  onClick={() => {
                    app.action()
                    setMobileAppsOpen(false)
                    setMobileMusicOpen(false)
                    requestAnimationFrame(() => {
                      window.scrollTo({ top: 0, behavior: 'smooth' })
                    })
                  }}
                >
                  <div className="mobile-app-icon-wrap">
                    {app.icon}
                    {'badge' in app && app.badge ? <em className="dock-badge">{app.badge}</em> : null}
                  </div>
                  <span className="mobile-app-title">{app.title}</span>
                  {app.isOpen && <span className="mobile-app-dot" />}
                </button>
              ))}
            </div>
          </div>
        </div>
      )}

      <MusicPlayer
        mobileOpen={mobileMusicOpen}
        onToggleMobile={() => setMobileMusicOpen((prev) => !prev)}
        showDefaultToggle={false}
      />
    </div>
  )
}
export default Shell
