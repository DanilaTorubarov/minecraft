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
  minefallCollisionImpulse,
  minefallCollisionSpinStep,
  MINEFALL_MAX_COLLISION_SPIN,
  minefallPickaxeAngularDelta,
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
  assert.equal(BLOCK_CONFIGS.redstone_ore.hp, 2)
  assert.equal(BLOCK_CONFIGS.redstone_ore.multiplierX100, 5)
  assert.equal(BLOCK_CONFIGS.gold_ore.hp, 3)
  assert.equal(BLOCK_CONFIGS.gold_ore.multiplierX100, 20)
  assert.equal(BLOCK_CONFIGS.diamond_ore.hp, 4)
  assert.equal(BLOCK_CONFIGS.diamond_ore.multiplierX100, 100)
  assert.equal(BLOCK_CONFIGS.emerald_ore.hp, 6)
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
  sim.vy = 360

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

test('minefallPickaxeAngularDelta is frame-rate independent across 60Hz, 144Hz, and 240Hz', () => {
  const totalAtHz = (hz: number, vx: number, turbo = false) => {
    const dtMs = 1000 / hz
    let angle = 0
    for (let i = 0; i < hz; i += 1) {
      angle += minefallPickaxeAngularDelta(vx, dtMs, turbo)
    }
    return angle
  }

  const r60 = totalAtHz(60, 110)
  const r144 = totalAtHz(144, 110)
  const r240 = totalAtHz(240, 110)
  assert.ok(Math.abs(r60 - r144) < 1e-9, `60Hz (${r60}) vs 144Hz (${r144}) diverged`)
  assert.ok(Math.abs(r60 - r240) < 1e-9, `60Hz (${r60}) vs 240Hz (${r240}) diverged`)
  assert.equal(minefallPickaxeAngularDelta(0, 16.667, false), 0)
  assert.ok(Math.abs(minefallPickaxeAngularDelta(100, 16.667, false) + minefallPickaxeAngularDelta(-100, 16.667, false)) < 1e-9)
  assert.ok(Math.abs(minefallPickaxeAngularDelta(500, 1000 / 60, false)) <= 0.157 + 1e-9)
  assert.ok(
    Math.abs(r60) >= Math.PI * 2 * 0.75 && Math.abs(r60) <= Math.PI * 2 * 1.5,
    `Expected 0.75–1.5 rev/s at vx=110, got ${r60 / (Math.PI * 2)}`,
  )
})

test('collision-only spin stays zero until an impact and damps smoothly', () => {
  const idle = minefallCollisionSpinStep(0, 1000 / 60, false)
  assert.equal(idle.angleDelta, 0)
  assert.equal(idle.nextSpinVel, 0)

  const clamped = minefallCollisionImpulse(MINEFALL_MAX_COLLISION_SPIN, 100, 0.05)
  assert.equal(clamped, MINEFALL_MAX_COLLISION_SPIN)

  const neg = minefallCollisionImpulse(0, -80, 0.03)
  assert.ok(neg < 0 && Math.abs(neg) <= MINEFALL_MAX_COLLISION_SPIN)

  const step = minefallCollisionSpinStep(0.05, 1000 / 60, false)
  assert.ok(step.angleDelta > 0)
  assert.ok(step.nextSpinVel > 0 && step.nextSpinVel < 0.05)
})

test('Minefall pickaxe bounces across the shaft width and hits side walls', () => {
  let totalSpanCols = 0
  let wallHits = 0
  for (let i = 1; i <= 20; i += 1) {
    const sim = createMinefallSim('stone', (i * 2654435761) >>> 0, 0)
    let minX = sim.x
    let maxX = sim.x
    while (!sim.done) {
      for (const ev of stepMinefallTick(sim)) {
        if (ev.type === 'wall') wallHits += 1
      }
      if (sim.x < minX) minX = sim.x
      if (sim.x > maxX) maxX = sim.x
    }
    totalSpanCols += (maxX - minX) / 1000
  }
  const avgSpan = totalSpanCols / 20
  assert.ok(avgSpan >= 5.0, `Expected average horizontal span >= 5.0 columns, got ${avgSpan.toFixed(2)}`)
  assert.ok(wallHits > 0, 'Expected pickaxe to rebound off side walls across 20 runs')
})

test('Minefall simulation matches backend Rust parity vectors', () => {
  const cases = [
    ['wooden', 1, 'stone', 279, 26, 207, 3, 1, 1],
    ['stone', 0xdeadbeef, 'stone', 227, 20, 150, 1, 0, 1],
    ['iron', 2654435761, 'iron', 156, 26, 200, 2, 0, 2],
    ['diamond', 987654321, 'diamond', 886, 80, 630, 4, 1, 6],
  ] as const

  for (const [startPick, seed, endPick, mult, maxDepth, hits, tnt, wb, arrows] of cases) {
    const sim = runMinefallSimToCompletion(startPick, seed, 0)
    assert.equal(sim.pickaxe, endPick)
    assert.equal(sim.multiplierX100, mult)
    assert.equal(sim.maxDepth, maxDepth)
    assert.equal(sim.hits, hits)
    assert.equal(sim.tntBlasts, tnt)
    assert.equal(sim.workbenches, wb)
    assert.equal(sim.arrows, arrows)
  }
})
