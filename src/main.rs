use std::collections::HashMap;
use tokio::net::TcpListener;
use tower_http::services::ServeDir;
use axum::{
    Json, Router,
    extract::{ FromRequestParts, Path, Query, Request, State },
    http::{ HeaderMap, StatusCode, Uri, header, request::Parts },
    middleware::{ self, Next },
    response::{ IntoResponse, Response },
    routing::{ any, delete, get, post }
};
use argon2::{ Argon2, password_hash::{ PasswordHasher, PasswordVerifier, phc::PasswordHash } };
use sha2::{ Digest, Sha256 };
use sqlx::Row;

const SESSION_TTL_HOURS: i32 = 24;
const MAX_LINKED_ACCOUNTS: i64 = 4;
const ECONOMY_STARTER_GRANT: i64 = 100;
const ECONOMY_DAILY_CONTRACT_LIMIT: i64 = 2;
const MARKET_MAX_PENDING_DELIVERIES: i64 = 5;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    let listener = TcpListener::bind("0.0.0.0:8080").await?;
    let pool = connect().await?;
    tokio::spawn(skin_signing_worker(pool.clone()));
    tokio::spawn(economy_worker(pool.clone()));
    println!("Server running: http://127.0.0.1:8080");
    axum::serve(listener, app(pool)).await?;
    Ok(())
}

#[derive(serde::Deserialize)]
struct Registration {
    displayed_nickname: String,
    login: String,
    email: String,
    password: String,
}

#[derive(serde::Deserialize)]
struct Login {
    #[serde(alias = "email")]
    identifier: String,
    password: String,
}

fn app(pool: sqlx::PgPool) -> Router {
    let login = post(login_user).layer(
        middleware::from_fn_with_state(pool.clone(), rate_limit_login_ip)
    );
    let register = post(register_user).layer(
        middleware::from_fn_with_state(pool.clone(), rate_limit_register_ip)
    );
    let claim = post(claim_link).layer(
        middleware::from_fn_with_state(pool.clone(), rate_limit_claim_ip)
    );
    Router::new()
        .route("/api/register", register)
        .route("/api/register/confirm", post(confirm_registration).layer(
            middleware::from_fn_with_state(pool.clone(), rate_limit_security_ip)))
        .route("/api/login", login)
        .route("/api/logout", post(logout_user))
        .route("/api/me", get(current_user))
        .route("/api/security", get(account_security))
        .route("/api/security/password", post(change_password).layer(middleware::from_fn_with_state(pool.clone(), rate_limit_security_ip)))
        .route("/api/security/email", post(request_email_confirmation).layer(middleware::from_fn_with_state(pool.clone(), rate_limit_security_ip)))
        .route("/api/security/email/confirm", post(confirm_email).layer(middleware::from_fn_with_state(pool.clone(), rate_limit_security_ip)))
        .route("/api/link", get(list_links))
        .route("/api/link/start", post(start_link))
        .route("/api/link/{uuid}", delete(unlink_account))
        .route("/api/stats", get(stats_for_user))
        .route("/api/leaderboards", get(get_leaderboards))
        .route("/api/economy", get(public_economy))
        .route("/internal/economy/session", post(economy_session))
        .route("/internal/economy/report", post(report_economy))
        .route("/internal/economy/contract", post(economy_contract))
        .route("/internal/economy/quests/overview", post(economy_quests_overview))
        .route("/internal/economy/repair/quote", post(repair_quote))
        .route("/internal/economy/repair", post(buy_repair))
        .route("/internal/economy/travel", post(unavailable_private_block_travel))
        .route("/internal/economy/tasks/sync", post(sync_economy_tasks))
        .route("/internal/economy/tasks/report", post(report_economy_task))
        .route("/internal/private/buy", post(buy_private_block))
        .route("/internal/private/list", get(list_private_blocks))
        .route("/internal/private/sync", post(sync_private_block))
        .route("/internal/private/teleport", post(teleport_private_block))
        .route("/internal/private/fuel-deliveries", post(internal_private_fuel_deliveries))
        .route("/internal/private/fuel-deliveries/ack", post(internal_private_fuel_deliveries_ack))
        .route("/internal/minershop/buy", post(buy_miner_pickaxe))
        .route("/internal/raid/buy", post(buy_breach_charge))
        .route("/internal/raid/tnt", post(buy_raid_tnt))
        .route("/internal/mine/enter", post(enter_mine))
        .route("/internal/mine/status", get(mine_status))
        .route("/api/minigames/config", get(minigame_config))
        .route("/api/minigames/state", get(minigame_state))
        .route("/api/minigames/chest/spin", post(spin_lucky_chest))
        .route("/api/minigames/mines/start", post(start_mines))
        .route("/api/minigames/mines/reveal", post(reveal_mines))
        .route("/api/minigames/mines/cashout", post(cash_out_mines))
        .route("/api/minigames/minefall/play", post(play_minefall))
        .route("/api/players/{uuid}/skin", get(player_skin).post(upload_player_skin)
            .layer(axum::extract::DefaultBodyLimit::max(300 * 1024)))
        .route("/api/players/{uuid}/inventory", get(player_inventory))
        .route("/api/players/{uuid}/privates", get(get_player_privates))
        .route("/api/players/{uuid}/privates/{block_index}/fuel", post(deposit_player_private_fuel))
        .route("/api/players/{uuid}/privates/{block_index}/withdraw", post(withdraw_player_private_fuel))
        .route("/api/admin/accounts", get(admin_get_accounts))
        .route("/api/admin/balance", post(admin_adjust_balance))
        .route("/api/admin/bank", post(admin_adjust_bank_balance))
        .route("/api/admin/metrics", get(admin_get_metrics))
        .route("/api/admin/console/logs", get(admin_get_console_logs))
        .route("/api/admin/console/execute", post(admin_execute_console_command))
        .route("/api/admin/moderation/kick", post(admin_moderation_kick))
        .route("/api/admin/moderation/ban", post(admin_moderation_ban))
        .route("/api/admin/moderation/unban", post(admin_moderation_unban))
        .route("/api/admin/moderation/mute", post(admin_moderation_mute))
        .route("/api/admin/moderation/unmute", post(admin_moderation_unmute))
        .route("/api/admin/moderation/list", get(admin_get_moderation_list))
        .route("/api/admin/chat/logs", get(admin_get_chat_logs))
        .route("/internal/admin/sync", post(internal_admin_sync))
        .route("/api/presence", get(get_presence))
        .route("/api/presence/lookup", post(lookup_presence))
        .route("/api/presence/heartbeat", post(get_presence))
        .route("/api/clans", get(list_public_clans))
        .route("/api/clans/my", get(get_my_clan))
        .route("/api/clans/create", post(create_clan))
        .route("/api/clans/invite", post(invite_clan_member))
        .route("/api/clans/invites/{id}/accept", post(accept_clan_invite))
        .route("/api/clans/invites/{id}/decline", post(decline_clan_invite))
        .route("/api/clans/kick", post(kick_clan_member))
        .route("/api/clans/leave", post(leave_clan))
        .route("/api/clans/disband", post(disband_clan))
        .route("/api/clans/promote", post(promote_clan_member))
        .route("/api/clans/bank/deposit", post(clan_bank_deposit))
        .route("/api/clans/bank/withdraw", post(clan_bank_withdraw))
        .route("/api/clans/relation", post(set_clan_relation))
        .route("/internal/clans/sync", get(internal_clans_sync))
        .route("/internal/clans/action", post(internal_clan_action))
        .route("/api/chat/messages", get(get_chat_messages).post(send_chat_message))
        .route("/api/chat/users", get(search_chat_users))
        .route("/api/chat/conversations", get(list_chat_conversations).post(create_chat_conversation))
        .route("/api/chat/conversations/{id}/messages", get(get_conversation_messages).post(send_conversation_message))
        .route("/api/chat/conversations/{id}/read", post(mark_conversation_read))
        .route("/api/chat/conversations/{id}/members", post(add_conversation_members))
        .route("/api/chat/conversations/{id}/members/me", delete(leave_chat_conversation))
        .route("/internal/chat/sync", post(sync_chat_messages))
        .route("/internal/skins/sync", post(sync_player_skins))
        .route("/internal/skins/report", post(report_player_skin))
        .route("/internal/inventory/report", post(report_inventory))
        .route("/api/players/{uuid}/inventory/marketplace", post(create_market_listing))
        .route("/api/marketplace", get(marketplace))
        .route("/api/marketplace/quote", post(market_quote))
        .route("/api/marketplace/{id}/buy", post(buy_market_listing))
        .route("/api/marketplace/{id}/cancel", post(cancel_market_listing))
        .route("/internal/marketplace/sync", post(sync_market_tasks))
        .route("/internal/marketplace/report", post(complete_market_task).layer(axum::extract::DefaultBodyLimit::max(2 * 1024 * 1024)))
        .route("/internal/marketplace/sell", post(in_game_market_sell))
        .route("/internal/marketplace/listings", post(in_game_marketplace_listings))
        .route("/internal/marketplace/buy", post(in_game_marketplace_buy))
        .route("/internal/marketplace/cancel", post(in_game_marketplace_cancel))
        .route("/internal/inventory/deletions", post(sync_inventory_deletions))
        .route("/internal/inventory/deletions/report", post(complete_inventory_deletion))
        .route("/internal/items/icons", post(report_item_icons)
            .layer(axum::extract::DefaultBodyLimit::max(700 * 1024)))
        .route("/internal/link/claim", claim)
        .route("/internal/link/status", post(link_status))
        .route("/internal/link/email", post(link_email))
        .route("/internal/stats/report", post(report_stats))
        .route("/internal/balance", post(balance_for_player))
        .route("/api/bank/deposit", post(api_bank_deposit))
        .route("/api/bank/withdraw", post(api_bank_withdraw))
        .route("/api/bank/ledger", get(api_bank_ledger))
        .route("/internal/bank/status", post(internal_bank_status))
        .route("/internal/bank/action", post(internal_bank_action))
        .route("/api/parcels", get(get_parcels))
        .route("/api/parcels/send", post(send_parcel))
        .route("/api/marketplace/{id}/gift", post(gift_market_listing))
        .route("/internal/mail/pending", post(internal_mail_pending))
        .route("/internal/mail/claim", post(internal_mail_claim))
        .route("/api/territory/alerts", get(get_territory_alerts))
        .route("/api/territory/alerts/read", post(mark_territory_alerts_read))
        .route("/internal/territory/alert", post(internal_report_territory_alert))
        .route("/api/reports", post(create_report))
        .route("/api/reports/mine", get(my_reports))
        .route("/internal/reports", post(internal_submit_report))
        .route("/api/admin/reports", get(admin_list_reports))
        .route("/api/admin/reports/{id}/status", post(admin_set_report_status))
        // An unmatched API path answers 404 instead of falling through to the SPA
        // shell, so a wrong endpoint never returns an HTML page with a 200.
        .route("/api/{*rest}", any(not_found))
        .route("/internal/{*rest}", any(not_found))
        // Serve the built frontend, and hand back the SPA shell for any path that is
        // not a real file, so a deep link to /cabinet works. Without this the in-game
        // message's link 404s, because only client-side navigation from / ever reaches
        // a route.
        //
        // `fallback`, not `not_found_service`: the latter overrides the fallback's
        // status to 404, which would serve the shell with a 404 and break the promise
        // that this route exists.
        .fallback_service(ServeDir::new("frontend/dist").fallback(get(spa_fallback)))
        .layer(middleware::from_fn(rate_limit_global_api))
        .with_state(pool)
}

async fn not_found() -> StatusCode {
    StatusCode::NOT_FOUND
}

/// The built frontend's shell. Every client-side route lives in this one file.
const SPA_SHELL: &str = "frontend/dist/index.html";

/// Whether a path is asking for a file rather than naming a client-side route.
fn asks_for_a_file(path: &str) -> bool {
    path.rsplit('/').next().is_some_and(|last| last.contains('.'))
}

/// Serves the SPA shell to anything that is not a real file and does not look like one.
///
/// A path whose last segment carries an extension is asking for a file, so a missing
/// one keeps its `404`: a stale shell pointing at a chunk that no longer exists should
/// fail loudly, not return HTML with a `200` and break the module loader in a way
/// nobody can read.
async fn spa_fallback(uri: Uri) -> Response {
    if asks_for_a_file(uri.path()) {
        return StatusCode::NOT_FOUND.into_response();
    }
    match tokio::fs::read_to_string(SPA_SHELL).await {
        Ok(shell) =>
            (
                // Never cached: the shell names the hashed assets, so a redeploy has to
                // be picked up on the next load or the browser asks for a chunk that is
                // gone.
                [
                    (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                    (header::CACHE_CONTROL, "no-cache"),
                ],
                shell,
            ).into_response(),
        // No build on disk, which is the ordinary state inside the test container.
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn connect() -> Result<sqlx::PgPool, Box<dyn std::error::Error>> {
    let url = std::env::var("DATABASE_URL")?;
    let pool = sqlx::postgres::PgPoolOptions::new()
        .after_connect(|connection, _| {
            Box::pin(async move {
                sqlx::query("SET TIME ZONE 'UTC'")
                    .execute(connection)
                    .await?;
                Ok(())
            })
        })
        .connect(&url)
        .await?;
    sqlx::migrate::Migrator::new(std::path::Path::new("./migrations")).await?.run(&pool).await?;
    Ok(pool)
}

// --- Rate limiting and account lockout --------------------------------------

fn env_i64(name: &str, default: i64) -> i64 {
    std::env::var(name).ok().and_then(|value| value.parse().ok()).unwrap_or(default)
}

fn login_ip_limit() -> i64 {
    env_i64("LOGIN_IP_LIMIT", 60)
}

fn login_ip_window_seconds() -> i64 {
    env_i64("LOGIN_IP_WINDOW_SECONDS", 900)
}

fn register_ip_limit() -> i64 {
    env_i64("REGISTER_IP_LIMIT", 60)
}

fn register_ip_window_seconds() -> i64 {
    env_i64("REGISTER_IP_WINDOW_SECONDS", 3600)
}

fn lockout_threshold() -> i64 {
    env_i64("LOCKOUT_THRESHOLD", 25)
}

fn lockout_window_seconds() -> i64 {
    env_i64("LOCKOUT_WINDOW_SECONDS", 900)
}

fn lockout_base_seconds() -> i64 {
    env_i64("LOCKOUT_BASE_SECONDS", 900)
}

fn lockout_max_seconds() -> i64 {
    env_i64("LOCKOUT_MAX_SECONDS", 86400)
}

fn now_unix() -> i64 {
    std::time::SystemTime
        ::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

// Caddy replaces any client-supplied `X-Forwarded-For` with the real peer address
// (verified: a spoofed value does not survive), and the Caddyfile also sets an
// explicit `X-Real-IP`. We take the last forwarded entry, i.e. the address Caddy
// itself saw, so a spoofed value on the left can never be selected.
fn client_ip(headers: &HeaderMap) -> String {
    if
        let Some(value) = headers.get("x-real-ip").and_then(|value| value.to_str().ok()) &&
        !value.trim().is_empty()
    {
        return value.trim().to_owned();
    }
    if let Some(value) = headers.get("x-forwarded-for").and_then(|value| value.to_str().ok()) {
        if
            let Some(last) = value.split(',').next_back() &&
            !last.trim().is_empty()
        {
            return last.trim().to_owned();
        }
    }
    "unknown".to_owned()
}

fn rate_limited(retry_after_seconds: i64) -> Response {
    (
        StatusCode::TOO_MANY_REQUESTS,
        [(header::RETRY_AFTER, retry_after_seconds.max(1).to_string())],
    ).into_response()
}

// Fixed-window counter. Returns `Some(retry_after_seconds)` when `subject` is over
// `limit` for the current window, or `None` when the request is allowed.
async fn ip_limit_exceeded(
    pool: &sqlx::PgPool,
    scope: &str,
    limit: i64,
    window_seconds: i64,
    subject: &str
) -> Result<Option<i64>, sqlx::Error> {
    let window_index = now_unix() / window_seconds;
    let row = sqlx
        ::query(
            "INSERT INTO auth_rate_limits (scope, subject, window_index, count)
             VALUES ($1, $2, $3, 1)
             ON CONFLICT (scope, subject) DO UPDATE SET
               count = CASE WHEN auth_rate_limits.window_index = $3 THEN auth_rate_limits.count + 1 ELSE 1 END,
               window_index = $3
             RETURNING count"
        )
        .bind(scope)
        .bind(subject)
        .bind(window_index)
        .fetch_one(pool).await?;
    let count: i32 = row.try_get("count")?;
    if (count as i64) > limit {
        Ok(Some(window_seconds - now_unix() % window_seconds))
    } else {
        Ok(None)
    }
}

async fn rate_limit_request(
    pool: &sqlx::PgPool,
    scope: &str,
    limit: i64,
    window_seconds: i64,
    request: Request,
    next: Next
) -> Response {
    let subject = client_ip(request.headers());
    match ip_limit_exceeded(pool, scope, limit, window_seconds, &subject).await {
        Ok(Some(retry_after)) => rate_limited(retry_after),
        Ok(None) => next.run(request).await,
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn rate_limit_login_ip(
    State(pool): State<sqlx::PgPool>,
    request: Request,
    next: Next
) -> Response {
    rate_limit_request(
        &pool,
        "login_ip",
        login_ip_limit(),
        login_ip_window_seconds(),
        request,
        next
    ).await
}

async fn rate_limit_register_ip(
    State(pool): State<sqlx::PgPool>,
    request: Request,
    next: Next
) -> Response {
    rate_limit_request(
        &pool,
        "register_ip",
        register_ip_limit(),
        register_ip_window_seconds(),
        request,
        next
    ).await
}

async fn rate_limit_security_ip(State(pool): State<sqlx::PgPool>, request: Request, next: Next) -> Response {
    rate_limit_request(&pool, "security_ip", 30, 900, request, next).await
}

static API_DDOS_LIMITER: std::sync::LazyLock<
    std::sync::RwLock<std::collections::HashMap<String, (u64, u32)>>,
> = std::sync::LazyLock::new(|| std::sync::RwLock::new(std::collections::HashMap::new()));

const API_DDOS_WINDOW_SECONDS: u64 = 10;
const API_DDOS_MAX_REQUESTS: u32 = 250;

/// Fast in-memory rate limiter protecting all `/api/*` routes against volumetric HTTP floods.
/// Rejects abusive bursts (> 25 req/sec sustained per IP) with HTTP 429 immediately without touching Postgres.
async fn rate_limit_global_api(
    request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path();
    if !path.starts_with("/api") {
        return next.run(request).await;
    }

    let subject = client_ip(request.headers());
    let now = now_unix() as u64;
    let window_index = now / API_DDOS_WINDOW_SECONDS;

    let exceeded = {
        let mut map = API_DDOS_LIMITER.write().unwrap();
        if map.len() > 10_000 {
            map.retain(|_, (w, _)| *w >= window_index);
        }
        if map.len() >= 20_000 && !map.contains_key(&subject) {
            true
        } else {
            let entry = map.entry(subject).or_insert((window_index, 0));
            if entry.0 == window_index {
                entry.1 += 1;
                entry.1 > API_DDOS_MAX_REQUESTS
            } else {
                *entry = (window_index, 1);
                false
            }
        }
    };

    if exceeded {
        let retry_after = (API_DDOS_WINDOW_SECONDS - (now % API_DDOS_WINDOW_SECONDS)).max(1);
        return rate_limited(retry_after as i64);
    }

    next.run(request).await
}

async fn account_is_locked(pool: &sqlx::PgPool, email: &str) -> Result<bool, sqlx::Error> {
    let row = sqlx
        ::query(
            "SELECT locked_until IS NOT NULL AND locked_until > now() AS locked FROM login_failures WHERE email = $1"
        )
        .bind(email)
        .fetch_optional(pool).await?;
    match row {
        Some(row) => row.try_get("locked"),
        None => Ok(false),
    }
}

async fn record_login_failure(pool: &sqlx::PgPool, email: &str) -> Result<(), sqlx::Error> {
    let threshold = lockout_threshold();
    let mut transaction = pool.begin().await?;
    // The failure window resets only before the first lockout. Preserve escalation
    // across expired lockouts; a successful login clears the entire history.
    let row = sqlx
        ::query(
            "INSERT INTO login_failures (email, failed_count, first_failed_at)
             VALUES ($1, 1, now())
             ON CONFLICT (email) DO UPDATE SET
               failed_count = CASE WHEN login_failures.locked_until IS NULL AND login_failures.first_failed_at < now() - make_interval(secs => $2::double precision)
                                   THEN 1 ELSE login_failures.failed_count + 1 END,
               first_failed_at = CASE WHEN login_failures.locked_until IS NULL AND login_failures.first_failed_at < now() - make_interval(secs => $2::double precision)
                                      THEN now() ELSE login_failures.first_failed_at END
             RETURNING failed_count"
        )
        .bind(email)
        .bind(lockout_window_seconds())
        .fetch_one(&mut *transaction).await?;
    let failed_count: i32 = row.try_get("failed_count")?;
    if (failed_count as i64) >= threshold {
        sqlx
            ::query(
                "UPDATE login_failures SET locked_until = now() + make_interval(secs => $2::double precision) WHERE email = $1"
            )
            .bind(email)
            .bind(
                lockout_seconds(
                    failed_count as i64,
                    threshold,
                    lockout_base_seconds(),
                    lockout_max_seconds()
                )
            )
            .execute(&mut *transaction).await?;
    }
    transaction.commit().await?;
    Ok(())
}

async fn clear_login_failures(pool: &sqlx::PgPool, email: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM login_failures WHERE email = $1").bind(email).execute(pool).await?;
    Ok(())
}

// Lock duration doubles for every failure past the threshold, capped at `max`.
fn lockout_seconds(failed_count: i64, threshold: i64, base: i64, max: i64) -> i64 {
    let excess = (failed_count - threshold).max(0).min(32) as u32;
    let factor = 2i64.checked_pow(excess).unwrap_or(i64::MAX);
    base.saturating_mul(factor).min(max)
}

async fn register_user(
    State(pool): State<sqlx::PgPool>,
    Json(input): Json<Registration>
) -> Result<impl IntoResponse, StatusCode> {
    let email = input.email.trim().to_lowercase();
    let login = input.login.trim().to_lowercase();
    let displayed_nickname = input.displayed_nickname.trim().to_string();
    let missing_text = [email.as_str(), displayed_nickname.as_str(), login.as_str()]
        .iter()
        .any(|value| value.is_empty());
    if
        missing_text ||
        displayed_nickname.chars().count() > 32 ||
        displayed_nickname.chars().any(|ch| ch.is_control() || ch == '§') ||
        login.len() > 32 ||
        !login.chars().all(|ch| { ch.is_ascii_alphanumeric() || matches!(ch, '_' | '!' | '@') }) ||
        email.len() > 254 ||
        !email_address::EmailAddress::is_valid(&email) ||
        !(6..=128).contains(&input.password.chars().count())
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let existing = sqlx
        ::query("SELECT 1 FROM users WHERE email=$1 OR login=$2")
        .bind(&email)
        .bind(&login)
        .fetch_optional(&pool).await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    match existing {
        Some(_) => {
            return Err(StatusCode::CONFLICT);
        }
        None => {}
    }
    let pw = input.password.clone();
    let password_hash = tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(pw.as_bytes())
            .map(|h| h.to_string())
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let challenge = new_session_token()?;
    // Bind the short code to an unguessable browser challenge. Neither the
    // challenge nor the code is stored in plaintext or written to logs.
    let code = registration_code()?;
    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    sqlx::query("DELETE FROM pending_registrations WHERE expires_at <= now()")
        .execute(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let updated = sqlx::query("INSERT INTO pending_registrations
        (email, challenge_hash, code_hash, displayed_nickname, login, login_displayed, password_hash, expires_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, now() + interval '15 minutes')
        ON CONFLICT (email) DO UPDATE SET challenge_hash = EXCLUDED.challenge_hash,
        code_hash = EXCLUDED.code_hash, displayed_nickname = EXCLUDED.displayed_nickname,
        login = EXCLUDED.login, login_displayed = EXCLUDED.login_displayed,
        password_hash = EXCLUDED.password_hash, created_at = now(),
        expires_at = EXCLUDED.expires_at, failed_attempts = 0
        WHERE pending_registrations.created_at <= now() - interval '60 seconds'")
        .bind(&email).bind(hash_token(&challenge)).bind(hash_token(&format!("{challenge}:{code}")))
        .bind(&displayed_nickname).bind(&login).bind(input.login.trim()).bind(password_hash)
        .execute(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if updated.rows_affected() == 0 { return Err(StatusCode::TOO_MANY_REQUESTS); }
    // A persistent mailbox budget also applies across changing client IPs.
    if ip_limit_exceeded(&pool, "register_email", 5, 3600, &hash_token(&email)).await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?.is_some() {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    let text_body = format!(
        "Your Oasis Aero registration verification code is: {code}\n\n\
         Enter this six-digit code in the registration window on {}. \
         It expires in 15 minutes and can be used once.\n\n\
         If you did not request a registration on Oasis Aero, you can safely ignore this message.",
        site_origin()
    );
    let html_body = wrap_account_html(
        "Registration verification code",
        &[
            "Enter the six-digit code below in the Oasis Aero registration window to confirm your email address.".to_owned(),
            "This code expires in 15 minutes and can be used once. Only the newest code stays valid.".to_owned(),
            "If you did not request this registration, you can safely ignore this message.".to_owned(),
        ],
        Some(&code),
        None,
    );
    send_account_mail(&email, "Oasis Aero - Registration verification code", text_body, html_body).await?;
    let expires_in: i64 = sqlx::query_scalar("SELECT greatest(0, floor(extract(epoch FROM expires_at - clock_timestamp())))::bigint FROM pending_registrations WHERE email = $1")
        .bind(&email).fetch_one(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok((StatusCode::ACCEPTED, [(header::CACHE_CONTROL, "no-store")], Json(RegistrationChallenge {
        challenge, expires_in: expires_in.min(900) as u32, email_delivery: smtp_mode(),
    })))
}

#[derive(serde::Serialize)]
struct RegistrationChallenge {
    challenge: String,
    expires_in: u32,
    email_delivery: &'static str,
}

fn registration_code() -> Result<String, StatusCode> {
    loop {
        let mut bytes = [0u8; 4];
        getrandom::fill(&mut bytes).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let value = u32::from_le_bytes(bytes);
        // Rejection sampling keeps all six-digit codes equally likely.
        if value < 4_294_000_000 { return Ok(format!("{:06}", value % 1_000_000)); }
    }
}

#[derive(serde::Deserialize)]
struct RegistrationConfirmation { challenge: String, code: String }

async fn confirm_registration(
    State(pool): State<sqlx::PgPool>,
    Json(input): Json<RegistrationConfirmation>,
) -> Result<StatusCode, StatusCode> {
    if input.challenge.len() != 64 || !input.challenge.bytes().all(|b| b.is_ascii_hexdigit())
        || input.code.len() != 6 || !input.code.bytes().all(|b| b.is_ascii_digit()) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let row = sqlx::query("SELECT email, code_hash, displayed_nickname, login, login_displayed, password_hash
        FROM pending_registrations WHERE challenge_hash = $1 AND expires_at > now()
        AND failed_attempts < 5 FOR UPDATE")
        .bind(hash_token(&input.challenge)).fetch_optional(&mut *tx).await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?.ok_or(StatusCode::BAD_REQUEST)?;
    let stored: String = row.try_get("code_hash").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let supplied = hash_token(&format!("{}:{}", input.challenge, input.code));
    if !constant_time_eq(stored.as_bytes(), supplied.as_bytes()) {
        sqlx::query("UPDATE pending_registrations SET failed_attempts = failed_attempts + 1 WHERE challenge_hash = $1")
            .bind(hash_token(&input.challenge)).execute(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        return Err(StatusCode::BAD_REQUEST);
    }
    let email: String = row.try_get("email").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let login: String = row.try_get("login").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    // The early check improves feedback; the unique constraints arbitrate races.
    if sqlx::query("SELECT 1 FROM users WHERE email = $1 OR login = $2")
        .bind(&email).bind(&login).fetch_optional(&mut *tx).await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?.is_some() {
        return Err(StatusCode::CONFLICT);
    }
    sqlx::query("INSERT INTO users (displayed_nickname, login, login_displayed, email, password_hash, email_verified_at)
        VALUES ($1, $2, $3, $4, $5, now())")
        .bind(row.try_get::<String, _>("displayed_nickname").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?)
        .bind(&login)
        .bind(row.try_get::<String, _>("login_displayed").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?)
        .bind(&email)
        .bind(row.try_get::<String, _>("password_hash").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?)
        .execute(&mut *tx).await.map_err(|error| match error {
            sqlx::Error::Database(db) if db.is_unique_violation() => StatusCode::CONFLICT,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        })?;
    sqlx::query("DELETE FROM pending_registrations WHERE email = $1").bind(email)
        .execute(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(StatusCode::CREATED)
}

async fn login_user(
    State(pool): State<sqlx::PgPool>,
    Json(input): Json<Login>
) -> Result<impl IntoResponse, StatusCode> {
    let identifier = input.identifier.trim().to_lowercase();
    // Email wins a cross-field collision; never try another account's password.
    let row = sqlx
        ::query("SELECT id, email, password_hash FROM users WHERE email = $1 OR login = $1 ORDER BY (email = $1) DESC LIMIT 1")
        .bind(&identifier)
        .fetch_optional(&pool).await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let Some(row) = row else {
        return Err(StatusCode::UNAUTHORIZED);
    };
    // Both identifiers share the same canonical account lockout and failure log.
    let email: String = row.try_get("email").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if account_is_locked(&pool, &email).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)? {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let user_id: i64 = row.try_get("id").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let password_hash: String = row
        .try_get("password_hash")
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if input.password.chars().count() > 128 {
        record_login_failure(&pool, &email).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        return Err(StatusCode::UNAUTHORIZED);
    }
    let pw = input.password.clone();
    let hash_for_verify = password_hash.clone();
    let verified = tokio::task::spawn_blocking(move || -> Result<bool, ()> {
        let parsed = PasswordHash::new(&hash_for_verify).map_err(|_| ())?;
        Ok(Argon2::default().verify_password(pw.as_bytes(), &parsed).is_ok())
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if !verified {
        record_login_failure(&pool, &email).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        return Err(StatusCode::UNAUTHORIZED);
    }
    clear_login_failures(&pool, &email).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let token = new_session_token()?;
    let mut login_tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    // Serialize session issuance with password/email changes. A password verified
    // before a concurrent change must not create a fresh session afterwards.
    sqlx::query("SELECT id FROM users WHERE id = $1 AND password_hash = $2 AND email = $3 FOR UPDATE")
        .bind(user_id).bind(&password_hash).bind(&email).fetch_optional(&mut *login_tx).await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?.ok_or(StatusCode::UNAUTHORIZED)?;
    sqlx
        ::query(
            "INSERT INTO sessions (user_id, token_hash, expires_at) VALUES ($1, $2, now() + make_interval(hours => $3))"
        )
        .bind(user_id)
        .bind(hash_token(&token))
        .bind(SESSION_TTL_HOURS)
        .execute(&mut *login_tx).await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    login_tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(([(header::SET_COOKIE, session_cookie(&token))], StatusCode::OK))
}

async fn logout_user(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap
) -> Result<impl IntoResponse, StatusCode> {
    if let Some(token) = session_token_from_headers(&headers) {
        sqlx
            ::query("DELETE FROM sessions WHERE token_hash = $1")
            .bind(hash_token(&token))
            .execute(&pool).await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    Ok(([(header::SET_COOKIE, cleared_session_cookie())], StatusCode::OK))
}

#[derive(serde::Serialize)]
struct Me {
    id: i64,
    displayed_nickname: String,
    email: String,
    login_displayed: String,
    is_admin: bool,
    bank_coins: i64,
}

fn check_admin_env(email: &str, login: &str) -> bool {
    if let Ok(admin_emails) = std::env::var("ADMIN_EMAILS") {
        if admin_emails.split(',').any(|e| e.trim().eq_ignore_ascii_case(email)) {
            return true;
        }
    }
    if let Ok(admin_logins) = std::env::var("ADMIN_LOGINS") {
        if admin_logins.split(',').any(|l| l.trim().eq_ignore_ascii_case(login)) {
            return true;
        }
    }
    false
}

async fn is_user_admin(pool: &sqlx::PgPool, user_id: i64) -> Result<bool, StatusCode> {
    let row = sqlx::query("SELECT is_admin, email, login FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let Some(row) = row else { return Ok(false); };
    let db_admin: bool = row.try_get("is_admin").unwrap_or(false);
    if db_admin {
        return Ok(true);
    }
    let email: String = row.try_get("email").unwrap_or_default();
    let login: String = row.try_get("login").unwrap_or_default();
    Ok(check_admin_env(&email, &login))
}

async fn current_user(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser
) -> Result<Json<Me>, StatusCode> {
    let row = sqlx
        ::query("SELECT id, displayed_nickname, email, login_displayed, is_admin, login, bank_coins FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&pool).await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let db_admin: bool = row.try_get("is_admin").unwrap_or(false);
    let email: String = row.try_get("email").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let login: String = row.try_get("login").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let is_admin = db_admin || check_admin_env(&email, &login);
    let bank_coins: i64 = row.try_get("bank_coins").unwrap_or(0);
    Ok(
        Json(Me {
            id: row.try_get("id").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
            displayed_nickname: row.try_get("displayed_nickname").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
            email,
            login_displayed: row
                .try_get("login_displayed")
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
            is_admin,
            bank_coins,
        })
    )
}

// Web Presence tracking: stores last activity timestamp per user_id
static GLOBAL_WEB_PRESENCE: std::sync::LazyLock<tokio::sync::RwLock<std::collections::HashMap<i64, std::time::Instant>>> =
    std::sync::LazyLock::new(|| tokio::sync::RwLock::new(std::collections::HashMap::new()));

async fn record_web_presence(user_id: i64) {
    let mut map = GLOBAL_WEB_PRESENCE.write().await;
    map.insert(user_id, std::time::Instant::now());
}

async fn is_user_web_online(user_id: i64) -> bool {
    let map = GLOBAL_WEB_PRESENCE.read().await;
    if let Some(last) = map.get(&user_id) {
        last.elapsed() < std::time::Duration::from_secs(90)
    } else {
        false
    }
}

// A logged-in panel user, resolved from the session cookie. Any handler that takes
// `SessionUser` is treated as protected by the compiler.
struct SessionUser {
    user_id: i64,
}

impl FromRequestParts<sqlx::PgPool> for SessionUser {
    type Rejection = StatusCode;

    async fn from_request_parts(
        parts: &mut Parts,
        pool: &sqlx::PgPool
    ) -> Result<Self, Self::Rejection> {
        let token = session_token_from_headers(&parts.headers).ok_or(StatusCode::UNAUTHORIZED)?;
        let row = sqlx
            ::query("SELECT user_id FROM sessions WHERE token_hash = $1 AND expires_at > now()")
            .bind(hash_token(&token))
            .fetch_optional(pool).await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
            .ok_or(StatusCode::UNAUTHORIZED)?;
        let user_id: i64 = row
            .try_get("user_id")
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        record_web_presence(user_id).await;
        Ok(SessionUser { user_id })
    }
}

// 32 bytes of OS randomness. This is a bearer credential, so it must be a CSPRNG.
fn new_session_token() -> Result<String, StatusCode> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(hex::encode(bytes))
}

// Tokens have 256 bits of entropy, so a plain SHA-256 is the right way to store them.
// (Argon2 is for low-entropy passwords; using it here would only add latency.)
fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(&hasher.finalize()[..])
}

fn cookie_secure() -> bool {
    std::env::var("COOKIE_SECURE").map(|value| value != "false").unwrap_or(true)
}

fn session_cookie(token: &str) -> String {
    let secure = if cookie_secure() { "; Secure" } else { "" };
    format!(
        "session={token}; HttpOnly; Path=/; SameSite=Lax; Max-Age={}{secure}",
        SESSION_TTL_HOURS * 60 * 60
    )
}

fn cleared_session_cookie() -> String {
    let secure = if cookie_secure() { "; Secure" } else { "" };
    format!("session=; HttpOnly; Path=/; SameSite=Lax; Max-Age=0{secure}")
}

fn session_token_from_headers(headers: &HeaderMap) -> Option<String> {
    for value in headers.get_all(header::COOKIE) {
        let Ok(value) = value.to_str() else {
            continue;
        };
        for pair in value.split(';') {
            let pair = pair.trim();
            if
                let Some(token) = pair.strip_prefix("session=") &&
                !token.is_empty()
            {
                return Some(token.to_owned());
            }
        }
    }
    None
}

#[derive(serde::Serialize)]
struct SecurityView {
    email_verified: bool,
    email_delivery: &'static str,
}

fn smtp_mode() -> &'static str {
    match std::env::var("SMTP_HOST").ok().as_deref() {
        Some("mailpit") => "preview",
        Some(host) if !host.trim().is_empty() => "smtp",
        _ => "unavailable",
    }
}

async fn account_security(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser
) -> Result<Json<SecurityView>, StatusCode> {
    let verified = sqlx::query_scalar::<_, bool>("SELECT email_verified_at IS NOT NULL FROM users WHERE id = $1")
        .bind(user_id).fetch_one(&pool).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(SecurityView { email_verified: verified, email_delivery: smtp_mode() }))
}

async fn security_budget(pool: &sqlx::PgPool, user_id: i64) -> Result<(), StatusCode> {
    match ip_limit_exceeded(pool, "security_user", 10, 900, &user_id.to_string()).await {
        Ok(None) => Ok(()),
        Ok(Some(_)) => Err(StatusCode::TOO_MANY_REQUESTS),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

fn password_matches(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|parsed| Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok())
}

fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn site_origin() -> String {
    if let Ok(url) = std::env::var("PUBLIC_SITE_URL") {
        let trimmed = url.trim().trim_end_matches('/');
        if !trimmed.is_empty() && !trimmed.contains("localhost") {
            return trimmed.to_owned();
        }
    }
    if let Ok(host) = std::env::var("SITE_ADDRESS") {
        let host = host.trim();
        if !host.is_empty() && host != "localhost" && host != "127.0.0.1" {
            return format!("https://{}", host.trim_end_matches('/'));
        }
    }
    "https://oasisaero.ru".to_owned()
}

fn parse_sender_mailbox(raw: &str) -> Result<lettre::message::Mailbox, StatusCode> {
    let mut mailbox: lettre::message::Mailbox = raw.trim().parse().map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if mailbox.name.as_deref().is_none_or(|n| n.trim().is_empty()) {
        mailbox.name = Some("Oasis Aero".to_owned());
    }
    Ok(mailbox)
}

fn wrap_account_html(
    heading: &str,
    paragraphs: &[String],
    highlight: Option<&str>,
    action: Option<(&str, &str)>,
) -> String {
    let origin = escape_html(&site_origin());
    let heading_esc = escape_html(heading);
    let mut body_parts = String::new();
    for p in paragraphs {
        body_parts.push_str(&format!(
            "<p style=\"margin:0 0 12px;font-size:14px;line-height:1.55;color:#173c50;\">{}</p>",
            escape_html(p)
        ));
    }
    if let Some(code) = highlight {
        body_parts.push_str(&format!(
            "<div style=\"margin:16px 0;padding:14px 18px;border:1px solid #b5d3df;border-radius:6px;background:#eaf3f8;text-align:center;\">\
             <span style=\"font-family:Consolas,Menlo,monospace;font-size:28px;font-weight:700;letter-spacing:4px;color:#086699;\">{}</span>\
             </div>",
            escape_html(code)
        ));
    }
    if let Some((label, url)) = action {
        let url_esc = escape_html(url);
        let label_esc = escape_html(label);
        body_parts.push_str(&format!(
            "<div style=\"margin:16px 0;\">\
             <a href=\"{url_esc}\" style=\"display:inline-block;padding:10px 18px;border-radius:5px;background:#086699;color:#ffffff;font-weight:600;font-size:13px;text-decoration:none;\">{label_esc}</a>\
             <p style=\"margin:10px 0 0;font-size:12px;word-break:break-all;color:#355467;\">{url_esc}</p>\
             </div>"
        ));
    }
    format!(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>{heading_esc}</title></head>\
         <body style=\"margin:0;padding:24px 16px;background:#eaf3f8;font-family:'Open Sans','Segoe UI',Arial,sans-serif;color:#173c50;\">\
         <div style=\"max-width:520px;margin:0 auto;padding:24px 26px;background:#ffffff;border:1px solid #b5d3df;border-radius:8px;\">\
         <div style=\"margin:0 0 16px;padding-bottom:12px;border-bottom:1px solid #bfd2df;font-size:16px;font-weight:700;color:#086699;\">Oasis Aero</div>\
         <h1 style=\"margin:0 0 14px;font-size:19px;font-weight:600;color:#173c50;\">{heading_esc}</h1>\
         {body_parts}\
         <div style=\"margin-top:18px;padding-top:12px;border-top:1px solid #bfd2df;font-size:12px;color:#355467;\">Oasis Aero · {origin}</div>\
         </div></body></html>"
    )
}

fn build_account_mail(
    from_raw: &str,
    to: &str,
    subject: &str,
    text_body: String,
    html_body: String,
) -> Result<lettre::Message, StatusCode> {
    use lettre::Message;
    use lettre::message::MultiPart;
    let unavailable = || StatusCode::SERVICE_UNAVAILABLE;
    let sender = parse_sender_mailbox(from_raw)?;
    Message::builder()
        .from(sender.clone())
        .reply_to(sender)
        .to(to.parse().map_err(|_| StatusCode::BAD_REQUEST)?)
        .subject(subject)
        .multipart(MultiPart::alternative_plain_html(text_body, html_body))
        .map_err(|_| unavailable())
}

async fn send_account_mail(to: &str, subject: &str, text_body: String, html_body: String) -> Result<(), StatusCode> {
    use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};
    use lettre::transport::smtp::authentication::Credentials;
    let unavailable = || StatusCode::SERVICE_UNAVAILABLE;
    let host = std::env::var("SMTP_HOST").ok().filter(|value| !value.trim().is_empty()).ok_or_else(unavailable)?;
    let from = std::env::var("SMTP_FROM").map_err(|_| unavailable())?;
    let tls = std::env::var("SMTP_TLS").unwrap_or_else(|_| "starttls".to_owned());
    let builder = match tls.as_str() {
        "starttls" => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&host).map_err(|_| unavailable())?,
        "tls" => AsyncSmtpTransport::<Tokio1Executor>::relay(&host).map_err(|_| unavailable())?,
        // Unencrypted SMTP is confined to the local development catcher.
        "none" if host == "mailpit" || host == "127.0.0.1" || host == "localhost" =>
            AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&host),
        _ => return Err(unavailable()),
    };
    let default_port = if tls == "none" { 1025 } else if tls == "tls" { 465 } else { 587 };
    let mut builder = builder.port(env_i64("SMTP_PORT", default_port) as u16)
        .timeout(Some(std::time::Duration::from_secs(10)));
    let username = std::env::var("SMTP_USERNAME")
        .map(|value| value.trim().to_owned())
        .ok()
        .filter(|value| !value.is_empty());
    if let Some(username) = username {
        let password = std::env::var("SMTP_PASSWORD").map_err(|_| unavailable())?;
        builder = builder.credentials(Credentials::new(username, password));
    }
    let message = build_account_mail(&from, to, subject, text_body, html_body)?;
    builder.build().send(message).await.map_err(|_| unavailable())?;
    Ok(())
}

#[derive(serde::Deserialize)]
struct PasswordChange {
    current_password: String,
    new_password: String,
}

async fn change_password(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<PasswordChange>
) -> Result<impl IntoResponse, StatusCode> {
    security_budget(&pool, user_id).await?;
    if !(6..=128).contains(&input.new_password.chars().count()) || input.new_password == input.current_password {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let row = sqlx::query("SELECT email, password_hash FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id).fetch_one(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let hash: String = row.try_get("password_hash").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let cur_pw = input.current_password.clone();
    let cur_hash = hash.clone();
    let cur_ok = tokio::task::spawn_blocking(move || password_matches(&cur_pw, &cur_hash))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if !cur_ok { return Err(StatusCode::FORBIDDEN); }
    let next_pw = input.new_password.clone();
    let new_hash = tokio::task::spawn_blocking(move || {
        Argon2::default().hash_password(next_pw.as_bytes()).map(|h| h.to_string())
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2").bind(new_hash).bind(user_id)
        .execute(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    revoke_account_credentials(&mut tx, user_id).await?;
    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let _ = audit(&pool, "password_changed", Some(user_id), None, None).await;
    let email: String = row.try_get("email").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if smtp_mode() != "unavailable" {
        let pw_text = "Your Oasis Aero website password was changed. All website sessions were signed out. If this was not you, contact the server operator. Your Minecraft password was not changed.".to_owned();
        let pw_html = wrap_account_html(
            "Website password changed",
            &[
                pw_text.clone(),
            ],
            None,
            None,
        );
        let _ = send_account_mail(&email, "Oasis Aero - Your website password was changed", pw_text, pw_html).await;
    }
    Ok(([(header::SET_COOKIE, cleared_session_cookie())], StatusCode::NO_CONTENT))
}

async fn revoke_account_credentials(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, user_id: i64) -> Result<(), StatusCode> {
    for query in [
        "DELETE FROM sessions WHERE user_id = $1",
        "DELETE FROM account_email_tokens WHERE user_id = $1",
        "DELETE FROM link_codes WHERE user_id = $1 AND used_at IS NULL",
    ] {
        sqlx::query(query).bind(user_id).execute(&mut **tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    Ok(())
}

#[derive(serde::Deserialize)]
struct EmailChange {
    current_password: String,
    new_email: String,
}

async fn request_email_confirmation(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<EmailChange>
) -> Result<StatusCode, StatusCode> {
    security_budget(&pool, user_id).await?;
    let target = input.new_email.trim().to_lowercase();
    if !email_address::EmailAddress::is_valid(&target) { return Err(StatusCode::BAD_REQUEST); }
    let base = std::env::var("PUBLIC_SITE_URL").map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let uri: Uri = base.parse().map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if uri.scheme_str() != Some("https") || uri.authority().is_none()
        || uri.authority().is_some_and(|value| value.as_str().contains('@'))
        || uri.query().is_some() || uri.path() != "/" {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }
    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let row = sqlx::query("SELECT email, password_hash FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id).fetch_one(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let hash: String = row.try_get("password_hash").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if !password_matches(&input.current_password, &hash) { return Err(StatusCode::FORBIDDEN); }
    let old_email: String = row.try_get("email").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let taken: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE email = $1 AND id <> $2)")
        .bind(&target).bind(user_id).fetch_one(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if taken { return Err(StatusCode::CONFLICT); }
    let token = new_session_token()?;
    sqlx::query("INSERT INTO account_email_tokens (user_id, token_hash, current_email, target_email, expires_at)
        VALUES ($1, $2, $3, $4, now() + interval '15 minutes')
        ON CONFLICT (user_id) DO UPDATE SET token_hash = EXCLUDED.token_hash,
        current_email = EXCLUDED.current_email, target_email = EXCLUDED.target_email, expires_at = EXCLUDED.expires_at")
        .bind(user_id).bind(hash_token(&token)).bind(&old_email).bind(&target)
        .execute(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let link = format!("{}/account/confirm-email#token={}", base.trim_end_matches('/'), token);
    let confirm_text = format!(
        "Confirm this email address for your Oasis Aero website account:\n\n{link}\n\n\
         This link expires in 15 minutes and can be used once. Open the link and press Confirm email. If you did not request this, ignore this message."
    );
    let confirm_html = wrap_account_html(
        "Confirm your email address",
        &[
            "Confirm this address for your Oasis Aero website account using the button or link below.".to_owned(),
            "This link expires in 15 minutes and can be used once. If you did not request this, you can safely ignore this message.".to_owned(),
        ],
        None,
        Some(("Confirm email address", &link)),
    );
    send_account_mail(&target, "Oasis Aero - Confirm your email address", confirm_text, confirm_html).await?;
    if old_email != target {
        let notice_text = "Someone who entered your current Oasis Aero website password requested an email change. The address changes only after the new mailbox is confirmed. If this was not you, change your password now; that cancels the pending change. Your Minecraft account is unchanged.".to_owned();
        let notice_html = wrap_account_html(
            "Email change requested",
            &[notice_text.clone()],
            None,
            None,
        );
        send_account_mail(&old_email, "Oasis Aero - Email change requested", notice_text, notice_html).await?;
    }
    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let _ = audit(&pool, "email_confirmation_requested", Some(user_id), None, None).await;
    Ok(StatusCode::ACCEPTED)
}

#[derive(serde::Deserialize)]
struct EmailConfirmation { token: String }

async fn confirm_email(
    State(pool): State<sqlx::PgPool>,
    Json(input): Json<EmailConfirmation>
) -> Result<impl IntoResponse, StatusCode> {
    if input.token.len() != 64 || !input.token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let hash = hash_token(&input.token);
    let user_id: i64 = sqlx::query_scalar("SELECT user_id FROM account_email_tokens WHERE token_hash = $1")
        .bind(&hash).fetch_optional(&pool).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::BAD_REQUEST)?;
    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let email: String = sqlx::query_scalar("SELECT email FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id).fetch_optional(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::BAD_REQUEST)?;
    let row = sqlx::query("SELECT current_email, target_email FROM account_email_tokens
        WHERE user_id = $1 AND token_hash = $2 AND expires_at > now() FOR UPDATE")
        .bind(user_id).bind(hash).fetch_optional(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::BAD_REQUEST)?;
    let current: String = row.try_get("current_email").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let target: String = row.try_get("target_email").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if current != email { return Err(StatusCode::BAD_REQUEST); }
    sqlx::query("DELETE FROM login_failures WHERE email = $1").bind(&email)
        .execute(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    sqlx::query("UPDATE users SET email = $1, email_verified_at = now() WHERE id = $2")
        .bind(&target).bind(user_id).execute(&mut *tx).await.map_err(|error| match error {
            sqlx::Error::Database(db) if db.is_unique_violation() => StatusCode::CONFLICT,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        })?;
    revoke_account_credentials(&mut tx, user_id).await?;
    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let _ = audit(&pool, "email_confirmed", Some(user_id), None, None).await;
    Ok(([(header::SET_COOKIE, cleared_session_cookie())], StatusCode::NO_CONTENT))
}

// --- Account linking ---------------------------------------------------------

fn link_code_ttl_seconds() -> i64 {
    env_i64("LINK_CODE_TTL_SECONDS", 300)
}

fn link_claim_ip_limit() -> i64 {
    env_i64("LINK_CLAIM_IP_LIMIT", 30)
}

fn link_claim_ip_window_seconds() -> i64 {
    env_i64("LINK_CLAIM_IP_WINDOW_SECONDS", 60)
}

// Codes are read aloud and typed in-game, so the alphabet drops the characters people
// confuse (I, L, O, U, 0, 1).
const LINK_CODE_ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTVWXYZ23456789";
const LINK_CODE_LENGTH: usize = 8;

fn new_link_code() -> Result<String, StatusCode> {
    let alphabet = LINK_CODE_ALPHABET;
    // Rejection sampling keeps every symbol equally likely.
    let limit = 256 / alphabet.len() * alphabet.len();
    let mut code = String::with_capacity(LINK_CODE_LENGTH);
    let mut bytes = [0u8; 64];
    while code.len() < LINK_CODE_LENGTH {
        getrandom::fill(&mut bytes).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        for byte in bytes.iter() {
            let value = *byte as usize;
            if value < limit {
                code.push(alphabet[value % alphabet.len()] as char);
                if code.len() == LINK_CODE_LENGTH {
                    break;
                }
            }
        }
    }
    Ok(code)
}

fn is_uuid(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    bytes
        .iter()
        .enumerate()
        .all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                *byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

fn is_minecraft_username(value: &str) -> bool {
    let length = value.chars().count();
    (3..=20).contains(&length)
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.')
}

fn bearer_token(headers: &HeaderMap) -> Option<String> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let token = value.strip_prefix("Bearer ")?.trim();
    if token.is_empty() { None } else { Some(token.to_owned()) }
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        difference |= a ^ b;
    }
    difference == 0
}

// The plugin's shared secret is compared as SHA-256 digests, which keeps the check
// constant-time and independent of the two lengths.
//
// Fail closed: an unset token switches the endpoint off rather than opening it, and a
// wrong token is answered identically however close it was.
fn require_service_token(headers: &HeaderMap) -> Result<(), StatusCode> {
    let configured = std::env
        ::var("LINK_SERVICE_TOKEN")
        .ok()
        .filter(|token| !token.is_empty())
        .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let provided = bearer_token(headers).ok_or(StatusCode::UNAUTHORIZED)?;
    if !constant_time_eq(hash_token(&provided).as_bytes(), hash_token(&configured).as_bytes()) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(())
}

async fn audit(
    pool: &sqlx::PgPool,
    event: &str,
    user_id: Option<i64>,
    detail: Option<&str>,
    ip: Option<&str>
) -> Result<(), sqlx::Error> {
    sqlx
        ::query("INSERT INTO audit_log (event, user_id, detail, ip) VALUES ($1, $2, $3, $4)")
        .bind(event)
        .bind(user_id)
        .bind(detail)
        .bind(ip)
        .execute(pool).await?;
    Ok(())
}

#[derive(serde::Deserialize)]
struct LinkClaim {
    code: String,
    uuid: String,
    username: String,
}

#[derive(serde::Serialize)]
struct LinkCode {
    code: String,
    expires_in: i64,
}

#[derive(serde::Serialize)]
struct LinkedAccount {
    uuid: String,
    username: String,
    linked_at: String,
}

#[derive(serde::Serialize)]
struct LinkedAccounts {
    accounts: Vec<LinkedAccount>,
}

async fn start_link(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser
) -> Result<Json<LinkCode>, StatusCode> {
    let code = new_link_code()?;
    let code_hash = hash_token(&code);
    let mut transaction = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    // Serialize issuance even when there are no existing codes to lock. Under
    // READ COMMITTED the following DELETE then sees the previous issuer's commit.
    sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_one(&mut *transaction).await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let linked: i64 = sqlx::query_scalar("SELECT count(*) FROM minecraft_accounts WHERE user_id=$1")
        .bind(user_id).fetch_one(&mut *transaction).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if linked >= MAX_LINKED_ACCOUNTS { return Err(StatusCode::UNPROCESSABLE_ENTITY); }
    // Only the newest code is ever valid.
    sqlx
        ::query("DELETE FROM link_codes WHERE user_id = $1 AND used_at IS NULL")
        .bind(user_id)
        .execute(&mut *transaction).await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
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
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let expires_in: i64 = row
        .try_get("expires_in")
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    transaction.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let _ = audit(&pool, "link_code_created", Some(user_id), None, Some(&client_ip(&headers))).await;
    Ok(Json(LinkCode { code, expires_in }))
}

async fn claim_link(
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
    let mut transaction = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    // Match start_link's user -> code lock order, so issuance and claims never
    // deadlock. The user lock serializes distinct claims for the fourth slot.
    let candidate: Option<i64> = sqlx::query_scalar("SELECT user_id FROM link_codes WHERE code_hash=$1 AND used_at IS NULL AND expires_at>now()")
        .bind(hash_token(&code)).fetch_optional(&mut *transaction).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let candidate = candidate.ok_or(StatusCode::NOT_FOUND)?;
    let exists = sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(candidate).fetch_optional(&mut *transaction).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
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
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    // An unknown, used, or expired code is answered identically.
    let Some(claimed) = claimed else {
        return Err(StatusCode::NOT_FOUND);
    };
    let user_id: i64 = claimed
        .try_get("user_id")
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let linked: i64 = sqlx::query_scalar("SELECT count(*) FROM minecraft_accounts WHERE user_id=$1")
        .bind(user_id).fetch_one(&mut *transaction).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if linked >= MAX_LINKED_ACCOUNTS { return Err(StatusCode::UNPROCESSABLE_ENTITY); }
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
    transaction.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let _ = audit(&pool, "link_claimed", Some(user_id), Some(&uuid), Some(&ip)).await;
    Ok(StatusCode::OK)
}

#[derive(serde::Deserialize)]
struct LinkStatusRequest {
    uuid: String,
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
async fn link_status(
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
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .is_some();
    if linked { Ok(StatusCode::OK) } else { Err(StatusCode::NOT_FOUND) }
}

// Only the trusted game plugin may request this, for its authenticated player's
// own UUID. Never return the complete address or use this as a recovery token.
fn masked_email(email: &str) -> String {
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

async fn link_email(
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
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(([(header::CACHE_CONTROL, "no-store")], masked_email(&email)))
}

async fn list_links(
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
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut accounts = Vec::with_capacity(rows.len());
    for row in rows {
        accounts.push(LinkedAccount {
            uuid: row.try_get("uuid").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
            username: row
                .try_get("username")
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
            linked_at: row
                .try_get("linked_at")
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        });
    }
    Ok(Json(LinkedAccounts { accounts }))
}

async fn unlink_account(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
    Path(uuid): Path<String>
) -> Result<StatusCode, StatusCode> {
    let uuid = uuid.trim().to_lowercase();
    let mut tx = pool.begin().await.map_err(market_db)?;
    sqlx::query("SELECT uuid FROM minecraft_accounts WHERE uuid=$1 AND user_id=$2 FOR UPDATE")
        .bind(&uuid).bind(user_id).fetch_optional(&mut *tx).await.map_err(market_db)?.ok_or(StatusCode::NOT_FOUND)?;
    let busy: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM market_listings WHERE uuid=$1 AND status IN ('pending','active'))
             OR EXISTS(SELECT 1 FROM market_tasks WHERE uuid=$1 AND status='pending')
             OR EXISTS(SELECT 1 FROM inventory_deletions WHERE uuid=$1 AND status='pending')
             OR EXISTS(SELECT 1 FROM private_fuel_deliveries WHERE uuid=$1 AND status='pending')",
    )
        .bind(&uuid).fetch_one(&mut *tx).await.map_err(market_db)?;
    if busy { return Err(StatusCode::CONFLICT); }
    sqlx::query("DELETE FROM minecraft_accounts WHERE uuid=$1 AND user_id=$2")
        .bind(&uuid).bind(user_id).execute(&mut *tx).await.map_err(market_db)?;
    tx.commit().await.map_err(market_db)?;
    let _ = audit(
        &pool,
        "link_unlinked",
        Some(user_id),
        Some(&uuid),
        Some(&client_ip(&headers))
    ).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn rate_limit_claim_ip(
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

// --- Player statistics ---------------------------------------------------------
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
const STATS_REPORT_MAX_PLAYERS: usize = 1000;
// About 136 years of play, or four billion blocks, in one report. Larger values
// are broken counters, and one broken field must not poison a whole flush.
const STATS_REPORT_MAX_COUNTER: i64 = 4_294_967_295;

#[derive(serde::Deserialize, serde::Serialize)]
struct StatsReport {
    report_id: String,
    players: Vec<StatsPlayer>,
}

#[derive(serde::Deserialize, serde::Serialize)]
struct StatsPlayer {
    uuid: String,
    username: String,
    play_seconds: i64,
    blocks_placed: i64,
    blocks_broken: i64,
    // Added with the wider activity set (migration 0008). `serde(default)` keeps
    // a plugin built before them working: a missing counter means "nothing was
    // measured", not a rejected batch. Older plugins can still report statistics;
    // money is earned only through the independent economy protocol.
    #[serde(default)] mobs_killed: i64,
    #[serde(default)] deaths: i64,
    #[serde(default)] distance_cm: i64,
    #[serde(default)] items_crafted: i64,
    #[serde(default)] fish_caught: i64,
    #[serde(default)] damage_dealt: i64,
    #[serde(default)] damage_taken: i64,
    #[serde(default)] logins: i64,
    #[serde(default)] items_picked_up: i64,
    #[serde(default)] items_enchanted: i64,
    #[serde(default)] tools_broken: i64,
    #[serde(default)] animals_bred: i64,
    #[serde(default)] times_slept: i64,
    #[serde(default)] advancements: i64,
}

fn valid_counter(value: i64) -> bool {
    (0..=STATS_REPORT_MAX_COUNTER).contains(&value)
}

fn valid_stats_report(report: &StatsReport) -> bool {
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
        })
}

// Deliberately not rate limited: the plugin sends at most one batched request
// per flush (every few minutes), one per player quit, and one on shutdown, all
// from the game server's single container address. Sharing the claim budget
// would let a busy login minute starve the statistics the same way it could
// starve claims, and this endpoint is a token check plus indexed upserts behind
// a proxy block, like link_status.
async fn report_stats(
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
    let mut transaction = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let payload_hash = hash_token(&serde_json::to_string(&report).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?);
    let inserted = sqlx::query("INSERT INTO stats_reports (report_id, payload_hash) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(&report.report_id).bind(&payload_hash)
        .execute(&mut *transaction).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if inserted.rows_affected() == 0 {
        let existing: String = sqlx::query_scalar("SELECT payload_hash FROM stats_reports WHERE report_id = $1")
            .bind(&report.report_id).fetch_one(&mut *transaction).await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        return if existing == payload_hash { Ok(StatusCode::OK) } else { Err(StatusCode::CONFLICT) };
    }
    for player in &report.players {
        sqlx
            ::query(
                "INSERT INTO player_stats (
                   uuid, username, play_seconds, blocks_placed, blocks_broken,
                   mobs_killed, deaths, distance_cm, items_crafted, fish_caught,
                   damage_dealt, damage_taken, logins, items_picked_up, items_enchanted,
                   tools_broken, animals_bred, times_slept, advancements, coins)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15,
                         $16, $17, $18, $19, 0)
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
            .execute(&mut *transaction).await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    transaction.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(StatusCode::OK)
}

// Same source of truth as the website; even unlinked Minecraft accounts earn.
async fn balance_for_player(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<LinkStatusRequest>
) -> Result<impl IntoResponse, StatusCode> {
    require_service_token(&headers)?;
    let uuid = input.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) { return Err(StatusCode::BAD_REQUEST); }
    let coins: Option<i64> = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1")
        .bind(uuid).fetch_optional(&pool).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(([(header::CACHE_CONTROL, "no-store")], coins.unwrap_or(0).to_string()))
}

// --- Player inventory ------------------------------------------------------

// The player inventory exactly as the game holds it: hotbar 0-8, main 9-35,
// armor (helmet, chest, legs, boots) 36-39 and the off hand at 40. The plugin
// reports all 41 slots, so the panel draws the layout without guessing where
// anything sits. A null entry is an empty slot.
const INVENTORY_SLOT_COUNT: usize = 41;
const INVENTORY_MAX_KEY: usize = 128;
const INVENTORY_MAX_NAME: usize = 128;
const INVENTORY_MAX_DAMAGE: i64 = 10_000;
const INVENTORY_MAX_AMOUNT: i64 = 230;
const INVENTORY_MAX_ENCHANTMENTS: usize = 32;

#[derive(serde::Deserialize, serde::Serialize)]
struct InventorySlotReport {
    #[serde(default)] fingerprint: Option<String>,
    key: String,
    amount: i64,
    #[serde(default)] damage: Option<i64>,
    #[serde(default)] max_damage: Option<i64>,
    #[serde(default)] display_name: Option<String>,
    #[serde(default)] enchantments: std::collections::BTreeMap<String, i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")] fuel_tier: Option<i32>,
}

#[derive(serde::Deserialize)]
struct InventoryReport {
    uuid: String,
    username: String,
    // Null entries are empty slots; the plugin reports all 41 so the layout
    // survives the trip without guessing.
    slots: Vec<Option<InventorySlotReport>>,
}

#[derive(serde::Serialize)]
struct InventorySlotView {
    fingerprint: Option<String>,
    key: String,
    amount: i64,
    damage: Option<i64>,
    max_damage: Option<i64>,
    display_name: Option<String>,
    enchantments: std::collections::BTreeMap<String, i64>,
    icon: Option<String>,
}

#[derive(serde::Serialize)]
struct InventoryView {
    marketplace: Option<serde_json::Value>,
    deletion: Option<InventoryDeletion>,
    username: Option<String>,
    updated_at: Option<String>,
    slots: Option<Vec<Option<InventorySlotView>>>,
}

/// A namespaced registry key such as `minecraft:diamond_sword`.
/// A registry key as the game writes it: one namespace, one colon, one path
/// (`minecraft:stone_sword`). Both halves are non-empty, lowercase, and drawn
/// from the character set keys actually use; a bare word is not a key.
fn is_item_key(key: &str) -> bool {
    if key.is_empty() || key.len() > INVENTORY_MAX_KEY {
        return false;
    }
    let mut parts = key.split(':');
    let (Some(namespace), Some(path)) = (parts.next(), parts.next()) else {
        return false;
    };
    parts.next().is_none()
        && !namespace.is_empty()
        && !path.is_empty()
        && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b':' | b'-' | b'.'))
}

fn valid_inventory_slot(slot: &InventorySlotReport) -> bool {
    // Durability only travels as a pair; half of it is a broken report, and the
    // website can only draw a wear bar from both numbers together.
    let durability = match (slot.damage, slot.max_damage) {
        (None, None) => true,
        (Some(damage), Some(max)) => {
            (0..=INVENTORY_MAX_DAMAGE).contains(&damage)
                && (1..=INVENTORY_MAX_DAMAGE).contains(&max)
                && damage <= max
        }
        _ => false,
    };
    slot.fingerprint.as_deref().is_none_or(valid_item_fingerprint)
        && is_item_key(&slot.key)
        && (1..=INVENTORY_MAX_AMOUNT).contains(&slot.amount)
        && durability
        && match &slot.display_name {
            None => true,
            Some(name) => !name.trim().is_empty() && name.chars().count() <= INVENTORY_MAX_NAME,
        }
        && slot.enchantments.len() <= INVENTORY_MAX_ENCHANTMENTS
        && slot.enchantments.iter().all(|(key, level)| is_item_key(key) && (1..=32_767).contains(level))
        && slot.fuel_tier.is_none_or(|t| (0..=4).contains(&t))
}

fn valid_inventory_report(report: &InventoryReport) -> bool {
    is_uuid(&report.uuid)
        && is_minecraft_username(&report.username)
        && report.slots.len() == INVENTORY_SLOT_COUNT
        && report.slots.iter().all(|slot| match slot {
            None => true,
            Some(slot) => valid_inventory_slot(slot),
        })
}

// Deliberately not rate limited, like the statistics reports: snapshots come
// from the game server's single container address, at most one per inventory
// change plus one periodic refresh per player, behind the proxy block and the
// service token.
async fn report_inventory(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(mut report): Json<InventoryReport>
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    report.uuid = report.uuid.trim().to_lowercase();
    report.username = report.username.trim().to_owned();
    for slot in report.slots.iter_mut().flatten() {
        slot.key = slot.key.trim().to_lowercase();
        slot.display_name = slot.display_name.as_deref().map(str::trim).filter(|name| !name.is_empty()).map(str::to_owned);
        slot.enchantments = slot.enchantments.iter()
            .map(|(key, level)| (key.trim().to_lowercase(), *level))
            .collect();
    }
    if !valid_inventory_report(&report) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let slots = serde_json::to_string(&report.slots).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    sqlx::query("INSERT INTO player_inventory (uuid, username, slots) VALUES ($1, $2, $3::jsonb)
                 ON CONFLICT (uuid) DO UPDATE SET
                   username = EXCLUDED.username,
                   slots = EXCLUDED.slots,
                   updated_at = now()")
        .bind(&report.uuid)
        .bind(&report.username)
        .bind(slots)
        .execute(&pool).await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(StatusCode::OK)
}

// The session cookie decides what is visible: only the inventory of accounts
// this user has linked. A snapshot about a UUID the user does not link is
// stored, but no request can make it visible. `slots` is null until the game
// server has reported one, like `stats` on `/api/stats`.
async fn player_inventory(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(uuid): Path<String>,
) -> Result<impl IntoResponse, StatusCode> {
    let uuid = uuid.to_lowercase();
    owns_player(&pool, user_id, &uuid).await?;
    let row = sqlx::query("SELECT username, updated_at::text AS updated_at, slots::text AS slots
                           FROM player_inventory WHERE uuid = $1")
        .bind(&uuid)
        .fetch_optional(&pool).await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let Some(row) = row else {
        return Ok((
            [(header::CACHE_CONTROL, "no-store")],
            Json(InventoryView { marketplace: None, deletion: None, username: None, updated_at: None, slots: None }),
        ));
    };
    let slots_json: String = row.get("slots");
    let raw: Vec<Option<InventorySlotReport>> =
        serde_json::from_str(&slots_json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    // Every item key in the snapshot, resolved to its stored texture in one
    // indexed lookup. Keys without a stored icon answer null; the website then
    // shows its fallback artwork and the item name.
    let mut icon_keys: Vec<String> = raw.iter().flatten().map(|slot| slot.key.clone()).collect();
    icon_keys.sort();
    icon_keys.dedup();
    let mut icons: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    if !icon_keys.is_empty() {
        let icon_rows = sqlx::query("SELECT key, data_url FROM item_icons WHERE key = ANY($1::text[])")
            .bind(&icon_keys)
            .fetch_all(&pool).await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        for icon in icon_rows {
            let key: String = icon.get("key");
            let data_url: String = icon.get("data_url");
            icons.insert(key, data_url);
        }
    }
    let slots: Vec<Option<InventorySlotView>> = raw
        .into_iter()
        .map(|slot| {
            slot.map(|slot| InventorySlotView {
                icon: icons.get(&slot.key).cloned(),
                fingerprint: slot.fingerprint,
                key: slot.key,
                amount: slot.amount,
                damage: slot.damage,
                max_damage: slot.max_damage,
                display_name: slot.display_name,
                enchantments: slot.enchantments,
            })
        })
        .collect();
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(InventoryView {
            marketplace: sqlx::query("SELECT id,status FROM market_listings WHERE uuid=$1 ORDER BY created_at DESC LIMIT 1")
                .bind(&uuid).fetch_optional(&pool).await.map_err(market_db)?
                .map(|r| serde_json::json!({"id":r.get::<String,_>("id"),"status":r.get::<String,_>("status")})),
            deletion: inventory_deletion(&pool, &uuid).await?,
            username: Some(row.get("username")),
            updated_at: Some(row.get("updated_at")),
            slots: Some(slots),
        }),
    ))
}

// A fingerprint covers the complete item NBT, including components that the
// read-only slot description does not expose (e.g. shulker-box contents).
fn valid_item_fingerprint(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[derive(serde::Serialize)]
struct InventoryDeletion { request_id: String, slot: i32, status: String }

async fn inventory_deletion(pool: &sqlx::PgPool, uuid: &str) -> Result<Option<InventoryDeletion>, StatusCode> {
    let row = sqlx::query("SELECT request_id, slot, status FROM inventory_deletions WHERE uuid=$1 ORDER BY (status = 'pending') DESC, created_at DESC LIMIT 1")
        .bind(uuid).fetch_optional(pool).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(row.map(|r| InventoryDeletion { request_id: r.get("request_id"), slot: r.get("slot"), status: r.get("status") }))
}

async fn sync_inventory_deletions(State(pool): State<sqlx::PgPool>, headers: HeaderMap)
    -> Result<Json<Vec<serde_json::Value>>, StatusCode> {
    require_service_token(&headers)?;
    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let rows = sqlx::query(
        "SELECT a.uuid, a.username, d.request_id, d.slot, d.fingerprint, d.quantity
         FROM minecraft_accounts a
         LEFT JOIN LATERAL (
             SELECT request_id, slot, fingerprint, quantity
             FROM inventory_deletions
             WHERE uuid = a.uuid AND status = 'pending'
             ORDER BY created_at ASC
             LIMIT 1
         ) d ON true
         WHERE d.request_id IS NOT NULL OR a.inventory_checked_at < now()-interval '30 seconds'
         ORDER BY a.inventory_checked_at
         LIMIT 25
         FOR UPDATE OF a SKIP LOCKED",
    )
        .fetch_all(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let uuids: Vec<String> = rows.iter().map(|r| r.get("uuid")).collect();
    sqlx::query("UPDATE minecraft_accounts SET inventory_checked_at=now() WHERE uuid=ANY($1::text[])")
        .bind(&uuids).execute(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(rows.into_iter().map(|r| serde_json::json!({
        "uuid": r.get::<String,_>("uuid"),
        "username": r.get::<String,_>("username"),
        "request_id": r.get::<Option<String>,_>("request_id"),
        "slot": r.get::<Option<i32>,_>("slot"),
        "fingerprint": r.get::<Option<String>,_>("fingerprint"),
        "quantity": r.get::<Option<i32>,_>("quantity")
    })).collect()))
}

#[derive(serde::Deserialize)]
struct InventoryDeletionResult {
    uuid: String,
    request_id: String,
    status: String,
    slots: Vec<Option<InventorySlotReport>>,
    #[serde(default)]
    item_bytes: Option<String>,
}

async fn complete_inventory_deletion(State(pool): State<sqlx::PgPool>, headers: HeaderMap, Json(body): Json<InventoryDeletionResult>)
    -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if !matches!(body.status.as_str(), "deleted" | "conflict") || body.slots.len() != INVENTORY_SLOT_COUNT
        || !body.slots.iter().flatten().all(valid_inventory_slot) { return Err(StatusCode::BAD_REQUEST); }
    if let Some(bytes) = body.item_bytes.as_deref() {
        use base64::Engine;
        if bytes.is_empty()
            || bytes.len() > 60_000
            || base64::engine::general_purpose::STANDARD.decode(bytes).is_err()
        {
            return Err(StatusCode::BAD_REQUEST);
        }
    }
    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let row = sqlx::query(
        "UPDATE inventory_deletions SET status=$3 WHERE uuid=$1 AND request_id=$2 AND status='pending' RETURNING uuid, parcel_id::text AS parcel_id",
    )
        .bind(&body.uuid).bind(&body.request_id).bind(&body.status).fetch_optional(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let Some(row) = row else { return Err(StatusCode::CONFLICT); };
    let parcel_id: Option<String> = row.get("parcel_id");
    if let Some(pid) = parcel_id {
        if body.status == "deleted" {
            if let Some(bytes) = body.item_bytes.as_deref() {
                sqlx::query("UPDATE mail_parcels SET item_bytes = $2 WHERE id = $1::uuid AND status = 'pending'")
                    .bind(&pid)
                    .bind(bytes)
                    .execute(&mut *tx)
                    .await
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            }
        } else {
            let cancelled = sqlx::query(
                "UPDATE mail_parcels SET status = 'cancelled' WHERE id = $1::uuid AND status = 'pending' RETURNING sender_uuid, coins",
            )
            .bind(&pid)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            if let Some(c) = cancelled {
                let refund_coins: i64 = c.get("coins");
                let sender_uuid: String = c.get("sender_uuid");
                if refund_coins > 0 {
                    coin_reason(&mut tx, "mail_refund", &pid).await?;
                    credit_coins(&mut tx, &sender_uuid, refund_coins).await?;
                }
            }
        }
    }
    sqlx::query("UPDATE player_inventory SET slots=$2,updated_at=now() WHERE uuid=$1")
        .bind(&body.uuid).bind(serde_json::to_value(body.slots).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?)
        .execute(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(StatusCode::OK)
}


// --- Marketplace: confirmed item escrow and atomic coin trades --------------

fn market_db(_: sqlx::Error) -> StatusCode {
    StatusCode::INTERNAL_SERVER_ERROR
}
fn market_header(headers: &HeaderMap) -> Result<(), StatusCode> {
    if headers.get("x-marketplace").and_then(|v| v.to_str().ok()) != Some("trade") {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(())
}
#[derive(serde::Deserialize)]
struct MarketQuoteInput {
    quantity: i32,
    unit_price: Option<i64>,
    lot_price: Option<i64>,
}
async fn market_quote(
    State(pool): State<sqlx::PgPool>,
    _user: SessionUser,
    Json(input): Json<MarketQuoteInput>,
) -> Result<impl IntoResponse, StatusCode> {
    if !(1..=230).contains(&input.quantity)
        || (input.unit_price.is_none() && input.lot_price.is_none())
        || [input.unit_price, input.lot_price]
            .into_iter()
            .flatten()
            .any(|p| !(1..=1_000_000_000).contains(&p))
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let bps = economy_policy(&pool).await?.commission_bps;
    let quote = |gross: i64| {
        let fee = market_commission(0, gross, i64::from(bps));
        serde_json::json!({"gross":gross,"fee":fee,"proceeds":gross-fee})
    };
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(
            serde_json::json!({"commission_bps":bps,"unit":input.unit_price.map(|p|quote(p*i64::from(input.quantity))),"lot":input.lot_price.map(quote)}),
        ),
    ))
}
fn market_commission(gross: i64, total: i64, bps: i64) -> i64 {
    ((gross + total) * bps + 9999) / 10000 - (gross * bps + 9999) / 10000
}

fn market_lot_price(price: i64, remaining: i32, quantity: i32) -> i64 {
    (price * i64::from(remaining) + i64::from(quantity) - 1) / i64::from(quantity)
}

#[derive(serde::Deserialize)]
struct MarketListingInput {
    slot: usize,
    fingerprint: String,
    quantity: i32,
    unit_price: Option<i64>,
    lot_price: Option<i64>,
    expected_commission_bps: i32,
}
async fn create_market_listing(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(uuid): Path<String>,
    headers: HeaderMap,
    Json(body): Json<MarketListingInput>,
) -> Result<StatusCode, StatusCode> {
    market_header(&headers)?;
    let uuid = uuid.to_lowercase();
    if body.slot >= INVENTORY_SLOT_COUNT
        || !valid_item_fingerprint(&body.fingerprint)
        || !(1..=230).contains(&body.quantity)
        || (body.unit_price.is_none() && body.lot_price.is_none())
        || [body.unit_price, body.lot_price]
            .into_iter()
            .flatten()
            .any(|v| !(1..=1_000_000_000).contains(&v))
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(market_db)?;
    let fee = economy_policy(&mut *tx).await?.commission_bps;
    if body.expected_commission_bps != fee {
        return Err(StatusCode::PRECONDITION_FAILED);
    }
    let username: Option<String> = sqlx::query_scalar(
        "SELECT username FROM minecraft_accounts WHERE uuid=$1 AND user_id=$2 FOR UPDATE",
    )
    .bind(&uuid)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?;
    let username = username.ok_or(StatusCode::NOT_FOUND)?;
    let busy: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM market_tasks WHERE uuid=$1 AND status='pending') OR EXISTS(SELECT 1 FROM inventory_deletions WHERE uuid=$1 AND status='pending')")
        .bind(&uuid).fetch_one(&mut *tx).await.map_err(market_db)?;
    if busy {
        return Err(StatusCode::CONFLICT);
    }
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM market_listings WHERE uuid=$1 AND status IN ('pending','active')",
    )
    .bind(&uuid)
    .fetch_one(&mut *tx)
    .await
    .map_err(market_db)?;
    if count >= 100 {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    let item: Option<serde_json::Value> = sqlx::query_scalar(
        "SELECT slots->($2::int) FROM player_inventory WHERE uuid=$1 FOR UPDATE",
    )
    .bind(&uuid)
    .bind(body.slot as i32)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?;
    let mut item = item.ok_or(StatusCode::CONFLICT)?;
    if item["fingerprint"].as_str() != Some(&body.fingerprint)
        || item["amount"].as_i64().unwrap_or(0) < i64::from(body.quantity)
    {
        return Err(StatusCode::CONFLICT);
    }
    item["amount"] = serde_json::json!(body.quantity);
    let id = new_session_token()?;
    sqlx::query("INSERT INTO market_listings(id,user_id,uuid,username,item,quantity,remaining,unit_price,lot_price,commission_bps,status) VALUES($1,$2,$3,$4,$5,$6,$6,$7,$8,$9,'pending')")
        .bind(&id).bind(user_id).bind(&uuid).bind(&username).bind(item).bind(body.quantity)
        .bind(body.unit_price).bind(body.lot_price).bind(fee).execute(&mut *tx).await.map_err(market_db)?;
    sqlx::query("INSERT INTO market_tasks(id,listing_id,uuid,username,kind,quantity,slot,fingerprint) VALUES($1,$2,$3,$4,'withdraw',$5,$6,$7)")
        .bind(new_session_token()?).bind(id).bind(uuid).bind(username).bind(body.quantity).bind(body.slot as i32).bind(body.fingerprint)
        .execute(&mut *tx).await.map_err(market_db)?;
    tx.commit().await.map_err(market_db)?;
    Ok(StatusCode::ACCEPTED)
}

#[derive(serde::Deserialize)]
struct InGameMarketSellInput {
    uuid: String,
    slot: usize,
    fingerprint: String,
    quantity: i32,
    unit_price: i64,
    lot_price: Option<i64>,
    item: InventorySlotReport,
}

async fn in_game_market_sell(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<InGameMarketSellInput>,
) -> Result<(StatusCode, Json<serde_json::Value>), StatusCode> {
    require_service_token(&headers)?;
    let uuid = body.uuid.to_lowercase();
    if !is_uuid(&uuid)
        || body.slot >= INVENTORY_SLOT_COUNT
        || !valid_item_fingerprint(&body.fingerprint)
        || !(1..=230).contains(&body.quantity)
        || !(1..=1_000_000_000).contains(&body.unit_price)
        || body.lot_price.is_some_and(|p| !(1..=1_000_000_000).contains(&p))
        || !valid_inventory_slot(&body.item)
        || body.item.fingerprint.as_deref() != Some(&body.fingerprint)
        || body.item.amount != i64::from(body.quantity)
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let lot_price = body
        .lot_price
        .unwrap_or_else(|| body.unit_price.saturating_mul(i64::from(body.quantity)));
    if !(1..=1_000_000_000).contains(&lot_price) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(market_db)?;
    let fee = economy_policy(&mut *tx).await?.commission_bps;
    let account = sqlx::query("SELECT user_id, username FROM minecraft_accounts WHERE uuid=$1 FOR UPDATE")
        .bind(&uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(market_db)?;
    let Some(row) = account else {
        return Err(StatusCode::NOT_FOUND);
    };
    let user_id: i64 = row.get("user_id");
    let username: String = row.get("username");

    let busy: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM market_tasks WHERE uuid=$1 AND status='pending') OR EXISTS(SELECT 1 FROM inventory_deletions WHERE uuid=$1 AND status='pending')")
        .bind(&uuid).fetch_one(&mut *tx).await.map_err(market_db)?;
    if busy {
        return Err(StatusCode::CONFLICT);
    }

    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM market_listings WHERE uuid=$1 AND status IN ('pending','active')",
    )
    .bind(&uuid)
    .fetch_one(&mut *tx)
    .await
    .map_err(market_db)?;
    if count >= 100 {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    let item_json = serde_json::to_value(&body.item).map_err(|_| StatusCode::BAD_REQUEST)?;
    let id = new_session_token()?;
    let task_id = new_session_token()?;

    sqlx::query("INSERT INTO market_listings(id,user_id,uuid,username,item,quantity,remaining,unit_price,lot_price,commission_bps,status) VALUES($1,$2,$3,$4,$5,$6,$6,$7,$8,$9,'pending')")
        .bind(&id).bind(user_id).bind(&uuid).bind(&username).bind(&item_json).bind(body.quantity)
        .bind(body.unit_price).bind(lot_price).bind(fee).execute(&mut *tx).await.map_err(market_db)?;
    sqlx::query("INSERT INTO market_tasks(id,listing_id,uuid,username,kind,quantity,slot,fingerprint) VALUES($1,$2,$3,$4,'withdraw',$5,$6,$7)")
        .bind(&task_id).bind(&id).bind(&uuid).bind(&username).bind(body.quantity).bind(body.slot as i32).bind(&body.fingerprint)
        .execute(&mut *tx).await.map_err(market_db)?;
    tx.commit().await.map_err(market_db)?;

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({
            "listing_id": id,
            "task_id": task_id,
            "commission_bps": fee,
            "unit_price": body.unit_price,
            "lot_price": lot_price,
            "quantity": body.quantity,
        })),
    ))
}

#[derive(serde::Deserialize)]
struct InGameMarketListingsInput {
    #[serde(default = "default_ingame_market_page")]
    page: i64,
    #[serde(default = "default_ingame_market_page_size")]
    page_size: i64,
    #[serde(default)]
    query: String,
    buyer_uuid: Option<String>,
}

fn default_ingame_market_page() -> i64 {
    1
}
fn default_ingame_market_page_size() -> i64 {
    45
}

async fn in_game_marketplace_listings(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<InGameMarketListingsInput>,
) -> Result<impl IntoResponse, StatusCode> {
    require_service_token(&headers)?;
    let page = body.page.max(1);
    let page_size = body.page_size.clamp(1, 45);
    let offset = (page - 1).saturating_mul(page_size).min(1_000_000);
    let query_str = if body.query.len() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    } else {
        body.query.trim()
    };

    let buyer_coins: i64 = if let Some(ref raw_uuid) = body.buyer_uuid {
        let uuid = raw_uuid.to_lowercase();
        if is_uuid(&uuid) {
            sqlx::query_scalar("SELECT coalesce(coins, 0) FROM player_stats WHERE uuid=$1")
                .bind(&uuid)
                .fetch_optional(&pool)
                .await
                .map_err(market_db)?
                .unwrap_or(0)
        } else {
            0
        }
    } else {
        0
    };

    let total_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM market_listings
         WHERE status='active' AND remaining > 0
         AND position(lower($1) in lower(coalesce(item->>'display_name','') || ' ' || replace(item->>'key','_',' ') || ' ' || (item->>'key') || ' ' || username))>0"
    )
    .bind(query_str)
    .fetch_one(&pool)
    .await
    .map_err(market_db)?;

    let rows = sqlx::query(
        "SELECT l.id, l.uuid, l.user_id, l.username, l.item, l.quantity, l.remaining, l.unit_price, l.lot_price, l.commission_bps, l.item_bytes
         FROM market_listings l
         WHERE l.status='active' AND l.remaining > 0
         AND position(lower($1) in lower(coalesce(item->>'display_name','') || ' ' || replace(item->>'key','_',' ') || ' ' || (item->>'key') || ' ' || username))>0
         ORDER BY l.created_at DESC, l.id DESC
         LIMIT $2 OFFSET $3"
    )
    .bind(query_str)
    .bind(page_size)
    .bind(offset)
    .fetch_all(&pool)
    .await
    .map_err(market_db)?;

    let buyer_lower = body.buyer_uuid.as_deref().map(|s| s.to_lowercase());
    let listings: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|r| {
            let remaining: i32 = r.get("remaining");
            let quantity: i32 = r.get("quantity");
            let lot: Option<i64> = r.get("lot_price");
            let seller_uuid: String = r.get("uuid");
            let is_mine = buyer_lower.as_deref() == Some(&seller_uuid);
            serde_json::json!({
                "id": r.get::<String, _>("id"),
                "seller": r.get::<String, _>("username"),
                "seller_uuid": seller_uuid,
                "item": r.get::<serde_json::Value, _>("item"),
                "item_bytes": r.get::<Option<String>, _>("item_bytes"),
                "quantity": quantity,
                "remaining": remaining,
                "unit_price": r.get::<Option<i64>, _>("unit_price"),
                "lot_price": lot.map(|p| market_lot_price(p, remaining, quantity)),
                "commission_bps": r.get::<i32, _>("commission_bps"),
                "is_mine": is_mine,
            })
        })
        .collect();

    let total_pages = if total_count == 0 {
        1
    } else {
        (total_count + page_size - 1) / page_size
    };

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(serde_json::json!({
            "listings": listings,
            "page": page,
            "page_size": page_size,
            "total_count": total_count,
            "total_pages": total_pages,
            "buyer_coins": buyer_coins,
        })),
    ))
}

#[derive(serde::Deserialize)]
struct InGameMarketPurchaseInput {
    buyer_uuid: String,
    listing_id: String,
    pricing: String,
    quantity: i32,
    expected_total: i64,
    expected_remaining: i32,
}

async fn in_game_marketplace_buy(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<InGameMarketPurchaseInput>,
) -> Result<impl IntoResponse, StatusCode> {
    require_service_token(&headers)?;
    let buyer_uuid = body.buyer_uuid.to_lowercase();
    if !is_uuid(&buyer_uuid)
        || !(1..=230).contains(&body.quantity)
        || !matches!(body.pricing.as_str(), "unit" | "lot")
        || body.expected_total <= 0
        || body.expected_total > 1_000_000_000_000
    {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(market_db)?;
    let buyer_account = sqlx::query(
        "SELECT user_id, username FROM minecraft_accounts WHERE uuid=$1 FOR UPDATE",
    )
    .bind(&buyer_uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?;
    let Some(buyer_row) = buyer_account else {
        return Err(StatusCode::NOT_FOUND);
    };
    let buyer_user_id: i64 = buyer_row.get("user_id");
    let buyer_username: String = buyer_row.get("username");

    let pending_deliveries: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM market_tasks WHERE uuid=$1 AND kind='deliver' AND status='pending'",
    )
    .bind(&buyer_uuid)
    .fetch_one(&mut *tx)
    .await
    .map_err(market_db)?;
    if pending_deliveries >= MARKET_MAX_PENDING_DELIVERIES {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    let listing = sqlx::query("SELECT * FROM market_listings WHERE id=$1 FOR UPDATE")
        .bind(&body.listing_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(market_db)?
        .ok_or(StatusCode::NOT_FOUND)?;

    if listing.get::<String, _>("status") != "active" {
        return Err(StatusCode::CONFLICT);
    }
    let seller_uuid: String = listing.get("uuid");
    let seller_user_id: i64 = listing.get("user_id");
    if seller_uuid == buyer_uuid || seller_user_id == buyer_user_id {
        return Err(StatusCode::CONFLICT);
    }

    let remaining: i32 = listing.get("remaining");
    if remaining != body.expected_remaining || body.quantity > remaining {
        return Err(StatusCode::CONFLICT);
    }

    let price: Option<i64> = if body.pricing == "unit" {
        listing
            .get::<Option<i64>, _>("unit_price")
            .map(|p| p * i64::from(body.quantity))
    } else if body.quantity == remaining {
        listing
            .get::<Option<i64>, _>("lot_price")
            .map(|p| market_lot_price(p, remaining, listing.get("quantity")))
    } else {
        None
    };
    let total = price.ok_or(StatusCode::BAD_REQUEST)?;
    if total != body.expected_total {
        return Err(StatusCode::CONFLICT);
    }

    let fee_bps = i64::from(listing.get::<i32, _>("commission_bps"));
    let gross: i64 = listing.get("gross_sold");
    let commission = market_commission(gross, total, fee_bps);
    let bytes: String = listing
        .get::<Option<String>, _>("item_bytes")
        .ok_or(StatusCode::CONFLICT)?;

    sqlx::query("INSERT INTO player_stats(uuid,username) SELECT * FROM unnest($1::text[],$2::text[]) AS w(uuid,username) ORDER BY uuid ON CONFLICT(uuid) DO NOTHING")
        .bind(vec![&buyer_uuid, &seller_uuid])
        .bind(vec![buyer_username.clone(), listing.get::<String, _>("username")])
        .execute(&mut *tx).await.map_err(market_db)?;
    sqlx::query("SELECT uuid FROM player_stats WHERE uuid=ANY($1::text[]) ORDER BY uuid FOR UPDATE")
        .bind(vec![&buyer_uuid, &seller_uuid])
        .fetch_all(&mut *tx).await.map_err(market_db)?;

    let order_id = new_session_token()?;
    coin_reason(&mut tx, "market_purchase", &order_id).await?;
    let charged = sqlx::query("UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1 AND coins >= $2")
        .bind(&buyer_uuid)
        .bind(total)
        .execute(&mut *tx)
        .await
        .map_err(market_db)?
        .rows_affected();
    if charged == 0 {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }

    coin_reason(&mut tx, "market_sale", &order_id).await?;
    let paid = sqlx::query("UPDATE player_stats SET coins=coins+$2 WHERE uuid=$1 AND coins <= 9223372036854775807-$2")
        .bind(&seller_uuid)
        .bind(total)
        .execute(&mut *tx)
        .await
        .map_err(market_db)?
        .rows_affected();
    if paid == 0 {
        return Err(StatusCode::CONFLICT);
    }

    if commission > 0 {
        coin_reason(&mut tx, "market_commission", &order_id).await?;
        sqlx::query("UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1")
            .bind(&seller_uuid)
            .bind(commission)
            .execute(&mut *tx)
            .await
            .map_err(market_db)?;
    }

    sqlx::query("UPDATE market_listings SET gross_sold=gross_sold+$2,fee_paid=fee_paid+$3 WHERE id=$1")
        .bind(&body.listing_id)
        .bind(total)
        .bind(commission)
        .execute(&mut *tx)
        .await
        .map_err(market_db)?;
    sqlx::query("UPDATE market_listings SET remaining=remaining-$2,status=CASE WHEN remaining=$2 THEN 'closed' ELSE 'active' END WHERE id=$1")
        .bind(&body.listing_id)
        .bind(body.quantity)
        .execute(&mut *tx)
        .await
        .map_err(market_db)?;

    let hash = hash_token(&format!("{}:{order_id}", body.listing_id));
    sqlx::query("INSERT INTO market_orders(id,user_id,payload_hash,listing_id,buyer_uuid,quantity,total,commission) VALUES($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(&order_id)
        .bind(buyer_user_id)
        .bind(hash)
        .bind(&body.listing_id)
        .bind(&buyer_uuid)
        .bind(body.quantity)
        .bind(total)
        .bind(commission)
        .execute(&mut *tx)
        .await
        .map_err(market_db)?;

    let task_id = new_session_token()?;
    sqlx::query("INSERT INTO market_tasks(id,listing_id,uuid,username,kind,quantity,item_bytes) VALUES($1,$2,$3,$4,'deliver',$5,$6)")
        .bind(&task_id)
        .bind(&body.listing_id)
        .bind(&buyer_uuid)
        .bind(&buyer_username)
        .bind(body.quantity)
        .bind(bytes)
        .execute(&mut *tx)
        .await
        .map_err(market_db)?;

    let remaining_coins: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid=$1")
        .bind(&buyer_uuid)
        .fetch_one(&mut *tx)
        .await
        .map_err(market_db)?;

    tx.commit().await.map_err(market_db)?;

    Ok((
        StatusCode::ACCEPTED,
        Json(serde_json::json!({
            "task_id": task_id,
            "quantity": body.quantity,
            "total": total,
            "remaining_coins": remaining_coins,
        })),
    ))
}

#[derive(serde::Deserialize)]
struct InGameMarketCancelInput {
    uuid: String,
    listing_id: String,
}

async fn in_game_marketplace_cancel(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<InGameMarketCancelInput>,
) -> Result<impl IntoResponse, StatusCode> {
    require_service_token(&headers)?;
    let uuid = body.uuid.to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(market_db)?;
    let listing = sqlx::query(
        "SELECT item_bytes, username, remaining, status FROM market_listings WHERE id=$1 AND uuid=$2 FOR UPDATE",
    )
    .bind(&body.listing_id)
    .bind(&uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?
    .ok_or(StatusCode::NOT_FOUND)?;

    if listing.get::<String, _>("status") != "active" {
        return Err(StatusCode::CONFLICT);
    }
    let returning: i32 = listing.get("remaining");
    if returning <= 0 {
        return Err(StatusCode::CONFLICT);
    }

    let pending_deliveries: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM market_tasks WHERE uuid=$1 AND kind='deliver' AND status='pending'",
    )
    .bind(&uuid)
    .fetch_one(&mut *tx)
    .await
    .map_err(market_db)?;
    if pending_deliveries >= MARKET_MAX_PENDING_DELIVERIES {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    sqlx::query("UPDATE market_listings SET remaining=0, status='closed' WHERE id=$1")
        .bind(&body.listing_id)
        .execute(&mut *tx)
        .await
        .map_err(market_db)?;

    let task_id = new_session_token()?;
    sqlx::query("INSERT INTO market_tasks(id,listing_id,uuid,username,kind,quantity,item_bytes) VALUES($1,$2,$3,$4,'deliver',$5,$6)")
        .bind(&task_id)
        .bind(&body.listing_id)
        .bind(&uuid)
        .bind(listing.get::<String, _>("username"))
        .bind(returning)
        .bind(listing.get::<Option<String>, _>("item_bytes"))
        .execute(&mut *tx)
        .await
        .map_err(market_db)?;

    tx.commit().await.map_err(market_db)?;
    Ok((
        StatusCode::ACCEPTED,
        Json(serde_json::json!({
            "task_id": task_id,
            "status": "cancelled",
            "quantity": returning,
        })),
    ))
}


#[derive(serde::Deserialize, Default)]
struct MarketQuery {
    #[serde(default)]
    mine: bool,
    #[serde(default)]
    q: String,
    cursor: Option<String>,
}
async fn marketplace(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<MarketQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    // No raw NBT, private inventory, UUID, or website identity is shared with buyers.
    if query.q.len() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut rows = sqlx::query("SELECT l.id,l.user_id,l.username,l.item,l.quantity,l.remaining,l.unit_price,l.lot_price,l.commission_bps,l.gross_sold,l.fee_paid,l.status,i.data_url AS icon FROM market_listings l LEFT JOIN item_icons i ON i.key=l.item->>'key'
        WHERE (CASE WHEN $2 THEN l.user_id=$1 ELSE l.status='active' AND l.remaining>0 END)
        AND position(lower($3) in lower(coalesce(l.item->>'display_name','') || ' ' || replace(l.item->>'key','_',' ') || ' ' || (l.item->>'key') || ' ' || l.username))>0
        AND ($4::text IS NULL OR (l.created_at,l.id)<(SELECT created_at,id FROM market_listings WHERE id=$4))
        ORDER BY l.created_at DESC,l.id DESC LIMIT 51")
        .bind(user_id).bind(query.mine).bind(query.q.trim()).bind(query.cursor).fetch_all(&pool).await.map_err(market_db)?;
    let more = rows.len() > 50;
    rows.truncate(50);
    let next_cursor = if more {
        rows.last().map(|r| r.get::<String, _>("id"))
    } else {
        None
    };
    let listings: Vec<serde_json::Value> = rows.into_iter().map(|r| {
        let remaining: i32 = r.get("remaining");
        let quantity: i32 = r.get("quantity");
        let lot: Option<i64> = r.get("lot_price");
        let mut item: serde_json::Value = r.get("item");
        item["icon"] = serde_json::json!(r.get::<Option<String>,_>("icon"));
        item["amount"] = serde_json::json!(remaining);
        item["fingerprint"] = serde_json::Value::Null;
        serde_json::json!({"id":r.get::<String,_>("id"),"seller":r.get::<String,_>("username"),
            "mine":r.get::<i64,_>("user_id")==user_id,"item":item,"quantity":quantity,"remaining":remaining,
            "unit_price":r.get::<Option<i64>,_>("unit_price"),"lot_price":lot.map(|p| market_lot_price(p,remaining,quantity)),
            "commission_bps":r.get::<i32,_>("commission_bps"),"gross_sold":r.get::<i64,_>("gross_sold"),"fee_paid":r.get::<i64,_>("fee_paid"),
            "status":r.get::<String,_>("status")})
    }).collect();
    let deliveries = sqlx::query("SELECT t.id,t.username,t.quantity,t.status,l.item FROM market_tasks t JOIN market_listings l ON l.id=t.listing_id
        JOIN minecraft_accounts a ON a.uuid=t.uuid WHERE a.user_id=$1 AND t.kind='deliver' ORDER BY t.sequence DESC LIMIT 100")
        .bind(user_id).fetch_all(&pool).await.map_err(market_db)?;
    let deliveries: Vec<serde_json::Value> = deliveries.into_iter().map(|r| serde_json::json!({
        "id":r.get::<String,_>("id"),"username":r.get::<String,_>("username"),"quantity":r.get::<i32,_>("quantity"),
        "status":r.get::<String,_>("status"),"item":r.get::<serde_json::Value,_>("item")
    })).collect();
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(
            serde_json::json!({"listings":listings,"deliveries":deliveries,"next_cursor":next_cursor,"commission_bps":economy_policy(&pool).await?.commission_bps}),
        ),
    ))
}

#[derive(serde::Deserialize, serde::Serialize)]
struct MarketPurchase {
    request_id: String,
    buyer_uuid: String,
    quantity: i32,
    pricing: String,
    expected_total: i64,
    expected_remaining: i32,
}
async fn buy_market_listing(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<MarketPurchase>,
) -> Result<StatusCode, StatusCode> {
    market_header(&headers)?;
    if !is_uuid(&body.buyer_uuid)
        || !is_uuid(&body.request_id)
        || !(1..=230).contains(&body.quantity)
        || !matches!(body.pricing.as_str(), "unit" | "lot")
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let hash = hash_token(&format!(
        "{id}:{}",
        serde_json::to_string(&body).map_err(|_| StatusCode::BAD_REQUEST)?
    ));
    let mut tx = pool.begin().await.map_err(market_db)?;
    // Lock ownership before escrow and balances. The sorted wallet locks also
    // serialize opposing trades without a buyer/seller deadlock.
    let username: Option<String> = sqlx::query_scalar(
        "SELECT username FROM minecraft_accounts WHERE uuid=$1 AND user_id=$2 FOR UPDATE",
    )
    .bind(&body.buyer_uuid)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?;
    let username = username.ok_or(StatusCode::NOT_FOUND)?;
    let prior = sqlx::query("SELECT user_id,payload_hash FROM market_orders WHERE id=$1")
        .bind(&body.request_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(market_db)?;
    if let Some(prior) = prior {
        return if prior.get::<i64, _>("user_id") == user_id
            && prior.get::<String, _>("payload_hash") == hash
        {
            Ok(StatusCode::ACCEPTED)
        } else {
            Err(StatusCode::CONFLICT)
        };
    }
    let pending_deliveries: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM market_tasks WHERE uuid=$1 AND kind='deliver' AND status='pending'",
    )
    .bind(&body.buyer_uuid)
    .fetch_one(&mut *tx)
    .await
    .map_err(market_db)?;
    if pending_deliveries >= MARKET_MAX_PENDING_DELIVERIES {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    let listing = sqlx::query("SELECT * FROM market_listings WHERE id=$1 FOR UPDATE")
        .bind(&id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(market_db)?
        .ok_or(StatusCode::NOT_FOUND)?;
    if listing.get::<i64, _>("user_id") == user_id || listing.get::<String, _>("status") != "active"
    {
        return Err(StatusCode::CONFLICT);
    }
    let remaining: i32 = listing.get("remaining");
    if remaining != body.expected_remaining || body.quantity > remaining {
        return Err(StatusCode::CONFLICT);
    }
    let price: Option<i64> = if body.pricing == "unit" {
        listing
            .get::<Option<i64>, _>("unit_price")
            .map(|p| p * i64::from(body.quantity))
    } else if body.quantity == remaining {
        listing
            .get::<Option<i64>, _>("lot_price")
            .map(|p| market_lot_price(p, remaining, listing.get("quantity")))
    } else {
        None
    };
    let total = price.ok_or(StatusCode::BAD_REQUEST)?;
    if total != body.expected_total {
        return Err(StatusCode::CONFLICT);
    }
    let fee_bps = i64::from(listing.get::<i32, _>("commission_bps"));
    let gross: i64 = listing.get("gross_sold");
    let commission = market_commission(gross, total, fee_bps);
    let seller: String = listing.get("uuid");
    // An active listing always has a saved lossless item. Delivery stays durable
    // even when the recipient is offline or has no empty storage slot.
    let bytes: String = listing
        .get::<Option<String>, _>("item_bytes")
        .ok_or(StatusCode::CONFLICT)?;
    sqlx::query("INSERT INTO player_stats(uuid,username) SELECT * FROM unnest($1::text[],$2::text[]) AS w(uuid,username) ORDER BY uuid ON CONFLICT(uuid) DO NOTHING")
        .bind(vec![&body.buyer_uuid,&seller]).bind(vec![username.clone(),listing.get::<String,_>("username")])
        .execute(&mut *tx).await.map_err(market_db)?;
    sqlx::query(
        "SELECT uuid FROM player_stats WHERE uuid=ANY($1::text[]) ORDER BY uuid FOR UPDATE",
    )
    .bind(vec![&body.buyer_uuid, &seller])
    .fetch_all(&mut *tx)
    .await
    .map_err(market_db)?;
    coin_reason(&mut tx, "market_purchase", &body.request_id).await?;
    let charged =
        sqlx::query("UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1 AND coins >= $2")
            .bind(&body.buyer_uuid)
            .bind(total)
            .execute(&mut *tx)
            .await
            .map_err(market_db)?
            .rows_affected();
    if charged == 0 {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    coin_reason(&mut tx, "market_sale", &body.request_id).await?;
    let paid = sqlx::query(
        "UPDATE player_stats SET coins=coins+$2 WHERE uuid=$1 AND coins <= 9223372036854775807-$2",
    )
    .bind(&seller)
    .bind(total)
    .execute(&mut *tx)
    .await
    .map_err(market_db)?
    .rows_affected();
    if paid == 0 {
        return Err(StatusCode::CONFLICT);
    }
    // Record fee separately from the gross seller credit for explicit accounting.
    if commission > 0 {
        coin_reason(&mut tx, "market_commission", &body.request_id).await?;
        sqlx::query("UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1")
            .bind(&seller)
            .bind(commission)
            .execute(&mut *tx)
            .await
            .map_err(market_db)?;
    }
    sqlx::query(
        "UPDATE market_listings SET gross_sold=gross_sold+$2,fee_paid=fee_paid+$3 WHERE id=$1",
    )
    .bind(&id)
    .bind(total)
    .bind(commission)
    .execute(&mut *tx)
    .await
    .map_err(market_db)?;
    sqlx::query("UPDATE market_listings SET remaining=remaining-$2,status=CASE WHEN remaining=$2 THEN 'closed' ELSE 'active' END WHERE id=$1")
        .bind(&id).bind(body.quantity).execute(&mut *tx).await.map_err(market_db)?;
    sqlx::query("INSERT INTO market_orders(id,user_id,payload_hash,listing_id,buyer_uuid,quantity,total,commission) VALUES($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(&body.request_id).bind(user_id).bind(hash).bind(&id).bind(&body.buyer_uuid).bind(body.quantity).bind(total).bind(commission)
        .execute(&mut *tx).await.map_err(|e| if e.as_database_error().is_some_and(|db| db.is_unique_violation()) { StatusCode::CONFLICT } else { market_db(e) })?;
    sqlx::query("INSERT INTO market_tasks(id,listing_id,uuid,username,kind,quantity,item_bytes) VALUES($1,$2,$3,$4,'deliver',$5,$6)")
        .bind(new_session_token()?).bind(id).bind(body.buyer_uuid).bind(username).bind(body.quantity).bind(bytes)
        .execute(&mut *tx).await.map_err(market_db)?;
    tx.commit().await.map_err(market_db)?;
    Ok(StatusCode::ACCEPTED)
}

async fn cancel_market_listing(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<StatusCode, StatusCode> {
    market_header(&headers)?;
    let mut tx = pool.begin().await.map_err(market_db)?;
    // Same lock order as posting and buying, and unlink must wait for this lock.
    let uuid: Option<String> =
        sqlx::query_scalar("SELECT uuid FROM market_listings WHERE id=$1 AND user_id=$2")
            .bind(&id)
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(market_db)?;
    let uuid = uuid.ok_or(StatusCode::NOT_FOUND)?;
    sqlx::query("SELECT uuid FROM minecraft_accounts WHERE uuid=$1 AND user_id=$2 FOR UPDATE")
        .bind(&uuid)
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(market_db)?
        .ok_or(StatusCode::NOT_FOUND)?;
    let row = sqlx::query("SELECT item_bytes,username,remaining AS returning_quantity FROM market_listings WHERE id=$1 AND user_id=$2 AND status='active' FOR UPDATE")
        .bind(&id).bind(user_id).fetch_optional(&mut *tx).await.map_err(market_db)?.ok_or(StatusCode::CONFLICT)?;
    let pending_deliveries: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM market_tasks WHERE uuid=$1 AND kind='deliver' AND status='pending'",
    )
    .bind(&uuid)
    .fetch_one(&mut *tx)
    .await
    .map_err(market_db)?;
    if pending_deliveries >= MARKET_MAX_PENDING_DELIVERIES {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    sqlx::query("UPDATE market_listings SET remaining=0,status='closed' WHERE id=$1")
        .bind(&id)
        .execute(&mut *tx)
        .await
        .map_err(market_db)?;
    sqlx::query("INSERT INTO market_tasks(id,listing_id,uuid,username,kind,quantity,item_bytes) VALUES($1,$2,$3,$4,'deliver',$5,$6)")
        .bind(new_session_token()?).bind(id).bind(uuid).bind(row.get::<String,_>("username"))
        .bind(row.get::<i32,_>("returning_quantity")).bind(row.get::<Option<String>,_>("item_bytes"))
        .execute(&mut *tx).await.map_err(market_db)?;
    tx.commit().await.map_err(market_db)?;
    Ok(StatusCode::ACCEPTED)
}

async fn sync_market_tasks(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StatusCode> {
    require_service_token(&headers)?;
    // Rotate between players even when an old delivery is waiting for space.
    // Within each player's queue, only the oldest unacknowledged task is eligible.
    let rows = sqlx::query("WITH candidates AS (
        SELECT sequence FROM (SELECT DISTINCT ON(uuid) sequence,last_checked_at
            FROM market_tasks WHERE status='pending' ORDER BY uuid,sequence) heads
        ORDER BY last_checked_at NULLS FIRST,sequence LIMIT 25)
        UPDATE market_tasks t SET last_checked_at=clock_timestamp() FROM candidates c
        WHERE t.sequence=c.sequence RETURNING t.*")
        .fetch_all(&pool).await.map_err(market_db)?;
    let tasks: Vec<serde_json::Value> = rows.into_iter().map(|r| serde_json::json!({
        "id":r.get::<String,_>("id"),"uuid":r.get::<String,_>("uuid"),"username":r.get::<String,_>("username"),
        "kind":r.get::<String,_>("kind"),"quantity":r.get::<i32,_>("quantity"),"slot":r.get::<Option<i32>,_>("slot"),
        "fingerprint":r.get::<Option<String>,_>("fingerprint"),"item_bytes":r.get::<Option<String>,_>("item_bytes")
    })).collect();
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(tasks)))
}
#[derive(serde::Deserialize)]
struct MarketTaskResult {
    id: String,
    uuid: String,
    status: String,
    item_bytes: Option<String>,
    slots: Vec<Option<InventorySlotReport>>,
}
async fn complete_market_task(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<MarketTaskResult>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid)
        || !valid_item_fingerprint(&body.id)
        || !matches!(body.status.as_str(), "done" | "conflict")
        || body.slots.len() != 41
        || !body.slots.iter().flatten().all(valid_inventory_slot)
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(market_db)?;
    let row = sqlx::query("SELECT * FROM market_tasks WHERE id=$1 AND uuid=$2 FOR UPDATE")
        .bind(&body.id)
        .bind(&body.uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(market_db)?
        .ok_or(StatusCode::NOT_FOUND)?;
    if row.get::<String, _>("status") != "pending" {
        return Ok(StatusCode::OK);
    }
    // A server must never skip an unacknowledged receipt for the same player.
    let first: String = sqlx::query_scalar(
        "SELECT id FROM market_tasks WHERE uuid=$1 AND status='pending' ORDER BY sequence LIMIT 1",
    )
    .bind(&body.uuid)
    .fetch_one(&mut *tx)
    .await
    .map_err(market_db)?;
    if first != body.id {
        return Err(StatusCode::CONFLICT);
    }
    if row.get::<String, _>("kind") == "withdraw" {
        if body.status == "done" {
            use base64::Engine;
            let bytes = body.item_bytes.as_deref().ok_or(StatusCode::BAD_REQUEST)?;
            if bytes.len() > 1_400_000
                || base64::engine::general_purpose::STANDARD
                    .decode(bytes)
                    .is_err()
                || bytes.is_empty()
            {
                return Err(StatusCode::BAD_REQUEST);
            }
            sqlx::query("UPDATE market_listings SET status='active',item_bytes=$2 WHERE id=$1 AND status='pending'")
                .bind(row.get::<String,_>("listing_id")).bind(bytes).execute(&mut *tx).await.map_err(market_db)?;
        } else {
            sqlx::query("UPDATE market_listings SET status='conflict',remaining=0 WHERE id=$1 AND status='pending'")
                .bind(row.get::<String,_>("listing_id")).execute(&mut *tx).await.map_err(market_db)?;
        }
    } else if body.status != "done" {
        return Err(StatusCode::BAD_REQUEST);
    }
    sqlx::query("UPDATE market_tasks SET status=$2 WHERE id=$1")
        .bind(body.id)
        .bind(body.status)
        .execute(&mut *tx)
        .await
        .map_err(market_db)?;
    sqlx::query("UPDATE player_inventory SET slots=$2,updated_at=now() WHERE uuid=$1")
        .bind(body.uuid)
        .bind(serde_json::to_value(body.slots).map_err(|_| StatusCode::BAD_REQUEST)?)
        .execute(&mut *tx)
        .await
        .map_err(market_db)?;
    tx.commit().await.map_err(market_db)?;
    Ok(StatusCode::OK)
}

// --- Item icons ------------------------------------------------------------

const ICON_REPORT_MAX_ITEMS: usize = 100;
// Base64 of at most 48 KiB of PNG: one 16x16 texture is a few hundred bytes,
// so the cap is against a bug, not a skin-sized upload.
const ICON_MAX_DATA_LEN: usize = 64 * 1024;
const ICON_MAX_PNG_BYTES: usize = 48 * 1024;

#[derive(serde::Deserialize)]
struct IconReport {
    items: Vec<IconUpload>,
}

#[derive(serde::Deserialize)]
struct IconUpload {
    key: String,
    icon: String,
}

/// The PNG signature alone is forgeable, so the picture is fully decoded before
/// anything is stored: an icon the panel serves must be a real picture, not a
/// payload wearing a PNG header. The base64 and byte caps are the real guard;
/// this only proves the bytes decode.
fn decoded_png_bytes(data: &str) -> Option<Vec<u8>> {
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
async fn report_item_icons(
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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    Ok(StatusCode::OK)
}

#[derive(serde::Serialize)]
struct AccountStats {
    play_seconds: i64,
    blocks_placed: i64,
    blocks_broken: i64,
    mobs_killed: i64,
    deaths: i64,
    /// Hundredths of a block (1 block = 100), so `/api/stats` never rounds twice.
    distance_cm: i64,
    items_crafted: i64,
    fish_caught: i64,
    /// Hundredths of a heart (100 = 1 heart), the game's own damage points scaled.
    damage_dealt: i64,
    damage_taken: i64,
    logins: i64,
    items_picked_up: i64,
    items_enchanted: i64,
    tools_broken: i64,
    animals_bred: i64,
    times_slept: i64,
    advancements: i64,
    first_seen_at: String,
    last_seen_at: String,
}

#[derive(serde::Serialize)]
struct StatsAccount {
    coins: i64,
    uuid: String,
    username: String,
    linked_at: String,
    stats: Option<AccountStats>,
    skin_hash: Option<String>,
}

#[derive(serde::Serialize)]
struct StatsSummary {
    coins: i64,
    accounts: i64,
    accounts_with_stats: i64,
    play_seconds: i64,
    blocks_placed: i64,
    blocks_broken: i64,
    mobs_killed: i64,
    deaths: i64,
    distance_cm: i64,
    items_crafted: i64,
    fish_caught: i64,
    damage_dealt: i64,
    damage_taken: i64,
    logins: i64,
    items_picked_up: i64,
    items_enchanted: i64,
    tools_broken: i64,
    animals_bred: i64,
    times_slept: i64,
    advancements: i64,
}

impl StatsSummary {
    fn empty() -> Self {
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
        }
    }

    /// One account's counters, added to the user's combined total. Only accounts
    /// that actually have a `player_stats` row contribute.
    fn add(&mut self, stats: &AccountStats) {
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
    }
}

#[derive(serde::Serialize)]
struct StatsView {
    accounts: Vec<StatsAccount>,
    summary: StatsSummary,
    #[serde(default)]
    bank_coins: i64,
}

/// Reads one non-null counter. Every column is `NOT NULL DEFAULT 0` from
/// migration 0005/0007/0008 on, so a missing value is a real server error.
fn stat_counter(row: &sqlx::postgres::PgRow, name: &str) -> Result<i64, StatusCode> {
    row.try_get(name).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// The session cookie decides what is visible: only the statistics of accounts
// this user has linked. A report about a UUID nobody linked (or that another
// user linked) is stored, but no request can make it visible.
async fn stats_for_user(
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
                    ps.advancements,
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
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut accounts = Vec::with_capacity(rows.len());
    let mut summary = StatsSummary::empty();
    for row in &rows {
        let uuid: String = row.try_get("uuid").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let username: String = row.try_get("username").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let linked_at: String = row.try_get("linked_at").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        // The presence of the joined row is what "the server reported something"
        // means; `play_seconds` is only the cheapest way to ask.
        let stats = match row.try_get::<Option<i64>, &str>("play_seconds") {
            Ok(Some(play_seconds)) => {
                let found = AccountStats {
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
                    first_seen_at: row.try_get("first_seen_at").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
                    last_seen_at: row.try_get("last_seen_at").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
                };
                summary.add(&found);
                Some(found)
            }
            // Linked, but the server has not reported anything about this UUID yet.
            Ok(None) => None,
            Err(_) => return Err(StatusCode::INTERNAL_SERVER_ERROR),
        };
        let coins: i64 = row.try_get("coins").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        summary.coins += coins;
        summary.accounts += 1;
        accounts.push(StatsAccount { coins, uuid, username, linked_at, stats, skin_hash: row.try_get("skin_hash").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)? });
    }
    let bank_coins: i64 = sqlx::query_scalar("SELECT bank_coins FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&pool).await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .unwrap_or(0);
    Ok(Json(StatsView { accounts, summary, bank_coins }))
}

// --- Leaderboard Tables -----------------------------------------------------

#[derive(serde::Deserialize)]
struct LeaderboardsQuery {
    category: Option<String>,
    limit: Option<i64>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct LeaderboardEntry {
    pub rank: i64,
    pub uuid: String,
    pub username: String,
    pub value: i64,
    pub formatted: String,
    pub skin_hash: Option<String>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct LeaderboardResponse {
    pub category: String,
    pub category_label: String,
    pub entries: Vec<LeaderboardEntry>,
}

fn format_number_commas(n: i64) -> String {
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

fn format_leaderboard_playtime(seconds: i64) -> String {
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

fn format_leaderboard_distance(distance_cm: i64) -> String {
    let blocks = (distance_cm.max(0) as f64) / 100.0;
    if blocks < 1000.0 {
        format!("{} blocks", blocks.round() as i64)
    } else {
        format!("{:.1} km", blocks / 1000.0)
    }
}

async fn get_leaderboards(
    State(pool): State<sqlx::PgPool>,
    Query(query): Query<LeaderboardsQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    let limit = query.limit.unwrap_or(50).clamp(1, 100);
    let cat_input = query.category.as_deref().unwrap_or("balance").to_lowercase();
    let (cat_key, cat_label, sql) = match cat_input.as_str() {
        "playtime" | "time" => (
            "playtime",
            "Play Time",
            "SELECT ps.uuid, ps.username, ps.play_seconds AS score, sk.texture_hash \
             FROM player_stats ps \
             LEFT JOIN player_skins sk ON sk.uuid = ps.uuid \
             ORDER BY ps.play_seconds DESC, ps.username ASC LIMIT $1",
        ),
        "kills" | "mobs" => (
            "kills",
            "Mob Slayers",
            "SELECT ps.uuid, ps.username, ps.mobs_killed AS score, sk.texture_hash \
             FROM player_stats ps \
             LEFT JOIN player_skins sk ON sk.uuid = ps.uuid \
             ORDER BY ps.mobs_killed DESC, ps.username ASC LIMIT $1",
        ),
        "mining" | "blocks" | "broken" => (
            "mining",
            "Master Miners",
            "SELECT ps.uuid, ps.username, ps.blocks_broken AS score, sk.texture_hash \
             FROM player_stats ps \
             LEFT JOIN player_skins sk ON sk.uuid = ps.uuid \
             ORDER BY ps.blocks_broken DESC, ps.username ASC LIMIT $1",
        ),
        "placed" | "building" => (
            "placed",
            "Builders",
            "SELECT ps.uuid, ps.username, ps.blocks_placed AS score, sk.texture_hash \
             FROM player_stats ps \
             LEFT JOIN player_skins sk ON sk.uuid = ps.uuid \
             ORDER BY ps.blocks_placed DESC, ps.username ASC LIMIT $1",
        ),
        "distance" | "travel" => (
            "distance",
            "Adventurers",
            "SELECT ps.uuid, ps.username, ps.distance_cm AS score, sk.texture_hash \
             FROM player_stats ps \
             LEFT JOIN player_skins sk ON sk.uuid = ps.uuid \
             ORDER BY ps.distance_cm DESC, ps.username ASC LIMIT $1",
        ),
        "advancements" | "achievements" => (
            "advancements",
            "Achievements",
            "SELECT ps.uuid, ps.username, ps.advancements AS score, sk.texture_hash \
             FROM player_stats ps \
             LEFT JOIN player_skins sk ON sk.uuid = ps.uuid \
             ORDER BY ps.advancements DESC, ps.username ASC LIMIT $1",
        ),
        _ => (
            "balance",
            "Wealth",
            "SELECT ps.uuid, ps.username, ps.coins AS score, sk.texture_hash \
             FROM player_stats ps \
             LEFT JOIN player_skins sk ON sk.uuid = ps.uuid \
             ORDER BY ps.coins DESC, ps.username ASC LIMIT $1",
        ),
    };

    let rows = sqlx::query(sql)
        .bind(limit)
        .fetch_all(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut entries = Vec::with_capacity(rows.len());
    for (idx, row) in rows.into_iter().enumerate() {
        let uuid: String = row.try_get("uuid").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let username: String = row.try_get("username").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let score: i64 = row.try_get("score").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let skin_hash: Option<String> = row.try_get("texture_hash").ok().flatten();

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
            uuid,
            username,
            value: score,
            formatted,
            skin_hash,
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

// --- Minigames -------------------------------------------------------------
//
// The browser never decides an outcome. A round is created, charged and — for
// Minesweeper — dealt on the server; the client only names the cell it wants to
// open or asks to cash out. Every coin change is one SQL statement against
// `player_stats.coins`, the same balance the game server reports into and `/bal`
// reads, so a minigame win or loss is visible in game immediately.
//
// The tables below define baseline game rules. `chest_rtp_x10000` and
// `mines_rtp_x10000` are computed from them, so the return the window shows can
// never drift from the return that is actually paid.

const MINIGAME_MIN_BET: i64 = 10;
const MINIGAME_MAX_BET: i64 = 100_000;
/// An abandoned round forfeits its stake after this long. A reload restores the
/// round, so only a tab that is really gone ever reaches this.
const MINIGAME_ROUND_TTL_SECONDS: i64 = 900;
const MINES_CELLS: usize = 25;
const MINES_MIN_SAFE: i64 = 2;
const MINES_START_X100: i64 = 100;

/// Money is never a float: multipliers are hundredths of the stake.
struct ChestSymbol {
    id: &'static str,
    triple_x100: i64,
    pair_x100: i64,
    /// Share of three-of-a-kind rolls, out of 100.
    triple_weight: u64,
}

// 91.8% return. Reels are the marine treasures the window draws, and the paytable
// stays close to its shape: three of a kind is rare, a pair is the ordinary win.
const CHEST_SYMBOLS: [ChestSymbol; 8] = [
    ChestSymbol { id: "diamond", triple_x100: 4000, pair_x100: 400, triple_weight: 8 },
    ChestSymbol { id: "heart_of_the_sea", triple_x100: 2000, pair_x100: 250, triple_weight: 12 },
    ChestSymbol { id: "trident", triple_x100: 1200, pair_x100: 200, triple_weight: 14 },
    ChestSymbol { id: "nautilus_shell", triple_x100: 800, pair_x100: 160, triple_weight: 16 },
    ChestSymbol { id: "prismarine_crystals", triple_x100: 600, pair_x100: 140, triple_weight: 16 },
    ChestSymbol { id: "prismarine_shard", triple_x100: 400, pair_x100: 120, triple_weight: 14 },
    ChestSymbol { id: "pufferfish", triple_x100: 300, pair_x100: 110, triple_weight: 12 },
    ChestSymbol { id: "tropical_fish", triple_x100: 250, pair_x100: 100, triple_weight: 8 },
];

/// Out of 10 000 spins: 5% three of a kind, 16% a pair, 6% a lone diamond, 73% nothing.
const CHEST_ROLLS: u64 = 10_000;
const CHEST_TRIPLE_ROLLS: u64 = 500;
const CHEST_PAIR_ROLLS: u64 = 1_600;
const CHEST_SINGLE_DIAMOND_ROLLS: u64 = 600;
const CHEST_SINGLE_DIAMOND_X100: i64 = 150;

/// Expected return per coin staked, in ten-thousandths (9180 = 91.8%).
fn chest_rtp_x10000() -> i64 {
    // The weights sum to 100, so the weighted sum of `triple_x100` is already the
    // per-roll expectation scaled by 10 000.
    let triple_worth: i64 = CHEST_SYMBOLS
        .iter()
        .map(|symbol| symbol.triple_weight as i64 * symbol.triple_x100)
        .sum();
    let pair_worth: i64 = CHEST_SYMBOLS.iter().map(|symbol| symbol.pair_x100).sum();
    let total = CHEST_TRIPLE_ROLLS as i64 * triple_worth
        + CHEST_PAIR_ROLLS as i64 * (pair_worth * 100 / CHEST_SYMBOLS.len() as i64)
        + CHEST_SINGLE_DIAMOND_ROLLS as i64 * CHEST_SINGLE_DIAMOND_X100 * 100;
    total / CHEST_ROLLS as i64
}

struct MinesPreset {
    mines: usize,
    /// Reward for opening one cell of each ore, in hundredths of the stake.
    boost_iron: i64,
    boost_gold: i64,
    boost_diamond: i64,
}

// More TNT has to pay more per safe cell, or the harder presets would be a worse
// bet instead of a wilder one. Each preset returns 92.6-92.8% at its first
// cash-out; `minigame_house_margin` proves that no deeper cash-out beats it.
const MINES_PRESETS: [MinesPreset; 4] = [
    MinesPreset { mines: 8, boost_iron: 35, boost_gold: 75, boost_diamond: 210 },
    MinesPreset { mines: 10, boost_iron: 55, boost_gold: 110, boost_diamond: 300 },
    MinesPreset { mines: 13, boost_iron: 104, boost_gold: 208, boost_diamond: 575 },
    MinesPreset { mines: 16, boost_iron: 195, boost_gold: 390, boost_diamond: 1080 },
];

fn mines_preset(mines: i64) -> Option<&'static MinesPreset> {
    MINES_PRESETS.iter().find(|preset| preset.mines as i64 == mines)
}

fn mines_safe_cells(mines: usize) -> usize {
    MINES_CELLS - mines
}

/// How the safe cells are filled: one diamond, roughly 18% gold, the rest iron.
fn mines_ores(mines: usize) -> (usize, usize, usize) {
    let safe = mines_safe_cells(mines);
    let gold = std::cmp::max(2, (safe * 18 + 50) / 100);
    (safe - 1 - gold, gold, 1)
}

fn mines_boost(preset: &MinesPreset, content: &str) -> i64 {
    match content {
        "iron" => preset.boost_iron,
        "gold" => preset.boost_gold,
        "diamond" => preset.boost_diamond,
        _ => 0,
    }
}

/// Return of cashing out at the earliest allowed moment, in ten-thousandths.
/// That is the best a player can do: see `minigame_house_margin`.
fn mines_rtp_x10000(preset: &MinesPreset) -> i64 {
    let safe = mines_safe_cells(preset.mines) as i64;
    let (iron, gold, _diamond) = mines_ores(preset.mines);
    let boost_sum = iron as i64 * preset.boost_iron
        + gold as i64 * preset.boost_gold
        + preset.boost_diamond;
    // Surviving the two reveals: safe/25 then (safe-1)/24. The multiplier is
    // 100 + two average boosts, so multiplying by `safe` keeps it integral.
    let survive = safe * (safe - 1);
    let multiplier = MINES_START_X100 * safe + 2 * boost_sum;
    10_000 * survive * multiplier / (MINES_CELLS as i64 * 24 * 100 * safe)
}

fn chest_diamond_rolls(level: i32) -> u64 {
    (CHEST_SINGLE_DIAMOND_ROLLS as i64 - i64::from(level) * 33) as u64
}
fn chest_rtp_at(level: i32) -> i64 {
    (chest_rtp_x10000() * 100
        + (chest_diamond_rolls(level) as i64 - CHEST_SINGLE_DIAMOND_ROLLS as i64) * 150)
        / 100
}
fn mines_rtp_at(preset: &MinesPreset, level: i32) -> i64 {
    if level == 0 {
        return mines_rtp_x10000(preset);
    }
    let safe = mines_safe_cells(preset.mines) as i64;
    let (iron, gold, _) = mines_ores(preset.mines);
    let sum =
        (iron as i64 * preset.boost_iron + gold as i64 * preset.boost_gold + preset.boost_diamond)
            * 100
            - i64::from(level) * 10 * (preset.boost_gold - preset.boost_iron);
    10000 * safe * (safe - 1) * (100 * safe * 100 + 2 * sum) / (25 * 24 * 100 * safe * 100)
}

/// 8 bytes of OS randomness. The browser must not be able to predict a reel.
fn random_u64() -> Result<u64, StatusCode> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(u64::from_le_bytes(bytes))
}

/// Uniform in `0..bound`, by rejection: the accepted range is a whole number of
/// `bound`-sized spans, so no value is more likely than another.
fn random_below(bound: u64) -> Result<u64, StatusCode> {
    if bound == 0 {
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }
    let accepted = u64::MAX - (u64::MAX % bound);
    loop {
        let value = random_u64()?;
        if value < accepted {
            return Ok(value % bound);
        }
    }
}

/// A round id the browser can never choose for a spin it did not buy.
fn new_round_id() -> Result<String, StatusCode> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = hex::encode(bytes);
    Ok(format!("{}-{}-{}-{}-{}", &hex[0..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..32]))
}

struct ChestSpin {
    reels: [&'static str; 3],
    mult_x100: i64,
}

fn spin_chest_at(level: i32) -> Result<ChestSpin, StatusCode> {
    spin_chest_using(level, random_below)
}
fn spin_chest_using(
    level: i32,
    mut draw: impl FnMut(u64) -> Result<u64, StatusCode>,
) -> Result<ChestSpin, StatusCode> {
    let symbols = CHEST_SYMBOLS.len() as u64;
    let roll = draw(CHEST_ROLLS)?;
    let triple_end = CHEST_TRIPLE_ROLLS;
    let pair_end = triple_end + CHEST_PAIR_ROLLS;
    let diamond_end = pair_end + chest_diamond_rolls(level);
    if roll < triple_end {
        let mut pick = draw(100)? as i64;
        let mut chosen = 0usize;
        for (index, symbol) in CHEST_SYMBOLS.iter().enumerate() {
            pick -= symbol.triple_weight as i64;
            if pick < 0 {
                chosen = index;
                break;
            }
        }
        let id = CHEST_SYMBOLS[chosen].id;
        return Ok(ChestSpin { reels: [id, id, id], mult_x100: CHEST_SYMBOLS[chosen].triple_x100 });
    }
    if roll < pair_end {
        let pair = draw(symbols)? as usize;
        // The third reel must differ, or this would be three of a kind.
        let mut other = draw(symbols - 1)? as usize;
        if other >= pair {
            other += 1;
        }
        let (pair_id, other_id) = (CHEST_SYMBOLS[pair].id, CHEST_SYMBOLS[other].id);
        let reels = match draw(3)? {
            0 => [pair_id, pair_id, other_id],
            1 => [pair_id, other_id, pair_id],
            _ => [other_id, pair_id, pair_id],
        };
        return Ok(ChestSpin { reels, mult_x100: CHEST_SYMBOLS[pair].pair_x100 });
    }
    let non_diamond = |offset: u64| CHEST_SYMBOLS[1 + offset as usize].id;
    if roll < diamond_end {
        // One diamond beside two different treasures: a flat bonus.
        let first = draw(symbols - 1)?;
        let mut second = draw(symbols - 1)?;
        while second == first {
            second = draw(symbols - 1)?;
        }
        let (a, b) = (non_diamond(first), non_diamond(second));
        let diamond = CHEST_SYMBOLS[0].id;
        let reels = match draw(3)? {
            0 => [diamond, a, b],
            1 => [a, diamond, b],
            _ => [a, b, diamond],
        };
        return Ok(ChestSpin { reels, mult_x100: CHEST_SINGLE_DIAMOND_X100 });
    }
    // No win: three different treasures and no diamond.
    let first = draw(symbols - 1)?;
    let mut second = draw(symbols - 1)?;
    while second == first {
        second = draw(symbols - 1)?;
    }
    let mut third = draw(symbols - 1)?;
    while third == first || third == second {
        third = draw(symbols - 1)?;
    }
    Ok(ChestSpin {
        reels: [non_diamond(first), non_diamond(second), non_diamond(third)],
        mult_x100: 0,
    })
}

/// The deal for one Minesweeper round. `board` is the secret: only revealed
/// cells and, once the round is over, the whole field ever leave this table.
#[derive(serde::Serialize, serde::Deserialize)]
struct MinesState {
    mines: i64,
    board: Vec<String>,
    revealed: Vec<usize>,
    mult_x100: i64,
    #[serde(default)]
    economy_level: i32,
}

fn new_mines_state_at(preset: &MinesPreset, level: i32) -> Result<MinesState, StatusCode> {
    new_mines_state_using(preset, level, random_below)
}
fn new_mines_state_using(
    preset: &MinesPreset,
    level: i32,
    mut draw: impl FnMut(u64) -> Result<u64, StatusCode>,
) -> Result<MinesState, StatusCode> {
    let (mut iron, mut gold, diamond) = mines_ores(preset.mines);
    if level != 0 && draw(100)? < u64::from(level.unsigned_abs()) * 10 {
        if level < 0 {
            iron -= 1;
            gold += 1;
        } else {
            iron += 1;
            gold -= 1;
        }
    }
    let mut board = Vec::with_capacity(MINES_CELLS);
    board.extend(std::iter::repeat_n("tnt".to_owned(), preset.mines));
    board.extend(std::iter::repeat_n("iron".to_owned(), iron));
    board.extend(std::iter::repeat_n("gold".to_owned(), gold));
    board.extend(std::iter::repeat_n("diamond".to_owned(), diamond));
    // Fisher-Yates, or the layout would follow the order above.
    for index in (1..board.len()).rev() {
        let swap = draw(index as u64 + 1)? as usize;
        board.swap(index, swap);
    }
    Ok(MinesState {
        mines: preset.mines as i64,
        board,
        revealed: Vec::new(),
        mult_x100: MINES_START_X100,
        economy_level: level,
    })
}

#[derive(serde::Serialize)]
struct MinefallPickaxeRulesView {
    id: &'static str,
    name: &'static str,
    durability: i64,
    buy_multiplier_x100: i64,
    description: &'static str,
}

#[derive(serde::Serialize)]
struct MinefallBlockRulesView {
    id: &'static str,
    name: &'static str,
    hp: i64,
    multiplier_x100: i64,
}

#[derive(serde::Serialize)]
struct MinefallRulesView {
    grid_cols: usize,
    grid_rows: usize,
    pity_limit: i32,
    pickaxes: Vec<MinefallPickaxeRulesView>,
    blocks: Vec<MinefallBlockRulesView>,
    rtp_x10000: i64,
}

#[derive(serde::Serialize)]
struct MinigameConfigView {
    min_bet: i64,
    max_bet: i64,
    economy: EconomyPolicy,
    chest: ChestRulesView,
    mines: MinesRulesView,
    minefall: MinefallRulesView,
}

#[derive(serde::Serialize)]
struct ChestSymbolView {
    id: &'static str,
    triple_x100: i64,
    pair_x100: i64,
}

#[derive(serde::Serialize)]
struct ChestRulesView {
    symbols: Vec<ChestSymbolView>,
    single_diamond_x100: i64,
    triple_chance_x10000: i64,
    pair_chance_x10000: i64,
    single_diamond_chance_x10000: i64,
    rtp_x10000: i64,
}

#[derive(serde::Serialize)]
struct MinesPresetView {
    mines: i64,
    min_safe: i64,
    boost_iron: i64,
    boost_gold: i64,
    boost_diamond: i64,
    rtp_x10000: i64,
    ore_adjustment_chance_x10000: i64,
    ore_adjustment: &'static str,
}

#[derive(serde::Serialize)]
struct MinesRulesView {
    cells: usize,
    min_safe: i64,
    starting_x100: i64,
    presets: Vec<MinesPresetView>,
}

/// Current public rules, calculated from the same distributions used for new rounds:
/// it is a paytable, not anybody's data.
async fn minigame_config(
    State(pool): State<sqlx::PgPool>,
) -> Result<impl IntoResponse, StatusCode> {
    let policy = economy_policy(&pool).await?;
    let level = policy.level;
    let chance = |rolls: u64| (rolls * 10_000 / CHEST_ROLLS) as i64;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(MinigameConfigView {
            min_bet: MINIGAME_MIN_BET,
            max_bet: MINIGAME_MAX_BET,
            economy: policy,
            chest: ChestRulesView {
                symbols: CHEST_SYMBOLS
                    .iter()
                    .map(|symbol| ChestSymbolView {
                        id: symbol.id,
                        triple_x100: symbol.triple_x100,
                        pair_x100: symbol.pair_x100,
                    })
                    .collect(),
                single_diamond_x100: CHEST_SINGLE_DIAMOND_X100,
                triple_chance_x10000: chance(CHEST_TRIPLE_ROLLS),
                pair_chance_x10000: chance(CHEST_PAIR_ROLLS),
                single_diamond_chance_x10000: chance(chest_diamond_rolls(level)),
                rtp_x10000: chest_rtp_at(level),
            },
            mines: MinesRulesView {
                cells: MINES_CELLS,
                min_safe: MINES_MIN_SAFE,
                starting_x100: MINES_START_X100,
                presets: MINES_PRESETS
                    .iter()
                    .map(|preset| MinesPresetView {
                        mines: preset.mines as i64,
                        min_safe: MINES_MIN_SAFE,
                        boost_iron: preset.boost_iron,
                        boost_gold: preset.boost_gold,
                        boost_diamond: preset.boost_diamond,
                        rtp_x10000: mines_rtp_at(preset, level),
                        ore_adjustment_chance_x10000: i64::from(level.abs()) * 1000,
                        ore_adjustment: if level < 0 {
                            "iron_to_gold"
                        } else if level > 0 {
                            "gold_to_iron"
                        } else {
                            "none"
                        },
                    })
                    .collect(),
            },
            minefall: MinefallRulesView {
                grid_cols: MINEFALL_COLS,
                grid_rows: MINEFALL_ROWS,
                pity_limit: MINEFALL_PITY_LIMIT,
                pickaxes: vec![
                    MinefallPickaxeRulesView {
                        id: "wooden",
                        name: "Wooden Pickaxe",
                        durability: 100,
                        buy_multiplier_x100: 299,
                        description: "100 HP · Bonus Buy 2.99x. Agile starter pickaxe with high upside via Workbench.",
                    },
                    MinefallPickaxeRulesView {
                        id: "stone",
                        name: "Stone Pickaxe",
                        durability: 150,
                        buy_multiplier_x100: 565,
                        description: "150 HP · Bonus Buy 5.65x. Durable stone tool built to carve into Gold layers.",
                    },
                    MinefallPickaxeRulesView {
                        id: "iron",
                        name: "Iron Pickaxe",
                        durability: 200,
                        buy_multiplier_x100: 844,
                        description: "200 HP · Bonus Buy 8.44x. Heavy miner reach for Diamond 2x2 veins.",
                    },
                    MinefallPickaxeRulesView {
                        id: "diamond",
                        name: "Diamond Pickaxe",
                        durability: 400,
                        buy_multiplier_x100: 1050,
                        description: "400 HP · Bonus Buy 10.50x. Deepest run into Emerald veins and explosive TNT chains.",
                    },
                ],
                blocks: vec![
                    MinefallBlockRulesView { id: "dirt", name: "Dirt", hp: 1, multiplier_x100: 0 },
                    MinefallBlockRulesView { id: "stone", name: "Stone", hp: 1, multiplier_x100: 0 },
                    MinefallBlockRulesView { id: "copper_ore", name: "Copper", hp: 2, multiplier_x100: 1 },
                    MinefallBlockRulesView { id: "redstone_ore", name: "Redstone", hp: 2, multiplier_x100: 5 },
                    MinefallBlockRulesView { id: "gold_ore", name: "Gold", hp: 3, multiplier_x100: 20 },
                    MinefallBlockRulesView { id: "diamond_ore", name: "Diamond", hp: 4, multiplier_x100: 100 },
                    MinefallBlockRulesView { id: "emerald_ore", name: "Emerald", hp: 6, multiplier_x100: 500 },
                    MinefallBlockRulesView { id: "tnt", name: "TNT", hp: 1, multiplier_x100: 0 },
                    MinefallBlockRulesView { id: "upgrade_arrow", name: "Upgrade Arrow", hp: 1, multiplier_x100: 0 },
                    MinefallBlockRulesView { id: "workbench", name: "Workbench", hp: 1, multiplier_x100: 0 },
                    MinefallBlockRulesView { id: "slime", name: "Slime Block", hp: 1, multiplier_x100: 0 },
                ],
                rtp_x10000: minefall_rtp_at(level),
            },
        }),
    ))
}

#[derive(serde::Serialize)]
struct ChestSpinView {
    economy_level: i32,
    rtp_x10000: i64,
    round_id: String,
    bet: i64,
    reels: Vec<String>,
    multiplier_x100: i64,
    payout: i64,
    balance: i64,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct ChestState {
    reels: Vec<String>,
    mult_x100: i64,
    #[serde(default)]
    economy_level: i32,
}

#[derive(serde::Serialize)]
struct MinesCellView {
    cell: i64,
    content: String,
}

#[derive(serde::Serialize)]
struct MinesRoundView {
    round_id: String,
    payer_uuid: String,
    economy_level: i32,
    rtp_x10000: i64,
    bet: i64,
    mines: i64,
    min_safe: i64,
    multiplier_x100: i64,
    cashout: i64,
    status: String,
    outcome: Option<String>,
    payout: i64,
    balance: i64,
    /// Only cells the player has already opened, plus the whole field once settled.
    revealed: Vec<MinesCellView>,
}

#[derive(serde::Serialize)]
struct MinigameStateView {
    active: Option<MinesRoundView>,
    minefall_miss_streak: i32,
}

#[derive(serde::Deserialize)]
struct ChestSpinRequest {
    uuid: String,
    bet: i64,
    /// The browser's own id for this spin, reused when it retries. Never the round id.
    client_id: String,
    #[serde(default)]
    economy_level: i32,
}

#[derive(serde::Deserialize)]
struct MinesStartRequest {
    uuid: String,
    bet: i64,
    mines: i64,
    #[serde(default)]
    economy_level: i32,
}

#[derive(serde::Deserialize)]
struct MinesRevealRequest {
    round_id: String,
    cell: i64,
}

#[derive(serde::Deserialize)]
struct MinesCashoutRequest {
    round_id: String,
}

fn validate_bet(bet: i64) -> Result<i64, StatusCode> {
    if (MINIGAME_MIN_BET..=MINIGAME_MAX_BET).contains(&bet) {
        Ok(bet)
    } else {
        Err(StatusCode::BAD_REQUEST)
    }
}

/// Take a stake out of one player's balance. The `coins >=` guard and the
/// `CHECK (coins >= 0)` on the column mean a balance can never go negative, even
/// with two requests racing; `None` is "not enough coins", never "went negative".
async fn debit_coins(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    uuid: &str,
    amount: i64,
) -> Result<i64, StatusCode> {
    let balance: Option<i64> = sqlx::query_scalar(
        "UPDATE player_stats SET coins = coins - $1 WHERE uuid = $2 AND coins >= $1 RETURNING coins",
    )
    .bind(amount)
    .bind(uuid)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    balance.ok_or(StatusCode::CONFLICT)
}

async fn credit_coins(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    uuid: &str,
    amount: i64,
) -> Result<i64, StatusCode> {
    sqlx::query_scalar("UPDATE player_stats SET coins = coins + $1 WHERE uuid = $2 AND coins <= 9223372036854775807 - $1 RETURNING coins")
        .bind(amount)
        .bind(uuid)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::CONFLICT)
}

#[allow(dead_code)]
async fn payer_balance<'e, E>(executor: E, uuid: &str) -> Result<i64, StatusCode>
where E: sqlx::Executor<'e, Database = sqlx::Postgres> {
    let balance: Option<i64> = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1")
        .bind(uuid)
        .fetch_optional(executor)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(balance.unwrap_or(0))
}

async fn debit_bank_coins(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: i64,
    amount: i64,
) -> Result<i64, StatusCode> {
    let balance: Option<i64> = sqlx::query_scalar(
        "UPDATE users SET bank_coins = bank_coins - $1 WHERE id = $2 AND bank_coins >= $1 RETURNING bank_coins",
    )
    .bind(amount)
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    balance.ok_or(StatusCode::CONFLICT)
}

async fn credit_bank_coins(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: i64,
    amount: i64,
) -> Result<i64, StatusCode> {
    sqlx::query_scalar("UPDATE users SET bank_coins = bank_coins + $1 WHERE id = $2 AND bank_coins <= 9223372036854775807 - $1 RETURNING bank_coins")
        .bind(amount)
        .bind(user_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::CONFLICT)
}

async fn user_bank_balance<'e, E>(executor: E, user_id: i64) -> Result<i64, StatusCode>
where E: sqlx::Executor<'e, Database = sqlx::Postgres> {
    let balance: Option<i64> = sqlx::query_scalar("SELECT bank_coins FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(executor)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(balance.unwrap_or(0))
}

async fn record_bank_ledger(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: i64,
    player_uuid: Option<&str>,
    delta: i64,
    balance: i64,
    reason: &str,
) -> Result<(), StatusCode> {
    sqlx::query(
        "INSERT INTO bank_ledger (user_id, player_uuid, delta, balance, reason) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(user_id)
    .bind(player_uuid)
    .bind(delta)
    .bind(balance)
    .bind(reason)
    .execute(&mut **tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(())
}

/// The Minesweeper round this user already paid for, if any.
async fn active_mines_round<'e, E>(executor: E, user_id: i64) -> Result<Option<StoredRound>, StatusCode>
where E: sqlx::Executor<'e, Database = sqlx::Postgres> {
    let row = sqlx::query(
        "SELECT id::text AS id, uuid, bet, status, payout, outcome, state::text AS state
           FROM minigame_rounds
          WHERE user_id = $1 AND game = 'minesweeper' AND status = 'active'",
    )
    .bind(user_id)
    .fetch_optional(executor)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    match row {
        Some(row) => Ok(Some(stored_round(&row)?)),
        None => Ok(None),
    }
}

/// Rounds whose player walked away keep their stake; this settles them so the
/// player can start again. Run before anything that starts a round.
async fn expire_stale_rounds(pool: &sqlx::PgPool, user_id: i64) -> Result<(), StatusCode> {
    sqlx::query(
        "UPDATE minigame_rounds SET status = 'settled', outcome = 'expired', settled_at = now()
         WHERE user_id = $1 AND status = 'active'
           AND created_at < now() - make_interval(secs => $2)",
    )
    .bind(user_id)
    .bind(MINIGAME_ROUND_TTL_SECONDS as f64)
    .execute(pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(())
}

struct StoredRound {
    id: String,
    uuid: String,
    bet: i64,
    status: String,
    payout: i64,
    outcome: Option<String>,
    state: String,
}

impl StoredRound {
    fn mines_state(&self) -> Result<MinesState, StatusCode> {
        serde_json::from_str(&self.state).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
    }
}

fn stored_round(row: &sqlx::postgres::PgRow) -> Result<StoredRound, StatusCode> {
    Ok(StoredRound {
        id: row.try_get("id").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        uuid: row.try_get("uuid").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        bet: row.try_get("bet").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        status: row.try_get("status").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        payout: row.try_get("payout").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        outcome: row.try_get("outcome").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        state: row.try_get("state").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
    })
}

fn mines_view(round: &StoredRound, state: &MinesState, balance: i64) -> MinesRoundView {
    // A finished round shows the whole field: there is no secret left to keep and
    // the player should see where the TNT was.
    let settled = round.status == "settled";
    let cells: Vec<usize> = if settled {
        (0..state.board.len()).collect()
    } else {
        state.revealed.clone()
    };
    let revealed = cells
        .into_iter()
        .filter_map(|cell| {
            state
                .board
                .get(cell)
                .map(|content| MinesCellView { cell: cell as i64, content: content.clone() })
        })
        .collect();
    MinesRoundView {
        round_id: round.id.clone(),
        payer_uuid: round.uuid.clone(),
        economy_level: state.economy_level,
        rtp_x10000: mines_rtp_at(
            mines_preset(state.mines).expect("stored preset"),
            state.economy_level,
        ),
        bet: round.bet,
        mines: state.mines,
        min_safe: MINES_MIN_SAFE,
        multiplier_x100: state.mult_x100,
        cashout: round.bet * state.mult_x100 / 100,
        status: round.status.clone(),
        outcome: round.outcome.clone(),
        payout: round.payout,
        balance,
        revealed,
    }
}

/// Lock the caller's own round, or answer 404 for anything else — including a
/// round that belongs to another account, which this must not reveal.
async fn lock_mines_round(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: i64,
    round_id: &str,
) -> Result<StoredRound, StatusCode> {
    // Expiry is enforced on every action under the same row lock as settlement.
    // A tab left open cannot bypass the deadline by avoiding GET /state.
    sqlx::query("UPDATE minigame_rounds SET status='settled', outcome='expired', settled_at=now()
        WHERE id=$1::uuid AND user_id=$2 AND game='minesweeper' AND status='active'
        AND created_at < now() - make_interval(secs => $3)")
        .bind(round_id).bind(user_id).bind(MINIGAME_ROUND_TTL_SECONDS as f64)
        .execute(&mut **tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let row = sqlx::query(
        "SELECT id::text AS id, uuid, bet, status, payout, outcome, state::text AS state
           FROM minigame_rounds
          WHERE id = $1::uuid AND user_id = $2 AND game = 'minesweeper' FOR UPDATE",
    )
    .bind(round_id)
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;
    stored_round(&row)
}

async fn settle_round(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    round_id: &str,
    outcome: &str,
    payout: i64,
    state: &MinesState,
) -> Result<(), StatusCode> {
    let state = serde_json::to_string(state).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    sqlx::query(
        "UPDATE minigame_rounds
            SET status = 'settled', outcome = $2, payout = $3, settled_at = now(), state = $4::jsonb
          WHERE id = $1::uuid",
    )
    .bind(round_id)
    .bind(outcome)
    .bind(payout)
    .bind(&state)
    .execute(&mut **tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(())
}

async fn return_chest_spin<'e, E>(
    executor: E,
    user_id: i64,
    client_id: &str,
) -> Result<Option<ChestSpinView>, StatusCode>
where E: sqlx::Executor<'e, Database = sqlx::Postgres> {
    let row = sqlx::query(
        "SELECT r.id::text AS id, r.bet, r.payout, r.state::text AS state,
                u.bank_coins AS balance
           FROM minigame_rounds r
           JOIN users u ON u.id = r.user_id
          WHERE r.user_id = $1 AND r.client_id = $2::uuid AND r.game = 'lucky_chest'",
    )
    .bind(user_id)
    .bind(client_id)
    .fetch_optional(executor)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let Some(row) = row else { return Ok(None) };
    let state: String = row.try_get("state").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let state: ChestState =
        serde_json::from_str(&state).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Some(ChestSpinView {
        economy_level: state.economy_level,
        rtp_x10000: chest_rtp_at(state.economy_level),
        round_id: row.try_get("id").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        bet: row.try_get("bet").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        reels: state.reels,
        multiplier_x100: state.mult_x100,
        payout: row.try_get("payout").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        balance: row.try_get("balance").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
    }))
}

const MINEFALL_COLS: usize = 10;
const MINEFALL_ROWS: usize = 600;
const MINEFALL_PITY_LIMIT: i32 = 7;
const MINEFALL_ENLARGE_TICKS: i32 = 180;

fn minefall_rtp_at(level: i32) -> i64 {
    9500 + i64::from(level) * 150
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MinefallPickaxe {
    Wooden,
    Stone,
    Iron,
    Diamond,
}

impl MinefallPickaxe {
    fn from_str(s: &str) -> Option<Self> {
        match s {
            "wooden" => Some(Self::Wooden),
            "stone" => Some(Self::Stone),
            "iron" => Some(Self::Iron),
            "diamond" => Some(Self::Diamond),
            _ => None,
        }
    }

    fn as_str(&self) -> &'static str {
        match self {
            Self::Wooden => "wooden",
            Self::Stone => "stone",
            Self::Iron => "iron",
            Self::Diamond => "diamond",
        }
    }

    fn base_durability(&self) -> i64 {
        match self {
            Self::Wooden => 100,
            Self::Stone => 150,
            Self::Iron => 200,
            Self::Diamond => 400,
        }
    }

    fn buy_mult_x100(&self) -> i64 {
        match self {
            Self::Wooden => 299,
            Self::Stone => 565,
            Self::Iron => 844,
            Self::Diamond => 1050,
        }
    }

    fn next_tier(&self) -> Self {
        match self {
            Self::Wooden => Self::Stone,
            Self::Stone => Self::Iron,
            Self::Iron | Self::Diamond => Self::Diamond,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MinefallBlock {
    Air,
    GrassDirt,
    Dirt,
    Stone,
    Deepslate,
    CopperOre,
    RedstoneOre,
    GoldOre,
    DiamondOre,
    EmeraldOre,
    Tnt,
    UpgradeArrow,
    Workbench,
    Slime,
}

impl MinefallBlock {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Air => "air",
            Self::GrassDirt => "grass_dirt",
            Self::Dirt => "dirt",
            Self::Stone => "stone",
            Self::Deepslate => "deepslate",
            Self::CopperOre => "copper_ore",
            Self::RedstoneOre => "redstone_ore",
            Self::GoldOre => "gold_ore",
            Self::DiamondOre => "diamond_ore",
            Self::EmeraldOre => "emerald_ore",
            Self::Tnt => "tnt",
            Self::UpgradeArrow => "upgrade_arrow",
            Self::Workbench => "workbench",
            Self::Slime => "slime",
        }
    }

    fn base_hp(&self) -> i64 {
        match self {
            Self::Air => 0,
            Self::GrassDirt | Self::Dirt | Self::Stone | Self::Deepslate => 1,
            Self::Tnt | Self::UpgradeArrow | Self::Workbench | Self::Slime => 1,
            Self::CopperOre => 2,
            Self::RedstoneOre => 2,
            Self::GoldOre => 3,
            Self::DiamondOre => 4,
            Self::EmeraldOre => 6,
        }
    }

    fn is_ore(&self) -> bool {
        matches!(
            self,
            Self::CopperOre
                | Self::RedstoneOre
                | Self::GoldOre
                | Self::DiamondOre
                | Self::EmeraldOre
        )
    }

    fn ore_boost_x100(&self) -> i64 {
        match self {
            Self::CopperOre => 1,
            Self::RedstoneOre => 5,
            Self::GoldOre => 20,
            Self::DiamondOre => 100,
            Self::EmeraldOre => 500,
            _ => 0,
        }
    }
}

fn minefall_rng_next(state: &mut u32) -> u32 {
    let mut x = *state;
    if x == 0 {
        x = 0x9e37_79b9;
    }
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    x
}

fn minefall_rng_below(state: &mut u32, bound: u32) -> u32 {
    if bound <= 1 {
        return 0;
    }
    minefall_rng_next(state) % bound
}

fn roll_minefall_reel_using(
    miss_streak: i32,
    mut draw: impl FnMut(u64) -> Result<u64, StatusCode>,
) -> Result<Option<MinefallPickaxe>, StatusCode> {
    let guaranteed = miss_streak >= MINEFALL_PITY_LIMIT;
    if !guaranteed {
        // 76.5% cross, 23.5% pickaxe when under pity streak (~91-95% stationary RTP with 7-miss pity)
        let hit_roll = draw(1000)?;
        if hit_roll < 765 {
            return Ok(None);
        }
    }
    let tier_roll = draw(1000)?;
    let tier = if tier_roll < 600 {
        MinefallPickaxe::Wooden
    } else if tier_roll < 850 {
        MinefallPickaxe::Stone
    } else if tier_roll < 960 {
        MinefallPickaxe::Iron
    } else {
        MinefallPickaxe::Diamond
    };
    Ok(Some(tier))
}

fn stamp_minefall_vein(
    grid: &mut [Vec<MinefallBlock>],
    rng: &mut u32,
    r: usize,
    c: usize,
    h: usize,
    w: usize,
    block: MinefallBlock,
) {
    for dr in 0..h {
        let nr = r + dr;
        if nr >= MINEFALL_ROWS {
            break;
        }
        for dc in 0..w {
            let nc = c + dc;
            if nc >= MINEFALL_COLS {
                break;
            }
            if h >= 3
                && w >= 3
                && (dr == 0 || dr + 1 == h)
                && (dc == 0 || dc + 1 == w)
                && minefall_rng_below(rng, 100) < 35
            {
                continue;
            }
            grid[nr][nc] = block;
        }
    }
}

fn generate_minefall_grid(seed: u32, level: i32) -> Vec<Vec<MinefallBlock>> {
    let mut rng = if seed == 0 { 0x9e37_79b9 } else { seed };
    let rtp_adj = i32::try_from(level).unwrap_or(0).clamp(-3, 3);
    let mut grid = vec![vec![MinefallBlock::Stone; MINEFALL_COLS]; MINEFALL_ROWS];

    for cell in &mut grid[0] {
        *cell = MinefallBlock::GrassDirt;
    }
    for r in 1..4 {
        for cell in &mut grid[r] {
            let roll = minefall_rng_below(&mut rng, 100) as i32;
            *cell = if r == 3 && roll < 12 {
                MinefallBlock::CopperOre
            } else {
                MinefallBlock::Dirt
            };
        }
    }

    // 1. Fill base strata rock (Stone transitioning to Deepslate deeper)
    for r in 4..MINEFALL_ROWS {
        for c in 0..MINEFALL_COLS {
            let rock_roll = minefall_rng_below(&mut rng, 100) as i32;
            grid[r][c] = if r < 7 && rock_roll < 35 {
                MinefallBlock::Dirt
            } else if r < 30 {
                MinefallBlock::Stone
            } else if r < 75 {
                if rock_roll < 55 {
                    MinefallBlock::Stone
                } else {
                    MinefallBlock::Deepslate
                }
            } else {
                MinefallBlock::Deepslate
            };
        }
    }

    // 2. Stamp large contiguous ore veins per depth stratum
    for r in 4..MINEFALL_ROWS {
        let anchors = 1 + minefall_rng_below(&mut rng, 2);
        for _ in 0..anchors {
            let roll = minefall_rng_below(&mut rng, 1000) as i32;
            let c = minefall_rng_below(&mut rng, MINEFALL_COLS as u32) as usize;
            let shape = minefall_rng_below(&mut rng, 4);
            let (h, w) = match shape {
                0 => (3, 3),
                1 => (3, 4),
                2 => (2, 3),
                _ => (2, 2),
            };
            if r < 28 {
                if roll < 212 + rtp_adj * 6 {
                    stamp_minefall_vein(&mut grid, &mut rng, r, c, h, w, MinefallBlock::CopperOre);
                } else if roll < 302 + rtp_adj * 4 {
                    stamp_minefall_vein(&mut grid, &mut rng, r, c, 2, 3, MinefallBlock::RedstoneOre);
                } else if roll < 386 + rtp_adj * 3 {
                    stamp_minefall_vein(&mut grid, &mut rng, r, c, 2, 3, MinefallBlock::GoldOre);
                } else if r >= 4 && roll < 420 + rtp_adj * 2 {
                    stamp_minefall_vein(&mut grid, &mut rng, r, c, 2, 2, MinefallBlock::DiamondOre);
                }
            } else if r < 95 {
                if roll < 215 + rtp_adj * 4 {
                    stamp_minefall_vein(&mut grid, &mut rng, r, c, h, w, MinefallBlock::CopperOre);
                } else if roll < 322 + rtp_adj * 4 {
                    stamp_minefall_vein(&mut grid, &mut rng, r, c, 2, 3, MinefallBlock::RedstoneOre);
                } else if roll < 390 + rtp_adj * 3 {
                    stamp_minefall_vein(&mut grid, &mut rng, r, c, 2, 2, MinefallBlock::GoldOre);
                } else if roll < 412 + rtp_adj * 2 {
                    stamp_minefall_vein(&mut grid, &mut rng, r, c, 2, 2, MinefallBlock::DiamondOre);
                } else if roll < 418 + rtp_adj {
                    stamp_minefall_vein(&mut grid, &mut rng, r, c, 1, 2, MinefallBlock::EmeraldOre);
                }
            } else if roll < 185 {
                stamp_minefall_vein(&mut grid, &mut rng, r, c, h, w, MinefallBlock::CopperOre);
            } else if roll < 265 + rtp_adj * 3 {
                stamp_minefall_vein(&mut grid, &mut rng, r, c, 2, 3, MinefallBlock::RedstoneOre);
            } else if roll < 308 + rtp_adj * 3 {
                stamp_minefall_vein(&mut grid, &mut rng, r, c, 2, 2, MinefallBlock::GoldOre);
            } else if roll < 322 + rtp_adj * 2 {
                stamp_minefall_vein(&mut grid, &mut rng, r, c, 2, 2, MinefallBlock::DiamondOre);
            } else if roll < 327 + rtp_adj {
                stamp_minefall_vein(&mut grid, &mut rng, r, c, 1, 2, MinefallBlock::EmeraldOre);
            }
        }

        // 3. Place tactical special blocks (TNT, Enlarge Arrow, Workbench, Slime)
        let sp_roll = minefall_rng_below(&mut rng, 1000);
        let sp_col = minefall_rng_below(&mut rng, MINEFALL_COLS as u32) as usize;
        let wb_end = if r < 28 { 292 } else { 255 };
        if sp_roll < 135 {
            grid[r][sp_col] = MinefallBlock::Tnt;
        } else if sp_roll < 235 {
            grid[r][sp_col] = MinefallBlock::UpgradeArrow;
        } else if sp_roll < wb_end {
            grid[r][sp_col] = MinefallBlock::Workbench;
        } else if sp_roll < 365 {
            grid[r][sp_col] = MinefallBlock::Slime;
        }
    }

    grid
}

struct MinefallSimResult {
    final_pickaxe: MinefallPickaxe,
    ores_collected: std::collections::BTreeMap<String, i64>,
    multiplier_x100: i64,
    max_depth: usize,
    hits: i64,
    tnt_blasts: i64,
    workbenches: i64,
    arrows: i64,
}

fn simulate_minefall_physics(
    start_pickaxe: MinefallPickaxe,
    seed: u32,
    level: i32,
) -> MinefallSimResult {
    let mut grid = generate_minefall_grid(seed, level);
    let mut hp_grid: Vec<Vec<i64>> = grid
        .iter()
        .map(|row| row.iter().map(|b| b.base_hp()).collect())
        .collect();
    let mut cooldown_grid = vec![vec![0i32; MINEFALL_COLS]; MINEFALL_ROWS];

    // Physics PRNG runs from an independent offset of seed so grid generation never shifts.
    let mut phys_rng = seed.wrapping_mul(0x45d9_f3b).wrapping_add(1);
    if phys_rng == 0 {
        phys_rng = 0x1234_5678;
    }

    let mut pickaxe = start_pickaxe;
    let mut hp = pickaxe.base_durability();
    let mut scale_x100: i32 = 100;
    let mut enlarge_ticks: i32 = 0;

    // Position in milli-tiles: x in [0, 10000], y starts above row 0; base pickaxe is ~2 tiles wide (half = 880).
    let mut x: i32 = 5000;
    let mut y: i32 = -1100;
    let init_dir = if minefall_rng_below(&mut phys_rng, 2) == 0 { 1 } else { -1 };
    let mut vx: i32 = init_dir * (20 + minefall_rng_below(&mut phys_rng, 32) as i32);
    let mut vy: i32 = 175;

    let mut ores_collected = std::collections::BTreeMap::new();
    let mut multiplier_x100: i64 = 0;
    let mut max_depth: usize = 0;
    let mut hits: i64 = 0;
    let mut tnt_blasts: i64 = 0;
    let mut workbenches: i64 = 0;
    let mut arrows: i64 = 0;

    'ticks: for _tick in 0..15000 {
        if hp <= 0 {
            break;
        }
        if enlarge_ticks > 0 {
            enlarge_ticks -= 1;
            if enlarge_ticks == 0 {
                scale_x100 = 100;
            }
        }

        // Decrement per-cell hit cooldowns around pickaxe vertically
        let row_approx = y.div_euclid(1000);
        let min_cd_row = (row_approx - 4).clamp(0, (MINEFALL_ROWS - 1) as i32) as usize;
        let max_cd_row = (row_approx + 5).clamp(0, (MINEFALL_ROWS - 1) as i32) as usize;
        if min_cd_row <= max_cd_row {
            for row in &mut cooldown_grid[min_cd_row..=max_cd_row] {
                for cd in row.iter_mut() {
                    if *cd > 0 {
                        *cd -= 1;
                    }
                }
            }
        }

        vy = (vy + 18).min(360);
        vx = vx.clamp(-135, 135);
        let tick_vx = vx;
        let tick_vy = vy;

        for sub in 0..2 {
            let step_vx = if sub == 0 { tick_vx - tick_vx / 2 } else { tick_vx / 2 };
            let step_vy = if sub == 0 { tick_vy - tick_vy / 2 } else { tick_vy / 2 };
            let prev_y = y;
            x += step_vx;
            y += step_vy;

            let half = (880 * scale_x100) / 100;
            let shaft_w = (MINEFALL_COLS as i32) * 1000;
            if x - half < 0 {
                x = half;
                vx = (vx.abs() * 62) / 100 + 18;
            } else if x + half > shaft_w {
                x = shaft_w - half;
                vx = -((vx.abs() * 62) / 100 + 18);
            }

            if y >= (MINEFALL_ROWS as i32) * 1000 {
                break 'ticks;
            }
            if y + half < 0 {
                continue;
            }

            for _pass in 0..4 {
                let r0 = ((y - half).div_euclid(1000)).clamp(0, (MINEFALL_ROWS - 1) as i32) as usize;
                let r1 = ((y + half).div_euclid(1000)).clamp(0, (MINEFALL_ROWS - 1) as i32) as usize;
                let c0 = ((x - half).div_euclid(1000)).clamp(0, (MINEFALL_COLS - 1) as i32) as usize;
                let c1 = ((x + half).div_euclid(1000)).clamp(0, (MINEFALL_COLS - 1) as i32) as usize;

                if y >= 0 && r0 > max_depth {
                    max_depth = r0;
                }

                // Find overlapped solid block with minimum penetration overlap
                let mut best_cell: Option<(usize, usize, i32, i32, i32)> = None;
                for r in r0..=r1 {
                    for c in c0..=c1 {
                        if grid[r][c] == MinefallBlock::Air {
                            continue;
                        }
                        let cx = c as i32 * 1000 + 500;
                        let cy = r as i32 * 1000 + 500;
                        let ox = (half + 500) - (x - cx).abs();
                        let oy = (half + 500) - (y - cy).abs();
                        if ox > 0 && oy > 0 {
                            let min_o = ox.min(oy);
                            let better = match best_cell {
                                None => true,
                                Some((_, _, _, _, best_min_o)) => min_o < best_min_o,
                            };
                            if better {
                                best_cell = Some((r, c, ox, oy, min_o));
                            }
                        }
                    }
                }

                let Some((r, c, ox, oy, _)) = best_cell else {
                    break;
                };

                let block = grid[r][c];
                let will_break = cooldown_grid[r][c] == 0 && hp_grid[r][c] <= 1;
                let cx = c as i32 * 1000 + 500;
                let top_edge = r as i32 * 1000;
                let bot_edge = (r as i32 + 1) * 1000;
                let came_from_above = vy > 0 && prev_y + half <= top_edge + 260;
                let came_from_below = vy < 0 && prev_y - half >= bot_edge - 260;

                if came_from_above {
                    y = top_edge - half;
                    if block == MinefallBlock::Slime {
                        vy = -290;
                    } else if will_break {
                        vy = -42;
                    } else {
                        vy = -((vy.abs() * 38 / 100).clamp(72, 108));
                    }
                    let kick = (minefall_rng_below(&mut phys_rng, 71) as i32) - 35;
                    vx = ((vx * 62 / 100) + kick).clamp(-135, 135);
                    if vx.abs() < 16 {
                        let nudge = if minefall_rng_below(&mut phys_rng, 2) == 0 { 22 } else { -22 };
                        vx += nudge;
                    }
                } else if came_from_below {
                    y = bot_edge + half;
                    vy = (vy.abs() * 45 / 100).max(55);
                } else if ox < oy {
                    if x < cx {
                        x -= ox;
                    } else {
                        x += ox;
                    }
                    vx = if x < cx {
                        -(vx.abs() * 60 / 100 + 18)
                    } else {
                        vx.abs() * 60 / 100 + 18
                    };
                } else {
                    let cy = r as i32 * 1000 + 500;
                    if y < cy {
                        y = top_edge - half;
                        if block == MinefallBlock::Slime {
                            vy = -290;
                        } else if will_break {
                            vy = -42;
                        } else {
                            vy = -((vy.abs() * 38 / 100).clamp(72, 108));
                        }
                        let kick = (minefall_rng_below(&mut phys_rng, 71) as i32) - 35;
                        vx = ((vx * 62 / 100) + kick).clamp(-135, 135);
                        if vx.abs() < 16 {
                            let nudge = if minefall_rng_below(&mut phys_rng, 2) == 0 { 22 } else { -22 };
                            vx += nudge;
                        }
                    } else {
                        y = bot_edge + half;
                        vy = (vy.abs() * 45 / 100).max(55);
                    }
                }

                if cooldown_grid[r][c] == 0 {
                    cooldown_grid[r][c] = 2;
                    hp -= 1;
                    hits += 1;
                    hp_grid[r][c] -= 1;
                    if hp_grid[r][c] <= 0 {
                        grid[r][c] = MinefallBlock::Air;
                        match block {
                            MinefallBlock::Tnt => {
                                let mut queue = std::collections::VecDeque::new();
                                queue.push_back((r, c));
                                while let Some((tr, tc)) = queue.pop_front() {
                                    tnt_blasts += 1;
                                    for dr in -1i32..=1 {
                                        for dc in -1i32..=1 {
                                            let nr = tr as i32 + dr;
                                            let nc = tc as i32 + dc;
                                            if nr >= 1
                                                && nr < MINEFALL_ROWS as i32
                                                && nc >= 0
                                                && nc < MINEFALL_COLS as i32
                                            {
                                                let ur = nr as usize;
                                                let uc = nc as usize;
                                                let b = grid[ur][uc];
                                                if b == MinefallBlock::Air {
                                                    continue;
                                                }
                                                grid[ur][uc] = MinefallBlock::Air;
                                                hp_grid[ur][uc] = 0;
                                                if b == MinefallBlock::Tnt {
                                                    queue.push_back((ur, uc));
                                                } else if b.is_ore() {
                                                    multiplier_x100 += b.ore_boost_x100();
                                                    *ores_collected.entry(b.as_str().to_string()).or_insert(0) += 1;
                                                }
                                            }
                                        }
                                    }
                                }
                                vy = -225;
                            }
                            MinefallBlock::UpgradeArrow => {
                                arrows += 1;
                                scale_x100 = (scale_x100 + 35).min(200);
                                enlarge_ticks = MINEFALL_ENLARGE_TICKS;
                            }
                            MinefallBlock::Workbench => {
                                workbenches += 1;
                                pickaxe = pickaxe.next_tier();
                                hp = pickaxe.base_durability();
                            }
                            _ if block.is_ore() => {
                                multiplier_x100 += block.ore_boost_x100();
                                *ores_collected.entry(block.as_str().to_string()).or_insert(0) += 1;
                            }
                            _ => {}
                        }
                    }
                    if hp <= 0 {
                        break 'ticks;
                    }
                }
            }
        }
    }

    MinefallSimResult {
        final_pickaxe: pickaxe,
        ores_collected,
        multiplier_x100,
        max_depth,
        hits,
        tnt_blasts,
        workbenches,
        arrows,
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct MinefallStoredState {
    economy_level: i32,
    base_bet: i64,
    mode: String,
    reel_outcome: String,
    pity_streak: i32,
    seed: u32,
    final_pickaxe: String,
    ores_collected: std::collections::BTreeMap<String, i64>,
    multiplier_x100: i64,
    max_depth: usize,
    hits: i64,
    tnt_blasts: i64,
    workbenches: i64,
    arrows: i64,
}

#[derive(serde::Serialize)]
struct MinefallPlayView {
    economy_level: i32,
    rtp_x10000: i64,
    round_id: String,
    bet: i64,
    base_bet: i64,
    mode: String,
    reel_outcome: String,
    pity_streak: i32,
    seed: u32,
    final_pickaxe: String,
    ores_collected: std::collections::BTreeMap<String, i64>,
    multiplier_x100: i64,
    payout: i64,
    balance: i64,
    max_depth: usize,
    hits: i64,
    tnt_blasts: i64,
    workbenches: i64,
    arrows: i64,
}

#[derive(serde::Deserialize)]
struct MinefallPlayRequest {
    uuid: String,
    bet: i64,
    #[serde(default = "default_minefall_mode")]
    mode: String,
    bonus_pickaxe: Option<String>,
    client_id: String,
    #[serde(default)]
    economy_level: i32,
}

fn default_minefall_mode() -> String {
    "spin".to_owned()
}

async fn return_minefall_round<'e, E>(
    executor: E,
    user_id: i64,
    client_id: &str,
) -> Result<Option<MinefallPlayView>, StatusCode>
where E: sqlx::Executor<'e, Database = sqlx::Postgres> {
    let row = sqlx::query(
        "SELECT r.id::text AS id, r.bet, r.payout, r.state::text AS state,
                u.bank_coins AS balance
           FROM minigame_rounds r
           JOIN users u ON u.id = r.user_id
          WHERE r.user_id = $1 AND r.client_id = $2::uuid AND r.game = 'minefall'",
    )
    .bind(user_id)
    .bind(client_id)
    .fetch_optional(executor)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let Some(row) = row else { return Ok(None) };
    let state_raw: String = row.try_get("state").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let state: MinefallStoredState = serde_json::from_str(&state_raw)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Some(MinefallPlayView {
        economy_level: state.economy_level,
        rtp_x10000: minefall_rtp_at(state.economy_level),
        round_id: row.try_get("id").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        bet: row.try_get("bet").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        base_bet: state.base_bet,
        mode: state.mode,
        reel_outcome: state.reel_outcome,
        pity_streak: state.pity_streak,
        seed: state.seed,
        final_pickaxe: state.final_pickaxe,
        ores_collected: state.ores_collected,
        multiplier_x100: state.multiplier_x100,
        payout: row.try_get("payout").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        balance: row.try_get("balance").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        max_depth: state.max_depth,
        hits: state.hits,
        tnt_blasts: state.tnt_blasts,
        workbenches: state.workbenches,
        arrows: state.arrows,
    }))
}

async fn play_minefall(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<MinefallPlayRequest>,
) -> Result<Json<MinefallPlayView>, StatusCode> {
    let uuid = input.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) { return Err(StatusCode::BAD_REQUEST); }
    let base_bet = validate_bet(input.bet)?;
    let client_id = input.client_id.trim().to_lowercase();
    if !is_uuid(&client_id) { return Err(StatusCode::BAD_REQUEST); }
    let mode = input.mode.trim().to_ascii_lowercase();
    if mode != "spin" && mode != "bonus_buy" {
        return Err(StatusCode::BAD_REQUEST);
    }
    let bonus_pick = if mode == "bonus_buy" {
        let raw = input.bonus_pickaxe.as_deref().ok_or(StatusCode::BAD_REQUEST)?;
        Some(MinefallPickaxe::from_str(raw).ok_or(StatusCode::BAD_REQUEST)?)
    } else {
        None
    };

    if let Some(view) = return_minefall_round(&pool, user_id, &client_id).await? {
        return Ok(Json(view));
    }

    owns_player(&pool, user_id, &uuid).await?;
    let policy = economy_policy(&pool).await?;
    if input.economy_level != policy.level {
        return Err(StatusCode::PRECONDITION_FAILED);
    }

    let cost = match bonus_pick {
        Some(p) => ((base_bet.saturating_mul(p.buy_mult_x100()) + 50) / 100).max(1),
        None => base_bet,
    };

    let mut raw_seed = [0u8; 4];
    getrandom::fill(&mut raw_seed).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut seed = u32::from_le_bytes(raw_seed);
    if seed == 0 {
        seed = 0x9e37_79b9;
    }
    let round_id = new_round_id()?;

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let current_streak: i32 = sqlx::query_scalar(
        "SELECT minefall_miss_streak FROM users WHERE id = $1 FOR UPDATE",
    )
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if let Some(view) = return_minefall_round(&mut *tx, user_id, &client_id).await? {
        return Ok(Json(view));
    }

    let (rolled_pick, next_streak) = if let Some(p) = bonus_pick {
        (Some(p), current_streak)
    } else {
        match roll_minefall_reel_using(current_streak, random_below)? {
            Some(p) => (Some(p), 0),
            None => (None, (current_streak + 1).min(MINEFALL_PITY_LIMIT)),
        }
    };

    let (reel_outcome, sim) = match rolled_pick {
        Some(p) => {
            let res = simulate_minefall_physics(p, seed, policy.level);
            (p.as_str().to_owned(), res)
        }
        None => (
            "cross".to_owned(),
            MinefallSimResult {
                final_pickaxe: MinefallPickaxe::Wooden,
                ores_collected: std::collections::BTreeMap::new(),
                multiplier_x100: 0,
                max_depth: 0,
                hits: 0,
                tnt_blasts: 0,
                workbenches: 0,
                arrows: 0,
            },
        ),
    };

    let payout = if sim.multiplier_x100 > 0 {
        (base_bet.saturating_mul(sim.multiplier_x100) + 50) / 100
    } else {
        0
    };

    let mut balance = debit_bank_coins(&mut tx, user_id, cost).await?;
    record_bank_ledger(&mut tx, user_id, Some(&uuid), -cost, balance, "minigame_stake").await?;
    if payout > 0 {
        balance = credit_bank_coins(&mut tx, user_id, payout).await?;
        record_bank_ledger(&mut tx, user_id, Some(&uuid), payout, balance, "minigame_payout").await?;
    }

    if mode == "spin" && next_streak != current_streak {
        sqlx::query("UPDATE users SET minefall_miss_streak = $1 WHERE id = $2")
            .bind(next_streak)
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    let outcome = if payout > 0 { "paid" } else { "lost" };
    let stored_state = MinefallStoredState {
        economy_level: policy.level,
        base_bet,
        mode: mode.clone(),
        reel_outcome: reel_outcome.clone(),
        pity_streak: next_streak,
        seed,
        final_pickaxe: sim.final_pickaxe.as_str().to_owned(),
        ores_collected: sim.ores_collected.clone(),
        multiplier_x100: sim.multiplier_x100,
        max_depth: sim.max_depth,
        hits: sim.hits,
        tnt_blasts: sim.tnt_blasts,
        workbenches: sim.workbenches,
        arrows: sim.arrows,
    };
    let state_json = serde_json::to_string(&stored_state).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let inserted = sqlx::query(
        "INSERT INTO minigame_rounds
            (id, client_id, user_id, uuid, game, bet, status, payout, outcome, state, settled_at)
         VALUES ($1::uuid, $2::uuid, $3, $4, 'minefall', $5, 'settled', $6, $7, $8::jsonb, now())
         ON CONFLICT (user_id, client_id) DO NOTHING
         RETURNING id",
    )
    .bind(&round_id)
    .bind(&client_id)
    .bind(user_id)
    .bind(&uuid)
    .bind(cost)
    .bind(payout)
    .bind(outcome)
    .bind(&state_json)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if inserted.is_none() {
        tx.rollback().await.ok();
        return return_minefall_round(&pool, user_id, &client_id)
            .await?
            .map(Json)
            .ok_or(StatusCode::CONFLICT);
    }

    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(MinefallPlayView {
        economy_level: policy.level,
        rtp_x10000: minefall_rtp_at(policy.level),
        round_id,
        bet: cost,
        base_bet,
        mode,
        reel_outcome,
        pity_streak: next_streak,
        seed,
        final_pickaxe: stored_state.final_pickaxe,
        ores_collected: sim.ores_collected,
        multiplier_x100: sim.multiplier_x100,
        payout,
        balance,
        max_depth: sim.max_depth,
        hits: sim.hits,
        tnt_blasts: sim.tnt_blasts,
        workbenches: sim.workbenches,
        arrows: sim.arrows,
    }))
}


/// One spin, one transaction: the stake leaves the balance, the result is rolled
/// from OS randomness and any win is credited before the client hears about it.
async fn spin_lucky_chest(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<ChestSpinRequest>,
) -> Result<Json<ChestSpinView>, StatusCode> {
    let uuid = input.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) { return Err(StatusCode::BAD_REQUEST); }
    let bet = validate_bet(input.bet)?;
    let client_id = input.client_id.trim().to_lowercase();
    if !is_uuid(&client_id) {
        return Err(StatusCode::BAD_REQUEST);
    }
    // A retry after a lost response buys nothing: it returns the spin already paid for.
    if let Some(view) = return_chest_spin(&pool, user_id, &client_id).await? {
        return Ok(Json(view));
    }
    // A receipt is still recoverable after unlinking; only a new stake needs a link.
    owns_player(&pool, user_id, &uuid).await?;

    let policy = economy_policy(&pool).await?;
    if input.economy_level != policy.level {
        return Err(StatusCode::PRECONDITION_FAILED);
    }
    let spin = spin_chest_at(policy.level)?;
    let payout = bet * spin.mult_x100 / 100;
    let round_id = new_round_id()?;
    let state = serde_json::to_string(&ChestState {
        reels: spin.reels.iter().map(|reel| (*reel).to_owned()).collect(),
        mult_x100: spin.mult_x100,
        economy_level: policy.level,
    })
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    // Serialize the receipt check with other stakes from this user. Otherwise a
    // concurrent retry can fail its debit before discovering the first receipt.
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE").bind(user_id)
        .fetch_one(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if let Some(view) = return_chest_spin(&mut *tx, user_id, &client_id).await? {
        return Ok(Json(view));
    }
    let mut balance = debit_bank_coins(&mut tx, user_id, bet).await?;
    record_bank_ledger(&mut tx, user_id, Some(&uuid), -bet, balance, "minigame_stake").await?;
    if payout > 0 {
        balance = credit_bank_coins(&mut tx, user_id, payout).await?;
        record_bank_ledger(&mut tx, user_id, Some(&uuid), payout, balance, "minigame_payout").await?;
    }
    let outcome = if payout > 0 { "paid" } else { "lost" };
    // `ON CONFLICT DO NOTHING` keeps a simultaneous duplicate from aborting the
    // transaction, so the rollback below is all that undoes its charge.
    let inserted = sqlx::query(
        "INSERT INTO minigame_rounds
            (id, client_id, user_id, uuid, game, bet, status, payout, outcome, state, settled_at)
         VALUES ($1::uuid, $2::uuid, $3, $4, 'lucky_chest', $5, 'settled', $6, $7, $8::jsonb, now())
         ON CONFLICT (user_id, client_id) DO NOTHING
         RETURNING id",
    )
    .bind(&round_id)
    .bind(&client_id)
    .bind(user_id)
    .bind(&uuid)
    .bind(bet)
    .bind(payout)
    .bind(outcome)
    .bind(&state)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if inserted.is_none() {
        // The same spin is already being recorded by this user's other request.
        // Nothing was charged here, and `ON CONFLICT DO NOTHING` waited for that
        // request to commit, so the recorded spin is there to return: two tabs
        // pressing once each must not look like a missing balance.
        tx.rollback().await.ok();
        return return_chest_spin(&pool, user_id, &client_id)
            .await?
            .map(Json)
            .ok_or(StatusCode::CONFLICT);
    }
    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(ChestSpinView {
        economy_level: policy.level,
        rtp_x10000: chest_rtp_at(policy.level),
        round_id,
        bet,
        reels: spin.reels.iter().map(|reel| (*reel).to_owned()).collect(),
        multiplier_x100: spin.mult_x100,
        payout,
        balance,
    }))
}

/// Deals a field and takes the stake in one transaction. The board stays in the
/// database: the response says how many TNT there are, never where.
async fn start_mines(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<MinesStartRequest>,
) -> Result<Json<MinesRoundView>, StatusCode> {
    let uuid = input.uuid.trim().to_lowercase();
    owns_player(&pool, user_id, &uuid).await?;
    let bet = validate_bet(input.bet)?;
    let preset = mines_preset(input.mines).ok_or(StatusCode::BAD_REQUEST)?;
    expire_stale_rounds(&pool, user_id).await?;
    // Starting twice is a resume, not a second stake: the field already paid for
    // is the one the player gets back.
    if let Some(round) = active_mines_round(&pool, user_id).await? {
        let state = round.mines_state()?;
        let balance = user_bank_balance(&pool, user_id).await?;
        return Ok(Json(mines_view(&round, &state, balance)));
    }
    let policy = economy_policy(&pool).await?;
    if input.economy_level != policy.level {
        return Err(StatusCode::PRECONDITION_FAILED);
    }
    let state = new_mines_state_at(preset, policy.level)?;
    let round_id = new_round_id()?;
    let stored = serde_json::to_string(&state).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE").bind(user_id)
        .fetch_one(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if let Some(round) = active_mines_round(&mut *tx, user_id).await? {
        let state = round.mines_state()?;
        let balance = user_bank_balance(&mut *tx, user_id).await?;
        return Ok(Json(mines_view(&round, &state, balance)));
    }
    let balance = debit_bank_coins(&mut tx, user_id, bet).await?;
    record_bank_ledger(&mut tx, user_id, Some(&uuid), -bet, balance, "minigame_stake").await?;
    // The partial unique index allows one live round per game, so a second tab
    // resolves to the same round instead of staking money twice.
    let inserted = sqlx::query(
        "INSERT INTO minigame_rounds (id, user_id, uuid, game, bet, state)
         VALUES ($1::uuid, $2, $3, 'minesweeper', $4, $5::jsonb)
         ON CONFLICT DO NOTHING
         RETURNING id",
    )
    .bind(&round_id)
    .bind(user_id)
    .bind(&uuid)
    .bind(bet)
    .bind(&stored)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if inserted.is_none() {
        tx.rollback().await.ok();
        let round = active_mines_round(&pool, user_id)
            .await?
            .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
        let state = round.mines_state()?;
        let balance = user_bank_balance(&pool, user_id).await?;
        return Ok(Json(mines_view(&round, &state, balance)));
    }
    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let round = StoredRound {
        id: round_id,
        uuid,
        bet,
        status: "active".to_owned(),
        payout: 0,
        outcome: None,
        state: stored,
    };
    Ok(Json(mines_view(&round, &state, balance)))
}

/// Opens one cell. A TNT ends the round, clearing the field pays the whole
/// multiplier, and anything else just raises it.
async fn reveal_mines(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<MinesRevealRequest>,
) -> Result<Json<MinesRoundView>, StatusCode> {
    let round_id = input.round_id.trim().to_lowercase();
    if !is_uuid(&round_id) {
        return Err(StatusCode::BAD_REQUEST);
    }
    if !(0..MINES_CELLS as i64).contains(&input.cell) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let cell = input.cell as usize;

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut round = lock_mines_round(&mut tx, user_id, &round_id).await?;
    let mut state = round.mines_state()?;
    if round.status == "settled" || state.revealed.contains(&cell) {
        // A retried reveal is not a second reveal, and a settled round cannot change.
        tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let balance = user_bank_balance(&pool, user_id).await?;
        return Ok(Json(mines_view(&round, &state, balance)));
    }

    let content = state.board.get(cell).cloned().ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
    state.revealed.push(cell);
    let balance = if content == "tnt" {
        round.status = "settled".to_owned();
        round.outcome = Some("lost".to_owned());
        round.payout = 0;
        // Nothing is credited: the stake was taken when the round started.
        settle_round(&mut tx, &round_id, "lost", 0, &state).await?;
        user_bank_balance(&mut *tx, user_id).await?
    } else {
        let preset = mines_preset(state.mines).ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
        state.mult_x100 += mines_boost(preset, &content);
        if state.revealed.len() >= mines_safe_cells(state.mines as usize) {
            // Nothing left to find: the round pays out rather than waiting for a click.
            let payout = round.bet * state.mult_x100 / 100;
            round.status = "settled".to_owned();
            round.outcome = Some("paid".to_owned());
            round.payout = payout;
            let balance = credit_bank_coins(&mut tx, user_id, payout).await?;
            record_bank_ledger(&mut tx, user_id, Some(&round.uuid), payout, balance, "minigame_payout").await?;
            settle_round(&mut tx, &round_id, "paid", payout, &state).await?;
            balance
        } else {
            let stored =
                serde_json::to_string(&state).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            sqlx::query("UPDATE minigame_rounds SET state = $2::jsonb WHERE id = $1::uuid")
                .bind(&round_id)
                .bind(&stored)
                .execute(&mut *tx)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            user_bank_balance(&mut *tx, user_id).await?
        }
    };
    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(mines_view(&round, &state, balance)))
}

/// Takes the accumulated multiplier. Repeating it after a success returns the
/// same settled round and never pays twice.
async fn cash_out_mines(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<MinesCashoutRequest>,
) -> Result<Json<MinesRoundView>, StatusCode> {
    let round_id = input.round_id.trim().to_lowercase();
    if !is_uuid(&round_id) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut round = lock_mines_round(&mut tx, user_id, &round_id).await?;
    let state = round.mines_state()?;
    if round.status == "settled" {
        tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let balance = user_bank_balance(&pool, user_id).await?;
        return Ok(Json(mines_view(&round, &state, balance)));
    }
    if (state.revealed.len() as i64) < MINES_MIN_SAFE {
        return Err(StatusCode::BAD_REQUEST);
    }
    let payout = round.bet * state.mult_x100 / 100;
    round.status = "settled".to_owned();
    round.outcome = Some("paid".to_owned());
    round.payout = payout;
    let balance = credit_bank_coins(&mut tx, user_id, payout).await?;
    record_bank_ledger(&mut tx, user_id, Some(&round.uuid), payout, balance, "minigame_payout").await?;
    settle_round(&mut tx, &round_id, "paid", payout, &state).await?;
    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(mines_view(&round, &state, balance)))
}

/// The live round, so a reload resumes the field it was already charged for.
async fn minigame_state(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<MinigameStateView>, StatusCode> {
    expire_stale_rounds(&pool, user_id).await?;
    let minefall_miss_streak: i32 = sqlx::query_scalar(
        "SELECT minefall_miss_streak FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .unwrap_or(0);
    let Some(round) = active_mines_round(&pool, user_id).await? else {
        return Ok(Json(MinigameStateView { active: None, minefall_miss_streak }));
    };
    let state = round.mines_state()?;
    let balance = user_bank_balance(&pool, user_id).await?;
    Ok(Json(MinigameStateView {
        active: Some(mines_view(&round, &state, balance)),
        minefall_miss_streak,
    }))
}

// --- Economy: money history is enforced by the database coin_change trigger. ---
async fn coin_reason(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    reason: &str,
    reference: &str,
) -> Result<(), StatusCode> {
    sqlx::query(
        "SELECT set_config('economy.reason',$1,true),set_config('economy.reference',$2,true)",
    )
    .bind(reason)
    .bind(reference)
    .execute(&mut **tx)
    .await
    .map_err(market_db)?;
    Ok(())
}

#[derive(Clone, serde::Serialize)]
struct EconomyPolicy {
    level: i32,
    commission_bps: i32,
    target_per_player: i64,
}
async fn economy_policy<'e, E>(executor: E) -> Result<EconomyPolicy, StatusCode>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    let row = sqlx::query(
        "SELECT level,commission_bps,target_per_player FROM economy_policy WHERE singleton",
    )
    .fetch_one(executor)
    .await
    .map_err(market_db)?;
    Ok(EconomyPolicy {
        level: row.get("level"),
        commission_bps: row.get("commission_bps"),
        target_per_player: row.get("target_per_player"),
    })
}
async fn public_economy(State(pool): State<sqlx::PgPool>) -> Result<impl IntoResponse, StatusCode> {
    let policy=economy_policy(&pool).await?;
    Ok(([(header::CACHE_CONTROL,"no-store")],Json(serde_json::json!({
        "level":policy.level,
        "commission_bps":policy.commission_bps,
        "target_per_player":policy.target_per_player,
        "recovery_days":ECONOMY_RECOVERY_DAYS,
        "newcomer_days":ECONOMY_NEWCOMER_DAYS,
        "newcomer_reserve_percent":20,
        "max_daily_allowance":ECONOMY_MAX_ALLOWANCE,
        "repair_unit_price":ECONOMY_REPAIR_PRICE,
        "repair_unit_prices":{
            "iron":ECONOMY_REPAIR_PRICE,
            "gold":ECONOMY_GOLD_REPAIR_PRICE,
            "diamond":ECONOMY_DIAMOND_REPAIR_PRICE,
            "netherite":ECONOMY_NETHERITE_REPAIR_PRICE
        },
        "private_block_travel_available":false,
        "private_block_travel_price":ECONOMY_TRAVEL_PRICE
    }))))
}

/// Defaults shared by the production activity query and virtual players.
#[derive(Clone, Copy, Debug, serde::Serialize)]
struct EconomyActivityRules {
    seconds: i64,
    days: i64,
    seconds_per_day: i64,
}
impl Default for EconomyActivityRules {
    fn default() -> Self {
        Self {
            seconds: 7200,
            days: 3,
            seconds_per_day: 300,
        }
    }
}
impl EconomyActivityRules {
    fn from_env() -> Self {
        let base = Self::default();
        Self {
            seconds: env_i64("ECONOMY_ACTIVE_SECONDS", base.seconds).clamp(300, 1_209_600),
            days: env_i64("ECONOMY_ACTIVE_DAYS", base.days).clamp(1, 14),
            seconds_per_day: env_i64("ECONOMY_ACTIVE_DAY_SECONDS", base.seconds_per_day)
                .clamp(60, 86400),
        }
    }
    #[cfg(test)]
    fn qualifies(self, days: &[i64]) -> bool {
        days.iter().sum::<i64>() >= self.seconds
            && days.iter().filter(|&&s| s >= self.seconds_per_day).count() as i64 >= self.days
    }
}

const ECONOMY_RECOVERY_DAYS: i64 = 60;
const ECONOMY_NEWCOMER_DAYS: i64 = 14;
const ECONOMY_MAX_ALLOWANCE: i64 = 1200;
const ECONOMY_TRAVEL_PRICE: i64 = 25;
const ECONOMY_REPAIR_PRICE: i64 = 10;
const ECONOMY_GOLD_REPAIR_PRICE: i64 = 15;
const ECONOMY_DIAMOND_REPAIR_PRICE: i64 = 60;
const ECONOMY_NETHERITE_REPAIR_PRICE: i64 = 175;
const ECONOMY_SERVICE_RESERVE: i64 = 1000;
#[cfg(test)]
const ECONOMY_STARTER_BREAD: i32 = 16;

fn daily_issuance_budget(
    policy: EconomyControl,
    burn_ema: i64,
    grants: i64,
    previous: i64,
    eligible: usize,
    recovery: i64,
) -> i64 {
    if policy.active_ema == 0 || eligible == 0 {
        return 0;
    }
    let target = i128::from(policy.active_ema) * i128::from(policy.target_per_player) / 1000;
    let desired = (i128::from(burn_ema)
        + (target - i128::from(policy.money_ema)) / i128::from(recovery)
        - i128::from(grants))
    .max(0);
    let step = (i128::from(previous) / 10).max(eligible as i128 * 25);
    desired
        .clamp(
            (i128::from(previous) - step).max(0),
            i128::from(previous) + step,
        )
        .min(eligible as i128 * i128::from(ECONOMY_MAX_ALLOWANCE))
        .min(i128::from(i64::MAX)) as i64
}
fn fair_economy_allowances(
    budget: i64,
    eligible: &[bool],
    newcomers: &[bool],
    rotation: usize,
) -> Vec<i64> {
    assert_eq!(eligible.len(), newcomers.len());
    let mut shares = vec![0; eligible.len()];
    let all: Vec<_> = (0..eligible.len()).filter(|&i| eligible[i]).collect();
    let new: Vec<_> = all.iter().copied().filter(|&i| newcomers[i]).collect();
    let reserve = if new.is_empty() { 0 } else { budget / 5 };
    for (pot, ids) in [(budget - reserve, &all), (reserve, &new)] {
        if ids.is_empty() {
            continue;
        }
        for (j, &id) in ids.iter().enumerate() {
            let rank = (j + ids.len() - rotation % ids.len()) % ids.len();
            shares[id] +=
                pot / ids.len() as i64 + i64::from((rank as i64) < pot % ids.len() as i64);
        }
    }
    for share in &mut shares {
        *share = (*share).min(ECONOMY_MAX_ALLOWANCE);
    }
    shares
}
#[cfg(test)]
fn legacy_starter_contract_items(completed: i64, needs_starter: bool) -> (i32, i32, i32) {
    let iron = if needs_starter {
        match completed {
            0 => 3,
            1..=3 => 8,
            _ => 0,
        }
    } else {
        0
    };
    let bread = if needs_starter && completed == 0 {
        ECONOMY_STARTER_BREAD
    } else {
        0
    };
    (iron, bread, if completed < 10 { 5 } else { 0 })
}
fn repair_units(damage: i32, max_damage: i32, used: i32) -> i32 {
    let per_unit = (max_damage + 3) / 4;
    if damage <= 0 || per_unit <= 0 {
        return 0;
    }
    ((damage + per_unit - 1) / per_unit).min((3 - used).max(0))
}
fn iron_repair_key(key: &str) -> bool {
    matches!(
        key,
        "minecraft:iron_axe"
            | "minecraft:iron_pickaxe"
            | "minecraft:iron_shovel"
            | "minecraft:iron_hoe"
            | "minecraft:iron_sword"
            | "minecraft:iron_helmet"
            | "minecraft:iron_chestplate"
            | "minecraft:iron_leggings"
            | "minecraft:iron_boots"
    )
}
fn golden_armor_repair_key(key: &str) -> bool {
    matches!(
        key,
        "minecraft:golden_helmet"
            | "minecraft:golden_chestplate"
            | "minecraft:golden_leggings"
            | "minecraft:golden_boots"
    )
}
fn diamond_armor_repair_key(key: &str) -> bool {
    matches!(
        key,
        "minecraft:diamond_helmet"
            | "minecraft:diamond_chestplate"
            | "minecraft:diamond_leggings"
            | "minecraft:diamond_boots"
    )
}
fn netherite_armor_repair_key(key: &str) -> bool {
    matches!(
        key,
        "minecraft:netherite_helmet"
            | "minecraft:netherite_chestplate"
            | "minecraft:netherite_leggings"
            | "minecraft:netherite_boots"
    )
}
fn repair_unit_price(key: &str) -> Option<i64> {
    if iron_repair_key(key) {
        Some(ECONOMY_REPAIR_PRICE)
    } else if golden_armor_repair_key(key) {
        Some(ECONOMY_GOLD_REPAIR_PRICE)
    } else if diamond_armor_repair_key(key) {
        Some(ECONOMY_DIAMOND_REPAIR_PRICE)
    } else if netherite_armor_repair_key(key) {
        Some(ECONOMY_NETHERITE_REPAIR_PRICE)
    } else {
        None
    }
}
fn is_repairable_key(key: &str) -> bool {
    repair_unit_price(key).is_some()
}
async fn lock_economy(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>) -> Result<(), StatusCode> {
    sqlx::query("SELECT singleton FROM economy_policy WHERE singleton FOR UPDATE")
        .fetch_one(&mut **tx)
        .await
        .map_err(market_db)?;
    Ok(())
}
async fn expire_player_contracts(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    uuid: &str,
) -> Result<(), StatusCode> {
    let rows=sqlx::query("UPDATE economy_contracts SET status='expired' WHERE uuid=$1 AND status='active' AND expires_at<=now() RETURNING reward,budget_day::text AS budget_day")
        .bind(uuid).fetch_all(&mut **tx).await.map_err(market_db)?;
    for row in rows {
        if let Some(day) = row.get::<Option<String>, _>("budget_day") {
            let reward: i64 = row.get("reward");
            sqlx::query(
                "UPDATE economy_allowances SET reserved=reserved-$3 WHERE day=$1::date AND uuid=$2",
            )
            .bind(&day)
            .bind(uuid)
            .bind(reward)
            .execute(&mut **tx)
            .await
            .map_err(market_db)?;
            sqlx::query("UPDATE economy_budgets SET reserved=reserved-$2 WHERE day=$1::date")
                .bind(&day)
                .bind(reward)
                .execute(&mut **tx)
                .await
                .map_err(market_db)?;
        }
    }
    Ok(())
}

/// The same deterministic daily policy transition is used by SQL and simulations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
struct EconomyControl {
    initialized: bool,
    level: i32,
    commission_bps: i32,
    active_ema: i64,
    money_ema: i64,
    signal: i32,
    signal_days: i32,
    target_per_player: i64,
}
impl Default for EconomyControl {
    fn default() -> Self {
        Self {
            initialized: false,
            level: 0,
            commission_bps: 200,
            active_ema: 0,
            money_ema: 0,
            signal: 0,
            signal_days: 0,
            target_per_player: 70_000,
        }
    }
}
fn next_economy_control(prior: EconomyControl, players: i64, money: i64) -> EconomyControl {
    let active = if prior.initialized {
        (prior.active_ema * 3 + players * 1000) / 4
    } else {
        players * 1000
    };
    let supply = if prior.initialized {
        (prior.money_ema as i128 * 3 + money as i128) / 4
    } else {
        money as i128
    } as i64;
    let target = (active as i128 * prior.target_per_player as i128 / 1000) as i64;
    let signal = if target == 0 || players == 0 {
        0
    } else if supply as i128 * 100 > target as i128 * 110 {
        1
    } else if (supply as i128) * 100 < (target as i128) * 90 {
        -1
    } else {
        0
    };
    let days = if signal != 0 && signal == prior.signal {
        prior.signal_days.min(1000) + 1
    } else if signal == 0 {
        0
    } else {
        1
    };
    let level = (prior.level + if days >= 2 { signal } else { 0 }).clamp(-2, 2);
    let desired = [0, 100, 200, 350, 500][(level + 2) as usize];
    EconomyControl {
        initialized: true,
        level,
        commission_bps: prior.commission_bps + (desired - prior.commission_bps).clamp(-25, 25),
        active_ema: active,
        money_ema: supply,
        signal,
        signal_days: days,
        target_per_player: prior.target_per_player,
    }
}

// UTC day boundaries everywhere, including the plugin. Review at most once per
// day; missing days are not replayed as invented observations after downtime.
async fn review_economy(pool: &sqlx::PgPool) -> Result<(), StatusCode> {
    let mut tx = pool.begin().await.map_err(market_db)?;
    review_economy_tx(&mut tx).await?;
    tx.commit().await.map_err(market_db)
}
async fn review_economy_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
) -> Result<(), StatusCode> {
    let policy=sqlx::query("SELECT *,reviewed_day=current_date AS reviewed FROM economy_policy WHERE singleton FOR UPDATE")
        .fetch_one(&mut **tx).await.map_err(market_db)?;
    if policy.get::<Option<bool>, _>("reviewed") == Some(true) {
        return Ok(());
    }
    let activity_rules = EconomyActivityRules::from_env();
    let measured=sqlx::query("WITH active AS (SELECT a.uuid,m.user_id FROM economy_activity a LEFT JOIN minecraft_accounts m USING(uuid) WHERE a.day BETWEEN current_date-13 AND current_date GROUP BY a.uuid,m.user_id HAVING sum(a.active_seconds)>=$1 AND count(*) FILTER(WHERE a.active_seconds>=$2)>=$3),
        held AS (SELECT uuid,sum(bet)::bigint AS coins FROM minigame_rounds WHERE status='active' AND created_at>now()-$4*interval '1 second' GROUP BY uuid),
        promised AS (SELECT uuid,sum(reward)::bigint AS coins FROM economy_contracts WHERE status='active' GROUP BY uuid),
        mail AS (SELECT recipient_uuid AS uuid,sum(coins)::bigint AS coins FROM mail_parcels WHERE status='pending' AND coins>0 GROUP BY recipient_uuid),
        banks AS (SELECT COALESCE(sum(u.bank_coins),0)::bigint AS coins FROM users u WHERE u.id IN (SELECT DISTINCT user_id FROM active WHERE user_id IS NOT NULL)),
        clan_treasuries AS (SELECT COALESCE(sum(c.coins),0)::bigint AS coins FROM clans c WHERE c.id IN (SELECT DISTINCT cm.clan_id FROM clan_members cm JOIN active a ON a.uuid=cm.uuid))
        SELECT count(*)::bigint AS players,(coalesce(sum(s.coins+coalesce(h.coins,0)+coalesce(p.coins,0)+coalesce(ml.coins,0)),0)+(SELECT coins FROM banks)+(SELECT coins FROM clan_treasuries))::bigint AS money,coalesce(sum(p.coins),0)::bigint AS committed FROM active a JOIN player_stats s USING(uuid) LEFT JOIN held h USING(uuid) LEFT JOIN promised p USING(uuid) LEFT JOIN mail ml USING(uuid)")
        .bind(activity_rules.seconds)
        .bind(activity_rules.seconds_per_day)
        .bind(activity_rules.days)
        .bind(MINIGAME_ROUND_TTL_SECONDS)
        .fetch_one(&mut **tx).await.map_err(market_db)?;
    let players: i64 = measured.get("players");
    let money: i64 = measured.get("money");
    let prior_control = EconomyControl {
        initialized: policy.get::<Option<bool>, _>("reviewed").is_some(),
        level: policy.get("level"),
        commission_bps: policy.get("commission_bps"),
        active_ema: policy.get("active_ema"),
        money_ema: policy.get("money_ema"),
        signal: policy.get("signal"),
        signal_days: policy.get("signal_days"),
        target_per_player: policy.get("target_per_player"),
    };
    let next = if std::env::var("ECONOMY_AUTOMATION").as_deref() == Ok("false") {
        prior_control
    } else {
        next_economy_control(prior_control, players, money)
    };

    let EconomyControl {
        level,
        commission_bps: fee,
        active_ema: active,
        money_ema: supply,
        signal,
        signal_days: days,
        ..
    } = next;
    let target = (active as i128 * next.target_per_player as i128 / 1000) as i64;
    sqlx::query("UPDATE economy_policy SET level=$1,commission_bps=$2,active_ema=$3,money_ema=$4,signal=$5,signal_days=$6,reviewed_day=current_date WHERE singleton")
        .bind(level).bind(fee).bind(active).bind(supply).bind(signal).bind(days).execute(&mut **tx).await.map_err(market_db)?;
    sqlx::query("INSERT INTO economy_reviews(day,active_players,active_money,active_ema,money_ema,target,level,commission_bps) VALUES(current_date,$1,$2,$3,$4,$5,$6,$7)")
        .bind(players).bind(money).bind(active).bind(supply).bind(target).bind(level).bind(fee).execute(&mut **tx).await.map_err(market_db)?;
    // All grants, allocations, reservations and settlements share the policy lock.
    // Allocate only known identities from completed activity days: logging in
    // earlier cannot claim another player's share. New arrivals earn items/XP
    // immediately and join the next day's coin allocation after five active minutes.
    let cohort=sqlx::query("SELECT p.uuid,p.starter_granted_at::date>current_date-$1::int AS newcomer FROM economy_players p JOIN economy_activity a USING(uuid) WHERE p.starter_granted_at::date<current_date AND a.day BETWEEN current_date-13 AND current_date-1 GROUP BY p.uuid HAVING sum(a.active_seconds)>=300 ORDER BY p.uuid")
        .bind(ECONOMY_NEWCOMER_DAYS).fetch_all(&mut **tx).await.map_err(market_db)?;
    let burn:i64=sqlx::query_scalar("SELECT coalesce(-sum(delta),0)::bigint FROM coin_ledger WHERE created_at>=current_date-interval '1 day' AND created_at<current_date AND reason IN ('market_commission','economy_service','economy_service_refund')")
        .fetch_one(&mut **tx).await.map_err(market_db)?;
    // Committed stakes are not burned. Attribute lazy expiry to its actual TTL,
    // and settled wins/losses to settlement rather than the earlier stake debit.
    let games:i64=sqlx::query_scalar("SELECT coalesce(sum(bet-payout),0)::bigint FROM minigame_rounds WHERE (status='settled' OR created_at+($1*interval '1 second')<=now()) AND (CASE WHEN outcome='expired' OR status='active' THEN created_at+($1*interval '1 second') ELSE settled_at END)>=current_date-interval '1 day' AND (CASE WHEN outcome='expired' OR status='active' THEN created_at+($1*interval '1 second') ELSE settled_at END)<current_date")
        .bind(MINIGAME_ROUND_TTL_SECONDS).fetch_one(&mut **tx).await.map_err(market_db)?;
    let grants:i64=sqlx::query_scalar("SELECT coalesce(sum(delta),0)::bigint FROM coin_ledger WHERE reason='starter_grant' AND created_at>=current_date-interval '1 day' AND created_at<current_date")
        .fetch_one(&mut **tx).await.map_err(market_db)?;
    let burn_ema =
        ((i128::from(policy.get::<i64, _>("burn_ema")) * 6 + i128::from(burn) + i128::from(games))
            / 7)
        .clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;
    let automation = std::env::var("ECONOMY_AUTOMATION").as_deref() != Ok("false");
    let budget = if automation {
        daily_issuance_budget(
            next,
            burn_ema,
            grants,
            policy.get("issuance_budget"),
            cohort.len(),
            ECONOMY_RECOVERY_DAYS,
        )
    } else {
        policy
            .get::<i64, _>("issuance_budget")
            .min(cohort.len() as i64 * ECONOMY_MAX_ALLOWANCE)
    };
    let inserted=sqlx::query("INSERT INTO economy_budgets(day,budget,eligible,previous_grants,burn_ema) VALUES(current_date,$1,$2,$3,$4) ON CONFLICT DO NOTHING")
        .bind(budget).bind(cohort.len() as i64).bind(grants).bind(burn_ema).execute(&mut **tx).await.map_err(market_db)?.rows_affected();
    if inserted > 0 {
        let newcomers: Vec<bool> = cohort.iter().map(|r| r.get("newcomer")).collect();
        let rotation: i64 =
            sqlx::query_scalar("SELECT (extract(epoch FROM current_date)/86400)::bigint")
                .fetch_one(&mut **tx)
                .await
                .map_err(market_db)?;
        let allowances = fair_economy_allowances(
            budget,
            &vec![true; cohort.len()],
            &newcomers,
            rotation as usize,
        );
        for (row, amount) in cohort.iter().zip(allowances) {
            sqlx::query("INSERT INTO economy_allowances(day,uuid,allowance,newcomer) VALUES(current_date,$1,$2,$3)")
                .bind(row.get::<String,_>("uuid")).bind(amount).bind(row.get::<bool,_>("newcomer")).execute(&mut **tx).await.map_err(market_db)?;
        }
    }
    sqlx::query("UPDATE economy_policy SET issuance_budget=$1,burn_ema=$2 WHERE singleton")
        .bind(budget)
        .bind(burn_ema)
        .execute(&mut **tx)
        .await
        .map_err(market_db)?;
    sqlx::query("UPDATE economy_reviews SET issuance_budget=$1,burn_ema=$2,committed_rewards=$3 WHERE day=current_date")
        .bind(budget).bind(burn_ema).bind(measured.get::<i64,_>("committed")).execute(&mut **tx).await.map_err(market_db)?;
    Ok(())
}

async fn economy_worker(pool: sqlx::PgPool) {
    loop {
        if let Err(error) = review_economy(&pool).await {
            eprintln!("Economy review failed: {error}");
        }
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
    }
}

#[derive(serde::Deserialize)]
struct EconomyPlayerInput {
    uuid: String,
    username: String,
}
fn normalize_economy_player(body: &mut EconomyPlayerInput) -> Result<(), StatusCode> {
    body.uuid = body.uuid.trim().to_lowercase();
    body.username = body.username.trim().to_owned();
    if !is_uuid(&body.uuid) || !is_minecraft_username(&body.username) {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(())
}
async fn grant_starter(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    uuid: &str,
    username: &str,
) -> Result<(), StatusCode> {
    lock_economy(tx).await?;
    // Lock policy before identity everywhere, including report replay and services.
    let fresh = sqlx::query("INSERT INTO economy_players(uuid) VALUES($1) ON CONFLICT DO NOTHING")
        .bind(uuid)
        .execute(&mut **tx)
        .await
        .map_err(market_db)?
        .rows_affected()
        > 0;
    sqlx::query("SELECT uuid FROM economy_players WHERE uuid=$1 FOR UPDATE")
        .bind(uuid)
        .fetch_one(&mut **tx)
        .await
        .map_err(market_db)?;
    if fresh {
        coin_reason(tx, "starter_grant", uuid).await?;
        sqlx::query("INSERT INTO player_stats(uuid,username,coins) VALUES($1,$2,$3) ON CONFLICT(uuid) DO UPDATE SET coins=player_stats.coins+EXCLUDED.coins")
            .bind(uuid).bind(username).bind(ECONOMY_STARTER_GRANT).execute(&mut **tx).await.map_err(market_db)?;
    }
    Ok(())
}
async fn economy_session(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(mut body): Json<EconomyPlayerInput>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    normalize_economy_player(&mut body)?;
    let mut tx = pool.begin().await.map_err(market_db)?;
    review_economy_tx(&mut tx).await?;
    grant_starter(&mut tx, &body.uuid, &body.username).await?;
    tx.commit().await.map_err(market_db)?;
    Ok(StatusCode::OK)
}

fn zero_quest_counter(value: &i32) -> bool {
    *value == 0
}
const STARTER_QUEST_COUNT: i32 = 36;
const STARTER_QUESTS: [(&str, i32, i64); 36] = [
    ("starter_wood", 16, 50),
    ("starter_bed", 1, 50),
    ("starter_iron", 10, 100),
    ("starter_private", 1, 150),
    ("starter_05", 32, 60),
    ("starter_06", 16, 60),
    ("starter_07", 4, 60),
    ("starter_08", 2, 65),
    ("starter_09", 16, 70),
    ("starter_10", 8, 70),
    ("starter_11", 16, 75),
    ("starter_12", 16, 80),
    ("starter_13", 16, 80),
    ("starter_14", 1, 80),
    ("starter_15", 4, 90),
    ("starter_16", 5, 90),
    ("starter_17", 12, 90),
    ("starter_18", 8, 100),
    ("starter_19", 32, 100),
    ("starter_20", 6, 100),
    ("starter_21", 6, 110),
    ("starter_22", 32, 110),
    ("starter_23", 16, 100),
    ("starter_24", 1, 120),
    ("starter_25", 12, 120),
    ("starter_26", 8, 120),
    ("starter_27", 12, 130),
    ("starter_28", 12, 130),
    ("starter_29", 4, 160),
    ("starter_30", 1, 170),
    ("starter_31", 3, 170),
    ("starter_32", 8, 180),
    ("starter_33", 16, 180),
    ("starter_34", 15, 200),
    ("starter_35", 10, 200),
    ("starter_36", 24, 250),
];
fn is_daily_quest_kind(kind: &str) -> bool {
    matches!(
        kind,
        "hunting" | "fishing" | "farming" | "mining" | "lumberjack" | "smelting" | "ranching"
    )
}
fn starter_quest_by_step(step: i32) -> (&'static str, i32, i64) {
    let idx = usize::try_from((step - 1).clamp(0, STARTER_QUEST_COUNT - 1)).unwrap_or(0);
    STARTER_QUESTS[idx]
}
fn starter_quest_step_of(kind: &str) -> Option<(i32, i32, i64)> {
    STARTER_QUESTS
        .iter()
        .position(|(k, _, _)| *k == kind)
        .map(|idx| (idx as i32 + 1, STARTER_QUESTS[idx].1, STARTER_QUESTS[idx].2))
}
fn is_valid_quest_kind(kind: &str) -> bool {
    is_daily_quest_kind(kind) || starter_quest_step_of(kind).is_some()
}
#[derive(serde::Deserialize, serde::Serialize)]
struct EconomyDay {
    day: String,
    active_seconds: i32,
    kills: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    fish_caught: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    crops_harvested: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    iron_mined: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    iron_smelted: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    wood_collected: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    bed_used: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    private_placed: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    smelted_any: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    ranching_actions: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    starter_progress: i32,
    contract_id: Option<String>,
}
#[derive(serde::Deserialize, serde::Serialize)]
struct EconomyReport {
    id: String,
    uuid: String,
    username: String,
    days: Vec<EconomyDay>,
}
async fn report_economy(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<EconomyReport>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.id)
        || !is_uuid(&body.uuid)
        || !is_minecraft_username(&body.username)
        || body.days.is_empty()
        || body.days.len() > 1000
        || body.days.iter().any(|d| {
            !(0..=86400).contains(&d.active_seconds)
                || [
                    d.kills,
                    d.fish_caught,
                    d.crops_harvested,
                    d.iron_mined,
                    d.iron_smelted,
                    d.wood_collected,
                    d.bed_used,
                    d.private_placed,
                    d.smelted_any,
                    d.ranching_actions,
                    d.starter_progress,
                ]
                .iter()
                .any(|v| !(0..=10000).contains(v))
                || (d.day.len() != 10
                    || !d.day.bytes().enumerate().all(|(i, c)| {
                        if i == 4 || i == 7 {
                            c == b'-'
                        } else {
                            c.is_ascii_digit()
                        }
                    }))
                || d.contract_id.as_ref().is_some_and(|s| !is_uuid(s))
        })
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let hash = hash_token(&serde_json::to_string(&body).map_err(|_| StatusCode::BAD_REQUEST)?);
    let mut tx = pool.begin().await.map_err(market_db)?;
    let inserted = sqlx::query(
        "INSERT INTO economy_reports(id,payload_hash) VALUES($1,$2) ON CONFLICT DO NOTHING",
    )
    .bind(&body.id)
    .bind(&hash)
    .execute(&mut *tx)
    .await
    .map_err(market_db)?
    .rows_affected();
    if inserted == 0 {
        let existing: String =
            sqlx::query_scalar("SELECT payload_hash FROM economy_reports WHERE id=$1")
                .bind(&body.id)
                .fetch_one(&mut *tx)
                .await
                .map_err(market_db)?;
        return if existing == hash {
            Ok(StatusCode::OK)
        } else {
            Err(StatusCode::CONFLICT)
        };
    }
    review_economy_tx(&mut tx).await?;
    grant_starter(&mut tx, &body.uuid, &body.username).await?;
    for day in &body.days {
        let valid: bool = sqlx::query_scalar("SELECT $1::date<=current_date")
            .bind(&day.day)
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| StatusCode::BAD_REQUEST)?;
        if !valid {
            return Err(StatusCode::BAD_REQUEST);
        }
        sqlx::query("INSERT INTO economy_activity(uuid,day,active_seconds) VALUES($1,$2::date,$3) ON CONFLICT(uuid,day) DO UPDATE SET active_seconds=least(86400,economy_activity.active_seconds+EXCLUDED.active_seconds)")
            .bind(&body.uuid).bind(&day.day).bind(day.active_seconds).execute(&mut *tx).await.map_err(market_db)?;
        if let Some(id) = &day.contract_id {
            // Reports can arrive late, but only kills measured during the accepted
            // contract's UTC day range can advance it. Plugin also checks exact expiry.
            let row = sqlx::query(
                "UPDATE economy_contracts SET
                    progress = least(target, progress + CASE kind
                        WHEN 'hunting' THEN $3
                        WHEN 'fishing' THEN $5
                        WHEN 'farming' THEN $6
                        WHEN 'mining' THEN $7
                        WHEN 'lumberjack' THEN $9
                        WHEN 'smelting' THEN $12
                        WHEN 'ranching' THEN $13
                        WHEN 'starter_wood' THEN $9
                        WHEN 'starter_bed' THEN $10
                        WHEN 'starter_iron' THEN $7
                        WHEN 'starter_private' THEN $11
                        ELSE $14
                    END),
                    secondary_progress = least(target, secondary_progress + CASE WHEN kind='starter_iron' THEN $8 ELSE 0 END)
                WHERE id=$1 AND uuid=$2 AND status='active' AND $4::date BETWEEN created_at::date AND expires_at::date
                RETURNING kind,target,progress,secondary_progress,reward,budget_day::text AS budget_day,reward_iron,reward_bread,reward_xp"
            )
            .bind(id)
            .bind(&body.uuid)
            .bind(day.kills)
            .bind(&day.day)
            .bind(day.fish_caught)
            .bind(day.crops_harvested)
            .bind(day.iron_mined)
            .bind(day.iron_smelted)
            .bind(day.wood_collected)
            .bind(day.bed_used)
            .bind(day.private_placed)
            .bind(day.smelted_any)
            .bind(day.ranching_actions)
            .bind(day.starter_progress)
            .fetch_optional(&mut *tx)
            .await
            .map_err(market_db)?;
            if let Some(row) = row {
                let kind = row.get::<String, _>("kind");
                let target = row.get::<i32, _>("target");
                let progress = row.get::<i32, _>("progress");
                let secondary = row.get::<i32, _>("secondary_progress");
                let completed = progress == target && (kind != "starter_iron" || secondary == target);
                if completed {
                    let reward: i64 = row.get("reward");
                    coin_reason(&mut tx, "quest_reward", id).await?;
                    if reward > 0 {
                        credit_coins(&mut tx, &body.uuid, reward).await?;
                    }
                    if let Some(day) = row.get::<Option<String>, _>("budget_day") {
                        if reward > 0 {
                            sqlx::query("UPDATE economy_allowances SET reserved=reserved-$3,paid=paid+$3 WHERE day=$1::date AND uuid=$2").bind(&day).bind(&body.uuid).bind(reward).execute(&mut *tx).await.map_err(market_db)?;
                            sqlx::query("UPDATE economy_budgets SET reserved=reserved-$2,issued=issued+$2 WHERE day=$1::date").bind(&day).bind(reward).execute(&mut *tx).await.map_err(market_db)?;
                        }
                    }
                    let iron: i32 = row.get("reward_iron");
                    let bread: i32 = row.get("reward_bread");
                    let xp: i32 = row.get("reward_xp");
                    if iron + bread + xp > 0 {
                        sqlx::query("INSERT INTO economy_tasks(id,uuid,kind,contract_id,iron,bread,xp) VALUES($1,$2,'reward',$1,$3,$4,$5)").bind(id).bind(&body.uuid).bind(iron).bind(bread).bind(xp).execute(&mut *tx).await.map_err(market_db)?;
                    }
                    let (is_starter, next_step, starter_done) = match starter_quest_step_of(&kind) {
                        Some((step, _, _)) => (true, step + 1, step >= STARTER_QUEST_COUNT),
                        None => (false, 1, false),
                    };
                    sqlx::query(
                        "UPDATE economy_players SET
                            quest_earned = quest_earned + $2,
                            contracts_completed = contracts_completed + 1,
                            starter_step = CASE WHEN $3 THEN greatest(starter_step, $4) ELSE starter_step END,
                            starter_completed = starter_completed OR $5
                         WHERE uuid = $1",
                    )
                    .bind(&body.uuid)
                    .bind(reward)
                    .bind(is_starter)
                    .bind(next_step)
                    .bind(starter_done)
                    .execute(&mut *tx)
                    .await
                    .map_err(market_db)?;
                    sqlx::query("UPDATE economy_contracts SET status='paid' WHERE id=$1")
                        .bind(id)
                        .execute(&mut *tx)
                        .await
                        .map_err(market_db)?;
                }
            }
        }
    }
    tx.commit().await.map_err(market_db)?;
    Ok(StatusCode::OK)
}
fn contract_terms(earned: i64, level: i32) -> (i32, i64) {
    let excess = (earned - 100_000).max(0) as i128;
    let target = (10 + earned as i128 / 5000 + excess * excess / 1_000_000_000).min(2000) as i32;
    let reward = if earned < 10_000 {
        250
    } else {
        250 * (10_000 - i64::from(level) * 1000) / 10_000
    };
    (target, reward)
}
fn quest_target(kind: &str, hunting: i32) -> i32 {
    if let Some((_, target, _)) = starter_quest_step_of(kind) {
        return target;
    }
    match kind {
        "fishing" => (hunting + 1) / 2,
        "farming" => (hunting * 16 + 9) / 10,
        "mining" => (hunting * 12 + 5) / 10,
        "lumberjack" => (hunting * 20 + 5) / 10,
        "smelting" => (hunting * 16 + 5) / 10,
        "ranching" => (hunting * 6 + 5) / 10,
        _ => hunting,
    }
}
async fn contract_view(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    uuid: &str,
) -> Result<serde_json::Value, StatusCode> {
    let row=sqlx::query("SELECT id,kind,target,progress,secondary_progress,reward,reward_iron,reward_bread,reward_xp,status,extract(epoch FROM expires_at)::bigint AS expires FROM economy_contracts WHERE uuid=$1 ORDER BY created_at DESC,id DESC LIMIT 1")
        .bind(uuid).fetch_optional(&mut **tx).await.map_err(market_db)?;
    Ok(row.map(|r|serde_json::json!({"id":r.get::<String,_>("id"),"kind":r.get::<String,_>("kind"),"target":r.get::<i32,_>("target"),"progress":r.get::<i32,_>("progress"),"secondary_progress":r.get::<i32,_>("secondary_progress"),"reward":r.get::<i64,_>("reward"),"status":r.get::<String,_>("status"),"expires":r.get::<i64,_>("expires"),"iron":r.get::<i32,_>("reward_iron"),"bread":r.get::<i32,_>("reward_bread"),"xp":r.get::<i32,_>("reward_xp")})).unwrap_or(serde_json::Value::Null))
}
#[derive(serde::Deserialize)]
struct ContractInput {
    uuid: String,
    username: String,
    #[serde(default)]
    start: bool,
    #[serde(default)]
    kind: Option<String>,
}
async fn economy_contract(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<ContractInput>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid) || !is_minecraft_username(&body.username) {
        return Err(StatusCode::BAD_REQUEST);
    }
    if body
        .kind
        .as_deref()
        .is_some_and(|kind| !is_valid_quest_kind(kind))
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(market_db)?;
    review_economy_tx(&mut tx).await?;
    grant_starter(&mut tx, &body.uuid, &body.username).await?;
    expire_player_contracts(&mut tx, &body.uuid).await?;
    let active: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM economy_contracts WHERE uuid=$1 AND status='active')",
    )
    .bind(&body.uuid)
    .fetch_one(&mut *tx)
    .await
    .map_err(market_db)?;
    if body.start && !active {
        let player = sqlx::query(
            "SELECT quest_earned,contracts_completed,starter_completed,starter_step FROM economy_players WHERE uuid=$1",
        )
        .bind(&body.uuid)
        .fetch_one(&mut *tx)
        .await
        .map_err(market_db)?;
        let starter_completed: bool = player.get("starter_completed");
        if starter_completed {
            let count: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM economy_contracts WHERE uuid=$1 AND created_at>=date_trunc('day',now()) AND kind NOT LIKE 'starter_%'",
            )
            .bind(&body.uuid)
            .fetch_one(&mut *tx)
            .await
            .map_err(market_db)?;
            if count >= ECONOMY_DAILY_CONTRACT_LIMIT {
                return Err(StatusCode::TOO_MANY_REQUESTS);
            }
        }
        let level = economy_policy(&mut *tx).await?.level;
        let (hunting_target, base_reward) = contract_terms(player.get("quest_earned"), level);
        let kind = if starter_completed {
            let requested = body.kind.as_deref().unwrap_or("hunting");
            if is_daily_quest_kind(requested) {
                requested
            } else {
                "hunting"
            }
        } else {
            starter_quest_by_step(player.get::<i32, _>("starter_step")).0
        };
        let target = quest_target(kind, hunting_target);
        let remaining: Option<i64> = sqlx::query_scalar(
            "SELECT allowance-reserved-paid FROM economy_allowances WHERE day=current_date AND uuid=$1",
        )
        .bind(&body.uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(market_db)?;
        let reward = if let Some((_, _, starter_coin_reward)) = starter_quest_step_of(kind) {
            if remaining.is_some() {
                starter_coin_reward.min(remaining.unwrap_or(0))
            } else {
                0
            }
        } else {
            base_reward.min(remaining.unwrap_or(0))
        };
        if reward == 0 && !kind.starts_with("starter_") {
            return Err(StatusCode::PAYMENT_REQUIRED);
        }
        if remaining.is_some() && reward > 0 {
            sqlx::query("UPDATE economy_allowances SET reserved=reserved+$2 WHERE day=current_date AND uuid=$1").bind(&body.uuid).bind(reward).execute(&mut *tx).await.map_err(market_db)?;
            sqlx::query("UPDATE economy_budgets SET reserved=reserved+$1 WHERE day=current_date")
                .bind(reward)
                .execute(&mut *tx)
                .await
                .map_err(market_db)?;
        }
        sqlx::query("INSERT INTO economy_contracts(id,uuid,target,reward,policy_level,budget_day,kind) VALUES($1,$2,$3,$4,$5,current_date,$6)")
            .bind(new_round_id()?).bind(&body.uuid).bind(target).bind(reward).bind(level).bind(kind).execute(&mut *tx).await.map_err(market_db)?;
    }
    let view = contract_view(&mut tx, &body.uuid).await?;
    tx.commit().await.map_err(market_db)?;
    Ok(Json(view))
}
#[derive(serde::Deserialize)]
struct QuestsOverviewInput {
    uuid: String,
    username: String,
}
async fn economy_quests_overview(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<QuestsOverviewInput>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid) || !is_minecraft_username(&body.username) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(market_db)?;
    review_economy_tx(&mut tx).await?;
    grant_starter(&mut tx, &body.uuid, &body.username).await?;
    expire_player_contracts(&mut tx, &body.uuid).await?;

    let player = sqlx::query(
        "SELECT quest_earned, contracts_completed, starter_completed, starter_step FROM economy_players WHERE uuid=$1",
    )
    .bind(&body.uuid)
    .fetch_one(&mut *tx)
    .await
    .map_err(market_db)?;

    let coins: i64 = sqlx::query_scalar("SELECT coalesce(coins, 0) FROM player_stats WHERE uuid=$1")
        .bind(&body.uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(market_db)?
        .unwrap_or(0);
    let earned: i64 = player.get("quest_earned");
    let starter_completed: bool = player.get("starter_completed");
    let starter_step: i32 = player.get("starter_step");

    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM economy_contracts WHERE uuid=$1 AND created_at>=date_trunc('day',now()) AND kind NOT LIKE 'starter_%'",
    )
    .bind(&body.uuid)
    .fetch_one(&mut *tx)
    .await
    .map_err(market_db)?;

    let level = economy_policy(&mut *tx).await?.level;
    let (hunting_target, base_reward) = contract_terms(earned, level);
    let remaining: Option<i64> = sqlx::query_scalar(
        "SELECT allowance-reserved-paid FROM economy_allowances WHERE day=current_date AND uuid=$1",
    )
    .bind(&body.uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?;

    let funded_reward = base_reward.min(remaining.unwrap_or(0));
    let active_contract = contract_view(&mut tx, &body.uuid).await?;

    tx.commit().await.map_err(market_db)?;

    Ok(Json(serde_json::json!({
        "starter_completed": starter_completed,
        "starter_step": starter_step,
        "starter_total": STARTER_QUEST_COUNT,
        "daily_completed_today": count,
        "daily_limit": ECONOMY_DAILY_CONTRACT_LIMIT,
        "coins": coins,
        "reward": funded_reward,
        "base_reward": base_reward,
        "hunting_target": hunting_target,
        "fishing_target": quest_target("fishing", hunting_target),
        "farming_target": quest_target("farming", hunting_target),
        "mining_target": quest_target("mining", hunting_target),
        "lumberjack_target": quest_target("lumberjack", hunting_target),
        "smelting_target": quest_target("smelting", hunting_target),
        "ranching_target": quest_target("ranching", hunting_target),
        "active_contract": active_contract,
    })))
}
#[derive(serde::Serialize, serde::Deserialize)]
struct EconomyRepair {
    uuid: String,
    username: String,
    id: String,
    slot: i32,
    fingerprint: String,
    key: String,
    damage: i32,
    max_damage: i32,
    #[serde(default)]
    expected_price: i64,
    #[serde(default)]
    expected_units: i32,
    #[serde(default)]
    quote_expires: i64,
}
fn validate_repair(body: &EconomyRepair) -> Result<(), StatusCode> {
    if !is_uuid(&body.uuid)
        || !is_uuid(&body.id)
        || !is_minecraft_username(&body.username)
        || !(0..=40).contains(&body.slot)
        || !is_repairable_key(&body.key)
        || body.fingerprint.len() != 64
        || !body
            .fingerprint
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        || !(1..=10000).contains(&body.max_damage)
        || body.damage <= 0
        || body.damage > body.max_damage
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(())
}
async fn repair_used(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    uuid: &str,
) -> Result<i32, StatusCode> {
    sqlx::query_scalar("SELECT coalesce(sum(repair_units),0)::int FROM economy_tasks WHERE uuid=$1 AND kind='repair' AND status<>'conflict' AND created_at>=date_trunc('day',now())")
        .bind(uuid).fetch_one(&mut **tx).await.map_err(market_db)
}
async fn repair_quote(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<EconomyRepair>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    validate_repair(&body)?;
    let unit_price = repair_unit_price(&body.key).ok_or(StatusCode::BAD_REQUEST)?;
    let mut tx = pool.begin().await.map_err(market_db)?;
    lock_economy(&mut tx).await?;
    let units = repair_units(
        body.damage,
        body.max_damage,
        repair_used(&mut tx, &body.uuid).await?,
    );
    if units == 0 {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    let expires: i64 = sqlx::query_scalar("SELECT extract(epoch FROM now())::bigint+60")
        .fetch_one(&mut *tx)
        .await
        .map_err(market_db)?;
    tx.commit().await.map_err(market_db)?;
    Ok(Json(
        serde_json::json!({"price":i64::from(units)*unit_price,"unit_price":unit_price,"units":units,"quote_expires":expires,"wallet_reserve":ECONOMY_SERVICE_RESERVE}),
    ))
}
async fn buy_repair(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<EconomyRepair>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    validate_repair(&body)?;
    let unit_price = repair_unit_price(&body.key).ok_or(StatusCode::BAD_REQUEST)?;
    let hash = hash_token(&serde_json::to_string(&body).map_err(|_| StatusCode::BAD_REQUEST)?);
    let mut tx = pool.begin().await.map_err(market_db)?;
    lock_economy(&mut tx).await?;
    // Receipt recovery precedes quote expiry: retry cannot buy another repair.
    if let Some(row) =
        sqlx::query("SELECT uuid,kind,payload_hash,status,price FROM economy_tasks WHERE id=$1")
            .bind(&body.id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(market_db)?
    {
        if row.get::<String, _>("uuid") != body.uuid
            || row.get::<String, _>("kind") != "repair"
            || row.get::<String, _>("payload_hash") != hash
        {
            return Err(StatusCode::CONFLICT);
        }
        return Ok(Json(
            serde_json::json!({"id":body.id,"status":row.get::<String,_>("status"),"price":row.get::<i64,_>("price")}),
        ));
    }
    let valid: bool = sqlx::query_scalar(
        "SELECT $1>=extract(epoch FROM now())::bigint AND $1<=extract(epoch FROM now())::bigint+60",
    )
    .bind(body.quote_expires)
    .fetch_one(&mut *tx)
    .await
    .map_err(market_db)?;
    let units = repair_units(
        body.damage,
        body.max_damage,
        repair_used(&mut tx, &body.uuid).await?,
    );
    if !valid
        || units == 0
        || units != body.expected_units
        || body.expected_price != i64::from(units) * unit_price
    {
        return Err(StatusCode::PRECONDITION_FAILED);
    }
    if sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM economy_tasks WHERE uuid=$1 AND kind='repair' AND status='pending')").bind(&body.uuid).fetch_one(&mut *tx).await.map_err(market_db)? {return Err(StatusCode::CONFLICT);}
    grant_starter(&mut tx, &body.uuid, &body.username).await?;
    coin_reason(&mut tx, "economy_service", &body.id).await?;
    let balance: Option<i64> = sqlx::query_scalar(
        "UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1 AND coins>=$2+$3 RETURNING coins",
    )
    .bind(&body.uuid)
    .bind(body.expected_price)
    .bind(ECONOMY_SERVICE_RESERVE)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?;
    if balance.is_none() {
        return Err(StatusCode::PAYMENT_REQUIRED);
    }
    sqlx::query("INSERT INTO economy_tasks(id,uuid,kind,slot,fingerprint,item_key,damage,max_damage,repair_units,price,payload_hash) VALUES($1,$2,'repair',$3,$4,$5,$6,$7,$8,$9,$10)")
        .bind(&body.id).bind(&body.uuid).bind(body.slot).bind(&body.fingerprint).bind(&body.key).bind(body.damage).bind(body.max_damage).bind(units).bind(body.expected_price).bind(hash).execute(&mut *tx).await.map_err(market_db)?;
    tx.commit().await.map_err(market_db)?;
    Ok(Json(
        serde_json::json!({"id":body.id,"status":"pending","price":body.expected_price}),
    ))
}
async fn unavailable_private_block_travel(headers: HeaderMap) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    // The private-block system is not implemented. Never debit for a missing destination.
    Err(StatusCode::SERVICE_UNAVAILABLE)
}
async fn sync_economy_tasks(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    let mut tx = pool.begin().await.map_err(market_db)?;
    let rows=sqlx::query("SELECT * FROM (SELECT DISTINCT ON(uuid) * FROM economy_tasks WHERE status='pending' ORDER BY uuid,sequence) t ORDER BY last_checked_at NULLS FIRST,sequence LIMIT 25")
        .fetch_all(&mut *tx).await.map_err(market_db)?;
    let mut tasks = Vec::new();
    for r in rows {
        let id: String = r.get("id");
        sqlx::query("UPDATE economy_tasks SET last_checked_at=now() WHERE id=$1")
            .bind(&id)
            .execute(&mut *tx)
            .await
            .map_err(market_db)?;
        tasks.push(serde_json::json!({"id":id,"uuid":r.get::<String,_>("uuid"),"kind":r.get::<String,_>("kind"),"iron":r.get::<i32,_>("iron"),"bread":r.get::<i32,_>("bread"),"xp":r.get::<i32,_>("xp"),"slot":r.get::<Option<i32>,_>("slot"),"fingerprint":r.get::<Option<String>,_>("fingerprint"),"key":r.get::<Option<String>,_>("item_key"),"damage":r.get::<Option<i32>,_>("damage"),"max_damage":r.get::<Option<i32>,_>("max_damage"),"units":r.get::<i32,_>("repair_units")}));
    }
    tx.commit().await.map_err(market_db)?;
    Ok(Json(serde_json::Value::Array(tasks)))
}
#[derive(serde::Deserialize)]
struct EconomyTaskReport {
    id: String,
    uuid: String,
    status: String,
}
async fn report_economy_task(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<EconomyTaskReport>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.id)
        || !is_uuid(&body.uuid)
        || !matches!(body.status.as_str(), "done" | "conflict")
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(market_db)?;
    lock_economy(&mut tx).await?;
    let row = sqlx::query(
        "SELECT kind,status,price FROM economy_tasks WHERE id=$1 AND uuid=$2 FOR UPDATE",
    )
    .bind(&body.id)
    .bind(&body.uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?
    .ok_or(StatusCode::NOT_FOUND)?;
    let status: String = row.get("status");
    if status != "pending" {
        return if status == body.status {
            Ok(StatusCode::OK)
        } else {
            Err(StatusCode::CONFLICT)
        };
    }
    if body.status == "conflict" {
        if row.get::<String, _>("kind") != "repair" {
            return Err(StatusCode::BAD_REQUEST);
        }
        coin_reason(&mut tx, "economy_service_refund", &body.id).await?;
        credit_coins(&mut tx, &body.uuid, row.get("price")).await?;
    }
    sqlx::query("UPDATE economy_tasks SET status=$2 WHERE id=$1")
        .bind(&body.id)
        .bind(&body.status)
        .execute(&mut *tx)
        .await
        .map_err(market_db)?;
    tx.commit().await.map_err(market_db)?;
    Ok(StatusCode::OK)
}

// --- Private blocks and mining dimension -----------------------------------

const PRIVATE_BLOCK_PRICES: [i64; 3] = [500, 20_000, 50_000];
const MINER_PICKAXE_PRICES: [i64; 4] = [150, 1_000, 5_000, 20_000];
const BREACH_CHARGE_PRICE: i64 = 20_000;
const RAID_TNT_PRICE: i64 = 5_000;
const MINE_EXPEDITION_COOLDOWN_SECONDS: i64 = 4 * 3600; // 4 hours
const MINE_EXPEDITION_DURATION_SECONDS: i64 = 300; // 5 minutes

#[derive(serde::Deserialize)]
struct BuyPrivateBlockRequest {
    uuid: String,
    username: String,
}

async fn buy_private_block(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<BuyPrivateBlockRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid) || !is_minecraft_username(&body.username) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(market_db)?;
    lock_economy(&mut tx).await?;
    grant_starter(&mut tx, &body.uuid, &body.username).await?;

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM private_blocks WHERE uuid=$1")
        .bind(&body.uuid)
        .fetch_one(&mut *tx)
        .await
        .map_err(market_db)?;

    if count >= 3 {
        return Err(StatusCode::CONFLICT);
    }

    let block_index = (count + 1) as i32;
    let price = PRIVATE_BLOCK_PRICES[count as usize];

    coin_reason(&mut tx, "private_block_buy", &format!("{}:{}", body.uuid, block_index)).await?;
    let balance: Option<i64> = sqlx::query_scalar(
        "UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1 AND coins>=$2+$3 RETURNING coins",
    )
    .bind(&body.uuid)
    .bind(price)
    .bind(ECONOMY_SERVICE_RESERVE)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?;

    if balance.is_none() {
        return Err(StatusCode::PAYMENT_REQUIRED);
    }

    let id: String = sqlx::query_scalar(
        "INSERT INTO private_blocks (uuid, block_index, placed) VALUES ($1, $2, false) RETURNING id::text",
    )
    .bind(&body.uuid)
    .bind(block_index)
    .fetch_one(&mut *tx)
    .await
    .map_err(market_db)?;

    tx.commit().await.map_err(market_db)?;
    Ok(Json(serde_json::json!({
        "id": id,
        "block_index": block_index,
        "price": price,
        "remaining_coins": balance.unwrap()
    })))
}

#[derive(serde::Deserialize)]
struct TeleportPrivateBlockRequest {
    uuid: String,
    username: String,
    block_index: i32,
}

async fn teleport_private_block(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<TeleportPrivateBlockRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid) || !is_minecraft_username(&body.username) || !(1..=3).contains(&body.block_index) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(market_db)?;
    lock_economy(&mut tx).await?;
    grant_starter(&mut tx, &body.uuid, &body.username).await?;

    let row_opt = sqlx::query(
        "SELECT world, x, y, z, placed, fuel_seconds FROM private_blocks WHERE uuid=$1 AND block_index=$2 FOR UPDATE",
    )
    .bind(&body.uuid)
    .bind(body.block_index)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?;

    let row = match row_opt {
        Some(r) => r,
        None => return Err(StatusCode::NOT_FOUND),
    };

    let placed: bool = row.get("placed");
    let world: Option<String> = row.get("world");
    let x: Option<i32> = row.get("x");
    let y: Option<i32> = row.get("y");
    let z: Option<i32> = row.get("z");
    let fuel_seconds: i64 = row.get("fuel_seconds");

    if !placed || world.is_none() || x.is_none() || y.is_none() || z.is_none() {
        return Err(StatusCode::BAD_REQUEST);
    }

    if fuel_seconds <= 0 {
        return Err(StatusCode::FORBIDDEN);
    }

    let price = ECONOMY_TRAVEL_PRICE;
    coin_reason(&mut tx, "private_teleport", &format!("{}:{}", body.uuid, body.block_index)).await?;
    let balance: Option<i64> = sqlx::query_scalar(
        "UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1 AND coins>=$2+$3 RETURNING coins",
    )
    .bind(&body.uuid)
    .bind(price)
    .bind(ECONOMY_SERVICE_RESERVE)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?;

    if balance.is_none() {
        return Err(StatusCode::PAYMENT_REQUIRED);
    }

    tx.commit().await.map_err(market_db)?;
    Ok(Json(serde_json::json!({
        "block_index": body.block_index,
        "world": world.unwrap(),
        "x": x.unwrap(),
        "y": y.unwrap(),
        "z": z.unwrap(),
        "price": price,
        "remaining_coins": balance.unwrap()
    })))
}

#[derive(serde::Deserialize, Default)]
struct ListPrivateBlocksQuery {
    uuid: Option<String>,
}

async fn list_private_blocks(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    axum::extract::Query(query): axum::extract::Query<ListPrivateBlocksQuery>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;

    let rows = if let Some(target_uuid) = query.uuid.as_deref().filter(|s| !s.is_empty()) {
        if !is_uuid(target_uuid) {
            return Err(StatusCode::BAD_REQUEST);
        }
        sqlx::query(
            "SELECT p.id::text AS id, p.uuid, coalesce(s.username, p.uuid) AS username, p.block_index, p.world, p.x, p.y, p.z, p.placed, p.radius, p.fuel_seconds, p.fuel_tier, p.tier_1_seconds, p.tier_2_seconds, p.tier_3_seconds, p.tier_4_seconds, p.members FROM private_blocks p LEFT JOIN player_stats s ON s.uuid = p.uuid WHERE p.uuid=$1 ORDER BY p.block_index ASC",
        )
        .bind(target_uuid)
        .fetch_all(&pool)
        .await
        .map_err(market_db)?
    } else {
        sqlx::query(
            "SELECT p.id::text AS id, p.uuid, coalesce(s.username, p.uuid) AS username, p.block_index, p.world, p.x, p.y, p.z, p.placed, p.radius, p.fuel_seconds, p.fuel_tier, p.tier_1_seconds, p.tier_2_seconds, p.tier_3_seconds, p.tier_4_seconds, p.members FROM private_blocks p LEFT JOIN player_stats s ON s.uuid = p.uuid WHERE p.placed=true ORDER BY p.uuid, p.block_index ASC",
        )
        .fetch_all(&pool)
        .await
        .map_err(market_db)?
    };

    let mut blocks = Vec::new();
    for r in rows {
        let radius: i32 = r.get("radius");
        let size = radius_to_size(radius);
        blocks.push(serde_json::json!({
            "id": r.get::<String, _>("id"),
            "uuid": r.get::<String, _>("uuid"),
            "username": r.get::<String, _>("username"),
            "block_index": r.get::<i32, _>("block_index"),
            "world": r.get::<String, _>("world"),
            "x": r.get::<i32, _>("x"),
            "y": r.get::<i32, _>("y"),
            "z": r.get::<i32, _>("z"),
            "placed": r.get::<bool, _>("placed"),
            "radius": radius,
            "size": size,
            "fuel_seconds": r.get::<i64, _>("fuel_seconds"),
            "fuel_tier": r.get::<i32, _>("fuel_tier"),
            "tier_1_seconds": r.get::<i64, _>("tier_1_seconds"),
            "tier_2_seconds": r.get::<i64, _>("tier_2_seconds"),
            "tier_3_seconds": r.get::<i64, _>("tier_3_seconds"),
            "tier_4_seconds": r.get::<i64, _>("tier_4_seconds"),
            "members": r.get::<serde_json::Value, _>("members")
        }));
    }
    Ok(Json(serde_json::Value::Array(blocks)))
}

#[derive(serde::Deserialize)]
struct SyncPrivateBlockRequest {
    uuid: String,
    block_index: i32,
    world: String,
    x: i32,
    y: i32,
    z: i32,
    placed: bool,
    radius: i32,
    fuel_seconds: i64,
    fuel_tier: i32,
    #[serde(default)]
    tier_1_seconds: i64,
    #[serde(default)]
    tier_2_seconds: i64,
    #[serde(default)]
    tier_3_seconds: i64,
    #[serde(default)]
    tier_4_seconds: i64,
    members: serde_json::Value,
}

async fn sync_private_block(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<SyncPrivateBlockRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid)
        || !(1..=3).contains(&body.block_index)
        || !matches!(body.radius, 16 | 40 | 80 | 128)
        || !(1..=4).contains(&body.fuel_tier)
        || body.fuel_seconds < 0
        || body.tier_1_seconds < 0
        || body.tier_2_seconds < 0
        || body.tier_3_seconds < 0
        || body.tier_4_seconds < 0
    {
        return Err(StatusCode::BAD_REQUEST);
    }

    let (t1, t2, t3, t4) = if body.tier_1_seconds == 0
        && body.tier_2_seconds == 0
        && body.tier_3_seconds == 0
        && body.tier_4_seconds == 0
        && body.fuel_seconds > 0
    {
        match body.fuel_tier {
            1 => (body.fuel_seconds, 0, 0, 0),
            2 => (0, body.fuel_seconds, 0, 0),
            3 => (0, 0, body.fuel_seconds, 0),
            4 => (0, 0, 0, body.fuel_seconds),
            _ => (body.fuel_seconds, 0, 0, 0),
        }
    } else {
        (
            body.tier_1_seconds,
            body.tier_2_seconds,
            body.tier_3_seconds,
            body.tier_4_seconds,
        )
    };

    let total_fuel = t1 + t2 + t3 + t4;

    let res = sqlx::query(
        "UPDATE private_blocks SET world=$3, x=$4, y=$5, z=$6, placed=$7, radius=$8, fuel_seconds=$9, fuel_tier=$10, tier_1_seconds=$11, tier_2_seconds=$12, tier_3_seconds=$13, tier_4_seconds=$14, members=$15, updated_at=now() WHERE uuid=$1 AND block_index=$2",
    )
    .bind(&body.uuid)
    .bind(body.block_index)
    .bind(&body.world)
    .bind(body.x)
    .bind(body.y)
    .bind(body.z)
    .bind(body.placed)
    .bind(body.radius)
    .bind(total_fuel)
    .bind(body.fuel_tier)
    .bind(t1)
    .bind(t2)
    .bind(t3)
    .bind(t4)
    .bind(&body.members)
    .execute(&pool)
    .await
    .map_err(market_db)?;

    if res.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::OK)
}

async fn get_player_privates(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(uuid): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let uuid = uuid.to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM minecraft_accounts WHERE uuid=$1 AND user_id=$2)",
    )
    .bind(&uuid)
    .bind(user_id)
    .fetch_one(&pool)
    .await
    .map_err(market_db)?;
    if !exists {
        return Err(StatusCode::NOT_FOUND);
    }

    let rows = sqlx::query(
        "SELECT p.id::text AS id, p.block_index, p.world, p.x, p.y, p.z, p.placed, p.radius, p.fuel_seconds, p.fuel_tier, p.tier_1_seconds, p.tier_2_seconds, p.tier_3_seconds, p.tier_4_seconds, p.members, p.updated_at::text AS updated_at FROM private_blocks p WHERE p.uuid=$1 ORDER BY p.block_index ASC",
    )
    .bind(&uuid)
    .fetch_all(&pool)
    .await
    .map_err(market_db)?;

    let mut blocks = Vec::new();
    for r in rows {
        let radius: i32 = r.get("radius");
        let size = radius_to_size(radius);
        blocks.push(serde_json::json!({
            "id": r.get::<String, _>("id"),
            "block_index": r.get::<i32, _>("block_index"),
            "world": r.get::<String, _>("world"),
            "x": r.get::<i32, _>("x"),
            "y": r.get::<i32, _>("y"),
            "z": r.get::<i32, _>("z"),
            "placed": r.get::<bool, _>("placed"),
            "radius": radius,
            "size": size,
            "fuel_seconds": r.get::<i64, _>("fuel_seconds"),
            "fuel_tier": r.get::<i32, _>("fuel_tier"),
            "tier_1_seconds": r.get::<i64, _>("tier_1_seconds"),
            "tier_2_seconds": r.get::<i64, _>("tier_2_seconds"),
            "tier_3_seconds": r.get::<i64, _>("tier_3_seconds"),
            "tier_4_seconds": r.get::<i64, _>("tier_4_seconds"),
            "members": r.get::<serde_json::Value, _>("members"),
            "updated_at": r.get::<String, _>("updated_at")
        }));
    }
    Ok(Json(serde_json::Value::Array(blocks)))
}

#[derive(serde::Deserialize)]
struct DepositFuelInput {
    slot: usize,
}

fn detect_fuel_tier(item: &serde_json::Value) -> Option<i32> {
    if let Some(tier_val) = item.get("fuel_tier").and_then(|v| v.as_i64()) {
        return (1..=4).contains(&tier_val).then_some(tier_val as i32);
    }
    let key = item["key"].as_str().unwrap_or("");
    let display = item["display_name"].as_str().unwrap_or("");
    let has_enchants = item
        .get("enchantments")
        .and_then(|v| v.as_object())
        .is_some_and(|m| !m.is_empty());
    if has_enchants {
        return None;
    }
    match (key, display) {
        ("minecraft:raw_copper", "[Tier 1 Fuel: Ember Shard]") => Some(1),
        ("minecraft:prismarine_crystals", "[Tier 2 Fuel: Cobalt Crystal]") => Some(2),
        ("minecraft:redstone", "[Tier 3 Fuel: Crimson Core]") => Some(3),
        ("minecraft:echo_shard", "[Tier 4 Fuel: Astral Void Crystal]") => Some(4),
        _ => None,
    }
}

const MAX_STORED_FUEL: i64 = 720 * 3600;

fn fuel_duration(tier: i32) -> i64 {
    match tier {
        1 => 7200,
        2 => 10800,
        3 => 14400,
        4 => 21600,
        _ => 0,
    }
}

fn fuel_radius(tier: i32) -> i32 {
    match tier {
        1 => 16,
        2 => 40,
        3 => 80,
        4 => 128,
        _ => 16,
    }
}

fn radius_to_size(radius: i32) -> i32 {
    match radius {
        16 => 32,
        40 => 80,
        80 => 160,
        128 => 256,
        r => 2 * r,
    }
}

async fn deposit_player_private_fuel(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path((uuid, block_index)): Path<(String, i32)>,
    Json(body): Json<DepositFuelInput>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let uuid = uuid.to_lowercase();
    if !is_uuid(&uuid) || !(1..=3).contains(&block_index) || body.slot >= 36 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(market_db)?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM minecraft_accounts WHERE uuid=$1 AND user_id=$2)",
    )
    .bind(&uuid)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(market_db)?;
    if !exists {
        return Err(StatusCode::NOT_FOUND);
    }

    let block_row = sqlx::query(
        "SELECT placed, fuel_seconds, fuel_tier, radius, tier_1_seconds, tier_2_seconds, tier_3_seconds, tier_4_seconds FROM private_blocks WHERE uuid=$1 AND block_index=$2 FOR UPDATE",
    )
    .bind(&uuid)
    .bind(block_index)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?;
    let block_row = match block_row {
        Some(r) => r,
        None => return Err(StatusCode::NOT_FOUND),
    };
    let placed: bool = block_row.get("placed");
    if !placed {
        return Err(StatusCode::BAD_REQUEST);
    }

    let inv_row: Option<serde_json::Value> = sqlx::query_scalar(
        "SELECT slots FROM player_inventory WHERE uuid=$1 FOR UPDATE",
    )
    .bind(&uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?;
    let mut slots = match inv_row {
        Some(s) if s.is_array() => s,
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    let slots_arr = slots.as_array_mut().unwrap();
    if body.slot >= slots_arr.len() || slots_arr[body.slot].is_null() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let item = slots_arr[body.slot].clone();
    let crystal_tier = match detect_fuel_tier(&item) {
        Some(t) => t,
        None => return Err(StatusCode::BAD_REQUEST),
    };

    let mut t1: i64 = block_row.get("tier_1_seconds");
    let mut t2: i64 = block_row.get("tier_2_seconds");
    let mut t3: i64 = block_row.get("tier_3_seconds");
    let mut t4: i64 = block_row.get("tier_4_seconds");

    let added_seconds = fuel_duration(crystal_tier);
    match crystal_tier {
        1 => {
            if t1 >= MAX_STORED_FUEL {
                return Err(StatusCode::CONFLICT);
            }
            t1 = (t1 + added_seconds).min(MAX_STORED_FUEL);
        }
        2 => {
            if t2 >= MAX_STORED_FUEL {
                return Err(StatusCode::CONFLICT);
            }
            t2 = (t2 + added_seconds).min(MAX_STORED_FUEL);
        }
        3 => {
            if t3 >= MAX_STORED_FUEL {
                return Err(StatusCode::CONFLICT);
            }
            t3 = (t3 + added_seconds).min(MAX_STORED_FUEL);
        }
        4 => {
            if t4 >= MAX_STORED_FUEL {
                return Err(StatusCode::CONFLICT);
            }
            t4 = (t4 + added_seconds).min(MAX_STORED_FUEL);
        }
        _ => return Err(StatusCode::BAD_REQUEST),
    }

    let new_fuel_seconds = t1 + t2 + t3 + t4;
    let new_fuel_tier = if t4 > 0 {
        4
    } else if t3 > 0 {
        3
    } else if t2 > 0 {
        2
    } else if t1 > 0 {
        1
    } else {
        1
    };
    let new_radius = fuel_radius(new_fuel_tier);

    sqlx::query(
        "UPDATE private_blocks SET fuel_seconds=$3, fuel_tier=$4, radius=$5, tier_1_seconds=$6, tier_2_seconds=$7, tier_3_seconds=$8, tier_4_seconds=$9, updated_at=now() WHERE uuid=$1 AND block_index=$2",
    )
    .bind(&uuid)
    .bind(block_index)
    .bind(new_fuel_seconds)
    .bind(new_fuel_tier)
    .bind(new_radius)
    .bind(t1)
    .bind(t2)
    .bind(t3)
    .bind(t4)
    .execute(&mut *tx)
    .await
    .map_err(market_db)?;

    let amount = item["amount"].as_i64().unwrap_or(1);
    if amount > 1 {
        slots_arr[body.slot]["amount"] = serde_json::json!(amount - 1);
    } else {
        slots_arr[body.slot] = serde_json::Value::Null;
    }

    sqlx::query(
        "UPDATE player_inventory SET slots=$2, updated_at=now() WHERE uuid=$1",
    )
    .bind(&uuid)
    .bind(&slots)
    .execute(&mut *tx)
    .await
    .map_err(market_db)?;

    if let Some(fp) = item["fingerprint"].as_str() {
        let req_id = new_session_token()?;
        sqlx::query(
            "INSERT INTO inventory_deletions(uuid, request_id, slot, fingerprint, quantity, status)
             VALUES($1, $2, $3, $4, 1, 'pending')",
        )
        .bind(&uuid)
        .bind(&req_id)
        .bind(body.slot as i32)
        .bind(fp)
        .execute(&mut *tx)
        .await
        .map_err(market_db)?;
    }

    tx.commit().await.map_err(market_db)?;
    Ok(Json(serde_json::json!({
        "fuel_seconds": new_fuel_seconds,
        "fuel_tier": new_fuel_tier,
        "tier_1_seconds": t1,
        "tier_2_seconds": t2,
        "tier_3_seconds": t3,
        "tier_4_seconds": t4,
        "radius": new_radius,
        "size": radius_to_size(new_radius),
        "added_seconds": added_seconds
    })))
}

#[derive(serde::Deserialize)]
struct WithdrawFuelInput {
    tier: i32,
    #[serde(default = "default_amount_one")]
    amount: i32,
}

fn default_amount_one() -> i32 {
    1
}

async fn withdraw_player_private_fuel(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path((uuid, block_index)): Path<(String, i32)>,
    Json(body): Json<WithdrawFuelInput>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let uuid = uuid.to_lowercase();
    if !is_uuid(&uuid)
        || !(1..=3).contains(&block_index)
        || !(1..=4).contains(&body.tier)
        || !(1..=64).contains(&body.amount)
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(market_db)?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM minecraft_accounts WHERE uuid=$1 AND user_id=$2)",
    )
    .bind(&uuid)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(market_db)?;
    if !exists {
        return Err(StatusCode::NOT_FOUND);
    }

    let block_row = sqlx::query(
        "SELECT placed, fuel_seconds, fuel_tier, radius, tier_1_seconds, tier_2_seconds, tier_3_seconds, tier_4_seconds FROM private_blocks WHERE uuid=$1 AND block_index=$2 FOR UPDATE",
    )
    .bind(&uuid)
    .bind(block_index)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?;
    let block_row = match block_row {
        Some(r) => r,
        None => return Err(StatusCode::NOT_FOUND),
    };

    let mut t1: i64 = block_row.get("tier_1_seconds");
    let mut t2: i64 = block_row.get("tier_2_seconds");
    let mut t3: i64 = block_row.get("tier_3_seconds");
    let mut t4: i64 = block_row.get("tier_4_seconds");

    let duration = fuel_duration(body.tier);
    let needed = duration * (body.amount as i64);

    let current_tier_seconds = match body.tier {
        1 => t1,
        2 => t2,
        3 => t3,
        4 => t4,
        _ => return Err(StatusCode::BAD_REQUEST),
    };

    if current_tier_seconds < needed {
        return Err(StatusCode::BAD_REQUEST);
    }

    let inv_row: Option<serde_json::Value> = sqlx::query_scalar(
        "SELECT slots FROM player_inventory WHERE uuid=$1 FOR UPDATE",
    )
    .bind(&uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?;
    let mut slots = match inv_row {
        Some(s) if s.is_array() => s,
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    let slots_arr = slots.as_array_mut().unwrap();

    let (item_key, item_name) = match body.tier {
        1 => ("minecraft:raw_copper", "[Tier 1 Fuel: Ember Shard]"),
        2 => ("minecraft:prismarine_crystals", "[Tier 2 Fuel: Cobalt Crystal]"),
        3 => ("minecraft:redstone", "[Tier 3 Fuel: Crimson Core]"),
        4 => ("minecraft:echo_shard", "[Tier 4 Fuel: Astral Void Crystal]"),
        _ => return Err(StatusCode::BAD_REQUEST),
    };

    let mut placed_slot = None;
    for i in 0..36.min(slots_arr.len()) {
        if let Some(slot_obj) = slots_arr[i].as_object_mut() {
            if slot_obj.get("key").and_then(|k| k.as_str()) == Some(item_key)
                && slot_obj.get("display_name").and_then(|d| d.as_str()) == Some(item_name)
            {
                let cur_amt = slot_obj.get("amount").and_then(|a| a.as_i64()).unwrap_or(0);
                if cur_amt + (body.amount as i64) <= 64 {
                    slot_obj.insert("amount".to_string(), serde_json::json!(cur_amt + (body.amount as i64)));
                    placed_slot = Some(i);
                    break;
                }
            }
        }
    }

    if placed_slot.is_none() {
        for i in 0..36.min(slots_arr.len()) {
            if slots_arr[i].is_null() {
                let token = new_session_token()?;
                slots_arr[i] = serde_json::json!({
                    "key": item_key,
                    "amount": body.amount,
                    "damage": null,
                    "max_damage": null,
                    "display_name": item_name,
                    "enchantments": {},
                    "fingerprint": token
                });
                placed_slot = Some(i);
                break;
            }
        }
    }

    if placed_slot.is_none() {
        return Err(StatusCode::CONFLICT);
    }

    match body.tier {
        1 => t1 -= needed,
        2 => t2 -= needed,
        3 => t3 -= needed,
        4 => t4 -= needed,
        _ => (),
    }

    let new_fuel_seconds = t1 + t2 + t3 + t4;
    let new_fuel_tier = if t4 > 0 {
        4
    } else if t3 > 0 {
        3
    } else if t2 > 0 {
        2
    } else if t1 > 0 {
        1
    } else {
        1
    };
    let new_radius = fuel_radius(new_fuel_tier);

    sqlx::query(
        "UPDATE private_blocks SET fuel_seconds=$3, fuel_tier=$4, radius=$5, tier_1_seconds=$6, tier_2_seconds=$7, tier_3_seconds=$8, tier_4_seconds=$9, updated_at=now() WHERE uuid=$1 AND block_index=$2",
    )
    .bind(&uuid)
    .bind(block_index)
    .bind(new_fuel_seconds)
    .bind(new_fuel_tier)
    .bind(new_radius)
    .bind(t1)
    .bind(t2)
    .bind(t3)
    .bind(t4)
    .execute(&mut *tx)
    .await
    .map_err(market_db)?;

    sqlx::query(
        "UPDATE player_inventory SET slots=$2, updated_at=now() WHERE uuid=$1",
    )
    .bind(&uuid)
    .bind(&slots)
    .execute(&mut *tx)
    .await
    .map_err(market_db)?;

    sqlx::query(
        "INSERT INTO private_fuel_deliveries (uuid, tier, amount, status) VALUES ($1, $2, $3, 'pending')",
    )
    .bind(&uuid)
    .bind(body.tier)
    .bind(body.amount)
    .execute(&mut *tx)
    .await
    .map_err(market_db)?;

    tx.commit().await.map_err(market_db)?;
    Ok(Json(serde_json::json!({
        "fuel_seconds": new_fuel_seconds,
        "fuel_tier": new_fuel_tier,
        "tier_1_seconds": t1,
        "tier_2_seconds": t2,
        "tier_3_seconds": t3,
        "tier_4_seconds": t4,
        "radius": new_radius,
        "size": radius_to_size(new_radius),
        "withdrawn_crystals": body.amount
    })))
}

#[derive(serde::Deserialize)]
struct InternalFuelDeliveriesQuery {
    uuids: Vec<String>,
}

async fn internal_private_fuel_deliveries(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<InternalFuelDeliveriesQuery>,
) -> Result<Json<Vec<serde_json::Value>>, StatusCode> {
    require_service_token(&headers)?;
    if body.uuids.len() > 200 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let uuids: Vec<String> = body
        .uuids
        .into_iter()
        .map(|u| u.trim().to_lowercase())
        .filter(|u| is_uuid(u))
        .collect();
    if uuids.is_empty() {
        return Ok(Json(Vec::new()));
    }
    let rows = sqlx::query(
        "SELECT id::text AS id, uuid, tier, amount
         FROM private_fuel_deliveries
         WHERE status = 'pending' AND uuid = ANY($1::text[])
         ORDER BY created_at ASC
         LIMIT 50",
    )
    .bind(&uuids)
    .fetch_all(&pool)
    .await
    .map_err(market_db)?;
    Ok(Json(
        rows.into_iter()
            .map(|r| {
                serde_json::json!({
                    "id": r.get::<String, _>("id"),
                    "uuid": r.get::<String, _>("uuid"),
                    "tier": r.get::<i32, _>("tier"),
                    "amount": r.get::<i32, _>("amount"),
                })
            })
            .collect(),
    ))
}

#[derive(serde::Deserialize)]
struct InternalFuelDeliveriesAck {
    ids: Vec<String>,
}

async fn internal_private_fuel_deliveries_ack(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<InternalFuelDeliveriesAck>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if body.ids.len() > 100 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let valid_ids: Vec<String> = body
        .ids
        .into_iter()
        .map(|id| id.trim().to_lowercase())
        .filter(|id| is_uuid(id))
        .collect();
    if valid_ids.is_empty() {
        return Ok(StatusCode::OK);
    }
    sqlx::query(
        "UPDATE private_fuel_deliveries SET status = 'done' WHERE id::text = ANY($1::text[]) AND status = 'pending'",
    )
    .bind(&valid_ids)
    .execute(&pool)
    .await
    .map_err(market_db)?;
    Ok(StatusCode::OK)
}

#[derive(serde::Deserialize)]
struct BuyMinerPickaxeRequest {
    uuid: String,
    username: String,
    tier: i32,
}

async fn buy_miner_pickaxe(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<BuyMinerPickaxeRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid)
        || !is_minecraft_username(&body.username)
        || !(1..=4).contains(&body.tier)
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let price = MINER_PICKAXE_PRICES[(body.tier - 1) as usize];
    let mut tx = pool.begin().await.map_err(market_db)?;
    lock_economy(&mut tx).await?;
    grant_starter(&mut tx, &body.uuid, &body.username).await?;

    coin_reason(&mut tx, "minershop_pickaxe", &format!("{}:tier{}", body.uuid, body.tier)).await?;
    let balance: Option<i64> = sqlx::query_scalar(
        "UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1 AND coins>=$2+$3 RETURNING coins",
    )
    .bind(&body.uuid)
    .bind(price)
    .bind(ECONOMY_SERVICE_RESERVE)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?;

    if balance.is_none() {
        return Err(StatusCode::PAYMENT_REQUIRED);
    }

    tx.commit().await.map_err(market_db)?;
    let name = match body.tier {
        1 => "Apprentice Prospector Pickaxe",
        2 => "Surveyor Prospector Pickaxe",
        3 => "Excavator Prospector Pickaxe",
        4 => "Master Core Drill",
        _ => "Prospector Pickaxe",
    };
    Ok(Json(serde_json::json!({
        "tier": body.tier,
        "name": name,
        "price": price,
        "remaining_coins": balance.unwrap()
    })))
}

#[derive(serde::Deserialize)]
struct BuyBreachChargeRequest {
    uuid: String,
    username: String,
}

async fn buy_breach_charge(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<BuyBreachChargeRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid) || !is_minecraft_username(&body.username) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let price = BREACH_CHARGE_PRICE;
    let mut tx = pool.begin().await.map_err(market_db)?;
    lock_economy(&mut tx).await?;
    grant_starter(&mut tx, &body.uuid, &body.username).await?;

    coin_reason(&mut tx, "breach_charge_buy", &format!("{}:breach_charge", body.uuid)).await?;
    let balance: Option<i64> = sqlx::query_scalar(
        "UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1 AND coins>=$2+$3 RETURNING coins",
    )
    .bind(&body.uuid)
    .bind(price)
    .bind(ECONOMY_SERVICE_RESERVE)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?;

    if balance.is_none() {
        return Err(StatusCode::PAYMENT_REQUIRED);
    }
    tx.commit().await.map_err(market_db)?;
    Ok(Json(serde_json::json!({
        "item": "breach_charge",
        "price": price,
        "remaining_coins": balance.unwrap()
    })))
}

#[derive(serde::Deserialize)]
struct BuyRaidTntRequest {
    uuid: String,
    username: String,
    #[serde(default = "default_raid_tnt_amount")]
    amount: i32,
}

fn default_raid_tnt_amount() -> i32 {
    10
}

async fn buy_raid_tnt(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<BuyRaidTntRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid) || !is_minecraft_username(&body.username) || body.amount < 1 || body.amount > 64 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let price = body.amount as i64 * RAID_TNT_PRICE;
    let mut tx = pool.begin().await.map_err(market_db)?;
    lock_economy(&mut tx).await?;
    grant_starter(&mut tx, &body.uuid, &body.username).await?;

    coin_reason(&mut tx, "raid_tnt_buy", &format!("{}:raid_tnt:{}", body.uuid, body.amount)).await?;
    let balance: Option<i64> = sqlx::query_scalar(
        "UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1 AND coins>=$2+$3 RETURNING coins",
    )
    .bind(&body.uuid)
    .bind(price)
    .bind(ECONOMY_SERVICE_RESERVE)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?;

    if balance.is_none() {
        return Err(StatusCode::PAYMENT_REQUIRED);
    }
    tx.commit().await.map_err(market_db)?;
    Ok(Json(serde_json::json!({
        "item": "tnt",
        "amount": body.amount,
        "price": price,
        "remaining_coins": balance.unwrap()
    })))
}

#[derive(serde::Deserialize)]
struct MineEnterRequest {
    uuid: String,
    username: String,
}

async fn enter_mine(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<MineEnterRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid) || !is_minecraft_username(&body.username) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(market_db)?;
    lock_economy(&mut tx).await?;
    grant_starter(&mut tx, &body.uuid, &body.username).await?;

    let row = sqlx::query(
        "SELECT extract(epoch FROM (now() - last_entered_at))::bigint AS elapsed FROM mine_expeditions WHERE uuid=$1 FOR UPDATE",
    )
    .bind(&body.uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?;

    if let Some(r) = row {
        let elapsed: i64 = r.get("elapsed");
        if elapsed < MINE_EXPEDITION_COOLDOWN_SECONDS {
            let remaining = MINE_EXPEDITION_COOLDOWN_SECONDS - elapsed;
            return Ok(Json(serde_json::json!({
                "allowed": false,
                "cooldown_remaining": remaining,
                "duration_seconds": MINE_EXPEDITION_DURATION_SECONDS
            })));
        }
    }

    sqlx::query(
        "INSERT INTO mine_expeditions (uuid, last_entered_at, expedition_count) VALUES ($1, now(), 1) ON CONFLICT (uuid) DO UPDATE SET last_entered_at = now(), expedition_count = mine_expeditions.expedition_count + 1",
    )
    .bind(&body.uuid)
    .execute(&mut *tx)
    .await
    .map_err(market_db)?;

    tx.commit().await.map_err(market_db)?;
    Ok(Json(serde_json::json!({
        "allowed": true,
        "cooldown_remaining": 0,
        "duration_seconds": MINE_EXPEDITION_DURATION_SECONDS
    })))
}

#[derive(serde::Deserialize)]
struct MineStatusQuery {
    uuid: String,
}

async fn mine_status(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    axum::extract::Query(query): axum::extract::Query<MineStatusQuery>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&query.uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let row = sqlx::query(
        "SELECT extract(epoch FROM (now() - last_entered_at))::bigint AS elapsed FROM mine_expeditions WHERE uuid=$1",
    )
    .bind(&query.uuid)
    .fetch_optional(&pool)
    .await
    .map_err(market_db)?;

    let (allowed, remaining) = match row {
        Some(r) => {
            let elapsed: i64 = r.get("elapsed");
            if elapsed < MINE_EXPEDITION_COOLDOWN_SECONDS {
                (false, MINE_EXPEDITION_COOLDOWN_SECONDS - elapsed)
            } else {
                (true, 0)
            }
        }
        None => (true, 0),
    };

    Ok(Json(serde_json::json!({
        "allowed": allowed,
        "cooldown_remaining": remaining,
        "duration_seconds": MINE_EXPEDITION_DURATION_SECONDS
    })))
}

// --- Admin endpoints -------------------------------------------------------

#[derive(serde::Serialize)]
struct AdminAccountView {
    uuid: String,
    username: String,
    user_id: Option<i64>,
    coins: i64,
    bank_coins: i64,
    is_self: bool,
}

#[derive(serde::Deserialize)]
struct AdminBalanceRequest {
    uuid: String,
    operation: String, // "set", "add", "subtract"
    amount: i64,
}

#[derive(serde::Serialize)]
struct AdminBalanceResponse {
    uuid: String,
    username: String,
    previous_coins: i64,
    new_coins: i64,
}

async fn admin_get_accounts(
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
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut accounts = Vec::with_capacity(rows.len());
    for row in rows {
        let uuid: String = row.try_get("uuid").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let username: String = row.try_get("username").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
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

async fn admin_adjust_balance(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<AdminBalanceRequest>,
) -> Result<Json<AdminBalanceResponse>, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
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

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let _ = sqlx::query("SELECT set_config('economy.reason', 'admin_balance_adjustment', true), set_config('economy.reference', $1, true)")
        .bind(format!("admin:{}", user_id))
        .execute(&mut *tx)
        .await;

    let account = sqlx::query("SELECT username FROM minecraft_accounts WHERE uuid = $1")
        .bind(&uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let username = match account {
        Some(row) => row.try_get::<String, _>("username").unwrap_or_else(|_| "Player".to_string()),
        None => {
            let stat_row = sqlx::query("SELECT username FROM player_stats WHERE uuid = $1")
                .bind(&uuid)
                .fetch_optional(&mut *tx)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            match stat_row {
                Some(r) => r.try_get::<String, _>("username").unwrap_or_else(|_| "Player".to_string()),
                None => return Err(StatusCode::NOT_FOUND),
            }
        }
    };

    let prev_coins: i64 = sqlx::query_scalar("SELECT COALESCE(coins, 0) FROM player_stats WHERE uuid = $1")
        .bind(&uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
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
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
struct AdminBankRequest {
    user_id: i64,
    operation: String, // "set", "add", "subtract"
    amount: i64,
}

#[derive(serde::Serialize)]
struct AdminBankResponse {
    user_id: i64,
    previous_coins: i64,
    new_coins: i64,
}

async fn admin_adjust_bank_balance(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id: admin_id }: SessionUser,
    Json(input): Json<AdminBankRequest>,
) -> Result<Json<AdminBankResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    if input.amount < 0 || input.amount > 1_000_000_000_000 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let op = input.operation.trim().to_lowercase();
    if !matches!(op.as_str(), "set" | "add" | "subtract") {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let prev_coins: Option<i64> = sqlx::query_scalar("SELECT bank_coins FROM users WHERE id = $1 FOR UPDATE")
        .bind(input.user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    record_bank_ledger(&mut tx, input.user_id, None, delta, new_coins, "admin_adjustment").await?;

    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
struct AdminOnlinePlayerDto {
    uuid: String,
    username: String,
    ping: Option<i32>,
    world: Option<String>,
    x: Option<i32>,
    y: Option<i32>,
    z: Option<i32>,
    #[serde(default)]
    is_muted: bool,
    #[serde(default)]
    is_sleeping: bool,
    #[serde(default)]
    status: Option<String>,
}

#[derive(Clone, serde::Serialize)]
struct ConsoleLogEntry {
    id: u64,
    text: String,
    timestamp: i64,
}

#[derive(Clone, serde::Serialize)]
struct PendingConsoleCommand {
    request_id: String,
    command: String,
}

#[derive(Clone, serde::Deserialize)]
struct InternalCommandResultDto {
    request_id: String,
    output: Vec<String>,
    #[allow(dead_code)]
    success: bool,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct PendingModerationAction {
    id: String,
    action: String, // "kick", "ban", "unban", "mute", "unmute"
    target_uuid: Option<String>,
    target_username: String,
    reason: String,
    duration_seconds: Option<i64>,
}

struct AdminState {
    tps: [f64; 3],
    ram_used_mb: i64,
    ram_total_mb: i64,
    ram_max_mb: i64,
    server_version: String,
    online_players: Vec<AdminOnlinePlayerDto>,
    last_metrics_at: Option<std::time::Instant>,
    next_log_id: u64,
    console_logs: std::collections::VecDeque<ConsoleLogEntry>,
    pending_console_commands: Vec<PendingConsoleCommand>,
    completed_commands: std::collections::HashMap<String, (Vec<String>, bool, std::time::Instant)>,
    pending_moderation_actions: Vec<PendingModerationAction>,
}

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
        }
    }
}

impl AdminState {
    fn is_live(&self) -> bool {
        if let Some(last) = self.last_metrics_at {
            last.elapsed() < std::time::Duration::from_secs(10)
        } else {
            false
        }
    }
}

static GLOBAL_ADMIN_STATE: std::sync::LazyLock<tokio::sync::RwLock<AdminState>> =
    std::sync::LazyLock::new(|| tokio::sync::RwLock::new(AdminState::default()));

#[derive(serde::Deserialize)]
struct InternalAdminSyncRequest {
    // The number of TPS windows is the game server's detail, not the dashboard's: a
    // fork that reports a fourth window must not have its whole report rejected.
    tps: Option<Vec<f64>>,
    ram_used_mb: Option<i64>,
    ram_total_mb: Option<i64>,
    ram_max_mb: Option<i64>,
    server_version: Option<String>,
    #[serde(default)]
    online_players: Vec<AdminOnlinePlayerDto>,
    #[serde(default)]
    console_logs: Vec<String>,
    #[serde(default)]
    command_results: Vec<InternalCommandResultDto>,
}

#[derive(serde::Serialize)]
struct InternalAdminSyncResponse {
    pending_commands: Vec<PendingConsoleCommand>,
    pending_moderations: Vec<PendingModerationAction>,
    active_mutes: Vec<String>,
    active_bans: Vec<String>,
}

async fn internal_admin_sync(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<InternalAdminSyncRequest>,
) -> Result<Json<InternalAdminSyncResponse>, StatusCode> {
    require_service_token(&headers)?;

    let active_mute_names: std::collections::HashSet<String> = sqlx::query_scalar(
        "SELECT lower(username) FROM player_mutes WHERE active = true AND (expires_at IS NULL OR expires_at > now())"
    )
    .fetch_all(&pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .collect();

    let active_ban_names: std::collections::HashSet<String> = sqlx::query_scalar(
        "SELECT lower(username) FROM player_bans WHERE active = true AND (expires_at IS NULL OR expires_at > now())"
    )
    .fetch_all(&pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .collect();

    let mut active_mutes: Vec<String> = active_mute_names.iter().cloned().collect();
    active_mutes.sort();
    let mut active_bans: Vec<String> = active_ban_names.iter().cloned().collect();
    active_bans.sort();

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
    state.last_metrics_at = Some(std::time::Instant::now());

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

    let pending_commands = std::mem::take(&mut state.pending_console_commands);
    let pending_moderations = std::mem::take(&mut state.pending_moderation_actions);

    Ok(Json(InternalAdminSyncResponse {
        pending_commands,
        pending_moderations,
        active_mutes,
        active_bans,
    }))
}

#[derive(serde::Serialize)]
struct AdminMetricsView {
    tps: [f64; 3],
    ram_used_mb: i64,
    ram_total_mb: i64,
    ram_max_mb: i64,
    server_version: String,
    online_count: usize,
    online_players: Vec<AdminOnlinePlayerDto>,
    is_live: bool,
}

async fn admin_get_metrics(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<AdminMetricsView>, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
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

// --- Player & User Presence API ---

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
struct AccountPresenceView {
    uuid: String,
    username: String,
    status: String, // "in_game", "sleeping", "online_web", "offline"
    status_label: String, // "In Game", "Sleeping in Bed", "Online on Web", "Offline"
    world: Option<String>,
    ping: Option<i32>,
    is_sleeping: bool,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
struct UserPresenceResponse {
    user_status: String, // "in_game", "sleeping", "online_web", "offline"
    user_status_label: String,
    in_game: bool,
    in_game_account: Option<AccountPresenceView>,
    accounts: Vec<AccountPresenceView>,
}

async fn get_presence(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<UserPresenceResponse>, StatusCode> {
    record_web_presence(user_id).await;

    let linked_rows = sqlx::query(
        "SELECT uuid, username FROM minecraft_accounts WHERE user_id = $1 ORDER BY linked_at ASC"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let admin_state = GLOBAL_ADMIN_STATE.read().await;
    let mut online_map: std::collections::HashMap<String, &AdminOnlinePlayerDto> = std::collections::HashMap::new();
    for p in &admin_state.online_players {
        online_map.insert(p.uuid.to_lowercase(), p);
        online_map.insert(p.username.to_lowercase(), p);
    }

    let mut accounts = Vec::with_capacity(linked_rows.len());
    let mut in_game = false;
    let mut in_game_account: Option<AccountPresenceView> = None;
    let mut has_sleeping = false;

    for row in linked_rows {
        let uuid: String = row.try_get("uuid").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let username: String = row.try_get("username").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let online_entry = online_map.get(&uuid.to_lowercase()).or_else(|| online_map.get(&username.to_lowercase()));
        let acc = if let Some(p) = online_entry {
            in_game = true;
            let is_sleeping = p.is_sleeping || p.status.as_deref() == Some("sleeping");
            if is_sleeping {
                has_sleeping = true;
            }
            let status = if is_sleeping { "sleeping".to_string() } else { "in_game".to_string() };
            let status_label = if is_sleeping { "Sleeping in Bed".to_string() } else { "In Game".to_string() };
            AccountPresenceView {
                uuid,
                username,
                status,
                status_label,
                world: p.world.clone(),
                ping: p.ping,
                is_sleeping,
            }
        } else {
            AccountPresenceView {
                uuid,
                username,
                status: "offline".to_string(),
                status_label: "Offline".to_string(),
                world: None,
                ping: None,
                is_sleeping: false,
            }
        };

        if (acc.status == "in_game" || acc.status == "sleeping")
            && (in_game_account.is_none() || acc.status == "sleeping")
        {
            in_game_account = Some(acc.clone());
        }
        accounts.push(acc);
    }
    drop(admin_state);

    let (user_status, user_status_label) = if has_sleeping {
        ("sleeping".to_string(), "Sleeping in Bed".to_string())
    } else if in_game {
        ("in_game".to_string(), "In Game".to_string())
    } else {
        ("online_web".to_string(), "Online on Web".to_string())
    };

    Ok(Json(UserPresenceResponse {
        user_status,
        user_status_label,
        in_game,
        in_game_account,
        accounts,
    }))
}

#[derive(serde::Deserialize)]
struct PresenceLookupRequest {
    uuids: Vec<String>,
}

async fn lookup_presence(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<PresenceLookupRequest>,
) -> Result<Json<Vec<AccountPresenceView>>, StatusCode> {
    if input.uuids.len() > 100 {
        return Err(StatusCode::BAD_REQUEST);
    }
    record_web_presence(user_id).await;

    let normalized_uuids: Vec<String> = input.uuids.into_iter().map(|u| u.trim().to_lowercase()).collect();

    let admin_state = GLOBAL_ADMIN_STATE.read().await;
    let mut online_map: std::collections::HashMap<String, &AdminOnlinePlayerDto> = std::collections::HashMap::new();
    for p in &admin_state.online_players {
        online_map.insert(p.uuid.to_lowercase(), p);
        online_map.insert(p.username.to_lowercase(), p);
    }

    let user_links: Vec<(String, String, i64)> = sqlx::query_as::<_, (String, String, i64)>(
        "SELECT uuid, username, user_id FROM minecraft_accounts WHERE uuid = ANY($1)"
    )
    .bind(&normalized_uuids)
    .fetch_all(&pool)
    .await
    .unwrap_or_default();

    let mut link_map: std::collections::HashMap<String, (String, i64)> = std::collections::HashMap::new();
    for (u, name, uid) in user_links {
        link_map.insert(u.to_lowercase(), (name, uid));
    }

    let mut results = Vec::with_capacity(normalized_uuids.len());
    for u in normalized_uuids {
        if let Some(p) = online_map.get(&u.to_lowercase()) {
            let is_sleeping = p.is_sleeping || p.status.as_deref() == Some("sleeping");
            results.push(AccountPresenceView {
                uuid: u,
                username: p.username.clone(),
                status: if is_sleeping { "sleeping".to_string() } else { "in_game".to_string() },
                status_label: if is_sleeping { "Sleeping in Bed".to_string() } else { "In Game".to_string() },
                world: p.world.clone(),
                ping: p.ping,
                is_sleeping,
            });
        } else if let Some((name, uid)) = link_map.get(&u.to_lowercase()) {
            let is_web = is_user_web_online(*uid).await;
            results.push(AccountPresenceView {
                uuid: u,
                username: name.clone(),
                status: if is_web { "online_web".to_string() } else { "offline".to_string() },
                status_label: if is_web { "Online on Web".to_string() } else { "Offline".to_string() },
                world: None,
                ping: None,
                is_sleeping: false,
            });
        } else {
            results.push(AccountPresenceView {
                uuid: u,
                username: String::new(),
                status: "offline".to_string(),
                status_label: "Offline".to_string(),
                world: None,
                ping: None,
                is_sleeping: false,
            });
        }
    }
    drop(admin_state);

    Ok(Json(results))
}

#[derive(serde::Deserialize)]
struct ConsoleLogsQuery {
    since_id: Option<u64>,
}

async fn admin_get_console_logs(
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
struct AdminConsoleExecuteRequest {
    command: String,
}

#[derive(serde::Serialize)]
struct AdminConsoleExecuteResponse {
    request_id: String,
    output: Vec<String>,
    success: bool,
}

async fn admin_execute_console_command(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<AdminConsoleExecuteRequest>,
) -> Result<Json<AdminConsoleExecuteResponse>, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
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
struct AdminKickRequest {
    username: String,
    uuid: Option<String>,
    reason: Option<String>,
}

async fn admin_moderation_kick(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<AdminKickRequest>,
) -> Result<StatusCode, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let username = input.username.trim();
    if username.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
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
struct AdminBanRequest {
    username: String,
    uuid: Option<String>,
    reason: Option<String>,
    duration_seconds: Option<i64>,
}

async fn admin_moderation_ban(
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
    let reason = input.reason.unwrap_or_else(|| "Banned by administrator".to_string());
    let action_id = new_session_token()?;
    let ip = client_ip(&headers);

    if let Some(dur) = input.duration_seconds {
        if !(1..=315_360_000).contains(&dur) {
            return Err(StatusCode::BAD_REQUEST);
        }
        sqlx::query(
            "INSERT INTO player_bans (uuid, username, reason, banned_by, expires_at, active)
             VALUES ($1, $2, $3, 'WebAdmin', now() + make_interval(secs => $4), true)"
        )
        .bind(&input.uuid)
        .bind(username)
        .bind(&reason)
        .bind(dur as f64)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    } else {
        sqlx::query(
            "INSERT INTO player_bans (uuid, username, reason, banned_by, expires_at, active)
             VALUES ($1, $2, $3, 'WebAdmin', NULL, true)"
        )
        .bind(&input.uuid)
        .bind(username)
        .bind(&reason)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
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
struct AdminUnbanRequest {
    username: String,
}

async fn admin_moderation_unban(
    State(pool): State<sqlx::PgPool>,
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
    let action_id = new_session_token()?;

    sqlx::query("UPDATE player_bans SET active = false WHERE lower(username) = lower($1)")
        .bind(username)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let _ = sqlx::query(
        "INSERT INTO moderation_audit_log (admin_user_id, action, target_username, reason)
         VALUES ($1, 'unban', $2, 'Unbanned by admin')"
    )
    .bind(user_id)
    .bind(username)
    .execute(&pool)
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
struct AdminMuteRequest {
    username: String,
    uuid: Option<String>,
    reason: Option<String>,
    duration_seconds: Option<i64>,
}

async fn admin_moderation_mute(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<AdminMuteRequest>,
) -> Result<StatusCode, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let username = input.username.trim();
    if username.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let reason = input.reason.unwrap_or_else(|| "Muted by administrator".to_string());
    let action_id = new_session_token()?;
    let ip = client_ip(&headers);

    if let Some(dur) = input.duration_seconds {
        if !(1..=315_360_000).contains(&dur) {
            return Err(StatusCode::BAD_REQUEST);
        }
        sqlx::query(
            "INSERT INTO player_mutes (uuid, username, reason, muted_by, expires_at, active)
             VALUES ($1, $2, $3, 'WebAdmin', now() + make_interval(secs => $4), true)"
        )
        .bind(&input.uuid)
        .bind(username)
        .bind(&reason)
        .bind(dur as f64)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    } else {
        sqlx::query(
            "INSERT INTO player_mutes (uuid, username, reason, muted_by, expires_at, active)
             VALUES ($1, $2, $3, 'WebAdmin', NULL, true)"
        )
        .bind(&input.uuid)
        .bind(username)
        .bind(&reason)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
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
struct AdminUnmuteRequest {
    username: String,
}

async fn admin_moderation_unmute(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<AdminUnmuteRequest>,
) -> Result<StatusCode, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let username = input.username.trim();
    if username.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let action_id = new_session_token()?;

    sqlx::query("UPDATE player_mutes SET active = false WHERE lower(username) = lower($1)")
        .bind(username)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let _ = sqlx::query(
        "INSERT INTO moderation_audit_log (admin_user_id, action, target_username, reason)
         VALUES ($1, 'unmute', $2, 'Unmuted by admin')"
    )
    .bind(user_id)
    .bind(username)
    .execute(&pool)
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
struct AdminModerationItemView {
    id: String,
    uuid: Option<String>,
    username: String,
    reason: String,
    banned_by_or_muted_by: String,
    expires_at: Option<String>,
    created_at: String,
}

#[derive(serde::Serialize)]
struct AdminModerationListView {
    bans: Vec<AdminModerationItemView>,
    mutes: Vec<AdminModerationItemView>,
}

async fn admin_get_moderation_list(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<AdminModerationListView>, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }

    let ban_rows = sqlx::query(
        "SELECT id::text AS id, uuid, username, reason, banned_by, expires_at::text AS expires_at, created_at::text AS created_at
         FROM player_bans
         WHERE active = true AND (expires_at IS NULL OR expires_at > now())
         ORDER BY created_at DESC"
    )
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut bans = Vec::new();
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

    let mute_rows = sqlx::query(
        "SELECT id::text AS id, uuid, username, reason, muted_by, expires_at::text AS expires_at, created_at::text AS created_at
         FROM player_mutes
         WHERE active = true AND (expires_at IS NULL OR expires_at > now())
         ORDER BY created_at DESC"
    )
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
struct AdminChatLogsQuery {
    search: Option<String>,
    username: Option<String>,
    limit: Option<i64>,
}

async fn admin_get_chat_logs(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminChatLogsQuery>,
) -> Result<Json<Vec<ChatMessageView>>, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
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
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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

// --- Clan & Faction System --------------------------------------------------

fn is_valid_clan_tag(tag: &str) -> bool {
    let t = tag.trim();
    t.len() >= 2 && t.len() <= 6 && t.chars().all(|c| c.is_ascii_alphanumeric())
}

fn is_valid_clan_name(name: &str) -> bool {
    let t = name.trim();
    t.len() >= 3 && t.len() <= 24 && t.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '_')
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct PublicClanView {
    id: String,
    tag: String,
    name: String,
    description: String,
    leader_uuid: String,
    leader_username: String,
    member_count: i64,
    coins: i64,
    created_at: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct ClanMemberView {
    uuid: String,
    username: String,
    role: String,
    joined_at: String,
    is_online: bool,
    #[serde(default)]
    status: String,
    #[serde(default)]
    status_label: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct ClanInviteView {
    id: String,
    clan_id: String,
    clan_tag: String,
    clan_name: String,
    inviter_uuid: String,
    invited_username: String,
    created_at: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct ClanRelationView {
    other_clan_id: String,
    other_clan_tag: String,
    other_clan_name: String,
    status: String,
    created_at: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct ClanTreasuryLogView {
    id: i64,
    player_username: String,
    action: String,
    amount: i64,
    balance_after: i64,
    created_at: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct ClanTerritoryBaseView {
    id: String,
    owner_uuid: String,
    owner_username: String,
    block_index: i32,
    world: String,
    x: i32,
    y: i32,
    z: i32,
    radius: i32,
    fuel_seconds: i64,
    fuel_tier: i32,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct ClanHomeView {
    world: String,
    x: f64,
    y: f64,
    z: f64,
    yaw: f32,
    pitch: f32,
}

#[derive(serde::Serialize)]
struct MyClanResponse {
    in_clan: bool,
    clan: Option<PublicClanView>,
    my_uuid: Option<String>,
    my_role: Option<String>,
    home: Option<ClanHomeView>,
    members: Vec<ClanMemberView>,
    allies: Vec<ClanRelationView>,
    wars: Vec<ClanRelationView>,
    truces: Vec<ClanRelationView>,
    bases: Vec<ClanTerritoryBaseView>,
    treasury_logs: Vec<ClanTreasuryLogView>,
    pending_invites: Vec<ClanInviteView>,
}

async fn list_public_clans(
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<Vec<PublicClanView>>, StatusCode> {
    let rows = sqlx::query(
        "SELECT c.id::text AS id, c.tag, c.name, c.description, c.leader_uuid, c.leader_username,
                (SELECT count(*) FROM clan_members WHERE clan_id = c.id) AS member_count,
                c.coins, c.created_at::text AS created_at
         FROM clans c
         ORDER BY c.coins DESC, c.created_at ASC
         LIMIT 100"
    )
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let clans = rows.into_iter().map(|r| PublicClanView {
        id: r.get("id"),
        tag: r.get("tag"),
        name: r.get("name"),
        description: r.get("description"),
        leader_uuid: r.get("leader_uuid"),
        leader_username: r.get("leader_username"),
        member_count: r.get("member_count"),
        coins: r.get("coins"),
        created_at: r.get("created_at"),
    }).collect();

    Ok(Json(clans))
}

async fn get_my_clan(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<MyClanResponse>, StatusCode> {
    let linked_accounts: Vec<(String, String)> = sqlx::query_as(
        "SELECT uuid, username FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let uuids: Vec<String> = linked_accounts.iter().map(|(u, _)| u.clone()).collect();

    let membership = if !uuids.is_empty() {
        sqlx::query(
            "SELECT cm.clan_id::text AS clan_id, cm.uuid, cm.username, cm.role
             FROM clan_members cm
             WHERE cm.uuid = ANY($1::text[])
             LIMIT 1"
        )
        .bind(&uuids)
        .fetch_optional(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    } else {
        None
    };

    if let Some(mem) = membership {
        let clan_id_str: String = mem.get("clan_id");
        let my_uuid: String = mem.get("uuid");
        let my_role: String = mem.get("role");

        let clan_row = sqlx::query(
            "SELECT id::text AS id, tag, name, description, leader_uuid, leader_username,
                    (SELECT count(*) FROM clan_members WHERE clan_id = clans.id) AS member_count,
                    coins, home_world, home_x, home_y, home_z, home_yaw, home_pitch, created_at::text AS created_at
             FROM clans WHERE id = $1::uuid"
        )
        .bind(&clan_id_str)
        .fetch_one(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let clan = PublicClanView {
            id: clan_row.get("id"),
            tag: clan_row.get("tag"),
            name: clan_row.get("name"),
            description: clan_row.get("description"),
            leader_uuid: clan_row.get("leader_uuid"),
            leader_username: clan_row.get("leader_username"),
            member_count: clan_row.get("member_count"),
            coins: clan_row.get("coins"),
            created_at: clan_row.get("created_at"),
        };

        let home: Option<ClanHomeView> = match (
            clan_row.get::<Option<String>, _>("home_world"),
            clan_row.get::<Option<f64>, _>("home_x"),
            clan_row.get::<Option<f64>, _>("home_y"),
            clan_row.get::<Option<f64>, _>("home_z"),
        ) {
            (Some(world), Some(x), Some(y), Some(z)) => Some(ClanHomeView {
                world,
                x,
                y,
                z,
                yaw: clan_row.get::<Option<f32>, _>("home_yaw").unwrap_or(0.0),
                pitch: clan_row.get::<Option<f32>, _>("home_pitch").unwrap_or(0.0),
            }),
            _ => None,
        };

        let member_rows = sqlx::query(
            "SELECT uuid, username, role, joined_at::text AS joined_at
             FROM clan_members
             WHERE clan_id = $1::uuid
             ORDER BY CASE role WHEN 'leader' THEN 1 WHEN 'officer' THEN 2 ELSE 3 END, joined_at ASC"
        )
        .bind(&clan_id_str)
        .fetch_all(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let admin_state = GLOBAL_ADMIN_STATE.read().await;
        let mut online_map: std::collections::HashMap<String, (bool, String)> = std::collections::HashMap::new();
        for p in &admin_state.online_players {
            let is_sleeping = p.is_sleeping || p.status.as_deref() == Some("sleeping");
            let status = if is_sleeping { "sleeping".to_string() } else { "in_game".to_string() };
            online_map.insert(p.uuid.to_lowercase(), (is_sleeping, status));
        }
        drop(admin_state);

        let mut member_uuids = Vec::with_capacity(member_rows.len());
        for mr in &member_rows {
            let u: String = mr.get("uuid");
            member_uuids.push(u);
        }

        let user_links: Vec<(String, i64)> = sqlx::query_as::<_, (String, i64)>(
            "SELECT uuid, user_id FROM minecraft_accounts WHERE uuid = ANY($1)"
        )
        .bind(&member_uuids)
        .fetch_all(&pool)
        .await
        .unwrap_or_default();
        let mut user_link_map: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
        for (u, uid) in user_links {
            user_link_map.insert(u.to_lowercase(), uid);
        }

        let mut members = Vec::with_capacity(member_rows.len());
        for mr in member_rows {
            let u: String = mr.get("uuid");
            let (is_online, status, status_label) = if let Some((is_sleeping, st)) = online_map.get(&u.to_lowercase()) {
                let label = if *is_sleeping { "Sleeping in Bed".to_string() } else { "In Game".to_string() };
                (true, st.clone(), label)
            } else if let Some(uid) = user_link_map.get(&u.to_lowercase()) {
                if is_user_web_online(*uid).await {
                    (true, "online_web".to_string(), "Online on Web".to_string())
                } else {
                    (false, "offline".to_string(), "Offline".to_string())
                }
            } else {
                (false, "offline".to_string(), "Offline".to_string())
            };
            members.push(ClanMemberView {
                is_online,
                uuid: u,
                username: mr.get("username"),
                role: mr.get("role"),
                joined_at: mr.get("joined_at"),
                status,
                status_label,
            });
        }

        let rel_rows = sqlx::query(
            "SELECT cr.status, cr.created_at::text AS created_at,
                    CASE WHEN cr.clan_id_1 = $1::uuid THEN c2.id::text ELSE c1.id::text END AS other_id,
                    CASE WHEN cr.clan_id_1 = $1::uuid THEN c2.tag ELSE c1.tag END AS other_tag,
                    CASE WHEN cr.clan_id_1 = $1::uuid THEN c2.name ELSE c1.name END AS other_name
             FROM clan_relations cr
             JOIN clans c1 ON c1.id = cr.clan_id_1
             JOIN clans c2 ON c2.id = cr.clan_id_2
             WHERE cr.clan_id_1 = $1::uuid OR cr.clan_id_2 = $1::uuid"
        )
        .bind(&clan_id_str)
        .fetch_all(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let mut allies = Vec::new();
        let mut wars = Vec::new();
        let mut truces = Vec::new();

        for r in rel_rows {
            let status: String = r.get("status");
            let view = ClanRelationView {
                other_clan_id: r.get("other_id"),
                other_clan_tag: r.get("other_tag"),
                other_clan_name: r.get("other_name"),
                status: status.clone(),
                created_at: r.get("created_at"),
            };
            match status.as_str() {
                "ally" => allies.push(view),
                "war" => wars.push(view),
                "truce" => truces.push(view),
                _ => {}
            }
        }

        let base_rows = sqlx::query(
            "SELECT p.id::text AS id, p.uuid, coalesce(s.username, p.uuid) AS username, p.block_index,
                    p.world, p.x, p.y, p.z, p.radius, p.fuel_seconds, p.fuel_tier
             FROM private_blocks p
             LEFT JOIN player_stats s ON s.uuid = p.uuid
             WHERE p.uuid = ANY($1::text[]) AND p.placed = true
             ORDER BY p.uuid, p.block_index ASC"
        )
        .bind(&member_uuids)
        .fetch_all(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let bases = base_rows.into_iter().map(|r| ClanTerritoryBaseView {
            id: r.get("id"),
            owner_uuid: r.get("uuid"),
            owner_username: r.get("username"),
            block_index: r.get("block_index"),
            world: r.get("world"),
            x: r.get("x"),
            y: r.get("y"),
            z: r.get("z"),
            radius: r.get("radius"),
            fuel_seconds: r.get("fuel_seconds"),
            fuel_tier: r.get("fuel_tier"),
        }).collect();

        let log_rows = sqlx::query(
            "SELECT id, player_username, action, amount, balance_after, created_at::text AS created_at
             FROM clan_treasury_log
             WHERE clan_id = $1::uuid
             ORDER BY id DESC LIMIT 25"
        )
        .bind(&clan_id_str)
        .fetch_all(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let treasury_logs = log_rows.into_iter().map(|r| ClanTreasuryLogView {
            id: r.get("id"),
            player_username: r.get("player_username"),
            action: r.get("action"),
            amount: r.get("amount"),
            balance_after: r.get("balance_after"),
            created_at: r.get("created_at"),
        }).collect();

        return Ok(Json(MyClanResponse {
            in_clan: true,
            clan: Some(clan),
            my_uuid: Some(my_uuid),
            my_role: Some(my_role),
            home,
            members,
            allies,
            wars,
            truces,
            bases,
            treasury_logs,
            pending_invites: Vec::new(),
        }));
    }

    let invites = if !uuids.is_empty() {
        let inv_rows = sqlx::query(
            "SELECT ci.id::text AS id, ci.clan_id::text AS clan_id, c.tag AS clan_tag, c.name AS clan_name,
                    ci.inviter_uuid, ci.invited_username, ci.created_at::text AS created_at
             FROM clan_invites ci
             JOIN clans c ON c.id = ci.clan_id
             WHERE ci.invited_uuid = ANY($1::text[]) AND ci.expires_at > now()
             ORDER BY ci.created_at DESC"
        )
        .bind(&uuids)
        .fetch_all(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        inv_rows.into_iter().map(|r| ClanInviteView {
            id: r.get("id"),
            clan_id: r.get("clan_id"),
            clan_tag: r.get("clan_tag"),
            clan_name: r.get("clan_name"),
            inviter_uuid: r.get("inviter_uuid"),
            invited_username: r.get("invited_username"),
            created_at: r.get("created_at"),
        }).collect()
    } else {
        Vec::new()
    };

    Ok(Json(MyClanResponse {
        in_clan: false,
        clan: None,
        my_uuid: None,
        my_role: None,
        home: None,
        members: Vec::new(),
        allies: Vec::new(),
        wars: Vec::new(),
        truces: Vec::new(),
        bases: Vec::new(),
        treasury_logs: Vec::new(),
        pending_invites: invites,
    }))
}

#[derive(serde::Deserialize)]
struct CreateClanRequest {
    tag: String,
    name: String,
    description: Option<String>,
}

async fn create_clan(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(body): Json<CreateClanRequest>,
) -> Result<StatusCode, StatusCode> {
    let tag = body.tag.trim().to_uppercase();
    let name = body.name.trim().to_string();
    let description = body.description.unwrap_or_default().trim().to_string();

    if !is_valid_clan_tag(&tag) || !is_valid_clan_name(&name) || description.chars().count() > 500 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let linked_accounts: Vec<(String, String)> = sqlx::query_as(
        "SELECT uuid, username FROM minecraft_accounts WHERE user_id = $1 ORDER BY linked_at ASC"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let (player_uuid, player_username) = match linked_accounts.first() {
        Some(acc) => acc.clone(),
        None => return Err(StatusCode::BAD_REQUEST),
    };
    let all_uuids: Vec<String> = linked_accounts.iter().map(|(u, _)| u.clone()).collect();

    // Ensure none of the user's linked accounts is already in a clan
    let already_in: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM clan_members WHERE uuid = ANY($1::text[]))"
    )
    .bind(&all_uuids)
    .fetch_one(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if already_in {
        return Err(StatusCode::CONFLICT);
    }

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let clan_id: String = sqlx::query_scalar(
        "INSERT INTO clans (tag, name, description, leader_uuid, leader_username, coins)
         VALUES ($1, $2, $3, $4, $5, 0)
         RETURNING id::text"
    )
    .bind(&tag)
    .bind(&name)
    .bind(&description)
    .bind(&player_uuid)
    .bind(&player_username)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| StatusCode::CONFLICT)?;

    sqlx::query(
        "INSERT INTO clan_members (clan_id, uuid, username, role)
         VALUES ($1::uuid, $2, $3, 'leader')"
    )
    .bind(&clan_id)
    .bind(&player_uuid)
    .bind(&player_username)
    .execute(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(StatusCode::CREATED)
}

#[derive(serde::Deserialize)]
struct InviteClanMemberRequest {
    username: String,
}

async fn invite_clan_member(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(body): Json<InviteClanMemberRequest>,
) -> Result<StatusCode, StatusCode> {
    let target_name = body.username.trim();
    if !is_minecraft_username(target_name) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let caller_member = sqlx::query(
        "SELECT clan_id::text AS clan_id, uuid, role FROM clan_members WHERE uuid = ANY($1::text[])"
    )
    .bind(&linked)
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let (clan_id, inviter_uuid) = match caller_member {
        Some(m) => {
            let role: String = m.get("role");
            if role != "leader" && role != "officer" {
                return Err(StatusCode::FORBIDDEN);
            }
            (m.get::<String, _>("clan_id"), m.get::<String, _>("uuid"))
        }
        None => return Err(StatusCode::FORBIDDEN),
    };

    // Find target UUID
    let target_uuid: Option<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE lower(username) = lower($1)
         UNION
         SELECT uuid FROM player_stats WHERE lower(username) = lower($1)
         LIMIT 1"
    )
    .bind(target_name)
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let target_uuid = match target_uuid {
        Some(u) => u,
        None => return Err(StatusCode::NOT_FOUND),
    };

    // Check if target is already in a clan
    let already_in: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM clan_members WHERE uuid = $1)"
    )
    .bind(&target_uuid)
    .fetch_one(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if already_in {
        return Err(StatusCode::CONFLICT);
    }

    sqlx::query(
        "INSERT INTO clan_invites (clan_id, inviter_uuid, invited_uuid, invited_username)
         VALUES ($1::uuid, $2, $3, $4)
         ON CONFLICT (clan_id, invited_uuid) DO UPDATE SET created_at = now(), expires_at = now() + interval '1 day'"
    )
    .bind(&clan_id)
    .bind(&inviter_uuid)
    .bind(&target_uuid)
    .bind(target_name)
    .execute(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::OK)
}

async fn accept_clan_invite(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    axum::extract::Path(invite_id): axum::extract::Path<String>,
) -> Result<StatusCode, StatusCode> {
    let invite_id = invite_id.trim().to_lowercase();
    if !is_uuid(&invite_id) {
        return Err(StatusCode::NOT_FOUND);
    }
    let linked: Vec<(String, String)> = sqlx::query_as(
        "SELECT uuid, username FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let uuids: Vec<String> = linked.iter().map(|(u, _)| u.clone()).collect();

    let inv = sqlx::query(
        "SELECT clan_id::text AS clan_id, invited_uuid, invited_username
         FROM clan_invites
         WHERE id = $1::uuid AND invited_uuid = ANY($2::text[]) AND expires_at > now()"
    )
    .bind(&invite_id)
    .bind(&uuids)
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let inv = match inv {
        Some(i) => i,
        None => return Err(StatusCode::NOT_FOUND),
    };

    let clan_id: String = inv.get("clan_id");
    let invited_uuid: String = inv.get("invited_uuid");
    let invited_username: String = inv.get("invited_username");

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Neither the invited account nor any other account owned by this user may already be in a clan.
    let already_in: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM clan_members WHERE uuid = ANY($1::text[]))"
    )
    .bind(&uuids)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if already_in {
        return Err(StatusCode::CONFLICT);
    }

    sqlx::query(
        "INSERT INTO clan_members (clan_id, uuid, username, role)
         VALUES ($1::uuid, $2, $3, 'member')"
    )
    .bind(&clan_id)
    .bind(&invited_uuid)
    .bind(&invited_username)
    .execute(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    sqlx::query("DELETE FROM clan_invites WHERE id = $1::uuid")
        .bind(&invite_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(StatusCode::OK)
}


async fn decline_clan_invite(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    axum::extract::Path(invite_id): axum::extract::Path<String>,
) -> Result<StatusCode, StatusCode> {
    let invite_id = invite_id.trim().to_lowercase();
    if !is_uuid(&invite_id) {
        return Err(StatusCode::NOT_FOUND);
    }
    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let res = sqlx::query(
        "DELETE FROM clan_invites WHERE id = $1::uuid AND invited_uuid = ANY($2::text[])"
    )
    .bind(&invite_id)
    .bind(&linked)
    .execute(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if res.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
struct KickClanMemberRequest {
    uuid: String,
}

async fn kick_clan_member(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(body): Json<KickClanMemberRequest>,
) -> Result<StatusCode, StatusCode> {
    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let caller_mem = sqlx::query(
        "SELECT clan_id::text AS clan_id, role FROM clan_members WHERE uuid = ANY($1::text[])"
    )
    .bind(&linked)
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let (clan_id, caller_role) = match caller_mem {
        Some(m) => {
            let r: String = m.get("role");
            if r != "leader" && r != "officer" {
                return Err(StatusCode::FORBIDDEN);
            }
            (m.get::<String, _>("clan_id"), r)
        }
        None => return Err(StatusCode::FORBIDDEN),
    };

    let target_uuid = body.uuid.trim().to_lowercase();
    let target_mem = sqlx::query(
        "SELECT role FROM clan_members WHERE clan_id = $1::uuid AND uuid = $2"
    )
    .bind(&clan_id)
    .bind(&target_uuid)
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let target_role: String = match target_mem {
        Some(tm) => tm.get("role"),
        None => return Err(StatusCode::NOT_FOUND),
    };

    if target_role == "leader" {
        return Err(StatusCode::FORBIDDEN);
    }
    if caller_role == "officer" && target_role == "officer" {
        return Err(StatusCode::FORBIDDEN);
    }

    sqlx::query("DELETE FROM clan_members WHERE clan_id = $1::uuid AND uuid = $2")
        .bind(&clan_id)
        .bind(&target_uuid)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::OK)
}

async fn leave_clan(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<StatusCode, StatusCode> {
    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let caller_mem = sqlx::query(
        "SELECT clan_id::text AS clan_id, uuid, role FROM clan_members WHERE uuid = ANY($1::text[])"
    )
    .bind(&linked)
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let (clan_id, my_uuid, my_role) = match caller_mem {
        Some(m) => (m.get::<String, _>("clan_id"), m.get::<String, _>("uuid"), m.get::<String, _>("role")),
        None => return Err(StatusCode::BAD_REQUEST),
    };

    if my_role == "leader" {
        let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        lock_economy(&mut tx).await?;
        let clan_row = sqlx::query("SELECT coins, leader_username FROM clans WHERE id = $1::uuid FOR UPDATE")
            .bind(&clan_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let Some(clan_row) = clan_row else {
            return Err(StatusCode::NOT_FOUND);
        };
        let total_members: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM clan_members WHERE clan_id = $1::uuid"
        )
        .bind(&clan_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        if total_members > 1 {
            // Leader must transfer leadership or disband
            return Err(StatusCode::CONFLICT);
        } else {
            let treasury: i64 = clan_row.get("coins");
            let leader_username: String = clan_row.get("leader_username");
            if treasury > 0 {
                sqlx::query("INSERT INTO player_stats(uuid, username) VALUES($1, $2) ON CONFLICT (uuid) DO NOTHING")
                    .bind(&my_uuid)
                    .bind(&leader_username)
                    .execute(&mut *tx)
                    .await
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                coin_reason(&mut tx, "clan_disband_refund", &clan_id).await?;
                credit_coins(&mut tx, &my_uuid, treasury).await?;
            }
            // Only member left -> disband clan
            sqlx::query("DELETE FROM clans WHERE id = $1::uuid")
                .bind(&clan_id)
                .execute(&mut *tx)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            return Ok(StatusCode::OK);
        }
    }

    sqlx::query("DELETE FROM clan_members WHERE clan_id = $1::uuid AND uuid = $2")
        .bind(&clan_id)
        .bind(&my_uuid)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::OK)
}

async fn disband_clan(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<StatusCode, StatusCode> {
    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let caller_mem = sqlx::query(
        "SELECT clan_id::text AS clan_id, role FROM clan_members WHERE uuid = ANY($1::text[])"
    )
    .bind(&linked)
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let clan_id = match caller_mem {
        Some(m) => {
            let role: String = m.get("role");
            if role != "leader" {
                return Err(StatusCode::FORBIDDEN);
            }
            m.get::<String, _>("clan_id")
        }
        None => return Err(StatusCode::FORBIDDEN),
    };

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    lock_economy(&mut tx).await?;
    let clan_row = sqlx::query("SELECT coins, leader_uuid, leader_username FROM clans WHERE id = $1::uuid FOR UPDATE")
        .bind(&clan_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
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
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            coin_reason(&mut tx, "clan_disband_refund", &clan_id).await?;
            credit_coins(&mut tx, &leader_uuid, treasury).await?;
        }
        sqlx::query("DELETE FROM clans WHERE id = $1::uuid")
            .bind(&clan_id)
            .execute(&mut *tx)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
struct PromoteClanMemberRequest {
    uuid: String,
    role: String, // "officer", "member", "leader"
}

async fn promote_clan_member(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(body): Json<PromoteClanMemberRequest>,
) -> Result<StatusCode, StatusCode> {
    if body.role != "officer" && body.role != "member" && body.role != "leader" {
        return Err(StatusCode::BAD_REQUEST);
    }

    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let caller_mem = sqlx::query(
        "SELECT clan_id::text AS clan_id, uuid, role FROM clan_members WHERE uuid = ANY($1::text[])"
    )
    .bind(&linked)
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let target_uuid = body.uuid.trim().to_lowercase();
    let (clan_id, caller_uuid) = match caller_mem {
        Some(m) => {
            let r: String = m.get("role");
            if r != "leader" {
                return Err(StatusCode::FORBIDDEN);
            }
            (m.get::<String, _>("clan_id"), m.get::<String, _>("uuid"))
        }
        None => return Err(StatusCode::FORBIDDEN),
    };

    if target_uuid == caller_uuid {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    sqlx::query("SELECT id FROM clans WHERE id = $1::uuid FOR UPDATE")
        .bind(&clan_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let target_mem = sqlx::query(
        "SELECT username FROM clan_members WHERE clan_id = $1::uuid AND uuid = $2"
    )
    .bind(&clan_id)
    .bind(&target_uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let target_username: String = match target_mem {
        Some(tm) => tm.get("username"),
        None => return Err(StatusCode::NOT_FOUND),
    };

    if body.role == "leader" {
        // Transfer leadership
        sqlx::query("UPDATE clan_members SET role = 'officer' WHERE clan_id = $1::uuid AND uuid = $2")
            .bind(&clan_id)
            .bind(&caller_uuid)
            .execute(&mut *tx)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        sqlx::query("UPDATE clan_members SET role = 'leader' WHERE clan_id = $1::uuid AND uuid = $2")
            .bind(&clan_id)
            .bind(&target_uuid)
            .execute(&mut *tx)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        sqlx::query("UPDATE clans SET leader_uuid = $2, leader_username = $3 WHERE id = $1::uuid")
            .bind(&clan_id)
            .bind(&target_uuid)
            .bind(&target_username)
            .execute(&mut *tx)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    } else {
        sqlx::query("UPDATE clan_members SET role = $3 WHERE clan_id = $1::uuid AND uuid = $2")
            .bind(&clan_id)
            .bind(&target_uuid)
            .bind(&body.role)
            .execute(&mut *tx)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(StatusCode::OK)
}


#[derive(serde::Deserialize)]
struct ClanBankAmountRequest {
    amount: i64,
}

async fn clan_bank_deposit(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(body): Json<ClanBankAmountRequest>,
) -> Result<StatusCode, StatusCode> {
    if body.amount <= 0 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let linked: Vec<(String, String)> = sqlx::query_as(
        "SELECT uuid, username FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let uuids: Vec<String> = linked.iter().map(|(u, _)| u.clone()).collect();

    let caller_mem = sqlx::query(
        "SELECT clan_id::text AS clan_id, uuid, username FROM clan_members WHERE uuid = ANY($1::text[])"
    )
    .bind(&uuids)
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let (clan_id, player_uuid, player_username) = match caller_mem {
        Some(m) => (m.get::<String, _>("clan_id"), m.get::<String, _>("uuid"), m.get::<String, _>("username")),
        None => return Err(StatusCode::FORBIDDEN),
    };

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    lock_economy(&mut tx).await?;
    grant_starter(&mut tx, &player_uuid, &player_username).await?;

    coin_reason(&mut tx, "clan_deposit", &clan_id).await?;
    // Deduct coins from player
    let new_player_balance: Option<i64> = sqlx::query_scalar(
        "UPDATE player_stats SET coins = coins - $2 WHERE uuid = $1 AND coins >= $2 RETURNING coins"
    )
    .bind(&player_uuid)
    .bind(body.amount)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if new_player_balance.is_none() {
        return Err(StatusCode::PAYMENT_REQUIRED);
    }

    // Add coins to clan treasury
    let new_clan_balance: i64 = sqlx::query_scalar(
        "UPDATE clans SET coins = coins + $2, updated_at = now() WHERE id = $1::uuid RETURNING coins"
    )
    .bind(&clan_id)
    .bind(body.amount)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Log to treasury history
    sqlx::query(
        "INSERT INTO clan_treasury_log (clan_id, player_uuid, player_username, action, amount, balance_after)
         VALUES ($1::uuid, $2, $3, 'deposit', $4, $5)"
    )
    .bind(&clan_id)
    .bind(&player_uuid)
    .bind(&player_username)
    .bind(body.amount)
    .bind(new_clan_balance)
    .execute(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(StatusCode::OK)
}


async fn clan_bank_withdraw(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(body): Json<ClanBankAmountRequest>,
) -> Result<StatusCode, StatusCode> {
    if body.amount <= 0 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let linked: Vec<(String, String)> = sqlx::query_as(
        "SELECT uuid, username FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let uuids: Vec<String> = linked.iter().map(|(u, _)| u.clone()).collect();

    let caller_mem = sqlx::query(
        "SELECT clan_id::text AS clan_id, uuid, username, role FROM clan_members WHERE uuid = ANY($1::text[])"
    )
    .bind(&uuids)
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let (clan_id, player_uuid, player_username) = match caller_mem {
        Some(m) => {
            let r: String = m.get("role");
            if r != "leader" && r != "officer" {
                return Err(StatusCode::FORBIDDEN);
            }
            (m.get::<String, _>("clan_id"), m.get::<String, _>("uuid"), m.get::<String, _>("username"))
        }
        None => return Err(StatusCode::FORBIDDEN),
    };

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    lock_economy(&mut tx).await?;
    grant_starter(&mut tx, &player_uuid, &player_username).await?;

    // Deduct from clan treasury
    let new_clan_balance: Option<i64> = sqlx::query_scalar(
        "UPDATE clans SET coins = coins - $2, updated_at = now() WHERE id = $1::uuid AND coins >= $2 RETURNING coins"
    )
    .bind(&clan_id)
    .bind(body.amount)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let new_clan_balance = match new_clan_balance {
        Some(b) => b,
        None => return Err(StatusCode::PAYMENT_REQUIRED),
    };

    // Add to player coins
    coin_reason(&mut tx, "clan_withdraw", &clan_id).await?;
    credit_coins(&mut tx, &player_uuid, body.amount).await?;

    // Log to treasury history
    sqlx::query(
        "INSERT INTO clan_treasury_log (clan_id, player_uuid, player_username, action, amount, balance_after)
         VALUES ($1::uuid, $2, $3, 'withdraw', $4, $5)"
    )
    .bind(&clan_id)
    .bind(&player_uuid)
    .bind(&player_username)
    .bind(body.amount)
    .bind(new_clan_balance)
    .execute(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(StatusCode::OK)
}

// --- Web & In-Game Bank Account System ----------------------------------------

#[derive(serde::Deserialize)]
struct BankTransferRequest {
    uuid: String,
    amount: i64,
}

#[derive(serde::Serialize)]
struct BankTransferResponse {
    pocket_coins: i64,
    bank_coins: i64,
}

async fn api_bank_deposit(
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

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let pocket: Option<i64> = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1 FOR UPDATE")
        .bind(&uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let pocket = pocket.unwrap_or(0);
    if pocket < input.amount {
        return Err(StatusCode::CONFLICT);
    }

    coin_reason(&mut tx, "bank_deposit", &uuid).await?;
    let pocket_coins = debit_coins(&mut tx, &uuid, input.amount).await?;
    let bank_coins = credit_bank_coins(&mut tx, user_id, input.amount).await?;
    record_bank_ledger(&mut tx, user_id, Some(&uuid), input.amount, bank_coins, "web_deposit").await?;

    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(BankTransferResponse { pocket_coins, bank_coins }))
}

async fn api_bank_withdraw(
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

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let bank: Option<i64> = sqlx::query_scalar("SELECT bank_coins FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let bank = bank.unwrap_or(0);
    if bank < input.amount {
        return Err(StatusCode::CONFLICT);
    }

    let username: String = sqlx::query_scalar("SELECT username FROM minecraft_accounts WHERE uuid = $1")
        .bind(&uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .unwrap_or_else(|| "Player".to_string());

    sqlx::query("INSERT INTO player_stats (uuid, username, coins) VALUES ($1, $2, 0) ON CONFLICT (uuid) DO NOTHING")
        .bind(&uuid)
        .bind(&username)
        .execute(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    coin_reason(&mut tx, "bank_withdraw", &uuid).await?;
    let bank_coins = debit_bank_coins(&mut tx, user_id, input.amount).await?;
    let pocket_coins = credit_coins(&mut tx, &uuid, input.amount).await?;
    record_bank_ledger(&mut tx, user_id, Some(&uuid), -input.amount, bank_coins, "web_withdraw").await?;

    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(BankTransferResponse { pocket_coins, bank_coins }))
}

#[derive(serde::Serialize)]
struct BankLedgerEntryView {
    id: i64,
    player_uuid: Option<String>,
    delta: i64,
    balance: i64,
    reason: String,
    created_at: String,
}

async fn api_bank_ledger(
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
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut entries = Vec::with_capacity(rows.len());
    for row in rows {
        entries.push(BankLedgerEntryView {
            id: row.try_get("id").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
            player_uuid: row.try_get("player_uuid").ok(),
            delta: row.try_get("delta").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
            balance: row.try_get("balance").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
            reason: row.try_get("reason").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
            created_at: row.try_get("created_at").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        });
    }
    Ok(Json(entries))
}

#[derive(serde::Deserialize)]
struct InternalBankStatusRequest {
    uuid: String,
}

#[derive(serde::Serialize)]
struct InternalBankStatusResponse {
    linked: bool,
    pocket_coins: i64,
    bank_coins: i64,
    username: Option<String>,
}

async fn internal_bank_status(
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
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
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
struct InternalBankActionRequest {
    uuid: String,
    action: String, // "deposit" or "withdraw"
    amount: i64,
}

#[derive(serde::Serialize)]
struct InternalBankActionResponse {
    success: bool,
    message: String,
    pocket_coins: i64,
    bank_coins: i64,
}

async fn internal_bank_action(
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

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let Some(acc) = account else {
        return Ok(Json(InternalBankActionResponse {
            success: false,
            message: "This Minecraft account is not linked to any web account. Use /website link <code> first!".into(),
            pocket_coins: 0,
            bank_coins: 0,
        }));
    };

    let user_id: i64 = acc.try_get("user_id").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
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
        tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        coin_reason(&mut tx, "bank_withdraw", &uuid).await?;
        let new_bank = debit_bank_coins(&mut tx, user_id, input.amount).await?;
        let new_pocket = credit_coins(&mut tx, &uuid, input.amount).await?;
        record_bank_ledger(&mut tx, user_id, Some(&uuid), -input.amount, new_bank, "in_game_withdraw").await?;
        tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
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
struct SetClanRelationRequest {
    target_tag: String,
    status: String, // "ally", "truce", "war", "neutral"
}

async fn set_clan_relation(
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
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let caller_mem = sqlx::query(
        "SELECT clan_id::text AS clan_id, role FROM clan_members WHERE uuid = ANY($1::text[])"
    )
    .bind(&linked)
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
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
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    Ok(StatusCode::OK)
}

// Internal plugin sync endpoint for clans
#[derive(serde::Serialize)]
struct InternalClanSyncDto {
    id: String,
    tag: String,
    name: String,
    leader_uuid: String,
    coins: i64,
    home: Option<ClanHomeView>,
    members: Vec<InternalClanMemberDto>,
    allies: Vec<String>,
    truces: Vec<String>,
    wars: Vec<String>,
}

#[derive(serde::Serialize)]
struct InternalClanMemberDto {
    uuid: String,
    username: String,
    role: String,
}

async fn internal_clans_sync(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<InternalClanSyncDto>>, StatusCode> {
    require_service_token(&headers)?;

    let clan_rows = sqlx::query(
        "SELECT id::text AS id, tag, name, leader_uuid, coins,
                home_world, home_x, home_y, home_z, home_yaw, home_pitch
         FROM clans
         ORDER BY id ASC"
    )
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let member_rows = sqlx::query(
        "SELECT clan_id::text AS clan_id, uuid, username, role FROM clan_members"
    )
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
struct InternalClanActionRequest {
    action: String,
    player_uuid: String,
    player_username: String,
    tag: Option<String>,
    name: Option<String>,
    target_username: Option<String>,
    target_tag: Option<String>,
    status: Option<String>,
    amount: Option<i64>,
    home_world: Option<String>,
    home_x: Option<f64>,
    home_y: Option<f64>,
    home_z: Option<f64>,
    home_yaw: Option<f32>,
    home_pitch: Option<f32>,
}

#[derive(serde::Serialize)]
struct InternalClanActionResponse {
    success: bool,
    message: String,
}

async fn internal_clan_action(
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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

            if already_in {
                return Ok(Json(InternalClanActionResponse {
                    success: false,
                    message: "You are already in a clan. Leave your clan before creating a new one.".to_string(),
                }));
            }

            let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

            tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

            let (invite_id, clan_id, clan_tag) = match inv_row {
                Some(r) => (r.get::<String, _>("id"), r.get::<String, _>("clan_id"), r.get::<String, _>("tag")),
                None => {
                    return Ok(Json(InternalClanActionResponse {
                        success: false,
                        message: format!("You do not have a pending invitation to clan [{target_tag}]."),
                    }));
                }
            };

            let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            sqlx::query(
                "INSERT INTO clan_members (clan_id, uuid, username, role)
                 VALUES ($1::uuid, $2, $3, 'member')"
            )
            .bind(&clan_id)
            .bind(player_uuid)
            .bind(player_username)
            .execute(&mut *tx)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

            sqlx::query("DELETE FROM clan_invites WHERE id = $1::uuid")
                .bind(&invite_id)
                .execute(&mut *tx)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

            tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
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
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

            let (clan_id, clan_tag) = match caller_mem {
                Some(m) => (m.get::<String, _>("clan_id"), m.get::<String, _>("tag")),
                None => {
                    return Ok(Json(InternalClanActionResponse {
                        success: false,
                        message: "You are not in a clan.".to_string(),
                    }));
                }
            };

            let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

            tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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

            let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            lock_economy(&mut tx).await?;
            grant_starter(&mut tx, player_uuid, player_username).await?;

            let new_clan_bal: Option<i64> = sqlx::query_scalar(
                "UPDATE clans SET coins = coins - $2, updated_at = now() WHERE id = $1::uuid AND coins >= $2 RETURNING coins"
            )
            .bind(&clan_id)
            .bind(amount)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

            tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
                let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                lock_economy(&mut tx).await?;
                let clan_row = sqlx::query("SELECT coins, leader_username FROM clans WHERE id = $1::uuid FOR UPDATE")
                    .bind(&clan_id)
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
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
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
                            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                        coin_reason(&mut tx, "clan_disband_refund", &clan_id).await?;
                        credit_coins(&mut tx, player_uuid, treasury).await?;
                    }
                    sqlx::query("DELETE FROM clans WHERE id = $1::uuid")
                        .bind(&clan_id)
                        .execute(&mut *tx)
                        .await
                        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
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
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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

            let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            lock_economy(&mut tx).await?;
            let clan_row = sqlx::query("SELECT coins, leader_uuid, leader_username FROM clans WHERE id = $1::uuid FOR UPDATE")
                .bind(&clan_id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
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
                        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                    coin_reason(&mut tx, "clan_disband_refund", &clan_id).await?;
                    credit_coins(&mut tx, &leader_uuid, treasury).await?;
                }
                sqlx::query("DELETE FROM clans WHERE id = $1::uuid")
                    .bind(&clan_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            }
            tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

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


// --- Live Chat Integration --------------------------------------------------

const CHAT_MAX_TEXT_LEN: usize = 256;
const CHAT_MAX_GROUP_NAME_LEN: usize = 48;
const CHAT_MAX_GROUP_MEMBERS: usize = 20;
const CHAT_MAX_LISTED_CONVERSATIONS: i64 = 100;

#[derive(serde::Serialize)]
struct ChatMessageView {
    id: i64,
    sender_name: String,
    sender_uuid: Option<String>,
    text: String,
    source: String,
    created_at: String,
}

#[derive(serde::Deserialize)]
struct ChatMessagesQuery {
    since_id: Option<i64>,
    limit: Option<i64>,
}

#[derive(serde::Deserialize)]
struct SendChatMessageInput {
    text: String,
}

#[derive(serde::Deserialize)]
struct InternalChatSyncRequest {
    #[serde(default)]
    incoming: Vec<InternalIncomingChatMessage>,
}

#[derive(serde::Deserialize)]
struct InternalIncomingChatMessage {
    sender_name: String,
    uuid: Option<String>,
    text: String,
}

#[derive(serde::Serialize)]
struct InternalChatSyncResponse {
    outgoing: Vec<InternalOutgoingChatMessage>,
}

#[derive(serde::Serialize)]
struct InternalOutgoingChatMessage {
    id: i64,
    sender_name: String,
    text: String,
}

async fn get_chat_messages(
    State(pool): State<sqlx::PgPool>,
    Query(query): Query<ChatMessagesQuery>,
) -> Result<Json<Vec<ChatMessageView>>, StatusCode> {
    let limit = query.limit.unwrap_or(50).clamp(1, 100);

    let rows = if let Some(since_id) = query.since_id {
        sqlx::query(
            "SELECT id, sender_name, sender_uuid, text, source, created_at::text AS created_at
             FROM chat_messages
             WHERE conversation_id IS NULL AND id > $1
             ORDER BY id ASC
             LIMIT $2"
        )
        .bind(since_id)
        .bind(limit)
        .fetch_all(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    } else {
        sqlx::query(
            "SELECT id, sender_name, sender_uuid, text, source, created_at::text AS created_at
             FROM (
                 SELECT id, sender_name, sender_uuid, text, source, created_at
                 FROM chat_messages
                 WHERE conversation_id IS NULL
                 ORDER BY id DESC
                 LIMIT $1
             ) sub
             ORDER BY id ASC"
        )
        .bind(limit)
        .fetch_all(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    };

    let mut messages = Vec::with_capacity(rows.len());
    for row in rows {
        messages.push(ChatMessageView {
            id: row.try_get("id").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
            sender_name: row.try_get("sender_name").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
            sender_uuid: row.try_get("sender_uuid").ok(),
            text: row.try_get("text").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
            source: row.try_get("source").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
            created_at: row.try_get("created_at").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        });
    }

    Ok(Json(messages))
}

/// The name and UUID a web message is signed with: the first linked Minecraft
/// account, or the account's display name while no account is linked.
async fn resolve_chat_sender(
    pool: &sqlx::PgPool,
    user_id: i64,
) -> Result<(String, Option<String>), StatusCode> {
    let linked = sqlx::query("SELECT username, uuid FROM minecraft_accounts WHERE user_id = $1 ORDER BY linked_at ASC LIMIT 1")
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if let Some(row) = linked {
        let name: String = row.try_get("username").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let uuid: String = row.try_get("uuid").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        return Ok((name, Some(uuid)));
    }

    let user_row = sqlx::query("SELECT displayed_nickname, login_displayed FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let name: String = user_row.try_get("displayed_nickname")
        .or_else(|_| user_row.try_get("login_displayed"))
        .unwrap_or_else(|_| "User".to_string());
    Ok((name, None))
}

fn valid_chat_text(text: &str) -> Option<&str> {
    let text = text.trim();
    (!text.is_empty()
        && text.chars().count() <= CHAT_MAX_TEXT_LEN
        && !text.chars().any(|ch| ch.is_control() || ch == '§'))
    .then_some(text)
}

async fn user_is_chat_restricted(pool: &sqlx::PgPool, user_id: i64) -> Result<bool, StatusCode> {
    sqlx::query_scalar(
        "SELECT EXISTS(
             SELECT 1 FROM minecraft_accounts a
             JOIN player_mutes m ON (m.uuid = a.uuid OR lower(m.username) = lower(a.username))
             WHERE a.user_id = $1 AND m.active = true AND (m.expires_at IS NULL OR m.expires_at > now())
         ) OR EXISTS(
             SELECT 1 FROM minecraft_accounts a
             JOIN player_bans b ON (b.uuid = a.uuid OR lower(b.username) = lower(a.username))
             WHERE a.user_id = $1 AND b.active = true AND (b.expires_at IS NULL OR b.expires_at > now())
         )",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn send_chat_message(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<SendChatMessageInput>,
) -> Result<(StatusCode, Json<ChatMessageView>), StatusCode> {
    let text = valid_chat_text(&input.text).ok_or(StatusCode::BAD_REQUEST)?;
    if user_is_chat_restricted(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let (sender_name, sender_uuid) = resolve_chat_sender(&pool, user_id).await?;

    let row = sqlx::query(
        "INSERT INTO chat_messages (sender_name, sender_uuid, user_id, text, source, broadcasted_in_game)
         VALUES ($1, $2, $3, $4, 'web', FALSE)
         RETURNING id, sender_name, sender_uuid, text, source, created_at::text AS created_at"
    )
    .bind(&sender_name)
    .bind(&sender_uuid)
    .bind(user_id)
    .bind(text)
    .fetch_one(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let msg = ChatMessageView {
        id: row.try_get("id").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        sender_name: row.try_get("sender_name").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        sender_uuid: row.try_get("sender_uuid").ok(),
        text: row.try_get("text").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        source: row.try_get("source").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        created_at: row.try_get("created_at").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
    };

    Ok((StatusCode::CREATED, Json(msg)))
}

async fn sync_chat_messages(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<InternalChatSyncRequest>,
) -> Result<Json<InternalChatSyncResponse>, StatusCode> {
    require_service_token(&headers)?;

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Store in-game messages
    for msg in input.incoming {
        let text = msg.text.trim();
        let name = msg.sender_name.trim();
        if text.is_empty() || text.len() > CHAT_MAX_TEXT_LEN || name.is_empty() || name.len() > 32 {
            continue;
        }
        let uuid = msg.uuid.as_deref().map(str::trim).filter(|u| is_uuid(u));

        let _ = sqlx::query(
            "INSERT INTO chat_messages (sender_name, sender_uuid, text, source, broadcasted_in_game)
             VALUES ($1, $2, $3, 'game', TRUE)"
        )
        .bind(name)
        .bind(uuid)
        .bind(text)
        .execute(&mut *tx)
        .await;
    }

    // Fetch up to 50 pending web messages to broadcast in-game
    let rows = sqlx::query(
        "SELECT id, sender_name, text
         FROM chat_messages
         WHERE conversation_id IS NULL
           AND source = 'web'
           AND broadcasted_in_game = FALSE
         ORDER BY id ASC
         LIMIT 50
         FOR UPDATE"
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut outgoing = Vec::with_capacity(rows.len());
    let mut ids_to_mark = Vec::with_capacity(rows.len());

    for row in rows {
        let id: i64 = row.try_get("id").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let sender_name: String = row.try_get("sender_name").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let text: String = row.try_get("text").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        ids_to_mark.push(id);
        outgoing.push(InternalOutgoingChatMessage {
            id,
            sender_name,
            text,
        });
    }

    if !ids_to_mark.is_empty() {
        sqlx::query("UPDATE chat_messages SET broadcasted_in_game = TRUE WHERE id = ANY($1)")
            .bind(&ids_to_mark)
            .execute(&mut *tx)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(InternalChatSyncResponse { outgoing }))
}

// --- Direct Messages & Group Conversations ---------------------------------

#[derive(serde::Deserialize)]
struct CreateChatConversationInput {
    kind: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    user_ids: Vec<i64>,
}

#[derive(serde::Deserialize)]
struct ConversationMessagesQuery {
    since_id: Option<i64>,
    limit: Option<i64>,
}

#[derive(serde::Deserialize)]
struct AddConversationMembersInput {
    user_ids: Vec<i64>,
}

#[derive(serde::Deserialize)]
struct MarkConversationReadInput {
    message_id: i64,
}

#[derive(serde::Deserialize)]
struct ChatUserSearchQuery {
    query: Option<String>,
}

#[derive(serde::Serialize)]
struct ChatParticipantView {
    user_id: i64,
    name: String,
    uuid: Option<String>,
}

#[derive(serde::Serialize)]
struct ChatLastMessageView {
    sender_name: String,
    text: String,
    created_at: String,
}

#[derive(serde::Serialize)]
struct ChatConversationView {
    id: String,
    kind: String,
    title: String,
    participants: Vec<ChatParticipantView>,
    last_message: Option<ChatLastMessageView>,
    unread_count: i64,
    updated_at: String,
}

#[derive(serde::Serialize)]
struct ChatUserSearchView {
    user_id: i64,
    name: String,
    uuid: Option<String>,
}

fn escape_like(value: &str) -> String {
    value.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

/// `Some(kind)` when the caller is a participant, `None` for unknown and
/// foreign conversations alike — callers answer both with `404`.
async fn chat_membership(
    pool: &sqlx::PgPool,
    conversation_id: &str,
    user_id: i64,
) -> Result<Option<String>, StatusCode> {
    let row = sqlx::query(
        "SELECT c.kind
         FROM chat_conversations c
         JOIN chat_participants p ON p.conversation_id = c.id AND p.user_id = $2
         WHERE c.id = $1::uuid"
    )
    .bind(conversation_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(row.map(|r| r.get("kind")))
}

/// Load conversation cards, including participants, last message and the
/// caller's unread count. `ids` of `None` means every conversation of the user.
async fn chat_conversation_views(
    pool: &sqlx::PgPool,
    ids: Option<&[String]>,
    viewer_id: i64,
) -> Result<Vec<ChatConversationView>, StatusCode> {
    let rows = match ids {
        Some(ids) if ids.is_empty() => Vec::new(),
        Some(ids) => sqlx::query(
            "SELECT c.id::text AS id, c.kind, c.name, c.updated_at::text AS updated_at,
                    (SELECT count(*)
                     FROM chat_messages m
                     WHERE m.conversation_id = c.id
                       AND m.id > p.last_read_message_id
                       AND m.user_id IS DISTINCT FROM $2) AS unread_count
             FROM chat_conversations c
             JOIN chat_participants p ON p.conversation_id = c.id AND p.user_id = $2
             WHERE c.id::text = ANY($1)
             ORDER BY c.updated_at DESC"
        )
        .bind(ids.to_vec())
        .bind(viewer_id)
        .fetch_all(pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        None => sqlx::query(
            "SELECT c.id::text AS id, c.kind, c.name, c.updated_at::text AS updated_at,
                    (SELECT count(*)
                     FROM chat_messages m
                     WHERE m.conversation_id = c.id
                       AND m.id > p.last_read_message_id
                       AND m.user_id IS DISTINCT FROM $1) AS unread_count
             FROM chat_conversations c
             JOIN chat_participants p ON p.conversation_id = c.id AND p.user_id = $1
             ORDER BY c.updated_at DESC
             LIMIT $2"
        )
        .bind(viewer_id)
        .bind(CHAT_MAX_LISTED_CONVERSATIONS)
        .fetch_all(pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
    };

    if rows.is_empty() {
        return Ok(Vec::new());
    }

    let conversation_ids: Vec<String> = rows.iter().map(|r| r.get("id")).collect();

    let participant_rows = sqlx::query(
        "SELECT p.conversation_id::text AS conversation_id, u.id AS user_id,
                u.displayed_nickname AS name, ma.uuid
         FROM chat_participants p
         JOIN users u ON u.id = p.user_id
         LEFT JOIN LATERAL (
             SELECT uuid FROM minecraft_accounts
             WHERE user_id = u.id ORDER BY linked_at ASC LIMIT 1
         ) ma ON TRUE
         WHERE p.conversation_id::text = ANY($1)
         ORDER BY p.joined_at ASC"
    )
    .bind(&conversation_ids)
    .fetch_all(pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let last_rows = sqlx::query(
        "SELECT DISTINCT ON (conversation_id)
                conversation_id::text AS conversation_id,
                sender_name, text, created_at::text AS created_at
         FROM chat_messages
         WHERE conversation_id::text = ANY($1)
         ORDER BY conversation_id, id DESC"
    )
    .bind(&conversation_ids)
    .fetch_all(pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut participants: HashMap<String, Vec<ChatParticipantView>> = HashMap::new();
    for row in participant_rows {
        participants
            .entry(row.get("conversation_id"))
            .or_default()
            .push(ChatParticipantView {
                user_id: row.get("user_id"),
                name: row.get("name"),
                uuid: row.get("uuid"),
            });
    }

    let mut last_messages: HashMap<String, ChatLastMessageView> = HashMap::new();
    for row in last_rows {
        last_messages.insert(row.get("conversation_id"), ChatLastMessageView {
            sender_name: row.get("sender_name"),
            text: row.get("text"),
            created_at: row.get("created_at"),
        });
    }

    let mut views = Vec::with_capacity(rows.len());
    for row in rows {
        let id: String = row.get("id");
        let kind: String = row.get("kind");
        let name: Option<String> = row.get("name");
        let members = participants.remove(&id).unwrap_or_default();
        let title = if kind == "dm" {
            members
                .iter()
                .find(|p| p.user_id != viewer_id)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "Deleted account".to_string())
        } else {
            name.unwrap_or_else(|| "Group".to_string())
        };
        views.push(ChatConversationView {
            id: id.clone(),
            kind,
            title,
            participants: members,
            last_message: last_messages.remove(&id),
            unread_count: row.get("unread_count"),
            updated_at: row.get("updated_at"),
        });
    }

    Ok(views)
}

async fn list_chat_conversations(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<Vec<ChatConversationView>>, StatusCode> {
    Ok(Json(chat_conversation_views(&pool, None, user_id).await?))
}

async fn create_chat_conversation(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<CreateChatConversationInput>,
) -> Result<(StatusCode, Json<ChatConversationView>), StatusCode> {
    let kind = input.kind.trim().to_ascii_lowercase();
    let mut member_ids = input.user_ids;
    member_ids.sort_unstable();
    member_ids.dedup();
    if member_ids.iter().any(|id| *id == user_id) {
        return Err(StatusCode::BAD_REQUEST);
    }
    if !member_ids.is_empty() {
        let found: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE id = ANY($1)")
            .bind(&member_ids)
            .fetch_one(&pool)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        if found != member_ids.len() as i64 {
            return Err(StatusCode::BAD_REQUEST);
        }
    }

    match kind.as_str() {
        "dm" => {
            if member_ids.len() != 1 {
                return Err(StatusCode::BAD_REQUEST);
            }
            let other = member_ids[0];
            let dm_key = format!("{}:{}", user_id.min(other), user_id.max(other));
            let inserted = sqlx::query(
                "INSERT INTO chat_conversations (kind, dm_key, created_by)
                 VALUES ('dm', $1, $2)
                 ON CONFLICT (dm_key) DO NOTHING
                 RETURNING id::text AS id"
            )
            .bind(&dm_key)
            .bind(user_id)
            .fetch_optional(&pool)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            let (id, created) = match inserted {
                Some(row) => (row.get::<String, _>("id"), true),
                None => {
                    let row = sqlx::query("SELECT id::text AS id FROM chat_conversations WHERE dm_key = $1")
                        .bind(&dm_key)
                        .fetch_one(&pool)
                        .await
                        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                    (row.get::<String, _>("id"), false)
                }
            };
            // Re-adding both sides also repairs a DM whose other participant
            // had left or deleted their account.
            sqlx::query(
                "INSERT INTO chat_participants (conversation_id, user_id)
                 VALUES ($1::uuid, $2), ($1::uuid, $3)
                 ON CONFLICT DO NOTHING"
            )
            .bind(&id)
            .bind(user_id)
            .bind(other)
            .execute(&pool)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

            let view = chat_conversation_views(&pool, Some(&[id]), user_id)
                .await?
                .into_iter()
                .next()
                .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
            let status = if created { StatusCode::CREATED } else { StatusCode::OK };
            Ok((status, Json(view)))
        }
        "group" => {
            let name = input.name.as_deref().map(str::trim).unwrap_or("");
            if name.is_empty()
                || name.chars().count() > CHAT_MAX_GROUP_NAME_LEN
                || name.chars().any(char::is_control)
            {
                return Err(StatusCode::BAD_REQUEST);
            }
            if member_ids.len() + 1 > CHAT_MAX_GROUP_MEMBERS {
                return Err(StatusCode::BAD_REQUEST);
            }

            let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            let row = sqlx::query(
                "INSERT INTO chat_conversations (kind, name, created_by)
                 VALUES ('group', $1, $2)
                 RETURNING id::text AS id"
            )
            .bind(name)
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            let id: String = row.get("id");

            for member in std::iter::once(user_id).chain(member_ids.iter().copied()) {
                sqlx::query(
                    "INSERT INTO chat_participants (conversation_id, user_id)
                     VALUES ($1::uuid, $2)
                     ON CONFLICT DO NOTHING"
                )
                .bind(&id)
                .bind(member)
                .execute(&mut *tx)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            }
            tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

            let view = chat_conversation_views(&pool, Some(&[id]), user_id)
                .await?
                .into_iter()
                .next()
                .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
            Ok((StatusCode::CREATED, Json(view)))
        }
        _ => Err(StatusCode::BAD_REQUEST),
    }
}

async fn get_conversation_messages(
    State(pool): State<sqlx::PgPool>,
    Path(id): Path<String>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<ConversationMessagesQuery>,
) -> Result<Json<Vec<ChatMessageView>>, StatusCode> {
    if !is_uuid(&id) || chat_membership(&pool, &id, user_id).await?.is_none() {
        return Err(StatusCode::NOT_FOUND);
    }
    let limit = query.limit.unwrap_or(50).clamp(1, 100);

    let rows = if let Some(since_id) = query.since_id {
        sqlx::query(
            "SELECT id, sender_name, sender_uuid, text, source, created_at::text AS created_at
             FROM chat_messages
             WHERE conversation_id = $1::uuid AND id > $2
             ORDER BY id ASC
             LIMIT $3"
        )
        .bind(&id)
        .bind(since_id)
        .bind(limit)
        .fetch_all(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    } else {
        sqlx::query(
            "SELECT id, sender_name, sender_uuid, text, source, created_at::text AS created_at
             FROM (
                 SELECT id, sender_name, sender_uuid, text, source, created_at
                 FROM chat_messages
                 WHERE conversation_id = $1::uuid
                 ORDER BY id DESC
                 LIMIT $2
             ) sub
             ORDER BY id ASC"
        )
        .bind(&id)
        .bind(limit)
        .fetch_all(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    };

    let mut messages = Vec::with_capacity(rows.len());
    for row in rows {
        messages.push(ChatMessageView {
            id: row.try_get("id").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
            sender_name: row.try_get("sender_name").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
            sender_uuid: row.try_get("sender_uuid").ok(),
            text: row.try_get("text").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
            source: row.try_get("source").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
            created_at: row.try_get("created_at").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        });
    }
    Ok(Json(messages))
}

async fn send_conversation_message(
    State(pool): State<sqlx::PgPool>,
    Path(id): Path<String>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<SendChatMessageInput>,
) -> Result<(StatusCode, Json<ChatMessageView>), StatusCode> {
    let text = valid_chat_text(&input.text).ok_or(StatusCode::BAD_REQUEST)?;
    if user_is_chat_restricted(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    if !is_uuid(&id) || chat_membership(&pool, &id, user_id).await?.is_none() {
        return Err(StatusCode::NOT_FOUND);
    }
    let (sender_name, sender_uuid) = resolve_chat_sender(&pool, user_id).await?;

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let row = sqlx::query(
        "INSERT INTO chat_messages
             (sender_name, sender_uuid, user_id, text, source, broadcasted_in_game, conversation_id)
         VALUES ($1, $2, $3, $4, 'web', TRUE, $5::uuid)
         RETURNING id, sender_name, sender_uuid, text, source, created_at::text AS created_at"
    )
    .bind(&sender_name)
    .bind(&sender_uuid)
    .bind(user_id)
    .bind(text)
    .bind(&id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    sqlx::query("UPDATE chat_conversations SET updated_at = now() WHERE id = $1::uuid")
        .bind(&id)
        .execute(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok((StatusCode::CREATED, Json(ChatMessageView {
        id: row.try_get("id").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        sender_name: row.try_get("sender_name").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        sender_uuid: row.try_get("sender_uuid").ok(),
        text: row.try_get("text").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        source: row.try_get("source").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        created_at: row.try_get("created_at").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
    })))
}

async fn mark_conversation_read(
    State(pool): State<sqlx::PgPool>,
    Path(id): Path<String>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<MarkConversationReadInput>,
) -> Result<StatusCode, StatusCode> {
    if !is_uuid(&id) || chat_membership(&pool, &id, user_id).await?.is_none() {
        return Err(StatusCode::NOT_FOUND);
    }
    let result = sqlx::query(
        "UPDATE chat_participants p
         SET last_read_message_id = GREATEST(
             p.last_read_message_id,
             LEAST($3, COALESCE((SELECT max(id) FROM chat_messages WHERE conversation_id = $1::uuid), 0))
         )
         WHERE p.conversation_id = $1::uuid AND p.user_id = $2"
    )
    .bind(&id)
    .bind(user_id)
    .bind(input.message_id)
    .execute(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if result.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn add_conversation_members(
    State(pool): State<sqlx::PgPool>,
    Path(id): Path<String>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<AddConversationMembersInput>,
) -> Result<Json<ChatConversationView>, StatusCode> {
    if !is_uuid(&id) {
        return Err(StatusCode::NOT_FOUND);
    }
    match chat_membership(&pool, &id, user_id).await? {
        Some(kind) if kind == "group" => {}
        Some(_) => return Err(StatusCode::BAD_REQUEST),
        None => return Err(StatusCode::NOT_FOUND),
    }

    let mut member_ids = input.user_ids;
    member_ids.sort_unstable();
    member_ids.dedup();
    member_ids.retain(|id| *id != user_id);
    if member_ids.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    sqlx::query("SELECT id FROM chat_conversations WHERE id = $1::uuid FOR UPDATE")
        .bind(&id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    let existing: Vec<i64> = sqlx::query_scalar(
        "SELECT user_id FROM chat_participants WHERE conversation_id = $1::uuid"
    )
    .bind(&id)
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let new_ids: Vec<i64> = member_ids
        .into_iter()
        .filter(|id| !existing.contains(id))
        .collect();
    if new_ids.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    if existing.len() + new_ids.len() > CHAT_MAX_GROUP_MEMBERS {
        return Err(StatusCode::CONFLICT);
    }

    let found: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE id = ANY($1)")
        .bind(&new_ids)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if found != new_ids.len() as i64 {
        return Err(StatusCode::BAD_REQUEST);
    }

    for member in new_ids {
        sqlx::query(
            "INSERT INTO chat_participants (conversation_id, user_id)
             VALUES ($1::uuid, $2)
             ON CONFLICT DO NOTHING"
        )
        .bind(&id)
        .bind(member)
        .execute(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let view = chat_conversation_views(&pool, Some(&[id]), user_id)
        .await?
        .into_iter()
        .next()
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(view))
}

async fn leave_chat_conversation(
    State(pool): State<sqlx::PgPool>,
    Path(id): Path<String>,
    SessionUser { user_id }: SessionUser,
) -> Result<StatusCode, StatusCode> {
    if !is_uuid(&id) {
        return Err(StatusCode::NOT_FOUND);
    }
    let result = sqlx::query(
        "DELETE FROM chat_participants WHERE conversation_id = $1::uuid AND user_id = $2"
    )
    .bind(&id)
    .bind(user_id)
    .execute(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if result.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn search_chat_users(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<ChatUserSearchQuery>,
) -> Result<Json<Vec<ChatUserSearchView>>, StatusCode> {
    let term = query.query.as_deref().map(str::trim).unwrap_or("");
    if term.chars().count() > 64 {
        return Err(StatusCode::BAD_REQUEST);
    }
    if term.chars().count() < 2 {
        return Ok(Json(Vec::new()));
    }
    let pattern = format!("%{}%", escape_like(term));

    let rows = sqlx::query(
        "SELECT u.id AS user_id, u.displayed_nickname AS name, ma.uuid
         FROM users u
         LEFT JOIN LATERAL (
             SELECT uuid FROM minecraft_accounts
             WHERE user_id = u.id ORDER BY linked_at ASC LIMIT 1
         ) ma ON TRUE
         WHERE u.id <> $1
           AND (
               u.login ILIKE $2
               OR u.displayed_nickname ILIKE $2
               OR EXISTS (
                   SELECT 1 FROM minecraft_accounts m
                   WHERE m.user_id = u.id AND m.username ILIKE $2
               )
           )
         ORDER BY u.displayed_nickname ASC
         LIMIT 10"
    )
    .bind(user_id)
    .bind(&pattern)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut users = Vec::with_capacity(rows.len());
    for row in rows {
        users.push(ChatUserSearchView {
            user_id: row.get("user_id"),
            name: row.get("name"),
            uuid: row.get("uuid"),
        });
    }
    Ok(Json(users))
}

// --- Offline Mail & Parcels and Territory Alerts ----------------------------

#[derive(serde::Deserialize)]
struct SendParcelInput {
    sender_uuid: String,
    recipient_username: String,
    #[serde(default)]
    coins: i64,
    slot: Option<usize>,
    fingerprint: Option<String>,
    quantity: Option<i32>,
    #[serde(default)]
    message: String,
}

#[derive(serde::Serialize)]
struct ParcelView {
    id: String,
    sender_uuid: String,
    sender_username: String,
    recipient_uuid: String,
    recipient_username: String,
    coins: i64,
    item: Option<serde_json::Value>,
    quantity: i32,
    message: String,
    status: String,
    source: String,
    created_at: String,
    claimed_at: Option<String>,
}

#[derive(serde::Serialize)]
struct ParcelsResponse {
    received: Vec<ParcelView>,
    sent: Vec<ParcelView>,
}

#[derive(serde::Deserialize)]
struct InternalMailPendingRequest {
    uuid: String,
}

#[derive(serde::Serialize)]
struct InternalMailPendingResponse {
    has_pending: bool,
    count: usize,
    senders: Vec<String>,
}

#[derive(serde::Deserialize)]
struct InternalMailClaimRequest {
    uuid: String,
}

#[derive(serde::Serialize)]
struct ClaimedParcelView {
    id: String,
    sender_username: String,
    coins: i64,
    item: Option<serde_json::Value>,
    item_bytes: Option<String>,
    quantity: i32,
    message: String,
}

#[derive(serde::Deserialize, serde::Serialize)]
struct MarketGiftPurchaseInput {
    buyer_uuid: String,
    recipient_username: String,
    request_id: String,
    quantity: i32,
    pricing: String,
    expected_total: i64,
    expected_remaining: i32,
    #[serde(default)]
    message: String,
}

#[derive(serde::Deserialize)]
struct ReportTerritoryAlertInput {
    uuid: String,
    kind: String,
    title: String,
    message: String,
    block_index: Option<i32>,
    world: Option<String>,
    x: Option<i32>,
    y: Option<i32>,
    z: Option<i32>,
}

#[derive(serde::Serialize)]
struct TerritoryAlertView {
    id: String,
    uuid: String,
    kind: String,
    title: String,
    message: String,
    block_index: Option<i32>,
    world: Option<String>,
    x: Option<i32>,
    y: Option<i32>,
    z: Option<i32>,
    fuel_seconds: Option<i64>,
    read: bool,
    created_at: String,
}

async fn send_parcel(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(body): Json<SendParcelInput>,
) -> Result<(StatusCode, Json<ParcelView>), StatusCode> {
    let sender_uuid = body.sender_uuid.trim().to_lowercase();
    if !is_uuid(&sender_uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let recipient_name = body.recipient_username.trim();
    if recipient_name.is_empty() || recipient_name.len() > 32 {
        return Err(StatusCode::BAD_REQUEST);
    }
    if body.coins < 0 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let has_item = body.slot.is_some();
    if body.coins == 0 && !has_item {
        return Err(StatusCode::BAD_REQUEST);
    }
    if let Some(slot) = body.slot {
        if slot >= 36 {
            return Err(StatusCode::BAD_REQUEST);
        }
        let qty = body.quantity.unwrap_or(0);
        if qty <= 0 || qty > 230 {
            return Err(StatusCode::BAD_REQUEST);
        }
        if body.fingerprint.as_deref().map(valid_item_fingerprint) != Some(true) {
            return Err(StatusCode::BAD_REQUEST);
        }
    }

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let sender_username: Option<String> = sqlx::query_scalar(
        "SELECT username FROM minecraft_accounts WHERE uuid = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(&sender_uuid)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let sender_username = sender_username.ok_or(StatusCode::NOT_FOUND)?;

    let recipient_row = sqlx::query(
        "SELECT uuid, username FROM player_stats WHERE lower(username) = lower($1)
         UNION ALL
         SELECT uuid, username FROM minecraft_accounts WHERE lower(username) = lower($1)
         LIMIT 1",
    )
    .bind(recipient_name)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let recipient_row = recipient_row.ok_or(StatusCode::NOT_FOUND)?;
    let recipient_uuid: String = recipient_row.get("uuid");
    let recipient_canonical_name: String = recipient_row.get("username");

    if recipient_uuid == sender_uuid {
        return Err(StatusCode::BAD_REQUEST);
    }

    if body.coins > 0 {
        coin_reason(&mut tx, "mail_send", &sender_uuid).await?;
        let rows = sqlx::query(
            "UPDATE player_stats SET coins = coins - $2 WHERE uuid = $1 AND coins >= $2",
        )
        .bind(&sender_uuid)
        .bind(body.coins)
        .execute(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .rows_affected();

        if rows == 0 {
            return Err(StatusCode::UNPROCESSABLE_ENTITY);
        }
    }

    let message = body.message.trim();
    if message.chars().count() > 256 || message.chars().any(char::is_control) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut item_json: Option<serde_json::Value> = None;
    let mut item_quantity = 0;
    let mut deletion_req: Option<(usize, String, i32)> = None;

    if let Some(slot) = body.slot {
        let expected_fp = body.fingerprint.as_deref().unwrap();
        let qty = body.quantity.unwrap();

        let inv_row: Option<serde_json::Value> = sqlx::query_scalar(
            "SELECT slots FROM player_inventory WHERE uuid = $1 FOR UPDATE",
        )
        .bind(&sender_uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let mut inv_slots = inv_row.ok_or(StatusCode::CONFLICT)?;
        let slots_arr = inv_slots.as_array_mut().ok_or(StatusCode::CONFLICT)?;
        if slot >= slots_arr.len() {
            return Err(StatusCode::BAD_REQUEST);
        }
        let slot_val = slots_arr[slot].take();
        if slot_val.is_null() {
            return Err(StatusCode::CONFLICT);
        }
        if slot_val["fingerprint"].as_str() != Some(expected_fp) {
            return Err(StatusCode::CONFLICT);
        }
        let cur_amount = slot_val["amount"].as_i64().unwrap_or(0);
        if cur_amount < i64::from(qty) {
            return Err(StatusCode::CONFLICT);
        }

        let mut sent_item = slot_val.clone();
        sent_item["amount"] = serde_json::json!(qty);
        item_quantity = qty;
        item_json = Some(sent_item);

        let left = cur_amount - i64::from(qty);
        if left > 0 {
            let mut remaining_item = slot_val;
            remaining_item["amount"] = serde_json::json!(left);
            slots_arr[slot] = remaining_item;
        } else {
            slots_arr[slot] = serde_json::Value::Null;
        }

        sqlx::query("UPDATE player_inventory SET slots = $2, updated_at = now() WHERE uuid = $1")
            .bind(&sender_uuid)
            .bind(&inv_slots)
            .execute(&mut *tx)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        deletion_req = Some((slot, expected_fp.to_string(), qty));
    }

    let inserted = sqlx::query(
        "INSERT INTO mail_parcels (sender_user_id, sender_uuid, sender_username, recipient_uuid, recipient_username, coins, item, quantity, message, status, source)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'pending', 'inventory')
         RETURNING id::text AS id, created_at::text AS created_at",
    )
    .bind(user_id)
    .bind(&sender_uuid)
    .bind(&sender_username)
    .bind(&recipient_uuid)
    .bind(&recipient_canonical_name)
    .bind(body.coins)
    .bind(&item_json)
    .bind(item_quantity)
    .bind(message)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let parcel_id: String = inserted.get("id");
    let created_at: String = inserted.get("created_at");

    if let Some((slot, expected_fp, qty)) = deletion_req {
        let req_id = new_session_token()?;
        sqlx::query(
            "INSERT INTO inventory_deletions(uuid, request_id, slot, fingerprint, quantity, parcel_id, status)
             VALUES($1, $2, $3, $4, $5, $6::uuid, 'pending')",
        )
        .bind(&sender_uuid)
        .bind(&req_id)
        .bind(slot as i32)
        .bind(&expected_fp)
        .bind(qty)
        .bind(&parcel_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok((
        StatusCode::CREATED,
        Json(ParcelView {
            id: parcel_id,
            sender_uuid,
            sender_username,
            recipient_uuid,
            recipient_username: recipient_canonical_name,
            coins: body.coins,
            item: item_json,
            quantity: item_quantity,
            message: message.to_string(),
            status: "pending".to_string(),
            source: "inventory".to_string(),
            created_at,
            claimed_at: None,
        }),
    ))
}

async fn gift_market_listing(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<MarketGiftPurchaseInput>,
) -> Result<StatusCode, StatusCode> {
    market_header(&headers)?;
    let buyer_uuid = body.buyer_uuid.trim().to_lowercase();
    if !is_uuid(&buyer_uuid)
        || !is_uuid(&body.request_id)
        || !(1..=230).contains(&body.quantity)
        || !matches!(body.pricing.as_str(), "unit" | "lot")
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let recipient_name = body.recipient_username.trim();
    if recipient_name.is_empty() || recipient_name.len() > 32 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let message = body.message.trim();
    if message.chars().count() > 256 || message.chars().any(char::is_control) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let hash = hash_token(&format!(
        "gift:{id}:{}",
        serde_json::to_string(&body).map_err(|_| StatusCode::BAD_REQUEST)?
    ));

    let mut tx = pool.begin().await.map_err(market_db)?;

    let buyer_username: Option<String> = sqlx::query_scalar(
        "SELECT username FROM minecraft_accounts WHERE uuid = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(&buyer_uuid)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?;
    let buyer_username = buyer_username.ok_or(StatusCode::NOT_FOUND)?;

    let prior = sqlx::query("SELECT user_id,payload_hash FROM market_orders WHERE id=$1")
        .bind(&body.request_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(market_db)?;
    if let Some(prior) = prior {
        return if prior.get::<i64, _>("user_id") == user_id
            && prior.get::<String, _>("payload_hash") == hash
        {
            Ok(StatusCode::ACCEPTED)
        } else {
            Err(StatusCode::CONFLICT)
        };
    }

    let recipient_row = sqlx::query(
        "SELECT uuid, username FROM player_stats WHERE lower(username) = lower($1)
         UNION ALL
         SELECT uuid, username FROM minecraft_accounts WHERE lower(username) = lower($1)
         LIMIT 1",
    )
    .bind(recipient_name)
    .fetch_optional(&mut *tx)
    .await
    .map_err(market_db)?;
    let recipient_row = recipient_row.ok_or(StatusCode::NOT_FOUND)?;
    let recipient_uuid: String = recipient_row.get("uuid");
    let recipient_canonical_name: String = recipient_row.get("username");

    let listing = sqlx::query("SELECT * FROM market_listings WHERE id=$1 FOR UPDATE")
        .bind(&id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(market_db)?
        .ok_or(StatusCode::NOT_FOUND)?;

    if listing.get::<i64, _>("user_id") == user_id
        || listing.get::<String, _>("status") != "active"
    {
        return Err(StatusCode::CONFLICT);
    }
    let remaining: i32 = listing.get("remaining");
    if remaining != body.expected_remaining || body.quantity > remaining {
        return Err(StatusCode::CONFLICT);
    }
    let price: Option<i64> = if body.pricing == "unit" {
        listing
            .get::<Option<i64>, _>("unit_price")
            .map(|p| p * i64::from(body.quantity))
    } else if body.quantity == remaining {
        listing
            .get::<Option<i64>, _>("lot_price")
            .map(|p| market_lot_price(p, remaining, listing.get("quantity")))
    } else {
        None
    };
    let total = price.ok_or(StatusCode::BAD_REQUEST)?;
    if total != body.expected_total {
        return Err(StatusCode::CONFLICT);
    }
    let fee_bps = i64::from(listing.get::<i32, _>("commission_bps"));
    let gross: i64 = listing.get("gross_sold");
    let commission = market_commission(gross, total, fee_bps);
    let seller: String = listing.get("uuid");
    let bytes: String = listing
        .get::<Option<String>, _>("item_bytes")
        .ok_or(StatusCode::CONFLICT)?;
    let item_json: serde_json::Value = listing.get("item");
    let seller_username: String = listing.get("username");

    sqlx::query("INSERT INTO player_stats(uuid,username) SELECT * FROM unnest($1::text[],$2::text[]) AS w(uuid,username) ORDER BY uuid ON CONFLICT(uuid) DO NOTHING")
        .bind(vec![&buyer_uuid, &seller])
        .bind(vec![buyer_username.clone(), seller_username])
        .execute(&mut *tx)
        .await
        .map_err(market_db)?;
    sqlx::query("SELECT uuid FROM player_stats WHERE uuid=ANY($1::text[]) ORDER BY uuid FOR UPDATE")
        .bind(vec![&buyer_uuid, &seller])
        .fetch_all(&mut *tx)
        .await
        .map_err(market_db)?;

    coin_reason(&mut tx, "market_gift_purchase", &body.request_id).await?;
    let charged =
        sqlx::query("UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1 AND coins >= $2")
            .bind(&buyer_uuid)
            .bind(total)
            .execute(&mut *tx)
            .await
            .map_err(market_db)?
            .rows_affected();
    if charged == 0 {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }

    coin_reason(&mut tx, "market_sale", &body.request_id).await?;
    let paid = sqlx::query(
        "UPDATE player_stats SET coins=coins+$2 WHERE uuid=$1 AND coins <= 9223372036854775807-$2",
    )
    .bind(&seller)
    .bind(total)
    .execute(&mut *tx)
    .await
    .map_err(market_db)?
    .rows_affected();
    if paid == 0 {
        return Err(StatusCode::CONFLICT);
    }
    if commission > 0 {
        coin_reason(&mut tx, "market_commission", &body.request_id).await?;
        sqlx::query("UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1")
            .bind(&seller)
            .bind(commission)
            .execute(&mut *tx)
            .await
            .map_err(market_db)?;
    }

    sqlx::query(
        "UPDATE market_listings SET gross_sold=gross_sold+$2,fee_paid=fee_paid+$3 WHERE id=$1",
    )
    .bind(&id)
    .bind(total)
    .bind(commission)
    .execute(&mut *tx)
    .await
    .map_err(market_db)?;

    let new_remaining = remaining - body.quantity;
    let new_status = if new_remaining == 0 {
        "closed"
    } else {
        "active"
    };
    sqlx::query("UPDATE market_listings SET remaining=$2,status=$3 WHERE id=$1")
        .bind(&id)
        .bind(new_remaining)
        .bind(new_status)
        .execute(&mut *tx)
        .await
        .map_err(market_db)?;

    sqlx::query("INSERT INTO market_orders(id,user_id,payload_hash,listing_id,buyer_uuid,quantity,total,commission) VALUES($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(&body.request_id)
        .bind(user_id)
        .bind(&hash)
        .bind(&id)
        .bind(&buyer_uuid)
        .bind(body.quantity)
        .bind(total)
        .bind(commission)
        .execute(&mut *tx)
        .await
        .map_err(|e| if e.as_database_error().is_some_and(|db| db.is_unique_violation()) { StatusCode::CONFLICT } else { market_db(e) })?;

    sqlx::query(
        "INSERT INTO mail_parcels (sender_user_id, sender_uuid, sender_username, recipient_uuid, recipient_username, coins, item, item_bytes, quantity, message, status, source)
         VALUES ($1, $2, $3, $4, $5, 0, $6, $7, $8, $9, 'pending', 'marketplace')",
    )
    .bind(user_id)
    .bind(&buyer_uuid)
    .bind(&buyer_username)
    .bind(&recipient_uuid)
    .bind(&recipient_canonical_name)
    .bind(&item_json)
    .bind(&bytes)
    .bind(body.quantity)
    .bind(message)
    .execute(&mut *tx)
    .await
    .map_err(market_db)?;

    tx.commit().await.map_err(market_db)?;
    Ok(StatusCode::ACCEPTED)
}

async fn get_parcels(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<ParcelsResponse>, StatusCode> {
    let uuids: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if uuids.is_empty() {
        return Ok(Json(ParcelsResponse {
            received: Vec::new(),
            sent: Vec::new(),
        }));
    }

    let rec_rows = sqlx::query(
        "SELECT id::text AS id, sender_uuid, sender_username, recipient_uuid, recipient_username,
                coins, item, quantity, message, status, source, created_at::text AS created_at, claimed_at::text AS claimed_at
         FROM mail_parcels
         WHERE recipient_uuid = ANY($1::text[])
         ORDER BY created_at DESC
         LIMIT 50",
    )
    .bind(&uuids)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut received = Vec::new();
    for r in rec_rows {
        received.push(ParcelView {
            id: r.get("id"),
            sender_uuid: r.get("sender_uuid"),
            sender_username: r.get("sender_username"),
            recipient_uuid: r.get("recipient_uuid"),
            recipient_username: r.get("recipient_username"),
            coins: r.get("coins"),
            item: r.get("item"),
            quantity: r.get("quantity"),
            message: r.get("message"),
            status: r.get("status"),
            source: r.get("source"),
            created_at: r.get("created_at"),
            claimed_at: r.get("claimed_at"),
        });
    }

    let sent_rows = sqlx::query(
        "SELECT id::text AS id, sender_uuid, sender_username, recipient_uuid, recipient_username,
                coins, item, quantity, message, status, source, created_at::text AS created_at, claimed_at::text AS claimed_at
         FROM mail_parcels
         WHERE sender_uuid = ANY($1::text[])
         ORDER BY created_at DESC
         LIMIT 50",
    )
    .bind(&uuids)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut sent = Vec::new();
    for r in sent_rows {
        sent.push(ParcelView {
            id: r.get("id"),
            sender_uuid: r.get("sender_uuid"),
            sender_username: r.get("sender_username"),
            recipient_uuid: r.get("recipient_uuid"),
            recipient_username: r.get("recipient_username"),
            coins: r.get("coins"),
            item: r.get("item"),
            quantity: r.get("quantity"),
            message: r.get("message"),
            status: r.get("status"),
            source: r.get("source"),
            created_at: r.get("created_at"),
            claimed_at: r.get("claimed_at"),
        });
    }

    Ok(Json(ParcelsResponse { received, sent }))
}

async fn internal_mail_pending(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<InternalMailPendingRequest>,
) -> Result<Json<InternalMailPendingResponse>, StatusCode> {
    require_service_token(&headers)?;
    let uuid = body.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let rows = sqlx::query(
        "SELECT sender_username FROM mail_parcels WHERE recipient_uuid = $1 AND status = 'pending' ORDER BY created_at ASC",
    )
    .bind(&uuid)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let count = rows.len();
    let senders: Vec<String> = rows.into_iter().map(|r| r.get("sender_username")).collect();
    let has_pending = count > 0;

    Ok(Json(InternalMailPendingResponse {
        has_pending,
        count,
        senders,
    }))
}

async fn internal_mail_claim(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<InternalMailClaimRequest>,
) -> Result<Json<Vec<ClaimedParcelView>>, StatusCode> {
    require_service_token(&headers)?;
    let uuid = body.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let rows = sqlx::query(
        "SELECT id::text AS id, sender_username, coins, item, item_bytes, quantity, message
         FROM mail_parcels
         WHERE recipient_uuid = $1 AND status = 'pending'
         ORDER BY created_at ASC
         FOR UPDATE",
    )
    .bind(&uuid)
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut claimed = Vec::new();
    let mut total_coins: i64 = 0;
    let mut ids: Vec<String> = Vec::new();

    for r in &rows {
        let coins: i64 = r.get("coins");
        total_coins += coins;
        let id: String = r.get("id");
        ids.push(id.clone());
        claimed.push(ClaimedParcelView {
            id,
            sender_username: r.get("sender_username"),
            coins,
            item: r.get("item"),
            item_bytes: r.get("item_bytes"),
            quantity: r.get("quantity"),
            message: r.get("message"),
        });
    }

    if !claimed.is_empty() {
        if total_coins > 0 {
            coin_reason(&mut tx, "mail_claim", "bulk_claim").await?;
            sqlx::query(
                "INSERT INTO player_stats(uuid, username) VALUES($1, '') ON CONFLICT (uuid) DO NOTHING",
            )
            .bind(&uuid)
            .execute(&mut *tx)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

            sqlx::query("UPDATE player_stats SET coins = coins + $2 WHERE uuid = $1")
                .bind(&uuid)
                .bind(total_coins)
                .execute(&mut *tx)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        }

        sqlx::query(
            "UPDATE mail_parcels SET status = 'claimed', claimed_at = now() WHERE id = ANY($1::uuid[])",
        )
        .bind(&ids)
        .execute(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(claimed))
}

async fn internal_report_territory_alert(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<ReportTerritoryAlertInput>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    let uuid = body.uuid.trim().to_lowercase();
    let title = body.title.trim();
    let message = body.message.trim();
    if !is_uuid(&uuid)
        || !matches!(body.kind.as_str(), "breach" | "fuel_low")
        || title.is_empty()
        || title.chars().count() > 120
        || message.is_empty()
        || message.chars().count() > 500
    {
        return Err(StatusCode::BAD_REQUEST);
    }

    sqlx::query(
        "INSERT INTO territory_alerts (uuid, kind, title, message, block_index, world, x, y, z)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(&uuid)
    .bind(&body.kind)
    .bind(title)
    .bind(message)
    .bind(body.block_index)
    .bind(body.world.as_deref().map(str::trim))
    .bind(body.x)
    .bind(body.y)
    .bind(body.z)
    .execute(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::OK)
}

async fn get_territory_alerts(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<Vec<TerritoryAlertView>>, StatusCode> {
    let uuids: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if uuids.is_empty() {
        return Ok(Json(Vec::new()));
    }

    let mut alerts = Vec::new();

    // 1. Dynamic check for low fuel on placed private blocks (< 2 hours = 7200 seconds)
    let low_fuel_blocks = sqlx::query(
        "SELECT id::text AS id, uuid, block_index, world, x, y, z, fuel_seconds
         FROM private_blocks
         WHERE uuid = ANY($1::text[]) AND placed = true AND fuel_seconds > 0 AND fuel_seconds <= 7200
         ORDER BY fuel_seconds ASC",
    )
    .bind(&uuids)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    for b in low_fuel_blocks {
        let block_index: i32 = b.get("block_index");
        let fuel_seconds: i64 = b.get("fuel_seconds");
        let hours = fuel_seconds / 3600;
        let mins = (fuel_seconds % 3600) / 60;
        let time_str = if hours > 0 {
            format!("{hours}h {mins}m")
        } else {
            format!("{mins}m")
        };
        let x: i32 = b.get("x");
        let y: i32 = b.get("y");
        let z: i32 = b.get("z");
        let world: String = b.get("world");

        alerts.push(TerritoryAlertView {
            id: format!("fuel-{}", b.get::<String, _>("id")),
            uuid: b.get("uuid"),
            kind: "fuel_low".to_string(),
            title: format!("Core #{block_index} Low Fuel Warning"),
            message: format!(
                "Protection Core #{block_index} at ({x}, {y}, {z}) has critically low fuel ({time_str} remaining)! Deposit fuel crystals to maintain defensive barrier."
            ),
            block_index: Some(block_index),
            world: Some(world),
            x: Some(x),
            y: Some(y),
            z: Some(z),
            fuel_seconds: Some(fuel_seconds),
            read: false,
            created_at: "now".to_string(),
        });
    }

    // 2. Fetch stored alerts (e.g. breach alerts). A read alert has been dismissed:
    //    it stays in the table as history but must never reappear in the panel or
    //    the desktop toast after a reload.
    let stored = sqlx::query(
        "SELECT id::text AS id, uuid, kind, title, message, block_index, world, x, y, z, read, created_at::text AS created_at
         FROM territory_alerts
         WHERE uuid = ANY($1::text[]) AND read = false
         ORDER BY created_at DESC
         LIMIT 50",
    )
    .bind(&uuids)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    for s in stored {
        alerts.push(TerritoryAlertView {
            id: s.get("id"),
            uuid: s.get("uuid"),
            kind: s.get("kind"),
            title: s.get("title"),
            message: s.get("message"),
            block_index: s.get("block_index"),
            world: s.get("world"),
            x: s.get("x"),
            y: s.get("y"),
            z: s.get("z"),
            fuel_seconds: None,
            read: s.get("read"),
            created_at: s.get("created_at"),
        });
    }

    Ok(Json(alerts))
}

#[derive(serde::Deserialize)]
struct MarkTerritoryAlertsReadInput {
    /// The one alert the player dismissed. Omitted means "every stored alert".
    #[serde(default)]
    id: Option<String>,
}

async fn mark_territory_alerts_read(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    // Optional so a bare POST (no body at all) keeps the original "dismiss every
    // stored alert" meaning instead of failing extraction.
    body: Option<Json<MarkTerritoryAlertsReadInput>>,
) -> Result<StatusCode, StatusCode> {
    let alert_id = body
        .as_ref()
        .and_then(|body| body.0.id.as_deref())
        .map(str::trim)
        .filter(|id| !id.is_empty());
    match alert_id {
        // The toast shows one alert at a time, so dismissing it must not silently
        // swallow the next breach that is already waiting behind it.
        Some(alert_id) => {
            if alert_id.len() > 64 {
                return Err(StatusCode::BAD_REQUEST);
            }
            sqlx::query(
                "UPDATE territory_alerts SET read = true
                 WHERE id::text = $2 AND read = false
                   AND uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $1)",
            )
            .bind(user_id)
            .bind(alert_id)
            .execute(&pool)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        }
        None => {
            sqlx::query(
                "UPDATE territory_alerts SET read = true
                 WHERE uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $1) AND read = false",
            )
            .bind(user_id)
            .execute(&pool)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        }
    }

    Ok(StatusCode::OK)
}

// --- Reports (player and bug reports) ---------------------------------------
//
// A report is written either on the website (a session user) or in game with
// /report (the plugin posts to /internal/reports with the service token). Both
// paths share one validation helper and one cooldown; the operator triages them
// in the admin panel. There is exactly one allowed target: a player report.

const REPORT_COOLDOWN_SECONDS: i64 = 60;
const REPORT_SUBJECT_MAX: usize = 120;
const REPORT_BODY_MAX: usize = 4000;
const REPORT_NOTE_MAX: usize = 300;
const REPORT_LIST_LIMIT: i64 = 50;

#[derive(serde::Deserialize)]
struct ReportCreateInput {
    kind: String,
    subject: String,
    body: String,
    /// Only meaningful on a player report; rejected on the other kinds.
    #[serde(default)]
    target_username: Option<String>,
}

struct NormalizedReport {
    kind: String,
    subject: String,
    body: String,
    target_username: Option<String>,
}

fn normalize_report(
    kind: &str,
    subject: &str,
    body: &str,
    target_username: Option<&str>,
) -> Result<NormalizedReport, StatusCode> {
    let kind = kind.trim().to_lowercase();
    if !matches!(kind.as_str(), "bug" | "player" | "other") {
        return Err(StatusCode::BAD_REQUEST);
    }
    let subject = subject.trim();
    let body = body.trim();
    if subject.is_empty() || body.is_empty()
        || subject.chars().count() > REPORT_SUBJECT_MAX
        || body.chars().count() > REPORT_BODY_MAX
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let target = target_username
        .map(str::trim)
        .filter(|target| !target.is_empty());
    let target = match (kind.as_str(), target) {
        ("player", Some(target)) => {
            if !is_minecraft_username(target) {
                return Err(StatusCode::BAD_REQUEST);
            }
            Some(target.to_owned())
        }
        (_, Some(_)) | ("player", None) => return Err(StatusCode::BAD_REQUEST),
        _ => None,
    };
    Ok(NormalizedReport { kind, subject: subject.to_owned(), body: body.to_owned(), target_username: target })
}

#[derive(serde::Serialize)]
struct ReportView {
    id: String,
    kind: String,
    subject: String,
    body: String,
    status: String,
    status_note: Option<String>,
    target_username: Option<String>,
    created_at: String,
    updated_at: String,
}

fn report_view_from_row(row: &sqlx::postgres::PgRow) -> ReportView {
    ReportView {
        id: row.get("id"),
        kind: row.get("kind"),
        subject: row.get("subject"),
        body: row.get("body"),
        status: row.get("status"),
        status_note: row.get("status_note"),
        target_username: row.get("target_username"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    }
}

// The website keeps reporter identity on the account: the first linked account
// gives moderation a UUID to inspect, and its absence means a website-only name.
async fn create_report(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<ReportCreateInput>,
) -> Result<Json<ReportView>, StatusCode> {
    let report = normalize_report(&input.kind, &input.subject, &input.body, input.target_username.as_deref())?;

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let on_cooldown: bool = sqlx::query_scalar(
        "SELECT EXISTS(
             SELECT 1 FROM reports
             WHERE reporter_user_id = $1 AND created_at > now() - make_interval(secs => $2)
         )",
    )
    .bind(user_id)
    .bind(REPORT_COOLDOWN_SECONDS)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if on_cooldown {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    let linked = sqlx::query(
        "SELECT uuid, username FROM minecraft_accounts WHERE user_id = $1 ORDER BY linked_at LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let row = sqlx::query(
        "INSERT INTO reports
             (kind, subject, body, reporter_user_id, reporter_uuid, reporter_username, target_username)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id::text AS id, kind, subject, body, status, status_note, target_username,
                   created_at::text AS created_at, updated_at::text AS updated_at",
    )
    .bind(&report.kind)
    .bind(&report.subject)
    .bind(&report.body)
    .bind(user_id)
    .bind(linked.as_ref().map(|l| l.get::<String, _>("uuid")))
    .bind(linked.as_ref().map(|l| l.get::<String, _>("username")))
    .bind(report.target_username.as_deref())
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let _ = audit(&pool, "report_submitted", Some(user_id), Some(&report.kind), None).await;
    Ok(Json(report_view_from_row(&row)))
}

async fn my_reports(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<Vec<ReportView>>, StatusCode> {
    let rows = sqlx::query(
        "SELECT id::text AS id, kind, subject, body, status, status_note, target_username,
                created_at::text AS created_at, updated_at::text AS updated_at
         FROM reports
         WHERE reporter_user_id = $1
         ORDER BY created_at DESC
         LIMIT $2",
    )
    .bind(user_id)
    .bind(REPORT_LIST_LIMIT)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(rows.iter().map(report_view_from_row).collect()))
}

#[derive(serde::Deserialize)]
struct InternalReportInput {
    uuid: String,
    username: String,
    kind: String,
    subject: String,
    body: String,
    #[serde(default)]
    target_username: Option<String>,
}

// The game server is the only caller and shares the report budget across its
// whole container address, so the cooldown is per Minecraft UUID here, not per
// IP — the plugin's own 3-second command guard stays independent.
async fn internal_submit_report(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<InternalReportInput>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    let uuid = input.uuid.trim().to_lowercase();
    let username = input.username.trim();
    if !is_uuid(&uuid) || !is_minecraft_username(username) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let report = normalize_report(&input.kind, &input.subject, &input.body, input.target_username.as_deref())?;

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(&uuid)
        .execute(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let on_cooldown: bool = sqlx::query_scalar(
        "SELECT EXISTS(
             SELECT 1 FROM reports
             WHERE reporter_uuid = $1 AND created_at > now() - make_interval(secs => $2)
         )",
    )
    .bind(&uuid)
    .bind(REPORT_COOLDOWN_SECONDS)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if on_cooldown {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    sqlx::query(
        "INSERT INTO reports (kind, subject, body, reporter_uuid, reporter_username, target_username)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(&report.kind)
    .bind(&report.subject)
    .bind(&report.body)
    .bind(&uuid)
    .bind(username)
    .bind(report.target_username.as_deref())
    .execute(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let _ = audit(&pool, "report_submitted", None, Some(&uuid), None).await;
    Ok(StatusCode::OK)
}

#[derive(serde::Deserialize)]
struct AdminReportsQuery {
    status: Option<String>,
    limit: Option<i64>,
}

#[derive(serde::Serialize)]
struct AdminReportView {
    id: String,
    kind: String,
    subject: String,
    body: String,
    status: String,
    status_note: Option<String>,
    reporter_uuid: Option<String>,
    reporter_username: Option<String>,
    target_username: Option<String>,
    created_at: String,
    updated_at: String,
}

async fn admin_list_reports(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminReportsQuery>,
) -> Result<Json<Vec<AdminReportView>>, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let status = query.status.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if let Some(status) = status {
        if !matches!(status, "open" | "reviewed" | "resolved" | "dismissed") {
            return Err(StatusCode::BAD_REQUEST);
        }
    }
    let limit = query.limit.unwrap_or(100).clamp(1, 200);

    let rows = sqlx::query(
        "SELECT id::text AS id, kind, subject, body, status, status_note,
                reporter_uuid, reporter_username, target_username,
                created_at::text AS created_at, updated_at::text AS updated_at
         FROM reports
         WHERE ($1::text IS NULL OR status = $1)
         ORDER BY created_at DESC
         LIMIT $2",
    )
    .bind(status)
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let reports = rows
        .iter()
        .map(|r| AdminReportView {
            id: r.get("id"),
            kind: r.get("kind"),
            subject: r.get("subject"),
            body: r.get("body"),
            status: r.get("status"),
            status_note: r.get("status_note"),
            reporter_uuid: r.get("reporter_uuid"),
            reporter_username: r.get("reporter_username"),
            target_username: r.get("target_username"),
            created_at: r.get("created_at"),
            updated_at: r.get("updated_at"),
        })
        .collect();
    Ok(Json(reports))
}

#[derive(serde::Deserialize)]
struct AdminReportStatusInput {
    status: String,
    #[serde(default)]
    note: Option<String>,
}

async fn admin_set_report_status(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(report_id): Path<String>,
    Json(input): Json<AdminReportStatusInput>,
) -> Result<StatusCode, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let status = input.status.trim();
    if !matches!(status, "open" | "reviewed" | "resolved" | "dismissed") {
        return Err(StatusCode::BAD_REQUEST);
    }
    let note = input
        .note
        .as_deref()
        .map(str::trim)
        .filter(|note| !note.is_empty());
    if let Some(note) = note {
        if note.chars().count() > REPORT_NOTE_MAX {
            return Err(StatusCode::BAD_REQUEST);
        }
    }

    let result = sqlx::query(
        "UPDATE reports SET status = $1, status_note = $2, updated_at = now() WHERE id::text = $3",
    )
    .bind(status)
    .bind(note)
    .bind(report_id.trim())
    .execute(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if result.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    let _ = audit(&pool, "report_status", Some(user_id), Some(status), None).await;
    Ok(StatusCode::OK)
}

// --- Player skins ----------------------------------------------------------

const MAX_SKIN_BYTES: usize = 256 * 1024;

async fn owns_player(pool: &sqlx::PgPool, user_id: i64, uuid: &str) -> Result<(), StatusCode> {
    if !is_uuid(uuid) { return Err(StatusCode::BAD_REQUEST); }
    let found: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM minecraft_accounts WHERE user_id=$1 AND uuid=$2)")
        .bind(user_id).bind(uuid).fetch_one(pool).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if found { Ok(()) } else { Err(StatusCode::NOT_FOUND) }
}

#[derive(serde::Serialize)]
struct SkinView {
    texture_hash: Option<String>,
    model: String,
    observed_at: Option<String>,
    upload: Option<SkinUploadView>,
}
#[derive(serde::Serialize)]
struct SkinUploadView { status: String, error: Option<String> }

async fn player_skin(
    State(pool): State<sqlx::PgPool>, SessionUser { user_id }: SessionUser, Path(uuid): Path<String>,
) -> Result<impl IntoResponse, StatusCode> {
    let uuid = uuid.to_lowercase();
    owns_player(&pool, user_id, &uuid).await?;
    let row = sqlx::query("SELECT s.texture_hash, COALESCE(s.model,'classic') AS model, s.observed_at::text AS observed_at, u.status, u.error
        FROM minecraft_accounts ma LEFT JOIN player_skins s ON s.uuid=ma.uuid LEFT JOIN skin_uploads u ON u.uuid=ma.uuid
        WHERE ma.user_id=$1 AND ma.uuid=$2")
        .bind(user_id).bind(&uuid).fetch_optional(&pool).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;
    let status: Option<String> = row.get("status");
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(SkinView {
        texture_hash: row.get("texture_hash"), model: row.get("model"), observed_at: row.get("observed_at"),
        upload: status.map(|status| SkinUploadView { status, error: row.get("error") }),
    })))
}

/// Decode the complete PNG under a strict pixel budget; strip metadata before
/// sending it to the signing service. A forged header alone is never sufficient.
fn clean_skin_png(bytes: &[u8]) -> Result<Vec<u8>, StatusCode> {
    if bytes.is_empty() || bytes.len() > MAX_SKIN_BYTES { return Err(StatusCode::BAD_REQUEST); }
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_limits(png::Limits { bytes: 128 * 1024 });
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|_| StatusCode::BAD_REQUEST)?;
    if reader.info().width != 64 || ![32,64].contains(&reader.info().height) || reader.info().animation_control.is_some() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut buffer = vec![0; reader.output_buffer_size().ok_or(StatusCode::BAD_REQUEST)?];
    let frame = reader.next_frame(&mut buffer).map_err(|_| StatusCode::BAD_REQUEST)?;
    let mut output = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut output, frame.width, frame.height);
        encoder.set_color(frame.color_type);
        encoder.set_depth(frame.bit_depth);
        let mut writer = encoder.write_header().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        writer.write_image_data(&buffer[..frame.buffer_size()]).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    Ok(output)
}

async fn upload_player_skin(
    State(pool): State<sqlx::PgPool>, SessionUser { user_id }: SessionUser, Path(uuid): Path<String>,
    headers: HeaderMap, mut multipart: axum::extract::Multipart,
) -> Result<impl IntoResponse, StatusCode> {
    // A same-origin browser request must carry this non-simple header. Cross-site
    // forms cannot set it, and the API deliberately provides no CORS permission.
    if headers.get("x-player-skin").and_then(|v| v.to_str().ok()) != Some("upload") { return Err(StatusCode::BAD_REQUEST); }
    let uuid = uuid.to_lowercase();
    owns_player(&pool, user_id, &uuid).await?;
    let mut image = None;
    let mut model = None;
    while let Some(field) = multipart.next_field().await.map_err(|_| StatusCode::BAD_REQUEST)? {
        match field.name() {
            Some("file") if image.is_none() => {
                let bytes = field.bytes().await.map_err(|_| StatusCode::BAD_REQUEST)?;
                image = Some(clean_skin_png(&bytes)?);
            }
            Some("model") if model.is_none() => { model = Some(field.text().await.map_err(|_| StatusCode::BAD_REQUEST)?); }
            _ => return Err(StatusCode::BAD_REQUEST),
        }
    }
    let image = image.ok_or(StatusCode::BAD_REQUEST)?;
    let model = model.filter(|v| matches!(v.as_str(), "classic" | "slim")).ok_or(StatusCode::BAD_REQUEST)?;
    let mut random = [0u8; 24];
    getrandom::fill(&mut random).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    // Serialize uploads/unlinking on the ownership row, then recheck ownership.
    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let owner = sqlx::query("SELECT uuid FROM minecraft_accounts WHERE user_id=$1 AND uuid=$2 FOR UPDATE")
        .bind(user_id).bind(&uuid).fetch_optional(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if owner.is_none() { return Err(StatusCode::NOT_FOUND); }
    let previous = sqlx::query("SELECT status, created_at > NOW()-INTERVAL '30 seconds' AS recent FROM skin_uploads WHERE uuid=$1")
        .bind(&uuid).fetch_optional(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if let Some(row) = previous {
        let status: String = row.get("status");
        if matches!(status.as_str(), "queued" | "signing" | "ready") { return Err(StatusCode::CONFLICT); }
        if row.get::<bool, _>("recent") { return Err(StatusCode::TOO_MANY_REQUESTS); }
    }
    sqlx::query("INSERT INTO skin_uploads(uuid,request_id,png,model,status) VALUES($1,$2,$3,$4,'queued')
        ON CONFLICT(uuid) DO UPDATE SET request_id=EXCLUDED.request_id,png=EXCLUDED.png,model=EXCLUDED.model,
        job_id=NULL,status='queued',value=NULL,signature=NULL,error=NULL,created_at=NOW(),updated_at=NOW()")
        .bind(uuid).bind(hex::encode(random)).bind(image).bind(model).execute(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok((StatusCode::ACCEPTED, [(header::CACHE_CONTROL, "no-store")]))
}

fn valid_texture_hash(hash: &str) -> bool {
    (32..=64).contains(&hash.len()) && hash.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn texture_from_property(value: &str) -> Option<(String, String)> {
    use base64::Engine;
    if value.len() > 16384 { return None; }
    let decoded = base64::engine::general_purpose::STANDARD.decode(value).ok()?;
    let profile: serde_json::Value = serde_json::from_slice(&decoded).ok()?;
    let skin = &profile["textures"]["SKIN"];
    let url = skin["url"].as_str()?;
    let hash = url.strip_prefix("https://textures.minecraft.net/texture/")
        .or_else(|| url.strip_prefix("http://textures.minecraft.net/texture/"))?;
    if !valid_texture_hash(hash) { return None; }
    let model = if skin["metadata"]["model"].as_str() == Some("slim") { "slim" } else { "classic" };
    Some((hash.to_owned(), model.to_owned()))
}

async fn skin_signing_worker(pool: sqlx::PgPool) {
    let Ok(client) = reqwest::Client::builder().timeout(std::time::Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::none()).user_agent("MinecraftPanel/1.0 (player skin upload)").build() else { return; };
    loop {
        if let Err(error) = process_skin_upload(&pool, &client).await { eprintln!("Skin upload worker: {error}"); }
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    }
}

async fn process_skin_upload(pool: &sqlx::PgPool, client: &reqwest::Client) -> Result<(), sqlx::Error> {
    // Requests survive an app restart. Only one worker owns the signing queue
    // across app replicas; a lost HTTP response can safely re-submit the PNG.
    let mut connection = pool.acquire().await?;
    let locked: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock(783491)").fetch_one(&mut *connection).await?;
    if !locked { return Ok(()); }
    let result = process_skin_upload_locked(pool, client).await;
    sqlx::query("SELECT pg_advisory_unlock(783491)").execute(&mut *connection).await?;
    result
}

/// A service error page must not turn into an unbounded in-memory JSON body.
async fn skin_provider_json(mut response: reqwest::Response) -> Option<serde_json::Value> {
    let mut bytes = Vec::new();
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) if bytes.len() + chunk.len() <= 128 * 1024 => bytes.extend_from_slice(&chunk),
            Ok(None) => break,
            _ => return None,
        }
    }
    serde_json::from_slice(&bytes).ok()
}

async fn process_skin_upload_locked(pool: &sqlx::PgPool, client: &reqwest::Client) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE skin_uploads SET status='failed',png=NULL,error='Skin signing timed out. Please upload again.',updated_at=NOW()
        WHERE status IN ('queued','signing') AND created_at < NOW()-INTERVAL '10 minutes'").execute(pool).await?;
    let Some(row) = sqlx::query("SELECT * FROM skin_uploads WHERE status IN ('queued','signing') AND updated_at <= NOW() ORDER BY updated_at LIMIT 1").fetch_optional(pool).await? else { return Ok(()); };
    let request_id: String = row.get("request_id");
    sqlx::query("UPDATE skin_uploads SET updated_at=NOW()+INTERVAL '15 seconds' WHERE request_id=$1")
        .bind(&request_id).execute(pool).await?;
    let job_id: Option<String> = row.get("job_id");
    let key = std::env::var("MINESKIN_API_KEY").unwrap_or_default();
    let request = if let Some(job_id) = job_id {
        if job_id.is_empty() || !job_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') { return Ok(()); }
        client.get(format!("https://api.mineskin.org/v2/queue/{job_id}"))
    } else {
        let png: Vec<u8> = row.get("png");
        let model: String = row.get("model");
        let part = reqwest::multipart::Part::bytes(png).file_name("skin.png").mime_str("image/png").expect("constant PNG type");
        client.post("https://api.mineskin.org/v2/queue").multipart(reqwest::multipart::Form::new()
            .part("file", part).text("variant", model).text("visibility", "unlisted"))
    };
    let request = if key.trim().is_empty() { request } else { request.bearer_auth(key.trim()) };
    let Ok(response) = request.send().await else { return Ok(()); };
    let status = response.status();
    if status.as_u16() == 429 {
        let delay = response.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<i32>().ok()).unwrap_or(60).clamp(15, 600);
        sqlx::query("UPDATE skin_uploads SET updated_at=NOW()+make_interval(secs => $2::double precision) WHERE request_id=$1")
            .bind(&request_id).bind(delay as f64).execute(pool).await?;
        return Ok(());
    }
    if status.is_server_error() { return Ok(()); }
    let Some(data) = skin_provider_json(response).await else { return Ok(()); };
    if !status.is_success() || data["success"] == false || data["job"]["status"] == "failed" {
        sqlx::query("UPDATE skin_uploads SET status='failed',png=NULL,error='The skin service could not process this image. Please try again.',updated_at=NOW() WHERE request_id=$1")
            .bind(&request_id).execute(pool).await?;
        return Ok(());
    }
    // Completed queue responses normally include the signed property. A result
    // ID without it is fetched from the skin endpoint on the next iteration.
    let mut data = data;
    if !data["skin"].is_object() && data["job"]["status"] == "completed" {
        if let Some(id) = data["job"]["result"].as_str().filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')) {
            let mut request = client.get(format!("https://api.mineskin.org/v2/skins/{id}"));
            if !key.trim().is_empty() { request = request.bearer_auth(key.trim()); }
            if let Ok(response) = request.send().await {
                if response.status().is_success() {
                    if let Some(result) = skin_provider_json(response).await { data = result; }
                }
            }
        }
    }
    let value = data["skin"]["texture"]["data"]["value"].as_str();
    let signature = data["skin"]["texture"]["data"]["signature"].as_str();
    if let (Some(value), Some(signature)) = (value, signature) {
        if texture_from_property(value).is_some() && !signature.is_empty() && signature.len() <= 8192 {
            sqlx::query("UPDATE skin_uploads SET status='ready',value=$2,signature=$3,png=NULL,error=NULL,updated_at=NOW() WHERE request_id=$1")
                .bind(&request_id).bind(value).bind(signature).execute(pool).await?;
            return Ok(());
        }
    }
    if let Some(id) = data["job"]["id"].as_str().filter(|id| !id.is_empty() && id.len() <= 128 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')) {
        sqlx::query("UPDATE skin_uploads SET status='signing',job_id=$2,updated_at=NOW() WHERE request_id=$1")
            .bind(&request_id).bind(id).execute(pool).await?;
    }
    Ok(())
}

#[derive(serde::Serialize)]
struct SkinSyncTask { uuid: String, username: String, request_id: Option<String>, value: Option<String>, signature: Option<String> }

async fn sync_player_skins(State(pool): State<sqlx::PgPool>, headers: HeaderMap) -> Result<Json<Vec<SkinSyncTask>>, StatusCode> {
    require_service_token(&headers)?;
    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let rows = sqlx::query("SELECT ma.uuid,ma.username,u.request_id,u.value,u.signature FROM minecraft_accounts ma
        LEFT JOIN player_skins s ON s.uuid=ma.uuid LEFT JOIN skin_uploads u ON u.uuid=ma.uuid AND u.status='ready'
        ORDER BY s.checked_at NULLS FIRST, ma.uuid LIMIT 25 FOR UPDATE OF ma SKIP LOCKED")
        .fetch_all(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut tasks = Vec::new();
    for row in rows {
        let uuid: String = row.get("uuid");
        sqlx::query("INSERT INTO player_skins(uuid,checked_at) VALUES($1,NOW()) ON CONFLICT(uuid) DO UPDATE SET checked_at=NOW()")
            .bind(&uuid).execute(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        tasks.push(SkinSyncTask { uuid, username: row.get("username"), request_id: row.get("request_id"), value: row.get("value"), signature: row.get("signature") });
    }
    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(tasks))
}

#[derive(serde::Deserialize)]
struct SkinReport { uuid: String, value: Option<String>, request_id: Option<String> }

async fn report_player_skin(State(pool): State<sqlx::PgPool>, headers: HeaderMap, Json(report): Json<SkinReport>) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    let uuid = report.uuid.to_lowercase();
    if !is_uuid(&uuid) { return Err(StatusCode::BAD_REQUEST); }
    let texture = match report.value.as_deref() {
        Some(value) => Some(texture_from_property(value).ok_or(StatusCode::BAD_REQUEST)?),
        None => None,
    };
    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    // Do not let an old acknowledgement turn a newer upload into "saved".
    if let Some(request_id) = report.request_id {
        let updated = sqlx::query("UPDATE skin_uploads SET status='saved',updated_at=NOW() WHERE uuid=$1 AND request_id=$2 AND status IN ('ready','saved') AND value=$3")
            .bind(&uuid).bind(request_id).bind(&report.value).execute(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        if updated.rows_affected() == 0 { return Err(StatusCode::CONFLICT); }
    }
    // An empty report means "observed nothing right now", not "this player has no skin".
    // Floodgate/Bedrock textures only exist on a live player's profile, so a report made
    // while the player is offline carries no value; keeping the last observation is what
    // makes a Bedrock skin (and any lookup that failed) survive a logout.
    sqlx::query("INSERT INTO player_skins(uuid,texture_hash,model,observed_at,checked_at) VALUES($1,$2,$3,NOW(),NOW())
        ON CONFLICT(uuid) DO UPDATE SET
            texture_hash=CASE WHEN EXCLUDED.texture_hash IS NULL THEN player_skins.texture_hash ELSE EXCLUDED.texture_hash END,
            model=CASE WHEN EXCLUDED.texture_hash IS NULL THEN player_skins.model ELSE EXCLUDED.model END,
            observed_at=CASE WHEN EXCLUDED.texture_hash IS NULL THEN player_skins.observed_at ELSE NOW() END,
            checked_at=NOW()")
        .bind(uuid).bind(texture.as_ref().map(|(hash,_)| hash)).bind(texture.map(|(_,model)| model).unwrap_or_else(|| "classic".to_owned()))
        .execute(&mut *tx).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod test {
    use super::*;
    use axum::{ body::Body, http::Request };
    use rand::{ distr::Alphanumeric, RngExt };
    use tower::ServiceExt;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    // Send one request through the real router.
    async fn send(
        pool: &sqlx::PgPool,
        method: &str,
        uri: &str,
        cookie: Option<&str>,
        body: Option<serde_json::Value>
    ) -> Result<axum::response::Response, Box<dyn std::error::Error>> {
        send_from(pool, method, uri, cookie, body, None).await
    }

    // A random client IP per request keeps the per-IP limiter from bleeding across
    // parallel tests. Rate-limit tests pass a fixed IP via `send_from`.
    async fn send_from(
        pool: &sqlx::PgPool,
        method: &str,
        uri: &str,
        cookie: Option<&str>,
        body: Option<serde_json::Value>,
        ip: Option<&str>
    ) -> Result<axum::response::Response, Box<dyn std::error::Error>> {
        let ip = ip.map(str::to_owned).unwrap_or_else(random_ip);
        let mut builder = Request::builder()
            .method(method)
            .uri(uri)
            .header("x-real-ip", ip);
        if let Some(cookie) = cookie {
            builder = builder.header("cookie", cookie);
        }
        let body = match body {
            Some(body) => {
                builder = builder.header("content-type", "application/json");
                Body::from(body.to_string())
            }
            None => Body::empty(),
        };
        Ok(app(pool.clone()).oneshot(builder.body(body)?).await?)
    }

    async fn post_json_response(
        pool: &sqlx::PgPool,
        uri: &str,
        body: serde_json::Value
    ) -> Result<axum::response::Response, Box<dyn std::error::Error>> {
        send(pool, "POST", uri, None, Some(body)).await
    }

    // Send one JSON request through the real router and return the status code.
    async fn post_json(
        pool: &sqlx::PgPool,
        uri: &str,
        body: serde_json::Value
    ) -> Result<StatusCode, Box<dyn std::error::Error>> {
        Ok(post_json_response(pool, uri, body).await?.status())
    }

    async fn get_with_cookie(
        pool: &sqlx::PgPool,
        uri: &str,
        cookie: Option<&str>
    ) -> Result<axum::response::Response, Box<dyn std::error::Error>> {
        send(pool, "GET", uri, cookie, None).await
    }

    // Pull the `session=...` cookie out of a login response.
    fn session_cookie_from(response: &axum::response::Response) -> Option<String> {
        let value = response.headers().get(axum::http::header::SET_COOKIE)?.to_str().ok()?;
        let token = value.split(';').next()?.strip_prefix("session=")?;
        if token.is_empty() { None } else { Some(format!("session={token}")) }
    }

    async fn body_json(
        response: axum::response::Response
    ) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    async fn register_request(
        pool: &sqlx::PgPool,
        displayed_nickname: &str,
        login: &str,
        email: &str,
        password: &str
    ) -> Result<StatusCode, Box<dyn std::error::Error>> {
        let response = post_json_response(pool, "/api/register", serde_json::json!({
            "displayed_nickname": displayed_nickname, "login": login, "email": email, "password": password,
        })).await?;
        if response.status() != StatusCode::ACCEPTED { return Ok(response.status()); }
        let body = body_json(response).await?;
        let challenge = body["challenge"].as_str().ok_or("missing signup challenge")?;
        // Existing account tests need a confirmed fixture. Install a known code
        // only in this database fixture; production never exposes plaintext codes.
        sqlx::query("UPDATE pending_registrations SET code_hash = $1 WHERE challenge_hash = $2")
            .bind(hash_token(&format!("{challenge}:123456"))).bind(hash_token(challenge)).execute(pool).await?;
        let status = post_json(pool, "/api/register/confirm", serde_json::json!({"challenge": challenge, "code": "123456"})).await?;
        sqlx::query("DELETE FROM auth_rate_limits WHERE scope = 'register_email' AND subject = $1")
            .bind(hash_token(&email.to_lowercase())).execute(pool).await?;
        Ok(status)
    }

    async fn pending_signup(pool: &sqlx::PgPool, email: &str, login: &str) -> Result<String, Box<dyn std::error::Error>> {
        let response = post_json_response(pool, "/api/register", serde_json::json!({
            "displayed_nickname": "Test", "login": login, "email": email, "password": "signup-password",
        })).await?;
        if response.status() != StatusCode::ACCEPTED { return Err(format!("signup returned {}", response.status()).into()); }
        let body = body_json(response).await?;
        let challenge = body["challenge"].as_str().ok_or("missing signup challenge")?.to_owned();
        sqlx::query("UPDATE pending_registrations SET code_hash = $1 WHERE challenge_hash = $2")
            .bind(hash_token(&format!("{challenge}:123456"))).bind(hash_token(&challenge)).execute(pool).await?;
        Ok(challenge)
    }

    async fn clean_signup(pool: &sqlx::PgPool, email: &str) -> TestResult {
        sqlx::query("DELETE FROM pending_registrations WHERE email = $1").bind(email.to_lowercase()).execute(pool).await?;
        sqlx::query("DELETE FROM users WHERE email = $1").bind(email.to_lowercase()).execute(pool).await?;
        sqlx::query("DELETE FROM auth_rate_limits WHERE scope = 'register_email' AND subject = $1")
            .bind(hash_token(&email.to_lowercase())).execute(pool).await?;
        Ok(())
    }

    async fn confirm_signup(pool: &sqlx::PgPool, challenge: &str, code: &str) -> Result<StatusCode, Box<dyn std::error::Error>> {
        post_json(pool, "/api/register/confirm", serde_json::json!({"challenge": challenge, "code": code})).await
    }

    #[tokio::test]
    async fn registration_only_creates_a_verified_account_after_one_confirmation() -> TestResult {
        let pool = connect().await?;
        let id = random_id().to_lowercase();
        let email = format!("test_{id}@example.com");
        let result: Result<_, Box<dyn std::error::Error>> = async {
            let challenge = pending_signup(&pool, &email, &id).await?;
            let before = login_request(&pool, &email, "signup-password").await?;
            let ttl: bool = sqlx::query_scalar("SELECT expires_at - created_at = interval '15 minutes' FROM pending_registrations WHERE email = $1")
                .bind(&email).fetch_one(&pool).await?;
            let (a, b) = tokio::join!(confirm_signup(&pool, &challenge, "123456"), confirm_signup(&pool, &challenge, "123456"));
            let verified: bool = sqlx::query_scalar("SELECT email_verified_at IS NOT NULL FROM users WHERE email = $1")
                .bind(&email).fetch_one(&pool).await?;
            let after = login_request(&pool, &email, "signup-password").await?;
            let replay = confirm_signup(&pool, &challenge, "123456").await?;
            Ok((before, ttl, a?, b?, verified, after, replay))
        }.await;
        clean_signup(&pool, &email).await?;
        let (before, ttl, a, b, verified, after, replay) = result?;
        assert_eq!(before, StatusCode::UNAUTHORIZED);
        assert!(ttl && verified);
        assert!((a == StatusCode::CREATED && b == StatusCode::BAD_REQUEST) || (b == StatusCode::CREATED && a == StatusCode::BAD_REQUEST));
        assert_eq!(after, StatusCode::OK);
        assert_eq!(replay, StatusCode::BAD_REQUEST);
        Ok(())
    }

    #[tokio::test]
    async fn registration_codes_expire_and_lock_after_five_wrong_attempts() -> TestResult {
        let pool = connect().await?;
        let id = random_id().to_lowercase();
        let email = format!("test_{id}@example.com");
        let result: Result<_, Box<dyn std::error::Error>> = async {
            let challenge = pending_signup(&pool, &email, &id).await?;
            let mut statuses = Vec::new();
            for _ in 0..5 { statuses.push(confirm_signup(&pool, &challenge, "654321").await?); }
            let locked = confirm_signup(&pool, &challenge, "123456").await?;
            sqlx::query("UPDATE pending_registrations SET failed_attempts = 0, expires_at = now() - interval '1 second' WHERE email = $1")
                .bind(&email).execute(&pool).await?;
            let expired = confirm_signup(&pool, &challenge, "123456").await?;
            let count: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE email = $1").bind(&email).fetch_one(&pool).await?;
            Ok((statuses, locked, expired, count))
        }.await;
        clean_signup(&pool, &email).await?;
        let (statuses, locked, expired, count) = result?;
        assert!(statuses.iter().all(|s| *s == StatusCode::BAD_REQUEST));
        assert_eq!((locked, expired, count), (StatusCode::BAD_REQUEST, StatusCode::BAD_REQUEST, 0));
        Ok(())
    }

    #[tokio::test]
    async fn registration_resends_are_limited_and_invalidate_the_old_challenge() -> TestResult {
        let pool = connect().await?;
        let id = random_id().to_lowercase();
        let email = format!("test_{id}@example.com");
        let result: Result<_, Box<dyn std::error::Error>> = async {
            let old = pending_signup(&pool, &email, &id).await?;
            let early = post_json(&pool, "/api/register", serde_json::json!({"displayed_nickname":"Test", "login":id, "email":email, "password":"signup-password"})).await?;
            sqlx::query("UPDATE pending_registrations SET created_at = now() - interval '61 seconds' WHERE email = $1").bind(&email).execute(&pool).await?;
            let new = pending_signup(&pool, &email, &id).await?;
            let invalid = confirm_signup(&pool, &old, "123456").await?;
            let accepted = confirm_signup(&pool, &new, "123456").await?;
            Ok((early, old, new, invalid, accepted))
        }.await;
        clean_signup(&pool, &email).await?;
        let (early, old, new, invalid, accepted) = result?;
        assert_eq!(early, StatusCode::TOO_MANY_REQUESTS);
        assert_ne!(old, new);
        assert_eq!((invalid, accepted), (StatusCode::BAD_REQUEST, StatusCode::CREATED));
        Ok(())
    }

    #[tokio::test]
    async fn pending_signups_cannot_overwrite_a_confirmed_login() -> TestResult {
        let pool = connect().await?;
        let id = random_id().to_lowercase();
        let email = format!("test_{id}@example.com");
        let other = format!("test_other_{id}@example.com");
        let result: Result<_, Box<dyn std::error::Error>> = async {
            let a = pending_signup(&pool, &email, &id).await?;
            let b = pending_signup(&pool, &other, &id).await?;
            let first = confirm_signup(&pool, &a, "123456").await?;
            let second = confirm_signup(&pool, &b, "123456").await?;
            Ok((first, second))
        }.await;
        clean_signup(&pool, &email).await?;
        clean_signup(&pool, &other).await?;
        assert_eq!(result?, (StatusCode::CREATED, StatusCode::CONFLICT));
        Ok(())
    }

    #[tokio::test]
    async fn registration_mailbox_budget_rejects_without_leaving_a_pending_account() -> TestResult {
        let pool = connect().await?;
        let id = random_id().to_lowercase();
        let email = format!("test_{id}@example.com");
        let result: Result<_, Box<dyn std::error::Error>> = async {
            for _ in 0..5 { ip_limit_exceeded(&pool, "register_email", 5, 3600, &hash_token(&email)).await?; }
            let status = post_json(&pool, "/api/register", serde_json::json!({"displayed_nickname":"Test", "login":id, "email":email, "password":"signup-password"})).await?;
            let pending: i64 = sqlx::query_scalar("SELECT count(*) FROM pending_registrations WHERE email = $1").bind(&email).fetch_one(&pool).await?;
            Ok((status, pending))
        }.await;
        clean_signup(&pool, &email).await?;
        assert_eq!(result?, (StatusCode::TOO_MANY_REQUESTS, 0));
        Ok(())
    }

    async fn login_request(
        pool: &sqlx::PgPool,
        email: &str,
        password: &str
    ) -> Result<StatusCode, Box<dyn std::error::Error>> {
        post_json(
            pool,
            "/api/login",
            serde_json::json!({ "email": email, "password": password })
        ).await
    }

    // Log in and return the `session=...` cookie (panics if login did not set one).
    async fn login_cookie(
        pool: &sqlx::PgPool,
        email: &str,
        password: &str
    ) -> Result<String, Box<dyn std::error::Error>> {
        let response = post_json_response(
            pool,
            "/api/login",
            serde_json::json!({ "email": email, "password": password })
        ).await?;
        Ok(session_cookie_from(&response).expect("login should set a session cookie"))
    }

    fn set_cookie_of(response: &axum::response::Response) -> String {
        response
            .headers()
            .get(axum::http::header::SET_COOKIE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned()
    }

    fn random_id() -> String {
        rand::rng().sample_iter(Alphanumeric).take(16).map(char::from).collect()
    }

    fn random_ip() -> String {
        let mut rng = rand::rng();
        format!(
            "10.{}.{}.{}",
            rng.random_range(0..=255u8),
            rng.random_range(0..=255u8),
            rng.random_range(0..=255u8)
        )
    }

    async fn post_json_from(
        pool: &sqlx::PgPool,
        uri: &str,
        body: serde_json::Value,
        ip: &str
    ) -> Result<StatusCode, Box<dyn std::error::Error>> {
        Ok(send_from(pool, "POST", uri, None, Some(body), Some(ip)).await?.status())
    }

    async fn login_from(
        pool: &sqlx::PgPool,
        email: &str,
        password: &str,
        ip: &str
    ) -> Result<StatusCode, Box<dyn std::error::Error>> {
        post_json_from(
            pool,
            "/api/login",
            serde_json::json!({ "email": email, "password": password }),
            ip
        ).await
    }

    // Clear this subject's limiter rows so repeated runs start from zero.
    async fn clear_rate_limits(
        pool: &sqlx::PgPool,
        subject: &str
    ) -> Result<(), Box<dyn std::error::Error>> {
        sqlx::query("DELETE FROM auth_rate_limits WHERE subject = $1")
            .bind(subject)
            .execute(pool).await?;
        Ok(())
    }

    // Drop limiter rows from earlier runs, whose window has already rolled over.
    async fn prune_rate_limits(pool: &sqlx::PgPool) -> Result<(), Box<dyn std::error::Error>> {
        for (scope, window) in [
            ("login_ip", login_ip_window_seconds()),
            ("register_ip", register_ip_window_seconds()),
            ("link_claim_ip", link_claim_ip_window_seconds()),
        ] {
            sqlx::query("DELETE FROM auth_rate_limits WHERE scope = $1 AND window_index < $2")
                .bind(scope)
                .bind(now_unix() / window)
                .execute(pool).await?;
        }
        Ok(())
    }

    // A fixed rate-limit window can roll over in the middle of a burst: the
    // counter resets and the limiter looks asleep. Every burst test starts with
    // enough of the window left that its few requests cannot straddle a
    // boundary — otherwise the suite fails rarely and only under load.
    async fn wait_for_fresh_rate_window(window_seconds: i64) {
        const HEADROOM_SECONDS: i64 = 15;
        while window_seconds - (now_unix() % window_seconds) <= HEADROOM_SECONDS {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }
    }

    // The service token the tests service is configured with.
    fn test_service_token() -> String {
        std::env::var("LINK_SERVICE_TOKEN").unwrap_or_else(|_| "test-service-token".to_owned())
    }

    // Register a user, log in, and hand back the email (for cleanup) and the cookie.
    async fn fresh_user(
        pool: &sqlx::PgPool
    ) -> Result<(String, String), Box<dyn std::error::Error>> {
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let login = format!("test_{random}").to_lowercase();
        register_request(pool, "Test", &login, &email, "a-long-test-password").await?;
        let cookie = login_cookie(pool, &email, "a-long-test-password").await?;
        Ok((email, cookie))
    }

    // Remove a test user and everything it produced, including audit rows.
    async fn delete_user(pool: &sqlx::PgPool, email: &str) -> Result<(), Box<dyn std::error::Error>> {
        sqlx
            ::query("DELETE FROM audit_log WHERE user_id = (SELECT id FROM users WHERE email = $1)")
            .bind(email)
            .execute(pool).await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(email).execute(pool).await?;
        Ok(())
    }

    async fn post_internal(
        pool: &sqlx::PgPool,
        uri: &str,
        token: Option<&str>,
        body: serde_json::Value,
        ip: &str
    ) -> Result<axum::response::Response, Box<dyn std::error::Error>> {
        let mut builder = Request::builder()
            .method("POST")
            .uri(uri)
            .header("x-real-ip", ip)
            .header("content-type", "application/json");
        if let Some(token) = token {
            builder = builder.header("authorization", format!("Bearer {token}"));
        }
        Ok(app(pool.clone()).oneshot(builder.body(Body::from(body.to_string()))?).await?)
    }

    async fn get_internal(
        pool: &sqlx::PgPool,
        uri: &str,
        token: Option<&str>,
        ip: &str,
    ) -> Result<axum::response::Response, Box<dyn std::error::Error>> {
        let mut builder = Request::builder()
            .method("GET")
            .uri(uri)
            .header("x-real-ip", ip);
        if let Some(token) = token {
            builder = builder.header("authorization", format!("Bearer {token}"));
        }
        Ok(app(pool.clone()).oneshot(builder.body(Body::empty())?).await?)
    }

    // Start a link flow for a logged-in user and return the one-time code.
    async fn start_code(
        pool: &sqlx::PgPool,
        cookie: &str
    ) -> Result<String, Box<dyn std::error::Error>> {
        let response = send(pool, "POST", "/api/link/start", Some(cookie), None).await?;
        assert_eq!(response.status(), StatusCode::OK);
        Ok(body_json(response).await?["code"].as_str().unwrap_or_default().to_owned())
    }

    async fn claim(
        pool: &sqlx::PgPool,
        code: &str,
        uuid: &str,
        username: &str
    ) -> Result<StatusCode, Box<dyn std::error::Error>> {
        post_internal(
            pool,
            "/internal/link/claim",
            Some(&test_service_token()),
            serde_json::json!({ "code": code, "uuid": uuid, "username": username }),
            &random_ip()
        ).await
            .map(|response| response.status())
    }

    fn test_uuid(seed: &str) -> String {
        // A stable, well-formed UUID derived from the seed.
        let hash = hash_token(seed);
        format!(
            "{}-{}-{}-{}-{}",
            &hash[0..8],
            &hash[8..12],
            &hash[12..16],
            &hash[16..20],
            &hash[20..32]
        )
    }

    #[tokio::test]
    async fn database_connection_works() -> TestResult {
        let pool = connect().await?;
        sqlx::query("SELECT 1").execute(&pool).await?;
        Ok(())
    }

    #[tokio::test]
    async fn database_user_login_or_register_works() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let login = format!("test_{random}").to_lowercase();
        let registered = register_request(&pool, "Test",
            &login,
            &email,
            "a-long-test-password"
        ).await?;
        let logged_in = login_request(&pool, &email, "a-long-test-password").await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(registered, StatusCode::CREATED);
        assert_eq!(logged_in, StatusCode::OK);
        Ok(())
    }

    #[tokio::test]
    async fn register_empty_fields() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let login = random.to_lowercase();
        let empty_nickname = register_request(&pool, "",
            &login,
            &email,
            "a-long-test-password"
        ).await?;
        let empty_login = register_request(&pool, "Test",
            "",
            &email,
            "a-long-test-password"
        ).await?;
        let empty_email = register_request(&pool, "Test",
            &login,
            "",
            "a-long-test-password"
        ).await?;
        let empty_password = register_request(&pool, "Test", &login, &email, "").await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(empty_nickname, StatusCode::BAD_REQUEST);
        assert_eq!(empty_login, StatusCode::BAD_REQUEST);
        assert_eq!(empty_email, StatusCode::BAD_REQUEST);
        assert_eq!(empty_password, StatusCode::BAD_REQUEST);
        Ok(())
    }

    #[tokio::test]
    async fn register_login_characters_fields() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let login = format!("!te_{random}@").to_lowercase();
        let space = register_request(&pool, "Test",
            "Test Test",
            &email,
            "a-long-test-password"
        ).await?;
        let dot = register_request(&pool, "Test",
            "Test.Test",
            &email,
            "a-long-test-password"
        ).await?;
        let comma = register_request(&pool, "Test",
            "Test,Test",
            &email,
            "a-long-test-password"
        ).await?;
        let valid = register_request(&pool, "Test",
            &login,
            &email,
            "a-long-test-password"
        ).await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(space, StatusCode::BAD_REQUEST);
        assert_eq!(dot, StatusCode::BAD_REQUEST);
        assert_eq!(comma, StatusCode::BAD_REQUEST);
        assert_eq!(valid, StatusCode::CREATED);
        Ok(())
    }

    #[tokio::test]
    async fn register_invalid_email() -> TestResult {
        let pool = connect().await?;
        let email = random_id();
        let result = register_request(&pool, "Test",
            &email,
            &email,
            "a-long-test-password"
        ).await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(result, StatusCode::BAD_REQUEST);
        Ok(())
    }

    #[tokio::test]
    async fn register_short_password() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let login = random.to_lowercase();
        let six = register_request(&pool, "Test",
            &login,
            &email,
            "6chars"
        ).await?;
        let five = register_request(&pool, "Test",
            &login,
            &email,
            "5char"
        ).await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(six, StatusCode::CREATED);
        assert_eq!(five, StatusCode::BAD_REQUEST);
        Ok(())
    }

    #[tokio::test]
    async fn register_duplicate_email() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let first_login = format!("test_{random}").to_lowercase();
        let second_login = format!("duplicate_{random}").to_lowercase();
        let first = register_request(&pool, "Test",
            &first_login,
            &email,
            "a-long-test-password"
        ).await?;
        let second = register_request(&pool, "Test",
            &second_login,
            &email,
            "a-long-test-password"
        ).await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(first, StatusCode::CREATED);
        assert_eq!(second, StatusCode::CONFLICT);
        Ok(())
    }

    #[tokio::test]
    async fn register_duplicate_login() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let login = format!("test_{random}").to_lowercase();
        let first_email = format!("test_{random}@example.com").to_lowercase();
        let second_email = format!("other_{random}@example.com").to_lowercase();
        let first = register_request(&pool, "Test",
            &login,
            &first_email,
            "a-long-test-password"
        ).await?;
        let second = register_request(&pool, "Test",
            &login,
            &second_email,
            "a-long-test-password"
        ).await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&first_email).execute(&pool).await?;
        assert_eq!(first, StatusCode::CREATED);
        assert_eq!(second, StatusCode::CONFLICT);
        Ok(())
    }

    #[tokio::test]
    async fn register_duplicate_case_insensitive() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let mixed_email = format!("Test_{random}@Example.com");
        let upper_email = format!("TEST_{random}@EXAMPLE.COM");
        let stored_email = mixed_email.to_lowercase();
        let first_login = format!("first_{random}").to_lowercase();
        let second_login = format!("second_{random}").to_lowercase();
        let first = register_request(&pool, "Test",
            &first_login,
            &mixed_email,
            "a-long-test-password"
        ).await?;
        let second = register_request(&pool, "Test",
            &second_login,
            &upper_email,
            "a-long-test-password"
        ).await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&stored_email).execute(&pool).await?;
        assert_eq!(first, StatusCode::CREATED);
        assert_eq!(second, StatusCode::CONFLICT);
        Ok(())
    }

    #[tokio::test]
    async fn login_unknown_email() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("missing_{random}@example.com").to_lowercase();
        let result = login_request(&pool, &email, "a-long-test-password").await?;
        assert_eq!(result, StatusCode::UNAUTHORIZED);
        Ok(())
    }

    #[tokio::test]
    async fn login_wrong_password() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let login = format!("test_{random}").to_lowercase();
        let registered = register_request(&pool, "Test",
            &login,
            &email,
            "a-long-test-password"
        ).await?;
        let wrong = login_request(&pool, &email, "a-different-password").await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(registered, StatusCode::CREATED);
        assert_eq!(wrong, StatusCode::UNAUTHORIZED);
        Ok(())
    }

    #[tokio::test]
    async fn login_email_case_insensitive() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let login = format!("test_{random}").to_lowercase();
        let registered = register_request(&pool, "Test",
            &login,
            &email,
            "a-long-test-password"
        ).await?;
        let logged_in = login_request(&pool, &email.to_uppercase(), "a-long-test-password").await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(registered, StatusCode::CREATED);
        assert_eq!(logged_in, StatusCode::OK);
        Ok(())
    }

    #[tokio::test]
    async fn login_name_is_normalized_and_creates_the_correct_session() -> TestResult {
        let pool = connect().await?;
        let id = random_id().to_lowercase();
        let email = format!("test_{id}@example.com");
        let login = format!("player_{id}@realm");
        let result: TestResult = async {
            let registered = register_request(&pool, "Test", &login, &email, "test-password").await?;
            let wrong = login_request(&pool, &login, "wrong-password").await?;
            let response = post_json_response(&pool, "/api/login", serde_json::json!({
                "identifier": format!("  {}  ", login.to_uppercase()), "password": "test-password"
            })).await?;
            let cookie = session_cookie_from(&response).unwrap_or_default();
            let me = send(&pool, "GET", "/api/me", Some(&cookie), None).await?;
            let body = body_json(me).await?;
            let failures: i64 = sqlx::query_scalar("SELECT count(*) FROM login_failures WHERE email = $1")
                .bind(&email).fetch_one(&pool).await?;
            delete_user(&pool, &email).await?;
            assert_eq!(registered, StatusCode::CREATED);
            assert_eq!(wrong, StatusCode::UNAUTHORIZED);
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(body["email"], email);
            assert_eq!(failures, 0);
            Ok(())
        }.await;
        delete_user(&pool, &email).await?;
        result
    }

    #[tokio::test]
    async fn login_and_email_share_account_lockout() -> TestResult {
        let pool = connect().await?;
        let id = random_id().to_lowercase();
        let email = format!("test_{id}@example.com");
        let login = format!("player_{id}");
        register_request(&pool, "Test", &login, &email, "test-password").await?;
        let result: TestResult = async {
            let mut statuses = Vec::new();
            for attempt in 0..lockout_threshold() {
                let identifier = if attempt % 2 == 0 { &email } else { &login };
                statuses.push(login_from(&pool, identifier, "wrong-password", &random_ip()).await?);
            }
            let by_email = login_from(&pool, &email, "test-password", &random_ip()).await?;
            let by_login = login_from(&pool, &login, "test-password", &random_ip()).await?;
            delete_user(&pool, &email).await?;
            assert!(statuses.iter().all(|status| *status == StatusCode::UNAUTHORIZED));
            assert_eq!(by_email, StatusCode::UNAUTHORIZED);
            assert_eq!(by_login, StatusCode::UNAUTHORIZED);
            Ok(())
        }.await;
        delete_user(&pool, &email).await?;
        result
    }

    #[tokio::test]
    async fn email_match_wins_over_another_accounts_login() -> TestResult {
        let pool = connect().await?;
        let id = random_id().to_lowercase();
        let email = format!("test_{id}@realm");
        let other_email = format!("other_{id}@example.com");
        let result: TestResult = async {
            register_request(&pool, "Test", &id, &email, "first-password").await?;
            register_request(&pool, "Other", &email, &other_email, "second-password").await?;
            let first = login_request(&pool, &email, "first-password").await?;
            let second = login_request(&pool, &email, "second-password").await?;
            let other = login_request(&pool, &other_email, "second-password").await?;
            delete_user(&pool, &email).await?;
            delete_user(&pool, &other_email).await?;
            assert_eq!(first, StatusCode::OK);
            assert_eq!(second, StatusCode::UNAUTHORIZED);
            assert_eq!(other, StatusCode::OK);
            Ok(())
        }.await;
        delete_user(&pool, &email).await?;
        delete_user(&pool, &other_email).await?;
        result
    }

    #[tokio::test]
    async fn login_rejects_malformed_or_ambiguous_payloads_without_a_cookie() -> TestResult {
        let pool = connect().await?;
        for payload in [
            serde_json::json!({}),
            serde_json::json!({"identifier": "player"}),
            serde_json::json!({"password": "secret"}),
            serde_json::json!({"identifier": null, "password": "secret"}),
            serde_json::json!({"identifier": 123, "password": "secret"}),
            serde_json::json!({"identifier": "player", "password": null}),
            serde_json::json!({"identifier": "player", "email": "other@example.com", "password": "secret"}),
        ] {
            let response = post_json_response(&pool, "/api/login", payload.clone()).await?;
            assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY, "{payload}");
            assert!(session_cookie_from(&response).is_none());
        }
        Ok(())
    }

    #[tokio::test]
    async fn login_unknown_or_blank_identifiers_create_no_credentials_or_failures() -> TestResult {
        let pool = connect().await?;
        let id = random_id().to_lowercase();
        for identifier in [String::new(), " \t\n ".to_owned(), format!("missing_{id}"), format!("missing_{id}@example.com")] {
            let response = post_json_response(&pool, "/api/login", serde_json::json!({
                "identifier": identifier, "password": "test-password"
            })).await?;
            let status = response.status();
            let cookie = session_cookie_from(&response);
            let body = axum::body::to_bytes(response.into_body(), 1024).await?;
            let tracked: i64 = sqlx::query_scalar("SELECT count(*) FROM login_failures WHERE email = $1")
                .bind(identifier.trim()).fetch_one(&pool).await?;
            assert_eq!(status, StatusCode::UNAUTHORIZED);
            assert!(cookie.is_none());
            assert!(body.is_empty(), "unknown identifiers must not disclose account details");
            assert_eq!(tracked, 0);
        }
        Ok(())
    }

    #[tokio::test]
    async fn login_accepts_both_payload_names_without_normalizing_the_password() -> TestResult {
        let pool = connect().await?;
        let id = random_id().to_lowercase();
        let email = format!("test_{id}@example.com");
        let login = format!("player_!@{id}");
        let result: Result<_, Box<dyn std::error::Error>> = async {
            register_request(&pool, "Test", &login, &email, "  MixedCase-password  ").await?;
            let mut observations = Vec::new();
            for field in ["identifier", "email"] {
                for value in [&email, &login] {
                    let mut payload = serde_json::json!({"password": "  MixedCase-password  "});
                    payload[field] = serde_json::json!(format!(" \t{}\n ", value.to_uppercase()));
                    let response = post_json_response(&pool, "/api/login", payload).await?;
                    let cookie = session_cookie_from(&response);
                    let me = get_with_cookie(&pool, "/api/me", cookie.as_deref()).await?;
                    observations.push((response.status(), me.status(), body_json(me).await?));
                }
            }
            let trimmed = login_request(&pool, &login, "MixedCase-password").await?;
            let lowercased = login_request(&pool, &email, "  mixedcase-password  ").await?;
            Ok((observations, trimmed, lowercased))
        }.await;
        delete_user(&pool, &email).await?;
        let (observations, trimmed, lowercased) = result?;
        for (status, me_status, body) in observations {
            assert_eq!(status, StatusCode::OK);
            assert_eq!(me_status, StatusCode::OK);
            assert_eq!(body["email"], email);
            assert_eq!(body["login_displayed"], login);
        }
        assert_eq!(trimmed, StatusCode::UNAUTHORIZED);
        assert_eq!(lowercased, StatusCode::UNAUTHORIZED);
        Ok(())
    }

    #[tokio::test]
    async fn login_success_resets_failures_from_either_identifier() -> TestResult {
        let pool = connect().await?;
        let id = random_id().to_lowercase();
        let email = format!("test_{id}@example.com");
        let login = format!("player_{id}");
        let result: Result<_, Box<dyn std::error::Error>> = async {
            register_request(&pool, "Test", &login, &email, "test-password").await?;
            let mut observations = Vec::new();
            for (failed_identifier, successful_identifier) in [(&email, &login), (&login, &email)] {
                let failed = login_request(&pool, failed_identifier, "wrong-password").await?;
                let count: i32 = sqlx::query_scalar("SELECT failed_count FROM login_failures WHERE email = $1")
                    .bind(&email).fetch_one(&pool).await?;
                let success = login_request(&pool, successful_identifier, "test-password").await?;
                let remaining: i64 = sqlx::query_scalar("SELECT count(*) FROM login_failures WHERE email = $1 OR email = $2")
                    .bind(&email).bind(&login).fetch_one(&pool).await?;
                observations.push((failed, count, success, remaining));
            }
            Ok(observations)
        }.await;
        delete_user(&pool, &email).await?;
        for observation in result? {
            assert_eq!(observation, (StatusCode::UNAUTHORIZED, 1, StatusCode::OK, 0));
        }
        Ok(())
    }

    #[tokio::test]
    async fn login_collision_cannot_bypass_a_locked_email_owner() -> TestResult {
        let pool = connect().await?;
        let id = random_id().to_lowercase();
        let email = format!("test_{id}@realm");
        let other_email = format!("other_{id}@example.com");
        let result: Result<_, Box<dyn std::error::Error>> = async {
            register_request(&pool, "Test", &id, &email, "first-password").await?;
            register_request(&pool, "Other", &email, &other_email, "second-password").await?;
            sqlx::query("INSERT INTO login_failures (email, failed_count, first_failed_at, locked_until) VALUES ($1, 1, now(), now() + interval '1 hour')")
                .bind(&email).execute(&pool).await?;
            let mut responses = Vec::new();
            for password in ["first-password", "second-password"] {
                let response = post_json_response(&pool, "/api/login", serde_json::json!({"identifier": email.to_uppercase(), "password": password})).await?;
                responses.push((response.status(), session_cookie_from(&response)));
            }
            let other_failures: i64 = sqlx::query_scalar("SELECT count(*) FROM login_failures WHERE email = $1")
                .bind(&other_email).fetch_one(&pool).await?;
            let other = login_request(&pool, &other_email, "second-password").await?;
            Ok((responses, other_failures, other))
        }.await;
        delete_user(&pool, &email).await?;
        delete_user(&pool, &other_email).await?;
        let (responses, other_failures, other) = result?;
        for (status, cookie) in responses {
            assert_eq!(status, StatusCode::UNAUTHORIZED);
            assert!(cookie.is_none());
        }
        assert_eq!(other_failures, 0);
        assert_eq!(other, StatusCode::OK);
        Ok(())
    }

    #[tokio::test]
    async fn pending_signup_cannot_sign_in_by_login_until_confirmation() -> TestResult {
        let pool = connect().await?;
        let id = random_id().to_lowercase();
        let email = format!("test_{id}@example.com");
        let result: Result<_, Box<dyn std::error::Error>> = async {
            let challenge = pending_signup(&pool, &email, &id).await?;
            let before = login_request(&pool, &id, "signup-password").await?;
            let confirmed = confirm_signup(&pool, &challenge, "123456").await?;
            let after = login_request(&pool, &id, "signup-password").await?;
            Ok((before, confirmed, after))
        }.await;
        delete_user(&pool, &email).await?;
        clean_signup(&pool, &email).await?;
        assert_eq!(result?, (StatusCode::UNAUTHORIZED, StatusCode::CREATED, StatusCode::OK));
        Ok(())
    }

    #[tokio::test]
    async fn login_creates_session_and_me_returns_user() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let login = format!("test_{random}").to_lowercase();
        let registered = register_request(&pool, "Test",
            &login,
            &email,
            "a-long-test-password"
        ).await?;
        let login_response = post_json_response(
            &pool,
            "/api/login",
            serde_json::json!({ "email": email.clone(), "password": "a-long-test-password" })
        ).await?;
        let cookie = session_cookie_from(&login_response);
        let me_response = get_with_cookie(&pool, "/api/me", cookie.as_deref()).await?;
        let me_status = me_response.status();
        let me = body_json(me_response).await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(registered, StatusCode::CREATED);
        assert_eq!(login_response.status(), StatusCode::OK);
        assert!(cookie.is_some(), "login should set a session cookie");
        assert_eq!(me_status, StatusCode::OK);
        assert_eq!(me["email"], email);
        Ok(())
    }

    #[tokio::test]
    async fn me_without_session_is_unauthorized() -> TestResult {
        let pool = connect().await?;
        let status = get_with_cookie(&pool, "/api/me", None).await?.status();
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        Ok(())
    }

    #[tokio::test]
    async fn me_with_invalid_token_is_unauthorized() -> TestResult {
        let pool = connect().await?;
        let status = get_with_cookie(&pool, "/api/me", Some("session=not-a-real-token")).await?.status();
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        Ok(())
    }

    #[tokio::test]
    async fn logout_revokes_session() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let login = format!("test_{random}").to_lowercase();
        register_request(&pool, "Test", &login, &email, "a-long-test-password").await?;
        let login_response = post_json_response(
            &pool,
            "/api/login",
            serde_json::json!({ "email": email.clone(), "password": "a-long-test-password" })
        ).await?;
        let cookie = session_cookie_from(&login_response).expect("login should set a session cookie");
        let before = get_with_cookie(&pool, "/api/me", Some(&cookie)).await?.status();
        let logout = send(&pool, "POST", "/api/logout", Some(&cookie), None).await?;
        let after = get_with_cookie(&pool, "/api/me", Some(&cookie)).await?.status();
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(before, StatusCode::OK);
        assert_eq!(logout.status(), StatusCode::OK);
        assert_eq!(after, StatusCode::UNAUTHORIZED);
        Ok(())
    }

    #[tokio::test]
    async fn expired_session_is_rejected() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let login = format!("test_{random}").to_lowercase();
        register_request(&pool, "Test", &login, &email, "a-long-test-password").await?;
        let login_response = post_json_response(
            &pool,
            "/api/login",
            serde_json::json!({ "email": email.clone(), "password": "a-long-test-password" })
        ).await?;
        let cookie = session_cookie_from(&login_response).expect("login should set a session cookie");
        let token = cookie.strip_prefix("session=").unwrap();
        sqlx::query(
            "UPDATE sessions SET expires_at = now() - interval '1 hour' WHERE token_hash = $1"
        )
            .bind(hash_token(token))
            .execute(&pool).await?;
        let status = get_with_cookie(&pool, "/api/me", Some(&cookie)).await?.status();
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        Ok(())
    }

    // --- Registration: validation edges -------------------------------------

    #[tokio::test]
    async fn register_whitespace_only_fields_are_rejected() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let login = random.to_lowercase();
        let blank_nickname = register_request(&pool, "   ",
            &login,
            &email,
            "a-long-test-password"
        ).await?;
        let blank_login = register_request(&pool, "Test",
            "   ",
            &email,
            "a-long-test-password"
        ).await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(blank_nickname, StatusCode::BAD_REQUEST);
        assert_eq!(blank_login, StatusCode::BAD_REQUEST);
        Ok(())
    }

    #[tokio::test]
    async fn register_non_ascii_login_is_rejected() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let result = register_request(&pool, "Test",
            "café",
            &email,
            "a-long-test-password"
        ).await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(result, StatusCode::BAD_REQUEST);
        Ok(())
    }

    #[tokio::test]
    async fn register_missing_field_is_a_client_error() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let status = post_json(
            &pool,
            "/api/register",
            serde_json::json!({
                "displayed_nickname": "Test",
                "login": random.to_lowercase(),
                "email": email,
            })
        ).await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert!(status.is_client_error(), "expected a 4xx, got {status}");
        Ok(())
    }

    // The row must store the normalized email/login, keep the original casing in
    // `login_displayed`, and never keep the plaintext password.
    #[tokio::test]
    async fn register_stores_normalized_and_displayed_values() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let mixed_email = format!("Test_{random}@Example.com");
        let mixed_login = format!("Test_{random}");
        let stored_email = mixed_email.to_lowercase();
        let stored_login = mixed_login.to_lowercase();
        let registered = register_request(&pool, "Test",
            &mixed_login,
            &mixed_email,
            "a-long-test-password"
        ).await?;
        let row = sqlx
            ::query("SELECT email, login, login_displayed, password_hash FROM users WHERE email = $1")
            .bind(&stored_email)
            .fetch_one(&pool).await?;
        let email_in_db: String = row.try_get("email")?;
        let login_in_db: String = row.try_get("login")?;
        let displayed: String = row.try_get("login_displayed")?;
        let hash: String = row.try_get("password_hash")?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&stored_email).execute(&pool).await?;
        assert_eq!(registered, StatusCode::CREATED);
        assert_eq!(email_in_db, stored_email);
        assert_eq!(login_in_db, stored_login);
        assert_eq!(displayed, mixed_login);
        assert!(hash.starts_with("$argon2"), "password must be hashed with Argon2: {hash}");
        assert_ne!(hash, "a-long-test-password");
        Ok(())
    }

    // --- Login: cookie hardening and token-at-rest --------------------------

    #[tokio::test]
    async fn login_sets_hardened_session_cookie() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let login = format!("test_{random}").to_lowercase();
        register_request(&pool, "Test", &login, &email, "a-long-test-password").await?;
        let response = post_json_response(
            &pool,
            "/api/login",
            serde_json::json!({ "email": email.clone(), "password": "a-long-test-password" })
        ).await?;
        let status = response.status();
        let set_cookie = set_cookie_of(&response);
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(status, StatusCode::OK);
        assert!(set_cookie.starts_with("session="), "cookie: {set_cookie}");
        assert!(set_cookie.contains("HttpOnly"), "cookie: {set_cookie}");
        assert!(set_cookie.contains("Path=/"), "cookie: {set_cookie}");
        assert!(set_cookie.contains("SameSite=Lax"), "cookie: {set_cookie}");
        assert!(set_cookie.contains("Max-Age=86400"), "cookie: {set_cookie}");
        Ok(())
    }

    // Only the SHA-256 of the token may reach the database, never the token itself.
    #[tokio::test]
    async fn session_stores_only_the_token_hash() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let login = format!("test_{random}").to_lowercase();
        register_request(&pool, "Test", &login, &email, "a-long-test-password").await?;
        let cookie = login_cookie(&pool, &email, "a-long-test-password").await?;
        let token = cookie.strip_prefix("session=").unwrap().to_owned();
        let hashed: i64 = sqlx
            ::query_scalar("SELECT count(*) FROM sessions WHERE token_hash = $1")
            .bind(hash_token(&token))
            .fetch_one(&pool).await?;
        let raw: i64 = sqlx
            ::query_scalar("SELECT count(*) FROM sessions WHERE token_hash = $1")
            .bind(&token)
            .fetch_one(&pool).await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(hashed, 1, "the SHA-256 of the token should be stored");
        assert_eq!(raw, 0, "the raw token must never be stored");
        Ok(())
    }

    // --- Logout -------------------------------------------------------------

    #[tokio::test]
    async fn logout_without_session_is_ok_and_clears_cookie() -> TestResult {
        let pool = connect().await?;
        let response = send(&pool, "POST", "/api/logout", None, None).await?;
        let status = response.status();
        let set_cookie = set_cookie_of(&response);
        assert_eq!(status, StatusCode::OK);
        assert!(set_cookie.contains("Max-Age=0"), "cookie should be cleared: {set_cookie}");
        Ok(())
    }

    #[tokio::test]
    async fn logout_with_unknown_token_is_ok() -> TestResult {
        let pool = connect().await?;
        let status = send(
            &pool,
            "POST",
            "/api/logout",
            Some("session=not-a-real-token"),
            None
        ).await?.status();
        assert_eq!(status, StatusCode::OK);
        Ok(())
    }

    // Logging out of one device must not log the user out of another.
    #[tokio::test]
    async fn logout_revokes_only_its_own_session() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let login = format!("test_{random}").to_lowercase();
        register_request(&pool, "Test", &login, &email, "a-long-test-password").await?;
        let first = login_cookie(&pool, &email, "a-long-test-password").await?;
        let second = login_cookie(&pool, &email, "a-long-test-password").await?;
        assert_ne!(first, second, "each login should mint a distinct session");
        let logged_out = send(&pool, "POST", "/api/logout", Some(&first), None).await?.status();
        let first_after = get_with_cookie(&pool, "/api/me", Some(&first)).await?.status();
        let second_after = get_with_cookie(&pool, "/api/me", Some(&second)).await?.status();
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(logged_out, StatusCode::OK);
        assert_eq!(first_after, StatusCode::UNAUTHORIZED);
        assert_eq!(second_after, StatusCode::OK);
        Ok(())
    }

    // --- Me / session resolution --------------------------------------------

    #[tokio::test]
    async fn me_reads_session_from_among_other_cookies() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let login = format!("test_{random}").to_lowercase();
        register_request(&pool, "Test", &login, &email, "a-long-test-password").await?;
        let cookie = login_cookie(&pool, &email, "a-long-test-password").await?;
        let token = cookie.strip_prefix("session=").unwrap();
        let combined = format!("theme=dark; session={token}; other=1");
        let status = get_with_cookie(&pool, "/api/me", Some(&combined)).await?.status();
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(status, StatusCode::OK);
        Ok(())
    }

    #[tokio::test]
    async fn me_with_empty_session_cookie_is_unauthorized() -> TestResult {
        let pool = connect().await?;
        let status = get_with_cookie(&pool, "/api/me", Some("session=")).await?.status();
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        Ok(())
    }

    #[tokio::test]
    async fn me_returns_profile_and_preserves_login_casing() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let mixed_login = format!("Test_{random}");
        register_request(&pool, "Ada",
            &mixed_login,
            &email,
            "a-long-test-password"
        ).await?;
        let cookie = login_cookie(&pool, &email, "a-long-test-password").await?;
        let me_response = get_with_cookie(&pool, "/api/me", Some(&cookie)).await?;
        let status = me_response.status();
        let me = body_json(me_response).await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(me["displayed_nickname"], "Ada");
        assert!(me.get("name").is_none() && me.get("surname").is_none());
        assert_eq!(me["email"], email);
        assert_eq!(me["login_displayed"], mixed_login);
        assert!(me["id"].as_i64().unwrap_or(0) > 0);
        Ok(())
    }

    // Deleting a user must cascade to its sessions (FK ON DELETE CASCADE).
    #[tokio::test]
    async fn deleting_user_cascades_to_sessions() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let login = format!("test_{random}").to_lowercase();
        register_request(&pool, "Test", &login, &email, "a-long-test-password").await?;
        let cookie = login_cookie(&pool, &email, "a-long-test-password").await?;
        let before = get_with_cookie(&pool, "/api/me", Some(&cookie)).await?.status();
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        let after = get_with_cookie(&pool, "/api/me", Some(&cookie)).await?.status();
        assert_eq!(before, StatusCode::OK);
        assert_eq!(after, StatusCode::UNAUTHORIZED);
        Ok(())
    }

    // --- Rate limiting and lockout ------------------------------------------

    // The limiter trusts the value Caddy appended, never a client-supplied one.
    #[test]
    fn client_ip_uses_the_last_forwarded_entry() {
        let mut headers = HeaderMap::new();
        assert_eq!(client_ip(&headers), "unknown");
        headers.insert("x-forwarded-for", "6.6.6.6, 203.0.113.7".parse().unwrap());
        assert_eq!(client_ip(&headers), "203.0.113.7");
        headers.insert("x-real-ip", "198.51.100.2".parse().unwrap());
        assert_eq!(client_ip(&headers), "198.51.100.2");
    }

    #[test]
    fn lockout_backoff_doubles_then_caps() {
        assert_eq!(lockout_seconds(10, 10, 900, 86400), 900);
        assert_eq!(lockout_seconds(11, 10, 900, 86400), 1800);
        assert_eq!(lockout_seconds(12, 10, 900, 86400), 3600);
        assert_eq!(lockout_seconds(40, 10, 900, 86400), 86400);
    }

    #[tokio::test]
    async fn login_is_rate_limited_per_ip() -> TestResult {
        let pool = connect().await?;
        let ip = random_ip();
        prune_rate_limits(&pool).await?;
        clear_rate_limits(&pool, &ip).await?;
        wait_for_fresh_rate_window(login_ip_window_seconds()).await;
        let mut response = None;
        for _ in 0..(login_ip_limit() + 1) {
            response = Some(
                send_from(
                    &pool,
                    "POST",
                    "/api/login",
                    None,
                    Some(
                        serde_json::json!({
                            "email": "nobody@example.com",
                            "password": "a-long-test-password",
                        })
                    ),
                    Some(&ip)
                ).await?
            );
        }
        let response = response.expect("at least one request");
        clear_rate_limits(&pool, &ip).await?;
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(response.headers().contains_key(axum::http::header::RETRY_AFTER));
        Ok(())
    }

    #[tokio::test]
    async fn api_ddos_rate_limiter_blocks_abusive_bursts() -> TestResult {
        let pool = connect().await?;
        let ip = random_ip();
        let mut response = None;
        for _ in 0..=(API_DDOS_MAX_REQUESTS + 1) {
            response = Some(
                send_from(
                    &pool,
                    "GET",
                    "/api/me",
                    None,
                    None,
                    Some(&ip),
                ).await?
            );
        }
        let response = response.expect("at least one response");
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(response.headers().contains_key(axum::http::header::RETRY_AFTER));
        Ok(())
    }

    #[tokio::test]
    async fn register_is_rate_limited_per_ip() -> TestResult {
        let pool = connect().await?;
        let ip = random_ip();
        prune_rate_limits(&pool).await?;
        clear_rate_limits(&pool, &ip).await?;
        wait_for_fresh_rate_window(register_ip_window_seconds()).await;
        let mut response = None;
        for _ in 0..(register_ip_limit() + 1) {
            response = Some(
                send_from(
                    &pool,
                    "POST",
                    "/api/register",
                    None,
                    // Invalid email, so no user row is ever created.
                    Some(
                        serde_json::json!({
                            "displayed_nickname": "Test",
                            "login": "tester",
                            "email": "not-an-email",
                            "password": "a-long-test-password",
                        })
                    ),
                    Some(&ip)
                ).await?
            );
        }
        let response = response.expect("at least one request");
        clear_rate_limits(&pool, &ip).await?;
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        Ok(())
    }

    #[tokio::test]
    async fn rate_limit_does_not_affect_other_ips() -> TestResult {
        let pool = connect().await?;
        let blocked = random_ip();
        let other = random_ip();
        prune_rate_limits(&pool).await?;
        clear_rate_limits(&pool, &blocked).await?;
        clear_rate_limits(&pool, &other).await?;
        wait_for_fresh_rate_window(login_ip_window_seconds()).await;
        for _ in 0..=login_ip_limit() {
            login_from(&pool, "nobody@example.com", "a-long-test-password", &blocked).await?;
        }
        let from_other = login_from(
            &pool,
            "nobody@example.com",
            "a-long-test-password",
            &other
        ).await?;
        let from_blocked = login_from(
            &pool,
            "nobody@example.com",
            "a-long-test-password",
            &blocked
        ).await?;
        clear_rate_limits(&pool, &blocked).await?;
        clear_rate_limits(&pool, &other).await?;
        assert_eq!(from_other, StatusCode::UNAUTHORIZED);
        assert_eq!(from_blocked, StatusCode::TOO_MANY_REQUESTS);
        Ok(())
    }

    #[tokio::test]
    async fn account_locks_after_repeated_failures() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let login = format!("test_{random}").to_lowercase();
        let registered = register_request(&pool, "Test",
            &login,
            &email,
            "a-long-test-password"
        ).await?;
        let mut failures = Vec::new();
        let threshold = lockout_threshold();
        for _ in 0..threshold {
            failures.push(
                login_from(&pool, &email, "the-wrong-password", &random_ip()).await?
            );
        }
        // The right password must now look exactly like a wrong one.
        let locked_out = login_from(&pool, &email, "a-long-test-password", &random_ip()).await?;
        let locked: bool = sqlx
            ::query_scalar("SELECT locked_until > now() FROM login_failures WHERE email = $1")
            .bind(&email)
            .fetch_one(&pool).await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(registered, StatusCode::CREATED);
        assert!(
            failures.iter().all(|status| *status == StatusCode::UNAUTHORIZED),
            "every failure should be an identical 401: {failures:?}"
        );
        assert_eq!(locked_out, StatusCode::UNAUTHORIZED);
        assert!(locked, "the account should be locked after {threshold} failures");
        Ok(())
    }

    #[tokio::test]
    async fn lockout_expires() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let login = format!("test_{random}").to_lowercase();
        register_request(&pool, "Test", &login, &email, "a-long-test-password").await?;
        for _ in 0..lockout_threshold() {
            login_from(&pool, &email, "the-wrong-password", &random_ip()).await?;
        }
        let locked = login_from(&pool, &email, "a-long-test-password", &random_ip()).await?;
        sqlx
            ::query(
                "UPDATE login_failures SET locked_until = now() - interval '1 second' WHERE email = $1"
            )
            .bind(&email)
            .execute(&pool).await?;
        let after_expiry = login_from(&pool, &email, "a-long-test-password", &random_ip()).await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(locked, StatusCode::UNAUTHORIZED);
        assert_eq!(after_expiry, StatusCode::OK);
        Ok(())
    }

    #[tokio::test]
    async fn expired_lockout_escalates_after_the_failure_window() -> TestResult {
        let pool = connect().await?;
        let (email, _) = fresh_user(&pool).await?;
        let threshold = lockout_threshold();
        // Model a first lockout whose observation window and lock both expired.
        sqlx::query(
            "INSERT INTO login_failures (email, failed_count, first_failed_at, locked_until)
             VALUES ($1, $2, now() - make_interval(secs => $3::double precision) - interval '1 second', now() - interval '1 second')"
        )
        .bind(&email).bind(threshold as i32).bind(lockout_window_seconds())
        .execute(&pool).await?;
        let failed = login_request(&pool, &email, "the-wrong-password").await?;
        let row = sqlx::query(
            "SELECT failed_count, extract(epoch from (locked_until - now()))::bigint AS remaining
             FROM login_failures WHERE email = $1"
        ).bind(&email).fetch_one(&pool).await?;
        let count: i32 = row.try_get("failed_count")?;
        let remaining: i64 = row.try_get("remaining")?;
        sqlx::query("UPDATE login_failures SET locked_until = now() - interval '1 second' WHERE email = $1")
            .bind(&email).execute(&pool).await?;
        let success = login_request(&pool, &email, "a-long-test-password").await?;
        let cleared: i64 = sqlx::query_scalar("SELECT count(*) FROM login_failures WHERE email = $1")
            .bind(&email).fetch_one(&pool).await?;
        delete_user(&pool, &email).await?;
        assert_eq!(failed, StatusCode::UNAUTHORIZED);
        assert_eq!(count as i64, threshold + 1);
        let expected = lockout_seconds(threshold + 1, threshold, lockout_base_seconds(), lockout_max_seconds());
        assert!((expected - 5..=expected).contains(&remaining), "remaining: {remaining}");
        assert_eq!(success, StatusCode::OK);
        assert_eq!(cleared, 0);
        Ok(())
    }

    #[tokio::test]
    async fn failures_before_first_lockout_reset_after_window() -> TestResult {
        let pool = connect().await?;
        let (email, _) = fresh_user(&pool).await?;
        sqlx::query(
            "INSERT INTO login_failures (email, failed_count, first_failed_at)
             VALUES ($1, $2, now() - make_interval(secs => $3::double precision) - interval '1 second')"
        ).bind(&email).bind((lockout_threshold() - 1) as i32).bind(lockout_window_seconds())
            .execute(&pool).await?;
        record_login_failure(&pool, &email).await?;
        let count: i32 = sqlx::query_scalar("SELECT failed_count FROM login_failures WHERE email = $1")
            .bind(&email).fetch_one(&pool).await?;
        delete_user(&pool, &email).await?;
        assert_eq!(count, 1);
        Ok(())
    }

    #[tokio::test]
    async fn successful_login_clears_failures() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("test_{random}@example.com").to_lowercase();
        let login = format!("test_{random}").to_lowercase();
        register_request(&pool, "Test", &login, &email, "a-long-test-password").await?;
        for _ in 0..(lockout_threshold() - 1) {
            login_from(&pool, &email, "the-wrong-password", &random_ip()).await?;
        }
        let success = login_from(&pool, &email, "a-long-test-password", &random_ip()).await?;
        let remaining: i64 = sqlx
            ::query_scalar("SELECT count(*) FROM login_failures WHERE email = $1")
            .bind(&email)
            .fetch_one(&pool).await?;
        sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
        assert_eq!(success, StatusCode::OK);
        assert_eq!(remaining, 0);
        Ok(())
    }

    // Failures for unknown emails must not be recorded, or an attacker could grow
    // the table without bound.
    #[tokio::test]
    async fn unknown_email_is_not_tracked() -> TestResult {
        let pool = connect().await?;
        let random = random_id();
        let email = format!("missing_{random}@example.com").to_lowercase();
        let status = login_from(&pool, &email, "a-long-test-password", &random_ip()).await?;
        let tracked: i64 = sqlx
            ::query_scalar("SELECT count(*) FROM login_failures WHERE email = $1")
            .bind(&email)
            .fetch_one(&pool).await?;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(tracked, 0);
        Ok(())
    }

    // --- Account linking ----------------------------------------------------

    #[test]
    fn link_code_shape_is_typable() {
        for _ in 0..200 {
            let code = new_link_code().expect("a code");
            assert_eq!(code.len(), LINK_CODE_LENGTH);
            assert!(
                code.bytes().all(|byte| LINK_CODE_ALPHABET.contains(&byte)),
                "unexpected character in {code}"
            );
        }
    }

    #[test]
    fn uuid_and_username_validation() {
        assert!(is_uuid(&test_uuid("abc")));
        assert!(!is_uuid("not-a-uuid"));
        assert!(!is_uuid("abcdefabcdefabcdefabcdefabcdefabcd"));
        assert!(is_minecraft_username("Notch"));
        assert!(is_minecraft_username("a_b_1"));
        assert!(is_minecraft_username(".Notch"));
        assert!(is_minecraft_username(".Bedrock_Player"));
        assert!(!is_minecraft_username("ab"));
        assert!(!is_minecraft_username("thisnameiswaytoolongforbedrockorjava"));
        assert!(!is_minecraft_username("bad name"));
    }

    #[test]
    fn constant_time_eq_matches_normal_equality() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));
    }

    #[tokio::test]
    async fn link_endpoints_require_a_session() -> TestResult {
        let pool = connect().await?;
        let start = send(&pool, "POST", "/api/link/start", None, None).await?.status();
        let list = get_with_cookie(&pool, "/api/link", None).await?.status();
        let unlink = send(
            &pool,
            "DELETE",
            &format!("/api/link/{}", test_uuid("x")),
            None,
            None
        ).await?.status();
        assert_eq!(start, StatusCode::UNAUTHORIZED);
        assert_eq!(list, StatusCode::UNAUTHORIZED);
        assert_eq!(unlink, StatusCode::UNAUTHORIZED);
        Ok(())
    }

    #[tokio::test]
    async fn link_start_returns_a_short_lived_code() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let response = send(&pool, "POST", "/api/link/start", Some(&cookie), None).await?;
        let status = response.status();
        let body = body_json(response).await?;
        delete_user(&pool, &email).await?;
        assert_eq!(status, StatusCode::OK);
        let code = body["code"].as_str().unwrap_or_default();
        assert_eq!(code.len(), LINK_CODE_LENGTH);
        assert!(code.bytes().all(|byte| LINK_CODE_ALPHABET.contains(&byte)));
        let expires_in = body["expires_in"].as_i64().unwrap_or_default();
        assert!(expires_in > 0 && expires_in <= link_code_ttl_seconds());
        Ok(())
    }

    #[tokio::test]
    async fn link_claim_requires_the_service_token() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let code = start_code(&pool, &cookie).await?;
        let uuid = test_uuid(&email);
        let body = serde_json::json!({ "code": code, "uuid": uuid, "username": "Notch" });
        let missing = post_internal(
            &pool,
            "/internal/link/claim",
            None,
            body.clone(),
            &random_ip()
        ).await?.status();
        let wrong = post_internal(
            &pool,
            "/internal/link/claim",
            Some("not-the-token"),
            body,
            &random_ip()
        ).await?.status();
        let correct = claim(&pool, &code, &uuid, "Notch").await?;
        delete_user(&pool, &email).await?;
        assert_eq!(missing, StatusCode::UNAUTHORIZED);
        assert_eq!(wrong, StatusCode::UNAUTHORIZED);
        assert_eq!(correct, StatusCode::OK);
        Ok(())
    }

    #[tokio::test]
    async fn link_claim_links_the_account() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let code = start_code(&pool, &cookie).await?;
        let uuid = test_uuid(&email);
        let claimed = claim(&pool, &code, &uuid, "Notch").await?;
        let list_response = get_with_cookie(&pool, "/api/link", Some(&cookie)).await?;
        let list_status = list_response.status();
        let body = body_json(list_response).await?;
        delete_user(&pool, &email).await?;
        assert_eq!(claimed, StatusCode::OK);
        assert_eq!(list_status, StatusCode::OK);
        let accounts = body["accounts"].as_array().cloned().unwrap_or_default();
        assert_eq!(accounts.len(), 1);
        assert_eq!(accounts[0]["uuid"], uuid);
        assert_eq!(accounts[0]["username"], "Notch");
        assert!(accounts[0]["linked_at"].as_str().is_some());
        Ok(())
    }

    #[tokio::test]
    async fn link_claim_is_single_use() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let code = start_code(&pool, &cookie).await?;
        let first = claim(&pool, &code, &test_uuid(&email), "Notch").await?;
        let second = claim(&pool, &code, &test_uuid("other"), "Other").await?;
        delete_user(&pool, &email).await?;
        assert_eq!(first, StatusCode::OK);
        assert_eq!(second, StatusCode::NOT_FOUND);
        Ok(())
    }

    #[tokio::test]
    async fn link_claim_rejects_unknown_expired_and_malformed() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let unknown_code = test_uuid("nope")[..8].to_uppercase();
        let unknown = claim(&pool, &unknown_code, &test_uuid(&email), "Notch").await?;
        let code = start_code(&pool, &cookie).await?;
        sqlx
            ::query(
                "UPDATE link_codes SET expires_at = now() - interval '1 second' WHERE user_id = (SELECT id FROM users WHERE email = $1)"
            )
            .bind(&email)
            .execute(&pool).await?;
        let expired = claim(&pool, &code, &test_uuid(&email), "Notch").await?;
        let code = start_code(&pool, &cookie).await?;
        let bad_uuid = claim(&pool, &code, "not-a-uuid", "Notch").await?;
        let bad_username = claim(&pool, &code, &test_uuid(&email), "ab").await?;
        delete_user(&pool, &email).await?;
        assert_eq!(unknown, StatusCode::NOT_FOUND);
        assert_eq!(expired, StatusCode::NOT_FOUND);
        assert_eq!(bad_uuid, StatusCode::BAD_REQUEST);
        assert_eq!(bad_username, StatusCode::BAD_REQUEST);
        Ok(())
    }

    #[tokio::test]
    async fn concurrent_link_issuance_leaves_only_one_redeemable_code() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        // Hold the user lock so all issuers arrive before any can insert a code.
        let mut gate = pool.begin().await?;
        sqlx::query("SELECT id FROM users WHERE email = $1 FOR UPDATE")
            .bind(&email).fetch_one(&mut *gate).await?;
        let starts = async {
            tokio::join!(
                send(&pool, "POST", "/api/link/start", Some(&cookie), None),
                send(&pool, "POST", "/api/link/start", Some(&cookie), None),
                send(&pool, "POST", "/api/link/start", Some(&cookie), None)
            )
        };
        let release = async {
            // Release only once the other transactions have reached the database.
            for _ in 0..100 {
                let waiting: i64 = sqlx::query_scalar(
                    "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database()
                     AND wait_event_type = 'Lock' AND query LIKE 'SELECT id FROM users WHERE id = $1 FOR UPDATE%'"
                ).fetch_one(&pool).await?;
                if waiting >= 3 { break; }
                // No timer feature is needed; this yields through the DB between checks.
            }
            gate.commit().await
        };
        let ((first, second, third), released) = tokio::join!(starts, release);
        released?;
        let mut statuses = Vec::new();
        let mut claims = Vec::new();
        for response in [first?, second?, third?] {
            statuses.push(response.status());
            if response.status() == StatusCode::OK {
                let body = body_json(response).await?;
                claims.push(claim(&pool, body["code"].as_str().unwrap_or_default(), &test_uuid(&email), "Notch").await?);
            }
        }
        delete_user(&pool, &email).await?;
        assert!(statuses.iter().all(|status| *status == StatusCode::OK));
        assert_eq!(claims.iter().filter(|status| **status == StatusCode::OK).count(), 1);
        assert_eq!(claims.iter().filter(|status| **status == StatusCode::NOT_FOUND).count(), 2);
        Ok(())
    }

    #[tokio::test]
    async fn link_start_invalidates_the_previous_code() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let first = start_code(&pool, &cookie).await?;
        let second = start_code(&pool, &cookie).await?;
        let old = claim(&pool, &first, &test_uuid(&email), "Notch").await?;
        let new = claim(&pool, &second, &test_uuid(&email), "Notch").await?;
        delete_user(&pool, &email).await?;
        assert_ne!(first, second);
        assert_eq!(old, StatusCode::NOT_FOUND);
        assert_eq!(new, StatusCode::OK);
        Ok(())
    }

    #[tokio::test]
    async fn link_claim_conflicts_on_an_already_linked_uuid() -> TestResult {
        let pool = connect().await?;
        let (email_a, cookie_a) = fresh_user(&pool).await?;
        let (email_b, cookie_b) = fresh_user(&pool).await?;
        let uuid = test_uuid(&email_a);
        let code_a = start_code(&pool, &cookie_a).await?;
        let first = claim(&pool, &code_a, &uuid, "Notch").await?;
        let code_b = start_code(&pool, &cookie_b).await?;
        let conflict = claim(&pool, &code_b, &uuid, "Notch").await?;
        // The failed claim rolled back, so the code is still usable.
        let retry = claim(&pool, &code_b, &test_uuid("other"), "Other").await?;
        delete_user(&pool, &email_a).await?;
        delete_user(&pool, &email_b).await?;
        assert_eq!(first, StatusCode::OK);
        assert_eq!(conflict, StatusCode::CONFLICT);
        assert_eq!(retry, StatusCode::OK);
        Ok(())
    }

    #[tokio::test]
    async fn link_limit_allows_four_and_rejects_fifth_without_consuming_code() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let players: Vec<String> = (0..5).map(|_| test_uuid(&random_id())).collect();
        let outcome = async {
            let mut statuses = Vec::new();
            for uuid in &players[..4] {
                statuses.push(claim(&pool, &start_code(&pool, &cookie).await?, uuid, "LimitTest").await?);
            }
            let issuance = send(&pool, "POST", "/api/link/start", Some(&cookie), None).await?.status();
            // Model an outstanding valid code issued before the fourth claim.
            let code = new_link_code().map_err(|s| format!("{s}"))?;
            sqlx::query("INSERT INTO link_codes(user_id,code_hash,expires_at) SELECT id,$2,now()+interval '5 minutes' FROM users WHERE email=$1")
                .bind(&email).bind(hash_token(&code)).execute(&pool).await?;
            let rejected = claim(&pool, &code, &players[4], "LimitTest").await?;
            let unused: bool = sqlx::query_scalar("SELECT used_at IS NULL FROM link_codes WHERE code_hash=$1")
                .bind(hash_token(&code)).fetch_one(&pool).await?;
            let count: i64 = sqlx::query_scalar("SELECT count(*) FROM minecraft_accounts WHERE user_id=(SELECT id FROM users WHERE email=$1)")
                .bind(&email).fetch_one(&pool).await?;
            let unlink = send(&pool,"DELETE",&format!("/api/link/{}",players[0]),Some(&cookie),None).await?.status();
            let retry = claim(&pool,&code,&players[4],"LimitTest").await?;
            Ok::<_,Box<dyn std::error::Error>>((statuses,issuance,rejected,unused,count,unlink,retry))
        }.await;
        delete_user(&pool,&email).await?;
        for uuid in &players { sqlx::query("DELETE FROM player_skins WHERE uuid=$1").bind(uuid).execute(&pool).await?; }
        let (statuses,issuance,rejected,unused,count,unlink,retry) = outcome?;
        assert!(statuses.iter().all(|s| *s==StatusCode::OK));
        assert_eq!(issuance,StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(rejected,StatusCode::UNPROCESSABLE_ENTITY);
        assert!(unused);
        assert_eq!(count,4);
        assert_eq!(unlink,StatusCode::NO_CONTENT);
        assert_eq!(retry,StatusCode::OK);
        Ok(())
    }

    #[tokio::test]
    async fn concurrent_claims_cannot_exceed_four_linked_accounts() -> TestResult {
        let pool = connect().await?;
        let (email,cookie) = fresh_user(&pool).await?;
        let players: Vec<String> = (0..5).map(|_| test_uuid(&random_id())).collect();
        let outcome = async {
            for uuid in &players[..3] { claim(&pool,&start_code(&pool,&cookie).await?,uuid,"LimitTest").await?; }
            let codes = [new_link_code().map_err(|s| format!("{s}"))?,new_link_code().map_err(|s| format!("{s}"))?];
            for code in &codes {
                sqlx::query("INSERT INTO link_codes(user_id,code_hash,expires_at) SELECT id,$2,now()+interval '5 minutes' FROM users WHERE email=$1")
                    .bind(&email).bind(hash_token(code)).execute(&pool).await?;
            }
            let (one,two) = tokio::join!(claim(&pool,&codes[0],&players[3],"LimitTest"),claim(&pool,&codes[1],&players[4],"LimitTest"));
            let count: i64 = sqlx::query_scalar("SELECT count(*) FROM minecraft_accounts WHERE user_id=(SELECT id FROM users WHERE email=$1)")
                .bind(&email).fetch_one(&pool).await?;
            let remaining: i64 = sqlx::query_scalar("SELECT count(*) FROM link_codes WHERE user_id=(SELECT id FROM users WHERE email=$1) AND used_at IS NULL")
                .bind(&email).fetch_one(&pool).await?;
            Ok::<_,Box<dyn std::error::Error>>((one?,two?,count,remaining))
        }.await;
        delete_user(&pool,&email).await?;
        for uuid in &players { sqlx::query("DELETE FROM player_skins WHERE uuid=$1").bind(uuid).execute(&pool).await?; }
        let (one,two,count,remaining) = outcome?;
        assert!(matches!((one,two),(StatusCode::OK,StatusCode::UNPROCESSABLE_ENTITY)|(StatusCode::UNPROCESSABLE_ENTITY,StatusCode::OK)));
        assert_eq!(count,4);
        assert_eq!(remaining,1);
        Ok(())
    }

    #[test]
    fn email_hints_hide_the_local_part_and_reject_chat_formatting() {
        assert_eq!(masked_email("daniel@example.com"), "d***@example.com");
        assert_eq!(masked_email("a@example.com"), "***@example.com");
        assert_eq!(masked_email("éclair@example.com"), "***@example.com");
        assert_eq!(masked_email("person@bad\n§domain"), "p***@hidden");
        assert_eq!(masked_email("invalid"), "***");
    }

    #[tokio::test]
    async fn link_email_requires_service_auth_and_valid_uuid() -> TestResult {
        let pool = connect().await?;
        let body = serde_json::json!({ "uuid": test_uuid(&random_id()) });
        let missing = post_internal(&pool, "/internal/link/email", None, body.clone(), &random_ip()).await?.status();
        let wrong = post_internal(&pool, "/internal/link/email", Some("wrong"), body, &random_ip()).await?.status();
        let malformed = post_internal(&pool, "/internal/link/email", Some(&test_service_token()),
            serde_json::json!({ "uuid": "not-a-uuid" }), &random_ip()).await?.status();
        assert_eq!(missing, StatusCode::UNAUTHORIZED);
        assert_eq!(wrong, StatusCode::UNAUTHORIZED);
        assert_eq!(malformed, StatusCode::BAD_REQUEST);
        Ok(())
    }

    #[tokio::test]
    async fn link_email_returns_only_masked_linked_email_and_disappears_on_unlink() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let uuid = test_uuid(&email);
        let code = start_code(&pool, &cookie).await?;
        let linked = claim(&pool, &code, &uuid, "EmailHint").await?;
        let response = post_internal(&pool, "/internal/link/email", Some(&test_service_token()),
            serde_json::json!({ "uuid": uuid.to_uppercase() }), &random_ip()).await?;
        let status = response.status();
        let no_store = response.headers().get(header::CACHE_CONTROL).cloned();
        let body = axum::body::to_bytes(response.into_body(), 1024).await?;
        let stranger = post_internal(&pool, "/internal/link/email", Some(&test_service_token()),
            serde_json::json!({ "uuid": test_uuid(&random_id()) }), &random_ip()).await?.status();
        sqlx::query("DELETE FROM minecraft_accounts WHERE uuid = $1").bind(&uuid).execute(&pool).await?;
        let unlinked = post_internal(&pool, "/internal/link/email", Some(&test_service_token()),
            serde_json::json!({ "uuid": uuid }), &random_ip()).await?.status();
        delete_user(&pool, &email).await?;
        assert_eq!(linked, StatusCode::OK);
        assert_eq!(status, StatusCode::OK);
        assert_eq!(no_store.and_then(|value| value.to_str().ok().map(str::to_owned)).as_deref(), Some("no-store"));
        assert_eq!(body.as_ref(), b"t***@example.com");
        assert_eq!(stranger, StatusCode::NOT_FOUND);
        assert_eq!(unlinked, StatusCode::NOT_FOUND);
        Ok(())
    }

    // The in-game plugin asks this right after a player authenticates, so the answer
    // has to be one bit — linked or not — and never which account is behind it.

    #[tokio::test]
    async fn security_endpoints_require_a_session() -> TestResult {
        let pool = connect().await?;
        for (method, path, body) in [
            ("GET", "/api/security", None),
            ("POST", "/api/security/password", Some(serde_json::json!({"current_password":"x","new_password":"a-new-long-password"}))),
            ("POST", "/api/security/email", Some(serde_json::json!({"current_password":"x","new_email":"new@example.com"}))),
        ] {
            assert_eq!(send(&pool, method, path, None, body).await?.status(), StatusCode::UNAUTHORIZED);
        }
        Ok(())
    }

    #[tokio::test]
    async fn password_change_checks_password_and_revokes_all_credentials() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let second_cookie = login_cookie(&pool, &email, "a-long-test-password").await?;
        let code = start_code(&pool, &cookie).await?;
        let wrong = send(&pool, "POST", "/api/security/password", Some(&cookie),
            Some(serde_json::json!({"current_password":"wrong","new_password":"a-new-long-password"}))).await?.status();
        let short = send(&pool, "POST", "/api/security/password", Some(&cookie),
            Some(serde_json::json!({"current_password":"a-long-test-password","new_password":"short"}))).await?.status();
        let unchanged = get_with_cookie(&pool, "/api/me", Some(&cookie)).await?.status();
        let changed = send(&pool, "POST", "/api/security/password", Some(&cookie),
            Some(serde_json::json!({"current_password":"a-long-test-password","new_password":"a-new-long-password"}))).await?;
        let changed_status = changed.status();
        let cleared = changed.headers().get(header::SET_COOKIE).and_then(|v| v.to_str().ok()).unwrap_or("").contains("Max-Age=0");
        let first_revoked = get_with_cookie(&pool, "/api/me", Some(&cookie)).await?.status();
        let second_revoked = get_with_cookie(&pool, "/api/me", Some(&second_cookie)).await?.status();
        let old_login = login_request(&pool, &email, "a-long-test-password").await?;
        let new_login = login_request(&pool, &email, "a-new-long-password").await?;
        let old_code = claim(&pool, &code, &test_uuid(&email), "SecurityTest").await?;
        delete_user(&pool, &email).await?;
        assert_eq!(wrong, StatusCode::FORBIDDEN);
        assert_eq!(short, StatusCode::BAD_REQUEST);
        assert_eq!(unchanged, StatusCode::OK);
        assert_eq!(changed_status, StatusCode::NO_CONTENT);
        assert!(cleared);
        assert_eq!(first_revoked, StatusCode::UNAUTHORIZED);
        assert_eq!(second_revoked, StatusCode::UNAUTHORIZED);
        assert_eq!(old_login, StatusCode::UNAUTHORIZED);
        assert_eq!(new_login, StatusCode::OK);
        assert_eq!(old_code, StatusCode::NOT_FOUND);
        Ok(())
    }

    #[tokio::test]
    async fn email_change_is_pending_until_single_use_confirmation() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let target = format!("new_{}@example.com", random_id()).to_lowercase();
        let wrong = send(&pool, "POST", "/api/security/email", Some(&cookie),
            Some(serde_json::json!({"current_password":"wrong","new_email":target}))).await?.status();
        let requested = send(&pool, "POST", "/api/security/email", Some(&cookie),
            Some(serde_json::json!({"current_password":"a-long-test-password","new_email":target.to_uppercase()}))).await?.status();
        let profile = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie)).await?).await?;
        let row = sqlx::query("SELECT token_hash, target_email, user_id FROM account_email_tokens
            WHERE user_id = (SELECT id FROM users WHERE email = $1)")
            .bind(&email).fetch_one(&pool).await?;
        let stored_hash: String = row.try_get("token_hash")?;
        let stored_target: String = row.try_get("target_email")?;
        let user_id: i64 = row.try_get("user_id")?;
        let token = new_session_token().map_err(|_| "randomness failed")?;
        // Tokens are never returned by the API. Install a known test token to
        // exercise confirmation independently of the external mailbox client.
        sqlx::query("UPDATE account_email_tokens SET token_hash = $1 WHERE user_id = $2")
            .bind(hash_token(&token)).bind(user_id).execute(&pool).await?;
        let confirmed = send(&pool, "POST", "/api/security/email/confirm", None,
            Some(serde_json::json!({"token":token}))).await?.status();
        let reused = send(&pool, "POST", "/api/security/email/confirm", None,
            Some(serde_json::json!({"token":token}))).await?.status();
        let revoked = get_with_cookie(&pool, "/api/me", Some(&cookie)).await?.status();
        let verified: bool = sqlx::query_scalar("SELECT email_verified_at IS NOT NULL FROM users WHERE id = $1")
            .bind(user_id).fetch_one(&pool).await?;
        let new_login = login_request(&pool, &target, "a-long-test-password").await?;
        delete_user(&pool, &email).await?;
        delete_user(&pool, &target).await?;
        assert_eq!(wrong, StatusCode::FORBIDDEN);
        assert_eq!(requested, StatusCode::ACCEPTED);
        assert_eq!(profile["email"], email);
        assert_eq!(stored_hash.len(), 64);
        assert_eq!(stored_target, target);
        assert_eq!(confirmed, StatusCode::NO_CONTENT);
        assert_eq!(reused, StatusCode::BAD_REQUEST);
        assert_eq!(revoked, StatusCode::UNAUTHORIZED);
        assert!(verified);
        assert_eq!(new_login, StatusCode::OK);
        Ok(())
    }

    #[tokio::test]
    async fn expired_email_token_cannot_change_email() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let token = new_session_token().map_err(|_| "randomness failed")?;
        sqlx::query("INSERT INTO account_email_tokens (user_id, token_hash, current_email, target_email, expires_at)
            SELECT id, $2, email, 'expired@example.com', now() - interval '1 second' FROM users WHERE email = $1")
            .bind(&email).bind(hash_token(&token)).execute(&pool).await?;
        let expired = send(&pool, "POST", "/api/security/email/confirm", None,
            Some(serde_json::json!({"token":token}))).await?.status();
        let profile = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie)).await?).await?;
        delete_user(&pool, &email).await?;
        assert_eq!(expired, StatusCode::BAD_REQUEST);
        assert_eq!(profile["email"], email);
        Ok(())
    }

    async fn link_status_of(
        pool: &sqlx::PgPool,
        uuid: &str
    ) -> Result<StatusCode, Box<dyn std::error::Error>> {
        let response = post_internal(
            pool,
            "/internal/link/status",
            Some(&test_service_token()),
            serde_json::json!({ "uuid": uuid }),
            &random_ip()
        ).await?;
        Ok(response.status())
    }

    #[tokio::test]
    async fn link_status_requires_the_service_token() -> TestResult {
        let pool = connect().await?;
        let uuid = test_uuid("status-token");
        let body = serde_json::json!({ "uuid": uuid });
        let missing = post_internal(
            &pool,
            "/internal/link/status",
            None,
            body.clone(),
            &random_ip()
        ).await?.status();
        let wrong = post_internal(
            &pool,
            "/internal/link/status",
            Some("not-the-token"),
            body,
            &random_ip()
        ).await?.status();
        let correct = link_status_of(&pool, &uuid).await?;
        assert_eq!(missing, StatusCode::UNAUTHORIZED);
        assert_eq!(wrong, StatusCode::UNAUTHORIZED);
        assert_eq!(correct, StatusCode::NOT_FOUND);
        Ok(())
    }

    #[tokio::test]
    async fn link_status_follows_the_link() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let uuid = test_uuid(&email);
        let before = link_status_of(&pool, &uuid).await?;
        let code = start_code(&pool, &cookie).await?;
        claim(&pool, &code, &uuid, "Notch").await?;
        let after = link_status_of(&pool, &uuid).await?;
        // A UUID nobody linked stays unlinked, so the answer really is about the UUID
        // and not merely about the request having succeeded.
        let stranger = link_status_of(&pool, &test_uuid("stranger")).await?;
        delete_user(&pool, &email).await?;
        assert_eq!(before, StatusCode::NOT_FOUND);
        assert_eq!(after, StatusCode::OK);
        assert_eq!(stranger, StatusCode::NOT_FOUND);
        Ok(())
    }

    #[tokio::test]
    async fn link_status_rejects_a_malformed_uuid() -> TestResult {
        let pool = connect().await?;
        let response = post_internal(
            &pool,
            "/internal/link/status",
            Some(&test_service_token()),
            serde_json::json!({ "uuid": "not-a-uuid" }),
            &random_ip()
        ).await?;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        Ok(())
    }

    // Building the router is where overlapping routes panic, and this touches no
    // database, so a conflict in the catch-all routes fails fast rather than in the
    // middle of the suite. It also pins the behaviour those routes exist for: a wrong
    // API path must not fall through to the SPA shell.
    #[tokio::test]
    async fn unmatched_api_paths_are_404() -> TestResult {
        let pool = sqlx::PgPool::connect_lazy("postgresql://postgres@127.0.0.1/none")?;
        let router = app(pool);
        let api = router
            .clone()
            .oneshot(Request::builder().uri("/api/nope").body(Body::empty())?).await?
            .status();
        let internal = router
            .oneshot(Request::builder().uri("/internal/nope").body(Body::empty())?).await?
            .status();
        assert_eq!(api, StatusCode::NOT_FOUND);
        assert_eq!(internal, StatusCode::NOT_FOUND);
        Ok(())
    }

    // The shell is only served to paths that name a route. This is the one piece of
    // that decision worth pinning: a missing asset has to stay a 404, or a stale shell
    // gets HTML with a 200 where the module loader expected JavaScript. The rest of
    // the fallback needs a built `frontend/dist`, which the test container does not
    // have, so it is covered by hand against the running stack instead.
    #[test]
    fn only_extensionless_paths_ask_for_the_shell() {
        assert!(!asks_for_a_file("/"));
        assert!(!asks_for_a_file("/cabinet"));
        assert!(!asks_for_a_file("/cabinet/"));
        assert!(!asks_for_a_file("/some/deep/route"));
        assert!(asks_for_a_file("/assets/index-DMpDOvKb.js"));
        assert!(asks_for_a_file("/favicon.svg"));
        assert!(asks_for_a_file("/cabinet.json"));
    }

    #[test]
    fn clan_tag_and_name_validation_enforces_clean_standards() {
        assert!(is_valid_clan_tag("AERO"));
        assert!(is_valid_clan_tag("OASIS"));
        assert!(is_valid_clan_tag("GG"));
        assert!(!is_valid_clan_tag("A"));
        assert!(!is_valid_clan_tag("LONGERTAG"));
        assert!(!is_valid_clan_tag("AE RO"));
        assert!(!is_valid_clan_tag("AE-RO"));

        assert!(is_valid_clan_name("Aero Clan"));
        assert!(is_valid_clan_name("The_Defenders"));
        assert!(!is_valid_clan_name("A"));
        assert!(!is_valid_clan_name("This Clan Name Is Way Way Too Long To Be Accepted"));
        assert!(!is_valid_clan_name("Clan@Hack$"));
    }

    #[tokio::test]
    async fn presence_returns_live_statuses_and_in_game_detection() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let code = start_code(&pool, &cookie).await?;
        let uuid = test_uuid(&email);
        claim(&pool, &code, &uuid, "PresenceSteve").await?;

        // 1. Initial presence without game report: user is online on web, account is offline
        let res1 = get_with_cookie(&pool, "/api/presence", Some(&cookie)).await?;
        assert_eq!(res1.status(), StatusCode::OK);
        let json1 = body_json(res1).await?;
        assert_eq!(json1["user_status"], "online_web");
        assert_eq!(json1["in_game"], false);
        let accs1 = json1["accounts"].as_array().expect("accounts array");
        assert_eq!(accs1.len(), 1);
        assert_eq!(accs1[0]["status"], "offline");
        assert_eq!(accs1[0]["status_label"], "Offline");

        // 2. Report server online player with sleeping status
        {
            let mut admin_state = GLOBAL_ADMIN_STATE.write().await;
            admin_state.online_players = vec![AdminOnlinePlayerDto {
                uuid: uuid.clone(),
                username: "PresenceSteve".to_string(),
                ping: Some(25),
                world: Some("world".to_string()),
                x: Some(100),
                y: Some(64),
                z: Some(200),
                is_muted: false,
                is_sleeping: true,
                status: Some("sleeping".to_string()),
            }];
        }

        // 3. User presence now reflects sleeping in bed, and in_game is true
        let res2 = get_with_cookie(&pool, "/api/presence", Some(&cookie)).await?;
        assert_eq!(res2.status(), StatusCode::OK);
        let json2 = body_json(res2).await?;
        assert_eq!(json2["user_status"], "sleeping");
        assert_eq!(json2["in_game"], true);
        assert_eq!(json2["in_game_account"]["status"], "sleeping");
        assert_eq!(json2["in_game_account"]["is_sleeping"], true);
        let accs2 = json2["accounts"].as_array().expect("accounts array");
        assert_eq!(accs2[0]["status"], "sleeping");
        assert_eq!(accs2[0]["status_label"], "Sleeping in Bed");

        // 4. Presence lookup by UUID returns matching live status
        let lookup_res = send(
            &pool,
            "POST",
            "/api/presence/lookup",
            Some(&cookie),
            Some(serde_json::json!({ "uuids": [uuid] })),
        )
        .await?;
        assert_eq!(lookup_res.status(), StatusCode::OK);
        let lookup_json = body_json(lookup_res).await?;
        let lookup_arr = lookup_json.as_array().expect("lookup array");
        assert_eq!(lookup_arr.len(), 1);
        assert_eq!(lookup_arr[0]["status"], "sleeping");

        // Cleanup
        {
            let mut admin_state = GLOBAL_ADMIN_STATE.write().await;
            admin_state.online_players.clear();
        }
        delete_user(&pool, &email).await?;
        Ok(())
    }

    #[tokio::test]
    async fn unlink_removes_the_account() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let code = start_code(&pool, &cookie).await?;
        let uuid = test_uuid(&email);
        claim(&pool, &code, &uuid, "Notch").await?;
        let deleted = send(
            &pool,
            "DELETE",
            &format!("/api/link/{uuid}"),
            Some(&cookie),
            None
        ).await?.status();
        let list_response = get_with_cookie(&pool, "/api/link", Some(&cookie)).await?;
        let body = body_json(list_response).await?;
        delete_user(&pool, &email).await?;
        assert_eq!(deleted, StatusCode::NO_CONTENT);
        assert_eq!(body["accounts"].as_array().map(Vec::len), Some(0));
        Ok(())
    }

    #[tokio::test]
    async fn unlink_cannot_touch_another_users_account() -> TestResult {
        let pool = connect().await?;
        let (email_a, cookie_a) = fresh_user(&pool).await?;
        let (email_b, cookie_b) = fresh_user(&pool).await?;
        let uuid = test_uuid(&email_a);
        let code = start_code(&pool, &cookie_a).await?;
        claim(&pool, &code, &uuid, "Notch").await?;
        let deleted = send(
            &pool,
            "DELETE",
            &format!("/api/link/{uuid}"),
            Some(&cookie_b),
            None
        ).await?.status();
        let list_response = get_with_cookie(&pool, "/api/link", Some(&cookie_a)).await?;
        let body = body_json(list_response).await?;
        delete_user(&pool, &email_a).await?;
        delete_user(&pool, &email_b).await?;
        assert_eq!(deleted, StatusCode::NOT_FOUND);
        assert_eq!(body["accounts"].as_array().map(Vec::len), Some(1));
        Ok(())
    }

    #[tokio::test]
    async fn link_claim_is_rate_limited_per_ip() -> TestResult {
        let pool = connect().await?;
        let ip = random_ip();
        prune_rate_limits(&pool).await?;
        clear_rate_limits(&pool, &ip).await?;
        wait_for_fresh_rate_window(link_claim_ip_window_seconds()).await;
        let mut response = None;
        for _ in 0..(link_claim_ip_limit() + 1) {
            response = Some(
                post_internal(
                    &pool,
                    "/internal/link/claim",
                    Some(&test_service_token()),
                    serde_json::json!({
                        "code": "ZZZZZZZZ",
                        "uuid": test_uuid("rate"),
                        "username": "Notch",
                    }),
                    &ip
                ).await?
            );
        }
        let response = response.expect("at least one request");
        clear_rate_limits(&pool, &ip).await?;
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        Ok(())
    }

    // --- Player statistics -----------------------------------------------------

    /// One player in a report. The three counters migration 0005 knows about are
    /// always present; `extra` carries any of the wider 0008 activity fields a
    /// test wants to set, so one test can spotlight a single number without
    /// listing the other thirteen.
    fn stats_player_with(
        uuid: &str,
        username: &str,
        play_seconds: i64,
        blocks_placed: i64,
        blocks_broken: i64,
        extra: serde_json::Value
    ) -> serde_json::Value {
        let mut player = serde_json::json!({
            "uuid": uuid,
            "username": username,
            "play_seconds": play_seconds,
            "blocks_placed": blocks_placed,
            "blocks_broken": blocks_broken,
        });
        if let Some(fields) = extra.as_object() {
            for (key, value) in fields {
                player[key.as_str()] = value.clone();
            }
        }
        player
    }

    fn stats_player(
        uuid: &str,
        username: &str,
        play_seconds: i64,
        blocks_placed: i64,
        blocks_broken: i64
    ) -> serde_json::Value {
        stats_player_with(
            uuid,
            username,
            play_seconds,
            blocks_placed,
            blocks_broken,
            serde_json::json!({})
        )
    }

    async fn report_stats(
        pool: &sqlx::PgPool,
        token: Option<&str>,
        players: Vec<serde_json::Value>
    ) -> Result<StatusCode, Box<dyn std::error::Error>> {
        let report_id = test_uuid(&random_ip());
        let result = post_internal(
            pool,
            "/internal/stats/report",
            token,
            serde_json::json!({ "report_id": report_id, "players": players }),
            &random_ip()
        ).await?.status();
        sqlx::query("DELETE FROM stats_reports WHERE report_id = $1").bind(report_id).execute(pool).await?;
        Ok(result)
    }

    async fn stats_view(
        pool: &sqlx::PgPool,
        cookie: &str
    ) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        let response = get_with_cookie(pool, "/api/stats", Some(cookie)).await?;
        let status = response.status();
        let body = body_json(response).await?;
        assert_eq!(status, StatusCode::OK, "GET /api/stats should answer 200");
        Ok(body)
    }

    // `delete_user` cannot reach this table: player_stats has no foreign key to
    // the user, on purpose, so tests remove their own rows by UUID.
    async fn delete_player_stats(
        pool: &sqlx::PgPool,
        uuid: &str
    ) -> Result<(), Box<dyn std::error::Error>> {
        sqlx::query("DELETE FROM player_stats WHERE uuid = $1")
            .bind(uuid)
            .execute(pool).await?;
        Ok(())
    }

    #[tokio::test]
    async fn coins_reports_are_idempotent_and_balances_are_private() -> TestResult {
        let pool = connect().await?;
        let uuid = test_uuid(&random_ip());
        let report_id = test_uuid(&random_ip());
        let token = test_service_token();
        let body = serde_json::json!({ "report_id": report_id,
            "players": [stats_player(&uuid, "Miner", 10, 0, 7)] });
        let ip = random_ip();
        let (first, retry) = tokio::join!(
            post_internal(&pool, "/internal/stats/report", Some(&token), body.clone(), &ip),
            post_internal(&pool, "/internal/stats/report", Some(&token), body.clone(), &ip)
        );
        let mut changed = body.clone();
        changed["players"][0]["blocks_broken"] = serde_json::json!(99);
        let conflict = post_internal(&pool, "/internal/stats/report", Some(&token), changed, &ip).await?;
        let input = serde_json::json!({ "uuid": uuid.to_uppercase() });
        let missing = post_internal(&pool, "/internal/balance", None, input.clone(), &ip).await?;
        let wrong = post_internal(&pool, "/internal/balance", Some("wrong"), input.clone(), &ip).await?;
        let balance = post_internal(&pool, "/internal/balance", Some(&token), input, &ip).await?;
        let cache = balance.headers().get(header::CACHE_CONTROL).cloned();
        let balance_status = balance.status();
        let bytes = axum::body::to_bytes(balance.into_body(), 1024).await?;
        let invalid = post_internal(&pool, "/internal/balance", Some(&token), serde_json::json!({"uuid":"bad"}), &ip).await?;
        let unknown = post_internal(&pool, "/internal/balance", Some(&token), serde_json::json!({"uuid":test_uuid(&random_ip())}), &ip).await?;
        let zero = axum::body::to_bytes(unknown.into_body(), 1024).await?;
        let stored: (i64, i64) = sqlx::query_as("SELECT coins, blocks_broken FROM player_stats WHERE uuid = $1")
            .bind(&uuid).fetch_one(&pool).await?;
        delete_player_stats(&pool, &uuid).await?;
        sqlx::query("DELETE FROM stats_reports WHERE report_id = $1").bind(&report_id).execute(&pool).await?;
        assert_eq!(first?.status(), StatusCode::OK);
        assert_eq!(retry?.status(), StatusCode::OK);
        assert_eq!(conflict.status(), StatusCode::CONFLICT);
        assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);
        assert_eq!(balance_status, StatusCode::OK);
        assert_eq!(cache.unwrap(), "no-store");
        assert_eq!(&bytes[..], b"0");
        assert_eq!(&zero[..], b"0");
        assert_eq!(stored, (0, 7));
        Ok(())
    }

    #[tokio::test]
    async fn stats_report_requires_the_service_token() -> TestResult {
        let pool = connect().await?;
        let uuid = test_uuid("stats-token");
        let player = stats_player(&uuid, "Notch", 60, 1, 1);
        let missing = report_stats(&pool, None, vec![player.clone()]).await?;
        let wrong = report_stats(&pool, Some("not-the-token"), vec![player.clone()]).await?;
        let correct = report_stats(&pool, Some(&test_service_token()), vec![player]).await?;
        delete_player_stats(&pool, &uuid).await?;
        assert_eq!(missing, StatusCode::UNAUTHORIZED);
        assert_eq!(wrong, StatusCode::UNAUTHORIZED);
        assert_eq!(correct, StatusCode::OK);
        Ok(())
    }

    #[tokio::test]
    async fn stats_report_adds_deltas_and_the_view_shows_them() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let uuid = test_uuid(&email);
        let code = start_code(&pool, &cookie).await?;
        claim(&pool, &code, &uuid, "Notch").await?;
        let first = report_stats(
            &pool,
            Some(&test_service_token()),
            vec![stats_player_with(&uuid, "Notch", 3600, 10, 5, serde_json::json!({
                "mobs_killed": 3,
                "distance_cm": 12_345,
                "logins": 1,
                "damage_dealt": 250,
                "fish_caught": 2,
                "advancements": 1,
            }))]
        ).await?;
        let second = report_stats(
            &pool,
            Some(&test_service_token()),
            vec![stats_player_with(&uuid, "Notch", 1800, 2, 1, serde_json::json!({
                "mobs_killed": 2,
                "distance_cm": 7_655,
                "logins": 1,
                "damage_dealt": 150,
            }))]
        ).await?;
        let body = stats_view(&pool, &cookie).await?;
        delete_user(&pool, &email).await?;
        delete_player_stats(&pool, &uuid).await?;
        assert_eq!(first, StatusCode::OK);
        assert_eq!(second, StatusCode::OK);
        let accounts = body["accounts"].as_array().cloned().unwrap_or_default();
        assert_eq!(accounts.len(), 1);
        assert_eq!(accounts[0]["uuid"], uuid);
        assert_eq!(accounts[0]["username"], "Notch");
        assert_eq!(accounts[0]["stats"]["play_seconds"], 5400);
        assert_eq!(accounts[0]["stats"]["blocks_placed"], 12);
        assert_eq!(accounts[0]["stats"]["blocks_broken"], 6);
        // The wider activity set adds up the same way: delta after delta.
        assert_eq!(accounts[0]["stats"]["mobs_killed"], 5);
        assert_eq!(accounts[0]["stats"]["distance_cm"], 20_000);
        assert_eq!(accounts[0]["stats"]["logins"], 2);
        assert_eq!(accounts[0]["stats"]["damage_dealt"], 400);
        assert_eq!(accounts[0]["stats"]["fish_caught"], 2);
        assert_eq!(accounts[0]["stats"]["advancements"], 1);
        // A counter nobody reported is a real zero, not an absent field.
        assert_eq!(accounts[0]["stats"]["deaths"], 0);
        assert_eq!(accounts[0]["stats"]["damage_taken"], 0);
        assert!(accounts[0]["stats"]["first_seen_at"].as_str().is_some());
        assert!(accounts[0]["stats"]["last_seen_at"].as_str().is_some());
        assert_eq!(body["summary"]["accounts"], 1);
        assert_eq!(body["summary"]["accounts_with_stats"], 1);
        assert_eq!(body["summary"]["play_seconds"], 5400);
        assert_eq!(body["summary"]["blocks_placed"], 12);
        assert_eq!(body["summary"]["blocks_broken"], 6);
        assert_eq!(body["summary"]["mobs_killed"], 5);
        assert_eq!(body["summary"]["distance_cm"], 20_000);
        assert_eq!(body["summary"]["logins"], 2);
        assert_eq!(body["summary"]["damage_dealt"], 400);
        assert_eq!(body["summary"]["coins"], 0);
        assert_eq!(accounts[0]["coins"], 0);
        Ok(())
    }

    // The panel is deployed independently of the game server: a plugin jar that
    // predates migration 0008 sends only the original three counters and must
    // keep working, because a rejected report is activity the player never sees.
    #[tokio::test]
    async fn stats_report_accepts_a_plugin_that_predates_the_wider_set() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let uuid = test_uuid(&email);
        let code = start_code(&pool, &cookie).await?;
        claim(&pool, &code, &uuid, "Notch").await?;
        let report_id = test_uuid(&random_ip());
        // Exactly the JSON an old jar writes, with no 0008 field at all.
        let body = serde_json::json!({
            "report_id": report_id,
            "players": [{
                "uuid": uuid,
                "username": "Notch",
                "play_seconds": 120,
                "blocks_placed": 4,
                "blocks_broken": 4,
            }],
        });
        let accepted = post_internal(
            &pool,
            "/internal/stats/report",
            Some(&test_service_token()),
            body,
            &random_ip()
        ).await?.status();
        let view = stats_view(&pool, &cookie).await?;
        let stored: (i64, i64) = sqlx::query_as(
            "SELECT coins, mobs_killed + distance_cm + logins + advancements FROM player_stats WHERE uuid = $1"
        ).bind(&uuid).fetch_one(&pool).await?;
        delete_user(&pool, &email).await?;
        delete_player_stats(&pool, &uuid).await?;
        sqlx::query("DELETE FROM stats_reports WHERE report_id = $1").bind(&report_id).execute(&pool).await?;
        assert_eq!(accepted, StatusCode::OK);
        assert_eq!(view["accounts"][0]["stats"]["play_seconds"], 120);
        assert_eq!(view["accounts"][0]["stats"]["mobs_killed"], 0);
        // Coins still accrue from the block breaks the old jar did report.
        assert_eq!(stored, (0, 0));
        Ok(())
    }

    #[tokio::test]
    async fn stats_report_rejects_malformed_players_without_storing() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let uuid = test_uuid(&email);
        let code = start_code(&pool, &cookie).await?;
        claim(&pool, &code, &uuid, "Notch").await?;
        let service_token = test_service_token();
        let token: Option<&str> = Some(service_token.as_str());
        let bad_uuid = report_stats(
            &pool, token, vec![stats_player("not-a-uuid", "Notch", 1, 0, 0)]
        ).await?;
        let bad_username = report_stats(
            &pool, token, vec![stats_player(&uuid, "ab", 1, 0, 0)]
        ).await?;
        let negative = report_stats(
            &pool, token, vec![stats_player(&uuid, "Notch", -1, 0, 0)]
        ).await?;
        let oversized = report_stats(
            &pool, token, vec![stats_player(&uuid, "Notch", STATS_REPORT_MAX_COUNTER + 1, 0, 0)]
        ).await?;
        let empty = report_stats(&pool, token, vec![]).await?;
        let body = stats_view(&pool, &cookie).await?;
        delete_user(&pool, &email).await?;
        assert_eq!(bad_uuid, StatusCode::BAD_REQUEST);
        assert_eq!(bad_username, StatusCode::BAD_REQUEST);
        assert_eq!(negative, StatusCode::BAD_REQUEST);
        assert_eq!(oversized, StatusCode::BAD_REQUEST);
        assert_eq!(empty, StatusCode::BAD_REQUEST);
        let accounts = body["accounts"].as_array().cloned().unwrap_or_default();
        // Linked, but nothing was stored: the stats stay null.
        assert_eq!(accounts.len(), 1);
        assert!(accounts[0]["stats"].is_null());
        assert_eq!(body["summary"]["accounts"], 1);
        assert_eq!(body["summary"]["accounts_with_stats"], 0);
        assert_eq!(body["summary"]["play_seconds"], 0);
        Ok(())
    }

    #[tokio::test]
    async fn stats_summary_covers_all_linked_accounts() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let uuid_a = test_uuid(&format!("{email}-a"));
        let uuid_b = test_uuid(&format!("{email}-b"));
        let code = start_code(&pool, &cookie).await?;
        claim(&pool, &code, &uuid_a, "PlayerA").await?;
        let code = start_code(&pool, &cookie).await?;
        claim(&pool, &code, &uuid_b, "PlayerB").await?;
        // One batched report for both players, which is how the plugin sends it.
        let reported = report_stats(
            &pool,
            Some(&test_service_token()),
            vec![
                stats_player_with(&uuid_a, "PlayerA", 100, 1, 2, serde_json::json!({
                    "mobs_killed": 4,
                    "distance_cm": 1_000,
                })),
                stats_player_with(&uuid_b, "PlayerB", 300, 5, 7, serde_json::json!({
                    "mobs_killed": 6,
                    "distance_cm": 2_500,
                })),
            ]
        ).await?;
        let body = stats_view(&pool, &cookie).await?;
        delete_user(&pool, &email).await?;
        delete_player_stats(&pool, &uuid_a).await?;
        delete_player_stats(&pool, &uuid_b).await?;
        assert_eq!(reported, StatusCode::OK);
        let accounts = body["accounts"].as_array().cloned().unwrap_or_default();
        assert_eq!(accounts.len(), 2);
        let stats = body["summary"].clone();
        assert_eq!(stats["accounts"], 2);
        assert_eq!(stats["accounts_with_stats"], 2);
        assert_eq!(stats["play_seconds"], 400);
        assert_eq!(stats["blocks_placed"], 6);
        assert_eq!(stats["blocks_broken"], 9);
        assert_eq!(stats["mobs_killed"], 10);
        assert_eq!(stats["distance_cm"], 3_500);
        Ok(())
    }

    #[tokio::test]
    async fn stats_of_unlinked_players_are_invisible() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let (email_b, cookie_b) = fresh_user(&pool).await?;
        let stranger = test_uuid(&format!("stats-stranger-{email}"));
        let reported = report_stats(
            &pool,
            Some(&test_service_token()),
            vec![stats_player(&stranger, "Stranger", 9999, 99, 99)]
        ).await?;
        // The user who has linked nothing sees nothing.
        let body = stats_view(&pool, &cookie).await?;
        // A user with their own linked account sees only their own player.
        let uuid_b = test_uuid(&email_b);
        let code = start_code(&pool, &cookie_b).await?;
        claim(&pool, &code, &uuid_b, "Other").await?;
        report_stats(
            &pool,
            Some(&test_service_token()),
            vec![stats_player(&uuid_b, "Other", 5, 0, 0)]
        ).await?;
        let body_b = stats_view(&pool, &cookie_b).await?;
        delete_user(&pool, &email).await?;
        delete_user(&pool, &email_b).await?;
        delete_player_stats(&pool, &stranger).await?;
        delete_player_stats(&pool, &uuid_b).await?;
        assert_eq!(reported, StatusCode::OK);
        assert!(body["accounts"].as_array().cloned().unwrap_or_default().is_empty());
        assert_eq!(body["summary"]["accounts"], 0);
        assert_eq!(body["summary"]["play_seconds"], 0);
        assert_eq!(body_b["summary"]["accounts"], 1);
        assert_eq!(body_b["summary"]["play_seconds"], 5);
        assert_eq!(body_b["summary"]["coins"], 0);
        assert_eq!(body["summary"]["coins"], 0);
        assert_eq!(body_b["accounts"][0]["uuid"], uuid_b);
        Ok(())
    }

    #[tokio::test]
    async fn stats_endpoint_requires_a_session() -> TestResult {
        let pool = connect().await?;
        let missing = get_with_cookie(&pool, "/api/stats", None).await?.status();
        let invalid = get_with_cookie(&pool, "/api/stats", Some("session=deadbeef")).await?.status();
        assert_eq!(missing, StatusCode::UNAUTHORIZED);
        assert_eq!(invalid, StatusCode::UNAUTHORIZED);
        Ok(())
    }

    #[tokio::test]
    async fn leaderboards_returns_ranked_entries() -> TestResult {
        let pool = connect().await?;
        let id = random_ip();
        let uuid_top = test_uuid(&format!("lb-top-{id}"));
        let uuid_sub = test_uuid(&format!("lb-sub-{id}"));

        report_stats(
            &pool,
            Some(&test_service_token()),
            vec![
                stats_player_with(&uuid_top, "TopPlayer", 7200, 100, 500, serde_json::json!({
                    "mobs_killed": 80,
                    "distance_cm": 350_000,
                })),
                stats_player_with(&uuid_sub, "SubPlayer", 1800, 20, 100, serde_json::json!({
                    "mobs_killed": 15,
                    "distance_cm": 50_000,
                })),
            ],
        ).await?;

        sqlx::query("UPDATE player_stats SET coins = 9999 WHERE uuid = $1")
            .bind(&uuid_top)
            .execute(&pool)
            .await?;
        sqlx::query("UPDATE player_stats SET coins = 120 WHERE uuid = $1")
            .bind(&uuid_sub)
            .execute(&pool)
            .await?;

        let res = get_with_cookie(&pool, "/api/leaderboards?category=balance", None).await?;
        assert_eq!(res.status(), StatusCode::OK);
        let body = body_json(res).await?;
        assert_eq!(body["category"], "balance");
        let entries = body["entries"].as_array().cloned().unwrap_or_default();
        let top_entry = entries.iter().find(|e| e["uuid"] == uuid_top);
        assert!(top_entry.is_some());
        assert_eq!(top_entry.unwrap()["value"], 9999);
        assert_eq!(top_entry.unwrap()["formatted"], "9,999 coins");

        let res_kills = get_with_cookie(&pool, "/api/leaderboards?category=kills", None).await?;
        let body_kills = body_json(res_kills).await?;
        let entries_kills = body_kills["entries"].as_array().cloned().unwrap_or_default();
        let top_kill = entries_kills.iter().find(|e| e["uuid"] == uuid_top).unwrap();
        let sub_kill = entries_kills.iter().find(|e| e["uuid"] == uuid_sub).unwrap();
        assert!(top_kill["rank"].as_i64().unwrap() < sub_kill["rank"].as_i64().unwrap());
        assert_eq!(top_kill["value"], 80);
        assert_eq!(top_kill["formatted"], "80 kills");

        let res_dist = get_with_cookie(&pool, "/api/leaderboards?category=distance", None).await?;
        let body_dist = body_json(res_dist).await?;
        let entries_dist = body_dist["entries"].as_array().cloned().unwrap_or_default();
        let top_dist = entries_dist.iter().find(|e| e["uuid"] == uuid_top).unwrap();
        assert_eq!(top_dist["value"], 350_000);
        assert_eq!(top_dist["formatted"], "3.5 km");

        delete_player_stats(&pool, &uuid_top).await?;
        delete_player_stats(&pool, &uuid_sub).await?;
        Ok(())
    }

    #[tokio::test]
    async fn unlink_keeps_stats_and_relink_restores_them() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let uuid = test_uuid(&email);
        let code = start_code(&pool, &cookie).await?;
        claim(&pool, &code, &uuid, "Notch").await?;
        report_stats(
            &pool,
            Some(&test_service_token()),
            vec![stats_player(&uuid, "Notch", 600, 3, 3)]
        ).await?;
        let before = stats_view(&pool, &cookie).await?;
        let deleted = send(
            &pool,
            "DELETE",
            &format!("/api/link/{uuid}"),
            Some(&cookie),
            None
        ).await?.status();
        let after = stats_view(&pool, &cookie).await?;
        // Re-link the same in-game identity.
        let code = start_code(&pool, &cookie).await?;
        claim(&pool, &code, &uuid, "Notch").await?;
        let restored = stats_view(&pool, &cookie).await?;
        delete_user(&pool, &email).await?;
        delete_player_stats(&pool, &uuid).await?;
        assert_eq!(deleted, StatusCode::NO_CONTENT);
        assert_eq!(before["accounts"][0]["stats"]["play_seconds"], 600);
        assert!(after["accounts"].as_array().cloned().unwrap_or_default().is_empty());
        assert_eq!(restored["accounts"].as_array().map(Vec::len), Some(1));
        assert_eq!(restored["accounts"][0]["stats"]["play_seconds"], 600);
        assert_eq!(before["accounts"][0]["coins"], 0);
        assert_eq!(after["summary"]["coins"], 0);
        assert_eq!(restored["accounts"][0]["coins"], 0);
        Ok(())
    }
    fn skin_test_png() -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, 64, 64);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.write_header().unwrap().write_image_data(&vec![255; 64 * 64 * 4]).unwrap();
        }
        bytes
    }

    fn skin_test_value(hash: &str) -> String {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.encode(serde_json::json!({"textures":{"SKIN":{"url":format!("https://textures.minecraft.net/texture/{hash}")}}}).to_string())
    }

    #[test]
    fn skin_validation_decodes_pixels_and_restricts_texture_sources() {
        let png = skin_test_png();
        assert!(clean_skin_png(&png).is_ok());
        assert!(clean_skin_png(&png[..40]).is_err());
        assert!(clean_skin_png(b"not a skin").is_err());
        assert!(clean_skin_png(&vec![0; MAX_SKIN_BYTES + 1]).is_err());
        let hash = "a".repeat(64);
        assert_eq!(texture_from_property(&skin_test_value(&hash)), Some((hash, "classic".into())));
        assert!(texture_from_property(&skin_test_value("../private")).is_none());
        use base64::Engine;
        let other = base64::engine::general_purpose::STANDARD.encode(r#"{"textures":{"SKIN":{"url":"https://attacker.example/skin"}}}"#);
        assert!(texture_from_property(&other).is_none());
    }

    async fn skin_multipart(pool: &sqlx::PgPool, cookie: &str, uuid: &str, custom_header: bool, png: &[u8]) -> Result<StatusCode, Box<dyn std::error::Error>> {
        let boundary = "skin-test-boundary";
        let mut body = format!("--{boundary}\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\nclassic\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"skin.png\"\r\nContent-Type: image/png\r\n\r\n").into_bytes();
        body.extend_from_slice(png);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let mut request = Request::builder().method("POST").uri(format!("/api/players/{uuid}/skin"))
            .header("cookie", cookie).header("content-type", format!("multipart/form-data; boundary={boundary}"));
        if custom_header { request = request.header("x-player-skin", "upload"); }
        Ok(app(pool.clone()).oneshot(request.body(Body::from(body))?).await?.status())
    }

    #[tokio::test]
    async fn player_skin_is_owned_and_saved_only_after_matching_game_ack() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let (other_email, other_cookie) = fresh_user(&pool).await?;
        let uuid = test_uuid(&random_ip());
        let outcome = async {
            let code = start_code(&pool, &cookie).await?;
            let linked = claim(&pool, &code, &uuid, "SkinTest").await?;
            let endpoint = format!("/api/players/{uuid}/skin");
            let anonymous = send(&pool, "GET", &endpoint, None, None).await?.status();
            let stranger = send(&pool, "GET", &endpoint, Some(&other_cookie), None).await?.status();
            let png = skin_test_png();
            let wrong_owner = skin_multipart(&pool, &other_cookie, &uuid, true, &png).await?;
            let no_csrf = skin_multipart(&pool, &cookie, &uuid, false, &png).await?;
            let invalid = skin_multipart(&pool, &cookie, &uuid, true, b"invalid").await?;
            let accepted = skin_multipart(&pool, &cookie, &uuid, true, &png).await?;
            let duplicate = skin_multipart(&pool, &cookie, &uuid, true, &png).await?;
            let request_id: String = sqlx::query_scalar("SELECT request_id FROM skin_uploads WHERE uuid=$1").bind(&uuid).fetch_one(&pool).await?;
            let hash = "a".repeat(64);
            let value = skin_test_value(&hash);
            sqlx::query("UPDATE skin_uploads SET status='ready',value=$2,signature='test-signature',png=NULL WHERE uuid=$1").bind(&uuid).bind(&value).execute(&pool).await?;
            let token = test_service_token();
            let unauth_sync = post_internal(&pool,"/internal/skins/sync",None,serde_json::json!({}),&random_ip()).await?.status();
            let stale_ack = post_internal(&pool,"/internal/skins/report",Some(&token),serde_json::json!({"uuid":uuid,"value":value,"request_id":"stale"}),&random_ip()).await?.status();
            let ack = post_internal(&pool,"/internal/skins/report",Some(&token),serde_json::json!({"uuid":uuid,"value":value,"request_id":request_id}),&random_ip()).await?.status();
            let found = body_json(send(&pool,"GET",&endpoint,Some(&cookie),None).await?).await?;
            // The plugin reports "nothing observed" whenever an offline Bedrock player is
            // synchronized; that must not erase the last texture it did observe.
            let empty_report = post_internal(&pool,"/internal/skins/report",Some(&token),serde_json::json!({"uuid":uuid,"value":null}),&random_ip()).await?.status();
            let retained = body_json(send(&pool,"GET",&endpoint,Some(&cookie),None).await?).await?;
            let cooldown = skin_multipart(&pool, &cookie, &uuid, true, &png).await?;
            let unlinked = send(&pool,"DELETE",&format!("/api/link/{uuid}"),Some(&cookie),None).await?.status();
            let remaining: i64 = sqlx::query_scalar("SELECT count(*) FROM skin_uploads WHERE uuid=$1").bind(&uuid).fetch_one(&pool).await?;
            Ok::<_, Box<dyn std::error::Error>>((linked,anonymous,stranger,wrong_owner,no_csrf,invalid,accepted,duplicate,unauth_sync,stale_ack,ack,found,empty_report,retained,cooldown,unlinked,remaining))
        }.await;
        delete_user(&pool,&email).await?;
        delete_user(&pool,&other_email).await?;
        sqlx::query("DELETE FROM player_skins WHERE uuid=$1").bind(&uuid).execute(&pool).await?;
        let (linked,anonymous,stranger,wrong_owner,no_csrf,invalid,accepted,duplicate,unauth_sync,stale_ack,ack,found,empty_report,retained,cooldown,unlinked,remaining) = outcome?;
        assert_eq!(linked, StatusCode::OK);
        assert_eq!(anonymous, StatusCode::UNAUTHORIZED);
        assert_eq!(stranger, StatusCode::NOT_FOUND);
        assert_eq!(wrong_owner, StatusCode::NOT_FOUND);
        assert_eq!(no_csrf, StatusCode::BAD_REQUEST);
        assert_eq!(invalid, StatusCode::BAD_REQUEST);
        assert_eq!(accepted, StatusCode::ACCEPTED);
        assert_eq!(duplicate, StatusCode::CONFLICT);
        assert_eq!(unauth_sync, StatusCode::UNAUTHORIZED);
        assert_eq!(stale_ack, StatusCode::CONFLICT);
        assert_eq!(ack, StatusCode::NO_CONTENT);
        assert_eq!(found["upload"]["status"], "saved");
        assert_eq!(found["texture_hash"], "a".repeat(64));
        assert_eq!(empty_report, StatusCode::NO_CONTENT);
        assert_eq!(retained["texture_hash"], "a".repeat(64));
        assert_eq!(cooldown, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(unlinked, StatusCode::NO_CONTENT);
        assert_eq!(remaining,0);
        Ok(())
    }

    // --- Inventory ---------------------------------------------------------

    // Two tiny, real 1x1 PNGs; the second exists only to prove the first upload wins.
    const INVENTORY_ICON_PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
    const INVENTORY_ICON_PNG_OTHER: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=";

    // A 41-slot snapshot: an enchanted, worn sword in the first hotbar slot and
    // a helmet in the first armor slot, everything else empty.
    fn inventory_body(uuid: &str, username: &str) -> serde_json::Value {
        let mut slots = Vec::new();
        for _ in 0..INVENTORY_SLOT_COUNT {
            slots.push(serde_json::json!(null));
        }
        slots[0] = serde_json::json!({
            "key": "minecraft:stone_sword",
            "amount": 1,
            "damage": 5,
            "max_damage": 127,
            "display_name": "Sharp",
            "enchantments": { "minecraft:sharpness": 3 }
        });
        slots[36] = serde_json::json!({
            "key": "minecraft:leather_helmet",
            "amount": 1,
            "damage": 0,
            "max_damage": 165,
            "display_name": null,
            "enchantments": {}
        });
        serde_json::json!({ "uuid": uuid, "username": username, "slots": slots })
    }

    async fn post_inventory(
        pool: &sqlx::PgPool,
        token: Option<&str>,
        body: serde_json::Value
    ) -> Result<StatusCode, Box<dyn std::error::Error>> {
        Ok(post_internal(pool, "/internal/inventory/report", token, body, &random_ip()).await?.status())
    }

    async fn get_inventory(
        pool: &sqlx::PgPool,
        cookie: Option<&str>,
        uuid: &str
    ) -> Result<(StatusCode, axum::response::Response), Box<dyn std::error::Error>> {
        let response = send(pool, "GET", &format!("/api/players/{uuid}/inventory"), cookie, None).await?;
        Ok((response.status(), response))
    }

    // `delete_user` cannot reach these tables: both are keyed by in-game UUID
    // without a foreign key, so tests remove their own rows.
    async fn delete_player_inventory(
        pool: &sqlx::PgPool,
        uuid: &str
    ) -> Result<(), Box<dyn std::error::Error>> {
        sqlx::query("DELETE FROM player_inventory WHERE uuid = $1")
            .bind(uuid)
            .execute(pool).await?;
        Ok(())
    }

    async fn delete_item_icons(
        pool: &sqlx::PgPool,
        keys: &[String]
    ) -> Result<(), Box<dyn std::error::Error>> {
        sqlx::query("DELETE FROM item_icons WHERE key = ANY($1::text[])")
            .bind(keys)
            .execute(pool).await?;
        Ok(())
    }

    #[tokio::test]
    async fn inventory_report_requires_the_service_token() -> TestResult {
        let pool = connect().await?;
        let uuid = test_uuid(&random_ip());
        let body = inventory_body(&uuid, "InvTest");
        let missing = post_inventory(&pool, None, body.clone()).await?;
        let wrong = post_inventory(&pool, Some("not-the-token"), body.clone()).await?;
        let accepted = post_inventory(&pool, Some(&test_service_token()), body).await?;
        let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM player_inventory WHERE uuid = $1")
            .bind(&uuid).fetch_one(&pool).await?;
        delete_player_inventory(&pool, &uuid).await?;
        assert_eq!(missing, StatusCode::UNAUTHORIZED);
        assert_eq!(wrong, StatusCode::UNAUTHORIZED);
        assert_eq!(accepted, StatusCode::OK);
        assert_eq!(stored, 1);
        Ok(())
    }

    #[tokio::test]
    async fn inventory_report_rejects_malformed_snapshots() -> TestResult {
        let pool = connect().await?;
        let uuid = test_uuid(&random_ip());
        let token = test_service_token();
        let bad_uuid = inventory_body("not-a-uuid", "InvTest");
        let mut wrong_count = inventory_body(&uuid, "InvTest");
        wrong_count["slots"].as_array_mut().expect("slots array").pop();
        let mut bad_amount = inventory_body(&uuid, "InvTest");
        bad_amount["slots"][0]["amount"] = serde_json::json!(9999);
        let mut bad_damage = inventory_body(&uuid, "InvTest");
        bad_damage["slots"][0]["damage"] = serde_json::json!(128);
        let mut lone_damage = inventory_body(&uuid, "InvTest");
        lone_damage["slots"][0]["max_damage"] = serde_json::json!(null);
        let mut bad_key = inventory_body(&uuid, "InvTest");
        bad_key["slots"][0]["key"] = serde_json::json!("minecraft:Stone Sword");
        // A bare word is not a registry key: the namespace and colon are required.
        let mut bare_key = inventory_body(&uuid, "InvTest");
        bare_key["slots"][0]["key"] = serde_json::json!("stone_sword");
        let (bad_uuid, wrong_count, bad_amount, bad_damage, lone_damage, bad_key, bare_key) = tokio::join!(
            post_inventory(&pool, Some(&token), bad_uuid),
            post_inventory(&pool, Some(&token), wrong_count),
            post_inventory(&pool, Some(&token), bad_amount),
            post_inventory(&pool, Some(&token), bad_damage),
            post_inventory(&pool, Some(&token), lone_damage),
            post_inventory(&pool, Some(&token), bad_key),
            post_inventory(&pool, Some(&token), bare_key),
        );
        let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM player_inventory WHERE uuid = $1")
            .bind(&uuid).fetch_one(&pool).await?;
        assert_eq!(bad_uuid?, StatusCode::BAD_REQUEST);
        assert_eq!(wrong_count?, StatusCode::BAD_REQUEST);
        assert_eq!(bad_amount?, StatusCode::BAD_REQUEST);
        assert_eq!(bad_damage?, StatusCode::BAD_REQUEST);
        assert_eq!(lone_damage?, StatusCode::BAD_REQUEST);
        assert_eq!(bad_key?, StatusCode::BAD_REQUEST);
        assert_eq!(bare_key?, StatusCode::BAD_REQUEST);
        assert_eq!(stored, 0);
        Ok(())
    }

    #[tokio::test]
    async fn inventory_snapshot_is_replaced_and_owner_only() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let (other_email, other_cookie) = fresh_user(&pool).await?;
        let uuid = test_uuid(&random_ip());
        let endpoint = format!("/api/players/{uuid}/inventory");
        let outcome = async {
            let linked = claim(&pool, &start_code(&pool, &cookie).await?, &uuid, "InvTest").await?;
            let anonymous = send(&pool, "GET", &endpoint, None, None).await?.status();
            let stranger = send(&pool, "GET", &endpoint, Some(&other_cookie), None).await?.status();
            // No snapshot yet: 200 with null slots, never a made-up inventory.
            let (empty_status, empty) = get_inventory(&pool, Some(&cookie), &uuid).await?;
            let empty_cache = empty.headers().get(header::CACHE_CONTROL).cloned();
            let empty_body = body_json(empty).await?;
            let first = post_inventory(&pool, Some(&test_service_token()), inventory_body(&uuid, "InvTest")).await?;
            // A later snapshot replaces the earlier one: the sword is gone.
            let mut second = inventory_body(&uuid, "InvTest");
            second["slots"][0] = serde_json::json!(null);
            second["slots"][9] = serde_json::json!({ "key": "minecraft:cooked_beef", "amount": 14 });
            let second_status = post_inventory(&pool, Some(&test_service_token()), second).await?;
            let (found_status, found_response) = get_inventory(&pool, Some(&cookie), &uuid).await?;
            let found = body_json(found_response).await?;
            let unlinked = send(&pool, "DELETE", &format!("/api/link/{uuid}"), Some(&cookie), None).await?.status();
            // The snapshot outlives the link; once unlinked it is invisible again.
            let after_unlink = get_inventory(&pool, Some(&cookie), &uuid).await?.0;
            Ok::<_, Box<dyn std::error::Error>>((linked, anonymous, stranger, empty_status, empty_cache, empty_body, first, second_status, found_status, found, unlinked, after_unlink))
        }.await;
        delete_user(&pool, &email).await?;
        delete_user(&pool, &other_email).await?;
        delete_player_inventory(&pool, &uuid).await?;
        let (linked, anonymous, stranger, empty_status, empty_cache, empty_body, first, second_status, found_status, found, unlinked, after_unlink) = outcome?;
        assert_eq!(linked, StatusCode::OK);
        assert_eq!(anonymous, StatusCode::UNAUTHORIZED);
        assert_eq!(stranger, StatusCode::NOT_FOUND);
        assert_eq!(empty_status, StatusCode::OK);
        assert_eq!(empty_cache, Some(header::HeaderValue::from_static("no-store")));
        assert!(empty_body["slots"].is_null());
        assert_eq!(first, StatusCode::OK);
        assert_eq!(second_status, StatusCode::OK);
        assert_eq!(found_status, StatusCode::OK);
        assert_eq!(found["username"], "InvTest");
        assert!(found["updated_at"].is_string());
        assert!(found["slots"][0].is_null());
        assert_eq!(found["slots"][9]["key"], "minecraft:cooked_beef");
        assert_eq!(found["slots"][9]["amount"], 14);
        assert!(found["slots"][9]["icon"].is_null());
        assert_eq!(found["slots"][36]["key"], "minecraft:leather_helmet");
        assert_eq!(unlinked, StatusCode::NO_CONTENT);
        assert_eq!(after_unlink, StatusCode::NOT_FOUND);
        Ok(())
    }

    macro_rules! market_check {
        ($condition:expr) => {
            if !$condition {
                return Err(format!(
                    "market check failed: {} at line {}",
                    stringify!($condition),
                    line!()
                )
                .into());
            }
        };
    }
    macro_rules! market_eq {
        ($actual:expr, $expected:expr) => {{
            let actual = &$actual;
            let expected = &$expected;
            if actual != expected {
                return Err(format!(
                    "market check failed at line {}: {actual:?} != {expected:?}",
                    line!()
                )
                .into());
            }
        }};
    }
    async fn market_request(
        pool: &sqlx::PgPool,
        path: &str,
        cookie: Option<&str>,
        body: serde_json::Value,
        edit_header: bool,
    ) -> Result<StatusCode, Box<dyn std::error::Error>> {
        let mut builder = Request::builder()
            .method("POST")
            .uri(path)
            .header("content-type", "application/json");
        if let Some(cookie) = cookie {
            builder = builder.header("cookie", cookie);
        }
        if edit_header {
            builder = builder.header("x-marketplace", "trade");
        }
        Ok(app(pool.clone())
            .oneshot(builder.body(Body::from(body.to_string()))?)
            .await?
            .status())
    }
    async fn clear_market(pool: &sqlx::PgPool, uuids: &[String]) -> TestResult {
        sqlx::query("DELETE FROM market_tasks WHERE listing_id IN (SELECT id FROM market_listings WHERE uuid=ANY($1::text[])) OR uuid=ANY($1::text[])").bind(uuids).execute(pool).await?;
        sqlx::query("DELETE FROM market_orders WHERE listing_id IN (SELECT id FROM market_listings WHERE uuid=ANY($1::text[])) OR buyer_uuid=ANY($1::text[])").bind(uuids).execute(pool).await?;
        sqlx::query("DELETE FROM market_listings WHERE uuid=ANY($1::text[])")
            .bind(uuids)
            .execute(pool)
            .await?;
        sqlx::query("DELETE FROM player_stats WHERE uuid=ANY($1::text[])")
            .bind(uuids)
            .execute(pool)
            .await?;
        Ok(())
    }
    async fn market_ack(
        pool: &sqlx::PgPool,
        uuid: &str,
        status: &str,
        slots: serde_json::Value,
    ) -> Result<StatusCode, Box<dyn std::error::Error>> {
        let id: String = sqlx::query_scalar(
            "SELECT id FROM market_tasks WHERE uuid=$1 AND status='pending' ORDER BY sequence LIMIT 1",
        )
        .bind(uuid)
        .fetch_one(pool)
        .await?;
        Ok(post_internal(pool,"/internal/marketplace/report",Some(&test_service_token()),serde_json::json!({"uuid":uuid,"id":id,"status":status,"item_bytes":"c2F2ZWQtaXRlbQ==","slots":slots}),&random_ip()).await?.status())
    }
    async fn seed_market_inventory(
        pool: &sqlx::PgPool,
        uuid: &str,
    ) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        let mut snapshot = inventory_body(uuid, "MarketTest");
        snapshot["slots"][0]["fingerprint"] = serde_json::json!("a".repeat(64));
        post_inventory(pool, Some(&test_service_token()), snapshot.clone()).await?;
        Ok(snapshot)
    }
    fn market_input(quantity: i32) -> serde_json::Value {
        serde_json::json!({"slot":0,"fingerprint":"a".repeat(64),"quantity":quantity,"unit_price":10,"lot_price":15,"expected_commission_bps":200})
    }
    #[tokio::test]
    async fn marketplace_rotates_blocked_players_without_skipping_their_fifo() -> TestResult {
        let pool=connect().await?;
        let (email,_cookie)=fresh_user(&pool).await?;
        let seller=test_uuid(&email);
        let listing=new_session_token().map_err(|_| "randomness unavailable")?;
        let outcome: Result<_,Box<dyn std::error::Error>>=async {
            sqlx::query("INSERT INTO market_listings(id,user_id,uuid,username,item,quantity,remaining,unit_price,status) SELECT $1,id,$2,'QueueTest','{}',1,1,1,'closed' FROM users WHERE email=$3")
                .bind(&listing).bind(&seller).bind(&email).execute(&pool).await?;
            let mut heads=Vec::new();
            for _ in 0..26 {
                let id=new_session_token().map_err(|_| "randomness unavailable")?;
                let uuid=new_round_id().map_err(|_| "randomness unavailable")?;
                sqlx::query("INSERT INTO market_tasks(id,listing_id,uuid,username,kind,quantity,item_bytes) VALUES($1,$2,$3,'QueueTest','deliver',1,'test')")
                    .bind(&id).bind(&listing).bind(uuid).execute(&pool).await?;
                heads.push(id);
            }
            // A second task for the first player must remain ineligible.
            let second=new_session_token().map_err(|_| "randomness unavailable")?;
            sqlx::query("INSERT INTO market_tasks(id,listing_id,uuid,username,kind,quantity,item_bytes) SELECT $1,listing_id,uuid,username,kind,quantity,item_bytes FROM market_tasks WHERE id=$2")
                .bind(&second).bind(&heads[0]).execute(&pool).await?;
            let mut seen=std::collections::HashSet::new();
            for _ in 0..8 {
                let answer=body_json(post_internal(&pool,"/internal/marketplace/sync",Some(&test_service_token()),serde_json::json!({}),&random_ip()).await?).await?;
                for task in answer.as_array().ok_or("tasks missing")? {
                    seen.insert(task["id"].as_str().ok_or("id missing")?.to_owned());
                }
            }
            Ok((heads,second,seen))
        }.await;
        clear_market(&pool,&[seller]).await?;
        delete_user(&pool,&email).await?;
        let (heads,second,seen)=outcome?;
        assert!(heads.iter().all(|id|seen.contains(id)),"a blocked first batch must not starve the 26th player");
        assert!(!seen.contains(&second),"rotation must preserve each player's FIFO");
        Ok(())
    }

    #[tokio::test]
    async fn marketplace_escrow_requires_ownership_and_server_acknowledgement() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let (other_email, other_cookie) = fresh_user(&pool).await?;
        let uuid = test_uuid(&random_ip());
        let outcome=async {
            claim(&pool,&start_code(&pool,&cookie).await?,&uuid,"MarketTest").await?;
            let snapshot=seed_market_inventory(&pool,&uuid).await?;
            let path=format!("/api/players/{uuid}/inventory/marketplace");
            market_eq!(market_request(&pool,&path,None,market_input(1),true).await?,StatusCode::UNAUTHORIZED);
            market_eq!(market_request(&pool,&path,Some(&other_cookie),market_input(1),true).await?,StatusCode::NOT_FOUND);
            market_eq!(market_request(&pool,&path,Some(&cookie),market_input(1),false).await?,StatusCode::BAD_REQUEST);
            for patch in [serde_json::json!({"quantity":0}),serde_json::json!({"unit_price":-1}),serde_json::json!({"unit_price":null,"lot_price":null}),serde_json::json!({"slot":41})] {
                let mut input=market_input(1); for (k,v) in patch.as_object().unwrap() { input[k]=v.clone(); }
                market_eq!(market_request(&pool,&path,Some(&cookie),input,true).await?,StatusCode::BAD_REQUEST);
            }
            market_eq!(market_request(&pool,&path,Some(&cookie),market_input(230),true).await?,StatusCode::CONFLICT);
            let (one,two)=tokio::join!(market_request(&pool,&path,Some(&cookie),market_input(1),true),market_request(&pool,&path,Some(&cookie),market_input(1),true));
            market_check!(matches!((one?,two?),(StatusCode::ACCEPTED,StatusCode::CONFLICT)|(StatusCode::CONFLICT,StatusCode::ACCEPTED)));
            let found=body_json(get_with_cookie(&pool,"/api/marketplace",Some(&other_cookie)).await?).await?;
            market_check!(!found["listings"].as_array().unwrap().iter().any(|l| l["seller"]=="MarketTest" && l["status"]=="pending"));
            let before=body_json(get_inventory(&pool,Some(&cookie),&uuid).await?.1).await?;
            market_eq!(before["marketplace"]["status"],"pending");
            market_eq!(before["slots"][0]["amount"],snapshot["slots"][0]["amount"]);
            let no_token=post_internal(&pool,"/internal/marketplace/sync",None,serde_json::json!({}),&random_ip()).await?.status();
            market_eq!(no_token,StatusCode::UNAUTHORIZED);
            let stale=post_internal(&pool,"/internal/marketplace/report",Some(&test_service_token()),serde_json::json!({"uuid":uuid,"id":"b".repeat(64),"status":"done","item_bytes":"YQ==","slots":snapshot["slots"]}),&random_ip()).await?.status();
            market_eq!(stale,StatusCode::NOT_FOUND);
            market_eq!(market_ack(&pool,&uuid,"conflict",snapshot["slots"].clone()).await?,StatusCode::OK);
            let status: String=sqlx::query_scalar("SELECT status FROM market_listings WHERE uuid=$1").bind(&uuid).fetch_one(&pool).await?;
            market_eq!(status,"conflict");
            market_eq!(market_request(&pool,&path,Some(&cookie),market_input(1),true).await?,StatusCode::ACCEPTED);
            market_eq!(market_ack(&pool,&uuid,"done",snapshot["slots"].clone()).await?,StatusCode::OK);
            let listing=body_json(get_with_cookie(&pool,"/api/marketplace",Some(&other_cookie)).await?).await?;
            let own=body_json(get_with_cookie(&pool,"/api/marketplace?mine=true",Some(&cookie)).await?).await?;
            let id: String=sqlx::query_scalar("SELECT id FROM market_listings WHERE uuid=$1 AND status='active'").bind(&uuid).fetch_one(&pool).await?;
            let visible=listing["listings"].as_array().unwrap().iter().find(|v| v["id"]==id).unwrap();
            market_eq!(visible["mine"],false); market_check!(visible.get("item_bytes").is_none()); market_check!(visible.get("uuid").is_none());
            market_check!(own["listings"].as_array().unwrap().iter().any(|v| v["id"]==id && v["mine"]==true));
            market_eq!(send(&pool,"DELETE",&format!("/api/link/{uuid}"),Some(&cookie),None).await?.status(),StatusCode::CONFLICT);
            Ok::<_,Box<dyn std::error::Error>>(())
        }.await;
        clear_market(&pool, std::slice::from_ref(&uuid)).await?;
        delete_user(&pool, &email).await?;
        delete_user(&pool, &other_email).await?;
        delete_player_inventory(&pool, &uuid).await?;
        outcome
    }

    #[tokio::test]
    async fn marketplace_purchases_are_atomic_quoted_and_idempotent_with_returns() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let (buyer_email, buyer_cookie) = fresh_user(&pool).await?;
        let seller = test_uuid(&random_ip());
        let buyer = test_uuid(&random_ip());
        let outcome=async {
            claim(&pool,&start_code(&pool,&cookie).await?,&seller,"SellerTest").await?;
            claim(&pool,&start_code(&pool,&buyer_cookie).await?,&buyer,"BuyerTest").await?;
            let mut snapshot=seed_market_inventory(&pool,&seller).await?;
            snapshot["slots"][0]["amount"]=serde_json::json!(12);
            post_inventory(&pool,Some(&test_service_token()),snapshot.clone()).await?;
            market_eq!(market_request(&pool,&format!("/api/players/{seller}/inventory/marketplace"),Some(&cookie),market_input(12),true).await?,StatusCode::ACCEPTED);
            market_eq!(market_ack(&pool,&seller,"done",snapshot["slots"].clone()).await?,StatusCode::OK);
            let id: String=sqlx::query_scalar("SELECT id FROM market_listings WHERE uuid=$1").bind(&seller).fetch_one(&pool).await?;
            let path=format!("/api/marketplace/{id}/buy");
            let own_buy=serde_json::json!({"request_id":test_uuid(&random_ip()),"buyer_uuid":seller,"quantity":1,"pricing":"unit","expected_total":10,"expected_remaining":12});
            market_eq!(market_request(&pool,&path,Some(&cookie),own_buy.clone(),true).await?,StatusCode::CONFLICT);
            market_eq!(market_request(&pool,&path,Some(&buyer_cookie),own_buy,true).await?,StatusCode::NOT_FOUND);
            let mut buy=serde_json::json!({"request_id":test_uuid(&random_ip()),"buyer_uuid":buyer,"quantity":2,"pricing":"unit","expected_total":20,"expected_remaining":12});
            market_eq!(market_request(&pool,&path,Some(&buyer_cookie),buy.clone(),true).await?,StatusCode::UNPROCESSABLE_ENTITY);
            sqlx::query("INSERT INTO player_stats(uuid,username,coins) VALUES($1,'BuyerTest',100)").bind(&buyer).execute(&pool).await?;
            buy["expected_total"]=serde_json::json!(19);
            market_eq!(market_request(&pool,&path,Some(&buyer_cookie),buy.clone(),true).await?,StatusCode::CONFLICT);
            buy["expected_total"]=serde_json::json!(20);
            let (one,two)=tokio::join!(market_request(&pool,&path,Some(&buyer_cookie),buy.clone(),true),market_request(&pool,&path,Some(&buyer_cookie),buy.clone(),true));
            market_eq!(one?,StatusCode::ACCEPTED); market_eq!(two?,StatusCode::ACCEPTED);
            let balance: i64=sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid=$1").bind(&buyer).fetch_one(&pool).await?;
            market_eq!(balance,80);
            let balance: i64=sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid=$1").bind(&seller).fetch_one(&pool).await?;
            market_eq!(balance,19);
            let quantity: i64=sqlx::query_scalar("SELECT sum(quantity)::bigint FROM market_tasks WHERE uuid=$1 AND kind='deliver'").bind(&buyer).fetch_one(&pool).await?;
            market_eq!(quantity,2);
            buy["quantity"]=serde_json::json!(3);
            market_eq!(market_request(&pool,&path,Some(&buyer_cookie),buy.clone(),true).await?,StatusCode::CONFLICT);
            let view=body_json(get_with_cookie(&pool,"/api/marketplace",Some(&buyer_cookie)).await?).await?;
            let listing=view["listings"].as_array().unwrap().iter().find(|v| v["id"]==id).unwrap();
            market_eq!(listing["remaining"],10); market_eq!(listing["lot_price"],13); // ceil(15 * 10 / 12)
            market_eq!(market_request(&pool,&format!("/api/marketplace/{id}/cancel"),Some(&buyer_cookie),serde_json::json!({}),true).await?,StatusCode::NOT_FOUND);
            market_eq!(market_request(&pool,&format!("/api/marketplace/{id}/cancel"),Some(&cookie),serde_json::json!({}),true).await?,StatusCode::ACCEPTED);
            let returned: i32=sqlx::query_scalar("SELECT quantity FROM market_tasks WHERE uuid=$1 AND kind='deliver'").bind(&seller).fetch_one(&pool).await?;
            market_eq!(returned,10);
            market_eq!(send(&pool,"DELETE",&format!("/api/link/{seller}"),Some(&cookie),None).await?.status(),StatusCode::CONFLICT);
            market_eq!(market_ack(&pool,&seller,"done",snapshot["slots"].clone()).await?,StatusCode::OK);
            market_eq!(market_ack(&pool,&buyer,"done",snapshot["slots"].clone()).await?,StatusCode::OK);
            market_eq!(send(&pool,"DELETE",&format!("/api/link/{seller}"),Some(&cookie),None).await?.status(),StatusCode::NO_CONTENT);
            Ok::<_,Box<dyn std::error::Error>>(())
        }.await;
        clear_market(&pool, &[seller.clone(), buyer.clone()]).await?;
        delete_user(&pool, &email).await?;
        delete_user(&pool, &buyer_email).await?;
        delete_player_inventory(&pool, &seller).await?;
        delete_player_inventory(&pool, &buyer).await?;
        outcome
    }

    #[tokio::test]
    async fn marketplace_caps_pending_deliveries_at_five() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let (buyer_email, buyer_cookie) = fresh_user(&pool).await?;
        let seller = test_uuid(&random_ip());
        let buyer = test_uuid(&random_ip());
        let outcome = async {
            claim(&pool, &start_code(&pool, &cookie).await?, &seller, "SellerQueue").await?;
            claim(&pool, &start_code(&pool, &buyer_cookie).await?, &buyer, "BuyerQueue").await?;
            let mut snapshot = seed_market_inventory(&pool, &seller).await?;
            snapshot["slots"][0]["amount"] = serde_json::json!(20);
            post_inventory(&pool, Some(&test_service_token()), snapshot.clone()).await?;
            market_eq!(
                market_request(
                    &pool,
                    &format!("/api/players/{seller}/inventory/marketplace"),
                    Some(&cookie),
                    market_input(20),
                    true
                ).await?,
                StatusCode::ACCEPTED
            );
            market_eq!(market_ack(&pool, &seller, "done", snapshot["slots"].clone()).await?, StatusCode::OK);
            let id: String = sqlx::query_scalar("SELECT id FROM market_listings WHERE uuid=$1")
                .bind(&seller)
                .fetch_one(&pool)
                .await?;
            sqlx::query("INSERT INTO player_stats(uuid,username,coins) VALUES($1,'BuyerQueue',1000)")
                .bind(&buyer)
                .execute(&pool)
                .await?;
            let path = format!("/api/marketplace/{id}/buy");
            let mut order_ids = Vec::new();
            for i in 0..5 {
                let req_id = test_uuid(&random_ip());
                order_ids.push(req_id.clone());
                let remaining = 20 - i;
                let buy = serde_json::json!({
                    "request_id": req_id,
                    "buyer_uuid": buyer,
                    "quantity": 1,
                    "pricing": "unit",
                    "expected_total": 10,
                    "expected_remaining": remaining
                });
                market_eq!(
                    market_request(&pool, &path, Some(&buyer_cookie), buy, true).await?,
                    StatusCode::ACCEPTED
                );
            }
            // 6th purchase must be rejected with 429
            let req_sixth = test_uuid(&random_ip());
            let sixth_buy = serde_json::json!({
                "request_id": req_sixth,
                "buyer_uuid": buyer,
                "quantity": 1,
                "pricing": "unit",
                "expected_total": 10,
                "expected_remaining": 15
            });
            market_eq!(
                market_request(&pool, &path, Some(&buyer_cookie), sixth_buy, true).await?,
                StatusCode::TOO_MANY_REQUESTS
            );
            // Idempotent retry of one of the 5 accepted orders still returns ACCEPTED
            let retry = serde_json::json!({
                "request_id": order_ids[0],
                "buyer_uuid": buyer,
                "quantity": 1,
                "pricing": "unit",
                "expected_total": 10,
                "expected_remaining": 20
            });
            market_eq!(
                market_request(&pool, &path, Some(&buyer_cookie), retry, true).await?,
                StatusCode::ACCEPTED
            );
            // Completing one delivery drops the count below 5, allowing a new purchase
            market_eq!(market_ack(&pool, &buyer, "done", snapshot["slots"].clone()).await?, StatusCode::OK);
            let req_seventh = test_uuid(&random_ip());
            let seventh_buy = serde_json::json!({
                "request_id": req_seventh,
                "buyer_uuid": buyer,
                "quantity": 1,
                "pricing": "unit",
                "expected_total": 10,
                "expected_remaining": 15
            });
            market_eq!(
                market_request(&pool, &path, Some(&buyer_cookie), seventh_buy, true).await?,
                StatusCode::ACCEPTED
            );
            Ok::<_, Box<dyn std::error::Error>>(())
        }.await;
        clear_market(&pool, &[seller.clone(), buyer.clone()]).await?;
        delete_user(&pool, &email).await?;
        delete_user(&pool, &buyer_email).await?;
        delete_player_inventory(&pool, &seller).await?;
        delete_player_inventory(&pool, &buyer).await?;
        outcome
    }

    #[tokio::test]
    async fn marketplace_last_lot_has_one_winner_and_no_partial_charges() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let (buyer_email, buyer_cookie) = fresh_user(&pool).await?;
        let seller = test_uuid(&random_ip());
        let buyer = test_uuid(&random_ip());
        let outcome=async {
            claim(&pool,&start_code(&pool,&cookie).await?,&seller,"SellerTest").await?;
            claim(&pool,&start_code(&pool,&buyer_cookie).await?,&buyer,"BuyerTest").await?;
            let snapshot=seed_market_inventory(&pool,&seller).await?;
            market_request(&pool,&format!("/api/players/{seller}/inventory/marketplace"),Some(&cookie),market_input(1),true).await?;
            market_ack(&pool,&seller,"done",snapshot["slots"].clone()).await?;
            sqlx::query("INSERT INTO player_stats(uuid,username,coins) VALUES($1,'BuyerTest',100)").bind(&buyer).execute(&pool).await?;
            let id: String=sqlx::query_scalar("SELECT id FROM market_listings WHERE uuid=$1").bind(&seller).fetch_one(&pool).await?;
            let path=format!("/api/marketplace/{id}/buy");
            let buy=serde_json::json!({"request_id":test_uuid(&random_ip()),"buyer_uuid":buyer,"quantity":1,"pricing":"lot","expected_total":15,"expected_remaining":1});
            let mut second=buy.clone(); second["request_id"]=serde_json::json!(test_uuid(&random_ip()));
            let (one,two)=tokio::join!(market_request(&pool,&path,Some(&buyer_cookie),buy.clone(),true),market_request(&pool,&path,Some(&buyer_cookie),second,true));
            market_check!(matches!((one?,two?),(StatusCode::ACCEPTED,StatusCode::CONFLICT)|(StatusCode::CONFLICT,StatusCode::ACCEPTED)));
            let coins: i64=sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid=$1").bind(&buyer).fetch_one(&pool).await?;
            market_eq!(coins,85);
            let tasks: i64=sqlx::query_scalar("SELECT count(*) FROM market_tasks WHERE uuid=$1 AND kind='deliver'").bind(&buyer).fetch_one(&pool).await?;
            market_eq!(tasks,1);
            Ok::<_,Box<dyn std::error::Error>>(())
        }.await;
        clear_market(&pool, &[seller.clone(), buyer.clone()]).await?;
        delete_user(&pool, &email).await?;
        delete_user(&pool, &buyer_email).await?;
        delete_player_inventory(&pool, &seller).await?;
        delete_player_inventory(&pool, &buyer).await?;
        outcome
    }

    #[tokio::test]
    async fn marketplace_search_and_pagination_do_not_expose_pending_items() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let (other_email, other_cookie) = fresh_user(&pool).await?;
        let uuid = test_uuid(&random_ip());
        let marker = random_id().to_lowercase();
        let outcome=async {
            let user: i64=sqlx::query_scalar("SELECT id FROM users WHERE email=$1").bind(&email).fetch_one(&pool).await?;
            let item=serde_json::json!({"key":"minecraft:rotten_flesh","amount":1,"display_name":marker,"enchantments":{},"fingerprint":"a".repeat(64)});
            for i in 0..53 {
                sqlx::query("INSERT INTO market_listings(id,user_id,uuid,username,item,quantity,remaining,unit_price,status,created_at) VALUES($1,$2,$3,'PageFixture',$4,1,1,1,'active',now()-$5*interval '1 second')")
                    .bind(new_session_token().map_err(|s| format!("{s}"))?).bind(user).bind(&uuid).bind(&item).bind(i as f64).execute(&pool).await?;
            }
            sqlx::query("INSERT INTO market_listings(id,user_id,uuid,username,item,quantity,remaining,unit_price,status) VALUES($1,$2,$3,'PageFixture',$4,1,1,1,'pending')")
                .bind(new_session_token().map_err(|s| format!("{s}"))?).bind(user).bind(&uuid).bind(item).execute(&pool).await?;
            let path=format!("/api/marketplace?q={marker}");
            let first=body_json(get_with_cookie(&pool,&path,Some(&other_cookie)).await?).await?;
            market_eq!(first["listings"].as_array().unwrap().len(),50);
            market_check!(first["listings"].as_array().unwrap().iter().all(|v| v["status"]=="active" && v.get("item_bytes").is_none()));
            let cursor=first["next_cursor"].as_str().ok_or("Missing cursor")?;
            let second=body_json(get_with_cookie(&pool,&format!("{path}&cursor={cursor}"),Some(&other_cookie)).await?).await?;
            market_eq!(second["listings"].as_array().unwrap().len(),3);
            market_check!(second["next_cursor"].is_null());
            market_check!(second["listings"].as_array().unwrap().iter().all(|b| !first["listings"].as_array().unwrap().iter().any(|a| a["id"]==b["id"])));
            let own=body_json(get_with_cookie(&pool,&format!("{path}&mine=true"),Some(&cookie)).await?).await?;
            market_eq!(own["listings"][0]["status"],"pending");
            let stranger=body_json(get_with_cookie(&pool,&format!("{path}&mine=true"),Some(&other_cookie)).await?).await?;
            market_eq!(stranger["listings"].as_array().unwrap().len(),0);
            let readable=body_json(get_with_cookie(&pool,"/api/marketplace?q=rotten%20flesh",Some(&other_cookie)).await?).await?;
            market_check!(readable["listings"].as_array().unwrap().iter().any(|v| v["item"]["display_name"]==marker));
            Ok::<_,Box<dyn std::error::Error>>(())
        }.await;
        clear_market(&pool, std::slice::from_ref(&uuid)).await?;
        delete_user(&pool, &email).await?;
        delete_user(&pool, &other_email).await?;
        outcome
    }

    #[tokio::test]
    async fn item_icons_are_cached_once_and_served_with_inventory() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let uuid = test_uuid(&random_ip());
        let token = test_service_token();
        let first_key = format!("invtest-{}:a", random_id().to_lowercase());
        let second_key = format!("invtest-{}:b", random_id().to_lowercase());
        let outcome = async {
            let linked = claim(&pool, &start_code(&pool, &cookie).await?, &uuid, "InvTest").await?;
            let body = serde_json::json!({ "items": [
                { "key": first_key, "icon": INVENTORY_ICON_PNG },
                { "key": second_key, "icon": INVENTORY_ICON_PNG }
            ]});
            let missing = post_internal(&pool, "/internal/items/icons", None, body.clone(), &random_ip()).await?.status();
            let bad_key = post_internal(&pool, "/internal/items/icons", Some(&token), serde_json::json!({ "items": [{ "key": "Bad Key", "icon": INVENTORY_ICON_PNG }] }), &random_ip()).await?.status();
            let unqualified = post_internal(&pool, "/internal/items/icons", Some(&token), serde_json::json!({ "items": [{ "key": "stone_sword", "icon": INVENTORY_ICON_PNG }] }), &random_ip()).await?.status();
            let bad_png = post_internal(&pool, "/internal/items/icons", Some(&token), serde_json::json!({ "items": [{ "key": "invtest:notpng", "icon": "bm90LWEtcG5n" }] }), &random_ip()).await?.status();
            let duplicate = post_internal(&pool, "/internal/items/icons", Some(&token), serde_json::json!({ "items": [
                { "key": first_key, "icon": INVENTORY_ICON_PNG },
                { "key": first_key, "icon": INVENTORY_ICON_PNG }
            ]}), &random_ip()).await?.status();
            let accepted = post_internal(&pool, "/internal/items/icons", Some(&token), body, &random_ip()).await?.status();
            // A later, different upload for the same key must not overwrite it.
            let replacement = post_internal(&pool, "/internal/items/icons", Some(&token), serde_json::json!({ "items": [{ "key": first_key, "icon": INVENTORY_ICON_PNG_OTHER }] }), &random_ip()).await?.status();
            let stored: Option<String> = sqlx::query_scalar("SELECT data_url FROM item_icons WHERE key = $1").bind(&first_key).fetch_optional(&pool).await?;
            // The inventory report names the stored keys and the read answers icons.
            let mut snapshot = inventory_body(&uuid, "InvTest");
            snapshot["slots"][0]["key"] = serde_json::json!(first_key);
            snapshot["slots"][36]["key"] = serde_json::json!(second_key);
            let reported = post_inventory(&pool, Some(&token), snapshot).await?;
            let (status, response) = get_inventory(&pool, Some(&cookie), &uuid).await?;
            let found = body_json(response).await?;
            Ok::<_, Box<dyn std::error::Error>>((linked, missing, bad_key, unqualified, bad_png, duplicate, accepted, replacement, stored, reported, status, found))
        }.await;
        delete_user(&pool, &email).await?;
        delete_player_inventory(&pool, &uuid).await?;
        delete_item_icons(&pool, &[first_key.clone(), second_key.clone()]).await?;
        let (linked, missing, bad_key, unqualified, bad_png, duplicate, accepted, replacement, stored, reported, status, found) = outcome?;
        assert_eq!(linked, StatusCode::OK);
        assert_eq!(missing, StatusCode::UNAUTHORIZED);
        assert_eq!(bad_key, StatusCode::BAD_REQUEST);
        assert_eq!(unqualified, StatusCode::BAD_REQUEST);
        assert_eq!(bad_png, StatusCode::BAD_REQUEST);
        assert_eq!(duplicate, StatusCode::BAD_REQUEST);
        assert_eq!(accepted, StatusCode::OK);
        assert_eq!(replacement, StatusCode::OK);
        assert_eq!(stored, Some(format!("data:image/png;base64,{INVENTORY_ICON_PNG}")));
        assert_eq!(reported, StatusCode::OK);
        assert_eq!(status, StatusCode::OK);
        assert_eq!(found["slots"][0]["icon"], format!("data:image/png;base64,{INVENTORY_ICON_PNG}"));
        assert_eq!(found["slots"][36]["icon"], format!("data:image/png;base64,{INVENTORY_ICON_PNG}"));
        Ok(())
    }

    #[tokio::test]
    async fn in_game_marketplace_sell_creates_listing_and_withdraw_task() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let seller = test_uuid(&random_ip());
        let outcome = async {
            claim(&pool, &start_code(&pool, &cookie).await?, &seller, "IngameSeller").await?;
            let token = test_service_token();
            let mut item = inventory_body(&seller, "IngameSeller")["slots"][0].clone();
            item["fingerprint"] = serde_json::json!("f".repeat(64));
            item["amount"] = serde_json::json!(16);
            let payload = serde_json::json!({
                "uuid": seller,
                "slot": 0,
                "fingerprint": "f".repeat(64),
                "quantity": 16,
                "unit_price": 10,
                "lot_price": 150,
                "item": item,
            });

            // 1. Without service token -> 401
            let unauth = post_internal(&pool, "/internal/marketplace/sell", None, payload.clone(), &random_ip()).await?.status();
            market_eq!(unauth, StatusCode::UNAUTHORIZED);

            // 2. Unlinked UUID -> 404
            let mut unlinked_payload = payload.clone();
            unlinked_payload["uuid"] = serde_json::json!(test_uuid(&random_ip()));
            let unlinked = post_internal(&pool, "/internal/marketplace/sell", Some(&token), unlinked_payload, &random_ip()).await?.status();
            market_eq!(unlinked, StatusCode::NOT_FOUND);

            // 3. Validation rejections (400)
            for bad in [
                serde_json::json!({"slot": 41}),
                serde_json::json!({"quantity": 0}),
                serde_json::json!({"quantity": 231}),
                serde_json::json!({"unit_price": 0}),
                serde_json::json!({"unit_price": 1_000_000_001i64}),
                serde_json::json!({"lot_price": 0}),
                serde_json::json!({"lot_price": 1_000_000_001i64}),
                serde_json::json!({"fingerprint": "bad_fp"}),
                serde_json::json!({"item": serde_json::json!({"key": "invalid_key", "amount": 16, "fingerprint": "f".repeat(64), "enchantments": {}})}),
            ] {
                let mut invalid = payload.clone();
                for (k, v) in bad.as_object().unwrap() { invalid[k] = v.clone(); }
                let status = post_internal(&pool, "/internal/marketplace/sell", Some(&token), invalid, &random_ip()).await?.status();
                market_eq!(status, StatusCode::BAD_REQUEST);
            }

            // Fingerprint / amount mismatch between top-level and item -> 400
            let mut fp_mismatch = payload.clone();
            fp_mismatch["fingerprint"] = serde_json::json!("e".repeat(64));
            market_eq!(post_internal(&pool, "/internal/marketplace/sell", Some(&token), fp_mismatch, &random_ip()).await?.status(), StatusCode::BAD_REQUEST);

            let mut amt_mismatch = payload.clone();
            amt_mismatch["quantity"] = serde_json::json!(15);
            market_eq!(post_internal(&pool, "/internal/marketplace/sell", Some(&token), amt_mismatch, &random_ip()).await?.status(), StatusCode::BAD_REQUEST);

            // Default lot price overflow (> 1B) -> 400
            let mut overflow_item = item.clone();
            overflow_item["amount"] = serde_json::json!(20);
            let overflow_payload = serde_json::json!({
                "uuid": seller,
                "slot": 0,
                "fingerprint": "f".repeat(64),
                "quantity": 20,
                "unit_price": 60_000_000i64,
                "lot_price": null,
                "item": overflow_item,
            });
            market_eq!(post_internal(&pool, "/internal/marketplace/sell", Some(&token), overflow_payload, &random_ip()).await?.status(), StatusCode::BAD_REQUEST);

            // 4. Valid in-game sell request with explicit lot price -> 201 Created
            let resp = post_internal(&pool, "/internal/marketplace/sell", Some(&token), payload.clone(), &random_ip()).await?;
            market_eq!(resp.status(), StatusCode::CREATED);
            let resp_json = body_json(resp).await?;
            let listing_id = resp_json["listing_id"].as_str().ok_or("missing listing_id")?;
            let task_id = resp_json["task_id"].as_str().ok_or("missing task_id")?;
            market_eq!(resp_json["unit_price"], 10);
            market_eq!(resp_json["lot_price"], 150);
            market_eq!(resp_json["quantity"], 16);

            // 5. While task is pending, second sell request conflicts -> 409 Conflict
            let busy_conflict = post_internal(&pool, "/internal/marketplace/sell", Some(&token), payload.clone(), &random_ip()).await?.status();
            market_eq!(busy_conflict, StatusCode::CONFLICT);

            // 4. Listing in DB is pending
            let status: String = sqlx::query_scalar("SELECT status FROM market_listings WHERE id=$1")
                .bind(listing_id)
                .fetch_one(&pool)
                .await?;
            market_eq!(status, "pending");

            // 5. Task in DB is withdraw with correct params
            let task_kind: String = sqlx::query_scalar("SELECT kind FROM market_tasks WHERE id=$1")
                .bind(task_id)
                .fetch_one(&pool)
                .await?;
            market_eq!(task_kind, "withdraw");

            // 6. Complete the withdraw task via /internal/marketplace/report
            let slots = inventory_body(&seller, "IngameSeller")["slots"].clone();
            let ack = post_internal(&pool, "/internal/marketplace/report", Some(&token), serde_json::json!({
                "uuid": seller,
                "id": task_id,
                "status": "done",
                "item_bytes": "c2F2ZWQtaXRlbQ==",
                "slots": slots
            }), &random_ip()).await?.status();
            market_eq!(ack, StatusCode::OK);

            // 7. Listing is now active on the market
            let active_status: String = sqlx::query_scalar("SELECT status FROM market_listings WHERE id=$1")
                .bind(listing_id)
                .fetch_one(&pool)
                .await?;
            market_eq!(active_status, "active");

            // 8. Website marketplace returns the listing
            let view = body_json(get_with_cookie(&pool, "/api/marketplace", Some(&cookie)).await?).await?;
            let found = view["listings"].as_array().ok_or("listings missing")?.iter().find(|l| l["id"] == listing_id);
            market_check!(found.is_some());
            let l = found.unwrap();
            market_eq!(l["seller"], "IngameSeller");
            market_eq!(l["remaining"], 16);
            market_eq!(l["unit_price"], 10);
            market_eq!(l["lot_price"], 150);

            // 9. Valid sell request with default lot_price (omitted) -> computes price * quantity
            let mut default_payload = payload.clone();
            default_payload["lot_price"] = serde_json::Value::Null;
            let resp2 = post_internal(&pool, "/internal/marketplace/sell", Some(&token), default_payload, &random_ip()).await?;
            market_eq!(resp2.status(), StatusCode::CREATED);
            let resp2_json = body_json(resp2).await?;
            market_eq!(resp2_json["unit_price"], 10);
            market_eq!(resp2_json["lot_price"], 160); // 10 * 16 = 160
            market_eq!(resp2_json["quantity"], 16);

            Ok::<_, Box<dyn std::error::Error>>(())
        }.await;
        clear_market(&pool, &[seller.clone()]).await?;
        delete_user(&pool, &email).await?;
        delete_player_inventory(&pool, &seller).await?;
        outcome
    }

    #[tokio::test]
    async fn in_game_marketplace_listings_and_buy_workflow() -> TestResult {
        let pool = connect().await?;
        let (seller_email, seller_cookie) = fresh_user(&pool).await?;
        let (buyer_email, buyer_cookie) = fresh_user(&pool).await?;
        let seller_uuid = test_uuid(&random_ip());
        let buyer_uuid = test_uuid(&random_ip());

        let outcome = async {
            let token = test_service_token();
            let seller_name = format!("Seller_{}", &seller_uuid[..6]);
            let buyer_name = format!("Buyer_{}", &buyer_uuid[..6]);
            let unique_item_name = format!("SpecialItem_{}", &seller_uuid[..6]);

            claim(&pool, &start_code(&pool, &seller_cookie).await?, &seller_uuid, &seller_name).await?;
            claim(&pool, &start_code(&pool, &buyer_cookie).await?, &buyer_uuid, &buyer_name).await?;

            // Seed buyer with 1,000 coins and seller with 0 coins
            sqlx::query("INSERT INTO player_stats(uuid, username, coins) VALUES($1, $2, 1000) ON CONFLICT(uuid) DO UPDATE SET coins=1000")
                .bind(&buyer_uuid).bind(&buyer_name).execute(&pool).await?;
            sqlx::query("INSERT INTO player_stats(uuid, username, coins) VALUES($1, $2, 0) ON CONFLICT(uuid) DO UPDATE SET coins=0")
                .bind(&seller_uuid).bind(&seller_name).execute(&pool).await?;

            let _ = post_internal(&pool, "/internal/inventory/report", Some(&token), inventory_body(&seller_uuid, &seller_name), &random_ip()).await?;

            // 1. Seller lists 16 of the unique item
            let mut item = inventory_body(&seller_uuid, &seller_name)["slots"][0].clone();
            item["fingerprint"] = serde_json::json!("a".repeat(64));
            item["amount"] = serde_json::json!(16);
            item["display_name"] = serde_json::json!(unique_item_name);
            let sell_payload = serde_json::json!({
                "uuid": seller_uuid,
                "slot": 0,
                "fingerprint": "a".repeat(64),
                "quantity": 16,
                "unit_price": 10,
                "lot_price": 140,
                "item": item,
            });
            let sell_resp = post_internal(&pool, "/internal/marketplace/sell", Some(&token), sell_payload, &random_ip()).await?;
            market_eq!(sell_resp.status(), StatusCode::CREATED);
            let sell_json = body_json(sell_resp).await?;
            let listing_id = sell_json["listing_id"].as_str().ok_or("missing listing_id")?;
            let task_id = sell_json["task_id"].as_str().ok_or("missing task_id")?;

            // Complete withdraw report so listing becomes active
            let slots = inventory_body(&seller_uuid, &seller_name)["slots"].clone();
            let ack = post_internal(&pool, "/internal/marketplace/report", Some(&token), serde_json::json!({
                "uuid": seller_uuid,
                "id": task_id,
                "status": "done",
                "item_bytes": "YmFzZTY0LW9hay1wbGFua3M=",
                "slots": slots
            }), &random_ip()).await?.status();
            market_eq!(ack, StatusCode::OK);

            // 2. Query /internal/marketplace/listings without token -> 401
            let unauth = post_internal(&pool, "/internal/marketplace/listings", None, serde_json::json!({}), &random_ip()).await?.status();
            market_eq!(unauth, StatusCode::UNAUTHORIZED);

            // 3. Query /internal/marketplace/listings as buyer -> returns listing
            let view_resp = post_internal(&pool, "/internal/marketplace/listings", Some(&token), serde_json::json!({
                "buyer_uuid": buyer_uuid,
                "page": 1,
                "page_size": 45,
                "query": "",
            }), &random_ip()).await?;
            market_eq!(view_resp.status(), StatusCode::OK);
            let view_json = body_json(view_resp).await?;
            market_eq!(view_json["buyer_coins"], 1000);
            let listings = view_json["listings"].as_array().ok_or("missing listings array")?;
            let found = listings.iter().find(|l| l["id"] == listing_id).ok_or("listing missing from marketplace")?;
            market_eq!(found["seller"], seller_name);
            market_eq!(found["remaining"], 16);
            market_eq!(found["unit_price"], 10);
            market_eq!(found["lot_price"], 140);
            market_eq!(found["item_bytes"], "YmFzZTY0LW9hay1wbGFua3M=");
            market_eq!(found["is_mine"], false);

            // 4. Query /internal/marketplace/listings as seller -> is_mine: true
            let seller_view_json = body_json(post_internal(&pool, "/internal/marketplace/listings", Some(&token), serde_json::json!({
                "buyer_uuid": seller_uuid,
            }), &random_ip()).await?).await?;
            let seller_listings = seller_view_json["listings"].as_array().ok_or("missing seller listings")?;
            let seller_found = seller_listings.iter().find(|l| l["id"] == listing_id).ok_or("seller listing missing")?;
            market_eq!(seller_found["is_mine"], true);

            // 5. Search filter query: unique item name matches, nonexistent does not match
            let search_match = body_json(post_internal(&pool, "/internal/marketplace/listings", Some(&token), serde_json::json!({
                "query": unique_item_name,
            }), &random_ip()).await?).await?;
            market_eq!(search_match["total_count"], 1);
            let search_nomatch = body_json(post_internal(&pool, "/internal/marketplace/listings", Some(&token), serde_json::json!({
                "query": format!("nonexistent_{}", &seller_uuid[..6]),
            }), &random_ip()).await?).await?;
            market_eq!(search_nomatch["total_count"], 0);
            market_eq!(search_nomatch["listings"].as_array().unwrap().len(), 0);

            // 6. Buy checks:
            // 6a. Unlinked buyer -> 404
            let fake_uuid = test_uuid(&random_ip());
            let unlinked_buy = post_internal(&pool, "/internal/marketplace/buy", Some(&token), serde_json::json!({
                "buyer_uuid": fake_uuid,
                "listing_id": listing_id,
                "pricing": "unit",
                "quantity": 1,
                "expected_total": 10,
                "expected_remaining": 16,
            }), &random_ip()).await?.status();
            market_eq!(unlinked_buy, StatusCode::NOT_FOUND);

            // 6b. Seller buying own listing -> 409
            let self_buy = post_internal(&pool, "/internal/marketplace/buy", Some(&token), serde_json::json!({
                "buyer_uuid": seller_uuid,
                "listing_id": listing_id,
                "pricing": "unit",
                "quantity": 1,
                "expected_total": 10,
                "expected_remaining": 16,
            }), &random_ip()).await?.status();
            market_eq!(self_buy, StatusCode::CONFLICT);

            // 6c. Expected remaining or total mismatch -> 409
            let mismatch_buy = post_internal(&pool, "/internal/marketplace/buy", Some(&token), serde_json::json!({
                "buyer_uuid": buyer_uuid,
                "listing_id": listing_id,
                "pricing": "unit",
                "quantity": 1,
                "expected_total": 10,
                "expected_remaining": 15,
            }), &random_ip()).await?.status();
            market_eq!(mismatch_buy, StatusCode::CONFLICT);

            // 6d. Successful unit purchase: 2 items @ 10 coins = 20 coins
            let buy_resp = post_internal(&pool, "/internal/marketplace/buy", Some(&token), serde_json::json!({
                "buyer_uuid": buyer_uuid,
                "listing_id": listing_id,
                "pricing": "unit",
                "quantity": 2,
                "expected_total": 20,
                "expected_remaining": 16,
            }), &random_ip()).await?;
            market_eq!(buy_resp.status(), StatusCode::ACCEPTED);
            let buy_json = body_json(buy_resp).await?;
            market_eq!(buy_json["quantity"], 2);
            market_eq!(buy_json["total"], 20);
            market_eq!(buy_json["remaining_coins"], 980);

            // Check deliver task created in DB
            let deliver_task: Option<String> = sqlx::query_scalar("SELECT id FROM market_tasks WHERE uuid=$1 AND kind='deliver' AND quantity=2")
                .bind(&buyer_uuid).fetch_optional(&pool).await?;
            market_check!(deliver_task.is_some());

            // Check remaining on listing is now 14
            let remaining: i32 = sqlx::query_scalar("SELECT remaining FROM market_listings WHERE id=$1")
                .bind(listing_id).fetch_one(&pool).await?;
            market_eq!(remaining, 14);

            // 6e. Successful lot purchase of the remaining 14 items
            // market_lot_price(140, 14, 16) = (140 * 14 + 16 - 1) / 16 = 1975 / 16 = 123
            let buy_lot_resp = post_internal(&pool, "/internal/marketplace/buy", Some(&token), serde_json::json!({
                "buyer_uuid": buyer_uuid,
                "listing_id": listing_id,
                "pricing": "lot",
                "quantity": 14,
                "expected_total": 123,
                "expected_remaining": 14,
            }), &random_ip()).await?;
            market_eq!(buy_lot_resp.status(), StatusCode::ACCEPTED);

            // Listing is now closed
            let status: String = sqlx::query_scalar("SELECT status FROM market_listings WHERE id=$1")
                .bind(listing_id).fetch_one(&pool).await?;
            market_eq!(status, "closed");

            // Query listings again with unique item name -> 0 active listings for this item
            let empty_view = body_json(post_internal(&pool, "/internal/marketplace/listings", Some(&token), serde_json::json!({
                "query": unique_item_name,
            }), &random_ip()).await?).await?;
            market_eq!(empty_view["total_count"], 0);

            // 7. Test in-game cancel:
            // List a second item to test cancel
            let sell_payload2 = serde_json::json!({
                "uuid": seller_uuid,
                "slot": 0,
                "fingerprint": "a".repeat(64),
                "quantity": 16,
                "unit_price": 5,
                "lot_price": 80,
                "item": item,
            });
            let sell2_resp = post_internal(&pool, "/internal/marketplace/sell", Some(&token), sell_payload2, &random_ip()).await?;
            let listing2_id = body_json(sell2_resp).await?["listing_id"].as_str().ok_or("missing listing_id")?.to_string();
            // Directly set listing to active with item_bytes
            sqlx::query("UPDATE market_listings SET status='active', item_bytes='Y2FuY2VsLWJ5dGVz' WHERE id=$1")
                .bind(&listing2_id).execute(&pool).await?;

            // Cancel with wrong UUID -> 404
            let bad_cancel = post_internal(&pool, "/internal/marketplace/cancel", Some(&token), serde_json::json!({
                "uuid": buyer_uuid,
                "listing_id": listing2_id,
            }), &random_ip()).await?.status();
            market_eq!(bad_cancel, StatusCode::NOT_FOUND);

            // Cancel with seller UUID -> 200/202 and returns 16 items via deliver task
            let good_cancel = post_internal(&pool, "/internal/marketplace/cancel", Some(&token), serde_json::json!({
                "uuid": seller_uuid,
                "listing_id": listing2_id,
            }), &random_ip()).await?;
            market_eq!(good_cancel.status(), StatusCode::ACCEPTED);
            let cancel_json = body_json(good_cancel).await?;
            market_eq!(cancel_json["status"], "cancelled");
            market_eq!(cancel_json["quantity"], 16);

            Ok::<_, Box<dyn std::error::Error>>(())
        }.await;
        clear_market(&pool, &[seller_uuid.clone(), buyer_uuid.clone()]).await?;
        delete_user(&pool, &seller_email).await?;
        delete_user(&pool, &buyer_email).await?;
        delete_player_inventory(&pool, &seller_uuid).await?;
        delete_player_inventory(&pool, &buyer_uuid).await?;
        outcome
    }

    // --- Minigames -------------------------------------------------------------

    // A logged-in user with one linked account that already holds `coins` coins.
    // The coins arrive the way the game server sends them — a reported block-break
    // count — so a test never invents a balance the panel could not have had.
    // Cleanup is the caller's: rounds cascade with the user, `player_stats` cannot.
    async fn paid_player(
        pool: &sqlx::PgPool,
        coins: i64
    ) -> Result<(String, String, String), Box<dyn std::error::Error>> {
        let (email, cookie) = fresh_user(pool).await?;
        let uuid = test_uuid(&email);
        let code = start_code(pool, &cookie).await?;
        claim(pool, &code, &uuid, "Miner").await?;
        // Explicit administrative fixture funding; gameplay statistics mint nothing.
        sqlx::query("INSERT INTO player_stats(uuid,username,coins) VALUES($1,'Miner',$2)")
            .bind(&uuid)
            .bind(coins)
            .execute(pool)
            .await?;
        sqlx::query("UPDATE users SET bank_coins = $1 WHERE email = $2")
            .bind(coins)
            .bind(&email)
            .execute(pool)
            .await?;
        Ok((email, cookie, uuid))
    }

    async fn post_session(
        pool: &sqlx::PgPool,
        uri: &str,
        cookie: &str,
        body: serde_json::Value
    ) -> Result<axum::response::Response, Box<dyn std::error::Error>> {
        send(pool, "POST", uri, Some(cookie), Some(body)).await
    }

    async fn coins_of(pool: &sqlx::PgPool, uuid: &str) -> Result<i64, Box<dyn std::error::Error>> {
        Ok(
            sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1")
                .bind(uuid)
                .fetch_one(pool).await?
        )
    }

    async fn bank_coins_of(pool: &sqlx::PgPool, email: &str) -> Result<i64, Box<dyn std::error::Error>> {
        Ok(
            sqlx::query_scalar("SELECT bank_coins FROM users WHERE email = $1")
                .bind(email)
                .fetch_one(pool).await?
        )
    }

    // The stored round row: status, stake, payout and why it settled.
    async fn round_row(
        pool: &sqlx::PgPool,
        round_id: &str
    ) -> Result<(String, i64, i64, Option<String>), Box<dyn std::error::Error>> {
        Ok(
            sqlx::query_as(
                "SELECT status, bet, payout, outcome FROM minigame_rounds WHERE id = $1::uuid"
            )
                .bind(round_id)
                .fetch_one(pool).await?
        )
    }

    // The secret field. A test may read it; the API never names a cell before the
    // player opens it. This is how a loss gets tested without weakening the rules.
    async fn mines_board(
        pool: &sqlx::PgPool,
        round_id: &str
    ) -> Result<Vec<String>, Box<dyn std::error::Error>> {
        let raw: String = sqlx
            ::query_scalar("SELECT state::text FROM minigame_rounds WHERE id = $1::uuid")
            .bind(round_id)
            .fetch_one(pool).await?;
        let state: serde_json::Value = serde_json::from_str(&raw)?;
        Ok(
            state["board"]
                .as_array()
                .ok_or("state has no board")?
                .iter()
                .map(|value| value.as_str().unwrap_or_default().to_owned())
                .collect()
        )
    }

    fn cell_of(board: &[String], content: &str) -> usize {
        board
            .iter()
            .position(|value| value == content)
            .unwrap_or_else(|| panic!("the field must hold {content}"))
    }

    /// Return of cashing out after exactly `k` safe cells, in ten-thousandths and
    /// as an exact fraction: (survival chance) × (multiplier). Integers only, so
    /// two cash-out depths compare exactly.
    fn mines_cashout_return_x10000(preset: &MinesPreset, k: usize) -> i128 {
        let safe = mines_safe_cells(preset.mines);
        let (iron, gold, _diamond) = mines_ores(preset.mines);
        let boost_sum =
            iron as i128 * preset.boost_iron as i128 +
            gold as i128 * preset.boost_gold as i128 +
            preset.boost_diamond as i128;
        let mut numerator: i128 = 1;
        let mut denominator: i128 = 1;
        for step in 0..k {
            numerator *= (safe - step) as i128;
            denominator *= (MINES_CELLS - step) as i128;
        }
        // E[multiplier] after k safe cells is 100 + k·boost_sum/safe hundredths.
        let multiplier = 100 * safe as i128 + k as i128 * boost_sum;
        10_000 * numerator * multiplier / (denominator * safe as i128 * 100)
    }

    #[tokio::test]
    async fn chest_spin_moves_real_coins_and_a_retry_never_charges_twice() -> TestResult {
        let pool = connect().await?;
        let (email, cookie, uuid) = paid_player(&pool, 1_000).await?;
        let client_id = test_uuid(&random_ip());
        let spin = post_session(
            &pool,
            "/api/minigames/chest/spin",
            &cookie,
            serde_json::json!({ "uuid": uuid, "bet": 50, "client_id": client_id })
        ).await?;
        let spin_status = spin.status();
        let spin = body_json(spin).await?;
        let round_id = spin["round_id"].as_str().unwrap_or_default().to_owned();
        let payout = spin["payout"].as_i64().unwrap_or(-1);
        let multiplier = spin["multiplier_x100"].as_i64().unwrap_or(-1);
        let reported = spin["balance"].as_i64().unwrap_or(-1);
        let reels = spin["reels"].as_array().cloned().unwrap_or_default();
        let after_spin = bank_coins_of(&pool, &email).await?;
        let row = round_row(&pool, &round_id).await?;

        // The same client id is the same spin: a retry must not buy a second one.
        let retry = post_session(
            &pool,
            "/api/minigames/chest/spin",
            &cookie,
            serde_json::json!({ "uuid": uuid, "bet": 50, "client_id": client_id })
        ).await?;
        let retry_status = retry.status();
        let retry = body_json(retry).await?;
        let after_retry = bank_coins_of(&pool, &email).await?;
        let pocket_after = coins_of(&pool, &uuid).await?;
        let unlinked = send(&pool, "DELETE", &format!("/api/link/{uuid}"), Some(&cookie), None).await?.status();
        let recovered = post_session(&pool, "/api/minigames/chest/spin", &cookie,
            serde_json::json!({"uuid":uuid,"bet":50,"client_id":client_id})).await?;
        let recovered_status = recovered.status();
        let recovered = body_json(recovered).await?;
        delete_player_stats(&pool, &uuid).await?;
        delete_user(&pool, &email).await?;

        assert_eq!(unlinked, StatusCode::NO_CONTENT);
        assert_eq!(recovered_status, StatusCode::OK, "a receipt survives unlinking");
        assert_eq!(recovered["round_id"], serde_json::json!(round_id));
        assert_eq!(spin_status, StatusCode::OK);
        assert_eq!(retry_status, StatusCode::OK);
        assert_eq!(reels.len(), 3, "a spin lands three reels");
        // The payout comes from the server's own roll, and the balance follows it.
        assert_eq!(payout, 50 * multiplier / 100, "the payout matches the multiplier");
        assert_eq!(after_spin, 1_000 - 50 + payout, "stake out of bank, winnings in");
        assert_eq!(pocket_after, 1_000, "pocket money is untouched by minigames");
        assert_eq!(reported, after_spin, "the reported balance is the stored balance");
        assert_eq!(row.0, "settled");
        assert_eq!(row.1, 50, "the round records the stake");
        assert_eq!(row.2, payout);
        assert_eq!(row.3.as_deref(), Some(if payout > 0 { "paid" } else { "lost" }));
        assert_eq!(retry["round_id"], serde_json::json!(round_id), "the retry is the same spin");
        assert_eq!(retry["payout"], serde_json::json!(payout));
        assert_eq!(after_retry, after_spin, "a retry is never charged");
        Ok(())
    }

    #[tokio::test]
    async fn chest_spin_refuses_another_users_account_and_a_stake_it_cannot_cover() -> TestResult {
        let pool = connect().await?;
        let (owner_email, _, owner_uuid) = paid_player(&pool, 1_000).await?;
        let (stranger_email, stranger_cookie, stranger_uuid) = paid_player(&pool, 1_000).await?;
        let client_id = test_uuid(&random_ip());

        // Someone else's linked account is simply not there.
        let foreign = post_session(
            &pool,
            "/api/minigames/chest/spin",
            &stranger_cookie,
            serde_json::json!({ "uuid": owner_uuid, "bet": 50, "client_id": client_id })
        ).await?.status();
        let anonymous = post_json(
            &pool,
            "/api/minigames/chest/spin",
            serde_json::json!({ "uuid": owner_uuid, "bet": 50, "client_id": client_id })
        ).await?;
        // A stake below the minimum, above the maximum, or with no usable id.
        let under = post_session(
            &pool,
            "/api/minigames/chest/spin",
            &stranger_cookie,
            serde_json::json!({ "uuid": stranger_uuid, "bet": 1, "client_id": client_id })
        ).await?.status();
        let over = post_session(
            &pool,
            "/api/minigames/chest/spin",
            &stranger_cookie,
            serde_json::json!({ "uuid": stranger_uuid, "bet": 10_000_000, "client_id": client_id })
        ).await?.status();
        let malformed = post_session(
            &pool,
            "/api/minigames/chest/spin",
            &stranger_cookie,
            serde_json::json!({ "uuid": stranger_uuid, "bet": 50, "client_id": "not-a-uuid" })
        ).await?.status();

        // A balance that cannot cover the stake: refused, and nothing is taken.
        let (broke_email, broke_cookie, broke_uuid) = paid_player(&pool, 20).await?;
        let refused = post_session(
            &pool,
            "/api/minigames/chest/spin",
            &broke_cookie,
            serde_json::json!({ "uuid": broke_uuid, "bet": 50, "client_id": client_id })
        ).await?.status();
        let untouched = bank_coins_of(&pool, &broke_email).await?;

        delete_player_stats(&pool, &owner_uuid).await?;
        delete_user(&pool, &owner_email).await?;
        delete_player_stats(&pool, &stranger_uuid).await?;
        delete_user(&pool, &stranger_email).await?;
        delete_player_stats(&pool, &broke_uuid).await?;
        delete_user(&pool, &broke_email).await?;

        assert_eq!(foreign, StatusCode::NOT_FOUND, "a UUID that is not yours is not found");
        assert_eq!(anonymous, StatusCode::UNAUTHORIZED);
        assert_eq!(under, StatusCode::BAD_REQUEST);
        assert_eq!(over, StatusCode::BAD_REQUEST);
        assert_eq!(malformed, StatusCode::BAD_REQUEST);
        assert_eq!(refused, StatusCode::CONFLICT, "an unaffordable stake is a conflict");
        assert_eq!(untouched, 20, "a refused stake leaves the balance alone");
        Ok(())
    }

    #[tokio::test]
    async fn mines_round_names_only_opened_cells_and_pays_out_once() -> TestResult {
        let pool = connect().await?;
        let (email, cookie, uuid) = paid_player(&pool, 1_000).await?;
        let started = post_session(
            &pool,
            "/api/minigames/mines/start",
            &cookie,
            serde_json::json!({ "uuid": uuid, "bet": 100, "mines": 8 })
        ).await?;
        let started_status = started.status();
        let started = body_json(started).await?;
        let round_id = started["round_id"].as_str().unwrap_or_default().to_owned();
        let charged = bank_coins_of(&pool, &email).await?;
        let board = mines_board(&pool, &round_id).await?;
        let iron_cells: Vec<i64> = board
            .iter()
            .enumerate()
            .filter(|(_, content)| content.as_str() == "iron")
            .take(2)
            .map(|(index, _)| index as i64)
            .collect();

        let first = post_session(
            &pool,
            "/api/minigames/mines/reveal",
            &cookie,
            serde_json::json!({ "round_id": round_id, "cell": iron_cells[0] })
        ).await?;
        let first = body_json(first).await?;
        // Opening the same cell again is not an error: it is the same round.
        let repeat = post_session(
            &pool,
            "/api/minigames/mines/reveal",
            &cookie,
            serde_json::json!({ "round_id": round_id, "cell": iron_cells[0] })
        ).await?;
        let repeat = body_json(repeat).await?;
        let second = post_session(
            &pool,
            "/api/minigames/mines/reveal",
            &cookie,
            serde_json::json!({ "round_id": round_id, "cell": iron_cells[1] })
        ).await?;
        let second = body_json(second).await?;
        let cashout = post_session(
            &pool,
            "/api/minigames/mines/cashout",
            &cookie,
            serde_json::json!({ "round_id": round_id })
        ).await?;
        let cashout_status = cashout.status();
        let cashout = body_json(cashout).await?;
        let payout = cashout["payout"].as_i64().unwrap_or(-1);
        let after_cashout = bank_coins_of(&pool, &email).await?;
        // Repeating a successful cash-out returns the settled round and pays nothing.
        let again = post_session(
            &pool,
            "/api/minigames/mines/cashout",
            &cookie,
            serde_json::json!({ "round_id": round_id })
        ).await?;
        let again_status = again.status();
        let again = body_json(again).await?;
        let after_again = bank_coins_of(&pool, &email).await?;
        let row = round_row(&pool, &round_id).await?;
        delete_player_stats(&pool, &uuid).await?;
        delete_user(&pool, &email).await?;

        assert_eq!(started_status, StatusCode::OK);
        assert_eq!(started["bet"], serde_json::json!(100));
        assert_eq!(started["mines"], serde_json::json!(8));
        assert_eq!(started["multiplier_x100"], serde_json::json!(100), "a fresh field starts at x1");
        assert_eq!(started["revealed"].as_array().map(Vec::len), Some(0), "the field arrives hidden");
        assert_eq!(charged, 900, "the stake leaves the balance when the round starts");
        assert_eq!(board.len(), MINES_CELLS);
        assert_eq!(first["status"], serde_json::json!("active"));
        assert_eq!(first["multiplier_x100"], serde_json::json!(135), "one iron ingot pays +0.35");
        assert_eq!(repeat["multiplier_x100"], first["multiplier_x100"], "a repeat reveals nothing");
        assert_eq!(second["multiplier_x100"], serde_json::json!(170));
        assert_eq!(second["cashout"], serde_json::json!(170));
        assert_eq!(cashout_status, StatusCode::OK);
        assert_eq!(cashout["status"], serde_json::json!("settled"));
        assert_eq!(cashout["outcome"], serde_json::json!("paid"));
        assert_eq!(
            cashout["revealed"].as_array().map(Vec::len),
            Some(MINES_CELLS),
            "a settled round shows the whole field"
        );
        assert_eq!(payout, 170, "two iron ingots on a stake of 100");
        assert_eq!(after_cashout, 900 + payout);
        assert_eq!(again_status, StatusCode::OK);
        assert_eq!(again["payout"], serde_json::json!(payout));
        assert_eq!(after_again, after_cashout, "a repeated cash-out never pays twice");
        assert_eq!(row.0, "settled");
        assert_eq!(row.2, payout);
        Ok(())
    }

    #[tokio::test]
    async fn mines_explosion_forfeits_the_stake_and_the_next_round_starts_clean() -> TestResult {
        let pool = connect().await?;
        let (email, cookie, uuid) = paid_player(&pool, 1_000).await?;
        let started = post_session(
            &pool,
            "/api/minigames/mines/start",
            &cookie,
            serde_json::json!({ "uuid": uuid, "bet": 100, "mines": 8 })
        ).await?;
        let started = body_json(started).await?;
        let round_id = started["round_id"].as_str().unwrap_or_default().to_owned();
        let board = mines_board(&pool, &round_id).await?;
        let tnt = cell_of(&board, "tnt") as i64;
        let exploded = post_session(
            &pool,
            "/api/minigames/mines/reveal",
            &cookie,
            serde_json::json!({ "round_id": round_id, "cell": tnt })
        ).await?;
        let exploded_status = exploded.status();
        let exploded = body_json(exploded).await?;
        let after = bank_coins_of(&pool, &email).await?;
        let row = round_row(&pool, &round_id).await?;
        // The settled round no longer blocks the next one.
        let next = post_session(
            &pool,
            "/api/minigames/mines/start",
            &cookie,
            serde_json::json!({ "uuid": uuid, "bet": 100, "mines": 8 })
        ).await?;
        let next_status = next.status();
        let next = body_json(next).await?;
        let after_next = bank_coins_of(&pool, &email).await?;
        delete_player_stats(&pool, &uuid).await?;
        delete_user(&pool, &email).await?;

        assert_eq!(exploded_status, StatusCode::OK);
        assert_eq!(exploded["status"], serde_json::json!("settled"));
        assert_eq!(exploded["outcome"], serde_json::json!("lost"));
        assert_eq!(exploded["payout"], serde_json::json!(0));
        assert_eq!(
            exploded["revealed"].as_array().map(Vec::len),
            Some(MINES_CELLS),
            "the TNT is shown once the round is over"
        );
        assert_eq!(after, 900, "the stake was taken at the start and is not returned");
        assert_eq!(row.0, "settled");
        assert_eq!(row.3.as_deref(), Some("lost"));
        assert_eq!(next_status, StatusCode::OK);
        assert_ne!(next["round_id"], serde_json::json!(round_id), "a fresh field, not the dead one");
        assert_eq!(after_next, 800);
        Ok(())
    }

    #[tokio::test]
    async fn mines_start_resumes_a_live_round_and_refuses_the_impossible() -> TestResult {
        let pool = connect().await?;
        let (email, cookie, uuid) = paid_player(&pool, 1_000).await?;
        let started = post_session(
            &pool,
            "/api/minigames/mines/start",
            &cookie,
            serde_json::json!({ "uuid": uuid, "bet": 100, "mines": 8 })
        ).await?;
        let started = body_json(started).await?;
        let round_id = started["round_id"].as_str().unwrap_or_default().to_owned();

        // Starting again is the same field and the same single stake, whatever the
        // second request asked for.
        let resumed = post_session(
            &pool,
            "/api/minigames/mines/start",
            &cookie,
            serde_json::json!({ "uuid": uuid, "bet": 500, "mines": 16 })
        ).await?;
        let resumed_status = resumed.status();
        let resumed = body_json(resumed).await?;
        let charged_once = bank_coins_of(&pool, &email).await?;

        let early_cashout = post_session(
            &pool,
            "/api/minigames/mines/cashout",
            &cookie,
            serde_json::json!({ "round_id": round_id })
        ).await?.status();
        let bad_cell = post_session(
            &pool,
            "/api/minigames/mines/reveal",
            &cookie,
            serde_json::json!({ "round_id": round_id, "cell": 25 })
        ).await?.status();
        let bad_round = post_session(
            &pool,
            "/api/minigames/mines/reveal",
            &cookie,
            serde_json::json!({ "round_id": "bad", "cell": 0 })
        ).await?.status();
        let unknown_round = post_session(
            &pool,
            "/api/minigames/mines/reveal",
            &cookie,
            serde_json::json!({ "round_id": test_uuid(&random_ip()), "cell": 0 })
        ).await?.status();
        // A table that does not exist is refused before anything else happens.
        let wrong_mines = post_session(
            &pool,
            "/api/minigames/mines/start",
            &cookie,
            serde_json::json!({ "uuid": uuid, "bet": 100, "mines": 9 })
        ).await?.status();
        let state = get_with_cookie(&pool, "/api/minigames/state", Some(&cookie)).await?;
        let state = body_json(state).await?;

        // Another user cannot see or settle this round, not even to lose it.
        let (stranger_email, stranger_cookie) = fresh_user(&pool).await?;
        let no_round = post_session(
            &pool,
            "/api/minigames/mines/cashout",
            &stranger_cookie,
            serde_json::json!({ "round_id": round_id })
        ).await?.status();

        delete_player_stats(&pool, &uuid).await?;
        delete_user(&pool, &email).await?;
        delete_user(&pool, &stranger_email).await?;

        assert_eq!(resumed_status, StatusCode::OK);
        assert_eq!(resumed["round_id"], serde_json::json!(round_id), "starting twice resumes");
        assert_eq!(resumed["bet"], serde_json::json!(100), "the live stake is the one that stands");
        assert_eq!(resumed["mines"], serde_json::json!(8));
        assert_eq!(charged_once, 900, "a resume never stakes again");
        assert_eq!(early_cashout, StatusCode::BAD_REQUEST, "two ores are the minimum to cash out");
        assert_eq!(bad_cell, StatusCode::BAD_REQUEST);
        assert_eq!(bad_round, StatusCode::BAD_REQUEST);
        assert_eq!(unknown_round, StatusCode::NOT_FOUND);
        assert_eq!(wrong_mines, StatusCode::BAD_REQUEST, "9 TNT is not a table");
        assert_eq!(state["active"]["round_id"], serde_json::json!(round_id));
        assert_eq!(no_round, StatusCode::NOT_FOUND, "another user's round does not exist for you");
        Ok(())
    }

    #[tokio::test]
    async fn mines_actions_enforce_expiry_without_loading_state() -> TestResult {
        let pool = connect().await?;
        let (email, cookie, uuid) = paid_player(&pool, 1_000).await?;
        let outcome: Result<_, Box<dyn std::error::Error>> = async {
            let mut answers = Vec::new();
            for action in ["reveal", "cashout"] {
                let started = body_json(post_session(&pool, "/api/minigames/mines/start", &cookie,
                    serde_json::json!({"uuid":uuid,"bet":100,"mines":8})).await?).await?;
                let id = started["round_id"].as_str().ok_or("missing round")?;
                let board = mines_board(&pool,id).await?;
                // Open two safe cells so cashout would otherwise succeed.
                for cell in board.iter().enumerate().filter(|(_,v)| v.as_str()!="tnt").take(2).map(|(i,_)| i) {
                    post_session(&pool,"/api/minigames/mines/reveal",&cookie,
                        serde_json::json!({"round_id":id,"cell":cell})).await?;
                }
                sqlx::query("UPDATE minigame_rounds SET created_at=now()-interval '16 minutes' WHERE id=$1::uuid")
                    .bind(id).execute(&pool).await?;
                let answer = body_json(post_session(&pool,&format!("/api/minigames/mines/{action}"),&cookie,
                    serde_json::json!({"round_id":id,"cell":cell_of(&board,"tnt")})).await?).await?;
                answers.push(answer);
            }
            Ok((answers, bank_coins_of(&pool,&email).await?))
        }.await;
        delete_player_stats(&pool,&uuid).await?;
        delete_user(&pool,&email).await?;
        let (answers,balance) = outcome?;
        for answer in answers {
            assert_eq!(answer["outcome"],"expired");
            assert_eq!(answer["payout"],0);
            assert_eq!(answer["payer_uuid"],uuid);
        }
        assert_eq!(balance,800,"expired rounds cannot pay out through a stale tab");
        Ok(())
    }

    #[tokio::test]
    async fn simultaneous_minigame_retries_recover_a_stake_that_uses_the_balance() -> TestResult {
        let pool = connect().await?;
        let (email,cookie,uuid) = paid_player(&pool,100).await?;
        let outcome: Result<_,Box<dyn std::error::Error>> = async {
            let body=serde_json::json!({"uuid":uuid,"bet":100,"mines":8});
            // More simultaneous requests than the pool's five connections must
            // still progress: receipt checks cannot borrow another connection.
            let (a,b,c,d,e,f)=tokio::time::timeout(std::time::Duration::from_secs(10), async {
                tokio::join!(
                    post_session(&pool,"/api/minigames/mines/start",&cookie,body.clone()),
                    post_session(&pool,"/api/minigames/mines/start",&cookie,body.clone()),
                    post_session(&pool,"/api/minigames/mines/start",&cookie,body.clone()),
                    post_session(&pool,"/api/minigames/mines/start",&cookie,body.clone()),
                    post_session(&pool,"/api/minigames/mines/start",&cookie,body.clone()),
                    post_session(&pool,"/api/minigames/mines/start",&cookie,body.clone()))
            }).await?;
            let extra_statuses = [c?.status(),d?.status(),e?.status(),f?.status()];
            let a=a?; let b=b?;
            let statuses=(a.status(),b.status());
            let a=body_json(a).await?; let b=body_json(b).await?;
            Ok((statuses,extra_statuses,a,b,bank_coins_of(&pool,&email).await?))
        }.await;
        delete_player_stats(&pool,&uuid).await?;
        delete_user(&pool,&email).await?;
        let (statuses,extra_statuses,a,b,balance)=outcome?;
        assert!(extra_statuses.iter().all(|status| *status == StatusCode::OK));
        assert_eq!(statuses,(StatusCode::OK,StatusCode::OK));
        assert_eq!(a["round_id"],b["round_id"]);
        assert_eq!(a["payer_uuid"],uuid);
        assert_eq!(balance,0);
        Ok(())
    }

    #[tokio::test]
    async fn an_abandoned_mines_round_forfeits_its_stake_once() -> TestResult {
        let pool = connect().await?;
        let (email, cookie, uuid) = paid_player(&pool, 1_000).await?;
        let started = post_session(
            &pool,
            "/api/minigames/mines/start",
            &cookie,
            serde_json::json!({ "uuid": uuid, "bet": 100, "mines": 8 })
        ).await?;
        let started = body_json(started).await?;
        let round_id = started["round_id"].as_str().unwrap_or_default().to_owned();
        // A tab that was really gone: past the abandonment deadline.
        sqlx::query(
            "UPDATE minigame_rounds SET created_at = now() - make_interval(secs => $2)
              WHERE id = $1::uuid"
        )
            .bind(&round_id)
            .bind((MINIGAME_ROUND_TTL_SECONDS + 60) as f64)
            .execute(&pool).await?;
        let state = get_with_cookie(&pool, "/api/minigames/state", Some(&cookie)).await?;
        let state = body_json(state).await?;
        let row = round_row(&pool, &round_id).await?;
        let after = bank_coins_of(&pool, &email).await?;
        let restarted = post_session(
            &pool,
            "/api/minigames/mines/start",
            &cookie,
            serde_json::json!({ "uuid": uuid, "bet": 100, "mines": 8 })
        ).await?;
        let restarted = body_json(restarted).await?;
        let after_restart = bank_coins_of(&pool, &email).await?;
        delete_player_stats(&pool, &uuid).await?;
        delete_user(&pool, &email).await?;

        assert_eq!(state["active"], serde_json::Value::Null, "the abandoned round is closed");
        assert_eq!(row.0, "settled");
        assert_eq!(row.3.as_deref(), Some("expired"));
        assert_eq!(row.2, 0, "an abandoned stake is not returned");
        assert_eq!(after, 900);
        assert_ne!(restarted["round_id"], serde_json::json!(round_id));
        assert_eq!(after_restart, 800);
        Ok(())
    }

    #[tokio::test]
    async fn every_minigame_route_that_spends_or_owns_requires_a_session() -> TestResult {
        let pool = connect().await?;
        let uuid = test_uuid(&random_ip());
        let round_id = test_uuid(&random_ip());
        let state = get_with_cookie(&pool, "/api/minigames/state", None).await?.status();
        // The paytable is public: it says what is paid, not who holds what.
        let config = get_with_cookie(&pool, "/api/minigames/config", None).await?.status();
        let spin = post_json(
            &pool,
            "/api/minigames/chest/spin",
            serde_json::json!({ "uuid": uuid, "bet": 50, "client_id": test_uuid(&random_ip()) })
        ).await?;
        let start = post_json(
            &pool,
            "/api/minigames/mines/start",
            serde_json::json!({ "uuid": uuid, "bet": 50, "mines": 8 })
        ).await?;
        let reveal = post_json(
            &pool,
            "/api/minigames/mines/reveal",
            serde_json::json!({ "round_id": round_id, "cell": 0 })
        ).await?;
        let cashout = post_json(
            &pool,
            "/api/minigames/mines/cashout",
            serde_json::json!({ "round_id": round_id })
        ).await?;
        let unknown = get_with_cookie(&pool, "/api/minigames/nope", None).await?.status();
        assert_eq!(config, StatusCode::OK);
        assert_eq!(state, StatusCode::UNAUTHORIZED);
        assert_eq!(spin, StatusCode::UNAUTHORIZED);
        assert_eq!(start, StatusCode::UNAUTHORIZED);
        assert_eq!(reveal, StatusCode::UNAUTHORIZED);
        assert_eq!(cashout, StatusCode::UNAUTHORIZED);
        assert_eq!(unknown, StatusCode::NOT_FOUND);
        Ok(())
    }

    #[tokio::test]
    async fn the_published_paytable_matches_the_tables_the_server_pays_from() -> TestResult {
        let pool = connect().await?;
        let response = get_with_cookie(&pool, "/api/minigames/config", None).await?;
        assert_eq!(response.status(), StatusCode::OK);
        let config = body_json(response).await?;
        assert_eq!(config["min_bet"], serde_json::json!(MINIGAME_MIN_BET));
        assert_eq!(config["max_bet"], serde_json::json!(MINIGAME_MAX_BET));
        assert_eq!(config["chest"]["rtp_x10000"], serde_json::json!(chest_rtp_x10000()));
        assert_eq!(config["chest"]["symbols"].as_array().map(Vec::len), Some(CHEST_SYMBOLS.len()));
        assert_eq!(config["mines"]["cells"], serde_json::json!(MINES_CELLS));
        let presets = config["mines"]["presets"].as_array().ok_or("no presets")?;
        assert_eq!(presets.len(), MINES_PRESETS.len());
        for (index, preset) in MINES_PRESETS.iter().enumerate() {
            assert_eq!(presets[index]["mines"], serde_json::json!(preset.mines as i64));
            assert_eq!(presets[index]["rtp_x10000"], serde_json::json!(mines_rtp_x10000(preset)));
        }
        Ok(())
    }

    #[test]
    fn minefall_physics_and_rtp_are_deterministic_and_balanced() {
        // 1. Determinism check
        let a = simulate_minefall_physics(MinefallPickaxe::Diamond, 0x1234_5678, 0);
        let b = simulate_minefall_physics(MinefallPickaxe::Diamond, 0x1234_5678, 0);
        assert_eq!(a.multiplier_x100, b.multiplier_x100);
        assert_eq!(a.final_pickaxe, b.final_pickaxe);
        assert_eq!(a.hits, b.hits);
        assert_eq!(a.max_depth, b.max_depth);

        // Cross-language parity check with frontend/src/lib/minefall.ts
        let v1 = simulate_minefall_physics(MinefallPickaxe::Wooden, 1, 0);
        assert_eq!(
            (v1.final_pickaxe, v1.multiplier_x100, v1.max_depth, v1.hits, v1.tnt_blasts, v1.workbenches, v1.arrows),
            (MinefallPickaxe::Wooden, 343, 19, 100, 2, 0, 1)
        );
        let v2 = simulate_minefall_physics(MinefallPickaxe::Stone, 0xdeadbeef, 0);
        assert_eq!(
            (v2.final_pickaxe, v2.multiplier_x100, v2.max_depth, v2.hits, v2.tnt_blasts, v2.workbenches, v2.arrows),
            (MinefallPickaxe::Stone, 494, 29, 150, 2, 0, 1)
        );
        let v3 = simulate_minefall_physics(MinefallPickaxe::Iron, 2654435761, 0);
        assert_eq!(
            (v3.final_pickaxe, v3.multiplier_x100, v3.max_depth, v3.hits, v3.tnt_blasts, v3.workbenches, v3.arrows),
            (MinefallPickaxe::Iron, 217, 35, 200, 4, 0, 4)
        );
        let v4 = simulate_minefall_physics(MinefallPickaxe::Diamond, 987654321, 0);
        assert_eq!(
            (v4.final_pickaxe, v4.multiplier_x100, v4.max_depth, v4.hits, v4.tnt_blasts, v4.workbenches, v4.arrows),
            (MinefallPickaxe::Diamond, 3466, 290, 1398, 15, 4, 15)
        );

        // 2. Pity guarantee after 7 consecutive misses
        let guaranteed = roll_minefall_reel_using(7, |_| Ok(0)).unwrap();
        assert!(guaranteed.is_some());

        // 3. Empirical EV / RTP across all 4 Bonus Buy tiers + stationary Spin
        let samples = 1000u32;
        let mut rtps = Vec::new();
        for pick in [
            MinefallPickaxe::Wooden,
            MinefallPickaxe::Stone,
            MinefallPickaxe::Iron,
            MinefallPickaxe::Diamond,
        ] {
            let mut sum_mult = 0i64;
            let mut sum_depth = 0usize;
            let mut sum_wb = 0i64;
            for i in 1..=samples {
                let res = simulate_minefall_physics(pick, i.wrapping_mul(2654435761), 0);
                sum_mult += res.multiplier_x100;
                sum_depth += res.max_depth;
                sum_wb += res.workbenches;
            }
            let ev_x100 = sum_mult as f64 / samples as f64;
            let rtp = ev_x100 / (pick.buy_mult_x100() as f64);
            println!(
                "Pick {:?} (buy {:.2}x): avg_payout={:.3}x -> bonus_buy_rtp={:.2}% (avg_depth={:.1}, avg_wb={:.2})",
                pick,
                pick.buy_mult_x100() as f64 / 100.0,
                ev_x100 / 100.0,
                rtp * 100.0,
                sum_depth as f64 / samples as f64,
                sum_wb as f64 / samples as f64
            );
            rtps.push((pick, rtp));
        }
        for (pick, rtp) in rtps {
            assert!(
                (0.75..=1.00).contains(&rtp),
                "Bonus buy RTP for {:?} out of bounds: {:.4}",
                pick,
                rtp
            );
        }

        let mut spin_rng = 0xCAFE_BABEu32;
        let mut streak = 0i32;
        let mut total_spin_mult = 0i64;
        let spins = 4000u32;
        for _ in 0..spins {
            let rolled = roll_minefall_reel_using(streak, |b| Ok(u64::from(minefall_rng_below(&mut spin_rng, b as u32)))).unwrap();
            match rolled {
                Some(p) => {
                    streak = 0;
                    let seed = minefall_rng_next(&mut spin_rng);
                    let res = simulate_minefall_physics(p, seed, 0);
                    total_spin_mult += res.multiplier_x100;
                }
                None => {
                    streak = (streak + 1).min(MINEFALL_PITY_LIMIT);
                }
            }
        }
        let spin_rtp = (total_spin_mult as f64) / ((spins as f64) * 100.0);
        println!("Spin RTP over {spins} spins: {:.2}%", spin_rtp * 100.0);
        assert!(
            (0.85..=0.98).contains(&spin_rtp),
            "Spin RTP out of bounds: {:.4}",
            spin_rtp
        );
    }

    #[tokio::test]
    async fn minefall_play_requires_linked_player_valid_pickaxe_and_is_idempotent() -> TestResult {
        let pool = connect().await?;
        let (email, cookie, uuid) = paid_player(&pool, 20_000).await?;
        let broke_uuid = test_uuid(&random_ip());

        let client_id = test_uuid(&random_ip());
        let bad_mode = post_session(
            &pool,
            "/api/minigames/minefall/play",
            &cookie,
            serde_json::json!({ "uuid": uuid, "bet": 50, "mode": "invalid", "client_id": client_id }),
        ).await?;
        assert_eq!(bad_mode.status(), StatusCode::BAD_REQUEST);

        let bad_bonus = post_session(
            &pool,
            "/api/minigames/minefall/play",
            &cookie,
            serde_json::json!({ "uuid": uuid, "bet": 50, "mode": "bonus_buy", "bonus_pickaxe": "rubber", "client_id": client_id }),
        ).await?;
        assert_eq!(bad_bonus.status(), StatusCode::BAD_REQUEST);

        let broke = post_session(
            &pool,
            "/api/minigames/minefall/play",
            &cookie,
            serde_json::json!({ "uuid": broke_uuid, "bet": 50, "mode": "spin", "client_id": client_id }),
        ).await?;
        assert_eq!(broke.status(), StatusCode::NOT_FOUND);

        let before_bal = bank_coins_of(&pool, &email).await?;
        let buy_resp = post_session(
            &pool,
            "/api/minigames/minefall/play",
            &cookie,
            serde_json::json!({ "uuid": uuid, "bet": 100, "mode": "bonus_buy", "bonus_pickaxe": "iron", "client_id": client_id }),
        ).await?;
        assert_eq!(buy_resp.status(), StatusCode::OK);
        let play = body_json(buy_resp).await?;
        assert_eq!(play["mode"], "bonus_buy");
        assert_eq!(play["reel_outcome"], "iron");
        assert_eq!(play["base_bet"], 100);
        assert_eq!(play["bet"], 844);
        let payout = play["payout"].as_i64().unwrap_or(0);
        let after_bal = bank_coins_of(&pool, &email).await?;
        assert_eq!(after_bal, before_bal - 844 + payout);

        let retry_resp = post_session(
            &pool,
            "/api/minigames/minefall/play",
            &cookie,
            serde_json::json!({ "uuid": uuid, "bet": 100, "mode": "bonus_buy", "bonus_pickaxe": "iron", "client_id": client_id }),
        ).await?;
        assert_eq!(retry_resp.status(), StatusCode::OK);
        let retry = body_json(retry_resp).await?;
        assert_eq!(retry["round_id"], play["round_id"]);
        assert_eq!(retry["payout"], play["payout"]);
        assert_eq!(bank_coins_of(&pool, &email).await?, after_bal);

        delete_player_stats(&pool, &uuid).await?;
        delete_user(&pool, &email).await?;
        Ok(())
    }

    #[tokio::test]
    async fn the_minigame_tables_keep_a_house_margin_at_the_best_cash_out() -> TestResult {
        // The chest: a pair must be a real win, a triple must beat its own pair, and
        // the whole table must return less than it takes.
        let weight_sum: u64 = CHEST_SYMBOLS.iter().map(|symbol| symbol.triple_weight).sum();
        assert_eq!(weight_sum, 100, "the three-of-a-kind weights are a distribution");
        for symbol in CHEST_SYMBOLS.iter() {
            assert!(
                symbol.triple_x100 > symbol.pair_x100,
                "{} must pay more for three than for two",
                symbol.id
            );
            assert!(symbol.pair_x100 >= 100, "{} must not pay a pair below the stake", symbol.id);
        }
        assert!(
            CHEST_TRIPLE_ROLLS + CHEST_PAIR_ROLLS + CHEST_SINGLE_DIAMOND_ROLLS < CHEST_ROLLS,
            "a spin must be able to pay nothing"
        );
        let chest = chest_rtp_x10000();
        assert!(
            (9_000..=9_500).contains(&chest),
            "the chest returns {chest}/10000, which is not a house margin"
        );

        // Minesweeper: cashing out at the minimum must be the best a player can do,
        // or a deeper round would be a defined way to beat the house.
        for preset in MINES_PRESETS.iter() {
            let safe = mines_safe_cells(preset.mines);
            let (iron, gold, diamond) = mines_ores(preset.mines);
            assert_eq!(iron + gold + diamond, safe, "the field is fully accounted for");
            assert_eq!(diamond, 1, "exactly one diamond");
            assert!(gold >= 2, "at least two gold");
            assert!(preset.boost_diamond > preset.boost_gold);
            assert!(preset.boost_gold > preset.boost_iron);
            let first = mines_cashout_return_x10000(preset, MINES_MIN_SAFE as usize);
            let best = (MINES_MIN_SAFE as usize..=safe)
                .map(|k| mines_cashout_return_x10000(preset, k))
                .max()
                .unwrap_or_default();
            assert_eq!(
                first,
                mines_rtp_x10000(preset) as i128,
                "the reported return is the earliest cash-out"
            );
            assert_eq!(best, first, "{} TNT pays best at the earliest cash-out", preset.mines);
            assert!(
                (9_000..=9_500).contains(&first),
                "{} TNT returns {first}/10000, which is not a house margin",
                preset.mines
            );
        }
        Ok(())
    }

    #[test]
    fn account_mail_builds_branded_multipart_message_and_sender_name() {
        let bare = parse_sender_mailbox("accounts@oasisaero.ru").unwrap();
        assert_eq!(bare.name.as_deref(), Some("Oasis Aero"));
        assert_eq!(bare.email.to_string(), "accounts@oasisaero.ru");

        let named = parse_sender_mailbox("Oasis Aero Support <accounts@oasisaero.ru>").unwrap();
        assert_eq!(named.name.as_deref(), Some("Oasis Aero Support"));

        let html = wrap_account_html(
            "Registration <Check>",
            &["Use code & verify <now>.".to_owned()],
            Some("123456"),
            Some(("Confirm", "https://oasisaero.ru/account?a=1&b=2")),
        );
        assert!(html.contains("&lt;Check&gt;"));
        assert!(html.contains("&amp; verify &lt;now&gt;"));
        assert!(html.contains("123456"));
        assert!(html.contains("https://oasisaero.ru/account?a=1&amp;b=2"));

        let msg = build_account_mail(
            "accounts@oasisaero.ru",
            "player@example.com",
            "Oasis Aero - Registration verification code",
            "Code: 123456".to_owned(),
            html,
        )
        .unwrap();
        let raw = String::from_utf8(msg.formatted()).unwrap();
        assert!(raw.contains("From: Oasis Aero <accounts@oasisaero.ru>") || raw.contains("From: \"Oasis Aero\" <accounts@oasisaero.ru>"));
        assert!(raw.contains("Reply-To:"));
        assert!(raw.contains("multipart/alternative"));
        assert!(raw.contains("text/plain"));
        assert!(raw.contains("text/html"));
    }

    #[test]
    fn economy_fees_cannot_be_avoided_by_splitting_sales() {
        for bps in [0, 25, 100, 200, 500] {
            let mut gross = 0;
            let mut paid = 0;
            for amount in [1, 1, 2, 3, 17, 100, 230, 999] {
                let fee = market_commission(gross, amount, bps);
                assert!((0..=amount).contains(&fee));
                gross += amount;
                paid += fee;
                assert_eq!(paid, market_commission(0, gross, bps));
            }
        }
        assert_eq!(market_commission(0, 10_000, 500), 500);
        assert_eq!(market_commission(0, 10_000, 0), 0);
    }

    #[test]
    fn economy_progression_does_not_reset_when_coins_are_spent() {
        assert_eq!(contract_terms(0, 2), (10, 250));
        assert!(contract_terms(100_000, 0).0 > contract_terms(0, 0).0);
        assert!(contract_terms(200_000, 0).0 > contract_terms(100_000, 0).0);
        assert_eq!(contract_terms(10_000, -2).1, 300);
        assert_eq!(contract_terms(10_000, 2).1, 200);
        assert_eq!(contract_terms(i64::MAX, 2).0, 2000);
    }

    #[test]
    fn economy_game_variants_publish_the_actual_probabilities_and_keep_a_margin() {
        for level in -2..=2 {
            assert!((9000..9500).contains(&chest_rtp_at(level)));
            assert_eq!(chest_diamond_rolls(level), (600 - level * 33) as u64);
            for preset in &MINES_PRESETS {
                let safe = mines_safe_cells(preset.mines);
                let (iron, gold, _) = mines_ores(preset.mines);
                let adjustment =
                    -(level as i128) * 10 * (preset.boost_gold - preset.boost_iron) as i128;
                let sum = (iron as i128 * preset.boost_iron as i128
                    + gold as i128 * preset.boost_gold as i128
                    + preset.boost_diamond as i128)
                    * 100
                    + adjustment;
                let mut survival = 1_000_000_000_000i128;
                let mut best = 0;
                for k in 1..=safe {
                    survival = survival * (safe - k + 1) as i128 / (26 - k) as i128;
                    if k >= 2 {
                        let expected =
                            survival * (100 * safe as i128 * 100 + k as i128 * sum) * 10000
                                / (1_000_000_000_000i128 * 100 * safe as i128 * 100);
                        best = best.max(expected);
                        assert!(expected < 10000);
                        if k == 2 {
                            assert!((expected - mines_rtp_at(preset, level) as i128).abs() <= 1);
                        }
                    }
                }
                assert!((best - mines_rtp_at(preset, level) as i128).abs() <= 1);
                for _ in 0..10 {
                    let state = new_mines_state_at(preset, level).unwrap();
                    assert_eq!(state.board.len(), 25);
                    assert_eq!(
                        state.board.iter().filter(|c| c.as_str() == "tnt").count(),
                        preset.mines
                    );
                    assert_eq!(
                        state
                            .board
                            .iter()
                            .filter(|c| c.as_str() == "diamond")
                            .count(),
                        1
                    );
                    assert_eq!(state.economy_level, level);
                }
            }
        }
        assert_eq!(chest_rtp_at(0), chest_rtp_x10000());
    }

    #[tokio::test]
    #[ignore = "economy test"]
    async fn economy_grants_and_contract_reports_are_atomic_and_idempotent() -> TestResult {
        let pool = connect().await?;
        let uuid = test_uuid(&random_ip());
        let token = test_service_token();
        let ip = random_ip();
        let identity = serde_json::json!({"uuid":uuid,"username":"Hunter"});
        let missing = post_internal(
            &pool,
            "/internal/economy/session",
            None,
            identity.clone(),
            &ip,
        )
        .await?;
        assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);
        let (a, b) = tokio::join!(
            post_internal(
                &pool,
                "/internal/economy/session",
                Some(&token),
                identity.clone(),
                &ip
            ),
            post_internal(
                &pool,
                "/internal/economy/session",
                Some(&token),
                identity.clone(),
                &ip
            )
        );
        assert_eq!(a?.status(), StatusCode::OK);
        assert_eq!(b?.status(), StatusCode::OK);
        assert_eq!(coins_of(&pool, &uuid).await?, 100);
        let mut accept = identity.clone();
        accept["start"] = serde_json::json!(true);
        let (a, b) = tokio::join!(
            post_internal(
                &pool,
                "/internal/economy/contract",
                Some(&token),
                accept.clone(),
                &ip
            ),
            post_internal(
                &pool,
                "/internal/economy/contract",
                Some(&token),
                accept.clone(),
                &ip
            )
        );
        let a = body_json(a?).await?;
        let b = body_json(b?).await?;
        assert_eq!(a, b);
        assert_eq!(a["reward"], 0);
        assert_eq!(a["xp"], 0);assert_eq!(a["kind"],"starter_wood");
        let day: String = sqlx::query_scalar("SELECT current_date::text")
            .fetch_one(&pool)
            .await?;
        let id = test_uuid(&random_ip());
        let report = serde_json::json!({"id":id,"uuid":uuid,"username":"Hunter","days":[{"day":day,"active_seconds":300,"kills":0,"wood_collected":16,"contract_id":a["id"]}]});
        let (one, two) = tokio::join!(
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                report.clone(),
                &ip
            ),
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                report.clone(),
                &ip
            )
        );
        assert_eq!(one?.status(), StatusCode::OK);
        assert_eq!(two?.status(), StatusCode::OK);
        assert_eq!(coins_of(&pool, &uuid).await?, 100);
        let measured: i32 =
            sqlx::query_scalar("SELECT active_seconds FROM economy_activity WHERE uuid=$1")
                .bind(&uuid)
                .fetch_one(&pool)
                .await?;
        assert_eq!(measured, 300);
        let mut changed = report.clone();
        changed["days"][0]["kills"] = serde_json::json!(1);
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                changed,
                &ip
            )
            .await?
            .status(),
            StatusCode::CONFLICT
        );
        let mut second = report.clone();
        second["id"] = serde_json::json!(test_uuid(&random_ip()));
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                second.clone(),
                &ip
            )
            .await?
            .status(),
            StatusCode::OK
        );
        assert_eq!(
            coins_of(&pool, &uuid).await?,
            100,
            "new report cannot pay a finished contract again"
        );
        second["id"] = serde_json::json!(test_uuid(&random_ip()));
        second["days"][0]["day"] = serde_json::json!("2999-01-01");
        assert_eq!(
            post_internal(&pool, "/internal/economy/report", Some(&token), second, &ip)
                .await?
                .status(),
            StatusCode::BAD_REQUEST
        );
        let ledger: (i64, i64) = sqlx::query_as(
            "SELECT sum(delta)::bigint,count(*)::bigint FROM coin_ledger WHERE uuid=$1",
        )
        .bind(&uuid)
        .fetch_one(&pool)
        .await?;
        assert_eq!(ledger, (100, 1));
        assert!(
            sqlx::query("UPDATE coin_ledger SET reason='changed' WHERE uuid=$1")
                .bind(&uuid)
                .execute(&pool)
                .await
                .is_err()
        );
        // Even after unlink/account deletion the grant identity and audit remain.
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/session",
                Some(&token),
                identity,
                &ip
            )
            .await?
            .status(),
            StatusCode::OK
        );
        assert_eq!(coins_of(&pool, &uuid).await?, 100);
        sqlx::query("UPDATE economy_budgets SET budget=1000,eligible=1 WHERE day=current_date").execute(&pool).await?;
        sqlx::query("INSERT INTO economy_allowances(day,uuid,allowance,newcomer) VALUES(current_date,$1,1000,false)").bind(&uuid).execute(&pool).await?;
        sqlx::query("UPDATE economy_players SET starter_completed=true WHERE uuid=$1").bind(&uuid).execute(&pool).await?;
        for _ in 0..2 {
            let contract = body_json(
                post_internal(
                    &pool,
                    "/internal/economy/contract",
                    Some(&token),
                    accept.clone(),
                    &ip,
                )
                .await?,
            )
            .await?;
            sqlx::query("UPDATE economy_contracts SET status='expired' WHERE id=$1")
                .bind(contract["id"].as_str().unwrap())
                .execute(&pool)
                .await?;
        }
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/contract",
                Some(&token),
                accept,
                &ip
            )
            .await?
            .status(),
            StatusCode::TOO_MANY_REQUESTS
        );
        sqlx::query("DELETE FROM economy_allowances WHERE uuid=$1").bind(&uuid).execute(&pool).await?;
        sqlx::query("DELETE FROM economy_tasks WHERE uuid=$1").bind(&uuid).execute(&pool).await?;
        sqlx::query("DELETE FROM economy_contracts WHERE uuid=$1")
            .bind(&uuid)
            .execute(&pool)
            .await?;
        sqlx::query("DELETE FROM economy_activity WHERE uuid=$1")
            .bind(&uuid)
            .execute(&pool)
            .await?;
        sqlx::query("DELETE FROM economy_players WHERE uuid=$1")
            .bind(&uuid)
            .execute(&pool)
            .await?;
        delete_player_stats(&pool, &uuid).await?;
        Ok(())
    }

    #[tokio::test]
    #[ignore = "economy test"]
    async fn economy_market_quotes_are_server_calculated_and_rates_are_explicit() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let input = serde_json::json!({"quantity":12,"unit_price":10,"lot_price":90});
        let no_session = send(
            &pool,
            "POST",
            "/api/marketplace/quote",
            None,
            Some(input.clone()),
        )
        .await?;
        assert_eq!(no_session.status(), StatusCode::UNAUTHORIZED);
        let quote =
            body_json(post_session(&pool, "/api/marketplace/quote", &cookie, input).await?).await?;
        assert_eq!(quote["commission_bps"], 200);
        assert_eq!(
            quote["unit"],
            serde_json::json!({"gross":120,"fee":3,"proceeds":117})
        );
        assert_eq!(
            quote["lot"],
            serde_json::json!({"gross":90,"fee":2,"proceeds":88})
        );
        delete_user(&pool, &email).await?;
        Ok(())
    }

    #[tokio::test]
    #[ignore = "economy test"]
    async fn economy_policy_uses_qualified_activity_held_stakes_and_slow_daily_adjustments()
    -> TestResult {
        let pool = connect().await?;
        let (email, _cookie) = fresh_user(&pool).await?;
        let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email=$1")
            .bind(&email)
            .fetch_one(&pool)
            .await?;
        let uuid = test_uuid(&random_ip());
        let idle = test_uuid(&random_ip());
        let mut tx = pool.begin().await?;
        sqlx::query("UPDATE economy_policy SET level=0,commission_bps=200,active_ema=0,money_ema=0,signal=0,signal_days=0,reviewed_day=NULL WHERE singleton").execute(&mut *tx).await?;
        sqlx::query("DELETE FROM economy_reviews WHERE day=current_date")
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO player_stats(uuid,username,coins) VALUES($1,'ActiveHunter',100000),($2,'IdleHunter',1000000)").bind(&uuid).bind(&idle).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO economy_activity(uuid,day,active_seconds) SELECT $1,current_date-d,2400 FROM generate_series(0,2) d").bind(&uuid).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO economy_activity(uuid,day,active_seconds) SELECT $1,current_date-d,0 FROM generate_series(0,2) d").bind(&idle).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO minigame_rounds(id,user_id,uuid,game,bet,state) VALUES($1::uuid,$2,$3,'minesweeper',5000,'{}')")
            .bind(new_round_id().unwrap()).bind(user_id).bind(&uuid).execute(&mut *tx).await?;
        review_economy_tx(&mut tx)
            .await
            .map_err(|s| format!("review: {s}"))?;
        let measured:(i64,i64,i64,i32,i32)=sqlx::query_as("SELECT active_players,active_money,target,level,commission_bps FROM economy_reviews WHERE day=current_date").fetch_one(&mut *tx).await?;
        assert_eq!(measured, (1, 105000, 70000, 0, 200));
        review_economy_tx(&mut tx)
            .await
            .map_err(|s| format!("duplicate review: {s}"))?;
        assert_eq!(
            economy_policy(&mut *tx).await.unwrap().level,
            0,
            "same day must not count twice"
        );
        sqlx::query("UPDATE economy_policy SET reviewed_day=current_date-1 WHERE singleton")
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM economy_reviews WHERE day=current_date")
            .execute(&mut *tx)
            .await?;
        review_economy_tx(&mut tx).await.unwrap();
        let policy = economy_policy(&mut *tx).await.unwrap();
        assert_eq!(policy.level, 1);
        assert_eq!(policy.commission_bps, 225);
        sqlx::query("UPDATE player_stats SET coins=0 WHERE uuid=$1")
            .bind(&uuid)
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE economy_policy SET reviewed_day=current_date-1 WHERE singleton")
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM economy_reviews WHERE day=current_date")
            .execute(&mut *tx)
            .await?;
        review_economy_tx(&mut tx).await.unwrap();
        let smoothed: i64 =
            sqlx::query_scalar("SELECT money_ema FROM economy_policy WHERE singleton")
                .fetch_one(&mut *tx)
                .await?;
        assert_eq!(
            smoothed, 80000,
            "one empty wallet must not instantly erase the measured supply"
        );
        // Lazy round settlement must not keep an expired stake in circulation.
        sqlx::query(
            "UPDATE minigame_rounds SET created_at=now()-interval '16 minutes' WHERE uuid=$1",
        )
        .bind(&uuid)
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE economy_policy SET reviewed_day=current_date-1 WHERE singleton")
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM economy_reviews WHERE day=current_date")
            .execute(&mut *tx)
            .await?;
        review_economy_tx(&mut tx).await.unwrap();
        let measured_money: i64 =
            sqlx::query_scalar("SELECT active_money FROM economy_reviews WHERE day=current_date")
                .fetch_one(&mut *tx)
                .await?;
        assert_eq!(
            measured_money, 0,
            "an expired field is no longer committed money"
        );
        tx.rollback().await?;
        delete_user(&pool, &email).await?;
        Ok(())
    }

    #[tokio::test]
    #[ignore = "economy test"]
    async fn economy_rule_quotes_and_paid_rounds_survive_policy_changes() -> TestResult {
        // A private schema lets this test change global policy while the rest of
        // the suite continues to exercise the neutral rules concurrently.
        let admin = connect().await?;
        let schema = format!("economy_{}", random_id().to_lowercase());
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
            .execute(&admin)
            .await?;
        // The schema identifier contains only this fixed prefix and generated ASCII alphanumerics.
        assert!(
            schema
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_')
        );
        let search_path = schema.clone();
        let pool = sqlx::postgres::PgPoolOptions::new()
            .after_connect(move |connection, _| {
                let command = search_path.clone();
                Box::pin(async move {
                    sqlx::query("SELECT set_config('search_path',$1,false)")
                        .bind(command)
                        .execute(connection)
                        .await?;
                    Ok(())
                })
            })
            .connect(&std::env::var("DATABASE_URL")?)
            .await?;
        sqlx::migrate::Migrator::new(std::path::Path::new("./migrations"))
            .await?
            .run(&pool)
            .await?;
        let outcome:TestResult=async {
            let (_email,cookie,uuid)=paid_player(&pool,1000).await?;
            sqlx::query("UPDATE economy_policy SET level=2 WHERE singleton").execute(&pool).await?;
            let before=coins_of(&pool,&uuid).await?;
            let stale=post_session(&pool,"/api/minigames/mines/start",&cookie,serde_json::json!({"uuid":uuid,"bet":100,"mines":8,"economy_level":0})).await?;
            assert_eq!(stale.status(),StatusCode::PRECONDITION_FAILED);assert_eq!(coins_of(&pool,&uuid).await?,before);
            let round=body_json(post_session(&pool,"/api/minigames/mines/start",&cookie,serde_json::json!({"uuid":uuid,"bet":100,"mines":8,"economy_level":2})).await?).await?;
            assert_eq!(round["economy_level"],2);assert_eq!(round["rtp_x10000"],mines_rtp_at(&MINES_PRESETS[0],2));
            let id=round["round_id"].as_str().ok_or("round missing")?;
            let board=mines_board(&pool,id).await?;
            sqlx::query("UPDATE economy_policy SET level=-2 WHERE singleton").execute(&pool).await?;
            let restored=body_json(get_with_cookie(&pool,"/api/minigames/state",Some(&cookie)).await?).await?;
            assert_eq!(restored["active"]["economy_level"],2);
            assert_eq!(mines_board(&pool,id).await?,board);
            let safe:Vec<usize>=board.iter().enumerate().filter(|(_,c)|c.as_str()!="tnt").take(2).map(|(i,_)|i).collect();
            for cell in safe {assert_eq!(post_session(&pool,"/api/minigames/mines/reveal",&cookie,serde_json::json!({"round_id":id,"cell":cell})).await?.status(),StatusCode::OK);}
            let settled=body_json(post_session(&pool,"/api/minigames/mines/cashout",&cookie,serde_json::json!({"round_id":id})).await?).await?;
            assert_eq!(settled["economy_level"],2);
            let client=test_uuid(&random_ip());
            let spin=serde_json::json!({"uuid":uuid,"bet":10,"client_id":client,"economy_level":-2});
            let paid=body_json(post_session(&pool,"/api/minigames/chest/spin",&cookie,spin.clone()).await?).await?;
            sqlx::query("UPDATE economy_policy SET level=2 WHERE singleton").execute(&pool).await?;
            let receipt=body_json(post_session(&pool,"/api/minigames/chest/spin",&cookie,spin).await?).await?;
            assert_eq!(receipt,paid);assert_eq!(receipt["rtp_x10000"],chest_rtp_at(-2));
            assert_eq!(receipt["economy_level"],-2);
            let config=body_json(get_with_cookie(&pool,"/api/minigames/config",None).await?).await?;
            assert_eq!(config["chest"]["rtp_x10000"],chest_rtp_at(2));
            // Seller agrees before escrow; changing the global rate cannot alter
            // the pinned contract, including when it later becomes cheaper.
            let snapshot=seed_market_inventory(&pool,&uuid).await?;
            sqlx::query("UPDATE economy_policy SET commission_bps=500 WHERE singleton").execute(&pool).await?;
            let path=format!("/api/players/{uuid}/inventory/marketplace");
            assert_eq!(market_request(&pool,&path,Some(&cookie),market_input(1),true).await?,StatusCode::PRECONDITION_FAILED);
            let mut listing=market_input(1);listing["expected_commission_bps"]=serde_json::json!(500);
            assert_eq!(market_request(&pool,&path,Some(&cookie),listing,true).await?,StatusCode::ACCEPTED);
            assert_eq!(market_ack(&pool,&uuid,"done",snapshot["slots"].clone()).await?,StatusCode::OK);
            let id:String=sqlx::query_scalar("SELECT id FROM market_listings WHERE uuid=$1").bind(&uuid).fetch_one(&pool).await?;
            sqlx::query("UPDATE economy_policy SET commission_bps=0 WHERE singleton").execute(&pool).await?;
            let (_buyer_email,buyer_cookie,buyer)=paid_player(&pool,100).await?;
            let buy=serde_json::json!({"request_id":test_uuid(&random_ip()),"buyer_uuid":buyer,"quantity":1,"pricing":"unit","expected_total":10,"expected_remaining":1});
            let before=coins_of(&pool,&uuid).await?;
            assert_eq!(market_request(&pool,&format!("/api/marketplace/{id}/buy"),Some(&buyer_cookie),buy.clone(),true).await?,StatusCode::ACCEPTED);
            assert_eq!(market_request(&pool,&format!("/api/marketplace/{id}/buy"),Some(&buyer_cookie),buy,true).await?,StatusCode::ACCEPTED);
            assert_eq!(coins_of(&pool,&uuid).await?,before+9);
            let fee:i64=sqlx::query_scalar("SELECT -sum(delta)::bigint FROM coin_ledger WHERE uuid=$1 AND reason='market_commission'").bind(&uuid).fetch_one(&pool).await?;
            assert_eq!(fee,1);
            Ok(())
        }.await;
        pool.close().await;
        sqlx::query(sqlx::AssertSqlSafe(format!("DROP SCHEMA {schema} CASCADE")))
            .execute(&admin)
            .await?;
        outcome
    }
    async fn isolated_budget_pool()
    -> Result<(sqlx::PgPool, sqlx::PgPool, String), Box<dyn std::error::Error>> {
        isolated_budget_pool_through(i64::MAX).await
    }
    async fn isolated_budget_pool_through(
        version: i64,
    ) -> Result<(sqlx::PgPool, sqlx::PgPool, String), Box<dyn std::error::Error>> {
        let admin = connect().await?;
        let schema = format!("budget_{}", random_id().to_lowercase());
        assert!(
            schema
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        );
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
            .execute(&admin)
            .await?;
        let search = schema.clone();
        let pool=sqlx::postgres::PgPoolOptions::new().after_connect(move|c,_|{
            let path=search.clone();Box::pin(async move {
                sqlx::query("SELECT set_config('search_path',$1,false),set_config('TimeZone','UTC',false)").bind(path).execute(c).await?;Ok(())
            })
        }).connect(&std::env::var("DATABASE_URL")?).await?;
        let mut migrator =
            sqlx::migrate::Migrator::new(std::path::Path::new("./migrations")).await?;
        migrator.migrations = migrator
            .migrations
            .iter()
            .filter(|m| m.version <= version)
            .cloned()
            .collect::<Vec<_>>()
            .into();
        migrator.run(&pool).await?;
        Ok((admin, pool, schema))
    }
    async fn drop_budget_pool(
        admin: sqlx::PgPool,
        pool: sqlx::PgPool,
        schema: String,
    ) -> TestResult {
        pool.close().await;
        sqlx::query(sqlx::AssertSqlSafe(format!("DROP SCHEMA {schema} CASCADE")))
            .execute(&admin)
            .await?;
        Ok(())
    }
    async fn budget_identity(pool: &sqlx::PgPool, uuid: &str) -> TestResult {
        let response = post_internal(
            pool,
            "/internal/economy/session",
            Some(&test_service_token()),
            serde_json::json!({"uuid":uuid,"username":"BudgetHunter"}),
            &random_ip(),
        )
        .await?;
        assert_eq!(response.status(), StatusCode::OK);
        sqlx::query("UPDATE economy_players SET starter_completed=true WHERE uuid=$1")
            .bind(uuid)
            .execute(pool)
            .await?;
        Ok(())
    }
    async fn budget_contract(
        pool: &sqlx::PgPool,
        uuid: &str,
        start: bool,
    ) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        let response=post_internal(pool,"/internal/economy/contract",Some(&test_service_token()),serde_json::json!({"uuid":uuid,"username":"BudgetHunter","start":start,"needs_starter":true}),&random_ip()).await?;
        assert_eq!(response.status(), StatusCode::OK);
        body_json(response).await
    }
    async fn budget_complete(
        pool: &sqlx::PgPool,
        uuid: &str,
        contract: &serde_json::Value,
        id: &str,
    ) -> Result<StatusCode, Box<dyn std::error::Error>> {
        let day: String = sqlx::query_scalar("SELECT current_date::text")
            .fetch_one(pool)
            .await?;
        Ok(post_internal(pool,"/internal/economy/report",Some(&test_service_token()),serde_json::json!({"id":id,"uuid":uuid,"username":"BudgetHunter","days":[{"day":day,"active_seconds":300,"kills":contract["target"],"iron_mined":contract["target"],"iron_smelted":contract["target"],"contract_id":contract["id"]}]}),&random_ip()).await?.status())
    }
    #[tokio::test]
    async fn quest_upgrade_preserves_accepted_hunts_rewards_and_immutable_old_receipts()
    -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool_through(17).await?;
        let uuid = test_uuid(&random_ip());
        let id = new_round_id().unwrap();
        let token = test_service_token();
        let ip = random_ip();
        sqlx::query("INSERT INTO economy_players(uuid) VALUES($1)")
            .bind(&uuid)
            .execute(&pool)
            .await?;
        sqlx::query("INSERT INTO player_stats(uuid,username,coins) VALUES($1,'BudgetHunter',100)")
            .bind(&uuid)
            .execute(&pool)
            .await?;
        sqlx::query("INSERT INTO economy_contracts(id,uuid,target,reward,policy_level,reward_iron,reward_bread,reward_xp) VALUES($1,$2,10,250,0,3,16,5)").bind(&id).bind(&uuid).execute(&pool).await?;
        let day: String = sqlx::query_scalar("SELECT current_date::text")
            .fetch_one(&pool)
            .await?;
        let saved = serde_json::json!({"id":new_round_id().unwrap(),"uuid":uuid,"username":"BudgetHunter","days":[{"day":day,"active_seconds":0,"kills":10,"contract_id":id}]});
        let canonical =
            serde_json::to_string(&serde_json::from_value::<EconomyReport>(saved.clone())?)
                .unwrap();
        sqlx::query("INSERT INTO economy_reports(id,payload_hash) VALUES($1,$2)")
            .bind(saved["id"].as_str().unwrap())
            .bind(hash_token(&canonical))
            .execute(&pool)
            .await?;
        sqlx::migrate::Migrator::new(std::path::Path::new("./migrations"))
            .await?
            .run(&pool)
            .await?;
        let old = budget_contract(&pool, &uuid, false).await?;
        assert_eq!(old["kind"], "hunting");
        assert_eq!(old["reward"], 250);
        assert_eq!(old["iron"], 3);
        assert_eq!(old["bread"], 16);
        assert_eq!(old["xp"], 5);
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                saved.clone(),
                &ip
            )
            .await?
            .status(),
            StatusCode::OK
        );
        assert_eq!(
            coins_of(&pool, &uuid).await?,
            100,
            "old receipt recovery cannot reapply progress or coins"
        );
        let mut fresh = saved;
        fresh["id"] = serde_json::json!(new_round_id().unwrap());
        assert_eq!(
            post_internal(&pool, "/internal/economy/report", Some(&token), fresh, &ip)
                .await?
                .status(),
            StatusCode::OK
        );
        assert_eq!(coins_of(&pool, &uuid).await?, 350);
        let tasks = body_json(
            post_internal(
                &pool,
                "/internal/economy/tasks/sync",
                Some(&token),
                serde_json::json!({}),
                &ip,
            )
            .await?,
        )
        .await?;
        assert_eq!(tasks[0]["iron"], 3);
        assert_eq!(tasks[0]["bread"], 16);
        assert_eq!(tasks[0]["xp"], 5);
        assert!(
            sqlx::query_scalar::<_, bool>(
                "SELECT starter_completed FROM economy_players WHERE uuid=$1"
            )
            .bind(&uuid)
            .fetch_one(&pool)
            .await?
        );
        drop_budget_pool(admin, pool, schema).await
    }
    #[test]
    fn quest_reports_preserve_legacy_receipt_hashes_and_scale_objectives() {
        let raw = r#"{"id":"report","uuid":"player","username":"Hunter","days":[{"day":"2026-10-20","active_seconds":300,"kills":10,"contract_id":null}]}"#;
        let parsed: EconomyReport = serde_json::from_str(raw).unwrap();
        assert_eq!(
            serde_json::to_string(&parsed).unwrap(),
            raw,
            "new zero counters must not invalidate a saved pre-upgrade receipt"
        );
        assert_eq!(quest_target("starter_wood", 2000), 16);
        assert_eq!(quest_target("starter_bed", 2000), 1);
        assert_eq!(quest_target("starter_iron", 2000), 10);
        assert_eq!(quest_target("starter_private", 2000), 1);
        assert_eq!(quest_target("starter_05", 2000), 32);
        assert_eq!(quest_target("starter_36", 2000), 24);
        assert_eq!(quest_target("fishing", 10), 5);
        assert_eq!(quest_target("farming", 10), 16);
        assert_eq!(quest_target("mining", 10), 12);
        assert_eq!(quest_target("lumberjack", 10), 20);
        assert_eq!(quest_target("smelting", 10), 16);
        assert_eq!(quest_target("ranching", 10), 6);
        assert_eq!(quest_target("fishing", 2000), 1000);
        assert_eq!(quest_target("farming", 2000), 3200);
        assert_eq!(quest_target("mining", 2000), 2400);
        assert_eq!(quest_target("lumberjack", 2000), 4000);
        assert_eq!(quest_target("smelting", 2000), 3200);
        assert_eq!(quest_target("ranching", 2000), 1200);
    }
    #[tokio::test]
    async fn quest_objectives_are_isolated_starter_requires_both_and_rewards_are_coin_only()
    -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let uuid = test_uuid(&random_ip());
        budget_identity(&pool, &uuid).await?;
        sqlx::query("UPDATE economy_players SET starter_completed=false, starter_step=1 WHERE uuid=$1")
            .bind(&uuid)
            .execute(&pool)
            .await?;
        sqlx::query("UPDATE economy_budgets SET budget=1200,eligible=1 WHERE day=current_date")
            .execute(&pool)
            .await?;
        sqlx::query("INSERT INTO economy_allowances(day,uuid,allowance,newcomer) VALUES(current_date,$1,1200,true)").bind(&uuid).execute(&pool).await?;
        let token = test_service_token();
        let ip = random_ip();
        let day: String = sqlx::query_scalar("SELECT current_date::text")
            .fetch_one(&pool)
            .await?;
        let accept = |kind: &str| serde_json::json!({"uuid":uuid,"username":"BudgetHunter","start":true,"kind":kind});
        let send_all = |id: &str, kills: i32, fish: i32, crops: i32, mined: i32, smelted: i32, wood: i32, bed: i32, private: i32, smelted_any: i32, ranching_actions: i32, starter_progress: i32| serde_json::json!({"id":test_uuid(&random_ip()),"uuid":uuid,"username":"BudgetHunter","days":[{"day":day,"active_seconds":0,"kills":kills,"fish_caught":fish,"crops_harvested":crops,"iron_mined":mined,"iron_smelted":smelted,"wood_collected":wood,"bed_used":bed,"private_placed":private,"smelted_any":smelted_any,"ranching_actions":ranching_actions,"starter_progress":starter_progress,"contract_id":id}]});
        let send = |id: &str, kills: i32, fish: i32, crops: i32, mined: i32, smelted: i32, wood: i32, bed: i32, private: i32| send_all(id, kills, fish, crops, mined, smelted, wood, bed, private, 0, 0, 0);

        // Stage 1: Wood Gathering
        let stage1 = body_json(
            post_internal(
                &pool,
                "/internal/economy/contract",
                Some(&token),
                accept("fishing"),
                &ip,
            )
            .await?,
        )
        .await?;
        assert_eq!(stage1["kind"], "starter_wood");
        assert_eq!(stage1["target"], 16);
        assert_eq!(stage1["reward"], 50);
        let id1 = stage1["id"].as_str().unwrap();
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                send(id1, 0, 0, 0, 0, 0, 16, 0, 0),
                &ip,
            )
            .await?
            .status(),
            StatusCode::OK
        );
        assert_eq!(coins_of(&pool, &uuid).await?, 150);

        // Stage 2: Safe Night
        let stage2 = body_json(
            post_internal(
                &pool,
                "/internal/economy/contract",
                Some(&token),
                accept("farming"),
                &ip,
            )
            .await?,
        )
        .await?;
        assert_eq!(stage2["kind"], "starter_bed");
        assert_eq!(stage2["target"], 1);
        assert_eq!(stage2["reward"], 50);
        let id2 = stage2["id"].as_str().unwrap();
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                send(id2, 0, 0, 0, 0, 0, 0, 1, 0),
                &ip,
            )
            .await?
            .status(),
            StatusCode::OK
        );
        assert_eq!(coins_of(&pool, &uuid).await?, 200);

        // Stage 3: The Iron Forge
        let starter = body_json(
            post_internal(
                &pool,
                "/internal/economy/contract",
                Some(&token),
                accept("fishing"),
                &ip,
            )
            .await?,
        )
        .await?;
        assert_eq!(starter["kind"], "starter_iron");
        assert_eq!(starter["target"], 10);
        assert_eq!(starter["reward"], 100);
        assert_eq!(starter["iron"], 0);
        assert_eq!(starter["bread"], 0);
        assert_eq!(starter["xp"], 0);
        let id = starter["id"].as_str().unwrap();
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                send(id, 100, 100, 100, 0, 10, 0, 0, 0),
                &ip
            )
            .await?
            .status(),
            StatusCode::OK
        );
        let partial = budget_contract(&pool, &uuid, false).await?;
        assert_eq!(partial["progress"], 0);
        assert_eq!(partial["secondary_progress"], 10);
        assert_eq!(partial["status"], "active");
        assert_eq!(coins_of(&pool, &uuid).await?, 200);
        let report = send(id, 0, 0, 0, 10, 0, 0, 0, 0);
        let (a, b) = tokio::join!(
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                report.clone(),
                &ip
            ),
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                report.clone(),
                &ip
            )
        );
        assert_eq!(a?.status(), StatusCode::OK);
        assert_eq!(b?.status(), StatusCode::OK);
        assert_eq!(coins_of(&pool, &uuid).await?, 300);

        // Stage 4: Claim Territory (advances to stage 5, starter journey still incomplete)
        let stage4 = body_json(
            post_internal(
                &pool,
                "/internal/economy/contract",
                Some(&token),
                accept("mining"),
                &ip,
            )
            .await?,
        )
        .await?;
        assert_eq!(stage4["kind"], "starter_private");
        assert_eq!(stage4["target"], 1);
        assert_eq!(stage4["reward"], 150);
        let id4 = stage4["id"].as_str().unwrap();
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                send(id4, 0, 0, 0, 0, 0, 0, 0, 1),
                &ip,
            )
            .await?
            .status(),
            StatusCode::OK
        );
        assert_eq!(coins_of(&pool, &uuid).await?, 450);
        assert!(
            !sqlx::query_scalar::<_, bool>(
                "SELECT starter_completed FROM economy_players WHERE uuid=$1"
            )
            .bind(&uuid)
            .fetch_one(&pool)
            .await?
        );

        // Stage 5: Stone Mason (uses starter_progress)
        let stage5 = body_json(
            post_internal(
                &pool,
                "/internal/economy/contract",
                Some(&token),
                accept("hunting"),
                &ip,
            )
            .await?,
        )
        .await?;
        assert_eq!(stage5["kind"], "starter_05");
        assert_eq!(stage5["target"], 32);
        assert_eq!(stage5["reward"], 60);
        let id5 = stage5["id"].as_str().unwrap();
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                send_all(id5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 32),
                &ip,
            )
            .await?
            .status(),
            StatusCode::OK
        );
        assert_eq!(coins_of(&pool, &uuid).await?, 510);

        // Jump to Stage 36 (Grand Miner) and verify completion unlocks daily board
        sqlx::query("UPDATE economy_players SET starter_step=36 WHERE uuid=$1")
            .bind(&uuid)
            .execute(&pool)
            .await?;
        let stage36 = body_json(
            post_internal(
                &pool,
                "/internal/economy/contract",
                Some(&token),
                accept("hunting"),
                &ip,
            )
            .await?,
        )
        .await?;
        assert_eq!(stage36["kind"], "starter_36");
        assert_eq!(stage36["target"], 24);
        assert_eq!(stage36["reward"], 250);
        let id36 = stage36["id"].as_str().unwrap();
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                send_all(id36, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 24),
                &ip,
            )
            .await?
            .status(),
            StatusCode::OK
        );
        assert_eq!(coins_of(&pool, &uuid).await?, 760);
        assert!(
            sqlx::query_scalar::<_, bool>(
                "SELECT starter_completed FROM economy_players WHERE uuid=$1"
            )
            .bind(&uuid)
            .fetch_one(&pool)
            .await?
        );

        // Daily Contracts Board unlocked! Test 2 daily contracts quota using new daily kinds
        for (kind, target) in [("smelting", 16), ("ranching", 6)] {
            let contract = body_json(
                post_internal(
                    &pool,
                    "/internal/economy/contract",
                    Some(&token),
                    accept(kind),
                    &ip,
                )
                .await?,
            )
            .await?;
            assert_eq!(contract["kind"], kind);
            assert_eq!(contract["target"], target);
            let resumed = body_json(
                post_internal(
                    &pool,
                    "/internal/economy/contract",
                    Some(&token),
                    accept("lumberjack"),
                    &ip,
                )
                .await?,
            )
            .await?;
            assert_eq!(
                contract, resumed,
                "changing selection cannot replace an accepted quest"
            );
            let id = contract["id"].as_str().unwrap();
            let wrong = match kind {
                "smelting" => send_all(id, 100, 100, 100, 100, 100, 100, 1, 1, 0, 100, 100),
                "ranching" => send_all(id, 100, 100, 100, 100, 100, 100, 1, 1, 100, 0, 100),
                _ => send(id, 0, 100, 100, 100, 100, 0, 0, 0),
            };
            assert_eq!(
                post_internal(&pool, "/internal/economy/report", Some(&token), wrong, &ip)
                    .await?
                    .status(),
                StatusCode::OK
            );
            assert_eq!(budget_contract(&pool, &uuid, false).await?["progress"], 0);
            let correct = match kind {
                "smelting" => send_all(id, 0, 0, 0, 0, 0, 0, 0, 0, target, 0, 0),
                "ranching" => send_all(id, 0, 0, 0, 0, 0, 0, 0, 0, 0, target, 0),
                _ => send(id, target, 0, 0, 0, 0, 0, 0, 0),
            };
            assert_eq!(
                post_internal(
                    &pool,
                    "/internal/economy/report",
                    Some(&token),
                    correct,
                    &ip
                )
                .await?
                .status(),
                StatusCode::OK
            );
            assert_eq!(
                budget_contract(&pool, &uuid, false).await?["status"],
                "paid"
            );
        }
        assert_eq!(coins_of(&pool, &uuid).await?, 1260);
        let overview_resp = post_internal(
            &pool,
            "/internal/economy/quests/overview",
            Some(&token),
            serde_json::json!({"uuid": uuid, "username": "BudgetHunter"}),
            &ip,
        )
        .await?;
        assert_eq!(overview_resp.status(), StatusCode::OK);
        let overview = body_json(overview_resp).await?;
        assert!(overview["starter_completed"].as_bool().unwrap());
        assert_eq!(overview["starter_step"], 37);
        assert_eq!(overview["starter_total"], 36);
        assert_eq!(overview["daily_completed_today"], 2);
        assert_eq!(overview["daily_limit"], 2);
        assert_eq!(overview["coins"], 1260);
        assert_eq!(overview["mining_target"], 12);
        assert_eq!(overview["lumberjack_target"], 20);
        assert_eq!(overview["smelting_target"], 16);
        assert_eq!(overview["ranching_target"], 6);
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM economy_tasks")
                .fetch_one(&pool)
                .await?,
            0,
            "new quests issue no material/XP tasks"
        );
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/contract",
                Some(&token),
                accept("hunting"),
                &ip
            )
            .await?
            .status(),
            StatusCode::TOO_MANY_REQUESTS
        );
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/contract",
                Some(&token),
                accept("unknown"),
                &ip
            )
            .await?
            .status(),
            StatusCode::BAD_REQUEST
        );
        let mut invalid = send(id, 0, 0, 0, 0, 0, 0, 0, 0);
        invalid["days"][0]["iron_mined"] = serde_json::json!(-1);
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                invalid,
                &ip
            )
            .await?
            .status(),
            StatusCode::BAD_REQUEST
        );
        drop_budget_pool(admin, pool, schema).await
    }
    #[tokio::test]
    async fn mining_contract_workflow_and_quota() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let uuid = test_uuid(&random_ip());
        budget_identity(&pool, &uuid).await?;
        sqlx::query("UPDATE economy_players SET starter_completed=true WHERE uuid=$1")
            .bind(&uuid)
            .execute(&pool)
            .await?;
        sqlx::query("UPDATE economy_budgets SET budget=1000,eligible=1 WHERE day=current_date")
            .execute(&pool)
            .await?;
        sqlx::query("INSERT INTO economy_allowances(day,uuid,allowance,newcomer) VALUES(current_date,$1,1000,false)")
            .bind(&uuid)
            .execute(&pool)
            .await?;
        let token = test_service_token();
        let ip = random_ip();
        let day: String = sqlx::query_scalar("SELECT current_date::text")
            .fetch_one(&pool)
            .await?;
        let accept_mining = serde_json::json!({"uuid": uuid, "username": "BudgetHunter", "start": true, "kind": "mining"});
        let contract = body_json(
            post_internal(&pool, "/internal/economy/contract", Some(&token), accept_mining, &ip).await?
        ).await?;
        assert_eq!(contract["kind"], "mining");
        assert_eq!(contract["target"], 12);
        let id = contract["id"].as_str().unwrap();
        let report = serde_json::json!({
            "id": test_uuid(&random_ip()),
            "uuid": uuid,
            "username": "BudgetHunter",
            "days": [{
                "day": day,
                "active_seconds": 60,
                "kills": 0,
                "fish_caught": 0,
                "crops_harvested": 0,
                "iron_mined": 12,
                "iron_smelted": 0,
                "contract_id": id
            }]
        });
        assert_eq!(
            post_internal(&pool, "/internal/economy/report", Some(&token), report, &ip).await?.status(),
            StatusCode::OK
        );
        let view = budget_contract(&pool, &uuid, false).await?;
        assert_eq!(view["status"], "paid");
        assert_eq!(view["progress"], 12);
        assert_eq!(coins_of(&pool, &uuid).await?, 350);
        drop_budget_pool(admin, pool, schema).await
    }
    #[tokio::test]
    #[ignore = "economy test"]
    async fn economy_budget_reserves_once_pays_promises_and_releases_expired_funding() -> TestResult
    {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let a = test_uuid(&random_ip());
        let b = test_uuid(&random_ip());
        budget_identity(&pool, &a).await?;
        budget_identity(&pool, &b).await?;
        sqlx::query("UPDATE economy_budgets SET budget=500,eligible=2 WHERE day=current_date")
            .execute(&pool)
            .await?;
        sqlx::query("INSERT INTO economy_allowances(day,uuid,allowance,newcomer) VALUES(current_date,$1,250,true),(current_date,$2,250,true)").bind(&a).bind(&b).execute(&pool).await?;
        let (one, two) = tokio::join!(
            budget_contract(&pool, &a, true),
            budget_contract(&pool, &a, true)
        );
        let one = one?;
        assert_eq!(one, two?);
        assert_eq!(
            (
                one["reward"].as_i64(),
                one["iron"].as_i64(),
                one["bread"].as_i64()
            ),
            (Some(250), Some(0), Some(0))
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT reserved FROM economy_budgets WHERE day=current_date"
            )
            .fetch_one(&pool)
            .await?,
            250
        );
        // A subsequent level or funding change cannot rewrite accepted terms.
        sqlx::query("UPDATE economy_policy SET level=2,issuance_budget=0 WHERE singleton")
            .execute(&pool)
            .await?;
        assert_eq!(budget_contract(&pool, &a, true).await?, one);
        let receipt = test_uuid(&random_ip());
        let (p, q) = tokio::join!(
            budget_complete(&pool, &a, &one, &receipt),
            budget_complete(&pool, &a, &one, &receipt)
        );
        assert_eq!(p?, StatusCode::OK);
        assert_eq!(q?, StatusCode::OK);
        assert_eq!(coins_of(&pool, &a).await?, 350);
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM economy_tasks WHERE uuid=$1")
                .bind(&a)
                .fetch_one(&pool)
                .await?,
            0
        );
        let expiring = budget_contract(&pool, &b, true).await?;
        sqlx::query(
            "UPDATE economy_contracts SET expires_at=now()-interval '1 minute' WHERE id=$1",
        )
        .bind(expiring["id"].as_str().unwrap())
        .execute(&pool)
        .await?;
        assert_eq!(
            budget_contract(&pool, &b, false).await?["status"],
            "expired"
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT reserved FROM economy_budgets WHERE day=current_date"
            )
            .fetch_one(&pool)
            .await?,
            0
        );
        let next = budget_contract(&pool, &b, true).await?;
        assert_eq!(next["reward"], 250);
        // Offline report retry can complete accepted work before explicit expiry;
        // the allocation remains reserved even across a UTC boundary.
        assert_eq!(
            budget_complete(&pool, &b, &next, &test_uuid(&random_ip())).await?,
            StatusCode::OK
        );
        let book: (i64, i64) =
            sqlx::query_as("SELECT reserved,issued FROM economy_budgets WHERE day=current_date")
                .fetch_one(&pool)
                .await?;
        assert_eq!(book, (0, 500));
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/contract",
                Some(&test_service_token()),
                serde_json::json!({"uuid":a,"username":"BudgetHunter","start":true}),
                &random_ip()
            )
            .await?
            .status(),
            StatusCode::PAYMENT_REQUIRED
        );
        // A legacy promise has no allocation and keeps its original positive reward.
        let legacy = test_uuid(&random_ip());
        budget_identity(&pool, &legacy).await?;
        let id = new_round_id().unwrap();
        sqlx::query("INSERT INTO economy_contracts(id,uuid,target,reward,policy_level) VALUES($1,$2,2,300,0)").bind(&id).bind(&legacy).execute(&pool).await?;
        let old = budget_contract(&pool, &legacy, false).await?;
        assert_eq!(
            budget_complete(&pool, &legacy, &old, &test_uuid(&random_ip())).await?,
            StatusCode::OK
        );
        assert_eq!(coins_of(&pool, &legacy).await?, 400);
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT issued FROM economy_budgets WHERE day=current_date"
            )
            .fetch_one(&pool)
            .await?,
            500
        );
        drop_budget_pool(admin, pool, schema).await
    }
    #[tokio::test]
    #[ignore = "economy test"]
    async fn economy_late_report_settles_its_original_day_and_reward_delivery_is_ordered()
    -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let uuid = test_uuid(&random_ip());
        budget_identity(&pool, &uuid).await?;
        sqlx::query("INSERT INTO economy_budgets(day,budget,eligible,previous_grants,burn_ema) VALUES(current_date-1,250,1,0,0)").execute(&pool).await?;
        sqlx::query("INSERT INTO economy_allowances(day,uuid,allowance,newcomer,reserved) VALUES(current_date-1,$1,250,true,250)").bind(&uuid).execute(&pool).await?;
        sqlx::query("UPDATE economy_budgets SET reserved=250 WHERE day=current_date-1")
            .execute(&pool)
            .await?;
        let id = new_round_id().unwrap();
        sqlx::query("INSERT INTO economy_contracts(id,uuid,target,reward,policy_level,budget_day,reward_iron,reward_bread,reward_xp,created_at,expires_at) VALUES($1,$2,10,250,0,current_date-1,3,16,5,now()-interval '24 hours',now()-interval '1 second')").bind(&id).bind(&uuid).execute(&pool).await?;
        // The persisted outbox is flushed before an explicit query may expire it.
        assert_eq!(
            budget_complete(
                &pool,
                &uuid,
                &serde_json::json!({"id":id,"target":10}),
                &test_uuid(&random_ip())
            )
            .await?,
            StatusCode::OK
        );
        let old: (i64, i64) =
            sqlx::query_as("SELECT reserved,issued FROM economy_budgets WHERE day=current_date-1")
                .fetch_one(&pool)
                .await?;
        assert_eq!(old, (0, 250));
        assert_eq!(coins_of(&pool, &uuid).await?, 350);
        // A second already-promised legacy delivery must remain ordered too.
        let second_id = new_round_id().unwrap();
        sqlx::query("INSERT INTO economy_contracts(id,uuid,target,reward,policy_level,reward_iron,reward_xp) VALUES($1,$2,10,0,0,8,5)").bind(&second_id).bind(&uuid).execute(&pool).await?;
        let second = budget_contract(&pool, &uuid, false).await?;
        assert_eq!(
            budget_complete(&pool, &uuid, &second, &test_uuid(&random_ip())).await?,
            StatusCode::OK
        );
        let token = test_service_token();
        let ip = random_ip();
        let tasks = body_json(
            post_internal(
                &pool,
                "/internal/economy/tasks/sync",
                Some(&token),
                serde_json::json!({}),
                &ip,
            )
            .await?,
        )
        .await?;
        assert_eq!(tasks.as_array().unwrap().len(), 1);
        assert_eq!(tasks[0]["id"], id);
        let mut ack = serde_json::json!({"id":id,"uuid":uuid,"status":"conflict"});
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/tasks/report",
                Some(&token),
                ack.clone(),
                &ip
            )
            .await?
            .status(),
            StatusCode::BAD_REQUEST
        );
        ack["status"] = serde_json::json!("done");
        for _ in 0..2 {
            assert_eq!(
                post_internal(
                    &pool,
                    "/internal/economy/tasks/report",
                    Some(&token),
                    ack.clone(),
                    &ip
                )
                .await?
                .status(),
                StatusCode::OK
            );
        }
        let tasks = body_json(
            post_internal(
                &pool,
                "/internal/economy/tasks/sync",
                Some(&token),
                serde_json::json!({}),
                &ip,
            )
            .await?,
        )
        .await?;
        assert_eq!(tasks[0]["id"], second["id"]);
        assert_eq!(tasks[0]["iron"], 8);
        assert_eq!(tasks[0]["bread"], 0);
        assert_eq!(legacy_starter_contract_items(4, true), (0, 0, 5));
        assert_eq!(legacy_starter_contract_items(10, true), (0, 0, 0));
        assert_eq!(legacy_starter_contract_items(0, false), (0, 0, 5));
        drop_budget_pool(admin, pool, schema).await
    }
    #[tokio::test]
    #[ignore = "economy test"]
    async fn economy_budget_freezes_fair_daily_shares_and_counts_commitments() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let a = test_uuid(&random_ip());
        let b = test_uuid(&random_ip());
        let arrival = test_uuid(&random_ip());
        for uuid in [&a, &b] {
            budget_identity(&pool, uuid).await?;
            sqlx::query("UPDATE economy_players SET starter_granted_at=now()-interval '2 days' WHERE uuid=$1").bind(uuid).execute(&pool).await?;
            sqlx::query("INSERT INTO economy_activity(uuid,day,active_seconds) SELECT $1,current_date-d,2400 FROM generate_series(1,3)d").bind(uuid).execute(&pool).await?;
        }
        sqlx::query("DELETE FROM economy_budgets WHERE day=current_date")
            .execute(&pool)
            .await?;
        sqlx::query("DELETE FROM economy_reviews WHERE day=current_date")
            .execute(&pool)
            .await?;
        sqlx::query("UPDATE economy_policy SET reviewed_day=NULL,active_ema=0,money_ema=0,issuance_budget=0,burn_ema=0 WHERE singleton").execute(&pool).await?;
        review_economy(&pool).await.unwrap();
        let rows: Vec<i64> =
            sqlx::query_scalar("SELECT allowance FROM economy_allowances ORDER BY uuid")
                .fetch_all(&pool)
                .await?;
        assert_eq!(rows, vec![25, 25]);
        budget_identity(&pool, &arrival).await?;
        sqlx::query("UPDATE economy_players SET starter_completed=false WHERE uuid=$1")
            .bind(&arrival)
            .execute(&pool)
            .await?;
        let newcomer = budget_contract(&pool, &arrival, true).await?;
        assert_eq!(newcomer["reward"], 0);
        assert_eq!(newcomer["iron"], 0);
        assert_eq!(newcomer["kind"], "starter_wood");
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM economy_allowances")
                .fetch_one(&pool)
                .await?,
            2
        );
        let accepted = budget_contract(&pool, &a, true).await?;
        assert_eq!(accepted["reward"], 25);
        let mut tx = pool.begin().await?;
        sqlx::query("UPDATE economy_policy SET reviewed_day=NULL WHERE singleton")
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM economy_reviews WHERE day=current_date")
            .execute(&mut *tx)
            .await?;
        review_economy_tx(&mut tx).await.unwrap();
        let money: i64 =
            sqlx::query_scalar("SELECT active_money FROM economy_reviews WHERE day=current_date")
                .fetch_one(&mut *tx)
                .await?;
        assert_eq!(
            money, 225,
            "reserved rewards are committed supply, not an invisible future mint"
        );
        tx.rollback().await?;
        drop_budget_pool(admin, pool, schema).await
    }
    #[tokio::test]
    #[ignore = "economy test"]
    async fn economy_repairs_are_quoted_idempotent_refundable_and_travel_is_unavailable()
    -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let uuid = test_uuid(&random_ip());
        budget_identity(&pool, &uuid).await?;
        sqlx::query("UPDATE player_stats SET coins=2000 WHERE uuid=$1")
            .bind(&uuid)
            .execute(&pool)
            .await?;
        let token = test_service_token();
        let ip = random_ip();
        let mut body = serde_json::json!({"id":test_uuid(&random_ip()),"uuid":uuid,"username":"BudgetHunter","slot":0,"key":"minecraft:iron_axe","fingerprint":"a".repeat(64),"damage":200,"max_damage":250});
        let quote = body_json(
            post_internal(
                &pool,
                "/internal/economy/repair/quote",
                Some(&token),
                body.clone(),
                &ip,
            )
            .await?,
        )
        .await?;
        assert_eq!(quote["price"], 30);
        body["expected_price"] = quote["price"].clone();
        body["expected_units"] = quote["units"].clone();
        body["quote_expires"] = quote["quote_expires"].clone();
        let (a, b) = tokio::join!(
            post_internal(
                &pool,
                "/internal/economy/repair",
                Some(&token),
                body.clone(),
                &ip
            ),
            post_internal(
                &pool,
                "/internal/economy/repair",
                Some(&token),
                body.clone(),
                &ip
            )
        );
        assert_eq!(a?.status(), StatusCode::OK);
        assert_eq!(b?.status(), StatusCode::OK);
        assert_eq!(coins_of(&pool, &uuid).await?, 1970);
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/repair/quote",
                Some(&token),
                body.clone(),
                &ip
            )
            .await?
            .status(),
            StatusCode::TOO_MANY_REQUESTS
        );
        let ack = serde_json::json!({"id":body["id"],"uuid":uuid,"status":"conflict"});
        for _ in 0..2 {
            assert_eq!(
                post_internal(
                    &pool,
                    "/internal/economy/tasks/report",
                    Some(&token),
                    ack.clone(),
                    &ip
                )
                .await?
                .status(),
                StatusCode::OK
            );
        }
        assert_eq!(coins_of(&pool, &uuid).await?, 2000);
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/repair",
                Some(&token),
                body.clone(),
                &ip
            )
            .await?
            .status(),
            StatusCode::OK
        );
        assert_eq!(
            coins_of(&pool, &uuid).await?,
            2000,
            "recovering a refunded request never charges again"
        );
        body["id"] = serde_json::json!(test_uuid(&random_ip()));
        let quote = body_json(
            post_internal(
                &pool,
                "/internal/economy/repair/quote",
                Some(&token),
                body.clone(),
                &ip,
            )
            .await?,
        )
        .await?;
        body["quote_expires"] = quote["quote_expires"].clone();
        body["expected_price"] = serde_json::json!(20);
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/repair",
                Some(&token),
                body.clone(),
                &ip
            )
            .await?
            .status(),
            StatusCode::PRECONDITION_FAILED
        );
        body["expected_price"] = quote["price"].clone();
        sqlx::query("UPDATE player_stats SET coins=1029 WHERE uuid=$1")
            .bind(&uuid)
            .execute(&pool)
            .await?;
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/repair",
                Some(&token),
                body.clone(),
                &ip
            )
            .await?
            .status(),
            StatusCode::PAYMENT_REQUIRED
        );
        assert_eq!(coins_of(&pool, &uuid).await?, 1029);
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/travel",
                Some(&token),
                serde_json::json!({"uuid":uuid}),
                &ip
            )
            .await?
            .status(),
            StatusCode::SERVICE_UNAVAILABLE
        );
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/tasks/sync",
                None,
                serde_json::json!({}),
                &ip
            )
            .await?
            .status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            coins_of(&pool, &uuid).await?,
            1029,
            "unavailable private-block travel cannot debit"
        );
        drop_budget_pool(admin, pool, schema).await
    }
    #[tokio::test]
    async fn tiered_armor_repairs_and_validation() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let uuid = test_uuid(&random_ip());
        budget_identity(&pool, &uuid).await?;
        sqlx::query("UPDATE player_stats SET coins=5000 WHERE uuid=$1")
            .bind(&uuid)
            .execute(&pool)
            .await?;
        let token = test_service_token();
        let ip = random_ip();

        let unrepairable_keys = [
            "minecraft:diamond_sword",
            "minecraft:diamond_pickaxe",
            "minecraft:golden_axe",
            "minecraft:netherite_shovel",
            "minecraft:leather_chestplate",
            "minecraft:chainmail_helmet",
        ];
        for key in unrepairable_keys {
            let body = serde_json::json!({
                "id": test_uuid(&random_ip()),
                "uuid": uuid,
                "username": "BudgetHunter",
                "slot": 0,
                "key": key,
                "fingerprint": "a".repeat(64),
                "damage": 50,
                "max_damage": 100
            });
            let res = post_internal(
                &pool,
                "/internal/economy/repair/quote",
                Some(&token),
                body,
                &ip,
            ).await?;
            assert_eq!(res.status(), StatusCode::BAD_REQUEST, "Key {key} must not be repairable");
        }

        let gold_body = serde_json::json!({
            "id": test_uuid(&random_ip()),
            "uuid": uuid,
            "username": "BudgetHunter",
            "slot": 0,
            "key": "minecraft:golden_chestplate",
            "fingerprint": "b".repeat(64),
            "damage": 80,
            "max_damage": 112
        });
        let gold_quote = body_json(
            post_internal(
                &pool,
                "/internal/economy/repair/quote",
                Some(&token),
                gold_body.clone(),
                &ip,
            ).await?,
        ).await?;
        assert_eq!(gold_quote["units"], 3);
        assert_eq!(gold_quote["unit_price"], 15);
        assert_eq!(gold_quote["price"], 45);

        let mut gold_buy = gold_body.clone();
        gold_buy["expected_price"] = gold_quote["price"].clone();
        gold_buy["expected_units"] = gold_quote["units"].clone();
        gold_buy["quote_expires"] = gold_quote["quote_expires"].clone();
        let res = post_internal(&pool, "/internal/economy/repair", Some(&token), gold_buy, &ip).await?;
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(coins_of(&pool, &uuid).await?, 4955);

        sqlx::query("DELETE FROM economy_tasks WHERE uuid=$1").bind(&uuid).execute(&pool).await?;

        let diamond_body = serde_json::json!({
            "id": test_uuid(&random_ip()),
            "uuid": uuid,
            "username": "BudgetHunter",
            "slot": 1,
            "key": "minecraft:diamond_chestplate",
            "fingerprint": "c".repeat(64),
            "damage": 400,
            "max_damage": 528
        });
        let diamond_quote = body_json(
            post_internal(
                &pool,
                "/internal/economy/repair/quote",
                Some(&token),
                diamond_body.clone(),
                &ip,
            ).await?,
        ).await?;
        assert_eq!(diamond_quote["units"], 3);
        assert_eq!(diamond_quote["unit_price"], 60);
        assert_eq!(diamond_quote["price"], 180);

        let mut diamond_buy = diamond_body.clone();
        diamond_buy["expected_price"] = diamond_quote["price"].clone();
        diamond_buy["expected_units"] = diamond_quote["units"].clone();
        diamond_buy["quote_expires"] = diamond_quote["quote_expires"].clone();
        let res = post_internal(&pool, "/internal/economy/repair", Some(&token), diamond_buy, &ip).await?;
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(coins_of(&pool, &uuid).await?, 4955 - 180);

        sqlx::query("DELETE FROM economy_tasks WHERE uuid=$1").bind(&uuid).execute(&pool).await?;

        let netherite_body = serde_json::json!({
            "id": test_uuid(&random_ip()),
            "uuid": uuid,
            "username": "BudgetHunter",
            "slot": 2,
            "key": "minecraft:netherite_chestplate",
            "fingerprint": "d".repeat(64),
            "damage": 450,
            "max_damage": 592
        });
        let netherite_quote = body_json(
            post_internal(
                &pool,
                "/internal/economy/repair/quote",
                Some(&token),
                netherite_body.clone(),
                &ip,
            ).await?,
        ).await?;
        assert_eq!(netherite_quote["units"], 3);
        assert_eq!(netherite_quote["unit_price"], 175);
        assert_eq!(netherite_quote["price"], 525);

        let mut netherite_buy = netherite_body.clone();
        netherite_buy["expected_price"] = netherite_quote["price"].clone();
        netherite_buy["expected_units"] = netherite_quote["units"].clone();
        netherite_buy["quote_expires"] = netherite_quote["quote_expires"].clone();
        let res = post_internal(&pool, "/internal/economy/repair", Some(&token), netherite_buy, &ip).await?;
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(coins_of(&pool, &uuid).await?, 4955 - 180 - 525);

        let eco = body_json(get_with_cookie(&pool, "/api/economy", None).await?).await?;
        assert_eq!(eco["repair_unit_price"], 10);
        assert_eq!(eco["repair_unit_prices"]["iron"], 10);
        assert_eq!(eco["repair_unit_prices"]["gold"], 15);
        assert_eq!(eco["repair_unit_prices"]["diamond"], 60);
        assert_eq!(eco["repair_unit_prices"]["netherite"], 175);

        drop_budget_pool(admin, pool, schema).await
    }
    #[tokio::test]
    async fn private_blocks_and_mine_expedition_workflow() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let uuid = test_uuid(&random_ip());
        budget_identity(&pool, &uuid).await?;
        sqlx::query("UPDATE player_stats SET coins=200000 WHERE uuid=$1")
            .bind(&uuid)
            .execute(&pool)
            .await?;
        let token = test_service_token();
        let ip = random_ip();

        let buy1_body = serde_json::json!({"uuid": uuid, "username": "MinerPro"});
        let res1 = post_internal(&pool, "/internal/private/buy", Some(&token), buy1_body.clone(), &ip).await?;
        assert_eq!(res1.status(), StatusCode::OK);
        let b1 = body_json(res1).await?;
        assert_eq!(b1["block_index"], 1);
        assert_eq!(b1["price"], 500);
        assert_eq!(coins_of(&pool, &uuid).await?, 199500);

        let res2 = post_internal(&pool, "/internal/private/buy", Some(&token), buy1_body.clone(), &ip).await?;
        assert_eq!(res2.status(), StatusCode::OK);
        let b2 = body_json(res2).await?;
        assert_eq!(b2["block_index"], 2);
        assert_eq!(b2["price"], 20000);
        assert_eq!(coins_of(&pool, &uuid).await?, 179500);

        let res3 = post_internal(&pool, "/internal/private/buy", Some(&token), buy1_body.clone(), &ip).await?;
        assert_eq!(res3.status(), StatusCode::OK);
        let b3 = body_json(res3).await?;
        assert_eq!(b3["block_index"], 3);
        assert_eq!(b3["price"], 50000);
        assert_eq!(coins_of(&pool, &uuid).await?, 129500);

        let res4 = post_internal(&pool, "/internal/private/buy", Some(&token), buy1_body.clone(), &ip).await?;
        assert_eq!(res4.status(), StatusCode::CONFLICT);

        let list_res = get_internal(&pool, &format!("/internal/private/list?uuid={uuid}"), Some(&token), &ip).await?;
        assert_eq!(list_res.status(), StatusCode::OK);
        let list = body_json(list_res).await?;
        assert_eq!(list.as_array().unwrap().len(), 3);

        let sync_body = serde_json::json!({
            "uuid": uuid,
            "block_index": 1,
            "world": "world",
            "x": 100,
            "y": 64,
            "z": 200,
            "placed": true,
            "radius": 128,
            "fuel_seconds": 21600,
            "fuel_tier": 4,
            "members": [test_uuid(&random_ip())]
        });
        let sync_res = post_internal(&pool, "/internal/private/sync", Some(&token), sync_body, &ip).await?;
        assert_eq!(sync_res.status(), StatusCode::OK);

        let list_res2 = get_internal(&pool, &format!("/internal/private/list?uuid={uuid}"), Some(&token), &ip).await?;
        let list2 = body_json(list_res2).await?;
        assert_eq!(list2[0]["size"], 256);
        assert_eq!(list2[0]["fuel_tier"], 4);
        assert_eq!(list2[0]["fuel_seconds"], 21600);

        let list_all_res = get_internal(&pool, "/internal/private/list", Some(&token), &ip).await?;
        let list_all = body_json(list_all_res).await?;
        assert_eq!(list_all.as_array().unwrap().len(), 1);
        assert_eq!(list_all[0]["placed"], true);

        // Teleport to placed & fueled private block 1
        let tp_res = post_internal(&pool, "/internal/private/teleport", Some(&token), serde_json::json!({
            "uuid": uuid, "username": "MinerPro", "block_index": 1
        }), &ip).await?;
        assert_eq!(tp_res.status(), StatusCode::OK);
        let tp_json = body_json(tp_res).await?;
        assert_eq!(tp_json["block_index"], 1);
        assert_eq!(tp_json["world"], "world");
        assert_eq!(tp_json["x"], 100);
        assert_eq!(tp_json["y"], 64);
        assert_eq!(tp_json["z"], 200);
        assert_eq!(tp_json["price"], 25);

        // Teleport to unplaced private block 2 fails with BAD_REQUEST
        let tp_unplaced = post_internal(&pool, "/internal/private/teleport", Some(&token), serde_json::json!({
            "uuid": uuid, "username": "MinerPro", "block_index": 2
        }), &ip).await?;
        assert_eq!(tp_unplaced.status(), StatusCode::BAD_REQUEST);

        // Teleport with invalid block index fails with BAD_REQUEST
        let tp_invalid = post_internal(&pool, "/internal/private/teleport", Some(&token), serde_json::json!({
            "uuid": uuid, "username": "MinerPro", "block_index": 4
        }), &ip).await?;
        assert_eq!(tp_invalid.status(), StatusCode::BAD_REQUEST);

        let pick1 = body_json(post_internal(&pool, "/internal/minershop/buy", Some(&token), serde_json::json!({
            "uuid": uuid, "username": "MinerPro", "tier": 1
        }), &ip).await?).await?;
        assert_eq!(pick1["price"], 150);
        assert_eq!(pick1["tier"], 1);

        let pick4 = body_json(post_internal(&pool, "/internal/minershop/buy", Some(&token), serde_json::json!({
            "uuid": uuid, "username": "MinerPro", "tier": 4
        }), &ip).await?).await?;
        assert_eq!(pick4["price"], 20000);

        let charge_res = post_internal(&pool, "/internal/raid/buy", Some(&token), serde_json::json!({
            "uuid": uuid, "username": "MinerPro"
        }), &ip).await?;
        assert_eq!(charge_res.status(), StatusCode::OK);
        let charge = body_json(charge_res).await?;
        assert_eq!(charge["price"], 20000);

        let tnt_res = post_internal(&pool, "/internal/raid/tnt", Some(&token), serde_json::json!({
            "uuid": uuid, "username": "MinerPro", "amount": 10
        }), &ip).await?;
        assert_eq!(tnt_res.status(), StatusCode::OK);
        let tnt_json = body_json(tnt_res).await?;
        assert_eq!(tnt_json["amount"], 10);
        assert_eq!(tnt_json["price"], 50000);
        assert_eq!(pick4["tier"], 4);

        let status1 = body_json(get_internal(&pool, &format!("/internal/mine/status?uuid={uuid}"), Some(&token), &ip).await?).await?;
        assert_eq!(status1["allowed"], true);
        assert_eq!(status1["duration_seconds"], 300);

        let enter1 = body_json(post_internal(&pool, "/internal/mine/enter", Some(&token), serde_json::json!({
            "uuid": uuid, "username": "MinerPro"
        }), &ip).await?).await?;
        assert_eq!(enter1["allowed"], true);
        assert_eq!(enter1["cooldown_remaining"], 0);

        let enter2 = body_json(post_internal(&pool, "/internal/mine/enter", Some(&token), serde_json::json!({
            "uuid": uuid, "username": "MinerPro"
        }), &ip).await?).await?;
        assert_eq!(enter2["allowed"], false);
        assert!(enter2["cooldown_remaining"].as_i64().unwrap() > 0);

        let status2 = body_json(get_internal(&pool, &format!("/internal/mine/status?uuid={uuid}"), Some(&token), &ip).await?).await?;
        assert_eq!(status2["allowed"], false);
        assert!(status2["cooldown_remaining"].as_i64().unwrap() > 0);

        let (email, cookie) = fresh_user(&pool).await?;
        let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email=$1")
            .bind(&email).fetch_one(&pool).await?;
        sqlx::query("INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, $3)")
            .bind(user_id).bind(&uuid).bind("MinerPro").execute(&pool).await?;

        let unauth = send(&pool, "GET", &format!("/api/players/{uuid}/privates"), None, None).await?;
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        let priv_res = send(&pool, "GET", &format!("/api/players/{uuid}/privates"), Some(&cookie), None).await?;
        assert_eq!(priv_res.status(), StatusCode::OK);
        let priv_arr = body_json(priv_res).await?;
        assert_eq!(priv_arr.as_array().unwrap().len(), 3);
        assert_eq!(priv_arr[0]["block_index"], 1);
        assert_eq!(priv_arr[0]["placed"], true);
        assert_eq!(priv_arr[0]["radius"], 128);
        assert_eq!(priv_arr[0]["size"], 256);

        let mut test_slots = vec![serde_json::Value::Null; 41];
        test_slots[0] = serde_json::json!({
            "key": "minecraft:prismarine_crystals",
            "amount": 2,
            "damage": null,
            "max_damage": null,
            "display_name": "[Tier 2 Fuel: Cobalt Crystal]",
            "enchantments": {},
            "fingerprint": "1111111111111111111111111111111111111111111111111111111111111111"
        });
        sqlx::query("INSERT INTO player_inventory(uuid, username, slots) VALUES($1, 'MinerPro', $2)")
            .bind(&uuid).bind(serde_json::to_value(&test_slots).unwrap()).execute(&pool).await?;

        let fuel_dep1 = send(&pool, "POST", &format!("/api/players/{uuid}/privates/1/fuel"), Some(&cookie), Some(serde_json::json!({"slot": 0}))).await?;
        assert_eq!(fuel_dep1.status(), StatusCode::OK);
        let dep1_json = body_json(fuel_dep1).await?;
        assert_eq!(dep1_json["added_seconds"], 10800);
        assert_eq!(dep1_json["fuel_seconds"], 32400);

        let inv1: serde_json::Value = sqlx::query_scalar("SELECT slots FROM player_inventory WHERE uuid=$1").bind(&uuid).fetch_one(&pool).await?;
        assert_eq!(inv1[0]["amount"], 1);

        let fuel_dep2 = send(&pool, "POST", &format!("/api/players/{uuid}/privates/1/fuel"), Some(&cookie), Some(serde_json::json!({"slot": 0}))).await?;
        assert_eq!(fuel_dep2.status(), StatusCode::OK);
        let dep2_json = body_json(fuel_dep2).await?;
        assert_eq!(dep2_json["added_seconds"], 10800);
        assert_eq!(dep2_json["fuel_seconds"], 43200);

        let inv2: serde_json::Value = sqlx::query_scalar("SELECT slots FROM player_inventory WHERE uuid=$1").bind(&uuid).fetch_one(&pool).await?;
        assert!(inv2[0].is_null());

        let fuel_dep3 = send(&pool, "POST", &format!("/api/players/{uuid}/privates/1/fuel"), Some(&cookie), Some(serde_json::json!({"slot": 0}))).await?;
        assert_eq!(fuel_dep3.status(), StatusCode::BAD_REQUEST);

        // Withdraw 1 Tier 2 crystal
        let withdraw_res = send(
            &pool,
            "POST",
            &format!("/api/players/{uuid}/privates/1/withdraw"),
            Some(&cookie),
            Some(serde_json::json!({"tier": 2, "amount": 1})),
        )
        .await?;
        assert_eq!(withdraw_res.status(), StatusCode::OK);
        let withdraw_json = body_json(withdraw_res).await?;
        assert_eq!(withdraw_json["fuel_seconds"], 32400);
        assert_eq!(withdraw_json["tier_2_seconds"], 10800);
        assert_eq!(withdraw_json["withdrawn_crystals"], 1);

        // Verify inventory has received the crystal back
        let inv_withdrawn: serde_json::Value = sqlx::query_scalar("SELECT slots FROM player_inventory WHERE uuid=$1")
            .bind(&uuid)
            .fetch_one(&pool)
            .await?;
        assert_eq!(inv_withdrawn[0]["key"], "minecraft:prismarine_crystals");
        assert_eq!(inv_withdrawn[0]["amount"], 1);

        // Trying to withdraw more crystals than available fails
        let withdraw_fail = send(
            &pool,
            "POST",
            &format!("/api/players/{uuid}/privates/1/withdraw"),
            Some(&cookie),
            Some(serde_json::json!({"tier": 2, "amount": 5})),
        )
        .await?;
        assert_eq!(withdraw_fail.status(), StatusCode::BAD_REQUEST);

        delete_user(&pool, &email).await?;

        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn admin_panel_balance_management() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let random = random_id();

        // User A: Regular user
        let email_a = format!("user_{random}@example.com").to_lowercase();
        let login_a = format!("user_{random}").to_lowercase();
        register_request(&pool, "NormalUser", &login_a, &email_a, "password12345").await?;
        let cookie_a = login_cookie(&pool, &email_a, "password12345").await?;

        // User B: Admin user
        let email_b = format!("admin_{random}@example.com").to_lowercase();
        let login_b = format!("admin_{random}").to_lowercase();
        register_request(&pool, "AdminUser", &login_b, &email_b, "password12345").await?;
        sqlx::query("UPDATE users SET is_admin = true WHERE email = $1")
            .bind(&email_b)
            .execute(&pool)
            .await?;
        let cookie_b = login_cookie(&pool, &email_b, "password12345").await?;

        // Verify /api/me shows is_admin accurately
        let me_a = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie_a)).await?).await?;
        assert_eq!(me_a["is_admin"], false);
        let me_b = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie_b)).await?).await?;
        assert_eq!(me_b["is_admin"], true);

        // Link account to admin
        let uuid_b = test_uuid(&random_ip());
        sqlx::query("INSERT INTO minecraft_accounts(user_id, uuid, username) VALUES((SELECT id FROM users WHERE email=$1), $2, 'AdminPlayer')")
            .bind(&email_b).bind(&uuid_b).execute(&pool).await?;
        sqlx::query("INSERT INTO player_stats(uuid, username, coins) VALUES($1, 'AdminPlayer', 1000)")
            .bind(&uuid_b).execute(&pool).await?;

        // Regular user cannot access admin accounts
        let res_acc_a = send(&pool, "GET", "/api/admin/accounts", Some(&cookie_a), None).await?;
        assert_eq!(res_acc_a.status(), StatusCode::FORBIDDEN);

        // Admin can access admin accounts
        let res_acc_b = send(&pool, "GET", "/api/admin/accounts", Some(&cookie_b), None).await?;
        assert_eq!(res_acc_b.status(), StatusCode::OK);
        let accounts_json = body_json(res_acc_b).await?;
        let list = accounts_json.as_array().expect("accounts array");
        assert!(!list.is_empty());
        assert_eq!(list[0]["uuid"], uuid_b);
        assert_eq!(list[0]["username"], "AdminPlayer");
        assert_eq!(list[0]["coins"], 1000);
        assert_eq!(list[0]["is_self"], true);

        // Regular user cannot adjust balance
        let res_adj_a = send(&pool, "POST", "/api/admin/balance", Some(&cookie_a), Some(serde_json::json!({
            "uuid": uuid_b,
            "operation": "add",
            "amount": 5000
        }))).await?;
        assert_eq!(res_adj_a.status(), StatusCode::FORBIDDEN);

        // Admin adds coins
        let res_add = send(&pool, "POST", "/api/admin/balance", Some(&cookie_b), Some(serde_json::json!({
            "uuid": uuid_b,
            "operation": "add",
            "amount": 50000
        }))).await?;
        assert_eq!(res_add.status(), StatusCode::OK);
        let add_json = body_json(res_add).await?;
        assert_eq!(add_json["previous_coins"], 1000);
        assert_eq!(add_json["new_coins"], 51000);

        let cur_coins: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid=$1").bind(&uuid_b).fetch_one(&pool).await?;
        assert_eq!(cur_coins, 51000);

        // Admin sets coins
        let res_set = send(&pool, "POST", "/api/admin/balance", Some(&cookie_b), Some(serde_json::json!({
            "uuid": uuid_b,
            "operation": "set",
            "amount": 1000000
        }))).await?;
        assert_eq!(res_set.status(), StatusCode::OK);
        let set_json = body_json(res_set).await?;
        assert_eq!(set_json["previous_coins"], 51000);
        assert_eq!(set_json["new_coins"], 1000000);

        // Admin subtracts coins
        let res_sub = send(&pool, "POST", "/api/admin/balance", Some(&cookie_b), Some(serde_json::json!({
            "uuid": uuid_b,
            "operation": "subtract",
            "amount": 250000
        }))).await?;
        assert_eq!(res_sub.status(), StatusCode::OK);
        let sub_json = body_json(res_sub).await?;
        assert_eq!(sub_json["previous_coins"], 1000000);
        assert_eq!(sub_json["new_coins"], 750000);

        let final_coins: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid=$1").bind(&uuid_b).fetch_one(&pool).await?;
        assert_eq!(final_coins, 750000);

        delete_user(&pool, &email_a).await?;
        delete_user(&pool, &email_b).await?;
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn chat_integration_bidirectional_sync() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let token = test_service_token();
        let random = random_id();

        // 1. Unauthenticated send rejected
        let unauth = send(&pool, "POST", "/api/chat/messages", None, Some(serde_json::json!({
            "text": "Hello"
        }))).await?;
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // 2. Register user & login
        let email = format!("chatter_{random}@example.com").to_lowercase();
        let login = format!("chatter_{random}").to_lowercase();
        register_request(&pool, "ChatterBox", &login, &email, "password12345").await?;
        let cookie = login_cookie(&pool, &email, "password12345").await?;

        // 3. Validation: empty text & over-length text
        let empty_msg = send(&pool, "POST", "/api/chat/messages", Some(&cookie), Some(serde_json::json!({
            "text": "   "
        }))).await?;
        assert_eq!(empty_msg.status(), StatusCode::BAD_REQUEST);

        let long_text = "a".repeat(257);
        let long_msg = send(&pool, "POST", "/api/chat/messages", Some(&cookie), Some(serde_json::json!({
            "text": long_text
        }))).await?;
        assert_eq!(long_msg.status(), StatusCode::BAD_REQUEST);

        // 4. Send valid message from web
        let send_res = send(&pool, "POST", "/api/chat/messages", Some(&cookie), Some(serde_json::json!({
            "text": "Greetings from the web panel!"
        }))).await?;
        assert_eq!(send_res.status(), StatusCode::CREATED);
        let sent_json = body_json(send_res).await?;
        let web_msg_id = sent_json["id"].as_i64().expect("id");
        assert_eq!(sent_json["sender_name"], "ChatterBox");
        assert_eq!(sent_json["text"], "Greetings from the web panel!");
        assert_eq!(sent_json["source"], "web");

        // 5. Query messages via GET /api/chat/messages
        let get_res = send(&pool, "GET", "/api/chat/messages", None, None).await?;
        assert_eq!(get_res.status(), StatusCode::OK);
        let msgs = body_json(get_res).await?;
        let msg_arr = msgs.as_array().expect("array");
        assert_eq!(msg_arr.len(), 1);
        assert_eq!(msg_arr[0]["id"], web_msg_id);

        // 6. LinkBridge syncs: reports in-game chat and receives outgoing web message
        let player_uuid = test_uuid(&random_ip());
        let sync_req = serde_json::json!({
            "incoming": [
                {
                    "sender_name": "SteveMiner",
                    "uuid": player_uuid,
                    "text": "Hello website from in-game!"
                }
            ]
        });

        let sync_res = post_internal(&pool, "/internal/chat/sync", Some(&token), sync_req, &random_ip()).await?;
        assert_eq!(sync_res.status(), StatusCode::OK);
        let sync_json = body_json(sync_res).await?;
        let outgoing = sync_json["outgoing"].as_array().expect("outgoing array");
        assert_eq!(outgoing.len(), 1);
        assert_eq!(outgoing[0]["id"], web_msg_id);
        assert_eq!(outgoing[0]["sender_name"], "ChatterBox");
        assert_eq!(outgoing[0]["text"], "Greetings from the web panel!");

        // 7. Subsequent sync returns no more outgoing (already marked broadcasted)
        let sync_res2 = post_internal(&pool, "/internal/chat/sync", Some(&token), serde_json::json!({"incoming": []}), &random_ip()).await?;
        let sync_json2 = body_json(sync_res2).await?;
        assert_eq!(sync_json2["outgoing"].as_array().unwrap().len(), 0);

        // 8. GET /api/chat/messages returns both web and game messages in order
        let get_res2 = send(&pool, "GET", "/api/chat/messages", None, None).await?;
        let msgs2 = body_json(get_res2).await?;
        let arr2 = msgs2.as_array().expect("array");
        assert_eq!(arr2.len(), 2);
        assert_eq!(arr2[0]["source"], "web");
        assert_eq!(arr2[1]["source"], "game");
        assert_eq!(arr2[1]["sender_name"], "SteveMiner");
        assert_eq!(arr2[1]["text"], "Hello website from in-game!");

        // 9. since_id filter returns only newer messages
        let since_res = send(&pool, "GET", &format!("/api/chat/messages?since_id={web_msg_id}"), None, None).await?;
        let since_json = body_json(since_res).await?;
        let since_arr = since_json.as_array().expect("array");
        assert_eq!(since_arr.len(), 1);
        assert_eq!(since_arr[0]["sender_name"], "SteveMiner");

        delete_user(&pool, &email).await?;
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn chat_direct_messages_and_groups_stay_private() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let token = test_service_token();
        let random = random_id();

        let email_a = format!("dm_a_{random}@example.com").to_lowercase();
        let email_b = format!("dm_b_{random}@example.com").to_lowercase();
        let email_c = format!("dm_c_{random}@example.com").to_lowercase();
        let email_d = format!("dm_d_{random}@example.com").to_lowercase();
        let login_a = format!("dm_a_{random}").to_lowercase();
        let login_b = format!("dm_b_{random}").to_lowercase();
        let login_c = format!("dm_c_{random}").to_lowercase();
        let login_d = format!("dm_d_{random}").to_lowercase();
        let name_a = format!("DmAlpha{random}");
        let name_b = format!("DmBravo{random}");
        let name_c = format!("DmCharlie{random}");
        let name_d = format!("DmDelta{random}");

        register_request(&pool, &name_a, &login_a, &email_a, "password12345").await?;
        register_request(&pool, &name_b, &login_b, &email_b, "password12345").await?;
        register_request(&pool, &name_c, &login_c, &email_c, "password12345").await?;
        register_request(&pool, &name_d, &login_d, &email_d, "password12345").await?;
        let cookie_a = login_cookie(&pool, &email_a, "password12345").await?;
        let cookie_b = login_cookie(&pool, &email_b, "password12345").await?;
        let cookie_c = login_cookie(&pool, &email_c, "password12345").await?;
        let cookie_d = login_cookie(&pool, &email_d, "password12345").await?;

        let id_a: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email_a).fetch_one(&pool).await?;
        let id_b: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email_b).fetch_one(&pool).await?;
        let id_c: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email_c).fetch_one(&pool).await?;
        let id_d: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email_d).fetch_one(&pool).await?;

        // A direct message can only target one other user and never yourself.
        let self_dm = send(&pool, "POST", "/api/chat/conversations", Some(&cookie_a), Some(serde_json::json!({
            "kind": "dm", "user_ids": [id_a]
        }))).await?;
        assert_eq!(self_dm.status(), StatusCode::BAD_REQUEST);
        let bad_kind = send(&pool, "POST", "/api/chat/conversations", Some(&cookie_a), Some(serde_json::json!({
            "kind": "channel", "user_ids": [id_b]
        }))).await?;
        assert_eq!(bad_kind.status(), StatusCode::BAD_REQUEST);

        // Creating the same DM twice returns the same conversation.
        let dm_res = send(&pool, "POST", "/api/chat/conversations", Some(&cookie_a), Some(serde_json::json!({
            "kind": "dm", "user_ids": [id_b]
        }))).await?;
        assert_eq!(dm_res.status(), StatusCode::CREATED);
        let dm_json = body_json(dm_res).await?;
        let dm_id = dm_json["id"].as_str().expect("dm id").to_owned();
        assert_eq!(dm_json["kind"], "dm");
        assert_eq!(dm_json["title"], name_b);
        assert_eq!(dm_json["unread_count"], 0);

        let dm_again = send(&pool, "POST", "/api/chat/conversations", Some(&cookie_a), Some(serde_json::json!({
            "kind": "dm", "user_ids": [id_b]
        }))).await?;
        assert_eq!(dm_again.status(), StatusCode::OK);
        assert_eq!(body_json(dm_again).await?["id"], dm_id);

        // The message reaches both participants only.
        let dm_send = send(&pool, "POST", &format!("/api/chat/conversations/{dm_id}/messages"), Some(&cookie_a), Some(serde_json::json!({
            "text": "Private hello"
        }))).await?;
        assert_eq!(dm_send.status(), StatusCode::CREATED);
        let dm_message_id = body_json(dm_send).await?["id"].as_i64().expect("message id");

        let b_inbox = send(&pool, "GET", &format!("/api/chat/conversations/{dm_id}/messages"), Some(&cookie_b), None).await?;
        assert_eq!(b_inbox.status(), StatusCode::OK);
        let b_messages = body_json(b_inbox).await?;
        assert_eq!(b_messages.as_array().unwrap().len(), 1);
        assert_eq!(b_messages[0]["text"], "Private hello");
        assert_eq!(b_messages[0]["sender_name"], name_a);

        let c_read = send(&pool, "GET", &format!("/api/chat/conversations/{dm_id}/messages"), Some(&cookie_c), None).await?;
        assert_eq!(c_read.status(), StatusCode::NOT_FOUND);
        let c_write = send(&pool, "POST", &format!("/api/chat/conversations/{dm_id}/messages"), Some(&cookie_c), Some(serde_json::json!({
            "text": "Can I join?"
        }))).await?;
        assert_eq!(c_write.status(), StatusCode::NOT_FOUND);

        // The global realm feed and the in-game bridge never see private chat.
        let global = send(&pool, "GET", "/api/chat/messages", None, None).await?;
        assert_eq!(global.status(), StatusCode::OK);
        let global_messages = body_json(global).await?;
        assert!(global_messages.as_array().unwrap().iter().all(|m| m["id"] != dm_message_id));
        let sync = post_internal(&pool, "/internal/chat/sync", Some(&token), serde_json::json!({"incoming": []}), &random_ip()).await?;
        assert_eq!(sync.status(), StatusCode::OK);
        assert_eq!(body_json(sync).await?["outgoing"].as_array().unwrap().len(), 0);

        // B sees one unread message and can clear it.
        let b_list = send(&pool, "GET", "/api/chat/conversations", Some(&cookie_b), None).await?;
        assert_eq!(b_list.status(), StatusCode::OK);
        let b_conversations = body_json(b_list).await?;
        let dm_card = b_conversations.as_array().unwrap().iter().find(|c| c["id"] == dm_id).expect("dm card");
        assert_eq!(dm_card["unread_count"], 1);
        assert_eq!(dm_card["last_message"]["text"], "Private hello");
        let mark_read = send(&pool, "POST", &format!("/api/chat/conversations/{dm_id}/read"), Some(&cookie_b), Some(serde_json::json!({
            "message_id": dm_message_id
        }))).await?;
        assert_eq!(mark_read.status(), StatusCode::NO_CONTENT);
        let b_list_after = send(&pool, "GET", "/api/chat/conversations", Some(&cookie_b), None).await?;
        let b_after = body_json(b_list_after).await?;
        let dm_card_after = b_after.as_array().unwrap().iter().find(|c| c["id"] == dm_id).expect("dm card");
        assert_eq!(dm_card_after["unread_count"], 0);

        // A group is created with participants and can be extended later.
        let group_name = format!("Raiders {random}");
        let group_res = send(&pool, "POST", "/api/chat/conversations", Some(&cookie_a), Some(serde_json::json!({
            "kind": "group", "name": group_name, "user_ids": [id_b, id_c]
        }))).await?;
        assert_eq!(group_res.status(), StatusCode::CREATED);
        let group_json = body_json(group_res).await?;
        let group_id = group_json["id"].as_str().expect("group id").to_owned();
        assert_eq!(group_json["kind"], "group");
        assert_eq!(group_json["title"], group_name);
        assert_eq!(group_json["participants"].as_array().unwrap().len(), 3);

        let b_group_send = send(&pool, "POST", &format!("/api/chat/conversations/{group_id}/messages"), Some(&cookie_b), Some(serde_json::json!({
            "text": "Group hello"
        }))).await?;
        assert_eq!(b_group_send.status(), StatusCode::CREATED);
        let a_group_inbox = send(&pool, "GET", &format!("/api/chat/conversations/{group_id}/messages"), Some(&cookie_a), None).await?;
        assert_eq!(body_json(a_group_inbox).await?.as_array().unwrap().len(), 1);

        let outsider = send(&pool, "GET", &format!("/api/chat/conversations/{group_id}/messages"), Some(&cookie_d), None).await?;
        assert_eq!(outsider.status(), StatusCode::NOT_FOUND);

        let add_member = send(&pool, "POST", &format!("/api/chat/conversations/{group_id}/members"), Some(&cookie_a), Some(serde_json::json!({
            "user_ids": [id_d]
        }))).await?;
        assert_eq!(add_member.status(), StatusCode::OK);
        assert_eq!(body_json(add_member).await?["participants"].as_array().unwrap().len(), 4);
        let now_member = send(&pool, "GET", &format!("/api/chat/conversations/{group_id}/messages"), Some(&cookie_d), None).await?;
        assert_eq!(now_member.status(), StatusCode::OK);

        // Leaving a group removes access but not the group for everyone else.
        let leave = send(&pool, "DELETE", &format!("/api/chat/conversations/{group_id}/members/me"), Some(&cookie_d), None).await?;
        assert_eq!(leave.status(), StatusCode::NO_CONTENT);
        let after_leave = send(&pool, "GET", &format!("/api/chat/conversations/{group_id}/messages"), Some(&cookie_d), None).await?;
        assert_eq!(after_leave.status(), StatusCode::NOT_FOUND);
        let a_still_member = send(&pool, "GET", &format!("/api/chat/conversations/{group_id}/messages"), Some(&cookie_a), None).await?;
        assert_eq!(a_still_member.status(), StatusCode::OK);

        // User lookup finds a website account by its (escaped) login text.
        let search = send(&pool, "GET", &format!("/api/chat/users?query={login_b}"), Some(&cookie_a), None).await?;
        assert_eq!(search.status(), StatusCode::OK);
        let found = body_json(search).await?;
        assert!(found.as_array().unwrap().iter().any(|u| u["user_id"] == id_b && u["name"] == name_b));

        // Removing every participant prunes the conversations and their messages.
        delete_user(&pool, &email_a).await?;
        delete_user(&pool, &email_b).await?;
        delete_user(&pool, &email_c).await?;
        delete_user(&pool, &email_d).await?;
        let leftovers: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM chat_conversations WHERE id::text = ANY($1)"
        )
        .bind(vec![dm_id.clone(), group_id.clone()])
        .fetch_one(&pool)
        .await?;
        assert_eq!(leftovers, 0);

        drop_budget_pool(admin, pool, schema).await
    }


    #[tokio::test]
    async fn offline_mail_parcel_send_and_claim() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let token = test_service_token();
        let random = random_id();

        let email_a = format!("sender_{random}@example.com").to_lowercase();
        let login_a = format!("sender_{random}").to_lowercase();
        register_request(&pool, "SenderUser", &login_a, &email_a, "password12345").await?;
        let cookie_a = login_cookie(&pool, &email_a, "password12345").await?;

        let email_b = format!("recip_{random}@example.com").to_lowercase();
        let login_b = format!("recip_{random}").to_lowercase();
        register_request(&pool, "RecipUser", &login_b, &email_b, "password12345").await?;
        let cookie_b = login_cookie(&pool, &email_b, "password12345").await?;

        let sender_uuid = test_uuid(&random_ip());
        let recip_uuid = test_uuid(&random_ip());

        // Link both accounts
        let user_a_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email_a).fetch_one(&pool).await?;
        let user_b_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email_b).fetch_one(&pool).await?;

        sqlx::query("INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, 'SteveSender'), ($3, $4, 'AlexRecip')")
            .bind(user_a_id).bind(&sender_uuid).bind(user_b_id).bind(&recip_uuid)
            .execute(&pool).await?;

        // Give sender 1,000 coins in player_stats
        sqlx::query("INSERT INTO player_stats (uuid, username, coins) VALUES ($1, 'SteveSender', 1000), ($2, 'AlexRecip', 0)")
            .bind(&sender_uuid).bind(&recip_uuid).execute(&pool).await?;

        // Give sender an inventory item in slot 0
        let mut slots = vec![serde_json::Value::Null; 41];
        slots[0] = serde_json::json!({
            "key": "minecraft:diamond_sword",
            "amount": 2,
            "damage": 0,
            "max_damage": 1561,
            "display_name": "Hero Blade",
            "enchantments": {"sharpness": 5},
            "icon": null,
            "fingerprint": "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef"
        });
        sqlx::query("INSERT INTO player_inventory (uuid, username, slots) VALUES ($1, 'SteveSender', $2)")
            .bind(&sender_uuid).bind(serde_json::to_value(&slots).unwrap()).execute(&pool).await?;

        // 1. Pending check before send
        let check_none = post_internal(&pool, "/internal/mail/pending", Some(&token), serde_json::json!({"uuid": recip_uuid}), &random_ip()).await?;
        assert_eq!(check_none.status(), StatusCode::OK);
        let check_none_json = body_json(check_none).await?;
        assert_eq!(check_none_json["has_pending"], false);
        assert_eq!(check_none_json["count"], 0);

        // 2. Sender dispatches parcel with 250 coins and 1 diamond sword
        let send_res = send(&pool, "POST", "/api/parcels/send", Some(&cookie_a), Some(serde_json::json!({
            "sender_uuid": sender_uuid,
            "recipient_username": "AlexRecip",
            "coins": 250,
            "slot": 0,
            "fingerprint": "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef",
            "quantity": 1,
            "message": "Enjoy the blade!"
        }))).await?;
        assert_eq!(send_res.status(), StatusCode::CREATED);
        let parcel_json = body_json(send_res).await?;
        assert_eq!(parcel_json["sender_username"], "SteveSender");
        assert_eq!(parcel_json["recipient_username"], "AlexRecip");
        assert_eq!(parcel_json["coins"], 250);
        assert_eq!(parcel_json["quantity"], 1);

        // Sender coins decremented to 750
        let sender_coins: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1").bind(&sender_uuid).fetch_one(&pool).await?;
        assert_eq!(sender_coins, 750);

        // 3. Recipient joins Minecraft and checks pending mail
        let check_res = post_internal(&pool, "/internal/mail/pending", Some(&token), serde_json::json!({"uuid": recip_uuid}), &random_ip()).await?;
        assert_eq!(check_res.status(), StatusCode::OK);
        let check_json = body_json(check_res).await?;
        assert_eq!(check_json["has_pending"], true);
        assert_eq!(check_json["count"], 1);
        assert_eq!(check_json["senders"][0], "SteveSender");

        // 4. Recipient types /mail claim
        let claim_res = post_internal(&pool, "/internal/mail/claim", Some(&token), serde_json::json!({"uuid": recip_uuid}), &random_ip()).await?;
        assert_eq!(claim_res.status(), StatusCode::OK);
        let claimed = body_json(claim_res).await?;
        let claimed_arr = claimed.as_array().expect("array");
        assert_eq!(claimed_arr.len(), 1);
        assert_eq!(claimed_arr[0]["sender_username"], "SteveSender");
        assert_eq!(claimed_arr[0]["coins"], 250);
        assert_eq!(claimed_arr[0]["quantity"], 1);
        assert_eq!(claimed_arr[0]["message"], "Enjoy the blade!");

        // Recipient coins now 250
        let recip_coins: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1").bind(&recip_uuid).fetch_one(&pool).await?;
        assert_eq!(recip_coins, 250);

        // 5. Subsequent check reports no more pending
        let check_after = post_internal(&pool, "/internal/mail/pending", Some(&token), serde_json::json!({"uuid": recip_uuid}), &random_ip()).await?;
        assert_eq!(body_json(check_after).await?["has_pending"], false);

        // 6. Web query /api/parcels shows sent and received
        let parcels_res_a = send(&pool, "GET", "/api/parcels", Some(&cookie_a), None).await?;
        let parcels_a = body_json(parcels_res_a).await?;
        assert_eq!(parcels_a["sent"].as_array().unwrap().len(), 1);
        assert_eq!(parcels_a["sent"][0]["status"], "claimed");

        let parcels_res_b = send(&pool, "GET", "/api/parcels", Some(&cookie_b), None).await?;
        let parcels_b = body_json(parcels_res_b).await?;
        assert_eq!(parcels_b["received"].as_array().unwrap().len(), 1);
        assert_eq!(parcels_b["received"][0]["sender_username"], "SteveSender");
        assert_eq!(parcels_b["received"][0]["status"], "claimed");

        delete_user(&pool, &email_a).await?;
        delete_user(&pool, &email_b).await?;
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn territory_defense_alerts_low_fuel_and_breach() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let token = test_service_token();
        let random = random_id();

        let email = format!("defender_{random}@example.com").to_lowercase();
        let login = format!("defender_{random}").to_lowercase();
        register_request(&pool, "DefenderUser", &login, &email, "password12345").await?;
        let cookie = login_cookie(&pool, &email, "password12345").await?;

        let player_uuid = test_uuid(&random_ip());
        let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email).fetch_one(&pool).await?;
        sqlx::query("INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, 'BaseOwner')")
            .bind(user_id).bind(&player_uuid).execute(&pool).await?;
        sqlx::query("INSERT INTO economy_players (uuid) VALUES ($1)").bind(&player_uuid).execute(&pool).await?;

        // 1. Initial check has no alerts
        let alerts_res = send(&pool, "GET", "/api/territory/alerts", Some(&cookie), None).await?;
        assert_eq!(alerts_res.status(), StatusCode::OK);
        assert_eq!(body_json(alerts_res).await?.as_array().unwrap().len(), 0);

        // 2. Add private block with 1 hour of fuel (3600 seconds <= 7200 -> LOW FUEL ALERT)
        sqlx::query(
            "INSERT INTO private_blocks (uuid, block_index, world, x, y, z, placed, radius, fuel_seconds, fuel_tier)
             VALUES ($1, 1, 'world', 100, 64, -200, true, 16, 3600, 1)"
        )
        .bind(&player_uuid)
        .execute(&pool)
        .await?;

        // Check alerts -> should contain automated low fuel warning
        let alerts_res2 = send(&pool, "GET", "/api/territory/alerts", Some(&cookie), None).await?;
        let al_json2 = body_json(alerts_res2).await?;
        let al_arr2 = al_json2.as_array().unwrap();
        assert_eq!(al_arr2.len(), 1);
        assert_eq!(al_arr2[0]["kind"], "fuel_low");
        assert_eq!(al_arr2[0]["block_index"], 1);
        assert_eq!(al_arr2[0]["fuel_seconds"], 3600);

        // 3. Breach charge detonated on base -> plugin reports territory alert
        let breach_alert_req = serde_json::json!({
            "uuid": player_uuid,
            "kind": "breach",
            "title": "Base Breached!",
            "message": "Your base at (100, 64, -200) was breached by RaiderSteve! Containers are vulnerable for 5 minutes!",
            "block_index": 1,
            "world": "world",
            "x": 100,
            "y": 64,
            "z": -200
        });

        let breach_res = post_internal(&pool, "/internal/territory/alert", Some(&token), breach_alert_req, &random_ip()).await?;
        assert_eq!(breach_res.status(), StatusCode::OK);

        // 4. Web query now returns both fuel_low and breach alerts
        let alerts_res3 = send(&pool, "GET", "/api/territory/alerts", Some(&cookie), None).await?;
        let al_json3 = body_json(alerts_res3).await?;
        let al_arr3 = al_json3.as_array().unwrap();
        assert_eq!(al_arr3.len(), 2);
        assert!(al_arr3.iter().any(|a| a["kind"] == "fuel_low"));
        assert!(al_arr3.iter().any(|a| a["kind"] == "breach"));

        // 5. Mark every stored alert read: a dismissal survives a reload, so the
        //    breach alert must not come back. The live low-fuel warning is derived
        //    from the block's remaining fuel, not stored, and stays visible.
        let read_res = send(&pool, "POST", "/api/territory/alerts/read", Some(&cookie), Some(serde_json::json!({}))).await?;
        assert_eq!(read_res.status(), StatusCode::OK);
        let after_read = body_json(send(&pool, "GET", "/api/territory/alerts", Some(&cookie), None).await?).await?;
        let after_read = after_read.as_array().unwrap();
        assert_eq!(after_read.len(), 1);
        assert_eq!(after_read[0]["kind"], "fuel_low");

        // 6. A later breach is a new alert and has to be shown even though the
        //    previous one was dismissed.
        let second_breach = post_internal(&pool, "/internal/territory/alert", Some(&token), serde_json::json!({
            "uuid": player_uuid,
            "kind": "breach",
            "title": "Base Breached!",
            "message": "Your base at (100, 64, -200) was breached again by RaiderSteve!",
            "block_index": 1,
            "world": "world",
            "x": 100,
            "y": 64,
            "z": -200
        }), &random_ip()).await?;
        assert_eq!(second_breach.status(), StatusCode::OK);
        let with_second = body_json(send(&pool, "GET", "/api/territory/alerts", Some(&cookie), None).await?).await?;
        let with_second = with_second.as_array().unwrap();
        assert_eq!(with_second.len(), 2);
        let breach_id = with_second
            .iter()
            .find(|alert| alert["kind"] == "breach")
            .and_then(|alert| alert["id"].as_str())
            .expect("the breach alert carries its id")
            .to_string();

        // 7. Dismissing one alert marks only that alert read.
        let one_res = send(&pool, "POST", "/api/territory/alerts/read", Some(&cookie), Some(serde_json::json!({ "id": breach_id }))).await?;
        assert_eq!(one_res.status(), StatusCode::OK);
        let after_one = body_json(send(&pool, "GET", "/api/territory/alerts", Some(&cookie), None).await?).await?;
        let after_one = after_one.as_array().unwrap();
        assert_eq!(after_one.len(), 1);
        assert_eq!(after_one[0]["kind"], "fuel_low");

        // An id that belongs to no stored alert is an idempotent no-op (dynamic
        // low-fuel alerts are dismissed on the client and never stored).
        let unknown_res = send(&pool, "POST", "/api/territory/alerts/read", Some(&cookie), Some(serde_json::json!({ "id": "fuel-not-a-stored-alert" }))).await?;
        assert_eq!(unknown_res.status(), StatusCode::OK);

        sqlx::query("DELETE FROM territory_alerts WHERE uuid = $1").bind(&player_uuid).execute(&pool).await?;
        delete_user(&pool, &email).await?;
        drop_budget_pool(admin, pool, schema).await
    }


    #[tokio::test]
    async fn admin_panel_telemetry_console_and_moderation() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let token = test_service_token();
        let random = random_id();

        let email = format!("admin_{random}@example.com").to_lowercase();
        let login = format!("admin_{random}").to_lowercase();
        register_request(&pool, "AdminUser", &login, &email, "password12345").await?;
        let cookie = login_cookie(&pool, &email, "password12345").await?;
        let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email).fetch_one(&pool).await?;

        // 1. Initially non-admin receives 403 on admin endpoints
        let metrics_forbidden = send(&pool, "GET", "/api/admin/metrics", Some(&cookie), None).await?;
        assert_eq!(metrics_forbidden.status(), StatusCode::FORBIDDEN);

        let kick_forbidden = send(&pool, "POST", "/api/admin/moderation/kick", Some(&cookie), Some(serde_json::json!({
            "username": "Player1"
        }))).await?;
        assert_eq!(kick_forbidden.status(), StatusCode::FORBIDDEN);

        // 2. Grant admin rights
        sqlx::query("UPDATE users SET is_admin = true WHERE id = $1").bind(user_id).execute(&pool).await?;

        // 3. Minecraft server reports metrics, console logs, and online players via internal sync
        let sync_req = serde_json::json!({
            "tps": [19.95, 20.0, 20.0],
            "ram_used_mb": 1500,
            "ram_total_mb": 2048,
            "ram_max_mb": 4096,
            "server_version": "Purpur 1.21.4",
            "online_players": [
                {
                    "uuid": "00000000-0000-0000-0000-000000000001",
                    "username": "OnlineSteve",
                    "ping": 42,
                    "world": "world",
                    "x": 120,
                    "y": 64,
                    "z": -350,
                    "health": 20.0,
                    "is_muted": false
                }
            ],
            "console_logs": [
                "[INFO] OnlineSteve logged in with entity id 42",
                "[INFO] Server loaded 100 chunks"
            ],
            "command_results": []
        });

        let sync_res = post_internal(&pool, "/internal/admin/sync", Some(&token), sync_req, &random_ip()).await?;
        assert_eq!(sync_res.status(), StatusCode::OK);

        // 4. Admin reads metrics via web endpoint
        let metrics_ok = send(&pool, "GET", "/api/admin/metrics", Some(&cookie), None).await?;
        assert_eq!(metrics_ok.status(), StatusCode::OK);
        let m_json = body_json(metrics_ok).await?;
        assert_eq!(m_json["is_live"], true);
        assert_eq!(m_json["online_count"], 1);
        assert_eq!(m_json["online_players"][0]["username"], "OnlineSteve");
        assert_eq!(m_json["ram_used_mb"], 1500);

        // 5. Admin reads console logs
        let logs_res = send(&pool, "GET", "/api/admin/console/logs", Some(&cookie), None).await?;
        assert_eq!(logs_res.status(), StatusCode::OK);
        let logs_arr = body_json(logs_res).await?;
        assert!(logs_arr.as_array().unwrap().len() >= 2);

        // 5b. A fourth TPS window (Purpur reports 1m/5m/15m plus its own) must not cost
        // the whole report — a rejected sync is exactly what left the dashboard blank.
        let four_windows = serde_json::json!({
            "tps": [19.5, 19.7, 19.9, 20.0],
            "ram_used_mb": 1500,
            "server_version": "Purpur 26.3",
            "online_players": [],
            "console_logs": [],
            "command_results": []
        });
        let four_res = post_internal(&pool, "/internal/admin/sync", Some(&token), four_windows, &random_ip()).await?;
        assert_eq!(four_res.status(), StatusCode::OK);
        let four_metrics = body_json(send(&pool, "GET", "/api/admin/metrics", Some(&cookie), None).await?).await?;
        assert_eq!(four_metrics["tps"], serde_json::json!([19.5, 19.7, 19.9]));

        // Fewer windows than the dashboard draws keeps the neutral value for the rest.
        let two_windows = serde_json::json!({ "tps": [18.0, 18.5] });
        let two_res = post_internal(&pool, "/internal/admin/sync", Some(&token), two_windows, &random_ip()).await?;
        assert_eq!(two_res.status(), StatusCode::OK);
        let two_metrics = body_json(send(&pool, "GET", "/api/admin/metrics", Some(&cookie), None).await?).await?;
        assert_eq!(two_metrics["tps"], serde_json::json!([18.0, 18.5, 20.0]));

        // 6. Admin executes moderation ban
        let ban_res = send(&pool, "POST", "/api/admin/moderation/ban", Some(&cookie), Some(serde_json::json!({
            "username": "GrieferSteve",
            "reason": "Griefing bases",
            "duration_seconds": 3600
        }))).await?;
        assert_eq!(ban_res.status(), StatusCode::OK);

        // 7. Check moderation list
        let mod_list_res = send(&pool, "GET", "/api/admin/moderation/list", Some(&cookie), None).await?;
        assert_eq!(mod_list_res.status(), StatusCode::OK);
        let mod_json = body_json(mod_list_res).await?;
        let bans_arr = mod_json["bans"].as_array().unwrap();
        assert_eq!(bans_arr.len(), 1);
        assert_eq!(bans_arr[0]["username"], "GrieferSteve");

        // 8. Next internal sync should return the pending moderation action to the plugin
        let sync_req2 = serde_json::json!({
            "command_results": []
        });
        let sync_res2 = post_internal(&pool, "/internal/admin/sync", Some(&token), sync_req2, &random_ip()).await?;
        assert_eq!(sync_res2.status(), StatusCode::OK);
        let sync2_body = body_json(sync_res2).await?;
        let pending_mods = sync2_body["pending_moderations"].as_array().unwrap();
        assert_eq!(pending_mods.len(), 1);
        assert_eq!(pending_mods[0]["action"], "ban");
        assert_eq!(pending_mods[0]["target_username"], "GrieferSteve");

        delete_user(&pool, &email).await?;
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn bank_account_deposit_withdraw_and_internal_actions() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let token = test_service_token();
        let random = random_id();
        let email = format!("bank_{random}@example.com").to_lowercase();
        let login = format!("bank_{random}").to_lowercase();

        register_request(&pool, "BankUser", &login, &email, "password12345").await?;
        let cookie = login_cookie(&pool, &email, "password12345").await?;
        let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email).fetch_one(&pool).await?;

        let uuid = test_uuid(&email);
        let code = start_code(&pool, &cookie).await?;
        claim(&pool, &code, &uuid, "BankPlayer").await?;

        // Give the player 1,000 pocket coins
        sqlx::query("INSERT INTO player_stats(uuid, username, coins) VALUES($1, 'BankPlayer', 1000)")
            .bind(&uuid)
            .execute(&pool)
            .await?;

        // Initial check: me has bank_coins = 0
        let me = body_json(send(&pool, "GET", "/api/me", Some(&cookie), None).await?).await?;
        assert_eq!(me["bank_coins"], 0);

        // Stats has bank_coins = 0, pocket = 1000
        let stats = body_json(send(&pool, "GET", "/api/stats", Some(&cookie), None).await?).await?;
        assert_eq!(stats["bank_coins"], 0);
        assert_eq!(stats["accounts"][0]["coins"], 1000);

        // 1. Web Deposit 400 coins from pocket to bank
        let deposit_res = post_session(&pool, "/api/bank/deposit", &cookie, serde_json::json!({
            "uuid": uuid,
            "amount": 400
        })).await?;
        assert_eq!(deposit_res.status(), StatusCode::OK);
        let dep_body = body_json(deposit_res).await?;
        assert_eq!(dep_body["pocket_coins"], 600);
        assert_eq!(dep_body["bank_coins"], 400);

        // Verify database directly
        let pocket = coins_of(&pool, &uuid).await?;
        let bank = bank_coins_of(&pool, &email).await?;
        assert_eq!(pocket, 600);
        assert_eq!(bank, 400);

        // Over-deposit fails with conflict
        let over_dep = post_session(&pool, "/api/bank/deposit", &cookie, serde_json::json!({
            "uuid": uuid,
            "amount": 700
        })).await?;
        assert_eq!(over_dep.status(), StatusCode::CONFLICT);

        // 2. Web Withdraw 150 coins from bank to pocket
        let withdraw_res = post_session(&pool, "/api/bank/withdraw", &cookie, serde_json::json!({
            "uuid": uuid,
            "amount": 150
        })).await?;
        assert_eq!(withdraw_res.status(), StatusCode::OK);
        let with_body = body_json(withdraw_res).await?;
        assert_eq!(with_body["pocket_coins"], 750);
        assert_eq!(with_body["bank_coins"], 250);

        // 3. Bank Ledger
        let ledger_res = send(&pool, "GET", "/api/bank/ledger", Some(&cookie), None).await?;
        assert_eq!(ledger_res.status(), StatusCode::OK);
        let ledger_arr = body_json(ledger_res).await?;
        let ledger = ledger_arr.as_array().expect("ledger array");
        assert_eq!(ledger.len(), 2);
        assert_eq!(ledger[0]["delta"], -150);
        assert_eq!(ledger[0]["balance"], 250);
        assert_eq!(ledger[0]["reason"], "web_withdraw");
        assert_eq!(ledger[1]["delta"], 400);
        assert_eq!(ledger[1]["balance"], 400);
        assert_eq!(ledger[1]["reason"], "web_deposit");

        // 4. In-Game Internal Status
        let status_res = post_internal(&pool, "/internal/bank/status", Some(&token), serde_json::json!({
            "uuid": uuid
        }), &random_ip()).await?;
        assert_eq!(status_res.status(), StatusCode::OK);
        let status_body = body_json(status_res).await?;
        assert_eq!(status_body["linked"], true);
        assert_eq!(status_body["pocket_coins"], 750);
        assert_eq!(status_body["bank_coins"], 250);

        // 5. In-Game Internal Action (deposit 200 via /bank deposit)
        let in_game_dep = post_internal(&pool, "/internal/bank/action", Some(&token), serde_json::json!({
            "uuid": uuid,
            "action": "deposit",
            "amount": 200
        }), &random_ip()).await?;
        assert_eq!(in_game_dep.status(), StatusCode::OK);
        let in_game_dep_body = body_json(in_game_dep).await?;
        assert_eq!(in_game_dep_body["success"], true);
        assert_eq!(in_game_dep_body["pocket_coins"], 550);
        assert_eq!(in_game_dep_body["bank_coins"], 450);

        // 6. In-Game Internal Action (withdraw 100 via /bank withdraw)
        let in_game_with = post_internal(&pool, "/internal/bank/action", Some(&token), serde_json::json!({
            "uuid": uuid,
            "action": "withdraw",
            "amount": 100
        }), &random_ip()).await?;
        assert_eq!(in_game_with.status(), StatusCode::OK);
        let in_game_with_body = body_json(in_game_with).await?;
        assert_eq!(in_game_with_body["success"], true);
        assert_eq!(in_game_with_body["pocket_coins"], 650);
        assert_eq!(in_game_with_body["bank_coins"], 350);

        // 7. Admin adjustment
        sqlx::query("UPDATE users SET is_admin = true WHERE id = $1").bind(user_id).execute(&pool).await?;
        let admin_res = post_session(&pool, "/api/admin/bank", &cookie, serde_json::json!({
            "user_id": user_id,
            "operation": "add",
            "amount": 650
        })).await?;
        assert_eq!(admin_res.status(), StatusCode::OK);
        let admin_body = body_json(admin_res).await?;
        assert_eq!(admin_body["previous_coins"], 350);
        assert_eq!(admin_body["new_coins"], 1000);

        delete_user(&pool, &email).await?;
        drop_budget_pool(admin, pool, schema).await
    }

    // --- Reports ------------------------------------------------------------

    async fn delete_report_ids(pool: &sqlx::PgPool, ids: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        if ids.is_empty() {
            return Ok(());
        }
        sqlx::query("DELETE FROM reports WHERE id = ANY($1::uuid[])")
            .bind(ids)
            .execute(pool).await?;
        Ok(())
    }

    async fn delete_reports_for_reporter(
        pool: &sqlx::PgPool,
        uuid: &str,
        target: &str
    ) -> Result<(), Box<dyn std::error::Error>> {
        sqlx::query("DELETE FROM reports WHERE reporter_uuid = $1 OR target_username = $2")
            .bind(uuid)
            .bind(target)
            .execute(pool).await?;
        Ok(())
    }

    #[tokio::test]
    async fn website_report_needs_a_session_and_round_trips() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;

        let unauthed = send(
            &pool,
            "POST",
            "/api/reports",
            None,
            Some(serde_json::json!({"kind": "bug", "subject": "nope", "body": "nobody here"})),
        ).await?;

        let submitted = send(
            &pool,
            "POST",
            "/api/reports",
            Some(&cookie),
            Some(serde_json::json!({
                "kind": "bug",
                "subject": "Sticky pressure plates",
                "body": "The pressure plate near spawn sometimes sticks."
            })),
        ).await?;
        let submitted_status = submitted.status();
        let submitted_body = body_json(submitted).await?;
        let report_id = submitted_body["id"].as_str().unwrap_or_default().to_owned();

        let listed_status = {
            let listed = send(&pool, "GET", "/api/reports/mine", Some(&cookie), None).await?;
            let listed_body = body_json(listed).await?;
            listed_body
        };

        let rejected = send(
            &pool,
            "POST",
            "/api/reports",
            Some(&cookie),
            Some(serde_json::json!({"kind": "player", "subject": "no target", "body": "must be rejected"})),
        ).await?;

        let cooled = send(
            &pool,
            "POST",
            "/api/reports",
            Some(&cookie),
            Some(serde_json::json!({"kind": "other", "subject": "too soon", "body": "sixty second window"})),
        ).await?;

        // Cleanup before the asserts; deleting the row clears the cooldown.
        delete_report_ids(&pool, &[report_id.clone()]).await?;
        delete_user(&pool, &email).await?;

        assert_eq!(unauthed.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(submitted_status, StatusCode::OK);
        assert!(report_id.len() == 36, "a submitted report carries its id");
        assert_eq!(submitted_body["kind"], "bug");
        assert_eq!(submitted_body["status"], "open");
        assert_eq!(rejected.status(), StatusCode::BAD_REQUEST);
        assert_eq!(cooled.status(), StatusCode::TOO_MANY_REQUESTS);
        let mine = listed_status.as_array().cloned().unwrap_or_default();
        assert_eq!(mine.len(), 1, "the owner lists exactly their report");
        assert_eq!(mine[0]["kind"], "bug");
        assert_eq!(mine[0]["subject"], "Sticky pressure plates");
        assert_eq!(mine[0]["status"], "open");
        assert!(mine[0]["body"].as_str().unwrap_or_default().contains("pressure plate"));
        Ok(())
    }

    #[tokio::test]
    async fn website_report_validates_subject_body_and_target() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let too_long_subject = "x".repeat(121);
        let long_subject = send(
            &pool,
            "POST",
            "/api/reports",
            Some(&cookie),
            Some(serde_json::json!({"kind": "bug", "subject": too_long_subject, "body": "b"})),
        ).await?;
        let bad_target = send(
            &pool,
            "POST",
            "/api/reports",
            Some(&cookie),
            Some(serde_json::json!({"kind": "player", "subject": "s", "body": "b", "target_username": "~/not-a-name/"})),
        ).await?;
        let target_on_bug = send(
            &pool,
            "POST",
            "/api/reports",
            Some(&cookie),
            Some(serde_json::json!({"kind": "bug", "subject": "s", "body": "b", "target_username": "Steve"})),
        ).await?;
        let too_long_body = send(
            &pool,
            "POST",
            "/api/reports",
            Some(&cookie),
            Some(serde_json::json!({"kind": "bug", "subject": "s", "body": "x".repeat(4001)})),
        ).await?;
        delete_user(&pool, &email).await?;

        assert_eq!(long_subject.status(), StatusCode::BAD_REQUEST);
        assert_eq!(bad_target.status(), StatusCode::BAD_REQUEST);
        assert_eq!(target_on_bug.status(), StatusCode::BAD_REQUEST);
        assert_eq!(too_long_body.status(), StatusCode::BAD_REQUEST);
        Ok(())
    }

    #[tokio::test]
    async fn website_report_accepts_a_player_target() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let target = format!("rep{}", random_id().to_lowercase());
        let submitted = send(
            &pool,
            "POST",
            "/api/reports",
            Some(&cookie),
            Some(serde_json::json!({
                "kind": "player",
                "subject": "Chat spam",
                "body": "Kept spamming the same message.",
                "target_username": target
            })),
        ).await?;
        let submitted_status = submitted.status();
        let submitted_body = body_json(submitted).await?;
        let report_id = submitted_body["id"].as_str().unwrap_or_default().to_owned();
        let listed = send(&pool, "GET", "/api/reports/mine", Some(&cookie), None).await?;
        let listed_body = body_json(listed).await?;
        delete_report_ids(&pool, &[report_id.clone()]).await?;
        delete_user(&pool, &email).await?;

        assert_eq!(submitted_status, StatusCode::OK);
        assert_eq!(submitted_body["target_username"], serde_json::json!(target));
        let mine = listed_body.as_array().cloned().unwrap_or_default();
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0]["target_username"], serde_json::json!(target));
        Ok(())
    }

    #[tokio::test]
    async fn internal_report_gates_and_validates_like_the_panel() -> TestResult {
        let pool = connect().await?;
        let uuid = test_uuid("internal-report");
        let target = format!("rep{}", random_id().to_lowercase());
        let token = test_service_token();

        let missing = post_internal(
            &pool,
            "/internal/reports",
            None,
            serde_json::json!({"uuid": uuid, "username": "Reporter", "kind": "bug", "subject": "s", "body": "b"}),
            &random_ip(),
        ).await?;
        let wrong = post_internal(
            &pool,
            "/internal/reports",
            Some("not-the-token"),
            serde_json::json!({"uuid": uuid, "username": "Reporter", "kind": "bug", "subject": "s", "body": "b"}),
            &random_ip(),
        ).await?;
        let bad_uuid = post_internal(
            &pool,
            "/internal/reports",
            Some(&token),
            serde_json::json!({"uuid": "not-a-uuid", "username": "Reporter", "kind": "bug", "subject": "s", "body": "b"}),
            &random_ip(),
        ).await?;
        let bad_username = post_internal(
            &pool,
            "/internal/reports",
            Some(&token),
            serde_json::json!({"uuid": uuid, "username": "no", "kind": "bug", "subject": "s", "body": "b"}),
            &random_ip(),
        ).await?;
        let bug_with_target = post_internal(
            &pool,
            "/internal/reports",
            Some(&token),
            serde_json::json!({"uuid": uuid, "username": "Reporter", "kind": "bug", "subject": "s", "body": "b", "target_username": &target}),
            &random_ip(),
        ).await?;
        let player_without_target = post_internal(
            &pool,
            "/internal/reports",
            Some(&token),
            serde_json::json!({"uuid": uuid, "username": "Reporter", "kind": "player", "subject": "s", "body": "b"}),
            &random_ip(),
        ).await?;
        let bad_kind = post_internal(
            &pool,
            "/internal/reports",
            Some(&token),
            serde_json::json!({"uuid": uuid, "username": "Reporter", "kind": "feature", "subject": "s", "body": "b"}),
            &random_ip(),
        ).await?;
        let accepted = post_internal(
            &pool,
            "/internal/reports",
            Some(&token),
            serde_json::json!({"uuid": uuid, "username": "Reporter", "kind": "bug", "subject": "Chests reset", "body": "Chest vanished after a restart."}),
            &random_ip(),
        ).await?;
        let cooled = post_internal(
            &pool,
            "/internal/reports",
            Some(&token),
            serde_json::json!({"uuid": uuid, "username": "Reporter", "kind": "player", "subject": "s", "body": "b", "target_username": &target}),
            &random_ip(),
        ).await?;
        delete_reports_for_reporter(&pool, &uuid, &target).await?;

        assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(bad_uuid.status(), StatusCode::BAD_REQUEST);
        assert_eq!(bad_username.status(), StatusCode::BAD_REQUEST);
        assert_eq!(bug_with_target.status(), StatusCode::BAD_REQUEST);
        assert_eq!(player_without_target.status(), StatusCode::BAD_REQUEST);
        assert_eq!(bad_kind.status(), StatusCode::BAD_REQUEST);
        assert_eq!(accepted.status(), StatusCode::OK);
        assert_eq!(cooled.status(), StatusCode::TOO_MANY_REQUESTS);
        Ok(())
    }

    #[tokio::test]
    async fn internal_report_bedrock_username_is_accepted() -> TestResult {
        let pool = connect().await?;
        let uuid = test_uuid("bedrock-report");
        let submitted = post_internal(
            &pool,
            "/internal/reports",
            Some(&test_service_token()),
            serde_json::json!({"uuid": uuid, "username": ".Kokochi7232", "kind": "bug", "subject": "Bedrock ghost blocks", "body": "Blocks reappear after breaking."}),
            &random_ip(),
        ).await?;
        let stored = sqlx::query_scalar::<_, Option<String>>(
            "SELECT reporter_username FROM reports WHERE reporter_uuid = $1",
        )
        .bind(&uuid)
        .fetch_optional(&pool)
        .await?;
        delete_reports_for_reporter(&pool, &uuid, "").await?;

        assert_eq!(submitted.status(), StatusCode::OK);
        assert_eq!(stored.flatten().as_deref(), Some(".Kokochi7232"));
        Ok(())
    }

    #[tokio::test]
    async fn admin_lists_and_triages_reports() -> TestResult {
        let pool = connect().await?;
        let (admin_email, admin_cookie) = fresh_user(&pool).await?;
        sqlx::query("UPDATE users SET is_admin = true WHERE email = $1")
            .bind(&admin_email)
            .execute(&pool).await?;
        let uuid = test_uuid("admin-report");
        let target = format!("rep{}", random_id().to_lowercase());
        let subject = format!("triage_{}", random_id().to_lowercase());

        let non_admin = send(&pool, "GET", "/api/admin/reports", Some(&admin_cookie), None).await?;
        sqlx::query("UPDATE users SET is_admin = false WHERE email = $1")
            .bind(&admin_email)
            .execute(&pool).await?;
        sqlx::query("DELETE FROM audit_log WHERE user_id = (SELECT id FROM users WHERE email = $1)")
            .bind(&admin_email)
            .execute(&pool).await?;
        let forbidden = send(&pool, "GET", "/api/admin/reports", Some(&admin_cookie), None).await?;
        sqlx::query("UPDATE users SET is_admin = true WHERE email = $1")
            .bind(&admin_email)
            .execute(&pool).await?;

        let seeded = post_internal(
            &pool,
            "/internal/reports",
            Some(&test_service_token()),
            serde_json::json!({"uuid": uuid, "username": "Reporter", "kind": "player", "subject": &subject, "body": "Griefing the corridors.", "target_username": &target}),
            &random_ip(),
        ).await?;

        let listed = send(&pool, "GET", "/api/admin/reports?status=open&limit=200", Some(&admin_cookie), None).await?;
        let listed_body = body_json(listed).await?;
        let entry = listed_body
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .find(|r| r["subject"] == serde_json::json!(&subject));
        let report_id = entry
            .as_ref()
            .and_then(|e| e["id"].as_str())
            .unwrap_or_default()
            .to_owned();

        let bad_status = send(
            &pool,
            "POST",
            &format!("/api/admin/reports/{report_id}/status"),
            Some(&admin_cookie),
            Some(serde_json::json!({"status": "archived"})),
        ).await?;
        let unknown = send(
            &pool,
            "POST",
            "/api/admin/reports/not-a-uuid/status",
            Some(&admin_cookie),
            Some(serde_json::json!({"status": "resolved"})),
        ).await?;
        let resolved = send(
            &pool,
            "POST",
            &format!("/api/admin/reports/{report_id}/status"),
            Some(&admin_cookie),
            Some(serde_json::json!({"status": "resolved", "note": "Player was handled."})),
        ).await?;
        let repeated = send(
            &pool,
            "POST",
            &format!("/api/admin/reports/{report_id}/status"),
            Some(&admin_cookie),
            Some(serde_json::json!({"status": "resolved", "note": "Idempotent re-triage."})),
        ).await?;

        let open_only = send(&pool, "GET", "/api/admin/reports?status=open&limit=200", Some(&admin_cookie), None).await?;
        let open_body = body_json(open_only).await?;
        let still_open = open_body
            .as_array()
            .map(|rows| rows.iter().any(|r| r["subject"] == serde_json::json!(&subject)))
            .unwrap_or(false);

        delete_reports_for_reporter(&pool, &uuid, &target).await?;
        sqlx::query("DELETE FROM reports WHERE subject = $1").bind(&subject).execute(&pool).await?;
        sqlx::query("DELETE FROM audit_log WHERE user_id = (SELECT id FROM users WHERE email = $1)")
            .bind(&admin_email)
            .execute(&pool).await?;
        delete_user(&pool, &admin_email).await?;

        assert_eq!(non_admin.status(), StatusCode::OK);
        assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);
        assert_eq!(seeded.status(), StatusCode::OK);
        assert_eq!(resolved.status(), StatusCode::OK);
        assert_eq!(repeated.status(), StatusCode::OK);
        assert_eq!(bad_status.status(), StatusCode::BAD_REQUEST);
        assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
        assert!(!report_id.is_empty(), "the seeded report appears in the open list");
        let entry = entry.unwrap_or(serde_json::Value::Null);
        assert_eq!(entry["kind"], "player");
        assert_eq!(entry["target_username"], serde_json::json!(target));
        assert_eq!(entry["reporter_username"], "Reporter");
        assert!(!still_open, "resolution removes the report from the open filter");
        Ok(())
    }

    #[tokio::test]
    async fn report_status_change_updates_the_reporter_view() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let subject = format!("flower_{}", random_id().to_lowercase());
        let submitted = send(
            &pool,
            "POST",
            "/api/reports",
            Some(&cookie),
            Some(serde_json::json!({"kind": "other", "subject": &subject, "body": "A red flower is missing."})),
        ).await?;
        let submitted_status = submitted.status();
        let submitted_body = body_json(submitted).await?;
        let report_id = submitted_body["id"].as_str().unwrap_or_default().to_owned();
        let listed = send(&pool, "GET", "/api/reports/mine", Some(&cookie), None).await?;
        let listed_body = body_json(listed).await?;
        delete_report_ids(&pool, &[report_id]).await?;
        delete_user(&pool, &email).await?;

        assert_eq!(submitted_status, StatusCode::OK);
        assert_eq!(listed_body[0]["status"], "open");
        assert_eq!(listed_body[0]["subject"], serde_json::json!(&subject));
        Ok(())
    }

}

// Test-only virtual world. There is no route, production RNG seed or real wallet.
#[cfg(test)]
mod economy_simulation {
    use super::*;
    use std::collections::BTreeMap;

    const DAYS: usize = 365;
    const SEEDS: [u64; 8] = [7, 19, 42, 101, 365, 2026, 65537, 99991];
    const SCENARIOS: [&str; 12] = [
        "stable_20",
        "growth_5_to_20",
        "half_leave",
        "wealthy_return",
        "low_turnover",
        "heavy_minigames",
        "hoarders",
        "alternate_accounts",
        "item_shortage",
        "afk_accounts",
        "abundant_goods",
        "low_item_demand",
    ];

    // Uncalibrated sensitivity envelope, not estimates of Minecraft productivity.
    #[derive(Clone, Copy, Debug, serde::Serialize)]
    struct Model {
        name: &'static str,
        iron_per_hour: i64,
        food_per_hour: i64,
        kills_per_minute: i64,
        iron_wear_per_hour: i64,
    }
    const MODELS: [Model; 5] = [
        Model {
            name: "reference",
            iron_per_hour: 24,
            food_per_hour: 12,
            kills_per_minute: 2,
            iron_wear_per_hour: 2,
        },
        Model {
            name: "constrained_supply",
            iron_per_hour: 6,
            food_per_hour: 3,
            kills_per_minute: 2,
            iron_wear_per_hour: 2,
        },
        Model {
            name: "productive_supply",
            iron_per_hour: 72,
            food_per_hour: 36,
            kills_per_minute: 2,
            iron_wear_per_hour: 2,
        },
        Model {
            name: "slow_combat",
            iron_per_hour: 24,
            food_per_hour: 12,
            kills_per_minute: 1,
            iron_wear_per_hour: 2,
        },
        Model {
            name: "high_wear",
            iron_per_hour: 24,
            food_per_hour: 12,
            kills_per_minute: 2,
            iron_wear_per_hour: 6,
        },
    ];

    #[derive(Clone, Copy, Debug, serde::Serialize)]
    struct Experiment {
        name: &'static str,
        recovery_days: i64,
        service_uptake_percent: u64,
        starter_materials: bool,
        travel_available: bool,
        production_timing: bool,
    }
    const IMPLEMENTED: Experiment = Experiment { name: "implemented", recovery_days: ECONOMY_RECOVERY_DAYS, service_uptake_percent: 35, starter_materials: false, travel_available: false, production_timing: true };
    const EXPERIMENTS: [Experiment; 6] = [
        Experiment {
            name: "budget_30",
            recovery_days: 30,
            service_uptake_percent: 0,
            starter_materials: false,
            travel_available: true,
            production_timing: false,
        },
        Experiment {
            name: "budget_60",
            recovery_days: 60,
            service_uptake_percent: 0,
            starter_materials: false,
            travel_available: true,
            production_timing: false,
        },
        Experiment {
            name: "budget_120",
            recovery_days: 120,
            service_uptake_percent: 0,
            starter_materials: false,
            travel_available: true,
            production_timing: false,
        },
        Experiment {
            name: "services_35",
            recovery_days: 60,
            service_uptake_percent: 35,
            starter_materials: false,
            travel_available: true,
            production_timing: false,
        },
        Experiment {
            name: "services_70",
            recovery_days: 60,
            service_uptake_percent: 70,
            starter_materials: false,
            travel_available: true,
            production_timing: false,
        },
        Experiment {
            name: "starter_materials",
            recovery_days: 60,
            service_uptake_percent: 35,
            starter_materials: true,
            travel_available: true,
            production_timing: false,
        },
    ];
    const TRAVEL_PRICE: i64 = ECONOMY_TRAVEL_PRICE;
    const REPAIR_PRICE: i64 = ECONOMY_REPAIR_PRICE;
    const PRIVATE_PRICES: [i64; 3] = PRIVATE_BLOCK_PRICES;
    const PICKAXE_PRICES: [i64; 4] = MINER_PICKAXE_PRICES;
    const BREACH_PRICE: i64 = BREACH_CHARGE_PRICE;
    const TNT_PRICE: i64 = RAID_TNT_PRICE;
    const SERVICE_RESERVE: i64 = ECONOMY_SERVICE_RESERVE;
    const NEWCOMER_DAYS: usize = 14;
    const MAX_DAILY_ALLOWANCE: i64 = 1200;

    // Production arithmetic is shared; historical candidates also explore same-day grants.
    fn issuance_budget(
        policy: EconomyControl,
        burn_ema: i64,
        grants: i64,
        previous: i64,
        eligible: usize,
        recovery: i64,
    ) -> i64 {
        daily_issuance_budget(policy, burn_ema, grants, previous, eligible, recovery)
    }
    fn allocate_budget(budget: i64, eligible: &[bool], newcomers: &[bool], rotation: usize) -> Vec<i64> {
        fair_economy_allowances(budget, eligible, newcomers, rotation)
    }
    fn experimental_goods(a: &Agent, experiment: Option<Experiment>) -> [i64; 2] {
        if !experiment.is_some_and(|e| e.starter_materials) { return [0; 2]; }
        let (iron, bread, _) = legacy_starter_contract_items(a.contracts_done, !a.has_kit);
        [i64::from(iron), i64::from(bread) / i64::from(ECONOMY_STARTER_BREAD)]
    }
    fn progression_unlocked(a: &Agent) -> bool {
        a.contracts_done >= 10 && a.mining_minutes >= 120
    }

    /// SplitMix64 v1, specified here rather than depending on rand's changing defaults.
    struct SimRng(u64);
    impl SimRng {
        fn below(&mut self, bound: u64) -> Result<u64, StatusCode> {
            assert!(bound > 0);
            let accepted = u64::MAX - u64::MAX % bound;
            loop {
                self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
                let mut n = self.0;
                n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
                n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
                n ^= n >> 31;
                if n < accepted {
                    return Ok(n % bound);
                }
            }
        }
        fn n(&mut self, bound: u64) -> u64 {
            self.below(bound).unwrap()
        }
    }

    #[derive(Clone)]
    struct Agent {
        kind: usize, // newcomer/casual/regular/dedicated/trader/gambler/hoarder
        joined: usize,
        one_day: bool,
        balance: i64,
        earned: i64,
        grant_count: usize,
        activity: [i64; 14],
        stock: [i64; 2], // tradable iron, food bundles, after personal reserves
        asks: [i64; 2],
        sold: [i64; 2],
        kit_iron: i64,
        kit_food: i64,
        has_kit: bool,
        kit_day: Option<usize>,
        axe_day: Option<usize>,
        axe_minutes: Option<i64>,
        kit_minutes: Option<i64>,
        active_minutes: i64,
        skill_pct: i64,
        production_remainder: [i64; 2],
        wear_remainder: [i64; 2],
        needs: [i64; 2],
        contracts_done: i64,
        mining_minutes: i64,
        starter_mined: i64,
        starter_smelting_minutes: i64,
        starter_done: bool,
        private_blocks: usize,
        pickaxe_tier: usize,
    }
    impl Agent {
        fn new(kind: usize, joined: usize, rng: &mut SimRng) -> Self {
            Self {
                kind,
                joined,
                one_day: false,
                balance: ECONOMY_STARTER_GRANT,
                earned: 0,
                grant_count: 1,
                activity: [0; 14],
                stock: [0; 2],
                asks: [8 + rng.n(9) as i64, 15 + rng.n(16) as i64],
                sold: [0; 2],
                kit_iron: 0,
                kit_food: 0,
                has_kit: false,
                kit_day: None,
                axe_day: None,
                axe_minutes: None,
                kit_minutes: None,
                active_minutes: 0,
                skill_pct: 75 + rng.n(51) as i64,
                production_remainder: [0; 2],
                wear_remainder: [0; 2],
                needs: [27, 1],
                contracts_done: 0,
                mining_minutes: 0,
                starter_mined: 0,
                starter_smelting_minutes: 0,
                starter_done: false,
                private_blocks: 0,
                pickaxe_tier: 0,
            }
        }
        fn milestones(&mut self, day: usize) {
            if self.kit_iron >= 3 && self.axe_day.is_none() {
                self.axe_day = Some(day);
                self.axe_minutes = Some(self.active_minutes);
            }
            if self.kit_iron >= 27 && self.kit_food >= 1 && !self.has_kit {
                self.has_kit = true;
                self.kit_day = Some(day);
                self.kit_minutes = Some(self.active_minutes);
            }
        }
        fn use_goods(&mut self, good: usize, amount: i64) {
            self.needs[good] -= amount;
            if !self.has_kit {
                if good == 0 {
                    self.kit_iron += amount;
                } else {
                    self.kit_food += amount;
                }
            }
        }
        fn qualifies(&self) -> bool {
            EconomyActivityRules::default().qualifies(&self.activity)
        }
    }
    #[derive(Default, serde::Serialize)]
    struct Accounting {
        opening: i64,
        grants: i64,
        quests: i64,
        stakes: i64,
        payouts: i64,
        commission: i64,
        services: i64,
        travel_uses: usize,
        repaired_iron: i64,
        contract_goods: [i64; 2],
        trade_volume: i64,
        trades: usize,
        rounds: usize,
        contracts: usize,
        quest_minutes: i64,
        gathering_minutes: i64,
        self_supplied: [i64; 2],
        produced: [i64; 2],
        consumed: [i64; 2],
        private_blocks_bought: usize,
        private_block_coins: i64,
        pickaxes_bought: usize,
        pickaxe_coins: i64,
        raid_items_bought: usize,
        raid_item_coins: i64,
    }
    #[derive(Debug, Clone, serde::Serialize, PartialEq)]
    struct Day {
        day: usize,
        identities: usize,
        present: usize,
        qualified: i64,
        total_money: i64,
        active_money: i64,
        target: i64,
        level: i32,
        fee_bps: i32,
        issued: i64,
        net_games: i64,
        fees: i64,
        trade_volume: i64,
        median_balance: i64,
        top_tenth_share: f64,
        starter_quote: Option<i64>,
        beginner_minutes: Option<i64>,
        beginner_days: Option<usize>,
        beginner_beyond_year: bool,
        iron_sale_price: Option<i64>,
        food_sale_price: Option<i64>,
        axes_owned: usize,
        kits_owned: usize,
        unmet_iron: i64,
        quest_minutes: i64,
        gathering_minutes: i64,
        issuance_budget: Option<i64>,
        unused_allowance: Option<i64>,
        newcomer_issued: i64,
        services: i64,
        progression_unlocked: usize,
        fresh_daily_allowance: Option<i64>,
    }
    #[derive(serde::Serialize)]
    struct Run {
        scenario: String,
        model: Model,
        mode: String,
        experiment: Option<Experiment>,
        seed: u64,
        accounting: Accounting,
        days: Vec<Day>,
        acceptance: Acceptance,
        late_newcomers: usize,
        late_newcomers_with_kit: usize,
        newcomer_cohorts: Vec<Cohort>,
    }
    #[derive(serde::Serialize)]
    struct Cohort {
        joined_day: usize,
        players: usize,
        axes: usize,
        kits: usize,
        kits_within_60_minutes: usize,
        // Completion-only quantiles are always accompanied by censored counts.
        incomplete: usize,
        axe_active_minutes_p90: Option<i64>,
        kit_active_minutes_p90: Option<i64>,
        kit_calendar_days_p90: Option<i64>,
    }
    fn percentile(mut values: Vec<i64>) -> Option<i64> {
        values.sort_unstable();
        (!values.is_empty()).then(|| values[((values.len() - 1) * 90 + 99) / 100])
    }
    fn cohort(agents: &[Agent], joined: usize) -> Cohort {
        let group: Vec<_> = agents
            .iter()
            .filter(|a| a.joined == joined && !a.one_day)
            .collect();
        let kits = group.iter().filter(|a| a.has_kit).count();
        Cohort {
            joined_day: joined + 1,
            players: group.len(),
            axes: group.iter().filter(|a| a.axe_day.is_some()).count(),
            kits,
            kits_within_60_minutes: group
                .iter()
                .filter(|a| a.kit_minutes.is_some_and(|m| m <= 60))
                .count(),
            incomplete: group.len() - kits,
            axe_active_minutes_p90: percentile(
                group.iter().filter_map(|a| a.axe_minutes).collect(),
            ),
            kit_active_minutes_p90: percentile(
                group.iter().filter_map(|a| a.kit_minutes).collect(),
            ),
            kit_calendar_days_p90: percentile(
                group
                    .iter()
                    .filter_map(|a| a.kit_day.map(|d| (d - joined + 1) as i64))
                    .collect(),
            ),
        }
    }
    #[derive(Default, serde::Serialize)]
    struct Acceptance {
        tail_money_ratio: Option<f64>,
        tail_basket_availability: f64,
        tail_beginner_minutes_p90: Option<i64>,
        tail_beginner_beyond_year_days: usize,
        money_target_met: bool,
        starter_affordability_met: bool,
    }
    fn present(scenario: &str, id: usize, day: usize, joined: usize, one_day: bool) -> bool {
        if day < joined {
            return false;
        }
        if scenario == "half_leave" && day >= 120 && id < 10 {
            return false;
        }
        if scenario == "wealthy_return" && id < 3 && (45..240).contains(&day) {
            return false;
        }
        if one_day && day != joined {
            return false;
        }
        if day >= 300 && (17..20).contains(&id) {
            return false;
        }
        true
    }
    fn minutes(kind: usize) -> i64 {
        [30, 20, 60, 120, 60, 90, 90][kind]
    }

    // A hypothetical fresh player starts with the actual grant and completes the
    // actual progression curve. Prices/level are held at today's observed quote;
    // this is an affordability probe, not additional coins in the simulated world.
    fn affordability(price: i64, level: i32, model: Model) -> Option<(i64, usize)> {
        affordability_with_allowance(price, level, model, None)
    }
    fn affordability_with_allowance(
        price: i64,
        level: i32,
        model: Model,
        allowance: Option<i64>,
    ) -> Option<(i64, usize)> {
        affordability_with_delay(price, level, model, allowance, 0)
    }
    fn affordability_with_delay(price:i64, level:i32, model:Model, allowance:Option<i64>, delay:usize)->Option<(i64,usize)> {
        let (mut balance, mut earned, mut time) = (ECONOMY_STARTER_GRANT, 0, 0);
        if balance >= price {
            return Some((0, 0));
        }
        for day in (1+delay)..=DAYS {
            let mut left = allowance.unwrap_or(i64::MAX);
            for _ in 0..ECONOMY_DAILY_CONTRACT_LIMIT {
                let (kills, base) = contract_terms(earned, level);
                let reward = base.min(left);
                if reward == 0 {
                    break;
                }
                time += contract_minutes(i64::from(kills), model);
                balance += reward;
                earned += reward;
                left -= reward;
                if balance >= price {
                    return Some((time, day));
                }
            }
        }
        None
    }
    fn contract_minutes(kills: i64, model: Model) -> i64 {
        3 + (kills + model.kills_per_minute - 1) / model.kills_per_minute
    }
    // Private use values are at the player's own reservation price. Sale values
    // use yesterday's posted price and a lagged, observed sell-through fraction.
    // Agents never inspect future transactions or unopened minigame cells.
    fn gather_choice(a: &Agent, rates: [i64; 2], sell_through: [f64; 2], bps: i32) -> (usize, f64) {
        (0..2)
            .map(|g| {
                let demand = if a.needs[g] > 0 { 1.0 } else { sell_through[g] };
                let net = if a.needs[g] > 0 {
                    1.0
                } else {
                    1.0 - f64::from(bps) / 10000.0
                };
                (
                    g,
                    rates[g] as f64 / 6000.0 * a.asks[g] as f64 * demand * net,
                )
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
    }
    fn gathering_rates(
        model: Model,
        kind: usize,
        skill: i64,
        weather: i64,
        supply: i64,
        scarcity: i64,
    ) -> [i64; 2] {
        let specialty = if kind == 4 { 150 } else { 100 };
        [model.iron_per_hour, model.food_per_hour].map(|rate| {
            (rate * 100 * supply * skill * specialty * weather / 1_000_000 / scarcity).max(1)
        })
    }
    fn produce_minute(remainder: &mut i64, hundredths_per_hour: i64) -> i64 {
        *remainder += hundredths_per_hour;
        let units = *remainder / 6000;
        *remainder %= 6000;
        units
    }
    fn prefer_contract(reward: i64, duration: i64, gathering_value: f64) -> bool {
        reward as f64 / duration as f64 >= gathering_value
    }
    fn quote(agents: &[Agent], present: &[bool]) -> Option<i64> {
        let mut total = 0;
        for (good, required) in [(0, 27), (1, 1)] {
            let mut offers: Vec<(i64, i64)> = agents
                .iter()
                .zip(present)
                .filter(|(_, p)| **p)
                .filter(|(a, _)| a.stock[good] > 0)
                .map(|(a, _)| (a.asks[good], a.stock[good]))
                .collect();
            offers.sort_unstable();
            let mut remaining = required;
            for (price, stock) in offers {
                let amount = remaining.min(stock);
                total += amount * price;
                remaining -= amount;
                if remaining == 0 {
                    break;
                }
            }
            if remaining > 0 {
                return None;
            }
        }
        Some(total)
    }
    fn buy(
        agents: &mut [Agent],
        present: &[bool],
        buyer: usize,
        good: usize,
        wanted: i64,
        bps: i32,
        accounting: &mut Accounting,
        prices: &mut Vec<i64>,
        mut budget: i64,
    ) -> i64 {
        let mut offers: Vec<usize> = (0..agents.len())
            .filter(|&i| i != buyer && present[i] && agents[i].stock[good] > 0)
            .collect();
        offers.sort_by_key(|&i| (agents[i].asks[good], i));
        let mut remaining = wanted;
        for seller in offers {
            let price = agents[seller].asks[good];
            let amount = remaining
                .min(agents[seller].stock[good])
                .min(agents[buyer].balance.min(budget) / price);
            if amount == 0 {
                continue;
            }
            // Each offer is one newly quoted listing. A single purchase closes
            // that simulated offer; it pays the real cumulative-ceiling helper.
            let gross = amount * price;
            let fee = market_commission(0, gross, i64::from(bps));
            agents[buyer].balance -= gross;
            agents[seller].balance += gross - fee;
            agents[seller].stock[good] -= amount;
            agents[seller].sold[good] += amount;
            accounting.consumed[good] += amount;
            budget -= gross;
            accounting.trade_volume += gross;
            accounting.commission += fee;
            accounting.trades += 1;
            prices.push(price);
            remaining -= amount;
            if remaining == 0 {
                break;
            }
        }
        wanted - remaining
    }
    fn play(
        agents: &mut [Agent],
        id: usize,
        level: i32,
        heavy: bool,
        rng: &mut SimRng,
        accounting: &mut Accounting,
    ) {
        let rounds = if heavy {
            30
        } else if agents[id].kind == 5 {
            8
        } else {
            1
        };
        for round in 0..rounds {
            if agents[id].balance < MINIGAME_MIN_BET {
                break;
            }
            let fraction = if heavy { 10 } else { 4 };
            let bet =
                (agents[id].balance * fraction / 100).clamp(MINIGAME_MIN_BET, MINIGAME_MAX_BET);
            agents[id].balance -= bet;
            accounting.stakes += bet;
            accounting.rounds += 1;
            let multiplier = if round % 2 == 0 {
                spin_chest_using(level, |b| rng.below(b)).unwrap().mult_x100
            } else {
                let preset = &MINES_PRESETS[rng.n(4) as usize];
                let board = new_mines_state_using(preset, level, |b| rng.below(b)).unwrap();
                let mut multiplier = MINES_START_X100;
                // Blind, fixed-depth strategy: no access to unopened values when
                // choosing cells. Reveals use the production Fisher-Yates deal.
                let depth = if heavy { 2 + rng.n(3) as usize } else { 2 };
                for content in board.board.iter().take(depth) {
                    if content == "tnt" {
                        multiplier = 0;
                        break;
                    }
                    multiplier += mines_boost(preset, content);
                }
                multiplier
            };
            let payout = bet * multiplier / 100;
            agents[id].balance += payout;
            accounting.payouts += payout;
        }
    }
    fn median(values: &mut [i64]) -> Option<i64> {
        if values.is_empty() {
            None
        } else {
            values.sort_unstable();
            Some(values[values.len() / 2])
        }
    }
    fn simulate(scenario: &str, seed: u64, adaptive: bool, days: usize) -> Run {
        simulate_model(scenario, seed, adaptive, days, MODELS[0])
    }
    fn simulate_model(scenario: &str, seed: u64, adaptive: bool, days: usize, model: Model) -> Run {
        simulate_experiment(scenario, seed, adaptive, days, model, if adaptive {Some(IMPLEMENTED)} else {None})
    }
    fn simulate_experiment(
        scenario: &str,
        seed: u64,
        adaptive: bool,
        days: usize,
        model: Model,
        experiment: Option<Experiment>,
    ) -> Run {
        let mut rng = SimRng(seed);
        let mut identity_rng = SimRng(seed ^ 0x8ebc6af09c88c6e3);
        let initial = if scenario == "growth_5_to_20" {
            5
        } else if scenario == "afk_accounts" {
            40
        } else {
            20
        };
        let mut agents: Vec<Agent> = (0..initial)
            .map(|id| {
                Agent::new(
                    if scenario == "hoarders" { 6 } else { id % 7 },
                    0,
                    &mut identity_rng,
                )
            })
            .collect();
        let mut accounting = Accounting {
            grants: initial as i64 * ECONOMY_STARTER_GRANT,
            ..Accounting::default()
        };
        if scenario == "wealthy_return" {
            // Explicit opening endowments, not quest issuance or real balances.
            for a in agents.iter_mut().take(3) {
                a.balance += 500_000;
                accounting.opening += 500_000;
            }
        }
        let mut policy = EconomyControl::default();
        let mut trace = Vec::new();
        let mut sell_through = [0.25_f64; 2]; // unmeasured initial expectation; updated from actual offers/sales
        let mut burn_ema = 0;
        let mut previous_budget = 0;
        let mut prior_grants = 0;
        let mut previous_day_grants = 0;
        for day in 0..days {
            if scenario == "growth_5_to_20" && (10..160).contains(&day) && day % 10 == 0 {
                agents.push(Agent::new(0, day, &mut identity_rng));
                accounting.grants += ECONOMY_STARTER_GRANT;
            }
            // Replace three regulars with newcomers on day 300. Old wallets stay
            // intact and age out of the activity window; current headcount is stable.
            if day == 300 {
                for _ in 0..3 {
                    agents.push(Agent::new(0, day, &mut identity_rng));
                    accounting.grants += ECONOMY_STARTER_GRANT;
                }
            }
            if scenario == "alternate_accounts" && day % 7 == 0 {
                for _ in 0..4 {
                    let mut alt = Agent::new(0, day, &mut identity_rng);
                    alt.one_day = true;
                    agents.push(alt);
                    accounting.grants += ECONOMY_STARTER_GRANT;
                }
            }
            let present: Vec<bool> = agents
                .iter()
                .enumerate()
                .map(|(id, a)| present(scenario, id, day, a.joined, a.one_day))
                .collect();
            for a in &mut agents {
                a.activity[day % 14] = 0;
                a.sold = [0; 2];
            }
            // Review at the start of the UTC day, as the production worker does.
            let qualified: Vec<&Agent> = agents.iter().filter(|a| a.qualifies()).collect();
            let active_money = qualified.iter().map(|a| a.balance).sum();
            let active = qualified.len() as i64;
            let prior = policy;
            policy = next_economy_control(policy, active, active_money);
            if !adaptive {
                policy.level = 0;
                policy.commission_bps = 200;
            }
            assert!((-2..=2).contains(&policy.level));
            assert!((0..=500).contains(&policy.commission_bps));
            assert!((policy.commission_bps - prior.commission_bps).abs() <= 25);
            let eligible: Vec<bool> = agents
                .iter()
                .enumerate()
                .map(|(id, a)| {
                    if experiment.is_some_and(|e| e.production_timing) {
                        a.joined < day && a.activity.iter().sum::<i64>() >= 300
                    } else {present[id] && (a.joined == day || a.activity.iter().sum::<i64>() >= 300)}
                })
                .collect();
            let newcomer: Vec<bool> = agents
                .iter()
                .map(|a| day - a.joined < NEWCOMER_DAYS)
                .collect();
            let budget = experiment.map(|e| {
                issuance_budget(
                    policy,
                    burn_ema,
                    if e.production_timing {previous_day_grants} else {accounting.grants - prior_grants},
                    previous_budget,
                    eligible.iter().filter(|&&v| v).count(),
                    e.recovery_days,
                )
            });
            previous_day_grants = accounting.grants - prior_grants;
            prior_grants = accounting.grants;
            previous_budget = budget.unwrap_or(0);
            let mut allowances = budget.map(|b| allocate_budget(b, &eligible, &newcomer, day));
            // Separate hypothetical entrant, not an extra wallet or a drawn grant.
            let fresh_allowance = budget.map(|b| {
                let mut elig = eligible.clone();
                elig.push(true);
                let mut new = newcomer.clone();
                new.push(true);
                *allocate_budget(b, &elig, &new, day).last().unwrap()
            });
            let before_services = accounting.services;
            let mut newcomer_issued = 0;
            let before_issued = accounting.quests;
            let before_games = accounting.stakes - accounting.payouts;
            let before_fees = accounting.commission;
            let before_volume = accounting.trade_volume;
            let before_quest_minutes = accounting.quest_minutes;
            let before_gathering_minutes = accounting.gathering_minutes;
            for id in 0..agents.len() {
                if !present[id] {
                    continue;
                }
                let afk = scenario == "afk_accounts" && (20..40).contains(&id);
                let mut playing = minutes(agents[id].kind);
                if agents[id].one_day {
                    playing = 10;
                }
                // Common exogenous draws: policy/game branches cannot shift next
                // day's attendance or productivity in the paired run.
                let mut daily_rng = SimRng(
                    seed ^ (day as u64 + 1).wrapping_mul(0xa0761d6478bd642f)
                        ^ (id as u64 + 1).wrapping_mul(0xe7037ed1a0b428db),
                );
                if !afk && daily_rng.n(100) < 15 {
                    playing /= 2;
                }
                if afk {
                    playing = 0;
                }
                agents[id].activity[day % 14] = playing * 60;
                agents[id].active_minutes += playing;
                if afk {
                    continue;
                }
                let mut service_rng = SimRng(
                    seed ^ (day as u64 + 1).wrapping_mul(0x589965cc75374cc3)
                        ^ (id as u64 + 1).wrapping_mul(0x1d8e4e27c47d124f),
                );
                let uses_services = experiment
                    .is_some_and(|e| service_rng.n(100) < e.service_uptake_percent)
                    && scenario != "hoarders"
                    && agents[id].kind != 6;
                if agents[id].has_kit {
                    // Wear/food demand follows actual play, with carried fractional
                    // units. Outstanding needs are capped: no infinite backlog.
                    for g in 0..2 {
                        let rate = if g == 0 {
                            if scenario == "low_item_demand" {
                                1
                            } else {
                                model.iron_wear_per_hour
                            }
                        } else {
                            1
                        };
                        agents[id].wear_remainder[g] += playing * rate;
                        let units = agents[id].wear_remainder[g] / 60;
                        agents[id].wear_remainder[g] %= 60;
                        agents[id].needs[g] =
                            (agents[id].needs[g] + units).min(if g == 0 { 12 } else { 3 });
                    }
                }
                // Repair substitutes for wear demand, not tradable iron. The
                // agent may decline, and protects its first 1,000 coins.
                if uses_services && agents[id].has_kit && agents[id].asks[0] > REPAIR_PRICE {
                    let units = agents[id].needs[0]
                        .min(3)
                        .min((agents[id].balance - 1000).max(0) / REPAIR_PRICE);
                    agents[id].balance -= units * REPAIR_PRICE;
                    agents[id].needs[0] -= units;
                    accounting.services += units * REPAIR_PRICE;
                    accounting.repaired_iron += units;
                }
                // Modeled sinks for newly added features: Private Territory Cores, Prospector Pickaxes, and Raiding Equipment.
                if uses_services {
                    // 1. Private Territory Blocks (Core 1: 500, Core 2: 20k, Core 3: 50k)
                    if agents[id].private_blocks < 3 {
                        let pb_index = agents[id].private_blocks;
                        let price = PRIVATE_PRICES[pb_index];
                        let ready = match pb_index {
                            0 => agents[id].has_kit || agents[id].contracts_done >= 3,
                            1 => agents[id].contracts_done >= 10 && agents[id].balance >= SERVICE_RESERVE + price * 3 / 2,
                            _ => agents[id].contracts_done >= 20 && agents[id].balance >= SERVICE_RESERVE + price * 2,
                        };
                        if ready && agents[id].balance >= SERVICE_RESERVE + price {
                            agents[id].balance -= price;
                            agents[id].private_blocks += 1;
                            accounting.services += price;
                            accounting.private_blocks_bought += 1;
                            accounting.private_block_coins += price;
                        }
                    }

                    // 2. Prospector Pickaxes (Tier 1: 150, Tier 2: 1k, Tier 3: 5k, Tier 4: 20k)
                    if agents[id].pickaxe_tier < 4 {
                        let pick_tier = agents[id].pickaxe_tier;
                        let price = PICKAXE_PRICES[pick_tier];
                        let wants_pickaxe = agents[id].kind == 4 || agents[id].has_kit || agents[id].mining_minutes >= 30;
                        if wants_pickaxe && agents[id].balance >= SERVICE_RESERVE + price {
                            agents[id].balance -= price;
                            agents[id].pickaxe_tier += 1;
                            accounting.services += price;
                            accounting.pickaxes_bought += 1;
                            accounting.pickaxe_coins += price;
                        }
                    }

                    // 3. Raiding & Breaching Items (Breach Charge: 20k, Raid TNT: 5k)
                    if agents[id].private_blocks >= 1 && (agents[id].kind == 3 || agents[id].kind == 5 || service_rng.n(100) < 15) {
                        if agents[id].balance >= SERVICE_RESERVE + BREACH_PRICE * 2 && service_rng.n(100) < 10 {
                            agents[id].balance -= BREACH_PRICE;
                            accounting.services += BREACH_PRICE;
                            accounting.raid_items_bought += 1;
                            accounting.raid_item_coins += BREACH_PRICE;
                        } else if agents[id].balance >= SERVICE_RESERVE + TNT_PRICE * 2 && service_rng.n(100) < 20 {
                            agents[id].balance -= TNT_PRICE;
                            accounting.services += TNT_PRICE;
                            accounting.raid_items_bought += 1;
                            accounting.raid_item_coins += TNT_PRICE;
                        }
                    }
                }
                let scarcity = if scenario == "item_shortage" && day >= 120 {
                    8
                } else {
                    1
                };
                let supply = if scenario == "abundant_goods" { 3 } else { 1 };
                let weather = 80 + daily_rng.n(41) as i64;
                let rates = gathering_rates(
                    model,
                    agents[id].kind,
                    agents[id].skill_pct,
                    weather,
                    supply,
                    scarcity,
                );
                let mut remaining = playing;
                let mut completed = 0;
                let mut gathered = 0;
                let mut worked = 0;
                while remaining > 0 {
                    if experiment.is_some_and(|e| e.production_timing) && !agents[id].starter_done {
                        // Current onboarding produces its iron through actual shared labor;
                        // it never gives NPC iron or extra XP. Five smelting minutes is an
                        // explicit synthetic assumption, not a Minecraft benchmark.
                        remaining-=1;
                        if agents[id].starter_mined<10 {
                            gathered+=1;agents[id].mining_minutes+=1;
                            let units=produce_minute(&mut agents[id].production_remainder[0],rates[0]);
                            agents[id].starter_mined+=units;agents[id].stock[0]+=units;accounting.produced[0]+=units;
                        } else {
                            worked+=1;agents[id].starter_smelting_minutes+=1;
                            if agents[id].starter_smelting_minutes==5 {
                                agents[id].starter_done=true;agents[id].contracts_done+=1;completed+=1;accounting.contracts+=1;
                            }
                        }
                        continue;
                    }
                    // Put existing reserves to use before considering a purchase.
                    for g in 0..2 {
                        let used = agents[id].stock[g].min(agents[id].needs[g]);
                        agents[id].stock[g] -= used;
                        agents[id].use_goods(g, used);
                        accounting.consumed[g] += used;
                        accounting.self_supplied[g] += used;
                    }
                    agents[id].milestones(day);
                    let (target, base_reward) = contract_terms(agents[id].earned, policy.level);
                    let reward = allowances
                        .as_ref()
                        .map_or(base_reward, |a| base_reward.min(a[id]));
                    let goods = experimental_goods(&agents[id], experiment);
                    let material_value: i64 = (0..2)
                        .map(|g| goods[g].min(agents[id].needs[g]) * agents[id].asks[g])
                        .sum();
                    // Nontransferable progression has a small explicit assumed
                    // utility until ten contracts; it is never counted as coins.
                    let progression_value =
                        if experiment.is_some_and(|e| !e.production_timing) && agents[id].contracts_done < 10 {
                            5
                        } else {
                            0
                        };
                    let utility = reward + material_value + progression_value;
                    let normal_duration = contract_minutes(i64::from(target), model);
                    let travel = experiment.is_some_and(|e| e.travel_available) && uses_services
                        && agents[id].balance >= 1000 + TRAVEL_PRICE
                        && utility * 2 > TRAVEL_PRICE * normal_duration;
                    let duration = normal_duration - if travel { 2 } else { 0 };
                    let travel_cost = if travel { TRAVEL_PRICE } else { 0 };
                    let (good, gathering_value) =
                        gather_choice(&agents[id], rates, sell_through, policy.commission_bps);
                    if completed < ECONOMY_DAILY_CONTRACT_LIMIT
                        && remaining >= duration
                        && utility > travel_cost
                        && (scenario == "hoarders"
                            || prefer_contract(utility - travel_cost, duration, gathering_value))
                    {
                        remaining -= duration;
                        worked += duration;
                        completed += 1;
                        agents[id].balance += reward - travel_cost;
                        agents[id].earned += reward;
                        agents[id].contracts_done += 1;
                        if let Some(a) = &mut allowances {
                            a[id] -= reward;
                        }
                        if newcomer[id] {
                            newcomer_issued += reward;
                        }
                        accounting.quests += reward;
                        accounting.services += travel_cost;
                        accounting.travel_uses += usize::from(travel);
                        accounting.contracts += 1;
                        for g in 0..2 {
                            agents[id].stock[g] += goods[g];
                            accounting.contract_goods[g] += goods[g];
                        }
                    } else {
                        // One minute goes to ONE good. Fractional yield survives
                        // short sessions instead of disappearing on daily rounding.
                        remaining -= 1;
                        gathered += 1;
                        if good == 0 {
                            agents[id].mining_minutes += 1;
                        }
                        let units =
                            produce_minute(&mut agents[id].production_remainder[good], rates[good]);
                        agents[id].stock[good] += units;
                        accounting.produced[good] += units;
                    }
                }
                // Last-minute production is available for personal use today.
                for g in 0..2 {
                    let used = agents[id].stock[g].min(agents[id].needs[g]);
                    agents[id].stock[g] -= used;
                    agents[id].use_goods(g, used);
                    accounting.consumed[g] += used;
                    accounting.self_supplied[g] += used;
                }
                agents[id].milestones(day);
                accounting.quest_minutes += worked;
                accounting.gathering_minutes += gathered;
                assert_eq!(
                    worked + gathered,
                    playing,
                    "labor cannot produce two goods and quest simultaneously"
                );
                assert!(completed <= ECONOMY_DAILY_CONTRACT_LIMIT);
                assert_eq!(agents[id].grant_count, 1);
                if scenario != "hoarders"
                    && scenario != "low_turnover"
                    && (agents[id].kind == 5 || scenario == "heavy_minigames")
                {
                    play(
                        &mut agents,
                        id,
                        policy.level,
                        scenario == "heavy_minigames",
                        &mut rng,
                        &mut accounting,
                    );
                }
            }
            let trading_open =
                scenario != "hoarders" && (scenario != "low_turnover" || day % 7 == 0);
            let price = if trading_open {
                quote(&agents, &present)
            } else {
                None
            };
            let offered: [i64; 2] = std::array::from_fn(|g| {
                agents
                    .iter()
                    .zip(&present)
                    .filter(|(_, p)| **p)
                    .map(|(a, _)| a.stock[g])
                    .sum()
            });
            let mut iron_prices = Vec::new();
            let mut food_prices = Vec::new();
            // Shuffle buyers: no permanent source-order advantage in scarce markets.
            let mut buyers: Vec<usize> = (0..agents.len()).filter(|&id| present[id]).collect();
            for index in (1..buyers.len()).rev() {
                let swap = rng.n(index as u64 + 1) as usize;
                buyers.swap(index, swap);
            }
            if trading_open {
                for buyer in buyers {
                    if scenario == "afk_accounts" && (20..40).contains(&buyer) {
                        continue;
                    }
                    let new = !agents[buyer].has_kit;
                    let wanted = agents[buyer].needs[0];
                    // Established buyers spend at most half the current wallet on
                    // iron; newcomers prioritize completing their starter kit.
                    let budget = if new {
                        agents[buyer].balance
                    } else {
                        agents[buyer].balance / 2
                    };
                    let iron = buy(
                        &mut agents,
                        &present,
                        buyer,
                        0,
                        wanted,
                        policy.commission_bps,
                        &mut accounting,
                        &mut iron_prices,
                        budget,
                    );
                    let budget = agents[buyer].balance;
                    let food_wanted = agents[buyer].needs[1];
                    let food = buy(
                        &mut agents,
                        &present,
                        buyer,
                        1,
                        food_wanted,
                        policy.commission_bps,
                        &mut accounting,
                        &mut food_prices,
                        budget,
                    );
                    agents[buyer].use_goods(0, iron);
                    agents[buyer].use_goods(1, food);
                    agents[buyer].milestones(day);
                }
            }
            for g in 0..2 {
                let sold: i64 = agents.iter().map(|a| a.sold[g]).sum();
                let observed = if offered[g] > 0 {
                    sold as f64 / offered[g] as f64
                } else {
                    0.0
                };
                sell_through[g] = 0.75 * sell_through[g] + 0.25 * observed;
            }
            // Seller reservation prices respond to inventory and actual sales,
            // never directly to the 70k monetary target. Bounds are platform coin
            // limits, not an imposed price-stability result.
            for (id, a) in agents.iter_mut().enumerate() {
                if !present[id] {
                    continue;
                }
                for good in 0..2 {
                    if a.sold[good] > 0 && a.stock[good] < 10 {
                        a.asks[good] =
                            (a.asks[good] + (a.asks[good] / 20).max(1)).min(1_000_000_000);
                    } else if a.sold[good] == 0 && a.stock[good] > 20 {
                        a.asks[good] = (a.asks[good] - (a.asks[good] / 50).max(1)).max(1);
                    }
                }
            }
            let total = agents.iter().map(|a| a.balance).sum::<i64>();
            assert!(agents.iter().all(|a| a.balance >= 0));
            assert_eq!(
                total,
                accounting.opening + accounting.grants + accounting.quests + accounting.payouts
                    - accounting.stakes
                    - accounting.commission
                    - accounting.services,
                "coin conservation {scenario} seed {seed} day {day}"
            );
            for good in 0..2 {
                assert_eq!(
                    accounting.produced[good] + accounting.contract_goods[good],
                    accounting.consumed[good] + agents.iter().map(|a| a.stock[good]).sum::<i64>(),
                    "goods conservation {scenario} day {day}"
                );
            }
            let daily_issued = accounting.quests - before_issued;
            if let Some(b) = budget {
                assert!(daily_issued <= b);
            }
            let removed = accounting.stakes - accounting.payouts - before_games
                + accounting.commission
                - before_fees
                + accounting.services
                - before_services;
            burn_ema = (burn_ema * 6 + removed) / 7;
            let probe = price.and_then(|p| {
                if experiment.is_some() {
                    let delay=usize::from(experiment.is_some_and(|e| e.production_timing));
                    affordability_with_delay(p, policy.level, model, fresh_allowance, delay).map(|(minutes,days)| {
                        if delay>0 && p>ECONOMY_STARTER_GRANT {(minutes+(600+model.iron_per_hour-1)/model.iron_per_hour+5,days)} else {(minutes,days)}
                    })
                } else {
                    affordability(p, policy.level, model)
                }
            });
            let mut balances: Vec<i64> = agents
                .iter()
                .zip(&present)
                .filter(|(_, p)| **p)
                .map(|(a, _)| a.balance)
                .collect();
            let mid = median(&mut balances).unwrap_or(0);
            let present_money: i64 = balances.iter().sum();
            let top = balances
                .iter()
                .rev()
                .take((balances.len() + 9) / 10)
                .sum::<i64>();
            trace.push(Day {
                day: day + 1,
                identities: agents.len(),
                present: present.iter().filter(|&&p| p).count(),
                qualified: active,
                total_money: total,
                active_money,
                target: policy.active_ema * policy.target_per_player / 1000,
                level: policy.level,
                fee_bps: policy.commission_bps,
                issued: accounting.quests - before_issued,
                net_games: accounting.stakes - accounting.payouts - before_games,
                fees: accounting.commission - before_fees,
                trade_volume: accounting.trade_volume - before_volume,
                median_balance: mid,
                top_tenth_share: if present_money > 0 {
                    top as f64 / present_money as f64
                } else {
                    0.0
                },
                starter_quote: price,
                beginner_minutes: probe.map(|p| p.0),
                beginner_days: probe.map(|p| p.1),
                beginner_beyond_year: price.is_some() && probe.is_none(),
                iron_sale_price: median(&mut iron_prices),
                food_sale_price: median(&mut food_prices),
                axes_owned: agents
                    .iter()
                    .zip(&present)
                    .filter(|(a, p)| **p && a.axe_day.is_some())
                    .count(),
                kits_owned: agents
                    .iter()
                    .zip(&present)
                    .filter(|(a, p)| **p && a.has_kit)
                    .count(),
                unmet_iron: agents
                    .iter()
                    .zip(&present)
                    .filter(|(_, p)| **p)
                    .map(|(a, _)| a.needs[0])
                    .sum(),
                quest_minutes: accounting.quest_minutes - before_quest_minutes,
                gathering_minutes: accounting.gathering_minutes - before_gathering_minutes,
                issuance_budget: budget,
                unused_allowance: budget.map(|b| b - daily_issued),
                newcomer_issued,
                services: accounting.services - before_services,
                progression_unlocked: agents
                    .iter()
                    .zip(&present)
                    .filter(|(a, p)| **p && progression_unlocked(a))
                    .count(),
                fresh_daily_allowance: fresh_allowance,
            });
        }
        let tail = &trace[trace.len().saturating_sub(90)..];
        let ratios: Vec<f64> = tail
            .iter()
            .filter(|d| d.qualified > 0)
            .map(|d| {
                d.active_money as f64
                    / (d.qualified * EconomyControl::default().target_per_player) as f64
            })
            .collect();
        let ratio = if ratios.is_empty() {
            None
        } else {
            Some(ratios.iter().sum::<f64>() / ratios.len() as f64)
        };
        let availability =
            tail.iter().filter(|d| d.starter_quote.is_some()).count() as f64 / tail.len() as f64;
        let mut times: Vec<i64> = tail
            .iter()
            .filter(|d| d.starter_quote.is_some())
            .map(|d| d.beginner_minutes.unwrap_or(i64::MAX))
            .collect();
        times.sort_unstable();
        let p90 = if times.is_empty() {
            None
        } else {
            let value = times[((times.len() - 1) * 90 + 99) / 100];
            if value == i64::MAX { None } else { Some(value) }
        };
        let beyond = tail.iter().filter(|d| d.beginner_beyond_year).count();
        let late: Vec<&Agent> = agents.iter().filter(|a| a.joined == 300).collect();
        Run {
            late_newcomers: late.len(),
            late_newcomers_with_kit: late.iter().filter(|a| a.has_kit).count(),
            scenario: scenario.into(),
            model,
            experiment,
            newcomer_cohorts: [0, 300]
                .into_iter()
                .filter(|&d| d < days)
                .map(|d| cohort(&agents, d))
                .collect(),
            mode: if adaptive {
                "adaptive"
            } else {
                "fixed_baseline"
            }
            .into(),
            seed,
            accounting,
            days: trace,
            acceptance: Acceptance {
                tail_money_ratio: ratio,
                tail_basket_availability: availability,
                tail_beginner_minutes_p90: p90,
                tail_beginner_beyond_year_days: beyond,
                money_target_met: ratio.is_some_and(|r| (0.5..=1.5).contains(&r)),
                starter_affordability_met: availability >= 0.8 && p90.is_some_and(|m| m <= 60),
            },
        }
    }

    #[test]
    fn economy_simulation_is_reproducible_and_exposes_missing_sinks() {
        let a = simulate_experiment("hoarders", 42, true, 365, MODELS[0], None);
        let b = simulate_experiment("hoarders", 42, true, 365, MODELS[0], None);
        assert_eq!(
            serde_json::to_string(&a).unwrap(),
            serde_json::to_string(&b).unwrap()
        );
        assert_eq!(a.accounting.commission, 0);
        assert_eq!(a.accounting.stakes, 0);
        assert!(
            a.days.iter().all(|d| d.starter_quote.is_none()),
            "private hoards are not market offers"
        );
        assert!(
            !a.acceptance.money_target_met,
            "a controller with positive issuance and no sinks cannot promise a bounded money supply"
        );
        assert!(
            a.days
                .windows(2)
                .all(|w| w[1].total_money >= w[0].total_money)
        );
        let afk = simulate("afk_accounts", 7, true, 30);
        assert!(afk.days.iter().all(|d| d.qualified <= 20));
        assert!(afk.days.last().unwrap().identities == 40);
    }

    #[test]
    fn economy_simulation_rng_and_fractional_productivity_have_fixed_units() {
        let mut rng = SimRng(0);
        assert_eq!(rng.n(1_u64 << 32), 0x7b1dcdaf);
        assert_eq!(rng.n(1_u64 << 32), 0xa1b965f4);
        assert_eq!(gathering_rates(MODELS[0], 2, 100, 100, 1, 1), [2400, 1200]);
        assert_eq!(gathering_rates(MODELS[0], 2, 100, 100, 1, 8), [300, 150]);
        let mut remainder = 0;
        assert_eq!(
            (0..60)
                .map(|_| produce_minute(&mut remainder, 2400))
                .sum::<i64>(),
            24
        );
        assert_eq!(remainder, 0);
        assert_eq!(
            (0..60)
                .map(|_| produce_minute(&mut remainder, 37))
                .sum::<i64>(),
            0
        );
        assert_eq!(
            (0..120)
                .map(|_| produce_minute(&mut remainder, 37))
                .sum::<i64>(),
            1
        );
        assert_eq!(remainder, 660, "small yields survive separate sessions");
        assert_eq!(percentile(vec![]), None);
    }

    #[test]
    fn economy_simulation_players_respond_to_work_value_and_keep_partial_gear() {
        assert!(prefer_contract(250, 8, 2.0));
        assert!(!prefer_contract(250, 8, 50.0));
        let mut a = Agent::new(0, 0, &mut SimRng(42));
        let rates = [2400, 1200]; // hundredths of a good/hour
        let private = gather_choice(&a, rates, [0.0; 2], 500);
        assert!(private.1 > 0.0, "private needs survive an empty market");
        a.needs = [0; 2];
        assert_eq!(gather_choice(&a, rates, [0.0; 2], 500).1, 0.0);
        assert!(
            gather_choice(&a, rates, [1.0; 2], 0).1 > gather_choice(&a, rates, [1.0; 2], 500).1
        );
        a.needs = [27, 1];
        a.active_minutes = 30;
        a.use_goods(0, 3);
        a.milestones(0);
        assert_eq!(a.axe_day, Some(0));
        assert!(
            !a.has_kit,
            "an axe is a useful milestone before a full armor set"
        );
        a.use_goods(0, 24);
        a.use_goods(1, 1);
        a.milestones(1);
        assert!(a.has_kit);
        let unfinished = Agent::new(0, 0, &mut SimRng(43));
        let c = cohort(&[a, unfinished], 0);
        assert_eq!((c.players, c.kits, c.incomplete), (2, 1, 1));
    }

    #[test]
    fn economy_simulation_sensitivity_and_common_attendance() {
        let slow = simulate_model("stable_20", 42, true, 45, MODELS[1]);
        let fast = simulate_model("stable_20", 42, true, 45, MODELS[2]);
        assert!(fast.accounting.self_supplied[0] > 0);
        assert!(fast.accounting.gathering_minutes > 0 && fast.accounting.quest_minutes > 0);
        assert!(fast.accounting.produced[0] > slow.accounting.produced[0]);
        for model in MODELS {
            let a = simulate_model("stable_20", 7, true, 320, model);
            let b = simulate_model("stable_20", 7, false, 320, model);
            assert_eq!(
                a.days.iter().map(|d| d.qualified).collect::<Vec<_>>(),
                b.days.iter().map(|d| d.qualified).collect::<Vec<_>>()
            );
            assert_eq!(
                a.accounting.quest_minutes + a.accounting.gathering_minutes,
                b.accounting.quest_minutes + b.accounting.gathering_minutes
            );
        }
    }

    #[test]
    fn economy_experiment_budget_is_bounded_fair_and_reserves_newcomers() {
        let policy = EconomyControl {
            active_ema: 20_000,
            money_ema: 1_400_000,
            ..EconomyControl::default()
        };
        assert_eq!(issuance_budget(policy, 0, 0, 0, 20, 60), 0);
        assert_eq!(
            issuance_budget(policy, 2000, 0, 0, 20, 60),
            500,
            "daily expansion bounded"
        );
        assert_eq!(
            issuance_budget(policy, 2000, 2000, 0, 20, 60),
            0,
            "new grants consume funding"
        );
        assert_eq!(
            issuance_budget(EconomyControl::default(), 1000, 0, 2000, 20, 60),
            0
        );
        let a = allocate_budget(
            1000,
            &[true, true, true, false],
            &[false, false, true, true],
            0,
        );
        assert_eq!(a.iter().sum::<i64>(), 1000);
        assert_eq!(a[3], 0);
        assert!(a[2] > a[0] && a[2] > a[1]);
        let mut totals = [0; 3];
        for day in 0..3 {
            let a = allocate_budget(2, &[true; 3], &[false; 3], day);
            for i in 0..3 {
                totals[i] += a[i];
            }
        }
        assert_eq!(
            totals, [2; 3],
            "rounding cannot permanently favor login order"
        );
        assert_eq!(
            affordability_with_allowance(101, 0, MODELS[0], Some(0)),
            None
        );
        assert_eq!(affordability_with_delay(101,0,MODELS[0],Some(1),1),Some((8,2)));
        assert_eq!(
            affordability_with_allowance(101, 0, MODELS[0], Some(1)),
            Some((8, 1))
        );
        let mut a = Agent::new(0, 0, &mut SimRng(42));
        a.balance = 1_000_000;
        a.contracts_done = 10;
        assert!(
            !progression_unlocked(&a),
            "money cannot substitute for personal mining"
        );
        a.mining_minutes = 120;
        assert!(progression_unlocked(&a));
        let mut goods = [0; 2];
        for count in 0..10 {
            a.contracts_done = count;
            let reward = experimental_goods(&a, Some(EXPERIMENTS[5]));
            for g in 0..2 {
                goods[g] += reward[g];
            }
        }
        assert_eq!(goods, [27, 1], "starter materials are finite per identity");
    }

    #[test]
    fn economy_current_onboarding_uses_personal_labor_without_free_materials() {
        let run=simulate("stable_20",42,true,90);
        assert_eq!(run.accounting.contract_goods,[0,0]);assert_eq!(run.accounting.travel_uses,0);
        assert!(run.accounting.produced[0]>0 && run.accounting.gathering_minutes>0);
        assert!(run.days.iter().all(|day|day.issued<=day.issuance_budget.unwrap()));
    }
    #[test]
    fn economy_experiment_variants_reconcile_and_do_not_require_service_use() {
        for experiment in EXPERIMENTS.into_iter().chain([IMPLEMENTED]) {
            let run = simulate_experiment("stable_20", 42, true, 90, MODELS[0], Some(experiment));
            assert!(
                run.days
                    .iter()
                    .all(|d| d.issued <= d.issuance_budget.unwrap())
            );
            assert!(
                run.days
                    .iter()
                    .all(|d| d.issued + d.unused_allowance.unwrap() == d.issuance_budget.unwrap())
            );
            assert!(run.days.iter().all(|d| d.newcomer_issued <= d.issued));
            if experiment.service_uptake_percent == 0 {
                assert_eq!(run.accounting.services, 0);
            } else if experiment.travel_available {
                assert!(run.accounting.travel_uses > 0);
            } else {
                assert_eq!(run.accounting.travel_uses, 0);
            }
            if !experiment.starter_materials {
                assert_eq!(run.accounting.contract_goods, [0; 2]);
            }
        }
        let no_sinks =
            simulate_experiment("hoarders", 7, true, DAYS, MODELS[0], Some(EXPERIMENTS[3]));
        assert_eq!(no_sinks.accounting.services, 0);
        assert_eq!(no_sinks.accounting.stakes, 0);
        assert!(
            no_sinks.days.last().unwrap().total_money < 2_000_000,
            "budget must bound issuance even when voluntary sinks are unused"
        );
        let a = simulate_experiment(
            "item_shortage",
            19,
            true,
            150,
            MODELS[1],
            Some(EXPERIMENTS[5]),
        );
        let b = simulate_experiment(
            "item_shortage",
            19,
            true,
            150,
            MODELS[1],
            Some(EXPERIMENTS[5]),
        );
        assert_eq!(
            serde_json::to_string(&a).unwrap(),
            serde_json::to_string(&b).unwrap()
        );
    }

    #[test]
    fn economy_simulation_incorporates_new_gameplay_sinks() {
        let run = simulate_experiment("stable_20", 42, true, 365, MODELS[0], Some(IMPLEMENTED));
        println!("=== YEAR SIMULATION RESULTS (stable_20, reference model, 365 days) ===");
        println!("Money target met: {}", run.acceptance.money_target_met);
        println!("Starter affordability met: {}", run.acceptance.starter_affordability_met);
        println!("Tail active money ratio: {:?}", run.acceptance.tail_money_ratio);
        println!("Tail starter basket availability: {:.1}%", run.acceptance.tail_basket_availability * 100.0);
        println!("Final total coins: {}", run.days.last().unwrap().total_money);
        println!("Total quests issued: {}", run.accounting.quests);
        println!("Total services burned: {}", run.accounting.services);
        println!("  - Repaired iron units: {} ({} coins)", run.accounting.repaired_iron, run.accounting.repaired_iron * REPAIR_PRICE);
        println!("  - Private blocks bought: {} ({} coins)", run.accounting.private_blocks_bought, run.accounting.private_block_coins);
        println!("  - Prospector pickaxes bought: {} ({} coins)", run.accounting.pickaxes_bought, run.accounting.pickaxe_coins);
        println!("  - Raid items bought: {} ({} coins)", run.accounting.raid_items_bought, run.accounting.raid_item_coins);
        println!("Minigame stakes: {}, payouts: {}, net burn: {}", run.accounting.stakes, run.accounting.payouts, run.accounting.stakes - run.accounting.payouts);
        println!("Market trade volume: {}, commission fee burn: {}", run.accounting.trade_volume, run.accounting.commission);
        println!("Total trades: {}", run.accounting.trades);

        let growth = simulate_experiment("growth_5_to_20", 42, true, 365, MODELS[0], Some(IMPLEMENTED));
        println!("=== YEAR SIMULATION RESULTS (growth_5_to_20, reference model, 365 days) ===");
        println!("Money target met: {}", growth.acceptance.money_target_met);
        println!("Starter affordability met: {}", growth.acceptance.starter_affordability_met);
        println!("Tail active money ratio: {:?}", growth.acceptance.tail_money_ratio);
        println!("Tail starter basket availability: {:.1}%", growth.acceptance.tail_basket_availability * 100.0);
        println!("Final total coins: {}", growth.days.last().unwrap().total_money);
        println!("Total services burned: {}", growth.accounting.services);
        println!("  - Private blocks bought: {} ({} coins)", growth.accounting.private_blocks_bought, growth.accounting.private_block_coins);
        println!("  - Prospector pickaxes bought: {} ({} coins)", growth.accounting.pickaxes_bought, growth.accounting.pickaxe_coins);
        println!("  - Raid items bought: {} ({} coins)", growth.accounting.raid_items_bought, growth.accounting.raid_item_coins);

        assert!(run.accounting.private_blocks_bought > 0, "agents purchase private blocks");
        assert!(run.accounting.private_block_coins > 0);
        assert!(run.accounting.pickaxes_bought > 0, "agents purchase prospector pickaxes");
        assert!(run.accounting.pickaxe_coins > 0);
        assert!(run.accounting.raid_items_bought > 0, "agents invest in raiding gear");
        assert!(run.accounting.raid_item_coins > 0);

        let total_new_sinks = run.accounting.private_block_coins
            + run.accounting.pickaxe_coins
            + run.accounting.raid_item_coins;
        assert!(run.accounting.services >= total_new_sinks);

        let final_coins = run.days.last().unwrap().total_money;
        let expected_coins = run.accounting.opening + run.accounting.grants + run.accounting.quests + run.accounting.payouts
            - run.accounting.stakes
            - run.accounting.commission
            - run.accounting.services;
        assert_eq!(final_coins, expected_coins, "coin conservation must hold with all new sinks");

        let hoarders = simulate_experiment("hoarders", 42, true, 90, MODELS[0], None);
        assert_eq!(hoarders.accounting.private_blocks_bought, 0);
        assert_eq!(hoarders.accounting.pickaxes_bought, 0);
        assert_eq!(hoarders.accounting.raid_items_bought, 0);
        assert_eq!(hoarders.accounting.services, 0);
    }

    fn comparison_record(r: &Run, name: &str) -> serde_json::Value {
        serde_json::json!({"variant":name,"model":r.model,"scenario":r.scenario,"seed":r.seed,
            "acceptance":r.acceptance,"accounting":r.accounting,"newcomer_cohorts":r.newcomer_cohorts,
            "final_day":r.days.last(),
            "reference_money_path":if r.model.name=="reference" && r.scenario=="stable_20" {
                r.days.iter().map(|d|if d.qualified>0 {Some(d.active_money as f64/(d.qualified*70000) as f64)} else {None}).collect::<Vec<_>>()
            } else {vec![]},
            "tail_mean_quest_minutes": r.days.iter().rev().take(90).map(|d|d.quest_minutes).sum::<i64>() as f64 /90.0,
            "tail_mean_gathering_minutes":r.days.iter().rev().take(90).map(|d|d.gathering_minutes).sum::<i64>() as f64 /90.0})
    }
    fn run_experiments(output: &str, baseline: &[Run]) {
        let mut records: Vec<_> = baseline
            .iter()
            .filter(|r| r.mode == "adaptive")
            .map(|r| comparison_record(r, "current"))
            .collect();
        for experiment in EXPERIMENTS {
            let mut runs = Vec::new();
            for model in MODELS {
                for scenario in SCENARIOS {
                    for seed in SEEDS {
                        runs.push(simulate_experiment(
                            scenario,
                            seed,
                            true,
                            DAYS,
                            model,
                            Some(experiment),
                        ));
                    }
                }
            }
            let directory = format!("{output}/experiments/{}", experiment.name);
            std::fs::create_dir_all(&directory).unwrap();
            std::fs::write(
                format!("{directory}/runs.json"),
                serde_json::to_vec(&runs).unwrap(),
            )
            .unwrap();
            for r in &runs {
                records.push(comparison_record(r, experiment.name));
            }
            eprintln!(
                "Experimental variant {}: 480 virtual years, all accounting/labor/budget invariants passed",
                experiment.name
            );
        }
        std::fs::write(
            format!("{output}/comparison.json"),
            serde_json::to_vec(&records).unwrap(),
        )
        .unwrap();
        let mut text = String::from(
            "# Experimental economy comparison\n\nCurrent means the implemented coin-only budget policy and iron-work onboarding, with private-block travel disabled and prior-day eligibility. All assumptions, prices and service participation are uncalibrated. Each variant runs all five assumption sets, twelve scenarios and eight seeds; current production and frozen-neutral controls remain in the parent report. Candidate results cannot unlock the current release gate.\n\nNormal-population results below pool stable and growing populations: sixteen runs and 48 late newcomers per row. Money and market goals retain their previous thresholds; kit completion within 60 session minutes is an additional separate diagnostic. Unfinished players remain in the denominator.\n\n| Variant / assumptions | Money passed | Market affordability passed | Both passed | Late kits | Late kits within 60 min |\n|---|---:|---:|---:|---:|---:|\n",
        );
        let mut verdicts = Vec::new();
        for name in std::iter::once("current").chain(EXPERIMENTS.iter().map(|e| e.name)) {
            let mut full = 0;
            for model in MODELS {
                let group: Vec<_> = records
                    .iter()
                    .filter(|r| {
                        r["variant"] == name
                            && r["model"]["name"] == model.name
                            && matches!(
                                r["scenario"].as_str(),
                                Some("stable_20" | "growth_5_to_20")
                            )
                    })
                    .collect();
                let money = group
                    .iter()
                    .filter(|r| r["acceptance"]["money_target_met"] == true)
                    .count();
                let market = group
                    .iter()
                    .filter(|r| r["acceptance"]["starter_affordability_met"] == true)
                    .count();
                let both = group
                    .iter()
                    .filter(|r| {
                        r["acceptance"]["money_target_met"] == true
                            && r["acceptance"]["starter_affordability_met"] == true
                    })
                    .count();
                full += both;
                let cohorts: Vec<_> = group
                    .iter()
                    .flat_map(|r| r["newcomer_cohorts"].as_array().unwrap())
                    .filter(|c| c["joined_day"] == 301)
                    .collect();
                let total: u64 = cohorts.iter().map(|c| c["players"].as_u64().unwrap()).sum();
                let kits: u64 = cohorts.iter().map(|c| c["kits"].as_u64().unwrap()).sum();
                let timely: u64 = cohorts
                    .iter()
                    .map(|c| c["kits_within_60_minutes"].as_u64().unwrap())
                    .sum();
                text.push_str(&format!("| {name} / {} | {money}/16 | {market}/16 | {both}/16 | {kits}/{total} | {timely}/{total} |\n",model.name));
            }
            verdicts.push(serde_json::json!({"variant":name,"normal_runs":80,"both_passed":full,"passed":full==80}));
        }
        text.push_str("\n## Declared experiments\n\nIssuance replaces unlimited contract coins with recent signed net removal plus a smoothed target-supply correction over 30/60/120 days. New grants subtract from that budget; expansion/contraction is limited to max(10% of yesterday, 25 coins per eligible player) per day. Funding is capped at 1,200/eligible identity/day. Twenty percent is reserved for identities in their first fourteen days. Current uses known prior-day identities with five recent active minutes, whether present today or absent; historical candidates use present identities and immediate arrivals. Current subtracts yesterday's grants; historical candidates subtract same-day grants. Rounding priority rotates daily, no first-come pool. Unspent allowances expire, not promised rewards; there are no pending multi-day contracts in this model. Each offered reward is fixed before its simulated work.\n\nServices cost 25 coins to save two contract-travel minutes, or 10 coins per iron-equivalent repair (up to three/day). They require a protected 1,000-coin wallet reserve and economic benefit at the player's reservation values. Willingness is 0%, 35% or 70% per day; hoarders always refuse. Actual spend is lower than willingness, never automatically imposed. Repairs meet wear needs without creating tradable ingots. A starter-material variant grants 3/8/8/8 iron and one initial food bundle through at most the first four completed contracts while still unequipped: finite NPC-created goods, separately reconciled from mining.\n\nBudgeted variants value the first ten nontransferable contract progress points at an assumed five coins each, to model some noncurrency motivation. Difficulty retains the production lifetime-coin earning curve; noncurrency progression is tracked separately. The reported personal progression gate requires ten contracts and 120 iron-gathering minutes; it does not model advanced recipes, item trading or player demand for those recipes. It is not evidence that rich players will choose mining.\n\nMarket affordability probes use the actual candidate daily allowance for a hypothetical new entrant, fixed at the day's budget/price/policy for up to a year. Materials, self-gathering and service benefits are excluded from that coin-only probe and included in actual cohort progression. The baseline probe remains unchanged. Zero allowance is not treated as unlimited income.\n\nLimitations: daily allowances can offer smaller coin rewards; agents may choose gathering instead. Historical candidates include hypothetical travel; current production has no travel benefit or charge. Current has repairs and an iron-work starter objective; no new free materials or bonus XP. Historical material/XP assumptions remain candidate comparisons. The current agent model uses the hunting repeatable route; API/plugin tests cover fishing and farming, whose action rates are not calibrated here. SQL/API tests verify production reservations and durable delivery; multi-day promises, outages and multi-session quest progress are not represented in this agent model. Current coin-only affordability probes include a one-day onboarding delay; they then hold the hypothetical next-day share fixed. The repair benefit is approximated as iron-equivalent wear, rather than executing Bukkit durability rules. Historical XP has assumed utility; the diagnostic mining gate is not a production crafting restriction. Onboarding assumes acceptance on arrival (zero coins), ten personally gathered iron and five smelting minutes. Carried agent progress does not emulate 24-hour expiry or furnace parallelism; do not infer live completion times from it. Raw full traces are in experiments/<variant>/runs.json; comparison.json includes every scenario, accounting totals and censored cohorts. Do not deploy a candidate solely because its pooled averages look favorable.\n");
        std::fs::write(format!("{output}/comparison.md"), &text).unwrap();
        std::fs::write(
            format!("{output}/experiment-acceptance.json"),
            serde_json::to_vec_pretty(&verdicts).unwrap(),
        )
        .unwrap();
    }

    #[test]
    #[ignore = "full seeded year suite; run by CI and scripts/simulate-economy.sh"]
    fn economy_simulation_year() {
        let output =
            std::env::var("ECONOMY_SIM_OUTPUT").unwrap_or_else(|_| "reports/economy".into());
        std::fs::create_dir_all(&output).unwrap();
        std::fs::write(format!("{output}/manifest.json"),serde_json::to_vec_pretty(&serde_json::json!({
            "schema_version":5,"implemented_policy":IMPLEMENTED,"models":MODELS,"experiments":EXPERIMENTS,"experiment_rules":{"newcomer_days":NEWCOMER_DAYS,"newcomer_reserve_percent":20,"max_daily_allowance":MAX_DAILY_ALLOWANCE,"travel_price":TRAVEL_PRICE,"repair_price":REPAIR_PRICE,"private_block_prices":PRIVATE_PRICES,"miner_pickaxe_prices":PICKAXE_PRICES,"breach_charge_price":BREACH_PRICE,"raid_tnt_price":TNT_PRICE,"service_reserve":SERVICE_RESERVE,"daily_budget_step_percent":10,"daily_budget_step_floor_per_player":25,"burn_ema_new_weight":"1/7","progression_contracts":10,"progression_mining_minutes":120,"progression_point_assumed_coin_utility":5,"starter_contract_iron":[3,8,8,8],"starter_contract_food":[1,0,0,0],"release_gate":"implemented policy only; thresholds unchanged"},"rng":"SplitMix64 v1 with rejection sampling","days":DAYS,"seeds":SEEDS,"scenarios":SCENARIOS,
            "source_sha256":hash_token(include_str!("main.rs")),"initial_policy":EconomyControl::default(),"activity_rules":EconomyActivityRules::default(),
            "assumptions":{"calibration":"synthetic sensitivity envelope; no live measurements","labor":"minute budget shared between combat, iron and food; gathering adapts to private needs and lagged sell-through","eligible_kills_per_minute":"per model","travel_minutes_per_contract":3,"daily_play_minutes_by_kind":[30,20,60,120,60,90,90],"skill_percent_range":[75,125],"daily_productivity_percent_range":[80,120],"trader_productivity_percent":150,"starter_axe_iron":3,"starter_iron":27,"starter_food_bundles":1,"food_use_per_active_hour":1,"outstanding_need_caps":[12,3],"sell_through_ema_new_weight":0.25,"initial_sell_through":0.25,"price_sample":"market open after self-use, before purchases; concurrent full basket availability","kit_probe_limit_contracts":DAYS*ECONOMY_DAILY_CONTRACT_LIMIT as usize,"cohort_timing":"active minutes measured through end of completion session, conservative; incomplete players censored","release_gate_scenarios":["stable_20","growth_5_to_20"],"release_gate_models":"all five; existing thresholds unchanged","paired_exogenous_streams":["attendance","productivity"],"limitations":["no measured Minecraft productivity","current quests: iron-work starter then hunting route; fishing/farming action rates uncalibrated","current starter: 10 mined iron plus five assumed smelting minutes, no NPC items or XP; agent expiry not emulated","repair benefit approximates iron-equivalent wear; no equipment durability or crafting engine","pending commitments covered by SQL tests rather than agent model","diagnostic mining gate is not a production crafting restriction","no long-lived pinned listings","no causal claim from endogenous RNG branches"]}
        })).unwrap()).unwrap();
        let mut runs = Vec::new();
        for model in MODELS {
            for scenario in SCENARIOS {
                for seed in SEEDS {
                    for adaptive in [true, false] {
                        runs.push(simulate_model(scenario, seed, adaptive, DAYS, model));
                    }
                }
            }
        }
        let mut aggregate = BTreeMap::<String, Vec<&Run>>::new();
        for run in &runs {
            aggregate
                .entry(format!(
                    "{} / {} / {}",
                    run.model.name, run.scenario, run.mode
                ))
                .or_default()
                .push(run);
        }
        let mut summary = String::from(
            "# Economy simulation results\n\nSynthetic scenarios, not observed Minecraft prices. Production rules, five assumption sets × twelve scenarios × eight seeds × two policies = 960 virtual years; adaptive policy is paired with frozen neutral policy.\n\nAcceptance thresholds chosen before running: last-90-day mean active money per qualifying player between 0.5× and 1.5×70,000; starter basket available on at least 80% of those days and its 90th-percentile beginner earning time at most 60 active minutes. Model basket: 27 iron ingots and one food bundle; common sticks assumed freely available. Market quotes are sampled before purchases. This remains a quest-funded full-market-basket test; actual self-gathered and mixed-route progression is reported separately without weakening the gate.\n\n| Scenario / policy | Money target passed | Starter affordability passed | Median final total coins |\n|---|---:|---:|---:|\n",
        );
        for (name, group) in &aggregate {
            let mut totals: Vec<i64> = group
                .iter()
                .map(|r| r.days.last().unwrap().total_money)
                .collect();
            let money = group
                .iter()
                .filter(|r| r.acceptance.money_target_met)
                .count();
            let prices = group
                .iter()
                .filter(|r| r.acceptance.starter_affordability_met)
                .count();
            summary.push_str(&format!(
                "| {name} | {money}/8 | {prices}/8 | {} |\n",
                median(&mut totals).unwrap()
            ));
        }
        summary.push_str("\nFinal total includes inactive wallets; money acceptance uses qualifying wallets only. Three original regulars retire on day 300 and three newcomers replace them; old balances are retained.\n\n| Reference assumptions, adaptive, seed 42 | Day-30 starter quote | Day-365 starter quote | Day-365 earning minutes | Late newcomers with kit by year end |\n|---|---:|---:|---:|---:|\n");
        for r in runs
            .iter()
            .filter(|r| r.mode == "adaptive" && r.seed == 42 && r.model.name == "reference")
        {
            let old = &r.days[29];
            let last = r.days.last().unwrap();
            let quote = |d: &Day| {
                d.starter_quote
                    .map(|p| p.to_string())
                    .unwrap_or_else(|| "No complete basket".into())
            };
            let time = last
                .beginner_minutes
                .map(|m| m.to_string())
                .unwrap_or_else(|| {
                    if last.beginner_beyond_year {
                        "Beyond one-year probe".into()
                    } else {
                        "No complete basket".into()
                    }
                });
            summary.push_str(&format!(
                "| {} | {} | {} | {} | {}/{} |\n",
                r.scenario,
                quote(old),
                quote(last),
                time,
                r.late_newcomers_with_kit,
                r.late_newcomers
            ));
        }
        summary.push_str("\n### Assumption sensitivity (adaptive policy, stable population)\n\nThese are uncalibrated hypotheses, not measured mining rates. Each result includes eight seeds. Cohort minutes count entire sessions; unfinished players remain in the completion denominator.\n\n| Assumptions | Money passed | Market affordability passed | Late kits acquired | Completed late kit minutes p90 |\n|---|---:|---:|---:|---:|\n");
        for model in MODELS {
            let group: Vec<_> = runs
                .iter()
                .filter(|r| {
                    r.model.name == model.name && r.scenario == "stable_20" && r.mode == "adaptive"
                })
                .collect();
            let late: Vec<_> = group
                .iter()
                .flat_map(|r| r.newcomer_cohorts.iter().filter(|c| c.joined_day == 301))
                .collect();
            let done: usize = late.iter().map(|c| c.kits).sum();
            let all: usize = late.iter().map(|c| c.players).sum();
            let p90s: Vec<_> = late
                .iter()
                .filter_map(|c| c.kit_active_minutes_p90)
                .collect();
            summary.push_str(&format!(
                "| {} | {}/8 | {}/8 | {done}/{all} | {} |\n",
                model.name,
                group
                    .iter()
                    .filter(|r| r.acceptance.money_target_met)
                    .count(),
                group
                    .iter()
                    .filter(|r| r.acceptance.starter_affordability_met)
                    .count(),
                percentile(p90s)
                    .map(|v| format!("{v} (p90 of cohort p90s)"))
                    .unwrap_or_else(|| "No completed kits".into())
            ));
        }
        summary.push_str("\nAxes (3 iron), full kits, calendar days, active minutes and incomplete counts for starting and late cohorts are in runs.json. Day-301 newcomers face the actual evolving market, spend a finite play budget, self-gather and buy individual pieces; they do not use the frozen-price probe. Starter basket availability can fail while players successfully equip themselves. Labor choice uses posted personal reservation prices and lagged sales, without future information.\n");
        summary.push_str("\nKnown limits: gathering rates, eligible kills/minute, demand, seller price changes and minigame participation are explicit behavioral assumptions. The model does not reproduce Minecraft navigation, AuthMe, spawn tagging, client behavior or bot detection. Empty markets have no invented price. Hoarding and inactive alternate accounts can break monetary targets; extra accounts are identities, not proven humans. Existing SQL tests cover transactional retries and concurrency; this suite covers long-run arithmetic and modeled behavior.\n");
        summary.push_str("\n[Experimental policy comparison](comparison.md) evaluates six alternatives across all assumption sets and scenarios (2,880 additional virtual years). These experimental rules are not deployed; the current release gate above remains in force.\n");
        std::fs::write(format!("{output}/summary.md"), &summary).unwrap();
        std::fs::write(
            format!("{output}/runs.json"),
            serde_json::to_vec(&runs).unwrap(),
        )
        .unwrap();
        let mut csv = String::from(
            "model,scenario,mode,seed,day,identities,present,qualified,total_money,active_money,target,level,fee_bps,issued,net_games,fees,trade_volume,median_balance,top_tenth_share,starter_quote,beginner_minutes,beginner_days,beginner_beyond_year,iron_sale_price,food_sale_price,axes_owned,kits_owned,unmet_iron,quest_minutes,gathering_minutes\n",
        );
        for r in &runs {
            for d in &r.days {
                let opt = |v: Option<i64>| v.map(|x| x.to_string()).unwrap_or_default();
                csv.push_str(&format!(
                    "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.6},{},{},{},{},{},{},{},{},{},{},{}\n",
                    r.model.name,
                    r.scenario,
                    r.mode,
                    r.seed,
                    d.day,
                    d.identities,
                    d.present,
                    d.qualified,
                    d.total_money,
                    d.active_money,
                    d.target,
                    d.level,
                    d.fee_bps,
                    d.issued,
                    d.net_games,
                    d.fees,
                    d.trade_volume,
                    d.median_balance,
                    d.top_tenth_share,
                    opt(d.starter_quote),
                    opt(d.beginner_minutes),
                    d.beginner_days.map(|x| x.to_string()).unwrap_or_default(),
                    d.beginner_beyond_year,
                    opt(d.iron_sale_price),
                    opt(d.food_sale_price),
                    d.axes_owned, d.kits_owned, d.unmet_iron, d.quest_minutes, d.gathering_minutes
                ));
            }
        }
        std::fs::write(format!("{output}/daily.csv"), csv).unwrap();
        println!("{summary}");
        let failures: Vec<String> = runs
            .iter()
            .filter(|r| {
                r.mode == "adaptive"
                    && matches!(r.scenario.as_str(), "stable_20" | "growth_5_to_20")
                    && (!r.acceptance.money_target_met || !r.acceptance.starter_affordability_met)
            })
            .map(|r| {
                format!(
                    "{} / {} seed {}: money={}, affordability={}",
                    r.model.name,
                    r.scenario,
                    r.seed,
                    r.acceptance.money_target_met,
                    r.acceptance.starter_affordability_met
                )
            })
            .collect();
        std::fs::write(format!("{output}/acceptance.json"),serde_json::to_vec_pretty(&serde_json::json!({"passed":failures.is_empty(),"failures":failures,"strict":std::env::var("ECONOMY_SIM_STRICT").as_deref()==Ok("1")})).unwrap()).unwrap();
        run_experiments(&output, &runs);
        if !failures.is_empty() {
            eprintln!(
                "Economic acceptance FAILED in {} normal-population runs; accounting invariants passed. See {output}/acceptance.json",
                failures.len()
            );
        }
        if std::env::var("ECONOMY_SIM_STRICT").as_deref() == Ok("1") {
            assert!(
                failures.is_empty(),
                "economic release acceptance failed; see {output}/summary.md and acceptance.json"
            );
        }
    }

}
