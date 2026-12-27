use super::*;

#[tokio::test]
async fn registration_codes_expire_and_lock_after_five_wrong_attempts() -> TestResult {
    let pool = connect().await?;
    let id = random_id().to_lowercase();
    let email = format!("test_{id}@example.com");
    let result: Result<_, Box<dyn std::error::Error>> = async {
        let challenge = pending_signup(&pool, &email, &id).await?;
        let mut statuses = Vec::new();
        for _ in 0..5 { statuses.push(confirm_signup(&pool, &challenge, "654321").await?); }
        let locked = confirm_signup(&pool, &challenge, "123456").await?;
        sqlx::query("UPDATE pending_registrations SET failed_attempts = 0, expires_at = now() - interval '1 second' WHERE email = $1")
            .bind(&email).execute(&pool).await?;
        let expired = confirm_signup(&pool, &challenge, "123456").await?;
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE email = $1").bind(&email).fetch_one(&pool).await?;
        Ok((statuses, locked, expired, count))
    }.await;
    clean_signup(&pool, &email).await?;
    let (statuses, locked, expired, count) = result?;
    assert!(statuses.iter().all(|s| *s == StatusCode::BAD_REQUEST));
    assert_eq!((locked, expired, count), (StatusCode::BAD_REQUEST, StatusCode::BAD_REQUEST, 0));
    Ok(())
}

#[tokio::test]
async fn password_reset_code_logs_in_and_updates_password() -> TestResult {
    let pool = connect().await?;
    let id = random_id().to_lowercase();
    let email = format!("reset_{id}@example.com");
    let login = format!("reset_{id}");

    let reg_status = register_request(&pool, "Reset User", &login, &email, "initial-secret").await?;
    assert_eq!(reg_status, StatusCode::CREATED);

    // Unknown identifier still answers 202 without revealing account existence
    let unknown_res = post_json_response(
        &pool,
        "/api/password-reset/start",
        serde_json::json!({ "identifier": format!("missing_{id}@example.com") }),
    ).await?;
    assert_eq!(unknown_res.status(), StatusCode::ACCEPTED);

    // Start recovery by login (not only email)
    let start_res = post_json_response(
        &pool,
        "/api/password-reset/start",
        serde_json::json!({ "identifier": login }),
    ).await?;
    assert_eq!(start_res.status(), StatusCode::ACCEPTED);
    let challenge = body_json(start_res).await?["challenge"].as_str().unwrap().to_owned();

    // Install known test code hash without modifying production code paths
    sqlx::query("UPDATE password_reset_codes SET code_hash = $1 WHERE challenge_hash = $2")
        .bind(hash_token(&format!("{challenge}:654321")))
        .bind(hash_token(&challenge))
        .execute(&pool)
        .await?;

    let wrong_code = post_json(
        &pool,
        "/api/password-reset/confirm",
        serde_json::json!({ "challenge": challenge, "code": "000000", "new_password": "new-secret-pw" }),
    ).await?;
    assert_eq!(wrong_code, StatusCode::BAD_REQUEST);

    let confirm_res = post_json_response(
        &pool,
        "/api/password-reset/confirm",
        serde_json::json!({ "challenge": challenge, "code": "654321", "new_password": "new-secret-pw" }),
    ).await?;
    assert_eq!(confirm_res.status(), StatusCode::OK);
    let cookie = session_cookie_from(&confirm_res).expect("password reset confirm sets session cookie");

    let me_res = send(&pool, "GET", "/api/me", Some(&cookie), None).await?;
    assert_eq!(me_res.status(), StatusCode::OK);
    assert_eq!(body_json(me_res).await?["email"], email);

    let old_login = login_request(&pool, &email, "initial-secret").await?;
    assert_eq!(old_login, StatusCode::UNAUTHORIZED);
    let new_login = login_request(&pool, &login, "new-secret-pw").await?;
    assert_eq!(new_login, StatusCode::OK);

    clean_signup(&pool, &email).await?;
    sqlx::query("DELETE FROM auth_rate_limits WHERE scope = 'reset_email' AND subject = $1")
        .bind(hash_token(&email)).execute(&pool).await?;
    Ok(())
}

// --- Account linking ----------------------------------------------------

#[test]
fn link_code_shape_is_typable() {
    for _ in 0..200 {
        let code = new_link_code().expect("a code");
        assert_eq!(code.len(), LINK_CODE_LENGTH);
        assert!(
            code.bytes().all(|byte| LINK_CODE_ALPHABET.contains(&byte)),
            "unexpected character in {code}"
        );
    }
}

#[tokio::test]
async fn link_endpoints_require_a_session() -> TestResult {
    let pool = connect().await?;
    let start = send(&pool, "POST", "/api/link/start", None, None).await?.status();
    let list = get_with_cookie(&pool, "/api/link", None).await?.status();
    let unlink = send(
        &pool,
        "DELETE",
        &format!("/api/link/{}", test_uuid("x")),
        None,
        None
    ).await?.status();
    assert_eq!(start, StatusCode::UNAUTHORIZED);
    assert_eq!(list, StatusCode::UNAUTHORIZED);
    assert_eq!(unlink, StatusCode::UNAUTHORIZED);
    Ok(())
}

#[tokio::test]
async fn link_claim_requires_the_service_token() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let code = start_code(&pool, &cookie).await?;
    let uuid = test_uuid(&email);
    let body = serde_json::json!({ "code": code, "uuid": uuid, "username": "Notch" });
    let missing = post_internal(
        &pool,
        "/internal/link/claim",
        None,
        body.clone(),
        &random_ip()
    ).await?.status();
    let wrong = post_internal(
        &pool,
        "/internal/link/claim",
        Some("not-the-token"),
        body,
        &random_ip()
    ).await?.status();
    let correct = claim(&pool, &code, &uuid, "Notch").await?;
    delete_user(&pool, &email).await?;
    assert_eq!(missing, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong, StatusCode::UNAUTHORIZED);
    assert_eq!(correct, StatusCode::OK);
    Ok(())
}

#[tokio::test]
async fn link_claim_links_the_account() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let code = start_code(&pool, &cookie).await?;
    let uuid = test_uuid(&email);
    let claimed = claim(&pool, &code, &uuid, "Notch").await?;
    let list_response = get_with_cookie(&pool, "/api/link", Some(&cookie)).await?;
    let list_status = list_response.status();
    let body = body_json(list_response).await?;
    delete_user(&pool, &email).await?;
    assert_eq!(claimed, StatusCode::OK);
    assert_eq!(list_status, StatusCode::OK);
    let accounts = body["accounts"].as_array().cloned().unwrap_or_default();
    assert_eq!(accounts.len(), 1);
    assert_eq!(accounts[0]["uuid"], uuid);
    assert_eq!(accounts[0]["username"], "Notch");
    assert!(accounts[0]["linked_at"].as_str().is_some());
    Ok(())
}

#[tokio::test]
async fn link_claim_is_single_use() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let code = start_code(&pool, &cookie).await?;
    let first = claim(&pool, &code, &test_uuid(&email), "Notch").await?;
    let second = claim(&pool, &code, &test_uuid("other"), "Other").await?;
    delete_user(&pool, &email).await?;
    assert_eq!(first, StatusCode::OK);
    assert_eq!(second, StatusCode::NOT_FOUND);
    Ok(())
}

#[tokio::test]
async fn link_claim_rejects_unknown_expired_and_malformed() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let unknown_code = test_uuid("nope")[..8].to_uppercase();
    let unknown = claim(&pool, &unknown_code, &test_uuid(&email), "Notch").await?;
    let code = start_code(&pool, &cookie).await?;
    sqlx
        ::query(
            "UPDATE link_codes SET expires_at = now() - interval '1 second' WHERE user_id = (SELECT id FROM users WHERE email = $1)"
        )
        .bind(&email)
        .execute(&pool).await?;
    let expired = claim(&pool, &code, &test_uuid(&email), "Notch").await?;
    let code = start_code(&pool, &cookie).await?;
    let bad_uuid = claim(&pool, &code, "not-a-uuid", "Notch").await?;
    let bad_username = claim(&pool, &code, &test_uuid(&email), "ab").await?;
    delete_user(&pool, &email).await?;
    assert_eq!(unknown, StatusCode::NOT_FOUND);
    assert_eq!(expired, StatusCode::NOT_FOUND);
    assert_eq!(bad_uuid, StatusCode::BAD_REQUEST);
    assert_eq!(bad_username, StatusCode::BAD_REQUEST);
    Ok(())
}

#[tokio::test]
async fn link_start_invalidates_the_previous_code() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let first = start_code(&pool, &cookie).await?;
    let second = start_code(&pool, &cookie).await?;
    let old = claim(&pool, &first, &test_uuid(&email), "Notch").await?;
    let new = claim(&pool, &second, &test_uuid(&email), "Notch").await?;
    delete_user(&pool, &email).await?;
    assert_ne!(first, second);
    assert_eq!(old, StatusCode::NOT_FOUND);
    assert_eq!(new, StatusCode::OK);
    Ok(())
}

#[tokio::test]
async fn link_claim_conflicts_on_an_already_linked_uuid() -> TestResult {
    let pool = connect().await?;
    let (email_a, cookie_a) = fresh_user(&pool).await?;
    let (email_b, cookie_b) = fresh_user(&pool).await?;
    let uuid = test_uuid(&email_a);
    let code_a = start_code(&pool, &cookie_a).await?;
    let first = claim(&pool, &code_a, &uuid, "Notch").await?;
    let code_b = start_code(&pool, &cookie_b).await?;
    let conflict = claim(&pool, &code_b, &uuid, "Notch").await?;
    // The failed claim rolled back, so the code is still usable.
    let retry = claim(&pool, &code_b, &test_uuid("other"), "Other").await?;
    delete_user(&pool, &email_a).await?;
    delete_user(&pool, &email_b).await?;
    assert_eq!(first, StatusCode::OK);
    assert_eq!(conflict, StatusCode::CONFLICT);
    assert_eq!(retry, StatusCode::OK);
    Ok(())
}

#[tokio::test]
async fn link_limit_allows_four_and_rejects_fifth_without_consuming_code() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let players: Vec<String> = (0..4).map(|_| test_uuid(&random_id())).collect();
    let outcome = async {
        let mut statuses = Vec::new();
        for uuid in &players[..3] {
            statuses.push(claim(&pool, &start_code(&pool, &cookie).await?, uuid, "LimitTest").await?);
        }
        let issuance = send(&pool, "POST", "/api/link/start", Some(&cookie), None).await?.status();
        // Model an outstanding valid code issued before the third claim.
        let code = new_link_code().map_err(|s| format!("{s}"))?;
        sqlx::query("INSERT INTO link_codes(user_id,code_hash,expires_at) SELECT id,$2,now()+interval '5 minutes' FROM users WHERE email=$1")
            .bind(&email).bind(hash_token(&code)).execute(&pool).await?;
        let rejected = claim(&pool, &code, &players[3], "LimitTest").await?;
        let unused: bool = sqlx::query_scalar("SELECT used_at IS NULL FROM link_codes WHERE code_hash=$1")
            .bind(hash_token(&code)).fetch_one(&pool).await?;
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM minecraft_accounts WHERE user_id=(SELECT id FROM users WHERE email=$1)")
            .bind(&email).fetch_one(&pool).await?;
        let unlink = send(&pool,"DELETE",&format!("/api/link/{}",players[0]),Some(&cookie),None).await?.status();
        let retry = claim(&pool,&code,&players[3],"LimitTest").await?;
        Ok::<_,Box<dyn std::error::Error>>((statuses,issuance,rejected,unused,count,unlink,retry))
    }.await;
    delete_user(&pool,&email).await?;
    for uuid in &players { sqlx::query("DELETE FROM player_skins WHERE uuid=$1").bind(uuid).execute(&pool).await?; }
    let (statuses,issuance,rejected,unused,count,unlink,retry) = outcome?;
    assert!(statuses.iter().all(|s| *s==StatusCode::OK));
    assert_eq!(issuance,StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(rejected,StatusCode::UNPROCESSABLE_ENTITY);
    assert!(unused);
    assert_eq!(count,3);
    assert_eq!(unlink,StatusCode::NO_CONTENT);
    assert_eq!(retry,StatusCode::OK);
    Ok(())
}

#[tokio::test]
async fn concurrent_claims_cannot_exceed_four_linked_accounts() -> TestResult {
    let pool = connect().await?;
    let (email,cookie) = fresh_user(&pool).await?;
    let players: Vec<String> = (0..4).map(|_| test_uuid(&random_id())).collect();
    let outcome = async {
        for uuid in &players[..2] { claim(&pool,&start_code(&pool,&cookie).await?,uuid,"LimitTest").await?; }
        let codes = [new_link_code().map_err(|s| format!("{s}"))?,new_link_code().map_err(|s| format!("{s}"))?];
        for code in &codes {
            sqlx::query("INSERT INTO link_codes(user_id,code_hash,expires_at) SELECT id,$2,now()+interval '5 minutes' FROM users WHERE email=$1")
                .bind(&email).bind(hash_token(code)).execute(&pool).await?;
        }
        let (one,two) = tokio::join!(claim(&pool,&codes[0],&players[2],"LimitTest"),claim(&pool,&codes[1],&players[3],"LimitTest"));
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM minecraft_accounts WHERE user_id=(SELECT id FROM users WHERE email=$1)")
            .bind(&email).fetch_one(&pool).await?;
        let remaining: i64 = sqlx::query_scalar("SELECT count(*) FROM link_codes WHERE user_id=(SELECT id FROM users WHERE email=$1) AND used_at IS NULL")
            .bind(&email).fetch_one(&pool).await?;
        Ok::<_,Box<dyn std::error::Error>>((one?,two?,count,remaining))
    }.await;
    delete_user(&pool,&email).await?;
    for uuid in &players { sqlx::query("DELETE FROM player_skins WHERE uuid=$1").bind(uuid).execute(&pool).await?; }
    let (one,two,count,remaining) = outcome?;
    assert!(matches!((one,two),(StatusCode::OK,StatusCode::UNPROCESSABLE_ENTITY)|(StatusCode::UNPROCESSABLE_ENTITY,StatusCode::OK)));
    assert_eq!(count,3);
    assert_eq!(remaining,1);
    Ok(())
}

#[tokio::test]
async fn link_status_requires_the_service_token() -> TestResult {
    let pool = connect().await?;
    let uuid = test_uuid("status-token");
    let body = serde_json::json!({ "uuid": uuid });
    let missing = post_internal(
        &pool,
        "/internal/link/status",
        None,
        body.clone(),
        &random_ip()
    ).await?.status();
    let wrong = post_internal(
        &pool,
        "/internal/link/status",
        Some("not-the-token"),
        body,
        &random_ip()
    ).await?.status();
    let correct = link_status_of(&pool, &uuid).await?;
    assert_eq!(missing, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong, StatusCode::UNAUTHORIZED);
    assert_eq!(correct, StatusCode::NOT_FOUND);
    Ok(())
}

#[tokio::test]
async fn link_status_follows_the_link() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let uuid = test_uuid(&email);
    let before = link_status_of(&pool, &uuid).await?;
    let code = start_code(&pool, &cookie).await?;
    claim(&pool, &code, &uuid, "Notch").await?;
    let after = link_status_of(&pool, &uuid).await?;
    // A UUID nobody linked stays unlinked, so the answer really is about the UUID
    // and not merely about the request having succeeded.
    let stranger = link_status_of(&pool, &test_uuid("stranger")).await?;
    delete_user(&pool, &email).await?;
    assert_eq!(before, StatusCode::NOT_FOUND);
    assert_eq!(after, StatusCode::OK);
    assert_eq!(stranger, StatusCode::NOT_FOUND);
    Ok(())
}

#[tokio::test]
async fn link_status_rejects_a_malformed_uuid() -> TestResult {
    let pool = connect().await?;
    let response = post_internal(
        &pool,
        "/internal/link/status",
        Some(&test_service_token()),
        serde_json::json!({ "uuid": "not-a-uuid" }),
        &random_ip()
    ).await?;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    Ok(())
}

#[tokio::test]
async fn unlink_removes_the_account() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let code = start_code(&pool, &cookie).await?;
    let uuid = test_uuid(&email);
    claim(&pool, &code, &uuid, "Notch").await?;
    let deleted = send(
        &pool,
        "DELETE",
        &format!("/api/link/{uuid}"),
        Some(&cookie),
        None
    ).await?.status();
    let list_response = get_with_cookie(&pool, "/api/link", Some(&cookie)).await?;
    let body = body_json(list_response).await?;
    delete_user(&pool, &email).await?;
    assert_eq!(deleted, StatusCode::NO_CONTENT);
    assert_eq!(body["accounts"].as_array().map(Vec::len), Some(0));
    Ok(())
}

#[tokio::test]
async fn unlink_cannot_touch_another_users_account() -> TestResult {
    let pool = connect().await?;
    let (email_a, cookie_a) = fresh_user(&pool).await?;
    let (email_b, cookie_b) = fresh_user(&pool).await?;
    let uuid = test_uuid(&email_a);
    let code = start_code(&pool, &cookie_a).await?;
    claim(&pool, &code, &uuid, "Notch").await?;
    let deleted = send(
        &pool,
        "DELETE",
        &format!("/api/link/{uuid}"),
        Some(&cookie_b),
        None
    ).await?.status();
    let list_response = get_with_cookie(&pool, "/api/link", Some(&cookie_a)).await?;
    let body = body_json(list_response).await?;
    delete_user(&pool, &email_a).await?;
    delete_user(&pool, &email_b).await?;
    assert_eq!(deleted, StatusCode::NOT_FOUND);
    assert_eq!(body["accounts"].as_array().map(Vec::len), Some(1));
    Ok(())
}

#[tokio::test]
async fn link_claim_is_rate_limited_per_ip() -> TestResult {
    let pool = connect().await?;
    let ip = random_ip();
    prune_rate_limits(&pool).await?;
    clear_rate_limits(&pool, &ip).await?;
    wait_for_fresh_rate_window(link_claim_ip_window_seconds()).await;
    let mut response = None;
    for _ in 0..(link_claim_ip_limit() + 1) {
        response = Some(
            post_internal(
                &pool,
                "/internal/link/claim",
                Some(&test_service_token()),
                serde_json::json!({
                    "code": "ZZZZZZZZ",
                    "uuid": test_uuid("rate"),
                    "username": "Notch",
                }),
                &ip
            ).await?
        );
    }
    let response = response.expect("at least one request");
    clear_rate_limits(&pool, &ip).await?;
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    Ok(())
}

#[tokio::test]
async fn sending_a_code_never_needs_a_second_connection_and_cleans_up_on_failure() -> TestResult {
    // With a single connection, any code that holds one while it asks for
    // another (or while it talks to the mail server) would hang here.
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(5))
        .connect(&std::env::var("DATABASE_URL")?)
        .await?;
    connect().await?; // migrations
    let email = format!("test_{}@example.com", random_id().to_lowercase());
    let login = random_id().to_lowercase();
    let body = serde_json::json!({"email":email,"login":login,"displayed_nickname":"Mail","password":"password1","consent_accepted":true});
    let status = send(&pool, "POST", "/api/register", None, Some(body)).await?.status();
    let stored: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pending_registrations WHERE email=$1)").bind(&email).fetch_one(&pool).await?;

    // An address the mailer refuses stands in for any failed delivery.
    sqlx::query("UPDATE pending_registrations SET challenge_hash=$2 WHERE email=$1").bind(&email).bind(&login).execute(&pool).await?;
    let failed = send_code_mail(&pool, vec![("not an address".into(), mail_registration("ru", "123456"))],
        "DELETE FROM pending_registrations WHERE challenge_hash = $1", login.clone()).await;
    let left: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pending_registrations WHERE email=$1)").bind(&email).fetch_one(&pool).await?;
    sqlx::query("DELETE FROM pending_registrations WHERE email=$1").bind(&email).execute(&pool).await?;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert!(stored);
    assert!(failed.is_err());
    assert!(!left, "a code that was never sent must not block a new attempt");
    Ok(())
}
