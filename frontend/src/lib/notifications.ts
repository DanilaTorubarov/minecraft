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
