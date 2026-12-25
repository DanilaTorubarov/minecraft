//! News and its posts to Discord and Telegram.

use crate::*;

pub(crate) const NEWS_TITLE_MAX: usize = 180;
pub(crate) const NEWS_BODY_MAX: usize = 12000;
pub(crate) const NEWS_IMAGE_URL_MAX: usize = 500;

#[derive(serde::Serialize)]
pub(crate) struct NewsPostView {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) category: String,
    pub(crate) image_url: Option<String>,
    pub(crate) pinned: bool,
    pub(crate) author_name: String,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
    pub(crate) discord_published: bool,
    pub(crate) telegram_published: bool,
}

#[derive(serde::Deserialize)]
pub(crate) struct NewsListQuery {
    pub(crate) category: Option<String>,
    pub(crate) limit: Option<i64>,
}

#[derive(serde::Deserialize)]
pub(crate) struct NewsPostInput {
    pub(crate) title: String,
    pub(crate) body: String,
    #[serde(default)]
    pub(crate) category: Option<String>,
    #[serde(default)]
    pub(crate) image_url: Option<String>,
    #[serde(default)]
    pub(crate) pinned: bool,
}

pub(crate) struct NormalizedNewsPost {
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) category: String,
    pub(crate) image_url: Option<String>,
    pub(crate) pinned: bool,
}

pub(crate) fn normalize_news_post(input: &NewsPostInput) -> Result<NormalizedNewsPost, StatusCode> {
    let title = input.title.trim().to_owned();
    let body = input
        .body
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .trim()
        .to_owned();
    if title.is_empty()
        || title.chars().count() > NEWS_TITLE_MAX
        || body.is_empty()
        || body.chars().count() > NEWS_BODY_MAX
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let category = input
        .category
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "announcement".to_owned());
    if !matches!(
        category.as_str(),
        "update" | "event" | "maintenance" | "announcement"
    ) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let image_url = input
        .image_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    if let Some(ref url) = image_url {
        if url.chars().count() > NEWS_IMAGE_URL_MAX
            || (!url.starts_with("https://") && !url.starts_with("http://"))
            || url.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(StatusCode::BAD_REQUEST);
        }
    }
    Ok(NormalizedNewsPost {
        title,
        body,
        category,
        image_url,
        pinned: input.pinned,
    })
}

pub(crate) fn news_post_view_from_row(r: &sqlx::postgres::PgRow) -> Result<NewsPostView, StatusCode> {
    let e = |_| StatusCode::INTERNAL_SERVER_ERROR;
    let discord_msg_id: Option<String> = r.try_get("discord_message_id").map_err(e)?;
    let telegram_msg_id: Option<i64> = r.try_get("telegram_message_id").map_err(e)?;
    Ok(NewsPostView {
        id: r.try_get("id").map_err(e)?,
        title: r.try_get("title").map_err(e)?,
        body: r.try_get("body").map_err(e)?,
        category: r.try_get("category").map_err(e)?,
        image_url: r.try_get("image_url").map_err(e)?,
        pinned: r.try_get("pinned").map_err(e)?,
        author_name: r.try_get("author_name").map_err(e)?,
        created_at: r.try_get("created_at").map_err(e)?,
        updated_at: r.try_get("updated_at").map_err(e)?,
        discord_published: discord_msg_id.is_some(),
        telegram_published: telegram_msg_id.is_some(),
    })
}

pub(crate) async fn list_news_posts(
    State(pool): State<sqlx::PgPool>,
    Query(query): Query<NewsListQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    let category = query
        .category
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty() && s != "all");
    if let Some(ref cat) = category {
        if !matches!(cat.as_str(), "update" | "event" | "maintenance" | "announcement") {
            return Err(StatusCode::BAD_REQUEST);
        }
    }
    let limit = query.limit.unwrap_or(20).clamp(1, 50);
    let rows = sqlx::query(
        "SELECT id::text AS id, title, body, category, image_url, pinned, author_name,
                discord_message_id, telegram_message_id,
                created_at::text AS created_at, updated_at::text AS updated_at
         FROM news_posts
         WHERE ($1::text IS NULL OR category = $1)
         ORDER BY pinned DESC, created_at DESC
         LIMIT $2",
    )
    .bind(category.as_deref())
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut posts = Vec::with_capacity(rows.len());
    for r in &rows {
        posts.push(news_post_view_from_row(r)?);
    }
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(posts)))
}

pub(crate) async fn admin_create_news_post(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<NewsPostInput>,
) -> Result<(StatusCode, Json<NewsPostView>), StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let post = normalize_news_post(&input)?;
    let author_name: String = sqlx::query_scalar("SELECT login_displayed FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?
        .unwrap_or_else(|| "Admin".to_owned());

    let row = sqlx::query(
        "INSERT INTO news_posts (title, body, category, image_url, pinned, author_user_id, author_name)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id::text AS id, title, body, category, image_url, pinned, author_name,
                   discord_message_id, telegram_message_id,
                   created_at::text AS created_at, updated_at::text AS updated_at",
    )
    .bind(&post.title)
    .bind(&post.body)
    .bind(&post.category)
    .bind(post.image_url.as_deref())
    .bind(post.pinned)
    .bind(user_id)
    .bind(&author_name)
    .fetch_one(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let view = news_post_view_from_row(&row)?;
    let _ = audit(&pool, "news_created", Some(user_id), Some(&view.id), Some("web")).await;
    Ok((StatusCode::CREATED, Json(view)))
}

pub(crate) async fn admin_update_news_post(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(post_id): Path<String>,
    Json(input): Json<NewsPostInput>,
) -> Result<Json<NewsPostView>, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let pid = post_id.trim();
    if !is_uuid(pid) {
        return Err(StatusCode::NOT_FOUND);
    }
    let post = normalize_news_post(&input)?;
    let row = sqlx::query(
        "UPDATE news_posts
         SET title = $2, body = $3, category = $4, image_url = $5, pinned = $6, updated_at = now()
         WHERE id = $1::uuid
         RETURNING id::text AS id, title, body, category, image_url, pinned, author_name,
                   discord_message_id, telegram_message_id,
                   created_at::text AS created_at, updated_at::text AS updated_at",
    )
    .bind(pid)
    .bind(&post.title)
    .bind(&post.body)
    .bind(&post.category)
    .bind(post.image_url.as_deref())
    .bind(post.pinned)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?
    .ok_or(StatusCode::NOT_FOUND)?;

    let view = news_post_view_from_row(&row)?;
    let _ = audit(&pool, "news_updated", Some(user_id), Some(&view.id), Some("web")).await;
    Ok(Json(view))
}

pub(crate) async fn admin_delete_news_post(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(post_id): Path<String>,
) -> Result<StatusCode, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let pid = post_id.trim();
    if !is_uuid(pid) {
        return Err(StatusCode::NOT_FOUND);
    }
    let res = sqlx::query("DELETE FROM news_posts WHERE id = $1::uuid")
        .bind(pid)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    if res.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    let _ = audit(&pool, "news_deleted", Some(user_id), Some(pid), Some("web")).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordNewsSyncItem {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) category: String,
    pub(crate) image_url: Option<String>,
    pub(crate) pinned: bool,
    pub(crate) author_name: String,
    pub(crate) created_at: String,
    pub(crate) discord_channel_id: Option<String>,
    pub(crate) discord_message_id: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalDiscordNewsPendingResponse {
    pub(crate) posts: Vec<InternalDiscordNewsSyncItem>,
}

pub(crate) async fn internal_discord_news_pending(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalDiscordNewsPendingResponse>, StatusCode> {
    require_service_token(&headers)?;
    let rows = sqlx::query(
        "SELECT id::text AS id, title, body, category, image_url, pinned, author_name,
                created_at::text AS created_at, discord_channel_id, discord_message_id
         FROM news_posts
         WHERE created_at > now() - interval '30 days'
           AND (discord_message_id IS NULL OR discord_synced_at IS NULL OR updated_at > discord_synced_at)
         ORDER BY created_at ASC
         LIMIT 10",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let e = |_| StatusCode::INTERNAL_SERVER_ERROR;
    let mut posts = Vec::with_capacity(rows.len());
    for r in rows {
        posts.push(InternalDiscordNewsSyncItem {
            id: r.try_get("id").map_err(e)?,
            title: r.try_get("title").map_err(e)?,
            body: r.try_get("body").map_err(e)?,
            category: r.try_get("category").map_err(e)?,
            image_url: r.try_get("image_url").map_err(e)?,
            pinned: r.try_get("pinned").map_err(e)?,
            author_name: r.try_get("author_name").map_err(e)?,
            created_at: r.try_get("created_at").map_err(e)?,
            discord_channel_id: r.try_get("discord_channel_id").map_err(e)?,
            discord_message_id: r.try_get("discord_message_id").map_err(e)?,
        });
    }
    Ok(Json(InternalDiscordNewsPendingResponse { posts }))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalDiscordNewsAckRequest {
    pub(crate) post_id: String,
    pub(crate) channel_id: String,
    pub(crate) message_id: String,
}

pub(crate) async fn internal_discord_news_ack(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalDiscordNewsAckRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.post_id)
        || !body.channel_id.bytes().all(|b| b.is_ascii_digit())
        || !body.message_id.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    sqlx::query(
        "UPDATE news_posts
         SET discord_channel_id = $2,
             discord_message_id = $3,
             discord_synced_at = now()
         WHERE id = $1::uuid",
    )
    .bind(body.post_id.trim())
    .bind(body.channel_id.trim())
    .bind(body.message_id.trim())
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Serialize)]
pub(crate) struct InternalTelegramNewsSyncItem {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) category: String,
    pub(crate) image_url: Option<String>,
    pub(crate) pinned: bool,
    pub(crate) author_name: String,
    pub(crate) created_at: String,
    pub(crate) telegram_chat_id: Option<String>,
    pub(crate) telegram_message_id: Option<i64>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalTelegramNewsPendingResponse {
    pub(crate) posts: Vec<InternalTelegramNewsSyncItem>,
}

pub(crate) async fn internal_telegram_news_pending(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<InternalTelegramNewsPendingResponse>, StatusCode> {
    require_service_token(&headers)?;
    let rows = sqlx::query(
        "SELECT id::text AS id, title, body, category, image_url, pinned, author_name,
                created_at::text AS created_at, telegram_chat_id, telegram_message_id
         FROM news_posts
         WHERE created_at > now() - interval '30 days'
           AND (telegram_message_id IS NULL OR telegram_synced_at IS NULL OR updated_at > telegram_synced_at)
         ORDER BY created_at ASC
         LIMIT 10",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let e = |_| StatusCode::INTERNAL_SERVER_ERROR;
    let mut posts = Vec::with_capacity(rows.len());
    for r in rows {
        posts.push(InternalTelegramNewsSyncItem {
            id: r.try_get("id").map_err(e)?,
            title: r.try_get("title").map_err(e)?,
            body: r.try_get("body").map_err(e)?,
            category: r.try_get("category").map_err(e)?,
            image_url: r.try_get("image_url").map_err(e)?,
            pinned: r.try_get("pinned").map_err(e)?,
            author_name: r.try_get("author_name").map_err(e)?,
            created_at: r.try_get("created_at").map_err(e)?,
            telegram_chat_id: r.try_get("telegram_chat_id").map_err(e)?,
            telegram_message_id: r.try_get("telegram_message_id").map_err(e)?,
        });
    }
    Ok(Json(InternalTelegramNewsPendingResponse { posts }))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalTelegramNewsAckRequest {
    pub(crate) post_id: String,
    pub(crate) chat_id: String,
    pub(crate) message_id: i64,
}

pub(crate) async fn internal_telegram_news_ack(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalTelegramNewsAckRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.post_id) || body.chat_id.trim().is_empty() || body.message_id <= 0 {
        return Err(StatusCode::BAD_REQUEST);
    }
    sqlx::query(
        "UPDATE news_posts
         SET telegram_chat_id = $2,
             telegram_message_id = $3,
             telegram_synced_at = now()
         WHERE id = $1::uuid",
    )
    .bind(body.post_id.trim())
    .bind(body.chat_id.trim())
    .bind(body.message_id)
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(StatusCode::NO_CONTENT)
}
