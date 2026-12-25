use super::*;

#[tokio::test]
async fn bank_account_deposit_withdraw_and_internal_actions() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let token = test_service_token();
    let random = random_id();
    let email = format!("bank_{random}@example.com").to_lowercase();
    let login = format!("bank_{random}").to_lowercase();

    register_request(&pool, "BankUser", &login, &email, "password12345").await?;
    let cookie = login_cookie(&pool, &email, "password12345").await?;
    let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1").bind(&email).fetch_one(&pool).await?;

    let uuid = test_uuid(&email);
    let code = start_code(&pool, &cookie).await?;
    claim(&pool, &code, &uuid, "BankPlayer").await?;

    // Give the player 1,000 pocket coins
    sqlx::query("INSERT INTO player_stats(uuid, username, coins) VALUES($1, 'BankPlayer', 1000)")
        .bind(&uuid)
        .execute(&pool)
        .await?;

    // Initial check: me has bank_coins = 0
    let me = body_json(send(&pool, "GET", "/api/me", Some(&cookie), None).await?).await?;
    assert_eq!(me["bank_coins"], 0);

    // Stats has bank_coins = 0, pocket = 1000
    let stats = body_json(send(&pool, "GET", "/api/stats", Some(&cookie), None).await?).await?;
    assert_eq!(stats["bank_coins"], 0);
    assert_eq!(stats["accounts"][0]["coins"], 1000);

    // 1. Web Deposit 400 coins from pocket to bank
    let deposit_res = post_session(&pool, "/api/bank/deposit", &cookie, serde_json::json!({
        "uuid": uuid,
        "amount": 400
    })).await?;
    assert_eq!(deposit_res.status(), StatusCode::OK);
    let dep_body = body_json(deposit_res).await?;
    assert_eq!(dep_body["pocket_coins"], 600);
    assert_eq!(dep_body["bank_coins"], 400);

    // Verify database directly
    let pocket = coins_of(&pool, &uuid).await?;
    let bank = bank_coins_of(&pool, &email).await?;
    assert_eq!(pocket, 600);
    assert_eq!(bank, 400);

    // Over-deposit fails with conflict
    let over_dep = post_session(&pool, "/api/bank/deposit", &cookie, serde_json::json!({
        "uuid": uuid,
        "amount": 700
    })).await?;
    assert_eq!(over_dep.status(), StatusCode::CONFLICT);

    // 2. Web Withdraw 150 coins from bank to pocket
    let withdraw_res = post_session(&pool, "/api/bank/withdraw", &cookie, serde_json::json!({
        "uuid": uuid,
        "amount": 150
    })).await?;
    assert_eq!(withdraw_res.status(), StatusCode::OK);
    let with_body = body_json(withdraw_res).await?;
    assert_eq!(with_body["pocket_coins"], 750);
    assert_eq!(with_body["bank_coins"], 250);

    // 3. Bank Ledger
    let ledger_res = send(&pool, "GET", "/api/bank/ledger", Some(&cookie), None).await?;
    assert_eq!(ledger_res.status(), StatusCode::OK);
    let ledger_arr = body_json(ledger_res).await?;
    let ledger = ledger_arr.as_array().expect("ledger array");
    assert_eq!(ledger.len(), 2);
    assert_eq!(ledger[0]["delta"], -150);
    assert_eq!(ledger[0]["balance"], 250);
    assert_eq!(ledger[0]["reason"], "web_withdraw");
    assert_eq!(ledger[1]["delta"], 400);
    assert_eq!(ledger[1]["balance"], 400);
    assert_eq!(ledger[1]["reason"], "web_deposit");

    // 4. In-Game Internal Status
    let status_res = post_internal(&pool, "/internal/bank/status", Some(&token), serde_json::json!({
        "uuid": uuid
    }), &random_ip()).await?;
    assert_eq!(status_res.status(), StatusCode::OK);
    let status_body = body_json(status_res).await?;
    assert_eq!(status_body["linked"], true);
    assert_eq!(status_body["pocket_coins"], 750);
    assert_eq!(status_body["bank_coins"], 250);

    // 5. In-Game Internal Action (deposit 200 via /bank deposit)
    let in_game_dep = post_internal(&pool, "/internal/bank/action", Some(&token), serde_json::json!({
        "uuid": uuid,
        "action": "deposit",
        "amount": 200
    }), &random_ip()).await?;
    assert_eq!(in_game_dep.status(), StatusCode::OK);
    let in_game_dep_body = body_json(in_game_dep).await?;
    assert_eq!(in_game_dep_body["success"], true);
    assert_eq!(in_game_dep_body["pocket_coins"], 550);
    assert_eq!(in_game_dep_body["bank_coins"], 450);

    // 6. In-Game Internal Action (withdraw 100 via /bank withdraw)
    let in_game_with = post_internal(&pool, "/internal/bank/action", Some(&token), serde_json::json!({
        "uuid": uuid,
        "action": "withdraw",
        "amount": 100
    }), &random_ip()).await?;
    assert_eq!(in_game_with.status(), StatusCode::OK);
    let in_game_with_body = body_json(in_game_with).await?;
    assert_eq!(in_game_with_body["success"], true);
    assert_eq!(in_game_with_body["pocket_coins"], 650);
    assert_eq!(in_game_with_body["bank_coins"], 350);

    // 7. Admin bank adjustment requires elevated session
    sqlx::query("UPDATE users SET is_admin = true WHERE id = $1").bind(user_id).execute(&pool).await?;
    let reg_bank_res = post_session(&pool, "/api/admin/bank", &cookie, serde_json::json!({
        "user_id": user_id,
        "operation": "add",
        "amount": 650
    })).await?;
    assert_eq!(reg_bank_res.status(), StatusCode::FORBIDDEN);
    elevate_test_cookie(&cookie).await;
    let admin_res = post_session(&pool, "/api/admin/bank", &cookie, serde_json::json!({
        "user_id": user_id,
        "operation": "add",
        "amount": 650
    })).await?;
    assert_eq!(admin_res.status(), StatusCode::OK);
    let admin_body = body_json(admin_res).await?;
    assert_eq!(admin_body["previous_coins"], 350);
    assert_eq!(admin_body["new_coins"], 1000);

    delete_user(&pool, &email).await?;
    drop_budget_pool(admin, pool, schema).await
}
