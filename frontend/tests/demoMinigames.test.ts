import assert from 'node:assert/strict'
import test from 'node:test'
import {
  DEMO_INITIAL_BALANCE,
  demoCashOutMines,
  demoPlayMinefall,
  demoRevealMines,
  demoSpinLuckyChest,
  demoStartMines,
} from '../src/lib/demoMinigames.ts'
import type { MinigameRules } from '../src/lib/minigames.ts'

const RULES: MinigameRules = {
  economy: { level: 0, commission_bps: 500, target_per_player: 1000 },
  min_bet: 1,
  max_bet: null,
  chest: {
    symbols: [
      { id: 'diamond', triple_x100: 1500, pair_x100: 300 },
      { id: 'heart_of_the_sea', triple_x100: 800, pair_x100: 200 },
      { id: 'trident', triple_x100: 500, pair_x100: 150 },
    ],
    single_diamond_x100: 100,
    triple_chance_x10000: 400,
    pair_chance_x10000: 2000,
    single_diamond_chance_x10000: 1500,
    rtp_x10000: 9180,
  },
  mines: {
    cells: 25,
    min_safe: 1,
    starting_x100: 100,
    presets: [
      {
        mines: 5,
        min_safe: 1,
        boost_iron: 20,
        boost_gold: 35,
        boost_diamond: 60,
        rtp_x10000: 9400,
        ore_adjustment: 'none',
        ore_adjustment_chance_x10000: 0,
      },
    ],
  },
  minefall: {
    grid_cols: 10,
    grid_rows: 600,
    rtp_x10000: 9400,
    pity_limit: 7,
    pickaxes: [
      { id: 'wooden', name: 'Wooden', durability: 100, buy_multiplier_x100: 299, description: '' },
      { id: 'stone', name: 'Stone', durability: 150, buy_multiplier_x100: 565, description: '' },
      { id: 'iron', name: 'Iron', durability: 200, buy_multiplier_x100: 844, description: '' },
      { id: 'diamond', name: 'Diamond', durability: 400, buy_multiplier_x100: 1050, description: '' },
    ],
    blocks: [],
  },
}

test('demoSpinLuckyChest conserves balance arithmetic', () => {
  const spin = demoSpinLuckyChest(RULES, 100, DEMO_INITIAL_BALANCE)
  assert.equal(spin.reels.length, 3)
  assert.equal(spin.balance, DEMO_INITIAL_BALANCE - spin.bet + spin.payout)
})

test('demo Minesweeper start, reveal, and cashout work without a backend', () => {
  const started = demoStartMines(RULES, 200, 5, DEMO_INITIAL_BALANCE)
  assert.equal(started.round.status, 'active')
  assert.equal(started.round.balance, DEMO_INITIAL_BALANCE - 200)
  assert.equal(started.board.length, 25)
  assert.equal(started.board.filter((c) => c === 'tnt').length, 5)

  const safeIdx = started.board.findIndex((c) => c !== 'tnt')
  const afterSafe = demoRevealMines(started, safeIdx, RULES)
  assert.equal(afterSafe.round.status, 'active')
  assert.ok(afterSafe.round.cashout > 0)

  const cashed = demoCashOutMines(afterSafe)
  assert.equal(cashed.round.status, 'settled')
  assert.equal(cashed.round.outcome, 'paid')
  assert.equal(cashed.round.balance, afterSafe.round.balance + cashed.round.payout)

  const tntIdx = started.board.findIndex((c) => c === 'tnt')
  const boom = demoRevealMines(started, tntIdx, RULES)
  assert.equal(boom.round.status, 'settled')
  assert.equal(boom.round.outcome, 'lost')
  assert.equal(boom.round.payout, 0)
})

test('demoPlayMinefall honors pity limit and bonus buy mode', () => {
  const pity = demoPlayMinefall(RULES, 100, 'spin', undefined, DEMO_INITIAL_BALANCE, 6)
  assert.notEqual(pity.reel_outcome, 'cross')
  assert.equal(pity.pity_streak, 0)
  assert.equal(pity.balance, DEMO_INITIAL_BALANCE - pity.bet + pity.payout)

  const bonus = demoPlayMinefall(RULES, 50, 'bonus_buy', 'wooden', DEMO_INITIAL_BALANCE, 2)
  assert.equal(bonus.reel_outcome, 'wooden')
  assert.ok(bonus.final_pickaxe !== null)
  assert.equal(bonus.balance, DEMO_INITIAL_BALANCE - bonus.bet + bonus.payout)
})
