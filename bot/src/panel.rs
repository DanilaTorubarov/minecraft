use reqwest::{Client, StatusCode};
use serde::Deserialize;
use std::time::Duration;

#[derive(Clone)]
pub struct PanelClient {
    http: Client,
    base_url: String,
    service_token: Option<String>,
}

#[derive(Debug)]
pub enum PanelError {
    NotConfigured,
    Unauthorized,
    Http(StatusCode),
    Request(String),
}

impl std::fmt::Display for PanelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PanelError::NotConfigured => write!(f, "LINK_SERVICE_TOKEN is not configured"),
            PanelError::Unauthorized => write!(f, "Panel rejected service token"),
            PanelError::Http(code) => write!(f, "Panel returned HTTP {code}"),
            PanelError::Request(msg) => write!(f, "Panel request failed: {msg}"),
        }
    }
}

impl std::error::Error for PanelError {}

#[derive(Debug, Deserialize)]
pub struct LinkedResponse {
    pub discord_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct DiscordStatusResponse {
    pub linked: bool,
    #[allow(dead_code)]
    pub discord_username: Option<String>,
    #[allow(dead_code)]
    pub login: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct OnlinePlayer {
    pub username: String,
    pub world: Option<String>,
    pub ping: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct OnlineResponse {
    pub online: bool,
    pub server_version: String,
    pub tps: Option<f64>,
    pub players: Vec<OnlinePlayer>,
}

#[derive(Debug, Deserialize)]
pub struct StatsAccount {
    pub username: String,
    pub play_seconds: i64,
    pub blocks_placed: i64,
    pub blocks_broken: i64,
    pub mobs_killed: i64,
    pub deaths: i64,
    pub distance_cm: i64,
    pub items_crafted: i64,
    pub advancements: i64,
}

#[derive(Debug, Deserialize)]
pub struct StatsResponse {
    pub linked: bool,
    pub accounts: Vec<StatsAccount>,
}

#[derive(Debug, Deserialize)]
pub struct MarketListing {
    #[allow(dead_code)]
    pub id: String,
    pub seller: String,
    pub item_key: Option<String>,
    pub display_name: Option<String>,
    pub remaining: i32,
    pub unit_price: Option<i64>,
    pub lot_price: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct MarketResponse {
    pub total_active: i64,
    pub listings: Vec<MarketListing>,
}

impl PanelClient {
    pub fn new(base_url: String, service_token: Option<String>) -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .expect("failed to build reqwest client");
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_string(),
            service_token,
        }
    }

    pub fn is_configured(&self) -> bool {
        self.service_token.is_some()
    }

    async fn get_json<T: serde::de::DeserializeOwned>(&self, url: String) -> Result<T, PanelError> {
        let token = self
            .service_token
            .as_deref()
            .ok_or(PanelError::NotConfigured)?;

        let resp = self
            .http
            .get(&url)
            .bearer_auth(token)
            .send()
            .await
            .map_err(|e| PanelError::Request(e.to_string()))?;

        match resp.status() {
            s if s.is_success() => resp
                .json::<T>()
                .await
                .map_err(|e| PanelError::Request(e.to_string())),
            StatusCode::UNAUTHORIZED => Err(PanelError::Unauthorized),
            StatusCode::SERVICE_UNAVAILABLE => Err(PanelError::NotConfigured),
            other => Err(PanelError::Http(other)),
        }
    }

    pub async fn linked_discord_ids(&self) -> Result<Vec<String>, PanelError> {
        let res: LinkedResponse = self
            .get_json(format!("{}/internal/discord/linked", self.base_url))
            .await?;
        Ok(res.discord_ids)
    }

    pub async fn discord_status(&self, discord_id: u64) -> Result<DiscordStatusResponse, PanelError> {
        self.get_json(format!(
            "{}/internal/discord/status/{discord_id}",
            self.base_url
        ))
        .await
    }

    pub async fn online(&self) -> Result<OnlineResponse, PanelError> {
        self.get_json(format!("{}/internal/discord/online", self.base_url))
            .await
    }

    pub async fn stats(
        &self,
        discord_id: Option<u64>,
        username: Option<&str>,
    ) -> Result<StatsResponse, PanelError> {
        let mut url = reqwest::Url::parse(&format!("{}/internal/discord/stats", self.base_url))
            .map_err(|e| PanelError::Request(e.to_string()))?;
        {
            let mut pairs = url.query_pairs_mut();
            if let Some(id) = discord_id {
                pairs.append_pair("discord_id", &id.to_string());
            }
            if let Some(name) = username {
                pairs.append_pair("username", name);
            }
        }
        self.get_json(url.to_string()).await
    }

    pub async fn market(&self) -> Result<MarketResponse, PanelError> {
        self.get_json(format!("{}/internal/discord/market", self.base_url))
            .await
    }
}
