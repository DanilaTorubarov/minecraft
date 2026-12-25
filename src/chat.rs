//! Live chat between the website, the game and the bots.

use crate::*;

pub(crate) const CHAT_MAX_TEXT_LEN: usize = 256;
pub(crate) const CHAT_MAX_GROUP_NAME_LEN: usize = 48;
pub(crate) const CHAT_MAX_GROUP_MEMBERS: usize = 20;
pub(crate) const CHAT_MAX_LISTED_CONVERSATIONS: i64 = 100;

#[derive(serde::Serialize)]
pub(crate) struct ChatMessageView {
    pub(crate) id: i64,
    pub(crate) sender_name: String,
    pub(crate) sender_uuid: Option<String>,
    pub(crate) text: String,
    pub(crate) source: String,
    pub(crate) created_at: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct ChatMessagesQuery {
    pub(crate) since_id: Option<i64>,
    pub(crate) limit: Option<i64>,
}

#[derive(serde::Deserialize)]
pub(crate) struct SendChatMessageInput {
    pub(crate) text: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalChatSyncRequest {
    #[serde(default)]
    pub(crate) incoming: Vec<InternalIncomingChatMessage>,
    #[serde(default)]
    pub(crate) online_uuids: Vec<String>,
    #[serde(default)]
    pub(crate) incoming_dms: Vec<InternalIncomingDm>,
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalIncomingChatMessage {
    #[serde(default)]
    pub(crate) id: Option<String>,
    pub(crate) sender_name: String,
    pub(crate) uuid: Option<String>,
    pub(crate) text: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalIncomingDm {
    #[serde(default)]
    pub(crate) id: Option<String>,
    pub(crate) sender_name: String,
    pub(crate) sender_uuid: String,
    pub(crate) recipient_name: String,
    pub(crate) text: String,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalChatSyncResponse {
    pub(crate) outgoing: Vec<InternalOutgoingChatMessage>,
    pub(crate) outgoing_dms: Vec<InternalOutgoingDm>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalOutgoingChatMessage {
    pub(crate) id: i64,
    pub(crate) sender_name: String,
    pub(crate) text: String,
    pub(crate) source: String,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalOutgoingDm {
    pub(crate) id: i64,
    pub(crate) sender_name: String,
    pub(crate) recipient_uuids: Vec<String>,
    pub(crate) text: String,
    pub(crate) source: String,
}

pub(crate) async fn get_chat_messages(
    State(pool): State<sqlx::PgPool>,
    Query(query): Query<ChatMessagesQuery>,
) -> Result<Json<Vec<ChatMessageView>>, StatusCode> {
    let limit = query.limit.unwrap_or(50).clamp(1, 100);

    let rows = if let Some(since_id) = query.since_id {
        sqlx::query(
            "SELECT id, sender_name, sender_uuid, text, source, created_at::text AS created_at
             FROM chat_messages
             WHERE conversation_id IS NULL AND id > $1
             ORDER BY id ASC
             LIMIT $2"
        )
        .bind(since_id)
        .bind(limit)
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?
    } else {
        sqlx::query(
            "SELECT id, sender_name, sender_uuid, text, source, created_at::text AS created_at
             FROM (
                 SELECT id, sender_name, sender_uuid, text, source, created_at
                 FROM chat_messages
                 WHERE conversation_id IS NULL
                 ORDER BY id DESC
                 LIMIT $1
             ) sub
             ORDER BY id ASC"
        )
        .bind(limit)
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?
    };

    let mut messages = Vec::with_capacity(rows.len());
    for row in rows {
        messages.push(ChatMessageView {
            id: row.try_get("id").map_err(|e| internal_error(e))?,
            sender_name: row.try_get("sender_name").map_err(|e| internal_error(e))?,
            sender_uuid: row.try_get("sender_uuid").ok(),
            text: row.try_get("text").map_err(|e| internal_error(e))?,
            source: row.try_get("source").map_err(|e| internal_error(e))?,
            created_at: row.try_get("created_at").map_err(|e| internal_error(e))?,
        });
    }

    Ok(Json(messages))
}

/// The name and UUID a web message is signed with: the first linked Minecraft
/// account, or the account's display name while no account is linked.
pub(crate) async fn resolve_chat_sender(
    pool: &sqlx::PgPool,
    user_id: i64,
) -> Result<(String, Option<String>), StatusCode> {
    let linked = sqlx::query("SELECT username, uuid FROM minecraft_accounts WHERE user_id = $1 ORDER BY linked_at ASC LIMIT 1")
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| internal_error(e))?;

    if let Some(row) = linked {
        let name: String = row.try_get("username").map_err(|e| internal_error(e))?;
        let uuid: String = row.try_get("uuid").map_err(|e| internal_error(e))?;
        return Ok((name, Some(uuid)));
    }

    let user_row = sqlx::query("SELECT displayed_nickname, login_displayed FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(pool)
        .await
        .map_err(|e| internal_error(e))?;
    let name: String = user_row.try_get("displayed_nickname")
        .or_else(|_| user_row.try_get("login_displayed"))
        .unwrap_or_else(|_| "User".to_string());
    Ok((name, None))
}

pub(crate) fn valid_chat_text(text: &str) -> Option<&str> {
    let text = text.trim();
    (!text.is_empty()
        && text.chars().count() <= CHAT_MAX_TEXT_LEN
        && !text.chars().any(|ch| ch.is_control() || ch == '§'))
    .then_some(text)
}

pub(crate) async fn user_is_chat_restricted(pool: &sqlx::PgPool, user_id: i64) -> Result<bool, StatusCode> {
    sqlx::query_scalar(
        "SELECT EXISTS(
             SELECT 1 FROM minecraft_accounts a
             JOIN player_mutes m ON (m.uuid = a.uuid OR lower(m.username) = lower(a.username))
             WHERE a.user_id = $1 AND m.active = true AND (m.expires_at IS NULL OR m.expires_at > now())
         ) OR EXISTS(
             SELECT 1 FROM minecraft_accounts a
             JOIN player_bans b ON (b.uuid = a.uuid OR lower(b.username) = lower(a.username))
             WHERE a.user_id = $1 AND b.active = true AND (b.expires_at IS NULL OR b.expires_at > now())
         )",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await
    .map_err(|e| internal_error(e))
}

/// Discord and Telegram relay into the same rooms as the website, so a mute, game
/// ban or website ban must hold there too. Unlinked senders have no account to check.
pub(crate) async fn bridge_sender_may_write(pool: &sqlx::PgPool, user_id: Option<i64>) -> Result<(), StatusCode> {
    if let Some(user_id) = user_id {
        if user_is_chat_restricted(pool, user_id).await?
            || active_web_ban(pool, user_id).await?.is_some()
        {
            return Err(StatusCode::FORBIDDEN);
        }
    }
    Ok(())
}

pub(crate) struct WebChatSpamState {
    pub(crate) last_sent_ms: u64,
    pub(crate) recent_ms: std::collections::VecDeque<u64>,
    pub(crate) muted_until_ms: u64,
    pub(crate) strikes: u32,
}

pub(crate) static WEB_CHAT_ANTISPAM: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<i64, WebChatSpamState>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

/// Mirrors in-game chat anti-spam: 1 msg / 2s + max 5 msgs / 12s -> escalating mute (5m, 10m, 20m...).
pub(crate) fn check_web_chat_antispam(user_id: i64) -> Result<(), StatusCode> {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let mut guard = WEB_CHAT_ANTISPAM.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.entry(user_id).or_insert_with(|| WebChatSpamState {
        last_sent_ms: 0,
        recent_ms: std::collections::VecDeque::new(),
        muted_until_ms: 0,
        strikes: 0,
    });
    if now_ms < state.muted_until_ms {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    while let Some(&front) = state.recent_ms.front() {
        if now_ms.saturating_sub(front) > 12_000 {
            state.recent_ms.pop_front();
        } else {
            break;
        }
    }
    state.recent_ms.push_back(now_ms);
    if state.recent_ms.len() >= 5 {
        state.recent_ms.clear();
        state.strikes = state.strikes.saturating_add(1);
        let mult = 1u64 << (state.strikes.saturating_sub(1).min(8));
        let mute_ms = (5 * 60_000 * mult).min(24 * 60 * 60_000);
        state.muted_until_ms = now_ms.saturating_add(mute_ms);
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    if state.last_sent_ms > 0 && now_ms.saturating_sub(state.last_sent_ms) < 2_000 {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    state.last_sent_ms = now_ms;
    Ok(())
}

pub(crate) async fn send_chat_message(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<SendChatMessageInput>,
) -> Result<(StatusCode, Json<ChatMessageView>), StatusCode> {
    let text = valid_chat_text(&input.text).ok_or(StatusCode::BAD_REQUEST)?;
    if user_is_chat_restricted(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    check_web_chat_antispam(user_id)?;
    live::note("chat", Audience::Everyone);
    let (sender_name, sender_uuid) = resolve_chat_sender(&pool, user_id).await?;

    let row = sqlx::query(
        "INSERT INTO chat_messages (sender_name, sender_uuid, user_id, text, source, broadcasted_in_game)
         VALUES ($1, $2, $3, $4, 'web', FALSE)
         RETURNING id, sender_name, sender_uuid, text, source, created_at::text AS created_at"
    )
    .bind(&sender_name)
    .bind(&sender_uuid)
    .bind(user_id)
    .bind(text)
    .fetch_one(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let msg = ChatMessageView {
        id: row.try_get("id").map_err(|e| internal_error(e))?,
        sender_name: row.try_get("sender_name").map_err(|e| internal_error(e))?,
        sender_uuid: row.try_get("sender_uuid").ok(),
        text: row.try_get("text").map_err(|e| internal_error(e))?,
        source: row.try_get("source").map_err(|e| internal_error(e))?,
        created_at: row.try_get("created_at").map_err(|e| internal_error(e))?,
    };

    Ok((StatusCode::CREATED, Json(msg)))
}

pub(crate) fn game_message_id(id: Option<&str>) -> Option<&str> {
    id.map(str::trim).filter(|id| is_uuid(id))
}

pub(crate) async fn sync_chat_messages(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<InternalChatSyncRequest>,
) -> Result<Json<InternalChatSyncResponse>, StatusCode> {
    require_service_token(&headers)?;

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;

    if !input.incoming.is_empty() {
        live::note("chat", Audience::Everyone);
    }

    // Store in-game messages
    for msg in input.incoming {
        let text = msg.text.trim();
        let name = msg.sender_name.trim();
        // Characters, not bytes: a Russian letter takes two bytes.
        if text.is_empty() || text.chars().count() > CHAT_MAX_TEXT_LEN || name.is_empty() || name.chars().count() > 32 {
            continue;
        }
        let uuid = msg.uuid.as_deref().map(str::trim).filter(|u| is_uuid(u));

        sqlx::query(
            "INSERT INTO chat_messages (sender_name, sender_uuid, text, source, broadcasted_in_game, game_message_id)
             VALUES ($1, $2, $3, 'game', TRUE, $4)
             ON CONFLICT DO NOTHING"
        )
        .bind(name)
        .bind(uuid)
        .bind(text)
        .bind(game_message_id(msg.id.as_deref()))
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    }

    // Store in-game direct messages (/tell, /r) into the matching web DM thread
    for dm in input.incoming_dms {
        let Some(text) = valid_chat_text(&dm.text) else {
            continue;
        };
        let sender_name = dm.sender_name.trim();
        let sender_uuid = dm.sender_uuid.trim().to_lowercase();
        let recipient_name = dm.recipient_name.trim().to_lowercase();
        if sender_name.is_empty()
            || sender_name.chars().count() > 32
            || !is_uuid(&sender_uuid)
            || recipient_name.is_empty()
            || recipient_name.chars().count() > 64
        {
            continue;
        }

        let sender_uid: Option<i64> = sqlx::query_scalar(
            "SELECT user_id FROM minecraft_accounts WHERE uuid = $1",
        )
        .bind(&sender_uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

        // A Minecraft name or login is unique; a displayed nickname is not. Two people
        // with the same nickname get nothing rather than each other's messages.
        let candidates: Vec<(i64, i32)> = sqlx::query_as(
            "SELECT u.id, min(CASE WHEN lower(m.username) = $1 THEN 0
                                   WHEN u.login = $1 THEN 1 ELSE 2 END) AS tier
             FROM users u
             LEFT JOIN minecraft_accounts m ON m.user_id = u.id
             WHERE lower(m.username) = $1 OR u.login = $1 OR lower(u.displayed_nickname) = $1
             GROUP BY u.id
             ORDER BY tier
             LIMIT 2",
        )
        .bind(&recipient_name)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
        let recipient_uid = match candidates.as_slice() {
            [(id, _)] => Some(*id),
            [(id, first), (_, second)] if first < second => Some(*id),
            _ => None,
        };

        if let (Some(s_uid), Some(r_uid)) = (sender_uid, recipient_uid) {
            if s_uid == r_uid {
                continue;
            }
            live::note("conversations", Audience::User(s_uid));
            live::note("conversations", Audience::User(r_uid));
            let dm_key = format!("{}:{}", s_uid.min(r_uid), s_uid.max(r_uid));
            let conv_id: String = if let Some(inserted_id) = sqlx::query_scalar::<_, String>(
                "INSERT INTO chat_conversations (kind, dm_key, created_by)
                 VALUES ('dm', $1, $2)
                 ON CONFLICT (dm_key) DO NOTHING
                 RETURNING id::text",
            )
            .bind(&dm_key)
            .bind(s_uid)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?
            {
                inserted_id
            } else {
                sqlx::query_scalar("SELECT id::text FROM chat_conversations WHERE dm_key = $1")
                    .bind(&dm_key)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(|e| internal_error(e))?
            };

            sqlx::query(
                "INSERT INTO chat_participants (conversation_id, user_id)
                 VALUES ($1::uuid, $2), ($1::uuid, $3)
                 ON CONFLICT DO NOTHING",
            )
            .bind(&conv_id)
            .bind(s_uid)
            .bind(r_uid)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

            sqlx::query(
                "INSERT INTO chat_messages
                     (sender_name, sender_uuid, user_id, text, source, broadcasted_in_game, conversation_id, game_message_id)
                 VALUES ($1, $2, $3, $4, 'game', TRUE, $5::uuid, $6)
                 ON CONFLICT DO NOTHING",
            )
            .bind(sender_name)
            .bind(&sender_uuid)
            .bind(s_uid)
            .bind(text)
            .bind(&conv_id)
            .bind(game_message_id(dm.id.as_deref()))
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

            sqlx::query("UPDATE chat_conversations SET updated_at = now() WHERE id = $1::uuid")
                .bind(&conv_id)
                .execute(&mut *tx)
                .await
                .map_err(|e| internal_error(e))?;
        }
    }

    // Fetch up to 50 pending web/Discord/Telegram messages to broadcast in-game
    let rows = sqlx::query(
        "SELECT id, sender_name, text, source
         FROM chat_messages
         WHERE conversation_id IS NULL
           AND source IN ('web', 'discord', 'telegram')
           AND broadcasted_in_game = FALSE
         ORDER BY id ASC
         LIMIT 50
         FOR UPDATE"
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let mut outgoing = Vec::with_capacity(rows.len());
    let mut ids_to_mark = Vec::with_capacity(rows.len());

    for row in rows {
        let id: i64 = row.try_get("id").map_err(|e| internal_error(e))?;
        let sender_name: String = row.try_get("sender_name").map_err(|e| internal_error(e))?;
        let text: String = row.try_get("text").map_err(|e| internal_error(e))?;
        let source: String = row.try_get("source").map_err(|e| internal_error(e))?;

        ids_to_mark.push(id);
        outgoing.push(InternalOutgoingChatMessage {
            id,
            sender_name,
            text,
            source,
        });
    }

    if !ids_to_mark.is_empty() {
        sqlx::query("UPDATE chat_messages SET broadcasted_in_game = TRUE WHERE id = ANY($1)")
            .bind(&ids_to_mark)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;
    }

    // Deliver pending website DMs to recipients currently online in Minecraft
    let online: Vec<String> = input
        .online_uuids
        .into_iter()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| is_uuid(s))
        .collect();

    let mut outgoing_dms = Vec::new();
    if !online.is_empty() {
        let dm_rows = sqlx::query(
            "SELECT m.id, m.sender_name, m.text, m.source, p.user_id AS recipient_user_id
             FROM chat_messages m
             JOIN chat_conversations c ON c.id = m.conversation_id
             JOIN chat_participants p ON p.conversation_id = c.id AND p.user_id <> m.user_id
             WHERE c.kind = 'dm'
               AND m.source IN ('web', 'discord', 'telegram')
               AND m.broadcasted_in_game = FALSE
               AND EXISTS (
                   SELECT 1 FROM minecraft_accounts ma
                   WHERE ma.user_id = p.user_id AND ma.uuid = ANY($1::text[])
               )
             ORDER BY m.id ASC
             LIMIT 50
             FOR UPDATE OF m",
        )
        .bind(&online)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

        if !dm_rows.is_empty() {
            let mut dm_ids: Vec<i64> = Vec::with_capacity(dm_rows.len());
            let mut recip_user_ids: Vec<i64> = Vec::with_capacity(dm_rows.len());
            for row in &dm_rows {
                dm_ids.push(row.try_get("id").map_err(|e| internal_error(e))?);
                recip_user_ids.push(row.try_get("recipient_user_id").map_err(|e| internal_error(e))?);
            }

            let acct_rows = sqlx::query(
                "SELECT user_id, uuid FROM minecraft_accounts WHERE user_id = ANY($1::bigint[]) AND uuid = ANY($2::text[])",
            )
            .bind(&recip_user_ids)
            .bind(&online)
            .fetch_all(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

            let mut uuids_by_user: std::collections::HashMap<i64, Vec<String>> = std::collections::HashMap::new();
            for row in acct_rows {
                let uid: i64 = row.try_get("user_id").map_err(|e| internal_error(e))?;
                let uuid: String = row.try_get("uuid").map_err(|e| internal_error(e))?;
                uuids_by_user.entry(uid).or_default().push(uuid);
            }

            for row in dm_rows {
                let id: i64 = row.try_get("id").map_err(|e| internal_error(e))?;
                let sender_name: String = row.try_get("sender_name").map_err(|e| internal_error(e))?;
                let text: String = row.try_get("text").map_err(|e| internal_error(e))?;
                let source: String = row.try_get("source").map_err(|e| internal_error(e))?;
                let uid: i64 = row.try_get("recipient_user_id").map_err(|e| internal_error(e))?;
                if let Some(recips) = uuids_by_user.get(&uid) {
                    if !recips.is_empty() {
                        outgoing_dms.push(InternalOutgoingDm {
                            id,
                            sender_name,
                            recipient_uuids: recips.clone(),
                            text,
                            source,
                        });
                    }
                }
            }

            sqlx::query("UPDATE chat_messages SET broadcasted_in_game = TRUE WHERE id = ANY($1)")
                .bind(&dm_ids)
                .execute(&mut *tx)
                .await
                .map_err(|e| internal_error(e))?;
        }
    }

    tx.commit().await.map_err(|e| internal_error(e))?;

    Ok(Json(InternalChatSyncResponse { outgoing, outgoing_dms }))
}
