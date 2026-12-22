import type { NotificationItem, TerritoryAlert } from './api.ts'
import { dismissAlert, isAlertDismissed, type DismissedAlerts } from './territoryAlerts.ts'
import type { DesktopWindowId } from './windowStack.ts'

const VALID_TARGET_WINDOWS: ReadonlySet<string> = new Set<DesktopWindowId>([
  'account',
  'settings',
  'market',
  'stats',
  'casino',
  'admin',
  'chat',
  'map',
  'clan',
  'leaderboards',
  'reports',
  'news',
  'player',
  'profile',
  'guide',
])

export function countUnreadChats(conversations: readonly { unread_count: number }[]): number {
  let total = 0
  for (const conv of conversations) {
    if (Number.isFinite(conv.unread_count) && conv.unread_count > 0) {
      total += Math.floor(conv.unread_count)
    }
  }
  return total
}

export function countPendingParcels(received: readonly { status: string }[]): number {
  let total = 0
  for (const parcel of received) {
    if (parcel.status === 'pending') {
      total += 1
    }
  }
  return total
}

export function formatBadgeCount(count: number): string {
  if (!Number.isFinite(count) || count <= 0) return ''
  const whole = Math.floor(count)
  return whole > 99 ? '99+' : String(whole)
}

export function shouldPlayNotificationSound(
  previousCount: number | null,
  nextCount: number,
  isTargetWindowOpen: boolean,
): boolean {
  if (previousCount === null || isTargetWindowOpen) return false
  return nextCount > previousCount
}

export function visibleNotifications(
  items: readonly NotificationItem[],
  dismissedAlerts: DismissedAlerts,
  now: number = Date.now(),
): NotificationItem[] {
  return items.filter((item) => !(item.urgent && isAlertDismissed(dismissedAlerts, item.id, now)))
}

export function countUnreadNotifications(
  items: readonly NotificationItem[],
  dismissedAlerts: DismissedAlerts,
  now: number = Date.now(),
): number {
  return visibleNotifications(items, dismissedAlerts, now).filter((item) => !item.read).length
}

export function dismissUrgentNotifications(
  dismissedAlerts: DismissedAlerts,
  items: readonly NotificationItem[],
  now: number = Date.now(),
): DismissedAlerts {
  let next = dismissedAlerts
  for (const item of items) {
    if (item.urgent) {
      next = dismissAlert(next, item.id, now)
    }
  }
  return next
}

export function notificationTargetWindow(targetWindow?: string | null): DesktopWindowId | null {
  if (!targetWindow || !VALID_TARGET_WINDOWS.has(targetWindow)) return null
  return targetWindow as DesktopWindowId
}

export function toTerritoryAlert(item: NotificationItem): TerritoryAlert | null {
  if ((item.kind !== 'breach' && item.kind !== 'fuel_low') || !item.uuid) {
    return null
  }
  return {
    id: item.id,
    uuid: item.uuid,
    kind: item.kind,
    title: item.title,
    message: item.message,
    block_index: item.block_index,
    world: item.world,
    x: item.x,
    y: item.y,
    z: item.z,
    fuel_seconds: item.fuel_seconds,
    actor: item.actor ?? null,
    read: item.read,
    created_at: item.created_at,
  }
}
