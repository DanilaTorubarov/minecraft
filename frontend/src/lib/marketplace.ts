import { translate, type Locale } from './i18n.ts'

// The server filters and sorts, over every page: see `marketplace` in src/market.rs.
export type MarketCategory = 'all' | 'fuel' | 'tools' | 'armor' | 'blocks' | 'other'
export type MarketSort = 'newest' | 'price_asc' | 'price_desc'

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
  head_dropped: 'market.reason.head_dropped',
  head_claimed: 'market.reason.head_claimed',
  head_returned: 'market.reason.head_returned',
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
