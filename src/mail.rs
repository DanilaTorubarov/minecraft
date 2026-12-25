//! Offline mail, parcels and territory alerts.

use crate::*;

#[derive(serde::Deserialize)]
pub(crate) struct SendParcelInput {
    pub(crate) sender_uuid: String,
    pub(crate) recipient_username: String,
    #[serde(default)]
    pub(crate) coins: i64,
    pub(crate) slot: Option<usize>,
    pub(crate) fingerprint: Option<String>,
    pub(crate) quantity: Option<i32>,
    #[serde(default)]
    pub(crate) message: String,
}

#[derive(serde::Serialize)]
pub(crate) struct ParcelView {
    pub(crate) id: String,
    pub(crate) sender_uuid: String,
    pub(crate) sender_username: String,
    pub(crate) recipient_uuid: String,
    pub(crate) recipient_username: String,
    pub(crate) coins: i64,
    pub(crate) item: Option<serde_json::Value>,
    pub(crate) quantity: i32,
    pub(crate) message: String,
    pub(crate) status: String,
    pub(crate) source: String,
    pub(crate) created_at: String,
    pub(crate) claimed_at: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct ParcelsResponse {
    pub(crate) received: Vec<ParcelView>,
    pub(crate) sent: Vec<ParcelView>,
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalMailPendingRequest {
    pub(crate) uuid: String,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalMailParcelItem {
    pub(crate) id: String,
    pub(crate) sender_username: String,
    pub(crate) message: Option<String>,
    pub(crate) quantity: i32,
    pub(crate) coins: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalMailPendingResponse {
    pub(crate) has_pending: bool,
    pub(crate) count: usize,
    pub(crate) senders: Vec<String>,
    pub(crate) parcels: Vec<InternalMailParcelItem>,
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalMailClaimRequest {
    pub(crate) uuid: String,
    #[serde(default)]
    pub(crate) parcel_id: Option<String>,
    /// Set by plugins that can turn a staff item description into real stacks and
    /// hand them back through `/internal/mail/pack`. Older jars simply leave
    /// those parcels pending instead of receiving items outside the queue.
    #[serde(default)]
    pub(crate) can_pack: bool,
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalMailPackRequest {
    pub(crate) uuid: String,
    pub(crate) parcel_id: String,
    pub(crate) stacks: Vec<InternalMailPackStack>,
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalMailPackStack {
    pub(crate) item_bytes: String,
    pub(crate) quantity: i64,
    pub(crate) max_stack: i64,
}

#[derive(serde::Serialize)]
pub(crate) struct ClaimedParcelView {
    pub(crate) id: String,
    pub(crate) sender_username: String,
    pub(crate) coins: i64,
    /// The item description, only for a parcel the plugin still has to pack.
    pub(crate) item: Option<serde_json::Value>,
    pub(crate) quantity: i32,
    pub(crate) message: String,
    /// `none` (coins only), `queued` (items arrive through the delivery queue) or
    /// `pack` (not claimed yet: build the stacks and call `/internal/mail/pack`).
    pub(crate) delivery: &'static str,
}

/// A website parcel is escrowed only once the game server has taken the item out
/// of the sender's inventory and reported its bytes. Until then the sender still
/// holds it, so handing it over would duplicate it.
pub(crate) const PARCEL_IN_ESCROW: &str = "NOT (quantity > 0 AND item_bytes IS NULL AND source <> 'direct')";

/// Upper bound on the inventory slots one packed parcel may need.
pub(crate) const MAIL_PACK_MAX_STACKS: i64 = 2_000;

#[derive(serde::Deserialize, serde::Serialize)]
pub(crate) struct MarketGiftPurchaseInput {
    pub(crate) buyer_uuid: String,
    pub(crate) recipient_username: String,
    pub(crate) request_id: String,
    pub(crate) quantity: i32,
    pub(crate) pricing: String,
    pub(crate) expected_total: i64,
    pub(crate) expected_remaining: i32,
    #[serde(default)]
    pub(crate) message: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct ReportTerritoryAlertInput {
    pub(crate) uuid: String,
    pub(crate) kind: String,
    pub(crate) title: String,
    pub(crate) message: String,
    pub(crate) block_index: Option<i32>,
    pub(crate) world: Option<String>,
    pub(crate) x: Option<i32>,
    pub(crate) y: Option<i32>,
    pub(crate) z: Option<i32>,
    #[serde(default)]
    pub(crate) actor: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct TerritoryAlertView {
    pub(crate) id: String,
    pub(crate) uuid: String,
    pub(crate) kind: String,
    pub(crate) title: String,
    pub(crate) message: String,
    pub(crate) block_index: Option<i32>,
    pub(crate) world: Option<String>,
    pub(crate) x: Option<i32>,
    pub(crate) y: Option<i32>,
    pub(crate) z: Option<i32>,
    pub(crate) fuel_seconds: Option<i64>,
    pub(crate) actor: Option<String>,
    pub(crate) read: bool,
    pub(crate) created_at: String,
}

pub(crate) async fn send_parcel(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(body): Json<SendParcelInput>,
) -> Result<(StatusCode, Json<ParcelView>), StatusCode> {
    let sender_uuid = body.sender_uuid.trim().to_lowercase();
    if !is_uuid(&sender_uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let recipient_name = body.recipient_username.trim();
    if recipient_name.is_empty() || recipient_name.len() > 32 {
        return Err(StatusCode::BAD_REQUEST);
    }
    if body.coins < 0 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let has_item = body.slot.is_some();
    if body.coins == 0 && !has_item {
        return Err(StatusCode::BAD_REQUEST);
    }
    if let Some(slot) = body.slot {
        if slot >= 36 {
            return Err(StatusCode::BAD_REQUEST);
        }
        let qty = body.quantity.unwrap_or(0);
        if qty <= 0 || qty > 230 {
            return Err(StatusCode::BAD_REQUEST);
        }
        if body.fingerprint.as_deref().map(valid_item_fingerprint) != Some(true) {
            return Err(StatusCode::BAD_REQUEST);
        }
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;

    let sender_username: Option<String> = sqlx::query_scalar(
        "SELECT username FROM minecraft_accounts WHERE uuid = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(&sender_uuid)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let sender_username = sender_username.ok_or(StatusCode::NOT_FOUND)?;

    let recipient_row = sqlx::query(
        "SELECT uuid, username FROM player_stats WHERE lower(username) = lower($1)
         UNION ALL
         SELECT uuid, username FROM minecraft_accounts WHERE lower(username) = lower($1)
         LIMIT 1",
    )
    .bind(recipient_name)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let recipient_row = recipient_row.ok_or(StatusCode::NOT_FOUND)?;
    let recipient_uuid: String = recipient_row.get("uuid");
    let recipient_canonical_name: String = recipient_row.get("username");

    if recipient_uuid == sender_uuid {
        return Err(StatusCode::BAD_REQUEST);
    }

    if body.coins > 0 {
        coin_reason(&mut tx, "mail_send", &sender_uuid).await?;
        let rows = sqlx::query(
            "UPDATE player_stats SET coins = coins - $2 WHERE uuid = $1 AND coins >= $2",
        )
        .bind(&sender_uuid)
        .bind(body.coins)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?
        .rows_affected();

        if rows == 0 {
            return Err(StatusCode::UNPROCESSABLE_ENTITY);
        }
    }

    let message = body.message.trim();
    if message.chars().count() > 256 || message.chars().any(char::is_control) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut item_json: Option<serde_json::Value> = None;
    let mut item_quantity = 0;
    let mut deletion_req: Option<(usize, String, i32)> = None;

    if let Some(slot) = body.slot {
        let expected_fp = body.fingerprint.as_deref().unwrap();
        let qty = body.quantity.unwrap();

        let inv_row: Option<serde_json::Value> = sqlx::query_scalar(
            "SELECT slots FROM player_inventory WHERE uuid = $1 FOR UPDATE",
        )
        .bind(&sender_uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

        let mut inv_slots = inv_row.ok_or(StatusCode::CONFLICT)?;
        let slots_arr = inv_slots.as_array_mut().ok_or(StatusCode::CONFLICT)?;
        if slot >= slots_arr.len() {
            return Err(StatusCode::BAD_REQUEST);
        }
        let slot_val = slots_arr[slot].take();
        if slot_val.is_null() {
            return Err(StatusCode::CONFLICT);
        }
        if slot_val["fingerprint"].as_str() != Some(expected_fp) {
            return Err(StatusCode::CONFLICT);
        }
        let cur_amount = slot_val["amount"].as_i64().unwrap_or(0);
        if cur_amount < i64::from(qty) {
            return Err(StatusCode::CONFLICT);
        }

        let mut sent_item = slot_val.clone();
        sent_item["amount"] = serde_json::json!(qty);
        item_quantity = qty;
        item_json = Some(sent_item);

        let left = cur_amount - i64::from(qty);
        if left > 0 {
            let mut remaining_item = slot_val;
            remaining_item["amount"] = serde_json::json!(left);
            slots_arr[slot] = remaining_item;
        } else {
            slots_arr[slot] = serde_json::Value::Null;
        }

        sqlx::query("UPDATE player_inventory SET slots = $2, updated_at = now() WHERE uuid = $1")
            .bind(&sender_uuid)
            .bind(&inv_slots)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

        deletion_req = Some((slot, expected_fp.to_string(), qty));
    }

    let parcel_status = if item_json.is_none() { "claimed" } else { "pending" };
    let stored_coins = if body.coins > 0 {
        credit_coins(&mut tx, &recipient_uuid, body.coins).await?;
        if item_json.is_none() { body.coins } else { 0 }
    } else {
        0
    };

    let inserted = sqlx::query(
        "INSERT INTO mail_parcels (sender_user_id, sender_uuid, sender_username, recipient_uuid, recipient_username, coins, item, quantity, message, status, source, claimed_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'inventory', CASE WHEN $10 = 'claimed' THEN NOW() ELSE NULL END)
         RETURNING id::text AS id, created_at::text AS created_at",
    )
    .bind(user_id)
    .bind(&sender_uuid)
    .bind(&sender_username)
    .bind(&recipient_uuid)
    .bind(&recipient_canonical_name)
    .bind(stored_coins)
    .bind(&item_json)
    .bind(item_quantity)
    .bind(message)
    .bind(parcel_status)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let parcel_id: String = inserted.get("id");
    let created_at: String = inserted.get("created_at");

    if let Some((slot, expected_fp, qty)) = deletion_req {
        let req_id = new_session_token()?;
        sqlx::query(
            "INSERT INTO inventory_deletions(uuid, request_id, slot, fingerprint, quantity, parcel_id, status)
             VALUES($1, $2, $3, $4, $5, $6::uuid, 'pending')",
        )
        .bind(&sender_uuid)
        .bind(&req_id)
        .bind(slot as i32)
        .bind(&expected_fp)
        .bind(qty)
        .bind(&parcel_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    }

    tx.commit().await.map_err(|e| internal_error(e))?;

    if let Some((recipient_user_id, recipient_loc)) =
        resolve_user_id_and_locale_by_uuid(&pool, &recipient_uuid).await
    {
        let (title, msg) = if recipient_loc == "en" {
            let summary = match (item_quantity > 0, body.coins > 0) {
                (true, true) => format!(
                    "{sender_username} sent a parcel ({item_quantity}x and {} coins).",
                    body.coins
                ),
                (true, false) => format!("{sender_username} sent a parcel ({item_quantity}x)."),
                (false, true) => {
                    format!("{sender_username} sent a coin transfer ({} coins).", body.coins)
                }
                (false, false) => format!("{sender_username} sent you a parcel."),
            };
            ("New parcel received", summary)
        } else {
            let summary = match (item_quantity > 0, body.coins > 0) {
                (true, true) => format!(
                    "{sender_username} отправил(а) посылку ({item_quantity} шт. и {} монет).",
                    body.coins
                ),
                (true, false) => {
                    format!("{sender_username} отправил(а) посылку ({item_quantity} шт.).")
                }
                (false, true) => {
                    format!("{sender_username} перевёл(а) {} монет почтой.", body.coins)
                }
                (false, false) => format!("{sender_username} отправил(а) вам посылку."),
            };
            ("Новая посылка на почте", summary)
        };
        insert_user_notification(&pool, recipient_user_id, "mail", title, &msg, Some("player"))
            .await;
    }

    Ok((
        StatusCode::CREATED,
        Json(ParcelView {
            id: parcel_id,
            sender_uuid,
            sender_username,
            recipient_uuid,
            recipient_username: recipient_canonical_name,
            coins: body.coins,
            item: item_json,
            quantity: item_quantity,
            message: message.to_string(),
            status: "pending".to_string(),
            source: "inventory".to_string(),
            created_at,
            claimed_at: None,
        }),
    ))
}

pub(crate) async fn gift_market_listing(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<MarketGiftPurchaseInput>,
) -> Result<StatusCode, StatusCode> {
    market_header(&headers)?;
    let buyer_uuid = body.buyer_uuid.trim().to_lowercase();
    if !is_uuid(&buyer_uuid)
        || !is_uuid(&body.request_id)
        || !(1..=230).contains(&body.quantity)
        || !matches!(body.pricing.as_str(), "unit" | "lot")
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let recipient_name = body.recipient_username.trim();
    if recipient_name.is_empty() || recipient_name.len() > 32 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let message = body.message.trim();
    if message.chars().count() > 256 || message.chars().any(char::is_control) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let hash = hash_token(&format!(
        "gift:{id}:{}",
        serde_json::to_string(&body).map_err(|_| StatusCode::BAD_REQUEST)?
    ));

    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;

    let buyer_username: Option<String> = sqlx::query_scalar(
        "SELECT username FROM minecraft_accounts WHERE uuid = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(&buyer_uuid)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;
    let buyer_username = buyer_username.ok_or(StatusCode::NOT_FOUND)?;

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

    let recipient_row = sqlx::query(
        "SELECT uuid, username FROM player_stats WHERE lower(username) = lower($1)
         UNION ALL
         SELECT uuid, username FROM minecraft_accounts WHERE lower(username) = lower($1)
         LIMIT 1",
    )
    .bind(recipient_name)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;
    let recipient_row = recipient_row.ok_or(StatusCode::NOT_FOUND)?;
    let recipient_uuid: String = recipient_row.get("uuid");
    let recipient_canonical_name: String = recipient_row.get("username");

    let listing = sqlx::query("SELECT * FROM market_listings WHERE id=$1 FOR UPDATE")
        .bind(&id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| market_db(e))?
        .ok_or(StatusCode::NOT_FOUND)?;

    if listing.get::<i64, _>("user_id") == user_id
        || listing.get::<String, _>("status") != "active"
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
    let bytes: String = listing
        .get::<Option<String>, _>("item_bytes")
        .ok_or(StatusCode::CONFLICT)?;
    let item_json: serde_json::Value = listing.get("item");
    let seller_username: String = listing.get("username");

    sqlx::query("INSERT INTO player_stats(uuid,username) SELECT * FROM unnest($1::text[],$2::text[]) AS w(uuid,username) ORDER BY uuid ON CONFLICT(uuid) DO NOTHING")
        .bind(vec![&buyer_uuid, &seller])
        .bind(vec![buyer_username.clone(), seller_username])
        .execute(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;
    sqlx::query("SELECT uuid FROM player_stats WHERE uuid=ANY($1::text[]) ORDER BY uuid FOR UPDATE")
        .bind(vec![&buyer_uuid, &seller])
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;

    coin_reason(&mut tx, "market_gift_purchase", &body.request_id).await?;
    let charged =
        sqlx::query("UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1 AND coins >= $2")
            .bind(&buyer_uuid)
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

    let new_remaining = remaining - body.quantity;
    let new_status = if new_remaining == 0 {
        "closed"
    } else {
        "active"
    };
    sqlx::query("UPDATE market_listings SET remaining=$2,status=$3 WHERE id=$1")
        .bind(&id)
        .bind(new_remaining)
        .bind(new_status)
        .execute(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;

    sqlx::query("INSERT INTO market_orders(id,user_id,payload_hash,listing_id,buyer_uuid,quantity,total,commission) VALUES($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(&body.request_id)
        .bind(user_id)
        .bind(&hash)
        .bind(&id)
        .bind(&buyer_uuid)
        .bind(body.quantity)
        .bind(total)
        .bind(commission)
        .execute(&mut *tx)
        .await
        .map_err(|e| if e.as_database_error().is_some_and(|db| db.is_unique_violation()) { StatusCode::CONFLICT } else { market_db(e) })?;

    sqlx::query(
        "INSERT INTO mail_parcels (sender_user_id, sender_uuid, sender_username, recipient_uuid, recipient_username, coins, item, item_bytes, quantity, message, status, source)
         VALUES ($1, $2, $3, $4, $5, 0, $6, $7, $8, $9, 'pending', 'marketplace')",
    )
    .bind(user_id)
    .bind(&buyer_uuid)
    .bind(&buyer_username)
    .bind(&recipient_uuid)
    .bind(&recipient_canonical_name)
    .bind(&item_json)
    .bind(&bytes)
    .bind(body.quantity)
    .bind(message)
    .execute(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;

    tx.commit().await.map_err(|e| market_db(e))?;

    if let Some((seller_user_id, seller_loc)) =
        resolve_user_id_and_locale_by_uuid(&pool, &seller).await
    {
        let (title, msg) = if seller_loc == "en" {
            (
                "Marketplace item sold",
                format!("{buyer_username} bought {}x as a gift for {total} coins.", body.quantity),
            )
        } else {
            (
                "Лот на Маркетплейсе продан",
                format!("{buyer_username} купил(а) {} шт. в подарок за {total} монет.", body.quantity),
            )
        };
        insert_user_notification(&pool, seller_user_id, "market", title, &msg, Some("market"))
            .await;
    }

    if let Some((recipient_user_id, recipient_loc)) =
        resolve_user_id_and_locale_by_uuid(&pool, &recipient_uuid).await
    {
        let (title, msg) = if recipient_loc == "en" {
            (
                "New gift parcel received",
                format!("{buyer_username} bought a Marketplace gift ({}x) for you.", body.quantity),
            )
        } else {
            (
                "Подарок с Маркетплейса",
                format!("{buyer_username} отправил(а) вам подарок с Маркетплейса ({} шт.).", body.quantity),
            )
        };
        insert_user_notification(&pool, recipient_user_id, "mail", title, &msg, Some("player"))
            .await;
    }

    Ok(StatusCode::ACCEPTED)
}

pub(crate) async fn get_parcels(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<ParcelsResponse>, StatusCode> {
    let uuids: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    if uuids.is_empty() {
        return Ok(Json(ParcelsResponse {
            received: Vec::new(),
            sent: Vec::new(),
        }));
    }

    let rec_rows = sqlx::query(
        "SELECT id::text AS id, sender_uuid, sender_username, recipient_uuid, recipient_username,
                coins, item, quantity, message, status, source, created_at::text AS created_at, claimed_at::text AS claimed_at
         FROM mail_parcels
         WHERE recipient_uuid = ANY($1::text[])
         ORDER BY created_at DESC
         LIMIT 50",
    )
    .bind(&uuids)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut received = Vec::new();
    for r in rec_rows {
        received.push(ParcelView {
            id: r.get("id"),
            sender_uuid: r.get("sender_uuid"),
            sender_username: r.get("sender_username"),
            recipient_uuid: r.get("recipient_uuid"),
            recipient_username: r.get("recipient_username"),
            coins: r.get("coins"),
            item: r.get("item"),
            quantity: r.get("quantity"),
            message: r.get("message"),
            status: r.get("status"),
            source: r.get("source"),
            created_at: r.get("created_at"),
            claimed_at: r.get("claimed_at"),
        });
    }

    let sent_rows = sqlx::query(
        "SELECT id::text AS id, sender_uuid, sender_username, recipient_uuid, recipient_username,
                coins, item, quantity, message, status, source, created_at::text AS created_at, claimed_at::text AS claimed_at
         FROM mail_parcels
         WHERE sender_uuid = ANY($1::text[])
         ORDER BY created_at DESC
         LIMIT 50",
    )
    .bind(&uuids)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut sent = Vec::new();
    for r in sent_rows {
        sent.push(ParcelView {
            id: r.get("id"),
            sender_uuid: r.get("sender_uuid"),
            sender_username: r.get("sender_username"),
            recipient_uuid: r.get("recipient_uuid"),
            recipient_username: r.get("recipient_username"),
            coins: r.get("coins"),
            item: r.get("item"),
            quantity: r.get("quantity"),
            message: r.get("message"),
            status: r.get("status"),
            source: r.get("source"),
            created_at: r.get("created_at"),
            claimed_at: r.get("claimed_at"),
        });
    }

    Ok(Json(ParcelsResponse { received, sent }))
}

#[derive(serde::Deserialize, Default)]
pub(crate) struct ClaimAllParcelsInput {
    pub(crate) uuid: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct ClaimParcelsResponse {
    pub(crate) claimed_count: usize,
    pub(crate) coins_claimed: i64,
    pub(crate) items_queued: usize,
}

pub(crate) async fn execute_claim_parcels(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    rows: &[sqlx::postgres::PgRow],
) -> Result<ClaimParcelsResponse, StatusCode> {
    let mut ids: Vec<String> = Vec::with_capacity(rows.len());
    let mut coins_claimed: i64 = 0;
    let mut items_queued: usize = 0;

    for r in rows {
        let id: String = r.get("id");
        let recipient_uuid: String = r.get("recipient_uuid");
        let recipient_username: String = r.get("recipient_username");
        let coins: i64 = r.get("coins");
        let quantity: i32 = r.get("quantity");
        let item_bytes: Option<String> = r.get("item_bytes");

        if coins > 0 {
            coin_reason(tx, "mail_claim", &id).await?;
            sqlx::query(
                "INSERT INTO player_stats(uuid, username) VALUES($1, $2) ON CONFLICT (uuid) DO NOTHING",
            )
            .bind(&recipient_uuid)
            .bind(&recipient_username)
            .execute(&mut **tx)
            .await
            .map_err(|e| internal_error(e))?;

            sqlx::query("UPDATE player_stats SET coins = coins + $2 WHERE uuid = $1")
                .bind(&recipient_uuid)
                .bind(coins)
                .execute(&mut **tx)
                .await
                .map_err(|e| internal_error(e))?;
            coins_claimed += coins;
        }

        if quantity > 0 {
            let bytes = item_bytes.ok_or(StatusCode::CONFLICT)?;
            let task_id = new_session_token()?;
            queue_delivery(tx, &task_id, None, &recipient_uuid, &recipient_username, quantity, Parcel::Bytes(bytes)).await?;
            items_queued += 1;
        }

        ids.push(id);
    }

    if !ids.is_empty() {
        sqlx::query(
            "UPDATE mail_parcels SET status = 'claimed', claimed_at = now() WHERE id = ANY($1::uuid[])",
        )
        .bind(&ids)
        .execute(&mut **tx)
        .await
        .map_err(|e| internal_error(e))?;
    }

    Ok(ClaimParcelsResponse {
        claimed_count: ids.len(),
        coins_claimed,
        items_queued,
    })
}

pub(crate) async fn claim_parcel(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(id): Path<String>,
) -> Result<Json<ClaimParcelsResponse>, StatusCode> {
    let parcel_id = id.trim().to_lowercase();
    if !is_uuid(&parcel_id) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let uuids: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    if uuids.is_empty() {
        return Err(StatusCode::NOT_FOUND);
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let row = sqlx::query(
        "SELECT id::text AS id, recipient_uuid, recipient_username, coins, quantity, item_bytes
         FROM mail_parcels
         WHERE id = $1::uuid AND recipient_uuid = ANY($2::text[]) AND status = 'pending'
         FOR UPDATE",
    )
    .bind(&parcel_id)
    .bind(&uuids)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?
    .ok_or(StatusCode::NOT_FOUND)?;

    let quantity: i32 = row.get("quantity");
    let item_bytes: Option<String> = row.get("item_bytes");
    if quantity > 0 && item_bytes.is_none() {
        return Err(StatusCode::CONFLICT);
    }

    let result = execute_claim_parcels(&mut tx, &[row]).await?;
    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(Json(result))
}

pub(crate) async fn claim_all_parcels(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    body: Option<Json<ClaimAllParcelsInput>>,
) -> Result<Json<ClaimParcelsResponse>, StatusCode> {
    let uuids: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let target_uuids = match body.and_then(|Json(b)| b.uuid) {
        Some(requested) => {
            let trimmed = requested.trim().to_lowercase();
            if !is_uuid(&trimmed) {
                return Err(StatusCode::BAD_REQUEST);
            }
            if !uuids.iter().any(|u| u == &trimmed) {
                return Err(StatusCode::NOT_FOUND);
            }
            vec![trimmed]
        }
        None => uuids,
    };

    if target_uuids.is_empty() {
        return Ok(Json(ClaimParcelsResponse {
            claimed_count: 0,
            coins_claimed: 0,
            items_queued: 0,
        }));
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let rows = sqlx::query(
        "SELECT id::text AS id, recipient_uuid, recipient_username, coins, quantity, item_bytes
         FROM mail_parcels
         WHERE recipient_uuid = ANY($1::text[]) AND status = 'pending'
         ORDER BY created_at ASC
         FOR UPDATE",
    )
    .bind(&target_uuids)
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let claimable: Vec<sqlx::postgres::PgRow> = rows
        .into_iter()
        .filter(|r| {
            let quantity: i32 = r.get("quantity");
            let item_bytes: Option<String> = r.get("item_bytes");
            quantity <= 0 || item_bytes.is_some()
        })
        .collect();

    if claimable.is_empty() {
        tx.commit().await.map_err(|e| internal_error(e))?;
        return Ok(Json(ClaimParcelsResponse {
            claimed_count: 0,
            coins_claimed: 0,
            items_queued: 0,
        }));
    }

    let result = execute_claim_parcels(&mut tx, &claimable).await?;
    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(Json(result))
}

pub(crate) async fn internal_mail_pending(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<InternalMailPendingRequest>,
) -> Result<Json<InternalMailPendingResponse>, StatusCode> {
    require_service_token(&headers)?;
    let uuid = body.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT id::text AS id, sender_username, message, quantity, coins FROM mail_parcels WHERE recipient_uuid = $1 AND status = 'pending' AND {PARCEL_IN_ESCROW} ORDER BY created_at ASC",
    )))
    .bind(&uuid)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let count = rows.len();
    let mut senders = Vec::with_capacity(count);
    let mut parcels = Vec::with_capacity(count);
    for r in rows {
        let sender_username: String = r.get("sender_username");
        senders.push(sender_username.clone());
        parcels.push(InternalMailParcelItem {
            id: r.get("id"),
            sender_username,
            message: r.get("message"),
            quantity: r.get("quantity"),
            coins: r.get("coins"),
        });
    }
    let has_pending = count > 0;

    Ok(Json(InternalMailPendingResponse {
        has_pending,
        count,
        senders,
        parcels,
    }))
}

pub(crate) async fn internal_mail_claim(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<InternalMailClaimRequest>,
) -> Result<Json<Vec<ClaimedParcelView>>, StatusCode> {
    require_service_token(&headers)?;
    let uuid = body.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let parcel_filter = match body.parcel_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(pid) => {
            if !is_uuid(pid) {
                return Err(StatusCode::BAD_REQUEST);
            }
            Some(pid.to_lowercase())
        }
        None => None,
    };

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;

    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT id::text AS id, sender_username, recipient_uuid, recipient_username,
                coins, item, item_bytes, quantity, message
         FROM mail_parcels
         WHERE recipient_uuid = $1 AND ($2::uuid IS NULL OR id = $2::uuid)
           AND status = 'pending' AND {PARCEL_IN_ESCROW}
         ORDER BY created_at ASC
         FOR UPDATE",
    )))
    .bind(&uuid)
    .bind(parcel_filter.as_deref())
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;

    let mut views = Vec::new();
    let mut claimable = Vec::new();
    for row in rows {
        let quantity: i32 = row.get("quantity");
        let has_bytes = row.get::<Option<String>, _>("item_bytes").is_some();
        let delivery = match (quantity > 0, has_bytes) {
            (false, _) => "none",
            (true, true) => "queued",
            (true, false) => "pack",
        };
        if delivery == "pack" && !body.can_pack {
            continue;
        }
        views.push(ClaimedParcelView {
            id: row.get("id"),
            sender_username: row.get("sender_username"),
            coins: row.get("coins"),
            item: if delivery == "pack" { row.get("item") } else { None },
            quantity,
            message: row.get("message"),
            delivery,
        });
        if delivery != "pack" {
            claimable.push(row);
        }
    }
    // Items go through the same receipt-backed queue as Marketplace deliveries:
    // a lost response, a disconnect or a full inventory can neither lose nor
    // repeat them.
    execute_claim_parcels(&mut tx, &claimable).await?;
    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(Json(views))
}

/// Second half of claiming a staff parcel. The plugin turned the description into
/// real stacks; claiming, crediting and queueing them is one transaction, and a
/// retry of an already packed parcel changes nothing.
pub(crate) async fn internal_mail_pack(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<InternalMailPackRequest>,
) -> Result<StatusCode, StatusCode> {
    use base64::Engine;
    require_service_token(&headers)?;
    let uuid = body.uuid.trim().to_lowercase();
    let parcel_id = body.parcel_id.trim().to_lowercase();
    if !is_uuid(&uuid) || !is_uuid(&parcel_id) {
        return Err(StatusCode::BAD_REQUEST);
    }
    if !(1..=ADMIN_MAIL_MAX_ITEMS_PER_PARCEL).contains(&body.stacks.len())
        || body.stacks.iter().any(|stack| {
            !(1..=99).contains(&stack.max_stack)
                || !(1..=i64::from(ADMIN_MAIL_MAX_ITEM_AMOUNT)).contains(&stack.quantity)
                || stack.item_bytes.is_empty()
                || stack.item_bytes.len() > 60_000
                || base64::engine::general_purpose::STANDARD
                    .decode(&stack.item_bytes)
                    .is_err()
        })
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let slots: i64 = body
        .stacks
        .iter()
        .map(|stack| (stack.quantity + stack.max_stack - 1) / stack.max_stack)
        .sum();
    if slots > MAIL_PACK_MAX_STACKS {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }

    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    let row = sqlx::query(
        "SELECT status, coins, quantity, recipient_username, item_bytes, source FROM mail_parcels
         WHERE id = $1::uuid AND recipient_uuid = $2 FOR UPDATE",
    )
    .bind(&parcel_id)
    .bind(&uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?
    .ok_or(StatusCode::NOT_FOUND)?;
    match row.get::<String, _>("status").as_str() {
        "pending" => {}
        "claimed" => return Ok(StatusCode::OK),
        _ => return Err(StatusCode::NOT_FOUND),
    }
    let packed: i64 = body.stacks.iter().map(|stack| stack.quantity).sum();
    if row.get::<Option<String>, _>("item_bytes").is_some()
        || row.get::<String, _>("source") != "direct"
        || packed != i64::from(row.get::<i32, _>("quantity"))
    {
        return Err(StatusCode::CONFLICT);
    }
    let username: String = row.get("recipient_username");
    for stack in &body.stacks {
        let mut left = stack.quantity;
        while left > 0 {
            let part = left.min(stack.max_stack);
            left -= part;
            queue_delivery(&mut tx, &new_session_token()?, None, &uuid, &username, part as i32, Parcel::Bytes(stack.item_bytes.clone())).await?;
        }
    }
    let coins: i64 = row.get("coins");
    if coins > 0 {
        coin_reason(&mut tx, "mail_claim", &parcel_id).await?;
        sqlx::query("INSERT INTO player_stats(uuid, username) VALUES($1, $2) ON CONFLICT (uuid) DO NOTHING")
            .bind(&uuid)
            .bind(&username)
            .execute(&mut *tx)
            .await
            .map_err(|e| market_db(e))?;
        credit_coins(&mut tx, &uuid, coins).await?;
    }
    sqlx::query("UPDATE mail_parcels SET status = 'claimed', claimed_at = now() WHERE id = $1::uuid")
        .bind(&parcel_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;
    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(StatusCode::OK)
}

pub(crate) async fn internal_report_territory_alert(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<ReportTerritoryAlertInput>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    let uuid = body.uuid.trim().to_lowercase();
    live::note("notifications", Audience::Player(uuid.clone()));
    let title = body.title.trim();
    let message = body.message.trim();
    let actor = match body.actor.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(a) => {
            if a.chars().count() > 32 || a.chars().any(|ch| ch.is_control() || ch == '§') {
                return Err(StatusCode::BAD_REQUEST);
            }
            Some(a.to_owned())
        }
        None => None,
    };
    if !is_uuid(&uuid)
        || !matches!(body.kind.as_str(), "breach" | "fuel_low")
        || title.is_empty()
        || title.chars().count() > 120
        || message.is_empty()
        || message.chars().count() > 500
    {
        return Err(StatusCode::BAD_REQUEST);
    }

    sqlx::query(
        "INSERT INTO territory_alerts (uuid, kind, title, message, block_index, world, x, y, z, actor)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(&uuid)
    .bind(&body.kind)
    .bind(title)
    .bind(message)
    .bind(body.block_index)
    .bind(body.world.as_deref().map(str::trim))
    .bind(body.x)
    .bind(body.y)
    .bind(body.z)
    .bind(actor.as_deref())
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    Ok(StatusCode::OK)
}

pub(crate) async fn collect_territory_alerts(
    pool: &sqlx::PgPool,
    user_id: i64,
) -> Result<Vec<TerritoryAlertView>, StatusCode> {
    let uuids: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .map_err(|e| internal_error(e))?;

    if uuids.is_empty() {
        return Ok(Vec::new());
    }

    let mut alerts = Vec::new();

    // 1. Dynamic check for low fuel on placed private blocks (< 2 hours = 7200 seconds)
    let low_fuel_blocks = sqlx::query(
        "SELECT id::text AS id, uuid, block_index, world, x, y, z, fuel_seconds
         FROM private_blocks
         WHERE uuid = ANY($1::text[]) AND placed = true AND fuel_seconds > 0 AND fuel_seconds <= 7200
         ORDER BY fuel_seconds ASC",
    )
    .bind(&uuids)
    .fetch_all(pool)
    .await
    .map_err(|e| internal_error(e))?;

    for b in low_fuel_blocks {
        let block_index: i32 = b.get("block_index");
        let fuel_seconds: i64 = b.get("fuel_seconds");
        let hours = fuel_seconds / 3600;
        let mins = (fuel_seconds % 3600) / 60;
        let time_str = if hours > 0 {
            format!("{hours}h {mins}m")
        } else {
            format!("{mins}m")
        };
        let x: i32 = b.get("x");
        let y: i32 = b.get("y");
        let z: i32 = b.get("z");
        let world: String = b.get("world");

        alerts.push(TerritoryAlertView {
            id: format!("fuel-{}", b.get::<String, _>("id")),
            uuid: b.get("uuid"),
            kind: "fuel_low".to_string(),
            title: format!("Core #{block_index} Low Fuel Warning"),
            message: format!(
                "Protection Core #{block_index} at ({x}, {y}, {z}) has critically low fuel ({time_str} remaining)! Deposit fuel crystals to maintain defensive barrier."
            ),
            block_index: Some(block_index),
            world: Some(world),
            x: Some(x),
            y: Some(y),
            z: Some(z),
            fuel_seconds: Some(fuel_seconds),
            actor: None,
            read: false,
            created_at: "now".to_string(),
        });
    }

    // 2. Fetch stored alerts (e.g. breach alerts). A read alert has been dismissed:
    //    it stays in the table as history but must never reappear in the panel or
    //    the desktop toast after a reload.
    let stored = sqlx::query(
        "SELECT id::text AS id, uuid, kind, title, message, block_index, world, x, y, z, actor, read, created_at::text AS created_at
         FROM territory_alerts
         WHERE uuid = ANY($1::text[]) AND read = false
         ORDER BY created_at DESC
         LIMIT 50",
    )
    .bind(&uuids)
    .fetch_all(pool)
    .await
    .map_err(|e| internal_error(e))?;

    for s in stored {
        alerts.push(TerritoryAlertView {
            id: s.get("id"),
            uuid: s.get("uuid"),
            kind: s.get("kind"),
            title: s.get("title"),
            message: s.get("message"),
            block_index: s.get("block_index"),
            world: s.get("world"),
            x: s.get("x"),
            y: s.get("y"),
            z: s.get("z"),
            fuel_seconds: None,
            actor: s.get("actor"),
            read: s.get("read"),
            created_at: s.get("created_at"),
        });
    }

    Ok(alerts)
}

pub(crate) async fn get_territory_alerts(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<Vec<TerritoryAlertView>>, StatusCode> {
    Ok(Json(collect_territory_alerts(&pool, user_id).await?))
}

#[derive(serde::Deserialize)]
pub(crate) struct MarkTerritoryAlertsReadInput {
    /// The one alert the player dismissed. Omitted means "every stored alert".
    #[serde(default)]
    pub(crate) id: Option<String>,
}

pub(crate) async fn mark_territory_alerts_read(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    // Optional so a bare POST (no body at all) keeps the original "dismiss every
    // stored alert" meaning instead of failing extraction.
    body: Option<Json<MarkTerritoryAlertsReadInput>>,
) -> Result<StatusCode, StatusCode> {
    let alert_id = body
        .as_ref()
        .and_then(|body| body.0.id.as_deref())
        .map(str::trim)
        .filter(|id| !id.is_empty());
    match alert_id {
        // The toast shows one alert at a time, so dismissing it must not silently
        // swallow the next breach that is already waiting behind it.
        Some(alert_id) => {
            if alert_id.len() > 64 {
                return Err(StatusCode::BAD_REQUEST);
            }
            sqlx::query(
                "UPDATE territory_alerts SET read = true
                 WHERE id::text = $2 AND read = false
                   AND uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $1)",
            )
            .bind(user_id)
            .bind(alert_id)
            .execute(&pool)
            .await
            .map_err(|e| internal_error(e))?;
        }
        None => {
            sqlx::query(
                "UPDATE territory_alerts SET read = true
                 WHERE uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $1) AND read = false",
            )
            .bind(user_id)
            .execute(&pool)
            .await
            .map_err(|e| internal_error(e))?;
        }
    }

    Ok(StatusCode::OK)
}

#[derive(serde::Serialize)]
pub(crate) struct NotificationItem {
    pub(crate) id: String,
    pub(crate) kind: String,
    pub(crate) title: String,
    pub(crate) message: String,
    pub(crate) target_window: Option<String>,
    pub(crate) uuid: Option<String>,
    pub(crate) read: bool,
    pub(crate) urgent: bool,
    pub(crate) created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) block_index: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) world: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) x: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) y: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) z: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fuel_seconds: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) actor: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct NotificationsFeed {
    pub(crate) unread_count: usize,
    pub(crate) items: Vec<NotificationItem>,
}

pub(crate) async fn user_locale_or_ru(pool: &sqlx::PgPool, user_id: i64) -> &'static str {
    let locale: Option<String> = sqlx::query_scalar("SELECT locale FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten();
    normalize_locale(locale.as_deref())
}

pub(crate) async fn insert_user_notification(
    pool: &sqlx::PgPool,
    user_id: i64,
    kind: &str,
    title: &str,
    message: &str,
    target_window: Option<&str>,
) {
    let _ = sqlx::query(
        "INSERT INTO user_notifications (user_id, kind, title, message, target_window)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(user_id)
    .bind(kind)
    .bind(title)
    .bind(message)
    .bind(target_window)
    .execute(pool)
    .await;
    live::note("notifications", Audience::User(user_id));
}

pub(crate) async fn resolve_user_id_and_locale_by_uuid(
    pool: &sqlx::PgPool,
    uuid: &str,
) -> Option<(i64, &'static str)> {
    let row = sqlx::query(
        "SELECT ma.user_id, u.locale
         FROM minecraft_accounts ma
         JOIN users u ON u.id = ma.user_id
         WHERE ma.uuid = $1",
    )
    .bind(uuid)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten()?;
    let uid: i64 = row.get("user_id");
    let loc: String = row.get("locale");
    Some((uid, normalize_locale(Some(&loc))))
}

pub(crate) async fn get_notifications(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<NotificationsFeed>, StatusCode> {
    let alerts = collect_territory_alerts(&pool, user_id).await?;
    let mut items: Vec<NotificationItem> = alerts
        .into_iter()
        .map(|a| NotificationItem {
            id: a.id,
            kind: a.kind,
            title: a.title,
            message: a.message,
            target_window: Some("player".to_string()),
            uuid: Some(a.uuid),
            read: a.read,
            urgent: true,
            created_at: a.created_at,
            block_index: a.block_index,
            world: a.world,
            x: a.x,
            y: a.y,
            z: a.z,
            fuel_seconds: a.fuel_seconds,
            actor: a.actor,
        })
        .collect();

    let rows = sqlx::query(
        "SELECT id::text AS id, kind, title, message, target_window, read, created_at::text AS created_at
         FROM user_notifications
         WHERE user_id = $1
         ORDER BY read ASC, created_at DESC
         LIMIT 50",
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    for row in rows {
        items.push(NotificationItem {
            id: row.get("id"),
            kind: row.get("kind"),
            title: row.get("title"),
            message: row.get("message"),
            target_window: row.get("target_window"),
            uuid: None,
            read: row.get("read"),
            urgent: false,
            created_at: row.get("created_at"),
            block_index: None,
            world: None,
            x: None,
            y: None,
            z: None,
            fuel_seconds: None,
            actor: None,
        });
    }

    let unread_count = items.iter().filter(|item| !item.read).count();
    Ok(Json(NotificationsFeed { unread_count, items }))
}

pub(crate) async fn mark_notifications_read(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    body: Option<Json<MarkTerritoryAlertsReadInput>>,
) -> Result<StatusCode, StatusCode> {
    let notif_id = body
        .as_ref()
        .and_then(|body| body.0.id.as_deref())
        .map(str::trim)
        .filter(|id| !id.is_empty());

    match notif_id {
        Some(id) => {
            if id.len() > 64 {
                return Err(StatusCode::BAD_REQUEST);
            }
            sqlx::query(
                "UPDATE user_notifications SET read = true WHERE user_id = $1 AND id::text = $2 AND read = false",
            )
            .bind(user_id)
            .bind(id)
            .execute(&pool)
            .await
            .map_err(|e| internal_error(e))?;

            sqlx::query(
                "UPDATE territory_alerts SET read = true
                 WHERE id::text = $1 AND uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $2) AND read = false",
            )
            .bind(id)
            .bind(user_id)
            .execute(&pool)
            .await
            .map_err(|e| internal_error(e))?;
        }
        None => {
            sqlx::query(
                "UPDATE user_notifications SET read = true WHERE user_id = $1 AND read = false",
            )
            .bind(user_id)
            .execute(&pool)
            .await
            .map_err(|e| internal_error(e))?;

            sqlx::query(
                "UPDATE territory_alerts SET read = true
                 WHERE uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $1) AND read = false",
            )
            .bind(user_id)
            .execute(&pool)
            .await
            .map_err(|e| internal_error(e))?;
        }
    }

    Ok(StatusCode::OK)
}

pub(crate) async fn delete_notification(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(id): Path<String>,
) -> Result<StatusCode, StatusCode> {
    let id = id.trim();
    if id.is_empty() || id.len() > 64 {
        return Err(StatusCode::BAD_REQUEST);
    }

    sqlx::query("DELETE FROM user_notifications WHERE user_id = $1 AND id::text = $2")
        .bind(user_id)
        .bind(id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;

    sqlx::query(
        "UPDATE territory_alerts SET read = true
         WHERE id::text = $1 AND uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $2) AND read = false",
    )
    .bind(id)
    .bind(user_id)
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    Ok(StatusCode::NO_CONTENT)
}
