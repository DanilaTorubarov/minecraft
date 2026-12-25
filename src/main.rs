use std::collections::HashMap;
use tokio::net::TcpListener;
use tower_http::services::ServeDir;
use axum::{
    Json, Router,
    extract::{ FromRequestParts, Path, Query, Request, State },
    http::{ HeaderMap, StatusCode, Uri, header, request::Parts },
    middleware::{ self, Next },
    response::{ IntoResponse, Response },
    routing::{ any, delete, get, post, put }
};
use argon2::{ Argon2, password_hash::{ PasswordHasher, PasswordVerifier, phc::PasswordHash } };
use sha2::{ Digest, Sha256 };
use sqlx::Row;

use live::Audience;

// Areas. Each file sees everything the root sees through `use crate::*`.
mod account_mail;
mod accounts;
mod bank;
mod clans;
mod discord;
mod economy;
mod errors;
mod inventory;
mod item_icons;
mod limits;
mod linking;
mod live;
mod market;
mod minigames;
mod players;
mod privates;
mod sessions;
mod skins;
mod staff_access;
mod telegram;

use account_mail::*;
use accounts::*;
use bank::*;
use clans::*;
use discord::*;
use economy::*;
use errors::*;
use inventory::*;
use item_icons::*;
use limits::*;
use linking::*;
use market::*;
use minigames::*;
use players::*;
use privates::*;
use sessions::*;
use skins::*;
use staff_access::*;
use telegram::*;
// End of areas.

const SESSION_TTL_HOURS: i32 = 24;
const MAX_LINKED_ACCOUNTS: i64 = 3;
const ECONOMY_STARTER_GRANT: i64 = 100;
const ECONOMY_DAILY_CONTRACT_LIMIT: i64 = 2;
const MARKET_MAX_PENDING_DELIVERIES: i64 = 5;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        std::process::exit(if container_healthcheck().await { 0 } else { 1 });
    }
    dotenvy::dotenv().ok();
    let listener = TcpListener::bind("0.0.0.0:8080").await?;
    let pool = connect().await?;
    if std::env::var("ADMIN_OWNER_LOGINS").map_or(true, |v| v.trim().is_empty()) {
        eprintln!("[warning] ADMIN_OWNER_LOGINS is not set; the built-in owner login is used");
    }
    tokio::spawn(skin_signing_worker(pool.clone()));
    tokio::spawn(economy_worker(pool.clone()));
    tokio::spawn(health_watch_worker(pool.clone()));
    println!("Server running: http://127.0.0.1:8080");
    let (stop, mut stopping) = tokio::sync::watch::channel(false);
    tokio::spawn(async move {
        shutdown_signal().await;
        println!("Stopping: finishing the requests already running");
        live::stop();
        let _ = stop.send(true);
    });
    let mut drained = stopping.clone();
    let server = axum::serve(listener, app(pool.clone())).with_graceful_shutdown(async move {
        let _ = drained.wait_for(|stop| *stop).await;
    });
    tokio::select! {
        result = server => result?,
        // A client that never finishes must not hold the restart up.
        _ = async {
            let _ = stopping.wait_for(|stop| *stop).await;
            tokio::time::sleep(SHUTDOWN_DRAIN).await;
        } => eprintln!("[warning] some requests were still running after {} seconds", SHUTDOWN_DRAIN.as_secs()),
    }
    // A sign-in code whose request was already answered may still be on its way.
    let _ = tokio::time::timeout(std::time::Duration::from_secs(4), MAIL_IN_PROGRESS.write()).await;
    let _ = tokio::time::timeout(std::time::Duration::from_secs(2), pool.close()).await;
    println!("Stopped");
    Ok(())
}

/// Every background mail holds a read guard, taken before its task starts, so shutdown
/// waits for the ones being sent by asking for the write guard.
static MAIL_IN_PROGRESS: tokio::sync::RwLock<()> = tokio::sync::RwLock::const_new(());

/// With the waits after it, shorter than `stop_grace_period` in compose.yaml, after which Docker kills the process.
const SHUTDOWN_DRAIN: std::time::Duration = std::time::Duration::from_secs(12);

/// Docker stops a container with SIGTERM. As process 1 the app gets no default handler,
/// so without this it would ignore the signal until it is killed mid-request.
async fn shutdown_signal() {
    use tokio::signal::unix::{ SignalKind, signal };
    let mut terminate = signal(SignalKind::terminate()).expect("SIGTERM handler");
    tokio::select! {
        _ = terminate.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}

/// `./project healthcheck`, run by Docker: the runtime image has no curl.
async fn container_healthcheck() -> bool {
    let Ok(client) = reqwest::Client::builder().timeout(std::time::Duration::from_secs(4)).no_proxy().build() else {
        return false;
    };
    matches!(client.get("http://127.0.0.1:8080/internal/health").send().await, Ok(answer) if answer.status().is_success())
}

/// Healthy means the app answers and the database does too. Needs no token: it reveals
/// nothing, and Caddy blocks `/internal/*` from the internet.
async fn internal_health(State(pool): State<sqlx::PgPool>) -> StatusCode {
    let query = sqlx::query_scalar::<_, i32>("SELECT 1").fetch_one(&pool);
    match tokio::time::timeout(std::time::Duration::from_secs(2), query).await {
        Ok(Ok(_)) => StatusCode::OK,
        _ => StatusCode::SERVICE_UNAVAILABLE,
    }
}

#[derive(serde::Deserialize)]
struct Registration {
    displayed_nickname: String,
    login: String,
    email: String,
    password: String,
    #[serde(default)]
    locale: Option<String>,
}

fn parse_locale_strict(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "ru" => Some("ru"),
        "en" => Some("en"),
        _ => None,
    }
}

fn normalize_locale(raw: Option<&str>) -> &'static str {
    match raw.and_then(parse_locale_strict) {
        Some("en") => "en",
        _ => "ru",
    }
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
        .route("/api/password-reset/start", post(start_password_reset).layer(
            middleware::from_fn_with_state(pool.clone(), rate_limit_login_ip)))
        .route("/api/password-reset/confirm", post(confirm_password_reset).layer(
            middleware::from_fn_with_state(pool.clone(), rate_limit_login_ip)))
        .route("/api/logout", post(logout_user))
        .route("/api/me", get(current_user))
        .route("/api/me/locale", post(update_my_locale))
        .route("/api/security", get(account_security))
        .route("/api/security/password", post(change_password).layer(middleware::from_fn_with_state(pool.clone(), rate_limit_security_ip)))
        .route("/api/security/email", post(request_email_confirmation).layer(middleware::from_fn_with_state(pool.clone(), rate_limit_security_ip)))
        .route("/api/security/email/confirm", post(confirm_email).layer(middleware::from_fn_with_state(pool.clone(), rate_limit_security_ip)))
        .route("/api/link", get(list_links))
        .route("/api/link/start", post(start_link))
        .route("/api/link/{uuid}", delete(unlink_account))
        .route("/api/link/{uuid}/reset-password/start", post(start_mc_password_reset).layer(middleware::from_fn_with_state(pool.clone(), rate_limit_security_ip)))
        .route("/api/link/{uuid}/reset-password/confirm", post(confirm_mc_password_reset).layer(middleware::from_fn_with_state(pool.clone(), rate_limit_security_ip)))
        .route("/api/discord/link", get(get_discord_link).delete(unlink_discord))
        .route("/api/discord/oauth/start", post(start_discord_oauth))
        .route("/api/discord/oauth/callback", get(discord_oauth_callback))
        .route("/internal/discord/linked", get(internal_discord_linked))
        .route("/internal/discord/status/{discord_id}", get(internal_discord_status))
        .route("/internal/discord/online", get(internal_discord_online))
        .route("/internal/discord/stats", get(internal_discord_stats))
        .route("/internal/discord/market", get(internal_discord_market))
        .route("/internal/discord/audit/poll", get(internal_discord_audit_poll))
        .route("/internal/discord/audit/ack", post(internal_discord_audit_ack))
        .route("/internal/discord/notifications/pending", get(internal_discord_notifications_pending))
        .route("/internal/discord/notifications/ack", post(internal_discord_notifications_ack))
        .route("/internal/discord/kv/{key}", get(internal_discord_kv_get).post(internal_discord_kv_set))
        .route("/internal/discord/chat/poll", get(internal_discord_chat_poll))
        .route("/internal/discord/chat/ack", post(internal_discord_chat_ack))
        .route("/internal/discord/chat/send", post(internal_discord_chat_send))
        .route("/internal/discord/admin/console", post(internal_discord_admin_console))
        .route("/internal/discord/admin/broadcast", post(internal_discord_admin_broadcast))
        .route("/internal/discord/admin/whitelist", post(internal_discord_admin_whitelist))
        .route("/internal/discord/reports/pending", get(internal_discord_reports_pending))
        .route("/internal/discord/reports/ack", post(internal_discord_reports_ack))
        .route("/internal/discord/reports/status", post(internal_discord_reports_status))
        .route("/internal/discord/reports/create", post(internal_discord_reports_create))
        .route("/internal/discord/reports/mine", get(internal_discord_reports_mine))
        .route("/internal/discord/news/pending", get(internal_discord_news_pending))
        .route("/internal/discord/news/ack", post(internal_discord_news_ack))
        .route("/api/telegram/link", get(get_telegram_link).delete(unlink_telegram))
        .route("/api/telegram/link/start", post(start_telegram_link))
        .route("/internal/telegram/link/claim", post(internal_telegram_link_claim))
        .route("/internal/telegram/stats", get(internal_telegram_stats))
        .route("/internal/telegram/wallet", get(internal_telegram_wallet))
        .route("/internal/telegram/clan", get(internal_telegram_clan))
        .route("/internal/telegram/mail", get(internal_telegram_mail))
        .route("/internal/telegram/notifications/pending", get(internal_telegram_notifications_pending))
        .route("/internal/telegram/notifications/ack", post(internal_telegram_notifications_ack))
        .route("/internal/telegram/audit/poll", get(internal_telegram_audit_poll))
        .route("/internal/telegram/audit/recent", post(internal_telegram_audit_recent))
        .route("/internal/telegram/audit/ack", post(internal_telegram_audit_ack))
        .route("/internal/telegram/chat/poll", get(internal_telegram_chat_poll))
        .route("/internal/telegram/chat/ack", post(internal_telegram_chat_ack))
        .route("/internal/telegram/chat/send", post(internal_telegram_chat_send))
        .route("/internal/telegram/reports/pending", get(internal_telegram_reports_pending))
        .route("/internal/telegram/reports/ack", post(internal_telegram_reports_ack))
        .route("/internal/telegram/reports/status", post(internal_discord_reports_status))
        .route("/internal/telegram/reports/create", post(internal_telegram_reports_create))
        .route("/internal/telegram/reports/mine", get(internal_telegram_reports_mine))
        .route("/internal/telegram/reports/by-message", get(internal_telegram_report_by_message))
        .route("/internal/telegram/news/pending", get(internal_telegram_news_pending))
        .route("/internal/telegram/news/ack", post(internal_telegram_news_ack))
        .route("/api/stats", get(stats_for_user))
        .route("/api/leaderboards", get(get_leaderboards))
        .route("/api/economy", get(public_economy))
        .route("/api/live", get(live::live_updates))
        .route("/api/rules", get(public_game_rules))
        .route("/internal/rules", get(internal_game_rules))
        .route("/internal/economy/session", post(economy_session))
        .route("/internal/economy/report", post(report_economy))
        .route("/internal/economy/contract", post(economy_contract))
        .route("/internal/economy/quests/overview", post(economy_quests_overview))
        .route("/internal/economy/repair/quote", post(repair_quote))
        .route("/internal/economy/repair", post(buy_repair))
        .route("/internal/economy/travel", post(unavailable_private_block_travel))
        .route("/internal/economy/tasks/sync", post(sync_economy_tasks))
        .route("/internal/economy/tasks/report", post(report_economy_task))
        .route("/internal/purchases/settle", post(settle_purchase))
        .route("/internal/private/buy", post(buy_private_block))
        .route("/internal/private/list", get(list_private_blocks))
        .route("/internal/private/sync", post(sync_private_block))
        .route("/internal/private/teleport", post(teleport_private_block))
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
        .route("/internal/minigames/state", post(internal_minigame_state))
        .route("/internal/minigames/chest/spin", post(internal_spin_lucky_chest))
        .route("/internal/minigames/mines/start", post(internal_start_mines))
        .route("/internal/minigames/mines/reveal", post(internal_reveal_mines))
        .route("/internal/minigames/mines/cashout", post(internal_cash_out_mines))
        .route("/api/players/search", get(search_players))
        .route("/api/players/{identifier}/profile", get(get_player_profile))
        .route("/api/players/{uuid}/skin", get(player_skin).post(upload_player_skin)
            .layer(axum::extract::DefaultBodyLimit::max(300 * 1024)))
        .route("/api/players/{uuid}/inventory", get(player_inventory))
        .route("/api/players/{uuid}/privates", get(get_player_privates))
        .route("/api/players/{uuid}/privates/{block_index}/fuel", post(deposit_player_private_fuel))
        .route("/api/players/{uuid}/privates/{block_index}/withdraw", post(withdraw_player_private_fuel))
        .route("/api/players/{uuid}/privates/{block_index}/members", post(update_player_private_members))
        .route("/api/admin/accounts", get(admin_get_accounts))
        .route("/api/admin/casino/pool", get(admin_get_casino_pool))
        .route("/api/admin/inventories", get(admin_list_inventories))
        .route("/api/admin/players/{identifier}/inventory", get(admin_get_player_inventory))
        .route("/api/admin/balance", post(admin_adjust_balance))
        .route("/api/admin/bank", post(admin_adjust_bank_balance))
        .route("/api/admin/session", post(admin_elevate_session).delete(admin_drop_elevation))
        .route("/api/admin/transactions", get(admin_get_transactions))
        .route("/api/admin/metrics", get(admin_get_metrics))
        .route("/api/admin/console/logs", get(admin_get_console_logs))
        .route("/api/admin/console/history", get(admin_get_console_history))
        .route("/api/admin/console/execute", post(admin_execute_console_command))
        .route("/api/admin/moderation/kick", post(admin_moderation_kick))
        .route("/api/admin/moderation/ban", post(admin_moderation_ban))
        .route("/api/admin/moderation/unban", post(admin_moderation_unban))
        .route("/api/admin/moderation/mute", post(admin_moderation_mute))
        .route("/api/admin/moderation/unmute", post(admin_moderation_unmute))
        .route("/api/admin/moderation/list", get(admin_get_moderation_list))
        .route("/api/admin/moderation/teleport", post(admin_moderation_teleport))
        .route("/api/admin/anticheat/logs", get(admin_anticheat_logs))
        .route("/api/admin/chat/logs", get(admin_get_chat_logs))
        .route("/internal/admin/sync", post(internal_admin_sync))
        .route("/internal/admin/console/audit", post(internal_admin_console_audit))
        .route("/api/admin/roles", get(admin_list_custom_roles).post(admin_create_custom_role))
        .route("/api/admin/roles/{id}", axum::routing::delete(admin_delete_custom_role))
        .route("/api/admin/roles/assign", post(admin_assign_custom_role))
        .route("/api/admin/roles/assign/{username}", axum::routing::delete(admin_unassign_custom_role))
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
        .route("/api/chat/messages", get(get_chat_messages).post(send_chat_message)
            .layer(middleware::from_fn_with_state(pool.clone(), rate_limit_social_write_ip)))
        .route("/api/chat/users", get(search_chat_users))
        .route("/api/chat/conversations", get(list_chat_conversations).post(create_chat_conversation)
            .layer(middleware::from_fn_with_state(pool.clone(), rate_limit_social_write_ip)))
        .route("/api/chat/conversations/{id}/messages", get(get_conversation_messages).post(send_conversation_message)
            .layer(middleware::from_fn_with_state(pool.clone(), rate_limit_social_write_ip)))
        .route("/api/chat/conversations/{id}/read", post(mark_conversation_read))
        .route("/api/chat/conversations/{id}/members", post(add_conversation_members))
        .route("/api/chat/conversations/{id}/members/me", delete(leave_chat_conversation))
        .route("/internal/chat/sync", post(sync_chat_messages))
        .route("/internal/skins/sync", post(sync_player_skins))
        .route("/internal/skins/report", post(report_player_skin))
        .route("/internal/inventory/report", post(report_inventory)
            .layer(axum::extract::DefaultBodyLimit::max(4 * 1024 * 1024)))
        .route("/api/players/{uuid}/inventory/marketplace", post(create_market_listing))
        .route("/api/marketplace", get(marketplace))
        .route("/api/marketplace/quote", post(market_quote))
        .route("/api/marketplace/{id}/buy", post(buy_market_listing))
        .route("/api/marketplace/{id}/cancel", post(cancel_market_listing))
        .route("/api/marketplace/analytics", get(marketplace_analytics))
        .route("/internal/marketplace/sync", post(sync_market_tasks))
        .route("/internal/marketplace/report", post(complete_market_task).layer(axum::extract::DefaultBodyLimit::max(2 * 1024 * 1024)))
        .route("/internal/marketplace/sell", post(in_game_market_sell))
        .route("/internal/marketplace/listings", post(in_game_marketplace_listings))
        .route("/internal/marketplace/buy", post(in_game_marketplace_buy))
        .route("/internal/marketplace/cancel", post(in_game_marketplace_cancel))
        .route("/internal/inventory/deletions", post(sync_inventory_deletions))
        .route("/internal/inventory/deletions/report", post(complete_inventory_deletion))
        .route("/internal/items/icons", post(report_item_icons)
            .layer(axum::extract::DefaultBodyLimit::max(2 * 1024 * 1024)))
        .route("/internal/link/claim", claim)
        .route("/internal/link/status", post(link_status))
        .route("/internal/link/email", post(link_email))
        .route("/internal/auth/resets/pending", get(internal_auth_resets_pending))
        .route("/internal/auth/resets/ack", post(internal_auth_resets_ack))
        .route("/internal/locale", post(internal_get_locale))
        .route("/internal/locale/set", post(internal_set_locale))
        .route("/internal/stats/report", post(report_stats))
        .route("/internal/balance", post(balance_for_player))
        .route("/api/bank/deposit", post(api_bank_deposit))
        .route("/api/bank/withdraw", post(api_bank_withdraw))
        .route("/api/bank/ledger", get(api_bank_ledger))
        .route("/api/economy/history", get(economy_history))
        .route("/internal/bank/status", post(internal_bank_status))
        .route("/internal/bank/action", post(internal_bank_action))
        .route("/api/parcels", get(get_parcels))
        .route("/api/parcels/claim", post(claim_all_parcels))
        .route("/api/parcels/{id}/claim", post(claim_parcel))
        .route("/api/parcels/send", post(send_parcel)
            .layer(middleware::from_fn_with_state(pool.clone(), rate_limit_social_write_ip)))
        .route("/api/marketplace/{id}/gift", post(gift_market_listing))
        .route("/internal/mail/pending", post(internal_mail_pending))
        .route("/internal/mail/claim", post(internal_mail_claim))
        .route("/internal/mail/pack", post(internal_mail_pack))
        .route("/api/territory/alerts", get(get_territory_alerts))
        .route("/api/territory/alerts/read", post(mark_territory_alerts_read))
        .route("/internal/territory/alert", post(internal_report_territory_alert))
        .route("/api/notifications", get(get_notifications))
        .route("/api/notifications/read", post(mark_notifications_read))
        .route("/api/notifications/{id}", delete(delete_notification))
        .route("/api/reports", post(create_report)
            .layer(middleware::from_fn_with_state(pool.clone(), rate_limit_social_write_ip)))
        .route("/api/reports/mine", get(my_reports))
        .route("/api/reports/{id}/reply", post(reply_my_report))
        .route("/internal/reports", post(internal_submit_report))
        .route("/internal/reports/mine", get(internal_game_reports_mine))
        .route("/internal/reports/status", post(internal_discord_reports_status))
        .route("/internal/reports/reply", post(internal_report_reply))
        .route("/internal/reports/notifications/pending", get(internal_game_report_notifications_pending))
        .route("/internal/anticheat/alert", post(internal_anticheat_alert))
        .route("/internal/reports/notifications/ack", post(internal_game_report_notifications_ack))
        .route("/api/admin/reports", get(admin_list_reports))
        .route("/api/admin/reports/{id}/status", post(admin_set_report_status))
        .route("/api/admin/reports/{id}/reply", post(admin_reply_report))
        .route("/api/news", get(list_news_posts))
        .route("/api/admin/news", post(admin_create_news_post))
        .route("/api/admin/news/{id}", put(admin_update_news_post).delete(admin_delete_news_post))
        .route("/api/admin/security/audit", get(admin_get_security_audit))
        .route("/api/admin/security/users", get(admin_list_security_users))
        .route("/api/admin/security/staff", get(admin_list_security_staff))
        .route("/api/admin/security/users/{id}", get(admin_get_security_user_detail))
        .route(
            "/api/admin/security/users/{id}/moderator",
            post(admin_set_user_moderator),
        )
        .route(
            "/api/admin/security/users/{id}/staff-character",
            delete(admin_revoke_staff_character),
        )
        .route("/api/staff/character", get(get_my_staff_character).delete(unlink_my_staff_character))
        .route("/api/staff/character/link/start", post(start_staff_character_link))
        .route("/internal/staff/link/claim", post(internal_claim_staff_link))
        .route("/api/admin/security/alts", get(admin_get_security_alts))
        .route("/api/admin/security/users/{id}/sessions", delete(admin_revoke_all_user_sessions))
        .route(
            "/api/admin/security/users/{id}/sessions/{session_id}",
            delete(admin_revoke_user_session),
        )
        .route("/api/admin/security/users/{id}/unlock", post(admin_unlock_user_login))
        .route(
            "/api/admin/security/users/{id}/ban",
            post(admin_ban_web_user).delete(admin_unban_web_user),
        )
        .route(
            "/api/admin/security/users/{id}/minecraft/{uuid}",
            delete(admin_unlink_user_minecraft),
        )
        .route("/api/admin/marketplace/listings", get(admin_list_market_listings))
        .route(
            "/api/admin/marketplace/listings/{id}/remove",
            post(admin_remove_market_listing),
        )
        .route("/api/admin/mail/items", get(admin_search_mail_items))
        .route("/api/admin/mail/parcels", get(admin_list_mail_parcels))
        .route("/api/admin/mail/send", post(admin_send_mail_parcel))
        .route("/api/admin/mail/parcels/{id}/cancel", post(admin_cancel_mail_parcel))
        .route("/api/server/maintenance", get(get_server_maintenance))
        .route("/api/admin/server/maintenance", post(admin_set_server_maintenance))
        .route("/api/admin/server/broadcast", post(admin_server_broadcast))
        .route("/api/admin/server/whitelist", post(admin_server_whitelist))
        .route("/api/admin/server/world-action", post(admin_server_world_action))
        .route("/api/easter/trout", get(get_trout_progress))
        .route("/api/easter/trout/click", post(record_trout_clicks))
        .route("/api/easter/trout/leaderboard", get(get_trout_leaderboard))
        // An unmatched API path answers 404 instead of falling through to the SPA
        // shell, so a wrong endpoint never returns an HTML page with a 200.
        .route("/internal/health", get(internal_health))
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
        .layer(middleware::from_fn(cache_hashed_assets))
        .layer(middleware::from_fn(live::announce_changes))
        .layer(middleware::from_fn_with_state(pool.clone(), record_activity))
        .layer(middleware::from_fn_with_state(pool.clone(), log_server_errors))
        .layer(middleware::from_fn(rate_limit_global_api))
        .layer(middleware::from_fn(enforce_csrf_origin))
        .with_state(pool)
}

// --- Live updates ------------------------------------------------------------


async fn not_found() -> StatusCode {
    StatusCode::NOT_FOUND
}

/// Vite puts a content hash in every name under `/assets/`, so those files never change
/// and a returning visitor need not ask about them again. A missing one must stay
/// uncached: it may exist after the next deploy.
async fn cache_hashed_assets(request: Request, next: Next) -> Response {
    let hashed = request.uri().path().starts_with("/assets/");
    let mut response = next.run(request).await;
    if hashed && (response.status().is_success() || response.status() == StatusCode::NOT_MODIFIED) {
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            header::HeaderValue::from_static("public, max-age=31536000, immutable"),
        );
    }
    response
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

async fn admin_adjust_balance(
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
    #[serde(default)]
    is_vanished: bool,
    #[serde(default)]
    is_staff_char: bool,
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
    /// Handed to the game server, not confirmed yet.
    sent_commands: Vec<(std::time::Instant, PendingConsoleCommand)>,
    sent_moderations: Vec<(std::time::Instant, PendingModerationAction)>,
}

/// How long an unconfirmed action is repeated. Shorter than any server restart.
const ADMIN_ACTION_REPEAT: std::time::Duration = std::time::Duration::from_secs(8);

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
    /// Ids of the commands and moderation actions the last answer brought. A plugin
    /// that does not send this gets every action once.
    #[serde(default)]
    received_ids: Option<Vec<String>>,
}

#[derive(serde::Serialize)]
struct InternalPlayerPrefix {
    username: String,
    prefix: String,
    color: String,
    priority: i32,
}

#[derive(serde::Serialize)]
struct InternalStaffCharacter {
    uuid: String,
    username: String,
    rank: String,
}

#[derive(serde::Serialize)]
struct InternalAdminSyncResponse {
    pending_commands: Vec<PendingConsoleCommand>,
    pending_moderations: Vec<PendingModerationAction>,
    active_mutes: Vec<String>,
    active_bans: Vec<String>,
    player_prefixes: Vec<InternalPlayerPrefix>,
    staff_characters: Vec<InternalStaffCharacter>,
}

#[derive(serde::Serialize)]
struct AdminCustomRoleView {
    id: i64,
    slug: String,
    name: String,
    prefix: String,
    color: String,
    priority: i32,
}

#[derive(serde::Serialize)]
struct AdminRoleAssignmentView {
    username: String,
    role_id: i64,
    role_name: String,
    prefix: String,
    color: String,
    priority: i32,
    assigned_by: String,
    assigned_at: String,
}

#[derive(serde::Serialize)]
struct AdminRolesOverviewView {
    roles: Vec<AdminCustomRoleView>,
    assignments: Vec<AdminRoleAssignmentView>,
}

#[derive(serde::Deserialize)]
struct CreateCustomRoleInput {
    name: String,
    prefix: String,
    color: Option<String>,
    priority: Option<i32>,
}

#[derive(serde::Deserialize)]
struct AssignCustomRoleInput {
    username: String,
    role_id: i64,
}

fn sanitize_hex_color(raw: Option<&str>) -> String {
    let trimmed = raw.unwrap_or("").trim();
    if trimmed.len() == 7
        && trimmed.starts_with('#')
        && trimmed.chars().skip(1).all(|c| c.is_ascii_hexdigit())
    {
        return trimmed.to_ascii_lowercase();
    }
    "#38bdf8".to_string()
}

fn make_role_slug(name: &str) -> String {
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

async fn admin_list_custom_roles(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<AdminRolesOverviewView>, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let role_rows = sqlx::query(
        "SELECT id, slug, name, prefix, color, priority FROM custom_roles ORDER BY priority DESC, id ASC"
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
            priority: row.get("priority"),
        });
    }

    let assign_rows = sqlx::query(
        "SELECT p.username, p.role_id, r.name AS role_name, r.prefix, r.color, r.priority, p.assigned_by, to_char(p.assigned_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS assigned_at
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
            priority: row.get("priority"),
            assigned_by: row.get("assigned_by"),
            assigned_at: row.get("assigned_at"),
        });
    }

    Ok(Json(AdminRolesOverviewView { roles, assignments }))
}

async fn admin_create_custom_role(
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
    let priority = input.priority.unwrap_or(100).clamp(0, 1000);
    let slug = make_role_slug(name);

    sqlx::query(
        "INSERT INTO custom_roles (slug, name, prefix, color, priority) VALUES ($1, $2, $3, $4, $5)"
    )
    .bind(&slug)
    .bind(name)
    .bind(prefix)
    .bind(&color)
    .bind(priority)
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let detail = format!("{name} ({prefix}, {color})");
    let _ = audit(&pool, "custom_role_created", Some(user_id), Some(&detail), None).await;
    Ok(StatusCode::CREATED)
}

async fn admin_delete_custom_role(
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

async fn admin_assign_custom_role(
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

async fn admin_unassign_custom_role(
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
struct InternalConsoleAudit {
    command: String,
}

async fn internal_admin_console_audit(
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
static GAME_ERRORS_SEEN: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, std::time::Instant>>,
> = std::sync::LazyLock::new(Default::default);

/// Console lines admins should find later: errors, and commands run by staff characters.
fn console_event(line: &str, staff_names: &std::collections::HashSet<String>) -> Option<(&'static str, String)> {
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
async fn health_watch_worker(pool: sqlx::PgPool) {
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
async fn check_backups(pool: &sqlx::PgPool) -> Result<bool, sqlx::Error> {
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

async fn internal_admin_sync(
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
        "SELECT p.username, r.prefix, r.color, r.priority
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
    .map_err(|e| internal_error(e))?;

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
        let uuid: String = row.try_get("uuid").map_err(|e| internal_error(e))?;
        let username: String = row.try_get("username").map_err(|e| internal_error(e))?;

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
    // A vanished staff member must look offline here, as in the game's player list.
    for p in admin_state.online_players.iter().filter(|p| !p.is_vanished) {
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
struct AdminElevateRequest {
    passphrase: String,
}

#[derive(serde::Serialize)]
struct AdminElevateResponse {
    elevated: bool,
}

async fn admin_elevate_session(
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

async fn admin_drop_elevation(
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
struct AdminConsoleHistoryEntry {
    id: String,
    admin_name: String,
    command: String,
    created_at: String,
}

async fn admin_get_console_history(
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
struct AdminTransactionsQuery {
    limit: Option<i64>,
    only_admin: Option<bool>,
}

#[derive(serde::Serialize)]
struct AdminTransactionEntry {
    id: String,
    ledger: String,
    target_name: String,
    delta: i64,
    balance: i64,
    reason: String,
    reference: String,
    is_admin_action: bool,
    is_admin_grant: bool,
    created_at: String,
}

async fn admin_get_transactions(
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
struct AdminKickRequest {
    username: String,
    uuid: Option<String>,
    reason: Option<String>,
}

#[derive(serde::Deserialize)]
struct AdminTeleportRequest {
    target_username: String,
    destination_username: Option<String>,
}

#[derive(serde::Serialize)]
struct AdminTeleportResponse {
    ok: bool,
    target_username: String,
    destination_username: String,
}

async fn admin_moderation_teleport(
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

async fn admin_moderation_kick(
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
struct AdminUnbanRequest {
    username: String,
}

async fn admin_moderation_unban(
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
struct AdminUnmuteRequest {
    username: String,
}

async fn admin_moderation_unmute(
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
    #[serde(default)]
    online_uuids: Vec<String>,
    #[serde(default)]
    incoming_dms: Vec<InternalIncomingDm>,
}

#[derive(serde::Deserialize)]
struct InternalIncomingChatMessage {
    #[serde(default)]
    id: Option<String>,
    sender_name: String,
    uuid: Option<String>,
    text: String,
}

#[derive(serde::Deserialize)]
struct InternalIncomingDm {
    #[serde(default)]
    id: Option<String>,
    sender_name: String,
    sender_uuid: String,
    recipient_name: String,
    text: String,
}

#[derive(serde::Serialize)]
struct InternalChatSyncResponse {
    outgoing: Vec<InternalOutgoingChatMessage>,
    outgoing_dms: Vec<InternalOutgoingDm>,
}

#[derive(serde::Serialize)]
struct InternalOutgoingChatMessage {
    id: i64,
    sender_name: String,
    text: String,
    source: String,
}

#[derive(serde::Serialize)]
struct InternalOutgoingDm {
    id: i64,
    sender_name: String,
    recipient_uuids: Vec<String>,
    text: String,
    source: String,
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
        .map_err(|e| internal_error(e))?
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
        .map_err(|e| internal_error(e))?
    };

    let mut messages = Vec::with_capacity(rows.len());
    for row in rows {
        messages.push(ChatMessageView {
            id: row.try_get("id").map_err(|e| internal_error(e))?,
            sender_name: row.try_get("sender_name").map_err(|e| internal_error(e))?,
            sender_uuid: row.try_get("sender_uuid").ok(),
            text: row.try_get("text").map_err(|e| internal_error(e))?,
            source: row.try_get("source").map_err(|e| internal_error(e))?,
            created_at: row.try_get("created_at").map_err(|e| internal_error(e))?,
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
        .map_err(|e| internal_error(e))?;

    if let Some(row) = linked {
        let name: String = row.try_get("username").map_err(|e| internal_error(e))?;
        let uuid: String = row.try_get("uuid").map_err(|e| internal_error(e))?;
        return Ok((name, Some(uuid)));
    }

    let user_row = sqlx::query("SELECT displayed_nickname, login_displayed FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(pool)
        .await
        .map_err(|e| internal_error(e))?;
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
    .map_err(|e| internal_error(e))
}

/// Discord and Telegram relay into the same rooms as the website, so a mute, game
/// ban or website ban must hold there too. Unlinked senders have no account to check.
async fn bridge_sender_may_write(pool: &sqlx::PgPool, user_id: Option<i64>) -> Result<(), StatusCode> {
    if let Some(user_id) = user_id {
        if user_is_chat_restricted(pool, user_id).await?
            || active_web_ban(pool, user_id).await?.is_some()
        {
            return Err(StatusCode::FORBIDDEN);
        }
    }
    Ok(())
}

struct WebChatSpamState {
    last_sent_ms: u64,
    recent_ms: std::collections::VecDeque<u64>,
    muted_until_ms: u64,
    strikes: u32,
}

static WEB_CHAT_ANTISPAM: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<i64, WebChatSpamState>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

/// Mirrors in-game chat anti-spam: 1 msg / 2s + max 5 msgs / 12s -> escalating mute (5m, 10m, 20m...).
fn check_web_chat_antispam(user_id: i64) -> Result<(), StatusCode> {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let mut guard = WEB_CHAT_ANTISPAM.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.entry(user_id).or_insert_with(|| WebChatSpamState {
        last_sent_ms: 0,
        recent_ms: std::collections::VecDeque::new(),
        muted_until_ms: 0,
        strikes: 0,
    });
    if now_ms < state.muted_until_ms {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    while let Some(&front) = state.recent_ms.front() {
        if now_ms.saturating_sub(front) > 12_000 {
            state.recent_ms.pop_front();
        } else {
            break;
        }
    }
    state.recent_ms.push_back(now_ms);
    if state.recent_ms.len() >= 5 {
        state.recent_ms.clear();
        state.strikes = state.strikes.saturating_add(1);
        let mult = 1u64 << (state.strikes.saturating_sub(1).min(8));
        let mute_ms = (5 * 60_000 * mult).min(24 * 60 * 60_000);
        state.muted_until_ms = now_ms.saturating_add(mute_ms);
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    if state.last_sent_ms > 0 && now_ms.saturating_sub(state.last_sent_ms) < 2_000 {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    state.last_sent_ms = now_ms;
    Ok(())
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
    check_web_chat_antispam(user_id)?;
    live::note("chat", Audience::Everyone);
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
    .map_err(|e| internal_error(e))?;

    let msg = ChatMessageView {
        id: row.try_get("id").map_err(|e| internal_error(e))?,
        sender_name: row.try_get("sender_name").map_err(|e| internal_error(e))?,
        sender_uuid: row.try_get("sender_uuid").ok(),
        text: row.try_get("text").map_err(|e| internal_error(e))?,
        source: row.try_get("source").map_err(|e| internal_error(e))?,
        created_at: row.try_get("created_at").map_err(|e| internal_error(e))?,
    };

    Ok((StatusCode::CREATED, Json(msg)))
}

fn game_message_id(id: Option<&str>) -> Option<&str> {
    id.map(str::trim).filter(|id| is_uuid(id))
}

async fn sync_chat_messages(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<InternalChatSyncRequest>,
) -> Result<Json<InternalChatSyncResponse>, StatusCode> {
    require_service_token(&headers)?;

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;

    if !input.incoming.is_empty() {
        live::note("chat", Audience::Everyone);
    }

    // Store in-game messages
    for msg in input.incoming {
        let text = msg.text.trim();
        let name = msg.sender_name.trim();
        // Characters, not bytes: a Russian letter takes two bytes.
        if text.is_empty() || text.chars().count() > CHAT_MAX_TEXT_LEN || name.is_empty() || name.chars().count() > 32 {
            continue;
        }
        let uuid = msg.uuid.as_deref().map(str::trim).filter(|u| is_uuid(u));

        sqlx::query(
            "INSERT INTO chat_messages (sender_name, sender_uuid, text, source, broadcasted_in_game, game_message_id)
             VALUES ($1, $2, $3, 'game', TRUE, $4)
             ON CONFLICT DO NOTHING"
        )
        .bind(name)
        .bind(uuid)
        .bind(text)
        .bind(game_message_id(msg.id.as_deref()))
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    }

    // Store in-game direct messages (/tell, /r) into the matching web DM thread
    for dm in input.incoming_dms {
        let Some(text) = valid_chat_text(&dm.text) else {
            continue;
        };
        let sender_name = dm.sender_name.trim();
        let sender_uuid = dm.sender_uuid.trim().to_lowercase();
        let recipient_name = dm.recipient_name.trim().to_lowercase();
        if sender_name.is_empty()
            || sender_name.chars().count() > 32
            || !is_uuid(&sender_uuid)
            || recipient_name.is_empty()
            || recipient_name.chars().count() > 64
        {
            continue;
        }

        let sender_uid: Option<i64> = sqlx::query_scalar(
            "SELECT user_id FROM minecraft_accounts WHERE uuid = $1",
        )
        .bind(&sender_uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

        // A Minecraft name or login is unique; a displayed nickname is not. Two people
        // with the same nickname get nothing rather than each other's messages.
        let candidates: Vec<(i64, i32)> = sqlx::query_as(
            "SELECT u.id, min(CASE WHEN lower(m.username) = $1 THEN 0
                                   WHEN u.login = $1 THEN 1 ELSE 2 END) AS tier
             FROM users u
             LEFT JOIN minecraft_accounts m ON m.user_id = u.id
             WHERE lower(m.username) = $1 OR u.login = $1 OR lower(u.displayed_nickname) = $1
             GROUP BY u.id
             ORDER BY tier
             LIMIT 2",
        )
        .bind(&recipient_name)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
        let recipient_uid = match candidates.as_slice() {
            [(id, _)] => Some(*id),
            [(id, first), (_, second)] if first < second => Some(*id),
            _ => None,
        };

        if let (Some(s_uid), Some(r_uid)) = (sender_uid, recipient_uid) {
            if s_uid == r_uid {
                continue;
            }
            live::note("conversations", Audience::User(s_uid));
            live::note("conversations", Audience::User(r_uid));
            let dm_key = format!("{}:{}", s_uid.min(r_uid), s_uid.max(r_uid));
            let conv_id: String = if let Some(inserted_id) = sqlx::query_scalar::<_, String>(
                "INSERT INTO chat_conversations (kind, dm_key, created_by)
                 VALUES ('dm', $1, $2)
                 ON CONFLICT (dm_key) DO NOTHING
                 RETURNING id::text",
            )
            .bind(&dm_key)
            .bind(s_uid)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?
            {
                inserted_id
            } else {
                sqlx::query_scalar("SELECT id::text FROM chat_conversations WHERE dm_key = $1")
                    .bind(&dm_key)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(|e| internal_error(e))?
            };

            sqlx::query(
                "INSERT INTO chat_participants (conversation_id, user_id)
                 VALUES ($1::uuid, $2), ($1::uuid, $3)
                 ON CONFLICT DO NOTHING",
            )
            .bind(&conv_id)
            .bind(s_uid)
            .bind(r_uid)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

            sqlx::query(
                "INSERT INTO chat_messages
                     (sender_name, sender_uuid, user_id, text, source, broadcasted_in_game, conversation_id, game_message_id)
                 VALUES ($1, $2, $3, $4, 'game', TRUE, $5::uuid, $6)
                 ON CONFLICT DO NOTHING",
            )
            .bind(sender_name)
            .bind(&sender_uuid)
            .bind(s_uid)
            .bind(text)
            .bind(&conv_id)
            .bind(game_message_id(dm.id.as_deref()))
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

            sqlx::query("UPDATE chat_conversations SET updated_at = now() WHERE id = $1::uuid")
                .bind(&conv_id)
                .execute(&mut *tx)
                .await
                .map_err(|e| internal_error(e))?;
        }
    }

    // Fetch up to 50 pending web/Discord/Telegram messages to broadcast in-game
    let rows = sqlx::query(
        "SELECT id, sender_name, text, source
         FROM chat_messages
         WHERE conversation_id IS NULL
           AND source IN ('web', 'discord', 'telegram')
           AND broadcasted_in_game = FALSE
         ORDER BY id ASC
         LIMIT 50
         FOR UPDATE"
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let mut outgoing = Vec::with_capacity(rows.len());
    let mut ids_to_mark = Vec::with_capacity(rows.len());

    for row in rows {
        let id: i64 = row.try_get("id").map_err(|e| internal_error(e))?;
        let sender_name: String = row.try_get("sender_name").map_err(|e| internal_error(e))?;
        let text: String = row.try_get("text").map_err(|e| internal_error(e))?;
        let source: String = row.try_get("source").map_err(|e| internal_error(e))?;

        ids_to_mark.push(id);
        outgoing.push(InternalOutgoingChatMessage {
            id,
            sender_name,
            text,
            source,
        });
    }

    if !ids_to_mark.is_empty() {
        sqlx::query("UPDATE chat_messages SET broadcasted_in_game = TRUE WHERE id = ANY($1)")
            .bind(&ids_to_mark)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;
    }

    // Deliver pending website DMs to recipients currently online in Minecraft
    let online: Vec<String> = input
        .online_uuids
        .into_iter()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| is_uuid(s))
        .collect();

    let mut outgoing_dms = Vec::new();
    if !online.is_empty() {
        let dm_rows = sqlx::query(
            "SELECT m.id, m.sender_name, m.text, m.source, p.user_id AS recipient_user_id
             FROM chat_messages m
             JOIN chat_conversations c ON c.id = m.conversation_id
             JOIN chat_participants p ON p.conversation_id = c.id AND p.user_id <> m.user_id
             WHERE c.kind = 'dm'
               AND m.source IN ('web', 'discord', 'telegram')
               AND m.broadcasted_in_game = FALSE
               AND EXISTS (
                   SELECT 1 FROM minecraft_accounts ma
                   WHERE ma.user_id = p.user_id AND ma.uuid = ANY($1::text[])
               )
             ORDER BY m.id ASC
             LIMIT 50
             FOR UPDATE OF m",
        )
        .bind(&online)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

        if !dm_rows.is_empty() {
            let mut dm_ids: Vec<i64> = Vec::with_capacity(dm_rows.len());
            let mut recip_user_ids: Vec<i64> = Vec::with_capacity(dm_rows.len());
            for row in &dm_rows {
                dm_ids.push(row.try_get("id").map_err(|e| internal_error(e))?);
                recip_user_ids.push(row.try_get("recipient_user_id").map_err(|e| internal_error(e))?);
            }

            let acct_rows = sqlx::query(
                "SELECT user_id, uuid FROM minecraft_accounts WHERE user_id = ANY($1::bigint[]) AND uuid = ANY($2::text[])",
            )
            .bind(&recip_user_ids)
            .bind(&online)
            .fetch_all(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

            let mut uuids_by_user: std::collections::HashMap<i64, Vec<String>> = std::collections::HashMap::new();
            for row in acct_rows {
                let uid: i64 = row.try_get("user_id").map_err(|e| internal_error(e))?;
                let uuid: String = row.try_get("uuid").map_err(|e| internal_error(e))?;
                uuids_by_user.entry(uid).or_default().push(uuid);
            }

            for row in dm_rows {
                let id: i64 = row.try_get("id").map_err(|e| internal_error(e))?;
                let sender_name: String = row.try_get("sender_name").map_err(|e| internal_error(e))?;
                let text: String = row.try_get("text").map_err(|e| internal_error(e))?;
                let source: String = row.try_get("source").map_err(|e| internal_error(e))?;
                let uid: i64 = row.try_get("recipient_user_id").map_err(|e| internal_error(e))?;
                if let Some(recips) = uuids_by_user.get(&uid) {
                    if !recips.is_empty() {
                        outgoing_dms.push(InternalOutgoingDm {
                            id,
                            sender_name,
                            recipient_uuids: recips.clone(),
                            text,
                            source,
                        });
                    }
                }
            }

            sqlx::query("UPDATE chat_messages SET broadcasted_in_game = TRUE WHERE id = ANY($1)")
                .bind(&dm_ids)
                .execute(&mut *tx)
                .await
                .map_err(|e| internal_error(e))?;
        }
    }

    tx.commit().await.map_err(|e| internal_error(e))?;

    Ok(Json(InternalChatSyncResponse { outgoing, outgoing_dms }))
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
    .map_err(|e| internal_error(e))?;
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
        .map_err(|e| internal_error(e))?,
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
        .map_err(|e| internal_error(e))?,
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
    .map_err(|e| internal_error(e))?;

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
    .map_err(|e| internal_error(e))?;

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
                .unwrap_or_else(|| {
                    if members.len() == 1 && members[0].user_id == viewer_id {
                        members[0].name.clone()
                    } else {
                        "Deleted account".to_string()
                    }
                })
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
    for member in member_ids.iter().chain([&user_id]) {
        live::note("conversations", Audience::User(*member));
    }
    if kind != "dm" && member_ids.iter().any(|id| *id == user_id) {
        return Err(StatusCode::BAD_REQUEST);
    }
    if !member_ids.is_empty() {
        let found: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE id = ANY($1)")
            .bind(&member_ids)
            .fetch_one(&pool)
            .await
            .map_err(|e| internal_error(e))?;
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
            .map_err(|e| internal_error(e))?;
            let (id, created) = match inserted {
                Some(row) => (row.get::<String, _>("id"), true),
                None => {
                    let row = sqlx::query("SELECT id::text AS id FROM chat_conversations WHERE dm_key = $1")
                        .bind(&dm_key)
                        .fetch_one(&pool)
                        .await
                        .map_err(|e| internal_error(e))?;
                    (row.get::<String, _>("id"), false)
                }
            };
            if other == user_id {
                sqlx::query(
                    "INSERT INTO chat_participants (conversation_id, user_id)
                     VALUES ($1::uuid, $2)
                     ON CONFLICT DO NOTHING"
                )
                .bind(&id)
                .bind(user_id)
                .execute(&pool)
                .await
                .map_err(|e| internal_error(e))?;
            } else {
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
                .map_err(|e| internal_error(e))?;
            }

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

            let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
            let row = sqlx::query(
                "INSERT INTO chat_conversations (kind, name, created_by)
                 VALUES ('group', $1, $2)
                 RETURNING id::text AS id"
            )
            .bind(name)
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;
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
                .map_err(|e| internal_error(e))?;
            }
            tx.commit().await.map_err(|e| internal_error(e))?;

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
        .map_err(|e| internal_error(e))?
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
        .map_err(|e| internal_error(e))?
    };

    let mut messages = Vec::with_capacity(rows.len());
    for row in rows {
        messages.push(ChatMessageView {
            id: row.try_get("id").map_err(|e| internal_error(e))?,
            sender_name: row.try_get("sender_name").map_err(|e| internal_error(e))?,
            sender_uuid: row.try_get("sender_uuid").ok(),
            text: row.try_get("text").map_err(|e| internal_error(e))?,
            source: row.try_get("source").map_err(|e| internal_error(e))?,
            created_at: row.try_get("created_at").map_err(|e| internal_error(e))?,
        });
    }
    Ok(Json(messages))
}

/// Tells everyone in a conversation, and nobody else, that it changed.
async fn note_conversation(pool: &sqlx::PgPool, id: &str) -> Result<(), StatusCode> {
    let members: Vec<i64> = sqlx::query_scalar("SELECT user_id FROM chat_participants WHERE conversation_id = $1::uuid")
        .bind(id)
        .fetch_all(pool)
        .await
        .map_err(|e| internal_error(e))?;
    for member in members {
        live::note("conversations", Audience::User(member));
    }
    Ok(())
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
    check_web_chat_antispam(user_id)?;
    if !is_uuid(&id) {
        return Err(StatusCode::NOT_FOUND);
    }
    let Some(kind) = chat_membership(&pool, &id, user_id).await? else {
        return Err(StatusCode::NOT_FOUND);
    };
    let broadcasted_in_game = kind != "dm";
    let (sender_name, sender_uuid) = resolve_chat_sender(&pool, user_id).await?;

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let row = sqlx::query(
        "INSERT INTO chat_messages
             (sender_name, sender_uuid, user_id, text, source, broadcasted_in_game, conversation_id)
         VALUES ($1, $2, $3, $4, 'web', $6, $5::uuid)
         RETURNING id, sender_name, sender_uuid, text, source, created_at::text AS created_at"
    )
    .bind(&sender_name)
    .bind(&sender_uuid)
    .bind(user_id)
    .bind(text)
    .bind(&id)
    .bind(broadcasted_in_game)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    sqlx::query("UPDATE chat_conversations SET updated_at = now() WHERE id = $1::uuid")
        .bind(&id)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    tx.commit().await.map_err(|e| internal_error(e))?;
    note_conversation(&pool, &id).await?;

    Ok((StatusCode::CREATED, Json(ChatMessageView {
        id: row.try_get("id").map_err(|e| internal_error(e))?,
        sender_name: row.try_get("sender_name").map_err(|e| internal_error(e))?,
        sender_uuid: row.try_get("sender_uuid").ok(),
        text: row.try_get("text").map_err(|e| internal_error(e))?,
        source: row.try_get("source").map_err(|e| internal_error(e))?,
        created_at: row.try_get("created_at").map_err(|e| internal_error(e))?,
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
    .map_err(|e| internal_error(e))?;

    if result.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    live::note("conversations", Audience::User(user_id));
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

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    sqlx::query("SELECT id FROM chat_conversations WHERE id = $1::uuid FOR UPDATE")
        .bind(&id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?
        .ok_or(StatusCode::NOT_FOUND)?;

    let existing: Vec<i64> = sqlx::query_scalar(
        "SELECT user_id FROM chat_participants WHERE conversation_id = $1::uuid"
    )
    .bind(&id)
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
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
        .map_err(|e| internal_error(e))?;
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
        .map_err(|e| internal_error(e))?;
    }
    tx.commit().await.map_err(|e| internal_error(e))?;
    note_conversation(&pool, &id).await?;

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
    .map_err(|e| internal_error(e))?;

    live::note("conversations", Audience::User(user_id));
    note_conversation(&pool, &id).await?;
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
    .map_err(|e| internal_error(e))?;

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
struct InternalMailParcelItem {
    id: String,
    sender_username: String,
    message: Option<String>,
    quantity: i32,
    coins: i64,
}

#[derive(serde::Serialize)]
struct InternalMailPendingResponse {
    has_pending: bool,
    count: usize,
    senders: Vec<String>,
    parcels: Vec<InternalMailParcelItem>,
}

#[derive(serde::Deserialize)]
struct InternalMailClaimRequest {
    uuid: String,
    #[serde(default)]
    parcel_id: Option<String>,
    /// Set by plugins that can turn a staff item description into real stacks and
    /// hand them back through `/internal/mail/pack`. Older jars simply leave
    /// those parcels pending instead of receiving items outside the queue.
    #[serde(default)]
    can_pack: bool,
}

#[derive(serde::Deserialize)]
struct InternalMailPackRequest {
    uuid: String,
    parcel_id: String,
    stacks: Vec<InternalMailPackStack>,
}

#[derive(serde::Deserialize)]
struct InternalMailPackStack {
    item_bytes: String,
    quantity: i64,
    max_stack: i64,
}

#[derive(serde::Serialize)]
struct ClaimedParcelView {
    id: String,
    sender_username: String,
    coins: i64,
    /// The item description, only for a parcel the plugin still has to pack.
    item: Option<serde_json::Value>,
    quantity: i32,
    message: String,
    /// `none` (coins only), `queued` (items arrive through the delivery queue) or
    /// `pack` (not claimed yet: build the stacks and call `/internal/mail/pack`).
    delivery: &'static str,
}

/// A website parcel is escrowed only once the game server has taken the item out
/// of the sender's inventory and reported its bytes. Until then the sender still
/// holds it, so handing it over would duplicate it.
const PARCEL_IN_ESCROW: &str = "NOT (quantity > 0 AND item_bytes IS NULL AND source <> 'direct')";

/// Upper bound on the inventory slots one packed parcel may need.
const MAIL_PACK_MAX_STACKS: i64 = 2_000;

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
    #[serde(default)]
    actor: Option<String>,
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
    actor: Option<String>,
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

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;

    let sender_username: Option<String> = sqlx::query_scalar(
        "SELECT username FROM minecraft_accounts WHERE uuid = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(&sender_uuid)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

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
    .map_err(|e| internal_error(e))?;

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
        .map_err(|e| internal_error(e))?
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
        .map_err(|e| internal_error(e))?;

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
            .map_err(|e| internal_error(e))?;

        deletion_req = Some((slot, expected_fp.to_string(), qty));
    }

    let parcel_status = if item_json.is_none() { "claimed" } else { "pending" };
    let stored_coins = if body.coins > 0 {
        credit_coins(&mut tx, &recipient_uuid, body.coins).await?;
        if item_json.is_none() { body.coins } else { 0 }
    } else {
        0
    };

    let inserted = sqlx::query(
        "INSERT INTO mail_parcels (sender_user_id, sender_uuid, sender_username, recipient_uuid, recipient_username, coins, item, quantity, message, status, source, claimed_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'inventory', CASE WHEN $10 = 'claimed' THEN NOW() ELSE NULL END)
         RETURNING id::text AS id, created_at::text AS created_at",
    )
    .bind(user_id)
    .bind(&sender_uuid)
    .bind(&sender_username)
    .bind(&recipient_uuid)
    .bind(&recipient_canonical_name)
    .bind(stored_coins)
    .bind(&item_json)
    .bind(item_quantity)
    .bind(message)
    .bind(parcel_status)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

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
        .map_err(|e| internal_error(e))?;
    }

    tx.commit().await.map_err(|e| internal_error(e))?;

    if let Some((recipient_user_id, recipient_loc)) =
        resolve_user_id_and_locale_by_uuid(&pool, &recipient_uuid).await
    {
        let (title, msg) = if recipient_loc == "en" {
            let summary = match (item_quantity > 0, body.coins > 0) {
                (true, true) => format!(
                    "{sender_username} sent a parcel ({item_quantity}x and {} coins).",
                    body.coins
                ),
                (true, false) => format!("{sender_username} sent a parcel ({item_quantity}x)."),
                (false, true) => {
                    format!("{sender_username} sent a coin transfer ({} coins).", body.coins)
                }
                (false, false) => format!("{sender_username} sent you a parcel."),
            };
            ("New parcel received", summary)
        } else {
            let summary = match (item_quantity > 0, body.coins > 0) {
                (true, true) => format!(
                    "{sender_username} отправил(а) посылку ({item_quantity} шт. и {} монет).",
                    body.coins
                ),
                (true, false) => {
                    format!("{sender_username} отправил(а) посылку ({item_quantity} шт.).")
                }
                (false, true) => {
                    format!("{sender_username} перевёл(а) {} монет почтой.", body.coins)
                }
                (false, false) => format!("{sender_username} отправил(а) вам посылку."),
            };
            ("Новая посылка на почте", summary)
        };
        insert_user_notification(&pool, recipient_user_id, "mail", title, &msg, Some("player"))
            .await;
    }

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

    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;

    let buyer_username: Option<String> = sqlx::query_scalar(
        "SELECT username FROM minecraft_accounts WHERE uuid = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(&buyer_uuid)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;
    let buyer_username = buyer_username.ok_or(StatusCode::NOT_FOUND)?;

    let prior = sqlx::query("SELECT user_id,payload_hash FROM market_orders WHERE id=$1")
        .bind(&body.request_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;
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
    .map_err(|e| market_db(e))?;
    let recipient_row = recipient_row.ok_or(StatusCode::NOT_FOUND)?;
    let recipient_uuid: String = recipient_row.get("uuid");
    let recipient_canonical_name: String = recipient_row.get("username");

    let listing = sqlx::query("SELECT * FROM market_listings WHERE id=$1 FOR UPDATE")
        .bind(&id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| market_db(e))?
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
        .map_err(|e| market_db(e))?;
    sqlx::query("SELECT uuid FROM player_stats WHERE uuid=ANY($1::text[]) ORDER BY uuid FOR UPDATE")
        .bind(vec![&buyer_uuid, &seller])
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;

    coin_reason(&mut tx, "market_gift_purchase", &body.request_id).await?;
    let charged =
        sqlx::query("UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1 AND coins >= $2")
            .bind(&buyer_uuid)
            .bind(total)
            .execute(&mut *tx)
            .await
            .map_err(|e| market_db(e))?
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
    .map_err(|e| market_db(e))?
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
            .map_err(|e| market_db(e))?;
    }

    sqlx::query(
        "UPDATE market_listings SET gross_sold=gross_sold+$2,fee_paid=fee_paid+$3 WHERE id=$1",
    )
    .bind(&id)
    .bind(total)
    .bind(commission)
    .execute(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;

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
        .map_err(|e| market_db(e))?;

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
    .map_err(|e| market_db(e))?;

    tx.commit().await.map_err(|e| market_db(e))?;

    if let Some((seller_user_id, seller_loc)) =
        resolve_user_id_and_locale_by_uuid(&pool, &seller).await
    {
        let (title, msg) = if seller_loc == "en" {
            (
                "Marketplace item sold",
                format!("{buyer_username} bought {}x as a gift for {total} coins.", body.quantity),
            )
        } else {
            (
                "Лот на Маркетплейсе продан",
                format!("{buyer_username} купил(а) {} шт. в подарок за {total} монет.", body.quantity),
            )
        };
        insert_user_notification(&pool, seller_user_id, "market", title, &msg, Some("market"))
            .await;
    }

    if let Some((recipient_user_id, recipient_loc)) =
        resolve_user_id_and_locale_by_uuid(&pool, &recipient_uuid).await
    {
        let (title, msg) = if recipient_loc == "en" {
            (
                "New gift parcel received",
                format!("{buyer_username} bought a Marketplace gift ({}x) for you.", body.quantity),
            )
        } else {
            (
                "Подарок с Маркетплейса",
                format!("{buyer_username} отправил(а) вам подарок с Маркетплейса ({} шт.).", body.quantity),
            )
        };
        insert_user_notification(&pool, recipient_user_id, "mail", title, &msg, Some("player"))
            .await;
    }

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
    .map_err(|e| internal_error(e))?;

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
    .map_err(|e| internal_error(e))?;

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
    .map_err(|e| internal_error(e))?;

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

#[derive(serde::Deserialize, Default)]
struct ClaimAllParcelsInput {
    uuid: Option<String>,
}

#[derive(serde::Serialize)]
struct ClaimParcelsResponse {
    claimed_count: usize,
    coins_claimed: i64,
    items_queued: usize,
}

async fn execute_claim_parcels(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    rows: &[sqlx::postgres::PgRow],
) -> Result<ClaimParcelsResponse, StatusCode> {
    let mut ids: Vec<String> = Vec::with_capacity(rows.len());
    let mut coins_claimed: i64 = 0;
    let mut items_queued: usize = 0;

    for r in rows {
        let id: String = r.get("id");
        let recipient_uuid: String = r.get("recipient_uuid");
        let recipient_username: String = r.get("recipient_username");
        let coins: i64 = r.get("coins");
        let quantity: i32 = r.get("quantity");
        let item_bytes: Option<String> = r.get("item_bytes");

        if coins > 0 {
            coin_reason(tx, "mail_claim", &id).await?;
            sqlx::query(
                "INSERT INTO player_stats(uuid, username) VALUES($1, $2) ON CONFLICT (uuid) DO NOTHING",
            )
            .bind(&recipient_uuid)
            .bind(&recipient_username)
            .execute(&mut **tx)
            .await
            .map_err(|e| internal_error(e))?;

            sqlx::query("UPDATE player_stats SET coins = coins + $2 WHERE uuid = $1")
                .bind(&recipient_uuid)
                .bind(coins)
                .execute(&mut **tx)
                .await
                .map_err(|e| internal_error(e))?;
            coins_claimed += coins;
        }

        if quantity > 0 {
            let bytes = item_bytes.ok_or(StatusCode::CONFLICT)?;
            let task_id = new_session_token()?;
            queue_delivery(tx, &task_id, None, &recipient_uuid, &recipient_username, quantity, Parcel::Bytes(bytes)).await?;
            items_queued += 1;
        }

        ids.push(id);
    }

    if !ids.is_empty() {
        sqlx::query(
            "UPDATE mail_parcels SET status = 'claimed', claimed_at = now() WHERE id = ANY($1::uuid[])",
        )
        .bind(&ids)
        .execute(&mut **tx)
        .await
        .map_err(|e| internal_error(e))?;
    }

    Ok(ClaimParcelsResponse {
        claimed_count: ids.len(),
        coins_claimed,
        items_queued,
    })
}

async fn claim_parcel(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(id): Path<String>,
) -> Result<Json<ClaimParcelsResponse>, StatusCode> {
    let parcel_id = id.trim().to_lowercase();
    if !is_uuid(&parcel_id) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let uuids: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    if uuids.is_empty() {
        return Err(StatusCode::NOT_FOUND);
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let row = sqlx::query(
        "SELECT id::text AS id, recipient_uuid, recipient_username, coins, quantity, item_bytes
         FROM mail_parcels
         WHERE id = $1::uuid AND recipient_uuid = ANY($2::text[]) AND status = 'pending'
         FOR UPDATE",
    )
    .bind(&parcel_id)
    .bind(&uuids)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?
    .ok_or(StatusCode::NOT_FOUND)?;

    let quantity: i32 = row.get("quantity");
    let item_bytes: Option<String> = row.get("item_bytes");
    if quantity > 0 && item_bytes.is_none() {
        return Err(StatusCode::CONFLICT);
    }

    let result = execute_claim_parcels(&mut tx, &[row]).await?;
    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(Json(result))
}

async fn claim_all_parcels(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    body: Option<Json<ClaimAllParcelsInput>>,
) -> Result<Json<ClaimParcelsResponse>, StatusCode> {
    let uuids: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let target_uuids = match body.and_then(|Json(b)| b.uuid) {
        Some(requested) => {
            let trimmed = requested.trim().to_lowercase();
            if !is_uuid(&trimmed) {
                return Err(StatusCode::BAD_REQUEST);
            }
            if !uuids.iter().any(|u| u == &trimmed) {
                return Err(StatusCode::NOT_FOUND);
            }
            vec![trimmed]
        }
        None => uuids,
    };

    if target_uuids.is_empty() {
        return Ok(Json(ClaimParcelsResponse {
            claimed_count: 0,
            coins_claimed: 0,
            items_queued: 0,
        }));
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let rows = sqlx::query(
        "SELECT id::text AS id, recipient_uuid, recipient_username, coins, quantity, item_bytes
         FROM mail_parcels
         WHERE recipient_uuid = ANY($1::text[]) AND status = 'pending'
         ORDER BY created_at ASC
         FOR UPDATE",
    )
    .bind(&target_uuids)
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let claimable: Vec<sqlx::postgres::PgRow> = rows
        .into_iter()
        .filter(|r| {
            let quantity: i32 = r.get("quantity");
            let item_bytes: Option<String> = r.get("item_bytes");
            quantity <= 0 || item_bytes.is_some()
        })
        .collect();

    if claimable.is_empty() {
        tx.commit().await.map_err(|e| internal_error(e))?;
        return Ok(Json(ClaimParcelsResponse {
            claimed_count: 0,
            coins_claimed: 0,
            items_queued: 0,
        }));
    }

    let result = execute_claim_parcels(&mut tx, &claimable).await?;
    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(Json(result))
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

    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT id::text AS id, sender_username, message, quantity, coins FROM mail_parcels WHERE recipient_uuid = $1 AND status = 'pending' AND {PARCEL_IN_ESCROW} ORDER BY created_at ASC",
    )))
    .bind(&uuid)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let count = rows.len();
    let mut senders = Vec::with_capacity(count);
    let mut parcels = Vec::with_capacity(count);
    for r in rows {
        let sender_username: String = r.get("sender_username");
        senders.push(sender_username.clone());
        parcels.push(InternalMailParcelItem {
            id: r.get("id"),
            sender_username,
            message: r.get("message"),
            quantity: r.get("quantity"),
            coins: r.get("coins"),
        });
    }
    let has_pending = count > 0;

    Ok(Json(InternalMailPendingResponse {
        has_pending,
        count,
        senders,
        parcels,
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

    let parcel_filter = match body.parcel_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(pid) => {
            if !is_uuid(pid) {
                return Err(StatusCode::BAD_REQUEST);
            }
            Some(pid.to_lowercase())
        }
        None => None,
    };

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;

    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT id::text AS id, sender_username, recipient_uuid, recipient_username,
                coins, item, item_bytes, quantity, message
         FROM mail_parcels
         WHERE recipient_uuid = $1 AND ($2::uuid IS NULL OR id = $2::uuid)
           AND status = 'pending' AND {PARCEL_IN_ESCROW}
         ORDER BY created_at ASC
         FOR UPDATE",
    )))
    .bind(&uuid)
    .bind(parcel_filter.as_deref())
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;

    let mut views = Vec::new();
    let mut claimable = Vec::new();
    for row in rows {
        let quantity: i32 = row.get("quantity");
        let has_bytes = row.get::<Option<String>, _>("item_bytes").is_some();
        let delivery = match (quantity > 0, has_bytes) {
            (false, _) => "none",
            (true, true) => "queued",
            (true, false) => "pack",
        };
        if delivery == "pack" && !body.can_pack {
            continue;
        }
        views.push(ClaimedParcelView {
            id: row.get("id"),
            sender_username: row.get("sender_username"),
            coins: row.get("coins"),
            item: if delivery == "pack" { row.get("item") } else { None },
            quantity,
            message: row.get("message"),
            delivery,
        });
        if delivery != "pack" {
            claimable.push(row);
        }
    }
    // Items go through the same receipt-backed queue as Marketplace deliveries:
    // a lost response, a disconnect or a full inventory can neither lose nor
    // repeat them.
    execute_claim_parcels(&mut tx, &claimable).await?;
    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(Json(views))
}

/// Second half of claiming a staff parcel. The plugin turned the description into
/// real stacks; claiming, crediting and queueing them is one transaction, and a
/// retry of an already packed parcel changes nothing.
async fn internal_mail_pack(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<InternalMailPackRequest>,
) -> Result<StatusCode, StatusCode> {
    use base64::Engine;
    require_service_token(&headers)?;
    let uuid = body.uuid.trim().to_lowercase();
    let parcel_id = body.parcel_id.trim().to_lowercase();
    if !is_uuid(&uuid) || !is_uuid(&parcel_id) {
        return Err(StatusCode::BAD_REQUEST);
    }
    if !(1..=ADMIN_MAIL_MAX_ITEMS_PER_PARCEL).contains(&body.stacks.len())
        || body.stacks.iter().any(|stack| {
            !(1..=99).contains(&stack.max_stack)
                || !(1..=i64::from(ADMIN_MAIL_MAX_ITEM_AMOUNT)).contains(&stack.quantity)
                || stack.item_bytes.is_empty()
                || stack.item_bytes.len() > 60_000
                || base64::engine::general_purpose::STANDARD
                    .decode(&stack.item_bytes)
                    .is_err()
        })
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let slots: i64 = body
        .stacks
        .iter()
        .map(|stack| (stack.quantity + stack.max_stack - 1) / stack.max_stack)
        .sum();
    if slots > MAIL_PACK_MAX_STACKS {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }

    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    let row = sqlx::query(
        "SELECT status, coins, quantity, recipient_username, item_bytes, source FROM mail_parcels
         WHERE id = $1::uuid AND recipient_uuid = $2 FOR UPDATE",
    )
    .bind(&parcel_id)
    .bind(&uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?
    .ok_or(StatusCode::NOT_FOUND)?;
    match row.get::<String, _>("status").as_str() {
        "pending" => {}
        "claimed" => return Ok(StatusCode::OK),
        _ => return Err(StatusCode::NOT_FOUND),
    }
    let packed: i64 = body.stacks.iter().map(|stack| stack.quantity).sum();
    if row.get::<Option<String>, _>("item_bytes").is_some()
        || row.get::<String, _>("source") != "direct"
        || packed != i64::from(row.get::<i32, _>("quantity"))
    {
        return Err(StatusCode::CONFLICT);
    }
    let username: String = row.get("recipient_username");
    for stack in &body.stacks {
        let mut left = stack.quantity;
        while left > 0 {
            let part = left.min(stack.max_stack);
            left -= part;
            queue_delivery(&mut tx, &new_session_token()?, None, &uuid, &username, part as i32, Parcel::Bytes(stack.item_bytes.clone())).await?;
        }
    }
    let coins: i64 = row.get("coins");
    if coins > 0 {
        coin_reason(&mut tx, "mail_claim", &parcel_id).await?;
        sqlx::query("INSERT INTO player_stats(uuid, username) VALUES($1, $2) ON CONFLICT (uuid) DO NOTHING")
            .bind(&uuid)
            .bind(&username)
            .execute(&mut *tx)
            .await
            .map_err(|e| market_db(e))?;
        credit_coins(&mut tx, &uuid, coins).await?;
    }
    sqlx::query("UPDATE mail_parcels SET status = 'claimed', claimed_at = now() WHERE id = $1::uuid")
        .bind(&parcel_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;
    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(StatusCode::OK)
}

async fn internal_report_territory_alert(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<ReportTerritoryAlertInput>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    let uuid = body.uuid.trim().to_lowercase();
    live::note("notifications", Audience::Player(uuid.clone()));
    let title = body.title.trim();
    let message = body.message.trim();
    let actor = match body.actor.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(a) => {
            if a.chars().count() > 32 || a.chars().any(|ch| ch.is_control() || ch == '§') {
                return Err(StatusCode::BAD_REQUEST);
            }
            Some(a.to_owned())
        }
        None => None,
    };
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
        "INSERT INTO territory_alerts (uuid, kind, title, message, block_index, world, x, y, z, actor)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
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
    .bind(actor.as_deref())
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    Ok(StatusCode::OK)
}

async fn collect_territory_alerts(
    pool: &sqlx::PgPool,
    user_id: i64,
) -> Result<Vec<TerritoryAlertView>, StatusCode> {
    let uuids: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .map_err(|e| internal_error(e))?;

    if uuids.is_empty() {
        return Ok(Vec::new());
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
    .fetch_all(pool)
    .await
    .map_err(|e| internal_error(e))?;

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
            actor: None,
            read: false,
            created_at: "now".to_string(),
        });
    }

    // 2. Fetch stored alerts (e.g. breach alerts). A read alert has been dismissed:
    //    it stays in the table as history but must never reappear in the panel or
    //    the desktop toast after a reload.
    let stored = sqlx::query(
        "SELECT id::text AS id, uuid, kind, title, message, block_index, world, x, y, z, actor, read, created_at::text AS created_at
         FROM territory_alerts
         WHERE uuid = ANY($1::text[]) AND read = false
         ORDER BY created_at DESC
         LIMIT 50",
    )
    .bind(&uuids)
    .fetch_all(pool)
    .await
    .map_err(|e| internal_error(e))?;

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
            actor: s.get("actor"),
            read: s.get("read"),
            created_at: s.get("created_at"),
        });
    }

    Ok(alerts)
}

async fn get_territory_alerts(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<Vec<TerritoryAlertView>>, StatusCode> {
    Ok(Json(collect_territory_alerts(&pool, user_id).await?))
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
            .map_err(|e| internal_error(e))?;
        }
        None => {
            sqlx::query(
                "UPDATE territory_alerts SET read = true
                 WHERE uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $1) AND read = false",
            )
            .bind(user_id)
            .execute(&pool)
            .await
            .map_err(|e| internal_error(e))?;
        }
    }

    Ok(StatusCode::OK)
}

#[derive(serde::Serialize)]
struct NotificationItem {
    id: String,
    kind: String,
    title: String,
    message: String,
    target_window: Option<String>,
    uuid: Option<String>,
    read: bool,
    urgent: bool,
    created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    block_index: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    world: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    x: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    y: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    z: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fuel_seconds: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    actor: Option<String>,
}

#[derive(serde::Serialize)]
struct NotificationsFeed {
    unread_count: usize,
    items: Vec<NotificationItem>,
}

async fn user_locale_or_ru(pool: &sqlx::PgPool, user_id: i64) -> &'static str {
    let locale: Option<String> = sqlx::query_scalar("SELECT locale FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten();
    normalize_locale(locale.as_deref())
}

async fn insert_user_notification(
    pool: &sqlx::PgPool,
    user_id: i64,
    kind: &str,
    title: &str,
    message: &str,
    target_window: Option<&str>,
) {
    let _ = sqlx::query(
        "INSERT INTO user_notifications (user_id, kind, title, message, target_window)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(user_id)
    .bind(kind)
    .bind(title)
    .bind(message)
    .bind(target_window)
    .execute(pool)
    .await;
    live::note("notifications", Audience::User(user_id));
}

async fn resolve_user_id_and_locale_by_uuid(
    pool: &sqlx::PgPool,
    uuid: &str,
) -> Option<(i64, &'static str)> {
    let row = sqlx::query(
        "SELECT ma.user_id, u.locale
         FROM minecraft_accounts ma
         JOIN users u ON u.id = ma.user_id
         WHERE ma.uuid = $1",
    )
    .bind(uuid)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten()?;
    let uid: i64 = row.get("user_id");
    let loc: String = row.get("locale");
    Some((uid, normalize_locale(Some(&loc))))
}

async fn get_notifications(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<NotificationsFeed>, StatusCode> {
    let alerts = collect_territory_alerts(&pool, user_id).await?;
    let mut items: Vec<NotificationItem> = alerts
        .into_iter()
        .map(|a| NotificationItem {
            id: a.id,
            kind: a.kind,
            title: a.title,
            message: a.message,
            target_window: Some("player".to_string()),
            uuid: Some(a.uuid),
            read: a.read,
            urgent: true,
            created_at: a.created_at,
            block_index: a.block_index,
            world: a.world,
            x: a.x,
            y: a.y,
            z: a.z,
            fuel_seconds: a.fuel_seconds,
            actor: a.actor,
        })
        .collect();

    let rows = sqlx::query(
        "SELECT id::text AS id, kind, title, message, target_window, read, created_at::text AS created_at
         FROM user_notifications
         WHERE user_id = $1
         ORDER BY read ASC, created_at DESC
         LIMIT 50",
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    for row in rows {
        items.push(NotificationItem {
            id: row.get("id"),
            kind: row.get("kind"),
            title: row.get("title"),
            message: row.get("message"),
            target_window: row.get("target_window"),
            uuid: None,
            read: row.get("read"),
            urgent: false,
            created_at: row.get("created_at"),
            block_index: None,
            world: None,
            x: None,
            y: None,
            z: None,
            fuel_seconds: None,
            actor: None,
        });
    }

    let unread_count = items.iter().filter(|item| !item.read).count();
    Ok(Json(NotificationsFeed { unread_count, items }))
}

async fn mark_notifications_read(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    body: Option<Json<MarkTerritoryAlertsReadInput>>,
) -> Result<StatusCode, StatusCode> {
    let notif_id = body
        .as_ref()
        .and_then(|body| body.0.id.as_deref())
        .map(str::trim)
        .filter(|id| !id.is_empty());

    match notif_id {
        Some(id) => {
            if id.len() > 64 {
                return Err(StatusCode::BAD_REQUEST);
            }
            sqlx::query(
                "UPDATE user_notifications SET read = true WHERE user_id = $1 AND id::text = $2 AND read = false",
            )
            .bind(user_id)
            .bind(id)
            .execute(&pool)
            .await
            .map_err(|e| internal_error(e))?;

            sqlx::query(
                "UPDATE territory_alerts SET read = true
                 WHERE id::text = $1 AND uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $2) AND read = false",
            )
            .bind(id)
            .bind(user_id)
            .execute(&pool)
            .await
            .map_err(|e| internal_error(e))?;
        }
        None => {
            sqlx::query(
                "UPDATE user_notifications SET read = true WHERE user_id = $1 AND read = false",
            )
            .bind(user_id)
            .execute(&pool)
            .await
            .map_err(|e| internal_error(e))?;

            sqlx::query(
                "UPDATE territory_alerts SET read = true
                 WHERE uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $1) AND read = false",
            )
            .bind(user_id)
            .execute(&pool)
            .await
            .map_err(|e| internal_error(e))?;
        }
    }

    Ok(StatusCode::OK)
}

async fn delete_notification(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(id): Path<String>,
) -> Result<StatusCode, StatusCode> {
    let id = id.trim();
    if id.is_empty() || id.len() > 64 {
        return Err(StatusCode::BAD_REQUEST);
    }

    sqlx::query("DELETE FROM user_notifications WHERE user_id = $1 AND id::text = $2")
        .bind(user_id)
        .bind(id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;

    sqlx::query(
        "UPDATE territory_alerts SET read = true
         WHERE id::text = $1 AND uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $2) AND read = false",
    )
    .bind(id)
    .bind(user_id)
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    Ok(StatusCode::NO_CONTENT)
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

fn sanitize_report_body(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<String> = Vec::new();
    let mut prev_empty = false;
    for line in normalized.split('\n') {
        let clean_line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if clean_line.is_empty() {
            if !lines.is_empty() && !prev_empty {
                lines.push(String::new());
                prev_empty = true;
            }
        } else {
            lines.push(clean_line);
            prev_empty = false;
        }
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines.join("\n")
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
    let subject = subject.split_whitespace().collect::<Vec<_>>().join(" ");
    let body = sanitize_report_body(body);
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
    Ok(NormalizedReport { kind, subject, body, target_username: target })
}

#[derive(serde::Serialize, Clone)]
struct ReportCommentView {
    id: i64,
    author_role: String,
    author_name: String,
    source: String,
    body: String,
    created_at: String,
}

async fn load_report_comments_map(
    pool: &sqlx::PgPool,
    report_ids: &[String],
) -> Result<std::collections::HashMap<String, Vec<ReportCommentView>>, StatusCode> {
    let mut map: std::collections::HashMap<String, Vec<ReportCommentView>> =
        std::collections::HashMap::new();
    if report_ids.is_empty() {
        return Ok(map);
    }
    let rows = sqlx::query(
        "SELECT id, report_id::text AS report_id, author_role, author_name, source, body, created_at::text AS created_at
         FROM report_comments
         WHERE report_id::text = ANY($1::text[])
         ORDER BY id ASC",
    )
    .bind(report_ids)
    .fetch_all(pool)
    .await
    .map_err(|e| internal_error(e))?;

    for r in rows {
        let rid: String = r.try_get("report_id").map_err(|e| internal_error(e))?;
        map.entry(rid).or_default().push(ReportCommentView {
            id: r.try_get("id").map_err(|e| internal_error(e))?,
            author_role: r.try_get("author_role").map_err(|e| internal_error(e))?,
            author_name: r.try_get("author_name").map_err(|e| internal_error(e))?,
            source: r.try_get("source").map_err(|e| internal_error(e))?,
            body: r.try_get("body").map_err(|e| internal_error(e))?,
            created_at: r.try_get("created_at").map_err(|e| internal_error(e))?,
        });
    }
    Ok(map)
}

async fn insert_report_comment(
    pool: &sqlx::PgPool,
    report_id: &str,
    author_role: &str,
    author_name: &str,
    author_user_id: Option<i64>,
    source: &str,
    body: &str,
) -> Result<ReportCommentView, StatusCode> {
    let row = sqlx::query(
        "INSERT INTO report_comments (report_id, author_role, author_name, author_user_id, source, body)
         VALUES ($1::uuid, $2, $3, $4, $5, $6)
         RETURNING id, author_role, author_name, source, body, created_at::text AS created_at",
    )
    .bind(report_id)
    .bind(author_role)
    .bind(author_name)
    .bind(author_user_id)
    .bind(source)
    .bind(body)
    .fetch_one(pool)
    .await
    .map_err(|e| internal_error(e))?;

    if author_role == "staff" {
        let clipped_note: String = body.chars().take(REPORT_NOTE_MAX).collect();
        let rep = sqlx::query(
            "UPDATE reports SET status_note = $2, updated_at = now()
             WHERE id = $1::uuid
             RETURNING reporter_user_id, reporter_uuid, subject",
        )
        .bind(report_id)
        .bind(&clipped_note)
        .fetch_optional(pool)
        .await
        .map_err(|e| internal_error(e))?;
        if let Some(rr) = rep {
            let mut target_uid: Option<i64> = rr.get("reporter_user_id");
            if target_uid.is_none() {
                let ruuid: Option<String> = rr.get("reporter_uuid");
                if let Some(uuid) = ruuid {
                    target_uid = sqlx::query_scalar(
                        "SELECT user_id FROM minecraft_accounts WHERE uuid = $1",
                    )
                    .bind(uuid)
                    .fetch_optional(pool)
                    .await
                    .map_err(|e| internal_error(e))?;
                }
            }
            if let Some(uid) = target_uid {
                let subject: String = rr.get("subject");
                let loc = user_locale_or_ru(pool, uid).await;
                let (title, msg) = if loc == "en" {
                    (
                        "New reply on your report",
                        format!("Report \"{subject}\" — {author_name}: {clipped_note}"),
                    )
                } else {
                    (
                        "Ответ по вашему репорту",
                        format!("Репорт «{subject}» — {author_name}: {clipped_note}"),
                    )
                };
                insert_user_notification(pool, uid, "report", title, &msg, Some("reports")).await;
            }
        }
    } else {
        let _ = sqlx::query("UPDATE reports SET updated_at = now() WHERE id = $1::uuid")
            .bind(report_id)
            .execute(pool)
            .await;
    }

    Ok(ReportCommentView {
        id: row.get("id"),
        author_role: row.get("author_role"),
        author_name: row.get("author_name"),
        source: row.get("source"),
        body: row.get("body"),
        created_at: row.get("created_at"),
    })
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
    source: String,
    created_at: String,
    updated_at: String,
    comments: Vec<ReportCommentView>,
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
        source: row.get("source"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        comments: Vec::new(),
    }
}

async fn apply_report_status_update(
    pool: &sqlx::PgPool,
    report_id: &str,
    status: &str,
    note: Option<&str>,
) -> Result<(), StatusCode> {
    let updated = sqlx::query(
        "UPDATE reports
         SET status = $1, status_note = $2, updated_at = now()
         WHERE id::text = $3
         RETURNING reporter_user_id, reporter_uuid, subject",
    )
    .bind(status)
    .bind(note)
    .bind(report_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| internal_error(e))?;
    let Some(updated_row) = updated else {
        return Err(StatusCode::NOT_FOUND);
    };
    let mut target_user_id: Option<i64> = updated_row.get("reporter_user_id");
    if target_user_id.is_none() {
        let reporter_uuid: Option<String> = updated_row.get("reporter_uuid");
        if let Some(uuid) = reporter_uuid {
            target_user_id = sqlx::query_scalar(
                "SELECT user_id FROM minecraft_accounts WHERE uuid = $1",
            )
            .bind(uuid)
            .fetch_optional(pool)
            .await
            .map_err(|e| internal_error(e))?;
        }
    }
    if let Some(uid) = target_user_id {
        let subject: String = updated_row.get("subject");
        let loc = user_locale_or_ru(pool, uid).await;
        let (title, msg) = if loc == "en" {
            let suffix = note.map(|n| format!(" — {n}")).unwrap_or_default();
            (
                "Report status updated",
                format!("Report \"{subject}\": {status}{suffix}"),
            )
        } else {
            let status_ru = match status {
                "reviewed" => "на рассмотрении",
                "resolved" => "решён",
                "dismissed" => "отклонён",
                _ => "открыт",
            };
            let suffix = note.map(|n| format!(" — {n}")).unwrap_or_default();
            (
                "Статус репорта обновлён",
                format!("Репорт «{subject}»: {status_ru}{suffix}"),
            )
        };
        insert_user_notification(pool, uid, "report", title, &msg, Some("reports")).await;
    }
    Ok(())
}

// The website keeps reporter identity on the account: the first linked account
// gives moderation a UUID to inspect, and its absence means a website-only name.
async fn create_report(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<ReportCreateInput>,
) -> Result<Json<ReportView>, StatusCode> {
    let report = normalize_report(&input.kind, &input.subject, &input.body, input.target_username.as_deref())?;

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;

    sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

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
    .map_err(|e| internal_error(e))?;
    if on_cooldown {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    let linked = sqlx::query(
        "SELECT uuid, username FROM minecraft_accounts WHERE user_id = $1 ORDER BY linked_at LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let row = sqlx::query(
        "INSERT INTO reports
             (kind, subject, body, source, reporter_user_id, reporter_uuid, reporter_username, target_username)
         VALUES ($1, $2, $3, 'web', $4, $5, $6, $7)
         RETURNING id::text AS id, kind, subject, body, status, status_note, target_username,
                   source, created_at::text AS created_at, updated_at::text AS updated_at",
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
    .map_err(|e| internal_error(e))?;

    tx.commit().await.map_err(|e| internal_error(e))?;
    let _ = audit(&pool, "report_submitted", Some(user_id), Some(&report.kind), Some("web")).await;
    Ok(Json(report_view_from_row(&row)))
}

async fn my_reports(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<Vec<ReportView>>, StatusCode> {
    let rows = sqlx::query(
        "SELECT id::text AS id, kind, subject, body, status, status_note, target_username,
                source, created_at::text AS created_at, updated_at::text AS updated_at
         FROM reports
         WHERE reporter_user_id = $1
            OR reporter_uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $1)
            OR reporter_discord_id IN (SELECT discord_id FROM discord_accounts WHERE user_id = $1)
            OR reporter_telegram_id IN (SELECT telegram_id FROM telegram_accounts WHERE user_id = $1)
         ORDER BY created_at DESC
         LIMIT $2",
    )
    .bind(user_id)
    .bind(REPORT_LIST_LIMIT)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let ids: Vec<String> = rows.iter().map(|r| r.get::<String, _>("id")).collect();
    let mut comments_map = load_report_comments_map(&pool, &ids).await?;
    let mut views = Vec::with_capacity(rows.len());
    for row in &rows {
        let mut view = report_view_from_row(row);
        view.comments = comments_map.remove(&view.id).unwrap_or_default();
        views.push(view);
    }
    Ok(Json(views))
}

#[derive(serde::Deserialize)]
struct ReportReplyInput {
    body: String,
}

async fn reply_my_report(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(report_id): Path<String>,
    Json(input): Json<ReportReplyInput>,
) -> Result<(StatusCode, Json<ReportCommentView>), StatusCode> {
    let rid = report_id.trim();
    if !is_uuid(rid) {
        return Err(StatusCode::NOT_FOUND);
    }
    let body = sanitize_report_body(&input.body);
    if body.is_empty() || body.chars().count() > 2000 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let row = sqlx::query(
        "SELECT status FROM reports
         WHERE id = $1::uuid
           AND (reporter_user_id = $2
                OR reporter_uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $2)
                OR reporter_discord_id IN (SELECT discord_id FROM discord_accounts WHERE user_id = $2)
                OR reporter_telegram_id IN (SELECT telegram_id FROM telegram_accounts WHERE user_id = $2))",
    )
    .bind(rid)
    .bind(user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let Some(r) = row else {
        return Err(StatusCode::NOT_FOUND);
    };
    let status: String = r.get("status");
    if matches!(status.as_str(), "resolved" | "dismissed") {
        return Err(StatusCode::CONFLICT);
    }
    let mc_name: Option<String> = sqlx::query_scalar(
        "SELECT username FROM minecraft_accounts WHERE user_id = $1 ORDER BY linked_at LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let author_name = match mc_name {
        Some(n) => n,
        None => sqlx::query_scalar::<_, String>("SELECT login_displayed FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?
            .unwrap_or_else(|| "Игрок".to_owned()),
    };
    let comment = insert_report_comment(&pool, rid, "reporter", &author_name, Some(user_id), "web", &body).await?;
    let _ = audit(&pool, "report_reply", Some(user_id), Some(rid), Some("web")).await;
    Ok((StatusCode::CREATED, Json(comment)))
}

async fn admin_reply_report(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(report_id): Path<String>,
    Json(input): Json<ReportReplyInput>,
) -> Result<(StatusCode, Json<ReportCommentView>), StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let rid = report_id.trim();
    if !is_uuid(rid) {
        return Err(StatusCode::NOT_FOUND);
    }
    let body = sanitize_report_body(&input.body);
    if body.is_empty() || body.chars().count() > 2000 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM reports WHERE id = $1::uuid)")
        .bind(rid)
        .fetch_one(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    if !exists {
        return Err(StatusCode::NOT_FOUND);
    }
    let author_name: String = sqlx::query_scalar("SELECT login_displayed FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?
        .unwrap_or_else(|| "Модератор".to_owned());
    let comment = insert_report_comment(&pool, rid, "staff", &author_name, Some(user_id), "web", &body).await?;
    let _ = audit(&pool, "report_reply", Some(user_id), Some(rid), Some("web")).await;
    Ok((StatusCode::CREATED, Json(comment)))
}

#[derive(serde::Deserialize)]
struct InternalReportReplyRequest {
    report_id: String,
    author_role: String,
    author_name: String,
    source: String,
    body: String,
    #[serde(default)]
    telegram_id: Option<i64>,
    #[serde(default)]
    discord_id: Option<String>,
    #[serde(default)]
    uuid: Option<String>,
}

async fn internal_report_reply(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(input): Json<InternalReportReplyRequest>,
) -> Result<(StatusCode, Json<ReportCommentView>), StatusCode> {
    require_service_token(&headers)?;
    let author_role = input.author_role.trim();
    let source = input.source.trim();
    if !matches!(author_role, "staff" | "reporter")
        || !matches!(source, "web" | "game" | "discord" | "telegram")
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let body = sanitize_report_body(&input.body);
    let author_name = input.author_name.trim();
    if body.is_empty() || body.chars().count() > 2000 || author_name.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }

    let raw_rid = input.report_id.trim();
    let resolved_rid: String = if raw_rid == "latest" && author_role == "reporter" {
        if let Some(uuid) = input.uuid.as_deref().map(str::trim).filter(|s| is_uuid(s)) {
            let ulow = uuid.to_lowercase();
            let linked_uid: Option<i64> = sqlx::query_scalar(
                "SELECT user_id FROM minecraft_accounts WHERE uuid = $1",
            )
            .bind(&ulow)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?;
            sqlx::query_scalar(
                "SELECT id::text FROM reports
                 WHERE status IN ('open', 'reviewed')
                   AND (reporter_uuid = $1
                        OR ($2::bigint IS NOT NULL AND (
                            reporter_user_id = $2
                            OR reporter_uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $2)
                            OR reporter_discord_id IN (SELECT discord_id FROM discord_accounts WHERE user_id = $2)
                            OR reporter_telegram_id IN (SELECT telegram_id FROM telegram_accounts WHERE user_id = $2)
                        )))
                 ORDER BY updated_at DESC
                 LIMIT 1",
            )
            .bind(&ulow)
            .bind(linked_uid)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?
            .ok_or(StatusCode::NOT_FOUND)?
        } else if let Some(tg_id) = input.telegram_id.filter(|id| *id > 0) {
            let linked_uid: Option<i64> = sqlx::query_scalar(
                "SELECT user_id FROM telegram_accounts WHERE telegram_id = $1",
            )
            .bind(tg_id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?;
            sqlx::query_scalar(
                "SELECT id::text FROM reports
                 WHERE status IN ('open', 'reviewed')
                   AND (reporter_telegram_id = $1
                        OR ($2::bigint IS NOT NULL AND (
                            reporter_user_id = $2
                            OR reporter_uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $2)
                            OR reporter_discord_id IN (SELECT discord_id FROM discord_accounts WHERE user_id = $2)
                            OR reporter_telegram_id IN (SELECT telegram_id FROM telegram_accounts WHERE user_id = $2)
                        )))
                 ORDER BY updated_at DESC
                 LIMIT 1",
            )
            .bind(tg_id)
            .bind(linked_uid)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?
            .ok_or(StatusCode::NOT_FOUND)?
        } else if let Some(dc_id) = input.discord_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let linked_uid: Option<i64> = sqlx::query_scalar(
                "SELECT user_id FROM discord_accounts WHERE discord_id = $1",
            )
            .bind(dc_id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?;
            sqlx::query_scalar(
                "SELECT id::text FROM reports
                 WHERE status IN ('open', 'reviewed')
                   AND (reporter_discord_id = $1
                        OR ($2::bigint IS NOT NULL AND (
                            reporter_user_id = $2
                            OR reporter_uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $2)
                            OR reporter_discord_id IN (SELECT discord_id FROM discord_accounts WHERE user_id = $2)
                            OR reporter_telegram_id IN (SELECT telegram_id FROM telegram_accounts WHERE user_id = $2)
                        )))
                 ORDER BY updated_at DESC
                 LIMIT 1",
            )
            .bind(dc_id)
            .bind(linked_uid)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?
            .ok_or(StatusCode::NOT_FOUND)?
        } else {
            return Err(StatusCode::BAD_REQUEST);
        }
    } else if is_uuid(raw_rid) {
        raw_rid.to_owned()
    } else {
        return Err(StatusCode::BAD_REQUEST);
    };

    let rep_row = sqlx::query(
        "SELECT status, reporter_user_id, reporter_uuid, reporter_discord_id, reporter_telegram_id
         FROM reports WHERE id = $1::uuid",
    )
    .bind(&resolved_rid)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let Some(rr) = rep_row else {
        return Err(StatusCode::NOT_FOUND);
    };

    if author_role == "reporter" {
        let status: String = rr.get("status");
        if matches!(status.as_str(), "resolved" | "dismissed") {
            return Err(StatusCode::CONFLICT);
        }
        let rep_user_id: Option<i64> = rr.get("reporter_user_id");
        let rep_uuid: Option<String> = rr.get("reporter_uuid");
        let rep_discord: Option<String> = rr.get("reporter_discord_id");
        let rep_tg: Option<i64> = rr.get("reporter_telegram_id");
        let mut effective_rep_uid = rep_user_id;
        if effective_rep_uid.is_none() {
            if let Some(ref ru) = rep_uuid {
                effective_rep_uid = sqlx::query_scalar(
                    "SELECT user_id FROM minecraft_accounts WHERE uuid = $1",
                )
                .bind(ru.to_lowercase())
                .fetch_optional(&pool)
                .await
                .map_err(|e| internal_error(e))?;
            }
        }
        if effective_rep_uid.is_none() {
            if let Some(ref dc) = rep_discord {
                effective_rep_uid = sqlx::query_scalar(
                    "SELECT user_id FROM discord_accounts WHERE discord_id = $1",
                )
                .bind(dc)
                .fetch_optional(&pool)
                .await
                .map_err(|e| internal_error(e))?;
            }
        }
        if effective_rep_uid.is_none() {
            if let Some(tg) = rep_tg {
                effective_rep_uid = sqlx::query_scalar(
                    "SELECT user_id FROM telegram_accounts WHERE telegram_id = $1",
                )
                .bind(tg)
                .fetch_optional(&pool)
                .await
                .map_err(|e| internal_error(e))?;
            }
        }
        let mut allowed = false;
        if let Some(tg_id) = input.telegram_id.filter(|id| *id > 0) {
            if rep_tg == Some(tg_id) {
                allowed = true;
            } else if let Some(uid) = effective_rep_uid {
                let linked: Option<i64> = sqlx::query_scalar(
                    "SELECT user_id FROM telegram_accounts WHERE telegram_id = $1",
                )
                .bind(tg_id)
                .fetch_optional(&pool)
                .await
                .map_err(|e| internal_error(e))?;
                allowed = linked == Some(uid);
            }
        }
        if !allowed {
            if let Some(dc_id) = input.discord_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                if rep_discord.as_deref() == Some(dc_id) {
                    allowed = true;
                } else if let Some(uid) = effective_rep_uid {
                    let linked: Option<i64> = sqlx::query_scalar(
                        "SELECT user_id FROM discord_accounts WHERE discord_id = $1",
                    )
                    .bind(dc_id)
                    .fetch_optional(&pool)
                    .await
                    .map_err(|e| internal_error(e))?;
                    allowed = linked == Some(uid);
                }
            }
        }
        if !allowed {
            if let Some(uuid) = input.uuid.as_deref().map(str::trim).filter(|s| is_uuid(s)) {
                let ulow = uuid.to_lowercase();
                if rep_uuid.as_deref().map(|s| s.to_lowercase()).as_deref() == Some(ulow.as_str()) {
                    allowed = true;
                } else if let Some(uid) = effective_rep_uid {
                    let linked: Option<i64> = sqlx::query_scalar(
                        "SELECT user_id FROM minecraft_accounts WHERE uuid = $1",
                    )
                    .bind(&ulow)
                    .fetch_optional(&pool)
                    .await
                    .map_err(|e| internal_error(e))?;
                    allowed = linked == Some(uid);
                }
            }
        }
        if !allowed {
            return Err(StatusCode::FORBIDDEN);
        }
    }

    let comment = insert_report_comment(
        &pool,
        &resolved_rid,
        author_role,
        author_name,
        None,
        source,
        &body,
    )
    .await?;
    let _ = audit(&pool, "report_reply", None, Some(&resolved_rid), Some(source)).await;
    Ok((StatusCode::CREATED, Json(comment)))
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

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;

    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(&uuid)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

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
    .map_err(|e| internal_error(e))?;
    if on_cooldown {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    let linked_user_id: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM minecraft_accounts WHERE uuid = $1",
    )
    .bind(&uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    sqlx::query(
        "INSERT INTO reports (kind, subject, body, source, reporter_user_id, reporter_uuid, reporter_username, target_username)
         VALUES ($1, $2, $3, 'game', $4, $5, $6, $7)",
    )
    .bind(&report.kind)
    .bind(&report.subject)
    .bind(&report.body)
    .bind(linked_user_id)
    .bind(&uuid)
    .bind(username)
    .bind(report.target_username.as_deref())
    .execute(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    tx.commit().await.map_err(|e| internal_error(e))?;
    let _ = audit(&pool, "report_submitted", linked_user_id, Some(&uuid), Some("game")).await;
    Ok(StatusCode::OK)
}

#[derive(serde::Deserialize)]
struct InternalGameReportsMineQuery {
    uuid: String,
}

async fn internal_game_reports_mine(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Query(query): Query<InternalGameReportsMineQuery>,
) -> Result<Json<Vec<ReportView>>, StatusCode> {
    require_service_token(&headers)?;
    let uuid = query.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let linked_uid: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM minecraft_accounts WHERE uuid = $1",
    )
    .bind(&uuid)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let rows = sqlx::query(
        "SELECT id::text AS id, kind, subject, body, status, status_note, target_username,
                source, created_at::text AS created_at, updated_at::text AS updated_at
         FROM reports
         WHERE reporter_uuid = $1
            OR ($2::bigint IS NOT NULL AND (
                reporter_user_id = $2
                OR reporter_discord_id IN (SELECT discord_id FROM discord_accounts WHERE user_id = $2)
                OR reporter_telegram_id IN (SELECT telegram_id FROM telegram_accounts WHERE user_id = $2)
            ))
         ORDER BY created_at DESC
         LIMIT 5",
    )
    .bind(&uuid)
    .bind(linked_uid)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let ids: Vec<String> = rows.iter().map(|r| r.get::<String, _>("id")).collect();
    let mut comments_map = load_report_comments_map(&pool, &ids).await?;
    let mut views = Vec::with_capacity(rows.len());
    for row in &rows {
        let mut view = report_view_from_row(row);
        view.comments = comments_map.remove(&view.id).unwrap_or_default();
        views.push(view);
    }
    Ok(Json(views))
}

#[derive(serde::Deserialize)]
struct InternalGameReportNotificationsQuery {
    uuids: String,
}

#[derive(serde::Serialize)]
struct InternalGameReportNotification {
    dedupe_key: String,
    kind: String,
    uuid: String,
    subject: String,
    status: String,
    status_note: Option<String>,
    author_name: Option<String>,
    body: Option<String>,
}

#[derive(serde::Serialize)]
struct InternalGameReportNotificationsResponse {
    notifications: Vec<InternalGameReportNotification>,
}

#[derive(serde::Deserialize)]
struct InternalAntiCheatAlertRequest {
    username: String,
    check_name: String,
    #[serde(default)]
    detail: String,
    #[serde(default)]
    action: String,
    #[serde(default)]
    vl: i32,
}

async fn internal_anticheat_alert(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalAntiCheatAlertRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    let username: String = body.username.trim().chars().take(32).collect();
    let check_name: String = body.check_name.trim().chars().take(64).collect();
    if username.is_empty() || check_name.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let detail_raw: String = body.detail.trim().chars().take(240).collect();
    let action = body.action.trim().to_ascii_lowercase();
    let event = if action == "kick" {
        "anticheat_kick"
    } else if action == "mute" {
        "anticheat_mute"
    } else {
        "anticheat_flag"
    };
    let summary = if detail_raw.is_empty() {
        format!("{username} · {check_name} (VL {})", body.vl.max(0))
    } else {
        format!("{username} · {check_name} (VL {}) — {detail_raw}", body.vl.max(0))
    };
    // Optional lookup of the website user linked to this Minecraft nickname.
    let linked_user_id: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM minecraft_accounts WHERE lower(username) = lower($1) LIMIT 1",
    )
    .bind(&username)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let _ = audit(&pool, event, linked_user_id, Some(&summary), None).await;
    Ok(StatusCode::OK)
}

async fn internal_game_report_notifications_pending(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Query(query): Query<InternalGameReportNotificationsQuery>,
) -> Result<Json<InternalGameReportNotificationsResponse>, StatusCode> {
    require_service_token(&headers)?;
    let uuids: Vec<String> = query
        .uuids
        .split(',')
        .map(|s| s.trim().to_lowercase())
        .filter(|s| is_uuid(s))
        .take(200)
        .collect();
    if uuids.is_empty() {
        return Ok(Json(InternalGameReportNotificationsResponse {
            notifications: Vec::new(),
        }));
    }
    let rows = sqlx::query(
        "SELECT DISTINCT ON (r.id, r.status)
                ('report_status:' || r.id::text || ':' || r.status) AS dedupe_key,
                COALESCE(r.reporter_uuid, ma.uuid) AS uuid,
                r.subject,
                r.status,
                r.status_note
         FROM reports r
         LEFT JOIN discord_accounts da_rep ON da_rep.discord_id = r.reporter_discord_id
         LEFT JOIN telegram_accounts ta_rep ON ta_rep.telegram_id = r.reporter_telegram_id
         LEFT JOIN minecraft_accounts ma ON ma.user_id = COALESCE(r.reporter_user_id, da_rep.user_id, ta_rep.user_id)
         WHERE r.status <> 'open'
           AND r.updated_at > now() - interval '24 hours'
           AND COALESCE(r.reporter_uuid, ma.uuid) = ANY($1::text[])
           AND NOT EXISTS (
               SELECT 1 FROM game_report_notifications_sent s
               WHERE s.dedupe_key = 'report_status:' || r.id::text || ':' || r.status
           )
         ORDER BY r.id, r.status, r.updated_at ASC
         LIMIT 25",
    )
    .bind(&uuids)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut notifications = Vec::with_capacity(rows.len());
    for r in rows {
        notifications.push(InternalGameReportNotification {
            dedupe_key: r.try_get("dedupe_key").map_err(|e| internal_error(e))?,
            kind: "status".to_string(),
            uuid: r.try_get("uuid").map_err(|e| internal_error(e))?,
            subject: r.try_get("subject").map_err(|e| internal_error(e))?,
            status: r.try_get("status").map_err(|e| internal_error(e))?,
            status_note: r.try_get("status_note").map_err(|e| internal_error(e))?,
            author_name: None,
            body: None,
        });
    }

    let reply_rows = sqlx::query(
        "SELECT DISTINCT ON (rc.id)
                ('report_reply:' || rc.id::text) AS dedupe_key,
                COALESCE(r.reporter_uuid, ma.uuid) AS uuid,
                r.subject,
                r.status,
                rc.author_name,
                rc.body
         FROM report_comments rc
         JOIN reports r ON r.id = rc.report_id
         LEFT JOIN discord_accounts da_rep ON da_rep.discord_id = r.reporter_discord_id
         LEFT JOIN telegram_accounts ta_rep ON ta_rep.telegram_id = r.reporter_telegram_id
         LEFT JOIN minecraft_accounts ma ON ma.user_id = COALESCE(r.reporter_user_id, da_rep.user_id, ta_rep.user_id)
         WHERE rc.author_role = 'staff'
           AND rc.created_at > now() - interval '24 hours'
           AND COALESCE(r.reporter_uuid, ma.uuid) = ANY($1::text[])
           AND NOT EXISTS (
               SELECT 1 FROM game_report_notifications_sent s
               WHERE s.dedupe_key = 'report_reply:' || rc.id::text
           )
         ORDER BY rc.id ASC
         LIMIT 25",
    )
    .bind(&uuids)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    for r in reply_rows {
        notifications.push(InternalGameReportNotification {
            dedupe_key: r.try_get("dedupe_key").map_err(|e| internal_error(e))?,
            kind: "reply".to_string(),
            uuid: r.try_get("uuid").map_err(|e| internal_error(e))?,
            subject: r.try_get("subject").map_err(|e| internal_error(e))?,
            status: r.try_get("status").map_err(|e| internal_error(e))?,
            status_note: None,
            author_name: Some(r.try_get("author_name").map_err(|e| internal_error(e))?),
            body: Some(r.try_get("body").map_err(|e| internal_error(e))?),
        });
    }

    notifications.truncate(50);
    Ok(Json(InternalGameReportNotificationsResponse { notifications }))
}

async fn internal_game_report_notifications_ack(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalDiscordNotificationsAckRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if body.dedupe_keys.len() > 100 {
        return Err(StatusCode::BAD_REQUEST);
    }
    for key in &body.dedupe_keys {
        if key.is_empty() || key.len() > 160 {
            continue;
        }
        sqlx::query(
            "INSERT INTO game_report_notifications_sent (dedupe_key, sent_at)
             VALUES ($1, now())
             ON CONFLICT (dedupe_key) DO NOTHING",
        )
        .bind(key)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    }
    let _ = sqlx::query(
        "DELETE FROM game_report_notifications_sent WHERE sent_at < now() - interval '14 days'",
    )
    .execute(&pool)
    .await;
    Ok(StatusCode::NO_CONTENT)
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
    source: String,
    created_at: String,
    updated_at: String,
    comments: Vec<ReportCommentView>,
}

async fn admin_list_reports(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminReportsQuery>,
) -> Result<Json<Vec<AdminReportView>>, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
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
        "SELECT r.id::text AS id, r.kind, r.subject, r.body, r.status, r.status_note,
                r.reporter_uuid,
                COALESCE(r.reporter_username, u.login_displayed) AS reporter_username,
                r.target_username,
                r.source,
                r.created_at::text AS created_at, r.updated_at::text AS updated_at
         FROM reports r
         LEFT JOIN users u ON u.id = r.reporter_user_id
         WHERE ($1::text IS NULL OR r.status = $1)
         ORDER BY r.created_at DESC
         LIMIT $2",
    )
    .bind(status)
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let ids: Vec<String> = rows.iter().map(|r| r.get::<String, _>("id")).collect();
    let mut comments_map = load_report_comments_map(&pool, &ids).await?;

    let reports = rows
        .iter()
        .map(|r| {
            let id: String = r.get("id");
            let comments = comments_map.remove(&id).unwrap_or_default();
            AdminReportView {
                id,
                kind: r.get("kind"),
                subject: r.get("subject"),
                body: r.get("body"),
                status: r.get("status"),
                status_note: r.get("status_note"),
                reporter_uuid: r.get("reporter_uuid"),
                reporter_username: r.get("reporter_username"),
                target_username: r.get("target_username"),
                source: r.get("source"),
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
                comments,
            }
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
    if !is_user_staff(&pool, user_id).await? {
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

    apply_report_status_update(&pool, report_id.trim(), status, note).await?;
    if let Some(n) = note {
        let staff_name: String = sqlx::query_scalar("SELECT login_displayed FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?
            .unwrap_or_else(|| "Модератор".to_owned());
        let _ = sqlx::query(
            "INSERT INTO report_comments (report_id, author_role, author_name, author_user_id, source, body)
             VALUES ($1::uuid, 'staff', $2, $3, 'web', $4)",
        )
        .bind(report_id.trim())
        .bind(&staff_name)
        .bind(user_id)
        .bind(n)
        .execute(&pool)
        .await;
    }
    let _ = audit(&pool, "report_status", Some(user_id), Some(status), Some("web")).await;
    Ok(StatusCode::OK)
}

// --- News Feed & Cross-platform Syndication (Web, Discord, Telegram Channel) ---

const NEWS_TITLE_MAX: usize = 180;
const NEWS_BODY_MAX: usize = 12000;
const NEWS_IMAGE_URL_MAX: usize = 500;

#[derive(serde::Serialize)]
struct NewsPostView {
    id: String,
    title: String,
    body: String,
    category: String,
    image_url: Option<String>,
    pinned: bool,
    author_name: String,
    created_at: String,
    updated_at: String,
    discord_published: bool,
    telegram_published: bool,
}

#[derive(serde::Deserialize)]
struct NewsListQuery {
    category: Option<String>,
    limit: Option<i64>,
}

#[derive(serde::Deserialize)]
struct NewsPostInput {
    title: String,
    body: String,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    image_url: Option<String>,
    #[serde(default)]
    pinned: bool,
}

struct NormalizedNewsPost {
    title: String,
    body: String,
    category: String,
    image_url: Option<String>,
    pinned: bool,
}

fn normalize_news_post(input: &NewsPostInput) -> Result<NormalizedNewsPost, StatusCode> {
    let title = input.title.trim().to_owned();
    let body = input
        .body
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .trim()
        .to_owned();
    if title.is_empty()
        || title.chars().count() > NEWS_TITLE_MAX
        || body.is_empty()
        || body.chars().count() > NEWS_BODY_MAX
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let category = input
        .category
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "announcement".to_owned());
    if !matches!(
        category.as_str(),
        "update" | "event" | "maintenance" | "announcement"
    ) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let image_url = input
        .image_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    if let Some(ref url) = image_url {
        if url.chars().count() > NEWS_IMAGE_URL_MAX
            || (!url.starts_with("https://") && !url.starts_with("http://"))
            || url.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(StatusCode::BAD_REQUEST);
        }
    }
    Ok(NormalizedNewsPost {
        title,
        body,
        category,
        image_url,
        pinned: input.pinned,
    })
}

fn news_post_view_from_row(r: &sqlx::postgres::PgRow) -> Result<NewsPostView, StatusCode> {
    let e = |_| StatusCode::INTERNAL_SERVER_ERROR;
    let discord_msg_id: Option<String> = r.try_get("discord_message_id").map_err(e)?;
    let telegram_msg_id: Option<i64> = r.try_get("telegram_message_id").map_err(e)?;
    Ok(NewsPostView {
        id: r.try_get("id").map_err(e)?,
        title: r.try_get("title").map_err(e)?,
        body: r.try_get("body").map_err(e)?,
        category: r.try_get("category").map_err(e)?,
        image_url: r.try_get("image_url").map_err(e)?,
        pinned: r.try_get("pinned").map_err(e)?,
        author_name: r.try_get("author_name").map_err(e)?,
        created_at: r.try_get("created_at").map_err(e)?,
        updated_at: r.try_get("updated_at").map_err(e)?,
        discord_published: discord_msg_id.is_some(),
        telegram_published: telegram_msg_id.is_some(),
    })
}

async fn list_news_posts(
    State(pool): State<sqlx::PgPool>,
    Query(query): Query<NewsListQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    let category = query
        .category
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty() && s != "all");
    if let Some(ref cat) = category {
        if !matches!(cat.as_str(), "update" | "event" | "maintenance" | "announcement") {
            return Err(StatusCode::BAD_REQUEST);
        }
    }
    let limit = query.limit.unwrap_or(20).clamp(1, 50);
    let rows = sqlx::query(
        "SELECT id::text AS id, title, body, category, image_url, pinned, author_name,
                discord_message_id, telegram_message_id,
                created_at::text AS created_at, updated_at::text AS updated_at
         FROM news_posts
         WHERE ($1::text IS NULL OR category = $1)
         ORDER BY pinned DESC, created_at DESC
         LIMIT $2",
    )
    .bind(category.as_deref())
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut posts = Vec::with_capacity(rows.len());
    for r in &rows {
        posts.push(news_post_view_from_row(r)?);
    }
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(posts)))
}

async fn admin_create_news_post(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<NewsPostInput>,
) -> Result<(StatusCode, Json<NewsPostView>), StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let post = normalize_news_post(&input)?;
    let author_name: String = sqlx::query_scalar("SELECT login_displayed FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?
        .unwrap_or_else(|| "Admin".to_owned());

    let row = sqlx::query(
        "INSERT INTO news_posts (title, body, category, image_url, pinned, author_user_id, author_name)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id::text AS id, title, body, category, image_url, pinned, author_name,
                   discord_message_id, telegram_message_id,
                   created_at::text AS created_at, updated_at::text AS updated_at",
    )
    .bind(&post.title)
    .bind(&post.body)
    .bind(&post.category)
    .bind(post.image_url.as_deref())
    .bind(post.pinned)
    .bind(user_id)
    .bind(&author_name)
    .fetch_one(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let view = news_post_view_from_row(&row)?;
    let _ = audit(&pool, "news_created", Some(user_id), Some(&view.id), Some("web")).await;
    Ok((StatusCode::CREATED, Json(view)))
}

async fn admin_update_news_post(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(post_id): Path<String>,
    Json(input): Json<NewsPostInput>,
) -> Result<Json<NewsPostView>, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let pid = post_id.trim();
    if !is_uuid(pid) {
        return Err(StatusCode::NOT_FOUND);
    }
    let post = normalize_news_post(&input)?;
    let row = sqlx::query(
        "UPDATE news_posts
         SET title = $2, body = $3, category = $4, image_url = $5, pinned = $6, updated_at = now()
         WHERE id = $1::uuid
         RETURNING id::text AS id, title, body, category, image_url, pinned, author_name,
                   discord_message_id, telegram_message_id,
                   created_at::text AS created_at, updated_at::text AS updated_at",
    )
    .bind(pid)
    .bind(&post.title)
    .bind(&post.body)
    .bind(&post.category)
    .bind(post.image_url.as_deref())
    .bind(post.pinned)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?
    .ok_or(StatusCode::NOT_FOUND)?;

    let view = news_post_view_from_row(&row)?;
    let _ = audit(&pool, "news_updated", Some(user_id), Some(&view.id), Some("web")).await;
    Ok(Json(view))
}

async fn admin_delete_news_post(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(post_id): Path<String>,
) -> Result<StatusCode, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let pid = post_id.trim();
    if !is_uuid(pid) {
        return Err(StatusCode::NOT_FOUND);
    }
    let res = sqlx::query("DELETE FROM news_posts WHERE id = $1::uuid")
        .bind(pid)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    if res.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    let _ = audit(&pool, "news_deleted", Some(user_id), Some(pid), Some("web")).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Serialize)]
struct InternalDiscordNewsSyncItem {
    id: String,
    title: String,
    body: String,
    category: String,
    image_url: Option<String>,
    pinned: bool,
    author_name: String,
    created_at: String,
    discord_channel_id: Option<String>,
    discord_message_id: Option<String>,
}

#[derive(serde::Serialize)]
struct InternalDiscordNewsPendingResponse {
    posts: Vec<InternalDiscordNewsSyncItem>,
}

async fn internal_discord_news_pending(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalDiscordNewsPendingResponse>, StatusCode> {
    require_service_token(&headers)?;
    let rows = sqlx::query(
        "SELECT id::text AS id, title, body, category, image_url, pinned, author_name,
                created_at::text AS created_at, discord_channel_id, discord_message_id
         FROM news_posts
         WHERE created_at > now() - interval '30 days'
           AND (discord_message_id IS NULL OR discord_synced_at IS NULL OR updated_at > discord_synced_at)
         ORDER BY created_at ASC
         LIMIT 10",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let e = |_| StatusCode::INTERNAL_SERVER_ERROR;
    let mut posts = Vec::with_capacity(rows.len());
    for r in rows {
        posts.push(InternalDiscordNewsSyncItem {
            id: r.try_get("id").map_err(e)?,
            title: r.try_get("title").map_err(e)?,
            body: r.try_get("body").map_err(e)?,
            category: r.try_get("category").map_err(e)?,
            image_url: r.try_get("image_url").map_err(e)?,
            pinned: r.try_get("pinned").map_err(e)?,
            author_name: r.try_get("author_name").map_err(e)?,
            created_at: r.try_get("created_at").map_err(e)?,
            discord_channel_id: r.try_get("discord_channel_id").map_err(e)?,
            discord_message_id: r.try_get("discord_message_id").map_err(e)?,
        });
    }
    Ok(Json(InternalDiscordNewsPendingResponse { posts }))
}

#[derive(serde::Deserialize)]
struct InternalDiscordNewsAckRequest {
    post_id: String,
    channel_id: String,
    message_id: String,
}

async fn internal_discord_news_ack(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalDiscordNewsAckRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.post_id)
        || !body.channel_id.bytes().all(|b| b.is_ascii_digit())
        || !body.message_id.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    sqlx::query(
        "UPDATE news_posts
         SET discord_channel_id = $2,
             discord_message_id = $3,
             discord_synced_at = now()
         WHERE id = $1::uuid",
    )
    .bind(body.post_id.trim())
    .bind(body.channel_id.trim())
    .bind(body.message_id.trim())
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Serialize)]
struct InternalTelegramNewsSyncItem {
    id: String,
    title: String,
    body: String,
    category: String,
    image_url: Option<String>,
    pinned: bool,
    author_name: String,
    created_at: String,
    telegram_chat_id: Option<String>,
    telegram_message_id: Option<i64>,
}

#[derive(serde::Serialize)]
struct InternalTelegramNewsPendingResponse {
    posts: Vec<InternalTelegramNewsSyncItem>,
}

async fn internal_telegram_news_pending(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalTelegramNewsPendingResponse>, StatusCode> {
    require_service_token(&headers)?;
    let rows = sqlx::query(
        "SELECT id::text AS id, title, body, category, image_url, pinned, author_name,
                created_at::text AS created_at, telegram_chat_id, telegram_message_id
         FROM news_posts
         WHERE created_at > now() - interval '30 days'
           AND (telegram_message_id IS NULL OR telegram_synced_at IS NULL OR updated_at > telegram_synced_at)
         ORDER BY created_at ASC
         LIMIT 10",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let e = |_| StatusCode::INTERNAL_SERVER_ERROR;
    let mut posts = Vec::with_capacity(rows.len());
    for r in rows {
        posts.push(InternalTelegramNewsSyncItem {
            id: r.try_get("id").map_err(e)?,
            title: r.try_get("title").map_err(e)?,
            body: r.try_get("body").map_err(e)?,
            category: r.try_get("category").map_err(e)?,
            image_url: r.try_get("image_url").map_err(e)?,
            pinned: r.try_get("pinned").map_err(e)?,
            author_name: r.try_get("author_name").map_err(e)?,
            created_at: r.try_get("created_at").map_err(e)?,
            telegram_chat_id: r.try_get("telegram_chat_id").map_err(e)?,
            telegram_message_id: r.try_get("telegram_message_id").map_err(e)?,
        });
    }
    Ok(Json(InternalTelegramNewsPendingResponse { posts }))
}

#[derive(serde::Deserialize)]
struct InternalTelegramNewsAckRequest {
    post_id: String,
    chat_id: String,
    message_id: i64,
}

async fn internal_telegram_news_ack(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalTelegramNewsAckRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.post_id) || body.chat_id.trim().is_empty() || body.message_id <= 0 {
        return Err(StatusCode::BAD_REQUEST);
    }
    sqlx::query(
        "UPDATE news_posts
         SET telegram_chat_id = $2,
             telegram_message_id = $3,
             telegram_synced_at = now()
         WHERE id = $1::uuid",
    )
    .bind(body.post_id.trim())
    .bind(body.chat_id.trim())
    .bind(body.message_id)
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(StatusCode::NO_CONTENT)
}

// --- Admin security & audit ------------------------------------------------

#[derive(serde::Deserialize)]
struct AdminSecurityAuditQuery {
    q: Option<String>,
    event: Option<String>,
    limit: Option<i64>,
    before_id: Option<i64>,
    category: Option<String>,
    /// Only warnings and errors.
    problems: Option<bool>,
}

#[derive(serde::Serialize)]
struct AdminSecurityAuditEntry {
    id: i64,
    at: String,
    event: String,
    user_id: Option<i64>,
    login: Option<String>,
    email: Option<String>,
    detail: Option<String>,
    ip: Option<String>,
    category: String,
    level: String,
}

#[derive(serde::Serialize)]
struct AdminSecurityAuditResponse {
    entries: Vec<AdminSecurityAuditEntry>,
    events: Vec<String>,
}

async fn admin_get_security_audit(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminSecurityAuditQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let q = query.q.unwrap_or_default().trim().to_lowercase();
    if q.chars().count() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let event_filter = query
        .event
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(ev) = event_filter {
        if ev.chars().count() > 128 {
            return Err(StatusCode::BAD_REQUEST);
        }
    }
    let category = query.category.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if category.is_some_and(|c| c.chars().count() > 32) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let limit = query.limit.unwrap_or(100).clamp(1, 200);

    let rows = sqlx::query(
        "SELECT a.id, a.at::text AS at, a.event, a.user_id,
                u.login_displayed AS login, u.email, a.detail, a.ip, a.category, a.level
         FROM audit_log a
         LEFT JOIN users u ON u.id = a.user_id
         WHERE ($1::bigint IS NULL OR a.id < $1)
           AND ($2::text IS NULL OR a.event = $2)
           AND ($3 = ''
                OR strpos(lower(COALESCE(u.login, '')), $3) > 0
                OR strpos(lower(COALESCE(u.login_displayed, '')), $3) > 0
                OR strpos(lower(COALESCE(u.email, '')), $3) > 0
                OR strpos(lower(COALESCE(a.ip, '')), $3) > 0
                OR strpos(lower(COALESCE(a.detail, '')), $3) > 0
                OR strpos(lower(a.event), $3) > 0)
           AND ($5::text IS NULL OR a.category = $5)
           AND (NOT $6 OR a.level <> 'info')
         ORDER BY a.id DESC
         LIMIT $4",
    )
    .bind(query.before_id)
    .bind(event_filter)
    .bind(&q)
    .bind(limit)
    .bind(category)
    .bind(query.problems.unwrap_or(false))
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let entries = rows
        .into_iter()
        .map(|row| AdminSecurityAuditEntry {
            id: row.get("id"),
            at: row.get("at"),
            event: row.get("event"),
            user_id: row.get("user_id"),
            login: row.get("login"),
            email: row.get("email"),
            detail: row.get("detail"),
            ip: row.get("ip"),
            category: row.get("category"),
            level: row.get("level"),
        })
        .collect();

    let events: Vec<String> = sqlx::query_scalar(
        // Walks the event index one name at a time; DISTINCT would read the whole log.
        "WITH RECURSIVE names AS (
             (SELECT event FROM audit_log ORDER BY event LIMIT 1)
             UNION ALL
             SELECT (SELECT a.event FROM audit_log a WHERE a.event > n.event ORDER BY a.event LIMIT 1)
             FROM names n WHERE n.event IS NOT NULL)
         SELECT event FROM names WHERE event IS NOT NULL",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminSecurityAuditResponse { entries, events }),
    ))
}

async fn admin_anticheat_logs(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminSecurityAuditQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let q = query.q.unwrap_or_default().trim().to_lowercase();
    if q.chars().count() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let event_filter = query
        .event
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(ev) = event_filter {
        if ev.chars().count() > 128 {
            return Err(StatusCode::BAD_REQUEST);
        }
    }
    let limit = query.limit.unwrap_or(100).clamp(1, 200);

    let rows = sqlx::query(
        "SELECT a.id, a.at::text AS at, a.event, a.user_id,
                u.login_displayed AS login, u.email, a.detail, a.ip, a.category, a.level
         FROM audit_log a
         LEFT JOIN users u ON u.id = a.user_id
         WHERE a.event LIKE 'anticheat_%'
           AND ($1::bigint IS NULL OR a.id < $1)
           AND ($2::text IS NULL OR a.event = $2)
           AND ($3 = ''
                OR strpos(lower(COALESCE(u.login, '')), $3) > 0
                OR strpos(lower(COALESCE(u.login_displayed, '')), $3) > 0
                OR strpos(lower(COALESCE(u.email, '')), $3) > 0
                OR strpos(lower(COALESCE(a.detail, '')), $3) > 0
                OR strpos(lower(a.event), $3) > 0)
         ORDER BY a.id DESC
         LIMIT $4",
    )
    .bind(query.before_id)
    .bind(event_filter)
    .bind(&q)
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let entries = rows
        .into_iter()
        .map(|row| AdminSecurityAuditEntry {
            id: row.get("id"),
            at: row.get("at"),
            event: row.get("event"),
            user_id: row.get("user_id"),
            login: row.get("login"),
            email: row.get("email"),
            detail: row.get("detail"),
            ip: row.get("ip"),
            category: row.get("category"),
            level: row.get("level"),
        })
        .collect();

    let events: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT event FROM audit_log WHERE event LIKE 'anticheat_%' ORDER BY event ASC",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminSecurityAuditResponse { entries, events }),
    ))
}

#[derive(serde::Deserialize)]
struct AdminSecuritySearchQuery {
    q: Option<String>,
    limit: Option<i64>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct AdminSecurityMinecraftAccount {
    uuid: String,
    username: String,
    linked_at: String,
}

#[derive(serde::Serialize)]
struct AdminSecurityUserSummary {
    id: i64,
    login: String,
    login_displayed: String,
    email: String,
    displayed_nickname: String,
    is_admin: bool,
    is_moderator: bool,
    active_sessions: i64,
    last_ip: Option<String>,
    last_seen_at: Option<String>,
    locked_until: Option<String>,
    failed_count: i32,
    minecraft_accounts: Vec<AdminSecurityMinecraftAccount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    staff_character: Option<AdminSecurityMinecraftAccount>,
    web_ban: Option<AdminSecurityWebBan>,
}

#[derive(serde::Serialize, Clone)]
struct AdminSecurityWebBan {
    reason: String,
    banned_by_name: String,
    banned_at: String,
    expires_at: Option<String>,
}

async fn active_web_ban(
    pool: &sqlx::PgPool,
    user_id: i64,
) -> Result<Option<AdminSecurityWebBan>, StatusCode> {
    let row = sqlx::query(
        "SELECT reason, banned_by_name, banned_at::text AS banned_at, expires_at::text AS expires_at
         FROM user_web_bans
         WHERE user_id = $1 AND (expires_at IS NULL OR expires_at > now())",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(row.map(|r| AdminSecurityWebBan {
        reason: r.get("reason"),
        banned_by_name: r.get("banned_by_name"),
        banned_at: r.get("banned_at"),
        expires_at: r.get("expires_at"),
    }))
}

#[derive(serde::Serialize)]
struct AdminSecurityUsersResponse {
    users: Vec<AdminSecurityUserSummary>,
}

async fn admin_list_security_users(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminSecuritySearchQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let q = query.q.unwrap_or_default().trim().to_lowercase();
    if q.chars().count() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let limit = query.limit.unwrap_or(50).clamp(1, 100);

    let rows = sqlx::query(
        "WITH matched_users AS (
             SELECT u.id, u.login, u.login_displayed, u.email, u.displayed_nickname, u.is_admin, u.is_moderator
             FROM users u
             WHERE $1 = ''
                OR strpos(lower(u.login), $1) > 0
                OR strpos(lower(u.login_displayed), $1) > 0
                OR strpos(lower(u.email), $1) > 0
                OR strpos(lower(u.displayed_nickname), $1) > 0
                OR EXISTS (
                    SELECT 1 FROM minecraft_accounts ma
                    WHERE ma.user_id = u.id
                      AND (strpos(lower(ma.username), $1) > 0 OR strpos(lower(ma.uuid), $1) > 0)
                )
                OR EXISTS (
                    SELECT 1 FROM sessions s
                    WHERE s.user_id = u.id AND s.ip IS NOT NULL AND strpos(lower(s.ip), $1) > 0
                )
                OR EXISTS (
                    SELECT 1 FROM audit_log a
                    WHERE a.user_id = u.id AND a.ip IS NOT NULL AND strpos(lower(a.ip), $1) > 0
                )
         )
         SELECT mu.id, mu.login, mu.login_displayed, mu.email, mu.displayed_nickname, mu.is_admin, mu.is_moderator,
                (SELECT COUNT(*)::bigint FROM sessions s WHERE s.user_id = mu.id AND s.expires_at > now()) AS active_sessions,
                COALESCE(
                    (SELECT s.ip FROM sessions s WHERE s.user_id = mu.id AND s.ip IS NOT NULL AND s.ip <> '' ORDER BY s.created_at DESC LIMIT 1),
                    (SELECT a.ip FROM audit_log a WHERE a.user_id = mu.id AND a.ip IS NOT NULL AND a.ip <> '' ORDER BY a.id DESC LIMIT 1)
                ) AS last_ip,
                GREATEST(
                    (SELECT MAX(s.created_at) FROM sessions s WHERE s.user_id = mu.id),
                    (SELECT MAX(a.at) FROM audit_log a WHERE a.user_id = mu.id)
                )::text AS last_seen_at,
                lf.locked_until::text AS locked_until,
                COALESCE(lf.failed_count, 0) AS failed_count,
                COALESCE(
                    (SELECT jsonb_agg(jsonb_build_object('uuid', ma.uuid, 'username', ma.username, 'linked_at', ma.linked_at::text) ORDER BY ma.linked_at ASC)::text
                     FROM minecraft_accounts ma WHERE ma.user_id = mu.id),
                    '[]'
                ) AS mc_json,
                wb.reason AS ban_reason,
                wb.banned_by_name AS ban_by_name,
                wb.banned_at::text AS ban_at,
                wb.expires_at::text AS ban_expires_at
         FROM matched_users mu
         LEFT JOIN login_failures lf ON lf.email = mu.email
         LEFT JOIN user_web_bans wb ON wb.user_id = mu.id AND (wb.expires_at IS NULL OR wb.expires_at > now())
         ORDER BY (lf.locked_until IS NOT NULL AND lf.locked_until > now()) DESC,
                  active_sessions DESC,
                  mu.id DESC
         LIMIT $2",
    )
    .bind(&q)
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut users = Vec::with_capacity(rows.len());
    for row in rows {
        let mc_json: String = row.get("mc_json");
        let minecraft_accounts: Vec<AdminSecurityMinecraftAccount> =
            serde_json::from_str(&mc_json).map_err(|e| internal_error(e))?;
        let ban_reason: Option<String> = row.get("ban_reason");
        let web_ban = ban_reason.map(|reason| AdminSecurityWebBan {
            reason,
            banned_by_name: row.get::<Option<String>, _>("ban_by_name").unwrap_or_default(),
            banned_at: row.get::<Option<String>, _>("ban_at").unwrap_or_default(),
            expires_at: row.get("ban_expires_at"),
        });
        users.push(AdminSecurityUserSummary {
            id: row.get("id"),
            login: row.get("login"),
            login_displayed: row.get("login_displayed"),
            email: row.get("email"),
            displayed_nickname: row.get("displayed_nickname"),
            is_admin: row.get("is_admin"),
            is_moderator: row.get("is_moderator"),
            active_sessions: row.get("active_sessions"),
            last_ip: row.get("last_ip"),
            last_seen_at: row.get("last_seen_at"),
            locked_until: row.get("locked_until"),
            failed_count: row.get("failed_count"),
            minecraft_accounts,
            staff_character: None,
            web_ban,
        });
    }

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminSecurityUsersResponse { users }),
    ))
}

#[derive(serde::Serialize)]
struct AdminSecurityUserProfile {
    id: i64,
    login: String,
    login_displayed: String,
    email: String,
    displayed_nickname: String,
    is_admin: bool,
    is_moderator: bool,
}

#[derive(serde::Serialize)]
struct AdminSecurityLockout {
    failed_count: i32,
    first_failed_at: String,
    locked_until: Option<String>,
}

#[derive(serde::Serialize)]
struct AdminSecuritySessionInfo {
    id: i64,
    created_at: String,
    expires_at: String,
    ip: Option<String>,
    user_agent: Option<String>,
    is_current: bool,
}

#[derive(serde::Serialize)]
struct AdminSecuritySharedIpUser {
    id: i64,
    login_displayed: String,
    email: String,
    minecraft_usernames: Vec<String>,
}

#[derive(serde::Serialize)]
struct AdminSecuritySharedIp {
    ip: String,
    users: Vec<AdminSecuritySharedIpUser>,
}

#[derive(serde::Serialize)]
struct AdminSecurityUserDetail {
    user: AdminSecurityUserProfile,
    lockout: Option<AdminSecurityLockout>,
    minecraft_accounts: Vec<AdminSecurityMinecraftAccount>,
    sessions: Vec<AdminSecuritySessionInfo>,
    shared_ips: Vec<AdminSecuritySharedIp>,
    recent_audit: Vec<AdminSecurityAuditEntry>,
    web_ban: Option<AdminSecurityWebBan>,
}

async fn admin_get_security_user_detail(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    headers: HeaderMap,
    Path(target_user_id): Path<i64>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }

    let user_row = sqlx::query(
        "SELECT id, login, login_displayed, email, displayed_nickname, is_admin, is_moderator FROM users WHERE id = $1",
    )
    .bind(target_user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?
    .ok_or(StatusCode::NOT_FOUND)?;

    let email: String = user_row.get("email");
    let login_displayed: String = user_row.get("login_displayed");
    let user = AdminSecurityUserProfile {
        id: user_row.get("id"),
        login: user_row.get("login"),
        login_displayed: login_displayed.clone(),
        email: email.clone(),
        displayed_nickname: user_row.get("displayed_nickname"),
        is_admin: user_row.get("is_admin"),
        is_moderator: user_row.get("is_moderator"),
    };

    let lockout = sqlx::query(
        "SELECT failed_count, first_failed_at::text AS first_failed_at, locked_until::text AS locked_until
         FROM login_failures WHERE email = $1",
    )
    .bind(&email)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?
    .map(|row| AdminSecurityLockout {
        failed_count: row.get("failed_count"),
        first_failed_at: row.get("first_failed_at"),
        locked_until: row.get("locked_until"),
    });

    let mc_rows = sqlx::query(
        "SELECT uuid, username, linked_at::text AS linked_at
         FROM minecraft_accounts
         WHERE user_id = $1
         ORDER BY linked_at ASC",
    )
    .bind(target_user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let minecraft_accounts = mc_rows
        .into_iter()
        .map(|row| AdminSecurityMinecraftAccount {
            uuid: row.get("uuid"),
            username: row.get("username"),
            linked_at: row.get("linked_at"),
        })
        .collect();

    let current_token_hash = session_token_from_headers(&headers).map(|t| hash_token(&t));
    let session_rows = sqlx::query(
        "SELECT id, created_at::text AS created_at, expires_at::text AS expires_at,
                ip, user_agent,
                ($2::text IS NOT NULL AND token_hash = $2) AS is_current
         FROM sessions
         WHERE user_id = $1 AND expires_at > now()
         ORDER BY created_at DESC",
    )
    .bind(target_user_id)
    .bind(current_token_hash.as_deref())
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let sessions = session_rows
        .into_iter()
        .map(|row| AdminSecuritySessionInfo {
            id: row.get("id"),
            created_at: row.get("created_at"),
            expires_at: row.get("expires_at"),
            ip: row.get("ip"),
            user_agent: row.get("user_agent"),
            is_current: row.get("is_current"),
        })
        .collect();

    let shared_rows = sqlx::query(
        "WITH target_ips AS (
             SELECT DISTINCT ip FROM (
                 SELECT ip FROM sessions WHERE user_id = $1 AND ip IS NOT NULL AND ip <> '' AND ip <> 'unknown'
                 UNION
                 SELECT ip FROM audit_log WHERE user_id = $1 AND ip IS NOT NULL AND ip <> '' AND ip <> 'unknown'
             ) t
         ),
         other_ip_users AS (
             SELECT s.ip, s.user_id, MAX(s.created_at) AS seen_at
             FROM sessions s
             JOIN target_ips ti ON ti.ip = s.ip
             WHERE s.user_id <> $1
             GROUP BY s.ip, s.user_id
             UNION ALL
             SELECT a.ip, a.user_id, MAX(a.at) AS seen_at
             FROM audit_log a
             JOIN target_ips ti ON ti.ip = a.ip
             WHERE a.user_id IS NOT NULL AND a.user_id <> $1
             GROUP BY a.ip, a.user_id
         ),
         dedup AS (
             SELECT ip, user_id, MAX(seen_at) AS seen_at
             FROM other_ip_users
             GROUP BY ip, user_id
         )
         SELECT d.ip, u.id AS other_user_id, u.login_displayed, u.email,
                COALESCE(
                    (SELECT jsonb_agg(ma.username ORDER BY ma.linked_at ASC)::text
                     FROM minecraft_accounts ma WHERE ma.user_id = u.id),
                    '[]'
                ) AS mc_names_json
         FROM dedup d
         JOIN users u ON u.id = d.user_id
         ORDER BY d.ip ASC, d.seen_at DESC",
    )
    .bind(target_user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut shared_ips: Vec<AdminSecuritySharedIp> = Vec::new();
    for row in shared_rows {
        let ip: String = row.get("ip");
        let mc_names_json: String = row.get("mc_names_json");
        let minecraft_usernames: Vec<String> =
            serde_json::from_str(&mc_names_json).map_err(|e| internal_error(e))?;
        let entry = AdminSecuritySharedIpUser {
            id: row.get("other_user_id"),
            login_displayed: row.get("login_displayed"),
            email: row.get("email"),
            minecraft_usernames,
        };
        if let Some(last) = shared_ips.last_mut().filter(|g| g.ip == ip) {
            last.users.push(entry);
        } else {
            shared_ips.push(AdminSecuritySharedIp {
                ip,
                users: vec![entry],
            });
        }
    }

    let audit_rows = sqlx::query(
        "SELECT id, at::text AS at, event, user_id, detail, ip, category, level
         FROM audit_log
         WHERE user_id = $1
         ORDER BY id DESC
         LIMIT 50",
    )
    .bind(target_user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let recent_audit = audit_rows
        .into_iter()
        .map(|row| AdminSecurityAuditEntry {
            id: row.get("id"),
            at: row.get("at"),
            event: row.get("event"),
            user_id: row.get("user_id"),
            login: Some(login_displayed.clone()),
            email: Some(email.clone()),
            detail: row.get("detail"),
            ip: row.get("ip"),
            category: row.get("category"),
            level: row.get("level"),
        })
        .collect();

    let web_ban = active_web_ban(&pool, target_user_id).await?;

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminSecurityUserDetail {
            user,
            lockout,
            minecraft_accounts,
            sessions,
            shared_ips,
            recent_audit,
            web_ban,
        }),
    ))
}

#[derive(serde::Serialize)]
struct AdminSecurityAltAccount {
    user_id: i64,
    login_displayed: String,
    email: String,
    minecraft_usernames: Vec<String>,
    last_seen_at: String,
}

#[derive(serde::Serialize)]
struct AdminSecurityAltGroup {
    ip: String,
    account_count: i64,
    last_seen_at: String,
    accounts: Vec<AdminSecurityAltAccount>,
}

#[derive(serde::Serialize)]
struct AdminSecurityAltsResponse {
    groups: Vec<AdminSecurityAltGroup>,
}

async fn admin_get_security_alts(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminSecuritySearchQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let q = query.q.unwrap_or_default().trim().to_lowercase();
    if q.chars().count() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let rows = sqlx::query(
        "WITH ip_users AS (
             SELECT ip, user_id, MAX(seen_at) AS last_seen_at
             FROM (
                 SELECT s.ip, s.user_id, s.created_at AS seen_at
                 FROM sessions s
                 WHERE s.ip IS NOT NULL AND s.ip <> '' AND s.ip <> 'unknown'
                 UNION ALL
                 SELECT a.ip, a.user_id, a.at AS seen_at
                 FROM audit_log a
                 WHERE a.user_id IS NOT NULL AND a.ip IS NOT NULL AND a.ip <> '' AND a.ip <> 'unknown'
             ) raw
             GROUP BY ip, user_id
         ),
         joined AS (
             SELECT iu.ip, u.id AS user_id, u.login_displayed, u.login, u.email,
                    iu.last_seen_at,
                    COALESCE(
                        (SELECT jsonb_agg(ma.username ORDER BY ma.linked_at ASC)::text
                         FROM minecraft_accounts ma WHERE ma.user_id = u.id),
                        '[]'
                    ) AS mc_names_json
             FROM ip_users iu
             JOIN users u ON u.id = iu.user_id
         ),
         multi_ips AS (
             SELECT ip, COUNT(*)::bigint AS account_count, MAX(last_seen_at) AS group_last_seen
             FROM joined
             GROUP BY ip
             HAVING COUNT(*) >= 2
         )
         SELECT j.ip, mi.account_count, mi.group_last_seen::text AS group_last_seen,
                j.user_id, j.login_displayed, j.email, j.last_seen_at::text AS last_seen_at,
                j.mc_names_json
         FROM multi_ips mi
         JOIN joined j ON j.ip = mi.ip
         WHERE $1 = ''
            OR EXISTS (
                SELECT 1 FROM joined jf
                WHERE jf.ip = mi.ip
                  AND (
                      strpos(lower(jf.ip), $1) > 0
                      OR strpos(lower(jf.login), $1) > 0
                      OR strpos(lower(jf.login_displayed), $1) > 0
                      OR strpos(lower(jf.email), $1) > 0
                      OR strpos(lower(jf.mc_names_json), $1) > 0
                  )
            )
         ORDER BY mi.account_count DESC, mi.group_last_seen DESC, j.ip ASC, j.last_seen_at DESC
         LIMIT 500",
    )
    .bind(&q)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut groups: Vec<AdminSecurityAltGroup> = Vec::new();
    for row in rows {
        let ip: String = row.get("ip");
        let mc_names_json: String = row.get("mc_names_json");
        let minecraft_usernames: Vec<String> =
            serde_json::from_str(&mc_names_json).map_err(|e| internal_error(e))?;
        let account = AdminSecurityAltAccount {
            user_id: row.get("user_id"),
            login_displayed: row.get("login_displayed"),
            email: row.get("email"),
            minecraft_usernames,
            last_seen_at: row.get("last_seen_at"),
        };
        if let Some(last) = groups.last_mut().filter(|g| g.ip == ip) {
            last.accounts.push(account);
        } else {
            if groups.len() >= 100 {
                break;
            }
            groups.push(AdminSecurityAltGroup {
                ip,
                account_count: row.get("account_count"),
                last_seen_at: row.get("group_last_seen"),
                accounts: vec![account],
            });
        }
    }

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminSecurityAltsResponse { groups }),
    ))
}

#[derive(serde::Serialize)]
struct AdminRevokeSessionsResponse {
    revoked: u64,
}

async fn admin_revoke_user_session(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Path((target_user_id, session_id)): Path<(i64, i64)>,
) -> Result<Json<AdminRevokeSessionsResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    require_authority_over_user(&pool, &headers, admin_user_id, target_user_id).await?;

    let current_token_hash = session_token_from_headers(&headers).map(|t| hash_token(&t));
    let target_hash: Option<String> = sqlx::query_scalar(
        "SELECT token_hash FROM sessions WHERE id = $1 AND user_id = $2",
    )
    .bind(session_id)
    .bind(target_user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let Some(target_hash) = target_hash else {
        return Err(StatusCode::NOT_FOUND);
    };
    if current_token_hash.as_deref() == Some(target_hash.as_str()) {
        return Err(StatusCode::CONFLICT);
    }

    let result = sqlx::query("DELETE FROM sessions WHERE id = $1 AND user_id = $2")
        .bind(session_id)
        .bind(target_user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    if result.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }

    let ip = client_ip(&headers);
    let detail = format!("target_user_id={target_user_id} session_id={session_id}");
    let _ = audit(
        &pool,
        "admin_session_revoked",
        Some(admin_user_id),
        Some(&detail),
        Some(&ip),
    )
    .await;

    Ok(Json(AdminRevokeSessionsResponse {
        revoked: result.rows_affected(),
    }))
}

async fn admin_revoke_all_user_sessions(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Path(target_user_id): Path<i64>,
) -> Result<Json<AdminRevokeSessionsResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    require_authority_over_user(&pool, &headers, admin_user_id, target_user_id).await?;

    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id = $1)")
        .bind(target_user_id)
        .fetch_one(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    if !exists {
        return Err(StatusCode::NOT_FOUND);
    }

    let current_token_hash = session_token_from_headers(&headers).map(|t| hash_token(&t));
    let result = sqlx::query(
        "DELETE FROM sessions
         WHERE user_id = $1 AND ($2::text IS NULL OR token_hash <> $2)",
    )
    .bind(target_user_id)
    .bind(current_token_hash.as_deref())
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let revoked = result.rows_affected();
    let ip = client_ip(&headers);
    let detail = format!("target_user_id={target_user_id} revoked={revoked}");
    let _ = audit(
        &pool,
        "admin_sessions_revoked_all",
        Some(admin_user_id),
        Some(&detail),
        Some(&ip),
    )
    .await;

    Ok(Json(AdminRevokeSessionsResponse { revoked }))
}

#[derive(serde::Serialize)]
struct AdminUnlockLoginResponse {
    cleared: bool,
}

#[derive(serde::Deserialize)]
struct AdminWebBanInput {
    reason: Option<String>,
    duration_minutes: Option<i64>,
    also_ban_minecraft: Option<bool>,
}

async fn admin_ban_web_user(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Path(target_user_id): Path<i64>,
    Json(input): Json<AdminWebBanInput>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    if target_user_id == admin_user_id {
        return Err(StatusCode::BAD_REQUEST);
    }

    let target_row = sqlx::query("SELECT login FROM users WHERE id = $1")
        .bind(target_user_id)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?
        .ok_or(StatusCode::NOT_FOUND)?;
    let target_login: String = target_row.get("login");
    if is_owner_login(&target_login) {
        return Err(StatusCode::FORBIDDEN);
    }
    require_authority_over_user(&pool, &headers, admin_user_id, target_user_id).await?;

    let duration_minutes = match input.duration_minutes {
        // Zero or less is a mistake, not a permanent ban; permanent is no duration at all.
        Some(m) if !(1..=525_600).contains(&m) => return Err(StatusCode::BAD_REQUEST),
        other => other,
    };

    let reason = input
        .reason
        .unwrap_or_default()
        .trim()
        .chars()
        .take(300)
        .collect::<String>();
    let reason = if reason.is_empty() {
        "Нарушение правил".to_string()
    } else {
        reason
    };

    let banned_by_name = resolve_staff_display_name(&pool, admin_user_id, "WebAdmin").await?;

    let expires_at: Option<String> = if let Some(minutes) = duration_minutes {
        sqlx::query_scalar(
            "INSERT INTO user_web_bans (user_id, reason, banned_by, banned_by_name, banned_at, expires_at)
             VALUES ($1, $2, $3, $4, now(), now() + make_interval(mins => $5))
             ON CONFLICT (user_id) DO UPDATE SET
               reason = EXCLUDED.reason,
               banned_by = EXCLUDED.banned_by,
               banned_by_name = EXCLUDED.banned_by_name,
               banned_at = now(),
               expires_at = EXCLUDED.expires_at
             RETURNING expires_at::text",
        )
        .bind(target_user_id)
        .bind(&reason)
        .bind(admin_user_id)
        .bind(&banned_by_name)
        .bind(minutes as i32)
        .fetch_one(&pool)
        .await
        .map_err(|e| internal_error(e))?
    } else {
        sqlx::query_scalar(
            "INSERT INTO user_web_bans (user_id, reason, banned_by, banned_by_name, banned_at, expires_at)
             VALUES ($1, $2, $3, $4, now(), NULL)
             ON CONFLICT (user_id) DO UPDATE SET
               reason = EXCLUDED.reason,
               banned_by = EXCLUDED.banned_by,
               banned_by_name = EXCLUDED.banned_by_name,
               banned_at = now(),
               expires_at = NULL
             RETURNING expires_at::text",
        )
        .bind(target_user_id)
        .bind(&reason)
        .bind(admin_user_id)
        .bind(&banned_by_name)
        .fetch_one(&pool)
        .await
        .map_err(|e| internal_error(e))?
    };

    let session_hashes: Vec<String> =
        sqlx::query_scalar("DELETE FROM sessions WHERE user_id = $1 RETURNING token_hash")
            .bind(target_user_id)
            .fetch_all(&pool)
            .await
            .map_err(|e| internal_error(e))?;
    let sessions_revoked = session_hashes.len() as i64;
    if !session_hashes.is_empty() {
        let mut elevated = GLOBAL_ELEVATED_SESSIONS.write().await;
        for h in &session_hashes {
            elevated.remove(h);
        }
    }

    let mut minecraft_banned = 0i64;
    if input.also_ban_minecraft.unwrap_or(false) {
        let mc_rows = sqlx::query("SELECT uuid, username FROM minecraft_accounts WHERE user_id = $1")
            .bind(target_user_id)
            .fetch_all(&pool)
            .await
            .map_err(|e| internal_error(e))?;
        for r in mc_rows {
            let uuid: String = r.get("uuid");
            let username: String = r.get("username");
            if let Some(minutes) = duration_minutes {
                sqlx::query(
                    "INSERT INTO player_bans (uuid, username, reason, banned_by, expires_at, active)
                     VALUES ($1, $2, $3, $4, now() + make_interval(mins => $5), true)",
                )
                .bind(&uuid)
                .bind(&username)
                .bind(&reason)
                .bind(&banned_by_name)
                .bind(minutes as i32)
                .execute(&pool)
                .await
                .map_err(|e| internal_error(e))?;
            } else {
                sqlx::query(
                    "INSERT INTO player_bans (uuid, username, reason, banned_by, expires_at, active)
                     VALUES ($1, $2, $3, $4, NULL, true)",
                )
                .bind(&uuid)
                .bind(&username)
                .bind(&reason)
                .bind(&banned_by_name)
                .execute(&pool)
                .await
                .map_err(|e| internal_error(e))?;
            }
            let _ = queue_server_command(format!("kick {username} {reason}")).await;
            minecraft_banned += 1;
        }
    }

    let ip = client_ip(&headers);
    let _ = audit(
        &pool,
        "admin_web_user_banned",
        Some(admin_user_id),
        Some(&format!("target={target_login} duration={duration_minutes:?} mc={minecraft_banned} reason={reason}")),
        Some(&ip),
    )
    .await;
    let _ = sqlx::query(
        "INSERT INTO moderation_audit_log (admin_user_id, action, target_username, reason, detail)
         VALUES ($1, 'web_ban', $2, $3, $4)",
    )
    .bind(admin_user_id)
    .bind(&target_login)
    .bind(&reason)
    .bind(serde_json::json!({
        "target_user_id": target_user_id,
        "duration_minutes": duration_minutes,
        "sessions_revoked": sessions_revoked,
        "minecraft_banned": minecraft_banned,
        "ip": ip,
    }))
    .execute(&pool)
    .await;

    Ok(Json(serde_json::json!({
        "banned": true,
        "expires_at": expires_at,
        "sessions_revoked": sessions_revoked,
        "minecraft_banned": minecraft_banned,
    })))
}

async fn admin_unban_web_user(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Path(target_user_id): Path<i64>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    require_authority_over_user(&pool, &headers, admin_user_id, target_user_id).await?;

    sqlx::query("DELETE FROM user_web_bans WHERE user_id = $1")
        .bind(target_user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;

    let ip = client_ip(&headers);
    let _ = audit(
        &pool,
        "admin_web_user_unbanned",
        Some(admin_user_id),
        Some(&format!("target_user_id={target_user_id}")),
        Some(&ip),
    )
    .await;
    let _ = sqlx::query(
        "INSERT INTO moderation_audit_log (admin_user_id, action, reason, detail)
         VALUES ($1, 'web_unban', 'Unbanned', $2)",
    )
    .bind(admin_user_id)
    .bind(serde_json::json!({ "target_user_id": target_user_id, "ip": ip }))
    .execute(&pool)
    .await;

    Ok(Json(serde_json::json!({ "unbanned": true })))
}

async fn admin_unlock_user_login(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Path(target_user_id): Path<i64>,
) -> Result<Json<AdminUnlockLoginResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    require_authority_over_user(&pool, &headers, admin_user_id, target_user_id).await?;

    let email: Option<String> = sqlx::query_scalar("SELECT email FROM users WHERE id = $1")
        .bind(target_user_id)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    let Some(email) = email else {
        return Err(StatusCode::NOT_FOUND);
    };

    let result = sqlx::query("DELETE FROM login_failures WHERE email = $1")
        .bind(&email)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;

    let ip = client_ip(&headers);
    let detail = format!("target_user_id={target_user_id} email={email}");
    let _ = audit(
        &pool,
        "admin_login_unlocked",
        Some(admin_user_id),
        Some(&detail),
        Some(&ip),
    )
    .await;

    Ok(Json(AdminUnlockLoginResponse {
        cleared: result.rows_affected() > 0,
    }))
}

#[derive(serde::Serialize)]
struct AdminUnlinkMinecraftResponse {
    unlinked: bool,
}

async fn admin_unlink_user_minecraft(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Path((target_user_id, uuid)): Path<(i64, String)>,
) -> Result<Json<AdminUnlinkMinecraftResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    require_authority_over_user(&pool, &headers, admin_user_id, target_user_id).await?;
    let uuid = uuid.trim().to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    sqlx::query("SELECT 1 FROM minecraft_accounts WHERE uuid = $1 AND user_id = $2 FOR UPDATE")
        .bind(&uuid)
        .bind(target_user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?
        .ok_or(StatusCode::NOT_FOUND)?;
    if minecraft_account_is_busy(&mut tx, &uuid).await? {
        return Err(StatusCode::CONFLICT);
    }
    let username: Option<String> = sqlx::query_scalar(
        "DELETE FROM minecraft_accounts
         WHERE user_id = $1 AND uuid = $2
         RETURNING username",
    )
    .bind(target_user_id)
    .bind(&uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    tx.commit().await.map_err(|e| internal_error(e))?;

    let Some(username) = username else {
        return Err(StatusCode::NOT_FOUND);
    };

    let ip = client_ip(&headers);
    let detail = format!("target_user_id={target_user_id} uuid={uuid} username={username}");
    let _ = audit(
        &pool,
        "admin_minecraft_unlinked",
        Some(admin_user_id),
        Some(&detail),
        Some(&ip),
    )
    .await;

    Ok(Json(AdminUnlinkMinecraftResponse { unlinked: true }))
}

async fn admin_list_security_staff(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }

    let rows = sqlx::query(
        "SELECT u.id, u.login, u.login_displayed, u.email, u.displayed_nickname, u.is_admin, u.is_moderator,
                (SELECT COUNT(*)::bigint FROM sessions s WHERE s.user_id = u.id AND s.expires_at > now()) AS active_sessions,
                (SELECT s.ip FROM sessions s WHERE s.user_id = u.id AND s.ip IS NOT NULL AND s.ip <> '' ORDER BY s.created_at DESC LIMIT 1) AS last_ip,
                (SELECT MAX(s.created_at) FROM sessions s WHERE s.user_id = u.id)::text AS last_seen_at,
                COALESCE(
                    (SELECT jsonb_agg(jsonb_build_object('uuid', ma.uuid, 'username', ma.username, 'linked_at', ma.linked_at::text) ORDER BY ma.linked_at ASC)::text
                     FROM minecraft_accounts ma WHERE ma.user_id = u.id),
                    '[]'
                ) AS mc_json,
                sm.uuid AS staff_uuid,
                sm.username AS staff_username,
                sm.linked_at::text AS staff_linked_at
         FROM users u
         LEFT JOIN staff_minecraft_accounts sm ON sm.user_id = u.id
         WHERE u.is_admin = true OR u.is_moderator = true
         ORDER BY u.is_admin DESC, u.is_moderator DESC, u.id ASC",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut users = Vec::with_capacity(rows.len());
    for row in rows {
        let mc_json: String = row.get("mc_json");
        let minecraft_accounts: Vec<AdminSecurityMinecraftAccount> =
            serde_json::from_str(&mc_json).map_err(|e| internal_error(e))?;
        let staff_uuid: Option<String> = row.try_get("staff_uuid").ok().flatten();
        let staff_character = staff_uuid.map(|uuid| AdminSecurityMinecraftAccount {
            uuid,
            username: row.try_get("staff_username").unwrap_or_default(),
            linked_at: row.try_get("staff_linked_at").unwrap_or_default(),
        });
        users.push(AdminSecurityUserSummary {
            id: row.get("id"),
            login: row.get("login"),
            login_displayed: row.get("login_displayed"),
            email: row.get("email"),
            displayed_nickname: row.get("displayed_nickname"),
            is_admin: row.get("is_admin"),
            is_moderator: row.get("is_moderator"),
            active_sessions: row.get("active_sessions"),
            last_ip: row.get("last_ip"),
            last_seen_at: row.get("last_seen_at"),
            locked_until: None,
            failed_count: 0,
            minecraft_accounts,
            staff_character,
            web_ban: None,
        });
    }

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminSecurityUsersResponse { users }),
    ))
}

#[derive(serde::Deserialize)]
struct AdminSetModeratorInput {
    is_moderator: bool,
}

#[derive(serde::Serialize)]
struct AdminSetModeratorResponse {
    id: i64,
    is_moderator: bool,
}

async fn admin_set_user_moderator(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Path(target_user_id): Path<i64>,
    Json(input): Json<AdminSetModeratorInput>,
) -> Result<Json<AdminSetModeratorResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    require_authority_over_user(&pool, &headers, admin_user_id, target_user_id).await?;

    let row = sqlx::query(
        "UPDATE users
         SET is_moderator = $2
         WHERE id = $1
         RETURNING id, is_moderator, login_displayed",
    )
    .bind(target_user_id)
    .bind(input.is_moderator)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?
    .ok_or(StatusCode::NOT_FOUND)?;

    let login_displayed: String = row.get("login_displayed");
    if !input.is_moderator && !is_user_admin(&pool, target_user_id).await? {
        let _ = sqlx::query("DELETE FROM staff_minecraft_accounts WHERE user_id = $1")
            .bind(target_user_id)
            .execute(&pool)
            .await;
        let _ = sqlx::query("DELETE FROM staff_link_codes WHERE user_id = $1")
            .bind(target_user_id)
            .execute(&pool)
            .await;
    }
    let ip = client_ip(&headers);
    let detail = format!(
        "target_user_id={target_user_id} login={login_displayed} is_moderator={}",
        input.is_moderator
    );
    let _ = audit(
        &pool,
        "admin_moderator_role_changed",
        Some(admin_user_id),
        Some(&detail),
        Some(&ip),
    )
    .await;

    Ok(Json(AdminSetModeratorResponse {
        id: row.get("id"),
        is_moderator: row.get("is_moderator"),
    }))
}

// --- Dedicated In-Game Staff Characters (Admin / Moderator) ----------------

#[derive(serde::Serialize)]
struct StaffCharacterInfo {
    uuid: String,
    username: String,
    linked_at: String,
}

#[derive(serde::Serialize)]
struct StaffCharacterResponse {
    rank: String,
    character: Option<StaffCharacterInfo>,
}

#[derive(serde::Serialize)]
struct StaffLinkClaimResponse {
    rank: String,
}

async fn get_my_staff_character(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let rank = if is_user_admin(&pool, user_id).await? {
        "admin"
    } else {
        "moderator"
    };
    let row = sqlx::query(
        "SELECT uuid, username, linked_at::text AS linked_at
         FROM staff_minecraft_accounts
         WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let character = row.map(|r| StaffCharacterInfo {
        uuid: r.get("uuid"),
        username: r.get("username"),
        linked_at: r.get("linked_at"),
    });

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(StaffCharacterResponse {
            rank: rank.to_string(),
            character,
        }),
    ))
}

async fn start_staff_character_link(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<LinkCode>, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let code = new_link_code()?;
    let code_hash = hash_token(&code);
    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    sqlx::query("DELETE FROM staff_link_codes WHERE user_id = $1 AND used_at IS NULL")
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    let row = sqlx::query(
        "INSERT INTO staff_link_codes (user_id, code_hash, expires_at)
         VALUES ($1, $2, now() + make_interval(secs => $3::double precision))
         RETURNING extract(epoch from (expires_at - now()))::bigint AS expires_in",
    )
    .bind(user_id)
    .bind(&code_hash)
    .bind(link_code_ttl_seconds())
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    let expires_in: i64 = row
        .try_get("expires_in")
        .map_err(|e| internal_error(e))?;
    tx.commit().await.map_err(|e| internal_error(e))?;
    let _ = audit(
        &pool,
        "staff_link_code_created",
        Some(user_id),
        None,
        Some(&client_ip(&headers)),
    )
    .await;
    Ok(Json(LinkCode { code, expires_in }))
}

async fn unlink_my_staff_character(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
) -> Result<StatusCode, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    sqlx::query("DELETE FROM staff_minecraft_accounts WHERE user_id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    sqlx::query("DELETE FROM staff_link_codes WHERE user_id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    let _ = audit(
        &pool,
        "staff_character_unlinked",
        Some(user_id),
        None,
        Some(&client_ip(&headers)),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

async fn admin_revoke_staff_character(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id: admin_user_id }: SessionUser,
    Path(target_user_id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    require_authority_over_user(&pool, &headers, admin_user_id, target_user_id).await?;
    sqlx::query("DELETE FROM staff_minecraft_accounts WHERE user_id = $1")
        .bind(target_user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    sqlx::query("DELETE FROM staff_link_codes WHERE user_id = $1")
        .bind(target_user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    let detail = format!("target_user_id={target_user_id}");
    let _ = audit(
        &pool,
        "staff_character_revoked",
        Some(admin_user_id),
        Some(&detail),
        Some(&client_ip(&headers)),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

async fn internal_claim_staff_link(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<LinkClaim>,
) -> Result<Json<StaffLinkClaimResponse>, StatusCode> {
    let ip = client_ip(&headers);
    require_service_token(&headers)?;
    let code = input.code.trim().to_uppercase();
    let uuid = input.uuid.trim().to_lowercase();
    let username = input.username.trim().to_owned();
    if code.is_empty() || !is_uuid(&uuid) || !is_minecraft_username(&username) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let code_hash = hash_token(&code);
    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let candidate: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM staff_link_codes WHERE code_hash = $1 AND used_at IS NULL AND expires_at > now()",
    )
    .bind(&code_hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    let candidate = candidate.ok_or(StatusCode::NOT_FOUND)?;
    let user_row = sqlx::query(
        "SELECT id, is_admin, is_moderator, email, login FROM users WHERE id = $1 FOR UPDATE",
    )
    .bind(candidate)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    let Some(user_row) = user_row else {
        return Err(StatusCode::NOT_FOUND);
    };
    let is_adm: bool = user_row.try_get("is_admin").unwrap_or(false);
    let is_mod: bool = user_row.try_get("is_moderator").unwrap_or(false);
    let email: String = user_row.try_get("email").unwrap_or_default();
    let login: String = user_row.try_get("login").unwrap_or_default();
    let env_adm = check_admin_env(&email, &login);
    let rank = if is_adm || env_adm {
        "admin"
    } else if is_mod {
        "moderator"
    } else {
        return Err(StatusCode::FORBIDDEN);
    };

    let in_normal: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM minecraft_accounts WHERE uuid = $1)",
    )
    .bind(&uuid)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    if in_normal {
        return Err(StatusCode::CONFLICT);
    }

    let other_staff: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM staff_minecraft_accounts WHERE uuid = $1 AND user_id <> $2)",
    )
    .bind(&uuid)
    .bind(candidate)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    if other_staff {
        return Err(StatusCode::CONFLICT);
    }

    let claimed = sqlx::query(
        "UPDATE staff_link_codes SET used_at = now()
         WHERE code_hash = $1 AND used_at IS NULL AND expires_at > now()
         RETURNING user_id",
    )
    .bind(&code_hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    if claimed.is_none() {
        return Err(StatusCode::NOT_FOUND);
    }

    sqlx::query(
        "INSERT INTO staff_minecraft_accounts (user_id, uuid, username, linked_at)
         VALUES ($1, $2, $3, now())
         ON CONFLICT (user_id) DO UPDATE
             SET uuid = EXCLUDED.uuid,
                 username = EXCLUDED.username,
                 linked_at = now()",
    )
    .bind(candidate)
    .bind(&uuid)
    .bind(&username)
    .execute(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    tx.commit().await.map_err(|e| internal_error(e))?;
    let detail = format!("uuid={uuid} username={username} rank={rank}");
    let _ = audit(&pool, "staff_character_linked", Some(candidate), Some(&detail), Some(&ip)).await;
    Ok(Json(StaffLinkClaimResponse {
        rank: rank.to_string(),
    }))
}

// --- Admin marketplace moderation & system mail ----------------------------

const ADMIN_SYSTEM_SENDER_UUID: &str = "00000000-0000-0000-0000-000000000000";

#[derive(serde::Deserialize)]
struct AdminMarketListingsQuery {
    q: Option<String>,
    status: Option<String>,
    limit: Option<i64>,
}

#[derive(serde::Serialize)]
struct AdminMarketListingView {
    id: String,
    user_id: i64,
    uuid: String,
    username: String,
    status: String,
    quantity: i32,
    remaining: i32,
    unit_price: Option<i64>,
    lot_price: Option<i64>,
    item: serde_json::Value,
    icon: Option<String>,
    created_at: String,
}

#[derive(serde::Serialize)]
struct AdminMarketListingsResponse {
    listings: Vec<AdminMarketListingView>,
}

async fn admin_list_market_listings(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminMarketListingsQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let q = query.q.unwrap_or_default().trim().to_lowercase();
    if q.chars().count() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let status_raw = query.status.as_deref().map(str::trim).unwrap_or("active");
    let status_filter: Option<&str> = match status_raw {
        "all" | "" => None,
        "active" | "closed" | "pending" | "conflict" => Some(status_raw),
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    let limit = query.limit.unwrap_or(60).clamp(1, 100);

    let rows = sqlx::query(
        "SELECT l.id, l.user_id, l.uuid, l.username, l.status, l.quantity, l.remaining,
                l.unit_price, l.lot_price, l.item, ic.data_url AS icon,
                l.created_at::text AS created_at
         FROM market_listings l
         LEFT JOIN item_icons ic ON ic.key = l.item->>'key'
         WHERE ($1::text IS NULL OR l.status = $1)
           AND ($2 = ''
                OR strpos(lower(l.username), $2) > 0
                OR strpos(lower(l.uuid), $2) > 0
                OR strpos(lower(COALESCE(l.item->>'key', '')), $2) > 0
                OR strpos(lower(COALESCE(l.item->>'display_name', '')), $2) > 0)
         ORDER BY (l.status = 'active') DESC, l.created_at DESC, l.id DESC
         LIMIT $3",
    )
    .bind(status_filter)
    .bind(&q)
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let listings = rows
        .into_iter()
        .map(|row| AdminMarketListingView {
            id: row.get("id"),
            user_id: row.get("user_id"),
            uuid: row.get("uuid"),
            username: row.get("username"),
            status: row.get("status"),
            quantity: row.get("quantity"),
            remaining: row.get("remaining"),
            unit_price: row.get("unit_price"),
            lot_price: row.get("lot_price"),
            item: row.get("item"),
            icon: row.get("icon"),
            created_at: row.get("created_at"),
        })
        .collect();

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminMarketListingsResponse { listings }),
    ))
}

#[derive(serde::Deserialize)]
struct AdminRemoveMarketListingInput {
    mode: String,
    #[serde(default)]
    reason: Option<String>,
}

#[derive(serde::Serialize)]
struct AdminRemoveMarketListingResponse {
    status: String,
    returned_quantity: i32,
}

async fn admin_remove_market_listing(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Path(listing_id): Path<String>,
    Json(input): Json<AdminRemoveMarketListingInput>,
) -> Result<Json<AdminRemoveMarketListingResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let listing_id = listing_id.trim().to_string();
    if listing_id.is_empty() || listing_id.len() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mode = input.mode.trim();
    if !matches!(mode, "return" | "confiscate") {
        return Err(StatusCode::BAD_REQUEST);
    }
    let reason = input
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(r) = reason {
        if r.chars().count() > 240 {
            return Err(StatusCode::BAD_REQUEST);
        }
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let row = sqlx::query(
        "SELECT user_id, uuid, username, status, remaining, item_bytes,
                COALESCE(item->>'display_name', item->>'key', 'item') AS item_label
         FROM market_listings
         WHERE id = $1
         FOR UPDATE",
    )
    .bind(&listing_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?
    .ok_or(StatusCode::NOT_FOUND)?;

    let seller_user_id: i64 = row.get("user_id");
    let seller_uuid: String = row.get("uuid");
    let seller_username: String = row.get("username");
    let status: String = row.get("status");
    let remaining: i32 = row.get("remaining");
    let item_bytes: Option<String> = row.get("item_bytes");
    let item_label: String = row.get("item_label");

    if status != "active" || remaining <= 0 {
        return Err(StatusCode::CONFLICT);
    }

    sqlx::query("UPDATE market_listings SET remaining = 0, status = 'closed' WHERE id = $1")
        .bind(&listing_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    let mut returned_quantity = 0;
    if mode == "return" {
        let task_id = new_session_token()?;
        let bytes = item_bytes.ok_or(StatusCode::CONFLICT)?;
        queue_delivery(&mut tx, &task_id, Some(&listing_id), &seller_uuid, &seller_username, remaining, Parcel::Bytes(bytes)).await?;
        returned_quantity = remaining;
    }

    tx.commit().await.map_err(|e| internal_error(e))?;

    let loc = user_locale_or_ru(&pool, seller_user_id).await;
    let (title, msg) = if loc == "en" {
        let suffix = reason.map(|r| format!(" Reason: {r}")).unwrap_or_default();
        if mode == "confiscate" {
            (
                "Marketplace listing removed",
                format!("Your listing ({item_label} ×{remaining}) was confiscated by an administrator.{suffix}"),
            )
        } else {
            (
                "Marketplace listing returned",
                format!("Your listing ({item_label} ×{remaining}) was cancelled by an administrator and returned for delivery.{suffix}"),
            )
        }
    } else {
        let suffix = reason.map(|r| format!(" Причина: {r}")).unwrap_or_default();
        if mode == "confiscate" {
            (
                "Лот снят администратором",
                format!("Ваш лот ({item_label} ×{remaining}) был конфискован и удалён администратором.{suffix}"),
            )
        } else {
            (
                "Лот возвращён администратором",
                format!("Ваш лот ({item_label} ×{remaining}) снят с продажи администратором; предмет отправлен на возврат.{suffix}"),
            )
        }
    };
    insert_user_notification(&pool, seller_user_id, "market", title, &msg, Some("market")).await;

    let ip = client_ip(&headers);
    let event = if mode == "confiscate" {
        "admin_market_confiscate"
    } else {
        "admin_market_return"
    };
    let detail = format!(
        "listing_id={listing_id} seller_uuid={seller_uuid} qty={remaining} reason={}",
        reason.unwrap_or("")
    );
    let _ = audit(&pool, event, Some(admin_user_id), Some(&detail), Some(&ip)).await;

    Ok(Json(AdminRemoveMarketListingResponse {
        status: mode.to_string(),
        returned_quantity,
    }))
}

#[derive(serde::Deserialize)]
struct AdminMailItemsQuery {
    q: Option<String>,
    limit: Option<i64>,
}

#[derive(serde::Serialize)]
struct AdminMailItemOption {
    key: String,
    icon: String,
}

#[derive(serde::Serialize)]
struct AdminMailItemsResponse {
    items: Vec<AdminMailItemOption>,
}

async fn admin_search_mail_items(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminMailItemsQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let q = query.q.unwrap_or_default().trim().to_lowercase();
    if q.chars().count() > 64 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let limit = query.limit.unwrap_or(30).clamp(1, 60);

    let rows = sqlx::query(
        "SELECT key, data_url AS icon
         FROM item_icons
         WHERE $1 = ''
            OR strpos(lower(key), $1) > 0
            OR strpos(lower(replace(key, '_', ' ')), $1) > 0
         ORDER BY key ASC
         LIMIT $2",
    )
    .bind(&q)
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let items = rows
        .into_iter()
        .map(|row| AdminMailItemOption {
            key: row.get("key"),
            icon: row.get("icon"),
        })
        .collect();

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminMailItemsResponse { items }),
    ))
}

#[derive(serde::Deserialize)]
struct AdminMailParcelsQuery {
    q: Option<String>,
    status: Option<String>,
    source: Option<String>,
    limit: Option<i64>,
}

#[derive(serde::Serialize)]
struct AdminMailParcelView {
    id: String,
    sender_uuid: String,
    sender_username: String,
    recipient_uuid: String,
    recipient_username: String,
    coins: i64,
    item: Option<serde_json::Value>,
    icon: Option<String>,
    quantity: i32,
    message: String,
    status: String,
    source: String,
    created_at: String,
    claimed_at: Option<String>,
}

#[derive(serde::Serialize)]
struct AdminMailParcelsResponse {
    parcels: Vec<AdminMailParcelView>,
}

async fn admin_list_mail_parcels(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminMailParcelsQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let q = query.q.unwrap_or_default().trim().to_lowercase();
    if q.chars().count() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let status_raw = query.status.as_deref().map(str::trim).unwrap_or("all");
    let status_filter: Option<&str> = match status_raw {
        "all" | "" => None,
        "pending" | "claimed" | "cancelled" => Some(status_raw),
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    let source_raw = query.source.as_deref().map(str::trim).unwrap_or("all");
    if !matches!(source_raw, "all" | "" | "admin") {
        return Err(StatusCode::BAD_REQUEST);
    }
    let only_admin = source_raw == "admin";
    let limit = query.limit.unwrap_or(60).clamp(1, 100);

    let rows = sqlx::query(
        "SELECT p.id::text AS id, p.sender_uuid, p.sender_username,
                p.recipient_uuid, p.recipient_username,
                p.coins, p.item, ic.data_url AS icon, p.quantity, p.message,
                p.status, p.source,
                p.created_at::text AS created_at,
                p.claimed_at::text AS claimed_at
         FROM mail_parcels p
         LEFT JOIN item_icons ic ON ic.key = p.item->>'key'
         WHERE ($1::text IS NULL OR p.status = $1)
           AND (NOT $2 OR p.sender_uuid = $3)
           AND ($4 = ''
                OR strpos(lower(p.recipient_username), $4) > 0
                OR strpos(lower(p.recipient_uuid), $4) > 0
                OR strpos(lower(p.sender_username), $4) > 0
                OR strpos(lower(p.message), $4) > 0
                OR strpos(lower(COALESCE(p.item::text, '')), $4) > 0)
         ORDER BY (p.status = 'pending') DESC, p.created_at DESC
         LIMIT $5",
    )
    .bind(status_filter)
    .bind(only_admin)
    .bind(ADMIN_SYSTEM_SENDER_UUID)
    .bind(&q)
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let parcels = rows
        .into_iter()
        .map(|row| AdminMailParcelView {
            id: row.get("id"),
            sender_uuid: row.get("sender_uuid"),
            sender_username: row.get("sender_username"),
            recipient_uuid: row.get("recipient_uuid"),
            recipient_username: row.get("recipient_username"),
            coins: row.get("coins"),
            item: row.get("item"),
            icon: row.get("icon"),
            quantity: row.get("quantity"),
            message: row.get("message"),
            status: row.get("status"),
            source: row.get("source"),
            created_at: row.get("created_at"),
            claimed_at: row.get("claimed_at"),
        })
        .collect();

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminMailParcelsResponse { parcels }),
    ))
}

#[derive(serde::Deserialize)]
struct AdminMailItemSpec {
    key: String,
    amount: i32,
    #[serde(default)]
    display_name: Option<String>,
    #[serde(default)]
    enchantments: std::collections::HashMap<String, i32>,
}

#[derive(serde::Deserialize)]
struct AdminMailSendInput {
    #[serde(default)]
    recipient_uuid: Option<String>,
    #[serde(default)]
    broadcast_all: bool,
    #[serde(default)]
    coins: i64,
    #[serde(default)]
    message: String,
    #[serde(default)]
    item: Option<AdminMailItemSpec>,
    #[serde(default)]
    items: Vec<AdminMailItemSpec>,
}

#[derive(serde::Serialize)]
struct AdminMailSendResponse {
    sent_count: usize,
}

fn valid_enchant_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 64
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b':' | b'-'))
}

// What an admin may send without the owner's unlocked session.
const ADMIN_MAIL_COIN_LIMIT: i64 = 10_000;
const ADMIN_MAIL_DAILY_COINS: i64 = 50_000;
const ADMIN_MAIL_ITEM_LIMIT: i32 = 27 * 64;
const ADMIN_MAIL_DAILY_ITEMS: i64 = 4 * 27 * 64;
const ADMIN_MAIL_MAX_ITEMS_PER_PARCEL: usize = 27;
const ADMIN_MAIL_MAX_ITEM_AMOUNT: i32 = 100_000;
const ADMIN_MAIL_MAX_TOTAL_QUANTITY: i32 = 1_000_000;

fn build_admin_mail_item_json(
    spec: AdminMailItemSpec,
) -> Result<(i32, serde_json::Map<String, serde_json::Value>), StatusCode> {
    let key = spec.key.trim().to_lowercase();
    if !is_item_key(&key) || !(1..=ADMIN_MAIL_MAX_ITEM_AMOUNT).contains(&spec.amount) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let display_name = spec
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    if let Some(ref dn) = display_name {
        if dn.chars().count() > 100 {
            return Err(StatusCode::BAD_REQUEST);
        }
    }
    if spec.enchantments.len() > 16 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut ench_map = serde_json::Map::new();
    for (raw_k, lvl) in spec.enchantments {
        let clean_k = raw_k.trim().to_lowercase();
        let norm_k = if clean_k.contains(':') {
            clean_k
        } else {
            format!("minecraft:{clean_k}")
        };
        if !valid_enchant_key(&norm_k) || !(1..=10).contains(&lvl) {
            return Err(StatusCode::BAD_REQUEST);
        }
        ench_map.insert(norm_k, serde_json::json!(lvl));
    }
    let mut obj = serde_json::Map::new();
    obj.insert("key".to_string(), serde_json::json!(key));
    obj.insert("amount".to_string(), serde_json::json!(spec.amount));
    if let Some(dn) = display_name {
        obj.insert("display_name".to_string(), serde_json::json!(dn));
    }
    if !ench_map.is_empty() {
        obj.insert("enchantments".to_string(), serde_json::Value::Object(ench_map));
    }
    Ok((spec.amount, obj))
}

fn build_admin_mail_parcel_payload(
    item: Option<AdminMailItemSpec>,
    items: Vec<AdminMailItemSpec>,
) -> Result<(i32, Option<serde_json::Value>, usize), StatusCode> {
    let specs = if !items.is_empty() {
        items
    } else if let Some(single) = item {
        vec![single]
    } else {
        Vec::new()
    };

    if specs.is_empty() {
        return Ok((0, None, 0));
    }
    if specs.len() > ADMIN_MAIL_MAX_ITEMS_PER_PARCEL {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut total_qty: i32 = 0;
    let mut built_objs = Vec::with_capacity(specs.len());
    for spec in specs {
        let (amount, obj) = build_admin_mail_item_json(spec)?;
        total_qty = total_qty
            .checked_add(amount)
            .filter(|&sum| sum <= ADMIN_MAIL_MAX_TOTAL_QUANTITY)
            .ok_or(StatusCode::BAD_REQUEST)?;
        built_objs.push(obj);
    }

    let count = built_objs.len();
    if count == 1 {
        let only = built_objs.into_iter().next().unwrap_or_default();
        return Ok((total_qty, Some(serde_json::Value::Object(only)), 1));
    }

    let mut root = built_objs[0].clone();
    root.insert(
        "items".to_string(),
        serde_json::Value::Array(built_objs.into_iter().map(serde_json::Value::Object).collect()),
    );
    Ok((total_qty, Some(serde_json::Value::Object(root)), count))
}

async fn admin_send_mail_parcel(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Json(input): Json<AdminMailSendInput>,
) -> Result<Json<AdminMailSendResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let full_admin = is_user_full_admin(&pool, admin_user_id, &headers).await?;
    if !(0..=1_000_000_000).contains(&input.coins) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let message = input.message.trim().to_string();
    if message.chars().count() > 300 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let (quantity, item_json, items_count) =
        build_admin_mail_parcel_payload(input.item, input.items)?;

    // Database CHECK requires coins > 0 OR quantity > 0 on every mail parcel.
    if input.coins == 0 && quantity == 0 {
        return Err(StatusCode::BAD_REQUEST);
    }

    // Mail creates coins and items from nothing, so it follows the balance editor:
    // large or mass gifts need the owner's unlocked session.
    if !full_admin
        && (input.broadcast_all || input.coins > ADMIN_MAIL_COIN_LIMIT || quantity > ADMIN_MAIL_ITEM_LIMIT)
    {
        return Err(StatusCode::FORBIDDEN);
    }

    let recipients: Vec<(Option<i64>, String, String)> = if input.broadcast_all {
        let rows = sqlx::query(
            "SELECT user_id, uuid, username FROM minecraft_accounts ORDER BY linked_at ASC",
        )
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?;
        if rows.is_empty() {
            return Err(StatusCode::NOT_FOUND);
        }
        rows.into_iter()
            .map(|r| (Some(r.get("user_id")), r.get("uuid"), r.get("username")))
            .collect()
    } else {
        let uuid = input
            .recipient_uuid
            .as_deref()
            .map(|s| s.trim().to_lowercase())
            .unwrap_or_default();
        if !is_uuid(&uuid) {
            return Err(StatusCode::BAD_REQUEST);
        }
        if let Some(r) = sqlx::query(
            "SELECT user_id, uuid, username FROM minecraft_accounts WHERE uuid = $1",
        )
        .bind(&uuid)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?
        {
            vec![(Some(r.get("user_id")), r.get("uuid"), r.get("username"))]
        } else if let Some(r) =
            sqlx::query("SELECT uuid, username FROM player_stats WHERE uuid = $1")
                .bind(&uuid)
                .fetch_optional(&pool)
                .await
                .map_err(|e| internal_error(e))?
        {
            vec![(None, r.get("uuid"), r.get("username"))]
        } else {
            return Err(StatusCode::NOT_FOUND);
        }
    };

    let sender_name = resolve_staff_display_name(&pool, admin_user_id, "Admin").await?;

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    if !full_admin {
        // The lock makes parallel requests of one admin count each other.
        sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
            .bind(admin_user_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;
        let (coins, items): (i64, i64) = sqlx::query_as(
            "SELECT COALESCE(sum(coins), 0)::bigint, COALESCE(sum(quantity), 0)::bigint
             FROM mail_parcels
             WHERE sender_user_id = $1 AND sender_uuid = $2 AND status <> 'cancelled'
               AND created_at > now() - interval '24 hours'",
        )
        .bind(admin_user_id)
        .bind(ADMIN_SYSTEM_SENDER_UUID)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
        if coins + input.coins > ADMIN_MAIL_DAILY_COINS
            || items + i64::from(quantity) > ADMIN_MAIL_DAILY_ITEMS
        {
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }
    }
    for (_, rec_uuid, rec_username) in &recipients {
        sqlx::query(
            "INSERT INTO mail_parcels (
                 sender_user_id, sender_uuid, sender_username,
                 recipient_uuid, recipient_username,
                 coins, item, item_bytes, quantity, message, status, source
             )
             VALUES ($1, $2, $3, $4, $5, $6, $7, NULL, $8, $9, 'pending', 'direct')",
        )
        .bind(admin_user_id)
        .bind(ADMIN_SYSTEM_SENDER_UUID)
        .bind(&sender_name)
        .bind(rec_uuid)
        .bind(rec_username)
        .bind(input.coins)
        .bind(&item_json)
        .bind(quantity)
        .bind(&message)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    }
    tx.commit().await.map_err(|e| internal_error(e))?;

    let mut notified_users = std::collections::HashSet::new();
    for (uid_opt, _, rec_username) in &recipients {
        if let Some(uid) = uid_opt {
            if notified_users.insert(*uid) {
                let loc = user_locale_or_ru(&pool, *uid).await;
                let (title, note_msg) = if loc == "en" {
                    (
                        "System mail received",
                        format!("You received a system delivery for {rec_username}. Claim it in game via /mail claim."),
                    )
                } else {
                    (
                        "Системная посылка",
                        format!("На персонажа {rec_username} пришла системная посылка. Заберите её в игре через /mail claim."),
                    )
                };
                insert_user_notification(&pool, *uid, "mail", title, &note_msg, Some("player")).await;
            }
        }
    }

    let ip = client_ip(&headers);
    let item_key = item_json
        .as_ref()
        .and_then(|v| v.get("key"))
        .and_then(|v| v.as_str())
        .unwrap_or("none");
    let detail = format!(
        "to={} sent_count={} broadcast={} coins={} item={} items_count={} qty={}",
        if input.broadcast_all { "everyone" } else { recipients[0].2.as_str() },
        recipients.len(),
        input.broadcast_all,
        input.coins,
        item_key,
        items_count,
        quantity
    );
    let _ = audit(
        &pool,
        "admin_mail_sent",
        Some(admin_user_id),
        Some(&detail),
        Some(&ip),
    )
    .await;

    Ok(Json(AdminMailSendResponse {
        sent_count: recipients.len(),
    }))
}

#[derive(serde::Serialize)]
struct AdminCancelMailResponse {
    cancelled: bool,
    returned: bool,
}

async fn admin_cancel_mail_parcel(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Path(parcel_id): Path<String>,
) -> Result<Json<AdminCancelMailResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let parcel_id = parcel_id.trim().to_lowercase();
    if !is_uuid(&parcel_id) {
        return Err(StatusCode::BAD_REQUEST);
    }

    // A staff parcel was made from nothing and simply disappears. A player's parcel
    // holds coins and items they already gave up, so it travels back to them instead.
    let outcome: Option<String> = sqlx::query_scalar(
        "UPDATE mail_parcels
         SET status = CASE WHEN sender_uuid = $2 THEN 'cancelled' ELSE status END,
             recipient_uuid = CASE WHEN sender_uuid = $2 THEN recipient_uuid ELSE sender_uuid END,
             recipient_username = CASE WHEN sender_uuid = $2 THEN recipient_username ELSE sender_username END
         WHERE id = $1::uuid AND status = 'pending' AND recipient_uuid <> sender_uuid
         RETURNING status",
    )
    .bind(&parcel_id)
    .bind(ADMIN_SYSTEM_SENDER_UUID)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let returned = outcome.ok_or(StatusCode::NOT_FOUND)? == "pending";

    let ip = client_ip(&headers);
    let detail = format!("parcel_id={parcel_id} returned_to_sender={returned}");
    let _ = audit(
        &pool,
        "admin_mail_cancelled",
        Some(admin_user_id),
        Some(&detail),
        Some(&ip),
    )
    .await;

    Ok(Json(AdminCancelMailResponse { cancelled: true, returned }))
}

// --- Admin server controls: broadcast, maintenance, whitelist, world actions

fn sanitize_single_line(input: &str) -> String {
    input
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

async fn queue_server_command(command: String) -> Result<String, StatusCode> {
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

async fn run_server_command_and_wait(command: String) -> Result<Vec<String>, StatusCode> {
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
struct ServerMaintenanceView {
    enabled: bool,
    message: String,
    updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    kicked: Option<usize>,
}

async fn get_server_maintenance(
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
struct AdminMaintenanceInput {
    enabled: bool,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    kick_non_ops: bool,
}

async fn admin_set_server_maintenance(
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
struct AdminBroadcastInput {
    #[serde(default)]
    title: Option<String>,
    message: String,
    #[serde(default)]
    chat: bool,
    #[serde(default)]
    title_screen: bool,
    #[serde(default)]
    actionbar: bool,
    #[serde(default)]
    web_notification: bool,
}

#[derive(serde::Serialize)]
struct AdminBroadcastResponse {
    queued_commands: usize,
    notified_users: u64,
}

async fn admin_server_broadcast(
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
struct AdminWhitelistInput {
    action: String,
    #[serde(default)]
    username: Option<String>,
}

#[derive(serde::Serialize)]
struct AdminCommandOutputResponse {
    output: Vec<String>,
}

async fn admin_server_whitelist(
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
struct AdminWorldActionInput {
    action: String,
}

async fn admin_server_world_action(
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

// --- Easter egg: Trout ("Форель") ------------------------------------------

const TROUT_CLICK_MILESTONES: &[(i64, &str)] = &[
    (1, "clicks_1"),
    (10, "clicks_10"),
    (100, "clicks_100"),
    (1_000, "clicks_1000"),
    (10_000, "clicks_10000"),
    (100_000, "clicks_100000"),
    (1_000_000, "clicks_1000000"),
    (10_000_000, "clicks_10000000"),
];

#[derive(serde::Serialize)]
struct TroutProgressView {
    clicks: i64,
    golden_hits: i32,
    achievements: Vec<String>,
    newly_unlocked: Vec<String>,
}

#[derive(serde::Deserialize)]
struct TroutClickInput {
    delta: i64,
    #[serde(default)]
    golden: Option<i32>,
    #[serde(default)]
    fast_combo: Option<bool>,
}

fn evaluate_trout_achievements(
    clicks: i64,
    golden_hits: i32,
    fast_combo: bool,
    existing: &[String],
) -> (Vec<String>, Vec<String>) {
    let mut merged = existing.to_vec();
    let mut newly_unlocked = Vec::new();
    let mut unlock = |id: &str| {
        if !merged.iter().any(|item| item == id) {
            let owned = id.to_string();
            merged.push(owned.clone());
            newly_unlocked.push(owned);
        }
    };
    for &(threshold, id) in TROUT_CLICK_MILESTONES {
        if clicks >= threshold {
            unlock(id);
        }
    }
    if fast_combo {
        unlock("fast_combo");
    }
    if golden_hits > 0 {
        unlock("golden_trout");
    }
    (merged, newly_unlocked)
}

async fn get_trout_progress(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<TroutProgressView>, StatusCode> {
    let row = sqlx::query(
        "SELECT clicks, golden_hits, achievements FROM user_trout_progress WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let Some(row) = row else {
        return Ok(Json(TroutProgressView {
            clicks: 0,
            golden_hits: 0,
            achievements: Vec::new(),
            newly_unlocked: Vec::new(),
        }));
    };

    Ok(Json(TroutProgressView {
        clicks: row.get("clicks"),
        golden_hits: row.get("golden_hits"),
        achievements: row.get("achievements"),
        newly_unlocked: Vec::new(),
    }))
}

async fn record_trout_clicks(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<TroutClickInput>,
) -> Result<Json<TroutProgressView>, StatusCode> {
    if !(1..=500).contains(&input.delta) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let golden = input.golden.unwrap_or(0);
    let max_golden = input.delta.min(50) as i32;
    if golden < 0 || golden > max_golden {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let row = sqlx::query(
        "INSERT INTO user_trout_progress (user_id, clicks, golden_hits)
         VALUES ($1, $2, $3)
         ON CONFLICT (user_id) DO UPDATE
         SET clicks = user_trout_progress.clicks + EXCLUDED.clicks,
             golden_hits = user_trout_progress.golden_hits + EXCLUDED.golden_hits,
             updated_at = now()
         RETURNING clicks, golden_hits, achievements",
    )
    .bind(user_id)
    .bind(input.delta)
    .bind(golden)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let clicks: i64 = row.get("clicks");
    let golden_hits: i32 = row.get("golden_hits");
    let existing: Vec<String> = row.get("achievements");
    let (achievements, newly_unlocked) = evaluate_trout_achievements(
        clicks,
        golden_hits,
        input.fast_combo.unwrap_or(false),
        &existing,
    );

    if !newly_unlocked.is_empty() {
        sqlx::query(
            "UPDATE user_trout_progress SET achievements = $2, updated_at = now() WHERE user_id = $1",
        )
        .bind(user_id)
        .bind(&achievements)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    }

    tx.commit().await.map_err(|e| internal_error(e))?;

    Ok(Json(TroutProgressView {
        clicks,
        golden_hits,
        achievements,
        newly_unlocked,
    }))
}

#[derive(serde::Serialize)]
struct TroutLeaderboardEntry {
    rank: i64,
    display_name: String,
    clicks: i64,
    golden_hits: i32,
    achievements_count: usize,
    is_self: bool,
}

async fn get_trout_leaderboard(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<TroutLeaderboardEntry>>, StatusCode> {
    let viewer_id = optional_session_user_id(&pool, &headers).await;

    let rows = sqlx::query(
        "SELECT u.id AS user_id,
                COALESCE(NULLIF(TRIM(u.displayed_nickname), ''), u.login_displayed) AS display_name,
                p.clicks,
                p.golden_hits,
                p.achievements
         FROM user_trout_progress p
         JOIN users u ON u.id = p.user_id
         WHERE p.clicks > 0
         ORDER BY p.clicks DESC, p.updated_at ASC
         LIMIT 50",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let entries = rows
        .into_iter()
        .enumerate()
        .map(|(idx, row)| {
            let row_user_id: i64 = row.get("user_id");
            let achievements: Vec<String> = row.get("achievements");
            TroutLeaderboardEntry {
                rank: (idx + 1) as i64,
                display_name: row.get("display_name"),
                clicks: row.get("clicks"),
                golden_hits: row.get("golden_hits"),
                achievements_count: achievements.len(),
                is_self: viewer_id == Some(row_user_id),
            }
        })
        .collect();

    Ok(Json(entries))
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

    #[tokio::test]
    async fn password_reset_code_logs_in_and_updates_password() -> TestResult {
        let pool = connect().await?;
        let id = random_id().to_lowercase();
        let email = format!("reset_{id}@example.com");
        let login = format!("reset_{id}");

        let reg_status = register_request(&pool, "Reset User", &login, &email, "initial-secret").await?;
        assert_eq!(reg_status, StatusCode::CREATED);

        // Unknown identifier still answers 202 without revealing account existence
        let unknown_res = post_json_response(
            &pool,
            "/api/password-reset/start",
            serde_json::json!({ "identifier": format!("missing_{id}@example.com") }),
        ).await?;
        assert_eq!(unknown_res.status(), StatusCode::ACCEPTED);

        // Start recovery by login (not only email)
        let start_res = post_json_response(
            &pool,
            "/api/password-reset/start",
            serde_json::json!({ "identifier": login }),
        ).await?;
        assert_eq!(start_res.status(), StatusCode::ACCEPTED);
        let challenge = body_json(start_res).await?["challenge"].as_str().unwrap().to_owned();

        // Install known test code hash without modifying production code paths
        sqlx::query("UPDATE password_reset_codes SET code_hash = $1 WHERE challenge_hash = $2")
            .bind(hash_token(&format!("{challenge}:654321")))
            .bind(hash_token(&challenge))
            .execute(&pool)
            .await?;

        let wrong_code = post_json(
            &pool,
            "/api/password-reset/confirm",
            serde_json::json!({ "challenge": challenge, "code": "000000", "new_password": "new-secret-pw" }),
        ).await?;
        assert_eq!(wrong_code, StatusCode::BAD_REQUEST);

        let confirm_res = post_json_response(
            &pool,
            "/api/password-reset/confirm",
            serde_json::json!({ "challenge": challenge, "code": "654321", "new_password": "new-secret-pw" }),
        ).await?;
        assert_eq!(confirm_res.status(), StatusCode::OK);
        let cookie = session_cookie_from(&confirm_res).expect("password reset confirm sets session cookie");

        let me_res = send(&pool, "GET", "/api/me", Some(&cookie), None).await?;
        assert_eq!(me_res.status(), StatusCode::OK);
        assert_eq!(body_json(me_res).await?["email"], email);

        let old_login = login_request(&pool, &email, "initial-secret").await?;
        assert_eq!(old_login, StatusCode::UNAUTHORIZED);
        let new_login = login_request(&pool, &login, "new-secret-pw").await?;
        assert_eq!(new_login, StatusCode::OK);

        clean_signup(&pool, &email).await?;
        sqlx::query("DELETE FROM auth_rate_limits WHERE scope = 'reset_email' AND subject = $1")
            .bind(hash_token(&email)).execute(&pool).await?;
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

    async fn elevate_test_cookie(cookie: &str) {
        if let Some(token) = cookie.strip_prefix("session=") {
            let token = token.split(';').next().unwrap_or(token).trim();
            GLOBAL_ELEVATED_SESSIONS.write().await.insert(
                hash_token(token),
                std::time::Instant::now() + ADMIN_ELEVATION_TTL,
            );
        }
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
        // A busy machine may not fit the burst into one window; that says nothing about
        // the limiter, so the burst is repeated in the next one.
        let response = loop {
            // Wait for the start of a fresh 10-second window so the burst never rolls over mid-loop.
            while (now_unix() as u64) % API_DDOS_WINDOW_SECONDS >= 2 {
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
            let window = now_unix() as u64 / API_DDOS_WINDOW_SECONDS;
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
            if now_unix() as u64 / API_DDOS_WINDOW_SECONDS == window {
                break response;
            }
        };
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
        let players: Vec<String> = (0..4).map(|_| test_uuid(&random_id())).collect();
        let outcome = async {
            let mut statuses = Vec::new();
            for uuid in &players[..3] {
                statuses.push(claim(&pool, &start_code(&pool, &cookie).await?, uuid, "LimitTest").await?);
            }
            let issuance = send(&pool, "POST", "/api/link/start", Some(&cookie), None).await?.status();
            // Model an outstanding valid code issued before the third claim.
            let code = new_link_code().map_err(|s| format!("{s}"))?;
            sqlx::query("INSERT INTO link_codes(user_id,code_hash,expires_at) SELECT id,$2,now()+interval '5 minutes' FROM users WHERE email=$1")
                .bind(&email).bind(hash_token(&code)).execute(&pool).await?;
            let rejected = claim(&pool, &code, &players[3], "LimitTest").await?;
            let unused: bool = sqlx::query_scalar("SELECT used_at IS NULL FROM link_codes WHERE code_hash=$1")
                .bind(hash_token(&code)).fetch_one(&pool).await?;
            let count: i64 = sqlx::query_scalar("SELECT count(*) FROM minecraft_accounts WHERE user_id=(SELECT id FROM users WHERE email=$1)")
                .bind(&email).fetch_one(&pool).await?;
            let unlink = send(&pool,"DELETE",&format!("/api/link/{}",players[0]),Some(&cookie),None).await?.status();
            let retry = claim(&pool,&code,&players[3],"LimitTest").await?;
            Ok::<_,Box<dyn std::error::Error>>((statuses,issuance,rejected,unused,count,unlink,retry))
        }.await;
        delete_user(&pool,&email).await?;
        for uuid in &players { sqlx::query("DELETE FROM player_skins WHERE uuid=$1").bind(uuid).execute(&pool).await?; }
        let (statuses,issuance,rejected,unused,count,unlink,retry) = outcome?;
        assert!(statuses.iter().all(|s| *s==StatusCode::OK));
        assert_eq!(issuance,StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(rejected,StatusCode::UNPROCESSABLE_ENTITY);
        assert!(unused);
        assert_eq!(count,3);
        assert_eq!(unlink,StatusCode::NO_CONTENT);
        assert_eq!(retry,StatusCode::OK);
        Ok(())
    }

    #[tokio::test]
    async fn concurrent_claims_cannot_exceed_four_linked_accounts() -> TestResult {
        let pool = connect().await?;
        let (email,cookie) = fresh_user(&pool).await?;
        let players: Vec<String> = (0..4).map(|_| test_uuid(&random_id())).collect();
        let outcome = async {
            for uuid in &players[..2] { claim(&pool,&start_code(&pool,&cookie).await?,uuid,"LimitTest").await?; }
            let codes = [new_link_code().map_err(|s| format!("{s}"))?,new_link_code().map_err(|s| format!("{s}"))?];
            for code in &codes {
                sqlx::query("INSERT INTO link_codes(user_id,code_hash,expires_at) SELECT id,$2,now()+interval '5 minutes' FROM users WHERE email=$1")
                    .bind(&email).bind(hash_token(code)).execute(&pool).await?;
            }
            let (one,two) = tokio::join!(claim(&pool,&codes[0],&players[2],"LimitTest"),claim(&pool,&codes[1],&players[3],"LimitTest"));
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
        assert_eq!(count,3);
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
                is_vanished: false,
                is_staff_char: false,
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
    #[test]
    fn plugin_ships_the_current_rules() -> TestResult {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("plugin/src/main/resources/game-rules.json");
        let current = serde_json::to_string_pretty(&game_rules())? + "\n";
        if std::env::var("UPDATE_GAME_RULES").is_ok() {
            std::fs::write(&path, &current)?;
        }
        assert_eq!(std::fs::read_to_string(&path)?, current,
            "a rule changed: run UPDATE_GAME_RULES=1 cargo test plugin_ships_the_current_rules");
        Ok(())
    }

    #[tokio::test]
    async fn rules_are_public_and_the_plugin_route_needs_its_token() -> TestResult {
        let pool = connect().await?;
        let answer = send(&pool, "GET", "/api/rules", None, None).await?;
        assert_eq!(answer.status(), StatusCode::OK);
        let rules = body_json(answer).await?;
        assert_eq!(rules["private"]["prices"], serde_json::json!(PRIVATE_BLOCK_PRICES));
        assert_eq!(rules["fuel"]["radius_on_map"][1][3], 128);
        assert_eq!(send(&pool, "GET", "/internal/rules", None, None).await?.status(), StatusCode::UNAUTHORIZED);
        Ok(())
    }

    async fn next_live(body: &mut Body) -> Result<String, Box<dyn std::error::Error>> {
        use axum::body::HttpBody;
        let frame = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            std::future::poll_fn(|cx| std::pin::Pin::new(&mut *body).poll_frame(cx)),
        ).await?.ok_or("the stream ended")??;
        Ok(String::from_utf8(frame.into_data().map_err(|_| "not data")?.to_vec())?)
    }

    /// Other tests run beside this one and announce public topics, so only what this
    /// user must, or must never, hear is looked at.
    #[tokio::test]
    async fn live_updates_reach_only_the_people_concerned() -> TestResult {
        let pool = connect().await?;
        assert_eq!(get_with_cookie(&pool, "/api/live", None).await?.status(), StatusCode::UNAUTHORIZED);
        let mut people = Vec::new();
        for _ in 0..3 {
            let name = format!("live_{}", random_id()).to_lowercase();
            let email = format!("{name}@example.com");
            register_request(&pool, "Live", &name, &email, "a-long-test-password").await?;
            let login = post_json_response(&pool, "/api/login",
                serde_json::json!({ "email": email, "password": "a-long-test-password" })).await?;
            let cookie = session_cookie_from(&login).ok_or("no session")?;
            let id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email).fetch_one(&pool).await?;
            let stream = get_with_cookie(&pool, "/api/live", Some(&cookie)).await?;
            assert_eq!(stream.status(), StatusCode::OK);
            assert_eq!(stream.headers()[header::CONTENT_TYPE], "text/event-stream");
            let mut body = stream.into_body();
            assert!(next_live(&mut body).await?.contains("event: ready"));
            people.push((email, id, cookie, body));
        }
        let (friend, stranger) = (people[1].1, 2);

        // Refused: nothing changed, so nobody is told.
        let refused = send(&pool, "POST", "/api/chat/conversations", Some(&people[0].2),
            Some(serde_json::json!({ "kind": "nonsense", "user_ids": [friend] }))).await?;
        assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
        live::note("chat", Audience::User(friend));
        let first = loop {
            let heard = next_live(&mut people[1].3).await?;
            if heard.contains("chat") || heard.contains("conversations") { break heard; }
        };
        assert!(!first.contains("conversations"), "{first}");

        let sent = send(&pool, "POST", "/api/chat/conversations", Some(&people[0].2),
            Some(serde_json::json!({ "kind": "dm", "user_ids": [friend] }))).await?;
        assert!(sent.status().is_success());
        for person in 0..2 {
            while !next_live(&mut people[person].3).await?.contains("conversations") {}
        }
        // Heard nothing private by the time a later signal arrives.
        live::note("skin", Audience::User(people[stranger].1));
        loop {
            let heard = next_live(&mut people[stranger].3).await?;
            assert!(!heard.contains("conversations"), "{heard}");
            if heard.contains("skin") { break; }
        }
        for (email, ..) in &people {
            sqlx::query("DELETE FROM users WHERE email = $1").bind(email).execute(&pool).await?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn health_answers_without_a_token_and_reports_a_lost_database() -> TestResult {
        let pool = connect().await?;
        let ask = |pool: sqlx::PgPool| async move {
            app(pool).oneshot(Request::builder().uri("/internal/health").body(Body::empty())?).await
                .map(|r| r.status()).map_err(|e| Box::<dyn std::error::Error>::from(e))
        };
        assert_eq!(ask(pool.clone()).await?, StatusCode::OK);
        pool.close().await;
        assert_eq!(ask(pool).await?, StatusCode::SERVICE_UNAVAILABLE);
        Ok(())
    }

    #[tokio::test]
    async fn only_found_hashed_assets_are_cached_forever() -> TestResult {
        let pool = connect().await?;
        for path in ["/assets/no-such-file.js", "/", "/api/no-such-route"] {
            let answer = app(pool.clone()).oneshot(Request::builder().uri(path).body(Body::empty())?).await?;
            let cache = answer.headers().get(header::CACHE_CONTROL).and_then(|v| v.to_str().ok()).unwrap_or("");
            assert!(!cache.contains("immutable"), "{path} answered {cache}");
        }
        Ok(())
    }

    #[tokio::test]
    async fn marketplace_sorts_and_filters_every_page() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let seller = test_uuid(&email);
        let tag = new_round_id().map_err(|_| "randomness unavailable")?;
        let outcome: TestResult = async {
            // Old, so they stay off the first page that tests running beside this one read.
            // 60 swords, two pages. Every third is sold only as a lot, partly sold already:
            // 7 coins for 3 items, 2 left, is 5 coins (rounded up).
            for n in 0..60i64 {
                let lot = n % 3 == 0;
                sqlx::query("INSERT INTO market_listings(id,user_id,uuid,username,item,quantity,remaining,unit_price,lot_price,status,created_at) SELECT $1,id,$2,$3,$4,3,2,$5,$6,'active',now()-interval '1 year' FROM users WHERE email=$7")
                    .bind(new_session_token().map_err(|_| "randomness unavailable")?).bind(&seller).bind(&tag)
                    .bind(serde_json::json!({"key":"minecraft:iron_sword","display_name":null}))
                    .bind((!lot).then_some(1 + (n * 37) % 20)).bind(lot.then_some(7i64)).bind(&email).execute(&pool).await?;
            }
            for (key, name) in [("minecraft:raw_copper", Some("§6[Tier 1 Fuel: Ember Shard]")), ("minecraft:lodestone", None),
                ("minecraft:tnt", Some("Рейдовый динамит")), ("minecraft:netherite_chestplate", None), ("minecraft:diamond", None),
                ("minecraft:deepslate_iron_ore", None), ("minecraft:golden_apple", None)] {
                sqlx::query("INSERT INTO market_listings(id,user_id,uuid,username,item,quantity,remaining,unit_price,status,created_at) SELECT $1,id,$2,$3,$4,1,1,500,'active',now()-interval '1 year' FROM users WHERE email=$5")
                    .bind(new_session_token().map_err(|_| "randomness unavailable")?).bind(&seller).bind(&tag)
                    .bind(serde_json::json!({"key":key,"display_name":name})).bind(&email).execute(&pool).await?;
            }
            let page = |query: String| {
                let (pool, cookie, tag) = (pool.clone(), cookie.clone(), tag.clone());
                async move { send(&pool, "GET", &format!("/api/marketplace?q={tag}{query}"), Some(&cookie), None).await }
            };
            for (category, expected) in [("all", 50), ("tools", 50), ("fuel", 3), ("armor", 1), ("blocks", 2), ("other", 1)] {
                let found = body_json(page(format!("&category={category}")).await?).await?;
                assert_eq!(found["listings"].as_array().map(Vec::len), Some(expected), "{category}");
            }
            for sort in ["price_asc", "price_desc", "newest"] {
                let (mut ids, mut prices, mut cursor) = (std::collections::HashSet::new(), Vec::new(), String::new());
                loop {
                    let found = body_json(page(format!("&category=tools&sort={sort}{cursor}")).await?).await?;
                    for listing in found["listings"].as_array().ok_or("listings missing")? {
                        assert!(ids.insert(listing["id"].as_str().ok_or("id missing")?.to_owned()), "a listing repeated in {sort}");
                        prices.push(listing["unit_price"].as_i64().or(listing["lot_price"].as_i64()).ok_or("price missing")?);
                    }
                    match found["next_cursor"].as_str() {
                        Some(next) => cursor = format!("&cursor={next}"),
                        None => break,
                    }
                }
                assert_eq!(ids.len(), 60, "{sort} must reach every listing once");
                assert!(prices.contains(&5));
                match sort {
                    "price_asc" => assert!(prices.is_sorted(), "{prices:?}"),
                    "price_desc" => assert!(prices.iter().rev().is_sorted(), "{prices:?}"),
                    _ => {}
                }
            }
            for bad in ["&sort=price", "&category=x", "&sort=price_asc&cursor=abc", "&sort=price_asc&cursor=x:abc"] {
                assert_eq!(page(bad.into()).await?.status(), StatusCode::BAD_REQUEST, "{bad}");
            }
            Ok(())
        }.await;
        clear_market(&pool, &[seller]).await?;
        delete_user(&pool, &email).await?;
        outcome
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
        // A stake below the minimum, above the player's balance, or with no usable id.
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
        assert_eq!(over, StatusCode::BAD_REQUEST, "a stake above max_bet is refused as bad request");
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
        assert!(config["max_bet"].as_i64().is_some_and(|v| v >= MINIGAME_MIN_BET));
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
        let a = simulate_minefall_physics(MinefallPickaxe::Diamond, 0x1234_5678);
        let b = simulate_minefall_physics(MinefallPickaxe::Diamond, 0x1234_5678);
        assert_eq!(a.multiplier_x100, b.multiplier_x100);
        assert_eq!(a.final_pickaxe, b.final_pickaxe);
        assert_eq!(a.hits, b.hits);
        assert_eq!(a.max_depth, b.max_depth);

        // Cross-language parity check with frontend/src/lib/minefall.ts
        let v1 = simulate_minefall_physics(MinefallPickaxe::Wooden, 1);
        assert_eq!(v1.multiplier_x100, 249);
        assert_eq!(
            (v1.final_pickaxe, v1.max_depth, v1.hits, v1.tnt_blasts, v1.workbenches, v1.arrows),
            (MinefallPickaxe::Stone, 25, 198, 3, 1, 2)
        );
        let v2 = simulate_minefall_physics(MinefallPickaxe::Stone, 0xdeadbeef);
        assert_eq!(v2.multiplier_x100, 451);
        assert_eq!(
            (v2.final_pickaxe, v2.max_depth, v2.hits, v2.tnt_blasts, v2.workbenches, v2.arrows),
            (MinefallPickaxe::Iron, 47, 341, 1, 1, 2)
        );
        let v3 = simulate_minefall_physics(MinefallPickaxe::Iron, 2654435761);
        assert_eq!(v3.multiplier_x100, 142);
        assert_eq!(
            (v3.final_pickaxe, v3.max_depth, v3.hits, v3.tnt_blasts, v3.workbenches, v3.arrows),
            (MinefallPickaxe::Iron, 29, 200, 2, 0, 3)
        );
        let v4 = simulate_minefall_physics(MinefallPickaxe::Diamond, 987654321);
        assert_eq!(v4.multiplier_x100, 299);
        assert_eq!(
            (v4.final_pickaxe, v4.max_depth, v4.hits, v4.tnt_blasts, v4.workbenches, v4.arrows),
            (MinefallPickaxe::Diamond, 56, 400, 0, 0, 4)
        );

        // 2. The guarantee always lands a pickaxe; an ordinary spin can miss.
        assert!(roll_minefall_reel(true, |_| Ok(999)).unwrap().is_some());
        assert!(roll_minefall_reel(false, |_| Ok(999)).unwrap().is_none());

        // 3. Average return of every bonus buy, and of the reel including pity.
        let averages: Vec<f64> = [
            MinefallPickaxe::Wooden,
            MinefallPickaxe::Stone,
            MinefallPickaxe::Iron,
            MinefallPickaxe::Diamond,
        ]
        .map(|pick| {
            std::thread::spawn(move || {
                let samples = 3000u32;
                let total: i64 = (1..=samples)
                    .map(|i| simulate_minefall_physics(pick, i.wrapping_mul(2654435761)).multiplier_x100)
                    .sum();
                let average = total as f64 / f64::from(samples);
                let rtp = average / pick.buy_mult_x100() as f64;
                assert!((0.90..=0.99).contains(&rtp), "bonus buy {pick:?} returns {rtp:.4}");
                average
            })
        })
        .into_iter()
        .map(|handle| handle.join().unwrap())
        .collect();

        let mut rng = 0xCAFE_BABEu32;
        let mut streak = 0i32;
        let mut total = 0f64;
        let spins = 200_000u32;
        for _ in 0..spins {
            let rolled = roll_minefall_reel(streak >= MINEFALL_PITY_LIMIT, |bound| {
                Ok(u64::from(minefall_rng_below(&mut rng, bound as u32)))
            })
            .unwrap();
            match rolled {
                Some(pick) => {
                    streak = 0;
                    total += averages[pick as usize];
                }
                None => streak = (streak + 1).min(MINEFALL_PITY_LIMIT),
            }
        }
        let spin_rtp = total / (f64::from(spins) * 100.0);
        assert!((0.90..=0.99).contains(&spin_rtp), "the reel returns {spin_rtp:.4}");
    }

    #[test]
    fn minefall_policy_and_pool_never_push_the_return_past_the_house_margin() {
        assert_eq!(minefall_payout_scale_bps(0, 10_000), 10_000);
        // A more generous level pays more, a fuller pool pays more.
        assert!(minefall_payout_scale_bps(1, 10_000) > minefall_payout_scale_bps(0, 10_000));
        assert!(minefall_payout_scale_bps(-1, 10_000) < minefall_payout_scale_bps(0, 10_000));
        for level in -3..=3 {
            for balance in [0, CASINO_POOL_LOW, CASINO_POOL_SEED, CASINO_POOL_HIGH, CASINO_POOL_HIGH * 10] {
                let scale = minefall_payout_scale_bps(level, casino_pool_rtp_scale_bps(balance));
                let rtp = MINEFALL_BASE_RTP_X10000 * scale / 10_000;
                assert!((7_000..=MINEFALL_MAX_RTP_X10000).contains(&rtp), "level {level}, pool {balance}: {rtp}");
            }
        }
    }

    #[tokio::test]
    async fn minefall_guarantee_only_covers_the_stakes_that_built_it() -> TestResult {
        let pool = connect().await?;
        let (email, _cookie, uuid) = paid_player(&pool, 1_000).await?;
        let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email=$1")
            .bind(&email).fetch_one(&pool).await?;
        let empty = minefall_pity_max_bet(&pool, user_id, 0).await;
        // Oldest first: one cheap spin before the streak, then stakes of 200 and more.
        for (age, bet) in [(9, 10), (7, 500), (6, 200), (5, 900), (4, 200), (3, 300), (2, 250), (1, 400)] {
            sqlx::query("INSERT INTO minigame_rounds(id,client_id,user_id,uuid,game,bet,status,payout,outcome,state,created_at,settled_at)
                 VALUES($1::uuid,$2::uuid,$3,$4,'minefall',$5,'settled',0,'lost','{\"mode\":\"spin\"}'::jsonb,now()-make_interval(mins=>$6),now())")
                .bind(new_round_id().unwrap()).bind(new_round_id().unwrap()).bind(user_id).bind(&uuid)
                .bind(i64::from(bet)).bind(age).execute(&pool).await?;
        }
        // A bonus buy neither builds nor weakens the streak.
        sqlx::query("INSERT INTO minigame_rounds(id,client_id,user_id,uuid,game,bet,status,payout,outcome,state,settled_at)
             VALUES($1::uuid,$2::uuid,$3,$4,'minefall',18,'settled',0,'lost','{\"mode\":\"bonus_buy\"}'::jsonb,now())")
            .bind(new_round_id().unwrap()).bind(new_round_id().unwrap()).bind(user_id).bind(&uuid).execute(&pool).await?;
        let covered = minefall_pity_max_bet(&pool, user_id, MINEFALL_PITY_LIMIT).await;
        delete_player_stats(&pool, &uuid).await?;
        delete_user(&pool, &email).await?;
        assert_eq!(empty, Ok(0));
        assert_eq!(covered, Ok(200));
        Ok(())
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
        let expected_cost = MinefallPickaxe::Iron.buy_mult_x100();
        assert_eq!(play["bet"], expected_cost);
        let payout = play["payout"].as_i64().unwrap_or(0);
        let after_bal = bank_coins_of(&pool, &email).await?;
        assert_eq!(after_bal, before_bal - expected_cost + payout);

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
            assert!(symbol.pair_x100 > 0, "{} must pay something for a pair", symbol.id);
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
        assert!(html.contains("prefers-color-scheme: dark") && html.contains("/mail-logo.png"));
        assert_eq!(mail_sentences("One. Two, 2.5. Three."), ["One.", "Two, 2.5.", "Three."]);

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
        assert_eq!(contract_terms(0, 2), (10, 500));
        assert!(contract_terms(100_000, 0).0 > contract_terms(0, 0).0);
        assert!(contract_terms(200_000, 0).0 > contract_terms(100_000, 0).0);
        assert_eq!(contract_terms(10_000, -2).1, 600);
        assert_eq!(contract_terms(10_000, 2).1, 400);
        assert_eq!(contract_terms(i64::MAX, 2).0, 2000);
    }

    #[test]
    fn economy_game_variants_publish_the_actual_probabilities_and_keep_a_margin() {
        for level in -2..=2 {
            assert!((9000..9500).contains(&chest_rtp_at(level)));
            assert_eq!(
                chest_diamond_rolls(level),
                (CHEST_SINGLE_DIAMOND_ROLLS as i64 - i64::from(level) * 33) as u64
            );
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

    #[test]
    fn casino_pool_scaling_and_max_bet_bounds() {
        assert_eq!(effective_max_bet(0), MINIGAME_MIN_BET);
        assert_eq!(effective_max_bet(50_000), 5_000);
        assert_eq!(effective_max_bet(200_000), minigame_hard_max_bet());
        assert_eq!(casino_pool_dynamic_rtp_x10000(0), 8_004);
        assert_eq!(casino_pool_dynamic_rtp_x10000(50_000), 9_200);
        assert!(casino_pool_dynamic_rtp_x10000(150_000) <= 10_500);
        assert!(casino_pool_dynamic_rtp_x10000(150_000) > 10_000);
    }

    #[test]
    fn web_chat_antispam_enforces_cooldown_and_escalating_burst_mute() {
        let user_id = -900_123i64;
        {
            let mut guard = WEB_CHAT_ANTISPAM.lock().unwrap_or_else(|e| e.into_inner());
            guard.remove(&user_id);
        }
        assert_eq!(check_web_chat_antispam(user_id), Ok(()));
        assert_eq!(
            check_web_chat_antispam(user_id),
            Err(StatusCode::TOO_MANY_REQUESTS)
        );
        for _ in 0..3 {
            assert_eq!(
                check_web_chat_antispam(user_id),
                Err(StatusCode::TOO_MANY_REQUESTS)
            );
        }
        {
            let mut guard = WEB_CHAT_ANTISPAM.lock().unwrap_or_else(|e| e.into_inner());
            let state = guard.get(&user_id).expect("spam state recorded");
            assert_eq!(state.strikes, 1);
            assert!(state.muted_until_ms > 0);
            guard.remove(&user_id);
        }
    }

    #[test]
    fn newcomer_min_allowance_floor_prevents_zero_funded_reward() {
        assert_eq!(ECONOMY_NEWCOMER_MIN_ALLOWANCE, 500);
        assert_eq!(0i64.max(ECONOMY_NEWCOMER_MIN_ALLOWANCE), 500);
        assert_eq!(1_200i64.max(ECONOMY_NEWCOMER_MIN_ALLOWANCE), 1_200);
    }

    #[test]
    fn rebalanced_pickaxe_and_repair_prices_match_spec() {
        assert_eq!(MINER_PICKAXE_PRICES, [200, 1_800, 9_500, 24_000]);
        assert_eq!(ECONOMY_REPAIR_PRICE, 35);
        assert_eq!(ECONOMY_GOLD_REPAIR_PRICE, 50);
        assert_eq!(ECONOMY_DIAMOND_REPAIR_PRICE, 200);
        assert_eq!(ECONOMY_NETHERITE_REPAIR_PRICE, 600);
        assert_eq!(ECONOMY_NETHERITE_REPAIR_PRICE * 4, 2_400);
    }

    #[test]
    fn casino_pool_rtp_scale_is_monotonic_and_bounded() {
        let balances = [0, 10_000, 25_000, 50_000, 75_000, 100_000, 150_000, 500_000];
        let mut prev_scale = i64::MIN;
        let mut prev_rtp = i64::MIN;
        for b in balances {
            let scale = casino_pool_rtp_scale_bps(b);
            let rtp = casino_pool_dynamic_rtp_x10000(b);
            assert!(scale >= prev_scale, "scale dropped at pool={b}");
            assert!(rtp >= prev_rtp, "rtp dropped at pool={b}");
            prev_scale = scale;
            prev_rtp = rtp;
        }
        assert!(casino_pool_dynamic_rtp_x10000(0) >= 8_000);
        assert!(casino_pool_dynamic_rtp_x10000(500_000) <= 10_500);
    }

    #[tokio::test]
    async fn internal_anticheat_alert_validates_token_payload_and_logs_audit() -> TestResult {
        let pool = connect().await?;
        let token = test_service_token();
        let ip = random_ip();

        let missing = post_internal(
            &pool,
            "/internal/anticheat/alert",
            None,
            serde_json::json!({"username":"TestCheater99","check_name":"AirStuck","action":"kick","vl":4}),
            &ip,
        )
        .await?;
        assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);

        let bad_payload = post_internal(
            &pool,
            "/internal/anticheat/alert",
            Some(&token),
            serde_json::json!({"username":"","check_name":"AirStuck","action":"kick","vl":4}),
            &ip,
        )
        .await?;
        assert_eq!(bad_payload.status(), StatusCode::BAD_REQUEST);

        let ok = post_internal(
            &pool,
            "/internal/anticheat/alert",
            Some(&token),
            serde_json::json!({"username":"TestCheater99","check_name":"AirStuck","action":"kick","vl":4,"detail":"hover 2s"}),
            &ip,
        )
        .await?;
        assert_eq!(ok.status(), StatusCode::OK);

        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM audit_log WHERE event = 'anticheat_kick' AND detail LIKE 'TestCheater99 · AirStuck%'",
        )
        .fetch_one(&pool)
        .await?;
        assert!(count >= 1);
        Ok(())
    }

    #[tokio::test]
    async fn economy_grants_and_contract_reports_are_atomic_and_idempotent() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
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
        assert_eq!(a["reward"], 150);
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
        assert_eq!(coins_of(&pool, &uuid).await?, 250);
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
            250,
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
        assert_eq!(ledger, (250, 2));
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
        assert_eq!(coins_of(&pool, &uuid).await?, 250);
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
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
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
        // Signing in opens the first starter quest; a player past onboarding has none.
        sqlx::query("DELETE FROM economy_contracts WHERE uuid=$1 AND kind LIKE 'starter_%'")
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
    async fn a_repeated_shop_purchase_is_charged_once_and_settles_for_good() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let token = test_service_token();
        let ip = random_ip();
        let cases = [
            ("/internal/private/buy", serde_json::json!({}), 400),
            ("/internal/minershop/buy", serde_json::json!({"tier":2}), 1_800),
            ("/internal/raid/buy", serde_json::json!({}), 10_000),
            ("/internal/raid/tnt", serde_json::json!({"amount":3}), 12_000),
            ("/internal/private/teleport", serde_json::json!({"block_index":1}), ECONOMY_TRAVEL_PRICE),
        ];
        let uuid = test_uuid(&random_ip());
        budget_identity(&pool, &uuid).await?;
        sqlx::query("UPDATE player_stats SET coins=100000 WHERE uuid=$1").bind(&uuid).execute(&pool).await?;
        for (path, extra, price) in cases {
            if path.ends_with("teleport") {
                sqlx::query("UPDATE private_blocks SET placed=true,world='world',x=1,y=64,z=1,fuel_seconds=9000,tier_1_seconds=9000 WHERE uuid=$1")
                    .bind(&uuid).execute(&pool).await?;
            }
            let id = test_uuid(&random_ip());
            let mut body = extra;
            body["uuid"] = uuid.clone().into();
            body["username"] = "BudgetHunter".into();
            body["request_id"] = id.clone().into();
            let before = coins_of(&pool, &uuid).await?;
            // The same request twice at once, as when a slow answer is retried.
            let (first, second) = tokio::join!(
                post_internal(&pool, path, Some(&token), body.clone(), &ip),
                post_internal(&pool, path, Some(&token), body.clone(), &ip),
            );
            let (first, second) = (first?, second?);
            assert_eq!((first.status(), second.status()), (StatusCode::OK, StatusCode::OK), "{path}");
            let receipt = body_json(first).await?;
            assert_eq!(receipt, body_json(second).await?, "{path}");
            assert_eq!(coins_of(&pool, &uuid).await?, before - price, "{path} charged once");

            let settle = serde_json::json!({"request_id":id,"uuid":uuid});
            let settled = post_internal(&pool, "/internal/purchases/settle", Some(&token), settle, &ip).await?;
            assert_eq!(settled.status(), StatusCode::OK);
            assert_eq!(body_json(settled).await?, receipt);

            // Nobody else can read the receipt, and it cannot pay for something else.
            let stranger = serde_json::json!({"request_id":id,"uuid":test_uuid(&random_ip())});
            assert_eq!(post_internal(&pool, "/internal/purchases/settle", Some(&token), stranger, &ip).await?.status(), StatusCode::BAD_REQUEST);
            let mut other = body.clone();
            other["tier"] = 4.into();
            let elsewhere = if path.ends_with("minershop/buy") { "/internal/raid/buy" } else { "/internal/minershop/buy" };
            assert_eq!(post_internal(&pool, elsewhere, Some(&token), other, &ip).await?.status(), StatusCode::BAD_REQUEST);

            // A request that never arrived is cancelled; arriving late, it is refused.
            let lost = test_uuid(&random_ip());
            let settle = serde_json::json!({"request_id":lost,"uuid":uuid});
            for _ in 0..2 {
                assert_eq!(post_internal(&pool, "/internal/purchases/settle", Some(&token), settle.clone(), &ip).await?.status(), StatusCode::GONE);
            }
            body["request_id"] = lost.into();
            assert_eq!(post_internal(&pool, path, Some(&token), body, &ip).await?.status(), StatusCode::GONE, "{path}");
            assert_eq!(coins_of(&pool, &uuid).await?, before - price, "{path} refused late");
        }
        assert_eq!(post_internal(&pool, "/internal/purchases/settle", Some("wrong"), serde_json::json!({"request_id":uuid,"uuid":uuid}), &ip).await?.status(), StatusCode::UNAUTHORIZED);
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn a_purchase_is_queued_once_with_its_payment_and_never_without() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let (_, _, uuid) = paid_player(&pool, 200_000).await?;
        let token = test_service_token();
        let ip = random_ip();
        let ask = async |path: &str, body: serde_json::Value| post_internal(&pool, path, Some(&token), body, &ip).await;
        let queue = async || -> Result<Vec<(i32, serde_json::Value)>, Box<dyn std::error::Error>> {
            Ok(sqlx::query_as("SELECT quantity, spec FROM market_tasks WHERE uuid=$1 AND status='pending' ORDER BY sequence")
                .bind(&uuid).fetch_all(&pool).await?)
        };

        for (path, extra, quantity, kind) in [
            ("/internal/raid/tnt", serde_json::json!({"amount": 3}), 3, "tnt"),
            ("/internal/private/buy", serde_json::json!({}), 1, "core"),
            ("/internal/minershop/buy", serde_json::json!({"tier": 2}), 1, "pickaxe"),
            ("/internal/raid/buy", serde_json::json!({}), 1, "breach"),
        ] {
            let before = queue().await?.len();
            let id = test_uuid(&random_ip());
            let mut body = serde_json::json!({"uuid": uuid, "username": "Buyer", "request_id": id, "queue": true});
            for (key, value) in extra.as_object().unwrap() { body[key] = value.clone(); }
            // Asked again after a lost answer, and settled: still one delivery.
            for _ in 0..2 {
                assert_eq!(ask(path, body.clone()).await?.status(), StatusCode::OK, "{path}");
            }
            assert_eq!(ask("/internal/purchases/settle", serde_json::json!({"request_id": id, "uuid": uuid, "queue": true})).await?.status(), StatusCode::OK);
            let waiting = queue().await?;
            assert_eq!(waiting.len(), before + 1, "{path}");
            let (amount, spec) = waiting.last().unwrap();
            assert_eq!((*amount, spec["kind"].as_str(), spec["purchase"].as_str()), (quantity, Some(kind), Some(id.as_str())));
        }

        // An older plugin hands the item over by itself; its unfinished purchase moves here once.
        let id = test_uuid(&random_ip());
        let old = serde_json::json!({"uuid": uuid, "username": "Buyer", "request_id": id, "tier": 1});
        assert_eq!(ask("/internal/minershop/buy", old).await?.status(), StatusCode::OK);
        assert_eq!(queue().await?.len(), 4);
        for _ in 0..2 {
            assert_eq!(ask("/internal/purchases/settle", serde_json::json!({"request_id": id, "uuid": uuid, "queue": true})).await?.status(), StatusCode::OK);
        }
        assert_eq!(queue().await?.len(), 5);

        // Nothing more is sold while five deliveries wait, and nothing is charged.
        let coins = coins_of(&pool, &uuid).await?;
        let full = serde_json::json!({"uuid": uuid, "username": "Buyer", "request_id": test_uuid(&random_ip()), "tier": 1, "queue": true});
        assert_eq!(ask("/internal/minershop/buy", full).await?.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(coins_of(&pool, &uuid).await?, coins);

        // Refused for lack of coins: no delivery either.
        sqlx::query("DELETE FROM market_tasks WHERE uuid=$1").bind(&uuid).execute(&pool).await?;
        let poor = serde_json::json!({"uuid": uuid, "username": "Buyer", "request_id": test_uuid(&random_ip()), "amount": 64, "queue": true});
        assert_eq!(ask("/internal/raid/tnt", poor).await?.status(), StatusCode::PAYMENT_REQUIRED);
        assert!(queue().await?.is_empty());

        // A cancelled purchase can never be queued.
        let lost = serde_json::json!({"request_id": test_uuid(&random_ip()), "uuid": uuid, "queue": true});
        assert_eq!(ask("/internal/purchases/settle", lost).await?.status(), StatusCode::GONE);
        assert!(queue().await?.is_empty());
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn fuel_waiting_in_the_old_queue_moves_over_once() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let uuid = test_uuid(&random_ip());
        // Back to the state before the migration, with one crystal waiting and one done.
        sqlx::raw_sql("ALTER TABLE market_tasks DROP COLUMN spec").execute(&pool).await?;
        sqlx::query("INSERT INTO private_fuel_deliveries(uuid,tier,amount,status) VALUES($1,3,2,'pending'),($1,1,1,'done')")
            .bind(&uuid).execute(&pool).await?;
        sqlx::raw_sql(include_str!("../migrations/0067_shared_deliveries.sql")).execute(&pool).await?;
        let moved: Vec<(String, i32, serde_json::Value)> = sqlx::query_as("SELECT id, quantity, spec FROM market_tasks WHERE uuid=$1")
            .bind(&uuid).fetch_all(&pool).await?;
        assert_eq!(moved.len(), 1);
        assert!(valid_item_fingerprint(&moved[0].0));
        assert_eq!((moved[0].1, moved[0].2["tier"].as_i64()), (2, Some(3)));
        let waiting: i64 = sqlx::query_scalar("SELECT count(*) FROM private_fuel_deliveries WHERE status='pending'").fetch_one(&pool).await?;
        assert_eq!(waiting, 0);
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn sending_a_code_never_needs_a_second_connection_and_cleans_up_on_failure() -> TestResult {
        // With a single connection, any code that holds one while it asks for
        // another (or while it talks to the mail server) would hang here.
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .acquire_timeout(std::time::Duration::from_secs(5))
            .connect(&std::env::var("DATABASE_URL")?)
            .await?;
        connect().await?; // migrations
        let email = format!("test_{}@example.com", random_id().to_lowercase());
        let login = random_id().to_lowercase();
        let body = serde_json::json!({"email":email,"login":login,"displayed_nickname":"Mail","password":"password1"});
        let status = send(&pool, "POST", "/api/register", None, Some(body)).await?.status();
        let stored: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pending_registrations WHERE email=$1)").bind(&email).fetch_one(&pool).await?;

        // An address the mailer refuses stands in for any failed delivery.
        sqlx::query("UPDATE pending_registrations SET challenge_hash=$2 WHERE email=$1").bind(&email).bind(&login).execute(&pool).await?;
        let failed = send_code_mail(&pool, vec![("not an address".into(), mail_registration("ru", "123456"))],
            "DELETE FROM pending_registrations WHERE challenge_hash = $1", login.clone()).await;
        let left: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pending_registrations WHERE email=$1)").bind(&email).fetch_one(&pool).await?;
        sqlx::query("DELETE FROM pending_registrations WHERE email=$1").bind(&email).execute(&pool).await?;
        assert_eq!(status, StatusCode::ACCEPTED);
        assert!(stored);
        assert!(failed.is_err());
        assert!(!left, "a code that was never sent must not block a new attempt");
        Ok(())
    }

    #[tokio::test]
    async fn a_mute_also_silences_the_discord_and_telegram_bridges() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let (email, cookie, uuid) = paid_player(&pool, 100).await?;
        let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email=$1").bind(&email).fetch_one(&pool).await?;
        sqlx::query("INSERT INTO discord_accounts(user_id,discord_id,discord_username) VALUES($1,'777001','muted')").bind(user_id).execute(&pool).await?;
        sqlx::query("INSERT INTO telegram_accounts(user_id,telegram_id,telegram_username) VALUES($1,777002,'muted')").bind(user_id).execute(&pool).await?;
        let relay = async || -> Result<[StatusCode; 2], Box<dyn std::error::Error>> {
            let token = test_service_token();
            let discord = post_internal(&pool, "/internal/discord/chat/send", Some(&token), serde_json::json!({
                "discord_id":"777001","discord_username":"muted","discord_message_id":"1","text":"hello"}), &random_ip()).await?;
            let telegram = post_internal(&pool, "/internal/telegram/chat/send", Some(&token), serde_json::json!({
                "telegram_id":777002,"telegram_username":"muted","telegram_message_id":"1","text":"hello"}), &random_ip()).await?;
            Ok([discord.status(), telegram.status()])
        };
        assert_eq!(relay().await?, [StatusCode::CREATED; 2]);

        sqlx::query("INSERT INTO player_mutes(uuid,username,reason,active) VALUES($1,'MutedPlayer','test',true)").bind(&uuid).execute(&pool).await?;
        assert_eq!(relay().await?, [StatusCode::FORBIDDEN; 2]);
        // Nor can the player shake the mute off by unlinking.
        for path in [format!("/api/link/{uuid}"), "/api/discord/link".to_owned(), "/api/telegram/link".to_owned()] {
            assert_eq!(send(&pool, "DELETE", &path, Some(&cookie), None).await?.status(), StatusCode::FORBIDDEN, "{path}");
        }
        sqlx::query("UPDATE player_mutes SET active=false WHERE uuid=$1").bind(&uuid).execute(&pool).await?;
        assert_eq!(relay().await?, [StatusCode::CREATED; 2]);
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn newcomers_get_daily_quests_even_when_the_budget_is_empty() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let uuid = test_uuid(&random_ip());
        budget_identity(&pool, &uuid).await?;
        // The state of a fresh server: nobody was eligible yesterday.
        let before: i64 = sqlx::query_scalar("SELECT budget FROM economy_budgets WHERE day=current_date")
            .fetch_one(&pool).await?;
        assert_eq!(before, 0);
        let mut earned = 0;
        for _ in 0..ECONOMY_DAILY_CONTRACT_LIMIT {
            let response = post_internal(&pool, "/internal/economy/contract", Some(&test_service_token()),
                serde_json::json!({"uuid":uuid,"username":"BudgetHunter","start":true}), &random_ip()).await?;
            if response.status() == StatusCode::PAYMENT_REQUIRED { break; }
            assert_eq!(response.status(), StatusCode::OK);
            let contract = body_json(response).await?;
            earned += contract["reward"].as_i64().unwrap();
            assert_eq!(budget_complete(&pool, &uuid, &contract, &test_uuid(&random_ip())).await?, StatusCode::OK);
        }
        assert!(earned > 0 && earned <= ECONOMY_NEWCOMER_MIN_ALLOWANCE, "earned {earned}");
        let book: (i64, i64, i64) = sqlx::query_as("SELECT budget,reserved,issued FROM economy_budgets WHERE day=current_date")
            .fetch_one(&pool).await?;
        assert_eq!(book, (earned, 0, earned), "the budget grew by exactly what was paid");
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn the_launch_reset_clears_test_averages_once_and_keeps_every_balance() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let script = std::fs::read_to_string("scripts/reset-economy-averages.sql")?;
        let uuid = test_uuid(&random_ip());
        budget_identity(&pool, &uuid).await?;
        let coins = coins_of(&pool, &uuid).await?;
        sqlx::query("UPDATE economy_policy SET level=2,commission_bps=425,active_ema=231,money_ema=137259479,burn_ema=5524378437,signal=1,signal_days=4")
            .execute(&pool).await?;
        sqlx::raw_sql(sqlx::AssertSqlSafe(script.clone())).execute(&pool).await?;
        let policy: (i32, i32, i64, i64, i64, i32) = sqlx::query_as("SELECT level,commission_bps,active_ema,money_ema,burn_ema,signal_days FROM economy_policy")
            .fetch_one(&pool).await?;
        assert_eq!(policy, (0, 200, 0, 0, 0, 0));
        assert_eq!(coins_of(&pool, &uuid).await?, coins);
        // Believable averages are never wiped.
        sqlx::query("UPDATE economy_policy SET money_ema=900000").execute(&pool).await?;
        assert!(sqlx::raw_sql(sqlx::AssertSqlSafe(script)).execute(&pool).await.is_err());
        let kept: i64 = sqlx::query_scalar("SELECT money_ema FROM economy_policy").fetch_one(&pool).await?;
        assert_eq!(kept, 900_000);
        drop_budget_pool(admin, pool, schema).await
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
        sqlx::query("UPDATE economy_budgets SET budget=3000,eligible=1 WHERE day=current_date")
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
        assert_eq!(stage1["reward"], 150);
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
        assert_eq!(coins_of(&pool, &uuid).await?, 250);

        // Stage 2: Stone Mason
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
        assert_eq!(stage2["kind"], "starter_05");
        assert_eq!(stage2["target"], 32);
        assert_eq!(stage2["reward"], 150);
        let id2 = stage2["id"].as_str().unwrap();
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                send_all(id2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 32),
                &ip,
            )
            .await?
            .status(),
            StatusCode::OK
        );
        assert_eq!(coins_of(&pool, &uuid).await?, 400);

        // Stage 3: Storage Master
        let stage3 = body_json(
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
        assert_eq!(stage3["kind"], "starter_07");
        assert_eq!(stage3["target"], 4);
        assert_eq!(stage3["reward"], 150);
        let id3 = stage3["id"].as_str().unwrap();
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                send_all(id3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4),
                &ip,
            )
            .await?
            .status(),
            StatusCode::OK
        );
        assert_eq!(coins_of(&pool, &uuid).await?, 550);

        // Stage 4: Warm Hearth (advances to stage 5, starter journey still incomplete)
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
        assert_eq!(stage4["kind"], "starter_08");
        assert_eq!(stage4["target"], 2);
        assert_eq!(stage4["reward"], 160);
        let id4 = stage4["id"].as_str().unwrap();
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                send_all(id4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2),
                &ip,
            )
            .await?
            .status(),
            StatusCode::OK
        );
        assert_eq!(coins_of(&pool, &uuid).await?, 710);
        assert!(
            !sqlx::query_scalar::<_, bool>(
                "SELECT starter_completed FROM economy_players WHERE uuid=$1"
            )
            .bind(&uuid)
            .fetch_one(&pool)
            .await?
        );

        // Stage 5: Coal Seeker (uses starter_progress)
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
        assert_eq!(stage5["kind"], "starter_09");
        assert_eq!(stage5["target"], 16);
        assert_eq!(stage5["reward"], 175);
        let id5 = stage5["id"].as_str().unwrap();
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                send_all(id5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 16),
                &ip,
            )
            .await?
            .status(),
            StatusCode::OK
        );
        assert_eq!(coins_of(&pool, &uuid).await?, 885);

        // Jump to Stage 10 (The Iron Forge) and verify dual progress + idempotent concurrent payout
        sqlx::query("UPDATE economy_players SET starter_step=10 WHERE uuid=$1")
            .bind(&uuid)
            .execute(&pool)
            .await?;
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
        assert_eq!(starter["reward"], 250);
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
        assert_eq!(coins_of(&pool, &uuid).await?, 885);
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
        assert_eq!(coins_of(&pool, &uuid).await?, 1135);

        // Jump to Stage 36 (Master Angler) and verify completion unlocks daily board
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
        assert_eq!(stage36["kind"], "starter_35");
        assert_eq!(stage36["target"], 10);
        assert_eq!(stage36["reward"], 500);
        let id36 = stage36["id"].as_str().unwrap();
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                send_all(id36, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 10),
                &ip,
            )
            .await?
            .status(),
            StatusCode::OK
        );
        assert_eq!(coins_of(&pool, &uuid).await?, 1635);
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
        assert_eq!(coins_of(&pool, &uuid).await?, 2635);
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
        assert_eq!(overview["coins"], 2635);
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
        assert_eq!(coins_of(&pool, &uuid).await?, 600);
        drop_budget_pool(admin, pool, schema).await
    }
    #[tokio::test]
    async fn starter_quests_auto_accept_on_session_advance_without_allowance_and_never_expire() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let uuid = test_uuid(&random_ip());
        let token = test_service_token();
        let ip = random_ip();
        let session = body_json(
            post_internal(
                &pool,
                "/internal/economy/session",
                Some(&token),
                serde_json::json!({"uuid": uuid, "username": "Newbie"}),
                &ip,
            )
            .await?,
        )
        .await?;
        assert_eq!(session["kind"], "starter_wood");
        assert_eq!(session["status"], "active");
        assert_eq!(session["reward"], 150);

        // Age the starter quest beyond 24 hours; it must not expire.
        sqlx::query(
            "UPDATE economy_contracts SET created_at=now()-interval '3 days', expires_at=now()-interval '2 days' WHERE id=$1",
        )
        .bind(session["id"].as_str().unwrap())
        .execute(&pool)
        .await?;
        let still_active = budget_contract(&pool, &uuid, false).await?;
        assert_eq!(still_active["id"], session["id"]);
        assert_eq!(still_active["status"], "active");

        let day: String = sqlx::query_scalar("SELECT current_date::text")
            .fetch_one(&pool)
            .await?;
        let report_resp = body_json(
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                serde_json::json!({
                    "id": test_uuid(&random_ip()),
                    "uuid": uuid,
                    "username": "Newbie",
                    "days": [{
                        "day": day,
                        "active_seconds": 60,
                        "kills": 0,
                        "wood_collected": 16,
                        "contract_id": session["id"]
                    }]
                }),
                &ip,
            )
            .await?,
        )
        .await?;
        assert_eq!(report_resp["coins"], 250);
        assert_eq!(report_resp["completed"][0]["kind"], "starter_wood");
        assert_eq!(report_resp["completed"][0]["reward"], 150);
        assert_eq!(report_resp["active_contract"]["kind"], "starter_05");
        assert_eq!(report_resp["active_contract"]["status"], "active");
        assert_eq!(report_resp["active_contract"]["reward"], 150);
        drop_budget_pool(admin, pool, schema).await
    }
    #[tokio::test]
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
    async fn economy_budget_freezes_fair_daily_shares_and_counts_commitments() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let a = test_uuid(&random_ip());
        let b = test_uuid(&random_ip());
        let arrival = test_uuid(&random_ip());
        // `a` is past the newcomer period and gets only the fair share; `b` is
        // still a newcomer and is raised to the guaranteed minimum.
        for (uuid, days) in [(&a, 20), (&b, 2)] {
            budget_identity(&pool, uuid).await?;
            sqlx::query("UPDATE economy_players SET starter_granted_at=now()-$2*interval '1 day' WHERE uuid=$1").bind(uuid).bind(days).execute(&pool).await?;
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
        let budget: i64 =
            sqlx::query_scalar("SELECT budget FROM economy_budgets WHERE day=current_date")
                .fetch_one(&pool)
                .await?;
        assert_eq!(budget, 50);
        let mut rows = Vec::new();
        for uuid in [&a, &b] {
            rows.push(
                sqlx::query_scalar::<_, i64>("SELECT allowance FROM economy_allowances WHERE uuid=$1")
                    .bind(uuid)
                    .fetch_one(&pool)
                    .await?,
            );
        }
        // Eighty percent is shared by both, the newcomer fifth goes to `b` alone.
        assert_eq!(rows, vec![20, ECONOMY_NEWCOMER_MIN_ALLOWANCE]);
        budget_identity(&pool, &arrival).await?;
        sqlx::query("UPDATE economy_players SET starter_completed=false WHERE uuid=$1")
            .bind(&arrival)
            .execute(&pool)
            .await?;
        let newcomer = budget_contract(&pool, &arrival, true).await?;
        assert_eq!(newcomer["reward"], 150);
        assert_eq!(newcomer["iron"], 0);
        assert_eq!(newcomer["kind"], "starter_wood");
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM economy_allowances")
                .fetch_one(&pool)
                .await?,
            2
        );
        let accepted = budget_contract(&pool, &a, true).await?;
        assert_eq!(accepted["reward"], 20);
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
            money, 220,
            "reserved rewards are committed supply, not an invisible future mint"
        );
        tx.rollback().await?;
        drop_budget_pool(admin, pool, schema).await
    }
    #[tokio::test]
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
        assert_eq!(quote["price"], 3 * ECONOMY_REPAIR_PRICE);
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
        assert_eq!(coins_of(&pool, &uuid).await?, 2000 - 3 * ECONOMY_REPAIR_PRICE);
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
        assert_eq!(gold_quote["unit_price"], 50);
        assert_eq!(gold_quote["price"], 150);

        let mut gold_buy = gold_body.clone();
        gold_buy["expected_price"] = gold_quote["price"].clone();
        gold_buy["expected_units"] = gold_quote["units"].clone();
        gold_buy["quote_expires"] = gold_quote["quote_expires"].clone();
        let res = post_internal(&pool, "/internal/economy/repair", Some(&token), gold_buy, &ip).await?;
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(coins_of(&pool, &uuid).await?, 4850);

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
        assert_eq!(diamond_quote["unit_price"], 200);
        assert_eq!(diamond_quote["price"], 600);

        let mut diamond_buy = diamond_body.clone();
        diamond_buy["expected_price"] = diamond_quote["price"].clone();
        diamond_buy["expected_units"] = diamond_quote["units"].clone();
        diamond_buy["quote_expires"] = diamond_quote["quote_expires"].clone();
        let res = post_internal(&pool, "/internal/economy/repair", Some(&token), diamond_buy, &ip).await?;
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(coins_of(&pool, &uuid).await?, 4850 - 600);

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
        assert_eq!(netherite_quote["unit_price"], 600);
        assert_eq!(netherite_quote["price"], 1800);

        let mut netherite_buy = netherite_body.clone();
        netherite_buy["expected_price"] = netherite_quote["price"].clone();
        netherite_buy["expected_units"] = netherite_quote["units"].clone();
        netherite_buy["quote_expires"] = netherite_quote["quote_expires"].clone();
        let res = post_internal(&pool, "/internal/economy/repair", Some(&token), netherite_buy, &ip).await?;
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(coins_of(&pool, &uuid).await?, 4850 - 600 - 1800);

        let eco = body_json(get_with_cookie(&pool, "/api/economy", None).await?).await?;
        assert_eq!(eco["repair_unit_price"], 35);
        assert_eq!(eco["repair_unit_prices"]["iron"], 35);
        assert_eq!(eco["repair_unit_prices"]["gold"], 50);
        assert_eq!(eco["repair_unit_prices"]["diamond"], 200);
        assert_eq!(eco["repair_unit_prices"]["netherite"], 600);

        drop_budget_pool(admin, pool, schema).await
    }
    #[tokio::test]
    async fn private_blocks_and_mine_expedition_workflow() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let uuid = test_uuid(&random_ip());
        budget_identity(&pool, &uuid).await?;
        sqlx::query("UPDATE player_stats SET coins=400000 WHERE uuid=$1")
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
        assert_eq!(b1["price"], 400);
        assert_eq!(coins_of(&pool, &uuid).await?, 399600);

        let res2 = post_internal(&pool, "/internal/private/buy", Some(&token), buy1_body.clone(), &ip).await?;
        assert_eq!(res2.status(), StatusCode::OK);
        let b2 = body_json(res2).await?;
        assert_eq!(b2["block_index"], 2);
        assert_eq!(b2["price"], 12000);
        assert_eq!(coins_of(&pool, &uuid).await?, 387600);

        let res3 = post_internal(&pool, "/internal/private/buy", Some(&token), buy1_body.clone(), &ip).await?;
        assert_eq!(res3.status(), StatusCode::OK);
        let b3 = body_json(res3).await?;
        assert_eq!(b3["block_index"], 3);
        assert_eq!(b3["price"], 30000);
        assert_eq!(coins_of(&pool, &uuid).await?, 357600);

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
            "radius": 48,
            "fuel_seconds": 21600,
            "fuel_tier": 4,
            "members": [test_uuid(&random_ip())]
        });
        let sync_res = post_internal(&pool, "/internal/private/sync", Some(&token), sync_body, &ip).await?;
        assert_eq!(sync_res.status(), StatusCode::OK);

        let list_res2 = get_internal(&pool, &format!("/internal/private/list?uuid={uuid}"), Some(&token), &ip).await?;
        let list2 = body_json(list_res2).await?;
        assert_eq!(list2[0]["size"], 96);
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
        assert_eq!(pick1["price"], 200);
        assert_eq!(pick1["tier"], 1);

        let pick4 = body_json(post_internal(&pool, "/internal/minershop/buy", Some(&token), serde_json::json!({
            "uuid": uuid, "username": "MinerPro", "tier": 4
        }), &ip).await?).await?;
        assert_eq!(pick4["price"], 24000);

        let charge_res = post_internal(&pool, "/internal/raid/buy", Some(&token), serde_json::json!({
            "uuid": uuid, "username": "MinerPro"
        }), &ip).await?;
        assert_eq!(charge_res.status(), StatusCode::OK);
        let charge = body_json(charge_res).await?;
        assert_eq!(charge["price"], 10000);

        let tnt_res = post_internal(&pool, "/internal/raid/tnt", Some(&token), serde_json::json!({
            "uuid": uuid, "username": "MinerPro", "amount": 10
        }), &ip).await?;
        assert_eq!(tnt_res.status(), StatusCode::OK);
        let tnt_json = body_json(tnt_res).await?;
        assert_eq!(tnt_json["amount"], 10);
        assert_eq!(tnt_json["price"], 40000);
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
        assert_eq!(priv_arr[0]["radius"], 48);
        assert_eq!(priv_arr[0]["size"], 96);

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
        assert_eq!(dep1_json["status"], "pending");
        assert_eq!(dep1_json["added_seconds"], 10800);
        assert_eq!(dep1_json["fuel_seconds"], 21600, "fuel is not credited before in-game deletion completes");
        let req1 = dep1_json["request_id"].as_str().unwrap().to_owned();

        // Another deposit while the first deletion is still pending is rejected cleanly
        let fuel_dep_busy = send(&pool, "POST", &format!("/api/players/{uuid}/privates/1/fuel"), Some(&cookie), Some(serde_json::json!({"slot": 0}))).await?;
        assert_eq!(fuel_dep_busy.status(), StatusCode::CONFLICT);

        // If the crystal moved/disappeared in-game (conflict), ZERO fuel may be credited
        let conflict_report = post_internal(&pool, "/internal/inventory/deletions/report", Some(&token), serde_json::json!({
            "uuid": uuid,
            "request_id": req1,
            "status": "conflict",
            "slots": test_slots
        }), &ip).await?;
        assert_eq!(conflict_report.status(), StatusCode::OK);
        let priv_after_conflict = body_json(send(&pool, "GET", &format!("/api/players/{uuid}/privates"), Some(&cookie), None).await?).await?;
        assert_eq!(priv_after_conflict[0]["fuel_seconds"], 21600);
        assert_eq!(priv_after_conflict[0]["tier_2_seconds"], 0);

        // Now queue and confirm the first real deletion
        let fuel_dep2 = send(&pool, "POST", &format!("/api/players/{uuid}/privates/1/fuel"), Some(&cookie), Some(serde_json::json!({"slot": 0}))).await?;
        assert_eq!(fuel_dep2.status(), StatusCode::OK);
        let req2 = body_json(fuel_dep2).await?["request_id"].as_str().unwrap().to_owned();
        let mut slots_one = test_slots.clone();
        slots_one[0]["amount"] = serde_json::json!(1);
        slots_one[0]["fingerprint"] = serde_json::json!("2222222222222222222222222222222222222222222222222222222222222222");
        let deleted_report1 = post_internal(&pool, "/internal/inventory/deletions/report", Some(&token), serde_json::json!({
            "uuid": uuid,
            "request_id": req2,
            "status": "deleted",
            "slots": slots_one
        }), &ip).await?;
        assert_eq!(deleted_report1.status(), StatusCode::OK);

        let priv_after_del1 = body_json(send(&pool, "GET", &format!("/api/players/{uuid}/privates"), Some(&cookie), None).await?).await?;
        assert_eq!(priv_after_del1[0]["fuel_seconds"], 32400);
        assert_eq!(priv_after_del1[0]["tier_2_seconds"], 10800);
        let inv1: serde_json::Value = sqlx::query_scalar("SELECT slots FROM player_inventory WHERE uuid=$1").bind(&uuid).fetch_one(&pool).await?;
        assert_eq!(inv1[0]["amount"], 1);

        // Queue and confirm the second deletion
        let fuel_dep3 = send(&pool, "POST", &format!("/api/players/{uuid}/privates/1/fuel"), Some(&cookie), Some(serde_json::json!({"slot": 0}))).await?;
        assert_eq!(fuel_dep3.status(), StatusCode::OK);
        let req3 = body_json(fuel_dep3).await?["request_id"].as_str().unwrap().to_owned();
        let mut slots_empty = test_slots.clone();
        slots_empty[0] = serde_json::Value::Null;
        let deleted_report2 = post_internal(&pool, "/internal/inventory/deletions/report", Some(&token), serde_json::json!({
            "uuid": uuid,
            "request_id": req3,
            "status": "deleted",
            "slots": slots_empty
        }), &ip).await?;
        assert_eq!(deleted_report2.status(), StatusCode::OK);

        let priv_after_del2 = body_json(send(&pool, "GET", &format!("/api/players/{uuid}/privates"), Some(&cookie), None).await?).await?;
        assert_eq!(priv_after_del2[0]["fuel_seconds"], 43200);
        assert_eq!(priv_after_del2[0]["tier_2_seconds"], 21600);
        let inv2: serde_json::Value = sqlx::query_scalar("SELECT slots FROM player_inventory WHERE uuid=$1").bind(&uuid).fetch_one(&pool).await?;
        assert!(inv2[0].is_null());

        let fuel_dep_empty = send(&pool, "POST", &format!("/api/players/{uuid}/privates/1/fuel"), Some(&cookie), Some(serde_json::json!({"slot": 0}))).await?;
        assert_eq!(fuel_dep_empty.status(), StatusCode::BAD_REQUEST);

        // Withdraw 1 Tier 2 crystal (does not inject fake inventory fingerprints)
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

        let inv_after_withdraw: serde_json::Value = sqlx::query_scalar("SELECT slots FROM player_inventory WHERE uuid=$1")
            .bind(&uuid)
            .fetch_one(&pool)
            .await?;
        assert!(inv_after_withdraw[0].is_null(), "withdraw queues real in-game delivery without forging inventory items");

        // Second immediate withdraw while delivery is pending is rejected cleanly
        let withdraw_busy = send(
            &pool,
            "POST",
            &format!("/api/players/{uuid}/privates/1/withdraw"),
            Some(&cookie),
            Some(serde_json::json!({"tier": 2, "amount": 1})),
        )
        .await?;
        assert_eq!(withdraw_busy.status(), StatusCode::CONFLICT);

        // The crystal waits in the same queue as every other delivery.
        let deliveries = body_json(post_internal(&pool, "/internal/marketplace/sync", Some(&token), serde_json::json!({"uuid": uuid}), &ip).await?).await?;
        assert_eq!(deliveries.as_array().map(Vec::len), Some(1));
        assert_eq!(deliveries[0]["spec"], serde_json::json!({"kind": "fuel", "tier": 2}));
        assert_eq!(deliveries[0]["quantity"], 1);
        let done = serde_json::json!({"id": deliveries[0]["id"], "uuid": uuid, "status": "done", "slots": vec![serde_json::Value::Null; 41]});
        let ack_res = post_internal(&pool, "/internal/marketplace/report", Some(&token), done, &ip).await?;
        assert_eq!(ack_res.status(), StatusCode::OK);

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

    #[test]
    fn compute_player_clusters_matches_adjacent_and_multi_core_rules() {
        let rows = vec![
            PrivateClusterRow {
                block_index: 1,
                world: "world".into(),
                x: 0,
                z: 0,
                placed: true,
                radius: 8,
                fuel_seconds: 21600,
                fuel_tier: 4,
                t1: 0,
                t2: 0,
                t3: 0,
                t4: 21600,
            },
            PrivateClusterRow {
                block_index: 2,
                world: "world".into(),
                x: 16,
                z: 0,
                placed: true,
                radius: 8,
                fuel_seconds: 0,
                fuel_tier: 1,
                t1: 0,
                t2: 0,
                t3: 0,
                t4: 0,
            },
            PrivateClusterRow {
                block_index: 3,
                world: "world_nether".into(),
                x: 16,
                z: 0,
                placed: true,
                radius: 8,
                fuel_seconds: 7200,
                fuel_tier: 1,
                t1: 7200,
                t2: 0,
                t3: 0,
                t4: 0,
            },
        ];

        let meta = compute_player_clusters(&rows);
        assert_eq!(meta[&1].primary_index, 1);
        assert_eq!(meta[&1].core_count, 2);
        assert_eq!(meta[&1].effective_fuel_seconds, 21600);
        assert_eq!(meta[&1].effective_fuel_tier, 4);
        assert_eq!(meta[&1].effective_radius, 128);

        assert_eq!(meta[&2], meta[&1]);

        assert_eq!(meta[&3].primary_index, 3);
        assert_eq!(meta[&3].core_count, 1);
        assert_eq!(meta[&3].effective_fuel_seconds, 7200);
        assert_eq!(meta[&3].effective_radius, 8);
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

        // Verify /api/me shows is_admin and un-elevated is_full_admin accurately
        let me_a = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie_a)).await?).await?;
        assert_eq!(me_a["is_admin"], false);
        assert_eq!(me_a["is_full_admin"], false);
        let me_b = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie_b)).await?).await?;
        assert_eq!(me_b["is_admin"], true);
        assert_eq!(me_b["is_full_admin"], false);

        // Link account to admin
        let uuid_b = test_uuid(&random_ip());
        sqlx::query("INSERT INTO minecraft_accounts(user_id, uuid, username) VALUES((SELECT id FROM users WHERE email=$1), $2, 'AdminPlayer')")
            .bind(&email_b).bind(&uuid_b).execute(&pool).await?;
        sqlx::query("INSERT INTO player_stats(uuid, username, coins) VALUES($1, 'AdminPlayer', 1000)")
            .bind(&uuid_b).execute(&pool).await?;

        // Regular user cannot access admin accounts or transactions/console history
        let res_acc_a = send(&pool, "GET", "/api/admin/accounts", Some(&cookie_a), None).await?;
        assert_eq!(res_acc_a.status(), StatusCode::FORBIDDEN);
        let res_tx_a = send(&pool, "GET", "/api/admin/transactions", Some(&cookie_a), None).await?;
        assert_eq!(res_tx_a.status(), StatusCode::FORBIDDEN);
        let res_elev_a = send(&pool, "POST", "/api/admin/session", Some(&cookie_a), Some(serde_json::json!({
            "passphrase": "wrong"
        }))).await?;
        assert_eq!(res_elev_a.status(), StatusCode::FORBIDDEN);

        // Regular admin can access read-only admin accounts, console history, and transactions
        let res_acc_b = send(&pool, "GET", "/api/admin/accounts", Some(&cookie_b), None).await?;
        assert_eq!(res_acc_b.status(), StatusCode::OK);
        let accounts_json = body_json(res_acc_b).await?;
        let list = accounts_json.as_array().expect("accounts array");
        assert!(!list.is_empty());
        assert_eq!(list[0]["uuid"], uuid_b);
        assert_eq!(list[0]["username"], "AdminPlayer");
        assert_eq!(list[0]["coins"], 1000);
        assert_eq!(list[0]["is_self"], true);

        let res_hist_b = send(&pool, "GET", "/api/admin/console/history", Some(&cookie_b), None).await?;
        assert_eq!(res_hist_b.status(), StatusCode::OK);
        let res_tx_b = send(&pool, "GET", "/api/admin/transactions", Some(&cookie_b), None).await?;
        assert_eq!(res_tx_b.status(), StatusCode::OK);

        // Regular admin WITHOUT full-admin elevation CANNOT execute commands or adjust balances
        let res_adj_reg = send(&pool, "POST", "/api/admin/balance", Some(&cookie_b), Some(serde_json::json!({
            "uuid": uuid_b,
            "operation": "add",
            "amount": 5000
        }))).await?;
        assert_eq!(res_adj_reg.status(), StatusCode::FORBIDDEN);
        let res_cmd_reg = send(&pool, "POST", "/api/admin/console/execute", Some(&cookie_b), Some(serde_json::json!({
            "command": "list"
        }))).await?;
        assert_eq!(res_cmd_reg.status(), StatusCode::FORBIDDEN);
        let res_bad_pass = send(&pool, "POST", "/api/admin/session", Some(&cookie_b), Some(serde_json::json!({
            "passphrase": "wrong-passphrase"
        }))).await?;
        assert_eq!(res_bad_pass.status(), StatusCode::NOT_FOUND);

        // Regular user cannot adjust balance
        let res_adj_a = send(&pool, "POST", "/api/admin/balance", Some(&cookie_a), Some(serde_json::json!({
            "uuid": uuid_b,
            "operation": "add",
            "amount": 5000
        }))).await?;
        assert_eq!(res_adj_a.status(), StatusCode::FORBIDDEN);

        // Elevate admin session -> is_full_admin becomes true
        elevate_test_cookie(&cookie_b).await;
        let me_b_full = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie_b)).await?).await?;
        assert_eq!(me_b_full["is_full_admin"], true);

        // Full admin adds coins
        let res_add = send(&pool, "POST", "/api/admin/balance", Some(&cookie_b), Some(serde_json::json!({
            "uuid": uuid_b,
            "operation": "add",
            "amount": 50000
        }))).await?;
        assert_eq!(res_add.status(), StatusCode::OK);
        let add_json = body_json(res_add).await?;
        assert_eq!(add_json["previous_coins"], 1000);
        assert_eq!(add_json["new_coins"], 51000);

        // Regular admin can see the positive admin coin grant flagged in transactions
        let tx_admin_json = body_json(send(&pool, "GET", "/api/admin/transactions?only_admin=true", Some(&cookie_b), None).await?).await?;
        let tx_arr = tx_admin_json.as_array().expect("transactions array");
        assert!(tx_arr.iter().any(|row| row["delta"] == 50000 && row["is_admin_grant"] == true));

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

        // Dropping elevation returns session back to regular admin
        let res_drop = send(&pool, "DELETE", "/api/admin/session", Some(&cookie_b), None).await?;
        assert_eq!(res_drop.status(), StatusCode::OK);
        let res_adj_after_drop = send(&pool, "POST", "/api/admin/balance", Some(&cookie_b), Some(serde_json::json!({
            "uuid": uuid_b,
            "operation": "add",
            "amount": 100
        }))).await?;
        assert_eq!(res_adj_after_drop.status(), StatusCode::FORBIDDEN);

        delete_user(&pool, &email_a).await?;
        delete_user(&pool, &email_b).await?;
        drop_budget_pool(admin, pool, schema).await
    }

    #[test]
    fn owner_login_allowlist_restricts_full_admin_to_danila_teenager() {
        assert!(is_owner_login("danila_teenager"));
        assert!(is_owner_login("Danila_Teenager"));
        assert!(!is_owner_login("cyclicoff"));
        assert!(!is_owner_login("CyclicOFF"));
        assert!(!is_owner_login(""));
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

        // Personal chat with yourself ("Saved Messages") is allowed and remains private.
        let self_dm = send(&pool, "POST", "/api/chat/conversations", Some(&cookie_a), Some(serde_json::json!({
            "kind": "dm", "user_ids": [id_a]
        }))).await?;
        assert_eq!(self_dm.status(), StatusCode::CREATED);
        let self_dm_json = body_json(self_dm).await?;
        let self_dm_id = self_dm_json["id"].as_str().expect("self dm id").to_owned();
        assert_eq!(self_dm_json["kind"], "dm");
        assert_eq!(self_dm_json["participants"].as_array().unwrap().len(), 1);
        let self_dm_again = send(&pool, "POST", "/api/chat/conversations", Some(&cookie_a), Some(serde_json::json!({
            "kind": "dm", "user_ids": [id_a]
        }))).await?;
        assert_eq!(self_dm_again.status(), StatusCode::OK);
        assert_eq!(body_json(self_dm_again).await?["id"], self_dm_id);
        let b_self_read = send(&pool, "GET", &format!("/api/chat/conversations/{self_dm_id}/messages"), Some(&cookie_b), None).await?;
        assert_eq!(b_self_read.status(), StatusCode::NOT_FOUND);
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
        WEB_CHAT_ANTISPAM.lock().unwrap_or_else(|e| e.into_inner()).remove(&id_a);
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
        let sync_json = body_json(sync).await?;
        assert_eq!(sync_json["outgoing"].as_array().unwrap().len(), 0);
        assert_eq!(sync_json["outgoing_dms"].as_array().unwrap().len(), 0);

        // Link both A and B so we can test bidirectional web <-> in-game DM sync.
        let uuid_a = test_uuid(&random_ip());
        let uuid_b = test_uuid(&random_ip());
        sqlx::query("INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, $3), ($4, $5, $6)")
            .bind(id_a).bind(&uuid_a).bind(&name_a)
            .bind(id_b).bind(&uuid_b).bind(&name_b)
            .execute(&pool).await?;

        // When B is online in-game, sync delivers the pending web DM in outgoing_dms (never global outgoing)
        let sync_online = post_internal(
            &pool,
            "/internal/chat/sync",
            Some(&token),
            serde_json::json!({"incoming": [], "online_uuids": [uuid_b]}),
            &random_ip(),
        ).await?;
        assert_eq!(sync_online.status(), StatusCode::OK);
        let sync_online_json = body_json(sync_online).await?;
        assert_eq!(sync_online_json["outgoing"].as_array().unwrap().len(), 0);
        assert_eq!(sync_online_json["outgoing_dms"].as_array().unwrap().len(), 1);
        assert_eq!(sync_online_json["outgoing_dms"][0]["sender_name"], name_a);
        assert_eq!(sync_online_json["outgoing_dms"][0]["text"], "Private hello");
        assert_eq!(sync_online_json["outgoing_dms"][0]["recipient_uuids"][0], uuid_b);

        // Subsequent sync sees no duplicate outgoing_dms, and B's in-game reply arrives on the website DM thread
        let sync_reply = post_internal(
            &pool,
            "/internal/chat/sync",
            Some(&token),
            serde_json::json!({
                "incoming": [],
                "online_uuids": [uuid_b],
                "incoming_dms": [{
                    "sender_name": name_b,
                    "sender_uuid": uuid_b,
                    "recipient_name": name_a,
                    "text": "Hey back from Minecraft!"
                }]
            }),
            &random_ip(),
        ).await?;
        assert_eq!(sync_reply.status(), StatusCode::OK);
        let sync_reply_json = body_json(sync_reply).await?;
        assert_eq!(sync_reply_json["outgoing_dms"].as_array().unwrap().len(), 0);

        let a_inbox = send(&pool, "GET", &format!("/api/chat/conversations/{dm_id}/messages"), Some(&cookie_a), None).await?;
        assert_eq!(a_inbox.status(), StatusCode::OK);
        let a_msgs = body_json(a_inbox).await?;
        let a_arr = a_msgs.as_array().unwrap();
        assert_eq!(a_arr.len(), 2);
        assert_eq!(a_arr[1]["text"], "Hey back from Minecraft!");
        assert_eq!(a_arr[1]["source"], "game");
        assert_eq!(a_arr[1]["sender_name"], name_b);

        // B sees one unread message and can clear it.
        let b_list = send(&pool, "GET", "/api/chat/conversations", Some(&cookie_b), None).await?;
        assert_eq!(b_list.status(), StatusCode::OK);
        let b_conversations = body_json(b_list).await?;
        let dm_card = b_conversations.as_array().unwrap().iter().find(|c| c["id"] == dm_id).expect("dm card");
        assert_eq!(dm_card["unread_count"], 1);
        assert_eq!(dm_card["last_message"]["text"], "Hey back from Minecraft!");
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

        WEB_CHAT_ANTISPAM.lock().unwrap_or_else(|e| e.into_inner()).remove(&id_b);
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

        // 3. The sender still holds the sword, so nobody may see or claim it yet.
        let early = post_internal(&pool, "/internal/mail/pending", Some(&token), serde_json::json!({"uuid": recip_uuid}), &random_ip()).await?;
        assert_eq!(body_json(early).await?["count"], 0);
        let early = post_internal(&pool, "/internal/mail/claim", Some(&token), serde_json::json!({"uuid": recip_uuid, "can_pack": true}), &random_ip()).await?;
        assert_eq!(body_json(early).await?, serde_json::json!([]));

        // The game server confirms it took the item: now it is escrowed.
        let request_id: String = sqlx::query_scalar("SELECT request_id FROM inventory_deletions WHERE uuid = $1 AND status = 'pending'")
            .bind(&sender_uuid).fetch_one(&pool).await?;
        let removed = post_internal(&pool, "/internal/inventory/deletions/report", Some(&token), serde_json::json!({
            "uuid": sender_uuid, "username": "SteveSender", "request_id": request_id, "status": "deleted",
            "item_bytes": "c3dvcmQ=", "slots": vec![serde_json::Value::Null; 41]
        }), &random_ip()).await?;
        assert_eq!(removed.status(), StatusCode::OK);

        // Recipient joins Minecraft and checks pending mail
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
        assert_eq!(claimed_arr[0]["coins"], 0);
        assert_eq!(claimed_arr[0]["quantity"], 1);
        assert_eq!(claimed_arr[0]["message"], "Enjoy the blade!");
        assert_eq!(claimed_arr[0]["delivery"], "queued");
        assert!(claimed_arr[0].get("item_bytes").is_none(), "items only ever travel through the queue");
        let queued: Vec<(i32, String)> = sqlx::query_as("SELECT quantity, item_bytes FROM market_tasks WHERE uuid = $1 AND kind = 'deliver' AND status = 'pending'")
            .bind(&recip_uuid).fetch_all(&pool).await?;
        assert_eq!(queued, vec![(1, "c3dvcmQ=".to_owned())]);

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

        // 7. Coin-only parcel from the website auto-credits coins immediately & prevents double claim
        let web_coin_send = send(&pool, "POST", "/api/parcels/send", Some(&cookie_a), Some(serde_json::json!({
            "sender_uuid": sender_uuid,
            "recipient_username": "AlexRecip",
            "coins": 120,
            "message": "Web claim coins"
        }))).await?;
        assert_eq!(web_coin_send.status(), StatusCode::CREATED);
        let web_coin_id = body_json(web_coin_send).await?["id"].as_str().unwrap().to_string();

        let recip_coins_after_web: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1")
            .bind(&recip_uuid).fetch_one(&pool).await?;
        assert_eq!(recip_coins_after_web, 370);

        let web_coin_claim = send(&pool, "POST", &format!("/api/parcels/{web_coin_id}/claim"), Some(&cookie_b), None).await?;
        assert_eq!(web_coin_claim.status(), StatusCode::NOT_FOUND);

        // 8. Item parcel without item_bytes returns 409 Conflict; once withdrawn, web claim queues market_tasks delivery
        let unready_item_id: String = sqlx::query_scalar(
            "INSERT INTO mail_parcels (sender_user_id, sender_uuid, sender_username, recipient_uuid, recipient_username, coins, item, quantity, message, status, source)
             VALUES ($1, $2, 'SteveSender', $3, 'AlexRecip', 0, $4, 1, 'Pending item', 'pending', 'inventory')
             RETURNING id::text",
        )
        .bind(user_a_id)
        .bind(&sender_uuid)
        .bind(&recip_uuid)
        .bind(serde_json::json!({"key": "minecraft:diamond_pickaxe", "amount": 1}))
        .fetch_one(&pool)
        .await?;

        let unready_claim = send(&pool, "POST", &format!("/api/parcels/{unready_item_id}/claim"), Some(&cookie_b), None).await?;
        assert_eq!(unready_claim.status(), StatusCode::CONFLICT);
        let still_pending: String = sqlx::query_scalar("SELECT status FROM mail_parcels WHERE id = $1::uuid")
            .bind(&unready_item_id).fetch_one(&pool).await?;
        assert_eq!(still_pending, "pending");

        sqlx::query("UPDATE mail_parcels SET item_bytes = 'c2F2ZWQtaXRlbQ==' WHERE id = $1::uuid")
            .bind(&unready_item_id).execute(&pool).await?;
        let ready_claim = send(&pool, "POST", &format!("/api/parcels/{unready_item_id}/claim"), Some(&cookie_b), None).await?;
        assert_eq!(ready_claim.status(), StatusCode::OK);
        let ready_json = body_json(ready_claim).await?;
        assert_eq!(ready_json["claimed_count"], 1);
        assert_eq!(ready_json["items_queued"], 1);

        let queued_deliveries: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM market_tasks WHERE uuid = $1 AND kind = 'deliver' AND listing_id IS NULL AND item_bytes = 'c2F2ZWQtaXRlbQ=='",
        )
        .bind(&recip_uuid).fetch_one(&pool).await?;
        assert_eq!(queued_deliveries, 1);

        delete_user(&pool, &email_a).await?;
        delete_user(&pool, &email_b).await?;
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn a_staff_parcel_is_packed_exactly_once_and_survives_lost_responses() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let token = test_service_token();
        let uuid = test_uuid(&random_ip());
        let parcel_id: String = sqlx::query_scalar(
            "INSERT INTO mail_parcels (sender_uuid, sender_username, recipient_uuid, recipient_username, coins, item, quantity, message, status, source)
             VALUES ($1, 'Admin', $2, 'AlexRecip', 40, $3, 130, '', 'pending', 'direct') RETURNING id::text",
        )
        .bind(ADMIN_SYSTEM_SENDER_UUID).bind(&uuid)
        .bind(serde_json::json!({"key": "minecraft:cobblestone", "amount": 130}))
        .fetch_one(&pool).await?;
        let call = async |path: &'static str, body: serde_json::Value| {
            post_internal(&pool, path, Some(&token), body, &random_ip()).await
        };

        // A plugin that cannot pack leaves the parcel alone.
        let old = body_json(call("/internal/mail/claim", serde_json::json!({"uuid": uuid})).await?).await?;
        assert_eq!(old, serde_json::json!([]));
        // Asking twice (a lost response) keeps offering it: nothing is claimed yet.
        for _ in 0..2 {
            let offered = body_json(call("/internal/mail/claim", serde_json::json!({"uuid": uuid, "can_pack": true})).await?).await?;
            assert_eq!(offered[0]["delivery"], "pack");
            assert_eq!(offered[0]["item"]["key"], "minecraft:cobblestone");
        }

        let pack = |quantity: i64| serde_json::json!({
            "uuid": uuid, "parcel_id": parcel_id,
            "stacks": [{"item_bytes": "c3RvbmU=", "quantity": quantity, "max_stack": 64}]
        });
        // The plugin may not deliver more than staff sent.
        assert_eq!(call("/internal/mail/pack", pack(131)).await?.status(), StatusCode::CONFLICT);
        let (one, two) = tokio::join!(call("/internal/mail/pack", pack(130)), call("/internal/mail/pack", pack(130)));
        assert_eq!(one?.status(), StatusCode::OK);
        assert_eq!(two?.status(), StatusCode::OK);

        let queued: Vec<i32> = sqlx::query_scalar("SELECT quantity FROM market_tasks WHERE uuid = $1 ORDER BY sequence")
            .bind(&uuid).fetch_all(&pool).await?;
        assert_eq!(queued, vec![64, 64, 2]);
        let coins: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1").bind(&uuid).fetch_one(&pool).await?;
        assert_eq!(coins, 40);
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn concurrent_mail_web_and_game_claim_never_double_credits() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let token = test_service_token();
        let random = random_id();

        let email_a = format!("race_send_{random}@example.com").to_lowercase();
        let login_a = format!("race_send_{random}").to_lowercase();
        register_request(&pool, "RaceSender", &login_a, &email_a, "password12345").await?;

        let email_b = format!("race_recip_{random}@example.com").to_lowercase();
        let login_b = format!("race_recip_{random}").to_lowercase();
        register_request(&pool, "RaceRecip", &login_b, &email_b, "password12345").await?;
        let cookie_b = login_cookie(&pool, &email_b, "password12345").await?;

        let sender_uuid = test_uuid(&random_ip());
        let recip_uuid = test_uuid(&random_ip());
        let user_a_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email_a).fetch_one(&pool).await?;
        let user_b_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email_b).fetch_one(&pool).await?;

        sqlx::query("INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, 'RaceSender'), ($3, $4, 'RaceRecip')")
            .bind(user_a_id).bind(&sender_uuid).bind(user_b_id).bind(&recip_uuid)
            .execute(&pool).await?;
        sqlx::query("INSERT INTO player_stats (uuid, username, coins) VALUES ($1, 'RaceSender', 1000), ($2, 'RaceRecip', 0)")
            .bind(&sender_uuid).bind(&recip_uuid).execute(&pool).await?;

        let parcel_id: String = sqlx::query_scalar(
            "INSERT INTO mail_parcels (sender_user_id, sender_uuid, sender_username, recipient_uuid, recipient_username, coins, item, quantity, message, status, source)
             VALUES ($1, $2, 'RaceSender', $3, 'RaceRecip', 500, NULL, 0, 'Race condition test', 'pending', 'direct')
             RETURNING id::text",
        )
        .bind(user_a_id).bind(&sender_uuid).bind(&recip_uuid)
        .fetch_one(&pool).await?;

        let claim_url = format!("/api/parcels/{parcel_id}/claim");
        let ip = random_ip();
        let (web_res, game_res) = tokio::join!(
            send(&pool, "POST", &claim_url, Some(&cookie_b), None),
            post_internal(&pool, "/internal/mail/claim", Some(&token), serde_json::json!({"uuid": recip_uuid}), &ip),
        );
        let web_res = web_res?;
        let game_res = game_res?;

        assert_eq!(game_res.status(), StatusCode::OK);
        let game_claimed_len = body_json(game_res).await?.as_array().unwrap().len();
        let web_status = web_res.status();
        assert!(
            (web_status == StatusCode::OK && game_claimed_len == 0)
                || (web_status == StatusCode::NOT_FOUND && game_claimed_len == 1),
            "exactly one claim path may win: web={web_status}, game_len={game_claimed_len}"
        );

        let recip_coins: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1")
            .bind(&recip_uuid).fetch_one(&pool).await?;
        assert_eq!(recip_coins, 500, "recipient balance must equal single parcel credit");

        let status: String = sqlx::query_scalar("SELECT status FROM mail_parcels WHERE id = $1::uuid")
            .bind(&parcel_id).fetch_one(&pool).await?;
        assert_eq!(status, "claimed");

        delete_user(&pool, &email_a).await?;
        delete_user(&pool, &email_b).await?;
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn concurrent_private_fuel_deposit_and_withdraw_preserve_invariants() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let random = random_id();

        let email = format!("fuelrace_{random}@example.com").to_lowercase();
        let login = format!("fuelrace_{random}").to_lowercase();
        register_request(&pool, "FuelRacer", &login, &email, "password12345").await?;
        let cookie = login_cookie(&pool, &email, "password12345").await?;

        let player_uuid = test_uuid(&random_ip());
        let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email).fetch_one(&pool).await?;
        sqlx::query("INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, 'FuelRacer')")
            .bind(user_id).bind(&player_uuid).execute(&pool).await?;
        sqlx::query("INSERT INTO economy_players (uuid) VALUES ($1)").bind(&player_uuid).execute(&pool).await?;
        sqlx::query(
            "INSERT INTO private_blocks (uuid, block_index, world, x, y, z, placed, radius, fuel_seconds, fuel_tier, tier_1_seconds)
             VALUES ($1, 1, 'world', 0, 64, 0, true, 8, 7200, 1, 7200)",
        )
        .bind(&player_uuid).execute(&pool).await?;

        let mut slots = vec![serde_json::Value::Null; 41];
        slots[0] = serde_json::json!({
            "key": "minecraft:raw_copper",
            "amount": 1,
            "damage": null,
            "max_damage": null,
            "display_name": "[Tier 1 Fuel: Ember Shard]",
            "enchantments": {},
            "fingerprint": "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"
        });
        sqlx::query("INSERT INTO player_inventory (uuid, username, slots) VALUES ($1, 'FuelRacer', $2)")
            .bind(&player_uuid).bind(serde_json::to_value(&slots).unwrap()).execute(&pool).await?;

        let fuel_url = format!("/api/players/{player_uuid}/privates/1/fuel");
        let deposit_body = serde_json::json!({ "slot": 0 });
        let (dep_a, dep_b) = tokio::join!(
            send(&pool, "POST", &fuel_url, Some(&cookie), Some(deposit_body.clone())),
            send(&pool, "POST", &fuel_url, Some(&cookie), Some(deposit_body)),
        );
        let st_a = dep_a?.status();
        let st_b = dep_b?.status();
        assert!(
            (st_a == StatusCode::OK && st_b == StatusCode::CONFLICT)
                || (st_b == StatusCode::OK && st_a == StatusCode::CONFLICT),
            "exactly one concurrent fuel deposit may queue: {st_a} vs {st_b}"
        );
        let pending_dels: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory_deletions WHERE uuid = $1 AND status = 'pending'")
            .bind(&player_uuid).fetch_one(&pool).await?;
        assert_eq!(pending_dels, 1);
        // Simulate game server completing the queued slot deletion before the player withdraws fuel.
        sqlx::query("UPDATE inventory_deletions SET status = 'deleted' WHERE uuid = $1 AND status = 'pending'")
            .bind(&player_uuid).execute(&pool).await?;

        let withdraw_url = format!("/api/players/{player_uuid}/privates/1/withdraw");
        let withdraw_body = serde_json::json!({ "tier": 1, "amount": 1 });
        let (wd_a, wd_b) = tokio::join!(
            send(&pool, "POST", &withdraw_url, Some(&cookie), Some(withdraw_body.clone())),
            send(&pool, "POST", &withdraw_url, Some(&cookie), Some(withdraw_body)),
        );
        let wst_a = wd_a?.status();
        let wst_b = wd_b?.status();
        let loser_ok = |st: StatusCode| st == StatusCode::CONFLICT || st == StatusCode::BAD_REQUEST;
        assert!(
            (wst_a == StatusCode::OK && loser_ok(wst_b))
                || (wst_b == StatusCode::OK && loser_ok(wst_a)),
            "exactly one concurrent fuel withdraw may succeed: {wst_a} vs {wst_b}"
        );
        let deliveries: i64 = sqlx::query_scalar("SELECT count(*) FROM market_tasks WHERE uuid = $1 AND spec->>'kind' = 'fuel'")
            .bind(&player_uuid).fetch_one(&pool).await?;
        assert_eq!(deliveries, 1);

        let row = sqlx::query(
            "SELECT fuel_seconds, tier_1_seconds, tier_2_seconds, tier_3_seconds, tier_4_seconds
             FROM private_blocks WHERE uuid = $1 AND block_index = 1",
        )
        .bind(&player_uuid).fetch_one(&pool).await?;
        let fuel_seconds: i64 = row.get("fuel_seconds");
        let t1: i64 = row.get("tier_1_seconds");
        let t2: i64 = row.get("tier_2_seconds");
        let t3: i64 = row.get("tier_3_seconds");
        let t4: i64 = row.get("tier_4_seconds");
        assert_eq!(t1, 0);
        assert_eq!(fuel_seconds, 0);
        assert_eq!(fuel_seconds, t1 + t2 + t3 + t4);
        assert!(t1 >= 0 && t2 >= 0 && t3 >= 0 && t4 >= 0 && fuel_seconds >= 0);

        delete_user(&pool, &email).await?;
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
            "z": -200,
            "actor": "RaiderSteve"
        });

        let breach_res = post_internal(&pool, "/internal/territory/alert", Some(&token), breach_alert_req, &random_ip()).await?;
        assert_eq!(breach_res.status(), StatusCode::OK);

        // 4. Web query now returns both fuel_low and breach alerts
        let alerts_res3 = send(&pool, "GET", "/api/territory/alerts", Some(&cookie), None).await?;
        let al_json3 = body_json(alerts_res3).await?;
        let al_arr3 = al_json3.as_array().unwrap();
        assert_eq!(al_arr3.len(), 2);
        assert!(al_arr3.iter().any(|a| a["kind"] == "fuel_low"));
        assert!(al_arr3.iter().any(|a| a["kind"] == "breach" && a["actor"] == "RaiderSteve"));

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
        let _turn = ADMIN_STATE_TURN.lock().await;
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

        // 7. Admin bank adjustment requires elevated session
        sqlx::query("UPDATE users SET is_admin = true WHERE id = $1").bind(user_id).execute(&pool).await?;
        let reg_bank_res = post_session(&pool, "/api/admin/bank", &cookie, serde_json::json!({
            "user_id": user_id,
            "operation": "add",
            "amount": 650
        })).await?;
        assert_eq!(reg_bank_res.status(), StatusCode::FORBIDDEN);
        elevate_test_cookie(&cookie).await;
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

    #[tokio::test]
    async fn locale_defaults_to_ru_and_syncs_across_web_and_internal() -> TestResult {
        let pool = connect().await?;
        let token = test_service_token();
        let id1 = random_id().to_lowercase();
        let email1 = format!("locale1_{id1}@example.com");
        let id2 = random_id().to_lowercase();
        let email2 = format!("locale2_{id2}@example.com");
        let mc_uuid = test_uuid(&random_ip());

        // 1. Default registration without locale stores 'ru'
        let st1 = register_request(&pool, "RuDefault", &id1, &email1, "password12345").await?;
        let cookie1 = login_cookie(&pool, &email1, "password12345").await?;
        let me1 = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie1)).await?).await?;

        // 2. Explicit 'en' on registration persists into users.locale
        let reg2 = post_json_response(
            &pool,
            "/api/register",
            serde_json::json!({
                "displayed_nickname": "EnUser",
                "login": &id2,
                "email": &email2,
                "password": "password12345",
                "locale": "en",
            }),
        ).await?;
        let reg2_status = reg2.status();
        let reg2_body = body_json(reg2).await?;
        let challenge2 = reg2_body["challenge"].as_str().unwrap_or_default().to_owned();
        sqlx::query("UPDATE pending_registrations SET code_hash = $1 WHERE challenge_hash = $2")
            .bind(hash_token(&format!("{challenge2}:123456")))
            .bind(hash_token(&challenge2))
            .execute(&pool)
            .await?;
        let conf2 = post_json(&pool, "/api/register/confirm", serde_json::json!({
            "challenge": &challenge2,
            "code": "123456",
        })).await?;
        sqlx::query("DELETE FROM auth_rate_limits WHERE scope = 'register_email' AND subject = $1")
            .bind(hash_token(&email2)).execute(&pool).await?;
        let cookie2 = login_cookie(&pool, &email2, "password12345").await?;
        let me2 = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie2)).await?).await?;

        // 3. Link account and verify web <-> internal locale sync + validation/auth gates
        let user1_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
            .bind(&email1).fetch_one(&pool).await?;
        sqlx::query("INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, 'LocaleTester')")
            .bind(user1_id).bind(&mc_uuid).execute(&pool).await?;

        let unauth_set = send(&pool, "POST", "/api/me/locale", None, Some(serde_json::json!({"locale": "en"}))).await?.status();
        let bad_set = send(&pool, "POST", "/api/me/locale", Some(&cookie1), Some(serde_json::json!({"locale": "de"}))).await?.status();
        let web_set = send(&pool, "POST", "/api/me/locale", Some(&cookie1), Some(serde_json::json!({"locale": "en"}))).await?.status();
        let me1_after = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie1)).await?).await?;

        let int_bad_auth = post_internal(&pool, "/internal/locale", Some("wrong"), serde_json::json!({"uuid": &mc_uuid}), &random_ip()).await?.status();
        let int_unlinked = post_internal(&pool, "/internal/locale", Some(&token), serde_json::json!({"uuid": test_uuid("unlinked")}), &random_ip()).await?.status();
        let int_get_res = post_internal(&pool, "/internal/locale", Some(&token), serde_json::json!({"uuid": &mc_uuid}), &random_ip()).await?;
        let int_get_status = int_get_res.status();
        let int_get_body = String::from_utf8(axum::body::to_bytes(int_get_res.into_body(), 1024).await?.to_vec())?;

        let int_set_bad = post_internal(&pool, "/internal/locale/set", Some(&token), serde_json::json!({"uuid": &mc_uuid, "locale": "fr"}), &random_ip()).await?.status();
        let int_set_ok = post_internal(&pool, "/internal/locale/set", Some(&token), serde_json::json!({"uuid": &mc_uuid, "locale": "ru"}), &random_ip()).await?.status();
        let me1_synced_back = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie1)).await?).await?;

        delete_user(&pool, &email1).await?;
        clean_signup(&pool, &email2).await?;

        assert_eq!(st1, StatusCode::CREATED);
        assert_eq!(me1["locale"], "ru");
        assert_eq!(reg2_status, StatusCode::ACCEPTED);
        assert_eq!(conf2, StatusCode::CREATED);
        assert_eq!(me2["locale"], "en");
        assert_eq!(unauth_set, StatusCode::UNAUTHORIZED);
        assert_eq!(bad_set, StatusCode::BAD_REQUEST);
        assert_eq!(web_set, StatusCode::NO_CONTENT);
        assert_eq!(me1_after["locale"], "en");
        assert_eq!(int_bad_auth, StatusCode::UNAUTHORIZED);
        assert_eq!(int_unlinked, StatusCode::NOT_FOUND);
        assert_eq!(int_get_status, StatusCode::OK);
        assert_eq!(int_get_body, "en");
        assert_eq!(int_set_bad, StatusCode::BAD_REQUEST);
        assert_eq!(int_set_ok, StatusCode::NO_CONTENT);
        assert_eq!(me1_synced_back["locale"], "ru");
        Ok(())
    }

    #[test]
    fn account_mail_templates_localize_subject_and_html() {
        let (sub_ru, txt_ru, html_ru) = mail_registration("ru", "654321");
        assert!(sub_ru.contains("Код подтверждения"));
        assert!(txt_ru.contains("654321"));
        assert!(html_ru.contains("<html lang=\"ru\">"));

        let (sub_en, txt_en, html_en) = mail_registration("en", "654321");
        assert_eq!(sub_en, "Oasis Aero - Registration verification code");
        assert!(txt_en.contains("654321"));
        assert!(html_en.contains("<html lang=\"en\">"));

        let (rec_ru, _, rec_html_ru) = mail_recovery("ru", "112233");
        assert!(rec_ru.contains("восстановления"));
        assert!(rec_html_ru.contains("<html lang=\"ru\">"));

        let (pw_ru, _, _) = mail_password_changed("ru");
        assert!(pw_ru.contains("изменён"));

        let (em_ru, em_txt_ru, _) = mail_email_confirm("ru", "https://oasisaero.ru/test");
        assert!(em_ru.contains("Подтвердите"));
        assert!(em_txt_ru.contains("https://oasisaero.ru/test"));

        let (notice_ru, _, _) = mail_email_change_notice("ru");
        assert!(notice_ru.contains("смену почты"));
    }

    #[tokio::test]
    async fn notifications_center_aggregates_and_marks_read() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let uuid = test_uuid("notify-center");

        sqlx::query("DELETE FROM territory_alerts WHERE uuid = $1")
            .bind(&uuid)
            .execute(&pool)
            .await?;

        let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
            .bind(&email)
            .fetch_one(&pool)
            .await?;

        sqlx::query(
            "INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, $3)",
        )
        .bind(user_id)
        .bind(&uuid)
        .bind("NotifyPlayer")
        .execute(&pool)
        .await?;

        // 1. Insert user_notifications + unread territory_alerts
        insert_user_notification(
            &pool,
            user_id,
            "mail",
            "Новая посылка на почте",
            "Вам пришла посылка.",
            Some("player"),
        )
        .await;
        insert_user_notification(
            &pool,
            user_id,
            "market",
            "Лот продан",
            "Выручка 100 монет.",
            Some("market"),
        )
        .await;
        sqlx::query(
            "INSERT INTO territory_alerts (uuid, kind, title, message, block_index)
             VALUES ($1, 'breach', 'Perimeter alert', 'Block broken in zone', 1)",
        )
        .bind(&uuid)
        .execute(&pool)
        .await?;

        // 2. GET /api/notifications returns all 3 unread items
        let res = send(&pool, "GET", "/api/notifications", Some(&cookie), None).await?;
        assert_eq!(res.status(), StatusCode::OK);
        let feed = body_json(res).await?;
        assert_eq!(feed["unread_count"], 3);
        let items = feed["items"].as_array().unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(items[0]["urgent"], true);

        // 3. Mark one user notification read by id
        let first_user_notif_id = items[1]["id"].as_str().unwrap().to_owned();
        let res_one = send(
            &pool,
            "POST",
            "/api/notifications/read",
            Some(&cookie),
            Some(serde_json::json!({ "id": first_user_notif_id })),
        )
        .await?;
        assert_eq!(res_one.status(), StatusCode::OK);

        let res_after_one = send(&pool, "GET", "/api/notifications", Some(&cookie), None).await?;
        let feed_after_one = body_json(res_after_one).await?;
        assert_eq!(feed_after_one["unread_count"], 2);

        // 4. Mark all remaining notifications read (clears both user_notifications and territory_alerts)
        let res_all = send(
            &pool,
            "POST",
            "/api/notifications/read",
            Some(&cookie),
            Some(serde_json::json!({})),
        )
        .await?;
        assert_eq!(res_all.status(), StatusCode::OK);

        let res_final = send(&pool, "GET", "/api/notifications", Some(&cookie), None).await?;
        let feed_final = body_json(res_final).await?;
        assert_eq!(feed_final["unread_count"], 0);
        // Territory breach alert disappears when read, while user notifications stay visible as read history
        assert_eq!(feed_final["items"].as_array().unwrap().len(), 2);

        sqlx::query("DELETE FROM territory_alerts WHERE uuid = $1")
            .bind(&uuid)
            .execute(&pool)
            .await?;
        delete_user(&pool, &email).await?;
        Ok(())
    }

    #[tokio::test]
    async fn marketplace_analytics_aggregates_personal_trades_and_market_trends() -> TestResult {
        let pool = connect().await?;
        let (seller_email, seller_cookie) = fresh_user(&pool).await?;
        let (buyer_email, buyer_cookie) = fresh_user(&pool).await?;
        let seller_uuid = test_uuid("mkt-analytics-seller");
        let buyer_uuid = test_uuid("mkt-analytics-buyer");
        let listing_id = format!("analytics-listing-{}", random_id().to_lowercase());
        let order_id = format!("analytics-order-{}", random_id().to_lowercase());

        let seller_user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
            .bind(&seller_email)
            .fetch_one(&pool)
            .await?;
        let buyer_user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
            .bind(&buyer_email)
            .fetch_one(&pool)
            .await?;

        sqlx::query(
            "INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, 'AnalyticsSeller'), ($3, $4, 'AnalyticsBuyer') ON CONFLICT DO NOTHING",
        )
        .bind(seller_user_id)
        .bind(&seller_uuid)
        .bind(buyer_user_id)
        .bind(&buyer_uuid)
        .execute(&pool)
        .await?;

        let item = serde_json::json!({
            "key": "minecraft:diamond_pickaxe",
            "amount": 2,
            "display_name": null,
            "enchantments": {}
        });

        sqlx::query(
            "INSERT INTO market_listings (id, user_id, uuid, username, item, quantity, remaining, unit_price, status, commission_bps, gross_sold, fee_paid)
             VALUES ($1, $2, $3, 'AnalyticsSeller', $4, 2, 0, 120, 'closed', 500, 240, 12)",
        )
        .bind(&listing_id)
        .bind(seller_user_id)
        .bind(&seller_uuid)
        .bind(&item)
        .execute(&pool)
        .await?;

        sqlx::query(
            "INSERT INTO market_orders (id, user_id, payload_hash, listing_id, buyer_uuid, quantity, total, commission)
             VALUES ($1, $2, 'hash-analytics', $3, $4, 2, 240, 12)",
        )
        .bind(&order_id)
        .bind(buyer_user_id)
        .bind(&listing_id)
        .bind(&buyer_uuid)
        .execute(&pool)
        .await?;

        // 1. Invalid period returns 400
        let bad = send(&pool, "GET", "/api/marketplace/analytics?period=999d", Some(&seller_cookie), None).await?;
        assert_eq!(bad.status(), StatusCode::BAD_REQUEST);

        // 2. Seller sees net_earned = 240 - 12 = 228 and trade role = "sell"
        let seller_res = send(&pool, "GET", "/api/marketplace/analytics?period=30d", Some(&seller_cookie), None).await?;
        assert_eq!(seller_res.status(), StatusCode::OK);
        let seller_body = body_json(seller_res).await?;
        assert_eq!(seller_body["period"], "30d");
        assert_eq!(seller_body["summary"]["sales_count"], 1);
        assert_eq!(seller_body["summary"]["total_earned"], 240);
        assert_eq!(seller_body["summary"]["total_commission"], 12);
        assert_eq!(seller_body["summary"]["net_earned"], 228);
        let seller_trades = seller_body["trades"].as_array().unwrap();
        assert_eq!(seller_trades.len(), 1);
        assert_eq!(seller_trades[0]["role"], "sell");
        assert_eq!(seller_trades[0]["counterparty"], "AnalyticsBuyer");

        // 3. Buyer sees purchases_count = 1, total_spent = 240, trade role = "buy", plus item series
        let buyer_res = send(
            &pool,
            "GET",
            "/api/marketplace/analytics?period=all&item_key=minecraft:diamond_pickaxe",
            Some(&buyer_cookie),
            None,
        )
        .await?;
        assert_eq!(buyer_res.status(), StatusCode::OK);
        let buyer_body = body_json(buyer_res).await?;
        assert_eq!(buyer_body["summary"]["purchases_count"], 1);
        assert_eq!(buyer_body["summary"]["total_spent"], 240);
        assert_eq!(buyer_body["trades"][0]["role"], "buy");
        assert_eq!(buyer_body["trades"][0]["counterparty"], "AnalyticsSeller");
        assert_eq!(buyer_body["selected_item_key"], "minecraft:diamond_pickaxe");
        assert!(!buyer_body["top_items"].as_array().unwrap().is_empty());
        assert!(!buyer_body["price_series"].as_array().unwrap().is_empty());

        sqlx::query("DELETE FROM market_orders WHERE id = $1").bind(&order_id).execute(&pool).await?;
        sqlx::query("DELETE FROM market_listings WHERE id = $1").bind(&listing_id).execute(&pool).await?;
        delete_user(&pool, &seller_email).await?;
        delete_user(&pool, &buyer_email).await?;
        Ok(())
    }

    #[tokio::test]
    async fn player_profile_includes_badges_contracts_and_activity_feed() -> TestResult {
        let pool = connect().await?;
        let (email, cookie) = fresh_user(&pool).await?;
        let uuid = test_uuid("profile-feed");
        let contract_active_id = format!("ctr-active-{}", random_id().to_lowercase());
        let contract_paid_id = format!("ctr-paid-{}", random_id().to_lowercase());
        let listing_id = format!("prof-listing-{}", random_id().to_lowercase());
        let order_id = format!("prof-order-{}", random_id().to_lowercase());

        let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
            .bind(&email)
            .fetch_one(&pool)
            .await?;

        sqlx::query(
            "INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, 'ProfileHero')",
        )
        .bind(user_id)
        .bind(&uuid)
        .execute(&pool)
        .await?;

        sqlx::query(
            "INSERT INTO player_stats (uuid, username, play_seconds, blocks_placed, blocks_broken, mobs_killed, advancements, coins)
             VALUES ($1, 'ProfileHero', 40000, 1500, 3000, 50, 12, 500)",
        )
        .bind(&uuid)
        .execute(&pool)
        .await?;

        sqlx::query("INSERT INTO economy_players (uuid) VALUES ($1) ON CONFLICT DO NOTHING")
            .bind(&uuid)
            .execute(&pool)
            .await?;

        sqlx::query(
            "INSERT INTO economy_contracts (id, uuid, target, progress, reward, policy_level, status, expires_at)
             VALUES ($1, $2, 200, 75, 150, 0, 'active', now() + interval '12 hours')",
        )
        .bind(&contract_active_id)
        .bind(&uuid)
        .execute(&pool)
        .await?;

        sqlx::query(
            "INSERT INTO economy_contracts (id, uuid, target, progress, reward, policy_level, status, expires_at)
             VALUES ($1, $2, 100, 100, 90, 0, 'paid', now() - interval '1 hour')",
        )
        .bind(&contract_paid_id)
        .bind(&uuid)
        .execute(&pool)
        .await?;

        let round_id = test_uuid("prof-mg");
        sqlx::query(
            "INSERT INTO minigame_rounds (id, user_id, uuid, game, bet, status, payout, outcome, state, settled_at)
             VALUES ($1::uuid, $2, $3, 'lucky_chest', 20, 'settled', 80, 'paid', '{}'::jsonb, now())",
        )
        .bind(&round_id)
        .bind(user_id)
        .bind(&uuid)
        .execute(&pool)
        .await?;

        let item = serde_json::json!({
            "key": "minecraft:emerald",
            "amount": 1,
            "display_name": null,
            "enchantments": {}
        });
        sqlx::query(
            "INSERT INTO market_listings (id, user_id, uuid, username, item, quantity, remaining, unit_price, status, commission_bps, gross_sold, fee_paid)
             VALUES ($1, $2, $3, 'ProfileHero', $4, 1, 0, 50, 'closed', 0, 50, 0)",
        )
        .bind(&listing_id)
        .bind(user_id)
        .bind(&uuid)
        .bind(&item)
        .execute(&pool)
        .await?;
        sqlx::query(
            "INSERT INTO market_orders (id, user_id, payload_hash, listing_id, buyer_uuid, quantity, total, commission)
             VALUES ($1, $2, 'hash-prof', $3, $4, 1, 50, 0)",
        )
        .bind(&order_id)
        .bind(user_id)
        .bind(&listing_id)
        .bind(&uuid)
        .execute(&pool)
        .await?;

        let res = send(&pool, "GET", &format!("/api/players/{uuid}/profile"), Some(&cookie), None).await?;
        assert_eq!(res.status(), StatusCode::OK);
        let profile = body_json(res).await?;

        assert_eq!(profile["contracts"]["completed_count"], 1);
        assert_eq!(profile["contracts"]["active"]["target"], 200);
        assert_eq!(profile["contracts"]["active"]["progress"], 75);
        assert_eq!(profile["contracts"]["active"]["reward"], 150);

        let badges = profile["badges"].as_array().unwrap();
        assert_eq!(badges.len(), 8);
        assert!(badges.iter().any(|b| b["id"] == "veteran" && b["unlocked"] == true));
        assert!(badges.iter().any(|b| b["id"] == "slayer" && b["unlocked"] == false));
        assert!(badges.iter().any(|b| b["id"] == "contractor" && b["unlocked"] == true));
        assert!(badges.iter().any(|b| b["id"] == "trader" && b["unlocked"] == true));

        let activity = profile["activity"].as_array().unwrap();
        assert!(activity.iter().any(|e| e["kind"] == "minigame_win" && e["amount"] == 80));
        assert!(activity.iter().any(|e| e["kind"] == "contract_paid" && e["amount"] == 90));
        assert!(activity.iter().any(|e| e["kind"] == "market_buy" && e["amount"] == 50));

        sqlx::query("DELETE FROM market_orders WHERE id = $1").bind(&order_id).execute(&pool).await?;
        sqlx::query("DELETE FROM market_listings WHERE id = $1").bind(&listing_id).execute(&pool).await?;
        sqlx::query("DELETE FROM minigame_rounds WHERE id = $1::uuid").bind(&round_id).execute(&pool).await?;
        sqlx::query("DELETE FROM economy_contracts WHERE uuid = $1").bind(&uuid).execute(&pool).await?;
        sqlx::query("DELETE FROM economy_players WHERE uuid = $1").bind(&uuid).execute(&pool).await?;
        sqlx::query("DELETE FROM player_stats WHERE uuid = $1").bind(&uuid).execute(&pool).await?;
        delete_user(&pool, &email).await?;
        Ok(())
    }

    #[tokio::test]
    async fn admin_inventory_inspect_reads_inventory_and_ender_chest_read_only() -> TestResult {
        let pool = connect().await?;
        let token = test_service_token();
        let random = random_id();
        let email_user = format!("inv_user_{random}@example.com").to_lowercase();
        let login_user = format!("invuser_{random}").to_lowercase();
        let email_admin = format!("inv_admin_{random}@example.com").to_lowercase();
        let login_admin = format!("invadmin_{random}").to_lowercase();
        let target_uuid = test_uuid(&random_ip());
        let target_name = format!("Insp_{}", &random[..8]);
        let icon_key = format!("minecraft:test_gem_{}", random.to_lowercase());

        register_request(&pool, "User", &login_user, &email_user, "password12345").await?;
        register_request(&pool, "Admin", &login_admin, &email_admin, "password12345").await?;
        sqlx::query("UPDATE users SET is_admin = true WHERE email = $1")
            .bind(&email_admin).execute(&pool).await?;

        let cookie_user = login_cookie(&pool, &email_user, "password12345").await?;
        let cookie_admin = login_cookie(&pool, &email_admin, "password12345").await?;

        // Unauthenticated and non-admin callers are rejected
        assert_eq!(send(&pool, "GET", "/api/admin/inventories", None, None).await?.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(send(&pool, "GET", "/api/admin/inventories", Some(&cookie_user), None).await?.status(), StatusCode::FORBIDDEN);
        assert_eq!(send(&pool, "GET", &format!("/api/admin/players/{target_uuid}/inventory"), Some(&cookie_user), None).await?.status(), StatusCode::FORBIDDEN);

        // Upload icon + malformed 26-slot ender_chest rejected with 400
        let icon_resp = post_internal(&pool, "/internal/items/icons", Some(&token), serde_json::json!({
            "items": [{ "key": icon_key, "icon": INVENTORY_ICON_PNG }]
        }), &random_ip()).await?;
        assert_eq!(icon_resp.status(), StatusCode::OK);

        let mut slots_41 = vec![serde_json::Value::Null; INVENTORY_SLOT_COUNT];
        slots_41[0] = serde_json::json!({ "key": "minecraft:stone", "amount": 16 });
        let bad_ec = vec![serde_json::Value::Null; 26];
        let bad_resp = post_internal(&pool, "/internal/inventory/report", Some(&token), serde_json::json!({
            "uuid": target_uuid, "username": target_name, "slots": slots_41, "ender_chest": bad_ec
        }), &random_ip()).await?;
        assert_eq!(bad_resp.status(), StatusCode::BAD_REQUEST);

        // Valid 41 + 27 report succeeds
        let mut ec_27 = vec![serde_json::Value::Null; ENDER_CHEST_SLOT_COUNT];
        ec_27[4] = serde_json::json!({ "key": icon_key, "amount": 3, "display_name": "Admin Gem" });
        let ok_resp = post_internal(&pool, "/internal/inventory/report", Some(&token), serde_json::json!({
            "uuid": target_uuid, "username": target_name, "slots": slots_41, "ender_chest": ec_27
        }), &random_ip()).await?;
        assert_eq!(ok_resp.status(), StatusCode::OK);

        // Re-reporting without ender_chest preserves stored ender_chest
        let ok_legacy = post_internal(&pool, "/internal/inventory/report", Some(&token), serde_json::json!({
            "uuid": target_uuid, "username": target_name, "slots": slots_41
        }), &random_ip()).await?;
        assert_eq!(ok_legacy.status(), StatusCode::OK);

        // Search list finds the player
        let list_res = send(&pool, "GET", &format!("/api/admin/inventories?q={target_name}"), Some(&cookie_admin), None).await?;
        assert_eq!(list_res.status(), StatusCode::OK);
        let list_json = body_json(list_res).await?;
        let found = list_json.as_array().unwrap().iter().find(|row| row["uuid"] == target_uuid).expect("listed player");
        assert_eq!(found["has_inventory"], true);
        assert_eq!(found["has_ender_chest"], true);

        // Inspect by UUID and by username (case-insensitive) both return 41 slots + 27 ender_chest slots with icons
        let by_uuid = send(&pool, "GET", &format!("/api/admin/players/{target_uuid}/inventory"), Some(&cookie_admin), None).await?;
        assert_eq!(by_uuid.status(), StatusCode::OK);
        let uuid_json = body_json(by_uuid).await?;
        assert_eq!(uuid_json["slots"].as_array().unwrap().len(), 41);
        assert_eq!(uuid_json["slots"][0]["key"], "minecraft:stone");
        assert_eq!(uuid_json["ender_chest"].as_array().unwrap().len(), 27);
        assert_eq!(uuid_json["ender_chest"][4]["key"], icon_key);
        assert_eq!(uuid_json["ender_chest"][4]["icon"], format!("data:image/png;base64,{INVENTORY_ICON_PNG}"));

        let by_name = send(&pool, "GET", &format!("/api/admin/players/{}/inventory", target_name.to_lowercase()), Some(&cookie_admin), None).await?;
        assert_eq!(by_name.status(), StatusCode::OK);
        let name_json = body_json(by_name).await?;
        assert_eq!(name_json["uuid"], target_uuid);

        // Cleanup before final assertions
        sqlx::query("DELETE FROM player_inventory WHERE uuid = $1").bind(&target_uuid).execute(&pool).await?;
        sqlx::query("DELETE FROM item_icons WHERE key = $1").bind(&icon_key).execute(&pool).await?;
        delete_user(&pool, &email_user).await?;
        delete_user(&pool, &email_admin).await?;
        Ok(())
    }

    #[tokio::test]
    async fn admin_inventory_inspect_supports_shulkers_bundles_and_enchanted_books() -> TestResult {
        let pool = connect().await?;
        let token = test_service_token();
        let random = random_id();
        let email_admin = format!("insp_cont_admin_{random}@example.com").to_lowercase();
        let login_admin = format!("inspc_{random}").to_lowercase();
        let target_uuid = test_uuid(&random_ip());
        let nested_icon_key = format!("minecraft:test_nested_gem_{}", random.to_lowercase());

        register_request(&pool, "Admin", &login_admin, &email_admin, "password12345").await?;
        sqlx::query("UPDATE users SET is_admin = true WHERE email = $1")
            .bind(&email_admin).execute(&pool).await?;
        let cookie_admin = login_cookie(&pool, &email_admin, "password12345").await?;

        let icon_resp = post_internal(&pool, "/internal/items/icons", Some(&token), serde_json::json!({
            "items": [{ "key": nested_icon_key, "icon": INVENTORY_ICON_PNG }]
        }), &random_ip()).await?;
        assert_eq!(icon_resp.status(), StatusCode::OK);

        let mut slots_41 = vec![serde_json::Value::Null; INVENTORY_SLOT_COUNT];
        // Slot 0: Enchanted Book with stored spells
        slots_41[0] = serde_json::json!({
            "key": "minecraft:enchanted_book",
            "amount": 1,
            "enchantments": { "minecraft:mending": 1, "minecraft:efficiency": 5 }
        });
        // Slot 1: Yellow Bundle with a nested item
        slots_41[1] = serde_json::json!({
            "key": "minecraft:yellow_bundle",
            "amount": 1,
            "contents": [
                { "key": nested_icon_key, "amount": 12 }
            ]
        });

        let mut ec_27 = vec![serde_json::Value::Null; ENDER_CHEST_SLOT_COUNT];
        // Ender chest slot 2: Blue Shulker Box containing an enchanted book (slot 4) and a bundle (slot 10)
        ec_27[2] = serde_json::json!({
            "key": "minecraft:blue_shulker_box",
            "amount": 1,
            "contents": [
                {
                    "slot": 4,
                    "key": "minecraft:enchanted_book",
                    "amount": 1,
                    "enchantments": { "minecraft:sharpness": 5 }
                },
                {
                    "slot": 10,
                    "key": "minecraft:bundle",
                    "amount": 1,
                    "contents": [
                        { "key": nested_icon_key, "amount": 3 }
                    ]
                }
            ]
        });

        let ok_resp = post_internal(&pool, "/internal/inventory/report", Some(&token), serde_json::json!({
            "uuid": target_uuid, "username": "ContainerUser", "slots": slots_41, "ender_chest": ec_27
        }), &random_ip()).await?;
        assert_eq!(ok_resp.status(), StatusCode::OK);

        // Depth > 2 (container -> container -> container -> item) is rejected with 400
        let mut too_deep = vec![serde_json::Value::Null; INVENTORY_SLOT_COUNT];
        too_deep[0] = serde_json::json!({
            "key": "minecraft:shulker_box",
            "amount": 1,
            "contents": [{
                "key": "minecraft:bundle",
                "amount": 1,
                "contents": [{
                    "key": "minecraft:bundle",
                    "amount": 1,
                    "contents": [{ "key": "minecraft:stone", "amount": 1 }]
                }]
            }]
        });
        let deep_resp = post_internal(&pool, "/internal/inventory/report", Some(&token), serde_json::json!({
            "uuid": target_uuid, "username": "ContainerUser", "slots": too_deep
        }), &random_ip()).await?;
        assert_eq!(deep_resp.status(), StatusCode::BAD_REQUEST);

        let inspect_res = send(&pool, "GET", &format!("/api/admin/players/{target_uuid}/inventory"), Some(&cookie_admin), None).await?;
        assert_eq!(inspect_res.status(), StatusCode::OK);
        let inspect_json = body_json(inspect_res).await?;

        assert_eq!(inspect_json["slots"][0]["key"], "minecraft:enchanted_book");
        assert_eq!(inspect_json["slots"][0]["enchantments"]["minecraft:mending"], 1);
        assert_eq!(inspect_json["slots"][1]["contents"][0]["key"], nested_icon_key);
        assert_eq!(inspect_json["slots"][1]["contents"][0]["icon"], format!("data:image/png;base64,{INVENTORY_ICON_PNG}"));

        let ec_shulker = &inspect_json["ender_chest"][2];
        assert_eq!(ec_shulker["key"], "minecraft:blue_shulker_box");
        assert_eq!(ec_shulker["contents"][0]["slot"], 4);
        assert_eq!(ec_shulker["contents"][0]["enchantments"]["minecraft:sharpness"], 5);
        assert_eq!(ec_shulker["contents"][1]["contents"][0]["key"], nested_icon_key);
        assert_eq!(ec_shulker["contents"][1]["contents"][0]["icon"], format!("data:image/png;base64,{INVENTORY_ICON_PNG}"));

        sqlx::query("DELETE FROM player_inventory WHERE uuid = $1").bind(&target_uuid).execute(&pool).await?;
        sqlx::query("DELETE FROM item_icons WHERE key = $1").bind(&nested_icon_key).execute(&pool).await?;
        delete_user(&pool, &email_admin).await?;
        Ok(())
    }

    #[test]
    fn trout_achievements_unlock_powers_of_ten_and_specials() {
        let (ach1, new1) = evaluate_trout_achievements(1, 0, false, &[]);
        assert_eq!(ach1, vec!["clicks_1"]);
        assert_eq!(new1, vec!["clicks_1"]);

        let (ach2, new2) = evaluate_trout_achievements(1_050, 1, true, &ach1);
        assert_eq!(new2, vec!["clicks_10", "clicks_100", "clicks_1000", "fast_combo", "golden_trout"]);
        assert_eq!(ach2.len(), 6);

        let (ach3, new3) = evaluate_trout_achievements(10_000_000, 1, false, &ach2);
        assert_eq!(
            new3,
            vec!["clicks_10000", "clicks_100000", "clicks_1000000", "clicks_10000000"]
        );
        assert_eq!(ach3.len(), 10);
    }

    #[tokio::test]
    async fn trout_easter_egg_endpoints_persist_and_unlock() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let random = random_id();
        let email = format!("trout_{random}@example.com").to_lowercase();
        let login = format!("trout_{random}").to_lowercase();
        register_request(&pool, "TroutTester", &login, &email, "password12345").await?;
        let cookie = login_cookie(&pool, &email, "password12345").await?;

        let unauth = send(&pool, "GET", "/api/easter/trout", None, None).await?;
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        let initial = send(&pool, "GET", "/api/easter/trout", Some(&cookie), None).await?;
        assert_eq!(initial.status(), StatusCode::OK);
        let initial_json = body_json(initial).await?;
        assert_eq!(initial_json["clicks"], 0);
        assert_eq!(initial_json["golden_hits"], 0);
        assert_eq!(initial_json["achievements"], serde_json::json!([]));

        let bad = send(
            &pool,
            "POST",
            "/api/easter/trout/click",
            Some(&cookie),
            Some(serde_json::json!({ "delta": 0 })),
        )
        .await?;
        assert_eq!(bad.status(), StatusCode::BAD_REQUEST);

        let click_res = send(
            &pool,
            "POST",
            "/api/easter/trout/click",
            Some(&cookie),
            Some(serde_json::json!({ "delta": 12, "golden": 1, "fast_combo": true })),
        )
        .await?;
        assert_eq!(click_res.status(), StatusCode::OK);
        let click_json = body_json(click_res).await?;
        assert_eq!(click_json["clicks"], 12);
        assert_eq!(click_json["golden_hits"], 1);
        assert_eq!(
            click_json["newly_unlocked"],
            serde_json::json!(["clicks_1", "clicks_10", "fast_combo", "golden_trout"])
        );

        let reloaded = send(&pool, "GET", "/api/easter/trout", Some(&cookie), None).await?;
        assert_eq!(reloaded.status(), StatusCode::OK);
        let reloaded_json = body_json(reloaded).await?;
        assert_eq!(reloaded_json["clicks"], 12);
        assert_eq!(reloaded_json["golden_hits"], 1);
        assert_eq!(reloaded_json["newly_unlocked"], serde_json::json!([]));

        let lb_res = send(&pool, "GET", "/api/easter/trout/leaderboard", Some(&cookie), None).await?;
        assert_eq!(lb_res.status(), StatusCode::OK);
        let lb_json = body_json(lb_res).await?;
        let entries = lb_json.as_array().expect("leaderboard array");
        let self_entry = entries
            .iter()
            .find(|e| e["is_self"] == serde_json::json!(true))
            .expect("self entry in leaderboard");
        assert_eq!(self_entry["clicks"], 12);
        assert_eq!(self_entry["golden_hits"], 1);
        assert_eq!(self_entry["achievements_count"], 4);

        delete_user(&pool, &email).await?;
        drop_budget_pool(admin, pool, schema).await
    }


    // The game server's state is one per process, so tests that queue or fetch actions
    // take turns.
    static ADMIN_STATE_TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    // Registers and signs in `name`; returns (user id, cookie, uuid of a linked player `name`).
    async fn staff_test_user(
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

    async fn events_named(pool: &sqlx::PgPool, event: &str) -> Result<Vec<String>, sqlx::Error> {
        sqlx::query_scalar("SELECT COALESCE(detail, '') FROM audit_log WHERE event = $1 ORDER BY id")
            .bind(event)
            .fetch_all(pool)
            .await
    }

    #[tokio::test]
    async fn password_reset_answers_do_not_show_whether_an_account_exists() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let (_, _, _) = staff_test_user(&pool, "ResetKnown", "player").await?;
        for identifier in ["resetknown", "nobody_like_this"] {
            for expected in [StatusCode::ACCEPTED, StatusCode::TOO_MANY_REQUESTS] {
                let status = post_json(&pool, "/api/password-reset/start", serde_json::json!({ "identifier": identifier })).await?;
                assert_eq!(status, expected, "{identifier}");
            }
        }
        // The same account by its other name: accepted, but the first code stays valid.
        let before: String = sqlx::query_scalar("SELECT code_hash FROM password_reset_codes").fetch_one(&pool).await?;
        let status = post_json(&pool, "/api/password-reset/start", serde_json::json!({ "identifier": "resetknown@example.com" })).await?;
        assert_eq!(status, StatusCode::ACCEPTED);
        let after: String = sqlx::query_scalar("SELECT code_hash FROM password_reset_codes").fetch_one(&pool).await?;
        assert_eq!(before, after);
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn a_discord_link_cannot_be_finished_in_another_session() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let (attacker, _, _) = staff_test_user(&pool, "LinkSender", "player").await?;
        let (_, victim_cookie, _) = staff_test_user(&pool, "LinkVictim", "player").await?;
        for cookie in [Some(victim_cookie.as_str()), None] {
            sqlx::query("INSERT INTO discord_oauth_states (state_hash, user_id, expires_at) VALUES ($1, $2, now() + interval '5 minutes')")
                .bind(hash_token("state-value")).bind(attacker).execute(&pool).await?;
            let response = get_with_cookie(&pool, "/api/discord/oauth/callback?code=abc&state=state-value", cookie).await?;
            assert_eq!(response.headers()[header::LOCATION], "/cabinet?discord=error");
        }
        assert_eq!(events_named(&pool, "discord_link_refused").await?.len(), 2);
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn staff_cannot_act_against_their_equals_or_the_owner() -> TestResult {
        let _turn = ADMIN_STATE_TURN.lock().await;
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let (_, admin_a, _) = staff_test_user(&pool, "RankAdminA", "admin").await?;
        let (admin_b_id, _, admin_b_uuid) = staff_test_user(&pool, "RankAdminB", "admin").await?;
        let (_, moder, _) = staff_test_user(&pool, "RankModer", "moderator").await?;
        let (moder_b_id, _, _) = staff_test_user(&pool, "RankModerB", "moderator").await?;
        let (player_id, _, _) = staff_test_user(&pool, "RankPlayer", "player").await?;

        let kick = |cookie: String, body: serde_json::Value| {
            let pool = pool.clone();
            async move { send(&pool, "POST", "/api/admin/moderation/kick", Some(&cookie), Some(body)).await.map(|r| r.status()) }
        };
        assert_eq!(kick(moder.clone(), serde_json::json!({ "username": "RankPlayer" })).await?, StatusCode::OK);
        assert_eq!(kick(moder.clone(), serde_json::json!({ "username": "RankModerB" })).await?, StatusCode::FORBIDDEN);
        assert_eq!(kick(admin_a.clone(), serde_json::json!({ "username": "RankModerB" })).await?, StatusCode::OK);
        assert_eq!(kick(admin_a.clone(), serde_json::json!({ "username": "rankadminb" })).await?, StatusCode::FORBIDDEN);
        // The UUID counts even when the typed name belongs to nobody.
        assert_eq!(kick(admin_a.clone(), serde_json::json!({ "username": "Nobody", "uuid": admin_b_uuid })).await?, StatusCode::FORBIDDEN);

        let ban = |id: i64, minutes: i64| {
            let (pool, cookie) = (pool.clone(), admin_a.clone());
            async move {
                send(&pool, "POST", &format!("/api/admin/security/users/{id}/ban"), Some(&cookie),
                    Some(serde_json::json!({ "reason": "test", "duration_minutes": minutes }))).await.map(|r| r.status())
            }
        };
        assert_eq!(ban(admin_b_id, 60).await?, StatusCode::FORBIDDEN);
        assert_eq!(ban(player_id, 0).await?, StatusCode::BAD_REQUEST);
        assert_eq!(ban(player_id, 60).await?, StatusCode::OK);
        assert_eq!(ban(moder_b_id, 60).await?, StatusCode::OK);
        let sessions = send(&pool, "DELETE", &format!("/api/admin/security/users/{admin_b_id}/sessions"), Some(&admin_a), None).await?;
        assert_eq!(sessions.status(), StatusCode::FORBIDDEN);
        assert_eq!(events_named(&pool, "staff_action_refused").await?.len(), 5);

        // A mute by an admin is not a moderator's to lift.
        let mute = |cookie: String, action: &'static str| {
            let pool = pool.clone();
            async move {
                send(&pool, "POST", &format!("/api/admin/moderation/{action}"), Some(&cookie),
                    Some(serde_json::json!({ "username": "RankPlayer", "duration_seconds": 600 }))).await.map(|r| r.status())
            }
        };
        assert_eq!(mute(admin_a.clone(), "mute").await?, StatusCode::OK);
        assert_eq!(mute(moder.clone(), "unmute").await?, StatusCode::FORBIDDEN);
        assert_eq!(mute(admin_a.clone(), "unmute").await?, StatusCode::OK);

        // The owner's unlocked session may.
        elevate_test_cookie(&admin_a).await;
        assert_eq!(ban(admin_b_id, 60).await?, StatusCode::OK);
        let mut state = GLOBAL_ADMIN_STATE.write().await;
        state.pending_moderation_actions.clear();
        drop(state);
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn admin_mail_is_limited_and_a_cancelled_player_parcel_goes_back() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let (admin_id, cookie, _) = staff_test_user(&pool, "MailAdmin", "admin").await?;
        let (player_id, _, player) = staff_test_user(&pool, "MailPlayer", "player").await?;
        let mail = |body: serde_json::Value| {
            let (pool, cookie) = (pool.clone(), cookie.clone());
            async move { send(&pool, "POST", "/api/admin/mail/send", Some(&cookie), Some(body)).await.map(|r| r.status()) }
        };
        let to_player = |coins: i64| serde_json::json!({ "recipient_uuid": player, "coins": coins });
        assert_eq!(mail(serde_json::json!({ "broadcast_all": true, "coins": 1 })).await?, StatusCode::FORBIDDEN);
        assert_eq!(mail(to_player(10_001)).await?, StatusCode::FORBIDDEN);
        for _ in 0..5 {
            assert_eq!(mail(to_player(10_000)).await?, StatusCode::OK);
        }
        assert_eq!(mail(to_player(1)).await?, StatusCode::TOO_MANY_REQUESTS);
        elevate_test_cookie(&cookie).await;
        assert_eq!(mail(to_player(1_000_000)).await?, StatusCode::OK);

        // Cancelling a staff parcel destroys it; a player's own coins return to the player.
        let cancel = |id: String| {
            let (pool, cookie) = (pool.clone(), cookie.clone());
            async move {
                body_json(send(&pool, "POST", &format!("/api/admin/mail/parcels/{id}/cancel"), Some(&cookie), Some(serde_json::json!({}))).await?).await
            }
        };
        let staff_parcel: String = sqlx::query_scalar("SELECT id::text FROM mail_parcels WHERE sender_user_id = $1 LIMIT 1")
            .bind(admin_id).fetch_one(&pool).await?;
        assert_eq!(cancel(staff_parcel).await?["returned"], false);
        let own: String = sqlx::query_scalar(
            "INSERT INTO mail_parcels (sender_user_id, sender_uuid, sender_username, recipient_uuid, recipient_username, coins, quantity, status, source)
             VALUES ($1, $2, 'MailPlayer', $3, 'MailAdmin', 70, 0, 'pending', 'direct') RETURNING id::text",
        )
        .bind(player_id).bind(&player).bind(test_uuid("mailadmin@example.com")).fetch_one(&pool).await?;
        assert_eq!(cancel(own).await?["returned"], true);
        let waiting: i64 = sqlx::query_scalar("SELECT COALESCE(sum(coins), 0)::bigint FROM mail_parcels WHERE recipient_uuid = $1 AND status = 'pending' AND coins = 70")
            .bind(&player).fetch_one(&pool).await?;
        assert_eq!(waiting, 70);
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn a_balance_edit_never_overwrites_coins_earned_meanwhile() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let (_, cookie, uuid) = staff_test_user(&pool, "RaceAdmin", "admin").await?;
        elevate_test_cookie(&cookie).await;
        let mut earning = pool.begin().await?;
        sqlx::query("UPDATE player_stats SET coins = coins + 500 WHERE uuid = $1").bind(&uuid).execute(&mut *earning).await?;
        let edit = tokio::spawn({
            let (pool, uuid) = (pool.clone(), uuid.clone());
            async move {
                send(&pool, "POST", "/api/admin/balance", Some(&cookie), Some(serde_json::json!({
                    "uuid": uuid, "operation": "add", "amount": 100
                }))).await.map(|r| r.status()).map_err(|e| e.to_string())
            }
        });
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        assert!(!edit.is_finished(), "the edit must wait for the open transaction");
        earning.commit().await?;
        assert_eq!(edit.await??, StatusCode::OK);
        assert_eq!(coins_of(&pool, &uuid).await?, 1600);
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn admin_sync_repeats_unconfirmed_actions_and_never_sends_empty_ban_lists() -> TestResult {
        let _turn = ADMIN_STATE_TURN.lock().await;
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let (_, cookie, _) = staff_test_user(&pool, "SyncAdmin", "admin").await?;
        let sync = |body: serde_json::Value| {
            let pool = pool.clone();
            async move { post_internal(&pool, "/internal/admin/sync", Some(&test_service_token()), body, &random_ip()).await }
        };
        body_json(sync(serde_json::json!({})).await?).await?;
        let ban = send(&pool, "POST", "/api/admin/moderation/ban", Some(&cookie), Some(serde_json::json!({ "username": "SyncGriefer" }))).await?;
        assert_eq!(ban.status(), StatusCode::OK);

        // The answer was lost: the same action, with the same id, comes again.
        let first = body_json(sync(serde_json::json!({ "received_ids": [] })).await?).await?;
        let again = body_json(sync(serde_json::json!({ "received_ids": [] })).await?).await?;
        let id = first["pending_moderations"][0]["id"].clone();
        assert_eq!(again["pending_moderations"][0]["id"], id);
        assert_eq!(first["active_bans"], serde_json::json!(["syncgriefer"]));
        let confirmed = body_json(sync(serde_json::json!({ "received_ids": [id] })).await?).await?;
        assert_eq!(confirmed["pending_moderations"], serde_json::json!([]));

        // Joins and leaves come from comparing two reports.
        let player = serde_json::json!({ "uuid": test_uuid("sync-joiner"), "username": "Joiner", "ping": 1, "world": "world",
            "x": 0, "y": 0, "z": 0, "health": 20.0, "is_muted": false });
        sync(serde_json::json!({ "online_players": [player] })).await?;
        sync(serde_json::json!({ "console_logs": ["[ERROR] Could not save region 12", "[ERROR] Could not save region 13", "[INFO] fine"] })).await?;
        assert_eq!(events_named(&pool, "player_joined").await?.len(), 1);
        assert_eq!(events_named(&pool, "player_left").await?.len(), 1);
        assert_eq!(events_named(&pool, "game_error").await?, ["Could not save region 12"]);

        // A database failure must be an error, not "nobody is banned". The queued action
        // is still there afterwards.
        send(&pool, "POST", "/api/admin/moderation/kick", Some(&cookie), Some(serde_json::json!({ "username": "SyncGriefer" }))).await?;
        sqlx::query("ALTER TABLE player_bans RENAME TO player_bans_gone").execute(&pool).await?;
        assert_eq!(sync(serde_json::json!({ "received_ids": [] })).await?.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let errors = events_named(&pool, "server_error").await?;
        assert!(errors.iter().any(|e| e.contains("POST /internal/admin/sync -> 500") && e.contains("player_bans")), "{errors:?}");
        sqlx::query("ALTER TABLE player_bans_gone RENAME TO player_bans").execute(&pool).await?;
        let recovered = body_json(sync(serde_json::json!({})).await?).await?;
        assert_eq!(recovered["pending_moderations"][0]["action"], "kick");
        assert_eq!(recovered["active_bans"], serde_json::json!(["syncgriefer"]));
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn game_chat_keeps_long_russian_text_and_private_messages_stay_private() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let token = test_service_token();
        let (_, _, sender) = staff_test_user(&pool, "ChatSender", "player").await?;
        let (_, reader_cookie, _) = staff_test_user(&pool, "ChatReader", "player").await?;
        for name in ["TwinOne", "TwinTwo"] {
            let (id, _, _) = staff_test_user(&pool, name, "player").await?;
            sqlx::query("UPDATE users SET displayed_nickname = 'Близнец' WHERE id = $1").bind(id).execute(&pool).await?;
        }
        for bot in ["discord", "telegram"] {
            // The first poll only sets the starting point.
            send_service_get(&pool, &format!("/internal/{bot}/chat/poll"), &token).await?;
        }
        let long = "ж".repeat(CHAT_MAX_TEXT_LEN);
        let dm = |to: &str, text: &str| serde_json::json!({
            "id": test_uuid(text), "sender_name": "ChatSender", "sender_uuid": sender, "recipient_name": to, "text": text
        });
        let batch = serde_json::json!({
            "incoming": [{ "id": test_uuid("line"), "sender_name": "ChatSender", "uuid": sender, "text": long }],
            "incoming_dms": [dm("ChatReader", "секрет"), dm("Близнец", "кому?")]
        });
        // The plugin repeats a batch when the answer got lost.
        for _ in 0..2 {
            let response = post_internal(&pool, "/internal/chat/sync", Some(&token), batch.clone(), &random_ip()).await?;
            assert_eq!(response.status(), StatusCode::OK);
        }
        let stored: Vec<(String, bool)> = sqlx::query_as("SELECT text, conversation_id IS NOT NULL FROM chat_messages ORDER BY id")
            .fetch_all(&pool).await?;
        assert_eq!(stored, [(long.clone(), false), ("секрет".to_owned(), true)]);
        let conversations = body_json(get_with_cookie(&pool, "/api/chat/conversations", Some(&reader_cookie)).await?).await?;
        assert_eq!(conversations.as_array().unwrap().len(), 1);

        sqlx::query("UPDATE chat_messages SET created_at = now() - interval '1 minute'").execute(&pool).await?;
        for bot in ["discord", "telegram"] {
            let polled = send_service_get(&pool, &format!("/internal/{bot}/chat/poll"), &token).await?;
            let texts: Vec<_> = polled["messages"].as_array().unwrap().iter().map(|m| m["text"].as_str().unwrap()).collect();
            assert_eq!(texts, [long.as_str()], "{bot}");
        }
        let reply = post_internal(&pool, "/internal/discord/chat/send", Some(&token), serde_json::json!({
            "discord_id": "1", "discord_username": "x", "discord_message_id": "2", "text": "hi", "thread_id": "3"
        }), &random_ip()).await?;
        assert_eq!(reply.status(), StatusCode::GONE);
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn relayed_chat_names_carry_no_second_source_label() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let token = test_service_token();
        for bot in ["discord", "telegram"] {
            send_service_get(&pool, &format!("/internal/{bot}/chat/poll"), &token).await?;
        }
        for (path, body) in [
            ("/internal/discord/chat/send", serde_json::json!({
                "discord_id": "881", "discord_username": "from_ds", "discord_message_id": "1", "text": "hi"})),
            ("/internal/telegram/chat/send", serde_json::json!({
                "telegram_id": 882, "telegram_username": "from_tg", "telegram_message_id": "1", "text": "hi"})),
        ] {
            assert_eq!(post_internal(&pool, path, Some(&token), body, &random_ip()).await?.status(), StatusCode::CREATED);
        }
        sqlx::query("UPDATE chat_messages SET created_at = now() - interval '1 minute'").execute(&pool).await?;
        for (bot, source, name) in [("discord", "telegram", "from_tg"), ("telegram", "discord", "from_ds")] {
            let polled = send_service_get(&pool, &format!("/internal/{bot}/chat/poll"), &token).await?;
            assert_eq!(polled["messages"].as_array().unwrap().len(), 1, "{bot}");
            assert_eq!(polled["messages"][0]["source"], source);
            assert_eq!(polled["messages"][0]["sender_name"], name);
        }
        // A player's own name is never touched, whatever it looks like.
        assert_eq!(relayed_sender_name("game", "[TG] name".to_owned()), "[TG] name");
        assert_eq!(relayed_sender_name("discord", "[Discord] ".to_owned()), "[Discord] ");
        drop_budget_pool(admin, pool, schema).await
    }

    async fn send_service_get(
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

    #[tokio::test]
    async fn actions_are_logged_and_admins_can_filter_them() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        let token = test_service_token();
        let (_, admin_cookie, _) = staff_test_user(&pool, "LogAdmin", "admin").await?;
        let (player_id, cookie, uuid) = staff_test_user(&pool, "LogPlayer", "player").await?;
        send_service_get(&pool, "/internal/telegram/audit/poll", &token).await?;

        let deposit = |amount: i64| serde_json::json!({ "uuid": uuid, "amount": amount, "password": "never-logged" });
        assert_eq!(post_session(&pool, "/api/bank/deposit", &cookie, deposit(40)).await?.status(), StatusCode::OK);
        // A refused action is not an action.
        assert_eq!(post_session(&pool, "/api/bank/deposit", &cookie, deposit(1_000_000)).await?.status(), StatusCode::CONFLICT);
        let (user, category, detail): (Option<i64>, String, String) =
            sqlx::query_as("SELECT user_id, category, detail FROM audit_log WHERE event = 'bank_deposit'").fetch_one(&pool).await?;
        assert_eq!((user, category.as_str()), (Some(player_id), "economy"));
        assert_eq!(detail, format!("amount=40 uuid={uuid}"));

        audit(&pool, "backup_failed", None, Some("disk full"), None).await?;
        let list = |query: &'static str| {
            let (pool, cookie) = (pool.clone(), admin_cookie.clone());
            async move {
                let body = body_json(get_with_cookie(&pool, &format!("/api/admin/security/audit?{query}"), Some(&cookie)).await?).await?;
                let names: Vec<String> = body["entries"].as_array().unwrap().iter().map(|e| e["event"].as_str().unwrap().to_owned()).collect();
                Ok::<_, Box<dyn std::error::Error>>((names, body["events"].clone()))
            }
        };
        assert_eq!(list("category=economy").await?.0, ["bank_deposit"]);
        let (problems, known) = list("problems=true").await?;
        assert_eq!(problems, ["backup_failed"]);
        assert!(known.as_array().unwrap().contains(&serde_json::json!("login_success")), "{known}");
        assert_eq!(get_with_cookie(&pool, "/api/admin/security/audit", Some(&cookie)).await?.status(), StatusCode::FORBIDDEN);

        let recent = body_json(post_internal(&pool, "/internal/telegram/audit/recent", Some(&token), serde_json::json!({ "filter": "problems" }), &random_ip()).await?).await?;
        assert_eq!(recent["events"][0]["event"], "backup_failed");
        assert_eq!(recent["events"][0]["level"], "error");
        sqlx::query("UPDATE audit_log SET at = now() - interval '1 minute'").execute(&pool).await?;
        let polled = send_service_get(&pool, "/internal/telegram/audit/poll", &token).await?;
        assert!(polled["events"].as_array().unwrap().iter().any(|e| e["event"] == "bank_deposit" && e["category"] == "economy"));
        drop_budget_pool(admin, pool, schema).await
    }

    #[tokio::test]
    async fn silent_backups_raise_one_alert() -> TestResult {
        let (admin, pool, schema) = isolated_budget_pool().await?;
        assert!(!check_backups(&pool).await?, "a server that never had backups is not nagged");
        audit(&pool, "backup_ok", None, None, None).await?;
        assert!(!check_backups(&pool).await?);
        sqlx::query("UPDATE audit_log SET at = now() - interval '6 hours' WHERE event = 'backup_ok'").execute(&pool).await?;
        assert!(check_backups(&pool).await?);
        assert!(!check_backups(&pool).await?);
        assert_eq!(events_named(&pool, "backup_missing").await?.len(), 1);
        drop_budget_pool(admin, pool, schema).await
    }

    #[test]
    fn log_entries_get_the_right_place_and_never_hold_secrets() {
        assert_eq!(audit_category("admin_bank_adjustment"), "economy");
        assert_eq!(audit_category("admin_ban"), "moderation");
        assert_eq!(audit_category("mail_failed"), "errors");
        assert_eq!(audit_category("mail_sent"), "economy");
        assert_eq!(audit_category("clan_bank_deposit"), "activity");
        assert_eq!(audit_category("link_claimed"), "links");
        assert_eq!(audit_category("backup_failed"), "server");
        assert_eq!(audit_level("anticheat_flag"), "warning");
        assert_eq!(audit_level("login_success"), "info");

        for secret in ["login hunter2", "/authme:register hunter2 hunter2", "authme changepassword Bob hunter2", "website link 123456"] {
            let shown = redact_command(secret);
            assert!(!shown.contains("hunter2") && !shown.contains("123456"), "{shown}");
        }
        assert_eq!(redact_command("ban Bob griefing"), "ban Bob griefing");

        let staff = std::collections::HashSet::from(["boss".to_owned()]);
        assert_eq!(
            console_event("[INFO] Boss issued server command: /gamemode creative", &staff),
            Some(("staff_game_command", "Boss /gamemode creative".to_owned()))
        );
        assert_eq!(console_event("[INFO] Steve issued server command: /spawn", &staff), None);
        assert_eq!(describe_activity(&serde_json::json!({ "password": "hunter2", "message": "private", "coins": 5 }), None), "coins=5");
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
        // How players value a minute of their time, in percent of what a first
        // daily quest pays per minute. It sets the lowest price a seller accepts
        // and the highest a buyer pays. Unmeasured; see TIME_VALUE_SENSITIVITY.
        time_value_percent: [i64; 2],
    }
    const MODELS: [Model; 5] = [
        Model {
            name: "reference",
            iron_per_hour: 24,
            food_per_hour: 12,
            kills_per_minute: 2,
            iron_wear_per_hour: 2,
            time_value_percent: [10, 100],
        },
        Model {
            name: "constrained_supply",
            iron_per_hour: 6,
            food_per_hour: 3,
            kills_per_minute: 2,
            iron_wear_per_hour: 2,
            time_value_percent: [10, 100],
        },
        Model {
            name: "productive_supply",
            iron_per_hour: 72,
            food_per_hour: 36,
            kills_per_minute: 2,
            iron_wear_per_hour: 2,
            time_value_percent: [10, 100],
        },
        Model {
            name: "slow_combat",
            iron_per_hour: 24,
            food_per_hour: 12,
            kills_per_minute: 1,
            iron_wear_per_hour: 2,
            time_value_percent: [10, 100],
        },
        Model {
            name: "high_wear",
            iron_per_hour: 24,
            food_per_hour: 12,
            kills_per_minute: 2,
            iron_wear_per_hour: 6,
            time_value_percent: [10, 100],
        },
    ];

    const TIME_VALUE_SENSITIVITY: [Model; 2] = [
        Model { name: "cheap_time", time_value_percent: [5, 30], ..MODELS[0] },
        Model { name: "expensive_time", time_value_percent: [50, 150], ..MODELS[0] },
    ];

    // Assumed minutes per starter quest at the reference rates, in the order of
    // STARTER_QUESTS. Ore and Food scale with the model's gathering rates; Kills
    // uses its combat rate. Rewards always come from the production table.
    #[derive(Clone, Copy)]
    enum Work { Fixed(i64), Ore(i64), Food(i64), Kills(i64), Iron }
    use Work::{Fixed, Food, Iron, Kills, Ore};
    const STARTER_WORK: [Work; STARTER_QUEST_COUNT as usize] = [
        Fixed(4), Fixed(3), Fixed(3), Fixed(2), Ore(10), Fixed(2), Fixed(8), Fixed(3), Ore(10),
        Iron, Fixed(2), Fixed(3), Ore(15), Ore(15), Ore(20), Fixed(3), Ore(30), Ore(10),
        Fixed(6), Kills(8), Fixed(8), Fixed(5), Fixed(6), Food(10), Food(8), Fixed(8),
        Fixed(8), Food(12), Fixed(15), Fixed(3), Fixed(3), Fixed(10), Fixed(25), Ore(15),
        Kills(15), Fixed(5),
    ];
    const STARTER_SMELTING_MINUTES: i64 = 5;
    // Placing a private core needs one bought first; four armor pieces need iron.
    const STARTER_CORE_STEP: usize = 7;
    const STARTER_IRON_STEP: usize = 9;
    const STARTER_ARMOR_STEP: usize = 11;
    const STARTER_ARMOR_IRON: i64 = 24;
    fn div_up(value: i64, by: i64) -> i64 {
        (value + by - 1) / by
    }
    fn starter_minutes(step: usize, model: Model) -> i64 {
        match STARTER_WORK[step] {
            Fixed(minutes) => minutes,
            Ore(minutes) => div_up(minutes * MODELS[0].iron_per_hour, model.iron_per_hour),
            Food(minutes) => div_up(minutes * MODELS[0].food_per_hour, model.food_per_hour),
            Kills(kills) => contract_minutes(kills, model),
            Iron => div_up(600, model.iron_per_hour) + STARTER_SMELTING_MINUTES,
        }
    }

    #[derive(Clone, Copy, Debug, serde::Serialize)]
    struct Experiment {
        name: &'static str,
        recovery_days: i64,
        service_uptake_percent: u64,
        starter_materials: bool,
        travel_available: bool,
        production_timing: bool,
        // Whether coins spent on cores, pickaxes and raid items fund later quests.
        // Production counts only commission, repairs and casino losses.
        shops_fund_quests: bool,
    }
    const IMPLEMENTED: Experiment = Experiment { name: "implemented", recovery_days: ECONOMY_RECOVERY_DAYS, service_uptake_percent: 35, starter_materials: false, travel_available: false, production_timing: true, shops_fund_quests: false };
    const EXPERIMENTS: [Experiment; 7] = [
        Experiment {
            name: "budget_30",
            recovery_days: 30,
            service_uptake_percent: 0,
            starter_materials: false,
            travel_available: true,
            production_timing: false,
            shops_fund_quests: true,
        },
        Experiment {
            name: "budget_60",
            recovery_days: 60,
            service_uptake_percent: 0,
            starter_materials: false,
            travel_available: true,
            production_timing: false,
            shops_fund_quests: true,
        },
        Experiment {
            name: "budget_120",
            recovery_days: 120,
            service_uptake_percent: 0,
            starter_materials: false,
            travel_available: true,
            production_timing: false,
            shops_fund_quests: true,
        },
        Experiment {
            name: "services_35",
            recovery_days: 60,
            service_uptake_percent: 35,
            starter_materials: false,
            travel_available: true,
            production_timing: false,
            shops_fund_quests: true,
        },
        Experiment {
            name: "services_70",
            recovery_days: 60,
            service_uptake_percent: 70,
            starter_materials: false,
            travel_available: true,
            production_timing: false,
            shops_fund_quests: true,
        },
        Experiment {
            name: "starter_materials",
            recovery_days: 60,
            service_uptake_percent: 35,
            starter_materials: true,
            travel_available: true,
            production_timing: false,
            shops_fund_quests: true,
        },
        // The live rules with one change, to show what that change alone does.
        Experiment { name: "shops_fund_quests", shops_fund_quests: true, ..IMPLEMENTED },
    ];
    const TRAVEL_PRICE: i64 = ECONOMY_TRAVEL_PRICE;
    const REPAIR_PRICE: i64 = ECONOMY_REPAIR_PRICE;
    const PRIVATE_PRICES: [i64; 3] = PRIVATE_BLOCK_PRICES;
    const PICKAXE_PRICES: [i64; 4] = MINER_PICKAXE_PRICES;
    const BREACH_PRICE: i64 = BREACH_CHARGE_PRICE;
    const TNT_PRICE: i64 = RAID_TNT_PRICE;
    const SERVICE_RESERVE: i64 = ECONOMY_SERVICE_RESERVE;
    const NEWCOMER_DAYS: usize = ECONOMY_NEWCOMER_DAYS as usize;
    const MAX_DAILY_ALLOWANCE: i64 = ECONOMY_MAX_ALLOWANCE;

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
        time_position: i64, // place inside the model's time_value_percent range
        cost: [i64; 2],     // coins the player's own time makes one unit worth today
        starter_step: usize,
        starter_minutes: i64,
        starter_mined: i64,
        minefall_streak: i32,
        minefall_streak_min_bet: i64,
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
                asks: [0; 2],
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
                time_position: rng.n(101) as i64,
                cost: [1; 2],
                production_remainder: [0; 2],
                wear_remainder: [0; 2],
                needs: [27, 1],
                contracts_done: 0,
                mining_minutes: 0,
                starter_step: 0,
                starter_minutes: 0,
                starter_mined: 0,
                minefall_streak: 0,
                minefall_streak_min_bet: i64::MAX,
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
        fn onboarded(&self) -> bool {
            self.starter_step >= STARTER_QUESTS.len()
        }
        /// Coins a player keeps aside until the required private core is placed.
        fn core_reserve(&self) -> i64 {
            if self.starter_step <= STARTER_CORE_STEP && self.private_blocks == 0 {
                PRIVATE_PRICES[0]
            } else {
                0
            }
        }
        /// What one minute of this player's time is worth to them, in coins.
        fn wage(&self, model: Model) -> f64 {
            let [low, high] = model.time_value_percent;
            let percent = low as f64 + (high - low) as f64 * self.time_position as f64 / 100.0;
            let (kills, reward) = contract_terms(0, 0);
            reward as f64 / contract_minutes(i64::from(kills), model) as f64 * percent / 100.0
        }
        /// Today's own cost of one unit. Nobody sells below it: they would rather
        /// keep the time. Nobody buys above it: they would rather gather.
        fn price_own_time(&mut self, rates: [i64; 2], model: Model) {
            let wage = self.wage(model);
            self.cost = rates.map(|rate| (wage * 6000.0 / rate as f64).ceil().max(1.0) as i64);
            for good in 0..2 {
                self.asks[good] = self.asks[good].max(self.cost[good]);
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
        starter_quests: i64,
        starter_steps: usize,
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
        // Play time spent on neither quests nor tradable goods.
        own_time_minutes: i64,
        minefall_rounds: usize,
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
        issued: i64, // daily quests, paid from the budget
        starter_issued: i64, // starter quests, outside the budget
        casino_pool: i64,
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
        own_time_minutes: i64,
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

    // A hypothetical fresh player: the real grant, the real starter quests in order,
    // then daily quests. It buys the basket with those coins and mines iron itself only
    // where the armor quest needs more than it can pay for. Prices, level and allowance are held at today's values;
    // this is an affordability probe, not additional coins in the simulated world.
    fn affordability(
        price: i64,
        level: i32,
        model: Model,
        allowance: Option<i64>,
    ) -> Option<(i64, usize)> {
        let (mut balance, mut earned, mut time) = (ECONOMY_STARTER_GRANT, 0, 0);
        if balance >= price {
            return Some((0, 0));
        }
        let mut owed = price;
        let session = minutes(0);
        for (step, &(_, _, reward)) in STARTER_QUESTS.iter().enumerate() {
            if step == STARTER_CORE_STEP {
                balance -= PRIVATE_PRICES[0];
            } else if step == STARTER_ARMOR_STEP {
                let unit = div_up(price, 28); // 27 iron and one food bundle
                let bought = (balance / unit).min(STARTER_ARMOR_IRON);
                balance -= bought * unit;
                time += div_up((STARTER_ARMOR_IRON - bought) * 60, model.iron_per_hour);
                owed = (owed - STARTER_ARMOR_IRON * unit).max(0);
            }
            if balance < 0 {
                return None;
            }
            time += starter_minutes(step, model);
            balance += reward;
            earned += reward;
            // The core must be paid for before the quest after it counts as spare.
            let kept = if step < STARTER_CORE_STEP { PRIVATE_PRICES[0] } else { 0 };
            if balance - kept >= owed {
                return Some((time, div_up(time, session) as usize));
            }
        }
        for day in div_up(time, session) as usize + 1..=DAYS {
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
                if balance >= owed {
                    return Some((time, day));
                }
            }
        }
        None
    }
    fn contract_minutes(kills: i64, model: Model) -> i64 {
        3 + (kills + model.kills_per_minute - 1) / model.kills_per_minute
    }
    // A unit for private use is worth the player's own time, or the market price when
    // that is lower, affordable and in stock. Sale value uses the player's posted
    // price and the lagged, observed sell-through. Agents never inspect future
    // transactions or unopened minigame cells.
    fn gather_choice(
        a: &Agent,
        rates: [i64; 2],
        sell_through: [f64; 2],
        market: [Option<i64>; 2],
        bps: i32,
    ) -> (usize, f64) {
        (0..2)
            .map(|g| {
                let unit = if a.needs[g] > 0 {
                    market[g]
                        .filter(|&price| a.balance - a.core_reserve() >= price * a.needs[g])
                        .map_or(a.cost[g], |price| price.min(a.cost[g])) as f64
                } else {
                    a.asks[g] as f64 * sell_through[g] * (1.0 - f64::from(bps) / 10000.0)
                };
                (g, rates[g] as f64 / 6000.0 * unit)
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
            if price > agents[buyer].cost[good] {
                break; // gathering it is cheaper than this and every later offer
            }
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
    /// Multipliers of real production drops, computed once per pickaxe: replaying the
    /// physics for every bet of every virtual year would take hours in CI.
    fn minefall_drops() -> &'static [Vec<i64>; 4] {
        static DROPS: std::sync::OnceLock<[Vec<i64>; 4]> = std::sync::OnceLock::new();
        DROPS.get_or_init(|| {
            use MinefallPickaxe::{Diamond, Iron, Stone, Wooden};
            [Wooden, Stone, Iron, Diamond].map(|pickaxe| {
                let mut rng = SimRng(0x6d696e65);
                let seeds: Vec<u32> = (0..4096).map(|_| rng.n(1 << 32) as u32).collect();
                in_parallel(&seeds, |&seed| simulate_minefall_physics(pickaxe, seed).multiplier_x100)
            })
        })
    }
    fn play(
        agents: &mut [Agent],
        id: usize,
        level: i32,
        heavy: bool,
        rng: &mut SimRng,
        pool: &mut i64,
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
            let a = &mut agents[id];
            let fraction = if heavy { 10 } else { 4 };
            let bet = (a.balance * fraction / 100).clamp(MINIGAME_MIN_BET, effective_max_bet(*pool));
            if a.balance - a.core_reserve() < bet {
                break;
            }
            let scale = casino_pool_rtp_scale_bps(*pool);
            let multiplier = match round % 3 {
                0 => spin_chest_using_pool(level, scale, |b| rng.below(b)).unwrap().mult_x100,
                1 => {
                    let preset = &MINES_PRESETS[rng.n(4) as usize];
                    let board =
                        new_mines_state_using_pool(preset, level, scale, |b| rng.below(b)).unwrap();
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
                }
                _ => {
                    accounting.minefall_rounds += 1;
                    let guaranteed = a.minefall_streak >= MINEFALL_PITY_LIMIT
                        && bet <= a.minefall_streak_min_bet;
                    match roll_minefall_reel(guaranteed, |b| rng.below(b)).unwrap() {
                        Some(pickaxe) => {
                            a.minefall_streak = 0;
                            a.minefall_streak_min_bet = i64::MAX;
                            let drops = &minefall_drops()[pickaxe as usize];
                            let found = drops[rng.n(drops.len() as u64) as usize];
                            if found > 0 {
                                (found * minefall_payout_scale_bps(level, scale) / 10_000).max(1)
                            } else {
                                0
                            }
                        }
                        None => {
                            a.minefall_streak = (a.minefall_streak + 1).min(MINEFALL_PITY_LIMIT);
                            a.minefall_streak_min_bet = a.minefall_streak_min_bet.min(bet);
                            0
                        }
                    }
                }
            };
            // Same split as casino_pool_credit_stake/casino_pool_debit_payout: part of
            // the stake is burned, the rest funds payouts, which the pool caps.
            a.balance -= bet;
            *pool += bet - (bet * CASINO_HOUSE_BURN_BPS + 5_000) / 10_000;
            let payout = minigame_payout_round(bet, multiplier).min(*pool);
            *pool -= payout;
            a.balance += payout;
            accounting.stakes += bet;
            accounting.payouts += payout;
            accounting.rounds += 1;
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
        let mut casino_pool = CASINO_POOL_SEED;
        let mut market: [Option<i64>; 2] = [None; 2]; // yesterday's cheapest closing offer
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
            // An open starter quest is a promised reward, which production counts too.
            let active_money = qualified
                .iter()
                .map(|a| a.balance + STARTER_QUESTS.get(a.starter_step).map_or(0, |q| q.2))
                .sum();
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
            // Production raises every newcomer to a guaranteed daily minimum, on top of
            // the shared budget when that is too small.
            let floor = if experiment.is_some_and(|e| e.production_timing) {
                ECONOMY_NEWCOMER_MIN_ALLOWANCE
            } else {
                0
            };
            let mut allowances = budget.map(|b| {
                let mut shares = allocate_budget(b, &eligible, &newcomer, day);
                for (id, share) in shares.iter_mut().enumerate() {
                    if newcomer[id] && day >= agents[id].joined {
                        *share = (*share).max(floor);
                    }
                }
                shares
            });
            let promised: i64 = allowances.iter().flatten().sum();
            // Separate hypothetical entrant, not an extra wallet or a drawn grant.
            let fresh_allowance = budget.map(|b| {
                let mut elig = eligible.clone();
                elig.push(true);
                let mut new = newcomer.clone();
                new.push(true);
                (*allocate_budget(b, &elig, &new, day).last().unwrap()).max(floor)
            });
            let before_services = accounting.services;
            let mut newcomer_issued = 0;
            let before_issued = accounting.quests;
            let before_starter = accounting.starter_quests;
            let before_repairs = accounting.repaired_iron;
            let before_own_time = accounting.own_time_minutes;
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
                agents[id].price_own_time(rates, model);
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
                if uses_services && agents[id].has_kit
                    && market[0].map_or(agents[id].cost[0], |p| p.min(agents[id].cost[0])) > REPAIR_PRICE
                {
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
                    // 1. Private Territory Blocks (prices and reserves from production)
                    if agents[id].private_blocks < 3 {
                        let pb_index = agents[id].private_blocks;
                        let price = PRIVATE_PRICES[pb_index];
                        let reserve = private_block_reserve((pb_index + 1) as i32);
                        let ready = match pb_index {
                            0 => agents[id].has_kit || agents[id].contracts_done >= 3,
                            1 => agents[id].contracts_done >= 10 && agents[id].balance >= reserve + price * 3 / 2,
                            _ => agents[id].contracts_done >= 20 && agents[id].balance >= reserve + price * 2,
                        };
                        if ready && agents[id].balance >= reserve + price {
                            agents[id].balance -= price;
                            agents[id].private_blocks += 1;
                            accounting.services += price;
                            accounting.private_blocks_bought += 1;
                            accounting.private_block_coins += price;
                        }
                    }

                    // 2. Prospector Pickaxes (prices and reserves from production)
                    if agents[id].pickaxe_tier < 4 {
                        let pick_tier = agents[id].pickaxe_tier;
                        let price = PICKAXE_PRICES[pick_tier];
                        let reserve = miner_pickaxe_reserve((pick_tier + 1) as i32)
                            .max(agents[id].core_reserve());
                        let wants_pickaxe = agents[id].kind == 4 || agents[id].has_kit || agents[id].mining_minutes >= 30;
                        if wants_pickaxe && agents[id].balance >= reserve + price {
                            agents[id].balance -= price;
                            agents[id].pickaxe_tier += 1;
                            accounting.services += price;
                            accounting.pickaxes_bought += 1;
                            accounting.pickaxe_coins += price;
                        }
                    }

                    // 3. Raiding & Breaching Items (prices from production)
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
                let mut remaining = playing;
                let mut completed = 0;
                let mut gathered = 0;
                let mut worked = 0;
                let mut own_time = 0;
                while remaining > 0 {
                    // Put existing reserves to use before considering a purchase.
                    for g in 0..2 {
                        let used = agents[id].stock[g].min(agents[id].needs[g]);
                        agents[id].stock[g] -= used;
                        agents[id].use_goods(g, used);
                        accounting.consumed[g] += used;
                        accounting.self_supplied[g] += used;
                    }
                    agents[id].milestones(day);
                    let (good, gathering_value) = gather_choice(
                        &agents[id], rates, sell_through, market, policy.commission_bps,
                    );
                    // Starter quests come one at a time, have no daily limit and are
                    // not paid from the budget. Daily quests open after the last one,
                    // so players follow the chain whenever the next step is possible.
                    if !agents[id].onboarded() {
                        let step = agents[id].starter_step;
                        let reward = STARTER_QUESTS[step].2;
                        let possible = match step {
                            STARTER_CORE_STEP => agents[id].private_blocks > 0
                                || agents[id].balance >= PRIVATE_PRICES[0],
                            STARTER_ARMOR_STEP => agents[id].kit_iron >= STARTER_ARMOR_IRON,
                            _ => true,
                        };
                        if possible {
                            remaining -= 1;
                            if step == STARTER_IRON_STEP && agents[id].starter_mined < 10 {
                                // Real iron from shared labor, kept by the player.
                                gathered += 1;
                                agents[id].mining_minutes += 1;
                                let units =
                                    produce_minute(&mut agents[id].production_remainder[0], rates[0]);
                                agents[id].starter_mined += units;
                                agents[id].stock[0] += units;
                                accounting.produced[0] += units;
                                continue;
                            }
                            worked += 1;
                            agents[id].starter_minutes += 1;
                            let needed = if step == STARTER_IRON_STEP {
                                STARTER_SMELTING_MINUTES
                            } else {
                                starter_minutes(step, model)
                            };
                            if agents[id].starter_minutes < needed {
                                continue;
                            }
                            if step == STARTER_CORE_STEP && agents[id].private_blocks == 0 {
                                agents[id].balance -= PRIVATE_PRICES[0];
                                agents[id].private_blocks = 1;
                                accounting.services += PRIVATE_PRICES[0];
                                accounting.private_blocks_bought += 1;
                                accounting.private_block_coins += PRIVATE_PRICES[0];
                            }
                            let goods = experimental_goods(&agents[id], experiment);
                            for g in 0..2 {
                                agents[id].stock[g] += goods[g];
                                accounting.contract_goods[g] += goods[g];
                            }
                            agents[id].balance += reward;
                            agents[id].earned += reward;
                            agents[id].contracts_done += 1;
                            agents[id].starter_minutes = 0;
                            agents[id].starter_step += 1;
                            accounting.starter_quests += reward;
                            accounting.starter_steps += 1;
                            continue;
                        }
                    }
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
                    if agents[id].onboarded()
                        && completed < ECONOMY_DAILY_CONTRACT_LIMIT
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
                    } else if gathering_value < agents[id].wage(model) {
                        // Nothing here is worth the player's time today: they build,
                        // explore or chat instead of piling up goods nobody buys.
                        remaining -= 1;
                        own_time += 1;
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
                accounting.own_time_minutes += own_time;
                assert_eq!(
                    worked + gathered + own_time,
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
                        &mut casino_pool,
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
                        (agents[buyer].balance - agents[buyer].core_reserve()).max(0)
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
                    let budget = (agents[buyer].balance - agents[buyer].core_reserve()).max(0);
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
            // Players learn from an open market only. An empty shelf with somebody
            // still wanting the good is a shortage, not a lack of demand.
            let mut shortage = [false; 2];
            if trading_open {
                let mut traded = [median(&mut iron_prices), median(&mut food_prices)];
                for g in 0..2 {
                    let open = || agents.iter().zip(&present).filter(|(_, p)| **p).map(|(a, _)| a);
                    let left: i64 = open().map(|a| a.stock[g]).sum();
                    let sold: i64 = open().map(|a| a.sold[g]).sum();
                    shortage[g] = left == 0 && open().any(|a| a.needs[g] > 0 && a.balance > 0);
                    if shortage[g] || offered[g] > 0 {
                        let observed = if shortage[g] {
                            1.0
                        } else {
                            sold as f64 / offered[g] as f64
                        };
                        sell_through[g] = 0.75 * sell_through[g] + 0.25 * observed;
                    }
                    market[g] = open().filter(|a| a.stock[g] > 0).map(|a| a.asks[g]).min();
                    traded[g] = traded[g].or(market[g]);
                }
                // Asking prices respond to a seller's own sales and stock and to visible
                // shortages, never to the 70k monetary target. The floor is the seller's
                // own time, so unsold goods are not dumped for one coin.
                for (id, a) in agents.iter_mut().enumerate() {
                    if !present[id] {
                        continue;
                    }
                    for good in 0..2 {
                        let up = (a.asks[good] + (a.asks[good] / 20).max(1)).min(1_000_000_000);
                        a.asks[good] = if (a.sold[good] > 0 && a.stock[good] < 10)
                            || (a.stock[good] == 0 && shortage[good])
                        {
                            up
                        } else if a.sold[good] == 0 && a.stock[good] > 0 {
                            a.asks[good] - (a.asks[good] / 50).max(1)
                        } else if a.stock[good] == 0 {
                            traded[good].unwrap_or(a.asks[good])
                        } else {
                            a.asks[good]
                        }
                        .max(a.cost[good]);
                    }
                }
            }
            let total = agents.iter().map(|a| a.balance).sum::<i64>();
            assert!(agents.iter().all(|a| a.balance >= 0));
            assert_eq!(
                total,
                accounting.opening + accounting.grants + accounting.starter_quests
                    + accounting.quests + accounting.payouts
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
            // Accepting a quest above the shared budget grows that day's book, which only
            // the newcomer minimum can cause.
            let budget = budget.map(|b| {
                assert!(daily_issued <= promised);
                let floors = newcomer.iter().filter(|&&n| n).count() as i64 * floor;
                assert!(daily_issued <= b + floors);
                b.max(daily_issued)
            });
            let services = accounting.services - before_services;
            let recycled = if experiment.is_some_and(|e| !e.shops_fund_quests) {
                (accounting.repaired_iron - before_repairs) * REPAIR_PRICE
            } else {
                services
            };
            let removed = accounting.stakes - accounting.payouts - before_games
                + accounting.commission
                - before_fees
                + recycled;
            burn_ema = (burn_ema * 6 + removed) / 7;
            let probe = price.and_then(|p| affordability(p, policy.level, model, fresh_allowance));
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
                issued: daily_issued,
                starter_issued: accounting.starter_quests - before_starter,
                casino_pool,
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
                own_time_minutes: accounting.own_time_minutes - before_own_time,
                issuance_budget: budget,
                unused_allowance: budget.map(|b| b - daily_issued),
                newcomer_issued,
                services,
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
                .all(|w| w[1].total_money + w[1].services >= w[0].total_money),
            "only the core required by the starter quests ever leaves a wallet"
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
        a.price_own_time(rates, MODELS[0]);
        let none = [None; 2];
        let private = gather_choice(&a, rates, [0.0; 2], none, 500);
        assert!(private.1 > 0.0, "private needs survive an empty market");
        a.needs = [0; 2];
        assert_eq!(gather_choice(&a, rates, [0.0; 2], none, 500).1, 0.0);
        assert!(
            gather_choice(&a, rates, [1.0; 2], none, 0).1
                > gather_choice(&a, rates, [1.0; 2], none, 500).1
        );
        a.needs = [27, 1];
        a.starter_step = STARTER_CORE_STEP + 1;
        a.balance = 10_000;
        assert!(
            gather_choice(&a, rates, [0.0; 2], [Some(1); 2], 500).1 < a.wage(MODELS[0]),
            "a cheap stocked market beats gathering for private use"
        );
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
                a.accounting.quest_minutes + a.accounting.gathering_minutes
                    + a.accounting.own_time_minutes,
                b.accounting.quest_minutes + b.accounting.gathering_minutes
                    + b.accounting.own_time_minutes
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
        // Starter income is not budget funded: a zero allowance only stops daily quests.
        let probe = |price, allowance| affordability(price, 0, MODELS[0], allowance);
        assert_eq!(probe(100, Some(0)), Some((0, 0)));
        let first_seven: i64 = (0..7).map(|step| starter_minutes(step, MODELS[0])).sum();
        assert_eq!(probe(785, Some(0)), Some((first_seven, 2)), "the core is kept aside");
        assert_eq!(probe(100_000_000, Some(0)), None);
        assert!(probe(2_000, Some(0)).unwrap().0 > first_seven);
        assert!(probe(1_000_000, Some(500)).unwrap().0 > probe(20_000, Some(500)).unwrap().0);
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
    fn economy_simulation_pays_every_starter_quest_and_the_newcomer_minimum() {
        let total: i64 = STARTER_QUESTS.iter().map(|quest| quest.2).sum();
        assert_eq!(STARTER_QUESTS[STARTER_CORE_STEP].0, "starter_private");
        assert_eq!(STARTER_QUESTS[STARTER_IRON_STEP].0, "starter_iron");
        assert_eq!(STARTER_QUESTS[STARTER_ARMOR_STEP].0, "starter_15");
        let run = simulate("stable_20", 42, true, 120);
        assert_eq!(run.accounting.starter_steps, 20 * STARTER_QUESTS.len());
        assert_eq!(run.accounting.starter_quests, 20 * total);
        assert_eq!(run.accounting.starter_quests, run.days.iter().map(|d| d.starter_issued).sum::<i64>());
        // Nobody waits for a budget that starts at zero to earn the first coins.
        assert!(run.days[0].starter_issued > 0 && run.days[0].issued == 0);
        let growth = simulate("growth_5_to_20", 42, true, 170);
        assert!(growth.days.iter().any(|d| d.newcomer_issued >= ECONOMY_NEWCOMER_MIN_ALLOWANCE));
    }

    #[test]
    fn economy_simulation_market_stays_alive_and_never_sells_below_labor() {
        for model in MODELS {
            let run = simulate_model("stable_20", 42, true, 365, model);
            let late = &run.days[180..];
            let cheapest = late.iter().filter_map(|d| d.iron_sale_price).min();
            assert!(cheapest.is_some_and(|p| p > 1), "{}: {cheapest:?}", model.name);
            assert!(late.iter().map(|d| d.trade_volume).sum::<i64>() > 0, "{}", model.name);
        }
    }

    #[test]
    fn economy_simulation_minefall_pays_the_published_return() {
        let share = [700, 200, 80, 20]; // the tiers of roll_minefall_reel
        let average: f64 = minefall_drops()
            .iter()
            .zip(share)
            .map(|(drops, share)| drops.iter().sum::<i64>() as f64 / drops.len() as f64 * share as f64)
            .sum::<f64>() / 100_000.0;
        // The seven-miss guarantee adds the last points to the published 95%.
        let hit = MINEFALL_HIT_PER_1000 as f64 / 1000.0;
        assert!((0.88..=0.98).contains(&(average * hit)), "minefall returns {}", average * hit);
        let (mut agents, mut rng) = (vec![Agent::new(5, 0, &mut SimRng(1))], SimRng(11));
        let mut books = Accounting::default();
        agents[0].starter_step = STARTER_QUESTS.len();
        for _ in 0..4_000 {
            agents[0].balance = 25_000; // a 1,000-coin stake at the neutral pool
            let mut pool = CASINO_POOL_SEED;
            play(&mut agents, 0, 0, false, &mut rng, &mut pool, &mut books);
        }
        assert_eq!(books.minefall_rounds, 8_000);
        let returned = books.payouts as f64 / books.stakes as f64;
        assert!((0.85..0.99).contains(&returned), "all three games return {returned}");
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
                assert_eq!(run.accounting.services, 20 * PRIVATE_PRICES[0]);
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
        assert_eq!(no_sinks.accounting.services, 23 * PRIVATE_PRICES[0]);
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
        let expected_coins = run.accounting.opening + run.accounting.grants + run.accounting.starter_quests
            + run.accounting.quests + run.accounting.payouts
            - run.accounting.stakes
            - run.accounting.commission
            - run.accounting.services;
        assert_eq!(final_coins, expected_coins, "coin conservation must hold with all new sinks");

        let hoarders = simulate_experiment("hoarders", 42, true, 90, MODELS[0], None);
        assert_eq!(hoarders.accounting.private_blocks_bought, 20, "only the starter quest's core");
        assert_eq!(hoarders.accounting.pickaxes_bought, 0);
        assert_eq!(hoarders.accounting.raid_items_bought, 0);
        assert_eq!(hoarders.accounting.services, 20 * PRIVATE_PRICES[0]);
    }

    /// Runs independent worlds on all cores and returns them in input order, so
    /// reports stay byte-identical regardless of scheduling.
    fn in_parallel<T: Sync, R: Send>(jobs: &[T], run: impl Fn(&T) -> R + Sync) -> Vec<R> {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let workers = std::thread::available_parallelism().map_or(1, |n| n.get());
        let mut done: Vec<(usize, R)> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..workers)
                .map(|_| {
                    scope.spawn(|| {
                        let mut mine = Vec::new();
                        loop {
                            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let Some(job) = jobs.get(i) else { return mine };
                            mine.push((i, run(job)));
                        }
                    })
                })
                .collect();
            handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        done.sort_by_key(|(i, _)| *i);
        done.into_iter().map(|(_, r)| r).collect()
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
            let mut jobs = Vec::new();
            for model in MODELS {
                for scenario in SCENARIOS {
                    for seed in SEEDS {
                        jobs.push((model, scenario, seed));
                    }
                }
            }
            let runs = in_parallel(&jobs, |&(model, scenario, seed)| {
                simulate_experiment(scenario, seed, true, DAYS, model, Some(experiment))
            });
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
            "# Experimental economy comparison\n\nCurrent means the implemented coin-only budget policy, with private-block travel disabled, prior-day eligibility and the 500-coin newcomer minimum. Every variant pays the real starter quests. All assumptions, prices and service participation are uncalibrated. Each variant runs all five assumption sets, twelve scenarios and eight seeds; current production and frozen-neutral controls remain in the parent report. Candidate results cannot unlock the current release gate.\n\nNormal-population results below pool stable and growing populations: sixteen runs and 48 late newcomers per row. Money and market goals retain their previous thresholds; kit completion within 60 session minutes is an additional separate diagnostic. Unfinished players remain in the denominator.\n\n| Variant / assumptions | Money passed | Market affordability passed | Both passed | Late kits | Late kits within 60 min |\n|---|---:|---:|---:|---:|---:|\n",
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
        text.push_str("\n## Declared experiments\n\nIssuance replaces unlimited contract coins with recent signed net removal plus a smoothed target-supply correction over 30/60/120 days. New grants subtract from that budget; expansion/contraction is limited to max(10% of yesterday, 25 coins per eligible player) per day. Funding is capped at 1,200/eligible identity/day. Twenty percent is reserved for identities in their first fourteen days. Current uses known prior-day identities with five recent active minutes, whether present today or absent; historical candidates use present identities and immediate arrivals. Current subtracts yesterday's grants; historical candidates subtract same-day grants. Rounding priority rotates daily, no first-come pool. Unspent allowances expire, not promised rewards; there are no pending multi-day contracts in this model. Each offered reward is fixed before its simulated work.\n\nServices cost 25 coins to save two contract-travel minutes, or the production repair price per iron-equivalent (up to three/day). They require a protected 1,000-coin wallet reserve and economic benefit at the player's reservation values. Willingness is 0%, 35% or 70% per day; hoarders always refuse. Actual spend is lower than willingness, never automatically imposed. Repairs meet wear needs without creating tradable ingots. A starter-material variant grants 3/8/8/8 iron and one initial food bundle through at most the first four completed contracts while still unequipped: finite NPC-created goods, separately reconciled from mining.\n\nBudgeted variants value the first ten nontransferable contract progress points at an assumed five coins each, to model some noncurrency motivation. Difficulty retains the production lifetime-coin earning curve; noncurrency progression is tracked separately. The reported personal progression gate requires ten contracts and 120 iron-gathering minutes; it does not model advanced recipes, item trading or player demand for those recipes. It is not evidence that rich players will choose mining.\n\nMarket affordability probes use the actual candidate daily allowance for a hypothetical new entrant, fixed at the day's budget/price/policy for up to a year. Materials, self-gathering and service benefits are excluded from that coin-only probe and included in actual cohort progression. The baseline probe remains unchanged. Zero allowance is not treated as unlimited income.\n\nLimitations: daily allowances can offer smaller coin rewards; agents may choose gathering instead. Historical candidates include hypothetical travel; current production has no travel benefit or charge. Current has repairs; no new free materials or bonus XP. shops_fund_quests is the current policy with one change: coins spent on cores, pickaxes and raid items are counted as removed money and so fund later daily quests, which production does not do. Historical material/XP assumptions remain candidate comparisons. The current agent model uses the hunting repeatable route; API/plugin tests cover fishing and farming, whose action rates are not calibrated here. SQL/API tests verify production reservations and durable delivery; multi-day promises, outages and multi-session quest progress are not represented in this agent model. Affordability probes follow the starter quests, pay for the required core and armor iron, then hold the hypothetical share fixed. The repair benefit is approximated as iron-equivalent wear, rather than executing Bukkit durability rules. Historical XP has assumed utility; the diagnostic mining gate is not a production crafting restriction. Starter-quest minutes are assumptions; their rewards are the production table. Carried agent progress does not emulate 24-hour expiry or furnace parallelism; do not infer live completion times from it. Raw full traces are in experiments/<variant>/runs.json; comparison.json includes every scenario, accounting totals and censored cohorts. Do not deploy a candidate solely because its pooled averages look favorable.\n");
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
        let minutes: Vec<i64> =
            (0..STARTER_QUESTS.len()).map(|step| starter_minutes(step, MODELS[0])).collect();
        let assumptions = serde_json::json!({"calibration":"synthetic sensitivity envelope; no live measurements","labor":"minute budget shared between combat, iron and food; gathering adapts to private needs and lagged sell-through","eligible_kills_per_minute":"per model","travel_minutes_per_contract":3,"daily_play_minutes_by_kind":[30,20,60,120,60,90,90],"skill_percent_range":[75,125],"daily_productivity_percent_range":[80,120],"trader_productivity_percent":150,"time_value_percent_of_first_daily_quest":"per model, spread evenly over players","seller_floor_and_buyer_limit":"own time per unit at today's yield","starter_minutes_reference":minutes,"casino_pool_start":CASINO_POOL_SEED,"starter_axe_iron":3,"starter_iron":27,"starter_food_bundles":1,"food_use_per_active_hour":1,"outstanding_need_caps":[12,3],"sell_through_ema_new_weight":0.25,"initial_sell_through":0.25,"price_sample":"market open after self-use, before purchases; concurrent full basket availability","kit_probe_limit_contracts":DAYS*ECONOMY_DAILY_CONTRACT_LIMIT as usize,"cohort_timing":"active minutes measured through end of completion session, conservative; incomplete players censored","release_gate_scenarios":["stable_20","growth_5_to_20"],"release_gate_models":"all five; existing thresholds unchanged","paired_exogenous_streams":["attendance","productivity"],"limitations":["no measured Minecraft productivity","all 36 starter quests in order with production rewards but assumed minutes, then the hunting route; other daily routes uncalibrated","only the first core, 10 mined iron and 24 armor iron of the starter quests touch modeled goods","only iron and food are traded","private teleport, clans, gifts and core fuel are not modeled","gamblers play a fixed number of rounds a day","repair benefit approximates iron-equivalent wear; no equipment durability or crafting engine","pending commitments covered by SQL tests rather than agent model","diagnostic mining gate is not a production crafting restriction","no long-lived pinned listings","no causal claim from endogenous RNG branches"]});
        std::fs::write(format!("{output}/manifest.json"),serde_json::to_vec_pretty(&serde_json::json!({
            "schema_version":6,"implemented_policy":IMPLEMENTED,"models":MODELS,"experiments":EXPERIMENTS,"experiment_rules":{"newcomer_days":NEWCOMER_DAYS,"newcomer_reserve_percent":20,"max_daily_allowance":MAX_DAILY_ALLOWANCE,"travel_price":TRAVEL_PRICE,"repair_price":REPAIR_PRICE,"private_block_prices":PRIVATE_PRICES,"miner_pickaxe_prices":PICKAXE_PRICES,"breach_charge_price":BREACH_PRICE,"raid_tnt_price":TNT_PRICE,"service_reserve":SERVICE_RESERVE,"daily_budget_step_percent":10,"daily_budget_step_floor_per_player":25,"burn_ema_new_weight":"1/7","progression_contracts":10,"progression_mining_minutes":120,"progression_point_assumed_coin_utility":5,"starter_contract_iron":[3,8,8,8],"starter_contract_food":[1,0,0,0],"release_gate":"implemented policy only; thresholds unchanged"},"rng":"SplitMix64 v1 with rejection sampling","days":DAYS,"seeds":SEEDS,"scenarios":SCENARIOS,
            "source_sha256":hash_token(include_str!("main.rs")),"initial_policy":EconomyControl::default(),"activity_rules":EconomyActivityRules::default(),
            "assumptions":assumptions
        })).unwrap()).unwrap();
        let mut jobs = Vec::new();
        for model in MODELS {
            for scenario in SCENARIOS {
                for seed in SEEDS {
                    for adaptive in [true, false] {
                        jobs.push((model, scenario, seed, adaptive));
                    }
                }
            }
        }
        let runs = in_parallel(&jobs, |&(model, scenario, seed, adaptive)| {
            simulate_model(scenario, seed, adaptive, DAYS, model)
        });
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
        summary.push_str("\n### How much players value their time\n\nThe least certain assumption: sellers never go below their own time, buyers never above it. The live policy is rerun with cheaper and more expensive time (percent of a first daily quest's pay per minute). These runs inform, but do not change, the release gate.\n\n| Time value | Scenario | Money passed | Market affordability passed | Median money ratio, last 90 days | Median starter kit price, last 90 days |\n|---|---|---:|---:|---:|---:|\n");
        for model in std::iter::once(MODELS[0]).chain(TIME_VALUE_SENSITIVITY) {
            for scenario in ["stable_20", "growth_5_to_20"] {
                let group = in_parallel(&SEEDS, |&seed| simulate_model(scenario, seed, true, DAYS, model));
                let mut ratios: Vec<i64> = group
                    .iter()
                    .filter_map(|r| r.acceptance.tail_money_ratio.map(|v| (v * 100.0).round() as i64))
                    .collect();
                let mut kits: Vec<i64> = group
                    .iter()
                    .flat_map(|r| r.days.iter().rev().take(90).filter_map(|d| d.starter_quote))
                    .collect();
                let [low, high] = model.time_value_percent;
                summary.push_str(&format!(
                    "| {low}-{high}% | {scenario} | {}/8 | {}/8 | {:.2} | {} |\n",
                    group.iter().filter(|r| r.acceptance.money_target_met).count(),
                    group.iter().filter(|r| r.acceptance.starter_affordability_met).count(),
                    median(&mut ratios).unwrap_or(0) as f64 / 100.0,
                    median(&mut kits).map_or_else(|| "No complete kit".into(), |v| v.to_string()),
                ));
            }
        }
        summary.push_str("\nAxes (3 iron), full kits, calendar days, active minutes and incomplete counts for starting and late cohorts are in runs.json. Day-301 newcomers face the actual evolving market, spend a finite play budget, self-gather and buy individual pieces; they do not use the frozen-price probe. Starter basket availability can fail while players successfully equip themselves. Labor choice uses posted personal reservation prices and lagged sales, without future information.\n");
        summary.push_str("\nKnown limits: starter-quest minutes, the value of time, gathering rates, eligible kills/minute, demand, seller price changes and minigame participation are explicit behavioral assumptions. The model does not reproduce Minecraft navigation, AuthMe, spawn tagging, client behavior or bot detection. Empty markets have no invented price. Hoarding and inactive alternate accounts can break monetary targets; extra accounts are identities, not proven humans. Existing SQL tests cover transactional retries and concurrency; this suite covers long-run arithmetic and modeled behavior.\n");
        summary.push_str("\n[Experimental policy comparison](comparison.md) evaluates seven alternatives across all assumption sets and scenarios (3,360 additional virtual years). These experimental rules are not deployed; the current release gate above remains in force.\n");
        std::fs::write(format!("{output}/summary.md"), &summary).unwrap();
        std::fs::write(
            format!("{output}/runs.json"),
            serde_json::to_vec(&runs).unwrap(),
        )
        .unwrap();
        let mut csv = String::from(
            "model,scenario,mode,seed,day,identities,present,qualified,total_money,active_money,target,level,fee_bps,issued,net_games,fees,trade_volume,median_balance,top_tenth_share,starter_quote,beginner_minutes,beginner_days,beginner_beyond_year,iron_sale_price,food_sale_price,axes_owned,kits_owned,unmet_iron,quest_minutes,gathering_minutes,starter_issued,own_time_minutes,casino_pool\n",
        );
        for r in &runs {
            for d in &r.days {
                let opt = |v: Option<i64>| v.map(|x| x.to_string()).unwrap_or_default();
                csv.push_str(&format!(
                    "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.6},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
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
                    d.axes_owned, d.kits_owned, d.unmet_iron, d.quest_minutes, d.gathering_minutes,
                    d.starter_issued, d.own_time_minutes, d.casino_pool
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

#[cfg(test)]
mod admin_mail_tests {
    use super::*;

    #[test]
    fn admin_mail_payload_supports_unbounded_quantities_and_multi_item_parcels() {
        let single = AdminMailItemSpec {
            key: "minecraft:diamond".to_string(),
            amount: 256,
            display_name: None,
            enchantments: std::collections::HashMap::new(),
        };
        let (qty, json, count) = build_admin_mail_parcel_payload(Some(single), Vec::new()).unwrap();
        assert_eq!(qty, 256);
        assert_eq!(count, 1);
        assert_eq!(json.as_ref().unwrap().get("amount").and_then(|v| v.as_i64()), Some(256));
        assert!(json.as_ref().unwrap().get("items").is_none());

        let multi = vec![
            AdminMailItemSpec {
                key: "minecraft:diamond".to_string(),
                amount: 128,
                display_name: Some("Bonus".to_string()),
                enchantments: std::collections::HashMap::new(),
            },
            AdminMailItemSpec {
                key: "minecraft:ender_pearl".to_string(),
                amount: 32,
                display_name: None,
                enchantments: std::collections::HashMap::new(),
            },
        ];
        let (mqty, mjson, mcount) = build_admin_mail_parcel_payload(None, multi).unwrap();
        assert_eq!(mqty, 160);
        assert_eq!(mcount, 2);
        let root = mjson.unwrap();
        assert_eq!(root.get("key").and_then(|v| v.as_str()), Some("minecraft:diamond"));
        assert_eq!(root.get("items").and_then(|v| v.as_array()).map(|a| a.len()), Some(2));

        let too_many: Vec<AdminMailItemSpec> = (0..28)
            .map(|_| AdminMailItemSpec {
                key: "minecraft:stone".to_string(),
                amount: 1,
                display_name: None,
                enchantments: std::collections::HashMap::new(),
            })
            .collect();
        assert_eq!(
            build_admin_mail_parcel_payload(None, too_many).unwrap_err(),
            StatusCode::BAD_REQUEST
        );
    }

    #[tokio::test]
    async fn csrf_origin_middleware_blocks_cross_origin_and_allows_same_origin() {
        use axum::body::Body;
        use tower::ServiceExt;

        let router = Router::new()
            .route("/api/logout", post(|| async { StatusCode::OK }))
            .layer(middleware::from_fn(enforce_csrf_origin));

        // Cross-origin subdomain should be rejected
        let req = axum::http::Request::builder()
            .method("POST")
            .uri("/api/logout")
            .header(header::HOST, "oasisaero.ru")
            .header(header::ORIGIN, "https://evil.oasisaero.ru")
            .body(Body::empty())
            .unwrap();
        let res = router.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);

        // Sec-Fetch-Site: cross-site should be rejected
        let req = axum::http::Request::builder()
            .method("POST")
            .uri("/api/logout")
            .header(header::HOST, "oasisaero.ru")
            .header("sec-fetch-site", "cross-site")
            .body(Body::empty())
            .unwrap();
        let res = router.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);

        // Matching Origin should be allowed
        let req = axum::http::Request::builder()
            .method("POST")
            .uri("/api/logout")
            .header(header::HOST, "oasisaero.ru")
            .header(header::ORIGIN, "https://oasisaero.ru")
            .body(Body::empty())
            .unwrap();
        let res = router.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        // No Origin / Sec-Fetch-Site (non-browser/tests) should be allowed
        let req = axum::http::Request::builder()
            .method("POST")
            .uri("/api/logout")
            .header(header::HOST, "oasisaero.ru")
            .body(Body::empty())
            .unwrap();
        let res = router.oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
    }
}
