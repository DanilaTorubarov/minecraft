import type { InventorySlot } from './api'
import { getCustomItemKind, getFuelTierKind, type CustomItemKind } from './customIcons'
import lodestoneSide from '../assets/items/lodestone_side.png'
import rawCopper from '../assets/items/raw_copper.png'
import prismarineCrystals from '../assets/items/prismarine_crystals.png'
import redstone from '../assets/items/redstone.png'
import echoShard from '../assets/items/echo_shard.png'
import tnt from '../assets/items/tnt.png'
import cryingObsidian from '../assets/items/crying_obsidian.png'

const TEXTURES_BY_KIND: Record<CustomItemKind, string> = {
  protection_core: lodestoneSide,
  fuel_1: rawCopper,
  fuel_2: prismarineCrystals,
  fuel_3: redstone,
  fuel_4: echoShard,
  raid_tnt: tnt,
  breach_charge: cryingObsidian,
}

export const PROTECTION_CORE_ICON = lodestoneSide

/**
 * Resolves official Minecraft client texture artwork for custom realm items.
 * Returns null if the item is a standard vanilla item.
 */
export function getCustomItemIcon(slot: InventorySlot | null | undefined): string | null {
  const kind = getCustomItemKind(slot)
  return kind ? TEXTURES_BY_KIND[kind] : null
}

/**
 * Returns the official Minecraft client texture for a given fuel tier (1..=4).
 */
export function getFuelTierIcon(tier: number): string {
  return TEXTURES_BY_KIND[getFuelTierKind(tier)]
}
