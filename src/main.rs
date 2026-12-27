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
mod admin;
mod admin_market;
mod admin_server;
mod audit;
mod bank;
mod head_money;
mod chat;
mod clans;
mod discord;
mod economy;
mod errors;
mod inventory;
mod game_progress;
mod item_icons;
mod limits;
mod linking;
mod live;
mod mail;
mod market;
mod messages;
mod minigames;
mod moderation;
mod news;
mod players;
mod presence;
mod privates;
mod reports;
mod sessions;
mod skins;
mod staff_access;
mod staff_characters;
mod telegram;
mod trout;

use account_mail::*;
use accounts::*;
use admin::*;
use admin_market::*;
use admin_server::*;
use audit::*;
use bank::*;
use head_money::*;
use chat::*;
use clans::*;
use discord::*;
use economy::*;
use errors::*;
use inventory::*;
use game_progress::*;
use item_icons::*;
use limits::*;
use linking::*;
use mail::*;
use market::*;
use messages::*;
use minigames::*;
use moderation::*;
use news::*;
use players::*;
use presence::*;
use privates::*;
use reports::*;
use sessions::*;
use skins::*;
use staff_access::*;
use staff_characters::*;
use telegram::*;
use trout::*;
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
        eprintln!("[warning] ADMIN_OWNER_LOGINS is not set; super-admin elevation is disabled");
    }
    let public_url = std::env::var("PUBLIC_SITE_URL").unwrap_or_default();
    let is_prod_origin = !public_url.trim().is_empty()
        && !public_url.contains("localhost")
        && !public_url.contains("127.0.0.1");
    if is_prod_origin {
        for var in ["LINK_SERVICE_TOKEN", "ADMIN_OWNER_LOGINS", "ADMIN_ELEVATION_HASH"] {
            if std::env::var(var).map_or(true, |v| v.trim().is_empty()) {
                eprintln!("[warning] production startup check: {var} is not configured");
            }
        }
        if std::env::var("SMTP_HOST").ok().as_deref() == Some("mailpit") {
            eprintln!("[warning] production startup check: SMTP_HOST is still set to mailpit");
        }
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
    #[serde(default)]
    consent_accepted: bool,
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
        .route("/api/me", get(current_user).delete(delete_my_account))
        .route("/api/me/locale", post(update_my_locale))
        .route("/api/me/profile", axum::routing::patch(update_my_profile))
        .route("/api/me/avatar", put(update_my_avatar).delete(delete_my_avatar))
        .route("/api/skins/head/{hash}", get(proxy_skin_head))
        .route("/api/skins/texture/{hash}", get(proxy_skin_texture))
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
        .route("/internal/discord/dm/reply", post(internal_discord_dm_reply))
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
        .route("/internal/mine/cancel", post(cancel_mine_entry))
        .route("/internal/heads/drop", post(drop_head_money))
        .route("/internal/heads/claim", post(claim_head_money))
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
        .route("/api/players/{identifier}/progress", get(get_player_game_progress))
        .route("/api/players/{uuid}/skin", get(player_skin).post(upload_player_skin)
            .layer(axum::extract::DefaultBodyLimit::max(300 * 1024)))
        .route("/api/players/{uuid}/inventory", get(player_inventory))
        .route("/api/players/{uuid}/privates", get(get_player_privates))
        .route("/api/players/{uuid}/privates/{block_index}/fuel", post(deposit_player_private_fuel))
        .route("/api/players/{uuid}/privates/{block_index}/withdraw", post(withdraw_player_private_fuel))
        .route("/api/players/{uuid}/privates/{block_index}/members", post(update_player_private_members))
        .route("/api/players/{uuid}/privates/{block_index}/clan-access", axum::routing::patch(update_player_private_clan_access))
        .route("/api/admin/accounts", get(admin_get_accounts))
        .route("/api/admin/casino/pool", get(admin_get_casino_pool))
        .route("/api/admin/minigames/pool", get(admin_get_casino_pool))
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
        .route("/api/clans/war/{id}/accept", post(accept_clan_war_request))
        .route("/api/clans/war/{id}/decline", post(decline_clan_war_request))
        .route("/api/clans/upgrade", post(upgrade_clan_level))
        .route("/api/clans/settings", axum::routing::patch(update_clan_settings))
        .route("/api/clans/avatar", put(update_clan_avatar).delete(delete_clan_avatar))
        .route("/api/clans/chat", get(get_clan_chat).post(send_clan_chat_web))
        .route("/internal/clans/sync", get(internal_clans_sync))
        .route("/internal/clans/war-kill", post(internal_record_war_kill))
        .route("/internal/clans/chat", post(internal_send_clan_chat))
        .route("/internal/clans/chat/since", get(internal_clan_chat_since))
        .route("/internal/clans/chat/discord-pending", get(internal_clan_chat_discord_pending))
        .route("/internal/clans/chat/discord-ack", post(internal_clan_chat_discord_ack))
        .route("/internal/clans/chat/discord-roster", get(internal_clan_chat_discord_roster))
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
        .route("/internal/progress/report", post(report_game_progress)
            .layer(axum::extract::DefaultBodyLimit::max(8 * 1024 * 1024)))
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

#[cfg(test)]
mod economy_simulation;
#[cfg(test)]
mod tests;
