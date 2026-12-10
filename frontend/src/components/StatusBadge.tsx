import { useI18n } from '../lib/useI18n'

interface Props {
  status: 'in_game' | 'sleeping' | 'online_web' | 'offline' | string
  label?: string
  ping?: number | null
  world?: string | null
  compact?: boolean
}

const KNOWN_STATUSES = new Set(['in_game', 'sleeping', 'online_web', 'offline'])

export default function StatusBadge({ status, label, ping, world, compact }: Props) {
  const { locale, t } = useI18n()
  let dotColor = 'var(--muted)'
  let tone: 'ok' | 'info' | 'warn' | undefined

  if (status === 'in_game') {
    dotColor = 'var(--success)'
    tone = 'ok'
  } else if (status === 'sleeping') {
    dotColor = 'var(--warn)'
    tone = 'warn'
  } else if (status === 'online_web') {
    dotColor = 'var(--link)'
    tone = 'info'
  }

  const displayLabel = KNOWN_STATUSES.has(status)
    ? t(`status.${status}`)
    : label || t('status.offline')
  const pingUnit = locale === 'ru' ? 'мс' : 'ms'
  const baseTitle = world ? t('status.inWorld', { label: displayLabel, world }) : displayLabel

  return (
    <span
      className={`aero-badge status-badge status-badge-${status}`}
      data-tone={tone}
      style={{
        gap: 5,
        padding: compact ? '2px 8px' : '3px 10px',
        fontSize: compact ? 11 : 12,
        whiteSpace: 'nowrap',
      }}
      title={ping != null ? `${baseTitle} (${ping} ${pingUnit})` : baseTitle}
    >
      <span
        style={{
          width: 7,
          height: 7,
          borderRadius: '50%',
          backgroundColor: dotColor,
          boxShadow: status === 'in_game' ? `0 0 6px ${dotColor}` : undefined,
          flexShrink: 0,
        }}
        aria-hidden="true"
      />
      <span>{displayLabel}</span>
      {!compact && ping != null && ping > 0 && (
        <span style={{ opacity: 0.75, fontSize: 10, fontWeight: 500 }}>
          {ping}{pingUnit}
        </span>
      )}
    </span>
  )
}
