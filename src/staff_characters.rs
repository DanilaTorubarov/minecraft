//! In-game staff characters.

use crate::*;

#[derive(serde::Serialize)]
pub(crate) struct StaffCharacterInfo {
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) linked_at: String,
}

#[derive(serde::Serialize)]
pub(crate) struct StaffCharacterResponse {
    pub(crate) rank: String,
    pub(crate) character: Option<StaffCharacterInfo>,
}

#[derive(serde::Serialize)]
pub(crate) struct StaffLinkClaimResponse {
    pub(crate) rank: String,
}

pub(crate) async fn get_my_staff_character(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let rank = if is_user_admin(&pool, user_id).await? {
        "admin"
    } else {
        "moderator"
    };
    let row = sqlx::query(
        "SELECT uuid, username, linked_at::text AS linked_at
         FROM staff_minecraft_accounts
         WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let character = row.map(|r| StaffCharacterInfo {
        uuid: r.get("uuid"),
        username: r.get("username"),
        linked_at: r.get("linked_at"),
    });

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(StaffCharacterResponse {
            rank: rank.to_string(),
            character,
        }),
    ))
}

pub(crate) async fn start_staff_character_link(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<LinkCode>, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let code = new_link_code()?;
    let code_hash = hash_token(&code);
    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    sqlx::query("DELETE FROM staff_link_codes WHERE user_id = $1 AND used_at IS NULL")
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    let row = sqlx::query(
        "INSERT INTO staff_link_codes (user_id, code_hash, expires_at)
         VALUES ($1, $2, now() + make_interval(secs => $3::double precision))
         RETURNING extract(epoch from (expires_at - now()))::bigint AS expires_in",
    )
    .bind(user_id)
    .bind(&code_hash)
    .bind(link_code_ttl_seconds())
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    let expires_in: i64 = row
        .try_get("expires_in")
        .map_err(|e| internal_error(e))?;
    tx.commit().await.map_err(|e| internal_error(e))?;
    let _ = audit(
        &pool,
        "staff_link_code_created",
        Some(user_id),
        None,
        Some(&client_ip(&headers)),
    )
    .await;
    Ok(Json(LinkCode { code, expires_in }))
}

pub(crate) async fn unlink_my_staff_character(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
) -> Result<StatusCode, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    sqlx::query("DELETE FROM staff_minecraft_accounts WHERE user_id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    sqlx::query("DELETE FROM staff_link_codes WHERE user_id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    let _ = audit(
        &pool,
        "staff_character_unlinked",
        Some(user_id),
        None,
        Some(&client_ip(&headers)),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn admin_revoke_staff_character(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id: admin_user_id }: SessionUser,
    Path(target_user_id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    require_authority_over_user(&pool, &headers, admin_user_id, target_user_id).await?;
    sqlx::query("DELETE FROM staff_minecraft_accounts WHERE user_id = $1")
        .bind(target_user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    sqlx::query("DELETE FROM staff_link_codes WHERE user_id = $1")
        .bind(target_user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    let detail = format!("target_user_id={target_user_id}");
    let _ = audit(
        &pool,
        "staff_character_revoked",
        Some(admin_user_id),
        Some(&detail),
        Some(&client_ip(&headers)),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn internal_claim_staff_link(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<LinkClaim>,
) -> Result<Json<StaffLinkClaimResponse>, StatusCode> {
    let ip = client_ip(&headers);
    require_service_token(&headers)?;
    let code = input.code.trim().to_uppercase();
    let uuid = input.uuid.trim().to_lowercase();
    let username = input.username.trim().to_owned();
    if code.is_empty() || !is_uuid(&uuid) || !is_minecraft_username(&username) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let code_hash = hash_token(&code);
    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let candidate: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM staff_link_codes WHERE code_hash = $1 AND used_at IS NULL AND expires_at > now()",
    )
    .bind(&code_hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    let candidate = candidate.ok_or(StatusCode::NOT_FOUND)?;
    let user_row = sqlx::query(
        "SELECT id, is_admin, is_moderator, email, login FROM users WHERE id = $1 FOR UPDATE",
    )
    .bind(candidate)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    let Some(user_row) = user_row else {
        return Err(StatusCode::NOT_FOUND);
    };
    let is_adm: bool = user_row.try_get("is_admin").unwrap_or(false);
    let is_mod: bool = user_row.try_get("is_moderator").unwrap_or(false);
    let email: String = user_row.try_get("email").unwrap_or_default();
    let login: String = user_row.try_get("login").unwrap_or_default();
    let env_adm = check_admin_env(&email, &login);
    let rank = if is_adm || env_adm {
        "admin"
    } else if is_mod {
        "moderator"
    } else {
        return Err(StatusCode::FORBIDDEN);
    };

    let in_normal: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM minecraft_accounts WHERE uuid = $1)",
    )
    .bind(&uuid)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    if in_normal {
        return Err(StatusCode::CONFLICT);
    }

    let other_staff: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM staff_minecraft_accounts WHERE uuid = $1 AND user_id <> $2)",
    )
    .bind(&uuid)
    .bind(candidate)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    if other_staff {
        return Err(StatusCode::CONFLICT);
    }

    let claimed = sqlx::query(
        "UPDATE staff_link_codes SET used_at = now()
         WHERE code_hash = $1 AND used_at IS NULL AND expires_at > now()
         RETURNING user_id",
    )
    .bind(&code_hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    if claimed.is_none() {
        return Err(StatusCode::NOT_FOUND);
    }

    sqlx::query(
        "INSERT INTO staff_minecraft_accounts (user_id, uuid, username, linked_at)
         VALUES ($1, $2, $3, now())
         ON CONFLICT (user_id) DO UPDATE
             SET uuid = EXCLUDED.uuid,
                 username = EXCLUDED.username,
                 linked_at = now()",
    )
    .bind(candidate)
    .bind(&uuid)
    .bind(&username)
    .execute(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    tx.commit().await.map_err(|e| internal_error(e))?;
    let detail = format!("uuid={uuid} username={username} rank={rank}");
    let _ = audit(&pool, "staff_character_linked", Some(candidate), Some(&detail), Some(&ip)).await;
    Ok(Json(StaffLinkClaimResponse {
        rank: rank.to_string(),
    }))
}
