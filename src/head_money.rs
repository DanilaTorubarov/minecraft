//! Pocket coins that drop with the head of a player killed by another player.
//! The web bank is never touched.

use crate::*;

#[derive(serde::Deserialize)]
pub(crate) struct HeadDropRequest {
    pub(crate) id: String,
    pub(crate) victim: String,
    pub(crate) killer: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct HeadClaimRequest {
    pub(crate) id: String,
    pub(crate) uuid: String,
}

/// Takes every pocket coin of the victim. A repeat answers with the first amount.
pub(crate) async fn drop_head_money(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<HeadDropRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    let (id, victim, killer) = (body.id.to_lowercase(), body.victim.to_lowercase(), body.killer.to_lowercase());
    if !is_uuid(&id) || !is_uuid(&victim) || !is_uuid(&killer) || victim == killer {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let coins: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid=$1 FOR UPDATE")
        .bind(&victim)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?
        .unwrap_or(0);
    let added = sqlx::query(
        "INSERT INTO head_drops(id,victim_uuid,killer_uuid,amount) VALUES($1::uuid,$2,$3,$4) ON CONFLICT (id) DO NOTHING",
    )
    .bind(&id)
    .bind(&victim)
    .bind(&killer)
    .bind(coins)
    .execute(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?
    .rows_affected();
    let amount: i64 = sqlx::query_scalar("SELECT amount FROM head_drops WHERE id=$1::uuid")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    if added == 1 && amount > 0 {
        coin_reason(&mut tx, "head_dropped", &id).await?;
        debit_coins(&mut tx, &victim, amount).await?;
    }
    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(Json(serde_json::json!({ "amount": amount })))
}

/// Pays the coins to the player who picked the head up: 404 for an unknown head, 409 when
/// somebody else already has them.
pub(crate) async fn claim_head_money(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<HeadClaimRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    let (id, uuid) = (body.id.to_lowercase(), body.uuid.to_lowercase());
    if !is_uuid(&id) || !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let row = sqlx::query("SELECT amount, claimed_by FROM head_drops WHERE id=$1::uuid FOR UPDATE")
        .bind(&id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?
        .ok_or(StatusCode::NOT_FOUND)?;
    let amount: i64 = row.get("amount");
    match row.get::<Option<String>, _>("claimed_by") {
        Some(owner) if owner != uuid => return Err(StatusCode::CONFLICT),
        Some(_) => {}
        None => {
            if amount > 0 {
                coin_reason(&mut tx, "head_claimed", &id).await?;
                credit_coins(&mut tx, &uuid, amount).await?;
            }
            sqlx::query("UPDATE head_drops SET claimed_by=$2, claimed_at=now() WHERE id=$1::uuid")
                .bind(&id)
                .bind(&uuid)
                .execute(&mut *tx)
                .await
                .map_err(|e| internal_error(e))?;
        }
    }
    let coins: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid=$1")
        .bind(&uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?
        .unwrap_or(0);
    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(Json(serde_json::json!({ "amount": amount, "coins": coins })))
}

/// A head nobody picked up for a day gives the coins back to the player who lost them.
pub(crate) async fn return_unclaimed_heads(pool: &sqlx::PgPool) -> Result<(), StatusCode> {
    loop {
        let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
        let Some(row) = sqlx::query(
            "UPDATE head_drops SET claimed_by='returned', claimed_at=now() WHERE id=(
                SELECT id FROM head_drops WHERE claimed_by IS NULL AND created_at < now() - interval '1 day'
                ORDER BY created_at LIMIT 1 FOR UPDATE SKIP LOCKED)
             RETURNING id::text AS id, victim_uuid, amount",
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?
        else {
            return Ok(());
        };
        let amount: i64 = row.get("amount");
        if amount > 0 {
            coin_reason(&mut tx, "head_returned", &row.get::<String, _>("id")).await?;
            credit_coins(&mut tx, &row.get::<String, _>("victim_uuid"), amount).await?;
        }
        tx.commit().await.map_err(|e| internal_error(e))?;
    }
}
