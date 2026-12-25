//! Linking a Minecraft account to a web account.

use crate::*;

pub(crate) fn link_code_ttl_seconds() -> i64 {
    env_i64("LINK_CODE_TTL_SECONDS", 300)
}

pub(crate) fn link_claim_ip_limit() -> i64 {
    env_i64("LINK_CLAIM_IP_LIMIT", 30)
}

pub(crate) fn link_claim_ip_window_seconds() -> i64 {
    env_i64("LINK_CLAIM_IP_WINDOW_SECONDS", 60)
}

// Codes are read aloud and typed in-game, so the alphabet drops the characters people
// confuse (I, L, O, U, 0, 1).
pub(crate) const LINK_CODE_ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTVWXYZ23456789";
pub(crate) const LINK_CODE_LENGTH: usize = 8;

pub(crate) fn new_link_code() -> Result<String, StatusCode> {
    let alphabet = LINK_CODE_ALPHABET;
    // Rejection sampling keeps every symbol equally likely.
    let limit = 256 / alphabet.len() * alphabet.len();
    let mut code = String::with_capacity(LINK_CODE_LENGTH);
    let mut bytes = [0u8; 64];
    while code.len() < LINK_CODE_LENGTH {
        getrandom::fill(&mut bytes).map_err(|e| internal_error(e))?;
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

pub(crate) fn is_uuid(value: &str) -> bool {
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

pub(crate) fn is_minecraft_username(value: &str) -> bool {
    let length = value.chars().count();
    (3..=20).contains(&length)
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.')
}

pub(crate) fn bearer_token(headers: &HeaderMap) -> Option<String> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let token = value.strip_prefix("Bearer ")?.trim();
    if token.is_empty() { None } else { Some(token.to_owned()) }
}

pub(crate) fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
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
pub(crate) fn require_service_token(headers: &HeaderMap) -> Result<(), StatusCode> {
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

/// Which log an event belongs to. The website filters by it and the Discord bot opens
/// one thread for each, so a new category also needs a name in both.
pub(crate) fn audit_category(event: &str) -> &'static str {
    match event {
        e if e.starts_with("anticheat") => "anticheat",
        "server_error" | "game_error" | "mail_failed" => "errors",
        e if e.starts_with("backup_") || e.starts_with("game_server_") => "server",
        "player_joined" | "player_left" | "mine_entered" | "mine_entry_cancelled" | "skin_uploaded" | "private_teleport"
        | "private_members_changed" | "territory_alert" | "chat_conversation_created"
        | "chat_members_added" => "activity",
        e if e.starts_with("clan_") => "activity",
        e if e.starts_with("market_") || e.starts_with("bank_") || e.starts_with("mail_")
            || e.starts_with("shop_") || e.starts_with("private_") || e.starts_with("admin_balance")
            || e.starts_with("admin_bank") || e.starts_with("admin_mail") || e.starts_with("admin_market")
            || e.starts_with("head_money_") || e == "quest_taken" => "economy",
        e if e.starts_with("login_") || e.contains("password") || e.starts_with("email_")
            || e.contains("session") || e.contains("elevation") || e == "logout"
            || e == "account_registered" || e == "admin_login_unlocked" => "auth",
        "admin_kick" | "admin_ban" | "admin_unban" | "admin_mute" | "admin_unmute" | "admin_teleport"
        | "admin_web_user_banned" | "admin_web_user_unbanned" | "admin_moderator_role_changed"
        | "staff_action_refused" | "staff_game_command" => "moderation",
        e if e.starts_with("report_") || e.starts_with("custom_role") || e.starts_with("staff_") => "moderation",
        e if e.contains("console") || e.contains("broadcast") || e.contains("whitelist")
            || e.contains("maintenance") || e.contains("world_action") || e.starts_with("news_") => "server",
        e if e.contains("link") => "links",
        _ => "other",
    }
}

/// `error` is something broken, `warning` is something an admin should look at.
/// Both are what the Telegram bot sends to the owners.
pub(crate) fn audit_level(event: &str) -> &'static str {
    match event {
        "server_error" | "game_error" | "mail_failed" | "backup_failed" | "backup_missing"
        | "game_server_offline" => "error",
        "login_locked" | "login_blocked_banned" | "admin_elevation_failed" | "admin_session_elevated"
        | "mc_password_reset_bad_password" | "discord_link_refused" | "staff_action_refused"
        | "admin_balance_adjustment" | "admin_bank_adjustment" | "admin_ban" | "admin_unban"
        | "admin_web_user_banned" | "admin_web_user_unbanned" | "admin_moderator_role_changed"
        | "admin_minecraft_unlinked" | "admin_mail_sent" | "admin_maintenance_toggle"
        | "admin_console_command" | "discord_console_command" | "ssh_console_command"
        | "staff_character_linked" | "game_server_lag" => "warning",
        e if e.starts_with("anticheat") => "warning",
        _ => "info",
    }
}

pub(crate) async fn audit(
    pool: &sqlx::PgPool,
    event: &str,
    user_id: Option<i64>,
    detail: Option<&str>,
    ip: Option<&str>
) -> Result<(), sqlx::Error> {
    sqlx
        ::query("INSERT INTO audit_log (event, user_id, detail, ip, category, level) VALUES ($1, $2, $3, $4, $5, $6)")
        .bind(event)
        .bind(user_id)
        .bind(detail)
        .bind(ip)
        .bind(audit_category(event))
        .bind(audit_level(event))
        .execute(pool).await?;
    Ok(())
}
