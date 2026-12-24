import { useEffect, useState } from 'react'
import {
  ApiError,
  adminRevokeStaffCharacter,
  banAdminWebUser,
  getAdminSecurityAlts,
  getAdminSecurityAudit,
  getAdminSecurityStaff,
  getAdminSecurityUserDetail,
  getAdminSecurityUsers,
  revokeAllAdminUserSessions,
  revokeAdminUserSession,
  setAdminUserModerator,
  unbanAdminWebUser,
  unlinkAdminUserMinecraft,
  unlockAdminUserLogin,
  type AdminSecurityAltGroup,
  type AdminSecurityAuditEntry,
  type AdminSecurityUserDetail,
  type AdminSecurityUserSummary,
} from '../lib/api'
import { formatDateTime } from '../lib/i18n'
import { displayPlayerName } from '../lib/playerName'
import { playSound } from '../lib/sounds'
import { useI18n } from '../lib/useI18n'
import bookIcon from '../assets/icons/vista-book-3.png'
import collabIcon from '../assets/icons/vista-collab.png'
import firewallIcon from '../assets/icons/vista-firewall-1.png'
import netcenterIcon from '../assets/icons/vista-netcenter.png'

type Props = {
  visible: boolean
  onError: (msg: string) => void
  onSuccess: (msg: string) => void
}

const LOG_CATEGORIES = [
  'errors', 'auth', 'moderation', 'economy', 'server', 'anticheat', 'links', 'activity', 'other',
]

/** An event the website has no name for yet is shown as the server wrote it. */
function eventName(t: (key: string) => string, event: string): string {
  const key = `admin.log.event.${event}`
  const name = t(key)
  return name === key ? event : name
}

type SecuritySubTab = 'audit' | 'accounts' | 'alts' | 'staff'

export default function AdminSecurityTab({ visible, onError, onSuccess }: Props) {
  const { locale, t } = useI18n()

  const [subTab, setSubTab] = useState<SecuritySubTab>('audit')
  const [searchDraft, setSearchDraft] = useState('')
  const [appliedQuery, setAppliedQuery] = useState('')

  // Audit Log state
  const [auditEntries, setAuditEntries] = useState<AdminSecurityAuditEntry[]>([])
  const [auditEvents, setAuditEvents] = useState<string[]>([])
  const [eventFilter, setEventFilter] = useState('')
  // '' for everything, 'problems' for warnings and errors, otherwise a category.
  const [logView, setLogView] = useState('')
  const [auditLoading, setAuditLoading] = useState(false)
  const [auditLoadingMore, setAuditLoadingMore] = useState(false)
  const [auditHasMore, setAuditHasMore] = useState(false)

  // Accounts & Sessions state
  const [users, setUsers] = useState<AdminSecurityUserSummary[]>([])
  const [usersLoading, setUsersLoading] = useState(false)

  // Alts (IP) state
  const [altGroups, setAltGroups] = useState<AdminSecurityAltGroup[]>([])
  const [altsLoading, setAltsLoading] = useState(false)

  // Staff & Roles state
  const [staffUsers, setStaffUsers] = useState<AdminSecurityUserSummary[]>([])
  const [staffLoading, setStaffLoading] = useState(false)

  const [reloadSeq, setReloadSeq] = useState(0)
  const [snapshotNowMs, setSnapshotNowMs] = useState(0)

  // Selected user dossier state
  const [selectedUserId, setSelectedUserId] = useState<number | null>(null)
  const [detail, setDetail] = useState<AdminSecurityUserDetail | null>(null)
  const [detailLoading, setDetailLoading] = useState(false)
  const [actionBusy, setActionBusy] = useState<string | null>(null)
  const [banReason, setBanReason] = useState('')
  const [banDuration, setBanDuration] = useState<string>('60')
  const [banAlsoMc, setBanAlsoMc] = useState(false)

  useEffect(() => {
    if (!visible) return
    let active = true
    const run = async () => {
      if (subTab === 'audit') {
        setAuditLoading(true)
        try {
          const res = await getAdminSecurityAudit({
            q: appliedQuery || undefined,
            event: eventFilter || undefined,
            category: logView === 'problems' ? undefined : logView || undefined,
            problems: logView === 'problems',
            limit: 60,
          })
          if (!active) return
          setAuditEvents(res.events)
          setAuditHasMore(res.entries.length === 60)
          setAuditEntries(res.entries)
        } catch {
          if (active) onError(t('admin.sec.err.load'))
        } finally {
          if (active) setAuditLoading(false)
        }
      } else if (subTab === 'accounts') {
        setUsersLoading(true)
        try {
          const list = await getAdminSecurityUsers({ q: appliedQuery || undefined, limit: 60 })
          if (!active) return
          setSnapshotNowMs(Date.now())
          setUsers(list)
        } catch {
          if (active) onError(t('admin.sec.err.load'))
        } finally {
          if (active) setUsersLoading(false)
        }
      } else if (subTab === 'alts') {
        setAltsLoading(true)
        try {
          const list = await getAdminSecurityAlts(appliedQuery || undefined)
          if (!active) return
          setAltGroups(list)
        } catch {
          if (active) onError(t('admin.sec.err.load'))
        } finally {
          if (active) setAltsLoading(false)
        }
      } else {
        setStaffLoading(true)
        try {
          const list = await getAdminSecurityStaff()
          if (!active) return
          setStaffUsers(list)
        } catch {
          if (active) onError(t('admin.sec.err.load'))
        } finally {
          if (active) setStaffLoading(false)
        }
      }
    }
    void run()
    return () => {
      active = false
    }
  }, [visible, subTab, appliedQuery, eventFilter, logView, reloadSeq, onError, t])

  useEffect(() => {
    if (!visible || selectedUserId === null) return
    let active = true
    const run = async () => {
      setDetailLoading(true)
      try {
        const data = await getAdminSecurityUserDetail(selectedUserId)
        if (!active) return
        setSnapshotNowMs(Date.now())
        setDetail(data)
      } catch {
        if (active) onError(t('admin.sec.err.detail'))
      } finally {
        if (active) setDetailLoading(false)
      }
    }
    void run()
    return () => {
      active = false
    }
  }, [visible, selectedUserId, reloadSeq, onError, t])

  const handleLoadMoreAudit = async () => {
    const last = auditEntries[auditEntries.length - 1]
    if (!last || auditLoadingMore) return
    setAuditLoadingMore(true)
    try {
      const res = await getAdminSecurityAudit({
        q: appliedQuery || undefined,
        event: eventFilter || undefined,
        category: logView === 'problems' ? undefined : logView || undefined,
        problems: logView === 'problems',
        limit: 60,
        beforeId: last.id,
      })
      setAuditEvents(res.events)
      setAuditHasMore(res.entries.length === 60)
      setAuditEntries((prev) => [...prev, ...res.entries])
    } catch {
      onError(t('admin.sec.err.load'))
    } finally {
      setAuditLoadingMore(false)
    }
  }

  const openDossier = (userId: number) => {
    playSound('click')
    onError('')
    onSuccess('')
    setSelectedUserId(userId)
  }

  const triggerRefresh = () => {
    setReloadSeq((prev) => prev + 1)
  }

  const handleRevokeSession = async (userId: number, sessionId: number) => {
    if (!window.confirm(t('admin.sec.confirm.revokeSession'))) return
    playSound('click')
    onError('')
    onSuccess('')
    setActionBusy(`session:${sessionId}`)
    try {
      await revokeAdminUserSession(userId, sessionId)
      playSound('done')
      onSuccess(t('admin.sec.ok.sessionRevoked'))
      triggerRefresh()
    } catch (err) {
      if (err instanceof ApiError && err.status === 409) {
        onError(t('admin.sec.err.currentSession'))
      } else {
        onError(t('admin.sec.err.action'))
      }
    } finally {
      setActionBusy(null)
    }
  }

  const handleRevokeAllSessions = async (userId: number, login: string) => {
    if (!window.confirm(t('admin.sec.confirm.revokeAll', { login }))) return
    playSound('click')
    onError('')
    onSuccess('')
    setActionBusy('sessions:all')
    try {
      const revoked = await revokeAllAdminUserSessions(userId)
      playSound('done')
      onSuccess(t('admin.sec.ok.allSessionsRevoked', { count: revoked }))
      triggerRefresh()
    } catch {
      onError(t('admin.sec.err.action'))
    } finally {
      setActionBusy(null)
    }
  }

  const handleUnlockLogin = async (userId: number, login: string) => {
    if (!window.confirm(t('admin.sec.confirm.unlock', { login }))) return
    playSound('click')
    onError('')
    onSuccess('')
    setActionBusy('unlock')
    try {
      await unlockAdminUserLogin(userId)
      playSound('done')
      onSuccess(t('admin.sec.ok.unlocked', { login }))
      triggerRefresh()
    } catch {
      onError(t('admin.sec.err.action'))
    } finally {
      setActionBusy(null)
    }
  }

  const handleBanWebUser = async (userId: number, login: string) => {
    if (!window.confirm(t('admin.sec.ban.confirmBan', { login }))) return
    playSound('click')
    onError('')
    onSuccess('')
    setActionBusy('ban')
    try {
      const parsed = banDuration === '' ? null : Number(banDuration)
      const duration_minutes = parsed !== null && Number.isFinite(parsed) && parsed > 0 ? Math.floor(parsed) : null
      const res = await banAdminWebUser(userId, {
        reason: banReason.trim(),
        duration_minutes,
        also_ban_minecraft: banAlsoMc,
      })
      playSound('done')
      onSuccess(
        t('admin.sec.ban.okBanned', {
          login,
          sessions: res.sessions_revoked,
          mc: res.minecraft_banned,
        }),
      )
      setBanReason('')
      triggerRefresh()
    } catch {
      onError(t('admin.sec.err.action'))
    } finally {
      setActionBusy(null)
    }
  }

  const handleUnbanWebUser = async (userId: number, login: string) => {
    if (!window.confirm(t('admin.sec.ban.confirmUnban', { login }))) return
    playSound('click')
    onError('')
    onSuccess('')
    setActionBusy('unban')
    try {
      await unbanAdminWebUser(userId)
      playSound('done')
      onSuccess(t('admin.sec.ban.okUnbanned', { login }))
      triggerRefresh()
    } catch {
      onError(t('admin.sec.err.action'))
    } finally {
      setActionBusy(null)
    }
  }

  const handleUnlinkMc = async (userId: number, uuid: string, username: string, login: string) => {
    const shownName = displayPlayerName(username)
    if (!window.confirm(t('admin.sec.confirm.unlinkMc', { name: shownName, login }))) return
    playSound('click')
    onError('')
    onSuccess('')
    setActionBusy(`unlink:${uuid}`)
    try {
      await unlinkAdminUserMinecraft(userId, uuid)
      playSound('done')
      onSuccess(t('admin.sec.ok.unlinked', { name: shownName }))
      triggerRefresh()
    } catch {
      onError(t('admin.sec.err.action'))
    } finally {
      setActionBusy(null)
    }
  }

  const handleToggleModerator = async (userId: number, login: string, nextValue: boolean) => {
    const confirmKey = nextValue ? 'admin.sec.confirm.grantMod' : 'admin.sec.confirm.revokeMod'
    if (!window.confirm(t(confirmKey, { login }))) return
    playSound('click')
    onError('')
    onSuccess('')
    setActionBusy('moderator')
    try {
      await setAdminUserModerator(userId, nextValue)
      playSound('done')
      onSuccess(t(nextValue ? 'admin.sec.ok.modGranted' : 'admin.sec.ok.modRevoked', { login }))
      triggerRefresh()
    } catch {
      onError(t('admin.sec.err.action'))
    } finally {
      setActionBusy(null)
    }
  }

  const isActivelyLocked = (lockedUntil: string | null | undefined) => {
    if (!lockedUntil) return false
    const ms = Date.parse(lockedUntil)
    return Number.isFinite(ms) && ms > snapshotNowMs
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
      {/* Header & Refresh */}
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
        <div>
          <h3 style={{ margin: 0, fontSize: 15, fontWeight: 700 }}>{t('admin.sec.title')}</h3>
          <p style={{ margin: '2px 0 0', fontSize: 12, color: 'var(--muted)' }}>{t('admin.sec.subtitle')}</p>
        </div>
        <button
          type="button"
          className="btn btn-secondary btn-sm"
          onClick={() => {
            playSound('click')
            triggerRefresh()
          }}
        >
          {t('admin.sec.refreshBtn')}
        </button>
      </div>

      {/* Unified Search Bar */}
      <form
        onSubmit={(e) => {
          e.preventDefault()
          playSound('click')
          setAppliedQuery(searchDraft.trim())
        }}
        style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}
      >
        <input
          type="text"
          value={searchDraft}
          onChange={(e) => setSearchDraft(e.target.value)}
          placeholder={t('admin.sec.searchPlaceholder')}
          style={{
            flex: '1 1 260px',
            padding: '7px 12px',
            borderRadius: 6,
            border: '1px solid var(--frame)',
            background: 'var(--surface)',
            color: 'var(--text)',
            fontSize: 13,
          }}
        />
        <button type="submit" className="btn btn-primary btn-sm">
          {t('admin.sec.searchBtn')}
        </button>
        {(searchDraft || appliedQuery) && (
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={() => {
              playSound('click')
              setSearchDraft('')
              setAppliedQuery('')
            }}
          >
            {t('admin.sec.clearSearch')}
          </button>
        )}
      </form>

      {/* Sub-tabs */}
      <div className="aero-tabs" role="tablist" aria-label={t('admin.sec.title')}>
        {(
          [
            { id: 'audit', label: t('admin.sec.subtab.audit'), icon: bookIcon },
            { id: 'accounts', label: t('admin.sec.subtab.accounts'), icon: collabIcon },
            { id: 'alts', label: t('admin.sec.subtab.alts'), icon: netcenterIcon },
            { id: 'staff', label: t('admin.sec.subtab.staff'), icon: firewallIcon },
          ] as const
        ).map((tab) => (
          <button
            key={tab.id}
            role="tab"
            type="button"
            aria-selected={subTab === tab.id}
            className="aero-tab"
            onClick={() => {
              playSound('click')
              setSubTab(tab.id)
            }}
          >
            <img src={tab.icon} alt="" style={{ width: 15, height: 15, objectFit: 'contain' }} />
            <span>{tab.label}</span>
          </button>
        ))}
      </div>

      {/* Main content + optional side dossier */}
      <div className="admin-security-layout" data-has-detail={selectedUserId !== null ? 'true' : 'false'}>
        <section
          style={{
            background: 'var(--surface)',
            border: '1px solid var(--frame)',
            borderRadius: 8,
            padding: 14,
            minWidth: 0,
            display: 'flex',
            flexDirection: 'column',
            gap: 12,
          }}
        >
          {/* SUBTAB 1: AUDIT LOG */}
          {subTab === 'audit' && (
            <>
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 8 }}>
                <select
                  aria-label={t('admin.sec.audit.viewFilter')}
                  value={logView}
                  onChange={(e) => {
                    playSound('click')
                    setLogView(e.target.value)
                  }}
                  style={{
                    padding: '6px 10px',
                    borderRadius: 6,
                    border: '1px solid var(--frame)',
                    background: 'var(--surface-soft)',
                    color: 'var(--text)',
                    fontSize: 12,
                  }}
                >
                  <option value="">{t('admin.sec.audit.allCategories')}</option>
                  <option value="problems">{t('admin.sec.audit.problems')}</option>
                  {LOG_CATEGORIES.map((category) => (
                    <option key={category} value={category}>
                      {t(`admin.log.cat.${category}`)}
                    </option>
                  ))}
                </select>
                <select
                  aria-label={t('admin.sec.audit.eventFilter')}
                  value={eventFilter}
                  onChange={(e) => {
                    playSound('click')
                    setEventFilter(e.target.value)
                  }}
                  style={{
                    padding: '6px 10px',
                    borderRadius: 6,
                    border: '1px solid var(--frame)',
                    background: 'var(--surface-soft)',
                    color: 'var(--text)',
                    fontSize: 12,
                  }}
                >
                  <option value="">{t('admin.sec.audit.allEvents')}</option>
                  {auditEvents.map((ev) => (
                    <option key={ev} value={ev}>
                      {eventName(t, ev)}
                    </option>
                  ))}
                </select>
              </div>

              {auditLoading ? (
                <div style={{ fontSize: 13, color: 'var(--muted)', padding: '16px 4px' }}>
                  {t('admin.sec.audit.loading')}
                </div>
              ) : auditEntries.length === 0 ? (
                <div style={{ fontSize: 13, color: 'var(--muted)', padding: '16px 4px' }}>
                  {t('admin.sec.audit.empty')}
                </div>
              ) : (
                <>
                  <div style={{ overflowX: 'auto' }}>
                    <table style={{ width: '100%', borderCollapse: 'collapse', fontSize: 12 }}>
                      <thead>
                        <tr style={{ borderBottom: '1px solid var(--frame)', color: 'var(--muted)', textAlign: 'left' }}>
                          <th style={{ padding: '6px 8px' }}>{t('admin.sec.audit.colTime')}</th>
                          <th style={{ padding: '6px 8px' }}>{t('admin.sec.audit.colEvent')}</th>
                          <th style={{ padding: '6px 8px' }}>{t('admin.sec.audit.colUser')}</th>
                          <th style={{ padding: '6px 8px' }}>{t('admin.sec.audit.colIp')}</th>
                          <th style={{ padding: '6px 8px' }}>{t('admin.sec.audit.colDetail')}</th>
                        </tr>
                      </thead>
                      <tbody>
                        {auditEntries.map((entry) => (
                          <tr
                            key={entry.id}
                            style={{
                              borderBottom: '1px solid var(--line)',
                              background:
                                selectedUserId !== null && entry.user_id === selectedUserId
                                  ? 'rgba(14, 165, 233, 0.12)'
                                  : undefined,
                            }}
                          >
                            <td style={{ padding: '7px 8px', whiteSpace: 'nowrap', color: 'var(--muted)', fontVariantNumeric: 'tabular-nums' }}>
                              {formatDateTime(locale, entry.at)}
                            </td>
                            <td style={{ padding: '7px 8px', whiteSpace: 'nowrap' }}>
                              <span title={entry.event}>{eventName(t, entry.event)}</span>
                              {entry.level !== 'info' && (
                                <span
                                  className="aero-badge"
                                  data-tone={entry.level === 'error' ? 'danger' : 'warn'}
                                  style={{ fontSize: 10, marginLeft: 6 }}
                                >
                                  {t(`admin.log.level.${entry.level}`)}
                                </span>
                              )}
                            </td>
                            <td style={{ padding: '7px 8px' }}>
                              {entry.user_id !== null ? (
                                <button
                                  type="button"
                                  className="btn btn-quiet"
                                  style={{ padding: '2px 6px', minHeight: 22, fontSize: 12, textAlign: 'left' }}
                                  onClick={() => openDossier(entry.user_id!)}
                                >
                                  {entry.login || `#${entry.user_id}`}
                                </button>
                              ) : (
                                <span style={{ color: 'var(--muted)' }}>{t('admin.sec.audit.systemActor')}</span>
                              )}
                            </td>
                            <td style={{ padding: '7px 8px', fontFamily: 'monospace', fontSize: 11, color: 'var(--muted)' }}>
                              {entry.ip || '—'}
                            </td>
                            <td style={{ padding: '7px 8px', wordBreak: 'break-word', maxWidth: 320 }}>
                              {entry.detail || '—'}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>

                  {auditHasMore && (
                    <div style={{ display: 'flex', justifyContent: 'center', paddingTop: 4 }}>
                      <button
                        type="button"
                        className="btn btn-secondary btn-sm"
                        disabled={auditLoadingMore}
                        onClick={() => void handleLoadMoreAudit()}
                      >
                        {auditLoadingMore ? t('admin.sec.audit.loadingMore') : t('admin.sec.audit.loadMore')}
                      </button>
                    </div>
                  )}
                </>
              )}
            </>
          )}

          {/* SUBTAB 2: ACCOUNTS & SESSIONS */}
          {subTab === 'accounts' && (
            <>
              {usersLoading ? (
                <div style={{ fontSize: 13, color: 'var(--muted)', padding: '16px 4px' }}>
                  {t('admin.sec.accounts.loading')}
                </div>
              ) : users.length === 0 ? (
                <div style={{ fontSize: 13, color: 'var(--muted)', padding: '16px 4px' }}>
                  {t('admin.sec.accounts.empty')}
                </div>
              ) : (
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  {users.map((u) => {
                    const locked = isActivelyLocked(u.locked_until)
                    const selected = selectedUserId === u.id
                    return (
                      <button
                        key={u.id}
                        type="button"
                        onClick={() => openDossier(u.id)}
                        style={{
                          textAlign: 'left',
                          width: '100%',
                          padding: '10px 12px',
                          borderRadius: 8,
                          border: selected ? '1px solid var(--link)' : '1px solid var(--line)',
                          background: selected ? 'rgba(14, 165, 233, 0.14)' : 'var(--surface-soft)',
                          color: 'var(--text)',
                          cursor: 'pointer',
                          display: 'flex',
                          flexDirection: 'column',
                          gap: 6,
                        }}
                      >
                        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                          <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                            <strong style={{ fontSize: 13 }}>{u.login_displayed}</strong>
                            <span style={{ fontSize: 12, color: 'var(--muted)' }}>{u.email}</span>
                          </div>
                          <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
                            {u.is_admin && (
                              <span className="aero-badge" data-tone="info" style={{ fontSize: 10 }}>
                                {t('admin.sec.role.admin')}
                              </span>
                            )}
                            {!u.is_admin && u.is_moderator && (
                              <span className="aero-badge" data-tone="ok" style={{ fontSize: 10 }}>
                                {t('admin.sec.role.moderator')}
                              </span>
                            )}
                            {u.web_ban && (
                              <span className="aero-badge" data-tone="warn" style={{ fontSize: 10 }}>
                                {u.web_ban.expires_at ? t('admin.sec.ban.badgeTimeout') : t('admin.sec.ban.badgeBan')}
                              </span>
                            )}
                            {locked && (
                              <span className="aero-badge" data-tone="danger" style={{ fontSize: 10 }}>
                                {t('admin.sec.accounts.lockedBadge')}
                              </span>
                            )}
                            {!locked && u.failed_count > 0 && (
                              <span className="aero-badge" data-tone="warn" style={{ fontSize: 10 }}>
                                {t('admin.sec.accounts.failuresBadge', { count: u.failed_count })}
                              </span>
                            )}
                            <span
                              className="aero-badge"
                              data-tone={u.active_sessions > 0 ? 'info' : undefined}
                              style={{ fontSize: 10 }}
                            >
                              {t('admin.sec.accounts.sessionsBadge', { count: u.active_sessions })}
                            </span>
                          </div>
                        </div>

                        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap', fontSize: 11, color: 'var(--muted)' }}>
                          <span>
                            {u.minecraft_accounts.length > 0
                              ? u.minecraft_accounts.map((mc) => displayPlayerName(mc.username)).join(', ')
                              : t('admin.sec.accounts.noMc')}
                          </span>
                          <span>
                            {t('admin.sec.accounts.lastIp', { ip: u.last_ip || '—' })}
                            {u.last_seen_at ? ` · ${formatDateTime(locale, u.last_seen_at)}` : ''}
                          </span>
                        </div>
                      </button>
                    )
                  })}
                </div>
              )}
            </>
          )}

          {/* SUBTAB 3: ALTS (IP) */}
          {subTab === 'alts' && (
            <>
              {altsLoading ? (
                <div style={{ fontSize: 13, color: 'var(--muted)', padding: '16px 4px' }}>
                  {t('admin.sec.alts.loading')}
                </div>
              ) : altGroups.length === 0 ? (
                <div style={{ fontSize: 13, color: 'var(--muted)', padding: '16px 4px' }}>
                  {t('admin.sec.alts.empty')}
                </div>
              ) : (
                <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
                  {altGroups.map((group) => (
                    <div
                      key={group.ip}
                      style={{
                        padding: '10px 12px',
                        borderRadius: 8,
                        border: '1px solid var(--line)',
                        background: 'var(--surface-soft)',
                        display: 'flex',
                        flexDirection: 'column',
                        gap: 8,
                      }}
                    >
                      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                          <code style={{ fontSize: 13, fontWeight: 700 }}>{group.ip}</code>
                          <span className="aero-badge" data-tone="warn" style={{ fontSize: 10 }}>
                            {t('admin.sec.alts.accountsCount', { count: group.account_count })}
                          </span>
                        </div>
                        <span style={{ fontSize: 11, color: 'var(--muted)' }}>
                          {t('admin.sec.alts.lastSeen', { time: formatDateTime(locale, group.last_seen_at) })}
                        </span>
                      </div>

                      <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6 }}>
                        {group.accounts.map((acc) => (
                          <button
                            key={acc.user_id}
                            type="button"
                            className="btn btn-secondary btn-sm"
                            style={{
                              borderColor: selectedUserId === acc.user_id ? 'var(--link)' : undefined,
                              fontSize: 12,
                            }}
                            onClick={() => openDossier(acc.user_id)}
                          >
                            <span>{acc.login_displayed}</span>
                            {acc.minecraft_usernames.length > 0 && (
                              <span style={{ color: 'var(--muted)', marginLeft: 4 }}>
                                ({acc.minecraft_usernames.map(displayPlayerName).join(', ')})
                              </span>
                            )}
                          </button>
                        ))}
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </>
          )}
          {/* SUBTAB 4: STAFF & ROLES */}
          {subTab === 'staff' && (
            <>
              <div style={{ fontSize: 12, color: 'var(--muted)' }}>{t('admin.sec.staff.hint')}</div>
              {staffLoading ? (
                <div style={{ fontSize: 13, color: 'var(--muted)', padding: '16px 4px' }}>
                  {t('admin.sec.staff.loading')}
                </div>
              ) : staffUsers.length === 0 ? (
                <div style={{ fontSize: 13, color: 'var(--muted)', padding: '16px 4px' }}>
                  {t('admin.sec.staff.empty')}
                </div>
              ) : (
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  {staffUsers.map((u) => (
                    <div
                      key={u.id}
                      style={{
                        padding: '10px 12px',
                        borderRadius: 8,
                        border: selectedUserId === u.id ? '1px solid var(--link)' : '1px solid var(--line)',
                        background: 'var(--surface-soft)',
                        display: 'flex',
                        justifyContent: 'space-between',
                        alignItems: 'center',
                        gap: 10,
                        flexWrap: 'wrap',
                      }}
                    >
                      <button
                        type="button"
                        className="btn btn-quiet"
                        style={{ padding: 0, textAlign: 'left', display: 'flex', flexDirection: 'column', alignItems: 'flex-start', gap: 2 }}
                        onClick={() => openDossier(u.id)}
                      >
                        <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                          <strong style={{ fontSize: 13 }}>{u.login_displayed}</strong>
                          <span style={{ fontSize: 12, color: 'var(--muted)' }}>{u.email}</span>
                          {u.is_admin && (
                            <span className="aero-badge" data-tone="info" style={{ fontSize: 10 }}>
                              {t('admin.sec.role.admin')}
                            </span>
                          )}
                          {!u.is_admin && u.is_moderator && (
                            <span className="aero-badge" data-tone="ok" style={{ fontSize: 10 }}>
                              {t('admin.sec.role.moderator')}
                            </span>
                          )}
                        </div>
                        <span style={{ fontSize: 11, color: 'var(--muted)' }}>
                          {u.minecraft_accounts.length > 0
                            ? u.minecraft_accounts.map((mc) => displayPlayerName(mc.username)).join(', ')
                            : t('admin.sec.accounts.noMc')}
                        </span>
                        {u.staff_character && (
                          <span className="aero-badge" data-tone="info" style={{ fontSize: 10 }}>
                            {t('admin.staffChar.badge', { name: displayPlayerName(u.staff_character.username) })}
                          </span>
                        )}
                      </button>

                      <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                        {u.staff_character && (
                          <button
                            type="button"
                            className="btn btn-danger btn-sm"
                            disabled={actionBusy !== null}
                            onClick={async () => {
                              const name = displayPlayerName(u.staff_character!.username)
                              if (!window.confirm(t('admin.staffChar.confirmRevoke', { name, login: u.login_displayed }))) return
                              setActionBusy(`revoke-staff-${u.id}`)
                              try {
                                await adminRevokeStaffCharacter(u.id)
                                onSuccess(t('admin.staffChar.okRevoked', { login: u.login_displayed }))
                                playSound('done')
                                const list = await getAdminSecurityStaff()
                                setStaffUsers(list)
                              } catch {
                                onError(t('admin.staffChar.errUnlink'))
                              } finally {
                                setActionBusy(null)
                              }
                            }}
                          >
                            {t('admin.staffChar.revokeBtn')}
                          </button>
                        )}
                        {!u.is_admin && (
                          <button
                            type="button"
                            className="btn btn-danger btn-sm"
                            disabled={actionBusy !== null}
                            onClick={() => void handleToggleModerator(u.id, u.login_displayed, false)}
                          >
                            {t('admin.sec.detail.revokeMod')}
                          </button>
                        )}
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </>
          )}
        </section>

        {/* DOSSIER PANEL */}
        {selectedUserId !== null && (
          <aside
            style={{
              background: 'var(--surface)',
              border: '1px solid var(--frame)',
              borderRadius: 8,
              padding: 14,
              display: 'flex',
              flexDirection: 'column',
              gap: 12,
              minWidth: 0,
            }}
          >
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8 }}>
              <h4 style={{ margin: 0, fontSize: 14, fontWeight: 700 }}>{t('admin.sec.detail.title')}</h4>
              <button
                type="button"
                className="btn btn-quiet"
                style={{ fontSize: 11, padding: '2px 8px', minHeight: 24 }}
                onClick={() => {
                  setSelectedUserId(null)
                  setDetail(null)
                }}
              >
                {t('admin.sec.detail.close')}
              </button>
            </div>

            {detailLoading && !detail ? (
              <div style={{ fontSize: 12, color: 'var(--muted)' }}>{t('admin.sec.detail.loading')}</div>
            ) : detail ? (
              <>
                {/* Identity Summary */}
                <div
                  style={{
                    padding: '10px 12px',
                    borderRadius: 6,
                    background: 'var(--surface-soft)',
                    border: '1px solid var(--line)',
                    display: 'flex',
                    flexDirection: 'column',
                    gap: 4,
                  }}
                >
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                    <strong style={{ fontSize: 15 }}>{detail.user.login_displayed}</strong>
                    <span style={{ fontSize: 11, color: 'var(--muted)' }}>
                      {t('admin.sec.detail.userId', { id: detail.user.id })}
                    </span>
                  </div>
                  <div style={{ fontSize: 12, color: 'var(--muted)' }}>{detail.user.email}</div>
                  <div style={{ fontSize: 12, color: 'var(--muted)' }}>
                    {t('admin.sec.detail.fullName', { name: detail.user.displayed_nickname || detail.user.login_displayed })}
                  </div>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap', marginTop: 4 }}>
                    <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
                      <span style={{ fontSize: 11, color: 'var(--muted)' }}>{t('admin.sec.detail.roleTitle')}:</span>
                      {detail.user.is_admin && (
                        <span className="aero-badge" data-tone="info" style={{ fontSize: 10 }}>
                          {t('admin.sec.role.admin')}
                        </span>
                      )}
                      {detail.user.is_moderator && (
                        <span className="aero-badge" data-tone="ok" style={{ fontSize: 10 }}>
                          {t('admin.sec.role.moderator')}
                        </span>
                      )}
                      {!detail.user.is_admin && !detail.user.is_moderator && (
                        <span style={{ fontSize: 11, color: 'var(--muted)' }}>—</span>
                      )}
                    </div>
                    {!detail.user.is_admin && (
                      <button
                        type="button"
                        className={`btn btn-sm ${detail.user.is_moderator ? 'btn-danger' : 'btn-primary'}`}
                        disabled={actionBusy !== null}
                        onClick={() =>
                          void handleToggleModerator(
                            detail.user.id,
                            detail.user.login_displayed,
                            !detail.user.is_moderator,
                          )
                        }
                      >
                        {detail.user.is_moderator ? t('admin.sec.detail.revokeMod') : t('admin.sec.detail.grantMod')}
                      </button>
                    )}
                  </div>
                </div>

                {/* Lockout Protection */}
                <div
                  style={{
                    padding: '10px 12px',
                    borderRadius: 6,
                    background: 'var(--surface-soft)',
                    border: '1px solid var(--line)',
                    display: 'flex',
                    flexDirection: 'column',
                    gap: 6,
                  }}
                >
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                    <strong style={{ fontSize: 12 }}>{t('admin.sec.detail.lockoutTitle')}</strong>
                    {detail.lockout && (detail.lockout.failed_count > 0 || detail.lockout.locked_until) && (
                      <button
                        type="button"
                        className="btn btn-secondary btn-sm"
                        disabled={actionBusy !== null}
                        onClick={() => void handleUnlockLogin(detail.user.id, detail.user.login_displayed)}
                      >
                        {t('admin.sec.detail.unlockBtn')}
                      </button>
                    )}
                  </div>
                  {/* Web Account Ban / Timeout */}
                  <div
                    style={{
                      marginTop: 8,
                      paddingTop: 8,
                      borderTop: '1px solid var(--line)',
                      display: 'flex',
                      flexDirection: 'column',
                      gap: 8,
                    }}
                  >
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                      <strong style={{ fontSize: 12 }}>{t('admin.sec.ban.title')}</strong>
                      {detail.web_ban && (
                        <button
                          type="button"
                          className="btn btn-secondary btn-sm"
                          disabled={actionBusy !== null}
                          onClick={() => void handleUnbanWebUser(detail.user.id, detail.user.login_displayed)}
                        >
                          {t('admin.sec.ban.unbanBtn')}
                        </button>
                      )}
                    </div>
                    {detail.web_ban && (
                      <div className="note" data-tone="error" style={{ margin: 0, fontSize: 12 }}>
                        <div>
                          <strong>
                            {detail.web_ban.expires_at
                              ? t('admin.sec.ban.activeUntil', { date: formatDateTime(locale, detail.web_ban.expires_at) })
                              : t('admin.sec.ban.activePerm')}
                          </strong>
                        </div>
                        <div>{detail.web_ban.reason} ({detail.web_ban.banned_by_name})</div>
                      </div>
                    )}
                    <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                      {[
                        { val: '15', key: 'admin.sec.ban.dur15m' },
                        { val: '60', key: 'admin.sec.ban.dur1h' },
                        { val: '1440', key: 'admin.sec.ban.dur24h' },
                        { val: '10080', key: 'admin.sec.ban.dur7d' },
                        { val: '', key: 'admin.sec.ban.durPerm' },
                      ].map((opt) => (
                        <button
                          key={opt.key}
                          type="button"
                          className={banDuration === opt.val ? 'btn btn-primary btn-sm' : 'btn btn-secondary btn-sm'}
                          onClick={() => setBanDuration(opt.val)}
                        >
                          {t(opt.key)}
                        </button>
                      ))}
                    </div>
                    <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
                      <input
                        type="text"
                        value={banReason}
                        onChange={(e) => setBanReason(e.target.value)}
                        placeholder={t('admin.sec.ban.reasonPlaceholder')}
                        style={{ flex: '1 1 180px', fontSize: 12, padding: '5px 8px' }}
                      />
                      <label style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 12 }}>
                        <input
                          type="checkbox"
                          checked={banAlsoMc}
                          onChange={(e) => setBanAlsoMc(e.target.checked)}
                        />
                        {t('admin.sec.ban.alsoMc')}
                      </label>
                      <button
                        type="button"
                        className="btn btn-secondary btn-sm"
                        disabled={actionBusy !== null}
                        onClick={() => void handleBanWebUser(detail.user.id, detail.user.login_displayed)}
                      >
                        {t('admin.sec.ban.applyBtn')}
                      </button>
                    </div>
                  </div>
                  {!detail.lockout || (detail.lockout.failed_count === 0 && !detail.lockout.locked_until) ? (
                    <div style={{ fontSize: 12, color: 'var(--muted)' }}>{t('admin.sec.detail.lockoutClean')}</div>
                  ) : (
                    <div style={{ display: 'flex', flexDirection: 'column', gap: 3, fontSize: 12 }}>
                      <span>
                        {t('admin.sec.detail.lockoutFailures', {
                          count: detail.lockout.failed_count,
                          since: formatDateTime(locale, detail.lockout.first_failed_at),
                        })}
                      </span>
                      {detail.lockout.locked_until && (
                        <span
                          className="aero-badge"
                          data-tone={isActivelyLocked(detail.lockout.locked_until) ? 'danger' : 'warn'}
                          style={{ alignSelf: 'flex-start', fontSize: 11 }}
                        >
                          {t('admin.sec.detail.lockedUntil', {
                            time: formatDateTime(locale, detail.lockout.locked_until),
                          })}
                        </span>
                      )}
                    </div>
                  )}
                </div>

                {/* Linked Minecraft Accounts */}
                <div
                  style={{
                    padding: '10px 12px',
                    borderRadius: 6,
                    background: 'var(--surface-soft)',
                    border: '1px solid var(--line)',
                    display: 'flex',
                    flexDirection: 'column',
                    gap: 6,
                  }}
                >
                  <strong style={{ fontSize: 12 }}>
                    {t('admin.sec.detail.mcTitle', { count: detail.minecraft_accounts.length })}
                  </strong>
                  {detail.minecraft_accounts.length === 0 ? (
                    <div style={{ fontSize: 12, color: 'var(--muted)' }}>{t('admin.sec.detail.mcEmpty')}</div>
                  ) : (
                    <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                      {detail.minecraft_accounts.map((mc) => (
                        <div
                          key={mc.uuid}
                          style={{
                            display: 'flex',
                            justifyContent: 'space-between',
                            alignItems: 'center',
                            gap: 8,
                            padding: '6px 8px',
                            borderRadius: 6,
                            background: 'var(--surface)',
                            border: '1px solid var(--line)',
                          }}
                        >
                          <div style={{ minWidth: 0 }}>
                            <div style={{ fontSize: 13, fontWeight: 600 }}>{displayPlayerName(mc.username)}</div>
                            <div style={{ fontSize: 10, color: 'var(--muted)', fontFamily: 'monospace', wordBreak: 'break-all' }}>
                              {mc.uuid}
                            </div>
                          </div>
                          <button
                            type="button"
                            className="btn btn-danger btn-sm"
                            disabled={actionBusy !== null}
                            onClick={() =>
                              void handleUnlinkMc(detail.user.id, mc.uuid, mc.username, detail.user.login_displayed)
                            }
                          >
                            {t('admin.sec.detail.mcUnlinkBtn')}
                          </button>
                        </div>
                      ))}
                    </div>
                  )}
                </div>

                {/* Active Sessions */}
                <div
                  style={{
                    padding: '10px 12px',
                    borderRadius: 6,
                    background: 'var(--surface-soft)',
                    border: '1px solid var(--line)',
                    display: 'flex',
                    flexDirection: 'column',
                    gap: 6,
                  }}
                >
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                    <strong style={{ fontSize: 12 }}>
                      {t('admin.sec.detail.sessionsTitle', { count: detail.sessions.length })}
                    </strong>
                    {detail.sessions.some((s) => !s.is_current) && (
                      <button
                        type="button"
                        className="btn btn-danger btn-sm"
                        disabled={actionBusy !== null}
                        onClick={() => void handleRevokeAllSessions(detail.user.id, detail.user.login_displayed)}
                      >
                        {t('admin.sec.detail.revokeAllBtn')}
                      </button>
                    )}
                  </div>
                  {detail.sessions.length === 0 ? (
                    <div style={{ fontSize: 12, color: 'var(--muted)' }}>{t('admin.sec.detail.sessionsEmpty')}</div>
                  ) : (
                    <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                      {detail.sessions.map((sess) => (
                        <div
                          key={sess.id}
                          style={{
                            display: 'flex',
                            justifyContent: 'space-between',
                            alignItems: 'center',
                            gap: 8,
                            padding: '6px 8px',
                            borderRadius: 6,
                            background: 'var(--surface)',
                            border: '1px solid var(--line)',
                          }}
                        >
                          <div style={{ minWidth: 0, display: 'flex', flexDirection: 'column', gap: 2 }}>
                            <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
                              <code style={{ fontSize: 12 }}>{sess.ip || '—'}</code>
                              {sess.is_current && (
                                <span className="aero-badge" data-tone="ok" style={{ fontSize: 10 }}>
                                  {t('admin.sec.detail.currentBadge')}
                                </span>
                              )}
                            </div>
                            <div style={{ fontSize: 11, color: 'var(--muted)' }}>
                              {t('admin.sec.detail.sessionCreated', { time: formatDateTime(locale, sess.created_at) })}
                              {' · '}
                              {t('admin.sec.detail.sessionExpires', { time: formatDateTime(locale, sess.expires_at) })}
                            </div>
                            {sess.user_agent && (
                              <div
                                title={sess.user_agent}
                                style={{
                                  fontSize: 10,
                                  color: 'var(--muted)',
                                  whiteSpace: 'nowrap',
                                  overflow: 'hidden',
                                  textOverflow: 'ellipsis',
                                  maxWidth: 280,
                                }}
                              >
                                {sess.user_agent}
                              </div>
                            )}
                          </div>
                          <button
                            type="button"
                            className="btn btn-danger btn-sm"
                            disabled={sess.is_current || actionBusy !== null}
                            onClick={() => void handleRevokeSession(detail.user.id, sess.id)}
                          >
                            {t('admin.sec.detail.revokeBtn')}
                          </button>
                        </div>
                      ))}
                    </div>
                  )}
                </div>

                {/* Shared IPs / Alts */}
                <div
                  style={{
                    padding: '10px 12px',
                    borderRadius: 6,
                    background: 'var(--surface-soft)',
                    border: '1px solid var(--line)',
                    display: 'flex',
                    flexDirection: 'column',
                    gap: 6,
                  }}
                >
                  <strong style={{ fontSize: 12 }}>
                    {t('admin.sec.detail.sharedIpsTitle', { count: detail.shared_ips.length })}
                  </strong>
                  {detail.shared_ips.length === 0 ? (
                    <div style={{ fontSize: 12, color: 'var(--muted)' }}>{t('admin.sec.detail.sharedIpsEmpty')}</div>
                  ) : (
                    <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                      {detail.shared_ips.map((shared) => (
                        <div key={shared.ip} style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
                          <code style={{ fontSize: 11, color: 'var(--muted)' }}>{shared.ip}</code>
                          <div style={{ display: 'flex', flexWrap: 'wrap', gap: 4 }}>
                            {shared.users.map((other) => (
                              <button
                                key={other.id}
                                type="button"
                                className="btn btn-secondary btn-sm"
                                style={{ fontSize: 11 }}
                                onClick={() => openDossier(other.id)}
                              >
                                {other.login_displayed}
                                {other.minecraft_usernames.length > 0
                                  ? ` (${other.minecraft_usernames.map(displayPlayerName).join(', ')})`
                                  : ''}
                              </button>
                            ))}
                          </div>
                        </div>
                      ))}
                    </div>
                  )}
                </div>

                {/* Recent Audit Events */}
                <div
                  style={{
                    padding: '10px 12px',
                    borderRadius: 6,
                    background: 'var(--surface-soft)',
                    border: '1px solid var(--line)',
                    display: 'flex',
                    flexDirection: 'column',
                    gap: 6,
                  }}
                >
                  <strong style={{ fontSize: 12 }}>{t('admin.sec.detail.recentAuditTitle')}</strong>
                  {detail.recent_audit.length === 0 ? (
                    <div style={{ fontSize: 12, color: 'var(--muted)' }}>{t('admin.sec.detail.recentAuditEmpty')}</div>
                  ) : (
                    <div style={{ display: 'flex', flexDirection: 'column', gap: 4, maxHeight: 240, overflowY: 'auto' }}>
                      {detail.recent_audit.map((ev) => (
                        <div
                          key={ev.id}
                          style={{
                            fontSize: 11,
                            padding: '5px 7px',
                            borderRadius: 4,
                            background: 'var(--surface)',
                            border: '1px solid var(--line)',
                            display: 'flex',
                            flexDirection: 'column',
                            gap: 2,
                          }}
                        >
                          <div style={{ display: 'flex', justifyContent: 'space-between', gap: 6, flexWrap: 'wrap' }}>
                            <span title={ev.event}>{eventName(t, ev.event)}</span>
                            <span style={{ color: 'var(--muted)' }}>{formatDateTime(locale, ev.at)}</span>
                          </div>
                          {(ev.ip || ev.detail) && (
                            <div style={{ color: 'var(--muted)', wordBreak: 'break-word' }}>
                              {ev.ip ? `${ev.ip}` : ''}
                              {ev.ip && ev.detail ? ' · ' : ''}
                              {ev.detail || ''}
                            </div>
                          )}
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              </>
            ) : null}
          </aside>
        )}
      </div>
    </div>
  )
}
