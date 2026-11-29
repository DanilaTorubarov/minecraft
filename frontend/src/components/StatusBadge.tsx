interface Props {
  status: 'in_game' | 'sleeping' | 'online_web' | 'offline' | string
  label?: string
  ping?: number | null
  world?: string | null
  compact?: boolean
}

export default function StatusBadge({ status, label, ping, world, compact }: Props) {
  let defaultLabel = 'Offline'
  let dotColor = 'var(--muted)'
  let tone: 'ok' | 'info' | 'warn' | undefined

  if (status === 'in_game') {
    defaultLabel = 'In Game'
    dotColor = 'var(--success)'
    tone = 'ok'
  } else if (status === 'sleeping') {
    defaultLabel = 'Sleeping in Bed'
    dotColor = 'var(--warn)'
    tone = 'warn'
  } else if (status === 'online_web') {
    defaultLabel = 'Online on Web'
    dotColor = 'var(--link)'
    tone = 'info'
  }

  const displayLabel = label || defaultLabel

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
      title={world ? `${displayLabel} in ${world}${ping != null ? ` (${ping}ms)` : ''}` : displayLabel}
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
          {ping}ms
        </span>
      )}
    </span>
  )
}
