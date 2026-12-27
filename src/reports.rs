//! Player and bug reports.

use crate::*;

//
// A report is written either on the website (a session user) or in game with
// /report (the plugin posts to /internal/reports with the service token). Both
// paths share one validation helper and one cooldown; the operator triages them
// in the admin panel. There is exactly one allowed target: a player report.

pub(crate) const REPORT_COOLDOWN_SECONDS: i64 = 60;
pub(crate) const REPORT_SUBJECT_MAX: usize = 120;
pub(crate) const REPORT_BODY_MAX: usize = 4000;
pub(crate) const REPORT_NOTE_MAX: usize = 300;
pub(crate) const REPORT_LIST_LIMIT: i64 = 50;

#[derive(serde::Deserialize)]
pub(crate) struct ReportCreateInput {
    pub(crate) kind: String,
    pub(crate) subject: String,
    pub(crate) body: String,
    /// Only meaningful on a player report; rejected on the other kinds.
    #[serde(default)]
    pub(crate) target_username: Option<String>,
}

pub(crate) struct NormalizedReport {
    pub(crate) kind: String,
    pub(crate) subject: String,
    pub(crate) body: String,
    pub(crate) target_username: Option<String>,
}

pub(crate) fn sanitize_report_body(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<String> = Vec::new();
    let mut prev_empty = false;
    for line in normalized.split('\n') {
        let clean_line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if clean_line.is_empty() {
            if !lines.is_empty() && !prev_empty {
                lines.push(String::new());
                prev_empty = true;
            }
        } else {
            lines.push(clean_line);
            prev_empty = false;
        }
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines.join("\n")
}

pub(crate) fn normalize_report(
    kind: &str,
    subject: &str,
    body: &str,
    target_username: Option<&str>,
) -> Result<NormalizedReport, StatusCode> {
    let kind = kind.trim().to_lowercase();
    if !matches!(kind.as_str(), "bug" | "player" | "other") {
        return Err(StatusCode::BAD_REQUEST);
    }
    let subject = subject.split_whitespace().collect::<Vec<_>>().join(" ");
    let body = sanitize_report_body(body);
    if subject.is_empty() || body.is_empty()
        || subject.chars().count() > REPORT_SUBJECT_MAX
        || body.chars().count() > REPORT_BODY_MAX
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let target = target_username
        .map(str::trim)
        .filter(|target| !target.is_empty());
    let target = match (kind.as_str(), target) {
        ("player", Some(target)) => {
            if !is_minecraft_username(target) {
                return Err(StatusCode::BAD_REQUEST);
            }
            Some(target.to_owned())
        }
        (_, Some(_)) | ("player", None) => return Err(StatusCode::BAD_REQUEST),
        _ => None,
    };
    Ok(NormalizedReport { kind, subject, body, target_username: target })
}

#[derive(serde::Serialize, Clone)]
pub(crate) struct ReportCommentView {
    pub(crate) id: i64,
    pub(crate) author_role: String,
    pub(crate) author_name: String,
    pub(crate) source: String,
    pub(crate) body: String,
    pub(crate) created_at: String,
}

pub(crate) async fn load_report_comments_map(
    pool: &sqlx::PgPool,
    report_ids: &[String],
) -> Result<std::collections::HashMap<String, Vec<ReportCommentView>>, StatusCode> {
    let mut map: std::collections::HashMap<String, Vec<ReportCommentView>> =
        std::collections::HashMap::new();
    if report_ids.is_empty() {
        return Ok(map);
    }
    let rows = sqlx::query(
        "SELECT id, report_id::text AS report_id, author_role, author_name, source, body, created_at::text AS created_at
         FROM report_comments
         WHERE report_id::text = ANY($1::text[])
         ORDER BY id ASC",
    )
    .bind(report_ids)
    .fetch_all(pool)
    .await
    .map_err(|e| internal_error(e))?;

    for r in rows {
        let rid: String = r.try_get("report_id").map_err(|e| internal_error(e))?;
        map.entry(rid).or_default().push(ReportCommentView {
            id: r.try_get("id").map_err(|e| internal_error(e))?,
            author_role: r.try_get("author_role").map_err(|e| internal_error(e))?,
            author_name: r.try_get("author_name").map_err(|e| internal_error(e))?,
            source: r.try_get("source").map_err(|e| internal_error(e))?,
            body: r.try_get("body").map_err(|e| internal_error(e))?,
            created_at: r.try_get("created_at").map_err(|e| internal_error(e))?,
        });
    }
    Ok(map)
}

pub(crate) async fn insert_report_comment(
    pool: &sqlx::PgPool,
    report_id: &str,
    author_role: &str,
    author_name: &str,
    author_user_id: Option<i64>,
    source: &str,
    body: &str,
) -> Result<ReportCommentView, StatusCode> {
    let row = sqlx::query(
        "INSERT INTO report_comments (report_id, author_role, author_name, author_user_id, source, body)
         VALUES ($1::uuid, $2, $3, $4, $5, $6)
         RETURNING id, author_role, author_name, source, body, created_at::text AS created_at",
    )
    .bind(report_id)
    .bind(author_role)
    .bind(author_name)
    .bind(author_user_id)
    .bind(source)
    .bind(body)
    .fetch_one(pool)
    .await
    .map_err(|e| internal_error(e))?;

    if author_role == "staff" {
        let clipped_note: String = body.chars().take(REPORT_NOTE_MAX).collect();
        let rep = sqlx::query(
            "UPDATE reports SET status_note = $2, updated_at = now()
             WHERE id = $1::uuid
             RETURNING reporter_user_id, reporter_uuid, subject",
        )
        .bind(report_id)
        .bind(&clipped_note)
        .fetch_optional(pool)
        .await
        .map_err(|e| internal_error(e))?;
        if let Some(rr) = rep {
            let mut target_uid: Option<i64> = rr.get("reporter_user_id");
            if target_uid.is_none() {
                let ruuid: Option<String> = rr.get("reporter_uuid");
                if let Some(uuid) = ruuid {
                    target_uid = sqlx::query_scalar(
                        "SELECT user_id FROM minecraft_accounts WHERE uuid = $1",
                    )
                    .bind(uuid)
                    .fetch_optional(pool)
                    .await
                    .map_err(|e| internal_error(e))?;
                }
            }
            if let Some(uid) = target_uid {
                let subject: String = rr.get("subject");
                let loc = user_locale_or_ru(pool, uid).await;
                let (title, msg) = if loc == "en" {
                    (
                        "New reply on your report",
                        format!("Report \"{subject}\" — {author_name}: {clipped_note}"),
                    )
                } else {
                    (
                        "Ответ по вашему репорту",
                        format!("Репорт «{subject}» — {author_name}: {clipped_note}"),
                    )
                };
                insert_user_notification(pool, uid, "report", title, &msg, Some("reports")).await;
            }
        }
    } else {
        let _ = sqlx::query("UPDATE reports SET updated_at = now() WHERE id = $1::uuid")
            .bind(report_id)
            .execute(pool)
            .await;
    }

    Ok(ReportCommentView {
        id: row.get("id"),
        author_role: row.get("author_role"),
        author_name: row.get("author_name"),
        source: row.get("source"),
        body: row.get("body"),
        created_at: row.get("created_at"),
    })
}

#[derive(serde::Serialize)]
pub(crate) struct ReportView {
    pub(crate) id: String,
    pub(crate) kind: String,
    pub(crate) subject: String,
    pub(crate) body: String,
    pub(crate) status: String,
    pub(crate) status_note: Option<String>,
    pub(crate) target_username: Option<String>,
    pub(crate) source: String,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
    pub(crate) comments: Vec<ReportCommentView>,
}

pub(crate) fn report_view_from_row(row: &sqlx::postgres::PgRow) -> ReportView {
    ReportView {
        id: row.get("id"),
        kind: row.get("kind"),
        subject: row.get("subject"),
        body: row.get("body"),
        status: row.get("status"),
        status_note: row.get("status_note"),
        target_username: row.get("target_username"),
        source: row.get("source"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        comments: Vec::new(),
    }
}

pub(crate) async fn apply_report_status_update(
    pool: &sqlx::PgPool,
    report_id: &str,
    status: &str,
    note: Option<&str>,
) -> Result<(), StatusCode> {
    let updated = sqlx::query(
        "UPDATE reports
         SET status = $1, status_note = $2, updated_at = now()
         WHERE id::text = $3
         RETURNING reporter_user_id, reporter_uuid, subject",
    )
    .bind(status)
    .bind(note)
    .bind(report_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| internal_error(e))?;
    let Some(updated_row) = updated else {
        return Err(StatusCode::NOT_FOUND);
    };
    let mut target_user_id: Option<i64> = updated_row.get("reporter_user_id");
    if target_user_id.is_none() {
        let reporter_uuid: Option<String> = updated_row.get("reporter_uuid");
        if let Some(uuid) = reporter_uuid {
            target_user_id = sqlx::query_scalar(
                "SELECT user_id FROM minecraft_accounts WHERE uuid = $1",
            )
            .bind(uuid)
            .fetch_optional(pool)
            .await
            .map_err(|e| internal_error(e))?;
        }
    }
    if let Some(uid) = target_user_id {
        let subject: String = updated_row.get("subject");
        let loc = user_locale_or_ru(pool, uid).await;
        let (title, msg) = if loc == "en" {
            let suffix = note.map(|n| format!(" — {n}")).unwrap_or_default();
            (
                "Report status updated",
                format!("Report \"{subject}\": {status}{suffix}"),
            )
        } else {
            let status_ru = match status {
                "reviewed" => "на рассмотрении",
                "resolved" => "решён",
                "dismissed" => "отклонён",
                _ => "открыт",
            };
            let suffix = note.map(|n| format!(" — {n}")).unwrap_or_default();
            (
                "Статус репорта обновлён",
                format!("Репорт «{subject}»: {status_ru}{suffix}"),
            )
        };
        insert_user_notification(pool, uid, "report", title, &msg, Some("reports")).await;
    }
    Ok(())
}

// The website keeps reporter identity on the account: the first linked account
// gives moderation a UUID to inspect, and its absence means a website-only name.
pub(crate) async fn create_report(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<ReportCreateInput>,
) -> Result<Json<ReportView>, StatusCode> {
    let report = normalize_report(&input.kind, &input.subject, &input.body, input.target_username.as_deref())?;

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;

    sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    let on_cooldown: bool = sqlx::query_scalar(
        "SELECT EXISTS(
             SELECT 1 FROM reports
             WHERE reporter_user_id = $1 AND created_at > now() - make_interval(secs => $2)
         )",
    )
    .bind(user_id)
    .bind(REPORT_COOLDOWN_SECONDS)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    if on_cooldown {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    let linked = sqlx::query(
        "SELECT uuid, username FROM minecraft_accounts WHERE user_id = $1 ORDER BY linked_at LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let row = sqlx::query(
        "INSERT INTO reports
             (kind, subject, body, source, reporter_user_id, reporter_uuid, reporter_username, target_username)
         VALUES ($1, $2, $3, 'web', $4, $5, $6, $7)
         RETURNING id::text AS id, kind, subject, body, status, status_note, target_username,
                   source, created_at::text AS created_at, updated_at::text AS updated_at",
    )
    .bind(&report.kind)
    .bind(&report.subject)
    .bind(&report.body)
    .bind(user_id)
    .bind(linked.as_ref().map(|l| l.get::<String, _>("uuid")))
    .bind(linked.as_ref().map(|l| l.get::<String, _>("username")))
    .bind(report.target_username.as_deref())
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    tx.commit().await.map_err(|e| internal_error(e))?;
    let _ = audit(&pool, "report_submitted", Some(user_id), Some(&report.kind), Some("web")).await;
    Ok(Json(report_view_from_row(&row)))
}

pub(crate) async fn my_reports(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<Vec<ReportView>>, StatusCode> {
    let rows = sqlx::query(
        "SELECT id::text AS id, kind, subject, body, status, status_note, target_username,
                source, created_at::text AS created_at, updated_at::text AS updated_at
         FROM reports
         WHERE reporter_user_id = $1
            OR reporter_uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $1)
            OR reporter_discord_id IN (SELECT discord_id FROM discord_accounts WHERE user_id = $1)
            OR reporter_telegram_id IN (SELECT telegram_id FROM telegram_accounts WHERE user_id = $1)
         ORDER BY created_at DESC
         LIMIT $2",
    )
    .bind(user_id)
    .bind(REPORT_LIST_LIMIT)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let ids: Vec<String> = rows.iter().map(|r| r.get::<String, _>("id")).collect();
    let mut comments_map = load_report_comments_map(&pool, &ids).await?;
    let mut views = Vec::with_capacity(rows.len());
    for row in &rows {
        let mut view = report_view_from_row(row);
        view.comments = comments_map.remove(&view.id).unwrap_or_default();
        views.push(view);
    }
    Ok(Json(views))
}

#[derive(serde::Deserialize)]
pub(crate) struct ReportReplyInput {
    pub(crate) body: String,
}

pub(crate) async fn reply_my_report(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(report_id): Path<String>,
    Json(input): Json<ReportReplyInput>,
) -> Result<(StatusCode, Json<ReportCommentView>), StatusCode> {
    let rid = report_id.trim();
    if !is_uuid(rid) {
        return Err(StatusCode::NOT_FOUND);
    }
    let body = sanitize_report_body(&input.body);
    if body.is_empty() || body.chars().count() > 2000 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let row = sqlx::query(
        "SELECT status FROM reports
         WHERE id = $1::uuid
           AND (reporter_user_id = $2
                OR reporter_uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $2)
                OR reporter_discord_id IN (SELECT discord_id FROM discord_accounts WHERE user_id = $2)
                OR reporter_telegram_id IN (SELECT telegram_id FROM telegram_accounts WHERE user_id = $2))",
    )
    .bind(rid)
    .bind(user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let Some(r) = row else {
        return Err(StatusCode::NOT_FOUND);
    };
    let status: String = r.get("status");
    if matches!(status.as_str(), "resolved" | "dismissed") {
        return Err(StatusCode::CONFLICT);
    }
    let mc_name: Option<String> = sqlx::query_scalar(
        "SELECT username FROM minecraft_accounts WHERE user_id = $1 ORDER BY linked_at LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let author_name = match mc_name {
        Some(n) => n,
        None => sqlx::query_scalar::<_, String>("SELECT login_displayed FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?
            .unwrap_or_else(|| "Игрок".to_owned()),
    };
    let comment = insert_report_comment(&pool, rid, "reporter", &author_name, Some(user_id), "web", &body).await?;
    let _ = audit(&pool, "report_reply", Some(user_id), Some(rid), Some("web")).await;
    Ok((StatusCode::CREATED, Json(comment)))
}

pub(crate) async fn admin_reply_report(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(report_id): Path<String>,
    Json(input): Json<ReportReplyInput>,
) -> Result<(StatusCode, Json<ReportCommentView>), StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let rid = report_id.trim();
    if !is_uuid(rid) {
        return Err(StatusCode::NOT_FOUND);
    }
    let body = sanitize_report_body(&input.body);
    if body.is_empty() || body.chars().count() > 2000 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM reports WHERE id = $1::uuid)")
        .bind(rid)
        .fetch_one(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    if !exists {
        return Err(StatusCode::NOT_FOUND);
    }
    let author_name: String = sqlx::query_scalar("SELECT login_displayed FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?
        .unwrap_or_else(|| "Модератор".to_owned());
    let comment = insert_report_comment(&pool, rid, "staff", &author_name, Some(user_id), "web", &body).await?;
    let _ = audit(&pool, "report_reply", Some(user_id), Some(rid), Some("web")).await;
    Ok((StatusCode::CREATED, Json(comment)))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalReportReplyRequest {
    pub(crate) report_id: String,
    pub(crate) author_role: String,
    pub(crate) author_name: String,
    pub(crate) source: String,
    pub(crate) body: String,
    #[serde(default)]
    pub(crate) telegram_id: Option<i64>,
    #[serde(default)]
    pub(crate) discord_id: Option<String>,
    #[serde(default)]
    pub(crate) uuid: Option<String>,
}

pub(crate) async fn internal_report_reply(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(input): Json<InternalReportReplyRequest>,
) -> Result<(StatusCode, Json<ReportCommentView>), StatusCode> {
    require_service_token(&headers)?;
    let author_role = input.author_role.trim();
    let source = input.source.trim();
    if !matches!(author_role, "staff" | "reporter")
        || !matches!(source, "web" | "game" | "discord" | "telegram")
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let body = sanitize_report_body(&input.body);
    let author_name = input.author_name.trim();
    if body.is_empty() || body.chars().count() > 2000 || author_name.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }

    let raw_rid = input.report_id.trim();
    let resolved_rid: String = if raw_rid == "latest" && author_role == "reporter" {
        if let Some(uuid) = input.uuid.as_deref().map(str::trim).filter(|s| is_uuid(s)) {
            let ulow = uuid.to_lowercase();
            let linked_uid: Option<i64> = sqlx::query_scalar(
                "SELECT user_id FROM minecraft_accounts WHERE uuid = $1",
            )
            .bind(&ulow)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?;
            sqlx::query_scalar(
                "SELECT id::text FROM reports
                 WHERE status IN ('open', 'reviewed')
                   AND (reporter_uuid = $1
                        OR ($2::bigint IS NOT NULL AND (
                            reporter_user_id = $2
                            OR reporter_uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $2)
                            OR reporter_discord_id IN (SELECT discord_id FROM discord_accounts WHERE user_id = $2)
                            OR reporter_telegram_id IN (SELECT telegram_id FROM telegram_accounts WHERE user_id = $2)
                        )))
                 ORDER BY updated_at DESC
                 LIMIT 1",
            )
            .bind(&ulow)
            .bind(linked_uid)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?
            .ok_or(StatusCode::NOT_FOUND)?
        } else if let Some(tg_id) = input.telegram_id.filter(|id| *id > 0) {
            let linked_uid: Option<i64> = sqlx::query_scalar(
                "SELECT user_id FROM telegram_accounts WHERE telegram_id = $1",
            )
            .bind(tg_id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?;
            sqlx::query_scalar(
                "SELECT id::text FROM reports
                 WHERE status IN ('open', 'reviewed')
                   AND (reporter_telegram_id = $1
                        OR ($2::bigint IS NOT NULL AND (
                            reporter_user_id = $2
                            OR reporter_uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $2)
                            OR reporter_discord_id IN (SELECT discord_id FROM discord_accounts WHERE user_id = $2)
                            OR reporter_telegram_id IN (SELECT telegram_id FROM telegram_accounts WHERE user_id = $2)
                        )))
                 ORDER BY updated_at DESC
                 LIMIT 1",
            )
            .bind(tg_id)
            .bind(linked_uid)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?
            .ok_or(StatusCode::NOT_FOUND)?
        } else if let Some(dc_id) = input.discord_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let linked_uid: Option<i64> = sqlx::query_scalar(
                "SELECT user_id FROM discord_accounts WHERE discord_id = $1",
            )
            .bind(dc_id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?;
            sqlx::query_scalar(
                "SELECT id::text FROM reports
                 WHERE status IN ('open', 'reviewed')
                   AND (reporter_discord_id = $1
                        OR ($2::bigint IS NOT NULL AND (
                            reporter_user_id = $2
                            OR reporter_uuid IN (SELECT uuid FROM minecraft_accounts WHERE user_id = $2)
                            OR reporter_discord_id IN (SELECT discord_id FROM discord_accounts WHERE user_id = $2)
                            OR reporter_telegram_id IN (SELECT telegram_id FROM telegram_accounts WHERE user_id = $2)
                        )))
                 ORDER BY updated_at DESC
                 LIMIT 1",
            )
            .bind(dc_id)
            .bind(linked_uid)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?
            .ok_or(StatusCode::NOT_FOUND)?
        } else {
            return Err(StatusCode::BAD_REQUEST);
        }
    } else if is_uuid(raw_rid) {
        raw_rid.to_owned()
    } else {
        return Err(StatusCode::BAD_REQUEST);
    };

    let rep_row = sqlx::query(
        "SELECT status, reporter_user_id, reporter_uuid, reporter_discord_id, reporter_telegram_id
         FROM reports WHERE id = $1::uuid",
    )
    .bind(&resolved_rid)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let Some(rr) = rep_row else {
        return Err(StatusCode::NOT_FOUND);
    };

    if author_role == "reporter" {
        let status: String = rr.get("status");
        if matches!(status.as_str(), "resolved" | "dismissed") {
            return Err(StatusCode::CONFLICT);
        }
        let rep_user_id: Option<i64> = rr.get("reporter_user_id");
        let rep_uuid: Option<String> = rr.get("reporter_uuid");
        let rep_discord: Option<String> = rr.get("reporter_discord_id");
        let rep_tg: Option<i64> = rr.get("reporter_telegram_id");
        let mut effective_rep_uid = rep_user_id;
        if effective_rep_uid.is_none() {
            if let Some(ref ru) = rep_uuid {
                effective_rep_uid = sqlx::query_scalar(
                    "SELECT user_id FROM minecraft_accounts WHERE uuid = $1",
                )
                .bind(ru.to_lowercase())
                .fetch_optional(&pool)
                .await
                .map_err(|e| internal_error(e))?;
            }
        }
        if effective_rep_uid.is_none() {
            if let Some(ref dc) = rep_discord {
                effective_rep_uid = sqlx::query_scalar(
                    "SELECT user_id FROM discord_accounts WHERE discord_id = $1",
                )
                .bind(dc)
                .fetch_optional(&pool)
                .await
                .map_err(|e| internal_error(e))?;
            }
        }
        if effective_rep_uid.is_none() {
            if let Some(tg) = rep_tg {
                effective_rep_uid = sqlx::query_scalar(
                    "SELECT user_id FROM telegram_accounts WHERE telegram_id = $1",
                )
                .bind(tg)
                .fetch_optional(&pool)
                .await
                .map_err(|e| internal_error(e))?;
            }
        }
        let mut allowed = false;
        if let Some(tg_id) = input.telegram_id.filter(|id| *id > 0) {
            if rep_tg == Some(tg_id) {
                allowed = true;
            } else if let Some(uid) = effective_rep_uid {
                let linked: Option<i64> = sqlx::query_scalar(
                    "SELECT user_id FROM telegram_accounts WHERE telegram_id = $1",
                )
                .bind(tg_id)
                .fetch_optional(&pool)
                .await
                .map_err(|e| internal_error(e))?;
                allowed = linked == Some(uid);
            }
        }
        if !allowed {
            if let Some(dc_id) = input.discord_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                if rep_discord.as_deref() == Some(dc_id) {
                    allowed = true;
                } else if let Some(uid) = effective_rep_uid {
                    let linked: Option<i64> = sqlx::query_scalar(
                        "SELECT user_id FROM discord_accounts WHERE discord_id = $1",
                    )
                    .bind(dc_id)
                    .fetch_optional(&pool)
                    .await
                    .map_err(|e| internal_error(e))?;
                    allowed = linked == Some(uid);
                }
            }
        }
        if !allowed {
            if let Some(uuid) = input.uuid.as_deref().map(str::trim).filter(|s| is_uuid(s)) {
                let ulow = uuid.to_lowercase();
                if rep_uuid.as_deref().map(|s| s.to_lowercase()).as_deref() == Some(ulow.as_str()) {
                    allowed = true;
                } else if let Some(uid) = effective_rep_uid {
                    let linked: Option<i64> = sqlx::query_scalar(
                        "SELECT user_id FROM minecraft_accounts WHERE uuid = $1",
                    )
                    .bind(&ulow)
                    .fetch_optional(&pool)
                    .await
                    .map_err(|e| internal_error(e))?;
                    allowed = linked == Some(uid);
                }
            }
        }
        if !allowed {
            return Err(StatusCode::FORBIDDEN);
        }
    }

    let comment = insert_report_comment(
        &pool,
        &resolved_rid,
        author_role,
        author_name,
        None,
        source,
        &body,
    )
    .await?;
    let _ = audit(&pool, "report_reply", None, Some(&resolved_rid), Some(source)).await;
    Ok((StatusCode::CREATED, Json(comment)))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalReportInput {
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) kind: String,
    pub(crate) subject: String,
    pub(crate) body: String,
    #[serde(default)]
    pub(crate) target_username: Option<String>,
}

// The game server is the only caller and shares the report budget across its
// whole container address, so the cooldown is per Minecraft UUID here, not per
// IP — the plugin's own 3-second command guard stays independent.
pub(crate) async fn internal_submit_report(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<InternalReportInput>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    let uuid = input.uuid.trim().to_lowercase();
    let username = input.username.trim();
    if !is_uuid(&uuid) || !is_minecraft_username(username) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let report = normalize_report(&input.kind, &input.subject, &input.body, input.target_username.as_deref())?;

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;

    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(&uuid)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    let on_cooldown: bool = sqlx::query_scalar(
        "SELECT EXISTS(
             SELECT 1 FROM reports
             WHERE reporter_uuid = $1 AND created_at > now() - make_interval(secs => $2)
         )",
    )
    .bind(&uuid)
    .bind(REPORT_COOLDOWN_SECONDS)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    if on_cooldown {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    let linked_user_id: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM minecraft_accounts WHERE uuid = $1",
    )
    .bind(&uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    sqlx::query(
        "INSERT INTO reports (kind, subject, body, source, reporter_user_id, reporter_uuid, reporter_username, target_username)
         VALUES ($1, $2, $3, 'game', $4, $5, $6, $7)",
    )
    .bind(&report.kind)
    .bind(&report.subject)
    .bind(&report.body)
    .bind(linked_user_id)
    .bind(&uuid)
    .bind(username)
    .bind(report.target_username.as_deref())
    .execute(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    tx.commit().await.map_err(|e| internal_error(e))?;
    let _ = audit(&pool, "report_submitted", linked_user_id, Some(&uuid), Some("game")).await;
    Ok(StatusCode::OK)
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalGameReportsMineQuery {
    pub(crate) uuid: String,
}

pub(crate) async fn internal_game_reports_mine(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Query(query): Query<InternalGameReportsMineQuery>,
) -> Result<Json<Vec<ReportView>>, StatusCode> {
    require_service_token(&headers)?;
    let uuid = query.uuid.trim().to_lowercase();
    if !is_uuid(&uuid) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let linked_uid: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM minecraft_accounts WHERE uuid = $1",
    )
    .bind(&uuid)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let rows = sqlx::query(
        "SELECT id::text AS id, kind, subject, body, status, status_note, target_username,
                source, created_at::text AS created_at, updated_at::text AS updated_at
         FROM reports
         WHERE reporter_uuid = $1
            OR ($2::bigint IS NOT NULL AND (
                reporter_user_id = $2
                OR reporter_discord_id IN (SELECT discord_id FROM discord_accounts WHERE user_id = $2)
                OR reporter_telegram_id IN (SELECT telegram_id FROM telegram_accounts WHERE user_id = $2)
            ))
         ORDER BY created_at DESC
         LIMIT 5",
    )
    .bind(&uuid)
    .bind(linked_uid)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let ids: Vec<String> = rows.iter().map(|r| r.get::<String, _>("id")).collect();
    let mut comments_map = load_report_comments_map(&pool, &ids).await?;
    let mut views = Vec::with_capacity(rows.len());
    for row in &rows {
        let mut view = report_view_from_row(row);
        view.comments = comments_map.remove(&view.id).unwrap_or_default();
        views.push(view);
    }
    Ok(Json(views))
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalGameReportNotificationsQuery {
    pub(crate) uuids: String,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalGameReportNotification {
    pub(crate) dedupe_key: String,
    pub(crate) kind: String,
    pub(crate) uuid: String,
    pub(crate) subject: String,
    pub(crate) status: String,
    pub(crate) status_note: Option<String>,
    pub(crate) author_name: Option<String>,
    pub(crate) body: Option<String>,
}

#[derive(serde::Serialize)]
pub(crate) struct InternalGameReportNotificationsResponse {
    pub(crate) notifications: Vec<InternalGameReportNotification>,
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalAntiCheatAlertRequest {
    pub(crate) username: String,
    pub(crate) check_name: String,
    #[serde(default)]
    pub(crate) detail: String,
    #[serde(default)]
    pub(crate) action: String,
    #[serde(default)]
    pub(crate) vl: i32,
}

pub(crate) async fn internal_anticheat_alert(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalAntiCheatAlertRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    let username: String = body.username.trim().chars().take(32).collect();
    let check_name: String = body.check_name.trim().chars().take(64).collect();
    if username.is_empty() || check_name.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let detail_raw: String = body.detail.trim().chars().take(240).collect();
    let action = body.action.trim().to_ascii_lowercase();
    let event = if action == "kick" {
        "anticheat_kick"
    } else if action == "mute" {
        "anticheat_mute"
    } else {
        "anticheat_flag"
    };
    let summary = if detail_raw.is_empty() {
        format!("{username} · {check_name} (VL {})", body.vl.max(0))
    } else {
        format!("{username} · {check_name} (VL {}) — {detail_raw}", body.vl.max(0))
    };
    // Optional lookup of the website user linked to this Minecraft nickname.
    let linked_user_id: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM minecraft_accounts WHERE lower(username) = lower($1) LIMIT 1",
    )
    .bind(&username)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let _ = audit(&pool, event, linked_user_id, Some(&summary), None).await;
    Ok(StatusCode::OK)
}

pub(crate) async fn internal_game_report_notifications_pending(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Query(query): Query<InternalGameReportNotificationsQuery>,
) -> Result<Json<InternalGameReportNotificationsResponse>, StatusCode> {
    require_service_token(&headers)?;
    let uuids: Vec<String> = query
        .uuids
        .split(',')
        .map(|s| s.trim().to_lowercase())
        .filter(|s| is_uuid(s))
        .take(200)
        .collect();
    if uuids.is_empty() {
        return Ok(Json(InternalGameReportNotificationsResponse {
            notifications: Vec::new(),
        }));
    }
    let rows = sqlx::query(
        "SELECT DISTINCT ON (r.id, r.status)
                ('report_status:' || r.id::text || ':' || r.status) AS dedupe_key,
                COALESCE(r.reporter_uuid, ma.uuid) AS uuid,
                r.subject,
                r.status,
                r.status_note
         FROM reports r
         LEFT JOIN discord_accounts da_rep ON da_rep.discord_id = r.reporter_discord_id
         LEFT JOIN telegram_accounts ta_rep ON ta_rep.telegram_id = r.reporter_telegram_id
         LEFT JOIN minecraft_accounts ma ON ma.user_id = COALESCE(r.reporter_user_id, da_rep.user_id, ta_rep.user_id)
         WHERE r.status <> 'open'
           AND r.updated_at > now() - interval '24 hours'
           AND COALESCE(r.reporter_uuid, ma.uuid) = ANY($1::text[])
           AND NOT EXISTS (
               SELECT 1 FROM game_report_notifications_sent s
               WHERE s.dedupe_key = 'report_status:' || r.id::text || ':' || r.status
           )
         ORDER BY r.id, r.status, r.updated_at ASC
         LIMIT 25",
    )
    .bind(&uuids)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut notifications = Vec::with_capacity(rows.len());
    for r in rows {
        notifications.push(InternalGameReportNotification {
            dedupe_key: r.try_get("dedupe_key").map_err(|e| internal_error(e))?,
            kind: "status".to_string(),
            uuid: r.try_get("uuid").map_err(|e| internal_error(e))?,
            subject: r.try_get("subject").map_err(|e| internal_error(e))?,
            status: r.try_get("status").map_err(|e| internal_error(e))?,
            status_note: r.try_get("status_note").map_err(|e| internal_error(e))?,
            author_name: None,
            body: None,
        });
    }

    let reply_rows = sqlx::query(
        "SELECT DISTINCT ON (rc.id)
                ('report_reply:' || rc.id::text) AS dedupe_key,
                COALESCE(r.reporter_uuid, ma.uuid) AS uuid,
                r.subject,
                r.status,
                rc.author_name,
                rc.body
         FROM report_comments rc
         JOIN reports r ON r.id = rc.report_id
         LEFT JOIN discord_accounts da_rep ON da_rep.discord_id = r.reporter_discord_id
         LEFT JOIN telegram_accounts ta_rep ON ta_rep.telegram_id = r.reporter_telegram_id
         LEFT JOIN minecraft_accounts ma ON ma.user_id = COALESCE(r.reporter_user_id, da_rep.user_id, ta_rep.user_id)
         WHERE rc.author_role = 'staff'
           AND rc.created_at > now() - interval '24 hours'
           AND COALESCE(r.reporter_uuid, ma.uuid) = ANY($1::text[])
           AND NOT EXISTS (
               SELECT 1 FROM game_report_notifications_sent s
               WHERE s.dedupe_key = 'report_reply:' || rc.id::text
           )
         ORDER BY rc.id ASC
         LIMIT 25",
    )
    .bind(&uuids)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    for r in reply_rows {
        notifications.push(InternalGameReportNotification {
            dedupe_key: r.try_get("dedupe_key").map_err(|e| internal_error(e))?,
            kind: "reply".to_string(),
            uuid: r.try_get("uuid").map_err(|e| internal_error(e))?,
            subject: r.try_get("subject").map_err(|e| internal_error(e))?,
            status: r.try_get("status").map_err(|e| internal_error(e))?,
            status_note: None,
            author_name: Some(r.try_get("author_name").map_err(|e| internal_error(e))?),
            body: Some(r.try_get("body").map_err(|e| internal_error(e))?),
        });
    }

    // Marketplace sale notifications for online sellers in-game
    let sale_rows = sqlx::query(
        "SELECT DISTINCT ON (n.id)
                ('market_sold:' || n.id::text) AS dedupe_key,
                ma.uuid,
                n.title,
                n.message
         FROM user_notifications n
         JOIN minecraft_accounts ma ON ma.user_id = n.user_id
         WHERE n.kind = 'market'
           AND n.created_at > now() - interval '24 hours'
           AND ma.uuid = ANY($1::text[])
           AND NOT EXISTS (
               SELECT 1 FROM game_report_notifications_sent s
               WHERE s.dedupe_key = 'market_sold:' || n.id::text
           )
         ORDER BY n.id, n.created_at ASC
         LIMIT 25",
    )
    .bind(&uuids)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    for r in sale_rows {
        notifications.push(InternalGameReportNotification {
            dedupe_key: r.try_get("dedupe_key").map_err(|e| internal_error(e))?,
            kind: "market_sold".to_string(),
            uuid: r.try_get("uuid").map_err(|e| internal_error(e))?,
            subject: r.try_get("title").map_err(|e| internal_error(e))?,
            status: "sold".to_string(),
            status_note: None,
            author_name: None,
            body: Some(r.try_get("message").map_err(|e| internal_error(e))?),
        });
    }

    notifications.truncate(50);
    Ok(Json(InternalGameReportNotificationsResponse { notifications }))
}

pub(crate) async fn internal_game_report_notifications_ack(
    headers: HeaderMap,
    State(pool): State<sqlx::PgPool>,
    Json(body): Json<InternalDiscordNotificationsAckRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if body.dedupe_keys.len() > 100 {
        return Err(StatusCode::BAD_REQUEST);
    }
    for key in &body.dedupe_keys {
        if key.is_empty() || key.len() > 160 {
            continue;
        }
        sqlx::query(
            "INSERT INTO game_report_notifications_sent (dedupe_key, sent_at)
             VALUES ($1, now())
             ON CONFLICT (dedupe_key) DO NOTHING",
        )
        .bind(key)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    }
    let _ = sqlx::query(
        "DELETE FROM game_report_notifications_sent WHERE sent_at < now() - interval '14 days'",
    )
    .execute(&pool)
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminReportsQuery {
    pub(crate) status: Option<String>,
    pub(crate) limit: Option<i64>,
}

#[derive(serde::Serialize)]
pub(crate) struct AdminReportView {
    pub(crate) id: String,
    pub(crate) kind: String,
    pub(crate) subject: String,
    pub(crate) body: String,
    pub(crate) status: String,
    pub(crate) status_note: Option<String>,
    pub(crate) reporter_uuid: Option<String>,
    pub(crate) reporter_username: Option<String>,
    pub(crate) target_username: Option<String>,
    pub(crate) source: String,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
    pub(crate) comments: Vec<ReportCommentView>,
}

pub(crate) async fn admin_list_reports(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Query(query): Query<AdminReportsQuery>,
) -> Result<Json<Vec<AdminReportView>>, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let status = query.status.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if let Some(status) = status {
        if !matches!(status, "open" | "reviewed" | "resolved" | "dismissed") {
            return Err(StatusCode::BAD_REQUEST);
        }
    }
    let limit = query.limit.unwrap_or(100).clamp(1, 200);

    let rows = sqlx::query(
        "SELECT r.id::text AS id, r.kind, r.subject, r.body, r.status, r.status_note,
                r.reporter_uuid,
                COALESCE(r.reporter_username, u.login_displayed) AS reporter_username,
                r.target_username,
                r.source,
                r.created_at::text AS created_at, r.updated_at::text AS updated_at
         FROM reports r
         LEFT JOIN users u ON u.id = r.reporter_user_id
         WHERE ($1::text IS NULL OR r.status = $1)
         ORDER BY r.created_at DESC
         LIMIT $2",
    )
    .bind(status)
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let ids: Vec<String> = rows.iter().map(|r| r.get::<String, _>("id")).collect();
    let mut comments_map = load_report_comments_map(&pool, &ids).await?;

    let reports = rows
        .iter()
        .map(|r| {
            let id: String = r.get("id");
            let comments = comments_map.remove(&id).unwrap_or_default();
            AdminReportView {
                id,
                kind: r.get("kind"),
                subject: r.get("subject"),
                body: r.get("body"),
                status: r.get("status"),
                status_note: r.get("status_note"),
                reporter_uuid: r.get("reporter_uuid"),
                reporter_username: r.get("reporter_username"),
                target_username: r.get("target_username"),
                source: r.get("source"),
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
                comments,
            }
        })
        .collect();
    Ok(Json(reports))
}

#[derive(serde::Deserialize)]
pub(crate) struct AdminReportStatusInput {
    pub(crate) status: String,
    #[serde(default)]
    pub(crate) note: Option<String>,
}

pub(crate) async fn admin_set_report_status(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(report_id): Path<String>,
    Json(input): Json<AdminReportStatusInput>,
) -> Result<StatusCode, StatusCode> {
    if !is_user_staff(&pool, user_id).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let status = input.status.trim();
    if !matches!(status, "open" | "reviewed" | "resolved" | "dismissed") {
        return Err(StatusCode::BAD_REQUEST);
    }
    let note = input
        .note
        .as_deref()
        .map(str::trim)
        .filter(|note| !note.is_empty());
    if let Some(note) = note {
        if note.chars().count() > REPORT_NOTE_MAX {
            return Err(StatusCode::BAD_REQUEST);
        }
    }

    apply_report_status_update(&pool, report_id.trim(), status, note).await?;
    if let Some(n) = note {
        let staff_name: String = sqlx::query_scalar("SELECT login_displayed FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?
            .unwrap_or_else(|| "Модератор".to_owned());
        let _ = sqlx::query(
            "INSERT INTO report_comments (report_id, author_role, author_name, author_user_id, source, body)
             VALUES ($1::uuid, 'staff', $2, $3, 'web', $4)",
        )
        .bind(report_id.trim())
        .bind(&staff_name)
        .bind(user_id)
        .bind(n)
        .execute(&pool)
        .await;
    }
    let _ = audit(&pool, "report_status", Some(user_id), Some(status), Some("web")).await;
    Ok(StatusCode::OK)
}
