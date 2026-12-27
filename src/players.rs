//! Player statistics, leaderboards, search and public profiles.

use crate::*;

//
// The game server's LinkBridge plugin measures what it can see in game (time a
// player is online, blocks placed and broken) and reports the growth since its
// last accepted report. The panel adds those deltas per in-game UUID. The panel
// never measures the game itself: a row means "the game server told us this much
// activity happened", and the cabinet shows only what was actually reported.
//
// Immutable report IDs make retries safe: statistics and coin awards commit
// together with a receipt, including when the response is lost.
// A single report covers the players active since the last flush, so one server
// fit into a request; anything larger is a bug in the plugin, not a player base.
pub(crate) const STATS_REPORT_MAX_PLAYERS: usize = 1000;
// About 136 years of play, or four billion blocks, in one report. Larger values
// are broken counters, and one broken field must not poison a whole flush.
pub(crate) const STATS_REPORT_MAX_COUNTER: i64 = 4_294_967_295;

#[derive(serde::Deserialize, serde::Serialize)]
pub(crate) struct StatsReport {
    pub(crate) report_id: String,
    pub(crate) players: Vec<StatsPlayer>,
}

#[derive(serde::Deserialize, serde::Serialize)]
pub(crate) struct StatsPlayer {
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) play_seconds: i64,
    pub(crate) blocks_placed: i64,
    pub(crate) blocks_broken: i64,
    // Added with the wider activity set (migration 0008). `serde(default)` keeps
    // a plugin built before them working: a missing counter means "nothing was
    // measured", not a rejected batch. Older plugins can still report statistics;
    // money is earned only through the independent economy protocol.
    #[serde(default)] pub(crate) mobs_killed: i64,
    #[serde(default)] pub(crate) deaths: i64,
    #[serde(default)] pub(crate) distance_cm: i64,
    #[serde(default)] pub(crate) items_crafted: i64,
    #[serde(default)] pub(crate) fish_caught: i64,
    #[serde(default)] pub(crate) damage_dealt: i64,
    #[serde(default)] pub(crate) damage_taken: i64,
    #[serde(default)] pub(crate) logins: i64,
    #[serde(default)] pub(crate) items_picked_up: i64,
    #[serde(default)] pub(crate) items_enchanted: i64,
    #[serde(default)] pub(crate) tools_broken: i64,
    #[serde(default)] pub(crate) animals_bred: i64,
    #[serde(default)] pub(crate) times_slept: i64,
    #[serde(default)] pub(crate) advancements: i64,
    #[serde(default)] pub(crate) ores_mined: i64,
    #[serde(default)] pub(crate) logs_chopped: i64,
    #[serde(default)] pub(crate) foraged_items: i64,
    #[serde(default)] pub(crate) crops_harvested: i64,
    #[serde(default)] pub(crate) crops_planted: i64,
    #[serde(default)] pub(crate) sheep_sheared: i64,
    #[serde(default)] pub(crate) honey_collected: i64,
    #[serde(default)] pub(crate) composter_used: i64,
    #[serde(default)] pub(crate) fishing_treasures: i64,
    #[serde(default)] pub(crate) fishing_junk: i64,
    #[serde(default)] pub(crate) jumps: i64,
    #[serde(default)] pub(crate) food_eaten: i64,
    #[serde(default)] pub(crate) items_smelted: i64,
    #[serde(default)] pub(crate) villager_trades: i64,
    #[serde(default)] pub(crate) raids_won: i64,
}

pub(crate) fn valid_counter(value: i64) -> bool {
    (0..=STATS_REPORT_MAX_COUNTER).contains(&value)
}

pub(crate) fn valid_stats_report(report: &StatsReport) -> bool {
    is_uuid(&report.report_id)
        && (1..=STATS_REPORT_MAX_PLAYERS).contains(&report.players.len())
        && report.players.iter().all(|player| {
            is_uuid(&player.uuid)
                && is_minecraft_username(&player.username)
                && valid_counter(player.play_seconds)
                && valid_counter(player.blocks_placed)
                && valid_counter(player.blocks_broken)
                && valid_counter(player.mobs_killed)
                && valid_counter(player.deaths)
                && valid_counter(player.distance_cm)
                && valid_counter(player.items_crafted)
                && valid_counter(player.fish_caught)
                && valid_counter(player.damage_dealt)
                && valid_counter(player.damage_taken)
                && valid_counter(player.logins)
                && valid_counter(player.items_picked_up)
                && valid_counter(player.items_enchanted)
                && valid_counter(player.tools_broken)
                && valid_counter(player.animals_bred)
                && valid_counter(player.times_slept)
                && valid_counter(player.advancements)
                && valid_counter(player.ores_mined)
                && valid_counter(player.logs_chopped)
                && valid_counter(player.foraged_items)
                && valid_counter(player.crops_harvested)
                && valid_counter(player.crops_planted)
                && valid_counter(player.sheep_sheared)
                && valid_counter(player.honey_collected)
                && valid_counter(player.composter_used)
                && valid_counter(player.fishing_treasures)
                && valid_counter(player.fishing_junk)
                && valid_counter(player.jumps)
                && valid_counter(player.food_eaten)
                && valid_counter(player.items_smelted)
                && valid_counter(player.villager_trades)
                && valid_counter(player.raids_won)
        })
}

// Deliberately not rate limited: the plugin sends at most one batched request
// per flush (every few minutes), one per player quit, and one on shutdown, all
// from the game server's single container address. Sharing the claim budget
// would let a busy login minute starve the statistics the same way it could
// starve claims, and this endpoint is a token check plus indexed upserts behind
// a proxy block, like link_status.
pub(crate) async fn report_stats(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(mut report): Json<StatsReport>
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    report.report_id = report.report_id.trim().to_lowercase();
    for player in report.players.iter_mut() {
        player.uuid = player.uuid.trim().to_lowercase();
        player.username = player.username.trim().to_owned();
    }
    if !valid_stats_report(&report) {
        return Err(StatusCode::BAD_REQUEST);
    }
    for player in &report.players {
        live::note("stats", Audience::Player(player.uuid.clone()));
    }
    let mut transaction = pool.begin().await.map_err(|e| internal_error(e))?;
    let payload_hash = hash_token(&serde_json::to_string(&report).map_err(|e| internal_error(e))?);
    let inserted = sqlx::query("INSERT INTO stats_reports (report_id, payload_hash) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(&report.report_id).bind(&payload_hash)
        .execute(&mut *transaction).await.map_err(|e| internal_error(e))?;
    if inserted.rows_affected() == 0 {
        let existing: String = sqlx::query_scalar("SELECT payload_hash FROM stats_reports WHERE report_id = $1")
            .bind(&report.report_id).fetch_one(&mut *transaction).await
            .map_err(|e| internal_error(e))?;
        return if existing == payload_hash { Ok(StatusCode::OK) } else { Err(StatusCode::CONFLICT) };
    }
    for player in &report.players {
        sqlx
            ::query(
                "INSERT INTO player_stats (
                   uuid, username, play_seconds, blocks_placed, blocks_broken,
                   mobs_killed, deaths, distance_cm, items_crafted, fish_caught,
                   damage_dealt, damage_taken, logins, items_picked_up, items_enchanted,
                   tools_broken, animals_bred, times_slept, advancements,
                   ores_mined, logs_chopped, foraged_items, crops_harvested, crops_planted,
                   sheep_sheared, honey_collected, composter_used, fishing_treasures,
                   fishing_junk, jumps, food_eaten, items_smelted, villager_trades,
                   raids_won, coins)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15,
                         $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26, $27, $28,
                         $29, $30, $31, $32, $33, $34, 0)
                 ON CONFLICT (uuid) DO UPDATE SET
                   username = EXCLUDED.username,
                   play_seconds = player_stats.play_seconds + EXCLUDED.play_seconds,
                   blocks_placed = player_stats.blocks_placed + EXCLUDED.blocks_placed,
                   blocks_broken = player_stats.blocks_broken + EXCLUDED.blocks_broken,
                   mobs_killed = player_stats.mobs_killed + EXCLUDED.mobs_killed,
                   deaths = player_stats.deaths + EXCLUDED.deaths,
                   distance_cm = player_stats.distance_cm + EXCLUDED.distance_cm,
                   items_crafted = player_stats.items_crafted + EXCLUDED.items_crafted,
                   fish_caught = player_stats.fish_caught + EXCLUDED.fish_caught,
                   damage_dealt = player_stats.damage_dealt + EXCLUDED.damage_dealt,
                   damage_taken = player_stats.damage_taken + EXCLUDED.damage_taken,
                   logins = player_stats.logins + EXCLUDED.logins,
                   items_picked_up = player_stats.items_picked_up + EXCLUDED.items_picked_up,
                   items_enchanted = player_stats.items_enchanted + EXCLUDED.items_enchanted,
                   tools_broken = player_stats.tools_broken + EXCLUDED.tools_broken,
                   animals_bred = player_stats.animals_bred + EXCLUDED.animals_bred,
                   times_slept = player_stats.times_slept + EXCLUDED.times_slept,
                   advancements = player_stats.advancements + EXCLUDED.advancements,
                   ores_mined = player_stats.ores_mined + EXCLUDED.ores_mined,
                   logs_chopped = player_stats.logs_chopped + EXCLUDED.logs_chopped,
                   foraged_items = player_stats.foraged_items + EXCLUDED.foraged_items,
                   crops_harvested = player_stats.crops_harvested + EXCLUDED.crops_harvested,
                   crops_planted = player_stats.crops_planted + EXCLUDED.crops_planted,
                   sheep_sheared = player_stats.sheep_sheared + EXCLUDED.sheep_sheared,
                   honey_collected = player_stats.honey_collected + EXCLUDED.honey_collected,
                   composter_used = player_stats.composter_used + EXCLUDED.composter_used,
                   fishing_treasures = player_stats.fishing_treasures + EXCLUDED.fishing_treasures,
                   fishing_junk = player_stats.fishing_junk + EXCLUDED.fishing_junk,
                   jumps = player_stats.jumps + EXCLUDED.jumps,
                   food_eaten = player_stats.food_eaten + EXCLUDED.food_eaten,
                   items_smelted = player_stats.items_smelted + EXCLUDED.items_smelted,
                   villager_trades = player_stats.villager_trades + EXCLUDED.villager_trades,
                   raids_won = player_stats.raids_won + EXCLUDED.raids_won,
                   last_seen_at = now()"
            )
            .bind(&player.uuid)
            .bind(&player.username)
            .bind(player.play_seconds)
            .bind(player.blocks_placed)
            .bind(player.blocks_broken)
            .bind(player.mobs_killed)
            .bind(player.deaths)
            .bind(player.distance_cm)
            .bind(player.items_crafted)
            .bind(player.fish_caught)
            .bind(player.damage_dealt)
            .bind(player.damage_taken)
            .bind(player.logins)
            .bind(player.items_picked_up)
            .bind(player.items_enchanted)
            .bind(player.tools_broken)
            .bind(player.animals_bred)
            .bind(player.times_slept)
            .bind(player.advancements)
            .bind(player.ores_mined)
            .bind(player.logs_chopped)
            .bind(player.foraged_items)
            .bind(player.crops_harvested)
            .bind(player.crops_planted)
            .bind(player.sheep_sheared)
            .bind(player.honey_collected)
            .bind(player.composter_used)
            .bind(player.fishing_treasures)
            .bind(player.fishing_junk)
            .bind(player.jumps)
            .bind(player.food_eaten)
            .bind(player.items_smelted)
            .bind(player.villager_trades)
            .bind(player.raids_won)
            .execute(&mut *transaction).await
            .map_err(|e| internal_error(e))?;
    }
    transaction.commit().await.map_err(|e| internal_error(e))?;
    Ok(StatusCode::OK)
}

// Same source of truth as the website; even unlinked Minecraft accounts earn.
pub(crate) async fn balance_for_player(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<LinkStatusRequest>
) -> Result<impl IntoResponse, StatusCode> {
    require_service_token(&headers)?;
    let uuid = input.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) { return Err(StatusCode::BAD_REQUEST); }
    let coins: Option<i64> = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1")
        .bind(uuid).fetch_optional(&pool).await.map_err(|e| internal_error(e))?;
    Ok(([(header::CACHE_CONTROL, "no-store")], coins.unwrap_or(0).to_string()))
}

// --- Leaderboard Tables -----------------------------------------------------

#[derive(serde::Deserialize)]
pub(crate) struct LeaderboardsQuery {
    pub(crate) category: Option<String>,
    pub(crate) limit: Option<i64>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct LeaderboardEntry {
    pub rank: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<i64>,
    pub uuid: String,
    pub username: String,
    pub value: i64,
    pub formatted: String,
    pub skin_hash: Option<String>,
    #[serde(default)]
    pub linked_count: i64,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct LeaderboardResponse {
    pub category: String,
    pub category_label: String,
    pub entries: Vec<LeaderboardEntry>,
}

pub(crate) fn format_number_commas(n: i64) -> String {
    let s = n.abs().to_string();
    let rem = s.len() % 3;
    let mut out = String::with_capacity(s.len() + s.len() / 3 + 1);
    if n < 0 {
        out.push('-');
    }
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (i % 3 == rem || (rem == 0 && i % 3 == 0)) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub(crate) fn format_leaderboard_playtime(seconds: i64) -> String {
    let s = seconds.max(0);
    let days = s / 86400;
    let hours = (s % 86400) / 3600;
    let minutes = (s % 3600) / 60;
    if days > 0 {
        format!("{}d {}h", days, hours)
    } else if hours > 0 {
        format!("{}h {}m", hours, minutes)
    } else {
        format!("{}m", minutes)
    }
}

pub(crate) fn format_leaderboard_distance(distance_cm: i64) -> String {
    let blocks = (distance_cm.max(0) as f64) / 100.0;
    if blocks < 1000.0 {
        format!("{} blocks", blocks.round() as i64)
    } else {
        format!("{:.1} km", blocks / 1000.0)
    }
}

pub(crate) async fn get_leaderboards(
    State(pool): State<sqlx::PgPool>,
    Query(query): Query<LeaderboardsQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    let limit = query.limit.unwrap_or(50).clamp(1, 100);
    let cat_input = query.category.as_deref().unwrap_or("balance").to_lowercase();
    let (cat_key, cat_label, sql): (&str, &str, &'static str) = match cat_input.as_str() {
        "playtime" | "time" => (
            "playtime",
            "Play Time",
            "WITH user_agg AS ( \
                 SELECT u.id AS user_id, u.login_displayed AS username, \
                        COUNT(ma.uuid)::BIGINT AS linked_count, \
                        COALESCE(SUM(ps.play_seconds), 0)::BIGINT AS score \
                 FROM users u \
                 LEFT JOIN minecraft_accounts ma ON ma.user_id = u.id \
                 LEFT JOIN player_stats ps ON ps.uuid = ma.uuid \
                 GROUP BY u.id, u.login_displayed \
             ), primary_mc AS ( \
                 SELECT DISTINCT ON (ma.user_id) ma.user_id, ma.uuid, sk.texture_hash \
                 FROM minecraft_accounts ma \
                 LEFT JOIN player_stats ps ON ps.uuid = ma.uuid \
                 LEFT JOIN player_skins sk ON sk.uuid = ma.uuid \
                 ORDER BY ma.user_id, COALESCE(ps.play_seconds, 0) DESC, ma.linked_at ASC, ma.uuid ASC \
             ) \
             SELECT ua.user_id, COALESCE(pm.uuid, '') AS uuid, ua.username, ua.score, pm.texture_hash, ua.linked_count \
             FROM user_agg ua LEFT JOIN primary_mc pm ON pm.user_id = ua.user_id \
             WHERE ua.linked_count > 0 \
             ORDER BY ua.score DESC, ua.username ASC LIMIT $1",
        ),
        "kills" | "mobs" => (
            "kills",
            "Mob Slayers",
            "WITH user_agg AS ( \
                 SELECT u.id AS user_id, u.login_displayed AS username, \
                        COUNT(ma.uuid)::BIGINT AS linked_count, \
                        COALESCE(SUM(ps.mobs_killed), 0)::BIGINT AS score \
                 FROM users u \
                 LEFT JOIN minecraft_accounts ma ON ma.user_id = u.id \
                 LEFT JOIN player_stats ps ON ps.uuid = ma.uuid \
                 GROUP BY u.id, u.login_displayed \
             ), primary_mc AS ( \
                 SELECT DISTINCT ON (ma.user_id) ma.user_id, ma.uuid, sk.texture_hash \
                 FROM minecraft_accounts ma \
                 LEFT JOIN player_stats ps ON ps.uuid = ma.uuid \
                 LEFT JOIN player_skins sk ON sk.uuid = ma.uuid \
                 ORDER BY ma.user_id, COALESCE(ps.play_seconds, 0) DESC, ma.linked_at ASC, ma.uuid ASC \
             ) \
             SELECT ua.user_id, COALESCE(pm.uuid, '') AS uuid, ua.username, ua.score, pm.texture_hash, ua.linked_count \
             FROM user_agg ua LEFT JOIN primary_mc pm ON pm.user_id = ua.user_id \
             WHERE ua.linked_count > 0 \
             ORDER BY ua.score DESC, ua.username ASC LIMIT $1",
        ),
        "mining" | "blocks" | "broken" => (
            "mining",
            "Master Miners",
            "WITH user_agg AS ( \
                 SELECT u.id AS user_id, u.login_displayed AS username, \
                        COUNT(ma.uuid)::BIGINT AS linked_count, \
                        COALESCE(SUM(ps.blocks_broken), 0)::BIGINT AS score \
                 FROM users u \
                 LEFT JOIN minecraft_accounts ma ON ma.user_id = u.id \
                 LEFT JOIN player_stats ps ON ps.uuid = ma.uuid \
                 GROUP BY u.id, u.login_displayed \
             ), primary_mc AS ( \
                 SELECT DISTINCT ON (ma.user_id) ma.user_id, ma.uuid, sk.texture_hash \
                 FROM minecraft_accounts ma \
                 LEFT JOIN player_stats ps ON ps.uuid = ma.uuid \
                 LEFT JOIN player_skins sk ON sk.uuid = ma.uuid \
                 ORDER BY ma.user_id, COALESCE(ps.play_seconds, 0) DESC, ma.linked_at ASC, ma.uuid ASC \
             ) \
             SELECT ua.user_id, COALESCE(pm.uuid, '') AS uuid, ua.username, ua.score, pm.texture_hash, ua.linked_count \
             FROM user_agg ua LEFT JOIN primary_mc pm ON pm.user_id = ua.user_id \
             WHERE ua.linked_count > 0 \
             ORDER BY ua.score DESC, ua.username ASC LIMIT $1",
        ),
        "placed" | "building" => (
            "placed",
            "Builders",
            "WITH user_agg AS ( \
                 SELECT u.id AS user_id, u.login_displayed AS username, \
                        COUNT(ma.uuid)::BIGINT AS linked_count, \
                        COALESCE(SUM(ps.blocks_placed), 0)::BIGINT AS score \
                 FROM users u \
                 LEFT JOIN minecraft_accounts ma ON ma.user_id = u.id \
                 LEFT JOIN player_stats ps ON ps.uuid = ma.uuid \
                 GROUP BY u.id, u.login_displayed \
             ), primary_mc AS ( \
                 SELECT DISTINCT ON (ma.user_id) ma.user_id, ma.uuid, sk.texture_hash \
                 FROM minecraft_accounts ma \
                 LEFT JOIN player_stats ps ON ps.uuid = ma.uuid \
                 LEFT JOIN player_skins sk ON sk.uuid = ma.uuid \
                 ORDER BY ma.user_id, COALESCE(ps.play_seconds, 0) DESC, ma.linked_at ASC, ma.uuid ASC \
             ) \
             SELECT ua.user_id, COALESCE(pm.uuid, '') AS uuid, ua.username, ua.score, pm.texture_hash, ua.linked_count \
             FROM user_agg ua LEFT JOIN primary_mc pm ON pm.user_id = ua.user_id \
             WHERE ua.linked_count > 0 \
             ORDER BY ua.score DESC, ua.username ASC LIMIT $1",
        ),
        "distance" | "travel" => (
            "distance",
            "Adventurers",
            "WITH user_agg AS ( \
                 SELECT u.id AS user_id, u.login_displayed AS username, \
                        COUNT(ma.uuid)::BIGINT AS linked_count, \
                        COALESCE(SUM(ps.distance_cm), 0)::BIGINT AS score \
                 FROM users u \
                 LEFT JOIN minecraft_accounts ma ON ma.user_id = u.id \
                 LEFT JOIN player_stats ps ON ps.uuid = ma.uuid \
                 GROUP BY u.id, u.login_displayed \
             ), primary_mc AS ( \
                 SELECT DISTINCT ON (ma.user_id) ma.user_id, ma.uuid, sk.texture_hash \
                 FROM minecraft_accounts ma \
                 LEFT JOIN player_stats ps ON ps.uuid = ma.uuid \
                 LEFT JOIN player_skins sk ON sk.uuid = ma.uuid \
                 ORDER BY ma.user_id, COALESCE(ps.play_seconds, 0) DESC, ma.linked_at ASC, ma.uuid ASC \
             ) \
             SELECT ua.user_id, COALESCE(pm.uuid, '') AS uuid, ua.username, ua.score, pm.texture_hash, ua.linked_count \
             FROM user_agg ua LEFT JOIN primary_mc pm ON pm.user_id = ua.user_id \
             WHERE ua.linked_count > 0 \
             ORDER BY ua.score DESC, ua.username ASC LIMIT $1",
        ),
        "advancements" | "achievements" => (
            "advancements",
            "Achievements",
            "WITH user_agg AS ( \
                 SELECT u.id AS user_id, u.login_displayed AS username, \
                        COUNT(ma.uuid)::BIGINT AS linked_count, \
                        COALESCE(SUM(ps.advancements), 0)::BIGINT AS score \
                 FROM users u \
                 LEFT JOIN minecraft_accounts ma ON ma.user_id = u.id \
                 LEFT JOIN player_stats ps ON ps.uuid = ma.uuid \
                 GROUP BY u.id, u.login_displayed \
             ), primary_mc AS ( \
                 SELECT DISTINCT ON (ma.user_id) ma.user_id, ma.uuid, sk.texture_hash \
                 FROM minecraft_accounts ma \
                 LEFT JOIN player_stats ps ON ps.uuid = ma.uuid \
                 LEFT JOIN player_skins sk ON sk.uuid = ma.uuid \
                 ORDER BY ma.user_id, COALESCE(ps.play_seconds, 0) DESC, ma.linked_at ASC, ma.uuid ASC \
             ) \
             SELECT ua.user_id, COALESCE(pm.uuid, '') AS uuid, ua.username, ua.score, pm.texture_hash, ua.linked_count \
             FROM user_agg ua LEFT JOIN primary_mc pm ON pm.user_id = ua.user_id \
             WHERE ua.linked_count > 0 \
             ORDER BY ua.score DESC, ua.username ASC LIMIT $1",
        ),
        _ => (
            "balance",
            "Wealth",
            "WITH user_agg AS ( \
                 SELECT u.id AS user_id, u.login_displayed AS username, u.bank_coins, \
                        COUNT(ma.uuid)::BIGINT AS linked_count, \
                        (u.bank_coins + COALESCE(SUM(ps.coins), 0))::BIGINT AS score \
                 FROM users u \
                 LEFT JOIN minecraft_accounts ma ON ma.user_id = u.id \
                 LEFT JOIN player_stats ps ON ps.uuid = ma.uuid \
                 GROUP BY u.id, u.login_displayed, u.bank_coins \
             ), primary_mc AS ( \
                 SELECT DISTINCT ON (ma.user_id) ma.user_id, ma.uuid, sk.texture_hash \
                 FROM minecraft_accounts ma \
                 LEFT JOIN player_stats ps ON ps.uuid = ma.uuid \
                 LEFT JOIN player_skins sk ON sk.uuid = ma.uuid \
                 ORDER BY ma.user_id, COALESCE(ps.play_seconds, 0) DESC, ma.linked_at ASC, ma.uuid ASC \
             ) \
             SELECT ua.user_id, COALESCE(pm.uuid, '') AS uuid, ua.username, ua.score, pm.texture_hash, ua.linked_count \
             FROM user_agg ua LEFT JOIN primary_mc pm ON pm.user_id = ua.user_id \
             WHERE ua.linked_count > 0 OR ua.bank_coins > 0 \
             ORDER BY ua.score DESC, ua.username ASC LIMIT $1",
        ),
    };

    let rows = sqlx::query(sql)
        .bind(limit)
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?;

    let mut entries = Vec::with_capacity(rows.len());
    for (idx, row) in rows.into_iter().enumerate() {
        let user_id: i64 = row.try_get("user_id").map_err(|e| internal_error(e))?;
        let uuid: String = row.try_get("uuid").map_err(|e| internal_error(e))?;
        let username: String = row.try_get("username").map_err(|e| internal_error(e))?;
        let score: i64 = row.try_get("score").map_err(|e| internal_error(e))?;
        let skin_hash: Option<String> = row.try_get("texture_hash").ok().flatten();
        let linked_count: i64 = row.try_get("linked_count").unwrap_or(0);

        let formatted = match cat_key {
            "playtime" => format_leaderboard_playtime(score),
            "kills" => format!("{} kills", format_number_commas(score)),
            "mining" => format!("{} blocks", format_number_commas(score)),
            "placed" => format!("{} blocks", format_number_commas(score)),
            "distance" => format_leaderboard_distance(score),
            "advancements" => format!("{} advancements", score),
            _ => format!("{} coins", format_number_commas(score)),
        };

        entries.push(LeaderboardEntry {
            rank: (idx + 1) as i64,
            user_id: Some(user_id),
            uuid,
            username,
            value: score,
            formatted,
            skin_hash,
            linked_count,
        });
    }

    Ok((
        [(header::CACHE_CONTROL, "no-cache")],
        Json(LeaderboardResponse {
            category: cat_key.to_string(),
            category_label: cat_label.to_string(),
            entries,
        }),
    ))
}

// --- Public Player Search & Profiles ----------------------------------------

#[derive(serde::Deserialize)]
pub(crate) struct PlayerSearchQuery {
    pub(crate) q: Option<String>,
    pub(crate) limit: Option<i64>,
}

#[derive(serde::Serialize)]
pub(crate) struct PlayerSearchEntry {
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) skin_hash: Option<String>,
    pub(crate) coins: i64,
    pub(crate) play_seconds: i64,
    pub(crate) clan_tag: Option<String>,
    pub(crate) status: String,
    pub(crate) status_label: String,
}

#[derive(serde::Serialize)]
pub(crate) struct PlayerSearchResponse {
    pub(crate) players: Vec<PlayerSearchEntry>,
}

#[derive(serde::Serialize)]
pub(crate) struct PlayerProfileClan {
    pub(crate) id: String,
    pub(crate) tag: String,
    pub(crate) name: String,
    pub(crate) role: String,
    pub(crate) joined_at: String,
}

#[derive(serde::Serialize)]
pub(crate) struct PlayerProfileActiveContract {
    pub(crate) target: i32,
    pub(crate) progress: i32,
    pub(crate) reward: i64,
    pub(crate) expires_at: String,
}

#[derive(serde::Serialize)]
pub(crate) struct PlayerProfileContracts {
    pub(crate) active: Option<PlayerProfileActiveContract>,
    pub(crate) completed_count: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct PlayerProfileBadge {
    pub(crate) id: &'static str,
    pub(crate) unlocked: bool,
    pub(crate) value: i64,
    /// What the next level needs, or the last level's goal once all are reached.
    pub(crate) target: i64,
    pub(crate) level: usize,
    pub(crate) goals: &'static [i64],
}

impl PlayerProfileBadge {
    pub(crate) fn new(id: &'static str, value: i64, goals: &'static [i64]) -> Self {
        let level = goals.iter().filter(|goal| value >= **goal).count();
        let target = goals.get(level).or(goals.last()).copied().unwrap_or(1);
        Self { id, unlocked: level > 0, value, target, level, goals }
    }
}

/// The website's own achievements. Every value is a counter the server already has.
pub(crate) fn profile_badges(stats: Option<&AccountStats>, trades: i64, contracts: i64, in_clan: bool) -> Vec<PlayerProfileBadge> {
    let of = |pick: fn(&AccountStats) -> i64| stats.map_or(0, pick);
    vec![
        PlayerProfileBadge::new("veteran", of(|s| s.play_seconds), &[36_000, 180_000, 720_000]),
        PlayerProfileBadge::new("explorer", of(|s| s.distance_cm), &[1_000_000, 10_000_000, 50_000_000]),
        PlayerProfileBadge::new("builder", of(|s| s.blocks_placed), &[1_000, 10_000, 100_000]),
        PlayerProfileBadge::new("miner", of(|s| s.blocks_broken), &[2_500, 25_000, 100_000]),
        PlayerProfileBadge::new("prospector", of(|s| s.ores_mined), &[100, 1_000, 10_000]),
        PlayerProfileBadge::new("lumberjack", of(|s| s.logs_chopped), &[250, 2_500, 10_000]),
        PlayerProfileBadge::new("crafter", of(|s| s.items_crafted), &[500, 5_000, 25_000]),
        PlayerProfileBadge::new("enchanter", of(|s| s.items_enchanted), &[10, 100, 500]),
        PlayerProfileBadge::new("farmer", of(|s| s.crops_harvested), &[250, 2_500, 10_000]),
        PlayerProfileBadge::new("breeder", of(|s| s.animals_bred), &[25, 250, 1_000]),
        PlayerProfileBadge::new("angler", of(|s| s.fish_caught), &[50, 500, 2_000]),
        PlayerProfileBadge::new("slayer", of(|s| s.mobs_killed), &[250, 2_500, 10_000]),
        PlayerProfileBadge::new("defender", of(|s| s.raids_won), &[1, 10, 50]),
        PlayerProfileBadge::new("advancer", of(|s| s.advancements), &[10, 40, 100]),
        PlayerProfileBadge::new("trader", trades, &[1, 25, 100]),
        PlayerProfileBadge::new("contractor", contracts, &[1, 10, 50]),
        PlayerProfileBadge::new("clan_member", i64::from(in_clan), &[1]),
    ]
}

#[derive(serde::Serialize)]
pub(crate) struct PlayerActivityEvent {
    pub(crate) id: String,
    pub(crate) kind: String,
    pub(crate) created_at: String,
    pub(crate) amount: Option<i64>,
    pub(crate) meta: serde_json::Value,
}

#[derive(serde::Serialize)]
pub(crate) struct PlayerProfileView {
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) skin_hash: Option<String>,
    pub(crate) skin_model: String,
    pub(crate) coins: i64,
    pub(crate) stats: Option<AccountStats>,
    pub(crate) presence: AccountPresenceView,
    pub(crate) clan: Option<PlayerProfileClan>,
    pub(crate) active_listings: i64,
    pub(crate) linked: bool,
    pub(crate) chat_user_id: Option<i64>,
    pub(crate) is_self: bool,
    pub(crate) contracts: PlayerProfileContracts,
    pub(crate) badges: Vec<PlayerProfileBadge>,
    pub(crate) activity: Vec<PlayerActivityEvent>,
}

pub(crate) async fn resolve_player_presence(
    uuid: &str,
    username: &str,
    linked_user_id: Option<i64>,
    online_players: &[AdminOnlinePlayerDto],
) -> AccountPresenceView {
    if let Some(p) = online_players
        .iter()
        .find(|p| !p.is_vanished && p.uuid.eq_ignore_ascii_case(uuid))
    {
        let is_sleeping = p.is_sleeping || p.status.as_deref() == Some("sleeping");
        return AccountPresenceView {
            uuid: uuid.to_string(),
            username: p.username.clone(),
            status: if is_sleeping { "sleeping".to_string() } else { "in_game".to_string() },
            status_label: if is_sleeping { "Sleeping in Bed".to_string() } else { "In Game".to_string() },
            world: p.world.clone(),
            ping: p.ping,
            is_sleeping,
        };
    }
    if let Some(uid) = linked_user_id {
        let is_web = is_user_web_online(uid).await;
        return AccountPresenceView {
            uuid: uuid.to_string(),
            username: username.to_string(),
            status: if is_web { "online_web".to_string() } else { "offline".to_string() },
            status_label: if is_web { "Online on Web".to_string() } else { "Offline".to_string() },
            world: None,
            ping: None,
            is_sleeping: false,
        };
    }
    AccountPresenceView {
        uuid: uuid.to_string(),
        username: username.to_string(),
        status: "offline".to_string(),
        status_label: "Offline".to_string(),
        world: None,
        ping: None,
        is_sleeping: false,
    }
}

fn search_fuzzy_score(raw_query: &str, raw_candidate: &str) -> i64 {
    let q = raw_query.trim().to_lowercase();
    let q = q.trim_start_matches('.');
    let c = raw_candidate.trim().to_lowercase();
    let c = c.trim_start_matches('.');
    if q.is_empty() {
        return 1;
    }
    if c.is_empty() {
        return 0;
    }
    if c == q {
        return 10_000;
    }
    if c.starts_with(q) {
        return 8_000 - (c.chars().count().saturating_sub(q.chars().count())).min(500) as i64;
    }
    if let Some(byte_pos) = c.find(q) {
        let char_pos = c[..byte_pos].chars().count();
        let len_diff = c.chars().count().saturating_sub(q.chars().count());
        return 6_000 - (char_pos * 8 + len_diff).min(500) as i64;
    }

    let qc: Vec<char> = q.chars().collect();
    let cc: Vec<char> = c.chars().collect();
    let m = qc.len();
    let n = cc.len();
    let mut dp = vec![vec![0usize; n + 1]; m + 1];
    for i in 0..=m {
        dp[i][0] = i;
    }
    for j in 0..=n {
        dp[0][j] = j;
    }
    for i in 1..=m {
        for j in 1..=n {
            let cost = usize::from(qc[i - 1] != cc[j - 1]);
            let mut val = (dp[i - 1][j] + 1)
                .min(dp[i][j - 1] + 1)
                .min(dp[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && qc[i - 1] == cc[j - 2] && qc[i - 2] == cc[j - 1] {
                val = val.min(dp[i - 2][j - 2] + 1);
            }
            dp[i][j] = val;
        }
    }
    let dist = dp[m][n];
    let sim = (1.0 - (dist as f64) / (m.max(n).max(1) as f64)).max(0.0);
    ((sim * 2_000.0) as i64).max(1) - (n.min(100) as i64)
}

pub(crate) async fn search_players(
    State(pool): State<sqlx::PgPool>,
    Query(query): Query<PlayerSearchQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    let limit = query.limit.unwrap_or(20).clamp(1, 25);
    let q = query.q.unwrap_or_default().trim().to_string();
    if q.len() > 64 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut rows = sqlx::query(
        "WITH known_players AS (
             SELECT COALESCE(ps.uuid, ma.uuid) AS uuid,
                    COALESCE(ps.username, ma.username) AS username,
                    COALESCE(ps.coins, 0) AS coins,
                    COALESCE(ps.play_seconds, 0) AS play_seconds,
                    ps.last_seen_at,
                    ma.user_id AS linked_user_id
             FROM player_stats ps
             FULL OUTER JOIN minecraft_accounts ma ON ma.uuid = ps.uuid
         )
         SELECT kp.uuid,
                kp.username,
                kp.coins,
                kp.play_seconds,
                kp.linked_user_id,
                sk.texture_hash AS skin_hash,
                c.tag AS clan_tag
         FROM known_players kp
         LEFT JOIN player_skins sk ON sk.uuid = kp.uuid
         LEFT JOIN clan_members cm ON cm.uuid = kp.uuid
         LEFT JOIN clans c ON c.id = cm.clan_id
         WHERE ($1 = ''
                OR position(lower($1) in lower(kp.username)) > 0
                OR (ltrim($1, '.') <> '' AND position(lower(ltrim($1, '.')) in lower(ltrim(kp.username, '.'))) > 0))
         ORDER BY kp.last_seen_at DESC NULLS LAST, kp.play_seconds DESC, kp.username ASC
         LIMIT $2"
    )
    .bind(&q)
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    // Typo-tolerant fallback: when a non-empty query finds no exact/substring match,
    // return the closest known players so the search never shows an empty dead end.
    if rows.is_empty() && !q.is_empty() {
        let mut candidates = sqlx::query(
            "WITH known_players AS (
                 SELECT COALESCE(ps.uuid, ma.uuid) AS uuid,
                        COALESCE(ps.username, ma.username) AS username,
                        COALESCE(ps.coins, 0) AS coins,
                        COALESCE(ps.play_seconds, 0) AS play_seconds,
                        ps.last_seen_at,
                        ma.user_id AS linked_user_id
                 FROM player_stats ps
                 FULL OUTER JOIN minecraft_accounts ma ON ma.uuid = ps.uuid
             )
             SELECT kp.uuid,
                    kp.username,
                    kp.coins,
                    kp.play_seconds,
                    kp.linked_user_id,
                    sk.texture_hash AS skin_hash,
                    c.tag AS clan_tag
             FROM known_players kp
             LEFT JOIN player_skins sk ON sk.uuid = kp.uuid
             LEFT JOIN clan_members cm ON cm.uuid = kp.uuid
             LEFT JOIN clans c ON c.id = cm.clan_id
             ORDER BY kp.last_seen_at DESC NULLS LAST, kp.play_seconds DESC, kp.username ASC
             LIMIT 500"
        )
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?;

        candidates.sort_by(|a, b| {
            let ua: String = a.try_get("username").unwrap_or_default();
            let ub: String = b.try_get("username").unwrap_or_default();
            search_fuzzy_score(&q, &ub).cmp(&search_fuzzy_score(&q, &ua))
        });
        candidates.truncate(limit as usize);
        rows = candidates;
    }

    let online_players = {
        let admin_state = GLOBAL_ADMIN_STATE.read().await;
        admin_state.online_players.clone()
    };

    let mut players = Vec::with_capacity(rows.len());
    for row in rows {
        let uuid: String = row.try_get("uuid").map_err(|e| internal_error(e))?;
        let username: String = row.try_get("username").map_err(|e| internal_error(e))?;
        let coins: i64 = row.try_get("coins").map_err(|e| internal_error(e))?;
        let play_seconds: i64 = row.try_get("play_seconds").map_err(|e| internal_error(e))?;
        let linked_user_id: Option<i64> = row.try_get("linked_user_id").map_err(|e| internal_error(e))?;
        let skin_hash: Option<String> = row.try_get("skin_hash").ok().flatten();
        let clan_tag: Option<String> = row.try_get("clan_tag").ok().flatten();
        let presence = resolve_player_presence(&uuid, &username, linked_user_id, &online_players).await;
        players.push(PlayerSearchEntry {
            uuid,
            username,
            skin_hash,
            coins,
            play_seconds,
            clan_tag,
            status: presence.status,
            status_label: presence.status_label,
        });
    }

    Ok((
        [(header::CACHE_CONTROL, "no-cache")],
        Json(PlayerSearchResponse { players }),
    ))
}

/// The UUID and name behind what somebody typed or clicked: either works.
pub(crate) async fn resolve_known_player(
    pool: &sqlx::PgPool,
    identifier: &str,
) -> Result<(String, String), StatusCode> {
    let ident = identifier.trim();
    if ident.is_empty() || ident.len() > 64 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let resolved: Option<(String, String)> = sqlx::query_as(
        "SELECT uuid, username FROM (
             SELECT uuid, username, 0 AS prio FROM player_stats
             WHERE lower(uuid) = lower($1)
                OR lower(username) = lower($1)
                OR (ltrim($1, '.') <> '' AND lower(ltrim(username, '.')) = lower(ltrim($1, '.')))
             UNION ALL
             SELECT uuid, username, 1 AS prio FROM minecraft_accounts
             WHERE lower(uuid) = lower($1)
                OR lower(username) = lower($1)
                OR (ltrim($1, '.') <> '' AND lower(ltrim(username, '.')) = lower(ltrim($1, '.')))
         ) candidates
         ORDER BY prio ASC
         LIMIT 1"
    )
    .bind(ident)
    .fetch_optional(pool)
    .await
    .map_err(|e| internal_error(e))?;

    resolved.ok_or(StatusCode::NOT_FOUND)
}

pub(crate) async fn get_player_profile(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Path(identifier): Path<String>,
) -> Result<impl IntoResponse, StatusCode> {
    let (uuid, username) = resolve_known_player(&pool, &identifier).await?;

    let stats_row = sqlx::query(
        "SELECT coins,
                play_seconds, blocks_placed, blocks_broken,
                mobs_killed, deaths, distance_cm, items_crafted, fish_caught,
                damage_dealt, damage_taken, logins, items_picked_up,
                items_enchanted, tools_broken, animals_bred, times_slept,
                advancements, ores_mined, logs_chopped, foraged_items,
                crops_harvested, crops_planted, sheep_sheared, honey_collected,
                composter_used, fishing_treasures, fishing_junk, jumps,
                food_eaten, items_smelted, villager_trades, raids_won,
                first_seen_at::text AS first_seen_at,
                last_seen_at::text AS last_seen_at
         FROM player_stats
         WHERE uuid = $1"
    )
    .bind(&uuid)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let (coins, stats) = match stats_row {
        Some(ref row) => {
            let coins: i64 = row.try_get("coins").map_err(|e| internal_error(e))?;
            let stats = account_stats_from_row(row)?;
            (coins, stats)
        }
        None => (0, None),
    };

    let skin_row = sqlx::query(
        "SELECT texture_hash, model FROM player_skins WHERE uuid = $1"
    )
    .bind(&uuid)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let (skin_hash, skin_model) = match skin_row {
        Some(row) => (
            row.try_get::<Option<String>, _>("texture_hash").ok().flatten(),
            row.try_get::<String, _>("model").unwrap_or_else(|_| "classic".to_string()),
        ),
        None => (None, "classic".to_string()),
    };

    let linked_user_id: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM minecraft_accounts WHERE uuid = $1"
    )
    .bind(&uuid)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let viewer_user_id = optional_session_user_id(&pool, &headers).await;
    let is_self = viewer_user_id.is_some() && viewer_user_id == linked_user_id;
    let chat_user_id = match (viewer_user_id, linked_user_id) {
        (Some(viewer), Some(target)) if viewer != target => Some(target),
        _ => None,
    };

    let online_players = {
        let admin_state = GLOBAL_ADMIN_STATE.read().await;
        admin_state.online_players.clone()
    };
    let presence = resolve_player_presence(&uuid, &username, linked_user_id, &online_players).await;

    let clan_row = sqlx::query(
        "SELECT c.id::text AS id, c.tag, c.name, cm.role, cm.joined_at::text AS joined_at
         FROM clan_members cm
         JOIN clans c ON c.id = cm.clan_id
         WHERE cm.uuid = $1"
    )
    .bind(&uuid)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let clan = match clan_row {
        Some(row) => Some(PlayerProfileClan {
            id: row.try_get("id").map_err(|e| internal_error(e))?,
            tag: row.try_get("tag").map_err(|e| internal_error(e))?,
            name: row.try_get("name").map_err(|e| internal_error(e))?,
            role: row.try_get("role").map_err(|e| internal_error(e))?,
            joined_at: row.try_get("joined_at").map_err(|e| internal_error(e))?,
        }),
        None => None,
    };

    let active_listings: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM market_listings WHERE uuid = $1 AND status = 'active' AND remaining > 0"
    )
    .bind(&uuid)
    .fetch_one(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let active_contract_row = sqlx::query(
        "SELECT target, progress, reward, expires_at::text AS expires_at
         FROM economy_contracts
         WHERE uuid = $1 AND status = 'active' AND expires_at > now()
         ORDER BY created_at DESC
         LIMIT 1",
    )
    .bind(&uuid)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let active_contract = active_contract_row.map(|row| PlayerProfileActiveContract {
        target: row.get("target"),
        progress: row.get("progress"),
        reward: row.get("reward"),
        expires_at: row.get("expires_at"),
    });

    let completed_contracts: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::bigint FROM economy_contracts WHERE uuid = $1 AND status = 'paid'",
    )
    .bind(&uuid)
    .fetch_one(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let trades_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::bigint
         FROM market_orders o
         JOIN market_listings l ON l.id = o.listing_id
         WHERE o.buyer_uuid = $1 OR l.uuid = $1",
    )
    .bind(&uuid)
    .fetch_one(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let badges = profile_badges(stats.as_ref(), trades_count, completed_contracts, clan.is_some());

    let activity_rows = sqlx::query(
        "SELECT id, kind, created_at::text AS created_at, amount, meta
         FROM (
             SELECT
                 'mg-' || id::text AS id,
                 'minigame_win' AS kind,
                 COALESCE(settled_at, created_at) AS ts,
                 COALESCE(settled_at, created_at) AS created_at,
                 payout::bigint AS amount,
                 jsonb_build_object('game', game, 'bet', bet, 'payout', payout) AS meta
             FROM minigame_rounds
             WHERE uuid = $1 AND outcome = 'paid' AND payout > bet
             UNION ALL
             SELECT
                 'mkt-' || o.id AS id,
                 CASE WHEN l.uuid = $1 AND o.buyer_uuid <> $1 THEN 'market_sell' ELSE 'market_buy' END AS kind,
                 o.created_at AS ts,
                 o.created_at AS created_at,
                 o.total::bigint AS amount,
                 jsonb_build_object(
                     'item_key', COALESCE(l.item->>'key', 'minecraft:air'),
                     'display_name', NULLIF(l.item->>'display_name', ''),
                     'quantity', o.quantity
                 ) AS meta
             FROM market_orders o
             JOIN market_listings l ON l.id = o.listing_id
             WHERE o.buyer_uuid = $1 OR l.uuid = $1
             UNION ALL
             SELECT
                 'ctr-' || ec.id AS id,
                 'contract_paid' AS kind,
                 ec.created_at AS ts,
                 ec.created_at AS created_at,
                 ec.reward::bigint AS amount,
                 jsonb_build_object('target', ec.target) AS meta
             FROM economy_contracts ec
             WHERE ec.uuid = $1 AND ec.status = 'paid'
             UNION ALL
             SELECT
                 'clan-' || cm.clan_id::text AS id,
                 'clan_join' AS kind,
                 cm.joined_at AS ts,
                 cm.joined_at AS created_at,
                 NULL::bigint AS amount,
                 jsonb_build_object('tag', c.tag, 'name', c.name, 'role', cm.role) AS meta
             FROM clan_members cm
             JOIN clans c ON c.id = cm.clan_id
             WHERE cm.uuid = $1
         ) feed
         ORDER BY ts DESC
         LIMIT 15",
    )
    .bind(&uuid)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let activity: Vec<PlayerActivityEvent> = activity_rows
        .into_iter()
        .map(|row| PlayerActivityEvent {
            id: row.get("id"),
            kind: row.get("kind"),
            created_at: row.get("created_at"),
            amount: row.get("amount"),
            meta: row.get("meta"),
        })
        .collect();

    Ok((
        [(header::CACHE_CONTROL, "no-cache")],
        Json(PlayerProfileView {
            uuid,
            username,
            skin_hash,
            skin_model,
            coins,
            stats,
            presence,
            clan,
            active_listings,
            linked: linked_user_id.is_some(),
            chat_user_id,
            is_self,
            contracts: PlayerProfileContracts {
                active: active_contract,
                completed_count: completed_contracts,
            },
            badges,
            activity,
        }),
    ))
}
