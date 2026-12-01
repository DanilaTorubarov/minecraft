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

test('Falling Pickaxe constants match the 10x600 server shaft and 4 tiers', () => {
  assert.equal(MINEFALL_COLS, 10)
  assert.equal(MINEFALL_ROWS, 600)
  assert.equal(MINEFALL_PITY_LIMIT, 7)

  assert.equal(PICKAXE_CONFIGS.wooden.durability, 100)
  assert.equal(PICKAXE_CONFIGS.wooden.buyMultiplierX100, 299)
  assert.equal(PICKAXE_CONFIGS.stone.durability, 150)
  assert.equal(PICKAXE_CONFIGS.stone.buyMultiplierX100, 565)
  assert.equal(PICKAXE_CONFIGS.iron.durability, 200)
  assert.equal(PICKAXE_CONFIGS.iron.buyMultiplierX100, 844)
  assert.equal(PICKAXE_CONFIGS.diamond.durability, 400)
  assert.equal(PICKAXE_CONFIGS.diamond.buyMultiplierX100, 1050)

  assert.equal(BLOCK_CONFIGS.copper_ore.hp, 2)
  assert.equal(BLOCK_CONFIGS.copper_ore.multiplierX100, 1)
  assert.equal(BLOCK_CONFIGS.redstone_ore.hp, 4)
  assert.equal(BLOCK_CONFIGS.redstone_ore.multiplierX100, 5)
  assert.equal(BLOCK_CONFIGS.gold_ore.hp, 6)
  assert.equal(BLOCK_CONFIGS.gold_ore.multiplierX100, 20)
  assert.equal(BLOCK_CONFIGS.diamond_ore.hp, 8)
  assert.equal(BLOCK_CONFIGS.diamond_ore.multiplierX100, 100)
  assert.equal(BLOCK_CONFIGS.emerald_ore.hp, 12)
  assert.equal(BLOCK_CONFIGS.emerald_ore.multiplierX100, 500)
})

test('generateMinefallGrid creates 600x10 deterministic strata with grass_dirt surface and ore veins', () => {
  const g1 = generateMinefallGrid(0x12345678, 0)
  const g2 = generateMinefallGrid(0x12345678, 0)
  assert.equal(g1.length, 600)
  assert.equal(g1[0].length, 10)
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

test('high-speed pickaxe cannot tunnel past a solid ore barrier', () => {
  const sim = createMinefallSim('diamond', 0x12345678, 0)
  for (let r = 0; r < 10; r += 1) {
    for (let c = 0; c < 10; c += 1) {
      sim.grid[r][c] = r === 5 ? 'diamond_ore' : 'air'
      sim.hpGrid[r][c] = r === 5 ? BLOCK_CONFIGS.diamond_ore.hp : 0
    }
  }
  sim.x = 5000
  sim.y = 3900
  sim.vx = 95
  sim.vy = 340

  for (let tick = 0; tick < 80; tick += 1) {
    stepMinefallTick(sim)
    const row5Intact = sim.grid[5].every((b) => b === 'diamond_ore')
    if (row5Intact) {
      assert.ok(
        sim.y <= 5000 - 880,
        `Pickaxe tunneled past intact diamond ore barrier at tick ${tick}: y=${sim.y}`,
      )
    }
  }
})
