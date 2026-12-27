use super::*;

#[tokio::test]
async fn me_returns_profile_and_preserves_login_casing() -> TestResult {
    let pool = connect().await?;
    let random = random_id();
    let email = format!("test_{random}@example.com").to_lowercase();
    let mixed_login = format!("Test_{random}");
    register_request(&pool, "Ada",
        &mixed_login,
        &email,
        "a-long-test-password"
    ).await?;
    let cookie = login_cookie(&pool, &email, "a-long-test-password").await?;
    let me_response = get_with_cookie(&pool, "/api/me", Some(&cookie)).await?;
    let status = me_response.status();
    let me = body_json(me_response).await?;
    sqlx::query("DELETE FROM users WHERE email= $1").bind(&email).execute(&pool).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["displayed_nickname"], "Ada");
    assert!(me.get("name").is_none() && me.get("surname").is_none());
    assert_eq!(me["email"], email);
    assert_eq!(me["login_displayed"], mixed_login);
    assert!(me["id"].as_i64().unwrap_or(0) > 0);
    Ok(())
}

#[tokio::test]
async fn stats_summary_covers_all_linked_accounts() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let uuid_a = test_uuid(&format!("{email}-a"));
    let uuid_b = test_uuid(&format!("{email}-b"));
    let code = start_code(&pool, &cookie).await?;
    claim(&pool, &code, &uuid_a, "PlayerA").await?;
    let code = start_code(&pool, &cookie).await?;
    claim(&pool, &code, &uuid_b, "PlayerB").await?;
    // One batched report for both players, which is how the plugin sends it.
    let reported = report_stats(
        &pool,
        Some(&test_service_token()),
        vec![
            stats_player_with(&uuid_a, "PlayerA", 100, 1, 2, serde_json::json!({
                "mobs_killed": 4,
                "distance_cm": 1_000,
            })),
            stats_player_with(&uuid_b, "PlayerB", 300, 5, 7, serde_json::json!({
                "mobs_killed": 6,
                "distance_cm": 2_500,
            })),
        ]
    ).await?;
    let body = stats_view(&pool, &cookie).await?;
    delete_user(&pool, &email).await?;
    delete_player_stats(&pool, &uuid_a).await?;
    delete_player_stats(&pool, &uuid_b).await?;
    assert_eq!(reported, StatusCode::OK);
    let accounts = body["accounts"].as_array().cloned().unwrap_or_default();
    assert_eq!(accounts.len(), 2);
    let stats = body["summary"].clone();
    assert_eq!(stats["accounts"], 2);
    assert_eq!(stats["accounts_with_stats"], 2);
    assert_eq!(stats["play_seconds"], 400);
    assert_eq!(stats["blocks_placed"], 6);
    assert_eq!(stats["blocks_broken"], 9);
    assert_eq!(stats["mobs_killed"], 10);
    assert_eq!(stats["distance_cm"], 3_500);
    Ok(())
}

#[tokio::test]
async fn stats_of_unlinked_players_are_invisible() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let (email_b, cookie_b) = fresh_user(&pool).await?;
    let stranger = test_uuid(&format!("stats-stranger-{email}"));
    let reported = report_stats(
        &pool,
        Some(&test_service_token()),
        vec![stats_player(&stranger, "Stranger", 9999, 99, 99)]
    ).await?;
    // The user who has linked nothing sees nothing.
    let body = stats_view(&pool, &cookie).await?;
    // A user with their own linked account sees only their own player.
    let uuid_b = test_uuid(&email_b);
    let code = start_code(&pool, &cookie_b).await?;
    claim(&pool, &code, &uuid_b, "Other").await?;
    report_stats(
        &pool,
        Some(&test_service_token()),
        vec![stats_player(&uuid_b, "Other", 5, 0, 0)]
    ).await?;
    let body_b = stats_view(&pool, &cookie_b).await?;
    delete_user(&pool, &email).await?;
    delete_user(&pool, &email_b).await?;
    delete_player_stats(&pool, &stranger).await?;
    delete_player_stats(&pool, &uuid_b).await?;
    assert_eq!(reported, StatusCode::OK);
    assert!(body["accounts"].as_array().cloned().unwrap_or_default().is_empty());
    assert_eq!(body["summary"]["accounts"], 0);
    assert_eq!(body["summary"]["play_seconds"], 0);
    assert_eq!(body_b["summary"]["accounts"], 1);
    assert_eq!(body_b["summary"]["play_seconds"], 5);
    assert_eq!(body_b["summary"]["coins"], 0);
    assert_eq!(body["summary"]["coins"], 0);
    assert_eq!(body_b["accounts"][0]["uuid"], uuid_b);
    Ok(())
}

#[tokio::test]
async fn stats_endpoint_requires_a_session() -> TestResult {
    let pool = connect().await?;
    let missing = get_with_cookie(&pool, "/api/stats", None).await?.status();
    let invalid = get_with_cookie(&pool, "/api/stats", Some("session=deadbeef")).await?.status();
    assert_eq!(missing, StatusCode::UNAUTHORIZED);
    assert_eq!(invalid, StatusCode::UNAUTHORIZED);
    Ok(())
}

#[tokio::test]
async fn leaderboards_returns_ranked_entries() -> TestResult {
    let pool = connect().await?;
    let id = random_ip();
    let (email_top, cookie_top) = fresh_user(&pool).await?;
    let (email_sub, cookie_sub) = fresh_user(&pool).await?;
    let uuid_top_main = test_uuid(&format!("lb-top-a-{id}"));
    let uuid_top_alt = test_uuid(&format!("lb-top-b-{id}"));
    let uuid_sub = test_uuid(&format!("lb-sub-{id}"));
    let uuid_unlinked = test_uuid(&format!("lb-unlinked-{id}"));

    let code_a = start_code(&pool, &cookie_top).await?;
    claim(&pool, &code_a, &uuid_top_main, "TopMain").await?;
    let code_b = start_code(&pool, &cookie_top).await?;
    claim(&pool, &code_b, &uuid_top_alt, "TopAlt").await?;
    let code_s = start_code(&pool, &cookie_sub).await?;
    claim(&pool, &code_s, &uuid_sub, "SubPlayer").await?;

    report_stats(
        &pool,
        Some(&test_service_token()),
        vec![
            stats_player_with(&uuid_top_main, "TopMain", 7200, 100, 500, serde_json::json!({
                "mobs_killed": 50,
                "distance_cm": 250_000,
            })),
            stats_player_with(&uuid_top_alt, "TopAlt", 1800, 50, 200, serde_json::json!({
                "mobs_killed": 30,
                "distance_cm": 100_000,
            })),
            stats_player_with(&uuid_sub, "SubPlayer", 1800, 20, 100, serde_json::json!({
                "mobs_killed": 15,
                "distance_cm": 50_000,
            })),
            stats_player_with(&uuid_unlinked, "UnlinkedGhost", 99999, 999, 999, serde_json::json!({
                "mobs_killed": 999,
                "distance_cm": 9_999_000,
            })),
        ],
    ).await?;

    sqlx::query("UPDATE player_stats SET coins = 4000 WHERE uuid = $1")
        .bind(&uuid_top_main)
        .execute(&pool)
        .await?;
    sqlx::query("UPDATE player_stats SET coins = 999 WHERE uuid = $1")
        .bind(&uuid_top_alt)
        .execute(&pool)
        .await?;
    sqlx::query("UPDATE users SET bank_coins = 5000 WHERE email = $1")
        .bind(&email_top)
        .execute(&pool)
        .await?;
    sqlx::query("UPDATE player_stats SET coins = 120 WHERE uuid = $1")
        .bind(&uuid_sub)
        .execute(&pool)
        .await?;
    sqlx::query("UPDATE player_stats SET coins = 9999999 WHERE uuid = $1")
        .bind(&uuid_unlinked)
        .execute(&pool)
        .await?;

    let top_user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(&email_top)
        .fetch_one(&pool)
        .await?;
    let sub_user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(&email_sub)
        .fetch_one(&pool)
        .await?;

    let res = get_with_cookie(&pool, "/api/leaderboards?category=balance", None).await?;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res).await?;
    assert_eq!(body["category"], "balance");
    let entries = body["entries"].as_array().cloned().unwrap_or_default();
    assert!(entries.iter().all(|e| e["uuid"] != uuid_unlinked));
    let top_matches: Vec<_> = entries.iter().filter(|e| e["user_id"] == top_user_id).collect();
    assert_eq!(top_matches.len(), 1);
    let top_entry = top_matches[0];
    assert_eq!(top_entry["uuid"], uuid_top_main);
    assert_eq!(top_entry["linked_count"], 2);
    assert_eq!(top_entry["value"], 9999);
    assert_eq!(top_entry["formatted"], "9,999 coins");

    let res_kills = get_with_cookie(&pool, "/api/leaderboards?category=kills", None).await?;
    let body_kills = body_json(res_kills).await?;
    let entries_kills = body_kills["entries"].as_array().cloned().unwrap_or_default();
    let top_kill = entries_kills.iter().find(|e| e["user_id"] == top_user_id).unwrap();
    let sub_kill = entries_kills.iter().find(|e| e["user_id"] == sub_user_id).unwrap();
    assert!(top_kill["rank"].as_i64().unwrap() < sub_kill["rank"].as_i64().unwrap());
    assert_eq!(top_kill["value"], 80);
    assert_eq!(top_kill["formatted"], "80 kills");

    let res_dist = get_with_cookie(&pool, "/api/leaderboards?category=distance", None).await?;
    let body_dist = body_json(res_dist).await?;
    let entries_dist = body_dist["entries"].as_array().cloned().unwrap_or_default();
    let top_dist = entries_dist.iter().find(|e| e["user_id"] == top_user_id).unwrap();
    assert_eq!(top_dist["value"], 350_000);
    assert_eq!(top_dist["formatted"], "3.5 km");

    delete_player_stats(&pool, &uuid_top_main).await?;
    delete_player_stats(&pool, &uuid_top_alt).await?;
    delete_player_stats(&pool, &uuid_sub).await?;
    delete_player_stats(&pool, &uuid_unlinked).await?;
    delete_user(&pool, &email_top).await?;
    delete_user(&pool, &email_sub).await?;
    Ok(())
}

#[tokio::test]
async fn unlink_keeps_stats_and_relink_restores_them() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let uuid = test_uuid(&email);
    let code = start_code(&pool, &cookie).await?;
    claim(&pool, &code, &uuid, "Notch").await?;
    report_stats(
        &pool,
        Some(&test_service_token()),
        vec![stats_player(&uuid, "Notch", 600, 3, 3)]
    ).await?;
    let before = stats_view(&pool, &cookie).await?;
    let deleted = send(
        &pool,
        "DELETE",
        &format!("/api/link/{uuid}"),
        Some(&cookie),
        None
    ).await?.status();
    let after = stats_view(&pool, &cookie).await?;
    // Re-link the same in-game identity.
    let code = start_code(&pool, &cookie).await?;
    claim(&pool, &code, &uuid, "Notch").await?;
    let restored = stats_view(&pool, &cookie).await?;
    delete_user(&pool, &email).await?;
    delete_player_stats(&pool, &uuid).await?;
    assert_eq!(deleted, StatusCode::NO_CONTENT);
    assert_eq!(before["accounts"][0]["stats"]["play_seconds"], 600);
    assert!(after["accounts"].as_array().cloned().unwrap_or_default().is_empty());
    assert_eq!(restored["accounts"].as_array().map(Vec::len), Some(1));
    assert_eq!(restored["accounts"][0]["stats"]["play_seconds"], 600);
    assert_eq!(before["accounts"][0]["coins"], 0);
    assert_eq!(after["summary"]["coins"], 0);
    assert_eq!(restored["accounts"][0]["coins"], 0);
    Ok(())
}

#[tokio::test]
async fn locale_defaults_to_ru_and_syncs_across_web_and_internal() -> TestResult {
    let pool = connect().await?;
    let token = test_service_token();
    let id1 = random_id().to_lowercase();
    let email1 = format!("locale1_{id1}@example.com");
    let id2 = random_id().to_lowercase();
    let email2 = format!("locale2_{id2}@example.com");
    let mc_uuid = test_uuid(&random_ip());

    // 1. Default registration without locale stores 'ru'
    let st1 = register_request(&pool, "RuDefault", &id1, &email1, "password12345").await?;
    let cookie1 = login_cookie(&pool, &email1, "password12345").await?;
    let me1 = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie1)).await?).await?;

    // 2. Explicit 'en' on registration persists into users.locale
    let reg2 = post_json_response(
        &pool,
        "/api/register",
        serde_json::json!({
            "displayed_nickname": "EnUser",
            "login": &id2,
            "email": &email2,
            "password": "password12345",
            "locale": "en",
            "consent_accepted": true,
        }),
    ).await?;
    let reg2_status = reg2.status();
    let reg2_body = body_json(reg2).await?;
    let challenge2 = reg2_body["challenge"].as_str().unwrap_or_default().to_owned();
    sqlx::query("UPDATE pending_registrations SET code_hash = $1 WHERE challenge_hash = $2")
        .bind(hash_token(&format!("{challenge2}:123456")))
        .bind(hash_token(&challenge2))
        .execute(&pool)
        .await?;
    let conf2 = post_json(&pool, "/api/register/confirm", serde_json::json!({
        "challenge": &challenge2,
        "code": "123456",
    })).await?;
    sqlx::query("DELETE FROM auth_rate_limits WHERE scope = 'register_email' AND subject = $1")
        .bind(hash_token(&email2)).execute(&pool).await?;
    let cookie2 = login_cookie(&pool, &email2, "password12345").await?;
    let me2 = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie2)).await?).await?;

    // 3. Link account and verify web <-> internal locale sync + validation/auth gates
    let user1_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(&email1).fetch_one(&pool).await?;
    sqlx::query("INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, 'LocaleTester')")
        .bind(user1_id).bind(&mc_uuid).execute(&pool).await?;

    let unauth_set = send(&pool, "POST", "/api/me/locale", None, Some(serde_json::json!({"locale": "en"}))).await?.status();
    let bad_set = send(&pool, "POST", "/api/me/locale", Some(&cookie1), Some(serde_json::json!({"locale": "de"}))).await?.status();
    let web_set = send(&pool, "POST", "/api/me/locale", Some(&cookie1), Some(serde_json::json!({"locale": "en"}))).await?.status();
    let me1_after = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie1)).await?).await?;

    let int_bad_auth = post_internal(&pool, "/internal/locale", Some("wrong"), serde_json::json!({"uuid": &mc_uuid}), &random_ip()).await?.status();
    let int_unlinked = post_internal(&pool, "/internal/locale", Some(&token), serde_json::json!({"uuid": test_uuid("unlinked")}), &random_ip()).await?.status();
    let int_get_res = post_internal(&pool, "/internal/locale", Some(&token), serde_json::json!({"uuid": &mc_uuid}), &random_ip()).await?;
    let int_get_status = int_get_res.status();
    let int_get_body = String::from_utf8(axum::body::to_bytes(int_get_res.into_body(), 1024).await?.to_vec())?;

    let int_set_bad = post_internal(&pool, "/internal/locale/set", Some(&token), serde_json::json!({"uuid": &mc_uuid, "locale": "fr"}), &random_ip()).await?.status();
    let int_set_ok = post_internal(&pool, "/internal/locale/set", Some(&token), serde_json::json!({"uuid": &mc_uuid, "locale": "ru"}), &random_ip()).await?.status();
    let me1_synced_back = body_json(get_with_cookie(&pool, "/api/me", Some(&cookie1)).await?).await?;

    delete_user(&pool, &email1).await?;
    clean_signup(&pool, &email2).await?;

    assert_eq!(st1, StatusCode::CREATED);
    assert_eq!(me1["locale"], "ru");
    assert_eq!(reg2_status, StatusCode::ACCEPTED);
    assert_eq!(conf2, StatusCode::CREATED);
    assert_eq!(me2["locale"], "en");
    assert_eq!(unauth_set, StatusCode::UNAUTHORIZED);
    assert_eq!(bad_set, StatusCode::BAD_REQUEST);
    assert_eq!(web_set, StatusCode::NO_CONTENT);
    assert_eq!(me1_after["locale"], "en");
    assert_eq!(int_bad_auth, StatusCode::UNAUTHORIZED);
    assert_eq!(int_unlinked, StatusCode::NOT_FOUND);
    assert_eq!(int_get_status, StatusCode::OK);
    assert_eq!(int_get_body, "en");
    assert_eq!(int_set_bad, StatusCode::BAD_REQUEST);
    assert_eq!(int_set_ok, StatusCode::NO_CONTENT);
    assert_eq!(me1_synced_back["locale"], "ru");
    Ok(())
}
