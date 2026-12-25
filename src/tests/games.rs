use super::*;

#[tokio::test]
async fn chest_spin_moves_real_coins_and_a_retry_never_charges_twice() -> TestResult {
    let pool = connect().await?;
    let (email, cookie, uuid) = paid_player(&pool, 1_000).await?;
    let client_id = test_uuid(&random_ip());
    let spin = post_session(
        &pool,
        "/api/minigames/chest/spin",
        &cookie,
        serde_json::json!({ "uuid": uuid, "bet": 50, "client_id": client_id })
    ).await?;
    let spin_status = spin.status();
    let spin = body_json(spin).await?;
    let round_id = spin["round_id"].as_str().unwrap_or_default().to_owned();
    let payout = spin["payout"].as_i64().unwrap_or(-1);
    let multiplier = spin["multiplier_x100"].as_i64().unwrap_or(-1);
    let reported = spin["balance"].as_i64().unwrap_or(-1);
    let reels = spin["reels"].as_array().cloned().unwrap_or_default();
    let after_spin = bank_coins_of(&pool, &email).await?;
    let row = round_row(&pool, &round_id).await?;

    // The same client id is the same spin: a retry must not buy a second one.
    let retry = post_session(
        &pool,
        "/api/minigames/chest/spin",
        &cookie,
        serde_json::json!({ "uuid": uuid, "bet": 50, "client_id": client_id })
    ).await?;
    let retry_status = retry.status();
    let retry = body_json(retry).await?;
    let after_retry = bank_coins_of(&pool, &email).await?;
    let pocket_after = coins_of(&pool, &uuid).await?;
    let unlinked = send(&pool, "DELETE", &format!("/api/link/{uuid}"), Some(&cookie), None).await?.status();
    let recovered = post_session(&pool, "/api/minigames/chest/spin", &cookie,
        serde_json::json!({"uuid":uuid,"bet":50,"client_id":client_id})).await?;
    let recovered_status = recovered.status();
    let recovered = body_json(recovered).await?;
    delete_player_stats(&pool, &uuid).await?;
    delete_user(&pool, &email).await?;

    assert_eq!(unlinked, StatusCode::NO_CONTENT);
    assert_eq!(recovered_status, StatusCode::OK, "a receipt survives unlinking");
    assert_eq!(recovered["round_id"], serde_json::json!(round_id));
    assert_eq!(spin_status, StatusCode::OK);
    assert_eq!(retry_status, StatusCode::OK);
    assert_eq!(reels.len(), 3, "a spin lands three reels");
    // The payout comes from the server's own roll, and the balance follows it.
    assert_eq!(payout, 50 * multiplier / 100, "the payout matches the multiplier");
    assert_eq!(after_spin, 1_000 - 50 + payout, "stake out of bank, winnings in");
    assert_eq!(pocket_after, 1_000, "pocket money is untouched by minigames");
    assert_eq!(reported, after_spin, "the reported balance is the stored balance");
    assert_eq!(row.0, "settled");
    assert_eq!(row.1, 50, "the round records the stake");
    assert_eq!(row.2, payout);
    assert_eq!(row.3.as_deref(), Some(if payout > 0 { "paid" } else { "lost" }));
    assert_eq!(retry["round_id"], serde_json::json!(round_id), "the retry is the same spin");
    assert_eq!(retry["payout"], serde_json::json!(payout));
    assert_eq!(after_retry, after_spin, "a retry is never charged");
    Ok(())
}

#[tokio::test]
async fn chest_spin_refuses_another_users_account_and_a_stake_it_cannot_cover() -> TestResult {
    let pool = connect().await?;
    let (owner_email, _, owner_uuid) = paid_player(&pool, 1_000).await?;
    let (stranger_email, stranger_cookie, stranger_uuid) = paid_player(&pool, 1_000).await?;
    let client_id = test_uuid(&random_ip());

    // Someone else's linked account is simply not there.
    let foreign = post_session(
        &pool,
        "/api/minigames/chest/spin",
        &stranger_cookie,
        serde_json::json!({ "uuid": owner_uuid, "bet": 50, "client_id": client_id })
    ).await?.status();
    let anonymous = post_json(
        &pool,
        "/api/minigames/chest/spin",
        serde_json::json!({ "uuid": owner_uuid, "bet": 50, "client_id": client_id })
    ).await?;
    // A stake below the minimum, above the player's balance, or with no usable id.
    let under = post_session(
        &pool,
        "/api/minigames/chest/spin",
        &stranger_cookie,
        serde_json::json!({ "uuid": stranger_uuid, "bet": 1, "client_id": client_id })
    ).await?.status();
    let over = post_session(
        &pool,
        "/api/minigames/chest/spin",
        &stranger_cookie,
        serde_json::json!({ "uuid": stranger_uuid, "bet": 10_000_000, "client_id": client_id })
    ).await?.status();
    let malformed = post_session(
        &pool,
        "/api/minigames/chest/spin",
        &stranger_cookie,
        serde_json::json!({ "uuid": stranger_uuid, "bet": 50, "client_id": "not-a-uuid" })
    ).await?.status();

    // A balance that cannot cover the stake: refused, and nothing is taken.
    let (broke_email, broke_cookie, broke_uuid) = paid_player(&pool, 20).await?;
    let refused = post_session(
        &pool,
        "/api/minigames/chest/spin",
        &broke_cookie,
        serde_json::json!({ "uuid": broke_uuid, "bet": 50, "client_id": client_id })
    ).await?.status();
    let untouched = bank_coins_of(&pool, &broke_email).await?;

    delete_player_stats(&pool, &owner_uuid).await?;
    delete_user(&pool, &owner_email).await?;
    delete_player_stats(&pool, &stranger_uuid).await?;
    delete_user(&pool, &stranger_email).await?;
    delete_player_stats(&pool, &broke_uuid).await?;
    delete_user(&pool, &broke_email).await?;

    assert_eq!(foreign, StatusCode::NOT_FOUND, "a UUID that is not yours is not found");
    assert_eq!(anonymous, StatusCode::UNAUTHORIZED);
    assert_eq!(under, StatusCode::BAD_REQUEST);
    assert_eq!(over, StatusCode::BAD_REQUEST, "a stake above max_bet is refused as bad request");
    assert_eq!(malformed, StatusCode::BAD_REQUEST);
    assert_eq!(refused, StatusCode::CONFLICT, "an unaffordable stake is a conflict");
    assert_eq!(untouched, 20, "a refused stake leaves the balance alone");
    Ok(())
}

#[tokio::test]
async fn mines_round_names_only_opened_cells_and_pays_out_once() -> TestResult {
    let pool = connect().await?;
    let (email, cookie, uuid) = paid_player(&pool, 1_000).await?;
    let started = post_session(
        &pool,
        "/api/minigames/mines/start",
        &cookie,
        serde_json::json!({ "uuid": uuid, "bet": 100, "mines": 8 })
    ).await?;
    let started_status = started.status();
    let started = body_json(started).await?;
    let round_id = started["round_id"].as_str().unwrap_or_default().to_owned();
    let charged = bank_coins_of(&pool, &email).await?;
    let board = mines_board(&pool, &round_id).await?;
    let iron_cells: Vec<i64> = board
        .iter()
        .enumerate()
        .filter(|(_, content)| content.as_str() == "iron")
        .take(2)
        .map(|(index, _)| index as i64)
        .collect();

    let first = post_session(
        &pool,
        "/api/minigames/mines/reveal",
        &cookie,
        serde_json::json!({ "round_id": round_id, "cell": iron_cells[0] })
    ).await?;
    let first = body_json(first).await?;
    // Opening the same cell again is not an error: it is the same round.
    let repeat = post_session(
        &pool,
        "/api/minigames/mines/reveal",
        &cookie,
        serde_json::json!({ "round_id": round_id, "cell": iron_cells[0] })
    ).await?;
    let repeat = body_json(repeat).await?;
    let second = post_session(
        &pool,
        "/api/minigames/mines/reveal",
        &cookie,
        serde_json::json!({ "round_id": round_id, "cell": iron_cells[1] })
    ).await?;
    let second = body_json(second).await?;
    let cashout = post_session(
        &pool,
        "/api/minigames/mines/cashout",
        &cookie,
        serde_json::json!({ "round_id": round_id })
    ).await?;
    let cashout_status = cashout.status();
    let cashout = body_json(cashout).await?;
    let payout = cashout["payout"].as_i64().unwrap_or(-1);
    let after_cashout = bank_coins_of(&pool, &email).await?;
    // Repeating a successful cash-out returns the settled round and pays nothing.
    let again = post_session(
        &pool,
        "/api/minigames/mines/cashout",
        &cookie,
        serde_json::json!({ "round_id": round_id })
    ).await?;
    let again_status = again.status();
    let again = body_json(again).await?;
    let after_again = bank_coins_of(&pool, &email).await?;
    let row = round_row(&pool, &round_id).await?;
    delete_player_stats(&pool, &uuid).await?;
    delete_user(&pool, &email).await?;

    assert_eq!(started_status, StatusCode::OK);
    assert_eq!(started["bet"], serde_json::json!(100));
    assert_eq!(started["mines"], serde_json::json!(8));
    assert_eq!(started["multiplier_x100"], serde_json::json!(100), "a fresh field starts at x1");
    assert_eq!(started["revealed"].as_array().map(Vec::len), Some(0), "the field arrives hidden");
    assert_eq!(charged, 900, "the stake leaves the balance when the round starts");
    assert_eq!(board.len(), MINES_CELLS);
    assert_eq!(first["status"], serde_json::json!("active"));
    assert_eq!(first["multiplier_x100"], serde_json::json!(135), "one iron ingot pays +0.35");
    assert_eq!(repeat["multiplier_x100"], first["multiplier_x100"], "a repeat reveals nothing");
    assert_eq!(second["multiplier_x100"], serde_json::json!(170));
    assert_eq!(second["cashout"], serde_json::json!(170));
    assert_eq!(cashout_status, StatusCode::OK);
    assert_eq!(cashout["status"], serde_json::json!("settled"));
    assert_eq!(cashout["outcome"], serde_json::json!("paid"));
    assert_eq!(
        cashout["revealed"].as_array().map(Vec::len),
        Some(MINES_CELLS),
        "a settled round shows the whole field"
    );
    assert_eq!(payout, 170, "two iron ingots on a stake of 100");
    assert_eq!(after_cashout, 900 + payout);
    assert_eq!(again_status, StatusCode::OK);
    assert_eq!(again["payout"], serde_json::json!(payout));
    assert_eq!(after_again, after_cashout, "a repeated cash-out never pays twice");
    assert_eq!(row.0, "settled");
    assert_eq!(row.2, payout);
    Ok(())
}

#[tokio::test]
async fn mines_explosion_forfeits_the_stake_and_the_next_round_starts_clean() -> TestResult {
    let pool = connect().await?;
    let (email, cookie, uuid) = paid_player(&pool, 1_000).await?;
    let started = post_session(
        &pool,
        "/api/minigames/mines/start",
        &cookie,
        serde_json::json!({ "uuid": uuid, "bet": 100, "mines": 8 })
    ).await?;
    let started = body_json(started).await?;
    let round_id = started["round_id"].as_str().unwrap_or_default().to_owned();
    let board = mines_board(&pool, &round_id).await?;
    let tnt = cell_of(&board, "tnt") as i64;
    let exploded = post_session(
        &pool,
        "/api/minigames/mines/reveal",
        &cookie,
        serde_json::json!({ "round_id": round_id, "cell": tnt })
    ).await?;
    let exploded_status = exploded.status();
    let exploded = body_json(exploded).await?;
    let after = bank_coins_of(&pool, &email).await?;
    let row = round_row(&pool, &round_id).await?;
    // The settled round no longer blocks the next one.
    let next = post_session(
        &pool,
        "/api/minigames/mines/start",
        &cookie,
        serde_json::json!({ "uuid": uuid, "bet": 100, "mines": 8 })
    ).await?;
    let next_status = next.status();
    let next = body_json(next).await?;
    let after_next = bank_coins_of(&pool, &email).await?;
    delete_player_stats(&pool, &uuid).await?;
    delete_user(&pool, &email).await?;

    assert_eq!(exploded_status, StatusCode::OK);
    assert_eq!(exploded["status"], serde_json::json!("settled"));
    assert_eq!(exploded["outcome"], serde_json::json!("lost"));
    assert_eq!(exploded["payout"], serde_json::json!(0));
    assert_eq!(
        exploded["revealed"].as_array().map(Vec::len),
        Some(MINES_CELLS),
        "the TNT is shown once the round is over"
    );
    assert_eq!(after, 900, "the stake was taken at the start and is not returned");
    assert_eq!(row.0, "settled");
    assert_eq!(row.3.as_deref(), Some("lost"));
    assert_eq!(next_status, StatusCode::OK);
    assert_ne!(next["round_id"], serde_json::json!(round_id), "a fresh field, not the dead one");
    assert_eq!(after_next, 800);
    Ok(())
}

#[tokio::test]
async fn mines_start_resumes_a_live_round_and_refuses_the_impossible() -> TestResult {
    let pool = connect().await?;
    let (email, cookie, uuid) = paid_player(&pool, 1_000).await?;
    let started = post_session(
        &pool,
        "/api/minigames/mines/start",
        &cookie,
        serde_json::json!({ "uuid": uuid, "bet": 100, "mines": 8 })
    ).await?;
    let started = body_json(started).await?;
    let round_id = started["round_id"].as_str().unwrap_or_default().to_owned();

    // Starting again is the same field and the same single stake, whatever the
    // second request asked for.
    let resumed = post_session(
        &pool,
        "/api/minigames/mines/start",
        &cookie,
        serde_json::json!({ "uuid": uuid, "bet": 500, "mines": 16 })
    ).await?;
    let resumed_status = resumed.status();
    let resumed = body_json(resumed).await?;
    let charged_once = bank_coins_of(&pool, &email).await?;

    let early_cashout = post_session(
        &pool,
        "/api/minigames/mines/cashout",
        &cookie,
        serde_json::json!({ "round_id": round_id })
    ).await?.status();
    let bad_cell = post_session(
        &pool,
        "/api/minigames/mines/reveal",
        &cookie,
        serde_json::json!({ "round_id": round_id, "cell": 25 })
    ).await?.status();
    let bad_round = post_session(
        &pool,
        "/api/minigames/mines/reveal",
        &cookie,
        serde_json::json!({ "round_id": "bad", "cell": 0 })
    ).await?.status();
    let unknown_round = post_session(
        &pool,
        "/api/minigames/mines/reveal",
        &cookie,
        serde_json::json!({ "round_id": test_uuid(&random_ip()), "cell": 0 })
    ).await?.status();
    // A table that does not exist is refused before anything else happens.
    let wrong_mines = post_session(
        &pool,
        "/api/minigames/mines/start",
        &cookie,
        serde_json::json!({ "uuid": uuid, "bet": 100, "mines": 9 })
    ).await?.status();
    let state = get_with_cookie(&pool, "/api/minigames/state", Some(&cookie)).await?;
    let state = body_json(state).await?;

    // Another user cannot see or settle this round, not even to lose it.
    let (stranger_email, stranger_cookie) = fresh_user(&pool).await?;
    let no_round = post_session(
        &pool,
        "/api/minigames/mines/cashout",
        &stranger_cookie,
        serde_json::json!({ "round_id": round_id })
    ).await?.status();

    delete_player_stats(&pool, &uuid).await?;
    delete_user(&pool, &email).await?;
    delete_user(&pool, &stranger_email).await?;

    assert_eq!(resumed_status, StatusCode::OK);
    assert_eq!(resumed["round_id"], serde_json::json!(round_id), "starting twice resumes");
    assert_eq!(resumed["bet"], serde_json::json!(100), "the live stake is the one that stands");
    assert_eq!(resumed["mines"], serde_json::json!(8));
    assert_eq!(charged_once, 900, "a resume never stakes again");
    assert_eq!(early_cashout, StatusCode::BAD_REQUEST, "two ores are the minimum to cash out");
    assert_eq!(bad_cell, StatusCode::BAD_REQUEST);
    assert_eq!(bad_round, StatusCode::BAD_REQUEST);
    assert_eq!(unknown_round, StatusCode::NOT_FOUND);
    assert_eq!(wrong_mines, StatusCode::BAD_REQUEST, "9 TNT is not a table");
    assert_eq!(state["active"]["round_id"], serde_json::json!(round_id));
    assert_eq!(no_round, StatusCode::NOT_FOUND, "another user's round does not exist for you");
    Ok(())
}

#[tokio::test]
async fn mines_actions_enforce_expiry_without_loading_state() -> TestResult {
    let pool = connect().await?;
    let (email, cookie, uuid) = paid_player(&pool, 1_000).await?;
    let outcome: Result<_, Box<dyn std::error::Error>> = async {
        let mut answers = Vec::new();
        for action in ["reveal", "cashout"] {
            let started = body_json(post_session(&pool, "/api/minigames/mines/start", &cookie,
                serde_json::json!({"uuid":uuid,"bet":100,"mines":8})).await?).await?;
            let id = started["round_id"].as_str().ok_or("missing round")?;
            let board = mines_board(&pool,id).await?;
            // Open two safe cells so cashout would otherwise succeed.
            for cell in board.iter().enumerate().filter(|(_,v)| v.as_str()!="tnt").take(2).map(|(i,_)| i) {
                post_session(&pool,"/api/minigames/mines/reveal",&cookie,
                    serde_json::json!({"round_id":id,"cell":cell})).await?;
            }
            sqlx::query("UPDATE minigame_rounds SET created_at=now()-interval '16 minutes' WHERE id=$1::uuid")
                .bind(id).execute(&pool).await?;
            let answer = body_json(post_session(&pool,&format!("/api/minigames/mines/{action}"),&cookie,
                serde_json::json!({"round_id":id,"cell":cell_of(&board,"tnt")})).await?).await?;
            answers.push(answer);
        }
        Ok((answers, bank_coins_of(&pool,&email).await?))
    }.await;
    delete_player_stats(&pool,&uuid).await?;
    delete_user(&pool,&email).await?;
    let (answers,balance) = outcome?;
    for answer in answers {
        assert_eq!(answer["outcome"],"expired");
        assert_eq!(answer["payout"],0);
        assert_eq!(answer["payer_uuid"],uuid);
    }
    assert_eq!(balance,800,"expired rounds cannot pay out through a stale tab");
    Ok(())
}

#[tokio::test]
async fn simultaneous_minigame_retries_recover_a_stake_that_uses_the_balance() -> TestResult {
    let pool = connect().await?;
    let (email,cookie,uuid) = paid_player(&pool,100).await?;
    let outcome: Result<_,Box<dyn std::error::Error>> = async {
        let body=serde_json::json!({"uuid":uuid,"bet":100,"mines":8});
        // More simultaneous requests than the pool's five connections must
        // still progress: receipt checks cannot borrow another connection.
        let (a,b,c,d,e,f)=tokio::time::timeout(std::time::Duration::from_secs(10), async {
            tokio::join!(
                post_session(&pool,"/api/minigames/mines/start",&cookie,body.clone()),
                post_session(&pool,"/api/minigames/mines/start",&cookie,body.clone()),
                post_session(&pool,"/api/minigames/mines/start",&cookie,body.clone()),
                post_session(&pool,"/api/minigames/mines/start",&cookie,body.clone()),
                post_session(&pool,"/api/minigames/mines/start",&cookie,body.clone()),
                post_session(&pool,"/api/minigames/mines/start",&cookie,body.clone()))
        }).await?;
        let extra_statuses = [c?.status(),d?.status(),e?.status(),f?.status()];
        let a=a?; let b=b?;
        let statuses=(a.status(),b.status());
        let a=body_json(a).await?; let b=body_json(b).await?;
        Ok((statuses,extra_statuses,a,b,bank_coins_of(&pool,&email).await?))
    }.await;
    delete_player_stats(&pool,&uuid).await?;
    delete_user(&pool,&email).await?;
    let (statuses,extra_statuses,a,b,balance)=outcome?;
    assert!(extra_statuses.iter().all(|status| *status == StatusCode::OK));
    assert_eq!(statuses,(StatusCode::OK,StatusCode::OK));
    assert_eq!(a["round_id"],b["round_id"]);
    assert_eq!(a["payer_uuid"],uuid);
    assert_eq!(balance,0);
    Ok(())
}

#[tokio::test]
async fn an_abandoned_mines_round_forfeits_its_stake_once() -> TestResult {
    let pool = connect().await?;
    let (email, cookie, uuid) = paid_player(&pool, 1_000).await?;
    let started = post_session(
        &pool,
        "/api/minigames/mines/start",
        &cookie,
        serde_json::json!({ "uuid": uuid, "bet": 100, "mines": 8 })
    ).await?;
    let started = body_json(started).await?;
    let round_id = started["round_id"].as_str().unwrap_or_default().to_owned();
    // A tab that was really gone: past the abandonment deadline.
    sqlx::query(
        "UPDATE minigame_rounds SET created_at = now() - make_interval(secs => $2)
          WHERE id = $1::uuid"
    )
        .bind(&round_id)
        .bind((MINIGAME_ROUND_TTL_SECONDS + 60) as f64)
        .execute(&pool).await?;
    let state = get_with_cookie(&pool, "/api/minigames/state", Some(&cookie)).await?;
    let state = body_json(state).await?;
    let row = round_row(&pool, &round_id).await?;
    let after = bank_coins_of(&pool, &email).await?;
    let restarted = post_session(
        &pool,
        "/api/minigames/mines/start",
        &cookie,
        serde_json::json!({ "uuid": uuid, "bet": 100, "mines": 8 })
    ).await?;
    let restarted = body_json(restarted).await?;
    let after_restart = bank_coins_of(&pool, &email).await?;
    delete_player_stats(&pool, &uuid).await?;
    delete_user(&pool, &email).await?;

    assert_eq!(state["active"], serde_json::Value::Null, "the abandoned round is closed");
    assert_eq!(row.0, "settled");
    assert_eq!(row.3.as_deref(), Some("expired"));
    assert_eq!(row.2, 0, "an abandoned stake is not returned");
    assert_eq!(after, 900);
    assert_ne!(restarted["round_id"], serde_json::json!(round_id));
    assert_eq!(after_restart, 800);
    Ok(())
}

#[tokio::test]
async fn every_minigame_route_that_spends_or_owns_requires_a_session() -> TestResult {
    let pool = connect().await?;
    let uuid = test_uuid(&random_ip());
    let round_id = test_uuid(&random_ip());
    let state = get_with_cookie(&pool, "/api/minigames/state", None).await?.status();
    // The paytable is public: it says what is paid, not who holds what.
    let config = get_with_cookie(&pool, "/api/minigames/config", None).await?.status();
    let spin = post_json(
        &pool,
        "/api/minigames/chest/spin",
        serde_json::json!({ "uuid": uuid, "bet": 50, "client_id": test_uuid(&random_ip()) })
    ).await?;
    let start = post_json(
        &pool,
        "/api/minigames/mines/start",
        serde_json::json!({ "uuid": uuid, "bet": 50, "mines": 8 })
    ).await?;
    let reveal = post_json(
        &pool,
        "/api/minigames/mines/reveal",
        serde_json::json!({ "round_id": round_id, "cell": 0 })
    ).await?;
    let cashout = post_json(
        &pool,
        "/api/minigames/mines/cashout",
        serde_json::json!({ "round_id": round_id })
    ).await?;
    let unknown = get_with_cookie(&pool, "/api/minigames/nope", None).await?.status();
    assert_eq!(config, StatusCode::OK);
    assert_eq!(state, StatusCode::UNAUTHORIZED);
    assert_eq!(spin, StatusCode::UNAUTHORIZED);
    assert_eq!(start, StatusCode::UNAUTHORIZED);
    assert_eq!(reveal, StatusCode::UNAUTHORIZED);
    assert_eq!(cashout, StatusCode::UNAUTHORIZED);
    assert_eq!(unknown, StatusCode::NOT_FOUND);
    Ok(())
}

#[test]
fn minefall_physics_and_rtp_are_deterministic_and_balanced() {
    // 1. Determinism check
    let a = simulate_minefall_physics(MinefallPickaxe::Diamond, 0x1234_5678);
    let b = simulate_minefall_physics(MinefallPickaxe::Diamond, 0x1234_5678);
    assert_eq!(a.multiplier_x100, b.multiplier_x100);
    assert_eq!(a.final_pickaxe, b.final_pickaxe);
    assert_eq!(a.hits, b.hits);
    assert_eq!(a.max_depth, b.max_depth);

    // Cross-language parity check with frontend/src/lib/minefall.ts
    let v1 = simulate_minefall_physics(MinefallPickaxe::Wooden, 1);
    assert_eq!(v1.multiplier_x100, 249);
    assert_eq!(
        (v1.final_pickaxe, v1.max_depth, v1.hits, v1.tnt_blasts, v1.workbenches, v1.arrows),
        (MinefallPickaxe::Stone, 25, 198, 3, 1, 2)
    );
    let v2 = simulate_minefall_physics(MinefallPickaxe::Stone, 0xdeadbeef);
    assert_eq!(v2.multiplier_x100, 451);
    assert_eq!(
        (v2.final_pickaxe, v2.max_depth, v2.hits, v2.tnt_blasts, v2.workbenches, v2.arrows),
        (MinefallPickaxe::Iron, 47, 341, 1, 1, 2)
    );
    let v3 = simulate_minefall_physics(MinefallPickaxe::Iron, 2654435761);
    assert_eq!(v3.multiplier_x100, 142);
    assert_eq!(
        (v3.final_pickaxe, v3.max_depth, v3.hits, v3.tnt_blasts, v3.workbenches, v3.arrows),
        (MinefallPickaxe::Iron, 29, 200, 2, 0, 3)
    );
    let v4 = simulate_minefall_physics(MinefallPickaxe::Diamond, 987654321);
    assert_eq!(v4.multiplier_x100, 299);
    assert_eq!(
        (v4.final_pickaxe, v4.max_depth, v4.hits, v4.tnt_blasts, v4.workbenches, v4.arrows),
        (MinefallPickaxe::Diamond, 56, 400, 0, 0, 4)
    );

    // 2. The guarantee always lands a pickaxe; an ordinary spin can miss.
    assert!(roll_minefall_reel(true, |_| Ok(999)).unwrap().is_some());
    assert!(roll_minefall_reel(false, |_| Ok(999)).unwrap().is_none());

    // 3. Average return of every bonus buy, and of the reel including pity.
    let averages: Vec<f64> = [
        MinefallPickaxe::Wooden,
        MinefallPickaxe::Stone,
        MinefallPickaxe::Iron,
        MinefallPickaxe::Diamond,
    ]
    .map(|pick| {
        std::thread::spawn(move || {
            let samples = 3000u32;
            let total: i64 = (1..=samples)
                .map(|i| simulate_minefall_physics(pick, i.wrapping_mul(2654435761)).multiplier_x100)
                .sum();
            let average = total as f64 / f64::from(samples);
            let rtp = average / pick.buy_mult_x100() as f64;
            assert!((0.90..=0.99).contains(&rtp), "bonus buy {pick:?} returns {rtp:.4}");
            average
        })
    })
    .into_iter()
    .map(|handle| handle.join().unwrap())
    .collect();

    let mut rng = 0xCAFE_BABEu32;
    let mut streak = 0i32;
    let mut total = 0f64;
    let spins = 200_000u32;
    for _ in 0..spins {
        let rolled = roll_minefall_reel(streak >= MINEFALL_PITY_LIMIT, |bound| {
            Ok(u64::from(minefall_rng_below(&mut rng, bound as u32)))
        })
        .unwrap();
        match rolled {
            Some(pick) => {
                streak = 0;
                total += averages[pick as usize];
            }
            None => streak = (streak + 1).min(MINEFALL_PITY_LIMIT),
        }
    }
    let spin_rtp = total / (f64::from(spins) * 100.0);
    assert!((0.90..=0.99).contains(&spin_rtp), "the reel returns {spin_rtp:.4}");
}

#[test]
fn minefall_policy_and_pool_never_push_the_return_past_the_house_margin() {
    assert_eq!(minefall_payout_scale_bps(0, 10_000), 10_000);
    // A more generous level pays more, a fuller pool pays more.
    assert!(minefall_payout_scale_bps(1, 10_000) > minefall_payout_scale_bps(0, 10_000));
    assert!(minefall_payout_scale_bps(-1, 10_000) < minefall_payout_scale_bps(0, 10_000));
    for level in -3..=3 {
        for balance in [0, CASINO_POOL_LOW, CASINO_POOL_SEED, CASINO_POOL_HIGH, CASINO_POOL_HIGH * 10] {
            let scale = minefall_payout_scale_bps(level, casino_pool_rtp_scale_bps(balance));
            let rtp = MINEFALL_BASE_RTP_X10000 * scale / 10_000;
            assert!((7_000..=MINEFALL_MAX_RTP_X10000).contains(&rtp), "level {level}, pool {balance}: {rtp}");
        }
    }
}

#[tokio::test]
async fn minefall_guarantee_only_covers_the_stakes_that_built_it() -> TestResult {
    let pool = connect().await?;
    let (email, _cookie, uuid) = paid_player(&pool, 1_000).await?;
    let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email=$1")
        .bind(&email).fetch_one(&pool).await?;
    let empty = minefall_pity_max_bet(&pool, user_id, 0).await;
    // Oldest first: one cheap spin before the streak, then stakes of 200 and more.
    for (age, bet) in [(9, 10), (7, 500), (6, 200), (5, 900), (4, 200), (3, 300), (2, 250), (1, 400)] {
        sqlx::query("INSERT INTO minigame_rounds(id,client_id,user_id,uuid,game,bet,status,payout,outcome,state,created_at,settled_at)
             VALUES($1::uuid,$2::uuid,$3,$4,'minefall',$5,'settled',0,'lost','{\"mode\":\"spin\"}'::jsonb,now()-make_interval(mins=>$6),now())")
            .bind(new_round_id().unwrap()).bind(new_round_id().unwrap()).bind(user_id).bind(&uuid)
            .bind(i64::from(bet)).bind(age).execute(&pool).await?;
    }
    // A bonus buy neither builds nor weakens the streak.
    sqlx::query("INSERT INTO minigame_rounds(id,client_id,user_id,uuid,game,bet,status,payout,outcome,state,settled_at)
         VALUES($1::uuid,$2::uuid,$3,$4,'minefall',18,'settled',0,'lost','{\"mode\":\"bonus_buy\"}'::jsonb,now())")
        .bind(new_round_id().unwrap()).bind(new_round_id().unwrap()).bind(user_id).bind(&uuid).execute(&pool).await?;
    let covered = minefall_pity_max_bet(&pool, user_id, MINEFALL_PITY_LIMIT).await;
    delete_player_stats(&pool, &uuid).await?;
    delete_user(&pool, &email).await?;
    assert_eq!(empty, Ok(0));
    assert_eq!(covered, Ok(200));
    Ok(())
}

#[tokio::test]
async fn minefall_play_requires_linked_player_valid_pickaxe_and_is_idempotent() -> TestResult {
    let pool = connect().await?;
    let (email, cookie, uuid) = paid_player(&pool, 20_000).await?;
    let broke_uuid = test_uuid(&random_ip());

    let client_id = test_uuid(&random_ip());
    let bad_mode = post_session(
        &pool,
        "/api/minigames/minefall/play",
        &cookie,
        serde_json::json!({ "uuid": uuid, "bet": 50, "mode": "invalid", "client_id": client_id }),
    ).await?;
    assert_eq!(bad_mode.status(), StatusCode::BAD_REQUEST);

    let bad_bonus = post_session(
        &pool,
        "/api/minigames/minefall/play",
        &cookie,
        serde_json::json!({ "uuid": uuid, "bet": 50, "mode": "bonus_buy", "bonus_pickaxe": "rubber", "client_id": client_id }),
    ).await?;
    assert_eq!(bad_bonus.status(), StatusCode::BAD_REQUEST);

    let broke = post_session(
        &pool,
        "/api/minigames/minefall/play",
        &cookie,
        serde_json::json!({ "uuid": broke_uuid, "bet": 50, "mode": "spin", "client_id": client_id }),
    ).await?;
    assert_eq!(broke.status(), StatusCode::NOT_FOUND);

    let before_bal = bank_coins_of(&pool, &email).await?;
    let buy_resp = post_session(
        &pool,
        "/api/minigames/minefall/play",
        &cookie,
        serde_json::json!({ "uuid": uuid, "bet": 100, "mode": "bonus_buy", "bonus_pickaxe": "iron", "client_id": client_id }),
    ).await?;
    assert_eq!(buy_resp.status(), StatusCode::OK);
    let play = body_json(buy_resp).await?;
    assert_eq!(play["mode"], "bonus_buy");
    assert_eq!(play["reel_outcome"], "iron");
    assert_eq!(play["base_bet"], 100);
    let expected_cost = MinefallPickaxe::Iron.buy_mult_x100();
    assert_eq!(play["bet"], expected_cost);
    let payout = play["payout"].as_i64().unwrap_or(0);
    let after_bal = bank_coins_of(&pool, &email).await?;
    assert_eq!(after_bal, before_bal - expected_cost + payout);

    let retry_resp = post_session(
        &pool,
        "/api/minigames/minefall/play",
        &cookie,
        serde_json::json!({ "uuid": uuid, "bet": 100, "mode": "bonus_buy", "bonus_pickaxe": "iron", "client_id": client_id }),
    ).await?;
    assert_eq!(retry_resp.status(), StatusCode::OK);
    let retry = body_json(retry_resp).await?;
    assert_eq!(retry["round_id"], play["round_id"]);
    assert_eq!(retry["payout"], play["payout"]);
    assert_eq!(bank_coins_of(&pool, &email).await?, after_bal);

    delete_player_stats(&pool, &uuid).await?;
    delete_user(&pool, &email).await?;
    Ok(())
}

#[tokio::test]
async fn the_minigame_tables_keep_a_house_margin_at_the_best_cash_out() -> TestResult {
    // The chest: a pair must be a real win, a triple must beat its own pair, and
    // the whole table must return less than it takes.
    let weight_sum: u64 = CHEST_SYMBOLS.iter().map(|symbol| symbol.triple_weight).sum();
    assert_eq!(weight_sum, 100, "the three-of-a-kind weights are a distribution");
    for symbol in CHEST_SYMBOLS.iter() {
        assert!(
            symbol.triple_x100 > symbol.pair_x100,
            "{} must pay more for three than for two",
            symbol.id
        );
        assert!(symbol.pair_x100 > 0, "{} must pay something for a pair", symbol.id);
    }
    assert!(
        CHEST_TRIPLE_ROLLS + CHEST_PAIR_ROLLS + CHEST_SINGLE_DIAMOND_ROLLS < CHEST_ROLLS,
        "a spin must be able to pay nothing"
    );
    let chest = chest_rtp_x10000();
    assert!(
        (9_000..=9_500).contains(&chest),
        "the chest returns {chest}/10000, which is not a house margin"
    );

    // Minesweeper: cashing out at the minimum must be the best a player can do,
    // or a deeper round would be a defined way to beat the house.
    for preset in MINES_PRESETS.iter() {
        let safe = mines_safe_cells(preset.mines);
        let (iron, gold, diamond) = mines_ores(preset.mines);
        assert_eq!(iron + gold + diamond, safe, "the field is fully accounted for");
        assert_eq!(diamond, 1, "exactly one diamond");
        assert!(gold >= 2, "at least two gold");
        assert!(preset.boost_diamond > preset.boost_gold);
        assert!(preset.boost_gold > preset.boost_iron);
        let first = mines_cashout_return_x10000(preset, MINES_MIN_SAFE as usize);
        let best = (MINES_MIN_SAFE as usize..=safe)
            .map(|k| mines_cashout_return_x10000(preset, k))
            .max()
            .unwrap_or_default();
        assert_eq!(
            first,
            mines_rtp_x10000(preset) as i128,
            "the reported return is the earliest cash-out"
        );
        assert_eq!(best, first, "{} TNT pays best at the earliest cash-out", preset.mines);
        assert!(
            (9_000..=9_500).contains(&first),
            "{} TNT returns {first}/10000, which is not a house margin",
            preset.mines
        );
    }
    Ok(())
}

#[tokio::test]
async fn admin_inventory_inspect_reads_inventory_and_ender_chest_read_only() -> TestResult {
    let pool = connect().await?;
    let token = test_service_token();
    let random = random_id();
    let email_user = format!("inv_user_{random}@example.com").to_lowercase();
    let login_user = format!("invuser_{random}").to_lowercase();
    let email_admin = format!("inv_admin_{random}@example.com").to_lowercase();
    let login_admin = format!("invadmin_{random}").to_lowercase();
    let target_uuid = test_uuid(&random_ip());
    let target_name = format!("Insp_{}", &random[..8]);
    let icon_key = format!("minecraft:test_gem_{}", random.to_lowercase());

    register_request(&pool, "User", &login_user, &email_user, "password12345").await?;
    register_request(&pool, "Admin", &login_admin, &email_admin, "password12345").await?;
    sqlx::query("UPDATE users SET is_admin = true WHERE email = $1")
        .bind(&email_admin).execute(&pool).await?;

    let cookie_user = login_cookie(&pool, &email_user, "password12345").await?;
    let cookie_admin = login_cookie(&pool, &email_admin, "password12345").await?;

    // Unauthenticated and non-admin callers are rejected
    assert_eq!(send(&pool, "GET", "/api/admin/inventories", None, None).await?.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(send(&pool, "GET", "/api/admin/inventories", Some(&cookie_user), None).await?.status(), StatusCode::FORBIDDEN);
    assert_eq!(send(&pool, "GET", &format!("/api/admin/players/{target_uuid}/inventory"), Some(&cookie_user), None).await?.status(), StatusCode::FORBIDDEN);

    // Upload icon + malformed 26-slot ender_chest rejected with 400
    let icon_resp = post_internal(&pool, "/internal/items/icons", Some(&token), serde_json::json!({
        "items": [{ "key": icon_key, "icon": INVENTORY_ICON_PNG }]
    }), &random_ip()).await?;
    assert_eq!(icon_resp.status(), StatusCode::OK);

    let mut slots_41 = vec![serde_json::Value::Null; INVENTORY_SLOT_COUNT];
    slots_41[0] = serde_json::json!({ "key": "minecraft:stone", "amount": 16 });
    let bad_ec = vec![serde_json::Value::Null; 26];
    let bad_resp = post_internal(&pool, "/internal/inventory/report", Some(&token), serde_json::json!({
        "uuid": target_uuid, "username": target_name, "slots": slots_41, "ender_chest": bad_ec
    }), &random_ip()).await?;
    assert_eq!(bad_resp.status(), StatusCode::BAD_REQUEST);

    // Valid 41 + 27 report succeeds
    let mut ec_27 = vec![serde_json::Value::Null; ENDER_CHEST_SLOT_COUNT];
    ec_27[4] = serde_json::json!({ "key": icon_key, "amount": 3, "display_name": "Admin Gem" });
    let ok_resp = post_internal(&pool, "/internal/inventory/report", Some(&token), serde_json::json!({
        "uuid": target_uuid, "username": target_name, "slots": slots_41, "ender_chest": ec_27
    }), &random_ip()).await?;
    assert_eq!(ok_resp.status(), StatusCode::OK);

    // Re-reporting without ender_chest preserves stored ender_chest
    let ok_legacy = post_internal(&pool, "/internal/inventory/report", Some(&token), serde_json::json!({
        "uuid": target_uuid, "username": target_name, "slots": slots_41
    }), &random_ip()).await?;
    assert_eq!(ok_legacy.status(), StatusCode::OK);

    // Search list finds the player
    let list_res = send(&pool, "GET", &format!("/api/admin/inventories?q={target_name}"), Some(&cookie_admin), None).await?;
    assert_eq!(list_res.status(), StatusCode::OK);
    let list_json = body_json(list_res).await?;
    let found = list_json.as_array().unwrap().iter().find(|row| row["uuid"] == target_uuid).expect("listed player");
    assert_eq!(found["has_inventory"], true);
    assert_eq!(found["has_ender_chest"], true);

    // Inspect by UUID and by username (case-insensitive) both return 41 slots + 27 ender_chest slots with icons
    let by_uuid = send(&pool, "GET", &format!("/api/admin/players/{target_uuid}/inventory"), Some(&cookie_admin), None).await?;
    assert_eq!(by_uuid.status(), StatusCode::OK);
    let uuid_json = body_json(by_uuid).await?;
    assert_eq!(uuid_json["slots"].as_array().unwrap().len(), 41);
    assert_eq!(uuid_json["slots"][0]["key"], "minecraft:stone");
    assert_eq!(uuid_json["ender_chest"].as_array().unwrap().len(), 27);
    assert_eq!(uuid_json["ender_chest"][4]["key"], icon_key);
    assert_eq!(uuid_json["ender_chest"][4]["icon"], format!("data:image/png;base64,{INVENTORY_ICON_PNG}"));

    let by_name = send(&pool, "GET", &format!("/api/admin/players/{}/inventory", target_name.to_lowercase()), Some(&cookie_admin), None).await?;
    assert_eq!(by_name.status(), StatusCode::OK);
    let name_json = body_json(by_name).await?;
    assert_eq!(name_json["uuid"], target_uuid);

    // Cleanup before final assertions
    sqlx::query("DELETE FROM player_inventory WHERE uuid = $1").bind(&target_uuid).execute(&pool).await?;
    sqlx::query("DELETE FROM item_icons WHERE key = $1").bind(&icon_key).execute(&pool).await?;
    delete_user(&pool, &email_user).await?;
    delete_user(&pool, &email_admin).await?;
    Ok(())
}
