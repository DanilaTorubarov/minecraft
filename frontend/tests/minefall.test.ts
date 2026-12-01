import test from 'node:test'
import assert from 'node:assert/strict'
import {
  BLOCK_CONFIGS,
  MINEFALL_COLS,
  MINEFALL_PITY_LIMIT,
  MINEFALL_ROWS,
  PICKAXE_CONFIGS,
  createMinefallSim,
  generateMinefallGrid,
  runMinefallSimToCompletion,
  stepMinefallTick,
} from '../src/lib/minefall.ts'

test('Falling Pickaxe constants match the 9x180 server shaft and 4 tiers', () => {
  assert.equal(MINEFALL_COLS, 9)
  assert.equal(MINEFALL_ROWS, 180)
  assert.equal(MINEFALL_PITY_LIMIT, 7)

  assert.equal(PICKAXE_CONFIGS.wooden.durability, 100)
  assert.equal(PICKAXE_CONFIGS.wooden.buyMultiplierX100, 299)
  assert.equal(PICKAXE_CONFIGS.stone.durability, 150)
  assert.equal(PICKAXE_CONFIGS.stone.buyMultiplierX100, 565)
  assert.equal(PICKAXE_CONFIGS.iron.durability, 200)
  assert.equal(PICKAXE_CONFIGS.iron.buyMultiplierX100, 844)
  assert.equal(PICKAXE_CONFIGS.diamond.durability, 400)
  assert.equal(PICKAXE_CONFIGS.diamond.buyMultiplierX100, 1050)

  assert.equal(BLOCK_CONFIGS.copper_ore.hp, 5)
  assert.equal(BLOCK_CONFIGS.copper_ore.multiplierX100, 1)
  assert.equal(BLOCK_CONFIGS.redstone_ore.hp, 10)
  assert.equal(BLOCK_CONFIGS.redstone_ore.multiplierX100, 5)
  assert.equal(BLOCK_CONFIGS.gold_ore.hp, 15)
  assert.equal(BLOCK_CONFIGS.gold_ore.multiplierX100, 20)
  assert.equal(BLOCK_CONFIGS.diamond_ore.hp, 20)
  assert.equal(BLOCK_CONFIGS.diamond_ore.multiplierX100, 100)
  assert.equal(BLOCK_CONFIGS.emerald_ore.hp, 30)
  assert.equal(BLOCK_CONFIGS.emerald_ore.multiplierX100, 500)
})

test('generateMinefallGrid creates 180x9 deterministic strata with grass_dirt surface', () => {
  const g1 = generateMinefallGrid(0x12345678, 0)
  const g2 = generateMinefallGrid(0x12345678, 0)
  assert.equal(g1.length, 180)
  assert.equal(g1[0].length, 9)
  assert.ok(g1[0].every((b) => b === 'grass_dirt'))
  assert.deepEqual(g1, g2)
})

test('createMinefallSim & stepMinefallTick run deterministically across ticks', () => {
  const simA = createMinefallSim('wooden', 0xdeadbeef, 0)
  const simB = runMinefallSimToCompletion('wooden', 0xdeadbeef, 0)

  const seenEvents = new Set<string>()
  while (!simA.done) {
    for (const ev of stepMinefallTick(simA)) {
      seenEvents.add(ev.type)
    }
  }

  assert.equal(simA.tick, simB.tick)
  assert.equal(simA.multiplierX100, simB.multiplierX100)
  assert.equal(simA.pickaxe, simB.pickaxe)
  assert.equal(simA.hits, simB.hits)
  assert.equal(simA.maxDepth, simB.maxDepth)
  assert.deepEqual(simA.oresCollected, simB.oresCollected)
  assert.ok(simA.hits >= 100)
  assert.ok(seenEvents.has('hit'))
  assert.ok(seenEvents.has('shatter'))
})
