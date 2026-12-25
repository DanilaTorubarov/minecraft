import assert from 'node:assert/strict'
import { describe, it } from 'node:test'
import type { GameProgress } from '../src/lib/api.ts'
import { advancementRows, advancementTime, formatGameStat, generalStats, itemStats, mobStats } from '../src/lib/gameProgress.ts'
import { MINECRAFT_ADVANCEMENTS, MINECRAFT_STAT_NAMES } from '../src/lib/locales/minecraftProgress.ts'
import { prefixColors } from '../src/lib/prefixStyle.ts'

const progress: GameProgress = {
  uuid: 'u',
  updated_at: '2026-12-25T15:00:00Z',
  stats: {
    'minecraft:custom': { 'minecraft:jump': 365, 'minecraft:play_time': 72000 },
    'minecraft:mined': { 'minecraft:stone': 5 },
    'minecraft:used': { 'minecraft:stone': 2, 'mod:strange_thing': 1 },
    'minecraft:killed_by': { 'minecraft:skeleton': 1 },
  },
  advancements: {
    'minecraft:story/root': { done: true, steps: 1, at: '2026-12-25 14:44:24 +0000' },
    'minecraft:adventure/adventuring_time': { done: false, steps: 4, at: '2026-12-25 14:52:58 +0000' },
  },
}

describe('game progress', () => {
  it('shows every general statistic, with the game units turned into readable ones', () => {
    const rows = generalStats(progress, 'en')
    assert.equal(rows.length, Object.keys(MINECRAFT_STAT_NAMES.en).length)
    assert.equal(rows.find((row) => row.id === 'jump')?.value, '365')
    assert.equal(rows.find((row) => row.id === 'deaths')?.value, '0')
    assert.equal(formatGameStat('damage_taken', 310, 'en'), '15.5 hearts')
    assert.equal(formatGameStat('walk_one_cm', 45023, 'en'), '450.2 blocks')
    assert.match(formatGameStat('play_time', 72000, 'en'), /^1\s?h/)
  })

  it('joins one item from several categories and names it in both languages', () => {
    const stone = itemStats(progress, 'ru').find((row) => row.id === 'minecraft:stone')
    assert.deepEqual([stone?.name, stone?.counts.mined, stone?.counts.used, stone?.counts.crafted], ['Камень', 5, 2, 0])
    assert.equal(itemStats(progress, 'en').find((row) => row.id === 'mod:strange_thing')?.name, 'Strange thing')
    assert.deepEqual(mobStats(progress, 'en'), [{ id: 'minecraft:skeleton', name: 'Skeleton', killed: 0, killedBy: 1 }])
  })

  it('lists all advancements with their steps and completion time', () => {
    const rows = advancementRows(progress)
    assert.equal(rows.length, MINECRAFT_ADVANCEMENTS.length)
    assert.equal(rows.find((row) => row.info.id === 'minecraft:story/root')?.at, '2026-12-25T14:44:24+00:00')
    const biomes = rows.find((row) => row.info.id === 'minecraft:adventure/adventuring_time')
    assert.deepEqual([biomes?.done, biomes?.steps, biomes?.at], [false, 4, null])
    assert.ok((biomes?.info.steps ?? 0) > 50)
    assert.equal(advancementTime('nonsense'), null)
  })

  it('uses the same prefix colors as the game', () => {
    assert.equal(prefixColors({ color: '#111111', color_to: null, animation: 'none' }).to, '#111111')
    assert.equal(prefixColors({ color: '#111111', color_to: null, animation: 'flow' }).to, '#ffffff')
  })
})
