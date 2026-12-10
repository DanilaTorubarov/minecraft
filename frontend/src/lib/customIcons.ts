import type { InventorySlot } from './api.ts'
import type { Locale } from './locales/types.ts'

/**
 * Semantic classification for custom realm items whose artwork is backed by
 * official Mojang Minecraft client textures in `customIconSources.ts`.
 * Kept asset-free so Node's built-in test runner can import it directly.
 */
export type CustomItemKind =
  | 'protection_core'
  | 'fuel_1'
  | 'fuel_2'
  | 'fuel_3'
  | 'fuel_4'
  | 'raid_tnt'
  | 'breach_charge'

/**
 * Checks if a slot holds a Protection Core.
 */
export function isProtectionCoreItem(slot: InventorySlot | null | undefined): boolean {
  if (!slot) return false
  const name = (slot.display_name ?? '').toLowerCase()
  return (
    name.includes('protection core') ||
    name.includes('ядро привата') ||
    (slot.key === 'minecraft:lodestone' &&
      (name.includes('core') || name.includes('private') || name.includes('ядро') || name.includes('приват'))) ||
    slot.key === 'minecraft:lodestone'
  )
}

/**
 * Resolves the semantic custom item kind for custom realm items.
 * Returns null if the item is a standard vanilla item.
 */
export function getCustomItemKind(slot: InventorySlot | null | undefined): CustomItemKind | null {
  if (!slot) return null
  if (isProtectionCoreItem(slot)) {
    return 'protection_core'
  }
  const name = (slot.display_name ?? '').toLowerCase()
  if (name.includes('tier 1 fuel') || name.includes('ember shard') || name.includes('топливо 1') || name.includes('угольный осколок')) {
    return 'fuel_1'
  }
  if (name.includes('tier 2 fuel') || name.includes('cobalt crystal') || name.includes('топливо 2') || name.includes('кобальтовый кристалл')) {
    return 'fuel_2'
  }
  if (name.includes('tier 3 fuel') || name.includes('crimson core') || name.includes('топливо 3') || name.includes('багровое ядро')) {
    return 'fuel_3'
  }
  if (name.includes('tier 4 fuel') || name.includes('astral void crystal') || name.includes('топливо 4') || name.includes('астральный кристалл пустоты')) {
    return 'fuel_4'
  }
  if (name.includes('raid tnt') || name.includes('рейдовый динамит') || (slot.key === 'minecraft:tnt' && (name.includes('raid') || name.includes('рейд')))) {
    return 'raid_tnt'
  }
  if (name.includes('breach charge') || name.includes('пробивной заряд') || (slot.key === 'minecraft:tnt' && (name.includes('breach') || name.includes('пробив')))) {
    return 'breach_charge'
  }
  if (slot.key === 'minecraft:tnt') {
    return 'raid_tnt'
  }
  return null
}

/**
 * Translates known custom server item display names (Protection Core, fuel crystals,
 * breach charges, Raid TNT, and Prospector Pickaxes 1–4) into the requested viewer locale.
 * Arbitrary player anvil renames return null so callers preserve them verbatim.
 */
export function localizedCustomItemName(
  slot: InventorySlot | null | undefined,
  locale: Locale = 'en',
): string | null {
  if (!slot || !slot.display_name) return null
  const name = slot.display_name.replace(/§[0-9a-fk-or]/gi, '').replace(/^\[|\]$/g, '').trim().toLowerCase()
  if (!name) return null

  if (name.includes('protection core') || name.includes('ядро привата')) {
    return locale === 'ru' ? 'Ядро привата' : 'Protection Core'
  }
  if (name.includes('tier 1 fuel') || name.includes('ember shard') || name.includes('топливо 1') || name.includes('угольный осколок')) {
    return locale === 'ru' ? 'Топливо 1 ур.: Угольный осколок' : 'Tier 1 Fuel: Ember Shard'
  }
  if (name.includes('tier 2 fuel') || name.includes('cobalt crystal') || name.includes('топливо 2') || name.includes('кобальтовый кристалл')) {
    return locale === 'ru' ? 'Топливо 2 ур.: Кобальтовый кристалл' : 'Tier 2 Fuel: Cobalt Crystal'
  }
  if (name.includes('tier 3 fuel') || name.includes('crimson core') || name.includes('топливо 3') || name.includes('багровое ядро')) {
    return locale === 'ru' ? 'Топливо 3 ур.: Багровое ядро' : 'Tier 3 Fuel: Crimson Core'
  }
  if (name.includes('tier 4 fuel') || name.includes('astral void crystal') || name.includes('топливо 4') || name.includes('астральный кристалл пустоты')) {
    return locale === 'ru' ? 'Топливо 4 ур.: Астральный кристалл пустоты' : 'Tier 4 Fuel: Astral Void Crystal'
  }
  if (name.includes('breach charge') || name.includes('пробивной заряд')) {
    return locale === 'ru' ? 'Пробивной заряд' : 'Breach Charge'
  }
  if (name.includes('raid tnt') || name.includes('рейдовый динамит')) {
    return locale === 'ru' ? 'Рейдовый динамит' : 'Raid TNT'
  }
  if (name.includes('apprentice prospector pickaxe') || (name.includes('кирка старателя') && name.includes('1'))) {
    return locale === 'ru' ? 'Кирка старателя 1 ур.' : 'Apprentice Prospector Pickaxe'
  }
  if (name.includes('surveyor prospector pickaxe') || (name.includes('кирка старателя') && name.includes('2'))) {
    return locale === 'ru' ? 'Кирка старателя 2 ур.' : 'Surveyor Prospector Pickaxe'
  }
  if (name.includes('excavator prospector pickaxe') || (name.includes('кирка старателя') && name.includes('3'))) {
    return locale === 'ru' ? 'Кирка старателя 3 ур.' : 'Excavator Prospector Pickaxe'
  }
  if (name.includes('master core drill') || name.includes('бур ядра') || (name.includes('кирка старателя') && name.includes('4'))) {
    return locale === 'ru' ? 'Кирка старателя 4 ур.' : 'Master Core Drill'
  }
  if (name === 'prospector pickaxe' || name === 'кирка старателя') {
    return locale === 'ru' ? 'Кирка старателя' : 'Prospector Pickaxe'
  }
  return null
}

/**
 * Returns the semantic custom fuel kind for a given fuel tier (1..=4).
 */
export function getFuelTierKind(tier: number): CustomItemKind {
  switch (tier) {
    case 1: return 'fuel_1'
    case 2: return 'fuel_2'
    case 3: return 'fuel_3'
    case 4: return 'fuel_4'
    default: return 'fuel_1'
  }
}
