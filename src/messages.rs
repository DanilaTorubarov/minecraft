//! Direct messages and groups.

use crate::*;

#[derive(serde::Deserialize)]
pub(crate) struct CreateChatConversationInput {
    pub(crate) kind: String,
    #[serde(default)]
    pub(crate) name: Option<String>,
    #[serde(default)]
    pub(crate) user_ids: Vec<i64>,
}

#[derive(serde::Deserialize)]
pub(crate) struct ConversationMessagesQuery {
    pub(crate) since_id: Option<i64>,
    pub(crate) limit: Option<i64>,
}

#[derive(serde::Deserialize)]
pub(crate) struct AddConversationMembersInput {
    pub(crate) user_ids: Vec<i64>,
}

#[derive(serde::Deserialize)]
pub(crate) struct MarkConversationReadInput {
    pub(crate) message_id: i64,
}

#[derive(serde::Deserialize)]
pub(crate) struct ChatUserSearchQuery {
    pub(crate) query: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct ChatParticipantView {
    pub(crate) user_id: i64,
    pub(crate) name: String,
    pub(crate) uuid: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct ChatLastMessageView {
    pub(crate) sender_name: String,
    pub(crate) text: String,
    pub(crate) created_at: String,
}

#[derive(serde::Serialize)]
pub(crate) struct ChatConversationView {
    pub(crate) id: String,
    pub(crate) kind: String,
    pub(crate) title: String,
    pub(crate) participants: Vec<ChatParticipantView>,
    pub(crate) last_message: Option<ChatLastMessageView>,
    pub(crate) unread_count: i64,
    pub(crate) updated_at: String,
}

#[derive(serde::Serialize)]
pub(crate) struct ChatUserSearchView {
    pub(crate) user_id: i64,
    pub(crate) name: String,
    pub(crate) uuid: Option<String>,
}

pub(crate) fn escape_like(value: &str) -> String {
    value.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

/// `Some(kind)` when the caller is a participant, `None` for unknown and
/// foreign conversations alike — callers answer both with `404`.
pub(crate) async fn chat_membership(
    pool: &sqlx::PgPool,
    conversation_id: &str,
    user_id: i64,
) -> Result<Option<String>, StatusCode> {
    let row = sqlx::query(
        "SELECT c.kind
         FROM chat_conversations c
         JOIN chat_participants p ON p.conversation_id = c.id AND p.user_id = $2
         WHERE c.id = $1::uuid"
    )
    .bind(conversation_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(row.map(|r| r.get("kind")))
}

/// Load conversation cards, including participants, last message and the
/// caller's unread count. `ids` of `None` means every conversation of the user.
pub(crate) async fn chat_conversation_views(
    pool: &sqlx::PgPool,
    ids: Option<&[String]>,
    viewer_id: i64,
) -> Result<Vec<ChatConversationView>, StatusCode> {
    let rows = match ids {
        Some(ids) if ids.is_empty() => Vec::new(),
        Some(ids) => sqlx::query(
            "SELECT c.id::text AS id, c.kind, c.name, c.updated_at::text AS updated_at,
                    (SELECT count(*)
                     FROM chat_messages m
                     WHERE m.conversation_id = c.id
                       AND m.id > p.last_read_message_id
                       AND m.user_id IS DISTINCT FROM $2) AS unread_count
             FROM chat_conversations c
             JOIN chat_participants p ON p.conversation_id = c.id AND p.user_id = $2
             WHERE c.id::text = ANY($1)
             ORDER BY c.updated_at DESC"
        )
        .bind(ids.to_vec())
        .bind(viewer_id)
        .fetch_all(pool)
        .await
        .map_err(|e| internal_error(e))?,
        None => sqlx::query(
            "SELECT c.id::text AS id, c.kind, c.name, c.updated_at::text AS updated_at,
                    (SELECT count(*)
                     FROM chat_messages m
                     WHERE m.conversation_id = c.id
                       AND m.id > p.last_read_message_id
                       AND m.user_id IS DISTINCT FROM $1) AS unread_count
             FROM chat_conversations c
             JOIN chat_participants p ON p.conversation_id = c.id AND p.user_id = $1
             ORDER BY c.updated_at DESC
             LIMIT $2"
        )
        .bind(viewer_id)
        .bind(CHAT_MAX_LISTED_CONVERSATIONS)
        .fetch_all(pool)
        .await
        .map_err(|e| internal_error(e))?,
    };

    if rows.is_empty() {
        return Ok(Vec::new());
    }

    let conversation_ids: Vec<String> = rows.iter().map(|r| r.get("id")).collect();

    let participant_rows = sqlx::query(
        "SELECT p.conversation_id::text AS conversation_id, u.id AS user_id,
                u.displayed_nickname AS name, ma.uuid
         FROM chat_participants p
         JOIN users u ON u.id = p.user_id
         LEFT JOIN LATERAL (
             SELECT uuid FROM minecraft_accounts
             WHERE user_id = u.id ORDER BY linked_at ASC LIMIT 1
         ) ma ON TRUE
         WHERE p.conversation_id::text = ANY($1)
         ORDER BY p.joined_at ASC"
    )
    .bind(&conversation_ids)
    .fetch_all(pool)
    .await
    .map_err(|e| internal_error(e))?;

    let last_rows = sqlx::query(
        "SELECT DISTINCT ON (conversation_id)
                conversation_id::text AS conversation_id,
                sender_name, text, created_at::text AS created_at
         FROM chat_messages
         WHERE conversation_id::text = ANY($1)
         ORDER BY conversation_id, id DESC"
    )
    .bind(&conversation_ids)
    .fetch_all(pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut participants: HashMap<String, Vec<ChatParticipantView>> = HashMap::new();
    for row in participant_rows {
        participants
            .entry(row.get("conversation_id"))
            .or_default()
            .push(ChatParticipantView {
                user_id: row.get("user_id"),
                name: row.get("name"),
                uuid: row.get("uuid"),
            });
    }

    let mut last_messages: HashMap<String, ChatLastMessageView> = HashMap::new();
    for row in last_rows {
        last_messages.insert(row.get("conversation_id"), ChatLastMessageView {
            sender_name: row.get("sender_name"),
            text: row.get("text"),
            created_at: row.get("created_at"),
        });
    }

    let mut views = Vec::with_capacity(rows.len());
    for row in rows {
        let id: String = row.get("id");
        let kind: String = row.get("kind");
        let name: Option<String> = row.get("name");
        let members = participants.remove(&id).unwrap_or_default();
        let title = if kind == "dm" {
            members
                .iter()
                .find(|p| p.user_id != viewer_id)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| {
                    if members.len() == 1 && members[0].user_id == viewer_id {
                        members[0].name.clone()
                    } else {
                        "Deleted account".to_string()
                    }
                })
        } else {
            name.unwrap_or_else(|| "Group".to_string())
        };
        views.push(ChatConversationView {
            id: id.clone(),
            kind,
            title,
            participants: members,
            last_message: last_messages.remove(&id),
            unread_count: row.get("unread_count"),
            updated_at: row.get("updated_at"),
        });
    }

    Ok(views)
}

pub(crate) async fn list_chat_conversations(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<Vec<ChatConversationView>>, StatusCode> {
    Ok(Json(chat_conversation_views(&pool, None, user_id).await?))
}

pub(crate) async fn create_chat_conversation(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<CreateChatConversationInput>,
) -> Result<(StatusCode, Json<ChatConversationView>), StatusCode> {
    let kind = input.kind.trim().to_ascii_lowercase();
    let mut member_ids = input.user_ids;
    member_ids.sort_unstable();
    member_ids.dedup();
    for member in member_ids.iter().chain([&user_id]) {
        live::note("conversations", Audience::User(*member));
    }
    if kind != "dm" && member_ids.iter().any(|id| *id == user_id) {
        return Err(StatusCode::BAD_REQUEST);
    }
    if !member_ids.is_empty() {
        let found: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE id = ANY($1)")
            .bind(&member_ids)
            .fetch_one(&pool)
            .await
            .map_err(|e| internal_error(e))?;
        if found != member_ids.len() as i64 {
            return Err(StatusCode::BAD_REQUEST);
        }
    }

    match kind.as_str() {
        "dm" => {
            if member_ids.len() != 1 {
                return Err(StatusCode::BAD_REQUEST);
            }
            let other = member_ids[0];
            let dm_key = format!("{}:{}", user_id.min(other), user_id.max(other));
            let inserted = sqlx::query(
                "INSERT INTO chat_conversations (kind, dm_key, created_by)
                 VALUES ('dm', $1, $2)
                 ON CONFLICT (dm_key) DO NOTHING
                 RETURNING id::text AS id"
            )
            .bind(&dm_key)
            .bind(user_id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?;
            let (id, created) = match inserted {
                Some(row) => (row.get::<String, _>("id"), true),
                None => {
                    let row = sqlx::query("SELECT id::text AS id FROM chat_conversations WHERE dm_key = $1")
                        .bind(&dm_key)
                        .fetch_one(&pool)
                        .await
                        .map_err(|e| internal_error(e))?;
                    (row.get::<String, _>("id"), false)
                }
            };
            if other == user_id {
                sqlx::query(
                    "INSERT INTO chat_participants (conversation_id, user_id)
                     VALUES ($1::uuid, $2)
                     ON CONFLICT DO NOTHING"
                )
                .bind(&id)
                .bind(user_id)
                .execute(&pool)
                .await
                .map_err(|e| internal_error(e))?;
            } else {
                // Re-adding both sides also repairs a DM whose other participant
                // had left or deleted their account.
                sqlx::query(
                    "INSERT INTO chat_participants (conversation_id, user_id)
                     VALUES ($1::uuid, $2), ($1::uuid, $3)
                     ON CONFLICT DO NOTHING"
                )
                .bind(&id)
                .bind(user_id)
                .bind(other)
                .execute(&pool)
                .await
                .map_err(|e| internal_error(e))?;
            }

            let view = chat_conversation_views(&pool, Some(&[id]), user_id)
                .await?
                .into_iter()
                .next()
                .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
            let status = if created { StatusCode::CREATED } else { StatusCode::OK };
            Ok((status, Json(view)))
        }
        "group" => {
            let name = input.name.as_deref().map(str::trim).unwrap_or("");
            if name.is_empty()
                || name.chars().count() > CHAT_MAX_GROUP_NAME_LEN
                || name.chars().any(char::is_control)
            {
                return Err(StatusCode::BAD_REQUEST);
            }
            if member_ids.len() + 1 > CHAT_MAX_GROUP_MEMBERS {
                return Err(StatusCode::BAD_REQUEST);
            }

            let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
            let row = sqlx::query(
                "INSERT INTO chat_conversations (kind, name, created_by)
                 VALUES ('group', $1, $2)
                 RETURNING id::text AS id"
            )
            .bind(name)
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;
            let id: String = row.get("id");

            for member in std::iter::once(user_id).chain(member_ids.iter().copied()) {
                sqlx::query(
                    "INSERT INTO chat_participants (conversation_id, user_id)
                     VALUES ($1::uuid, $2)
                     ON CONFLICT DO NOTHING"
                )
                .bind(&id)
                .bind(member)
                .execute(&mut *tx)
                .await
                .map_err(|e| internal_error(e))?;
            }
            tx.commit().await.map_err(|e| internal_error(e))?;

            let view = chat_conversation_views(&pool, Some(&[id]), user_id)
                .await?
                .into_iter()
                .next()
                .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
            Ok((StatusCode::CREATED, Json(view)))
        }
        _ => Err(StatusCode::BAD_REQUEST),
    }
}

pub(crate) async fn get_conversation_messages(
    State(pool): State<sqlx::PgPool>,
    Path(id): Path<String>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<ConversationMessagesQuery>,
) -> Result<Json<Vec<ChatMessageView>>, StatusCode> {
    if !is_uuid(&id) || chat_membership(&pool, &id, user_id).await?.is_none() {
        return Err(StatusCode::NOT_FOUND);
    }
    let limit = query.limit.unwrap_or(50).clamp(1, 100);

    let rows = if let Some(since_id) = query.since_id {
        sqlx::query(
            "SELECT id, sender_name, sender_uuid, text, source, created_at::text AS created_at
             FROM chat_messages
             WHERE conversation_id = $1::uuid AND id > $2
             ORDER BY id ASC
             LIMIT $3"
        )
        .bind(&id)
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
                 WHERE conversation_id = $1::uuid
                 ORDER BY id DESC
                 LIMIT $2
             ) sub
             ORDER BY id ASC"
        )
        .bind(&id)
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

/// Tells everyone in a conversation, and nobody else, that it changed.
pub(crate) async fn note_conversation(pool: &sqlx::PgPool, id: &str) -> Result<(), StatusCode> {
    let members: Vec<i64> = sqlx::query_scalar("SELECT user_id FROM chat_participants WHERE conversation_id = $1::uuid")
        .bind(id)
        .fetch_all(pool)
        .await
        .map_err(|e| internal_error(e))?;
    for member in members {
        live::note("conversations", Audience::User(member));
    }
    Ok(())
}

pub(crate) async fn send_conversation_message(
    State(pool): State<sqlx::PgPool>,
    Path(id): Path<String>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<SendChatMessageInput>,
) -> Result<(StatusCode, Json<ChatMessageView>), StatusCode> {
    let text = valid_chat_text(&input.text).ok_or(StatusCode::BAD_REQUEST)?;
    if user_is_chat_restricted(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    check_web_chat_antispam(user_id)?;
    if !is_uuid(&id) {
        return Err(StatusCode::NOT_FOUND);
    }
    let Some(kind) = chat_membership(&pool, &id, user_id).await? else {
        return Err(StatusCode::NOT_FOUND);
    };
    let broadcasted_in_game = kind != "dm";
    let (sender_name, sender_uuid) = resolve_chat_sender(&pool, user_id).await?;

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let row = sqlx::query(
        "INSERT INTO chat_messages
             (sender_name, sender_uuid, user_id, text, source, broadcasted_in_game, conversation_id)
         VALUES ($1, $2, $3, $4, 'web', $6, $5::uuid)
         RETURNING id, sender_name, sender_uuid, text, source, created_at::text AS created_at"
    )
    .bind(&sender_name)
    .bind(&sender_uuid)
    .bind(user_id)
    .bind(text)
    .bind(&id)
    .bind(broadcasted_in_game)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    sqlx::query("UPDATE chat_conversations SET updated_at = now() WHERE id = $1::uuid")
        .bind(&id)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    tx.commit().await.map_err(|e| internal_error(e))?;
    note_conversation(&pool, &id).await?;

    Ok((StatusCode::CREATED, Json(ChatMessageView {
        id: row.try_get("id").map_err(|e| internal_error(e))?,
        sender_name: row.try_get("sender_name").map_err(|e| internal_error(e))?,
        sender_uuid: row.try_get("sender_uuid").ok(),
        text: row.try_get("text").map_err(|e| internal_error(e))?,
        source: row.try_get("source").map_err(|e| internal_error(e))?,
        created_at: row.try_get("created_at").map_err(|e| internal_error(e))?,
    })))
}

pub(crate) async fn mark_conversation_read(
    State(pool): State<sqlx::PgPool>,
    Path(id): Path<String>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<MarkConversationReadInput>,
) -> Result<StatusCode, StatusCode> {
    if !is_uuid(&id) || chat_membership(&pool, &id, user_id).await?.is_none() {
        return Err(StatusCode::NOT_FOUND);
    }
    let result = sqlx::query(
        "UPDATE chat_participants p
         SET last_read_message_id = GREATEST(
             p.last_read_message_id,
             LEAST($3, COALESCE((SELECT max(id) FROM chat_messages WHERE conversation_id = $1::uuid), 0))
         )
         WHERE p.conversation_id = $1::uuid AND p.user_id = $2"
    )
    .bind(&id)
    .bind(user_id)
    .bind(input.message_id)
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    if result.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    live::note("conversations", Audience::User(user_id));
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn add_conversation_members(
    State(pool): State<sqlx::PgPool>,
    Path(id): Path<String>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<AddConversationMembersInput>,
) -> Result<Json<ChatConversationView>, StatusCode> {
    if !is_uuid(&id) {
        return Err(StatusCode::NOT_FOUND);
    }
    match chat_membership(&pool, &id, user_id).await? {
        Some(kind) if kind == "group" => {}
        Some(_) => return Err(StatusCode::BAD_REQUEST),
        None => return Err(StatusCode::NOT_FOUND),
    }

    let mut member_ids = input.user_ids;
    member_ids.sort_unstable();
    member_ids.dedup();
    member_ids.retain(|id| *id != user_id);
    if member_ids.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    sqlx::query("SELECT id FROM chat_conversations WHERE id = $1::uuid FOR UPDATE")
        .bind(&id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?
        .ok_or(StatusCode::NOT_FOUND)?;

    let existing: Vec<i64> = sqlx::query_scalar(
        "SELECT user_id FROM chat_participants WHERE conversation_id = $1::uuid"
    )
    .bind(&id)
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    let new_ids: Vec<i64> = member_ids
        .into_iter()
        .filter(|id| !existing.contains(id))
        .collect();
    if new_ids.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    if existing.len() + new_ids.len() > CHAT_MAX_GROUP_MEMBERS {
        return Err(StatusCode::CONFLICT);
    }

    let found: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE id = ANY($1)")
        .bind(&new_ids)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    if found != new_ids.len() as i64 {
        return Err(StatusCode::BAD_REQUEST);
    }

    for member in new_ids {
        sqlx::query(
            "INSERT INTO chat_participants (conversation_id, user_id)
             VALUES ($1::uuid, $2)
             ON CONFLICT DO NOTHING"
        )
        .bind(&id)
        .bind(member)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    }
    tx.commit().await.map_err(|e| internal_error(e))?;
    note_conversation(&pool, &id).await?;

    let view = chat_conversation_views(&pool, Some(&[id]), user_id)
        .await?
        .into_iter()
        .next()
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(view))
}

pub(crate) async fn leave_chat_conversation(
    State(pool): State<sqlx::PgPool>,
    Path(id): Path<String>,
    SessionUser { user_id }: SessionUser,
) -> Result<StatusCode, StatusCode> {
    if !is_uuid(&id) {
        return Err(StatusCode::NOT_FOUND);
    }
    let result = sqlx::query(
        "DELETE FROM chat_participants WHERE conversation_id = $1::uuid AND user_id = $2"
    )
    .bind(&id)
    .bind(user_id)
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    live::note("conversations", Audience::User(user_id));
    note_conversation(&pool, &id).await?;
    if result.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn search_chat_users(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<ChatUserSearchQuery>,
) -> Result<Json<Vec<ChatUserSearchView>>, StatusCode> {
    let term = query.query.as_deref().map(str::trim).unwrap_or("");
    if term.chars().count() > 64 {
        return Err(StatusCode::BAD_REQUEST);
    }
    if term.chars().count() < 2 {
        return Ok(Json(Vec::new()));
    }
    let pattern = format!("%{}%", escape_like(term));

    let rows = sqlx::query(
        "SELECT u.id AS user_id, u.displayed_nickname AS name, ma.uuid
         FROM users u
         LEFT JOIN LATERAL (
             SELECT uuid FROM minecraft_accounts
             WHERE user_id = u.id ORDER BY linked_at ASC LIMIT 1
         ) ma ON TRUE
         WHERE u.id <> $1
           AND (
               u.login ILIKE $2
               OR u.displayed_nickname ILIKE $2
               OR EXISTS (
                   SELECT 1 FROM minecraft_accounts m
                   WHERE m.user_id = u.id AND m.username ILIKE $2
               )
           )
         ORDER BY u.displayed_nickname ASC
         LIMIT 10"
    )
    .bind(user_id)
    .bind(&pattern)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut users = Vec::with_capacity(rows.len());
    for row in rows {
        users.push(ChatUserSearchView {
            user_id: row.get("user_id"),
            name: row.get("name"),
            uuid: row.get("uuid"),
        });
    }
    Ok(Json(users))
}
