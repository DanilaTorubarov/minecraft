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
    #[serde(default)]
    pub coins: i64,
    #[serde(default)]
    pub clan_tag: Option<String>,
    #[serde(default)]
    pub clan_name: Option<String>,
    #[serde(default)]
    pub play_seconds: i64,
    #[serde(default)]
    pub logins: i64,
    #[serde(default)]
    pub first_seen_at: Option<String>,
    #[serde(default)]
    pub last_seen_at: Option<String>,
    #[serde(default)]
    pub blocks_placed: i64,
    #[serde(default)]
    pub blocks_broken: i64,
    #[serde(default)]
    pub ores_mined: i64,
    #[serde(default)]
    pub logs_chopped: i64,
    #[serde(default)]
    pub mobs_killed: i64,
    #[serde(default)]
    pub deaths: i64,
    #[serde(default)]
    pub damage_dealt: i64,
    #[serde(default)]
    pub damage_taken: i64,
    #[serde(default)]
    pub raids_won: i64,
    #[serde(default)]
    pub distance_cm: i64,
    #[serde(default)]
    pub jumps: i64,
    #[serde(default)]
    pub times_slept: i64,
    #[serde(default)]
    pub items_crafted: i64,
    #[serde(default)]
    pub items_smelted: i64,
    #[serde(default)]
    pub items_enchanted: i64,
    #[serde(default)]
    pub items_picked_up: i64,
    #[serde(default)]
    pub tools_broken: i64,
    #[serde(default)]
    pub villager_trades: i64,
    #[serde(default)]
    pub fish_caught: i64,
    #[serde(default)]
    pub crops_harvested: i64,
    #[serde(default)]
    pub animals_bred: i64,
    #[serde(default)]
    pub food_eaten: i64,
    #[serde(default)]
    pub advancements: i64,
}

#[derive(Debug, Deserialize)]
pub struct StatsResponse {
    pub linked: bool,
    #[serde(default)]
    pub bank_coins: Option<i64>,
    pub accounts: Vec<StatsAccount>,
}

#[derive(Debug, Deserialize)]
pub struct WalletAccountDto {
    pub username: String,
    pub coins: i64,
}

#[derive(Debug, Deserialize)]
pub struct PrivateBlockDto {
    pub owner: String,
    pub block_index: i32,
    pub placed: bool,
    pub world: String,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub radius: i32,
    pub fuel_seconds: i64,
    pub fuel_tier: i32,
    #[serde(default)]
    pub members: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct WalletResponse {
    pub linked: bool,
    #[serde(default)]
    pub bank_coins: i64,
    #[serde(default)]
    pub accounts: Vec<WalletAccountDto>,
    #[serde(default)]
    pub privates: Vec<PrivateBlockDto>,
}

#[derive(Debug, Deserialize)]
pub struct ClanMemberDto {
    pub username: String,
    pub role: String,
}

#[derive(Debug, Deserialize)]
pub struct ClanRelationDto {
    pub status: String,
    pub other_tag: String,
    pub other_name: String,
}

#[derive(Debug, Deserialize)]
pub struct ClanInfoDto {
    pub tag: String,
    pub name: String,
    pub description: String,
    pub leader_username: String,
    pub coins: i64,
    pub my_role: String,
    #[serde(default)]
    pub members: Vec<ClanMemberDto>,
    #[serde(default)]
    pub relations: Vec<ClanRelationDto>,
}

#[derive(Debug, Deserialize)]
pub struct ClanResponse {
    pub linked: bool,
    pub clan: Option<ClanInfoDto>,
}

#[derive(Debug, Deserialize)]
pub struct MailParcelDto {
    pub sender_username: String,
    pub recipient_username: String,
    pub coins: i64,
    pub item_name: Option<String>,
    pub quantity: i32,
    pub message: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
pub struct MailResponse {
    pub linked: bool,
    #[serde(default)]
    pub parcels: Vec<MailParcelDto>,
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
    #[serde(default)]
    pub report_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DmNotificationsResponse {
    notifications: Vec<DmNotification>,
}

#[derive(Debug, Deserialize)]
pub struct ChatMessageDto {
    pub sender_name: String,
    pub text: String,
    pub source: String,
}

#[derive(Debug, Deserialize)]
pub struct AuditEvent {
    pub id: i64,
    pub at: String,
    pub event: String,
    pub user_login: Option<String>,
    pub detail: Option<String>,
    pub ip: Option<String>,
    pub category: String,
    pub level: String,
}

#[derive(Debug, Deserialize)]
pub struct AuditEventsResponse {
    pub events: Vec<AuditEvent>,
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
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub status_note: Option<String>,
    #[serde(default)]
    pub latest_comment_id: i64,
    #[serde(default)]
    pub comments: Vec<ReportCommentDto>,
}

#[derive(Debug, Deserialize)]
pub struct ReportCommentDto {
    #[allow(dead_code)]
    pub id: i64,
    pub author_role: String,
    pub author_name: String,
    pub source: String,
    pub body: String,
    #[allow(dead_code)]
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
pub struct ReportCardUpdateDto {
    pub report_id: String,
    pub chat_id: i64,
    pub message_id: i64,
    pub kind: String,
    pub subject: String,
    pub body: String,
    pub reporter: String,
    pub target_username: Option<String>,
    #[serde(default)]
    pub source: String,
    pub status: String,
    #[serde(default)]
    pub status_note: Option<String>,
    #[serde(default)]
    pub latest_comment_id: i64,
    #[serde(default)]
    pub comments: Vec<ReportCommentDto>,
}

#[derive(Debug, Deserialize)]
struct ReportByMessageResponse {
    report_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ReportsPendingResponse {
    pub reports: Vec<ReportItemDto>,
    #[serde(default)]
    pub updates: Vec<ReportCardUpdateDto>,
}

#[derive(Debug, Deserialize)]
pub struct CreateReportResponse {
    pub id: String,
    #[allow(dead_code)]
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct MyReportDto {
    #[allow(dead_code)]
    pub id: String,
    pub kind: String,
    pub subject: String,
    pub status: String,
    pub status_note: Option<String>,
    pub target_username: Option<String>,
    #[serde(default)]
    pub source: String,
    pub created_at: String,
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

    pub async fn market(&self, query: Option<&str>) -> Result<MarketResponse, PanelError> {
        let mut url = reqwest::Url::parse(&format!("{}/internal/discord/market", self.base_url))
            .map_err(|e| PanelError::Request(e.to_string()))?;
        if let Some(q) = query.map(str::trim).filter(|s| !s.is_empty()) {
            url.query_pairs_mut().append_pair("q", q);
        }
        self.get_json(url.to_string()).await
    }

    pub async fn wallet(&self, telegram_id: i64) -> Result<WalletResponse, PanelError> {
        self.get_json(format!(
            "{}/internal/telegram/wallet?telegram_id={telegram_id}",
            self.base_url
        ))
        .await
    }

    pub async fn clan(&self, telegram_id: i64) -> Result<ClanResponse, PanelError> {
        self.get_json(format!(
            "{}/internal/telegram/clan?telegram_id={telegram_id}",
            self.base_url
        ))
        .await
    }

    pub async fn mail(&self, telegram_id: i64) -> Result<MailResponse, PanelError> {
        self.get_json(format!(
            "{}/internal/telegram/mail?telegram_id={telegram_id}",
            self.base_url
        ))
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
    ) -> Result<(), PanelError> {
        self.post_empty(
            format!("{}/internal/telegram/chat/send", self.base_url),
            &serde_json::json!({
                "telegram_id": telegram_id,
                "telegram_username": telegram_username,
                "telegram_message_id": telegram_message_id,
                "text": text,
            }),
        )
        .await
    }

    pub async fn poll_audit(&self, limit: i64) -> Result<Vec<AuditEvent>, PanelError> {
        let res: AuditEventsResponse = self
            .get_json(format!("{}/internal/telegram/audit/poll?limit={limit}", self.base_url))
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

    /// The newest log entries, newest first. `filter` is empty, `problems` or a category.
    pub async fn recent_audit(&self, filter: &str) -> Result<Vec<AuditEvent>, PanelError> {
        let res: AuditEventsResponse = self
            .post_json(
                format!("{}/internal/telegram/audit/recent", self.base_url),
                &serde_json::json!({ "filter": filter }),
            )
            .await?;
        Ok(res.events)
    }

    pub async fn pending_reports(&self) -> Result<ReportsPendingResponse, PanelError> {
        self.get_json(format!(
            "{}/internal/telegram/reports/pending",
            self.base_url
        ))
        .await
    }

    pub async fn ack_report(
        &self,
        report_id: &str,
        chat_id: i64,
        message_id: i64,
        status: &str,
        status_note: Option<&str>,
        last_comment_id: i64,
    ) -> Result<(), PanelError> {
        self.post_empty(
            format!("{}/internal/telegram/reports/ack", self.base_url),
            &serde_json::json!({
                "report_id": report_id,
                "chat_id": chat_id,
                "message_id": message_id,
                "status": status,
                "status_note": status_note,
                "last_comment_id": last_comment_id,
            }),
        )
        .await
    }

    pub async fn report_by_message(
        &self,
        chat_id: i64,
        message_id: i64,
    ) -> Result<Option<String>, PanelError> {
        let res: ReportByMessageResponse = self
            .get_json(format!(
                "{}/internal/telegram/reports/by-message?chat_id={chat_id}&message_id={message_id}",
                self.base_url
            ))
            .await?;
        Ok(res.report_id)
    }

    pub async fn reply_report(
        &self,
        report_id: &str,
        author_role: &str,
        author_name: &str,
        body: &str,
        telegram_id: i64,
    ) -> Result<ReportCommentDto, PanelError> {
        self.post_json(
            format!("{}/internal/reports/reply", self.base_url),
            &serde_json::json!({
                "report_id": report_id,
                "author_role": author_role,
                "author_name": author_name,
                "source": "telegram",
                "body": body,
                "telegram_id": telegram_id,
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
            format!("{}/internal/telegram/reports/status", self.base_url),
            &serde_json::json!({
                "report_id": report_id,
                "status": status,
                "actor": actor,
                "source": "telegram",
            }),
        )
        .await
    }

    pub async fn create_report(
        &self,
        telegram_id: i64,
        telegram_username: &str,
        kind: &str,
        subject: &str,
        body: &str,
        target_username: Option<&str>,
    ) -> Result<CreateReportResponse, PanelError> {
        self.post_json(
            format!("{}/internal/telegram/reports/create", self.base_url),
            &serde_json::json!({
                "telegram_id": telegram_id,
                "telegram_username": telegram_username,
                "kind": kind,
                "subject": subject,
                "body": body,
                "target_username": target_username,
            }),
        )
        .await
    }

    pub async fn my_reports(&self, telegram_id: i64) -> Result<Vec<MyReportDto>, PanelError> {
        self.get_json(format!(
            "{}/internal/telegram/reports/mine?telegram_id={telegram_id}",
            self.base_url
        ))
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

    pub async fn pending_news(&self) -> Result<Vec<NewsSyncItemDto>, PanelError> {
        let res: NewsPendingResponse = self
            .get_json(format!("{}/internal/telegram/news/pending", self.base_url))
            .await?;
        Ok(res.posts)
    }

    pub async fn ack_news(
        &self,
        post_id: &str,
        chat_id: &str,
        message_id: i64,
    ) -> Result<(), PanelError> {
        self.post_empty(
            format!("{}/internal/telegram/news/ack", self.base_url),
            &serde_json::json!({
                "post_id": post_id,
                "chat_id": chat_id,
                "message_id": message_id,
            }),
        )
        .await
    }
}

#[derive(Debug, Deserialize)]
pub struct NewsSyncItemDto {
    pub id: String,
    pub title: String,
    pub body: String,
    pub category: String,
    pub image_url: Option<String>,
    pub pinned: bool,
    pub author_name: String,
    #[allow(dead_code)]
    pub created_at: String,
    pub telegram_chat_id: Option<String>,
    pub telegram_message_id: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct NewsPendingResponse {
    posts: Vec<NewsSyncItemDto>,
}
