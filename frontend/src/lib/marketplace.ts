import type { MarketListing } from './api.ts'
import { translate, type Locale } from './i18n.ts'

export type MarketCategory = 'all' | 'fuel' | 'tools' | 'armor' | 'blocks' | 'other'
export type MarketSort = 'newest' | 'price_asc' | 'price_desc'

export function classifyMarketListing(listing: Pick<MarketListing, 'item'>): Exclude<MarketCategory, 'all'> {
  const key = (listing.item.key ?? '').toLowerCase()
  const name = (listing.item.display_name ?? '').toLowerCase()

  if (
    name.includes('protection core') ||
    name.includes('ember shard') ||
    name.includes('cobalt crystal') ||
    name.includes('crimson core') ||
    name.includes('astral void crystal') ||
    name.includes('tier 1 fuel') ||
    name.includes('tier 2 fuel') ||
    name.includes('tier 3 fuel') ||
    name.includes('tier 4 fuel') ||
    name.includes('raid tnt') ||
    name.includes('breach charge') ||
    name.includes('ядро привата') ||
    name.includes('угольный осколок') ||
    name.includes('кобальтовый кристалл') ||
    name.includes('багровое ядро') ||
    name.includes('астральный кристалл пустоты') ||
    name.includes('кристалл пустоты') ||
    name.includes('топливо 1 ур') ||
    name.includes('топливо 2 ур') ||
    name.includes('топливо 3 ур') ||
    name.includes('топливо 4 ур') ||
    name.includes('рейдовый динамит') ||
    name.includes('пробивной заряд') ||
    key === 'minecraft:lodestone' ||
    key === 'minecraft:echo_shard' ||
    key === 'minecraft:prismarine_crystals' ||
    key === 'minecraft:tnt'
  ) {
    return 'fuel'
  }

  if (
    key.endsWith('_sword') ||
    key.endsWith('_pickaxe') ||
    key.endsWith('_axe') ||
    key.endsWith('_shovel') ||
    key.endsWith('_hoe') ||
    key === 'minecraft:bow' ||
    key === 'minecraft:crossbow' ||
    key === 'minecraft:trident' ||
    key === 'minecraft:mace' ||
    key === 'minecraft:fishing_rod' ||
    key === 'minecraft:shears' ||
    key === 'minecraft:flint_and_steel'
  ) {
    return 'tools'
  }

  if (
    key.endsWith('_helmet') ||
    key.endsWith('_chestplate') ||
    key.endsWith('_leggings') ||
    key.endsWith('_boots') ||
    key === 'minecraft:shield' ||
    key === 'minecraft:elytra' ||
    key === 'minecraft:turtle_helmet'
  ) {
    return 'armor'
  }

  if (
    key.includes('_ore') ||
    key.endsWith('_ingot') ||
    key.endsWith('_log') ||
    key.endsWith('_planks') ||
    key.startsWith('minecraft:raw_') ||
    key === 'minecraft:diamond' ||
    key === 'minecraft:emerald' ||
    key === 'minecraft:coal' ||
    key === 'minecraft:charcoal' ||
    key === 'minecraft:redstone' ||
    key === 'minecraft:lapis_lazuli' ||
    key === 'minecraft:quartz' ||
    key === 'minecraft:amethyst_shard' ||
    key === 'minecraft:obsidian' ||
    key === 'minecraft:crying_obsidian' ||
    key === 'minecraft:stone' ||
    key === 'minecraft:cobblestone' ||
    key === 'minecraft:deepslate' ||
    key === 'minecraft:netherite_scrap' ||
    key === 'minecraft:ancient_debris'
  ) {
    return 'blocks'
  }

  return 'other'
}

export function effectiveListingPrice(listing: Pick<MarketListing, 'unit_price' | 'lot_price'>): number {
  if (listing.unit_price !== null) return listing.unit_price
  if (listing.lot_price !== null) return listing.lot_price
  return Number.MAX_SAFE_INTEGER
}

export function filterAndSortListings(
  listings: readonly MarketListing[],
  category: MarketCategory,
  sort: MarketSort,
): MarketListing[] {
  const filtered = category === 'all'
    ? [...listings]
    : listings.filter((listing) => classifyMarketListing(listing) === category)

  if (sort === 'newest') {
    return filtered
  }

  return filtered
    .map((listing, idx) => ({ listing, idx, price: effectiveListingPrice(listing) }))
    .sort((a, b) => {
      if (a.price !== b.price) {
        return sort === 'price_asc' ? a.price - b.price : b.price - a.price
      }
      return a.idx - b.idx
    })
    .map((entry) => entry.listing)
}

const REASON_KEYS: Record<string, string> = {
  quest_reward: 'market.reason.quest_reward',
  daily_quest: 'market.reason.daily_quest',
  starter_quest: 'market.reason.starter_quest',
  market_buy: 'market.reason.market_buy',
  market_sale: 'market.reason.market_sale',
  market_gift: 'market.reason.market_gift',
  mail_send: 'market.reason.mail_send',
  mail_claim: 'market.reason.mail_claim',
  mail_cancel: 'market.reason.mail_cancel',
  bank_deposit: 'market.reason.bank_deposit',
  bank_withdraw: 'market.reason.bank_withdraw',
  web_bank_deposit: 'market.reason.bank_deposit',
  web_bank_withdraw: 'market.reason.bank_withdraw',
  minigame_bet: 'market.reason.minigame_bet',
  minigame_win: 'market.reason.minigame_payout',
  minigame_payout: 'market.reason.minigame_payout',
  private_buy: 'market.reason.private_buy',
  raid_buy: 'market.reason.raid_buy',
  clan_create: 'market.reason.clan_create',
  clan_bank: 'market.reason.clan_bank',
  service_repair: 'market.reason.service_repair',
  service_travel: 'market.reason.service_travel',
  admin_balance_adjustment: 'market.reason.admin_adjustment',
  administrative_adjustment: 'market.reason.admin_adjustment',
  admin_adjustment: 'market.reason.admin_adjustment',
}

export function formatEconomyReason(reason: string, locale: Locale = 'en'): string {
  const normalized = reason.trim().toLowerCase()
  if (normalized in REASON_KEYS) {
    return translate(locale, REASON_KEYS[normalized])
  }
  if (!normalized) return translate(locale, 'market.reason.fallback')
  return normalized
    .split(/[_-]+/)
    .filter(Boolean)
    .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
    .join(' ')
}

export type PriceChartCoord = {
  x: number
  y: number
  day: string
  avgUnitPrice: number
  volume: number
  trades: number
}

export type PriceChartGeometry = {
  coords: PriceChartCoord[]
  polyline: string
  areaPath: string
  minPrice: number
  maxPrice: number
}

export function buildPriceChartGeometry(
  points: readonly { day: string; avg_unit_price: number; volume: number; trades: number }[],
  width = 480,
  height = 140,
  padding = 14,
): PriceChartGeometry {
  if (points.length === 0) {
    return { coords: [], polyline: '', areaPath: '', minPrice: 0, maxPrice: 0 }
  }
  const prices = points.map((p) => p.avg_unit_price)
  const minPrice = Math.min(...prices)
  const maxPrice = Math.max(...prices)
  const span = maxPrice - minPrice
  const innerW = Math.max(1, width - padding * 2)
  const innerH = Math.max(1, height - padding * 2)

  const coords: PriceChartCoord[] = points.map((p, idx) => {
    const x = points.length === 1
      ? padding + innerW / 2
      : padding + (idx / (points.length - 1)) * innerW
    const ratio = span === 0 ? 0.5 : (p.avg_unit_price - minPrice) / span
    const y = padding + (1 - ratio) * innerH
    return {
      x: Number(x.toFixed(1)),
      y: Number(y.toFixed(1)),
      day: p.day,
      avgUnitPrice: p.avg_unit_price,
      volume: p.volume,
      trades: p.trades,
    }
  })

  const polyline = coords.map((c) => `${c.x},${c.y}`).join(' ')
  const bottomY = Number((height - padding).toFixed(1))
  const areaPath = coords.length === 1
    ? ''
    : `M ${coords[0].x} ${bottomY} L ${coords.map((c) => `${c.x} ${c.y}`).join(' L ')} L ${coords[coords.length - 1].x} ${bottomY} Z`

  return { coords, polyline, areaPath, minPrice, maxPrice }
}
