/**
 * Display formatting and the metric catalog for the statistics window.
 * Pure and asset-free, so `node --test` can load it like the other `lib/`
 * modules. The server decides what was measured; this only decides how it
 * reads.
 */
import { formatDuration } from './api.ts'
import { formatNumber, getAppLocale, plural, type Locale } from './i18n.ts'

/** Every counter the panel receives from the game server. */
export type StatMetricKey =
  | 'play_seconds'
  | 'blocks_placed'
  | 'blocks_broken'
  | 'mobs_killed'
  | 'deaths'
  | 'distance_cm'
  | 'items_crafted'
  | 'fish_caught'
  | 'damage_dealt'
  | 'damage_taken'
  | 'logins'
  | 'items_picked_up'
  | 'items_enchanted'
  | 'tools_broken'
  | 'animals_bred'
  | 'times_slept'
  | 'advancements'
  | 'ores_mined'
  | 'logs_chopped'
  | 'foraged_items'
  | 'crops_harvested'
  | 'crops_planted'
  | 'sheep_sheared'
  | 'honey_collected'
  | 'composter_used'
  | 'fishing_treasures'
  | 'fishing_junk'
  | 'jumps'
  | 'food_eaten'
  | 'items_smelted'
  | 'villager_trades'
  | 'raids_won'

/** The counters alone; both a summary and a per-account stats object fit it. */
export type StatCounters = Record<StatMetricKey, number>

/** Blocks walked, in hundredths of a block. One block is roughly one metre. */
export function formatDistance(distanceCm: number, locale: Locale = getAppLocale()): string {
  const blocks = distanceCm / 100
  if (blocks < 1000) {
    const val = formatNumber(locale, blocks, { maximumFractionDigits: 1 })
    const unit = locale === 'en'
      ? 'blocks'
      : plural(locale, blocks, { one: 'блок', few: 'блока', many: 'блоков', other: 'блоков' })
    return `${val} ${unit}`
  }
  const kilometres = blocks / 1000
  const val = formatNumber(locale, kilometres, { maximumFractionDigits: 2 })
  const unit = locale === 'en' ? 'km' : 'км'
  return `${val} ${unit}`
}

/** Damage dealt or taken, in hundredths of a heart. */
export function formatDamage(centiHearts: number, locale: Locale = getAppLocale()): string {
  const hearts = centiHearts / 100
  const value = formatNumber(locale, hearts, { maximumFractionDigits: 1 })
  const unit = locale === 'en'
    ? (hearts === 1 ? 'heart' : 'hearts')
    : plural(locale, hearts, { one: 'сердце', few: 'сердца', many: 'сердец', other: 'сердец' })
  return `${value} ${unit}`
}

export function formatCount(value: number, locale: Locale = getAppLocale()): string {
  return formatNumber(locale, value)
}

export type StatMetric = {
  key: StatMetricKey
  label: string
  format: (value: number, locale?: Locale) => string
}

export type StatGroupId = 'play_travel' | 'building' | 'gathering' | 'farming' | 'fishing' | 'combat' | 'the_wild'

export type StatGroup = {
  id: StatGroupId
  title: string
  metrics: StatMetric[]
}

const count = formatCount

/**
 * The catalog the window renders, in display order. Every metric comes from a
 * counter the game server reported; nothing here is an estimate.
 */
export const STAT_GROUPS: StatGroup[] = [
  {
    id: 'play_travel',
    title: 'Play & travel',
    metrics: [
      { key: 'play_seconds', label: 'Play time', format: formatDuration },
      { key: 'distance_cm', label: 'Distance traveled', format: formatDistance },
      { key: 'jumps', label: 'Jumps', format: count },
      { key: 'logins', label: 'Logins', format: count },
    ],
  },
  {
    id: 'building',
    title: 'Building',
    metrics: [
      { key: 'blocks_placed', label: 'Blocks placed', format: count },
      { key: 'blocks_broken', label: 'Blocks broken', format: count },
      { key: 'items_crafted', label: 'Items crafted', format: count },
      { key: 'items_smelted', label: 'Items smelted', format: count },
      { key: 'items_picked_up', label: 'Items picked up', format: count },
    ],
  },
  {
    id: 'gathering',
    title: 'Gathering',
    metrics: [
      { key: 'ores_mined', label: 'Ores mined', format: count },
      { key: 'logs_chopped', label: 'Logs chopped', format: count },
      { key: 'foraged_items', label: 'Plants & fungi foraged', format: count },
    ],
  },
  {
    id: 'farming',
    title: 'Farming',
    metrics: [
      { key: 'crops_harvested', label: 'Crops harvested', format: count },
      { key: 'crops_planted', label: 'Crops & saplings planted', format: count },
      { key: 'animals_bred', label: 'Animals bred', format: count },
      { key: 'sheep_sheared', label: 'Sheep sheared', format: count },
      { key: 'honey_collected', label: 'Honey collected', format: count },
      { key: 'composter_used', label: 'Composter uses', format: count },
    ],
  },
  {
    id: 'fishing',
    title: 'Fishing',
    metrics: [
      { key: 'fish_caught', label: 'Fish caught', format: count },
      { key: 'fishing_treasures', label: 'Fishing treasures', format: count },
      { key: 'fishing_junk', label: 'Fishing junk', format: count },
    ],
  },
  {
    id: 'combat',
    title: 'Combat',
    metrics: [
      { key: 'mobs_killed', label: 'Mobs killed', format: count },
      { key: 'deaths', label: 'Deaths', format: count },
      { key: 'damage_dealt', label: 'Damage dealt', format: formatDamage },
      { key: 'damage_taken', label: 'Damage taken', format: formatDamage },
      { key: 'raids_won', label: 'Raids won', format: count },
    ],
  },
  {
    id: 'the_wild',
    title: 'The wild',
    metrics: [
      { key: 'food_eaten', label: 'Food eaten', format: count },
      { key: 'villager_trades', label: 'Villager trades', format: count },
      { key: 'items_enchanted', label: 'Items enchanted', format: count },
      { key: 'tools_broken', label: 'Tools broken', format: count },
      { key: 'times_slept', label: 'Times slept', format: count },
      { key: 'advancements', label: 'Advancements', format: count },
    ],
  },
]

/** Every metric key exactly once, so a test can check nothing is missed. */
export const STAT_METRIC_KEYS: StatMetricKey[] = STAT_GROUPS
  .flatMap((group) => group.metrics)
  .map((metric) => metric.key)

/**
 * Picks just the catalog's counters out of a full stats object, so the summary
 * and one account's stats render through the same cards. Missing or malformed
 * values read as zero — the panel never invents a number.
 */
export function countersOf(
  stats: { [key in StatMetricKey]?: number }
): StatCounters {
  const counters: Record<string, number> = {}
  for (const key of STAT_METRIC_KEYS) {
    const value = Number(stats[key])
    counters[key] = Number.isFinite(value) ? Math.max(0, Math.trunc(value)) : 0
  }
  return counters as StatCounters
}
