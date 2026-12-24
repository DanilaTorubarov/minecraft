import { useEffect, useRef, useState, type RefObject } from 'react'
import { NavLink, Outlet, useLocation, useNavigate } from 'react-router'
import { useAuth } from '../lib/auth-context'
import ThemeControl from './ThemeControl'
import WallpaperControl from './WallpaperControl'
import LanguageControl from './LanguageControl'
import PerformanceControl from './PerformanceControl'
import SoundControl from './SoundControl'
import { useI18n } from '../lib/useI18n'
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
import movieIcon from '../assets/icons/vista-movie.png'
import firewallOnIcon from '../assets/icons/vista-firewall-on.png'
import firewallWarningIcon from '../assets/icons/vista-firewall-warning.png'
import minigamesIcon from '../assets/icons/minigames-gamepad.png'
import oxygenSettingsIcon from '../assets/icons/oxygen-settings.png'
import oxygenProfileIcon from '../assets/icons/oxygen-profile.png'
import oxygenProfilesManageIcon from '../assets/icons/oxygen-profiles-manage.png'
import oxygenNotificationsIcon from '../assets/icons/oxygen-notifications.png'
import oxygenCloseAllIcon from '../assets/icons/oxygen-close-all.png'
import MinigamesPage from '../pages/MinigamesPage'
import AdminPage from '../pages/AdminPage'
import ChatPage from '../pages/ChatPage'
import MapPage from '../pages/MapPage'
import ClanPage from '../pages/ClanPage'
import LeaderboardsPage from '../pages/LeaderboardsPage'
import ReportsPage from '../pages/ReportsPage'
import NewsPage from '../pages/NewsPage'
import stickyNotesIcon from '../assets/icons/vista-sticky-notes.png'
import PlayerProfilePage from '../pages/PlayerProfilePage'
import GuidePage from '../pages/GuidePage'
import TroutWindow from './TroutWindow'
import { dismissOnboardingBanner, readOnboardingState, writeOnboardingState } from '../lib/onboarding'
import { formatCoordinates, type MapFocusTarget } from '../lib/mapViews'
import {
  deleteNotification,
  getChatConversations,
  getNotifications,
  getParcels,
  getServerMaintenance,
  markNotificationsRead,
  setMyLocale,
  type NotificationItem,
  type ServerMaintenanceState,
  type TerritoryAlert,
} from '../lib/api'
import {
  advanceSecretTrigger,
} from '../lib/trout'
import { playSound } from '../lib/sounds'
import {
  countPendingParcels,
  countUnreadChats,
  countUnreadNotifications,
  dismissUrgentNotifications,
  formatBadgeCount,
  notificationTargetWindow,
  shouldPlayNotificationSound,
  toTerritoryAlert,
  visibleNotifications,
} from '../lib/notifications'
import { usePresence } from '../lib/usePresence'
import { displayPlayerName } from '../lib/playerName'
import {
  dismissAlert,
  localizeTerritoryAlert,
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
import { readOpenWindows, writeOpenWindows } from '../lib/desktopState'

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
  news: 0,
  player: 0,
  profile: 0,
  guide: 0,
  trout: 0,
  music: 0,
}

function Shell() {
  const { user, signOut } = useAuth()
  const { locale, setLocale, t } = useI18n()
  const navigate = useNavigate()
  useEffect(() => {
    document.documentElement.lang = locale
  }, [locale])
  const location = useLocation()
  const authPage =
    location.pathname === '/login' ||
    location.pathname === '/register' ||
    location.pathname === '/forgot-password'
  const [leaving, setLeaving] = useState(false)
  const [logoutError, setLogoutError] = useState('')
  const [openWindows, setOpenWindows] = useState<DesktopWindowId[]>(() =>
    authPage ? ['account'] : readOpenWindows(['account']),
  )
  useEffect(() => {
    if (!authPage) {
      writeOpenWindows(openWindows)
    }
  }, [authPage, openWindows])
  const [activations, setActivations] = useState<Record<DesktopWindowId, number>>(INITIAL_ACTIVATIONS)
  const marketDock = useRef<HTMLButtonElement>(null)
  const [inventoryLaunch, setInventoryLaunch] = useState<{ uuid: string; activation: number } | null>(null)
  const [profileTarget, setProfileTarget] = useState<{ identifier: string; activation: number } | null>(null)
  const [chatLaunch, setChatLaunch] = useState<{ id: string; activation: number } | null>(null)
  const [marketSearchLaunch, setMarketSearchLaunch] = useState<{ query: string; activation: number } | null>(null)
  const [reportPlayerLaunch, setReportPlayerLaunch] = useState<{ username: string; activation: number } | null>(null)
  const [mapFocusTarget, setMapFocusTarget] = useState<MapFocusTarget | null>(null)
  const [copiedAlertCoords, setCopiedAlertCoords] = useState(false)
  const [maintenance, setMaintenance] = useState<ServerMaintenanceState | null>(null)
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
  const newsOpen = isWindowOpen(openWindows, 'news')
  const playerOpen = isWindowOpen(openWindows, 'player')
  const profileOpen = isWindowOpen(openWindows, 'profile')
  const guideOpen = isWindowOpen(openWindows, 'guide')
  const troutOpen = isWindowOpen(openWindows, 'trout')
  const musicOpen = isWindowOpen(openWindows, 'music')
  const secretCaptionClicksRef = useRef<number[]>([])
  const [onboardingDismissed, setOnboardingDismissed] = useState<boolean>(
    () => readOnboardingState().bannerDismissed,
  )
  const [mobileAppsOpen, setMobileAppsOpen] = useState(false)
  const { stats, loadError, retry } = useStatistics(user?.id)
  const statsAccounts = stats?.accounts ?? []
  const [notifications, setNotifications] = useState<NotificationItem[]>([])
  const [notifOpen, setNotifOpen] = useState(false)
  const [profilesMenuOpen, setProfilesMenuOpen] = useState(false)
  const [markingAllRead, setMarkingAllRead] = useState(false)
  const [unreadChatCount, setUnreadChatCount] = useState(0)
  const [pendingParcelCount, setPendingParcelCount] = useState(0)
  const prevUnreadChatsRef = useRef<number | null>(null)
  const prevPendingParcelsRef = useRef<number | null>(null)
  const prevNotifUnreadRef = useRef<number | null>(null)
  const notifWrapRef = useRef<HTMLDivElement>(null)
  const profilesWrapRef = useRef<HTMLDivElement>(null)
  const [alertDismissed, setAlertDismissed] = useState<DismissedAlerts>(() => readDismissedAlerts())
  const [notifNow, setNotifNow] = useState<number>(() => Date.now())
  const alertDismissedRef = useRef<DismissedAlerts>(alertDismissed)
  useEffect(() => {
    alertDismissedRef.current = alertDismissed
  }, [alertDismissed])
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
    let active = true
    const pollMaintenance = async () => {
      try {
        const next = await getServerMaintenance()
        if (active) setMaintenance(next)
      } catch {
        // quiet failure
      }
    }
    void pollMaintenance()
    const timer = window.setInterval(() => {
      if (document.visibilityState === 'visible') void pollMaintenance()
    }, 45000)
    return () => {
      active = false
      window.clearInterval(timer)
    }
  }, [location.pathname])

  useEffect(() => {
    if (!user) {
      prevNotifUnreadRef.current = null
      return
    }
    let active = true
    const pollNotifications = async () => {
      if (document.visibilityState !== 'visible') return
      try {
        const feed = await getNotifications()
        if (!active) return
        const now = Date.now()
        const nextUnread = countUnreadNotifications(feed.items, alertDismissedRef.current, now)
        if (shouldPlayNotificationSound(prevNotifUnreadRef.current, nextUnread, notifOpen)) {
          playSound('done')
        }
        prevNotifUnreadRef.current = nextUnread
        setNotifNow(now)
        setNotifications(feed.items)
      } catch {
        // quiet failure
      }
    }
    void pollNotifications()
    const intervalMs = lowPerf ? 18000 : 5000
    const timer = window.setInterval(() => { void pollNotifications() }, intervalMs)
    const onFocus = () => { void pollNotifications() }
    window.addEventListener('focus', onFocus)
    document.addEventListener('visibilitychange', onFocus)
    return () => {
      active = false
      window.clearInterval(timer)
      window.removeEventListener('focus', onFocus)
      document.removeEventListener('visibilitychange', onFocus)
    }
  }, [user, lowPerf, notifOpen])

  const effectiveNotifications = user ? notifications : []
  const effectiveNotifOpen = user !== null && notifOpen
  const visibleNotifItems = visibleNotifications(effectiveNotifications, alertDismissed, notifNow)
  const unreadNotifCount = countUnreadNotifications(effectiveNotifications, alertDismissed, notifNow)
  const unreadNotifBadge = user ? formatBadgeCount(unreadNotifCount) : ''
  const activeAlerts = visibleNotifItems
    .filter((item) => item.urgent && !item.read)
    .map(toTerritoryAlert)
    .filter((alert): alert is TerritoryAlert => alert !== null)
  const topAlert = activeAlerts[0]
  const topAlertText = topAlert ? localizeTerritoryAlert(topAlert, locale) : null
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
  const newsDock = useRef<HTMLButtonElement>(null)
  const profileDock = useRef<HTMLButtonElement>(null)
  const guideDock = useRef<HTMLButtonElement>(null)
  const musicDock = useRef<HTMLButtonElement>(null)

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
  function openNews() { openWindow('news') }
  function openGuide() { openWindow('guide') }
  function openTrout() { openWindow('trout') }
  function openMusic() { openWindow('music') }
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
  function hideNews() { hideWindow('news', newsDock) }
  function hideGuide() { hideWindow('guide', guideDock) }
  function hideTrout() { hideWindow('trout') }
  function hideMusic() { hideWindow('music', musicDock) }
  function handleCaptionSecretClick() {
    const { nextTimestamps, triggered } = advanceSecretTrigger(secretCaptionClicksRef.current, Date.now(), 5, 2500)
    secretCaptionClicksRef.current = nextTimestamps
    if (triggered) {
      playSound('open')
      openTrout()
    }
  }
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
      setLogoutError(t('shell.logoutError'))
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

  useEffect(() => {
    if (!profilesMenuOpen) return
    const onKeyDown = (e: globalThis.KeyboardEvent) => {
      if (e.key === 'Escape') setProfilesMenuOpen(false)
    }
    const onPointerDown = (e: MouseEvent) => {
      if (profilesWrapRef.current && !profilesWrapRef.current.contains(e.target as Node)) {
        setProfilesMenuOpen(false)
      }
    }
    window.addEventListener('keydown', onKeyDown)
    window.addEventListener('mousedown', onPointerDown)
    return () => {
      window.removeEventListener('keydown', onKeyDown)
      window.removeEventListener('mousedown', onPointerDown)
    }
  }, [profilesMenuOpen])

  useEffect(() => {
    if (!notifOpen) return
    const onKeyDown = (e: globalThis.KeyboardEvent) => {
      if (e.key === 'Escape') setNotifOpen(false)
    }
    const onPointerDown = (e: MouseEvent) => {
      if (notifWrapRef.current && !notifWrapRef.current.contains(e.target as Node)) {
        setNotifOpen(false)
      }
    }
    window.addEventListener('keydown', onKeyDown)
    window.addEventListener('mousedown', onPointerDown)
    return () => {
      window.removeEventListener('keydown', onKeyDown)
      window.removeEventListener('mousedown', onPointerDown)
    }
  }, [notifOpen])

  function handleDeleteNotification(item: NotificationItem, now: number) {
    if (item.kind === 'fuel_low' || item.kind === 'breach') {
      setAlertDismissed((current) => {
        const next = dismissAlert(current, item.id, now)
        writeDismissedAlerts(next, now)
        return next
      })
    }
    setNotifications((current) => current.filter((entry) => entry.id !== item.id))
    void deleteNotification(item.id).catch(() => {})
  }

  function handleDismissNotification(item: NotificationItem, now: number) {
    setNotifNow(now)
    if (item.urgent) {
      setAlertDismissed((previous) => {
        const next = dismissAlert(previous, item.id, now)
        writeDismissedAlerts(next, now)
        return next
      })
    }
    setNotifications((current) =>
      current.map((entry) => (entry.id === item.id ? { ...entry, read: true } : entry)),
    )
    void markNotificationsRead(item.id).catch(() => {})
  }

  function handleOpenNotification(item: NotificationItem, now: number) {
    if (!item.read) {
      handleDismissNotification(item, now)
    }
    setNotifOpen(false)
    if (item.uuid) {
      openPlayer(item.uuid)
      return
    }
    const win = notificationTargetWindow(item.target_window)
    if (win) {
      if (win === 'player') {
        openPlayer()
      } else {
        openWindow(win)
      }
    }
  }

  function handleMarkAllNotificationsRead() {
    if (markingAllRead || unreadNotifCount === 0) return
    setMarkingAllRead(true)
    const now = Date.now()
    setNotifNow(now)
    setAlertDismissed((previous) => {
      const next = dismissUrgentNotifications(previous, notifications, now)
      writeDismissedAlerts(next, now)
      return next
    })
    setNotifications((current) => current.map((entry) => ({ ...entry, read: true })))
    void markNotificationsRead()
      .catch(() => {})
      .finally(() => { setMarkingAllRead(false) })
  }

  function notificationDisplay(item: NotificationItem): { title: string; message: string; kindLabel: string } {
    if (item.kind === 'fuel_low' || item.kind === 'breach') {
      const alert = toTerritoryAlert(item)
      const localized = alert ? localizeTerritoryAlert(alert, locale) : { title: item.title, message: item.message }
      return {
        title: localized.title,
        message: localized.message,
        kindLabel: t('notifications.kind.urgent'),
      }
    }
    const knownKind = ['mail', 'market', 'clan', 'report', 'broadcast', 'system'].includes(item.kind) ? item.kind : 'system'
    return {
      title: item.title,
      message: item.message,
      kindLabel: t(`notifications.kind.${knownKind}`),
    }
  }

  const unreadChatBadge = user ? formatBadgeCount(unreadChatCount) : ''
  const pendingParcelBadge = user ? formatBadgeCount(pendingParcelCount) : ''

  const mobileApps = [
    {
      id: 'account',
      title: t('app.account'),
      icon: <img src={getStartedIcon} alt="" />,
      isOpen: accountOpen,
      windowId: 'account-window',
      action: openAccount,
    },
    {
      id: 'stats',
      title: t('app.stats'),
      icon: <img src={perfCenterIcon} alt="" />,
      isOpen: statsOpen,
      windowId: 'stats-window',
      action: openStats,
    },
    {
      id: 'leaderboards',
      title: t('app.leaderboards'),
      icon: <img src={bookIcon} alt="" />,
      isOpen: leaderboardsOpen,
      windowId: 'leaderboards-window',
      action: openLeaderboards,
    },
    {
      id: 'profile',
      title: t('app.profile'),
      icon: <img src={collabIcon} alt="" />,
      isOpen: profileOpen,
      windowId: 'profile-window',
      action: () => openProfile(),
    },
    {
      id: 'casino',
      title: t('app.casino'),
      icon: <img src={minigamesIcon} alt="" />,
      isOpen: casinoOpen,
      windowId: 'casino-window',
      action: openCasino,
    },
    {
      id: 'market',
      title: t('app.market'),
      icon: <img src={marketplaceIcon} alt="" />,
      isOpen: marketOpen,
      windowId: 'marketplace-window',
      action: openMarket,
    },
    {
      id: 'chat',
      title: t('app.chatWindow'),
      icon: <img src={messengerIcon} alt="" />,
      badge: unreadChatBadge,
      isOpen: chatOpen,
      windowId: 'chat-window',
      action: openChat,
    },
    {
      id: 'reports',
      title: t('app.reports'),
      icon: <img src={warningIcon} alt="" />,
      isOpen: reportsOpen,
      windowId: 'reports-window',
      action: openReports,
    },
    {
      id: 'news',
      title: t('app.news'),
      icon: <img src={stickyNotesIcon} alt="" />,
      isOpen: newsOpen,
      windowId: 'news-window',
      action: openNews,
    },
    {
      id: 'map',
      title: t('app.map'),
      icon: <img src={globeIcon} alt="" />,
      isOpen: mapOpen,
      windowId: 'map-window',
      action: openMap,
    },
    {
      id: 'clan',
      title: t('app.clan'),
      icon: <img src={netcenterIcon} alt="" />,
      isOpen: clanOpen,
      windowId: 'clan-window',
      action: openClan,
    },
    {
      id: 'player',
      title: t('app.player'),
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
      title: t('app.settings'),
      icon: <img src={personalizationIcon} alt="" />,
      isOpen: settingsOpen,
      windowId: 'settings-window',
      action: openSettings,
    },
    {
      id: 'guide',
      title: t('app.guide'),
      icon: <img src={guideIcon} alt="" />,
      isOpen: guideOpen,
      windowId: 'guide-window',
      action: openGuide,
    },
    {
      id: 'music',
      title: t('nav.music'),
      icon: <img src={movieIcon} alt="" />,
      isOpen: musicOpen,
      windowId: 'music-window',
      action: openMusic,
    },
    ...(user?.is_admin || user?.is_moderator
      ? [
          {
            id: 'admin',
            title: user?.is_admin ? t('app.admin') : t('admin.modPanel.dock'),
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
      }}>{t('shell.skipToContent')}</a>
      <header className="desktop-menubar">
        <div className="desktop-menubar-left" style={{ display: 'flex', alignItems: 'center', gap: '8px', minWidth: 0 }}>
          <button className="desktop-brand" data-ui-sound={accountOpen ? 'click' : 'open'} onClick={openAccount}><img src={globeIcon} alt="" /><strong className="brand-wordmark">Oasis <span>Aero</span></strong></button>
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
                  ? t('shell.playerPresenceClick', {
                      name: displayPlayerName(presence.in_game_account.username),
                      label: t(`status.${presence.in_game_account.status}`),
                    })
                  : t('shell.presenceClick', { label: t(`status.${presence.user_status}`) })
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
                  ? `${displayPlayerName(presence.in_game_account.username)}: ${t(`status.${presence.in_game_account.status}`)}`
                  : t(`status.${presence.user_status}`)}
              </span>
            </button>
          )}
        </div>
        <div className="desktop-menubar-right">
        {activeAlerts.length > 0 && (
          <button
            type="button"
            className="desktop-menu-alert-badge"
            onClick={() => {
              const targetUuid = activeAlerts[0]?.uuid
              if (targetUuid) openPlayer(targetUuid)
            }}
            title={t('shell.alertTooltip')}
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
            <span>{activeAlerts.length === 1 ? t('alerts.badgeSingle') : t('alerts.badge', { count: activeAlerts.length })}</span>
          </button>
        )}
        <span className="desktop-menu-caption" onClick={handleCaptionSecretClick}>{t('brand.caption')}</span>
        {user !== null && (
          <div className="notification-bell-wrap" ref={notifWrapRef}>
            <button
              type="button"
              className="notification-bell-btn"
              data-unread={unreadNotifCount > 0 ? 'true' : 'false'}
              aria-haspopup="dialog"
              aria-expanded={effectiveNotifOpen}
              aria-label={
                unreadNotifCount > 0
                  ? t('notifications.tooltipUnread', { count: unreadNotifCount })
                  : t('notifications.tooltip')
              }
              title={
                unreadNotifCount > 0
                  ? t('notifications.tooltipUnread', { count: unreadNotifCount })
                  : t('notifications.tooltip')
              }
              onClick={() => {
                playSound('click')
                setNotifOpen((open) => !open)
              }}
            >
              <img src={oxygenNotificationsIcon} alt="" style={{ width: 16, height: 16, objectFit: 'contain' }} />
              {unreadNotifBadge && (
                <span className="notification-bell-badge" aria-hidden="true">
                  {unreadNotifBadge}
                </span>
              )}
            </button>
            {effectiveNotifOpen && (
              <div
                className="notification-dropdown"
                role="dialog"
                aria-label={t('notifications.title')}
              >
                <div className="notification-dropdown-header">
                  <h2 className="notification-dropdown-title">{t('notifications.title')}</h2>
                  <button
                    type="button"
                    className="notification-mark-all"
                    disabled={markingAllRead || unreadNotifCount === 0}
                    onClick={handleMarkAllNotificationsRead}
                  >
                    {markingAllRead ? t('notifications.markingAllRead') : t('notifications.markAllRead')}
                  </button>
                </div>
                <div className="notification-dropdown-list">
                  {visibleNotifItems.length === 0 ? (
                    <p className="notification-empty">{t('notifications.empty')}</p>
                  ) : (
                    visibleNotifItems.map((item) => {
                      const display = notificationDisplay(item)
                      return (
                        <div
                          key={item.id}
                          className="notification-item"
                          data-read={item.read ? 'true' : 'false'}
                          data-urgent={item.urgent ? 'true' : 'false'}
                        >
                          <button
                            type="button"
                            className="notification-item-main"
                            onClick={() => handleOpenNotification(item, Date.now())}
                          >
                            <span className="notification-item-head">
                              <span className="notification-kind-pill">{display.kindLabel}</span>
                              <span className="notification-item-title">{display.title}</span>
                            </span>
                            <span className="notification-item-body">{display.message}</span>
                          </button>
                          <div className="notification-item-actions">
                            <button
                              type="button"
                              className="notification-dismiss-btn"
                              title={t('notifications.deleteItem')}
                              aria-label={t('notifications.deleteItem')}
                              onClick={(event) => {
                                event.stopPropagation()
                                handleDeleteNotification(item, Date.now())
                              }}
                            >
                              ×
                            </button>
                          </div>
                        </div>
                      )
                    })
                  )}
                </div>
              </div>
            )}
          </div>
        )}
        <button
          type="button"
          className="menu-logout menu-lang-btn"
          onClick={() => {
            const next = locale === 'ru' ? 'en' : 'ru'
            playSound('click')
            setLocale(next)
            if (user) {
              void setMyLocale(next).catch(() => {})
            }
          }}
          title={t('settings.languageLabel')}
          aria-label={t('settings.languageLabel')}
          style={{ minWidth: 38, fontWeight: 700 }}
        >
          {locale.toUpperCase()}
        </button>
        {openWindows.length > 0 && (
          <button
            type="button"
            className="menu-logout menu-close-all"
            data-ui-sound="close"
            onClick={handleCloseAllWindows}
            title={t('nav.closeAll')}
            style={{ whiteSpace: 'nowrap', display: 'inline-flex', alignItems: 'center', gap: 5 }}
          >
            <img src={oxygenCloseAllIcon} alt="" style={{ width: 14, height: 14, objectFit: 'contain' }} />
            <span>{t('nav.closeAll')}</span>
          </button>
        )}
        {user !== null && (
          <div ref={profilesWrapRef} className="menu-profiles-wrap" style={{ position: 'relative' }}>
            <button
              type="button"
              className="menu-logout menu-profiles-btn"
              aria-haspopup="menu"
              aria-expanded={profilesMenuOpen}
              onClick={() => {
                playSound('click')
                setProfilesMenuOpen((open) => !open)
              }}
              style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}
            >
              <img src={oxygenProfileIcon} alt="" style={{ width: 15, height: 15, objectFit: 'contain' }} />
              <span className="menu-profiles-label">{locale === 'en' ? 'Profiles' : 'Профили'}</span>
              <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <path d="M3 4.5l3 3 3-3" />
              </svg>
            </button>
            {profilesMenuOpen && (
              <div
                className="menu-profiles-dropdown"
                role="menu"
                aria-label={locale === 'en' ? 'Profiles' : 'Профили'}
                style={{
                  position: 'absolute',
                  top: 'calc(100% + 6px)',
                  right: 0,
                  minWidth: 210,
                  padding: '6px',
                  borderRadius: 10,
                  background: 'var(--surface)',
                  border: '1px solid var(--frame)',
                  boxShadow: '0 14px 30px rgba(2, 6, 23, 0.35)',
                  backdropFilter: 'blur(20px) saturate(145%)',
                  display: 'flex',
                  flexDirection: 'column',
                  gap: 4,
                  zIndex: 10020,
                }}
              >
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    playSound('open')
                    setProfilesMenuOpen(false)
                    openPlayer()
                  }}
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    gap: 8,
                    padding: '7px 10px',
                    borderRadius: 6,
                    border: 'none',
                    background: 'transparent',
                    color: 'var(--text)',
                    fontSize: 13,
                    fontWeight: 600,
                    cursor: 'pointer',
                    textAlign: 'left',
                    width: '100%',
                  }}
                >
                  <img src={oxygenProfilesManageIcon} alt="" style={{ width: 18, height: 18, objectFit: 'contain', flexShrink: 0 }} />
                  <span>{locale === 'en' ? 'Manage Profiles' : 'Управление профилями'}</span>
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    playSound('open')
                    setProfilesMenuOpen(false)
                    openSettings()
                  }}
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    gap: 8,
                    padding: '7px 10px',
                    borderRadius: 6,
                    border: 'none',
                    background: 'transparent',
                    color: 'var(--text)',
                    fontSize: 13,
                    fontWeight: 600,
                    cursor: 'pointer',
                    textAlign: 'left',
                    width: '100%',
                  }}
                >
                  <img src={oxygenSettingsIcon} alt="" style={{ width: 18, height: 18, objectFit: 'contain', flexShrink: 0 }} />
                  <span>{t('app.settings')}</span>
                </button>
                <div style={{ height: 1, background: 'var(--frame)', margin: '2px 4px' }} />
                <button
                  type="button"
                  role="menuitem"
                  disabled={leaving}
                  onClick={() => {
                    setProfilesMenuOpen(false)
                    void handleSignOut()
                  }}
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    gap: 8,
                    padding: '7px 10px',
                    borderRadius: 6,
                    border: 'none',
                    background: 'transparent',
                    color: '#ef4444',
                    fontSize: 13,
                    fontWeight: 700,
                    cursor: leaving ? 'default' : 'pointer',
                    textAlign: 'left',
                    width: '100%',
                  }}
                >
                  <span>{leaving ? t('nav.loggingOut') : t('nav.logout')}</span>
                </button>
              </div>
            )}
          </div>
        )}
        </div>
      </header>

      <div className="desktop-stage">
        {maintenance?.enabled && (
          <div
            role="status"
            style={{
              position: 'fixed',
              top: '52px',
              left: '50%',
              transform: 'translateX(-50%)',
              zIndex: 9998,
              maxWidth: 'min(92vw, 540px)',
              background: 'var(--content-glass)',
              backdropFilter: 'blur(24px) saturate(145%)',
              border: '1px solid rgba(245, 158, 11, 0.55)',
              borderRadius: '10px',
              padding: '8px 14px',
              boxShadow: '0 8px 24px rgba(0, 0, 0, 0.25)',
              display: 'flex',
              alignItems: 'center',
              gap: '10px',
              fontSize: '12px',
            }}
          >
            <img src={warningIcon} alt="" style={{ width: '16px', height: '16px', flexShrink: 0 }} />
            <div>
              <strong style={{ color: '#f59e0b', marginRight: 6 }}>{t('maintenance.bannerTitle')}:</strong>
              <span>{maintenance.message || t('maintenance.bannerDefault')}</span>
            </div>
          </div>
        )}
        {topAlert && topAlertText && (
          <aside
            className="territory-alert-toast"
            role="alert"
            style={{
              position: 'fixed',
              top: '52px',
              right: '20px',
              zIndex: 9999,
              width: 'min(340px, calc(100vw - 24px))',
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
                <span>{topAlertText.title}</span>
              </div>
              <button
                type="button"
                className="btn btn-quiet"
                onClick={() => {
                  const alert = topAlert
                  const now = Date.now()
                  setNotifNow(now)
                  setAlertDismissed((previous) => {
                    const next = dismissAlert(previous, alert.id, now)
                    writeDismissedAlerts(next, now)
                    return next
                  })
                  setNotifications((current) =>
                    current.map((entry) => (entry.id === alert.id ? { ...entry, read: true } : entry)),
                  )
                  void markNotificationsRead(alert.id).catch(() => {})
                }}
                style={{ fontSize: '11px', padding: '2px 6px' }}
              >
                {t('alerts.dismiss')}
              </button>
            </div>
            <p style={{ margin: 0, fontSize: '12px', lineHeight: 1.4, color: 'var(--text)' }}>
              {topAlertText.message}
            </p>
            <div style={{ display: 'flex', flexWrap: 'wrap', justifyContent: 'flex-end', gap: '8px', marginTop: '4px' }}>
              {topAlert.x !== undefined && topAlert.z !== undefined && (
                <>
                  <button
                    type="button"
                    className="btn btn-quiet"
                    onClick={() => {
                      const a = topAlert
                      void navigator.clipboard.writeText(formatCoordinates(a.x!, a.y ?? 70, a.z!))
                        .then(() => {
                          setCopiedAlertCoords(true)
                          window.setTimeout(() => setCopiedAlertCoords(false), 1800)
                        })
                        .catch(() => {})
                    }}
                    style={{ fontSize: '12px', padding: '4px 8px' }}
                  >
                    {copiedAlertCoords ? t('alerts.copied') : t('alerts.copyCoords')}
                  </button>
                  <button
                    type="button"
                    className="btn btn-secondary"
                    onClick={() => {
                      const a = topAlert
                      openMapAt({ world: a.world, x: a.x!, y: a.y ?? 70, z: a.z!, label: topAlertText.title })
                    }}
                    style={{ fontSize: '12px', padding: '4px 8px' }}
                  >
                    {t('alerts.showOnMap')}
                  </button>
                </>
              )}
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => {
                  openPlayer(topAlert.uuid)
                }}
                style={{ fontSize: '12px', padding: '4px 10px' }}
              >
                {t('alerts.openPlayer')}
              </button>
            </div>
          </aside>
        )}
        {openWindows.length === 0 && (
          <section className="mobile-empty-stage" aria-label={t('nav.applications')}>
            <div className="mobile-apps-header">
              <div className="mobile-apps-header-title">
                <span>{t('nav.applications')}</span>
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
                </button>
              ))}
            </div>
          </section>
        )}
        <DesktopWindow id="account-window" title={t('app.account')} icon={getStartedIcon} open={accountOpen} activation={activations.account} active={active === 'account'} zIndex={10 + Math.max(0, openWindows.indexOf('account'))} onFocus={() => focusWindow('account')} onClose={hideAccount} onMinimize={hideAccount}>
          <div className="account-toolbar">
            <span>{user === null ? t('account.welcomeTitle') : t('account.identityTitle')}</span>
            <nav className="nav" aria-label={t('app.account')}>
              {user === null ? <><NavLink to="/register" className="btn btn-quiet">{t('account.register')}</NavLink><NavLink to="/login" className="btn btn-quiet">{t('account.login')}</NavLink></> : <><NavLink to="/cabinet" end className="btn btn-quiet">{t('account.overview')}</NavLink><NavLink to="/cabinet/security" className="btn btn-quiet">{t('account.security')}</NavLink></>}
            </nav>
          </div>
          <div className={`workspace ${authPage ? 'workspace-auth' : ''}`}>
            {authPage && <aside className="welcome-scene" aria-label={t('account.welcomeTitle')}>
              <img className="welcome-icon" src={globeIcon} alt="" />
              <div><h2>{t('account.sceneTitle')}</h2><p>{t('account.sceneBody')}</p></div>
              <div className="scene-caption"><img src={firewallOnIcon} alt="" /><div><strong>{t('account.sceneSecurityTitle')}</strong><span>{t('account.sceneSecurityBody')}</span></div></div>
            </aside>}
            <main className="main" id="main-content" tabIndex={-1}>
              {user !== null && stats !== null && statsAccounts.length === 0 && !onboardingDismissed && (
                <div
                  className="note"
                  role="region"
                  aria-label={t('app.guideWindow')}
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
                      <strong>{t('account.onboardingTitle')}</strong>{' '}
                      <span>{t('account.onboardingBody')}</span>
                    </div>
                  </div>
                  <div style={{ display: 'flex', gap: 8 }}>
                    <button type="button" className="btn btn-primary" onClick={openGuide}>
                      {t('account.onboardingOpen')}
                    </button>
                    <button
                      type="button"
                      className="btn btn-quiet"
                      onClick={() => {
                        setOnboardingDismissed(true)
                        writeOnboardingState(dismissOnboardingBanner(readOnboardingState()))
                      }}
                    >
                      {t('account.onboardingDismiss')}
                    </button>
                  </div>
                </div>
              )}
              {logoutError !== '' && <p className="note" data-tone="error" role="alert">{logoutError}</p>}
              <Outlet context={{ openPlayer, openProfile }} />
            </main>
          </div>
        </DesktopWindow>
        <DesktopWindow id="stats-window" title={t('app.stats')} icon={perfCenterIcon} kind="stats" open={statsOpen} activation={activations.stats} active={active === 'stats'} zIndex={10 + Math.max(0, openWindows.indexOf('stats'))} onFocus={() => focusWindow('stats')} onClose={hideStats} onMinimize={hideStats}>
          <div className="workspace stats-workspace">
            <main className="main" id="stats-content">
              {user === null ? (
                <div className="note">
                  <p>{t('shell.statsLoginPrompt')}</p>
                  <button
                    type="button"
                    className="btn"
                    onClick={() => { navigate('/login', { replace: true }); openAccount() }}
                  >
                    {t('account.login')}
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
        <DesktopWindow id="marketplace-window" title={t('app.market')} icon={marketplaceIcon} kind="marketplace" open={marketOpen} activation={activations.market} active={active === 'market'} zIndex={10 + Math.max(0, openWindows.indexOf('market'))} onFocus={() => focusWindow('market')} onClose={hideMarket} onMinimize={hideMarket}>
          <div className="workspace stats-workspace"><main className="main">
            {user === null ? <div className="note"><p>{t('shell.marketLoginPrompt')}</p><button className="btn" onClick={() => { navigate('/login'); openAccount() }}>{t('account.login')}</button></div>
              : <MarketplacePage key={user.id} visible={marketOpen} accounts={statsAccounts} onOpenInventory={openInventory} initialSearch={marketSearchLaunch} onOpenProfile={openProfile} />}
          </main></div>
        </DesktopWindow>
        <DesktopWindow id="casino-window" title={t('app.casino')} icon={minigamesIcon} kind="casino" open={casinoOpen} activation={activations.casino} active={active === 'casino'} zIndex={10 + Math.max(0, openWindows.indexOf('casino'))} onFocus={() => focusWindow('casino')} onClose={hideCasino} onMinimize={hideCasino}>
          <div className="workspace stats-workspace">
            <main className="main" id="casino-content">
              <MinigamesPage onGoToAccount={() => { navigate(user === null ? '/login' : '/cabinet', { replace: true }); openAccount() }} />
            </main>
          </div>
        </DesktopWindow>
        <DesktopWindow key={`player-controls-${user?.id ?? 'guest'}`} id="player-controls-window" title={t('app.player')} icon={pcIcon} kind="player" zIndex={10 + Math.max(0, openWindows.indexOf('player'))}
          titleContent={selectedPlayer ? <span className="player-account-picker"><PlayerHead username={selectedPlayer.username} textureHash={selectedPlayer.skin_hash} /><select aria-label={t('shell.playerAccountPicker')} value={selectedPlayer.uuid} onChange={(event) => { if (user) setPlayerSelection({ userId: user.id, uuid: event.target.value }) }}>
            {statsAccounts.map((account) => <option key={account.uuid} value={account.uuid}>{displayPlayerName(account.username)}</option>)}
          </select></span> : undefined}
          open={playerOpen} activation={activations.player} active={active === 'player'}
          onFocus={() => focusWindow('player')} onClose={hidePlayer} onMinimize={hidePlayer}>
          {user === null ? <div className="workspace stats-workspace"><main className="main"><div className="note"><p>{t('shell.playerLoginPrompt')}</p><button className="btn" onClick={() => { navigate('/login'); openAccount() }}>{t('account.login')}</button></div></main></div>
            : selectedPlayer ? statsAccounts.map((account) => <div key={`${user.id}-${account.uuid}`} className="player-account-content" hidden={account.uuid !== selectedPlayer.uuid}>
              <PlayerApp inventoryLaunch={inventoryLaunch?.uuid === account.uuid ? inventoryLaunch.activation : 0} account={account} stats={stats} loadError={loadError} onRetry={retry} onSelectAccount={openPlayer} open={playerOpen && account.uuid === selectedPlayer.uuid}
                onGoToAccount={() => { navigate('/cabinet', { replace: true }); openAccount() }}
                onOpenMarketplace={openMarket}
                onOpenMarketplaceSeller={openMarketplaceSeller}
                onOpenChatConversation={openChatConversation}
                onOpenReportPlayer={openReportPlayer}
                onOpenMapAt={openMapAt} />
            </div>)
            : <div className="workspace stats-workspace"><main className="main">{loadError ? <div className="note" data-tone="error" role="alert"><p>{loadError}</p><button className="btn" onClick={retry}>{t('shell.retryPlayers')}</button></div>
              : stats === null ? <p className="loading">{t('shell.loadingPlayers')}</p>
              : <div className="note"><p>{t('shell.linkPrompt')}</p><button className="btn" onClick={() => { navigate('/cabinet'); openAccount() }}>{t('shell.linkBtn')}</button></div>}</main></div>}
        </DesktopWindow>
        <DesktopWindow id="settings-window" title={t('app.settings')} icon={personalizationIcon} kind="settings" open={settingsOpen} activation={activations.settings} active={active === 'settings'} zIndex={10 + Math.max(0, openWindows.indexOf('settings'))} onFocus={() => focusWindow('settings')} onClose={hideSettings} onMinimize={hideSettings}>
          <div className="settings-content">
            <div className="settings-heading"><img src={personalizationIcon} alt="" /><div><h1>{t('settings.title')}</h1><p>{t('settings.subtitle')}</p></div></div>
            <div className="settings-grid">
              <div className="settings-col">
                <section className="settings-appearance" aria-labelledby="appearance-heading"><h2 id="appearance-heading">{t('settings.appearance')}</h2><p>{t('settings.appearanceDesc')}</p><ThemeControl /></section>
                <section className="settings-appearance" aria-labelledby="wallpaper-heading"><h2 id="wallpaper-heading">{t('settings.wallpaper')}</h2><p>{t('settings.wallpaperDesc')}</p><WallpaperControl /></section>
              </div>
              <div className="settings-col">
                <section className="settings-appearance" aria-labelledby="language-heading"><h2 id="language-heading">{t('settings.language')}</h2><p>{t('settings.languageDesc')}</p><LanguageControl /></section>
                <section className="settings-appearance" aria-labelledby="sound-heading"><h2 id="sound-heading">{t('settings.sound')}</h2><p>{t('settings.soundDesc')}</p><SoundControl /></section>
                <section className="settings-appearance" aria-labelledby="performance-heading"><h2 id="performance-heading">{t('settings.performance')}</h2><p>{t('settings.performanceDesc')}</p><PerformanceControl /></section>
              </div>
            </div>
            <p className="settings-footnote">{t('settings.footnote')}</p>
          </div>
        </DesktopWindow>
        {(user?.is_admin || user?.is_moderator) && (
          <DesktopWindow
            id="admin-window"
            title={user?.is_admin ? t('app.admin') : t('admin.modPanel.title')}
            icon={adminIcon}
            kind="admin"
            open={adminOpen}
            activation={activations.admin}
            active={active === 'admin'}
            zIndex={10 + Math.max(0, openWindows.indexOf('admin'))}
            onFocus={() => focusWindow('admin')}
            onClose={hideAdmin}
            onMinimize={hideAdmin}
          >
            <AdminPage visible={adminOpen} />
          </DesktopWindow>
        )}
        <DesktopWindow id="chat-window" title={t('app.chatWindow')} icon={messengerIcon} kind="chat" open={chatOpen} activation={activations.chat} active={active === 'chat'} zIndex={10 + Math.max(0, openWindows.indexOf('chat'))} onFocus={() => focusWindow('chat')} onClose={hideChat} onMinimize={hideChat}>
          <ChatPage visible={chatOpen} onOpenAccount={openAccount} initialConversation={chatLaunch} onOpenProfile={openProfile} />
        </DesktopWindow>
        <DesktopWindow id="reports-window" title={t('app.reports')} icon={warningIcon} kind="reports" open={reportsOpen} activation={activations.reports} active={active === 'reports'} zIndex={10 + Math.max(0, openWindows.indexOf('reports'))} onFocus={() => focusWindow('reports')} onClose={hideReports} onMinimize={hideReports}>
          <ReportsPage key={user?.id ?? 'guest'} onOpenAccount={() => { if (user === null) navigate('/login', { replace: true }); openAccount() }} initialPlayerTarget={reportPlayerLaunch} />
        </DesktopWindow>
        <DesktopWindow id="news-window" title={t('app.news')} icon={stickyNotesIcon} kind="news" open={newsOpen} activation={activations.news} active={active === 'news'} zIndex={10 + Math.max(0, openWindows.indexOf('news'))} onFocus={() => focusWindow('news')} onClose={hideNews} onMinimize={hideNews}>
          <NewsPage />
        </DesktopWindow>
        <DesktopWindow id="map-window" title={t('app.mapWindow')} icon={globeIcon} kind="map" open={mapOpen} activation={activations.map} active={active === 'map'} zIndex={10 + Math.max(0, openWindows.indexOf('map'))} onFocus={() => focusWindow('map')} onClose={hideMap} onMinimize={hideMap}>
          <MapPage visible={mapOpen} focusTarget={mapFocusTarget} />
        </DesktopWindow>
        <DesktopWindow id="clan-window" title={t('app.clanWindow')} icon={netcenterIcon} kind="clan" open={clanOpen} activation={activations.clan} active={active === 'clan'} zIndex={10 + Math.max(0, openWindows.indexOf('clan'))} onFocus={() => focusWindow('clan')} onClose={hideClan} onMinimize={hideClan}>
          <ClanPage visible={clanOpen} onOpenMap={openMap} onOpenProfile={openProfile} />
        </DesktopWindow>
        <DesktopWindow id="leaderboards-window" title={t('app.leaderboards')} icon={bookIcon} kind="leaderboards" open={leaderboardsOpen} activation={activations.leaderboards} active={active === 'leaderboards'} zIndex={10 + Math.max(0, openWindows.indexOf('leaderboards'))} onFocus={() => focusWindow('leaderboards')} onClose={hideLeaderboards} onMinimize={hideLeaderboards}>
          <LeaderboardsPage visible={leaderboardsOpen} onOpenPlayer={(uuid) => openPlayer(uuid)} onOpenProfile={openProfile} linkedUuids={statsAccounts.map((a) => a.uuid)} />
        </DesktopWindow>
        <DesktopWindow id="profile-window" title={t('app.profile')} icon={collabIcon} kind="profile" open={profileOpen} activation={activations.profile} active={active === 'profile'} zIndex={10 + Math.max(0, openWindows.indexOf('profile'))} onFocus={() => focusWindow('profile')} onClose={hideProfile} onMinimize={hideProfile}>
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
        <DesktopWindow id="guide-window" title={t('app.guideWindow')} icon={guideIcon} kind="guide" open={guideOpen} activation={activations.guide} active={active === 'guide'} zIndex={10 + Math.max(0, openWindows.indexOf('guide'))} onFocus={() => focusWindow('guide')} onClose={hideGuide} onMinimize={hideGuide}>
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
        <DesktopWindow
          id="trout-window"
          title={t('trout.windowTitle')}
          icon={globeIcon}
          kind="trout"
          open={troutOpen}
          activation={activations.trout}
          active={active === 'trout'}
          onFocus={() => focusWindow('trout')}
          onClose={hideTrout}
          onMinimize={hideTrout}
        >
          <TroutWindow visible={troutOpen} />
        </DesktopWindow>
        <DesktopWindow
          id="music-window"
          title={t('nav.music')}
          icon={movieIcon}
          kind="music"
          open={musicOpen}
          activation={activations.music}
          active={active === 'music'}
          onFocus={() => focusWindow('music')}
          onClose={hideMusic}
          onMinimize={hideMusic}
        >
          <MusicPlayer embedded />
        </DesktopWindow>
      </div>
      <nav className="desktop-dock" aria-label={t('shell.dockNav')}>
        <button ref={accountDock} className="dock-app" data-ui-sound={accountOpen ? active === 'account' ? 'close' : 'click' : 'open'} onClick={accountOpen && active === 'account' ? hideAccount : openAccount} aria-controls="account-window" aria-expanded={accountOpen} data-open={accountOpen}><img src={getStartedIcon} alt="" /><span>{t('app.account')}</span></button>
        <button ref={statsDock} className="dock-app" data-ui-sound={statsOpen ? active === 'stats' ? 'close' : 'click' : 'open'} onClick={statsOpen && active === 'stats' ? hideStats : openStats} aria-controls="stats-window" aria-expanded={statsOpen} data-open={statsOpen}><img src={perfCenterIcon} alt="" /><span>{t('app.stats')}</span></button>
        <button ref={leaderboardsDock} className="dock-app" data-ui-sound={leaderboardsOpen ? active === 'leaderboards' ? 'close' : 'click' : 'open'} onClick={leaderboardsOpen && active === 'leaderboards' ? hideLeaderboards : openLeaderboards} aria-controls="leaderboards-window" aria-expanded={leaderboardsOpen} data-open={leaderboardsOpen}><img src={bookIcon} alt="" /><span>{t('app.leaderboards')}</span></button>
        <button ref={profileDock} className="dock-app" data-ui-sound={profileOpen ? active === 'profile' ? 'close' : 'click' : 'open'} onClick={profileOpen && active === 'profile' ? hideProfile : () => openProfile()} aria-controls="profile-window" aria-expanded={profileOpen} data-open={profileOpen}><img src={collabIcon} alt="" /><span>{t('app.profile')}</span></button>
        <button ref={casinoDock} className="dock-app" data-ui-sound={casinoOpen ? active === 'casino' ? 'close' : 'click' : 'open'} onClick={casinoOpen && active === 'casino' ? hideCasino : openCasino} aria-controls="casino-window" aria-expanded={casinoOpen} data-open={casinoOpen}><img src={minigamesIcon} alt="" /><span>{t('app.casino')}</span></button>
        <button ref={marketDock} className="dock-app" data-ui-sound={marketOpen ? active === 'market' ? 'close' : 'click' : 'open'} onClick={marketOpen && active === 'market' ? hideMarket : openMarket} aria-controls="marketplace-window" aria-expanded={marketOpen} data-open={marketOpen}><img src={marketplaceIcon} alt="" /><span>{t('app.market')}</span></button>
        <button ref={chatDock} className="dock-app" data-ui-sound={chatOpen ? active === 'chat' ? 'close' : 'click' : 'open'} onClick={chatOpen && active === 'chat' ? hideChat : openChat} aria-controls="chat-window" aria-expanded={chatOpen} data-open={chatOpen} title={unreadChatBadge ? `${unreadChatCount}` : t('app.chat')}><img src={messengerIcon} alt="" />{unreadChatBadge && <em className="dock-badge">{unreadChatBadge}</em>}<span>{t('app.chat')}</span></button>
        <button ref={reportsDock} className="dock-app" data-ui-sound={reportsOpen ? active === 'reports' ? 'close' : 'click' : 'open'} onClick={reportsOpen && active === 'reports' ? hideReports : openReports} aria-controls="reports-window" aria-expanded={reportsOpen} data-open={reportsOpen}><img src={warningIcon} alt="" /><span>{t('app.reports')}</span></button>
        <button ref={newsDock} className="dock-app" data-ui-sound={newsOpen ? active === 'news' ? 'close' : 'click' : 'open'} onClick={newsOpen && active === 'news' ? hideNews : openNews} aria-controls="news-window" aria-expanded={newsOpen} data-open={newsOpen}><img src={stickyNotesIcon} alt="" /><span>{t('app.news')}</span></button>
        <button ref={mapDock} className="dock-app" data-ui-sound={mapOpen ? active === 'map' ? 'close' : 'click' : 'open'} onClick={mapOpen && active === 'map' ? hideMap : openMap} aria-controls="map-window" aria-expanded={mapOpen} data-open={mapOpen}><img src={globeIcon} alt="" /><span>{t('app.map')}</span></button>
        <button ref={clanDock} className="dock-app" data-ui-sound={clanOpen ? active === 'clan' ? 'close' : 'click' : 'open'} onClick={clanOpen && active === 'clan' ? hideClan : openClan} aria-controls="clan-window" aria-expanded={clanOpen} data-open={clanOpen}><img src={netcenterIcon} alt="" /><span>{t('app.clan')}</span></button>
        {(user?.is_admin || user?.is_moderator) && (
          <button ref={adminDock} className="dock-app" data-ui-sound={adminOpen ? active === 'admin' ? 'close' : 'click' : 'open'} onClick={adminOpen && active === 'admin' ? hideAdmin : openAdmin} aria-controls="admin-window" aria-expanded={adminOpen} data-open={adminOpen}><img src={adminIcon} alt="" /><span>{user?.is_admin ? t('app.admin') : t('admin.modPanel.dock')}</span></button>
        )}
        <span className="dock-divider" />
        <button ref={guideDock} className="dock-app" data-ui-sound={guideOpen ? active === 'guide' ? 'close' : 'click' : 'open'} onClick={guideOpen && active === 'guide' ? hideGuide : openGuide} aria-controls="guide-window" aria-expanded={guideOpen} data-open={guideOpen}><img src={guideIcon} alt="" /><span>{t('app.guide')}</span></button>
        <button ref={musicDock} className="dock-app" data-ui-sound={musicOpen ? active === 'music' ? 'close' : 'click' : 'open'} onClick={musicOpen && active === 'music' ? hideMusic : openMusic} aria-controls="music-window" aria-expanded={musicOpen} data-open={musicOpen}><img src={movieIcon} alt="" /><span>{t('nav.music')}</span></button>
        <button ref={settingsDock} className="dock-app" data-ui-sound={settingsOpen ? active === 'settings' ? 'close' : 'click' : 'open'} onClick={settingsOpen && active === 'settings' ? hideSettings : openSettings} aria-controls="settings-window" aria-expanded={settingsOpen} data-open={settingsOpen}><img src={oxygenSettingsIcon} alt="" /><span>{t('app.settings')}</span></button>
      </nav>

      <div className="mobile-bottom-bar">
        <button
          type="button"
          className="mobile-apps-btn"
          data-ui-sound={mobileAppsOpen ? 'close' : 'open'}
          onClick={() => {
            setMobileAppsOpen((prev) => !prev)
          }}
          aria-label={t('shell.mobileAppsMenu')}
          aria-expanded={mobileAppsOpen}
        >
          <span className="mobile-hamburger" aria-hidden="true">
            <span />
            <span />
            <span />
          </span>
          <span className="mobile-apps-label">{t('nav.apps')}</span>
          {(unreadChatCount > 0 || pendingParcelCount > 0) && <span className="mobile-apps-alert-dot" aria-hidden="true" />}
        </button>

        {openWindows.length > 0 && (
          <nav className="mobile-open-strip" aria-label={t('shell.dockNav')}>
            {openWindows.map((winId) => {
              const app = mobileApps.find((entry) => entry.id === winId)
              if (!app) return null
              return (
                <button
                  key={winId}
                  type="button"
                  className="mobile-open-pill"
                  data-active={active === winId}
                  aria-label={app.title}
                  title={app.title}
                  onClick={() => {
                    app.action()
                    setMobileAppsOpen(false)
                    requestAnimationFrame(() => {
                      window.scrollTo({ top: 0, behavior: 'smooth' })
                    })
                  }}
                >
                  {app.icon}
                  {'badge' in app && app.badge ? <em className="dock-badge">{app.badge}</em> : null}
                </button>
              )
            })}
          </nav>
        )}

        <button
          type="button"
          className="mobile-music-btn"
          data-ui-sound={musicOpen ? 'close' : 'open'}
          onClick={() => {
            if (musicOpen && active === 'music') hideMusic()
            else openMusic()
            setMobileAppsOpen(false)
          }}
          aria-label={t('nav.music')}
          aria-controls="music-window"
          aria-expanded={musicOpen}
        >
          <span className="mobile-music-icon" aria-hidden="true">♫</span>
          <span>{musicOpen ? t('nav.hideMusic') : t('nav.music')}</span>
        </button>
      </div>

      {mobileAppsOpen && (
        <div
          className="mobile-apps-overlay"
          role="dialog"
          aria-modal="true"
          aria-label={t('nav.applications')}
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
                <span>{t('nav.applications')}</span>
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
                    {t('nav.closeAll')}
                  </button>
                )}
                <button
                  type="button"
                  className="mobile-apps-close"
                  onClick={() => setMobileAppsOpen(false)}
                  aria-label={t('shell.mobileCloseApps')}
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
    </div>
  )
}
export default Shell
