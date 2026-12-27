use super::*;

#[tokio::test]
async fn internal_anticheat_alert_validates_token_payload_and_logs_audit() -> TestResult {
    let pool = connect().await?;
    let token = test_service_token();
    let ip = random_ip();

    let missing = post_internal(
        &pool,
        "/internal/anticheat/alert",
        None,
        serde_json::json!({"username":"TestCheater99","check_name":"AirStuck","action":"kick","vl":4}),
        &ip,
    )
    .await?;
    assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);

    let bad_payload = post_internal(
        &pool,
        "/internal/anticheat/alert",
        Some(&token),
        serde_json::json!({"username":"","check_name":"AirStuck","action":"kick","vl":4}),
        &ip,
    )
    .await?;
    assert_eq!(bad_payload.status(), StatusCode::BAD_REQUEST);

    let ok = post_internal(
        &pool,
        "/internal/anticheat/alert",
        Some(&token),
        serde_json::json!({"username":"TestCheater99","check_name":"AirStuck","action":"kick","vl":4,"detail":"hover 2s"}),
        &ip,
    )
    .await?;
    assert_eq!(ok.status(), StatusCode::OK);

    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_log WHERE event = 'anticheat_kick' AND detail LIKE 'TestCheater99 · AirStuck%'",
    )
    .fetch_one(&pool)
    .await?;
    assert!(count >= 1);
    Ok(())
}

#[tokio::test]
async fn admin_panel_balance_management() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let random = random_id();

    // User A: Regular user
    let email_a = format!("user_{random}@example.com").to_lowercase();
    let login_a = format!("user_{random}").to_lowercase();
    register_request(&pool, "NormalUser", &login_a, &email_a, "password12345").await?;
    let cookie_a = login_cookie(&pool, &email_a, "password12345").await?;

    // User B: Admin user
    let email_b = format!("admin_{random}@example.com").to_lowercase();
    let login_b = format!("admin_{random}").to_lowercase();
    register_request(&pool, "AdminUser", &login_b, &email_b, "password12345").await?;
    sqlx::query("UPDATE users SET is_admin = true WHERE email = $1")
        .bind(&email_b)
        .execute(&pool)
        .await?;
    let cookie_b = login_cookie(&pool, &email_b, "password12345").await?;

    // Verify /api/me shows is_admin and un-elevated is_full_admin accurately
    let me_a = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie_a)).await?).await?;
    assert_eq!(me_a["is_admin"], false);
    assert_eq!(me_a["is_full_admin"], false);
    let me_b = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie_b)).await?).await?;
    assert_eq!(me_b["is_admin"], true);
    assert_eq!(me_b["is_full_admin"], false);

    // Link account to admin
    let uuid_b = test_uuid(&random_ip());
    sqlx::query("INSERT INTO minecraft_accounts(user_id, uuid, username) VALUES((SELECT id FROM users WHERE email=$1), $2, 'AdminPlayer')")
        .bind(&email_b).bind(&uuid_b).execute(&pool).await?;
    sqlx::query("INSERT INTO player_stats(uuid, username, coins) VALUES($1, 'AdminPlayer', 1000)")
        .bind(&uuid_b).execute(&pool).await?;

    // Regular user cannot access admin accounts or transactions/console history
    let res_acc_a = send(&pool, "GET", "/api/admin/accounts", Some(&cookie_a), None).await?;
    assert_eq!(res_acc_a.status(), StatusCode::FORBIDDEN);
    let res_tx_a = send(&pool, "GET", "/api/admin/transactions", Some(&cookie_a), None).await?;
    assert_eq!(res_tx_a.status(), StatusCode::FORBIDDEN);
    let res_elev_a = send(&pool, "POST", "/api/admin/session", Some(&cookie_a), Some(serde_json::json!({
        "passphrase": "wrong"
    }))).await?;
    assert_eq!(res_elev_a.status(), StatusCode::FORBIDDEN);

    // Regular admin can access read-only admin accounts, console history, and transactions
    let res_acc_b = send(&pool, "GET", "/api/admin/accounts", Some(&cookie_b), None).await?;
    assert_eq!(res_acc_b.status(), StatusCode::OK);
    let accounts_json = body_json(res_acc_b).await?;
    let list = accounts_json.as_array().expect("accounts array");
    assert!(!list.is_empty());
    assert_eq!(list[0]["uuid"], uuid_b);
    assert_eq!(list[0]["username"], "AdminPlayer");
    assert_eq!(list[0]["coins"], 1000);
    assert_eq!(list[0]["is_self"], true);

    let res_hist_b = send(&pool, "GET", "/api/admin/console/history", Some(&cookie_b), None).await?;
    assert_eq!(res_hist_b.status(), StatusCode::OK);
    let res_tx_b = send(&pool, "GET", "/api/admin/transactions", Some(&cookie_b), None).await?;
    assert_eq!(res_tx_b.status(), StatusCode::OK);

    // Regular admin WITHOUT full-admin elevation CANNOT execute commands or adjust balances
    let res_adj_reg = send(&pool, "POST", "/api/admin/balance", Some(&cookie_b), Some(serde_json::json!({
        "uuid": uuid_b,
        "operation": "add",
        "amount": 5000
    }))).await?;
    assert_eq!(res_adj_reg.status(), StatusCode::FORBIDDEN);
    let res_cmd_reg = send(&pool, "POST", "/api/admin/console/execute", Some(&cookie_b), Some(serde_json::json!({
        "command": "list"
    }))).await?;
    assert_eq!(res_cmd_reg.status(), StatusCode::FORBIDDEN);
    let res_bad_pass = send(&pool, "POST", "/api/admin/session", Some(&cookie_b), Some(serde_json::json!({
        "passphrase": "wrong-passphrase"
    }))).await?;
    assert_eq!(res_bad_pass.status(), StatusCode::NOT_FOUND);

    // Regular user cannot adjust balance
    let res_adj_a = send(&pool, "POST", "/api/admin/balance", Some(&cookie_a), Some(serde_json::json!({
        "uuid": uuid_b,
        "operation": "add",
        "amount": 5000
    }))).await?;
    assert_eq!(res_adj_a.status(), StatusCode::FORBIDDEN);

    // Elevate admin session -> is_full_admin becomes true
    elevate_test_cookie(&cookie_b).await;
    let me_b_full = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie_b)).await?).await?;
    assert_eq!(me_b_full["is_full_admin"], true);

    // Full admin adds coins
    let res_add = send(&pool, "POST", "/api/admin/balance", Some(&cookie_b), Some(serde_json::json!({
        "uuid": uuid_b,
        "operation": "add",
        "amount": 50000
    }))).await?;
    assert_eq!(res_add.status(), StatusCode::OK);
    let add_json = body_json(res_add).await?;
    assert_eq!(add_json["previous_coins"], 1000);
    assert_eq!(add_json["new_coins"], 51000);

    // Regular admin can see the positive admin coin grant flagged in transactions
    let tx_admin_json = body_json(send(&pool, "GET", "/api/admin/transactions?only_admin=true", Some(&cookie_b), None).await?).await?;
    let tx_arr = tx_admin_json.as_array().expect("transactions array");
    assert!(tx_arr.iter().any(|row| row["delta"] == 50000 && row["is_admin_grant"] == true));

    let cur_coins: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid=$1").bind(&uuid_b).fetch_one(&pool).await?;
    assert_eq!(cur_coins, 51000);

    // Admin sets coins
    let res_set = send(&pool, "POST", "/api/admin/balance", Some(&cookie_b), Some(serde_json::json!({
        "uuid": uuid_b,
        "operation": "set",
        "amount": 1000000
    }))).await?;
    assert_eq!(res_set.status(), StatusCode::OK);
    let set_json = body_json(res_set).await?;
    assert_eq!(set_json["previous_coins"], 51000);
    assert_eq!(set_json["new_coins"], 1000000);

    // Admin subtracts coins
    let res_sub = send(&pool, "POST", "/api/admin/balance", Some(&cookie_b), Some(serde_json::json!({
        "uuid": uuid_b,
        "operation": "subtract",
        "amount": 250000
    }))).await?;
    assert_eq!(res_sub.status(), StatusCode::OK);
    let sub_json = body_json(res_sub).await?;
    assert_eq!(sub_json["previous_coins"], 1000000);
    assert_eq!(sub_json["new_coins"], 750000);

    let final_coins: i64 = sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid=$1").bind(&uuid_b).fetch_one(&pool).await?;
    assert_eq!(final_coins, 750000);

    // Dropping elevation returns session back to regular admin
    let res_drop = send(&pool, "DELETE", "/api/admin/session", Some(&cookie_b), None).await?;
    assert_eq!(res_drop.status(), StatusCode::OK);
    let res_adj_after_drop = send(&pool, "POST", "/api/admin/balance", Some(&cookie_b), Some(serde_json::json!({
        "uuid": uuid_b,
        "operation": "add",
        "amount": 100
    }))).await?;
    assert_eq!(res_adj_after_drop.status(), StatusCode::FORBIDDEN);

    delete_user(&pool, &email_a).await?;
    delete_user(&pool, &email_b).await?;
    drop_budget_pool(admin, pool, schema).await
}

#[test]
fn owner_login_allowlist_defaults_to_empty_when_unset() {
    // Without ADMIN_OWNER_LOGINS set in the environment, no hardcoded owner login is granted.
    if std::env::var("ADMIN_OWNER_LOGINS").map_or(true, |v| v.trim().is_empty()) {
        assert!(!is_owner_login("danila_teenager"));
        assert!(!is_owner_login("Danila_Teenager"));
        assert!(!is_owner_login("cyclicoff"));
    }
    assert!(!is_owner_login(""));
}

#[tokio::test]
async fn admin_panel_telemetry_console_and_moderation() -> TestResult {
    let _turn = ADMIN_STATE_TURN.lock().await;
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let token = test_service_token();
    let random = random_id();

    let email = format!("admin_{random}@example.com").to_lowercase();
    let login = format!("admin_{random}").to_lowercase();
    register_request(&pool, "AdminUser", &login, &email, "password12345").await?;
    let cookie = login_cookie(&pool, &email, "password12345").await?;
    let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email).fetch_one(&pool).await?;

    // 1. Initially non-admin receives 403 on admin endpoints
    let metrics_forbidden = send(&pool, "GET", "/api/admin/metrics", Some(&cookie), None).await?;
    assert_eq!(metrics_forbidden.status(), StatusCode::FORBIDDEN);

    let kick_forbidden = send(&pool, "POST", "/api/admin/moderation/kick", Some(&cookie), Some(serde_json::json!({
        "username": "Player1"
    }))).await?;
    assert_eq!(kick_forbidden.status(), StatusCode::FORBIDDEN);

    // 2. Grant admin rights
    sqlx::query("UPDATE users SET is_admin = true WHERE id = $1").bind(user_id).execute(&pool).await?;

    // 3. Minecraft server reports metrics, console logs, and online players via internal sync
    let sync_req = serde_json::json!({
        "tps": [19.95, 20.0, 20.0],
        "ram_used_mb": 1500,
        "ram_total_mb": 2048,
        "ram_max_mb": 4096,
        "server_version": "Purpur 1.21.4",
        "online_players": [
            {
                "uuid": "00000000-0000-0000-0000-000000000001",
                "username": "OnlineSteve",
                "ping": 42,
                "world": "world",
                "x": 120,
                "y": 64,
                "z": -350,
                "health": 20.0,
                "is_muted": false
            }
        ],
        "console_logs": [
            "[INFO] OnlineSteve logged in with entity id 42",
            "[INFO] Server loaded 100 chunks"
        ],
        "command_results": []
    });

    let sync_res = post_internal(&pool, "/internal/admin/sync", Some(&token), sync_req, &random_ip()).await?;
    assert_eq!(sync_res.status(), StatusCode::OK);

    // 4. Admin reads metrics via web endpoint
    let metrics_ok = send(&pool, "GET", "/api/admin/metrics", Some(&cookie), None).await?;
    assert_eq!(metrics_ok.status(), StatusCode::OK);
    let m_json = body_json(metrics_ok).await?;
    assert_eq!(m_json["is_live"], true);
    assert_eq!(m_json["online_count"], 1);
    assert_eq!(m_json["online_players"][0]["username"], "OnlineSteve");
    assert_eq!(m_json["ram_used_mb"], 1500);

    // 5. Admin reads console logs
    let logs_res = send(&pool, "GET", "/api/admin/console/logs", Some(&cookie), None).await?;
    assert_eq!(logs_res.status(), StatusCode::OK);
    let logs_arr = body_json(logs_res).await?;
    assert!(logs_arr.as_array().unwrap().len() >= 2);

    // 5b. A fourth TPS window (Purpur reports 1m/5m/15m plus its own) must not cost
    // the whole report — a rejected sync is exactly what left the dashboard blank.
    let four_windows = serde_json::json!({
        "tps": [19.5, 19.7, 19.9, 20.0],
        "ram_used_mb": 1500,
        "server_version": "Purpur 26.3",
        "online_players": [],
        "console_logs": [],
        "command_results": []
    });
    let four_res = post_internal(&pool, "/internal/admin/sync", Some(&token), four_windows, &random_ip()).await?;
    assert_eq!(four_res.status(), StatusCode::OK);
    let four_metrics = body_json(send(&pool, "GET", "/api/admin/metrics", Some(&cookie), None).await?).await?;
    assert_eq!(four_metrics["tps"], serde_json::json!([19.5, 19.7, 19.9]));

    // Fewer windows than the dashboard draws keeps the neutral value for the rest.
    let two_windows = serde_json::json!({ "tps": [18.0, 18.5] });
    let two_res = post_internal(&pool, "/internal/admin/sync", Some(&token), two_windows, &random_ip()).await?;
    assert_eq!(two_res.status(), StatusCode::OK);
    let two_metrics = body_json(send(&pool, "GET", "/api/admin/metrics", Some(&cookie), None).await?).await?;
    assert_eq!(two_metrics["tps"], serde_json::json!([18.0, 18.5, 20.0]));

    // 6. Admin executes moderation ban
    let ban_res = send(&pool, "POST", "/api/admin/moderation/ban", Some(&cookie), Some(serde_json::json!({
        "username": "GrieferSteve",
        "reason": "Griefing bases",
        "duration_seconds": 3600
    }))).await?;
    assert_eq!(ban_res.status(), StatusCode::OK);

    // 7. Check moderation list
    let mod_list_res = send(&pool, "GET", "/api/admin/moderation/list", Some(&cookie), None).await?;
    assert_eq!(mod_list_res.status(), StatusCode::OK);
    let mod_json = body_json(mod_list_res).await?;
    let bans_arr = mod_json["bans"].as_array().unwrap();
    assert_eq!(bans_arr.len(), 1);
    assert_eq!(bans_arr[0]["username"], "GrieferSteve");

    // 8. Next internal sync should return the pending moderation action to the plugin
    let sync_req2 = serde_json::json!({
        "command_results": []
    });
    let sync_res2 = post_internal(&pool, "/internal/admin/sync", Some(&token), sync_req2, &random_ip()).await?;
    assert_eq!(sync_res2.status(), StatusCode::OK);
    let sync2_body = body_json(sync_res2).await?;
    let pending_mods = sync2_body["pending_moderations"].as_array().unwrap();
    assert_eq!(pending_mods.len(), 1);
    assert_eq!(pending_mods[0]["action"], "ban");
    assert_eq!(pending_mods[0]["target_username"], "GrieferSteve");

    delete_user(&pool, &email).await?;
    drop_budget_pool(admin, pool, schema).await
}

#[test]
fn trout_achievements_unlock_powers_of_ten_and_specials() {
    let (ach1, new1) = evaluate_trout_achievements(1, 0, false, &[]);
    assert_eq!(ach1, vec!["clicks_1"]);
    assert_eq!(new1, vec!["clicks_1"]);

    let (ach2, new2) = evaluate_trout_achievements(1_050, 1, true, &ach1);
    assert_eq!(new2, vec!["clicks_10", "clicks_100", "clicks_1000", "fast_combo", "golden_trout"]);
    assert_eq!(ach2.len(), 6);

    let (ach3, new3) = evaluate_trout_achievements(10_000_000, 1, false, &ach2);
    assert_eq!(
        new3,
        vec!["clicks_10000", "clicks_100000", "clicks_1000000", "clicks_10000000"]
    );
    assert_eq!(ach3.len(), 10);
}

#[tokio::test]
async fn trout_easter_egg_endpoints_persist_and_unlock() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let random = random_id();
    let email = format!("trout_{random}@example.com").to_lowercase();
    let login = format!("trout_{random}").to_lowercase();
    register_request(&pool, "TroutTester", &login, &email, "password12345").await?;
    let cookie = login_cookie(&pool, &email, "password12345").await?;

    let unauth = send(&pool, "GET", "/api/easter/trout", None, None).await?;
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    let initial = send(&pool, "GET", "/api/easter/trout", Some(&cookie), None).await?;
    assert_eq!(initial.status(), StatusCode::OK);
    let initial_json = body_json(initial).await?;
    assert_eq!(initial_json["clicks"], 0);
    assert_eq!(initial_json["golden_hits"], 0);
    assert_eq!(initial_json["achievements"], serde_json::json!([]));

    let bad = send(
        &pool,
        "POST",
        "/api/easter/trout/click",
        Some(&cookie),
        Some(serde_json::json!({ "delta": 0 })),
    )
    .await?;
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);

    let click_res = send(
        &pool,
        "POST",
        "/api/easter/trout/click",
        Some(&cookie),
        Some(serde_json::json!({ "delta": 12, "golden": 1, "fast_combo": true })),
    )
    .await?;
    assert_eq!(click_res.status(), StatusCode::OK);
    let click_json = body_json(click_res).await?;
    assert_eq!(click_json["clicks"], 12);
    assert_eq!(click_json["golden_hits"], 1);
    assert_eq!(
        click_json["newly_unlocked"],
        serde_json::json!(["clicks_1", "clicks_10", "fast_combo", "golden_trout"])
    );

    let reloaded = send(&pool, "GET", "/api/easter/trout", Some(&cookie), None).await?;
    assert_eq!(reloaded.status(), StatusCode::OK);
    let reloaded_json = body_json(reloaded).await?;
    assert_eq!(reloaded_json["clicks"], 12);
    assert_eq!(reloaded_json["golden_hits"], 1);
    assert_eq!(reloaded_json["newly_unlocked"], serde_json::json!([]));

    let lb_res = send(&pool, "GET", "/api/easter/trout/leaderboard", Some(&cookie), None).await?;
    assert_eq!(lb_res.status(), StatusCode::OK);
    let lb_json = body_json(lb_res).await?;
    let entries = lb_json.as_array().expect("leaderboard array");
    let self_entry = entries
        .iter()
        .find(|e| e["is_self"] == serde_json::json!(true))
        .expect("self entry in leaderboard");
    assert_eq!(self_entry["clicks"], 12);
    assert_eq!(self_entry["golden_hits"], 1);
    assert_eq!(self_entry["achievements_count"], 4);

    delete_user(&pool, &email).await?;
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn staff_cannot_act_against_their_equals_or_the_owner() -> TestResult {
    let _turn = ADMIN_STATE_TURN.lock().await;
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let (_, admin_a, _) = staff_test_user(&pool, "RankAdminA", "admin").await?;
    let (admin_b_id, _, admin_b_uuid) = staff_test_user(&pool, "RankAdminB", "admin").await?;
    let (_, moder, _) = staff_test_user(&pool, "RankModer", "moderator").await?;
    let (moder_b_id, _, _) = staff_test_user(&pool, "RankModerB", "moderator").await?;
    let (player_id, _, _) = staff_test_user(&pool, "RankPlayer", "player").await?;

    let kick = |cookie: String, body: serde_json::Value| {
        let pool = pool.clone();
        async move { send(&pool, "POST", "/api/admin/moderation/kick", Some(&cookie), Some(body)).await.map(|r| r.status()) }
    };
    assert_eq!(kick(moder.clone(), serde_json::json!({ "username": "RankPlayer" })).await?, StatusCode::OK);
    assert_eq!(kick(moder.clone(), serde_json::json!({ "username": "RankModerB" })).await?, StatusCode::FORBIDDEN);
    assert_eq!(kick(admin_a.clone(), serde_json::json!({ "username": "RankModerB" })).await?, StatusCode::OK);
    assert_eq!(kick(admin_a.clone(), serde_json::json!({ "username": "rankadminb" })).await?, StatusCode::FORBIDDEN);
    // The UUID counts even when the typed name belongs to nobody.
    assert_eq!(kick(admin_a.clone(), serde_json::json!({ "username": "Nobody", "uuid": admin_b_uuid })).await?, StatusCode::FORBIDDEN);

    let ban = |id: i64, minutes: i64| {
        let (pool, cookie) = (pool.clone(), admin_a.clone());
        async move {
            send(&pool, "POST", &format!("/api/admin/security/users/{id}/ban"), Some(&cookie),
                Some(serde_json::json!({ "reason": "test", "duration_minutes": minutes }))).await.map(|r| r.status())
        }
    };
    assert_eq!(ban(admin_b_id, 60).await?, StatusCode::FORBIDDEN);
    assert_eq!(ban(player_id, 0).await?, StatusCode::BAD_REQUEST);
    assert_eq!(ban(player_id, 60).await?, StatusCode::OK);
    assert_eq!(ban(moder_b_id, 60).await?, StatusCode::OK);
    let sessions = send(&pool, "DELETE", &format!("/api/admin/security/users/{admin_b_id}/sessions"), Some(&admin_a), None).await?;
    assert_eq!(sessions.status(), StatusCode::FORBIDDEN);
    assert_eq!(events_named(&pool, "staff_action_refused").await?.len(), 5);

    // A mute by an admin is not a moderator's to lift.
    let mute = |cookie: String, action: &'static str| {
        let pool = pool.clone();
        async move {
            send(&pool, "POST", &format!("/api/admin/moderation/{action}"), Some(&cookie),
                Some(serde_json::json!({ "username": "RankPlayer", "duration_seconds": 600 }))).await.map(|r| r.status())
        }
    };
    assert_eq!(mute(admin_a.clone(), "mute").await?, StatusCode::OK);
    assert_eq!(mute(moder.clone(), "unmute").await?, StatusCode::FORBIDDEN);
    assert_eq!(mute(admin_a.clone(), "unmute").await?, StatusCode::OK);

    // The owner's unlocked session may.
    elevate_test_cookie(&admin_a).await;
    assert_eq!(ban(admin_b_id, 60).await?, StatusCode::OK);
    let mut state = GLOBAL_ADMIN_STATE.write().await;
    state.pending_moderation_actions.clear();
    drop(state);
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn admin_sync_repeats_unconfirmed_actions_and_never_sends_empty_ban_lists() -> TestResult {
    let _turn = ADMIN_STATE_TURN.lock().await;
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let (_, cookie, _) = staff_test_user(&pool, "SyncAdmin", "admin").await?;
    let sync = |body: serde_json::Value| {
        let pool = pool.clone();
        async move { post_internal(&pool, "/internal/admin/sync", Some(&test_service_token()), body, &random_ip()).await }
    };
    body_json(sync(serde_json::json!({})).await?).await?;
    let ban = send(&pool, "POST", "/api/admin/moderation/ban", Some(&cookie), Some(serde_json::json!({ "username": "SyncGriefer" }))).await?;
    assert_eq!(ban.status(), StatusCode::OK);

    // The answer was lost: the same action, with the same id, comes again.
    let first = body_json(sync(serde_json::json!({ "received_ids": [] })).await?).await?;
    let again = body_json(sync(serde_json::json!({ "received_ids": [] })).await?).await?;
    let id = first["pending_moderations"][0]["id"].clone();
    assert_eq!(again["pending_moderations"][0]["id"], id);
    assert_eq!(first["active_bans"], serde_json::json!(["syncgriefer"]));
    let confirmed = body_json(sync(serde_json::json!({ "received_ids": [id] })).await?).await?;
    assert_eq!(confirmed["pending_moderations"], serde_json::json!([]));

    // Joins and leaves come from comparing two reports.
    let player = serde_json::json!({ "uuid": test_uuid("sync-joiner"), "username": "Joiner", "ping": 1, "world": "world",
        "x": 0, "y": 0, "z": 0, "health": 20.0, "is_muted": false });
    sync(serde_json::json!({ "online_players": [player] })).await?;
    sync(serde_json::json!({ "console_logs": ["[ERROR] Could not save region 12", "[ERROR] Could not save region 13", "[INFO] fine"] })).await?;
    assert_eq!(events_named(&pool, "player_joined").await?.len(), 1);
    assert_eq!(events_named(&pool, "player_left").await?.len(), 1);
    assert_eq!(events_named(&pool, "game_error").await?, ["Could not save region 12"]);

    // A database failure must be an error, not "nobody is banned". The queued action
    // is still there afterwards.
    send(&pool, "POST", "/api/admin/moderation/kick", Some(&cookie), Some(serde_json::json!({ "username": "SyncGriefer" }))).await?;
    sqlx::query("ALTER TABLE player_bans RENAME TO player_bans_gone").execute(&pool).await?;
    assert_eq!(sync(serde_json::json!({ "received_ids": [] })).await?.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let errors = events_named(&pool, "server_error").await?;
    assert!(errors.iter().any(|e| e.contains("POST /internal/admin/sync -> 500") && e.contains("player_bans")), "{errors:?}");
    sqlx::query("ALTER TABLE player_bans_gone RENAME TO player_bans").execute(&pool).await?;
    let recovered = body_json(sync(serde_json::json!({})).await?).await?;
    assert_eq!(recovered["pending_moderations"][0]["action"], "kick");
    assert_eq!(recovered["active_bans"], serde_json::json!(["syncgriefer"]));
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn actions_are_logged_and_admins_can_filter_them() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let token = test_service_token();
    let (_, admin_cookie, _) = staff_test_user(&pool, "LogAdmin", "admin").await?;
    let (player_id, cookie, uuid) = staff_test_user(&pool, "LogPlayer", "player").await?;
    send_service_get(&pool, "/internal/telegram/audit/poll", &token).await?;

    let deposit = |amount: i64| serde_json::json!({ "uuid": uuid, "amount": amount, "password": "never-logged" });
    assert_eq!(post_session(&pool, "/api/bank/deposit", &cookie, deposit(40)).await?.status(), StatusCode::OK);
    // A refused action is not an action.
    assert_eq!(post_session(&pool, "/api/bank/deposit", &cookie, deposit(1_000_000)).await?.status(), StatusCode::CONFLICT);
    let (user, category, detail): (Option<i64>, String, String) =
        sqlx::query_as("SELECT user_id, category, detail FROM audit_log WHERE event = 'bank_deposit'").fetch_one(&pool).await?;
    assert_eq!((user, category.as_str()), (Some(player_id), "economy"));
    assert_eq!(detail, format!("amount=40 uuid={uuid}"));

    audit(&pool, "backup_failed", None, Some("disk full"), None).await?;
    let list = |query: &'static str| {
        let (pool, cookie) = (pool.clone(), admin_cookie.clone());
        async move {
            let body = body_json(get_with_cookie(&pool, &format!("/api/admin/security/audit?{query}"), Some(&cookie)).await?).await?;
            let names: Vec<String> = body["entries"].as_array().unwrap().iter().map(|e| e["event"].as_str().unwrap().to_owned()).collect();
            Ok::<_, Box<dyn std::error::Error>>((names, body["events"].clone()))
        }
    };
    assert_eq!(list("category=economy").await?.0, ["bank_deposit"]);
    let (problems, known) = list("problems=true").await?;
    assert_eq!(problems, ["backup_failed"]);
    assert!(known.as_array().unwrap().contains(&serde_json::json!("login_success")), "{known}");
    assert_eq!(get_with_cookie(&pool, "/api/admin/security/audit", Some(&cookie)).await?.status(), StatusCode::FORBIDDEN);

    let recent = body_json(post_internal(&pool, "/internal/telegram/audit/recent", Some(&token), serde_json::json!({ "filter": "problems" }), &random_ip()).await?).await?;
    assert_eq!(recent["events"][0]["event"], "backup_failed");
    assert_eq!(recent["events"][0]["level"], "error");
    sqlx::query("UPDATE audit_log SET at = now() - interval '1 minute'").execute(&pool).await?;
    let polled = send_service_get(&pool, "/internal/telegram/audit/poll", &token).await?;
    assert!(polled["events"].as_array().unwrap().iter().any(|e| e["event"] == "bank_deposit" && e["category"] == "economy"));
    drop_budget_pool(admin, pool, schema).await
}
