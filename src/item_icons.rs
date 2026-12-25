//! Item icons.

use crate::*;

pub(crate) const ICON_REPORT_MAX_ITEMS: usize = 100;
// Base64 of at most 48 KiB of PNG: one 16x16 texture is a few hundred bytes,
// so the cap is against a bug, not a skin-sized upload.
pub(crate) const ICON_MAX_DATA_LEN: usize = 64 * 1024;
pub(crate) const ICON_MAX_PNG_BYTES: usize = 48 * 1024;

#[derive(serde::Deserialize)]
pub(crate) struct IconReport {
    pub(crate) items: Vec<IconUpload>,
}

#[derive(serde::Deserialize)]
pub(crate) struct IconUpload {
    pub(crate) key: String,
    pub(crate) icon: String,
}

/// The PNG signature alone is forgeable, so the picture is fully decoded before
/// anything is stored: an icon the panel serves must be a real picture, not a
/// payload wearing a PNG header. The base64 and byte caps are the real guard;
/// this only proves the bytes decode.
pub(crate) fn decoded_png_bytes(data: &str) -> Option<Vec<u8>> {
    let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, data).ok()?;
    if bytes.len() < 8 || bytes.len() > ICON_MAX_PNG_BYTES {
        return None;
    }
    let mut decoder = png::Decoder::new(std::io::Cursor::new(&bytes));
    // Well above any vanilla texture, small enough that a decompression bomb
    // cannot be pushed through this endpoint.
    decoder.set_limits(png::Limits { bytes: 4 * 1024 * 1024 });
    let mut reader = decoder.read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()?];
    reader.next_frame(&mut buffer).ok()?;
    Some(bytes)
}

// The plugin sends the exact texture bytes from the running server jar, so an
// icon always matches the version its snapshot was measured on. The first
// upload for a key is kept: a texture does not change under a running server.
pub(crate) async fn report_item_icons(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(mut report): Json<IconReport>
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    for item in report.items.iter_mut() {
        item.key = item.key.trim().to_lowercase();
        item.icon = item.icon.trim().to_owned();
    }
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    if !(1..=ICON_REPORT_MAX_ITEMS).contains(&report.items.len()) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut decoded: Vec<(String, Vec<u8>)> = Vec::with_capacity(report.items.len());
    for item in &report.items {
        if !is_item_key(&item.key) || item.icon.len() > ICON_MAX_DATA_LEN || !seen.insert(item.key.clone()) {
            return Err(StatusCode::BAD_REQUEST);
        }
        let Some(bytes) = decoded_png_bytes(&item.icon) else {
            return Err(StatusCode::BAD_REQUEST);
        };
        decoded.push((item.key.clone(), bytes));
    }
    for (key, bytes) in decoded {
        // Re-encode so the stored data URL is canonical base64.
        let data_url = format!("data:image/png;base64,{}", base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bytes));
        sqlx::query("INSERT INTO item_icons (key, data_url) VALUES ($1, $2) ON CONFLICT (key) DO NOTHING")
            .bind(&key)
            .bind(data_url)
            .execute(&pool).await
            .map_err(|e| internal_error(e))?;
    }
    Ok(StatusCode::OK)
}

#[derive(serde::Serialize)]
pub(crate) struct AccountStats {
    pub(crate) play_seconds: i64,
    pub(crate) blocks_placed: i64,
    pub(crate) blocks_broken: i64,
    pub(crate) mobs_killed: i64,
    pub(crate) deaths: i64,
    /// Hundredths of a block (1 block = 100), so `/api/stats` never rounds twice.
    pub(crate) distance_cm: i64,
    pub(crate) items_crafted: i64,
    pub(crate) fish_caught: i64,
    /// Hundredths of a heart (100 = 1 heart), the game's own damage points scaled.
    pub(crate) damage_dealt: i64,
    pub(crate) damage_taken: i64,
    pub(crate) logins: i64,
    pub(crate) items_picked_up: i64,
    pub(crate) items_enchanted: i64,
    pub(crate) tools_broken: i64,
    pub(crate) animals_bred: i64,
    pub(crate) times_slept: i64,
    pub(crate) advancements: i64,
    pub(crate) ores_mined: i64,
    pub(crate) logs_chopped: i64,
    pub(crate) foraged_items: i64,
    pub(crate) crops_harvested: i64,
    pub(crate) crops_planted: i64,
    pub(crate) sheep_sheared: i64,
    pub(crate) honey_collected: i64,
    pub(crate) composter_used: i64,
    pub(crate) fishing_treasures: i64,
    pub(crate) fishing_junk: i64,
    pub(crate) jumps: i64,
    pub(crate) food_eaten: i64,
    pub(crate) items_smelted: i64,
    pub(crate) villager_trades: i64,
    pub(crate) raids_won: i64,
    pub(crate) first_seen_at: String,
    pub(crate) last_seen_at: String,
}

#[derive(serde::Serialize)]
pub(crate) struct StatsAccount {
    pub(crate) coins: i64,
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) linked_at: String,
    pub(crate) stats: Option<AccountStats>,
    pub(crate) skin_hash: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct StatsSummary {
    pub(crate) coins: i64,
    pub(crate) accounts: i64,
    pub(crate) accounts_with_stats: i64,
    pub(crate) play_seconds: i64,
    pub(crate) blocks_placed: i64,
    pub(crate) blocks_broken: i64,
    pub(crate) mobs_killed: i64,
    pub(crate) deaths: i64,
    pub(crate) distance_cm: i64,
    pub(crate) items_crafted: i64,
    pub(crate) fish_caught: i64,
    pub(crate) damage_dealt: i64,
    pub(crate) damage_taken: i64,
    pub(crate) logins: i64,
    pub(crate) items_picked_up: i64,
    pub(crate) items_enchanted: i64,
    pub(crate) tools_broken: i64,
    pub(crate) animals_bred: i64,
    pub(crate) times_slept: i64,
    pub(crate) advancements: i64,
    pub(crate) ores_mined: i64,
    pub(crate) logs_chopped: i64,
    pub(crate) foraged_items: i64,
    pub(crate) crops_harvested: i64,
    pub(crate) crops_planted: i64,
    pub(crate) sheep_sheared: i64,
    pub(crate) honey_collected: i64,
    pub(crate) composter_used: i64,
    pub(crate) fishing_treasures: i64,
    pub(crate) fishing_junk: i64,
    pub(crate) jumps: i64,
    pub(crate) food_eaten: i64,
    pub(crate) items_smelted: i64,
    pub(crate) villager_trades: i64,
    pub(crate) raids_won: i64,
}

impl StatsSummary {
    pub(crate) fn empty() -> Self {
        Self {
            coins: 0,
            accounts: 0,
            accounts_with_stats: 0,
            play_seconds: 0,
            blocks_placed: 0,
            blocks_broken: 0,
            mobs_killed: 0,
            deaths: 0,
            distance_cm: 0,
            items_crafted: 0,
            fish_caught: 0,
            damage_dealt: 0,
            damage_taken: 0,
            logins: 0,
            items_picked_up: 0,
            items_enchanted: 0,
            tools_broken: 0,
            animals_bred: 0,
            times_slept: 0,
            advancements: 0,
            ores_mined: 0,
            logs_chopped: 0,
            foraged_items: 0,
            crops_harvested: 0,
            crops_planted: 0,
            sheep_sheared: 0,
            honey_collected: 0,
            composter_used: 0,
            fishing_treasures: 0,
            fishing_junk: 0,
            jumps: 0,
            food_eaten: 0,
            items_smelted: 0,
            villager_trades: 0,
            raids_won: 0,
        }
    }

    /// One account's counters, added to the user's combined total. Only accounts
    /// that actually have a `player_stats` row contribute.
    pub(crate) fn add(&mut self, stats: &AccountStats) {
        self.accounts_with_stats += 1;
        self.play_seconds += stats.play_seconds;
        self.blocks_placed += stats.blocks_placed;
        self.blocks_broken += stats.blocks_broken;
        self.mobs_killed += stats.mobs_killed;
        self.deaths += stats.deaths;
        self.distance_cm += stats.distance_cm;
        self.items_crafted += stats.items_crafted;
        self.fish_caught += stats.fish_caught;
        self.damage_dealt += stats.damage_dealt;
        self.damage_taken += stats.damage_taken;
        self.logins += stats.logins;
        self.items_picked_up += stats.items_picked_up;
        self.items_enchanted += stats.items_enchanted;
        self.tools_broken += stats.tools_broken;
        self.animals_bred += stats.animals_bred;
        self.times_slept += stats.times_slept;
        self.advancements += stats.advancements;
        self.ores_mined += stats.ores_mined;
        self.logs_chopped += stats.logs_chopped;
        self.foraged_items += stats.foraged_items;
        self.crops_harvested += stats.crops_harvested;
        self.crops_planted += stats.crops_planted;
        self.sheep_sheared += stats.sheep_sheared;
        self.honey_collected += stats.honey_collected;
        self.composter_used += stats.composter_used;
        self.fishing_treasures += stats.fishing_treasures;
        self.fishing_junk += stats.fishing_junk;
        self.jumps += stats.jumps;
        self.food_eaten += stats.food_eaten;
        self.items_smelted += stats.items_smelted;
        self.villager_trades += stats.villager_trades;
        self.raids_won += stats.raids_won;
    }
}

#[derive(serde::Serialize)]
pub(crate) struct StatsView {
    pub(crate) accounts: Vec<StatsAccount>,
    pub(crate) summary: StatsSummary,
    #[serde(default)]
    pub(crate) bank_coins: i64,
}

/// Reads one non-null counter. Every column is `NOT NULL DEFAULT 0` from
/// migration 0005/0007/0008 on, so a missing value is a real server error.
pub(crate) fn stat_counter(row: &sqlx::postgres::PgRow, name: &str) -> Result<i64, StatusCode> {
    row.try_get(name).map_err(|e| internal_error(e))
}

pub(crate) fn account_stats_from_row(row: &sqlx::postgres::PgRow) -> Result<Option<AccountStats>, StatusCode> {
    match row.try_get::<Option<i64>, &str>("play_seconds") {
        Ok(Some(play_seconds)) => Ok(Some(AccountStats {
            play_seconds,
            blocks_placed: stat_counter(row, "blocks_placed")?,
            blocks_broken: stat_counter(row, "blocks_broken")?,
            mobs_killed: stat_counter(row, "mobs_killed")?,
            deaths: stat_counter(row, "deaths")?,
            distance_cm: stat_counter(row, "distance_cm")?,
            items_crafted: stat_counter(row, "items_crafted")?,
            fish_caught: stat_counter(row, "fish_caught")?,
            damage_dealt: stat_counter(row, "damage_dealt")?,
            damage_taken: stat_counter(row, "damage_taken")?,
            logins: stat_counter(row, "logins")?,
            items_picked_up: stat_counter(row, "items_picked_up")?,
            items_enchanted: stat_counter(row, "items_enchanted")?,
            tools_broken: stat_counter(row, "tools_broken")?,
            animals_bred: stat_counter(row, "animals_bred")?,
            times_slept: stat_counter(row, "times_slept")?,
            advancements: stat_counter(row, "advancements")?,
            ores_mined: stat_counter(row, "ores_mined")?,
            logs_chopped: stat_counter(row, "logs_chopped")?,
            foraged_items: stat_counter(row, "foraged_items")?,
            crops_harvested: stat_counter(row, "crops_harvested")?,
            crops_planted: stat_counter(row, "crops_planted")?,
            sheep_sheared: stat_counter(row, "sheep_sheared")?,
            honey_collected: stat_counter(row, "honey_collected")?,
            composter_used: stat_counter(row, "composter_used")?,
            fishing_treasures: stat_counter(row, "fishing_treasures")?,
            fishing_junk: stat_counter(row, "fishing_junk")?,
            jumps: stat_counter(row, "jumps")?,
            food_eaten: stat_counter(row, "food_eaten")?,
            items_smelted: stat_counter(row, "items_smelted")?,
            villager_trades: stat_counter(row, "villager_trades")?,
            raids_won: stat_counter(row, "raids_won")?,
            first_seen_at: row.try_get("first_seen_at").map_err(|e| internal_error(e))?,
            last_seen_at: row.try_get("last_seen_at").map_err(|e| internal_error(e))?,
        })),
        Ok(None) => Ok(None),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

// The session cookie decides what is visible: only the statistics of accounts
// this user has linked. A report about a UUID nobody linked (or that another
// user linked) is stored, but no request can make it visible.
pub(crate) async fn stats_for_user(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser
) -> Result<Json<StatsView>, StatusCode> {
    let rows = sqlx
        ::query(
            "SELECT ma.uuid, ma.username, ma.linked_at::text AS linked_at, sk.texture_hash AS skin_hash,
                    COALESCE(ps.coins, 0) AS coins,
                    ps.play_seconds, ps.blocks_placed, ps.blocks_broken,
                    ps.mobs_killed, ps.deaths, ps.distance_cm, ps.items_crafted, ps.fish_caught,
                    ps.damage_dealt, ps.damage_taken, ps.logins, ps.items_picked_up,
                    ps.items_enchanted, ps.tools_broken, ps.animals_bred, ps.times_slept,
                    ps.advancements, ps.ores_mined, ps.logs_chopped, ps.foraged_items,
                    ps.crops_harvested, ps.crops_planted, ps.sheep_sheared, ps.honey_collected,
                    ps.composter_used, ps.fishing_treasures, ps.fishing_junk, ps.jumps,
                    ps.food_eaten, ps.items_smelted, ps.villager_trades, ps.raids_won,
                    ps.first_seen_at::text AS first_seen_at,
                    ps.last_seen_at::text AS last_seen_at
             FROM minecraft_accounts ma
             LEFT JOIN player_stats ps ON ps.uuid = ma.uuid
             LEFT JOIN player_skins sk ON sk.uuid = ma.uuid
             WHERE ma.user_id = $1
             ORDER BY ma.linked_at"
        )
        .bind(user_id)
        .fetch_all(&pool).await
        .map_err(|e| internal_error(e))?;
    let mut accounts = Vec::with_capacity(rows.len());
    let mut summary = StatsSummary::empty();
    for row in &rows {
        let uuid: String = row.try_get("uuid").map_err(|e| internal_error(e))?;
        let username: String = row.try_get("username").map_err(|e| internal_error(e))?;
        let linked_at: String = row.try_get("linked_at").map_err(|e| internal_error(e))?;
        // The presence of the joined row is what "the server reported something"
        // means; `play_seconds` is only the cheapest way to ask.
        let stats = account_stats_from_row(row)?;
        if let Some(found) = &stats {
            summary.add(found);
        }
        let coins: i64 = row.try_get("coins").map_err(|e| internal_error(e))?;
        summary.coins += coins;
        summary.accounts += 1;
        accounts.push(StatsAccount { coins, uuid, username, linked_at, stats, skin_hash: row.try_get("skin_hash").map_err(|e| internal_error(e))? });
    }
    let bank_coins: i64 = sqlx::query_scalar("SELECT bank_coins FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&pool).await
        .map_err(|e| internal_error(e))?
        .unwrap_or(0);
    Ok(Json(StatsView { accounts, summary, bank_coins }))
}
