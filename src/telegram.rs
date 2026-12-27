//! Telegram: account linking and the internal API of the bot.

use crate::*;

pub(crate) fn telegram_bot_username() -> Option<String> {
    std::env::var("TELEGRAM_BOT_USERNAME")
        .ok()
        .map(|s| s.trim().trim_start_matches('@').to_owned())
        .filter(|s| !s.is_empty())
}

#[derive(serde::Serialize)]
pub(crate) struct TelegramAccountView {
    pub(crate) telegram_id: i64,
    pub(crate) telegram_username: String,
    pub(crate) linked_at: String,
}

#[derive(serde::Serialize)]
pub(crate) struct TelegramLinkResponse {
    pub(crate) bot_username: Option<String>,
    pub(crate) account: Option<TelegramAccountView>,
}

pub(crate) async fn get_telegram_link(
    SessionUser { user_id }: SessionUser,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<TelegramLinkResponse>, StatusCode> {
    let bot_username = telegram_bot_username();
    let row = sqlx::query(
        "SELECT telegram_id, telegram_username, linked_at::text AS linked_at
         FROM telegram_accounts
         WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let account = match row {
        Some(r) => Some(TelegramAccountView {
            telegram_id: r.try_get("telegram_id").map_err(|e| internal_error(e))?,
            telegram_username: r
                .try_get("telegram_username")
                .map_err(|e| internal_error(e))?,
            linked_at: r.try_get("linked_at").map_err(|e| internal_error(e))?,
        }),
        None => None,
    };

    Ok(Json(TelegramLinkResponse {
        bot_username,
        account,
    }))
}

#[derive(serde::Serialize)]
pub(crate) struct TelegramLinkStartResponse {
    pub(crate) code: String,
    pub(crate) expires_in: i64,
    pub(crate) deep_link: Option<String>,
}

pub(crate) async fn start_telegram_link(
    SessionUser { user_id }: SessionUser,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<TelegramLinkStartResponse>, StatusCode> {
    let code = new_link_code()?;
    let code_hash = hash_token(&code);
    let expires_in: i64 = 300;

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    sqlx::query("DELETE FROM telegram_link_codes WHERE user_id = $1 AND used_at IS NULL")
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    sqlx::query(
        "INSERT INTO telegram_link_codes (code_hash, user_id, expires_at)
         VALUES ($1, $2, now() + make_interval(secs => $3))",
    )
    .bind(&code_hash)
    .bind(user_id)
    .bind(expires_in as f64)
    .execute(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    tx.commit().await.map_err(|e| internal_error(e))?;

    let deep_link = telegram_bot_username()
        .map(|u| format!("https://t.me/{u}?start={code}"));

    Ok(Json(TelegramLinkStartResponse {
        code,
        expires_in,
        deep_link,
    }))
}

pub(crate) async fn unlink_telegram(
    SessionUser { user_id }: SessionUser,
    State(pool): State<sqlx::PgPool>,
) -> Result<StatusCode, StatusCode> {
    // Unlinking would turn a muted player into an anonymous, unmuted sender.
    bridge_sender_may_write(&pool, Some(user_id)).await?;
    sqlx::query("DELETE FROM telegram_accounts WHERE user_id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    let _ = audit(&pool, "telegram_unlink", Some(user_id), None, None).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalTelegramClaimRequest {
    pub(crate) code: String,
    pub(crate) telegram_id: i64,
    pub(crate) telegram_username: String,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalTelegramClaimResponse {
    pub(crate) login: String,
}

pub(crate) async fn internal_telegram_link_claim(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalTelegramClaimRequest>,
) -> Result<Json<InternalTelegramClaimResponse>, StatusCode> {
    require_service_token(&headers)?;
    let normalized = body.code.trim().to_ascii_uppercase();
    if normalized.is_empty() || normalized.len() > 16 || body.telegram_id <= 0 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let code_hash = hash_token(&normalized);
    let display_name: String = body
        .telegram_username
        .trim()
        .chars()
        .take(64)
        .collect();

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let row = sqlx::query(
        "SELECT user_id FROM telegram_link_codes
         WHERE code_hash = $1 AND used_at IS NULL AND expires_at > now()
         FOR UPDATE",
    )
    .bind(&code_hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let Some(row) = row else {
        return Err(StatusCode::NOT_FOUND);
    };
    let user_id: i64 = row.try_get("user_id").map_err(|e| internal_error(e))?;

    let existing_owner: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM telegram_accounts WHERE telegram_id = $1",
    )
    .bind(body.telegram_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    if let Some(owner_id) = existing_owner {
        if owner_id != user_id {
            return Err(StatusCode::CONFLICT);
        }
    }

    let upsert = sqlx::query(
        "INSERT INTO telegram_accounts (user_id, telegram_id, telegram_username, linked_at)
         VALUES ($1, $2, $3, now())
         ON CONFLICT (user_id) DO UPDATE
             SET telegram_id = EXCLUDED.telegram_id,
                 telegram_username = EXCLUDED.telegram_username,
                 linked_at = now()",
    )
    .bind(user_id)
    .bind(body.telegram_id)
    .bind(&display_name)
    .execute(&mut *tx)
    .await;

    if let Err(err) = upsert {
        if err.as_database_error().is_some_and(|db| db.is_unique_violation()) {
            return Err(StatusCode::CONFLICT);
        }
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }

    sqlx::query("UPDATE telegram_link_codes SET used_at = now() WHERE code_hash = $1")
        .bind(&code_hash)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    let login: String = sqlx::query_scalar("SELECT login_displayed FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    tx.commit().await.map_err(|e| internal_error(e))?;

    let detail = format!("telegram_id={}", body.telegram_id);
    let _ = audit(&pool, "telegram_link", Some(user_id), Some(&detail), Some("telegram")).await;

    Ok(Json(InternalTelegramClaimResponse { login }))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalTelegramStatsQuery {
    pub(crate) telegram_id: Option<i64>,
    pub(crate) username: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalTelegramStatsAccount {
    pub(crate) username: String,
    pub(crate) coins: i64,
    pub(crate) clan_tag: Option<String>,
    pub(crate) clan_name: Option<String>,
    pub(crate) play_seconds: i64,
    pub(crate) logins: i64,
    pub(crate) first_seen_at: Option<String>,
    pub(crate) last_seen_at: Option<String>,
    pub(crate) blocks_placed: i64,
    pub(crate) blocks_broken: i64,
    pub(crate) ores_mined: i64,
    pub(crate) logs_chopped: i64,
    pub(crate) mobs_killed: i64,
    pub(crate) deaths: i64,
    pub(crate) damage_dealt: i64,
    pub(crate) damage_taken: i64,
    pub(crate) raids_won: i64,
    pub(crate) distance_cm: i64,
    pub(crate) jumps: i64,
    pub(crate) times_slept: i64,
    pub(crate) items_crafted: i64,
    pub(crate) items_smelted: i64,
    pub(crate) items_enchanted: i64,
    pub(crate) items_picked_up: i64,
    pub(crate) tools_broken: i64,
    pub(crate) villager_trades: i64,
    pub(crate) fish_caught: i64,
    pub(crate) crops_harvested: i64,
    pub(crate) animals_bred: i64,
    pub(crate) food_eaten: i64,
    pub(crate) advancements: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalTelegramStatsResponse {
    pub(crate) linked: bool,
    pub(crate) bank_coins: Option<i64>,
    pub(crate) accounts: Vec<InternalTelegramStatsAccount>,
}

pub(crate) fn telegram_stats_from_row(r: &sqlx::postgres::PgRow) -> Result<InternalTelegramStatsAccount, StatusCode> {
    let e = |_| StatusCode::INTERNAL_SERVER_ERROR;
    Ok(InternalTelegramStatsAccount {
        username: r.try_get("username").map_err(e)?,
        coins: r.try_get("coins").map_err(e)?,
        clan_tag: r.try_get("clan_tag").map_err(e)?,
        clan_name: r.try_get("clan_name").map_err(e)?,
        play_seconds: r.try_get("play_seconds").map_err(e)?,
        logins: r.try_get("logins").map_err(e)?,
        first_seen_at: r.try_get("first_seen_at").map_err(e)?,
        last_seen_at: r.try_get("last_seen_at").map_err(e)?,
        blocks_placed: r.try_get("blocks_placed").map_err(e)?,
        blocks_broken: r.try_get("blocks_broken").map_err(e)?,
        ores_mined: r.try_get("ores_mined").map_err(e)?,
        logs_chopped: r.try_get("logs_chopped").map_err(e)?,
        mobs_killed: r.try_get("mobs_killed").map_err(e)?,
        deaths: r.try_get("deaths").map_err(e)?,
        damage_dealt: r.try_get("damage_dealt").map_err(e)?,
        damage_taken: r.try_get("damage_taken").map_err(e)?,
        raids_won: r.try_get("raids_won").map_err(e)?,
        distance_cm: r.try_get("distance_cm").map_err(e)?,
        jumps: r.try_get("jumps").map_err(e)?,
        times_slept: r.try_get("times_slept").map_err(e)?,
        items_crafted: r.try_get("items_crafted").map_err(e)?,
        items_smelted: r.try_get("items_smelted").map_err(e)?,
        items_enchanted: r.try_get("items_enchanted").map_err(e)?,
        items_picked_up: r.try_get("items_picked_up").map_err(e)?,
        tools_broken: r.try_get("tools_broken").map_err(e)?,
        villager_trades: r.try_get("villager_trades").map_err(e)?,
        fish_caught: r.try_get("fish_caught").map_err(e)?,
        crops_harvested: r.try_get("crops_harvested").map_err(e)?,
        animals_bred: r.try_get("animals_bred").map_err(e)?,
        food_eaten: r.try_get("food_eaten").map_err(e)?,
        advancements: r.try_get("advancements").map_err(e)?,
    })
}

pub(crate) async fn internal_telegram_stats(
    headers: HeaderMap,
    Query(query): Query<InternalTelegramStatsQuery>,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalTelegramStatsResponse>, StatusCode> {
    require_service_token(&headers)?;

    let username = query
        .username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(name) = username {
        let rows = sqlx::query(
            "SELECT ps.username,
                    COALESCE(ps.coins, 0) AS coins,
                    c.tag AS clan_tag,
                    c.name AS clan_name,
                    ps.play_seconds, ps.logins,
                    ps.first_seen_at::text AS first_seen_at,
                    ps.last_seen_at::text AS last_seen_at,
                    ps.blocks_placed, ps.blocks_broken, ps.ores_mined, ps.logs_chopped,
                    ps.mobs_killed, ps.deaths, ps.damage_dealt, ps.damage_taken, ps.raids_won,
                    ps.distance_cm, ps.jumps, ps.times_slept,
                    ps.items_crafted, ps.items_smelted, ps.items_enchanted,
                    ps.items_picked_up, ps.tools_broken, ps.villager_trades,
                    ps.fish_caught, ps.crops_harvested, ps.animals_bred, ps.food_eaten,
                    ps.advancements,
                    u.bank_coins AS bank_coins
             FROM player_stats ps
             LEFT JOIN clan_members cm ON cm.uuid = ps.uuid
             LEFT JOIN clans c ON c.id = cm.clan_id
             LEFT JOIN minecraft_accounts ma ON ma.uuid = ps.uuid
             LEFT JOIN users u ON u.id = ma.user_id
             WHERE LOWER(ps.username) = LOWER($1)
             ORDER BY ps.last_seen_at DESC
             LIMIT 3",
        )
        .bind(name)
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?;

        let bank_coins: Option<i64> = rows
            .first()
            .and_then(|r| r.try_get::<Option<i64>, _>("bank_coins").ok().flatten());
        let mut accounts = Vec::with_capacity(rows.len());
        for r in &rows {
            accounts.push(telegram_stats_from_row(r)?);
        }
        return Ok(Json(InternalTelegramStatsResponse {
            linked: !accounts.is_empty(),
            bank_coins,
            accounts,
        }));
    }

    let Some(tg_id) = query.telegram_id else {
        return Err(StatusCode::BAD_REQUEST);
    };

    let user_id: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM telegram_accounts WHERE telegram_id = $1",
    )
    .bind(tg_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let Some(user_id) = user_id else {
        return Ok(Json(InternalTelegramStatsResponse {
            linked: false,
            bank_coins: None,
            accounts: Vec::new(),
        }));
    };

    let bank_coins: i64 = sqlx::query_scalar("SELECT bank_coins FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?
        .unwrap_or(0);

    let rows = sqlx::query(
        "SELECT ma.username,
                COALESCE(ps.coins, 0) AS coins,
                c.tag AS clan_tag,
                c.name AS clan_name,
                COALESCE(ps.play_seconds, 0) AS play_seconds,
                COALESCE(ps.logins, 0) AS logins,
                ps.first_seen_at::text AS first_seen_at,
                ps.last_seen_at::text AS last_seen_at,
                COALESCE(ps.blocks_placed, 0) AS blocks_placed,
                COALESCE(ps.blocks_broken, 0) AS blocks_broken,
                COALESCE(ps.ores_mined, 0) AS ores_mined,
                COALESCE(ps.logs_chopped, 0) AS logs_chopped,
                COALESCE(ps.mobs_killed, 0) AS mobs_killed,
                COALESCE(ps.deaths, 0) AS deaths,
                COALESCE(ps.damage_dealt, 0) AS damage_dealt,
                COALESCE(ps.damage_taken, 0) AS damage_taken,
                COALESCE(ps.raids_won, 0) AS raids_won,
                COALESCE(ps.distance_cm, 0) AS distance_cm,
                COALESCE(ps.jumps, 0) AS jumps,
                COALESCE(ps.times_slept, 0) AS times_slept,
                COALESCE(ps.items_crafted, 0) AS items_crafted,
                COALESCE(ps.items_smelted, 0) AS items_smelted,
                COALESCE(ps.items_enchanted, 0) AS items_enchanted,
                COALESCE(ps.items_picked_up, 0) AS items_picked_up,
                COALESCE(ps.tools_broken, 0) AS tools_broken,
                COALESCE(ps.villager_trades, 0) AS villager_trades,
                COALESCE(ps.fish_caught, 0) AS fish_caught,
                COALESCE(ps.crops_harvested, 0) AS crops_harvested,
                COALESCE(ps.animals_bred, 0) AS animals_bred,
                COALESCE(ps.food_eaten, 0) AS food_eaten,
                COALESCE(ps.advancements, 0) AS advancements
         FROM minecraft_accounts ma
         LEFT JOIN player_stats ps ON ps.uuid = ma.uuid
         LEFT JOIN clan_members cm ON cm.uuid = ma.uuid
         LEFT JOIN clans c ON c.id = cm.clan_id
         WHERE ma.user_id = $1
         ORDER BY ma.linked_at ASC",
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut accounts = Vec::with_capacity(rows.len());
    for r in &rows {
        accounts.push(telegram_stats_from_row(r)?);
    }

    Ok(Json(InternalTelegramStatsResponse {
        linked: true,
        bank_coins: Some(bank_coins),
        accounts,
    }))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalTelegramIdQuery {
    pub(crate) telegram_id: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalTelegramWalletAccount {
    pub(crate) username: String,
    pub(crate) coins: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalTelegramPrivateBlock {
    pub(crate) owner: String,
    pub(crate) block_index: i32,
    pub(crate) placed: bool,
    pub(crate) world: String,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) z: i32,
    pub(crate) radius: i32,
    pub(crate) fuel_seconds: i64,
    pub(crate) fuel_tier: i32,
    pub(crate) members: Vec<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalTelegramWalletResponse {
    pub(crate) linked: bool,
    pub(crate) bank_coins: i64,
    pub(crate) accounts: Vec<InternalTelegramWalletAccount>,
    pub(crate) privates: Vec<InternalTelegramPrivateBlock>,
}

pub(crate) async fn internal_telegram_wallet(
    headers: HeaderMap,
    Query(query): Query<InternalTelegramIdQuery>,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalTelegramWalletResponse>, StatusCode> {
    require_service_token(&headers)?;
    let user_id: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM telegram_accounts WHERE telegram_id = $1",
    )
    .bind(query.telegram_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let Some(user_id) = user_id else {
        return Ok(Json(InternalTelegramWalletResponse {
            linked: false,
            bank_coins: 0,
            accounts: Vec::new(),
            privates: Vec::new(),
        }));
    };

    let bank_coins: i64 = sqlx::query_scalar("SELECT bank_coins FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?
        .unwrap_or(0);

    let acc_rows = sqlx::query(
        "SELECT ma.uuid, ma.username, COALESCE(ps.coins, 0) AS coins
         FROM minecraft_accounts ma
         LEFT JOIN player_stats ps ON ps.uuid = ma.uuid
         WHERE ma.user_id = $1
         ORDER BY ma.linked_at ASC",
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut accounts = Vec::with_capacity(acc_rows.len());
    let mut uuids = Vec::with_capacity(acc_rows.len());
    for r in &acc_rows {
        uuids.push(r.try_get::<String, _>("uuid").map_err(|e| internal_error(e))?);
        accounts.push(InternalTelegramWalletAccount {
            username: r.try_get("username").map_err(|e| internal_error(e))?,
            coins: r.try_get("coins").map_err(|e| internal_error(e))?,
        });
    }

    let mut privates = Vec::new();
    if !uuids.is_empty() {
        let pb_rows = sqlx::query(
            "SELECT COALESCE(ps.username, ma.username, pb.uuid) AS owner,
                    pb.block_index, pb.placed, pb.world, pb.x, pb.y, pb.z,
                    pb.radius, pb.fuel_seconds, pb.fuel_tier, pb.members
             FROM private_blocks pb
             LEFT JOIN minecraft_accounts ma ON ma.uuid = pb.uuid
             LEFT JOIN player_stats ps ON ps.uuid = pb.uuid
             WHERE pb.uuid = ANY($1::text[])
             ORDER BY pb.uuid, pb.block_index ASC",
        )
        .bind(&uuids)
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?;

        let mut all_member_uuids = Vec::new();
        let mut parsed_members: Vec<Vec<String>> = Vec::with_capacity(pb_rows.len());
        for r in &pb_rows {
            let val: serde_json::Value = r.try_get("members").map_err(|e| internal_error(e))?;
            let list: Vec<String> = val
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            for m in &list {
                all_member_uuids.push(m.clone());
            }
            parsed_members.push(list);
        }

        let mut names_map = std::collections::HashMap::<String, String>::new();
        if !all_member_uuids.is_empty() {
            let name_rows = sqlx::query(
                "SELECT uuid, username FROM player_stats WHERE uuid = ANY($1::text[])",
            )
            .bind(&all_member_uuids)
            .fetch_all(&pool)
            .await
            .map_err(|e| internal_error(e))?;
            for nr in name_rows {
                let u: String = nr.try_get("uuid").map_err(|e| internal_error(e))?;
                let n: String = nr.try_get("username").map_err(|e| internal_error(e))?;
                names_map.insert(u.to_lowercase(), n);
            }
        }

        for (r, raw_members) in pb_rows.iter().zip(parsed_members.into_iter()) {
            let members = raw_members
                .into_iter()
                .map(|m| names_map.get(&m.to_lowercase()).cloned().unwrap_or(m))
                .collect();
            privates.push(InternalTelegramPrivateBlock {
                owner: r.try_get("owner").map_err(|e| internal_error(e))?,
                block_index: r.try_get("block_index").map_err(|e| internal_error(e))?,
                placed: r.try_get("placed").map_err(|e| internal_error(e))?,
                world: r.try_get("world").map_err(|e| internal_error(e))?,
                x: r.try_get("x").map_err(|e| internal_error(e))?,
                y: r.try_get("y").map_err(|e| internal_error(e))?,
                z: r.try_get("z").map_err(|e| internal_error(e))?,
                radius: r.try_get("radius").map_err(|e| internal_error(e))?,
                fuel_seconds: r.try_get("fuel_seconds").map_err(|e| internal_error(e))?,
                fuel_tier: r.try_get("fuel_tier").map_err(|e| internal_error(e))?,
                members,
            });
        }
    }

    Ok(Json(InternalTelegramWalletResponse {
        linked: true,
        bank_coins,
        accounts,
        privates,
    }))
}

#[derive(serde::Serialize)]
pub(crate) struct InternalTelegramClanMember {
    pub(crate) username: String,
    pub(crate) role: String,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalTelegramClanRelation {
    pub(crate) status: String,
    pub(crate) other_tag: String,
    pub(crate) other_name: String,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalTelegramClanInfo {
    pub(crate) tag: String,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) leader_username: String,
    pub(crate) coins: i64,
    pub(crate) my_role: String,
    pub(crate) members: Vec<InternalTelegramClanMember>,
    pub(crate) relations: Vec<InternalTelegramClanRelation>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalTelegramClanResponse {
    pub(crate) linked: bool,
    pub(crate) clan: Option<InternalTelegramClanInfo>,
}

pub(crate) async fn internal_telegram_clan(
    headers: HeaderMap,
    Query(query): Query<InternalTelegramIdQuery>,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalTelegramClanResponse>, StatusCode> {
    require_service_token(&headers)?;
    let user_id: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM telegram_accounts WHERE telegram_id = $1",
    )
    .bind(query.telegram_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let Some(user_id) = user_id else {
        return Ok(Json(InternalTelegramClanResponse {
            linked: false,
            clan: None,
        }));
    };

    let uuids: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1 ORDER BY linked_at ASC",
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    if uuids.is_empty() {
        return Ok(Json(InternalTelegramClanResponse {
            linked: true,
            clan: None,
        }));
    }

    let clan_row = sqlx::query(
        "SELECT c.id::text AS id, c.tag, c.name, c.description, c.leader_username, c.coins, cm.role AS my_role
         FROM clan_members cm
         JOIN clans c ON c.id = cm.clan_id
         WHERE cm.uuid = ANY($1::text[])
         ORDER BY cm.joined_at ASC
         LIMIT 1",
    )
    .bind(&uuids)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let Some(cr) = clan_row else {
        return Ok(Json(InternalTelegramClanResponse {
            linked: true,
            clan: None,
        }));
    };

    let clan_id: String = cr.try_get("id").map_err(|e| internal_error(e))?;
    let member_rows = sqlx::query(
        "SELECT username, role FROM clan_members
         WHERE clan_id = $1::uuid
         ORDER BY CASE role WHEN 'leader' THEN 0 WHEN 'officer' THEN 1 ELSE 2 END, username ASC
         LIMIT 30",
    )
    .bind(&clan_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut members = Vec::with_capacity(member_rows.len());
    for mr in member_rows {
        members.push(InternalTelegramClanMember {
            username: mr.try_get("username").map_err(|e| internal_error(e))?,
            role: mr.try_get("role").map_err(|e| internal_error(e))?,
        });
    }

    let rel_rows = sqlx::query(
        "SELECT cr.status,
                c2.tag AS other_tag,
                c2.name AS other_name
         FROM clan_relations cr
         JOIN clans c2 ON c2.id = CASE WHEN cr.clan_id_1 = $1::uuid THEN cr.clan_id_2 ELSE cr.clan_id_1 END
         WHERE cr.clan_id_1 = $1::uuid OR cr.clan_id_2 = $1::uuid
         ORDER BY cr.status, c2.tag ASC
         LIMIT 20",
    )
    .bind(&clan_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut relations = Vec::with_capacity(rel_rows.len());
    for rr in rel_rows {
        relations.push(InternalTelegramClanRelation {
            status: rr.try_get("status").map_err(|e| internal_error(e))?,
            other_tag: rr.try_get("other_tag").map_err(|e| internal_error(e))?,
            other_name: rr.try_get("other_name").map_err(|e| internal_error(e))?,
        });
    }

    Ok(Json(InternalTelegramClanResponse {
        linked: true,
        clan: Some(InternalTelegramClanInfo {
            tag: cr.try_get("tag").map_err(|e| internal_error(e))?,
            name: cr.try_get("name").map_err(|e| internal_error(e))?,
            description: cr.try_get("description").map_err(|e| internal_error(e))?,
            leader_username: cr.try_get("leader_username").map_err(|e| internal_error(e))?,
            coins: cr.try_get("coins").map_err(|e| internal_error(e))?,
            my_role: cr.try_get("my_role").map_err(|e| internal_error(e))?,
            members,
            relations,
        }),
    }))
}

#[derive(serde::Serialize)]
pub(crate) struct InternalTelegramMailParcel {
    pub(crate) sender_username: String,
    pub(crate) recipient_username: String,
    pub(crate) coins: i64,
    pub(crate) item_name: Option<String>,
    pub(crate) quantity: i32,
    pub(crate) message: String,
    pub(crate) created_at: String,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalTelegramMailResponse {
    pub(crate) linked: bool,
    pub(crate) parcels: Vec<InternalTelegramMailParcel>,
}

pub(crate) async fn internal_telegram_mail(
    headers: HeaderMap,
    Query(query): Query<InternalTelegramIdQuery>,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalTelegramMailResponse>, StatusCode> {
    require_service_token(&headers)?;
    let user_id: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM telegram_accounts WHERE telegram_id = $1",
    )
    .bind(query.telegram_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let Some(user_id) = user_id else {
        return Ok(Json(InternalTelegramMailResponse {
            linked: false,
            parcels: Vec::new(),
        }));
    };

    let uuids: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1 ORDER BY linked_at ASC",
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    if uuids.is_empty() {
        return Ok(Json(InternalTelegramMailResponse {
            linked: true,
            parcels: Vec::new(),
        }));
    }

    let rows = sqlx::query(
        "SELECT sender_username, recipient_username, coins,
                COALESCE(NULLIF(item->>'display_name', ''), item->>'key') AS item_name,
                quantity, message, created_at::text AS created_at
         FROM mail_parcels
         WHERE recipient_uuid = ANY($1::text[])
           AND status = 'pending'
         ORDER BY created_at DESC
         LIMIT 15",
    )
    .bind(&uuids)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut parcels = Vec::with_capacity(rows.len());
    for r in rows {
        parcels.push(InternalTelegramMailParcel {
            sender_username: r.try_get("sender_username").map_err(|e| internal_error(e))?,
            recipient_username: r.try_get("recipient_username").map_err(|e| internal_error(e))?,
            coins: r.try_get("coins").map_err(|e| internal_error(e))?,
            item_name: r.try_get("item_name").map_err(|e| internal_error(e))?,
            quantity: r.try_get("quantity").map_err(|e| internal_error(e))?,
            message: r.try_get("message").map_err(|e| internal_error(e))?,
            created_at: r.try_get("created_at").map_err(|e| internal_error(e))?,
        });
    }

    Ok(Json(InternalTelegramMailResponse {
        linked: true,
        parcels,
    }))
}

#[derive(serde::Serialize)]
pub(crate) struct InternalTelegramNotification {
    pub(crate) dedupe_key: String,
    pub(crate) telegram_id: i64,
    pub(crate) kind: String,
    pub(crate) title: String,
    pub(crate) message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) report_id: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalTelegramNotificationsPendingResponse {
    pub(crate) notifications: Vec<InternalTelegramNotification>,
}

pub(crate) async fn internal_telegram_notifications_pending(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalTelegramNotificationsPendingResponse>, StatusCode> {
    require_service_token(&headers)?;
    let mut notifications = Vec::new();

    let alert_rows = sqlx::query(
        "SELECT ('alert:' || ta.id::text) AS dedupe_key,
                t.telegram_id,
                ta.kind,
                ta.title,
                ta.message,
                ta.world,
                ta.x,
                ta.y,
                ta.z
         FROM territory_alerts ta
         JOIN minecraft_accounts ma ON ma.uuid = ta.uuid
         JOIN telegram_accounts t ON t.user_id = ma.user_id
         WHERE ta.read = false
           AND ta.created_at > now() - interval '24 hours'
           AND NOT EXISTS (
               SELECT 1 FROM telegram_dm_sent s WHERE s.dedupe_key = 'alert:' || ta.id::text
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
            msg.push_str(&format!("\n📍 Координаты: {w} ({cx}, {cy}, {cz})"));
        }
        notifications.push(InternalTelegramNotification {
            dedupe_key: r.try_get("dedupe_key").map_err(|e| internal_error(e))?,
            telegram_id: r.try_get("telegram_id").map_err(|e| internal_error(e))?,
            kind: r.try_get("kind").map_err(|e| internal_error(e))?,
            title: r.try_get("title").map_err(|e| internal_error(e))?,
            message: msg,
            report_id: None,
        });
    }

    let fuel_rows = sqlx::query(
        "SELECT ('fuel:' || pb.id::text || ':' || floor(extract(epoch from now()) / 43200)::bigint::text) AS dedupe_key,
                t.telegram_id,
                pb.block_index,
                pb.world,
                pb.x,
                pb.y,
                pb.z,
                pb.fuel_seconds
         FROM private_blocks pb
         JOIN minecraft_accounts ma ON ma.uuid = pb.uuid
         JOIN telegram_accounts t ON t.user_id = ma.user_id
         WHERE pb.placed = true
           AND pb.fuel_seconds > 0
           AND pb.fuel_seconds <= 7200
           AND NOT EXISTS (
               SELECT 1 FROM telegram_dm_sent s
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
        notifications.push(InternalTelegramNotification {
            dedupe_key: r.try_get("dedupe_key").map_err(|e| internal_error(e))?,
            telegram_id: r.try_get("telegram_id").map_err(|e| internal_error(e))?,
            kind: "fuel_low".to_string(),
            title: format!("⛽ Низкий заряд привата #{block_index}"),
            message: format!("Осталось топлива примерно на {mins} мин.\n📍 {world} ({x}, {y}, {z})"),
            report_id: None,
        });
    }

    let parcel_rows = sqlx::query(
        "SELECT ('parcel:' || mp.id::text) AS dedupe_key,
                t.telegram_id,
                mp.sender_username,
                mp.coins,
                mp.quantity,
                mp.item->>'display_name' AS display_name,
                mp.item->>'key' AS item_key,
                mp.message
         FROM mail_parcels mp
         JOIN minecraft_accounts ma ON ma.uuid = mp.recipient_uuid
         JOIN telegram_accounts t ON t.user_id = ma.user_id
         WHERE mp.status = 'pending'
           AND mp.created_at > now() - interval '24 hours'
           AND NOT EXISTS (
               SELECT 1 FROM telegram_dm_sent s WHERE s.dedupe_key = 'parcel:' || mp.id::text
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

        let mut parts = vec![format!("Отправитель: {sender}")];
        if coins > 0 {
            parts.push(format!("💰 Монеты: {coins}"));
        }
        if quantity > 0 {
            let item_label = display_name
                .as_deref()
                .filter(|s| !s.is_empty())
                .or(item_key.as_deref())
                .unwrap_or("Предмет");
            parts.push(format!("🎁 Предмет: {item_label} ×{quantity}"));
        }
        if !note.trim().is_empty() {
            parts.push(format!("💬 «{}»", note.trim()));
        }

        notifications.push(InternalTelegramNotification {
            dedupe_key: r.try_get("dedupe_key").map_err(|e| internal_error(e))?,
            telegram_id: r.try_get("telegram_id").map_err(|e| internal_error(e))?,
            kind: "parcel".to_string(),
            title: "📦 Новая посылка!".to_string(),
            message: parts.join("\n"),
            report_id: None,
        });
    }

    let report_rows = sqlx::query(
        "SELECT DISTINCT ON (r.id, r.status)
                ('report_status:' || r.id::text || ':' || r.status) AS dedupe_key,
                r.id::text AS report_id,
                COALESCE(r.reporter_telegram_id, ta.telegram_id) AS telegram_id,
                r.subject,
                r.status,
                r.status_note
         FROM reports r
         LEFT JOIN minecraft_accounts ma ON ma.uuid = r.reporter_uuid
         LEFT JOIN discord_accounts da_rep ON da_rep.discord_id = r.reporter_discord_id
         LEFT JOIN telegram_accounts ta_rep ON ta_rep.telegram_id = r.reporter_telegram_id
         LEFT JOIN telegram_accounts ta ON ta.user_id = COALESCE(r.reporter_user_id, ma.user_id, da_rep.user_id, ta_rep.user_id)
         WHERE r.status <> 'open'
           AND r.updated_at > now() - interval '24 hours'
           AND COALESCE(r.reporter_telegram_id, ta.telegram_id) IS NOT NULL
           AND NOT EXISTS (
               SELECT 1 FROM telegram_dm_sent s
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
        notifications.push(InternalTelegramNotification {
            dedupe_key: r.try_get("dedupe_key").map_err(|e| internal_error(e))?,
            telegram_id: r.try_get("telegram_id").map_err(|e| internal_error(e))?,
            kind: "report_status".to_string(),
            title: "🚨 Статус репорта обновлён".to_string(),
            message: format!("«{subject}»: {status_ru}{suffix}"),
            report_id: r.try_get("report_id").map_err(|e| internal_error(e))?,
        });
    }

    let reply_rows = sqlx::query(
        "SELECT ('report_reply:' || rc.id::text) AS dedupe_key,
                r.id::text AS report_id,
                COALESCE(r.reporter_telegram_id, ta.telegram_id) AS telegram_id,
                r.subject,
                rc.author_name,
                rc.source,
                rc.body
         FROM report_comments rc
         JOIN reports r ON r.id = rc.report_id
         LEFT JOIN minecraft_accounts ma ON ma.uuid = r.reporter_uuid
         LEFT JOIN discord_accounts da_rep ON da_rep.discord_id = r.reporter_discord_id
         LEFT JOIN telegram_accounts ta_rep ON ta_rep.telegram_id = r.reporter_telegram_id
         LEFT JOIN telegram_accounts ta ON ta.user_id = COALESCE(r.reporter_user_id, ma.user_id, da_rep.user_id, ta_rep.user_id)
         WHERE rc.author_role = 'staff'
           AND rc.created_at > now() - interval '24 hours'
           AND COALESCE(r.reporter_telegram_id, ta.telegram_id) IS NOT NULL
           AND NOT EXISTS (
               SELECT 1 FROM telegram_dm_sent s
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
        notifications.push(InternalTelegramNotification {
            dedupe_key: r.try_get("dedupe_key").map_err(|e| internal_error(e))?,
            telegram_id: r.try_get("telegram_id").map_err(|e| internal_error(e))?,
            kind: "report_reply".to_string(),
            title: format!("💬 Ответ по репорту «{subject}»"),
            message: format!("{author_name} ({src_label}):\n{body}"),
            report_id: r.try_get("report_id").map_err(|e| internal_error(e))?,
        });
    }

    // Marketplace sale notifications for linked Telegram sellers
    let sale_rows = sqlx::query(
        "SELECT ('market_sold:' || n.id::text) AS dedupe_key,
                ta.telegram_id,
                n.title,
                n.message
         FROM user_notifications n
         JOIN telegram_accounts ta ON ta.user_id = n.user_id
         WHERE n.kind = 'market'
           AND n.created_at > now() - interval '24 hours'
           AND NOT EXISTS (
               SELECT 1 FROM telegram_dm_sent s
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
        notifications.push(InternalTelegramNotification {
            dedupe_key: r.try_get("dedupe_key").map_err(|e| internal_error(e))?,
            telegram_id: r.try_get("telegram_id").map_err(|e| internal_error(e))?,
            kind: "market_sold".to_string(),
            title: format!("💰 {title}"),
            message: r.try_get("message").map_err(|e| internal_error(e))?,
            report_id: None,
        });
    }

    notifications.truncate(50);
    Ok(Json(InternalTelegramNotificationsPendingResponse {
        notifications,
    }))
}

pub(crate) async fn internal_telegram_notifications_ack(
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
            "INSERT INTO telegram_dm_sent (dedupe_key, sent_at)
             VALUES ($1, now())
             ON CONFLICT (dedupe_key) DO NOTHING",
        )
        .bind(key)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    }
    let _ = sqlx::query("DELETE FROM telegram_dm_sent WHERE sent_at < now() - interval '14 days'")
        .execute(&pool)
        .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
pub(crate) struct AuditRecentRequest {
    #[serde(default)]
    pub(crate) filter: String,
}

/// The newest entries for the owner's `/logs` command, newest first.
pub(crate) async fn internal_telegram_audit_recent(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(input): Json<AuditRecentRequest>,
) -> Result<Json<InternalDiscordAuditPollResponse>, StatusCode> {
    require_service_token(&headers)?;
    let filter = input.filter.trim().to_lowercase();
    if filter.chars().count() > 32 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let rows = sqlx::query(
        "SELECT a.id, a.at::text AS at, a.event, a.user_id, u.login_displayed AS user_login,
                a.detail, a.ip, a.category, a.level
         FROM audit_log a
         LEFT JOIN users u ON u.id = a.user_id
         WHERE $1 = '' OR ($1 = 'problems' AND a.level <> 'info') OR a.category = $1
         ORDER BY a.id DESC
         LIMIT 25",
    )
    .bind(&filter)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let events = rows
        .iter()
        .map(|r| InternalDiscordAuditEvent {
            id: r.get("id"),
            at: r.get("at"),
            event: r.get("event"),
            user_id: r.get("user_id"),
            user_login: r.get("user_login"),
            detail: r.get("detail"),
            ip: r.get("ip"),
            category: r.get("category"),
            level: r.get("level"),
        })
        .collect();
    Ok(Json(InternalDiscordAuditPollResponse { events }))
}

pub(crate) async fn internal_telegram_audit_poll(
    headers: HeaderMap,
    Query(query): Query<InternalDiscordAuditPollQuery>,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalDiscordAuditPollResponse>, StatusCode> {
    require_service_token(&headers)?;
    let limit = query.limit.unwrap_or(50).clamp(1, 100);

    let stored: Option<String> = sqlx::query_scalar(
        "SELECT value FROM telegram_bot_kv WHERE key = 'audit_last_id'",
    )
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let last_id = match stored.and_then(|s| s.parse::<i64>().ok()) {
        Some(id) => id,
        None => {
            let max_id: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(id), 0) FROM audit_log")
                .fetch_one(&pool)
                .await
                .map_err(|e| internal_error(e))?;
            sqlx::query(
                "INSERT INTO telegram_bot_kv (key, value, updated_at)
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

pub(crate) async fn internal_telegram_audit_ack(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalDiscordAuditAckRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if body.last_id < 0 {
        return Err(StatusCode::BAD_REQUEST);
    }
    sqlx::query(
        "INSERT INTO telegram_bot_kv (key, value, updated_at)
         VALUES ('audit_last_id', $1, now())
         ON CONFLICT (key) DO UPDATE SET
             value = GREATEST(
                 CASE WHEN telegram_bot_kv.value ~ '^[0-9]+$' THEN telegram_bot_kv.value::bigint ELSE 0 END,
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
pub(crate) struct InternalTelegramChatMessage {
    pub(crate) id: i64,
    pub(crate) sender_name: String,
    pub(crate) text: String,
    pub(crate) source: String,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalTelegramChatPollResponse {
    pub(crate) messages: Vec<InternalTelegramChatMessage>,
    pub(crate) max_id: i64,
}

pub(crate) async fn internal_telegram_chat_poll(
    headers: HeaderMap,
    Query(query): Query<InternalDiscordChatPollQuery>,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalTelegramChatPollResponse>, StatusCode> {
    require_service_token(&headers)?;
    let limit = query.limit.unwrap_or(50).clamp(1, 100);

    let stored: Option<String> = sqlx::query_scalar(
        "SELECT value FROM telegram_bot_kv WHERE key = 'chat_last_id'",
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
                "INSERT INTO telegram_bot_kv (key, value, updated_at)
                 VALUES ('chat_last_id', $1, now())
                 ON CONFLICT (key) DO NOTHING",
            )
            .bind(max_id.to_string())
            .execute(&pool)
            .await
            .map_err(|e| internal_error(e))?;
            return Ok(Json(InternalTelegramChatPollResponse {
                messages: Vec::new(),
                max_id,
            }));
        }
    };

    let rows = sqlx::query(
        // Realm room only, with the same short delay as the Discord relay.
        "SELECT m.id, m.sender_name, m.text, m.source
         FROM chat_messages m
         WHERE m.id > $1 AND m.conversation_id IS NULL AND m.telegram_message_id IS NULL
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
        messages.push(InternalTelegramChatMessage { id, sender_name, text, source });
    }

    Ok(Json(InternalTelegramChatPollResponse { messages, max_id }))
}

pub(crate) async fn internal_telegram_chat_ack(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalDiscordChatAckRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if body.last_id < 0 {
        return Err(StatusCode::BAD_REQUEST);
    }
    sqlx::query(
        "INSERT INTO telegram_bot_kv (key, value, updated_at)
         VALUES ('chat_last_id', $1, now())
         ON CONFLICT (key) DO UPDATE SET
             value = GREATEST(
                 CASE WHEN telegram_bot_kv.value ~ '^[0-9]+$' THEN telegram_bot_kv.value::bigint ELSE 0 END,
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
pub(crate) struct InternalTelegramChatSendRequest {
    pub(crate) telegram_id: i64,
    pub(crate) telegram_username: String,
    pub(crate) telegram_message_id: String,
    pub(crate) text: String,
    pub(crate) conversation_id: Option<String>,
}

pub(crate) async fn internal_telegram_chat_send(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalTelegramChatSendRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    live::note("chat", Audience::Everyone);
    // Private conversations are website-only, so a reply to an old relayed one is refused.
    if body.conversation_id.is_some() {
        return Err(StatusCode::GONE);
    }
    let Some(clean_text) = valid_chat_text(&body.text) else {
        return Err(StatusCode::BAD_REQUEST);
    };
    if body.telegram_id <= 0 || body.telegram_message_id.trim().is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }

    let linked = sqlx::query(
        "SELECT t.user_id,
                u.login_displayed,
                (SELECT ma.username FROM minecraft_accounts ma WHERE ma.user_id = t.user_id ORDER BY ma.linked_at ASC LIMIT 1) AS mc_name,
                (SELECT ma.uuid FROM minecraft_accounts ma WHERE ma.user_id = t.user_id ORDER BY ma.linked_at ASC LIMIT 1) AS mc_uuid
         FROM telegram_accounts t
         JOIN users u ON u.id = t.user_id
         WHERE t.telegram_id = $1",
    )
    .bind(body.telegram_id)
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
            let fallback: String = format!("[TG] {}", body.telegram_username.trim())
                .chars()
                .take(32)
                .collect();
            (None, fallback, None)
        }
    };

    bridge_sender_may_write(&pool, user_id).await?;

    sqlx::query(
        "INSERT INTO chat_messages
             (sender_name, sender_uuid, user_id, text, source, broadcasted_in_game, conversation_id, telegram_message_id)
         VALUES ($1, $2, $3, $4, 'telegram', FALSE, NULL, $5)",
    )
    .bind(&sender_name)
    .bind(sender_uuid.as_deref())
    .bind(user_id)
    .bind(clean_text)
    .bind(body.telegram_message_id.trim())
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    Ok(StatusCode::CREATED)
}

#[derive(serde::Serialize)]
pub(crate) struct InternalTelegramReportCardUpdate {
    pub(crate) report_id: String,
    pub(crate) chat_id: i64,
    pub(crate) message_id: i64,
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
pub(crate) struct InternalTelegramReportsPendingResponse {
    pub(crate) reports: Vec<InternalDiscordReportItem>,
    pub(crate) updates: Vec<InternalTelegramReportCardUpdate>,
}

pub(crate) async fn internal_telegram_reports_pending(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalTelegramReportsPendingResponse>, StatusCode> {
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
               SELECT 1 FROM telegram_report_cards c WHERE c.report_id = r.id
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
                c.chat_id,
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
         FROM telegram_report_cards c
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
        updates.push(InternalTelegramReportCardUpdate {
            report_id,
            chat_id: r.try_get("chat_id").map_err(|e| internal_error(e))?,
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

    Ok(Json(InternalTelegramReportsPendingResponse { reports, updates }))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalTelegramReportAckRequest {
    pub(crate) report_id: String,
    pub(crate) chat_id: i64,
    pub(crate) message_id: i64,
    #[serde(default)]
    pub(crate) status: Option<String>,
    #[serde(default)]
    pub(crate) status_note: Option<String>,
    #[serde(default)]
    pub(crate) last_comment_id: Option<i64>,
}

pub(crate) async fn internal_telegram_reports_ack(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalTelegramReportAckRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.report_id) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let synced_status = body
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| matches!(*s, "open" | "reviewed" | "resolved" | "dismissed"))
        .unwrap_or("open");
    sqlx::query(
        "INSERT INTO telegram_report_cards
             (report_id, chat_id, message_id, last_synced_status, last_synced_note, last_synced_comment_id, created_at)
         VALUES ($1::uuid, $2, $3, $4, $5, COALESCE($6, 0), now())
         ON CONFLICT (report_id) DO UPDATE SET
             chat_id = EXCLUDED.chat_id,
             message_id = EXCLUDED.message_id,
             last_synced_status = EXCLUDED.last_synced_status,
             last_synced_note = EXCLUDED.last_synced_note,
             last_synced_comment_id = GREATEST(telegram_report_cards.last_synced_comment_id, COALESCE($6, 0))",
    )
    .bind(body.report_id.trim())
    .bind(body.chat_id)
    .bind(body.message_id)
    .bind(synced_status)
    .bind(body.status_note.as_deref())
    .bind(body.last_comment_id)
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalTelegramReportByMessageQuery {
    pub(crate) chat_id: i64,
    pub(crate) message_id: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalTelegramReportByMessageResponse {
    pub(crate) report_id: Option<String>,
}

pub(crate) async fn internal_telegram_report_by_message(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Query(query): Query<InternalTelegramReportByMessageQuery>,
) -> Result<Json<InternalTelegramReportByMessageResponse>, StatusCode> {
    require_service_token(&headers)?;
    let report_id: Option<String> = sqlx::query_scalar(
        "SELECT report_id::text FROM telegram_report_cards
         WHERE chat_id = $1 AND message_id = $2
         LIMIT 1",
    )
    .bind(query.chat_id)
    .bind(query.message_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(Json(InternalTelegramReportByMessageResponse { report_id }))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalTelegramReportCreateRequest {
    pub(crate) telegram_id: i64,
    pub(crate) telegram_username: String,
    pub(crate) kind: String,
    pub(crate) subject: String,
    pub(crate) body: String,
    #[serde(default)]
    pub(crate) target_username: Option<String>,
}

pub(crate) async fn internal_telegram_reports_create(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(input): Json<InternalTelegramReportCreateRequest>,
) -> Result<(StatusCode, Json<InternalReportCreatedResponse>), StatusCode> {
    require_service_token(&headers)?;
    if input.telegram_id <= 0 {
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
        .bind(format!("telegram_report:{}", input.telegram_id))
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    let linked_user_id: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM telegram_accounts WHERE telegram_id = $1",
    )
    .bind(input.telegram_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let on_cooldown: bool = sqlx::query_scalar(
        "SELECT EXISTS(
             SELECT 1 FROM reports
             WHERE (reporter_telegram_id = $1 OR ($2::bigint IS NOT NULL AND reporter_user_id = $2))
               AND created_at > now() - make_interval(secs => $3)
         )",
    )
    .bind(input.telegram_id)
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
        .unwrap_or_else(|| input.telegram_username.trim().to_owned());

    let row = sqlx::query(
        "INSERT INTO reports
             (kind, subject, body, source, reporter_user_id, reporter_uuid, reporter_username, reporter_telegram_id, target_username)
         VALUES ($1, $2, $3, 'telegram', $4, $5, $6, $7, $8)
         RETURNING id::text AS id, status",
    )
    .bind(&report.kind)
    .bind(&report.subject)
    .bind(&report.body)
    .bind(linked_user_id)
    .bind(mc_uuid)
    .bind(&reporter_name)
    .bind(input.telegram_id)
    .bind(report.target_username.as_deref())
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    tx.commit().await.map_err(|e| internal_error(e))?;
    let _ = audit(&pool, "report_submitted", linked_user_id, Some(&report.kind), Some("telegram")).await;
    Ok((
        StatusCode::CREATED,
        Json(InternalReportCreatedResponse {
            id: row.get("id"),
            status: row.get("status"),
        }),
    ))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalTelegramReportsMineQuery {
    pub(crate) telegram_id: i64,
}

pub(crate) async fn internal_telegram_reports_mine(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Query(query): Query<InternalTelegramReportsMineQuery>,
) -> Result<Json<Vec<ReportView>>, StatusCode> {
    require_service_token(&headers)?;
    if query.telegram_id <= 0 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let linked_uid: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM telegram_accounts WHERE telegram_id = $1",
    )
    .bind(query.telegram_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let rows = sqlx::query(
        "SELECT id::text AS id, kind, subject, body, status, status_note, target_username,
                source, created_at::text AS created_at, updated_at::text AS updated_at
         FROM reports
         WHERE reporter_telegram_id = $1
            OR ($2::bigint IS NOT NULL AND (
                reporter_user_id = $2
                OR reporter_uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $2)
                OR reporter_discord_id IN (SELECT discord_id FROM discord_accounts WHERE user_id = $2)
            ))
         ORDER BY created_at DESC
         LIMIT 10",
    )
    .bind(query.telegram_id)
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

#[derive(serde::Deserialize)]
pub(crate) struct LinkClaim {
    pub(crate) code: String,
    pub(crate) uuid: String,
    pub(crate) username: String,
}

#[derive(serde::Serialize)]
pub(crate) struct LinkCode {
    pub(crate) code: String,
    pub(crate) expires_in: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct LinkedAccount {
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) linked_at: String,
}

#[derive(serde::Serialize)]
pub(crate) struct LinkedAccounts {
    pub(crate) accounts: Vec<LinkedAccount>,
}

pub(crate) async fn start_link(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser
) -> Result<Json<LinkCode>, StatusCode> {
    let code = new_link_code()?;
    let code_hash = hash_token(&code);
    let mut transaction = pool.begin().await.map_err(|e| internal_error(e))?;
    // Serialize issuance even when there are no existing codes to lock. Under
    // READ COMMITTED the following DELETE then sees the previous issuer's commit.
    sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_one(&mut *transaction).await
        .map_err(|e| internal_error(e))?;
    let linked: i64 = sqlx::query_scalar("SELECT count(*) FROM minecraft_accounts WHERE user_id=$1")
        .bind(user_id).fetch_one(&mut *transaction).await.map_err(|e| internal_error(e))?;
    if linked >= MAX_LINKED_ACCOUNTS { return Err(StatusCode::UNPROCESSABLE_ENTITY); }
    // Only the newest code is ever valid.
    sqlx
        ::query("DELETE FROM link_codes WHERE user_id = $1 AND used_at IS NULL")
        .bind(user_id)
        .execute(&mut *transaction).await
        .map_err(|e| internal_error(e))?;
    let row = sqlx
        ::query(
            "INSERT INTO link_codes (user_id, code_hash, expires_at)
             VALUES ($1, $2, now() + make_interval(secs => $3::double precision))
             RETURNING extract(epoch from (expires_at - now()))::bigint AS expires_in"
        )
        .bind(user_id)
        .bind(&code_hash)
        .bind(link_code_ttl_seconds())
        .fetch_one(&mut *transaction).await
        .map_err(|e| internal_error(e))?;
    let expires_in: i64 = row
        .try_get("expires_in")
        .map_err(|e| internal_error(e))?;
    transaction.commit().await.map_err(|e| internal_error(e))?;
    let _ = audit(&pool, "link_code_created", Some(user_id), None, Some(&client_ip(&headers))).await;
    Ok(Json(LinkCode { code, expires_in }))
}

pub(crate) async fn claim_link(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<LinkClaim>
) -> Result<StatusCode, StatusCode> {
    let ip = client_ip(&headers);
    require_service_token(&headers)?;
    let code = input.code.trim().to_uppercase();
    let uuid = input.uuid.trim().to_lowercase();
    let username = input.username.trim().to_owned();
    if code.is_empty() || !is_uuid(&uuid) || !is_minecraft_username(&username) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut transaction = pool.begin().await.map_err(|e| internal_error(e))?;
    // Match start_link's user -> code lock order, so issuance and claims never
    // deadlock. The user lock serializes distinct claims for the fourth slot.
    let candidate: Option<i64> = sqlx::query_scalar("SELECT user_id FROM link_codes WHERE code_hash=$1 AND used_at IS NULL AND expires_at>now()")
        .bind(hash_token(&code)).fetch_optional(&mut *transaction).await.map_err(|e| internal_error(e))?;
    let candidate = candidate.ok_or(StatusCode::NOT_FOUND)?;
    let exists = sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(candidate).fetch_optional(&mut *transaction).await.map_err(|e| internal_error(e))?;
    if exists.is_none() { return Err(StatusCode::NOT_FOUND); }
    // Marking the code used is the single-use gate: only one claim can win it.
    let claimed = sqlx
        ::query(
            "UPDATE link_codes SET used_at = now()
             WHERE code_hash = $1 AND used_at IS NULL AND expires_at > now()
             RETURNING user_id"
        )
        .bind(hash_token(&code))
        .fetch_optional(&mut *transaction).await
        .map_err(|e| internal_error(e))?;
    // An unknown, used, or expired code is answered identically.
    let Some(claimed) = claimed else {
        return Err(StatusCode::NOT_FOUND);
    };
    let user_id: i64 = claimed
        .try_get("user_id")
        .map_err(|e| internal_error(e))?;
    let linked: i64 = sqlx::query_scalar("SELECT count(*) FROM minecraft_accounts WHERE user_id=$1")
        .bind(user_id).fetch_one(&mut *transaction).await.map_err(|e| internal_error(e))?;
    if linked >= MAX_LINKED_ACCOUNTS { return Err(StatusCode::UNPROCESSABLE_ENTITY); }
    let is_staff_char: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM staff_minecraft_accounts WHERE uuid = $1)",
    )
    .bind(&uuid)
    .fetch_one(&mut *transaction)
    .await
    .map_err(|e| internal_error(e))?;
    if is_staff_char {
        return Err(StatusCode::CONFLICT);
    }
    let inserted = sqlx
        ::query("INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, $3)")
        .bind(user_id)
        .bind(&uuid)
        .bind(&username)
        .execute(&mut *transaction).await;
    match inserted {
        Ok(_) => {}
        // Rolling back keeps the code usable, so the player can retry with a fix.
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            return Err(StatusCode::CONFLICT);
        }
        Err(_) => {
            return Err(StatusCode::INTERNAL_SERVER_ERROR);
        }
    }
    transaction.commit().await.map_err(|e| internal_error(e))?;
    let _ = audit(&pool, "link_claimed", Some(user_id), Some(&uuid), Some(&ip)).await;
    Ok(StatusCode::OK)
}

#[derive(serde::Deserialize)]
pub(crate) struct LinkStatusRequest {
    pub(crate) uuid: String,
}

// The in-game plugin calls this right after a player authenticates, so it can point
// them at the panel if they have not linked yet.
//
// It answers with a bare status code, exactly like the claim endpoint, so the plugin
// never has to parse JSON: `200` when the UUID is linked, `404` when it is not.
//
// Deliberately not rate limited: it is a single indexed lookup behind the service
// token, on an endpoint the proxy already hides from the internet. Sharing the claim
// endpoint's budget would make one busy login minute look like an attack and take
// real claims down with it, and a check that fails costs a player a chat message and
// nothing else.
pub(crate) async fn link_status(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<LinkStatusRequest>
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    let uuid = input.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let linked = sqlx
        ::query("SELECT 1 FROM minecraft_accounts WHERE uuid = $1")
        .bind(&uuid)
        .fetch_optional(&pool).await
        .map_err(|e| internal_error(e))?
        .is_some();
    if linked { Ok(StatusCode::OK) } else { Err(StatusCode::NOT_FOUND) }
}

#[derive(serde::Deserialize)]
pub(crate) struct McPasswordResetStart {
    pub(crate) password: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct McPasswordResetConfirm {
    pub(crate) challenge: String,
    pub(crate) code: String,
}

#[derive(serde::Serialize)]
pub(crate) struct McPasswordResetQueued {
    pub(crate) id: i64,
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) status: String,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalAuthResetItem {
    pub(crate) id: i64,
    pub(crate) uuid: String,
    pub(crate) username: String,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalAuthResetsResponse {
    pub(crate) resets: Vec<InternalAuthResetItem>,
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalAuthResetAckItem {
    pub(crate) id: i64,
    pub(crate) ok: bool,
    #[serde(default)]
    pub(crate) error: Option<String>,
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalAuthResetsAckRequest {
    pub(crate) results: Vec<InternalAuthResetAckItem>,
}

pub(crate) async fn start_mc_password_reset(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    session: SessionUser,
    Path(raw_uuid): Path<String>,
    Json(input): Json<McPasswordResetStart>,
) -> Result<impl IntoResponse, StatusCode> {
    let ip = client_ip(&headers);
    let uuid = raw_uuid.trim().to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    if input.password.is_empty() || input.password.len() > 1024 {
        return Err(StatusCode::BAD_REQUEST);
    }
    if smtp_mode() == "unavailable" {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }

    let linked_username: Option<String> = sqlx::query_scalar(
        "SELECT username FROM minecraft_accounts WHERE user_id = $1 AND uuid = $2",
    )
    .bind(session.user_id)
    .bind(&uuid)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let Some(username) = linked_username else {
        return Err(StatusCode::NOT_FOUND);
    };

    let user_row = sqlx::query("SELECT email, password_hash, locale FROM users WHERE id = $1")
        .bind(session.user_id)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let email: String = user_row.try_get("email").map_err(|e| internal_error(e))?;
    let password_hash: String = user_row.try_get("password_hash").map_err(|e| internal_error(e))?;
    let user_locale: String = user_row
        .try_get::<Option<String>, _>("locale")
        .unwrap_or(None)
        .unwrap_or_else(|| "ru".to_owned());

    if !password_matches(&input.password, &password_hash) {
        let _ = audit(&pool, "mc_password_reset_bad_password", Some(session.user_id), Some(&uuid), Some(&ip)).await;
        return Err(StatusCode::UNAUTHORIZED);
    }

    // 5-minute cooldown per Minecraft UUID (including pending requests).
    let recent: bool = sqlx::query_scalar(
        "SELECT EXISTS(
             SELECT 1 FROM mc_password_resets
             WHERE uuid = $1
               AND (status = 'pending' OR requested_at > now() - interval '5 minutes')
         )",
    )
    .bind(&uuid)
    .fetch_one(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    if recent {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    let challenge = new_session_token()?;
    let code = registration_code()?;

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    sqlx::query("DELETE FROM mc_password_reset_codes WHERE expires_at <= now()")
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    let updated = sqlx::query(
        "INSERT INTO mc_password_reset_codes (user_id, uuid, username, challenge_hash, code_hash, expires_at)
         VALUES ($1, $2, $3, $4, $5, now() + interval '15 minutes')
         ON CONFLICT (user_id) DO UPDATE
           SET uuid = EXCLUDED.uuid,
               username = EXCLUDED.username,
               challenge_hash = EXCLUDED.challenge_hash,
               code_hash = EXCLUDED.code_hash,
               created_at = now(),
               expires_at = EXCLUDED.expires_at,
               failed_attempts = 0
         WHERE mc_password_reset_codes.created_at <= now() - interval '60 seconds'",
    )
    .bind(session.user_id)
    .bind(&uuid)
    .bind(&username)
    .bind(hash_token(&challenge))
    .bind(hash_token(&format!("{challenge}:{code}")))
    .execute(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    if updated.rows_affected() == 0 {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    if ip_limit_exceeded(&mut *tx, "mc_reset_email", 5, 3600, &hash_token(&email))
        .await
        .map_err(|e| internal_error(e))?
        .is_some()
    {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    tx.commit().await.map_err(|e| internal_error(e))?;
    send_code_mail(&pool, vec![(email, mail_mc_password_reset(&user_locale, &username, &code))],
        "DELETE FROM mc_password_reset_codes WHERE challenge_hash = $1", hash_token(&challenge)).await?;

    let expires_in: i64 = sqlx::query_scalar(
        "SELECT greatest(0, floor(extract(epoch FROM expires_at - clock_timestamp())))::bigint
         FROM mc_password_reset_codes WHERE user_id = $1",
    )
    .bind(session.user_id)
    .fetch_one(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let _ = audit(&pool, "mc_password_reset_code_sent", Some(session.user_id), Some(&uuid), Some(&ip)).await;

    Ok((
        StatusCode::ACCEPTED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(RegistrationChallenge {
            challenge,
            expires_in: expires_in.min(900) as u32,
            email_delivery: smtp_mode(),
        }),
    ))
}

pub(crate) async fn confirm_mc_password_reset(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    session: SessionUser,
    Path(raw_uuid): Path<String>,
    Json(input): Json<McPasswordResetConfirm>,
) -> Result<impl IntoResponse, StatusCode> {
    let ip = client_ip(&headers);
    let uuid = raw_uuid.trim().to_lowercase();
    if !is_uuid(&uuid)
        || input.challenge.len() != 64
        || !input.challenge.bytes().all(|b| b.is_ascii_hexdigit())
        || input.code.len() != 6
        || !input.code.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let row = sqlx::query(
        "SELECT username, code_hash, failed_attempts
         FROM mc_password_reset_codes
         WHERE user_id = $1 AND uuid = $2 AND challenge_hash = $3 AND expires_at > now()
         FOR UPDATE",
    )
    .bind(session.user_id)
    .bind(&uuid)
    .bind(hash_token(&input.challenge))
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let Some(row) = row else {
        return Err(StatusCode::BAD_REQUEST);
    };
    let failed_attempts: i32 = row.try_get("failed_attempts").map_err(|e| internal_error(e))?;
    if failed_attempts >= 5 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let stored_hash: String = row.try_get("code_hash").map_err(|e| internal_error(e))?;
    let expected_hash = hash_token(&format!("{}:{}", input.challenge, input.code));
    if !constant_time_eq(stored_hash.as_bytes(), expected_hash.as_bytes()) {
        sqlx::query(
            "UPDATE mc_password_reset_codes SET failed_attempts = failed_attempts + 1 WHERE user_id = $1",
        )
        .bind(session.user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
        tx.commit().await.map_err(|e| internal_error(e))?;
        return Err(StatusCode::BAD_REQUEST);
    }

    sqlx::query("DELETE FROM mc_password_reset_codes WHERE user_id = $1")
        .bind(session.user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    let current_username: Option<String> = sqlx::query_scalar(
        "SELECT username FROM minecraft_accounts WHERE user_id = $1 AND uuid = $2",
    )
    .bind(session.user_id)
    .bind(&uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    let Some(username) = current_username else {
        tx.commit().await.map_err(|e| internal_error(e))?;
        return Err(StatusCode::NOT_FOUND);
    };

    let id: i64 = sqlx::query_scalar(
        "INSERT INTO mc_password_resets (user_id, uuid, username, status)
         VALUES ($1, $2, $3, 'pending')
         RETURNING id",
    )
    .bind(session.user_id)
    .bind(&uuid)
    .bind(&username)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    tx.commit().await.map_err(|e| internal_error(e))?;
    let _ = audit(&pool, "mc_password_reset_requested", Some(session.user_id), Some(&uuid), Some(&ip)).await;

    Ok((
        StatusCode::ACCEPTED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(McPasswordResetQueued {
            id,
            uuid,
            username,
            status: "pending".to_owned(),
        }),
    ))
}

pub(crate) async fn internal_auth_resets_pending(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalAuthResetsResponse>, StatusCode> {
    require_service_token(&headers)?;
    let rows = sqlx::query(
        "SELECT id, uuid, username
         FROM mc_password_resets
         WHERE status = 'pending'
         ORDER BY requested_at ASC
         LIMIT 25",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut resets = Vec::with_capacity(rows.len());
    for row in rows {
        resets.push(InternalAuthResetItem {
            id: row.try_get("id").map_err(|e| internal_error(e))?,
            uuid: row.try_get("uuid").map_err(|e| internal_error(e))?,
            username: row.try_get("username").map_err(|e| internal_error(e))?,
        });
    }
    Ok(Json(InternalAuthResetsResponse { resets }))
}

pub(crate) async fn internal_auth_resets_ack(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalAuthResetsAckRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if body.results.len() > 50 {
        return Err(StatusCode::BAD_REQUEST);
    }
    for item in body.results {
        let next_status = if item.ok { "done" } else { "failed" };
        let clean_error = item
            .error
            .as_deref()
            .map(|s| s.trim().chars().take(240).collect::<String>())
            .filter(|s| !s.is_empty());
        let updated = sqlx::query(
            "UPDATE mc_password_resets
             SET status = $2, error = $3, completed_at = now()
             WHERE id = $1 AND status = 'pending'
             RETURNING user_id, uuid",
        )
        .bind(item.id)
        .bind(next_status)
        .bind(clean_error.as_deref())
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?;
        if let Some(row) = updated {
            let user_id: i64 = row.try_get("user_id").map_err(|e| internal_error(e))?;
            let uuid: String = row.try_get("uuid").map_err(|e| internal_error(e))?;
            let event = if item.ok { "mc_password_reset_done" } else { "mc_password_reset_failed" };
            let _ = audit(&pool, event, Some(user_id), Some(&uuid), None).await;
        }
    }
    Ok(StatusCode::OK)
}

// Only the trusted game plugin may request this, for its authenticated player's
// own UUID. Never return the complete address or use this as a recovery token.
pub(crate) fn masked_email(email: &str) -> String {
    let Some((local, domain)) = email.rsplit_once('@') else {
        return "***".to_owned();
    };
    let first = if local.chars().count() > 1 {
        local.chars().next().filter(|character| character.is_ascii_alphanumeric())
    } else {
        None
    };
    // Keep legacy chat formatting/control characters out of the plugin response,
    // even if an unusual quoted or international address exists in the database.
    let domain = if !domain.is_empty()
        && domain.chars().all(|character| character.is_ascii_alphanumeric() || character == '.' || character == '-') {
        domain
    } else {
        "hidden"
    };
    format!("{}***@{}", first.map(|character| character.to_string()).unwrap_or_default(), domain)
}

pub(crate) async fn link_email(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<LinkStatusRequest>
) -> Result<impl IntoResponse, StatusCode> {
    require_service_token(&headers)?;
    let uuid = input.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let email = sqlx::query_scalar::<_, String>(
        "SELECT users.email FROM minecraft_accounts
         JOIN users ON users.id = minecraft_accounts.user_id
         WHERE minecraft_accounts.uuid = $1"
    )
        .bind(&uuid)
        .fetch_optional(&pool).await
        .map_err(|e| internal_error(e))?
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(([(header::CACHE_CONTROL, "no-store")], masked_email(&email)))
}

pub(crate) async fn internal_get_locale(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<LinkStatusRequest>,
) -> Result<impl IntoResponse, StatusCode> {
    require_service_token(&headers)?;
    let uuid = input.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let locale = sqlx::query_scalar::<_, String>(
        "SELECT users.locale FROM minecraft_accounts
         JOIN users ON users.id = minecraft_accounts.user_id
         WHERE minecraft_accounts.uuid = $1",
    )
    .bind(&uuid)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?
    .ok_or(StatusCode::NOT_FOUND)?;
    Ok(([(header::CACHE_CONTROL, "no-store")], normalize_locale(Some(&locale))))
}

pub(crate) async fn internal_set_locale(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<InternalLocaleSetInput>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    let uuid = input.uuid.trim().to_lowercase();
    let Some(locale) = parse_locale_strict(&input.locale) else {
        return Err(StatusCode::BAD_REQUEST);
    };
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let updated = sqlx::query(
        "UPDATE users SET locale = $2
         FROM minecraft_accounts
         WHERE minecraft_accounts.user_id = users.id AND minecraft_accounts.uuid = $1",
    )
    .bind(&uuid)
    .bind(locale)
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    if updated.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn list_links(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser
) -> Result<Json<LinkedAccounts>, StatusCode> {
    let rows = sqlx
        ::query(
            "SELECT uuid, username, linked_at::text AS linked_at
             FROM minecraft_accounts WHERE user_id = $1 ORDER BY linked_at"
        )
        .bind(user_id)
        .fetch_all(&pool).await
        .map_err(|e| internal_error(e))?;
    let mut accounts = Vec::with_capacity(rows.len());
    for row in rows {
        accounts.push(LinkedAccount {
            uuid: row.try_get("uuid").map_err(|e| internal_error(e))?,
            username: row
                .try_get("username")
                .map_err(|e| internal_error(e))?,
            linked_at: row
                .try_get("linked_at")
                .map_err(|e| internal_error(e))?,
        });
    }
    Ok(Json(LinkedAccounts { accounts }))
}

/// Listings and deliveries in progress belong to the linked account; unlinking now
/// would leave their items or coins with nobody.
pub(crate) async fn minecraft_account_is_busy(tx: &mut sqlx::PgConnection, uuid: &str) -> Result<bool, StatusCode> {
    sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM market_listings WHERE uuid=$1 AND status IN ('pending','active'))
             OR EXISTS(SELECT 1 FROM market_tasks WHERE uuid=$1 AND status='pending')
             OR EXISTS(SELECT 1 FROM inventory_deletions WHERE uuid=$1 AND status='pending')",
    )
    .bind(uuid).fetch_one(tx).await.map_err(|e| market_db(e))
}

pub(crate) async fn unlink_account(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
    Path(uuid): Path<String>
) -> Result<StatusCode, StatusCode> {
    let uuid = uuid.trim().to_lowercase();
    // A mute belongs to the Minecraft account; without the link it would no longer
    // reach this user's website, Discord or Telegram messages.
    if user_is_chat_restricted(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    sqlx::query("SELECT uuid FROM minecraft_accounts WHERE uuid=$1 AND user_id=$2 FOR UPDATE")
        .bind(&uuid).bind(user_id).fetch_optional(&mut *tx).await.map_err(|e| market_db(e))?.ok_or(StatusCode::NOT_FOUND)?;
    if minecraft_account_is_busy(&mut tx, &uuid).await? { return Err(StatusCode::CONFLICT); }
    sqlx::query("DELETE FROM minecraft_accounts WHERE uuid=$1 AND user_id=$2")
        .bind(&uuid).bind(user_id).execute(&mut *tx).await.map_err(|e| market_db(e))?;
    tx.commit().await.map_err(|e| market_db(e))?;
    let _ = audit(
        &pool,
        "link_unlinked",
        Some(user_id),
        Some(&uuid),
        Some(&client_ip(&headers))
    ).await;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn rate_limit_claim_ip(
    State(pool): State<sqlx::PgPool>,
    request: Request,
    next: Next
) -> Response {
    rate_limit_request(
        &pool,
        "link_claim_ip",
        link_claim_ip_limit(),
        link_claim_ip_window_seconds(),
        request,
        next
    ).await
}
