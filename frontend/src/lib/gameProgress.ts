/**
 * Reads Minecraft's own statistics and advancements for the player profile.
 * Values keep the game's units: ticks, centimetres and tenths of a health point.
 */
import { formatDuration, type GameProgress } from './api.ts'
import type { Locale } from './i18n.ts'
import { MINECRAFT_ITEM_NAMES } from './locales/minecraftNames.ts'
import { MINECRAFT_ADVANCEMENTS, MINECRAFT_MOB_NAMES, MINECRAFT_STAT_NAMES, type AdvancementInfo } from './locales/minecraftProgress.ts'
import { formatCount, formatDamage, formatDistance } from './statsFormat.ts'

export const ITEM_COLUMNS = ['mined', 'crafted', 'used', 'broken', 'picked_up', 'dropped'] as const
export type ItemColumn = (typeof ITEM_COLUMNS)[number]

const bare = (key: string) => key.replace(/^minecraft:/, '')

function readable(id: string): string {
  const words = id.replace(/^.*:/, '').replace(/[_/]/g, ' ')
  return words.charAt(0).toUpperCase() + words.slice(1)
}

export function formatGameStat(id: string, value: number, locale: Locale): string {
  if (id.endsWith('_one_cm')) return formatDistance(value, locale)
  if (id.startsWith('damage_')) return formatDamage(value * 5, locale)
  if (id === 'play_time' || id === 'sneak_time' || id === 'total_world_time' || id.startsWith('time_since_')) {
    return formatDuration(Math.floor(value / 20), locale)
  }
  return formatCount(value, locale)
}

/** Every line of the game's "General" tab, zeroes included, just like in the game. */
export function generalStats(progress: GameProgress, locale: Locale) {
  const values = progress.stats['minecraft:custom'] ?? {}
  return Object.entries(MINECRAFT_STAT_NAMES[locale])
    .map(([id, name]) => ({ id, name, value: formatGameStat(id, values[`minecraft:${id}`] ?? 0, locale) }))
    .sort((a, b) => a.name.localeCompare(b.name, locale))
}

export interface ItemStatRow {
  id: string
  name: string
  counts: Record<ItemColumn, number>
}

export function itemStats(progress: GameProgress, locale: Locale): ItemStatRow[] {
  const rows = new Map<string, ItemStatRow>()
  for (const column of ITEM_COLUMNS) {
    for (const [key, value] of Object.entries(progress.stats[`minecraft:${column}`] ?? {})) {
      let row = rows.get(key)
      if (!row) {
        row = {
          id: key,
          name: MINECRAFT_ITEM_NAMES[locale][bare(key)] ?? readable(key),
          counts: { mined: 0, crafted: 0, used: 0, broken: 0, picked_up: 0, dropped: 0 },
        }
        rows.set(key, row)
      }
      row.counts[column] = value
    }
  }
  return [...rows.values()]
}

export interface MobStatRow {
  id: string
  name: string
  killed: number
  killedBy: number
}

export function mobStats(progress: GameProgress, locale: Locale): MobStatRow[] {
  const killed = progress.stats['minecraft:killed'] ?? {}
  const killedBy = progress.stats['minecraft:killed_by'] ?? {}
  return [...new Set([...Object.keys(killed), ...Object.keys(killedBy)])].map((key) => ({
    id: key,
    name: MINECRAFT_MOB_NAMES[locale][bare(key)] ?? readable(key),
    killed: killed[key] ?? 0,
    killedBy: killedBy[key] ?? 0,
  }))
}

export interface AdvancementRow {
  info: AdvancementInfo
  done: boolean
  steps: number
  /** ISO time it was completed, or null. */
  at: string | null
}

/** The game writes "2026-12-25 14:44:24 +0000". */
export function advancementTime(at: string | null | undefined): string | null {
  const match = /^(\d{4}-\d{2}-\d{2}) (\d{2}:\d{2}:\d{2}) ([+-]\d{2})(\d{2})$/.exec(at ?? '')
  return match ? `${match[1]}T${match[2]}${match[3]}:${match[4]}` : null
}

export function advancementRows(progress: GameProgress): AdvancementRow[] {
  return MINECRAFT_ADVANCEMENTS.map((info) => {
    const own = progress.advancements[info.id]
    const done = own?.done === true
    return {
      info,
      done,
      steps: done ? info.steps : Math.min(own?.steps ?? 0, info.steps),
      at: done ? advancementTime(own?.at) : null,
    }
  })
}
