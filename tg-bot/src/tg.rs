use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;

pub fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[derive(Clone)]
pub struct TgClient {
    http: Client,
    api_base: String,
}

#[derive(Debug, Deserialize)]
struct ApiResponse<T> {
    ok: bool,
    result: Option<T>,
    description: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TgUser {
    pub id: i64,
    pub is_bot: bool,
    pub first_name: String,
    pub username: Option<String>,
}

impl TgUser {
    pub fn display_name(&self) -> String {
        if let Some(u) = self.username.as_deref().filter(|s| !s.is_empty()) {
            format!("@{u}")
        } else {
            self.first_name.clone()
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct TgChat {
    pub id: i64,
    #[serde(rename = "type")]
    pub kind: String,
    pub title: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TgMessage {
    pub message_id: i64,
    pub from: Option<TgUser>,
    pub chat: TgChat,
    pub text: Option<String>,
    pub reply_to_message: Option<Box<TgMessage>>,
}

#[derive(Debug, Deserialize)]
pub struct TgCallbackQuery {
    pub id: String,
    pub from: TgUser,
    pub message: Option<TgMessage>,
    pub data: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TgUpdate {
    pub update_id: i64,
    pub message: Option<TgMessage>,
    pub callback_query: Option<TgCallbackQuery>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InlineButton {
    pub text: String,
    pub callback_data: String,
}

#[derive(Debug, Serialize)]
pub struct BotCommandSpec {
    pub command: &'static str,
    pub description: &'static str,
}

impl TgClient {
    pub fn new(token: &str) -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(45))
            .build()
            .expect("failed to build telegram http client");
        Self {
            http,
            api_base: format!("https://api.telegram.org/bot{token}"),
        }
    }

    async fn call<T: serde::de::DeserializeOwned>(
        &self,
        method: &str,
        body: &Value,
    ) -> Result<T, String> {
        let url = format!("{}/{method}", self.api_base);
        let resp = self
            .http
            .post(&url)
            .json(body)
            .send()
            .await
            .map_err(|e| format!("TG {method} network error: {e}"))?;
        let parsed: ApiResponse<T> = resp
            .json()
            .await
            .map_err(|e| format!("TG {method} decode error: {e}"))?;
        if parsed.ok {
            parsed
                .result
                .ok_or_else(|| format!("TG {method} missing result"))
        } else {
            Err(format!(
                "TG {method} error: {}",
                parsed.description.unwrap_or_else(|| "unknown".to_string())
            ))
        }
    }

    pub async fn get_me(&self) -> Result<TgUser, String> {
        self.call("getMe", &json!({})).await
    }

    pub async fn get_updates(&self, offset: i64) -> Result<Vec<TgUpdate>, String> {
        self.call(
            "getUpdates",
            &json!({
                "offset": offset,
                "timeout": 25,
                "allowed_updates": ["message", "callback_query"]
            }),
        )
        .await
    }

    pub async fn set_my_commands(&self, commands: &[BotCommandSpec]) -> Result<(), String> {
        let _: Value = self
            .call("setMyCommands", &json!({ "commands": commands }))
            .await?;
        Ok(())
    }

    pub async fn send_message(
        &self,
        chat_id: i64,
        html_text: &str,
        buttons: Option<Vec<Vec<InlineButton>>>,
    ) -> Result<TgMessage, String> {
        let mut body = json!({
            "chat_id": chat_id,
            "text": html_text,
            "parse_mode": "HTML",
            "disable_web_page_preview": true
        });
        if let Some(rows) = buttons {
            body["reply_markup"] = json!({ "inline_keyboard": rows });
        }
        self.call("sendMessage", &body).await
    }

    pub async fn send_message_with_reply_keyboard(
        &self,
        chat_id: i64,
        html_text: &str,
        keyboard: &[&[&str]],
    ) -> Result<TgMessage, String> {
        let rows: Vec<Vec<Value>> = keyboard
            .iter()
            .map(|row| row.iter().map(|label| json!({ "text": label })).collect())
            .collect();
        let body = json!({
            "chat_id": chat_id,
            "text": html_text,
            "parse_mode": "HTML",
            "disable_web_page_preview": true,
            "reply_markup": {
                "keyboard": rows,
                "resize_keyboard": true,
                "is_persistent": true
            }
        });
        self.call("sendMessage", &body).await
    }

    pub async fn edit_message_text(
        &self,
        chat_id: i64,
        message_id: i64,
        html_text: &str,
        buttons: Option<Vec<Vec<InlineButton>>>,
    ) -> Result<(), String> {
        let mut body = json!({
            "chat_id": chat_id,
            "message_id": message_id,
            "text": html_text,
            "parse_mode": "HTML",
            "disable_web_page_preview": true
        });
        if let Some(rows) = buttons {
            body["reply_markup"] = json!({ "inline_keyboard": rows });
        } else {
            body["reply_markup"] = json!({ "inline_keyboard": [] });
        }
        let _: Value = self.call("editMessageText", &body).await?;
        Ok(())
    }

    pub async fn answer_callback(&self, id: &str, text: Option<&str>) -> Result<(), String> {
        let mut body = json!({ "callback_query_id": id });
        if let Some(t) = text {
            body["text"] = json!(t);
        }
        let _: Value = self.call("answerCallbackQuery", &body).await?;
        Ok(())
    }

    fn channel_chat_id_value(raw: &str) -> Value {
        if let Ok(num) = raw.trim().parse::<i64>() {
            json!(num)
        } else {
            json!(raw.trim())
        }
    }

    pub async fn send_channel_message(
        &self,
        chat_id: &str,
        html_text: &str,
    ) -> Result<TgMessage, String> {
        let body = json!({
            "chat_id": Self::channel_chat_id_value(chat_id),
            "text": html_text,
            "parse_mode": "HTML",
            "disable_web_page_preview": false
        });
        self.call("sendMessage", &body).await
    }

    pub async fn edit_channel_message(
        &self,
        chat_id: &str,
        message_id: i64,
        html_text: &str,
    ) -> Result<(), String> {
        let body = json!({
            "chat_id": Self::channel_chat_id_value(chat_id),
            "message_id": message_id,
            "text": html_text,
            "parse_mode": "HTML",
            "disable_web_page_preview": false
        });
        let _: Value = self.call("editMessageText", &body).await?;
        Ok(())
    }

    pub async fn send_channel_photo(
        &self,
        chat_id: &str,
        photo_url: &str,
        html_caption: &str,
    ) -> Result<TgMessage, String> {
        let body = json!({
            "chat_id": Self::channel_chat_id_value(chat_id),
            "photo": photo_url,
            "caption": html_caption,
            "parse_mode": "HTML"
        });
        self.call("sendPhoto", &body).await
    }

    pub async fn edit_channel_caption(
        &self,
        chat_id: &str,
        message_id: i64,
        html_caption: &str,
    ) -> Result<(), String> {
        let body = json!({
            "chat_id": Self::channel_chat_id_value(chat_id),
            "message_id": message_id,
            "caption": html_caption,
            "parse_mode": "HTML"
        });
        let _: Value = self.call("editMessageCaption", &body).await?;
        Ok(())
    }

    pub async fn restrict_member(
        &self,
        chat_id: i64,
        user_id: i64,
        until_unix: i64,
    ) -> Result<(), String> {
        let _: Value = self
            .call(
                "restrictChatMember",
                &json!({
                    "chat_id": chat_id,
                    "user_id": user_id,
                    "until_date": until_unix,
                    "permissions": {
                        "can_send_messages": false,
                        "can_send_audios": false,
                        "can_send_documents": false,
                        "can_send_photos": false,
                        "can_send_videos": false,
                        "can_send_other_messages": false
                    }
                }),
            )
            .await?;
        Ok(())
    }

    pub async fn ban_member(&self, chat_id: i64, user_id: i64) -> Result<(), String> {
        let _: Value = self
            .call(
                "banChatMember",
                &json!({ "chat_id": chat_id, "user_id": user_id }),
            )
            .await?;
        Ok(())
    }

    pub async fn kick_member(&self, chat_id: i64, user_id: i64) -> Result<(), String> {
        self.ban_member(chat_id, user_id).await?;
        let _: Value = self
            .call(
                "unbanChatMember",
                &json!({ "chat_id": chat_id, "user_id": user_id, "only_if_banned": true }),
            )
            .await?;
        Ok(())
    }

    pub async fn is_chat_admin(&self, chat_id: i64, user_id: i64) -> bool {
        let res: Result<Value, String> = self
            .call(
                "getChatMember",
                &json!({ "chat_id": chat_id, "user_id": user_id }),
            )
            .await;
        match res {
            Ok(v) => matches!(
                v.get("status").and_then(Value::as_str),
                Some("creator" | "administrator")
            ),
            Err(_) => false,
        }
    }
}
