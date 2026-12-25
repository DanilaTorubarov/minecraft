//! Broadcasts, maintenance, whitelist and world actions.

use crate::*;

pub(crate) fn sanitize_single_line(input: &str) -> String {
    input
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) async fn queue_server_command(command: String) -> Result<String, StatusCode> {
    let request_id = new_session_token()?;
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let mut state = GLOBAL_ADMIN_STATE.write().await;
    let id = state.next_log_id;
    state.next_log_id += 1;
    state.console_logs.push_back(ConsoleLogEntry {
        id,
        text: format!("> /{}", command),
        timestamp: ts,
    });
    while state.console_logs.len() > 2000 {
        state.console_logs.pop_front();
    }
    state.pending_console_commands.push(PendingConsoleCommand {
        request_id: request_id.clone(),
        command,
    });
    Ok(request_id)
}

pub(crate) async fn run_server_command_and_wait(command: String) -> Result<Vec<String>, StatusCode> {
    let request_id = queue_server_command(command).await?;
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_millis(2500) {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        let mut state = GLOBAL_ADMIN_STATE.write().await;
        if let Some((output, _, _)) = state.completed_commands.remove(&request_id) {
            return Ok(output);
        }
    }
    Ok(vec!["Command queued for execution.".to_string()])
}

#[derive(serde::Serialize)]
pub(crate) struct ServerMaintenanceView {
    pub(crate) enabled: bool,
    pub(crate) message: String,
    pub(crate) updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) kicked: Option<usize>,
}

pub(crate) async fn get_server_maintenance(
    State(pool): State<sqlx::PgPool>,
) -> Result<impl IntoResponse, StatusCode> {
    let row = sqlx::query(
        "SELECT enabled, message, updated_at::text AS updated_at
         FROM server_maintenance
         WHERE id = 1",
    )
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let view = match row {
        Some(r) => ServerMaintenanceView {
            enabled: r.get("enabled"),
            message: r.get("message"),
            updated_at: r.get("updated_at"),
            kicked: None,
        },
        None => ServerMaintenanceView {
            enabled: false,
            message: String::new(),
            updated_at: String::new(),
            kicked: None,
        },
    };

    Ok(([(header::CACHE_CONTROL, "no-store")], Json(view)))
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminMaintenanceInput {
    pub(crate) enabled: bool,
    #[serde(default)]
    pub(crate) message: Option<String>,
    #[serde(default)]
    pub(crate) kick_non_ops: bool,
}

pub(crate) async fn admin_set_server_maintenance(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Json(input): Json<AdminMaintenanceInput>,
) -> Result<Json<ServerMaintenanceView>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }

    let message = sanitize_single_line(input.message.as_deref().unwrap_or(""));
    if message.chars().count() > 240 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let row = sqlx::query(
        "INSERT INTO server_maintenance (id, enabled, message, updated_at, updated_by)
         VALUES (1, $1, $2, now(), $3)
         ON CONFLICT (id) DO UPDATE
         SET enabled = EXCLUDED.enabled,
             message = EXCLUDED.message,
             updated_at = now(),
             updated_by = EXCLUDED.updated_by
         RETURNING enabled, message, updated_at::text AS updated_at",
    )
    .bind(input.enabled)
    .bind(&message)
    .bind(admin_user_id)
    .fetch_one(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let _ = queue_server_command(if input.enabled {
        "whitelist on".to_string()
    } else {
        "whitelist off".to_string()
    })
    .await?;

    let mut kicked_count = 0usize;
    if input.enabled && input.kick_non_ops {
        let online_players = {
            let state = GLOBAL_ADMIN_STATE.read().await;
            state.online_players.clone()
        };
        let staff_uuids: std::collections::HashSet<String> = sqlx::query(
            "SELECT lower(a.uuid) AS uuid, u.is_admin, u.is_moderator, u.email, u.login
             FROM (SELECT user_id, uuid FROM minecraft_accounts
                   UNION ALL SELECT user_id, uuid FROM staff_minecraft_accounts) a
             JOIN users u ON u.id = a.user_id",
        )
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?
        .iter()
        .filter(|row| staff_rank_of(row) > StaffRank::Player)
        .map(|row| row.get("uuid"))
        .collect();

        let kick_reason = if message.is_empty() {
            "Maintenance mode".to_string()
        } else {
            message.clone()
        };
        for p in online_players {
            if !staff_uuids.contains(&p.uuid.to_lowercase()) && is_minecraft_username(&p.username) {
                let _ = queue_server_command(format!("kick {} {}", p.username, kick_reason)).await;
                kicked_count += 1;
            }
        }
    }

    let ip = client_ip(&headers);
    let detail = format!(
        "enabled={} kick_non_ops={} kicked={} message={}",
        input.enabled, input.kick_non_ops, kicked_count, message
    );
    let _ = audit(
        &pool,
        "admin_maintenance_toggle",
        Some(admin_user_id),
        Some(&detail),
        Some(&ip),
    )
    .await;

    Ok(Json(ServerMaintenanceView {
        enabled: row.get("enabled"),
        message: row.get("message"),
        updated_at: row.get("updated_at"),
        kicked: Some(kicked_count),
    }))
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminBroadcastInput {
    #[serde(default)]
    pub(crate) title: Option<String>,
    pub(crate) message: String,
    #[serde(default)]
    pub(crate) chat: bool,
    #[serde(default)]
    pub(crate) title_screen: bool,
    #[serde(default)]
    pub(crate) actionbar: bool,
    #[serde(default)]
    pub(crate) web_notification: bool,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminBroadcastResponse {
    pub(crate) queued_commands: usize,
    pub(crate) notified_users: u64,
}

pub(crate) async fn admin_server_broadcast(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Json(input): Json<AdminBroadcastInput>,
) -> Result<Json<AdminBroadcastResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }

    let title = sanitize_single_line(input.title.as_deref().unwrap_or(""));
    let message = sanitize_single_line(&input.message);
    if message.is_empty() || message.chars().count() > 300 || title.chars().count() > 80 {
        return Err(StatusCode::BAD_REQUEST);
    }
    if !input.chat && !input.title_screen && !input.actionbar && !input.web_notification {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut queued_commands = 0usize;
    let mut notified_users = 0u64;

    if input.chat {
        let chat_text = if title.is_empty() {
            message.clone()
        } else {
            format!("[{title}] {message}")
        };
        let payload = serde_json::json!([
            { "text": "[★] ", "color": "gold", "bold": true },
            { "text": chat_text, "color": "yellow", "bold": false }
        ]);
        let _ = queue_server_command(format!("tellraw @a {payload}")).await?;
        queued_commands += 1;
    }

    if input.title_screen {
        let _ = queue_server_command("title @a times 10 80 20".to_string()).await?;
        queued_commands += 1;
        if !title.is_empty() {
            let t_json = serde_json::json!({ "text": title, "color": "gold", "bold": true });
            let _ = queue_server_command(format!("title @a title {t_json}")).await?;
            queued_commands += 1;
            let s_json = serde_json::json!({ "text": message, "color": "white" });
            let _ = queue_server_command(format!("title @a subtitle {s_json}")).await?;
            queued_commands += 1;
        } else {
            let t_json = serde_json::json!({ "text": message, "color": "gold", "bold": true });
            let _ = queue_server_command(format!("title @a title {t_json}")).await?;
            queued_commands += 1;
        }
    }

    if input.actionbar {
        let bar_text = if title.is_empty() {
            message.clone()
        } else {
            format!("{title}: {message}")
        };
        let b_json = serde_json::json!({ "text": bar_text, "color": "aqua", "bold": true });
        let _ = queue_server_command(format!("title @a actionbar {b_json}")).await?;
        queued_commands += 1;
    }

    if input.web_notification {
        live::note("notifications", Audience::Everyone);
        let notif_title = if title.is_empty() {
            "Объявление сервера".to_string()
        } else {
            title.clone()
        };
        let res = sqlx::query(
            "INSERT INTO user_notifications (user_id, kind, title, message, target_window)
             SELECT id, 'broadcast', $1, $2, NULL FROM users",
        )
        .bind(&notif_title)
        .bind(&message)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
        notified_users = res.rows_affected();
    }

    let ip = client_ip(&headers);
    let detail = format!(
        "chat={} title={} actionbar={} web={} cmds={} users={} msg={}",
        input.chat, input.title_screen, input.actionbar, input.web_notification, queued_commands, notified_users, message
    );
    let _ = audit(
        &pool,
        "admin_broadcast",
        Some(admin_user_id),
        Some(&detail),
        Some(&ip),
    )
    .await;

    Ok(Json(AdminBroadcastResponse {
        queued_commands,
        notified_users,
    }))
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminWhitelistInput {
    pub(crate) action: String,
    #[serde(default)]
    pub(crate) username: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminCommandOutputResponse {
    pub(crate) output: Vec<String>,
}

pub(crate) async fn admin_server_whitelist(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Json(input): Json<AdminWhitelistInput>,
) -> Result<Json<AdminCommandOutputResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let action = input.action.trim();
    let command = match action {
        "add" | "remove" => {
            let username = input.username.as_deref().map(str::trim).unwrap_or("");
            if !is_minecraft_username(username) {
                return Err(StatusCode::BAD_REQUEST);
            }
            if action == "remove" {
                require_authority_over_player(&pool, &headers, admin_user_id, None, username, false).await?;
            }
            format!("whitelist {action} {username}")
        }
        "list" => "whitelist list".to_string(),
        "reload" => "whitelist reload".to_string(),
        _ => return Err(StatusCode::BAD_REQUEST),
    };

    let output = run_server_command_and_wait(command.clone()).await?;

    let ip = client_ip(&headers);
    let _ = audit(
        &pool,
        "admin_whitelist",
        Some(admin_user_id),
        Some(&command),
        Some(&ip),
    )
    .await;

    Ok(Json(AdminCommandOutputResponse { output }))
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminWorldActionInput {
    pub(crate) action: String,
}

pub(crate) async fn admin_server_world_action(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Json(input): Json<AdminWorldActionInput>,
) -> Result<Json<AdminCommandOutputResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let command = match input.action.trim() {
        "time_day" => "execute in minecraft:overworld run minecraft:time set day",
        "time_night" => "execute in minecraft:overworld run minecraft:time set night",
        "weather_clear" => "execute in minecraft:overworld run minecraft:weather clear",
        "weather_rain" => "execute in minecraft:overworld run minecraft:weather rain",
        "weather_thunder" => "execute in minecraft:overworld run minecraft:weather thunder",
        "save_all" => "save-all",
        _ => return Err(StatusCode::BAD_REQUEST),
    };

    let output = run_server_command_and_wait(command.to_string()).await?;

    let ip = client_ip(&headers);
    let _ = audit(
        &pool,
        "admin_world_action",
        Some(admin_user_id),
        Some(command),
        Some(&ip),
    )
    .await;

    Ok(Json(AdminCommandOutputResponse { output }))
}
