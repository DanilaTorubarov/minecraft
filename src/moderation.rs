//! Admin console, kicks, bans and mutes.

use crate::*;

#[derive(serde::Deserialize)]
pub(crate) struct ConsoleLogsQuery {
    pub(crate) since_id: Option<u64>,
}

pub(crate) async fn admin_get_console_logs(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<ConsoleLogsQuery>,
) -> Result<Json<Vec<ConsoleLogEntry>>, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let state = GLOBAL_ADMIN_STATE.read().await;
    let logs: Vec<ConsoleLogEntry> = if let Some(since) = query.since_id {
        state.console_logs.iter().filter(|l| l.id > since).cloned().collect()
    } else {
        state.console_logs.iter().cloned().collect()
    };
    Ok(Json(logs))
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminConsoleExecuteRequest {
    pub(crate) command: String,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminConsoleExecuteResponse {
    pub(crate) request_id: String,
    pub(crate) output: Vec<String>,
    pub(crate) success: bool,
}

pub(crate) async fn admin_execute_console_command(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<AdminConsoleExecuteRequest>,
) -> Result<Json<AdminConsoleExecuteResponse>, StatusCode> {
    if !is_user_full_admin(&pool, user_id, &headers).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let cmd = input.command.trim().trim_start_matches('/').to_string();
    if cmd.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }

    let request_id = new_session_token()?;
    let ip = client_ip(&headers);

    let _ = sqlx::query(
        "INSERT INTO moderation_audit_log (admin_user_id, action, reason, detail)
         VALUES ($1, 'command', $2, $3)"
    )
    .bind(user_id)
    .bind(&cmd)
    .bind(serde_json::json!({ "command": cmd, "ip": ip }))
    .execute(&pool)
    .await;

    let _ = audit(&pool, "admin_console_command", Some(user_id), Some(&redact_command(&cmd)), Some(&ip)).await;

    {
        let mut state = GLOBAL_ADMIN_STATE.write().await;
        let id = state.next_log_id;
        state.next_log_id += 1;
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as i64;
        state.console_logs.push_back(ConsoleLogEntry {
            id,
            text: format!("> /{}", cmd),
            timestamp: ts,
        });
        state.pending_console_commands.push(PendingConsoleCommand {
            request_id: request_id.clone(),
            command: cmd.clone(),
        });
    }

    // Wait up to 2.5s for command output from Minecraft server
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_millis(2500) {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        let mut state = GLOBAL_ADMIN_STATE.write().await;
        if let Some((output, success, _)) = state.completed_commands.remove(&request_id) {
            return Ok(Json(AdminConsoleExecuteResponse {
                request_id,
                output,
                success,
            }));
        }
    }

    Ok(Json(AdminConsoleExecuteResponse {
        request_id,
        output: vec!["Command queued for execution.".to_string()],
        success: true,
    }))
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminElevateRequest {
    pub(crate) passphrase: String,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminElevateResponse {
    pub(crate) elevated: bool,
}

pub(crate) async fn admin_elevate_session(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<AdminElevateRequest>,
) -> Result<Json<AdminElevateResponse>, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    if !is_user_owner_eligible(&pool, user_id).await? {
        return Err(StatusCode::NOT_FOUND);
    }
    let ip = client_ip(&headers);
    let subject = format!("{ip}:{user_id}");
    if let Ok(Some(_retry_after)) = ip_limit_exceeded(&pool, "admin_elevate", 5, 900, &subject).await {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    let candidate = input.passphrase.trim();
    let expected_hash = match std::env::var("ADMIN_ELEVATION_HASH")
        .ok()
        .filter(|v| !v.trim().is_empty())
    {
        Some(value) => value,
        None => {
            #[cfg(test)]
            {
                DEFAULT_ADMIN_ELEVATION_HASH.to_owned()
            }
            #[cfg(not(test))]
            {
                return Err(StatusCode::NOT_FOUND);
            }
        }
    };

    let matched = PasswordHash::new(&expected_hash).is_ok_and(|parsed| {
        Argon2::default()
            .verify_password(candidate.as_bytes(), &parsed)
            .is_ok()
    });
    if !matched {
        let _ = audit(&pool, "admin_elevation_failed", Some(user_id), None, Some(&ip)).await;
        return Err(StatusCode::NOT_FOUND);
    }

    let token = session_token_from_headers(&headers).ok_or(StatusCode::UNAUTHORIZED)?;
    let token_hash = hash_token(&token);
    let mut map = GLOBAL_ELEVATED_SESSIONS.write().await;
    let now = std::time::Instant::now();
    map.retain(|_, exp| *exp > now);
    map.insert(token_hash, now + ADMIN_ELEVATION_TTL);
    drop(map);

    let _ = audit(
        &pool,
        "admin_session_elevated",
        Some(user_id),
        Some("Admin session unlocked"),
        Some(&ip),
    )
    .await;

    Ok(Json(AdminElevateResponse { elevated: true }))
}

pub(crate) async fn admin_drop_elevation(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<AdminElevateResponse>, StatusCode> {
    if let Some(token) = session_token_from_headers(&headers) {
        GLOBAL_ELEVATED_SESSIONS.write().await.remove(&hash_token(&token));
    }
    let _ = audit(&pool, "admin_elevation_dropped", Some(user_id), None, Some(&client_ip(&headers))).await;
    Ok(Json(AdminElevateResponse { elevated: false }))
}

#[derive(serde::Serialize)]
pub(crate) struct AdminConsoleHistoryEntry {
    pub(crate) id: String,
    pub(crate) admin_name: String,
    pub(crate) command: String,
    pub(crate) created_at: String,
}

pub(crate) async fn admin_get_console_history(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<Vec<AdminConsoleHistoryEntry>>, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }

    let rows = sqlx::query(
        "SELECT mal.id::text AS id,
                COALESCE(u.displayed_nickname, u.login_displayed, 'Admin') AS admin_name,
                COALESCE(mal.reason, '') AS command,
                to_char(mal.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS created_at
           FROM moderation_audit_log mal
           LEFT JOIN users u ON u.id = mal.admin_user_id
          WHERE mal.action = 'command'
          ORDER BY mal.created_at DESC
          LIMIT 100"
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut history = Vec::with_capacity(rows.len());
    for row in rows {
        history.push(AdminConsoleHistoryEntry {
            id: row.try_get("id").map_err(|e| internal_error(e))?,
            admin_name: row.try_get("admin_name").map_err(|e| internal_error(e))?,
            command: row.try_get("command").map_err(|e| internal_error(e))?,
            created_at: row.try_get("created_at").map_err(|e| internal_error(e))?,
        });
    }
    Ok(Json(history))
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminTransactionsQuery {
    pub(crate) limit: Option<i64>,
    pub(crate) only_admin: Option<bool>,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminTransactionEntry {
    pub(crate) id: String,
    pub(crate) ledger: String,
    pub(crate) target_name: String,
    pub(crate) delta: i64,
    pub(crate) balance: i64,
    pub(crate) reason: String,
    pub(crate) reference: String,
    pub(crate) is_admin_action: bool,
    pub(crate) is_admin_grant: bool,
    pub(crate) created_at: String,
}

pub(crate) async fn admin_get_transactions(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminTransactionsQuery>,
) -> Result<Json<Vec<AdminTransactionEntry>>, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }

    let limit = query.limit.unwrap_or(100).clamp(1, 200);
    let only_admin = query.only_admin.unwrap_or(false);

    let rows = sqlx::query(
        "SELECT ledger, row_id, target_name, delta, balance, reason, reference,
                to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS created_at
           FROM (
             SELECT 'pocket' AS ledger,
                    cl.id AS row_id,
                    COALESCE(ps.username, ma.username, cl.uuid) AS target_name,
                    cl.delta,
                    cl.balance,
                    cl.reason,
                    cl.reference,
                    cl.created_at
               FROM coin_ledger cl
               LEFT JOIN player_stats ps ON ps.uuid = cl.uuid
               LEFT JOIN minecraft_accounts ma ON ma.uuid = cl.uuid
             UNION ALL
             SELECT 'bank' AS ledger,
                    bl.id AS row_id,
                    COALESCE(ma.username, u.displayed_nickname, u.login_displayed, 'User #' || bl.user_id::text) AS target_name,
                    bl.delta,
                    bl.balance,
                    bl.reason,
                    '' AS reference,
                    bl.created_at
               FROM bank_ledger bl
               LEFT JOIN users u ON u.id = bl.user_id
               LEFT JOIN minecraft_accounts ma ON ma.uuid = bl.player_uuid
           ) t
          WHERE ($1 = false OR reason IN ('admin_balance_adjustment', 'administrative_adjustment', 'admin_adjustment'))
          ORDER BY created_at DESC, row_id DESC
          LIMIT $2"
    )
    .bind(only_admin)
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut entries = Vec::with_capacity(rows.len());
    for row in rows {
        let ledger: String = row.try_get("ledger").map_err(|e| internal_error(e))?;
        let row_id: i64 = row.try_get("row_id").map_err(|e| internal_error(e))?;
        let delta: i64 = row.try_get("delta").map_err(|e| internal_error(e))?;
        let reason: String = row.try_get("reason").map_err(|e| internal_error(e))?;
        let is_admin_action = matches!(
            reason.as_str(),
            "admin_balance_adjustment" | "administrative_adjustment" | "admin_adjustment"
        );
        let is_admin_grant = is_admin_action && delta > 0;
        entries.push(AdminTransactionEntry {
            id: format!("{ledger}-{row_id}"),
            ledger,
            target_name: row.try_get("target_name").map_err(|e| internal_error(e))?,
            delta,
            balance: row.try_get("balance").map_err(|e| internal_error(e))?,
            reason,
            reference: row.try_get("reference").unwrap_or_default(),
            is_admin_action,
            is_admin_grant,
            created_at: row.try_get("created_at").map_err(|e| internal_error(e))?,
        });
    }
    Ok(Json(entries))
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminKickRequest {
    pub(crate) username: String,
    pub(crate) uuid: Option<String>,
    pub(crate) reason: Option<String>,
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminTeleportRequest {
    pub(crate) target_username: String,
    pub(crate) destination_username: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminTeleportResponse {
    pub(crate) ok: bool,
    pub(crate) target_username: String,
    pub(crate) destination_username: String,
}

pub(crate) async fn admin_moderation_teleport(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<AdminTeleportRequest>,
) -> Result<Json<AdminTeleportResponse>, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let valid_mc_name = |name: &str| {
        !name.is_empty()
            && name.len() <= 32
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    let target = input.target_username.trim().to_string();
    if !valid_mc_name(&target) {
        return Err(StatusCode::BAD_REQUEST);
    }
    require_authority_over_player(&pool, &headers, user_id, None, &target, false).await?;
    let dest = if let Some(raw_dest) = input
        .destination_username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if !valid_mc_name(raw_dest) {
            return Err(StatusCode::BAD_REQUEST);
        }
        raw_dest.to_string()
    } else {
        let linked: Vec<String> = sqlx::query_scalar(
            "SELECT username FROM minecraft_accounts WHERE user_id = $1 ORDER BY linked_at ASC",
        )
        .bind(user_id)
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?;
        if linked.is_empty() {
            return Err(StatusCode::BAD_REQUEST);
        }
        let online_names: Vec<String> = {
            let state = GLOBAL_ADMIN_STATE.read().await;
            state
                .online_players
                .iter()
                .map(|p| p.username.clone())
                .collect()
        };
        linked
            .iter()
            .find(|u| online_names.iter().any(|o| o.eq_ignore_ascii_case(u)))
            .cloned()
            .unwrap_or_else(|| linked[0].clone())
    };
    let cmd = format!("tp {target} {dest}");
    let request_id = new_session_token()?;
    let ip = client_ip(&headers);

    let _ = sqlx::query(
        "INSERT INTO moderation_audit_log (admin_user_id, action, target_username, reason, detail)
         VALUES ($1, 'teleport', $2, $3, $4)",
    )
    .bind(user_id)
    .bind(&target)
    .bind(format!("TP to {dest}"))
    .bind(serde_json::json!({ "command": cmd, "destination": dest, "ip": ip }))
    .execute(&pool)
    .await;

    let _ = audit(
        &pool,
        "admin_teleport",
        Some(user_id),
        Some(&format!("target={target} -> dest={dest}")),
        Some(&ip),
    )
    .await;

    let mut state = GLOBAL_ADMIN_STATE.write().await;
    state.pending_console_commands.push(PendingConsoleCommand {
        request_id,
        command: cmd,
    });
    drop(state);

    Ok(Json(AdminTeleportResponse {
        ok: true,
        target_username: target,
        destination_username: dest,
    }))
}

pub(crate) async fn admin_moderation_kick(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<AdminKickRequest>,
) -> Result<StatusCode, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let username = input.username.trim();
    if username.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    require_authority_over_player(&pool, &headers, user_id, input.uuid.as_deref(), username, false).await?;
    let reason = input.reason.unwrap_or_else(|| "Kicked by administrator".to_string());
    let action_id = new_session_token()?;
    let ip = client_ip(&headers);

    let _ = sqlx::query(
        "INSERT INTO moderation_audit_log (admin_user_id, action, target_uuid, target_username, reason, detail)
         VALUES ($1, 'kick', $2, $3, $4, $5)"
    )
    .bind(user_id)
    .bind(&input.uuid)
    .bind(username)
    .bind(&reason)
    .bind(serde_json::json!({ "ip": ip }))
    .execute(&pool)
    .await;

    let _ = audit(
        &pool,
        "admin_kick",
        Some(user_id),
        Some(&format!("target={username}; reason={reason}")),
        Some(&ip),
    )
    .await;

    let mut state = GLOBAL_ADMIN_STATE.write().await;
    state.pending_moderation_actions.push(PendingModerationAction {
        id: action_id,
        action: "kick".to_string(),
        target_uuid: input.uuid,
        target_username: username.to_string(),
        reason,
        duration_seconds: None,
    });

    Ok(StatusCode::OK)
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminBanRequest {
    pub(crate) username: String,
    pub(crate) uuid: Option<String>,
    pub(crate) reason: Option<String>,
    pub(crate) duration_seconds: Option<i64>,
}

pub(crate) async fn admin_moderation_ban(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<AdminBanRequest>,
) -> Result<StatusCode, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let username = input.username.trim();
    if username.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    require_authority_over_player(&pool, &headers, user_id, input.uuid.as_deref(), username, false).await?;
    let reason = input.reason.unwrap_or_else(|| "Banned by administrator".to_string());
    let actor_label = resolve_staff_display_name(&pool, user_id, "WebAdmin").await?;
    let action_id = new_session_token()?;
    let ip = client_ip(&headers);

    if let Some(dur) = input.duration_seconds {
        if !(1..=315_360_000).contains(&dur) {
            return Err(StatusCode::BAD_REQUEST);
        }
        sqlx::query(
            "INSERT INTO player_bans (uuid, username, reason, banned_by, expires_at, active)
             VALUES ($1, $2, $3, $5, now() + make_interval(secs => $4), true)"
        )
        .bind(&input.uuid)
        .bind(username)
        .bind(&reason)
        .bind(dur as f64)
        .bind(&actor_label)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    } else {
        sqlx::query(
            "INSERT INTO player_bans (uuid, username, reason, banned_by, expires_at, active)
             VALUES ($1, $2, $3, $4, NULL, true)"
        )
        .bind(&input.uuid)
        .bind(username)
        .bind(&reason)
        .bind(&actor_label)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    }

    let _ = sqlx::query(
        "INSERT INTO moderation_audit_log (admin_user_id, action, target_uuid, target_username, reason, detail)
         VALUES ($1, 'ban', $2, $3, $4, $5)"
    )
    .bind(user_id)
    .bind(&input.uuid)
    .bind(username)
    .bind(&reason)
    .bind(serde_json::json!({ "duration_seconds": input.duration_seconds, "ip": ip }))
    .execute(&pool)
    .await;

    let dur_str = input
        .duration_seconds
        .map(|d| format!("{d}s"))
        .unwrap_or_else(|| "permanent".to_string());
    let _ = audit(
        &pool,
        "admin_ban",
        Some(user_id),
        Some(&format!("target={username}; duration={dur_str}; reason={reason}")),
        Some(&ip),
    )
    .await;

    let mut state = GLOBAL_ADMIN_STATE.write().await;
    state.pending_moderation_actions.push(PendingModerationAction {
        id: action_id,
        action: "ban".to_string(),
        target_uuid: input.uuid,
        target_username: username.to_string(),
        reason,
        duration_seconds: input.duration_seconds,
    });

    Ok(StatusCode::OK)
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminUnbanRequest {
    pub(crate) username: String,
}

pub(crate) async fn admin_moderation_unban(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<AdminUnbanRequest>,
) -> Result<StatusCode, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let username = input.username.trim();
    if username.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    require_authority_over_player(&pool, &headers, user_id, None, username, true).await?;
    let action_id = new_session_token()?;
    let ip = client_ip(&headers);

    sqlx::query("UPDATE player_bans SET active = false WHERE lower(username) = lower($1)")
        .bind(username)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;

    let _ = sqlx::query(
        "INSERT INTO moderation_audit_log (admin_user_id, action, target_username, reason)
         VALUES ($1, 'unban', $2, 'Unbanned by admin')"
    )
    .bind(user_id)
    .bind(username)
    .execute(&pool)
    .await;

    let _ = audit(
        &pool,
        "admin_unban",
        Some(user_id),
        Some(&format!("target={username}")),
        Some(&ip),
    )
    .await;

    let mut state = GLOBAL_ADMIN_STATE.write().await;
    state.pending_moderation_actions.push(PendingModerationAction {
        id: action_id,
        action: "unban".to_string(),
        target_uuid: None,
        target_username: username.to_string(),
        reason: "Unbanned by admin".to_string(),
        duration_seconds: None,
    });

    Ok(StatusCode::OK)
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminMuteRequest {
    pub(crate) username: String,
    pub(crate) uuid: Option<String>,
    pub(crate) reason: Option<String>,
    pub(crate) duration_seconds: Option<i64>,
}

pub(crate) async fn admin_moderation_mute(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<AdminMuteRequest>,
) -> Result<StatusCode, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let caller_is_admin = is_user_admin(&pool, user_id).await?;
    let username = input.username.trim();
    if username.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    require_authority_over_player(&pool, &headers, user_id, input.uuid.as_deref(), username, false).await?;
    if !caller_is_admin {
        // Moderators can mute up to 24 hours (86,400s); permanent mute is disallowed.
        match input.duration_seconds {
            Some(dur) if (1..=86_400).contains(&dur) => {}
            _ => return Err(StatusCode::BAD_REQUEST),
        }
    }
    let actor_label = resolve_staff_display_name(
        &pool,
        user_id,
        if caller_is_admin { "WebAdmin" } else { "WebModerator" },
    )
    .await?;
    let reason = input.reason.unwrap_or_else(|| {
        if caller_is_admin {
            "Muted by administrator".to_string()
        } else {
            "Muted by moderator".to_string()
        }
    });
    let action_id = new_session_token()?;
    let ip = client_ip(&headers);

    if let Some(dur) = input.duration_seconds {
        if !(1..=315_360_000).contains(&dur) {
            return Err(StatusCode::BAD_REQUEST);
        }
        sqlx::query(
            "INSERT INTO player_mutes (uuid, username, reason, muted_by, expires_at, active, muted_by_user_id)
             VALUES ($1, $2, $3, $5, now() + make_interval(secs => $4), true, $6)"
        )
        .bind(&input.uuid)
        .bind(username)
        .bind(&reason)
        .bind(dur as f64)
        .bind(&actor_label)
        .bind(user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    } else {
        sqlx::query(
            "INSERT INTO player_mutes (uuid, username, reason, muted_by, expires_at, active, muted_by_user_id)
             VALUES ($1, $2, $3, $4, NULL, true, $5)"
        )
        .bind(&input.uuid)
        .bind(username)
        .bind(&reason)
        .bind(&actor_label)
        .bind(user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    }

    let _ = sqlx::query(
        "INSERT INTO moderation_audit_log (admin_user_id, action, target_uuid, target_username, reason, detail)
         VALUES ($1, 'mute', $2, $3, $4, $5)"
    )
    .bind(user_id)
    .bind(&input.uuid)
    .bind(username)
    .bind(&reason)
    .bind(serde_json::json!({ "duration_seconds": input.duration_seconds, "ip": ip }))
    .execute(&pool)
    .await;

    let dur_str = input
        .duration_seconds
        .map(|d| format!("{d}s"))
        .unwrap_or_else(|| "permanent".to_string());
    let _ = audit(
        &pool,
        "admin_mute",
        Some(user_id),
        Some(&format!("target={username}; duration={dur_str}; reason={reason}")),
        Some(&ip),
    )
    .await;

    let mut state = GLOBAL_ADMIN_STATE.write().await;
    state.pending_moderation_actions.push(PendingModerationAction {
        id: action_id,
        action: "mute".to_string(),
        target_uuid: input.uuid,
        target_username: username.to_string(),
        reason,
        duration_seconds: input.duration_seconds,
    });

    Ok(StatusCode::OK)
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminUnmuteRequest {
    pub(crate) username: String,
}

pub(crate) async fn admin_moderation_unmute(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<AdminUnmuteRequest>,
) -> Result<StatusCode, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let username = input.username.trim();
    if username.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    require_authority_over_player(&pool, &headers, user_id, None, username, true).await?;
    if !is_user_admin(&pool, user_id).await? {
        // A moderator lifts moderator mutes only. Older mutes have no recorded author;
        // one longer than a moderator may set (24 hours) came from an admin.
        let mutes = sqlx::query(
            "SELECT m.muted_by_user_id IS NULL
                      AND (m.expires_at IS NULL OR m.expires_at > m.created_at + interval '24 hours 1 minute') AS old_admin_mute,
                    COALESCE(u.is_admin, false) AS is_admin, COALESCE(u.is_moderator, false) AS is_moderator,
                    COALESCE(u.email, '') AS email, COALESCE(u.login, '') AS login
             FROM player_mutes m LEFT JOIN users u ON u.id = m.muted_by_user_id
             WHERE lower(m.username) = lower($1) AND m.active
               AND (m.expires_at IS NULL OR m.expires_at > now())",
        )
        .bind(username)
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?;
        if mutes.iter().any(|m| m.get("old_admin_mute") || staff_rank_of(m) == StaffRank::Admin) {
            return Err(StatusCode::FORBIDDEN);
        }
    }
    let action_id = new_session_token()?;
    let ip = client_ip(&headers);

    sqlx::query("UPDATE player_mutes SET active = false WHERE lower(username) = lower($1)")
        .bind(username)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;

    let _ = sqlx::query(
        "INSERT INTO moderation_audit_log (admin_user_id, action, target_username, reason)
         VALUES ($1, 'unmute', $2, 'Unmuted by admin')"
    )
    .bind(user_id)
    .bind(username)
    .execute(&pool)
    .await;

    let _ = audit(
        &pool,
        "admin_unmute",
        Some(user_id),
        Some(&format!("target={username}")),
        Some(&ip),
    )
    .await;

    let mut state = GLOBAL_ADMIN_STATE.write().await;
    state.pending_moderation_actions.push(PendingModerationAction {
        id: action_id,
        action: "unmute".to_string(),
        target_uuid: None,
        target_username: username.to_string(),
        reason: "Unmuted by admin".to_string(),
        duration_seconds: None,
    });

    Ok(StatusCode::OK)
}

#[derive(serde::Serialize)]
pub(crate) struct AdminModerationItemView {
    pub(crate) id: String,
    pub(crate) uuid: Option<String>,
    pub(crate) username: String,
    pub(crate) reason: String,
    pub(crate) banned_by_or_muted_by: String,
    pub(crate) expires_at: Option<String>,
    pub(crate) created_at: String,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminModerationListView {
    pub(crate) bans: Vec<AdminModerationItemView>,
    pub(crate) mutes: Vec<AdminModerationItemView>,
}

pub(crate) async fn admin_get_moderation_list(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<AdminModerationListView>, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let caller_is_admin = is_user_admin(&pool, user_id).await?;

    let mut bans = Vec::new();
    if caller_is_admin {
        let ban_rows = sqlx::query(
            "SELECT id::text AS id, uuid, username, reason, banned_by, expires_at::text AS expires_at, created_at::text AS created_at
             FROM player_bans
             WHERE active = true AND (expires_at IS NULL OR expires_at > now())
             ORDER BY created_at DESC"
        )
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?;

        for r in ban_rows {
            bans.push(AdminModerationItemView {
                id: r.get("id"),
                uuid: r.get("uuid"),
                username: r.get("username"),
                reason: r.get("reason"),
                banned_by_or_muted_by: r.get("banned_by"),
                expires_at: r.get("expires_at"),
                created_at: r.get("created_at"),
            });
        }
    }

    let mute_rows = sqlx::query(
        "SELECT id::text AS id, uuid, username, reason, muted_by, expires_at::text AS expires_at, created_at::text AS created_at
         FROM player_mutes
         WHERE active = true AND (expires_at IS NULL OR expires_at > now())
         ORDER BY created_at DESC"
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut mutes = Vec::new();
    for r in mute_rows {
        mutes.push(AdminModerationItemView {
            id: r.get("id"),
            uuid: r.get("uuid"),
            username: r.get("username"),
            reason: r.get("reason"),
            banned_by_or_muted_by: r.get("muted_by"),
            expires_at: r.get("expires_at"),
            created_at: r.get("created_at"),
        });
    }

    Ok(Json(AdminModerationListView { bans, mutes }))
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminChatLogsQuery {
    pub(crate) search: Option<String>,
    pub(crate) username: Option<String>,
    pub(crate) limit: Option<i64>,
}

pub(crate) async fn admin_get_chat_logs(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminChatLogsQuery>,
) -> Result<Json<Vec<ChatMessageView>>, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let limit = query.limit.unwrap_or(100).clamp(1, 200);

    let search_term = query.search.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let username_filter = query.username.as_deref().map(str::trim).filter(|s| !s.is_empty());

    let rows = match (search_term, username_filter) {
        (Some(s), Some(u)) => {
            sqlx::query(
                "SELECT id, sender_name, sender_uuid, text, source, created_at::text AS created_at
                 FROM chat_messages
                 WHERE conversation_id IS NULL
                   AND lower(sender_name) = lower($1) AND text ILIKE '%' || $2 || '%'
                 ORDER BY id DESC
                 LIMIT $3"
            )
            .bind(u)
            .bind(s)
            .bind(limit)
            .fetch_all(&pool)
            .await
        }
        (Some(s), None) => {
            sqlx::query(
                "SELECT id, sender_name, sender_uuid, text, source, created_at::text AS created_at
                 FROM chat_messages
                 WHERE conversation_id IS NULL AND text ILIKE '%' || $1 || '%'
                 ORDER BY id DESC
                 LIMIT $2"
            )
            .bind(s)
            .bind(limit)
            .fetch_all(&pool)
            .await
        }
        (None, Some(u)) => {
            sqlx::query(
                "SELECT id, sender_name, sender_uuid, text, source, created_at::text AS created_at
                 FROM chat_messages
                 WHERE conversation_id IS NULL AND lower(sender_name) = lower($1)
                 ORDER BY id DESC
                 LIMIT $2"
            )
            .bind(u)
            .bind(limit)
            .fetch_all(&pool)
            .await
        }
        (None, None) => {
            sqlx::query(
                "SELECT id, sender_name, sender_uuid, text, source, created_at::text AS created_at
                 FROM chat_messages
                 WHERE conversation_id IS NULL
                 ORDER BY id DESC
                 LIMIT $1"
            )
            .bind(limit)
            .fetch_all(&pool)
            .await
        }
    }
    .map_err(|e| internal_error(e))?;

    let mut list = Vec::with_capacity(rows.len());
    for r in rows {
        list.push(ChatMessageView {
            id: r.get("id"),
            sender_name: r.get("sender_name"),
            sender_uuid: r.get("sender_uuid"),
            text: r.get("text"),
            source: r.get("source"),
            created_at: r.get("created_at"),
        });
    }

    Ok(Json(list))
}
