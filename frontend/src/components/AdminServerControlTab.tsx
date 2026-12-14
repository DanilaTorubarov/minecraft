import { useEffect, useState } from 'react'
import {
  getServerMaintenance,
  runAdminWhitelistAction,
  runAdminWorldAction,
  sendAdminBroadcast,
  setAdminServerMaintenance,
  type ServerMaintenanceState,
} from '../lib/api'
import { playSound } from '../lib/sounds'
import { useI18n } from '../lib/useI18n'

type Props = {
  visible: boolean
  onError: (msg: string) => void
  onSuccess: (msg: string) => void
}

export default function AdminServerControlTab({ visible, onError, onSuccess }: Props) {
  const { t } = useI18n()

  // Broadcast state
  const [bTitle, setBTitle] = useState('')
  const [bMessage, setBMessage] = useState('')
  const [bChat, setBChat] = useState(true)
  const [bTitleScreen, setBTitleScreen] = useState(false)
  const [bActionBar, setBActionBar] = useState(false)
  const [bWeb, setBWeb] = useState(false)
  const [bSending, setBSending] = useState(false)

  // Maintenance state
  const [maintenance, setMaintenance] = useState<ServerMaintenanceState | null>(null)
  const [mReason, setMReason] = useState('')
  const [mKickNonOps, setMKickNonOps] = useState(true)
  const [mBusy, setMBusy] = useState(false)

  // Whitelist & World command output
  const [wlUser, setWlUser] = useState('')
  const [cmdBusy, setCmdBusy] = useState(false)
  const [cmdOutput, setCmdOutput] = useState<string[]>([])

  useEffect(() => {
    if (!visible) return
    let active = true
    const run = async () => {
      try {
        const state = await getServerMaintenance()
        if (!active) return
        setMaintenance(state)
        if (state.message) setMReason(state.message)
      } catch {
        // leave current state if transient error
      }
    }
    void run()
    return () => {
      active = false
    }
  }, [visible])

  const handleBroadcast = async (e: React.FormEvent) => {
    e.preventDefault()
    if (bSending) return
    onError('')
    onSuccess('')
    if (!bMessage.trim() || (!bChat && !bTitleScreen && !bActionBar && !bWeb)) {
      onError(t('admin.srv.broadcast.needText'))
      return
    }
    playSound('click')
    setBSending(true)
    try {
      const res = await sendAdminBroadcast({
        title: bTitle.trim() || undefined,
        message: bMessage.trim(),
        chat: bChat,
        title_screen: bTitleScreen,
        actionbar: bActionBar,
        web_notification: bWeb,
      })
      playSound('done')
      onSuccess(
        t('admin.srv.broadcast.okSent', {
          cmds: res.queued_commands,
          users: res.notified_users,
        }),
      )
      setBMessage('')
    } catch {
      onError(t('admin.srv.err'))
    } finally {
      setBSending(false)
    }
  }

  const handleToggleMaintenance = async () => {
    if (mBusy) return
    playSound('click')
    onError('')
    onSuccess('')
    const nextEnabled = !(maintenance?.enabled ?? false)
    setMBusy(true)
    try {
      const updated = await setAdminServerMaintenance({
        enabled: nextEnabled,
        message: mReason.trim(),
        kick_non_ops: nextEnabled && mKickNonOps,
      })
      setMaintenance(updated)
      playSound('done')
      onSuccess(
        nextEnabled
          ? t('admin.srv.maint.okOn', { kicked: updated.kicked ?? 0 })
          : t('admin.srv.maint.okOff'),
      )
    } catch {
      onError(t('admin.srv.err'))
    } finally {
      setMBusy(false)
    }
  }

  const handleWhitelist = async (action: 'add' | 'remove' | 'list' | 'reload') => {
    if (cmdBusy) return
    if ((action === 'add' || action === 'remove') && !wlUser.trim()) return
    playSound('click')
    onError('')
    onSuccess('')
    setCmdBusy(true)
    try {
      const out = await runAdminWhitelistAction({
        action,
        username: action === 'add' || action === 'remove' ? wlUser.trim() : undefined,
      })
      setCmdOutput(out)
      playSound('done')
      if (action === 'add' || action === 'remove') setWlUser('')
    } catch {
      onError(t('admin.srv.err'))
    } finally {
      setCmdBusy(false)
    }
  }

  const handleWorldAction = async (
    action: 'time_day' | 'time_night' | 'weather_clear' | 'weather_rain' | 'weather_thunder' | 'save_all',
  ) => {
    if (cmdBusy) return
    playSound('click')
    onError('')
    onSuccess('')
    setCmdBusy(true)
    try {
      const out = await runAdminWorldAction(action)
      setCmdOutput(out)
      playSound('done')
    } catch {
      onError(t('admin.srv.err'))
    } finally {
      setCmdBusy(false)
    }
  }

  const isMaintOn = Boolean(maintenance?.enabled)

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
      <div>
        <h3 style={{ margin: 0, fontSize: 15, fontWeight: 700 }}>{t('admin.srv.title')}</h3>
        <p style={{ margin: '2px 0 0', fontSize: 12, color: 'var(--muted)' }}>{t('admin.srv.subtitle')}</p>
      </div>

      {/* 1. BROADCAST CARD */}
      <form
        onSubmit={(e) => void handleBroadcast(e)}
        style={{
          background: 'var(--surface)',
          border: '1px solid var(--frame)',
          borderRadius: 8,
          padding: 14,
          display: 'flex',
          flexDirection: 'column',
          gap: 10,
        }}
      >
        <strong style={{ fontSize: 13 }}>{t('admin.srv.broadcast.title')}</strong>
        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(220px, 1fr))', gap: 10 }}>
          <label style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: 12, fontWeight: 600 }}>
            <span>{t('admin.srv.broadcast.titleLabel')}</span>
            <input
              type="text"
              maxLength={80}
              value={bTitle}
              onChange={(e) => setBTitle(e.target.value)}
              placeholder={t('admin.srv.broadcast.titlePlaceholder')}
              style={{
                padding: '7px 10px',
                borderRadius: 6,
                border: '1px solid var(--frame)',
                background: 'var(--surface-soft)',
                color: 'var(--text)',
                fontSize: 13,
              }}
            />
          </label>
          <label style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: 12, fontWeight: 600 }}>
            <span>{t('admin.srv.broadcast.messageLabel')}</span>
            <input
              type="text"
              maxLength={300}
              value={bMessage}
              onChange={(e) => setBMessage(e.target.value)}
              placeholder={t('admin.srv.broadcast.messagePlaceholder')}
              style={{
                padding: '7px 10px',
                borderRadius: 6,
                border: '1px solid var(--frame)',
                background: 'var(--surface-soft)',
                color: 'var(--text)',
                fontSize: 13,
              }}
            />
          </label>
        </div>

        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 12, flexWrap: 'wrap', fontSize: 12 }}>
            <span style={{ color: 'var(--muted)', fontWeight: 600 }}>{t('admin.srv.broadcast.channels')}:</span>
            <label style={{ display: 'flex', alignItems: 'center', gap: 5, cursor: 'pointer' }}>
              <input type="checkbox" checked={bChat} onChange={(e) => setBChat(e.target.checked)} />
              <span>{t('admin.srv.broadcast.chat')}</span>
            </label>
            <label style={{ display: 'flex', alignItems: 'center', gap: 5, cursor: 'pointer' }}>
              <input type="checkbox" checked={bTitleScreen} onChange={(e) => setBTitleScreen(e.target.checked)} />
              <span>{t('admin.srv.broadcast.titleScreen')}</span>
            </label>
            <label style={{ display: 'flex', alignItems: 'center', gap: 5, cursor: 'pointer' }}>
              <input type="checkbox" checked={bActionBar} onChange={(e) => setBActionBar(e.target.checked)} />
              <span>{t('admin.srv.broadcast.actionbar')}</span>
            </label>
            <label style={{ display: 'flex', alignItems: 'center', gap: 5, cursor: 'pointer' }}>
              <input type="checkbox" checked={bWeb} onChange={(e) => setBWeb(e.target.checked)} />
              <span>{t('admin.srv.broadcast.web')}</span>
            </label>
          </div>

          <button type="submit" className="btn btn-primary btn-sm" disabled={bSending}>
            {bSending ? t('admin.srv.broadcast.sending') : t('admin.srv.broadcast.sendBtn')}
          </button>
        </div>
      </form>

      {/* 2. MAINTENANCE & WHITELIST */}
      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(280px, 1fr))', gap: 14 }}>
        <section
          style={{
            background: 'var(--surface)',
            border: '1px solid var(--frame)',
            borderRadius: 8,
            padding: 14,
            display: 'flex',
            flexDirection: 'column',
            gap: 10,
          }}
        >
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
            <strong style={{ fontSize: 13 }}>{t('admin.srv.maint.title')}</strong>
            <span className="aero-badge" data-tone={isMaintOn ? 'danger' : 'ok'} style={{ fontSize: 10 }}>
              {isMaintOn ? t('admin.srv.maint.statusOn') : t('admin.srv.maint.statusOff')}
            </span>
          </div>

          <label style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: 12, fontWeight: 600 }}>
            <span>{t('admin.srv.maint.reasonLabel')}</span>
            <input
              type="text"
              maxLength={240}
              value={mReason}
              onChange={(e) => setMReason(e.target.value)}
              placeholder={t('admin.srv.maint.reasonPlaceholder')}
              style={{
                padding: '7px 10px',
                borderRadius: 6,
                border: '1px solid var(--frame)',
                background: 'var(--surface-soft)',
                color: 'var(--text)',
                fontSize: 12,
              }}
            />
          </label>

          {!isMaintOn && (
            <label style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 12, cursor: 'pointer' }}>
              <input
                type="checkbox"
                checked={mKickNonOps}
                onChange={(e) => setMKickNonOps(e.target.checked)}
              />
              <span>{t('admin.srv.maint.kickCheck')}</span>
            </label>
          )}

          <div style={{ display: 'flex', justifyContent: 'flex-end' }}>
            <button
              type="button"
              className={`btn btn-sm ${isMaintOn ? 'btn-primary' : 'btn-danger'}`}
              disabled={mBusy}
              onClick={() => void handleToggleMaintenance()}
            >
              {isMaintOn ? t('admin.srv.maint.disableBtn') : t('admin.srv.maint.enableBtn')}
            </button>
          </div>
        </section>

        <section
          style={{
            background: 'var(--surface)',
            border: '1px solid var(--frame)',
            borderRadius: 8,
            padding: 14,
            display: 'flex',
            flexDirection: 'column',
            gap: 10,
          }}
        >
          <strong style={{ fontSize: 13 }}>{t('admin.srv.whitelist.title')}</strong>
          <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
            <input
              type="text"
              value={wlUser}
              onChange={(e) => setWlUser(e.target.value)}
              placeholder={t('admin.srv.whitelist.placeholder')}
              style={{
                flex: '1 1 150px',
                padding: '6px 10px',
                borderRadius: 6,
                border: '1px solid var(--frame)',
                background: 'var(--surface-soft)',
                color: 'var(--text)',
                fontSize: 12,
              }}
            />
            <button
              type="button"
              className="btn btn-primary btn-sm"
              disabled={cmdBusy || !wlUser.trim()}
              onClick={() => void handleWhitelist('add')}
            >
              {t('admin.srv.whitelist.addBtn')}
            </button>
            <button
              type="button"
              className="btn btn-danger btn-sm"
              disabled={cmdBusy || !wlUser.trim()}
              onClick={() => void handleWhitelist('remove')}
            >
              {t('admin.srv.whitelist.removeBtn')}
            </button>
          </div>
          <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
            <button
              type="button"
              className="btn btn-secondary btn-sm"
              disabled={cmdBusy}
              onClick={() => void handleWhitelist('list')}
            >
              {t('admin.srv.whitelist.listBtn')}
            </button>
            <button
              type="button"
              className="btn btn-secondary btn-sm"
              disabled={cmdBusy}
              onClick={() => void handleWhitelist('reload')}
            >
              {t('admin.srv.whitelist.reloadBtn')}
            </button>
          </div>
        </section>
      </div>

      {/* 3. QUICK WORLD ACTIONS */}
      <section
        style={{
          background: 'var(--surface)',
          border: '1px solid var(--frame)',
          borderRadius: 8,
          padding: 14,
          display: 'flex',
          flexDirection: 'column',
          gap: 10,
        }}
      >
        <strong style={{ fontSize: 13 }}>{t('admin.srv.world.title')}</strong>
        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
          <button type="button" className="btn btn-secondary btn-sm" disabled={cmdBusy} onClick={() => void handleWorldAction('time_day')}>
            ☀️ {t('admin.srv.world.day')}
          </button>
          <button type="button" className="btn btn-secondary btn-sm" disabled={cmdBusy} onClick={() => void handleWorldAction('time_night')}>
            🌙 {t('admin.srv.world.night')}
          </button>
          <button type="button" className="btn btn-secondary btn-sm" disabled={cmdBusy} onClick={() => void handleWorldAction('weather_clear')}>
            🌤️ {t('admin.srv.world.clear')}
          </button>
          <button type="button" className="btn btn-secondary btn-sm" disabled={cmdBusy} onClick={() => void handleWorldAction('weather_rain')}>
            🌧️ {t('admin.srv.world.rain')}
          </button>
          <button type="button" className="btn btn-secondary btn-sm" disabled={cmdBusy} onClick={() => void handleWorldAction('weather_thunder')}>
            ⛈️ {t('admin.srv.world.thunder')}
          </button>
          <button type="button" className="btn btn-primary btn-sm" disabled={cmdBusy} onClick={() => void handleWorldAction('save_all')}>
            💾 {t('admin.srv.world.saveAll')}
          </button>
        </div>

        {cmdOutput.length > 0 && (
          <div
            style={{
              padding: '8px 10px',
              borderRadius: 6,
              background: 'var(--surface-soft)',
              border: '1px solid var(--line)',
              fontSize: 11,
              fontFamily: 'monospace',
              display: 'flex',
              flexDirection: 'column',
              gap: 2,
            }}
          >
            <strong style={{ fontFamily: 'inherit', color: 'var(--muted)' }}>{t('admin.srv.outputLabel')}:</strong>
            {cmdOutput.map((line, i) => (
              <div key={i}>{line}</div>
            ))}
          </div>
        )}
      </section>
    </div>
  )
}
