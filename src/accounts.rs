//! Registration, sign-in, password and email changes.

use crate::*;

pub(crate) async fn register_user(
    State(pool): State<sqlx::PgPool>,
    Json(input): Json<Registration>
) -> Result<impl IntoResponse, StatusCode> {
    if !input.consent_accepted {
        return Err(StatusCode::BAD_REQUEST);
    }
    let email = input.email.trim().to_lowercase();
    let login = input.login.trim().to_lowercase();
    let displayed_nickname = input.displayed_nickname.trim().to_string();
    let missing_text = [email.as_str(), displayed_nickname.as_str(), login.as_str()]
        .iter()
        .any(|value| value.is_empty());
    if
        missing_text ||
        displayed_nickname.chars().count() > 32 ||
        displayed_nickname.chars().any(|ch| ch.is_control() || ch == '§') ||
        login.len() > 32 ||
        !login.chars().all(|ch| { ch.is_ascii_alphanumeric() || matches!(ch, '_' | '!' | '@') }) ||
        email.len() > 254 ||
        !email_address::EmailAddress::is_valid(&email) ||
        !(6..=128).contains(&input.password.chars().count())
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let existing = sqlx
        ::query("SELECT 1 FROM users WHERE email=$1 OR login=$2")
        .bind(&email)
        .bind(&login)
        .fetch_optional(&pool).await
        .map_err(|e| internal_error(e))?;
    match existing {
        Some(_) => {
            return Err(StatusCode::CONFLICT);
        }
        None => {}
    }
    let pw = input.password.clone();
    let password_hash = tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(pw.as_bytes())
            .map(|h| h.to_string())
    })
    .await
    .map_err(|e| internal_error(e))?
    .map_err(|e| internal_error(e))?;
    let challenge = new_session_token()?;
    // Bind the short code to an unguessable browser challenge. Neither the
    // challenge nor the code is stored in plaintext or written to logs.
    let code = registration_code()?;
    let reg_locale = normalize_locale(input.locale.as_deref());
    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    sqlx::query("DELETE FROM pending_registrations WHERE expires_at <= now()")
        .execute(&mut *tx).await.map_err(|e| internal_error(e))?;
    let updated = sqlx::query("INSERT INTO pending_registrations
        (email, challenge_hash, code_hash, displayed_nickname, login, login_displayed, password_hash, locale, expires_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, now() + interval '15 minutes')
        ON CONFLICT (email) DO UPDATE SET challenge_hash = EXCLUDED.challenge_hash,
        code_hash = EXCLUDED.code_hash, displayed_nickname = EXCLUDED.displayed_nickname,
        login = EXCLUDED.login, login_displayed = EXCLUDED.login_displayed,
        password_hash = EXCLUDED.password_hash, locale = EXCLUDED.locale, created_at = now(),
        expires_at = EXCLUDED.expires_at, failed_attempts = 0
        WHERE pending_registrations.created_at <= now() - interval '60 seconds'")
        .bind(&email).bind(hash_token(&challenge)).bind(hash_token(&format!("{challenge}:{code}")))
        .bind(&displayed_nickname).bind(&login).bind(input.login.trim()).bind(password_hash).bind(reg_locale)
        .execute(&mut *tx).await.map_err(|e| internal_error(e))?;
    if updated.rows_affected() == 0 { return Err(StatusCode::TOO_MANY_REQUESTS); }
    // A persistent mailbox budget also applies across changing client IPs.
    if ip_limit_exceeded(&mut *tx, "register_email", 5, 3600, &hash_token(&email)).await
        .map_err(|e| internal_error(e))?.is_some() {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    tx.commit().await.map_err(|e| internal_error(e))?;
    send_code_mail(&pool, vec![(email.clone(), mail_registration(reg_locale, &code))],
        "DELETE FROM pending_registrations WHERE challenge_hash = $1", hash_token(&challenge)).await?;
    let expires_in: i64 = sqlx::query_scalar("SELECT greatest(0, floor(extract(epoch FROM expires_at - clock_timestamp())))::bigint FROM pending_registrations WHERE email = $1")
        .bind(&email).fetch_one(&pool).await.map_err(|e| internal_error(e))?;
    Ok((StatusCode::ACCEPTED, [(header::CACHE_CONTROL, "no-store")], Json(RegistrationChallenge {
        challenge, expires_in: expires_in.min(900) as u32, email_delivery: smtp_mode(),
    })))
}

#[derive(serde::Serialize)]
pub(crate) struct RegistrationChallenge {
    pub(crate) challenge: String,
    pub(crate) expires_in: u32,
    pub(crate) email_delivery: &'static str,
}

pub(crate) fn registration_code() -> Result<String, StatusCode> {
    loop {
        let mut bytes = [0u8; 4];
        getrandom::fill(&mut bytes).map_err(|e| internal_error(e))?;
        let value = u32::from_le_bytes(bytes);
        // Rejection sampling keeps all six-digit codes equally likely.
        if value < 4_294_000_000 { return Ok(format!("{:06}", value % 1_000_000)); }
    }
}

#[derive(serde::Deserialize)]
pub(crate) struct RegistrationConfirmation { pub(crate) challenge: String, pub(crate) code: String }

pub(crate) async fn confirm_registration(
    State(pool): State<sqlx::PgPool>,
    Json(input): Json<RegistrationConfirmation>,
) -> Result<StatusCode, StatusCode> {
    if input.challenge.len() != 64 || !input.challenge.bytes().all(|b| b.is_ascii_hexdigit())
        || input.code.len() != 6 || !input.code.bytes().all(|b| b.is_ascii_digit()) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let row = sqlx::query("SELECT email, code_hash, displayed_nickname, login, login_displayed, password_hash, locale
        FROM pending_registrations WHERE challenge_hash = $1 AND expires_at > now()
        AND failed_attempts < 5 FOR UPDATE")
        .bind(hash_token(&input.challenge)).fetch_optional(&mut *tx).await
        .map_err(|e| internal_error(e))?.ok_or(StatusCode::BAD_REQUEST)?;
    let stored: String = row.try_get("code_hash").map_err(|e| internal_error(e))?;
    let supplied = hash_token(&format!("{}:{}", input.challenge, input.code));
    if !constant_time_eq(stored.as_bytes(), supplied.as_bytes()) {
        sqlx::query("UPDATE pending_registrations SET failed_attempts = failed_attempts + 1 WHERE challenge_hash = $1")
            .bind(hash_token(&input.challenge)).execute(&mut *tx).await.map_err(|e| internal_error(e))?;
        tx.commit().await.map_err(|e| internal_error(e))?;
        return Err(StatusCode::BAD_REQUEST);
    }
    let email: String = row.try_get("email").map_err(|e| internal_error(e))?;
    let login: String = row.try_get("login").map_err(|e| internal_error(e))?;
    let reg_locale: String = row.try_get::<Option<String>, _>("locale").unwrap_or(None)
        .map(|s| normalize_locale(Some(&s)).to_owned())
        .unwrap_or_else(|| "ru".to_owned());
    // The early check improves feedback; the unique constraints arbitrate races.
    if sqlx::query("SELECT 1 FROM users WHERE email = $1 OR login = $2")
        .bind(&email).bind(&login).fetch_optional(&mut *tx).await
        .map_err(|e| internal_error(e))?.is_some() {
        return Err(StatusCode::CONFLICT);
    }
    sqlx::query("INSERT INTO users (displayed_nickname, login, login_displayed, email, password_hash, locale, email_verified_at)
        VALUES ($1, $2, $3, $4, $5, $6, now())")
        .bind(row.try_get::<String, _>("displayed_nickname").map_err(|e| internal_error(e))?)
        .bind(&login)
        .bind(row.try_get::<String, _>("login_displayed").map_err(|e| internal_error(e))?)
        .bind(&email)
        .bind(row.try_get::<String, _>("password_hash").map_err(|e| internal_error(e))?)
        .bind(&reg_locale)
        .execute(&mut *tx).await.map_err(|error| match error {
            sqlx::Error::Database(db) if db.is_unique_violation() => StatusCode::CONFLICT,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        })?;
    sqlx::query("DELETE FROM pending_registrations WHERE email = $1").bind(email)
        .execute(&mut *tx).await.map_err(|e| internal_error(e))?;
    tx.commit().await.map_err(|e| internal_error(e))?;
    let _ = audit(&pool, "account_registered", None, Some(&format!("account={login}")), None).await;
    Ok(StatusCode::CREATED)
}

#[derive(serde::Deserialize)]
pub(crate) struct PasswordResetStart {
    pub(crate) identifier: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct PasswordResetConfirm {
    pub(crate) challenge: String,
    pub(crate) code: String,
    pub(crate) new_password: Option<String>,
}

pub(crate) async fn start_password_reset(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<PasswordResetStart>,
) -> Result<impl IntoResponse, StatusCode> {
    let identifier = input.identifier.trim().to_lowercase();
    if identifier.is_empty() || identifier.chars().count() > 254 {
        return Err(StatusCode::BAD_REQUEST);
    }
    if smtp_mode() == "unavailable" {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }

    // Both limits count what was typed, before the account lookup, so a known and an
    // unknown address get the same answers.
    let identifier_hash = hash_token(&identifier);
    let _ = sqlx::query("DELETE FROM password_reset_requests WHERE requested_at < now() - interval '1 hour'")
        .execute(&pool)
        .await;
    let accepted = sqlx::query(
        "INSERT INTO password_reset_requests (identifier_hash) VALUES ($1)
         ON CONFLICT (identifier_hash) DO UPDATE SET requested_at = now()
         WHERE password_reset_requests.requested_at <= now() - interval '60 seconds'",
    )
    .bind(&identifier_hash)
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    if accepted.rows_affected() == 0
        || ip_limit_exceeded(&pool, "reset_identifier", 5, 3600, &identifier_hash)
            .await
            .map_err(|e| internal_error(e))?
            .is_some()
    {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    let challenge = new_session_token()?;
    let row = sqlx::query(
        "SELECT id, login, email, locale FROM users WHERE email = $1 OR login = $1 ORDER BY (email = $1) DESC LIMIT 1",
    )
    .bind(&identifier)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    if let Some(user_row) = row {
        let user_id: i64 = user_row.try_get("id").map_err(|e| internal_error(e))?;
        let login: String = user_row.try_get("login").map_err(|e| internal_error(e))?;
        let email: String = user_row.try_get("email").map_err(|e| internal_error(e))?;
        let user_locale: String = user_row.try_get::<Option<String>, _>("locale").unwrap_or(None)
            .unwrap_or_else(|| "ru".to_owned());
        let code = registration_code()?;

        let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
        sqlx::query("DELETE FROM password_reset_codes WHERE expires_at <= now()")
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

        let updated = sqlx::query(
            "INSERT INTO password_reset_codes (user_id, challenge_hash, code_hash, expires_at)
             VALUES ($1, $2, $3, now() + interval '15 minutes')
             ON CONFLICT (user_id) DO UPDATE
               SET challenge_hash = EXCLUDED.challenge_hash,
                   code_hash = EXCLUDED.code_hash,
                   created_at = now(),
                   expires_at = EXCLUDED.expires_at,
                   failed_attempts = 0
             WHERE password_reset_codes.created_at <= now() - interval '55 seconds'",
        )
        .bind(user_id)
        .bind(hash_token(&challenge))
        .bind(hash_token(&format!("{challenge}:{code}")))
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

        // Asking once by email and once by login reaches the same account. A second
        // mail is skipped silently: a 429 here would show that the account exists.
        let over_budget = updated.rows_affected() == 0
            || ip_limit_exceeded(&mut *tx, "reset_email", 5, 3600, &hash_token(&email))
                .await
                .map_err(|e| internal_error(e))?
                .is_some();
        if !over_budget {
            tx.commit().await.map_err(|e| internal_error(e))?;
            // Not awaited: the time the mail server takes would give the account away.
            // A failed delivery is reported to the admins by `send_code_mail`.
            let (pool, ip, challenge_hash) = (pool.clone(), client_ip(&headers), hash_token(&challenge));
            let sending = MAIL_IN_PROGRESS.try_read();
            tokio::spawn(async move {
                let _sending = sending;
                let _ = audit(&pool, "password_reset_requested", None, Some(&format!("account={login}")), Some(&ip)).await;
                let _ = send_code_mail(&pool, vec![(email, mail_recovery(&user_locale, &code))],
                    "DELETE FROM password_reset_codes WHERE challenge_hash = $1", challenge_hash).await;
            });
        }
    }

    Ok((
        StatusCode::ACCEPTED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(RegistrationChallenge {
            challenge,
            expires_in: 900,
            email_delivery: smtp_mode(),
        }),
    ))
}

pub(crate) async fn confirm_password_reset(
    State(pool): State<sqlx::PgPool>,
    Json(input): Json<PasswordResetConfirm>,
) -> Result<impl IntoResponse, StatusCode> {
    if input.challenge.len() != 64
        || !input.challenge.bytes().all(|b| b.is_ascii_hexdigit())
        || input.code.len() != 6
        || !input.code.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(StatusCode::BAD_REQUEST);
    }

    let next_password = input.new_password.as_deref().filter(|s| !s.is_empty());
    if let Some(pw) = next_password {
        if !(6..=128).contains(&pw.chars().count()) {
            return Err(StatusCode::BAD_REQUEST);
        }
    }

    let challenge_hash = hash_token(&input.challenge);
    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let row = sqlx::query(
        "SELECT user_id, code_hash, expires_at <= now() AS expired, failed_attempts
         FROM password_reset_codes
         WHERE challenge_hash = $1
         FOR UPDATE",
    )
    .bind(&challenge_hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?
    .ok_or(StatusCode::BAD_REQUEST)?;

    let user_id: i64 = row.try_get("user_id").map_err(|e| internal_error(e))?;
    let stored: String = row.try_get("code_hash").map_err(|e| internal_error(e))?;
    let expired: bool = row.try_get("expired").map_err(|e| internal_error(e))?;
    let failed_attempts: i16 = row.try_get("failed_attempts").map_err(|e| internal_error(e))?;

    if expired || failed_attempts >= 5 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let supplied = hash_token(&format!("{}:{}", input.challenge, input.code));
    if !constant_time_eq(stored.as_bytes(), supplied.as_bytes()) {
        sqlx::query("UPDATE password_reset_codes SET failed_attempts = failed_attempts + 1 WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;
        tx.commit().await.map_err(|e| internal_error(e))?;
        return Err(StatusCode::BAD_REQUEST);
    }

    let email: String = sqlx::query_scalar("SELECT email FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    sqlx::query("DELETE FROM password_reset_codes WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    sqlx::query("DELETE FROM login_failures WHERE email = $1")
        .bind(&email)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    if let Some(pw) = next_password {
        let next_pw = pw.to_owned();
        let new_hash = tokio::task::spawn_blocking(move || {
            Argon2::default().hash_password(next_pw.as_bytes()).map(|h| h.to_string())
        })
        .await
        .map_err(|e| internal_error(e))?
        .map_err(|e| internal_error(e))?;

        sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2")
            .bind(new_hash)
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

        revoke_account_credentials(&mut tx, user_id).await?;
    }

    if active_web_ban(&pool, user_id).await?.is_some() {
        return Err(StatusCode::FORBIDDEN);
    }

    let token = new_session_token()?;
    sqlx::query(
        "INSERT INTO sessions (user_id, token_hash, expires_at) VALUES ($1, $2, now() + make_interval(hours => $3))",
    )
    .bind(user_id)
    .bind(hash_token(&token))
    .bind(SESSION_TTL_HOURS)
    .execute(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    tx.commit().await.map_err(|e| internal_error(e))?;

    let audit_event = if next_password.is_some() { "password_reset" } else { "password_reset_login" };
    let _ = audit(&pool, audit_event, Some(user_id), None, None).await;

    Ok(([(header::SET_COOKIE, session_cookie(&token))], StatusCode::OK))
}

/// Checked when there is no real hash to check (unknown or locked account), so the
/// answer takes as long as a wrong password and does not show which accounts exist.
pub(crate) static DUMMY_PASSWORD_HASH: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    Argon2::default()
        .hash_password(b"no account has this password")
        .map(|hash| hash.to_string())
        .unwrap_or_default()
});

pub(crate) async fn verify_dummy_password(password: String) {
    let _ = tokio::task::spawn_blocking(move || password_matches(&password, &DUMMY_PASSWORD_HASH)).await;
}

pub(crate) async fn login_user(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<Login>
) -> Result<Response, StatusCode> {
    let identifier = input.identifier.trim().to_lowercase();
    let ip = client_ip(&headers);
    // Longer than any password the site accepts, so it cannot be right.
    if input.password.chars().count() > 128 {
        return Err(StatusCode::UNAUTHORIZED);
    }
    // Email wins a cross-field collision; never try another account's password.
    let row = sqlx
        ::query("SELECT id, login, email, password_hash FROM users WHERE email = $1 OR login = $1 ORDER BY (email = $1) DESC LIMIT 1")
        .bind(&identifier)
        .fetch_optional(&pool).await
        .map_err(|e| internal_error(e))?;
    let Some(row) = row else {
        verify_dummy_password(input.password).await;
        return Err(StatusCode::UNAUTHORIZED);
    };
    // Both identifiers share the same canonical account lockout and failure log.
    let email: String = row.try_get("email").map_err(|e| internal_error(e))?;
    if account_is_locked(&pool, &email).await.map_err(|e| internal_error(e))? {
        verify_dummy_password(input.password).await;
        return Err(StatusCode::UNAUTHORIZED);
    }
    let user_id: i64 = row.try_get("id").map_err(|e| internal_error(e))?;
    let login: String = row.try_get("login").map_err(|e| internal_error(e))?;
    let password_hash: String = row
        .try_get("password_hash")
        .map_err(|e| internal_error(e))?;
    let pw = input.password.clone();
    let hash_for_verify = password_hash.clone();
    let verified = tokio::task::spawn_blocking(move || -> Result<bool, String> {
        let parsed = PasswordHash::new(&hash_for_verify).map_err(|e| e.to_string())?;
        Ok(Argon2::default().verify_password(pw.as_bytes(), &parsed).is_ok())
    })
    .await
    .map_err(|e| internal_error(e))?
    .map_err(|e| internal_error(e))?;
    if !verified {
        record_login_failure(&pool, &email).await.map_err(|e| internal_error(e))?;
        let locked = account_is_locked(&pool, &email).await.map_err(|e| internal_error(e))?;
        // No user id: whoever typed this did not prove to be that user, and the shared-IP
        // report must not tie the account to a stranger's address.
        let event = if locked { "login_locked" } else { "login_failed" };
        let _ = audit(&pool, event, None, Some(&format!("account={login}")), Some(&ip)).await;
        return Err(StatusCode::UNAUTHORIZED);
    }
    clear_login_failures(&pool, &email).await.map_err(|e| internal_error(e))?;
    if let Some(ban) = active_web_ban(&pool, user_id).await? {
        let _ = audit(&pool, "login_blocked_banned", Some(user_id), None, Some(&ip)).await;
        return Ok((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "error": "account_banned",
                "reason": ban.reason,
                "expires_at": ban.expires_at,
            })),
        )
            .into_response());
    }
    let token = new_session_token()?;
    let mut login_tx = pool.begin().await.map_err(|e| internal_error(e))?;
    // Serialize session issuance with password/email changes. A password verified
    // before a concurrent change must not create a fresh session afterwards.
    sqlx::query("SELECT id FROM users WHERE id = $1 AND password_hash = $2 AND email = $3 FOR UPDATE")
        .bind(user_id).bind(&password_hash).bind(&email).fetch_optional(&mut *login_tx).await
        .map_err(|e| internal_error(e))?.ok_or(StatusCode::UNAUTHORIZED)?;
    sqlx
        ::query(
            "INSERT INTO sessions (user_id, token_hash, expires_at) VALUES ($1, $2, now() + make_interval(hours => $3))"
        )
        .bind(user_id)
        .bind(hash_token(&token))
        .bind(SESSION_TTL_HOURS)
        .execute(&mut *login_tx).await
        .map_err(|e| internal_error(e))?;
    login_tx.commit().await.map_err(|e| internal_error(e))?;
    let _ = audit(&pool, "login_success", Some(user_id), None, Some(&ip)).await;
    Ok(([(header::SET_COOKIE, session_cookie(&token))], StatusCode::OK).into_response())
}

pub(crate) async fn logout_user(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap
) -> Result<impl IntoResponse, StatusCode> {
    if let Some(token) = session_token_from_headers(&headers) {
        let token_hash = hash_token(&token);
        GLOBAL_ELEVATED_SESSIONS.write().await.remove(&token_hash);
        let user_id: Option<i64> = sqlx
            ::query_scalar("DELETE FROM sessions WHERE token_hash = $1 RETURNING user_id")
            .bind(token_hash)
            .fetch_optional(&pool).await
            .map_err(|e| internal_error(e))?;
        if user_id.is_some() {
            let _ = audit(&pool, "logout", user_id, None, Some(&client_ip(&headers))).await;
        }
    }
    Ok(([(header::SET_COOKIE, cleared_session_cookie())], StatusCode::OK))
}

#[derive(serde::Serialize)]
pub(crate) struct Me {
    pub(crate) id: i64,
    pub(crate) displayed_nickname: String,
    pub(crate) email: String,
    pub(crate) login_displayed: String,
    pub(crate) is_admin: bool,
    pub(crate) is_moderator: bool,
    pub(crate) is_full_admin: bool,
    pub(crate) bank_coins: i64,
    pub(crate) locale: String,
    pub(crate) avatar_url: Option<String>,
    pub(crate) bio: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct ProfileUpdateInput {
    pub(crate) displayed_nickname: String,
    #[serde(default)]
    pub(crate) bio: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct AvatarUpdateInput {
    pub(crate) data_url: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct LocaleUpdateInput {
    pub(crate) locale: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalLocaleSetInput {
    pub(crate) uuid: String,
    pub(crate) locale: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct PasswordChange {
    pub(crate) current_password: String,
    pub(crate) new_password: String,
}

pub(crate) async fn change_password(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<PasswordChange>
) -> Result<impl IntoResponse, StatusCode> {
    security_budget(&pool, user_id).await?;
    if !(6..=128).contains(&input.new_password.chars().count()) || input.new_password == input.current_password {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let row = sqlx::query("SELECT email, password_hash, locale FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id).fetch_one(&mut *tx).await.map_err(|e| internal_error(e))?;
    let hash: String = row.try_get("password_hash").map_err(|e| internal_error(e))?;
    let cur_pw = input.current_password.clone();
    let cur_hash = hash.clone();
    let cur_ok = tokio::task::spawn_blocking(move || password_matches(&cur_pw, &cur_hash))
        .await
        .map_err(|e| internal_error(e))?;
    if !cur_ok { return Err(StatusCode::FORBIDDEN); }
    let next_pw = input.new_password.clone();
    let new_hash = tokio::task::spawn_blocking(move || {
        Argon2::default().hash_password(next_pw.as_bytes()).map(|h| h.to_string())
    })
    .await
    .map_err(|e| internal_error(e))?
    .map_err(|e| internal_error(e))?;
    sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2").bind(new_hash).bind(user_id)
        .execute(&mut *tx).await.map_err(|e| internal_error(e))?;
    revoke_account_credentials(&mut tx, user_id).await?;
    tx.commit().await.map_err(|e| internal_error(e))?;
    let _ = audit(&pool, "password_changed", Some(user_id), None, None).await;
    let email: String = row.try_get("email").map_err(|e| internal_error(e))?;
    let user_locale: String = row.try_get::<Option<String>, _>("locale").unwrap_or(None)
        .unwrap_or_else(|| "ru".to_owned());
    if smtp_mode() != "unavailable" {
        // The password is already changed; the notice must not delay the answer.
        let sending = MAIL_IN_PROGRESS.try_read();
        tokio::spawn(async move {
            let _sending = sending;
            let (subject, text, html) = mail_password_changed(&user_locale);
            let _ = send_account_mail(&email, &subject, text, html).await;
        });
    }
    Ok(([(header::SET_COOKIE, cleared_session_cookie())], StatusCode::NO_CONTENT))
}

pub(crate) async fn revoke_account_credentials(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, user_id: i64) -> Result<(), StatusCode> {
    for query in [
        "DELETE FROM sessions WHERE user_id = $1",
        "DELETE FROM account_email_tokens WHERE user_id = $1",
        "DELETE FROM link_codes WHERE user_id = $1 AND used_at IS NULL",
    ] {
        sqlx::query(query).bind(user_id).execute(&mut **tx).await.map_err(|e| internal_error(e))?;
    }
    Ok(())
}

#[derive(serde::Deserialize)]
pub(crate) struct EmailChange {
    pub(crate) current_password: String,
    pub(crate) new_email: String,
}

pub(crate) async fn request_email_confirmation(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<EmailChange>
) -> Result<StatusCode, StatusCode> {
    security_budget(&pool, user_id).await?;
    let target = input.new_email.trim().to_lowercase();
    if !email_address::EmailAddress::is_valid(&target) { return Err(StatusCode::BAD_REQUEST); }
    let base = std::env::var("PUBLIC_SITE_URL").map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let uri: Uri = base.parse().map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if uri.scheme_str() != Some("https") || uri.authority().is_none()
        || uri.authority().is_some_and(|value| value.as_str().contains('@'))
        || uri.query().is_some() || uri.path() != "/" {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }
    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let row = sqlx::query("SELECT email, password_hash, locale FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id).fetch_one(&mut *tx).await.map_err(|e| internal_error(e))?;
    let hash: String = row.try_get("password_hash").map_err(|e| internal_error(e))?;
    if !password_matches(&input.current_password, &hash) { return Err(StatusCode::FORBIDDEN); }
    let old_email: String = row.try_get("email").map_err(|e| internal_error(e))?;
    let user_locale: String = row.try_get::<Option<String>, _>("locale").unwrap_or(None)
        .unwrap_or_else(|| "ru".to_owned());
    let taken: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE email = $1 AND id <> $2)")
        .bind(&target).bind(user_id).fetch_one(&mut *tx).await.map_err(|e| internal_error(e))?;
    if taken { return Err(StatusCode::CONFLICT); }
    let token = new_session_token()?;
    sqlx::query("INSERT INTO account_email_tokens (user_id, token_hash, current_email, target_email, expires_at)
        VALUES ($1, $2, $3, $4, now() + interval '15 minutes')
        ON CONFLICT (user_id) DO UPDATE SET token_hash = EXCLUDED.token_hash,
        current_email = EXCLUDED.current_email, target_email = EXCLUDED.target_email, expires_at = EXCLUDED.expires_at")
        .bind(user_id).bind(hash_token(&token)).bind(&old_email).bind(&target)
        .execute(&mut *tx).await.map_err(|e| internal_error(e))?;
    let link = format!("{}/account/confirm-email#token={}", base.trim_end_matches('/'), token);
    tx.commit().await.map_err(|e| internal_error(e))?;
    let mut mails = vec![(target.clone(), mail_email_confirm(&user_locale, &link))];
    if old_email != target {
        mails.push((old_email, mail_email_change_notice(&user_locale)));
    }
    send_code_mail(&pool, mails, "DELETE FROM account_email_tokens WHERE token_hash = $1", hash_token(&token)).await?;
    let _ = audit(&pool, "email_confirmation_requested", Some(user_id), None, None).await;
    Ok(StatusCode::ACCEPTED)
}

#[derive(serde::Deserialize)]
pub(crate) struct EmailConfirmation { pub(crate) token: String }

pub(crate) async fn confirm_email(
    State(pool): State<sqlx::PgPool>,
    Json(input): Json<EmailConfirmation>
) -> Result<impl IntoResponse, StatusCode> {
    if input.token.len() != 64 || !input.token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let hash = hash_token(&input.token);
    let user_id: i64 = sqlx::query_scalar("SELECT user_id FROM account_email_tokens WHERE token_hash = $1")
        .bind(&hash).fetch_optional(&pool).await.map_err(|e| internal_error(e))?
        .ok_or(StatusCode::BAD_REQUEST)?;
    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let email: String = sqlx::query_scalar("SELECT email FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id).fetch_optional(&mut *tx).await.map_err(|e| internal_error(e))?
        .ok_or(StatusCode::BAD_REQUEST)?;
    let row = sqlx::query("SELECT current_email, target_email FROM account_email_tokens
        WHERE user_id = $1 AND token_hash = $2 AND expires_at > now() FOR UPDATE")
        .bind(user_id).bind(hash).fetch_optional(&mut *tx).await.map_err(|e| internal_error(e))?
        .ok_or(StatusCode::BAD_REQUEST)?;
    let current: String = row.try_get("current_email").map_err(|e| internal_error(e))?;
    let target: String = row.try_get("target_email").map_err(|e| internal_error(e))?;
    if current != email { return Err(StatusCode::BAD_REQUEST); }
    sqlx::query("DELETE FROM login_failures WHERE email = $1").bind(&email)
        .execute(&mut *tx).await.map_err(|e| internal_error(e))?;
    sqlx::query("UPDATE users SET email = $1, email_verified_at = now() WHERE id = $2")
        .bind(&target).bind(user_id).execute(&mut *tx).await.map_err(|error| match error {
            sqlx::Error::Database(db) if db.is_unique_violation() => StatusCode::CONFLICT,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        })?;
    revoke_account_credentials(&mut tx, user_id).await?;
    tx.commit().await.map_err(|e| internal_error(e))?;
    let _ = audit(&pool, "email_confirmed", Some(user_id), None, None).await;
    Ok(([(header::SET_COOKIE, cleared_session_cookie())], StatusCode::NO_CONTENT))
}

#[derive(serde::Deserialize)]
pub(crate) struct DeleteAccountRequest {
    pub(crate) password: String,
}

/// Self-service account deletion (152-FZ personal data withdrawal).
/// Requires current password verification, removes user PII and cascading links/sessions,
/// and clears the browser session cookie.
pub(crate) async fn delete_my_account(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<DeleteAccountRequest>,
) -> Result<impl IntoResponse, StatusCode> {
    if input.password.is_empty() || input.password.chars().count() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let row = sqlx::query("SELECT email, password_hash FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?
        .ok_or(StatusCode::UNAUTHORIZED)?;

    let email: String = row.try_get("email").map_err(|e| internal_error(e))?;
    let stored_hash: String = row.try_get("password_hash").map_err(|e| internal_error(e))?;
    let pw = input.password.clone();
    let verified = tokio::task::spawn_blocking(move || {
        PasswordHash::new(&stored_hash)
            .ok()
            .and_then(|parsed| Argon2::default().verify_password(pw.as_bytes(), &parsed).ok())
            .is_some()
    })
    .await
    .map_err(|e| internal_error(e))?;

    if !verified {
        return Err(StatusCode::FORBIDDEN);
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    sqlx::query("DELETE FROM pending_registrations WHERE email = $1")
        .bind(&email)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    tx.commit().await.map_err(|e| internal_error(e))?;

    let _ = audit(&pool, "account_deleted", Some(user_id), Some("self_service"), None).await;
    Ok(([(header::SET_COOKIE, cleared_session_cookie())], StatusCode::NO_CONTENT))
}
