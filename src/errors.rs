//! Error answers, the server error log and the player activity log.

use crate::*;

/// Answers `500` and records why, with the source line that failed. Call it from a
/// closure (`|e| internal_error(e)`) so `track_caller` sees that line.
#[track_caller]
pub(crate) fn internal_error(error: impl std::fmt::Display) -> StatusCode {
    let place = std::panic::Location::caller();
    let (file, line) = (place.file().trim_start_matches("src/"), place.line());
    eprintln!("[error] src/{file}:{line}: {error}");
    let _ = REQUEST_ERROR.try_with(|slot| slot.replace(Some(format!("{file}:{line}: {error}"))));
    StatusCode::INTERNAL_SERVER_ERROR
}

#[track_caller]
pub(crate) fn market_db(error: sqlx::Error) -> StatusCode {
    internal_error(error)
}

tokio::task_local! {
    /// What `internal_error` said during this request, for `log_server_errors`.
    static REQUEST_ERROR: std::cell::RefCell<Option<String>>;
}

/// Route -> (last time it was put in the audit log, failures since then).
pub(crate) static SERVER_ERROR_THROTTLE: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, (std::time::Instant, u32)>>,
> = std::sync::LazyLock::new(Default::default);

/// Names the route behind every server-side failure, in the container log and in the
/// admins' audit log. The matched pattern is logged, not the real path, so ids and
/// query strings stay out. A route that keeps failing is written once a minute.
pub(crate) async fn log_server_errors(State(pool): State<sqlx::PgPool>, request: Request, next: Next) -> Response {
    let route = format!(
        "{} {}",
        request.method(),
        request.extensions().get::<axum::extract::MatchedPath>().map_or("(static)", |path| path.as_str())
    );
    let started = std::time::Instant::now();
    let (response, error) = REQUEST_ERROR
        .scope(std::cell::RefCell::new(None), async {
            let response = next.run(request).await;
            (response, REQUEST_ERROR.with(|slot| slot.take()))
        })
        .await;
    let status = response.status();
    if status.is_server_error() {
        let millis = started.elapsed().as_millis();
        eprintln!("[error] {route} -> {} after {millis} ms", status.as_u16());
        // 503 is the deliberate answer of a feature that is not configured.
        if status != StatusCode::SERVICE_UNAVAILABLE || error.is_some() {
            let repeats = {
                let mut seen = SERVER_ERROR_THROTTLE.lock().unwrap_or_else(|e| e.into_inner());
                match seen.get_mut(&route) {
                    Some((at, count)) if at.elapsed() < std::time::Duration::from_secs(60) => {
                        *count += 1;
                        None
                    }
                    _ => Some(seen.insert(route.clone(), (std::time::Instant::now(), 0)).map_or(0, |(_, n)| n)),
                }
            };
            if let Some(repeats) = repeats {
                let mut detail = format!("{route} -> {} ({millis} ms)", status.as_u16());
                if let Some(error) = error {
                    detail.push_str(&format!("; {}", error.chars().take(300).collect::<String>()));
                }
                if repeats > 0 {
                    detail.push_str(&format!("; {repeats} more since the last entry"));
                }
                let _ = audit(&pool, "server_error", None, Some(&detail), None).await;
            }
        }
    }
    response
}

/// Player and admin actions that are logged when they succeed. Minigame rounds are
/// not here: every stake and payout is already in the coin ledger.
pub(crate) fn activity_event(method: &axum::http::Method, route: &str) -> Option<&'static str> {
    Some(match (method.as_str(), route) {
        ("POST", "/api/players/{uuid}/skin") => "skin_uploaded",
        ("POST", "/api/players/{uuid}/privates/{block_index}/fuel") => "private_fuel_sent",
        ("POST", "/api/players/{uuid}/privates/{block_index}/withdraw") => "private_fuel_withdrawn",
        ("POST", "/api/players/{uuid}/privates/{block_index}/members") => "private_members_changed",
        ("POST", "/internal/private/buy") => "shop_private_bought",
        ("POST", "/internal/private/teleport") => "private_teleport",
        ("POST", "/internal/minershop/buy") => "shop_pickaxe_bought",
        ("POST", "/internal/raid/buy") => "shop_breach_charge_bought",
        ("POST", "/internal/raid/tnt") => "shop_raid_tnt_bought",
        ("POST", "/internal/economy/repair") => "shop_repair_bought",
        ("POST", "/internal/mine/enter") => "mine_entered",
        ("POST", "/internal/mine/cancel") => "mine_entry_cancelled",
        ("POST", "/internal/heads/drop") => "head_money_dropped",
        ("POST", "/internal/heads/claim") => "head_money_claimed",
        ("POST", "/internal/territory/alert") => "territory_alert",
        ("POST", "/api/players/{uuid}/inventory/marketplace" | "/internal/marketplace/sell") => "market_listed",
        ("POST", "/api/marketplace/{id}/buy" | "/internal/marketplace/buy") => "market_bought",
        ("POST", "/api/marketplace/{id}/cancel" | "/internal/marketplace/cancel") => "market_cancelled",
        ("POST", "/api/marketplace/{id}/gift") => "market_gifted",
        ("POST", "/api/admin/marketplace/listings/{id}/remove") => "admin_market_listing_removed",
        ("POST", "/api/bank/deposit") => "bank_deposit",
        ("POST", "/api/bank/withdraw") => "bank_withdraw",
        ("POST", "/internal/bank/action") => "bank_action",
        ("POST", "/api/parcels/send") => "mail_sent",
        ("POST", "/api/parcels/claim" | "/api/parcels/{id}/claim") => "mail_claimed",
        ("POST", "/api/clans/create") => "clan_created",
        ("POST", "/api/clans/invite") => "clan_invited",
        ("POST", "/api/clans/invites/{id}/accept") => "clan_joined",
        ("POST", "/api/clans/kick") => "clan_kicked",
        ("POST", "/api/clans/leave") => "clan_left",
        ("POST", "/api/clans/disband") => "clan_disbanded",
        ("POST", "/api/clans/promote") => "clan_promoted",
        ("POST", "/api/clans/bank/deposit") => "clan_bank_deposit",
        ("POST", "/api/clans/bank/withdraw") => "clan_bank_withdraw",
        ("POST", "/api/clans/relation") => "clan_relation_changed",
        ("POST", "/internal/clans/action") => "clan_action",
        ("POST", "/api/chat/conversations") => "chat_conversation_created",
        ("POST", "/api/chat/conversations/{id}/members") => "chat_members_added",
        _ => return None,
    })
}

/// The request fields worth logging. A list of what may be written, so passwords,
/// codes and message texts can never slip in with a new field.
pub(crate) const ACTIVITY_FIELDS: [&str; 26] = [
    "username", "player_username", "recipient_username", "target_username", "action", "tag", "name",
    "target_tag", "status", "relation", "amount", "coins", "quantity", "unit_price", "lot_price",
    "price", "block_index", "tier", "count", "kind", "uuid", "player_uuid", "sender_uuid", "world",
    "member", "members",
];
pub(crate) const ACTIVITY_MAX_BODY: usize = 64 * 1024;

pub(crate) fn describe_activity(body: &serde_json::Value, path: Option<&str>) -> String {
    let mut parts: Vec<String> = ACTIVITY_FIELDS
        .iter()
        .filter_map(|field| {
            let text = match body.get(field)? {
                serde_json::Value::Null => return None,
                serde_json::Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            Some(format!("{field}={}", sanitize_single_line(&text).chars().take(80).collect::<String>()))
        })
        .collect();
    parts.extend(path.map(|path| format!("path={path}")));
    parts.join(" ")
}

/// Logs who did what for the routes in `activity_event`, in one place instead of in
/// every handler.
pub(crate) async fn record_activity(State(pool): State<sqlx::PgPool>, request: Request, next: Next) -> Response {
    let route = request.extensions().get::<axum::extract::MatchedPath>().map(|path| path.as_str().to_owned());
    let Some(event) = route.as_deref().and_then(|route| activity_event(request.method(), route)) else {
        return next.run(request).await;
    };
    let (parts, body) = request.into_parts();
    let internal = parts.uri.path().starts_with("/internal/");
    let ip = (!internal).then(|| client_ip(&parts.headers));
    let path = route.is_some_and(|route| route.contains('{')).then(|| parts.uri.path().to_owned());
    let session = session_token_from_headers(&parts.headers).map(|token| hash_token(&token));
    // Known in advance from Content-Length; a body of unknown size is not read here.
    let small = axum::body::HttpBody::size_hint(&body)
        .upper()
        .is_some_and(|length| length <= ACTIVITY_MAX_BODY as u64);
    let is_json = parts
        .headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("application/json"));
    let (body, fields) = if small && is_json {
        match axum::body::to_bytes(body, ACTIVITY_MAX_BODY).await {
            Ok(bytes) => {
                let fields = serde_json::from_slice(&bytes).unwrap_or_default();
                (axum::body::Body::from(bytes), fields)
            }
            Err(_) => return StatusCode::BAD_REQUEST.into_response(),
        }
    } else {
        (body, serde_json::Value::Null)
    };

    let response = next.run(Request::from_parts(parts, body)).await;
    if response.status().is_success() {
        let uuid = ["uuid", "player_uuid"].iter().find_map(|k| fields.get(k)?.as_str()).map(str::to_lowercase);
        let user_id: Option<i64> = sqlx::query_scalar(
            "SELECT COALESCE((SELECT user_id FROM sessions WHERE token_hash = $1),
                             (SELECT user_id FROM minecraft_accounts WHERE uuid = $2 AND $1 IS NULL))",
        )
        .bind(session)
        .bind(uuid)
        .fetch_one(&pool)
        .await
        .unwrap_or_default();
        let detail = describe_activity(&fields, path.as_deref());
        let _ = audit(&pool, event, user_id, Some(&detail), ip.as_deref()).await;
    }
    response
}

/// Commands that carry a password or a code keep their name only.
pub(crate) fn redact_command(command: &str) -> String {
    let name = command.split_whitespace().next().unwrap_or_default();
    let base = name.trim_start_matches('/').rsplit(':').next().unwrap_or_default().to_lowercase();
    let secret = ["login", "l", "log", "register", "reg", "changepassword", "changepass", "cp", "unregister",
        "unreg", "authme", "email", "website", "staff", "captcha", "verification", "totp", "2fa"];
    if secret.contains(&base.as_str()) {
        format!("{name} ...")
    } else {
        command.chars().take(300).collect()
    }
}
