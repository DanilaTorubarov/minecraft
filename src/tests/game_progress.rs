use super::*;

#[tokio::test]
async fn game_progress_is_stored_replaced_and_public() -> TestResult {
    let pool = connect().await?;
    let token = test_service_token();
    let uuid = test_uuid("game-progress");
    sqlx::query("INSERT INTO player_stats (uuid, username) VALUES ($1, 'ProgressHero')").bind(&uuid).execute(&pool).await?;
    let path = format!("/api/players/{uuid}/progress");
    let empty = body_json(send(&pool, "GET", &path, None, None).await?).await?;
    assert!(empty["updated_at"].is_null());

    for mined in [5, 9] {
        let report = serde_json::json!({"players": [{"uuid": uuid,
            "stats": {"minecraft:mined": {"minecraft:stone": mined}},
            "advancements": {"minecraft:story/root": {"done": true, "steps": 1, "at": "2026-12-25 14:44:24 +0000"}}}]});
        let stored = post_internal(&pool, "/internal/progress/report", Some(&token), report, &random_ip()).await?;
        assert_eq!(stored.status(), StatusCode::OK);
    }
    let view = body_json(send(&pool, "GET", &path, None, None).await?).await?;
    assert_eq!(view["stats"]["minecraft:mined"]["minecraft:stone"], 9);
    assert_eq!(view["advancements"]["minecraft:story/root"]["done"], true);
    assert!(view["updated_at"].is_string());

    let bad = serde_json::json!({"players": [{"uuid": uuid, "stats": {"<b>": {"minecraft:stone": 1}}, "advancements": {}}]});
    let refused = post_internal(&pool, "/internal/progress/report", Some(&token), bad.clone(), &random_ip()).await?;
    assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
    let no_token = post_internal(&pool, "/internal/progress/report", None, bad, &random_ip()).await?;
    assert_eq!(no_token.status(), StatusCode::UNAUTHORIZED);
    Ok(())
}

#[test]
fn achievements_climb_through_their_levels() {
    let at = |value| PlayerProfileBadge::new("builder", value, &[1_000, 10_000, 100_000]);
    assert_eq!((at(999).unlocked, at(999).level, at(999).target), (false, 0, 1_000));
    assert_eq!((at(1_000).unlocked, at(1_000).level, at(1_000).target), (true, 1, 10_000));
    assert_eq!((at(5_000_000).level, at(5_000_000).target), (3, 100_000));
    assert!(profile_badges(None, 0, 0, false).iter().all(|badge| !badge.unlocked));
}

#[tokio::test]
async fn role_prefix_gradient_and_animation_reach_the_game() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    sqlx::query("UPDATE users SET is_admin = true WHERE email = $1").bind(&email).execute(&pool).await?;
    let name = format!("Role {}", random_id());
    let role = |color_to: &str, animation: &str| serde_json::json!({
        "name": name, "prefix": "[GLOW]", "color": "#FF0000", "color_to": color_to, "animation": animation});
    for (color_to, animation) in [("blue", "flow"), ("#0000ff", "explode")] {
        let refused = send(&pool, "POST", "/api/admin/roles", Some(&cookie), Some(role(color_to, animation))).await?;
        assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
    }
    let created = send(&pool, "POST", "/api/admin/roles", Some(&cookie), Some(role("#0000FF", "flow"))).await?;
    assert!(created.status().is_success(), "{}", created.status());

    let role_id: i64 = sqlx::query_scalar("SELECT id::bigint FROM custom_roles WHERE name = $1").bind(&name).fetch_one(&pool).await?;
    let player = format!("G{}", &random_id()[..10]);
    sqlx::query("INSERT INTO player_custom_roles (username_lower, username, role_id) VALUES (lower($1), $1, $2)")
        .bind(&player).bind(role_id).execute(&pool).await?;
    let synced = post_internal(&pool, "/internal/admin/sync", Some(&test_service_token()), serde_json::json!({"tps": [20.0]}), &random_ip()).await?;
    let synced = body_json(synced).await?;
    let sent = synced["player_prefixes"].as_array().unwrap().iter().find(|p| p["username"] == player.as_str()).unwrap();
    assert_eq!((sent["color_to"].as_str(), sent["animation"].as_str()), (Some("#0000ff"), Some("flow")));
    sqlx::query("DELETE FROM custom_roles WHERE id = $1").bind(role_id).execute(&pool).await?;
    Ok(())
}
