//! Protection cores, raids, the mining dimension and in-game shop purchases.

use crate::*;

pub(crate) const PRIVATE_BLOCK_PRICES: [i64; 3] = [400, 12_000, 30_000];
pub(crate) const MINER_PICKAXE_PRICES: [i64; 4] = [200, 1_800, 9_500, 24_000];
pub(crate) const BREACH_CHARGE_PRICE: i64 = 10_000;
pub(crate) const RAID_TNT_PRICE: i64 = 4_000;
pub(crate) const fn private_block_reserve(block_index: i32) -> i64 {
    if block_index <= 1 {
        0
    } else {
        ECONOMY_SERVICE_RESERVE
    }
}
pub(crate) const fn miner_pickaxe_reserve(tier: i32) -> i64 {
    if tier <= 1 {
        0
    } else {
        ECONOMY_SERVICE_RESERVE
    }
}
pub(crate) const MINE_EXPEDITION_COOLDOWN_SECONDS: i64 = 4 * 3600; // 4 hours
pub(crate) const MINE_EXPEDITION_DURATION_SECONDS: i64 = 300; // 5 minutes

/// The stored answer to a purchase the game server already asked for. Call it with
/// the economy lock held: that serializes a retry with the original request.
pub(crate) async fn purchase_receipt(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    request_id: Option<&str>,
    uuid: &str,
    kind: &str,
) -> Result<Option<serde_json::Value>, StatusCode> {
    // Plugin builds from before request ids still work, without the protection.
    let Some(request_id) = request_id else { return Ok(None) };
    if !is_uuid(request_id) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let Some(row) = sqlx::query("SELECT uuid, kind, response FROM purchase_receipts WHERE request_id=$1::uuid")
        .bind(request_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|e| market_db(e))?
    else {
        return Ok(None);
    };
    let Some(response) = row.get::<Option<String>, _>("response") else {
        return Err(StatusCode::GONE);
    };
    if row.get::<String, _>("uuid") != uuid || row.get::<String, _>("kind") != kind {
        return Err(StatusCode::BAD_REQUEST);
    }
    serde_json::from_str(&response).map(Some).map_err(|e| internal_error(e))
}

/// The bought item as a delivery, or `None` for travel, which cannot wait in a queue.
pub(crate) fn purchased_item(kind: &str, request_id: &str, receipt: &serde_json::Value) -> Option<(i32, serde_json::Value)> {
    let (name, parameter) = kind.split_once(':').unwrap_or((kind, "1"));
    let number: i32 = parameter.parse().ok()?;
    let (quantity, mut spec) = match name {
        "private_block" => (1, serde_json::json!({
            "kind": "core", "block_index": receipt["block_index"], "private_id": receipt["id"]
        })),
        "pickaxe" => (1, serde_json::json!({ "kind": "pickaxe", "tier": number })),
        "raid_tnt" => (number, serde_json::json!({ "kind": "tnt" })),
        "breach_charge" => (1, serde_json::json!({ "kind": "breach" })),
        _ => return None,
    };
    spec["price"] = receipt["price"].clone();
    spec["purchase"] = serde_json::json!(request_id);
    Some((quantity, spec))
}

/// The same purchase always has the same delivery, however often it is asked for.
pub(crate) fn purchase_task_id(request_id: &str) -> String {
    hash_token(&format!("purchase:{}", request_id.to_lowercase()))
}

pub(crate) async fn save_purchase(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    request_id: Option<&str>,
    uuid: &str,
    username: &str,
    queue: bool,
    kind: &str,
    response: &serde_json::Value,
) -> Result<(), StatusCode> {
    if queue {
        let request_id = request_id.ok_or(StatusCode::BAD_REQUEST)?;
        if let Some((quantity, spec)) = purchased_item(kind, request_id, response) {
            queue_delivery(tx, &purchase_task_id(request_id), None, uuid, username, quantity, Parcel::Spec(spec)).await?;
        }
    }
    if let Some(request_id) = request_id {
        sqlx::query("INSERT INTO purchase_receipts(request_id,uuid,kind,response) VALUES($1::uuid,$2,$3,$4)")
            .bind(request_id)
            .bind(uuid)
            .bind(kind)
            .bind(response.to_string())
            .execute(&mut **tx)
            .await
            .map_err(|e| market_db(e))?;
    }
    Ok(())
}

#[derive(serde::Deserialize)]
pub(crate) struct SettlePurchaseRequest {
    pub(crate) request_id: String,
    pub(crate) uuid: String,
    /// Also puts the bought item into the delivery queue, unless it already is.
    #[serde(default)]
    pub(crate) queue: bool,
}

/// Ends the doubt after a purchase got no clear answer: `200` with the receipt when
/// it was charged, otherwise `410` — and it can never be charged after that.
pub(crate) async fn settle_purchase(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<SettlePurchaseRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.request_id) || !is_uuid(&body.uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    lock_economy(&mut tx).await?;
    sqlx::query("INSERT INTO purchase_receipts(request_id,uuid,kind) VALUES($1::uuid,$2,'cancelled') ON CONFLICT DO NOTHING")
        .bind(&body.request_id)
        .bind(&body.uuid)
        .execute(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;
    let (kind, response): (String, Option<String>) = sqlx::query_as(
        "SELECT kind, response FROM purchase_receipts WHERE request_id=$1::uuid AND uuid=$2",
    )
    .bind(&body.request_id)
    .bind(&body.uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?
    .ok_or(StatusCode::BAD_REQUEST)?;
    if body.queue && let Some(response) = &response {
        let receipt = serde_json::from_str(response).map_err(|e| internal_error(e))?;
        if let Some((quantity, spec)) = purchased_item(&kind, &body.request_id, &receipt) {
            let username: String = sqlx::query_scalar("SELECT username FROM player_stats WHERE uuid=$1")
                .bind(&body.uuid).fetch_optional(&mut *tx).await.map_err(|e| market_db(e))?.unwrap_or_default();
            queue_delivery(&mut tx, &purchase_task_id(&body.request_id), None, &body.uuid, &username, quantity, Parcel::Spec(spec)).await?;
        }
    }
    tx.commit().await.map_err(|e| market_db(e))?;
    match response {
        Some(response) => Ok(Json(serde_json::from_str(&response).map_err(|e| internal_error(e))?)),
        None => Err(StatusCode::GONE),
    }
}

#[derive(serde::Deserialize)]
pub(crate) struct BuyPrivateBlockRequest {
    pub(crate) uuid: String,
    pub(crate) username: String,
    #[serde(default)]
    pub(crate) request_id: Option<String>,
    /// Older plugin builds hand the item over by themselves.
    #[serde(default)]
    pub(crate) queue: bool,
}

pub(crate) async fn buy_private_block(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<BuyPrivateBlockRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid) || !is_minecraft_username(&body.username) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    lock_economy(&mut tx).await?;
    let request = body.request_id.as_deref();
    let kind = "private_block";
    if let Some(receipt) = purchase_receipt(&mut tx, request, &body.uuid, kind).await? {
        return Ok(Json(receipt));
    }
    if body.queue {
        ensure_delivery_room(&mut tx, &body.uuid).await?;
    }
    grant_starter(&mut tx, &body.uuid, &body.username).await?;

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM private_blocks WHERE uuid=$1")
        .bind(&body.uuid)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;

    if count >= 3 {
        return Err(StatusCode::CONFLICT);
    }

    let block_index = (count + 1) as i32;
    let price = PRIVATE_BLOCK_PRICES[count as usize];

    coin_reason(&mut tx, "private_block_buy", &format!("{}:{}", body.uuid, block_index)).await?;
    let balance: Option<i64> = sqlx::query_scalar(
        "UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1 AND coins>=$2+$3 RETURNING coins",
    )
    .bind(&body.uuid)
    .bind(price)
    .bind(private_block_reserve(block_index))
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;

    if balance.is_none() {
        return Err(StatusCode::PAYMENT_REQUIRED);
    }

    let id: String = sqlx::query_scalar(
        "INSERT INTO private_blocks (uuid, block_index, placed) VALUES ($1, $2, false) RETURNING id::text",
    )
    .bind(&body.uuid)
    .bind(block_index)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;

    let receipt = serde_json::json!({
        "id": id,
        "block_index": block_index,
        "price": price,
        "remaining_coins": balance.unwrap()
    });
    save_purchase(&mut tx, request, &body.uuid, &body.username, body.queue, kind, &receipt).await?;
    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(Json(receipt))
}

#[derive(serde::Deserialize)]
pub(crate) struct TeleportPrivateBlockRequest {
    pub(crate) uuid: String,
    pub(crate) username: String,
    #[serde(default)]
    pub(crate) request_id: Option<String>,
    pub(crate) block_index: i32,
}

pub(crate) async fn teleport_private_block(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<TeleportPrivateBlockRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid) || !is_minecraft_username(&body.username) || !(1..=3).contains(&body.block_index) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    lock_economy(&mut tx).await?;
    let request = body.request_id.as_deref();
    let kind = &format!("teleport:{}", body.block_index);
    if let Some(receipt) = purchase_receipt(&mut tx, request, &body.uuid, kind).await? {
        return Ok(Json(receipt));
    }
    grant_starter(&mut tx, &body.uuid, &body.username).await?;

    let cluster_rows = load_player_cluster_rows_tx(&mut tx, &body.uuid).await?;
    let target = match cluster_rows.iter().find(|r| r.block_index == body.block_index) {
        Some(r) => r,
        None => return Err(StatusCode::NOT_FOUND),
    };

    if !target.placed {
        return Err(StatusCode::BAD_REQUEST);
    }

    let clusters = compute_player_clusters(&cluster_rows);
    let effective_fuel = clusters
        .get(&body.block_index)
        .map(|m| m.effective_fuel_seconds)
        .unwrap_or(target.fuel_seconds);

    if effective_fuel <= 0 {
        return Err(StatusCode::FORBIDDEN);
    }

    let coord_row = sqlx::query(
        "SELECT world, x, y, z FROM private_blocks WHERE uuid=$1 AND block_index=$2 FOR UPDATE",
    )
    .bind(&body.uuid)
    .bind(body.block_index)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?
    .ok_or(StatusCode::NOT_FOUND)?;

    let world: Option<String> = coord_row.get("world");
    let x: Option<i32> = coord_row.get("x");
    let y: Option<i32> = coord_row.get("y");
    let z: Option<i32> = coord_row.get("z");

    let (Some(world), Some(x), Some(y), Some(z)) = (world, x, y, z) else {
        return Err(StatusCode::BAD_REQUEST);
    };

    let price = ECONOMY_TRAVEL_PRICE;
    coin_reason(&mut tx, "private_teleport", &format!("{}:{}", body.uuid, body.block_index)).await?;
    let balance: Option<i64> = sqlx::query_scalar(
        "UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1 AND coins>=$2+$3 RETURNING coins",
    )
    .bind(&body.uuid)
    .bind(price)
    .bind(ECONOMY_SERVICE_RESERVE)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;

    if balance.is_none() {
        return Err(StatusCode::PAYMENT_REQUIRED);
    }

    let receipt = serde_json::json!({
        "block_index": body.block_index,
        "world": world,
        "x": x,
        "y": y,
        "z": z,
        "price": price,
        "remaining_coins": balance.unwrap()
    });
    save_purchase(&mut tx, request, &body.uuid, "", false, kind, &receipt).await?;
    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(Json(receipt))
}

#[derive(serde::Deserialize, Default)]
pub(crate) struct ListPrivateBlocksQuery {
    pub(crate) uuid: Option<String>,
    #[serde(default)]
    pub(crate) all: bool,
}

pub(crate) async fn list_private_blocks(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    axum::extract::Query(query): axum::extract::Query<ListPrivateBlocksQuery>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;

    let rows = if let Some(target_uuid) = query.uuid.as_deref().filter(|s| !s.is_empty()) {
        if !is_uuid(target_uuid) {
            return Err(StatusCode::BAD_REQUEST);
        }
        sqlx::query(
            "SELECT p.id::text AS id, p.uuid, coalesce(s.username, p.uuid) AS username, p.block_index, p.world, p.x, p.y, p.z, p.placed, p.radius, p.fuel_seconds, p.fuel_tier, p.tier_1_seconds, p.tier_2_seconds, p.tier_3_seconds, p.tier_4_seconds, p.members, p.clan_can_build, p.clan_can_containers FROM private_blocks p LEFT JOIN player_stats s ON s.uuid = p.uuid WHERE p.uuid=$1 ORDER BY p.block_index ASC",
        )
        .bind(target_uuid)
        .fetch_all(&pool)
        .await
        .map_err(|e| market_db(e))?
    } else if query.all {
        sqlx::query(
            "SELECT p.id::text AS id, p.uuid, coalesce(s.username, p.uuid) AS username, p.block_index, p.world, p.x, p.y, p.z, p.placed, p.radius, p.fuel_seconds, p.fuel_tier, p.tier_1_seconds, p.tier_2_seconds, p.tier_3_seconds, p.tier_4_seconds, p.members, p.clan_can_build, p.clan_can_containers FROM private_blocks p LEFT JOIN player_stats s ON s.uuid = p.uuid ORDER BY p.uuid, p.block_index ASC",
        )
        .fetch_all(&pool)
        .await
        .map_err(|e| market_db(e))?
    } else {
        sqlx::query(
            "SELECT p.id::text AS id, p.uuid, coalesce(s.username, p.uuid) AS username, p.block_index, p.world, p.x, p.y, p.z, p.placed, p.radius, p.fuel_seconds, p.fuel_tier, p.tier_1_seconds, p.tier_2_seconds, p.tier_3_seconds, p.tier_4_seconds, p.members, p.clan_can_build, p.clan_can_containers FROM private_blocks p LEFT JOIN player_stats s ON s.uuid = p.uuid WHERE p.placed=true ORDER BY p.uuid, p.block_index ASC",
        )
        .fetch_all(&pool)
        .await
        .map_err(|e| market_db(e))?
    };

    let mut by_owner = std::collections::HashMap::<String, Vec<PrivateClusterRow>>::new();
    for r in &rows {
        let owner: String = r.get("uuid");
        by_owner.entry(owner).or_default().push(row_to_cluster_row(r));
    }
    let mut cluster_by_owner = std::collections::HashMap::<String, std::collections::HashMap<i32, PrivateClusterMeta>>::new();
    for (owner, owner_rows) in by_owner {
        cluster_by_owner.insert(owner, compute_player_clusters(&owner_rows));
    }

    let mut blocks = Vec::new();
    for r in rows {
        let owner: String = r.get("uuid");
        let block_index: i32 = r.get("block_index");
        let radius: i32 = r.get("radius");
        let size = radius_to_size(radius);
        let fuel_seconds: i64 = r.get("fuel_seconds");
        let cluster_meta = cluster_by_owner
            .get(&owner)
            .and_then(|m| m.get(&block_index))
            .copied();
        let cluster_primary_index = cluster_meta.map(|m| m.primary_index).unwrap_or(block_index);
        let cluster_core_count = cluster_meta.map(|m| m.core_count as i32).unwrap_or(1);
        let effective_fuel_seconds = cluster_meta.map(|m| m.effective_fuel_seconds).unwrap_or(fuel_seconds);
        let effective_radius = cluster_meta.map(|m| m.effective_radius).unwrap_or(radius);
        let effective_size = radius_to_size(effective_radius);
        blocks.push(serde_json::json!({
            "id": r.get::<String, _>("id"),
            "uuid": owner,
            "username": r.get::<String, _>("username"),
            "block_index": block_index,
            "world": r.get::<String, _>("world"),
            "x": r.get::<i32, _>("x"),
            "y": r.get::<i32, _>("y"),
            "z": r.get::<i32, _>("z"),
            "placed": r.get::<bool, _>("placed"),
            "radius": radius,
            "size": size,
            "fuel_seconds": fuel_seconds,
            "fuel_tier": r.get::<i32, _>("fuel_tier"),
            "tier_1_seconds": r.get::<i64, _>("tier_1_seconds"),
            "tier_2_seconds": r.get::<i64, _>("tier_2_seconds"),
            "tier_3_seconds": r.get::<i64, _>("tier_3_seconds"),
            "tier_4_seconds": r.get::<i64, _>("tier_4_seconds"),
            "members": r.get::<serde_json::Value, _>("members"),
            "clan_can_build": r.get::<bool, _>("clan_can_build"),
            "clan_can_containers": r.get::<bool, _>("clan_can_containers"),
            "cluster_primary_index": cluster_primary_index,
            "cluster_core_count": cluster_core_count,
            "effective_fuel_seconds": effective_fuel_seconds,
            "effective_radius": effective_radius,
            "effective_size": effective_size
        }));
    }
    Ok(Json(serde_json::Value::Array(blocks)))
}

#[derive(serde::Deserialize)]
pub(crate) struct SyncPrivateBlockRequest {
    pub(crate) uuid: String,
    pub(crate) block_index: i32,
    pub(crate) world: String,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) z: i32,
    pub(crate) placed: bool,
    pub(crate) radius: i32,
    pub(crate) fuel_seconds: i64,
    pub(crate) fuel_tier: i32,
    #[serde(default)]
    pub(crate) tier_1_seconds: i64,
    #[serde(default)]
    pub(crate) tier_2_seconds: i64,
    #[serde(default)]
    pub(crate) tier_3_seconds: i64,
    #[serde(default)]
    pub(crate) tier_4_seconds: i64,
    pub(crate) members: serde_json::Value,
    #[serde(default)]
    pub(crate) sync_mode: Option<String>,
    #[serde(default)]
    pub(crate) delta_tier_1_seconds: i64,
    #[serde(default)]
    pub(crate) delta_tier_2_seconds: i64,
    #[serde(default)]
    pub(crate) delta_tier_3_seconds: i64,
    #[serde(default)]
    pub(crate) delta_tier_4_seconds: i64,
}

pub(crate) async fn sync_private_block(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<SyncPrivateBlockRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    live::note("privates", Audience::Player(body.uuid.to_lowercase()));
    if !is_uuid(&body.uuid) || !(1..=3).contains(&body.block_index) {
        return Err(StatusCode::BAD_REQUEST);
    }

    match body.sync_mode.as_deref() {
        None | Some("full") => {
            if !matches!(body.radius, 8 | 16 | 32 | 40 | 48 | 64 | 80 | 96 | 120 | 128 | 160 | 200 | 240)
                || !(1..=4).contains(&body.fuel_tier)
                || body.fuel_seconds < 0
                || body.tier_1_seconds < 0
                || body.tier_2_seconds < 0
                || body.tier_3_seconds < 0
                || body.tier_4_seconds < 0
            {
                return Err(StatusCode::BAD_REQUEST);
            }

            let (t1, t2, t3, t4) = if body.tier_1_seconds == 0
                && body.tier_2_seconds == 0
                && body.tier_3_seconds == 0
                && body.tier_4_seconds == 0
                && body.fuel_seconds > 0
            {
                match body.fuel_tier {
                    1 => (body.fuel_seconds, 0, 0, 0),
                    2 => (0, body.fuel_seconds, 0, 0),
                    3 => (0, 0, body.fuel_seconds, 0),
                    4 => (0, 0, 0, body.fuel_seconds),
                    _ => (body.fuel_seconds, 0, 0, 0),
                }
            } else {
                (
                    body.tier_1_seconds,
                    body.tier_2_seconds,
                    body.tier_3_seconds,
                    body.tier_4_seconds,
                )
            };

            let total_fuel = t1 + t2 + t3 + t4;

            let res = sqlx::query(
                "UPDATE private_blocks SET world=$3, x=$4, y=$5, z=$6, placed=$7, radius=$8, fuel_seconds=$9, fuel_tier=$10, tier_1_seconds=$11, tier_2_seconds=$12, tier_3_seconds=$13, tier_4_seconds=$14, members=$15, updated_at=now() WHERE uuid=$1 AND block_index=$2",
            )
            .bind(&body.uuid)
            .bind(body.block_index)
            .bind(&body.world)
            .bind(body.x)
            .bind(body.y)
            .bind(body.z)
            .bind(body.placed)
            .bind(body.radius)
            .bind(total_fuel)
            .bind(body.fuel_tier)
            .bind(t1)
            .bind(t2)
            .bind(t3)
            .bind(t4)
            .bind(&body.members)
            .execute(&pool)
            .await
            .map_err(|e| market_db(e))?;

            if res.rows_affected() == 0 {
                return Err(StatusCode::NOT_FOUND);
            }
            Ok(StatusCode::OK)
        }
        Some("members") => {
            if !body.members.is_array() {
                return Err(StatusCode::BAD_REQUEST);
            }
            let res = sqlx::query(
                "UPDATE private_blocks SET members=$3, updated_at=now() WHERE uuid=$1 AND block_index=$2",
            )
            .bind(&body.uuid)
            .bind(body.block_index)
            .bind(&body.members)
            .execute(&pool)
            .await
            .map_err(|e| market_db(e))?;
            if res.rows_affected() == 0 {
                return Err(StatusCode::NOT_FOUND);
            }
            Ok(StatusCode::OK)
        }
        Some("burn_delta") | Some("fuel_delta") => {
            let is_burn = body.sync_mode.as_deref() == Some("burn_delta");
            if is_burn
                && (body.delta_tier_1_seconds < 0
                    || body.delta_tier_2_seconds < 0
                    || body.delta_tier_3_seconds < 0
                    || body.delta_tier_4_seconds < 0)
            {
                return Err(StatusCode::BAD_REQUEST);
            }
            let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
            let mut rows = load_player_cluster_rows_tx(&mut tx, &body.uuid).await?;
            let Some(pos) = rows.iter().position(|r| r.block_index == body.block_index) else {
                return Err(StatusCode::NOT_FOUND);
            };
            let clusters = compute_player_clusters(&rows);
            let core_count = if rows[pos].placed {
                clusters.get(&body.block_index).map(|m| m.core_count).unwrap_or(1)
            } else {
                1
            };

            let r = &mut rows[pos];
            let (mut t1, mut t2, mut t3, mut t4) =
                effective_tier_buckets(r.fuel_seconds, r.fuel_tier, r.t1, r.t2, r.t3, r.t4);
            if is_burn {
                t1 = (t1 - body.delta_tier_1_seconds).max(0);
                t2 = (t2 - body.delta_tier_2_seconds).max(0);
                t3 = (t3 - body.delta_tier_3_seconds).max(0);
                t4 = (t4 - body.delta_tier_4_seconds).max(0);
            } else {
                t1 = (t1 + body.delta_tier_1_seconds).clamp(0, MAX_STORED_FUEL);
                t2 = (t2 + body.delta_tier_2_seconds).clamp(0, MAX_STORED_FUEL);
                t3 = (t3 + body.delta_tier_3_seconds).clamp(0, MAX_STORED_FUEL);
                t4 = (t4 + body.delta_tier_4_seconds).clamp(0, MAX_STORED_FUEL);
            }
            let new_fuel = t1 + t2 + t3 + t4;
            let new_tier = tier_from_buckets(t1, t2, t3, t4);
            let in_map = is_inside_rendered_map(&r.world, r.x, r.z);
            let new_radius = fuel_radius_for_cores_at(core_count, new_tier, in_map);

            sqlx::query(
                "UPDATE private_blocks
                    SET fuel_seconds=$3, fuel_tier=$4, radius=$5,
                        tier_1_seconds=$6, tier_2_seconds=$7, tier_3_seconds=$8, tier_4_seconds=$9,
                        updated_at=now()
                  WHERE uuid=$1 AND block_index=$2",
            )
            .bind(&body.uuid)
            .bind(body.block_index)
            .bind(new_fuel)
            .bind(new_tier)
            .bind(new_radius)
            .bind(t1)
            .bind(t2)
            .bind(t3)
            .bind(t4)
            .execute(&mut *tx)
            .await
            .map_err(|e| market_db(e))?;

            tx.commit().await.map_err(|e| market_db(e))?;
            Ok(StatusCode::OK)
        }
        Some("place") => {
            if body.world.trim().is_empty() {
                return Err(StatusCode::BAD_REQUEST);
            }
            let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
            let mut rows = load_player_cluster_rows_tx(&mut tx, &body.uuid).await?;
            let Some(pos) = rows.iter().position(|r| r.block_index == body.block_index) else {
                return Err(StatusCode::NOT_FOUND);
            };
            rows[pos].world = body.world.clone();
            rows[pos].x = body.x;
            rows[pos].z = body.z;
            rows[pos].placed = true;
            rows[pos].radius = rows[pos].radius.max(8);

            sqlx::query(
                "UPDATE private_blocks SET world=$3, x=$4, y=$5, z=$6, placed=true, updated_at=now() WHERE uuid=$1 AND block_index=$2",
            )
            .bind(&body.uuid)
            .bind(body.block_index)
            .bind(&body.world)
            .bind(body.x)
            .bind(body.y)
            .bind(body.z)
            .execute(&mut *tx)
            .await
            .map_err(|e| market_db(e))?;

            reconcile_cluster_fuel_in_tx(&mut tx, &body.uuid, &mut rows).await?;
            tx.commit().await.map_err(|e| market_db(e))?;
            Ok(StatusCode::OK)
        }
        Some("dismantle") => {
            let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
            let mut rows = load_player_cluster_rows_tx(&mut tx, &body.uuid).await?;
            let Some(pos) = rows.iter().position(|r| r.block_index == body.block_index) else {
                return Err(StatusCode::NOT_FOUND);
            };
            let clusters_before = compute_player_clusters(&rows);
            if rows[pos].placed {
                if let Some(meta) = clusters_before.get(&body.block_index).copied() {
                    if meta.core_count >= 2 && meta.primary_index == body.block_index {
                        let (bt1, bt2, bt3, bt4) = effective_tier_buckets(
                            rows[pos].fuel_seconds,
                            rows[pos].fuel_tier,
                            rows[pos].t1,
                            rows[pos].t2,
                            rows[pos].t3,
                            rows[pos].t4,
                        );
                        if bt1 + bt2 + bt3 + bt4 > 0 {
                            if let Some(next_idx) = rows
                                .iter()
                                .filter(|r| {
                                    r.placed
                                        && r.block_index != body.block_index
                                        && clusters_before
                                            .get(&r.block_index)
                                            .is_some_and(|m| m.primary_index == meta.primary_index)
                                })
                                .map(|r| r.block_index)
                                .min()
                            {
                                if let Some(next_row) = rows.iter_mut().find(|r| r.block_index == next_idx) {
                                    let (nt1, nt2, nt3, nt4) = effective_tier_buckets(
                                        next_row.fuel_seconds,
                                        next_row.fuel_tier,
                                        next_row.t1,
                                        next_row.t2,
                                        next_row.t3,
                                        next_row.t4,
                                    );
                                    next_row.t1 = (nt1 + bt1).min(MAX_STORED_FUEL);
                                    next_row.t2 = (nt2 + bt2).min(MAX_STORED_FUEL);
                                    next_row.t3 = (nt3 + bt3).min(MAX_STORED_FUEL);
                                    next_row.t4 = (nt4 + bt4).min(MAX_STORED_FUEL);
                                    next_row.fuel_seconds = next_row.t1 + next_row.t2 + next_row.t3 + next_row.t4;
                                    next_row.fuel_tier = tier_from_buckets(next_row.t1, next_row.t2, next_row.t3, next_row.t4);
                                }
                                rows[pos].t1 = 0;
                                rows[pos].t2 = 0;
                                rows[pos].t3 = 0;
                                rows[pos].t4 = 0;
                                rows[pos].fuel_seconds = 0;
                                rows[pos].fuel_tier = 1;
                            }
                        }
                    }
                }
            }

            rows[pos].placed = false;
            rows[pos].radius = 8;
            let dismantled = &rows[pos];
            let (dt1, dt2, dt3, dt4) = effective_tier_buckets(
                dismantled.fuel_seconds,
                dismantled.fuel_tier,
                dismantled.t1,
                dismantled.t2,
                dismantled.t3,
                dismantled.t4,
            );
            let d_total = dt1 + dt2 + dt3 + dt4;
            let d_tier = tier_from_buckets(dt1, dt2, dt3, dt4);
            let d_in_map = is_inside_rendered_map(&dismantled.world, dismantled.x, dismantled.z);
            let d_rad = fuel_radius_for_cores_at(1, d_tier, d_in_map);
            sqlx::query(
                "UPDATE private_blocks
                    SET placed=false, radius=$3, fuel_seconds=$4, fuel_tier=$5,
                        tier_1_seconds=$6, tier_2_seconds=$7, tier_3_seconds=$8, tier_4_seconds=$9,
                        updated_at=now()
                  WHERE uuid=$1 AND block_index=$2",
            )
            .bind(&body.uuid)
            .bind(body.block_index)
            .bind(d_rad)
            .bind(d_total)
            .bind(d_tier)
            .bind(dt1)
            .bind(dt2)
            .bind(dt3)
            .bind(dt4)
            .execute(&mut *tx)
            .await
            .map_err(|e| market_db(e))?;

            reconcile_cluster_fuel_in_tx(&mut tx, &body.uuid, &mut rows).await?;
            tx.commit().await.map_err(|e| market_db(e))?;
            Ok(StatusCode::OK)
        }
        Some(_) => Err(StatusCode::BAD_REQUEST),
    }
}

pub(crate) async fn resolve_member_profiles(
    pool: &sqlx::PgPool,
    member_uuids: &[String],
) -> Result<Vec<serde_json::Value>, StatusCode> {
    if member_uuids.is_empty() {
        return Ok(Vec::new());
    }
    let mut name_map = std::collections::HashMap::<String, String>::new();
    let rows = sqlx::query(
        "SELECT u.member_uuid, COALESCE(ps.username, ma.username, u.member_uuid) AS username
           FROM unnest($1::text[]) AS u(member_uuid)
           LEFT JOIN player_stats ps ON lower(ps.uuid) = lower(u.member_uuid)
           LEFT JOIN minecraft_accounts ma ON lower(ma.uuid) = lower(u.member_uuid)",
    )
    .bind(member_uuids)
    .fetch_all(pool)
    .await
    .map_err(|e| market_db(e))?;
    for row in rows {
        let mu: String = row.get("member_uuid");
        let uname: String = row.get("username");
        name_map.insert(mu.to_lowercase(), uname);
    }
    Ok(member_uuids
        .iter()
        .map(|mu| {
            let username = name_map
                .get(&mu.to_lowercase())
                .cloned()
                .unwrap_or_else(|| mu.clone());
            serde_json::json!({
                "uuid": mu,
                "username": username,
            })
        })
        .collect())
}

pub(crate) async fn get_player_privates(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(uuid): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let uuid = uuid.to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM minecraft_accounts WHERE uuid=$1 AND user_id=$2)",
    )
    .bind(&uuid)
    .bind(user_id)
    .fetch_one(&pool)
    .await
    .map_err(|e| market_db(e))?;
    if !exists {
        return Err(StatusCode::NOT_FOUND);
    }

    let rows = sqlx::query(
        "SELECT p.id::text AS id, p.block_index, p.world, p.x, p.y, p.z, p.placed, p.radius, p.fuel_seconds, p.fuel_tier, p.tier_1_seconds, p.tier_2_seconds, p.tier_3_seconds, p.tier_4_seconds, p.members, p.clan_can_build, p.clan_can_containers, p.updated_at::text AS updated_at FROM private_blocks p WHERE p.uuid=$1 ORDER BY p.block_index ASC",
    )
    .bind(&uuid)
    .fetch_all(&pool)
    .await
    .map_err(|e| market_db(e))?;

    let cluster_rows: Vec<PrivateClusterRow> = rows.iter().map(row_to_cluster_row).collect();
    let clusters = compute_player_clusters(&cluster_rows);

    let mut blocks = Vec::new();
    for r in rows {
        let block_index: i32 = r.get("block_index");
        let radius: i32 = r.get("radius");
        let size = radius_to_size(radius);
        let fuel_seconds: i64 = r.get("fuel_seconds");
        let cluster_meta = clusters.get(&block_index).copied();
        let cluster_primary_index = cluster_meta.map(|m| m.primary_index).unwrap_or(block_index);
        let cluster_core_count = cluster_meta.map(|m| m.core_count as i32).unwrap_or(1);
        let effective_fuel_seconds = cluster_meta.map(|m| m.effective_fuel_seconds).unwrap_or(fuel_seconds);
        let effective_radius = cluster_meta.map(|m| m.effective_radius).unwrap_or(radius);
        let effective_size = radius_to_size(effective_radius);
        let members_val = r.get::<serde_json::Value, _>("members");
        let member_uuids: Vec<String> = members_val
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let member_profiles = resolve_member_profiles(&pool, &member_uuids).await?;
        blocks.push(serde_json::json!({
            "id": r.get::<String, _>("id"),
            "block_index": block_index,
            "world": r.get::<String, _>("world"),
            "x": r.get::<i32, _>("x"),
            "y": r.get::<i32, _>("y"),
            "z": r.get::<i32, _>("z"),
            "placed": r.get::<bool, _>("placed"),
            "radius": radius,
            "size": size,
            "fuel_seconds": fuel_seconds,
            "fuel_tier": r.get::<i32, _>("fuel_tier"),
            "tier_1_seconds": r.get::<i64, _>("tier_1_seconds"),
            "tier_2_seconds": r.get::<i64, _>("tier_2_seconds"),
            "tier_3_seconds": r.get::<i64, _>("tier_3_seconds"),
            "tier_4_seconds": r.get::<i64, _>("tier_4_seconds"),
            "members": members_val,
            "member_profiles": member_profiles,
            "clan_can_build": r.get::<bool, _>("clan_can_build"),
            "clan_can_containers": r.get::<bool, _>("clan_can_containers"),
            "cluster_primary_index": cluster_primary_index,
            "cluster_core_count": cluster_core_count,
            "effective_fuel_seconds": effective_fuel_seconds,
            "effective_radius": effective_radius,
            "effective_size": effective_size,
            "updated_at": r.get::<String, _>("updated_at")
        }));
    }
    Ok(Json(serde_json::Value::Array(blocks)))
}

#[derive(serde::Deserialize)]
pub(crate) struct UpdatePrivateMembersInput {
    pub(crate) action: String,
    #[serde(alias = "username")]
    pub(crate) target: String,
}

pub(crate) async fn update_player_private_members(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path((uuid, block_index)): Path<(String, i32)>,
    Json(input): Json<UpdatePrivateMembersInput>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let uuid = uuid.to_lowercase();
    if !is_uuid(&uuid) || !(1..=3).contains(&block_index) {
        return Err(StatusCode::BAD_REQUEST);
    }
    live::note("privates", Audience::Player(uuid.clone()));
    let action = input.action.trim().to_ascii_lowercase();
    if action != "add" && action != "remove" {
        return Err(StatusCode::BAD_REQUEST);
    }
    let target = input.target.trim();
    if target.is_empty() || target.len() > 64 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let owns_account: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM minecraft_accounts WHERE uuid=$1 AND user_id=$2)",
    )
    .bind(&uuid)
    .bind(user_id)
    .fetch_one(&pool)
    .await
    .map_err(|e| market_db(e))?;
    if !owns_account {
        return Err(StatusCode::NOT_FOUND);
    }

    let target_uuid: Option<String> = if is_uuid(&target.to_lowercase()) {
        Some(target.to_lowercase())
    } else {
        let stripped = target.trim_start_matches('.').to_lowercase();
        sqlx::query_scalar(
            "SELECT uuid FROM (
               SELECT uuid FROM player_stats
                WHERE lower(username) = lower($1) OR lower(ltrim(username, '.')) = $2
               UNION ALL
               SELECT uuid FROM minecraft_accounts
                WHERE lower(username) = lower($1) OR lower(ltrim(username, '.')) = $2
             ) m
             LIMIT 1",
        )
        .bind(target)
        .bind(&stripped)
        .fetch_optional(&pool)
        .await
        .map_err(|e| market_db(e))?
        .map(|s: String| s.to_lowercase())
    };

    let Some(target_uuid) = target_uuid else {
        return Err(StatusCode::NOT_FOUND);
    };

    if target_uuid == uuid {
        return Err(StatusCode::BAD_REQUEST);
    }

    let row = sqlx::query(
        "SELECT members FROM private_blocks WHERE uuid=$1 AND block_index=$2",
    )
    .bind(&uuid)
    .bind(block_index)
    .fetch_optional(&pool)
    .await
    .map_err(|e| market_db(e))?;

    let Some(row) = row else {
        return Err(StatusCode::NOT_FOUND);
    };

    let current_val: serde_json::Value = row.get("members");
    let mut members: Vec<String> = current_val
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();

    if action == "add" {
        if !members.iter().any(|m| m.eq_ignore_ascii_case(&target_uuid)) {
            if members.len() >= 20 {
                return Err(StatusCode::UNPROCESSABLE_ENTITY);
            }
            members.push(target_uuid);
        }
    } else {
        members.retain(|m| !m.eq_ignore_ascii_case(&target_uuid));
    }

    let next_json = serde_json::to_value(&members).map_err(|e| internal_error(e))?;
    sqlx::query(
        "UPDATE private_blocks SET members=$1, updated_at=now() WHERE uuid=$2 AND block_index=$3",
    )
    .bind(&next_json)
    .bind(&uuid)
    .bind(block_index)
    .execute(&pool)
    .await
    .map_err(|e| market_db(e))?;

    let profiles = resolve_member_profiles(&pool, &members).await?;
    Ok(Json(serde_json::json!({
        "members": members,
        "member_profiles": profiles,
    })))
}

#[derive(serde::Deserialize)]
pub(crate) struct PrivateClanAccessInput {
    pub(crate) clan_can_build: bool,
    pub(crate) clan_can_containers: bool,
}

pub(crate) async fn update_player_private_clan_access(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path((uuid, block_index)): Path<(String, i32)>,
    Json(body): Json<PrivateClanAccessInput>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let uuid = uuid.trim().to_ascii_lowercase();
    if !is_uuid(&uuid) || !(1..=3).contains(&block_index) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let owned: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM minecraft_accounts WHERE user_id=$1 AND uuid=$2)",
    )
    .bind(user_id)
    .bind(&uuid)
    .fetch_one(&pool)
    .await
    .map_err(|e| market_db(e))?;
    if !owned {
        return Err(StatusCode::FORBIDDEN);
    }

    let updated = sqlx::query(
        "UPDATE private_blocks SET clan_can_build=$1, clan_can_containers=$2, updated_at=now()
         WHERE uuid=$3 AND block_index=$4",
    )
    .bind(body.clan_can_build)
    .bind(body.clan_can_containers)
    .bind(&uuid)
    .bind(block_index)
    .execute(&pool)
    .await
    .map_err(|e| market_db(e))?;
    if updated.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }

    Ok(Json(serde_json::json!({
        "clan_can_build": body.clan_can_build,
        "clan_can_containers": body.clan_can_containers,
    })))
}

#[derive(serde::Deserialize)]
pub(crate) struct DepositFuelInput {
    pub(crate) slot: usize,
    #[serde(default = "default_amount_one")]
    pub(crate) amount: i32,
}

pub(crate) fn detect_fuel_tier(item: &serde_json::Value) -> Option<i32> {
    if let Some(tier_val) = item.get("fuel_tier").and_then(|v| v.as_i64()) {
        return (1..=4).contains(&tier_val).then_some(tier_val as i32);
    }
    let key = item["key"].as_str().unwrap_or("");
    let display = item["display_name"].as_str().unwrap_or("");
    let has_enchants = item
        .get("enchantments")
        .and_then(|v| v.as_object())
        .is_some_and(|m| !m.is_empty());
    if has_enchants {
        return None;
    }
    match (key, display) {
        ("minecraft:raw_copper", "[Tier 1 Fuel: Ember Shard]") => Some(1),
        ("minecraft:prismarine_crystals", "[Tier 2 Fuel: Cobalt Crystal]") => Some(2),
        ("minecraft:redstone", "[Tier 3 Fuel: Crimson Core]") => Some(3),
        ("minecraft:echo_shard", "[Tier 4 Fuel: Astral Void Crystal]") => Some(4),
        _ => None,
    }
}

pub(crate) const MAX_STORED_FUEL: i64 = 72 * 3600;

pub(crate) async fn has_pending_inventory_op(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    uuid: &str,
) -> Result<bool, StatusCode> {
    sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM inventory_deletions WHERE uuid=$1 AND status='pending')
             OR EXISTS(SELECT 1 FROM market_tasks WHERE uuid=$1 AND status='pending')",
    )
    .bind(uuid)
    .fetch_one(&mut **tx)
    .await
    .map_err(|e| market_db(e))
}

pub(crate) fn fuel_duration(tier: i32) -> i64 {
    match tier {
        1 => 7200,
        2 => 10800,
        3 => 14400,
        4 => 21600,
        _ => 0,
    }
}

/// Whole crystals a tank still takes. One always fits while the tank is not full.
pub(crate) fn crystals_that_fit(stored_seconds: i64, tier: i32) -> i64 {
    let per_crystal = fuel_duration(tier);
    let room = MAX_STORED_FUEL - stored_seconds;
    if per_crystal == 0 || room <= 0 { 0 } else { (room / per_crystal).max(1) }
}

pub(crate) fn is_inside_rendered_map(world: &str, x: i32, z: i32) -> bool {
    world == "world" && x.abs() <= 1000 && z.abs() <= 1000
}

pub(crate) fn fuel_radius_for_cores(core_count: usize, tier: i32) -> i32 {
    fuel_radius_for_cores_at(core_count, tier, true)
}

pub(crate) fn fuel_radius_for_cores_at(core_count: usize, tier: i32, inside_rendered_map: bool) -> i32 {
    if inside_rendered_map {
        return match (core_count.clamp(1, 3), tier) {
            (1, 1) => 8,
            (1, 2) => 16,
            (1, 3) => 32,
            (1, 4) => 48,
            (2, 1) => 40,
            (2, 2) => 64,
            (2, 3) => 96,
            (2, 4) => 128,
            (3, 1) => 120,
            (3, 2) => 160,
            (3, 3) => 200,
            (3, 4) => 240,
            _ => 8,
        };
    }
    match (core_count.clamp(1, 3), tier) {
        (1, 1) => 8,
        (1, 2) => 16,
        (1, 3) => 24,
        (1, 4) => 40,
        (2, 1) => 16,
        (2, 2) => 32,
        (2, 3) => 48,
        (2, 4) => 56,
        (3, 1) => 32,
        (3, 2) => 48,
        (3, 3) => 64,
        (3, 4) => 80,
        _ => 8,
    }
}

#[allow(dead_code)]
pub(crate) fn fuel_radius(tier: i32) -> i32 {
    fuel_radius_for_cores(1, tier)
}

pub(crate) fn radius_to_size(radius: i32) -> i32 {
    2 * radius
}

#[derive(Clone, Debug)]
pub(crate) struct PrivateClusterRow {
    pub(crate) block_index: i32,
    pub(crate) world: String,
    pub(crate) x: i32,
    pub(crate) z: i32,
    pub(crate) placed: bool,
    pub(crate) radius: i32,
    pub(crate) fuel_seconds: i64,
    pub(crate) fuel_tier: i32,
    pub(crate) t1: i64,
    pub(crate) t2: i64,
    pub(crate) t3: i64,
    pub(crate) t4: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PrivateClusterMeta {
    pub(crate) primary_index: i32,
    pub(crate) core_count: usize,
    pub(crate) effective_fuel_seconds: i64,
    pub(crate) effective_fuel_tier: i32,
    pub(crate) effective_radius: i32,
}

pub(crate) fn effective_tier_buckets(
    fuel_seconds: i64,
    fuel_tier: i32,
    t1: i64,
    t2: i64,
    t3: i64,
    t4: i64,
) -> (i64, i64, i64, i64) {
    let t1 = t1.max(0);
    let t2 = t2.max(0);
    let t3 = t3.max(0);
    let t4 = t4.max(0);
    if t1 == 0 && t2 == 0 && t3 == 0 && t4 == 0 && fuel_seconds > 0 {
        match fuel_tier {
            1 => (fuel_seconds, 0, 0, 0),
            2 => (0, fuel_seconds, 0, 0),
            3 => (0, 0, fuel_seconds, 0),
            4 => (0, 0, 0, fuel_seconds),
            _ => (fuel_seconds, 0, 0, 0),
        }
    } else {
        (t1, t2, t3, t4)
    }
}

pub(crate) fn tier_from_buckets(_t1: i64, t2: i64, t3: i64, t4: i64) -> i32 {
    if t4 > 0 {
        4
    } else if t3 > 0 {
        3
    } else if t2 > 0 {
        2
    } else {
        1
    }
}

pub(crate) fn row_to_cluster_row(r: &sqlx::postgres::PgRow) -> PrivateClusterRow {
    PrivateClusterRow {
        block_index: r.get("block_index"),
        world: r.get("world"),
        x: r.get("x"),
        z: r.get("z"),
        placed: r.get("placed"),
        radius: r.get("radius"),
        fuel_seconds: r.get("fuel_seconds"),
        fuel_tier: r.get("fuel_tier"),
        t1: r.get("tier_1_seconds"),
        t2: r.get("tier_2_seconds"),
        t3: r.get("tier_3_seconds"),
        t4: r.get("tier_4_seconds"),
    }
}

pub(crate) fn compute_player_clusters(rows: &[PrivateClusterRow]) -> std::collections::HashMap<i32, PrivateClusterMeta> {
    let mut result = std::collections::HashMap::new();
    let mut by_world = std::collections::HashMap::<&str, Vec<&PrivateClusterRow>>::new();
    for r in rows {
        if r.placed {
            by_world.entry(r.world.as_str()).or_default().push(r);
        } else {
            let (t1, t2, t3, t4) =
                effective_tier_buckets(r.fuel_seconds, r.fuel_tier, r.t1, r.t2, r.t3, r.t4);
            let total = t1 + t2 + t3 + t4;
            let tier = tier_from_buckets(t1, t2, t3, t4);
            result.insert(
                r.block_index,
                PrivateClusterMeta {
                    primary_index: r.block_index,
                    core_count: 1,
                    effective_fuel_seconds: total,
                    effective_fuel_tier: tier,
                    effective_radius: r.radius.max(8),
                },
            );
        }
    }

    for mut group in by_world.into_values() {
        group.sort_by_key(|c| c.block_index);
        let n = group.len();
        let mut visited = vec![false; n];
        for i in 0..n {
            if visited[i] {
                continue;
            }
            let mut comp = Vec::new();
            let mut queue = std::collections::VecDeque::new();
            queue.push_back(i);
            visited[i] = true;
            while let Some(cur) = queue.pop_front() {
                let a = group[cur];
                comp.push(a);
                let range_a = a.radius.max(8);
                for j in 0..n {
                    if visited[j] {
                        continue;
                    }
                    let b = group[j];
                    let range_b = b.radius.max(8);
                    let chebyshev = (a.x - b.x).abs().max((a.z - b.z).abs());
                    if chebyshev <= range_a + range_b {
                        visited[j] = true;
                        queue.push_back(j);
                    }
                }
            }
            comp.sort_by_key(|c| c.block_index);
            let primary_index = comp[0].block_index;
            let core_count = comp.len().clamp(1, 3);
            let (mut s1, mut s2, mut s3, mut s4) = (0_i64, 0_i64, 0_i64, 0_i64);
            for c in &comp {
                let (ct1, ct2, ct3, ct4) =
                    effective_tier_buckets(c.fuel_seconds, c.fuel_tier, c.t1, c.t2, c.t3, c.t4);
                s1 = (s1 + ct1).min(MAX_STORED_FUEL);
                s2 = (s2 + ct2).min(MAX_STORED_FUEL);
                s3 = (s3 + ct3).min(MAX_STORED_FUEL);
                s4 = (s4 + ct4).min(MAX_STORED_FUEL);
            }
            let effective_fuel_seconds = s1 + s2 + s3 + s4;
            let effective_fuel_tier = tier_from_buckets(s1, s2, s3, s4);
            let primary_in_map = is_inside_rendered_map(&comp[0].world, comp[0].x, comp[0].z);
            let effective_radius = fuel_radius_for_cores_at(core_count, effective_fuel_tier, primary_in_map);
            let meta = PrivateClusterMeta {
                primary_index,
                core_count,
                effective_fuel_seconds,
                effective_fuel_tier,
                effective_radius,
            };
            for c in comp {
                result.insert(c.block_index, meta);
            }
        }
    }

    result
}

pub(crate) async fn load_player_cluster_rows_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    uuid: &str,
) -> Result<Vec<PrivateClusterRow>, StatusCode> {
    let rows = sqlx::query(
        "SELECT block_index, world, x, z, placed, radius, fuel_seconds, fuel_tier,
                tier_1_seconds, tier_2_seconds, tier_3_seconds, tier_4_seconds
           FROM private_blocks
          WHERE uuid=$1
          ORDER BY block_index ASC
            FOR UPDATE",
    )
    .bind(uuid)
    .fetch_all(&mut **tx)
    .await
    .map_err(|e| market_db(e))?;
    Ok(rows.iter().map(row_to_cluster_row).collect())
}

pub(crate) async fn reconcile_cluster_fuel_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    uuid: &str,
    rows: &mut [PrivateClusterRow],
) -> Result<(), StatusCode> {
    let clusters = compute_player_clusters(rows);
    let mut by_primary = std::collections::HashMap::<i32, Vec<usize>>::new();
    for (idx, r) in rows.iter().enumerate() {
        if r.placed {
            let p_idx = clusters.get(&r.block_index).map(|m| m.primary_index).unwrap_or(r.block_index);
            by_primary.entry(p_idx).or_default().push(idx);
        }
    }

    for (primary_idx, indices) in by_primary {
        let core_count = indices.len().clamp(1, 3);
        let (mut s1, mut s2, mut s3, mut s4) = (0_i64, 0_i64, 0_i64, 0_i64);
        for &pos in &indices {
            let r = &rows[pos];
            let (ct1, ct2, ct3, ct4) =
                effective_tier_buckets(r.fuel_seconds, r.fuel_tier, r.t1, r.t2, r.t3, r.t4);
            s1 = (s1 + ct1).min(MAX_STORED_FUEL);
            s2 = (s2 + ct2).min(MAX_STORED_FUEL);
            s3 = (s3 + ct3).min(MAX_STORED_FUEL);
            s4 = (s4 + ct4).min(MAX_STORED_FUEL);
        }
        let p_total = s1 + s2 + s3 + s4;
        let p_tier = tier_from_buckets(s1, s2, s3, s4);
        let p_in_map = rows
            .iter()
            .find(|r| r.block_index == primary_idx)
            .map(|r| is_inside_rendered_map(&r.world, r.x, r.z))
            .unwrap_or(false);
        let p_rad = fuel_radius_for_cores_at(core_count, p_tier, p_in_map);

        for &pos in &indices {
            let is_primary = rows[pos].block_index == primary_idx;
            if is_primary {
                rows[pos].t1 = s1;
                rows[pos].t2 = s2;
                rows[pos].t3 = s3;
                rows[pos].t4 = s4;
                rows[pos].fuel_seconds = p_total;
                rows[pos].fuel_tier = p_tier;
                rows[pos].radius = p_rad;
                sqlx::query(
                    "UPDATE private_blocks
                        SET radius=$3, fuel_seconds=$4, fuel_tier=$5,
                            tier_1_seconds=$6, tier_2_seconds=$7, tier_3_seconds=$8, tier_4_seconds=$9,
                            updated_at=now()
                      WHERE uuid=$1 AND block_index=$2",
                )
                .bind(uuid)
                .bind(primary_idx)
                .bind(p_rad)
                .bind(p_total)
                .bind(p_tier)
                .bind(s1)
                .bind(s2)
                .bind(s3)
                .bind(s4)
                .execute(&mut **tx)
                .await
                .map_err(|e| market_db(e))?;
            } else {
                let sec_idx = rows[pos].block_index;
                rows[pos].t1 = 0;
                rows[pos].t2 = 0;
                rows[pos].t3 = 0;
                rows[pos].t4 = 0;
                rows[pos].fuel_seconds = 0;
                rows[pos].fuel_tier = 1;
                rows[pos].radius = fuel_radius_for_cores(1, 1);
                sqlx::query(
                    "UPDATE private_blocks
                        SET radius=$3, fuel_seconds=0, fuel_tier=1,
                            tier_1_seconds=0, tier_2_seconds=0, tier_3_seconds=0, tier_4_seconds=0,
                            updated_at=now()
                      WHERE uuid=$1 AND block_index=$2",
                )
                .bind(uuid)
                .bind(sec_idx)
                .bind(rows[pos].radius)
                .execute(&mut **tx)
                .await
                .map_err(|e| market_db(e))?;
            }
        }
    }
    Ok(())
}

pub(crate) async fn deposit_player_private_fuel(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path((uuid, block_index)): Path<(String, i32)>,
    Json(body): Json<DepositFuelInput>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let uuid = uuid.to_lowercase();
    if !is_uuid(&uuid) || !(1..=3).contains(&block_index) || body.slot >= 36 || !(1..=64).contains(&body.amount) {
        return Err(StatusCode::BAD_REQUEST);
    }
    live::note("privates", Audience::Player(uuid.clone()));
    live::note("inventory", Audience::Player(uuid.clone()));
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM minecraft_accounts WHERE uuid=$1 AND user_id=$2)",
    )
    .bind(&uuid)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;
    if !exists {
        return Err(StatusCode::NOT_FOUND);
    }

    let rows = load_player_cluster_rows_tx(&mut tx, &uuid).await?;
    let requested = match rows.iter().find(|r| r.block_index == block_index) {
        Some(r) => r,
        None => return Err(StatusCode::NOT_FOUND),
    };
    if !requested.placed {
        return Err(StatusCode::BAD_REQUEST);
    }
    let clusters = compute_player_clusters(&rows);
    let meta = clusters.get(&block_index).copied().unwrap_or(PrivateClusterMeta {
        primary_index: block_index,
        core_count: 1,
        effective_fuel_seconds: requested.fuel_seconds,
        effective_fuel_tier: requested.fuel_tier,
        effective_radius: requested.radius,
    });
    let target_block_index = meta.primary_index;
    let target_row = rows
        .iter()
        .find(|r| r.block_index == target_block_index)
        .unwrap_or(requested);

    let inv_row: Option<serde_json::Value> = sqlx::query_scalar(
        "SELECT slots FROM player_inventory WHERE uuid=$1 FOR UPDATE",
    )
    .bind(&uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;
    if has_pending_inventory_op(&mut tx, &uuid).await? {
        return Err(StatusCode::CONFLICT);
    }
    let slots = match inv_row {
        Some(s) if s.is_array() => s,
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    let slots_arr = slots.as_array().unwrap();
    if body.slot >= slots_arr.len() || slots_arr[body.slot].is_null() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let item = slots_arr[body.slot].clone();
    let crystal_tier = match detect_fuel_tier(&item) {
        Some(t) => t,
        None => return Err(StatusCode::BAD_REQUEST),
    };
    let fp = match item["fingerprint"].as_str() {
        Some(s) if s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()) => s,
        _ => return Err(StatusCode::BAD_REQUEST),
    };

    let (t1, t2, t3, t4) = effective_tier_buckets(
        target_row.fuel_seconds,
        target_row.fuel_tier,
        target_row.t1,
        target_row.t2,
        target_row.t3,
        target_row.t4,
    );

    let stored = match crystal_tier {
        1 => t1,
        2 => t2,
        3 => t3,
        4 => t4,
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    if i64::from(body.amount) > item["amount"].as_i64().unwrap_or(1) {
        return Err(StatusCode::BAD_REQUEST);
    }
    // Never take more crystals than fit.
    let amount = body.amount.min(crystals_that_fit(stored, crystal_tier) as i32);
    if amount < 1 {
        return Err(StatusCode::CONFLICT);
    }
    let added_seconds = fuel_duration(crystal_tier) * i64::from(amount);

    let req_id = new_session_token()?;
    sqlx::query(
        "INSERT INTO inventory_deletions(uuid, request_id, slot, fingerprint, quantity, fuel_block_index, fuel_tier, status)
         VALUES($1, $2, $3, $4, $5, $6, $7, 'pending')",
    )
    .bind(&uuid)
    .bind(&req_id)
    .bind(body.slot as i32)
    .bind(fp)
    .bind(amount)
    .bind(target_block_index)
    .bind(crystal_tier)
    .execute(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;

    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(Json(serde_json::json!({
        "status": "pending",
        "request_id": req_id,
        "target_block_index": target_block_index,
        "cluster_core_count": meta.core_count,
        "fuel_seconds": meta.effective_fuel_seconds,
        "fuel_tier": meta.effective_fuel_tier,
        "tier_1_seconds": t1,
        "tier_2_seconds": t2,
        "tier_3_seconds": t3,
        "tier_4_seconds": t4,
        "radius": meta.effective_radius,
        "size": radius_to_size(meta.effective_radius),
        "amount": amount,
        "added_seconds": added_seconds
    })))
}

#[derive(serde::Deserialize)]
pub(crate) struct WithdrawFuelInput {
    pub(crate) tier: i32,
    #[serde(default = "default_amount_one")]
    pub(crate) amount: i32,
}

pub(crate) fn default_amount_one() -> i32 {
    1
}

pub(crate) async fn withdraw_player_private_fuel(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path((uuid, block_index)): Path<(String, i32)>,
    Json(body): Json<WithdrawFuelInput>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let uuid = uuid.to_lowercase();
    if !is_uuid(&uuid)
        || !(1..=3).contains(&block_index)
        || !(1..=4).contains(&body.tier)
        || !(1..=64).contains(&body.amount)
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    live::note("privates", Audience::Player(uuid.clone()));
    live::note("inventory", Audience::Player(uuid.clone()));
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM minecraft_accounts WHERE uuid=$1 AND user_id=$2)",
    )
    .bind(&uuid)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;
    if !exists {
        return Err(StatusCode::NOT_FOUND);
    }

    let rows = load_player_cluster_rows_tx(&mut tx, &uuid).await?;
    let requested = match rows.iter().find(|r| r.block_index == block_index) {
        Some(r) => r,
        None => return Err(StatusCode::NOT_FOUND),
    };
    let clusters = compute_player_clusters(&rows);
    let (target_block_index, core_count) = if requested.placed {
        clusters
            .get(&block_index)
            .map(|m| (m.primary_index, m.core_count))
            .unwrap_or((block_index, 1))
    } else {
        (block_index, 1)
    };
    let target_row = rows
        .iter()
        .find(|r| r.block_index == target_block_index)
        .unwrap_or(requested);

    let (mut t1, mut t2, mut t3, mut t4) = effective_tier_buckets(
        target_row.fuel_seconds,
        target_row.fuel_tier,
        target_row.t1,
        target_row.t2,
        target_row.t3,
        target_row.t4,
    );

    let duration = fuel_duration(body.tier);
    let needed = duration * (body.amount as i64);

    let current_tier_seconds = match body.tier {
        1 => t1,
        2 => t2,
        3 => t3,
        4 => t4,
        _ => return Err(StatusCode::BAD_REQUEST),
    };

    if current_tier_seconds < needed {
        return Err(StatusCode::BAD_REQUEST);
    }

    let inv_row: Option<serde_json::Value> = sqlx::query_scalar(
        "SELECT slots FROM player_inventory WHERE uuid=$1 FOR UPDATE",
    )
    .bind(&uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;
    if has_pending_inventory_op(&mut tx, &uuid).await? {
        return Err(StatusCode::CONFLICT);
    }
    let slots = match inv_row {
        Some(s) if s.is_array() => s,
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    let slots_arr = slots.as_array().unwrap();

    let (item_key, item_name) = match body.tier {
        1 => ("minecraft:raw_copper", "[Tier 1 Fuel: Ember Shard]"),
        2 => ("minecraft:prismarine_crystals", "[Tier 2 Fuel: Cobalt Crystal]"),
        3 => ("minecraft:redstone", "[Tier 3 Fuel: Crimson Core]"),
        4 => ("minecraft:echo_shard", "[Tier 4 Fuel: Astral Void Crystal]"),
        _ => return Err(StatusCode::BAD_REQUEST),
    };

    let has_capacity = slots_arr.iter().take(36).any(|slot| {
        if slot.is_null() {
            return true;
        }
        if let Some(slot_obj) = slot.as_object() {
            if slot_obj.get("key").and_then(|k| k.as_str()) == Some(item_key)
                && slot_obj.get("display_name").and_then(|d| d.as_str()) == Some(item_name)
            {
                let cur_amt = slot_obj.get("amount").and_then(|a| a.as_i64()).unwrap_or(0);
                return cur_amt + (body.amount as i64) <= 64;
            }
        }
        false
    });

    if !has_capacity {
        return Err(StatusCode::CONFLICT);
    }

    match body.tier {
        1 => t1 -= needed,
        2 => t2 -= needed,
        3 => t3 -= needed,
        4 => t4 -= needed,
        _ => (),
    }

    let new_fuel_seconds = t1 + t2 + t3 + t4;
    let new_fuel_tier = tier_from_buckets(t1, t2, t3, t4);
    let in_map = is_inside_rendered_map(&target_row.world, target_row.x, target_row.z);
    let new_radius = fuel_radius_for_cores_at(core_count, new_fuel_tier, in_map);

    sqlx::query(
        "UPDATE private_blocks SET fuel_seconds=$3, fuel_tier=$4, radius=$5, tier_1_seconds=$6, tier_2_seconds=$7, tier_3_seconds=$8, tier_4_seconds=$9, updated_at=now() WHERE uuid=$1 AND block_index=$2",
    )
    .bind(&uuid)
    .bind(target_block_index)
    .bind(new_fuel_seconds)
    .bind(new_fuel_tier)
    .bind(new_radius)
    .bind(t1)
    .bind(t2)
    .bind(t3)
    .bind(t4)
    .execute(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;

    let username: String = sqlx::query_scalar("SELECT username FROM minecraft_accounts WHERE uuid=$1")
        .bind(&uuid).fetch_one(&mut *tx).await.map_err(|e| market_db(e))?;
    let crystals = serde_json::json!({ "kind": "fuel", "tier": body.tier });
    queue_delivery(&mut tx, &new_session_token()?, None, &uuid, &username, body.amount, Parcel::Spec(crystals)).await?;

    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(Json(serde_json::json!({
        "target_block_index": target_block_index,
        "cluster_core_count": core_count,
        "fuel_seconds": new_fuel_seconds,
        "fuel_tier": new_fuel_tier,
        "tier_1_seconds": t1,
        "tier_2_seconds": t2,
        "tier_3_seconds": t3,
        "tier_4_seconds": t4,
        "radius": new_radius,
        "size": radius_to_size(new_radius),
        "withdrawn_crystals": body.amount
    })))
}

#[derive(serde::Deserialize)]
pub(crate) struct BuyMinerPickaxeRequest {
    pub(crate) uuid: String,
    pub(crate) username: String,
    #[serde(default)]
    pub(crate) request_id: Option<String>,
    /// Older plugin builds hand the item over by themselves.
    #[serde(default)]
    pub(crate) queue: bool,
    pub(crate) tier: i32,
}

pub(crate) async fn buy_miner_pickaxe(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<BuyMinerPickaxeRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid)
        || !is_minecraft_username(&body.username)
        || !(1..=4).contains(&body.tier)
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let price = MINER_PICKAXE_PRICES[(body.tier - 1) as usize];
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    lock_economy(&mut tx).await?;
    let request = body.request_id.as_deref();
    let kind = &format!("pickaxe:{}", body.tier);
    if let Some(receipt) = purchase_receipt(&mut tx, request, &body.uuid, kind).await? {
        return Ok(Json(receipt));
    }
    if body.queue {
        ensure_delivery_room(&mut tx, &body.uuid).await?;
    }
    grant_starter(&mut tx, &body.uuid, &body.username).await?;

    coin_reason(&mut tx, "minershop_pickaxe", &format!("{}:tier{}", body.uuid, body.tier)).await?;
    let balance: Option<i64> = sqlx::query_scalar(
        "UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1 AND coins>=$2+$3 RETURNING coins",
    )
    .bind(&body.uuid)
    .bind(price)
    .bind(miner_pickaxe_reserve(body.tier))
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;

    if balance.is_none() {
        return Err(StatusCode::PAYMENT_REQUIRED);
    }

    let name = match body.tier {
        1 => "Apprentice Prospector Pickaxe",
        2 => "Surveyor Prospector Pickaxe",
        3 => "Excavator Prospector Pickaxe",
        4 => "Master Core Drill",
        _ => "Prospector Pickaxe",
    };
    let receipt = serde_json::json!({
        "tier": body.tier,
        "name": name,
        "price": price,
        "remaining_coins": balance.unwrap()
    });
    save_purchase(&mut tx, request, &body.uuid, &body.username, body.queue, kind, &receipt).await?;
    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(Json(receipt))
}

#[derive(serde::Deserialize)]
pub(crate) struct BuyBreachChargeRequest {
    pub(crate) uuid: String,
    pub(crate) username: String,
    #[serde(default)]
    pub(crate) request_id: Option<String>,
    /// Older plugin builds hand the item over by themselves.
    #[serde(default)]
    pub(crate) queue: bool,
}

pub(crate) async fn buy_breach_charge(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<BuyBreachChargeRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid) || !is_minecraft_username(&body.username) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let price = BREACH_CHARGE_PRICE;
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    lock_economy(&mut tx).await?;
    let request = body.request_id.as_deref();
    let kind = "breach_charge";
    if let Some(receipt) = purchase_receipt(&mut tx, request, &body.uuid, kind).await? {
        return Ok(Json(receipt));
    }
    if body.queue {
        ensure_delivery_room(&mut tx, &body.uuid).await?;
    }
    grant_starter(&mut tx, &body.uuid, &body.username).await?;

    coin_reason(&mut tx, "breach_charge_buy", &format!("{}:breach_charge", body.uuid)).await?;
    let balance: Option<i64> = sqlx::query_scalar(
        "UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1 AND coins>=$2+$3 RETURNING coins",
    )
    .bind(&body.uuid)
    .bind(price)
    .bind(ECONOMY_SERVICE_RESERVE)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;

    if balance.is_none() {
        return Err(StatusCode::PAYMENT_REQUIRED);
    }
    let receipt = serde_json::json!({
        "item": "breach_charge",
        "price": price,
        "remaining_coins": balance.unwrap()
    });
    save_purchase(&mut tx, request, &body.uuid, &body.username, body.queue, kind, &receipt).await?;
    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(Json(receipt))
}

#[derive(serde::Deserialize)]
pub(crate) struct BuyRaidTntRequest {
    pub(crate) uuid: String,
    pub(crate) username: String,
    #[serde(default)]
    pub(crate) request_id: Option<String>,
    /// Older plugin builds hand the item over by themselves.
    #[serde(default)]
    pub(crate) queue: bool,
    #[serde(default = "default_raid_tnt_amount")]
    pub(crate) amount: i32,
}

pub(crate) fn default_raid_tnt_amount() -> i32 {
    10
}

pub(crate) async fn buy_raid_tnt(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<BuyRaidTntRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid) || !is_minecraft_username(&body.username) || body.amount < 1 || body.amount > 64 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let price = body.amount as i64 * RAID_TNT_PRICE;
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    lock_economy(&mut tx).await?;
    let request = body.request_id.as_deref();
    let kind = &format!("raid_tnt:{}", body.amount);
    if let Some(receipt) = purchase_receipt(&mut tx, request, &body.uuid, kind).await? {
        return Ok(Json(receipt));
    }
    if body.queue {
        ensure_delivery_room(&mut tx, &body.uuid).await?;
    }
    grant_starter(&mut tx, &body.uuid, &body.username).await?;

    coin_reason(&mut tx, "raid_tnt_buy", &format!("{}:raid_tnt:{}", body.uuid, body.amount)).await?;
    let balance: Option<i64> = sqlx::query_scalar(
        "UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1 AND coins>=$2+$3 RETURNING coins",
    )
    .bind(&body.uuid)
    .bind(price)
    .bind(ECONOMY_SERVICE_RESERVE)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;

    if balance.is_none() {
        return Err(StatusCode::PAYMENT_REQUIRED);
    }
    let receipt = serde_json::json!({
        "item": "tnt",
        "amount": body.amount,
        "price": price,
        "remaining_coins": balance.unwrap()
    });
    save_purchase(&mut tx, request, &body.uuid, &body.username, body.queue, kind, &receipt).await?;
    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(Json(receipt))
}

#[derive(serde::Deserialize)]
pub(crate) struct MineEnterRequest {
    pub(crate) uuid: String,
    pub(crate) username: String,
}

pub(crate) async fn enter_mine(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<MineEnterRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid) || !is_minecraft_username(&body.username) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    lock_economy(&mut tx).await?;
    grant_starter(&mut tx, &body.uuid, &body.username).await?;

    let row = sqlx::query(
        "SELECT extract(epoch FROM (now() - last_entered_at))::bigint AS elapsed FROM mine_expeditions WHERE uuid=$1 FOR UPDATE",
    )
    .bind(&body.uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;

    if let Some(r) = row {
        let elapsed: i64 = r.get("elapsed");
        if elapsed < MINE_EXPEDITION_COOLDOWN_SECONDS {
            let remaining = MINE_EXPEDITION_COOLDOWN_SECONDS - elapsed;
            return Ok(Json(serde_json::json!({
                "allowed": false,
                "cooldown_remaining": remaining,
                "duration_seconds": MINE_EXPEDITION_DURATION_SECONDS
            })));
        }
    }

    sqlx::query(
        "INSERT INTO mine_expeditions (uuid, last_entered_at, expedition_count) VALUES ($1, now(), 1) ON CONFLICT (uuid) DO UPDATE SET last_entered_at = now(), expedition_count = mine_expeditions.expedition_count + 1",
    )
    .bind(&body.uuid)
    .execute(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;

    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(Json(serde_json::json!({
        "allowed": true,
        "cooldown_remaining": 0,
        "duration_seconds": MINE_EXPEDITION_DURATION_SECONDS
    })))
}

/// Gives back an attempt whose teleport did not happen. Only a trip counted moments ago can be
/// taken back, so a late or repeated call changes nothing.
pub(crate) async fn cancel_mine_entry(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<MineEnterRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid) || !is_minecraft_username(&body.username) {
        return Err(StatusCode::BAD_REQUEST);
    }
    sqlx::query(
        "UPDATE mine_expeditions SET last_entered_at = now() - make_interval(secs => $2), expedition_count = GREATEST(1, expedition_count - 1) WHERE uuid=$1 AND last_entered_at > now() - interval '1 minute'",
    )
    .bind(&body.uuid)
    .bind(MINE_EXPEDITION_COOLDOWN_SECONDS as f64)
    .execute(&pool)
    .await
    .map_err(|e| market_db(e))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
pub(crate) struct MineStatusQuery {
    pub(crate) uuid: String,
}

pub(crate) async fn mine_status(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    axum::extract::Query(query): axum::extract::Query<MineStatusQuery>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&query.uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let row = sqlx::query(
        "SELECT extract(epoch FROM (now() - last_entered_at))::bigint AS elapsed FROM mine_expeditions WHERE uuid=$1",
    )
    .bind(&query.uuid)
    .fetch_optional(&pool)
    .await
    .map_err(|e| market_db(e))?;

    let (allowed, remaining) = match row {
        Some(r) => {
            let elapsed: i64 = r.get("elapsed");
            if elapsed < MINE_EXPEDITION_COOLDOWN_SECONDS {
                (false, MINE_EXPEDITION_COOLDOWN_SECONDS - elapsed)
            } else {
                (true, 0)
            }
        }
        None => (true, 0),
    };

    Ok(Json(serde_json::json!({
        "allowed": allowed,
        "cooldown_remaining": remaining,
        "duration_seconds": MINE_EXPEDITION_DURATION_SECONDS
    })))
}
