import assert from 'node:assert/strict'
import { afterEach, test } from 'node:test'
import { ApiError, dropAdminElevation, elevateAdminSession, formatDuration, getAdminConsoleHistory, getAdminTransactions, getPlayerProfile, getStats, logIn, logOut, register, confirmRegistration, getMarketQuote, searchPlayers, sendInventoryToMarket } from '../src/lib/api.ts'

const originalFetch = globalThis.fetch
afterEach(() => { globalThis.fetch = originalFetch })

test('logout rejects server failure so auth state cannot be cleared', async () => {
  globalThis.fetch = async () => new Response(null, { status: 500 })
  await assert.rejects(logOut(), (error) => error instanceof ApiError && error.status === 500)
})

test('logout rejects a lost connection', async () => {
  globalThis.fetch = async () => { throw new TypeError('offline') }
  await assert.rejects(logOut(), (error) => error instanceof ApiError && error.status === 0)
})

test('logout completes only after a successful server response', async () => {
  globalThis.fetch = async (path, options) => {
    assert.equal(path, '/api/logout')
    assert.equal(options?.method, 'POST')
    assert.equal(options?.credentials, 'same-origin')
    return new Response(null, { status: 200 })
  }
  await logOut()
})

test('statistics are read from the session endpoint', async () => {
  const body = {
    accounts: [{ uuid: 'u', username: 'Notch', linked_at: 'l', stats: null }],
    summary: { accounts: 1, accounts_with_stats: 0, play_seconds: 0, blocks_placed: 0, blocks_broken: 0 },
  }
  globalThis.fetch = async (path, options) => {
    assert.equal(path, '/api/stats')
    assert.equal(options?.method, 'GET')
    assert.equal(options?.credentials, 'same-origin')
    return new Response(JSON.stringify(body), { status: 200 })
  }
  await assert.deepEqual(await getStats(), body)
})

test('statistics reject a lost connection like every other request', async () => {
  globalThis.fetch = async () => { throw new TypeError('offline') }
  await assert.rejects(getStats(), (error) => error instanceof ApiError && error.status === 0)
})

test('play time renders as whole units, never as a countdown', () => {
  assert.equal(formatDuration(0), '0s')
  assert.equal(formatDuration(45), '45s')
  assert.equal(formatDuration(59), '59s')
  assert.equal(formatDuration(60), '1m')
  assert.equal(formatDuration(5400), '1h 30m')
  // A remainder smaller than the smallest shown unit is dropped, never faked up.
  assert.equal(formatDuration(90061), '1d 1h 1m')
  assert.equal(formatDuration(86400), '1d')
  assert.equal(formatDuration(-12), '0s')
})


test('registration returns a pending challenge and never treats immediate account creation as confirmation', async () => {
  const challenge = { challenge: 'a'.repeat(64), expires_in: 900, email_delivery: 'preview' }
  globalThis.fetch = async (path, options) => {
    assert.equal(path, '/api/register')
    assert.equal(options?.method, 'POST')
    return new Response(JSON.stringify(challenge), { status: 202 })
  }
  const input = { displayed_nickname: 'Test', login: 'Tester', email: 'test@example.com', password: 'password' }
  assert.deepEqual(await register(input), challenge)
  globalThis.fetch = async () => new Response(null, { status: 201 })
  await assert.rejects(register(input), (error) => error instanceof ApiError && error.status === 201)
})

test('registration confirmation sends both the browser challenge and code and rejects expiry', async () => {
  globalThis.fetch = async (path, options) => {
    assert.equal(path, '/api/register/confirm')
    assert.deepEqual(JSON.parse(String(options?.body)), { challenge: 'challenge', code: '012345' })
    return new Response(null, { status: 201 })
  }
  await confirmRegistration('challenge', '012345')
  globalThis.fetch = async () => new Response(null, { status: 400 })
  await assert.rejects(confirmRegistration('challenge', '012345'), (error) => error instanceof ApiError && error.status === 400)
})

test('sign-in sends either email or login as the identifier and preserves authentication errors', async () => {
  for (const identifier of ['test@example.com', 'Test_Player']) {
    globalThis.fetch = async (path, options) => {
      assert.equal(path, '/api/login')
      assert.equal(options?.method, 'POST')
      assert.equal(options?.credentials, 'same-origin')
      assert.deepEqual(JSON.parse(String(options?.body)), { identifier, password: 'test-password' })
      return new Response(null, { status: 200 })
    }
    await logIn(identifier, 'test-password')
  }
  globalThis.fetch = async () => new Response(null, { status: 401 })
  await assert.rejects(logIn('missing', 'wrong'), (error) => error instanceof ApiError && error.status === 401)
})


test('sign-in network failure rejects instead of reporting success', async () => {
  globalThis.fetch = async () => { throw new TypeError('offline') }
  await assert.rejects(logIn('Test_Player', 'password'),
    (error) => error instanceof ApiError && error.status === 0)
})

test('sign-in preserves rate-limit and server failures for user feedback', async () => {
  for (const status of [429, 500, 503]) {
    globalThis.fetch = async () => new Response(null, { status })
    await assert.rejects(logIn('Test_Player', 'password'),
      (error) => error instanceof ApiError && error.status === status)
  }
})


test('marketplace transfer sends quantity, independent prices and stack fingerprint', async () => {
  globalThis.fetch = async (path, options) => {
    assert.equal(path, '/api/players/player%2Fid/inventory/marketplace')
    assert.equal(options?.method, 'POST')
    assert.equal(options?.credentials, 'same-origin')
    assert.equal(new Headers(options?.headers).get('X-Marketplace'), 'trade')
    assert.deepEqual(JSON.parse(options?.body as string), { slot: 40, fingerprint: 'a'.repeat(64), quantity: 5, unit_price: 4, lot_price: 15, expected_commission_bps: 200 })
    return new Response(null, { status: 202 })
  }
  await sendInventoryToMarket('player/id', { slot: 40, fingerprint: 'a'.repeat(64), quantity: 5, unit_price: 4, lot_price: 15, expected_commission_bps: 200 })
})

test('marketplace transfer preserves conflicts and network failures for honest feedback', async () => {
  globalThis.fetch = async () => new Response(null, { status: 409 })
  await assert.rejects(sendInventoryToMarket('u', { slot: 0, fingerprint: 'a'.repeat(64), quantity: 1, unit_price: 1, lot_price: null, expected_commission_bps: 200 }), (e) => e instanceof ApiError && e.status === 409)
  globalThis.fetch = async () => { throw new TypeError('offline') }
  await assert.rejects(sendInventoryToMarket('u', { slot: 0, fingerprint: 'a'.repeat(64), quantity: 1, unit_price: 1, lot_price: null, expected_commission_bps: 200 }), (e) => e instanceof ApiError && e.status === 0)
})

test('market purchase preserves the exact quote and idempotency key across retries', async () => {
  const { buyMarketListing } = await import('../src/lib/api.ts')
  const quote = { request_id: 'purchase-id', buyer_uuid: 'player-id', quantity: 12, pricing: 'lot' as const, expected_total: 90, expected_remaining: 12 }
  let attempts = 0
  globalThis.fetch = async (path, options) => {
    assert.equal(path, '/api/marketplace/listing%2Fid/buy')
    assert.equal(new Headers(options?.headers).get('X-Marketplace'), 'trade')
    assert.deepEqual(JSON.parse(String(options?.body)), quote)
    if (++attempts === 1) throw new TypeError('lost response')
    return new Response(null, { status: 202 })
  }
  await assert.rejects(buyMarketListing('listing/id', quote), (e) => e instanceof ApiError && e.status === 0)
  await buyMarketListing('listing/id', quote)
})

test('market purchase rejects when pending delivery queue is full', async () => {
  const { buyMarketListing } = await import('../src/lib/api.ts')
  const quote = { request_id: 'full-id', buyer_uuid: 'player-id', quantity: 1, pricing: 'unit' as const, expected_total: 10, expected_remaining: 5 }
  globalThis.fetch = async () => new Response(null, { status: 429 })
  await assert.rejects(buyMarketListing('listing/id', quote), (e) => e instanceof ApiError && e.status === 429)
})

test('marketplace reads encode search and pagination and cancellation requires a confirmed response', async () => {
  const { getMarketplace, cancelMarketListing } = await import('../src/lib/api.ts')
  globalThis.fetch = async (path) => {
    const query = new URL(String(path), 'https://localhost').searchParams
    assert.equal(query.get('q'), 'stone & tools')
    assert.equal(query.get('mine'), 'true')
    assert.equal(query.get('cursor'), 'last-id')
    return new Response(JSON.stringify({ listings: [], deliveries: [], next_cursor: null }), { status: 200 })
  }
  assert.deepEqual(await getMarketplace({ mine: true, q: 'stone & tools', cursor: 'last-id' }), { listings: [], deliveries: [], next_cursor: null })
  globalThis.fetch = async (path, options) => {
    assert.equal(path, '/api/marketplace/listing%2Fid/cancel')
    assert.equal(options?.method, 'POST')
    return new Response(null, { status: 409 })
  }
  await assert.rejects(cancelMarketListing('listing/id'), (e) => e instanceof ApiError && e.status === 409)
})


test('seller proceeds are returned by the server and a changed fee requires a new quote', async () => {
  const quote = { commission_bps: 500, unit: { gross: 100, fee: 5, proceeds: 95 }, lot: null }
  globalThis.fetch = async (path) => {
    assert.equal(path, '/api/marketplace/quote')
    return new Response(JSON.stringify(quote), { status: 200 })
  }
  assert.deepEqual(await getMarketQuote({ quantity: 10, unit_price: 10, lot_price: null }), quote)
  globalThis.fetch = async () => new Response(null, { status: 412 })
  await assert.rejects(sendInventoryToMarket('player', { slot: 0, fingerprint: 'a'.repeat(64), quantity: 10, unit_price: 10, lot_price: null, expected_commission_bps: 200 }), (error) => error instanceof ApiError && error.status === 412)
})

test('marketplace listing with unit and lot pricing is loaded from api', async () => {
  const { getMarketplace } = await import('../src/lib/api.ts')
  const itemListing = {
    id: 'listing-123',
    seller: 'IngameSeller',
    mine: true,
    item: { key: 'minecraft:oak_planks', amount: 64, display_name: 'Oak Planks', enchantments: {}, damage: null, max_damage: null, icon: null },
    quantity: 64,
    remaining: 64,
    unit_price: 10,
    lot_price: 500,
    commission_bps: 200,
    gross_sold: 0,
    fee_paid: 0,
    status: 'active',
  }
  globalThis.fetch = async () => new Response(JSON.stringify({ listings: [itemListing], deliveries: [], next_cursor: null, commission_bps: 200 }), { status: 200 })
  const result = await getMarketplace()
  assert.equal(result.listings.length, 1)
  assert.equal(result.listings[0].unit_price, 10)
  assert.equal(result.listings[0].lot_price, 500)
  assert.equal(result.listings[0].seller, 'IngameSeller')
})

test('damaged items preserve damage values and format durability correctly', async () => {
  const { slotDescription } = await import('../src/lib/inventory.ts')
  const damagedSword = {
    key: 'minecraft:diamond_sword',
    amount: 1,
    display_name: 'Diamond Sword',
    enchantments: { 'minecraft:sharpness': 5 },
    damage: 390,
    max_damage: 1561,
    icon: null,
  }
  const desc = slotDescription(damagedSword)
  assert.match(desc, /1171\/1561 durability/)
  assert.match(desc, /sharpness 5/)
})

test('durability reads as remaining uses out of the maximum, never a rounded percent', async () => {
  const { durabilityText } = await import('../src/lib/inventory.ts')
  const sword = { key: 'minecraft:diamond_sword', amount: 1, display_name: null, enchantments: {}, damage: 390, max_damage: 1561, icon: null }
  assert.equal(durabilityText(sword), '1171/1561')
  assert.equal(durabilityText({ ...sword, damage: 0 }), '1561/1561')
  assert.equal(durabilityText({ ...sword, damage: 1561 }), '0/1561')
  // Wear beyond the maximum (a stale snapshot) must not print a negative count.
  assert.equal(durabilityText({ ...sword, damage: 1700 }), '0/1561')
  assert.equal(durabilityText({ ...sword, max_damage: null }), null)
})

test('getLeaderboards fetches category rankings and parses entries', async () => {
  const { getLeaderboards } = await import('../src/lib/api.ts')
  const mockResponse = {
    category: 'balance',
    category_label: 'Wealth',
    entries: [
      {
        rank: 1,
        uuid: '00000000-0000-0000-0000-000000000001',
        username: 'KingMidas',
        value: 50000,
        formatted: '50,000 coins',
        skin_hash: 'midashash',
      },
    ],
  }
  let requestedUrl = ''
  globalThis.fetch = async (input: RequestInfo | URL) => {
    requestedUrl = String(input)
    return new Response(JSON.stringify(mockResponse), { status: 200 })
  }
  const result = await getLeaderboards('balance', 25)
  assert.equal(requestedUrl, '/api/leaderboards?category=balance&limit=25')
  assert.equal(result.category, 'balance')
  assert.equal(result.entries.length, 1)
  assert.equal(result.entries[0].username, 'KingMidas')
  assert.equal(result.entries[0].rank, 1)
})

test('admin metrics endpoint returns live server telemetry', async () => {
  const { getAdminMetrics } = await import('../src/lib/api.ts')
  const mockMetrics = {
    tps: [20.0, 19.98, 19.95],
    ram_used_mb: 1024,
    ram_total_mb: 2048,
    ram_max_mb: 4096,
    server_version: 'Purpur 1.21.4',
    online_count: 1,
    online_players: [
      {
        uuid: '00000000-0000-0000-0000-000000000001',
        username: 'Steve',
        ping: 35,
        world: 'world',
        x: 100,
        y: 64,
        z: -200,
        health: 20,
        is_muted: false,
      },
    ],
    is_live: true,
  }
  globalThis.fetch = async (input: RequestInfo | URL) => {
    assert.equal(String(input), '/api/admin/metrics')
    return new Response(JSON.stringify(mockMetrics), { status: 200 })
  }
  const res = await getAdminMetrics()
  assert.equal(res.is_live, true)
  assert.equal(res.online_count, 1)
  assert.equal(res.online_players[0].username, 'Steve')
  assert.equal(res.ram_used_mb, 1024)
})

test('admin console command execution sends post and returns output', async () => {
  const { executeAdminConsoleCommand } = await import('../src/lib/api.ts')
  let postedBody = ''
  globalThis.fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
    assert.equal(String(input), '/api/admin/console/execute')
    assert.equal(init?.method, 'POST')
    postedBody = String(init?.body)
    return new Response(
      JSON.stringify({ request_id: 'req-1', output: ['Made Steve a server operator'], success: true }),
      { status: 200 }
    )
  }
  const res = await executeAdminConsoleCommand('op Steve')
  assert.equal(JSON.parse(postedBody).command, 'op Steve')
  assert.equal(res.success, true)
  assert.equal(res.output[0], 'Made Steve a server operator')
})

test('admin moderation kick and ban send appropriate requests', async () => {
  const { adminKickPlayer, adminBanPlayer, adminUnbanPlayer, adminMutePlayer, adminUnmutePlayer } = await import(
    '../src/lib/api.ts'
  )
  const calls: { url: string; method: string; body: string }[] = []
  globalThis.fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
    calls.push({
      url: String(input),
      method: init?.method ?? 'GET',
      body: String(init?.body ?? ''),
    })
    return new Response(null, { status: 200 })
  }

  await adminKickPlayer({ username: 'Griefer1', reason: 'Trolling' })
  assert.equal(calls[0].url, '/api/admin/moderation/kick')
  assert.equal(JSON.parse(calls[0].body).username, 'Griefer1')

  await adminBanPlayer({ username: 'Griefer2', reason: 'Cheating', duration_seconds: 3600 })
  assert.equal(calls[1].url, '/api/admin/moderation/ban')
  assert.equal(JSON.parse(calls[1].body).duration_seconds, 3600)

  await adminUnbanPlayer('Griefer2')
  assert.equal(calls[2].url, '/api/admin/moderation/unban')
  assert.equal(JSON.parse(calls[2].body).username, 'Griefer2')

  await adminMutePlayer({ username: 'Spammer1', reason: 'Spam', duration_seconds: 900 })
  assert.equal(calls[3].url, '/api/admin/moderation/mute')
  assert.equal(JSON.parse(calls[3].body).username, 'Spammer1')

  await adminUnmutePlayer('Spammer1')
  assert.equal(calls[4].url, '/api/admin/moderation/unmute')
  assert.equal(JSON.parse(calls[4].body).username, 'Spammer1')
})

test('clan endpoints send expected payloads and endpoints', async () => {
  const {
    getMyClan,
    createClan,
    depositClanBank,
    withdrawClanBank,
    setClanRelation,
    inviteClanMember,
    kickClanMember,
  } = await import('../src/lib/api.ts')

  const calls: { url: string; method: string; body: string }[] = []
  globalThis.fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
    calls.push({
      url: String(input),
      method: init?.method ?? 'GET',
      body: String(init?.body ?? ''),
    })
    if (String(input) === '/api/clans/my') {
      return new Response(JSON.stringify({ in_clan: false }), { status: 200 })
    }
    return new Response(null, { status: 200 })
  }

  const myClan = await getMyClan()
  assert.equal(calls[0].url, '/api/clans/my')
  assert.equal(myClan.in_clan, false)

  await createClan({ tag: 'AERO', name: 'Aero Clan', description: 'Legendary' })
  assert.equal(calls[1].url, '/api/clans/create')
  assert.equal(calls[1].method, 'POST')
  assert.deepEqual(JSON.parse(calls[1].body), { tag: 'AERO', name: 'Aero Clan', description: 'Legendary' })

  await depositClanBank(500)
  assert.equal(calls[2].url, '/api/clans/bank/deposit')
  assert.deepEqual(JSON.parse(calls[2].body), { amount: 500 })

  await withdrawClanBank(200)
  assert.equal(calls[3].url, '/api/clans/bank/withdraw')
  assert.deepEqual(JSON.parse(calls[3].body), { amount: 200 })

  await setClanRelation('WAR', 'war')
  assert.equal(calls[4].url, '/api/clans/relation')
  assert.deepEqual(JSON.parse(calls[4].body), { target_tag: 'WAR', status: 'war' })

  await inviteClanMember('Steve')
  assert.equal(calls[5].url, '/api/clans/invite')
  assert.deepEqual(JSON.parse(calls[5].body), { username: 'Steve' })

  await kickClanMember('uuid-123')
  assert.equal(calls[6].url, '/api/clans/kick')
  assert.deepEqual(JSON.parse(calls[6].body), { uuid: 'uuid-123' })
})

test('playMinefall sends request payload and parses returned round', async () => {
  const { playMinefall } = await import('../src/lib/api.ts')
  const mockRound = {
    round_id: '123e4567-e89b-12d3-a456-426614174000',
    bet: 844,
    base_bet: 100,
    mode: 'bonus_buy',
    reel_outcome: 'iron',
    pity_streak: 0,
    seed: 123456789,
    final_pickaxe: 'diamond',
    ores_collected: { gold_ore: 2, diamond_ore: 1 },
    multiplier_x100: 140,
    payout: 140,
    balance: 1005,
    economy_level: 0,
    rtp_x10000: 9400,
    max_depth: 28,
    hits: 215,
    tnt_blasts: 2,
    workbenches: 1,
    arrows: 1,
  }
  let requestPath = ''
  let requestOptions: RequestInit | undefined
  globalThis.fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
    requestPath = String(input)
    requestOptions = init
    return new Response(JSON.stringify(mockRound), { status: 200 })
  }
  const result = await playMinefall({
    uuid: '00000000-0000-0000-0000-000000000001',
    bet: 100,
    mode: 'bonus_buy',
    bonus_pickaxe: 'iron',
    client_id: 'client-1234',
    economy_level: 0,
  })
  assert.equal(requestPath, '/api/minigames/minefall/play')
  assert.equal(requestOptions?.method, 'POST')
  assert.deepEqual(JSON.parse(String(requestOptions?.body)), {
    uuid: '00000000-0000-0000-0000-000000000001',
    bet: 100,
    mode: 'bonus_buy',
    bonus_pickaxe: 'iron',
    client_id: 'client-1234',
    economy_level: 0,
  })
  assert.equal(result.round_id, mockRound.round_id)
  assert.equal(result.payout, 140)
  assert.equal(result.multiplier_x100, 140)
  assert.equal(result.final_pickaxe, 'diamond')
})

test('searchPlayers encodes search query and limit and parses results', async () => {
  let requestPath = ''
  globalThis.fetch = async (input: RequestInfo | URL) => {
    requestPath = String(input)
    return new Response(
      JSON.stringify({
        players: [
          {
            uuid: '11111111-1111-1111-1111-111111111111',
            username: 'Alex',
            skin_hash: null,
            coins: 250,
            play_seconds: 3600,
            clan_tag: 'OAK',
            status: 'in_game',
            status_label: 'In Game',
          },
        ],
      }),
      { status: 200 },
    )
  }
  const result = await searchPlayers(' Alex ', 12)
  assert.equal(requestPath, '/api/players/search?q=Alex&limit=12')
  assert.equal(result.players.length, 1)
  assert.equal(result.players[0].clan_tag, 'OAK')
})

test('getPlayerProfile encodes identifier and surfaces 404 for unknown players', async () => {
  let requestPath = ''
  globalThis.fetch = async (input: RequestInfo | URL) => {
    requestPath = String(input)
    return new Response(null, { status: 404 })
  }
  await assert.rejects(
    getPlayerProfile('.Bedrock Name'),
    (error) => error instanceof ApiError && error.status === 404,
  )
  assert.equal(requestPath, '/api/players/.Bedrock%20Name/profile')
})

test('getAdminConsoleHistory and getAdminTransactions request audit endpoints', async () => {
  const calls: string[] = []
  globalThis.fetch = async (input: RequestInfo | URL) => {
    calls.push(String(input))
    if (String(input).startsWith('/api/admin/console/history')) {
      return new Response(
        JSON.stringify([{ id: 'id-1', admin_name: 'Admin', command: 'list', created_at: '2026-12-04T19:00:00Z' }]),
        { status: 200 },
      )
    }
    return new Response(
      JSON.stringify([
        {
          id: 'pocket-1',
          ledger: 'pocket',
          target_name: 'Steve',
          delta: 5000,
          balance: 6000,
          reason: 'admin_balance_adjustment',
          reference: 'admin:1',
          is_admin_action: true,
          is_admin_grant: true,
          created_at: '2026-12-04T19:00:00Z',
        },
      ]),
      { status: 200 },
    )
  }
  const history = await getAdminConsoleHistory()
  const txs = await getAdminTransactions(true, 50)
  assert.deepEqual(calls, ['/api/admin/console/history', '/api/admin/transactions?limit=50&only_admin=true'])
  assert.equal(history[0].command, 'list')
  assert.equal(txs[0].is_admin_grant, true)
})

test('elevateAdminSession and dropAdminElevation call /api/admin/session', async () => {
  const seen: { method: string; url: string; body?: string }[] = []
  globalThis.fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
    seen.push({ method: init?.method ?? 'GET', url: String(input), body: typeof init?.body === 'string' ? init.body : undefined })
    if (init?.method === 'POST') {
      return new Response(JSON.stringify({ elevated: true }), { status: 200 })
    }
    return new Response(JSON.stringify({ elevated: false }), { status: 200 })
  }
  assert.equal(await elevateAdminSession('sample-passphrase'), true)
  await dropAdminElevation()
  assert.equal(seen[0].method, 'POST')
  assert.equal(seen[0].url, '/api/admin/session')
  assert.equal(seen[0].body, JSON.stringify({ passphrase: 'sample-passphrase' }))
  assert.equal(seen[1].method, 'DELETE')
  assert.equal(seen[1].url, '/api/admin/session')
})

test('claimParcel and claimAllParcels call mail parcel claim endpoints', async () => {
  const { claimParcel, claimAllParcels } = await import('../src/lib/api.ts')
  const seen: { method: string; url: string; body?: string }[] = []
  globalThis.fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
    seen.push({ method: init?.method ?? 'GET', url: String(input), body: typeof init?.body === 'string' ? init.body : undefined })
    return new Response(JSON.stringify({ claimed_count: 1, coins_claimed: 250, items_queued: 1 }), { status: 200 })
  }
  const single = await claimParcel('parcel-1')
  const bulk = await claimAllParcels('00000000-0000-0000-0000-000000000001')
  assert.equal(single.claimed_count, 1)
  assert.equal(single.coins_claimed, 250)
  assert.equal(single.items_queued, 1)
  assert.equal(bulk.claimed_count, 1)
  assert.equal(seen[0].method, 'POST')
  assert.equal(seen[0].url, '/api/parcels/parcel-1/claim')
  assert.equal(seen[1].method, 'POST')
  assert.equal(seen[1].url, '/api/parcels/claim')
  assert.equal(seen[1].body, JSON.stringify({ uuid: '00000000-0000-0000-0000-000000000001' }))
})

test('startPasswordReset and confirmPasswordReset call password reset endpoints', async () => {
  const { startPasswordReset, confirmPasswordReset } = await import('../src/lib/api.ts')
  const seen: { method: string; url: string; body?: string }[] = []
  globalThis.fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
    seen.push({ method: init?.method ?? 'GET', url: String(input), body: typeof init?.body === 'string' ? init.body : undefined })
    if (String(input) === '/api/password-reset/start') {
      return new Response(JSON.stringify({ challenge: 'c'.repeat(64), expires_in: 900, email_delivery: 'smtp' }), { status: 202 })
    }
    return new Response(null, { status: 200 })
  }
  const chal = await startPasswordReset('PlayerOne')
  assert.equal(chal.expires_in, 900)
  await confirmPasswordReset('c'.repeat(64), '123456', 'new-secret-pw')
  await confirmPasswordReset('c'.repeat(64), '654321')
  assert.equal(seen[0].method, 'POST')
  assert.equal(seen[0].url, '/api/password-reset/start')
  assert.equal(seen[0].body, JSON.stringify({ identifier: 'PlayerOne' }))
  assert.equal(seen[1].url, '/api/password-reset/confirm')
  assert.equal(seen[1].body, JSON.stringify({ challenge: 'c'.repeat(64), code: '123456', new_password: 'new-secret-pw' }))
  assert.equal(seen[2].body, JSON.stringify({ challenge: 'c'.repeat(64), code: '654321' }))
})

