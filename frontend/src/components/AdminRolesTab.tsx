import { type FormEvent, useCallback, useEffect, useState } from 'react'
import { playSound } from '../lib/sounds'
import { useI18n } from '../lib/useI18n'

type CustomRole = {
  id: number
  slug: string
  name: string
  prefix: string
  color: string
  priority: number
}

type RoleAssignment = {
  username: string
  role_id: number
  role_name: string
  prefix: string
  color: string
  priority: number
  assigned_by: string
  assigned_at: string
}

type Props = {
  visible: boolean
  onError: (msg: string) => void
  onSuccess: (msg: string) => void
}

const inputStyle = {
  padding: '7px 10px',
  borderRadius: 6,
  border: '1px solid var(--frame)',
  background: 'var(--surface-soft)',
  color: 'var(--text)',
  fontSize: 13,
}

export default function AdminRolesTab({ visible, onError, onSuccess }: Props) {
  const { locale } = useI18n()
  const en = locale === 'en'

  const [roles, setRoles] = useState<CustomRole[]>([])
  const [assignments, setAssignments] = useState<RoleAssignment[]>([])
  const [busy, setBusy] = useState(false)

  // Create role fields
  const [name, setName] = useState('')
  const [prefix, setPrefix] = useState('')
  const [color, setColor] = useState('#38bdf8')
  const [priority, setPriority] = useState('100')

  // Assign role fields
  const [targetUsername, setTargetUsername] = useState('')
  const [selectedRoleId, setSelectedRoleId] = useState<string>('')

  const loadData = useCallback(async () => {
    const res = await fetch('/api/admin/roles', { credentials: 'same-origin' })
    if (!res.ok) throw new Error('HTTP ' + res.status)
    const data = (await res.json()) as { roles: CustomRole[]; assignments: RoleAssignment[] }
    setRoles(data.roles ?? [])
    setAssignments(data.assignments ?? [])
    setSelectedRoleId((prev) => prev || (data.roles?.[0] ? String(data.roles[0].id) : ''))
  }, [])

  useEffect(() => {
    if (!visible) return
    let active = true
    const run = async () => {
      try {
        const res = await fetch('/api/admin/roles', { credentials: 'same-origin' })
        if (!res.ok) throw new Error('HTTP ' + res.status)
        const data = (await res.json()) as { roles: CustomRole[]; assignments: RoleAssignment[] }
        if (!active) return
        setRoles(data.roles ?? [])
        setAssignments(data.assignments ?? [])
        setSelectedRoleId((prev) => prev || (data.roles?.[0] ? String(data.roles[0].id) : ''))
      } catch {
        if (active) {
          onError(en ? 'Failed to load custom roles.' : 'Не удалось загрузить роли и префиксы.')
        }
      }
    }
    void run()
    return () => {
      active = false
    }
  }, [visible, en, onError])

  const handleCreateRole = async (e: FormEvent) => {
    e.preventDefault()
    onError('')
    onSuccess('')
    const trimmedName = name.trim()
    const trimmedPrefix = prefix.trim()
    if (!trimmedName || !trimmedPrefix) {
      onError(en ? 'Name and prefix are required.' : 'Укажите название роли и префикс.')
      return
    }
    setBusy(true)
    try {
      const res = await fetch('/api/admin/roles', {
        method: 'POST',
        credentials: 'same-origin',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          name: trimmedName,
          prefix: trimmedPrefix,
          color: /^#[0-9a-fA-F]{6}$/.test(color) ? color : '#38bdf8',
          priority: Math.max(0, Math.min(1000, Number.parseInt(priority, 10) || 100)),
        }),
      })
      if (!res.ok) throw new Error('HTTP ' + res.status)
      playSound('done')
      setName('')
      setPrefix('')
      onSuccess(en ? 'Role created.' : 'Роль создана.')
      await loadData()
    } catch {
      onError(en ? 'Failed to create role.' : 'Не удалось создать роль.')
    } finally {
      setBusy(false)
    }
  }

  const handleDeleteRole = async (id: number) => {
    onError('')
    onSuccess('')
    setBusy(true)
    try {
      const res = await fetch(`/api/admin/roles/${id}`, {
        method: 'DELETE',
        credentials: 'same-origin',
      })
      if (!res.ok) throw new Error('HTTP ' + res.status)
      playSound('done')
      onSuccess(en ? 'Role deleted.' : 'Роль удалена.')
      await loadData()
    } catch {
      onError(en ? 'Failed to delete role.' : 'Не удалось удалить роль.')
    } finally {
      setBusy(false)
    }
  }

  const handleAssignRole = async (e: FormEvent) => {
    e.preventDefault()
    onError('')
    onSuccess('')
    const cleanUser = targetUsername.trim()
    const rid = Number.parseInt(selectedRoleId, 10)
    if (!cleanUser || !Number.isFinite(rid)) {
      onError(en ? 'Enter player username and choose a role.' : 'Укажите ник игрока и выберите роль.')
      return
    }
    setBusy(true)
    try {
      const res = await fetch('/api/admin/roles/assign', {
        method: 'POST',
        credentials: 'same-origin',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ username: cleanUser, role_id: rid }),
      })
      if (!res.ok) throw new Error('HTTP ' + res.status)
      playSound('done')
      setTargetUsername('')
      onSuccess(en ? `Assigned role to ${cleanUser}.` : `Префикс выдан игроку ${cleanUser}.`)
      await loadData()
    } catch {
      onError(en ? 'Failed to assign role.' : 'Не удалось выдать роль игроку.')
    } finally {
      setBusy(false)
    }
  }

  const handleUnassign = async (username: string) => {
    onError('')
    onSuccess('')
    setBusy(true)
    try {
      const res = await fetch(`/api/admin/roles/assign/${encodeURIComponent(username)}`, {
        method: 'DELETE',
        credentials: 'same-origin',
      })
      if (!res.ok) throw new Error('HTTP ' + res.status)
      playSound('done')
      onSuccess(en ? `Removed prefix from ${username}.` : `Префикс снят с игрока ${username}.`)
      await loadData()
    } catch {
      onError(en ? 'Failed to remove prefix.' : 'Не удалось снять префикс.')
    } finally {
      setBusy(false)
    }
  }

  const previewColor = /^#[0-9a-fA-F]{6}$/.test(color) ? color : '#38bdf8'

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
      <div>
        <h3 style={{ margin: 0, fontSize: 15, fontWeight: 700 }}>
          {en ? 'Custom Roles & In-Game Prefixes' : 'Редактор префиксов и кастомных ролей'}
        </h3>
        <p style={{ margin: '2px 0 0', fontSize: 12, color: 'var(--muted)' }}>
          {en
            ? 'Create visual role badges and assign them to players. Synced to Tab List and player nametags.'
            : 'Создавайте визуальные роли с цветным префиксом и назначайте игрокам. Отображается в табе и над головой.'}
        </p>
      </div>

      {/* 1. CREATE ROLE CARD */}
      <form
        onSubmit={(e) => void handleCreateRole(e)}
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
        <strong style={{ fontSize: 13 }}>{en ? 'Create Custom Role' : 'Создать роль'}</strong>
        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(160px, 1fr))', gap: 10 }}>
          <label style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: 12, fontWeight: 600 }}>
            <span>{en ? 'Role Name' : 'Название роли'}</span>
            <input
              type="text"
              maxLength={32}
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder={en ? 'Sponsor' : 'Спонсор'}
              style={inputStyle}
            />
          </label>
          <label style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: 12, fontWeight: 600 }}>
            <span>{en ? 'In-game Prefix' : 'Префикс в игре'}</span>
            <input
              type="text"
              maxLength={24}
              value={prefix}
              onChange={(e) => setPrefix(e.target.value)}
              placeholder="[VIP]"
              style={inputStyle}
            />
          </label>
          <label style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: 12, fontWeight: 600 }}>
            <span>{en ? 'Color' : 'Цвет (Hex)'}</span>
            <div style={{ display: 'flex', gap: 6, alignItems: 'center' }}>
              <input
                type="color"
                value={previewColor}
                onChange={(e) => setColor(e.target.value)}
                style={{ width: 34, height: 32, padding: 2, borderRadius: 6, border: '1px solid var(--frame)', background: 'var(--surface-soft)' }}
              />
              <input
                type="text"
                maxLength={7}
                value={color}
                onChange={(e) => setColor(e.target.value)}
                style={{ ...inputStyle, width: 92 }}
              />
            </div>
          </label>
          <label style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: 12, fontWeight: 600 }}>
            <span>{en ? 'Priority' : 'Приоритет'}</span>
            <input
              type="number"
              min={0}
              max={1000}
              value={priority}
              onChange={(e) => setPriority(e.target.value)}
              style={inputStyle}
            />
          </label>
        </div>

        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
          <div style={{ fontSize: 12, display: 'flex', alignItems: 'center', gap: 8 }}>
            <span style={{ color: 'var(--muted)' }}>{en ? 'Preview:' : 'Предпросмотр:'}</span>
            <span
              style={{
                padding: '3px 8px',
                borderRadius: 6,
                background: 'rgba(15, 23, 42, 0.78)',
                color: '#f8fafc',
                fontWeight: 600,
                border: '1px solid var(--frame)',
              }}
            >
              <span style={{ color: previewColor, fontWeight: 700, marginRight: 5 }}>
                {prefix.trim() || '[VIP]'}
              </span>
              PlayerName
            </span>
          </div>
          <button type="submit" disabled={busy} className="btn btn-primary">
            {en ? 'Create Role' : 'Создать роль'}
          </button>
        </div>
      </form>

      {/* 2. EXISTING ROLES LIST */}
      <div
        style={{
          background: 'var(--surface)',
          border: '1px solid var(--frame)',
          borderRadius: 8,
          padding: 14,
          display: 'flex',
          flexDirection: 'column',
          gap: 8,
        }}
      >
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <strong style={{ fontSize: 13 }}>{en ? 'Configured Roles' : 'Список ролей'}</strong>
          <button type="button" onClick={() => void loadData().catch(() => onError(en ? 'Failed to load custom roles.' : 'Не удалось загрузить роли и префиксы.'))} disabled={busy} className="btn">
            {en ? 'Refresh' : 'Обновить'}
          </button>
        </div>
        {roles.length === 0 ? (
          <p style={{ margin: 0, fontSize: 12, color: 'var(--muted)' }}>
            {en ? 'No custom roles yet.' : 'Кастомных ролей пока нет.'}
          </p>
        ) : (
          <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
            {roles.map((role) => (
              <div
                key={role.id}
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  gap: 8,
                  padding: '6px 10px',
                  borderRadius: 6,
                  border: '1px solid var(--frame)',
                  background: 'var(--surface-soft)',
                  fontSize: 12,
                }}
              >
                <span style={{ width: 10, height: 10, borderRadius: 99, background: role.color, display: 'inline-block' }} />
                <span style={{ color: role.color, fontWeight: 700 }}>{role.prefix}</span>
                <span>{role.name}</span>
                <span style={{ color: 'var(--muted)' }}>#{role.priority}</span>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void handleDeleteRole(role.id)}
                  className="btn"
                  style={{ padding: '2px 7px', fontSize: 11 }}
                >
                  {en ? 'Delete' : 'Удалить'}
                </button>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* 3. ASSIGN PREFIX TO PLAYER */}
      <form
        onSubmit={(e) => void handleAssignRole(e)}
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
        <strong style={{ fontSize: 13 }}>{en ? 'Assign Role to Player' : 'Выдать роль игроку'}</strong>
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8, alignItems: 'center' }}>
          <input
            type="text"
            maxLength={32}
            value={targetUsername}
            onChange={(e) => setTargetUsername(e.target.value)}
            placeholder={en ? 'Minecraft username' : 'Ник игрока'}
            style={{ ...inputStyle, minWidth: 180, flex: '1 1 180px' }}
          />
          <select
            value={selectedRoleId}
            onChange={(e) => setSelectedRoleId(e.target.value)}
            style={{ ...inputStyle, minWidth: 180, flex: '1 1 180px' }}
          >
            {roles.length === 0 ? (
              <option value="">{en ? 'No roles available' : 'Сначала создайте роль'}</option>
            ) : (
              roles.map((r) => (
                <option key={r.id} value={String(r.id)}>
                  {r.prefix} {r.name}
                </option>
              ))
            )}
          </select>
          <button type="submit" disabled={busy || roles.length === 0} className="btn btn-primary">
            {en ? 'Assign' : 'Выдать'}
          </button>
        </div>

        {assignments.length > 0 && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 6, marginTop: 4 }}>
            {assignments.map((a) => (
              <div
                key={a.username}
                style={{
                  display: 'flex',
                  justifyContent: 'space-between',
                  alignItems: 'center',
                  gap: 8,
                  padding: '6px 10px',
                  borderRadius: 6,
                  border: '1px solid var(--frame)',
                  background: 'var(--surface-soft)',
                  fontSize: 12,
                }}
              >
                <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                  <strong>{a.username}</strong>
                  <span style={{ color: a.color, fontWeight: 700 }}>{a.prefix}</span>
                  <span style={{ color: 'var(--muted)' }}>({a.role_name})</span>
                </div>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void handleUnassign(a.username)}
                  className="btn"
                  style={{ padding: '2px 8px', fontSize: 11 }}
                >
                  {en ? 'Remove' : 'Снять'}
                </button>
              </div>
            ))}
          </div>
        )}
      </form>
    </div>
  )
}
