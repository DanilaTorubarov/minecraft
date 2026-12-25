//! Minecraft's own statistics and advancements, as shown in the game's menus.

use crate::*;
use std::collections::BTreeMap;

pub(crate) const PROGRESS_REPORT_MAX_PLAYERS: usize = 50;
const MAX_STAT_CATEGORIES: usize = 32;
const MAX_STAT_ENTRIES: usize = 20_000;
const MAX_ADVANCEMENTS: usize = 2_000;
// Minecraft counts in signed 32-bit numbers.
const MAX_STAT_VALUE: i64 = i32::MAX as i64;

/// Category (`minecraft:mined`) to entry (`minecraft:stone`) to value.
pub(crate) type GameStats = BTreeMap<String, BTreeMap<String, i64>>;

#[derive(serde::Deserialize, serde::Serialize)]
pub(crate) struct GameAdvancement {
    pub(crate) done: bool,
    /// How many of its steps the player has.
    pub(crate) steps: i32,
    /// When the last step was made, as the game wrote it.
    pub(crate) at: Option<String>,
}

#[derive(serde::Deserialize)]
pub(crate) struct ProgressPlayer {
    pub(crate) uuid: String,
    pub(crate) stats: GameStats,
    pub(crate) advancements: BTreeMap<String, GameAdvancement>,
}

#[derive(serde::Deserialize)]
pub(crate) struct ProgressReport {
    pub(crate) players: Vec<ProgressPlayer>,
}

fn is_game_key(key: &str) -> bool {
    key.len() <= 160
        && key.split_once(':').is_some_and(|(space, path)| !space.is_empty() && !path.is_empty())
        && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b':' | b'_' | b'-' | b'.' | b'/'))
}

fn valid_progress(player: &ProgressPlayer) -> bool {
    is_uuid(&player.uuid)
        && player.stats.len() <= MAX_STAT_CATEGORIES
        && player.stats.values().map(|entries| entries.len()).sum::<usize>() <= MAX_STAT_ENTRIES
        && player.stats.iter().all(|(category, entries)| {
            is_game_key(category)
                && entries.iter().all(|(key, value)| is_game_key(key) && (0..=MAX_STAT_VALUE).contains(value))
        })
        && player.advancements.len() <= MAX_ADVANCEMENTS
        && player.advancements.iter().all(|(key, progress)| {
            is_game_key(key)
                && (0..=10_000).contains(&progress.steps)
                && progress.at.as_deref().is_none_or(|at| at.len() <= 40 && at.is_ascii())
        })
}

/// The whole current state replaces the stored one, so a repeated report is harmless.
pub(crate) async fn report_game_progress(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(mut report): Json<ProgressReport>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    for player in report.players.iter_mut() {
        player.uuid = player.uuid.trim().to_lowercase();
    }
    if !(1..=PROGRESS_REPORT_MAX_PLAYERS).contains(&report.players.len())
        || !report.players.iter().all(valid_progress)
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut transaction = pool.begin().await.map_err(|e| internal_error(e))?;
    for player in &report.players {
        sqlx::query(
            "INSERT INTO player_game_progress (uuid, stats, advancements) VALUES ($1, $2, $3)
             ON CONFLICT (uuid) DO UPDATE SET stats = EXCLUDED.stats,
                 advancements = EXCLUDED.advancements, updated_at = now()",
        )
        .bind(&player.uuid)
        .bind(sqlx::types::Json(&player.stats))
        .bind(sqlx::types::Json(&player.advancements))
        .execute(&mut *transaction)
        .await
        .map_err(|e| internal_error(e))?;
    }
    transaction.commit().await.map_err(|e| internal_error(e))?;
    Ok(StatusCode::OK)
}

#[derive(serde::Serialize)]
pub(crate) struct GameProgressView {
    pub(crate) uuid: String,
    /// Null until the game server has reported this player.
    pub(crate) updated_at: Option<String>,
    pub(crate) stats: serde_json::Value,
    pub(crate) advancements: serde_json::Value,
}

pub(crate) async fn get_player_game_progress(
    State(pool): State<sqlx::PgPool>,
    Path(identifier): Path<String>,
) -> Result<impl IntoResponse, StatusCode> {
    let (uuid, _) = resolve_known_player(&pool, &identifier).await?;
    let row = sqlx::query(
        "SELECT stats, advancements, to_char(updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at
         FROM player_game_progress WHERE uuid = lower($1)",
    )
    .bind(&uuid)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let view = match row {
        Some(row) => GameProgressView {
            uuid,
            updated_at: row.try_get("updated_at").map_err(|e| internal_error(e))?,
            stats: row.try_get("stats").map_err(|e| internal_error(e))?,
            advancements: row.try_get("advancements").map_err(|e| internal_error(e))?,
        },
        None => GameProgressView {
            uuid,
            updated_at: None,
            stats: serde_json::json!({}),
            advancements: serde_json::json!({}),
        },
    };
    Ok(([(header::CACHE_CONTROL, "no-cache")], Json(view)))
}
