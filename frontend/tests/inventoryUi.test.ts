import { describe, it } from 'node:test'
import assert from 'node:assert/strict'
import {
  buildShulkerGrid,
  enchantmentList,
  isBundleKey,
  isContainerSlot,
  isGearSlot,
  isShulkerBoxKey,
  itemName,
  matchesInventoryFilter,
  slotDescription,
  summarizeContainerContents,
  summarizeInventorySlots,
} from '../src/lib/inventory.ts'
import type { InventorySlot } from '../src/lib/api.ts'

function makeItem(overrides: Partial<NonNullable<InventorySlot>> = {}): NonNullable<InventorySlot> {
  return {
    key: 'minecraft:diamond_pickaxe',
    amount: 1,
    damage: 14,
    max_damage: 1561,
    display_name: null,
    enchantments: {},
    icon: null,
    ...overrides,
  }
}

describe('inventory aero UI helpers', () => {
  it('returns zeroed telemetry when no snapshot has been reported yet', () => {
    const empty = summarizeInventorySlots(null)
    assert.equal(empty.occupiedSlots, 0)
    assert.equal(empty.totalSlots, 41)
    assert.equal(empty.totalItems, 0)
    assert.equal(empty.equippedCount, 0)
  })

  it('computes occupied slots, equipment, enchantments, and wear across 41 slots', () => {
    const slots: InventorySlot[] = new Array<InventorySlot>(41).fill(null)
    slots[0] = makeItem({
      key: 'minecraft:iron_pickaxe',
      damage: 214,
      max_damage: 250,
      enchantments: { 'minecraft:efficiency': 3 },
    })
    slots[9] = makeItem({
      key: 'minecraft:cooked_beef',
      amount: 32,
      damage: null,
      max_damage: null,
    })
    slots[39] = makeItem({
      key: 'minecraft:diamond_helmet',
      damage: 0,
      max_damage: 363,
      enchantments: { 'minecraft:protection': 4, 'minecraft:unbreaking': 3 },
    })

    const summary = summarizeInventorySlots(slots)
    assert.equal(summary.occupiedSlots, 3)
    assert.equal(summary.totalSlots, 41)
    assert.equal(summary.totalItems, 34)
    assert.equal(summary.equippedCount, 1)
    assert.equal(summary.enchantedCount, 2)
    assert.equal(summary.damagedCount, 1)
  })

  it('filters slots accurately by category and search query', () => {
    const sword = makeItem({
      key: 'minecraft:netherite_sword',
      damage: 0,
      max_damage: 2031,
      enchantments: { 'minecraft:sharpness': 5 },
    })
    const bread = makeItem({
      key: 'minecraft:bread',
      amount: 16,
      damage: null,
      max_damage: null,
    })
    const wornAxe = makeItem({
      key: 'minecraft:stone_axe',
      damage: 50,
      max_damage: 131,
    })

    assert.equal(isGearSlot(sword), true)
    assert.equal(isGearSlot(bread), false)
    assert.equal(matchesInventoryFilter(null, 'all', ''), false)
    assert.equal(matchesInventoryFilter(sword, 'enchanted', 'sharpness'), true)
    assert.equal(matchesInventoryFilter(sword, 'damaged', ''), false)
    assert.equal(matchesInventoryFilter(wornAxe, 'damaged', 'axe'), true)
    assert.equal(matchesInventoryFilter(bread, 'gear', ''), false)
    assert.equal(matchesInventoryFilter(bread, 'all', 'Bread'), true)
  })

  it('formats enchantment list with title-cased names', () => {
    const item = makeItem({
      enchantments: { 'minecraft:fortune': 3, 'minecraft:silk_touch': 1 },
    })
    assert.deepEqual(enchantmentList(item), [
      { name: 'Fortune', level: 3 },
      { name: 'Silk Touch', level: 1 },
    ])
    assert.deepEqual(enchantmentList(item, 'ru'), [
      { name: 'Удача', level: 3 },
      { name: 'Шёлковое касание', level: 1 },
    ])
  })

  it('resolves official Mojang Russian item names, preserves anvil renames, and supports RU search', () => {
    const diamondPick = makeItem({
      key: 'minecraft:diamond_pickaxe',
      damage: 10,
      max_damage: 1561,
      display_name: null,
      enchantments: { 'minecraft:efficiency': 5 },
    })
    assert.equal(itemName(diamondPick, 'en'), 'Diamond Pickaxe')
    assert.equal(itemName(diamondPick, 'ru'), 'Алмазная кирка')
    assert.ok(slotDescription(diamondPick, 'ru').includes('Алмазная кирка'))
    assert.ok(slotDescription(diamondPick, 'ru').includes('Эффективность 5'))
    assert.equal(matchesInventoryFilter(diamondPick, 'all', 'алмазная', 'ru'), true)
    assert.equal(matchesInventoryFilter(diamondPick, 'all', 'diamond', 'ru'), true)

    const anvilRenamed = makeItem({
      key: 'minecraft:diamond_sword',
      display_name: '§bКлинок судьбы',
      enchantments: { 'minecraft:sharpness': 5 },
    })
    assert.equal(itemName(anvilRenamed, 'ru'), 'Клинок судьбы')
    assert.equal(itemName(anvilRenamed, 'en'), 'Клинок судьбы')
  })

  it('identifies shulker boxes and bundles and maps 27-slot shulker grids cleanly', () => {
    assert.equal(isShulkerBoxKey('minecraft:blue_shulker_box'), true)
    assert.equal(isShulkerBoxKey('minecraft:shulker_box'), true)
    assert.equal(isShulkerBoxKey('minecraft:yellow_bundle'), false)
    assert.equal(isBundleKey('minecraft:yellow_bundle'), true)
    assert.equal(isBundleKey('minecraft:bundle'), true)
    assert.equal(isContainerSlot(makeItem({ key: 'minecraft:blue_shulker_box' })), true)
    assert.equal(isContainerSlot(makeItem({ key: 'minecraft:yellow_bundle' })), true)
    assert.equal(isContainerSlot(makeItem({ key: 'minecraft:diamond' })), false)

    const book = makeItem({
      key: 'minecraft:enchanted_book',
      damage: null,
      max_damage: null,
      enchantments: { 'minecraft:mending': 1 },
      slot: 5,
    })
    const pearl = makeItem({
      key: 'minecraft:ender_pearl',
      amount: 16,
      damage: null,
      max_damage: null,
    })
    const grid = buildShulkerGrid([book, pearl])
    assert.equal(grid.length, 27)
    assert.equal(grid[5]?.key, 'minecraft:enchanted_book')
    assert.equal(grid[0]?.key, 'minecraft:ender_pearl')

    assert.deepEqual(summarizeContainerContents([book, pearl]), { stacks: 2, totalItems: 17 })
    assert.deepEqual(summarizeContainerContents([]), { stacks: 0, totalItems: 0 })
  })
})
