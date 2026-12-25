//! Marketplace and the shared delivery queue.

use crate::*;

pub(crate) fn market_header(headers: &HeaderMap) -> Result<(), StatusCode> {
    if headers.get("x-marketplace").and_then(|v| v.to_str().ok()) != Some("trade") {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(())
}
#[derive(serde::Deserialize)]
pub(crate) struct MarketQuoteInput {
    pub(crate) quantity: i32,
    pub(crate) unit_price: Option<i64>,
    pub(crate) lot_price: Option<i64>,
}
pub(crate) async fn market_quote(
    State(pool): State<sqlx::PgPool>,
    _user: SessionUser,
    Json(input): Json<MarketQuoteInput>,
) -> Result<impl IntoResponse, StatusCode> {
    if !(1..=230).contains(&input.quantity)
        || (input.unit_price.is_none() && input.lot_price.is_none())
        || [input.unit_price, input.lot_price]
            .into_iter()
            .flatten()
            .any(|p| !(1..=1_000_000_000).contains(&p))
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let bps = economy_policy(&pool).await?.commission_bps;
    let quote = |gross: i64| {
        let fee = market_commission(0, gross, i64::from(bps));
        serde_json::json!({"gross":gross,"fee":fee,"proceeds":gross-fee})
    };
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(
            serde_json::json!({"commission_bps":bps,"unit":input.unit_price.map(|p|quote(p*i64::from(input.quantity))),"lot":input.lot_price.map(quote)}),
        ),
    ))
}
pub(crate) fn market_commission(gross: i64, total: i64, bps: i64) -> i64 {
    ((gross + total) * bps + 9999) / 10000 - (gross * bps + 9999) / 10000
}

pub(crate) fn market_lot_price(price: i64, remaining: i32, quantity: i32) -> i64 {
    (price * i64::from(remaining) + i64::from(quantity) - 1) / i64::from(quantity)
}

#[derive(serde::Deserialize)]
pub(crate) struct MarketListingInput {
    pub(crate) slot: usize,
    pub(crate) fingerprint: String,
    pub(crate) quantity: i32,
    pub(crate) unit_price: Option<i64>,
    pub(crate) lot_price: Option<i64>,
    pub(crate) expected_commission_bps: i32,
}
pub(crate) async fn create_market_listing(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(uuid): Path<String>,
    headers: HeaderMap,
    Json(body): Json<MarketListingInput>,
) -> Result<StatusCode, StatusCode> {
    market_header(&headers)?;
    let uuid = uuid.to_lowercase();
    live::note("market", Audience::Everyone);
    live::note("inventory", Audience::Player(uuid.clone()));
    if body.slot >= INVENTORY_SLOT_COUNT
        || !valid_item_fingerprint(&body.fingerprint)
        || !(1..=230).contains(&body.quantity)
        || (body.unit_price.is_none() && body.lot_price.is_none())
        || [body.unit_price, body.lot_price]
            .into_iter()
            .flatten()
            .any(|v| !(1..=1_000_000_000).contains(&v))
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    let fee = economy_policy(&mut *tx).await?.commission_bps;
    if body.expected_commission_bps != fee {
        return Err(StatusCode::PRECONDITION_FAILED);
    }
    let username: Option<String> = sqlx::query_scalar(
        "SELECT username FROM minecraft_accounts WHERE uuid=$1 AND user_id=$2 FOR UPDATE",
    )
    .bind(&uuid)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;
    let username = username.ok_or(StatusCode::NOT_FOUND)?;
    let busy: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM market_tasks WHERE uuid=$1 AND status='pending') OR EXISTS(SELECT 1 FROM inventory_deletions WHERE uuid=$1 AND status='pending')")
        .bind(&uuid).fetch_one(&mut *tx).await.map_err(|e| market_db(e))?;
    if busy {
        return Err(StatusCode::CONFLICT);
    }
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM market_listings WHERE uuid=$1 AND status IN ('pending','active')",
    )
    .bind(&uuid)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;
    if count >= 100 {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    let item: Option<serde_json::Value> = sqlx::query_scalar(
        "SELECT slots->($2::int) FROM player_inventory WHERE uuid=$1 FOR UPDATE",
    )
    .bind(&uuid)
    .bind(body.slot as i32)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;
    let mut item = item.ok_or(StatusCode::CONFLICT)?;
    if item["fingerprint"].as_str() != Some(&body.fingerprint)
        || item["amount"].as_i64().unwrap_or(0) < i64::from(body.quantity)
    {
        return Err(StatusCode::CONFLICT);
    }
    item["amount"] = serde_json::json!(body.quantity);
    let id = new_session_token()?;
    sqlx::query("INSERT INTO market_listings(id,user_id,uuid,username,item,quantity,remaining,unit_price,lot_price,commission_bps,status) VALUES($1,$2,$3,$4,$5,$6,$6,$7,$8,$9,'pending')")
        .bind(&id).bind(user_id).bind(&uuid).bind(&username).bind(item).bind(body.quantity)
        .bind(body.unit_price).bind(body.lot_price).bind(fee).execute(&mut *tx).await.map_err(|e| market_db(e))?;
    sqlx::query("INSERT INTO market_tasks(id,listing_id,uuid,username,kind,quantity,slot,fingerprint) VALUES($1,$2,$3,$4,'withdraw',$5,$6,$7)")
        .bind(new_session_token()?).bind(id).bind(uuid).bind(username).bind(body.quantity).bind(body.slot as i32).bind(body.fingerprint)
        .execute(&mut *tx).await.map_err(|e| market_db(e))?;
    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(StatusCode::ACCEPTED)
}

#[derive(serde::Deserialize)]
pub(crate) struct InGameMarketSellInput {
    pub(crate) uuid: String,
    pub(crate) slot: usize,
    pub(crate) fingerprint: String,
    pub(crate) quantity: i32,
    pub(crate) unit_price: i64,
    pub(crate) lot_price: Option<i64>,
    pub(crate) item: InventorySlotReport,
}

pub(crate) async fn in_game_market_sell(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<InGameMarketSellInput>,
) -> Result<(StatusCode, Json<serde_json::Value>), StatusCode> {
    require_service_token(&headers)?;
    let uuid = body.uuid.to_lowercase();
    if !is_uuid(&uuid)
        || body.slot >= INVENTORY_SLOT_COUNT
        || !valid_item_fingerprint(&body.fingerprint)
        || !(1..=230).contains(&body.quantity)
        || !(1..=1_000_000_000).contains(&body.unit_price)
        || body.lot_price.is_some_and(|p| !(1..=1_000_000_000).contains(&p))
        || !valid_inventory_slot(&body.item)
        || body.item.fingerprint.as_deref() != Some(&body.fingerprint)
        || body.item.amount != i64::from(body.quantity)
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let lot_price = body
        .lot_price
        .unwrap_or_else(|| body.unit_price.saturating_mul(i64::from(body.quantity)));
    if !(1..=1_000_000_000).contains(&lot_price) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    let fee = economy_policy(&mut *tx).await?.commission_bps;
    let account = sqlx::query("SELECT user_id, username FROM minecraft_accounts WHERE uuid=$1 FOR UPDATE")
        .bind(&uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;
    let Some(row) = account else {
        return Err(StatusCode::NOT_FOUND);
    };
    let user_id: i64 = row.get("user_id");
    let username: String = row.get("username");

    let busy: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM market_tasks WHERE uuid=$1 AND status='pending') OR EXISTS(SELECT 1 FROM inventory_deletions WHERE uuid=$1 AND status='pending')")
        .bind(&uuid).fetch_one(&mut *tx).await.map_err(|e| market_db(e))?;
    if busy {
        return Err(StatusCode::CONFLICT);
    }

    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM market_listings WHERE uuid=$1 AND status IN ('pending','active')",
    )
    .bind(&uuid)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;
    if count >= 100 {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    let item_json = serde_json::to_value(&body.item).map_err(|_| StatusCode::BAD_REQUEST)?;
    let id = new_session_token()?;
    let task_id = new_session_token()?;

    sqlx::query("INSERT INTO market_listings(id,user_id,uuid,username,item,quantity,remaining,unit_price,lot_price,commission_bps,status) VALUES($1,$2,$3,$4,$5,$6,$6,$7,$8,$9,'pending')")
        .bind(&id).bind(user_id).bind(&uuid).bind(&username).bind(&item_json).bind(body.quantity)
        .bind(body.unit_price).bind(lot_price).bind(fee).execute(&mut *tx).await.map_err(|e| market_db(e))?;
    sqlx::query("INSERT INTO market_tasks(id,listing_id,uuid,username,kind,quantity,slot,fingerprint) VALUES($1,$2,$3,$4,'withdraw',$5,$6,$7)")
        .bind(&task_id).bind(&id).bind(&uuid).bind(&username).bind(body.quantity).bind(body.slot as i32).bind(&body.fingerprint)
        .execute(&mut *tx).await.map_err(|e| market_db(e))?;
    tx.commit().await.map_err(|e| market_db(e))?;

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({
            "listing_id": id,
            "task_id": task_id,
            "commission_bps": fee,
            "unit_price": body.unit_price,
            "lot_price": lot_price,
            "quantity": body.quantity,
        })),
    ))
}

#[derive(serde::Deserialize)]
pub(crate) struct InGameMarketListingsInput {
    #[serde(default = "default_ingame_market_page")]
    pub(crate) page: i64,
    #[serde(default = "default_ingame_market_page_size")]
    pub(crate) page_size: i64,
    #[serde(default)]
    pub(crate) query: String,
    pub(crate) buyer_uuid: Option<String>,
}

pub(crate) fn default_ingame_market_page() -> i64 {
    1
}
pub(crate) fn default_ingame_market_page_size() -> i64 {
    45
}

pub(crate) async fn in_game_marketplace_listings(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<InGameMarketListingsInput>,
) -> Result<impl IntoResponse, StatusCode> {
    require_service_token(&headers)?;
    let page = body.page.max(1);
    let page_size = body.page_size.clamp(1, 45);
    let offset = (page - 1).saturating_mul(page_size).min(1_000_000);
    let query_str = if body.query.len() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    } else {
        body.query.trim()
    };

    let buyer_coins: i64 = if let Some(ref raw_uuid) = body.buyer_uuid {
        let uuid = raw_uuid.to_lowercase();
        if is_uuid(&uuid) {
            sqlx::query_scalar("SELECT coalesce(coins, 0) FROM player_stats WHERE uuid=$1")
                .bind(&uuid)
                .fetch_optional(&pool)
                .await
                .map_err(|e| market_db(e))?
                .unwrap_or(0)
        } else {
            0
        }
    } else {
        0
    };

    let total_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM market_listings
         WHERE status='active' AND remaining > 0
         AND position(lower($1) in lower(coalesce(item->>'display_name','') || ' ' || replace(item->>'key','_',' ') || ' ' || (item->>'key') || ' ' || username))>0"
    )
    .bind(query_str)
    .fetch_one(&pool)
    .await
    .map_err(|e| market_db(e))?;

    let rows = sqlx::query(
        "SELECT l.id, l.uuid, l.user_id, l.username, l.item, l.quantity, l.remaining, l.unit_price, l.lot_price, l.commission_bps, l.item_bytes
         FROM market_listings l
         WHERE l.status='active' AND l.remaining > 0
         AND position(lower($1) in lower(coalesce(item->>'display_name','') || ' ' || replace(item->>'key','_',' ') || ' ' || (item->>'key') || ' ' || username))>0
         ORDER BY l.created_at DESC, l.id DESC
         LIMIT $2 OFFSET $3"
    )
    .bind(query_str)
    .bind(page_size)
    .bind(offset)
    .fetch_all(&pool)
    .await
    .map_err(|e| market_db(e))?;

    let buyer_lower = body.buyer_uuid.as_deref().map(|s| s.to_lowercase());
    let listings: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|r| {
            let remaining: i32 = r.get("remaining");
            let quantity: i32 = r.get("quantity");
            let lot: Option<i64> = r.get("lot_price");
            let seller_uuid: String = r.get("uuid");
            let is_mine = buyer_lower.as_deref() == Some(&seller_uuid);
            serde_json::json!({
                "id": r.get::<String, _>("id"),
                "seller": r.get::<String, _>("username"),
                "seller_uuid": seller_uuid,
                "item": r.get::<serde_json::Value, _>("item"),
                "item_bytes": r.get::<Option<String>, _>("item_bytes"),
                "quantity": quantity,
                "remaining": remaining,
                "unit_price": r.get::<Option<i64>, _>("unit_price"),
                "lot_price": lot.map(|p| market_lot_price(p, remaining, quantity)),
                "commission_bps": r.get::<i32, _>("commission_bps"),
                "is_mine": is_mine,
            })
        })
        .collect();

    let total_pages = if total_count == 0 {
        1
    } else {
        (total_count + page_size - 1) / page_size
    };

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(serde_json::json!({
            "listings": listings,
            "page": page,
            "page_size": page_size,
            "total_count": total_count,
            "total_pages": total_pages,
            "buyer_coins": buyer_coins,
        })),
    ))
}

#[derive(serde::Deserialize)]
pub(crate) struct InGameMarketPurchaseInput {
    pub(crate) buyer_uuid: String,
    pub(crate) listing_id: String,
    pub(crate) pricing: String,
    pub(crate) quantity: i32,
    pub(crate) expected_total: i64,
    pub(crate) expected_remaining: i32,
}

pub(crate) async fn in_game_marketplace_buy(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<InGameMarketPurchaseInput>,
) -> Result<impl IntoResponse, StatusCode> {
    require_service_token(&headers)?;
    let buyer_uuid = body.buyer_uuid.to_lowercase();
    if !is_uuid(&buyer_uuid)
        || !(1..=230).contains(&body.quantity)
        || !matches!(body.pricing.as_str(), "unit" | "lot")
        || body.expected_total <= 0
        || body.expected_total > 1_000_000_000_000
    {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    let buyer_account = sqlx::query(
        "SELECT user_id, username FROM minecraft_accounts WHERE uuid=$1 FOR UPDATE",
    )
    .bind(&buyer_uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;
    let Some(buyer_row) = buyer_account else {
        return Err(StatusCode::NOT_FOUND);
    };
    let buyer_user_id: i64 = buyer_row.get("user_id");
    let buyer_username: String = buyer_row.get("username");

    ensure_delivery_room(&mut tx, &buyer_uuid).await?;

    let listing = sqlx::query("SELECT * FROM market_listings WHERE id=$1 FOR UPDATE")
        .bind(&body.listing_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| market_db(e))?
        .ok_or(StatusCode::NOT_FOUND)?;

    if listing.get::<String, _>("status") != "active" {
        return Err(StatusCode::CONFLICT);
    }
    let seller_uuid: String = listing.get("uuid");
    let seller_user_id: i64 = listing.get("user_id");
    if seller_uuid == buyer_uuid || seller_user_id == buyer_user_id {
        return Err(StatusCode::CONFLICT);
    }

    let remaining: i32 = listing.get("remaining");
    if remaining != body.expected_remaining || body.quantity > remaining {
        return Err(StatusCode::CONFLICT);
    }

    let price: Option<i64> = if body.pricing == "unit" {
        listing
            .get::<Option<i64>, _>("unit_price")
            .map(|p| p * i64::from(body.quantity))
    } else if body.quantity == remaining {
        listing
            .get::<Option<i64>, _>("lot_price")
            .map(|p| market_lot_price(p, remaining, listing.get("quantity")))
    } else {
        None
    };
    let total = price.ok_or(StatusCode::BAD_REQUEST)?;
    if total != body.expected_total {
        return Err(StatusCode::CONFLICT);
    }

    let fee_bps = i64::from(listing.get::<i32, _>("commission_bps"));
    let gross: i64 = listing.get("gross_sold");
    let commission = market_commission(gross, total, fee_bps);
    let bytes: String = listing
        .get::<Option<String>, _>("item_bytes")
        .ok_or(StatusCode::CONFLICT)?;

    sqlx::query("INSERT INTO player_stats(uuid,username) SELECT * FROM unnest($1::text[],$2::text[]) AS w(uuid,username) ORDER BY uuid ON CONFLICT(uuid) DO NOTHING")
        .bind(vec![&buyer_uuid, &seller_uuid])
        .bind(vec![buyer_username.clone(), listing.get::<String, _>("username")])
        .execute(&mut *tx).await.map_err(|e| market_db(e))?;
    sqlx::query("SELECT uuid FROM player_stats WHERE uuid=ANY($1::text[]) ORDER BY uuid FOR UPDATE")
        .bind(vec![&buyer_uuid, &seller_uuid])
        .fetch_all(&mut *tx).await.map_err(|e| market_db(e))?;

    let order_id = new_session_token()?;
    coin_reason(&mut tx, "market_purchase", &order_id).await?;
    let charged = sqlx::query("UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1 AND coins >= $2")
        .bind(&buyer_uuid)
        .bind(total)
        .execute(&mut *tx)
        .await
        .map_err(|e| market_db(e))?
        .rows_affected();
    if charged == 0 {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }

    coin_reason(&mut tx, "market_sale", &order_id).await?;
    let paid = sqlx::query("UPDATE player_stats SET coins=coins+$2 WHERE uuid=$1 AND coins <= 9223372036854775807-$2")
        .bind(&seller_uuid)
        .bind(total)
        .execute(&mut *tx)
        .await
        .map_err(|e| market_db(e))?
        .rows_affected();
    if paid == 0 {
        return Err(StatusCode::CONFLICT);
    }

    if commission > 0 {
        coin_reason(&mut tx, "market_commission", &order_id).await?;
        sqlx::query("UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1")
            .bind(&seller_uuid)
            .bind(commission)
            .execute(&mut *tx)
            .await
            .map_err(|e| market_db(e))?;
    }

    sqlx::query("UPDATE market_listings SET gross_sold=gross_sold+$2,fee_paid=fee_paid+$3 WHERE id=$1")
        .bind(&body.listing_id)
        .bind(total)
        .bind(commission)
        .execute(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;
    sqlx::query("UPDATE market_listings SET remaining=remaining-$2,status=CASE WHEN remaining=$2 THEN 'closed' ELSE 'active' END WHERE id=$1")
        .bind(&body.listing_id)
        .bind(body.quantity)
        .execute(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;

    let hash = hash_token(&format!("{}:{order_id}", body.listing_id));
    sqlx::query("INSERT INTO market_orders(id,user_id,payload_hash,listing_id,buyer_uuid,quantity,total,commission) VALUES($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(&order_id)
        .bind(buyer_user_id)
        .bind(hash)
        .bind(&body.listing_id)
        .bind(&buyer_uuid)
        .bind(body.quantity)
        .bind(total)
        .bind(commission)
        .execute(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;

    let task_id = new_session_token()?;
    queue_delivery(&mut tx, &task_id, Some(&body.listing_id), &buyer_uuid, &buyer_username, body.quantity, Parcel::Bytes(bytes)).await?;

    let remaining_coins: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid=$1")
        .bind(&buyer_uuid)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;

    tx.commit().await.map_err(|e| market_db(e))?;

    let seller_loc = user_locale_or_ru(&pool, seller_user_id).await;
    let (title, msg) = if seller_loc == "en" {
        (
            "Marketplace item sold",
            format!("{buyer_username} bought {}x for {total} coins.", body.quantity),
        )
    } else {
        (
            "Лот на Маркетплейсе продан",
            format!("{buyer_username} купил(а) {} шт. за {total} монет.", body.quantity),
        )
    };
    insert_user_notification(&pool, seller_user_id, "market", title, &msg, Some("market")).await;

    Ok((
        StatusCode::ACCEPTED,
        Json(serde_json::json!({
            "task_id": task_id,
            "quantity": body.quantity,
            "total": total,
            "remaining_coins": remaining_coins,
        })),
    ))
}

#[derive(serde::Deserialize)]
pub(crate) struct InGameMarketCancelInput {
    pub(crate) uuid: String,
    pub(crate) listing_id: String,
}

pub(crate) async fn in_game_marketplace_cancel(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<InGameMarketCancelInput>,
) -> Result<impl IntoResponse, StatusCode> {
    require_service_token(&headers)?;
    let uuid = body.uuid.to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    let listing = sqlx::query(
        "SELECT item_bytes, username, remaining, status FROM market_listings WHERE id=$1 AND uuid=$2 FOR UPDATE",
    )
    .bind(&body.listing_id)
    .bind(&uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?
    .ok_or(StatusCode::NOT_FOUND)?;

    if listing.get::<String, _>("status") != "active" {
        return Err(StatusCode::CONFLICT);
    }
    let returning: i32 = listing.get("remaining");
    if returning <= 0 {
        return Err(StatusCode::CONFLICT);
    }

    ensure_delivery_room(&mut tx, &uuid).await?;

    sqlx::query("UPDATE market_listings SET remaining=0, status='closed' WHERE id=$1")
        .bind(&body.listing_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;

    let task_id = new_session_token()?;
    let bytes = listing.get::<Option<String>, _>("item_bytes").ok_or(StatusCode::CONFLICT)?;
    queue_delivery(&mut tx, &task_id, Some(&body.listing_id), &uuid, &listing.get::<String, _>("username"), returning, Parcel::Bytes(bytes)).await?;

    tx.commit().await.map_err(|e| market_db(e))?;
    Ok((
        StatusCode::ACCEPTED,
        Json(serde_json::json!({
            "task_id": task_id,
            "status": "cancelled",
            "quantity": returning,
        })),
    ))
}


#[derive(serde::Deserialize, Default)]
pub(crate) struct MarketQuery {
    #[serde(default)]
    pub(crate) mine: bool,
    #[serde(default)]
    pub(crate) q: String,
    pub(crate) cursor: Option<String>,
    #[serde(default)]
    pub(crate) category: MarketCategory,
    #[serde(default)]
    pub(crate) sort: MarketSort,
}

#[derive(Clone, Copy, Default, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MarketCategory {
    #[default]
    All,
    Fuel,
    Tools,
    Armor,
    Blocks,
    Other,
}

#[derive(Clone, Copy, Default, PartialEq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MarketSort {
    #[default]
    Newest,
    PriceAsc,
    PriceDesc,
}

impl MarketCategory {
    pub(crate) fn key(self) -> Option<&'static str> {
        Some(match self {
            Self::All => return None,
            Self::Fuel => "fuel",
            Self::Tools => "tools",
            Self::Armor => "armor",
            Self::Blocks => "blocks",
            Self::Other => "other",
        })
    }
}

/// The market category of listing `l`. The realm's own items (cores, fuel, raid charges)
/// are ordinary Minecraft items with a custom name, so the name is checked first.
pub(crate) const MARKET_CATEGORY_SQL: &str = r"CASE
    WHEN lower(l.item->>'display_name') ~ 'protection core|ember shard|cobalt crystal|crimson core|astral void crystal|tier [1-4] fuel|raid tnt|breach charge|ядро привата|угольный осколок|кобальтовый кристалл|багровое ядро|кристалл пустоты|топливо [1-4] ур|рейдовый динамит|пробивной заряд'
        OR l.item->>'key' IN ('minecraft:lodestone','minecraft:echo_shard','minecraft:prismarine_crystals','minecraft:tnt') THEN 'fuel'
    WHEN l.item->>'key' ~ '_(sword|pickaxe|axe|shovel|hoe)$'
        OR l.item->>'key' IN ('minecraft:bow','minecraft:crossbow','minecraft:trident','minecraft:mace','minecraft:fishing_rod','minecraft:shears','minecraft:flint_and_steel') THEN 'tools'
    WHEN l.item->>'key' ~ '_(helmet|chestplate|leggings|boots)$'
        OR l.item->>'key' IN ('minecraft:shield','minecraft:elytra') THEN 'armor'
    WHEN l.item->>'key' ~ '_ore|_(ingot|log|planks)$|^minecraft:raw_'
        OR l.item->>'key' IN ('minecraft:diamond','minecraft:emerald','minecraft:coal','minecraft:charcoal','minecraft:redstone','minecraft:lapis_lazuli','minecraft:quartz','minecraft:amethyst_shard','minecraft:obsidian','minecraft:crying_obsidian','minecraft:stone','minecraft:cobblestone','minecraft:deepslate','minecraft:netherite_scrap','minecraft:ancient_debris') THEN 'blocks'
    ELSE 'other' END";

/// The price a buyer sees first: per item, else for the whole remaining lot. Must match
/// `market_lot_price`.
pub(crate) const MARKET_PRICE_SQL: &str =
    "coalesce(l.unit_price, (l.lot_price * l.remaining + l.quantity - 1) / l.quantity)";

/// Price pages continue from "price:id". The price is part of the cursor because a
/// listing's lot price drops as parts of it sell, which would repeat or skip others.
pub(crate) fn market_price_cursor(cursor: &str) -> Option<(i64, &str)> {
    let (price, id) = cursor.split_once(':')?;
    Some((price.parse().ok()?, id))
}

pub(crate) async fn marketplace(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<MarketQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    // No raw NBT, private inventory, UUID, or website identity is shared with buyers.
    if query.q.len() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let by_price = query.sort != MarketSort::Newest;
    let (cursor_price, cursor_id) = match query.cursor.as_deref() {
        None => (None, None),
        Some(cursor) if by_price => {
            let (price, id) = market_price_cursor(cursor).ok_or(StatusCode::BAD_REQUEST)?;
            (Some(price), Some(id))
        }
        Some(cursor) => (None, Some(cursor)),
    };
    let (after, order) = match query.sort {
        MarketSort::Newest => ("(l.created_at,l.id)<(SELECT created_at,id FROM market_listings WHERE id=$4) AND $6::bigint IS NULL", "l.created_at DESC,l.id DESC"),
        MarketSort::PriceAsc => ("(p.price,l.id)>($6,$4)", "p.price,l.id"),
        MarketSort::PriceDesc => ("(p.price,l.id)<($6,$4)", "p.price DESC,l.id DESC"),
    };
    // Only constants are formatted in; everything the visitor sent is bound.
    let mut rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT l.id,l.user_id,l.username,l.item,l.quantity,l.remaining,l.unit_price,l.lot_price,l.commission_bps,l.gross_sold,l.fee_paid,l.status,p.price,i.data_url AS icon
        FROM market_listings l CROSS JOIN LATERAL (SELECT {MARKET_PRICE_SQL} AS price) p LEFT JOIN item_icons i ON i.key=l.item->>'key'
        WHERE (CASE WHEN $2 THEN l.user_id=$1 ELSE l.status='active' AND l.remaining>0 END)
        AND position(lower($3) in lower(coalesce(l.item->>'display_name','') || ' ' || replace(l.item->>'key','_',' ') || ' ' || (l.item->>'key') || ' ' || l.username))>0
        AND ($5::text IS NULL OR {MARKET_CATEGORY_SQL}=$5)
        AND ($4::text IS NULL OR ({after}))
        ORDER BY {order} LIMIT 51")))
        .bind(user_id).bind(query.mine).bind(query.q.trim()).bind(cursor_id).bind(query.category.key()).bind(cursor_price)
        .fetch_all(&pool).await.map_err(|e| market_db(e))?;
    let more = rows.len() > 50;
    rows.truncate(50);
    let next_cursor = rows.last().filter(|_| more).map(|r| {
        let id: String = r.get("id");
        if by_price { format!("{}:{id}", r.get::<i64, _>("price")) } else { id }
    });
    let listings: Vec<serde_json::Value> = rows.into_iter().map(|r| {
        let remaining: i32 = r.get("remaining");
        let quantity: i32 = r.get("quantity");
        let lot: Option<i64> = r.get("lot_price");
        let mut item: serde_json::Value = r.get("item");
        item["icon"] = serde_json::json!(r.get::<Option<String>,_>("icon"));
        item["amount"] = serde_json::json!(remaining);
        item["fingerprint"] = serde_json::Value::Null;
        serde_json::json!({"id":r.get::<String,_>("id"),"seller":r.get::<String,_>("username"),
            "mine":r.get::<i64,_>("user_id")==user_id,"item":item,"quantity":quantity,"remaining":remaining,
            "unit_price":r.get::<Option<i64>,_>("unit_price"),"lot_price":lot.map(|p| market_lot_price(p,remaining,quantity)),
            "commission_bps":r.get::<i32,_>("commission_bps"),"gross_sold":r.get::<i64,_>("gross_sold"),"fee_paid":r.get::<i64,_>("fee_paid"),
            "status":r.get::<String,_>("status")})
    }).collect();
    let deliveries = sqlx::query("SELECT t.id,t.username,t.quantity,t.status,l.item FROM market_tasks t JOIN market_listings l ON l.id=t.listing_id
        JOIN minecraft_accounts a ON a.uuid=t.uuid WHERE a.user_id=$1 AND t.kind='deliver' ORDER BY t.sequence DESC LIMIT 100")
        .bind(user_id).fetch_all(&pool).await.map_err(|e| market_db(e))?;
    let deliveries: Vec<serde_json::Value> = deliveries.into_iter().map(|r| serde_json::json!({
        "id":r.get::<String,_>("id"),"username":r.get::<String,_>("username"),"quantity":r.get::<i32,_>("quantity"),
        "status":r.get::<String,_>("status"),"item":r.get::<serde_json::Value,_>("item")
    })).collect();
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(
            serde_json::json!({"listings":listings,"deliveries":deliveries,"next_cursor":next_cursor,"commission_bps":economy_policy(&pool).await?.commission_bps}),
        ),
    ))
}

#[derive(serde::Deserialize)]
pub(crate) struct MarketAnalyticsQuery {
    #[serde(default)]
    pub(crate) period: Option<String>,
    #[serde(default)]
    pub(crate) item_key: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct MarketAnalyticsSummary {
    pub(crate) purchases_count: i64,
    pub(crate) total_spent: i64,
    pub(crate) sales_count: i64,
    pub(crate) total_earned: i64,
    pub(crate) total_commission: i64,
    pub(crate) net_earned: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct MarketTradeEntry {
    pub(crate) id: String,
    pub(crate) role: String,
    pub(crate) item_key: String,
    pub(crate) display_name: Option<String>,
    pub(crate) icon: Option<String>,
    pub(crate) quantity: i32,
    pub(crate) unit_price: i64,
    pub(crate) total: i64,
    pub(crate) commission: i64,
    pub(crate) counterparty: String,
    pub(crate) created_at: String,
}

#[derive(serde::Serialize)]
pub(crate) struct MarketTopItem {
    pub(crate) item_key: String,
    pub(crate) display_name: Option<String>,
    pub(crate) icon: Option<String>,
    pub(crate) trades_count: i64,
    pub(crate) total_quantity: i64,
    pub(crate) total_volume: i64,
    pub(crate) avg_unit_price: i64,
    pub(crate) min_unit_price: i64,
    pub(crate) max_unit_price: i64,
    pub(crate) active_listings_count: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct MarketPricePoint {
    pub(crate) day: String,
    pub(crate) avg_unit_price: i64,
    pub(crate) volume: i64,
    pub(crate) trades: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct MarketAnalyticsResponse {
    pub(crate) period: &'static str,
    pub(crate) summary: MarketAnalyticsSummary,
    pub(crate) trades: Vec<MarketTradeEntry>,
    pub(crate) top_items: Vec<MarketTopItem>,
    pub(crate) selected_item_key: Option<String>,
    pub(crate) price_series: Vec<MarketPricePoint>,
}

pub(crate) async fn marketplace_analytics(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<MarketAnalyticsQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    let period_days: Option<i32> = match query.period.as_deref().unwrap_or("30d").trim() {
        "7d" => Some(7),
        "30d" => Some(30),
        "all" => None,
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    let period_str: &'static str = match period_days {
        Some(7) => "7d",
        Some(30) => "30d",
        _ => "all",
    };

    let requested_item = query
        .item_key
        .as_deref()
        .map(str::trim)
        .filter(|key| !key.is_empty());
    if let Some(key) = requested_item
        && key.len() > 128
    {
        return Err(StatusCode::BAD_REQUEST);
    }

    let summary_row = sqlx::query(
        "SELECT
            COUNT(*) FILTER (WHERE o.user_id = $1)::bigint AS purchases_count,
            COALESCE(SUM(o.total) FILTER (WHERE o.user_id = $1), 0)::bigint AS total_spent,
            COUNT(*) FILTER (WHERE l.user_id = $1)::bigint AS sales_count,
            COALESCE(SUM(o.total) FILTER (WHERE l.user_id = $1), 0)::bigint AS total_earned,
            COALESCE(SUM(o.commission) FILTER (WHERE l.user_id = $1), 0)::bigint AS total_commission
         FROM market_orders o
         JOIN market_listings l ON l.id = o.listing_id
         WHERE (o.user_id = $1 OR l.user_id = $1)
           AND ($2::int IS NULL OR o.created_at >= now() - make_interval(days => $2::int))",
    )
    .bind(user_id)
    .bind(period_days)
    .fetch_one(&pool)
    .await
    .map_err(|e| market_db(e))?;

    let total_earned: i64 = summary_row.get("total_earned");
    let total_commission: i64 = summary_row.get("total_commission");
    let summary = MarketAnalyticsSummary {
        purchases_count: summary_row.get("purchases_count"),
        total_spent: summary_row.get("total_spent"),
        sales_count: summary_row.get("sales_count"),
        total_earned,
        total_commission,
        net_earned: total_earned.saturating_sub(total_commission),
    };

    let trade_rows = sqlx::query(
        "SELECT
            o.id,
            CASE WHEN l.user_id = $1 AND o.user_id <> $1 THEN 'sell' ELSE 'buy' END AS role,
            COALESCE(l.item->>'key', 'minecraft:air') AS item_key,
            NULLIF(l.item->>'display_name', '') AS display_name,
            i.data_url AS icon,
            o.quantity,
            (o.total / GREATEST(o.quantity, 1))::bigint AS unit_price,
            o.total,
            o.commission,
            CASE
                WHEN l.user_id = $1 AND o.user_id <> $1 THEN COALESCE(ma.username, ps.username, o.buyer_uuid)
                ELSE l.username
            END AS counterparty,
            o.created_at::text AS created_at
         FROM market_orders o
         JOIN market_listings l ON l.id = o.listing_id
         LEFT JOIN item_icons i ON i.key = l.item->>'key'
         LEFT JOIN minecraft_accounts ma ON ma.uuid = o.buyer_uuid
         LEFT JOIN player_stats ps ON ps.uuid = o.buyer_uuid
         WHERE (o.user_id = $1 OR l.user_id = $1)
           AND ($2::int IS NULL OR o.created_at >= now() - make_interval(days => $2::int))
         ORDER BY o.created_at DESC, o.id DESC
         LIMIT 50",
    )
    .bind(user_id)
    .bind(period_days)
    .fetch_all(&pool)
    .await
    .map_err(|e| market_db(e))?;

    let trades: Vec<MarketTradeEntry> = trade_rows
        .into_iter()
        .map(|row| MarketTradeEntry {
            id: row.get("id"),
            role: row.get("role"),
            item_key: row.get("item_key"),
            display_name: row.get("display_name"),
            icon: row.get("icon"),
            quantity: row.get("quantity"),
            unit_price: row.get("unit_price"),
            total: row.get("total"),
            commission: row.get("commission"),
            counterparty: row.get("counterparty"),
            created_at: row.get("created_at"),
        })
        .collect();

    let top_rows = sqlx::query(
        "WITH active_counts AS (
            SELECT l2.item->>'key' AS item_key, COUNT(*)::bigint AS active_listings_count
            FROM market_listings l2
            WHERE l2.status = 'active' AND l2.remaining > 0
            GROUP BY l2.item->>'key'
         )
         SELECT
            l.item->>'key' AS item_key,
            MAX(NULLIF(l.item->>'display_name', '')) AS display_name,
            MAX(i.data_url) AS icon,
            COUNT(*)::bigint AS trades_count,
            COALESCE(SUM(o.quantity), 0)::bigint AS total_quantity,
            COALESCE(SUM(o.total), 0)::bigint AS total_volume,
            ROUND(COALESCE(SUM(o.total)::numeric / NULLIF(SUM(o.quantity), 0), 0))::bigint AS avg_unit_price,
            COALESCE(MIN((o.total / GREATEST(o.quantity, 1))), 0)::bigint AS min_unit_price,
            COALESCE(MAX((o.total / GREATEST(o.quantity, 1))), 0)::bigint AS max_unit_price,
            COALESCE(MAX(ac.active_listings_count), 0)::bigint AS active_listings_count
         FROM market_orders o
         JOIN market_listings l ON l.id = o.listing_id
         LEFT JOIN item_icons i ON i.key = l.item->>'key'
         LEFT JOIN active_counts ac ON ac.item_key = l.item->>'key'
         WHERE ($1::int IS NULL OR o.created_at >= now() - make_interval(days => $1::int))
           AND COALESCE(l.item->>'key', '') <> ''
         GROUP BY l.item->>'key'
         ORDER BY total_volume DESC, trades_count DESC, item_key ASC
         LIMIT 12",
    )
    .bind(period_days)
    .fetch_all(&pool)
    .await
    .map_err(|e| market_db(e))?;

    let top_items: Vec<MarketTopItem> = top_rows
        .into_iter()
        .map(|row| MarketTopItem {
            item_key: row.get("item_key"),
            display_name: row.get("display_name"),
            icon: row.get("icon"),
            trades_count: row.get("trades_count"),
            total_quantity: row.get("total_quantity"),
            total_volume: row.get("total_volume"),
            avg_unit_price: row.get("avg_unit_price"),
            min_unit_price: row.get("min_unit_price"),
            max_unit_price: row.get("max_unit_price"),
            active_listings_count: row.get("active_listings_count"),
        })
        .collect();

    let selected_item_key = requested_item
        .map(str::to_owned)
        .or_else(|| top_items.first().map(|item| item.item_key.clone()));

    let price_series = if let Some(ref item_key) = selected_item_key {
        let series_rows = sqlx::query(
            "SELECT
                to_char(date_trunc('day', o.created_at), 'YYYY-MM-DD') AS day,
                ROUND(COALESCE(SUM(o.total)::numeric / NULLIF(SUM(o.quantity), 0), 0))::bigint AS avg_unit_price,
                COALESCE(SUM(o.total), 0)::bigint AS volume,
                COUNT(*)::bigint AS trades
             FROM market_orders o
             JOIN market_listings l ON l.id = o.listing_id
             WHERE l.item->>'key' = $1
               AND ($2::int IS NULL OR o.created_at >= now() - make_interval(days => $2::int))
             GROUP BY date_trunc('day', o.created_at)
             ORDER BY date_trunc('day', o.created_at) ASC
             LIMIT 90",
        )
        .bind(item_key)
        .bind(period_days)
        .fetch_all(&pool)
        .await
        .map_err(|e| market_db(e))?;

        series_rows
            .into_iter()
            .map(|row| MarketPricePoint {
                day: row.get("day"),
                avg_unit_price: row.get("avg_unit_price"),
                volume: row.get("volume"),
                trades: row.get("trades"),
            })
            .collect()
    } else {
        Vec::new()
    };

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(MarketAnalyticsResponse {
            period: period_str,
            summary,
            trades,
            top_items,
            selected_item_key,
            price_series,
        }),
    ))
}

#[derive(serde::Deserialize, serde::Serialize)]
pub(crate) struct MarketPurchase {
    pub(crate) request_id: String,
    pub(crate) buyer_uuid: String,
    pub(crate) quantity: i32,
    pub(crate) pricing: String,
    pub(crate) expected_total: i64,
    pub(crate) expected_remaining: i32,
}
pub(crate) async fn buy_market_listing(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<MarketPurchase>,
) -> Result<StatusCode, StatusCode> {
    market_header(&headers)?;
    if !is_uuid(&body.buyer_uuid)
        || !is_uuid(&body.request_id)
        || !(1..=230).contains(&body.quantity)
        || !matches!(body.pricing.as_str(), "unit" | "lot")
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let hash = hash_token(&format!(
        "{id}:{}",
        serde_json::to_string(&body).map_err(|_| StatusCode::BAD_REQUEST)?
    ));
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    // Lock ownership before escrow and balances. The sorted wallet locks also
    // serialize opposing trades without a buyer/seller deadlock.
    let username: Option<String> = sqlx::query_scalar(
        "SELECT username FROM minecraft_accounts WHERE uuid=$1 AND user_id=$2 FOR UPDATE",
    )
    .bind(&body.buyer_uuid)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;
    let username = username.ok_or(StatusCode::NOT_FOUND)?;
    let prior = sqlx::query("SELECT user_id,payload_hash FROM market_orders WHERE id=$1")
        .bind(&body.request_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;
    if let Some(prior) = prior {
        return if prior.get::<i64, _>("user_id") == user_id
            && prior.get::<String, _>("payload_hash") == hash
        {
            Ok(StatusCode::ACCEPTED)
        } else {
            Err(StatusCode::CONFLICT)
        };
    }
    ensure_delivery_room(&mut tx, &body.buyer_uuid).await?;
    let listing = sqlx::query("SELECT * FROM market_listings WHERE id=$1 FOR UPDATE")
        .bind(&id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| market_db(e))?
        .ok_or(StatusCode::NOT_FOUND)?;
    let seller_user_id: i64 = listing.get("user_id");
    if seller_user_id == user_id || listing.get::<String, _>("status") != "active"
    {
        return Err(StatusCode::CONFLICT);
    }
    let remaining: i32 = listing.get("remaining");
    if remaining != body.expected_remaining || body.quantity > remaining {
        return Err(StatusCode::CONFLICT);
    }
    let price: Option<i64> = if body.pricing == "unit" {
        listing
            .get::<Option<i64>, _>("unit_price")
            .map(|p| p * i64::from(body.quantity))
    } else if body.quantity == remaining {
        listing
            .get::<Option<i64>, _>("lot_price")
            .map(|p| market_lot_price(p, remaining, listing.get("quantity")))
    } else {
        None
    };
    let total = price.ok_or(StatusCode::BAD_REQUEST)?;
    if total != body.expected_total {
        return Err(StatusCode::CONFLICT);
    }
    let fee_bps = i64::from(listing.get::<i32, _>("commission_bps"));
    let gross: i64 = listing.get("gross_sold");
    let commission = market_commission(gross, total, fee_bps);
    let seller: String = listing.get("uuid");
    // An active listing always has a saved lossless item. Delivery stays durable
    // even when the recipient is offline or has no empty storage slot.
    let bytes: String = listing
        .get::<Option<String>, _>("item_bytes")
        .ok_or(StatusCode::CONFLICT)?;
    sqlx::query("INSERT INTO player_stats(uuid,username) SELECT * FROM unnest($1::text[],$2::text[]) AS w(uuid,username) ORDER BY uuid ON CONFLICT(uuid) DO NOTHING")
        .bind(vec![&body.buyer_uuid,&seller]).bind(vec![username.clone(),listing.get::<String,_>("username")])
        .execute(&mut *tx).await.map_err(|e| market_db(e))?;
    sqlx::query(
        "SELECT uuid FROM player_stats WHERE uuid=ANY($1::text[]) ORDER BY uuid FOR UPDATE",
    )
    .bind(vec![&body.buyer_uuid, &seller])
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;
    coin_reason(&mut tx, "market_purchase", &body.request_id).await?;
    let charged =
        sqlx::query("UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1 AND coins >= $2")
            .bind(&body.buyer_uuid)
            .bind(total)
            .execute(&mut *tx)
            .await
            .map_err(|e| market_db(e))?
            .rows_affected();
    if charged == 0 {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    coin_reason(&mut tx, "market_sale", &body.request_id).await?;
    let paid = sqlx::query(
        "UPDATE player_stats SET coins=coins+$2 WHERE uuid=$1 AND coins <= 9223372036854775807-$2",
    )
    .bind(&seller)
    .bind(total)
    .execute(&mut *tx)
    .await
    .map_err(|e| market_db(e))?
    .rows_affected();
    if paid == 0 {
        return Err(StatusCode::CONFLICT);
    }
    // Record fee separately from the gross seller credit for explicit accounting.
    if commission > 0 {
        coin_reason(&mut tx, "market_commission", &body.request_id).await?;
        sqlx::query("UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1")
            .bind(&seller)
            .bind(commission)
            .execute(&mut *tx)
            .await
            .map_err(|e| market_db(e))?;
    }
    sqlx::query(
        "UPDATE market_listings SET gross_sold=gross_sold+$2,fee_paid=fee_paid+$3 WHERE id=$1",
    )
    .bind(&id)
    .bind(total)
    .bind(commission)
    .execute(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;
    sqlx::query("UPDATE market_listings SET remaining=remaining-$2,status=CASE WHEN remaining=$2 THEN 'closed' ELSE 'active' END WHERE id=$1")
        .bind(&id).bind(body.quantity).execute(&mut *tx).await.map_err(|e| market_db(e))?;
    sqlx::query("INSERT INTO market_orders(id,user_id,payload_hash,listing_id,buyer_uuid,quantity,total,commission) VALUES($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(&body.request_id).bind(user_id).bind(hash).bind(&id).bind(&body.buyer_uuid).bind(body.quantity).bind(total).bind(commission)
        .execute(&mut *tx).await.map_err(|e| if e.as_database_error().is_some_and(|db| db.is_unique_violation()) { StatusCode::CONFLICT } else { market_db(e) })?;
    queue_delivery(&mut tx, &new_session_token()?, Some(&id), &body.buyer_uuid, &username, body.quantity, Parcel::Bytes(bytes)).await?;
    tx.commit().await.map_err(|e| market_db(e))?;

    let seller_loc = user_locale_or_ru(&pool, seller_user_id).await;
    let (title, msg) = if seller_loc == "en" {
        (
            "Marketplace item sold",
            format!("{username} bought {}x for {total} coins.", body.quantity),
        )
    } else {
        (
            "Лот на Маркетплейсе продан",
            format!("{username} купил(а) {} шт. за {total} монет.", body.quantity),
        )
    };
    insert_user_notification(&pool, seller_user_id, "market", title, &msg, Some("market")).await;

    Ok(StatusCode::ACCEPTED)
}

pub(crate) async fn cancel_market_listing(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<StatusCode, StatusCode> {
    market_header(&headers)?;
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    // Same lock order as posting and buying, and unlink must wait for this lock.
    let uuid: Option<String> =
        sqlx::query_scalar("SELECT uuid FROM market_listings WHERE id=$1 AND user_id=$2")
            .bind(&id)
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| market_db(e))?;
    let uuid = uuid.ok_or(StatusCode::NOT_FOUND)?;
    sqlx::query("SELECT uuid FROM minecraft_accounts WHERE uuid=$1 AND user_id=$2 FOR UPDATE")
        .bind(&uuid)
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| market_db(e))?
        .ok_or(StatusCode::NOT_FOUND)?;
    let row = sqlx::query("SELECT item_bytes,username,remaining AS returning_quantity FROM market_listings WHERE id=$1 AND user_id=$2 AND status='active' FOR UPDATE")
        .bind(&id).bind(user_id).fetch_optional(&mut *tx).await.map_err(|e| market_db(e))?.ok_or(StatusCode::CONFLICT)?;
    ensure_delivery_room(&mut tx, &uuid).await?;
    sqlx::query("UPDATE market_listings SET remaining=0,status='closed' WHERE id=$1")
        .bind(&id)
        .execute(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;
    let bytes = row.get::<Option<String>, _>("item_bytes").ok_or(StatusCode::CONFLICT)?;
    queue_delivery(&mut tx, &new_session_token()?, Some(&id), &uuid, &row.get::<String, _>("username"), row.get("returning_quantity"), Parcel::Bytes(bytes)).await?;
    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(StatusCode::ACCEPTED)
}

/// What a delivery consists of.
pub(crate) enum Parcel {
    /// An item the panel holds, exactly as the game server once serialized it.
    Bytes(String),
    /// An item only the game server can build, with whatever it needs to know.
    Spec(serde_json::Value),
}

/// The one way anything reaches a player's inventory: purchases, fuel, mail and market
/// goods all wait here. The game server writes the item and the receipt for `id` into the
/// player's save together, so a lost answer, a crash or a full inventory can neither lose
/// nor repeat it. Call it in the transaction that takes the coins, the fuel or the parcel.
pub(crate) async fn queue_delivery(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: &str,
    listing_id: Option<&str>,
    uuid: &str,
    username: &str,
    quantity: i32,
    parcel: Parcel,
) -> Result<(), StatusCode> {
    let (bytes, spec) = match parcel {
        Parcel::Bytes(bytes) => (Some(bytes), None),
        Parcel::Spec(spec) => (None, Some(spec)),
    };
    sqlx::query("INSERT INTO market_tasks(id,listing_id,uuid,username,kind,quantity,item_bytes,spec)
        VALUES($1,$2,$3,$4,'deliver',$5,$6,$7) ON CONFLICT (id) DO NOTHING")
        .bind(id).bind(listing_id).bind(uuid).bind(username).bind(quantity).bind(bytes).bind(spec)
        .execute(&mut **tx).await.map_err(|e| market_db(e))?;
    Ok(())
}

/// Refuses to sell more to someone whose earlier deliveries still wait for space.
pub(crate) async fn ensure_delivery_room(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, uuid: &str) -> Result<(), StatusCode> {
    let waiting: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM market_tasks WHERE uuid=$1 AND kind='deliver' AND status='pending'",
    )
    .bind(uuid)
    .fetch_one(&mut **tx)
    .await
    .map_err(|e| market_db(e))?;
    if waiting >= MARKET_MAX_PENDING_DELIVERIES { Err(StatusCode::TOO_MANY_REQUESTS) } else { Ok(()) }
}

pub(crate) async fn sync_market_tasks(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<impl IntoResponse, StatusCode> {
    require_service_token(&headers)?;
    // A player who is waiting for something asks for their own queue only.
    let only: Option<String> = serde_json::from_slice::<serde_json::Value>(&body).ok()
        .and_then(|body| body["uuid"].as_str().map(str::to_lowercase));
    // Rotate between players even when an old delivery is waiting for space.
    // Within each player's queue, only the oldest unacknowledged task is eligible.
    let rows = sqlx::query("WITH candidates AS (
        SELECT sequence FROM (SELECT DISTINCT ON(uuid) sequence,last_checked_at
            FROM market_tasks WHERE status='pending' AND ($1::text IS NULL OR uuid=$1) ORDER BY uuid,sequence) heads
        ORDER BY last_checked_at NULLS FIRST,sequence LIMIT 25)
        UPDATE market_tasks t SET last_checked_at=clock_timestamp() FROM candidates c
        WHERE t.sequence=c.sequence RETURNING t.*")
        .bind(only)
        .fetch_all(&pool).await.map_err(|e| market_db(e))?;
    let tasks: Vec<serde_json::Value> = rows.into_iter().map(|r| serde_json::json!({
        "id":r.get::<String,_>("id"),"uuid":r.get::<String,_>("uuid"),"username":r.get::<String,_>("username"),
        "kind":r.get::<String,_>("kind"),"quantity":r.get::<i32,_>("quantity"),"slot":r.get::<Option<i32>,_>("slot"),
        "fingerprint":r.get::<Option<String>,_>("fingerprint"),"item_bytes":r.get::<Option<String>,_>("item_bytes"),
        "spec":r.get::<Option<serde_json::Value>,_>("spec")
    })).collect();
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(tasks)))
}
#[derive(serde::Deserialize)]
pub(crate) struct MarketTaskResult {
    pub(crate) id: String,
    pub(crate) uuid: String,
    pub(crate) status: String,
    pub(crate) item_bytes: Option<String>,
    pub(crate) slots: Vec<Option<InventorySlotReport>>,
}
pub(crate) async fn complete_market_task(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<MarketTaskResult>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid)
        || !valid_item_fingerprint(&body.id)
        || !matches!(body.status.as_str(), "done" | "conflict")
        || body.slots.len() != 41
        || !body.slots.iter().flatten().all(valid_inventory_slot)
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    let row = sqlx::query("SELECT * FROM market_tasks WHERE id=$1 AND uuid=$2 FOR UPDATE")
        .bind(&body.id)
        .bind(&body.uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| market_db(e))?
        .ok_or(StatusCode::NOT_FOUND)?;
    if row.get::<String, _>("status") != "pending" {
        return Ok(StatusCode::OK);
    }
    // A server must never skip an unacknowledged receipt for the same player.
    let first: String = sqlx::query_scalar(
        "SELECT id FROM market_tasks WHERE uuid=$1 AND status='pending' ORDER BY sequence LIMIT 1",
    )
    .bind(&body.uuid)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;
    if first != body.id {
        return Err(StatusCode::CONFLICT);
    }
    if row.get::<String, _>("kind") == "withdraw" {
        if body.status == "done" {
            use base64::Engine;
            let bytes = body.item_bytes.as_deref().ok_or(StatusCode::BAD_REQUEST)?;
            if bytes.len() > 1_400_000
                || base64::engine::general_purpose::STANDARD
                    .decode(bytes)
                    .is_err()
                || bytes.is_empty()
            {
                return Err(StatusCode::BAD_REQUEST);
            }
            sqlx::query("UPDATE market_listings SET status='active',item_bytes=$2 WHERE id=$1 AND status='pending'")
                .bind(row.get::<String,_>("listing_id")).bind(bytes).execute(&mut *tx).await.map_err(|e| market_db(e))?;
        } else {
            sqlx::query("UPDATE market_listings SET status='conflict',remaining=0 WHERE id=$1 AND status='pending'")
                .bind(row.get::<String,_>("listing_id")).execute(&mut *tx).await.map_err(|e| market_db(e))?;
        }
    } else if body.status != "done" {
        return Err(StatusCode::BAD_REQUEST);
    }
    sqlx::query("UPDATE market_tasks SET status=$2 WHERE id=$1")
        .bind(body.id)
        .bind(body.status)
        .execute(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;
    sqlx::query("UPDATE player_inventory SET slots=$2,updated_at=now() WHERE uuid=$1")
        .bind(body.uuid)
        .bind(serde_json::to_value(body.slots).map_err(|_| StatusCode::BAD_REQUEST)?)
        .execute(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;
    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(StatusCode::OK)
}
