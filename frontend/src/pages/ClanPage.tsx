import { useEffect, useState } from 'react'
import {
  acceptClanInvite,
  createClan,
  declineClanInvite,
  depositClanBank,
  disbandClan,
  getMyClan,
  getPublicClans,
  inviteClanMember,
  kickClanMember,
  leaveClan,
  promoteClanMember,
  setClanRelation,
  withdrawClanBank,
  type MyClanData,
  type PublicClan,
} from '../lib/api'
import { formatDateTime, formatNumber, intlLocale } from '../lib/i18n'
import { formatCoinsLabel } from '../lib/minigames'
import { formatFuelRemaining } from '../lib/parcels'
import { displayPlayerName } from '../lib/playerName'
import { invalidateServerData } from '../lib/serverData'
import { playSound } from '../lib/sounds'
import { useI18n } from '../lib/useI18n'
import coinIcon from '../assets/icons/coin.png'
import netcenterIcon from '../assets/icons/vista-netcenter.png'
import globeIcon from '../assets/icons/vista-search-globe.png'
import StatusBadge from '../components/StatusBadge'

interface Props {
  visible: boolean
  onOpenMap?: () => void
  onOpenProfile?: (identifier: string) => void
}

type InClanTab = 'roster' | 'treasury' | 'diplomacy' | 'territories' | 'settings'
type NoClanTab = 'create' | 'invites' | 'browse'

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

  // Modals & form states
  const [inviteModalOpen, setInviteModalOpen] = useState(false)
  const [inviteUsername, setInviteUsername] = useState('')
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
    return () => {
      active = false
    }
  }, [visible, t])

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

  // Filtered public clans
  const filteredClans = publicClans.filter((c) => {
    if (!browseFilter.trim()) return true
    const q = browseFilter.toLowerCase()
    return c.tag.toLowerCase().includes(q) || c.name.toLowerCase().includes(q) || c.leader_username.toLowerCase().includes(q)
  })

  return (
    <div
      className="workspace clan-workspace"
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
          <img src={netcenterIcon} alt="" style={{ width: 42, height: 42, flexShrink: 0 }} />
          <div>
            <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
              <h1 style={{ margin: 0, fontSize: 18, fontWeight: 700, color: 'var(--text)' }}>
                {clan ? `[${clan.tag}] ${clan.name}` : t('clan.titleDefault')}
              </h1>
              {clan && clanData?.my_role && (
                <span
                  style={{
                    fontSize: 11,
                    padding: '2px 8px',
                    borderRadius: 10,
                    background: 'rgba(56, 189, 248, 0.2)',
                    color: '#0284c7',
                    fontWeight: 700,
                    textTransform: 'uppercase',
                  }}
                >
                  {t(`clan.role.${clanData.my_role}`)}
                </span>
              )}
            </div>
            <p style={{ margin: '4px 0 0', fontSize: 12, color: 'var(--muted)' }}>
              {clan
                ? clan.description || t('clan.descJoinedDefault')
                : t('clan.descDefault')}
            </p>
          </div>
        </div>

        {/* Home Location Badge */}
        {clan && clanData?.home && (
          <div
            style={{
              display: 'flex',
              alignItems: 'center',
              gap: 10,
              padding: '6px 14px',
              borderRadius: 6,
              background: 'var(--surface)',
              border: '1px solid var(--frame)',
            }}
          >
            <span style={{ fontSize: 12, color: 'var(--muted)' }}>{t('clan.homeBadge')}</span>
            <span style={{ fontSize: 12, fontWeight: 600, color: 'var(--text)' }}>
              {clanData.home.world} ({Math.round(clanData.home.x)}, {Math.round(clanData.home.y)}, {Math.round(clanData.home.z)})
            </span>
            {onOpenMap && (
              <button
                type="button"
                onClick={onOpenMap}
                style={{
                  padding: '2px 8px',
                  borderRadius: 4,
                  border: '1px solid var(--line)',
                  background: 'var(--surface-soft)',
                  color: 'var(--primary-bottom, #0284c7)',
                  fontSize: 11,
                  fontWeight: 600,
                  cursor: 'pointer',
                }}
              >
                {t('clan.mapBtn')}
              </button>
            )}
          </div>
        )}
      </div>

      {/* Global Alerts */}
      {error && (
        <div className="note" data-tone="error" role="alert" style={{ margin: 0 }}>
          {error}
        </div>
      )}

      {successMsg && (
        <div className="note" data-tone="ok" role="status" style={{ margin: 0 }}>
          ✓ {successMsg}
        </div>
      )}

      {loading ? (
        <p className="muted" style={{ textAlign: 'center', padding: 32 }}>{t('clan.loading')}</p>
      ) : clanData?.in_clan && clan ? (
        /* ================================================================== */
        /* IN-CLAN DASHBOARD VIEW                                             */
        /* ================================================================== */
        <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
          {/* Tabs Navigation */}
          <nav role="tablist" className="aero-tabs">
            {(
              [
                { id: 'roster', label: t('clan.tab.roster', { count: clanData.members.length }), icon: '👥' },
                { id: 'treasury', label: t('clan.tab.treasury', { coins: formatNumber(locale, clan.coins) }), icon: '💰' },
                { id: 'diplomacy', label: t('clan.tab.diplomacy', { count: clanData.allies.length + clanData.wars.length }), icon: '⚔️' },
                { id: 'territories', label: t('clan.tab.territories', { count: clanData.bases.length }), icon: '🏰' },
                { id: 'settings', label: t('clan.tab.settings'), icon: '⚙️' },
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
                  <span>{tab.icon}</span>
                  <span>{tab.label}</span>
                </button>
              )
            })}
          </nav>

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
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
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
                <table className="aero-table">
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
                        <td>
                          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                            <span className="aero-avatar-chip" aria-hidden="true">
                              {displayPlayerName(m.username).slice(0, 2).toUpperCase()}
                            </span>
                            <div>
                              {onOpenProfile ? (
                                <button
                                  type="button"
                                  onClick={() => onOpenProfile(m.uuid)}
                                  style={{
                                    background: 'none',
                                    border: 0,
                                    padding: 0,
                                    fontWeight: 600,
                                    color: 'var(--link)',
                                    cursor: 'pointer',
                                    textDecoration: 'underline',
                                  }}
                                  title={t('clan.viewProfileTitle', { name: displayPlayerName(m.username) })}
                                >
                                  {displayPlayerName(m.username)}
                                </button>
                              ) : (
                                <span style={{ fontWeight: 600, color: 'var(--text)' }}>{displayPlayerName(m.username)}</span>
                              )}
                              {m.uuid === clanData.my_uuid && (
                                <span className="aero-badge" data-tone="info" style={{ marginLeft: 6, fontSize: 10 }}>
                                  {t('clan.youBadge')}
                                </span>
                              )}
                            </div>
                          </div>
                        </td>
                        <td>
                          <span
                            style={{
                              fontSize: 11,
                              fontWeight: 700,
                              textTransform: 'uppercase',
                              padding: '2px 8px',
                              borderRadius: 4,
                              background:
                                m.role === 'leader'
                                  ? 'rgba(234, 179, 8, 0.2)'
                                  : m.role === 'officer'
                                    ? 'rgba(56, 189, 248, 0.2)'
                                    : 'var(--surface-soft)',
                              color:
                                m.role === 'leader'
                                  ? '#eab308'
                                  : m.role === 'officer'
                                    ? '#0284c7'
                                    : 'var(--muted)',
                            }}
                          >
                            {t(`clan.role.${m.role}`)}
                          </span>
                        </td>
                        <td style={{ color: 'var(--muted)', fontSize: 12 }}>
                          {new Date(m.joined_at).toLocaleDateString(intlLocale(locale))}
                        </td>
                        <td>
                          <StatusBadge
                            status={m.status || (m.is_online ? 'in_game' : 'offline')}
                            label={m.status_label}
                            compact
                          />
                        </td>
                        {isOfficerOrLeader && (
                          <td style={{ textAlign: 'right' }}>
                            {m.uuid !== clanData.my_uuid && (
                              <div style={{ display: 'inline-flex', gap: 6 }}>
                                {isLeader && m.role === 'member' && (
                                  <button
                                    type="button"
                                    onClick={() => handlePromote(m.uuid, displayPlayerName(m.username), 'officer')}
                                    style={{
                                      padding: '3px 8px',
                                      borderRadius: 4,
                                      border: '1px solid var(--line)',
                                      background: 'var(--surface-soft)',
                                      color: 'var(--text)',
                                      fontSize: 11,
                                      cursor: 'pointer',
                                    }}
                                  >
                                    {t('clan.promoteBtn')}
                                  </button>
                                )}
                                {isLeader && m.role === 'officer' && (
                                  <button
                                    type="button"
                                    onClick={() => handlePromote(m.uuid, displayPlayerName(m.username), 'member')}
                                    style={{
                                      padding: '3px 8px',
                                      borderRadius: 4,
                                      border: '1px solid var(--line)',
                                      background: 'var(--surface-soft)',
                                      color: 'var(--text)',
                                      fontSize: 11,
                                      cursor: 'pointer',
                                    }}
                                  >
                                    {t('clan.demoteBtn')}
                                  </button>
                                )}
                                {isLeader && (
                                  <button
                                    type="button"
                                    onClick={() => handlePromote(m.uuid, displayPlayerName(m.username), 'leader')}
                                    style={{
                                      padding: '3px 8px',
                                      borderRadius: 4,
                                      border: '1px solid rgba(234, 179, 8, 0.4)',
                                      background: 'rgba(234, 179, 8, 0.1)',
                                      color: '#ca8a04',
                                      fontSize: 11,
                                      cursor: 'pointer',
                                    }}
                                  >
                                    {t('clan.makeLeaderBtn')}
                                  </button>
                                )}
                                {(isLeader || (clanData.my_role === 'officer' && m.role === 'member')) && (
                                  <button
                                    type="button"
                                    onClick={() => handleKick(m.uuid, displayPlayerName(m.username))}
                                    style={{
                                      padding: '3px 8px',
                                      borderRadius: 4,
                                      border: '1px solid rgba(239, 68, 68, 0.4)',
                                      background: 'rgba(239, 68, 68, 0.1)',
                                      color: '#ef4444',
                                      fontSize: 11,
                                      cursor: 'pointer',
                                    }}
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
                    <span style={{ fontSize: 28, fontWeight: 800, color: 'var(--text)', fontVariantNumeric: 'tabular-nums' }}>
                      {formatCoinsLabel(clan.coins, locale)}
                    </span>
                  </div>
                </div>

                <div style={{ display: 'flex', gap: 10 }}>
                  <button
                    type="button"
                    className="btn btn-primary"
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
                      className="btn btn-secondary"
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
                    <table style={{ width: '100%', borderCollapse: 'collapse', fontSize: 12 }}>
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
                            <td style={{ padding: '8px', color: 'var(--muted)' }}>
                              {formatDateTime(locale, log.created_at)}
                            </td>
                            <td style={{ padding: '8px', fontWeight: 600, color: 'var(--text)' }}>
                              {displayPlayerName(log.player_username)}
                            </td>
                            <td style={{ padding: '8px' }}>
                              <span
                                style={{
                                  fontSize: 10,
                                  fontWeight: 700,
                                  textTransform: 'uppercase',
                                  padding: '2px 6px',
                                  borderRadius: 4,
                                  background: log.action === 'deposit' ? 'rgba(34, 197, 94, 0.15)' : 'rgba(239, 68, 68, 0.15)',
                                  color: log.action === 'deposit' ? '#16a34a' : '#ef4444',
                                }}
                              >
                                {log.action === 'deposit' ? t('clan.txDeposit') : t('clan.txWithdraw')}
                              </span>
                            </td>
                            <td
                              style={{
                                padding: '8px',
                                fontWeight: 700,
                                color: log.action === 'deposit' ? '#16a34a' : '#ef4444',
                                fontVariantNumeric: 'tabular-nums',
                              }}
                            >
                              {log.action === 'deposit' ? '+' : '-'}
                              {formatCoinsLabel(log.amount, locale)}
                            </td>
                            <td style={{ padding: '8px', textAlign: 'right', fontVariantNumeric: 'tabular-nums', color: 'var(--muted)' }}>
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
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                <h2 style={{ margin: 0, fontSize: 15, fontWeight: 700, color: 'var(--text)' }}>
                  {t('clan.diplomacyTitle')}
                </h2>
                {isOfficerOrLeader && (
                  <button
                    type="button"
                    onClick={() => {
                      playSound('click')
                      setRelationModalOpen(true)
                    }}
                    style={{
                      padding: '6px 14px',
                      borderRadius: 6,
                      background: 'linear-gradient(var(--primary-top, #38bdf8), var(--primary-bottom, #0284c7))',
                      color: '#ffffff',
                      border: '1px solid var(--primary-edge, #0284c7)',
                      fontSize: 12,
                      fontWeight: 600,
                      cursor: 'pointer',
                    }}
                  >
                    {t('clan.declareRelationBtn')}
                  </button>
                )}
              </div>

              {/* Allies Row */}
              <section
                style={{
                  padding: '16px 20px',
                  background: 'var(--surface)',
                  border: '1px solid var(--frame)',
                  borderRadius: 8,
                  display: 'flex',
                  flexDirection: 'column',
                  gap: 10,
                }}
              >
                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                  <span style={{ fontSize: 13, fontWeight: 700, color: '#16a34a' }}>{t('clan.alliesTitle')}</span>
                  <span style={{ fontSize: 11, padding: '1px 6px', borderRadius: 10, background: 'rgba(34, 197, 94, 0.15)', color: '#16a34a', fontWeight: 700 }}>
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
                          background: 'rgba(34, 197, 94, 0.1)',
                          border: '1px solid rgba(34, 197, 94, 0.3)',
                          display: 'flex',
                          alignItems: 'center',
                          gap: 8,
                          fontSize: 13,
                          fontWeight: 600,
                          color: 'var(--text)',
                        }}
                      >
                        <span style={{ color: '#16a34a' }}>[{a.other_clan_tag}]</span>
                        <span>{a.other_clan_name}</span>
                      </div>
                    ))}
                  </div>
                )}
              </section>

              {/* Truces Row */}
              <section
                style={{
                  padding: '16px 20px',
                  background: 'var(--surface)',
                  border: '1px solid var(--frame)',
                  borderRadius: 8,
                  display: 'flex',
                  flexDirection: 'column',
                  gap: 10,
                }}
              >
                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                  <span style={{ fontSize: 13, fontWeight: 700, color: '#0284c7' }}>{t('clan.trucesTitle')}</span>
                  <span style={{ fontSize: 11, padding: '1px 6px', borderRadius: 10, background: 'rgba(2, 132, 199, 0.15)', color: '#0284c7', fontWeight: 700 }}>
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
                          background: 'rgba(2, 132, 199, 0.1)',
                          border: '1px solid rgba(2, 132, 199, 0.3)',
                          display: 'flex',
                          alignItems: 'center',
                          gap: 8,
                          fontSize: 13,
                          fontWeight: 600,
                          color: 'var(--text)',
                        }}
                      >
                        <span style={{ color: '#0284c7' }}>[{tr.other_clan_tag}]</span>
                        <span>{tr.other_clan_name}</span>
                      </div>
                    ))}
                  </div>
                )}
              </section>

              {/* Wars Row */}
              <section
                style={{
                  padding: '16px 20px',
                  background: 'var(--surface)',
                  border: '1px solid var(--frame)',
                  borderRadius: 8,
                  display: 'flex',
                  flexDirection: 'column',
                  gap: 10,
                }}
              >
                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                  <span style={{ fontSize: 13, fontWeight: 700, color: '#ef4444' }}>{t('clan.warsTitle')}</span>
                  <span style={{ fontSize: 11, padding: '1px 6px', borderRadius: 10, background: 'rgba(239, 68, 68, 0.15)', color: '#ef4444', fontWeight: 700 }}>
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
                          background: 'rgba(239, 68, 68, 0.1)',
                          border: '1px solid rgba(239, 68, 68, 0.3)',
                          display: 'flex',
                          alignItems: 'center',
                          gap: 8,
                          fontSize: 13,
                          fontWeight: 600,
                          color: 'var(--text)',
                        }}
                      >
                        <span style={{ color: '#ef4444' }}>[{w.other_clan_tag}]</span>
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
              style={{
                padding: '18px 20px',
                background: 'var(--surface)',
                border: '1px solid var(--frame)',
                borderRadius: 8,
                display: 'flex',
                flexDirection: 'column',
                gap: 14,
              }}
            >
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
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
                    onClick={onOpenMap}
                    style={{
                      display: 'flex',
                      alignItems: 'center',
                      gap: 6,
                      padding: '6px 14px',
                      borderRadius: 6,
                      background: 'var(--surface-soft)',
                      border: '1px solid var(--line)',
                      color: 'var(--text)',
                      fontSize: 12,
                      fontWeight: 600,
                      cursor: 'pointer',
                    }}
                  >
                    <img src={globeIcon} alt="" style={{ width: 16, height: 16 }} />
                    {t('clan.viewMapBtn')}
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
                          border: isFuelLow ? '1px solid rgba(245, 158, 11, 0.6)' : '1px solid var(--line)',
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
                            style={{
                              fontSize: 10,
                              fontWeight: 700,
                              padding: '2px 6px',
                              borderRadius: 4,
                              background: 'rgba(56, 189, 248, 0.15)',
                              color: '#0284c7',
                            }}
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
                              color: base.fuel_seconds === 0 ? '#ef4444' : isFuelLow ? '#f59e0b' : '#16a34a',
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

          {/* TAB: SETTINGS */}
          {activeTab === 'settings' && (
            <section
              style={{
                padding: '18px 20px',
                background: 'var(--surface)',
                border: '1px solid var(--frame)',
                borderRadius: 8,
                display: 'flex',
                flexDirection: 'column',
                gap: 16,
              }}
            >
              <h2 style={{ margin: 0, fontSize: 15, fontWeight: 700, color: 'var(--text)' }}>
                {t('clan.settingsTitle')}
              </h2>

              <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', padding: '12px 16px', background: 'var(--surface-soft)', borderRadius: 6 }}>
                  <div>
                    <strong style={{ color: 'var(--text)', fontSize: 13 }}>{t('clan.leaveTitle')}</strong>
                    <p style={{ margin: '2px 0 0', fontSize: 12, color: 'var(--muted)' }}>
                      {t('clan.leaveDesc')}
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={handleLeave}
                    style={{
                      padding: '6px 14px',
                      borderRadius: 4,
                      border: '1px solid rgba(239, 68, 68, 0.4)',
                      background: 'rgba(239, 68, 68, 0.1)',
                      color: '#ef4444',
                      fontSize: 12,
                      fontWeight: 600,
                      cursor: 'pointer',
                    }}
                  >
                    {t('clan.leaveBtn')}
                  </button>
                </div>

                {isLeader && (
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', padding: '12px 16px', background: 'rgba(239, 68, 68, 0.08)', border: '1px solid rgba(239, 68, 68, 0.25)', borderRadius: 6 }}>
                    <div>
                      <strong style={{ color: '#ef4444', fontSize: 13 }}>{t('clan.disbandTitle')}</strong>
                      <p style={{ margin: '2px 0 0', fontSize: 12, color: 'var(--muted)' }}>
                        {t('clan.disbandDesc', { tag: clan.tag, name: clan.name })}
                      </p>
                    </div>
                    <button
                      type="button"
                      onClick={handleDisband}
                      style={{
                        padding: '6px 14px',
                        borderRadius: 4,
                        border: 'none',
                        background: '#ef4444',
                        color: '#ffffff',
                        fontSize: 12,
                        fontWeight: 700,
                        cursor: 'pointer',
                      }}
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
                { id: 'create', label: t('clan.noClan.tabCreate'), icon: '⚔️' },
                { id: 'invites', label: t('clan.noClan.tabInvites', { count: clanData?.pending_invites?.length ?? 0 }), icon: '✉️' },
                { id: 'browse', label: t('clan.noClan.tabBrowse', { count: publicClans.length }), icon: '🌐' },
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
                  <span>{tab.icon}</span>
                  <span>{tab.label}</span>
                </button>
              )
            })}
          </nav>

          {/* TAB: CREATE CLAN */}
          {noClanTab === 'create' && (
            <section
              style={{
                padding: '24px',
                background: 'var(--surface)',
                border: '1px solid var(--frame)',
                borderRadius: 8,
                maxWidth: 520,
              }}
            >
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
                    placeholder={t('clan.createTagPlaceholder')}
                    value={createTag}
                    onChange={(e) => setCreateTag(e.target.value.toUpperCase())}
                    style={{
                      width: '100%',
                      padding: '8px 12px',
                      borderRadius: 6,
                      border: '1px solid var(--frame)',
                      background: 'var(--field, rgba(0,0,0,0.15))',
                      color: 'var(--text)',
                      fontSize: 14,
                      fontWeight: 700,
                      letterSpacing: 1,
                    }}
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
                    placeholder={t('clan.createNamePlaceholder')}
                    value={createName}
                    onChange={(e) => setCreateName(e.target.value)}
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

                <div>
                  <label style={{ fontSize: 12, fontWeight: 600, color: 'var(--muted)', display: 'block', marginBottom: 4 }}>
                    {t('clan.createDescLabel')}
                  </label>
                  <textarea
                    rows={2}
                    maxLength={100}
                    placeholder={t('clan.createDescPlaceholder')}
                    value={createDesc}
                    onChange={(e) => setCreateDesc(e.target.value)}
                    style={{
                      width: '100%',
                      padding: '8px 12px',
                      borderRadius: 6,
                      border: '1px solid var(--frame)',
                      background: 'var(--field, rgba(0,0,0,0.15))',
                      color: 'var(--text)',
                      fontSize: 13,
                      resize: 'none',
                    }}
                  />
                </div>

                <button
                  type="submit"
                  disabled={submittingCreate || !createTag.trim() || !createName.trim()}
                  className="btn"
                  style={{
                    marginTop: 6,
                    padding: '10px 20px',
                    borderRadius: 6,
                    background: 'linear-gradient(var(--primary-top, #38bdf8), var(--primary-bottom, #0284c7))',
                    color: '#ffffff',
                    border: '1px solid var(--primary-edge, #0284c7)',
                    fontSize: 13,
                    fontWeight: 700,
                    cursor: submittingCreate ? 'not-allowed' : 'pointer',
                  }}
                >
                  {submittingCreate ? t('clan.creatingBtn') : t('clan.createSubmitBtn')}
                </button>
              </form>
            </section>
          )}

          {/* TAB: PENDING INVITES */}
          {noClanTab === 'invites' && (
            <section
              style={{
                padding: '20px',
                background: 'var(--surface)',
                border: '1px solid var(--frame)',
                borderRadius: 8,
                display: 'flex',
                flexDirection: 'column',
                gap: 12,
              }}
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
                      style={{
                        padding: '12px 16px',
                        borderRadius: 6,
                        background: 'var(--surface-soft)',
                        border: '1px solid var(--line)',
                        display: 'flex',
                        alignItems: 'center',
                        justifyContent: 'space-between',
                      }}
                    >
                      <div>
                        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                          <span style={{ fontSize: 14, fontWeight: 700, color: 'var(--primary-bottom, #0284c7)' }}>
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
                          onClick={() => handleAcceptInvite(inv.id, inv.clan_tag)}
                          style={{
                            padding: '6px 14px',
                            borderRadius: 4,
                            border: '1px solid rgba(34, 197, 94, 0.4)',
                            background: 'rgba(34, 197, 94, 0.15)',
                            color: '#16a34a',
                            fontSize: 12,
                            fontWeight: 700,
                            cursor: 'pointer',
                          }}
                        >
                          {t('clan.acceptBtn')}
                        </button>
                        <button
                          type="button"
                          onClick={() => handleDeclineInvite(inv.id)}
                          style={{
                            padding: '6px 14px',
                            borderRadius: 4,
                            border: '1px solid var(--frame)',
                            background: 'transparent',
                            color: 'var(--muted)',
                            fontSize: 12,
                            cursor: 'pointer',
                          }}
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
              style={{
                padding: '20px',
                background: 'var(--surface)',
                border: '1px solid var(--frame)',
                borderRadius: 8,
                display: 'flex',
                flexDirection: 'column',
                gap: 12,
              }}
            >
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
                <h2 style={{ margin: 0, fontSize: 15, fontWeight: 700, color: 'var(--text)' }}>
                  {t('clan.browseTitle')}
                </h2>
                <input
                  type="text"
                  placeholder={t('clan.browsePlaceholder')}
                  value={browseFilter}
                  onChange={(e) => setBrowseFilter(e.target.value)}
                  style={{
                    minWidth: 220,
                    padding: '6px 12px',
                    borderRadius: 6,
                    border: '1px solid var(--frame)',
                    background: 'var(--field, rgba(0,0,0,0.15))',
                    color: 'var(--text)',
                    fontSize: 12,
                  }}
                />
              </div>

              {filteredClans.length === 0 ? (
                <p style={{ color: 'var(--muted)', fontSize: 13, textAlign: 'center', padding: 24 }}>
                  {t('clan.browseEmpty')}
                </p>
              ) : (
                <div style={{ overflowX: 'auto' }}>
                  <table style={{ width: '100%', borderCollapse: 'collapse', fontSize: 13 }}>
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
                          <td style={{ padding: '10px 10px' }}>
                            <span style={{ fontWeight: 700, color: 'var(--primary-bottom, #0284c7)', marginRight: 6 }}>
                              [{c.tag}]
                            </span>
                            <span style={{ fontWeight: 600, color: 'var(--text)' }}>{c.name}</span>
                            {c.description && (
                              <div style={{ fontSize: 11, color: 'var(--muted)', marginTop: 2 }}>{c.description}</div>
                            )}
                          </td>
                          <td style={{ padding: '10px 10px', color: 'var(--text)' }}>
                            {onOpenProfile ? (
                              <button
                                type="button"
                                onClick={() => onOpenProfile(c.leader_username)}
                                style={{
                                  background: 'none',
                                  border: 0,
                                  padding: 0,
                                  color: 'var(--link)',
                                  cursor: 'pointer',
                                  font: 'inherit',
                                  textDecoration: 'underline',
                                }}
                                title={t('clan.viewProfileTitle', { name: displayPlayerName(c.leader_username) })}
                              >
                                {displayPlayerName(c.leader_username)}
                              </button>
                            ) : (
                              displayPlayerName(c.leader_username)
                            )}
                          </td>
                          <td style={{ padding: '10px 10px', color: 'var(--muted)' }}>{formatNumber(locale, c.member_count)}</td>
                          <td style={{ padding: '10px 10px', textAlign: 'right', fontWeight: 600, fontVariantNumeric: 'tabular-nums', color: '#eab308' }}>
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
          style={{
            position: 'absolute',
            inset: 0,
            background: 'rgba(0,0,0,0.6)',
            backdropFilter: 'blur(8px)',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            zIndex: 100,
            padding: 20,
          }}
        >
          <div
            style={{
              width: '100%',
              maxWidth: 380,
              background: 'var(--surface)',
              border: '1px solid var(--frame)',
              borderRadius: 10,
              padding: 20,
              display: 'flex',
              flexDirection: 'column',
              gap: 14,
            }}
          >
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
              <h3 style={{ margin: 0, fontSize: 15, fontWeight: 700, color: 'var(--text)' }}>
                {t('clan.modalInviteTitle')}
              </h3>
              <button
                type="button"
                onClick={() => setInviteModalOpen(false)}
                style={{ background: 'transparent', border: 'none', color: 'var(--muted)', cursor: 'pointer' }}
              >
                ✕
              </button>
            </div>

            <form onSubmit={handleInvite} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
              <input
                type="text"
                required
                placeholder={t('clan.modalInvitePlaceholder')}
                value={inviteUsername}
                onChange={(e) => setInviteUsername(e.target.value)}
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
              <div style={{ display: 'flex', gap: 8 }}>
                <button
                  type="button"
                  onClick={() => setInviteModalOpen(false)}
                  style={{
                    flex: 1,
                    padding: '8px',
                    borderRadius: 6,
                    border: '1px solid var(--frame)',
                    background: 'var(--surface-soft)',
                    color: 'var(--text)',
                    fontSize: 12,
                    cursor: 'pointer',
                  }}
                >
                  {t('clan.cancel')}
                </button>
                <button
                  type="submit"
                  disabled={submittingInvite || !inviteUsername.trim()}
                  className="btn"
                  style={{
                    flex: 1,
                    padding: '8px',
                    borderRadius: 6,
                    background: 'linear-gradient(var(--primary-top, #38bdf8), var(--primary-bottom, #0284c7))',
                    color: '#ffffff',
                    border: '1px solid var(--primary-edge, #0284c7)',
                    fontSize: 12,
                    fontWeight: 600,
                    cursor: submittingInvite ? 'not-allowed' : 'pointer',
                  }}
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
          style={{
            position: 'absolute',
            inset: 0,
            background: 'rgba(0,0,0,0.6)',
            backdropFilter: 'blur(8px)',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            zIndex: 100,
            padding: 20,
          }}
        >
          <div
            style={{
              width: '100%',
              maxWidth: 380,
              background: 'var(--surface)',
              border: '1px solid var(--frame)',
              borderRadius: 10,
              padding: 20,
              display: 'flex',
              flexDirection: 'column',
              gap: 14,
            }}
          >
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
              <h3 style={{ margin: 0, fontSize: 15, fontWeight: 700, color: 'var(--text)' }}>
                {bankOp === 'deposit' ? t('clan.modalBankDepositTitle') : t('clan.modalBankWithdrawTitle')}
              </h3>
              <button
                type="button"
                onClick={() => setBankModalOpen(false)}
                style={{ background: 'transparent', border: 'none', color: 'var(--muted)', cursor: 'pointer' }}
              >
                ✕
              </button>
            </div>

            <form onSubmit={handleBankSubmit} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
              <input
                type="text"
                inputMode="numeric"
                required
                placeholder={t('clan.modalBankPlaceholder')}
                value={bankAmountInput}
                onChange={(e) => setBankAmountInput(e.target.value)}
                style={{
                  width: '100%',
                  padding: '8px 12px',
                  borderRadius: 6,
                  border: '1px solid var(--frame)',
                  background: 'var(--field, rgba(0,0,0,0.15))',
                  color: 'var(--text)',
                  fontSize: 14,
                  fontVariantNumeric: 'tabular-nums',
                }}
              />

              {/* Quick Presets */}
              <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                {[1000, 5000, 25000, 100000].map((amt) => (
                  <button
                    key={amt}
                    type="button"
                    onClick={() => setBankAmountInput(amt.toString())}
                    style={{
                      padding: '4px 8px',
                      borderRadius: 4,
                      border: '1px solid var(--line)',
                      background: 'var(--surface-soft)',
                      color: 'var(--text)',
                      fontSize: 11,
                      cursor: 'pointer',
                    }}
                  >
                    +{formatNumber(locale, amt)}
                  </button>
                ))}
              </div>

              <div style={{ display: 'flex', gap: 8, marginTop: 4 }}>
                <button
                  type="button"
                  onClick={() => setBankModalOpen(false)}
                  style={{
                    flex: 1,
                    padding: '8px',
                    borderRadius: 6,
                    border: '1px solid var(--frame)',
                    background: 'var(--surface-soft)',
                    color: 'var(--text)',
                    fontSize: 12,
                    cursor: 'pointer',
                  }}
                >
                  {t('clan.cancel')}
                </button>
                <button
                  type="submit"
                  disabled={submittingBank || !bankAmountInput.trim()}
                  className="btn"
                  style={{
                    flex: 1,
                    padding: '8px',
                    borderRadius: 6,
                    background: 'linear-gradient(var(--primary-top, #38bdf8), var(--primary-bottom, #0284c7))',
                    color: '#ffffff',
                    border: '1px solid var(--primary-edge, #0284c7)',
                    fontSize: 12,
                    fontWeight: 600,
                    cursor: submittingBank ? 'not-allowed' : 'pointer',
                  }}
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
          style={{
            position: 'absolute',
            inset: 0,
            background: 'rgba(0,0,0,0.6)',
            backdropFilter: 'blur(8px)',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            zIndex: 100,
            padding: 20,
          }}
        >
          <div
            style={{
              width: '100%',
              maxWidth: 380,
              background: 'var(--surface)',
              border: '1px solid var(--frame)',
              borderRadius: 10,
              padding: 20,
              display: 'flex',
              flexDirection: 'column',
              gap: 14,
            }}
          >
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
              <h3 style={{ margin: 0, fontSize: 15, fontWeight: 700, color: 'var(--text)' }}>
                {t('clan.modalRelationTitle')}
              </h3>
              <button
                type="button"
                onClick={() => setRelationModalOpen(false)}
                style={{ background: 'transparent', border: 'none', color: 'var(--muted)', cursor: 'pointer' }}
              >
                ✕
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
                  placeholder={t('clan.modalRelationTagPlaceholder')}
                  value={relationTag}
                  onChange={(e) => setRelationTag(e.target.value.toUpperCase())}
                  style={{
                    width: '100%',
                    padding: '8px 12px',
                    borderRadius: 6,
                    border: '1px solid var(--frame)',
                    background: 'var(--field, rgba(0,0,0,0.15))',
                    color: 'var(--text)',
                    fontSize: 13,
                    fontWeight: 700,
                  }}
                />
              </div>

              <div>
                <label style={{ fontSize: 12, fontWeight: 600, color: 'var(--muted)', display: 'block', marginBottom: 4 }}>
                  {t('clan.modalRelationStatusLabel')}
                </label>
                <div style={{ display: 'grid', gridTemplateColumns: 'repeat(2, 1fr)', gap: 6 }}>
                  {(['ally', 'truce', 'war', 'neutral'] as const).map((st) => {
                    const isSelected = relationStatus === st
                    return (
                      <button
                        key={st}
                        type="button"
                        onClick={() => {
                          playSound('click')
                          setRelationStatus(st)
                        }}
                        style={{
                          padding: '6px',
                          borderRadius: 6,
                          border: isSelected ? '1px solid var(--primary-edge, #0284c7)' : '1px solid var(--frame)',
                          background: isSelected
                            ? st === 'war'
                              ? '#ef4444'
                              : st === 'ally'
                                ? '#16a34a'
                                : 'linear-gradient(var(--primary-top, #38bdf8), var(--primary-bottom, #0284c7))'
                            : 'var(--surface-soft)',
                          color: isSelected ? '#ffffff' : 'var(--text)',
                          fontSize: 12,
                          fontWeight: 600,
                          cursor: 'pointer',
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
                  onClick={() => setRelationModalOpen(false)}
                  style={{
                    flex: 1,
                    padding: '8px',
                    borderRadius: 6,
                    border: '1px solid var(--frame)',
                    background: 'var(--surface-soft)',
                    color: 'var(--text)',
                    fontSize: 12,
                    cursor: 'pointer',
                  }}
                >
                  {t('clan.cancel')}
                </button>
                <button
                  type="submit"
                  disabled={submittingRelation || !relationTag.trim()}
                  className="btn"
                  style={{
                    flex: 1,
                    padding: '8px',
                    borderRadius: 6,
                    background: 'linear-gradient(var(--primary-top, #38bdf8), var(--primary-bottom, #0284c7))',
                    color: '#ffffff',
                    border: '1px solid var(--primary-edge, #0284c7)',
                    fontSize: 12,
                    fontWeight: 600,
                    cursor: submittingRelation ? 'not-allowed' : 'pointer',
                  }}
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
