use chrono::{Duration, Utc};
use poise::serenity_prelude::{
    self as serenity, ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateMessage,
    CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, GetMessages, Member,
    Timestamp, User,
};
use tracing::warn;

use crate::{Context, Error};

pub const AERO_BLUE: u32 = 0x2B90FF;
pub const AERO_GREEN: u32 = 0x22C55E;
pub const AERO_WARN: u32 = 0xF59E0B;
pub const AERO_DANGER: u32 = 0xEF4444;

async fn log_mod_action(
    ctx: Context<'_>,
    title: &str,
    color: u32,
    description: String,
) {
    let Some(channel_id) = ctx.data().config.channel_mod_log_id else {
        return;
    };

    let embed = CreateEmbed::new()
        .title(title)
        .description(description)
        .color(color)
        .timestamp(Timestamp::now());

    if let Err(err) = channel_id
        .send_message(ctx.serenity_context(), CreateMessage::new().embed(embed))
        .await
    {
        warn!(error = %err, channel = %channel_id, "Failed to send moderation log");
    }
}

/// Опубликовать панель правил с кнопкой получения роли @Player
#[poise::command(
    slash_command,
    rename = "setup-rules",
    guild_only,
    required_permissions = "ADMINISTRATOR",
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn setup_rules(ctx: Context<'_>) -> Result<(), Error> {
    let embed = CreateEmbed::new()
        .title("📜 Правила сервера")
        .color(AERO_BLUE)
        .description(
            "📜 Уважение и честная игра — основа нашего сообщества. \
            Нажимая кнопку ниже, вы соглашаетесь с этими правилами:\n\n\
            **1. Общение**\n\
            Запрещено:\n\
            - Жёсткая травля и дискриминация.\n\
            - Чрезмерный спам, флуд и злоупотребление пингами.\n\
            - Контент 18+, шок-контент, контент нарушающий действующее законодательство Российской Федерации.\n\n\
            **2. Игровой процесс**\n\
            Запрещены любые читы, X-Ray, дюпы, багоюз и стороннее ПО, дающее преимущество.\n\n\
            **3. Безопасность и привязка**\n\
            Не передавайте свой аккаунт и коды привязки третьим лицам.\n\
            Администрация никогда не просит ваш пароль от сайта или игры.\n\n\
            **4. Решения команды**\n\
            Спорные ситуации разбираются через открытие тикета на сайте.\n\
            Модераторы оставляют за собой право выдать наказание по ситуации, если она явно вредит серверу.",
        );

    let components = vec![CreateActionRow::Buttons(vec![CreateButton::new(
        "rules:accept",
    )
    .label("Принять правила")
    .style(ButtonStyle::Success)])];

    ctx.channel_id()
        .send_message(
            ctx.serenity_context(),
            CreateMessage::new().embed(embed).components(components),
        )
        .await?;

    ctx.send(
        poise::CreateReply::default()
            .content("Панель правил опубликована.")
            .ephemeral(true),
    )
    .await?;

    Ok(())
}

/// Опубликовать панель создания тикетов
#[poise::command(
    slash_command,
    rename = "setup-tickets",
    guild_only,
    required_permissions = "ADMINISTRATOR",
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn setup_tickets(ctx: Context<'_>) -> Result<(), Error> {
    let embed = CreateEmbed::new()
        .title("🎫 Поддержка")
        .color(AERO_BLUE)
        .description(
            "Нужна помощь команды? Выберите категорию обращения ниже — \
            бот создаст приватную ветку для вас и модераторов.",
        );

    let options = vec![
        CreateSelectMenuOption::new("Баг / тех. проблема", "bug")
            .description("Ошибки на сервере Minecraft или веб-панели"),
        CreateSelectMenuOption::new("Жалоба", "report")
            .description("Нарушение правил игроком или спорная ситуация"),
        CreateSelectMenuOption::new("Привязка аккаунта", "link")
            .description("Проблемы с кодом или входом в аккаунт"),
        CreateSelectMenuOption::new("Другое", "other")
            .description("Прочие вопросы к администрации"),
    ];

    let menu = CreateSelectMenu::new(
        "ticket:create",
        CreateSelectMenuKind::String { options },
    )
    .placeholder("Выберите категорию тикета…");

    let components = vec![CreateActionRow::SelectMenu(menu)];

    ctx.channel_id()
        .send_message(
            ctx.serenity_context(),
            CreateMessage::new().embed(embed).components(components),
        )
        .await?;

    ctx.send(
        poise::CreateReply::default()
            .content("Панель тикетов опубликована.")
            .ephemeral(true),
    )
    .await?;

    Ok(())
}

/// Выдать тайм-аут (мут) участнику
#[poise::command(
    slash_command,
    guild_only,
    required_permissions = "MODERATE_MEMBERS",
    default_member_permissions = "MODERATE_MEMBERS"
)]
pub async fn mute(
    ctx: Context<'_>,
    #[description = "Участник"] mut user: Member,
    #[description = "Длительность в минутах (1–40320)"]
    #[min = 1]
    #[max = 40320]
    minutes: i64,
    #[description = "Причина"] reason: Option<String>,
) -> Result<(), Error> {
    let until_dt = Utc::now() + Duration::minutes(minutes);
    let until = Timestamp::from_unix_timestamp(until_dt.timestamp())?;
    let reason_text = reason.unwrap_or_else(|| "Не указана".to_string());

    user.disable_communication_until_datetime(ctx.serenity_context(), until)
        .await?;

    let msg = format!(
        "🔇 Участник <@{}> замьючен на **{} мин.**\nПричина: {}",
        user.user.id, minutes, reason_text
    );

    ctx.send(poise::CreateReply::default().content(&msg).ephemeral(true))
        .await?;

    log_mod_action(
        ctx,
        "🔇 Мут",
        AERO_WARN,
        format!(
            "**Модератор:** <@{}>\n**Участник:** <@{}> (`{}`)\n**Срок:** {} мин.\n**Причина:** {}",
            ctx.author().id,
            user.user.id,
            user.user.id,
            minutes,
            reason_text
        ),
    )
    .await;

    Ok(())
}

/// Кикнуть участника с сервера
#[poise::command(
    slash_command,
    guild_only,
    required_permissions = "KICK_MEMBERS",
    default_member_permissions = "KICK_MEMBERS"
)]
pub async fn kick(
    ctx: Context<'_>,
    #[description = "Участник"] user: Member,
    #[description = "Причина"] reason: Option<String>,
) -> Result<(), Error> {
    let reason_text = reason.unwrap_or_else(|| "Не указана".to_string());
    let target_id = user.user.id;

    user.kick_with_reason(ctx.serenity_context(), &reason_text)
        .await?;

    let msg = format!(
        "👢 Участник <@{}> кикнут.\nПричина: {}",
        target_id, reason_text
    );

    ctx.send(poise::CreateReply::default().content(&msg).ephemeral(true))
        .await?;

    log_mod_action(
        ctx,
        "👢 Кик",
        AERO_WARN,
        format!(
            "**Модератор:** <@{}>\n**Участник:** <@{}> (`{}`)\n**Причина:** {}",
            ctx.author().id,
            target_id,
            target_id,
            reason_text
        ),
    )
    .await;

    Ok(())
}

/// Забанить пользователя на сервере
#[poise::command(
    slash_command,
    guild_only,
    required_permissions = "BAN_MEMBERS",
    default_member_permissions = "BAN_MEMBERS"
)]
pub async fn ban(
    ctx: Context<'_>,
    #[description = "Пользователь"] user: User,
    #[description = "Причина"] reason: Option<String>,
) -> Result<(), Error> {
    let guild_id = ctx
        .guild_id()
        .ok_or("Команда доступна только на сервере")?;
    let reason_text = reason.unwrap_or_else(|| "Не указана".to_string());

    guild_id
        .ban_with_reason(ctx.serenity_context(), user.id, 0, &reason_text)
        .await?;

    let msg = format!(
        "🔨 Пользователь <@{}> забанен.\nПричина: {}",
        user.id, reason_text
    );

    ctx.send(poise::CreateReply::default().content(&msg).ephemeral(true))
        .await?;

    log_mod_action(
        ctx,
        "🔨 Бан",
        AERO_DANGER,
        format!(
            "**Модератор:** <@{}>\n**Пользователь:** <@{}> (`{}`)\n**Причина:** {}",
            ctx.author().id,
            user.id,
            user.id,
            reason_text
        ),
    )
    .await;

    Ok(())
}

/// Удалить последние сообщения в текущем канале
#[poise::command(
    slash_command,
    guild_only,
    required_permissions = "MANAGE_MESSAGES",
    default_member_permissions = "MANAGE_MESSAGES"
)]
pub async fn clear(
    ctx: Context<'_>,
    #[description = "Количество сообщений (1–100)"]
    #[min = 1]
    #[max = 100]
    amount: u8,
) -> Result<(), Error> {
    let channel_id = ctx.channel_id();
    let messages = channel_id
        .messages(ctx.serenity_context(), GetMessages::new().limit(amount))
        .await?;
    let ids: Vec<serenity::MessageId> = messages.iter().map(|m| m.id).collect();
    let count = ids.len();

    if !ids.is_empty() {
        channel_id
            .delete_messages(ctx.serenity_context(), ids)
            .await?;
    }

    let msg = format!("🧹 Удалено сообщений: **{}**.", count);
    ctx.send(poise::CreateReply::default().content(&msg).ephemeral(true))
        .await?;

    log_mod_action(
        ctx,
        "🧹 Очистка чата",
        AERO_BLUE,
        format!(
            "**Модератор:** <@{}>\n**Канал:** <#{}>\n**Удалено:** {}",
            ctx.author().id,
            channel_id,
            count
        ),
    )
    .await;

    Ok(())
}

pub const AERO_CYAN: u32 = 0x38BDF8;

fn format_playtime(total_seconds: i64) -> String {
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    if hours > 0 {
        format!("{hours} ч {minutes} мин")
    } else {
        format!("{minutes} мин")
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

pub fn build_online_embed(res: &crate::panel::OnlineResponse) -> CreateEmbed {
    let version = clean_server_version(&res.server_version);

    if !res.online {
        return CreateEmbed::new()
            .title("🔴 Сервер оффлайн")
            .color(AERO_DANGER)
            .description(format!(
                "Игровой сервер сейчас не отвечает.\n**Версия:** {version}"
            ))
            .timestamp(Timestamp::now());
    }

    let tps_line = res
        .tps
        .map(|t| format!("{t:.1}"))
        .unwrap_or_else(|| "—".to_string());

    let players_text = if res.players.is_empty() {
        "Сейчас никого нет онлайн.".to_string()
    } else {
        res.players
            .iter()
            .take(25)
            .map(|p| {
                let mut extra = Vec::new();
                if let Some(w) = p.world.as_deref() {
                    extra.push(w.to_string());
                }
                if let Some(ms) = p.ping {
                    extra.push(format!("{ms} мс"));
                }
                if extra.is_empty() {
                    format!("• **{}**", p.username)
                } else {
                    format!("• **{}** ({})", p.username, extra.join(", "))
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    CreateEmbed::new()
        .title(format!("🟢 Сервер онлайн — {} игроков", res.players.len()))
        .color(AERO_GREEN)
        .field("Версия", version, true)
        .field("TPS", tps_line, true)
        .field("Игроки", players_text, false)
        .timestamp(Timestamp::now())
}

/// Статус сервера Minecraft и список игроков онлайн
#[poise::command(slash_command)]
pub async fn online(ctx: Context<'_>) -> Result<(), Error> {
    let res = match ctx.data().panel.online().await {
        Ok(r) => r,
        Err(err) => {
            warn!(error = %err, "Failed to query online status from panel");
            ctx.send(
                poise::CreateReply::default()
                    .content("⚠️ Не удалось получить статус сервера от веб-панели.")
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
    };

    ctx.send(poise::CreateReply::default().embed(build_online_embed(&res)))
        .await?;
    Ok(())
}

/// Опубликовать автообновляемое табло статуса сервера
#[poise::command(
    slash_command,
    rename = "setup-status",
    guild_only,
    required_permissions = "ADMINISTRATOR",
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn setup_status(ctx: Context<'_>) -> Result<(), Error> {
    let res = match ctx.data().panel.online().await {
        Ok(r) => r,
        Err(err) => {
            warn!(error = %err, "Failed to query online status for status board");
            ctx.send(
                poise::CreateReply::default()
                    .content("⚠️ Не удалось получить статус сервера от веб-панели.")
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
    };

    let msg = ctx
        .channel_id()
        .send_message(
            ctx.serenity_context(),
            CreateMessage::new().embed(build_online_embed(&res)),
        )
        .await?;

    ctx.data()
        .panel
        .set_kv("status_board_channel_id", &ctx.channel_id().to_string())
        .await?;
    ctx.data()
        .panel
        .set_kv("status_board_message_id", &msg.id.to_string())
        .await?;

    ctx.send(
        poise::CreateReply::default()
            .content("✅ Табло статуса создано и будет обновляться автоматически каждую минуту.")
            .ephemeral(true),
    )
    .await?;

    Ok(())
}

/// Статистика игрока (вашего привязанного аккаунта или по нику)
#[poise::command(slash_command)]
pub async fn stats(
    ctx: Context<'_>,
    #[description = "Ник игрока Minecraft (оставьте пустым для вашего аккаунта)"] player: Option<
        String,
    >,
) -> Result<(), Error> {
    let trimmed = player
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let res = match ctx
        .data()
        .panel
        .stats(
            if trimmed.is_none() {
                Some(ctx.author().id.get())
            } else {
                None
            },
            trimmed,
        )
        .await
    {
        Ok(r) => r,
        Err(err) => {
            warn!(error = %err, "Failed to query stats from panel");
            ctx.send(
                poise::CreateReply::default()
                    .content("⚠️ Не удалось получить статистику от веб-панели.")
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
    };

    if !res.linked || res.accounts.is_empty() {
        let msg = if let Some(name) = trimmed {
            format!("Игрок **{name}** не найден в статистике.")
        } else {
            "Ваш Discord не привязан к сайту (или к сайту не привязан Minecraft-аккаунт). \
             Привяжите Discord в личном кабинете на веб-панели или укажите ник: `/stats player:<ник>`."
                .to_string()
        };
        ctx.send(poise::CreateReply::default().content(msg).ephemeral(true))
            .await?;
        return Ok(());
    }

    let mut embed = CreateEmbed::new()
        .title("📊 Статистика игрока")
        .color(AERO_BLUE);

    for acc in res.accounts.iter().take(3) {
        let distance_km = (acc.distance_cm as f64) / 100_000.0;
        embed = embed.field(
            format!("👤 {}", acc.username),
            format!(
                "⏱ Время в игре: **{}**\n\
                 🧱 Поставлено / сломано: **{} / {}**\n\
                 ⚔️ Мобов убито: **{}** · 💀 Смертей: **{}**\n\
                 🚶 Пройдено: **{distance_km:.2} км** · 🔨 Скрафчено: **{}** · 🏆 Достижений: **{}**",
                format_playtime(acc.play_seconds),
                acc.blocks_placed,
                acc.blocks_broken,
                acc.mobs_killed,
                acc.deaths,
                acc.items_crafted,
                acc.advancements,
            ),
            false,
        );
    }

    ctx.send(poise::CreateReply::default().embed(embed)).await?;
    Ok(())
}

/// Актуальные лоты маркетплейса
#[poise::command(slash_command)]
pub async fn market(ctx: Context<'_>) -> Result<(), Error> {
    let res = match ctx.data().panel.market().await {
        Ok(r) => r,
        Err(err) => {
            warn!(error = %err, "Failed to query marketplace from panel");
            ctx.send(
                poise::CreateReply::default()
                    .content("⚠️ Не удалось загрузить маркетплейс с веб-панели.")
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
    };

    let description = if res.listings.is_empty() {
        "Активных лотов пока нет.".to_string()
    } else {
        res.listings
            .iter()
            .map(|item| {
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
                format!(
                    "• **{title}** ×{} — {} *(продавец: {})*",
                    item.remaining, price_str, item.seller
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    let embed = CreateEmbed::new()
        .title(format!("🛒 Маркетплейс — {} активных лотов", res.total_active))
        .color(AERO_CYAN)
        .description(description);

    ctx.send(poise::CreateReply::default().embed(embed)).await?;
    Ok(())
}

fn format_console_output(lines: &[String]) -> String {
    if lines.is_empty() {
        return "*(Команда отправлена, ответ пуст или сервер ещё отвечает.)*".to_string();
    }
    let joined = lines.join("\n");
    let truncated = if joined.chars().count() > 1700 {
        let mut s: String = joined.chars().take(1697).collect();
        s.push('…');
        s
    } else {
        joined
    };
    format!("```\n{truncated}\n```")
}

/// Выполнить команду в консоли игрового сервера (только Owner)
#[poise::command(
    slash_command,
    guild_only,
    required_permissions = "ADMINISTRATOR",
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn console(
    ctx: Context<'_>,
    #[description = "Команда консоли без /"] command: String,
) -> Result<(), Error> {
    ctx.defer_ephemeral().await?;
    let actor = ctx.author().name.clone();
    match ctx.data().panel.admin_console(&command, &actor).await {
        Ok(output) => {
            ctx.send(
                poise::CreateReply::default()
                    .content(format!("⚙️ **/{command}**\n{}", format_console_output(&output)))
                    .ephemeral(true),
            )
            .await?;
        }
        Err(err) => {
            warn!(error = %err, "Failed to execute console command via panel");
            ctx.send(
                poise::CreateReply::default()
                    .content(format!("⚠️ Ошибка выполнения команды: {err}"))
                    .ephemeral(true),
            )
            .await?;
        }
    }
    Ok(())
}

/// Отправить объявление всем игрокам на сервере (только Owner)
#[poise::command(
    slash_command,
    guild_only,
    required_permissions = "ADMINISTRATOR",
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn broadcast(
    ctx: Context<'_>,
    #[description = "Текст объявления"] message: String,
) -> Result<(), Error> {
    let actor = ctx.author().name.clone();
    match ctx.data().panel.admin_broadcast(&message, &actor).await {
        Ok(()) => {
            ctx.send(
                poise::CreateReply::default()
                    .content(format!("📢 Объявление отправлено на сервер: **{message}**"))
                    .ephemeral(true),
            )
            .await?;
        }
        Err(err) => {
            warn!(error = %err, "Failed to send broadcast via panel");
            ctx.send(
                poise::CreateReply::default()
                    .content(format!("⚠️ Не удалось отправить объявление: {err}"))
                    .ephemeral(true),
            )
            .await?;
        }
    }
    Ok(())
}

#[derive(poise::ChoiceParameter)]
pub enum WhitelistAction {
    #[name = "add"]
    Add,
    #[name = "remove"]
    Remove,
    #[name = "list"]
    List,
    #[name = "reload"]
    Reload,
}

/// Управление белым списком сервера (только Owner)
#[poise::command(
    slash_command,
    guild_only,
    required_permissions = "ADMINISTRATOR",
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn whitelist(
    ctx: Context<'_>,
    #[description = "Действие (add / remove / list / reload)"] action: WhitelistAction,
    #[description = "Ник игрока (для add / remove)"] player: Option<String>,
) -> Result<(), Error> {
    ctx.defer_ephemeral().await?;
    let action_str = match action {
        WhitelistAction::Add => "add",
        WhitelistAction::Remove => "remove",
        WhitelistAction::List => "list",
        WhitelistAction::Reload => "reload",
    };
    let actor = ctx.author().name.clone();
    match ctx
        .data()
        .panel
        .admin_whitelist(action_str, player.as_deref(), &actor)
        .await
    {
        Ok(output) => {
            ctx.send(
                poise::CreateReply::default()
                    .content(format!(
                        "📋 **whitelist {action_str}**\n{}",
                        format_console_output(&output)
                    ))
                    .ephemeral(true),
            )
            .await?;
        }
        Err(err) => {
            warn!(error = %err, "Failed to execute whitelist command via panel");
            ctx.send(
                poise::CreateReply::default()
                    .content(format!("⚠️ Не удалось обновить whitelist: {err}"))
                    .ephemeral(true),
            )
            .await?;
        }
    }
    Ok(())
}

#[derive(poise::ChoiceParameter)]
pub enum ReportKindChoice {
    #[name = "Баг на сервере"]
    Bug,
    #[name = "Жалоба на игрока"]
    Player,
    #[name = "Другое"]
    Other,
}

/// Отправить репорт в единую систему Oasis Aero (сайт, игра, Discord, Telegram)
#[poise::command(slash_command)]
pub async fn report(
    ctx: Context<'_>,
    #[description = "Тип репорта"] kind: ReportKindChoice,
    #[description = "Краткая тема (до 120 символов)"] subject: String,
    #[description = "Подробное описание"] body: String,
    #[description = "Ник игрока (обязательно для жалобы на игрока)"] target: Option<String>,
) -> Result<(), Error> {
    ctx.defer_ephemeral().await?;
    let kind_str = match kind {
        ReportKindChoice::Bug => "bug",
        ReportKindChoice::Player => "player",
        ReportKindChoice::Other => "other",
    };
    let target_clean = target
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if kind_str == "player" && target_clean.is_none() {
        ctx.send(
            poise::CreateReply::default()
                .content("⚠️ Для жалобы на игрока нужно указать параметр `target` (ник Minecraft).")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    if kind_str != "player" && target_clean.is_some() {
        ctx.send(
            poise::CreateReply::default()
                .content("⚠️ Параметр `target` указывается только для жалобы на игрока.")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }

    match ctx
        .data()
        .panel
        .create_report(
            ctx.author().id.get(),
            &ctx.author().name,
            kind_str,
            &subject,
            &body,
            target_clean,
        )
        .await
    {
        Ok(created) => {
            let short_id: String = created.id.chars().take(8).collect();
            ctx.send(
                poise::CreateReply::default()
                    .content(format!(
                        "✅ Репорт отправлен (`#{short_id}`). Его статус синхронизируется с сайтом, игрой и Telegram — уведомление придёт в ЛС."
                    ))
                    .ephemeral(true),
            )
            .await?;
        }
        Err(crate::panel::PanelError::Http(code)) if code.as_u16() == 429 => {
            ctx.send(
                poise::CreateReply::default()
                    .content("⏳ Вы уже отправляли репорт минуту назад. Подождите немного.")
                    .ephemeral(true),
            )
            .await?;
        }
        Err(crate::panel::PanelError::Http(code)) if code.as_u16() == 400 => {
            ctx.send(
                poise::CreateReply::default()
                    .content("⚠️ Проверьте тему, описание и ник игрока (3–20 символов латиницей/цифрами/`_`/`.`).")
                    .ephemeral(true),
            )
            .await?;
        }
        Err(err) => {
            warn!(error = %err, "Failed to submit report from Discord");
            ctx.send(
                poise::CreateReply::default()
                    .content(format!("⚠️ Не удалось отправить репорт: {err}"))
                    .ephemeral(true),
            )
            .await?;
        }
    }
    Ok(())
}

/// Посмотреть свои последние репорты (сайт, игра, Discord, Telegram)
#[poise::command(slash_command)]
pub async fn myreports(ctx: Context<'_>) -> Result<(), Error> {
    ctx.defer_ephemeral().await?;
    match ctx.data().panel.my_reports(ctx.author().id.get()).await {
        Ok(list) if list.is_empty() => {
            ctx.send(
                poise::CreateReply::default()
                    .content("У вас пока нет отправленных репортов.")
                    .ephemeral(true),
            )
            .await?;
        }
        Ok(list) => {
            let mut lines = Vec::with_capacity(list.len());
            for r in list {
                let status_label = match r.status.as_str() {
                    "reviewed" => "🔵 В работе",
                    "resolved" => "🟢 Решён",
                    "dismissed" => "🔴 Отклонён",
                    _ => "🟡 Открыт",
                };
                let src_label = match r.source.as_str() {
                    "game" => "🎮 Игра",
                    "discord" => "💬 Discord",
                    "telegram" => "✈️ Telegram",
                    _ => "🌐 Сайт",
                };
                let kind_label = match r.kind.as_str() {
                    "player" => "Игрок",
                    "bug" => "Баг",
                    _ => "Другое",
                };
                let target_part = r
                    .target_username
                    .as_deref()
                    .map(|t| format!(" · на `{t}`"))
                    .unwrap_or_default();
                let note_part = r
                    .status_note
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map(|n| format!("\n> 💬 {n}"))
                    .unwrap_or_default();
                let mut thread_part = String::new();
                let recent = if r.comments.len() > 2 {
                    &r.comments[r.comments.len() - 2..]
                } else {
                    &r.comments[..]
                };
                for c in recent {
                    let role_icon = if c.author_role == "staff" { "🛡" } else { "👤" };
                    let snippet: String = c.body.chars().take(120).collect();
                    thread_part.push_str(&format!("\n> {role_icon} **{}**: {snippet}", c.author_name));
                }
                let date_part: String = r.created_at.chars().take(16).collect();
                lines.push(format!(
                    "**{}** · {status_label} · {src_label} · {kind_label}{target_part} · `{date_part}`{note_part}{thread_part}",
                    r.subject
                ));
            }
            let embed = CreateEmbed::new()
                .title("📋 Ваши репорты")
                .color(AERO_BLUE)
                .description(lines.join("\n\n"));
            ctx.send(
                poise::CreateReply::default()
                    .embed(embed)
                    .ephemeral(true),
            )
            .await?;
        }
        Err(err) => {
            warn!(error = %err, "Failed to load user reports from Discord");
            ctx.send(
                poise::CreateReply::default()
                    .content(format!("⚠️ Не удалось загрузить репорты: {err}"))
                    .ephemeral(true),
            )
            .await?;
        }
    }
    Ok(())
}
