import { useEffect, useState } from 'react'
import {
  getMyStaffCharacter,
  startStaffCharacterLink,
  unlinkMyStaffCharacter,
  type StaffCharacterResponse,
  type StaffLinkStartResponse,
} from '../lib/api'
import { displayPlayerName } from '../lib/playerName'
import { playSound } from '../lib/sounds'
import { useI18n } from '../lib/useI18n'

type Props = {
  visible: boolean
}

export default function StaffCharacterCard({ visible }: Props) {
  const { t } = useI18n()
  const [data, setData] = useState<StaffCharacterResponse | null>(null)
  const [linkCode, setLinkCode] = useState<StaffLinkStartResponse | null>(null)
  const [copied, setCopied] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  useEffect(() => {
    if (!visible) return
    let active = true
    ;(async () => {
      try {
        const res = await getMyStaffCharacter()
        if (active) {
          setData(res)
          setError('')
        }
      } catch {
        if (active) setError(t('admin.staffChar.errLoad'))
      }
    })()
    return () => {
      active = false
    }
  }, [visible, t])

  async function handleGenerateCode() {
    setBusy(true)
    setError('')
    setCopied(false)
    try {
      const res = await startStaffCharacterLink()
      setLinkCode(res)
      playSound('done')
    } catch {
      setError(t('admin.staffChar.errCode'))
    } finally {
      setBusy(false)
    }
  }

  async function handleUnlink() {
    if (!data?.character) return
    const ok = window.confirm(
      t('admin.staffChar.confirmUnlink', { name: displayPlayerName(data.character.username) }),
    )
    if (!ok) return
    setBusy(true)
    setError('')
    try {
      await unlinkMyStaffCharacter()
      setData({ rank: data.rank, character: null })
      setLinkCode(null)
      playSound('done')
    } catch {
      setError(t('admin.staffChar.errUnlink'))
    } finally {
      setBusy(false)
    }
  }

  async function handleCopy() {
    if (!linkCode) return
    try {
      await navigator.clipboard.writeText(`/stafflink ${linkCode.code}`)
      setCopied(true)
      playSound('click')
      setTimeout(() => setCopied(false), 2000)
    } catch {
      setCopied(false)
    }
  }

  if (!data && !error) return null

  const rankBadge = data?.rank === 'admin' ? t('admin.staffChar.rankAdmin') : t('admin.staffChar.rankMod')
  const rankTone = data?.rank === 'admin' ? 'danger' : 'info'

  return (
    <div
      style={{
        padding: '14px 16px',
        background: 'var(--surface)',
        border: '1px solid var(--frame)',
        borderRadius: 8,
        display: 'flex',
        flexDirection: 'column',
        gap: 10,
      }}
    >
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
          <strong style={{ fontSize: 13 }}>{t('admin.staffChar.title')}</strong>
          {data && (
            <span className="aero-badge" data-tone={rankTone} style={{ fontSize: 10 }}>
              {rankBadge}
            </span>
          )}
        </div>
        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
          <button
            type="button"
            className="btn btn-primary btn-sm"
            disabled={busy}
            onClick={() => void handleGenerateCode()}
          >
            {busy ? t('admin.staffChar.generating') : t('admin.staffChar.generate')}
          </button>
          {data?.character && (
            <button
              type="button"
              className="btn btn-danger btn-sm"
              disabled={busy}
              onClick={() => void handleUnlink()}
            >
              {t('admin.staffChar.unlink')}
            </button>
          )}
        </div>
      </div>

      <p style={{ margin: 0, fontSize: 12, color: 'var(--muted)', lineHeight: 1.45 }}>
        {t('admin.staffChar.desc')}
      </p>

      {data?.character ? (
        <div style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 12, flexWrap: 'wrap' }}>
          <span style={{ color: 'var(--muted)' }}>{t('admin.staffChar.linked')}</span>
          <strong style={{ fontFamily: 'monospace' }}>{displayPlayerName(data.character.username)}</strong>
          <span className="aero-badge" data-tone="ok" style={{ fontSize: 10 }}>
            Spectator · /vanish
          </span>
        </div>
      ) : (
        <div style={{ fontSize: 12, color: 'var(--muted)' }}>
          {t('admin.staffChar.empty')}
        </div>
      )}

      {linkCode && (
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
          <span style={{ fontSize: 11, color: 'var(--muted)' }}>
            {t('admin.staffChar.codeHint', { sec: linkCode.expires_in })}
          </span>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
            <code
              style={{
                padding: '4px 8px',
                borderRadius: 5,
                background: 'var(--surface)',
                border: '1px solid var(--line)',
                fontSize: 13,
                fontWeight: 700,
              }}
            >
              /stafflink {linkCode.code}
            </code>
            <button type="button" className="btn btn-sm" onClick={() => void handleCopy()}>
              {copied ? t('admin.staffChar.copied') : t('admin.staffChar.copy')}
            </button>
          </div>
        </div>
      )}

      {error && (
        <div style={{ fontSize: 12, color: 'var(--danger)' }}>
          {error}
        </div>
      )}
    </div>
  )
}
