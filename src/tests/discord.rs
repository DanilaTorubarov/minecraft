use super::*;

#[tokio::test]
async fn a_mute_also_silences_the_discord_and_telegram_bridges() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let (email, cookie, uuid) = paid_player(&pool, 100).await?;
    let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email=$1").bind(&email).fetch_one(&pool).await?;
    sqlx::query("INSERT INTO discord_accounts(user_id,discord_id,discord_username) VALUES($1,'777001','muted')").bind(user_id).execute(&pool).await?;
    sqlx::query("INSERT INTO telegram_accounts(user_id,telegram_id,telegram_username) VALUES($1,777002,'muted')").bind(user_id).execute(&pool).await?;
    let relay = async || -> Result<[StatusCode; 2], Box<dyn std::error::Error>> {
        let token = test_service_token();
        let discord = post_internal(&pool, "/internal/discord/chat/send", Some(&token), serde_json::json!({
            "discord_id":"777001","discord_username":"muted","discord_message_id":"1","text":"hello"}), &random_ip()).await?;
        let telegram = post_internal(&pool, "/internal/telegram/chat/send", Some(&token), serde_json::json!({
            "telegram_id":777002,"telegram_username":"muted","telegram_message_id":"1","text":"hello"}), &random_ip()).await?;
        Ok([discord.status(), telegram.status()])
    };
    assert_eq!(relay().await?, [StatusCode::CREATED; 2]);

    sqlx::query("INSERT INTO player_mutes(uuid,username,reason,active) VALUES($1,'MutedPlayer','test',true)").bind(&uuid).execute(&pool).await?;
    assert_eq!(relay().await?, [StatusCode::FORBIDDEN; 2]);
    // Nor can the player shake the mute off by unlinking.
    for path in [format!("/api/link/{uuid}"), "/api/discord/link".to_owned(), "/api/telegram/link".to_owned()] {
        assert_eq!(send(&pool, "DELETE", &path, Some(&cookie), None).await?.status(), StatusCode::FORBIDDEN, "{path}");
    }
    sqlx::query("UPDATE player_mutes SET active=false WHERE uuid=$1").bind(&uuid).execute(&pool).await?;
    assert_eq!(relay().await?, [StatusCode::CREATED; 2]);
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn a_discord_link_cannot_be_finished_in_another_session() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let (attacker, _, _) = staff_test_user(&pool, "LinkSender", "player").await?;
    let (_, victim_cookie, _) = staff_test_user(&pool, "LinkVictim", "player").await?;
    for cookie in [Some(victim_cookie.as_str()), None] {
        sqlx::query("INSERT INTO discord_oauth_states (state_hash, user_id, expires_at) VALUES ($1, $2, now() + interval '5 minutes')")
            .bind(hash_token("state-value")).bind(attacker).execute(&pool).await?;
        let response = get_with_cookie(&pool, "/api/discord/oauth/callback?code=abc&state=state-value", cookie).await?;
        assert_eq!(response.headers()[header::LOCATION], "/cabinet?discord=error");
    }
    assert_eq!(events_named(&pool, "discord_link_refused").await?.len(), 2);
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn direct_messages_sync_to_discord_and_accept_discord_replies() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let token = test_service_token();
    let (_uid_a, cookie_a, _) = staff_test_user(&pool, "DmSender", "player").await?;
    let (uid_b, cookie_b, _) = staff_test_user(&pool, "DmRecipient", "player").await?;

    // Link recipient B to Discord
    sqlx::query("INSERT INTO discord_accounts(user_id, discord_id, discord_username) VALUES($1, '888901', 'DmRecipientDC')")
        .bind(uid_b)
        .execute(&pool)
        .await?;

    // User A opens a DM conversation with User B and sends a message
    let create_res = send(&pool, "POST", "/api/chat/conversations", Some(&cookie_a), Some(serde_json::json!({
        "kind": "dm",
        "user_ids": [uid_b]
    }))).await?;
    assert_eq!(create_res.status(), StatusCode::CREATED);
    let conv = body_json(create_res).await?;
    let conv_id = conv["id"].as_str().expect("conversation id").to_string();

    let send_res = send(&pool, "POST", &format!("/api/chat/conversations/{conv_id}/messages"), Some(&cookie_a), Some(serde_json::json!({
        "text": "Привет в ЛС!"
    }))).await?;
    assert_eq!(send_res.status(), StatusCode::CREATED);

    // 1. Discord pending notifications includes the DM for recipient B
    let pending = body_json(get_internal(&pool, "/internal/discord/notifications/pending", Some(&token), "127.0.0.1").await?).await?;
    let items = pending["notifications"].as_array().expect("notifications array");
    let dm_item = items.iter().find(|n| n["kind"] == "dm" && n["discord_id"] == "888901").expect("dm notification");
    assert_eq!(dm_item["conversation_id"], conv_id);
    assert!(dm_item["message"].as_str().unwrap().contains("Привет в ЛС!"));
    let dedupe_key = dm_item["dedupe_key"].as_str().unwrap().to_string();

    // 2. Acking removes it from pending
    let ack = post_internal(&pool, "/internal/discord/notifications/ack", Some(&token), serde_json::json!({
        "dedupe_keys": [dedupe_key]
    }), "127.0.0.1").await?;
    assert_eq!(ack.status(), StatusCode::NO_CONTENT);
    let pending2 = body_json(get_internal(&pool, "/internal/discord/notifications/pending", Some(&token), "127.0.0.1").await?).await?;
    assert!(pending2["notifications"].as_array().unwrap().is_empty());

    // 3. Recipient B replies from Discord -> stored as source='discord' and visible to A & B
    let reply = post_internal(&pool, "/internal/discord/dm/reply", Some(&token), serde_json::json!({
        "discord_id": "888901",
        "conversation_id": conv_id,
        "text": "Ответ из Discord!"
    }), "127.0.0.1").await?;
    assert_eq!(reply.status(), StatusCode::CREATED);

    let msgs = body_json(get_with_cookie(&pool, &format!("/api/chat/conversations/{conv_id}/messages"), Some(&cookie_a)).await?).await?;
    let arr = msgs.as_array().expect("messages array");
    assert_eq!(arr.len(), 2);
    assert_eq!(arr[1]["source"], "discord");
    assert_eq!(arr[1]["text"], "Ответ из Discord!");

    // 4. Discord reply does not echo back into Discord pending notifications
    let pending3 = body_json(get_internal(&pool, "/internal/discord/notifications/pending", Some(&token), "127.0.0.1").await?).await?;
    assert!(pending3["notifications"].as_array().unwrap().is_empty());

    let _ = cookie_b;
    drop_budget_pool(admin, pool, schema).await
}
