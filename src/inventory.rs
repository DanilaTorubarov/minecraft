//! Inventory snapshots and item deletion.

use crate::*;

// The player inventory exactly as the game holds it: hotbar 0-8, main 9-35,
// armor (helmet, chest, legs, boots) 36-39 and the off hand at 40. The plugin
// reports all 41 slots, so the panel draws the layout without guessing where
// anything sits. A null entry is an empty slot.
pub(crate) const INVENTORY_SLOT_COUNT: usize = 41;
pub(crate) const ENDER_CHEST_SLOT_COUNT: usize = 27;
pub(crate) const INVENTORY_MAX_KEY: usize = 128;
pub(crate) const INVENTORY_MAX_NAME: usize = 128;
pub(crate) const INVENTORY_MAX_DAMAGE: i64 = 10_000;
pub(crate) const INVENTORY_MAX_AMOUNT: i64 = 230;
pub(crate) const INVENTORY_MAX_ENCHANTMENTS: usize = 32;
pub(crate) const INVENTORY_MAX_CONTAINER_ITEMS: usize = 64;
pub(crate) const INVENTORY_MAX_CONTAINER_DEPTH: usize = 2;

#[derive(serde::Deserialize, serde::Serialize)]
pub(crate) struct InventorySlotReport {
    #[serde(default)] pub(crate) fingerprint: Option<String>,
    pub(crate) key: String,
    pub(crate) amount: i64,
    #[serde(default)] pub(crate) damage: Option<i64>,
    #[serde(default)] pub(crate) max_damage: Option<i64>,
    #[serde(default)] pub(crate) display_name: Option<String>,
    #[serde(default)] pub(crate) enchantments: std::collections::BTreeMap<String, i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub(crate) fuel_tier: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub(crate) slot: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub(crate) contents: Option<Vec<InventorySlotReport>>,
}

#[derive(serde::Deserialize)]
pub(crate) struct InventoryReport {
    pub(crate) uuid: String,
    pub(crate) username: String,
    // Null entries are empty slots; the plugin reports all 41 so the layout
    // survives the trip without guessing.
    pub(crate) slots: Vec<Option<InventorySlotReport>>,
    #[serde(default)]
    pub(crate) ender_chest: Option<Vec<Option<InventorySlotReport>>>,
}

#[derive(serde::Serialize)]
pub(crate) struct InventorySlotView {
    pub(crate) fingerprint: Option<String>,
    pub(crate) key: String,
    pub(crate) amount: i64,
    pub(crate) damage: Option<i64>,
    pub(crate) max_damage: Option<i64>,
    pub(crate) display_name: Option<String>,
    pub(crate) enchantments: std::collections::BTreeMap<String, i64>,
    pub(crate) icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub(crate) slot: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")] pub(crate) contents: Option<Vec<InventorySlotView>>,
}

#[derive(serde::Serialize)]
pub(crate) struct InventoryView {
    pub(crate) marketplace: Option<serde_json::Value>,
    pub(crate) deletion: Option<InventoryDeletion>,
    pub(crate) username: Option<String>,
    pub(crate) updated_at: Option<String>,
    pub(crate) slots: Option<Vec<Option<InventorySlotView>>>,
}

/// A namespaced registry key such as `minecraft:diamond_sword`.
/// A registry key as the game writes it: one namespace, one colon, one path
/// (`minecraft:stone_sword`). Both halves are non-empty, lowercase, and drawn
/// from the character set keys actually use; a bare word is not a key.
pub(crate) fn is_item_key(key: &str) -> bool {
    if key.is_empty() || key.len() > INVENTORY_MAX_KEY {
        return false;
    }
    let mut parts = key.split(':');
    let (Some(namespace), Some(path)) = (parts.next(), parts.next()) else {
        return false;
    };
    parts.next().is_none()
        && !namespace.is_empty()
        && !path.is_empty()
        && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b':' | b'-' | b'.'))
}

pub(crate) fn valid_inventory_slot(slot: &InventorySlotReport) -> bool {
    valid_inventory_slot_depth(slot, 0)
}

pub(crate) fn valid_inventory_slot_depth(slot: &InventorySlotReport, depth: usize) -> bool {
    // Durability only travels as a pair; half of it is a broken report, and the
    // website can only draw a wear bar from both numbers together.
    let durability = match (slot.damage, slot.max_damage) {
        (None, None) => true,
        (Some(damage), Some(max)) => {
            (0..=INVENTORY_MAX_DAMAGE).contains(&damage)
                && (1..=INVENTORY_MAX_DAMAGE).contains(&max)
                && damage <= max
        }
        _ => false,
    };
    let contents_ok = match &slot.contents {
        None => true,
        Some(children) => {
            depth < INVENTORY_MAX_CONTAINER_DEPTH
                && children.len() <= INVENTORY_MAX_CONTAINER_ITEMS
                && children
                    .iter()
                    .all(|child| valid_inventory_slot_depth(child, depth + 1))
        }
    };
    slot.fingerprint.as_deref().is_none_or(valid_item_fingerprint)
        && is_item_key(&slot.key)
        && (1..=INVENTORY_MAX_AMOUNT).contains(&slot.amount)
        && durability
        && match &slot.display_name {
            None => true,
            Some(name) => !name.trim().is_empty() && name.chars().count() <= INVENTORY_MAX_NAME,
        }
        && slot.enchantments.len() <= INVENTORY_MAX_ENCHANTMENTS
        && slot.enchantments.iter().all(|(key, level)| is_item_key(key) && (1..=32_767).contains(level))
        && slot.fuel_tier.is_none_or(|t| (0..=4).contains(&t))
        && slot.slot.is_none_or(|s| (0..64).contains(&s))
        && contents_ok
}

pub(crate) fn valid_inventory_report(report: &InventoryReport) -> bool {
    is_uuid(&report.uuid)
        && is_minecraft_username(&report.username)
        && report.slots.len() == INVENTORY_SLOT_COUNT
        && report.slots.iter().all(|slot| match slot {
            None => true,
            Some(slot) => valid_inventory_slot(slot),
        })
        && report.ender_chest.as_ref().is_none_or(|ec| {
            ec.len() == ENDER_CHEST_SLOT_COUNT
                && ec.iter().all(|slot| match slot {
                    None => true,
                    Some(slot) => valid_inventory_slot(slot),
                })
        })
}

pub(crate) fn normalize_reported_slot(slot: &mut InventorySlotReport) {
    slot.key = slot.key.trim().to_lowercase();
    slot.display_name = slot
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned);
    slot.enchantments = slot
        .enchantments
        .iter()
        .map(|(key, level)| (key.trim().to_lowercase(), *level))
        .collect();
    if let Some(children) = slot.contents.as_mut() {
        for child in children.iter_mut() {
            normalize_reported_slot(child);
        }
    }
}

pub(crate) fn normalize_reported_slots(slots: &mut [Option<InventorySlotReport>]) {
    for slot in slots.iter_mut().flatten() {
        normalize_reported_slot(slot);
    }
}

// Deliberately not rate limited, like the statistics reports: snapshots come
// from the game server's single container address, at most one per inventory
// change plus one periodic refresh per player, behind the proxy block and the
// service token.
pub(crate) async fn report_inventory(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(mut report): Json<InventoryReport>
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    report.uuid = report.uuid.trim().to_lowercase();
    report.username = report.username.trim().to_owned();
    normalize_reported_slots(&mut report.slots);
    if let Some(ec) = report.ender_chest.as_mut() {
        normalize_reported_slots(ec);
    }
    if !valid_inventory_report(&report) {
        return Err(StatusCode::BAD_REQUEST);
    }
    live::note("inventory", Audience::Player(report.uuid.clone()));
    let slots = serde_json::to_string(&report.slots).map_err(|e| internal_error(e))?;
    let ender_chest = report
        .ender_chest
        .as_ref()
        .map(serde_json::to_string)
        .transpose()
        .map_err(|e| internal_error(e))?;
    sqlx::query(
        "INSERT INTO player_inventory (uuid, username, slots, ender_chest)
         VALUES ($1, $2, $3::jsonb, $4::jsonb)
         ON CONFLICT (uuid) DO UPDATE SET
           username = EXCLUDED.username,
           slots = EXCLUDED.slots,
           ender_chest = COALESCE(EXCLUDED.ender_chest, player_inventory.ender_chest),
           updated_at = now()",
    )
        .bind(&report.uuid)
        .bind(&report.username)
        .bind(slots)
        .bind(ender_chest)
        .execute(&pool).await
        .map_err(|e| internal_error(e))?;
    Ok(StatusCode::OK)
}

pub(crate) fn collect_slot_icon_keys(slot: &InventorySlotReport, out: &mut Vec<String>) {
    out.push(slot.key.clone());
    if let Some(children) = &slot.contents {
        for child in children {
            collect_slot_icon_keys(child, out);
        }
    }
}

pub(crate) fn to_slot_view(
    slot: InventorySlotReport,
    icons: &std::collections::HashMap<String, String>,
) -> InventorySlotView {
    let icon = icons.get(&slot.key).cloned();
    InventorySlotView {
        icon,
        fingerprint: slot.fingerprint,
        key: slot.key,
        amount: slot.amount,
        damage: slot.damage,
        max_damage: slot.max_damage,
        display_name: slot.display_name,
        enchantments: slot.enchantments,
        slot: slot.slot,
        contents: slot
            .contents
            .map(|children| children.into_iter().map(|c| to_slot_view(c, icons)).collect()),
    }
}

pub(crate) async fn attach_slot_icons(
    pool: &sqlx::PgPool,
    raw_slots: Option<Vec<Option<InventorySlotReport>>>,
    raw_ender_chest: Option<Vec<Option<InventorySlotReport>>>,
) -> Result<(Option<Vec<Option<InventorySlotView>>>, Option<Vec<Option<InventorySlotView>>>), StatusCode> {
    let mut icon_keys: Vec<String> = Vec::new();
    for slot in raw_slots
        .iter()
        .flat_map(|v| v.iter())
        .flatten()
        .chain(raw_ender_chest.iter().flat_map(|v| v.iter()).flatten())
    {
        collect_slot_icon_keys(slot, &mut icon_keys);
    }
    icon_keys.sort();
    icon_keys.dedup();

    let mut icons: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    if !icon_keys.is_empty() {
        let icon_rows = sqlx::query("SELECT key, data_url FROM item_icons WHERE key = ANY($1::text[])")
            .bind(&icon_keys)
            .fetch_all(pool)
            .await
            .map_err(|e| internal_error(e))?;
        for icon in icon_rows {
            let key: String = icon.get("key");
            let data_url: String = icon.get("data_url");
            icons.insert(key, data_url);
        }
    }

    let map_slots = |items: Vec<Option<InventorySlotReport>>| -> Vec<Option<InventorySlotView>> {
        items
            .into_iter()
            .map(|slot| slot.map(|slot| to_slot_view(slot, &icons)))
            .collect()
    };

    Ok((raw_slots.map(map_slots), raw_ender_chest.map(map_slots)))
}

// The session cookie decides what is visible: only the inventory of accounts
// this user has linked. A snapshot about a UUID the user does not link is
// stored, but no request can make it visible. `slots` is null until the game
// server has reported one, like `stats` on `/api/stats`.
pub(crate) async fn player_inventory(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(uuid): Path<String>,
) -> Result<impl IntoResponse, StatusCode> {
    let uuid = uuid.to_lowercase();
    owns_player(&pool, user_id, &uuid).await?;
    let row = sqlx::query("SELECT username, updated_at::text AS updated_at, slots::text AS slots
                           FROM player_inventory WHERE uuid = $1")
        .bind(&uuid)
        .fetch_optional(&pool).await
        .map_err(|e| internal_error(e))?;
    let Some(row) = row else {
        return Ok((
            [(header::CACHE_CONTROL, "no-store")],
            Json(InventoryView { marketplace: None, deletion: None, username: None, updated_at: None, slots: None }),
        ));
    };
    let slots_json: String = row.get("slots");
    let raw: Vec<Option<InventorySlotReport>> =
        serde_json::from_str(&slots_json).map_err(|e| internal_error(e))?;
    let (slots, _) = attach_slot_icons(&pool, Some(raw), None).await?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(InventoryView {
            marketplace: sqlx::query("SELECT id,status FROM market_listings WHERE uuid=$1 ORDER BY created_at DESC LIMIT 1")
                .bind(&uuid).fetch_optional(&pool).await.map_err(|e| market_db(e))?
                .map(|r| serde_json::json!({"id":r.get::<String,_>("id"),"status":r.get::<String,_>("status")})),
            deletion: inventory_deletion(&pool, &uuid).await?,
            username: Some(row.get("username")),
            updated_at: Some(row.get("updated_at")),
            slots,
        }),
    ))
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminInventoryQuery {
    pub(crate) q: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminInventorySummary {
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) updated_at: Option<String>,
    pub(crate) has_inventory: bool,
    pub(crate) has_ender_chest: bool,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminPlayerInventoryView {
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) updated_at: Option<String>,
    pub(crate) slots: Option<Vec<Option<InventorySlotView>>>,
    pub(crate) ender_chest: Option<Vec<Option<InventorySlotView>>>,
}

pub(crate) async fn admin_list_inventories(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminInventoryQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let q = query.q.unwrap_or_default().trim().to_lowercase();
    if q.len() > 64 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let q_bare = q.trim_start_matches('.').to_string();
    let rows = sqlx::query(
        "WITH known AS (
             SELECT COALESCE(pi.uuid, ma.uuid) AS uuid,
                    COALESCE(pi.username, ma.username) AS username,
                    pi.updated_at,
                    (pi.slots IS NOT NULL) AS has_inventory,
                    (pi.ender_chest IS NOT NULL) AS has_ender_chest
             FROM player_inventory pi
             FULL OUTER JOIN minecraft_accounts ma ON ma.uuid = pi.uuid
         )
         SELECT uuid, username, updated_at::text AS updated_at, has_inventory, has_ender_chest
         FROM known
         WHERE $1 = ''
            OR strpos(lower(username), $1) > 0
            OR ($2 <> '' AND strpos(lower(ltrim(username, '.')), $2) > 0)
            OR strpos(lower(uuid), $1) > 0
         ORDER BY (updated_at IS NULL) ASC, updated_at DESC, lower(username) ASC
         LIMIT 50",
    )
    .bind(&q)
    .bind(&q_bare)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let list: Vec<AdminInventorySummary> = rows
        .into_iter()
        .map(|row| AdminInventorySummary {
            uuid: row.get("uuid"),
            username: row.get("username"),
            updated_at: row.get("updated_at"),
            has_inventory: row.get("has_inventory"),
            has_ender_chest: row.get("has_ender_chest"),
        })
        .collect();
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(list)))
}

pub(crate) async fn admin_get_player_inventory(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(identifier): Path<String>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let trimmed = identifier.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let lower = trimmed.to_lowercase();
    let row = if is_uuid(&lower) {
        sqlx::query(
            "SELECT COALESCE(pi.uuid, ma.uuid) AS uuid,
                    COALESCE(pi.username, ma.username) AS username,
                    pi.updated_at::text AS updated_at,
                    pi.slots::text AS slots,
                    pi.ender_chest::text AS ender_chest
             FROM player_inventory pi
             FULL OUTER JOIN minecraft_accounts ma ON ma.uuid = pi.uuid
             WHERE COALESCE(pi.uuid, ma.uuid) = $1
             LIMIT 1",
        )
        .bind(&lower)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?
    } else {
        let dotted = format!(".{}", lower.trim_start_matches('.'));
        sqlx::query(
            "SELECT COALESCE(pi.uuid, ma.uuid) AS uuid,
                    COALESCE(pi.username, ma.username) AS username,
                    pi.updated_at::text AS updated_at,
                    pi.slots::text AS slots,
                    pi.ender_chest::text AS ender_chest
             FROM player_inventory pi
             FULL OUTER JOIN minecraft_accounts ma ON ma.uuid = pi.uuid
             WHERE lower(COALESCE(pi.username, ma.username)) = $1
                OR lower(COALESCE(pi.username, ma.username)) = $2
             ORDER BY (pi.updated_at IS NULL) ASC, pi.updated_at DESC
             LIMIT 1",
        )
        .bind(&lower)
        .bind(&dotted)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?
    };

    let Some(row) = row else {
        return Err(StatusCode::NOT_FOUND);
    };

    let uuid: String = row.get("uuid");
    let username: String = row.get("username");
    let updated_at: Option<String> = row.get("updated_at");
    let slots_json: Option<String> = row.get("slots");
    let ender_json: Option<String> = row.get("ender_chest");

    let raw_slots: Option<Vec<Option<InventorySlotReport>>> = slots_json
        .map(|s| serde_json::from_str(&s))
        .transpose()
        .map_err(|e| internal_error(e))?;
    let raw_ender: Option<Vec<Option<InventorySlotReport>>> = ender_json
        .map(|s| serde_json::from_str(&s))
        .transpose()
        .map_err(|e| internal_error(e))?;

    let (slots, ender_chest) = attach_slot_icons(&pool, raw_slots, raw_ender).await?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminPlayerInventoryView {
            uuid,
            username,
            updated_at,
            slots,
            ender_chest,
        }),
    ))
}

// A fingerprint covers the complete item NBT, including components that the
// read-only slot description does not expose (e.g. shulker-box contents).
pub(crate) fn valid_item_fingerprint(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[derive(serde::Serialize)]
pub(crate) struct InventoryDeletion { pub(crate) request_id: String, pub(crate) slot: i32, pub(crate) status: String }

pub(crate) async fn inventory_deletion(pool: &sqlx::PgPool, uuid: &str) -> Result<Option<InventoryDeletion>, StatusCode> {
    let row = sqlx::query("SELECT request_id, slot, status FROM inventory_deletions WHERE uuid=$1 ORDER BY (status = 'pending') DESC, created_at DESC LIMIT 1")
        .bind(uuid).fetch_optional(pool).await.map_err(|e| internal_error(e))?;
    Ok(row.map(|r| InventoryDeletion { request_id: r.get("request_id"), slot: r.get("slot"), status: r.get("status") }))
}

pub(crate) async fn sync_inventory_deletions(State(pool): State<sqlx::PgPool>, headers: HeaderMap)
    -> Result<Json<Vec<serde_json::Value>>, StatusCode> {
    require_service_token(&headers)?;
    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let rows = sqlx::query(
        "SELECT a.uuid, a.username, d.request_id, d.slot, d.fingerprint, d.quantity
         FROM minecraft_accounts a
         LEFT JOIN LATERAL (
             SELECT request_id, slot, fingerprint, quantity
             FROM inventory_deletions
             WHERE uuid = a.uuid AND status = 'pending'
             ORDER BY created_at ASC
             LIMIT 1
         ) d ON true
         WHERE d.request_id IS NOT NULL OR a.inventory_checked_at < now()-interval '30 seconds'
         ORDER BY a.inventory_checked_at
         LIMIT 25
         FOR UPDATE OF a SKIP LOCKED",
    )
        .fetch_all(&mut *tx).await.map_err(|e| internal_error(e))?;
    let uuids: Vec<String> = rows.iter().map(|r| r.get("uuid")).collect();
    sqlx::query("UPDATE minecraft_accounts SET inventory_checked_at=now() WHERE uuid=ANY($1::text[])")
        .bind(&uuids).execute(&mut *tx).await.map_err(|e| internal_error(e))?;
    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(Json(rows.into_iter().map(|r| serde_json::json!({
        "uuid": r.get::<String,_>("uuid"),
        "username": r.get::<String,_>("username"),
        "request_id": r.get::<Option<String>,_>("request_id"),
        "slot": r.get::<Option<i32>,_>("slot"),
        "fingerprint": r.get::<Option<String>,_>("fingerprint"),
        "quantity": r.get::<Option<i32>,_>("quantity")
    })).collect()))
}

#[derive(serde::Deserialize)]
pub(crate) struct InventoryDeletionResult {
    pub(crate) uuid: String,
    pub(crate) request_id: String,
    pub(crate) status: String,
    pub(crate) slots: Vec<Option<InventorySlotReport>>,
    #[serde(default)]
    pub(crate) item_bytes: Option<String>,
}

pub(crate) async fn complete_inventory_deletion(State(pool): State<sqlx::PgPool>, headers: HeaderMap, Json(body): Json<InventoryDeletionResult>)
    -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if !matches!(body.status.as_str(), "deleted" | "conflict") || body.slots.len() != INVENTORY_SLOT_COUNT
        || !body.slots.iter().flatten().all(valid_inventory_slot) { return Err(StatusCode::BAD_REQUEST); }
    if let Some(bytes) = body.item_bytes.as_deref() {
        use base64::Engine;
        if bytes.is_empty()
            || bytes.len() > 60_000
            || base64::engine::general_purpose::STANDARD.decode(bytes).is_err()
        {
            return Err(StatusCode::BAD_REQUEST);
        }
    }
    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let row = sqlx::query(
        "UPDATE inventory_deletions SET status=$3 WHERE uuid=$1 AND request_id=$2 AND status='pending' RETURNING uuid, parcel_id::text AS parcel_id, fuel_block_index, fuel_tier, quantity",
    )
        .bind(&body.uuid).bind(&body.request_id).bind(&body.status).fetch_optional(&mut *tx).await.map_err(|e| internal_error(e))?;
    let Some(row) = row else { return Err(StatusCode::CONFLICT); };
    let parcel_id: Option<String> = row.get("parcel_id");
    let fuel_block_index: Option<i32> = row.get("fuel_block_index");
    let fuel_tier: Option<i32> = row.get("fuel_tier");
    if let (Some(block_index), Some(crystal_tier)) = (fuel_block_index, fuel_tier) {
        if body.status == "deleted" {
            let rows = load_player_cluster_rows_tx(&mut tx, &body.uuid)
                .await
                .map_err(|e| internal_error(e))?;
            let clusters = compute_player_clusters(&rows);
            let (target_index, core_count) = match rows.iter().find(|r| r.block_index == block_index) {
                Some(r) if r.placed => match clusters.get(&block_index) {
                    Some(meta) => (meta.primary_index, meta.core_count),
                    None => (block_index, 1),
                },
                Some(_) => (block_index, 1),
                None => (block_index, 1),
            };
            if let Some(br) = rows.iter().find(|r| r.block_index == target_index) {
                let (mut t1, mut t2, mut t3, mut t4) =
                    effective_tier_buckets(br.fuel_seconds, br.fuel_tier, br.t1, br.t2, br.t3, br.t4);
                let quantity = i64::from(row.get::<Option<i32>, _>("quantity").unwrap_or(1).max(1));
                let stored = match crystal_tier {
                    1 => t1,
                    2 => t2,
                    3 => t3,
                    _ => t4,
                };
                // The player may have filled the core in game meanwhile: what no longer fits goes back.
                let used = quantity.min(crystals_that_fit(stored, crystal_tier));
                if used < quantity {
                    let username: String = sqlx::query_scalar("SELECT username FROM minecraft_accounts WHERE uuid=$1")
                        .bind(&body.uuid).fetch_one(&mut *tx).await.map_err(|e| internal_error(e))?;
                    let crystals = serde_json::json!({ "kind": "fuel", "tier": crystal_tier });
                    queue_delivery(&mut tx, &new_session_token()?, None, &body.uuid, &username, (quantity - used) as i32, Parcel::Spec(crystals)).await?;
                }
                let added = fuel_duration(crystal_tier) * used;
                match crystal_tier {
                    1 => t1 = (t1 + added).min(MAX_STORED_FUEL),
                    2 => t2 = (t2 + added).min(MAX_STORED_FUEL),
                    3 => t3 = (t3 + added).min(MAX_STORED_FUEL),
                    4 => t4 = (t4 + added).min(MAX_STORED_FUEL),
                    _ => {}
                }
                let new_fuel_seconds = t1 + t2 + t3 + t4;
                let new_fuel_tier = tier_from_buckets(t1, t2, t3, t4);
                let in_map = is_inside_rendered_map(&br.world, br.x, br.z);
                let new_radius = fuel_radius_for_cores_at(core_count, new_fuel_tier, in_map);
                sqlx::query(
                    "UPDATE private_blocks
                        SET fuel_seconds=$3, fuel_tier=$4, radius=$5,
                            tier_1_seconds=$6, tier_2_seconds=$7, tier_3_seconds=$8, tier_4_seconds=$9,
                            updated_at=now()
                      WHERE uuid=$1 AND block_index=$2",
                )
                .bind(&body.uuid)
                .bind(target_index)
                .bind(new_fuel_seconds)
                .bind(new_fuel_tier)
                .bind(new_radius)
                .bind(t1)
                .bind(t2)
                .bind(t3)
                .bind(t4)
                .execute(&mut *tx)
                .await
                .map_err(|e| internal_error(e))?;

                let _ = sqlx::query(
                    "INSERT INTO audit_log (event, user_id, detail, category)
                     VALUES ('private_fuel_deposited', (SELECT user_id FROM minecraft_accounts WHERE uuid=$1), $2, 'economy')",
                )
                .bind(&body.uuid)
                .bind(format!("uuid={} block={} target={} tier={} +{}s", body.uuid, block_index, target_index, crystal_tier, added))
                .execute(&mut *tx)
                .await;
            }
        }
    }
    if let Some(pid) = parcel_id {
        if body.status == "deleted" {
            if let Some(bytes) = body.item_bytes.as_deref() {
                sqlx::query("UPDATE mail_parcels SET item_bytes = $2 WHERE id = $1::uuid AND status = 'pending'")
                    .bind(&pid)
                    .bind(bytes)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| internal_error(e))?;
            }
        } else {
            let cancelled = sqlx::query(
                "UPDATE mail_parcels SET status = 'cancelled' WHERE id = $1::uuid AND status = 'pending' RETURNING sender_uuid, coins",
            )
            .bind(&pid)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;
            if let Some(c) = cancelled {
                let refund_coins: i64 = c.get("coins");
                let sender_uuid: String = c.get("sender_uuid");
                if refund_coins > 0 {
                    coin_reason(&mut tx, "mail_refund", &pid).await?;
                    credit_coins(&mut tx, &sender_uuid, refund_coins).await?;
                }
            }
        }
    }
    sqlx::query("UPDATE player_inventory SET slots=$2,updated_at=now() WHERE uuid=$1")
        .bind(&body.uuid).bind(serde_json::to_value(body.slots).map_err(|e| internal_error(e))?)
        .execute(&mut *tx).await.map_err(|e| internal_error(e))?;
    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(StatusCode::OK)
}
