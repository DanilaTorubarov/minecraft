use super::*;

#[tokio::test]
async fn private_blocks_and_mine_expedition_workflow() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let uuid = test_uuid(&random_ip());
    budget_identity(&pool, &uuid).await?;
    sqlx::query("UPDATE player_stats SET coins=400000 WHERE uuid=$1")
        .bind(&uuid)
        .execute(&pool)
        .await?;
    let token = test_service_token();
    let ip = random_ip();

    let buy1_body = serde_json::json!({"uuid": uuid, "username": "MinerPro"});
    let res1 = post_internal(&pool, "/internal/private/buy", Some(&token), buy1_body.clone(), &ip).await?;
    assert_eq!(res1.status(), StatusCode::OK);
    let b1 = body_json(res1).await?;
    assert_eq!(b1["block_index"], 1);
    assert_eq!(b1["price"], 400);
    assert_eq!(coins_of(&pool, &uuid).await?, 399600);

    let res2 = post_internal(&pool, "/internal/private/buy", Some(&token), buy1_body.clone(), &ip).await?;
    assert_eq!(res2.status(), StatusCode::OK);
    let b2 = body_json(res2).await?;
    assert_eq!(b2["block_index"], 2);
    assert_eq!(b2["price"], 12000);
    assert_eq!(coins_of(&pool, &uuid).await?, 387600);

    let res3 = post_internal(&pool, "/internal/private/buy", Some(&token), buy1_body.clone(), &ip).await?;
    assert_eq!(res3.status(), StatusCode::OK);
    let b3 = body_json(res3).await?;
    assert_eq!(b3["block_index"], 3);
    assert_eq!(b3["price"], 30000);
    assert_eq!(coins_of(&pool, &uuid).await?, 357600);

    let res4 = post_internal(&pool, "/internal/private/buy", Some(&token), buy1_body.clone(), &ip).await?;
    assert_eq!(res4.status(), StatusCode::CONFLICT);

    let list_res = get_internal(&pool, &format!("/internal/private/list?uuid={uuid}"), Some(&token), &ip).await?;
    assert_eq!(list_res.status(), StatusCode::OK);
    let list = body_json(list_res).await?;
    assert_eq!(list.as_array().unwrap().len(), 3);

    let sync_body = serde_json::json!({
        "uuid": uuid,
        "block_index": 1,
        "world": "world",
        "x": 100,
        "y": 64,
        "z": 200,
        "placed": true,
        "radius": 48,
        "fuel_seconds": 21600,
        "fuel_tier": 4,
        "members": [test_uuid(&random_ip())]
    });
    let sync_res = post_internal(&pool, "/internal/private/sync", Some(&token), sync_body, &ip).await?;
    assert_eq!(sync_res.status(), StatusCode::OK);

    let list_res2 = get_internal(&pool, &format!("/internal/private/list?uuid={uuid}"), Some(&token), &ip).await?;
    let list2 = body_json(list_res2).await?;
    assert_eq!(list2[0]["size"], 96);
    assert_eq!(list2[0]["fuel_tier"], 4);
    assert_eq!(list2[0]["fuel_seconds"], 21600);

    let list_all_res = get_internal(&pool, "/internal/private/list", Some(&token), &ip).await?;
    let list_all = body_json(list_all_res).await?;
    assert_eq!(list_all.as_array().unwrap().len(), 1);
    assert_eq!(list_all[0]["placed"], true);

    // Teleport to placed & fueled private block 1
    let tp_res = post_internal(&pool, "/internal/private/teleport", Some(&token), serde_json::json!({
        "uuid": uuid, "username": "MinerPro", "block_index": 1
    }), &ip).await?;
    assert_eq!(tp_res.status(), StatusCode::OK);
    let tp_json = body_json(tp_res).await?;
    assert_eq!(tp_json["block_index"], 1);
    assert_eq!(tp_json["world"], "world");
    assert_eq!(tp_json["x"], 100);
    assert_eq!(tp_json["y"], 64);
    assert_eq!(tp_json["z"], 200);
    assert_eq!(tp_json["price"], 25);

    // Teleport to unplaced private block 2 fails with BAD_REQUEST
    let tp_unplaced = post_internal(&pool, "/internal/private/teleport", Some(&token), serde_json::json!({
        "uuid": uuid, "username": "MinerPro", "block_index": 2
    }), &ip).await?;
    assert_eq!(tp_unplaced.status(), StatusCode::BAD_REQUEST);

    // Teleport with invalid block index fails with BAD_REQUEST
    let tp_invalid = post_internal(&pool, "/internal/private/teleport", Some(&token), serde_json::json!({
        "uuid": uuid, "username": "MinerPro", "block_index": 4
    }), &ip).await?;
    assert_eq!(tp_invalid.status(), StatusCode::BAD_REQUEST);

    let pick1 = body_json(post_internal(&pool, "/internal/minershop/buy", Some(&token), serde_json::json!({
        "uuid": uuid, "username": "MinerPro", "tier": 1
    }), &ip).await?).await?;
    assert_eq!(pick1["price"], 200);
    assert_eq!(pick1["tier"], 1);

    let pick4 = body_json(post_internal(&pool, "/internal/minershop/buy", Some(&token), serde_json::json!({
        "uuid": uuid, "username": "MinerPro", "tier": 4
    }), &ip).await?).await?;
    assert_eq!(pick4["price"], 24000);

    let charge_res = post_internal(&pool, "/internal/raid/buy", Some(&token), serde_json::json!({
        "uuid": uuid, "username": "MinerPro"
    }), &ip).await?;
    assert_eq!(charge_res.status(), StatusCode::OK);
    let charge = body_json(charge_res).await?;
    assert_eq!(charge["price"], 10000);

    let tnt_res = post_internal(&pool, "/internal/raid/tnt", Some(&token), serde_json::json!({
        "uuid": uuid, "username": "MinerPro", "amount": 10
    }), &ip).await?;
    assert_eq!(tnt_res.status(), StatusCode::OK);
    let tnt_json = body_json(tnt_res).await?;
    assert_eq!(tnt_json["amount"], 10);
    assert_eq!(tnt_json["price"], 40000);
    assert_eq!(pick4["tier"], 4);

    let status1 = body_json(get_internal(&pool, &format!("/internal/mine/status?uuid={uuid}"), Some(&token), &ip).await?).await?;
    assert_eq!(status1["allowed"], true);
    assert_eq!(status1["duration_seconds"], 300);

    let enter1 = body_json(post_internal(&pool, "/internal/mine/enter", Some(&token), serde_json::json!({
        "uuid": uuid, "username": "MinerPro"
    }), &ip).await?).await?;
    assert_eq!(enter1["allowed"], true);
    assert_eq!(enter1["cooldown_remaining"], 0);

    let enter2 = body_json(post_internal(&pool, "/internal/mine/enter", Some(&token), serde_json::json!({
        "uuid": uuid, "username": "MinerPro"
    }), &ip).await?).await?;
    assert_eq!(enter2["allowed"], false);
    assert!(enter2["cooldown_remaining"].as_i64().unwrap() > 0);

    let status2 = body_json(get_internal(&pool, &format!("/internal/mine/status?uuid={uuid}"), Some(&token), &ip).await?).await?;
    assert_eq!(status2["allowed"], false);
    assert!(status2["cooldown_remaining"].as_i64().unwrap() > 0);

    // A teleport that failed gives the attempt back; an old trip cannot be taken back.
    let who = serde_json::json!({"uuid": uuid, "username": "MinerPro"});
    assert_eq!(post_internal(&pool, "/internal/mine/cancel", None, who.clone(), &ip).await?.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(post_internal(&pool, "/internal/mine/cancel", Some(&token), who.clone(), &ip).await?.status(), StatusCode::NO_CONTENT);
    let enter3 = body_json(post_internal(&pool, "/internal/mine/enter", Some(&token), who.clone(), &ip).await?).await?;
    assert_eq!(enter3["allowed"], true);
    sqlx::query("UPDATE mine_expeditions SET last_entered_at = now() - interval '2 minutes' WHERE uuid=$1")
        .bind(&uuid).execute(&pool).await?;
    post_internal(&pool, "/internal/mine/cancel", Some(&token), who.clone(), &ip).await?;
    let enter4 = body_json(post_internal(&pool, "/internal/mine/enter", Some(&token), who, &ip).await?).await?;
    assert_eq!(enter4["allowed"], false);

    let (email, cookie) = fresh_user(&pool).await?;
    let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email=$1")
        .bind(&email).fetch_one(&pool).await?;
    sqlx::query("INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, $3)")
        .bind(user_id).bind(&uuid).bind("MinerPro").execute(&pool).await?;

    let unauth = send(&pool, "GET", &format!("/api/players/{uuid}/privates"), None, None).await?;
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    let priv_res = send(&pool, "GET", &format!("/api/players/{uuid}/privates"), Some(&cookie), None).await?;
    assert_eq!(priv_res.status(), StatusCode::OK);
    let priv_arr = body_json(priv_res).await?;
    assert_eq!(priv_arr.as_array().unwrap().len(), 3);
    assert_eq!(priv_arr[0]["block_index"], 1);
    assert_eq!(priv_arr[0]["placed"], true);
    assert_eq!(priv_arr[0]["radius"], 48);
    assert_eq!(priv_arr[0]["size"], 96);

    let mut test_slots = vec![serde_json::Value::Null; 41];
    test_slots[0] = serde_json::json!({
        "key": "minecraft:prismarine_crystals",
        "amount": 2,
        "damage": null,
        "max_damage": null,
        "display_name": "[Tier 2 Fuel: Cobalt Crystal]",
        "enchantments": {},
        "fingerprint": "1111111111111111111111111111111111111111111111111111111111111111"
    });
    sqlx::query("INSERT INTO player_inventory(uuid, username, slots) VALUES($1, 'MinerPro', $2)")
        .bind(&uuid).bind(serde_json::to_value(&test_slots).unwrap()).execute(&pool).await?;

    let fuel_dep1 = send(&pool, "POST", &format!("/api/players/{uuid}/privates/1/fuel"), Some(&cookie), Some(serde_json::json!({"slot": 0}))).await?;
    assert_eq!(fuel_dep1.status(), StatusCode::OK);
    let dep1_json = body_json(fuel_dep1).await?;
    assert_eq!(dep1_json["status"], "pending");
    assert_eq!(dep1_json["added_seconds"], 10800);
    assert_eq!(dep1_json["fuel_seconds"], 21600, "fuel is not credited before in-game deletion completes");
    let req1 = dep1_json["request_id"].as_str().unwrap().to_owned();

    // Another deposit while the first deletion is still pending is rejected cleanly
    let fuel_dep_busy = send(&pool, "POST", &format!("/api/players/{uuid}/privates/1/fuel"), Some(&cookie), Some(serde_json::json!({"slot": 0}))).await?;
    assert_eq!(fuel_dep_busy.status(), StatusCode::CONFLICT);

    // If the crystal moved/disappeared in-game (conflict), ZERO fuel may be credited
    let conflict_report = post_internal(&pool, "/internal/inventory/deletions/report", Some(&token), serde_json::json!({
        "uuid": uuid,
        "request_id": req1,
        "status": "conflict",
        "slots": test_slots
    }), &ip).await?;
    assert_eq!(conflict_report.status(), StatusCode::OK);
    let priv_after_conflict = body_json(send(&pool, "GET", &format!("/api/players/{uuid}/privates"), Some(&cookie), None).await?).await?;
    assert_eq!(priv_after_conflict[0]["fuel_seconds"], 21600);
    assert_eq!(priv_after_conflict[0]["tier_2_seconds"], 0);

    // Now queue and confirm the first real deletion
    let fuel_dep2 = send(&pool, "POST", &format!("/api/players/{uuid}/privates/1/fuel"), Some(&cookie), Some(serde_json::json!({"slot": 0}))).await?;
    assert_eq!(fuel_dep2.status(), StatusCode::OK);
    let req2 = body_json(fuel_dep2).await?["request_id"].as_str().unwrap().to_owned();
    let mut slots_one = test_slots.clone();
    slots_one[0]["amount"] = serde_json::json!(1);
    slots_one[0]["fingerprint"] = serde_json::json!("2222222222222222222222222222222222222222222222222222222222222222");
    let deleted_report1 = post_internal(&pool, "/internal/inventory/deletions/report", Some(&token), serde_json::json!({
        "uuid": uuid,
        "request_id": req2,
        "status": "deleted",
        "slots": slots_one
    }), &ip).await?;
    assert_eq!(deleted_report1.status(), StatusCode::OK);

    let priv_after_del1 = body_json(send(&pool, "GET", &format!("/api/players/{uuid}/privates"), Some(&cookie), None).await?).await?;
    assert_eq!(priv_after_del1[0]["fuel_seconds"], 32400);
    assert_eq!(priv_after_del1[0]["tier_2_seconds"], 10800);
    let inv1: serde_json::Value = sqlx::query_scalar("SELECT slots FROM player_inventory WHERE uuid=$1").bind(&uuid).fetch_one(&pool).await?;
    assert_eq!(inv1[0]["amount"], 1);

    // Queue and confirm the second deletion
    let fuel_dep3 = send(&pool, "POST", &format!("/api/players/{uuid}/privates/1/fuel"), Some(&cookie), Some(serde_json::json!({"slot": 0}))).await?;
    assert_eq!(fuel_dep3.status(), StatusCode::OK);
    let req3 = body_json(fuel_dep3).await?["request_id"].as_str().unwrap().to_owned();
    let mut slots_empty = test_slots.clone();
    slots_empty[0] = serde_json::Value::Null;
    let deleted_report2 = post_internal(&pool, "/internal/inventory/deletions/report", Some(&token), serde_json::json!({
        "uuid": uuid,
        "request_id": req3,
        "status": "deleted",
        "slots": slots_empty
    }), &ip).await?;
    assert_eq!(deleted_report2.status(), StatusCode::OK);

    let priv_after_del2 = body_json(send(&pool, "GET", &format!("/api/players/{uuid}/privates"), Some(&cookie), None).await?).await?;
    assert_eq!(priv_after_del2[0]["fuel_seconds"], 43200);
    assert_eq!(priv_after_del2[0]["tier_2_seconds"], 21600);
    let inv2: serde_json::Value = sqlx::query_scalar("SELECT slots FROM player_inventory WHERE uuid=$1").bind(&uuid).fetch_one(&pool).await?;
    assert!(inv2[0].is_null());

    // Many crystals at once: only what fits is taken, and what stopped fitting meanwhile goes back
    let mut slots_many = test_slots.clone();
    slots_many[0]["amount"] = serde_json::json!(40);
    sqlx::query("UPDATE player_inventory SET slots=$2 WHERE uuid=$1")
        .bind(&uuid).bind(serde_json::to_value(&slots_many).unwrap()).execute(&pool).await?;
    let fuel_url = format!("/api/players/{uuid}/privates/1/fuel");
    for amount in [0, 41, 65] {
        let refused = send(&pool, "POST", &fuel_url, Some(&cookie), Some(serde_json::json!({"slot": 0, "amount": amount}))).await?;
        assert_eq!(refused.status(), StatusCode::BAD_REQUEST, "amount {amount}");
    }
    let many = body_json(send(&pool, "POST", &fuel_url, Some(&cookie), Some(serde_json::json!({"slot": 0, "amount": 40}))).await?).await?;
    assert_eq!(many["amount"], 22, "24 crystals of level 2 fill the tank and 2 are in it");
    assert_eq!(many["added_seconds"], 22 * 10800);
    let many_id = many["request_id"].as_str().unwrap().to_owned();
    let asked: i32 = sqlx::query_scalar("SELECT quantity FROM inventory_deletions WHERE request_id=$1").bind(&many_id).fetch_one(&pool).await?;
    assert_eq!(asked, 22);
    sqlx::query("UPDATE private_blocks SET tier_2_seconds=5*10800, fuel_seconds=fuel_seconds+3*10800 WHERE uuid=$1 AND block_index=1")
        .bind(&uuid).execute(&pool).await?;
    let many_report = post_internal(&pool, "/internal/inventory/deletions/report", Some(&token), serde_json::json!({
        "uuid": uuid, "request_id": many_id, "status": "deleted", "slots": slots_empty
    }), &ip).await?;
    assert_eq!(many_report.status(), StatusCode::OK);
    let stored: i64 = sqlx::query_scalar("SELECT tier_2_seconds FROM private_blocks WHERE uuid=$1 AND block_index=1").bind(&uuid).fetch_one(&pool).await?;
    assert_eq!(stored, 24 * 10800);
    let returned: i32 = sqlx::query_scalar("SELECT quantity FROM market_tasks WHERE uuid=$1 AND spec->>'kind'='fuel' AND status='pending'").bind(&uuid).fetch_one(&pool).await?;
    assert_eq!(returned, 3);
    sqlx::query("DELETE FROM market_tasks WHERE uuid=$1").bind(&uuid).execute(&pool).await?;
    sqlx::query("UPDATE private_blocks SET tier_2_seconds=21600, fuel_seconds=43200 WHERE uuid=$1 AND block_index=1").bind(&uuid).execute(&pool).await?;

    let fuel_dep_empty = send(&pool, "POST", &format!("/api/players/{uuid}/privates/1/fuel"), Some(&cookie), Some(serde_json::json!({"slot": 0}))).await?;
    assert_eq!(fuel_dep_empty.status(), StatusCode::BAD_REQUEST);

    // Withdraw 1 Tier 2 crystal (does not inject fake inventory fingerprints)
    let withdraw_res = send(
        &pool,
        "POST",
        &format!("/api/players/{uuid}/privates/1/withdraw"),
        Some(&cookie),
        Some(serde_json::json!({"tier": 2, "amount": 1})),
    )
    .await?;
    assert_eq!(withdraw_res.status(), StatusCode::OK);
    let withdraw_json = body_json(withdraw_res).await?;
    assert_eq!(withdraw_json["fuel_seconds"], 32400);
    assert_eq!(withdraw_json["tier_2_seconds"], 10800);
    assert_eq!(withdraw_json["withdrawn_crystals"], 1);

    let inv_after_withdraw: serde_json::Value = sqlx::query_scalar("SELECT slots FROM player_inventory WHERE uuid=$1")
        .bind(&uuid)
        .fetch_one(&pool)
        .await?;
    assert!(inv_after_withdraw[0].is_null(), "withdraw queues real in-game delivery without forging inventory items");

    // Second immediate withdraw while delivery is pending is rejected cleanly
    let withdraw_busy = send(
        &pool,
        "POST",
        &format!("/api/players/{uuid}/privates/1/withdraw"),
        Some(&cookie),
        Some(serde_json::json!({"tier": 2, "amount": 1})),
    )
    .await?;
    assert_eq!(withdraw_busy.status(), StatusCode::CONFLICT);

    // The crystal waits in the same queue as every other delivery.
    let deliveries = body_json(post_internal(&pool, "/internal/marketplace/sync", Some(&token), serde_json::json!({"uuid": uuid}), &ip).await?).await?;
    assert_eq!(deliveries.as_array().map(Vec::len), Some(1));
    assert_eq!(deliveries[0]["spec"], serde_json::json!({"kind": "fuel", "tier": 2}));
    assert_eq!(deliveries[0]["quantity"], 1);
    let done = serde_json::json!({"id": deliveries[0]["id"], "uuid": uuid, "status": "done", "slots": vec![serde_json::Value::Null; 41]});
    let ack_res = post_internal(&pool, "/internal/marketplace/report", Some(&token), done, &ip).await?;
    assert_eq!(ack_res.status(), StatusCode::OK);

    // Trying to withdraw more crystals than available fails
    let withdraw_fail = send(
        &pool,
        "POST",
        &format!("/api/players/{uuid}/privates/1/withdraw"),
        Some(&cookie),
        Some(serde_json::json!({"tier": 2, "amount": 5})),
    )
    .await?;
    assert_eq!(withdraw_fail.status(), StatusCode::BAD_REQUEST);

    delete_user(&pool, &email).await?;

    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn chat_direct_messages_and_groups_stay_private() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let token = test_service_token();
    let random = random_id();

    let email_a = format!("dm_a_{random}@example.com").to_lowercase();
    let email_b = format!("dm_b_{random}@example.com").to_lowercase();
    let email_c = format!("dm_c_{random}@example.com").to_lowercase();
    let email_d = format!("dm_d_{random}@example.com").to_lowercase();
    let login_a = format!("dm_a_{random}").to_lowercase();
    let login_b = format!("dm_b_{random}").to_lowercase();
    let login_c = format!("dm_c_{random}").to_lowercase();
    let login_d = format!("dm_d_{random}").to_lowercase();
    let name_a = format!("DmAlpha{random}");
    let name_b = format!("DmBravo{random}");
    let name_c = format!("DmCharlie{random}");
    let name_d = format!("DmDelta{random}");

    register_request(&pool, &name_a, &login_a, &email_a, "password12345").await?;
    register_request(&pool, &name_b, &login_b, &email_b, "password12345").await?;
    register_request(&pool, &name_c, &login_c, &email_c, "password12345").await?;
    register_request(&pool, &name_d, &login_d, &email_d, "password12345").await?;
    let cookie_a = login_cookie(&pool, &email_a, "password12345").await?;
    let cookie_b = login_cookie(&pool, &email_b, "password12345").await?;
    let cookie_c = login_cookie(&pool, &email_c, "password12345").await?;
    let cookie_d = login_cookie(&pool, &email_d, "password12345").await?;

    let id_a: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email_a).fetch_one(&pool).await?;
    let id_b: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email_b).fetch_one(&pool).await?;
    let id_c: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email_c).fetch_one(&pool).await?;
    let id_d: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email_d).fetch_one(&pool).await?;

    // Personal chat with yourself ("Saved Messages") is allowed and remains private.
    let self_dm = send(&pool, "POST", "/api/chat/conversations", Some(&cookie_a), Some(serde_json::json!({
        "kind": "dm", "user_ids": [id_a]
    }))).await?;
    assert_eq!(self_dm.status(), StatusCode::CREATED);
    let self_dm_json = body_json(self_dm).await?;
    let self_dm_id = self_dm_json["id"].as_str().expect("self dm id").to_owned();
    assert_eq!(self_dm_json["kind"], "dm");
    assert_eq!(self_dm_json["participants"].as_array().unwrap().len(), 1);
    let self_dm_again = send(&pool, "POST", "/api/chat/conversations", Some(&cookie_a), Some(serde_json::json!({
        "kind": "dm", "user_ids": [id_a]
    }))).await?;
    assert_eq!(self_dm_again.status(), StatusCode::OK);
    assert_eq!(body_json(self_dm_again).await?["id"], self_dm_id);
    let b_self_read = send(&pool, "GET", &format!("/api/chat/conversations/{self_dm_id}/messages"), Some(&cookie_b), None).await?;
    assert_eq!(b_self_read.status(), StatusCode::NOT_FOUND);
    let bad_kind = send(&pool, "POST", "/api/chat/conversations", Some(&cookie_a), Some(serde_json::json!({
        "kind": "channel", "user_ids": [id_b]
    }))).await?;
    assert_eq!(bad_kind.status(), StatusCode::BAD_REQUEST);

    // Creating the same DM twice returns the same conversation.
    let dm_res = send(&pool, "POST", "/api/chat/conversations", Some(&cookie_a), Some(serde_json::json!({
        "kind": "dm", "user_ids": [id_b]
    }))).await?;
    assert_eq!(dm_res.status(), StatusCode::CREATED);
    let dm_json = body_json(dm_res).await?;
    let dm_id = dm_json["id"].as_str().expect("dm id").to_owned();
    assert_eq!(dm_json["kind"], "dm");
    assert_eq!(dm_json["title"], name_b);
    assert_eq!(dm_json["unread_count"], 0);

    let dm_again = send(&pool, "POST", "/api/chat/conversations", Some(&cookie_a), Some(serde_json::json!({
        "kind": "dm", "user_ids": [id_b]
    }))).await?;
    assert_eq!(dm_again.status(), StatusCode::OK);
    assert_eq!(body_json(dm_again).await?["id"], dm_id);

    // The message reaches both participants only.
    WEB_CHAT_ANTISPAM.lock().unwrap_or_else(|e| e.into_inner()).remove(&id_a);
    let dm_send = send(&pool, "POST", &format!("/api/chat/conversations/{dm_id}/messages"), Some(&cookie_a), Some(serde_json::json!({
        "text": "Private hello"
    }))).await?;
    assert_eq!(dm_send.status(), StatusCode::CREATED);
    let dm_message_id = body_json(dm_send).await?["id"].as_i64().expect("message id");

    let b_inbox = send(&pool, "GET", &format!("/api/chat/conversations/{dm_id}/messages"), Some(&cookie_b), None).await?;
    assert_eq!(b_inbox.status(), StatusCode::OK);
    let b_messages = body_json(b_inbox).await?;
    assert_eq!(b_messages.as_array().unwrap().len(), 1);
    assert_eq!(b_messages[0]["text"], "Private hello");
    assert_eq!(b_messages[0]["sender_name"], name_a);

    let c_read = send(&pool, "GET", &format!("/api/chat/conversations/{dm_id}/messages"), Some(&cookie_c), None).await?;
    assert_eq!(c_read.status(), StatusCode::NOT_FOUND);
    let c_write = send(&pool, "POST", &format!("/api/chat/conversations/{dm_id}/messages"), Some(&cookie_c), Some(serde_json::json!({
        "text": "Can I join?"
    }))).await?;
    assert_eq!(c_write.status(), StatusCode::NOT_FOUND);

    // The global realm feed and the in-game bridge never see private chat.
    let global = send(&pool, "GET", "/api/chat/messages", None, None).await?;
    assert_eq!(global.status(), StatusCode::OK);
    let global_messages = body_json(global).await?;
    assert!(global_messages.as_array().unwrap().iter().all(|m| m["id"] != dm_message_id));
    let sync = post_internal(&pool, "/internal/chat/sync", Some(&token), serde_json::json!({"incoming": []}), &random_ip()).await?;
    assert_eq!(sync.status(), StatusCode::OK);
    let sync_json = body_json(sync).await?;
    assert_eq!(sync_json["outgoing"].as_array().unwrap().len(), 0);
    assert_eq!(sync_json["outgoing_dms"].as_array().unwrap().len(), 0);

    // Link both A and B so we can test bidirectional web <-> in-game DM sync.
    let uuid_a = test_uuid(&random_ip());
    let uuid_b = test_uuid(&random_ip());
    sqlx::query("INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, $3), ($4, $5, $6)")
        .bind(id_a).bind(&uuid_a).bind(&name_a)
        .bind(id_b).bind(&uuid_b).bind(&name_b)
        .execute(&pool).await?;

    // When B is online in-game, sync delivers the pending web DM in outgoing_dms (never global outgoing)
    let sync_online = post_internal(
        &pool,
        "/internal/chat/sync",
        Some(&token),
        serde_json::json!({"incoming": [], "online_uuids": [uuid_b]}),
        &random_ip(),
    ).await?;
    assert_eq!(sync_online.status(), StatusCode::OK);
    let sync_online_json = body_json(sync_online).await?;
    assert_eq!(sync_online_json["outgoing"].as_array().unwrap().len(), 0);
    assert_eq!(sync_online_json["outgoing_dms"].as_array().unwrap().len(), 1);
    assert_eq!(sync_online_json["outgoing_dms"][0]["sender_name"], name_a);
    assert_eq!(sync_online_json["outgoing_dms"][0]["text"], "Private hello");
    assert_eq!(sync_online_json["outgoing_dms"][0]["recipient_uuids"][0], uuid_b);

    // Subsequent sync sees no duplicate outgoing_dms, and B's in-game reply arrives on the website DM thread
    let sync_reply = post_internal(
        &pool,
        "/internal/chat/sync",
        Some(&token),
        serde_json::json!({
            "incoming": [],
            "online_uuids": [uuid_b],
            "incoming_dms": [{
                "sender_name": name_b,
                "sender_uuid": uuid_b,
                "recipient_name": name_a,
                "text": "Hey back from Minecraft!"
            }]
        }),
        &random_ip(),
    ).await?;
    assert_eq!(sync_reply.status(), StatusCode::OK);
    let sync_reply_json = body_json(sync_reply).await?;
    assert_eq!(sync_reply_json["outgoing_dms"].as_array().unwrap().len(), 0);

    let a_inbox = send(&pool, "GET", &format!("/api/chat/conversations/{dm_id}/messages"), Some(&cookie_a), None).await?;
    assert_eq!(a_inbox.status(), StatusCode::OK);
    let a_msgs = body_json(a_inbox).await?;
    let a_arr = a_msgs.as_array().unwrap();
    assert_eq!(a_arr.len(), 2);
    assert_eq!(a_arr[1]["text"], "Hey back from Minecraft!");
    assert_eq!(a_arr[1]["source"], "game");
    assert_eq!(a_arr[1]["sender_name"], name_b);

    // B sees one unread message and can clear it.
    let b_list = send(&pool, "GET", "/api/chat/conversations", Some(&cookie_b), None).await?;
    assert_eq!(b_list.status(), StatusCode::OK);
    let b_conversations = body_json(b_list).await?;
    let dm_card = b_conversations.as_array().unwrap().iter().find(|c| c["id"] == dm_id).expect("dm card");
    assert_eq!(dm_card["unread_count"], 1);
    assert_eq!(dm_card["last_message"]["text"], "Hey back from Minecraft!");
    let mark_read = send(&pool, "POST", &format!("/api/chat/conversations/{dm_id}/read"), Some(&cookie_b), Some(serde_json::json!({
        "message_id": dm_message_id
    }))).await?;
    assert_eq!(mark_read.status(), StatusCode::NO_CONTENT);
    let b_list_after = send(&pool, "GET", "/api/chat/conversations", Some(&cookie_b), None).await?;
    let b_after = body_json(b_list_after).await?;
    let dm_card_after = b_after.as_array().unwrap().iter().find(|c| c["id"] == dm_id).expect("dm card");
    assert_eq!(dm_card_after["unread_count"], 0);

    // A group is created with participants and can be extended later.
    let group_name = format!("Raiders {random}");
    let group_res = send(&pool, "POST", "/api/chat/conversations", Some(&cookie_a), Some(serde_json::json!({
        "kind": "group", "name": group_name, "user_ids": [id_b, id_c]
    }))).await?;
    assert_eq!(group_res.status(), StatusCode::CREATED);
    let group_json = body_json(group_res).await?;
    let group_id = group_json["id"].as_str().expect("group id").to_owned();
    assert_eq!(group_json["kind"], "group");
    assert_eq!(group_json["title"], group_name);
    assert_eq!(group_json["participants"].as_array().unwrap().len(), 3);

    WEB_CHAT_ANTISPAM.lock().unwrap_or_else(|e| e.into_inner()).remove(&id_b);
    let b_group_send = send(&pool, "POST", &format!("/api/chat/conversations/{group_id}/messages"), Some(&cookie_b), Some(serde_json::json!({
        "text": "Group hello"
    }))).await?;
    assert_eq!(b_group_send.status(), StatusCode::CREATED);
    let a_group_inbox = send(&pool, "GET", &format!("/api/chat/conversations/{group_id}/messages"), Some(&cookie_a), None).await?;
    assert_eq!(body_json(a_group_inbox).await?.as_array().unwrap().len(), 1);

    let outsider = send(&pool, "GET", &format!("/api/chat/conversations/{group_id}/messages"), Some(&cookie_d), None).await?;
    assert_eq!(outsider.status(), StatusCode::NOT_FOUND);

    let add_member = send(&pool, "POST", &format!("/api/chat/conversations/{group_id}/members"), Some(&cookie_a), Some(serde_json::json!({
        "user_ids": [id_d]
    }))).await?;
    assert_eq!(add_member.status(), StatusCode::OK);
    assert_eq!(body_json(add_member).await?["participants"].as_array().unwrap().len(), 4);
    let now_member = send(&pool, "GET", &format!("/api/chat/conversations/{group_id}/messages"), Some(&cookie_d), None).await?;
    assert_eq!(now_member.status(), StatusCode::OK);

    // Leaving a group removes access but not the group for everyone else.
    let leave = send(&pool, "DELETE", &format!("/api/chat/conversations/{group_id}/members/me"), Some(&cookie_d), None).await?;
    assert_eq!(leave.status(), StatusCode::NO_CONTENT);
    let after_leave = send(&pool, "GET", &format!("/api/chat/conversations/{group_id}/messages"), Some(&cookie_d), None).await?;
    assert_eq!(after_leave.status(), StatusCode::NOT_FOUND);
    let a_still_member = send(&pool, "GET", &format!("/api/chat/conversations/{group_id}/messages"), Some(&cookie_a), None).await?;
    assert_eq!(a_still_member.status(), StatusCode::OK);

    // User lookup finds a website account by its (escaped) login text.
    let search = send(&pool, "GET", &format!("/api/chat/users?query={login_b}"), Some(&cookie_a), None).await?;
    assert_eq!(search.status(), StatusCode::OK);
    let found = body_json(search).await?;
    assert!(found.as_array().unwrap().iter().any(|u| u["user_id"] == id_b && u["name"] == name_b));

    // Removing every participant prunes the conversations and their messages.
    delete_user(&pool, &email_a).await?;
    delete_user(&pool, &email_b).await?;
    delete_user(&pool, &email_c).await?;
    delete_user(&pool, &email_d).await?;
    let leftovers: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM chat_conversations WHERE id::text = ANY($1)"
    )
    .bind(vec![dm_id.clone(), group_id.clone()])
    .fetch_one(&pool)
    .await?;
    assert_eq!(leftovers, 0);

    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn concurrent_private_fuel_deposit_and_withdraw_preserve_invariants() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let random = random_id();

    let email = format!("fuelrace_{random}@example.com").to_lowercase();
    let login = format!("fuelrace_{random}").to_lowercase();
    register_request(&pool, "FuelRacer", &login, &email, "password12345").await?;
    let cookie = login_cookie(&pool, &email, "password12345").await?;

    let player_uuid = test_uuid(&random_ip());
    let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email).fetch_one(&pool).await?;
    sqlx::query("INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, 'FuelRacer')")
        .bind(user_id).bind(&player_uuid).execute(&pool).await?;
    sqlx::query("INSERT INTO economy_players (uuid) VALUES ($1)").bind(&player_uuid).execute(&pool).await?;
    sqlx::query(
        "INSERT INTO private_blocks (uuid, block_index, world, x, y, z, placed, radius, fuel_seconds, fuel_tier, tier_1_seconds)
         VALUES ($1, 1, 'world', 0, 64, 0, true, 8, 7200, 1, 7200)",
    )
    .bind(&player_uuid).execute(&pool).await?;

    let mut slots = vec![serde_json::Value::Null; 41];
    slots[0] = serde_json::json!({
        "key": "minecraft:raw_copper",
        "amount": 1,
        "damage": null,
        "max_damage": null,
        "display_name": "[Tier 1 Fuel: Ember Shard]",
        "enchantments": {},
        "fingerprint": "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"
    });
    sqlx::query("INSERT INTO player_inventory (uuid, username, slots) VALUES ($1, 'FuelRacer', $2)")
        .bind(&player_uuid).bind(serde_json::to_value(&slots).unwrap()).execute(&pool).await?;

    let fuel_url = format!("/api/players/{player_uuid}/privates/1/fuel");
    let deposit_body = serde_json::json!({ "slot": 0 });
    let (dep_a, dep_b) = tokio::join!(
        send(&pool, "POST", &fuel_url, Some(&cookie), Some(deposit_body.clone())),
        send(&pool, "POST", &fuel_url, Some(&cookie), Some(deposit_body)),
    );
    let st_a = dep_a?.status();
    let st_b = dep_b?.status();
    assert!(
        (st_a == StatusCode::OK && st_b == StatusCode::CONFLICT)
            || (st_b == StatusCode::OK && st_a == StatusCode::CONFLICT),
        "exactly one concurrent fuel deposit may queue: {st_a} vs {st_b}"
    );
    let pending_dels: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory_deletions WHERE uuid = $1 AND status = 'pending'")
        .bind(&player_uuid).fetch_one(&pool).await?;
    assert_eq!(pending_dels, 1);
    // Simulate game server completing the queued slot deletion before the player withdraws fuel.
    sqlx::query("UPDATE inventory_deletions SET status = 'deleted' WHERE uuid = $1 AND status = 'pending'")
        .bind(&player_uuid).execute(&pool).await?;

    let withdraw_url = format!("/api/players/{player_uuid}/privates/1/withdraw");
    let withdraw_body = serde_json::json!({ "tier": 1, "amount": 1 });
    let (wd_a, wd_b) = tokio::join!(
        send(&pool, "POST", &withdraw_url, Some(&cookie), Some(withdraw_body.clone())),
        send(&pool, "POST", &withdraw_url, Some(&cookie), Some(withdraw_body)),
    );
    let wst_a = wd_a?.status();
    let wst_b = wd_b?.status();
    let loser_ok = |st: StatusCode| st == StatusCode::CONFLICT || st == StatusCode::BAD_REQUEST;
    assert!(
        (wst_a == StatusCode::OK && loser_ok(wst_b))
            || (wst_b == StatusCode::OK && loser_ok(wst_a)),
        "exactly one concurrent fuel withdraw may succeed: {wst_a} vs {wst_b}"
    );
    let deliveries: i64 = sqlx::query_scalar("SELECT count(*) FROM market_tasks WHERE uuid = $1 AND spec->>'kind' = 'fuel'")
        .bind(&player_uuid).fetch_one(&pool).await?;
    assert_eq!(deliveries, 1);

    let row = sqlx::query(
        "SELECT fuel_seconds, tier_1_seconds, tier_2_seconds, tier_3_seconds, tier_4_seconds
         FROM private_blocks WHERE uuid = $1 AND block_index = 1",
    )
    .bind(&player_uuid).fetch_one(&pool).await?;
    let fuel_seconds: i64 = row.get("fuel_seconds");
    let t1: i64 = row.get("tier_1_seconds");
    let t2: i64 = row.get("tier_2_seconds");
    let t3: i64 = row.get("tier_3_seconds");
    let t4: i64 = row.get("tier_4_seconds");
    assert_eq!(t1, 0);
    assert_eq!(fuel_seconds, 0);
    assert_eq!(fuel_seconds, t1 + t2 + t3 + t4);
    assert!(t1 >= 0 && t2 >= 0 && t3 >= 0 && t4 >= 0 && fuel_seconds >= 0);

    delete_user(&pool, &email).await?;
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn game_chat_keeps_long_russian_text_and_private_messages_stay_private() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let token = test_service_token();
    let (_, _, sender) = staff_test_user(&pool, "ChatSender", "player").await?;
    let (_, reader_cookie, _) = staff_test_user(&pool, "ChatReader", "player").await?;
    for name in ["TwinOne", "TwinTwo"] {
        let (id, _, _) = staff_test_user(&pool, name, "player").await?;
        sqlx::query("UPDATE users SET displayed_nickname = 'Близнец' WHERE id = $1").bind(id).execute(&pool).await?;
    }
    for bot in ["discord", "telegram"] {
        // The first poll only sets the starting point.
        send_service_get(&pool, &format!("/internal/{bot}/chat/poll"), &token).await?;
    }
    let long = "ж".repeat(CHAT_MAX_TEXT_LEN);
    let dm = |to: &str, text: &str| serde_json::json!({
        "id": test_uuid(text), "sender_name": "ChatSender", "sender_uuid": sender, "recipient_name": to, "text": text
    });
    let batch = serde_json::json!({
        "incoming": [{ "id": test_uuid("line"), "sender_name": "ChatSender", "uuid": sender, "text": long }],
        "incoming_dms": [dm("ChatReader", "секрет"), dm("Близнец", "кому?")]
    });
    // The plugin repeats a batch when the answer got lost.
    for _ in 0..2 {
        let response = post_internal(&pool, "/internal/chat/sync", Some(&token), batch.clone(), &random_ip()).await?;
        assert_eq!(response.status(), StatusCode::OK);
    }
    let stored: Vec<(String, bool)> = sqlx::query_as("SELECT text, conversation_id IS NOT NULL FROM chat_messages ORDER BY id")
        .fetch_all(&pool).await?;
    assert_eq!(stored, [(long.clone(), false), ("секрет".to_owned(), true)]);
    let conversations = body_json(get_with_cookie(&pool, "/api/chat/conversations", Some(&reader_cookie)).await?).await?;
    assert_eq!(conversations.as_array().unwrap().len(), 1);

    sqlx::query("UPDATE chat_messages SET created_at = now() - interval '1 minute'").execute(&pool).await?;
    for bot in ["discord", "telegram"] {
        let polled = send_service_get(&pool, &format!("/internal/{bot}/chat/poll"), &token).await?;
        let texts: Vec<_> = polled["messages"].as_array().unwrap().iter().map(|m| m["text"].as_str().unwrap()).collect();
        assert_eq!(texts, [long.as_str()], "{bot}");
    }
    let reply = post_internal(&pool, "/internal/discord/chat/send", Some(&token), serde_json::json!({
        "discord_id": "1", "discord_username": "x", "discord_message_id": "2", "text": "hi", "thread_id": "3"
    }), &random_ip()).await?;
    assert_eq!(reply.status(), StatusCode::GONE);
    drop_budget_pool(admin, pool, schema).await
}
