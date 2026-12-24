import { useEffect, useRef, useState } from 'react'
import {
  adjustAdminBalance,
  adminBanPlayer,
  adminKickPlayer,
  adminMutePlayer,
  adminTeleportPlayer,
  adminUnbanPlayer,
  adminUnmutePlayer,
  dropAdminElevation,
  elevateAdminSession,
  executeAdminConsoleCommand,
  getAdminAccounts,
  getAdminAnticheatLogs,
  getAdminCasinoPool,
  getAdminChatLogs,
  getAdminConsoleHistory,
  getAdminConsoleLogs,
  getAdminInventories,
  getAdminMetrics,
  getAdminModerationList,
  getAdminPlayerInventory,
  getAdminReports,
  getAdminTransactions,
  replyToAdminReport,
  setAdminReportStatus,
  type AdminAccount,
  type AdminCasinoPool,
  type AdminConsoleHistoryEntry,
  type AdminInventorySummary,
  type AdminMetrics,
  type AdminModerationList,
  type AdminPlayerInventory,
  type AdminReport,
  type AdminSecurityAuditEntry,
  type AdminTransactionEntry,
  type ChatMessage,
  type ConsoleLogEntry,
} from '../lib/api'
import ItemBubble from '../components/ItemBubble'
import AdminSecurityTab from '../components/AdminSecurityTab'
import AdminMarketMailTab from '../components/AdminMarketMailTab'
import AdminRolesTab from '../components/AdminRolesTab'
import AdminNewsTab from '../components/AdminNewsTab'
import AdminServerControlTab from '../components/AdminServerControlTab'
import StaffCharacterCard from '../components/StaffCharacterCard'
import stickyNotesIcon from '../assets/icons/vista-sticky-notes.png'
import { useAuth } from '../lib/auth-context'
import { formatDateTime, formatNumber, intlLocale } from '../lib/i18n'
import {
  buildShulkerGrid,
  durabilityParts,
  enchantmentList,
  isContainerSlot,
  isShulkerBoxKey,
  itemName,
  summarizeContainerContents,
  summarizeInventorySlots,
} from '../lib/inventory'
import { getCustomItemIcon } from '../lib/customIconSources'
import sidebarIcon from '../assets/icons/vista-sidebar-1.png'
import { formatEconomyReason } from '../lib/marketplace'
import { formatCoinsLabel } from '../lib/minigames'
import { displayPlayerName } from '../lib/playerName'
import { reportKindLabel, reportSourceLabel, reportStatusLabel } from '../lib/reports'
import { invalidateServerData } from '../lib/serverData'
import { playSound } from '../lib/sounds'
import { useI18n } from '../lib/useI18n'
import adminIcon from '../assets/icons/vista-firewall-1.png'
import perfCenterIcon from '../assets/icons/vista-perf-center.png'
import coinIcon from '../assets/icons/coin.png'
import bookIcon from '../assets/icons/vista-book-3.png'
import firewallOnIcon from '../assets/icons/vista-firewall-on.png'
import marketplaceIcon from '../assets/icons/vista-marketplace.png'
import messengerIcon from '../assets/icons/vista-messenger.png'
import netcenterIcon from '../assets/icons/vista-netcenter.png'
import pcIcon from '../assets/icons/vista-pc-1.png'
import pc2Icon from '../assets/icons/vista-pc-2.png'
import warningIcon from '../assets/icons/vista-warning.png'

const LOG_LEVEL_PREFIX = /^\[[A-Z]+\]\s*/

// The server stream prefixes its lines with the level; a command's own echo does not.
function withoutLogLevel(text: string): string {
  return text.replace(LOG_LEVEL_PREFIX, '')
}

interface Props {
  visible: boolean
}

type AdminTab = 'metrics' | 'console' | 'moderation' | 'anticheat' | 'chat' | 'reports' | 'news' | 'inventories' | 'security' | 'market' | 'server' | 'roles' | 'economy'
type Operation = 'set' | 'add' | 'subtract'
type ModerationAction = 'kick' | 'ban' | 'mute'

export default function AdminPage({ visible }: Props) {
  const { locale, t } = useI18n()
  const { user, refresh: refreshAuth } = useAuth()
  const [elevatedOverride, setElevatedOverride] = useState<boolean | null>(null)
  const isAdmin = Boolean(user?.is_admin)
  const isModeratorOnly = !isAdmin && Boolean(user?.is_moderator)
  const isFullAdmin = isAdmin && (elevatedOverride ?? Boolean(user?.is_full_admin))

  const [unlockModalOpen, setUnlockModalOpen] = useState(false)
  const [unlockInput, setUnlockInput] = useState('')
  const [unlockError, setUnlockError] = useState('')
  const [unlockSubmitting, setUnlockSubmitting] = useState(false)
  const keySequenceRef = useRef<string[]>([])

  const [activeTab, setActiveTab] = useState<AdminTab>('metrics')
  const [error, setError] = useState('')
  const [successMessage, setSuccessMessage] = useState('')

  // --- Metrics & Players State ---
  const [metrics, setMetrics] = useState<AdminMetrics | null>(null)
  const [metricsLoading, setMetricsLoading] = useState(false)
  const [playerSearch, setPlayerSearch] = useState('')

  // --- Console Terminal State ---
  const [consoleLogs, setConsoleLogs] = useState<ConsoleLogEntry[]>([])
  const [consoleHistory, setConsoleHistory] = useState<AdminConsoleHistoryEntry[]>([])
  const [consoleHistoryLoading, setConsoleHistoryLoading] = useState(false)
  const [commandInput, setCommandInput] = useState('')
  const [commandHistory, setCommandHistory] = useState<string[]>([])
  const [historyIndex, setHistoryIndex] = useState<number>(-1)
  const [autoScroll, setAutoScroll] = useState(true)
  const [executingCommand, setExecutingCommand] = useState(false)
  const terminalEndRef = useRef<HTMLDivElement>(null)
  // The poll cursor is the newest id the *server* handed out. A command's locally
  // echoed output must never become the cursor, or the terminal would ask for lines
  // newer than any the panel can produce and then sit silent.
  const lastServerLogIdRef = useRef<number | undefined>(undefined)
  // A command prints once as an echo and again in the server stream a moment later;
  // remember the echoes so the same line is not shown twice.
  const recentEchoesRef = useRef<{ text: string; at: number }[]>([])

  // --- Moderation State ---
  const [modList, setModList] = useState<AdminModerationList>({ bans: [], mutes: [] })
  const [modLoading, setModLoading] = useState(false)
  const [modModalOpen, setModModalOpen] = useState(false)
  const [targetUsername, setTargetUsername] = useState('')
  const [targetUuid, setTargetUuid] = useState<string | undefined>(undefined)
  const [modAction, setModAction] = useState<ModerationAction>('kick')
  const [modReason, setModReason] = useState('')
  const [modDurationValue, setModDurationValue] = useState('1')
  const [modDurationUnit, setModDurationUnit] = useState<'minutes' | 'hours' | 'days'>('hours')
  const [modPermanent, setModPermanent] = useState(false)
  const [modSubmitting, setModSubmitting] = useState(false)

  // --- Chat Logs State ---
  const [chatLogs, setChatLogs] = useState<ChatMessage[]>([])
  const [chatQuery, setChatQuery] = useState('')
  const [chatUserFilter, setChatUserFilter] = useState('')
  const [chatLoading, setChatLoading] = useState(false)

  // --- Anticheat Logs State ---
  const [anticheatLogs, setAnticheatLogs] = useState<AdminSecurityAuditEntry[]>([])
  const [anticheatEvents, setAnticheatEvents] = useState<string[]>([])
  const [anticheatQuery, setAnticheatQuery] = useState('')
  const [anticheatEventFilter, setAnticheatEventFilter] = useState('')
  const [anticheatLoading, setAnticheatLoading] = useState(false)

  // --- Player Reports State ---
  const [reports, setReports] = useState<AdminReport[]>([])
  const [reportsFilter, setReportsFilter] = useState<'open' | 'reviewed' | 'resolved' | 'dismissed' | 'all'>('open')
  const [reportsLoading, setReportsLoading] = useState(false)
  const [updatingReportId, setUpdatingReportId] = useState<string | null>(null)
  const [reportNotes, setReportNotes] = useState<Record<string, string>>({})

  // --- Economy & Transactions State ---
  const [accounts, setAccounts] = useState<AdminAccount[]>([])
  const [casinoPool, setCasinoPool] = useState<AdminCasinoPool | null>(null)
  const [selectedUuid, setSelectedUuid] = useState<string>('')
  const [economyLoading, setEconomyLoading] = useState(false)
  const [transactions, setTransactions] = useState<AdminTransactionEntry[]>([])
  const [transactionsLoading, setTransactionsLoading] = useState(false)
  const [onlyAdminGrants, setOnlyAdminGrants] = useState(false)
  const [operation, setOperation] = useState<Operation>('set')
  const [amountInput, setAmountInput] = useState<string>('')
  const [submittingEconomy, setSubmittingEconomy] = useState(false)

  // --- Read-Only Inventory & Ender Chest Inspection State ---
  const [inspectQuery, setInspectQuery] = useState('')
  const [inspectList, setInspectList] = useState<AdminInventorySummary[]>([])
  const [inspectListLoading, setInspectListLoading] = useState(false)
  const [inspectTarget, setInspectTarget] = useState<string | null>(null)
  const [inspectData, setInspectData] = useState<AdminPlayerInventory | null>(null)
  const [inspectLoading, setInspectLoading] = useState(false)
  const [inspectViewMode, setInspectViewMode] = useState<'inventory' | 'ender_chest'>('inventory')
  const [inspectSelectedSlot, setInspectSelectedSlot] = useState<number | null>(null)
  const [inspectSubIndex, setInspectSubIndex] = useState<number | null>(null)

  useEffect(() => {
    if (!visible || !isAdmin || isFullAdmin || unlockModalOpen) return
    const sequence = [
      'ArrowUp',
      'ArrowUp',
      'ArrowDown',
      'ArrowDown',
      'ArrowLeft',
      'ArrowRight',
      'ArrowLeft',
      'ArrowRight',
      'Enter',
    ]
    const handleKeyDown = (e: KeyboardEvent) => {
      const tag = document.activeElement?.tagName
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return
      const next = [...keySequenceRef.current, e.key].slice(-sequence.length)
      keySequenceRef.current = next
      if (next.length === sequence.length && next.every((k, idx) => k === sequence[idx])) {
        e.preventDefault()
        keySequenceRef.current = []
        setUnlockInput('')
        setUnlockError('')
        setUnlockModalOpen(true)
      }
    }
    window.addEventListener('keydown', handleKeyDown)
    return () => {
      window.removeEventListener('keydown', handleKeyDown)
      keySequenceRef.current = []
    }
  }, [visible, isAdmin, isFullAdmin, unlockModalOpen])

  // Auto-scroll terminal when logs change
  useEffect(() => {
    if (autoScroll && activeTab === 'console') {
      terminalEndRef.current?.scrollIntoView({ behavior: 'smooth' })
    }
  }, [consoleLogs, autoScroll, activeTab])

  // --- Polling: Metrics ---
  useEffect(() => {
    if (!visible) return
    let active = true

    const fetchMetrics = async () => {
      try {
        const data = await getAdminMetrics()
        if (active) {
          setMetrics(data)
          setMetricsLoading(false)
        }
      } catch {
        // Silently tolerate temporary network blip
      }
    }

    void fetchMetrics()
    const timer = setInterval(() => {
      if (visible && (activeTab === 'metrics' || activeTab === 'console')) {
        void fetchMetrics()
      }
    }, 2500)

    return () => {
      active = false
      clearInterval(timer)
    }
  }, [visible, activeTab])

  // --- Polling: Console Logs ---
  useEffect(() => {
    if (!visible || activeTab !== 'console') return
    let active = true

    const fetchLogs = async () => {
      try {
        const newLogs = await getAdminConsoleLogs(lastServerLogIdRef.current)
        if (!active || newLogs.length === 0) return
        lastServerLogIdRef.current = newLogs[newLogs.length - 1].id
        const now = Date.now()
        recentEchoesRef.current = recentEchoesRef.current.filter((echo) => now - echo.at < 10_000)
        setConsoleLogs((prev) => {
          const existingIds = new Set(prev.map((l) => l.id))
          const fresh = newLogs.filter((l) => !existingIds.has(l.id))
          const filtered = fresh.filter((log) => {
            const plain = withoutLogLevel(log.text)
            const echo = recentEchoesRef.current.findIndex((entry) => entry.text === plain)
            if (echo === -1) return true
            recentEchoesRef.current.splice(echo, 1)
            return false
          })
          if (filtered.length === 0) return prev
          return [...prev, ...filtered].slice(-500)
        })
      } catch {
        // Ignore
      }
    }

    void fetchLogs()
    const timer = setInterval(fetchLogs, 1500)
    return () => {
      active = false
      clearInterval(timer)
    }
  }, [visible, activeTab])

  const refreshConsoleHistory = async () => {
    setConsoleHistoryLoading(true)
    try {
      const items = await getAdminConsoleHistory()
      setConsoleHistory(items)
    } catch {
      // Ignore
    } finally {
      setConsoleHistoryLoading(false)
    }
  }

  useEffect(() => {
    if (!visible || activeTab !== 'console') return
    let active = true
    const loadHistory = async () => {
      try {
        const items = await getAdminConsoleHistory()
        if (active) setConsoleHistory(items)
      } catch {
        // Ignore
      }
    }
    void loadHistory()
    const timer = setInterval(() => {
      void loadHistory()
    }, 5000)
    return () => {
      active = false
      clearInterval(timer)
    }
  }, [visible, activeTab])

  // --- Moderation Tab Fetch ---
  const refreshModeration = async () => {
    setModLoading(true)
    try {
      const data = await getAdminModerationList()
      setModList(data)
    } catch {
      setError(t('admin.err.modLoad'))
    } finally {
      setModLoading(false)
    }
  }

  useEffect(() => {
    if (!visible || activeTab !== 'moderation') return
    let active = true
    const load = async () => {
      try {
        const data = await getAdminModerationList()
        if (active) setModList(data)
      } catch {
        if (active) setError(t('admin.err.modLoad'))
      }
    }
    void load()
    return () => {
      active = false
    }
  }, [visible, activeTab, t])

  // --- Chat Logs Fetch ---
  const handleFilterChatLogs = async (e?: React.FormEvent) => {
    if (e) e.preventDefault()
    setChatLoading(true)
    try {
      const data = await getAdminChatLogs({
        search: chatQuery,
        username: chatUserFilter,
        limit: 100,
      })
      setChatLogs(data)
    } catch {
      setError(t('admin.err.chatLoad'))
    } finally {
      setChatLoading(false)
    }
  }

  useEffect(() => {
    if (!visible || activeTab !== 'chat') return
    let active = true
    const load = async () => {
      try {
        const data = await getAdminChatLogs({ limit: 100 })
        if (active) setChatLogs(data)
      } catch {
        if (active) setError(t('admin.err.chatLoad'))
      }
    }
    void load()
    return () => {
      active = false
    }
  }, [visible, activeTab, t])

  // --- Player Reports Fetch & Status Mutation ---
  const reloadReports = async (statusFilter = reportsFilter) => {
    setReportsLoading(true)
    try {
      const data = await getAdminReports({
        status: statusFilter === 'all' ? undefined : statusFilter,
        limit: 100,
      })
      setReports(data)
    } catch {
      setError(t('admin.err.reportsLoad'))
    } finally {
      setReportsLoading(false)
    }
  }

  useEffect(() => {
    if (!visible || activeTab !== 'reports') return
    let active = true
    const load = async () => {
      setReportsLoading(true)
      try {
        const data = await getAdminReports({
          status: reportsFilter === 'all' ? undefined : reportsFilter,
          limit: 100,
        })
        if (active) setReports(data)
      } catch {
        if (active) setError(t('admin.err.reportsLoad'))
      } finally {
        if (active) setReportsLoading(false)
      }
    }
    void load()
    return () => {
      active = false
    }
  }, [visible, activeTab, reportsFilter, t])

  const handleUpdateReportStatus = async (
    reportId: string,
    status: 'open' | 'reviewed' | 'resolved' | 'dismissed',
  ) => {
    setUpdatingReportId(reportId)
    setError('')
    setSuccessMessage('')
    try {
      const note = reportNotes[reportId]?.trim()
      await setAdminReportStatus(reportId, {
        status,
        note: note ? note : undefined,
      })
      if (note) {
        setReportNotes((prev) => ({ ...prev, [reportId]: '' }))
      }
      playSound('done')
      setSuccessMessage(t('admin.ok.reportUpdated', { status: reportStatusLabel(status, locale) }))
      await reloadReports(reportsFilter)
    } catch {
      setError(t('admin.err.reportUpdate'))
    } finally {
      setUpdatingReportId(null)
    }
  }

  const handleReplyReport = async (reportId: string) => {
    const text = reportNotes[reportId]?.trim()
    if (!text) return
    setUpdatingReportId(reportId)
    setError('')
    setSuccessMessage('')
    try {
      await replyToAdminReport(reportId, text)
      setReportNotes((prev) => ({ ...prev, [reportId]: '' }))
      playSound('done')
      setSuccessMessage(t('admin.ok.reportReplied'))
      await reloadReports(reportsFilter)
    } catch {
      setError(t('admin.err.reportReply'))
    } finally {
      setUpdatingReportId(null)
    }
  }

  const refreshTransactions = async (onlyAdmin = onlyAdminGrants) => {
    setTransactionsLoading(true)
    try {
      const items = await getAdminTransactions(onlyAdmin, 120)
      setTransactions(items)
    } catch {
      setError(t('admin.err.txLoad'))
    } finally {
      setTransactionsLoading(false)
    }
  }

  // --- Economy Accounts & Transactions Fetch ---
  useEffect(() => {
    if (!visible || activeTab !== 'economy') return
    let active = true
    const load = async () => {
      setTransactionsLoading(true)
      if (isFullAdmin) setEconomyLoading(true)
      try {
        const [txData, accData, poolData] = await Promise.all([
          getAdminTransactions(onlyAdminGrants, 120),
          isFullAdmin ? getAdminAccounts() : Promise.resolve<AdminAccount[] | null>(null),
          isFullAdmin ? getAdminCasinoPool().catch(() => null) : Promise.resolve<AdminCasinoPool | null>(null),
        ])
        if (!active) return
        setTransactions(txData)
        if (poolData) setCasinoPool(poolData)
        if (accData) {
          setAccounts(accData)
          setSelectedUuid((current) => {
            if (current && accData.some((a) => a.uuid === current)) return current
            const selfAcc = accData.find((a) => a.is_self)
            return selfAcc ? selfAcc.uuid : (accData[0]?.uuid ?? '')
          })
        }
      } catch {
        if (active) {
          setError(t('admin.err.econLoad'))
        }
      } finally {
        if (active) {
          setTransactionsLoading(false)
          setEconomyLoading(false)
        }
      }
    }
    void load()
    return () => {
      active = false
    }
  }, [visible, activeTab, isFullAdmin, onlyAdminGrants, t])

  // Load searchable player list & auto-refresh active player snapshot in Inventories tab
  const loadInspectList = async (queryText: string) => {
    setInspectListLoading(true)
    try {
      const list = await getAdminInventories(queryText)
      setInspectList(list)
    } catch {
      setError(t('admin.inv.errLoad'))
    } finally {
      setInspectListLoading(false)
    }
  }

  useEffect(() => {
    if (!visible || activeTab !== 'inventories') return
    let active = true
    const run = async () => {
      setInspectListLoading(true)
      try {
        const list = await getAdminInventories(inspectQuery)
        if (active) setInspectList(list)
      } catch {
        if (active) setError(t('admin.inv.errLoad'))
      } finally {
        if (active) setInspectListLoading(false)
      }
    }
    void run()
    return () => {
      active = false
    }
    // inspectQuery updates are triggered explicitly by search submit or initial tab open
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [visible, activeTab, t])

  useEffect(() => {
    if (!visible || activeTab !== 'inventories' || !inspectTarget) return
    let active = true
    const loadSnapshot = async (silent: boolean) => {
      if (!silent) setInspectLoading(true)
      try {
        const data = await getAdminPlayerInventory(inspectTarget)
        if (active) {
          setInspectData(data)
        }
      } catch {
        if (active && !silent) {
          setInspectData(null)
          setError(t('admin.inv.errLoad'))
        }
      } finally {
        if (active && !silent) setInspectLoading(false)
      }
    }
    void loadSnapshot(false)
    const id = window.setInterval(() => {
      void loadSnapshot(true)
    }, 5000)
    return () => {
      active = false
      window.clearInterval(id)
    }
  }, [visible, activeTab, inspectTarget, t])

  const openPlayerInspect = (identifier: string) => {
    playSound('click')
    setError('')
    setSuccessMessage('')
    setInspectSelectedSlot(null)
    setInspectSubIndex(null)
    setInspectTarget(identifier)
    setActiveTab('inventories')
  }

  const selectInspectSlot = (slotIndex: number) => {
    setInspectSelectedSlot(slotIndex)
    setInspectSubIndex(null)
  }

  const handleSubmitUnlock = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!unlockInput.trim() || unlockSubmitting) return
    setUnlockSubmitting(true)
    setUnlockError('')
    try {
      const ok = await elevateAdminSession(unlockInput)
      setUnlockInput('')
      if (ok) {
        playSound('done')
        setElevatedOverride(true)
        setUnlockModalOpen(false)
        await refreshAuth()
        setElevatedOverride(null)
      } else {
        setUnlockError(t('admin.unlock.denied'))
      }
    } catch {
      setUnlockInput('')
      setUnlockError(t('admin.unlock.denied'))
    } finally {
      setUnlockSubmitting(false)
    }
  }

  const handleDropElevation = async () => {
    try {
      await dropAdminElevation()
      playSound('click')
      setElevatedOverride(false)
      await refreshAuth()
      setElevatedOverride(null)
    } catch {
      // Ignore
    }
  }

  // --- Handlers: Console Execution ---
  const handleExecuteCommand = async (e: React.FormEvent) => {
    e.preventDefault()
    const trimmed = commandInput.trim()
    if (!trimmed || executingCommand) return

    setExecutingCommand(true)
    playSound('click')
    setCommandHistory((prev) => [...prev, trimmed])
    setHistoryIndex(-1)
    setCommandInput('')

    try {
      const res = await executeAdminConsoleCommand(trimmed)
      playSound('done')
      // Echo the output immediately with ids outside the server's range: the panel
      // owns the positive id space, and these entries are display-only.
      const now = Date.now()
      const logLines: ConsoleLogEntry[] = res.output.map((out, idx) => ({
        id: -(now + idx),
        text: out,
        timestamp: now,
      }))
      recentEchoesRef.current.push(...res.output.map((text) => ({ text, at: now })))
      setConsoleLogs((prev) => [...prev, ...logLines].slice(-500))
    } catch {
      setError(t('admin.err.commandExec', { cmd: trimmed }))
    } finally {
      setExecutingCommand(false)
    }
  }

  const durationUnitSeconds = (unit: 'minutes' | 'hours' | 'days'): number => {
    if (unit === 'minutes') return 60
    if (unit === 'hours') return 3600
    return 86400
  }

  const computeCustomModDurationSeconds = (): number | null => {
    if (modAction === 'kick') return 0
    if (modPermanent && !isModeratorOnly) return 0
    const raw = Number(modDurationValue.trim())
    if (!Number.isInteger(raw) || raw < 1) return null
    const seconds = raw * durationUnitSeconds(modDurationUnit)
    const maxAllowed = isModeratorOnly ? 86400 : 315_360_000
    if (seconds < 1 || seconds > maxAllowed) return null
    return seconds
  }

  const computedModDuration = computeCustomModDurationSeconds()

  const formatModDurationLabel = (seconds: number): string => {
    if (seconds <= 0) return t('admin.modal.dur.perm').toLowerCase()
    if (seconds % 86400 === 0) return `${seconds / 86400} ${t('admin.modal.dur.days').toLowerCase()}`
    if (seconds % 3600 === 0) return `${seconds / 3600} ${t('admin.modal.dur.hours').toLowerCase()}`
    return `${Math.max(1, Math.round(seconds / 60))} ${t('admin.modal.dur.minutes').toLowerCase()}`
  }

  const ledgerLabel = (ledger: string): string => {
    if (ledger === 'pocket') return t('admin.tx.ledger.pocket')
    if (ledger === 'bank') return t('admin.tx.ledger.bank')
    if (ledger === 'clan') return t('admin.tx.ledger.clan')
    return ledger
  }

  // --- Handlers: Moderation Action Execution ---
  const openModerationModal = (username: string, uuid?: string, defaultAction: ModerationAction = 'kick') => {
    playSound('click')
    setTargetUsername(username)
    setTargetUuid(uuid)
    setModAction(defaultAction)
    setModReason(
      defaultAction === 'kick'
        ? t('admin.modal.defaultKick')
        : defaultAction === 'ban'
          ? t('admin.modal.defaultBan')
          : t('admin.modal.defaultMute')
    )
    setModDurationValue('1')
    setModDurationUnit('hours')
    setModPermanent(false)
    setModModalOpen(true)
    setError('')
    setSuccessMessage('')
  }

  const handleApplyModeration = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!targetUsername.trim()) return
    const modDuration = computedModDuration
    if (modAction !== 'kick' && modDuration === null) return

    setModSubmitting(true)
    setError('')
    setSuccessMessage('')
    try {
      playSound('click')
      if (modAction === 'kick') {
        await adminKickPlayer({
          username: targetUsername.trim(),
          uuid: targetUuid,
          reason: modReason.trim() || undefined,
        })
        setSuccessMessage(t('admin.ok.kicked', { player: displayPlayerName(targetUsername) }))
      } else if (modAction === 'ban') {
        const dur = modDuration ?? 0
        await adminBanPlayer({
          username: targetUsername.trim(),
          uuid: targetUuid,
          reason: modReason.trim() || undefined,
          duration_seconds: dur > 0 ? dur : undefined,
        })
        setSuccessMessage(
          t('admin.ok.banned', {
            player: displayPlayerName(targetUsername),
            duration: formatModDurationLabel(dur),
          })
        )
      } else if (modAction === 'mute') {
        const dur = modDuration ?? 0
        await adminMutePlayer({
          username: targetUsername.trim(),
          uuid: targetUuid,
          reason: modReason.trim() || undefined,
          duration_seconds: dur > 0 ? dur : undefined,
        })
        setSuccessMessage(
          t('admin.ok.muted', {
            player: displayPlayerName(targetUsername),
            duration: formatModDurationLabel(dur),
          })
        )
      }
      playSound('done')
      setModModalOpen(false)
      // Refresh moderation records and metrics
      void refreshModeration()
      const data = await getAdminMetrics()
      setMetrics(data)
    } catch {
      const actLabel =
        modAction === 'kick'
          ? t('admin.players.kick')
          : modAction === 'ban'
            ? t('admin.players.ban')
            : t('admin.players.mute')
      setError(t('admin.err.modApply', { action: actLabel, player: displayPlayerName(targetUsername) }))
    } finally {
      setModSubmitting(false)
    }
  }

  const handleUnban = async (username: string) => {
    if (!confirm(t('admin.confirm.unban', { player: displayPlayerName(username) }))) return
    playSound('click')
    try {
      await adminUnbanPlayer(username)
      playSound('done')
      setSuccessMessage(t('admin.ok.unbanned', { player: displayPlayerName(username) }))
      void refreshModeration()
    } catch {
      setError(t('admin.err.unban', { player: displayPlayerName(username) }))
    }
  }

  const handleUnmute = async (username: string) => {
    if (!confirm(t('admin.confirm.unmute', { player: displayPlayerName(username) }))) return
    playSound('click')
    try {
      await adminUnmutePlayer(username)
      playSound('done')
      setSuccessMessage(t('admin.ok.unmuted', { player: displayPlayerName(username) }))
      void refreshModeration()
      const data = await getAdminMetrics()
      setMetrics(data)
    } catch {
      setError(t('admin.err.unmute', { player: displayPlayerName(username) }))
    }
  }

  const handleTeleportHere = async (username: string) => {
    playSound('click')
    setError('')
    setSuccessMessage('')
    try {
      const res = await adminTeleportPlayer(username)
      playSound('done')
      setSuccessMessage(
        t('admin.ok.teleported', {
          player: displayPlayerName(res.target_username),
          dest: displayPlayerName(res.destination_username),
        }),
      )
    } catch {
      setError(t('admin.err.teleport', { player: displayPlayerName(username) }))
    }
  }

  const loadAnticheatLogs = async (q = anticheatQuery, event = anticheatEventFilter) => {
    setAnticheatLoading(true)
    try {
      const data = await getAdminAnticheatLogs({ q, event, limit: 100 })
      setAnticheatLogs(data.entries)
      setAnticheatEvents(data.events)
    } catch {
      setError(t('admin.anticheat.errLoad'))
    } finally {
      setAnticheatLoading(false)
    }
  }

  useEffect(() => {
    if (!visible || activeTab !== 'anticheat') return
    let active = true
    getAdminAnticheatLogs({ q: anticheatQuery, event: anticheatEventFilter, limit: 100 })
      .then((data) => {
        if (!active) return
        setAnticheatLogs(data.entries)
        setAnticheatEvents(data.events)
      })
      .catch(() => {
        if (active) setError(t('admin.anticheat.errLoad'))
      })
    return () => { active = false }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [visible, activeTab])

  // --- Handlers: Economy ---
  const selectedAccount = accounts.find((a) => a.uuid === selectedUuid)
  const handleApplyEconomy = async (op: Operation, amount: number) => {
    if (!selectedAccount) return
    if (isNaN(amount) || amount < 0) {
      setError(t('admin.err.validPositive'))
      return
    }

    setSubmittingEconomy(true)
    setError('')
    setSuccessMessage('')
    try {
      playSound('click')
      const res = await adjustAdminBalance({
        uuid: selectedAccount.uuid,
        operation: op,
        amount,
      })

      playSound('done')
      const delta = res.new_coins - res.previous_coins
      const deltaFormatted =
        delta >= 0
          ? `+${formatCoinsLabel(delta, locale)}`
          : `−${formatCoinsLabel(Math.abs(delta), locale)}`
      setSuccessMessage(
        t('admin.ok.balanceUpdated', {
          player: displayPlayerName(res.username),
          balance: formatCoinsLabel(res.new_coins, locale),
          delta: deltaFormatted,
        })
      )
      setAmountInput('')
      invalidateServerData('stats')
      const freshAccounts = await getAdminAccounts()
      setAccounts(freshAccounts)
      void refreshTransactions()
    } catch {
      setError(t('admin.err.balanceUpdate'))
    } finally {
      setSubmittingEconomy(false)
    }
  }

  const parsedAmount = parseInt(amountInput.replace(/[^0-9]/g, ''), 10)
  const validAmount = !isNaN(parsedAmount) && parsedAmount >= 0

  let previewNewBalance: number | null = null
  if (selectedAccount && validAmount) {
    if (operation === 'set') {
      previewNewBalance = parsedAmount
    } else if (operation === 'add') {
      previewNewBalance = selectedAccount.coins + parsedAmount
    } else if (operation === 'subtract') {
      previewNewBalance = Math.max(0, selectedAccount.coins - parsedAmount)
    }
  }

  const presets = [
    { label: `+${formatNumber(locale, 1000)}`, amount: 1000 },
    { label: `+${formatNumber(locale, 10000)}`, amount: 10000 },
    { label: `+${formatNumber(locale, 50000)}`, amount: 50000 },
    { label: `+${formatNumber(locale, 100000)}`, amount: 100000 },
    { label: `+${formatNumber(locale, 1000000)}`, amount: 1000000 },
  ]

  // Filtered online players
  const filteredPlayers = (metrics?.online_players ?? []).filter((p) => {
    if (!playerSearch.trim()) return true
    const q = playerSearch.toLowerCase()
    return p.username.toLowerCase().includes(q) || p.world.toLowerCase().includes(q)
  })

  // Format RAM progress
  const ramPercent =
    metrics && metrics.ram_max_mb > 0
      ? Math.round((metrics.ram_used_mb / metrics.ram_max_mb) * 100)
      : metrics && metrics.ram_total_mb > 0
        ? Math.round((metrics.ram_used_mb / metrics.ram_total_mb) * 100)
        : 0

  const tps1m = metrics?.tps?.[0] ?? 20.0
  const tpsColor = tps1m >= 19.5 ? '#16a34a' : tps1m >= 17.0 ? '#d97706' : '#dc2626'

  return (
    <div
      className="workspace admin-workspace"
      style={{
        padding: '20px 24px',
        overflowY: 'auto',
        display: 'flex',
        flexDirection: 'column',
        gap: 16,
        position: 'relative',
        minHeight: '100%',
      }}
    >
      {/* Header Banner */}
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          flexWrap: 'wrap',
          gap: 16,
          padding: '16px 20px',
          background: 'var(--surface-soft)',
          border: '1px solid var(--line)',
          borderRadius: 8,
          backdropFilter: 'blur(16px)',
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: 14 }}>
          <img src={adminIcon} alt="" style={{ width: 40, height: 40, flexShrink: 0 }} />
          <div>
            <h1 style={{ margin: 0, fontSize: 18, fontWeight: 700, color: 'var(--text)' }}>
              {isModeratorOnly ? t('admin.modPanel.title') : t('admin.title')}
            </h1>
            <p style={{ margin: '4px 0 0', fontSize: 12, color: 'var(--muted)' }}>
              {isModeratorOnly
                ? t('admin.modPanel.subtitle')
                : isFullAdmin
                  ? t('admin.subtitleFull')
                  : t('admin.subtitleReadonly')}
            </p>
          </div>
        </div>

        {/* Live Server Indicator */}
        <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
          {isFullAdmin && (
            <button
              type="button"
              className="btn btn-secondary btn-sm"
              onClick={() => void handleDropElevation()}
            >
              {t('admin.lock')}
            </button>
          )}
          <div
            style={{
              display: 'flex',
              alignItems: 'center',
              gap: 8,
              padding: '6px 12px',
              borderRadius: 20,
              background: metrics?.is_live ? 'rgba(34, 197, 94, 0.15)' : 'rgba(156, 163, 175, 0.15)',
              border: metrics?.is_live
                ? '1px solid rgba(34, 197, 94, 0.4)'
                : '1px solid rgba(156, 163, 175, 0.3)',
            }}
          >
            <span
              style={{
                width: 8,
                height: 8,
                borderRadius: '50%',
                background: metrics?.is_live ? '#16a34a' : '#9ca3af',
                boxShadow: metrics?.is_live ? '0 0 8px #16a34a' : 'none',
              }}
            />
            <span style={{ fontSize: 12, fontWeight: 600, color: metrics?.is_live ? '#16a34a' : 'var(--muted)' }}>
              {metrics?.is_live ? t('admin.serverLive') : t('admin.serverOffline')}
            </span>
          </div>
          {metrics?.server_version && (
            <span
              style={{
                fontSize: 11,
                color: 'var(--muted)',
                padding: '4px 8px',
                borderRadius: 4,
                background: 'var(--surface)',
                border: '1px solid var(--frame)',
              }}
            >
              {metrics.server_version}
            </span>
          )}
        </div>
      </div>

      {/* Shell: Sidebar nav + Content */}
      <div className="admin-shell">
      <nav role="tablist" className="aero-tabs admin-sidebar-nav">
        {(
          isModeratorOnly
            ? ([
                { id: 'metrics', label: t('admin.tab.metrics'), icon: perfCenterIcon },
                { id: 'moderation', label: t('admin.tab.moderation'), icon: adminIcon },
                { id: 'anticheat', label: t('admin.tab.anticheat'), icon: firewallOnIcon },
                { id: 'chat', label: t('admin.tab.chat'), icon: messengerIcon },
                { id: 'reports', label: t('admin.tab.reports'), icon: warningIcon },
                { id: 'news', label: t('admin.tab.news'), icon: stickyNotesIcon },
              ] as const)
            : ([
                { id: 'metrics', label: t('admin.tab.metrics'), icon: perfCenterIcon },
                { id: 'console', label: isFullAdmin ? t('admin.tab.consoleFull') : t('admin.tab.consoleLogs'), icon: pcIcon },
                { id: 'moderation', label: t('admin.tab.moderation'), icon: adminIcon },
                { id: 'anticheat', label: t('admin.tab.anticheat'), icon: firewallOnIcon },
                { id: 'chat', label: t('admin.tab.chat'), icon: messengerIcon },
                { id: 'reports', label: t('admin.tab.reports'), icon: warningIcon },
                { id: 'news', label: t('admin.tab.news'), icon: stickyNotesIcon },
                { id: 'inventories', label: t('admin.tab.inventories'), icon: bookIcon },
                { id: 'security', label: t('admin.tab.security'), icon: firewallOnIcon },
                { id: 'market', label: t('admin.tab.market'), icon: marketplaceIcon },
                { id: 'server', label: t('admin.tab.server'), icon: netcenterIcon },
                { id: 'roles', label: locale === 'en' ? 'Roles & Prefixes' : 'Роли и префиксы', icon: bookIcon },
                { id: 'economy', label: isFullAdmin ? t('admin.tab.economyFull') : t('admin.tab.economyReadonly'), icon: coinIcon },
              ] as const)
        ).map((tab) => {
          const isSelected = activeTab === tab.id
          return (
            <button
              key={tab.id}
              role="tab"
              aria-selected={isSelected}
              type="button"
              className="aero-tab"
              onClick={() => {
                playSound('click')
                setActiveTab(tab.id)
                setError('')
                setSuccessMessage('')
              }}
            >
              <img src={tab.icon} alt="" style={{ width: 15, height: 15, objectFit: 'contain' }} />
              <span>{tab.label}</span>
              {tab.id === 'metrics' && metrics && (
                <span className="aero-badge" style={{ marginLeft: 2, fontSize: 10 }}>
                  {metrics.online_count}
                </span>
              )}
              {tab.id === 'reports' && reportsFilter === 'open' && reports.length > 0 && (
                <span className="aero-badge" data-tone="warn" style={{ marginLeft: 2, fontSize: 10 }}>
                  {reports.length}
                </span>
              )}
            </button>
          )
        })}
      </nav>

      <div className="admin-shell-content">
      {/* Global Alerts */}
      {error && (
        <div className="note" data-tone="error" role="alert" style={{ margin: 0 }}>
          {error}
        </div>
      )}

      {successMessage && (
        <div className="note" data-tone="ok" role="status" style={{ margin: 0 }}>
          {successMessage}
        </div>
      )}

      {/* ==================================================================== */}
      {/* TAB 1: SERVER METRICS & PLAYERS                                      */}
      {/* ==================================================================== */}
      {activeTab === 'metrics' && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
          {/* Telemetry Cards Row */}
          <div
            style={{
              display: 'grid',
              gridTemplateColumns: 'repeat(auto-fit, minmax(240px, 1fr))',
              gap: 12,
            }}
          >
            {/* TPS Card */}
            <div
              style={{
                padding: '16px 18px',
                background: 'var(--surface)',
                border: '1px solid var(--frame)',
                borderRadius: 8,
                display: 'flex',
                flexDirection: 'column',
                gap: 8,
              }}
            >
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                <span style={{ fontSize: 12, fontWeight: 600, color: 'var(--muted)', textTransform: 'uppercase' }}>
                  {t('admin.tps.title')}
                </span>
                <span
                  style={{
                    fontSize: 11,
                    fontWeight: 700,
                    color: tpsColor,
                    padding: '2px 6px',
                    borderRadius: 4,
                    background: `${tpsColor}20`,
                  }}
                >
                  {tps1m >= 19.5 ? t('admin.tps.excellent') : tps1m >= 17 ? t('admin.tps.normal') : t('admin.tps.lagging')}
                </span>
              </div>
              <div style={{ display: 'flex', alignItems: 'baseline', gap: 10 }}>
                <span style={{ fontSize: 28, fontWeight: 800, color: tpsColor, fontVariantNumeric: 'tabular-nums' }}>
                  {tps1m.toFixed(1)}
                </span>
                <span style={{ fontSize: 13, color: 'var(--muted)' }}>{t('admin.tps.unit')}</span>
              </div>
              <div style={{ fontSize: 11, color: 'var(--muted)', display: 'flex', gap: 12 }}>
                <span>{t('admin.tps.m1', { val: metrics?.tps?.[0]?.toFixed(2) ?? '20.0' })}</span>
                <span>{t('admin.tps.m5', { val: metrics?.tps?.[1]?.toFixed(2) ?? '20.0' })}</span>
                <span>{t('admin.tps.m15', { val: metrics?.tps?.[2]?.toFixed(2) ?? '20.0' })}</span>
              </div>
            </div>

            {/* RAM Usage Card */}
            <div
              style={{
                padding: '16px 18px',
                background: 'var(--surface)',
                border: '1px solid var(--frame)',
                borderRadius: 8,
                display: 'flex',
                flexDirection: 'column',
                gap: 8,
              }}
            >
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                <span style={{ fontSize: 12, fontWeight: 600, color: 'var(--muted)', textTransform: 'uppercase' }}>
                  {t('admin.ram.title')}
                </span>
                <span style={{ fontSize: 11, fontWeight: 600, color: 'var(--muted)' }}>
                  {t('admin.ram.used', { pct: ramPercent })}
                </span>
              </div>
              <div style={{ display: 'flex', alignItems: 'baseline', gap: 8 }}>
                <span style={{ fontSize: 24, fontWeight: 800, color: 'var(--text)', fontVariantNumeric: 'tabular-nums' }}>
                  {metrics?.ram_used_mb ?? 0} {t('admin.ram.mb')}
                </span>
                <span style={{ fontSize: 13, color: 'var(--muted)' }}>
                  / {metrics?.ram_max_mb ?? metrics?.ram_total_mb ?? 0} {t('admin.ram.mb')}
                </span>
              </div>
              {/* RAM Bar */}
              <div
                style={{
                  height: 8,
                  borderRadius: 4,
                  background: 'var(--surface-soft)',
                  border: '1px solid var(--line)',
                  overflow: 'hidden',
                  marginTop: 2,
                }}
              >
                <div
                  style={{
                    height: '100%',
                    width: `${Math.min(100, Math.max(0, ramPercent))}%`,
                    background:
                      ramPercent > 85 ? '#ef4444' : ramPercent > 70 ? '#f59e0b' : 'var(--primary-bottom, #0284c7)',
                    transition: 'width 300ms ease',
                  }}
                />
              </div>
            </div>

            {/* Online Players Count Card */}
            <div
              style={{
                padding: '16px 18px',
                background: 'var(--surface)',
                border: '1px solid var(--frame)',
                borderRadius: 8,
                display: 'flex',
                flexDirection: 'column',
                gap: 8,
              }}
            >
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                <span style={{ fontSize: 12, fontWeight: 600, color: 'var(--muted)', textTransform: 'uppercase' }}>
                  {t('admin.online.title')}
                </span>
                <img src={perfCenterIcon} alt="" style={{ width: 20, height: 20, opacity: 0.8 }} />
              </div>
              <div style={{ display: 'flex', alignItems: 'baseline', gap: 8 }}>
                <span style={{ fontSize: 28, fontWeight: 800, color: 'var(--text)', fontVariantNumeric: 'tabular-nums' }}>
                  {metrics?.online_count ?? 0}
                </span>
                <span style={{ fontSize: 13, color: 'var(--muted)' }}>{t('admin.online.connected')}</span>
              </div>
              <div style={{ fontSize: 11, color: 'var(--muted)' }}>
                {t('admin.online.muted', { count: metrics?.online_players?.filter((p) => p.is_muted).length ?? 0 })}
              </div>
            </div>
          </div>

          <StaffCharacterCard visible={visible} />

          {/* Online Players Table & Actions */}
          <section
            style={{
              padding: '16px 20px',
              background: 'var(--surface)',
              border: '1px solid var(--frame)',
              borderRadius: 8,
              display: 'flex',
              flexDirection: 'column',
              gap: 12,
            }}
          >
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                <h2 style={{ margin: 0, fontSize: 14, fontWeight: 700, color: 'var(--text)' }}>
                  {t('admin.players.title')}
                </h2>
                <span
                  style={{
                    fontSize: 11,
                    padding: '2px 8px',
                    borderRadius: 10,
                    background: 'var(--surface-soft)',
                    border: '1px solid var(--line)',
                    color: 'var(--muted)',
                  }}
                >
                  {t('admin.players.count', { shown: filteredPlayers.length, total: metrics?.online_count ?? 0 })}
                </span>
              </div>

              {/* Player Search Input */}
              <input
                type="text"
                placeholder={t('admin.players.searchPlaceholder')}
                value={playerSearch}
                onChange={(e) => setPlayerSearch(e.target.value)}
                style={{
                  minWidth: 240,
                  padding: '6px 12px',
                  borderRadius: 6,
                  border: '1px solid var(--frame)',
                  background: 'var(--field, rgba(0,0,0,0.15))',
                  color: 'var(--text)',
                  fontSize: 12,
                }}
              />
            </div>

            {metricsLoading && !metrics ? (
              <p style={{ textAlign: 'center', color: 'var(--muted)', padding: 24 }}>{t('admin.players.loading')}</p>
            ) : filteredPlayers.length === 0 ? (
              <div style={{ textAlign: 'center', padding: '28px 16px', background: 'var(--surface-soft)', borderRadius: 6 }}>
                <p style={{ margin: 0, color: 'var(--muted)', fontSize: 13 }}>
                  {metrics?.online_count === 0 ? t('admin.players.emptyOnline') : t('admin.players.emptyFilter')}
                </p>
              </div>
            ) : (
              <div style={{ overflowX: 'auto' }}>
                <table style={{ width: '100%', borderCollapse: 'collapse', fontSize: 13 }}>
                  <thead>
                    <tr style={{ borderBottom: '1px solid var(--line)', textAlign: 'left', color: 'var(--muted)' }}>
                      <th style={{ padding: '8px 10px' }}>{t('admin.players.colPlayer')}</th>
                      <th style={{ padding: '8px 10px' }}>{t('admin.players.colLocation')}</th>
                      <th style={{ padding: '8px 10px' }}>{t('admin.players.colHealth')}</th>
                      <th style={{ padding: '8px 10px' }}>{t('admin.players.colPing')}</th>
                      <th style={{ padding: '8px 10px' }}>{t('admin.players.colStatus')}</th>
                      <th style={{ padding: '8px 10px', textAlign: 'right' }}>{t('admin.players.colActions')}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {filteredPlayers.map((p) => (
                      <tr key={p.uuid} style={{ borderBottom: '1px solid var(--line)' }}>
                        <td style={{ padding: '10px 10px' }}>
                          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                            <span className="aero-avatar-chip" aria-hidden="true">
                              {displayPlayerName(p.username).slice(0, 2).toUpperCase()}
                            </span>
                            <div>
                              <div style={{ fontWeight: 600, color: 'var(--text)' }}>{displayPlayerName(p.username)}</div>
                              <code style={{ fontSize: 10, color: 'var(--muted)' }}>{p.uuid.slice(0, 8)}…</code>
                            </div>
                          </div>
                        </td>
                        <td style={{ padding: '10px 10px', color: 'var(--muted)', fontSize: 12 }}>
                          {p.world}: {p.x}, {p.y}, {p.z}
                        </td>
                        <td style={{ padding: '10px 10px', fontVariantNumeric: 'tabular-nums' }}>
                          {p.health} / 20
                        </td>
                        <td style={{ padding: '10px 10px', fontVariantNumeric: 'tabular-nums', color: p.ping < 100 ? '#16a34a' : '#d97706' }}>
                          {t('admin.players.pingMs', { ms: p.ping })}
                        </td>
                        <td style={{ padding: '10px 10px' }}>
                          {p.is_muted ? (
                            <span
                              style={{
                                fontSize: 10,
                                fontWeight: 700,
                                color: '#ef4444',
                                background: 'rgba(239, 68, 68, 0.15)',
                                padding: '2px 6px',
                                borderRadius: 4,
                              }}
                            >
                              {t('admin.players.mutedBadge')}
                            </span>
                          ) : (
                            <span style={{ fontSize: 11, color: '#16a34a' }}>{t('admin.players.activeStatus')}</span>
                          )}
                        </td>
                        <td style={{ padding: '10px 10px', textAlign: 'right' }}>
                          <div style={{ display: 'inline-flex', gap: 6 }}>
                            {!isModeratorOnly && (
                              <button
                                type="button"
                                className="btn btn-secondary btn-sm"
                                onClick={() => openPlayerInspect(p.uuid)}
                              >
                                {t('admin.players.inspect')}
                              </button>
                            )}
                            <button
                              type="button"
                              className="btn btn-secondary btn-sm"
                              onClick={() => { void handleTeleportHere(p.username) }}
                            >
                              {t('admin.players.tpHere')}
                            </button>
                            <button
                              type="button"
                              className="btn btn-secondary btn-sm"
                              onClick={() => openModerationModal(p.username, p.uuid, 'kick')}
                            >
                              {t('admin.players.kick')}
                            </button>
                            {p.is_muted ? (
                              <button
                                type="button"
                                className="btn btn-secondary btn-sm"
                                onClick={() => handleUnmute(p.username)}
                              >
                                {t('admin.players.unmute')}
                              </button>
                            ) : (
                              <button
                                type="button"
                                className="btn btn-secondary btn-sm"
                                onClick={() => openModerationModal(p.username, p.uuid, 'mute')}
                              >
                                {t('admin.players.mute')}
                              </button>
                            )}
                            {!isModeratorOnly && (
                              <button
                                type="button"
                                className="btn btn-danger btn-sm"
                                onClick={() => openModerationModal(p.username, p.uuid, 'ban')}
                              >
                                {t('admin.players.ban')}
                              </button>
                            )}
                          </div>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </section>
        </div>
      )}

      {/* ==================================================================== */}
      {/* TAB 2: DIRECT CONSOLE TERMINAL                                       */}
      {/* ==================================================================== */}
      {activeTab === 'console' && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 12, flex: 1 }}>
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
            <div style={{ fontSize: 13, color: 'var(--muted)' }}>
              {t('admin.console.subtitle')}
            </div>
            <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
              <label style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 12, cursor: 'pointer', color: 'var(--text)' }}>
                <input
                  type="checkbox"
                  checked={autoScroll}
                  onChange={(e) => setAutoScroll(e.target.checked)}
                />
                {t('admin.console.autoScroll')}
              </label>
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                onClick={() => {
                  playSound('click')
                  setConsoleLogs([])
                }}
              >
                {t('admin.console.clear')}
              </button>
            </div>
          </div>

          {/* Terminal Screen */}
          <div className="console-terminal">
            {consoleLogs.length === 0 ? (
              <div style={{ color: '#6b7280', textAlign: 'center', padding: '60px 0' }}>
                {t('admin.console.connecting')}
              </div>
            ) : (
              consoleLogs.map((log) => {
                const isCommand = log.text.startsWith('>')
                const isWarn = log.text.includes('[WARN]')
                const isError = log.text.includes('[ERROR]') || log.text.includes('[SEVERE]')
                const timeStr = new Date(log.timestamp).toLocaleTimeString(intlLocale(locale))
                return (
                  <div
                    key={log.id}
                    style={{
                      display: 'flex',
                      gap: 8,
                      wordBreak: 'break-word',
                      color: isCommand ? '#38bdf8' : isError ? '#f87171' : isWarn ? '#fbbf24' : '#e5e7eb',
                    }}
                  >
                    <span style={{ color: '#4b5563', userSelect: 'none', flexShrink: 0 }}>
                      [{timeStr}]
                    </span>
                    <span>{log.text}</span>
                  </div>
                )
              })
            )}
            <div ref={terminalEndRef} />
          </div>

          {/* Command Prompt Input (full admin only) */}
          {isFullAdmin && (
            <form
              onSubmit={handleExecuteCommand}
              style={{
                display: 'flex',
                gap: 8,
                alignItems: 'center',
                background: 'var(--surface)',
                padding: '8px 12px',
                borderRadius: 8,
                border: '1px solid var(--frame)',
              }}
            >
              <span
                style={{
                  fontFamily: 'monospace',
                  fontWeight: 700,
                  color: 'var(--primary-bottom, #0284c7)',
                  fontSize: 14,
                }}
              >
                &gt;
              </span>
              <input
                type="text"
                placeholder={t('admin.console.placeholder')}
                value={commandInput}
                onChange={(e) => setCommandInput(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'ArrowUp') {
                    e.preventDefault()
                    if (commandHistory.length === 0) return
                    const nextIdx = historyIndex < 0 ? commandHistory.length - 1 : Math.max(0, historyIndex - 1)
                    setHistoryIndex(nextIdx)
                    setCommandInput(commandHistory[nextIdx])
                  } else if (e.key === 'ArrowDown') {
                    e.preventDefault()
                    if (historyIndex >= 0 && historyIndex < commandHistory.length - 1) {
                      const nextIdx = historyIndex + 1
                      setHistoryIndex(nextIdx)
                      setCommandInput(commandHistory[nextIdx])
                    } else {
                      setHistoryIndex(-1)
                      setCommandInput('')
                    }
                  }
                }}
                style={{
                  flex: 1,
                  border: 'none',
                  background: 'transparent',
                  color: 'var(--text)',
                  fontFamily: 'monospace',
                  fontSize: 13,
                  outline: 'none',
                }}
              />
              <button
                type="submit"
                disabled={executingCommand || !commandInput.trim()}
                className="btn btn-primary btn-sm"
              >
                {executingCommand ? t('admin.console.executing') : t('admin.console.execute')}
              </button>
            </form>
          )}

          {/* Executed Console Commands Audit History (read-only for all admins) */}
          <section
            style={{
              padding: '14px 18px',
              background: 'var(--surface)',
              border: '1px solid var(--frame)',
              borderRadius: 8,
            }}
          >
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 10 }}>
              <h2 style={{ margin: 0, fontSize: 13, fontWeight: 700, color: 'var(--text)' }}>
                {t('admin.console.historyTitle')}
              </h2>
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                onClick={() => {
                  playSound('click')
                  void refreshConsoleHistory()
                }}
                disabled={consoleHistoryLoading}
              >
                {consoleHistoryLoading ? t('admin.console.refreshing') : t('admin.console.refresh')}
              </button>
            </div>
            {consoleHistory.length === 0 ? (
              <p style={{ margin: 0, fontSize: 12, color: 'var(--muted)' }}>
                {t('admin.console.historyEmpty')}
              </p>
            ) : (
              <div style={{ overflowX: 'auto', maxHeight: 220, overflowY: 'auto' }}>
                <table style={{ width: '100%', borderCollapse: 'collapse', fontSize: 12 }}>
                  <thead>
                    <tr style={{ borderBottom: '1px solid var(--line)', textAlign: 'left', color: 'var(--muted)' }}>
                      <th style={{ padding: '6px 8px' }}>{t('admin.console.colTime')}</th>
                      <th style={{ padding: '6px 8px' }}>{t('admin.console.colAdmin')}</th>
                      <th style={{ padding: '6px 8px' }}>{t('admin.console.colCommand')}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {consoleHistory.map((item) => (
                      <tr key={item.id} style={{ borderBottom: '1px solid var(--line)' }}>
                        <td style={{ padding: '6px 8px', color: 'var(--muted)', whiteSpace: 'nowrap' }}>
                          {formatDateTime(locale, item.created_at)}
                        </td>
                        <td style={{ padding: '6px 8px', fontWeight: 600, color: 'var(--text)' }}>
                          {displayPlayerName(item.admin_name)}
                        </td>
                        <td style={{ padding: '6px 8px', fontFamily: 'monospace', color: '#0284c7', wordBreak: 'break-word' }}>
                          /{item.command}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </section>
        </div>
      )}

      {/* ==================================================================== */}
      {/* TAB 3: MODERATION & BANS                                             */}
      {/* ==================================================================== */}
      {activeTab === 'moderation' && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
            <h2 style={{ margin: 0, fontSize: 14, fontWeight: 700, color: 'var(--text)' }}>
              {t('admin.mod.title')}
            </h2>
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={() => openModerationModal('', undefined, 'ban')}
            >
              {t('admin.mod.issue')}
            </button>
          </div>

          {/* Active Bans Section (hidden for moderators) */}
          {!isModeratorOnly && (
          <section
            style={{
              padding: '16px 20px',
              background: 'var(--surface)',
              border: '1px solid var(--frame)',
              borderRadius: 8,
              display: 'flex',
              flexDirection: 'column',
              gap: 12,
            }}
          >
            <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
              <span style={{ fontSize: 13, fontWeight: 700, color: '#ef4444' }}>{t('admin.mod.bansTitle')}</span>
              <span
                style={{
                  fontSize: 11,
                  padding: '2px 8px',
                  borderRadius: 10,
                  background: 'rgba(239, 68, 68, 0.15)',
                  color: '#ef4444',
                  fontWeight: 600,
                }}
              >
                {modList.bans.length}
              </span>
            </div>

            {modLoading && modList.bans.length === 0 ? (
              <p style={{ color: 'var(--muted)', textAlign: 'center', padding: 16 }}>{t('admin.mod.bansLoading')}</p>
            ) : modList.bans.length === 0 ? (
              <div style={{ padding: '16px', textAlign: 'center', background: 'var(--surface-soft)', borderRadius: 6 }}>
                <p style={{ margin: 0, fontSize: 12, color: 'var(--muted)' }}>{t('admin.mod.bansEmpty')}</p>
              </div>
            ) : (
              <div style={{ overflowX: 'auto' }}>
                <table style={{ width: '100%', borderCollapse: 'collapse', fontSize: 12 }}>
                  <thead>
                    <tr style={{ borderBottom: '1px solid var(--line)', textAlign: 'left', color: 'var(--muted)' }}>
                      <th style={{ padding: '8px 10px' }}>{t('admin.mod.colPlayer')}</th>
                      <th style={{ padding: '8px 10px' }}>{t('admin.mod.colReason')}</th>
                      <th style={{ padding: '8px 10px' }}>{t('admin.mod.colBannedBy')}</th>
                      <th style={{ padding: '8px 10px' }}>{t('admin.mod.colExpires')}</th>
                      <th style={{ padding: '8px 10px', textAlign: 'right' }}>{t('admin.mod.colAction')}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {modList.bans.map((b) => (
                      <tr key={b.id} style={{ borderBottom: '1px solid var(--line)' }}>
                        <td style={{ padding: '8px 10px', fontWeight: 600, color: 'var(--text)' }}>
                          {displayPlayerName(b.username)}
                        </td>
                        <td style={{ padding: '8px 10px', color: 'var(--muted)' }}>{b.reason}</td>
                        <td style={{ padding: '8px 10px', color: 'var(--muted)' }}>{b.banned_by_or_muted_by}</td>
                        <td style={{ padding: '8px 10px', color: b.expires_at ? '#d97706' : '#ef4444' }}>
                          {b.expires_at ? formatDateTime(locale, b.expires_at) : t('admin.mod.permanent')}
                        </td>
                        <td style={{ padding: '8px 10px', textAlign: 'right' }}>
                          <button
                            type="button"
                            className="btn btn-secondary btn-sm"
                            onClick={() => handleUnban(b.username)}
                          >
                            {t('admin.mod.unban')}
                          </button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </section>
          )}

          {/* Active Mutes Section */}
          <section
            style={{
              padding: '16px 20px',
              background: 'var(--surface)',
              border: '1px solid var(--frame)',
              borderRadius: 8,
              display: 'flex',
              flexDirection: 'column',
              gap: 12,
            }}
          >
            <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
              <span style={{ fontSize: 13, fontWeight: 700, color: '#f59e0b' }}>{t('admin.mod.mutesTitle')}</span>
              <span
                style={{
                  fontSize: 11,
                  padding: '2px 8px',
                  borderRadius: 10,
                  background: 'rgba(245, 158, 11, 0.15)',
                  color: '#f59e0b',
                  fontWeight: 600,
                }}
              >
                {modList.mutes.length}
              </span>
            </div>

            {modLoading && modList.mutes.length === 0 ? (
              <p style={{ color: 'var(--muted)', textAlign: 'center', padding: 16 }}>{t('admin.mod.mutesLoading')}</p>
            ) : modList.mutes.length === 0 ? (
              <div style={{ padding: '16px', textAlign: 'center', background: 'var(--surface-soft)', borderRadius: 6 }}>
                <p style={{ margin: 0, fontSize: 12, color: 'var(--muted)' }}>{t('admin.mod.mutesEmpty')}</p>
              </div>
            ) : (
              <div style={{ overflowX: 'auto' }}>
                <table style={{ width: '100%', borderCollapse: 'collapse', fontSize: 12 }}>
                  <thead>
                    <tr style={{ borderBottom: '1px solid var(--line)', textAlign: 'left', color: 'var(--muted)' }}>
                      <th style={{ padding: '8px 10px' }}>{t('admin.mod.colPlayer')}</th>
                      <th style={{ padding: '8px 10px' }}>{t('admin.mod.colReason')}</th>
                      <th style={{ padding: '8px 10px' }}>{t('admin.mod.colMutedBy')}</th>
                      <th style={{ padding: '8px 10px' }}>{t('admin.mod.colExpires')}</th>
                      <th style={{ padding: '8px 10px', textAlign: 'right' }}>{t('admin.mod.colAction')}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {modList.mutes.map((m) => (
                      <tr key={m.id} style={{ borderBottom: '1px solid var(--line)' }}>
                        <td style={{ padding: '8px 10px', fontWeight: 600, color: 'var(--text)' }}>
                          {displayPlayerName(m.username)}
                        </td>
                        <td style={{ padding: '8px 10px', color: 'var(--muted)' }}>{m.reason}</td>
                        <td style={{ padding: '8px 10px', color: 'var(--muted)' }}>{m.banned_by_or_muted_by}</td>
                        <td style={{ padding: '8px 10px', color: m.expires_at ? '#d97706' : '#ef4444' }}>
                          {m.expires_at ? formatDateTime(locale, m.expires_at) : t('admin.mod.permanent')}
                        </td>
                        <td style={{ padding: '8px 10px', textAlign: 'right' }}>
                          <button
                            type="button"
                            className="btn btn-secondary btn-sm"
                            onClick={() => handleUnmute(m.username)}
                          >
                            {t('admin.mod.unmute')}
                          </button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </section>
        </div>
      )}

      {/* ==================================================================== */}
      {/* TAB 4: CHAT LOGS                                                     */}
      {/* ==================================================================== */}
      {activeTab === 'chat' && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
          {/* Search bar */}
          <form
            onSubmit={(e) => {
              void handleFilterChatLogs(e)
            }}
            style={{
              display: 'flex',
              gap: 10,
              flexWrap: 'wrap',
              background: 'var(--surface-soft)',
              padding: '12px 16px',
              borderRadius: 8,
              border: '1px solid var(--line)',
            }}
          >
            <input
              type="text"
              placeholder={t('admin.chat.keywordPlaceholder')}
              value={chatQuery}
              onChange={(e) => setChatQuery(e.target.value)}
              style={{
                flex: 1,
                minWidth: 200,
                padding: '6px 12px',
                borderRadius: 6,
                border: '1px solid var(--frame)',
                background: 'var(--field, rgba(0,0,0,0.15))',
                color: 'var(--text)',
                fontSize: 12,
              }}
            />
            <input
              type="text"
              placeholder={t('admin.chat.senderPlaceholder')}
              value={chatUserFilter}
              onChange={(e) => setChatUserFilter(e.target.value)}
              style={{
                width: 180,
                padding: '6px 12px',
                borderRadius: 6,
                border: '1px solid var(--frame)',
                background: 'var(--field, rgba(0,0,0,0.15))',
                color: 'var(--text)',
                fontSize: 12,
              }}
            />
            <button
              type="submit"
              disabled={chatLoading}
              className="btn btn-primary btn-sm"
            >
              {chatLoading ? t('admin.chat.filtering') : t('admin.chat.filterBtn')}
            </button>
          </form>

          {/* Chat List */}
          <div
            style={{
              background: 'var(--surface)',
              border: '1px solid var(--frame)',
              borderRadius: 8,
              padding: '12px 16px',
              maxHeight: 460,
              overflowY: 'auto',
              display: 'flex',
              flexDirection: 'column',
              gap: 8,
            }}
          >
            {chatLogs.length === 0 ? (
              <p style={{ textAlign: 'center', color: 'var(--muted)', padding: 32 }}>{t('admin.chat.empty')}</p>
            ) : (
              chatLogs.map((msg) => (
                <div
                  key={msg.id}
                  style={{
                    display: 'flex',
                    alignItems: 'baseline',
                    gap: 10,
                    padding: '6px 8px',
                    borderRadius: 6,
                    background: 'var(--surface-soft)',
                    border: '1px solid var(--line)',
                    fontSize: 13,
                  }}
                >
                  <span style={{ fontSize: 11, color: 'var(--muted)', flexShrink: 0 }}>
                    {msg.created_at ? new Date(msg.created_at).toLocaleTimeString(intlLocale(locale)) : ''}
                  </span>
                  <span
                    style={{
                      fontSize: 10,
                      padding: '1px 5px',
                      borderRadius: 4,
                      background: msg.source === 'game' ? 'rgba(34, 197, 94, 0.15)' : 'rgba(56, 189, 248, 0.15)',
                      color: msg.source === 'game' ? '#16a34a' : '#0284c7',
                      fontWeight: 600,
                      flexShrink: 0,
                    }}
                  >
                    {msg.source === 'game' ? t('admin.chat.sourceGame') : t('admin.chat.sourceWeb')}
                  </span>
                  <strong style={{ color: 'var(--text)', flexShrink: 0 }}>{displayPlayerName(msg.sender_name)}:</strong>
                  <span style={{ color: 'var(--text)', wordBreak: 'break-word' }}>{msg.text}</span>
                </div>
              ))
            )}
          </div>
        </div>
      )}

      {/* ==================================================================== */}
      {/* TAB 4B: PLAYER REPORTS TRIAGE                                        */}
      {/* ==================================================================== */}
      {activeTab === 'reports' && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
          <div className="aero-card" style={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', justifyContent: 'space-between', gap: 10 }}>
            <div>
              <h2 style={{ margin: 0, fontSize: 14, fontWeight: 700 }}>{t('admin.reports.title')}</h2>
              <p className="muted" style={{ margin: '2px 0 0', fontSize: 12 }}>
                {t('admin.reports.subtitle')}
              </p>
            </div>
            <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
              <select
                value={reportsFilter}
                onChange={(e) => setReportsFilter(e.target.value as typeof reportsFilter)}
                aria-label={t('admin.reports.filterAria')}
                style={{ padding: '6px 10px', borderRadius: 6, border: '1px solid var(--frame)', background: 'var(--field)', color: 'var(--text)', fontSize: 12 }}
              >
                <option value="open">{reportStatusLabel('open', locale)}</option>
                <option value="reviewed">{reportStatusLabel('reviewed', locale)}</option>
                <option value="resolved">{reportStatusLabel('resolved', locale)}</option>
                <option value="dismissed">{reportStatusLabel('dismissed', locale)}</option>
                <option value="all">{t('admin.reports.allStatuses')}</option>
              </select>
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                disabled={reportsLoading}
                onClick={() => void reloadReports(reportsFilter)}
              >
                {reportsLoading ? t('admin.console.refreshing') : t('admin.console.refresh')}
              </button>
            </div>
          </div>

          {reportsLoading && reports.length === 0 ? (
            <p className="muted" style={{ textAlign: 'center', padding: 24 }}>{t('admin.reports.loading')}</p>
          ) : reports.length === 0 ? (
            <div className="aero-card" style={{ textAlign: 'center', padding: 28 }}>
              <p className="muted" style={{ margin: 0 }}>
                {reportsFilter === 'all'
                  ? t('admin.reports.emptyAll')
                  : t('admin.reports.emptyFiltered', { status: reportStatusLabel(reportsFilter, locale).toLowerCase() })}
              </p>
            </div>
          ) : (
            <div className="aero-list">
              {reports.map((rep) => {
                const badgeTone =
                  rep.status === 'resolved'
                    ? 'ok'
                    : rep.status === 'open'
                    ? 'warn'
                    : rep.status === 'reviewed'
                    ? 'info'
                    : undefined
                const noteVal = reportNotes[rep.id] ?? rep.status_note ?? ''
                const busyThis = updatingReportId === rep.id
                return (
                  <article key={rep.id} className="aero-card" style={{ display: 'grid', gap: 10 }}>
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', gap: 10, flexWrap: 'wrap' }}>
                      <div style={{ display: 'grid', gap: 3 }}>
                        <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                          <span className="aero-badge" data-tone={badgeTone}>{reportStatusLabel(rep.status, locale)}</span>
                          <span className="aero-badge" data-tone="info">{reportKindLabel(rep.kind, locale)}</span>
                          {rep.source && (
                            <span
                              className="aero-badge"
                              data-tone={
                                rep.source === 'game'
                                  ? 'ok'
                                  : rep.source === 'discord'
                                    ? 'accent'
                                    : 'info'
                              }
                            >
                              {reportSourceLabel(rep.source, locale)}
                            </span>
                          )}
                          <strong style={{ fontSize: 14 }}>{rep.subject}</strong>
                        </div>
                        <span className="muted" style={{ fontSize: 12 }}>
                          {t('admin.reports.reporter', {
                            name: rep.reporter_username ? displayPlayerName(rep.reporter_username) : t('admin.reports.webUser'),
                          })}
                          {rep.target_username ? ` · ${t('admin.reports.target', { name: displayPlayerName(rep.target_username) })}` : ''}
                          {' · '}
                          {formatDateTime(locale, rep.created_at)}
                        </span>
                      </div>
                    </div>
                    <p style={{ margin: 0, fontSize: 13, whiteSpace: 'pre-wrap' }}>{rep.body}</p>
                    {rep.comments && rep.comments.length > 0 && (
                      <div style={{ display: 'grid', gap: 6, paddingTop: 8, borderTop: '1px solid var(--line)' }}>
                        <strong style={{ fontSize: 12 }}>{t('admin.reports.repliesTitle')}</strong>
                        {rep.comments.map((c) => (
                          <div key={c.id} style={{ fontSize: 12.5, padding: '6px 8px', borderRadius: 6, background: 'var(--surface-glass, rgba(255,255,255,0.45))' }}>
                            <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap', marginBottom: 2 }}>
                              <span className="aero-badge" data-tone={c.author_role === 'staff' ? 'ok' : 'info'}>
                                {c.author_role === 'staff' ? t('admin.reports.roleStaff') : t('admin.reports.roleReporter')}
                              </span>
                              <strong>{displayPlayerName(c.author_name)}</strong>
                              <span className="aero-badge" data-tone={c.source === 'game' ? 'ok' : c.source === 'discord' ? 'accent' : 'info'}>
                                {reportSourceLabel(c.source, locale)}
                              </span>
                              <span className="muted" style={{ fontSize: 11 }}>{formatDateTime(locale, c.created_at)}</span>
                            </div>
                            <p style={{ margin: 0, whiteSpace: 'pre-wrap' }}>{c.body}</p>
                          </div>
                        ))}
                      </div>
                    )}
                    <div className="field" style={{ display: 'flex', flexWrap: 'wrap', gap: 8, alignItems: 'center', paddingTop: 8, borderTop: '1px solid var(--line)' }}>
                      <input
                        type="text"
                        maxLength={2000}
                        placeholder={t('admin.reports.notePlaceholder')}
                        value={noteVal}
                        onChange={(e) => setReportNotes((prev) => ({ ...prev, [rep.id]: e.target.value }))}
                        onKeyDown={(e) => {
                          if (e.key === 'Enter' && noteVal.trim()) {
                            e.preventDefault()
                            void handleReplyReport(rep.id)
                          }
                        }}
                        style={{ flex: '1 1 220px' }}
                      />
                      <button
                        type="button"
                        className="btn btn-sm btn-primary"
                        disabled={busyThis || !noteVal.trim()}
                        onClick={() => void handleReplyReport(rep.id)}
                      >
                        {t('admin.reports.replyBtn')}
                      </button>
                      <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                        {(['reviewed', 'resolved', 'dismissed', 'open'] as const).map((nextStatus) => (
                          <button
                            key={nextStatus}
                            type="button"
                            className="btn btn-sm btn-secondary"
                            disabled={busyThis || rep.status === nextStatus}
                            onClick={() => void handleUpdateReportStatus(rep.id, nextStatus)}
                          >
                            {reportStatusLabel(nextStatus, locale)}
                          </button>
                        ))}
                      </div>
                    </div>
                  </article>
                )
              })}
            </div>
          )}
        </div>
      )}

      {/* ==================================================================== */}
      {/* TAB 5B: READ-ONLY INVENTORIES & ENDER CHESTS                         */}
      {/* ==================================================================== */}
      {activeTab === 'inventories' && (
        <div className="admin-inv-shell">
          <div className="admin-inv-hero">
            <div className="admin-inv-hero-top">
              <div className="admin-inv-hero-id">
                <img className="admin-inv-hero-icon" src={sidebarIcon} alt="" />
                <div>
                  <h3 style={{ margin: 0, fontSize: 15, fontWeight: 700 }}>{t('admin.inv.title')}</h3>
                  <p style={{ margin: '2px 0 0', fontSize: 12, color: 'var(--muted)' }}>{t('admin.inv.subtitle')}</p>
                </div>
              </div>
              <span className="aero-badge" data-tone="good" style={{ fontSize: 11, display: 'inline-flex', alignItems: 'center', gap: 5 }}>
                <img src={pc2Icon} alt="" style={{ width: 13, height: 13, objectFit: 'contain' }} />
                <span>{t('admin.inv.readOnlyBadge')}</span>
              </span>
            </div>

            <form
              className="admin-inv-search-row"
              onSubmit={(e) => {
                e.preventDefault()
                const q = inspectQuery.trim()
                void loadInspectList(q)
                if (q) {
                  setInspectSelectedSlot(null)
                  setInspectSubIndex(null)
                  setInspectTarget(q)
                }
              }}
            >
              <div className="inv-search-wrap" style={{ flex: '1 1 240px', maxWidth: 420 }}>
                <svg
                  className="inv-search-ico"
                  viewBox="0 0 20 20"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="1.8"
                  aria-hidden="true"
                >
                  <circle cx="9" cy="9" r="5.5" />
                  <path d="M13.5 13.5L17 17" strokeLinecap="round" />
                </svg>
                <input
                  type="text"
                  className="inv-search-input"
                  value={inspectQuery}
                  onChange={(e) => setInspectQuery(e.target.value)}
                  placeholder={t('admin.inv.searchPlaceholder')}
                />
              </div>
              <button type="submit" className="btn btn-primary btn-sm" disabled={inspectListLoading}>
                {t('admin.inv.searchBtn')}
              </button>
              {inspectTarget && (
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  onClick={() => {
                    playSound('click')
                    setInspectTarget((prev) => (prev ? `${prev}` : null))
                    void (async () => {
                      setInspectLoading(true)
                      try {
                        const data = await getAdminPlayerInventory(inspectTarget)
                        setInspectData(data)
                      } catch {
                        setError(t('admin.inv.errLoad'))
                      } finally {
                        setInspectLoading(false)
                      }
                    })()
                  }}
                >
                  {t('admin.inv.refreshBtn')}
                </button>
              )}
            </form>
          </div>

          <div className="admin-inspect-layout">
            {/* Player Directory */}
            <aside className="admin-inv-sidebar">
              <div className="admin-inv-sidebar-head">
                {t('admin.inv.playersHeading', { count: inspectList.length })}
              </div>
              {inspectListLoading ? (
                <div style={{ fontSize: 12, color: 'var(--muted)', padding: 8 }}>{t('admin.inv.loadingList')}</div>
              ) : inspectList.length === 0 ? (
                <div style={{ fontSize: 12, color: 'var(--muted)', padding: 8 }}>{t('admin.inv.emptyList')}</div>
              ) : (
                inspectList.map((entry) => {
                  const selected = inspectTarget?.toLowerCase() === entry.uuid.toLowerCase()
                    || inspectData?.uuid.toLowerCase() === entry.uuid.toLowerCase()
                  return (
                    <button
                      key={entry.uuid}
                      type="button"
                      className="admin-inv-player-btn"
                      data-selected={selected || undefined}
                      onClick={() => openPlayerInspect(entry.uuid)}
                    >
                      <span style={{ fontWeight: selected ? 700 : 600, fontSize: 13, overflow: 'hidden', textOverflow: 'ellipsis' }}>
                        {displayPlayerName(entry.username)}
                      </span>
                      <span className="aero-badge" style={{ fontSize: 10, flexShrink: 0 }}>
                        {entry.has_inventory && entry.has_ender_chest
                          ? t('admin.inv.hasBoth')
                          : entry.has_inventory
                            ? t('admin.inv.hasInvOnly')
                            : t('admin.inv.noDataYet')}
                      </span>
                    </button>
                  )
                })
              )}
            </aside>

            {/* Snapshot Viewer */}
            <section className="admin-inv-viewer">
              {!inspectTarget ? (
                <div style={{ padding: 28, textAlign: 'center', color: 'var(--muted)', fontSize: 13 }}>
                  {t('admin.inv.selectPrompt')}
                </div>
              ) : inspectLoading && !inspectData ? (
                <div style={{ padding: 28, textAlign: 'center', color: 'var(--muted)', fontSize: 13 }}>
                  {t('admin.inv.loadingPlayer')}
                </div>
              ) : !inspectData ? (
                <div style={{ padding: 28, textAlign: 'center', color: 'var(--muted)', fontSize: 13 }}>
                  {t('admin.inv.noSnapshot')}
                </div>
              ) : (() => {
                const invSummary = summarizeInventorySlots(inspectData.slots)
                const ecSlots = inspectData.ender_chest
                const ecOccupied = ecSlots ? ecSlots.filter((s) => s !== null).length : 0
                const ecTotalItems = ecSlots ? ecSlots.reduce((sum, s) => sum + (s ? s.amount : 0), 0) : 0
                const capUsed = inspectViewMode === 'inventory' ? invSummary.occupiedSlots : ecOccupied
                const capTotal = inspectViewMode === 'inventory' ? invSummary.totalSlots : (ecSlots?.length ?? 27)
                const capItems = inspectViewMode === 'inventory' ? invSummary.totalItems : ecTotalItems
                const capPct = capTotal > 0 ? Math.min(100, Math.round((capUsed / capTotal) * 100)) : 0
                const hasActiveGrid = inspectViewMode === 'inventory' ? inspectData.slots !== null : ecSlots !== null

                return (
                <>
                  <div className="admin-inv-viewer-head">
                    <div className="admin-inv-viewer-id">
                      <div className="admin-inv-viewer-title-row">
                        <h4 className="admin-inv-viewer-title">
                          {displayPlayerName(inspectData.username)}
                        </h4>
                        {inspectData.updated_at && (
                          <span className="inv-sync-pill">
                            {t('admin.inv.updatedAt', { time: formatDateTime(locale, inspectData.updated_at) })}
                          </span>
                        )}
                      </div>
                      <code className="admin-inv-uuid">{inspectData.uuid}</code>
                    </div>

                    <div className="admin-inv-viewer-actions">
                      {hasActiveGrid && (
                        <div className="inv-capacity-card">
                          <div className="inv-capacity-text">
                            <strong>{t('inv.occupiedSlots', { used: capUsed, total: capTotal })}</strong>
                            <span>{t('inv.totalItems', { count: capItems })}</span>
                          </div>
                          <div className="inv-liquid-track" aria-hidden="true">
                            <div className="inv-liquid-fill" style={{ width: `${capPct}%` }} />
                          </div>
                        </div>
                      )}
                      <div className="aero-tabs" role="tablist">
                        <button
                          type="button"
                          role="tab"
                          aria-selected={inspectViewMode === 'inventory'}
                          className="aero-tab"
                          onClick={() => {
                            playSound('click')
                            setInspectViewMode('inventory')
                            setInspectSelectedSlot(null)
                            setInspectSubIndex(null)
                          }}
                        >
                          {t('admin.inv.modeInventory')}
                        </button>
                        <button
                          type="button"
                          role="tab"
                          aria-selected={inspectViewMode === 'ender_chest'}
                          className="aero-tab"
                          onClick={() => {
                            playSound('click')
                            setInspectViewMode('ender_chest')
                            setInspectSelectedSlot(null)
                            setInspectSubIndex(null)
                          }}
                        >
                          {t('admin.inv.modeEnderChest')}
                        </button>
                      </div>
                    </div>
                  </div>

                  {inspectViewMode === 'inventory' ? (
                    !inspectData.slots ? (
                      <div className="admin-inv-detail-empty" style={{ textAlign: 'center', padding: 20 }}>
                        {t('admin.inv.noSnapshot')}
                      </div>
                    ) : (
                      <div className="inv-trays">
                        <section className="inv-tray inv-tray-equipment">
                          <div className="inv-tray-head">
                            <h5 className="inv-section-title">{t('admin.inv.armorSection')}</h5>
                            <span className="inv-section-meta">
                              {t('inv.equippedBadge', { count: invSummary.equippedCount })}
                            </span>
                          </div>
                          <div className="inv-equipment-row">
                            <div className="inv-equipment-armor">
                              <ItemBubble
                                slot={inspectData.slots[39] ?? null}
                                label={t('inv.armor.helmet')}
                                slotKind="helmet"
                                selected={inspectSelectedSlot === 39}
                                onSelect={() => selectInspectSlot(39)}
                              />
                              <ItemBubble
                                slot={inspectData.slots[38] ?? null}
                                label={t('inv.armor.chestplate')}
                                slotKind="chestplate"
                                selected={inspectSelectedSlot === 38}
                                onSelect={() => selectInspectSlot(38)}
                              />
                              <ItemBubble
                                slot={inspectData.slots[37] ?? null}
                                label={t('inv.armor.leggings')}
                                slotKind="leggings"
                                selected={inspectSelectedSlot === 37}
                                onSelect={() => selectInspectSlot(37)}
                              />
                              <ItemBubble
                                slot={inspectData.slots[36] ?? null}
                                label={t('inv.armor.boots')}
                                slotKind="boots"
                                selected={inspectSelectedSlot === 36}
                                onSelect={() => selectInspectSlot(36)}
                              />
                            </div>
                            <div className="inv-equipment-sep" aria-hidden="true" />
                            <div className="inv-equipment-hand">
                              <ItemBubble
                                slot={inspectData.slots[40] ?? null}
                                label={t('inv.armor.offhand')}
                                slotKind="offhand"
                                selected={inspectSelectedSlot === 40}
                                onSelect={() => selectInspectSlot(40)}
                              />
                            </div>
                          </div>
                        </section>

                        <section className="inv-tray inv-tray-storage">
                          <div className="inv-tray-head">
                            <h5 className="inv-section-title">{t('admin.inv.mainSection')}</h5>
                            <span className="inv-section-meta">{t('inv.section.mainMeta')}</span>
                          </div>
                          <div className="inv-grid inv-main-grid">
                            {inspectData.slots.slice(9, 36).map((slot, index) => (
                              <ItemBubble
                                key={`adm-main-${index}`}
                                slot={slot}
                                selected={inspectSelectedSlot === index + 9}
                                onSelect={() => selectInspectSlot(index + 9)}
                              />
                            ))}
                          </div>

                          <div className="inv-tray-divider" aria-hidden="true" />

                          <div className="inv-tray-head">
                            <h5 className="inv-section-title">{t('admin.inv.hotbarSection')}</h5>
                            <span className="inv-section-meta">{t('inv.section.hotbarMeta')}</span>
                          </div>
                          <div className="inv-grid inv-main-grid">
                            {inspectData.slots.slice(0, 9).map((slot, index) => (
                              <ItemBubble
                                key={`adm-hot-${index}`}
                                slot={slot}
                                badgeIndex={index + 1}
                                selected={inspectSelectedSlot === index}
                                onSelect={() => selectInspectSlot(index)}
                              />
                            ))}
                          </div>
                        </section>
                      </div>
                    )
                  ) : !inspectData.ender_chest ? (
                    <div className="admin-inv-detail-empty" style={{ textAlign: 'center', padding: 20 }}>
                      {t('admin.inv.noEnderSnapshot')}
                    </div>
                  ) : (
                    <section className="inv-tray inv-tray-storage">
                      <div className="inv-tray-head">
                        <h5 className="inv-section-title">{t('admin.inv.enderSection')}</h5>
                        <span className="inv-section-meta">{ecOccupied}/{ecSlots?.length ?? 27}</span>
                      </div>
                      <div className="inv-grid inv-main-grid">
                        {inspectData.ender_chest.map((slot, index) => (
                          <ItemBubble
                            key={`adm-ec-${index}`}
                            slot={slot}
                            selected={inspectSelectedSlot === index}
                            onSelect={() => selectInspectSlot(index)}
                          />
                        ))}
                      </div>
                    </section>
                  )}

                  {/* Selected Slot Read-Only Details */}
                  {(() => {
                    const activeArray = inspectViewMode === 'inventory' ? inspectData.slots : inspectData.ender_chest
                    const activeItem = inspectSelectedSlot !== null && activeArray ? activeArray[inspectSelectedSlot] : null
                    if (!activeItem) {
                      return (
                        <div className="admin-inv-detail-empty">
                          {t('admin.inv.emptySlotDetail')}
                        </div>
                      )
                    }
                    const dur = durabilityParts(activeItem)
                    const durPct = dur ? Math.max(4, Math.min(100, Math.round((dur.remaining / dur.max) * 100))) : 0
                    const durLevel = dur ? (dur.remaining / dur.max > 0.5 ? 'ok' : dur.remaining / dur.max > 0.25 ? 'warn' : 'low') : 'ok'
                    const enchants = enchantmentList(activeItem, locale)
                    const customIco = getCustomItemIcon(activeItem)
                    const previewSrc = customIco ?? activeItem.icon ?? sidebarIcon
                    const isContainer = isContainerSlot(activeItem)
                    const isShulker = isShulkerBoxKey(activeItem.key)
                    const hasContentsField = Array.isArray(activeItem.contents)
                    const containerGrid = hasContentsField
                      ? isShulker
                        ? buildShulkerGrid(activeItem.contents)
                        : activeItem.contents!
                      : []
                    const containerSummary = summarizeContainerContents(activeItem.contents)
                    const subItem =
                      inspectSubIndex !== null && inspectSubIndex >= 0 && inspectSubIndex < containerGrid.length
                        ? containerGrid[inspectSubIndex]
                        : null
                    const subDur = subItem ? durabilityParts(subItem) : null
                    const subEnchants = subItem ? enchantmentList(subItem, locale) : []
                    const subNested = subItem && Array.isArray(subItem.contents) ? subItem.contents : null
                    return (
                      <div className="admin-inv-detail">
                        <div className="admin-inv-detail-head">
                          <div
                            className={`inv-bubble inv-preview-tile${enchants.length > 0 ? ' inv-enchanted' : ''}`}
                            aria-hidden="true"
                          >
                            <img
                              className="inv-icon"
                              src={previewSrc}
                              alt=""
                              draggable={false}
                              style={customIco ? { imageRendering: 'pixelated' } : undefined}
                            />
                          </div>
                          <div className="admin-inv-detail-meta">
                            <span className="inv-slot-tag">
                              {t('admin.inv.selectedSlot', { slot: inspectSelectedSlot ?? 0 })}
                            </span>
                            <h4>{itemName(activeItem, locale)}</h4>
                            <code style={{ fontSize: 11, color: 'var(--muted)' }}>{activeItem.key}</code>
                          </div>
                        </div>

                        <div className="inv-meta-grid">
                          <div className="inv-meta-row">
                            <span>{t('admin.inv.amount', { count: activeItem.amount })}</span>
                            <strong>×{activeItem.amount}</strong>
                          </div>
                          {dur && (
                            <>
                              <div className="inv-meta-row">
                                <span>{t('admin.inv.durability', { dmg: dur.remaining, max: dur.max })}</span>
                                <strong>{dur.remaining} / {dur.max}</strong>
                              </div>
                              <div className="admin-inv-wear-bar" aria-hidden="true">
                                <div
                                  className="admin-inv-wear-fill"
                                  data-level={durLevel}
                                  style={{ width: `${durPct}%` }}
                                />
                              </div>
                            </>
                          )}
                          {enchants.length > 0 && (
                            <div className="inv-ench-chips" style={{ marginTop: 2 }}>
                              {enchants.map((ench) => (
                                <span key={ench.name} className="inv-ench-chip">
                                  {ench.name}{ench.level ? ` ${ench.level}` : ''}
                                </span>
                              ))}
                            </div>
                          )}
                        </div>

                        {isContainer && (
                          <div className="admin-container-viewer">
                            <div style={{ fontSize: 12, fontWeight: 600, color: 'var(--muted)' }}>
                              {isShulker
                                ? t('admin.inv.shulkerContents')
                                : t('admin.inv.bundleContents', {
                                    count: containerSummary.stacks,
                                    items: containerSummary.totalItems,
                                  })}
                            </div>
                            {!hasContentsField ? (
                              <div style={{ fontSize: 12, color: 'var(--muted)' }}>{t('admin.inv.containerStale')}</div>
                            ) : activeItem.contents!.length === 0 ? (
                              <div style={{ fontSize: 12, color: 'var(--muted)' }}>{t('admin.inv.containerEmpty')}</div>
                            ) : (
                              <>
                                <div className="inv-grid inv-main-grid">
                                  {containerGrid.map((child, idx) => (
                                    <ItemBubble
                                      key={`adm-sub-${idx}`}
                                      slot={child}
                                      selected={inspectSubIndex === idx}
                                      onSelect={() => {
                                        if (child) {
                                          playSound('click')
                                          setInspectSubIndex((prev) => (prev === idx ? null : idx))
                                        }
                                      }}
                                    />
                                  ))}
                                </div>
                                {subItem && (
                                  <div className="admin-container-subdetail">
                                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8 }}>
                                      <strong style={{ fontSize: 12 }}>
                                        {t('admin.inv.nestedDetailTitle')}: {itemName(subItem, locale)}
                                      </strong>
                                      <button
                                        type="button"
                                        className="btn btn-quiet"
                                        style={{ fontSize: 11, padding: '2px 8px', minHeight: 22 }}
                                        onClick={() => setInspectSubIndex(null)}
                                      >
                                        {t('admin.inv.closeNested')}
                                      </button>
                                    </div>
                                    <div style={{ fontSize: 11, color: 'var(--muted)' }}>
                                      <code>{subItem.key}</code> · {t('admin.inv.amount', { count: subItem.amount })}
                                      {subDur ? ` · ${t('admin.inv.durability', { dmg: subDur.remaining, max: subDur.max })}` : ''}
                                    </div>
                                    {subEnchants.length > 0 && (
                                      <div className="inv-ench-chips" style={{ marginTop: 2 }}>
                                        {subEnchants.map((ench) => (
                                          <span key={ench.name} className="inv-ench-chip">
                                            {ench.name}{ench.level ? ` ${ench.level}` : ''}
                                          </span>
                                        ))}
                                      </div>
                                    )}
                                    {subNested && (
                                      <div style={{ fontSize: 11, color: 'var(--muted)', marginTop: 4 }}>
                                        {subNested.length === 0
                                          ? t('admin.inv.containerEmpty')
                                          : `${t('inv.containerItems', { count: subNested.length })}: ${subNested
                                              .map((inner) => `${itemName(inner, locale)}${inner.amount > 1 ? ` ×${inner.amount}` : ''}`)
                                              .join(', ')}`}
                                      </div>
                                    )}
                                  </div>
                                )}
                              </>
                            )}
                          </div>
                        )}
                      </div>
                    )
                  })()}
                </>
                )
              })()}
            </section>
          </div>
        </div>
      )}

      {/* ==================================================================== */}
      {/* TAB 6: SECURITY & AUDIT                                              */}
      {/* ==================================================================== */}
      {activeTab === 'anticheat' && (
        <section className="aero-section" style={{ padding: 14 }}>
          <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8, alignItems: 'center', marginBottom: 12 }}>
            <h2 style={{ margin: 0, fontSize: 15, marginRight: 'auto' }}>{t('admin.anticheat.title')}</h2>
            <input
              type="search"
              className="aero-input"
              placeholder={t('admin.anticheat.searchPlaceholder')}
              value={anticheatQuery}
              onChange={(e) => setAnticheatQuery(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter') void loadAnticheatLogs(anticheatQuery, anticheatEventFilter)
              }}
              style={{ minWidth: 220 }}
            />
            <select
              className="aero-input"
              value={anticheatEventFilter}
              onChange={(e) => {
                const next = e.target.value
                setAnticheatEventFilter(next)
                void loadAnticheatLogs(anticheatQuery, next)
              }}
            >
              <option value="">{t('admin.anticheat.allEvents')}</option>
              {anticheatEvents.map((ev) => (
                <option key={ev} value={ev}>{ev}</option>
              ))}
            </select>
            <button
              type="button"
              className="btn btn-secondary btn-sm"
              disabled={anticheatLoading}
              onClick={() => { void loadAnticheatLogs(anticheatQuery, anticheatEventFilter) }}
            >
              {anticheatLoading ? t('admin.console.refreshing') : t('admin.console.refresh')}
            </button>
          </div>
          {anticheatLoading && anticheatLogs.length === 0 ? (
            <p style={{ color: 'var(--muted)', textAlign: 'center', padding: 16 }}>{t('admin.console.refreshing')}</p>
          ) : anticheatLogs.length === 0 ? (
            <p style={{ color: 'var(--muted)', textAlign: 'center', padding: 16 }}>{t('admin.anticheat.empty')}</p>
          ) : (
            <div style={{ overflowX: 'auto' }}>
              <table className="aero-table" style={{ width: '100%' }}>
                <thead>
                  <tr>
                    <th>ID</th>
                    <th>Time</th>
                    <th>Event</th>
                    <th>Details</th>
                    <th>Account</th>
                  </tr>
                </thead>
                <tbody>
                  {anticheatLogs.map((entry) => (
                    <tr key={entry.id}>
                      <td style={{ whiteSpace: 'nowrap', opacity: 0.75 }}>#{entry.id}</td>
                      <td style={{ whiteSpace: 'nowrap', fontSize: 12 }}>{entry.at}</td>
                      <td>
                        <span
                          className="aero-badge"
                          data-tone={entry.event === 'anticheat_kick' ? 'error' : 'warn'}
                        >
                          {entry.event}
                        </span>
                      </td>
                      <td style={{ fontSize: 12 }}>{entry.detail || '—'}</td>
                      <td style={{ fontSize: 12, whiteSpace: 'nowrap' }}>{entry.login || '—'}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </section>
      )}

      {activeTab === 'security' && (
        <AdminSecurityTab
          visible={visible && activeTab === 'security'}
          onError={setError}
          onSuccess={setSuccessMessage}
        />
      )}

      {/* ==================================================================== */}
      {/* TAB 7: MARKETPLACE MODERATION & SYSTEM MAIL                          */}
      {/* ==================================================================== */}
      {activeTab === 'market' && (
        <AdminMarketMailTab
          visible={visible && activeTab === 'market'}
          onError={setError}
          onSuccess={setSuccessMessage}
        />
      )}

      {/* ==================================================================== */}
      {/* TAB 8: SERVER CONTROLS & ANNOUNCEMENTS                               */}
      {/* ==================================================================== */}
      {activeTab === 'server' && (
        <AdminServerControlTab
          visible={visible && activeTab === 'server'}
          onError={setError}
          onSuccess={setSuccessMessage}
        />
      )}

      {activeTab === 'news' && (
        <AdminNewsTab visible={visible && activeTab === 'news'} />
      )}

      {activeTab === 'roles' && isAdmin && (
        <AdminRolesTab
          visible={visible && activeTab === 'roles'}
          onError={setError}
          onSuccess={setSuccessMessage}
        />
      )}

      {/* ==================================================================== */}
      {/* TAB 5: ECONOMY & TRANSACTIONS                                        */}
      {/* ==================================================================== */}
      {activeTab === 'economy' && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
          {isFullAdmin && casinoPool && (
            <section
              style={{
                padding: '16px 20px',
                background: 'var(--surface)',
                border: '1px solid var(--frame)',
                borderRadius: 8,
                boxShadow: 'inset 0 1px 0 rgba(255,255,255,0.15)',
              }}
            >
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 12, flexWrap: 'wrap', gap: 8 }}>
                <span style={{ fontSize: 13, fontWeight: 600, color: 'var(--text)' }}>
                  {locale === 'en' ? 'Casino Dynamic Pool (read-only)' : 'Динамический пул казино (только чтение)'}
                </span>
                <span style={{ fontSize: 12, color: 'var(--muted)' }}>
                  {locale === 'en'
                    ? `Max bet: ${formatNumber(locale, casinoPool.effective_max_bet)} / ${formatNumber(locale, casinoPool.hard_max_bet)}`
                    : `Макс. ставка: ${formatNumber(locale, casinoPool.effective_max_bet)} / ${formatNumber(locale, casinoPool.hard_max_bet)}`}
                </span>
              </div>
              <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(140px, 1fr))', gap: 10 }}>
                <div style={{ padding: '10px 12px', borderRadius: 8, background: 'var(--surface-soft)' }}>
                  <div style={{ fontSize: 11, color: 'var(--muted)' }}>{locale === 'en' ? 'Pool balance' : 'Баланс пула'}</div>
                  <div style={{ fontSize: 18, fontWeight: 700, color: 'var(--text)' }}>{formatNumber(locale, casinoPool.balance)}</div>
                </div>
                <div style={{ padding: '10px 12px', borderRadius: 8, background: 'var(--surface-soft)' }}>
                  <div style={{ fontSize: 11, color: 'var(--muted)' }}>{locale === 'en' ? 'Dynamic RTP' : 'Динамический RTP'}</div>
                  <div style={{ fontSize: 18, fontWeight: 700, color: 'var(--text)' }}>{(casinoPool.dynamic_rtp_x10000 / 100).toFixed(2)}%</div>
                </div>
                <div style={{ padding: '10px 12px', borderRadius: 8, background: 'var(--surface-soft)' }}>
                  <div style={{ fontSize: 11, color: 'var(--muted)' }}>{locale === 'en' ? 'Total burned (5%)' : 'Сожжено (5%)'}</div>
                  <div style={{ fontSize: 18, fontWeight: 700, color: 'var(--text)' }}>{formatNumber(locale, casinoPool.total_burned)}</div>
                </div>
                <div style={{ padding: '10px 12px', borderRadius: 8, background: 'var(--surface-soft)' }}>
                  <div style={{ fontSize: 11, color: 'var(--muted)' }}>{locale === 'en' ? 'Total wagered' : 'Всего ставок'}</div>
                  <div style={{ fontSize: 18, fontWeight: 700, color: 'var(--text)' }}>{formatNumber(locale, casinoPool.total_wagered)}</div>
                </div>
                <div style={{ padding: '10px 12px', borderRadius: 8, background: 'var(--surface-soft)' }}>
                  <div style={{ fontSize: 11, color: 'var(--muted)' }}>{locale === 'en' ? 'Total paid' : 'Всего выплачено'}</div>
                  <div style={{ fontSize: 18, fontWeight: 700, color: 'var(--text)' }}>{formatNumber(locale, casinoPool.total_paid)}</div>
                </div>
              </div>
            </section>
          )}
          {isFullAdmin && (
            economyLoading && accounts.length === 0 ? (
              <p style={{ color: 'var(--muted)', textAlign: 'center', padding: 32 }}>{t('admin.econ.loadingAccounts')}</p>
            ) : accounts.length === 0 ? (
              <div style={{ textAlign: 'center', padding: 32, background: 'var(--surface-soft)', borderRadius: 8 }}>
                <p style={{ margin: 0, color: 'var(--muted)' }}>
                  {t('admin.econ.noAccounts')}
                </p>
              </div>
            ) : (
              <>
              {/* Target Account Selector */}
              <section
                style={{
                  padding: '16px 20px',
                  background: 'var(--surface)',
                  border: '1px solid var(--frame)',
                  borderRadius: 8,
                  boxShadow: 'inset 0 1px 0 rgba(255,255,255,0.15)',
                }}
              >
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 12 }}>
                  <span style={{ fontSize: 13, fontWeight: 600, color: 'var(--text)' }}>{t('admin.econ.targetAccount')}</span>
                  <span style={{ fontSize: 12, color: 'var(--muted)' }}>
                    {t('admin.econ.accountsCount', {
                      count: accounts.length,
                      label: accounts.length === 1 ? t('admin.econ.accountOne') : t('admin.econ.accountMany'),
                    })}
                  </span>
                </div>

                <div style={{ display: 'flex', flexWrap: 'wrap', gap: 10 }}>
                  {accounts.map((acc) => {
                    const isSelected = acc.uuid === selectedUuid
                    return (
                      <button
                        key={acc.uuid}
                        type="button"
                        onClick={() => {
                          playSound('click')
                          setSelectedUuid(acc.uuid)
                          setSuccessMessage('')
                          setError('')
                        }}
                        style={{
                          display: 'flex',
                          alignItems: 'center',
                          gap: 10,
                          padding: '8px 14px',
                          borderRadius: 6,
                          border: isSelected
                            ? '1px solid var(--primary-edge, #0284c7)'
                            : '1px solid var(--line)',
                          background: isSelected
                            ? 'linear-gradient(rgba(14, 165, 233, 0.2), rgba(2, 132, 199, 0.3))'
                            : 'var(--surface-soft)',
                          color: 'var(--text)',
                          cursor: 'pointer',
                          fontWeight: isSelected ? 600 : 400,
                          transition: 'all 150ms ease',
                        }}
                      >
                        <span className="aero-avatar-chip" aria-hidden="true">
                          {displayPlayerName(acc.username).slice(0, 2).toUpperCase()}
                        </span>
                        <span>{displayPlayerName(acc.username)}</span>
                        {acc.is_self && (
                          <span
                            style={{
                              fontSize: 10,
                              padding: '2px 6px',
                              borderRadius: 4,
                              background: 'rgba(14, 165, 233, 0.25)',
                              color: '#0284c7',
                              fontWeight: 700,
                              textTransform: 'uppercase',
                            }}
                          >
                            {t('admin.econ.you')}
                          </span>
                        )}
                        <span style={{ fontSize: 12, color: 'var(--muted)', marginLeft: 4 }}>
                          ({formatCoinsLabel(acc.coins, locale)})
                        </span>
                      </button>
                    )
                  })}
                </div>
              </section>

              {selectedAccount && (
                <>
                  {/* Current Balance Display Card */}
                  <div
                    style={{
                      display: 'flex',
                      alignItems: 'center',
                      justifyContent: 'space-between',
                      padding: '20px 24px',
                      background: 'var(--surface-soft)',
                      border: '1px solid var(--line)',
                      borderRadius: 8,
                    }}
                  >
                    <div>
                      <div
                        style={{
                          fontSize: 12,
                          fontWeight: 600,
                          color: 'var(--muted)',
                          textTransform: 'uppercase',
                          letterSpacing: 0.5,
                        }}
                      >
                        {t('admin.econ.currentBalance')}
                      </div>
                      <div style={{ display: 'flex', alignItems: 'center', gap: 10, marginTop: 6 }}>
                        <img src={coinIcon} alt="" style={{ width: 28, height: 28 }} />
                        <span
                          style={{
                            fontSize: 26,
                            fontWeight: 800,
                            color: 'var(--text)',
                            fontVariantNumeric: 'tabular-nums',
                          }}
                        >
                          {formatCoinsLabel(selectedAccount.coins, locale)}
                        </span>
                      </div>
                    </div>

                    <div style={{ textAlign: 'right', display: 'flex', flexDirection: 'column', alignItems: 'flex-end', gap: 6 }}>
                      <div style={{ fontSize: 12, color: 'var(--muted)' }}>{t('admin.econ.charUuid')}</div>
                      <code style={{ fontSize: 11, color: 'var(--text)', opacity: 0.8 }}>{selectedAccount.uuid}</code>
                      <button
                        type="button"
                        className="btn btn-secondary btn-sm"
                        onClick={() => openPlayerInspect(selectedAccount.uuid)}
                      >
                        {t('admin.inv.inspectBtn')}
                      </button>
                    </div>
                  </div>

                  {/* Quick Add Presets */}
                  <section
                    style={{
                      padding: '16px 20px',
                      background: 'var(--surface)',
                      border: '1px solid var(--frame)',
                      borderRadius: 8,
                    }}
                  >
                    <div style={{ fontSize: 13, fontWeight: 600, marginBottom: 10, color: 'var(--text)' }}>
                      {t('admin.econ.quickGrants')}
                    </div>
                    <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
                      {presets.map((preset) => (
                        <button
                          key={preset.amount}
                          type="button"
                          className="btn btn-secondary btn-sm"
                          disabled={submittingEconomy}
                          onClick={() => handleApplyEconomy('add', preset.amount)}
                        >
                          {preset.label}
                        </button>
                      ))}
                      <button
                        type="button"
                        className="btn btn-danger btn-sm"
                        disabled={submittingEconomy}
                        onClick={() => handleApplyEconomy('set', 0)}
                        style={{ marginLeft: 'auto' }}
                      >
                        {t('admin.econ.resetZero')}
                      </button>
                    </div>
                  </section>

                  {/* Custom Adjustment Form */}
                  <section
                    style={{
                      padding: '20px',
                      background: 'var(--surface)',
                      border: '1px solid var(--frame)',
                      borderRadius: 8,
                      display: 'flex',
                      flexDirection: 'column',
                      gap: 16,
                    }}
                  >
                    <div style={{ fontSize: 13, fontWeight: 600, color: 'var(--text)' }}>
                      {t('admin.econ.customTitle')}
                    </div>

                    {/* Operation Picker */}
                    <div
                      style={{
                        display: 'flex',
                        gap: 6,
                        background: 'var(--surface-soft)',
                        padding: 4,
                        borderRadius: 6,
                        width: 'fit-content',
                      }}
                    >
                      {(['set', 'add', 'subtract'] as Operation[]).map((op) => {
                        const active = operation === op
                        const labels: Record<Operation, string> = {
                          set: t('admin.econ.opSet'),
                          add: t('admin.econ.opAdd'),
                          subtract: t('admin.econ.opSubtract'),
                        }
                        return (
                          <button
                            key={op}
                            type="button"
                            className={`btn btn-sm ${active ? 'btn-primary' : 'btn-ghost'}`}
                            onClick={() => {
                              playSound('click')
                              setOperation(op)
                            }}
                          >
                            {labels[op]}
                          </button>
                        )
                      })}
                    </div>

                    {/* Input & Action */}
                    <form
                      onSubmit={(e) => {
                        e.preventDefault()
                        if (validAmount) {
                          handleApplyEconomy(operation, parsedAmount)
                        }
                      }}
                      style={{ display: 'flex', flexDirection: 'column', gap: 12 }}
                    >
                      <div style={{ display: 'flex', gap: 10, alignItems: 'center' }}>
                        <div style={{ position: 'relative', flex: 1 }}>
                          <input
                            type="text"
                            inputMode="numeric"
                            placeholder={t('admin.econ.amountPlaceholder')}
                            value={amountInput}
                            onChange={(e) => setAmountInput(e.target.value)}
                            style={{
                              width: '100%',
                              minHeight: 40,
                              padding: '8px 12px',
                              borderRadius: 6,
                              border: '1px solid var(--frame)',
                              background: 'var(--field, rgba(0,0,0,0.15))',
                              color: 'var(--text)',
                              fontSize: 14,
                              fontVariantNumeric: 'tabular-nums',
                            }}
                          />
                        </div>

                        <button
                          type="submit"
                          disabled={submittingEconomy || !validAmount}
                          className="btn btn-primary"
                        >
                          {submittingEconomy ? t('admin.econ.applying') : t('admin.econ.apply')}
                        </button>
                      </div>

                      {previewNewBalance !== null && (
                        <div style={{ fontSize: 12, color: 'var(--muted)', display: 'flex', gap: 6 }}>
                          <span>{t('admin.econ.resultingBalance')}</span>
                          <strong style={{ color: 'var(--text)' }}>
                            {formatCoinsLabel(previewNewBalance, locale)}
                          </strong>
                        </div>
                      )}
                    </form>
                  </section>
                </>
              )}
              </>
            )
          )}

          {/* Transactions Audit Log (visible to all admins; highlights admin coin grants in red) */}
          <section
            style={{
              padding: '16px 20px',
              background: 'var(--surface)',
              border: '1px solid var(--frame)',
              borderRadius: 8,
            }}
          >
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10, marginBottom: 12 }}>
              <div>
                <h2 style={{ margin: 0, fontSize: 14, fontWeight: 700, color: 'var(--text)' }}>
                  {t('admin.tx.title')}
                </h2>
                <p style={{ margin: '2px 0 0', fontSize: 12, color: 'var(--muted)' }}>
                  {t('admin.tx.subtitle')}
                </p>
              </div>
              <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                <label style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 12, color: 'var(--text)', cursor: 'pointer' }}>
                  <input
                    type="checkbox"
                    checked={onlyAdminGrants}
                    onChange={(e) => setOnlyAdminGrants(e.target.checked)}
                  />
                  {t('admin.tx.onlyAdmin')}
                </label>
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  onClick={() => {
                    playSound('click')
                    void refreshTransactions(onlyAdminGrants)
                  }}
                  disabled={transactionsLoading}
                >
                  {transactionsLoading ? t('admin.console.refreshing') : t('admin.console.refresh')}
                </button>
              </div>
            </div>

            {transactionsLoading && transactions.length === 0 ? (
              <p style={{ color: 'var(--muted)', textAlign: 'center', padding: 20 }}>{t('admin.tx.loading')}</p>
            ) : transactions.length === 0 ? (
              <p style={{ color: 'var(--muted)', textAlign: 'center', padding: 20 }}>{t('admin.tx.empty')}</p>
            ) : (
              <div style={{ overflowX: 'auto', maxHeight: 420, overflowY: 'auto' }}>
                <table style={{ width: '100%', borderCollapse: 'collapse', fontSize: 12 }}>
                  <thead>
                    <tr style={{ borderBottom: '1px solid var(--line)', textAlign: 'left', color: 'var(--muted)' }}>
                      <th style={{ padding: '8px' }}>{t('admin.tx.colTime')}</th>
                      <th style={{ padding: '8px' }}>{t('admin.tx.colType')}</th>
                      <th style={{ padding: '8px' }}>{t('admin.tx.colPlayer')}</th>
                      <th style={{ padding: '8px' }}>{t('admin.tx.colDelta')}</th>
                      <th style={{ padding: '8px' }}>{t('admin.tx.colBalance')}</th>
                      <th style={{ padding: '8px' }}>{t('admin.tx.colReason')}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {transactions.map((tx) => {
                      const deltaText =
                        tx.delta >= 0
                          ? `+${formatCoinsLabel(tx.delta, locale)}`
                          : `−${formatCoinsLabel(Math.abs(tx.delta), locale)}`
                      return (
                        <tr
                          key={tx.id}
                          style={{
                            borderBottom: '1px solid var(--line)',
                            background: tx.is_admin_grant
                              ? 'rgba(239, 68, 68, 0.14)'
                              : tx.is_admin_action
                                ? 'rgba(245, 158, 11, 0.08)'
                                : 'transparent',
                            borderLeft: tx.is_admin_grant ? '3px solid #dc2626' : '3px solid transparent',
                          }}
                        >
                          <td style={{ padding: '8px', color: 'var(--muted)', whiteSpace: 'nowrap' }}>
                            {formatDateTime(locale, tx.created_at)}
                          </td>
                          <td style={{ padding: '8px', textTransform: 'uppercase', fontSize: 11, fontWeight: 600, color: 'var(--muted)' }}>
                            {ledgerLabel(tx.ledger)}
                          </td>
                          <td style={{ padding: '8px', fontWeight: 600, color: tx.is_admin_grant ? '#dc2626' : 'var(--text)' }}>
                            {displayPlayerName(tx.target_name)}
                          </td>
                          <td
                            style={{
                              padding: '8px',
                              fontWeight: 700,
                              fontVariantNumeric: 'tabular-nums',
                              color: tx.is_admin_grant ? '#dc2626' : tx.delta >= 0 ? '#16a34a' : '#d97706',
                            }}
                          >
                            {deltaText}
                          </td>
                          <td style={{ padding: '8px', fontVariantNumeric: 'tabular-nums', color: 'var(--text)' }}>
                            {formatCoinsLabel(tx.balance, locale)}
                          </td>
                          <td style={{ padding: '8px' }}>
                            <span
                              style={{
                                display: 'inline-flex',
                                alignItems: 'center',
                                gap: 6,
                                flexWrap: 'wrap',
                                color: tx.is_admin_grant ? '#dc2626' : 'var(--muted)',
                                fontWeight: tx.is_admin_grant ? 700 : 400,
                              }}
                            >
                              {tx.is_admin_grant && (
                                <span
                                  style={{
                                    padding: '1px 6px',
                                    borderRadius: 4,
                                    background: '#dc2626',
                                    color: '#ffffff',
                                    fontSize: 10,
                                    fontWeight: 800,
                                    letterSpacing: 0.3,
                                  }}
                                >
                                  {t('admin.tx.grantBadge')}
                                </span>
                              )}
                              <span>{formatEconomyReason(tx.reason, locale)}</span>
                              {tx.reference && (
                                <code style={{ fontSize: 11, opacity: 0.8 }}>{tx.reference}</code>
                              )}
                            </span>
                          </td>
                        </tr>
                      )
                    })}
                  </tbody>
                </table>
              </div>
            )}
          </section>
        </div>
      )}

      {/* ==================================================================== */}
      {/* MODAL: PLAYER MODERATION ACTION (Kick / Ban / Mute)                  */}
      {/* ==================================================================== */}
      {modModalOpen && (
        <div role="dialog" aria-modal="true" className="aero-modal-backdrop">
          <div className="aero-modal">
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
              <h3 style={{ margin: 0, fontSize: 16, fontWeight: 700, color: 'var(--text)' }}>
                {modAction === 'kick' ? t('admin.modal.kickTitle') : modAction === 'ban' ? t('admin.modal.banTitle') : t('admin.modal.muteTitle')}
              </h3>
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                onClick={() => {
                  playSound('close')
                  setModModalOpen(false)
                }}
              >
                ×
              </button>
            </div>

            <form onSubmit={handleApplyModeration} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
              {/* Target Username */}
              <div>
                <label style={{ fontSize: 12, fontWeight: 600, color: 'var(--muted)', display: 'block', marginBottom: 4 }}>
                  {t('admin.modal.targetLabel')}
                </label>
                <input
                  type="text"
                  required
                  value={targetUsername}
                  onChange={(e) => setTargetUsername(e.target.value)}
                  placeholder={t('admin.modal.targetPlaceholder')}
                  style={{
                    width: '100%',
                    padding: '8px 12px',
                    borderRadius: 6,
                    border: '1px solid var(--frame)',
                    background: 'var(--field, rgba(0,0,0,0.15))',
                    color: 'var(--text)',
                    fontSize: 13,
                  }}
                />
              </div>

              {/* Action Picker */}
              <div>
                <label style={{ fontSize: 12, fontWeight: 600, color: 'var(--muted)', display: 'block', marginBottom: 4 }}>
                  {t('admin.modal.actionType')}
                </label>
                <div style={{ display: 'flex', gap: 6 }}>
                  {((isModeratorOnly ? ['kick', 'mute'] : ['kick', 'mute', 'ban']) as ModerationAction[]).map((act) => {
                    const isSelected = modAction === act
                    const label =
                      act === 'kick'
                        ? t('admin.players.kick')
                        : act === 'mute'
                          ? t('admin.players.mute')
                          : t('admin.players.ban')
                    return (
                      <button
                        key={act}
                        type="button"
                        className={`btn btn-sm ${isSelected ? 'btn-primary' : 'btn-secondary'}`}
                        style={{ flex: 1 }}
                        onClick={() => {
                          playSound('click')
                          setModAction(act)
                          if (isModeratorOnly) {
                            setModPermanent(false)
                          }
                        }}
                      >
                        {label}
                      </button>
                    )
                  })}
                </div>
              </div>

              {/* Duration (only for Ban and Mute) */}
              {modAction !== 'kick' && (
                <div>
                  <label style={{ fontSize: 12, fontWeight: 600, color: 'var(--muted)', display: 'block', marginBottom: 4 }}>
                    {t('admin.modal.duration')}
                  </label>
                  <div style={{ display: 'flex', gap: 8 }}>
                    <input
                      type="number"
                      min={1}
                      step={1}
                      value={modDurationValue}
                      onChange={(e) => setModDurationValue(e.target.value)}
                      disabled={modPermanent && !isModeratorOnly}
                      style={{
                        flex: 1,
                        padding: '8px 12px',
                        borderRadius: 6,
                        border: '1px solid var(--frame)',
                        background: 'var(--field, rgba(0,0,0,0.15))',
                        color: 'var(--text)',
                        fontSize: 13,
                      }}
                    />
                    <select
                      value={modDurationUnit}
                      onChange={(e) => setModDurationUnit(e.target.value as 'minutes' | 'hours' | 'days')}
                      disabled={modPermanent && !isModeratorOnly}
                      style={{
                        width: 120,
                        padding: '8px 10px',
                        borderRadius: 6,
                        border: '1px solid var(--frame)',
                        background: 'var(--field, rgba(0,0,0,0.15))',
                        color: 'var(--text)',
                        fontSize: 13,
                      }}
                    >
                      <option value="minutes">{t('admin.modal.dur.minutes')}</option>
                      <option value="hours">{t('admin.modal.dur.hours')}</option>
                      <option value="days">{t('admin.modal.dur.days')}</option>
                    </select>
                  </div>
                  {!isModeratorOnly && (
                    <label
                      style={{
                        display: 'inline-flex',
                        alignItems: 'center',
                        gap: 6,
                        marginTop: 8,
                        fontSize: 12,
                        color: 'var(--text)',
                        cursor: 'pointer',
                      }}
                    >
                      <input
                        type="checkbox"
                        checked={modPermanent}
                        onChange={(e) => setModPermanent(e.target.checked)}
                      />
                      <span>{t('admin.modal.dur.perm')}</span>
                    </label>
                  )}
                  {computedModDuration === null && (
                    <div style={{ marginTop: 4, fontSize: 11, color: '#f87171' }}>
                      {isModeratorOnly ? t('admin.modal.dur.modMaxHint') : t('admin.modal.dur.invalid')}
                    </div>
                  )}
                </div>
              )}

              {/* Reason */}
              <div>
                <label style={{ fontSize: 12, fontWeight: 600, color: 'var(--muted)', display: 'block', marginBottom: 4 }}>
                  {t('admin.modal.reasonLabel')}
                </label>
                <input
                  type="text"
                  value={modReason}
                  onChange={(e) => setModReason(e.target.value)}
                  placeholder={t('admin.modal.reasonPlaceholder')}
                  style={{
                    width: '100%',
                    padding: '8px 12px',
                    borderRadius: 6,
                    border: '1px solid var(--frame)',
                    background: 'var(--field, rgba(0,0,0,0.15))',
                    color: 'var(--text)',
                    fontSize: 13,
                  }}
                />
              </div>

              {/* Dialog Buttons */}
              <div style={{ display: 'flex', gap: 10, marginTop: 8 }}>
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  style={{ flex: 1 }}
                  onClick={() => {
                    playSound('close')
                    setModModalOpen(false)
                  }}
                >
                  {t('admin.modal.cancel')}
                </button>
                <button
                  type="submit"
                  disabled={modSubmitting || !targetUsername.trim() || (modAction !== 'kick' && computedModDuration === null)}
                  className={`btn btn-sm ${modAction === 'ban' ? 'btn-danger' : 'btn-primary'}`}
                  style={{ flex: 1 }}
                >
                  {modSubmitting
                    ? t('admin.modal.applying')
                    : modAction === 'kick'
                      ? t('admin.modal.confirmKick')
                      : modAction === 'mute'
                        ? t('admin.modal.confirmMute')
                        : t('admin.modal.confirmBan')}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
      {unlockModalOpen && (
        <div role="dialog" aria-modal="true" className="aero-modal-backdrop">
          <div className="aero-modal" style={{ maxWidth: 340 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
              <h3 style={{ margin: 0, fontSize: 15, fontWeight: 700, color: 'var(--text)' }}>
                {t('admin.unlock.title')}
              </h3>
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                onClick={() => {
                  setUnlockInput('')
                  setUnlockError('')
                  setUnlockModalOpen(false)
                }}
              >
                ×
              </button>
            </div>
            <form onSubmit={handleSubmitUnlock} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              <input
                type="password"
                autoFocus
                placeholder={t('admin.unlock.placeholder')}
                value={unlockInput}
                onChange={(e) => setUnlockInput(e.target.value)}
                style={{
                  width: '100%',
                  padding: '8px 12px',
                  borderRadius: 6,
                  border: '1px solid var(--frame)',
                  background: 'var(--field, rgba(0,0,0,0.15))',
                  color: 'var(--text)',
                  fontSize: 13,
                }}
              />
              {unlockError && (
                <div style={{ fontSize: 12, color: '#dc2626', fontWeight: 600 }}>{unlockError}</div>
              )}
              <div style={{ display: 'flex', gap: 8 }}>
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  style={{ flex: 1 }}
                  onClick={() => {
                    setUnlockInput('')
                    setUnlockError('')
                    setUnlockModalOpen(false)
                  }}
                >
                  {t('admin.modal.cancel')}
                </button>
                <button
                  type="submit"
                  disabled={unlockSubmitting || !unlockInput.trim()}
                  className="btn btn-primary btn-sm"
                  style={{ flex: 1 }}
                >
                  {unlockSubmitting ? t('admin.unlock.checking') : t('admin.unlock.confirm')}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
      </div>
      </div>
    </div>
  )
}
