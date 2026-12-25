use super::*;

async fn pocket(pool: &sqlx::PgPool, uuid: &str) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid=$1").bind(uuid).fetch_one(pool).await
}

#[tokio::test]
async fn head_money_moves_once_and_only_to_who_picks_the_head_up() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let token = test_service_token();
    let random = random_id();
    let ip = "127.0.0.1";
    let [victim, killer, finder] = ["v", "k", "f"].map(|who| test_uuid(&format!("{who}{random}")));
    for (uuid, name, coins) in [(&victim, "Victim", 700_i64), (&killer, "Killer", 5), (&finder, "Finder", 0)] {
        sqlx::query("INSERT INTO player_stats(uuid,username,coins) VALUES($1,$2,$3)")
            .bind(uuid).bind(name).bind(coins).execute(&pool).await?;
    }
    let id = test_uuid(&format!("head{random}"));
    let drop = serde_json::json!({"id": id, "victim": victim, "killer": killer});
    assert_eq!(post_internal(&pool, "/internal/heads/drop", None, drop.clone(), ip).await?.status(), StatusCode::UNAUTHORIZED);
    // The same drop sent twice takes the coins once, also when new coins arrived in between.
    for _ in 0..2 {
        let answer = body_json(post_internal(&pool, "/internal/heads/drop", Some(&token), drop.clone(), ip).await?).await?;
        assert_eq!(answer["amount"], 700);
        sqlx::query("UPDATE player_stats SET coins = 30 WHERE uuid=$1").bind(&victim).execute(&pool).await?;
    }
    assert_eq!(pocket(&pool, &victim).await?, 30);
    assert_eq!(pocket(&pool, &killer).await?, 5, "killing alone pays nothing");

    let claim = |uuid: &str| serde_json::json!({"id": id, "uuid": uuid});
    for _ in 0..2 {
        let answer = body_json(post_internal(&pool, "/internal/heads/claim", Some(&token), claim(&finder), ip).await?).await?;
        assert_eq!((answer["amount"].as_i64(), answer["coins"].as_i64()), (Some(700), Some(700)));
    }
    assert_eq!(post_internal(&pool, "/internal/heads/claim", Some(&token), claim(&killer), ip).await?.status(), StatusCode::CONFLICT);
    let unknown = serde_json::json!({"id": test_uuid("no such head"), "uuid": killer});
    assert_eq!(post_internal(&pool, "/internal/heads/claim", Some(&token), unknown, ip).await?.status(), StatusCode::NOT_FOUND);

    // Nobody came for the second head: a day later the coins are back.
    let second = test_uuid(&format!("second{random}"));
    let drop = serde_json::json!({"id": second, "victim": victim, "killer": killer});
    post_internal(&pool, "/internal/heads/drop", Some(&token), drop, ip).await?;
    assert_eq!(pocket(&pool, &victim).await?, 0);
    return_unclaimed_heads(&pool).await.map_err(|status| status.to_string())?;
    assert_eq!(pocket(&pool, &victim).await?, 0, "too early");
    sqlx::query("UPDATE head_drops SET created_at = now() - interval '25 hours' WHERE id=$1::uuid").bind(&second).execute(&pool).await?;
    return_unclaimed_heads(&pool).await.map_err(|status| status.to_string())?;
    assert_eq!(pocket(&pool, &victim).await?, 30);
    let own = serde_json::json!({"id": second, "uuid": victim});
    assert_eq!(post_internal(&pool, "/internal/heads/claim", Some(&token), own, ip).await?.status(), StatusCode::CONFLICT);
    assert_eq!(pocket(&pool, &victim).await?, 30);
    drop_budget_pool(admin, pool, schema).await
}
