import assert from 'node:assert/strict'
import { test } from 'node:test'
import {
  detectFuelCrystal,
  formatFuelTime,
  radiusToSize,
  radiusToChunks,
  crystalsAvailable,
  crystalsThatFit,
  fillAmount,
  FUEL_CRYSTAL_TYPES,
} from '../src/lib/fuel.ts'
import { rules } from './rulesFixture.ts'

test('detectFuelCrystal recognizes all 4 crystal tiers by display_name', () => {
  assert.deepEqual(
    detectFuelCrystal({ key: 'minecraft:raw_copper', amount: 1, damage: null, max_damage: null, display_name: '[Tier 1 Fuel: Ember Shard]', enchantments: {} }),
    FUEL_CRYSTAL_TYPES[1]
  )
  assert.deepEqual(
    detectFuelCrystal({ key: 'minecraft:prismarine_crystals', amount: 1, damage: null, max_damage: null, display_name: '§b[Tier 2 Fuel: Cobalt Crystal]', enchantments: {} }),
    FUEL_CRYSTAL_TYPES[2]
  )
  assert.deepEqual(
    detectFuelCrystal({ key: 'minecraft:redstone', amount: 4, damage: null, max_damage: null, display_name: 'Crimson Core', enchantments: {} }),
    FUEL_CRYSTAL_TYPES[3]
  )
  assert.deepEqual(
    detectFuelCrystal({ key: 'minecraft:echo_shard', amount: 1, damage: null, max_damage: null, display_name: 'Astral Void Crystal', enchantments: {} }),
    FUEL_CRYSTAL_TYPES[4]
  )
})

test('detectFuelCrystal rejects normal vanilla items without fuel names', () => {
  assert.equal(detectFuelCrystal(null), null)
  assert.equal(detectFuelCrystal(undefined), null)
  assert.equal(
    detectFuelCrystal({ key: 'minecraft:raw_copper', amount: 16, damage: null, max_damage: null, display_name: 'Raw Copper', enchantments: {} }),
    null
  )
  assert.equal(
    detectFuelCrystal({ key: 'minecraft:redstone', amount: 64, damage: null, max_damage: null, display_name: null, enchantments: {} }),
    null
  )
  assert.equal(
    detectFuelCrystal({ key: 'minecraft:diamond', amount: 1, damage: null, max_damage: null, display_name: 'Diamond', enchantments: {} }),
    null
  )
})

test('formatFuelTime renders depleted state and formatted hours, minutes, seconds', () => {
  assert.equal(formatFuelTime(0), '00:00:00 (Depleted)')
  assert.equal(formatFuelTime(-10), '00:00:00 (Depleted)')
  assert.equal(formatFuelTime(45), '0h 00m 45s')
  assert.equal(formatFuelTime(3665), '1h 01m 05s')
  assert.equal(formatFuelTime(7200), '2h 00m 00s')
  assert.equal(formatFuelTime(36000), '10h 00m 00s')
})

test('radiusToSize accurately maps protection radius to square block diameter', () => {
  assert.equal(radiusToSize(8), 16)
  assert.equal(radiusToSize(16), 32)
  assert.equal(radiusToSize(32), 64)
  assert.equal(radiusToSize(48), 96)
  assert.equal(radiusToSize(40), 80)
  assert.equal(radiusToSize(64), 128)
  assert.equal(radiusToSize(96), 192)
  assert.equal(radiusToSize(128), 256)
  assert.equal(radiusToSize(120), 240)
  assert.equal(radiusToSize(160), 320)
  assert.equal(radiusToSize(200), 400)
  assert.equal(radiusToSize(240), 480)
})

test('radiusToChunks accurately maps protection radius to chunk dimensions', () => {
  assert.equal(radiusToChunks(8), 1)
  assert.equal(radiusToChunks(16), 2)
  assert.equal(radiusToChunks(32), 4)
  assert.equal(radiusToChunks(48), 6)
  assert.equal(radiusToChunks(40), 5)
  assert.equal(radiusToChunks(64), 8)
  assert.equal(radiusToChunks(96), 12)
  assert.equal(radiusToChunks(128), 16)
  assert.equal(radiusToChunks(120), 15)
  assert.equal(radiusToChunks(160), 20)
  assert.equal(radiusToChunks(200), 25)
  assert.equal(radiusToChunks(240), 30)
})

test('one press fills as many crystals as fit, or as many as asked', () => {
  assert.equal(crystalsThatFit(rules, 0, 1), 36)
  assert.equal(crystalsThatFit(rules, 71.5 * 3600, 1), 1)
  assert.equal(crystalsThatFit(rules, 72 * 3600, 1), 0)
  assert.equal(fillAmount(undefined, 36), 36)
  assert.equal(fillAmount('13', 36), 13)
  assert.equal(fillAmount('99', 36), 36)
  for (const nonsense of ['', '0', '-2', '1.5']) assert.equal(fillAmount(nonsense, 36), 0)
})

test('crystalsAvailable counts whole crystals by the server rules', () => {
  assert.equal(crystalsAvailable(rules, 7200, 1), 1)
  assert.equal(crystalsAvailable(rules, 15000, 1), 2)
  assert.equal(crystalsAvailable(rules, 5000, 1), 0)
  assert.equal(crystalsAvailable(rules, 43200, 4), 2)
  assert.equal(crystalsAvailable(rules, 0, 3), 0)
  assert.equal(crystalsAvailable(null, 43200, 4), 0)
})
