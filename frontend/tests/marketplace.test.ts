import { describe, it } from 'node:test'
import assert from 'node:assert/strict'
import {
  classifyMarketListing,
  effectiveListingPrice,
  filterAndSortListings,
  formatEconomyReason,
} from '../src/lib/marketplace.ts'
import type { MarketListing } from '../src/lib/api.ts'

function makeListing(
  id: string,
  key: string,
  displayName: string | null,
  unitPrice: number | null,
  lotPrice: number | null,
): MarketListing {
  return {
    id,
    seller: 'Steve',
    mine: false,
    item: {
      key,
      amount: 1,
      damage: null,
      max_damage: null,
      display_name: displayName,
      enchantments: {},
      icon: null,
      fingerprint: null,
    },
    quantity: 1,
    remaining: 1,
    unit_price: unitPrice,
    lot_price: lotPrice,
    commission_bps: 500,
    gross_sold: 0,
    fee_paid: 0,
    status: 'active',
  }
}

describe('marketplace helpers', () => {
  it('classifies listings by item kind and custom realm name', () => {
    assert.equal(classifyMarketListing(makeListing('1', 'minecraft:raw_copper', '§6[Tier 1 Fuel: Ember Shard]', 10, null)), 'fuel')
    assert.equal(classifyMarketListing(makeListing('2', 'minecraft:lodestone', '§6§l[Protection Core]', 500, null)), 'fuel')
    assert.equal(classifyMarketListing(makeListing('3', 'minecraft:diamond_pickaxe', null, 120, null)), 'tools')
    assert.equal(classifyMarketListing(makeListing('4', 'minecraft:netherite_chestplate', null, null, 800)), 'armor')
    assert.equal(classifyMarketListing(makeListing('5', 'minecraft:diamond', null, 30, null)), 'blocks')
    assert.equal(classifyMarketListing(makeListing('6', 'minecraft:golden_apple', null, 50, null)), 'other')
  })

  it('filters by category and sorts stably by price', () => {
    const a = makeListing('a', 'minecraft:diamond_sword', null, 300, null)
    const b = makeListing('b', 'minecraft:iron_pickaxe', null, 50, null)
    const c = makeListing('c', 'minecraft:stone_axe', null, null, 50)
    const d = makeListing('d', 'minecraft:diamond', null, 25, null)

    assert.equal(effectiveListingPrice(a), 300)
    assert.equal(effectiveListingPrice(c), 50)

    const toolsAsc = filterAndSortListings([a, b, c, d], 'tools', 'price_asc')
    assert.deepEqual(toolsAsc.map((x) => x.id), ['b', 'c', 'a'])

    const allDesc = filterAndSortListings([a, b, c, d], 'all', 'price_desc')
    assert.deepEqual(allDesc.map((x) => x.id), ['a', 'b', 'c', 'd'])

    const allNewest = filterAndSortListings([a, b, c, d], 'all', 'newest')
    assert.deepEqual(allNewest.map((x) => x.id), ['a', 'b', 'c', 'd'])
  })

  it('formats known and unknown economy ledger reasons', () => {
    assert.equal(formatEconomyReason('market_sale'), 'Marketplace Sale')
    assert.equal(formatEconomyReason('minigame_payout'), 'Minigame Payout')
    assert.equal(formatEconomyReason('custom_event_bonus'), 'Custom Event Bonus')
  })
})
