import type { InventoryItem, InventorySlot } from './api.ts'
import { localizedCustomItemName } from './customIcons.ts'
import { translate, type Locale } from './i18n.ts'
import { MINECRAFT_ENCHANTMENT_NAMES, MINECRAFT_ITEM_NAMES } from './locales/minecraftNames.ts'

/**
 * Strips Minecraft color codes (§0-§f, §k-§r) and clean up raw string brackets.
 */
export function cleanItemName(name: string): string {
  return name.replace(/§[0-9a-fk-or]/gi, '').replace(/^\[|\]$/g, '').trim()
}

/** The plain name a bubble talks about: custom server item localization, anvil rename, or official Mojang item name. */
export function itemName(slot: NonNullable<InventorySlot>, locale: Locale = 'en'): string {
  if (slot.display_name) {
    const custom = localizedCustomItemName(slot, locale)
    if (custom !== null) {
      return custom
    }
    return cleanItemName(slot.display_name)
  }
  const bareId = slot.key.replace(/^minecraft:/, '').toLowerCase()
  const official = MINECRAFT_ITEM_NAMES[locale]?.[bareId] ?? MINECRAFT_ITEM_NAMES.en?.[bareId]
  if (official) {
    return official
  }
  const bare = bareId.replace(/_/g, ' ')
  return bare.charAt(0).toUpperCase() + bare.slice(1)
}

function enchantmentNames(slot: NonNullable<InventorySlot>, locale: Locale = 'en'): string {
  return enchantmentList(slot, locale)
    .map((entry) => `${entry.name} ${entry.level}`)
    .join(', ')
}

/**
 * Remaining uses out of the item's maximum wear, or null when the item cannot wear.
 * The exact pair is what a player trading a tool actually needs; a percentage rounded
 * to a whole number hides too much.
 */
export function durabilityParts(slot: NonNullable<InventorySlot>): { remaining: number; max: number } | null {
  if (slot.damage === null || slot.max_damage === null || slot.max_damage <= 0) {
    return null
  }
  return {
    remaining: Math.max(0, slot.max_damage - Math.max(0, slot.damage)),
    max: slot.max_damage,
  }
}

/** The same pair as text, e.g. `1171/1561`. */
export function durabilityText(slot: NonNullable<InventorySlot>): string | null {
  const parts = durabilityParts(slot)
  return parts === null ? null : `${parts.remaining}/${parts.max}`
}

export function slotDescription(slot: NonNullable<InventorySlot>, locale: Locale = 'en'): string {
  const parts = [itemName(slot, locale)]
  if (slot.amount > 1) {
    parts.push(`× ${slot.amount}`)
  }
  const durability = durabilityText(slot)
  if (durability !== null) {
    parts.push(translate(locale, 'inv.slotDurability', { text: durability }))
  }
  const enchantments = enchantmentNames(slot, locale)
  if (enchantments !== '') {
    parts.push(enchantments)
  }
  return parts.join(' · ')
}

export type InventoryFilter = 'all' | 'gear' | 'enchanted' | 'damaged'

export interface InventoryTelemetry {
  occupiedSlots: number
  totalSlots: number
  totalItems: number
  equippedCount: number
  enchantedCount: number
  damagedCount: number
}

const GEAR_KEY_PATTERN =
  /(?:_sword|_pickaxe|_axe|_shovel|_hoe|_helmet|_chestplate|_leggings|_boots|bow|crossbow|trident|shield|elytra|fishing_rod|mace|shears|flint_and_steel)$/i

export function isGearSlot(slot: NonNullable<InventorySlot>): boolean {
  if (slot.max_damage !== null && slot.max_damage > 0) {
    return true
  }
  return GEAR_KEY_PATTERN.test(slot.key)
}

export function enchantmentList(slot: NonNullable<InventorySlot>, locale: Locale = 'en'): { name: string; level: number }[] {
  return Object.entries(slot.enchantments).map(([key, level]) => {
    const bareId = key.replace(/^minecraft:/, '').toLowerCase()
    const official = MINECRAFT_ENCHANTMENT_NAMES[locale]?.[bareId] ?? MINECRAFT_ENCHANTMENT_NAMES.en?.[bareId]
    if (official) {
      return { name: official, level }
    }
    const clean = bareId
      .split('_')
      .filter(Boolean)
      .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
      .join(' ')
    return { name: clean || key, level }
  })
}

export function summarizeInventorySlots(
  slots: readonly InventorySlot[] | null | undefined,
): InventoryTelemetry {
  if (!slots) {
    return {
      occupiedSlots: 0,
      totalSlots: 41,
      totalItems: 0,
      equippedCount: 0,
      enchantedCount: 0,
      damagedCount: 0,
    }
  }
  const totalSlots = slots.length > 0 ? slots.length : 41
  let occupiedSlots = 0
  let totalItems = 0
  let equippedCount = 0
  let enchantedCount = 0
  let damagedCount = 0

  for (let i = 0; i < slots.length; i++) {
    const slot = slots[i]
    if (!slot) continue
    occupiedSlots++
    totalItems += Math.max(1, slot.amount)
    if (i >= 36 && i <= 40) equippedCount++
    if (Object.keys(slot.enchantments).length > 0) enchantedCount++
    if (slot.damage !== null && slot.damage > 0 && durabilityParts(slot) !== null) {
      damagedCount++
    }
  }

  return {
    occupiedSlots,
    totalSlots,
    totalItems,
    equippedCount,
    enchantedCount,
    damagedCount,
  }
}

export function matchesInventoryFilter(
  slot: InventorySlot,
  filter: InventoryFilter,
  query: string,
  locale: Locale = 'en',
): boolean {
  if (!slot) return false

  if (filter === 'gear' && !isGearSlot(slot)) return false
  if (filter === 'enchanted' && Object.keys(slot.enchantments).length === 0) return false
  if (filter === 'damaged' && !(slot.damage !== null && slot.damage > 0 && durabilityParts(slot) !== null)) {
    return false
  }

  const trimmed = query.trim().toLowerCase()
  if (!trimmed) return true

  return (
    itemName(slot, locale).toLowerCase().includes(trimmed) ||
    slot.key.toLowerCase().includes(trimmed) ||
    slotDescription(slot, locale).toLowerCase().includes(trimmed) ||
    (locale !== 'en' &&
      (itemName(slot, 'en').toLowerCase().includes(trimmed) ||
        slotDescription(slot, 'en').toLowerCase().includes(trimmed)))
  )
}

export function isShulkerBoxKey(key: string): boolean {
  const bare = key.replace(/^minecraft:/, '').toLowerCase()
  return bare === 'shulker_box' || bare.endsWith('_shulker_box')
}

export function isBundleKey(key: string): boolean {
  const bare = key.replace(/^minecraft:/, '').toLowerCase()
  return bare === 'bundle' || bare.endsWith('_bundle')
}

export function isContainerSlot(slot: NonNullable<InventorySlot>): boolean {
  return isShulkerBoxKey(slot.key) || isBundleKey(slot.key) || (Array.isArray(slot.contents) && slot.contents.length > 0)
}

export function buildShulkerGrid(contents: readonly InventoryItem[] | undefined): InventorySlot[] {
  const grid: InventorySlot[] = new Array<InventorySlot>(27).fill(null)
  if (!contents || contents.length === 0) {
    return grid
  }
  const unplaced: InventoryItem[] = []
  for (const item of contents) {
    const idx = item.slot
    if (typeof idx === 'number' && Number.isInteger(idx) && idx >= 0 && idx < 27 && grid[idx] === null) {
      grid[idx] = item
    } else {
      unplaced.push(item)
    }
  }
  for (const item of unplaced) {
    const freeIdx = grid.findIndex((entry) => entry === null)
    if (freeIdx === -1) break
    grid[freeIdx] = item
  }
  return grid
}

export function summarizeContainerContents(
  contents: readonly InventoryItem[] | undefined,
): { stacks: number; totalItems: number } {
  if (!contents || contents.length === 0) {
    return { stacks: 0, totalItems: 0 }
  }
  let totalItems = 0
  for (const item of contents) {
    totalItems += Math.max(1, item.amount)
  }
  return { stacks: contents.length, totalItems }
}

