mod config;
mod panel;
mod tg;

use config::Config;
use panel::{OnlineResponse, PanelClient, PanelError};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tg::{BotCommandSpec, InlineButton, TgCallbackQuery, TgClient, TgMessage, escape_html};
use tokio::sync::RwLock;
use tracing::{error, info, warn};

#[derive(Clone, Copy)]
enum PendingInput {
    StatsByNick,
    LinkCode,
    TicketText,
    AdminBroadcast,
    AdminConsole,
    AdminWhitelistAdd,
    AdminWhitelistRemove,
}

const BTN_GAME: &str = "🎮 Игровое";
const BTN_ACCOUNT: &str = "👤 Аккаунт";
const BTN_SUPPORT: &str = "🎫 Поддержка";
const BTN_HELP: &str = "ℹ️ Помощь";
const BTN_ADMIN: &str = "⚙️ Админ-панель";
const BTN_BACK: &str = "⬅️ Назад";
const BTN_CANCEL: &str = "❌ Отмена";

const BTN_ONLINE: &str = "🟢 Онлайн";
const BTN_MARKET: &str = "🛒 Маркет";
const BTN_MY_STATS: &str = "📊 Моя статистика";
const BTN_NICK_STATS: &str = "🔎 Стата по нику";

const BTN_LINK: &str = "🔗 Привязать аккаунт";
const BTN_WEBSITE: &str = "🌐 Веб-панель";

const BTN_CREATE_TICKET: &str = "📝 Создать тикет";

const BTN_ADM_BROADCAST: &str = "📢 Объявление";
const BTN_ADM_CONSOLE: &str = "⚙️ Консоль";
const BTN_ADM_WL_LIST: &str = "📋 Whitelist list";
const BTN_ADM_WL_ADD: &str = "➕ Whitelist add";
const BTN_ADM_WL_REMOVE: &str = "➖ Whitelist remove";

fn main_menu_keyboard(is_owner: bool) -> Vec<&'static [&'static str]> {
    let mut rows: Vec<&'static [&'static str]> = vec![
        &[BTN_GAME, BTN_ACCOUNT],
        &[BTN_SUPPORT, BTN_HELP],
    ];
    if is_owner {
        rows.push(&[BTN_ADMIN]);
    }
    rows
}

fn game_menu_keyboard() -> &'static [&'static [&'static str]] {
    &[
        &[BTN_ONLINE, BTN_MARKET],
        &[BTN_MY_STATS, BTN_NICK_STATS],
        &[BTN_BACK],
    ]
}

fn account_menu_keyboard() -> &'static [&'static [&'static str]] {
    &[&[BTN_LINK, BTN_WEBSITE], &[BTN_BACK]]
}

fn support_menu_keyboard() -> &'static [&'static [&'static str]] {
    &[&[BTN_CREATE_TICKET], &[BTN_BACK]]
}

fn admin_menu_keyboard() -> &'static [&'static [&'static str]] {
    &[
        &[BTN_ADM_BROADCAST, BTN_ADM_CONSOLE],
        &[BTN_ADM_WL_LIST, BTN_ADM_WL_ADD, BTN_ADM_WL_REMOVE],
        &[BTN_BACK],
    ]
}

fn cancel_keyboard() -> &'static [&'static [&'static str]] {
    &[&[BTN_CANCEL]]
}

struct AppState {
    config: Config,
    tg: TgClient,
    panel: PanelClient,
    bot_username: String,
    // (chat_id, message_id) -> conversation_id for replying to web DMs/groups in Telegram DM.
    dm_reply_map: RwLock<HashMap<(i64, i64), String>>,
    // Owner DM message_id -> player telegram_id for replying to support tickets.
    ticket_reply_map: RwLock<HashMap<(i64, i64), i64>>,
    // Per-user step state for lower ReplyKeyboard prompts in DM.
    pending_input: RwLock<HashMap<i64, PendingInput>>,
    // Discovered group chat_id if TELEGRAM_GROUP_CHAT_ID is unset.
    runtime_group_id: RwLock<Option<i64>>,
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let config = match Config::from_env() {
        Ok(c) => c,
        Err(err) => {
            error!(error = %err, "Failed to load Telegram bot configuration");
            std::process::exit(1);
        }
    };

    let tg = TgClient::new(&config.token);
    let me = match tg.get_me().await {
        Ok(u) => u,
        Err(err) => {
            error!(error = %err, "Failed to authenticate with Telegram API");
            std::process::exit(1);
        }
    };
    let bot_username = me.username.clone().unwrap_or_default();
    info!(bot = %me.first_name, username = %bot_username, "Telegram bot connected");

    let commands = [
        BotCommandSpec { command: "start", description: "Запуск и помощь" },
        BotCommandSpec { command: "link", description: "Привязать аккаунт Oasis Aero" },
        BotCommandSpec { command: "online", description: "Статус сервера и онлайн" },
        BotCommandSpec { command: "stats", description: "Статистика игрока" },
        BotCommandSpec { command: "market", description: "Активные лоты маркетплейса" },
        BotCommandSpec { command: "ticket", description: "Написать в поддержку" },
        BotCommandSpec { command: "help", description: "Список всех команд" },
    ];
    if let Err(err) = tg.set_my_commands(&commands).await {
        warn!(error = %err, "Failed to register Telegram bot commands");
    }

    let panel = PanelClient::new(config.panel_url.clone(), config.service_token.clone());
    let initial_group = config.group_chat_id;

    let state = Arc::new(AppState {
        config,
        tg,
        panel,
        bot_username,
        dm_reply_map: RwLock::new(HashMap::new()),
        ticket_reply_map: RwLock::new(HashMap::new()),
        pending_input: RwLock::new(HashMap::new()),
        runtime_group_id: RwLock::new(initial_group),
    });

    if state.panel.is_configured() {
        let s = Arc::clone(&state);
        tokio::spawn(async move { dm_notifications_loop(s).await });

        let s = Arc::clone(&state);
        tokio::spawn(async move { reports_loop(s).await });

        let s = Arc::clone(&state);
        tokio::spawn(async move { chat_bridge_loop(s).await });
    } else {
        info!("Panel integrations disabled (LINK_SERVICE_TOKEN unset)");
    }

    let mut offset = 0i64;
    loop {
        match state.tg.get_updates(offset).await {
            Ok(updates) => {
                for upd in updates {
                    offset = offset.max(upd.update_id + 1);
                    if let Some(msg) = upd.message {
                        let s = Arc::clone(&state);
                        tokio::spawn(async move { handle_message(s, msg).await });
                    } else if let Some(cb) = upd.callback_query {
                        let s = Arc::clone(&state);
                        tokio::spawn(async move { handle_callback(s, cb).await });
                    }
                }
            }
            Err(err) => {
                warn!(error = %err, "getUpdates failed; retrying in 3s");
                tokio::time::sleep(Duration::from_secs(3)).await;
            }
        }
    }
}

fn clean_server_version(raw: &str) -> String {
    if let Some(start) = raw.find("(MC:") {
        let after = &raw[start + 4..];
        if let Some(end) = after.find(')') {
            let ver = after[..end].trim();
            if !ver.is_empty() {
                return ver.to_string();
            }
        }
    }
    let mut cleaned = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(idx) = rest.to_ascii_lowercase().find("purpur") {
        cleaned.push_str(&rest[..idx]);
        rest = &rest[idx + 6..];
    }
    cleaned.push_str(rest);
    let trimmed = cleaned
        .trim_matches(|c: char| c.is_whitespace() || c == '-' || c == ':')
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if trimmed.is_empty() {
        "Minecraft".to_string()
    } else {
        trimmed
    }
}

fn format_playtime(total_seconds: i64) -> String {
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    if hours > 0 {
        format!("{hours} ч {minutes} мин")
    } else {
        format!("{minutes} мин")
    }
}

fn format_online_html(res: &OnlineResponse) -> String {
    let version = escape_html(&clean_server_version(&res.server_version));
    if !res.online {
        return format!(
            "🔴 <b>Сервер оффлайн</b>\nИгровой сервер сейчас не отвечает.\n<b>Версия:</b> {version}"
        );
    }
    let tps = res
        .tps
        .map(|t| format!("{t:.1}"))
        .unwrap_or_else(|| "—".to_string());
    let players = if res.players.is_empty() {
        "Сейчас никого нет онлайн.".to_string()
    } else {
        res.players
            .iter()
            .take(25)
            .map(|p| {
                let mut extra = Vec::new();
                if let Some(w) = p.world.as_deref() {
                    extra.push(escape_html(w));
                }
                if let Some(ms) = p.ping {
                    extra.push(format!("{ms} мс"));
                }
                let name = escape_html(&p.username);
                if extra.is_empty() {
                    format!("• <b>{name}</b>")
                } else {
                    format!("• <b>{name}</b> ({})", extra.join(", "))
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    format!(
        "🟢 <b>Сервер онлайн — {} игроков</b>\n<b>Версия:</b> {version} · <b>TPS:</b> {tps}\n\n{players}",
        res.players.len()
    )
}

fn parse_command<'a>(text: &'a str, bot_username: &str) -> Option<(&'a str, &'a str)> {
    let trimmed = text.trim();
    let rest = trimmed.strip_prefix('/')?;
    let (cmd_full, args) = match rest.find(char::is_whitespace) {
        Some(idx) => (&rest[..idx], rest[idx..].trim()),
        None => (rest, ""),
    };
    let (cmd, target) = match cmd_full.split_once('@') {
        Some((c, u)) => (c, Some(u)),
        None => (cmd_full, None),
    };
    if let Some(u) = target {
        if !bot_username.is_empty() && !u.eq_ignore_ascii_case(bot_username) {
            return None;
        }
    }
    Some((cmd, args))
}

async fn handle_message(state: Arc<AppState>, msg: TgMessage) {
    let Some(from) = msg.from.as_ref() else {
        return;
    };
    if from.is_bot {
        return;
    }

    let is_group = matches!(msg.chat.kind.as_str(), "group" | "supergroup");
    if is_group {
        let current = *state.runtime_group_id.read().await;
        if current.is_none() {
            info!(
                chat_id = msg.chat.id,
                title = msg.chat.title.as_deref().unwrap_or(""),
                "Auto-detected Telegram group chat_id"
            );
            *state.runtime_group_id.write().await = Some(msg.chat.id);
        }
    }

    let text = msg.text.as_deref().unwrap_or("").trim();
    if text.is_empty() {
        return;
    }

    if let Some((cmd, args)) = parse_command(text, &state.bot_username) {
        if !is_group {
            state.pending_input.write().await.remove(&from.id);
        }
        match cmd {
            "start" => {
                if !args.is_empty() {
                    handle_link(&state, &msg, from, args).await;
                } else {
                    handle_help(&state, &msg, from.id).await;
                }
            }
            "help" => handle_help(&state, &msg, from.id).await,
            "link" => handle_link(&state, &msg, from, args).await,
            "online" => handle_online(&state, &msg.chat.id).await,
            "stats" => handle_stats(&state, &msg, from.id, args).await,
            "market" => handle_market(&state, &msg.chat.id).await,
            "ticket" => handle_ticket(&state, &msg, from, args).await,
            "console" => handle_console(&state, &msg, from.id, args).await,
            "broadcast" => handle_broadcast(&state, &msg, from.id, args).await,
            "whitelist" => handle_whitelist(&state, &msg, from.id, args).await,
            "mute" => handle_mod_mute(&state, &msg, from.id, args).await,
            "kick" => handle_mod_kick(&state, &msg, from.id).await,
            "ban" => handle_mod_ban(&state, &msg, from.id).await,
            _ => {}
        }
        return;
    }

    // Non-command message in DM: handle lower ReplyKeyboard menu, pending input, or reply routing.
    if !is_group {
        let is_owner = state.config.is_owner(from.id);
        if text == BTN_CANCEL || text == BTN_BACK {
            state.pending_input.write().await.remove(&from.id);
            let menu = main_menu_keyboard(is_owner);
            let _ = state
                .tg
                .send_message_with_reply_keyboard(
                    msg.chat.id,
                    "🏠 <b>Главное меню</b> — выберите раздел:",
                    &menu,
                )
                .await;
            return;
        }

        if handle_menu_button(&state, &msg, from, text, is_owner).await {
            return;
        }

        if let Some(pending) = state.pending_input.write().await.remove(&from.id) {
            let menu = main_menu_keyboard(is_owner);
            match pending {
                PendingInput::StatsByNick => handle_stats(&state, &msg, from.id, text).await,
                PendingInput::LinkCode => handle_link(&state, &msg, from, text).await,
                PendingInput::TicketText => handle_ticket(&state, &msg, from, text).await,
                PendingInput::AdminBroadcast => handle_broadcast(&state, &msg, from.id, text).await,
                PendingInput::AdminConsole => handle_console(&state, &msg, from.id, text).await,
                PendingInput::AdminWhitelistAdd => {
                    handle_whitelist(&state, &msg, from.id, &format!("add {text}")).await;
                }
                PendingInput::AdminWhitelistRemove => {
                    handle_whitelist(&state, &msg, from.id, &format!("remove {text}")).await;
                }
            }
            let _ = state
                .tg
                .send_message_with_reply_keyboard(msg.chat.id, "Выберите действие:", &menu)
                .await;
            return;
        }

        if let Some(reply) = msg.reply_to_message.as_ref() {
            let key = (msg.chat.id, reply.message_id);
            if let Some(conv_id) = state.dm_reply_map.read().await.get(&key).cloned() {
                if let Err(err) = state
                    .panel
                    .send_chat(
                        from.id,
                        &from.display_name(),
                        &msg.message_id.to_string(),
                        text,
                        Some(&conv_id),
                    )
                    .await
                {
                    let _ = state
                        .tg
                        .send_message(
                            msg.chat.id,
                            &format!("⚠️ Не удалось отправить сообщение в чат сайта: {}", escape_html(&err.to_string())),
                            None,
                        )
                        .await;
                }
                return;
            }
            if let Some(target_tg_id) = state.ticket_reply_map.read().await.get(&key).copied() {
                let _ = state
                    .tg
                    .send_message(
                        target_tg_id,
                        &format!("💬 <b>Ответ поддержки:</b>\n{}", escape_html(text)),
                        None,
                    )
                    .await;
                let _ = state
                    .tg
                    .send_message(msg.chat.id, "✅ Ответ отправлен игроку.", None)
                    .await;
                return;
            }
        }
        return;
    }

    // Non-command message in the configured group -> relay to Minecraft & web global chat.
    let active_group = *state.runtime_group_id.read().await;
    if active_group == Some(msg.chat.id) && state.panel.is_configured() {
        if let Err(err) = state
            .panel
            .send_chat(
                from.id,
                &from.display_name(),
                &msg.message_id.to_string(),
                text,
                None,
            )
            .await
        {
            warn!(error = %err, chat = msg.chat.id, "Failed to relay Telegram group message");
        }
    }
}

async fn handle_menu_button(
    state: &AppState,
    msg: &TgMessage,
    from: &tg::TgUser,
    text: &str,
    is_owner: bool,
) -> bool {
    match text {
        BTN_GAME => {
            let _ = state
                .tg
                .send_message_with_reply_keyboard(
                    msg.chat.id,
                    "🎮 <b>Игровое меню</b>",
                    game_menu_keyboard(),
                )
                .await;
            true
        }
        BTN_ACCOUNT => {
            let _ = state
                .tg
                .send_message_with_reply_keyboard(
                    msg.chat.id,
                    "👤 <b>Аккаунт Oasis Aero</b>",
                    account_menu_keyboard(),
                )
                .await;
            true
        }
        BTN_SUPPORT => {
            let _ = state
                .tg
                .send_message_with_reply_keyboard(
                    msg.chat.id,
                    "🎫 <b>Поддержка</b>",
                    support_menu_keyboard(),
                )
                .await;
            true
        }
        BTN_HELP => {
            handle_help(state, msg, from.id).await;
            true
        }
        BTN_ADMIN if is_owner => {
            let _ = state
                .tg
                .send_message_with_reply_keyboard(
                    msg.chat.id,
                    "⚙️ <b>Админ-панель</b>",
                    admin_menu_keyboard(),
                )
                .await;
            true
        }
        BTN_ONLINE => {
            handle_online(state, &msg.chat.id).await;
            true
        }
        BTN_MARKET => {
            handle_market(state, &msg.chat.id).await;
            true
        }
        BTN_MY_STATS => {
            handle_stats(state, msg, from.id, "").await;
            true
        }
        BTN_NICK_STATS => {
            state
                .pending_input
                .write()
                .await
                .insert(from.id, PendingInput::StatsByNick);
            let _ = state
                .tg
                .send_message_with_reply_keyboard(
                    msg.chat.id,
                    "🔎 Введите ник игрока Minecraft:",
                    cancel_keyboard(),
                )
                .await;
            true
        }
        BTN_LINK => {
            state
                .pending_input
                .write()
                .await
                .insert(from.id, PendingInput::LinkCode);
            let _ = state
                .tg
                .send_message_with_reply_keyboard(
                    msg.chat.id,
                    "🔗 Введите одноразовый код из личного кабинета <b>oasisaero.ru/cabinet</b>:",
                    cancel_keyboard(),
                )
                .await;
            true
        }
        BTN_WEBSITE => {
            let _ = state
                .tg
                .send_message(
                    msg.chat.id,
                    "🌐 Веб-панель: <a href=\"https://oasisaero.ru/cabinet\">https://oasisaero.ru/cabinet</a>",
                    None,
                )
                .await;
            true
        }
        BTN_CREATE_TICKET => {
            state
                .pending_input
                .write()
                .await
                .insert(from.id, PendingInput::TicketText);
            let _ = state
                .tg
                .send_message_with_reply_keyboard(
                    msg.chat.id,
                    "📝 Опишите вашу проблему или вопрос одним сообщением:",
                    cancel_keyboard(),
                )
                .await;
            true
        }
        BTN_ADM_BROADCAST if is_owner => {
            state
                .pending_input
                .write()
                .await
                .insert(from.id, PendingInput::AdminBroadcast);
            let _ = state
                .tg
                .send_message_with_reply_keyboard(
                    msg.chat.id,
                    "📢 Введите текст объявления для всего сервера:",
                    cancel_keyboard(),
                )
                .await;
            true
        }
        BTN_ADM_CONSOLE if is_owner => {
            state
                .pending_input
                .write()
                .await
                .insert(from.id, PendingInput::AdminConsole);
            let _ = state
                .tg
                .send_message_with_reply_keyboard(
                    msg.chat.id,
                    "⚙️ Введите команду для консоли сервера (без <code>/</code>):",
                    cancel_keyboard(),
                )
                .await;
            true
        }
        BTN_ADM_WL_LIST if is_owner => {
            handle_whitelist(state, msg, from.id, "list").await;
            true
        }
        BTN_ADM_WL_ADD if is_owner => {
            state
                .pending_input
                .write()
                .await
                .insert(from.id, PendingInput::AdminWhitelistAdd);
            let _ = state
                .tg
                .send_message_with_reply_keyboard(
                    msg.chat.id,
                    "➕ Введите ник игрока для добавления в whitelist:",
                    cancel_keyboard(),
                )
                .await;
            true
        }
        BTN_ADM_WL_REMOVE if is_owner => {
            state
                .pending_input
                .write()
                .await
                .insert(from.id, PendingInput::AdminWhitelistRemove);
            let _ = state
                .tg
                .send_message_with_reply_keyboard(
                    msg.chat.id,
                    "➖ Введите ник игрока для удаления из whitelist:",
                    cancel_keyboard(),
                )
                .await;
            true
        }
        _ => false,
    }
}

async fn handle_help(state: &AppState, msg: &TgMessage, user_id: i64) {
    let is_owner = state.config.is_owner(user_id);
    let mut text = String::from(
        "🌐 <b>Oasis Aero Bot</b>\n\n\
         <b>Команды игроков:</b>\n\
         /link <code>КОД</code> — привязать аккаунт сайта\n\
         /online — статус сервера, версия, TPS и игроки\n\
         /stats [ник] — статистика игрока\n\
         /market — актуальные лоты маркетплейса\n\
         /ticket текст — отправить тикет в поддержку\n\n\
         <i>Отвечайте (Reply) на входящие ЛС с сайта, чтобы отвечать прямо из Telegram.</i>",
    );
    if is_owner {
        text.push_str(
            "\n\n<b>Команды владельца:</b>\n\
             /console команда — выполнить в консоли\n\
             /broadcast текст — объявление на сервер\n\
             /whitelist add|remove|list|reload [ник]\n\
             /mute [мин] / /kick / /ban (ответом в группе)",
        );
    }
    if matches!(msg.chat.kind.as_str(), "group" | "supergroup") {
        let _ = state.tg.send_message(msg.chat.id, &text, None).await;
    } else {
        let menu = main_menu_keyboard(is_owner);
        let _ = state
            .tg
            .send_message_with_reply_keyboard(msg.chat.id, &text, &menu)
            .await;
    }
}

async fn handle_link(state: &AppState, msg: &TgMessage, from: &tg::TgUser, code: &str) {
    let clean = code.trim();
    if clean.is_empty() {
        let _ = state
            .tg
            .send_message(
                msg.chat.id,
                "Использование: <code>/link КОД</code>\nПолучить код можно в личном кабинете на <b>oasisaero.ru/cabinet</b>.",
                None,
            )
            .await;
        return;
    }

    match state
        .panel
        .claim_link(clean, from.id, &from.display_name())
        .await
    {
        Ok(login) => {
            let _ = state
                .tg
                .send_message(
                    msg.chat.id,
                    &format!(
                        "✅ Аккаунт Telegram успешно привязан к <b>{}</b>!\n\
                         Теперь вам будут приходить уведомления о приватах, посылках и ЛС с сайта.",
                        escape_html(&login)
                    ),
                    None,
                )
                .await;
        }
        Err(PanelError::NotFound) => {
            let _ = state
                .tg
                .send_message(msg.chat.id, "❌ Код не найден, истёк или уже использован.", None)
                .await;
        }
        Err(PanelError::Conflict) => {
            let _ = state
                .tg
                .send_message(
                    msg.chat.id,
                    "⚠️ Этот аккаунт Telegram уже привязан к другому профилю на сайте.",
                    None,
                )
                .await;
        }
        Err(err) => {
            warn!(error = %err, "Telegram link claim failed");
            let _ = state
                .tg
                .send_message(msg.chat.id, "⚠️ Не удалось привязать аккаунт. Попробуйте позже.", None)
                .await;
        }
    }
}

async fn handle_online(state: &AppState, chat_id: &i64) {
    match state.panel.online().await {
        Ok(res) => {
            let _ = state
                .tg
                .send_message(*chat_id, &format_online_html(&res), None)
                .await;
        }
        Err(err) => {
            warn!(error = %err, "Failed to fetch online status");
            let _ = state
                .tg
                .send_message(*chat_id, "⚠️ Не удалось получить статус сервера.", None)
                .await;
        }
    }
}

async fn handle_stats(state: &AppState, msg: &TgMessage, user_id: i64, args: &str) {
    let trimmed = args.trim();
    let res = if trimmed.is_empty() {
        state.panel.stats(Some(user_id), None).await
    } else {
        state.panel.stats(None, Some(trimmed)).await
    };
    match res {
        Ok(data) if data.linked && !data.accounts.is_empty() => {
            let mut out = String::from("📊 <b>Статистика игрока</b>\n");
            for acc in data.accounts.iter().take(3) {
                let km = (acc.distance_cm as f64) / 100_000.0;
                out.push_str(&format!(
                    "\n👤 <b>{}</b>\n\
                     ⏱ Время: <b>{}</b>\n\
                     🧱 Поставлено / сломано: <b>{} / {}</b>\n\
                     ⚔️ Мобов: <b>{}</b> · 💀 Смертей: <b>{}</b>\n\
                     🚶 Пройдено: <b>{km:.2} км</b> · 🔨 Скрафчено: <b>{}</b> · 🏆 Достижений: <b>{}</b>\n",
                    escape_html(&acc.username),
                    format_playtime(acc.play_seconds),
                    acc.blocks_placed,
                    acc.blocks_broken,
                    acc.mobs_killed,
                    acc.deaths,
                    acc.items_crafted,
                    acc.advancements,
                ));
            }
            let _ = state.tg.send_message(msg.chat.id, &out, None).await;
        }
        Ok(_) => {
            let hint = if trimmed.is_empty() {
                "Ваш Telegram не привязан к сайту. Используйте <code>/link КОД</code> или <code>/stats ник</code>."
            } else {
                "Игрок не найден в статистике."
            };
            let _ = state.tg.send_message(msg.chat.id, hint, None).await;
        }
        Err(err) => {
            warn!(error = %err, "Failed to fetch stats");
            let _ = state
                .tg
                .send_message(msg.chat.id, "⚠️ Не удалось получить статистику.", None)
                .await;
        }
    }
}

async fn handle_market(state: &AppState, chat_id: &i64) {
    match state.panel.market().await {
        Ok(res) => {
            let mut out = format!("🛒 <b>Маркетплейс — {} активных лотов</b>\n", res.total_active);
            if res.listings.is_empty() {
                out.push_str("\nАктивных лотов пока нет.");
            } else {
                out.push('\n');
                for item in &res.listings {
                    let title = item
                        .display_name
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .or(item.item_key.as_deref())
                        .unwrap_or("Предмет");
                    let mut prices = Vec::new();
                    if let Some(u) = item.unit_price {
                        prices.push(format!("{u}/шт"));
                    }
                    if let Some(l) = item.lot_price {
                        prices.push(format!("{l} за лот"));
                    }
                    let price_str = if prices.is_empty() {
                        "—".to_string()
                    } else {
                        prices.join(" · ")
                    };
                    out.push_str(&format!(
                        "• <b>{}</b> ×{} — {} <i>({})</i>\n",
                        escape_html(title),
                        item.remaining,
                        price_str,
                        escape_html(&item.seller)
                    ));
                }
            }
            let _ = state.tg.send_message(*chat_id, &out, None).await;
        }
        Err(err) => {
            warn!(error = %err, "Failed to fetch market");
            let _ = state
                .tg
                .send_message(*chat_id, "⚠️ Не удалось загрузить маркетплейс.", None)
                .await;
        }
    }
}

async fn handle_ticket(state: &AppState, msg: &TgMessage, from: &tg::TgUser, args: &str) {
    let body = args.trim();
    if body.is_empty() {
        let _ = state
            .tg
            .send_message(msg.chat.id, "Использование: <code>/ticket описание проблемы</code>", None)
            .await;
        return;
    }
    let owner_text = format!(
        "🎫 <b>Новый тикет</b>\n<b>От:</b> {} (<code>{}</code>)\n\n{}\n\n<i>Ответьте (Reply) на это сообщение, чтобы ответить игроку.</i>",
        escape_html(&from.display_name()),
        from.id,
        escape_html(body)
    );
    let buttons = vec![vec![InlineButton {
        text: "Закрыть тикет".to_string(),
        callback_data: format!("ticket:close:{}", from.id),
    }]];
    for &owner_id in &state.config.owner_ids {
        if let Ok(sent) = state.tg.send_message(owner_id, &owner_text, Some(buttons.clone())).await {
            state
                .ticket_reply_map
                .write()
                .await
                .insert((owner_id, sent.message_id), from.id);
        }
    }
    let _ = state
        .tg
        .send_message(
            msg.chat.id,
            "✅ Тикет отправлен в поддержку. Ответ придёт сюда в личку.",
            None,
        )
        .await;
}

async fn handle_console(state: &AppState, msg: &TgMessage, user_id: i64, args: &str) {
    if !state.config.is_owner(user_id) {
        let _ = state
            .tg
            .send_message(msg.chat.id, "⛔ Команда доступна только владельцу.", None)
            .await;
        return;
    }
    let cmd = args.trim();
    if cmd.is_empty() {
        let _ = state
            .tg
            .send_message(msg.chat.id, "Использование: <code>/console команда</code>", None)
            .await;
        return;
    }
    let actor = format!("tg:{user_id}");
    match state.panel.admin_console(cmd, &actor).await {
        Ok(lines) => {
            let body = if lines.is_empty() {
                "Команда отправлена, ответ пуст.".to_string()
            } else {
                let joined = lines.join("\n");
                let trunc: String = joined.chars().take(3000).collect();
                format!("<pre>{}</pre>", escape_html(&trunc))
            };
            let _ = state
                .tg
                .send_message(msg.chat.id, &format!("⚙️ <b>/{}</b>\n{body}", escape_html(cmd)), None)
                .await;
        }
        Err(err) => {
            let _ = state
                .tg
                .send_message(msg.chat.id, &format!("⚠️ Ошибка: {}", escape_html(&err.to_string())), None)
                .await;
        }
    }
}

async fn handle_broadcast(state: &AppState, msg: &TgMessage, user_id: i64, args: &str) {
    if !state.config.is_owner(user_id) {
        let _ = state
            .tg
            .send_message(msg.chat.id, "⛔ Команда доступна только владельцу.", None)
            .await;
        return;
    }
    let text = args.trim();
    if text.is_empty() {
        let _ = state
            .tg
            .send_message(msg.chat.id, "Использование: <code>/broadcast текст</code>", None)
            .await;
        return;
    }
    let actor = format!("tg:{user_id}");
    match state.panel.admin_broadcast(text, &actor).await {
        Ok(()) => {
            let _ = state
                .tg
                .send_message(msg.chat.id, &format!("📢 Отправлено: <b>{}</b>", escape_html(text)), None)
                .await;
        }
        Err(err) => {
            let _ = state
                .tg
                .send_message(msg.chat.id, &format!("⚠️ Ошибка: {}", escape_html(&err.to_string())), None)
                .await;
        }
    }
}

async fn handle_whitelist(state: &AppState, msg: &TgMessage, user_id: i64, args: &str) {
    if !state.config.is_owner(user_id) {
        let _ = state
            .tg
            .send_message(msg.chat.id, "⛔ Команда доступна только владельцу.", None)
            .await;
        return;
    }
    let mut parts = args.split_whitespace();
    let action = parts.next().unwrap_or("");
    let username = parts.next();
    if !matches!(action, "add" | "remove" | "list" | "reload") {
        let _ = state
            .tg
            .send_message(
                msg.chat.id,
                "Использование: <code>/whitelist add|remove|list|reload [ник]</code>",
                None,
            )
            .await;
        return;
    }
    let actor = format!("tg:{user_id}");
    match state.panel.admin_whitelist(action, username, &actor).await {
        Ok(lines) => {
            let out = if lines.is_empty() {
                "Готово.".to_string()
            } else {
                format!("<pre>{}</pre>", escape_html(&lines.join("\n")))
            };
            let _ = state
                .tg
                .send_message(msg.chat.id, &format!("📋 <b>whitelist {action}</b>\n{out}"), None)
                .await;
        }
        Err(err) => {
            let _ = state
                .tg
                .send_message(msg.chat.id, &format!("⚠️ Ошибка: {}", escape_html(&err.to_string())), None)
                .await;
        }
    }
}

async fn handle_mod_mute(state: &AppState, msg: &TgMessage, actor_id: i64, args: &str) {
    if !matches!(msg.chat.kind.as_str(), "group" | "supergroup") {
        return;
    }
    if !state.config.is_owner(actor_id) && !state.tg.is_chat_admin(msg.chat.id, actor_id).await {
        return;
    }
    let Some(target) = msg.reply_to_message.as_ref().and_then(|r| r.from.as_ref()) else {
        let _ = state
            .tg
            .send_message(msg.chat.id, "Ответьте (Reply) на сообщение пользователя: <code>/mute 10</code>", None)
            .await;
        return;
    };
    let minutes: i64 = args.trim().parse().unwrap_or(10).clamp(1, 40320);
    let until = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
        + minutes * 60;
    match state.tg.restrict_member(msg.chat.id, target.id, until).await {
        Ok(()) => {
            let _ = state
                .tg
                .send_message(
                    msg.chat.id,
                    &format!("🔇 <b>{}</b> замьючен на {minutes} мин.", escape_html(&target.display_name())),
                    None,
                )
                .await;
        }
        Err(err) => {
            warn!(error = %err, "Failed to mute TG member");
        }
    }
}

async fn handle_mod_kick(state: &AppState, msg: &TgMessage, actor_id: i64) {
    if !matches!(msg.chat.kind.as_str(), "group" | "supergroup") {
        return;
    }
    if !state.config.is_owner(actor_id) && !state.tg.is_chat_admin(msg.chat.id, actor_id).await {
        return;
    }
    let Some(target) = msg.reply_to_message.as_ref().and_then(|r| r.from.as_ref()) else {
        let _ = state
            .tg
            .send_message(msg.chat.id, "Ответьте (Reply) на сообщение пользователя для /kick.", None)
            .await;
        return;
    };
    if state.tg.kick_member(msg.chat.id, target.id).await.is_ok() {
        let _ = state
            .tg
            .send_message(
                msg.chat.id,
                &format!("👢 <b>{}</b> кикнут.", escape_html(&target.display_name())),
                None,
            )
            .await;
    }
}

async fn handle_mod_ban(state: &AppState, msg: &TgMessage, actor_id: i64) {
    if !matches!(msg.chat.kind.as_str(), "group" | "supergroup") {
        return;
    }
    if !state.config.is_owner(actor_id) && !state.tg.is_chat_admin(msg.chat.id, actor_id).await {
        return;
    }
    let Some(target) = msg.reply_to_message.as_ref().and_then(|r| r.from.as_ref()) else {
        let _ = state
            .tg
            .send_message(msg.chat.id, "Ответьте (Reply) на сообщение пользователя для /ban.", None)
            .await;
        return;
    };
    if state.tg.ban_member(msg.chat.id, target.id).await.is_ok() {
        let _ = state
            .tg
            .send_message(
                msg.chat.id,
                &format!("🔨 <b>{}</b> забанен.", escape_html(&target.display_name())),
                None,
            )
            .await;
    }
}

fn report_buttons(report_id: &str, status: &str) -> Option<Vec<Vec<InlineButton>>> {
    if matches!(status, "resolved" | "dismissed") {
        return None;
    }
    let mut row = Vec::new();
    if status != "reviewed" {
        row.push(InlineButton {
            text: "В работу".to_string(),
            callback_data: format!("report:{report_id}:reviewed"),
        });
    }
    row.push(InlineButton {
        text: "Решено".to_string(),
        callback_data: format!("report:{report_id}:resolved"),
    });
    row.push(InlineButton {
        text: "Отклонить".to_string(),
        callback_data: format!("report:{report_id}:dismissed"),
    });
    Some(vec![row])
}

async fn handle_callback(state: Arc<AppState>, cb: TgCallbackQuery) {
    let data = cb.data.as_deref().unwrap_or("");
    if !state.config.is_owner(cb.from.id) {
        let _ = state.tg.answer_callback(&cb.id, Some("Только для владельца")).await;
        return;
    }

    if let Some(target_str) = data.strip_prefix("ticket:close:") {
        if let Ok(target_id) = target_str.parse::<i64>() {
            let _ = state
                .tg
                .send_message(target_id, "🔒 Ваш тикет закрыт поддержкой.", None)
                .await;
        }
        if let Some(m) = cb.message.as_ref() {
            let base = m.text.as_deref().unwrap_or("Тикет");
            let _ = state
                .tg
                .edit_message_text(
                    m.chat.id,
                    m.message_id,
                    &format!("{}\n\n🔒 <b>Закрыт</b>", escape_html(base)),
                    None,
                )
                .await;
        }
        let _ = state.tg.answer_callback(&cb.id, Some("Тикет закрыт")).await;
        return;
    }

    if let Some(rest) = data.strip_prefix("report:") {
        if let Some((report_id, status)) = rest.split_once(':') {
            let actor = format!("tg:{}", cb.from.display_name());
            match state.panel.set_report_status(report_id, status, &actor).await {
                Ok(()) => {
                    let label = match status {
                        "reviewed" => "В работе",
                        "resolved" => "Решено",
                        "dismissed" => "Отклонено",
                        _ => status,
                    };
                    if let Some(m) = cb.message.as_ref() {
                        let base = m.text.as_deref().unwrap_or("Жалоба");
                        let _ = state
                            .tg
                            .edit_message_text(
                                m.chat.id,
                                m.message_id,
                                &format!("{}\n\n<b>Статус:</b> {label}", escape_html(base)),
                                report_buttons(report_id, status),
                            )
                            .await;
                    }
                    let _ = state.tg.answer_callback(&cb.id, Some(label)).await;
                }
                Err(err) => {
                    warn!(error = %err, "Failed to update report status from TG");
                    let _ = state.tg.answer_callback(&cb.id, Some("Ошибка обновления")).await;
                }
            }
        }
    }
}

async fn dm_notifications_loop(state: Arc<AppState>) {
    let mut interval = tokio::time::interval(Duration::from_secs(30));
    loop {
        interval.tick().await;
        let items = match state.panel.pending_notifications().await {
            Ok(list) => list,
            Err(err) => {
                warn!(error = %err, "Failed to poll TG DM notifications");
                continue;
            }
        };
        if items.is_empty() {
            continue;
        }
        let mut acked = Vec::with_capacity(items.len());
        for item in items {
            let icon = match item.kind.as_str() {
                "breach" => "🚨",
                "fuel_low" => "⛽",
                "parcel" => "📦",
                _ => "🔔",
            };
            let html = format!(
                "{icon} <b>{}</b>\n{}",
                escape_html(&item.title),
                escape_html(&item.message)
            );
            match state.tg.send_message(item.telegram_id, &html, None).await {
                Ok(_) => acked.push(item.dedupe_key),
                Err(err) if err.contains("blocked") || err.contains("chat not found") => {
                    warn!(user = item.telegram_id, error = %err, "TG user unavailable; skipping notification");
                    acked.push(item.dedupe_key);
                }
                Err(err) => {
                    warn!(user = item.telegram_id, error = %err, "Failed to send TG DM notification");
                }
            }
        }
        let _ = state.panel.ack_notifications(&acked).await;
    }
}

async fn reports_loop(state: Arc<AppState>) {
    let mut interval = tokio::time::interval(Duration::from_secs(20));
    loop {
        interval.tick().await;
        if state.config.owner_ids.is_empty() {
            continue;
        }
        let reports = match state.panel.pending_reports().await {
            Ok(list) => list,
            Err(err) => {
                warn!(error = %err, "Failed to poll TG pending reports");
                continue;
            }
        };
        for r in reports {
            let kind_label = match r.kind.as_str() {
                "player" => "Жалоба на игрока",
                "bug" => "Баг-репорт",
                _ => "Обращение",
            };
            let mut text = format!(
                "🚨 <b>{kind_label}: {}</b>\n<b>От:</b> {}\n",
                escape_html(&r.subject),
                escape_html(&r.reporter)
            );
            if let Some(target) = r.target_username.as_deref() {
                text.push_str(&format!("<b>На кого:</b> {}\n", escape_html(target)));
            }
            let body_trim: String = r.body.chars().take(1500).collect();
            text.push_str(&format!("\n{}", escape_html(&body_trim)));

            for &owner_id in &state.config.owner_ids {
                if let Ok(sent) = state
                    .tg
                    .send_message(owner_id, &text, report_buttons(&r.id, "open"))
                    .await
                {
                    let _ = state.panel.ack_report(&r.id, owner_id, sent.message_id).await;
                    break;
                }
            }
        }
    }
}

async fn chat_bridge_loop(state: Arc<AppState>) {
    let mut interval = tokio::time::interval(Duration::from_secs(3));
    loop {
        interval.tick().await;
        let res = match state.panel.poll_chat(50).await {
            Ok(r) => r,
            Err(err) => {
                warn!(error = %err, "Failed to poll TG chat bridge");
                continue;
            }
        };
        if res.messages.is_empty() {
            if res.max_id > 0 {
                let _ = state.panel.ack_chat(res.max_id).await;
            }
            continue;
        }

        let group_id = *state.runtime_group_id.read().await;
        for msg in res.messages {
            if let Some(conv_id) = msg.conversation_id.as_deref() {
                let title = msg.conversation_title.as_deref().unwrap_or("ЛС");
                let html = format!(
                    "✉️ <i>{}</i>\n<b>{}:</b> {}\n\n<i>Ответьте (Reply) на это сообщение, чтобы ответить.</i>",
                    escape_html(title),
                    escape_html(&msg.sender_name),
                    escape_html(&msg.text)
                );
                for &tg_id in &msg.participant_telegram_ids {
                    if let Ok(sent) = state.tg.send_message(tg_id, &html, None).await {
                        state
                            .dm_reply_map
                            .write()
                            .await
                            .insert((tg_id, sent.message_id), conv_id.to_string());
                    }
                }
            } else if let Some(gid) = group_id {
                let source_tag = match msg.source.as_str() {
                    "game" => "[Игра] ",
                    "web" => "[Сайт] ",
                    "discord" => "[DS] ",
                    "system" => "[Система] ",
                    _ => "",
                };
                let html = format!(
                    "{source_tag}<b>{}:</b> {}",
                    escape_html(&msg.sender_name),
                    escape_html(&msg.text)
                );
                if let Err(err) = state.tg.send_message(gid, &html, None).await {
                    warn!(error = %err, chat = gid, "Failed to relay global chat to Telegram group");
                }
            }
        }

        let _ = state.panel.ack_chat(res.max_id).await;
    }
}
