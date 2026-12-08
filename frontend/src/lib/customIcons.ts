import type { InventorySlot } from './api'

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
    (slot.key === 'minecraft:lodestone' && (name.includes('core') || name.includes('private'))) ||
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
  if (name.includes('tier 1 fuel') || name.includes('ember shard')) {
    return 'fuel_1'
  }
  if (name.includes('tier 2 fuel') || name.includes('cobalt crystal')) {
    return 'fuel_2'
  }
  if (name.includes('tier 3 fuel') || name.includes('crimson core')) {
    return 'fuel_3'
  }
  if (name.includes('tier 4 fuel') || name.includes('astral void crystal')) {
    return 'fuel_4'
  }
  if (name.includes('raid tnt') || (slot.key === 'minecraft:tnt' && name.includes('raid'))) {
    return 'raid_tnt'
  }
  if (name.includes('breach charge') || (slot.key === 'minecraft:tnt' && name.includes('breach'))) {
    return 'breach_charge'
  }
  if (slot.key === 'minecraft:tnt') {
    return 'raid_tnt'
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
