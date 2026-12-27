//! The signed-in user: session cookies, own profile and web presence.

use crate::*;

pub(crate) async fn current_user(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser
) -> Result<Json<Me>, StatusCode> {
    let row = sqlx
        ::query("SELECT id, displayed_nickname, email, login_displayed, is_admin, is_moderator, login, bank_coins, locale, avatar_data_url, bio FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&pool).await
        .map_err(|e| internal_error(e))?
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let db_admin: bool = row.try_get("is_admin").unwrap_or(false);
    let is_moderator: bool = row.try_get("is_moderator").unwrap_or(false);
    let email: String = row.try_get("email").map_err(|e| internal_error(e))?;
    let login: String = row.try_get("login").map_err(|e| internal_error(e))?;
    let is_admin = db_admin || check_admin_env(&email, &login);
    let owner_eligible = if cfg!(test) { is_admin } else { is_owner_login(&login) };
    let is_full_admin = is_admin && owner_eligible && is_session_elevated(&headers).await;
    let bank_coins: i64 = row.try_get("bank_coins").unwrap_or(0);
    let locale = normalize_locale(row.try_get::<Option<String>, _>("locale").unwrap_or(None).as_deref()).to_owned();
    let avatar_url: Option<String> = row.try_get("avatar_data_url").unwrap_or(None);
    let bio: String = row.try_get("bio").unwrap_or_default();
    Ok(
        Json(Me {
            id: row.try_get("id").map_err(|e| internal_error(e))?,
            displayed_nickname: row.try_get("displayed_nickname").map_err(|e| internal_error(e))?,
            email,
            login_displayed: row
                .try_get("login_displayed")
                .map_err(|e| internal_error(e))?,
            is_admin,
            is_moderator,
            is_full_admin,
            bank_coins,
            locale,
            avatar_url,
            bio,
        })
    )
}

pub(crate) async fn update_my_locale(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<LocaleUpdateInput>,
) -> Result<StatusCode, StatusCode> {
    let locale = parse_locale_strict(&input.locale).ok_or(StatusCode::BAD_REQUEST)?;
    sqlx::query("UPDATE users SET locale = $1 WHERE id = $2")
        .bind(locale)
        .bind(user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    Ok(StatusCode::NO_CONTENT)
}

const MAX_AVATAR_BYTES: usize = 256 * 1024;

pub(crate) fn validate_avatar_data_url(raw: &str) -> Result<String, StatusCode> {
    use base64::Engine;
    let trimmed = raw.trim();
    let (prefix, b64, kind) = if let Some(rest) = trimmed.strip_prefix("data:image/png;base64,") {
        ("data:image/png;base64,", rest, "png")
    } else if let Some(rest) = trimmed.strip_prefix("data:image/jpeg;base64,") {
        ("data:image/jpeg;base64,", rest, "jpeg")
    } else if let Some(rest) = trimmed.strip_prefix("data:image/webp;base64,") {
        ("data:image/webp;base64,", rest, "webp")
    } else {
        return Err(StatusCode::BAD_REQUEST);
    };

    if b64.is_empty() || b64.len() > (MAX_AVATAR_BYTES * 4) / 3 + 64 {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }

    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    if bytes.is_empty() || bytes.len() > MAX_AVATAR_BYTES {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }

    let magic_ok = match kind {
        "png" => bytes.len() >= 8 && &bytes[..8] == b"\x89PNG\r\n\x1a\n",
        "jpeg" => bytes.len() >= 3 && &bytes[..3] == b"\xFF\xD8\xFF",
        "webp" => bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        _ => false,
    };
    if !magic_ok {
        return Err(StatusCode::BAD_REQUEST);
    }

    Ok(format!("{prefix}{}", base64::engine::general_purpose::STANDARD.encode(&bytes)))
}

pub(crate) async fn update_my_profile(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<ProfileUpdateInput>,
) -> Result<Json<Me>, StatusCode> {
    let nickname = input.displayed_nickname.trim();
    if nickname.is_empty()
        || nickname.chars().count() > 32
        || nickname.chars().any(|ch| ch.is_control() || ch == '§')
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let bio = input.bio.trim();
    if bio.chars().count() > 280
        || bio.chars().any(|ch| (ch.is_control() && ch != '\n') || ch == '§')
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    sqlx::query("UPDATE users SET displayed_nickname = $1, bio = $2 WHERE id = $3")
        .bind(nickname)
        .bind(bio)
        .bind(user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    current_user(State(pool), headers, SessionUser { user_id }).await
}

pub(crate) async fn update_my_avatar(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<AvatarUpdateInput>,
) -> Result<Json<Me>, StatusCode> {
    let data_url = validate_avatar_data_url(&input.data_url)?;
    sqlx::query("UPDATE users SET avatar_data_url = $1 WHERE id = $2")
        .bind(data_url)
        .bind(user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    current_user(State(pool), headers, SessionUser { user_id }).await
}

pub(crate) async fn delete_my_avatar(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<StatusCode, StatusCode> {
    sqlx::query("UPDATE users SET avatar_data_url = NULL WHERE id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    Ok(StatusCode::NO_CONTENT)
}

// Web Presence tracking: stores last activity timestamp per user_id
pub(crate) static GLOBAL_WEB_PRESENCE: std::sync::LazyLock<tokio::sync::RwLock<std::collections::HashMap<i64, std::time::Instant>>> =
    std::sync::LazyLock::new(|| tokio::sync::RwLock::new(std::collections::HashMap::new()));

pub(crate) async fn record_web_presence(user_id: i64) {
    let mut map = GLOBAL_WEB_PRESENCE.write().await;
    map.insert(user_id, std::time::Instant::now());
}

pub(crate) async fn is_user_web_online(user_id: i64) -> bool {
    let map = GLOBAL_WEB_PRESENCE.read().await;
    if let Some(last) = map.get(&user_id) {
        last.elapsed() < std::time::Duration::from_secs(90)
    } else {
        false
    }
}

// A logged-in panel user, resolved from the session cookie. Any handler that takes
// `SessionUser` is treated as protected by the compiler.
pub(crate) struct SessionUser {
    pub(crate) user_id: i64,
}

impl FromRequestParts<sqlx::PgPool> for SessionUser {
    type Rejection = StatusCode;

    async fn from_request_parts(
        parts: &mut Parts,
        pool: &sqlx::PgPool
    ) -> Result<Self, Self::Rejection> {
        let token = session_token_from_headers(&parts.headers).ok_or(StatusCode::UNAUTHORIZED)?;
        let row = sqlx
            ::query(
                "SELECT s.user_id FROM sessions s
                 WHERE s.token_hash = $1
                   AND s.expires_at > now()
                   AND NOT EXISTS (
                       SELECT 1 FROM user_web_bans b
                       WHERE b.user_id = s.user_id AND (b.expires_at IS NULL OR b.expires_at > now())
                   )"
            )
            .bind(hash_token(&token))
            .fetch_optional(pool).await
            .map_err(|e| internal_error(e))?
            .ok_or(StatusCode::UNAUTHORIZED)?;
        let user_id: i64 = row
            .try_get("user_id")
            .map_err(|e| internal_error(e))?;
        record_web_presence(user_id).await;
        Ok(SessionUser { user_id })
    }
}

pub(crate) async fn optional_session_user_id(pool: &sqlx::PgPool, headers: &HeaderMap) -> Option<i64> {
    let token = session_token_from_headers(headers)?;
    let user_id: i64 = sqlx::query_scalar(
        "SELECT s.user_id FROM sessions s
         WHERE s.token_hash = $1
           AND s.expires_at > now()
           AND NOT EXISTS (
               SELECT 1 FROM user_web_bans b
               WHERE b.user_id = s.user_id AND (b.expires_at IS NULL OR b.expires_at > now())
           )"
    )
    .bind(hash_token(&token))
    .fetch_optional(pool)
    .await
    .ok()??;
    record_web_presence(user_id).await;
    Some(user_id)
}

// 32 bytes of OS randomness. This is a bearer credential, so it must be a CSPRNG.
pub(crate) fn new_session_token() -> Result<String, StatusCode> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| internal_error(e))?;
    Ok(hex::encode(bytes))
}

// Tokens have 256 bits of entropy, so a plain SHA-256 is the right way to store them.
// (Argon2 is for low-entropy passwords; using it here would only add latency.)
pub(crate) fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(&hasher.finalize()[..])
}

pub(crate) fn cookie_secure() -> bool {
    std::env::var("COOKIE_SECURE").map(|value| value != "false").unwrap_or(true)
}

pub(crate) fn session_cookie(token: &str) -> String {
    let secure = if cookie_secure() { "; Secure" } else { "" };
    format!(
        "session={token}; HttpOnly; Path=/; SameSite=Lax; Max-Age={}{secure}",
        SESSION_TTL_HOURS * 60 * 60
    )
}

pub(crate) fn cleared_session_cookie() -> String {
    let secure = if cookie_secure() { "; Secure" } else { "" };
    format!("session=; HttpOnly; Path=/; SameSite=Lax; Max-Age=0{secure}")
}

pub(crate) fn session_token_from_headers(headers: &HeaderMap) -> Option<String> {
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
pub(crate) struct SecurityView {
    pub(crate) email_verified: bool,
    pub(crate) email_delivery: &'static str,
}

pub(crate) fn smtp_mode() -> &'static str {
    match std::env::var("SMTP_HOST").ok().as_deref() {
        Some("mailpit") => "preview",
        Some(host) if !host.trim().is_empty() => "smtp",
        _ => "unavailable",
    }
}

pub(crate) async fn account_security(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser
) -> Result<Json<SecurityView>, StatusCode> {
    let verified = sqlx::query_scalar::<_, bool>("SELECT email_verified_at IS NOT NULL FROM users WHERE id = $1")
        .bind(user_id).fetch_one(&pool).await.map_err(|e| internal_error(e))?;
    Ok(Json(SecurityView { email_verified: verified, email_delivery: smtp_mode() }))
}

pub(crate) async fn security_budget(pool: &sqlx::PgPool, user_id: i64) -> Result<(), StatusCode> {
    match ip_limit_exceeded(pool, "security_user", 10, 900, &user_id.to_string()).await {
        Ok(None) => Ok(()),
        Ok(Some(_)) => Err(StatusCode::TOO_MANY_REQUESTS),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub(crate) fn password_matches(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|parsed| Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok())
}
