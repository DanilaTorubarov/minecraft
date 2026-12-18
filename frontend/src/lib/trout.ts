// Pure, asset-free helpers for the Trout ("Форель") Easter egg.
// No DOM/Vite assets — `node --test` loads this module directly.

export type TroutAchievementId =
  | 'clicks_1'
  | 'clicks_10'
  | 'clicks_100'
  | 'clicks_1000'
  | 'clicks_10000'
  | 'clicks_100000'
  | 'clicks_1000000'
  | 'clicks_10000000'
  | 'fast_combo'
  | 'golden_trout'

export type TroutAchievementIconKey =
  | 'splash'
  | 'ripple'
  | 'bubble'
  | 'wave'
  | 'trident'
  | 'diamond'
  | 'crown'
  | 'abyss'
  | 'combo'
  | 'golden'

export type TroutAchievementMeta = {
  id: TroutAchievementId
  icon: TroutAchievementIconKey
  threshold?: number
}

export const TROUT_CLICK_MILESTONES: readonly number[] = [
  1,
  10,
  100,
  1_000,
  10_000,
  100_000,
  1_000_000,
  10_000_000,
]

export const TROUT_ACHIEVEMENTS: readonly TroutAchievementMeta[] = [
  { id: 'clicks_1', icon: 'splash', threshold: 1 },
  { id: 'clicks_10', icon: 'ripple', threshold: 10 },
  { id: 'clicks_100', icon: 'bubble', threshold: 100 },
  { id: 'clicks_1000', icon: 'wave', threshold: 1_000 },
  { id: 'clicks_10000', icon: 'trident', threshold: 10_000 },
  { id: 'clicks_100000', icon: 'diamond', threshold: 100_000 },
  { id: 'clicks_1000000', icon: 'crown', threshold: 1_000_000 },
  { id: 'clicks_10000000', icon: 'abyss', threshold: 10_000_000 },
  { id: 'fast_combo', icon: 'combo' },
  { id: 'golden_trout', icon: 'golden' },
]

export function evaluateTroutAchievements(
  clicks: number,
  goldenHits: number,
  fastCombo: boolean,
  existing: readonly string[],
): { achievements: string[]; newlyUnlocked: string[] } {
  const merged = [...existing]
  const newlyUnlocked: string[] = []
  const unlock = (id: TroutAchievementId) => {
    if (!merged.includes(id)) {
      merged.push(id)
      newlyUnlocked.push(id)
    }
  }
  for (const item of TROUT_ACHIEVEMENTS) {
    if (item.threshold !== undefined && clicks >= item.threshold) {
      unlock(item.id)
    }
  }
  if (fastCombo) unlock('fast_combo')
  if (goldenHits > 0) unlock('golden_trout')
  return { achievements: merged, newlyUnlocked }
}

/**
 * Returns true if at least `threshold` clicks occurred within `windowMs` up to `now`.
 */
export function isFastCombo(
  recentTimestamps: readonly number[],
  now: number,
  windowMs = 3000,
  threshold = 15,
): boolean {
  let count = 0
  const cutoff = now - windowMs
  for (const ts of recentTimestamps) {
    if (ts >= cutoff && ts <= now) count += 1
  }
  return count >= threshold
}

export function nextClickMilestone(clicks: number): number | null {
  for (const milestone of TROUT_CLICK_MILESTONES) {
    if (clicks < milestone) return milestone
  }
  return null
}

/** Secret trigger helper: records a click timestamp and returns true when threshold is reached within windowMs. */
export function advanceSecretTrigger(
  timestamps: readonly number[],
  now: number,
  threshold = 5,
  windowMs = 2500,
): { nextTimestamps: number[]; triggered: boolean } {
  const recent = timestamps.filter((ts) => now - ts <= windowMs)
  recent.push(now)
  if (recent.length >= threshold) {
    return { nextTimestamps: [], triggered: true }
  }
  return { nextTimestamps: recent, triggered: false }
}
