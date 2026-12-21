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
