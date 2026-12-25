import { formatNumber, type Locale } from './i18n.ts'

/**
 * Prices and rules, as the server applies them (`game_rules` in src/economy.rs). The website
 * keeps no copy: until the answer arrives a text shows UNKNOWN instead of a guess.
 */
export type GameRules = {
  service_reserve: number
  max_linked_accounts: number
  private: { prices: number[]; reserves: number[]; travel_price: number }
  fuel: {
    max_seconds: number
    /** [tier - 1] */
    crystal_seconds: number[]
    /** [linked cores - 1][tier - 1], in blocks from the core */
    radius_on_map: number[][]
    radius_off_map: number[][]
  }
  pickaxe: { prices: number[]; reserves: number[] }
  raid: { breach_price: number; tnt_price: number }
  mine: { duration_seconds: number; cooldown_seconds: number }
  repair: { iron: number; gold: number; diamond: number; netherite: number; units_per_day: number }
  minigames: { min_bet: number; max_bet: number; mines: number[] }
}

export const UNKNOWN = '…'

function chunks(radius: number | undefined): string {
  if (radius === undefined) return UNKNOWN
  const side = Math.max(1, Math.floor((radius * 2) / 16))
  return `${side}×${side}`
}

/** The zone of a cluster of `cores` linked cores burning a crystal of `tier`, on the map. */
export function zoneChunks(rules: GameRules | null, cores: number, tier: number): string {
  const rows = rules?.fuel.radius_on_map
  return chunks(rows?.[Math.max(1, Math.min(rows.length, cores)) - 1]?.[tier - 1])
}

export function zoneBlocks(rules: GameRules | null, cores: number, tier: number): string {
  const radius = rules?.fuel.radius_on_map[cores - 1]?.[tier - 1]
  return radius === undefined ? UNKNOWN : `${radius * 2}×${radius * 2}`
}

export function crystalHours(rules: GameRules | null, tier: number): number | string {
  const seconds = rules?.fuel.crystal_seconds[tier - 1]
  return seconds === undefined ? UNKNOWN : seconds / 3600
}

/** What a full tank of one crystal level means; null until the server answered. */
export function fullTank(rules: GameRules | null, tier: number): { crystals: number; days: number } | null {
  const seconds = rules?.fuel.crystal_seconds[tier - 1]
  if (!rules || !seconds) return null
  return { crystals: Math.ceil(rules.fuel.max_seconds / seconds), days: rules.fuel.max_seconds / 86_400 }
}

/** Every number a text may name, ready for `t(key, vars)`. */
export function ruleVars(rules: GameRules | null, locale: Locale): Record<string, string | number> {
  const n = (value: number | undefined) => (value === undefined ? UNKNOWN : formatNumber(locale, value))
  const hours = (seconds: number | undefined) => n(seconds === undefined ? undefined : seconds / 3600)
  return {
    core1: n(rules?.private.prices[0]),
    core2: n(rules?.private.prices[1]),
    core3: n(rules?.private.prices[2]),
    cores: n(rules?.private.prices.length),
    travel: n(rules?.private.travel_price),
    reserve: n(rules?.service_reserve),
    accounts: n(rules?.max_linked_accounts),
    pick1: n(rules?.pickaxe.prices[0]),
    picks: rules ? rules.pickaxe.prices.map(n).join(' / ') : UNKNOWN,
    breach: n(rules?.raid.breach_price),
    tnt: n(rules?.raid.tnt_price),
    mineMinutes: n(rules ? rules.mine.duration_seconds / 60 : undefined),
    mineCooldown: hours(rules?.mine.cooldown_seconds),
    fuelMax: hours(rules?.fuel.max_seconds),
    fuelHours: rules ? rules.fuel.crystal_seconds.map(hours).join('/') : UNKNOWN,
    repairIron: n(rules?.repair.iron),
    repairGold: n(rules?.repair.gold),
    repairDiamond: n(rules?.repair.diamond),
    repairNetherite: n(rules?.repair.netherite),
    repairUnits: n(rules?.repair.units_per_day),
    minBet: n(rules?.minigames.min_bet),
    maxBet: n(rules?.minigames.max_bet),
    zoneMin: zoneChunks(rules, 1, 1),
    zoneMax: zoneChunks(rules, 3, 4),
    zoneMinBlocks: zoneBlocks(rules, 1, 1),
    zoneMaxBlocks: zoneBlocks(rules, 3, 4),
    offMin: chunks(rules?.fuel.radius_off_map[0]?.[0]),
    offOne: chunks(rules?.fuel.radius_off_map[0]?.[3]),
    offMax: chunks(rules?.fuel.radius_off_map[2]?.[3]),
  }
}
