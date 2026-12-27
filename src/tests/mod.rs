//! Tests against the real router and a real Postgres. Shared helpers live here, the tests in one file per area.

use crate::*;
pub(crate) use axum::{ body::Body, http::Request };
pub(crate) use rand::{ distr::Alphanumeric, RngExt };
pub(crate) use tower::ServiceExt;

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

mod accounts;
mod admin;
mod bank;
mod head_money;
mod chat;
mod clans;
mod discord;
mod economy;
mod game_progress;
mod games;
mod inventory;
mod linking;
mod mail;
mod market;
mod players;
mod privates;
mod reports;

pub(crate) type TestResult = Result<(), Box<dyn std::error::Error>>;

// Send one request through the real router.
pub(crate) async fn send(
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
pub(crate) async fn send_from(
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

pub(crate) async fn post_json_response(
    pool: &sqlx::PgPool,
    uri: &str,
    body: serde_json::Value
) -> Result<axum::response::Response, Box<dyn std::error::Error>> {
    send(pool, "POST", uri, None, Some(body)).await
}

// Send one JSON request through the real router and return the status code.
pub(crate) async fn post_json(
    pool: &sqlx::PgPool,
    uri: &str,
    body: serde_json::Value
) -> Result<StatusCode, Box<dyn std::error::Error>> {
    Ok(post_json_response(pool, uri, body).await?.status())
}

pub(crate) async fn get_with_cookie(
    pool: &sqlx::PgPool,
    uri: &str,
    cookie: Option<&str>
) -> Result<axum::response::Response, Box<dyn std::error::Error>> {
    send(pool, "GET", uri, cookie, None).await
}

// Pull the `session=...` cookie out of a login response.
pub(crate) fn session_cookie_from(response: &axum::response::Response) -> Option<String> {
    let value = response.headers().get(axum::http::header::SET_COOKIE)?.to_str().ok()?;
    let token = value.split(';').next()?.strip_prefix("session=")?;
    if token.is_empty() { None } else { Some(format!("session={token}")) }
}

pub(crate) async fn body_json(
    response: axum::response::Response
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub(crate) async fn register_request(
    pool: &sqlx::PgPool,
    displayed_nickname: &str,
    login: &str,
    email: &str,
    password: &str
) -> Result<StatusCode, Box<dyn std::error::Error>> {
    let response = post_json_response(pool, "/api/register", serde_json::json!({
        "displayed_nickname": displayed_nickname, "login": login, "email": email, "password": password, "consent_accepted": true,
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

pub(crate) async fn pending_signup(pool: &sqlx::PgPool, email: &str, login: &str) -> Result<String, Box<dyn std::error::Error>> {
    let response = post_json_response(pool, "/api/register", serde_json::json!({
        "displayed_nickname": "Test", "login": login, "email": email, "password": "signup-password", "consent_accepted": true,
    })).await?;
    if response.status() != StatusCode::ACCEPTED { return Err(format!("signup returned {}", response.status()).into()); }
    let body = body_json(response).await?;
    let challenge = body["challenge"].as_str().ok_or("missing signup challenge")?.to_owned();
    sqlx::query("UPDATE pending_registrations SET code_hash = $1 WHERE challenge_hash = $2")
        .bind(hash_token(&format!("{challenge}:123456"))).bind(hash_token(&challenge)).execute(pool).await?;
    Ok(challenge)
}

pub(crate) async fn clean_signup(pool: &sqlx::PgPool, email: &str) -> TestResult {
    sqlx::query("DELETE FROM pending_registrations WHERE email = $1").bind(email.to_lowercase()).execute(pool).await?;
    sqlx::query("DELETE FROM users WHERE email = $1").bind(email.to_lowercase()).execute(pool).await?;
    sqlx::query("DELETE FROM auth_rate_limits WHERE scope = 'register_email' AND subject = $1")
        .bind(hash_token(&email.to_lowercase())).execute(pool).await?;
    Ok(())
}

pub(crate) async fn confirm_signup(pool: &sqlx::PgPool, challenge: &str, code: &str) -> Result<StatusCode, Box<dyn std::error::Error>> {
    post_json(pool, "/api/register/confirm", serde_json::json!({"challenge": challenge, "code": code})).await
}

pub(crate) async fn login_request(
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
pub(crate) async fn login_cookie(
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

pub(crate) async fn elevate_test_cookie(cookie: &str) {
    if let Some(token) = cookie.strip_prefix("session=") {
        let token = token.split(';').next().unwrap_or(token).trim();
        GLOBAL_ELEVATED_SESSIONS.write().await.insert(
            hash_token(token),
            std::time::Instant::now() + ADMIN_ELEVATION_TTL,
        );
    }
}

pub(crate) fn set_cookie_of(response: &axum::response::Response) -> String {
    response
        .headers()
        .get(axum::http::header::SET_COOKIE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned()
}

pub(crate) fn random_id() -> String {
    rand::rng().sample_iter(Alphanumeric).take(16).map(char::from).collect()
}

pub(crate) fn random_ip() -> String {
    let mut rng = rand::rng();
    format!(
        "10.{}.{}.{}",
        rng.random_range(0..=255u8),
        rng.random_range(0..=255u8),
        rng.random_range(0..=255u8)
    )
}

pub(crate) async fn post_json_from(
    pool: &sqlx::PgPool,
    uri: &str,
    body: serde_json::Value,
    ip: &str
) -> Result<StatusCode, Box<dyn std::error::Error>> {
    Ok(send_from(pool, "POST", uri, None, Some(body), Some(ip)).await?.status())
}

pub(crate) async fn login_from(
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
pub(crate) async fn clear_rate_limits(
    pool: &sqlx::PgPool,
    subject: &str
) -> Result<(), Box<dyn std::error::Error>> {
    sqlx::query("DELETE FROM auth_rate_limits WHERE subject = $1")
        .bind(subject)
        .execute(pool).await?;
    Ok(())
}

// Drop limiter rows from earlier runs, whose window has already rolled over.
pub(crate) async fn prune_rate_limits(pool: &sqlx::PgPool) -> Result<(), Box<dyn std::error::Error>> {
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
pub(crate) async fn wait_for_fresh_rate_window(window_seconds: i64) {
    const HEADROOM_SECONDS: i64 = 15;
    while window_seconds - (now_unix() % window_seconds) <= HEADROOM_SECONDS {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
}

// The service token the tests service is configured with.
pub(crate) fn test_service_token() -> String {
    std::env::var("LINK_SERVICE_TOKEN").unwrap_or_else(|_| "test-service-token".to_owned())
}

// Register a user, log in, and hand back the email (for cleanup) and the cookie.
pub(crate) async fn fresh_user(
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
pub(crate) async fn delete_user(pool: &sqlx::PgPool, email: &str) -> Result<(), Box<dyn std::error::Error>> {
    sqlx
        ::query("DELETE FROM audit_log WHERE user_id = (SELECT id FROM users WHERE email = $1)")
        .bind(email)
        .execute(pool).await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(email).execute(pool).await?;
    Ok(())
}

pub(crate) async fn post_internal(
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

pub(crate) async fn get_internal(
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
pub(crate) async fn start_code(
    pool: &sqlx::PgPool,
    cookie: &str
) -> Result<String, Box<dyn std::error::Error>> {
    let response = send(pool, "POST", "/api/link/start", Some(cookie), None).await?;
    assert_eq!(response.status(), StatusCode::OK);
    Ok(body_json(response).await?["code"].as_str().unwrap_or_default().to_owned())
}

pub(crate) async fn claim(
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

pub(crate) fn test_uuid(seed: &str) -> String {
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

pub(crate) async fn link_status_of(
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

// --- Player statistics -----------------------------------------------------

/// One player in a report. The three counters migration 0005 knows about are
/// always present; `extra` carries any of the wider 0008 activity fields a
/// test wants to set, so one test can spotlight a single number without
/// listing the other thirteen.
pub(crate) fn stats_player_with(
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

pub(crate) fn stats_player(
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

pub(crate) async fn report_stats(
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

pub(crate) async fn stats_view(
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
pub(crate) async fn delete_player_stats(
    pool: &sqlx::PgPool,
    uuid: &str
) -> Result<(), Box<dyn std::error::Error>> {
    sqlx::query("DELETE FROM player_stats WHERE uuid = $1")
        .bind(uuid)
        .execute(pool).await?;
    Ok(())
}

pub(crate) fn skin_test_png() -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, 64, 64);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().unwrap().write_image_data(&vec![255; 64 * 64 * 4]).unwrap();
    }
    bytes
}

pub(crate) fn skin_test_value(hash: &str) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(serde_json::json!({"textures":{"SKIN":{"url":format!("https://textures.minecraft.net/texture/{hash}")}}}).to_string())
}

pub(crate) async fn skin_multipart(pool: &sqlx::PgPool, cookie: &str, uuid: &str, custom_header: bool, png: &[u8]) -> Result<StatusCode, Box<dyn std::error::Error>> {
    let boundary = "skin-test-boundary";
    let mut body = format!("--{boundary}\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\nclassic\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"skin.png\"\r\nContent-Type: image/png\r\n\r\n").into_bytes();
    body.extend_from_slice(png);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let mut request = Request::builder().method("POST").uri(format!("/api/players/{uuid}/skin"))
        .header("cookie", cookie).header("content-type", format!("multipart/form-data; boundary={boundary}"));
    if custom_header { request = request.header("x-player-skin", "upload"); }
    Ok(app(pool.clone()).oneshot(request.body(Body::from(body))?).await?.status())
}

// --- Inventory ---------------------------------------------------------

// Two tiny, real 1x1 PNGs; the second exists only to prove the first upload wins.
pub(crate) const INVENTORY_ICON_PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

pub(crate) const INVENTORY_ICON_PNG_OTHER: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=";

// A 41-slot snapshot: an enchanted, worn sword in the first hotbar slot and
// a helmet in the first armor slot, everything else empty.
pub(crate) fn inventory_body(uuid: &str, username: &str) -> serde_json::Value {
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

pub(crate) async fn post_inventory(
    pool: &sqlx::PgPool,
    token: Option<&str>,
    body: serde_json::Value
) -> Result<StatusCode, Box<dyn std::error::Error>> {
    Ok(post_internal(pool, "/internal/inventory/report", token, body, &random_ip()).await?.status())
}

pub(crate) async fn get_inventory(
    pool: &sqlx::PgPool,
    cookie: Option<&str>,
    uuid: &str
) -> Result<(StatusCode, axum::response::Response), Box<dyn std::error::Error>> {
    let response = send(pool, "GET", &format!("/api/players/{uuid}/inventory"), cookie, None).await?;
    Ok((response.status(), response))
}

// `delete_user` cannot reach these tables: both are keyed by in-game UUID
// without a foreign key, so tests remove their own rows.
pub(crate) async fn delete_player_inventory(
    pool: &sqlx::PgPool,
    uuid: &str
) -> Result<(), Box<dyn std::error::Error>> {
    sqlx::query("DELETE FROM player_inventory WHERE uuid = $1")
        .bind(uuid)
        .execute(pool).await?;
    Ok(())
}

pub(crate) async fn delete_item_icons(
    pool: &sqlx::PgPool,
    keys: &[String]
) -> Result<(), Box<dyn std::error::Error>> {
    sqlx::query("DELETE FROM item_icons WHERE key = ANY($1::text[])")
        .bind(keys)
        .execute(pool).await?;
    Ok(())
}

pub(crate) async fn market_request(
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

pub(crate) async fn clear_market(pool: &sqlx::PgPool, uuids: &[String]) -> TestResult {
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

pub(crate) async fn market_ack(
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

pub(crate) async fn seed_market_inventory(
    pool: &sqlx::PgPool,
    uuid: &str,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let mut snapshot = inventory_body(uuid, "MarketTest");
    snapshot["slots"][0]["fingerprint"] = serde_json::json!("a".repeat(64));
    post_inventory(pool, Some(&test_service_token()), snapshot.clone()).await?;
    Ok(snapshot)
}

pub(crate) fn market_input(quantity: i32) -> serde_json::Value {
    serde_json::json!({"slot":0,"fingerprint":"a".repeat(64),"quantity":quantity,"unit_price":10,"lot_price":15,"expected_commission_bps":200})
}

pub(crate) async fn next_live(body: &mut Body) -> Result<String, Box<dyn std::error::Error>> {
    use axum::body::HttpBody;
    let frame = tokio::time::timeout(
        std::time::Duration::from_secs(10),
        std::future::poll_fn(|cx| std::pin::Pin::new(&mut *body).poll_frame(cx)),
    ).await?.ok_or("the stream ended")??;
    Ok(String::from_utf8(frame.into_data().map_err(|_| "not data")?.to_vec())?)
}

// --- Minigames -------------------------------------------------------------

// A logged-in user with one linked account that already holds `coins` coins.
// The coins arrive the way the game server sends them — a reported block-break
// count — so a test never invents a balance the panel could not have had.
// Cleanup is the caller's: rounds cascade with the user, `player_stats` cannot.
pub(crate) async fn paid_player(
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

pub(crate) async fn post_session(
    pool: &sqlx::PgPool,
    uri: &str,
    cookie: &str,
    body: serde_json::Value
) -> Result<axum::response::Response, Box<dyn std::error::Error>> {
    send(pool, "POST", uri, Some(cookie), Some(body)).await
}

pub(crate) async fn coins_of(pool: &sqlx::PgPool, uuid: &str) -> Result<i64, Box<dyn std::error::Error>> {
    Ok(
        sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1")
            .bind(uuid)
            .fetch_one(pool).await?
    )
}

pub(crate) async fn bank_coins_of(pool: &sqlx::PgPool, email: &str) -> Result<i64, Box<dyn std::error::Error>> {
    Ok(
        sqlx::query_scalar("SELECT bank_coins FROM users WHERE email = $1")
            .bind(email)
            .fetch_one(pool).await?
    )
}

// The stored round row: status, stake, payout and why it settled.
pub(crate) async fn round_row(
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
pub(crate) async fn mines_board(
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

pub(crate) fn cell_of(board: &[String], content: &str) -> usize {
    board
        .iter()
        .position(|value| value == content)
        .unwrap_or_else(|| panic!("the field must hold {content}"))
}

/// Return of cashing out after exactly `k` safe cells, in ten-thousandths and
/// as an exact fraction: (survival chance) × (multiplier). Integers only, so
/// two cash-out depths compare exactly.
pub(crate) fn mines_cashout_return_x10000(preset: &MinesPreset, k: usize) -> i128 {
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

pub(crate) async fn isolated_budget_pool()
-> Result<(sqlx::PgPool, sqlx::PgPool, String), Box<dyn std::error::Error>> {
    isolated_budget_pool_through(i64::MAX).await
}

pub(crate) async fn isolated_budget_pool_through(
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
    // Every schema numbers its users from 1, but the chat spam limiter and web presence
    // are kept per user id for the whole process. Start each schema at its own range, or
    // "user 1" of one test is refused because "user 1" of another has just written.
    let first_user = rand::rng().random_range(1_000_000i64..1_000_000_000_000);
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "ALTER TABLE users ALTER COLUMN id RESTART WITH {first_user}"
    )))
    .execute(&pool)
    .await?;
    Ok((admin, pool, schema))
}

pub(crate) async fn drop_budget_pool(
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

pub(crate) async fn budget_identity(pool: &sqlx::PgPool, uuid: &str) -> TestResult {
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
    // Signing in opens the first starter quest; a player past onboarding has none.
    sqlx::query("DELETE FROM economy_contracts WHERE uuid=$1 AND kind LIKE 'starter_%'")
        .bind(uuid)
        .execute(pool)
        .await?;
    Ok(())
}

pub(crate) async fn budget_contract(
    pool: &sqlx::PgPool,
    uuid: &str,
    start: bool,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let response=post_internal(pool,"/internal/economy/contract",Some(&test_service_token()),serde_json::json!({"uuid":uuid,"username":"BudgetHunter","start":start,"needs_starter":true}),&random_ip()).await?;
    assert_eq!(response.status(), StatusCode::OK);
    body_json(response).await
}

pub(crate) async fn budget_complete(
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

// --- Reports ------------------------------------------------------------

pub(crate) async fn delete_report_ids(pool: &sqlx::PgPool, ids: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    if ids.is_empty() {
        return Ok(());
    }
    sqlx::query("DELETE FROM reports WHERE id = ANY($1::uuid[])")
        .bind(ids)
        .execute(pool).await?;
    Ok(())
}

pub(crate) async fn delete_reports_for_reporter(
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

// The game server's state is one per process, so tests that queue or fetch actions
// take turns.
pub(crate) static ADMIN_STATE_TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

// Registers and signs in `name`; returns (user id, cookie, uuid of a linked player `name`).
pub(crate) async fn staff_test_user(
    pool: &sqlx::PgPool,
    name: &str,
    role: &str,
) -> Result<(i64, String, String), Box<dyn std::error::Error>> {
    let login = name.to_lowercase();
    let email = format!("{login}@example.com");
    register_request(pool, name, &login, &email, "password12345").await?;
    let cookie = login_cookie(pool, &email, "password12345").await?;
    let id: i64 = sqlx::query_scalar(
        "UPDATE users SET is_admin = ($2 = 'admin'), is_moderator = ($2 = 'moderator') WHERE email = $1 RETURNING id",
    )
    .bind(&email)
    .bind(role)
    .fetch_one(pool)
    .await?;
    let uuid = test_uuid(&email);
    sqlx::query("INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, $3)")
        .bind(id).bind(&uuid).bind(name).execute(pool).await?;
    sqlx::query("INSERT INTO player_stats (uuid, username, coins) VALUES ($1, $2, 1000)")
        .bind(&uuid).bind(name).execute(pool).await?;
    Ok((id, cookie, uuid))
}

pub(crate) async fn events_named(pool: &sqlx::PgPool, event: &str) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar("SELECT COALESCE(detail, '') FROM audit_log WHERE event = $1 ORDER BY id")
        .bind(event)
        .fetch_all(pool)
        .await
}

pub(crate) async fn send_service_get(
    pool: &sqlx::PgPool,
    uri: &str,
    token: &str,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let request = Request::builder()
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())?;
    let response = app(pool.clone()).oneshot(request).await?;
    assert_eq!(response.status(), StatusCode::OK, "{uri}");
    body_json(response).await
}
