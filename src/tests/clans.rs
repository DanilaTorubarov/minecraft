use super::*;

#[test]
fn clan_tag_and_name_validation_enforces_clean_standards() {
    assert!(is_valid_clan_tag("AERO"));
    assert!(is_valid_clan_tag("OASIS"));
    assert!(is_valid_clan_tag("GG"));
    assert!(!is_valid_clan_tag("A"));
    assert!(!is_valid_clan_tag("LONGERTAG"));
    assert!(!is_valid_clan_tag("AE RO"));
    assert!(!is_valid_clan_tag("AE-RO"));

    assert!(is_valid_clan_name("Aero Clan"));
    assert!(is_valid_clan_name("The_Defenders"));
    assert!(!is_valid_clan_name("A"));
    assert!(!is_valid_clan_name("This Clan Name Is Way Way Too Long To Be Accepted"));
    assert!(!is_valid_clan_name("Clan@Hack$"));
}

#[test]
fn clan_level_table_and_perks_scale_cleanly() {
    assert_eq!(CLAN_LEVELS.len(), 5);
    assert_eq!(clan_level_spec(1).max_members, 5);
    assert_eq!(clan_level_spec(2).max_members, 8);
    assert_eq!(clan_level_spec(3).max_members, 12);
    assert_eq!(clan_level_spec(4).max_members, 16);
    assert_eq!(clan_level_spec(5).max_members, 24);
    assert_eq!(clan_level_spec(99).level, 5);
    assert_eq!(clan_level_spec(0).level, 1);

    let next_from_1 = next_clan_level_spec(1).expect("lv2 exists");
    assert_eq!(next_from_1.level, 2);
    assert_eq!(next_from_1.xp_required, 500);
    assert_eq!(next_from_1.upgrade_cost, 5_000);
    assert!(next_clan_level_spec(5).is_none());

    // Monotonic XP, cost, member cap, discount and quest bonus.
    for w in CLAN_LEVELS.windows(2) {
        assert!(w[1].xp_required > w[0].xp_required);
        assert!(w[1].upgrade_cost > w[0].upgrade_cost);
        assert!(w[1].max_members > w[0].max_members);
        assert!(w[1].home_cooldown_secs < w[0].home_cooldown_secs);
        assert!(w[1].market_fee_discount_pct > w[0].market_fee_discount_pct);
        assert!(w[1].quest_bonus_pct > w[0].quest_bonus_pct);
    }
}

#[test]
fn clan_tag_colors_respect_unlock_levels() {
    assert!(is_valid_clan_tag_color_for_level("default", 1));
    assert!(!is_valid_clan_tag_color_for_level("aqua", 1));
    assert!(is_valid_clan_tag_color_for_level("aqua", 2));
    assert!(!is_valid_clan_tag_color_for_level("purple", 2));
    assert!(is_valid_clan_tag_color_for_level("purple", 3));
    assert!(!is_valid_clan_tag_color_for_level("grad_oasis", 3));
    assert!(is_valid_clan_tag_color_for_level("grad_oasis", 4));
    assert!(!is_valid_clan_tag_color_for_level("grad_aurora", 4));
    assert!(is_valid_clan_tag_color_for_level("grad_aurora", 5));
    assert!(!is_valid_clan_tag_color_for_level("unknown", 5));
}

#[tokio::test]
async fn two_clans_progression_quests_upgrade_and_customization_flow() -> TestResult {
    let pool = connect().await?;
    let id = random_ip();
    let suffix = format!("{:03}", (id.bytes().fold(0u32, |a, b| a.wrapping_add(b as u32))) % 900 + 100);
    let tag_a = format!("A{suffix}");
    let tag_b = format!("B{suffix}");

    let (email_a, cookie_a) = fresh_user(&pool).await?;
    let (email_b, cookie_b) = fresh_user(&pool).await?;
    let uuid_a = test_uuid(&format!("clan-a-{id}"));
    let uuid_b = test_uuid(&format!("clan-b-{id}"));

    let code_a = start_code(&pool, &cookie_a).await?;
    claim(&pool, &code_a, &uuid_a, "ClanLeadA").await?;
    let code_b = start_code(&pool, &cookie_b).await?;
    claim(&pool, &code_b, &uuid_b, "ClanLeadB").await?;

    // Give both leaders enough pocket coins to create clans and deposit into treasury.
    report_stats(
        &pool,
        Some(&test_service_token()),
        vec![
            stats_player_with(&uuid_a, "ClanLeadA", 3600, 200, 400, serde_json::json!({ "mobs_killed": 50, "fish_caught": 12 })),
            stats_player_with(&uuid_b, "ClanLeadB", 600, 10, 10, serde_json::json!({ "mobs_killed": 2 })),
        ],
    ).await?;
    sqlx::query("UPDATE player_stats SET coins = 25000 WHERE uuid = $1 OR uuid = $2")
        .bind(&uuid_a)
        .bind(&uuid_b)
        .execute(&pool)
        .await?;

    // 1. Create two test clans
    let res_a = send(&pool, "POST", "/api/clans/create", Some(&cookie_a), Some(serde_json::json!({
        "tag": tag_a, "name": format!("Alpha {suffix}"), "description": "First test clan"
    }))).await?;
    assert!(res_a.status() == StatusCode::CREATED || res_a.status() == StatusCode::OK, "create clan A: {}", res_a.status());

    let res_b = send(&pool, "POST", "/api/clans/create", Some(&cookie_b), Some(serde_json::json!({
        "tag": tag_b, "name": format!("Beta {suffix}"), "description": "Second test clan"
    }))).await?;
    assert!(res_b.status() == StatusCode::CREATED || res_b.status() == StatusCode::OK, "create clan B: {}", res_b.status());

    // 2. Fetch /api/clans/my for clan A — auto-creates 4 weekly quests & syncs passive activity XP
    let my_a = get_with_cookie(&pool, "/api/clans/my", Some(&cookie_a)).await?;
    assert_eq!(my_a.status(), StatusCode::OK);
    let my_a_json = body_json(my_a).await?;
    assert_eq!(my_a_json["in_clan"], true);
    assert_eq!(my_a_json["clan"]["level"], 1);
    assert_eq!(my_a_json["clan"]["max_members"], 5);
    let quests = my_a_json["quests"].as_array().expect("weekly quests array");
    assert_eq!(quests.len(), 4);
    assert!(my_a_json["clan"]["xp"].as_i64().unwrap_or(0) > 0, "passive activity XP should sync");

    // 3. Upgrade should fail with 422 before reaching 500 XP
    let up_early = send(&pool, "POST", "/api/clans/upgrade", Some(&cookie_a), None).await?;
    assert_eq!(up_early.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // 4. Grant XP >= 500, verify 402 when treasury is empty, then deposit 6000 coins and upgrade to Lv 2
    let clan_a_id = my_a_json["clan"]["id"].as_str().unwrap().to_string();
    sqlx::query("UPDATE clans SET xp = 600 WHERE id = $1::uuid")
        .bind(&clan_a_id)
        .execute(&pool)
        .await?;

    let up_no_coins = send(&pool, "POST", "/api/clans/upgrade", Some(&cookie_a), None).await?;
    assert_eq!(up_no_coins.status(), StatusCode::PAYMENT_REQUIRED);

    let dep = send(&pool, "POST", "/api/clans/bank/deposit", Some(&cookie_a), Some(serde_json::json!({ "amount": 6000 }))).await?;
    assert_eq!(dep.status(), StatusCode::OK);

    let up_ok = send(&pool, "POST", "/api/clans/upgrade", Some(&cookie_a), None).await?;
    assert_eq!(up_ok.status(), StatusCode::OK);

    // Verify Lv 2 state & treasury upgrade log
    let my_a2 = body_json(get_with_cookie(&pool, "/api/clans/my", Some(&cookie_a)).await?).await?;
    assert_eq!(my_a2["clan"]["level"], 2);
    assert_eq!(my_a2["clan"]["max_members"], 8);
    assert_eq!(my_a2["clan"]["coins"], 1000);
    assert_eq!(my_a2["clan"]["market_fee_discount_pct"], 10);

    // 5. Settings & color gating: purple (Lv 3) blocked on Lv 2; aqua + announcement allowed on Lv 2
    let bad_color = send(&pool, "PATCH", "/api/clans/settings", Some(&cookie_a), Some(serde_json::json!({
        "tag_color": "purple"
    }))).await?;
    assert_eq!(bad_color.status(), StatusCode::FORBIDDEN);

    let ok_settings = send(&pool, "PATCH", "/api/clans/settings", Some(&cookie_a), Some(serde_json::json!({
        "description": "Updated alpha desc",
        "announcement": "Raid tonight at 20:00",
        "tag_color": "aqua"
    }))).await?;
    assert_eq!(ok_settings.status(), StatusCode::OK);

    // 6. Avatar gating: blocked on Lv 2 (403), succeeds on Lv 3 (200) and DELETE (204)
    let png_url = format!("data:image/png;base64,{INVENTORY_ICON_PNG}");
    let av_lv2 = send(&pool, "PUT", "/api/clans/avatar", Some(&cookie_a), Some(serde_json::json!({ "data_url": png_url }))).await?;
    assert_eq!(av_lv2.status(), StatusCode::FORBIDDEN);

    sqlx::query("UPDATE clans SET level = 3 WHERE id = $1::uuid")
        .bind(&clan_a_id)
        .execute(&pool)
        .await?;
    let av_lv3 = send(&pool, "PUT", "/api/clans/avatar", Some(&cookie_a), Some(serde_json::json!({ "data_url": png_url }))).await?;
    assert_eq!(av_lv3.status(), StatusCode::OK);
    let av_del = send(&pool, "DELETE", "/api/clans/avatar", Some(&cookie_a), None).await?;
    assert_eq!(av_del.status(), StatusCode::NO_CONTENT);

    // 7. Public Top Clans ranks Clan A (Lv 3) above Clan B (Lv 1)
    let pub_res = get_with_cookie(&pool, "/api/clans", None).await?;
    assert_eq!(pub_res.status(), StatusCode::OK);
    let pub_list = body_json(pub_res).await?;
    let arr = pub_list.as_array().expect("clans array");
    let pos_a = arr.iter().position(|c| c["tag"] == tag_a).expect("clan A in public list");
    let pos_b = arr.iter().position(|c| c["tag"] == tag_b).expect("clan B in public list");
    assert!(pos_a < pos_b, "Lv 3 clan A should rank above Lv 1 clan B");

    // Teardown
    let _ = send(&pool, "POST", "/api/clans/disband", Some(&cookie_a), None).await;
    let _ = send(&pool, "POST", "/api/clans/disband", Some(&cookie_b), None).await;
    delete_player_stats(&pool, &uuid_a).await?;
    delete_player_stats(&pool, &uuid_b).await?;
    delete_user(&pool, &email_a).await?;
    delete_user(&pool, &email_b).await?;
    Ok(())
}



#[tokio::test]
async fn mutual_clan_war_requests_kill_scoreboard_and_friendly_fire() -> TestResult {
    let pool = connect().await?;
    let id = random_ip();
    let suffix = format!("{:03}", (id.bytes().fold(0u32, |a, b| a.wrapping_add(b as u32)).wrapping_mul(7)) % 900 + 100);
    let tag_a = format!("W{suffix}");
    let tag_b = format!("X{suffix}");

    let (email_a, cookie_a) = fresh_user(&pool).await?;
    let (email_b, cookie_b) = fresh_user(&pool).await?;
    let uuid_a = test_uuid(&format!("war-a-{id}"));
    let uuid_b = test_uuid(&format!("war-b-{id}"));

    let code_a = start_code(&pool, &cookie_a).await?;
    claim(&pool, &code_a, &uuid_a, "WarLeadA").await?;
    let code_b = start_code(&pool, &cookie_b).await?;
    claim(&pool, &code_b, &uuid_b, "WarLeadB").await?;

    let _ = send(&pool, "POST", "/api/clans/create", Some(&cookie_a), Some(serde_json::json!({
        "tag": tag_a, "name": format!("WarA {suffix}"), "description": "war test a"
    }))).await?;
    let _ = send(&pool, "POST", "/api/clans/create", Some(&cookie_b), Some(serde_json::json!({
        "tag": tag_b, "name": format!("WarB {suffix}"), "description": "war test b"
    }))).await?;

    // 1. Default friendly_fire is true; toggle false for clan A
    let my_a0 = body_json(get_with_cookie(&pool, "/api/clans/my", Some(&cookie_a)).await?).await?;
    assert_eq!(my_a0["clan"]["friendly_fire"], true);
    let ff_ok = send(&pool, "PATCH", "/api/clans/settings", Some(&cookie_a), Some(serde_json::json!({ "friendly_fire": false }))).await?;
    assert_eq!(ff_ok.status(), StatusCode::OK);
    let my_a1 = body_json(get_with_cookie(&pool, "/api/clans/my", Some(&cookie_a)).await?).await?;
    assert_eq!(my_a1["clan"]["friendly_fire"], false);

    // 2. Clan A declares war on B -> 202 pending mutual opt-in (NOT active yet)
    let req_war = send(&pool, "POST", "/api/clans/relation", Some(&cookie_a), Some(serde_json::json!({
        "target_tag": tag_b, "status": "war"
    }))).await?;
    assert_eq!(req_war.status(), StatusCode::ACCEPTED);

    let my_b_pending = body_json(get_with_cookie(&pool, "/api/clans/my", Some(&cookie_b)).await?).await?;
    let reqs = my_b_pending["war_requests"].as_array().expect("war_requests");
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0]["direction"], "incoming");
    let req_id = reqs[0]["id"].as_str().unwrap().to_string();

    // Challenger cannot accept its own request (403)
    let self_acc = send(&pool, "POST", &format!("/api/clans/war/{req_id}/accept"), Some(&cookie_a), None).await?;
    assert_eq!(self_acc.status(), StatusCode::FORBIDDEN);

    // Target accepts -> war becomes active
    let acc = send(&pool, "POST", &format!("/api/clans/war/{req_id}/accept"), Some(&cookie_b), None).await?;
    assert_eq!(acc.status(), StatusCode::OK);

    // 3. Record war kill via internal plugin endpoint
    let xp_before = my_a1["clan"]["xp"].as_i64().unwrap_or(0);
    let kill_res = post_internal(
        &pool,
        "/internal/clans/war-kill",
        Some(&test_service_token()),
        serde_json::json!({
            "killer_uuid": uuid_a,
            "killer_username": "WarLeadA",
            "victim_uuid": uuid_b,
            "victim_username": "WarLeadB"
        }),
        "127.0.0.1",
    ).await?;
    assert_eq!(kill_res.status(), StatusCode::OK);

    let my_a_after = body_json(get_with_cookie(&pool, "/api/clans/my", Some(&cookie_a)).await?).await?;
    let my_b_after = body_json(get_with_cookie(&pool, "/api/clans/my", Some(&cookie_b)).await?).await?;
    assert_eq!(my_a_after["clan"]["war_kills"], 1);
    assert_eq!(my_b_after["clan"]["war_deaths"], 1);
    assert!(my_a_after["clan"]["xp"].as_i64().unwrap_or(0) >= xp_before + 10);
    assert_eq!(my_a_after["war_kills_log"].as_array().map(|a| a.len()), Some(1));

    // Teardown
    let _ = send(&pool, "POST", "/api/clans/disband", Some(&cookie_a), None).await;
    let _ = send(&pool, "POST", "/api/clans/disband", Some(&cookie_b), None).await;
    delete_player_stats(&pool, &uuid_a).await?;
    delete_player_stats(&pool, &uuid_b).await?;
    delete_user(&pool, &email_a).await?;
    delete_user(&pool, &email_b).await?;
    Ok(())
}

#[tokio::test]
async fn clan_chat_antispam_and_discord_thread_sync() -> TestResult {
    let pool = connect().await?;
    let id = random_ip();
    let suffix = format!("{:03}", (id.bytes().fold(0u32, |a, b| a.wrapping_add(b as u32)).wrapping_mul(11)) % 900 + 100);
    let tag = format!("C{suffix}");

    let (email, cookie) = fresh_user(&pool).await?;
    let uuid = test_uuid(&format!("chat-{id}"));
    let code = start_code(&pool, &cookie).await?;
    claim(&pool, &code, &uuid, "ChatLead").await?;

    let _ = send(&pool, "POST", "/api/clans/create", Some(&cookie), Some(serde_json::json!({
        "tag": tag, "name": format!("ChatClan {suffix}"), "description": "chat test"
    }))).await?;

    // 1. First web message succeeds
    let m1 = send(&pool, "POST", "/api/clans/chat", Some(&cookie), Some(serde_json::json!({
        "body": "Hello clan!"
    }))).await?;
    assert_eq!(m1.status(), StatusCode::OK);
    let m1_json = body_json(m1).await?;
    let msg_id = m1_json["id"].as_i64().expect("msg id");
    let clan_id = m1_json["clan_id"].as_str().unwrap().to_string();

    // 2. Immediate second message hits 2s anti-spam cooldown -> 429
    let m2 = send(&pool, "POST", "/api/clans/chat", Some(&cookie), Some(serde_json::json!({
        "body": "Spam!"
    }))).await?;
    assert_eq!(m2.status(), StatusCode::TOO_MANY_REQUESTS);

    // 3. Discord pending lists the message, ack saves thread ID & marks synced
    let pending = body_json(get_internal(&pool, "/internal/clans/chat/discord-pending", Some(&test_service_token()), "127.0.0.1").await?).await?;
    assert!(pending.as_array().unwrap().iter().any(|m| m["id"] == msg_id));
    let thread_id: i64 = 9876543210123456;
    let ack = post_internal(
        &pool,
        "/internal/clans/chat/discord-ack",
        Some(&test_service_token()),
        serde_json::json!({
            "message_ids": [msg_id],
            "clan_id": clan_id,
            "discord_thread_id": thread_id
        }),
        "127.0.0.1",
    ).await?;
    assert_eq!(ack.status(), StatusCode::OK);

    // 4. Discord reply into thread forwards back into clan chat
    let dc_msg = post_internal(
        &pool,
        "/internal/clans/chat",
        Some(&test_service_token()),
        serde_json::json!({
            "discord_thread_id": thread_id,
            "sender_username": "DiscordUser",
            "source": "discord",
            "body": "Hi from Discord!"
        }),
        "127.0.0.1",
    ).await?;
    assert_eq!(dc_msg.status(), StatusCode::OK);

    // 5. Web chat sees both messages
    let history = body_json(get_with_cookie(&pool, "/api/clans/chat", Some(&cookie)).await?).await?;
    assert_eq!(history.as_array().map(|a| a.len()), Some(2));

    // 6. Discord roster exposes linked clan member's discord_id and drops it after disband
    let uid_row: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(&email)
        .fetch_one(&pool)
        .await?;
    let fake_discord_id = format!("999{}", suffix);
    sqlx::query(
        "INSERT INTO discord_accounts (user_id, discord_id, discord_username)
         VALUES ($1, $2, 'ChatLeadDC')
         ON CONFLICT (user_id) DO UPDATE SET discord_id = EXCLUDED.discord_id"
    )
    .bind(uid_row)
    .bind(&fake_discord_id)
    .execute(&pool)
    .await?;

    let roster = body_json(
        get_internal(&pool, "/internal/clans/chat/discord-roster", Some(&test_service_token()), "127.0.0.1").await?
    ).await?;
    let entry = roster
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["clan_id"] == clan_id)
        .expect("clan in discord roster");
    assert_eq!(entry["discord_thread_id"], thread_id);
    assert!(
        entry["member_discord_ids"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == &fake_discord_id)
    );

    // Teardown
    let _ = send(&pool, "POST", "/api/clans/disband", Some(&cookie), None).await;
    let roster_after = body_json(
        get_internal(&pool, "/internal/clans/chat/discord-roster", Some(&test_service_token()), "127.0.0.1").await?
    ).await?;
    assert!(!roster_after.as_array().unwrap().iter().any(|c| c["clan_id"] == clan_id));
    delete_player_stats(&pool, &uuid).await?;
    delete_user(&pool, &email).await?;
    Ok(())
}
