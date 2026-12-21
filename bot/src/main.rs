mod commands;
mod config;
mod panel;

use commands::{AERO_BLUE, AERO_GREEN};
use config::Config;
use panel::PanelClient;
use poise::serenity_prelude::{
    self as serenity, ButtonStyle, ChannelId, ChannelType, ComponentInteraction,
    ComponentInteractionDataKind, CreateActionRow, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage, CreateThread,
    EditMessage, EditThread, FullEvent, GatewayIntents, Member, MessageId, RoleId,
};
use std::collections::HashSet;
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
        | GatewayIntents::GUILD_MODERATION;

    let framework = poise::Framework::builder()
        .options(poise::FrameworkOptions {
            commands: vec![
                commands::setup_rules(),
                commands::setup_tickets(),
                commands::mute(),
                commands::kick(),
                commands::ban(),
                commands::clear(),
                commands::online(),
                commands::stats(),
                commands::market(),
            ],
            event_handler: |ctx, event, _framework, data| {
                Box::pin(event_handler(ctx, event, data))
            },
            ..Default::default()
        })
        .setup(move |ctx, ready, framework| {
            Box::pin(async move {
                info!(bot = %ready.user.name, guild = %guild_id, "Bot connected, registering guild commands");
                poise::builtins::register_in_guild(
                    ctx,
                    &framework.options().commands,
                    guild_id,
                )
                .await?;

                if let (Some(linked_role_id), true) =
                    (config.role_linked_id, panel.is_configured())
                {
                    let http = Arc::clone(&ctx.http);
                    let sync_panel = panel.clone();
                    tokio::spawn(async move {
                        linked_role_sync_loop(http, guild_id, linked_role_id, sync_panel).await;
                    });
                } else {
                    info!("@Linked role auto-sync disabled (requires DISCORD_ROLE_LINKED_ID and LINK_SERVICE_TOKEN)");
                }

                Ok(Data { config, panel })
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
