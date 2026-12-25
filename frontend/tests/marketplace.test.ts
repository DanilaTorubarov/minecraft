import { describe, it } from 'node:test'
import assert from 'node:assert/strict'
import {
  buildPriceChartGeometry,
  formatEconomyReason,
} from '../src/lib/marketplace.ts'

describe('marketplace helpers', () => {
  it('formats known and unknown economy ledger reasons', () => {
    assert.equal(formatEconomyReason('market_sale'), 'Marketplace Sale')
    assert.equal(formatEconomyReason('minigame_payout'), 'Minigame Payout')
    assert.equal(formatEconomyReason('custom_event_bonus'), 'Custom Event Bonus')
  })

  it('computes price chart geometry for empty, flat, and trending series', () => {
    const empty = buildPriceChartGeometry([])
    assert.equal(empty.coords.length, 0)
    assert.equal(empty.polyline, '')

    const flat = buildPriceChartGeometry([
      { day: '2026-12-09', avg_unit_price: 50, volume: 100, trades: 2 },
      { day: '2026-12-10', avg_unit_price: 50, volume: 150, trades: 3 },
    ], 100, 50, 10)
    assert.equal(flat.coords.length, 2)
    assert.equal(flat.minPrice, 50)
    assert.equal(flat.maxPrice, 50)
    assert.equal(flat.coords[0].y, flat.coords[1].y)

    const trending = buildPriceChartGeometry([
      { day: '2026-12-08', avg_unit_price: 10, volume: 20, trades: 1 },
      { day: '2026-12-10', avg_unit_price: 30, volume: 60, trades: 2 },
    ], 120, 60, 10)
    assert.equal(trending.minPrice, 10)
    assert.equal(trending.maxPrice, 30)
    assert.ok(trending.coords[1].y < trending.coords[0].y)
    assert.ok(trending.areaPath.startsWith('M '))
  })
})
