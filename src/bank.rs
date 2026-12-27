//! Bank accounts.

use crate::*;

#[derive(serde::Deserialize)]
pub(crate) struct BankTransferRequest {
    pub(crate) uuid: String,
    pub(crate) amount: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct BankTransferResponse {
    pub(crate) pocket_coins: i64,
    pub(crate) bank_coins: i64,
}

pub(crate) async fn api_bank_deposit(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<BankTransferRequest>,
) -> Result<Json<BankTransferResponse>, StatusCode> {
    let uuid = input.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    if input.amount <= 0 || input.amount > 1_000_000_000_000 {
        return Err(StatusCode::BAD_REQUEST);
    }
    owns_player(&pool, user_id, &uuid).await?;

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;

    sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    let pocket: Option<i64> = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1 FOR UPDATE")
        .bind(&uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    let pocket = pocket.unwrap_or(0);
    if pocket < input.amount {
        return Err(StatusCode::CONFLICT);
    }

    coin_reason(&mut tx, "bank_deposit", &uuid).await?;
    let pocket_coins = debit_coins(&mut tx, &uuid, input.amount).await?;
    let bank_coins = credit_bank_coins(&mut tx, user_id, input.amount).await?;
    record_bank_ledger(&mut tx, user_id, Some(&uuid), input.amount, bank_coins, "web_deposit").await?;

    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(Json(BankTransferResponse { pocket_coins, bank_coins }))
}

pub(crate) async fn api_bank_withdraw(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<BankTransferRequest>,
) -> Result<Json<BankTransferResponse>, StatusCode> {
    let uuid = input.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    if input.amount <= 0 || input.amount > 1_000_000_000_000 {
        return Err(StatusCode::BAD_REQUEST);
    }
    owns_player(&pool, user_id, &uuid).await?;

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;

    let bank: Option<i64> = sqlx::query_scalar("SELECT bank_coins FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    let bank = bank.unwrap_or(0);
    if bank < input.amount {
        return Err(StatusCode::CONFLICT);
    }

    let username: String = sqlx::query_scalar("SELECT username FROM minecraft_accounts WHERE uuid = $1")
        .bind(&uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?
        .unwrap_or_else(|| "Player".to_string());

    sqlx::query("INSERT INTO player_stats (uuid, username, coins) VALUES ($1, $2, 0) ON CONFLICT (uuid) DO NOTHING")
        .bind(&uuid)
        .bind(&username)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    coin_reason(&mut tx, "bank_withdraw", &uuid).await?;
    let bank_coins = debit_bank_coins(&mut tx, user_id, input.amount).await?;
    let pocket_coins = credit_coins(&mut tx, &uuid, input.amount).await?;
    record_bank_ledger(&mut tx, user_id, Some(&uuid), -input.amount, bank_coins, "web_withdraw").await?;

    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(Json(BankTransferResponse { pocket_coins, bank_coins }))
}

#[derive(serde::Serialize)]
pub(crate) struct BankLedgerEntryView {
    pub(crate) id: i64,
    pub(crate) player_uuid: Option<String>,
    pub(crate) delta: i64,
    pub(crate) balance: i64,
    pub(crate) reason: String,
    pub(crate) created_at: String,
}

pub(crate) async fn api_bank_ledger(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<Vec<BankLedgerEntryView>>, StatusCode> {
    let rows = sqlx::query(
        "SELECT id, player_uuid, delta, balance, reason, created_at::text AS created_at
           FROM bank_ledger
          WHERE user_id = $1
          ORDER BY id DESC
          LIMIT 50"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut entries = Vec::with_capacity(rows.len());
    for row in rows {
        entries.push(BankLedgerEntryView {
            id: row.try_get("id").map_err(|e| internal_error(e))?,
            player_uuid: row.try_get("player_uuid").ok(),
            delta: row.try_get("delta").map_err(|e| internal_error(e))?,
            balance: row.try_get("balance").map_err(|e| internal_error(e))?,
            reason: row.try_get("reason").map_err(|e| internal_error(e))?,
            created_at: row.try_get("created_at").map_err(|e| internal_error(e))?,
        });
    }
    Ok(Json(entries))
}

#[derive(serde::Deserialize)]
pub(crate) struct EconomyHistoryQuery {
    pub(crate) limit: Option<i64>,
    pub(crate) ledger: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct EconomyHistoryEntry {
    pub(crate) id: String,
    pub(crate) ledger: String,
    pub(crate) account_name: String,
    pub(crate) delta: i64,
    pub(crate) balance: i64,
    pub(crate) reason: String,
    pub(crate) reference: String,
    pub(crate) created_at: String,
}

pub(crate) async fn economy_history(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<EconomyHistoryQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    let limit = query.limit.unwrap_or(50).clamp(1, 100);
    let ledger_filter = match query.ledger.as_deref().map(str::trim) {
        Some("pocket") => "pocket",
        Some("bank") => "bank",
        _ => "all",
    };

    let rows = sqlx::query(
        "SELECT ledger, row_id, account_name, delta, balance, reason, reference, created_at
           FROM (
             SELECT 'pocket' AS ledger,
                    cl.id AS row_id,
                    COALESCE(ps.username, ma.username, cl.uuid) AS account_name,
                    cl.delta,
                    cl.balance,
                    cl.reason,
                    cl.reference,
                    to_char(cl.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS created_at,
                    cl.created_at AS sort_ts
               FROM coin_ledger cl
               JOIN minecraft_accounts ma ON ma.uuid = cl.uuid AND ma.user_id = $1
               LEFT JOIN player_stats ps ON ps.uuid = cl.uuid
             UNION ALL
             SELECT 'bank' AS ledger,
                    bl.id AS row_id,
                    COALESCE(ma.username, u.displayed_nickname, u.login_displayed, 'Web Bank') AS account_name,
                    bl.delta,
                    bl.balance,
                    bl.reason,
                    '' AS reference,
                    to_char(bl.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS created_at,
                    bl.created_at AS sort_ts
               FROM bank_ledger bl
               LEFT JOIN users u ON u.id = bl.user_id
               LEFT JOIN minecraft_accounts ma ON ma.uuid = bl.player_uuid
              WHERE bl.user_id = $1
           ) t
          WHERE ($2 = 'all' OR ledger = $2)
          ORDER BY sort_ts DESC, row_id DESC
          LIMIT $3",
    )
    .bind(user_id)
    .bind(ledger_filter)
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut entries = Vec::with_capacity(rows.len());
    for row in rows {
        let ledger: String = row.try_get("ledger").map_err(|e| internal_error(e))?;
        let row_id: i64 = row.try_get("row_id").map_err(|e| internal_error(e))?;
        entries.push(EconomyHistoryEntry {
            id: format!("{ledger}-{row_id}"),
            ledger,
            account_name: row.try_get("account_name").map_err(|e| internal_error(e))?,
            delta: row.try_get("delta").map_err(|e| internal_error(e))?,
            balance: row.try_get("balance").map_err(|e| internal_error(e))?,
            reason: row.try_get("reason").map_err(|e| internal_error(e))?,
            reference: row.try_get("reference").unwrap_or_default(),
            created_at: row.try_get("created_at").map_err(|e| internal_error(e))?,
        });
    }

    Ok(([(header::CACHE_CONTROL, "no-store")], Json(entries)))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalBankStatusRequest {
    pub(crate) uuid: String,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalBankStatusResponse {
    pub(crate) linked: bool,
    pub(crate) pocket_coins: i64,
    pub(crate) bank_coins: i64,
    pub(crate) username: Option<String>,
}

pub(crate) async fn internal_bank_status(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<InternalBankStatusRequest>,
) -> Result<Json<InternalBankStatusResponse>, StatusCode> {
    require_service_token(&headers)?;
    let uuid = input.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let row = sqlx::query(
        "SELECT ma.username, u.bank_coins, COALESCE(ps.coins, 0) AS pocket_coins
           FROM minecraft_accounts ma
           JOIN users u ON u.id = ma.user_id
           LEFT JOIN player_stats ps ON ps.uuid = ma.uuid
          WHERE ma.uuid = $1"
    )
    .bind(&uuid)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    match row {
        Some(r) => {
            let username: String = r.try_get("username").unwrap_or_default();
            let bank_coins: i64 = r.try_get("bank_coins").unwrap_or(0);
            let pocket_coins: i64 = r.try_get("pocket_coins").unwrap_or(0);
            Ok(Json(InternalBankStatusResponse {
                linked: true,
                pocket_coins,
                bank_coins,
                username: Some(username),
            }))
        }
        None => {
            let pocket_coins: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1")
                .bind(&uuid)
                .fetch_optional(&pool)
                .await
                .map_err(|e| internal_error(e))?
                .unwrap_or(0);
            Ok(Json(InternalBankStatusResponse {
                linked: false,
                pocket_coins,
                bank_coins: 0,
                username: None,
            }))
        }
    }
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalBankActionRequest {
    pub(crate) uuid: String,
    pub(crate) action: String, // "deposit" or "withdraw"
    pub(crate) amount: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalBankActionResponse {
    pub(crate) success: bool,
    pub(crate) message: String,
    pub(crate) pocket_coins: i64,
    pub(crate) bank_coins: i64,
}

pub(crate) async fn internal_bank_action(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<InternalBankActionRequest>,
) -> Result<Json<InternalBankActionResponse>, StatusCode> {
    require_service_token(&headers)?;
    let uuid = input.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    if input.amount <= 0 || input.amount > 1_000_000_000_000 {
        return Ok(Json(InternalBankActionResponse {
            success: false,
            message: "Amount must be between 1 and 1,000,000,000,000.".into(),
            pocket_coins: 0,
            bank_coins: 0,
        }));
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;

    let account = sqlx::query(
        "SELECT ma.user_id, ma.username, u.bank_coins, COALESCE(ps.coins, 0) AS pocket_coins
           FROM minecraft_accounts ma
           JOIN users u ON u.id = ma.user_id
           LEFT JOIN player_stats ps ON ps.uuid = ma.uuid
          WHERE ma.uuid = $1
          FOR UPDATE OF ma, u"
    )
    .bind(&uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let Some(acc) = account else {
        return Ok(Json(InternalBankActionResponse {
            success: false,
            message: "This Minecraft account is not linked to any web account. Use /website link <code> first!".into(),
            pocket_coins: 0,
            bank_coins: 0,
        }));
    };

    let user_id: i64 = acc.try_get("user_id").map_err(|e| internal_error(e))?;
    let username: String = acc.try_get("username").unwrap_or_else(|_| "Player".to_string());
    let current_bank: i64 = acc.try_get("bank_coins").unwrap_or(0);
    let current_pocket: i64 = acc.try_get("pocket_coins").unwrap_or(0);

    let action = input.action.trim().to_lowercase();
    if action == "deposit" {
        if current_pocket < input.amount {
            return Ok(Json(InternalBankActionResponse {
                success: false,
                message: format!("Insufficient pocket money. You have {} coins in your pocket.", current_pocket),
                pocket_coins: current_pocket,
                bank_coins: current_bank,
            }));
        }
        coin_reason(&mut tx, "bank_deposit", &uuid).await?;
        let new_pocket = debit_coins(&mut tx, &uuid, input.amount).await?;
        let new_bank = credit_bank_coins(&mut tx, user_id, input.amount).await?;
        record_bank_ledger(&mut tx, user_id, Some(&uuid), input.amount, new_bank, "in_game_deposit").await?;
        tx.commit().await.map_err(|e| internal_error(e))?;
        Ok(Json(InternalBankActionResponse {
            success: true,
            message: format!("Deposited {} coins to your Web Bank account.", input.amount),
            pocket_coins: new_pocket,
            bank_coins: new_bank,
        }))
    } else if action == "withdraw" {
        if current_bank < input.amount {
            return Ok(Json(InternalBankActionResponse {
                success: false,
                message: format!("Insufficient bank balance. You have {} coins in your Web Bank.", current_bank),
                pocket_coins: current_pocket,
                bank_coins: current_bank,
            }));
        }
        sqlx::query("INSERT INTO player_stats (uuid, username, coins) VALUES ($1, $2, 0) ON CONFLICT (uuid) DO NOTHING")
            .bind(&uuid)
            .bind(&username)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

        coin_reason(&mut tx, "bank_withdraw", &uuid).await?;
        let new_bank = debit_bank_coins(&mut tx, user_id, input.amount).await?;
        let new_pocket = credit_coins(&mut tx, &uuid, input.amount).await?;
        record_bank_ledger(&mut tx, user_id, Some(&uuid), -input.amount, new_bank, "in_game_withdraw").await?;
        tx.commit().await.map_err(|e| internal_error(e))?;
        Ok(Json(InternalBankActionResponse {
            success: true,
            message: format!("Withdrew {} coins to your pocket money.", input.amount),
            pocket_coins: new_pocket,
            bank_coins: new_bank,
        }))
    } else {
        Err(StatusCode::BAD_REQUEST)
    }
}

#[derive(serde::Deserialize)]
pub(crate) struct SetClanRelationRequest {
    pub(crate) target_tag: String,
    pub(crate) status: String, // "ally", "truce", "war", "neutral"
}

pub(crate) async fn set_clan_relation(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(body): Json<SetClanRelationRequest>,
) -> Result<StatusCode, StatusCode> {
    let status = body.status.trim().to_lowercase();
    if status != "ally" && status != "truce" && status != "war" && status != "neutral" {
        return Err(StatusCode::BAD_REQUEST);
    }
    let target_tag = body.target_tag.trim().to_uppercase();

    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let caller_mem = sqlx::query(
        "SELECT clan_id::text AS clan_id, role FROM clan_members WHERE uuid = ANY($1::text[])"
    )
    .bind(&linked)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let my_clan_id = match caller_mem {
        Some(m) => {
            let r: String = m.get("role");
            if r != "leader" && r != "officer" {
                return Err(StatusCode::FORBIDDEN);
            }
            m.get::<String, _>("clan_id")
        }
        None => return Err(StatusCode::FORBIDDEN),
    };

    let target_clan_id: Option<String> = sqlx::query_scalar(
        "SELECT id::text FROM clans WHERE tag = $1"
    )
    .bind(&target_tag)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let target_clan_id = match target_clan_id {
        Some(id) => id,
        None => return Err(StatusCode::NOT_FOUND),
    };

    if my_clan_id == target_clan_id {
        return Err(StatusCode::BAD_REQUEST);
    }

    let (c1, c2) = if my_clan_id < target_clan_id {
        (&my_clan_id, &target_clan_id)
    } else {
        (&target_clan_id, &my_clan_id)
    };

    if status == "neutral" {
        sqlx::query("DELETE FROM clan_relations WHERE clan_id_1 = $1::uuid AND clan_id_2 = $2::uuid")
            .bind(c1)
            .bind(c2)
            .execute(&pool)
            .await
            .map_err(|e| internal_error(e))?;
        sqlx::query(
            "DELETE FROM clan_war_requests
             WHERE (challenger_clan_id = $1::uuid AND target_clan_id = $2::uuid)
                OR (challenger_clan_id = $2::uuid AND target_clan_id = $1::uuid)"
        )
        .bind(&my_clan_id)
        .bind(&target_clan_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    } else if status == "war" {
        // Mutual opt-in: if the target clan already challenged us, accept and activate the war!
        let reverse_pending: Option<String> = sqlx::query_scalar(
            "SELECT id::text FROM clan_war_requests
             WHERE challenger_clan_id = $1::uuid AND target_clan_id = $2::uuid AND status = 'pending'"
        )
        .bind(&target_clan_id)
        .bind(&my_clan_id)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?;

        if let Some(req_id) = reverse_pending {
            let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
            sqlx::query("UPDATE clan_war_requests SET status = 'accepted' WHERE id = $1::uuid")
                .bind(&req_id)
                .execute(&mut *tx)
                .await
                .map_err(|e| internal_error(e))?;
            sqlx::query(
                "INSERT INTO clan_relations (clan_id_1, clan_id_2, status, initiated_by)
                 VALUES ($1::uuid, $2::uuid, 'war', $3::uuid)
                 ON CONFLICT (clan_id_1, clan_id_2) DO UPDATE SET status = 'war', initiated_by = EXCLUDED.initiated_by"
            )
            .bind(c1)
            .bind(c2)
            .bind(&target_clan_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;
            tx.commit().await.map_err(|e| internal_error(e))?;
            return Ok(StatusCode::OK);
        }

        sqlx::query(
            "INSERT INTO clan_war_requests (challenger_clan_id, target_clan_id, status, created_at)
             VALUES ($1::uuid, $2::uuid, 'pending', now())
             ON CONFLICT (challenger_clan_id, target_clan_id)
             DO UPDATE SET status = 'pending', created_at = now()"
        )
        .bind(&my_clan_id)
        .bind(&target_clan_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
        return Ok(StatusCode::ACCEPTED);
    } else {
        sqlx::query(
            "INSERT INTO clan_relations (clan_id_1, clan_id_2, status, initiated_by)
             VALUES ($1::uuid, $2::uuid, $3, $4::uuid)
             ON CONFLICT (clan_id_1, clan_id_2) DO UPDATE SET status = EXCLUDED.status, initiated_by = EXCLUDED.initiated_by"
        )
        .bind(c1)
        .bind(c2)
        .bind(&status)
        .bind(&my_clan_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
        sqlx::query(
            "DELETE FROM clan_war_requests
             WHERE (challenger_clan_id = $1::uuid AND target_clan_id = $2::uuid)
                OR (challenger_clan_id = $2::uuid AND target_clan_id = $1::uuid)"
        )
        .bind(&my_clan_id)
        .bind(&target_clan_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    }

    Ok(StatusCode::OK)
}

// Internal plugin sync endpoint for clans
#[derive(serde::Serialize)]
pub(crate) struct InternalClanSyncDto {
    pub(crate) id: String,
    pub(crate) tag: String,
    pub(crate) name: String,
    pub(crate) leader_uuid: String,
    pub(crate) coins: i64,
    pub(crate) friendly_fire: bool,
    pub(crate) home: Option<ClanHomeView>,
    pub(crate) members: Vec<InternalClanMemberDto>,
    pub(crate) allies: Vec<String>,
    pub(crate) truces: Vec<String>,
    pub(crate) wars: Vec<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalClanMemberDto {
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) role: String,
}

pub(crate) async fn internal_clans_sync(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<InternalClanSyncDto>>, StatusCode> {
    require_service_token(&headers)?;

    let clan_rows = sqlx::query(
        "SELECT id::text AS id, tag, name, leader_uuid, coins, friendly_fire,
                home_world, home_x, home_y, home_z, home_yaw, home_pitch
         FROM clans
         ORDER BY id ASC"
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let member_rows = sqlx::query(
        "SELECT clan_id::text AS clan_id, uuid, username, role FROM clan_members"
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut members_by_clan: std::collections::HashMap<String, Vec<InternalClanMemberDto>> = std::collections::HashMap::new();
    for mr in member_rows {
        let cid: String = mr.get("clan_id");
        members_by_clan.entry(cid).or_default().push(InternalClanMemberDto {
            uuid: mr.get("uuid"),
            username: mr.get("username"),
            role: mr.get("role"),
        });
    }

    let rel_rows = sqlx::query(
        "SELECT cr.clan_id_1::text AS c1, cr.clan_id_2::text AS c2, cr.status,
                cl1.tag AS t1, cl2.tag AS t2
         FROM clan_relations cr
         JOIN clans cl1 ON cl1.id = cr.clan_id_1
         JOIN clans cl2 ON cl2.id = cr.clan_id_2"
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut allies_map: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();
    let mut truces_map: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();
    let mut wars_map: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();

    for r in rel_rows {
        let c1: String = r.get("c1");
        let c2: String = r.get("c2");
        let t1: String = r.get("t1");
        let t2: String = r.get("t2");
        let status: String = r.get("status");

        match status.as_str() {
            "ally" => {
                allies_map.entry(c1.clone()).or_default().push(t2.clone());
                allies_map.entry(c2).or_default().push(t1);
            }
            "truce" => {
                truces_map.entry(c1.clone()).or_default().push(t2.clone());
                truces_map.entry(c2).or_default().push(t1);
            }
            "war" => {
                wars_map.entry(c1.clone()).or_default().push(t2.clone());
                wars_map.entry(c2).or_default().push(t1);
            }
            _ => {}
        }
    }

    let mut list = Vec::with_capacity(clan_rows.len());
    for r in clan_rows {
        let id: String = r.get("id");
        let home: Option<ClanHomeView> = match (
            r.get::<Option<String>, _>("home_world"),
            r.get::<Option<f64>, _>("home_x"),
            r.get::<Option<f64>, _>("home_y"),
            r.get::<Option<f64>, _>("home_z"),
        ) {
            (Some(world), Some(x), Some(y), Some(z)) => Some(ClanHomeView {
                world,
                x,
                y,
                z,
                yaw: r.get::<Option<f32>, _>("home_yaw").unwrap_or(0.0),
                pitch: r.get::<Option<f32>, _>("home_pitch").unwrap_or(0.0),
            }),
            _ => None,
        };

        list.push(InternalClanSyncDto {
            id: id.clone(),
            tag: r.get("tag"),
            name: r.get("name"),
            leader_uuid: r.get("leader_uuid"),
            coins: r.get("coins"),
            friendly_fire: r.get("friendly_fire"),
            home,
            members: members_by_clan.remove(&id).unwrap_or_default(),
            allies: allies_map.remove(&id).unwrap_or_default(),
            truces: truces_map.remove(&id).unwrap_or_default(),
            wars: wars_map.remove(&id).unwrap_or_default(),
        });
    }

    Ok(Json(list))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalClanActionRequest {
    pub(crate) action: String,
    pub(crate) player_uuid: String,
    pub(crate) player_username: String,
    pub(crate) tag: Option<String>,
    pub(crate) name: Option<String>,
    pub(crate) target_username: Option<String>,
    pub(crate) target_tag: Option<String>,
    pub(crate) status: Option<String>,
    pub(crate) amount: Option<i64>,
    pub(crate) home_world: Option<String>,
    pub(crate) home_x: Option<f64>,
    pub(crate) home_y: Option<f64>,
    pub(crate) home_z: Option<f64>,
    pub(crate) home_yaw: Option<f32>,
    pub(crate) home_pitch: Option<f32>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalClanActionResponse {
    pub(crate) success: bool,
    pub(crate) message: String,
}

pub(crate) async fn internal_clan_action(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<InternalClanActionRequest>,
) -> Result<Json<InternalClanActionResponse>, StatusCode> {
    require_service_token(&headers)?;

    let player_uuid = body.player_uuid.trim();
    let player_username = body.player_username.trim();

    match body.action.as_str() {
        "create" => {
            let tag = body.tag.as_deref().unwrap_or("").trim().to_uppercase();
            let name = body.name.as_deref().unwrap_or("").trim().to_string();

            if !is_valid_clan_tag(&tag) {
                return Ok(Json(InternalClanActionResponse {
                    success: false,
                    message: "Tag must be 2-6 alphanumeric characters (e.g. TITAN).".to_string(),
                }));
            }
            if !is_valid_clan_name(&name) {
                return Ok(Json(InternalClanActionResponse {
                    success: false,
                    message: "Name must be 3-24 characters.".to_string(),
                }));
            }

            let already_in: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM clan_members WHERE uuid = $1)"
            )
            .bind(player_uuid)
            .fetch_one(&pool)
            .await
            .map_err(|e| internal_error(e))?;

            if already_in {
                return Ok(Json(InternalClanActionResponse {
                    success: false,
                    message: "You are already in a clan. Leave your clan before creating a new one.".to_string(),
                }));
            }

            let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
            let clan_id_opt: Option<String> = sqlx::query_scalar(
                "INSERT INTO clans (tag, name, leader_uuid, leader_username, coins)
                 VALUES ($1, $2, $3, $4, 0)
                 ON CONFLICT DO NOTHING
                 RETURNING id::text"
            )
            .bind(&tag)
            .bind(&name)
            .bind(player_uuid)
            .bind(player_username)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

            let clan_id = match clan_id_opt {
                Some(id) => id,
                None => {
                    return Ok(Json(InternalClanActionResponse {
                        success: false,
                        message: "A clan with that tag or name already exists!".to_string(),
                    }));
                }
            };

            sqlx::query(
                "INSERT INTO clan_members (clan_id, uuid, username, role)
                 VALUES ($1::uuid, $2, $3, 'leader')"
            )
            .bind(&clan_id)
            .bind(player_uuid)
            .bind(player_username)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

            tx.commit().await.map_err(|e| internal_error(e))?;

            Ok(Json(InternalClanActionResponse {
                success: true,
                message: format!("Clan [{tag}] {name} created successfully! You are the Clan Leader."),
            }))
        }

        "sethome" => {
            if body.home_world.as_deref() == Some("mine_world") {
                return Ok(Json(InternalClanActionResponse {
                    success: false,
                    message: "You cannot set a clan home inside the Mining Dimension.".to_string(),
                }));
            }
            let caller_mem = sqlx::query(
                "SELECT clan_id::text AS clan_id, role FROM clan_members WHERE uuid = $1"
            )
            .bind(player_uuid)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?;

            let clan_id = match caller_mem {
                Some(m) => {
                    let role: String = m.get("role");
                    if role != "leader" && role != "officer" {
                        return Ok(Json(InternalClanActionResponse {
                            success: false,
                            message: "Only clan leaders and officers can set the clan home.".to_string(),
                        }));
                    }
                    m.get::<String, _>("clan_id")
                }
                None => {
                    return Ok(Json(InternalClanActionResponse {
                        success: false,
                        message: "You are not in a clan.".to_string(),
                    }));
                }
            };

            sqlx::query(
                "UPDATE clans SET home_world = $2, home_x = $3, home_y = $4, home_z = $5, home_yaw = $6, home_pitch = $7, updated_at = now()
                 WHERE id = $1::uuid"
            )
            .bind(&clan_id)
            .bind(&body.home_world)
            .bind(body.home_x)
            .bind(body.home_y)
            .bind(body.home_z)
            .bind(body.home_yaw)
            .bind(body.home_pitch)
            .execute(&pool)
            .await
            .map_err(|e| internal_error(e))?;

            Ok(Json(InternalClanActionResponse {
                success: true,
                message: "Clan home set to your current location.".to_string(),
            }))
        }

        "invite" => {
            let target_name = body.target_username.as_deref().unwrap_or("").trim();
            if !is_minecraft_username(target_name) {
                return Ok(Json(InternalClanActionResponse {
                    success: false,
                    message: "Invalid target player username.".to_string(),
                }));
            }
            let caller_mem = sqlx::query(
                "SELECT cm.clan_id::text AS clan_id, cm.role, c.tag
                 FROM clan_members cm
                 JOIN clans c ON c.id = cm.clan_id
                 WHERE cm.uuid = $1"
            )
            .bind(player_uuid)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?;

            let (clan_id, clan_tag) = match caller_mem {
                Some(m) => {
                    let r: String = m.get("role");
                    if r != "leader" && r != "officer" {
                        return Ok(Json(InternalClanActionResponse {
                            success: false,
                            message: "Only clan leaders and officers can invite members.".to_string(),
                        }));
                    }
                    (m.get::<String, _>("clan_id"), m.get::<String, _>("tag"))
                }
                None => {
                    return Ok(Json(InternalClanActionResponse {
                        success: false,
                        message: "You are not in a clan.".to_string(),
                    }));
                }
            };

            let target_uuid: Option<String> = sqlx::query_scalar(
                "SELECT uuid FROM minecraft_accounts WHERE lower(username) = lower($1)
                 UNION
                 SELECT uuid FROM player_stats WHERE lower(username) = lower($1)
                 LIMIT 1"
            )
            .bind(target_name)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?;

            let target_uuid = match target_uuid {
                Some(u) => u,
                None => {
                    return Ok(Json(InternalClanActionResponse {
                        success: false,
                        message: format!("Player '{target_name}' not found."),
                    }));
                }
            };

            let already_in: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM clan_members WHERE uuid = $1)"
            )
            .bind(&target_uuid)
            .fetch_one(&pool)
            .await
            .map_err(|e| internal_error(e))?;

            if already_in {
                return Ok(Json(InternalClanActionResponse {
                    success: false,
                    message: format!("Player '{target_name}' is already in a clan!"),
                }));
            }

            sqlx::query(
                "INSERT INTO clan_invites (clan_id, inviter_uuid, invited_uuid, invited_username)
                 VALUES ($1::uuid, $2, $3, $4)
                 ON CONFLICT (clan_id, invited_uuid) DO UPDATE SET created_at = now(), expires_at = now() + interval '1 day'"
            )
            .bind(&clan_id)
            .bind(player_uuid)
            .bind(&target_uuid)
            .bind(target_name)
            .execute(&pool)
            .await
            .map_err(|e| internal_error(e))?;

            if let Some((target_user_id, target_loc)) =
                resolve_user_id_and_locale_by_uuid(&pool, &target_uuid).await
            {
                let (title, msg) = if target_loc == "en" {
                    (
                        "Clan invitation received",
                        format!("You were invited to join clan [{clan_tag}]."),
                    )
                } else {
                    (
                        "Приглашение в клан",
                        format!("Вас пригласили в клан [{clan_tag}]."),
                    )
                };
                insert_user_notification(&pool, target_user_id, "clan", title, &msg, Some("clan"))
                    .await;
            }

            Ok(Json(InternalClanActionResponse {
                success: true,
                message: format!("Invited {target_name} to [{clan_tag}]. They can join with /clan join {clan_tag}"),
            }))
        }

        "join" => {
            let target_tag = body.target_tag.as_deref().unwrap_or("").trim().to_uppercase();
            if target_tag.is_empty() {
                return Ok(Json(InternalClanActionResponse {
                    success: false,
                    message: "Usage: /clan join <TAG>".to_string(),
                }));
            }

            let already_in: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM clan_members WHERE uuid = $1)"
            )
            .bind(player_uuid)
            .fetch_one(&pool)
            .await
            .map_err(|e| internal_error(e))?;

            if already_in {
                return Ok(Json(InternalClanActionResponse {
                    success: false,
                    message: "You are already in a clan! Leave your current clan first.".to_string(),
                }));
            }

            let inv_row = sqlx::query(
                "SELECT ci.id::text AS id, ci.clan_id::text AS clan_id, c.tag
                 FROM clan_invites ci
                 JOIN clans c ON c.id = ci.clan_id
                 WHERE c.tag = $1 AND ci.invited_uuid = $2 AND ci.expires_at > now()"
            )
            .bind(&target_tag)
            .bind(player_uuid)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?;

            let (invite_id, clan_id, clan_tag) = match inv_row {
                Some(r) => (r.get::<String, _>("id"), r.get::<String, _>("clan_id"), r.get::<String, _>("tag")),
                None => {
                    return Ok(Json(InternalClanActionResponse {
                        success: false,
                        message: format!("You do not have a pending invitation to clan [{target_tag}]."),
                    }));
                }
            };

            let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
            sqlx::query(
                "INSERT INTO clan_members (clan_id, uuid, username, role)
                 VALUES ($1::uuid, $2, $3, 'member')"
            )
            .bind(&clan_id)
            .bind(player_uuid)
            .bind(player_username)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

            sqlx::query("DELETE FROM clan_invites WHERE id = $1::uuid")
                .bind(&invite_id)
                .execute(&mut *tx)
                .await
                .map_err(|e| internal_error(e))?;

            tx.commit().await.map_err(|e| internal_error(e))?;

            Ok(Json(InternalClanActionResponse {
                success: true,
                message: format!("You have joined clan [{clan_tag}]!"),
            }))
        }

        "relation" => {
            let target_tag = body.target_tag.as_deref().unwrap_or("").trim().to_uppercase();
            let status = body.status.as_deref().unwrap_or("").trim().to_lowercase();
            if status != "ally" && status != "truce" && status != "war" && status != "neutral" {
                return Ok(Json(InternalClanActionResponse {
                    success: false,
                    message: "Relation must be 'ally', 'truce', 'war', or 'neutral'.".to_string(),
                }));
            }

            let caller_mem = sqlx::query(
                "SELECT clan_id::text AS clan_id, role FROM clan_members WHERE uuid = $1"
            )
            .bind(player_uuid)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?;

            let my_clan_id = match caller_mem {
                Some(m) => {
                    let r: String = m.get("role");
                    if r != "leader" && r != "officer" {
                        return Ok(Json(InternalClanActionResponse {
                            success: false,
                            message: "Only clan leaders and officers can manage diplomatic relations.".to_string(),
                        }));
                    }
                    m.get::<String, _>("clan_id")
                }
                None => {
                    return Ok(Json(InternalClanActionResponse {
                        success: false,
                        message: "You are not in a clan.".to_string(),
                    }));
                }
            };

            let target_clan_id: Option<String> = sqlx::query_scalar(
                "SELECT id::text FROM clans WHERE tag = $1"
            )
            .bind(&target_tag)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?;

            let target_clan_id = match target_clan_id {
                Some(id) => id,
                None => {
                    return Ok(Json(InternalClanActionResponse {
                        success: false,
                        message: format!("Clan [{target_tag}] does not exist."),
                    }));
                }
            };

            if my_clan_id == target_clan_id {
                return Ok(Json(InternalClanActionResponse {
                    success: false,
                    message: "You cannot set a relation with your own clan!".to_string(),
                }));
            }

            let (c1, c2) = if my_clan_id < target_clan_id {
                (&my_clan_id, &target_clan_id)
            } else {
                (&target_clan_id, &my_clan_id)
            };

            if status == "neutral" {
                sqlx::query("DELETE FROM clan_relations WHERE clan_id_1 = $1::uuid AND clan_id_2 = $2::uuid")
                    .bind(c1)
                    .bind(c2)
                    .execute(&pool)
                    .await
                    .map_err(|e| internal_error(e))?;
            } else {
                sqlx::query(
                    "INSERT INTO clan_relations (clan_id_1, clan_id_2, status, initiated_by)
                     VALUES ($1::uuid, $2::uuid, $3, $4::uuid)
                     ON CONFLICT (clan_id_1, clan_id_2) DO UPDATE SET status = EXCLUDED.status, initiated_by = EXCLUDED.initiated_by"
                )
                .bind(c1)
                .bind(c2)
                .bind(&status)
                .bind(&my_clan_id)
                .execute(&pool)
                .await
                .map_err(|e| internal_error(e))?;
            }

            Ok(Json(InternalClanActionResponse {
                success: true,
                message: format!("Diplomatic relation with [{target_tag}] set to {status}."),
            }))
        }

        "deposit" => {
            let amount = body.amount.unwrap_or(0);
            if amount <= 0 {
                return Ok(Json(InternalClanActionResponse {
                    success: false,
                    message: "Amount must be greater than 0.".to_string(),
                }));
            }

            let caller_mem = sqlx::query(
                "SELECT clan_id::text AS clan_id, c.tag FROM clan_members cm JOIN clans c ON c.id = cm.clan_id WHERE cm.uuid = $1"
            )
            .bind(player_uuid)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?;

            let (clan_id, clan_tag) = match caller_mem {
                Some(m) => (m.get::<String, _>("clan_id"), m.get::<String, _>("tag")),
                None => {
                    return Ok(Json(InternalClanActionResponse {
                        success: false,
                        message: "You are not in a clan.".to_string(),
                    }));
                }
            };

            let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
            lock_economy(&mut tx).await?;
            grant_starter(&mut tx, player_uuid, player_username).await?;

            coin_reason(&mut tx, "clan_deposit", &clan_id).await?;
            let new_player_bal: Option<i64> = sqlx::query_scalar(
                "UPDATE player_stats SET coins = coins - $2 WHERE uuid = $1 AND coins >= $2 RETURNING coins"
            )
            .bind(player_uuid)
            .bind(amount)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

            if new_player_bal.is_none() {
                return Ok(Json(InternalClanActionResponse {
                    success: false,
                    message: format!("Insufficient balance! You need {amount} coins to deposit."),
                }));
            }

            let new_clan_bal: i64 = sqlx::query_scalar(
                "UPDATE clans SET coins = coins + $2, updated_at = now() WHERE id = $1::uuid RETURNING coins"
            )
            .bind(&clan_id)
            .bind(amount)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

            sqlx::query(
                "INSERT INTO clan_treasury_log (clan_id, player_uuid, player_username, action, amount, balance_after)
                 VALUES ($1::uuid, $2, $3, 'deposit', $4, $5)"
            )
            .bind(&clan_id)
            .bind(player_uuid)
            .bind(player_username)
            .bind(amount)
            .bind(new_clan_bal)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

            tx.commit().await.map_err(|e| internal_error(e))?;

            Ok(Json(InternalClanActionResponse {
                success: true,
                message: format!("Deposited {amount} coins into [{clan_tag}] clan bank! Treasury balance: {new_clan_bal} coins."),
            }))
        }

        "withdraw" => {
            let amount = body.amount.unwrap_or(0);
            if amount <= 0 {
                return Ok(Json(InternalClanActionResponse {
                    success: false,
                    message: "Amount must be greater than 0.".to_string(),
                }));
            }

            let caller_mem = sqlx::query(
                "SELECT cm.clan_id::text AS clan_id, cm.role, c.tag
                 FROM clan_members cm
                 JOIN clans c ON c.id = cm.clan_id
                 WHERE cm.uuid = $1"
            )
            .bind(player_uuid)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?;

            let (clan_id, clan_tag) = match caller_mem {
                Some(m) => {
                    let r: String = m.get("role");
                    if r != "leader" && r != "officer" {
                        return Ok(Json(InternalClanActionResponse {
                            success: false,
                            message: "Only clan leaders and officers can withdraw from the clan bank.".to_string(),
                        }));
                    }
                    (m.get::<String, _>("clan_id"), m.get::<String, _>("tag"))
                }
                None => {
                    return Ok(Json(InternalClanActionResponse {
                        success: false,
                        message: "You are not in a clan.".to_string(),
                    }));
                }
            };

            let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
            lock_economy(&mut tx).await?;
            grant_starter(&mut tx, player_uuid, player_username).await?;

            let new_clan_bal: Option<i64> = sqlx::query_scalar(
                "UPDATE clans SET coins = coins - $2, updated_at = now() WHERE id = $1::uuid AND coins >= $2 RETURNING coins"
            )
            .bind(&clan_id)
            .bind(amount)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

            let new_clan_bal = match new_clan_bal {
                Some(b) => b,
                None => {
                    return Ok(Json(InternalClanActionResponse {
                        success: false,
                        message: format!("Insufficient clan treasury funds! Cannot withdraw {amount} coins."),
                    }));
                }
            };

            coin_reason(&mut tx, "clan_withdraw", &clan_id).await?;
            credit_coins(&mut tx, player_uuid, amount).await?;

            sqlx::query(
                "INSERT INTO clan_treasury_log (clan_id, player_uuid, player_username, action, amount, balance_after)
                 VALUES ($1::uuid, $2, $3, 'withdraw', $4, $5)"
            )
            .bind(&clan_id)
            .bind(player_uuid)
            .bind(player_username)
            .bind(amount)
            .bind(new_clan_bal)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

            tx.commit().await.map_err(|e| internal_error(e))?;

            Ok(Json(InternalClanActionResponse {
                success: true,
                message: format!("Withdrew {amount} coins from [{clan_tag}] clan bank! Treasury balance: {new_clan_bal} coins."),
            }))
        }

        "leave" => {
            let caller_mem = sqlx::query(
                "SELECT clan_id::text AS clan_id, role FROM clan_members WHERE uuid = $1"
            )
            .bind(player_uuid)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?;

            let (clan_id, role) = match caller_mem {
                Some(m) => (m.get::<String, _>("clan_id"), m.get::<String, _>("role")),
                None => {
                    return Ok(Json(InternalClanActionResponse {
                        success: false,
                        message: "You are not in a clan.".to_string(),
                    }));
                }
            };

            if role == "leader" {
                let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
                lock_economy(&mut tx).await?;
                let clan_row = sqlx::query("SELECT coins, leader_username FROM clans WHERE id = $1::uuid FOR UPDATE")
                    .bind(&clan_id)
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(|e| internal_error(e))?;
                let Some(clan_row) = clan_row else {
                    return Ok(Json(InternalClanActionResponse {
                        success: false,
                        message: "Clan not found.".to_string(),
                    }));
                };
                let count: i64 = sqlx::query_scalar(
                    "SELECT count(*) FROM clan_members WHERE clan_id = $1::uuid"
                )
                .bind(&clan_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(|e| internal_error(e))?;

                if count > 1 {
                    return Ok(Json(InternalClanActionResponse {
                        success: false,
                        message: "As Clan Leader, promote another member to leader or type /clan disband before leaving.".to_string(),
                    }));
                } else {
                    let treasury: i64 = clan_row.get("coins");
                    let leader_username: String = clan_row.get("leader_username");
                    if treasury > 0 {
                        sqlx::query("INSERT INTO player_stats(uuid, username) VALUES($1, $2) ON CONFLICT (uuid) DO NOTHING")
                            .bind(player_uuid)
                            .bind(&leader_username)
                            .execute(&mut *tx)
                            .await
                            .map_err(|e| internal_error(e))?;
                        coin_reason(&mut tx, "clan_disband_refund", &clan_id).await?;
                        credit_coins(&mut tx, player_uuid, treasury).await?;
                    }
                    sqlx::query("DELETE FROM clans WHERE id = $1::uuid")
                        .bind(&clan_id)
                        .execute(&mut *tx)
                        .await
                        .map_err(|e| internal_error(e))?;
                    tx.commit().await.map_err(|e| internal_error(e))?;
                    return Ok(Json(InternalClanActionResponse {
                        success: true,
                        message: "You left and disbanded the clan.".to_string(),
                    }));
                }
            }

            sqlx::query("DELETE FROM clan_members WHERE clan_id = $1::uuid AND uuid = $2")
                .bind(&clan_id)
                .bind(player_uuid)
                .execute(&pool)
                .await
                .map_err(|e| internal_error(e))?;

            Ok(Json(InternalClanActionResponse {
                success: true,
                message: "You have left your clan.".to_string(),
            }))
        }

        "disband" => {
            let caller_mem = sqlx::query(
                "SELECT clan_id::text AS clan_id, role, c.tag
                 FROM clan_members cm
                 JOIN clans c ON c.id = cm.clan_id
                 WHERE cm.uuid = $1"
            )
            .bind(player_uuid)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?;

            let (clan_id, clan_tag) = match caller_mem {
                Some(m) => {
                    let r: String = m.get("role");
                    if r != "leader" {
                        return Ok(Json(InternalClanActionResponse {
                            success: false,
                            message: "Only the Clan Leader can disband the clan.".to_string(),
                        }));
                    }
                    (m.get::<String, _>("clan_id"), m.get::<String, _>("tag"))
                }
                None => {
                    return Ok(Json(InternalClanActionResponse {
                        success: false,
                        message: "You are not in a clan.".to_string(),
                    }));
                }
            };

            let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
            lock_economy(&mut tx).await?;
            let clan_row = sqlx::query("SELECT coins, leader_uuid, leader_username FROM clans WHERE id = $1::uuid FOR UPDATE")
                .bind(&clan_id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(|e| internal_error(e))?;
            if let Some(clan_row) = clan_row {
                let treasury: i64 = clan_row.get("coins");
                let leader_uuid: String = clan_row.get("leader_uuid");
                let leader_username: String = clan_row.get("leader_username");
                if treasury > 0 {
                    sqlx::query("INSERT INTO player_stats(uuid, username) VALUES($1, $2) ON CONFLICT (uuid) DO NOTHING")
                        .bind(&leader_uuid)
                        .bind(&leader_username)
                        .execute(&mut *tx)
                        .await
                        .map_err(|e| internal_error(e))?;
                    coin_reason(&mut tx, "clan_disband_refund", &clan_id).await?;
                    credit_coins(&mut tx, &leader_uuid, treasury).await?;
                }
                sqlx::query("DELETE FROM clans WHERE id = $1::uuid")
                    .bind(&clan_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| internal_error(e))?;
            }
            tx.commit().await.map_err(|e| internal_error(e))?;

            Ok(Json(InternalClanActionResponse {
                success: true,
                message: format!("Clan [{clan_tag}] has been disbanded."),
            }))
        }

        _ => Ok(Json(InternalClanActionResponse {
            success: false,
            message: "Unknown clan action.".to_string(),
        })),
    }
}
