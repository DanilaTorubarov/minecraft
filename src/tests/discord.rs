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
