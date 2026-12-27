import { useEffect, useMemo, useRef, useState } from 'react'
import {
  ApiError,
  acceptClanInvite,
  acceptClanWarRequest,
  createClan,
  declineClanInvite,
  declineClanWarRequest,
  deleteClanAvatar,
  depositClanBank,
  disbandClan,
  getClanChat,
  getMyClan,
  getPublicClans,
  inviteClanMember,
  kickClanMember,
  leaveClan,
  promoteClanMember,
  searchPlayers,
  sendClanChatMessage,
  setClanRelation,
  updateClanSettings,
  upgradeClanLevel,
  uploadClanAvatar,
  withdrawClanBank,
  type ClanChatMessage,
  type MyClanData,
  type PlayerSearchEntry,
  type PublicClan,
} from '../lib/api'
import { formatDateTime, formatNumber, intlLocale } from '../lib/i18n'
import { formatCoinsLabel } from '../lib/minigames'
import { formatFuelRemaining } from '../lib/parcels'
import { displayPlayerName } from '../lib/playerName'
import { invalidateServerData } from '../lib/serverData'
import { playSound } from '../lib/sounds'
import { useI18n } from '../lib/useI18n'
import coinIcon from '../assets/icons/coin.webp'
import collabIcon from '../assets/icons/vista-collab.webp'
import firewallIcon from '../assets/icons/vista-firewall-1.webp'
import messengerIcon from '../assets/icons/vista-messenger.webp'
import netcenterIcon from '../assets/icons/vista-netcenter.webp'
import personalizationIcon from '../assets/icons/vista-personalization.webp'
import globeIcon from '../assets/icons/vista-search-globe.webp'
import SearchSuggest, { type SuggestItem } from '../components/SearchSuggest'
import StatusBadge from '../components/StatusBadge'
import WindowToolbar from '../components/WindowToolbar'
import { pollLive } from '../lib/live'

interface Props {
  visible: boolean
  onOpenMap?: () => void
  onOpenProfile?: (identifier: string) => void
}

type InClanTab = 'roster' | 'chat' | 'progress' | 'treasury' | 'diplomacy' | 'territories' | 'settings'
type NoClanTab = 'create' | 'invites' | 'browse'

const CLAN_TAG_COLOR_OPTIONS: { id: string; label: string; minLevel: number }[] = [
  { id: 'default', label: 'Default', minLevel: 1 },
  { id: 'aqua', label: 'Aqua', minLevel: 2 },
  { id: 'green', label: 'Green', minLevel: 2 },
  { id: 'gold', label: 'Gold', minLevel: 2 },
  { id: 'blue', label: 'Blue', minLevel: 2 },
  { id: 'rose', label: 'Rose', minLevel: 3 },
  { id: 'purple', label: 'Purple', minLevel: 3 },
  { id: 'amber', label: 'Amber', minLevel: 3 },
  { id: 'grad_oasis', label: 'Oasis', minLevel: 4 },
  { id: 'grad_sunset', label: 'Sunset', minLevel: 4 },
  { id: 'grad_emerald', label: 'Emerald', minLevel: 4 },
  { id: 'grad_aurora', label: 'Aurora', minLevel: 5 },
  { id: 'grad_gold', label: 'Crown', minLevel: 5 },
]

export default function ClanPage({ visible, onOpenMap, onOpenProfile }: Props) {
  const { locale, t } = useI18n()
  const [clanData, setClanData] = useState<MyClanData | null>(null)
  const [publicClans, setPublicClans] = useState<PublicClan[]>([])
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState('')
  const [successMsg, setSuccessMsg] = useState('')

  // Tabs
  const [activeTab, setActiveTab] = useState<InClanTab>('roster')
  const [noClanTab, setNoClanTab] = useState<NoClanTab>('create')
  const [upgradingLevel, setUpgradingLevel] = useState(false)
  const [savingSettings, setSavingSettings] = useState(false)
  const [avatarBusy, setAvatarBusy] = useState(false)
  const [editDesc, setEditDesc] = useState('')
  const [editAnn, setEditAnn] = useState('')
  const [editTagColor, setEditTagColor] = useState('default')
  const [editFriendlyFire, setEditFriendlyFire] = useState(false)
  const [warActionBusy, setWarActionBusy] = useState<string | null>(null)
  const [clanChat, setClanChat] = useState<ClanChatMessage[]>([])
  const [chatDraft, setChatDraft] = useState('')
  const [chatSending, setChatSending] = useState(false)
  const [chatError, setChatError] = useState('')
  const [settingsSeededFor, setSettingsSeededFor] = useState('')
  const clanAvatarInputRef = useRef<HTMLInputElement>(null)

  // Modals & form states
  const [inviteModalOpen, setInviteModalOpen] = useState(false)
  const [inviteUsername, setInviteUsername] = useState('')
  const [inviteCandidates, setInviteCandidates] = useState<PlayerSearchEntry[]>([])
  const [submittingInvite, setSubmittingInvite] = useState(false)

  const [relationModalOpen, setRelationModalOpen] = useState(false)
  const [relationTag, setRelationTag] = useState('')
  const [relationStatus, setRelationStatus] = useState<'ally' | 'truce' | 'war' | 'neutral'>('ally')
  const [submittingRelation, setSubmittingRelation] = useState(false)

  const [bankModalOpen, setBankModalOpen] = useState(false)
  const [bankOp, setBankOp] = useState<'deposit' | 'withdraw'>('deposit')
  const [bankAmountInput, setBankAmountInput] = useState('')
  const [submittingBank, setSubmittingBank] = useState(false)

  // Create clan form
  const [createTag, setCreateTag] = useState('')
  const [createName, setCreateName] = useState('')
  const [createDesc, setCreateDesc] = useState('')
  const [submittingCreate, setSubmittingCreate] = useState(false)

  // Search filter for public clans
  const [browseFilter, setBrowseFilter] = useState('')

  const refreshData = async () => {
    try {
      const [my, pub] = await Promise.all([getMyClan(), getPublicClans()])
      setClanData(my)
      setPublicClans(pub)
      setError('')
    } catch {
      setError(t('clan.errLoad'))
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    if (!visible) return
    let active = true
    const load = async () => {
      try {
        const [my, pub] = await Promise.all([getMyClan(), getPublicClans()])
        if (active) {
          setClanData(my)
          setPublicClans(pub)
          setError('')
          setLoading(false)
        }
      } catch {
        if (active) {
          setError(t('clan.errLoad'))
          setLoading(false)
        }
      }
    }
    void load()
    const stop = pollLive(['clans'], load, 10000)
    return () => {
      active = false
      stop()
    }
  }, [visible, t])

  useEffect(() => {
    if (!visible || !inviteModalOpen) return
    let active = true
    const timer = window.setTimeout(async () => {
      try {
        const res = await searchPlayers(inviteUsername.trim(), 16)
        if (active) setInviteCandidates(res.players)
      } catch {
        // Keep last suggestions on transient errors.
      }
    }, 150)
    return () => {
      active = false
      window.clearTimeout(timer)
    }
  }, [visible, inviteModalOpen, inviteUsername])

  const inviteSuggestions: SuggestItem[] = useMemo(() => {
    const memberNames = new Set(
      (clanData?.members ?? []).map((m) => m.username.toLowerCase()),
    )
    const isRu = locale !== 'en'
    return inviteCandidates
      .filter((p) => !memberNames.has(p.username.toLowerCase()))
      .map((p) => ({
        id: p.username,
        label: p.username,
        meta: p.status === 'in_game'
          ? (isRu ? 'В игре' : 'In game')
          : p.status === 'online_web'
            ? (isRu ? 'На сайте' : 'On site')
            : undefined,
      }))
  }, [inviteCandidates, clanData?.members, locale])

  useEffect(() => {
    if (!visible || !clanData?.in_clan || activeTab !== 'chat') return
    let active = true
    const loadChat = async () => {
      try {
        const list = await getClanChat()
        if (active) setClanChat(list)
      } catch {
        // Keep last loaded chat messages on transient errors.
      }
    }
    void loadChat()
    const timer = window.setInterval(loadChat, 4000)
    return () => {
      active = false
      window.clearInterval(timer)
    }
  }, [visible, clanData?.in_clan, activeTab])

  const reloadClan = async () => {
    const [my, pub] = await Promise.all([getMyClan(), getPublicClans()])
    setClanData(my)
    setPublicClans(pub)
  }

  // Handlers
  const handleCreateClan = async (e: React.FormEvent) => {
    e.preventDefault()
    const tag = createTag.trim().toUpperCase()
    const name = createName.trim()
    if (tag.length < 2 || tag.length > 6) {
      setError(t('clan.errTag'))
      return
    }
    if (name.length < 3 || name.length > 24) {
      setError(t('clan.errName'))
      return
    }

    setSubmittingCreate(true)
    setError('')
    setSuccessMsg('')
    try {
      playSound('click')
      await createClan({ tag, name, description: createDesc.trim() || undefined })
      playSound('done')
      setSuccessMsg(t('clan.okCreated', { tag, name }))
      setCreateTag('')
      setCreateName('')
      setCreateDesc('')
      await refreshData()
    } catch {
      setError(t('clan.errCreate'))
    } finally {
      setSubmittingCreate(false)
    }
  }

  const handleInvite = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!inviteUsername.trim()) return
    setSubmittingInvite(true)
    setError('')
    setSuccessMsg('')
    try {
      playSound('click')
      await inviteClanMember(inviteUsername.trim())
      playSound('done')
      setSuccessMsg(t('clan.okInvited', { username: inviteUsername.trim() }))
      setInviteUsername('')
      setInviteModalOpen(false)
      await refreshData()
    } catch {
      setError(t('clan.errInvite', { username: inviteUsername }))
    } finally {
      setSubmittingInvite(false)
    }
  }

  const handleAcceptInvite = async (id: string, clanTag: string) => {
    playSound('click')
    try {
      await acceptClanInvite(id)
      playSound('done')
      setSuccessMsg(t('clan.okJoined', { tag: clanTag }))
      await refreshData()
    } catch {
      setError(t('clan.errAccept'))
    }
  }

  const handleDeclineInvite = async (id: string) => {
    playSound('click')
    try {
      await declineClanInvite(id)
      await refreshData()
    } catch {
      setError(t('clan.errDecline'))
    }
  }

  const handleKick = async (uuid: string, username: string) => {
    if (!confirm(t('clan.confirmKick', { username }))) return
    playSound('click')
    try {
      await kickClanMember(uuid)
      playSound('done')
      setSuccessMsg(t('clan.okKicked', { username }))
      await refreshData()
    } catch {
      setError(t('clan.errKick', { username }))
    }
  }

  const handlePromote = async (uuid: string, username: string, role: 'officer' | 'member' | 'leader') => {
    const actionDesc =
      role === 'leader'
        ? t('clan.confirmMakeLeader', { username })
        : role === 'officer'
          ? t('clan.confirmPromote', { username })
          : t('clan.confirmDemote', { username })

    if (!confirm(t('clan.confirmRolePrompt', { action: actionDesc }))) return
    playSound('click')
    try {
      await promoteClanMember(uuid, role)
      playSound('done')
      setSuccessMsg(t('clan.okRole', { username }))
      await refreshData()
    } catch {
      setError(t('clan.errRole', { username }))
    }
  }

  const handleLeave = async () => {
    if (!confirm(t('clan.confirmLeave'))) return
    playSound('click')
    try {
      await leaveClan()
      playSound('done')
      setSuccessMsg(t('clan.okLeft'))
      invalidateServerData('stats')
      await refreshData()
    } catch {
      setError(t('clan.errLeave'))
    }
  }

  const handleDisband = async () => {
    if (!confirm(t('clan.confirmDisband'))) return
    playSound('click')
    try {
      await disbandClan()
      playSound('done')
      setSuccessMsg(t('clan.okDisbanded'))
      invalidateServerData('stats')
      await refreshData()
    } catch {
      setError(t('clan.errDisband'))
    }
  }

  const handleBankSubmit = async (e: React.FormEvent) => {
    e.preventDefault()
    const amount = parseInt(bankAmountInput.replace(/[^0-9]/g, ''), 10)
    if (isNaN(amount) || amount <= 0) {
      setError(t('clan.errBankAmount'))
      return
    }

    setSubmittingBank(true)
    setError('')
    setSuccessMsg('')
    try {
      playSound('click')
      if (bankOp === 'deposit') {
        await depositClanBank(amount)
        setSuccessMsg(t('clan.okDeposit', { coins: formatCoinsLabel(amount, locale) }))
      } else {
        await withdrawClanBank(amount)
        setSuccessMsg(t('clan.okWithdraw', { coins: formatCoinsLabel(amount, locale) }))
      }
      playSound('done')
      setBankAmountInput('')
      setBankModalOpen(false)
      invalidateServerData('stats')
      await refreshData()
    } catch {
      setError(bankOp === 'deposit' ? t('clan.errBankPlayer') : t('clan.errBankClan'))
    } finally {
      setSubmittingBank(false)
    }
  }

  const handleSetRelation = async (e: React.FormEvent) => {
    e.preventDefault()
    const tag = relationTag.trim().toUpperCase()
    if (!tag) return

    setSubmittingRelation(true)
    setError('')
    setSuccessMsg('')
    try {
      playSound('click')
      await setClanRelation(tag, relationStatus)
      playSound('done')
      setSuccessMsg(t('clan.okRelation', { tag, status: t(`clan.relation.${relationStatus}`) }))
      setRelationTag('')
      setRelationModalOpen(false)
      await refreshData()
    } catch {
      setError(t('clan.errRelation', { tag }))
    } finally {
      setSubmittingRelation(false)
    }
  }

  const clan = clanData?.clan
  const isLeader = clanData?.my_role === 'leader'
  const isOfficerOrLeader = clanData?.my_role === 'leader' || clanData?.my_role === 'officer'
  const ru = locale !== 'en'
  const clanLevel = clan?.level ?? 1
  const clanXp = clan?.xp ?? 0
  const nextXp = clan?.next_level_xp ?? null
  const nextCost = clan?.next_level_cost ?? null
  const canUpgrade = Boolean(clan && isOfficerOrLeader && nextXp !== null && nextCost !== null && clanXp >= nextXp && clan.coins >= nextCost)
  const settingsSeedKey = clan ? `${clan.id}:${clan.description}:${clan.announcement ?? ''}:${clan.tag_color ?? 'default'}:${Boolean(clan.friendly_fire)}` : ''
  if (settingsSeedKey && settingsSeedKey !== settingsSeededFor && activeTab !== 'settings') {
    setSettingsSeededFor(settingsSeedKey)
    setEditDesc(clan?.description ?? '')
    setEditAnn(clan?.announcement ?? '')
    setEditTagColor(clan?.tag_color ?? 'default')
    setEditFriendlyFire(Boolean(clan?.friendly_fire))
  }

  // Filtered public clans
  const filteredClans = publicClans.filter((c) => {
    if (!browseFilter.trim()) return true
    const q = browseFilter.toLowerCase()
    return c.tag.toLowerCase().includes(q) || c.name.toLowerCase().includes(q) || c.leader_username.toLowerCase().includes(q)
  })

  return (
    <div
      className="workspace clan-workspace"
    >
      {/* Header Banner */}
      <WindowToolbar
        titled={Boolean(clan)}
        icon={netcenterIcon}
        title={clan ? `[${clan.tag}] ${clan.name}` : t('clan.titleDefault')}
        status={clan ? clan.description || t('clan.descJoinedDefault') : t('clan.descDefault')}
        badge={clan && (
          <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
            <span className="aero-badge" data-tone="ok">{ru ? `Ур. ${clanLevel}` : `Lv ${clanLevel}`}</span>
            {clanData?.my_role && (
              <span className="aero-badge" data-tone="info">{t(`clan.role.${clanData.my_role}`)}</span>
            )}
          </span>
        )}
        tabs={clanData?.in_clan && clan ? (
          <nav role="tablist" className="aero-tabs">
            {(
              [
                { id: 'roster', label: t('clan.tab.roster', { count: clanData.members.length }), icon: collabIcon },
                { id: 'chat', label: ru ? 'Чат' : 'Chat', icon: messengerIcon },
                { id: 'progress', label: ru ? `Ур. ${clanLevel} и квесты` : `Lv ${clanLevel} & Quests`, icon: globeIcon },
                { id: 'treasury', label: t('clan.tab.treasury', { coins: formatNumber(locale, clan.coins) }), icon: coinIcon },
                { id: 'diplomacy', label: t('clan.tab.diplomacy', { count: clanData.allies.length + clanData.wars.length }), icon: firewallIcon },
                { id: 'territories', label: t('clan.tab.territories', { count: clanData.bases.length }), icon: netcenterIcon },
                { id: 'settings', label: t('clan.tab.settings'), icon: personalizationIcon },
              ] as const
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
                    setSuccessMsg('')
                  }}
                >
                  <img src={tab.icon} alt="" style={{ width: 15, height: 15, objectFit: 'contain' }} />
                  <span>{tab.label}</span>
                </button>
              )
            })}
          </nav>
        ) : undefined}
      >
        {/* Home Location Badge */}
        {clan && clanData?.home && (
          <div className="clan-home-badge">
            <span style={{ fontSize: 12, color: 'var(--muted)' }}>{t('clan.homeBadge')}</span>
            <span style={{ fontSize: 12, fontWeight: 600, color: 'var(--text)' }}>
              {clanData.home.world} ({Math.round(clanData.home.x)}, {Math.round(clanData.home.y)}, {Math.round(clanData.home.z)})
            </span>
            {onOpenMap && (
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                onClick={onOpenMap}
              >
                {t('clan.mapBtn')}
              </button>
            )}
          </div>
        )}
      </WindowToolbar>

      {/* Global Alerts */}
      {error && (
        <div className="note" data-tone="error" role="alert" style={{ margin: 0 }}>
          {error}
        </div>
      )}

      {successMsg && (
        <div className="note" data-tone="ok" role="status" style={{ margin: 0 }}>
          {successMsg}
        </div>
      )}

      {loading ? (
        <p className="muted" style={{ textAlign: 'center', padding: 32 }}>{t('clan.loading')}</p>
      ) : clanData?.in_clan && clan ? (
        /* ================================================================== */
        /* IN-CLAN DASHBOARD VIEW                                             */
        /* ================================================================== */
        <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>

          {/* TAB: ROSTER */}
          {activeTab === 'roster' && (
            <section
              className="aero-card"
              style={{
                padding: '18px 20px',
                display: 'flex',
                flexDirection: 'column',
                gap: 14,
              }}
            >
              <div className="split-row" style={{ alignItems: 'center' }}>
                <div>
                  <h2 style={{ margin: 0, fontSize: 15, fontWeight: 700, color: 'var(--text)' }}>
                    {t('clan.rosterTitle')}
                  </h2>
                  <p className="muted" style={{ margin: '2px 0 0', fontSize: 12 }}>
                    {t('clan.rosterSub')}
                  </p>
                </div>

                {isOfficerOrLeader && (
                  <button
                    type="button"
                    className="btn btn-primary btn-sm"
                    onClick={() => {
                      playSound('click')
                      setInviteModalOpen(true)
                    }}
                  >
                    {t('clan.inviteBtn')}
                  </button>
                )}
              </div>

              {/* Roster Table */}
              <div className="aero-table-wrap">
                <table className="aero-table stack-table">
                  <thead>
                    <tr>
                      <th>{t('clan.colMember')}</th>
                      <th>{t('clan.colRank')}</th>
                      <th>{t('clan.colJoined')}</th>
                      <th>{t('clan.colStatus')}</th>
                      {isOfficerOrLeader && <th style={{ textAlign: 'right' }}>{t('clan.colActions')}</th>}
                    </tr>
                  </thead>
                  <tbody>
                    {clanData.members.map((m) => (
                      <tr key={m.uuid}>
                        <td data-label={t('clan.colMember')}>
                          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                            <span
                              className="aero-avatar-chip"
                              aria-hidden="true"
                              style={m.avatar_url ? { width: 28, height: 28, flex: 'none', padding: 0, overflow: 'hidden', borderRadius: '50%' } : undefined}
                            >
                              {m.avatar_url ? (
                                <img
                                  src={m.avatar_url}
                                  alt=""
                                  style={{ width: 28, height: 28, objectFit: 'cover', display: 'block' }}
                                />
                              ) : (
                                displayPlayerName(m.username).slice(0, 2).toUpperCase()
                              )}
                            </span>
                            <div>
                              {onOpenProfile ? (
                                <button
                                  type="button"
                                  onClick={() => onOpenProfile(m.uuid)}
                                  className="btn-link"
                                  title={t('clan.viewProfileTitle', { name: displayPlayerName(m.username) })}
                                >
                                  {displayPlayerName(m.username)}
                                </button>
                              ) : (
                                <span style={{ fontWeight: 600, color: 'var(--text)' }}>{displayPlayerName(m.username)}</span>
                              )}
                              {m.uuid === clanData.my_uuid && (
                                <span className="aero-badge" data-tone="info" style={{ marginLeft: 6, fontSize: 11 }}>
                                  {t('clan.youBadge')}
                                </span>
                              )}
                            </div>
                          </div>
                        </td>
                        <td data-label={t('clan.colRank')}>
                          <span className="aero-badge" data-tone={m.role === 'leader' ? 'warn' : m.role === 'officer' ? 'info' : undefined}>
                            {t(`clan.role.${m.role}`)}
                          </span>
                        </td>
                        <td data-label={t('clan.colJoined')} style={{ color: 'var(--muted)', fontSize: 12 }}>
                          {new Date(m.joined_at).toLocaleDateString(intlLocale(locale))}
                        </td>
                        <td data-label={t('clan.colStatus')}>
                          <StatusBadge
                            status={m.status || (m.is_online ? 'in_game' : 'offline')}
                            label={m.status_label}
                            compact
                          />
                        </td>
                        {isOfficerOrLeader && (
                          <td data-label={t('clan.colActions')} style={{ textAlign: 'right' }}>
                            {m.uuid !== clanData.my_uuid && (
                              <div style={{ display: 'inline-flex', gap: 6 }}>
                                {isLeader && m.role === 'member' && (
                                  <button
                                    type="button"
                                    className="btn btn-secondary btn-sm"
                                    onClick={() => handlePromote(m.uuid, displayPlayerName(m.username), 'officer')}
                                  >
                                    {t('clan.promoteBtn')}
                                  </button>
                                )}
                                {isLeader && m.role === 'officer' && (
                                  <button
                                    type="button"
                                    className="btn btn-secondary btn-sm"
                                    onClick={() => handlePromote(m.uuid, displayPlayerName(m.username), 'member')}
                                  >
                                    {t('clan.demoteBtn')}
                                  </button>
                                )}
                                {isLeader && (
                                  <button
                                    type="button"
                                    className="btn btn-secondary btn-sm"
                                    onClick={() => handlePromote(m.uuid, displayPlayerName(m.username), 'leader')}
                                  >
                                    {t('clan.makeLeaderBtn')}
                                  </button>
                                )}
                                {(isLeader || (clanData.my_role === 'officer' && m.role === 'member')) && (
                                  <button
                                    type="button"
                                    className="btn btn-danger btn-sm"
                                    onClick={() => handleKick(m.uuid, displayPlayerName(m.username))}
                                  >
                                    {t('clan.kickBtn')}
                                  </button>
                                )}
                              </div>
                            )}
                          </td>
                        )}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </section>
          )}

          {/* TAB: TREASURY */}
          {activeTab === 'treasury' && (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
              {/* Treasury Balance Banner */}
              <div
                className="aero-card"
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'space-between',
                  flexWrap: 'wrap',
                  gap: 12,
                  padding: '20px 24px',
                }}
              >
                <div>
                  <div className="muted" style={{ fontSize: 12, fontWeight: 600, textTransform: 'uppercase' }}>
                    {t('clan.treasuryTitle')}
                  </div>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 10, marginTop: 6 }}>
                    <img src={coinIcon} alt="" style={{ width: 32, height: 32 }} />
                    <span className="clan-coins" style={{ fontWeight: 800, color: 'var(--text)', fontVariantNumeric: 'tabular-nums' }}>
                      {formatCoinsLabel(clan.coins, locale)}
                    </span>
                  </div>
                </div>

                <div style={{ display: 'flex', gap: 10 }}>
                  <button
                    type="button"
                    className="btn btn-primary btn-sm"
                    onClick={() => {
                      playSound('click')
                      setBankOp('deposit')
                      setBankModalOpen(true)
                    }}
                  >
                    {t('clan.depositBtn')}
                  </button>
                  {isOfficerOrLeader && (
                    <button
                      type="button"
                      className="btn btn-secondary btn-sm"
                      onClick={() => {
                        playSound('click')
                        setBankOp('withdraw')
                        setBankModalOpen(true)
                      }}
                    >
                      {t('clan.withdrawBtn')}
                    </button>
                  )}
                </div>
              </div>

              {/* Treasury Audit Log */}
              <section
                className="aero-card"
                style={{
                  padding: '16px 20px',
                  display: 'flex',
                  flexDirection: 'column',
                  gap: 12,
                }}
              >
                <h3 style={{ margin: 0, fontSize: 14, fontWeight: 700, color: 'var(--text)' }}>
                  {t('clan.treasuryLogTitle')}
                </h3>
                {clanData.treasury_logs.length === 0 ? (
                  <p style={{ margin: 0, color: 'var(--muted)', fontSize: 12 }}>{t('clan.treasuryLogEmpty')}</p>
                ) : (
                  <div style={{ overflowX: 'auto' }}>
                    <table className="stack-table" style={{ width: '100%', borderCollapse: 'collapse', fontSize: 12 }}>
                      <thead>
                        <tr style={{ borderBottom: '1px solid var(--line)', textAlign: 'left', color: 'var(--muted)' }}>
                          <th style={{ padding: '6px 8px' }}>{t('clan.colDate')}</th>
                          <th style={{ padding: '6px 8px' }}>{t('clan.colPlayer')}</th>
                          <th style={{ padding: '6px 8px' }}>{t('clan.colAction')}</th>
                          <th style={{ padding: '6px 8px' }}>{t('clan.colAmount')}</th>
                          <th style={{ padding: '6px 8px', textAlign: 'right' }}>{t('clan.colBalanceAfter')}</th>
                        </tr>
                      </thead>
                      <tbody>
                        {clanData.treasury_logs.map((log) => (
                          <tr key={log.id} style={{ borderBottom: '1px solid var(--line)' }}>
                            <td data-label={t('clan.colDate')} style={{ padding: '8px', color: 'var(--muted)' }}>
                              {formatDateTime(locale, log.created_at)}
                            </td>
                            <td data-label={t('clan.colPlayer')} style={{ padding: '8px', fontWeight: 600, color: 'var(--text)' }}>
                              {displayPlayerName(log.player_username)}
                            </td>
                            <td data-label={t('clan.colAction')} style={{ padding: '8px' }}>
                              <span
                                style={{
                                  fontSize: 11,
                                  fontWeight: 700,
                                  textTransform: 'uppercase',
                                  padding: '2px 6px',
                                  borderRadius: 4,
                                  background: log.action === 'deposit' ? 'color-mix(in srgb, var(--success) 15%, transparent)' : 'color-mix(in srgb, var(--danger) 15%, transparent)',
                                  color: log.action === 'deposit' ? 'var(--success)' : 'var(--danger)',
                                }}
                              >
                                {log.action === 'deposit' ? t('clan.txDeposit') : t('clan.txWithdraw')}
                              </span>
                            </td>
                            <td data-label={t('clan.colAmount')}
                              style={{
                                padding: '8px',
                                fontWeight: 700,
                                color: log.action === 'deposit' ? 'var(--success)' : 'var(--danger)',
                                fontVariantNumeric: 'tabular-nums',
                              }}
                            >
                              {log.action === 'deposit' ? '+' : '-'}
                              {formatCoinsLabel(log.amount, locale)}
                            </td>
                            <td data-label={t('clan.colBalanceAfter')} style={{ padding: '8px', textAlign: 'right', fontVariantNumeric: 'tabular-nums', color: 'var(--muted)' }}>
                              {formatCoinsLabel(log.balance_after, locale)}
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

          {/* TAB: DIPLOMACY */}
          {activeTab === 'diplomacy' && (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
              <div className="split-row" style={{ alignItems: 'center' }}>
                <h2 style={{ margin: 0, fontSize: 15, fontWeight: 700, color: 'var(--text)' }}>
                  {t('clan.diplomacyTitle')}
                </h2>
                {isOfficerOrLeader && (
                  <button
                    type="button"
                    className="btn btn-primary btn-sm"
                    onClick={() => {
                      playSound('click')
                      setRelationModalOpen(true)
                    }}
                  >
                    {t('clan.declareRelationBtn')}
                  </button>
                )}
              </div>

              {/* War Scoreboard & Friendly Fire Summary */}
              <div className="clan-perk-grid">
                <div className="clan-perk-tile">
                  <strong>{clan.war_kills ?? 0}</strong>
                  <span>{ru ? 'Убийств в войнах' : 'War kills'}</span>
                </div>
                <div className="clan-perk-tile">
                  <strong>{clan.war_deaths ?? 0}</strong>
                  <span>{ru ? 'Смертей в войнах' : 'War deaths'}</span>
                </div>
                <div className="clan-perk-tile">
                  <strong>{clan.friendly_fire ? (ru ? 'Вкл' : 'On') : (ru ? 'Выкл' : 'Off')}</strong>
                  <span>{ru ? 'Огонь по своим' : 'Friendly fire'}</span>
                </div>
              </div>

              {/* Pending Mutual War Challenges */}
              {(clanData.war_requests ?? []).length > 0 && (
                <section className="aero-card" style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <strong style={{ fontSize: 13 }}>
                    {ru ? 'Запросы на войну (по обоюдному согласию)' : 'Pending war requests (mutual opt-in)'}
                  </strong>
                  {(clanData.war_requests ?? []).map((wr) => (
                    <div key={wr.id} className="split-row" style={{ alignItems: 'center', gap: 8 }}>
                      <span style={{ fontSize: 13 }}>
                        <strong>[{wr.other_clan_tag}]</strong> {wr.other_clan_name}{' '}
                        <span className="aero-badge" data-tone={wr.direction === 'incoming' ? 'warn' : 'info'}>
                          {wr.direction === 'incoming'
                            ? (ru ? 'Входящий вызов' : 'Incoming')
                            : (ru ? 'Ожидает ответа' : 'Outgoing')}
                        </span>
                      </span>
                      {isOfficerOrLeader && (
                        <div style={{ display: 'flex', gap: 6 }}>
                          {wr.direction === 'incoming' && (
                            <button
                              type="button"
                              className="btn btn-danger btn-sm"
                              disabled={warActionBusy === wr.id}
                              onClick={async () => {
                                setWarActionBusy(wr.id)
                                try {
                                  await acceptClanWarRequest(wr.id)
                                  await reloadClan()
                                  setSuccessMsg(ru ? `Война с [${wr.other_clan_tag}] началась!` : `War with [${wr.other_clan_tag}] started!`)
                                } catch {
                                  setError(ru ? 'Не удалось принять вызов.' : 'Could not accept war request.')
                                } finally {
                                  setWarActionBusy(null)
                                }
                              }}
                            >
                              {ru ? 'Принять' : 'Accept'}
                            </button>
                          )}
                          <button
                            type="button"
                            className="btn btn-secondary btn-sm"
                            disabled={warActionBusy === wr.id}
                            onClick={async () => {
                              setWarActionBusy(wr.id)
                              try {
                                await declineClanWarRequest(wr.id)
                                await reloadClan()
                              } catch {
                                setError(ru ? 'Не удалось отменить запрос.' : 'Could not decline war request.')
                              } finally {
                                setWarActionBusy(null)
                              }
                            }}
                          >
                            {wr.direction === 'incoming' ? (ru ? 'Отклонить' : 'Decline') : (ru ? 'Отменить' : 'Cancel')}
                          </button>
                        </div>
                      )}
                    </div>
                  ))}
                </section>
              )}

              {/* War Kill Scoreboard Log */}
              {(clanData.war_kills_log ?? []).length > 0 && (
                <section className="aero-card" style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <strong style={{ fontSize: 13 }}>
                    {ru ? 'Журнал убийств в войнах' : 'Recent war kills'}
                  </strong>
                  <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
                    {(clanData.war_kills_log ?? []).map((wk) => (
                      <div key={wk.id} className="split-row" style={{ fontSize: 12.5 }}>
                        <span>
                          <strong>[{wk.killer_clan_tag}] {displayPlayerName(wk.killer_username)}</strong>
                          {' → '}
                          [{wk.victim_clan_tag}] {displayPlayerName(wk.victim_username)}
                        </span>
                        <span className="muted">{formatDateTime(locale, wk.created_at)}</span>
                      </div>
                    ))}
                  </div>
                </section>
              )}

              {/* Allies Row */}
              <section
                className="aero-card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}
              >
                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                  <span style={{ fontSize: 13, fontWeight: 700, color: 'var(--success)' }}>{t('clan.alliesTitle')}</span>
                  <span className="aero-badge" data-tone="ok">
                    {clanData.allies.length}
                  </span>
                </div>
                {clanData.allies.length === 0 ? (
                  <p style={{ margin: 0, fontSize: 12, color: 'var(--muted)' }}>{t('clan.alliesEmpty')}</p>
                ) : (
                  <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
                    {clanData.allies.map((a) => (
                      <div
                        key={a.other_clan_id}
                        style={{
                          padding: '6px 12px',
                          borderRadius: 6,
                          background: 'color-mix(in srgb, var(--success) 10%, transparent)',
                          border: '1px solid color-mix(in srgb, var(--success) 30%, transparent)',
                          display: 'flex',
                          alignItems: 'center',
                          gap: 8,
                          fontSize: 13,
                          fontWeight: 600,
                          color: 'var(--text)',
                        }}
                      >
                        <span style={{ color: 'var(--success)' }}>[{a.other_clan_tag}]</span>
                        <span>{a.other_clan_name}</span>
                      </div>
                    ))}
                  </div>
                )}
              </section>

              {/* Truces Row */}
              <section
                className="aero-card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}
              >
                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                  <span style={{ fontSize: 13, fontWeight: 700, color: 'var(--link)' }}>{t('clan.trucesTitle')}</span>
                  <span className="aero-badge" data-tone="info">
                    {clanData.truces.length}
                  </span>
                </div>
                {clanData.truces.length === 0 ? (
                  <p style={{ margin: 0, fontSize: 12, color: 'var(--muted)' }}>{t('clan.trucesEmpty')}</p>
                ) : (
                  <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
                    {clanData.truces.map((tr) => (
                      <div
                        key={tr.other_clan_id}
                        style={{
                          padding: '6px 12px',
                          borderRadius: 6,
                          background: 'color-mix(in srgb, var(--link) 10%, transparent)',
                          border: '1px solid color-mix(in srgb, var(--link) 30%, transparent)',
                          display: 'flex',
                          alignItems: 'center',
                          gap: 8,
                          fontSize: 13,
                          fontWeight: 600,
                          color: 'var(--text)',
                        }}
                      >
                        <span style={{ color: 'var(--link)' }}>[{tr.other_clan_tag}]</span>
                        <span>{tr.other_clan_name}</span>
                      </div>
                    ))}
                  </div>
                )}
              </section>

              {/* Wars Row */}
              <section
                className="aero-card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}
              >
                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                  <span style={{ fontSize: 13, fontWeight: 700, color: 'var(--danger)' }}>{t('clan.warsTitle')}</span>
                  <span className="aero-badge" data-tone="danger">
                    {clanData.wars.length}
                  </span>
                </div>
                {clanData.wars.length === 0 ? (
                  <p style={{ margin: 0, fontSize: 12, color: 'var(--muted)' }}>{t('clan.warsEmpty')}</p>
                ) : (
                  <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
                    {clanData.wars.map((w) => (
                      <div
                        key={w.other_clan_id}
                        style={{
                          padding: '6px 12px',
                          borderRadius: 6,
                          background: 'color-mix(in srgb, var(--danger) 10%, transparent)',
                          border: '1px solid color-mix(in srgb, var(--danger) 30%, transparent)',
                          display: 'flex',
                          alignItems: 'center',
                          gap: 8,
                          fontSize: 13,
                          fontWeight: 600,
                          color: 'var(--text)',
                        }}
                      >
                        <span style={{ color: 'var(--danger)' }}>[{w.other_clan_tag}]</span>
                        <span>{w.other_clan_name}</span>
                      </div>
                    ))}
                  </div>
                )}
              </section>
            </div>
          )}

          {/* TAB: TERRITORIES */}
          {activeTab === 'territories' && (
            <section
              className="aero-card" style={{ display: 'flex', flexDirection: 'column', gap: 14 }}
            >
              <div className="split-row" style={{ alignItems: 'center' }}>
                <div>
                  <h2 style={{ margin: 0, fontSize: 15, fontWeight: 700, color: 'var(--text)' }}>
                    {t('clan.territoriesTitle')}
                  </h2>
                  <p style={{ margin: '2px 0 0', fontSize: 12, color: 'var(--muted)' }}>
                    {t('clan.territoriesSub')}
                  </p>
                </div>
                {onOpenMap && (
                  <button
                    type="button"
                    className="btn btn-secondary btn-sm"
                    onClick={onOpenMap}
                  >
                    <img src={globeIcon} alt="" style={{ width: 15, height: 15 }} />
                    <span>{t('clan.viewMapBtn')}</span>
                  </button>
                )}
              </div>

              {clanData.bases.length === 0 ? (
                <div style={{ textAlign: 'center', padding: 24, background: 'var(--surface-soft)', borderRadius: 6 }}>
                  <p style={{ margin: 0, color: 'var(--muted)', fontSize: 13 }}>
                    {t('clan.territoriesEmpty')}
                  </p>
                </div>
              ) : (
                <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(280px, 1fr))', gap: 12 }}>
                  {clanData.bases.map((base) => {
                    const isFuelLow = base.fuel_seconds <= 7200 && base.fuel_seconds > 0
                    return (
                      <div
                        key={base.id}
                        style={{
                          padding: '14px 16px',
                          borderRadius: 8,
                          background: 'var(--surface-soft)',
                          border: isFuelLow ? '1px solid color-mix(in srgb, var(--warning) 60%, transparent)' : '1px solid var(--line)',
                          display: 'flex',
                          flexDirection: 'column',
                          gap: 8,
                        }}
                      >
                        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                          <span style={{ fontWeight: 700, fontSize: 14, color: 'var(--text)' }}>
                            {t('clan.baseTitle', { owner: displayPlayerName(base.owner_username), index: base.block_index })}
                          </span>
                          <span
                            className="aero-badge" data-tone="info"
                          >
                            {t('clan.tierBadge', { tier: base.fuel_tier })}
                          </span>
                        </div>
                        <div style={{ fontSize: 12, color: 'var(--muted)' }}>
                          {t('clan.locationLabel')} <strong>{base.world}</strong> ({base.x}, {base.y}, {base.z})
                        </div>
                        <div style={{ fontSize: 12, color: 'var(--muted)' }}>
                          {t('clan.protectionLabel')} <strong>{t('clan.protectionArea', { size: base.radius * 2 })}</strong> {t('clan.fullHeight')}
                        </div>
                        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginTop: 4 }}>
                          <span
                            style={{
                              fontSize: 11,
                              fontWeight: 600,
                              color: base.fuel_seconds === 0 ? 'var(--danger)' : isFuelLow ? 'var(--warning)' : 'var(--success)',
                            }}
                          >
                            {base.fuel_seconds === 0
                              ? t('clan.fuelDormant')
                              : t('clan.fuelRemaining', { time: formatFuelRemaining(base.fuel_seconds, locale) })}
                          </span>
                        </div>
                      </div>
                    )
                  })}
                </div>
              )}
            </section>
          )}

          {/* TAB: CLAN CHAT (/cc + Web + Discord) */}
          {activeTab === 'chat' && (
            <section className="aero-card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              <div className="split-row" style={{ alignItems: 'center', gap: 8 }}>
                <div>
                  <h2 style={{ margin: 0, fontSize: 15, fontWeight: 700, color: 'var(--text)' }}>
                    {ru ? 'Чат клана (/cc)' : 'Clan Chat (/cc)'}
                  </h2>
                  <p style={{ margin: '2px 0 0', fontSize: 11.5, color: 'var(--muted)' }}>
                    {ru
                      ? 'Синхронизация с игрой (/cc) и веткой Discord (кулдаун 5с). Антиспам: 1 сообщ. в 2с, макс. 5 за 10с.'
                      : 'Synced with in-game /cc and Discord thread (5s slowmode). Anti-spam: 1 msg / 2s, max 5 / 10s.'}
                  </p>
                </div>
              </div>

              <div style={{
                display: 'flex',
                flexDirection: 'column',
                gap: 6,
                minHeight: 180,
                maxHeight: 320,
                overflowY: 'auto',
                padding: 10,
                borderRadius: 6,
                border: '1px solid var(--edge)',
                background: 'var(--surface-soft)',
              }}>
                {clanChat.length === 0 ? (
                  <p className="muted" style={{ margin: 0, fontSize: 12.5 }}>
                    {ru ? 'Сообщений пока нет. Напишите первым!' : 'No messages yet. Say hello to your clan!'}
                  </p>
                ) : clanChat.map((m) => (
                  <div key={m.id} style={{ display: 'flex', flexDirection: 'column', gap: 2, fontSize: 12.5 }}>
                    <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
                      <strong>{displayPlayerName(m.sender_username)}</strong>
                      <span className="aero-badge" data-tone={m.source === 'game' ? 'ok' : m.source === 'discord' ? 'info' : 'neutral'} style={{ fontSize: 10 }}>
                        {m.source === 'game' ? (ru ? 'Игра' : 'Game') : m.source === 'discord' ? 'Discord' : (ru ? 'Сайт' : 'Web')}
                      </span>
                      <span className="muted" style={{ fontSize: 11 }}>{formatDateTime(locale, m.created_at)}</span>
                    </div>
                    <div style={{ whiteSpace: 'pre-wrap', overflowWrap: 'anywhere' }}>{m.body}</div>
                  </div>
                ))}
              </div>

              {chatError && (
                <div className="note" data-tone="error" role="alert">
                  <p style={{ margin: 0, fontSize: 12 }}>{chatError}</p>
                </div>
              )}

              <form
                onSubmit={async (e) => {
                  e.preventDefault()
                  const trimmed = chatDraft.trim()
                  if (!trimmed) return
                  setChatSending(true)
                  setChatError('')
                  try {
                    const sent = await sendClanChatMessage(trimmed)
                    setClanChat((prev) => [...prev, sent])
                    setChatDraft('')
                  } catch (err) {
                    if (err instanceof ApiError && err.status === 429) {
                      setChatError(ru
                        ? 'Слишком быстро! Подождите 2 секунды (макс. 5 сообщений за 10 с).'
                        : 'Too fast! Wait 2 seconds between messages (max 5 per 10s).')
                    } else if (err instanceof ApiError && err.status === 401) {
                      setChatError(ru ? 'Сессия истекла. Войдите в аккаунт снова.' : 'Session expired. Please sign in again.')
                    } else if (err instanceof ApiError && err.status === 403) {
                      setChatError(ru ? 'Писать в чат могут только участники клана.' : 'Only clan members can send messages.')
                    } else {
                      setChatError(ru ? 'Не удалось отправить сообщение.' : 'Could not send message.')
                    }
                  } finally {
                    setChatSending(false)
                  }
                }}
                style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}
              >
                <input
                  type="text"
                  maxLength={256}
                  value={chatDraft}
                  onChange={(e) => setChatDraft(e.target.value)}
                  placeholder={ru ? 'Сообщение в чат клана...' : 'Message clan chat...'}
                  aria-label={ru ? 'Сообщение в чат клана' : 'Clan chat message'}
                  style={{ flex: '1 1 220px' }}
                />
                <span className="muted" style={{ fontSize: 11 }}>{chatDraft.length}/256</span>
                <button type="submit" className="btn btn-primary btn-sm" disabled={chatSending || !chatDraft.trim()}>
                  {chatSending ? (ru ? 'Отправка…' : 'Sending…') : (ru ? 'Отправить' : 'Send')}
                </button>
              </form>
            </section>
          )}

          {/* TAB: PROGRESS & WEEKLY QUESTS */}
          {activeTab === 'progress' && (
            <section style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
              {clan.announcement && (
                <div className="clan-announcement-banner">
                  <strong>{ru ? 'Объявление: ' : 'Announcement: '}</strong>
                  {clan.announcement}
                </div>
              )}

              <div className="aero-card" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
                <div className="split-row" style={{ alignItems: 'center', gap: 12 }}>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 12, minWidth: 0 }}>
                    {clan.avatar_url && (
                      <img src={clan.avatar_url} alt="" style={{ width: 44, height: 44, borderRadius: 10, objectFit: 'cover', flex: 'none' }} />
                    )}
                    <div style={{ minWidth: 0 }}>
                      <h2 style={{ margin: 0, fontSize: 16, fontWeight: 700, color: 'var(--text)' }}>
                        <span className={`clan-tag-badge clan-tag-${clan.tag_color ?? 'default'}`}>[{clan.tag}]</span>{' '}
                        {clan.name} · {ru ? `Уровень ${clanLevel} / 5` : `Level ${clanLevel} / 5`}
                      </h2>
                      <p style={{ margin: '2px 0 0', fontSize: 12, color: 'var(--muted)' }}>
                        {nextXp !== null
                          ? (ru
                            ? `Опыт: ${formatNumber(locale, clanXp)} / ${formatNumber(locale, nextXp)} XP · Повышение: ${formatCoinsLabel(nextCost ?? 0, locale)}`
                            : `XP: ${formatNumber(locale, clanXp)} / ${formatNumber(locale, nextXp)} · Upgrade: ${formatCoinsLabel(nextCost ?? 0, locale)}`)
                          : (ru
                            ? `Максимальный уровень! Опыт: ${formatNumber(locale, clanXp)} XP`
                            : `Max level reached! Total XP: ${formatNumber(locale, clanXp)} XP`)}
                      </p>
                    </div>
                  </div>
                  {nextXp !== null && isOfficerOrLeader && (
                    <button
                      type="button"
                      className="btn btn-primary btn-sm"
                      disabled={!canUpgrade || upgradingLevel}
                      onClick={async () => {
                        setUpgradingLevel(true)
                        setError('')
                        setSuccessMsg('')
                        try {
                          await upgradeClanLevel()
                          await reloadClan()
                          setSuccessMsg(ru ? `Клан повышен до уровня ${clanLevel + 1}!` : `Clan upgraded to level ${clanLevel + 1}!`)
                        } catch {
                          setError(ru ? 'Недостаточно опыта клана или монет в казне.' : 'Not enough clan XP or treasury coins.')
                        } finally {
                          setUpgradingLevel(false)
                        }
                      }}
                    >
                      {upgradingLevel ? (ru ? 'Повышение…' : 'Upgrading…') : (ru ? `Повысить до Ур. ${clanLevel + 1}` : `Upgrade to Lv ${clanLevel + 1}`)}
                    </button>
                  )}
                </div>

                <div className="aqua-meter" aria-hidden="true">
                  <span style={{ width: `${nextXp ? Math.min(100, Math.round((clanXp / Math.max(1, nextXp)) * 100)) : 100}%` }} />
                </div>

                <div className="clan-perk-grid">
                  <div className="clan-perk-tile">
                    <strong>{clanData.members.length} / {clan.max_members ?? 5}</strong>
                    <span>{ru ? 'Участников (макс.)' : 'Members (max)'}</span>
                  </div>
                  <div className="clan-perk-tile">
                    <strong>{clan.home_cooldown_secs ?? 60}s</strong>
                    <span>{ru ? 'Кулдаун /clan home' : '/clan home cooldown'}</span>
                  </div>
                  <div className="clan-perk-tile">
                    <strong>{clan.max_homes ?? 1}</strong>
                    <span>{ru ? 'Точек /clan sethome' : '/clan sethome slots'}</span>
                  </div>
                  <div className="clan-perk-tile">
                    <strong>-{clan.market_fee_discount_pct ?? 0}%</strong>
                    <span>{ru ? 'Скидка комиссии рынка' : 'Market fee discount'}</span>
                  </div>
                  <div className="clan-perk-tile">
                    <strong>+{clan.quest_bonus_pct ?? 0}%</strong>
                    <span>{ru ? 'Бонус за квесты' : 'Quest reward bonus'}</span>
                  </div>
                </div>
              </div>

              <div className="aero-card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
                <h2 style={{ margin: 0, fontSize: 15, fontWeight: 700, color: 'var(--text)' }}>
                  {ru ? 'Еженедельные клановые квесты' : 'Weekly Clan Quests'}
                </h2>
                <div className="clan-quest-list">
                  {(clanData.quests ?? []).map((q) => {
                    const pct = Math.min(100, Math.round((q.progress / Math.max(1, q.target)) * 100))
                    const done = q.status === 'completed'
                    return (
                      <div key={q.id} className={`clan-quest-card${done ? ' is-done' : ''}`}>
                        <div className="split-row" style={{ alignItems: 'center', gap: 6 }}>
                          <strong style={{ fontSize: 13 }}>{ru ? q.title_ru : q.title_en}</strong>
                          <span className="aero-badge" data-tone={done ? 'ok' : 'info'}>
                            {done ? (ru ? 'Готово' : 'Done') : `${pct}%`}
                          </span>
                        </div>
                        <div className="aqua-meter" aria-hidden="true">
                          <span style={{ width: `${pct}%` }} />
                        </div>
                        <div className="split-row" style={{ fontSize: 11.5, color: 'var(--muted)' }}>
                          <span>{formatNumber(locale, q.progress)} / {formatNumber(locale, q.target)}</span>
                          <span>+{formatNumber(locale, q.xp_reward)} XP · +{formatCoinsLabel(q.coin_reward, locale)}</span>
                        </div>
                      </div>
                    )
                  })}
                </div>
              </div>
            </section>
          )}

          {/* TAB: SETTINGS */}
          {activeTab === 'settings' && (
            <section
              className="aero-card" style={{ display: 'flex', flexDirection: 'column', gap: 16 }}
            >
              <h2 style={{ margin: 0, fontSize: 15, fontWeight: 700, color: 'var(--text)' }}>
                {t('clan.settingsTitle')}
              </h2>

              {isOfficerOrLeader && (
                <div style={{ display: 'flex', flexDirection: 'column', gap: 12, paddingBottom: 12, borderBottom: '1px solid var(--edge)' }}>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
                    {clan.avatar_url && (
                      <img src={clan.avatar_url} alt="" style={{ width: 42, height: 42, borderRadius: 8, objectFit: 'cover' }} />
                    )}
                    <input
                      ref={clanAvatarInputRef}
                      type="file"
                      accept="image/png,image/jpeg,image/webp"
                      hidden
                      onChange={async (e) => {
                        const file = e.target.files?.[0]
                        e.target.value = ''
                        if (!file) return
                        setAvatarBusy(true)
                        setError('')
                        try {
                          const bmp = await createImageBitmap(file)
                          const size = 192
                          const canvas = document.createElement('canvas')
                          canvas.width = size
                          canvas.height = size
                          const ctx = canvas.getContext('2d')
                          if (!ctx) throw new Error('canvas')
                          const side = Math.min(bmp.width, bmp.height)
                          ctx.drawImage(bmp, (bmp.width - side) / 2, (bmp.height - side) / 2, side, side, 0, 0, size, size)
                          bmp.close()
                          const dataUrl = canvas.toDataURL('image/webp', 0.86)
                          await uploadClanAvatar(dataUrl.startsWith('data:image/webp;base64,') ? dataUrl : canvas.toDataURL('image/png'))
                          await reloadClan()
                          setSuccessMsg(ru ? 'Аватар клана обновлён.' : 'Clan avatar updated.')
                        } catch {
                          setError(ru ? 'Нужен Ур. 3 и файл PNG/JPEG/WebP.' : 'Requires Lv 3 and a PNG/JPEG/WebP image.')
                        } finally {
                          setAvatarBusy(false)
                        }
                      }}
                    />
                    <button
                      type="button"
                      className="btn btn-secondary btn-sm"
                      disabled={clanLevel < 3 || avatarBusy}
                      onClick={() => clanAvatarInputRef.current?.click()}
                    >
                      {clanLevel < 3 ? (ru ? 'Аватар (с Ур. 3)' : 'Avatar (Lv 3+)') : avatarBusy ? (ru ? 'Загрузка…' : 'Uploading…') : (ru ? 'Загрузить аватар' : 'Upload avatar')}
                    </button>
                    {clan.avatar_url && (
                      <button
                        type="button"
                        className="btn btn-quiet btn-sm"
                        disabled={avatarBusy}
                        onClick={async () => {
                          setAvatarBusy(true)
                          try {
                            await deleteClanAvatar()
                            await reloadClan()
                          } finally {
                            setAvatarBusy(false)
                          }
                        }}
                      >
                        {ru ? 'Убрать' : 'Remove'}
                      </button>
                    )}
                  </div>

                  <label className="field">
                    <span>{ru ? 'Описание клана' : 'Clan description'}</span>
                    <input
                      type="text"
                      maxLength={280}
                      value={editDesc}
                      onChange={(e) => setEditDesc(e.target.value)}
                    />
                  </label>

                  <label className="field">
                    <span>{ru ? 'Закреплённое объявление (с Ур. 2)' : 'Pinned announcement (Lv 2+)'}</span>
                    <textarea
                      maxLength={280}
                      disabled={clanLevel < 2}
                      value={editAnn}
                      onChange={(e) => setEditAnn(e.target.value)}
                    />
                  </label>

                  <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                    <span style={{ fontSize: 12, fontWeight: 600 }}>
                      {ru ? 'Цвет тега:' : 'Tag color:'}{' '}
                      <span className={`clan-tag-badge clan-tag-${editTagColor}`}>[{clan.tag}]</span>
                    </span>
                    <div className="clan-color-swatches">
                      {CLAN_TAG_COLOR_OPTIONS.map((opt) => {
                        const unlocked = clanLevel >= opt.minLevel
                        return (
                          <button
                            key={opt.id}
                            type="button"
                            className={`btn btn-sm ${editTagColor === opt.id ? 'btn-primary' : 'btn-secondary'}`}
                            disabled={!unlocked}
                            onClick={() => setEditTagColor(opt.id)}
                          >
                            <span className={`clan-tag-badge clan-tag-${opt.id}`}>{opt.label}</span>
                            {!unlocked && <span style={{ fontSize: 10, opacity: 0.7 }}> Lv{opt.minLevel}</span>}
                          </button>
                        )
                      })}
                    </div>
                  </div>

                  <label style={{ display: 'inline-flex', alignItems: 'center', gap: 8, fontSize: 12.5, cursor: 'pointer' }}>
                    <input
                      type="checkbox"
                      checked={editFriendlyFire}
                      onChange={(e) => setEditFriendlyFire(e.target.checked)}
                    />
                    <span>
                      {ru
                        ? 'Разрешить огонь по соклановцам и союзникам (Friendly Fire)'
                        : 'Allow friendly fire between clanmates & allies'}
                    </span>
                  </label>

                  <div>
                    <button
                      type="button"
                      className="btn btn-primary btn-sm"
                      disabled={savingSettings}
                      onClick={async () => {
                        setSavingSettings(true)
                        setError('')
                        setSuccessMsg('')
                        try {
                          await updateClanSettings({
                            description: editDesc,
                            announcement: clanLevel >= 2 ? editAnn : undefined,
                            tag_color: editTagColor,
                            friendly_fire: editFriendlyFire,
                          })
                          await reloadClan()
                          setSuccessMsg(ru ? 'Настройки клана сохранены.' : 'Clan settings saved.')
                        } catch {
                          setError(ru ? 'Не удалось сохранить настройки клана.' : 'Could not save clan settings.')
                        } finally {
                          setSavingSettings(false)
                        }
                      }}
                    >
                      {savingSettings ? (ru ? 'Сохранение…' : 'Saving…') : (ru ? 'Сохранить настройки' : 'Save settings')}
                    </button>
                  </div>
                </div>
              )}

              <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
                <div className="split-row" style={{ alignItems: 'center', padding: '12px 16px', background: 'var(--surface-soft)', borderRadius: 6 }}>
                  <div>
                    <strong style={{ color: 'var(--text)', fontSize: 13 }}>{t('clan.leaveTitle')}</strong>
                    <p style={{ margin: '2px 0 0', fontSize: 12, color: 'var(--muted)' }}>
                      {t('clan.leaveDesc')}
                    </p>
                  </div>
                  <button
                    type="button"
                    className="btn btn-danger btn-sm"
                    onClick={handleLeave}
                  >
                    {t('clan.leaveBtn')}
                  </button>
                </div>

                {isLeader && (
                  <div className="split-row" style={{ alignItems: 'center', padding: '12px 16px', background: 'color-mix(in srgb, var(--danger) 8%, transparent)', border: '1px solid color-mix(in srgb, var(--danger) 25%, transparent)', borderRadius: 6 }}>
                    <div>
                      <strong style={{ color: 'var(--danger)', fontSize: 13 }}>{t('clan.disbandTitle')}</strong>
                      <p style={{ margin: '2px 0 0', fontSize: 12, color: 'var(--muted)' }}>
                        {t('clan.disbandDesc', { tag: clan.tag, name: clan.name })}
                      </p>
                    </div>
                    <button
                      type="button"
                      className="btn btn-danger btn-sm"
                      onClick={handleDisband}
                    >
                      {t('clan.disbandBtn')}
                    </button>
                  </div>
                )}
              </div>
            </section>
          )}
        </div>
      ) : (
        /* ================================================================== */
        /* NO-CLAN DASHBOARD VIEW (CREATE / INVITES / BROWSE)                 */
        /* ================================================================== */
        <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
          {/* Navigation for Clanless Players */}
          <nav role="tablist" className="aero-tabs">
            {(
              [
                { id: 'create', label: t('clan.noClan.tabCreate'), icon: firewallIcon },
                { id: 'invites', label: t('clan.noClan.tabInvites', { count: clanData?.pending_invites?.length ?? 0 }), icon: messengerIcon },
                { id: 'browse', label: t('clan.noClan.tabBrowse', { count: publicClans.length }), icon: globeIcon },
              ] as const
            ).map((tab) => {
              const isSelected = noClanTab === tab.id
              return (
                <button
                  key={tab.id}
                  role="tab"
                  aria-selected={isSelected}
                  type="button"
                  className="aero-tab"
                  onClick={() => {
                    playSound('click')
                    setNoClanTab(tab.id)
                    setError('')
                    setSuccessMsg('')
                  }}
                >
                  <img src={tab.icon} alt="" style={{ width: 15, height: 15, objectFit: 'contain' }} />
                  <span>{tab.label}</span>
                </button>
              )
            })}
          </nav>

          {/* TAB: CREATE CLAN */}
          {noClanTab === 'create' && (
            <div className="clan-start">
            <section className="aero-card">
              <h2 style={{ margin: '0 0 6px', fontSize: 16, fontWeight: 700, color: 'var(--text)' }}>
                {t('clan.createTitle')}
              </h2>
              <p style={{ margin: '0 0 16px', fontSize: 13, color: 'var(--muted)' }}>
                {t('clan.createSub')}
              </p>

              <form onSubmit={handleCreateClan} style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
                <div>
                  <label style={{ fontSize: 12, fontWeight: 600, color: 'var(--muted)', display: 'block', marginBottom: 4 }}>
                    {t('clan.createTagLabel')}
                  </label>
                  <input
                    type="text"
                    required
                    maxLength={6}
                    placeholder={t('clan.createTagPlaceholder')} aria-label={t('clan.createTagPlaceholder')}
                    value={createTag}
                    onChange={(e) => setCreateTag(e.target.value.toUpperCase())}
                    style={{ width: '100%', fontWeight: 700, letterSpacing: 1 }}
                  />
                </div>

                <div>
                  <label style={{ fontSize: 12, fontWeight: 600, color: 'var(--muted)', display: 'block', marginBottom: 4 }}>
                    {t('clan.createNameLabel')}
                  </label>
                  <input
                    type="text"
                    required
                    maxLength={24}
                    placeholder={t('clan.createNamePlaceholder')} aria-label={t('clan.createNamePlaceholder')}
                    value={createName}
                    onChange={(e) => setCreateName(e.target.value)}
                    style={{ width: '100%' }}
                  />
                </div>

                <div>
                  <label style={{ fontSize: 12, fontWeight: 600, color: 'var(--muted)', display: 'block', marginBottom: 4 }}>
                    {t('clan.createDescLabel')}
                  </label>
                  <textarea
                    rows={2}
                    maxLength={100}
                    placeholder={t('clan.createDescPlaceholder')} aria-label={t('clan.createDescPlaceholder')}
                    value={createDesc}
                    onChange={(e) => setCreateDesc(e.target.value)}
                    style={{ width: '100%', resize: 'none' }}
                  />
                </div>

                <button
                  type="submit"
                  disabled={submittingCreate || !createTag.trim() || !createName.trim()}
                  className="btn btn-primary"
                  style={{ marginTop: 6 }}
                >
                  {submittingCreate ? t('clan.creatingBtn') : t('clan.createSubmitBtn')}
                </button>
              </form>
            </section>

            <div className="clan-start-side">
              <section className="aero-card">
                <h2 className="clan-start-title">{t('clan.perksTitle')}</h2>
                <ul className="clan-perks">
                  {(
                    [
                      ['bases', firewallIcon],
                      ['treasury', coinIcon],
                      ['home', netcenterIcon],
                      ['diplomacy', collabIcon],
                    ] as const
                  ).map(([id, icon]) => (
                    <li key={id}>
                      <img src={icon} alt="" />
                      <div>
                        <strong>{t(`clan.perk.${id}`)}</strong>
                        <p>{t(`clan.perk.${id}Desc`)}</p>
                      </div>
                    </li>
                  ))}
                </ul>
              </section>

              <section className="aero-card">
                <div className="split-row" style={{ alignItems: 'center' }}>
                  <h2 className="clan-start-title">{t('clan.browseTitle')}</h2>
                  {publicClans.length > 0 && (
                    <button type="button" className="btn btn-secondary btn-sm" onClick={() => setNoClanTab('browse')}>
                      {t('clan.showAllBtn')}
                    </button>
                  )}
                </div>
                {publicClans.length === 0 ? (
                  <p className="clan-start-empty">{t('clan.noneYet')}</p>
                ) : (
                  <ul className="clan-start-list">
                    {publicClans.slice(0, 5).map((c) => (
                      <li key={c.id}>
                        <span className="clan-start-name"><b>[{c.tag}]</b> {c.name}</span>
                        <span className="muted">{t('clan.colMembers')}: {formatNumber(locale, c.member_count)}</span>
                      </li>
                    ))}
                  </ul>
                )}
              </section>
            </div>
            </div>
          )}

          {/* TAB: PENDING INVITES */}
          {noClanTab === 'invites' && (
            <section
              className="aero-card" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}
            >
              <h2 style={{ margin: 0, fontSize: 15, fontWeight: 700, color: 'var(--text)' }}>
                {t('clan.invitesTitle')}
              </h2>
              {clanData?.pending_invites?.length === 0 ? (
                <div style={{ textAlign: 'center', padding: 24, background: 'var(--surface-soft)', borderRadius: 6 }}>
                  <p style={{ margin: 0, color: 'var(--muted)', fontSize: 13 }}>
                    {t('clan.invitesEmpty')}
                  </p>
                </div>
              ) : (
                <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
                  {clanData?.pending_invites?.map((inv) => (
                    <div
                      key={inv.id}
                      className="split-row" style={{ padding: '12px 16px', borderRadius: 6, background: 'var(--surface-soft)', border: '1px solid var(--line)', alignItems: 'center' }}
                    >
                      <div>
                        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                          <span style={{ fontSize: 14, fontWeight: 700, color: 'var(--link)' }}>
                            [{inv.clan_tag}]
                          </span>
                          <span style={{ fontSize: 14, fontWeight: 600, color: 'var(--text)' }}>
                            {inv.clan_name}
                          </span>
                        </div>
                        <div style={{ fontSize: 11, color: 'var(--muted)', marginTop: 2 }}>
                          {t('clan.invitedFor')} <strong>{displayPlayerName(inv.invited_username)}</strong>
                        </div>
                      </div>

                      <div style={{ display: 'flex', gap: 8 }}>
                        <button
                          type="button"
                          className="btn btn-primary btn-sm"
                          onClick={() => handleAcceptInvite(inv.id, inv.clan_tag)}
                        >
                          {t('clan.acceptBtn')}
                        </button>
                        <button
                          type="button"
                          className="btn btn-secondary btn-sm"
                          onClick={() => handleDeclineInvite(inv.id)}
                        >
                          {t('clan.declineBtn')}
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </section>
          )}

          {/* TAB: BROWSE CLANS */}
          {noClanTab === 'browse' && (
            <section
              className="aero-card" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}
            >
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
                <h2 style={{ margin: 0, fontSize: 15, fontWeight: 700, color: 'var(--text)' }}>
                  {t('clan.browseTitle')}
                </h2>
                <input
                  type="text"
                  placeholder={t('clan.browsePlaceholder')} aria-label={t('clan.browsePlaceholder')}
                  value={browseFilter}
                  onChange={(e) => setBrowseFilter(e.target.value)}
                  style={{ minWidth: 220 }}
                />
              </div>

              {filteredClans.length === 0 ? (
                <p style={{ color: 'var(--muted)', fontSize: 13, textAlign: 'center', padding: 24 }}>
                  {t('clan.browseEmpty')}
                </p>
              ) : (
                <div style={{ overflowX: 'auto' }}>
                  <table className="stack-table" style={{ width: '100%', borderCollapse: 'collapse', fontSize: 13 }}>
                    <thead>
                      <tr style={{ borderBottom: '1px solid var(--line)', textAlign: 'left', color: 'var(--muted)' }}>
                        <th style={{ padding: '8px 10px' }}>{t('clan.colClan')}</th>
                        <th style={{ padding: '8px 10px' }}>{t('clan.colLeader')}</th>
                        <th style={{ padding: '8px 10px' }}>{t('clan.colMembers')}</th>
                        <th style={{ padding: '8px 10px', textAlign: 'right' }}>{t('clan.colTreasury')}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {filteredClans.map((c) => (
                        <tr key={c.id} style={{ borderBottom: '1px solid var(--line)' }}>
                          <td data-label={t('clan.colClan')} style={{ padding: '10px 10px' }}>
                            <span className={`clan-tag-badge clan-tag-${c.tag_color ?? 'default'}`} style={{ marginRight: 6 }}>
                              [{c.tag}]
                            </span>
                            <span className="aero-badge" data-tone="ok" style={{ marginRight: 6, fontSize: 10 }}>
                              {ru ? `Ур.${c.level ?? 1}` : `Lv${c.level ?? 1}`}
                            </span>
                            <span style={{ fontWeight: 600, color: 'var(--text)' }}>{c.name}</span>
                            {c.description && (
                              <div style={{ fontSize: 11, color: 'var(--muted)', marginTop: 2 }}>{c.description}</div>
                            )}
                          </td>
                          <td data-label={t('clan.colLeader')} style={{ padding: '10px 10px', color: 'var(--text)' }}>
                            {onOpenProfile ? (
                              <button
                                type="button"
                                onClick={() => onOpenProfile(c.leader_username)}
                                className="btn-link"
                                title={t('clan.viewProfileTitle', { name: displayPlayerName(c.leader_username) })}
                              >
                                {displayPlayerName(c.leader_username)}
                              </button>
                            ) : (
                              displayPlayerName(c.leader_username)
                            )}
                          </td>
                          <td data-label={t('clan.colMembers')} style={{ padding: '10px 10px', color: 'var(--muted)' }}>{formatNumber(locale, c.member_count)}</td>
                          <td data-label={t('clan.colTreasury')} style={{ padding: '10px 10px', textAlign: 'right', fontWeight: 600, fontVariantNumeric: 'tabular-nums', color: 'var(--warning)' }}>
                            {formatCoinsLabel(c.coins, locale)}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </section>
          )}
        </div>
      )}

      {/* ==================================================================== */}
      {/* MODAL: INVITE PLAYER                                                 */}
      {/* ==================================================================== */}
      {inviteModalOpen && (
        <div
          role="dialog"
          aria-modal="true"
          className="aero-modal-backdrop"
        >
          <div
            className="aero-modal"
          >
            <div className="split-row" style={{ alignItems: 'center' }}>
              <h3 style={{ margin: 0, fontSize: 15, fontWeight: 700, color: 'var(--text)' }}>
                {t('clan.modalInviteTitle')}
              </h3>
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                aria-label={locale === 'en' ? 'Close' : 'Закрыть'}
                onClick={() => setInviteModalOpen(false)}
              >
                ×
              </button>
            </div>

            <form onSubmit={handleInvite} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
              <SearchSuggest
                query={inviteUsername}
                items={inviteSuggestions}
                label={t('clan.modalInvitePlaceholder')}
                onSelect={(item) => setInviteUsername(item.label)}
              >
                <input
                  type="text"
                  required
                  autoComplete="off"
                  spellCheck={false}
                  placeholder={t('clan.modalInvitePlaceholder')}
                  aria-label={t('clan.modalInvitePlaceholder')}
                  value={inviteUsername}
                  onChange={(e) => setInviteUsername(e.target.value)}
                  style={{ width: '100%' }}
                />
              </SearchSuggest>
              <div style={{ display: 'flex', gap: 8 }}>
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  style={{ flex: 1 }}
                  onClick={() => setInviteModalOpen(false)}
                >
                  {t('clan.cancel')}
                </button>
                <button
                  type="submit"
                  disabled={submittingInvite || !inviteUsername.trim()}
                  className="btn btn-primary btn-sm"
                  style={{ flex: 1 }}
                >
                  {submittingInvite ? t('clan.modalInviteBusy') : t('clan.modalInviteSubmit')}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* ==================================================================== */}
      {/* MODAL: BANK DEPOSIT / WITHDRAW                                       */}
      {/* ==================================================================== */}
      {bankModalOpen && (
        <div
          role="dialog"
          aria-modal="true"
          className="aero-modal-backdrop"
        >
          <div
            className="aero-modal"
          >
            <div className="split-row" style={{ alignItems: 'center' }}>
              <h3 style={{ margin: 0, fontSize: 15, fontWeight: 700, color: 'var(--text)' }}>
                {bankOp === 'deposit' ? t('clan.modalBankDepositTitle') : t('clan.modalBankWithdrawTitle')}
              </h3>
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                aria-label={locale === 'en' ? 'Close' : 'Закрыть'}
                onClick={() => setBankModalOpen(false)}
              >
                ×
              </button>
            </div>

            <form onSubmit={handleBankSubmit} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
              <input
                type="text"
                inputMode="numeric"
                required
                placeholder={t('clan.modalBankPlaceholder')} aria-label={t('clan.modalBankPlaceholder')}
                value={bankAmountInput}
                onChange={(e) => setBankAmountInput(e.target.value)}
                style={{ width: '100%', fontVariantNumeric: 'tabular-nums' }}
              />

              {/* Quick Presets */}
              <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                {[1000, 5000, 25000, 100000].map((amt) => (
                  <button
                    key={amt}
                    type="button"
                    className="btn btn-secondary btn-sm"
                    onClick={() => setBankAmountInput(amt.toString())}
                  >
                    +{formatNumber(locale, amt)}
                  </button>
                ))}
              </div>

              <div style={{ display: 'flex', gap: 8, marginTop: 4 }}>
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  style={{ flex: 1 }}
                  onClick={() => setBankModalOpen(false)}
                >
                  {t('clan.cancel')}
                </button>
                <button
                  type="submit"
                  disabled={submittingBank || !bankAmountInput.trim()}
                  className="btn btn-primary btn-sm"
                  style={{ flex: 1 }}
                >
                  {submittingBank
                    ? t('clan.modalBankBusy')
                    : bankOp === 'deposit'
                      ? t('clan.modalBankDepositSubmit')
                      : t('clan.modalBankWithdrawSubmit')}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* ==================================================================== */}
      {/* MODAL: SET DIPLOMATIC RELATION                                       */}
      {/* ==================================================================== */}
      {relationModalOpen && (
        <div
          role="dialog"
          aria-modal="true"
          className="aero-modal-backdrop"
        >
          <div
            className="aero-modal"
          >
            <div className="split-row" style={{ alignItems: 'center' }}>
              <h3 style={{ margin: 0, fontSize: 15, fontWeight: 700, color: 'var(--text)' }}>
                {t('clan.modalRelationTitle')}
              </h3>
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                aria-label={locale === 'en' ? 'Close' : 'Закрыть'}
                onClick={() => setRelationModalOpen(false)}
              >
                ×
              </button>
            </div>

            <form onSubmit={handleSetRelation} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
              <div>
                <label style={{ fontSize: 12, fontWeight: 600, color: 'var(--muted)', display: 'block', marginBottom: 4 }}>
                  {t('clan.modalRelationTagLabel')}
                </label>
                <input
                  type="text"
                  required
                  maxLength={6}
                  placeholder={t('clan.modalRelationTagPlaceholder')} aria-label={t('clan.modalRelationTagPlaceholder')}
                  value={relationTag}
                  onChange={(e) => setRelationTag(e.target.value.toUpperCase())}
                  style={{ width: '100%', fontWeight: 700 }}
                />
              </div>

              <div>
                <label style={{ fontSize: 12, fontWeight: 600, color: 'var(--muted)', display: 'block', marginBottom: 4 }}>
                  {t('clan.modalRelationStatusLabel')}
                </label>
                <div style={{ display: 'grid', gridTemplateColumns: 'repeat(2, 1fr)', gap: 6 }}>
                  {(['ally', 'truce', 'war', 'neutral'] as const).map((st) => {
                    const isSelected = relationStatus === st
                    const toneClass = !isSelected
                      ? 'btn-secondary'
                      : st === 'war'
                        ? 'btn-danger'
                        : 'btn-primary'
                    return (
                      <button
                        key={st}
                        type="button"
                        className={`btn btn-sm ${toneClass}`}
                        onClick={() => {
                          playSound('click')
                          setRelationStatus(st)
                        }}
                      >
                        {t(`clan.relation.${st}`)}
                      </button>
                    )
                  })}
                </div>
              </div>

              <div style={{ display: 'flex', gap: 8, marginTop: 4 }}>
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  style={{ flex: 1 }}
                  onClick={() => setRelationModalOpen(false)}
                >
                  {t('clan.cancel')}
                </button>
                <button
                  type="submit"
                  disabled={submittingRelation || !relationTag.trim()}
                  className="btn btn-primary btn-sm"
                  style={{ flex: 1 }}
                >
                  {submittingRelation ? t('clan.modalRelationBusy') : t('clan.modalRelationSubmit')}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  )
}
