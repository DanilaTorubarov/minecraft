use super::*;

#[tokio::test]
async fn link_start_returns_a_short_lived_code() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let response = send(&pool, "POST", "/api/link/start", Some(&cookie), None).await?;
    let status = response.status();
    let body = body_json(response).await?;
    delete_user(&pool, &email).await?;
    assert_eq!(status, StatusCode::OK);
    let code = body["code"].as_str().unwrap_or_default();
    assert_eq!(code.len(), LINK_CODE_LENGTH);
    assert!(code.bytes().all(|byte| LINK_CODE_ALPHABET.contains(&byte)));
    let expires_in = body["expires_in"].as_i64().unwrap_or_default();
    assert!(expires_in > 0 && expires_in <= link_code_ttl_seconds());
    Ok(())
}

#[tokio::test]
async fn presence_returns_live_statuses_and_in_game_detection() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let code = start_code(&pool, &cookie).await?;
    let uuid = test_uuid(&email);
    claim(&pool, &code, &uuid, "PresenceSteve").await?;

    // 1. Initial presence without game report: user is online on web, account is offline
    let res1 = get_with_cookie(&pool, "/api/presence", Some(&cookie)).await?;
    assert_eq!(res1.status(), StatusCode::OK);
    let json1 = body_json(res1).await?;
    assert_eq!(json1["user_status"], "online_web");
    assert_eq!(json1["in_game"], false);
    let accs1 = json1["accounts"].as_array().expect("accounts array");
    assert_eq!(accs1.len(), 1);
    assert_eq!(accs1[0]["status"], "offline");
    assert_eq!(accs1[0]["status_label"], "Offline");

    // 2. Report server online player with sleeping status
    {
        let mut admin_state = GLOBAL_ADMIN_STATE.write().await;
        admin_state.online_players = vec![AdminOnlinePlayerDto {
            uuid: uuid.clone(),
            username: "PresenceSteve".to_string(),
            ping: Some(25),
            world: Some("world".to_string()),
            x: Some(100),
            y: Some(64),
            z: Some(200),
            is_muted: false,
            is_sleeping: true,
            status: Some("sleeping".to_string()),
            is_vanished: false,
            is_staff_char: false,
        }];
    }

    // 3. User presence now reflects sleeping in bed, and in_game is true
    let res2 = get_with_cookie(&pool, "/api/presence", Some(&cookie)).await?;
    assert_eq!(res2.status(), StatusCode::OK);
    let json2 = body_json(res2).await?;
    assert_eq!(json2["user_status"], "sleeping");
    assert_eq!(json2["in_game"], true);
    assert_eq!(json2["in_game_account"]["status"], "sleeping");
    assert_eq!(json2["in_game_account"]["is_sleeping"], true);
    let accs2 = json2["accounts"].as_array().expect("accounts array");
    assert_eq!(accs2[0]["status"], "sleeping");
    assert_eq!(accs2[0]["status_label"], "Sleeping in Bed");

    // 4. Presence lookup by UUID returns matching live status
    let lookup_res = send(
        &pool,
        "POST",
        "/api/presence/lookup",
        Some(&cookie),
        Some(serde_json::json!({ "uuids": [uuid] })),
    )
    .await?;
    assert_eq!(lookup_res.status(), StatusCode::OK);
    let lookup_json = body_json(lookup_res).await?;
    let lookup_arr = lookup_json.as_array().expect("lookup array");
    assert_eq!(lookup_arr.len(), 1);
    assert_eq!(lookup_arr[0]["status"], "sleeping");

    // Cleanup
    {
        let mut admin_state = GLOBAL_ADMIN_STATE.write().await;
        admin_state.online_players.clear();
    }
    delete_user(&pool, &email).await?;
    Ok(())
}

/// Other tests run beside this one and announce public topics, so only what this
/// user must, or must never, hear is looked at.
#[tokio::test]
async fn live_updates_reach_only_the_people_concerned() -> TestResult {
    let pool = connect().await?;
    assert_eq!(get_with_cookie(&pool, "/api/live", None).await?.status(), StatusCode::UNAUTHORIZED);
    let mut people = Vec::new();
    for _ in 0..3 {
        let name = format!("live_{}", random_id()).to_lowercase();
        let email = format!("{name}@example.com");
        register_request(&pool, "Live", &name, &email, "a-long-test-password").await?;
        let login = post_json_response(&pool, "/api/login",
            serde_json::json!({ "email": email, "password": "a-long-test-password" })).await?;
        let cookie = session_cookie_from(&login).ok_or("no session")?;
        let id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email).fetch_one(&pool).await?;
        let stream = get_with_cookie(&pool, "/api/live", Some(&cookie)).await?;
        assert_eq!(stream.status(), StatusCode::OK);
        assert_eq!(stream.headers()[header::CONTENT_TYPE], "text/event-stream");
        let mut body = stream.into_body();
        assert!(next_live(&mut body).await?.contains("event: ready"));
        people.push((email, id, cookie, body));
    }
    let (friend, stranger) = (people[1].1, 2);

    // Refused: nothing changed, so nobody is told.
    let refused = send(&pool, "POST", "/api/chat/conversations", Some(&people[0].2),
        Some(serde_json::json!({ "kind": "nonsense", "user_ids": [friend] }))).await?;
    assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
    live::note("chat", Audience::User(friend));
    let first = loop {
        let heard = next_live(&mut people[1].3).await?;
        if heard.contains("chat") || heard.contains("conversations") { break heard; }
    };
    assert!(!first.contains("conversations"), "{first}");

    let sent = send(&pool, "POST", "/api/chat/conversations", Some(&people[0].2),
        Some(serde_json::json!({ "kind": "dm", "user_ids": [friend] }))).await?;
    assert!(sent.status().is_success());
    for person in 0..2 {
        while !next_live(&mut people[person].3).await?.contains("conversations") {}
    }
    // Heard nothing private by the time a later signal arrives.
    live::note("skin", Audience::User(people[stranger].1));
    loop {
        let heard = next_live(&mut people[stranger].3).await?;
        assert!(!heard.contains("conversations"), "{heard}");
        if heard.contains("skin") { break; }
    }
    for (email, ..) in &people {
        sqlx::query("DELETE FROM users WHERE email = $1").bind(email).execute(&pool).await?;
    }
    Ok(())
}

#[test]
fn web_chat_antispam_enforces_cooldown_and_escalating_burst_mute() {
    let user_id = -900_123i64;
    {
        let mut guard = WEB_CHAT_ANTISPAM.lock().unwrap_or_else(|e| e.into_inner());
        guard.remove(&user_id);
    }
    assert_eq!(check_web_chat_antispam(user_id), Ok(()));
    assert_eq!(
        check_web_chat_antispam(user_id),
        Err(StatusCode::TOO_MANY_REQUESTS)
    );
    for _ in 0..3 {
        assert_eq!(
            check_web_chat_antispam(user_id),
            Err(StatusCode::TOO_MANY_REQUESTS)
        );
    }
    {
        let mut guard = WEB_CHAT_ANTISPAM.lock().unwrap_or_else(|e| e.into_inner());
        let state = guard.get(&user_id).expect("spam state recorded");
        assert_eq!(state.strikes, 1);
        assert!(state.muted_until_ms > 0);
        guard.remove(&user_id);
    }
}

#[tokio::test]
async fn chat_integration_bidirectional_sync() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let token = test_service_token();
    let random = random_id();

    // 1. Unauthenticated send rejected
    let unauth = send(&pool, "POST", "/api/chat/messages", None, Some(serde_json::json!({
        "text": "Hello"
    }))).await?;
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    // 2. Register user & login
    let email = format!("chatter_{random}@example.com").to_lowercase();
    let login = format!("chatter_{random}").to_lowercase();
    register_request(&pool, "ChatterBox", &login, &email, "password12345").await?;
    let cookie = login_cookie(&pool, &email, "password12345").await?;

    // 3. Validation: empty text & over-length text
    let empty_msg = send(&pool, "POST", "/api/chat/messages", Some(&cookie), Some(serde_json::json!({
        "text": "   "
    }))).await?;
    assert_eq!(empty_msg.status(), StatusCode::BAD_REQUEST);

    let long_text = "a".repeat(257);
    let long_msg = send(&pool, "POST", "/api/chat/messages", Some(&cookie), Some(serde_json::json!({
        "text": long_text
    }))).await?;
    assert_eq!(long_msg.status(), StatusCode::BAD_REQUEST);

    // 4. Send valid message from web
    let send_res = send(&pool, "POST", "/api/chat/messages", Some(&cookie), Some(serde_json::json!({
        "text": "Greetings from the web panel!"
    }))).await?;
    assert_eq!(send_res.status(), StatusCode::CREATED);
    let sent_json = body_json(send_res).await?;
    let web_msg_id = sent_json["id"].as_i64().expect("id");
    assert_eq!(sent_json["sender_name"], "ChatterBox");
    assert_eq!(sent_json["text"], "Greetings from the web panel!");
    assert_eq!(sent_json["source"], "web");

    // 5. Query messages via GET /api/chat/messages
    let get_res = send(&pool, "GET", "/api/chat/messages", None, None).await?;
    assert_eq!(get_res.status(), StatusCode::OK);
    let msgs = body_json(get_res).await?;
    let msg_arr = msgs.as_array().expect("array");
    assert_eq!(msg_arr.len(), 1);
    assert_eq!(msg_arr[0]["id"], web_msg_id);

    // 6. LinkBridge syncs: reports in-game chat and receives outgoing web message
    let player_uuid = test_uuid(&random_ip());
    let sync_req = serde_json::json!({
        "incoming": [
            {
                "sender_name": "SteveMiner",
                "uuid": player_uuid,
                "text": "Hello website from in-game!"
            }
        ]
    });

    let sync_res = post_internal(&pool, "/internal/chat/sync", Some(&token), sync_req, &random_ip()).await?;
    assert_eq!(sync_res.status(), StatusCode::OK);
    let sync_json = body_json(sync_res).await?;
    let outgoing = sync_json["outgoing"].as_array().expect("outgoing array");
    assert_eq!(outgoing.len(), 1);
    assert_eq!(outgoing[0]["id"], web_msg_id);
    assert_eq!(outgoing[0]["sender_name"], "ChatterBox");
    assert_eq!(outgoing[0]["text"], "Greetings from the web panel!");

    // 7. Subsequent sync returns no more outgoing (already marked broadcasted)
    let sync_res2 = post_internal(&pool, "/internal/chat/sync", Some(&token), serde_json::json!({"incoming": []}), &random_ip()).await?;
    let sync_json2 = body_json(sync_res2).await?;
    assert_eq!(sync_json2["outgoing"].as_array().unwrap().len(), 0);

    // 8. GET /api/chat/messages returns both web and game messages in order
    let get_res2 = send(&pool, "GET", "/api/chat/messages", None, None).await?;
    let msgs2 = body_json(get_res2).await?;
    let arr2 = msgs2.as_array().expect("array");
    assert_eq!(arr2.len(), 2);
    assert_eq!(arr2[0]["source"], "web");
    assert_eq!(arr2[1]["source"], "game");
    assert_eq!(arr2[1]["sender_name"], "SteveMiner");
    assert_eq!(arr2[1]["text"], "Hello website from in-game!");

    // 9. since_id filter returns only newer messages
    let since_res = send(&pool, "GET", &format!("/api/chat/messages?since_id={web_msg_id}"), None, None).await?;
    let since_json = body_json(since_res).await?;
    let since_arr = since_json.as_array().expect("array");
    assert_eq!(since_arr.len(), 1);
    assert_eq!(since_arr[0]["sender_name"], "SteveMiner");

    delete_user(&pool, &email).await?;
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn relayed_chat_names_carry_no_second_source_label() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let token = test_service_token();
    for bot in ["discord", "telegram"] {
        send_service_get(&pool, &format!("/internal/{bot}/chat/poll"), &token).await?;
    }
    for (path, body) in [
        ("/internal/discord/chat/send", serde_json::json!({
            "discord_id": "881", "discord_username": "from_ds", "discord_message_id": "1", "text": "hi"})),
        ("/internal/telegram/chat/send", serde_json::json!({
            "telegram_id": 882, "telegram_username": "from_tg", "telegram_message_id": "1", "text": "hi"})),
    ] {
        assert_eq!(post_internal(&pool, path, Some(&token), body, &random_ip()).await?.status(), StatusCode::CREATED);
    }
    sqlx::query("UPDATE chat_messages SET created_at = now() - interval '1 minute'").execute(&pool).await?;
    for (bot, source, name) in [("discord", "telegram", "from_tg"), ("telegram", "discord", "from_ds")] {
        let polled = send_service_get(&pool, &format!("/internal/{bot}/chat/poll"), &token).await?;
        assert_eq!(polled["messages"].as_array().unwrap().len(), 1, "{bot}");
        assert_eq!(polled["messages"][0]["source"], source);
        assert_eq!(polled["messages"][0]["sender_name"], name);
    }
    // A player's own name is never touched, whatever it looks like.
    assert_eq!(relayed_sender_name("game", "[TG] name".to_owned()), "[TG] name");
    assert_eq!(relayed_sender_name("discord", "[Discord] ".to_owned()), "[Discord] ");
    drop_budget_pool(admin, pool, schema).await
}
