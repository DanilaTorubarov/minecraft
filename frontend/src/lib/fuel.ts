import type { InventorySlot } from './api.ts'
import type { Locale } from './i18n.ts'
import type { GameRules } from './rules.ts'

export interface FuelCrystalInfo {
  tier: number
  name: string
}

export const FUEL_CRYSTAL_TYPES: Record<number, FuelCrystalInfo> = {
  1: { tier: 1, name: 'Ember Shard' },
  2: { tier: 2, name: 'Cobalt Crystal' },
  3: { tier: 3, name: 'Crimson Core' },
  4: { tier: 4, name: 'Astral Void Crystal' },
}

export function detectFuelCrystal(slot: InventorySlot | null | undefined): FuelCrystalInfo | null {
  if (!slot) return null
  const display = slot.display_name ?? ''
  if (display.includes('Tier 1 Fuel') || display.includes('Ember Shard') || display.includes('Топливо 1 ур') || display.includes('Угольный осколок')) {
    return FUEL_CRYSTAL_TYPES[1]
  }
  if (display.includes('Tier 2 Fuel') || display.includes('Cobalt Crystal') || display.includes('Топливо 2 ур') || display.includes('Кобальтовый кристалл')) {
    return FUEL_CRYSTAL_TYPES[2]
  }
  if (display.includes('Tier 3 Fuel') || display.includes('Crimson Core') || display.includes('Топливо 3 ур') || display.includes('Багровое ядро')) {
    return FUEL_CRYSTAL_TYPES[3]
  }
  if (display.includes('Tier 4 Fuel') || display.includes('Astral Void Crystal') || display.includes('Топливо 4 ур') || display.includes('Астральный кристалл пустоты') || display.includes('Кристалл пустоты')) {
    return FUEL_CRYSTAL_TYPES[4]
  }
  return null
}

export function formatFuelTime(seconds: number, locale: Locale = 'en'): string {
  if (seconds <= 0) return locale === 'en' ? '00:00:00 (Depleted)' : '00:00:00 (Разряжено)'
  const h = Math.floor(seconds / 3600)
  const m = Math.floor((seconds % 3600) / 60)
  const s = seconds % 60
  const pad = (n: number) => String(n).padStart(2, '0')
  return locale === 'en'
    ? `${h}h ${pad(m)}m ${pad(s)}s`
    : `${h}ч ${pad(m)}м ${pad(s)}с`
}

export function radiusToSize(radius: number): number {
  return Math.max(16, radius * 2)
}

export function radiusToChunks(radius: number): number {
  return Math.max(1, Math.floor((radius * 2) / 16))
}

/** Whole crystals in a tank. Without the server's rules nothing can be taken out yet. */
export function crystalsAvailable(rules: GameRules | null, tierSeconds: number, tier: number): number {
  const perCrystal = rules?.fuel.crystal_seconds[tier - 1]
  if (!perCrystal || tierSeconds <= 0) return 0
  return Math.floor(tierSeconds / perCrystal)
}

/** Whole crystals a tank still takes, as the server counts them. One fits while it is not full. */
export function crystalsThatFit(rules: GameRules | null, tierSeconds: number, tier: number): number {
  const perCrystal = rules?.fuel.crystal_seconds[tier - 1]
  if (!rules || !perCrystal) return 1
  const room = rules.fuel.max_seconds - tierSeconds
  return room <= 0 ? 0 : Math.max(1, Math.floor(room / perCrystal))
}

/** How many crystals one press puts in: as many as possible unless told otherwise, 0 for nonsense. */
export function fillAmount(typed: string | undefined, most: number): number {
  if (typed === undefined) return most
  const wanted = Number(typed)
  return Number.isInteger(wanted) && wanted > 0 ? Math.min(wanted, most) : 0
}
