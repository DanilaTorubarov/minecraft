//! Marketplace moderation and system mail.

use crate::*;

pub(crate) const ADMIN_SYSTEM_SENDER_UUID: &str = "00000000-0000-0000-0000-000000000000";

#[derive(serde::Deserialize)]
pub(crate) struct AdminMarketListingsQuery {
    pub(crate) q: Option<String>,
    pub(crate) status: Option<String>,
    pub(crate) limit: Option<i64>,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminMarketListingView {
    pub(crate) id: String,
    pub(crate) user_id: i64,
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) status: String,
    pub(crate) quantity: i32,
    pub(crate) remaining: i32,
    pub(crate) unit_price: Option<i64>,
    pub(crate) lot_price: Option<i64>,
    pub(crate) item: serde_json::Value,
    pub(crate) icon: Option<String>,
    pub(crate) created_at: String,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminMarketListingsResponse {
    pub(crate) listings: Vec<AdminMarketListingView>,
}

pub(crate) async fn admin_list_market_listings(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminMarketListingsQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let q = query.q.unwrap_or_default().trim().to_lowercase();
    if q.chars().count() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let status_raw = query.status.as_deref().map(str::trim).unwrap_or("active");
    let status_filter: Option<&str> = match status_raw {
        "all" | "" => None,
        "active" | "closed" | "pending" | "conflict" => Some(status_raw),
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    let limit = query.limit.unwrap_or(60).clamp(1, 100);

    let rows = sqlx::query(
        "SELECT l.id, l.user_id, l.uuid, l.username, l.status, l.quantity, l.remaining,
                l.unit_price, l.lot_price, l.item, ic.data_url AS icon,
                l.created_at::text AS created_at
         FROM market_listings l
         LEFT JOIN item_icons ic ON ic.key = l.item->>'key'
         WHERE ($1::text IS NULL OR l.status = $1)
           AND ($2 = ''
                OR strpos(lower(l.username), $2) > 0
                OR strpos(lower(l.uuid), $2) > 0
                OR strpos(lower(COALESCE(l.item->>'key', '')), $2) > 0
                OR strpos(lower(COALESCE(l.item->>'display_name', '')), $2) > 0)
         ORDER BY (l.status = 'active') DESC, l.created_at DESC, l.id DESC
         LIMIT $3",
    )
    .bind(status_filter)
    .bind(&q)
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let listings = rows
        .into_iter()
        .map(|row| AdminMarketListingView {
            id: row.get("id"),
            user_id: row.get("user_id"),
            uuid: row.get("uuid"),
            username: row.get("username"),
            status: row.get("status"),
            quantity: row.get("quantity"),
            remaining: row.get("remaining"),
            unit_price: row.get("unit_price"),
            lot_price: row.get("lot_price"),
            item: row.get("item"),
            icon: row.get("icon"),
            created_at: row.get("created_at"),
        })
        .collect();

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminMarketListingsResponse { listings }),
    ))
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminRemoveMarketListingInput {
    pub(crate) mode: String,
    #[serde(default)]
    pub(crate) reason: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminRemoveMarketListingResponse {
    pub(crate) status: String,
    pub(crate) returned_quantity: i32,
}

pub(crate) async fn admin_remove_market_listing(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Path(listing_id): Path<String>,
    Json(input): Json<AdminRemoveMarketListingInput>,
) -> Result<Json<AdminRemoveMarketListingResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let listing_id = listing_id.trim().to_string();
    if listing_id.is_empty() || listing_id.len() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mode = input.mode.trim();
    if !matches!(mode, "return" | "confiscate") {
        return Err(StatusCode::BAD_REQUEST);
    }
    let reason = input
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(r) = reason {
        if r.chars().count() > 240 {
            return Err(StatusCode::BAD_REQUEST);
        }
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let row = sqlx::query(
        "SELECT user_id, uuid, username, status, remaining, item_bytes,
                COALESCE(item->>'display_name', item->>'key', 'item') AS item_label
         FROM market_listings
         WHERE id = $1
         FOR UPDATE",
    )
    .bind(&listing_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?
    .ok_or(StatusCode::NOT_FOUND)?;

    let seller_user_id: i64 = row.get("user_id");
    let seller_uuid: String = row.get("uuid");
    let seller_username: String = row.get("username");
    let status: String = row.get("status");
    let remaining: i32 = row.get("remaining");
    let item_bytes: Option<String> = row.get("item_bytes");
    let item_label: String = row.get("item_label");

    if status != "active" || remaining <= 0 {
        return Err(StatusCode::CONFLICT);
    }

    sqlx::query("UPDATE market_listings SET remaining = 0, status = 'closed' WHERE id = $1")
        .bind(&listing_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    let mut returned_quantity = 0;
    if mode == "return" {
        let task_id = new_session_token()?;
        let bytes = item_bytes.ok_or(StatusCode::CONFLICT)?;
        queue_delivery(&mut tx, &task_id, Some(&listing_id), &seller_uuid, &seller_username, remaining, Parcel::Bytes(bytes)).await?;
        returned_quantity = remaining;
    }

    tx.commit().await.map_err(|e| internal_error(e))?;

    let loc = user_locale_or_ru(&pool, seller_user_id).await;
    let (title, msg) = if loc == "en" {
        let suffix = reason.map(|r| format!(" Reason: {r}")).unwrap_or_default();
        if mode == "confiscate" {
            (
                "Marketplace listing removed",
                format!("Your listing ({item_label} ×{remaining}) was confiscated by an administrator.{suffix}"),
            )
        } else {
            (
                "Marketplace listing returned",
                format!("Your listing ({item_label} ×{remaining}) was cancelled by an administrator and returned for delivery.{suffix}"),
            )
        }
    } else {
        let suffix = reason.map(|r| format!(" Причина: {r}")).unwrap_or_default();
        if mode == "confiscate" {
            (
                "Лот снят администратором",
                format!("Ваш лот ({item_label} ×{remaining}) был конфискован и удалён администратором.{suffix}"),
            )
        } else {
            (
                "Лот возвращён администратором",
                format!("Ваш лот ({item_label} ×{remaining}) снят с продажи администратором; предмет отправлен на возврат.{suffix}"),
            )
        }
    };
    insert_user_notification(&pool, seller_user_id, "market", title, &msg, Some("market")).await;

    let ip = client_ip(&headers);
    let event = if mode == "confiscate" {
        "admin_market_confiscate"
    } else {
        "admin_market_return"
    };
    let detail = format!(
        "listing_id={listing_id} seller_uuid={seller_uuid} qty={remaining} reason={}",
        reason.unwrap_or("")
    );
    let _ = audit(&pool, event, Some(admin_user_id), Some(&detail), Some(&ip)).await;

    Ok(Json(AdminRemoveMarketListingResponse {
        status: mode.to_string(),
        returned_quantity,
    }))
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminMailItemsQuery {
    pub(crate) q: Option<String>,
    pub(crate) limit: Option<i64>,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminMailItemOption {
    pub(crate) key: String,
    pub(crate) icon: String,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminMailItemsResponse {
    pub(crate) items: Vec<AdminMailItemOption>,
}

pub(crate) async fn admin_search_mail_items(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminMailItemsQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let q = query.q.unwrap_or_default().trim().to_lowercase();
    if q.chars().count() > 64 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let limit = query.limit.unwrap_or(30).clamp(1, 60);

    let rows = sqlx::query(
        "SELECT key, data_url AS icon
         FROM item_icons
         WHERE $1 = ''
            OR strpos(lower(key), $1) > 0
            OR strpos(lower(replace(key, '_', ' ')), $1) > 0
         ORDER BY key ASC
         LIMIT $2",
    )
    .bind(&q)
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let items = rows
        .into_iter()
        .map(|row| AdminMailItemOption {
            key: row.get("key"),
            icon: row.get("icon"),
        })
        .collect();

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminMailItemsResponse { items }),
    ))
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminMailParcelsQuery {
    pub(crate) q: Option<String>,
    pub(crate) status: Option<String>,
    pub(crate) source: Option<String>,
    pub(crate) limit: Option<i64>,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminMailParcelView {
    pub(crate) id: String,
    pub(crate) sender_uuid: String,
    pub(crate) sender_username: String,
    pub(crate) recipient_uuid: String,
    pub(crate) recipient_username: String,
    pub(crate) coins: i64,
    pub(crate) item: Option<serde_json::Value>,
    pub(crate) icon: Option<String>,
    pub(crate) quantity: i32,
    pub(crate) message: String,
    pub(crate) status: String,
    pub(crate) source: String,
    pub(crate) created_at: String,
    pub(crate) claimed_at: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminMailParcelsResponse {
    pub(crate) parcels: Vec<AdminMailParcelView>,
}

pub(crate) async fn admin_list_mail_parcels(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminMailParcelsQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let q = query.q.unwrap_or_default().trim().to_lowercase();
    if q.chars().count() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let status_raw = query.status.as_deref().map(str::trim).unwrap_or("all");
    let status_filter: Option<&str> = match status_raw {
        "all" | "" => None,
        "pending" | "claimed" | "cancelled" => Some(status_raw),
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    let source_raw = query.source.as_deref().map(str::trim).unwrap_or("all");
    if !matches!(source_raw, "all" | "" | "admin") {
        return Err(StatusCode::BAD_REQUEST);
    }
    let only_admin = source_raw == "admin";
    let limit = query.limit.unwrap_or(60).clamp(1, 100);

    let rows = sqlx::query(
        "SELECT p.id::text AS id, p.sender_uuid, p.sender_username,
                p.recipient_uuid, p.recipient_username,
                p.coins, p.item, ic.data_url AS icon, p.quantity, p.message,
                p.status, p.source,
                p.created_at::text AS created_at,
                p.claimed_at::text AS claimed_at
         FROM mail_parcels p
         LEFT JOIN item_icons ic ON ic.key = p.item->>'key'
         WHERE ($1::text IS NULL OR p.status = $1)
           AND (NOT $2 OR p.sender_uuid = $3)
           AND ($4 = ''
                OR strpos(lower(p.recipient_username), $4) > 0
                OR strpos(lower(p.recipient_uuid), $4) > 0
                OR strpos(lower(p.sender_username), $4) > 0
                OR strpos(lower(p.message), $4) > 0
                OR strpos(lower(COALESCE(p.item::text, '')), $4) > 0)
         ORDER BY (p.status = 'pending') DESC, p.created_at DESC
         LIMIT $5",
    )
    .bind(status_filter)
    .bind(only_admin)
    .bind(ADMIN_SYSTEM_SENDER_UUID)
    .bind(&q)
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let parcels = rows
        .into_iter()
        .map(|row| AdminMailParcelView {
            id: row.get("id"),
            sender_uuid: row.get("sender_uuid"),
            sender_username: row.get("sender_username"),
            recipient_uuid: row.get("recipient_uuid"),
            recipient_username: row.get("recipient_username"),
            coins: row.get("coins"),
            item: row.get("item"),
            icon: row.get("icon"),
            quantity: row.get("quantity"),
            message: row.get("message"),
            status: row.get("status"),
            source: row.get("source"),
            created_at: row.get("created_at"),
            claimed_at: row.get("claimed_at"),
        })
        .collect();

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminMailParcelsResponse { parcels }),
    ))
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminMailItemSpec {
    pub(crate) key: String,
    pub(crate) amount: i32,
    #[serde(default)]
    pub(crate) display_name: Option<String>,
    #[serde(default)]
    pub(crate) enchantments: std::collections::HashMap<String, i32>,
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminMailSendInput {
    #[serde(default)]
    pub(crate) recipient_uuid: Option<String>,
    #[serde(default)]
    pub(crate) broadcast_all: bool,
    #[serde(default)]
    pub(crate) coins: i64,
    #[serde(default)]
    pub(crate) message: String,
    #[serde(default)]
    pub(crate) item: Option<AdminMailItemSpec>,
    #[serde(default)]
    pub(crate) items: Vec<AdminMailItemSpec>,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminMailSendResponse {
    pub(crate) sent_count: usize,
}

pub(crate) fn valid_enchant_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 64
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b':' | b'-'))
}

// What an admin may send without the owner's unlocked session.
pub(crate) const ADMIN_MAIL_COIN_LIMIT: i64 = 10_000;
pub(crate) const ADMIN_MAIL_DAILY_COINS: i64 = 50_000;
pub(crate) const ADMIN_MAIL_ITEM_LIMIT: i32 = 27 * 64;
pub(crate) const ADMIN_MAIL_DAILY_ITEMS: i64 = 4 * 27 * 64;
pub(crate) const ADMIN_MAIL_MAX_ITEMS_PER_PARCEL: usize = 27;
pub(crate) const ADMIN_MAIL_MAX_ITEM_AMOUNT: i32 = 100_000;
pub(crate) const ADMIN_MAIL_MAX_TOTAL_QUANTITY: i32 = 1_000_000;

pub(crate) fn build_admin_mail_item_json(
    spec: AdminMailItemSpec,
) -> Result<(i32, serde_json::Map<String, serde_json::Value>), StatusCode> {
    let key = spec.key.trim().to_lowercase();
    if !is_item_key(&key) || !(1..=ADMIN_MAIL_MAX_ITEM_AMOUNT).contains(&spec.amount) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let display_name = spec
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    if let Some(ref dn) = display_name {
        if dn.chars().count() > 100 {
            return Err(StatusCode::BAD_REQUEST);
        }
    }
    if spec.enchantments.len() > 16 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut ench_map = serde_json::Map::new();
    for (raw_k, lvl) in spec.enchantments {
        let clean_k = raw_k.trim().to_lowercase();
        let norm_k = if clean_k.contains(':') {
            clean_k
        } else {
            format!("minecraft:{clean_k}")
        };
        if !valid_enchant_key(&norm_k) || !(1..=10).contains(&lvl) {
            return Err(StatusCode::BAD_REQUEST);
        }
        ench_map.insert(norm_k, serde_json::json!(lvl));
    }
    let mut obj = serde_json::Map::new();
    obj.insert("key".to_string(), serde_json::json!(key));
    obj.insert("amount".to_string(), serde_json::json!(spec.amount));
    if let Some(dn) = display_name {
        obj.insert("display_name".to_string(), serde_json::json!(dn));
    }
    if !ench_map.is_empty() {
        obj.insert("enchantments".to_string(), serde_json::Value::Object(ench_map));
    }
    Ok((spec.amount, obj))
}

pub(crate) fn build_admin_mail_parcel_payload(
    item: Option<AdminMailItemSpec>,
    items: Vec<AdminMailItemSpec>,
) -> Result<(i32, Option<serde_json::Value>, usize), StatusCode> {
    let specs = if !items.is_empty() {
        items
    } else if let Some(single) = item {
        vec![single]
    } else {
        Vec::new()
    };

    if specs.is_empty() {
        return Ok((0, None, 0));
    }
    if specs.len() > ADMIN_MAIL_MAX_ITEMS_PER_PARCEL {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut total_qty: i32 = 0;
    let mut built_objs = Vec::with_capacity(specs.len());
    for spec in specs {
        let (amount, obj) = build_admin_mail_item_json(spec)?;
        total_qty = total_qty
            .checked_add(amount)
            .filter(|&sum| sum <= ADMIN_MAIL_MAX_TOTAL_QUANTITY)
            .ok_or(StatusCode::BAD_REQUEST)?;
        built_objs.push(obj);
    }

    let count = built_objs.len();
    if count == 1 {
        let only = built_objs.into_iter().next().unwrap_or_default();
        return Ok((total_qty, Some(serde_json::Value::Object(only)), 1));
    }

    let mut root = built_objs[0].clone();
    root.insert(
        "items".to_string(),
        serde_json::Value::Array(built_objs.into_iter().map(serde_json::Value::Object).collect()),
    );
    Ok((total_qty, Some(serde_json::Value::Object(root)), count))
}

pub(crate) async fn admin_send_mail_parcel(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Json(input): Json<AdminMailSendInput>,
) -> Result<Json<AdminMailSendResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let full_admin = is_user_full_admin(&pool, admin_user_id, &headers).await?;
    if !(0..=1_000_000_000).contains(&input.coins) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let message = input.message.trim().to_string();
    if message.chars().count() > 300 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let (quantity, item_json, items_count) =
        build_admin_mail_parcel_payload(input.item, input.items)?;

    // Database CHECK requires coins > 0 OR quantity > 0 on every mail parcel.
    if input.coins == 0 && quantity == 0 {
        return Err(StatusCode::BAD_REQUEST);
    }

    // Mail creates coins and items from nothing, so it follows the balance editor:
    // large or mass gifts need the owner's unlocked session.
    if !full_admin
        && (input.broadcast_all || input.coins > ADMIN_MAIL_COIN_LIMIT || quantity > ADMIN_MAIL_ITEM_LIMIT)
    {
        return Err(StatusCode::FORBIDDEN);
    }

    let recipients: Vec<(Option<i64>, String, String)> = if input.broadcast_all {
        let rows = sqlx::query(
            "SELECT user_id, uuid, username FROM minecraft_accounts ORDER BY linked_at ASC",
        )
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?;
        if rows.is_empty() {
            return Err(StatusCode::NOT_FOUND);
        }
        rows.into_iter()
            .map(|r| (Some(r.get("user_id")), r.get("uuid"), r.get("username")))
            .collect()
    } else {
        let uuid = input
            .recipient_uuid
            .as_deref()
            .map(|s| s.trim().to_lowercase())
            .unwrap_or_default();
        if !is_uuid(&uuid) {
            return Err(StatusCode::BAD_REQUEST);
        }
        if let Some(r) = sqlx::query(
            "SELECT user_id, uuid, username FROM minecraft_accounts WHERE uuid = $1",
        )
        .bind(&uuid)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?
        {
            vec![(Some(r.get("user_id")), r.get("uuid"), r.get("username"))]
        } else if let Some(r) =
            sqlx::query("SELECT uuid, username FROM player_stats WHERE uuid = $1")
                .bind(&uuid)
                .fetch_optional(&pool)
                .await
                .map_err(|e| internal_error(e))?
        {
            vec![(None, r.get("uuid"), r.get("username"))]
        } else {
            return Err(StatusCode::NOT_FOUND);
        }
    };

    let sender_name = resolve_staff_display_name(&pool, admin_user_id, "Admin").await?;

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    if !full_admin {
        // The lock makes parallel requests of one admin count each other.
        sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
            .bind(admin_user_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;
        let (coins, items): (i64, i64) = sqlx::query_as(
            "SELECT COALESCE(sum(coins), 0)::bigint, COALESCE(sum(quantity), 0)::bigint
             FROM mail_parcels
             WHERE sender_user_id = $1 AND sender_uuid = $2 AND status <> 'cancelled'
               AND created_at > now() - interval '24 hours'",
        )
        .bind(admin_user_id)
        .bind(ADMIN_SYSTEM_SENDER_UUID)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
        if coins + input.coins > ADMIN_MAIL_DAILY_COINS
            || items + i64::from(quantity) > ADMIN_MAIL_DAILY_ITEMS
        {
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }
    }
    for (_, rec_uuid, rec_username) in &recipients {
        sqlx::query(
            "INSERT INTO mail_parcels (
                 sender_user_id, sender_uuid, sender_username,
                 recipient_uuid, recipient_username,
                 coins, item, item_bytes, quantity, message, status, source
             )
             VALUES ($1, $2, $3, $4, $5, $6, $7, NULL, $8, $9, 'pending', 'direct')",
        )
        .bind(admin_user_id)
        .bind(ADMIN_SYSTEM_SENDER_UUID)
        .bind(&sender_name)
        .bind(rec_uuid)
        .bind(rec_username)
        .bind(input.coins)
        .bind(&item_json)
        .bind(quantity)
        .bind(&message)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    }
    tx.commit().await.map_err(|e| internal_error(e))?;

    let mut notified_users = std::collections::HashSet::new();
    for (uid_opt, _, rec_username) in &recipients {
        if let Some(uid) = uid_opt {
            if notified_users.insert(*uid) {
                let loc = user_locale_or_ru(&pool, *uid).await;
                let (title, note_msg) = if loc == "en" {
                    (
                        "System mail received",
                        format!("You received a system delivery for {rec_username}. Claim it in game via /mail claim."),
                    )
                } else {
                    (
                        "Системная посылка",
                        format!("На персонажа {rec_username} пришла системная посылка. Заберите её в игре через /mail claim."),
                    )
                };
                insert_user_notification(&pool, *uid, "mail", title, &note_msg, Some("player")).await;
            }
        }
    }

    let ip = client_ip(&headers);
    let item_key = item_json
        .as_ref()
        .and_then(|v| v.get("key"))
        .and_then(|v| v.as_str())
        .unwrap_or("none");
    let detail = format!(
        "to={} sent_count={} broadcast={} coins={} item={} items_count={} qty={}",
        if input.broadcast_all { "everyone" } else { recipients[0].2.as_str() },
        recipients.len(),
        input.broadcast_all,
        input.coins,
        item_key,
        items_count,
        quantity
    );
    let _ = audit(
        &pool,
        "admin_mail_sent",
        Some(admin_user_id),
        Some(&detail),
        Some(&ip),
    )
    .await;

    Ok(Json(AdminMailSendResponse {
        sent_count: recipients.len(),
    }))
}

#[derive(serde::Serialize)]
pub(crate) struct AdminCancelMailResponse {
    pub(crate) cancelled: bool,
    pub(crate) returned: bool,
}

pub(crate) async fn admin_cancel_mail_parcel(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Path(parcel_id): Path<String>,
) -> Result<Json<AdminCancelMailResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let parcel_id = parcel_id.trim().to_lowercase();
    if !is_uuid(&parcel_id) {
        return Err(StatusCode::BAD_REQUEST);
    }

    // A staff parcel was made from nothing and simply disappears. A player's parcel
    // holds coins and items they already gave up, so it travels back to them instead.
    let outcome: Option<String> = sqlx::query_scalar(
        "UPDATE mail_parcels
         SET status = CASE WHEN sender_uuid = $2 THEN 'cancelled' ELSE status END,
             recipient_uuid = CASE WHEN sender_uuid = $2 THEN recipient_uuid ELSE sender_uuid END,
             recipient_username = CASE WHEN sender_uuid = $2 THEN recipient_username ELSE sender_username END
         WHERE id = $1::uuid AND status = 'pending' AND recipient_uuid <> sender_uuid
         RETURNING status",
    )
    .bind(&parcel_id)
    .bind(ADMIN_SYSTEM_SENDER_UUID)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let returned = outcome.ok_or(StatusCode::NOT_FOUND)? == "pending";

    let ip = client_ip(&headers);
    let detail = format!("parcel_id={parcel_id} returned_to_sender={returned}");
    let _ = audit(
        &pool,
        "admin_mail_cancelled",
        Some(admin_user_id),
        Some(&detail),
        Some(&ip),
    )
    .await;

    Ok(Json(AdminCancelMailResponse { cancelled: true, returned }))
}
