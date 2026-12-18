import assert from 'node:assert/strict'
import { test } from 'node:test'
import {
  STAT_GROUPS,
  STAT_METRIC_KEYS,
  countersOf,
  formatDamage,
  formatDistance,
} from '../src/lib/statsFormat.ts'

test('distance renders blocks under a kilometre and kilometres beyond', () => {
  assert.equal(formatDistance(0, 'en'), '0 blocks')
  assert.equal(formatDistance(150, 'en'), '1.5 blocks')
  assert.equal(formatDistance(99900, 'en'), '999 blocks')
  assert.equal(formatDistance(120000, 'en'), '1.2 km')
  assert.equal(formatDistance(1234567, 'en'), '12.35 km')
  assert.equal(formatDistance(0, 'ru'), '0 блоков')
  assert.equal(formatDistance(100, 'ru'), '1 блок')
  assert.equal(formatDistance(200, 'ru'), '2 блока')
  assert.equal(formatDistance(120000, 'ru'), '1,2 км')
})

test('damage renders hearts with at most one decimal', () => {
  assert.equal(formatDamage(0, 'en'), '0 hearts')
  assert.equal(formatDamage(50, 'en'), '0.5 hearts')
  assert.equal(formatDamage(100, 'en'), '1 heart')
  assert.equal(formatDamage(150, 'en'), '1.5 hearts')
  assert.equal(formatDamage(123450, 'en'), '1,234.5 hearts')
  assert.equal(formatDamage(100, 'ru'), '1 сердце')
  assert.equal(formatDamage(200, 'ru'), '2 сердца')
  assert.equal(formatDamage(500, 'ru'), '5 сердец')
})

test('the catalog covers every reported counter exactly once', () => {
  assert.deepEqual(new Set(STAT_METRIC_KEYS).size, STAT_METRIC_KEYS.length, 'no metric listed twice')
  const expected = [
    'play_seconds', 'blocks_placed', 'blocks_broken',
    'mobs_killed', 'deaths', 'distance_cm', 'items_crafted', 'fish_caught',
    'damage_dealt', 'damage_taken', 'logins', 'items_picked_up',
    'items_enchanted', 'tools_broken', 'animals_bred', 'times_slept', 'advancements',
    'ores_mined', 'logs_chopped', 'foraged_items', 'crops_harvested', 'crops_planted',
    'sheep_sheared', 'honey_collected', 'composter_used', 'fishing_treasures',
    'fishing_junk', 'jumps', 'food_eaten', 'items_smelted', 'villager_trades', 'raids_won',
  ]
  assert.deepEqual([...STAT_METRIC_KEYS].sort(), [...expected].sort())
  for (const group of STAT_GROUPS) {
    assert.ok(group.title.length > 0, 'every group has a heading')
    for (const metric of group.metrics) {
      assert.ok(metric.label.length > 0, 'every metric has a label')
      assert.doesNotThrow(() => metric.format(123))
    }
  }
})

test('countersOf keeps only reported numbers and never invents one', () => {
  const stats = countersOf({
    play_seconds: 3600,
    blocks_placed: 10,
    blocks_broken: 7,
    mobs_killed: 3,
    deaths: 1,
    distance_cm: 1234,
    items_crafted: 5,
    fish_caught: 2,
    damage_dealt: 250,
    damage_taken: 400,
    logins: 2,
    items_picked_up: 11,
    items_enchanted: 1,
    tools_broken: 0,
    animals_bred: 0,
    times_slept: 4,
    advancements: 2,
  })
  assert.equal(stats.play_seconds, 3600)
  assert.equal(stats.mobs_killed, 3)
  assert.equal(stats.distance_cm, 1234)
  // A counter the server omitted stays a real zero, not a guess.
  const empty = countersOf({})
  for (const key of STAT_METRIC_KEYS) {
    assert.equal(empty[key], 0, `${key} defaults to zero`)
  }
  // Fractions from a future payload are truncated, not rounded up.
  assert.equal(countersOf({ play_seconds: 59.9 }).play_seconds, 59)
  assert.equal(countersOf({ play_seconds: Number.NaN }).play_seconds, 0)
  assert.equal(countersOf({ play_seconds: -3 }).play_seconds, 0)
})
