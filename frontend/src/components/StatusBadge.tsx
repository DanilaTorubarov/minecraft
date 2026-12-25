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
  let tone: 'ok' | 'info' | 'warn' | undefined

  if (status === 'in_game') {
    tone = 'ok'
  } else if (status === 'sleeping') {
    tone = 'warn'
  } else if (status === 'online_web') {
    tone = 'info'
  }

  const displayLabel = KNOWN_STATUSES.has(status)
    ? t(`status.${status}`)
    : label || t('status.offline')
  const pingUnit = locale === 'ru' ? 'мс' : 'ms'
  const baseTitle = world ? t('status.inWorld', { label: displayLabel, world }) : displayLabel

  return (
    <span
      className="status-badge"
      data-tone={tone}
      data-compact={compact ? 'true' : undefined}
      title={ping != null ? `${baseTitle} (${ping} ${pingUnit})` : baseTitle}
    >
      <span className="orb" aria-hidden="true" />
      <span>{displayLabel}</span>
      {!compact && ping != null && ping > 0 && (
        <span className="status-badge-ping">
          {ping}{pingUnit}
        </span>
      )}
    </span>
  )
}
