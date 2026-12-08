import type { MarketListing } from './api'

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

const REASON_LABELS: Record<string, string> = {
  quest_reward: 'Quest Reward',
  daily_quest: 'Daily Quest',
  starter_quest: 'Starter Quest',
  market_buy: 'Marketplace Purchase',
  market_sale: 'Marketplace Sale',
  market_gift: 'Marketplace Gift Parcel',
  mail_send: 'Mail Parcel Sent',
  mail_claim: 'Mail Parcel Claimed',
  mail_cancel: 'Mail Parcel Cancelled',
  bank_deposit: 'Web Bank Deposit',
  bank_withdraw: 'Web Bank Withdrawal',
  web_bank_deposit: 'Web Bank Deposit',
  web_bank_withdraw: 'Web Bank Withdrawal',
  minigame_bet: 'Minigame Stake',
  minigame_win: 'Minigame Payout',
  minigame_payout: 'Minigame Payout',
  private_buy: 'Protection Core Purchase',
  raid_buy: 'Raid Siege Purchase',
  clan_create: 'Clan Creation',
  clan_bank: 'Clan Treasury Transfer',
  service_repair: 'Equipment Repair',
  service_travel: 'Travel Service',
  admin_balance_adjustment: 'Admin Adjustment',
  administrative_adjustment: 'Admin Adjustment',
  admin_adjustment: 'Admin Adjustment',
}

export function formatEconomyReason(reason: string): string {
  const normalized = reason.trim().toLowerCase()
  if (normalized in REASON_LABELS) {
    return REASON_LABELS[normalized]
  }
  if (!normalized) return 'Transaction'
  return normalized
    .split(/[_-]+/)
    .filter(Boolean)
    .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
    .join(' ')
}
