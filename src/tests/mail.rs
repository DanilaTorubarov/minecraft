use super::*;

#[tokio::test]
async fn registration_mailbox_budget_rejects_without_leaving_a_pending_account() -> TestResult {
    let pool = connect().await?;
    let id = random_id().to_lowercase();
    let email = format!("test_{id}@example.com");
    let result: Result<_, Box<dyn std::error::Error>> = async {
        for _ in 0..5 { ip_limit_exceeded(&pool, "register_email", 5, 3600, &hash_token(&email)).await?; }
        let status = post_json(&pool, "/api/register", serde_json::json!({"displayed_nickname":"Test", "login":id, "email":email, "password":"signup-password", "consent_accepted": true})).await?;
        let pending: i64 = sqlx::query_scalar("SELECT count(*) FROM pending_registrations WHERE email = $1").bind(&email).fetch_one(&pool).await?;
        Ok((status, pending))
    }.await;
    clean_signup(&pool, &email).await?;
    assert_eq!(result?, (StatusCode::TOO_MANY_REQUESTS, 0));
    Ok(())
}

#[tokio::test]
async fn login_email_case_insensitive() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let login = format!("test_{random}").to_lowercase();
    let registered = register_request(&pool, "Test",
        &login,
        &email,
        "a-long-test-password"
    ).await?;
    let logged_in = login_request(&pool, &email.to_uppercase(), "a-long-test-password").await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(registered, StatusCode::CREATED);
    assert_eq!(logged_in, StatusCode::OK);
    Ok(())
}

#[tokio::test]
async fn login_and_email_share_account_lockout() -> TestResult {
    let pool = connect().await?;
    let id = random_id().to_lowercase();
    let email = format!("test_{id}@example.com");
    let login = format!("player_{id}");
    register_request(&pool, "Test", &login, &email, "test-password").await?;
    let result: TestResult = async {
        let mut statuses = Vec::new();
        for attempt in 0..lockout_threshold() {
            let identifier = if attempt % 2 == 0 { &email } else { &login };
            statuses.push(login_from(&pool, identifier, "wrong-password", &random_ip()).await?);
        }
        let by_email = login_from(&pool, &email, "test-password", &random_ip()).await?;
        let by_login = login_from(&pool, &login, "test-password", &random_ip()).await?;
        delete_user(&pool, &email).await?;
        assert!(statuses.iter().all(|status| *status == StatusCode::UNAUTHORIZED));
        assert_eq!(by_email, StatusCode::UNAUTHORIZED);
        assert_eq!(by_login, StatusCode::UNAUTHORIZED);
        Ok(())
    }.await;
    delete_user(&pool, &email).await?;
    result
}

#[tokio::test]
async fn email_match_wins_over_another_accounts_login() -> TestResult {
    let pool = connect().await?;
    let id = random_id().to_lowercase();
    let email = format!("test_{id}@realm");
    let other_email = format!("other_{id}@example.com");
    let result: TestResult = async {
        register_request(&pool, "Test", &id, &email, "first-password").await?;
        register_request(&pool, "Other", &email, &other_email, "second-password").await?;
        let first = login_request(&pool, &email, "first-password").await?;
        let second = login_request(&pool, &email, "second-password").await?;
        let other = login_request(&pool, &other_email, "second-password").await?;
        delete_user(&pool, &email).await?;
        delete_user(&pool, &other_email).await?;
        assert_eq!(first, StatusCode::OK);
        assert_eq!(second, StatusCode::UNAUTHORIZED);
        assert_eq!(other, StatusCode::OK);
        Ok(())
    }.await;
    delete_user(&pool, &email).await?;
    delete_user(&pool, &other_email).await?;
    result
}

#[tokio::test]
async fn login_collision_cannot_bypass_a_locked_email_owner() -> TestResult {
    let pool = connect().await?;
    let id = random_id().to_lowercase();
    let email = format!("test_{id}@realm");
    let other_email = format!("other_{id}@example.com");
    let result: Result<_, Box<dyn std::error::Error>> = async {
        register_request(&pool, "Test", &id, &email, "first-password").await?;
        register_request(&pool, "Other", &email, &other_email, "second-password").await?;
        sqlx::query("INSERT INTO login_failures (email, failed_count, first_failed_at, locked_until) VALUES ($1, 1, now(), now() + interval '1 hour')")
            .bind(&email).execute(&pool).await?;
        let mut responses = Vec::new();
        for password in ["first-password", "second-password"] {
            let response = post_json_response(&pool, "/api/login", serde_json::json!({"identifier": email.to_uppercase(), "password": password})).await?;
            responses.push((response.status(), session_cookie_from(&response)));
        }
        let other_failures: i64 = sqlx::query_scalar("SELECT count(*) FROM login_failures WHERE email = $1")
            .bind(&other_email).fetch_one(&pool).await?;
        let other = login_request(&pool, &other_email, "second-password").await?;
        Ok((responses, other_failures, other))
    }.await;
    delete_user(&pool, &email).await?;
    delete_user(&pool, &other_email).await?;
    let (responses, other_failures, other) = result?;
    for (status, cookie) in responses {
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(cookie.is_none());
    }
    assert_eq!(other_failures, 0);
    assert_eq!(other, StatusCode::OK);
    Ok(())
}

// Failures for unknown emails must not be recorded, or an attacker could grow
// the table without bound.
#[tokio::test]
async fn unknown_email_is_not_tracked() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("missing_{random}@example.com").to_lowercase();
    let status = login_from(&pool, &email, "a-long-test-password", &random_ip()).await?;
    let tracked: i64 = sqlx
        ::query_scalar("SELECT count(*) FROM login_failures WHERE email = $1")
        .bind(&email)
        .fetch_one(&pool).await?;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(tracked, 0);
    Ok(())
}

#[test]
fn email_hints_hide_the_local_part_and_reject_chat_formatting() {
    assert_eq!(masked_email("daniel@example.com"), "d***@example.com");
    assert_eq!(masked_email("a@example.com"), "***@example.com");
    assert_eq!(masked_email("éclair@example.com"), "***@example.com");
    assert_eq!(masked_email("person@bad\n§domain"), "p***@hidden");
    assert_eq!(masked_email("invalid"), "***");
}

#[tokio::test]
async fn link_email_requires_service_auth_and_valid_uuid() -> TestResult {
    let pool = connect().await?;
    let body = serde_json::json!({ "uuid": test_uuid(&random_id()) });
    let missing = post_internal(&pool, "/internal/link/email", None, body.clone(), &random_ip()).await?.status();
    let wrong = post_internal(&pool, "/internal/link/email", Some("wrong"), body, &random_ip()).await?.status();
    let malformed = post_internal(&pool, "/internal/link/email", Some(&test_service_token()),
        serde_json::json!({ "uuid": "not-a-uuid" }), &random_ip()).await?.status();
    assert_eq!(missing, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong, StatusCode::UNAUTHORIZED);
    assert_eq!(malformed, StatusCode::BAD_REQUEST);
    Ok(())
}

#[tokio::test]
async fn link_email_returns_only_masked_linked_email_and_disappears_on_unlink() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let uuid = test_uuid(&email);
    let code = start_code(&pool, &cookie).await?;
    let linked = claim(&pool, &code, &uuid, "EmailHint").await?;
    let response = post_internal(&pool, "/internal/link/email", Some(&test_service_token()),
        serde_json::json!({ "uuid": uuid.to_uppercase() }), &random_ip()).await?;
    let status = response.status();
    let no_store = response.headers().get(header::CACHE_CONTROL).cloned();
    let body = axum::body::to_bytes(response.into_body(), 1024).await?;
    let stranger = post_internal(&pool, "/internal/link/email", Some(&test_service_token()),
        serde_json::json!({ "uuid": test_uuid(&random_id()) }), &random_ip()).await?.status();
    sqlx::query("DELETE FROM minecraft_accounts WHERE uuid = $1").bind(&uuid).execute(&pool).await?;
    let unlinked = post_internal(&pool, "/internal/link/email", Some(&test_service_token()),
        serde_json::json!({ "uuid": uuid }), &random_ip()).await?.status();
    delete_user(&pool, &email).await?;
    assert_eq!(linked, StatusCode::OK);
    assert_eq!(status, StatusCode::OK);
    assert_eq!(no_store.and_then(|value| value.to_str().ok().map(str::to_owned)).as_deref(), Some("no-store"));
    assert_eq!(body.as_ref(), b"t***@example.com");
    assert_eq!(stranger, StatusCode::NOT_FOUND);
    assert_eq!(unlinked, StatusCode::NOT_FOUND);
    Ok(())
}

#[tokio::test]
async fn email_change_is_pending_until_single_use_confirmation() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let target = format!("new_{}@example.com", random_id()).to_lowercase();
    let wrong = send(&pool, "POST", "/api/security/email", Some(&cookie),
        Some(serde_json::json!({"current_password":"wrong","new_email":target}))).await?.status();
    let requested = send(&pool, "POST", "/api/security/email", Some(&cookie),
        Some(serde_json::json!({"current_password":"a-long-test-password","new_email":target.to_uppercase()}))).await?.status();
    let profile = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie)).await?).await?;
    let row = sqlx::query("SELECT token_hash, target_email, user_id FROM account_email_tokens
        WHERE user_id = (SELECT id FROM users WHERE email = $1)")
        .bind(&email).fetch_one(&pool).await?;
    let stored_hash: String = row.try_get("token_hash")?;
    let stored_target: String = row.try_get("target_email")?;
    let user_id: i64 = row.try_get("user_id")?;
    let token = new_session_token().map_err(|_| "randomness failed")?;
    // Tokens are never returned by the API. Install a known test token to
    // exercise confirmation independently of the external mailbox client.
    sqlx::query("UPDATE account_email_tokens SET token_hash = $1 WHERE user_id = $2")
        .bind(hash_token(&token)).bind(user_id).execute(&pool).await?;
    let confirmed = send(&pool, "POST", "/api/security/email/confirm", None,
        Some(serde_json::json!({"token":token}))).await?.status();
    let reused = send(&pool, "POST", "/api/security/email/confirm", None,
        Some(serde_json::json!({"token":token}))).await?.status();
    let revoked = get_with_cookie(&pool, "/api/me", Some(&cookie)).await?.status();
    let verified: bool = sqlx::query_scalar("SELECT email_verified_at IS NOT NULL FROM users WHERE id = $1")
        .bind(user_id).fetch_one(&pool).await?;
    let new_login = login_request(&pool, &target, "a-long-test-password").await?;
    delete_user(&pool, &email).await?;
    delete_user(&pool, &target).await?;
    assert_eq!(wrong, StatusCode::FORBIDDEN);
    assert_eq!(requested, StatusCode::ACCEPTED);
    assert_eq!(profile["email"], email);
    assert_eq!(stored_hash.len(), 64);
    assert_eq!(stored_target, target);
    assert_eq!(confirmed, StatusCode::NO_CONTENT);
    assert_eq!(reused, StatusCode::BAD_REQUEST);
    assert_eq!(revoked, StatusCode::UNAUTHORIZED);
    assert!(verified);
    assert_eq!(new_login, StatusCode::OK);
    Ok(())
}

#[tokio::test]
async fn expired_email_token_cannot_change_email() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let token = new_session_token().map_err(|_| "randomness failed")?;
    sqlx::query("INSERT INTO account_email_tokens (user_id, token_hash, current_email, target_email, expires_at)
        SELECT id, $2, email, 'expired@example.com', now() - interval '1 second' FROM users WHERE email = $1")
        .bind(&email).bind(hash_token(&token)).execute(&pool).await?;
    let expired = send(&pool, "POST", "/api/security/email/confirm", None,
        Some(serde_json::json!({"token":token}))).await?.status();
    let profile = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie)).await?).await?;
    delete_user(&pool, &email).await?;
    assert_eq!(expired, StatusCode::BAD_REQUEST);
    assert_eq!(profile["email"], email);
    Ok(())
}

#[test]
fn account_mail_builds_branded_multipart_message_and_sender_name() {
    let bare = parse_sender_mailbox("accounts@oasisaero.ru").unwrap();
    assert_eq!(bare.name.as_deref(), Some("Oasis Aero"));
    assert_eq!(bare.email.to_string(), "accounts@oasisaero.ru");

    let named = parse_sender_mailbox("Oasis Aero Support <accounts@oasisaero.ru>").unwrap();
    assert_eq!(named.name.as_deref(), Some("Oasis Aero Support"));

    let html = wrap_account_html(
        "Registration <Check>",
        &["Use code & verify <now>.".to_owned()],
        Some("123456"),
        Some(("Confirm", "https://oasisaero.ru/account?a=1&b=2")),
    );
    assert!(html.contains("&lt;Check&gt;"));
    assert!(html.contains("&amp; verify &lt;now&gt;"));
    assert!(html.contains("123456"));
    assert!(html.contains("https://oasisaero.ru/account?a=1&amp;b=2"));
    assert!(html.contains("prefers-color-scheme: dark") && html.contains("/mail-logo.png"));
    assert_eq!(mail_sentences("One. Two, 2.5. Three."), ["One.", "Two, 2.5.", "Three."]);

    let msg = build_account_mail(
        "accounts@oasisaero.ru",
        "player@example.com",
        "Oasis Aero - Registration verification code",
        "Code: 123456".to_owned(),
        html,
    )
    .unwrap();
    let raw = String::from_utf8(msg.formatted()).unwrap();
    assert!(raw.contains("From: Oasis Aero <accounts@oasisaero.ru>") || raw.contains("From: \"Oasis Aero\" <accounts@oasisaero.ru>"));
    assert!(raw.contains("Reply-To:"));
    assert!(raw.contains("multipart/alternative"));
    assert!(raw.contains("text/plain"));
    assert!(raw.contains("text/html"));
}

#[tokio::test]
async fn offline_mail_parcel_send_and_claim() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let token = test_service_token();
    let random = random_id();

    let email_a = format!("sender_{random}@example.com").to_lowercase();
    let login_a = format!("sender_{random}").to_lowercase();
    register_request(&pool, "SenderUser", &login_a, &email_a, "password12345").await?;
    let cookie_a = login_cookie(&pool, &email_a, "password12345").await?;

    let email_b = format!("recip_{random}@example.com").to_lowercase();
    let login_b = format!("recip_{random}").to_lowercase();
    register_request(&pool, "RecipUser", &login_b, &email_b, "password12345").await?;
    let cookie_b = login_cookie(&pool, &email_b, "password12345").await?;

    let sender_uuid = test_uuid(&random_ip());
    let recip_uuid = test_uuid(&random_ip());

    // Link both accounts
    let user_a_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email_a).fetch_one(&pool).await?;
    let user_b_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email_b).fetch_one(&pool).await?;

    sqlx::query("INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, 'SteveSender'), ($3, $4, 'AlexRecip')")
        .bind(user_a_id).bind(&sender_uuid).bind(user_b_id).bind(&recip_uuid)
        .execute(&pool).await?;

    // Give sender 1,000 coins in player_stats
    sqlx::query("INSERT INTO player_stats (uuid, username, coins) VALUES ($1, 'SteveSender', 1000), ($2, 'AlexRecip', 0)")
        .bind(&sender_uuid).bind(&recip_uuid).execute(&pool).await?;

    // Give sender an inventory item in slot 0
    let mut slots = vec![serde_json::Value::Null; 41];
    slots[0] = serde_json::json!({
        "key": "minecraft:diamond_sword",
        "amount": 2,
        "damage": 0,
        "max_damage": 1561,
        "display_name": "Hero Blade",
        "enchantments": {"sharpness": 5},
        "icon": null,
        "fingerprint": "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef"
    });
    sqlx::query("INSERT INTO player_inventory (uuid, username, slots) VALUES ($1, 'SteveSender', $2)")
        .bind(&sender_uuid).bind(serde_json::to_value(&slots).unwrap()).execute(&pool).await?;

    // 1. Pending check before send
    let check_none = post_internal(&pool, "/internal/mail/pending", Some(&token), serde_json::json!({"uuid": recip_uuid}), &random_ip()).await?;
    assert_eq!(check_none.status(), StatusCode::OK);
    let check_none_json = body_json(check_none).await?;
    assert_eq!(check_none_json["has_pending"], false);
    assert_eq!(check_none_json["count"], 0);

    // 2. Sender dispatches parcel with 250 coins and 1 diamond sword
    let send_res = send(&pool, "POST", "/api/parcels/send", Some(&cookie_a), Some(serde_json::json!({
        "sender_uuid": sender_uuid,
        "recipient_username": "AlexRecip",
        "coins": 250,
        "slot": 0,
        "fingerprint": "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef",
        "quantity": 1,
        "message": "Enjoy the blade!"
    }))).await?;
    assert_eq!(send_res.status(), StatusCode::CREATED);
    let parcel_json = body_json(send_res).await?;
    assert_eq!(parcel_json["sender_username"], "SteveSender");
    assert_eq!(parcel_json["recipient_username"], "AlexRecip");
    assert_eq!(parcel_json["coins"], 250);
    assert_eq!(parcel_json["quantity"], 1);

    // Sender coins decremented to 750
    let sender_coins: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1").bind(&sender_uuid).fetch_one(&pool).await?;
    assert_eq!(sender_coins, 750);

    // 3. The sender still holds the sword, so nobody may see or claim it yet.
    let early = post_internal(&pool, "/internal/mail/pending", Some(&token), serde_json::json!({"uuid": recip_uuid}), &random_ip()).await?;
    assert_eq!(body_json(early).await?["count"], 0);
    let early = post_internal(&pool, "/internal/mail/claim", Some(&token), serde_json::json!({"uuid": recip_uuid, "can_pack": true}), &random_ip()).await?;
    assert_eq!(body_json(early).await?, serde_json::json!([]));

    // The game server confirms it took the item: now it is escrowed.
    let request_id: String = sqlx::query_scalar("SELECT request_id FROM inventory_deletions WHERE uuid = $1 AND status = 'pending'")
        .bind(&sender_uuid).fetch_one(&pool).await?;
    let removed = post_internal(&pool, "/internal/inventory/deletions/report", Some(&token), serde_json::json!({
        "uuid": sender_uuid, "username": "SteveSender", "request_id": request_id, "status": "deleted",
        "item_bytes": "c3dvcmQ=", "slots": vec![serde_json::Value::Null; 41]
    }), &random_ip()).await?;
    assert_eq!(removed.status(), StatusCode::OK);

    // Recipient joins Minecraft and checks pending mail
    let check_res = post_internal(&pool, "/internal/mail/pending", Some(&token), serde_json::json!({"uuid": recip_uuid}), &random_ip()).await?;
    assert_eq!(check_res.status(), StatusCode::OK);
    let check_json = body_json(check_res).await?;
    assert_eq!(check_json["has_pending"], true);
    assert_eq!(check_json["count"], 1);
    assert_eq!(check_json["senders"][0], "SteveSender");

    // 4. Recipient types /mail claim
    let claim_res = post_internal(&pool, "/internal/mail/claim", Some(&token), serde_json::json!({"uuid": recip_uuid}), &random_ip()).await?;
    assert_eq!(claim_res.status(), StatusCode::OK);
    let claimed = body_json(claim_res).await?;
    let claimed_arr = claimed.as_array().expect("array");
    assert_eq!(claimed_arr.len(), 1);
    assert_eq!(claimed_arr[0]["sender_username"], "SteveSender");
    assert_eq!(claimed_arr[0]["coins"], 0);
    assert_eq!(claimed_arr[0]["quantity"], 1);
    assert_eq!(claimed_arr[0]["message"], "Enjoy the blade!");
    assert_eq!(claimed_arr[0]["delivery"], "queued");
    assert!(claimed_arr[0].get("item_bytes").is_none(), "items only ever travel through the queue");
    let queued: Vec<(i32, String)> = sqlx::query_as("SELECT quantity, item_bytes FROM market_tasks WHERE uuid = $1 AND kind = 'deliver' AND status = 'pending'")
        .bind(&recip_uuid).fetch_all(&pool).await?;
    assert_eq!(queued, vec![(1, "c3dvcmQ=".to_owned())]);

    // Recipient coins now 250
    let recip_coins: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1").bind(&recip_uuid).fetch_one(&pool).await?;
    assert_eq!(recip_coins, 250);

    // 5. Subsequent check reports no more pending
    let check_after = post_internal(&pool, "/internal/mail/pending", Some(&token), serde_json::json!({"uuid": recip_uuid}), &random_ip()).await?;
    assert_eq!(body_json(check_after).await?["has_pending"], false);

    // 6. Web query /api/parcels shows sent and received
    let parcels_res_a = send(&pool, "GET", "/api/parcels", Some(&cookie_a), None).await?;
    let parcels_a = body_json(parcels_res_a).await?;
    assert_eq!(parcels_a["sent"].as_array().unwrap().len(), 1);
    assert_eq!(parcels_a["sent"][0]["status"], "claimed");

    let parcels_res_b = send(&pool, "GET", "/api/parcels", Some(&cookie_b), None).await?;
    let parcels_b = body_json(parcels_res_b).await?;
    assert_eq!(parcels_b["received"].as_array().unwrap().len(), 1);
    assert_eq!(parcels_b["received"][0]["sender_username"], "SteveSender");
    assert_eq!(parcels_b["received"][0]["status"], "claimed");

    // 7. Coin-only parcel from the website auto-credits coins immediately & prevents double claim
    let web_coin_send = send(&pool, "POST", "/api/parcels/send", Some(&cookie_a), Some(serde_json::json!({
        "sender_uuid": sender_uuid,
        "recipient_username": "AlexRecip",
        "coins": 120,
        "message": "Web claim coins"
    }))).await?;
    assert_eq!(web_coin_send.status(), StatusCode::CREATED);
    let web_coin_id = body_json(web_coin_send).await?["id"].as_str().unwrap().to_string();

    let recip_coins_after_web: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1")
        .bind(&recip_uuid).fetch_one(&pool).await?;
    assert_eq!(recip_coins_after_web, 370);

    let web_coin_claim = send(&pool, "POST", &format!("/api/parcels/{web_coin_id}/claim"), Some(&cookie_b), None).await?;
    assert_eq!(web_coin_claim.status(), StatusCode::NOT_FOUND);

    // 8. Item parcel without item_bytes returns 409 Conflict; once withdrawn, web claim queues market_tasks delivery
    let unready_item_id: String = sqlx::query_scalar(
        "INSERT INTO mail_parcels (sender_user_id, sender_uuid, sender_username, recipient_uuid, recipient_username, coins, item, quantity, message, status, source)
         VALUES ($1, $2, 'SteveSender', $3, 'AlexRecip', 0, $4, 1, 'Pending item', 'pending', 'inventory')
         RETURNING id::text",
    )
    .bind(user_a_id)
    .bind(&sender_uuid)
    .bind(&recip_uuid)
    .bind(serde_json::json!({"key": "minecraft:diamond_pickaxe", "amount": 1}))
    .fetch_one(&pool)
    .await?;

    let unready_claim = send(&pool, "POST", &format!("/api/parcels/{unready_item_id}/claim"), Some(&cookie_b), None).await?;
    assert_eq!(unready_claim.status(), StatusCode::CONFLICT);
    let still_pending: String = sqlx::query_scalar("SELECT status FROM mail_parcels WHERE id = $1::uuid")
        .bind(&unready_item_id).fetch_one(&pool).await?;
    assert_eq!(still_pending, "pending");

    sqlx::query("UPDATE mail_parcels SET item_bytes = 'c2F2ZWQtaXRlbQ==' WHERE id = $1::uuid")
        .bind(&unready_item_id).execute(&pool).await?;
    let ready_claim = send(&pool, "POST", &format!("/api/parcels/{unready_item_id}/claim"), Some(&cookie_b), None).await?;
    assert_eq!(ready_claim.status(), StatusCode::OK);
    let ready_json = body_json(ready_claim).await?;
    assert_eq!(ready_json["claimed_count"], 1);
    assert_eq!(ready_json["items_queued"], 1);

    let queued_deliveries: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM market_tasks WHERE uuid = $1 AND kind = 'deliver' AND listing_id IS NULL AND item_bytes = 'c2F2ZWQtaXRlbQ=='",
    )
    .bind(&recip_uuid).fetch_one(&pool).await?;
    assert_eq!(queued_deliveries, 1);

    delete_user(&pool, &email_a).await?;
    delete_user(&pool, &email_b).await?;
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn a_staff_parcel_is_packed_exactly_once_and_survives_lost_responses() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let token = test_service_token();
    let uuid = test_uuid(&random_ip());
    let parcel_id: String = sqlx::query_scalar(
        "INSERT INTO mail_parcels (sender_uuid, sender_username, recipient_uuid, recipient_username, coins, item, quantity, message, status, source)
         VALUES ($1, 'Admin', $2, 'AlexRecip', 40, $3, 130, '', 'pending', 'direct') RETURNING id::text",
    )
    .bind(ADMIN_SYSTEM_SENDER_UUID).bind(&uuid)
    .bind(serde_json::json!({"key": "minecraft:cobblestone", "amount": 130}))
    .fetch_one(&pool).await?;
    let call = async |path: &'static str, body: serde_json::Value| {
        post_internal(&pool, path, Some(&token), body, &random_ip()).await
    };

    // A plugin that cannot pack leaves the parcel alone.
    let old = body_json(call("/internal/mail/claim", serde_json::json!({"uuid": uuid})).await?).await?;
    assert_eq!(old, serde_json::json!([]));
    // Asking twice (a lost response) keeps offering it: nothing is claimed yet.
    for _ in 0..2 {
        let offered = body_json(call("/internal/mail/claim", serde_json::json!({"uuid": uuid, "can_pack": true})).await?).await?;
        assert_eq!(offered[0]["delivery"], "pack");
        assert_eq!(offered[0]["item"]["key"], "minecraft:cobblestone");
    }

    let pack = |quantity: i64| serde_json::json!({
        "uuid": uuid, "parcel_id": parcel_id,
        "stacks": [{"item_bytes": "c3RvbmU=", "quantity": quantity, "max_stack": 64}]
    });
    // The plugin may not deliver more than staff sent.
    assert_eq!(call("/internal/mail/pack", pack(131)).await?.status(), StatusCode::CONFLICT);
    let (one, two) = tokio::join!(call("/internal/mail/pack", pack(130)), call("/internal/mail/pack", pack(130)));
    assert_eq!(one?.status(), StatusCode::OK);
    assert_eq!(two?.status(), StatusCode::OK);

    let queued: Vec<i32> = sqlx::query_scalar("SELECT quantity FROM market_tasks WHERE uuid = $1 ORDER BY sequence")
        .bind(&uuid).fetch_all(&pool).await?;
    assert_eq!(queued, vec![64, 64, 2]);
    let coins: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1").bind(&uuid).fetch_one(&pool).await?;
    assert_eq!(coins, 40);
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn concurrent_mail_web_and_game_claim_never_double_credits() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let token = test_service_token();
    let random = random_id();

    let email_a = format!("race_send_{random}@example.com").to_lowercase();
    let login_a = format!("race_send_{random}").to_lowercase();
    register_request(&pool, "RaceSender", &login_a, &email_a, "password12345").await?;

    let email_b = format!("race_recip_{random}@example.com").to_lowercase();
    let login_b = format!("race_recip_{random}").to_lowercase();
    register_request(&pool, "RaceRecip", &login_b, &email_b, "password12345").await?;
    let cookie_b = login_cookie(&pool, &email_b, "password12345").await?;

    let sender_uuid = test_uuid(&random_ip());
    let recip_uuid = test_uuid(&random_ip());
    let user_a_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email_a).fetch_one(&pool).await?;
    let user_b_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email_b).fetch_one(&pool).await?;

    sqlx::query("INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, 'RaceSender'), ($3, $4, 'RaceRecip')")
        .bind(user_a_id).bind(&sender_uuid).bind(user_b_id).bind(&recip_uuid)
        .execute(&pool).await?;
    sqlx::query("INSERT INTO player_stats (uuid, username, coins) VALUES ($1, 'RaceSender', 1000), ($2, 'RaceRecip', 0)")
        .bind(&sender_uuid).bind(&recip_uuid).execute(&pool).await?;

    let parcel_id: String = sqlx::query_scalar(
        "INSERT INTO mail_parcels (sender_user_id, sender_uuid, sender_username, recipient_uuid, recipient_username, coins, item, quantity, message, status, source)
         VALUES ($1, $2, 'RaceSender', $3, 'RaceRecip', 500, NULL, 0, 'Race condition test', 'pending', 'direct')
         RETURNING id::text",
    )
    .bind(user_a_id).bind(&sender_uuid).bind(&recip_uuid)
    .fetch_one(&pool).await?;

    let claim_url = format!("/api/parcels/{parcel_id}/claim");
    let ip = random_ip();
    let (web_res, game_res) = tokio::join!(
        send(&pool, "POST", &claim_url, Some(&cookie_b), None),
        post_internal(&pool, "/internal/mail/claim", Some(&token), serde_json::json!({"uuid": recip_uuid}), &ip),
    );
    let web_res = web_res?;
    let game_res = game_res?;

    assert_eq!(game_res.status(), StatusCode::OK);
    let game_claimed_len = body_json(game_res).await?.as_array().unwrap().len();
    let web_status = web_res.status();
    assert!(
        (web_status == StatusCode::OK && game_claimed_len == 0)
            || (web_status == StatusCode::NOT_FOUND && game_claimed_len == 1),
        "exactly one claim path may win: web={web_status}, game_len={game_claimed_len}"
    );

    let recip_coins: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid = $1")
        .bind(&recip_uuid).fetch_one(&pool).await?;
    assert_eq!(recip_coins, 500, "recipient balance must equal single parcel credit");

    let status: String = sqlx::query_scalar("SELECT status FROM mail_parcels WHERE id = $1::uuid")
        .bind(&parcel_id).fetch_one(&pool).await?;
    assert_eq!(status, "claimed");

    delete_user(&pool, &email_a).await?;
    delete_user(&pool, &email_b).await?;
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn territory_defense_alerts_low_fuel_and_breach() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let token = test_service_token();
    let random = random_id();

    let email = format!("defender_{random}@example.com").to_lowercase();
    let login = format!("defender_{random}").to_lowercase();
    register_request(&pool, "DefenderUser", &login, &email, "password12345").await?;
    let cookie = login_cookie(&pool, &email, "password12345").await?;

    let player_uuid = test_uuid(&random_ip());
    let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email).fetch_one(&pool).await?;
    sqlx::query("INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, 'BaseOwner')")
        .bind(user_id).bind(&player_uuid).execute(&pool).await?;
    sqlx::query("INSERT INTO economy_players (uuid) VALUES ($1)").bind(&player_uuid).execute(&pool).await?;

    // 1. Initial check has no alerts
    let alerts_res = send(&pool, "GET", "/api/territory/alerts", Some(&cookie), None).await?;
    assert_eq!(alerts_res.status(), StatusCode::OK);
    assert_eq!(body_json(alerts_res).await?.as_array().unwrap().len(), 0);

    // 2. Add private block with 1 hour of fuel (3600 seconds <= 7200 -> LOW FUEL ALERT)
    sqlx::query(
        "INSERT INTO private_blocks (uuid, block_index, world, x, y, z, placed, radius, fuel_seconds, fuel_tier)
         VALUES ($1, 1, 'world', 100, 64, -200, true, 16, 3600, 1)"
    )
    .bind(&player_uuid)
    .execute(&pool)
    .await?;

    // Check alerts -> should contain automated low fuel warning
    let alerts_res2 = send(&pool, "GET", "/api/territory/alerts", Some(&cookie), None).await?;
    let al_json2 = body_json(alerts_res2).await?;
    let al_arr2 = al_json2.as_array().unwrap();
    assert_eq!(al_arr2.len(), 1);
    assert_eq!(al_arr2[0]["kind"], "fuel_low");
    assert_eq!(al_arr2[0]["block_index"], 1);
    assert_eq!(al_arr2[0]["fuel_seconds"], 3600);

    // 3. Breach charge detonated on base -> plugin reports territory alert
    let breach_alert_req = serde_json::json!({
        "uuid": player_uuid,
        "kind": "breach",
        "title": "Base Breached!",
        "message": "Your base at (100, 64, -200) was breached by RaiderSteve! Containers are vulnerable for 5 minutes!",
        "block_index": 1,
        "world": "world",
        "x": 100,
        "y": 64,
        "z": -200,
        "actor": "RaiderSteve"
    });

    let breach_res = post_internal(&pool, "/internal/territory/alert", Some(&token), breach_alert_req, &random_ip()).await?;
    assert_eq!(breach_res.status(), StatusCode::OK);

    // 4. Web query now returns both fuel_low and breach alerts
    let alerts_res3 = send(&pool, "GET", "/api/territory/alerts", Some(&cookie), None).await?;
    let al_json3 = body_json(alerts_res3).await?;
    let al_arr3 = al_json3.as_array().unwrap();
    assert_eq!(al_arr3.len(), 2);
    assert!(al_arr3.iter().any(|a| a["kind"] == "fuel_low"));
    assert!(al_arr3.iter().any(|a| a["kind"] == "breach" && a["actor"] == "RaiderSteve"));

    // 5. Mark every stored alert read: a dismissal survives a reload, so the
    //    breach alert must not come back. The live low-fuel warning is derived
    //    from the block's remaining fuel, not stored, and stays visible.
    let read_res = send(&pool, "POST", "/api/territory/alerts/read", Some(&cookie), Some(serde_json::json!({}))).await?;
    assert_eq!(read_res.status(), StatusCode::OK);
    let after_read = body_json(send(&pool, "GET", "/api/territory/alerts", Some(&cookie), None).await?).await?;
    let after_read = after_read.as_array().unwrap();
    assert_eq!(after_read.len(), 1);
    assert_eq!(after_read[0]["kind"], "fuel_low");

    // 6. A later breach is a new alert and has to be shown even though the
    //    previous one was dismissed.
    let second_breach = post_internal(&pool, "/internal/territory/alert", Some(&token), serde_json::json!({
        "uuid": player_uuid,
        "kind": "breach",
        "title": "Base Breached!",
        "message": "Your base at (100, 64, -200) was breached again by RaiderSteve!",
        "block_index": 1,
        "world": "world",
        "x": 100,
        "y": 64,
        "z": -200
    }), &random_ip()).await?;
    assert_eq!(second_breach.status(), StatusCode::OK);
    let with_second = body_json(send(&pool, "GET", "/api/territory/alerts", Some(&cookie), None).await?).await?;
    let with_second = with_second.as_array().unwrap();
    assert_eq!(with_second.len(), 2);
    let breach_id = with_second
        .iter()
        .find(|alert| alert["kind"] == "breach")
        .and_then(|alert| alert["id"].as_str())
        .expect("the breach alert carries its id")
        .to_string();

    // 7. Dismissing one alert marks only that alert read.
    let one_res = send(&pool, "POST", "/api/territory/alerts/read", Some(&cookie), Some(serde_json::json!({ "id": breach_id }))).await?;
    assert_eq!(one_res.status(), StatusCode::OK);
    let after_one = body_json(send(&pool, "GET", "/api/territory/alerts", Some(&cookie), None).await?).await?;
    let after_one = after_one.as_array().unwrap();
    assert_eq!(after_one.len(), 1);
    assert_eq!(after_one[0]["kind"], "fuel_low");

    // An id that belongs to no stored alert is an idempotent no-op (dynamic
    // low-fuel alerts are dismissed on the client and never stored).
    let unknown_res = send(&pool, "POST", "/api/territory/alerts/read", Some(&cookie), Some(serde_json::json!({ "id": "fuel-not-a-stored-alert" }))).await?;
    assert_eq!(unknown_res.status(), StatusCode::OK);

    sqlx::query("DELETE FROM territory_alerts WHERE uuid = $1").bind(&player_uuid).execute(&pool).await?;
    delete_user(&pool, &email).await?;
    drop_budget_pool(admin, pool, schema).await
}

#[test]
fn account_mail_templates_localize_subject_and_html() {
    let (sub_ru, txt_ru, html_ru) = mail_registration("ru", "654321");
    assert!(sub_ru.contains("Код подтверждения"));
    assert!(txt_ru.contains("654321"));
    assert!(html_ru.contains("<html lang=\"ru\">"));

    let (sub_en, txt_en, html_en) = mail_registration("en", "654321");
    assert_eq!(sub_en, "Oasis Aero - Registration verification code");
    assert!(txt_en.contains("654321"));
    assert!(html_en.contains("<html lang=\"en\">"));

    let (rec_ru, _, rec_html_ru) = mail_recovery("ru", "112233");
    assert!(rec_ru.contains("восстановления"));
    assert!(rec_html_ru.contains("<html lang=\"ru\">"));

    let (pw_ru, _, _) = mail_password_changed("ru");
    assert!(pw_ru.contains("изменён"));

    let (em_ru, em_txt_ru, _) = mail_email_confirm("ru", "https://oasisaero.ru/test");
    assert!(em_ru.contains("Подтвердите"));
    assert!(em_txt_ru.contains("https://oasisaero.ru/test"));

    let (notice_ru, _, _) = mail_email_change_notice("ru");
    assert!(notice_ru.contains("смену почты"));
}

#[tokio::test]
async fn admin_mail_is_limited_and_a_cancelled_player_parcel_goes_back() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let (admin_id, cookie, _) = staff_test_user(&pool, "MailAdmin", "admin").await?;
    let (player_id, _, player) = staff_test_user(&pool, "MailPlayer", "player").await?;
    let mail = |body: serde_json::Value| {
        let (pool, cookie) = (pool.clone(), cookie.clone());
        async move { send(&pool, "POST", "/api/admin/mail/send", Some(&cookie), Some(body)).await.map(|r| r.status()) }
    };
    let to_player = |coins: i64| serde_json::json!({ "recipient_uuid": player, "coins": coins });
    assert_eq!(mail(serde_json::json!({ "broadcast_all": true, "coins": 1 })).await?, StatusCode::FORBIDDEN);
    assert_eq!(mail(to_player(10_001)).await?, StatusCode::FORBIDDEN);
    for _ in 0..5 {
        assert_eq!(mail(to_player(10_000)).await?, StatusCode::OK);
    }
    assert_eq!(mail(to_player(1)).await?, StatusCode::TOO_MANY_REQUESTS);
    elevate_test_cookie(&cookie).await;
    assert_eq!(mail(to_player(1_000_000)).await?, StatusCode::OK);

    // Cancelling a staff parcel destroys it; a player's own coins return to the player.
    let cancel = |id: String| {
        let (pool, cookie) = (pool.clone(), cookie.clone());
        async move {
            body_json(send(&pool, "POST", &format!("/api/admin/mail/parcels/{id}/cancel"), Some(&cookie), Some(serde_json::json!({}))).await?).await
        }
    };
    let staff_parcel: String = sqlx::query_scalar("SELECT id::text FROM mail_parcels WHERE sender_user_id = $1 LIMIT 1")
        .bind(admin_id).fetch_one(&pool).await?;
    assert_eq!(cancel(staff_parcel).await?["returned"], false);
    let own: String = sqlx::query_scalar(
        "INSERT INTO mail_parcels (sender_user_id, sender_uuid, sender_username, recipient_uuid, recipient_username, coins, quantity, status, source)
         VALUES ($1, $2, 'MailPlayer', $3, 'MailAdmin', 70, 0, 'pending', 'direct') RETURNING id::text",
    )
    .bind(player_id).bind(&player).bind(test_uuid("mailadmin@example.com")).fetch_one(&pool).await?;
    assert_eq!(cancel(own).await?["returned"], true);
    let waiting: i64 = sqlx::query_scalar("SELECT COALESCE(sum(coins), 0)::bigint FROM mail_parcels WHERE recipient_uuid = $1 AND status = 'pending' AND coins = 70")
        .bind(&player).fetch_one(&pool).await?;
    assert_eq!(waiting, 70);
    drop_budget_pool(admin, pool, schema).await
}

#[test]
fn admin_mail_payload_supports_unbounded_quantities_and_multi_item_parcels() {
    let single = AdminMailItemSpec {
        key: "minecraft:diamond".to_string(),
        amount: 256,
        display_name: None,
        enchantments: std::collections::HashMap::new(),
    };
    let (qty, json, count) = build_admin_mail_parcel_payload(Some(single), Vec::new()).unwrap();
    assert_eq!(qty, 256);
    assert_eq!(count, 1);
    assert_eq!(json.as_ref().unwrap().get("amount").and_then(|v| v.as_i64()), Some(256));
    assert!(json.as_ref().unwrap().get("items").is_none());

    let multi = vec![
        AdminMailItemSpec {
            key: "minecraft:diamond".to_string(),
            amount: 128,
            display_name: Some("Bonus".to_string()),
            enchantments: std::collections::HashMap::new(),
        },
        AdminMailItemSpec {
            key: "minecraft:ender_pearl".to_string(),
            amount: 32,
            display_name: None,
            enchantments: std::collections::HashMap::new(),
        },
    ];
    let (mqty, mjson, mcount) = build_admin_mail_parcel_payload(None, multi).unwrap();
    assert_eq!(mqty, 160);
    assert_eq!(mcount, 2);
    let root = mjson.unwrap();
    assert_eq!(root.get("key").and_then(|v| v.as_str()), Some("minecraft:diamond"));
    assert_eq!(root.get("items").and_then(|v| v.as_array()).map(|a| a.len()), Some(2));

    let too_many: Vec<AdminMailItemSpec> = (0..28)
        .map(|_| AdminMailItemSpec {
            key: "minecraft:stone".to_string(),
            amount: 1,
            display_name: None,
            enchantments: std::collections::HashMap::new(),
        })
        .collect();
    assert_eq!(
        build_admin_mail_parcel_payload(None, too_many).unwrap_err(),
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn csrf_origin_middleware_blocks_cross_origin_and_allows_same_origin() {
    use axum::body::Body;
    use tower::ServiceExt;

    let router = Router::new()
        .route("/api/logout", post(|| async { StatusCode::OK }))
        .layer(middleware::from_fn(enforce_csrf_origin));

    // Cross-origin subdomain should be rejected
    let req = axum::http::Request::builder()
        .method("POST")
        .uri("/api/logout")
        .header(header::HOST, "oasisaero.ru")
        .header(header::ORIGIN, "https://evil.oasisaero.ru")
        .body(Body::empty())
        .unwrap();
    let res = router.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // Sec-Fetch-Site: cross-site should be rejected
    let req = axum::http::Request::builder()
        .method("POST")
        .uri("/api/logout")
        .header(header::HOST, "oasisaero.ru")
        .header("sec-fetch-site", "cross-site")
        .body(Body::empty())
        .unwrap();
    let res = router.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // Matching Origin should be allowed
    let req = axum::http::Request::builder()
        .method("POST")
        .uri("/api/logout")
        .header(header::HOST, "oasisaero.ru")
        .header(header::ORIGIN, "https://oasisaero.ru")
        .body(Body::empty())
        .unwrap();
    let res = router.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // No Origin / Sec-Fetch-Site (non-browser/tests) should be allowed
    let req = axum::http::Request::builder()
        .method("POST")
        .uri("/api/logout")
        .header(header::HOST, "oasisaero.ru")
        .body(Body::empty())
        .unwrap();
    let res = router.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}
