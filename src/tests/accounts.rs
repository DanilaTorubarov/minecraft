use super::*;

#[tokio::test]
async fn registration_only_creates_a_verified_account_after_one_confirmation() -> TestResult {
    let pool = connect().await?;
    let id = random_id().to_lowercase();
    let email = format!("test_{id}@example.com");
    let result: Result<_, Box<dyn std::error::Error>> = async {
        let challenge = pending_signup(&pool, &email, &id).await?;
        let before = login_request(&pool, &email, "signup-password").await?;
        let ttl: bool = sqlx::query_scalar("SELECT expires_at - created_at = interval '15 minutes' FROM pending_registrations WHERE email = $1")
            .bind(&email).fetch_one(&pool).await?;
        let (a, b) = tokio::join!(confirm_signup(&pool, &challenge, "123456"), confirm_signup(&pool, &challenge, "123456"));
        let verified: bool = sqlx::query_scalar("SELECT email_verified_at IS NOT NULL FROM users WHERE email = $1")
            .bind(&email).fetch_one(&pool).await?;
        let after = login_request(&pool, &email, "signup-password").await?;
        let replay = confirm_signup(&pool, &challenge, "123456").await?;
        Ok((before, ttl, a?, b?, verified, after, replay))
    }.await;
    clean_signup(&pool, &email).await?;
    let (before, ttl, a, b, verified, after, replay) = result?;
    assert_eq!(before, StatusCode::UNAUTHORIZED);
    assert!(ttl && verified);
    assert!((a == StatusCode::CREATED && b == StatusCode::BAD_REQUEST) || (b == StatusCode::CREATED && a == StatusCode::BAD_REQUEST));
    assert_eq!(after, StatusCode::OK);
    assert_eq!(replay, StatusCode::BAD_REQUEST);
    Ok(())
}

#[tokio::test]
async fn registration_resends_are_limited_and_invalidate_the_old_challenge() -> TestResult {
    let pool = connect().await?;
    let id = random_id().to_lowercase();
    let email = format!("test_{id}@example.com");
    let result: Result<_, Box<dyn std::error::Error>> = async {
        let old = pending_signup(&pool, &email, &id).await?;
        let early = post_json(&pool, "/api/register", serde_json::json!({"displayed_nickname":"Test", "login":id, "email":email, "password":"signup-password", "consent_accepted": true})).await?;
        sqlx::query("UPDATE pending_registrations SET created_at = now() - interval '61 seconds' WHERE email = $1").bind(&email).execute(&pool).await?;
        let new = pending_signup(&pool, &email, &id).await?;
        let invalid = confirm_signup(&pool, &old, "123456").await?;
        let accepted = confirm_signup(&pool, &new, "123456").await?;
        Ok((early, old, new, invalid, accepted))
    }.await;
    clean_signup(&pool, &email).await?;
    let (early, old, new, invalid, accepted) = result?;
    assert_eq!(early, StatusCode::TOO_MANY_REQUESTS);
    assert_ne!(old, new);
    assert_eq!((invalid, accepted), (StatusCode::BAD_REQUEST, StatusCode::CREATED));
    Ok(())
}

#[tokio::test]
async fn registration_requires_explicit_personal_data_consent() -> TestResult {
    let pool = connect().await?;
    let id = random_id().to_lowercase();
    let email = format!("consent_{id}@example.com");
    let without_flag = post_json(&pool, "/api/register", serde_json::json!({
        "displayed_nickname": "ConsentUser",
        "login": &id,
        "email": &email,
        "password": "signup-password"
    })).await?;
    let false_flag = post_json(&pool, "/api/register", serde_json::json!({
        "displayed_nickname": "ConsentUser",
        "login": &id,
        "email": &email,
        "password": "signup-password",
        "consent_accepted": false
    })).await?;
    clean_signup(&pool, &email).await?;
    assert_eq!(without_flag, StatusCode::BAD_REQUEST);
    assert_eq!(false_flag, StatusCode::BAD_REQUEST);
    Ok(())
}

#[tokio::test]
async fn self_service_account_deletion_removes_user_and_invalidates_session() -> TestResult {
    let pool = connect().await?;
    let id = random_id().to_lowercase();
    let email = format!("delete_{id}@example.com");
    let password = "delete-me-1234";
    assert_eq!(register_request(&pool, "DeleteMe", &id, &email, password).await?, StatusCode::CREATED);
    let cookie = login_cookie(&pool, &email, password).await?;

    let bad = send(&pool, "DELETE", "/api/me", Some(&cookie), Some(serde_json::json!({
        "password": "wrong-password"
    }))).await?;
    assert_eq!(bad.status(), StatusCode::FORBIDDEN);

    let ok = send(&pool, "DELETE", "/api/me", Some(&cookie), Some(serde_json::json!({
        "password": password
    }))).await?;
    assert_eq!(ok.status(), StatusCode::NO_CONTENT);

    let me_after = get_with_cookie(&pool, "/api/me", Some(&cookie)).await?;
    assert_eq!(me_after.status(), StatusCode::UNAUTHORIZED);
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE email = $1)")
        .bind(&email).fetch_one(&pool).await?;
    assert!(!exists);
    Ok(())
}

#[test]
fn skin_proxy_texture_hash_validator_blocks_injection() {
    assert!(is_valid_texture_hash("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"));
    assert!(!is_valid_texture_hash("../etc/passwd"));
    assert!(!is_valid_texture_hash("short"));
    assert!(!is_valid_texture_hash("0123456789abcdef0123456789abcdef?foo=bar"));
}

#[tokio::test]
async fn pending_signups_cannot_overwrite_a_confirmed_login() -> TestResult {
    let pool = connect().await?;
    let id = random_id().to_lowercase();
    let email = format!("test_{id}@example.com");
    let other = format!("test_other_{id}@example.com");
    let result: Result<_, Box<dyn std::error::Error>> = async {
        let a = pending_signup(&pool, &email, &id).await?;
        let b = pending_signup(&pool, &other, &id).await?;
        let first = confirm_signup(&pool, &a, "123456").await?;
        let second = confirm_signup(&pool, &b, "123456").await?;
        Ok((first, second))
    }.await;
    clean_signup(&pool, &email).await?;
    clean_signup(&pool, &other).await?;
    assert_eq!(result?, (StatusCode::CREATED, StatusCode::CONFLICT));
    Ok(())
}

#[tokio::test]
async fn database_connection_works() -> TestResult {
    let pool = connect().await?;
    sqlx::query("SELECT 1").execute(&pool).await?;
    Ok(())
}

#[tokio::test]
async fn database_user_login_or_register_works() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let login = format!("test_{random}").to_lowercase();
    let registered = register_request(&pool, "Test",
        &login,
        &email,
        "a-long-test-password"
    ).await?;
    let logged_in = login_request(&pool, &email, "a-long-test-password").await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(registered, StatusCode::CREATED);
    assert_eq!(logged_in, StatusCode::OK);
    Ok(())
}

#[tokio::test]
async fn register_empty_fields() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let login = random.to_lowercase();
    let empty_nickname = register_request(&pool, "",
        &login,
        &email,
        "a-long-test-password"
    ).await?;
    let empty_login = register_request(&pool, "Test",
        "",
        &email,
        "a-long-test-password"
    ).await?;
    let empty_email = register_request(&pool, "Test",
        &login,
        "",
        "a-long-test-password"
    ).await?;
    let empty_password = register_request(&pool, "Test", &login, &email, "").await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(empty_nickname, StatusCode::BAD_REQUEST);
    assert_eq!(empty_login, StatusCode::BAD_REQUEST);
    assert_eq!(empty_email, StatusCode::BAD_REQUEST);
    assert_eq!(empty_password, StatusCode::BAD_REQUEST);
    Ok(())
}

#[tokio::test]
async fn register_login_characters_fields() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let login = format!("!te_{random}@").to_lowercase();
    let space = register_request(&pool, "Test",
        "Test Test",
        &email,
        "a-long-test-password"
    ).await?;
    let dot = register_request(&pool, "Test",
        "Test.Test",
        &email,
        "a-long-test-password"
    ).await?;
    let comma = register_request(&pool, "Test",
        "Test,Test",
        &email,
        "a-long-test-password"
    ).await?;
    let valid = register_request(&pool, "Test",
        &login,
        &email,
        "a-long-test-password"
    ).await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(space, StatusCode::BAD_REQUEST);
    assert_eq!(dot, StatusCode::BAD_REQUEST);
    assert_eq!(comma, StatusCode::BAD_REQUEST);
    assert_eq!(valid, StatusCode::CREATED);
    Ok(())
}

#[tokio::test]
async fn register_invalid_email() -> TestResult {
    let pool = connect().await?;
    let email = random_id();
    let result = register_request(&pool, "Test",
        &email,
        &email,
        "a-long-test-password"
    ).await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(result, StatusCode::BAD_REQUEST);
    Ok(())
}

#[tokio::test]
async fn register_short_password() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let login = random.to_lowercase();
    let six = register_request(&pool, "Test",
        &login,
        &email,
        "6chars"
    ).await?;
    let five = register_request(&pool, "Test",
        &login,
        &email,
        "5char"
    ).await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(six, StatusCode::CREATED);
    assert_eq!(five, StatusCode::BAD_REQUEST);
    Ok(())
}

#[tokio::test]
async fn register_duplicate_email() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let first_login = format!("test_{random}").to_lowercase();
    let second_login = format!("duplicate_{random}").to_lowercase();
    let first = register_request(&pool, "Test",
        &first_login,
        &email,
        "a-long-test-password"
    ).await?;
    let second = register_request(&pool, "Test",
        &second_login,
        &email,
        "a-long-test-password"
    ).await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(first, StatusCode::CREATED);
    assert_eq!(second, StatusCode::CONFLICT);
    Ok(())
}

#[tokio::test]
async fn register_duplicate_login() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let login = format!("test_{random}").to_lowercase();
    let first_email = format!("test_{random}@example.com").to_lowercase();
    let second_email = format!("other_{random}@example.com").to_lowercase();
    let first = register_request(&pool, "Test",
        &login,
        &first_email,
        "a-long-test-password"
    ).await?;
    let second = register_request(&pool, "Test",
        &login,
        &second_email,
        "a-long-test-password"
    ).await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&first_email).execute(&pool).await?;
    assert_eq!(first, StatusCode::CREATED);
    assert_eq!(second, StatusCode::CONFLICT);
    Ok(())
}

#[tokio::test]
async fn register_duplicate_case_insensitive() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let mixed_email = format!("Test_{random}@Example.com");
    let upper_email = format!("TEST_{random}@EXAMPLE.COM");
    let stored_email = mixed_email.to_lowercase();
    let first_login = format!("first_{random}").to_lowercase();
    let second_login = format!("second_{random}").to_lowercase();
    let first = register_request(&pool, "Test",
        &first_login,
        &mixed_email,
        "a-long-test-password"
    ).await?;
    let second = register_request(&pool, "Test",
        &second_login,
        &upper_email,
        "a-long-test-password"
    ).await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&stored_email).execute(&pool).await?;
    assert_eq!(first, StatusCode::CREATED);
    assert_eq!(second, StatusCode::CONFLICT);
    Ok(())
}

#[tokio::test]
async fn login_unknown_email() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("missing_{random}@example.com").to_lowercase();
    let result = login_request(&pool, &email, "a-long-test-password").await?;
    assert_eq!(result, StatusCode::UNAUTHORIZED);
    Ok(())
}

#[tokio::test]
async fn login_wrong_password() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let login = format!("test_{random}").to_lowercase();
    let registered = register_request(&pool, "Test",
        &login,
        &email,
        "a-long-test-password"
    ).await?;
    let wrong = login_request(&pool, &email, "a-different-password").await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(registered, StatusCode::CREATED);
    assert_eq!(wrong, StatusCode::UNAUTHORIZED);
    Ok(())
}

#[tokio::test]
async fn login_name_is_normalized_and_creates_the_correct_session() -> TestResult {
    let pool = connect().await?;
    let id = random_id().to_lowercase();
    let email = format!("test_{id}@example.com");
    let login = format!("player_{id}@realm");
    let result: TestResult = async {
        let registered = register_request(&pool, "Test", &login, &email, "test-password").await?;
        let wrong = login_request(&pool, &login, "wrong-password").await?;
        let response = post_json_response(&pool, "/api/login", serde_json::json!({
            "identifier": format!("  {}  ", login.to_uppercase()), "password": "test-password"
        })).await?;
        let cookie = session_cookie_from(&response).unwrap_or_default();
        let me = send(&pool, "GET", "/api/me", Some(&cookie), None).await?;
        let body = body_json(me).await?;
        let failures: i64 = sqlx::query_scalar("SELECT count(*) FROM login_failures WHERE email = $1")
            .bind(&email).fetch_one(&pool).await?;
        delete_user(&pool, &email).await?;
        assert_eq!(registered, StatusCode::CREATED);
        assert_eq!(wrong, StatusCode::UNAUTHORIZED);
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(body["email"], email);
        assert_eq!(failures, 0);
        Ok(())
    }.await;
    delete_user(&pool, &email).await?;
    result
}

#[tokio::test]
async fn login_rejects_malformed_or_ambiguous_payloads_without_a_cookie() -> TestResult {
    let pool = connect().await?;
    for payload in [
        serde_json::json!({}),
        serde_json::json!({"identifier": "player"}),
        serde_json::json!({"password": "secret"}),
        serde_json::json!({"identifier": null, "password": "secret"}),
        serde_json::json!({"identifier": 123, "password": "secret"}),
        serde_json::json!({"identifier": "player", "password": null}),
        serde_json::json!({"identifier": "player", "email": "other@example.com", "password": "secret"}),
    ] {
        let response = post_json_response(&pool, "/api/login", payload.clone()).await?;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY, "{payload}");
        assert!(session_cookie_from(&response).is_none());
    }
    Ok(())
}

#[tokio::test]
async fn login_unknown_or_blank_identifiers_create_no_credentials_or_failures() -> TestResult {
    let pool = connect().await?;
    let id = random_id().to_lowercase();
    for identifier in [String::new(), " \t\n ".to_owned(), format!("missing_{id}"), format!("missing_{id}@example.com")] {
        let response = post_json_response(&pool, "/api/login", serde_json::json!({
            "identifier": identifier, "password": "test-password"
        })).await?;
        let status = response.status();
        let cookie = session_cookie_from(&response);
        let body = axum::body::to_bytes(response.into_body(), 1024).await?;
        let tracked: i64 = sqlx::query_scalar("SELECT count(*) FROM login_failures WHERE email = $1")
            .bind(identifier.trim()).fetch_one(&pool).await?;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(cookie.is_none());
        assert!(body.is_empty(), "unknown identifiers must not disclose account details");
        assert_eq!(tracked, 0);
    }
    Ok(())
}

#[tokio::test]
async fn login_accepts_both_payload_names_without_normalizing_the_password() -> TestResult {
    let pool = connect().await?;
    let id = random_id().to_lowercase();
    let email = format!("test_{id}@example.com");
    let login = format!("player_!@{id}");
    let result: Result<_, Box<dyn std::error::Error>> = async {
        register_request(&pool, "Test", &login, &email, "  MixedCase-password  ").await?;
        let mut observations = Vec::new();
        for field in ["identifier", "email"] {
            for value in [&email, &login] {
                let mut payload = serde_json::json!({"password": "  MixedCase-password  "});
                payload[field] = serde_json::json!(format!(" \t{}\n ", value.to_uppercase()));
                let response = post_json_response(&pool, "/api/login", payload).await?;
                let cookie = session_cookie_from(&response);
                let me = get_with_cookie(&pool, "/api/me", cookie.as_deref()).await?;
                observations.push((response.status(), me.status(), body_json(me).await?));
            }
        }
        let trimmed = login_request(&pool, &login, "MixedCase-password").await?;
        let lowercased = login_request(&pool, &email, "  mixedcase-password  ").await?;
        Ok((observations, trimmed, lowercased))
    }.await;
    delete_user(&pool, &email).await?;
    let (observations, trimmed, lowercased) = result?;
    for (status, me_status, body) in observations {
        assert_eq!(status, StatusCode::OK);
        assert_eq!(me_status, StatusCode::OK);
        assert_eq!(body["email"], email);
        assert_eq!(body["login_displayed"], login);
    }
    assert_eq!(trimmed, StatusCode::UNAUTHORIZED);
    assert_eq!(lowercased, StatusCode::UNAUTHORIZED);
    Ok(())
}

#[tokio::test]
async fn login_success_resets_failures_from_either_identifier() -> TestResult {
    let pool = connect().await?;
    let id = random_id().to_lowercase();
    let email = format!("test_{id}@example.com");
    let login = format!("player_{id}");
    let result: Result<_, Box<dyn std::error::Error>> = async {
        register_request(&pool, "Test", &login, &email, "test-password").await?;
        let mut observations = Vec::new();
        for (failed_identifier, successful_identifier) in [(&email, &login), (&login, &email)] {
            let failed = login_request(&pool, failed_identifier, "wrong-password").await?;
            let count: i32 = sqlx::query_scalar("SELECT failed_count FROM login_failures WHERE email = $1")
                .bind(&email).fetch_one(&pool).await?;
            let success = login_request(&pool, successful_identifier, "test-password").await?;
            let remaining: i64 = sqlx::query_scalar("SELECT count(*) FROM login_failures WHERE email = $1 OR email = $2")
                .bind(&email).bind(&login).fetch_one(&pool).await?;
            observations.push((failed, count, success, remaining));
        }
        Ok(observations)
    }.await;
    delete_user(&pool, &email).await?;
    for observation in result? {
        assert_eq!(observation, (StatusCode::UNAUTHORIZED, 1, StatusCode::OK, 0));
    }
    Ok(())
}

#[tokio::test]
async fn pending_signup_cannot_sign_in_by_login_until_confirmation() -> TestResult {
    let pool = connect().await?;
    let id = random_id().to_lowercase();
    let email = format!("test_{id}@example.com");
    let result: Result<_, Box<dyn std::error::Error>> = async {
        let challenge = pending_signup(&pool, &email, &id).await?;
        let before = login_request(&pool, &id, "signup-password").await?;
        let confirmed = confirm_signup(&pool, &challenge, "123456").await?;
        let after = login_request(&pool, &id, "signup-password").await?;
        Ok((before, confirmed, after))
    }.await;
    delete_user(&pool, &email).await?;
    clean_signup(&pool, &email).await?;
    assert_eq!(result?, (StatusCode::UNAUTHORIZED, StatusCode::CREATED, StatusCode::OK));
    Ok(())
}

#[tokio::test]
async fn login_creates_session_and_me_returns_user() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let login = format!("test_{random}").to_lowercase();
    let registered = register_request(&pool, "Test",
        &login,
        &email,
        "a-long-test-password"
    ).await?;
    let login_response = post_json_response(
        &pool,
        "/api/login",
        serde_json::json!({ "email": email.clone(), "password": "a-long-test-password" })
    ).await?;
    let cookie = session_cookie_from(&login_response);
    let me_response = get_with_cookie(&pool, "/api/me", cookie.as_deref()).await?;
    let me_status = me_response.status();
    let me = body_json(me_response).await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(registered, StatusCode::CREATED);
    assert_eq!(login_response.status(), StatusCode::OK);
    assert!(cookie.is_some(), "login should set a session cookie");
    assert_eq!(me_status, StatusCode::OK);
    assert_eq!(me["email"], email);
    Ok(())
}

#[tokio::test]
async fn me_without_session_is_unauthorized() -> TestResult {
    let pool = connect().await?;
    let status = get_with_cookie(&pool, "/api/me", None).await?.status();
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    Ok(())
}

#[tokio::test]
async fn me_with_invalid_token_is_unauthorized() -> TestResult {
    let pool = connect().await?;
    let status = get_with_cookie(&pool, "/api/me", Some("session=not-a-real-token")).await?.status();
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    Ok(())
}

#[tokio::test]
async fn logout_revokes_session() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let login = format!("test_{random}").to_lowercase();
    register_request(&pool, "Test", &login, &email, "a-long-test-password").await?;
    let login_response = post_json_response(
        &pool,
        "/api/login",
        serde_json::json!({ "email": email.clone(), "password": "a-long-test-password" })
    ).await?;
    let cookie = session_cookie_from(&login_response).expect("login should set a session cookie");
    let before = get_with_cookie(&pool, "/api/me", Some(&cookie)).await?.status();
    let logout = send(&pool, "POST", "/api/logout", Some(&cookie), None).await?;
    let after = get_with_cookie(&pool, "/api/me", Some(&cookie)).await?.status();
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(before, StatusCode::OK);
    assert_eq!(logout.status(), StatusCode::OK);
    assert_eq!(after, StatusCode::UNAUTHORIZED);
    Ok(())
}

#[tokio::test]
async fn expired_session_is_rejected() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let login = format!("test_{random}").to_lowercase();
    register_request(&pool, "Test", &login, &email, "a-long-test-password").await?;
    let login_response = post_json_response(
        &pool,
        "/api/login",
        serde_json::json!({ "email": email.clone(), "password": "a-long-test-password" })
    ).await?;
    let cookie = session_cookie_from(&login_response).expect("login should set a session cookie");
    let token = cookie.strip_prefix("session=").unwrap();
    sqlx::query(
        "UPDATE sessions SET expires_at = now() - interval '1 hour' WHERE token_hash = $1"
    )
        .bind(hash_token(token))
        .execute(&pool).await?;
    let status = get_with_cookie(&pool, "/api/me", Some(&cookie)).await?.status();
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    Ok(())
}

// --- Registration: validation edges -------------------------------------

#[tokio::test]
async fn register_whitespace_only_fields_are_rejected() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let login = random.to_lowercase();
    let blank_nickname = register_request(&pool, "   ",
        &login,
        &email,
        "a-long-test-password"
    ).await?;
    let blank_login = register_request(&pool, "Test",
        "   ",
        &email,
        "a-long-test-password"
    ).await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(blank_nickname, StatusCode::BAD_REQUEST);
    assert_eq!(blank_login, StatusCode::BAD_REQUEST);
    Ok(())
}

#[tokio::test]
async fn register_non_ascii_login_is_rejected() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let result = register_request(&pool, "Test",
        "café",
        &email,
        "a-long-test-password"
    ).await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(result, StatusCode::BAD_REQUEST);
    Ok(())
}

#[tokio::test]
async fn register_missing_field_is_a_client_error() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let status = post_json(
        &pool,
        "/api/register",
        serde_json::json!({
            "displayed_nickname": "Test",
            "login": random.to_lowercase(),
            "email": email,
        })
    ).await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert!(status.is_client_error(), "expected a 4xx, got {status}");
    Ok(())
}

// The row must store the normalized email/login, keep the original casing in
// `login_displayed`, and never keep the plaintext password.
#[tokio::test]
async fn register_stores_normalized_and_displayed_values() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let mixed_email = format!("Test_{random}@Example.com");
    let mixed_login = format!("Test_{random}");
    let stored_email = mixed_email.to_lowercase();
    let stored_login = mixed_login.to_lowercase();
    let registered = register_request(&pool, "Test",
        &mixed_login,
        &mixed_email,
        "a-long-test-password"
    ).await?;
    let row = sqlx
        ::query("SELECT email, login, login_displayed, password_hash FROM users WHERE email = $1")
        .bind(&stored_email)
        .fetch_one(&pool).await?;
    let email_in_db: String = row.try_get("email")?;
    let login_in_db: String = row.try_get("login")?;
    let displayed: String = row.try_get("login_displayed")?;
    let hash: String = row.try_get("password_hash")?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&stored_email).execute(&pool).await?;
    assert_eq!(registered, StatusCode::CREATED);
    assert_eq!(email_in_db, stored_email);
    assert_eq!(login_in_db, stored_login);
    assert_eq!(displayed, mixed_login);
    assert!(hash.starts_with("$argon2"), "password must be hashed with Argon2: {hash}");
    assert_ne!(hash, "a-long-test-password");
    Ok(())
}

// --- Login: cookie hardening and token-at-rest --------------------------

#[tokio::test]
async fn login_sets_hardened_session_cookie() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let login = format!("test_{random}").to_lowercase();
    register_request(&pool, "Test", &login, &email, "a-long-test-password").await?;
    let response = post_json_response(
        &pool,
        "/api/login",
        serde_json::json!({ "email": email.clone(), "password": "a-long-test-password" })
    ).await?;
    let status = response.status();
    let set_cookie = set_cookie_of(&response);
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(status, StatusCode::OK);
    assert!(set_cookie.starts_with("session="), "cookie: {set_cookie}");
    assert!(set_cookie.contains("HttpOnly"), "cookie: {set_cookie}");
    assert!(set_cookie.contains("Path=/"), "cookie: {set_cookie}");
    assert!(set_cookie.contains("SameSite=Lax"), "cookie: {set_cookie}");
    assert!(set_cookie.contains("Max-Age=86400"), "cookie: {set_cookie}");
    Ok(())
}

// Only the SHA-256 of the token may reach the database, never the token itself.
#[tokio::test]
async fn session_stores_only_the_token_hash() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let login = format!("test_{random}").to_lowercase();
    register_request(&pool, "Test", &login, &email, "a-long-test-password").await?;
    let cookie = login_cookie(&pool, &email, "a-long-test-password").await?;
    let token = cookie.strip_prefix("session=").unwrap().to_owned();
    let hashed: i64 = sqlx
        ::query_scalar("SELECT count(*) FROM sessions WHERE token_hash = $1")
        .bind(hash_token(&token))
        .fetch_one(&pool).await?;
    let raw: i64 = sqlx
        ::query_scalar("SELECT count(*) FROM sessions WHERE token_hash = $1")
        .bind(&token)
        .fetch_one(&pool).await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(hashed, 1, "the SHA-256 of the token should be stored");
    assert_eq!(raw, 0, "the raw token must never be stored");
    Ok(())
}

// --- Logout -------------------------------------------------------------

#[tokio::test]
async fn logout_without_session_is_ok_and_clears_cookie() -> TestResult {
    let pool = connect().await?;
    let response = send(&pool, "POST", "/api/logout", None, None).await?;
    let status = response.status();
    let set_cookie = set_cookie_of(&response);
    assert_eq!(status, StatusCode::OK);
    assert!(set_cookie.contains("Max-Age=0"), "cookie should be cleared: {set_cookie}");
    Ok(())
}

#[tokio::test]
async fn logout_with_unknown_token_is_ok() -> TestResult {
    let pool = connect().await?;
    let status = send(
        &pool,
        "POST",
        "/api/logout",
        Some("session=not-a-real-token"),
        None
    ).await?.status();
    assert_eq!(status, StatusCode::OK);
    Ok(())
}

// Logging out of one device must not log the user out of another.
#[tokio::test]
async fn logout_revokes_only_its_own_session() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let login = format!("test_{random}").to_lowercase();
    register_request(&pool, "Test", &login, &email, "a-long-test-password").await?;
    let first = login_cookie(&pool, &email, "a-long-test-password").await?;
    let second = login_cookie(&pool, &email, "a-long-test-password").await?;
    assert_ne!(first, second, "each login should mint a distinct session");
    let logged_out = send(&pool, "POST", "/api/logout", Some(&first), None).await?.status();
    let first_after = get_with_cookie(&pool, "/api/me", Some(&first)).await?.status();
    let second_after = get_with_cookie(&pool, "/api/me", Some(&second)).await?.status();
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(logged_out, StatusCode::OK);
    assert_eq!(first_after, StatusCode::UNAUTHORIZED);
    assert_eq!(second_after, StatusCode::OK);
    Ok(())
}

// --- Me / session resolution --------------------------------------------

#[tokio::test]
async fn me_reads_session_from_among_other_cookies() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let login = format!("test_{random}").to_lowercase();
    register_request(&pool, "Test", &login, &email, "a-long-test-password").await?;
    let cookie = login_cookie(&pool, &email, "a-long-test-password").await?;
    let token = cookie.strip_prefix("session=").unwrap();
    let combined = format!("theme=dark; session={token}; other=1");
    let status = get_with_cookie(&pool, "/api/me", Some(&combined)).await?.status();
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(status, StatusCode::OK);
    Ok(())
}

#[tokio::test]
async fn me_with_empty_session_cookie_is_unauthorized() -> TestResult {
    let pool = connect().await?;
    let status = get_with_cookie(&pool, "/api/me", Some("session=")).await?.status();
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    Ok(())
}

// Deleting a user must cascade to its sessions (FK ON DELETE CASCADE).
#[tokio::test]
async fn deleting_user_cascades_to_sessions() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let login = format!("test_{random}").to_lowercase();
    register_request(&pool, "Test", &login, &email, "a-long-test-password").await?;
    let cookie = login_cookie(&pool, &email, "a-long-test-password").await?;
    let before = get_with_cookie(&pool, "/api/me", Some(&cookie)).await?.status();
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    let after = get_with_cookie(&pool, "/api/me", Some(&cookie)).await?.status();
    assert_eq!(before, StatusCode::OK);
    assert_eq!(after, StatusCode::UNAUTHORIZED);
    Ok(())
}

// --- Rate limiting and lockout ------------------------------------------

// The limiter trusts the value Caddy appended, never a client-supplied one.
#[test]
fn client_ip_uses_the_last_forwarded_entry() {
    let mut headers = HeaderMap::new();
    assert_eq!(client_ip(&headers), "unknown");
    headers.insert("x-forwarded-for", "6.6.6.6, 203.0.113.7".parse().unwrap());
    assert_eq!(client_ip(&headers), "203.0.113.7");
    headers.insert("x-real-ip", "198.51.100.2".parse().unwrap());
    assert_eq!(client_ip(&headers), "198.51.100.2");
}

#[test]
fn lockout_backoff_doubles_then_caps() {
    assert_eq!(lockout_seconds(10, 10, 900, 86400), 900);
    assert_eq!(lockout_seconds(11, 10, 900, 86400), 1800);
    assert_eq!(lockout_seconds(12, 10, 900, 86400), 3600);
    assert_eq!(lockout_seconds(40, 10, 900, 86400), 86400);
}

#[tokio::test]
async fn login_is_rate_limited_per_ip() -> TestResult {
    let pool = connect().await?;
    let ip = random_ip();
    prune_rate_limits(&pool).await?;
    clear_rate_limits(&pool, &ip).await?;
    wait_for_fresh_rate_window(login_ip_window_seconds()).await;
    let mut response = None;
    for _ in 0..(login_ip_limit() + 1) {
        response = Some(
            send_from(
                &pool,
                "POST",
                "/api/login",
                None,
                Some(
                    serde_json::json!({
                        "email": "nobody@example.com",
                        "password": "a-long-test-password",
                    })
                ),
                Some(&ip)
            ).await?
        );
    }
    let response = response.expect("at least one request");
    clear_rate_limits(&pool, &ip).await?;
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(response.headers().contains_key(axum::http::header::RETRY_AFTER));
    Ok(())
}

#[tokio::test]
async fn api_ddos_rate_limiter_blocks_abusive_bursts() -> TestResult {
    let pool = connect().await?;
    let ip = random_ip();
    // A busy machine may not fit the burst into one window; that says nothing about
    // the limiter, so the burst is repeated in the next one.
    let response = loop {
        // Wait for the start of a fresh 10-second window so the burst never rolls over mid-loop.
        while (now_unix() as u64) % API_DDOS_WINDOW_SECONDS >= 2 {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        let window = now_unix() as u64 / API_DDOS_WINDOW_SECONDS;
        let mut response = None;
        for _ in 0..=(API_DDOS_MAX_REQUESTS + 1) {
            response = Some(
                send_from(
                    &pool,
                    "GET",
                    "/api/me",
                    None,
                    None,
                    Some(&ip),
                ).await?
            );
        }
        if now_unix() as u64 / API_DDOS_WINDOW_SECONDS == window {
            break response;
        }
    };
    let response = response.expect("at least one response");
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(response.headers().contains_key(axum::http::header::RETRY_AFTER));
    Ok(())
}

#[tokio::test]
async fn register_is_rate_limited_per_ip() -> TestResult {
    let pool = connect().await?;
    let ip = random_ip();
    prune_rate_limits(&pool).await?;
    clear_rate_limits(&pool, &ip).await?;
    wait_for_fresh_rate_window(register_ip_window_seconds()).await;
    let mut response = None;
    for _ in 0..(register_ip_limit() + 1) {
        response = Some(
            send_from(
                &pool,
                "POST",
                "/api/register",
                None,
                // Invalid email, so no user row is ever created.
                Some(
                    serde_json::json!({
                        "displayed_nickname": "Test",
                        "login": "tester",
                        "email": "not-an-email",
                        "password": "a-long-test-password",
                    })
                ),
                Some(&ip)
            ).await?
        );
    }
    let response = response.expect("at least one request");
    clear_rate_limits(&pool, &ip).await?;
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    Ok(())
}

#[tokio::test]
async fn rate_limit_does_not_affect_other_ips() -> TestResult {
    let pool = connect().await?;
    let blocked = random_ip();
    let other = random_ip();
    prune_rate_limits(&pool).await?;
    clear_rate_limits(&pool, &blocked).await?;
    clear_rate_limits(&pool, &other).await?;
    wait_for_fresh_rate_window(login_ip_window_seconds()).await;
    for _ in 0..=login_ip_limit() {
        login_from(&pool, "nobody@example.com", "a-long-test-password", &blocked).await?;
    }
    let from_other = login_from(
        &pool,
        "nobody@example.com",
        "a-long-test-password",
        &other
    ).await?;
    let from_blocked = login_from(
        &pool,
        "nobody@example.com",
        "a-long-test-password",
        &blocked
    ).await?;
    clear_rate_limits(&pool, &blocked).await?;
    clear_rate_limits(&pool, &other).await?;
    assert_eq!(from_other, StatusCode::UNAUTHORIZED);
    assert_eq!(from_blocked, StatusCode::TOO_MANY_REQUESTS);
    Ok(())
}

#[tokio::test]
async fn account_locks_after_repeated_failures() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let login = format!("test_{random}").to_lowercase();
    let registered = register_request(&pool, "Test",
        &login,
        &email,
        "a-long-test-password"
    ).await?;
    let mut failures = Vec::new();
    let threshold = lockout_threshold();
    for _ in 0..threshold {
        failures.push(
            login_from(&pool, &email, "the-wrong-password", &random_ip()).await?
        );
    }
    // The right password must now look exactly like a wrong one.
    let locked_out = login_from(&pool, &email, "a-long-test-password", &random_ip()).await?;
    let locked: bool = sqlx
        ::query_scalar("SELECT locked_until > now() FROM login_failures WHERE email = $1")
        .bind(&email)
        .fetch_one(&pool).await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(registered, StatusCode::CREATED);
    assert!(
        failures.iter().all(|status| *status == StatusCode::UNAUTHORIZED),
        "every failure should be an identical 401: {failures:?}"
    );
    assert_eq!(locked_out, StatusCode::UNAUTHORIZED);
    assert!(locked, "the account should be locked after {threshold} failures");
    Ok(())
}

#[tokio::test]
async fn lockout_expires() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let login = format!("test_{random}").to_lowercase();
    register_request(&pool, "Test", &login, &email, "a-long-test-password").await?;
    for _ in 0..lockout_threshold() {
        login_from(&pool, &email, "the-wrong-password", &random_ip()).await?;
    }
    let locked = login_from(&pool, &email, "a-long-test-password", &random_ip()).await?;
    sqlx
        ::query(
            "UPDATE login_failures SET locked_until = now() - interval '1 second' WHERE email = $1"
        )
        .bind(&email)
        .execute(&pool).await?;
    let after_expiry = login_from(&pool, &email, "a-long-test-password", &random_ip()).await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(locked, StatusCode::UNAUTHORIZED);
    assert_eq!(after_expiry, StatusCode::OK);
    Ok(())
}

#[tokio::test]
async fn expired_lockout_escalates_after_the_failure_window() -> TestResult {
    let pool = connect().await?;
    let (email, _) = fresh_user(&pool).await?;
    let threshold = lockout_threshold();
    // Model a first lockout whose observation window and lock both expired.
    sqlx::query(
        "INSERT INTO login_failures (email, failed_count, first_failed_at, locked_until)
         VALUES ($1, $2, now() - make_interval(secs => $3::double precision) - interval '1 second', now() - interval '1 second')"
    )
    .bind(&email).bind(threshold as i32).bind(lockout_window_seconds())
    .execute(&pool).await?;
    let failed = login_request(&pool, &email, "the-wrong-password").await?;
    let row = sqlx::query(
        "SELECT failed_count, extract(epoch from (locked_until - now()))::bigint AS remaining
         FROM login_failures WHERE email = $1"
    ).bind(&email).fetch_one(&pool).await?;
    let count: i32 = row.try_get("failed_count")?;
    let remaining: i64 = row.try_get("remaining")?;
    sqlx::query("UPDATE login_failures SET locked_until = now() - interval '1 second' WHERE email = $1")
        .bind(&email).execute(&pool).await?;
    let success = login_request(&pool, &email, "a-long-test-password").await?;
    let cleared: i64 = sqlx::query_scalar("SELECT count(*) FROM login_failures WHERE email = $1")
        .bind(&email).fetch_one(&pool).await?;
    delete_user(&pool, &email).await?;
    assert_eq!(failed, StatusCode::UNAUTHORIZED);
    assert_eq!(count as i64, threshold + 1);
    let expected = lockout_seconds(threshold + 1, threshold, lockout_base_seconds(), lockout_max_seconds());
    assert!((expected - 5..=expected).contains(&remaining), "remaining: {remaining}");
    assert_eq!(success, StatusCode::OK);
    assert_eq!(cleared, 0);
    Ok(())
}

#[tokio::test]
async fn failures_before_first_lockout_reset_after_window() -> TestResult {
    let pool = connect().await?;
    let (email, _) = fresh_user(&pool).await?;
    sqlx::query(
        "INSERT INTO login_failures (email, failed_count, first_failed_at)
         VALUES ($1, $2, now() - make_interval(secs => $3::double precision) - interval '1 second')"
    ).bind(&email).bind((lockout_threshold() - 1) as i32).bind(lockout_window_seconds())
        .execute(&pool).await?;
    record_login_failure(&pool, &email).await?;
    let count: i32 = sqlx::query_scalar("SELECT failed_count FROM login_failures WHERE email = $1")
        .bind(&email).fetch_one(&pool).await?;
    delete_user(&pool, &email).await?;
    assert_eq!(count, 1);
    Ok(())
}

#[tokio::test]
async fn successful_login_clears_failures() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let login = format!("test_{random}").to_lowercase();
    register_request(&pool, "Test", &login, &email, "a-long-test-password").await?;
    for _ in 0..(lockout_threshold() - 1) {
        login_from(&pool, &email, "the-wrong-password", &random_ip()).await?;
    }
    let success = login_from(&pool, &email, "a-long-test-password", &random_ip()).await?;
    let remaining: i64 = sqlx
        ::query_scalar("SELECT count(*) FROM login_failures WHERE email = $1")
        .bind(&email)
        .fetch_one(&pool).await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(success, StatusCode::OK);
    assert_eq!(remaining, 0);
    Ok(())
}

#[test]
fn uuid_and_username_validation() {
    assert!(is_uuid(&test_uuid("abc")));
    assert!(!is_uuid("not-a-uuid"));
    assert!(!is_uuid("abcdefabcdefabcdefabcdefabcdefabcd"));
    assert!(is_minecraft_username("Notch"));
    assert!(is_minecraft_username("a_b_1"));
    assert!(is_minecraft_username(".Notch"));
    assert!(is_minecraft_username(".Bedrock_Player"));
    assert!(!is_minecraft_username("ab"));
    assert!(!is_minecraft_username("thisnameiswaytoolongforbedrockorjava"));
    assert!(!is_minecraft_username("bad name"));
}

#[test]
fn constant_time_eq_matches_normal_equality() {
    assert!(constant_time_eq(b"abc", b"abc"));
    assert!(!constant_time_eq(b"abc", b"abd"));
    assert!(!constant_time_eq(b"abc", b"ab"));
}

// The in-game plugin asks this right after a player authenticates, so the answer
// has to be one bit — linked or not — and never which account is behind it.

#[tokio::test]
async fn security_endpoints_require_a_session() -> TestResult {
    let pool = connect().await?;
    for (method, path, body) in [
        ("GET", "/api/security", None),
        ("POST", "/api/security/password", Some(serde_json::json!({"current_password":"x","new_password":"a-new-long-password"}))),
        ("POST", "/api/security/email", Some(serde_json::json!({"current_password":"x","new_email":"new@example.com"}))),
    ] {
        assert_eq!(send(&pool, method, path, None, body).await?.status(), StatusCode::UNAUTHORIZED);
    }
    Ok(())
}

#[tokio::test]
async fn password_change_checks_password_and_revokes_all_credentials() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let second_cookie = login_cookie(&pool, &email, "a-long-test-password").await?;
    let code = start_code(&pool, &cookie).await?;
    let wrong = send(&pool, "POST", "/api/security/password", Some(&cookie),
        Some(serde_json::json!({"current_password":"wrong","new_password":"a-new-long-password"}))).await?.status();
    let short = send(&pool, "POST", "/api/security/password", Some(&cookie),
        Some(serde_json::json!({"current_password":"a-long-test-password","new_password":"short"}))).await?.status();
    let unchanged = get_with_cookie(&pool, "/api/me", Some(&cookie)).await?.status();
    let changed = send(&pool, "POST", "/api/security/password", Some(&cookie),
        Some(serde_json::json!({"current_password":"a-long-test-password","new_password":"a-new-long-password"}))).await?;
    let changed_status = changed.status();
    let cleared = changed.headers().get(header::SET_COOKIE).and_then(|v| v.to_str().ok()).unwrap_or("").contains("Max-Age=0");
    let first_revoked = get_with_cookie(&pool, "/api/me", Some(&cookie)).await?.status();
    let second_revoked = get_with_cookie(&pool, "/api/me", Some(&second_cookie)).await?.status();
    let old_login = login_request(&pool, &email, "a-long-test-password").await?;
    let new_login = login_request(&pool, &email, "a-new-long-password").await?;
    let old_code = claim(&pool, &code, &test_uuid(&email), "SecurityTest").await?;
    delete_user(&pool, &email).await?;
    assert_eq!(wrong, StatusCode::FORBIDDEN);
    assert_eq!(short, StatusCode::BAD_REQUEST);
    assert_eq!(unchanged, StatusCode::OK);
    assert_eq!(changed_status, StatusCode::NO_CONTENT);
    assert!(cleared);
    assert_eq!(first_revoked, StatusCode::UNAUTHORIZED);
    assert_eq!(second_revoked, StatusCode::UNAUTHORIZED);
    assert_eq!(old_login, StatusCode::UNAUTHORIZED);
    assert_eq!(new_login, StatusCode::OK);
    assert_eq!(old_code, StatusCode::NOT_FOUND);
    Ok(())
}

// Building the router is where overlapping routes panic, and this touches no
// database, so a conflict in the catch-all routes fails fast rather than in the
// middle of the suite. It also pins the behaviour those routes exist for: a wrong
// API path must not fall through to the SPA shell.
#[tokio::test]
async fn unmatched_api_paths_are_404() -> TestResult {
    let pool = sqlx::PgPool::connect_lazy("postgresql://postgres@127.0.0.1/none")?;
    let router = app(pool);
    let api = router
        .clone()
        .oneshot(Request::builder().uri("/api/nope").body(Body::empty())?).await?
        .status();
    let internal = router
        .oneshot(Request::builder().uri("/internal/nope").body(Body::empty())?).await?
        .status();
    assert_eq!(api, StatusCode::NOT_FOUND);
    assert_eq!(internal, StatusCode::NOT_FOUND);
    Ok(())
}

// The shell is only served to paths that name a route. This is the one piece of
// that decision worth pinning: a missing asset has to stay a 404, or a stale shell
// gets HTML with a 200 where the module loader expected JavaScript. The rest of
// the fallback needs a built `frontend/dist`, which the test container does not
// have, so it is covered by hand against the running stack instead.
#[test]
fn only_extensionless_paths_ask_for_the_shell() {
    assert!(!asks_for_a_file("/"));
    assert!(!asks_for_a_file("/cabinet"));
    assert!(!asks_for_a_file("/cabinet/"));
    assert!(!asks_for_a_file("/some/deep/route"));
    assert!(asks_for_a_file("/assets/index-DMpDOvKb.js"));
    assert!(asks_for_a_file("/favicon.svg"));
    assert!(asks_for_a_file("/cabinet.json"));
}

#[tokio::test]
async fn only_found_hashed_assets_are_cached_forever() -> TestResult {
    let pool = connect().await?;
    for path in ["/assets/no-such-file.js", "/", "/api/no-such-route"] {
        let answer = app(pool.clone()).oneshot(Request::builder().uri(path).body(Body::empty())?).await?;
        let cache = answer.headers().get(header::CACHE_CONTROL).and_then(|v| v.to_str().ok()).unwrap_or("");
        assert!(!cache.contains("immutable"), "{path} answered {cache}");
    }
    Ok(())
}

#[tokio::test]
async fn the_published_paytable_matches_the_tables_the_server_pays_from() -> TestResult {
    let pool = connect().await?;
    let response = get_with_cookie(&pool, "/api/minigames/config", None).await?;
    assert_eq!(response.status(), StatusCode::OK);
    let config = body_json(response).await?;
    assert_eq!(config["min_bet"], serde_json::json!(MINIGAME_MIN_BET));
    assert!(config["max_bet"].as_i64().is_some_and(|v| v >= MINIGAME_MIN_BET));
    assert_eq!(config["chest"]["rtp_x10000"], serde_json::json!(chest_rtp_x10000()));
    assert_eq!(config["chest"]["symbols"].as_array().map(Vec::len), Some(CHEST_SYMBOLS.len()));
    assert_eq!(config["mines"]["cells"], serde_json::json!(MINES_CELLS));
    let presets = config["mines"]["presets"].as_array().ok_or("no presets")?;
    assert_eq!(presets.len(), MINES_PRESETS.len());
    for (index, preset) in MINES_PRESETS.iter().enumerate() {
        assert_eq!(presets[index]["mines"], serde_json::json!(preset.mines as i64));
        assert_eq!(presets[index]["rtp_x10000"], serde_json::json!(mines_rtp_x10000(preset)));
    }
    Ok(())
}

#[test]
fn casino_pool_scaling_and_max_bet_bounds() {
    assert_eq!(effective_max_bet(0), MINIGAME_MIN_BET);
    assert_eq!(effective_max_bet(50_000), 5_000);
    assert_eq!(effective_max_bet(200_000), minigame_hard_max_bet());
    assert_eq!(casino_pool_dynamic_rtp_x10000(0), 8_004);
    assert_eq!(casino_pool_dynamic_rtp_x10000(50_000), 9_200);
    assert!(casino_pool_dynamic_rtp_x10000(150_000) <= 10_500);
    assert!(casino_pool_dynamic_rtp_x10000(150_000) > 10_000);
}

#[test]
fn casino_pool_rtp_scale_is_monotonic_and_bounded() {
    let balances = [0, 10_000, 25_000, 50_000, 75_000, 100_000, 150_000, 500_000];
    let mut prev_scale = i64::MIN;
    let mut prev_rtp = i64::MIN;
    for b in balances {
        let scale = casino_pool_rtp_scale_bps(b);
        let rtp = casino_pool_dynamic_rtp_x10000(b);
        assert!(scale >= prev_scale, "scale dropped at pool={b}");
        assert!(rtp >= prev_rtp, "rtp dropped at pool={b}");
        prev_scale = scale;
        prev_rtp = rtp;
    }
    assert!(casino_pool_dynamic_rtp_x10000(0) >= 8_000);
    assert!(casino_pool_dynamic_rtp_x10000(500_000) <= 10_500);
}

#[tokio::test]
async fn the_launch_reset_clears_test_averages_once_and_keeps_every_balance() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let script = std::fs::read_to_string("scripts/reset-economy-averages.sql")?;
    let uuid = test_uuid(&random_ip());
    budget_identity(&pool, &uuid).await?;
    let coins = coins_of(&pool, &uuid).await?;
    sqlx::query("UPDATE economy_policy SET level=2,commission_bps=425,active_ema=231,money_ema=137259479,burn_ema=5524378437,signal=1,signal_days=4")
        .execute(&pool).await?;
    sqlx::raw_sql(sqlx::AssertSqlSafe(script.clone())).execute(&pool).await?;
    let policy: (i32, i32, i64, i64, i64, i32) = sqlx::query_as("SELECT level,commission_bps,active_ema,money_ema,burn_ema,signal_days FROM economy_policy")
        .fetch_one(&pool).await?;
    assert_eq!(policy, (0, 200, 0, 0, 0, 0));
    assert_eq!(coins_of(&pool, &uuid).await?, coins);
    // Believable averages are never wiped.
    sqlx::query("UPDATE economy_policy SET money_ema=900000").execute(&pool).await?;
    assert!(sqlx::raw_sql(sqlx::AssertSqlSafe(script)).execute(&pool).await.is_err());
    let kept: i64 = sqlx::query_scalar("SELECT money_ema FROM economy_policy").fetch_one(&pool).await?;
    assert_eq!(kept, 900_000);
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn notifications_center_aggregates_and_marks_read() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let uuid = test_uuid("notify-center");

    sqlx::query("DELETE FROM territory_alerts WHERE uuid = $1")
        .bind(&uuid)
        .execute(&pool)
        .await?;

    let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(&email)
        .fetch_one(&pool)
        .await?;

    sqlx::query(
        "INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, $3)",
    )
    .bind(user_id)
    .bind(&uuid)
    .bind("NotifyPlayer")
    .execute(&pool)
    .await?;

    // 1. Insert user_notifications + unread territory_alerts
    insert_user_notification(
        &pool,
        user_id,
        "mail",
        "Новая посылка на почте",
        "Вам пришла посылка.",
        Some("player"),
    )
    .await;
    insert_user_notification(
        &pool,
        user_id,
        "market",
        "Лот продан",
        "Выручка 100 монет.",
        Some("market"),
    )
    .await;
    sqlx::query(
        "INSERT INTO territory_alerts (uuid, kind, title, message, block_index)
         VALUES ($1, 'breach', 'Perimeter alert', 'Block broken in zone', 1)",
    )
    .bind(&uuid)
    .execute(&pool)
    .await?;

    // 2. GET /api/notifications returns all 3 unread items
    let res = send(&pool, "GET", "/api/notifications", Some(&cookie), None).await?;
    assert_eq!(res.status(), StatusCode::OK);
    let feed = body_json(res).await?;
    assert_eq!(feed["unread_count"], 3);
    let items = feed["items"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    assert_eq!(items[0]["urgent"], true);

    // 3. Mark one user notification read by id
    let first_user_notif_id = items[1]["id"].as_str().unwrap().to_owned();
    let res_one = send(
        &pool,
        "POST",
        "/api/notifications/read",
        Some(&cookie),
        Some(serde_json::json!({ "id": first_user_notif_id })),
    )
    .await?;
    assert_eq!(res_one.status(), StatusCode::OK);

    let res_after_one = send(&pool, "GET", "/api/notifications", Some(&cookie), None).await?;
    let feed_after_one = body_json(res_after_one).await?;
    assert_eq!(feed_after_one["unread_count"], 2);

    // 4. Mark all remaining notifications read (clears both user_notifications and territory_alerts)
    let res_all = send(
        &pool,
        "POST",
        "/api/notifications/read",
        Some(&cookie),
        Some(serde_json::json!({})),
    )
    .await?;
    assert_eq!(res_all.status(), StatusCode::OK);

    let res_final = send(&pool, "GET", "/api/notifications", Some(&cookie), None).await?;
    let feed_final = body_json(res_final).await?;
    assert_eq!(feed_final["unread_count"], 0);
    // Territory breach alert disappears when read, while user notifications stay visible as read history
    assert_eq!(feed_final["items"].as_array().unwrap().len(), 2);

    sqlx::query("DELETE FROM territory_alerts WHERE uuid = $1")
        .bind(&uuid)
        .execute(&pool)
        .await?;
    delete_user(&pool, &email).await?;
    Ok(())
}

#[tokio::test]
async fn password_reset_answers_do_not_show_whether_an_account_exists() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let (_, _, _) = staff_test_user(&pool, "ResetKnown", "player").await?;
    for identifier in ["resetknown", "nobody_like_this"] {
        for expected in [StatusCode::ACCEPTED, StatusCode::TOO_MANY_REQUESTS] {
            let status = post_json(&pool, "/api/password-reset/start", serde_json::json!({ "identifier": identifier })).await?;
            assert_eq!(status, expected, "{identifier}");
        }
    }
    // The same account by its other name: accepted, but the first code stays valid.
    let before: String = sqlx::query_scalar("SELECT code_hash FROM password_reset_codes").fetch_one(&pool).await?;
    let status = post_json(&pool, "/api/password-reset/start", serde_json::json!({ "identifier": "resetknown@example.com" })).await?;
    assert_eq!(status, StatusCode::ACCEPTED);
    let after: String = sqlx::query_scalar("SELECT code_hash FROM password_reset_codes").fetch_one(&pool).await?;
    assert_eq!(before, after);
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn silent_backups_raise_one_alert() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    assert!(!check_backups(&pool).await?, "a server that never had backups is not nagged");
    audit(&pool, "backup_ok", None, None, None).await?;
    assert!(!check_backups(&pool).await?);
    sqlx::query("UPDATE audit_log SET at = now() - interval '6 hours' WHERE event = 'backup_ok'").execute(&pool).await?;
    assert!(check_backups(&pool).await?);
    assert!(!check_backups(&pool).await?);
    assert_eq!(events_named(&pool, "backup_missing").await?.len(), 1);
    drop_budget_pool(admin, pool, schema).await
}

#[test]
fn log_entries_get_the_right_place_and_never_hold_secrets() {
    assert_eq!(audit_category("admin_bank_adjustment"), "economy");
    assert_eq!(audit_category("admin_ban"), "moderation");
    assert_eq!(audit_category("mail_failed"), "errors");
    assert_eq!(audit_category("mail_sent"), "economy");
    assert_eq!(audit_category("clan_bank_deposit"), "activity");
    assert_eq!(audit_category("link_claimed"), "links");
    assert_eq!(audit_category("backup_failed"), "server");
    assert_eq!(audit_level("anticheat_flag"), "warning");
    assert_eq!(audit_level("login_success"), "info");

    for secret in ["login hunter2", "/authme:register hunter2 hunter2", "authme changepassword Bob hunter2", "website link 123456"] {
        let shown = redact_command(secret);
        assert!(!shown.contains("hunter2") && !shown.contains("123456"), "{shown}");
    }
    assert_eq!(redact_command("ban Bob griefing"), "ban Bob griefing");

    let staff = std::collections::HashSet::from(["boss".to_owned()]);
    assert_eq!(
        console_event("[INFO] Boss issued server command: /gamemode creative", &staff),
        Some(("staff_game_command", "Boss /gamemode creative".to_owned()))
    );
    assert_eq!(console_event("[INFO] Steve issued server command: /spawn", &staff), None);
    assert_eq!(describe_activity(&serde_json::json!({ "password": "hunter2", "message": "private", "coins": 5 }), None), "coins=5");
}
