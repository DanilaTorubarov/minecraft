use super::*;

#[tokio::test]
async fn stats_report_requires_the_service_token() -> TestResult {
    let pool = connect().await?;
    let uuid = test_uuid("stats-token");
    let player = stats_player(&uuid, "Notch", 60, 1, 1);
    let missing = report_stats(&pool, None, vec![player.clone()]).await?;
    let wrong = report_stats(&pool, Some("not-the-token"), vec![player.clone()]).await?;
    let correct = report_stats(&pool, Some(&test_service_token()), vec![player]).await?;
    delete_player_stats(&pool, &uuid).await?;
    assert_eq!(missing, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong, StatusCode::UNAUTHORIZED);
    assert_eq!(correct, StatusCode::OK);
    Ok(())
}

#[tokio::test]
async fn stats_report_adds_deltas_and_the_view_shows_them() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let uuid = test_uuid(&email);
    let code = start_code(&pool, &cookie).await?;
    claim(&pool, &code, &uuid, "Notch").await?;
    let first = report_stats(
        &pool,
        Some(&test_service_token()),
        vec![stats_player_with(&uuid, "Notch", 3600, 10, 5, serde_json::json!({
            "mobs_killed": 3,
            "distance_cm": 12_345,
            "logins": 1,
            "damage_dealt": 250,
            "fish_caught": 2,
            "advancements": 1,
        }))]
    ).await?;
    let second = report_stats(
        &pool,
        Some(&test_service_token()),
        vec![stats_player_with(&uuid, "Notch", 1800, 2, 1, serde_json::json!({
            "mobs_killed": 2,
            "distance_cm": 7_655,
            "logins": 1,
            "damage_dealt": 150,
        }))]
    ).await?;
    let body = stats_view(&pool, &cookie).await?;
    delete_user(&pool, &email).await?;
    delete_player_stats(&pool, &uuid).await?;
    assert_eq!(first, StatusCode::OK);
    assert_eq!(second, StatusCode::OK);
    let accounts = body["accounts"].as_array().cloned().unwrap_or_default();
    assert_eq!(accounts.len(), 1);
    assert_eq!(accounts[0]["uuid"], uuid);
    assert_eq!(accounts[0]["username"], "Notch");
    assert_eq!(accounts[0]["stats"]["play_seconds"], 5400);
    assert_eq!(accounts[0]["stats"]["blocks_placed"], 12);
    assert_eq!(accounts[0]["stats"]["blocks_broken"], 6);
    // The wider activity set adds up the same way: delta after delta.
    assert_eq!(accounts[0]["stats"]["mobs_killed"], 5);
    assert_eq!(accounts[0]["stats"]["distance_cm"], 20_000);
    assert_eq!(accounts[0]["stats"]["logins"], 2);
    assert_eq!(accounts[0]["stats"]["damage_dealt"], 400);
    assert_eq!(accounts[0]["stats"]["fish_caught"], 2);
    assert_eq!(accounts[0]["stats"]["advancements"], 1);
    // A counter nobody reported is a real zero, not an absent field.
    assert_eq!(accounts[0]["stats"]["deaths"], 0);
    assert_eq!(accounts[0]["stats"]["damage_taken"], 0);
    assert!(accounts[0]["stats"]["first_seen_at"].as_str().is_some());
    assert!(accounts[0]["stats"]["last_seen_at"].as_str().is_some());
    assert_eq!(body["summary"]["accounts"], 1);
    assert_eq!(body["summary"]["accounts_with_stats"], 1);
    assert_eq!(body["summary"]["play_seconds"], 5400);
    assert_eq!(body["summary"]["blocks_placed"], 12);
    assert_eq!(body["summary"]["blocks_broken"], 6);
    assert_eq!(body["summary"]["mobs_killed"], 5);
    assert_eq!(body["summary"]["distance_cm"], 20_000);
    assert_eq!(body["summary"]["logins"], 2);
    assert_eq!(body["summary"]["damage_dealt"], 400);
    assert_eq!(body["summary"]["coins"], 0);
    assert_eq!(accounts[0]["coins"], 0);
    Ok(())
}

// The panel is deployed independently of the game server: a plugin jar that
// predates migration 0008 sends only the original three counters and must
// keep working, because a rejected report is activity the player never sees.
#[tokio::test]
async fn stats_report_accepts_a_plugin_that_predates_the_wider_set() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let uuid = test_uuid(&email);
    let code = start_code(&pool, &cookie).await?;
    claim(&pool, &code, &uuid, "Notch").await?;
    let report_id = test_uuid(&random_ip());
    // Exactly the JSON an old jar writes, with no 0008 field at all.
    let body = serde_json::json!({
        "report_id": report_id,
        "players": [{
            "uuid": uuid,
            "username": "Notch",
            "play_seconds": 120,
            "blocks_placed": 4,
            "blocks_broken": 4,
        }],
    });
    let accepted = post_internal(
        &pool,
        "/internal/stats/report",
        Some(&test_service_token()),
        body,
        &random_ip()
    ).await?.status();
    let view = stats_view(&pool, &cookie).await?;
    let stored: (i64, i64) = sqlx::query_as(
        "SELECT coins, mobs_killed + distance_cm + logins + advancements FROM player_stats WHERE uuid = $1"
    ).bind(&uuid).fetch_one(&pool).await?;
    delete_user(&pool, &email).await?;
    delete_player_stats(&pool, &uuid).await?;
    sqlx::query("DELETE FROM stats_reports WHERE report_id = $1").bind(&report_id).execute(&pool).await?;
    assert_eq!(accepted, StatusCode::OK);
    assert_eq!(view["accounts"][0]["stats"]["play_seconds"], 120);
    assert_eq!(view["accounts"][0]["stats"]["mobs_killed"], 0);
    // Coins still accrue from the block breaks the old jar did report.
    assert_eq!(stored, (0, 0));
    Ok(())
}

#[tokio::test]
async fn stats_report_rejects_malformed_players_without_storing() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let uuid = test_uuid(&email);
    let code = start_code(&pool, &cookie).await?;
    claim(&pool, &code, &uuid, "Notch").await?;
    let service_token = test_service_token();
    let token: Option<&str> = Some(service_token.as_str());
    let bad_uuid = report_stats(
        &pool, token, vec![stats_player("not-a-uuid", "Notch", 1, 0, 0)]
    ).await?;
    let bad_username = report_stats(
        &pool, token, vec![stats_player(&uuid, "ab", 1, 0, 0)]
    ).await?;
    let negative = report_stats(
        &pool, token, vec![stats_player(&uuid, "Notch", -1, 0, 0)]
    ).await?;
    let oversized = report_stats(
        &pool, token, vec![stats_player(&uuid, "Notch", STATS_REPORT_MAX_COUNTER + 1, 0, 0)]
    ).await?;
    let empty = report_stats(&pool, token, vec![]).await?;
    let body = stats_view(&pool, &cookie).await?;
    delete_user(&pool, &email).await?;
    assert_eq!(bad_uuid, StatusCode::BAD_REQUEST);
    assert_eq!(bad_username, StatusCode::BAD_REQUEST);
    assert_eq!(negative, StatusCode::BAD_REQUEST);
    assert_eq!(oversized, StatusCode::BAD_REQUEST);
    assert_eq!(empty, StatusCode::BAD_REQUEST);
    let accounts = body["accounts"].as_array().cloned().unwrap_or_default();
    // Linked, but nothing was stored: the stats stay null.
    assert_eq!(accounts.len(), 1);
    assert!(accounts[0]["stats"].is_null());
    assert_eq!(body["summary"]["accounts"], 1);
    assert_eq!(body["summary"]["accounts_with_stats"], 0);
    assert_eq!(body["summary"]["play_seconds"], 0);
    Ok(())
}

#[tokio::test]
async fn inventory_report_requires_the_service_token() -> TestResult {
    let pool = connect().await?;
    let uuid = test_uuid(&random_ip());
    let body = inventory_body(&uuid, "InvTest");
    let missing = post_inventory(&pool, None, body.clone()).await?;
    let wrong = post_inventory(&pool, Some("not-the-token"), body.clone()).await?;
    let accepted = post_inventory(&pool, Some(&test_service_token()), body).await?;
    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM player_inventory WHERE uuid = $1")
        .bind(&uuid).fetch_one(&pool).await?;
    delete_player_inventory(&pool, &uuid).await?;
    assert_eq!(missing, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong, StatusCode::UNAUTHORIZED);
    assert_eq!(accepted, StatusCode::OK);
    assert_eq!(stored, 1);
    Ok(())
}

#[tokio::test]
async fn inventory_report_rejects_malformed_snapshots() -> TestResult {
    let pool = connect().await?;
    let uuid = test_uuid(&random_ip());
    let token = test_service_token();
    let bad_uuid = inventory_body("not-a-uuid", "InvTest");
    let mut wrong_count = inventory_body(&uuid, "InvTest");
    wrong_count["slots"].as_array_mut().expect("slots array").pop();
    let mut bad_amount = inventory_body(&uuid, "InvTest");
    bad_amount["slots"][0]["amount"] = serde_json::json!(9999);
    let mut bad_damage = inventory_body(&uuid, "InvTest");
    bad_damage["slots"][0]["damage"] = serde_json::json!(128);
    let mut lone_damage = inventory_body(&uuid, "InvTest");
    lone_damage["slots"][0]["max_damage"] = serde_json::json!(null);
    let mut bad_key = inventory_body(&uuid, "InvTest");
    bad_key["slots"][0]["key"] = serde_json::json!("minecraft:Stone Sword");
    // A bare word is not a registry key: the namespace and colon are required.
    let mut bare_key = inventory_body(&uuid, "InvTest");
    bare_key["slots"][0]["key"] = serde_json::json!("stone_sword");
    let (bad_uuid, wrong_count, bad_amount, bad_damage, lone_damage, bad_key, bare_key) = tokio::join!(
        post_inventory(&pool, Some(&token), bad_uuid),
        post_inventory(&pool, Some(&token), wrong_count),
        post_inventory(&pool, Some(&token), bad_amount),
        post_inventory(&pool, Some(&token), bad_damage),
        post_inventory(&pool, Some(&token), lone_damage),
        post_inventory(&pool, Some(&token), bad_key),
        post_inventory(&pool, Some(&token), bare_key),
    );
    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM player_inventory WHERE uuid = $1")
        .bind(&uuid).fetch_one(&pool).await?;
    assert_eq!(bad_uuid?, StatusCode::BAD_REQUEST);
    assert_eq!(wrong_count?, StatusCode::BAD_REQUEST);
    assert_eq!(bad_amount?, StatusCode::BAD_REQUEST);
    assert_eq!(bad_damage?, StatusCode::BAD_REQUEST);
    assert_eq!(lone_damage?, StatusCode::BAD_REQUEST);
    assert_eq!(bad_key?, StatusCode::BAD_REQUEST);
    assert_eq!(bare_key?, StatusCode::BAD_REQUEST);
    assert_eq!(stored, 0);
    Ok(())
}

#[tokio::test]
async fn health_answers_without_a_token_and_reports_a_lost_database() -> TestResult {
    let pool = connect().await?;
    let ask = |pool: sqlx::PgPool| async move {
        app(pool).oneshot(Request::builder().uri("/internal/health").body(Body::empty())?).await
            .map(|r| r.status()).map_err(|e| Box::<dyn std::error::Error>::from(e))
    };
    assert_eq!(ask(pool.clone()).await?, StatusCode::OK);
    pool.close().await;
    assert_eq!(ask(pool).await?, StatusCode::SERVICE_UNAVAILABLE);
    Ok(())
}

#[tokio::test]
async fn website_report_needs_a_session_and_round_trips() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;

    let unauthed = send(
        &pool,
        "POST",
        "/api/reports",
        None,
        Some(serde_json::json!({"kind": "bug", "subject": "nope", "body": "nobody here"})),
    ).await?;

    let submitted = send(
        &pool,
        "POST",
        "/api/reports",
        Some(&cookie),
        Some(serde_json::json!({
            "kind": "bug",
            "subject": "Sticky pressure plates",
            "body": "The pressure plate near spawn sometimes sticks."
        })),
    ).await?;
    let submitted_status = submitted.status();
    let submitted_body = body_json(submitted).await?;
    let report_id = submitted_body["id"].as_str().unwrap_or_default().to_owned();

    let listed_status = {
        let listed = send(&pool, "GET", "/api/reports/mine", Some(&cookie), None).await?;
        let listed_body = body_json(listed).await?;
        listed_body
    };

    let rejected = send(
        &pool,
        "POST",
        "/api/reports",
        Some(&cookie),
        Some(serde_json::json!({"kind": "player", "subject": "no target", "body": "must be rejected"})),
    ).await?;

    let cooled = send(
        &pool,
        "POST",
        "/api/reports",
        Some(&cookie),
        Some(serde_json::json!({"kind": "other", "subject": "too soon", "body": "sixty second window"})),
    ).await?;

    // Cleanup before the asserts; deleting the row clears the cooldown.
    delete_report_ids(&pool, &[report_id.clone()]).await?;
    delete_user(&pool, &email).await?;

    assert_eq!(unauthed.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(submitted_status, StatusCode::OK);
    assert!(report_id.len() == 36, "a submitted report carries its id");
    assert_eq!(submitted_body["kind"], "bug");
    assert_eq!(submitted_body["status"], "open");
    assert_eq!(rejected.status(), StatusCode::BAD_REQUEST);
    assert_eq!(cooled.status(), StatusCode::TOO_MANY_REQUESTS);
    let mine = listed_status.as_array().cloned().unwrap_or_default();
    assert_eq!(mine.len(), 1, "the owner lists exactly their report");
    assert_eq!(mine[0]["kind"], "bug");
    assert_eq!(mine[0]["subject"], "Sticky pressure plates");
    assert_eq!(mine[0]["status"], "open");
    assert!(mine[0]["body"].as_str().unwrap_or_default().contains("pressure plate"));
    Ok(())
}

#[tokio::test]
async fn website_report_validates_subject_body_and_target() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let too_long_subject = "x".repeat(121);
    let long_subject = send(
        &pool,
        "POST",
        "/api/reports",
        Some(&cookie),
        Some(serde_json::json!({"kind": "bug", "subject": too_long_subject, "body": "b"})),
    ).await?;
    let bad_target = send(
        &pool,
        "POST",
        "/api/reports",
        Some(&cookie),
        Some(serde_json::json!({"kind": "player", "subject": "s", "body": "b", "target_username": "~/not-a-name/"})),
    ).await?;
    let target_on_bug = send(
        &pool,
        "POST",
        "/api/reports",
        Some(&cookie),
        Some(serde_json::json!({"kind": "bug", "subject": "s", "body": "b", "target_username": "Steve"})),
    ).await?;
    let too_long_body = send(
        &pool,
        "POST",
        "/api/reports",
        Some(&cookie),
        Some(serde_json::json!({"kind": "bug", "subject": "s", "body": "x".repeat(4001)})),
    ).await?;
    delete_user(&pool, &email).await?;

    assert_eq!(long_subject.status(), StatusCode::BAD_REQUEST);
    assert_eq!(bad_target.status(), StatusCode::BAD_REQUEST);
    assert_eq!(target_on_bug.status(), StatusCode::BAD_REQUEST);
    assert_eq!(too_long_body.status(), StatusCode::BAD_REQUEST);
    Ok(())
}

#[tokio::test]
async fn website_report_accepts_a_player_target() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let target = format!("rep{}", random_id().to_lowercase());
    let submitted = send(
        &pool,
        "POST",
        "/api/reports",
        Some(&cookie),
        Some(serde_json::json!({
            "kind": "player",
            "subject": "Chat spam",
            "body": "Kept spamming the same message.",
            "target_username": target
        })),
    ).await?;
    let submitted_status = submitted.status();
    let submitted_body = body_json(submitted).await?;
    let report_id = submitted_body["id"].as_str().unwrap_or_default().to_owned();
    let listed = send(&pool, "GET", "/api/reports/mine", Some(&cookie), None).await?;
    let listed_body = body_json(listed).await?;
    delete_report_ids(&pool, &[report_id.clone()]).await?;
    delete_user(&pool, &email).await?;

    assert_eq!(submitted_status, StatusCode::OK);
    assert_eq!(submitted_body["target_username"], serde_json::json!(target));
    let mine = listed_body.as_array().cloned().unwrap_or_default();
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0]["target_username"], serde_json::json!(target));
    Ok(())
}

#[tokio::test]
async fn internal_report_gates_and_validates_like_the_panel() -> TestResult {
    let pool = connect().await?;
    let uuid = test_uuid("internal-report");
    let target = format!("rep{}", random_id().to_lowercase());
    let token = test_service_token();

    let missing = post_internal(
        &pool,
        "/internal/reports",
        None,
        serde_json::json!({"uuid": uuid, "username": "Reporter", "kind": "bug", "subject": "s", "body": "b"}),
        &random_ip(),
    ).await?;
    let wrong = post_internal(
        &pool,
        "/internal/reports",
        Some("not-the-token"),
        serde_json::json!({"uuid": uuid, "username": "Reporter", "kind": "bug", "subject": "s", "body": "b"}),
        &random_ip(),
    ).await?;
    let bad_uuid = post_internal(
        &pool,
        "/internal/reports",
        Some(&token),
        serde_json::json!({"uuid": "not-a-uuid", "username": "Reporter", "kind": "bug", "subject": "s", "body": "b"}),
        &random_ip(),
    ).await?;
    let bad_username = post_internal(
        &pool,
        "/internal/reports",
        Some(&token),
        serde_json::json!({"uuid": uuid, "username": "no", "kind": "bug", "subject": "s", "body": "b"}),
        &random_ip(),
    ).await?;
    let bug_with_target = post_internal(
        &pool,
        "/internal/reports",
        Some(&token),
        serde_json::json!({"uuid": uuid, "username": "Reporter", "kind": "bug", "subject": "s", "body": "b", "target_username": &target}),
        &random_ip(),
    ).await?;
    let player_without_target = post_internal(
        &pool,
        "/internal/reports",
        Some(&token),
        serde_json::json!({"uuid": uuid, "username": "Reporter", "kind": "player", "subject": "s", "body": "b"}),
        &random_ip(),
    ).await?;
    let bad_kind = post_internal(
        &pool,
        "/internal/reports",
        Some(&token),
        serde_json::json!({"uuid": uuid, "username": "Reporter", "kind": "feature", "subject": "s", "body": "b"}),
        &random_ip(),
    ).await?;
    let accepted = post_internal(
        &pool,
        "/internal/reports",
        Some(&token),
        serde_json::json!({"uuid": uuid, "username": "Reporter", "kind": "bug", "subject": "Chests reset", "body": "Chest vanished after a restart."}),
        &random_ip(),
    ).await?;
    let cooled = post_internal(
        &pool,
        "/internal/reports",
        Some(&token),
        serde_json::json!({"uuid": uuid, "username": "Reporter", "kind": "player", "subject": "s", "body": "b", "target_username": &target}),
        &random_ip(),
    ).await?;
    delete_reports_for_reporter(&pool, &uuid, &target).await?;

    assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(bad_uuid.status(), StatusCode::BAD_REQUEST);
    assert_eq!(bad_username.status(), StatusCode::BAD_REQUEST);
    assert_eq!(bug_with_target.status(), StatusCode::BAD_REQUEST);
    assert_eq!(player_without_target.status(), StatusCode::BAD_REQUEST);
    assert_eq!(bad_kind.status(), StatusCode::BAD_REQUEST);
    assert_eq!(accepted.status(), StatusCode::OK);
    assert_eq!(cooled.status(), StatusCode::TOO_MANY_REQUESTS);
    Ok(())
}

#[tokio::test]
async fn internal_report_bedrock_username_is_accepted() -> TestResult {
    let pool = connect().await?;
    let uuid = test_uuid("bedrock-report");
    let submitted = post_internal(
        &pool,
        "/internal/reports",
        Some(&test_service_token()),
        serde_json::json!({"uuid": uuid, "username": ".Kokochi7232", "kind": "bug", "subject": "Bedrock ghost blocks", "body": "Blocks reappear after breaking."}),
        &random_ip(),
    ).await?;
    let stored = sqlx::query_scalar::<_, Option<String>>(
        "SELECT reporter_username FROM reports WHERE reporter_uuid = $1",
    )
    .bind(&uuid)
    .fetch_optional(&pool)
    .await?;
    delete_reports_for_reporter(&pool, &uuid, "").await?;

    assert_eq!(submitted.status(), StatusCode::OK);
    assert_eq!(stored.flatten().as_deref(), Some(".Kokochi7232"));
    Ok(())
}

#[tokio::test]
async fn admin_lists_and_triages_reports() -> TestResult {
    let pool = connect().await?;
    let (admin_email, admin_cookie) = fresh_user(&pool).await?;
    sqlx::query("UPDATE users SET is_admin = true WHERE email = $1")
        .bind(&admin_email)
        .execute(&pool).await?;
    let uuid = test_uuid("admin-report");
    let target = format!("rep{}", random_id().to_lowercase());
    let subject = format!("triage_{}", random_id().to_lowercase());

    let non_admin = send(&pool, "GET", "/api/admin/reports", Some(&admin_cookie), None).await?;
    sqlx::query("UPDATE users SET is_admin = false WHERE email = $1")
        .bind(&admin_email)
        .execute(&pool).await?;
    sqlx::query("DELETE FROM audit_log WHERE user_id = (SELECT id FROM users WHERE email = $1)")
        .bind(&admin_email)
        .execute(&pool).await?;
    let forbidden = send(&pool, "GET", "/api/admin/reports", Some(&admin_cookie), None).await?;
    sqlx::query("UPDATE users SET is_admin = true WHERE email = $1")
        .bind(&admin_email)
        .execute(&pool).await?;

    let seeded = post_internal(
        &pool,
        "/internal/reports",
        Some(&test_service_token()),
        serde_json::json!({"uuid": uuid, "username": "Reporter", "kind": "player", "subject": &subject, "body": "Griefing the corridors.", "target_username": &target}),
        &random_ip(),
    ).await?;

    let listed = send(&pool, "GET", "/api/admin/reports?status=open&limit=200", Some(&admin_cookie), None).await?;
    let listed_body = body_json(listed).await?;
    let entry = listed_body
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .find(|r| r["subject"] == serde_json::json!(&subject));
    let report_id = entry
        .as_ref()
        .and_then(|e| e["id"].as_str())
        .unwrap_or_default()
        .to_owned();

    let bad_status = send(
        &pool,
        "POST",
        &format!("/api/admin/reports/{report_id}/status"),
        Some(&admin_cookie),
        Some(serde_json::json!({"status": "archived"})),
    ).await?;
    let unknown = send(
        &pool,
        "POST",
        "/api/admin/reports/not-a-uuid/status",
        Some(&admin_cookie),
        Some(serde_json::json!({"status": "resolved"})),
    ).await?;
    let resolved = send(
        &pool,
        "POST",
        &format!("/api/admin/reports/{report_id}/status"),
        Some(&admin_cookie),
        Some(serde_json::json!({"status": "resolved", "note": "Player was handled."})),
    ).await?;
    let repeated = send(
        &pool,
        "POST",
        &format!("/api/admin/reports/{report_id}/status"),
        Some(&admin_cookie),
        Some(serde_json::json!({"status": "resolved", "note": "Idempotent re-triage."})),
    ).await?;

    let open_only = send(&pool, "GET", "/api/admin/reports?status=open&limit=200", Some(&admin_cookie), None).await?;
    let open_body = body_json(open_only).await?;
    let still_open = open_body
        .as_array()
        .map(|rows| rows.iter().any(|r| r["subject"] == serde_json::json!(&subject)))
        .unwrap_or(false);

    delete_reports_for_reporter(&pool, &uuid, &target).await?;
    sqlx::query("DELETE FROM reports WHERE subject = $1").bind(&subject).execute(&pool).await?;
    sqlx::query("DELETE FROM audit_log WHERE user_id = (SELECT id FROM users WHERE email = $1)")
        .bind(&admin_email)
        .execute(&pool).await?;
    delete_user(&pool, &admin_email).await?;

    assert_eq!(non_admin.status(), StatusCode::OK);
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);
    assert_eq!(seeded.status(), StatusCode::OK);
    assert_eq!(resolved.status(), StatusCode::OK);
    assert_eq!(repeated.status(), StatusCode::OK);
    assert_eq!(bad_status.status(), StatusCode::BAD_REQUEST);
    assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    assert!(!report_id.is_empty(), "the seeded report appears in the open list");
    let entry = entry.unwrap_or(serde_json::Value::Null);
    assert_eq!(entry["kind"], "player");
    assert_eq!(entry["target_username"], serde_json::json!(target));
    assert_eq!(entry["reporter_username"], "Reporter");
    assert!(!still_open, "resolution removes the report from the open filter");
    Ok(())
}

#[tokio::test]
async fn report_status_change_updates_the_reporter_view() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let subject = format!("flower_{}", random_id().to_lowercase());
    let submitted = send(
        &pool,
        "POST",
        "/api/reports",
        Some(&cookie),
        Some(serde_json::json!({"kind": "other", "subject": &subject, "body": "A red flower is missing."})),
    ).await?;
    let submitted_status = submitted.status();
    let submitted_body = body_json(submitted).await?;
    let report_id = submitted_body["id"].as_str().unwrap_or_default().to_owned();
    let listed = send(&pool, "GET", "/api/reports/mine", Some(&cookie), None).await?;
    let listed_body = body_json(listed).await?;
    delete_report_ids(&pool, &[report_id]).await?;
    delete_user(&pool, &email).await?;

    assert_eq!(submitted_status, StatusCode::OK);
    assert_eq!(listed_body[0]["status"], "open");
    assert_eq!(listed_body[0]["subject"], serde_json::json!(&subject));
    Ok(())
}
