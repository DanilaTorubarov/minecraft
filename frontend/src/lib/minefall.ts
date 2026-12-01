// Falling Pickaxe (Minefall) constants, wire types, and deterministic physics.
//
// Asset-free on purpose so `node --test` can load and verify physics parity
// directly without Vite CSS/PNG loaders.

export const MINEFALL_COLS = 9
export const MINEFALL_ROWS = 180
export const MINEFALL_PITY_LIMIT = 7
export const MINEFALL_ENLARGE_TICKS = 180

export type PickaxeTier = 'wooden' | 'stone' | 'iron' | 'diamond'
export type ReelOutcome = 'cross' | PickaxeTier
export type MinefallMode = 'spin' | 'bonus_buy'

export type BlockType =
  | 'air'
  | 'grass_dirt'
  | 'dirt'
  | 'stone'
  | 'deepslate'
  | 'copper_ore'
  | 'redstone_ore'
  | 'gold_ore'
  | 'diamond_ore'
  | 'emerald_ore'
  | 'tnt'
  | 'upgrade_arrow'
  | 'workbench'
  | 'slime'

export type PickaxeConfig = {
  tier: PickaxeTier
  name: string
  durability: number
  buyMultiplierX100: number
  description: string
}

export const PICKAXE_CONFIGS: Record<PickaxeTier, PickaxeConfig> = {
  wooden: {
    tier: 'wooden',
    name: 'Wooden Pickaxe',
    durability: 100,
    buyMultiplierX100: 299,
    description: '100 HP. Agile starter pickaxe with reliable early-strata digs.',
  },
  stone: {
    tier: 'stone',
    name: 'Stone Pickaxe',
    durability: 150,
    buyMultiplierX100: 565,
    description: '150 HP. Breaks cleanly into mid-strata gold and diamond veins.',
  },
  iron: {
    tier: 'iron',
    name: 'Iron Pickaxe',
    durability: 200,
    buyMultiplierX100: 844,
    description: '200 HP. Reaches deep caverns, chained TNT pockets, and emerald veins.',
  },
  diamond: {
    tier: 'diamond',
    name: 'Diamond Pickaxe',
    durability: 400,
    buyMultiplierX100: 1050,
    description: '400 HP. Apex durability for marathon plunges into deep emerald strata.',
  },
}

export type BlockConfig = {
  id: BlockType
  name: string
  hp: number
  multiplierX100: number
  isOre: boolean
}

export const BLOCK_CONFIGS: Record<BlockType, BlockConfig> = {
  air: { id: 'air', name: 'Air', hp: 0, multiplierX100: 0, isOre: false },
  grass_dirt: { id: 'grass_dirt', name: 'Grass Block', hp: 1, multiplierX100: 0, isOre: false },
  dirt: { id: 'dirt', name: 'Dirt', hp: 1, multiplierX100: 0, isOre: false },
  stone: { id: 'stone', name: 'Stone', hp: 1, multiplierX100: 0, isOre: false },
  deepslate: { id: 'deepslate', name: 'Deepslate', hp: 1, multiplierX100: 0, isOre: false },
  copper_ore: { id: 'copper_ore', name: 'Copper Ore', hp: 2, multiplierX100: 1, isOre: true },
  redstone_ore: { id: 'redstone_ore', name: 'Redstone Ore', hp: 4, multiplierX100: 5, isOre: true },
  gold_ore: { id: 'gold_ore', name: 'Gold Ore', hp: 6, multiplierX100: 20, isOre: true },
  diamond_ore: { id: 'diamond_ore', name: 'Diamond Ore', hp: 8, multiplierX100: 100, isOre: true },
  emerald_ore: { id: 'emerald_ore', name: 'Emerald Ore', hp: 12, multiplierX100: 500, isOre: true },
  tnt: { id: 'tnt', name: 'TNT', hp: 1, multiplierX100: 0, isOre: false },
  upgrade_arrow: { id: 'upgrade_arrow', name: 'Enlarge Potion / Arrow', hp: 1, multiplierX100: 0, isOre: false },
  workbench: { id: 'workbench', name: 'Crafting Table', hp: 1, multiplierX100: 0, isOre: false },
  slime: { id: 'slime', name: 'Slime Block', hp: 1, multiplierX100: 0, isOre: false },
}

export const NEXT_PICKAXE_TIER: Record<PickaxeTier, PickaxeTier> = {
  wooden: 'stone',
  stone: 'iron',
  iron: 'diamond',
  diamond: 'diamond',
}

export type MinefallPickaxeRule = {
  id: PickaxeTier
  name: string
  durability: number
  buy_multiplier_x100: number
  description: string
}

export type MinefallBlockRule = {
  id: BlockType
  name: string
  hp: number
  multiplier_x100: number
}

export type MinefallRules = {
  grid_cols: number
  grid_rows: number
  pity_limit: number
  pickaxes: MinefallPickaxeRule[]
  blocks: MinefallBlockRule[]
  rtp_x10000: number
}

export type MinefallRound = {
  economy_level: number
  rtp_x10000: number
  round_id: string
  bet: number
  base_bet: number
  mode: MinefallMode
  reel_outcome: ReelOutcome
  pity_streak: number
  seed: number
  final_pickaxe: PickaxeTier | null
  ores_collected: Record<string, number>
  multiplier_x100: number
  payout: number
  balance: number
  max_depth: number
  hits: number
  tnt_blasts: number
  workbenches: number
  arrows: number
}

export type MinefallEvent =
  | { type: 'hit'; row: number; col: number; block: BlockType; remainingHp: number }
  | { type: 'break'; row: number; col: number; block: BlockType }
  | { type: 'ore'; row: number; col: number; block: BlockType; boostX100: number }
  | { type: 'tnt'; row: number; col: number; cleared: Array<{ row: number; col: number; block: BlockType }> }
  | { type: 'arrow'; row: number; col: number; scaleX100: number }
  | { type: 'workbench'; row: number; col: number; nextPickaxe: PickaxeTier; restoredHp: number }
  | { type: 'slime'; row: number; col: number }
  | { type: 'wall'; x: number; y: number }
  | { type: 'shatter'; x: number; y: number; pickaxe: PickaxeTier }

export function minefallRngNext(state: { value: number }): number {
  let x = state.value >>> 0
  x ^= (x << 13) >>> 0
  x ^= x >>> 17
  x ^= (x << 5) >>> 0
  state.value = x >>> 0
  return state.value
}

export function minefallRngBelow(state: { value: number }, bound: number): number {
  if (bound <= 1) return 0
  return minefallRngNext(state) % (bound >>> 0)
}

export function generateMinefallGrid(seed: number, level = 0): BlockType[][] {
  const s = seed >>> 0
  const rng = { value: s === 0 ? 0x9e3779b9 : s }
  const rtpAdj = Math.max(-3, Math.min(3, Math.trunc(level)))
  const grid: BlockType[][] = Array.from({ length: MINEFALL_ROWS }, () =>
    Array.from({ length: MINEFALL_COLS }, () => 'stone' as BlockType),
  )

  for (let c = 0; c < MINEFALL_COLS; c += 1) {
    grid[0][c] = 'grass_dirt'
  }
  for (let r = 1; r < 4; r += 1) {
    for (let c = 0; c < MINEFALL_COLS; c += 1) {
      const roll = minefallRngBelow(rng, 100)
      grid[r][c] = r === 3 && roll < 10 ? 'copper_ore' : 'dirt'
    }
  }

  for (let r = 4; r < MINEFALL_ROWS; r += 1) {
    for (let c = 0; c < MINEFALL_COLS; c += 1) {
      if (grid[r][c] !== 'stone') continue
      const roll = minefallRngBelow(rng, 1000)
      if (r < 18) {
        if (roll < 15) grid[r][c] = 'tnt'
        else if (roll < 27) grid[r][c] = 'upgrade_arrow'
        else if (roll < 33) grid[r][c] = 'workbench'
        else if (roll < 45) grid[r][c] = 'slime'
        else if (roll < 85 + rtpAdj * 3) grid[r][c] = 'copper_ore'
        else if (roll < 110 + rtpAdj * 2) grid[r][c] = 'redstone_ore'
        else if (roll < 123 + rtpAdj) grid[r][c] = 'gold_ore'
        else if (roll < 127 + rtpAdj) grid[r][c] = 'diamond_ore'
        else if (r < 7 && roll < 500) grid[r][c] = 'dirt'
        else grid[r][c] = 'stone'
      } else if (r < 46) {
        if (roll < 4 && c + 1 < MINEFALL_COLS && r + 1 < MINEFALL_ROWS) {
          grid[r][c] = 'diamond_ore'
          grid[r][c + 1] = 'diamond_ore'
          grid[r + 1][c] = 'diamond_ore'
          grid[r + 1][c + 1] = 'diamond_ore'
        } else if (roll < 22) grid[r][c] = 'tnt'
        else if (roll < 34) grid[r][c] = 'upgrade_arrow'
        else if (roll < 40) grid[r][c] = 'workbench'
        else if (roll < 52) grid[r][c] = 'slime'
        else if (roll < 70) grid[r][c] = 'copper_ore'
        else if (roll < 92 + rtpAdj * 2) grid[r][c] = 'redstone_ore'
        else if (roll < 112 + rtpAdj * 2) grid[r][c] = 'gold_ore'
        else if (roll < 123 + rtpAdj) grid[r][c] = 'diamond_ore'
        else if (r >= 26 && roll < 126 + rtpAdj) grid[r][c] = 'emerald_ore'
        else if (roll < 650) grid[r][c] = 'stone'
        else grid[r][c] = 'deepslate'
      } else if (r < 95) {
        if (roll < 4 && c + 1 < MINEFALL_COLS && r + 1 < MINEFALL_ROWS) {
          grid[r][c] = 'diamond_ore'
          grid[r][c + 1] = 'diamond_ore'
          grid[r + 1][c] = 'diamond_ore'
          grid[r + 1][c + 1] = 'diamond_ore'
        } else if (roll < 22) grid[r][c] = 'tnt'
        else if (roll < 33) grid[r][c] = 'upgrade_arrow'
        else if (roll < 38) grid[r][c] = 'workbench'
        else if (roll < 50) grid[r][c] = 'slime'
        else if (roll < 64) grid[r][c] = 'redstone_ore'
        else if (roll < 82 + rtpAdj * 2) grid[r][c] = 'gold_ore'
        else if (roll < 94 + rtpAdj) grid[r][c] = 'diamond_ore'
        else if (roll < 99 + rtpAdj) grid[r][c] = 'emerald_ore'
        else grid[r][c] = 'deepslate'
      } else {
        if (roll < 3 && c + 1 < MINEFALL_COLS && r + 1 < MINEFALL_ROWS) {
          grid[r][c] = 'diamond_ore'
          grid[r][c + 1] = 'diamond_ore'
          grid[r + 1][c] = 'diamond_ore'
          grid[r + 1][c + 1] = 'diamond_ore'
        } else if (roll < 16) grid[r][c] = 'tnt'
        else if (roll < 26) grid[r][c] = 'upgrade_arrow'
        else if (roll < 30) grid[r][c] = 'workbench'
        else if (roll < 41) grid[r][c] = 'slime'
        else if (roll < 53) grid[r][c] = 'redstone_ore'
        else if (roll < 68) grid[r][c] = 'gold_ore'
        else if (roll < 78 + rtpAdj) grid[r][c] = 'diamond_ore'
        else if (roll < 82 + rtpAdj) grid[r][c] = 'emerald_ore'
        else grid[r][c] = 'deepslate'
      }
    }
  }
  return grid
}

export type MinefallSimState = {
  grid: BlockType[][]
  hpGrid: number[][]
  cooldownGrid: number[][]
  physRng: { value: number }
  pickaxe: PickaxeTier
  hp: number
  maxHp: number
  scaleX100: number
  enlargeTicks: number
  /** Milli-tiles: x in [0, 9000], y starts at -800 */
  x: number
  y: number
  vx: number
  vy: number
  tick: number
  done: boolean
  oresCollected: Record<string, number>
  multiplierX100: number
  maxDepth: number
  hits: number
  tntBlasts: number
  workbenches: number
  arrows: number
}

export function createMinefallSim(
  startPickaxe: PickaxeTier,
  seed: number,
  level = 0,
): MinefallSimState {
  const grid = generateMinefallGrid(seed, level)
  const hpGrid = grid.map((row) => row.map((block) => BLOCK_CONFIGS[block].hp))
  const cooldownGrid = Array.from({ length: MINEFALL_ROWS }, () =>
    Array.from({ length: MINEFALL_COLS }, () => 0),
  )

  const initPhys = (Math.imul(seed >>> 0, 0x45d9f3b) + 1) >>> 0
  const physRng = { value: initPhys === 0 ? 0x12345678 : initPhys }

  const initDir = minefallRngBelow(physRng, 2) === 0 ? 1 : -1
  const vx = initDir * (18 + minefallRngBelow(physRng, 32))
  const maxHp = PICKAXE_CONFIGS[startPickaxe].durability

  return {
    grid,
    hpGrid,
    cooldownGrid,
    physRng,
    pickaxe: startPickaxe,
    hp: maxHp,
    maxHp,
    scaleX100: 100,
    enlargeTicks: 0,
    x: 4500,
    y: -800,
    vx,
    vy: 140,
    tick: 0,
    done: false,
    oresCollected: {},
    multiplierX100: 0,
    maxDepth: 0,
    hits: 0,
    tntBlasts: 0,
    workbenches: 0,
    arrows: 0,
  }
}

export function stepMinefallTick(sim: MinefallSimState): MinefallEvent[] {
  const events: MinefallEvent[] = []
  if (sim.done) return events

  if (sim.tick >= 9000 || sim.hp <= 0) {
    sim.done = true
    events.push({ type: 'shatter', x: sim.x, y: sim.y, pickaxe: sim.pickaxe })
    return events
  }

  sim.tick += 1

  if (sim.enlargeTicks > 0) {
    sim.enlargeTicks -= 1
    if (sim.enlargeTicks === 0) {
      sim.scaleX100 = 100
    }
  }

  const rowApprox = Math.floor(sim.y / 1000)
  const minCdRow = Math.max(0, Math.min(MINEFALL_ROWS - 1, rowApprox - 4))
  const maxCdRow = Math.max(0, Math.min(MINEFALL_ROWS - 1, rowApprox + 5))
  if (minCdRow <= maxCdRow) {
    for (let r = minCdRow; r <= maxCdRow; r += 1) {
      const cdRow = sim.cooldownGrid[r]
      for (let c = 0; c < MINEFALL_COLS; c += 1) {
        if (cdRow[c] > 0) cdRow[c] -= 1
      }
    }
  }

  sim.vy = Math.min(340, sim.vy + 14)
  sim.vx = Math.max(-140, Math.min(140, sim.vx))
  const tickVx = sim.vx
  const tickVy = sim.vy

  for (let sub = 0; sub < 2; sub += 1) {
    const stepVx = sub === 0 ? tickVx - Math.trunc(tickVx / 2) : Math.trunc(tickVx / 2)
    const stepVy = sub === 0 ? tickVy - Math.trunc(tickVy / 2) : Math.trunc(tickVy / 2)
    const prevY = sim.y
    sim.x += stepVx
    sim.y += stepVy

    const half = Math.trunc((390 * sim.scaleX100) / 100)
    const shaftW = MINEFALL_COLS * 1000
    if (sim.x - half < 0) {
      sim.x = half
      sim.vx = Math.trunc((Math.abs(sim.vx) * 62) / 100) + 16
      events.push({ type: 'wall', x: sim.x - half, y: sim.y })
    } else if (sim.x + half > shaftW) {
      sim.x = shaftW - half
      sim.vx = -(Math.trunc((Math.abs(sim.vx) * 62) / 100) + 16)
      events.push({ type: 'wall', x: sim.x + half, y: sim.y })
    }

    if (sim.y >= MINEFALL_ROWS * 1000) {
      sim.done = true
      events.push({ type: 'shatter', x: sim.x, y: sim.y, pickaxe: sim.pickaxe })
      return events
    }
    if (sim.y + half < 0) {
      continue
    }

    for (let pass = 0; pass < 4; pass += 1) {
      const r0 = Math.max(0, Math.min(MINEFALL_ROWS - 1, Math.floor((sim.y - half) / 1000)))
      const r1 = Math.max(0, Math.min(MINEFALL_ROWS - 1, Math.floor((sim.y + half) / 1000)))
      const c0 = Math.max(0, Math.min(MINEFALL_COLS - 1, Math.floor((sim.x - half) / 1000)))
      const c1 = Math.max(0, Math.min(MINEFALL_COLS - 1, Math.floor((sim.x + half) / 1000)))

      if (sim.y >= 0 && r0 > sim.maxDepth) {
        sim.maxDepth = r0
      }

      let bestCell: { r: number; c: number; ox: number; oy: number; minO: number } | null = null
      for (let r = r0; r <= r1; r += 1) {
        for (let c = c0; c <= c1; c += 1) {
          if (sim.grid[r][c] === 'air') continue
          const cx = c * 1000 + 500
          const cy = r * 1000 + 500
          const ox = half + 500 - Math.abs(sim.x - cx)
          const oy = half + 500 - Math.abs(sim.y - cy)
          if (ox > 0 && oy > 0) {
            const minO = Math.min(ox, oy)
            if (bestCell === null || minO < bestCell.minO) {
              bestCell = { r, c, ox, oy, minO }
            }
          }
        }
      }

      if (bestCell === null) break

      const { r, c, ox, oy } = bestCell
      const block = sim.grid[r][c]
      const willBreak = sim.cooldownGrid[r][c] === 0 && sim.hpGrid[r][c] <= 1
      const cx = c * 1000 + 500
      const topEdge = r * 1000
      const botEdge = (r + 1) * 1000
      const cameFromAbove = sim.vy > 0 && prevY + half <= topEdge + 260
      const cameFromBelow = sim.vy < 0 && prevY - half >= botEdge - 260

      if (cameFromAbove) {
        sim.y = topEdge - half
        if (block === 'slime') {
          sim.vy = -255
          events.push({ type: 'slime', row: r, col: c })
        } else if (willBreak) {
          sim.vy = -48
        } else {
          sim.vy = -Math.max(62, Math.min(92, Math.trunc((Math.abs(sim.vy) * 44) / 100)))
        }
        const kick = minefallRngBelow(sim.physRng, 71) - 35
        sim.vx = Math.max(-130, Math.min(130, Math.trunc((sim.vx * 62) / 100) + kick))
        if (Math.abs(sim.vx) < 12) {
          const nudge = minefallRngBelow(sim.physRng, 2) === 0 ? 18 : -18
          sim.vx += nudge
        }
      } else if (cameFromBelow) {
        sim.y = botEdge + half
        sim.vy = Math.max(55, Math.trunc((Math.abs(sim.vy) * 45) / 100))
      } else if (ox < oy) {
        sim.x += sim.x < cx ? -ox : ox
        sim.vx = sim.x < cx
          ? -(Math.trunc((Math.abs(sim.vx) * 60) / 100) + 18)
          : Math.trunc((Math.abs(sim.vx) * 60) / 100) + 18
      } else {
        const cy = r * 1000 + 500
        if (sim.y < cy) {
          sim.y = topEdge - half
          if (block === 'slime') {
            sim.vy = -255
            events.push({ type: 'slime', row: r, col: c })
          } else if (willBreak) {
            sim.vy = -48
          } else {
            sim.vy = -Math.max(62, Math.min(92, Math.trunc((Math.abs(sim.vy) * 44) / 100)))
          }
          const kick = minefallRngBelow(sim.physRng, 71) - 35
          sim.vx = Math.max(-130, Math.min(130, Math.trunc((sim.vx * 62) / 100) + kick))
          if (Math.abs(sim.vx) < 12) {
            const nudge = minefallRngBelow(sim.physRng, 2) === 0 ? 18 : -18
            sim.vx += nudge
          }
        } else {
          sim.y = botEdge + half
          sim.vy = Math.max(55, Math.trunc((Math.abs(sim.vy) * 45) / 100))
        }
      }

      if (sim.cooldownGrid[r][c] === 0) {
        sim.cooldownGrid[r][c] = 2
        sim.hp -= 1
        sim.hits += 1
        sim.hpGrid[r][c] -= 1
        const remaining = Math.max(0, sim.hpGrid[r][c])
        events.push({ type: 'hit', row: r, col: c, block, remainingHp: remaining })

        if (sim.hpGrid[r][c] <= 0) {
          sim.grid[r][c] = 'air'
          events.push({ type: 'break', row: r, col: c, block })

          if (block === 'tnt') {
            const queue: Array<[number, number]> = [[r, c]]
            let head = 0
            const cleared: Array<{ row: number; col: number; block: BlockType }> = []
            while (head < queue.length) {
              const [tr, tc] = queue[head++]
              sim.tntBlasts += 1
              for (let dr = -1; dr <= 1; dr += 1) {
                for (let dc = -1; dc <= 1; dc += 1) {
                  const nr = tr + dr
                  const nc = tc + dc
                  if (nr >= 1 && nr < MINEFALL_ROWS && nc >= 0 && nc < MINEFALL_COLS) {
                    const b = sim.grid[nr][nc]
                    if (b === 'air') continue
                    sim.grid[nr][nc] = 'air'
                    sim.hpGrid[nr][nc] = 0
                    cleared.push({ row: nr, col: nc, block: b })
                    if (b === 'tnt') {
                      queue.push([nr, nc])
                    } else if (BLOCK_CONFIGS[b].isOre) {
                      const boost = BLOCK_CONFIGS[b].multiplierX100
                      sim.multiplierX100 += boost
                      sim.oresCollected[b] = (sim.oresCollected[b] ?? 0) + 1
                      events.push({ type: 'ore', row: nr, col: nc, block: b, boostX100: boost })
                    }
                  }
                }
              }
            }
            events.push({ type: 'tnt', row: r, col: c, cleared })
            sim.vy = -205
          } else if (block === 'upgrade_arrow') {
            sim.arrows += 1
            sim.scaleX100 = Math.min(250, sim.scaleX100 + 50)
            sim.enlargeTicks = MINEFALL_ENLARGE_TICKS
            events.push({ type: 'arrow', row: r, col: c, scaleX100: sim.scaleX100 })
          } else if (block === 'workbench') {
            sim.workbenches += 1
            sim.pickaxe = NEXT_PICKAXE_TIER[sim.pickaxe]
            sim.maxHp = PICKAXE_CONFIGS[sim.pickaxe].durability
            sim.hp = sim.maxHp
            events.push({
              type: 'workbench',
              row: r,
              col: c,
              nextPickaxe: sim.pickaxe,
              restoredHp: sim.hp,
            })
          } else if (BLOCK_CONFIGS[block].isOre) {
            const boost = BLOCK_CONFIGS[block].multiplierX100
            sim.multiplierX100 += boost
            sim.oresCollected[block] = (sim.oresCollected[block] ?? 0) + 1
            events.push({ type: 'ore', row: r, col: c, block, boostX100: boost })
          }
        }

        if (sim.hp <= 0) {
          sim.done = true
          events.push({ type: 'shatter', x: sim.x, y: sim.y, pickaxe: sim.pickaxe })
          return events
        }
      }
    }
  }

  return events
}

export function runMinefallSimToCompletion(
  startPickaxe: PickaxeTier,
  seed: number,
  level = 0,
): MinefallSimState {
  const sim = createMinefallSim(startPickaxe, seed, level)
  while (!sim.done) {
    stepMinefallTick(sim)
  }
  return sim
}
