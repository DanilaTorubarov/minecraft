//! Chest, mines and minefall games.

use crate::*;

//
// The browser never decides an outcome. A round is created, charged and — for
// Minesweeper — dealt on the server; the client only names the cell it wants to
// open or asks to cash out. Every coin change is one SQL statement against
// `player_stats.coins`, the same balance the game server reports into and `/bal`
// reads, so a minigame win or loss is visible in game immediately.
//
// The tables below define baseline game rules. `chest_rtp_x10000` and
// `mines_rtp_x10000` are computed from them, so the return the window shows can
// never drift from the return that is actually paid.

pub(crate) const MINIGAME_MIN_BET: i64 = 10;
pub(crate) const CASINO_POOL_SEED: i64 = 50_000;
pub(crate) const CASINO_POOL_LOW: i64 = 25_000;
pub(crate) const CASINO_POOL_HIGH: i64 = 100_000;
pub(crate) const CASINO_HOUSE_BURN_BPS: i64 = 500;
pub(crate) const MINIGAME_HARD_MAX_BET_DEFAULT: i64 = 5_000;

pub(crate) fn minigame_hard_max_bet() -> i64 {
    std::env::var("MINIGAME_MAX_BET")
        .ok()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .filter(|&v| v >= MINIGAME_MIN_BET)
        .unwrap_or(MINIGAME_HARD_MAX_BET_DEFAULT)
}

pub(crate) fn effective_max_bet(pool_balance: i64) -> i64 {
    let hard = minigame_hard_max_bet();
    (pool_balance.max(0) / 10).min(hard).max(MINIGAME_MIN_BET)
}

pub(crate) fn validate_bet_for_pool(bet: i64, pool_balance: i64) -> Result<i64, StatusCode> {
    if bet >= MINIGAME_MIN_BET && bet <= effective_max_bet(pool_balance) {
        Ok(bet)
    } else {
        Err(StatusCode::BAD_REQUEST)
    }
}

/// Scales game payout/hit probability around 10_000 (1.00x) based on casino pool balance.
pub(crate) fn casino_pool_rtp_scale_bps(pool_balance: i64) -> i64 {
    if pool_balance <= 0 {
        8_700
    } else if pool_balance <= CASINO_POOL_LOW {
        8_700 + (pool_balance * 540 / CASINO_POOL_LOW)
    } else if pool_balance <= CASINO_POOL_SEED {
        9_240 + ((pool_balance - CASINO_POOL_LOW) * 760 / (CASINO_POOL_SEED - CASINO_POOL_LOW))
    } else if pool_balance <= CASINO_POOL_HIGH {
        10_000 + ((pool_balance - CASINO_POOL_SEED) * 870 / (CASINO_POOL_HIGH - CASINO_POOL_SEED))
    } else {
        11_400
    }
}

pub(crate) fn casino_pool_dynamic_rtp_x10000(pool_balance: i64) -> i64 {
    (9_200 * casino_pool_rtp_scale_bps(pool_balance) / 10_000).clamp(8_000, 10_500)
}

pub(crate) struct CasinoPoolRow {
    pub(crate) balance: i64,
    pub(crate) total_wagered: i64,
    pub(crate) total_paid: i64,
    pub(crate) total_burned: i64,
    pub(crate) updated_at: String,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminCasinoPoolView {
    pub(crate) balance: i64,
    pub(crate) total_wagered: i64,
    pub(crate) total_paid: i64,
    pub(crate) total_burned: i64,
    pub(crate) dynamic_rtp_x10000: i64,
    pub(crate) rtp_scale_bps: i64,
    pub(crate) effective_max_bet: i64,
    pub(crate) hard_max_bet: i64,
    pub(crate) updated_at: String,
}

pub(crate) async fn read_casino_pool<'e, E>(executor: E) -> Result<CasinoPoolRow, StatusCode>
where E: sqlx::Executor<'e, Database = sqlx::Postgres> {
    let row = sqlx::query(
        "SELECT balance, total_wagered, total_paid, total_burned, updated_at::text AS updated_at
           FROM casino_pool WHERE singleton",
    )
    .fetch_one(executor)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(CasinoPoolRow {
        balance: row.try_get("balance").map_err(|e| internal_error(e))?,
        total_wagered: row.try_get("total_wagered").map_err(|e| internal_error(e))?,
        total_paid: row.try_get("total_paid").map_err(|e| internal_error(e))?,
        total_burned: row.try_get("total_burned").map_err(|e| internal_error(e))?,
        updated_at: row.try_get("updated_at").map_err(|e| internal_error(e))?,
    })
}

pub(crate) async fn casino_pool_credit_stake(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    stake: i64,
) -> Result<i64, StatusCode> {
    let burn = (stake * CASINO_HOUSE_BURN_BPS + 5_000) / 10_000;
    let to_pool = (stake - burn).max(0);
    let balance: i64 = sqlx::query_scalar(
        "UPDATE casino_pool
            SET balance = balance + $1,
                total_wagered = total_wagered + $2,
                total_burned = total_burned + $3,
                updated_at = now()
          WHERE singleton
      RETURNING balance",
    )
    .bind(to_pool)
    .bind(stake)
    .bind(burn)
    .fetch_one(&mut **tx)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(balance)
}

pub(crate) async fn casino_pool_debit_payout(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    requested_payout: i64,
) -> Result<i64, StatusCode> {
    if requested_payout <= 0 {
        return Ok(0);
    }
    let pool_balance: i64 = sqlx::query_scalar(
        "SELECT balance FROM casino_pool WHERE singleton FOR UPDATE",
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(|e| internal_error(e))?;
    let actual = requested_payout.min(pool_balance).max(0);
    if actual > 0 {
        sqlx::query(
            "UPDATE casino_pool
                SET balance = balance - $1,
                    total_paid = total_paid + $1,
                    updated_at = now()
              WHERE singleton",
        )
        .bind(actual)
        .execute(&mut **tx)
        .await
        .map_err(|e| internal_error(e))?;
    }
    Ok(actual)
}

pub(crate) async fn admin_get_casino_pool(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<AdminCasinoPoolView>, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let row = read_casino_pool(&pool).await?;
    let hard_max_bet = minigame_hard_max_bet();
    Ok(Json(AdminCasinoPoolView {
        balance: row.balance,
        total_wagered: row.total_wagered,
        total_paid: row.total_paid,
        total_burned: row.total_burned,
        dynamic_rtp_x10000: casino_pool_dynamic_rtp_x10000(row.balance),
        rtp_scale_bps: casino_pool_rtp_scale_bps(row.balance),
        effective_max_bet: effective_max_bet(row.balance),
        hard_max_bet,
        updated_at: row.updated_at,
    }))
}
/// An abandoned round forfeits its stake after this long. A reload restores the
/// round, so only a tab that is really gone ever reaches this.
pub(crate) const MINIGAME_ROUND_TTL_SECONDS: i64 = 900;
pub(crate) const MINES_CELLS: usize = 25;
pub(crate) const MINES_MIN_SAFE: i64 = 2;
pub(crate) const MINES_START_X100: i64 = 100;

/// Money is never a float: multipliers are hundredths of the stake.
pub(crate) struct ChestSymbol {
    pub(crate) id: &'static str,
    pub(crate) triple_x100: i64,
    pub(crate) pair_x100: i64,
    /// Share of three-of-a-kind rolls, out of 100.
    pub(crate) triple_weight: u64,
}

// Medium-volatility 3-line slot (~92.0% baseline return across 3 horizontal paylines).
pub(crate) const CHEST_SYMBOLS: [ChestSymbol; 8] = [
    ChestSymbol { id: "diamond", triple_x100: 1500, pair_x100: 180, triple_weight: 8 },
    ChestSymbol { id: "heart_of_the_sea", triple_x100: 900, pair_x100: 140, triple_weight: 12 },
    ChestSymbol { id: "trident", triple_x100: 600, pair_x100: 115, triple_weight: 14 },
    ChestSymbol { id: "nautilus_shell", triple_x100: 450, pair_x100: 100, triple_weight: 16 },
    ChestSymbol { id: "prismarine_crystals", triple_x100: 320, pair_x100: 85, triple_weight: 16 },
    ChestSymbol { id: "prismarine_shard", triple_x100: 240, pair_x100: 70, triple_weight: 14 },
    ChestSymbol { id: "pufferfish", triple_x100: 180, pair_x100: 55, triple_weight: 12 },
    ChestSymbol { id: "tropical_fish", triple_x100: 150, pair_x100: 45, triple_weight: 8 },
];

/// Out of 10 000 rolls per payline (3 independent paylines per spin).
pub(crate) const CHEST_ROLLS: u64 = 10_000;
pub(crate) const CHEST_LINES: i64 = 3;
pub(crate) const CHEST_TRIPLE_ROLLS: u64 = 240;
pub(crate) const CHEST_PAIR_ROLLS: u64 = 1_490;
pub(crate) const CHEST_SINGLE_DIAMOND_ROLLS: u64 = 650;
pub(crate) const CHEST_SINGLE_DIAMOND_X100: i64 = 60;

/// Expected return per coin staked across all 3 paylines, in ten-thousandths (9200 = 92.0%).
pub(crate) fn chest_rtp_x10000() -> i64 {
    let triple_worth: i64 = CHEST_SYMBOLS
        .iter()
        .map(|symbol| symbol.triple_weight as i64 * symbol.triple_x100)
        .sum();
    let pair_worth: i64 = CHEST_SYMBOLS.iter().map(|symbol| symbol.pair_x100).sum();
    let per_line = CHEST_TRIPLE_ROLLS as i64 * triple_worth
        + CHEST_PAIR_ROLLS as i64 * (pair_worth * 100 / CHEST_SYMBOLS.len() as i64)
        + CHEST_SINGLE_DIAMOND_ROLLS as i64 * CHEST_SINGLE_DIAMOND_X100 * 100;
    CHEST_LINES * per_line / CHEST_ROLLS as i64
}

pub(crate) struct MinesPreset {
    pub(crate) mines: usize,
    /// Reward for opening one cell of each ore, in hundredths of the stake.
    pub(crate) boost_iron: i64,
    pub(crate) boost_gold: i64,
    pub(crate) boost_diamond: i64,
}

// More TNT has to pay more per safe cell, or the harder presets would be a worse
// bet instead of a wilder one. Each preset returns 92.6-92.8% at its first
// cash-out; `minigame_house_margin` proves that no deeper cash-out beats it.
pub(crate) const MINES_PRESETS: [MinesPreset; 4] = [
    MinesPreset { mines: 8, boost_iron: 35, boost_gold: 75, boost_diamond: 210 },
    MinesPreset { mines: 10, boost_iron: 55, boost_gold: 110, boost_diamond: 300 },
    MinesPreset { mines: 13, boost_iron: 104, boost_gold: 208, boost_diamond: 575 },
    MinesPreset { mines: 16, boost_iron: 195, boost_gold: 390, boost_diamond: 1080 },
];

pub(crate) fn mines_preset(mines: i64) -> Option<&'static MinesPreset> {
    MINES_PRESETS.iter().find(|preset| preset.mines as i64 == mines)
}

pub(crate) fn mines_safe_cells(mines: usize) -> usize {
    MINES_CELLS - mines
}

/// How the safe cells are filled: one diamond, roughly 18% gold, the rest iron.
pub(crate) fn mines_ores(mines: usize) -> (usize, usize, usize) {
    let safe = mines_safe_cells(mines);
    let gold = std::cmp::max(2, (safe * 18 + 50) / 100);
    (safe - 1 - gold, gold, 1)
}

pub(crate) fn mines_boost(preset: &MinesPreset, content: &str) -> i64 {
    match content {
        "iron" => preset.boost_iron,
        "gold" => preset.boost_gold,
        "diamond" => preset.boost_diamond,
        _ => 0,
    }
}

/// Return of cashing out at the earliest allowed moment, in ten-thousandths.
/// That is the best a player can do: see `minigame_house_margin`.
pub(crate) fn mines_rtp_x10000(preset: &MinesPreset) -> i64 {
    let safe = mines_safe_cells(preset.mines) as i64;
    let (iron, gold, _diamond) = mines_ores(preset.mines);
    let boost_sum = iron as i64 * preset.boost_iron
        + gold as i64 * preset.boost_gold
        + preset.boost_diamond;
    // Surviving the two reveals: safe/25 then (safe-1)/24. The multiplier is
    // 100 + two average boosts, so multiplying by `safe` keeps it integral.
    let survive = safe * (safe - 1);
    let multiplier = MINES_START_X100 * safe + 2 * boost_sum;
    10_000 * survive * multiplier / (MINES_CELLS as i64 * 24 * 100 * safe)
}

pub(crate) fn chest_diamond_rolls(level: i32) -> u64 {
    (CHEST_SINGLE_DIAMOND_ROLLS as i64 - i64::from(level) * 33) as u64
}
pub(crate) fn chest_rtp_at(level: i32) -> i64 {
    (chest_rtp_x10000() * 100
        + (chest_diamond_rolls(level) as i64 - CHEST_SINGLE_DIAMOND_ROLLS as i64) * 150)
        / 100
}
pub(crate) fn mines_rtp_at(preset: &MinesPreset, level: i32) -> i64 {
    if level == 0 {
        return mines_rtp_x10000(preset);
    }
    let safe = mines_safe_cells(preset.mines) as i64;
    let (iron, gold, _) = mines_ores(preset.mines);
    let sum =
        (iron as i64 * preset.boost_iron + gold as i64 * preset.boost_gold + preset.boost_diamond)
            * 100
            - i64::from(level) * 10 * (preset.boost_gold - preset.boost_iron);
    10000 * safe * (safe - 1) * (100 * safe * 100 + 2 * sum) / (25 * 24 * 100 * safe * 100)
}

/// 8 bytes of OS randomness. The browser must not be able to predict a reel.
pub(crate) fn random_u64() -> Result<u64, StatusCode> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(|e| internal_error(e))?;
    Ok(u64::from_le_bytes(bytes))
}

/// Uniform in `0..bound`, by rejection: the accepted range is a whole number of
/// `bound`-sized spans, so no value is more likely than another.
pub(crate) fn random_below(bound: u64) -> Result<u64, StatusCode> {
    if bound == 0 {
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }
    let accepted = u64::MAX - (u64::MAX % bound);
    loop {
        let value = random_u64()?;
        if value < accepted {
            return Ok(value % bound);
        }
    }
}

/// A round id the browser can never choose for a spin it did not buy.
pub(crate) fn new_round_id() -> Result<String, StatusCode> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| internal_error(e))?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = hex::encode(bytes);
    Ok(format!("{}-{}-{}-{}-{}", &hex[0..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..32]))
}

pub(crate) struct ChestSpin {
    pub(crate) reels: [&'static str; 3],
    pub(crate) lines: [[&'static str; 3]; 3],
    pub(crate) line_multipliers_x100: [i64; 3],
    pub(crate) mult_x100: i64,
}

pub(crate) fn spin_chest_line_using(
    level: i32,
    pool_scale_bps: i64,
    mut draw: impl FnMut(u64) -> Result<u64, StatusCode>,
) -> Result<([&'static str; 3], i64), StatusCode> {
    let symbols = CHEST_SYMBOLS.len() as u64;
    let roll = draw(CHEST_ROLLS)?;
    let scale = pool_scale_bps.clamp(7_000, 13_000) as u64;
    let triple_end = (CHEST_TRIPLE_ROLLS * scale / 10_000).min(CHEST_ROLLS / 2);
    let pair_len = (CHEST_PAIR_ROLLS * scale / 10_000).min(CHEST_ROLLS / 2);
    let pair_end = triple_end + pair_len;
    let diamond_base = chest_diamond_rolls(level);
    let diamond_len = (diamond_base * scale / 10_000).min(CHEST_ROLLS.saturating_sub(pair_end + 100));
    let diamond_end = pair_end + diamond_len;
    if roll < triple_end {
        let mut pick = draw(100)? as i64;
        let mut chosen = 0usize;
        for (index, symbol) in CHEST_SYMBOLS.iter().enumerate() {
            pick -= symbol.triple_weight as i64;
            if pick < 0 {
                chosen = index;
                break;
            }
        }
        let id = CHEST_SYMBOLS[chosen].id;
        return Ok(([id, id, id], CHEST_SYMBOLS[chosen].triple_x100));
    }
    if roll < pair_end {
        let pair = draw(symbols)? as usize;
        let mut other = draw(symbols - 1)? as usize;
        if other >= pair {
            other += 1;
        }
        let (pair_id, other_id) = (CHEST_SYMBOLS[pair].id, CHEST_SYMBOLS[other].id);
        let reels = match draw(3)? {
            0 => [pair_id, pair_id, other_id],
            1 => [pair_id, other_id, pair_id],
            _ => [other_id, pair_id, pair_id],
        };
        return Ok((reels, CHEST_SYMBOLS[pair].pair_x100));
    }
    let non_diamond = |offset: u64| CHEST_SYMBOLS[1 + offset as usize].id;
    if roll < diamond_end {
        let first = draw(symbols - 1)?;
        let mut second = draw(symbols - 1)?;
        while second == first {
            second = draw(symbols - 1)?;
        }
        let (a, b) = (non_diamond(first), non_diamond(second));
        let diamond = CHEST_SYMBOLS[0].id;
        let reels = match draw(3)? {
            0 => [diamond, a, b],
            1 => [a, diamond, b],
            _ => [a, b, diamond],
        };
        return Ok((reels, CHEST_SINGLE_DIAMOND_X100));
    }
    let first = draw(symbols - 1)?;
    let mut second = draw(symbols - 1)?;
    while second == first {
        second = draw(symbols - 1)?;
    }
    let mut third = draw(symbols - 1)?;
    while third == first || third == second {
        third = draw(symbols - 1)?;
    }
    Ok(([non_diamond(first), non_diamond(second), non_diamond(third)], 0))
}

#[allow(dead_code)]
pub(crate) fn spin_chest_at(level: i32) -> Result<ChestSpin, StatusCode> {
    spin_chest_with_pool(level, 10_000)
}

pub(crate) fn spin_chest_with_pool(level: i32, pool_scale_bps: i64) -> Result<ChestSpin, StatusCode> {
    spin_chest_using_pool(level, pool_scale_bps, random_below)
}

#[allow(dead_code)]
pub(crate) fn spin_chest_using(
    level: i32,
    draw: impl FnMut(u64) -> Result<u64, StatusCode>,
) -> Result<ChestSpin, StatusCode> {
    spin_chest_using_pool(level, 10_000, draw)
}

pub(crate) fn spin_chest_using_pool(
    level: i32,
    pool_scale_bps: i64,
    mut draw: impl FnMut(u64) -> Result<u64, StatusCode>,
) -> Result<ChestSpin, StatusCode> {
    let (l0, m0) = spin_chest_line_using(level, pool_scale_bps, &mut draw)?;
    let (l1, m1) = spin_chest_line_using(level, pool_scale_bps, &mut draw)?;
    let (l2, m2) = spin_chest_line_using(level, pool_scale_bps, &mut draw)?;
    Ok(ChestSpin {
        reels: l1,
        lines: [l0, l1, l2],
        line_multipliers_x100: [m0, m1, m2],
        mult_x100: m0 + m1 + m2,
    })
}

/// The deal for one Minesweeper round. `board` is the secret: only revealed
/// cells and, once the round is over, the whole field ever leave this table.
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct MinesState {
    pub(crate) mines: i64,
    pub(crate) board: Vec<String>,
    pub(crate) revealed: Vec<usize>,
    pub(crate) mult_x100: i64,
    #[serde(default)]
    pub(crate) economy_level: i32,
}

#[cfg(test)]
pub(crate) fn new_mines_state_at(preset: &MinesPreset, level: i32) -> Result<MinesState, StatusCode> {
    new_mines_state_using_pool(preset, level, 10_000, random_below)
}
pub(crate) fn new_mines_state_with_pool(
    preset: &MinesPreset,
    level: i32,
    pool_scale_bps: i64,
) -> Result<MinesState, StatusCode> {
    new_mines_state_using_pool(preset, level, pool_scale_bps, random_below)
}
#[allow(dead_code)]
pub(crate) fn new_mines_state_using(
    preset: &MinesPreset,
    level: i32,
    draw: impl FnMut(u64) -> Result<u64, StatusCode>,
) -> Result<MinesState, StatusCode> {
    new_mines_state_using_pool(preset, level, 10_000, draw)
}

pub(crate) fn new_mines_state_using_pool(
    preset: &MinesPreset,
    level: i32,
    pool_scale_bps: i64,
    mut draw: impl FnMut(u64) -> Result<u64, StatusCode>,
) -> Result<MinesState, StatusCode> {
    let (mut iron, mut gold, diamond) = mines_ores(preset.mines);
    if level != 0 && draw(100)? < u64::from(level.unsigned_abs()) * 10 {
        if level < 0 {
            iron = iron.saturating_sub(1);
            gold += 1;
        } else {
            iron += 1;
            gold = gold.saturating_sub(1);
        }
    }
    // High-volatility pool nudge: swap gold/iron density slightly when pool is low or overflowing.
    if pool_scale_bps < 9_800 && gold > 1 {
        let chance = (((10_000 - pool_scale_bps) * 60) / 1_300).clamp(0, 60) as u64;
        if draw(100)? < chance {
            gold -= 1;
            iron += 1;
        }
        if pool_scale_bps < 9_100 && gold > 1 && draw(100)? < 35 {
            gold -= 1;
            iron += 1;
        }
    } else if pool_scale_bps > 10_200 && iron > 1 {
        let chance = (((pool_scale_bps - 10_000) * 60) / 1_400).clamp(0, 60) as u64;
        if draw(100)? < chance {
            iron -= 1;
            gold += 1;
        }
        if pool_scale_bps > 10_900 && iron > 1 && draw(100)? < 35 {
            iron -= 1;
            gold += 1;
        }
    }
    let mut board = Vec::with_capacity(MINES_CELLS);
    board.extend(std::iter::repeat_n("tnt".to_owned(), preset.mines));
    board.extend(std::iter::repeat_n("iron".to_owned(), iron));
    board.extend(std::iter::repeat_n("gold".to_owned(), gold));
    board.extend(std::iter::repeat_n("diamond".to_owned(), diamond));
    // Fisher-Yates, or the layout would follow the order above.
    for index in (1..board.len()).rev() {
        let swap = draw(index as u64 + 1)? as usize;
        board.swap(index, swap);
    }
    Ok(MinesState {
        mines: preset.mines as i64,
        board,
        revealed: Vec::new(),
        mult_x100: MINES_START_X100,
        economy_level: level,
    })
}

#[derive(serde::Serialize)]
pub(crate) struct MinefallPickaxeRulesView {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) durability: i64,
    pub(crate) buy_multiplier_x100: i64,
    pub(crate) description: &'static str,
}

#[derive(serde::Serialize)]
pub(crate) struct MinefallBlockRulesView {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) hp: i64,
    pub(crate) multiplier_x100: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct MinefallRulesView {
    pub(crate) grid_cols: usize,
    pub(crate) grid_rows: usize,
    pub(crate) pity_limit: i32,
    pub(crate) pickaxes: Vec<MinefallPickaxeRulesView>,
    pub(crate) blocks: Vec<MinefallBlockRulesView>,
    pub(crate) rtp_x10000: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct MinigameConfigView {
    pub(crate) min_bet: i64,
    pub(crate) max_bet: Option<i64>,
    pub(crate) economy: EconomyPolicy,
    pub(crate) chest: ChestRulesView,
    pub(crate) mines: MinesRulesView,
    pub(crate) minefall: MinefallRulesView,
}

#[derive(serde::Serialize)]
pub(crate) struct ChestSymbolView {
    pub(crate) id: &'static str,
    pub(crate) triple_x100: i64,
    pub(crate) pair_x100: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct ChestRulesView {
    pub(crate) symbols: Vec<ChestSymbolView>,
    pub(crate) single_diamond_x100: i64,
    pub(crate) triple_chance_x10000: i64,
    pub(crate) pair_chance_x10000: i64,
    pub(crate) single_diamond_chance_x10000: i64,
    pub(crate) rtp_x10000: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct MinesPresetView {
    pub(crate) mines: i64,
    pub(crate) min_safe: i64,
    pub(crate) boost_iron: i64,
    pub(crate) boost_gold: i64,
    pub(crate) boost_diamond: i64,
    pub(crate) rtp_x10000: i64,
    pub(crate) ore_adjustment_chance_x10000: i64,
    pub(crate) ore_adjustment: &'static str,
}

#[derive(serde::Serialize)]
pub(crate) struct MinesRulesView {
    pub(crate) cells: usize,
    pub(crate) min_safe: i64,
    pub(crate) starting_x100: i64,
    pub(crate) presets: Vec<MinesPresetView>,
}

/// Current public rules, calculated from the same distributions used for new rounds:
/// it is a paytable, not anybody's data.
pub(crate) async fn minigame_config(
    State(pool): State<sqlx::PgPool>,
) -> Result<impl IntoResponse, StatusCode> {
    let policy = economy_policy(&pool).await?;
    let pool_row = read_casino_pool(&pool).await?;
    let level = policy.level;
    let chance = |rolls: u64| (rolls * 10_000 / CHEST_ROLLS) as i64;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(MinigameConfigView {
            min_bet: MINIGAME_MIN_BET,
            max_bet: Some(effective_max_bet(pool_row.balance)),
            economy: policy,
            chest: ChestRulesView {
                symbols: CHEST_SYMBOLS
                    .iter()
                    .map(|symbol| ChestSymbolView {
                        id: symbol.id,
                        triple_x100: symbol.triple_x100,
                        pair_x100: symbol.pair_x100,
                    })
                    .collect(),
                single_diamond_x100: CHEST_SINGLE_DIAMOND_X100,
                triple_chance_x10000: chance(CHEST_TRIPLE_ROLLS),
                pair_chance_x10000: chance(CHEST_PAIR_ROLLS),
                single_diamond_chance_x10000: chance(chest_diamond_rolls(level)),
                rtp_x10000: chest_rtp_at(level),
            },
            mines: MinesRulesView {
                cells: MINES_CELLS,
                min_safe: MINES_MIN_SAFE,
                starting_x100: MINES_START_X100,
                presets: MINES_PRESETS
                    .iter()
                    .map(|preset| MinesPresetView {
                        mines: preset.mines as i64,
                        min_safe: MINES_MIN_SAFE,
                        boost_iron: preset.boost_iron,
                        boost_gold: preset.boost_gold,
                        boost_diamond: preset.boost_diamond,
                        rtp_x10000: mines_rtp_at(preset, level),
                        ore_adjustment_chance_x10000: i64::from(level.abs()) * 1000,
                        ore_adjustment: if level < 0 {
                            "iron_to_gold"
                        } else if level > 0 {
                            "gold_to_iron"
                        } else {
                            "none"
                        },
                    })
                    .collect(),
            },
            minefall: MinefallRulesView {
                grid_cols: MINEFALL_COLS,
                grid_rows: MINEFALL_ROWS,
                pity_limit: MINEFALL_PITY_LIMIT,
                pickaxes: [
                    (MinefallPickaxe::Wooden, "Wooden Pickaxe", "Low-volatility starter pickaxe with steady returns."),
                    (MinefallPickaxe::Stone, "Stone Pickaxe", "Balanced stone tool built to reach Gold veins."),
                    (MinefallPickaxe::Iron, "Iron Pickaxe", "Reliable miner reach for Diamond 2x2 veins."),
                    (MinefallPickaxe::Diamond, "Diamond Pickaxe", "Deepest run into Emerald veins and TNT chains."),
                ]
                .into_iter()
                .map(|(pick, name, description)| MinefallPickaxeRulesView {
                    id: pick.as_str(),
                    name,
                    durability: pick.base_durability(),
                    buy_multiplier_x100: pick.buy_mult_x100(),
                    description,
                })
                .collect(),
                blocks: [
                    (MinefallBlock::Dirt, "Dirt"),
                    (MinefallBlock::Stone, "Stone"),
                    (MinefallBlock::CopperOre, "Copper"),
                    (MinefallBlock::RedstoneOre, "Redstone"),
                    (MinefallBlock::GoldOre, "Gold"),
                    (MinefallBlock::DiamondOre, "Diamond"),
                    (MinefallBlock::EmeraldOre, "Emerald"),
                    (MinefallBlock::Tnt, "TNT"),
                    (MinefallBlock::UpgradeArrow, "Upgrade Arrow"),
                    (MinefallBlock::Workbench, "Workbench"),
                    (MinefallBlock::Slime, "Slime Block"),
                ]
                .into_iter()
                .map(|(block, name)| MinefallBlockRulesView {
                    id: block.as_str(),
                    name,
                    hp: block.base_hp(),
                    multiplier_x100: block.ore_boost_x100(),
                })
                .collect(),
                rtp_x10000: minefall_rtp_at(level),
            },
        }),
    ))
}

#[derive(serde::Serialize)]
pub(crate) struct ChestSpinView {
    pub(crate) economy_level: i32,
    pub(crate) rtp_x10000: i64,
    pub(crate) round_id: String,
    pub(crate) bet: i64,
    pub(crate) reels: Vec<String>,
    #[serde(default)]
    pub(crate) lines: Vec<Vec<String>>,
    #[serde(default)]
    pub(crate) line_multipliers_x100: Vec<i64>,
    pub(crate) multiplier_x100: i64,
    pub(crate) payout: i64,
    pub(crate) balance: i64,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct ChestState {
    pub(crate) reels: Vec<String>,
    #[serde(default)]
    pub(crate) lines: Vec<Vec<String>>,
    #[serde(default)]
    pub(crate) line_multipliers_x100: Vec<i64>,
    pub(crate) mult_x100: i64,
    #[serde(default)]
    pub(crate) economy_level: i32,
}

#[derive(serde::Serialize)]
pub(crate) struct MinesCellView {
    pub(crate) cell: i64,
    pub(crate) content: String,
}

#[derive(serde::Serialize)]
pub(crate) struct MinesRoundView {
    pub(crate) round_id: String,
    pub(crate) payer_uuid: String,
    pub(crate) economy_level: i32,
    pub(crate) rtp_x10000: i64,
    pub(crate) bet: i64,
    pub(crate) mines: i64,
    pub(crate) min_safe: i64,
    pub(crate) multiplier_x100: i64,
    pub(crate) cashout: i64,
    pub(crate) status: String,
    pub(crate) outcome: Option<String>,
    pub(crate) payout: i64,
    pub(crate) balance: i64,
    /// Only cells the player has already opened, plus the whole field once settled.
    pub(crate) revealed: Vec<MinesCellView>,
}

#[derive(serde::Serialize)]
pub(crate) struct MinigameStateView {
    pub(crate) active: Option<MinesRoundView>,
    pub(crate) minefall_miss_streak: i32,
    pub(crate) minefall_pity_max_bet: i64,
}

#[derive(serde::Deserialize)]
pub(crate) struct ChestSpinRequest {
    pub(crate) uuid: String,
    pub(crate) bet: i64,
    /// The browser's own id for this spin, reused when it retries. Never the round id.
    pub(crate) client_id: String,
    #[serde(default)]
    pub(crate) economy_level: i32,
}

#[derive(serde::Deserialize)]
pub(crate) struct MinesStartRequest {
    pub(crate) uuid: String,
    pub(crate) bet: i64,
    pub(crate) mines: i64,
    #[serde(default)]
    pub(crate) economy_level: i32,
}

#[derive(serde::Deserialize)]
pub(crate) struct MinesRevealRequest {
    pub(crate) round_id: String,
    pub(crate) cell: i64,
}

#[derive(serde::Deserialize)]
pub(crate) struct MinesCashoutRequest {
    pub(crate) round_id: String,
}

pub(crate) fn validate_bet(bet: i64) -> Result<i64, StatusCode> {
    if bet >= MINIGAME_MIN_BET {
        Ok(bet)
    } else {
        Err(StatusCode::BAD_REQUEST)
    }
}

pub(crate) fn minigame_payout_floor(bet: i64, mult_x100: i64) -> i64 {
    if bet <= 0 || mult_x100 <= 0 {
        return 0;
    }
    ((i128::from(bet) * i128::from(mult_x100)) / 100)
        .min(i128::from(i64::MAX)) as i64
}

pub(crate) fn minigame_payout_round(bet: i64, mult_x100: i64) -> i64 {
    if bet <= 0 || mult_x100 <= 0 {
        return 0;
    }
    ((i128::from(bet) * i128::from(mult_x100) + 50) / 100)
        .min(i128::from(i64::MAX)) as i64
}

/// Take a stake out of one player's balance. The `coins >=` guard and the
/// `CHECK (coins >= 0)` on the column mean a balance can never go negative, even
/// with two requests racing; `None` is "not enough coins", never "went negative".
pub(crate) async fn debit_coins(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    uuid: &str,
    amount: i64,
) -> Result<i64, StatusCode> {
    let balance: Option<i64> = sqlx::query_scalar(
        "UPDATE player_stats SET coins = coins - $1 WHERE uuid = $2 AND coins >= $1 RETURNING coins",
    )
    .bind(amount)
    .bind(uuid)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| internal_error(e))?;
    balance.ok_or(StatusCode::CONFLICT)
}

pub(crate) async fn credit_coins(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    uuid: &str,
    amount: i64,
) -> Result<i64, StatusCode> {
    sqlx::query_scalar("UPDATE player_stats SET coins = coins + $1 WHERE uuid = $2 AND coins <= 9223372036854775807 - $1 RETURNING coins")
        .bind(amount)
        .bind(uuid)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|e| internal_error(e))?
        .ok_or(StatusCode::CONFLICT)
}

#[allow(dead_code)]
pub(crate) async fn payer_balance<'e, E>(executor: E, uuid: &str) -> Result<i64, StatusCode>
where E: sqlx::Executor<'e, Database = sqlx::Postgres> {
    let balance: Option<i64> = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1")
        .bind(uuid)
        .fetch_optional(executor)
        .await
        .map_err(|e| internal_error(e))?;
    Ok(balance.unwrap_or(0))
}

pub(crate) async fn debit_bank_coins(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: i64,
    amount: i64,
) -> Result<i64, StatusCode> {
    let balance: Option<i64> = sqlx::query_scalar(
        "UPDATE users SET bank_coins = bank_coins - $1 WHERE id = $2 AND bank_coins >= $1 RETURNING bank_coins",
    )
    .bind(amount)
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| internal_error(e))?;
    balance.ok_or(StatusCode::CONFLICT)
}

pub(crate) async fn credit_bank_coins(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: i64,
    amount: i64,
) -> Result<i64, StatusCode> {
    sqlx::query_scalar("UPDATE users SET bank_coins = bank_coins + $1 WHERE id = $2 AND bank_coins <= 9223372036854775807 - $1 RETURNING bank_coins")
        .bind(amount)
        .bind(user_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|e| internal_error(e))?
        .ok_or(StatusCode::CONFLICT)
}

pub(crate) async fn user_bank_balance<'e, E>(executor: E, user_id: i64) -> Result<i64, StatusCode>
where E: sqlx::Executor<'e, Database = sqlx::Postgres> {
    let balance: Option<i64> = sqlx::query_scalar("SELECT bank_coins FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(executor)
        .await
        .map_err(|e| internal_error(e))?;
    Ok(balance.unwrap_or(0))
}

pub(crate) async fn record_bank_ledger(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: i64,
    player_uuid: Option<&str>,
    delta: i64,
    balance: i64,
    reason: &str,
) -> Result<(), StatusCode> {
    sqlx::query(
        "INSERT INTO bank_ledger (user_id, player_uuid, delta, balance, reason) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(user_id)
    .bind(player_uuid)
    .bind(delta)
    .bind(balance)
    .bind(reason)
    .execute(&mut **tx)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(())
}

/// The Minesweeper round this user already paid for, if any.
pub(crate) async fn active_mines_round<'e, E>(executor: E, user_id: i64) -> Result<Option<StoredRound>, StatusCode>
where E: sqlx::Executor<'e, Database = sqlx::Postgres> {
    let row = sqlx::query(
        "SELECT id::text AS id, uuid, bet, status, payout, outcome, state::text AS state
           FROM minigame_rounds
          WHERE user_id = $1 AND game = 'minesweeper' AND status = 'active'",
    )
    .bind(user_id)
    .fetch_optional(executor)
    .await
    .map_err(|e| internal_error(e))?;
    match row {
        Some(row) => Ok(Some(stored_round(&row)?)),
        None => Ok(None),
    }
}

/// Rounds whose player walked away keep their stake; this settles them so the
/// player can start again. Run before anything that starts a round.
pub(crate) async fn expire_stale_rounds(pool: &sqlx::PgPool, user_id: i64) -> Result<(), StatusCode> {
    sqlx::query(
        "UPDATE minigame_rounds SET status = 'settled', outcome = 'expired', settled_at = now()
         WHERE user_id = $1 AND status = 'active'
           AND created_at < now() - make_interval(secs => $2)",
    )
    .bind(user_id)
    .bind(MINIGAME_ROUND_TTL_SECONDS as f64)
    .execute(pool)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(())
}

pub(crate) struct StoredRound {
    pub(crate) id: String,
    pub(crate) uuid: String,
    pub(crate) bet: i64,
    pub(crate) status: String,
    pub(crate) payout: i64,
    pub(crate) outcome: Option<String>,
    pub(crate) state: String,
}

impl StoredRound {
    pub(crate) fn mines_state(&self) -> Result<MinesState, StatusCode> {
        serde_json::from_str(&self.state).map_err(|e| internal_error(e))
    }
}

pub(crate) fn stored_round(row: &sqlx::postgres::PgRow) -> Result<StoredRound, StatusCode> {
    Ok(StoredRound {
        id: row.try_get("id").map_err(|e| internal_error(e))?,
        uuid: row.try_get("uuid").map_err(|e| internal_error(e))?,
        bet: row.try_get("bet").map_err(|e| internal_error(e))?,
        status: row.try_get("status").map_err(|e| internal_error(e))?,
        payout: row.try_get("payout").map_err(|e| internal_error(e))?,
        outcome: row.try_get("outcome").map_err(|e| internal_error(e))?,
        state: row.try_get("state").map_err(|e| internal_error(e))?,
    })
}

pub(crate) fn mines_view(round: &StoredRound, state: &MinesState, balance: i64) -> MinesRoundView {
    // A finished round shows the whole field: there is no secret left to keep and
    // the player should see where the TNT was.
    let settled = round.status == "settled";
    let cells: Vec<usize> = if settled {
        (0..state.board.len()).collect()
    } else {
        state.revealed.clone()
    };
    let revealed = cells
        .into_iter()
        .filter_map(|cell| {
            state
                .board
                .get(cell)
                .map(|content| MinesCellView { cell: cell as i64, content: content.clone() })
        })
        .collect();
    MinesRoundView {
        round_id: round.id.clone(),
        payer_uuid: round.uuid.clone(),
        economy_level: state.economy_level,
        rtp_x10000: mines_rtp_at(
            mines_preset(state.mines).expect("stored preset"),
            state.economy_level,
        ),
        bet: round.bet,
        mines: state.mines,
        min_safe: MINES_MIN_SAFE,
        multiplier_x100: state.mult_x100,
        cashout: minigame_payout_floor(round.bet, state.mult_x100),
        status: round.status.clone(),
        outcome: round.outcome.clone(),
        payout: round.payout,
        balance,
        revealed,
    }
}

/// Lock the caller's own round, or answer 404 for anything else — including a
/// round that belongs to another account, which this must not reveal.
pub(crate) async fn lock_mines_round(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: i64,
    round_id: &str,
) -> Result<StoredRound, StatusCode> {
    // Expiry is enforced on every action under the same row lock as settlement.
    // A tab left open cannot bypass the deadline by avoiding GET /state.
    sqlx::query("UPDATE minigame_rounds SET status='settled', outcome='expired', settled_at=now()
        WHERE id=$1::uuid AND user_id=$2 AND game='minesweeper' AND status='active'
        AND created_at < now() - make_interval(secs => $3)")
        .bind(round_id).bind(user_id).bind(MINIGAME_ROUND_TTL_SECONDS as f64)
        .execute(&mut **tx).await.map_err(|e| internal_error(e))?;
    let row = sqlx::query(
        "SELECT id::text AS id, uuid, bet, status, payout, outcome, state::text AS state
           FROM minigame_rounds
          WHERE id = $1::uuid AND user_id = $2 AND game = 'minesweeper' FOR UPDATE",
    )
    .bind(round_id)
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| internal_error(e))?
    .ok_or(StatusCode::NOT_FOUND)?;
    stored_round(&row)
}

pub(crate) async fn settle_round(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    round_id: &str,
    outcome: &str,
    payout: i64,
    state: &MinesState,
) -> Result<(), StatusCode> {
    let state = serde_json::to_string(state).map_err(|e| internal_error(e))?;
    sqlx::query(
        "UPDATE minigame_rounds
            SET status = 'settled', outcome = $2, payout = $3, settled_at = now(), state = $4::jsonb
          WHERE id = $1::uuid",
    )
    .bind(round_id)
    .bind(outcome)
    .bind(payout)
    .bind(&state)
    .execute(&mut **tx)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(())
}

pub(crate) async fn return_chest_spin<'e, E>(
    executor: E,
    user_id: i64,
    client_id: &str,
) -> Result<Option<ChestSpinView>, StatusCode>
where E: sqlx::Executor<'e, Database = sqlx::Postgres> {
    let row = sqlx::query(
        "SELECT r.id::text AS id, r.bet, r.payout, r.state::text AS state,
                u.bank_coins AS balance
           FROM minigame_rounds r
           JOIN users u ON u.id = r.user_id
          WHERE r.user_id = $1 AND r.client_id = $2::uuid AND r.game = 'lucky_chest'",
    )
    .bind(user_id)
    .bind(client_id)
    .fetch_optional(executor)
    .await
    .map_err(|e| internal_error(e))?;
    let Some(row) = row else { return Ok(None) };
    let state: String = row.try_get("state").map_err(|e| internal_error(e))?;
    let state: ChestState =
        serde_json::from_str(&state).map_err(|e| internal_error(e))?;
    Ok(Some(ChestSpinView {
        economy_level: state.economy_level,
        rtp_x10000: chest_rtp_at(state.economy_level),
        round_id: row.try_get("id").map_err(|e| internal_error(e))?,
        bet: row.try_get("bet").map_err(|e| internal_error(e))?,
        reels: state.reels,
        lines: state.lines,
        line_multipliers_x100: state.line_multipliers_x100,
        multiplier_x100: state.mult_x100,
        payout: row.try_get("payout").map_err(|e| internal_error(e))?,
        balance: row.try_get("balance").map_err(|e| internal_error(e))?,
    }))
}

pub(crate) const MINEFALL_COLS: usize = 10;
pub(crate) const MINEFALL_ROWS: usize = 600;
pub(crate) const MINEFALL_PITY_LIMIT: i32 = 7;
/// Pickaxe chance per 1000 on an ordinary spin. With the pity guarantee this lands
/// a pickaxe on ~39% of spins; times the average drop it returns about 95%.
pub(crate) const MINEFALL_HIT_PER_1000: u64 = 386;
/// No policy level or pool balance may push the average return to a player edge.
pub(crate) const MINEFALL_MAX_RTP_X10000: i64 = 9_900;
pub(crate) const MINEFALL_ENLARGE_TICKS: i32 = 180;

pub(crate) fn minefall_rtp_at(level: i32) -> i64 {
    MINEFALL_BASE_RTP_X10000 + i64::from(level) * 150
}

/// The tables below are balanced for this return; everything else scales from it.
pub(crate) const MINEFALL_BASE_RTP_X10000: i64 = 9_500;

/// Basis points applied to a drop's ore multiplier for this policy level and pool.
/// This is the only place either of them touches the odds.
pub(crate) fn minefall_payout_scale_bps(level: i32, pool_scale_bps: i64) -> i64 {
    let target = (minefall_rtp_at(level) * pool_scale_bps / 10_000).min(MINEFALL_MAX_RTP_X10000);
    target * 10_000 / MINEFALL_BASE_RTP_X10000
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MinefallPickaxe {
    Wooden,
    Stone,
    Iron,
    Diamond,
}

impl MinefallPickaxe {
    pub(crate) fn from_str(s: &str) -> Option<Self> {
        match s {
            "wooden" => Some(Self::Wooden),
            "stone" => Some(Self::Stone),
            "iron" => Some(Self::Iron),
            "diamond" => Some(Self::Diamond),
            _ => None,
        }
    }

    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            Self::Wooden => "wooden",
            Self::Stone => "stone",
            Self::Iron => "iron",
            Self::Diamond => "diamond",
        }
    }

    pub(crate) fn base_durability(&self) -> i64 {
        match self {
            Self::Wooden => 100,
            Self::Stone => 150,
            Self::Iron => 200,
            Self::Diamond => 400,
        }
    }

    pub(crate) fn buy_mult_x100(&self) -> i64 {
        match self {
            Self::Wooden => 185,
            Self::Stone => 343,
            Self::Iron => 530,
            Self::Diamond => 709,
        }
    }

    pub(crate) fn next_tier(&self) -> Self {
        match self {
            Self::Wooden => Self::Stone,
            Self::Stone => Self::Iron,
            Self::Iron | Self::Diamond => Self::Diamond,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MinefallBlock {
    Air,
    GrassDirt,
    Dirt,
    Stone,
    Deepslate,
    CopperOre,
    RedstoneOre,
    GoldOre,
    DiamondOre,
    EmeraldOre,
    Tnt,
    UpgradeArrow,
    Workbench,
    Slime,
}

impl MinefallBlock {
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            Self::Air => "air",
            Self::GrassDirt => "grass_dirt",
            Self::Dirt => "dirt",
            Self::Stone => "stone",
            Self::Deepslate => "deepslate",
            Self::CopperOre => "copper_ore",
            Self::RedstoneOre => "redstone_ore",
            Self::GoldOre => "gold_ore",
            Self::DiamondOre => "diamond_ore",
            Self::EmeraldOre => "emerald_ore",
            Self::Tnt => "tnt",
            Self::UpgradeArrow => "upgrade_arrow",
            Self::Workbench => "workbench",
            Self::Slime => "slime",
        }
    }

    pub(crate) fn base_hp(&self) -> i64 {
        match self {
            Self::Air => 0,
            Self::GrassDirt | Self::Dirt | Self::Stone | Self::Deepslate => 1,
            Self::Tnt | Self::UpgradeArrow | Self::Workbench | Self::Slime => 1,
            Self::CopperOre => 2,
            Self::RedstoneOre => 2,
            Self::GoldOre => 3,
            Self::DiamondOre => 4,
            Self::EmeraldOre => 6,
        }
    }

    pub(crate) fn is_ore(&self) -> bool {
        matches!(
            self,
            Self::CopperOre
                | Self::RedstoneOre
                | Self::GoldOre
                | Self::DiamondOre
                | Self::EmeraldOre
        )
    }

    pub(crate) fn ore_boost_x100(&self) -> i64 {
        match self {
            Self::CopperOre => 2,
            Self::RedstoneOre => 5,
            Self::GoldOre => 15,
            Self::DiamondOre => 45,
            Self::EmeraldOre => 120,
            _ => 0,
        }
    }
}

pub(crate) fn minefall_rng_next(state: &mut u32) -> u32 {
    let mut x = *state;
    if x == 0 {
        x = 0x9e37_79b9;
    }
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    x
}

pub(crate) fn minefall_rng_below(state: &mut u32, bound: u32) -> u32 {
    if bound <= 1 {
        return 0;
    }
    minefall_rng_next(state) % bound
}

pub(crate) fn roll_minefall_reel(
    guaranteed: bool,
    mut draw: impl FnMut(u64) -> Result<u64, StatusCode>,
) -> Result<Option<MinefallPickaxe>, StatusCode> {
    if !guaranteed && draw(1000)? >= MINEFALL_HIT_PER_1000 {
        return Ok(None);
    }
    let tier_roll = draw(1000)?;
    let tier = if tier_roll < 700 {
        MinefallPickaxe::Wooden
    } else if tier_roll < 900 {
        MinefallPickaxe::Stone
    } else if tier_roll < 980 {
        MinefallPickaxe::Iron
    } else {
        MinefallPickaxe::Diamond
    };
    Ok(Some(tier))
}

/// The largest stake the current miss streak guarantees a pickaxe for: the
/// smallest stake among the spins that built it. Without this, a streak built on
/// minimum bets would hand one maximum bet a drop worth ~2.4x its stake.
pub(crate) async fn minefall_pity_max_bet<'e, E>(
    executor: E,
    user_id: i64,
    streak: i32,
) -> Result<i64, StatusCode>
where E: sqlx::Executor<'e, Database = sqlx::Postgres> {
    sqlx::query_scalar::<_, Option<i64>>(
        "SELECT min(bet)::bigint FROM (
             SELECT bet FROM minigame_rounds
              WHERE user_id = $1 AND game = 'minefall' AND state->>'mode' = 'spin'
              ORDER BY created_at DESC LIMIT $2) missed",
    )
    .bind(user_id)
    .bind(i64::from(streak.max(0)))
    .fetch_one(executor)
    .await
    .map(|bet| bet.unwrap_or(0))
    .map_err(|e| internal_error(e))
}

pub(crate) fn stamp_minefall_vein(
    grid: &mut [Vec<MinefallBlock>],
    rng: &mut u32,
    r: usize,
    c: usize,
    h: usize,
    w: usize,
    block: MinefallBlock,
) {
    for dr in 0..h {
        let nr = r + dr;
        if nr >= MINEFALL_ROWS {
            break;
        }
        for dc in 0..w {
            let nc = c + dc;
            if nc >= MINEFALL_COLS {
                break;
            }
            if h >= 3
                && w >= 3
                && (dr == 0 || dr + 1 == h)
                && (dc == 0 || dc + 1 == w)
                && minefall_rng_below(rng, 100) < 35
            {
                continue;
            }
            grid[nr][nc] = block;
        }
    }
}

pub(crate) fn generate_minefall_grid(seed: u32) -> Vec<Vec<MinefallBlock>> {
    let mut rng = if seed == 0 { 0x9e37_79b9 } else { seed };
    let mut grid = vec![vec![MinefallBlock::Stone; MINEFALL_COLS]; MINEFALL_ROWS];

    for cell in &mut grid[0] {
        *cell = MinefallBlock::GrassDirt;
    }
    for r in 1..4 {
        for cell in &mut grid[r] {
            let roll = minefall_rng_below(&mut rng, 100) as i32;
            *cell = if r == 3 && roll < 12 {
                MinefallBlock::CopperOre
            } else {
                MinefallBlock::Dirt
            };
        }
    }

    // 1. Fill base strata rock (Stone transitioning to Deepslate deeper)
    for r in 4..MINEFALL_ROWS {
        for c in 0..MINEFALL_COLS {
            let rock_roll = minefall_rng_below(&mut rng, 100) as i32;
            grid[r][c] = if r < 7 && rock_roll < 35 {
                MinefallBlock::Dirt
            } else if r < 30 {
                MinefallBlock::Stone
            } else if r < 75 {
                if rock_roll < 55 {
                    MinefallBlock::Stone
                } else {
                    MinefallBlock::Deepslate
                }
            } else {
                MinefallBlock::Deepslate
            };
        }
    }

    // 2. Stamp large contiguous ore veins per depth stratum
    for r in 4..MINEFALL_ROWS {
        let anchors = 1 + minefall_rng_below(&mut rng, 2);
        for _ in 0..anchors {
            let roll = minefall_rng_below(&mut rng, 1000) as i32;
            let c = minefall_rng_below(&mut rng, MINEFALL_COLS as u32) as usize;
            let shape = minefall_rng_below(&mut rng, 4);
            let (h, w) = match shape {
                0 => (3, 3),
                1 => (3, 4),
                2 => (2, 3),
                _ => (2, 2),
            };
            if r < 28 {
                if roll < 212 {
                    stamp_minefall_vein(&mut grid, &mut rng, r, c, h, w, MinefallBlock::CopperOre);
                } else if roll < 302 {
                    stamp_minefall_vein(&mut grid, &mut rng, r, c, 2, 3, MinefallBlock::RedstoneOre);
                } else if roll < 386 {
                    stamp_minefall_vein(&mut grid, &mut rng, r, c, 2, 3, MinefallBlock::GoldOre);
                } else if r >= 4 && roll < 420 {
                    stamp_minefall_vein(&mut grid, &mut rng, r, c, 2, 2, MinefallBlock::DiamondOre);
                }
            } else if r < 95 {
                if roll < 215 {
                    stamp_minefall_vein(&mut grid, &mut rng, r, c, h, w, MinefallBlock::CopperOre);
                } else if roll < 322 {
                    stamp_minefall_vein(&mut grid, &mut rng, r, c, 2, 3, MinefallBlock::RedstoneOre);
                } else if roll < 390 {
                    stamp_minefall_vein(&mut grid, &mut rng, r, c, 2, 2, MinefallBlock::GoldOre);
                } else if roll < 412 {
                    stamp_minefall_vein(&mut grid, &mut rng, r, c, 2, 2, MinefallBlock::DiamondOre);
                } else if roll < 418 {
                    stamp_minefall_vein(&mut grid, &mut rng, r, c, 1, 2, MinefallBlock::EmeraldOre);
                }
            } else if roll < 185 {
                stamp_minefall_vein(&mut grid, &mut rng, r, c, h, w, MinefallBlock::CopperOre);
            } else if roll < 265 {
                stamp_minefall_vein(&mut grid, &mut rng, r, c, 2, 3, MinefallBlock::RedstoneOre);
            } else if roll < 308 {
                stamp_minefall_vein(&mut grid, &mut rng, r, c, 2, 2, MinefallBlock::GoldOre);
            } else if roll < 322 {
                stamp_minefall_vein(&mut grid, &mut rng, r, c, 2, 2, MinefallBlock::DiamondOre);
            } else if roll < 327 {
                stamp_minefall_vein(&mut grid, &mut rng, r, c, 1, 2, MinefallBlock::EmeraldOre);
            }
        }

        // 3. Place tactical special blocks (TNT, Enlarge Arrow, Workbench, Slime)
        let sp_roll = minefall_rng_below(&mut rng, 1000);
        let sp_col = minefall_rng_below(&mut rng, MINEFALL_COLS as u32) as usize;
        let wb_end = if r < 28 { 292 } else { 255 };
        if sp_roll < 135 {
            grid[r][sp_col] = MinefallBlock::Tnt;
        } else if sp_roll < 235 {
            grid[r][sp_col] = MinefallBlock::UpgradeArrow;
        } else if sp_roll < wb_end {
            grid[r][sp_col] = MinefallBlock::Workbench;
        } else if sp_roll < 365 {
            grid[r][sp_col] = MinefallBlock::Slime;
        }
    }

    grid
}

pub(crate) struct MinefallSimResult {
    pub(crate) final_pickaxe: MinefallPickaxe,
    pub(crate) ores_collected: std::collections::BTreeMap<String, i64>,
    pub(crate) multiplier_x100: i64,
    pub(crate) max_depth: usize,
    pub(crate) hits: i64,
    pub(crate) tnt_blasts: i64,
    pub(crate) workbenches: i64,
    pub(crate) arrows: i64,
}

pub(crate) fn simulate_minefall_physics(
    start_pickaxe: MinefallPickaxe,
    seed: u32,
) -> MinefallSimResult {
    let mut grid = generate_minefall_grid(seed);
    let mut hp_grid: Vec<Vec<i64>> = grid
        .iter()
        .map(|row| row.iter().map(|b| b.base_hp()).collect())
        .collect();
    let mut cooldown_grid = vec![vec![0i32; MINEFALL_COLS]; MINEFALL_ROWS];

    // Physics PRNG runs from an independent offset of seed so grid generation never shifts.
    let mut phys_rng = seed.wrapping_mul(0x45d9_f3b).wrapping_add(1);
    if phys_rng == 0 {
        phys_rng = 0x1234_5678;
    }

    let mut pickaxe = start_pickaxe;
    let mut hp = pickaxe.base_durability();
    let mut scale_x100: i32 = 100;
    let mut enlarge_ticks: i32 = 0;

    // Position in milli-tiles: x in [0, 10000], y starts above row 0; base pickaxe is ~2 tiles wide (half = 880).
    let mut x: i32 = 5000;
    let mut y: i32 = -1100;
    let init_dir = if minefall_rng_below(&mut phys_rng, 2) == 0 { 1 } else { -1 };
    let mut vx: i32 = init_dir * (55 + minefall_rng_below(&mut phys_rng, 45) as i32);
    let mut vy: i32 = 175;

    let mut ores_collected = std::collections::BTreeMap::new();
    let mut multiplier_x100: i64 = 0;
    let mut max_depth: usize = 0;
    let mut hits: i64 = 0;
    let mut tnt_blasts: i64 = 0;
    let mut workbenches: i64 = 0;
    let mut arrows: i64 = 0;

    'ticks: for _tick in 0..15000 {
        if hp <= 0 {
            break;
        }
        if enlarge_ticks > 0 {
            enlarge_ticks -= 1;
            if enlarge_ticks == 0 {
                scale_x100 = 100;
            }
        }

        // Decrement per-cell hit cooldowns around pickaxe vertically
        let row_approx = y.div_euclid(1000);
        let min_cd_row = (row_approx - 4).clamp(0, (MINEFALL_ROWS - 1) as i32) as usize;
        let max_cd_row = (row_approx + 5).clamp(0, (MINEFALL_ROWS - 1) as i32) as usize;
        if min_cd_row <= max_cd_row {
            for row in &mut cooldown_grid[min_cd_row..=max_cd_row] {
                for cd in row.iter_mut() {
                    if *cd > 0 {
                        *cd -= 1;
                    }
                }
            }
        }

        vy = (vy + 18).min(360);
        vx = vx.clamp(-135, 135);
        let tick_vx = vx;
        let tick_vy = vy;

        for sub in 0..2 {
            let step_vx = if sub == 0 { tick_vx - tick_vx / 2 } else { tick_vx / 2 };
            let step_vy = if sub == 0 { tick_vy - tick_vy / 2 } else { tick_vy / 2 };
            let prev_y = y;
            x += step_vx;
            y += step_vy;

            let half = (880 * scale_x100) / 100;
            let shaft_w = (MINEFALL_COLS as i32) * 1000;
            if x - half < 0 {
                x = half;
                vx = ((vx.abs() * 72) / 100 + 32).min(135);
                if vy > -115 {
                    vy = -115;
                }
            } else if x + half > shaft_w {
                x = shaft_w - half;
                vx = -((vx.abs() * 72) / 100 + 32).min(135);
                if vy > -115 {
                    vy = -115;
                }
            }

            if y >= (MINEFALL_ROWS as i32) * 1000 {
                break 'ticks;
            }
            if y + half < 0 {
                continue;
            }

            for _pass in 0..4 {
                let r0 = ((y - half).div_euclid(1000)).clamp(0, (MINEFALL_ROWS - 1) as i32) as usize;
                let r1 = ((y + half).div_euclid(1000)).clamp(0, (MINEFALL_ROWS - 1) as i32) as usize;
                let c0 = ((x - half).div_euclid(1000)).clamp(0, (MINEFALL_COLS - 1) as i32) as usize;
                let c1 = ((x + half).div_euclid(1000)).clamp(0, (MINEFALL_COLS - 1) as i32) as usize;

                if y >= 0 && r0 > max_depth {
                    max_depth = r0;
                }

                // Find overlapped solid block with minimum penetration overlap
                let mut best_cell: Option<(usize, usize, i32, i32, i32)> = None;
                for r in r0..=r1 {
                    for c in c0..=c1 {
                        if grid[r][c] == MinefallBlock::Air {
                            continue;
                        }
                        let cx = c as i32 * 1000 + 500;
                        let cy = r as i32 * 1000 + 500;
                        let ox = (half + 500) - (x - cx).abs();
                        let oy = (half + 500) - (y - cy).abs();
                        if ox > 0 && oy > 0 {
                            let min_o = ox.min(oy);
                            let better = match best_cell {
                                None => true,
                                Some((_, _, _, _, best_min_o)) => min_o < best_min_o,
                            };
                            if better {
                                best_cell = Some((r, c, ox, oy, min_o));
                            }
                        }
                    }
                }

                let Some((r, c, ox, oy, _)) = best_cell else {
                    break;
                };

                let block = grid[r][c];
                let will_break = cooldown_grid[r][c] == 0 && hp_grid[r][c] <= 1;
                let cx = c as i32 * 1000 + 500;
                let top_edge = r as i32 * 1000;
                let bot_edge = (r as i32 + 1) * 1000;
                let came_from_above = vy > 0 && prev_y + half <= top_edge + 260;
                let came_from_below = vy < 0 && prev_y - half >= bot_edge - 260;

                let mut apply_top_bounce = |vx_ref: &mut i32, vy_ref: &mut i32, y_ref: &mut i32| {
                    *y_ref = top_edge - half;
                    if block == MinefallBlock::Slime {
                        *vy_ref = -315;
                    } else if will_break {
                        *vy_ref = -135;
                    } else {
                        *vy_ref = -((vy_ref.abs() * 62 / 100).clamp(175, 220));
                    }
                    let (kick_range, kick_half) = if block == MinefallBlock::Slime { (121u32, 60i32) } else { (81u32, 40i32) };
                    let kick = (minefall_rng_below(&mut phys_rng, kick_range) as i32) - kick_half;
                    *vx_ref = ((*vx_ref * 78 / 100) + kick).clamp(-135, 135);
                    if vx_ref.abs() < 32 {
                        let nudge = if minefall_rng_below(&mut phys_rng, 2) == 0 { 42 } else { -42 };
                        *vx_ref += nudge;
                    }
                };

                if came_from_above {
                    apply_top_bounce(&mut vx, &mut vy, &mut y);
                } else if came_from_below {
                    y = bot_edge + half;
                    vy = (vy.abs() * 45 / 100).max(55);
                } else if ox < oy {
                    if x < cx {
                        x -= ox;
                    } else {
                        x += ox;
                    }
                    vx = if x < cx {
                        -((vx.abs() * 70 / 100 + 30).min(135))
                    } else {
                        (vx.abs() * 70 / 100 + 30).min(135)
                    };
                    if vy > -105 {
                        vy = -105;
                    }
                } else {
                    let cy = r as i32 * 1000 + 500;
                    if y < cy {
                        apply_top_bounce(&mut vx, &mut vy, &mut y);
                    } else {
                        y = bot_edge + half;
                        vy = (vy.abs() * 45 / 100).max(55);
                    }
                }

                if cooldown_grid[r][c] == 0 {
                    cooldown_grid[r][c] = 2;
                    hp -= 1;
                    hits += 1;
                    hp_grid[r][c] -= 1;
                    if hp_grid[r][c] <= 0 {
                        grid[r][c] = MinefallBlock::Air;
                        match block {
                            MinefallBlock::Tnt => {
                                let mut queue = std::collections::VecDeque::new();
                                queue.push_back((r, c));
                                while let Some((tr, tc)) = queue.pop_front() {
                                    tnt_blasts += 1;
                                    for dr in -1i32..=1 {
                                        for dc in -1i32..=1 {
                                            let nr = tr as i32 + dr;
                                            let nc = tc as i32 + dc;
                                            if nr >= 1
                                                && nr < MINEFALL_ROWS as i32
                                                && nc >= 0
                                                && nc < MINEFALL_COLS as i32
                                            {
                                                let ur = nr as usize;
                                                let uc = nc as usize;
                                                let b = grid[ur][uc];
                                                if b == MinefallBlock::Air {
                                                    continue;
                                                }
                                                grid[ur][uc] = MinefallBlock::Air;
                                                hp_grid[ur][uc] = 0;
                                                if b == MinefallBlock::Tnt {
                                                    queue.push_back((ur, uc));
                                                } else if b.is_ore() {
                                                    multiplier_x100 += b.ore_boost_x100();
                                                    *ores_collected.entry(b.as_str().to_string()).or_insert(0) += 1;
                                                }
                                            }
                                        }
                                    }
                                }
                                vy = -255;
                                let tnt_dir = if minefall_rng_below(&mut phys_rng, 2) == 0 { 1 } else { -1 };
                                let tnt_kick = tnt_dir * (55 + minefall_rng_below(&mut phys_rng, 50) as i32);
                                vx = (vx + tnt_kick).clamp(-135, 135);
                            }
                            MinefallBlock::UpgradeArrow => {
                                arrows += 1;
                                scale_x100 = (scale_x100 + 35).min(200);
                                enlarge_ticks = MINEFALL_ENLARGE_TICKS;
                            }
                            MinefallBlock::Workbench => {
                                workbenches += 1;
                                pickaxe = pickaxe.next_tier();
                                hp = pickaxe.base_durability();
                            }
                            _ if block.is_ore() => {
                                multiplier_x100 += block.ore_boost_x100();
                                *ores_collected.entry(block.as_str().to_string()).or_insert(0) += 1;
                            }
                            _ => {}
                        }
                    }
                    if hp <= 0 {
                        break 'ticks;
                    }
                }
            }
        }
    }

    MinefallSimResult {
        final_pickaxe: pickaxe,
        ores_collected,
        multiplier_x100,
        max_depth,
        hits,
        tnt_blasts,
        workbenches,
        arrows,
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct MinefallStoredState {
    pub(crate) economy_level: i32,
    pub(crate) base_bet: i64,
    pub(crate) mode: String,
    pub(crate) reel_outcome: String,
    pub(crate) pity_streak: i32,
    pub(crate) seed: u32,
    pub(crate) final_pickaxe: String,
    pub(crate) ores_collected: std::collections::BTreeMap<String, i64>,
    pub(crate) multiplier_x100: i64,
    pub(crate) max_depth: usize,
    pub(crate) hits: i64,
    pub(crate) tnt_blasts: i64,
    pub(crate) workbenches: i64,
    pub(crate) arrows: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct MinefallPlayView {
    pub(crate) economy_level: i32,
    pub(crate) rtp_x10000: i64,
    pub(crate) round_id: String,
    pub(crate) bet: i64,
    pub(crate) base_bet: i64,
    pub(crate) mode: String,
    pub(crate) reel_outcome: String,
    pub(crate) pity_streak: i32,
    pub(crate) seed: u32,
    pub(crate) final_pickaxe: String,
    pub(crate) ores_collected: std::collections::BTreeMap<String, i64>,
    pub(crate) multiplier_x100: i64,
    pub(crate) payout: i64,
    pub(crate) balance: i64,
    pub(crate) max_depth: usize,
    pub(crate) hits: i64,
    pub(crate) tnt_blasts: i64,
    pub(crate) workbenches: i64,
    pub(crate) arrows: i64,
}

#[derive(serde::Deserialize)]
pub(crate) struct MinefallPlayRequest {
    pub(crate) uuid: String,
    pub(crate) bet: i64,
    #[serde(default = "default_minefall_mode")]
    pub(crate) mode: String,
    pub(crate) bonus_pickaxe: Option<String>,
    pub(crate) client_id: String,
    #[serde(default)]
    pub(crate) economy_level: i32,
}

pub(crate) fn default_minefall_mode() -> String {
    "spin".to_owned()
}

pub(crate) async fn return_minefall_round<'e, E>(
    executor: E,
    user_id: i64,
    client_id: &str,
) -> Result<Option<MinefallPlayView>, StatusCode>
where E: sqlx::Executor<'e, Database = sqlx::Postgres> {
    let row = sqlx::query(
        "SELECT r.id::text AS id, r.bet, r.payout, r.state::text AS state,
                u.bank_coins AS balance
           FROM minigame_rounds r
           JOIN users u ON u.id = r.user_id
          WHERE r.user_id = $1 AND r.client_id = $2::uuid AND r.game = 'minefall'",
    )
    .bind(user_id)
    .bind(client_id)
    .fetch_optional(executor)
    .await
    .map_err(|e| internal_error(e))?;
    let Some(row) = row else { return Ok(None) };
    let state_raw: String = row.try_get("state").map_err(|e| internal_error(e))?;
    let state: MinefallStoredState = serde_json::from_str(&state_raw)
        .map_err(|e| internal_error(e))?;
    Ok(Some(MinefallPlayView {
        economy_level: state.economy_level,
        rtp_x10000: minefall_rtp_at(state.economy_level),
        round_id: row.try_get("id").map_err(|e| internal_error(e))?,
        bet: row.try_get("bet").map_err(|e| internal_error(e))?,
        base_bet: state.base_bet,
        mode: state.mode,
        reel_outcome: state.reel_outcome,
        pity_streak: state.pity_streak,
        seed: state.seed,
        final_pickaxe: state.final_pickaxe,
        ores_collected: state.ores_collected,
        multiplier_x100: state.multiplier_x100,
        payout: row.try_get("payout").map_err(|e| internal_error(e))?,
        balance: row.try_get("balance").map_err(|e| internal_error(e))?,
        max_depth: state.max_depth,
        hits: state.hits,
        tnt_blasts: state.tnt_blasts,
        workbenches: state.workbenches,
        arrows: state.arrows,
    }))
}

pub(crate) async fn play_minefall(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<MinefallPlayRequest>,
) -> Result<Json<MinefallPlayView>, StatusCode> {
    let uuid = input.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) { return Err(StatusCode::BAD_REQUEST); }
    let base_bet = validate_bet(input.bet)?;
    let client_id = input.client_id.trim().to_lowercase();
    if !is_uuid(&client_id) { return Err(StatusCode::BAD_REQUEST); }
    let mode = input.mode.trim().to_ascii_lowercase();
    if mode != "spin" && mode != "bonus_buy" {
        return Err(StatusCode::BAD_REQUEST);
    }
    let bonus_pick = if mode == "bonus_buy" {
        let raw = input.bonus_pickaxe.as_deref().ok_or(StatusCode::BAD_REQUEST)?;
        Some(MinefallPickaxe::from_str(raw).ok_or(StatusCode::BAD_REQUEST)?)
    } else {
        None
    };

    if let Some(view) = return_minefall_round(&pool, user_id, &client_id).await? {
        return Ok(Json(view));
    }

    owns_player(&pool, user_id, &uuid).await?;
    let policy = economy_policy(&pool).await?;
    if input.economy_level != policy.level {
        return Err(StatusCode::PRECONDITION_FAILED);
    }

    let cost = match bonus_pick {
        Some(p) => minigame_payout_round(base_bet, p.buy_mult_x100()).max(1),
        None => base_bet,
    };

    let mut raw_seed = [0u8; 4];
    getrandom::fill(&mut raw_seed).map_err(|e| internal_error(e))?;
    let mut seed = u32::from_le_bytes(raw_seed);
    if seed == 0 {
        seed = 0x9e37_79b9;
    }
    let round_id = new_round_id()?;

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let current_streak: i32 = sqlx::query_scalar(
        "SELECT minefall_miss_streak FROM users WHERE id = $1 FOR UPDATE",
    )
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    if let Some(view) = return_minefall_round(&mut *tx, user_id, &client_id).await? {
        return Ok(Json(view));
    }

    let pool_balance: i64 = sqlx::query_scalar(
        "SELECT balance FROM casino_pool WHERE singleton FOR UPDATE",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    validate_bet_for_pool(cost, pool_balance)?;
    let payout_scale_bps =
        minefall_payout_scale_bps(policy.level, casino_pool_rtp_scale_bps(pool_balance));
    let guaranteed = bonus_pick.is_none()
        && current_streak >= MINEFALL_PITY_LIMIT
        && base_bet <= minefall_pity_max_bet(&mut *tx, user_id, current_streak).await?;

    let (rolled_pick, next_streak) = if let Some(p) = bonus_pick {
        (Some(p), current_streak)
    } else {
        match roll_minefall_reel(guaranteed, random_below)? {
            Some(p) => (Some(p), 0),
            None => (None, (current_streak + 1).min(MINEFALL_PITY_LIMIT)),
        }
    };

    let (reel_outcome, sim) = match rolled_pick {
        Some(p) => {
            let res = simulate_minefall_physics(p, seed);
            (p.as_str().to_owned(), res)
        }
        None => (
            "cross".to_owned(),
            MinefallSimResult {
                final_pickaxe: MinefallPickaxe::Wooden,
                ores_collected: std::collections::BTreeMap::new(),
                multiplier_x100: 0,
                max_depth: 0,
                hits: 0,
                tnt_blasts: 0,
                workbenches: 0,
                arrows: 0,
            },
        ),
    };

    let effective_mult_x100 = if sim.multiplier_x100 > 0 {
        (sim.multiplier_x100 * payout_scale_bps / 10_000).max(1)
    } else {
        0
    };
    let raw_payout = minigame_payout_round(base_bet, effective_mult_x100);

    let mut balance = debit_bank_coins(&mut tx, user_id, cost).await?;
    record_bank_ledger(&mut tx, user_id, Some(&uuid), -cost, balance, "minigame_stake").await?;
    casino_pool_credit_stake(&mut tx, cost).await?;
    let payout = casino_pool_debit_payout(&mut tx, raw_payout).await?;
    if payout > 0 {
        balance = credit_bank_coins(&mut tx, user_id, payout).await?;
        record_bank_ledger(&mut tx, user_id, Some(&uuid), payout, balance, "minigame_payout").await?;
    }

    if mode == "spin" && next_streak != current_streak {
        sqlx::query("UPDATE users SET minefall_miss_streak = $1 WHERE id = $2")
            .bind(next_streak)
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;
    }

    let outcome = if payout > 0 { "paid" } else { "lost" };
    let stored_state = MinefallStoredState {
        economy_level: policy.level,
        base_bet,
        mode: mode.clone(),
        reel_outcome: reel_outcome.clone(),
        pity_streak: next_streak,
        seed,
        final_pickaxe: sim.final_pickaxe.as_str().to_owned(),
        ores_collected: sim.ores_collected.clone(),
        // What was actually paid, so the result always equals stake x multiplier.
        multiplier_x100: effective_mult_x100,
        max_depth: sim.max_depth,
        hits: sim.hits,
        tnt_blasts: sim.tnt_blasts,
        workbenches: sim.workbenches,
        arrows: sim.arrows,
    };
    let state_json = serde_json::to_string(&stored_state).map_err(|e| internal_error(e))?;

    let inserted = sqlx::query(
        "INSERT INTO minigame_rounds
            (id, client_id, user_id, uuid, game, bet, status, payout, outcome, state, settled_at)
         VALUES ($1::uuid, $2::uuid, $3, $4, 'minefall', $5, 'settled', $6, $7, $8::jsonb, now())
         ON CONFLICT (user_id, client_id) DO NOTHING
         RETURNING id",
    )
    .bind(&round_id)
    .bind(&client_id)
    .bind(user_id)
    .bind(&uuid)
    .bind(cost)
    .bind(payout)
    .bind(outcome)
    .bind(&state_json)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    if inserted.is_none() {
        tx.rollback().await.ok();
        return return_minefall_round(&pool, user_id, &client_id)
            .await?
            .map(Json)
            .ok_or(StatusCode::CONFLICT);
    }

    tx.commit().await.map_err(|e| internal_error(e))?;

    Ok(Json(MinefallPlayView {
        economy_level: policy.level,
        rtp_x10000: minefall_rtp_at(policy.level),
        round_id,
        bet: cost,
        base_bet,
        mode,
        reel_outcome,
        pity_streak: next_streak,
        seed,
        final_pickaxe: stored_state.final_pickaxe,
        ores_collected: sim.ores_collected,
        multiplier_x100: sim.multiplier_x100,
        payout,
        balance,
        max_depth: sim.max_depth,
        hits: sim.hits,
        tnt_blasts: sim.tnt_blasts,
        workbenches: sim.workbenches,
        arrows: sim.arrows,
    }))
}


/// One spin, one transaction: the stake leaves the balance, the result is rolled
/// from OS randomness and any win is credited before the client hears about it.
pub(crate) async fn spin_lucky_chest(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<ChestSpinRequest>,
) -> Result<Json<ChestSpinView>, StatusCode> {
    let uuid = input.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) { return Err(StatusCode::BAD_REQUEST); }
    let bet = validate_bet(input.bet)?;
    let client_id = input.client_id.trim().to_lowercase();
    if !is_uuid(&client_id) {
        return Err(StatusCode::BAD_REQUEST);
    }
    // A retry after a lost response buys nothing: it returns the spin already paid for.
    if let Some(view) = return_chest_spin(&pool, user_id, &client_id).await? {
        return Ok(Json(view));
    }
    // A receipt is still recoverable after unlinking; only a new stake needs a link.
    owns_player(&pool, user_id, &uuid).await?;

    let policy = economy_policy(&pool).await?;
    if input.economy_level != policy.level {
        return Err(StatusCode::PRECONDITION_FAILED);
    }
    let round_id = new_round_id()?;

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    // Serialize the receipt check with other stakes from this user. Otherwise a
    // concurrent retry can fail its debit before discovering the first receipt.
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE").bind(user_id)
        .fetch_one(&mut *tx).await.map_err(|e| internal_error(e))?;
    if let Some(view) = return_chest_spin(&mut *tx, user_id, &client_id).await? {
        return Ok(Json(view));
    }
    let pool_balance: i64 = sqlx::query_scalar(
        "SELECT balance FROM casino_pool WHERE singleton FOR UPDATE",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    validate_bet_for_pool(bet, pool_balance)?;
    let pool_scale_bps = casino_pool_rtp_scale_bps(pool_balance);
    let spin = spin_chest_with_pool(policy.level, pool_scale_bps)?;
    let raw_payout = minigame_payout_floor(bet, spin.mult_x100);
    let lines_owned: Vec<Vec<String>> = spin
        .lines
        .iter()
        .map(|line| line.iter().map(|sym| (*sym).to_owned()).collect())
        .collect();
    let line_mults: Vec<i64> = spin.line_multipliers_x100.to_vec();
    let state = serde_json::to_string(&ChestState {
        reels: spin.reels.iter().map(|reel| (*reel).to_owned()).collect(),
        lines: lines_owned.clone(),
        line_multipliers_x100: line_mults.clone(),
        mult_x100: spin.mult_x100,
        economy_level: policy.level,
    })
    .map_err(|e| internal_error(e))?;

    let mut balance = debit_bank_coins(&mut tx, user_id, bet).await?;
    record_bank_ledger(&mut tx, user_id, Some(&uuid), -bet, balance, "minigame_stake").await?;
    casino_pool_credit_stake(&mut tx, bet).await?;
    let payout = casino_pool_debit_payout(&mut tx, raw_payout).await?;
    if payout > 0 {
        balance = credit_bank_coins(&mut tx, user_id, payout).await?;
        record_bank_ledger(&mut tx, user_id, Some(&uuid), payout, balance, "minigame_payout").await?;
    }
    let outcome = if payout > 0 { "paid" } else { "lost" };
    // `ON CONFLICT DO NOTHING` keeps a simultaneous duplicate from aborting the
    // transaction, so the rollback below is all that undoes its charge.
    let inserted = sqlx::query(
        "INSERT INTO minigame_rounds
            (id, client_id, user_id, uuid, game, bet, status, payout, outcome, state, settled_at)
         VALUES ($1::uuid, $2::uuid, $3, $4, 'lucky_chest', $5, 'settled', $6, $7, $8::jsonb, now())
         ON CONFLICT (user_id, client_id) DO NOTHING
         RETURNING id",
    )
    .bind(&round_id)
    .bind(&client_id)
    .bind(user_id)
    .bind(&uuid)
    .bind(bet)
    .bind(payout)
    .bind(outcome)
    .bind(&state)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    if inserted.is_none() {
        // The same spin is already being recorded by this user's other request.
        // Nothing was charged here, and `ON CONFLICT DO NOTHING` waited for that
        // request to commit, so the recorded spin is there to return: two tabs
        // pressing once each must not look like a missing balance.
        tx.rollback().await.ok();
        return return_chest_spin(&pool, user_id, &client_id)
            .await?
            .map(Json)
            .ok_or(StatusCode::CONFLICT);
    }
    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(Json(ChestSpinView {
        economy_level: policy.level,
        rtp_x10000: chest_rtp_at(policy.level),
        round_id,
        bet,
        reels: spin.reels.iter().map(|reel| (*reel).to_owned()).collect(),
        lines: lines_owned,
        line_multipliers_x100: line_mults,
        multiplier_x100: spin.mult_x100,
        payout,
        balance,
    }))
}

/// Deals a field and takes the stake in one transaction. The board stays in the
/// database: the response says how many TNT there are, never where.
pub(crate) async fn start_mines(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<MinesStartRequest>,
) -> Result<Json<MinesRoundView>, StatusCode> {
    let uuid = input.uuid.trim().to_lowercase();
    owns_player(&pool, user_id, &uuid).await?;
    let bet = validate_bet(input.bet)?;
    let preset = mines_preset(input.mines).ok_or(StatusCode::BAD_REQUEST)?;
    expire_stale_rounds(&pool, user_id).await?;
    // Starting twice is a resume, not a second stake: the field already paid for
    // is the one the player gets back.
    if let Some(round) = active_mines_round(&pool, user_id).await? {
        let state = round.mines_state()?;
        let balance = user_bank_balance(&pool, user_id).await?;
        return Ok(Json(mines_view(&round, &state, balance)));
    }
    let policy = economy_policy(&pool).await?;
    if input.economy_level != policy.level {
        return Err(StatusCode::PRECONDITION_FAILED);
    }
    let round_id = new_round_id()?;

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE").bind(user_id)
        .fetch_one(&mut *tx).await.map_err(|e| internal_error(e))?;
    if let Some(round) = active_mines_round(&mut *tx, user_id).await? {
        let state = round.mines_state()?;
        let balance = user_bank_balance(&mut *tx, user_id).await?;
        return Ok(Json(mines_view(&round, &state, balance)));
    }
    let pool_balance: i64 = sqlx::query_scalar(
        "SELECT balance FROM casino_pool WHERE singleton FOR UPDATE",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    validate_bet_for_pool(bet, pool_balance)?;
    let pool_scale_bps = casino_pool_rtp_scale_bps(pool_balance);
    let state = new_mines_state_with_pool(preset, policy.level, pool_scale_bps)?;
    let stored = serde_json::to_string(&state).map_err(|e| internal_error(e))?;
    let balance = debit_bank_coins(&mut tx, user_id, bet).await?;
    record_bank_ledger(&mut tx, user_id, Some(&uuid), -bet, balance, "minigame_stake").await?;
    casino_pool_credit_stake(&mut tx, bet).await?;
    // The partial unique index allows one live round per game, so a second tab
    // resolves to the same round instead of staking money twice.
    let inserted = sqlx::query(
        "INSERT INTO minigame_rounds (id, user_id, uuid, game, bet, state)
         VALUES ($1::uuid, $2, $3, 'minesweeper', $4, $5::jsonb)
         ON CONFLICT DO NOTHING
         RETURNING id",
    )
    .bind(&round_id)
    .bind(user_id)
    .bind(&uuid)
    .bind(bet)
    .bind(&stored)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    if inserted.is_none() {
        tx.rollback().await.ok();
        let round = active_mines_round(&pool, user_id)
            .await?
            .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
        let state = round.mines_state()?;
        let balance = user_bank_balance(&pool, user_id).await?;
        return Ok(Json(mines_view(&round, &state, balance)));
    }
    tx.commit().await.map_err(|e| internal_error(e))?;

    let round = StoredRound {
        id: round_id,
        uuid,
        bet,
        status: "active".to_owned(),
        payout: 0,
        outcome: None,
        state: stored,
    };
    Ok(Json(mines_view(&round, &state, balance)))
}

/// Opens one cell. A TNT ends the round, clearing the field pays the whole
/// multiplier, and anything else just raises it.
pub(crate) async fn reveal_mines(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<MinesRevealRequest>,
) -> Result<Json<MinesRoundView>, StatusCode> {
    let round_id = input.round_id.trim().to_lowercase();
    if !is_uuid(&round_id) {
        return Err(StatusCode::BAD_REQUEST);
    }
    if !(0..MINES_CELLS as i64).contains(&input.cell) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let cell = input.cell as usize;

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let mut round = lock_mines_round(&mut tx, user_id, &round_id).await?;
    let mut state = round.mines_state()?;
    if round.status == "settled" || state.revealed.contains(&cell) {
        // A retried reveal is not a second reveal, and a settled round cannot change.
        tx.commit().await.map_err(|e| internal_error(e))?;
        let balance = user_bank_balance(&pool, user_id).await?;
        return Ok(Json(mines_view(&round, &state, balance)));
    }

    let content = state.board.get(cell).cloned().ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
    state.revealed.push(cell);
    let balance = if content == "tnt" {
        round.status = "settled".to_owned();
        round.outcome = Some("lost".to_owned());
        round.payout = 0;
        // Nothing is credited: the stake was taken when the round started.
        settle_round(&mut tx, &round_id, "lost", 0, &state).await?;
        user_bank_balance(&mut *tx, user_id).await?
    } else {
        let preset = mines_preset(state.mines).ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
        state.mult_x100 += mines_boost(preset, &content);
        if state.revealed.len() >= mines_safe_cells(state.mines as usize) {
            // Nothing left to find: the round pays out rather than waiting for a click.
            let raw_payout = minigame_payout_floor(round.bet, state.mult_x100);
            sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE").bind(user_id)
                .fetch_one(&mut *tx).await.map_err(|e| internal_error(e))?;
            let payout = casino_pool_debit_payout(&mut tx, raw_payout).await?;
            round.status = "settled".to_owned();
            round.outcome = Some("paid".to_owned());
            round.payout = payout;
            let balance = if payout > 0 {
                let bal = credit_bank_coins(&mut tx, user_id, payout).await?;
                record_bank_ledger(&mut tx, user_id, Some(&round.uuid), payout, bal, "minigame_payout").await?;
                bal
            } else {
                user_bank_balance(&mut *tx, user_id).await?
            };
            settle_round(&mut tx, &round_id, "paid", payout, &state).await?;
            balance
        } else {
            let stored =
                serde_json::to_string(&state).map_err(|e| internal_error(e))?;
            sqlx::query("UPDATE minigame_rounds SET state = $2::jsonb WHERE id = $1::uuid")
                .bind(&round_id)
                .bind(&stored)
                .execute(&mut *tx)
                .await
                .map_err(|e| internal_error(e))?;
            user_bank_balance(&mut *tx, user_id).await?
        }
    };
    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(Json(mines_view(&round, &state, balance)))
}

/// Takes the accumulated multiplier. Repeating it after a success returns the
/// same settled round and never pays twice.
pub(crate) async fn cash_out_mines(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<MinesCashoutRequest>,
) -> Result<Json<MinesRoundView>, StatusCode> {
    let round_id = input.round_id.trim().to_lowercase();
    if !is_uuid(&round_id) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let mut round = lock_mines_round(&mut tx, user_id, &round_id).await?;
    let state = round.mines_state()?;
    if round.status == "settled" {
        tx.commit().await.map_err(|e| internal_error(e))?;
        let balance = user_bank_balance(&pool, user_id).await?;
        return Ok(Json(mines_view(&round, &state, balance)));
    }
    if (state.revealed.len() as i64) < MINES_MIN_SAFE {
        return Err(StatusCode::BAD_REQUEST);
    }
    let raw_payout = minigame_payout_floor(round.bet, state.mult_x100);
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE").bind(user_id)
        .fetch_one(&mut *tx).await.map_err(|e| internal_error(e))?;
    let payout = casino_pool_debit_payout(&mut tx, raw_payout).await?;
    round.status = "settled".to_owned();
    round.outcome = Some("paid".to_owned());
    round.payout = payout;
    let balance = if payout > 0 {
        let bal = credit_bank_coins(&mut tx, user_id, payout).await?;
        record_bank_ledger(&mut tx, user_id, Some(&round.uuid), payout, bal, "minigame_payout").await?;
        bal
    } else {
        user_bank_balance(&mut *tx, user_id).await?
    };
    settle_round(&mut tx, &round_id, "paid", payout, &state).await?;
    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(Json(mines_view(&round, &state, balance)))
}

/// The live round, so a reload resumes the field it was already charged for.
pub(crate) async fn minigame_state(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<MinigameStateView>, StatusCode> {
    expire_stale_rounds(&pool, user_id).await?;
    let minefall_miss_streak: i32 = sqlx::query_scalar(
        "SELECT minefall_miss_streak FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?
    .unwrap_or(0);
    let minefall_pity_max_bet = minefall_pity_max_bet(&pool, user_id, minefall_miss_streak).await?;
    let Some(round) = active_mines_round(&pool, user_id).await? else {
        return Ok(Json(MinigameStateView { active: None, minefall_miss_streak, minefall_pity_max_bet }));
    };
    let state = round.mines_state()?;
    let balance = user_bank_balance(&pool, user_id).await?;
    Ok(Json(MinigameStateView {
        active: Some(mines_view(&round, &state, balance)),
        minefall_miss_streak,
        minefall_pity_max_bet,
    }))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalMinigameStateRequest {
    pub(crate) uuid: String,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalMinigameStateView {
    pub(crate) balance: i64,
    pub(crate) economy_level: i32,
    pub(crate) min_bet: i64,
    pub(crate) max_bet: i64,
    pub(crate) active_mines: Option<MinesRoundView>,
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalChestSpinRequest {
    pub(crate) uuid: String,
    pub(crate) bet: i64,
    pub(crate) client_id: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalMinesStartRequest {
    pub(crate) uuid: String,
    pub(crate) bet: i64,
    pub(crate) mines: i64,
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalMinesRevealRequest {
    pub(crate) uuid: String,
    pub(crate) round_id: String,
    pub(crate) cell: i64,
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalMinesCashoutRequest {
    pub(crate) uuid: String,
    pub(crate) round_id: String,
}

pub(crate) async fn resolve_minigame_user_by_uuid(
    pool: &sqlx::PgPool,
    raw_uuid: &str,
) -> Result<(String, i64), StatusCode> {
    let uuid = raw_uuid.trim().to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let user_id: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM minecraft_accounts WHERE uuid = $1",
    )
    .bind(&uuid)
    .fetch_optional(pool)
    .await
    .map_err(|e| internal_error(e))?;
    match user_id {
        Some(uid) => Ok((uuid, uid)),
        None => Err(StatusCode::NOT_FOUND),
    }
}

pub(crate) async fn internal_minigame_state(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<InternalMinigameStateRequest>,
) -> Result<Json<InternalMinigameStateView>, StatusCode> {
    require_service_token(&headers)?;
    let (_uuid, user_id) = resolve_minigame_user_by_uuid(&pool, &input.uuid).await?;
    expire_stale_rounds(&pool, user_id).await?;
    let policy = economy_policy(&pool).await?;
    let pool_row = read_casino_pool(&pool).await?;
    let balance = user_bank_balance(&pool, user_id).await?;
    let active_mines = match active_mines_round(&pool, user_id).await? {
        Some(round) => {
            let state = round.mines_state()?;
            Some(mines_view(&round, &state, balance))
        }
        None => None,
    };
    Ok(Json(InternalMinigameStateView {
        balance,
        economy_level: policy.level,
        min_bet: MINIGAME_MIN_BET,
        max_bet: effective_max_bet(pool_row.balance),
        active_mines,
    }))
}

pub(crate) async fn internal_spin_lucky_chest(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<InternalChestSpinRequest>,
) -> Result<Json<ChestSpinView>, StatusCode> {
    require_service_token(&headers)?;
    let (uuid, user_id) = resolve_minigame_user_by_uuid(&pool, &input.uuid).await?;
    let policy = economy_policy(&pool).await?;
    spin_lucky_chest(
        State(pool),
        SessionUser { user_id },
        Json(ChestSpinRequest {
            uuid,
            bet: input.bet,
            client_id: input.client_id,
            economy_level: policy.level,
        }),
    )
    .await
}

pub(crate) async fn internal_start_mines(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<InternalMinesStartRequest>,
) -> Result<Json<MinesRoundView>, StatusCode> {
    require_service_token(&headers)?;
    let (uuid, user_id) = resolve_minigame_user_by_uuid(&pool, &input.uuid).await?;
    let policy = economy_policy(&pool).await?;
    start_mines(
        State(pool),
        SessionUser { user_id },
        Json(MinesStartRequest {
            uuid,
            bet: input.bet,
            mines: input.mines,
            economy_level: policy.level,
        }),
    )
    .await
}

pub(crate) async fn internal_reveal_mines(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<InternalMinesRevealRequest>,
) -> Result<Json<MinesRoundView>, StatusCode> {
    require_service_token(&headers)?;
    let (_uuid, user_id) = resolve_minigame_user_by_uuid(&pool, &input.uuid).await?;
    reveal_mines(
        State(pool),
        SessionUser { user_id },
        Json(MinesRevealRequest {
            round_id: input.round_id,
            cell: input.cell,
        }),
    )
    .await
}

pub(crate) async fn internal_cash_out_mines(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<InternalMinesCashoutRequest>,
) -> Result<Json<MinesRoundView>, StatusCode> {
    require_service_token(&headers)?;
    let (_uuid, user_id) = resolve_minigame_user_by_uuid(&pool, &input.uuid).await?;
    cash_out_mines(
        State(pool),
        SessionUser { user_id },
        Json(MinesCashoutRequest {
            round_id: input.round_id,
        }),
    )
    .await
}
