use poise::serenity_prelude::{ChannelId, GuildId, RoleId};
use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub token: String,
    pub guild_id: GuildId,
    pub role_guest_id: Option<RoleId>,
    pub role_player_id: RoleId,
    pub role_linked_id: Option<RoleId>,
    pub role_moderator_id: Option<RoleId>,
    pub channel_welcome_id: Option<ChannelId>,
    pub channel_tickets_review_id: Option<ChannelId>,
    pub channel_mod_log_id: Option<ChannelId>,
    pub channel_chat_bridge_id: Option<ChannelId>,
    pub channel_news_id: Option<ChannelId>,
    pub channel_clan_chat_id: Option<ChannelId>,
    pub panel_url: String,
    pub service_token: Option<String>,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let token = required_str("DISCORD_BOT_TOKEN")?;
        let guild_id = GuildId::new(required_u64("DISCORD_GUILD_ID")?);
        let role_player_id = RoleId::new(required_u64("DISCORD_ROLE_PLAYER_ID")?);

        Ok(Self {
            token,
            guild_id,
            role_guest_id: optional_u64("DISCORD_ROLE_GUEST_ID")?.map(RoleId::new),
            role_player_id,
            role_linked_id: optional_u64("DISCORD_ROLE_LINKED_ID")?.map(RoleId::new),
            role_moderator_id: optional_u64("DISCORD_ROLE_MODERATOR_ID")?.map(RoleId::new),
            channel_welcome_id: optional_u64("DISCORD_CHANNEL_WELCOME_ID")?.map(ChannelId::new),
            channel_tickets_review_id: optional_u64("DISCORD_CHANNEL_TICKETS_REVIEW_ID")?
                .map(ChannelId::new),
            channel_mod_log_id: optional_u64("DISCORD_CHANNEL_MOD_LOG_ID")?.map(ChannelId::new),
            channel_chat_bridge_id: optional_u64("DISCORD_CHANNEL_CHAT_BRIDGE_ID")?
                .map(ChannelId::new),
            channel_news_id: optional_u64("DISCORD_CHANNEL_NEWS_ID")?.map(ChannelId::new),
            channel_clan_chat_id: optional_u64("DISCORD_CHANNEL_CLAN_CHAT_ID")?
                .map(ChannelId::new),
            panel_url: optional_str("PANEL_INTERNAL_URL")
                .unwrap_or_else(|| "http://app:8080".to_string())
                .trim_end_matches('/')
                .to_string(),
            service_token: optional_str("LINK_SERVICE_TOKEN"),
        })
    }
}

fn optional_str(name: &str) -> Option<String> {
    env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn required_str(name: &str) -> Result<String, String> {
    let val = env::var(name).map_err(|_| format!("Missing required env var: {name}"))?;
    let trimmed = val.trim();
    if trimmed.is_empty() {
        return Err(format!("Env var {name} must not be empty"));
    }
    Ok(trimmed.to_string())
}

fn required_u64(name: &str) -> Result<u64, String> {
    let raw = required_str(name)?;
    raw.parse::<u64>()
        .map_err(|e| format!("Invalid u64 in env var {name} ('{raw}'): {e}"))
}

fn optional_u64(name: &str) -> Result<Option<u64>, String> {
    match env::var(name) {
        Ok(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                trimmed
                    .parse::<u64>()
                    .map(Some)
                    .map_err(|e| format!("Invalid u64 in env var {name} ('{trimmed}'): {e}"))
            }
        }
        Err(env::VarError::NotPresent) => Ok(None),
        Err(env::VarError::NotUnicode(_)) => {
            Err(format!("Env var {name} contains invalid unicode"))
        }
    }
}
