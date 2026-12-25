//! Admin security and the audit log.

use crate::*;

#[derive(serde::Deserialize)]
pub(crate) struct AdminSecurityAuditQuery {
    pub(crate) q: Option<String>,
    pub(crate) event: Option<String>,
    pub(crate) limit: Option<i64>,
    pub(crate) before_id: Option<i64>,
    pub(crate) category: Option<String>,
    /// Only warnings and errors.
    pub(crate) problems: Option<bool>,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminSecurityAuditEntry {
    pub(crate) id: i64,
    pub(crate) at: String,
    pub(crate) event: String,
    pub(crate) user_id: Option<i64>,
    pub(crate) login: Option<String>,
    pub(crate) email: Option<String>,
    pub(crate) detail: Option<String>,
    pub(crate) ip: Option<String>,
    pub(crate) category: String,
    pub(crate) level: String,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminSecurityAuditResponse {
    pub(crate) entries: Vec<AdminSecurityAuditEntry>,
    pub(crate) events: Vec<String>,
}

pub(crate) async fn admin_get_security_audit(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminSecurityAuditQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let q = query.q.unwrap_or_default().trim().to_lowercase();
    if q.chars().count() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let event_filter = query
        .event
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(ev) = event_filter {
        if ev.chars().count() > 128 {
            return Err(StatusCode::BAD_REQUEST);
        }
    }
    let category = query.category.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if category.is_some_and(|c| c.chars().count() > 32) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let limit = query.limit.unwrap_or(100).clamp(1, 200);

    let rows = sqlx::query(
        "SELECT a.id, a.at::text AS at, a.event, a.user_id,
                u.login_displayed AS login, u.email, a.detail, a.ip, a.category, a.level
         FROM audit_log a
         LEFT JOIN users u ON u.id = a.user_id
         WHERE ($1::bigint IS NULL OR a.id < $1)
           AND ($2::text IS NULL OR a.event = $2)
           AND ($3 = ''
                OR strpos(lower(COALESCE(u.login, '')), $3) > 0
                OR strpos(lower(COALESCE(u.login_displayed, '')), $3) > 0
                OR strpos(lower(COALESCE(u.email, '')), $3) > 0
                OR strpos(lower(COALESCE(a.ip, '')), $3) > 0
                OR strpos(lower(COALESCE(a.detail, '')), $3) > 0
                OR strpos(lower(a.event), $3) > 0)
           AND ($5::text IS NULL OR a.category = $5)
           AND (NOT $6 OR a.level <> 'info')
         ORDER BY a.id DESC
         LIMIT $4",
    )
    .bind(query.before_id)
    .bind(event_filter)
    .bind(&q)
    .bind(limit)
    .bind(category)
    .bind(query.problems.unwrap_or(false))
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let entries = rows
        .into_iter()
        .map(|row| AdminSecurityAuditEntry {
            id: row.get("id"),
            at: row.get("at"),
            event: row.get("event"),
            user_id: row.get("user_id"),
            login: row.get("login"),
            email: row.get("email"),
            detail: row.get("detail"),
            ip: row.get("ip"),
            category: row.get("category"),
            level: row.get("level"),
        })
        .collect();

    let events: Vec<String> = sqlx::query_scalar(
        // Walks the event index one name at a time; DISTINCT would read the whole log.
        "WITH RECURSIVE names AS (
             (SELECT event FROM audit_log ORDER BY event LIMIT 1)
             UNION ALL
             SELECT (SELECT a.event FROM audit_log a WHERE a.event > n.event ORDER BY a.event LIMIT 1)
             FROM names n WHERE n.event IS NOT NULL)
         SELECT event FROM names WHERE event IS NOT NULL",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminSecurityAuditResponse { entries, events }),
    ))
}

pub(crate) async fn admin_anticheat_logs(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminSecurityAuditQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let q = query.q.unwrap_or_default().trim().to_lowercase();
    if q.chars().count() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let event_filter = query
        .event
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(ev) = event_filter {
        if ev.chars().count() > 128 {
            return Err(StatusCode::BAD_REQUEST);
        }
    }
    let limit = query.limit.unwrap_or(100).clamp(1, 200);

    let rows = sqlx::query(
        "SELECT a.id, a.at::text AS at, a.event, a.user_id,
                u.login_displayed AS login, u.email, a.detail, a.ip, a.category, a.level
         FROM audit_log a
         LEFT JOIN users u ON u.id = a.user_id
         WHERE a.event LIKE 'anticheat_%'
           AND ($1::bigint IS NULL OR a.id < $1)
           AND ($2::text IS NULL OR a.event = $2)
           AND ($3 = ''
                OR strpos(lower(COALESCE(u.login, '')), $3) > 0
                OR strpos(lower(COALESCE(u.login_displayed, '')), $3) > 0
                OR strpos(lower(COALESCE(u.email, '')), $3) > 0
                OR strpos(lower(COALESCE(a.detail, '')), $3) > 0
                OR strpos(lower(a.event), $3) > 0)
         ORDER BY a.id DESC
         LIMIT $4",
    )
    .bind(query.before_id)
    .bind(event_filter)
    .bind(&q)
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let entries = rows
        .into_iter()
        .map(|row| AdminSecurityAuditEntry {
            id: row.get("id"),
            at: row.get("at"),
            event: row.get("event"),
            user_id: row.get("user_id"),
            login: row.get("login"),
            email: row.get("email"),
            detail: row.get("detail"),
            ip: row.get("ip"),
            category: row.get("category"),
            level: row.get("level"),
        })
        .collect();

    let events: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT event FROM audit_log WHERE event LIKE 'anticheat_%' ORDER BY event ASC",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminSecurityAuditResponse { entries, events }),
    ))
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminSecuritySearchQuery {
    pub(crate) q: Option<String>,
    pub(crate) limit: Option<i64>,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct AdminSecurityMinecraftAccount {
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) linked_at: String,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminSecurityUserSummary {
    pub(crate) id: i64,
    pub(crate) login: String,
    pub(crate) login_displayed: String,
    pub(crate) email: String,
    pub(crate) displayed_nickname: String,
    pub(crate) is_admin: bool,
    pub(crate) is_moderator: bool,
    pub(crate) active_sessions: i64,
    pub(crate) last_ip: Option<String>,
    pub(crate) last_seen_at: Option<String>,
    pub(crate) locked_until: Option<String>,
    pub(crate) failed_count: i32,
    pub(crate) minecraft_accounts: Vec<AdminSecurityMinecraftAccount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) staff_character: Option<AdminSecurityMinecraftAccount>,
    pub(crate) web_ban: Option<AdminSecurityWebBan>,
}

#[derive(serde::Serialize, Clone)]
pub(crate) struct AdminSecurityWebBan {
    pub(crate) reason: String,
    pub(crate) banned_by_name: String,
    pub(crate) banned_at: String,
    pub(crate) expires_at: Option<String>,
}

pub(crate) async fn active_web_ban(
    pool: &sqlx::PgPool,
    user_id: i64,
) -> Result<Option<AdminSecurityWebBan>, StatusCode> {
    let row = sqlx::query(
        "SELECT reason, banned_by_name, banned_at::text AS banned_at, expires_at::text AS expires_at
         FROM user_web_bans
         WHERE user_id = $1 AND (expires_at IS NULL OR expires_at > now())",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| internal_error(e))?;
    Ok(row.map(|r| AdminSecurityWebBan {
        reason: r.get("reason"),
        banned_by_name: r.get("banned_by_name"),
        banned_at: r.get("banned_at"),
        expires_at: r.get("expires_at"),
    }))
}

#[derive(serde::Serialize)]
pub(crate) struct AdminSecurityUsersResponse {
    pub(crate) users: Vec<AdminSecurityUserSummary>,
}

pub(crate) async fn admin_list_security_users(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminSecuritySearchQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let q = query.q.unwrap_or_default().trim().to_lowercase();
    if q.chars().count() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let limit = query.limit.unwrap_or(50).clamp(1, 100);

    let rows = sqlx::query(
        "WITH matched_users AS (
             SELECT u.id, u.login, u.login_displayed, u.email, u.displayed_nickname, u.is_admin, u.is_moderator
             FROM users u
             WHERE $1 = ''
                OR strpos(lower(u.login), $1) > 0
                OR strpos(lower(u.login_displayed), $1) > 0
                OR strpos(lower(u.email), $1) > 0
                OR strpos(lower(u.displayed_nickname), $1) > 0
                OR EXISTS (
                    SELECT 1 FROM minecraft_accounts ma
                    WHERE ma.user_id = u.id
                      AND (strpos(lower(ma.username), $1) > 0 OR strpos(lower(ma.uuid), $1) > 0)
                )
                OR EXISTS (
                    SELECT 1 FROM sessions s
                    WHERE s.user_id = u.id AND s.ip IS NOT NULL AND strpos(lower(s.ip), $1) > 0
                )
                OR EXISTS (
                    SELECT 1 FROM audit_log a
                    WHERE a.user_id = u.id AND a.ip IS NOT NULL AND strpos(lower(a.ip), $1) > 0
                )
         )
         SELECT mu.id, mu.login, mu.login_displayed, mu.email, mu.displayed_nickname, mu.is_admin, mu.is_moderator,
                (SELECT COUNT(*)::bigint FROM sessions s WHERE s.user_id = mu.id AND s.expires_at > now()) AS active_sessions,
                COALESCE(
                    (SELECT s.ip FROM sessions s WHERE s.user_id = mu.id AND s.ip IS NOT NULL AND s.ip <> '' ORDER BY s.created_at DESC LIMIT 1),
                    (SELECT a.ip FROM audit_log a WHERE a.user_id = mu.id AND a.ip IS NOT NULL AND a.ip <> '' ORDER BY a.id DESC LIMIT 1)
                ) AS last_ip,
                GREATEST(
                    (SELECT MAX(s.created_at) FROM sessions s WHERE s.user_id = mu.id),
                    (SELECT MAX(a.at) FROM audit_log a WHERE a.user_id = mu.id)
                )::text AS last_seen_at,
                lf.locked_until::text AS locked_until,
                COALESCE(lf.failed_count, 0) AS failed_count,
                COALESCE(
                    (SELECT jsonb_agg(jsonb_build_object('uuid', ma.uuid, 'username', ma.username, 'linked_at', ma.linked_at::text) ORDER BY ma.linked_at ASC)::text
                     FROM minecraft_accounts ma WHERE ma.user_id = mu.id),
                    '[]'
                ) AS mc_json,
                wb.reason AS ban_reason,
                wb.banned_by_name AS ban_by_name,
                wb.banned_at::text AS ban_at,
                wb.expires_at::text AS ban_expires_at
         FROM matched_users mu
         LEFT JOIN login_failures lf ON lf.email = mu.email
         LEFT JOIN user_web_bans wb ON wb.user_id = mu.id AND (wb.expires_at IS NULL OR wb.expires_at > now())
         ORDER BY (lf.locked_until IS NOT NULL AND lf.locked_until > now()) DESC,
                  active_sessions DESC,
                  mu.id DESC
         LIMIT $2",
    )
    .bind(&q)
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut users = Vec::with_capacity(rows.len());
    for row in rows {
        let mc_json: String = row.get("mc_json");
        let minecraft_accounts: Vec<AdminSecurityMinecraftAccount> =
            serde_json::from_str(&mc_json).map_err(|e| internal_error(e))?;
        let ban_reason: Option<String> = row.get("ban_reason");
        let web_ban = ban_reason.map(|reason| AdminSecurityWebBan {
            reason,
            banned_by_name: row.get::<Option<String>, _>("ban_by_name").unwrap_or_default(),
            banned_at: row.get::<Option<String>, _>("ban_at").unwrap_or_default(),
            expires_at: row.get("ban_expires_at"),
        });
        users.push(AdminSecurityUserSummary {
            id: row.get("id"),
            login: row.get("login"),
            login_displayed: row.get("login_displayed"),
            email: row.get("email"),
            displayed_nickname: row.get("displayed_nickname"),
            is_admin: row.get("is_admin"),
            is_moderator: row.get("is_moderator"),
            active_sessions: row.get("active_sessions"),
            last_ip: row.get("last_ip"),
            last_seen_at: row.get("last_seen_at"),
            locked_until: row.get("locked_until"),
            failed_count: row.get("failed_count"),
            minecraft_accounts,
            staff_character: None,
            web_ban,
        });
    }

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminSecurityUsersResponse { users }),
    ))
}

#[derive(serde::Serialize)]
pub(crate) struct AdminSecurityUserProfile {
    pub(crate) id: i64,
    pub(crate) login: String,
    pub(crate) login_displayed: String,
    pub(crate) email: String,
    pub(crate) displayed_nickname: String,
    pub(crate) is_admin: bool,
    pub(crate) is_moderator: bool,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminSecurityLockout {
    pub(crate) failed_count: i32,
    pub(crate) first_failed_at: String,
    pub(crate) locked_until: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminSecuritySessionInfo {
    pub(crate) id: i64,
    pub(crate) created_at: String,
    pub(crate) expires_at: String,
    pub(crate) ip: Option<String>,
    pub(crate) user_agent: Option<String>,
    pub(crate) is_current: bool,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminSecuritySharedIpUser {
    pub(crate) id: i64,
    pub(crate) login_displayed: String,
    pub(crate) email: String,
    pub(crate) minecraft_usernames: Vec<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminSecuritySharedIp {
    pub(crate) ip: String,
    pub(crate) users: Vec<AdminSecuritySharedIpUser>,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminSecurityUserDetail {
    pub(crate) user: AdminSecurityUserProfile,
    pub(crate) lockout: Option<AdminSecurityLockout>,
    pub(crate) minecraft_accounts: Vec<AdminSecurityMinecraftAccount>,
    pub(crate) sessions: Vec<AdminSecuritySessionInfo>,
    pub(crate) shared_ips: Vec<AdminSecuritySharedIp>,
    pub(crate) recent_audit: Vec<AdminSecurityAuditEntry>,
    pub(crate) web_ban: Option<AdminSecurityWebBan>,
}

pub(crate) async fn admin_get_security_user_detail(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    headers: HeaderMap,
    Path(target_user_id): Path<i64>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }

    let user_row = sqlx::query(
        "SELECT id, login, login_displayed, email, displayed_nickname, is_admin, is_moderator FROM users WHERE id = $1",
    )
    .bind(target_user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?
    .ok_or(StatusCode::NOT_FOUND)?;

    let email: String = user_row.get("email");
    let login_displayed: String = user_row.get("login_displayed");
    let user = AdminSecurityUserProfile {
        id: user_row.get("id"),
        login: user_row.get("login"),
        login_displayed: login_displayed.clone(),
        email: email.clone(),
        displayed_nickname: user_row.get("displayed_nickname"),
        is_admin: user_row.get("is_admin"),
        is_moderator: user_row.get("is_moderator"),
    };

    let lockout = sqlx::query(
        "SELECT failed_count, first_failed_at::text AS first_failed_at, locked_until::text AS locked_until
         FROM login_failures WHERE email = $1",
    )
    .bind(&email)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?
    .map(|row| AdminSecurityLockout {
        failed_count: row.get("failed_count"),
        first_failed_at: row.get("first_failed_at"),
        locked_until: row.get("locked_until"),
    });

    let mc_rows = sqlx::query(
        "SELECT uuid, username, linked_at::text AS linked_at
         FROM minecraft_accounts
         WHERE user_id = $1
         ORDER BY linked_at ASC",
    )
    .bind(target_user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let minecraft_accounts = mc_rows
        .into_iter()
        .map(|row| AdminSecurityMinecraftAccount {
            uuid: row.get("uuid"),
            username: row.get("username"),
            linked_at: row.get("linked_at"),
        })
        .collect();

    let current_token_hash = session_token_from_headers(&headers).map(|t| hash_token(&t));
    let session_rows = sqlx::query(
        "SELECT id, created_at::text AS created_at, expires_at::text AS expires_at,
                ip, user_agent,
                ($2::text IS NOT NULL AND token_hash = $2) AS is_current
         FROM sessions
         WHERE user_id = $1 AND expires_at > now()
         ORDER BY created_at DESC",
    )
    .bind(target_user_id)
    .bind(current_token_hash.as_deref())
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let sessions = session_rows
        .into_iter()
        .map(|row| AdminSecuritySessionInfo {
            id: row.get("id"),
            created_at: row.get("created_at"),
            expires_at: row.get("expires_at"),
            ip: row.get("ip"),
            user_agent: row.get("user_agent"),
            is_current: row.get("is_current"),
        })
        .collect();

    let shared_rows = sqlx::query(
        "WITH target_ips AS (
             SELECT DISTINCT ip FROM (
                 SELECT ip FROM sessions WHERE user_id = $1 AND ip IS NOT NULL AND ip <> '' AND ip <> 'unknown'
                 UNION
                 SELECT ip FROM audit_log WHERE user_id = $1 AND ip IS NOT NULL AND ip <> '' AND ip <> 'unknown'
             ) t
         ),
         other_ip_users AS (
             SELECT s.ip, s.user_id, MAX(s.created_at) AS seen_at
             FROM sessions s
             JOIN target_ips ti ON ti.ip = s.ip
             WHERE s.user_id <> $1
             GROUP BY s.ip, s.user_id
             UNION ALL
             SELECT a.ip, a.user_id, MAX(a.at) AS seen_at
             FROM audit_log a
             JOIN target_ips ti ON ti.ip = a.ip
             WHERE a.user_id IS NOT NULL AND a.user_id <> $1
             GROUP BY a.ip, a.user_id
         ),
         dedup AS (
             SELECT ip, user_id, MAX(seen_at) AS seen_at
             FROM other_ip_users
             GROUP BY ip, user_id
         )
         SELECT d.ip, u.id AS other_user_id, u.login_displayed, u.email,
                COALESCE(
                    (SELECT jsonb_agg(ma.username ORDER BY ma.linked_at ASC)::text
                     FROM minecraft_accounts ma WHERE ma.user_id = u.id),
                    '[]'
                ) AS mc_names_json
         FROM dedup d
         JOIN users u ON u.id = d.user_id
         ORDER BY d.ip ASC, d.seen_at DESC",
    )
    .bind(target_user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut shared_ips: Vec<AdminSecuritySharedIp> = Vec::new();
    for row in shared_rows {
        let ip: String = row.get("ip");
        let mc_names_json: String = row.get("mc_names_json");
        let minecraft_usernames: Vec<String> =
            serde_json::from_str(&mc_names_json).map_err(|e| internal_error(e))?;
        let entry = AdminSecuritySharedIpUser {
            id: row.get("other_user_id"),
            login_displayed: row.get("login_displayed"),
            email: row.get("email"),
            minecraft_usernames,
        };
        if let Some(last) = shared_ips.last_mut().filter(|g| g.ip == ip) {
            last.users.push(entry);
        } else {
            shared_ips.push(AdminSecuritySharedIp {
                ip,
                users: vec![entry],
            });
        }
    }

    let audit_rows = sqlx::query(
        "SELECT id, at::text AS at, event, user_id, detail, ip, category, level
         FROM audit_log
         WHERE user_id = $1
         ORDER BY id DESC
         LIMIT 50",
    )
    .bind(target_user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let recent_audit = audit_rows
        .into_iter()
        .map(|row| AdminSecurityAuditEntry {
            id: row.get("id"),
            at: row.get("at"),
            event: row.get("event"),
            user_id: row.get("user_id"),
            login: Some(login_displayed.clone()),
            email: Some(email.clone()),
            detail: row.get("detail"),
            ip: row.get("ip"),
            category: row.get("category"),
            level: row.get("level"),
        })
        .collect();

    let web_ban = active_web_ban(&pool, target_user_id).await?;

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminSecurityUserDetail {
            user,
            lockout,
            minecraft_accounts,
            sessions,
            shared_ips,
            recent_audit,
            web_ban,
        }),
    ))
}

#[derive(serde::Serialize)]
pub(crate) struct AdminSecurityAltAccount {
    pub(crate) user_id: i64,
    pub(crate) login_displayed: String,
    pub(crate) email: String,
    pub(crate) minecraft_usernames: Vec<String>,
    pub(crate) last_seen_at: String,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminSecurityAltGroup {
    pub(crate) ip: String,
    pub(crate) account_count: i64,
    pub(crate) last_seen_at: String,
    pub(crate) accounts: Vec<AdminSecurityAltAccount>,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminSecurityAltsResponse {
    pub(crate) groups: Vec<AdminSecurityAltGroup>,
}

pub(crate) async fn admin_get_security_alts(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminSecuritySearchQuery>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let q = query.q.unwrap_or_default().trim().to_lowercase();
    if q.chars().count() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let rows = sqlx::query(
        "WITH ip_users AS (
             SELECT ip, user_id, MAX(seen_at) AS last_seen_at
             FROM (
                 SELECT s.ip, s.user_id, s.created_at AS seen_at
                 FROM sessions s
                 WHERE s.ip IS NOT NULL AND s.ip <> '' AND s.ip <> 'unknown'
                 UNION ALL
                 SELECT a.ip, a.user_id, a.at AS seen_at
                 FROM audit_log a
                 WHERE a.user_id IS NOT NULL AND a.ip IS NOT NULL AND a.ip <> '' AND a.ip <> 'unknown'
             ) raw
             GROUP BY ip, user_id
         ),
         joined AS (
             SELECT iu.ip, u.id AS user_id, u.login_displayed, u.login, u.email,
                    iu.last_seen_at,
                    COALESCE(
                        (SELECT jsonb_agg(ma.username ORDER BY ma.linked_at ASC)::text
                         FROM minecraft_accounts ma WHERE ma.user_id = u.id),
                        '[]'
                    ) AS mc_names_json
             FROM ip_users iu
             JOIN users u ON u.id = iu.user_id
         ),
         multi_ips AS (
             SELECT ip, COUNT(*)::bigint AS account_count, MAX(last_seen_at) AS group_last_seen
             FROM joined
             GROUP BY ip
             HAVING COUNT(*) >= 2
         )
         SELECT j.ip, mi.account_count, mi.group_last_seen::text AS group_last_seen,
                j.user_id, j.login_displayed, j.email, j.last_seen_at::text AS last_seen_at,
                j.mc_names_json
         FROM multi_ips mi
         JOIN joined j ON j.ip = mi.ip
         WHERE $1 = ''
            OR EXISTS (
                SELECT 1 FROM joined jf
                WHERE jf.ip = mi.ip
                  AND (
                      strpos(lower(jf.ip), $1) > 0
                      OR strpos(lower(jf.login), $1) > 0
                      OR strpos(lower(jf.login_displayed), $1) > 0
                      OR strpos(lower(jf.email), $1) > 0
                      OR strpos(lower(jf.mc_names_json), $1) > 0
                  )
            )
         ORDER BY mi.account_count DESC, mi.group_last_seen DESC, j.ip ASC, j.last_seen_at DESC
         LIMIT 500",
    )
    .bind(&q)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut groups: Vec<AdminSecurityAltGroup> = Vec::new();
    for row in rows {
        let ip: String = row.get("ip");
        let mc_names_json: String = row.get("mc_names_json");
        let minecraft_usernames: Vec<String> =
            serde_json::from_str(&mc_names_json).map_err(|e| internal_error(e))?;
        let account = AdminSecurityAltAccount {
            user_id: row.get("user_id"),
            login_displayed: row.get("login_displayed"),
            email: row.get("email"),
            minecraft_usernames,
            last_seen_at: row.get("last_seen_at"),
        };
        if let Some(last) = groups.last_mut().filter(|g| g.ip == ip) {
            last.accounts.push(account);
        } else {
            if groups.len() >= 100 {
                break;
            }
            groups.push(AdminSecurityAltGroup {
                ip,
                account_count: row.get("account_count"),
                last_seen_at: row.get("group_last_seen"),
                accounts: vec![account],
            });
        }
    }

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminSecurityAltsResponse { groups }),
    ))
}

#[derive(serde::Serialize)]
pub(crate) struct AdminRevokeSessionsResponse {
    pub(crate) revoked: u64,
}

pub(crate) async fn admin_revoke_user_session(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Path((target_user_id, session_id)): Path<(i64, i64)>,
) -> Result<Json<AdminRevokeSessionsResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    require_authority_over_user(&pool, &headers, admin_user_id, target_user_id).await?;

    let current_token_hash = session_token_from_headers(&headers).map(|t| hash_token(&t));
    let target_hash: Option<String> = sqlx::query_scalar(
        "SELECT token_hash FROM sessions WHERE id = $1 AND user_id = $2",
    )
    .bind(session_id)
    .bind(target_user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let Some(target_hash) = target_hash else {
        return Err(StatusCode::NOT_FOUND);
    };
    if current_token_hash.as_deref() == Some(target_hash.as_str()) {
        return Err(StatusCode::CONFLICT);
    }

    let result = sqlx::query("DELETE FROM sessions WHERE id = $1 AND user_id = $2")
        .bind(session_id)
        .bind(target_user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    if result.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }

    let ip = client_ip(&headers);
    let detail = format!("target_user_id={target_user_id} session_id={session_id}");
    let _ = audit(
        &pool,
        "admin_session_revoked",
        Some(admin_user_id),
        Some(&detail),
        Some(&ip),
    )
    .await;

    Ok(Json(AdminRevokeSessionsResponse {
        revoked: result.rows_affected(),
    }))
}

pub(crate) async fn admin_revoke_all_user_sessions(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Path(target_user_id): Path<i64>,
) -> Result<Json<AdminRevokeSessionsResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    require_authority_over_user(&pool, &headers, admin_user_id, target_user_id).await?;

    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id = $1)")
        .bind(target_user_id)
        .fetch_one(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    if !exists {
        return Err(StatusCode::NOT_FOUND);
    }

    let current_token_hash = session_token_from_headers(&headers).map(|t| hash_token(&t));
    let result = sqlx::query(
        "DELETE FROM sessions
         WHERE user_id = $1 AND ($2::text IS NULL OR token_hash <> $2)",
    )
    .bind(target_user_id)
    .bind(current_token_hash.as_deref())
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let revoked = result.rows_affected();
    let ip = client_ip(&headers);
    let detail = format!("target_user_id={target_user_id} revoked={revoked}");
    let _ = audit(
        &pool,
        "admin_sessions_revoked_all",
        Some(admin_user_id),
        Some(&detail),
        Some(&ip),
    )
    .await;

    Ok(Json(AdminRevokeSessionsResponse { revoked }))
}

#[derive(serde::Serialize)]
pub(crate) struct AdminUnlockLoginResponse {
    pub(crate) cleared: bool,
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminWebBanInput {
    pub(crate) reason: Option<String>,
    pub(crate) duration_minutes: Option<i64>,
    pub(crate) also_ban_minecraft: Option<bool>,
}

pub(crate) async fn admin_ban_web_user(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Path(target_user_id): Path<i64>,
    Json(input): Json<AdminWebBanInput>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    if target_user_id == admin_user_id {
        return Err(StatusCode::BAD_REQUEST);
    }

    let target_row = sqlx::query("SELECT login FROM users WHERE id = $1")
        .bind(target_user_id)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?
        .ok_or(StatusCode::NOT_FOUND)?;
    let target_login: String = target_row.get("login");
    if is_owner_login(&target_login) {
        return Err(StatusCode::FORBIDDEN);
    }
    require_authority_over_user(&pool, &headers, admin_user_id, target_user_id).await?;

    let duration_minutes = match input.duration_minutes {
        // Zero or less is a mistake, not a permanent ban; permanent is no duration at all.
        Some(m) if !(1..=525_600).contains(&m) => return Err(StatusCode::BAD_REQUEST),
        other => other,
    };

    let reason = input
        .reason
        .unwrap_or_default()
        .trim()
        .chars()
        .take(300)
        .collect::<String>();
    let reason = if reason.is_empty() {
        "Нарушение правил".to_string()
    } else {
        reason
    };

    let banned_by_name = resolve_staff_display_name(&pool, admin_user_id, "WebAdmin").await?;

    let expires_at: Option<String> = if let Some(minutes) = duration_minutes {
        sqlx::query_scalar(
            "INSERT INTO user_web_bans (user_id, reason, banned_by, banned_by_name, banned_at, expires_at)
             VALUES ($1, $2, $3, $4, now(), now() + make_interval(mins => $5))
             ON CONFLICT (user_id) DO UPDATE SET
               reason = EXCLUDED.reason,
               banned_by = EXCLUDED.banned_by,
               banned_by_name = EXCLUDED.banned_by_name,
               banned_at = now(),
               expires_at = EXCLUDED.expires_at
             RETURNING expires_at::text",
        )
        .bind(target_user_id)
        .bind(&reason)
        .bind(admin_user_id)
        .bind(&banned_by_name)
        .bind(minutes as i32)
        .fetch_one(&pool)
        .await
        .map_err(|e| internal_error(e))?
    } else {
        sqlx::query_scalar(
            "INSERT INTO user_web_bans (user_id, reason, banned_by, banned_by_name, banned_at, expires_at)
             VALUES ($1, $2, $3, $4, now(), NULL)
             ON CONFLICT (user_id) DO UPDATE SET
               reason = EXCLUDED.reason,
               banned_by = EXCLUDED.banned_by,
               banned_by_name = EXCLUDED.banned_by_name,
               banned_at = now(),
               expires_at = NULL
             RETURNING expires_at::text",
        )
        .bind(target_user_id)
        .bind(&reason)
        .bind(admin_user_id)
        .bind(&banned_by_name)
        .fetch_one(&pool)
        .await
        .map_err(|e| internal_error(e))?
    };

    let session_hashes: Vec<String> =
        sqlx::query_scalar("DELETE FROM sessions WHERE user_id = $1 RETURNING token_hash")
            .bind(target_user_id)
            .fetch_all(&pool)
            .await
            .map_err(|e| internal_error(e))?;
    let sessions_revoked = session_hashes.len() as i64;
    if !session_hashes.is_empty() {
        let mut elevated = GLOBAL_ELEVATED_SESSIONS.write().await;
        for h in &session_hashes {
            elevated.remove(h);
        }
    }

    let mut minecraft_banned = 0i64;
    if input.also_ban_minecraft.unwrap_or(false) {
        let mc_rows = sqlx::query("SELECT uuid, username FROM minecraft_accounts WHERE user_id = $1")
            .bind(target_user_id)
            .fetch_all(&pool)
            .await
            .map_err(|e| internal_error(e))?;
        for r in mc_rows {
            let uuid: String = r.get("uuid");
            let username: String = r.get("username");
            if let Some(minutes) = duration_minutes {
                sqlx::query(
                    "INSERT INTO player_bans (uuid, username, reason, banned_by, expires_at, active)
                     VALUES ($1, $2, $3, $4, now() + make_interval(mins => $5), true)",
                )
                .bind(&uuid)
                .bind(&username)
                .bind(&reason)
                .bind(&banned_by_name)
                .bind(minutes as i32)
                .execute(&pool)
                .await
                .map_err(|e| internal_error(e))?;
            } else {
                sqlx::query(
                    "INSERT INTO player_bans (uuid, username, reason, banned_by, expires_at, active)
                     VALUES ($1, $2, $3, $4, NULL, true)",
                )
                .bind(&uuid)
                .bind(&username)
                .bind(&reason)
                .bind(&banned_by_name)
                .execute(&pool)
                .await
                .map_err(|e| internal_error(e))?;
            }
            let _ = queue_server_command(format!("kick {username} {reason}")).await;
            minecraft_banned += 1;
        }
    }

    let ip = client_ip(&headers);
    let _ = audit(
        &pool,
        "admin_web_user_banned",
        Some(admin_user_id),
        Some(&format!("target={target_login} duration={duration_minutes:?} mc={minecraft_banned} reason={reason}")),
        Some(&ip),
    )
    .await;
    let _ = sqlx::query(
        "INSERT INTO moderation_audit_log (admin_user_id, action, target_username, reason, detail)
         VALUES ($1, 'web_ban', $2, $3, $4)",
    )
    .bind(admin_user_id)
    .bind(&target_login)
    .bind(&reason)
    .bind(serde_json::json!({
        "target_user_id": target_user_id,
        "duration_minutes": duration_minutes,
        "sessions_revoked": sessions_revoked,
        "minecraft_banned": minecraft_banned,
        "ip": ip,
    }))
    .execute(&pool)
    .await;

    Ok(Json(serde_json::json!({
        "banned": true,
        "expires_at": expires_at,
        "sessions_revoked": sessions_revoked,
        "minecraft_banned": minecraft_banned,
    })))
}

pub(crate) async fn admin_unban_web_user(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Path(target_user_id): Path<i64>,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    require_authority_over_user(&pool, &headers, admin_user_id, target_user_id).await?;

    sqlx::query("DELETE FROM user_web_bans WHERE user_id = $1")
        .bind(target_user_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;

    let ip = client_ip(&headers);
    let _ = audit(
        &pool,
        "admin_web_user_unbanned",
        Some(admin_user_id),
        Some(&format!("target_user_id={target_user_id}")),
        Some(&ip),
    )
    .await;
    let _ = sqlx::query(
        "INSERT INTO moderation_audit_log (admin_user_id, action, reason, detail)
         VALUES ($1, 'web_unban', 'Unbanned', $2)",
    )
    .bind(admin_user_id)
    .bind(serde_json::json!({ "target_user_id": target_user_id, "ip": ip }))
    .execute(&pool)
    .await;

    Ok(Json(serde_json::json!({ "unbanned": true })))
}

pub(crate) async fn admin_unlock_user_login(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Path(target_user_id): Path<i64>,
) -> Result<Json<AdminUnlockLoginResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    require_authority_over_user(&pool, &headers, admin_user_id, target_user_id).await?;

    let email: Option<String> = sqlx::query_scalar("SELECT email FROM users WHERE id = $1")
        .bind(target_user_id)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    let Some(email) = email else {
        return Err(StatusCode::NOT_FOUND);
    };

    let result = sqlx::query("DELETE FROM login_failures WHERE email = $1")
        .bind(&email)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;

    let ip = client_ip(&headers);
    let detail = format!("target_user_id={target_user_id} email={email}");
    let _ = audit(
        &pool,
        "admin_login_unlocked",
        Some(admin_user_id),
        Some(&detail),
        Some(&ip),
    )
    .await;

    Ok(Json(AdminUnlockLoginResponse {
        cleared: result.rows_affected() > 0,
    }))
}

#[derive(serde::Serialize)]
pub(crate) struct AdminUnlinkMinecraftResponse {
    pub(crate) unlinked: bool,
}

pub(crate) async fn admin_unlink_user_minecraft(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Path((target_user_id, uuid)): Path<(i64, String)>,
) -> Result<Json<AdminUnlinkMinecraftResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    require_authority_over_user(&pool, &headers, admin_user_id, target_user_id).await?;
    let uuid = uuid.trim().to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    sqlx::query("SELECT 1 FROM minecraft_accounts WHERE uuid = $1 AND user_id = $2 FOR UPDATE")
        .bind(&uuid)
        .bind(target_user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?
        .ok_or(StatusCode::NOT_FOUND)?;
    if minecraft_account_is_busy(&mut tx, &uuid).await? {
        return Err(StatusCode::CONFLICT);
    }
    let username: Option<String> = sqlx::query_scalar(
        "DELETE FROM minecraft_accounts
         WHERE user_id = $1 AND uuid = $2
         RETURNING username",
    )
    .bind(target_user_id)
    .bind(&uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    tx.commit().await.map_err(|e| internal_error(e))?;

    let Some(username) = username else {
        return Err(StatusCode::NOT_FOUND);
    };

    let ip = client_ip(&headers);
    let detail = format!("target_user_id={target_user_id} uuid={uuid} username={username}");
    let _ = audit(
        &pool,
        "admin_minecraft_unlinked",
        Some(admin_user_id),
        Some(&detail),
        Some(&ip),
    )
    .await;

    Ok(Json(AdminUnlinkMinecraftResponse { unlinked: true }))
}

pub(crate) async fn admin_list_security_staff(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<impl IntoResponse, StatusCode> {
    if !is_user_admin(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }

    let rows = sqlx::query(
        "SELECT u.id, u.login, u.login_displayed, u.email, u.displayed_nickname, u.is_admin, u.is_moderator,
                (SELECT COUNT(*)::bigint FROM sessions s WHERE s.user_id = u.id AND s.expires_at > now()) AS active_sessions,
                (SELECT s.ip FROM sessions s WHERE s.user_id = u.id AND s.ip IS NOT NULL AND s.ip <> '' ORDER BY s.created_at DESC LIMIT 1) AS last_ip,
                (SELECT MAX(s.created_at) FROM sessions s WHERE s.user_id = u.id)::text AS last_seen_at,
                COALESCE(
                    (SELECT jsonb_agg(jsonb_build_object('uuid', ma.uuid, 'username', ma.username, 'linked_at', ma.linked_at::text) ORDER BY ma.linked_at ASC)::text
                     FROM minecraft_accounts ma WHERE ma.user_id = u.id),
                    '[]'
                ) AS mc_json,
                sm.uuid AS staff_uuid,
                sm.username AS staff_username,
                sm.linked_at::text AS staff_linked_at
         FROM users u
         LEFT JOIN staff_minecraft_accounts sm ON sm.user_id = u.id
         WHERE u.is_admin = true OR u.is_moderator = true
         ORDER BY u.is_admin DESC, u.is_moderator DESC, u.id ASC",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut users = Vec::with_capacity(rows.len());
    for row in rows {
        let mc_json: String = row.get("mc_json");
        let minecraft_accounts: Vec<AdminSecurityMinecraftAccount> =
            serde_json::from_str(&mc_json).map_err(|e| internal_error(e))?;
        let staff_uuid: Option<String> = row.try_get("staff_uuid").ok().flatten();
        let staff_character = staff_uuid.map(|uuid| AdminSecurityMinecraftAccount {
            uuid,
            username: row.try_get("staff_username").unwrap_or_default(),
            linked_at: row.try_get("staff_linked_at").unwrap_or_default(),
        });
        users.push(AdminSecurityUserSummary {
            id: row.get("id"),
            login: row.get("login"),
            login_displayed: row.get("login_displayed"),
            email: row.get("email"),
            displayed_nickname: row.get("displayed_nickname"),
            is_admin: row.get("is_admin"),
            is_moderator: row.get("is_moderator"),
            active_sessions: row.get("active_sessions"),
            last_ip: row.get("last_ip"),
            last_seen_at: row.get("last_seen_at"),
            locked_until: None,
            failed_count: 0,
            minecraft_accounts,
            staff_character,
            web_ban: None,
        });
    }

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminSecurityUsersResponse { users }),
    ))
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminSetModeratorInput {
    pub(crate) is_moderator: bool,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminSetModeratorResponse {
    pub(crate) id: i64,
    pub(crate) is_moderator: bool,
}

pub(crate) async fn admin_set_user_moderator(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id: admin_user_id }: SessionUser,
    headers: HeaderMap,
    Path(target_user_id): Path<i64>,
    Json(input): Json<AdminSetModeratorInput>,
) -> Result<Json<AdminSetModeratorResponse>, StatusCode> {
    if !is_user_admin(&pool, admin_user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    require_authority_over_user(&pool, &headers, admin_user_id, target_user_id).await?;

    let row = sqlx::query(
        "UPDATE users
         SET is_moderator = $2
         WHERE id = $1
         RETURNING id, is_moderator, login_displayed",
    )
    .bind(target_user_id)
    .bind(input.is_moderator)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?
    .ok_or(StatusCode::NOT_FOUND)?;

    let login_displayed: String = row.get("login_displayed");
    if !input.is_moderator && !is_user_admin(&pool, target_user_id).await? {
        let _ = sqlx::query("DELETE FROM staff_minecraft_accounts WHERE user_id = $1")
            .bind(target_user_id)
            .execute(&pool)
            .await;
        let _ = sqlx::query("DELETE FROM staff_link_codes WHERE user_id = $1")
            .bind(target_user_id)
            .execute(&pool)
            .await;
    }
    let ip = client_ip(&headers);
    let detail = format!(
        "target_user_id={target_user_id} login={login_displayed} is_moderator={}",
        input.is_moderator
    );
    let _ = audit(
        &pool,
        "admin_moderator_role_changed",
        Some(admin_user_id),
        Some(&detail),
        Some(&ip),
    )
    .await;

    Ok(Json(AdminSetModeratorResponse {
        id: row.get("id"),
        is_moderator: row.get("is_moderator"),
    }))
}
