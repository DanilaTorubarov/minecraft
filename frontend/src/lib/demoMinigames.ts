// Client-side virtual-coin demo engine for all three minigames.
//
// Asset-free on purpose so `node --test` can load and verify it directly.
import {
  MINEFALL_PITY_LIMIT,
  PICKAXE_CONFIGS,
  runMinefallSimToCompletion,
  type MinefallMode,
  type MinefallRound,
  type PickaxeTier,
  type ReelOutcome,
} from './minefall.ts'
import type { ChestSpin, MinigameRules, MinesRound, OreContent } from './minigames.ts'
import { newClientId } from './minigames.ts'

export const DEMO_INITIAL_BALANCE = 10_000
export const DEMO_PAYER_UUID = 'demo-player'

function randomInt(maxExclusive: number): number {
  return Math.floor(Math.random() * maxExclusive)
}

function randomSeedU32(): number {
  return (Math.random() * 0xffffffff) >>> 0
}

export function demoSpinLuckyChest(
  rules: MinigameRules,
  bet: number,
  balance: number,
): ChestSpin {
  const stake = Math.floor(bet)
  if (stake < rules.min_bet || stake > balance) {
    throw new Error('Invalid demo bet')
  }
  const symbols = rules.chest.symbols
  const roll = randomInt(10_000)
  const tripleCut = rules.chest.triple_chance_x10000
  const pairCut = tripleCut + rules.chest.pair_chance_x10000
  const diamondCut = pairCut + rules.chest.single_diamond_chance_x10000

  let reels: string[]
  let multiplier_x100: number

  if (symbols.length > 0 && roll < tripleCut) {
    const pick = symbols[randomInt(symbols.length)]
    reels = [pick.id, pick.id, pick.id]
    multiplier_x100 = pick.triple_x100
  } else if (symbols.length > 1 && roll < pairCut) {
    const pick = symbols[randomInt(symbols.length)]
    const others = symbols.filter((s) => s.id !== pick.id)
    const odd = others[randomInt(others.length)]
    reels = [pick.id, pick.id, odd.id]
    for (let i = reels.length - 1; i > 0; i -= 1) {
      const j = randomInt(i + 1)
      ;[reels[i], reels[j]] = [reels[j], reels[i]]
    }
    multiplier_x100 = pick.pair_x100
  } else if (symbols.length > 1 && roll < diamondCut) {
    const others = symbols.filter((s) => s.id !== 'diamond')
    const a = others[randomInt(others.length)]
    const b = others.filter((s) => s.id !== a.id)[0] ?? a
    reels = ['diamond', a.id, b.id]
    for (let i = reels.length - 1; i > 0; i -= 1) {
      const j = randomInt(i + 1)
      ;[reels[i], reels[j]] = [reels[j], reels[i]]
    }
    multiplier_x100 = rules.chest.single_diamond_x100
  } else {
    const pool = symbols.filter((s) => s.id !== 'diamond')
    const source = pool.length >= 3 ? pool : symbols
    const picked: string[] = []
    for (let i = 0; i < 3; i += 1) {
      const candidates = source.filter((s) => !picked.includes(s.id))
      const chosen = candidates[randomInt(candidates.length)] ?? source[randomInt(source.length)]
      picked.push(chosen.id)
    }
    reels = picked
    multiplier_x100 = 0
  }

  const payout = Math.floor((stake * multiplier_x100) / 100)
  return {
    economy_level: rules.economy.level,
    rtp_x10000: rules.chest.rtp_x10000,
    round_id: newClientId(),
    bet: stake,
    reels,
    multiplier_x100,
    payout,
    balance: balance - stake + payout,
  }
}

export type DemoMinesState = {
  round: MinesRound
  board: OreContent[]
}

export function demoStartMines(
  rules: MinigameRules,
  bet: number,
  mines: number,
  balance: number,
): DemoMinesState {
  const stake = Math.floor(bet)
  if (stake < rules.min_bet || stake > balance) {
    throw new Error('Invalid demo bet')
  }
  const preset = rules.mines.presets.find((p) => p.mines === mines) ?? rules.mines.presets[0]
  const totalCells = rules.mines.cells
  const board: OreContent[] = []
  for (let i = 0; i < preset.mines; i += 1) {
    board.push('tnt')
  }
  const safeCount = totalCells - preset.mines
  const diamondCount = Math.max(1, Math.round(safeCount * 0.12))
  const goldCount = Math.max(1, Math.round(safeCount * 0.33))
  const ironCount = Math.max(0, safeCount - diamondCount - goldCount)
  for (let i = 0; i < diamondCount && board.length < totalCells; i += 1) board.push('diamond')
  for (let i = 0; i < goldCount && board.length < totalCells; i += 1) board.push('gold')
  for (let i = 0; i < ironCount && board.length < totalCells; i += 1) board.push('iron')
  while (board.length < totalCells) board.push('iron')

  for (let i = board.length - 1; i > 0; i -= 1) {
    const j = randomInt(i + 1)
    ;[board[i], board[j]] = [board[j], board[i]]
  }

  return {
    board,
    round: {
      economy_level: rules.economy.level,
      rtp_x10000: preset.rtp_x10000,
      round_id: newClientId(),
      payer_uuid: DEMO_PAYER_UUID,
      bet: stake,
      mines: preset.mines,
      min_safe: preset.min_safe,
      multiplier_x100: rules.mines.starting_x100,
      cashout: 0,
      status: 'active',
      outcome: null,
      payout: 0,
      balance: balance - stake,
      revealed: [],
    },
  }
}

export function demoRevealMines(
  state: DemoMinesState,
  cell: number,
  rules: MinigameRules,
): DemoMinesState {
  if (state.round.status !== 'active') return state
  if (state.round.revealed.some((c) => c.cell === cell)) return state
  const content = state.board[cell]
  if (!content) return state

  if (content === 'tnt') {
    return {
      board: state.board,
      round: {
        ...state.round,
        status: 'settled',
        outcome: 'lost',
        payout: 0,
        cashout: 0,
        revealed: state.board.map((c, idx) => ({ cell: idx, content: c })),
      },
    }
  }

  const preset =
    rules.mines.presets.find((p) => p.mines === state.round.mines) ?? rules.mines.presets[0]
  const boost =
    content === 'diamond'
      ? preset.boost_diamond
      : content === 'gold'
        ? preset.boost_gold
        : preset.boost_iron
  const multiplier_x100 = state.round.multiplier_x100 + boost
  const cashout = Math.floor((state.round.bet * multiplier_x100) / 100)
  const revealed = [...state.round.revealed, { cell, content }]
  const safeTotal = state.board.length - state.round.mines
  if (revealed.length >= safeTotal) {
    return {
      board: state.board,
      round: {
        ...state.round,
        multiplier_x100,
        cashout,
        status: 'settled',
        outcome: 'paid',
        payout: cashout,
        balance: state.round.balance + cashout,
        revealed: state.board.map((c, idx) => ({ cell: idx, content: c })),
      },
    }
  }

  return {
    board: state.board,
    round: {
      ...state.round,
      multiplier_x100,
      cashout,
      revealed,
    },
  }
}

export function demoCashOutMines(state: DemoMinesState): DemoMinesState {
  if (state.round.status !== 'active') return state
  const payout = state.round.cashout
  return {
    board: state.board,
    round: {
      ...state.round,
      status: 'settled',
      outcome: 'paid',
      payout,
      balance: state.round.balance + payout,
      revealed: state.board.map((c, idx) => ({ cell: idx, content: c })),
    },
  }
}

function rollDemoPickaxeTier(): PickaxeTier {
  const r = randomInt(100)
  if (r < 45) return 'wooden'
  if (r < 75) return 'stone'
  if (r < 93) return 'iron'
  return 'diamond'
}

export function demoPlayMinefall(
  rules: MinigameRules,
  bet: number,
  mode: MinefallMode,
  bonusTier: PickaxeTier | undefined,
  balance: number,
  pityStreak: number,
): MinefallRound {
  const stake = Math.floor(bet)
  const buyMult =
    mode === 'bonus_buy' && bonusTier
      ? (rules.minefall?.pickaxes?.find((p) => p.id === bonusTier)?.buy_multiplier_x100 ??
        PICKAXE_CONFIGS[bonusTier].buyMultiplierX100)
      : 100
  const cost = mode === 'bonus_buy' && bonusTier ? Math.floor((stake * buyMult) / 100) : stake
  if (stake < rules.min_bet || cost > balance) {
    throw new Error('Invalid demo Minefall bet')
  }

  let reel_outcome: ReelOutcome = 'cross'
  if (mode === 'bonus_buy' && bonusTier) {
    reel_outcome = bonusTier
  } else if (pityStreak + 1 >= MINEFALL_PITY_LIMIT || randomInt(100) < 35) {
    reel_outcome = rollDemoPickaxeTier()
  }

  if (reel_outcome === 'cross') {
    return {
      economy_level: rules.economy.level,
      rtp_x10000: rules.minefall?.rtp_x10000 ?? 9400,
      round_id: newClientId(),
      bet: cost,
      base_bet: stake,
      mode,
      reel_outcome: 'cross',
      pity_streak: pityStreak + 1,
      seed: 0,
      final_pickaxe: null,
      ores_collected: {},
      multiplier_x100: 0,
      payout: 0,
      balance: balance - cost,
      max_depth: 0,
      hits: 0,
      tnt_blasts: 0,
      workbenches: 0,
      arrows: 0,
    }
  }

  const seed = randomSeedU32()
  const sim = runMinefallSimToCompletion(reel_outcome, seed, rules.economy.level)
  const multiplier_x100 = sim.multiplierX100
  const payout = Math.floor((stake * multiplier_x100) / 100)
  return {
    economy_level: rules.economy.level,
    rtp_x10000: rules.minefall?.rtp_x10000 ?? 9400,
    round_id: newClientId(),
    bet: cost,
    base_bet: stake,
    mode,
    reel_outcome,
    pity_streak: 0,
    seed,
    final_pickaxe: sim.pickaxe,
    ores_collected: { ...sim.oresCollected },
    multiplier_x100,
    payout,
    balance: balance - cost + payout,
    max_depth: sim.maxDepth,
    hits: sim.hits,
    tnt_blasts: sim.tntBlasts,
    workbenches: sim.workbenches,
    arrows: sim.arrows,
  }
}
