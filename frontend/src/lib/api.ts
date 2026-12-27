import type { MarketCategory, MarketSort } from './marketplace.ts'
import type { GameRules } from './rules.ts'
import type { ChestSpin, MinesRound, MinigameRules, MinefallMode, MinefallRound, PickaxeTier } from './minigames'
import { getAppLocale, intlLocale, type Locale } from './i18n.ts'

export type Me = {
  id: number
  displayed_nickname: string
  email: string
  login_displayed: string
  is_admin?: boolean
  is_moderator?: boolean
  is_full_admin?: boolean
  bank_coins?: number
  locale?: Locale
  avatar_url?: string | null
  bio?: string
}

export type LinkedAccount = {
  uuid: string
  username: string
  linked_at: string
}

export type AccountStats = {
  play_seconds: number
  blocks_placed: number
  blocks_broken: number
  mobs_killed: number
  deaths: number
  /** hundredths of a block; 100 = 1 block */
  distance_cm: number
  items_crafted: number
  fish_caught: number
  /** hundredths of a heart; 100 = 1 heart */
  damage_dealt: number
  damage_taken: number
  logins: number
  items_picked_up: number
  items_enchanted: number
  tools_broken: number
  animals_bred: number
  times_slept: number
  advancements: number
  ores_mined: number
  logs_chopped: number
  foraged_items: number
  crops_harvested: number
  crops_planted: number
  sheep_sheared: number
  honey_collected: number
  composter_used: number
  fishing_treasures: number
  fishing_junk: number
  jumps: number
  food_eaten: number
  items_smelted: number
  villager_trades: number
  raids_won: number
  first_seen_at: string
  last_seen_at: string
}

export type StatsAccount = {
  skin_hash: string | null
  coins: number
  uuid: string
  username: string
  linked_at: string
  /** null when the game server has not reported activity for this UUID yet */
  stats: AccountStats | null
}

export type StatsSummary = {
  coins: number
  accounts: number
  accounts_with_stats: number
  play_seconds: number
  blocks_placed: number
  blocks_broken: number
  mobs_killed: number
  deaths: number
  /** hundredths of a block; 100 = 1 block */
  distance_cm: number
  items_crafted: number
  fish_caught: number
  /** hundredths of a heart; 100 = 1 heart */
  damage_dealt: number
  damage_taken: number
  logins: number
  items_picked_up: number
  items_enchanted: number
  tools_broken: number
  animals_bred: number
  times_slept: number
  advancements: number
  ores_mined: number
  logs_chopped: number
  foraged_items: number
  crops_harvested: number
  crops_planted: number
  sheep_sheared: number
  honey_collected: number
  composter_used: number
  fishing_treasures: number
  fishing_junk: number
  jumps: number
  food_eaten: number
  items_smelted: number
  villager_trades: number
  raids_won: number
}

export type StatsView = {
  accounts: StatsAccount[]
  summary: StatsSummary
  bank_coins?: number
}

export type LinkCode = {
  code: string
  expires_in: number
}

export type Registration = {
  displayed_nickname: string
  login: string
  email: string
  password: string
  locale?: Locale
  consent_accepted: boolean
}

/**
 * Every failure the UI has to talk about is either an HTTP status or "the request
 * never left the browser", so both travel as one error carrying a status. Status
 * `0` means the fetch itself was rejected and the server never answered.
 */
export class ApiError extends Error {
  readonly status: number

  constructor(status: number) {
    super(`api ${status}`)
    this.name = 'ApiError'
    this.status = status
  }
}

/** The two failures every form shares, before a page adds its own statuses. */
export function sharedMessage(status: number, locale: Locale = getAppLocale()): string | null {
  if (status === 0) {
    return locale === 'ru'
      ? 'Не удалось связаться с сервером. Проверьте подключение и попробуйте снова.'
      : 'Could not reach the server. Check your connection and try again.'
  }
  if (status === 429) {
    return locale === 'ru'
      ? 'Слишком много попыток. Подождите минуту и попробуйте снова.'
      : 'Too many attempts from here. Wait a minute, then try again.'
  }
  return null
}

async function send(method: string, path: string, body?: unknown, extraHeaders?: Record<string, string>): Promise<Response> {
  try {
    const headers: Record<string, string> = { ...(extraHeaders ?? {}) }
    if (body !== undefined) headers['Content-Type'] = 'application/json'
    return await fetch(path, {
      method,
      credentials: 'same-origin',
      headers: Object.keys(headers).length > 0 ? headers : undefined,
      body: body === undefined ? undefined : JSON.stringify(body),
    })
  } catch {
    throw new ApiError(0)
  }
}

/** The current account, or null when there is no usable session. */
export async function getMe(): Promise<Me | null> {
  const response = await send('GET', '/api/me')
  if (response.status === 401) {
    return null
  }
  if (!response.ok) {
    throw new ApiError(response.status)
  }
  return (await response.json()) as Me
}

export async function setMyLocale(locale: Locale): Promise<void> {
  const response = await send('POST', '/api/me/locale', { locale })
  if (!response.ok) {
    throw new ApiError(response.status)
  }
}

export async function logIn(identifier: string, password: string): Promise<void> {
  const response = await send('POST', '/api/login', { identifier, password })
  if (!response.ok) {
    throw new ApiError(response.status)
  }
}

export type RegistrationChallenge = { challenge: string; expires_in: number; email_delivery: 'preview' | 'smtp' | 'unavailable' }

export async function register(input: Registration): Promise<RegistrationChallenge> {
  const response = await send('POST', '/api/register', {
    ...input,
    locale: input.locale ?? getAppLocale(),
  })
  if (response.status !== 202) throw new ApiError(response.status)
  return await response.json() as RegistrationChallenge
}

export async function deleteMyAccount(password: string): Promise<void> {
  const response = await send('DELETE', '/api/me', { password })
  if (!response.ok) throw new ApiError(response.status)
}

export async function confirmRegistration(challenge: string, code: string): Promise<void> {
  const response = await send('POST', '/api/register/confirm', { challenge, code })
  if (!response.ok) throw new ApiError(response.status)
}

export async function startPasswordReset(identifier: string): Promise<RegistrationChallenge> {
  const response = await send('POST', '/api/password-reset/start', { identifier })
  if (response.status !== 202) throw new ApiError(response.status)
  return await response.json() as RegistrationChallenge
}

export async function confirmPasswordReset(
  challenge: string,
  code: string,
  new_password?: string,
): Promise<void> {
  const payload = new_password ? { challenge, code, new_password } : { challenge, code }
  const response = await send('POST', '/api/password-reset/confirm', payload)
  if (!response.ok) throw new ApiError(response.status)
}

export async function logOut(): Promise<void> {
  const response = await send('POST', '/api/logout')
  if (!response.ok) {
    throw new ApiError(response.status)
  }
}

export async function listLinks(): Promise<LinkedAccount[]> {
  const response = await send('GET', '/api/link')
  if (!response.ok) {
    throw new ApiError(response.status)
  }
  const body = (await response.json()) as { accounts: LinkedAccount[] }
  return body.accounts
}

export type SecurityView = { email_verified: boolean; email_delivery: 'preview' | 'smtp' | 'unavailable' }

export async function getSecurity(): Promise<SecurityView> {
  const response = await send('GET', '/api/security')
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as SecurityView
}

export async function changePassword(current_password: string, new_password: string): Promise<void> {
  const response = await send('POST', '/api/security/password', { current_password, new_password })
  if (!response.ok) throw new ApiError(response.status)
}

export async function requestEmailConfirmation(current_password: string, new_email: string): Promise<void> {
  const response = await send('POST', '/api/security/email', { current_password, new_email })
  if (!response.ok) throw new ApiError(response.status)
}

export async function confirmEmail(token: string): Promise<void> {
  const response = await send('POST', '/api/security/email/confirm', { token })
  if (!response.ok) throw new ApiError(response.status)
}

export async function getStats(): Promise<StatsView> {
  const response = await send('GET', '/api/stats')
  if (!response.ok) {
    throw new ApiError(response.status)
  }
  return (await response.json()) as StatsView
}

export async function startLink(): Promise<LinkCode> {
  const response = await send('POST', '/api/link/start')
  if (!response.ok) {
    throw new ApiError(response.status)
  }
  return (await response.json()) as LinkCode
}

export async function unlink(uuid: string): Promise<void> {
  const response = await send('DELETE', `/api/link/${encodeURIComponent(uuid)}`)
  if (!response.ok) {
    throw new ApiError(response.status)
  }
}

export type McPasswordResetQueued = {
  id: number
  uuid: string
  username: string
  status: string
}

export async function startMcPasswordReset(uuid: string, password: string): Promise<RegistrationChallenge> {
  const response = await send('POST', `/api/link/${encodeURIComponent(uuid)}/reset-password/start`, { password })
  if (!response.ok) {
    throw new ApiError(response.status)
  }
  return (await response.json()) as RegistrationChallenge
}

export async function confirmMcPasswordReset(
  uuid: string,
  challenge: string,
  code: string,
): Promise<McPasswordResetQueued> {
  const response = await send('POST', `/api/link/${encodeURIComponent(uuid)}/reset-password/confirm`, {
    challenge,
    code,
  })
  if (!response.ok) {
    throw new ApiError(response.status)
  }
  return (await response.json()) as McPasswordResetQueued
}

export type DiscordAccount = {
  discord_id: string
  discord_username: string
  linked_at: string
}

export type DiscordLinkStatus = {
  enabled?: boolean
  oauth_enabled: boolean
  account: DiscordAccount | null
}

export async function getDiscordLink(): Promise<DiscordLinkStatus> {
  const response = await send('GET', '/api/discord/link')
  if (!response.ok) {
    throw new ApiError(response.status)
  }
  return (await response.json()) as DiscordLinkStatus
}

export async function startDiscordOAuth(): Promise<{ url: string }> {
  const response = await send('POST', '/api/discord/oauth/start')
  if (!response.ok) {
    throw new ApiError(response.status)
  }
  return (await response.json()) as { url: string }
}

export async function unlinkDiscord(): Promise<void> {
  const response = await send('DELETE', '/api/discord/link')
  if (!response.ok) {
    throw new ApiError(response.status)
  }
}

export type TelegramAccount = {
  telegram_id: number
  telegram_username: string
  linked_at: string
}

export type TelegramLinkStatus = {
  bot_username: string | null
  account: TelegramAccount | null
}

export type TelegramLinkCode = {
  code: string
  expires_in: number
  deep_link: string | null
}

export async function getTelegramLink(): Promise<TelegramLinkStatus> {
  const response = await send('GET', '/api/telegram/link')
  if (!response.ok) {
    throw new ApiError(response.status)
  }
  return (await response.json()) as TelegramLinkStatus
}

export async function startTelegramLink(): Promise<TelegramLinkCode> {
  const response = await send('POST', '/api/telegram/link/start')
  if (!response.ok) {
    throw new ApiError(response.status)
  }
  return (await response.json()) as TelegramLinkCode
}

export async function unlinkTelegram(): Promise<void> {
  const response = await send('DELETE', '/api/telegram/link')
  if (!response.ok) {
    throw new ApiError(response.status)
  }
}

/** `2026-10-15T21:04:11.123456Z` reads as `15 Oct 2026` / `15 окт. 2026 г.`. */
export function formatDate(value: string, locale: Locale = getAppLocale()): string {
  const parsed = new Date(value)
  if (Number.isNaN(parsed.getTime())) {
    return value
  }
  return parsed.toLocaleDateString(intlLocale(locale), {
    day: 'numeric',
    month: 'short',
    year: 'numeric',
  })
}

/**
 * Seconds as a compact duration: `2d 4h` / `2д 4ч`, `58m` / `58м`, or `45s` / `45с`. Whole units only, so
 * a play time never reads as a countdown or a fraction.
 */
export function formatDuration(totalSeconds: number, locale: Locale = 'en'): string {
  const safe = Math.max(0, Math.floor(totalSeconds))
  const days = Math.floor(safe / 86400)
  const hours = Math.floor((safe % 86400) / 3600)
  const minutes = Math.floor((safe % 3600) / 60)
  const seconds = safe % 60
  const dUnit = locale === 'ru' ? 'д' : 'd'
  const hUnit = locale === 'ru' ? 'ч' : 'h'
  const mUnit = locale === 'ru' ? 'м' : 'm'
  const sUnit = locale === 'ru' ? 'с' : 's'
  const parts: string[] = []
  if (days > 0) {
    parts.push(`${days}${dUnit}`)
  }
  if (hours > 0) {
    parts.push(`${hours}${hUnit}`)
  }
  if (minutes > 0) {
    parts.push(`${minutes}${mUnit}`)
  }
  if (parts.length === 0) {
    parts.push(`${seconds}${sUnit}`)
  }
  return parts.join(' ')
}

/** Seconds as `4:58`, so a countdown never reads as an ambiguous number. */
export function formatCountdown(seconds: number): string {
  const safe = Math.max(0, Math.floor(seconds))
  const minutes = Math.floor(safe / 60)
  return `${minutes}:${String(safe % 60).padStart(2, '0')}`
}

export type SkinView = {
  texture_hash: string | null
  model: 'classic' | 'slim'
  observed_at: string | null
  upload: { status: 'queued' | 'signing' | 'ready' | 'saved' | 'failed'; error: string | null } | null
}

/** One inventory slot as the game holds it; null means the slot is empty. */
export type InventoryItem = {
  fingerprint: string | null
  /** registry key, e.g. `minecraft:diamond_sword` */
  key: string
  amount: number
  /** wear already taken; only present for damageable items, in a pair with max_damage */
  damage: number | null
  max_damage: number | null
  /** a renamed item's plain-text name, when the player renamed it */
  display_name: string | null
  /** enchantment key (without the `minecraft:` prefix for display) to level */
  enchantments: Record<string, number>
  /** data URL of the item texture from the server jar, or null when none is stored */
  icon: string | null
  /** optional container slot index (0..26 inside shulker boxes) */
  slot?: number | null
  /** nested contents reported for shulker boxes and bundles */
  contents?: InventoryItem[]
}

export type InventorySlot = InventoryItem | null

/**
 * The 41-slot layout the plugin reports: hotbar 0-8, main inventory 9-35,
 * armor (helmet, chest, legs, boots) 36-39, off hand 40.
 */
export type InventoryView = {
  marketplace: { id: string; status: 'pending' | 'active' | 'conflict' | 'closed' } | null
  deletion: { request_id: string; slot: number; status: 'pending' | 'deleted' | 'conflict' } | null
  username: string | null
  /** when the game server last reported this snapshot, or null when never */
  updated_at: string | null
  slots: InventorySlot[] | null
}

export type MarketListingInput = { expected_commission_bps: number; slot: number; fingerprint: string; quantity: number; unit_price: number | null; lot_price: number | null }
export type MarketListing = {
  id: string; seller: string; mine: boolean; item: NonNullable<InventorySlot>;
  commission_bps: number; gross_sold: number; fee_paid: number;
  quantity: number; remaining: number; unit_price: number | null; lot_price: number | null;
  status: 'pending' | 'active' | 'conflict' | 'closed'
}
export type MarketView = {
  commission_bps: number;
  next_cursor: string | null;
  listings: MarketListing[];
  deliveries: { id: string; username: string; quantity: number; status: 'pending' | 'done'; item: NonNullable<InventorySlot> }[]
}
export type MarketPurchase = { request_id: string; buyer_uuid: string; quantity: number; pricing: 'unit' | 'lot'; expected_total: number; expected_remaining: number }
async function marketWrite(path: string, body: unknown): Promise<void> {
  let response: Response
  try {
    response = await fetch(path, { method: 'POST', credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json', 'X-Marketplace': 'trade' }, body: JSON.stringify(body) })
  } catch { throw new ApiError(0) }
  if (!response.ok) throw new ApiError(response.status)
}
export type MarketQuote = { commission_bps: number; unit: { gross: number; fee: number; proceeds: number } | null; lot: { gross: number; fee: number; proceeds: number } | null }
export async function getMarketQuote(input: { quantity: number; unit_price: number | null; lot_price: number | null }): Promise<MarketQuote> {
  const response = await send('POST', '/api/marketplace/quote', input)
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as MarketQuote
}
export async function sendInventoryToMarket(uuid: string, body: MarketListingInput): Promise<void> {
  await marketWrite(`/api/players/${encodeURIComponent(uuid)}/inventory/marketplace`, body)
}
export async function getMarketplace(options: { mine?: boolean; q?: string; cursor?: string; category?: MarketCategory; sort?: MarketSort } = {}): Promise<MarketView> {
  const query = new URLSearchParams({ mine: String(options.mine ?? false), q: options.q ?? '', category: options.category ?? 'all', sort: options.sort ?? 'newest' })
  if (options.cursor) query.set('cursor', options.cursor)
  const response = await send('GET', `/api/marketplace?${query}`)
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as MarketView
}

export type MarketAnalyticsPeriod = '7d' | '30d' | 'all'

export type MarketAnalyticsSummary = {
  purchases_count: number
  total_spent: number
  sales_count: number
  total_earned: number
  total_commission: number
  net_earned: number
}

export type MarketTradeEntry = {
  id: string
  role: 'buy' | 'sell'
  item_key: string
  display_name: string | null
  icon: string | null
  quantity: number
  unit_price: number
  total: number
  commission: number
  counterparty: string
  created_at: string
}

export type MarketTopItem = {
  item_key: string
  display_name: string | null
  icon: string | null
  trades_count: number
  total_quantity: number
  total_volume: number
  avg_unit_price: number
  min_unit_price: number
  max_unit_price: number
  active_listings_count: number
}

export type MarketPricePoint = {
  day: string
  avg_unit_price: number
  volume: number
  trades: number
}

export type MarketAnalytics = {
  period: MarketAnalyticsPeriod
  summary: MarketAnalyticsSummary
  trades: MarketTradeEntry[]
  top_items: MarketTopItem[]
  selected_item_key: string | null
  price_series: MarketPricePoint[]
}

export async function getMarketplaceAnalytics(
  period: MarketAnalyticsPeriod = '30d',
  itemKey?: string | null,
): Promise<MarketAnalytics> {
  const query = new URLSearchParams({ period })
  if (itemKey) query.set('item_key', itemKey)
  const response = await send('GET', `/api/marketplace/analytics?${query}`)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as MarketAnalytics
}
export async function buyMarketListing(id: string, body: MarketPurchase): Promise<void> {
  await marketWrite(`/api/marketplace/${encodeURIComponent(id)}/buy`, body)
}
export async function cancelMarketListing(id: string): Promise<void> {
  await marketWrite(`/api/marketplace/${encodeURIComponent(id)}/cancel`, {})
}

export async function getPlayerInventory(uuid: string): Promise<InventoryView> {
  const response = await send('GET', `/api/players/${encodeURIComponent(uuid)}/inventory`)
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as InventoryView
}

export interface PrivateBlockView {
  id: string
  block_index: number
  world: string
  x: number
  y: number
  z: number
  placed: boolean
  radius: number
  size: number
  fuel_seconds: number
  fuel_tier: number
  tier_1_seconds?: number
  tier_2_seconds?: number
  tier_3_seconds?: number
  tier_4_seconds?: number
  members: string[]
  member_profiles?: { uuid: string; username: string }[]
  clan_can_build?: boolean
  clan_can_containers?: boolean
  cluster_primary_index?: number
  cluster_core_count?: number
  effective_fuel_seconds?: number
  effective_radius?: number
  effective_size?: number
  updated_at: string
}

export interface UpdatePrivateMembersResult {
  members: string[]
  member_profiles: { uuid: string; username: string }[]
  clan_can_build?: boolean
  clan_can_containers?: boolean
}

export interface DepositFuelResult {
  status?: 'pending' | 'applied'
  request_id?: string
  fuel_seconds: number
  fuel_tier: number
  tier_1_seconds?: number
  tier_2_seconds?: number
  tier_3_seconds?: number
  tier_4_seconds?: number
  radius: number
  size: number
  /** Crystals really taken: never more than fit. */
  amount?: number
  added_seconds: number
}

export interface WithdrawFuelResult {
  fuel_seconds: number
  fuel_tier: number
  tier_1_seconds: number
  tier_2_seconds: number
  tier_3_seconds: number
  tier_4_seconds: number
  radius: number
  size: number
  withdrawn_crystals: number
}

export async function getPlayerPrivates(uuid: string): Promise<PrivateBlockView[]> {
  const response = await send('GET', `/api/players/${encodeURIComponent(uuid)}/privates`)
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as PrivateBlockView[]
}

export async function depositPrivateFuel(uuid: string, blockIndex: number, slot: number, amount: number): Promise<DepositFuelResult> {
  const response = await send('POST', `/api/players/${encodeURIComponent(uuid)}/privates/${blockIndex}/fuel`, { slot, amount })
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as DepositFuelResult
}

export async function withdrawPrivateFuel(
  uuid: string,
  blockIndex: number,
  tier: number,
  amount = 1
): Promise<WithdrawFuelResult> {
  const response = await send('POST', `/api/players/${encodeURIComponent(uuid)}/privates/${blockIndex}/withdraw`, { tier, amount })
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as WithdrawFuelResult
}

export async function updatePrivateMembers(
  uuid: string,
  blockIndex: number,
  action: 'add' | 'remove',
  target: string,
): Promise<UpdatePrivateMembersResult> {
  const response = await send(
    'POST',
    `/api/players/${encodeURIComponent(uuid)}/privates/${blockIndex}/members`,
    { action, target },
  )
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as UpdatePrivateMembersResult
}

export async function updatePrivateClanAccess(
  uuid: string,
  blockIndex: number,
  input: { clan_can_build: boolean; clan_can_containers: boolean },
): Promise<{ clan_can_build: boolean; clan_can_containers: boolean }> {
  const response = await send(
    'PATCH',
    `/api/players/${encodeURIComponent(uuid)}/privates/${blockIndex}/clan-access`,
    input,
  )
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as { clan_can_build: boolean; clan_can_containers: boolean }
}
export async function getPlayerSkin(uuid: string): Promise<SkinView> {
  const response = await send('GET', `/api/players/${encodeURIComponent(uuid)}/skin`)
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as SkinView
}
export async function uploadPlayerSkin(uuid: string, file: File, model: 'classic' | 'slim'): Promise<void> {
  const data = new FormData()
  data.append('file', file)
  data.append('model', model)
  let response: Response
  try { response = await fetch(`/api/players/${encodeURIComponent(uuid)}/skin`, { method: 'POST', credentials: 'same-origin', headers: { 'X-Player-Skin': 'upload' }, body: data }) }
  catch { throw new ApiError(0) }
  if (!response.ok) throw new ApiError(response.status)
}

// --- Minigames -------------------------------------------------------------
//
// Every one of these speaks in the same coins as the game server and `/bal`. The
// browser never sends an outcome: it names the payer, the stake, the cell it
// wants open, or that it wants to cash out.

/** The server's paytable and stake limits. Public, and the same numbers it pays. */
export async function getGameRules(): Promise<GameRules> {
  const response = await send('GET', '/api/rules')
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as GameRules
}

export async function getMinigameRules(): Promise<MinigameRules> {
  const response = await send('GET', '/api/minigames/config')
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as MinigameRules
}

/** The full minigame state (active Minesweeper round + Falling Pickaxe pity streak). */
export async function getMinigameFullState(): Promise<{ active: MinesRound | null; minefall_miss_streak: number; minefall_pity_max_bet: number }> {
  const response = await send('GET', '/api/minigames/state')
  if (!response.ok) throw new ApiError(response.status)
  const body = await response.json() as { active: MinesRound | null; minefall_miss_streak?: number; minefall_pity_max_bet?: number }
  return {
    active: body.active ?? null,
    minefall_miss_streak: typeof body.minefall_miss_streak === 'number' ? body.minefall_miss_streak : 0,
    minefall_pity_max_bet: typeof body.minefall_pity_max_bet === 'number' ? body.minefall_pity_max_bet : 0,
  }
}

/** The Minesweeper round this user already paid for, so a reload resumes it. */
export async function getMinigameState(): Promise<MinesRound | null> {
  const full = await getMinigameFullState()
  return full.active
}

/**
 * Charges the stake and rolls the reels in one server-side transaction.
 * `client_id` identifies the spin rather than the round: sending it again after a
 * lost response returns the same spin and never charges twice.
 */
export async function spinChest(input: { uuid: string; bet: number; client_id: string; economy_level?: number }): Promise<ChestSpin> {
  const response = await send('POST', '/api/minigames/chest/spin', input)
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as ChestSpin
}

export async function startMines(input: { uuid: string; bet: number; mines: number; economy_level?: number }): Promise<MinesRound> {
  const response = await send('POST', '/api/minigames/mines/start', input)
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as MinesRound
}

/** Opening the same cell twice is not an error: the round comes back unchanged. */
export async function revealMines(roundId: string, cell: number): Promise<MinesRound> {
  const response = await send('POST', '/api/minigames/mines/reveal', { round_id: roundId, cell })
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as MinesRound
}

/** Repeating a successful cash-out returns the settled round and pays nothing more. */
export async function cashOutMines(roundId: string): Promise<MinesRound> {
  const response = await send('POST', '/api/minigames/mines/cashout', { round_id: roundId })
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as MinesRound
}

// --- Bank Endpoints ---------------------------------------------------------

export type BankTransferResponse = {
  pocket_coins: number
  bank_coins: number
}

export type BankLedgerEntry = {
  id: number
  player_uuid: string | null
  delta: number
  balance: number
  reason: string
  created_at: string
}

export async function depositBank(uuid: string, amount: number): Promise<BankTransferResponse> {
  const response = await send('POST', '/api/bank/deposit', { uuid, amount })
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as BankTransferResponse
}

export async function withdrawBank(uuid: string, amount: number): Promise<BankTransferResponse> {
  const response = await send('POST', '/api/bank/withdraw', { uuid, amount })
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as BankTransferResponse
}

export async function getBankLedger(): Promise<BankLedgerEntry[]> {
  const response = await send('GET', '/api/bank/ledger')
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as BankLedgerEntry[]
}

export async function adjustAdminBankBalance(input: {
  user_id: number
  operation: 'set' | 'add' | 'subtract'
  amount: number
}): Promise<{ user_id: number; previous_coins: number; new_coins: number }> {
  const response = await send('POST', '/api/admin/bank', input)
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as { user_id: number; previous_coins: number; new_coins: number }
}

export async function playMinefall(input: {
  uuid: string
  bet: number
  mode: MinefallMode
  bonus_pickaxe?: PickaxeTier
  client_id: string
  economy_level?: number
}): Promise<MinefallRound> {
  const response = await send('POST', '/api/minigames/minefall/play', input)
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as MinefallRound
}

// --- Admin Endpoints --------------------------------------------------------

export type AdminAccount = {
  uuid: string
  username: string
  user_id: number | null
  coins: number
  bank_coins?: number
  is_self: boolean
}

export type AdminBalanceResult = {
  uuid: string
  username: string
  previous_coins: number
  new_coins: number
}

export type AdminOnlinePlayer = {
  uuid: string
  username: string
  ping: number
  world: string
  x: number
  y: number
  z: number
  health: number
  is_muted: boolean
}

export type AdminMetrics = {
  tps: [number, number, number]
  ram_used_mb: number
  ram_total_mb: number
  ram_max_mb: number
  server_version: string
  online_count: number
  online_players: AdminOnlinePlayer[]
  is_live: boolean
}

export type ConsoleLogEntry = {
  id: number
  text: string
  timestamp: number
}

export type AdminConsoleExecuteResult = {
  request_id: string
  output: string[]
  success: boolean
}

export type AdminConsoleHistoryEntry = {
  id: string
  admin_name: string
  command: string
  created_at: string
}

export type AdminTransactionEntry = {
  id: string
  ledger: 'pocket' | 'bank'
  target_name: string
  delta: number
  balance: number
  reason: string
  reference: string
  is_admin_action: boolean
  is_admin_grant: boolean
  created_at: string
}

export type AdminModerationItem = {
  id: string
  uuid: string | null
  username: string
  reason: string
  banned_by_or_muted_by: string
  expires_at: string | null
  created_at: string
}

export type AdminModerationList = {
  bans: AdminModerationItem[]
  mutes: AdminModerationItem[]
}

export type AdminInventorySummary = {
  uuid: string
  username: string
  updated_at: string | null
  has_inventory: boolean
  has_ender_chest: boolean
}

export type AdminPlayerInventory = {
  uuid: string
  username: string
  updated_at: string | null
  slots: InventorySlot[] | null
  ender_chest: InventorySlot[] | null
}

export async function getAdminAccounts(): Promise<AdminAccount[]> {
  const response = await send('GET', '/api/admin/accounts')
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as AdminAccount[]
}

export type AdminCasinoPool = {
  balance: number
  total_wagered: number
  total_paid: number
  total_burned: number
  dynamic_rtp_x10000: number
  rtp_scale_bps: number
  effective_max_bet: number
  hard_max_bet: number
  updated_at: string
}

export async function getAdminCasinoPool(): Promise<AdminCasinoPool> {
  const response = await send('GET', '/api/admin/minigames/pool')
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as AdminCasinoPool
}

export async function getAdminInventories(query = ''): Promise<AdminInventorySummary[]> {
  const params = new URLSearchParams()
  if (query.trim()) params.set('q', query.trim())
  const suffix = params.toString() ? `?${params}` : ''
  const response = await send('GET', `/api/admin/inventories${suffix}`)
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as AdminInventorySummary[]
}

export async function getAdminPlayerInventory(identifier: string): Promise<AdminPlayerInventory> {
  const response = await send('GET', `/api/admin/players/${encodeURIComponent(identifier)}/inventory`)
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as AdminPlayerInventory
}

export async function adjustAdminBalance(input: {
  uuid: string
  operation: 'set' | 'add' | 'subtract'
  amount: number
}): Promise<AdminBalanceResult> {
  const response = await send('POST', '/api/admin/balance', input)
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as AdminBalanceResult
}

export async function getAdminMetrics(): Promise<AdminMetrics> {
  const response = await send('GET', '/api/admin/metrics')
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as AdminMetrics
}

export async function getAdminConsoleLogs(sinceId?: number): Promise<ConsoleLogEntry[]> {
  const url = sinceId !== undefined ? `/api/admin/console/logs?since_id=${sinceId}` : '/api/admin/console/logs'
  const response = await send('GET', url)
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as ConsoleLogEntry[]
}

export async function executeAdminConsoleCommand(command: string): Promise<AdminConsoleExecuteResult> {
  const response = await send('POST', '/api/admin/console/execute', { command })
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as AdminConsoleExecuteResult
}

export async function getAdminConsoleHistory(): Promise<AdminConsoleHistoryEntry[]> {
  const response = await send('GET', '/api/admin/console/history')
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as AdminConsoleHistoryEntry[]
}

export async function getAdminTransactions(onlyAdmin = false, limit = 100): Promise<AdminTransactionEntry[]> {
  const params = new URLSearchParams({ limit: String(limit) })
  if (onlyAdmin) params.set('only_admin', 'true')
  const response = await send('GET', `/api/admin/transactions?${params}`)
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as AdminTransactionEntry[]
}

export async function elevateAdminSession(passphrase: string): Promise<boolean> {
  const response = await send('POST', '/api/admin/session', { passphrase })
  if (!response.ok) throw new ApiError(response.status)
  const data = await response.json() as { elevated: boolean }
  return Boolean(data.elevated)
}

export async function dropAdminElevation(): Promise<void> {
  const response = await send('DELETE', '/api/admin/session')
  if (!response.ok) throw new ApiError(response.status)
}

export async function adminKickPlayer(input: { username: string; uuid?: string; reason?: string }): Promise<void> {
  const response = await send('POST', '/api/admin/moderation/kick', input)
  if (!response.ok) throw new ApiError(response.status)
}

export async function adminBanPlayer(input: {
  username: string
  uuid?: string
  reason?: string
  duration_seconds?: number
}): Promise<void> {
  const response = await send('POST', '/api/admin/moderation/ban', input)
  if (!response.ok) throw new ApiError(response.status)
}

export async function adminUnbanPlayer(username: string): Promise<void> {
  const response = await send('POST', '/api/admin/moderation/unban', { username })
  if (!response.ok) throw new ApiError(response.status)
}

export async function adminTeleportPlayer(
  targetUsername: string,
  destinationUsername?: string,
): Promise<{ ok: boolean; target_username: string; destination_username: string }> {
  const response = await send('POST', '/api/admin/moderation/teleport', {
    target_username: targetUsername,
    destination_username: destinationUsername,
  })
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as {
    ok: boolean
    target_username: string
    destination_username: string
  }
}

export async function adminMutePlayer(input: {
  username: string
  uuid?: string
  reason?: string
  duration_seconds?: number
}): Promise<void> {
  const response = await send('POST', '/api/admin/moderation/mute', input)
  if (!response.ok) throw new ApiError(response.status)
}

export async function adminUnmutePlayer(username: string): Promise<void> {
  const response = await send('POST', '/api/admin/moderation/unmute', { username })
  if (!response.ok) throw new ApiError(response.status)
}

export async function getAdminModerationList(): Promise<AdminModerationList> {
  const response = await send('GET', '/api/admin/moderation/list')
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as AdminModerationList
}

export async function getAdminChatLogs(query?: {
  search?: string
  username?: string
  limit?: number
}): Promise<ChatMessage[]> {
  const params = new URLSearchParams()
  if (query?.search) params.set('search', query.search)
  if (query?.username) params.set('username', query.username)
  if (query?.limit) params.set('limit', String(query.limit))
  const qs = params.toString()
  const response = await send('GET', `/api/admin/chat/logs${qs ? `?${qs}` : ''}`)
  if (!response.ok) throw new ApiError(response.status)
  return await response.json() as ChatMessage[]
}

// --- Live Chat Integration --------------------------------------------------

export type ChatMessage = {
  id: number
  sender_name: string
  sender_uuid: string | null
  text: string
  source: 'game' | 'web' | 'system' | 'discord' | 'telegram'
  created_at: string
}

export async function getChatMessages(sinceId?: number, limit = 50): Promise<ChatMessage[]> {
  const params = new URLSearchParams()
  if (sinceId !== undefined) params.set('since_id', String(sinceId))
  if (limit !== 50) params.set('limit', String(limit))
  const url = `/api/chat/messages${params.toString() ? '?' + params.toString() : ''}`
  const response = await send('GET', url)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as ChatMessage[]
}

export async function sendChatMessage(text: string): Promise<ChatMessage> {
  const response = await send('POST', '/api/chat/messages', { text })
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as ChatMessage
}

export type ChatParticipant = {
  user_id: number
  name: string
  uuid: string | null
}

export type ChatLastMessage = {
  sender_name: string
  text: string
  created_at: string
}

export type ChatConversation = {
  id: string
  kind: 'dm' | 'group'
  title: string
  participants: ChatParticipant[]
  last_message: ChatLastMessage | null
  unread_count: number
  updated_at: string
}

export type ChatUserSearchResult = {
  user_id: number
  name: string
  uuid: string | null
}

export async function getChatConversations(): Promise<ChatConversation[]> {
  const response = await send('GET', '/api/chat/conversations')
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as ChatConversation[]
}

export async function createChatConversation(
  kind: 'dm' | 'group',
  name: string | null,
  userIds: number[],
): Promise<ChatConversation> {
  const response = await send('POST', '/api/chat/conversations', { kind, name, user_ids: userIds })
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as ChatConversation
}

export async function getConversationMessages(
  id: string,
  sinceId?: number,
  limit = 50,
): Promise<ChatMessage[]> {
  const params = new URLSearchParams()
  if (sinceId !== undefined) params.set('since_id', String(sinceId))
  if (limit !== 50) params.set('limit', String(limit))
  const qs = params.toString()
  const response = await send('GET', `/api/chat/conversations/${encodeURIComponent(id)}/messages${qs ? `?${qs}` : ''}`)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as ChatMessage[]
}

export async function sendConversationMessage(id: string, text: string): Promise<ChatMessage> {
  const response = await send('POST', `/api/chat/conversations/${encodeURIComponent(id)}/messages`, { text })
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as ChatMessage
}

export async function markConversationRead(id: string, messageId: number): Promise<void> {
  const response = await send('POST', `/api/chat/conversations/${encodeURIComponent(id)}/read`, { message_id: messageId })
  if (!response.ok) throw new ApiError(response.status)
}

export async function addConversationMembers(id: string, userIds: number[]): Promise<ChatConversation> {
  const response = await send('POST', `/api/chat/conversations/${encodeURIComponent(id)}/members`, { user_ids: userIds })
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as ChatConversation
}

export async function leaveConversation(id: string): Promise<void> {
  const response = await send('DELETE', `/api/chat/conversations/${encodeURIComponent(id)}/members/me`)
  if (!response.ok) throw new ApiError(response.status)
}

export async function searchChatUsers(query: string): Promise<ChatUserSearchResult[]> {
  const params = new URLSearchParams({ query })
  const response = await send('GET', `/api/chat/users?${params.toString()}`)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as ChatUserSearchResult[]
}

// --- Leaderboard Tables -----------------------------------------------------

export type LeaderboardEntry = {
  rank: number
  user_id?: number
  uuid: string
  username: string
  value: number
  formatted: string
  skin_hash: string | null
  linked_count?: number
}

export type LeaderboardResponse = {
  category: string
  category_label: string
  entries: LeaderboardEntry[]
}

export async function getLeaderboards(category = 'balance', limit = 50): Promise<LeaderboardResponse> {
  const params = new URLSearchParams()
  if (category) params.set('category', category)
  if (limit !== 50) params.set('limit', String(limit))
  const url = `/api/leaderboards${params.toString() ? '?' + params.toString() : ''}`
  const response = await send('GET', url)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as LeaderboardResponse
}

// --- Offline Mail & Delivery Parcels --------------------------------------

export type Parcel = {
  id: string
  sender_uuid: string
  sender_username: string
  recipient_uuid: string
  recipient_username: string
  coins: number
  item: (InventorySlot & { items?: AdminMailItemSpec[] }) | null
  quantity: number
  message: string
  status: 'pending' | 'claimed' | 'cancelled'
  source: 'inventory' | 'marketplace' | 'direct'
  created_at: string
  claimed_at: string | null
}

export type SendParcelInput = {
  sender_uuid: string
  recipient_username: string
  coins?: number
  slot?: number
  fingerprint?: string
  quantity?: number
  message?: string
}

export type MarketGiftInput = {
  buyer_uuid: string
  recipient_username: string
  request_id: string
  quantity: number
  pricing: 'unit' | 'lot'
  expected_total: number
  expected_remaining: number
  message?: string
}

export async function sendParcel(input: SendParcelInput): Promise<Parcel> {
  const response = await send('POST', '/api/parcels/send', input)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as Parcel
}

export type ClaimParcelsResult = {
  claimed_count: number
  coins_claimed: number
  items_queued: number
}

export async function getParcels(): Promise<{ received: Parcel[]; sent: Parcel[] }> {
  const response = await send('GET', '/api/parcels')
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as { received: Parcel[]; sent: Parcel[] }
}

export async function claimParcel(id: string): Promise<ClaimParcelsResult> {
  const response = await send('POST', `/api/parcels/${encodeURIComponent(id)}/claim`)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as ClaimParcelsResult
}

export async function claimAllParcels(uuid: string): Promise<ClaimParcelsResult> {
  const response = await send('POST', '/api/parcels/claim', { uuid })
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as ClaimParcelsResult
}

export async function giftMarketListing(id: string, input: MarketGiftInput): Promise<void> {
  const response = await send('POST', `/api/marketplace/${encodeURIComponent(id)}/gift`, input, {
    'x-marketplace': 'trade',
  })
  if (!response.ok) throw new ApiError(response.status)
}

// --- Territory Defense Alerts ----------------------------------------------

export type TerritoryAlert = {
  id: string
  uuid: string
  kind: 'breach' | 'fuel_low'
  title: string
  message: string
  block_index?: number
  world?: string
  x?: number
  y?: number
  z?: number
  fuel_seconds?: number
  actor?: string | null
  read: boolean
  created_at: string
}

export async function getTerritoryAlerts(): Promise<TerritoryAlert[]> {
  const response = await send('GET', '/api/territory/alerts')
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as TerritoryAlert[]
}

export async function markTerritoryAlertsRead(id?: string): Promise<void> {
  // Without an id the panel dismisses every stored alert; the toast names the one
  // the player actually clicked so a waiting breach is not swallowed with it.
  const response = await send('POST', '/api/territory/alerts/read', id === undefined ? {} : { id })
  if (!response.ok) throw new ApiError(response.status)
}

// --- Unified Notification Center ---------------------------------------------

export type NotificationKind = 'breach' | 'fuel_low' | 'mail' | 'market' | 'clan' | 'report' | string

export type NotificationItem = {
  id: string
  kind: NotificationKind
  title: string
  message: string
  target_window?: string | null
  uuid?: string | null
  read: boolean
  urgent: boolean
  created_at: string
  block_index?: number
  world?: string
  x?: number
  y?: number
  z?: number
  fuel_seconds?: number
  actor?: string | null
}

export type NotificationsFeed = {
  unread_count: number
  items: NotificationItem[]
}

export async function getNotifications(): Promise<NotificationsFeed> {
  const response = await send('GET', '/api/notifications')
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as NotificationsFeed
}

export async function markNotificationsRead(id?: string): Promise<void> {
  const response = await send('POST', '/api/notifications/read', id === undefined ? {} : { id })
  if (!response.ok) throw new ApiError(response.status)
}

export async function deleteNotification(id: string): Promise<void> {
  const response = await send('DELETE', `/api/notifications/${encodeURIComponent(id)}`)
  if (!response.ok) throw new ApiError(response.status)
}

// --- Player & Bug Reports ----------------------------------------------------

export type ReportComment = {
  id: number
  author_role: 'reporter' | 'staff'
  author_name: string
  source: 'web' | 'game' | 'discord' | 'telegram'
  body: string
  created_at: string
}

export type Report = {
  id: string
  kind: 'bug' | 'player' | 'other'
  subject: string
  body: string
  status: 'open' | 'reviewed' | 'resolved' | 'dismissed'
  status_note: string | null
  target_username: string | null
  source?: 'web' | 'game' | 'discord' | 'telegram'
  created_at: string
  updated_at: string
  comments?: ReportComment[]
}

export type AdminReport = Report & {
  reporter_uuid: string | null
  reporter_username: string | null
}

export type ReportDraftInput = {
  kind: string
  subject: string
  body: string
  target_username?: string
}

export async function submitReport(input: ReportDraftInput): Promise<Report> {
  const response = await send('POST', '/api/reports', input)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as Report
}

export async function getMyReports(): Promise<Report[]> {
  const response = await send('GET', '/api/reports/mine')
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as Report[]
}

export async function getAdminReports(query?: {
  status?: string
  limit?: number
}): Promise<AdminReport[]> {
  const params = new URLSearchParams()
  if (query?.status) params.set('status', query.status)
  if (query?.limit) params.set('limit', String(query.limit))
  const qs = params.toString()
  const response = await send('GET', `/api/admin/reports${qs ? `?${qs}` : ''}`)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as AdminReport[]
}

export async function setAdminReportStatus(
  id: string,
  input: { status: string; note?: string },
): Promise<void> {
  const response = await send('POST', `/api/admin/reports/${encodeURIComponent(id)}/status`, input)
  if (!response.ok) throw new ApiError(response.status)
}

export async function replyToMyReport(id: string, body: string): Promise<ReportComment> {
  const response = await send('POST', `/api/reports/${encodeURIComponent(id)}/reply`, { body })
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as ReportComment
}

export async function replyToAdminReport(id: string, body: string): Promise<ReportComment> {
  const response = await send('POST', `/api/admin/reports/${encodeURIComponent(id)}/reply`, { body })
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as ReportComment
}

// --- Admin Security & Audit -------------------------------------------------

export type AdminSecurityAuditEntry = {
  id: number
  at: string
  event: string
  user_id: number | null
  login: string | null
  email: string | null
  detail: string | null
  ip: string | null
  category: string
  level: 'info' | 'warning' | 'error'
}

export type AdminSecurityAuditResponse = {
  entries: AdminSecurityAuditEntry[]
  events: string[]
}

export type AdminSecurityMinecraftAccount = {
  uuid: string
  username: string
  linked_at: string
}

export type AdminSecurityWebBan = {
  reason: string
  banned_by_name: string
  banned_at: string
  expires_at: string | null
}

export type AdminSecurityUserSummary = {
  id: number
  login: string
  login_displayed: string
  email: string
  displayed_nickname: string
  is_admin: boolean
  is_moderator: boolean
  active_sessions: number
  last_ip: string | null
  last_seen_at: string | null
  locked_until: string | null
  failed_count: number
  minecraft_accounts: AdminSecurityMinecraftAccount[]
  staff_character?: AdminSecurityMinecraftAccount | null
  web_ban: AdminSecurityWebBan | null
}

export type AdminSecuritySessionInfo = {
  id: number
  created_at: string
  expires_at: string
  ip: string | null
  user_agent: string | null
  is_current: boolean
}

export type AdminSecuritySharedIpUser = {
  id: number
  login_displayed: string
  email: string
  minecraft_usernames: string[]
}

export type AdminSecuritySharedIp = {
  ip: string
  users: AdminSecuritySharedIpUser[]
}

export type AdminSecurityLockout = {
  failed_count: number
  first_failed_at: string
  locked_until: string | null
}

export type AdminSecurityUserDetail = {
  user: {
    id: number
    login: string
    login_displayed: string
    email: string
    displayed_nickname: string
    is_admin: boolean
    is_moderator: boolean
  }
  lockout: AdminSecurityLockout | null
  minecraft_accounts: AdminSecurityMinecraftAccount[]
  sessions: AdminSecuritySessionInfo[]
  shared_ips: AdminSecuritySharedIp[]
  recent_audit: AdminSecurityAuditEntry[]
  web_ban: AdminSecurityWebBan | null
}

export type AdminSecurityAltAccount = {
  user_id: number
  login_displayed: string
  email: string
  minecraft_usernames: string[]
  last_seen_at: string
}

export type AdminSecurityAltGroup = {
  ip: string
  account_count: number
  last_seen_at: string
  accounts: AdminSecurityAltAccount[]
}

export async function getAdminSecurityAudit(query?: {
  q?: string
  event?: string
  category?: string
  problems?: boolean
  limit?: number
  beforeId?: number
}): Promise<AdminSecurityAuditResponse> {
  const params = new URLSearchParams()
  if (query?.q?.trim()) params.set('q', query.q.trim())
  if (query?.event?.trim()) params.set('event', query.event.trim())
  if (query?.category) params.set('category', query.category)
  if (query?.problems) params.set('problems', 'true')
  if (query?.limit) params.set('limit', String(query.limit))
  if (query?.beforeId) params.set('before_id', String(query.beforeId))
  const qs = params.toString()
  const response = await send('GET', `/api/admin/security/audit${qs ? `?${qs}` : ''}`)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as AdminSecurityAuditResponse
}

export async function getAdminAnticheatLogs(query?: {
  q?: string
  event?: string
  limit?: number
  beforeId?: number
}): Promise<AdminSecurityAuditResponse> {
  const params = new URLSearchParams()
  if (query?.q?.trim()) params.set('q', query.q.trim())
  if (query?.event?.trim()) params.set('event', query.event.trim())
  if (query?.limit) params.set('limit', String(query.limit))
  if (query?.beforeId) params.set('before_id', String(query.beforeId))
  const qs = params.toString()
  const response = await send('GET', `/api/admin/anticheat/logs${qs ? `?${qs}` : ''}`)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as AdminSecurityAuditResponse
}

export async function getAdminSecurityUsers(query?: {
  q?: string
  limit?: number
}): Promise<AdminSecurityUserSummary[]> {
  const params = new URLSearchParams()
  if (query?.q?.trim()) params.set('q', query.q.trim())
  if (query?.limit) params.set('limit', String(query.limit))
  const qs = params.toString()
  const response = await send('GET', `/api/admin/security/users${qs ? `?${qs}` : ''}`)
  if (!response.ok) throw new ApiError(response.status)
  const data = (await response.json()) as { users: AdminSecurityUserSummary[] }
  return data.users
}

export async function getAdminSecurityUserDetail(userId: number): Promise<AdminSecurityUserDetail> {
  const response = await send('GET', `/api/admin/security/users/${userId}`)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as AdminSecurityUserDetail
}

export async function getAdminSecurityAlts(q?: string): Promise<AdminSecurityAltGroup[]> {
  const params = new URLSearchParams()
  if (q?.trim()) params.set('q', q.trim())
  const qs = params.toString()
  const response = await send('GET', `/api/admin/security/alts${qs ? `?${qs}` : ''}`)
  if (!response.ok) throw new ApiError(response.status)
  const data = (await response.json()) as { groups: AdminSecurityAltGroup[] }
  return data.groups
}

export async function revokeAdminUserSession(userId: number, sessionId: number): Promise<number> {
  const response = await send('DELETE', `/api/admin/security/users/${userId}/sessions/${sessionId}`)
  if (!response.ok) throw new ApiError(response.status)
  const data = (await response.json()) as { revoked: number }
  return data.revoked
}

export async function revokeAllAdminUserSessions(userId: number): Promise<number> {
  const response = await send('DELETE', `/api/admin/security/users/${userId}/sessions`)
  if (!response.ok) throw new ApiError(response.status)
  const data = (await response.json()) as { revoked: number }
  return data.revoked
}

export async function unlockAdminUserLogin(userId: number): Promise<boolean> {
  const response = await send('POST', `/api/admin/security/users/${userId}/unlock`)
  if (!response.ok) throw new ApiError(response.status)
  const data = (await response.json()) as { cleared: boolean }
  return data.cleared
}

export async function unlinkAdminUserMinecraft(userId: number, uuid: string): Promise<void> {
  const response = await send(
    'DELETE',
    `/api/admin/security/users/${userId}/minecraft/${encodeURIComponent(uuid)}`,
  )
  if (!response.ok) throw new ApiError(response.status)
}

export async function getAdminSecurityStaff(): Promise<AdminSecurityUserSummary[]> {
  const response = await send('GET', '/api/admin/security/staff')
  if (!response.ok) throw new ApiError(response.status)
  const data = (await response.json()) as { users: AdminSecurityUserSummary[] }
  return data.users
}

export async function setAdminUserModerator(
  userId: number,
  isModerator: boolean,
): Promise<{ id: number; is_moderator: boolean }> {
  const response = await send('POST', `/api/admin/security/users/${userId}/moderator`, {
    is_moderator: isModerator,
  })
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as { id: number; is_moderator: boolean }
}

export async function banAdminWebUser(
  userId: number,
  payload: { reason: string; duration_minutes: number | null; also_ban_minecraft?: boolean },
): Promise<{ banned: boolean; expires_at: string | null; sessions_revoked: number; minecraft_banned: number }> {
  const response = await send('POST', `/api/admin/security/users/${userId}/ban`, payload)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as {
    banned: boolean
    expires_at: string | null
    sessions_revoked: number
    minecraft_banned: number
  }
}

export async function unbanAdminWebUser(userId: number): Promise<void> {
  const response = await send('DELETE', `/api/admin/security/users/${userId}/ban`)
  if (!response.ok) throw new ApiError(response.status)
}

// --- Admin Marketplace Moderation & System Mail -----------------------------

export type AdminMarketListingItem = {
  key: string
  amount: number
  damage: number | null
  max_damage: number | null
  display_name: string | null
  enchantments: Record<string, number>
}

export type AdminMarketListing = {
  id: string
  user_id: number
  uuid: string
  username: string
  status: string
  quantity: number
  remaining: number
  unit_price: number | null
  lot_price: number | null
  item: AdminMarketListingItem
  icon: string | null
  created_at: string
}

export type AdminMailItemOption = {
  key: string
  icon: string
}

export type AdminMailItemSpec = {
  key: string
  amount: number
  display_name?: string | null
  enchantments?: Record<string, number>
}

export type AdminMailParcel = {
  id: string
  sender_uuid: string
  sender_username: string
  recipient_uuid: string
  recipient_username: string
  coins: number
  item: (AdminMailItemSpec & { items?: AdminMailItemSpec[] }) | null
  icon: string | null
  quantity: number
  message: string
  status: 'pending' | 'claimed' | 'cancelled'
  source: string
  created_at: string
  claimed_at: string | null
}

export type AdminMailSendInput = {
  recipient_uuid?: string
  broadcast_all: boolean
  coins: number
  message: string
  item?: AdminMailItemSpec
  items?: AdminMailItemSpec[]
}

export async function getAdminMarketListings(query?: {
  q?: string
  status?: string
  limit?: number
}): Promise<AdminMarketListing[]> {
  const params = new URLSearchParams()
  if (query?.q?.trim()) params.set('q', query.q.trim())
  if (query?.status?.trim()) params.set('status', query.status.trim())
  if (query?.limit) params.set('limit', String(query.limit))
  const qs = params.toString()
  const response = await send('GET', `/api/admin/marketplace/listings${qs ? `?${qs}` : ''}`)
  if (!response.ok) throw new ApiError(response.status)
  const data = (await response.json()) as { listings: AdminMarketListing[] }
  return data.listings
}

export async function removeAdminMarketListing(
  id: string,
  input: { mode: 'return' | 'confiscate'; reason?: string },
): Promise<{ status: string; returned_quantity: number }> {
  const response = await send('POST', `/api/admin/marketplace/listings/${encodeURIComponent(id)}/remove`, input)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as { status: string; returned_quantity: number }
}

export async function searchAdminMailItems(q = '', limit = 30): Promise<AdminMailItemOption[]> {
  const params = new URLSearchParams()
  if (q.trim()) params.set('q', q.trim())
  params.set('limit', String(limit))
  const response = await send('GET', `/api/admin/mail/items?${params.toString()}`)
  if (!response.ok) throw new ApiError(response.status)
  const data = (await response.json()) as { items: AdminMailItemOption[] }
  return data.items
}

export async function getAdminMailParcels(query?: {
  q?: string
  status?: string
  source?: string
  limit?: number
}): Promise<AdminMailParcel[]> {
  const params = new URLSearchParams()
  if (query?.q?.trim()) params.set('q', query.q.trim())
  if (query?.status?.trim()) params.set('status', query.status.trim())
  if (query?.source?.trim()) params.set('source', query.source.trim())
  if (query?.limit) params.set('limit', String(query.limit))
  const qs = params.toString()
  const response = await send('GET', `/api/admin/mail/parcels${qs ? `?${qs}` : ''}`)
  if (!response.ok) throw new ApiError(response.status)
  const data = (await response.json()) as { parcels: AdminMailParcel[] }
  return data.parcels
}

export async function sendAdminMailParcel(input: AdminMailSendInput): Promise<number> {
  const response = await send('POST', '/api/admin/mail/send', input)
  if (!response.ok) throw new ApiError(response.status)
  const data = (await response.json()) as { sent_count: number }
  return data.sent_count
}

export async function cancelAdminMailParcel(parcelId: string): Promise<{ returned: boolean }> {
  const response = await send('POST', `/api/admin/mail/parcels/${encodeURIComponent(parcelId)}/cancel`, {})
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as { returned: boolean }
}

// --- Admin Server Controls, Broadcast & Maintenance -------------------------

export type ServerMaintenanceState = {
  enabled: boolean
  message: string
  updated_at: string
  kicked?: number
}

export async function getServerMaintenance(): Promise<ServerMaintenanceState> {
  const response = await send('GET', '/api/server/maintenance')
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as ServerMaintenanceState
}

export async function setAdminServerMaintenance(input: {
  enabled: boolean
  message?: string
  kick_non_ops?: boolean
}): Promise<ServerMaintenanceState> {
  const response = await send('POST', '/api/admin/server/maintenance', input)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as ServerMaintenanceState
}

export async function sendAdminBroadcast(input: {
  title?: string
  message: string
  chat: boolean
  title_screen: boolean
  actionbar: boolean
  web_notification: boolean
}): Promise<{ queued_commands: number; notified_users: number }> {
  const response = await send('POST', '/api/admin/server/broadcast', input)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as { queued_commands: number; notified_users: number }
}

export async function runAdminWhitelistAction(input: {
  action: 'add' | 'remove' | 'list' | 'reload'
  username?: string
}): Promise<string[]> {
  const response = await send('POST', '/api/admin/server/whitelist', input)
  if (!response.ok) throw new ApiError(response.status)
  const data = (await response.json()) as { output: string[] }
  return data.output
}

export async function runAdminWorldAction(
  action: 'time_day' | 'time_night' | 'weather_clear' | 'weather_rain' | 'weather_thunder' | 'save_all',
): Promise<string[]> {
  const response = await send('POST', '/api/admin/server/world-action', { action })
  if (!response.ok) throw new ApiError(response.status)
  const data = (await response.json()) as { output: string[] }
  return data.output
}

// --- Clan & Factions System -------------------------------------------------

export type ClanQuest = {
  id: string
  period_key: string
  kind: 'blocks' | 'mobs' | 'playtime' | 'fish' | 'coins' | string
  title_en: string
  title_ru: string
  target: number
  progress: number
  xp_reward: number
  coin_reward: number
  status: 'active' | 'completed' | string
  completed_at: string | null
}

export type PublicClan = {
  id: string
  tag: string
  name: string
  description: string
  leader_uuid: string
  leader_username: string
  member_count: number
  coins: number
  created_at: string
  level?: number
  xp?: number
  tag_color?: string
  announcement?: string
  avatar_url?: string | null
  max_members?: number
  home_cooldown_secs?: number
  max_homes?: number
  market_fee_discount_pct?: number
  quest_bonus_pct?: number
  next_level_xp?: number | null
  next_level_cost?: number | null
  friendly_fire?: boolean
  war_kills?: number
  war_deaths?: number
}

export type ClanWarRequest = {
  id: string
  direction: 'incoming' | 'outgoing'
  other_clan_id: string
  other_clan_tag: string
  other_clan_name: string
  created_at: string
}

export type ClanWarKill = {
  id: number
  killer_clan_tag: string
  victim_clan_tag: string
  killer_username: string
  victim_username: string
  created_at: string
}

export type ClanMember = {
  uuid: string
  username: string
  role: 'leader' | 'officer' | 'member'
  joined_at: string
  is_online: boolean
  status?: string
  status_label?: string
  avatar_url?: string | null
}

export type ClanInvite = {
  id: string
  clan_id: string
  clan_tag: string
  clan_name: string
  inviter_uuid: string
  invited_username: string
  created_at: string
}

export type ClanRelation = {
  other_clan_id: string
  other_clan_tag: string
  other_clan_name: string
  status: 'ally' | 'truce' | 'war'
  created_at: string
}

export type ClanTreasuryLog = {
  id: number
  player_username: string
  action: 'deposit' | 'withdraw'
  amount: number
  balance_after: number
  created_at: string
}

export type ClanTerritoryBase = {
  id: string
  owner_uuid: string
  owner_username: string
  block_index: number
  world: string
  x: number
  y: number
  z: number
  radius: number
  fuel_seconds: number
  fuel_tier: number
}

export type ClanHome = {
  world: string
  x: number
  y: number
  z: number
  yaw: number
  pitch: number
}

export type MyClanData = {
  in_clan: boolean
  clan: PublicClan | null
  my_uuid: string | null
  my_role: 'leader' | 'officer' | 'member' | null
  home: ClanHome | null
  members: ClanMember[]
  allies: ClanRelation[]
  wars: ClanRelation[]
  truces: ClanRelation[]
  bases: ClanTerritoryBase[]
  treasury_logs: ClanTreasuryLog[]
  pending_invites: ClanInvite[]
  quests?: ClanQuest[]
  war_requests?: ClanWarRequest[]
  war_kills_log?: ClanWarKill[]
}

export async function getPublicClans(): Promise<PublicClan[]> {
  const response = await send('GET', '/api/clans')
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as PublicClan[]
}

export async function getMyClan(): Promise<MyClanData> {
  const response = await send('GET', '/api/clans/my')
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as MyClanData
}

export async function createClan(input: {
  tag: string
  name: string
  description?: string
}): Promise<void> {
  const response = await send('POST', '/api/clans/create', input)
  if (!response.ok) throw new ApiError(response.status)
}

export async function inviteClanMember(username: string): Promise<void> {
  const response = await send('POST', '/api/clans/invite', { username })
  if (!response.ok) throw new ApiError(response.status)
}

export async function acceptClanInvite(inviteId: string): Promise<void> {
  const response = await send('POST', `/api/clans/invites/${encodeURIComponent(inviteId)}/accept`, {})
  if (!response.ok) throw new ApiError(response.status)
}

export async function declineClanInvite(inviteId: string): Promise<void> {
  const response = await send('POST', `/api/clans/invites/${encodeURIComponent(inviteId)}/decline`, {})
  if (!response.ok) throw new ApiError(response.status)
}

export async function kickClanMember(uuid: string): Promise<void> {
  const response = await send('POST', '/api/clans/kick', { uuid })
  if (!response.ok) throw new ApiError(response.status)
}

export async function leaveClan(): Promise<void> {
  const response = await send('POST', '/api/clans/leave', {})
  if (!response.ok) throw new ApiError(response.status)
}

export async function disbandClan(): Promise<void> {
  const response = await send('POST', '/api/clans/disband', {})
  if (!response.ok) throw new ApiError(response.status)
}

export async function promoteClanMember(
  uuid: string,
  role: 'officer' | 'member' | 'leader'
): Promise<void> {
  const response = await send('POST', '/api/clans/promote', { uuid, role })
  if (!response.ok) throw new ApiError(response.status)
}

export async function depositClanBank(amount: number): Promise<void> {
  const response = await send('POST', '/api/clans/bank/deposit', { amount })
  if (!response.ok) throw new ApiError(response.status)
}

export async function withdrawClanBank(amount: number): Promise<void> {
  const response = await send('POST', '/api/clans/bank/withdraw', { amount })
  if (!response.ok) throw new ApiError(response.status)
}

export async function setClanRelation(
  targetTag: string,
  status: 'ally' | 'truce' | 'war' | 'neutral'
): Promise<void> {
  const response = await send('POST', '/api/clans/relation', { target_tag: targetTag, status })
  if (!response.ok) throw new ApiError(response.status)
}

export async function upgradeClanLevel(): Promise<void> {
  const response = await send('POST', '/api/clans/upgrade')
  if (!response.ok) throw new ApiError(response.status)
}

export async function updateClanSettings(input: {
  description?: string
  announcement?: string
  tag_color?: string
  friendly_fire?: boolean
}): Promise<void> {
  const response = await send('PATCH', '/api/clans/settings', input)
  if (!response.ok) throw new ApiError(response.status)
}

export async function acceptClanWarRequest(requestId: string): Promise<void> {
  const response = await send('POST', `/api/clans/war/${encodeURIComponent(requestId)}/accept`)
  if (!response.ok) throw new ApiError(response.status)
}

export async function declineClanWarRequest(requestId: string): Promise<void> {
  const response = await send('POST', `/api/clans/war/${encodeURIComponent(requestId)}/decline`)
  if (!response.ok) throw new ApiError(response.status)
}

export type ClanChatMessage = {
  id: number
  clan_id: string
  clan_tag: string
  sender_uuid: string | null
  sender_username: string
  source: 'web' | 'game' | 'discord' | string
  body: string
  created_at: string
}

export async function getClanChat(): Promise<ClanChatMessage[]> {
  const response = await send('GET', '/api/clans/chat')
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as ClanChatMessage[]
}

export async function sendClanChatMessage(body: string): Promise<ClanChatMessage> {
  const response = await send('POST', '/api/clans/chat', { body })
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as ClanChatMessage
}

export async function uploadClanAvatar(data_url: string): Promise<void> {
  const response = await send('PUT', '/api/clans/avatar', { data_url })
  if (!response.ok) throw new ApiError(response.status)
}

export async function deleteClanAvatar(): Promise<void> {
  const response = await send('DELETE', '/api/clans/avatar')
  if (!response.ok) throw new ApiError(response.status)
}

export interface AccountPresence {
  uuid: string
  username: string
  status: 'in_game' | 'sleeping' | 'online_web' | 'offline'
  status_label: string
  world: string | null
  ping: number | null
  is_sleeping: boolean
}

export interface UserPresence {
  user_status: 'in_game' | 'sleeping' | 'online_web' | 'offline'
  user_status_label: string
  in_game: boolean
  in_game_account: AccountPresence | null
  accounts: AccountPresence[]
}

export async function getPresence(): Promise<UserPresence> {
  const response = await send('GET', '/api/presence')
  if (!response.ok) throw new ApiError(response.status)
  return response.json()
}

export async function lookupPresence(uuids: string[]): Promise<AccountPresence[]> {
  const response = await send('POST', '/api/presence/lookup', { uuids })
  if (!response.ok) throw new ApiError(response.status)
  return response.json()
}

export interface PlayerSearchEntry {
  uuid: string
  username: string
  skin_hash: string | null
  coins: number
  play_seconds: number
  clan_tag: string | null
  status: 'in_game' | 'sleeping' | 'online_web' | 'offline'
  status_label: string
}

export interface PlayerSearchResponse {
  players: PlayerSearchEntry[]
}

export interface PlayerProfileClan {
  id: string
  tag: string
  name: string
  role: string
  joined_at: string
}

export interface PlayerProfileActiveContract {
  target: number
  progress: number
  reward: number
  expires_at: string
}

export interface PlayerProfileContracts {
  active: PlayerProfileActiveContract | null
  completed_count: number
}

export interface PlayerProfileBadge {
  id: string
  unlocked: boolean
  value: number
  target: number
  level: number
  goals: number[]
}

export interface PlayerActivityEvent {
  id: string
  kind: 'minigame_win' | 'market_buy' | 'market_sell' | 'contract_paid' | 'clan_join' | string
  created_at: string
  amount: number | null
  meta: Record<string, unknown>
}

export interface PlayerProfileView {
  uuid: string
  username: string
  skin_hash: string | null
  skin_model: string
  coins: number
  stats: AccountStats | null
  presence: AccountPresence
  clan: PlayerProfileClan | null
  active_listings: number
  linked: boolean
  chat_user_id: number | null
  is_self: boolean
  contracts?: PlayerProfileContracts
  badges?: PlayerProfileBadge[]
  activity?: PlayerActivityEvent[]
}

export async function searchPlayers(q = '', limit = 20): Promise<PlayerSearchResponse> {
  const params = new URLSearchParams()
  if (q.trim()) params.set('q', q.trim())
  if (limit !== 20) params.set('limit', String(limit))
  const suffix = params.toString()
  const response = await send('GET', `/api/players/search${suffix ? `?${suffix}` : ''}`)
  if (!response.ok) throw new ApiError(response.status)
  return response.json()
}

export interface GameAdvancementProgress {
  done: boolean
  steps: number
  at: string | null
}

/** Minecraft's own menus: category to entry to value, and advancement id to progress. */
export interface GameProgress {
  uuid: string
  updated_at: string | null
  stats: Record<string, Record<string, number>>
  advancements: Record<string, GameAdvancementProgress>
}

export async function getGameProgress(identifier: string): Promise<GameProgress> {
  const response = await send('GET', `/api/players/${encodeURIComponent(identifier)}/progress`)
  if (!response.ok) throw new ApiError(response.status)
  return response.json()
}

export async function getPlayerProfile(identifier: string): Promise<PlayerProfileView> {
  const response = await send('GET', `/api/players/${encodeURIComponent(identifier)}/profile`)
  if (!response.ok) throw new ApiError(response.status)
  return response.json()
}

export interface EconomyHistoryEntry {
  id: string
  ledger: 'pocket' | 'bank'
  account_name: string
  delta: number
  balance: number
  reason: string
  reference: string
  created_at: string
}

export async function getEconomyHistory(options?: {
  limit?: number
  ledger?: 'all' | 'pocket' | 'bank'
}): Promise<EconomyHistoryEntry[]> {
  const params = new URLSearchParams()
  if (options?.limit !== undefined) params.set('limit', String(options.limit))
  if (options?.ledger && options.ledger !== 'all') params.set('ledger', options.ledger)
  const suffix = params.toString()
  const response = await send('GET', `/api/economy/history${suffix ? `?${suffix}` : ''}`)
  if (!response.ok) throw new ApiError(response.status)
  return response.json()
}

export interface TroutProgress {
  clicks: number
  golden_hits: number
  achievements: string[]
  newly_unlocked: string[]
}

export async function getTroutProgress(): Promise<TroutProgress> {
  const response = await send('GET', '/api/easter/trout')
  if (!response.ok) throw new ApiError(response.status)
  return response.json()
}

export async function recordTroutClicks(payload: {
  delta: number
  golden?: number
  fast_combo?: boolean
}): Promise<TroutProgress> {
  const response = await send('POST', '/api/easter/trout/click', payload)
  if (!response.ok) throw new ApiError(response.status)
  return response.json()
}

export interface TroutLeaderboardEntry {
  rank: number
  display_name: string
  clicks: number
  golden_hits: number
  achievements_count: number
  is_self: boolean
}

export async function getTroutLeaderboard(): Promise<TroutLeaderboardEntry[]> {
  const response = await send('GET', '/api/easter/trout/leaderboard')
  if (!response.ok) throw new ApiError(response.status)
  return response.json()
}

// --- News Feed --------------------------------------------------------------

export type NewsCategory = 'announcement' | 'update' | 'event' | 'maintenance'

export type NewsPost = {
  id: string
  title: string
  body: string
  category: NewsCategory
  image_url: string | null
  pinned: boolean
  author_name: string
  created_at: string
  updated_at: string
  discord_published: boolean
  telegram_published: boolean
}

export type NewsPostInput = {
  title: string
  body: string
  category: NewsCategory
  image_url?: string
  pinned?: boolean
}

export async function getNewsPosts(category?: string, limit?: number): Promise<NewsPost[]> {
  const params = new URLSearchParams()
  if (category && category !== 'all') params.set('category', category)
  if (limit) params.set('limit', String(limit))
  const qs = params.toString()
  const response = await send('GET', `/api/news${qs ? `?${qs}` : ''}`)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as NewsPost[]
}

export async function createAdminNewsPost(input: NewsPostInput): Promise<NewsPost> {
  const response = await send('POST', '/api/admin/news', input)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as NewsPost
}

export async function updateAdminNewsPost(id: string, input: NewsPostInput): Promise<NewsPost> {
  const response = await send('PUT', `/api/admin/news/${encodeURIComponent(id)}`, input)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as NewsPost
}

export async function deleteAdminNewsPost(id: string): Promise<void> {
  const response = await send('DELETE', `/api/admin/news/${encodeURIComponent(id)}`)
  if (!response.ok) throw new ApiError(response.status)
}

export type StaffCharacterInfo = {
  uuid: string
  username: string
  linked_at: string
}

export type StaffCharacterResponse = {
  rank: 'admin' | 'moderator'
  character: StaffCharacterInfo | null
}

export type StaffLinkStartResponse = {
  code: string
  expires_in: number
}

export async function getMyStaffCharacter(): Promise<StaffCharacterResponse> {
  const response = await send('GET', '/api/staff/character')
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as StaffCharacterResponse
}

export async function startStaffCharacterLink(): Promise<StaffLinkStartResponse> {
  const response = await send('POST', '/api/staff/character/link/start')
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as StaffLinkStartResponse
}

export async function unlinkMyStaffCharacter(): Promise<void> {
  const response = await send('DELETE', '/api/staff/character')
  if (!response.ok) throw new ApiError(response.status)
}

export async function adminRevokeStaffCharacter(userId: number): Promise<void> {
  const response = await send('DELETE', `/api/admin/security/users/${userId}/staff-character`)
  if (!response.ok) throw new ApiError(response.status)
}

export async function updateMyProfile(payload: { displayed_nickname: string; bio: string }): Promise<Me> {
  const response = await send('PATCH', '/api/me/profile', payload)
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as Me
}

export async function uploadMyAvatar(data_url: string): Promise<Me> {
  const response = await send('PUT', '/api/me/avatar', { data_url })
  if (!response.ok) throw new ApiError(response.status)
  return (await response.json()) as Me
}

export async function deleteMyAvatar(): Promise<void> {
  const response = await send('DELETE', '/api/me/avatar')
  if (!response.ok) throw new ApiError(response.status)
}
