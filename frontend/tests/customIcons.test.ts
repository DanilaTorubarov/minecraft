import { describe, it } from 'node:test'
import assert from 'node:assert/strict'
import {
  isProtectionCoreItem,
  getCustomItemKind,
  getFuelTierKind,
  localizedCustomItemName,
} from '../src/lib/customIcons.ts'
import type { InventorySlot } from '../src/lib/api.ts'

describe('custom item and fuel crystal icons', () => {
  it('identifies protection core item by display_name or key', () => {
    const coreSlot: InventorySlot = {
      key: 'minecraft:lodestone',
      amount: 1,
      damage: null,
      max_damage: null,
      display_name: '§6§l[Protection Core]',
      enchantments: {},
      icon: null,
      fingerprint: 'core-1',
    }
    assert.equal(isProtectionCoreItem(coreSlot), true)
    assert.equal(getCustomItemKind(coreSlot), 'protection_core')

    const vanillaLodestone: InventorySlot = {
      key: 'minecraft:lodestone',
      amount: 1,
      damage: null,
      max_damage: null,
      display_name: null,
      enchantments: {},
      icon: null,
      fingerprint: null,
    }
    assert.equal(isProtectionCoreItem(vanillaLodestone), true)
    assert.equal(getCustomItemKind(vanillaLodestone), 'protection_core')
  })

  it('resolves dedicated crystal kinds for all 4 fuel tiers', () => {
    const tier1: InventorySlot = {
      key: 'minecraft:raw_copper',
      amount: 5,
      damage: null,
      max_damage: null,
      display_name: '§6[Tier 1 Fuel: Ember Shard]',
      enchantments: {},
      icon: null,
      fingerprint: 'fuel-1',
    }
    assert.equal(getCustomItemKind(tier1), 'fuel_1')
    assert.equal(getFuelTierKind(1), 'fuel_1')

    const tier2: InventorySlot = {
      key: 'minecraft:prismarine_crystals',
      amount: 2,
      damage: null,
      max_damage: null,
      display_name: '§b[Tier 2 Fuel: Cobalt Crystal]',
      enchantments: {},
      icon: null,
      fingerprint: 'fuel-2',
    }
    assert.equal(getCustomItemKind(tier2), 'fuel_2')
    assert.equal(getFuelTierKind(2), 'fuel_2')

    const tier3: InventorySlot = {
      key: 'minecraft:redstone',
      amount: 10,
      damage: null,
      max_damage: null,
      display_name: '§c[Tier 3 Fuel: Crimson Core]',
      enchantments: {},
      icon: null,
      fingerprint: 'fuel-3',
    }
    assert.equal(getCustomItemKind(tier3), 'fuel_3')
    assert.equal(getFuelTierKind(3), 'fuel_3')

    const tier4: InventorySlot = {
      key: 'minecraft:echo_shard',
      amount: 1,
      damage: null,
      max_damage: null,
      display_name: '§d[Tier 4 Fuel: Astral Void Crystal]',
      enchantments: {},
      icon: null,
      fingerprint: 'fuel-4',
    }
    assert.equal(getCustomItemKind(tier4), 'fuel_4')
    assert.equal(getFuelTierKind(4), 'fuel_4')
  })

  it('returns null custom kind for vanilla items', () => {
    const vanillaDiamond: InventorySlot = {
      key: 'minecraft:diamond_sword',
      amount: 1,
      damage: 10,
      max_damage: 1561,
      display_name: null,
      enchantments: {},
      icon: 'data:image/png;base64,...',
      fingerprint: 'sword-1',
    }
    assert.equal(isProtectionCoreItem(vanillaDiamond), false)
    assert.equal(getCustomItemKind(vanillaDiamond), null)
  })

  it('resolves distinct custom kinds for Raid TNT and Breach Charges', () => {
    const raidTnt: InventorySlot = {
      key: 'minecraft:tnt',
      amount: 10,
      damage: null,
      max_damage: null,
      display_name: '[§c§lRaid TNT]',
      enchantments: {},
      icon: null,
      fingerprint: 'tnt-1',
    }
    assert.equal(getCustomItemKind(raidTnt), 'raid_tnt')

    const breachCharge: InventorySlot = {
      key: 'minecraft:tnt',
      amount: 1,
      damage: null,
      max_damage: null,
      display_name: '[§c§lBreach Charge]',
      enchantments: {},
      icon: null,
      fingerprint: 'charge-1',
    }
    assert.equal(getCustomItemKind(breachCharge), 'breach_charge')
  })

  it('recognizes Russian custom item names and translates custom display names by locale', () => {
    const ruCore: InventorySlot = {
      key: 'minecraft:lodestone',
      amount: 1,
      damage: null,
      max_damage: null,
      display_name: '§6§l[Ядро привата]',
      enchantments: {},
      icon: null,
      fingerprint: 'ru-core',
    }
    assert.equal(isProtectionCoreItem(ruCore), true)
    assert.equal(getCustomItemKind(ruCore), 'protection_core')
    assert.equal(localizedCustomItemName(ruCore, 'ru'), 'Ядро привата')
    assert.equal(localizedCustomItemName(ruCore, 'en'), 'Protection Core')

    const enFuel: InventorySlot = {
      key: 'minecraft:echo_shard',
      amount: 1,
      damage: null,
      max_damage: null,
      display_name: '§d[Tier 4 Fuel: Astral Void Crystal]',
      enchantments: {},
      icon: null,
      fingerprint: 'fuel-ru',
    }
    assert.equal(localizedCustomItemName(enFuel, 'ru'), 'Топливо 4 ур.: Астральный кристалл пустоты')

    const ruFuel2: InventorySlot = {
      key: 'minecraft:prismarine_crystals',
      amount: 3,
      damage: null,
      max_damage: null,
      display_name: '§b[Топливо 2 ур.: Кобальтовый кристалл]',
      enchantments: {},
      icon: null,
      fingerprint: null,
    }
    assert.equal(getCustomItemKind(ruFuel2), 'fuel_2')
    assert.equal(localizedCustomItemName(ruFuel2, 'en'), 'Tier 2 Fuel: Cobalt Crystal')

    const pickaxe4: InventorySlot = {
      key: 'minecraft:netherite_pickaxe',
      amount: 1,
      damage: 0,
      max_damage: 2031,
      display_name: 'Master Core Drill',
      enchantments: {},
      icon: null,
      fingerprint: null,
    }
    assert.equal(localizedCustomItemName(pickaxe4, 'ru'), 'Кирка старателя 4 ур.')
  })
})
