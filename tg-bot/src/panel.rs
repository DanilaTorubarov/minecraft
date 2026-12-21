use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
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
    NotFound,
    Conflict,
    Forbidden,
    Http(StatusCode),
    Request(String),
}

impl std::fmt::Display for PanelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PanelError::NotConfigured => write!(f, "LINK_SERVICE_TOKEN is not configured"),
            PanelError::Unauthorized => write!(f, "Panel rejected service token"),
            PanelError::NotFound => write!(f, "Not found"),
            PanelError::Conflict => write!(f, "Conflict"),
            PanelError::Forbidden => write!(f, "Forbidden"),
            PanelError::Http(code) => write!(f, "Panel returned HTTP {code}"),
            PanelError::Request(msg) => write!(f, "Panel request failed: {msg}"),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct ClaimResponse {
    pub login: String,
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

#[derive(Debug, Deserialize)]
pub struct DmNotification {
    pub dedupe_key: String,
    pub telegram_id: i64,
    pub kind: String,
    pub title: String,
    pub message: String,
}

#[derive(Debug, Deserialize)]
struct DmNotificationsResponse {
    notifications: Vec<DmNotification>,
}

#[derive(Debug, Deserialize)]
pub struct AuditEvent {
    pub id: i64,
    pub at: String,
    pub event: String,
    pub user_login: Option<String>,
    pub detail: Option<String>,
    pub ip: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AuditPollResponse {
    events: Vec<AuditEvent>,
}

#[derive(Debug, Deserialize)]
pub struct ChatMessageDto {
    pub sender_name: String,
    pub text: String,
    pub conversation_id: Option<String>,
    pub conversation_title: Option<String>,
    pub participant_telegram_ids: Vec<i64>,
}

#[derive(Debug, Deserialize)]
pub struct ChatPollResponse {
    pub messages: Vec<ChatMessageDto>,
    pub max_id: i64,
}

#[derive(Debug, Deserialize)]
pub struct ReportItemDto {
    pub id: String,
    pub kind: String,
    pub subject: String,
    pub body: String,
    pub reporter: String,
    pub target_username: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ReportsPendingResponse {
    reports: Vec<ReportItemDto>,
}

#[derive(Debug, Deserialize)]
struct CommandOutputResponse {
    output: Vec<String>,
}

impl PanelClient {
    pub fn new(base_url: String, service_token: Option<String>) -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .expect("failed to build panel http client");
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
        let token = self.service_token.as_deref().ok_or(PanelError::NotConfigured)?;
        let resp = self
            .http
            .get(&url)
            .bearer_auth(token)
            .send()
            .await
            .map_err(|e| PanelError::Request(e.to_string()))?;
        Self::handle_json(resp).await
    }

    async fn post_empty<B: Serialize>(&self, url: String, body: &B) -> Result<(), PanelError> {
        let token = self.service_token.as_deref().ok_or(PanelError::NotConfigured)?;
        let resp = self
            .http
            .post(&url)
            .bearer_auth(token)
            .json(body)
            .send()
            .await
            .map_err(|e| PanelError::Request(e.to_string()))?;
        match resp.status() {
            s if s.is_success() => Ok(()),
            StatusCode::UNAUTHORIZED => Err(PanelError::Unauthorized),
            StatusCode::SERVICE_UNAVAILABLE => Err(PanelError::NotConfigured),
            StatusCode::NOT_FOUND => Err(PanelError::NotFound),
            StatusCode::CONFLICT => Err(PanelError::Conflict),
            StatusCode::FORBIDDEN => Err(PanelError::Forbidden),
            other => Err(PanelError::Http(other)),
        }
    }

    async fn post_json<B: Serialize, T: serde::de::DeserializeOwned>(
        &self,
        url: String,
        body: &B,
    ) -> Result<T, PanelError> {
        let token = self.service_token.as_deref().ok_or(PanelError::NotConfigured)?;
        let resp = self
            .http
            .post(&url)
            .bearer_auth(token)
            .json(body)
            .send()
            .await
            .map_err(|e| PanelError::Request(e.to_string()))?;
        Self::handle_json(resp).await
    }

    async fn handle_json<T: serde::de::DeserializeOwned>(
        resp: reqwest::Response,
    ) -> Result<T, PanelError> {
        match resp.status() {
            s if s.is_success() => resp
                .json::<T>()
                .await
                .map_err(|e| PanelError::Request(e.to_string())),
            StatusCode::UNAUTHORIZED => Err(PanelError::Unauthorized),
            StatusCode::SERVICE_UNAVAILABLE => Err(PanelError::NotConfigured),
            StatusCode::NOT_FOUND => Err(PanelError::NotFound),
            StatusCode::CONFLICT => Err(PanelError::Conflict),
            StatusCode::FORBIDDEN => Err(PanelError::Forbidden),
            other => Err(PanelError::Http(other)),
        }
    }

    pub async fn claim_link(
        &self,
        code: &str,
        telegram_id: i64,
        telegram_username: &str,
    ) -> Result<String, PanelError> {
        let res: ClaimResponse = self
            .post_json(
                format!("{}/internal/telegram/link/claim", self.base_url),
                &serde_json::json!({
                    "code": code,
                    "telegram_id": telegram_id,
                    "telegram_username": telegram_username,
                }),
            )
            .await?;
        Ok(res.login)
    }

    pub async fn online(&self) -> Result<OnlineResponse, PanelError> {
        self.get_json(format!("{}/internal/discord/online", self.base_url))
            .await
    }

    pub async fn market(&self) -> Result<MarketResponse, PanelError> {
        self.get_json(format!("{}/internal/discord/market", self.base_url))
            .await
    }

    pub async fn stats(
        &self,
        telegram_id: Option<i64>,
        username: Option<&str>,
    ) -> Result<StatsResponse, PanelError> {
        let mut url = reqwest::Url::parse(&format!("{}/internal/telegram/stats", self.base_url))
            .map_err(|e| PanelError::Request(e.to_string()))?;
        {
            let mut pairs = url.query_pairs_mut();
            if let Some(id) = telegram_id {
                pairs.append_pair("telegram_id", &id.to_string());
            }
            if let Some(name) = username {
                pairs.append_pair("username", name);
            }
        }
        self.get_json(url.to_string()).await
    }

    pub async fn pending_notifications(&self) -> Result<Vec<DmNotification>, PanelError> {
        let res: DmNotificationsResponse = self
            .get_json(format!(
                "{}/internal/telegram/notifications/pending",
                self.base_url
            ))
            .await?;
        Ok(res.notifications)
    }

    pub async fn ack_notifications(&self, dedupe_keys: &[String]) -> Result<(), PanelError> {
        if dedupe_keys.is_empty() {
            return Ok(());
        }
        self.post_empty(
            format!("{}/internal/telegram/notifications/ack", self.base_url),
            &serde_json::json!({ "dedupe_keys": dedupe_keys }),
        )
        .await
    }

    pub async fn poll_audit(&self, limit: i64) -> Result<Vec<AuditEvent>, PanelError> {
        let res: AuditPollResponse = self
            .get_json(format!(
                "{}/internal/telegram/audit/poll?limit={limit}",
                self.base_url
            ))
            .await?;
        Ok(res.events)
    }

    pub async fn ack_audit(&self, last_id: i64) -> Result<(), PanelError> {
        self.post_empty(
            format!("{}/internal/telegram/audit/ack", self.base_url),
            &serde_json::json!({ "last_id": last_id }),
        )
        .await
    }

    pub async fn poll_chat(&self, limit: i64) -> Result<ChatPollResponse, PanelError> {
        self.get_json(format!(
            "{}/internal/telegram/chat/poll?limit={limit}",
            self.base_url
        ))
        .await
    }

    pub async fn ack_chat(&self, last_id: i64) -> Result<(), PanelError> {
        self.post_empty(
            format!("{}/internal/telegram/chat/ack", self.base_url),
            &serde_json::json!({ "last_id": last_id }),
        )
        .await
    }

    pub async fn send_chat(
        &self,
        telegram_id: i64,
        telegram_username: &str,
        telegram_message_id: &str,
        text: &str,
        conversation_id: Option<&str>,
    ) -> Result<(), PanelError> {
        self.post_empty(
            format!("{}/internal/telegram/chat/send", self.base_url),
            &serde_json::json!({
                "telegram_id": telegram_id,
                "telegram_username": telegram_username,
                "telegram_message_id": telegram_message_id,
                "text": text,
                "conversation_id": conversation_id,
            }),
        )
        .await
    }

    pub async fn pending_reports(&self) -> Result<Vec<ReportItemDto>, PanelError> {
        let res: ReportsPendingResponse = self
            .get_json(format!(
                "{}/internal/telegram/reports/pending",
                self.base_url
            ))
            .await?;
        Ok(res.reports)
    }

    pub async fn ack_report(
        &self,
        report_id: &str,
        chat_id: i64,
        message_id: i64,
    ) -> Result<(), PanelError> {
        self.post_empty(
            format!("{}/internal/telegram/reports/ack", self.base_url),
            &serde_json::json!({
                "report_id": report_id,
                "chat_id": chat_id,
                "message_id": message_id,
            }),
        )
        .await
    }

    pub async fn set_report_status(
        &self,
        report_id: &str,
        status: &str,
        actor: &str,
    ) -> Result<(), PanelError> {
        self.post_empty(
            format!("{}/internal/discord/reports/status", self.base_url),
            &serde_json::json!({
                "report_id": report_id,
                "status": status,
                "actor": actor,
            }),
        )
        .await
    }

    pub async fn admin_console(
        &self,
        command: &str,
        actor: &str,
    ) -> Result<Vec<String>, PanelError> {
        let res: CommandOutputResponse = self
            .post_json(
                format!("{}/internal/discord/admin/console", self.base_url),
                &serde_json::json!({ "command": command, "actor": actor }),
            )
            .await?;
        Ok(res.output)
    }

    pub async fn admin_broadcast(&self, message: &str, actor: &str) -> Result<(), PanelError> {
        self.post_empty(
            format!("{}/internal/discord/admin/broadcast", self.base_url),
            &serde_json::json!({ "message": message, "actor": actor }),
        )
        .await
    }

    pub async fn admin_whitelist(
        &self,
        action: &str,
        username: Option<&str>,
        actor: &str,
    ) -> Result<Vec<String>, PanelError> {
        let res: CommandOutputResponse = self
            .post_json(
                format!("{}/internal/discord/admin/whitelist", self.base_url),
                &serde_json::json!({ "action": action, "username": username, "actor": actor }),
            )
            .await?;
        Ok(res.output)
    }
}
