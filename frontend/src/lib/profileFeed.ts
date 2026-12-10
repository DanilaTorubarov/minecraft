export function clampPercent(value: number, target: number): number {
  if (!Number.isFinite(value) || !Number.isFinite(target) || target <= 0) return 0
  if (value <= 0) return 0
  if (value >= target) return 100
  return Math.floor((value / target) * 100)
}

export function badgeProgressPercent(value: number, target: number): number {
  return clampPercent(value, target)
}

export function countUnlockedBadges(badges: readonly { unlocked: boolean }[]): number {
  let count = 0
  for (const badge of badges) {
    if (badge.unlocked) count += 1
  }
  return count
}

export function formatContractProgressPercent(progress: number, target: number): number {
  return clampPercent(progress, target)
}
