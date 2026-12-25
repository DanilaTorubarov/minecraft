use std::collections::HashSet;
use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub token: String,
    pub owner_ids: HashSet<i64>,
    pub group_chat_id: Option<i64>,
    /// Dedicated Telegram news channel (ТГК, @username or -100...). Never falls back to group_chat_id.
    pub news_channel_id: Option<String>,
    /// Private chat or channel that receives the whole admin log. Without it only
    /// warnings and errors are sent, to the owners.
    pub log_chat_id: Option<i64>,
    pub panel_url: String,
    pub service_token: Option<String>,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let token = env::var("TELEGRAM_BOT_TOKEN")
            .map_err(|_| "Missing required env var: TELEGRAM_BOT_TOKEN".to_string())?
            .trim()
            .to_string();
        if token.is_empty() {
            return Err("TELEGRAM_BOT_TOKEN must not be empty".to_string());
        }

        let owner_ids = env::var("TELEGRAM_OWNER_IDS")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<i64>().ok())
            .collect::<HashSet<_>>();

        let group_chat_id = env::var("TELEGRAM_GROUP_CHAT_ID")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|raw| {
                raw.parse::<i64>()
                    .map_err(|e| format!("Invalid TELEGRAM_GROUP_CHAT_ID ('{raw}'): {e}"))
            })
            .transpose()?;

        let news_channel_id = env::var("TELEGRAM_NEWS_CHANNEL_ID")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let log_chat_id = env::var("TELEGRAM_LOG_CHAT_ID")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|raw| {
                raw.parse::<i64>()
                    .map_err(|e| format!("Invalid TELEGRAM_LOG_CHAT_ID ('{raw}'): {e}"))
            })
            .transpose()?;

        let panel_url = env::var("PANEL_INTERNAL_URL")
            .ok()
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "http://app:8080".to_string());

        let service_token = env::var("LINK_SERVICE_TOKEN")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        Ok(Self {
            token,
            owner_ids,
            group_chat_id,
            news_channel_id,
            log_chat_id,
            panel_url,
            service_token,
        })
    }

    pub fn is_owner(&self, user_id: i64) -> bool {
        self.owner_ids.contains(&user_id)
    }
}
