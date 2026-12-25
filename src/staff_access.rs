//! Who is an operator, a moderator or the owner, and elevated admin sessions.

use crate::*;

#[cfg(test)]
pub(crate) const DEFAULT_ADMIN_ELEVATION_HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$upueB/Wo/MyP1+pY/caseg$FRQ4hZmFFKN7N2WraZ4c7miJKQeqw+JTh3oiInBhJt8";
pub(crate) const ADMIN_ELEVATION_TTL: std::time::Duration = std::time::Duration::from_secs(4 * 3600);

pub(crate) static GLOBAL_ELEVATED_SESSIONS: std::sync::LazyLock<tokio::sync::RwLock<std::collections::HashMap<String, std::time::Instant>>> =
    std::sync::LazyLock::new(|| tokio::sync::RwLock::new(std::collections::HashMap::new()));

pub(crate) async fn is_session_elevated(headers: &HeaderMap) -> bool {
    let Some(token) = session_token_from_headers(headers) else {
        return false;
    };
    let token_hash = hash_token(&token);
    let map = GLOBAL_ELEVATED_SESSIONS.read().await;
    map.get(&token_hash)
        .is_some_and(|expires_at| *expires_at > std::time::Instant::now())
}

pub(crate) fn is_owner_login(login: &str) -> bool {
    let raw = std::env::var("ADMIN_OWNER_LOGINS")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "danila_teenager".to_owned());
    let candidate = login.trim();
    if candidate.is_empty() {
        return false;
    }
    raw.split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .any(|entry| entry.eq_ignore_ascii_case(candidate))
}

pub(crate) async fn is_user_owner_eligible(pool: &sqlx::PgPool, user_id: i64) -> Result<bool, StatusCode> {
    if cfg!(test) {
        return is_user_admin(pool, user_id).await;
    }
    let login: Option<String> = sqlx::query_scalar("SELECT login FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| internal_error(e))?;
    Ok(login.is_some_and(|l| is_owner_login(&l)))
}

pub(crate) async fn is_user_full_admin(pool: &sqlx::PgPool, user_id: i64, headers: &HeaderMap) -> Result<bool, StatusCode> {
    if !is_user_admin(pool, user_id).await? {
        return Ok(false);
    }
    if !is_user_owner_eligible(pool, user_id).await? {
        return Ok(false);
    }
    Ok(is_session_elevated(headers).await)
}

pub(crate) fn check_admin_env(email: &str, login: &str) -> bool {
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

pub(crate) async fn is_user_admin(pool: &sqlx::PgPool, user_id: i64) -> Result<bool, StatusCode> {
    let row = sqlx::query("SELECT is_admin, email, login FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| internal_error(e))?;
    let Some(row) = row else { return Ok(false); };
    let db_admin: bool = row.try_get("is_admin").unwrap_or(false);
    if db_admin {
        return Ok(true);
    }
    let email: String = row.try_get("email").unwrap_or_default();
    let login: String = row.try_get("login").unwrap_or_default();
    Ok(check_admin_env(&email, &login))
}

pub(crate) async fn resolve_staff_display_name(
    pool: &sqlx::PgPool,
    user_id: i64,
    fallback: &str,
) -> Result<String, StatusCode> {
    let name: Option<String> = sqlx::query_scalar(
        "SELECT COALESCE(NULLIF(TRIM(displayed_nickname), ''), login_displayed)
         FROM users
         WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback.to_string()))
}

pub(crate) async fn is_user_staff(pool: &sqlx::PgPool, user_id: i64) -> Result<bool, StatusCode> {
    let row = sqlx::query("SELECT is_admin, is_moderator, email, login FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| internal_error(e))?;
    let Some(row) = row else { return Ok(false); };
    let db_admin: bool = row.try_get("is_admin").unwrap_or(false);
    let db_mod: bool = row.try_get("is_moderator").unwrap_or(false);
    if db_admin || db_mod {
        return Ok(true);
    }
    let email: String = row.try_get("email").unwrap_or_default();
    let login: String = row.try_get("login").unwrap_or_default();
    Ok(check_admin_env(&email, &login))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum StaffRank {
    Player,
    Moderator,
    Admin,
}

pub(crate) fn staff_rank_of(row: &sqlx::postgres::PgRow) -> StaffRank {
    let email: String = row.try_get("email").unwrap_or_default();
    let login: String = row.try_get("login").unwrap_or_default();
    if row.try_get("is_admin").unwrap_or(false) || check_admin_env(&email, &login) || is_owner_login(&login) {
        StaffRank::Admin
    } else if row.try_get("is_moderator").unwrap_or(false) {
        StaffRank::Moderator
    } else {
        StaffRank::Player
    }
}

/// Staff may only act on someone below them. An admin, the owner included, is touched
/// by nobody but the owner in an unlocked session (`is_user_full_admin`).
pub(crate) async fn require_rank_above(
    pool: &sqlx::PgPool,
    headers: &HeaderMap,
    actor: i64,
    target: StaffRank,
) -> Result<(), StatusCode> {
    let allowed = match target {
        StaffRank::Player => true,
        StaffRank::Moderator => is_user_admin(pool, actor).await?,
        StaffRank::Admin => is_user_full_admin(pool, actor, headers).await?,
    };
    if !allowed {
        let _ = audit(pool, "staff_action_refused", Some(actor),
            Some(&format!("target is a {target:?}").to_lowercase()), Some(&client_ip(headers))).await;
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(())
}

/// Website account target. Acting on yourself is always allowed.
pub(crate) async fn require_authority_over_user(
    pool: &sqlx::PgPool,
    headers: &HeaderMap,
    actor: i64,
    target_user_id: i64,
) -> Result<(), StatusCode> {
    if actor == target_user_id {
        return Ok(());
    }
    let row = sqlx::query("SELECT is_admin, is_moderator, email, login FROM users WHERE id = $1")
        .bind(target_user_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| internal_error(e))?
        .ok_or(StatusCode::NOT_FOUND)?;
    require_rank_above(pool, headers, actor, staff_rank_of(&row)).await
}

/// Minecraft player target, matched by UUID or name through linked accounts and
/// dedicated staff characters. `include_self` is for lifting a punishment: staff
/// must not lift their own.
pub(crate) async fn require_authority_over_player(
    pool: &sqlx::PgPool,
    headers: &HeaderMap,
    actor: i64,
    uuid: Option<&str>,
    username: &str,
    include_self: bool,
) -> Result<(), StatusCode> {
    let uuid = uuid.map(|s| s.trim().to_lowercase()).filter(|s| is_uuid(s));
    let rows = sqlx::query(
        "SELECT u.id, u.is_admin, u.is_moderator, u.email, u.login
         FROM (SELECT user_id, uuid, username FROM minecraft_accounts
               UNION ALL SELECT user_id, uuid, username FROM staff_minecraft_accounts) a
         JOIN users u ON u.id = a.user_id
         WHERE a.uuid = $1 OR lower(a.username) = lower($2)",
    )
    .bind(uuid)
    .bind(username.trim())
    .fetch_all(pool)
    .await
    .map_err(|e| internal_error(e))?;
    let rank = rows
        .iter()
        .filter(|row| include_self || row.get::<i64, _>("id") != actor)
        .map(staff_rank_of)
        .max()
        .unwrap_or(StaffRank::Player);
    require_rank_above(pool, headers, actor, rank).await
}
