//! Easter egg: the trout.

use crate::*;

pub(crate) const TROUT_CLICK_MILESTONES: &[(i64, &str)] = &[
    (1, "clicks_1"),
    (10, "clicks_10"),
    (100, "clicks_100"),
    (1_000, "clicks_1000"),
    (10_000, "clicks_10000"),
    (100_000, "clicks_100000"),
    (1_000_000, "clicks_1000000"),
    (10_000_000, "clicks_10000000"),
];

#[derive(serde::Serialize)]
pub(crate) struct TroutProgressView {
    pub(crate) clicks: i64,
    pub(crate) golden_hits: i32,
    pub(crate) achievements: Vec<String>,
    pub(crate) newly_unlocked: Vec<String>,
}

#[derive(serde::Deserialize)]
pub(crate) struct TroutClickInput {
    pub(crate) delta: i64,
    #[serde(default)]
    pub(crate) golden: Option<i32>,
    #[serde(default)]
    pub(crate) fast_combo: Option<bool>,
}

pub(crate) fn evaluate_trout_achievements(
    clicks: i64,
    golden_hits: i32,
    fast_combo: bool,
    existing: &[String],
) -> (Vec<String>, Vec<String>) {
    let mut merged = existing.to_vec();
    let mut newly_unlocked = Vec::new();
    let mut unlock = |id: &str| {
        if !merged.iter().any(|item| item == id) {
            let owned = id.to_string();
            merged.push(owned.clone());
            newly_unlocked.push(owned);
        }
    };
    for &(threshold, id) in TROUT_CLICK_MILESTONES {
        if clicks >= threshold {
            unlock(id);
        }
    }
    if fast_combo {
        unlock("fast_combo");
    }
    if golden_hits > 0 {
        unlock("golden_trout");
    }
    (merged, newly_unlocked)
}

pub(crate) async fn get_trout_progress(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<TroutProgressView>, StatusCode> {
    let row = sqlx::query(
        "SELECT clicks, golden_hits, achievements FROM user_trout_progress WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let Some(row) = row else {
        return Ok(Json(TroutProgressView {
            clicks: 0,
            golden_hits: 0,
            achievements: Vec::new(),
            newly_unlocked: Vec::new(),
        }));
    };

    Ok(Json(TroutProgressView {
        clicks: row.get("clicks"),
        golden_hits: row.get("golden_hits"),
        achievements: row.get("achievements"),
        newly_unlocked: Vec::new(),
    }))
}

pub(crate) async fn record_trout_clicks(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<TroutClickInput>,
) -> Result<Json<TroutProgressView>, StatusCode> {
    if !(1..=500).contains(&input.delta) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let golden = input.golden.unwrap_or(0);
    let max_golden = input.delta.min(50) as i32;
    if golden < 0 || golden > max_golden {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let row = sqlx::query(
        "INSERT INTO user_trout_progress (user_id, clicks, golden_hits)
         VALUES ($1, $2, $3)
         ON CONFLICT (user_id) DO UPDATE
         SET clicks = user_trout_progress.clicks + EXCLUDED.clicks,
             golden_hits = user_trout_progress.golden_hits + EXCLUDED.golden_hits,
             updated_at = now()
         RETURNING clicks, golden_hits, achievements",
    )
    .bind(user_id)
    .bind(input.delta)
    .bind(golden)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let clicks: i64 = row.get("clicks");
    let golden_hits: i32 = row.get("golden_hits");
    let existing: Vec<String> = row.get("achievements");
    let (achievements, newly_unlocked) = evaluate_trout_achievements(
        clicks,
        golden_hits,
        input.fast_combo.unwrap_or(false),
        &existing,
    );

    if !newly_unlocked.is_empty() {
        sqlx::query(
            "UPDATE user_trout_progress SET achievements = $2, updated_at = now() WHERE user_id = $1",
        )
        .bind(user_id)
        .bind(&achievements)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    }

    tx.commit().await.map_err(|e| internal_error(e))?;

    Ok(Json(TroutProgressView {
        clicks,
        golden_hits,
        achievements,
        newly_unlocked,
    }))
}

#[derive(serde::Serialize)]
pub(crate) struct TroutLeaderboardEntry {
    pub(crate) rank: i64,
    pub(crate) display_name: String,
    pub(crate) clicks: i64,
    pub(crate) golden_hits: i32,
    pub(crate) achievements_count: usize,
    pub(crate) is_self: bool,
}

pub(crate) async fn get_trout_leaderboard(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<TroutLeaderboardEntry>>, StatusCode> {
    let viewer_id = optional_session_user_id(&pool, &headers).await;

    let rows = sqlx::query(
        "SELECT u.id AS user_id,
                COALESCE(NULLIF(TRIM(u.displayed_nickname), ''), u.login_displayed) AS display_name,
                p.clicks,
                p.golden_hits,
                p.achievements
         FROM user_trout_progress p
         JOIN users u ON u.id = p.user_id
         WHERE p.clicks > 0
         ORDER BY p.clicks DESC, p.updated_at ASC
         LIMIT 50",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let entries = rows
        .into_iter()
        .enumerate()
        .map(|(idx, row)| {
            let row_user_id: i64 = row.get("user_id");
            let achievements: Vec<String> = row.get("achievements");
            TroutLeaderboardEntry {
                rank: (idx + 1) as i64,
                display_name: row.get("display_name"),
                clicks: row.get("clicks"),
                golden_hits: row.get("golden_hits"),
                achievements_count: achievements.len(),
                is_self: viewer_id == Some(row_user_id),
            }
        })
        .collect();

    Ok(Json(entries))
}
