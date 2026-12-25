//! Admin panel: users, metrics and the console bridge.

use crate::*;

#[derive(serde::Serialize)]
pub(crate) struct AdminAccountView {
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) user_id: Option<i64>,
    pub(crate) coins: i64,
    pub(crate) bank_coins: i64,
    pub(crate) is_self: bool,
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminBalanceRequest {
    pub(crate) uuid: String,
    pub(crate) operation: String, // "set", "add", "subtract"
    pub(crate) amount: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminBalanceResponse {
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) previous_coins: i64,
    pub(crate) new_coins: i64,
}

pub(crate) async fn admin_get_accounts(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<Vec<AdminAccountView>>, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }

    let rows = sqlx::query(
        "SELECT ma.uuid, ma.username, ma.user_id, COALESCE(ps.coins, 0) AS coins,
                COALESCE(u.bank_coins, 0) AS bank_coins
         FROM minecraft_accounts ma
         LEFT JOIN users u ON u.id = ma.user_id
         LEFT JOIN player_stats ps ON ps.uuid = ma.uuid
         ORDER BY (ma.user_id = $1) DESC, ma.username ASC"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut accounts = Vec::with_capacity(rows.len());
    for row in rows {
        let uuid: String = row.try_get("uuid").map_err(|e| internal_error(e))?;
        let username: String = row.try_get("username").map_err(|e| internal_error(e))?;
        let row_user_id: Option<i64> = row.try_get("user_id").ok();
        let coins: i64 = row.try_get("coins").unwrap_or(0);
        let bank_coins: i64 = row.try_get("bank_coins").unwrap_or(0);
        let is_self = row_user_id == Some(user_id);
        accounts.push(AdminAccountView {
            uuid,
            username,
            user_id: row_user_id,
            coins,
            bank_coins,
            is_self,
        });
    }

    Ok(Json(accounts))
}

pub(crate) async fn admin_adjust_balance(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<AdminBalanceRequest>,
) -> Result<Json<AdminBalanceResponse>, StatusCode> {
    if !is_user_full_admin(&pool, user_id, &headers).await? {
        return Err(StatusCode::FORBIDDEN);
    }

    let uuid = input.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    if input.amount < 0 || input.amount > 1_000_000_000_000 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let op = input.operation.trim().to_lowercase();
    if !matches!(op.as_str(), "set" | "add" | "subtract") {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;

    sqlx::query("SELECT set_config('economy.reason', 'admin_balance_adjustment', true), set_config('economy.reference', $1, true)")
        .bind(format!("admin:{}", user_id))
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    let account = sqlx::query("SELECT username FROM minecraft_accounts WHERE uuid = $1")
        .bind(&uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    let username = match account {
        Some(row) => row.try_get::<String, _>("username").unwrap_or_else(|_| "Player".to_string()),
        None => {
            let stat_row = sqlx::query("SELECT username FROM player_stats WHERE uuid = $1")
                .bind(&uuid)
                .fetch_optional(&mut *tx)
                .await
                .map_err(|e| internal_error(e))?;
            match stat_row {
                Some(r) => r.try_get::<String, _>("username").unwrap_or_else(|_| "Player".to_string()),
                None => return Err(StatusCode::NOT_FOUND),
            }
        }
    };

    // Locked until commit: coins earned meanwhile wait and are added on top instead of
    // being overwritten by the value computed here.
    let prev_coins: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1 FOR UPDATE")
        .bind(&uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?
        .unwrap_or(0);

    let new_coins = match op.as_str() {
        "set" => input.amount,
        "add" => (prev_coins.saturating_add(input.amount)).min(1_000_000_000_000),
        "subtract" => prev_coins.saturating_sub(input.amount).max(0),
        _ => return Err(StatusCode::BAD_REQUEST),
    };

    sqlx::query(
        "INSERT INTO player_stats(uuid, username, coins)
         VALUES ($1, $2, $3)
         ON CONFLICT (uuid) DO UPDATE SET coins = EXCLUDED.coins, username = EXCLUDED.username"
    )
    .bind(&uuid)
    .bind(&username)
    .bind(new_coins)
    .execute(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    tx.commit().await.map_err(|e| internal_error(e))?;

    let ip = client_ip(&headers);
    let _ = audit(
        &pool,
        "admin_balance_adjustment",
        Some(user_id),
        Some(&format!("{}: {} -> {} (op={})", uuid, prev_coins, new_coins, op)),
        Some(&ip),
    ).await;

    Ok(Json(AdminBalanceResponse {
        uuid,
        username,
        previous_coins: prev_coins,
        new_coins,
    }))
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminBankRequest {
    pub(crate) user_id: i64,
    pub(crate) operation: String, // "set", "add", "subtract"
    pub(crate) amount: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminBankResponse {
    pub(crate) user_id: i64,
    pub(crate) previous_coins: i64,
    pub(crate) new_coins: i64,
}

pub(crate) async fn admin_adjust_bank_balance(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id: admin_id }: SessionUser,
    Json(input): Json<AdminBankRequest>,
) -> Result<Json<AdminBankResponse>, StatusCode> {
    if !is_user_full_admin(&pool, admin_id, &headers).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    if input.amount < 0 || input.amount > 1_000_000_000_000 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let op = input.operation.trim().to_lowercase();
    if !matches!(op.as_str(), "set" | "add" | "subtract") {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;

    let prev_coins: Option<i64> = sqlx::query_scalar("SELECT bank_coins FROM users WHERE id = $1 FOR UPDATE")
        .bind(input.user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    let prev_coins = prev_coins.ok_or(StatusCode::NOT_FOUND)?;

    let new_coins = match op.as_str() {
        "set" => input.amount,
        "add" => (prev_coins.saturating_add(input.amount)).min(1_000_000_000_000),
        "subtract" => prev_coins.saturating_sub(input.amount).max(0),
        _ => return Err(StatusCode::BAD_REQUEST),
    };

    let delta = new_coins - prev_coins;

    sqlx::query("UPDATE users SET bank_coins = $1 WHERE id = $2")
        .bind(new_coins)
        .bind(input.user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    record_bank_ledger(&mut tx, input.user_id, None, delta, new_coins, "admin_adjustment").await?;

    tx.commit().await.map_err(|e| internal_error(e))?;

    let ip = client_ip(&headers);
    let _ = audit(
        &pool,
        "admin_bank_adjustment",
        Some(admin_id),
        Some(&format!("user_id {}: {} -> {} (op={})", input.user_id, prev_coins, new_coins, op)),
        Some(&ip),
    ).await;

    Ok(Json(AdminBankResponse {
        user_id: input.user_id,
        previous_coins: prev_coins,
        new_coins,
    }))
}

// --- Extended Admin Panel: Live Metrics, Console Terminal & In-Game Moderation ---

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct AdminOnlinePlayerDto {
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) ping: Option<i32>,
    pub(crate) world: Option<String>,
    pub(crate) x: Option<i32>,
    pub(crate) y: Option<i32>,
    pub(crate) z: Option<i32>,
    #[serde(default)]
    pub(crate) is_muted: bool,
    #[serde(default)]
    pub(crate) is_sleeping: bool,
    #[serde(default)]
    pub(crate) status: Option<String>,
    #[serde(default)]
    pub(crate) is_vanished: bool,
    #[serde(default)]
    pub(crate) is_staff_char: bool,
}

#[derive(Clone, serde::Serialize)]
pub(crate) struct ConsoleLogEntry {
    pub(crate) id: u64,
    pub(crate) text: String,
    pub(crate) timestamp: i64,
}

#[derive(Clone, serde::Serialize)]
pub(crate) struct PendingConsoleCommand {
    pub(crate) request_id: String,
    pub(crate) command: String,
}

#[derive(Clone, serde::Deserialize)]
pub(crate) struct InternalCommandResultDto {
    pub(crate) request_id: String,
    pub(crate) output: Vec<String>,
    #[allow(dead_code)]
    pub(crate) success: bool,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct PendingModerationAction {
    pub(crate) id: String,
    pub(crate) action: String, // "kick", "ban", "unban", "mute", "unmute"
    pub(crate) target_uuid: Option<String>,
    pub(crate) target_username: String,
    pub(crate) reason: String,
    pub(crate) duration_seconds: Option<i64>,
}

pub(crate) struct AdminState {
    pub(crate) tps: [f64; 3],
    pub(crate) ram_used_mb: i64,
    pub(crate) ram_total_mb: i64,
    pub(crate) ram_max_mb: i64,
    pub(crate) server_version: String,
    pub(crate) online_players: Vec<AdminOnlinePlayerDto>,
    pub(crate) last_metrics_at: Option<std::time::Instant>,
    pub(crate) next_log_id: u64,
    pub(crate) console_logs: std::collections::VecDeque<ConsoleLogEntry>,
    pub(crate) pending_console_commands: Vec<PendingConsoleCommand>,
    pub(crate) completed_commands: std::collections::HashMap<String, (Vec<String>, bool, std::time::Instant)>,
    pub(crate) pending_moderation_actions: Vec<PendingModerationAction>,
    /// Handed to the game server, not confirmed yet.
    pub(crate) sent_commands: Vec<(std::time::Instant, PendingConsoleCommand)>,
    pub(crate) sent_moderations: Vec<(std::time::Instant, PendingModerationAction)>,
}

/// How long an unconfirmed action is repeated. Shorter than any server restart.
pub(crate) const ADMIN_ACTION_REPEAT: std::time::Duration = std::time::Duration::from_secs(8);

impl Default for AdminState {
    fn default() -> Self {
        Self {
            tps: [20.0, 20.0, 20.0],
            ram_used_mb: 0,
            ram_total_mb: 0,
            ram_max_mb: 0,
            server_version: "Minecraft Server".to_string(),
            online_players: Vec::new(),
            last_metrics_at: None,
            // The dashboard polls with "give me lines newer than id N", and the state is
            // memory-only. Seeding from the clock keeps ids moving forward across a
            // panel restart, so an open terminal resumes instead of going quiet forever.
            next_log_id: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
            console_logs: std::collections::VecDeque::with_capacity(500),
            pending_console_commands: Vec::new(),
            completed_commands: std::collections::HashMap::new(),
            pending_moderation_actions: Vec::new(),
            sent_commands: Vec::new(),
            sent_moderations: Vec::new(),
        }
    }
}

impl AdminState {
    pub(crate) fn is_live(&self) -> bool {
        if let Some(last) = self.last_metrics_at {
            last.elapsed() < std::time::Duration::from_secs(10)
        } else {
            false
        }
    }
}

pub(crate) static GLOBAL_ADMIN_STATE: std::sync::LazyLock<tokio::sync::RwLock<AdminState>> =
    std::sync::LazyLock::new(|| tokio::sync::RwLock::new(AdminState::default()));

#[derive(serde::Deserialize)]
pub(crate) struct InternalAdminSyncRequest {
    // The number of TPS windows is the game server's detail, not the dashboard's: a
    // fork that reports a fourth window must not have its whole report rejected.
    pub(crate) tps: Option<Vec<f64>>,
    pub(crate) ram_used_mb: Option<i64>,
    pub(crate) ram_total_mb: Option<i64>,
    pub(crate) ram_max_mb: Option<i64>,
    pub(crate) server_version: Option<String>,
    #[serde(default)]
    pub(crate) online_players: Vec<AdminOnlinePlayerDto>,
    #[serde(default)]
    pub(crate) console_logs: Vec<String>,
    #[serde(default)]
    pub(crate) command_results: Vec<InternalCommandResultDto>,
    /// Ids of the commands and moderation actions the last answer brought. A plugin
    /// that does not send this gets every action once.
    #[serde(default)]
    pub(crate) received_ids: Option<Vec<String>>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalPlayerPrefix {
    pub(crate) username: String,
    pub(crate) prefix: String,
    pub(crate) color: String,
    pub(crate) color_to: Option<String>,
    pub(crate) animation: String,
    pub(crate) priority: i32,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalStaffCharacter {
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) rank: String,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalAdminSyncResponse {
    pub(crate) pending_commands: Vec<PendingConsoleCommand>,
    pub(crate) pending_moderations: Vec<PendingModerationAction>,
    pub(crate) active_mutes: Vec<String>,
    pub(crate) active_bans: Vec<String>,
    pub(crate) player_prefixes: Vec<InternalPlayerPrefix>,
    pub(crate) staff_characters: Vec<InternalStaffCharacter>,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminCustomRoleView {
    pub(crate) id: i64,
    pub(crate) slug: String,
    pub(crate) name: String,
    pub(crate) prefix: String,
    pub(crate) color: String,
    pub(crate) color_to: Option<String>,
    pub(crate) animation: String,
    pub(crate) priority: i32,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminRoleAssignmentView {
    pub(crate) username: String,
    pub(crate) role_id: i64,
    pub(crate) role_name: String,
    pub(crate) prefix: String,
    pub(crate) color: String,
    pub(crate) color_to: Option<String>,
    pub(crate) animation: String,
    pub(crate) priority: i32,
    pub(crate) assigned_by: String,
    pub(crate) assigned_at: String,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminRolesOverviewView {
    pub(crate) roles: Vec<AdminCustomRoleView>,
    pub(crate) assignments: Vec<AdminRoleAssignmentView>,
}

#[derive(serde::Deserialize)]
pub(crate) struct CreateCustomRoleInput {
    pub(crate) name: String,
    pub(crate) prefix: String,
    pub(crate) color: Option<String>,
    #[serde(default)] pub(crate) color_to: Option<String>,
    #[serde(default)] pub(crate) animation: Option<String>,
    pub(crate) priority: Option<i32>,
}

#[derive(serde::Deserialize)]
pub(crate) struct AssignCustomRoleInput {
    pub(crate) username: String,
    pub(crate) role_id: i64,
}

pub(crate) fn is_hex_color(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value.chars().skip(1).all(|c| c.is_ascii_hexdigit())
}

pub(crate) fn sanitize_hex_color(raw: Option<&str>) -> String {
    let trimmed = raw.unwrap_or("").trim();
    if is_hex_color(trimmed) {
        return trimmed.to_ascii_lowercase();
    }
    "#38bdf8".to_string()
}

pub(crate) fn make_role_slug(name: &str) -> String {
    let base: String = name
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string();
    let suffix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        % 100000;
    if base.is_empty() {
        format!("role-{suffix}")
    } else {
        format!("{base}-{suffix}")
    }
}

pub(crate) async fn admin_list_custom_roles(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<AdminRolesOverviewView>, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let role_rows = sqlx::query(
        "SELECT id, slug, name, prefix, color, color_to, animation, priority FROM custom_roles ORDER BY priority DESC, id ASC"
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut roles = Vec::with_capacity(role_rows.len());
    for row in role_rows {
        roles.push(AdminCustomRoleView {
            id: row.get("id"),
            slug: row.get("slug"),
            name: row.get("name"),
            prefix: row.get("prefix"),
            color: row.get("color"),
            color_to: row.get("color_to"),
            animation: row.get("animation"),
            priority: row.get("priority"),
        });
    }

    let assign_rows = sqlx::query(
        "SELECT p.username, p.role_id, r.name AS role_name, r.prefix, r.color, r.color_to, r.animation, r.priority, p.assigned_by, to_char(p.assigned_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS assigned_at
         FROM player_custom_roles p
         JOIN custom_roles r ON r.id = p.role_id
         ORDER BY r.priority DESC, p.username ASC"
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut assignments = Vec::with_capacity(assign_rows.len());
    for row in assign_rows {
        assignments.push(AdminRoleAssignmentView {
            username: row.get("username"),
            role_id: row.get("role_id"),
            role_name: row.get("role_name"),
            prefix: row.get("prefix"),
            color: row.get("color"),
            color_to: row.get("color_to"),
            animation: row.get("animation"),
            priority: row.get("priority"),
            assigned_by: row.get("assigned_by"),
            assigned_at: row.get("assigned_at"),
        });
    }

    Ok(Json(AdminRolesOverviewView { roles, assignments }))
}

pub(crate) async fn admin_create_custom_role(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<CreateCustomRoleInput>,
) -> Result<StatusCode, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let name = input.name.trim();
    let prefix = input.prefix.trim();
    if name.is_empty() || name.chars().count() > 32 || prefix.is_empty() || prefix.chars().count() > 24 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let color = sanitize_hex_color(input.color.as_deref());
    let color_to = input.color_to.as_deref().map(str::trim).filter(|c| !c.is_empty());
    if color_to.is_some_and(|c| !is_hex_color(c)) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let color_to = color_to.map(str::to_ascii_lowercase);
    let animation = input.animation.as_deref().unwrap_or("none");
    if !["none", "flow", "pulse", "rainbow"].contains(&animation) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let priority = input.priority.unwrap_or(100).clamp(0, 1000);
    let slug = make_role_slug(name);

    sqlx::query(
        "INSERT INTO custom_roles (slug, name, prefix, color, priority, color_to, animation) VALUES ($1, $2, $3, $4, $5, $6, $7)"
    )
    .bind(&slug)
    .bind(name)
    .bind(prefix)
    .bind(&color)
    .bind(priority)
    .bind(&color_to)
    .bind(animation)
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let detail = format!("{name} ({prefix}, {color})");
    let _ = audit(&pool, "custom_role_created", Some(user_id), Some(&detail), None).await;
    Ok(StatusCode::CREATED)
}

pub(crate) async fn admin_delete_custom_role(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let res = sqlx::query("DELETE FROM custom_roles WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    if res.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    let detail = format!("role_id={id}");
    let _ = audit(&pool, "custom_role_deleted", Some(user_id), Some(&detail), None).await;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn admin_assign_custom_role(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<AssignCustomRoleInput>,
) -> Result<StatusCode, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let username = input.username.trim();
    if username.is_empty() || username.chars().count() > 32 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM custom_roles WHERE id = $1")
        .bind(input.role_id)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    if exists.is_none() {
        return Err(StatusCode::NOT_FOUND);
    }
    let actor = resolve_staff_display_name(&pool, user_id, "Admin").await?;
    sqlx::query(
        "INSERT INTO player_custom_roles (username_lower, username, role_id, assigned_by, assigned_at)
         VALUES ($1, $2, $3, $4, now())
         ON CONFLICT (username_lower) DO UPDATE SET username = EXCLUDED.username, role_id = EXCLUDED.role_id, assigned_by = EXCLUDED.assigned_by, assigned_at = now()"
    )
    .bind(username.to_lowercase())
    .bind(username)
    .bind(input.role_id)
    .bind(&actor)
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let detail = format!("{username} -> role_id={}", input.role_id);
    let _ = audit(&pool, "custom_role_assigned", Some(user_id), Some(&detail), None).await;
    Ok(StatusCode::OK)
}

pub(crate) async fn admin_unassign_custom_role(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(username): Path<String>,
) -> Result<StatusCode, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let clean = username.trim().to_lowercase();
    if clean.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    sqlx::query("DELETE FROM player_custom_roles WHERE username_lower = $1")
        .bind(&clean)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    let _ = audit(&pool, "custom_role_unassigned", Some(user_id), Some(&clean), None).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalConsoleAudit {
    pub(crate) command: String,
}

pub(crate) async fn internal_admin_console_audit(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(payload): Json<InternalConsoleAudit>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    let trimmed = payload.command.trim();
    if trimmed.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let truncated: String = trimmed.chars().take(500).collect();
    if let Err(err) = audit(&pool, "ssh_console_command", None, Some(&truncated), Some("ssh-console")).await {
        eprintln!("failed to log ssh console command: {err}");
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }
    Ok(StatusCode::OK)
}

/// Server errors already logged, so a repeating one is written once in ten minutes.
pub(crate) static GAME_ERRORS_SEEN: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, std::time::Instant>>,
> = std::sync::LazyLock::new(Default::default);

/// Console lines admins should find later: errors, and commands run by staff characters.
pub(crate) fn console_event(line: &str, staff_names: &std::collections::HashSet<String>) -> Option<(&'static str, String)> {
    let (level, message) = line.strip_prefix('[')?.split_once("] ")?;
    if let Some((name, command)) = message.split_once(" issued server command: ") {
        return staff_names
            .contains(&name.trim().to_lowercase())
            .then(|| ("staff_game_command", format!("{} {}", name.trim(), redact_command(command))));
    }
    if !matches!(level, "ERROR" | "FATAL" | "SEVERE") {
        return None;
    }
    // Numbers differ between repeats of one error (coordinates, ids, times).
    let key: String = message.chars().filter(|c| !c.is_ascii_digit()).take(120).collect();
    let mut seen = GAME_ERRORS_SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let window = std::time::Duration::from_secs(600);
    if seen.get(&key).is_some_and(|at| at.elapsed() < window) {
        return None;
    }
    seen.retain(|_, at| at.elapsed() < window);
    if seen.len() >= 30 {
        return None; // A crash printing hundreds of different errors is in the console log.
    }
    seen.insert(key, std::time::Instant::now());
    Some(("game_error", sanitize_single_line(message).chars().take(300).collect()))
}

/// Watches what nobody reports: a game server that went quiet, long lag, and backups
/// that stopped running. Also trims the busiest part of the audit log.
pub(crate) async fn health_watch_worker(pool: sqlx::PgPool) {
    let mut offline = false;
    let mut lagging = false;
    let mut round = 0u64;
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        let (quiet, tps) = {
            let state = GLOBAL_ADMIN_STATE.read().await;
            (state.last_metrics_at.map(|at| at.elapsed().as_secs()), state.tps)
        };
        if let Some(quiet) = quiet {
            if quiet >= 90 && !offline {
                offline = true;
                let _ = audit(&pool, "game_server_offline", None, Some("no reports from the game server for 90 seconds"), None).await;
            } else if quiet < 30 && offline {
                offline = false;
                let _ = audit(&pool, "game_server_online", None, None, None).await;
            }
            // Five minutes on average, so a short spike (a world save) says nothing.
            if !offline && tps[1] < 15.0 && !lagging {
                lagging = true;
                let _ = audit(&pool, "game_server_lag", None, Some(&format!("TPS {:.1} / {:.1} / {:.1}", tps[0], tps[1], tps[2])), None).await;
            } else if tps[1] > 18.0 {
                lagging = false;
            }
        }
        if round % 20 == 0 {
            if let Err(error) = check_backups(&pool).await {
                eprintln!("[error] backup check failed: {error}");
            }
        }
        if round % 2880 == 0 {
            // Joins and similar everyday entries. Money, moderation and sign-ins stay.
            if let Err(error) = sqlx::query("DELETE FROM audit_log WHERE category = 'activity' AND at < now() - interval '90 days'")
                .execute(&pool)
                .await
            {
                eprintln!("[error] audit cleanup failed: {error}");
            }
        }
        round += 1;
    }
}

/// The backup script writes `backup_ok` after every run. Silence is a failure too: a
/// stopped timer or a full disk reports nothing by itself.
pub(crate) async fn check_backups(pool: &sqlx::PgPool) -> Result<bool, sqlx::Error> {
    let overdue: Option<String> = sqlx::query_scalar(
        "SELECT to_char(max(at), 'YYYY-MM-DD HH24:MI') FROM audit_log WHERE event = 'backup_ok'
         HAVING max(at) < now() - interval '5 hours'
            AND NOT EXISTS(SELECT 1 FROM audit_log WHERE event = 'backup_missing' AND at > now() - interval '12 hours')",
    )
    .fetch_optional(pool)
    .await?;
    if let Some(last) = &overdue {
        audit(pool, "backup_missing", None, Some(&format!("last good backup: {last} UTC")), None).await?;
    }
    Ok(overdue.is_some())
}

pub(crate) async fn internal_admin_sync(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<InternalAdminSyncRequest>,
) -> Result<Json<InternalAdminSyncResponse>, StatusCode> {
    require_service_token(&headers)?;

    // A failed read must fail the whole sync. The plugin keeps its last lists then; an
    // empty list with a 200 would lift every ban and mute on the server.
    let active_mute_names: std::collections::HashSet<String> = sqlx::query_scalar(
        "SELECT lower(username) FROM player_mutes WHERE active = true AND (expires_at IS NULL OR expires_at > now())"
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?
    .into_iter()
    .collect();

    let active_ban_names: std::collections::HashSet<String> = sqlx::query_scalar(
        "SELECT lower(username) FROM player_bans WHERE active = true AND (expires_at IS NULL OR expires_at > now())"
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?
    .into_iter()
    .collect();

    let mut active_mutes: Vec<String> = active_mute_names.iter().cloned().collect();
    active_mutes.sort();
    let mut active_bans: Vec<String> = active_ban_names.iter().cloned().collect();
    active_bans.sort();

    let prefix_rows = sqlx::query(
        "SELECT p.username, r.prefix, r.color, r.color_to, r.animation, r.priority
         FROM player_custom_roles p
         JOIN custom_roles r ON r.id = p.role_id"
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut player_prefixes = Vec::with_capacity(prefix_rows.len());
    for row in prefix_rows {
        player_prefixes.push(InternalPlayerPrefix {
            username: row.get("username"),
            prefix: row.get("prefix"),
            color: row.get("color"),
            color_to: row.get("color_to"),
            animation: row.get("animation"),
            priority: row.get("priority"),
        });
    }

    let staff_rows = sqlx::query(
        "SELECT s.uuid, s.username, u.is_admin, u.is_moderator, u.email, u.login
         FROM staff_minecraft_accounts s
         JOIN users u ON u.id = s.user_id",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut staff_characters = Vec::with_capacity(staff_rows.len());
    for row in staff_rows {
        let is_adm: bool = row.try_get("is_admin").unwrap_or(false);
        let is_mod: bool = row.try_get("is_moderator").unwrap_or(false);
        let email: String = row.try_get("email").unwrap_or_default();
        let login: String = row.try_get("login").unwrap_or_default();
        let env_adm = check_admin_env(&email, &login);
        if is_adm || env_adm {
            staff_characters.push(InternalStaffCharacter {
                uuid: row.get("uuid"),
                username: row.get("username"),
                rank: "admin".to_string(),
            });
        } else if is_mod {
            staff_characters.push(InternalStaffCharacter {
                uuid: row.get("uuid"),
                username: row.get("username"),
                rank: "moderator".to_string(),
            });
        }
    }

    let staff_names: std::collections::HashSet<String> =
        staff_characters.iter().map(|c| c.username.to_lowercase()).collect();

    let mut state = GLOBAL_ADMIN_STATE.write().await;

    if let Some(tps) = input.tps {
        // The dashboard draws the classic 1m/5m/15m trio; a fourth (or shorter) window
        // is an extra sample we do not need, and a missing one keeps the neutral 20.
        let mut windows = [20.0f64; 3];
        for (slot, value) in windows.iter_mut().zip(tps.iter().take(3)) {
            *slot = *value;
        }
        state.tps = windows;
    }
    if let Some(used) = input.ram_used_mb {
        state.ram_used_mb = used;
    }
    if let Some(total) = input.ram_total_mb {
        state.ram_total_mb = total;
    }
    if let Some(max) = input.ram_max_mb {
        state.ram_max_mb = max;
    }
    if let Some(v) = input.server_version {
        state.server_version = v;
    }
    // After a pause (a panel or game restart) the player list is a fresh start, not news.
    let was_live = state.is_live();
    state.last_metrics_at = Some(std::time::Instant::now());

    let mut events: Vec<(&str, String)> = Vec::new();
    if was_live {
        // Hidden staff stay hidden here too: they neither join nor leave.
        let names = |list: &[AdminOnlinePlayerDto]| -> std::collections::BTreeMap<String, String> {
            list.iter().filter(|p| !p.is_vanished && !p.is_staff_char)
                .map(|p| (p.uuid.clone(), p.username.clone())).collect()
        };
        let (before, after) = (names(&state.online_players), names(&input.online_players));
        events.extend(after.iter().filter(|(id, _)| !before.contains_key(*id)).map(|(id, n)| ("player_joined", format!("{n} uuid={id}"))));
        events.extend(before.iter().filter(|(id, _)| !after.contains_key(*id)).map(|(id, n)| ("player_left", format!("{n} uuid={id}"))));
    }
    events.extend(input.console_logs.iter().filter_map(|line| console_event(line, &staff_names)));
    let mut players = input.online_players;
    for p in &mut players {
        p.is_muted = active_mute_names.contains(&p.username.to_lowercase());
    }
    state.online_players = players;

    let now_ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;

    for log_line in input.console_logs {
        let id = state.next_log_id;
        state.next_log_id += 1;
        if state.console_logs.len() >= 500 {
            state.console_logs.pop_front();
        }
        state.console_logs.push_back(ConsoleLogEntry {
            id,
            text: log_line,
            timestamp: now_ts,
        });
    }

    for res in input.command_results {
        state.completed_commands.insert(res.request_id, (res.output, res.success, std::time::Instant::now()));
    }
    // The dashboard stops waiting after 2.5s and the browser may be gone by then, so
    // anything older is an orphan. Dropping it keeps the map from growing with every
    // command whose tab was closed mid-run.
    state.completed_commands.retain(|_, (_, _, at)| at.elapsed() < std::time::Duration::from_secs(60));

    let now = std::time::Instant::now();
    let new_commands = std::mem::take(&mut state.pending_console_commands);
    let new_moderations = std::mem::take(&mut state.pending_moderation_actions);
    // An action is repeated until the plugin confirms it, because the answer carrying
    // it can be lost. Only briefly: a `stop` that is never confirmed must not still be
    // waiting when the server is back up.
    let waiting = |id: &String, sent: std::time::Instant| {
        input.received_ids.as_ref().is_some_and(|ids| !ids.contains(id))
            && now.duration_since(sent) < ADMIN_ACTION_REPEAT
    };
    state.sent_commands.retain(|(sent, c)| waiting(&c.request_id, *sent));
    state.sent_moderations.retain(|(sent, m)| waiting(&m.id, *sent));
    state.sent_commands.extend(new_commands.into_iter().map(|c| (now, c)));
    state.sent_moderations.extend(new_moderations.into_iter().map(|m| (now, m)));
    let pending_commands: Vec<_> = state.sent_commands.iter().map(|(_, c)| c.clone()).collect();
    let pending_moderations: Vec<_> = state.sent_moderations.iter().map(|(_, m)| m.clone()).collect();

    drop(state);
    for (event, detail) in events {
        let _ = audit(&pool, event, None, Some(&detail), None).await;
    }

    Ok(Json(InternalAdminSyncResponse {
        pending_commands,
        pending_moderations,
        active_mutes,
        active_bans,
        player_prefixes,
        staff_characters,
    }))
}

#[derive(serde::Serialize)]
pub(crate) struct AdminMetricsView {
    pub(crate) tps: [f64; 3],
    pub(crate) ram_used_mb: i64,
    pub(crate) ram_total_mb: i64,
    pub(crate) ram_max_mb: i64,
    pub(crate) server_version: String,
    pub(crate) online_count: usize,
    pub(crate) online_players: Vec<AdminOnlinePlayerDto>,
    pub(crate) is_live: bool,
}

pub(crate) async fn admin_get_metrics(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<AdminMetricsView>, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let state = GLOBAL_ADMIN_STATE.read().await;
    Ok(Json(AdminMetricsView {
        tps: state.tps,
        ram_used_mb: state.ram_used_mb,
        ram_total_mb: state.ram_total_mb,
        ram_max_mb: state.ram_max_mb,
        server_version: state.server_version.clone(),
        online_count: state.online_players.len(),
        online_players: state.online_players.clone(),
        is_live: state.is_live(),
    }))
}
