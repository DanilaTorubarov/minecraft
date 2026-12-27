mod commands;
mod config;
mod panel;

use commands::{AERO_BLUE, AERO_CYAN, AERO_DANGER, AERO_GREEN, AERO_WARN};
use config::Config;
use panel::{AuditEvent, PanelClient};
use poise::serenity_prelude::{
    self as serenity, ActionRowComponent, ActivityData, ButtonStyle, ChannelId, ChannelType,
    ComponentInteraction, ComponentInteractionDataKind, CreateActionRow, CreateAllowedMentions, CreateButton, CreateEmbed,
    CreateEmbedFooter, CreateInputText, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, CreateModal, CreateThread, EditMessage,
    EditThread, FullEvent, GatewayIntents, GuildId, InputTextStyle, Member, Message, MessageId,
    ModalInteraction, Permissions, RoleId, ShardMessenger, UserId,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use tracing::{error, info, warn};

pub struct Data {
    pub config: Config,
    pub panel: PanelClient,
}

pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Context<'a> = poise::Context<'a, Data, Error>;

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
        Ok(cfg) => cfg,
        Err(err) => {
            error!(error = %err, "Failed to load bot configuration");
            std::process::exit(1);
        }
    };

    let token = config.token.clone();
    let guild_id = config.guild_id;
    let panel = PanelClient::new(config.panel_url.clone(), config.service_token.clone());

    let intents = GatewayIntents::GUILDS
        | GatewayIntents::GUILD_MEMBERS
        | GatewayIntents::GUILD_MESSAGES
        | GatewayIntents::GUILD_MODERATION
        | GatewayIntents::DIRECT_MESSAGES
        | GatewayIntents::MESSAGE_CONTENT;

    let framework = poise::Framework::builder()
        .options(poise::FrameworkOptions {
            // Replies repeat what players typed, so they never ping anyone.
            allowed_mentions: Some(CreateAllowedMentions::new()),
            commands: vec![
                commands::setup_rules(),
                commands::setup_tickets(),
                commands::setup_status(),
                commands::mute(),
                commands::kick(),
                commands::ban(),
                commands::clear(),
                commands::console(),
                commands::broadcast(),
                commands::whitelist(),
                commands::online(),
                commands::stats(),
                commands::market(),
                commands::report(),
                commands::myreports(),
            ],
            event_handler: |ctx, event, _framework, data| {
                Box::pin(event_handler(ctx, event, data))
            },
            ..Default::default()
        })
        .setup(move |ctx, ready, _framework| {
            Box::pin(async move {
                info!(bot = %ready.user.name, guild = %guild_id, "Bot connected, registering guild and global commands");
                let guild_commands = vec![
                    commands::setup_rules(),
                    commands::setup_tickets(),
                    commands::setup_status(),
                    commands::mute(),
                    commands::kick(),
                    commands::ban(),
                    commands::clear(),
                    commands::console(),
                    commands::broadcast(),
                    commands::whitelist(),
                ];
                let global_commands = vec![
                    commands::online(),
                    commands::stats(),
                    commands::market(),
                    commands::report(),
                    commands::myreports(),
                ];
                poise::builtins::register_in_guild(ctx, &guild_commands, guild_id).await?;
                poise::builtins::register_globally(ctx, &global_commands).await?;

                if panel.is_configured() {
                    if let Some(linked_role_id) = config.role_linked_id {
                        let http = Arc::clone(&ctx.http);
                        let sync_panel = panel.clone();
                        tokio::spawn(async move {
                            linked_role_sync_loop(http, guild_id, linked_role_id, sync_panel).await;
                        });
                    } else {
                        info!("@Linked role auto-sync disabled (DISCORD_ROLE_LINKED_ID unset)");
                    }

                    {
                        let http = Arc::clone(&ctx.http);
                        let shard = ctx.shard.clone();
                        let status_panel = panel.clone();
                        tokio::spawn(async move {
                            status_presence_and_board_loop(http, shard, status_panel).await;
                        });
                    }

                    {
                        let http = Arc::clone(&ctx.http);
                        let dm_panel = panel.clone();
                        tokio::spawn(async move {
                            dm_notifications_loop(http, dm_panel).await;
                        });
                    }

                    if let Some(mod_log_channel_id) = config.channel_mod_log_id {
                        let http = Arc::clone(&ctx.http);
                        let audit_panel = panel.clone();
                        let guild_id = config.guild_id;
                        tokio::spawn(async move {
                            audit_log_threads_loop(http, guild_id, mod_log_channel_id, audit_panel)
                                .await;
                        });
                    } else {
                        info!("Audit log mirroring disabled (DISCORD_CHANNEL_MOD_LOG_ID unset)");
                    }

                    if let Some(clan_chat_channel_id) = config.channel_clan_chat_id {
                        let bot_user_id = ready.user.id;
                        let http = Arc::clone(&ctx.http);
                        let clan_panel = panel.clone();
                        let guild_id = config.guild_id;
                        tokio::spawn(async move {
                            clan_chat_threads_loop(
                                http,
                                guild_id,
                                clan_chat_channel_id,
                                clan_panel,
                            )
                            .await;
                        });
                        let http_sync = Arc::clone(&ctx.http);
                        let sync_panel = panel.clone();
                        tokio::spawn(async move {
                            sync_clan_chat_members_loop(
                                http_sync,
                                guild_id,
                                clan_chat_channel_id,
                                bot_user_id,
                                sync_panel,
                            )
                            .await;
                        });
                    } else {
                        info!("Clan chat thread bridge disabled (DISCORD_CHANNEL_CLAN_CHAT_ID unset)");
                    }

                    if let Some(chat_bridge_channel_id) = config.channel_chat_bridge_id {
                        let http = Arc::clone(&ctx.http);
                        let chat_panel = panel.clone();
                        tokio::spawn(async move {
                            chat_bridge_loop(http, chat_bridge_channel_id, chat_panel)
                                .await;
                        });
                    } else {
                        info!("Chat bridge disabled (DISCORD_CHANNEL_CHAT_BRIDGE_ID unset)");
                    }

                    if let Some(review_channel_id) = config.channel_tickets_review_id {
                        let http = Arc::clone(&ctx.http);
                        let reports_panel = panel.clone();
                        tokio::spawn(async move {
                            reports_bridge_loop(http, review_channel_id, reports_panel).await;
                        });
                    }

                    if let Some(news_channel_id) = config.channel_news_id {
                        let http = Arc::clone(&ctx.http);
                        let news_panel = panel.clone();
                        tokio::spawn(async move {
                            news_bridge_loop(http, news_channel_id, news_panel).await;
                        });
                    } else {
                        info!("News syndication disabled (DISCORD_CHANNEL_NEWS_ID unset)");
                    }
                } else {
                    info!("Panel integrations disabled (LINK_SERVICE_TOKEN unset)");
                }

                Ok(Data {
                    config,
                    panel,
                })
            })
        })
        .build();

    let mut client = match serenity::ClientBuilder::new(token, intents)
        .framework(framework)
        .await
    {
        Ok(c) => c,
        Err(err) => {
            error!(error = %err, "Failed to create Discord client");
            std::process::exit(1);
        }
    };

    if let Err(err) = client.start().await {
        error!(error = %err, "Discord client stopped with error");
        std::process::exit(1);
    }
}

async fn event_handler(
    ctx: &serenity::Context,
    event: &FullEvent,
    data: &Data,
) -> Result<(), Error> {
    match event {
        FullEvent::GuildMemberAddition { new_member } => {
            handle_member_join(ctx, new_member, data).await;
        }
        FullEvent::Message { new_message } => {
            handle_chat_message(new_message, data).await;
            handle_clan_chat_thread_message(ctx, new_message, data).await;
        }
        FullEvent::InteractionCreate { interaction } => {
            if let Some(component) = interaction.as_message_component() {
                if let Err(err) = handle_component(ctx, component, data).await {
                    warn!(
                        error = %err,
                        custom_id = %component.data.custom_id,
                        user = %component.user.id,
                        "Component interaction failed"
                    );
                    let _ = component
                        .create_response(
                            ctx,
                            CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new()
                                    .content(format!("Не удалось выполнить действие: {err}"))
                                    .ephemeral(true),
                            ),
                        )
                        .await;
                }
            } else if let Some(modal) = interaction.as_modal_submit() {
                if let Err(err) = handle_modal(ctx, modal, data).await {
                    warn!(
                        error = %err,
                        custom_id = %modal.data.custom_id,
                        user = %modal.user.id,
                        "Modal interaction failed"
                    );
                    let _ = modal
                        .create_response(
                            ctx,
                            CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new()
                                    .content(format!("Не удалось отправить ответ: {err}"))
                                    .ephemeral(true),
                            ),
                        )
                        .await;
                }
            }
        }
        _ => {}
    }

    Ok(())
}

async fn handle_member_join(ctx: &serenity::Context, member: &Member, data: &Data) {
    if member.guild_id != data.config.guild_id {
        return;
    }

    if let Some(guest_role_id) = data.config.role_guest_id {
        if let Err(err) = member.add_role(ctx, guest_role_id).await {
            warn!(error = %err, user = %member.user.id, "Failed to assign @Guest role");
        }
    }

    if let (Some(linked_role_id), true) = (data.config.role_linked_id, data.panel.is_configured()) {
        match data.panel.discord_status(member.user.id.get()).await {
            Ok(status) if status.linked => {
                if let Err(err) = member.add_role(ctx, linked_role_id).await {
                    warn!(error = %err, user = %member.user.id, "Failed to assign @Linked role on join");
                }
            }
            Ok(_) => {}
            Err(err) => {
                warn!(error = %err, user = %member.user.id, "Failed to check Discord link status on join");
            }
        }
    }

    if let Some(welcome_channel_id) = data.config.channel_welcome_id {
        let embed = CreateEmbed::new()
            .title("👋 Добро пожаловать!")
            .color(AERO_BLUE)
            .description(format!(
                "Привет, <@{}>!\n\n\
                Чтобы открыть доступ к чатам и игре:\n\
                1. Прочитайте правила в канале правил и нажмите **«Принять правила»**.\n\
                2. Свяжите свой Minecraft-аккаунт с веб-панелью.\n\n\
                Приятной игры! 🌐💎",
                member.user.id
            ));

        if let Err(err) = welcome_channel_id
            .send_message(ctx, CreateMessage::new().embed(embed))
            .await
        {
            warn!(error = %err, channel = %welcome_channel_id, "Failed to send welcome message");
        }
    }
}

async fn handle_component(
    ctx: &serenity::Context,
    component: &ComponentInteraction,
    data: &Data,
) -> Result<(), Error> {
    let custom_id = component.data.custom_id.as_str();

    if custom_id == "rules:accept" {
        return handle_accept_rules(ctx, component, data).await;
    }

    if custom_id == "ticket:create" {
        return handle_ticket_create(ctx, component, data).await;
    }

    if let Some(thread_id_str) = custom_id.strip_prefix("ticket:claim:") {
        let thread_id = ChannelId::new(thread_id_str.parse::<u64>()?);
        return handle_ticket_claim(ctx, component, thread_id).await;
    }

    if custom_id == "ticket:close" {
        return handle_ticket_close(ctx, component, component.channel_id, None, data).await;
    }

    if let Some(msg_id_str) = custom_id.strip_prefix("ticket:close_card:") {
        let review_msg_id = MessageId::new(msg_id_str.parse::<u64>()?);
        return handle_ticket_close(
            ctx,
            component,
            component.channel_id,
            Some(review_msg_id),
            data,
        )
        .await;
    }

    if let Some(thread_id_str) = custom_id.strip_prefix("ticket:close:") {
        let thread_id = ChannelId::new(thread_id_str.parse::<u64>()?);
        return handle_ticket_close(ctx, component, thread_id, None, data).await;
    }

    if let Some(rest) = custom_id.strip_prefix("report:status:") {
        if let Some((report_id, status)) = rest.split_once(':') {
            return handle_report_status(ctx, component, report_id, status, data).await;
        }
    }

    if let Some(report_id) = custom_id.strip_prefix("report:reply:") {
        let perms = component
            .member
            .as_ref()
            .and_then(|m| m.permissions)
            .unwrap_or(Permissions::empty());
        if !perms.contains(Permissions::MODERATE_MEMBERS)
            && !perms.contains(Permissions::ADMINISTRATOR)
        {
            return Err("Недостаточно прав для ответа на жалобу.".into());
        }
        let input = CreateInputText::new(
            InputTextStyle::Paragraph,
            "Ответ игроку",
            "body",
        )
        .placeholder("Напишите ответ — он уйдёт на сайт, в Telegram и в игру...")
        .required(true)
        .max_length(2000);
        let modal = CreateModal::new(
            format!("report:reply_modal:{report_id}"),
            "Ответ по репорту",
        )
        .components(vec![CreateActionRow::InputText(input)]);
        component
            .create_response(ctx, CreateInteractionResponse::Modal(modal))
            .await?;
        return Ok(());
    }

    if let Some(report_id) = custom_id.strip_prefix("report:user_reply:") {
        let input = CreateInputText::new(
            InputTextStyle::Paragraph,
            "Ваш ответ",
            "body",
        )
        .placeholder("Напишите дополнение или ответ модератору...")
        .required(true)
        .max_length(2000);
        let modal = CreateModal::new(
            format!("report:user_reply_modal:{report_id}"),
            "Ответ по вашему репорту",
        )
        .components(vec![CreateActionRow::InputText(input)]);
        component
            .create_response(ctx, CreateInteractionResponse::Modal(modal))
            .await?;
        return Ok(());
    }

    if let Some(conv_id) = custom_id.strip_prefix("dm:reply:") {
        let input = CreateInputText::new(
            InputTextStyle::Paragraph,
            "Ваш ответ",
            "body",
        )
        .placeholder("Напишите сообщение игроку (придёт на сайт и в игру)...")
        .required(true)
        .max_length(256);
        let modal = CreateModal::new(
            format!("dm:reply_modal:{conv_id}"),
            "Ответить на личное сообщение",
        )
        .components(vec![CreateActionRow::InputText(input)]);
        component
            .create_response(ctx, CreateInteractionResponse::Modal(modal))
            .await?;
        return Ok(());
    }

    Ok(())
}

async fn handle_accept_rules(
    ctx: &serenity::Context,
    component: &ComponentInteraction,
    data: &Data,
) -> Result<(), Error> {
    let guild_id = component
        .guild_id
        .ok_or("Кнопка доступна только на сервере")?;
    let member = guild_id.member(ctx, component.user.id).await?;

    member.add_role(ctx, data.config.role_player_id).await?;

    if let Some(guest_role_id) = data.config.role_guest_id {
        if member.roles.contains(&guest_role_id) {
            if let Err(err) = member.remove_role(ctx, guest_role_id).await {
                warn!(error = %err, user = %member.user.id, "Failed to remove @Guest role");
            }
        }
    }

    component
        .create_response(
            ctx,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content("✅ Правила приняты! Вам выдана роль <@&".to_string()
                        + &data.config.role_player_id.to_string()
                        + ">.")
                    .ephemeral(true),
            ),
        )
        .await?;

    Ok(())
}

async fn handle_ticket_create(
    ctx: &serenity::Context,
    component: &ComponentInteraction,
    data: &Data,
) -> Result<(), Error> {
    let category = match &component.data.kind {
        ComponentInteractionDataKind::StringSelect { values } => {
            values.first().map(String::as_str).unwrap_or("other")
        }
        _ => "other",
    };

    let (category_label, short_slug) = match category {
        "bug" => ("Баг / тех. проблема", "bug"),
        "report" => ("Жалоба", "report"),
        "link" => ("Привязка аккаунта", "link"),
        _ => ("Другое", "other"),
    };

    let safe_name: String = component
        .user
        .name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(18)
        .collect();
    let thread_name = format!(
        "ticket-{}-{}",
        short_slug,
        if safe_name.is_empty() {
            "user".to_string()
        } else {
            safe_name
        }
    );

    let thread = component
        .channel_id
        .create_thread(
            ctx,
            CreateThread::new(thread_name)
                .kind(ChannelType::PrivateThread)
                .invitable(false),
        )
        .await?;

    thread.id.add_thread_member(ctx, component.user.id).await?;

    let mention = match data.config.role_moderator_id {
        Some(role_id) => format!("<@{}> <@&{}>", component.user.id, role_id),
        None => format!("<@{}>", component.user.id),
    };

    let intro_embed = CreateEmbed::new()
        .title(format!("🎫 Тикет: {category_label}"))
        .color(AERO_BLUE)
        .description(format!(
            "Автор: <@{}>\n\n\
            Подробно опишите вашу проблему или вопрос здесь. \
            Команда ответит в ближайшее время.",
            component.user.id
        ));

    let mut review_msg_id: Option<MessageId> = None;

    if let Some(review_channel_id) = data.config.channel_tickets_review_id {
        let card = CreateEmbed::new()
            .title(format!("🆕 Новый тикет — {category_label}"))
            .color(AERO_BLUE)
            .description(format!(
                "**Автор:** <@{}>\n**Ветка:** <#{}>",
                component.user.id, thread.id
            ));

        let actions = vec![CreateActionRow::Buttons(vec![
            CreateButton::new(format!("ticket:claim:{}", thread.id))
                .label("Взять в работу")
                .style(ButtonStyle::Primary),
            CreateButton::new(format!("ticket:close:{}", thread.id))
                .label("Закрыть тикет")
                .style(ButtonStyle::Danger),
        ])];

        match review_channel_id
            .send_message(ctx, CreateMessage::new().embed(card).components(actions))
            .await
        {
            Ok(msg) => review_msg_id = Some(msg.id),
            Err(err) => {
                warn!(error = %err, channel = %review_channel_id, "Failed to post ticket review card");
            }
        }
    }

    let close_custom_id = match review_msg_id {
        Some(msg_id) => format!("ticket:close_card:{msg_id}"),
        None => "ticket:close".to_string(),
    };

    let close_row = vec![CreateActionRow::Buttons(vec![CreateButton::new(
        close_custom_id,
    )
    .label("Закрыть тикет")
    .style(ButtonStyle::Danger)])];

    thread
        .id
        .send_message(
            ctx,
            CreateMessage::new()
                .content(mention)
                .embed(intro_embed)
                .components(close_row),
        )
        .await?;

    component
        .create_response(
            ctx,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(format!("✅ Тикет создан: <#{}>", thread.id))
                    .ephemeral(true),
            ),
        )
        .await?;

    Ok(())
}

async fn handle_ticket_claim(
    ctx: &serenity::Context,
    component: &ComponentInteraction,
    thread_id: ChannelId,
) -> Result<(), Error> {
    let mod_id = component.user.id;

    if let Err(err) = thread_id.add_thread_member(ctx, mod_id).await {
        warn!(error = %err, thread = %thread_id, user = %mod_id, "Failed to add moderator to ticket thread");
    }

    let _ = thread_id
        .send_message(
            ctx,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .color(AERO_GREEN)
                    .description(format!("🛡️ Тикет взял в работу <@{mod_id}>.")),
            ),
        )
        .await;

    let mut updated_embed = component
        .message
        .embeds
        .first()
        .cloned()
        .map(CreateEmbed::from)
        .unwrap_or_else(|| CreateEmbed::new().title("Тикет"));

    updated_embed = updated_embed
        .color(AERO_GREEN)
        .field("В работе у", format!("<@{mod_id}>"), true);

    let actions = vec![CreateActionRow::Buttons(vec![
        CreateButton::new(format!("ticket:claim:{thread_id}"))
            .label("В работе")
            .style(ButtonStyle::Secondary)
            .disabled(true),
        CreateButton::new(format!("ticket:close:{thread_id}"))
            .label("Закрыть тикет")
            .style(ButtonStyle::Danger),
    ])];

    component
        .create_response(
            ctx,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(updated_embed)
                    .components(actions),
            ),
        )
        .await?;

    Ok(())
}

fn closed_review_card_components(thread_id: ChannelId) -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new(format!("ticket:claim:{thread_id}"))
            .label("В работе")
            .style(ButtonStyle::Secondary)
            .disabled(true),
        CreateButton::new(format!("ticket:close:{thread_id}"))
            .label("Тикет закрыт")
            .style(ButtonStyle::Secondary)
            .disabled(true),
    ])]
}

async fn handle_ticket_close(
    ctx: &serenity::Context,
    component: &ComponentInteraction,
    thread_id: ChannelId,
    review_msg_id: Option<MessageId>,
    data: &Data,
) -> Result<(), Error> {
    let is_review_card = component.data.custom_id.starts_with("ticket:close:");

    let is_closed = match thread_id.to_channel(ctx).await?.guild() {
        Some(ch) => ch
            .thread_metadata
            .is_some_and(|meta| meta.archived || meta.locked),
        None => false,
    };

    if is_closed {
        if is_review_card {
            let has_status = component
                .message
                .embeds
                .first()
                .is_some_and(|e| e.fields.iter().any(|f| f.name == "Статус"));
            let mut updated_embed = component
                .message
                .embeds
                .first()
                .cloned()
                .map(CreateEmbed::from)
                .unwrap_or_else(|| CreateEmbed::new().title("Тикет"));
            if !has_status {
                updated_embed = updated_embed.field("Статус", "Закрыт", true);
            }
            component
                .create_response(
                    ctx,
                    CreateInteractionResponse::UpdateMessage(
                        CreateInteractionResponseMessage::new()
                            .embed(updated_embed)
                            .components(closed_review_card_components(thread_id)),
                    ),
                )
                .await?;
        } else {
            component
                .create_response(
                    ctx,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .content("🔒 Этот тикет уже закрыт.")
                            .ephemeral(true),
                    ),
                )
                .await?;
        }
        return Ok(());
    }

    let mut updated_embed = component
        .message
        .embeds
        .first()
        .cloned()
        .map(CreateEmbed::from)
        .unwrap_or_else(|| CreateEmbed::new().title("Тикет"));

    let actions = if is_review_card {
        updated_embed = updated_embed.field(
            "Статус",
            format!("Закрыт (<@{}>)", component.user.id),
            true,
        );
        closed_review_card_components(thread_id)
    } else {
        vec![CreateActionRow::Buttons(vec![
            CreateButton::new("ticket:close")
                .label("Тикет закрыт")
                .style(ButtonStyle::Secondary)
                .disabled(true),
        ])]
    };

    component
        .create_response(
            ctx,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(updated_embed)
                    .components(actions),
            ),
        )
        .await?;

    if !is_review_card {
        if let (Some(msg_id), Some(review_ch)) =
            (review_msg_id, data.config.channel_tickets_review_id)
        {
            match review_ch.message(ctx, msg_id).await {
                Ok(msg) => {
                    let has_status = msg
                        .embeds
                        .first()
                        .is_some_and(|e| e.fields.iter().any(|f| f.name == "Статус"));
                    let mut card_embed = msg
                        .embeds
                        .first()
                        .cloned()
                        .map(CreateEmbed::from)
                        .unwrap_or_else(|| CreateEmbed::new().title("Тикет"));
                    if !has_status {
                        card_embed = card_embed.field(
                            "Статус",
                            format!("Закрыт (<@{}>)", component.user.id),
                            true,
                        );
                    }
                    if let Err(err) = review_ch
                        .edit_message(
                            ctx,
                            msg_id,
                            EditMessage::new()
                                .embed(card_embed)
                                .components(closed_review_card_components(thread_id)),
                        )
                        .await
                    {
                        warn!(error = %err, channel = %review_ch, message = %msg_id, "Failed to update ticket review card on close");
                    }
                }
                Err(err) => {
                    warn!(error = %err, channel = %review_ch, message = %msg_id, "Failed to fetch ticket review card on close");
                }
            }
        }
    }

    let _ = thread_id
        .send_message(
            ctx,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .color(AERO_BLUE)
                    .description(format!(
                        "🔒 Тикет закрыт пользователем <@{}>.",
                        component.user.id
                    )),
            ),
        )
        .await;

    thread_id
        .edit_thread(ctx, EditThread::new().archived(true).locked(true))
        .await?;

    Ok(())
}

async fn linked_role_sync_loop(
    http: Arc<serenity::Http>,
    guild_id: serenity::GuildId,
    linked_role_id: RoleId,
    panel: PanelClient,
) {
    let mut interval = tokio::time::interval(Duration::from_secs(60));
    loop {
        interval.tick().await;
        let linked_ids: HashSet<u64> = match panel.linked_discord_ids().await {
            Ok(ids) => ids.into_iter().filter_map(|s| s.parse::<u64>().ok()).collect(),
            Err(err) => {
                warn!(error = %err, "Failed to fetch linked Discord IDs for role sync");
                continue;
            }
        };

        let members = match guild_id.members(&http, None, None).await {
            Ok(m) => m,
            Err(err) => {
                warn!(error = %err, guild = %guild_id, "Failed to list guild members for @Linked sync");
                continue;
            }
        };

        for member in members {
            if member.user.bot {
                continue;
            }
            let should_have = linked_ids.contains(&member.user.id.get());
            let has_role = member.roles.contains(&linked_role_id);
            if should_have && !has_role {
                if let Err(err) = member.add_role(&http, linked_role_id).await {
                    warn!(error = %err, user = %member.user.id, "Failed to add @Linked role during sync");
                }
            } else if !should_have && has_role {
                if let Err(err) = member.remove_role(&http, linked_role_id).await {
                    warn!(error = %err, user = %member.user.id, "Failed to remove @Linked role during sync");
                }
            }
        }
    }
}

async fn status_presence_and_board_loop(
    http: Arc<serenity::Http>,
    shard: ShardMessenger,
    panel: PanelClient,
) {
    let mut interval = tokio::time::interval(Duration::from_secs(60));
    loop {
        interval.tick().await;
        let res = match panel.online().await {
            Ok(r) => r,
            Err(err) => {
                warn!(error = %err, "Failed to fetch server status for presence/board");
                continue;
            }
        };

        let activity_text = if res.online {
            let tps = res
                .tps
                .map(|t| format!(" · TPS {t:.1}"))
                .unwrap_or_default();
            format!("Онлайн: {} игроков{tps}", res.players.len())
        } else {
            "Сервер оффлайн".to_string()
        };
        shard.set_activity(Some(ActivityData::playing(activity_text)));

        let ch_id = panel
            .get_kv("status_board_channel_id")
            .await
            .ok()
            .flatten()
            .and_then(|s| s.parse::<u64>().ok())
            .map(ChannelId::new);
        let msg_id = panel
            .get_kv("status_board_message_id")
            .await
            .ok()
            .flatten()
            .and_then(|s| s.parse::<u64>().ok())
            .map(MessageId::new);

        if let (Some(channel_id), Some(message_id)) = (ch_id, msg_id) {
            if let Err(err) = channel_id
                .edit_message(
                    &http,
                    message_id,
                    EditMessage::new().embed(commands::build_online_embed(&res)),
                )
                .await
            {
                warn!(error = %err, channel = %channel_id, message = %message_id, "Failed to update status board message");
            }
        }
    }
}

async fn dm_notifications_loop(http: Arc<serenity::Http>, panel: PanelClient) {
    let mut interval = tokio::time::interval(Duration::from_secs(10));
    loop {
        interval.tick().await;
        let items = match panel.pending_notifications().await {
            Ok(list) => list,
            Err(err) => {
                warn!(error = %err, "Failed to poll pending DM notifications");
                continue;
            }
        };
        if items.is_empty() {
            continue;
        }

        let mut acked = Vec::with_capacity(items.len());
        for item in items {
            let Ok(uid) = item.discord_id.parse::<u64>() else {
                acked.push(item.dedupe_key);
                continue;
            };
            let user_id = UserId::new(uid);
            let color = match item.kind.as_str() {
                "breach" => AERO_DANGER,
                "fuel_low" => AERO_WARN,
                "parcel" | "dm" => AERO_CYAN,
                _ => AERO_BLUE,
            };
            let embed = CreateEmbed::new()
                .title(item.title)
                .description(item.message)
                .color(color);

            let mut msg_builder = CreateMessage::new().embed(embed);
            if let Some(rid) = item.report_id.as_deref() {
                msg_builder = msg_builder.components(vec![CreateActionRow::Buttons(vec![
                    CreateButton::new(format!("report:user_reply:{rid}"))
                        .label("💬 Ответить")
                        .style(ButtonStyle::Secondary),
                ])]);
            } else if let Some(cid) = item.conversation_id.as_deref() {
                msg_builder = msg_builder.components(vec![CreateActionRow::Buttons(vec![
                    CreateButton::new(format!("dm:reply:{cid}"))
                        .label("💬 Ответить")
                        .style(ButtonStyle::Primary),
                ])]);
            }
            let send_result = match user_id.create_dm_channel(&http).await {
                Ok(dm) => dm.send_message(&http, msg_builder).await.map(|_| ()),
                Err(err) => Err(err),
            };

            match send_result {
                Ok(()) => acked.push(item.dedupe_key),
                Err(serenity::Error::Http(serenity::HttpError::UnsuccessfulRequest(ref r)))
                    if matches!(r.error.code, 50007 | 10013) =>
                {
                    warn!(user = %uid, code = r.error.code, "User DMs unavailable; skipping notification");
                    acked.push(item.dedupe_key);
                }
                Err(err) => {
                    warn!(error = %err, user = %uid, "Failed to send Discord DM notification");
                }
            }
        }

        if let Err(err) = panel.ack_notifications(&acked).await {
            warn!(error = %err, "Failed to acknowledge DM notifications");
        }
    }
}

/// The thread of one log category. The panel decides the category; a new one it adds
/// before the bot knows it lands in the "other" thread.
fn audit_thread(category: &str) -> (&'static str, &'static str) {
    match category {
        "anticheat" => ("anticheat", "🚨・античит"),
        "auth" => ("auth", "🔐・авторизация-и-безопасность"),
        "links" => ("links", "🔗・привязки-аккаунтов"),
        "moderation" => ("moderation", "🛡️・модерация-и-жалобы"),
        "economy" => ("economy", "💰・экономика-и-маркет"),
        "server" => ("server", "⚙️・сервер-и-консоль"),
        "activity" => ("activity", "🎮・действия-игроков"),
        "errors" => ("errors", "🔥・ошибки"),
        _ => ("other", "📋・прочие-логи"),
    }
}

fn shorten(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    let mut short: String = text.chars().take(limit - 1).collect();
    short.push('…');
    short
}

/// Joins neighbouring events of one category into messages of at most 1900 characters:
/// (category, id of the last event inside, text). Order is kept, so the cursor can move
/// after each message.
fn batch_audit_lines(events: &[AuditEvent]) -> Vec<(String, i64, String)> {
    let mut batches: Vec<(String, i64, String)> = Vec::new();
    for ev in events {
        let line = format_audit_plain_text(ev);
        match batches.last_mut() {
            Some((category, last_id, text))
                if *category == ev.category
                    && text.chars().count() + 1 + line.chars().count() <= 1900 =>
            {
                *last_id = ev.id;
                text.push('\n');
                text.push_str(&line);
            }
            _ => batches.push((ev.category.clone(), ev.id, line)),
        }
    }
    batches
}

fn format_audit_plain_text(ev: &AuditEvent) -> String {
    let time = ev
        .at
        .split(' ')
        .nth(1)
        .or_else(|| ev.at.split('T').nth(1))
        .and_then(|t| t.get(..8))
        .unwrap_or(&ev.at);
    let mark = match ev.level.as_str() {
        "error" => "🔴 ",
        "warning" => "🟠 ",
        _ => "",
    };

    let mut parts = vec![format!("{mark}`{time}` **{}**", ev.event)];
    if let Some(login) = ev.user_login.as_deref().filter(|s| !s.is_empty()) {
        parts.push(format!("user: `{login}`"));
    }
    if let Some(detail) = ev.detail.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        parts.push(detail.replace('\n', " "));
    }
    // Raw user IP addresses are intentionally omitted from outgoing Discord logs (152-FZ).
    shorten(&parts.join(" · "), 1900)
}


async fn resolve_audit_thread(
    http: &serenity::Http,
    guild_id: GuildId,
    log_channel_id: ChannelId,
    panel: &PanelClient,
    cache: &mut HashMap<&'static str, ChannelId>,
    slug: &'static str,
    thread_name: &'static str,
) -> Option<ChannelId> {
    if let Some(&id) = cache.get(slug) {
        return Some(id);
    }
    let kv_key = format!("audit_thread:{slug}");
    match panel.get_kv(&kv_key).await {
        Ok(Some(raw)) => {
            if let Ok(id_num) = raw.parse::<u64>() {
                let tid = ChannelId::new(id_num);
                match tid.to_channel(http).await {
                    Ok(_) => {
                        cache.insert(slug, tid);
                        return Some(tid);
                    }
                    Err(serenity::Error::Http(serenity::HttpError::UnsuccessfulRequest(ref r)))
                        if r.error.code == 10003 =>
                    {
                        // Thread was actually deleted in Discord; fall through to search/recreate.
                    }
                    Err(err) => {
                        warn!(error = %err, slug = slug, thread = %tid, "Transient error checking audit log thread; will retry");
                        return None;
                    }
                }
            }
        }
        Ok(None) => {}
        Err(err) => {
            warn!(error = %err, slug = slug, "Failed to read audit thread KV from panel; will retry");
            return None;
        }
    }

    // Search existing active threads before creating a new one (prevents duplicates after KV misses/restarts).
    let active = match guild_id.get_active_threads(http).await {
        Ok(data) => data,
        Err(err) => {
            warn!(error = %err, slug = slug, guild = %guild_id, "Failed to list active threads; skipping creation");
            return None;
        }
    };
    if let Some(existing) = active
        .threads
        .into_iter()
        .find(|t| t.parent_id == Some(log_channel_id) && t.name == thread_name)
    {
        let _ = panel.set_kv(&kv_key, &existing.id.to_string()).await;
        cache.insert(slug, existing.id);
        return Some(existing.id);
    }

    // Also check recently archived public threads to reuse them instead of duplicating.
    let archived = match log_channel_id
        .get_archived_public_threads(http, None, Some(50))
        .await
    {
        Ok(data) => data,
        Err(err) => {
            warn!(error = %err, slug = slug, channel = %log_channel_id, "Failed to list archived threads; skipping creation");
            return None;
        }
    };
    if let Some(existing) = archived
        .threads
        .into_iter()
        .find(|t| t.parent_id == Some(log_channel_id) && t.name == thread_name)
    {
        let _ = panel.set_kv(&kv_key, &existing.id.to_string()).await;
        cache.insert(slug, existing.id);
        return Some(existing.id);
    }

    match log_channel_id
        .create_thread(
            http,
            CreateThread::new(thread_name).kind(ChannelType::PublicThread),
        )
        .await
    {
        Ok(thread) => {
            let _ = panel.set_kv(&kv_key, &thread.id.to_string()).await;
            cache.insert(slug, thread.id);
            Some(thread.id)
        }
        Err(err) => {
            warn!(error = %err, slug = slug, channel = %log_channel_id, "Failed to create audit log thread");
            None
        }
    }
}

fn diff_thread_members(
    current: &HashSet<UserId>,
    desired: &HashSet<UserId>,
    bot_user_id: UserId,
) -> (Vec<UserId>, Vec<UserId>) {
    let mut to_add: Vec<UserId> = desired
        .iter()
        .copied()
        .filter(|uid| *uid != bot_user_id && !current.contains(uid))
        .collect();
    let mut to_remove: Vec<UserId> = current
        .iter()
        .copied()
        .filter(|uid| *uid != bot_user_id && !desired.contains(uid))
        .collect();
    to_add.sort_by_key(|u| u.get());
    to_remove.sort_by_key(|u| u.get());
    (to_add, to_remove)
}

async fn archive_and_lock_thread(http: &Arc<serenity::Http>, thread_id: ChannelId) {
    if let Err(err) = thread_id
        .edit_thread(http, EditThread::new().archived(true).locked(true))
        .await
    {
        warn!(error = %err, thread = %thread_id, "Failed to archive/lock old clan chat thread");
    }
}

async fn create_private_clan_thread(
    http: &Arc<serenity::Http>,
    parent_channel_id: ChannelId,
    clan_id: &str,
    clan_tag: &str,
    clan_name: &str,
    panel: &PanelClient,
) -> Option<ChannelId> {
    let thread_name = format!("[{clan_tag}] {clan_name}");
    match parent_channel_id
        .create_thread(
            http,
            CreateThread::new(thread_name)
                .kind(ChannelType::PrivateThread)
                .invitable(false)
                .rate_limit_per_user(5),
        )
        .await
    {
        Ok(thread) => {
            let _ = panel
                .ack_clan_chat(vec![], Some(clan_id), Some(thread.id.get() as i64))
                .await;
            Some(thread.id)
        }
        Err(err) => {
            warn!(error = %err, clan = clan_tag, "Failed to create private clan chat thread");
            None
        }
    }
}

async fn resolve_clan_chat_thread(
    http: &Arc<serenity::Http>,
    guild_id: GuildId,
    parent_channel_id: ChannelId,
    clan_id: &str,
    clan_tag: &str,
    clan_name: &str,
    existing_thread_id: Option<i64>,
    panel: &PanelClient,
    cache: &mut HashMap<String, ChannelId>,
) -> Option<ChannelId> {
    if let Some(tid) = existing_thread_id.filter(|v| *v > 0) {
        let ch = ChannelId::new(tid as u64);
        if cache.get(clan_id) == Some(&ch) {
            return Some(ch);
        }
        // Check if an existing thread is a legacy PublicThread; if so, archive/lock it and replace with PrivateThread.
        if let Ok(serenity::Channel::Guild(gc)) = ch.to_channel(http).await {
            if gc.kind == ChannelType::PrivateThread {
                cache.insert(clan_id.to_string(), ch);
                return Some(ch);
            }
            archive_and_lock_thread(http, ch).await;
        }
    }
    let thread_name = format!("[{clan_tag}] {clan_name}");
    if let Ok(active) = guild_id.get_active_threads(http).await
        && let Some(found) = active.threads.into_iter().find(|t| {
            t.parent_id == Some(parent_channel_id)
                && t.kind == ChannelType::PrivateThread
                && t.name == thread_name
        })
    {
        let _ = panel
            .ack_clan_chat(vec![], Some(clan_id), Some(found.id.get() as i64))
            .await;
        cache.insert(clan_id.to_string(), found.id);
        return Some(found.id);
    }

    let created = create_private_clan_thread(
        http,
        parent_channel_id,
        clan_id,
        clan_tag,
        clan_name,
        panel,
    )
    .await?;
    cache.insert(clan_id.to_string(), created);
    Some(created)
}

async fn sync_clan_chat_members_loop(
    http: Arc<serenity::Http>,
    guild_id: GuildId,
    parent_channel_id: ChannelId,
    bot_user_id: UserId,
    panel: PanelClient,
) {
    let mut interval = tokio::time::interval(Duration::from_secs(30));
    loop {
        interval.tick().await;
        let roster = match panel.clan_chat_roster().await {
            Ok(list) => list,
            Err(err) => {
                warn!(error = %err, "Failed to fetch clan Discord roster");
                continue;
            }
        };

        let active_threads = match guild_id.get_active_threads(&http).await {
            Ok(res) => res
                .threads
                .into_iter()
                .filter(|t| t.parent_id == Some(parent_channel_id))
                .collect::<Vec<_>>(),
            Err(err) => {
                warn!(error = %err, "Failed to list active clan threads");
                continue;
            }
        };
        let thread_kinds: HashMap<ChannelId, ChannelType> =
            active_threads.iter().map(|t| (t.id, t.kind)).collect();
        let mut valid_threads: HashSet<ChannelId> = HashSet::new();

        for clan in roster {
            let desired: HashSet<UserId> = clan
                .member_discord_ids
                .iter()
                .filter_map(|raw| raw.trim().parse::<u64>().ok())
                .map(UserId::new)
                .collect();

            if clan.discord_thread_id.is_none() && desired.is_empty() {
                continue;
            }

            let mut thread_id: Option<ChannelId> = None;
            if let Some(tid) = clan.discord_thread_id.filter(|v| *v > 0) {
                let ch = ChannelId::new(tid as u64);
                let kind = match thread_kinds.get(&ch).copied() {
                    Some(k) => Some(k),
                    None => match ch.to_channel(&http).await {
                        Ok(serenity::Channel::Guild(gc)) => Some(gc.kind),
                        _ => None,
                    },
                };
                match kind {
                    Some(ChannelType::PrivateThread) => thread_id = Some(ch),
                    Some(_) => {
                        archive_and_lock_thread(&http, ch).await;
                    }
                    None => {}
                }
            }

            let Some(tid) = (match thread_id {
                Some(existing) => Some(existing),
                None if !desired.is_empty() => {
                    create_private_clan_thread(
                        &http,
                        parent_channel_id,
                        &clan.clan_id,
                        &clan.clan_tag,
                        &clan.clan_name,
                        &panel,
                    )
                    .await
                }
                None => None,
            }) else {
                continue;
            };

            valid_threads.insert(tid);

            let current: HashSet<UserId> = match tid.get_thread_members(&http).await {
                Ok(members) => members.into_iter().map(|m| m.user_id).collect(),
                Err(err) => {
                    warn!(error = %err, thread = %tid, clan = %clan.clan_tag, "Failed to read clan thread members");
                    continue;
                }
            };

            let (to_add, to_remove) = diff_thread_members(&current, &desired, bot_user_id);
            for uid in to_add {
                if let Err(err) = tid.add_thread_member(&http, uid).await {
                    warn!(error = %err, thread = %tid, user = %uid, clan = %clan.clan_tag, "Failed to add clan member to private thread");
                }
            }
            for uid in to_remove {
                if let Err(err) = tid.remove_thread_member(&http, uid).await {
                    warn!(error = %err, thread = %tid, user = %uid, clan = %clan.clan_tag, "Failed to remove departed member from private thread");
                }
            }
        }

        // Archive and lock any active thread under the clan chat channel that no longer
        // belongs to an active clan (disbanded clans or old public threads).
        for thread in active_threads {
            if !valid_threads.contains(&thread.id) {
                archive_and_lock_thread(&http, thread.id).await;
            }
        }
    }
}

async fn clan_chat_threads_loop(
    http: Arc<serenity::Http>,
    guild_id: GuildId,
    parent_channel_id: ChannelId,
    panel: PanelClient,
) {
    let mut cache: HashMap<String, ChannelId> = HashMap::new();
    let mut interval = tokio::time::interval(Duration::from_secs(5));
    loop {
        interval.tick().await;
        let messages = match panel.poll_clan_chat_pending().await {
            Ok(list) => list,
            Err(_) => continue,
        };
        for msg in messages {
            let Some(thread_id) = resolve_clan_chat_thread(
                &http,
                guild_id,
                parent_channel_id,
                &msg.clan_id,
                &msg.clan_tag,
                &msg.clan_name,
                msg.discord_thread_id,
                &panel,
                &mut cache,
            )
            .await
            else {
                continue;
            };
            let source_label = if msg.source == "game" { "Game" } else { "Web" };
            let content = shorten(
                &format!(
                    "**[{}]** `{}`: {}",
                    source_label, msg.sender_username, msg.body
                ),
                1950,
            );
            if thread_id.send_message(&http, quiet_message(content)).await.is_ok() {
                let _ = panel
                    .ack_clan_chat(vec![msg.id], Some(&msg.clan_id), Some(thread_id.get() as i64))
                    .await;
            }
        }
    }
}

async fn audit_log_threads_loop(
    http: Arc<serenity::Http>,
    guild_id: GuildId,
    log_channel_id: ChannelId,
    panel: PanelClient,
) {
    let mut cache: HashMap<&'static str, ChannelId> = HashMap::new();
    let mut interval = tokio::time::interval(Duration::from_secs(20));

    loop {
        interval.tick().await;
        let events = match panel.poll_audit(50).await {
            Ok(list) => list,
            Err(err) => {
                warn!(error = %err, "Failed to poll audit log from panel");
                continue;
            }
        };
        if events.is_empty() {
            continue;
        }

        // Neighbouring events of one thread go out as one message. Discord allows about
        // five messages in five seconds per channel, and joins alone can exceed that.
        let mut max_acked_id = 0i64;
        for (category, last_id, text) in batch_audit_lines(&events) {
            let (slug, thread_name) = audit_thread(&category);
            let Some(thread_id) = resolve_audit_thread(
                &http,
                guild_id,
                log_channel_id,
                &panel,
                &mut cache,
                slug,
                thread_name,
            )
            .await
            else {
                break;
            };
            match thread_id.send_message(&http, quiet_message(text)).await {
                Ok(_) => max_acked_id = last_id,
                Err(err) => {
                    warn!(error = %err, thread = %thread_id, event_id = last_id, "Failed to post audit events to thread");
                    cache.remove(slug);
                    break;
                }
            }
        }

        if max_acked_id > 0 {
            if let Err(err) = panel.ack_audit(max_acked_id).await {
                warn!(error = %err, last_id = max_acked_id, "Failed to acknowledge audit log cursor");
            }
        }
    }
}

// --- Chat bridge (realm room only) and reports --------------------------------

/// A message that carries text written by players. Without the empty mention list
/// anybody could ping the whole Discord by typing `@everyone` in the game chat.
fn quiet_message(content: impl Into<String>) -> CreateMessage {
    CreateMessage::new()
        .content(content)
        .allowed_mentions(CreateAllowedMentions::new())
}

fn sanitize_clan_chat_body(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .filter(|c| *c != '§')
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return None;
    }
    Some(collapsed.chars().take(256).collect())
}

fn clan_sender_name(msg: &Message) -> String {
    let base = msg
        .author
        .global_name
        .as_deref()
        .unwrap_or(&msg.author.name)
        .trim();
    let cleaned: String = base
        .chars()
        .filter(|c| *c != '§' && !c.is_control())
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        msg.author.name.chars().take(64).collect()
    } else {
        trimmed.chars().take(64).collect()
    }
}

async fn handle_clan_chat_thread_message(ctx: &serenity::Context, msg: &Message, data: &Data) {
    if msg.author.bot || !data.panel.is_configured() {
        return;
    }
    let Some(parent_channel_id) = data.config.channel_clan_chat_id else {
        return;
    };
    if msg.guild_id != Some(data.config.guild_id) || msg.channel_id == parent_channel_id {
        return;
    }

    let cached_match = ctx.cache.guild(data.config.guild_id).and_then(|g| {
        g.threads
            .iter()
            .find(|t| t.id == msg.channel_id)
            .or_else(|| g.channels.get(&msg.channel_id))
            .map(|ch| ch.parent_id == Some(parent_channel_id))
    });
    let is_clan_thread = match cached_match {
        Some(flag) => flag,
        None => match msg.channel_id.to_channel(&ctx.http).await {
            Ok(serenity::Channel::Guild(ch)) => ch.parent_id == Some(parent_channel_id),
            _ => false,
        },
    };
    if !is_clan_thread {
        return;
    }

    let Some(body) = sanitize_clan_chat_body(&msg.content) else {
        return;
    };
    let sender = clan_sender_name(msg);

    match data
        .panel
        .send_clan_chat(msg.channel_id.get() as i64, &sender, &body)
        .await
    {
        Ok(()) => {}
        Err(panel::PanelError::Http(reqwest::StatusCode::NOT_FOUND)) => {}
        Err(panel::PanelError::Http(reqwest::StatusCode::TOO_MANY_REQUESTS)) => {
            let _ = msg.react(&ctx.http, '⏳').await;
        }
        Err(err) => {
            warn!(
                error = %err,
                thread = %msg.channel_id,
                user = %msg.author.id,
                "Failed to relay Discord clan chat thread message"
            );
        }
    }
}

async fn handle_chat_message(msg: &Message, data: &Data) {
    if msg.author.bot || !data.panel.is_configured() {
        return;
    }
    if data.config.channel_chat_bridge_id != Some(msg.channel_id)
        || msg.guild_id != Some(data.config.guild_id)
    {
        return;
    }
    let content = msg.content.trim();
    if content.is_empty() {
        return;
    }
    if let Err(err) = data
        .panel
        .send_chat(
            &msg.author.id.to_string(),
            &msg.author.name,
            &msg.id.to_string(),
            content,
        )
        .await
    {
        warn!(error = %err, user = %msg.author.id, "Failed to relay global Discord chat message");
    }
}

fn chat_line(source: &str, sender: &str, text: &str) -> String {
    let source_tag = match source {
        "game" => "[Игра] ",
        "web" => "[Сайт] ",
        "telegram" => "[TG] ",
        "system" => "[Система] ",
        _ => "",
    };
    shorten(&format!("{source_tag}**{sender}:** {text}"), 1950)
}

async fn chat_bridge_loop(
    http: Arc<serenity::Http>,
    bridge_channel_id: ChannelId,
    panel: PanelClient,
) {
    let mut interval = tokio::time::interval(Duration::from_secs(3));

    loop {
        interval.tick().await;
        let res = match panel.poll_chat(50).await {
            Ok(r) => r,
            Err(err) => {
                warn!(error = %err, "Failed to poll chat messages from panel");
                continue;
            }
        };
        for msg in &res.messages {
            let line = chat_line(&msg.source, &msg.sender_name, &msg.text);
            if let Err(err) = bridge_channel_id.send_message(&http, quiet_message(line)).await {
                warn!(error = %err, channel = %bridge_channel_id, "Failed to relay chat message to Discord");
            }
        }
        if res.max_id > 0 {
            if let Err(err) = panel.ack_chat(res.max_id).await {
                warn!(error = %err, last_id = res.max_id, "Failed to acknowledge chat bridge cursor");
            }
        }
    }
}

fn report_source_label(source: &str) -> &'static str {
    match source {
        "game" => "🎮 Игра",
        "discord" => "💬 Discord",
        "telegram" => "✈️ Telegram",
        _ => "🌐 Сайт",
    }
}

fn report_status_meta(status: &str) -> (&'static str, u32) {
    match status {
        "reviewed" => ("В работе", AERO_BLUE),
        "resolved" => ("Решено", AERO_GREEN),
        "dismissed" => ("Отклонено", AERO_DANGER),
        _ => ("Открыт", AERO_WARN),
    }
}

async fn handle_modal(
    ctx: &serenity::Context,
    modal: &ModalInteraction,
    data: &Data,
) -> Result<(), Error> {
    let custom_id = modal.data.custom_id.as_str();
    let (report_id, author_role, ok_text) = if let Some(rid) =
        custom_id.strip_prefix("report:reply_modal:")
    {
        let perms = modal
            .member
            .as_ref()
            .and_then(|m| m.permissions)
            .unwrap_or(Permissions::empty());
        if !perms.contains(Permissions::MODERATE_MEMBERS)
            && !perms.contains(Permissions::ADMINISTRATOR)
        {
            return Err("Недостаточно прав для ответа на жалобу.".into());
        }
        (
            rid,
            "staff",
            "✅ Ответ отправлен — он синхронизируется с сайтом, Telegram и игрой.",
        )
    } else if let Some(rid) = custom_id.strip_prefix("report:user_reply_modal:") {
        (
            rid,
            "reporter",
            "✅ Ваш ответ добавлен к репорту — модерация увидит его на сайте, в Discord и Telegram.",
        )
    } else if let Some(conv_id) = custom_id.strip_prefix("dm:reply_modal:") {
        let mut body = String::new();
        for row in &modal.data.components {
            for comp in &row.components {
                if let ActionRowComponent::InputText(input) = comp
                    && input.custom_id == "body"
                    && let Some(val) = input.value.as_deref()
                {
                    body = val.trim().to_string();
                }
            }
        }
        if body.is_empty() {
            return Err("Сообщение не может быть пустым.".into());
        }
        data.panel
            .reply_dm(&modal.user.id.to_string(), conv_id, &body)
            .await
            .map_err(|e| format!("Не удалось отправить ответ: {e}"))?;
        modal
            .create_response(
                ctx,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("✅ Сообщение отправлено на сайт и в игру.")
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    } else {
        return Ok(());
    };
    let mut body = String::new();
    for row in &modal.data.components {
        for comp in &row.components {
            if let ActionRowComponent::InputText(input) = comp {
                if input.custom_id == "body" {
                    if let Some(val) = input.value.as_deref() {
                        body = val.trim().to_string();
                    }
                }
            }
        }
    }
    if body.is_empty() {
        return Err("Ответ не может быть пустым.".into());
    }
    data.panel
        .reply_report(report_id, author_role, &modal.user.name, &body, modal.user.id.get())
        .await?;
    modal
        .create_response(
            ctx,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(ok_text)
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn build_report_embed(
    kind: &str,
    subject: &str,
    body: &str,
    reporter: &str,
    target_username: Option<&str>,
    source: &str,
    status: &str,
    status_note: Option<&str>,
    comments: &[panel::ReportCommentDto],
) -> CreateEmbed {
    let kind_label = match kind {
        "player" => "Жалоба на игрока",
        "bug" => "Баг-репорт",
        _ => "Обращение",
    };
    let (status_label, color) = report_status_meta(status);
    let mut desc = format!(
        "**От:** {reporter}\n**Источник:** {}\n",
        report_source_label(source)
    );
    if let Some(target) = target_username {
        desc.push_str(&format!("**На кого:** {target}\n"));
    }
    let body_trim: String = body.chars().take(1500).collect();
    desc.push_str(&format!("\n{body_trim}"));

    let mut embed = CreateEmbed::new()
        .title(format!("🚨 {kind_label}: {subject}"))
        .color(color)
        .description(desc)
        .field("Статус", status_label, true);
    if comments.is_empty() {
        if let Some(note) = status_note.filter(|s| !s.trim().is_empty()) {
            let note_trim: String = note.chars().take(300).collect();
            embed = embed.field("Комментарий", note_trim, false);
        }
    } else {
        let lines: Vec<String> = comments
            .iter()
            .map(|c| {
                let icon = if c.author_role == "staff" { "🛡" } else { "👤" };
                let snippet: String = c.body.chars().take(180).collect();
                format!(
                    "{icon} **{}** ({}): {}",
                    c.author_name,
                    report_source_label(&c.source),
                    snippet
                )
            })
            .collect();
        let joined: String = lines.join("\n").chars().take(1000).collect();
        embed = embed.field("💬 Переписка", joined, false);
    }
    embed
}

fn report_action_rows(report_id: &str, current_status: &str) -> Vec<CreateActionRow> {
    let closed = matches!(current_status, "resolved" | "dismissed");
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new(format!("report:status:{report_id}:reviewed"))
            .label("Взять в работу")
            .style(ButtonStyle::Primary)
            .disabled(closed || current_status == "reviewed"),
        CreateButton::new(format!("report:status:{report_id}:resolved"))
            .label("Решено")
            .style(ButtonStyle::Success)
            .disabled(closed),
        CreateButton::new(format!("report:status:{report_id}:dismissed"))
            .label("Отклонить")
            .style(ButtonStyle::Danger)
            .disabled(closed),
        CreateButton::new(format!("report:reply:{report_id}"))
            .label("💬 Ответить")
            .style(ButtonStyle::Secondary),
    ])]
}

async fn reports_bridge_loop(
    http: Arc<serenity::Http>,
    review_channel_id: ChannelId,
    panel: PanelClient,
) {
    let mut interval = tokio::time::interval(Duration::from_secs(8));

    loop {
        interval.tick().await;
        let pending = match panel.pending_reports().await {
            Ok(res) => res,
            Err(err) => {
                warn!(error = %err, "Failed to poll pending reports from panel");
                continue;
            }
        };

        for r in pending.reports {
            let status = if r.status.is_empty() {
                "open"
            } else {
                r.status.as_str()
            };
            let source = if r.source.is_empty() {
                "web"
            } else {
                r.source.as_str()
            };
            let embed = build_report_embed(
                &r.kind,
                &r.subject,
                &r.body,
                &r.reporter,
                r.target_username.as_deref(),
                source,
                status,
                r.status_note.as_deref(),
                &r.comments,
            );

            match review_channel_id
                .send_message(
                    &http,
                    CreateMessage::new()
                        .embed(embed)
                        .components(report_action_rows(&r.id, status)),
                )
                .await
            {
                Ok(msg) => {
                    if let Err(err) = panel
                        .ack_report(
                            &r.id,
                            &review_channel_id.to_string(),
                            &msg.id.to_string(),
                            status,
                            r.status_note.as_deref(),
                            r.latest_comment_id,
                        )
                        .await
                    {
                        warn!(error = %err, report_id = %r.id, "Failed to ack report card");
                    }
                }
                Err(err) => {
                    warn!(error = %err, report_id = %r.id, "Failed to post report card");
                }
            }
        }

        for u in pending.updates {
            let (Ok(ch_id), Ok(msg_id)) = (u.channel_id.parse::<u64>(), u.message_id.parse::<u64>())
            else {
                continue;
            };
            let source = if u.source.is_empty() {
                "web"
            } else {
                u.source.as_str()
            };
            let embed = build_report_embed(
                &u.kind,
                &u.subject,
                &u.body,
                &u.reporter,
                u.target_username.as_deref(),
                source,
                &u.status,
                u.status_note.as_deref(),
                &u.comments,
            );
            match ChannelId::new(ch_id)
                .edit_message(
                    &http,
                    MessageId::new(msg_id),
                    EditMessage::new()
                        .embed(embed)
                        .components(report_action_rows(&u.report_id, &u.status)),
                )
                .await
            {
                Ok(_) => {
                    if let Err(err) = panel
                        .ack_report(
                            &u.report_id,
                            &u.channel_id,
                            &u.message_id,
                            &u.status,
                            u.status_note.as_deref(),
                            u.latest_comment_id,
                        )
                        .await
                    {
                        warn!(error = %err, report_id = %u.report_id, "Failed to ack updated report card");
                    }
                }
                Err(err) => {
                    warn!(error = %err, report_id = %u.report_id, "Failed to edit report card");
                    // Avoid infinite retry loops if the message was deleted in Discord.
                    let err_s = err.to_string();
                    if err_s.contains("Unknown Message") || err_s.contains("Unknown Channel") {
                        let _ = panel
                            .ack_report(
                                &u.report_id,
                                &u.channel_id,
                                &u.message_id,
                                &u.status,
                                u.status_note.as_deref(),
                                u.latest_comment_id,
                            )
                            .await;
                    }
                }
            }
        }
    }
}

async fn handle_report_status(
    ctx: &serenity::Context,
    component: &ComponentInteraction,
    report_id: &str,
    status: &str,
    data: &Data,
) -> Result<(), Error> {
    let perms = component
        .member
        .as_ref()
        .and_then(|m| m.permissions)
        .unwrap_or(Permissions::empty());
    if !perms.contains(Permissions::MODERATE_MEMBERS)
        && !perms.contains(Permissions::ADMINISTRATOR)
    {
        return Err("Недостаточно прав для обработки жалоб.".into());
    }

    data.panel
        .set_report_status(report_id, status, &component.user.name)
        .await?;

    let note = format!("Обновлено в Discord ({})", component.user.name);

    let (status_label, color) = report_status_meta(status);
    let orig = component.message.embeds.first();
    let title = orig
        .and_then(|e| e.title.as_deref())
        .unwrap_or("Жалоба");
    let description = orig
        .and_then(|e| e.description.as_deref())
        .unwrap_or("");
    let existing_thread = orig
        .and_then(|e| e.fields.iter().find(|f| f.name == "💬 Переписка"))
        .map(|f| f.value.clone());

    let mut updated_embed = CreateEmbed::new()
        .title(title)
        .description(description)
        .color(color)
        .field(
            "Статус",
            format!("{status_label} (<@{}>)", component.user.id),
            true,
        );
    if let Some(thread) = existing_thread {
        updated_embed = updated_embed.field("💬 Переписка", thread, false);
    } else {
        updated_embed = updated_embed.field("Комментарий", note, false);
    }

    component
        .create_response(
            ctx,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(updated_embed)
                    .components(report_action_rows(report_id, status)),
            ),
        )
        .await?;

    Ok(())
}

async fn news_bridge_loop(
    http: Arc<serenity::Http>,
    news_channel_id: ChannelId,
    panel: PanelClient,
) {
    let mut interval = tokio::time::interval(Duration::from_secs(10));
    loop {
        interval.tick().await;
        let posts = match panel.pending_news().await {
            Ok(list) => list,
            Err(err) => {
                warn!(error = %err, "Failed to poll pending news from panel");
                continue;
            }
        };

        for post in posts {
            let (cat_label, color) = match post.category.as_str() {
                "update" => ("✨ Обновление", AERO_GREEN),
                "event" => ("🎉 Событие", AERO_CYAN),
                "maintenance" => ("🛠️ Тех. работы", AERO_WARN),
                _ => ("📢 Объявление", AERO_BLUE),
            };
            let pin_prefix = if post.pinned { "📌 " } else { "" };
            let title = format!("{pin_prefix}{}", post.title);
            let body_trim: String = post.body.chars().take(3900).collect();
            let mut embed = CreateEmbed::new()
                .title(title)
                .description(format!("**{cat_label}**\n\n{body_trim}"))
                .color(color)
                .footer(CreateEmbedFooter::new(format!(
                    "Автор: {} · oasisaero.ru",
                    post.author_name
                )));
            if let Some(url) = post.image_url.as_deref().filter(|s| !s.is_empty()) {
                embed = embed.image(url);
            }

            let existing = post
                .discord_channel_id
                .as_deref()
                .and_then(|c| c.parse::<u64>().ok())
                .zip(
                    post.discord_message_id
                        .as_deref()
                        .and_then(|m| m.parse::<u64>().ok()),
                );

            if let Some((ch_id, msg_id)) = existing {
                match ChannelId::new(ch_id)
                    .edit_message(&http, MessageId::new(msg_id), EditMessage::new().embed(embed.clone()))
                    .await
                {
                    Ok(_) => {
                        if let Err(err) = panel
                            .ack_news(&post.id, &ch_id.to_string(), &msg_id.to_string())
                            .await
                        {
                            warn!(error = %err, post_id = %post.id, "Failed to ack edited Discord news");
                        }
                        continue;
                    }
                    Err(err) => {
                        warn!(error = %err, post_id = %post.id, "Failed to edit Discord news message; sending fresh");
                    }
                }
            }

            match news_channel_id
                .send_message(&http, CreateMessage::new().embed(embed))
                .await
            {
                Ok(msg) => {
                    if let Err(err) = panel
                        .ack_news(
                            &post.id,
                            &news_channel_id.to_string(),
                            &msg.id.to_string(),
                        )
                        .await
                    {
                        warn!(error = %err, post_id = %post.id, "Failed to ack Discord news post");
                    }
                }
                Err(err) => {
                    warn!(error = %err, post_id = %post.id, "Failed to publish Discord news post");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(id: i64, category: &str, detail: &str) -> AuditEvent {
        AuditEvent {
            id,
            at: "2026-12-25 18:30:00".into(),
            event: "something".into(),
            user_id: None,
            user_login: None,
            detail: Some(detail.into()),
            ip: None,
            category: category.into(),
            level: "info".into(),
        }
    }

    #[test]
    fn audit_events_are_joined_by_thread_and_keep_their_order() {
        let events = [
            event(1, "activity", "a"),
            event(2, "activity", "b"),
            event(3, "errors", "c"),
            event(4, "activity", "d"),
        ];
        let batches = batch_audit_lines(&events);
        let shape: Vec<_> = batches.iter().map(|(c, id, _)| (c.as_str(), *id)).collect();
        assert_eq!(shape, [("activity", 2), ("errors", 3), ("activity", 4)]);
        assert_eq!(batches[0].2.lines().count(), 2);
    }

    #[test]
    fn long_russian_text_never_exceeds_the_discord_limit() {
        let events: Vec<_> = (1..=5).map(|id| event(id, "activity", &"ж".repeat(1500))).collect();
        let batches = batch_audit_lines(&events);
        assert_eq!(batches.len(), 5);
        assert!(batches.iter().all(|(_, _, text)| text.chars().count() <= 2000));
        assert!(chat_line("game", "Игрок", &"я".repeat(3000)).chars().count() <= 2000);
    }

    #[test]
    fn player_text_can_never_ping_anyone() {
        let body = serde_json::to_value(quiet_message("@everyone")).unwrap();
        assert_eq!(body["allowed_mentions"]["parse"], serde_json::json!([]));
    }

    #[test]
    fn clan_chat_sanitizer_strips_controls_and_caps_length() {
        assert_eq!(
            sanitize_clan_chat_body("  Привет\n\tмир  §a!  "),
            Some("Привет мир a!".into())
        );
        assert_eq!(sanitize_clan_chat_body("   \n\t§  "), None);
        let long = "ж".repeat(400);
        let out = sanitize_clan_chat_body(&long).unwrap();
        assert_eq!(out.chars().count(), 256);
    }

    #[test]
    fn discord_audit_line_omits_raw_user_ip() {
        let mut ev = event(10, "auth", "login_ok");
        ev.ip = Some("203.0.113.42".into());
        let line = format_audit_plain_text(&ev);
        assert!(!line.contains("203.0.113.42"));
    }

    #[test]
    fn thread_member_diff_adds_new_and_removes_departed_but_keeps_bot() {
        let bot = UserId::new(999);
        let current = HashSet::from([bot, UserId::new(10), UserId::new(20)]);
        let desired = HashSet::from([UserId::new(20), UserId::new(30)]);
        let (to_add, to_remove) = diff_thread_members(&current, &desired, bot);
        assert_eq!(to_add, vec![UserId::new(30)]);
        assert_eq!(to_remove, vec![UserId::new(10)]);
    }
}
