import { translate, type Locale } from './i18n.ts'
import { displayPlayerName } from './playerName.ts'
import type { TerritoryAlert } from './api.ts'

// Dismissed territory alerts. Stored breach alerts are marked read on the server,
// but a low-fuel warning is derived from the block's live fuel level and has no
// row to mark, so the desktop remembers its id locally for a while. Without this
// a dismissed warning came back on every page reload.
export const DISMISSED_ALERTS_KEY = 'minecraft-dismissed-alerts'

/** Long enough to be respected, short enough that a still-empty core warns again. */
export const DISMISSED_ALERT_TTL_MS = 12 * 60 * 60 * 1000

export type DismissedAlerts = Record<string, number>

function isFresh(dismissedAt: unknown, now: number): dismissedAt is number {
  return typeof dismissedAt === 'number' && Number.isFinite(dismissedAt) && now - dismissedAt < DISMISSED_ALERT_TTL_MS
}

export function parseDismissedAlerts(raw: string | null, now: number): DismissedAlerts {
  if (raw === null) return {}
  let stored: unknown
  try {
    stored = JSON.parse(raw)
  } catch {
    return {}
  }
  if (typeof stored !== 'object' || stored === null || Array.isArray(stored)) return {}
  const dismissed: DismissedAlerts = {}
  for (const [id, dismissedAt] of Object.entries(stored as Record<string, unknown>)) {
    if (id !== '' && isFresh(dismissedAt, now)) dismissed[id] = dismissedAt
  }
  return dismissed
}

export function isAlertDismissed(dismissed: DismissedAlerts, id: string, now: number): boolean {
  return isFresh(dismissed[id], now)
}

export function dismissAlert(dismissed: DismissedAlerts, id: string, now: number): DismissedAlerts {
  return { ...dismissed, [id]: now }
}

export function readDismissedAlerts(now: number = Date.now()): DismissedAlerts {
  try {
    return parseDismissedAlerts(localStorage.getItem(DISMISSED_ALERTS_KEY), now)
  } catch {
    return {}
  }
}

export function writeDismissedAlerts(dismissed: DismissedAlerts, now: number = Date.now()): void {
  const fresh: DismissedAlerts = {}
  for (const [id, dismissedAt] of Object.entries(dismissed)) {
    if (isFresh(dismissedAt, now)) fresh[id] = dismissedAt
  }
  try {
    localStorage.setItem(DISMISSED_ALERTS_KEY, JSON.stringify(fresh))
  } catch {
    // Dismissing still holds for this visit without storage.
  }
}

function formatFuelRemaining(seconds: number, locale: Locale): string {
  const safe = Math.max(0, Math.floor(seconds))
  const hours = Math.floor(safe / 3600)
  const mins = Math.floor((safe % 3600) / 60)
  if (locale === 'ru') {
    return hours > 0 ? `${hours} ч ${mins} мин` : `${mins} мин`
  }
  return hours > 0 ? `${hours}h ${mins}m` : `${mins}m`
}

function extractBreachActor(alert: TerritoryAlert): string | null {
  if (alert.actor && alert.actor.trim()) {
    return alert.actor.trim()
  }
  const match = /was breached(?: again)? by ([^!.]+)/i.exec(alert.message)
  return match ? match[1].trim() : null
}

export function localizeTerritoryAlert(
  alert: TerritoryAlert,
  locale: Locale,
): { title: string; message: string } {
  if (alert.kind === 'fuel_low') {
    const index = alert.block_index ?? 1
    const time = formatFuelRemaining(alert.fuel_seconds ?? 0, locale)
    return {
      title: translate(locale, 'alerts.fuelLowTitle', { index }),
      message: translate(locale, 'alerts.fuelLowMsg', {
        index,
        x: alert.x ?? 0,
        y: alert.y ?? 0,
        z: alert.z ?? 0,
        time,
      }),
    }
  }
  if (alert.kind === 'breach') {
    const actorRaw = extractBreachActor(alert)
    const x = alert.x ?? 0
    const y = alert.y ?? 0
    const z = alert.z ?? 0
    return {
      title: translate(locale, 'alerts.breachTitle'),
      message: actorRaw
        ? translate(locale, 'alerts.breachMsgActor', { x, y, z, actor: displayPlayerName(actorRaw) })
        : translate(locale, 'alerts.breachMsgAnon', { x, y, z }),
    }
  }
  return { title: alert.title, message: alert.message }
}
