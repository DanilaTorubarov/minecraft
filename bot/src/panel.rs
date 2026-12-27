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

#[derive(Debug, Deserialize)]
pub struct KvGetResponse {
    #[allow(dead_code)]
    pub key: String,
    pub value: Option<String>,
}

#[derive(Serialize)]
struct KvSetRequest<'a> {
    value: &'a str,
}

#[derive(Debug, Deserialize)]
pub struct AuditEvent {
    pub id: i64,
    pub at: String,
    pub event: String,
    #[allow(dead_code)]
    pub user_id: Option<i64>,
    pub user_login: Option<String>,
    pub detail: Option<String>,
    #[allow(dead_code)]
    pub ip: Option<String>,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub level: String,
}

#[derive(Debug, Deserialize)]
pub struct AuditPollResponse {
    pub events: Vec<AuditEvent>,
}

#[derive(Serialize)]
struct AuditAckRequest {
    last_id: i64,
}

#[derive(Debug, Deserialize)]
pub struct PendingDmNotification {
    pub dedupe_key: String,
    pub discord_id: String,
    pub kind: String,
    pub title: String,
    pub message: String,
    #[serde(default)]
    pub report_id: Option<String>,
    #[serde(default)]
    pub conversation_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct NotificationsPendingResponse {
    pub notifications: Vec<PendingDmNotification>,
}

#[derive(Serialize)]
struct NotificationsAckRequest<'a> {
    dedupe_keys: &'a [String],
}

#[derive(Debug, Deserialize)]
pub struct ChatMessageDto {
    pub sender_name: String,
    pub text: String,
    pub source: String,
}

#[derive(Debug, Deserialize)]
pub struct ChatPollResponse {
    pub messages: Vec<ChatMessageDto>,
    pub max_id: i64,
}

#[derive(Serialize)]
struct ChatAckRequest {
    last_id: i64,
}

#[derive(Serialize)]
struct ChatSendRequest<'a> {
    discord_id: &'a str,
    discord_username: &'a str,
    discord_message_id: &'a str,
    text: &'a str,
}

#[derive(Debug, Deserialize)]
pub struct CommandOutputResponse {
    pub output: Vec<String>,
}

#[derive(Serialize)]
struct ConsoleCommandRequest<'a> {
    command: &'a str,
    actor: &'a str,
}

#[derive(Serialize)]
struct BroadcastRequest<'a> {
    message: &'a str,
    actor: &'a str,
}

#[derive(Serialize)]
struct WhitelistRequest<'a> {
    action: &'a str,
    username: Option<&'a str>,
    actor: &'a str,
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
    #[allow(dead_code)]
    pub created_at: String,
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
    pub channel_id: String,
    pub message_id: String,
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
pub struct ReportsPendingResponse {
    pub reports: Vec<ReportItemDto>,
    #[serde(default)]
    pub updates: Vec<ReportCardUpdateDto>,
}

#[derive(Serialize)]
struct ReportAckRequest<'a> {
    report_id: &'a str,
    channel_id: &'a str,
    message_id: &'a str,
    status: &'a str,
    status_note: Option<&'a str>,
    last_comment_id: i64,
}

#[derive(Serialize)]
struct ReportReplyRequest<'a> {
    report_id: &'a str,
    author_role: &'a str,
    author_name: &'a str,
    source: &'a str,
    body: &'a str,
    discord_id: &'a str,
}

#[derive(Serialize)]
struct ReportStatusRequest<'a> {
    report_id: &'a str,
    status: &'a str,
    actor: &'a str,
    source: &'a str,
}

#[derive(Serialize)]
struct CreateReportRequest<'a> {
    discord_id: &'a str,
    discord_username: &'a str,
    kind: &'a str,
    subject: &'a str,
    body: &'a str,
    target_username: Option<&'a str>,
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
    #[serde(default)]
    pub comments: Vec<ReportCommentDto>,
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

    async fn post_json<B: Serialize>(&self, url: String, body: &B) -> Result<(), PanelError> {
        let token = self
            .service_token
            .as_deref()
            .ok_or(PanelError::NotConfigured)?;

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
            other => Err(PanelError::Http(other)),
        }
    }

    pub async fn get_kv(&self, key: &str) -> Result<Option<String>, PanelError> {
        let res: KvGetResponse = self
            .get_json(format!("{}/internal/discord/kv/{key}", self.base_url))
            .await?;
        Ok(res.value)
    }

    pub async fn set_kv(&self, key: &str, value: &str) -> Result<(), PanelError> {
        self.post_json(
            format!("{}/internal/discord/kv/{key}", self.base_url),
            &KvSetRequest { value },
        )
        .await
    }

    pub async fn poll_audit(&self, limit: i64) -> Result<Vec<AuditEvent>, PanelError> {
        let res: AuditPollResponse = self
            .get_json(format!(
                "{}/internal/discord/audit/poll?limit={limit}",
                self.base_url
            ))
            .await?;
        Ok(res.events)
    }

    pub async fn ack_audit(&self, last_id: i64) -> Result<(), PanelError> {
        self.post_json(
            format!("{}/internal/discord/audit/ack", self.base_url),
            &AuditAckRequest { last_id },
        )
        .await
    }

    pub async fn pending_notifications(&self) -> Result<Vec<PendingDmNotification>, PanelError> {
        let res: NotificationsPendingResponse = self
            .get_json(format!(
                "{}/internal/discord/notifications/pending",
                self.base_url
            ))
            .await?;
        Ok(res.notifications)
    }

    pub async fn ack_notifications(&self, dedupe_keys: &[String]) -> Result<(), PanelError> {
        if dedupe_keys.is_empty() {
            return Ok(());
        }
        self.post_json(
            format!("{}/internal/discord/notifications/ack", self.base_url),
            &NotificationsAckRequest { dedupe_keys },
        )
        .await
    }

    pub async fn reply_dm(
        &self,
        discord_id: &str,
        conversation_id: &str,
        text: &str,
    ) -> Result<(), PanelError> {
        #[derive(Serialize)]
        struct DmReplyRequest<'a> {
            discord_id: &'a str,
            conversation_id: &'a str,
            text: &'a str,
        }
        self.post_json(
            format!("{}/internal/discord/dm/reply", self.base_url),
            &DmReplyRequest {
                discord_id,
                conversation_id,
                text,
            },
        )
        .await
    }

    async fn post_json_resp<B: Serialize, T: serde::de::DeserializeOwned>(
        &self,
        url: String,
        body: &B,
    ) -> Result<T, PanelError> {
        let token = self
            .service_token
            .as_deref()
            .ok_or(PanelError::NotConfigured)?;

        let resp = self
            .http
            .post(&url)
            .bearer_auth(token)
            .json(body)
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

    pub async fn poll_chat(&self, limit: i64) -> Result<ChatPollResponse, PanelError> {
        self.get_json(format!(
            "{}/internal/discord/chat/poll?limit={limit}",
            self.base_url
        ))
        .await
    }

    pub async fn ack_chat(&self, last_id: i64) -> Result<(), PanelError> {
        self.post_json(
            format!("{}/internal/discord/chat/ack", self.base_url),
            &ChatAckRequest { last_id },
        )
        .await
    }

    pub async fn send_chat(
        &self,
        discord_id: &str,
        discord_username: &str,
        discord_message_id: &str,
        text: &str,
    ) -> Result<(), PanelError> {
        self.post_json(
            format!("{}/internal/discord/chat/send", self.base_url),
            &ChatSendRequest {
                discord_id,
                discord_username,
                discord_message_id,
                text,
            },
        )
        .await
    }

    pub async fn admin_console(
        &self,
        command: &str,
        actor: &str,
    ) -> Result<Vec<String>, PanelError> {
        let res: CommandOutputResponse = self
            .post_json_resp(
                format!("{}/internal/discord/admin/console", self.base_url),
                &ConsoleCommandRequest { command, actor },
            )
            .await?;
        Ok(res.output)
    }

    pub async fn admin_broadcast(&self, message: &str, actor: &str) -> Result<(), PanelError> {
        self.post_json(
            format!("{}/internal/discord/admin/broadcast", self.base_url),
            &BroadcastRequest { message, actor },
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
            .post_json_resp(
                format!("{}/internal/discord/admin/whitelist", self.base_url),
                &WhitelistRequest {
                    action,
                    username,
                    actor,
                },
            )
            .await?;
        Ok(res.output)
    }

    pub async fn pending_reports(&self) -> Result<ReportsPendingResponse, PanelError> {
        self.get_json(format!(
            "{}/internal/discord/reports/pending",
            self.base_url
        ))
        .await
    }

    pub async fn ack_report(
        &self,
        report_id: &str,
        channel_id: &str,
        message_id: &str,
        status: &str,
        status_note: Option<&str>,
        last_comment_id: i64,
    ) -> Result<(), PanelError> {
        self.post_json(
            format!("{}/internal/discord/reports/ack", self.base_url),
            &ReportAckRequest {
                report_id,
                channel_id,
                message_id,
                status,
                status_note,
                last_comment_id,
            },
        )
        .await
    }

    pub async fn reply_report(
        &self,
        report_id: &str,
        author_role: &str,
        author_name: &str,
        body: &str,
        discord_id: u64,
    ) -> Result<ReportCommentDto, PanelError> {
        let id_str = discord_id.to_string();
        self.post_json_resp(
            format!("{}/internal/reports/reply", self.base_url),
            &ReportReplyRequest {
                report_id,
                author_role,
                author_name,
                source: "discord",
                body,
                discord_id: &id_str,
            },
        )
        .await
    }

    pub async fn set_report_status(
        &self,
        report_id: &str,
        status: &str,
        actor: &str,
    ) -> Result<(), PanelError> {
        self.post_json(
            format!("{}/internal/discord/reports/status", self.base_url),
            &ReportStatusRequest {
                report_id,
                status,
                actor,
                source: "discord",
            },
        )
        .await
    }

    pub async fn create_report(
        &self,
        discord_id: u64,
        discord_username: &str,
        kind: &str,
        subject: &str,
        body: &str,
        target_username: Option<&str>,
    ) -> Result<CreateReportResponse, PanelError> {
        let id_str = discord_id.to_string();
        self.post_json_resp(
            format!("{}/internal/discord/reports/create", self.base_url),
            &CreateReportRequest {
                discord_id: &id_str,
                discord_username,
                kind,
                subject,
                body,
                target_username,
            },
        )
        .await
    }

    pub async fn my_reports(&self, discord_id: u64) -> Result<Vec<MyReportDto>, PanelError> {
        self.get_json(format!(
            "{}/internal/discord/reports/mine?discord_id={discord_id}",
            self.base_url
        ))
        .await
    }

    pub async fn pending_news(&self) -> Result<Vec<NewsSyncItemDto>, PanelError> {
        let res: NewsPendingResponse = self
            .get_json(format!("{}/internal/discord/news/pending", self.base_url))
            .await?;
        Ok(res.posts)
    }

    pub async fn ack_news(
        &self,
        post_id: &str,
        channel_id: &str,
        message_id: &str,
    ) -> Result<(), PanelError> {
        self.post_json(
            format!("{}/internal/discord/news/ack", self.base_url),
            &NewsAckRequest {
                post_id,
                channel_id,
                message_id,
            },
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
    pub discord_channel_id: Option<String>,
    pub discord_message_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct NewsPendingResponse {
    posts: Vec<NewsSyncItemDto>,
}

#[derive(Serialize)]
struct NewsAckRequest<'a> {
    post_id: &'a str,
    channel_id: &'a str,
    message_id: &'a str,
}

#[derive(Debug, Deserialize)]
pub struct PendingClanChatMessage {
    pub id: i64,
    pub clan_id: String,
    pub clan_tag: String,
    pub clan_name: String,
    pub discord_thread_id: Option<i64>,
    pub sender_username: String,
    pub source: String,
    pub body: String,
}

#[derive(Debug, Deserialize)]
pub struct ClanDiscordRoster {
    pub clan_id: String,
    pub clan_tag: String,
    pub clan_name: String,
    pub discord_thread_id: Option<i64>,
    pub member_discord_ids: Vec<String>,
}

#[derive(Serialize)]
struct AckClanChatRequest<'a> {
    message_ids: Vec<i64>,
    clan_id: Option<&'a str>,
    discord_thread_id: Option<i64>,
}

#[derive(Serialize)]
struct SendClanChatRequest<'a> {
    discord_thread_id: i64,
    sender_username: &'a str,
    source: &'a str,
    body: &'a str,
}

impl PanelClient {
    pub async fn poll_clan_chat_pending(&self) -> Result<Vec<PendingClanChatMessage>, PanelError> {
        self.get_json(format!(
            "{}/internal/clans/chat/discord-pending",
            self.base_url
        ))
        .await
    }

    pub async fn clan_chat_roster(&self) -> Result<Vec<ClanDiscordRoster>, PanelError> {
        self.get_json(format!(
            "{}/internal/clans/chat/discord-roster",
            self.base_url
        ))
        .await
    }

    pub async fn send_clan_chat(
        &self,
        discord_thread_id: i64,
        sender_username: &str,
        body: &str,
    ) -> Result<(), PanelError> {
        self.post_json(
            format!("{}/internal/clans/chat", self.base_url),
            &SendClanChatRequest {
                discord_thread_id,
                sender_username,
                source: "discord",
                body,
            },
        )
        .await
    }

    pub async fn ack_clan_chat(
        &self,
        message_ids: Vec<i64>,
        clan_id: Option<&str>,
        discord_thread_id: Option<i64>,
    ) -> Result<(), PanelError> {
        self.post_json(
            format!("{}/internal/clans/chat/discord-ack", self.base_url),
            &AckClanChatRequest {
                message_ids,
                clan_id,
                discord_thread_id,
            },
        )
        .await
    }
}
