use super::*;

#[tokio::test]
async fn concurrent_link_issuance_leaves_only_one_redeemable_code() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    // Hold the user lock so all issuers arrive before any can insert a code.
    let mut gate = pool.begin().await?;
    sqlx::query("SELECT id FROM users WHERE email = $1 FOR UPDATE")
        .bind(&email).fetch_one(&mut *gate).await?;
    let starts = async {
        tokio::join!(
            send(&pool, "POST", "/api/link/start", Some(&cookie), None),
            send(&pool, "POST", "/api/link/start", Some(&cookie), None),
            send(&pool, "POST", "/api/link/start", Some(&cookie), None)
        )
    };
    let release = async {
        // Release only once the other transactions have reached the database.
        for _ in 0..100 {
            let waiting: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database()
                 AND wait_event_type = 'Lock' AND query LIKE 'SELECT id FROM users WHERE id = $1 FOR UPDATE%'"
            ).fetch_one(&pool).await?;
            if waiting >= 3 { break; }
            // No timer feature is needed; this yields through the DB between checks.
        }
        gate.commit().await
    };
    let ((first, second, third), released) = tokio::join!(starts, release);
    released?;
    let mut statuses = Vec::new();
    let mut claims = Vec::new();
    for response in [first?, second?, third?] {
        statuses.push(response.status());
        if response.status() == StatusCode::OK {
            let body = body_json(response).await?;
            claims.push(claim(&pool, body["code"].as_str().unwrap_or_default(), &test_uuid(&email), "Notch").await?);
        }
    }
    delete_user(&pool, &email).await?;
    assert!(statuses.iter().all(|status| *status == StatusCode::OK));
    assert_eq!(claims.iter().filter(|status| **status == StatusCode::OK).count(), 1);
    assert_eq!(claims.iter().filter(|status| **status == StatusCode::NOT_FOUND).count(), 2);
    Ok(())
}

#[tokio::test]
async fn coins_reports_are_idempotent_and_balances_are_private() -> TestResult {
    let pool = connect().await?;
    let uuid = test_uuid(&random_ip());
    let report_id = test_uuid(&random_ip());
    let token = test_service_token();
    let body = serde_json::json!({ "report_id": report_id,
        "players": [stats_player(&uuid, "Miner", 10, 0, 7)] });
    let ip = random_ip();
    let (first, retry) = tokio::join!(
        post_internal(&pool, "/internal/stats/report", Some(&token), body.clone(), &ip),
        post_internal(&pool, "/internal/stats/report", Some(&token), body.clone(), &ip)
    );
    let mut changed = body.clone();
    changed["players"][0]["blocks_broken"] = serde_json::json!(99);
    let conflict = post_internal(&pool, "/internal/stats/report", Some(&token), changed, &ip).await?;
    let input = serde_json::json!({ "uuid": uuid.to_uppercase() });
    let missing = post_internal(&pool, "/internal/balance", None, input.clone(), &ip).await?;
    let wrong = post_internal(&pool, "/internal/balance", Some("wrong"), input.clone(), &ip).await?;
    let balance = post_internal(&pool, "/internal/balance", Some(&token), input, &ip).await?;
    let cache = balance.headers().get(header::CACHE_CONTROL).cloned();
    let balance_status = balance.status();
    let bytes = axum::body::to_bytes(balance.into_body(), 1024).await?;
    let invalid = post_internal(&pool, "/internal/balance", Some(&token), serde_json::json!({"uuid":"bad"}), &ip).await?;
    let unknown = post_internal(&pool, "/internal/balance", Some(&token), serde_json::json!({"uuid":test_uuid(&random_ip())}), &ip).await?;
    let zero = axum::body::to_bytes(unknown.into_body(), 1024).await?;
    let stored: (i64, i64) = sqlx::query_as("SELECT coins, blocks_broken FROM player_stats WHERE uuid = $1")
        .bind(&uuid).fetch_one(&pool).await?;
    delete_player_stats(&pool, &uuid).await?;
    sqlx::query("DELETE FROM stats_reports WHERE report_id = $1").bind(&report_id).execute(&pool).await?;
    assert_eq!(first?.status(), StatusCode::OK);
    assert_eq!(retry?.status(), StatusCode::OK);
    assert_eq!(conflict.status(), StatusCode::CONFLICT);
    assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);
    assert_eq!(balance_status, StatusCode::OK);
    assert_eq!(cache.unwrap(), "no-store");
    assert_eq!(&bytes[..], b"0");
    assert_eq!(&zero[..], b"0");
    assert_eq!(stored, (0, 7));
    Ok(())
}

#[test]
fn plugin_ships_the_current_rules() -> TestResult {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("plugin/src/main/resources/game-rules.json");
    let current = serde_json::to_string_pretty(&game_rules())? + "\n";
    if std::env::var("UPDATE_GAME_RULES").is_ok() {
        std::fs::write(&path, &current)?;
    }
    assert_eq!(std::fs::read_to_string(&path)?, current,
        "a rule changed: run UPDATE_GAME_RULES=1 cargo test plugin_ships_the_current_rules");
    Ok(())
}

#[tokio::test]
async fn rules_are_public_and_the_plugin_route_needs_its_token() -> TestResult {
    let pool = connect().await?;
    let answer = send(&pool, "GET", "/api/rules", None, None).await?;
    assert_eq!(answer.status(), StatusCode::OK);
    let rules = body_json(answer).await?;
    assert_eq!(rules["private"]["prices"], serde_json::json!(PRIVATE_BLOCK_PRICES));
    assert_eq!(rules["fuel"]["radius_on_map"][1][3], 128);
    assert_eq!(send(&pool, "GET", "/internal/rules", None, None).await?.status(), StatusCode::UNAUTHORIZED);
    Ok(())
}

#[test]
fn economy_fees_cannot_be_avoided_by_splitting_sales() {
    for bps in [0, 25, 100, 200, 500] {
        let mut gross = 0;
        let mut paid = 0;
        for amount in [1, 1, 2, 3, 17, 100, 230, 999] {
            let fee = market_commission(gross, amount, bps);
            assert!((0..=amount).contains(&fee));
            gross += amount;
            paid += fee;
            assert_eq!(paid, market_commission(0, gross, bps));
        }
    }
    assert_eq!(market_commission(0, 10_000, 500), 500);
    assert_eq!(market_commission(0, 10_000, 0), 0);
}

#[test]
fn economy_progression_does_not_reset_when_coins_are_spent() {
    assert_eq!(contract_terms(0, 2), (10, 500));
    assert!(contract_terms(100_000, 0).0 > contract_terms(0, 0).0);
    assert!(contract_terms(200_000, 0).0 > contract_terms(100_000, 0).0);
    assert_eq!(contract_terms(10_000, -2).1, 600);
    assert_eq!(contract_terms(10_000, 2).1, 400);
    assert_eq!(contract_terms(i64::MAX, 2).0, 2000);
}

#[test]
fn economy_game_variants_publish_the_actual_probabilities_and_keep_a_margin() {
    for level in -2..=2 {
        assert!((9000..9500).contains(&chest_rtp_at(level)));
        assert_eq!(
            chest_diamond_rolls(level),
            (CHEST_SINGLE_DIAMOND_ROLLS as i64 - i64::from(level) * 33) as u64
        );
        for preset in &MINES_PRESETS {
            let safe = mines_safe_cells(preset.mines);
            let (iron, gold, _) = mines_ores(preset.mines);
            let adjustment =
                -(level as i128) * 10 * (preset.boost_gold - preset.boost_iron) as i128;
            let sum = (iron as i128 * preset.boost_iron as i128
                + gold as i128 * preset.boost_gold as i128
                + preset.boost_diamond as i128)
                * 100
                + adjustment;
            let mut survival = 1_000_000_000_000i128;
            let mut best = 0;
            for k in 1..=safe {
                survival = survival * (safe - k + 1) as i128 / (26 - k) as i128;
                if k >= 2 {
                    let expected =
                        survival * (100 * safe as i128 * 100 + k as i128 * sum) * 10000
                            / (1_000_000_000_000i128 * 100 * safe as i128 * 100);
                    best = best.max(expected);
                    assert!(expected < 10000);
                    if k == 2 {
                        assert!((expected - mines_rtp_at(preset, level) as i128).abs() <= 1);
                    }
                }
            }
            assert!((best - mines_rtp_at(preset, level) as i128).abs() <= 1);
            for _ in 0..10 {
                let state = new_mines_state_at(preset, level).unwrap();
                assert_eq!(state.board.len(), 25);
                assert_eq!(
                    state.board.iter().filter(|c| c.as_str() == "tnt").count(),
                    preset.mines
                );
                assert_eq!(
                    state
                        .board
                        .iter()
                        .filter(|c| c.as_str() == "diamond")
                        .count(),
                    1
                );
                assert_eq!(state.economy_level, level);
            }
        }
    }
    assert_eq!(chest_rtp_at(0), chest_rtp_x10000());
}

#[test]
fn newcomer_min_allowance_floor_prevents_zero_funded_reward() {
    assert_eq!(ECONOMY_NEWCOMER_MIN_ALLOWANCE, 500);
    assert_eq!(0i64.max(ECONOMY_NEWCOMER_MIN_ALLOWANCE), 500);
    assert_eq!(1_200i64.max(ECONOMY_NEWCOMER_MIN_ALLOWANCE), 1_200);
}

#[test]
fn rebalanced_pickaxe_and_repair_prices_match_spec() {
    assert_eq!(MINER_PICKAXE_PRICES, [200, 1_800, 9_500, 24_000]);
    assert_eq!(ECONOMY_REPAIR_PRICE, 35);
    assert_eq!(ECONOMY_GOLD_REPAIR_PRICE, 50);
    assert_eq!(ECONOMY_DIAMOND_REPAIR_PRICE, 200);
    assert_eq!(ECONOMY_NETHERITE_REPAIR_PRICE, 600);
    assert_eq!(ECONOMY_NETHERITE_REPAIR_PRICE * 4, 2_400);
}

#[tokio::test]
async fn economy_grants_and_contract_reports_are_atomic_and_idempotent() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let uuid = test_uuid(&random_ip());
    let token = test_service_token();
    let ip = random_ip();
    let identity = serde_json::json!({"uuid":uuid,"username":"Hunter"});
    let missing = post_internal(
        &pool,
        "/internal/economy/session",
        None,
        identity.clone(),
        &ip,
    )
    .await?;
    assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);
    let (a, b) = tokio::join!(
        post_internal(
            &pool,
            "/internal/economy/session",
            Some(&token),
            identity.clone(),
            &ip
        ),
        post_internal(
            &pool,
            "/internal/economy/session",
            Some(&token),
            identity.clone(),
            &ip
        )
    );
    assert_eq!(a?.status(), StatusCode::OK);
    assert_eq!(b?.status(), StatusCode::OK);
    assert_eq!(coins_of(&pool, &uuid).await?, 100);
    let mut accept = identity.clone();
    accept["start"] = serde_json::json!(true);
    let (a, b) = tokio::join!(
        post_internal(
            &pool,
            "/internal/economy/contract",
            Some(&token),
            accept.clone(),
            &ip
        ),
        post_internal(
            &pool,
            "/internal/economy/contract",
            Some(&token),
            accept.clone(),
            &ip
        )
    );
    let a = body_json(a?).await?;
    let b = body_json(b?).await?;
    assert_eq!(a, b);
    assert_eq!(a["reward"], 150);
    assert_eq!(a["xp"], 0);assert_eq!(a["kind"],"starter_wood");
    let day: String = sqlx::query_scalar("SELECT current_date::text")
        .fetch_one(&pool)
        .await?;
    let id = test_uuid(&random_ip());
    let report = serde_json::json!({"id":id,"uuid":uuid,"username":"Hunter","days":[{"day":day,"active_seconds":300,"kills":0,"wood_collected":16,"contract_id":a["id"]}]});
    let (one, two) = tokio::join!(
        post_internal(
            &pool,
            "/internal/economy/report",
            Some(&token),
            report.clone(),
            &ip
        ),
        post_internal(
            &pool,
            "/internal/economy/report",
            Some(&token),
            report.clone(),
            &ip
        )
    );
    assert_eq!(one?.status(), StatusCode::OK);
    assert_eq!(two?.status(), StatusCode::OK);
    assert_eq!(coins_of(&pool, &uuid).await?, 250);
    let measured: i32 =
        sqlx::query_scalar("SELECT active_seconds FROM economy_activity WHERE uuid=$1")
            .bind(&uuid)
            .fetch_one(&pool)
            .await?;
    assert_eq!(measured, 300);
    let mut changed = report.clone();
    changed["days"][0]["kills"] = serde_json::json!(1);
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/report",
            Some(&token),
            changed,
            &ip
        )
        .await?
        .status(),
        StatusCode::CONFLICT
    );
    let mut second = report.clone();
    second["id"] = serde_json::json!(test_uuid(&random_ip()));
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/report",
            Some(&token),
            second.clone(),
            &ip
        )
        .await?
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        coins_of(&pool, &uuid).await?,
        250,
        "new report cannot pay a finished contract again"
    );
    second["id"] = serde_json::json!(test_uuid(&random_ip()));
    second["days"][0]["day"] = serde_json::json!("2999-01-01");
    assert_eq!(
        post_internal(&pool, "/internal/economy/report", Some(&token), second, &ip)
            .await?
            .status(),
        StatusCode::BAD_REQUEST
    );
    let ledger: (i64, i64) = sqlx::query_as(
        "SELECT sum(delta)::bigint,count(*)::bigint FROM coin_ledger WHERE uuid=$1",
    )
    .bind(&uuid)
    .fetch_one(&pool)
    .await?;
    assert_eq!(ledger, (250, 2));
    assert!(
        sqlx::query("UPDATE coin_ledger SET reason='changed' WHERE uuid=$1")
            .bind(&uuid)
            .execute(&pool)
            .await
            .is_err()
    );
    // Even after unlink/account deletion the grant identity and audit remain.
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/session",
            Some(&token),
            identity,
            &ip
        )
        .await?
        .status(),
        StatusCode::OK
    );
    assert_eq!(coins_of(&pool, &uuid).await?, 250);
    sqlx::query("UPDATE economy_budgets SET budget=1000,eligible=1 WHERE day=current_date").execute(&pool).await?;
    sqlx::query("INSERT INTO economy_allowances(day,uuid,allowance,newcomer) VALUES(current_date,$1,1000,false)").bind(&uuid).execute(&pool).await?;
    sqlx::query("UPDATE economy_players SET starter_completed=true WHERE uuid=$1").bind(&uuid).execute(&pool).await?;
    for _ in 0..2 {
        let contract = body_json(
            post_internal(
                &pool,
                "/internal/economy/contract",
                Some(&token),
                accept.clone(),
                &ip,
            )
            .await?,
        )
        .await?;
        sqlx::query("UPDATE economy_contracts SET status='expired' WHERE id=$1")
            .bind(contract["id"].as_str().unwrap())
            .execute(&pool)
            .await?;
    }
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/contract",
            Some(&token),
            accept,
            &ip
        )
        .await?
        .status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn economy_policy_uses_qualified_activity_held_stakes_and_slow_daily_adjustments()
-> TestResult {
    let pool = connect().await?;
    let (email, _cookie) = fresh_user(&pool).await?;
    let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email=$1")
        .bind(&email)
        .fetch_one(&pool)
        .await?;
    let uuid = test_uuid(&random_ip());
    let idle = test_uuid(&random_ip());
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE economy_policy SET level=0,commission_bps=200,active_ema=0,money_ema=0,signal=0,signal_days=0,reviewed_day=NULL WHERE singleton").execute(&mut *tx).await?;
    sqlx::query("DELETE FROM economy_reviews WHERE day=current_date")
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO player_stats(uuid,username,coins) VALUES($1,'ActiveHunter',100000),($2,'IdleHunter',1000000)").bind(&uuid).bind(&idle).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO economy_activity(uuid,day,active_seconds) SELECT $1,current_date-d,2400 FROM generate_series(0,2) d").bind(&uuid).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO economy_activity(uuid,day,active_seconds) SELECT $1,current_date-d,0 FROM generate_series(0,2) d").bind(&idle).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO minigame_rounds(id,user_id,uuid,game,bet,state) VALUES($1::uuid,$2,$3,'minesweeper',5000,'{}')")
        .bind(new_round_id().unwrap()).bind(user_id).bind(&uuid).execute(&mut *tx).await?;
    review_economy_tx(&mut tx)
        .await
        .map_err(|s| format!("review: {s}"))?;
    let measured:(i64,i64,i64,i32,i32)=sqlx::query_as("SELECT active_players,active_money,target,level,commission_bps FROM economy_reviews WHERE day=current_date").fetch_one(&mut *tx).await?;
    assert_eq!(measured, (1, 105000, 70000, 0, 200));
    review_economy_tx(&mut tx)
        .await
        .map_err(|s| format!("duplicate review: {s}"))?;
    assert_eq!(
        economy_policy(&mut *tx).await.unwrap().level,
        0,
        "same day must not count twice"
    );
    sqlx::query("UPDATE economy_policy SET reviewed_day=current_date-1 WHERE singleton")
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM economy_reviews WHERE day=current_date")
        .execute(&mut *tx)
        .await?;
    review_economy_tx(&mut tx).await.unwrap();
    let policy = economy_policy(&mut *tx).await.unwrap();
    assert_eq!(policy.level, 1);
    assert_eq!(policy.commission_bps, 225);
    sqlx::query("UPDATE player_stats SET coins=0 WHERE uuid=$1")
        .bind(&uuid)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE economy_policy SET reviewed_day=current_date-1 WHERE singleton")
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM economy_reviews WHERE day=current_date")
        .execute(&mut *tx)
        .await?;
    review_economy_tx(&mut tx).await.unwrap();
    let smoothed: i64 =
        sqlx::query_scalar("SELECT money_ema FROM economy_policy WHERE singleton")
            .fetch_one(&mut *tx)
            .await?;
    assert_eq!(
        smoothed, 80000,
        "one empty wallet must not instantly erase the measured supply"
    );
    // Lazy round settlement must not keep an expired stake in circulation.
    sqlx::query(
        "UPDATE minigame_rounds SET created_at=now()-interval '16 minutes' WHERE uuid=$1",
    )
    .bind(&uuid)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE economy_policy SET reviewed_day=current_date-1 WHERE singleton")
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM economy_reviews WHERE day=current_date")
        .execute(&mut *tx)
        .await?;
    review_economy_tx(&mut tx).await.unwrap();
    let measured_money: i64 =
        sqlx::query_scalar("SELECT active_money FROM economy_reviews WHERE day=current_date")
            .fetch_one(&mut *tx)
            .await?;
    assert_eq!(
        measured_money, 0,
        "an expired field is no longer committed money"
    );
    tx.rollback().await?;
    delete_user(&pool, &email).await?;
    Ok(())
}

#[tokio::test]
async fn economy_rule_quotes_and_paid_rounds_survive_policy_changes() -> TestResult {
    // A private schema lets this test change global policy while the rest of
    // the suite continues to exercise the neutral rules concurrently.
    let admin = connect().await?;
    let schema = format!("economy_{}", random_id().to_lowercase());
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
        .execute(&admin)
        .await?;
    // The schema identifier contains only this fixed prefix and generated ASCII alphanumerics.
    assert!(
        schema
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
    );
    let search_path = schema.clone();
    let pool = sqlx::postgres::PgPoolOptions::new()
        .after_connect(move |connection, _| {
            let command = search_path.clone();
            Box::pin(async move {
                sqlx::query("SELECT set_config('search_path',$1,false)")
                    .bind(command)
                    .execute(connection)
                    .await?;
                Ok(())
            })
        })
        .connect(&std::env::var("DATABASE_URL")?)
        .await?;
    sqlx::migrate::Migrator::new(std::path::Path::new("./migrations"))
        .await?
        .run(&pool)
        .await?;
    let outcome:TestResult=async {
        let (_email,cookie,uuid)=paid_player(&pool,1000).await?;
        sqlx::query("UPDATE economy_policy SET level=2 WHERE singleton").execute(&pool).await?;
        let before=coins_of(&pool,&uuid).await?;
        let stale=post_session(&pool,"/api/minigames/mines/start",&cookie,serde_json::json!({"uuid":uuid,"bet":100,"mines":8,"economy_level":0})).await?;
        assert_eq!(stale.status(),StatusCode::PRECONDITION_FAILED);assert_eq!(coins_of(&pool,&uuid).await?,before);
        let round=body_json(post_session(&pool,"/api/minigames/mines/start",&cookie,serde_json::json!({"uuid":uuid,"bet":100,"mines":8,"economy_level":2})).await?).await?;
        assert_eq!(round["economy_level"],2);assert_eq!(round["rtp_x10000"],mines_rtp_at(&MINES_PRESETS[0],2));
        let id=round["round_id"].as_str().ok_or("round missing")?;
        let board=mines_board(&pool,id).await?;
        sqlx::query("UPDATE economy_policy SET level=-2 WHERE singleton").execute(&pool).await?;
        let restored=body_json(get_with_cookie(&pool,"/api/minigames/state",Some(&cookie)).await?).await?;
        assert_eq!(restored["active"]["economy_level"],2);
        assert_eq!(mines_board(&pool,id).await?,board);
        let safe:Vec<usize>=board.iter().enumerate().filter(|(_,c)|c.as_str()!="tnt").take(2).map(|(i,_)|i).collect();
        for cell in safe {assert_eq!(post_session(&pool,"/api/minigames/mines/reveal",&cookie,serde_json::json!({"round_id":id,"cell":cell})).await?.status(),StatusCode::OK);}
        let settled=body_json(post_session(&pool,"/api/minigames/mines/cashout",&cookie,serde_json::json!({"round_id":id})).await?).await?;
        assert_eq!(settled["economy_level"],2);
        let client=test_uuid(&random_ip());
        let spin=serde_json::json!({"uuid":uuid,"bet":10,"client_id":client,"economy_level":-2});
        let paid=body_json(post_session(&pool,"/api/minigames/chest/spin",&cookie,spin.clone()).await?).await?;
        sqlx::query("UPDATE economy_policy SET level=2 WHERE singleton").execute(&pool).await?;
        let receipt=body_json(post_session(&pool,"/api/minigames/chest/spin",&cookie,spin).await?).await?;
        assert_eq!(receipt,paid);assert_eq!(receipt["rtp_x10000"],chest_rtp_at(-2));
        assert_eq!(receipt["economy_level"],-2);
        let config=body_json(get_with_cookie(&pool,"/api/minigames/config",None).await?).await?;
        assert_eq!(config["chest"]["rtp_x10000"],chest_rtp_at(2));
        // Seller agrees before escrow; changing the global rate cannot alter
        // the pinned contract, including when it later becomes cheaper.
        let snapshot=seed_market_inventory(&pool,&uuid).await?;
        sqlx::query("UPDATE economy_policy SET commission_bps=500 WHERE singleton").execute(&pool).await?;
        let path=format!("/api/players/{uuid}/inventory/marketplace");
        assert_eq!(market_request(&pool,&path,Some(&cookie),market_input(1),true).await?,StatusCode::PRECONDITION_FAILED);
        let mut listing=market_input(1);listing["expected_commission_bps"]=serde_json::json!(500);
        assert_eq!(market_request(&pool,&path,Some(&cookie),listing,true).await?,StatusCode::ACCEPTED);
        assert_eq!(market_ack(&pool,&uuid,"done",snapshot["slots"].clone()).await?,StatusCode::OK);
        let id:String=sqlx::query_scalar("SELECT id FROM market_listings WHERE uuid=$1").bind(&uuid).fetch_one(&pool).await?;
        sqlx::query("UPDATE economy_policy SET commission_bps=0 WHERE singleton").execute(&pool).await?;
        let (_buyer_email,buyer_cookie,buyer)=paid_player(&pool,100).await?;
        let buy=serde_json::json!({"request_id":test_uuid(&random_ip()),"buyer_uuid":buyer,"quantity":1,"pricing":"unit","expected_total":10,"expected_remaining":1});
        let before=coins_of(&pool,&uuid).await?;
        assert_eq!(market_request(&pool,&format!("/api/marketplace/{id}/buy"),Some(&buyer_cookie),buy.clone(),true).await?,StatusCode::ACCEPTED);
        assert_eq!(market_request(&pool,&format!("/api/marketplace/{id}/buy"),Some(&buyer_cookie),buy,true).await?,StatusCode::ACCEPTED);
        assert_eq!(coins_of(&pool,&uuid).await?,before+9);
        let fee:i64=sqlx::query_scalar("SELECT -sum(delta)::bigint FROM coin_ledger WHERE uuid=$1 AND reason='market_commission'").bind(&uuid).fetch_one(&pool).await?;
        assert_eq!(fee,1);
        Ok(())
    }.await;
    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!("DROP SCHEMA {schema} CASCADE")))
        .execute(&admin)
        .await?;
    outcome
}

#[tokio::test]
async fn newcomers_get_daily_quests_even_when_the_budget_is_empty() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let uuid = test_uuid(&random_ip());
    budget_identity(&pool, &uuid).await?;
    // The state of a fresh server: nobody was eligible yesterday.
    let before: i64 = sqlx::query_scalar("SELECT budget FROM economy_budgets WHERE day=current_date")
        .fetch_one(&pool).await?;
    assert_eq!(before, 0);
    let mut earned = 0;
    for _ in 0..ECONOMY_DAILY_CONTRACT_LIMIT {
        let response = post_internal(&pool, "/internal/economy/contract", Some(&test_service_token()),
            serde_json::json!({"uuid":uuid,"username":"BudgetHunter","start":true}), &random_ip()).await?;
        if response.status() == StatusCode::PAYMENT_REQUIRED { break; }
        assert_eq!(response.status(), StatusCode::OK);
        let contract = body_json(response).await?;
        earned += contract["reward"].as_i64().unwrap();
        assert_eq!(budget_complete(&pool, &uuid, &contract, &test_uuid(&random_ip())).await?, StatusCode::OK);
    }
    assert!(earned > 0 && earned <= ECONOMY_NEWCOMER_MIN_ALLOWANCE, "earned {earned}");
    let book: (i64, i64, i64) = sqlx::query_as("SELECT budget,reserved,issued FROM economy_budgets WHERE day=current_date")
        .fetch_one(&pool).await?;
    assert_eq!(book, (earned, 0, earned), "the budget grew by exactly what was paid");
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn quest_upgrade_preserves_accepted_hunts_rewards_and_immutable_old_receipts()
-> TestResult {
    let (admin, pool, schema) = isolated_budget_pool_through(17).await?;
    let uuid = test_uuid(&random_ip());
    let id = new_round_id().unwrap();
    let token = test_service_token();
    let ip = random_ip();
    sqlx::query("INSERT INTO economy_players(uuid) VALUES($1)")
        .bind(&uuid)
        .execute(&pool)
        .await?;
    sqlx::query("INSERT INTO player_stats(uuid,username,coins) VALUES($1,'BudgetHunter',100)")
        .bind(&uuid)
        .execute(&pool)
        .await?;
    sqlx::query("INSERT INTO economy_contracts(id,uuid,target,reward,policy_level,reward_iron,reward_bread,reward_xp) VALUES($1,$2,10,250,0,3,16,5)").bind(&id).bind(&uuid).execute(&pool).await?;
    let day: String = sqlx::query_scalar("SELECT current_date::text")
        .fetch_one(&pool)
        .await?;
    let saved = serde_json::json!({"id":new_round_id().unwrap(),"uuid":uuid,"username":"BudgetHunter","days":[{"day":day,"active_seconds":0,"kills":10,"contract_id":id}]});
    let canonical =
        serde_json::to_string(&serde_json::from_value::<EconomyReport>(saved.clone())?)
            .unwrap();
    sqlx::query("INSERT INTO economy_reports(id,payload_hash) VALUES($1,$2)")
        .bind(saved["id"].as_str().unwrap())
        .bind(hash_token(&canonical))
        .execute(&pool)
        .await?;
    sqlx::migrate::Migrator::new(std::path::Path::new("./migrations"))
        .await?
        .run(&pool)
        .await?;
    let old = budget_contract(&pool, &uuid, false).await?;
    assert_eq!(old["kind"], "hunting");
    assert_eq!(old["reward"], 250);
    assert_eq!(old["iron"], 3);
    assert_eq!(old["bread"], 16);
    assert_eq!(old["xp"], 5);
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/report",
            Some(&token),
            saved.clone(),
            &ip
        )
        .await?
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        coins_of(&pool, &uuid).await?,
        100,
        "old receipt recovery cannot reapply progress or coins"
    );
    let mut fresh = saved;
    fresh["id"] = serde_json::json!(new_round_id().unwrap());
    assert_eq!(
        post_internal(&pool, "/internal/economy/report", Some(&token), fresh, &ip)
            .await?
            .status(),
        StatusCode::OK
    );
    assert_eq!(coins_of(&pool, &uuid).await?, 350);
    let tasks = body_json(
        post_internal(
            &pool,
            "/internal/economy/tasks/sync",
            Some(&token),
            serde_json::json!({}),
            &ip,
        )
        .await?,
    )
    .await?;
    assert_eq!(tasks[0]["iron"], 3);
    assert_eq!(tasks[0]["bread"], 16);
    assert_eq!(tasks[0]["xp"], 5);
    assert!(
        sqlx::query_scalar::<_, bool>(
            "SELECT starter_completed FROM economy_players WHERE uuid=$1"
        )
        .bind(&uuid)
        .fetch_one(&pool)
        .await?
    );
    drop_budget_pool(admin, pool, schema).await
}

#[test]
fn quest_reports_preserve_legacy_receipt_hashes_and_scale_objectives() {
    let raw = r#"{"id":"report","uuid":"player","username":"Hunter","days":[{"day":"2026-10-20","active_seconds":300,"kills":10,"contract_id":null}]}"#;
    let parsed: EconomyReport = serde_json::from_str(raw).unwrap();
    assert_eq!(
        serde_json::to_string(&parsed).unwrap(),
        raw,
        "new zero counters must not invalidate a saved pre-upgrade receipt"
    );
    assert_eq!(quest_target("starter_wood", 2000), 16);
    assert_eq!(quest_target("starter_bed", 2000), 1);
    assert_eq!(quest_target("starter_iron", 2000), 10);
    assert_eq!(quest_target("starter_private", 2000), 1);
    assert_eq!(quest_target("starter_05", 2000), 32);
    assert_eq!(quest_target("starter_36", 2000), 24);
    assert_eq!(quest_target("fishing", 10), 5);
    assert_eq!(quest_target("farming", 10), 16);
    assert_eq!(quest_target("mining", 10), 12);
    assert_eq!(quest_target("lumberjack", 10), 20);
    assert_eq!(quest_target("smelting", 10), 16);
    assert_eq!(quest_target("ranching", 10), 6);
    assert_eq!(quest_target("fishing", 2000), 1000);
    assert_eq!(quest_target("farming", 2000), 3200);
    assert_eq!(quest_target("mining", 2000), 2400);
    assert_eq!(quest_target("lumberjack", 2000), 4000);
    assert_eq!(quest_target("smelting", 2000), 3200);
    assert_eq!(quest_target("ranching", 2000), 1200);
}

#[tokio::test]
async fn quest_objectives_are_isolated_starter_requires_both_and_rewards_are_coin_only()
-> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let uuid = test_uuid(&random_ip());
    budget_identity(&pool, &uuid).await?;
    sqlx::query("UPDATE economy_players SET starter_completed=false, starter_step=1 WHERE uuid=$1")
        .bind(&uuid)
        .execute(&pool)
        .await?;
    sqlx::query("UPDATE economy_budgets SET budget=3000,eligible=1 WHERE day=current_date")
        .execute(&pool)
        .await?;
    sqlx::query("INSERT INTO economy_allowances(day,uuid,allowance,newcomer) VALUES(current_date,$1,1200,true)").bind(&uuid).execute(&pool).await?;
    let token = test_service_token();
    let ip = random_ip();
    let day: String = sqlx::query_scalar("SELECT current_date::text")
        .fetch_one(&pool)
        .await?;
    let accept = |kind: &str| serde_json::json!({"uuid":uuid,"username":"BudgetHunter","start":true,"kind":kind});
    let send_all = |id: &str, kills: i32, fish: i32, crops: i32, mined: i32, smelted: i32, wood: i32, bed: i32, private: i32, smelted_any: i32, ranching_actions: i32, starter_progress: i32| serde_json::json!({"id":test_uuid(&random_ip()),"uuid":uuid,"username":"BudgetHunter","days":[{"day":day,"active_seconds":0,"kills":kills,"fish_caught":fish,"crops_harvested":crops,"iron_mined":mined,"iron_smelted":smelted,"wood_collected":wood,"bed_used":bed,"private_placed":private,"smelted_any":smelted_any,"ranching_actions":ranching_actions,"starter_progress":starter_progress,"contract_id":id}]});
    let send = |id: &str, kills: i32, fish: i32, crops: i32, mined: i32, smelted: i32, wood: i32, bed: i32, private: i32| send_all(id, kills, fish, crops, mined, smelted, wood, bed, private, 0, 0, 0);

    // Stage 1: Wood Gathering
    let stage1 = body_json(
        post_internal(
            &pool,
            "/internal/economy/contract",
            Some(&token),
            accept("fishing"),
            &ip,
        )
        .await?,
    )
    .await?;
    assert_eq!(stage1["kind"], "starter_wood");
    assert_eq!(stage1["target"], 16);
    assert_eq!(stage1["reward"], 150);
    let id1 = stage1["id"].as_str().unwrap();
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/report",
            Some(&token),
            send(id1, 0, 0, 0, 0, 0, 16, 0, 0),
            &ip,
        )
        .await?
        .status(),
        StatusCode::OK
    );
    assert_eq!(coins_of(&pool, &uuid).await?, 250);

    // Stage 2: Stone Mason
    let stage2 = body_json(
        post_internal(
            &pool,
            "/internal/economy/contract",
            Some(&token),
            accept("farming"),
            &ip,
        )
        .await?,
    )
    .await?;
    assert_eq!(stage2["kind"], "starter_05");
    assert_eq!(stage2["target"], 32);
    assert_eq!(stage2["reward"], 150);
    let id2 = stage2["id"].as_str().unwrap();
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/report",
            Some(&token),
            send_all(id2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 32),
            &ip,
        )
        .await?
        .status(),
        StatusCode::OK
    );
    assert_eq!(coins_of(&pool, &uuid).await?, 400);

    // Stage 3: Storage Master
    let stage3 = body_json(
        post_internal(
            &pool,
            "/internal/economy/contract",
            Some(&token),
            accept("fishing"),
            &ip,
        )
        .await?,
    )
    .await?;
    assert_eq!(stage3["kind"], "starter_07");
    assert_eq!(stage3["target"], 4);
    assert_eq!(stage3["reward"], 150);
    let id3 = stage3["id"].as_str().unwrap();
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/report",
            Some(&token),
            send_all(id3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4),
            &ip,
        )
        .await?
        .status(),
        StatusCode::OK
    );
    assert_eq!(coins_of(&pool, &uuid).await?, 550);

    // Stage 4: Warm Hearth (advances to stage 5, starter journey still incomplete)
    let stage4 = body_json(
        post_internal(
            &pool,
            "/internal/economy/contract",
            Some(&token),
            accept("mining"),
            &ip,
        )
        .await?,
    )
    .await?;
    assert_eq!(stage4["kind"], "starter_08");
    assert_eq!(stage4["target"], 2);
    assert_eq!(stage4["reward"], 160);
    let id4 = stage4["id"].as_str().unwrap();
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/report",
            Some(&token),
            send_all(id4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2),
            &ip,
        )
        .await?
        .status(),
        StatusCode::OK
    );
    assert_eq!(coins_of(&pool, &uuid).await?, 710);
    assert!(
        !sqlx::query_scalar::<_, bool>(
            "SELECT starter_completed FROM economy_players WHERE uuid=$1"
        )
        .bind(&uuid)
        .fetch_one(&pool)
        .await?
    );

    // Stage 5: Coal Seeker (uses starter_progress)
    let stage5 = body_json(
        post_internal(
            &pool,
            "/internal/economy/contract",
            Some(&token),
            accept("hunting"),
            &ip,
        )
        .await?,
    )
    .await?;
    assert_eq!(stage5["kind"], "starter_09");
    assert_eq!(stage5["target"], 16);
    assert_eq!(stage5["reward"], 175);
    let id5 = stage5["id"].as_str().unwrap();
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/report",
            Some(&token),
            send_all(id5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 16),
            &ip,
        )
        .await?
        .status(),
        StatusCode::OK
    );
    assert_eq!(coins_of(&pool, &uuid).await?, 885);

    // Jump to Stage 10 (The Iron Forge) and verify dual progress + idempotent concurrent payout
    sqlx::query("UPDATE economy_players SET starter_step=10 WHERE uuid=$1")
        .bind(&uuid)
        .execute(&pool)
        .await?;
    let starter = body_json(
        post_internal(
            &pool,
            "/internal/economy/contract",
            Some(&token),
            accept("fishing"),
            &ip,
        )
        .await?,
    )
    .await?;
    assert_eq!(starter["kind"], "starter_iron");
    assert_eq!(starter["target"], 10);
    assert_eq!(starter["reward"], 250);
    assert_eq!(starter["iron"], 0);
    assert_eq!(starter["bread"], 0);
    assert_eq!(starter["xp"], 0);
    let id = starter["id"].as_str().unwrap();
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/report",
            Some(&token),
            send(id, 100, 100, 100, 0, 10, 0, 0, 0),
            &ip
        )
        .await?
        .status(),
        StatusCode::OK
    );
    let partial = budget_contract(&pool, &uuid, false).await?;
    assert_eq!(partial["progress"], 0);
    assert_eq!(partial["secondary_progress"], 10);
    assert_eq!(partial["status"], "active");
    assert_eq!(coins_of(&pool, &uuid).await?, 885);
    let report = send(id, 0, 0, 0, 10, 0, 0, 0, 0);
    let (a, b) = tokio::join!(
        post_internal(
            &pool,
            "/internal/economy/report",
            Some(&token),
            report.clone(),
            &ip
        ),
        post_internal(
            &pool,
            "/internal/economy/report",
            Some(&token),
            report.clone(),
            &ip
        )
    );
    assert_eq!(a?.status(), StatusCode::OK);
    assert_eq!(b?.status(), StatusCode::OK);
    assert_eq!(coins_of(&pool, &uuid).await?, 1135);

    // Jump to Stage 36 (Master Angler) and verify completion unlocks daily board
    sqlx::query("UPDATE economy_players SET starter_step=36 WHERE uuid=$1")
        .bind(&uuid)
        .execute(&pool)
        .await?;
    let stage36 = body_json(
        post_internal(
            &pool,
            "/internal/economy/contract",
            Some(&token),
            accept("hunting"),
            &ip,
        )
        .await?,
    )
    .await?;
    assert_eq!(stage36["kind"], "starter_35");
    assert_eq!(stage36["target"], 10);
    assert_eq!(stage36["reward"], 500);
    let id36 = stage36["id"].as_str().unwrap();
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/report",
            Some(&token),
            send_all(id36, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 10),
            &ip,
        )
        .await?
        .status(),
        StatusCode::OK
    );
    assert_eq!(coins_of(&pool, &uuid).await?, 1635);
    assert!(
        sqlx::query_scalar::<_, bool>(
            "SELECT starter_completed FROM economy_players WHERE uuid=$1"
        )
        .bind(&uuid)
        .fetch_one(&pool)
        .await?
    );

    // Daily Contracts Board unlocked! Test 2 daily contracts quota using new daily kinds
    for (kind, target) in [("smelting", 16), ("ranching", 6)] {
        let contract = body_json(
            post_internal(
                &pool,
                "/internal/economy/contract",
                Some(&token),
                accept(kind),
                &ip,
            )
            .await?,
        )
        .await?;
        assert_eq!(contract["kind"], kind);
        assert_eq!(contract["target"], target);
        let resumed = body_json(
            post_internal(
                &pool,
                "/internal/economy/contract",
                Some(&token),
                accept("lumberjack"),
                &ip,
            )
            .await?,
        )
        .await?;
        assert_eq!(
            contract, resumed,
            "changing selection cannot replace an accepted quest"
        );
        let id = contract["id"].as_str().unwrap();
        let wrong = match kind {
            "smelting" => send_all(id, 100, 100, 100, 100, 100, 100, 1, 1, 0, 100, 100),
            "ranching" => send_all(id, 100, 100, 100, 100, 100, 100, 1, 1, 100, 0, 100),
            _ => send(id, 0, 100, 100, 100, 100, 0, 0, 0),
        };
        assert_eq!(
            post_internal(&pool, "/internal/economy/report", Some(&token), wrong, &ip)
                .await?
                .status(),
            StatusCode::OK
        );
        assert_eq!(budget_contract(&pool, &uuid, false).await?["progress"], 0);
        let correct = match kind {
            "smelting" => send_all(id, 0, 0, 0, 0, 0, 0, 0, 0, target, 0, 0),
            "ranching" => send_all(id, 0, 0, 0, 0, 0, 0, 0, 0, 0, target, 0),
            _ => send(id, target, 0, 0, 0, 0, 0, 0, 0),
        };
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/report",
                Some(&token),
                correct,
                &ip
            )
            .await?
            .status(),
            StatusCode::OK
        );
        assert_eq!(
            budget_contract(&pool, &uuid, false).await?["status"],
            "paid"
        );
    }
    assert_eq!(coins_of(&pool, &uuid).await?, 2635);
    let overview_resp = post_internal(
        &pool,
        "/internal/economy/quests/overview",
        Some(&token),
        serde_json::json!({"uuid": uuid, "username": "BudgetHunter"}),
        &ip,
    )
    .await?;
    assert_eq!(overview_resp.status(), StatusCode::OK);
    let overview = body_json(overview_resp).await?;
    assert!(overview["starter_completed"].as_bool().unwrap());
    assert_eq!(overview["starter_step"], 37);
    assert_eq!(overview["starter_total"], 36);
    assert_eq!(overview["daily_completed_today"], 2);
    assert_eq!(overview["daily_limit"], 2);
    assert_eq!(overview["coins"], 2635);
    assert_eq!(overview["mining_target"], 12);
    assert_eq!(overview["lumberjack_target"], 20);
    assert_eq!(overview["smelting_target"], 16);
    assert_eq!(overview["ranching_target"], 6);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM economy_tasks")
            .fetch_one(&pool)
            .await?,
        0,
        "new quests issue no material/XP tasks"
    );
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/contract",
            Some(&token),
            accept("hunting"),
            &ip
        )
        .await?
        .status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/contract",
            Some(&token),
            accept("unknown"),
            &ip
        )
        .await?
        .status(),
        StatusCode::BAD_REQUEST
    );
    let mut invalid = send(id, 0, 0, 0, 0, 0, 0, 0, 0);
    invalid["days"][0]["iron_mined"] = serde_json::json!(-1);
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/report",
            Some(&token),
            invalid,
            &ip
        )
        .await?
        .status(),
        StatusCode::BAD_REQUEST
    );
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn mining_contract_workflow_and_quota() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let uuid = test_uuid(&random_ip());
    budget_identity(&pool, &uuid).await?;
    sqlx::query("UPDATE economy_players SET starter_completed=true WHERE uuid=$1")
        .bind(&uuid)
        .execute(&pool)
        .await?;
    sqlx::query("UPDATE economy_budgets SET budget=1000,eligible=1 WHERE day=current_date")
        .execute(&pool)
        .await?;
    sqlx::query("INSERT INTO economy_allowances(day,uuid,allowance,newcomer) VALUES(current_date,$1,1000,false)")
        .bind(&uuid)
        .execute(&pool)
        .await?;
    let token = test_service_token();
    let ip = random_ip();
    let day: String = sqlx::query_scalar("SELECT current_date::text")
        .fetch_one(&pool)
        .await?;
    let accept_mining = serde_json::json!({"uuid": uuid, "username": "BudgetHunter", "start": true, "kind": "mining"});
    let contract = body_json(
        post_internal(&pool, "/internal/economy/contract", Some(&token), accept_mining, &ip).await?
    ).await?;
    assert_eq!(contract["kind"], "mining");
    assert_eq!(contract["target"], 12);
    let id = contract["id"].as_str().unwrap();
    let report = serde_json::json!({
        "id": test_uuid(&random_ip()),
        "uuid": uuid,
        "username": "BudgetHunter",
        "days": [{
            "day": day,
            "active_seconds": 60,
            "kills": 0,
            "fish_caught": 0,
            "crops_harvested": 0,
            "iron_mined": 12,
            "iron_smelted": 0,
            "contract_id": id
        }]
    });
    assert_eq!(
        post_internal(&pool, "/internal/economy/report", Some(&token), report, &ip).await?.status(),
        StatusCode::OK
    );
    let view = budget_contract(&pool, &uuid, false).await?;
    assert_eq!(view["status"], "paid");
    assert_eq!(view["progress"], 12);
    assert_eq!(coins_of(&pool, &uuid).await?, 600);
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn starter_quests_auto_accept_on_session_advance_without_allowance_and_never_expire() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let uuid = test_uuid(&random_ip());
    let token = test_service_token();
    let ip = random_ip();
    let session = body_json(
        post_internal(
            &pool,
            "/internal/economy/session",
            Some(&token),
            serde_json::json!({"uuid": uuid, "username": "Newbie"}),
            &ip,
        )
        .await?,
    )
    .await?;
    assert_eq!(session["kind"], "starter_wood");
    assert_eq!(session["status"], "active");
    assert_eq!(session["reward"], 150);

    // Age the starter quest beyond 24 hours; it must not expire.
    sqlx::query(
        "UPDATE economy_contracts SET created_at=now()-interval '3 days', expires_at=now()-interval '2 days' WHERE id=$1",
    )
    .bind(session["id"].as_str().unwrap())
    .execute(&pool)
    .await?;
    let still_active = budget_contract(&pool, &uuid, false).await?;
    assert_eq!(still_active["id"], session["id"]);
    assert_eq!(still_active["status"], "active");

    let day: String = sqlx::query_scalar("SELECT current_date::text")
        .fetch_one(&pool)
        .await?;
    let report_resp = body_json(
        post_internal(
            &pool,
            "/internal/economy/report",
            Some(&token),
            serde_json::json!({
                "id": test_uuid(&random_ip()),
                "uuid": uuid,
                "username": "Newbie",
                "days": [{
                    "day": day,
                    "active_seconds": 60,
                    "kills": 0,
                    "wood_collected": 16,
                    "contract_id": session["id"]
                }]
            }),
            &ip,
        )
        .await?,
    )
    .await?;
    assert_eq!(report_resp["coins"], 250);
    assert_eq!(report_resp["completed"][0]["kind"], "starter_wood");
    assert_eq!(report_resp["completed"][0]["reward"], 150);
    assert_eq!(report_resp["active_contract"]["kind"], "starter_05");
    assert_eq!(report_resp["active_contract"]["status"], "active");
    assert_eq!(report_resp["active_contract"]["reward"], 150);
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn economy_budget_reserves_once_pays_promises_and_releases_expired_funding() -> TestResult
{
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let a = test_uuid(&random_ip());
    let b = test_uuid(&random_ip());
    budget_identity(&pool, &a).await?;
    budget_identity(&pool, &b).await?;
    sqlx::query("UPDATE economy_budgets SET budget=500,eligible=2 WHERE day=current_date")
        .execute(&pool)
        .await?;
    sqlx::query("INSERT INTO economy_allowances(day,uuid,allowance,newcomer) VALUES(current_date,$1,250,true),(current_date,$2,250,true)").bind(&a).bind(&b).execute(&pool).await?;
    let (one, two) = tokio::join!(
        budget_contract(&pool, &a, true),
        budget_contract(&pool, &a, true)
    );
    let one = one?;
    assert_eq!(one, two?);
    assert_eq!(
        (
            one["reward"].as_i64(),
            one["iron"].as_i64(),
            one["bread"].as_i64()
        ),
        (Some(250), Some(0), Some(0))
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT reserved FROM economy_budgets WHERE day=current_date"
        )
        .fetch_one(&pool)
        .await?,
        250
    );
    // A subsequent level or funding change cannot rewrite accepted terms.
    sqlx::query("UPDATE economy_policy SET level=2,issuance_budget=0 WHERE singleton")
        .execute(&pool)
        .await?;
    assert_eq!(budget_contract(&pool, &a, true).await?, one);
    let receipt = test_uuid(&random_ip());
    let (p, q) = tokio::join!(
        budget_complete(&pool, &a, &one, &receipt),
        budget_complete(&pool, &a, &one, &receipt)
    );
    assert_eq!(p?, StatusCode::OK);
    assert_eq!(q?, StatusCode::OK);
    assert_eq!(coins_of(&pool, &a).await?, 350);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM economy_tasks WHERE uuid=$1")
            .bind(&a)
            .fetch_one(&pool)
            .await?,
        0
    );
    let expiring = budget_contract(&pool, &b, true).await?;
    sqlx::query(
        "UPDATE economy_contracts SET expires_at=now()-interval '1 minute' WHERE id=$1",
    )
    .bind(expiring["id"].as_str().unwrap())
    .execute(&pool)
    .await?;
    assert_eq!(
        budget_contract(&pool, &b, false).await?["status"],
        "expired"
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT reserved FROM economy_budgets WHERE day=current_date"
        )
        .fetch_one(&pool)
        .await?,
        0
    );
    let next = budget_contract(&pool, &b, true).await?;
    assert_eq!(next["reward"], 250);
    // Offline report retry can complete accepted work before explicit expiry;
    // the allocation remains reserved even across a UTC boundary.
    assert_eq!(
        budget_complete(&pool, &b, &next, &test_uuid(&random_ip())).await?,
        StatusCode::OK
    );
    let book: (i64, i64) =
        sqlx::query_as("SELECT reserved,issued FROM economy_budgets WHERE day=current_date")
            .fetch_one(&pool)
            .await?;
    assert_eq!(book, (0, 500));
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/contract",
            Some(&test_service_token()),
            serde_json::json!({"uuid":a,"username":"BudgetHunter","start":true}),
            &random_ip()
        )
        .await?
        .status(),
        StatusCode::PAYMENT_REQUIRED
    );
    // A legacy promise has no allocation and keeps its original positive reward.
    let legacy = test_uuid(&random_ip());
    budget_identity(&pool, &legacy).await?;
    let id = new_round_id().unwrap();
    sqlx::query("INSERT INTO economy_contracts(id,uuid,target,reward,policy_level) VALUES($1,$2,2,300,0)").bind(&id).bind(&legacy).execute(&pool).await?;
    let old = budget_contract(&pool, &legacy, false).await?;
    assert_eq!(
        budget_complete(&pool, &legacy, &old, &test_uuid(&random_ip())).await?,
        StatusCode::OK
    );
    assert_eq!(coins_of(&pool, &legacy).await?, 400);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT issued FROM economy_budgets WHERE day=current_date"
        )
        .fetch_one(&pool)
        .await?,
        500
    );
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn economy_budget_freezes_fair_daily_shares_and_counts_commitments() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let a = test_uuid(&random_ip());
    let b = test_uuid(&random_ip());
    let arrival = test_uuid(&random_ip());
    // `a` is past the newcomer period and gets only the fair share; `b` is
    // still a newcomer and is raised to the guaranteed minimum.
    for (uuid, days) in [(&a, 20), (&b, 2)] {
        budget_identity(&pool, uuid).await?;
        sqlx::query("UPDATE economy_players SET starter_granted_at=now()-$2*interval '1 day' WHERE uuid=$1").bind(uuid).bind(days).execute(&pool).await?;
        sqlx::query("INSERT INTO economy_activity(uuid,day,active_seconds) SELECT $1,current_date-d,2400 FROM generate_series(1,3)d").bind(uuid).execute(&pool).await?;
    }
    sqlx::query("DELETE FROM economy_budgets WHERE day=current_date")
        .execute(&pool)
        .await?;
    sqlx::query("DELETE FROM economy_reviews WHERE day=current_date")
        .execute(&pool)
        .await?;
    sqlx::query("UPDATE economy_policy SET reviewed_day=NULL,active_ema=0,money_ema=0,issuance_budget=0,burn_ema=0 WHERE singleton").execute(&pool).await?;
    review_economy(&pool).await.unwrap();
    let budget: i64 =
        sqlx::query_scalar("SELECT budget FROM economy_budgets WHERE day=current_date")
            .fetch_one(&pool)
            .await?;
    assert_eq!(budget, 50);
    let mut rows = Vec::new();
    for uuid in [&a, &b] {
        rows.push(
            sqlx::query_scalar::<_, i64>("SELECT allowance FROM economy_allowances WHERE uuid=$1")
                .bind(uuid)
                .fetch_one(&pool)
                .await?,
        );
    }
    // Eighty percent is shared by both, the newcomer fifth goes to `b` alone.
    assert_eq!(rows, vec![20, ECONOMY_NEWCOMER_MIN_ALLOWANCE]);
    budget_identity(&pool, &arrival).await?;
    sqlx::query("UPDATE economy_players SET starter_completed=false WHERE uuid=$1")
        .bind(&arrival)
        .execute(&pool)
        .await?;
    let newcomer = budget_contract(&pool, &arrival, true).await?;
    assert_eq!(newcomer["reward"], 150);
    assert_eq!(newcomer["iron"], 0);
    assert_eq!(newcomer["kind"], "starter_wood");
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM economy_allowances")
            .fetch_one(&pool)
            .await?,
        2
    );
    let accepted = budget_contract(&pool, &a, true).await?;
    assert_eq!(accepted["reward"], 20);
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE economy_policy SET reviewed_day=NULL WHERE singleton")
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM economy_reviews WHERE day=current_date")
        .execute(&mut *tx)
        .await?;
    review_economy_tx(&mut tx).await.unwrap();
    let money: i64 =
        sqlx::query_scalar("SELECT active_money FROM economy_reviews WHERE day=current_date")
            .fetch_one(&mut *tx)
            .await?;
    assert_eq!(
        money, 220,
        "reserved rewards are committed supply, not an invisible future mint"
    );
    tx.rollback().await?;
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn economy_repairs_are_quoted_idempotent_refundable_and_travel_is_unavailable()
-> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let uuid = test_uuid(&random_ip());
    budget_identity(&pool, &uuid).await?;
    sqlx::query("UPDATE player_stats SET coins=2000 WHERE uuid=$1")
        .bind(&uuid)
        .execute(&pool)
        .await?;
    let token = test_service_token();
    let ip = random_ip();
    let mut body = serde_json::json!({"id":test_uuid(&random_ip()),"uuid":uuid,"username":"BudgetHunter","slot":0,"key":"minecraft:iron_axe","fingerprint":"a".repeat(64),"damage":200,"max_damage":250});
    let quote = body_json(
        post_internal(
            &pool,
            "/internal/economy/repair/quote",
            Some(&token),
            body.clone(),
            &ip,
        )
        .await?,
    )
    .await?;
    assert_eq!(quote["price"], 3 * ECONOMY_REPAIR_PRICE);
    body["expected_price"] = quote["price"].clone();
    body["expected_units"] = quote["units"].clone();
    body["quote_expires"] = quote["quote_expires"].clone();
    let (a, b) = tokio::join!(
        post_internal(
            &pool,
            "/internal/economy/repair",
            Some(&token),
            body.clone(),
            &ip
        ),
        post_internal(
            &pool,
            "/internal/economy/repair",
            Some(&token),
            body.clone(),
            &ip
        )
    );
    assert_eq!(a?.status(), StatusCode::OK);
    assert_eq!(b?.status(), StatusCode::OK);
    assert_eq!(coins_of(&pool, &uuid).await?, 2000 - 3 * ECONOMY_REPAIR_PRICE);
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/repair/quote",
            Some(&token),
            body.clone(),
            &ip
        )
        .await?
        .status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    let ack = serde_json::json!({"id":body["id"],"uuid":uuid,"status":"conflict"});
    for _ in 0..2 {
        assert_eq!(
            post_internal(
                &pool,
                "/internal/economy/tasks/report",
                Some(&token),
                ack.clone(),
                &ip
            )
            .await?
            .status(),
            StatusCode::OK
        );
    }
    assert_eq!(coins_of(&pool, &uuid).await?, 2000);
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/repair",
            Some(&token),
            body.clone(),
            &ip
        )
        .await?
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        coins_of(&pool, &uuid).await?,
        2000,
        "recovering a refunded request never charges again"
    );
    body["id"] = serde_json::json!(test_uuid(&random_ip()));
    let quote = body_json(
        post_internal(
            &pool,
            "/internal/economy/repair/quote",
            Some(&token),
            body.clone(),
            &ip,
        )
        .await?,
    )
    .await?;
    body["quote_expires"] = quote["quote_expires"].clone();
    body["expected_price"] = serde_json::json!(20);
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/repair",
            Some(&token),
            body.clone(),
            &ip
        )
        .await?
        .status(),
        StatusCode::PRECONDITION_FAILED
    );
    body["expected_price"] = quote["price"].clone();
    sqlx::query("UPDATE player_stats SET coins=1029 WHERE uuid=$1")
        .bind(&uuid)
        .execute(&pool)
        .await?;
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/repair",
            Some(&token),
            body.clone(),
            &ip
        )
        .await?
        .status(),
        StatusCode::PAYMENT_REQUIRED
    );
    assert_eq!(coins_of(&pool, &uuid).await?, 1029);
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/travel",
            Some(&token),
            serde_json::json!({"uuid":uuid}),
            &ip
        )
        .await?
        .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(
        post_internal(
            &pool,
            "/internal/economy/tasks/sync",
            None,
            serde_json::json!({}),
            &ip
        )
        .await?
        .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        coins_of(&pool, &uuid).await?,
        1029,
        "unavailable private-block travel cannot debit"
    );
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn tiered_armor_repairs_and_validation() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let uuid = test_uuid(&random_ip());
    budget_identity(&pool, &uuid).await?;
    sqlx::query("UPDATE player_stats SET coins=5000 WHERE uuid=$1")
        .bind(&uuid)
        .execute(&pool)
        .await?;
    let token = test_service_token();
    let ip = random_ip();

    let unrepairable_keys = [
        "minecraft:diamond_sword",
        "minecraft:diamond_pickaxe",
        "minecraft:golden_axe",
        "minecraft:netherite_shovel",
        "minecraft:leather_chestplate",
        "minecraft:chainmail_helmet",
    ];
    for key in unrepairable_keys {
        let body = serde_json::json!({
            "id": test_uuid(&random_ip()),
            "uuid": uuid,
            "username": "BudgetHunter",
            "slot": 0,
            "key": key,
            "fingerprint": "a".repeat(64),
            "damage": 50,
            "max_damage": 100
        });
        let res = post_internal(
            &pool,
            "/internal/economy/repair/quote",
            Some(&token),
            body,
            &ip,
        ).await?;
        assert_eq!(res.status(), StatusCode::BAD_REQUEST, "Key {key} must not be repairable");
    }

    let gold_body = serde_json::json!({
        "id": test_uuid(&random_ip()),
        "uuid": uuid,
        "username": "BudgetHunter",
        "slot": 0,
        "key": "minecraft:golden_chestplate",
        "fingerprint": "b".repeat(64),
        "damage": 80,
        "max_damage": 112
    });
    let gold_quote = body_json(
        post_internal(
            &pool,
            "/internal/economy/repair/quote",
            Some(&token),
            gold_body.clone(),
            &ip,
        ).await?,
    ).await?;
    assert_eq!(gold_quote["units"], 3);
    assert_eq!(gold_quote["unit_price"], 50);
    assert_eq!(gold_quote["price"], 150);

    let mut gold_buy = gold_body.clone();
    gold_buy["expected_price"] = gold_quote["price"].clone();
    gold_buy["expected_units"] = gold_quote["units"].clone();
    gold_buy["quote_expires"] = gold_quote["quote_expires"].clone();
    let res = post_internal(&pool, "/internal/economy/repair", Some(&token), gold_buy, &ip).await?;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(coins_of(&pool, &uuid).await?, 4850);

    sqlx::query("DELETE FROM economy_tasks WHERE uuid=$1").bind(&uuid).execute(&pool).await?;

    let diamond_body = serde_json::json!({
        "id": test_uuid(&random_ip()),
        "uuid": uuid,
        "username": "BudgetHunter",
        "slot": 1,
        "key": "minecraft:diamond_chestplate",
        "fingerprint": "c".repeat(64),
        "damage": 400,
        "max_damage": 528
    });
    let diamond_quote = body_json(
        post_internal(
            &pool,
            "/internal/economy/repair/quote",
            Some(&token),
            diamond_body.clone(),
            &ip,
        ).await?,
    ).await?;
    assert_eq!(diamond_quote["units"], 3);
    assert_eq!(diamond_quote["unit_price"], 200);
    assert_eq!(diamond_quote["price"], 600);

    let mut diamond_buy = diamond_body.clone();
    diamond_buy["expected_price"] = diamond_quote["price"].clone();
    diamond_buy["expected_units"] = diamond_quote["units"].clone();
    diamond_buy["quote_expires"] = diamond_quote["quote_expires"].clone();
    let res = post_internal(&pool, "/internal/economy/repair", Some(&token), diamond_buy, &ip).await?;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(coins_of(&pool, &uuid).await?, 4850 - 600);

    sqlx::query("DELETE FROM economy_tasks WHERE uuid=$1").bind(&uuid).execute(&pool).await?;

    let netherite_body = serde_json::json!({
        "id": test_uuid(&random_ip()),
        "uuid": uuid,
        "username": "BudgetHunter",
        "slot": 2,
        "key": "minecraft:netherite_chestplate",
        "fingerprint": "d".repeat(64),
        "damage": 450,
        "max_damage": 592
    });
    let netherite_quote = body_json(
        post_internal(
            &pool,
            "/internal/economy/repair/quote",
            Some(&token),
            netherite_body.clone(),
            &ip,
        ).await?,
    ).await?;
    assert_eq!(netherite_quote["units"], 3);
    assert_eq!(netherite_quote["unit_price"], 600);
    assert_eq!(netherite_quote["price"], 1800);

    let mut netherite_buy = netherite_body.clone();
    netherite_buy["expected_price"] = netherite_quote["price"].clone();
    netherite_buy["expected_units"] = netherite_quote["units"].clone();
    netherite_buy["quote_expires"] = netherite_quote["quote_expires"].clone();
    let res = post_internal(&pool, "/internal/economy/repair", Some(&token), netherite_buy, &ip).await?;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(coins_of(&pool, &uuid).await?, 4850 - 600 - 1800);

    let eco = body_json(get_with_cookie(&pool, "/api/economy", None).await?).await?;
    assert_eq!(eco["repair_unit_price"], 35);
    assert_eq!(eco["repair_unit_prices"]["iron"], 35);
    assert_eq!(eco["repair_unit_prices"]["gold"], 50);
    assert_eq!(eco["repair_unit_prices"]["diamond"], 200);
    assert_eq!(eco["repair_unit_prices"]["netherite"], 600);

    drop_budget_pool(admin, pool, schema).await
}

#[test]
fn compute_player_clusters_matches_adjacent_and_multi_core_rules() {
    let rows = vec![
        PrivateClusterRow {
            block_index: 1,
            world: "world".into(),
            x: 0,
            z: 0,
            placed: true,
            radius: 8,
            fuel_seconds: 21600,
            fuel_tier: 4,
            t1: 0,
            t2: 0,
            t3: 0,
            t4: 21600,
        },
        PrivateClusterRow {
            block_index: 2,
            world: "world".into(),
            x: 16,
            z: 0,
            placed: true,
            radius: 8,
            fuel_seconds: 0,
            fuel_tier: 1,
            t1: 0,
            t2: 0,
            t3: 0,
            t4: 0,
        },
        PrivateClusterRow {
            block_index: 3,
            world: "world_nether".into(),
            x: 16,
            z: 0,
            placed: true,
            radius: 8,
            fuel_seconds: 7200,
            fuel_tier: 1,
            t1: 7200,
            t2: 0,
            t3: 0,
            t4: 0,
        },
    ];

    let meta = compute_player_clusters(&rows);
    assert_eq!(meta[&1].primary_index, 1);
    assert_eq!(meta[&1].core_count, 2);
    assert_eq!(meta[&1].effective_fuel_seconds, 21600);
    assert_eq!(meta[&1].effective_fuel_tier, 4);
    assert_eq!(meta[&1].effective_radius, 128);

    assert_eq!(meta[&2], meta[&1]);

    assert_eq!(meta[&3].primary_index, 3);
    assert_eq!(meta[&3].core_count, 1);
    assert_eq!(meta[&3].effective_fuel_seconds, 7200);
    assert_eq!(meta[&3].effective_radius, 8);
}

#[tokio::test]
async fn player_profile_includes_badges_contracts_and_activity_feed() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let uuid = test_uuid("profile-feed");
    let contract_active_id = format!("ctr-active-{}", random_id().to_lowercase());
    let contract_paid_id = format!("ctr-paid-{}", random_id().to_lowercase());
    let listing_id = format!("prof-listing-{}", random_id().to_lowercase());
    let order_id = format!("prof-order-{}", random_id().to_lowercase());

    let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(&email)
        .fetch_one(&pool)
        .await?;

    sqlx::query(
        "INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, 'ProfileHero')",
    )
    .bind(user_id)
    .bind(&uuid)
    .execute(&pool)
    .await?;

    sqlx::query(
        "INSERT INTO player_stats (uuid, username, play_seconds, blocks_placed, blocks_broken, mobs_killed, advancements, coins)
         VALUES ($1, 'ProfileHero', 40000, 1500, 3000, 50, 12, 500)",
    )
    .bind(&uuid)
    .execute(&pool)
    .await?;

    sqlx::query("INSERT INTO economy_players (uuid) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(&uuid)
        .execute(&pool)
        .await?;

    sqlx::query(
        "INSERT INTO economy_contracts (id, uuid, target, progress, reward, policy_level, status, expires_at)
         VALUES ($1, $2, 200, 75, 150, 0, 'active', now() + interval '12 hours')",
    )
    .bind(&contract_active_id)
    .bind(&uuid)
    .execute(&pool)
    .await?;

    sqlx::query(
        "INSERT INTO economy_contracts (id, uuid, target, progress, reward, policy_level, status, expires_at)
         VALUES ($1, $2, 100, 100, 90, 0, 'paid', now() - interval '1 hour')",
    )
    .bind(&contract_paid_id)
    .bind(&uuid)
    .execute(&pool)
    .await?;

    let round_id = test_uuid("prof-mg");
    sqlx::query(
        "INSERT INTO minigame_rounds (id, user_id, uuid, game, bet, status, payout, outcome, state, settled_at)
         VALUES ($1::uuid, $2, $3, 'lucky_chest', 20, 'settled', 80, 'paid', '{}'::jsonb, now())",
    )
    .bind(&round_id)
    .bind(user_id)
    .bind(&uuid)
    .execute(&pool)
    .await?;

    let item = serde_json::json!({
        "key": "minecraft:emerald",
        "amount": 1,
        "display_name": null,
        "enchantments": {}
    });
    sqlx::query(
        "INSERT INTO market_listings (id, user_id, uuid, username, item, quantity, remaining, unit_price, status, commission_bps, gross_sold, fee_paid)
         VALUES ($1, $2, $3, 'ProfileHero', $4, 1, 0, 50, 'closed', 0, 50, 0)",
    )
    .bind(&listing_id)
    .bind(user_id)
    .bind(&uuid)
    .bind(&item)
    .execute(&pool)
    .await?;
    sqlx::query(
        "INSERT INTO market_orders (id, user_id, payload_hash, listing_id, buyer_uuid, quantity, total, commission)
         VALUES ($1, $2, 'hash-prof', $3, $4, 1, 50, 0)",
    )
    .bind(&order_id)
    .bind(user_id)
    .bind(&listing_id)
    .bind(&uuid)
    .execute(&pool)
    .await?;

    let res = send(&pool, "GET", &format!("/api/players/{uuid}/profile"), Some(&cookie), None).await?;
    assert_eq!(res.status(), StatusCode::OK);
    let profile = body_json(res).await?;

    assert_eq!(profile["contracts"]["completed_count"], 1);
    assert_eq!(profile["contracts"]["active"]["target"], 200);
    assert_eq!(profile["contracts"]["active"]["progress"], 75);
    assert_eq!(profile["contracts"]["active"]["reward"], 150);

    let badges = profile["badges"].as_array().unwrap();
    assert_eq!(badges.len(), 17);
    assert!(badges.iter().any(|b| b["id"] == "veteran" && b["unlocked"] == true));
    assert!(badges.iter().any(|b| b["id"] == "slayer" && b["unlocked"] == false));
    assert!(badges.iter().any(|b| b["id"] == "contractor" && b["unlocked"] == true));
    assert!(badges.iter().any(|b| b["id"] == "trader" && b["unlocked"] == true));

    let activity = profile["activity"].as_array().unwrap();
    assert!(activity.iter().any(|e| e["kind"] == "minigame_win" && e["amount"] == 80));
    assert!(activity.iter().any(|e| e["kind"] == "contract_paid" && e["amount"] == 90));
    assert!(activity.iter().any(|e| e["kind"] == "market_buy" && e["amount"] == 50));

    sqlx::query("DELETE FROM market_orders WHERE id = $1").bind(&order_id).execute(&pool).await?;
    sqlx::query("DELETE FROM market_listings WHERE id = $1").bind(&listing_id).execute(&pool).await?;
    sqlx::query("DELETE FROM minigame_rounds WHERE id = $1::uuid").bind(&round_id).execute(&pool).await?;
    sqlx::query("DELETE FROM economy_contracts WHERE uuid = $1").bind(&uuid).execute(&pool).await?;
    sqlx::query("DELETE FROM economy_players WHERE uuid = $1").bind(&uuid).execute(&pool).await?;
    sqlx::query("DELETE FROM player_stats WHERE uuid = $1").bind(&uuid).execute(&pool).await?;
    delete_user(&pool, &email).await?;
    Ok(())
}

#[tokio::test]
async fn a_balance_edit_never_overwrites_coins_earned_meanwhile() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let (_, cookie, uuid) = staff_test_user(&pool, "RaceAdmin", "admin").await?;
    elevate_test_cookie(&cookie).await;
    let mut earning = pool.begin().await?;
    sqlx::query("UPDATE player_stats SET coins = coins + 500 WHERE uuid = $1").bind(&uuid).execute(&mut *earning).await?;
    let edit = tokio::spawn({
        let (pool, uuid) = (pool.clone(), uuid.clone());
        async move {
            send(&pool, "POST", "/api/admin/balance", Some(&cookie), Some(serde_json::json!({
                "uuid": uuid, "operation": "add", "amount": 100
            }))).await.map(|r| r.status()).map_err(|e| e.to_string())
        }
    });
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    assert!(!edit.is_finished(), "the edit must wait for the open transaction");
    earning.commit().await?;
    assert_eq!(edit.await??, StatusCode::OK);
    assert_eq!(coins_of(&pool, &uuid).await?, 1600);
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn newcomer_bootstrap_scales_daily_budget_by_eligible_newcomers() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    // Simulate a freshly launched server (active_ema = 0) with 4 eligible newcomers from yesterday.
    sqlx::query("DELETE FROM economy_allowances WHERE day = current_date").execute(&pool).await?;
    sqlx::query("DELETE FROM economy_budgets WHERE day = current_date").execute(&pool).await?;
    sqlx::query("DELETE FROM economy_reviews WHERE day = current_date").execute(&pool).await?;
    sqlx::query("UPDATE economy_policy SET active_ema = 0, money_ema = 0, issuance_budget = 0 WHERE singleton")
        .execute(&pool).await?;

    for i in 0..4 {
        let uuid = test_uuid(&format!("boot-newcomer-{i}-{}", random_ip()));
        sqlx::query("INSERT INTO economy_players(uuid, starter_granted_at) VALUES($1, now() - interval '1 day')")
            .bind(&uuid).execute(&pool).await?;
        sqlx::query("INSERT INTO economy_activity(uuid, day, active_seconds) VALUES($1, current_date - 1, 600)")
            .bind(&uuid).execute(&pool).await?;
    }

    review_economy(&pool).await.map_err(|s| format!("review_economy returned {s}"))?;

    let (budget, eligible): (i64, i64) = sqlx::query_as("SELECT budget, eligible FROM economy_budgets WHERE day = current_date")
        .fetch_one(&pool).await?;
    assert_eq!(eligible, 4);
    assert_eq!(budget, 4 * ECONOMY_NEWCOMER_MIN_ALLOWANCE);

    let allowances: Vec<i64> = sqlx::query_scalar("SELECT allowance FROM economy_allowances WHERE day = current_date")
        .fetch_all(&pool).await?;
    assert_eq!(allowances.len(), 4);
    assert!(allowances.iter().all(|&a| a == ECONOMY_NEWCOMER_MIN_ALLOWANCE));

    drop_budget_pool(admin, pool, schema).await
}
