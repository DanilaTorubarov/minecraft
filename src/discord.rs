//! Discord: account linking and the internal API of the bot.

use crate::*;

pub(crate) const DISCORD_OAUTH_STATE_TTL_SECONDS: i64 = 600;

pub(crate) fn discord_enabled() -> bool {
    !matches!(
        std::env::var("DISCORD_ENABLED")
            .ok()
            .as_deref()
            .map(str::trim)
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("false" | "0" | "no" | "off")
    )
}

pub(crate) fn discord_oauth_config() -> Option<(String, String, String)> {
    if !discord_enabled() {
        return None;
    }
    let client_id = std::env::var("DISCORD_OAUTH_CLIENT_ID")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())?;
    let client_secret = std::env::var("DISCORD_OAUTH_CLIENT_SECRET")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())?;
    let redirect_uri = std::env::var("DISCORD_OAUTH_REDIRECT_URI")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            let base = std::env::var("PUBLIC_SITE_URL")
                .ok()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "https://localhost".to_owned());
            format!("{}/api/discord/oauth/callback", base.trim_end_matches('/'))
        });
    Some((client_id, client_secret, redirect_uri))
}

#[derive(serde::Serialize)]
pub(crate) struct DiscordAccountView {
    pub(crate) discord_id: String,
    pub(crate) discord_username: String,
    pub(crate) linked_at: String,
}

#[derive(serde::Serialize)]
pub(crate) struct DiscordLinkResponse {
    pub(crate) enabled: bool,
    pub(crate) oauth_enabled: bool,
    pub(crate) account: Option<DiscordAccountView>,
}

pub(crate) async fn get_discord_link(
    SessionUser { user_id }: SessionUser,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<DiscordLinkResponse>, StatusCode> {
    let enabled = discord_enabled();
    let oauth_enabled = enabled && discord_oauth_config().is_some();
    let row = sqlx::query(
        "SELECT discord_id, discord_username, linked_at::text AS linked_at
         FROM discord_accounts
         WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let account = match row {
        Some(r) => Some(DiscordAccountView {
            discord_id: r.try_get("discord_id").map_err(|e| internal_error(e))?,
            discord_username: r
                .try_get("discord_username")
                .map_err(|e| internal_error(e))?,
            linked_at: r.try_get("linked_at").map_err(|e| internal_error(e))?,
        }),
        None => None,
    };

    Ok(Json(DiscordLinkResponse {
        enabled,
        oauth_enabled,
        account,
    }))
}

#[derive(serde::Serialize)]
pub(crate) struct DiscordOAuthStartResponse {
    pub(crate) url: String,
}

pub(crate) async fn start_discord_oauth(
    SessionUser { user_id }: SessionUser,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<DiscordOAuthStartResponse>, StatusCode> {
    let (client_id, _client_secret, redirect_uri) =
        discord_oauth_config().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;

    let state = new_session_token()?;
    let state_hash = hash_token(&state);

    let _ = sqlx::query("DELETE FROM discord_oauth_states WHERE expires_at <= now()")
        .execute(&pool)
        .await;

    sqlx::query(
        "INSERT INTO discord_oauth_states (state_hash, user_id, expires_at)
         VALUES ($1, $2, now() + make_interval(secs => $3))",
    )
    .bind(&state_hash)
    .bind(user_id)
    .bind(DISCORD_OAUTH_STATE_TTL_SECONDS as f64)
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let url = reqwest::Url::parse_with_params(
        "https://discord.com/oauth2/authorize",
        &[
            ("client_id", client_id.as_str()),
            ("response_type", "code"),
            ("redirect_uri", redirect_uri.as_str()),
            ("scope", "identify"),
            ("state", state.as_str()),
        ],
    )
    .map_err(|e| internal_error(e))?
    .to_string();

    Ok(Json(DiscordOAuthStartResponse { url }))
}

#[derive(serde::Deserialize)]
pub(crate) struct DiscordOAuthCallbackQuery {
    pub(crate) code: Option<String>,
    pub(crate) state: Option<String>,
    pub(crate) error: Option<String>,
}

#[derive(serde::Deserialize)]
pub(crate) struct DiscordTokenResponse {
    pub(crate) access_token: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct DiscordMeResponse {
    pub(crate) id: String,
    pub(crate) username: String,
    pub(crate) global_name: Option<String>,
}

pub(crate) async fn discord_oauth_callback(
    session: Result<SessionUser, StatusCode>,
    Query(query): Query<DiscordOAuthCallbackQuery>,
    State(pool): State<sqlx::PgPool>,
) -> axum::response::Redirect {
    use axum::response::Redirect;

    if query.error.is_some() {
        return Redirect::to("/cabinet?discord=error");
    }
    let (Some(code), Some(state)) = (
        query.code.filter(|s| !s.trim().is_empty()),
        query.state.filter(|s| !s.trim().is_empty()),
    ) else {
        return Redirect::to("/cabinet?discord=error");
    };
    let state_hash = hash_token(&state);
    let state_row = sqlx::query(
        "DELETE FROM discord_oauth_states
         WHERE state_hash = $1 AND expires_at > now()
         RETURNING user_id",
    )
    .bind(&state_hash)
    .fetch_optional(&pool)
    .await;

    let user_id: i64 = match state_row {
        Ok(Some(row)) => match row.try_get("user_id") {
            Ok(id) => id,
            Err(_) => return Redirect::to("/cabinet?discord=error"),
        },
        _ => return Redirect::to("/cabinet?discord=error"),
    };

    // The link must finish in the browser session that started it. Otherwise someone
    // could send their own authorization link to a victim and get the victim's Discord
    // attached to the sender's account.
    if !matches!(session, Ok(SessionUser { user_id: current }) if current == user_id) {
        let _ = audit(&pool, "discord_link_refused", Some(user_id), Some("finished in another session"), None).await;
        return Redirect::to("/cabinet?discord=error");
    }

    let Some((client_id, client_secret, redirect_uri)) = discord_oauth_config() else {
        return Redirect::to("/cabinet?discord=error");
    };

    let http = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
    {
        Ok(c) => c,
        Err(_) => return Redirect::to("/cabinet?discord=error"),
    };

    let token_res = http
        .post("https://discord.com/api/v10/oauth2/token")
        .form(&[
            ("client_id", client_id.as_str()),
            ("client_secret", client_secret.as_str()),
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", redirect_uri.as_str()),
        ])
        .send()
        .await;

    let token_body: DiscordTokenResponse = match token_res {
        Ok(resp) if resp.status().is_success() => match resp.json().await {
            Ok(b) => b,
            Err(_) => return Redirect::to("/cabinet?discord=error"),
        },
        _ => return Redirect::to("/cabinet?discord=error"),
    };

    let me_res = http
        .get("https://discord.com/api/v10/users/@me")
        .bearer_auth(&token_body.access_token)
        .send()
        .await;

    let me: DiscordMeResponse = match me_res {
        Ok(resp) if resp.status().is_success() => match resp.json().await {
            Ok(b) => b,
            Err(_) => return Redirect::to("/cabinet?discord=error"),
        },
        _ => return Redirect::to("/cabinet?discord=error"),
    };

    if me.id.is_empty() || !me.id.bytes().all(|b| b.is_ascii_digit()) {
        return Redirect::to("/cabinet?discord=error");
    }

    let display_username = me
        .global_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(me.username.trim())
        .chars()
        .take(64)
        .collect::<String>();

    let existing = sqlx::query(
        "SELECT user_id FROM discord_accounts WHERE discord_id = $1",
    )
    .bind(&me.id)
    .fetch_optional(&pool)
    .await;

    if let Ok(Some(row)) = existing {
        if let Ok(owner_id) = row.try_get::<i64, _>("user_id") {
            if owner_id != user_id {
                return Redirect::to("/cabinet?discord=conflict");
            }
        }
    }

    let upsert = sqlx::query(
        "INSERT INTO discord_accounts (user_id, discord_id, discord_username, linked_at)
         VALUES ($1, $2, $3, now())
         ON CONFLICT (user_id) DO UPDATE
             SET discord_id = EXCLUDED.discord_id,
                 discord_username = EXCLUDED.discord_username,
                 linked_at = now()",
    )
    .bind(user_id)
    .bind(&me.id)
    .bind(&display_username)
    .execute(&pool)
    .await;

    match upsert {
        Ok(_) => {
            let _ = audit(&pool, "discord_link", Some(user_id), Some(&me.id), None).await;
            Redirect::to("/cabinet?discord=linked")
        }
        Err(sqlx::Error::Database(db)) if db.is_unique_violation() => {
            Redirect::to("/cabinet?discord=conflict")
        }
        Err(_) => Redirect::to("/cabinet?discord=error"),
    }
}

pub(crate) async fn unlink_discord(
    SessionUser { user_id }: SessionUser,
    State(pool): State<sqlx::PgPool>,
) -> Result<StatusCode, StatusCode> {
    // Unlinking would turn a muted player into an anonymous, unmuted sender.
    bridge_sender_may_write(&pool, Some(user_id)).await?;
    sqlx::query("DELETE FROM discord_accounts WHERE user_id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    let _ = audit(&pool, "discord_unlink", Some(user_id), None, None).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordLinkedResponse {
    pub(crate) discord_ids: Vec<String>,
}

pub(crate) async fn internal_discord_linked(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalDiscordLinkedResponse>, StatusCode> {
    require_service_token(&headers)?;
    let rows = sqlx::query("SELECT discord_id FROM discord_accounts")
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    let mut discord_ids = Vec::with_capacity(rows.len());
    for row in rows {
        discord_ids.push(
            row.try_get("discord_id")
                .map_err(|e| internal_error(e))?,
        );
    }
    Ok(Json(InternalDiscordLinkedResponse { discord_ids }))
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordMcAccount {
    pub(crate) uuid: String,
    pub(crate) username: String,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordStatusResponse {
    pub(crate) linked: bool,
    pub(crate) discord_username: Option<String>,
    pub(crate) login: Option<String>,
    pub(crate) minecraft_accounts: Vec<InternalDiscordMcAccount>,
}

pub(crate) async fn internal_discord_status(
    headers: HeaderMap,
    Path(discord_id): Path<String>,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalDiscordStatusResponse>, StatusCode> {
    require_service_token(&headers)?;
    if discord_id.is_empty() || discord_id.len() > 32 || !discord_id.bytes().all(|b| b.is_ascii_digit()) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let row = sqlx::query(
        "SELECT d.user_id, d.discord_username, u.login_displayed
         FROM discord_accounts d
         JOIN users u ON u.id = d.user_id
         WHERE d.discord_id = $1",
    )
    .bind(&discord_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let Some(row) = row else {
        return Ok(Json(InternalDiscordStatusResponse {
            linked: false,
            discord_username: None,
            login: None,
            minecraft_accounts: Vec::new(),
        }));
    };

    let user_id: i64 = row.try_get("user_id").map_err(|e| internal_error(e))?;
    let discord_username: String = row
        .try_get("discord_username")
        .map_err(|e| internal_error(e))?;
    let login: String = row
        .try_get("login_displayed")
        .map_err(|e| internal_error(e))?;

    let mc_rows = sqlx::query(
        "SELECT uuid, username FROM minecraft_accounts WHERE user_id = $1 ORDER BY linked_at ASC",
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut minecraft_accounts = Vec::with_capacity(mc_rows.len());
    for mc in mc_rows {
        minecraft_accounts.push(InternalDiscordMcAccount {
            uuid: mc.try_get("uuid").map_err(|e| internal_error(e))?,
            username: mc.try_get("username").map_err(|e| internal_error(e))?,
        });
    }

    Ok(Json(InternalDiscordStatusResponse {
        linked: true,
        discord_username: Some(discord_username),
        login: Some(login),
        minecraft_accounts,
    }))
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordOnlinePlayer {
    pub(crate) username: String,
    pub(crate) world: Option<String>,
    pub(crate) ping: Option<i32>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordOnlineResponse {
    pub(crate) online: bool,
    pub(crate) server_version: String,
    pub(crate) tps: Option<f64>,
    pub(crate) players: Vec<InternalDiscordOnlinePlayer>,
}

pub(crate) async fn internal_discord_online(
    headers: HeaderMap,
) -> Result<Json<InternalDiscordOnlineResponse>, StatusCode> {
    require_service_token(&headers)?;
    let state = GLOBAL_ADMIN_STATE.read().await;
    if state.is_live() {
        let players = state
            .online_players
            .iter()
            .filter(|p| !p.is_vanished)
            .map(|p| InternalDiscordOnlinePlayer {
                username: p.username.clone(),
                world: p.world.clone(),
                ping: p.ping,
            })
            .collect();
        Ok(Json(InternalDiscordOnlineResponse {
            online: true,
            server_version: state.server_version.clone(),
            tps: Some(state.tps[0]),
            players,
        }))
    } else {
        Ok(Json(InternalDiscordOnlineResponse {
            online: false,
            server_version: state.server_version.clone(),
            tps: None,
            players: Vec::new(),
        }))
    }
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalDiscordStatsQuery {
    pub(crate) discord_id: Option<String>,
    pub(crate) username: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordStatsAccount {
    pub(crate) username: String,
    pub(crate) play_seconds: i64,
    pub(crate) blocks_placed: i64,
    pub(crate) blocks_broken: i64,
    pub(crate) mobs_killed: i64,
    pub(crate) deaths: i64,
    pub(crate) distance_cm: i64,
    pub(crate) items_crafted: i64,
    pub(crate) advancements: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordStatsResponse {
    pub(crate) linked: bool,
    pub(crate) accounts: Vec<InternalDiscordStatsAccount>,
}

pub(crate) async fn internal_discord_stats(
    headers: HeaderMap,
    Query(query): Query<InternalDiscordStatsQuery>,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalDiscordStatsResponse>, StatusCode> {
    require_service_token(&headers)?;

    let username = query
        .username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(name) = username {
        let rows = sqlx::query(
            "SELECT username, play_seconds, blocks_placed, blocks_broken,
                    mobs_killed, deaths, distance_cm, items_crafted, advancements
             FROM player_stats
             WHERE LOWER(username) = LOWER($1)
             ORDER BY last_seen_at DESC
             LIMIT 3",
        )
        .bind(name)
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?;

        let mut accounts = Vec::with_capacity(rows.len());
        for r in rows {
            accounts.push(InternalDiscordStatsAccount {
                username: r.try_get("username").map_err(|e| internal_error(e))?,
                play_seconds: r.try_get("play_seconds").map_err(|e| internal_error(e))?,
                blocks_placed: r.try_get("blocks_placed").map_err(|e| internal_error(e))?,
                blocks_broken: r.try_get("blocks_broken").map_err(|e| internal_error(e))?,
                mobs_killed: r.try_get("mobs_killed").map_err(|e| internal_error(e))?,
                deaths: r.try_get("deaths").map_err(|e| internal_error(e))?,
                distance_cm: r.try_get("distance_cm").map_err(|e| internal_error(e))?,
                items_crafted: r.try_get("items_crafted").map_err(|e| internal_error(e))?,
                advancements: r.try_get("advancements").map_err(|e| internal_error(e))?,
            });
        }
        return Ok(Json(InternalDiscordStatsResponse {
            linked: !accounts.is_empty(),
            accounts,
        }));
    }

    let Some(discord_id) = query
        .discord_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return Err(StatusCode::BAD_REQUEST);
    };

    let linked_exists: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM discord_accounts WHERE discord_id = $1",
    )
    .bind(discord_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let Some(user_id) = linked_exists else {
        return Ok(Json(InternalDiscordStatsResponse {
            linked: false,
            accounts: Vec::new(),
        }));
    };

    let rows = sqlx::query(
        "SELECT ma.username,
                COALESCE(ps.play_seconds, 0) AS play_seconds,
                COALESCE(ps.blocks_placed, 0) AS blocks_placed,
                COALESCE(ps.blocks_broken, 0) AS blocks_broken,
                COALESCE(ps.mobs_killed, 0) AS mobs_killed,
                COALESCE(ps.deaths, 0) AS deaths,
                COALESCE(ps.distance_cm, 0) AS distance_cm,
                COALESCE(ps.items_crafted, 0) AS items_crafted,
                COALESCE(ps.advancements, 0) AS advancements
         FROM minecraft_accounts ma
         LEFT JOIN player_stats ps ON ps.uuid = ma.uuid
         WHERE ma.user_id = $1
         ORDER BY ma.linked_at ASC",
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut accounts = Vec::with_capacity(rows.len());
    for r in rows {
        accounts.push(InternalDiscordStatsAccount {
            username: r.try_get("username").map_err(|e| internal_error(e))?,
            play_seconds: r.try_get("play_seconds").map_err(|e| internal_error(e))?,
            blocks_placed: r.try_get("blocks_placed").map_err(|e| internal_error(e))?,
            blocks_broken: r.try_get("blocks_broken").map_err(|e| internal_error(e))?,
            mobs_killed: r.try_get("mobs_killed").map_err(|e| internal_error(e))?,
            deaths: r.try_get("deaths").map_err(|e| internal_error(e))?,
            distance_cm: r.try_get("distance_cm").map_err(|e| internal_error(e))?,
            items_crafted: r.try_get("items_crafted").map_err(|e| internal_error(e))?,
            advancements: r.try_get("advancements").map_err(|e| internal_error(e))?,
        });
    }

    Ok(Json(InternalDiscordStatsResponse {
        linked: true,
        accounts,
    }))
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordMarketListing {
    pub(crate) id: String,
    pub(crate) seller: String,
    pub(crate) item_key: Option<String>,
    pub(crate) display_name: Option<String>,
    pub(crate) remaining: i32,
    pub(crate) unit_price: Option<i64>,
    pub(crate) lot_price: Option<i64>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordMarketResponse {
    pub(crate) total_active: i64,
    pub(crate) listings: Vec<InternalDiscordMarketListing>,
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalMarketQuery {
    pub(crate) q: Option<String>,
}

pub(crate) async fn internal_discord_market(
    headers: HeaderMap,
    Query(query): Query<InternalMarketQuery>,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalDiscordMarketResponse>, StatusCode> {
    require_service_token(&headers)?;

    let search = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let (total_active, rows) = if let Some(q) = search {
        let clipped: String = q.chars().take(64).collect();
        let pattern = format!("%{clipped}%");
        let total: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM market_listings
             WHERE status = 'active' AND remaining > 0
               AND (
                   COALESCE(item->>'display_name', '') ILIKE $1
                   OR COALESCE(item->>'key', '') ILIKE $1
                   OR username ILIKE $1
               )",
        )
        .bind(&pattern)
        .fetch_one(&pool)
        .await
        .map_err(|e| internal_error(e))?;

        let rows = sqlx::query(
            "SELECT id, username, item->>'key' AS item_key, item->>'display_name' AS display_name,
                    remaining, unit_price, lot_price
             FROM market_listings
             WHERE status = 'active' AND remaining > 0
               AND (
                   COALESCE(item->>'display_name', '') ILIKE $1
                   OR COALESCE(item->>'key', '') ILIKE $1
                   OR username ILIKE $1
               )
             ORDER BY created_at DESC
             LIMIT 10",
        )
        .bind(&pattern)
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?;
        (total, rows)
    } else {
        let total: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM market_listings WHERE status = 'active' AND remaining > 0",
        )
        .fetch_one(&pool)
        .await
        .map_err(|e| internal_error(e))?;

        let rows = sqlx::query(
            "SELECT id, username, item->>'key' AS item_key, item->>'display_name' AS display_name,
                    remaining, unit_price, lot_price
             FROM market_listings
             WHERE status = 'active' AND remaining > 0
             ORDER BY created_at DESC
             LIMIT 10",
        )
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?;
        (total, rows)
    };

    let mut listings = Vec::with_capacity(rows.len());
    for r in rows {
        listings.push(InternalDiscordMarketListing {
            id: r.try_get("id").map_err(|e| internal_error(e))?,
            seller: r.try_get("username").map_err(|e| internal_error(e))?,
            item_key: r.try_get("item_key").map_err(|e| internal_error(e))?,
            display_name: r.try_get("display_name").map_err(|e| internal_error(e))?,
            remaining: r.try_get("remaining").map_err(|e| internal_error(e))?,
            unit_price: r.try_get("unit_price").map_err(|e| internal_error(e))?,
            lot_price: r.try_get("lot_price").map_err(|e| internal_error(e))?,
        });
    }

    Ok(Json(InternalDiscordMarketResponse {
        total_active,
        listings,
    }))
}

pub(crate) fn is_valid_discord_kv_key(key: &str) -> bool {
    if matches!(key, "status_board_channel_id" | "status_board_message_id") {
        return true;
    }
    if let Some(slug) = key.strip_prefix("audit_thread:") {
        return !slug.is_empty()
            && key.len() <= 64
            && slug
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
    }
    false
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordKvGetResponse {
    pub(crate) key: String,
    pub(crate) value: Option<String>,
}

pub(crate) async fn internal_discord_kv_get(
    headers: HeaderMap,
    Path(key): Path<String>,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalDiscordKvGetResponse>, StatusCode> {
    require_service_token(&headers)?;
    if !is_valid_discord_kv_key(&key) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let value: Option<String> = sqlx::query_scalar(
        "SELECT value FROM discord_bot_kv WHERE key = $1",
    )
    .bind(&key)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(Json(InternalDiscordKvGetResponse { key, value }))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalDiscordKvSetRequest {
    pub(crate) value: String,
}

pub(crate) async fn internal_discord_kv_set(
    headers: HeaderMap,
    Path(key): Path<String>,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalDiscordKvSetRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if !is_valid_discord_kv_key(&key) || body.value.len() > 256 {
        return Err(StatusCode::BAD_REQUEST);
    }
    sqlx::query(
        "INSERT INTO discord_bot_kv (key, value, updated_at)
         VALUES ($1, $2, now())
         ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()",
    )
    .bind(&key)
    .bind(body.value.trim())
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalDiscordAuditPollQuery {
    pub(crate) limit: Option<i64>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordAuditEvent {
    pub(crate) id: i64,
    pub(crate) at: String,
    pub(crate) event: String,
    pub(crate) user_id: Option<i64>,
    pub(crate) user_login: Option<String>,
    pub(crate) detail: Option<String>,
    pub(crate) ip: Option<String>,
    pub(crate) category: String,
    pub(crate) level: String,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordAuditPollResponse {
    pub(crate) events: Vec<InternalDiscordAuditEvent>,
}

pub(crate) async fn internal_discord_audit_poll(
    headers: HeaderMap,
    Query(query): Query<InternalDiscordAuditPollQuery>,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalDiscordAuditPollResponse>, StatusCode> {
    require_service_token(&headers)?;
    let limit = query.limit.unwrap_or(50).clamp(1, 100);

    let stored: Option<String> = sqlx::query_scalar(
        "SELECT value FROM discord_bot_kv WHERE key = 'audit_last_id'",
    )
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let last_id = match stored.and_then(|s| s.parse::<i64>().ok()) {
        Some(id) => id,
        None => {
            // First boot: start from current max(id) so historical logs are not flooded.
            let max_id: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(id), 0) FROM audit_log")
                .fetch_one(&pool)
                .await
                .map_err(|e| internal_error(e))?;
            sqlx::query(
                "INSERT INTO discord_bot_kv (key, value, updated_at)
                 VALUES ('audit_last_id', $1, now())
                 ON CONFLICT (key) DO NOTHING",
            )
            .bind(max_id.to_string())
            .execute(&pool)
            .await
            .map_err(|e| internal_error(e))?;
            return Ok(Json(InternalDiscordAuditPollResponse { events: Vec::new() }));
        }
    };

    let rows = sqlx::query(
        "SELECT a.id, a.at::text AS at, a.event, a.user_id, u.login_displayed AS user_login,
                a.detail, a.ip, a.category, a.level
         FROM audit_log a
         LEFT JOIN users u ON u.id = a.user_id
         WHERE a.id > $1 AND a.at < now() - interval '2 seconds'
         ORDER BY a.id ASC
         LIMIT $2",
    )
    .bind(last_id)
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut events = Vec::with_capacity(rows.len());
    for r in rows {
        events.push(InternalDiscordAuditEvent {
            id: r.try_get("id").map_err(|e| internal_error(e))?,
            at: r.try_get("at").map_err(|e| internal_error(e))?,
            event: r.try_get("event").map_err(|e| internal_error(e))?,
            user_id: r.try_get("user_id").map_err(|e| internal_error(e))?,
            user_login: r.try_get("user_login").map_err(|e| internal_error(e))?,
            detail: r.try_get("detail").map_err(|e| internal_error(e))?,
            ip: r.try_get("ip").map_err(|e| internal_error(e))?,
            category: r.try_get("category").map_err(|e| internal_error(e))?,
            level: r.try_get("level").map_err(|e| internal_error(e))?,
        });
    }

    Ok(Json(InternalDiscordAuditPollResponse { events }))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalDiscordAuditAckRequest {
    pub(crate) last_id: i64,
}

pub(crate) async fn internal_discord_audit_ack(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalDiscordAuditAckRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if body.last_id < 0 {
        return Err(StatusCode::BAD_REQUEST);
    }
    sqlx::query(
        "INSERT INTO discord_bot_kv (key, value, updated_at)
         VALUES ('audit_last_id', $1, now())
         ON CONFLICT (key) DO UPDATE SET
             value = GREATEST(
                 CASE WHEN discord_bot_kv.value ~ '^[0-9]+$' THEN discord_bot_kv.value::bigint ELSE 0 END,
                 EXCLUDED.value::bigint
             )::text,
             updated_at = now()",
    )
    .bind(body.last_id.to_string())
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordDmNotification {
    pub(crate) dedupe_key: String,
    pub(crate) discord_id: String,
    pub(crate) kind: String,
    pub(crate) title: String,
    pub(crate) message: String,
    pub(crate) report_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) conversation_id: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordNotificationsPendingResponse {
    pub(crate) notifications: Vec<InternalDiscordDmNotification>,
}

pub(crate) async fn internal_discord_notifications_pending(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalDiscordNotificationsPendingResponse>, StatusCode> {
    require_service_token(&headers)?;
    let mut notifications = Vec::new();

    // 1. Unread territory alerts (last 24h)
    let alert_rows = sqlx::query(
        "SELECT ('alert:' || ta.id::text) AS dedupe_key,
                d.discord_id,
                ta.kind,
                ta.title,
                ta.message,
                ta.world,
                ta.x,
                ta.y,
                ta.z
         FROM territory_alerts ta
         JOIN minecraft_accounts ma ON ma.uuid = ta.uuid
         JOIN discord_accounts d ON d.user_id = ma.user_id
         WHERE ta.read = false
           AND ta.created_at > now() - interval '24 hours'
           AND NOT EXISTS (
               SELECT 1 FROM discord_dm_sent s WHERE s.dedupe_key = 'alert:' || ta.id::text
           )
         ORDER BY ta.created_at ASC
         LIMIT 25",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    for r in alert_rows {
        let mut msg: String = r.try_get("message").map_err(|e| internal_error(e))?;
        let world: Option<String> = r.try_get("world").map_err(|e| internal_error(e))?;
        let x: Option<i32> = r.try_get("x").map_err(|e| internal_error(e))?;
        let y: Option<i32> = r.try_get("y").map_err(|e| internal_error(e))?;
        let z: Option<i32> = r.try_get("z").map_err(|e| internal_error(e))?;
        if let (Some(w), Some(cx), Some(cy), Some(cz)) = (world, x, y, z) {
            msg.push_str(&format!("\n📍 Координаты: `{w}` ({cx}, {cy}, {cz})"));
        }
        notifications.push(InternalDiscordDmNotification {
            dedupe_key: r.try_get("dedupe_key").map_err(|e| internal_error(e))?,
            discord_id: r.try_get("discord_id").map_err(|e| internal_error(e))?,
            kind: r.try_get("kind").map_err(|e| internal_error(e))?,
            title: r.try_get("title").map_err(|e| internal_error(e))?,
            message: msg,
            report_id: None,
            conversation_id: None,
        });
    }

    // 2. Low-fuel private blocks (12h bucket dedupe)
    let fuel_rows = sqlx::query(
        "SELECT ('fuel:' || pb.id::text || ':' || floor(extract(epoch from now()) / 43200)::bigint::text) AS dedupe_key,
                d.discord_id,
                pb.block_index,
                pb.world,
                pb.x,
                pb.y,
                pb.z,
                pb.fuel_seconds
         FROM private_blocks pb
         JOIN minecraft_accounts ma ON ma.uuid = pb.uuid
         JOIN discord_accounts d ON d.user_id = ma.user_id
         WHERE pb.placed = true
           AND pb.fuel_seconds > 0
           AND pb.fuel_seconds <= 7200
           AND NOT EXISTS (
               SELECT 1 FROM discord_dm_sent s
               WHERE s.dedupe_key = 'fuel:' || pb.id::text || ':' || floor(extract(epoch from now()) / 43200)::bigint::text
           )
         ORDER BY pb.fuel_seconds ASC
         LIMIT 25",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    for r in fuel_rows {
        let block_index: i32 = r.try_get("block_index").map_err(|e| internal_error(e))?;
        let world: String = r.try_get("world").map_err(|e| internal_error(e))?;
        let x: i32 = r.try_get("x").map_err(|e| internal_error(e))?;
        let y: i32 = r.try_get("y").map_err(|e| internal_error(e))?;
        let z: i32 = r.try_get("z").map_err(|e| internal_error(e))?;
        let fuel_seconds: i64 = r.try_get("fuel_seconds").map_err(|e| internal_error(e))?;
        let mins = (fuel_seconds / 60).max(1);
        notifications.push(InternalDiscordDmNotification {
            dedupe_key: r.try_get("dedupe_key").map_err(|e| internal_error(e))?,
            discord_id: r.try_get("discord_id").map_err(|e| internal_error(e))?,
            kind: "fuel_low".to_string(),
            title: format!("⛽ Низкий заряд привата #{block_index}"),
            message: format!(
                "Осталось топлива примерно на **{mins} мин.**\n📍 `{world}` ({x}, {y}, {z})"
            ),
            report_id: None,
            conversation_id: None,
        });
    }

    // 3. Pending offline mail parcels (last 24h)
    let parcel_rows = sqlx::query(
        "SELECT ('parcel:' || mp.id::text) AS dedupe_key,
                d.discord_id,
                mp.sender_username,
                mp.coins,
                mp.quantity,
                mp.item->>'display_name' AS display_name,
                mp.item->>'key' AS item_key,
                mp.message
         FROM mail_parcels mp
         JOIN minecraft_accounts ma ON ma.uuid = mp.recipient_uuid
         JOIN discord_accounts d ON d.user_id = ma.user_id
         WHERE mp.status = 'pending'
           AND mp.created_at > now() - interval '24 hours'
           AND NOT EXISTS (
               SELECT 1 FROM discord_dm_sent s WHERE s.dedupe_key = 'parcel:' || mp.id::text
           )
         ORDER BY mp.created_at ASC
         LIMIT 25",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    for r in parcel_rows {
        let sender: String = r.try_get("sender_username").map_err(|e| internal_error(e))?;
        let coins: i64 = r.try_get("coins").map_err(|e| internal_error(e))?;
        let quantity: i32 = r.try_get("quantity").map_err(|e| internal_error(e))?;
        let display_name: Option<String> = r.try_get("display_name").map_err(|e| internal_error(e))?;
        let item_key: Option<String> = r.try_get("item_key").map_err(|e| internal_error(e))?;
        let note: String = r.try_get("message").map_err(|e| internal_error(e))?;

        let mut parts = vec![format!("Отправитель: **{sender}**")];
        if coins > 0 {
            parts.push(format!("💰 Монеты: **{coins}**"));
        }
        if quantity > 0 {
            let item_label = display_name
                .as_deref()
                .filter(|s| !s.is_empty())
                .or(item_key.as_deref())
                .unwrap_or("Предмет");
            parts.push(format!("🎁 Предмет: **{item_label}** ×{quantity}"));
        }
        if !note.trim().is_empty() {
            parts.push(format!("💬 «{}»", note.trim()));
        }

        notifications.push(InternalDiscordDmNotification {
            dedupe_key: r.try_get("dedupe_key").map_err(|e| internal_error(e))?,
            discord_id: r.try_get("discord_id").map_err(|e| internal_error(e))?,
            kind: "parcel".to_string(),
            title: "📦 Новая посылка!".to_string(),
            message: parts.join("\n"),
            report_id: None,
            conversation_id: None,
        });
    }

    let report_rows = sqlx::query(
        "SELECT DISTINCT ON (r.id, r.status)
                ('report_status:' || r.id::text || ':' || r.status) AS dedupe_key,
                r.id::text AS report_id,
                COALESCE(r.reporter_discord_id, da.discord_id) AS discord_id,
                r.subject,
                r.status,
                r.status_note
         FROM reports r
         LEFT JOIN minecraft_accounts ma ON ma.uuid = r.reporter_uuid
         LEFT JOIN discord_accounts da_rep ON da_rep.discord_id = r.reporter_discord_id
         LEFT JOIN telegram_accounts ta_rep ON ta_rep.telegram_id = r.reporter_telegram_id
         LEFT JOIN discord_accounts da ON da.user_id = COALESCE(r.reporter_user_id, ma.user_id, da_rep.user_id, ta_rep.user_id)
         WHERE r.status <> 'open'
           AND r.updated_at > now() - interval '24 hours'
           AND COALESCE(r.reporter_discord_id, da.discord_id) IS NOT NULL
           AND NOT EXISTS (
               SELECT 1 FROM discord_dm_sent s
               WHERE s.dedupe_key = 'report_status:' || r.id::text || ':' || r.status
           )
         ORDER BY r.id, r.status, r.updated_at ASC
         LIMIT 25",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    for r in report_rows {
        let subject: String = r.try_get("subject").map_err(|e| internal_error(e))?;
        let status: String = r.try_get("status").map_err(|e| internal_error(e))?;
        let note: Option<String> = r.try_get("status_note").map_err(|e| internal_error(e))?;
        let status_ru = match status.as_str() {
            "reviewed" => "на рассмотрении",
            "resolved" => "решён",
            "dismissed" => "отклонён",
            _ => "открыт",
        };
        let suffix = note
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|n| format!("\n💬 {n}"))
            .unwrap_or_default();
        notifications.push(InternalDiscordDmNotification {
            dedupe_key: r.try_get("dedupe_key").map_err(|e| internal_error(e))?,
            discord_id: r.try_get("discord_id").map_err(|e| internal_error(e))?,
            kind: "report_status".to_string(),
            title: "🚨 Статус репорта обновлён".to_string(),
            message: format!("«{subject}»: **{status_ru}**{suffix}"),
            report_id: r.try_get("report_id").map_err(|e| internal_error(e))?,
            conversation_id: None,
        });
    }

    let reply_rows = sqlx::query(
        "SELECT ('report_reply:' || rc.id::text) AS dedupe_key,
                r.id::text AS report_id,
                COALESCE(r.reporter_discord_id, da.discord_id) AS discord_id,
                r.subject,
                rc.author_name,
                rc.source,
                rc.body
         FROM report_comments rc
         JOIN reports r ON r.id = rc.report_id
         LEFT JOIN minecraft_accounts ma ON ma.uuid = r.reporter_uuid
         LEFT JOIN discord_accounts da_rep ON da_rep.discord_id = r.reporter_discord_id
         LEFT JOIN telegram_accounts ta_rep ON ta_rep.telegram_id = r.reporter_telegram_id
         LEFT JOIN discord_accounts da ON da.user_id = COALESCE(r.reporter_user_id, ma.user_id, da_rep.user_id, ta_rep.user_id)
         WHERE rc.author_role = 'staff'
           AND rc.created_at > now() - interval '24 hours'
           AND COALESCE(r.reporter_discord_id, da.discord_id) IS NOT NULL
           AND NOT EXISTS (
               SELECT 1 FROM discord_dm_sent s
               WHERE s.dedupe_key = 'report_reply:' || rc.id::text
           )
         ORDER BY rc.id ASC
         LIMIT 25",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    for r in reply_rows {
        let subject: String = r.try_get("subject").map_err(|e| internal_error(e))?;
        let author_name: String = r.try_get("author_name").map_err(|e| internal_error(e))?;
        let source: String = r.try_get("source").map_err(|e| internal_error(e))?;
        let body: String = r.try_get("body").map_err(|e| internal_error(e))?;
        let src_label = match source.as_str() {
            "telegram" => "Telegram",
            "discord" => "Discord",
            "game" => "Игра",
            _ => "Сайт",
        };
        notifications.push(InternalDiscordDmNotification {
            dedupe_key: r.try_get("dedupe_key").map_err(|e| internal_error(e))?,
            discord_id: r.try_get("discord_id").map_err(|e| internal_error(e))?,
            kind: "report_reply".to_string(),
            title: format!("💬 Ответ по репорту «{subject}»"),
            message: format!("**{author_name}** ({src_label}):\n{body}"),
            report_id: r.try_get("report_id").map_err(|e| internal_error(e))?,
            conversation_id: None,
        });
    }

    // 6. Direct messages (website & in-game /tell) to linked Discord recipients
    let dm_rows = sqlx::query(
        "SELECT ('dm:' || m.id::text || ':' || p.user_id::text) AS dedupe_key,
                m.conversation_id::text AS conversation_id,
                da.discord_id,
                m.sender_name,
                m.source,
                m.text
         FROM chat_messages m
         JOIN chat_conversations c ON c.id = m.conversation_id
         JOIN chat_participants p ON p.conversation_id = c.id
         JOIN discord_accounts da ON da.user_id = p.user_id
         WHERE c.kind = 'dm'
           AND m.created_at > now() - interval '24 hours'
           AND m.source <> 'discord'
           AND (m.user_id IS NULL OR p.user_id <> m.user_id)
           AND NOT EXISTS (
               SELECT 1 FROM discord_dm_sent s
               WHERE s.dedupe_key = 'dm:' || m.id::text || ':' || p.user_id::text
           )
         ORDER BY m.id ASC
         LIMIT 25",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    for r in dm_rows {
        let sender_name: String = r.try_get("sender_name").map_err(|e| internal_error(e))?;
        let source: String = r.try_get("source").map_err(|e| internal_error(e))?;
        let text: String = r.try_get("text").map_err(|e| internal_error(e))?;
        let src_label = match source.as_str() {
            "game" => "Игра",
            "telegram" => "Telegram",
            _ => "Сайт",
        };
        notifications.push(InternalDiscordDmNotification {
            dedupe_key: r.try_get("dedupe_key").map_err(|e| internal_error(e))?,
            discord_id: r.try_get("discord_id").map_err(|e| internal_error(e))?,
            kind: "dm".to_string(),
            title: format!("✉️ Личное сообщение от {sender_name}"),
            message: format!("*{src_label}*\n{text}"),
            report_id: None,
            conversation_id: r.try_get("conversation_id").map_err(|e| internal_error(e))?,
        });
    }

    // Marketplace sale notifications for linked Discord sellers
    let sale_rows = sqlx::query(
        "SELECT ('market_sold:' || n.id::text) AS dedupe_key,
                da.discord_id,
                n.title,
                n.message
         FROM user_notifications n
         JOIN discord_accounts da ON da.user_id = n.user_id
         WHERE n.kind = 'market'
           AND n.created_at > now() - interval '24 hours'
           AND NOT EXISTS (
               SELECT 1 FROM discord_dm_sent s
               WHERE s.dedupe_key = 'market_sold:' || n.id::text
           )
         ORDER BY n.created_at ASC
         LIMIT 25",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    for r in sale_rows {
        let title: String = r.try_get("title").map_err(|e| internal_error(e))?;
        notifications.push(InternalDiscordDmNotification {
            dedupe_key: r.try_get("dedupe_key").map_err(|e| internal_error(e))?,
            discord_id: r.try_get("discord_id").map_err(|e| internal_error(e))?,
            kind: "market_sold".to_string(),
            title: format!("💰 {title}"),
            message: r.try_get("message").map_err(|e| internal_error(e))?,
            report_id: None,
            conversation_id: None,
        });
    }

    notifications.truncate(50);
    Ok(Json(InternalDiscordNotificationsPendingResponse {
        notifications,
    }))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalDiscordDmReplyRequest {
    pub(crate) discord_id: String,
    pub(crate) conversation_id: String,
    pub(crate) text: String,
}

/// Relays a player's reply from a Discord DM modal back into their website/in-game DM conversation.
pub(crate) async fn internal_discord_dm_reply(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(input): Json<InternalDiscordDmReplyRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    let text = valid_chat_text(&input.text).ok_or(StatusCode::BAD_REQUEST)?;
    if !is_uuid(&input.conversation_id) {
        return Err(StatusCode::NOT_FOUND);
    }
    let user_id: i64 = sqlx::query_scalar(
        "SELECT user_id FROM discord_accounts WHERE discord_id = $1 LIMIT 1",
    )
    .bind(input.discord_id.trim())
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?
    .ok_or(StatusCode::FORBIDDEN)?;

    if user_is_chat_restricted(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let Some(kind) = chat_membership(&pool, &input.conversation_id, user_id).await? else {
        return Err(StatusCode::NOT_FOUND);
    };
    if kind != "dm" {
        return Err(StatusCode::BAD_REQUEST);
    }
    let (sender_name, sender_uuid) = resolve_chat_sender(&pool, user_id).await?;

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    sqlx::query(
        "INSERT INTO chat_messages
             (sender_name, sender_uuid, user_id, text, source, broadcasted_in_game, conversation_id)
         VALUES ($1, $2, $3, $4, 'discord', false, $5::uuid)",
    )
    .bind(&sender_name)
    .bind(&sender_uuid)
    .bind(user_id)
    .bind(text)
    .bind(&input.conversation_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    sqlx::query("UPDATE chat_conversations SET updated_at = now() WHERE id = $1::uuid")
        .bind(&input.conversation_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    tx.commit().await.map_err(|e| internal_error(e))?;

    note_conversation(&pool, &input.conversation_id).await?;
    Ok(StatusCode::CREATED)
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalDiscordNotificationsAckRequest {
    pub(crate) dedupe_keys: Vec<String>,
}

pub(crate) async fn internal_discord_notifications_ack(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalDiscordNotificationsAckRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if body.dedupe_keys.len() > 100 {
        return Err(StatusCode::BAD_REQUEST);
    }
    for key in &body.dedupe_keys {
        if key.is_empty() || key.len() > 160 {
            continue;
        }
        sqlx::query(
            "INSERT INTO discord_dm_sent (dedupe_key, sent_at)
             VALUES ($1, now())
             ON CONFLICT (dedupe_key) DO NOTHING",
        )
        .bind(key)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    }
    let _ = sqlx::query("DELETE FROM discord_dm_sent WHERE sent_at < now() - interval '14 days'")
        .execute(&pool)
        .await;
    Ok(StatusCode::NO_CONTENT)
}

// --- Stage 4: Discord chat bridge, DM/group threads, admin commands & reports --

#[derive(serde::Deserialize)]
pub(crate) struct InternalDiscordChatPollQuery {
    pub(crate) limit: Option<i64>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordChatMessage {
    pub(crate) id: i64,
    pub(crate) sender_name: String,
    pub(crate) text: String,
    pub(crate) source: String,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordChatPollResponse {
    pub(crate) messages: Vec<InternalDiscordChatMessage>,
    pub(crate) max_id: i64,
}

/// Senders without a linked account are stored as "[Discord] name" or "[TG] name". Both
/// bots put their own source label in front, so the stored one must not be sent along.
pub(crate) fn relayed_sender_name(source: &str, name: String) -> String {
    let label = match source {
        "discord" => "[Discord] ",
        "telegram" => "[TG] ",
        _ => return name,
    };
    match name.strip_prefix(label).map(str::trim) {
        Some(bare) if !bare.is_empty() => bare.to_owned(),
        _ => name,
    }
}

pub(crate) async fn internal_discord_chat_poll(
    headers: HeaderMap,
    Query(query): Query<InternalDiscordChatPollQuery>,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalDiscordChatPollResponse>, StatusCode> {
    require_service_token(&headers)?;
    let limit = query.limit.unwrap_or(50).clamp(1, 100);

    let stored: Option<String> = sqlx::query_scalar(
        "SELECT value FROM discord_bot_kv WHERE key = 'chat_last_id'",
    )
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let last_id = match stored.and_then(|s| s.parse::<i64>().ok()) {
        Some(id) => id,
        None => {
            let max_id: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(id), 0) FROM chat_messages")
                .fetch_one(&pool)
                .await
                .map_err(|e| internal_error(e))?;
            sqlx::query(
                "INSERT INTO discord_bot_kv (key, value, updated_at)
                 VALUES ('chat_last_id', $1, now())
                 ON CONFLICT (key) DO NOTHING",
            )
            .bind(max_id.to_string())
            .execute(&pool)
            .await
            .map_err(|e| internal_error(e))?;
            return Ok(Json(InternalDiscordChatPollResponse {
                messages: Vec::new(),
                max_id,
            }));
        }
    };

    let rows = sqlx::query(
        // Private messages and groups never leave the website. The short delay lets a
        // message with a lower id that is still being saved appear before the cursor
        // moves past it.
        "SELECT m.id, m.sender_name, m.text, m.source
         FROM chat_messages m
         WHERE m.id > $1 AND m.conversation_id IS NULL AND m.discord_message_id IS NULL
           AND m.created_at < now() - interval '2 seconds'
         ORDER BY m.id ASC
         LIMIT $2",
    )
    .bind(last_id)
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut max_id = last_id;
    let mut messages = Vec::with_capacity(rows.len());

    for r in rows {
        let id: i64 = r.try_get("id").map_err(|e| internal_error(e))?;
        max_id = max_id.max(id);
        let sender_name: String = r.try_get("sender_name").map_err(|e| internal_error(e))?;
        let text: String = r.try_get("text").map_err(|e| internal_error(e))?;
        let source: String = r.try_get("source").map_err(|e| internal_error(e))?;
        let sender_name = relayed_sender_name(&source, sender_name);
        messages.push(InternalDiscordChatMessage { id, sender_name, text, source });
    }

    Ok(Json(InternalDiscordChatPollResponse { messages, max_id }))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalDiscordChatAckRequest {
    pub(crate) last_id: i64,
}

pub(crate) async fn internal_discord_chat_ack(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalDiscordChatAckRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if body.last_id < 0 {
        return Err(StatusCode::BAD_REQUEST);
    }
    sqlx::query(
        "INSERT INTO discord_bot_kv (key, value, updated_at)
         VALUES ('chat_last_id', $1, now())
         ON CONFLICT (key) DO UPDATE SET
             value = GREATEST(
                 CASE WHEN discord_bot_kv.value ~ '^[0-9]+$' THEN discord_bot_kv.value::bigint ELSE 0 END,
                 EXCLUDED.value::bigint
             )::text,
             updated_at = now()",
    )
    .bind(body.last_id.to_string())
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalDiscordChatSendRequest {
    pub(crate) discord_id: String,
    pub(crate) discord_username: String,
    pub(crate) discord_message_id: String,
    pub(crate) text: String,
    pub(crate) thread_id: Option<String>,
}

pub(crate) async fn internal_discord_chat_send(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalDiscordChatSendRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    live::note("chat", Audience::Everyone);
    // Private conversations are website-only, so a reply to an old relayed one is refused.
    if body.thread_id.is_some() {
        return Err(StatusCode::GONE);
    }
    let Some(clean_text) = valid_chat_text(&body.text) else {
        return Err(StatusCode::BAD_REQUEST);
    };
    if body.discord_id.is_empty()
        || !body.discord_id.bytes().all(|b| b.is_ascii_digit())
        || body.discord_message_id.is_empty()
        || !body.discord_message_id.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(StatusCode::BAD_REQUEST);
    }

    let linked = sqlx::query(
        "SELECT d.user_id,
                u.login_displayed,
                (SELECT ma.username FROM minecraft_accounts ma WHERE ma.user_id = d.user_id ORDER BY ma.linked_at ASC LIMIT 1) AS mc_name,
                (SELECT ma.uuid FROM minecraft_accounts ma WHERE ma.user_id = d.user_id ORDER BY ma.linked_at ASC LIMIT 1) AS mc_uuid
         FROM discord_accounts d
         JOIN users u ON u.id = d.user_id
         WHERE d.discord_id = $1",
    )
    .bind(&body.discord_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let (user_id, sender_name, sender_uuid) = match linked {
        Some(r) => {
            let uid: i64 = r.try_get("user_id").map_err(|e| internal_error(e))?;
            let login: String = r.try_get("login_displayed").map_err(|e| internal_error(e))?;
            let mc_name: Option<String> = r.try_get("mc_name").map_err(|e| internal_error(e))?;
            let mc_uuid: Option<String> = r.try_get("mc_uuid").map_err(|e| internal_error(e))?;
            (Some(uid), mc_name.unwrap_or(login), mc_uuid)
        }
        None => {
            let fallback: String = format!("[Discord] {}", body.discord_username.trim())
                .chars()
                .take(32)
                .collect();
            (None, fallback, None)
        }
    };

    bridge_sender_may_write(&pool, user_id).await?;

    sqlx::query(
        "INSERT INTO chat_messages
             (sender_name, sender_uuid, user_id, text, source, broadcasted_in_game, conversation_id, discord_message_id)
         VALUES ($1, $2, $3, $4, 'discord', FALSE, NULL, $5)",
    )
    .bind(&sender_name)
    .bind(sender_uuid.as_deref())
    .bind(user_id)
    .bind(clean_text)
    .bind(body.discord_message_id.trim())
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    Ok(StatusCode::CREATED)
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalDiscordConsoleRequest {
    pub(crate) command: String,
    pub(crate) actor: String,
}

pub(crate) async fn internal_discord_admin_console(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalDiscordConsoleRequest>,
) -> Result<Json<AdminCommandOutputResponse>, StatusCode> {
    require_service_token(&headers)?;
    let cmd = body.command.trim();
    if cmd.is_empty() || cmd.chars().count() > 256 || cmd.contains('\n') || cmd.contains('\r') {
        return Err(StatusCode::BAD_REQUEST);
    }
    let output = run_server_command_and_wait(cmd.to_string()).await?;
    let detail = format!("actor={} cmd={}", body.actor.trim(), cmd);
    let _ = audit(&pool, "discord_console_command", None, Some(&detail), Some("discord")).await;
    Ok(Json(AdminCommandOutputResponse { output }))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalDiscordBroadcastRequest {
    pub(crate) message: String,
    pub(crate) actor: String,
}

pub(crate) async fn internal_discord_admin_broadcast(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalDiscordBroadcastRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    let message = body.message.trim();
    if message.is_empty() || message.chars().count() > 300 || message.contains('\n') || message.contains('\r') {
        return Err(StatusCode::BAD_REQUEST);
    }
    let payload = serde_json::json!([
        { "text": "[Объявление] ", "color": "aqua", "bold": true },
        { "text": message, "color": "white" }
    ]);
    let _ = queue_server_command(format!("tellraw @a {payload}")).await?;
    let detail = format!("actor={} msg={}", body.actor.trim(), message);
    let _ = audit(&pool, "discord_broadcast", None, Some(&detail), Some("discord")).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalDiscordWhitelistRequest {
    pub(crate) action: String,
    pub(crate) username: Option<String>,
    pub(crate) actor: String,
}

pub(crate) async fn internal_discord_admin_whitelist(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalDiscordWhitelistRequest>,
) -> Result<Json<AdminCommandOutputResponse>, StatusCode> {
    require_service_token(&headers)?;
    let action = body.action.trim();
    let command = match action {
        "add" | "remove" => {
            let username = body.username.as_deref().map(str::trim).unwrap_or("");
            if !is_minecraft_username(username) {
                return Err(StatusCode::BAD_REQUEST);
            }
            format!("whitelist {action} {username}")
        }
        "list" => "whitelist list".to_string(),
        "reload" => "whitelist reload".to_string(),
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    let output = run_server_command_and_wait(command.clone()).await?;
    let detail = format!("actor={} cmd={}", body.actor.trim(), command);
    let _ = audit(&pool, "discord_whitelist", None, Some(&detail), Some("discord")).await;
    Ok(Json(AdminCommandOutputResponse { output }))
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordReportItem {
    pub(crate) id: String,
    pub(crate) kind: String,
    pub(crate) subject: String,
    pub(crate) body: String,
    pub(crate) reporter: String,
    pub(crate) target_username: Option<String>,
    pub(crate) source: String,
    pub(crate) status: String,
    pub(crate) status_note: Option<String>,
    pub(crate) created_at: String,
    pub(crate) latest_comment_id: i64,
    pub(crate) comments: Vec<ReportCommentView>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordReportCardUpdate {
    pub(crate) report_id: String,
    pub(crate) channel_id: String,
    pub(crate) message_id: String,
    pub(crate) kind: String,
    pub(crate) subject: String,
    pub(crate) body: String,
    pub(crate) reporter: String,
    pub(crate) target_username: Option<String>,
    pub(crate) source: String,
    pub(crate) status: String,
    pub(crate) status_note: Option<String>,
    pub(crate) latest_comment_id: i64,
    pub(crate) comments: Vec<ReportCommentView>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordReportsPendingResponse {
    pub(crate) reports: Vec<InternalDiscordReportItem>,
    pub(crate) updates: Vec<InternalDiscordReportCardUpdate>,
}

pub(crate) async fn internal_discord_reports_pending(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalDiscordReportsPendingResponse>, StatusCode> {
    require_service_token(&headers)?;
    let rows = sqlx::query(
        "SELECT r.id::text AS id,
                r.kind,
                r.subject,
                r.body,
                COALESCE(r.reporter_username, u.login_displayed, 'Игрок') AS reporter,
                r.target_username,
                r.source,
                r.status,
                r.status_note,
                r.created_at::text AS created_at,
                COALESCE((SELECT MAX(rc.id) FROM report_comments rc WHERE rc.report_id = r.id), 0) AS latest_comment_id
         FROM reports r
         LEFT JOIN users u ON u.id = r.reporter_user_id
         WHERE r.created_at > now() - interval '7 days'
           AND NOT EXISTS (
               SELECT 1 FROM discord_report_cards c WHERE c.report_id = r.id
           )
         ORDER BY r.created_at ASC
         LIMIT 25",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let new_ids: Vec<String> = rows
        .iter()
        .filter_map(|r| r.try_get::<String, _>("id").ok())
        .collect();
    let mut new_comments_map = load_report_comments_map(&pool, &new_ids).await?;

    let mut reports = Vec::with_capacity(rows.len());
    for r in rows {
        let id: String = r.try_get("id").map_err(|e| internal_error(e))?;
        let mut comments = new_comments_map.remove(&id).unwrap_or_default();
        if comments.len() > 5 {
            comments = comments.split_off(comments.len() - 5);
        }
        reports.push(InternalDiscordReportItem {
            id,
            kind: r.try_get("kind").map_err(|e| internal_error(e))?,
            subject: r.try_get("subject").map_err(|e| internal_error(e))?,
            body: r.try_get("body").map_err(|e| internal_error(e))?,
            reporter: r.try_get("reporter").map_err(|e| internal_error(e))?,
            target_username: r.try_get("target_username").map_err(|e| internal_error(e))?,
            source: r.try_get("source").map_err(|e| internal_error(e))?,
            status: r.try_get("status").map_err(|e| internal_error(e))?,
            status_note: r.try_get("status_note").map_err(|e| internal_error(e))?,
            created_at: r.try_get("created_at").map_err(|e| internal_error(e))?,
            latest_comment_id: r.try_get("latest_comment_id").map_err(|e| internal_error(e))?,
            comments,
        });
    }

    let update_rows = sqlx::query(
        "SELECT r.id::text AS report_id,
                c.channel_id,
                c.message_id,
                r.kind,
                r.subject,
                r.body,
                COALESCE(r.reporter_username, u.login_displayed, 'Игрок') AS reporter,
                r.target_username,
                r.source,
                r.status,
                r.status_note,
                COALESCE((SELECT MAX(rc.id) FROM report_comments rc WHERE rc.report_id = r.id), 0) AS latest_comment_id
         FROM discord_report_cards c
         JOIN reports r ON r.id = c.report_id
         LEFT JOIN users u ON u.id = r.reporter_user_id
         WHERE r.status <> c.last_synced_status
            OR COALESCE(r.status_note, '') <> COALESCE(c.last_synced_note, '')
            OR COALESCE((SELECT MAX(rc.id) FROM report_comments rc WHERE rc.report_id = r.id), 0) > c.last_synced_comment_id
         ORDER BY r.updated_at ASC
         LIMIT 25",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let update_ids: Vec<String> = update_rows
        .iter()
        .filter_map(|r| r.try_get::<String, _>("report_id").ok())
        .collect();
    let mut comments_map = load_report_comments_map(&pool, &update_ids).await?;

    let mut updates = Vec::with_capacity(update_rows.len());
    for r in update_rows {
        let report_id: String = r.try_get("report_id").map_err(|e| internal_error(e))?;
        let mut comments = comments_map.remove(&report_id).unwrap_or_default();
        if comments.len() > 5 {
            comments = comments.split_off(comments.len() - 5);
        }
        updates.push(InternalDiscordReportCardUpdate {
            report_id,
            channel_id: r.try_get("channel_id").map_err(|e| internal_error(e))?,
            message_id: r.try_get("message_id").map_err(|e| internal_error(e))?,
            kind: r.try_get("kind").map_err(|e| internal_error(e))?,
            subject: r.try_get("subject").map_err(|e| internal_error(e))?,
            body: r.try_get("body").map_err(|e| internal_error(e))?,
            reporter: r.try_get("reporter").map_err(|e| internal_error(e))?,
            target_username: r.try_get("target_username").map_err(|e| internal_error(e))?,
            source: r.try_get("source").map_err(|e| internal_error(e))?,
            status: r.try_get("status").map_err(|e| internal_error(e))?,
            status_note: r.try_get("status_note").map_err(|e| internal_error(e))?,
            latest_comment_id: r.try_get("latest_comment_id").map_err(|e| internal_error(e))?,
            comments,
        });
    }

    Ok(Json(InternalDiscordReportsPendingResponse { reports, updates }))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalDiscordReportAckRequest {
    pub(crate) report_id: String,
    pub(crate) channel_id: String,
    pub(crate) message_id: String,
    #[serde(default)]
    pub(crate) status: Option<String>,
    #[serde(default)]
    pub(crate) status_note: Option<String>,
    #[serde(default)]
    pub(crate) last_comment_id: Option<i64>,
}

pub(crate) async fn internal_discord_reports_ack(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalDiscordReportAckRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.report_id)
        || !body.channel_id.bytes().all(|b| b.is_ascii_digit())
        || !body.message_id.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let synced_status = body
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| matches!(*s, "open" | "reviewed" | "resolved" | "dismissed"))
        .unwrap_or("open");
    sqlx::query(
        "INSERT INTO discord_report_cards
             (report_id, channel_id, message_id, last_synced_status, last_synced_note, last_synced_comment_id, created_at)
         VALUES ($1::uuid, $2, $3, $4, $5, COALESCE($6, 0), now())
         ON CONFLICT (report_id) DO UPDATE SET
             channel_id = EXCLUDED.channel_id,
             message_id = EXCLUDED.message_id,
             last_synced_status = EXCLUDED.last_synced_status,
             last_synced_note = EXCLUDED.last_synced_note,
             last_synced_comment_id = GREATEST(discord_report_cards.last_synced_comment_id, COALESCE($6, 0))",
    )
    .bind(body.report_id.trim())
    .bind(body.channel_id.trim())
    .bind(body.message_id.trim())
    .bind(synced_status)
    .bind(body.status_note.as_deref())
    .bind(body.last_comment_id)
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalDiscordReportStatusRequest {
    pub(crate) report_id: String,
    pub(crate) status: String,
    pub(crate) actor: String,
    #[serde(default)]
    pub(crate) source: Option<String>,
    #[serde(default)]
    pub(crate) note: Option<String>,
}

pub(crate) async fn internal_discord_reports_status(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalDiscordReportStatusRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    let status = body.status.trim();
    if !is_uuid(&body.report_id) || !matches!(status, "reviewed" | "resolved" | "dismissed") {
        return Err(StatusCode::BAD_REQUEST);
    }
    let source = body
        .source
        .as_deref()
        .map(str::trim)
        .unwrap_or("discord");
    let source_label = match source {
        "telegram" => "Telegram",
        "game" => "игре",
        "web" => "сайте",
        _ => "Discord",
    };
    let actor = body.actor.trim();
    let explicit_note = body
        .note
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty());
    let note = match explicit_note {
        Some(n) => {
            if n.chars().count() > REPORT_NOTE_MAX {
                return Err(StatusCode::BAD_REQUEST);
            }
            n.to_owned()
        }
        None => format!("Обновлено в {source_label} ({actor})"),
    };
    apply_report_status_update(&pool, body.report_id.trim(), status, Some(&note)).await?;
    let detail = format!("report={} status={} actor={actor}", body.report_id.trim(), status);
    let _ = audit(&pool, "report_status", None, Some(&detail), Some(source)).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalDiscordReportCreateRequest {
    pub(crate) discord_id: String,
    pub(crate) discord_username: String,
    pub(crate) kind: String,
    pub(crate) subject: String,
    pub(crate) body: String,
    #[serde(default)]
    pub(crate) target_username: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalReportCreatedResponse {
    pub(crate) id: String,
    pub(crate) status: String,
}

pub(crate) async fn internal_discord_reports_create(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(input): Json<InternalDiscordReportCreateRequest>,
) -> Result<(StatusCode, Json<InternalReportCreatedResponse>), StatusCode> {
    require_service_token(&headers)?;
    let discord_id = input.discord_id.trim();
    if discord_id.is_empty() || !discord_id.bytes().all(|b| b.is_ascii_digit()) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let report = normalize_report(
        &input.kind,
        &input.subject,
        &input.body,
        input.target_username.as_deref(),
    )?;

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(format!("discord_report:{discord_id}"))
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    let linked_user_id: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM discord_accounts WHERE discord_id = $1",
    )
    .bind(discord_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let on_cooldown: bool = sqlx::query_scalar(
        "SELECT EXISTS(
             SELECT 1 FROM reports
             WHERE (reporter_discord_id = $1 OR ($2::bigint IS NOT NULL AND reporter_user_id = $2))
               AND created_at > now() - make_interval(secs => $3)
         )",
    )
    .bind(discord_id)
    .bind(linked_user_id)
    .bind(REPORT_COOLDOWN_SECONDS)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    if on_cooldown {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    let linked_mc = if let Some(uid) = linked_user_id {
        sqlx::query(
            "SELECT uuid, username FROM minecraft_accounts WHERE user_id = $1 ORDER BY linked_at LIMIT 1",
        )
        .bind(uid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?
    } else {
        None
    };

    let mc_uuid = linked_mc.as_ref().map(|r| r.get::<String, _>("uuid"));
    let reporter_name = linked_mc
        .as_ref()
        .map(|r| r.get::<String, _>("username"))
        .unwrap_or_else(|| input.discord_username.trim().to_owned());

    let row = sqlx::query(
        "INSERT INTO reports
             (kind, subject, body, source, reporter_user_id, reporter_uuid, reporter_username, reporter_discord_id, target_username)
         VALUES ($1, $2, $3, 'discord', $4, $5, $6, $7, $8)
         RETURNING id::text AS id, status",
    )
    .bind(&report.kind)
    .bind(&report.subject)
    .bind(&report.body)
    .bind(linked_user_id)
    .bind(mc_uuid)
    .bind(&reporter_name)
    .bind(discord_id)
    .bind(report.target_username.as_deref())
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    tx.commit().await.map_err(|e| internal_error(e))?;
    let _ = audit(&pool, "report_submitted", linked_user_id, Some(&report.kind), Some("discord")).await;
    Ok((
        StatusCode::CREATED,
        Json(InternalReportCreatedResponse {
            id: row.get("id"),
            status: row.get("status"),
        }),
    ))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalDiscordReportsMineQuery {
    pub(crate) discord_id: String,
}

pub(crate) async fn internal_discord_reports_mine(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Query(query): Query<InternalDiscordReportsMineQuery>,
) -> Result<Json<Vec<ReportView>>, StatusCode> {
    require_service_token(&headers)?;
    let discord_id = query.discord_id.trim();
    if discord_id.is_empty() || !discord_id.bytes().all(|b| b.is_ascii_digit()) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let linked_uid: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM discord_accounts WHERE discord_id = $1",
    )
    .bind(discord_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let rows = sqlx::query(
        "SELECT id::text AS id, kind, subject, body, status, status_note, target_username,
                source, created_at::text AS created_at, updated_at::text AS updated_at
         FROM reports
         WHERE reporter_discord_id = $1
            OR ($2::bigint IS NOT NULL AND (
                reporter_user_id = $2
                OR reporter_uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $2)
                OR reporter_telegram_id IN (SELECT telegram_id FROM telegram_accounts WHERE user_id = $2)
            ))
         ORDER BY created_at DESC
         LIMIT 10",
    )
    .bind(discord_id)
    .bind(linked_uid)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let ids: Vec<String> = rows.iter().map(|r| r.get::<String, _>("id")).collect();
    let mut comments_map = load_report_comments_map(&pool, &ids).await?;
    let mut views = Vec::with_capacity(rows.len());
    for row in &rows {
        let mut view = report_view_from_row(row);
        view.comments = comments_map.remove(&view.id).unwrap_or_default();
        views.push(view);
    }
    Ok(Json(views))
}
