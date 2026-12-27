use super::*;

#[tokio::test]
async fn marketplace_sorts_and_filters_every_page() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let seller = test_uuid(&email);
    let tag = new_round_id().map_err(|_| "randomness unavailable")?;
    let outcome: TestResult = async {
        // Old, so they stay off the first page that tests running beside this one read.
        // 60 swords, two pages. Every third is sold only as a lot, partly sold already:
        // 7 coins for 3 items, 2 left, is 5 coins (rounded up).
        for n in 0..60i64 {
            let lot = n % 3 == 0;
            sqlx::query("INSERT INTO market_listings(id,user_id,uuid,username,item,quantity,remaining,unit_price,lot_price,status,created_at) SELECT $1,id,$2,$3,$4,3,2,$5,$6,'active',now()-interval '1 year' FROM users WHERE email=$7")
                .bind(new_session_token().map_err(|_| "randomness unavailable")?).bind(&seller).bind(&tag)
                .bind(serde_json::json!({"key":"minecraft:iron_sword","display_name":null}))
                .bind((!lot).then_some(1 + (n * 37) % 20)).bind(lot.then_some(7i64)).bind(&email).execute(&pool).await?;
        }
        for (key, name) in [("minecraft:raw_copper", Some("§6[Tier 1 Fuel: Ember Shard]")), ("minecraft:lodestone", None),
            ("minecraft:tnt", Some("Рейдовый динамит")), ("minecraft:netherite_chestplate", None), ("minecraft:diamond", None),
            ("minecraft:deepslate_iron_ore", None), ("minecraft:golden_apple", None)] {
            sqlx::query("INSERT INTO market_listings(id,user_id,uuid,username,item,quantity,remaining,unit_price,status,created_at) SELECT $1,id,$2,$3,$4,1,1,500,'active',now()-interval '1 year' FROM users WHERE email=$5")
                .bind(new_session_token().map_err(|_| "randomness unavailable")?).bind(&seller).bind(&tag)
                .bind(serde_json::json!({"key":key,"display_name":name})).bind(&email).execute(&pool).await?;
        }
        let page = |query: String| {
            let (pool, cookie, tag) = (pool.clone(), cookie.clone(), tag.clone());
            async move { send(&pool, "GET", &format!("/api/marketplace?q={tag}{query}"), Some(&cookie), None).await }
        };
        for (category, expected) in [("all", 50), ("tools", 50), ("fuel", 3), ("armor", 1), ("blocks", 2), ("other", 1)] {
            let found = body_json(page(format!("&category={category}")).await?).await?;
            assert_eq!(found["listings"].as_array().map(Vec::len), Some(expected), "{category}");
        }
        for sort in ["price_asc", "price_desc", "newest"] {
            let (mut ids, mut prices, mut cursor) = (std::collections::HashSet::new(), Vec::new(), String::new());
            loop {
                let found = body_json(page(format!("&category=tools&sort={sort}{cursor}")).await?).await?;
                for listing in found["listings"].as_array().ok_or("listings missing")? {
                    assert!(ids.insert(listing["id"].as_str().ok_or("id missing")?.to_owned()), "a listing repeated in {sort}");
                    prices.push(listing["unit_price"].as_i64().or(listing["lot_price"].as_i64()).ok_or("price missing")?);
                }
                match found["next_cursor"].as_str() {
                    Some(next) => cursor = format!("&cursor={next}"),
                    None => break,
                }
            }
            assert_eq!(ids.len(), 60, "{sort} must reach every listing once");
            assert!(prices.contains(&5));
            match sort {
                "price_asc" => assert!(prices.is_sorted(), "{prices:?}"),
                "price_desc" => assert!(prices.iter().rev().is_sorted(), "{prices:?}"),
                _ => {}
            }
        }
        for bad in ["&sort=price", "&category=x", "&sort=price_asc&cursor=abc", "&sort=price_asc&cursor=x:abc"] {
            assert_eq!(page(bad.into()).await?.status(), StatusCode::BAD_REQUEST, "{bad}");
        }
        Ok(())
    }.await;
    clear_market(&pool, &[seller]).await?;
    delete_user(&pool, &email).await?;
    outcome
}

#[tokio::test]
async fn marketplace_rotates_blocked_players_without_skipping_their_fifo() -> TestResult {
    let pool=connect().await?;
    let (email,_cookie)=fresh_user(&pool).await?;
    let seller=test_uuid(&email);
    let listing=new_session_token().map_err(|_| "randomness unavailable")?;
    let outcome: Result<_,Box<dyn std::error::Error>>=async {
        sqlx::query("INSERT INTO market_listings(id,user_id,uuid,username,item,quantity,remaining,unit_price,status) SELECT $1,id,$2,'QueueTest','{}',1,1,1,'closed' FROM users WHERE email=$3")
            .bind(&listing).bind(&seller).bind(&email).execute(&pool).await?;
        let mut heads=Vec::new();
        for _ in 0..26 {
            let id=new_session_token().map_err(|_| "randomness unavailable")?;
            let uuid=new_round_id().map_err(|_| "randomness unavailable")?;
            sqlx::query("INSERT INTO market_tasks(id,listing_id,uuid,username,kind,quantity,item_bytes) VALUES($1,$2,$3,'QueueTest','deliver',1,'test')")
                .bind(&id).bind(&listing).bind(uuid).execute(&pool).await?;
            heads.push(id);
        }
        // A second task for the first player must remain ineligible.
        let second=new_session_token().map_err(|_| "randomness unavailable")?;
        sqlx::query("INSERT INTO market_tasks(id,listing_id,uuid,username,kind,quantity,item_bytes) SELECT $1,listing_id,uuid,username,kind,quantity,item_bytes FROM market_tasks WHERE id=$2")
            .bind(&second).bind(&heads[0]).execute(&pool).await?;
        let mut seen=std::collections::HashSet::new();
        for _ in 0..8 {
            let answer=body_json(post_internal(&pool,"/internal/marketplace/sync",Some(&test_service_token()),serde_json::json!({}),&random_ip()).await?).await?;
            for task in answer.as_array().ok_or("tasks missing")? {
                seen.insert(task["id"].as_str().ok_or("id missing")?.to_owned());
            }
        }
        Ok((heads,second,seen))
    }.await;
    clear_market(&pool,&[seller]).await?;
    delete_user(&pool,&email).await?;
    let (heads,second,seen)=outcome?;
    assert!(heads.iter().all(|id|seen.contains(id)),"a blocked first batch must not starve the 26th player");
    assert!(!seen.contains(&second),"rotation must preserve each player's FIFO");
    Ok(())
}

#[tokio::test]
async fn marketplace_escrow_requires_ownership_and_server_acknowledgement() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let (other_email, other_cookie) = fresh_user(&pool).await?;
    let uuid = test_uuid(&random_ip());
    let outcome=async {
        claim(&pool,&start_code(&pool,&cookie).await?,&uuid,"MarketTest").await?;
        let snapshot=seed_market_inventory(&pool,&uuid).await?;
        let path=format!("/api/players/{uuid}/inventory/marketplace");
        market_eq!(market_request(&pool,&path,None,market_input(1),true).await?,StatusCode::UNAUTHORIZED);
        market_eq!(market_request(&pool,&path,Some(&other_cookie),market_input(1),true).await?,StatusCode::NOT_FOUND);
        market_eq!(market_request(&pool,&path,Some(&cookie),market_input(1),false).await?,StatusCode::BAD_REQUEST);
        for patch in [serde_json::json!({"quantity":0}),serde_json::json!({"unit_price":-1}),serde_json::json!({"unit_price":null,"lot_price":null}),serde_json::json!({"slot":41})] {
            let mut input=market_input(1); for (k,v) in patch.as_object().unwrap() { input[k]=v.clone(); }
            market_eq!(market_request(&pool,&path,Some(&cookie),input,true).await?,StatusCode::BAD_REQUEST);
        }
        market_eq!(market_request(&pool,&path,Some(&cookie),market_input(230),true).await?,StatusCode::CONFLICT);
        let (one,two)=tokio::join!(market_request(&pool,&path,Some(&cookie),market_input(1),true),market_request(&pool,&path,Some(&cookie),market_input(1),true));
        market_check!(matches!((one?,two?),(StatusCode::ACCEPTED,StatusCode::CONFLICT)|(StatusCode::CONFLICT,StatusCode::ACCEPTED)));
        let found=body_json(get_with_cookie(&pool,"/api/marketplace",Some(&other_cookie)).await?).await?;
        market_check!(!found["listings"].as_array().unwrap().iter().any(|l| l["seller"]=="MarketTest" && l["status"]=="pending"));
        let before=body_json(get_inventory(&pool,Some(&cookie),&uuid).await?.1).await?;
        market_eq!(before["marketplace"]["status"],"pending");
        market_eq!(before["slots"][0]["amount"],snapshot["slots"][0]["amount"]);
        let no_token=post_internal(&pool,"/internal/marketplace/sync",None,serde_json::json!({}),&random_ip()).await?.status();
        market_eq!(no_token,StatusCode::UNAUTHORIZED);
        let stale=post_internal(&pool,"/internal/marketplace/report",Some(&test_service_token()),serde_json::json!({"uuid":uuid,"id":"b".repeat(64),"status":"done","item_bytes":"YQ==","slots":snapshot["slots"]}),&random_ip()).await?.status();
        market_eq!(stale,StatusCode::NOT_FOUND);
        market_eq!(market_ack(&pool,&uuid,"conflict",snapshot["slots"].clone()).await?,StatusCode::OK);
        let status: String=sqlx::query_scalar("SELECT status FROM market_listings WHERE uuid=$1").bind(&uuid).fetch_one(&pool).await?;
        market_eq!(status,"conflict");
        market_eq!(market_request(&pool,&path,Some(&cookie),market_input(1),true).await?,StatusCode::ACCEPTED);
        market_eq!(market_ack(&pool,&uuid,"done",snapshot["slots"].clone()).await?,StatusCode::OK);
        let listing=body_json(get_with_cookie(&pool,"/api/marketplace",Some(&other_cookie)).await?).await?;
        let own=body_json(get_with_cookie(&pool,"/api/marketplace?mine=true",Some(&cookie)).await?).await?;
        let id: String=sqlx::query_scalar("SELECT id FROM market_listings WHERE uuid=$1 AND status='active'").bind(&uuid).fetch_one(&pool).await?;
        let visible=listing["listings"].as_array().unwrap().iter().find(|v| v["id"]==id).unwrap();
        market_eq!(visible["mine"],false); market_check!(visible.get("item_bytes").is_none()); market_check!(visible.get("uuid").is_none());
        market_check!(own["listings"].as_array().unwrap().iter().any(|v| v["id"]==id && v["mine"]==true));
        market_eq!(send(&pool,"DELETE",&format!("/api/link/{uuid}"),Some(&cookie),None).await?.status(),StatusCode::CONFLICT);
        Ok::<_,Box<dyn std::error::Error>>(())
    }.await;
    clear_market(&pool, std::slice::from_ref(&uuid)).await?;
    delete_user(&pool, &email).await?;
    delete_user(&pool, &other_email).await?;
    delete_player_inventory(&pool, &uuid).await?;
    outcome
}

#[tokio::test]
async fn marketplace_purchases_are_atomic_quoted_and_idempotent_with_returns() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let (buyer_email, buyer_cookie) = fresh_user(&pool).await?;
    let seller = test_uuid(&random_ip());
    let buyer = test_uuid(&random_ip());
    let outcome=async {
        claim(&pool,&start_code(&pool,&cookie).await?,&seller,"SellerTest").await?;
        claim(&pool,&start_code(&pool,&buyer_cookie).await?,&buyer,"BuyerTest").await?;
        let mut snapshot=seed_market_inventory(&pool,&seller).await?;
        snapshot["slots"][0]["amount"]=serde_json::json!(12);
        post_inventory(&pool,Some(&test_service_token()),snapshot.clone()).await?;
        market_eq!(market_request(&pool,&format!("/api/players/{seller}/inventory/marketplace"),Some(&cookie),market_input(12),true).await?,StatusCode::ACCEPTED);
        market_eq!(market_ack(&pool,&seller,"done",snapshot["slots"].clone()).await?,StatusCode::OK);
        let id: String=sqlx::query_scalar("SELECT id FROM market_listings WHERE uuid=$1").bind(&seller).fetch_one(&pool).await?;
        let path=format!("/api/marketplace/{id}/buy");
        let own_buy=serde_json::json!({"request_id":test_uuid(&random_ip()),"buyer_uuid":seller,"quantity":1,"pricing":"unit","expected_total":10,"expected_remaining":12});
        market_eq!(market_request(&pool,&path,Some(&cookie),own_buy.clone(),true).await?,StatusCode::CONFLICT);
        market_eq!(market_request(&pool,&path,Some(&buyer_cookie),own_buy,true).await?,StatusCode::NOT_FOUND);
        let mut buy=serde_json::json!({"request_id":test_uuid(&random_ip()),"buyer_uuid":buyer,"quantity":2,"pricing":"unit","expected_total":20,"expected_remaining":12});
        market_eq!(market_request(&pool,&path,Some(&buyer_cookie),buy.clone(),true).await?,StatusCode::UNPROCESSABLE_ENTITY);
        sqlx::query("INSERT INTO player_stats(uuid,username,coins) VALUES($1,'BuyerTest',100)").bind(&buyer).execute(&pool).await?;
        buy["expected_total"]=serde_json::json!(19);
        market_eq!(market_request(&pool,&path,Some(&buyer_cookie),buy.clone(),true).await?,StatusCode::CONFLICT);
        buy["expected_total"]=serde_json::json!(20);
        let (one,two)=tokio::join!(market_request(&pool,&path,Some(&buyer_cookie),buy.clone(),true),market_request(&pool,&path,Some(&buyer_cookie),buy.clone(),true));
        market_eq!(one?,StatusCode::ACCEPTED); market_eq!(two?,StatusCode::ACCEPTED);
        let balance: i64=sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid=$1").bind(&buyer).fetch_one(&pool).await?;
        market_eq!(balance,80);
        let balance: i64=sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid=$1").bind(&seller).fetch_one(&pool).await?;
        market_eq!(balance,19);
        let quantity: i64=sqlx::query_scalar("SELECT sum(quantity)::bigint FROM market_tasks WHERE uuid=$1 AND kind='deliver'").bind(&buyer).fetch_one(&pool).await?;
        market_eq!(quantity,2);
        buy["quantity"]=serde_json::json!(3);
        market_eq!(market_request(&pool,&path,Some(&buyer_cookie),buy.clone(),true).await?,StatusCode::CONFLICT);
        let view=body_json(get_with_cookie(&pool,"/api/marketplace",Some(&buyer_cookie)).await?).await?;
        let listing=view["listings"].as_array().unwrap().iter().find(|v| v["id"]==id).unwrap();
        market_eq!(listing["remaining"],10); market_eq!(listing["lot_price"],13); // ceil(15 * 10 / 12)
        market_eq!(market_request(&pool,&format!("/api/marketplace/{id}/cancel"),Some(&buyer_cookie),serde_json::json!({}),true).await?,StatusCode::NOT_FOUND);
        market_eq!(market_request(&pool,&format!("/api/marketplace/{id}/cancel"),Some(&cookie),serde_json::json!({}),true).await?,StatusCode::ACCEPTED);
        let returned: i32=sqlx::query_scalar("SELECT quantity FROM market_tasks WHERE uuid=$1 AND kind='deliver'").bind(&seller).fetch_one(&pool).await?;
        market_eq!(returned,10);
        market_eq!(send(&pool,"DELETE",&format!("/api/link/{seller}"),Some(&cookie),None).await?.status(),StatusCode::CONFLICT);
        market_eq!(market_ack(&pool,&seller,"done",snapshot["slots"].clone()).await?,StatusCode::OK);
        market_eq!(market_ack(&pool,&buyer,"done",snapshot["slots"].clone()).await?,StatusCode::OK);
        market_eq!(send(&pool,"DELETE",&format!("/api/link/{seller}"),Some(&cookie),None).await?.status(),StatusCode::NO_CONTENT);
        Ok::<_,Box<dyn std::error::Error>>(())
    }.await;
    clear_market(&pool, &[seller.clone(), buyer.clone()]).await?;
    delete_user(&pool, &email).await?;
    delete_user(&pool, &buyer_email).await?;
    delete_player_inventory(&pool, &seller).await?;
    delete_player_inventory(&pool, &buyer).await?;
    outcome
}

#[tokio::test]
async fn marketplace_caps_pending_deliveries_at_five() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let (buyer_email, buyer_cookie) = fresh_user(&pool).await?;
    let seller = test_uuid(&random_ip());
    let buyer = test_uuid(&random_ip());
    let outcome = async {
        claim(&pool, &start_code(&pool, &cookie).await?, &seller, "SellerQueue").await?;
        claim(&pool, &start_code(&pool, &buyer_cookie).await?, &buyer, "BuyerQueue").await?;
        let mut snapshot = seed_market_inventory(&pool, &seller).await?;
        snapshot["slots"][0]["amount"] = serde_json::json!(20);
        post_inventory(&pool, Some(&test_service_token()), snapshot.clone()).await?;
        market_eq!(
            market_request(
                &pool,
                &format!("/api/players/{seller}/inventory/marketplace"),
                Some(&cookie),
                market_input(20),
                true
            ).await?,
            StatusCode::ACCEPTED
        );
        market_eq!(market_ack(&pool, &seller, "done", snapshot["slots"].clone()).await?, StatusCode::OK);
        let id: String = sqlx::query_scalar("SELECT id FROM market_listings WHERE uuid=$1")
            .bind(&seller)
            .fetch_one(&pool)
            .await?;
        sqlx::query("INSERT INTO player_stats(uuid,username,coins) VALUES($1,'BuyerQueue',1000)")
            .bind(&buyer)
            .execute(&pool)
            .await?;
        let path = format!("/api/marketplace/{id}/buy");
        let mut order_ids = Vec::new();
        for i in 0..5 {
            let req_id = test_uuid(&random_ip());
            order_ids.push(req_id.clone());
            let remaining = 20 - i;
            let buy = serde_json::json!({
                "request_id": req_id,
                "buyer_uuid": buyer,
                "quantity": 1,
                "pricing": "unit",
                "expected_total": 10,
                "expected_remaining": remaining
            });
            market_eq!(
                market_request(&pool, &path, Some(&buyer_cookie), buy, true).await?,
                StatusCode::ACCEPTED
            );
        }
        // 6th purchase must be rejected with 429
        let req_sixth = test_uuid(&random_ip());
        let sixth_buy = serde_json::json!({
            "request_id": req_sixth,
            "buyer_uuid": buyer,
            "quantity": 1,
            "pricing": "unit",
            "expected_total": 10,
            "expected_remaining": 15
        });
        market_eq!(
            market_request(&pool, &path, Some(&buyer_cookie), sixth_buy, true).await?,
            StatusCode::TOO_MANY_REQUESTS
        );
        // Idempotent retry of one of the 5 accepted orders still returns ACCEPTED
        let retry = serde_json::json!({
            "request_id": order_ids[0],
            "buyer_uuid": buyer,
            "quantity": 1,
            "pricing": "unit",
            "expected_total": 10,
            "expected_remaining": 20
        });
        market_eq!(
            market_request(&pool, &path, Some(&buyer_cookie), retry, true).await?,
            StatusCode::ACCEPTED
        );
        // Completing one delivery drops the count below 5, allowing a new purchase
        market_eq!(market_ack(&pool, &buyer, "done", snapshot["slots"].clone()).await?, StatusCode::OK);
        let req_seventh = test_uuid(&random_ip());
        let seventh_buy = serde_json::json!({
            "request_id": req_seventh,
            "buyer_uuid": buyer,
            "quantity": 1,
            "pricing": "unit",
            "expected_total": 10,
            "expected_remaining": 15
        });
        market_eq!(
            market_request(&pool, &path, Some(&buyer_cookie), seventh_buy, true).await?,
            StatusCode::ACCEPTED
        );
        Ok::<_, Box<dyn std::error::Error>>(())
    }.await;
    clear_market(&pool, &[seller.clone(), buyer.clone()]).await?;
    delete_user(&pool, &email).await?;
    delete_user(&pool, &buyer_email).await?;
    delete_player_inventory(&pool, &seller).await?;
    delete_player_inventory(&pool, &buyer).await?;
    outcome
}

#[tokio::test]
async fn marketplace_last_lot_has_one_winner_and_no_partial_charges() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let (buyer_email, buyer_cookie) = fresh_user(&pool).await?;
    let seller = test_uuid(&random_ip());
    let buyer = test_uuid(&random_ip());
    let outcome=async {
        claim(&pool,&start_code(&pool,&cookie).await?,&seller,"SellerTest").await?;
        claim(&pool,&start_code(&pool,&buyer_cookie).await?,&buyer,"BuyerTest").await?;
        let snapshot=seed_market_inventory(&pool,&seller).await?;
        market_request(&pool,&format!("/api/players/{seller}/inventory/marketplace"),Some(&cookie),market_input(1),true).await?;
        market_ack(&pool,&seller,"done",snapshot["slots"].clone()).await?;
        sqlx::query("INSERT INTO player_stats(uuid,username,coins) VALUES($1,'BuyerTest',100)").bind(&buyer).execute(&pool).await?;
        let id: String=sqlx::query_scalar("SELECT id FROM market_listings WHERE uuid=$1").bind(&seller).fetch_one(&pool).await?;
        let path=format!("/api/marketplace/{id}/buy");
        let buy=serde_json::json!({"request_id":test_uuid(&random_ip()),"buyer_uuid":buyer,"quantity":1,"pricing":"lot","expected_total":15,"expected_remaining":1});
        let mut second=buy.clone(); second["request_id"]=serde_json::json!(test_uuid(&random_ip()));
        let (one,two)=tokio::join!(market_request(&pool,&path,Some(&buyer_cookie),buy.clone(),true),market_request(&pool,&path,Some(&buyer_cookie),second,true));
        market_check!(matches!((one?,two?),(StatusCode::ACCEPTED,StatusCode::CONFLICT)|(StatusCode::CONFLICT,StatusCode::ACCEPTED)));
        let coins: i64=sqlx::query_scalar("SELECT coins FROM player_stats WHERE uuid=$1").bind(&buyer).fetch_one(&pool).await?;
        market_eq!(coins,85);
        let tasks: i64=sqlx::query_scalar("SELECT count(*) FROM market_tasks WHERE uuid=$1 AND kind='deliver'").bind(&buyer).fetch_one(&pool).await?;
        market_eq!(tasks,1);
        Ok::<_,Box<dyn std::error::Error>>(())
    }.await;
    clear_market(&pool, &[seller.clone(), buyer.clone()]).await?;
    delete_user(&pool, &email).await?;
    delete_user(&pool, &buyer_email).await?;
    delete_player_inventory(&pool, &seller).await?;
    delete_player_inventory(&pool, &buyer).await?;
    outcome
}

#[tokio::test]
async fn marketplace_search_and_pagination_do_not_expose_pending_items() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let (other_email, other_cookie) = fresh_user(&pool).await?;
    let uuid = test_uuid(&random_ip());
    let marker = random_id().to_lowercase();
    let outcome=async {
        let user: i64=sqlx::query_scalar("SELECT id FROM users WHERE email=$1").bind(&email).fetch_one(&pool).await?;
        let item=serde_json::json!({"key":"minecraft:rotten_flesh","amount":1,"display_name":marker,"enchantments":{},"fingerprint":"a".repeat(64)});
        for i in 0..53 {
            sqlx::query("INSERT INTO market_listings(id,user_id,uuid,username,item,quantity,remaining,unit_price,status,created_at) VALUES($1,$2,$3,'PageFixture',$4,1,1,1,'active',now()-$5*interval '1 second')")
                .bind(new_session_token().map_err(|s| format!("{s}"))?).bind(user).bind(&uuid).bind(&item).bind(i as f64).execute(&pool).await?;
        }
        sqlx::query("INSERT INTO market_listings(id,user_id,uuid,username,item,quantity,remaining,unit_price,status) VALUES($1,$2,$3,'PageFixture',$4,1,1,1,'pending')")
            .bind(new_session_token().map_err(|s| format!("{s}"))?).bind(user).bind(&uuid).bind(item).execute(&pool).await?;
        let path=format!("/api/marketplace?q={marker}");
        let first=body_json(get_with_cookie(&pool,&path,Some(&other_cookie)).await?).await?;
        market_eq!(first["listings"].as_array().unwrap().len(),50);
        market_check!(first["listings"].as_array().unwrap().iter().all(|v| v["status"]=="active" && v.get("item_bytes").is_none()));
        let cursor=first["next_cursor"].as_str().ok_or("Missing cursor")?;
        let second=body_json(get_with_cookie(&pool,&format!("{path}&cursor={cursor}"),Some(&other_cookie)).await?).await?;
        market_eq!(second["listings"].as_array().unwrap().len(),3);
        market_check!(second["next_cursor"].is_null());
        market_check!(second["listings"].as_array().unwrap().iter().all(|b| !first["listings"].as_array().unwrap().iter().any(|a| a["id"]==b["id"])));
        let own=body_json(get_with_cookie(&pool,&format!("{path}&mine=true"),Some(&cookie)).await?).await?;
        market_eq!(own["listings"][0]["status"],"pending");
        let stranger=body_json(get_with_cookie(&pool,&format!("{path}&mine=true"),Some(&other_cookie)).await?).await?;
        market_eq!(stranger["listings"].as_array().unwrap().len(),0);
        let readable=body_json(get_with_cookie(&pool,"/api/marketplace?q=rotten%20flesh",Some(&other_cookie)).await?).await?;
        market_check!(readable["listings"].as_array().unwrap().iter().any(|v| v["item"]["display_name"]==marker));
        Ok::<_,Box<dyn std::error::Error>>(())
    }.await;
    clear_market(&pool, std::slice::from_ref(&uuid)).await?;
    delete_user(&pool, &email).await?;
    delete_user(&pool, &other_email).await?;
    outcome
}

#[tokio::test]
async fn in_game_marketplace_sell_creates_listing_and_withdraw_task() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let seller = test_uuid(&random_ip());
    let outcome = async {
        claim(&pool, &start_code(&pool, &cookie).await?, &seller, "IngameSeller").await?;
        let token = test_service_token();
        let mut item = inventory_body(&seller, "IngameSeller")["slots"][0].clone();
        item["fingerprint"] = serde_json::json!("f".repeat(64));
        item["amount"] = serde_json::json!(16);
        let payload = serde_json::json!({
            "uuid": seller,
            "slot": 0,
            "fingerprint": "f".repeat(64),
            "quantity": 16,
            "unit_price": 10,
            "lot_price": 150,
            "item": item,
        });

        // 1. Without service token -> 401
        let unauth = post_internal(&pool, "/internal/marketplace/sell", None, payload.clone(), &random_ip()).await?.status();
        market_eq!(unauth, StatusCode::UNAUTHORIZED);

        // 2. Unlinked UUID -> 404
        let mut unlinked_payload = payload.clone();
        unlinked_payload["uuid"] = serde_json::json!(test_uuid(&random_ip()));
        let unlinked = post_internal(&pool, "/internal/marketplace/sell", Some(&token), unlinked_payload, &random_ip()).await?.status();
        market_eq!(unlinked, StatusCode::NOT_FOUND);

        // 3. Validation rejections (400)
        for bad in [
            serde_json::json!({"slot": 41}),
            serde_json::json!({"quantity": 0}),
            serde_json::json!({"quantity": 231}),
            serde_json::json!({"unit_price": 0}),
            serde_json::json!({"unit_price": 1_000_000_001i64}),
            serde_json::json!({"lot_price": 0}),
            serde_json::json!({"lot_price": 1_000_000_001i64}),
            serde_json::json!({"fingerprint": "bad_fp"}),
            serde_json::json!({"item": serde_json::json!({"key": "invalid_key", "amount": 16, "fingerprint": "f".repeat(64), "enchantments": {}})}),
        ] {
            let mut invalid = payload.clone();
            for (k, v) in bad.as_object().unwrap() { invalid[k] = v.clone(); }
            let status = post_internal(&pool, "/internal/marketplace/sell", Some(&token), invalid, &random_ip()).await?.status();
            market_eq!(status, StatusCode::BAD_REQUEST);
        }

        // Fingerprint / amount mismatch between top-level and item -> 400
        let mut fp_mismatch = payload.clone();
        fp_mismatch["fingerprint"] = serde_json::json!("e".repeat(64));
        market_eq!(post_internal(&pool, "/internal/marketplace/sell", Some(&token), fp_mismatch, &random_ip()).await?.status(), StatusCode::BAD_REQUEST);

        let mut amt_mismatch = payload.clone();
        amt_mismatch["quantity"] = serde_json::json!(15);
        market_eq!(post_internal(&pool, "/internal/marketplace/sell", Some(&token), amt_mismatch, &random_ip()).await?.status(), StatusCode::BAD_REQUEST);

        // Default lot price overflow (> 1B) -> 400
        let mut overflow_item = item.clone();
        overflow_item["amount"] = serde_json::json!(20);
        let overflow_payload = serde_json::json!({
            "uuid": seller,
            "slot": 0,
            "fingerprint": "f".repeat(64),
            "quantity": 20,
            "unit_price": 60_000_000i64,
            "lot_price": null,
            "item": overflow_item,
        });
        market_eq!(post_internal(&pool, "/internal/marketplace/sell", Some(&token), overflow_payload, &random_ip()).await?.status(), StatusCode::BAD_REQUEST);

        // 4. Valid in-game sell request with explicit lot price -> 201 Created
        let resp = post_internal(&pool, "/internal/marketplace/sell", Some(&token), payload.clone(), &random_ip()).await?;
        market_eq!(resp.status(), StatusCode::CREATED);
        let resp_json = body_json(resp).await?;
        let listing_id = resp_json["listing_id"].as_str().ok_or("missing listing_id")?;
        let task_id = resp_json["task_id"].as_str().ok_or("missing task_id")?;
        market_eq!(resp_json["unit_price"], 10);
        market_eq!(resp_json["lot_price"], 150);
        market_eq!(resp_json["quantity"], 16);

        // 5. While task is pending, second sell request conflicts -> 409 Conflict
        let busy_conflict = post_internal(&pool, "/internal/marketplace/sell", Some(&token), payload.clone(), &random_ip()).await?.status();
        market_eq!(busy_conflict, StatusCode::CONFLICT);

        // 4. Listing in DB is pending
        let status: String = sqlx::query_scalar("SELECT status FROM market_listings WHERE id=$1")
            .bind(listing_id)
            .fetch_one(&pool)
            .await?;
        market_eq!(status, "pending");

        // 5. Task in DB is withdraw with correct params
        let task_kind: String = sqlx::query_scalar("SELECT kind FROM market_tasks WHERE id=$1")
            .bind(task_id)
            .fetch_one(&pool)
            .await?;
        market_eq!(task_kind, "withdraw");

        // 6. Complete the withdraw task via /internal/marketplace/report
        let slots = inventory_body(&seller, "IngameSeller")["slots"].clone();
        let ack = post_internal(&pool, "/internal/marketplace/report", Some(&token), serde_json::json!({
            "uuid": seller,
            "id": task_id,
            "status": "done",
            "item_bytes": "c2F2ZWQtaXRlbQ==",
            "slots": slots
        }), &random_ip()).await?.status();
        market_eq!(ack, StatusCode::OK);

        // 7. Listing is now active on the market
        let active_status: String = sqlx::query_scalar("SELECT status FROM market_listings WHERE id=$1")
            .bind(listing_id)
            .fetch_one(&pool)
            .await?;
        market_eq!(active_status, "active");

        // 8. Website marketplace returns the listing
        let view = body_json(get_with_cookie(&pool, "/api/marketplace", Some(&cookie)).await?).await?;
        let found = view["listings"].as_array().ok_or("listings missing")?.iter().find(|l| l["id"] == listing_id);
        market_check!(found.is_some());
        let l = found.unwrap();
        market_eq!(l["seller"], "IngameSeller");
        market_eq!(l["remaining"], 16);
        market_eq!(l["unit_price"], 10);
        market_eq!(l["lot_price"], 150);

        // 9. Valid sell request with default lot_price (omitted) -> computes price * quantity
        let mut default_payload = payload.clone();
        default_payload["lot_price"] = serde_json::Value::Null;
        let resp2 = post_internal(&pool, "/internal/marketplace/sell", Some(&token), default_payload, &random_ip()).await?;
        market_eq!(resp2.status(), StatusCode::CREATED);
        let resp2_json = body_json(resp2).await?;
        market_eq!(resp2_json["unit_price"], 10);
        market_eq!(resp2_json["lot_price"], 160); // 10 * 16 = 160
        market_eq!(resp2_json["quantity"], 16);

        Ok::<_, Box<dyn std::error::Error>>(())
    }.await;
    clear_market(&pool, &[seller.clone()]).await?;
    delete_user(&pool, &email).await?;
    delete_player_inventory(&pool, &seller).await?;
    outcome
}

#[tokio::test]
async fn in_game_marketplace_listings_and_buy_workflow() -> TestResult {
    let pool = connect().await?;
    let (seller_email, seller_cookie) = fresh_user(&pool).await?;
    let (buyer_email, buyer_cookie) = fresh_user(&pool).await?;
    let seller_uuid = test_uuid(&random_ip());
    let buyer_uuid = test_uuid(&random_ip());

    let outcome = async {
        let token = test_service_token();
        let seller_name = format!("Seller_{}", &seller_uuid[..6]);
        let buyer_name = format!("Buyer_{}", &buyer_uuid[..6]);
        let unique_item_name = format!("SpecialItem_{}", &seller_uuid[..6]);

        claim(&pool, &start_code(&pool, &seller_cookie).await?, &seller_uuid, &seller_name).await?;
        claim(&pool, &start_code(&pool, &buyer_cookie).await?, &buyer_uuid, &buyer_name).await?;

        // Seed buyer with 1,000 coins and seller with 0 coins
        sqlx::query("INSERT INTO player_stats(uuid, username, coins) VALUES($1, $2, 1000) ON CONFLICT(uuid) DO UPDATE SET coins=1000")
            .bind(&buyer_uuid).bind(&buyer_name).execute(&pool).await?;
        sqlx::query("INSERT INTO player_stats(uuid, username, coins) VALUES($1, $2, 0) ON CONFLICT(uuid) DO UPDATE SET coins=0")
            .bind(&seller_uuid).bind(&seller_name).execute(&pool).await?;

        let _ = post_internal(&pool, "/internal/inventory/report", Some(&token), inventory_body(&seller_uuid, &seller_name), &random_ip()).await?;

        // 1. Seller lists 16 of the unique item
        let mut item = inventory_body(&seller_uuid, &seller_name)["slots"][0].clone();
        item["fingerprint"] = serde_json::json!("a".repeat(64));
        item["amount"] = serde_json::json!(16);
        item["display_name"] = serde_json::json!(unique_item_name);
        let sell_payload = serde_json::json!({
            "uuid": seller_uuid,
            "slot": 0,
            "fingerprint": "a".repeat(64),
            "quantity": 16,
            "unit_price": 10,
            "lot_price": 140,
            "item": item,
        });
        let sell_resp = post_internal(&pool, "/internal/marketplace/sell", Some(&token), sell_payload, &random_ip()).await?;
        market_eq!(sell_resp.status(), StatusCode::CREATED);
        let sell_json = body_json(sell_resp).await?;
        let listing_id = sell_json["listing_id"].as_str().ok_or("missing listing_id")?;
        let task_id = sell_json["task_id"].as_str().ok_or("missing task_id")?;

        // Complete withdraw report so listing becomes active
        let slots = inventory_body(&seller_uuid, &seller_name)["slots"].clone();
        let ack = post_internal(&pool, "/internal/marketplace/report", Some(&token), serde_json::json!({
            "uuid": seller_uuid,
            "id": task_id,
            "status": "done",
            "item_bytes": "YmFzZTY0LW9hay1wbGFua3M=",
            "slots": slots
        }), &random_ip()).await?.status();
        market_eq!(ack, StatusCode::OK);

        // 2. Query /internal/marketplace/listings without token -> 401
        let unauth = post_internal(&pool, "/internal/marketplace/listings", None, serde_json::json!({}), &random_ip()).await?.status();
        market_eq!(unauth, StatusCode::UNAUTHORIZED);

        // 3. Query /internal/marketplace/listings as buyer -> returns listing
        let view_resp = post_internal(&pool, "/internal/marketplace/listings", Some(&token), serde_json::json!({
            "buyer_uuid": buyer_uuid,
            "page": 1,
            "page_size": 45,
            "query": "",
        }), &random_ip()).await?;
        market_eq!(view_resp.status(), StatusCode::OK);
        let view_json = body_json(view_resp).await?;
        market_eq!(view_json["buyer_coins"], 1000);
        let listings = view_json["listings"].as_array().ok_or("missing listings array")?;
        let found = listings.iter().find(|l| l["id"] == listing_id).ok_or("listing missing from marketplace")?;
        market_eq!(found["seller"], seller_name);
        market_eq!(found["remaining"], 16);
        market_eq!(found["unit_price"], 10);
        market_eq!(found["lot_price"], 140);
        market_eq!(found["item_bytes"], "YmFzZTY0LW9hay1wbGFua3M=");
        market_eq!(found["is_mine"], false);

        // 4. Query /internal/marketplace/listings as seller -> is_mine: true
        let seller_view_json = body_json(post_internal(&pool, "/internal/marketplace/listings", Some(&token), serde_json::json!({
            "buyer_uuid": seller_uuid,
        }), &random_ip()).await?).await?;
        let seller_listings = seller_view_json["listings"].as_array().ok_or("missing seller listings")?;
        let seller_found = seller_listings.iter().find(|l| l["id"] == listing_id).ok_or("seller listing missing")?;
        market_eq!(seller_found["is_mine"], true);

        // 5. Search filter query: unique item name matches, nonexistent does not match
        let search_match = body_json(post_internal(&pool, "/internal/marketplace/listings", Some(&token), serde_json::json!({
            "query": unique_item_name,
        }), &random_ip()).await?).await?;
        market_eq!(search_match["total_count"], 1);
        let search_nomatch = body_json(post_internal(&pool, "/internal/marketplace/listings", Some(&token), serde_json::json!({
            "query": format!("nonexistent_{}", &seller_uuid[..6]),
        }), &random_ip()).await?).await?;
        market_eq!(search_nomatch["total_count"], 0);
        market_eq!(search_nomatch["listings"].as_array().unwrap().len(), 0);

        // 6. Buy checks:
        // 6a. Unlinked buyer -> 404
        let fake_uuid = test_uuid(&random_ip());
        let unlinked_buy = post_internal(&pool, "/internal/marketplace/buy", Some(&token), serde_json::json!({
            "buyer_uuid": fake_uuid,
            "listing_id": listing_id,
            "pricing": "unit",
            "quantity": 1,
            "expected_total": 10,
            "expected_remaining": 16,
        }), &random_ip()).await?.status();
        market_eq!(unlinked_buy, StatusCode::NOT_FOUND);

        // 6b. Seller buying own listing -> 409
        let self_buy = post_internal(&pool, "/internal/marketplace/buy", Some(&token), serde_json::json!({
            "buyer_uuid": seller_uuid,
            "listing_id": listing_id,
            "pricing": "unit",
            "quantity": 1,
            "expected_total": 10,
            "expected_remaining": 16,
        }), &random_ip()).await?.status();
        market_eq!(self_buy, StatusCode::CONFLICT);

        // 6c. Expected remaining or total mismatch -> 409
        let mismatch_buy = post_internal(&pool, "/internal/marketplace/buy", Some(&token), serde_json::json!({
            "buyer_uuid": buyer_uuid,
            "listing_id": listing_id,
            "pricing": "unit",
            "quantity": 1,
            "expected_total": 10,
            "expected_remaining": 15,
        }), &random_ip()).await?.status();
        market_eq!(mismatch_buy, StatusCode::CONFLICT);

        // 6d. Successful unit purchase: 2 items @ 10 coins = 20 coins
        let buy_resp = post_internal(&pool, "/internal/marketplace/buy", Some(&token), serde_json::json!({
            "buyer_uuid": buyer_uuid,
            "listing_id": listing_id,
            "pricing": "unit",
            "quantity": 2,
            "expected_total": 20,
            "expected_remaining": 16,
        }), &random_ip()).await?;
        market_eq!(buy_resp.status(), StatusCode::ACCEPTED);
        let buy_json = body_json(buy_resp).await?;
        market_eq!(buy_json["quantity"], 2);
        market_eq!(buy_json["total"], 20);
        market_eq!(buy_json["remaining_coins"], 980);

        // Check deliver task created in DB
        let deliver_task: Option<String> = sqlx::query_scalar("SELECT id FROM market_tasks WHERE uuid=$1 AND kind='deliver' AND quantity=2")
            .bind(&buyer_uuid).fetch_optional(&pool).await?;
        market_check!(deliver_task.is_some());

        // Check remaining on listing is now 14
        let remaining: i32 = sqlx::query_scalar("SELECT remaining FROM market_listings WHERE id=$1")
            .bind(listing_id).fetch_one(&pool).await?;
        market_eq!(remaining, 14);

        // 6e. Successful lot purchase of the remaining 14 items
        // market_lot_price(140, 14, 16) = (140 * 14 + 16 - 1) / 16 = 1975 / 16 = 123
        let buy_lot_resp = post_internal(&pool, "/internal/marketplace/buy", Some(&token), serde_json::json!({
            "buyer_uuid": buyer_uuid,
            "listing_id": listing_id,
            "pricing": "lot",
            "quantity": 14,
            "expected_total": 123,
            "expected_remaining": 14,
        }), &random_ip()).await?;
        market_eq!(buy_lot_resp.status(), StatusCode::ACCEPTED);

        // Listing is now closed
        let status: String = sqlx::query_scalar("SELECT status FROM market_listings WHERE id=$1")
            .bind(listing_id).fetch_one(&pool).await?;
        market_eq!(status, "closed");

        // Query listings again with unique item name -> 0 active listings for this item
        let empty_view = body_json(post_internal(&pool, "/internal/marketplace/listings", Some(&token), serde_json::json!({
            "query": unique_item_name,
        }), &random_ip()).await?).await?;
        market_eq!(empty_view["total_count"], 0);

        // 7. Test in-game cancel:
        // List a second item to test cancel
        let sell_payload2 = serde_json::json!({
            "uuid": seller_uuid,
            "slot": 0,
            "fingerprint": "a".repeat(64),
            "quantity": 16,
            "unit_price": 5,
            "lot_price": 80,
            "item": item,
        });
        let sell2_resp = post_internal(&pool, "/internal/marketplace/sell", Some(&token), sell_payload2, &random_ip()).await?;
        let listing2_id = body_json(sell2_resp).await?["listing_id"].as_str().ok_or("missing listing_id")?.to_string();
        // Directly set listing to active with item_bytes
        sqlx::query("UPDATE market_listings SET status='active', item_bytes='Y2FuY2VsLWJ5dGVz' WHERE id=$1")
            .bind(&listing2_id).execute(&pool).await?;

        // Cancel with wrong UUID -> 404
        let bad_cancel = post_internal(&pool, "/internal/marketplace/cancel", Some(&token), serde_json::json!({
            "uuid": buyer_uuid,
            "listing_id": listing2_id,
        }), &random_ip()).await?.status();
        market_eq!(bad_cancel, StatusCode::NOT_FOUND);

        // Cancel with seller UUID -> 200/202 and returns 16 items via deliver task
        let good_cancel = post_internal(&pool, "/internal/marketplace/cancel", Some(&token), serde_json::json!({
            "uuid": seller_uuid,
            "listing_id": listing2_id,
        }), &random_ip()).await?;
        market_eq!(good_cancel.status(), StatusCode::ACCEPTED);
        let cancel_json = body_json(good_cancel).await?;
        market_eq!(cancel_json["status"], "cancelled");
        market_eq!(cancel_json["quantity"], 16);

        Ok::<_, Box<dyn std::error::Error>>(())
    }.await;
    clear_market(&pool, &[seller_uuid.clone(), buyer_uuid.clone()]).await?;
    delete_user(&pool, &seller_email).await?;
    delete_user(&pool, &buyer_email).await?;
    delete_player_inventory(&pool, &seller_uuid).await?;
    delete_player_inventory(&pool, &buyer_uuid).await?;
    outcome
}

#[tokio::test]
async fn economy_market_quotes_are_server_calculated_and_rates_are_explicit() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let input = serde_json::json!({"quantity":12,"unit_price":10,"lot_price":90});
    let no_session = send(
        &pool,
        "POST",
        "/api/marketplace/quote",
        None,
        Some(input.clone()),
    )
    .await?;
    assert_eq!(no_session.status(), StatusCode::UNAUTHORIZED);
    let quote =
        body_json(post_session(&pool, "/api/marketplace/quote", &cookie, input).await?).await?;
    assert_eq!(quote["commission_bps"], 200);
    assert_eq!(
        quote["unit"],
        serde_json::json!({"gross":120,"fee":3,"proceeds":117})
    );
    assert_eq!(
        quote["lot"],
        serde_json::json!({"gross":90,"fee":2,"proceeds":88})
    );
    delete_user(&pool, &email).await?;
    Ok(())
}

#[tokio::test]
async fn a_repeated_shop_purchase_is_charged_once_and_settles_for_good() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let token = test_service_token();
    let ip = random_ip();
    let cases = [
        ("/internal/private/buy", serde_json::json!({}), 400),
        ("/internal/minershop/buy", serde_json::json!({"tier":2}), 1_800),
        ("/internal/raid/buy", serde_json::json!({}), 10_000),
        ("/internal/raid/tnt", serde_json::json!({"amount":3}), 12_000),
        ("/internal/private/teleport", serde_json::json!({"block_index":1}), ECONOMY_TRAVEL_PRICE),
    ];
    let uuid = test_uuid(&random_ip());
    budget_identity(&pool, &uuid).await?;
    sqlx::query("UPDATE player_stats SET coins=100000 WHERE uuid=$1").bind(&uuid).execute(&pool).await?;
    for (path, extra, price) in cases {
        if path.ends_with("teleport") {
            sqlx::query("UPDATE private_blocks SET placed=true,world='world',x=1,y=64,z=1,fuel_seconds=9000,tier_1_seconds=9000 WHERE uuid=$1")
                .bind(&uuid).execute(&pool).await?;
        }
        let id = test_uuid(&random_ip());
        let mut body = extra;
        body["uuid"] = uuid.clone().into();
        body["username"] = "BudgetHunter".into();
        body["request_id"] = id.clone().into();
        let before = coins_of(&pool, &uuid).await?;
        // The same request twice at once, as when a slow answer is retried.
        let (first, second) = tokio::join!(
            post_internal(&pool, path, Some(&token), body.clone(), &ip),
            post_internal(&pool, path, Some(&token), body.clone(), &ip),
        );
        let (first, second) = (first?, second?);
        assert_eq!((first.status(), second.status()), (StatusCode::OK, StatusCode::OK), "{path}");
        let receipt = body_json(first).await?;
        assert_eq!(receipt, body_json(second).await?, "{path}");
        assert_eq!(coins_of(&pool, &uuid).await?, before - price, "{path} charged once");

        let settle = serde_json::json!({"request_id":id,"uuid":uuid});
        let settled = post_internal(&pool, "/internal/purchases/settle", Some(&token), settle, &ip).await?;
        assert_eq!(settled.status(), StatusCode::OK);
        assert_eq!(body_json(settled).await?, receipt);

        // Nobody else can read the receipt, and it cannot pay for something else.
        let stranger = serde_json::json!({"request_id":id,"uuid":test_uuid(&random_ip())});
        assert_eq!(post_internal(&pool, "/internal/purchases/settle", Some(&token), stranger, &ip).await?.status(), StatusCode::BAD_REQUEST);
        let mut other = body.clone();
        other["tier"] = 4.into();
        let elsewhere = if path.ends_with("minershop/buy") { "/internal/raid/buy" } else { "/internal/minershop/buy" };
        assert_eq!(post_internal(&pool, elsewhere, Some(&token), other, &ip).await?.status(), StatusCode::BAD_REQUEST);

        // A request that never arrived is cancelled; arriving late, it is refused.
        let lost = test_uuid(&random_ip());
        let settle = serde_json::json!({"request_id":lost,"uuid":uuid});
        for _ in 0..2 {
            assert_eq!(post_internal(&pool, "/internal/purchases/settle", Some(&token), settle.clone(), &ip).await?.status(), StatusCode::GONE);
        }
        body["request_id"] = lost.into();
        assert_eq!(post_internal(&pool, path, Some(&token), body, &ip).await?.status(), StatusCode::GONE, "{path}");
        assert_eq!(coins_of(&pool, &uuid).await?, before - price, "{path} refused late");
    }
    assert_eq!(post_internal(&pool, "/internal/purchases/settle", Some("wrong"), serde_json::json!({"request_id":uuid,"uuid":uuid}), &ip).await?.status(), StatusCode::UNAUTHORIZED);
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn a_purchase_is_queued_once_with_its_payment_and_never_without() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let (_, _, uuid) = paid_player(&pool, 200_000).await?;
    let token = test_service_token();
    let ip = random_ip();
    let ask = async |path: &str, body: serde_json::Value| post_internal(&pool, path, Some(&token), body, &ip).await;
    let queue = async || -> Result<Vec<(i32, serde_json::Value)>, Box<dyn std::error::Error>> {
        Ok(sqlx::query_as("SELECT quantity, spec FROM market_tasks WHERE uuid=$1 AND status='pending' ORDER BY sequence")
            .bind(&uuid).fetch_all(&pool).await?)
    };

    for (path, extra, quantity, kind) in [
        ("/internal/raid/tnt", serde_json::json!({"amount": 3}), 3, "tnt"),
        ("/internal/private/buy", serde_json::json!({}), 1, "core"),
        ("/internal/minershop/buy", serde_json::json!({"tier": 2}), 1, "pickaxe"),
        ("/internal/raid/buy", serde_json::json!({}), 1, "breach"),
    ] {
        let before = queue().await?.len();
        let id = test_uuid(&random_ip());
        let mut body = serde_json::json!({"uuid": uuid, "username": "Buyer", "request_id": id, "queue": true});
        for (key, value) in extra.as_object().unwrap() { body[key] = value.clone(); }
        // Asked again after a lost answer, and settled: still one delivery.
        for _ in 0..2 {
            assert_eq!(ask(path, body.clone()).await?.status(), StatusCode::OK, "{path}");
        }
        assert_eq!(ask("/internal/purchases/settle", serde_json::json!({"request_id": id, "uuid": uuid, "queue": true})).await?.status(), StatusCode::OK);
        let waiting = queue().await?;
        assert_eq!(waiting.len(), before + 1, "{path}");
        let (amount, spec) = waiting.last().unwrap();
        assert_eq!((*amount, spec["kind"].as_str(), spec["purchase"].as_str()), (quantity, Some(kind), Some(id.as_str())));
    }

    // An older plugin hands the item over by itself; its unfinished purchase moves here once.
    let id = test_uuid(&random_ip());
    let old = serde_json::json!({"uuid": uuid, "username": "Buyer", "request_id": id, "tier": 1});
    assert_eq!(ask("/internal/minershop/buy", old).await?.status(), StatusCode::OK);
    assert_eq!(queue().await?.len(), 4);
    for _ in 0..2 {
        assert_eq!(ask("/internal/purchases/settle", serde_json::json!({"request_id": id, "uuid": uuid, "queue": true})).await?.status(), StatusCode::OK);
    }
    assert_eq!(queue().await?.len(), 5);

    // Nothing more is sold while five deliveries wait, and nothing is charged.
    let coins = coins_of(&pool, &uuid).await?;
    let full = serde_json::json!({"uuid": uuid, "username": "Buyer", "request_id": test_uuid(&random_ip()), "tier": 1, "queue": true});
    assert_eq!(ask("/internal/minershop/buy", full).await?.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(coins_of(&pool, &uuid).await?, coins);

    // Refused for lack of coins: no delivery either.
    sqlx::query("DELETE FROM market_tasks WHERE uuid=$1").bind(&uuid).execute(&pool).await?;
    let poor = serde_json::json!({"uuid": uuid, "username": "Buyer", "request_id": test_uuid(&random_ip()), "amount": 64, "queue": true});
    assert_eq!(ask("/internal/raid/tnt", poor).await?.status(), StatusCode::PAYMENT_REQUIRED);
    assert!(queue().await?.is_empty());

    // A cancelled purchase can never be queued.
    let lost = serde_json::json!({"request_id": test_uuid(&random_ip()), "uuid": uuid, "queue": true});
    assert_eq!(ask("/internal/purchases/settle", lost).await?.status(), StatusCode::GONE);
    assert!(queue().await?.is_empty());
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn fuel_waiting_in_the_old_queue_moves_over_once() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let uuid = test_uuid(&random_ip());
    // Back to the state before the migration, with one crystal waiting and one done.
    sqlx::raw_sql("ALTER TABLE market_tasks DROP COLUMN spec").execute(&pool).await?;
    sqlx::query("INSERT INTO private_fuel_deliveries(uuid,tier,amount,status) VALUES($1,3,2,'pending'),($1,1,1,'done')")
        .bind(&uuid).execute(&pool).await?;
    sqlx::raw_sql(include_str!("../../migrations/0067_shared_deliveries.sql")).execute(&pool).await?;
    let moved: Vec<(String, i32, serde_json::Value)> = sqlx::query_as("SELECT id, quantity, spec FROM market_tasks WHERE uuid=$1")
        .bind(&uuid).fetch_all(&pool).await?;
    assert_eq!(moved.len(), 1);
    assert!(valid_item_fingerprint(&moved[0].0));
    assert_eq!((moved[0].1, moved[0].2["tier"].as_i64()), (2, Some(3)));
    let waiting: i64 = sqlx::query_scalar("SELECT count(*) FROM private_fuel_deliveries WHERE status='pending'").fetch_one(&pool).await?;
    assert_eq!(waiting, 0);
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn economy_late_report_settles_its_original_day_and_reward_delivery_is_ordered()
-> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let uuid = test_uuid(&random_ip());
    budget_identity(&pool, &uuid).await?;
    sqlx::query("INSERT INTO economy_budgets(day,budget,eligible,previous_grants,burn_ema) VALUES(current_date-1,250,1,0,0)").execute(&pool).await?;
    sqlx::query("INSERT INTO economy_allowances(day,uuid,allowance,newcomer,reserved) VALUES(current_date-1,$1,250,true,250)").bind(&uuid).execute(&pool).await?;
    sqlx::query("UPDATE economy_budgets SET reserved=250 WHERE day=current_date-1")
        .execute(&pool)
        .await?;
    let id = new_round_id().unwrap();
    sqlx::query("INSERT INTO economy_contracts(id,uuid,target,reward,policy_level,budget_day,reward_iron,reward_bread,reward_xp,created_at,expires_at) VALUES($1,$2,10,250,0,current_date-1,3,16,5,now()-interval '24 hours',now()-interval '1 second')").bind(&id).bind(&uuid).execute(&pool).await?;
    // The persisted outbox is flushed before an explicit query may expire it.
    assert_eq!(
        budget_complete(
            &pool,
            &uuid,
            &serde_json::json!({"id":id,"target":10}),
            &test_uuid(&random_ip())
        )
        .await?,
        StatusCode::OK
    );
    let old: (i64, i64) =
        sqlx::query_as("SELECT reserved,issued FROM economy_budgets WHERE day=current_date-1")
            .fetch_one(&pool)
            .await?;
    assert_eq!(old, (0, 250));
    assert_eq!(coins_of(&pool, &uuid).await?, 350);
    // A second already-promised legacy delivery must remain ordered too.
    let second_id = new_round_id().unwrap();
    sqlx::query("INSERT INTO economy_contracts(id,uuid,target,reward,policy_level,reward_iron,reward_xp) VALUES($1,$2,10,0,0,8,5)").bind(&second_id).bind(&uuid).execute(&pool).await?;
    let second = budget_contract(&pool, &uuid, false).await?;
    assert_eq!(
        budget_complete(&pool, &uuid, &second, &test_uuid(&random_ip())).await?,
        StatusCode::OK
    );
    let token = test_service_token();
    let ip = random_ip();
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
    assert_eq!(tasks.as_array().unwrap().len(), 1);
    assert_eq!(tasks[0]["id"], id);
    let mut ack = serde_json::json!({"id":id,"uuid":uuid,"status":"conflict"});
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
        StatusCode::BAD_REQUEST
    );
    ack["status"] = serde_json::json!("done");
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
    assert_eq!(tasks[0]["id"], second["id"]);
    assert_eq!(tasks[0]["iron"], 8);
    assert_eq!(tasks[0]["bread"], 0);
    assert_eq!(legacy_starter_contract_items(4, true), (0, 0, 5));
    assert_eq!(legacy_starter_contract_items(10, true), (0, 0, 0));
    assert_eq!(legacy_starter_contract_items(0, false), (0, 0, 5));
    drop_budget_pool(admin, pool, schema).await
}

#[tokio::test]
async fn marketplace_analytics_aggregates_personal_trades_and_market_trends() -> TestResult {
    let pool = connect().await?;
    let (seller_email, seller_cookie) = fresh_user(&pool).await?;
    let (buyer_email, buyer_cookie) = fresh_user(&pool).await?;
    let seller_uuid = test_uuid("mkt-analytics-seller");
    let buyer_uuid = test_uuid("mkt-analytics-buyer");
    let listing_id = format!("analytics-listing-{}", random_id().to_lowercase());
    let order_id = format!("analytics-order-{}", random_id().to_lowercase());

    let seller_user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(&seller_email)
        .fetch_one(&pool)
        .await?;
    let buyer_user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(&buyer_email)
        .fetch_one(&pool)
        .await?;

    sqlx::query(
        "INSERT INTO minecraft_accounts (user_id, uuid, username) VALUES ($1, $2, 'AnalyticsSeller'), ($3, $4, 'AnalyticsBuyer') ON CONFLICT DO NOTHING",
    )
    .bind(seller_user_id)
    .bind(&seller_uuid)
    .bind(buyer_user_id)
    .bind(&buyer_uuid)
    .execute(&pool)
    .await?;

    let item = serde_json::json!({
        "key": "minecraft:diamond_pickaxe",
        "amount": 2,
        "display_name": null,
        "enchantments": {}
    });

    sqlx::query(
        "INSERT INTO market_listings (id, user_id, uuid, username, item, quantity, remaining, unit_price, status, commission_bps, gross_sold, fee_paid)
         VALUES ($1, $2, $3, 'AnalyticsSeller', $4, 2, 0, 120, 'closed', 500, 240, 12)",
    )
    .bind(&listing_id)
    .bind(seller_user_id)
    .bind(&seller_uuid)
    .bind(&item)
    .execute(&pool)
    .await?;

    sqlx::query(
        "INSERT INTO market_orders (id, user_id, payload_hash, listing_id, buyer_uuid, quantity, total, commission)
         VALUES ($1, $2, 'hash-analytics', $3, $4, 2, 240, 12)",
    )
    .bind(&order_id)
    .bind(buyer_user_id)
    .bind(&listing_id)
    .bind(&buyer_uuid)
    .execute(&pool)
    .await?;

    // 1. Invalid period returns 400
    let bad = send(&pool, "GET", "/api/marketplace/analytics?period=999d", Some(&seller_cookie), None).await?;
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);

    // 2. Seller sees net_earned = 240 - 12 = 228 and trade role = "sell"
    let seller_res = send(&pool, "GET", "/api/marketplace/analytics?period=30d", Some(&seller_cookie), None).await?;
    assert_eq!(seller_res.status(), StatusCode::OK);
    let seller_body = body_json(seller_res).await?;
    assert_eq!(seller_body["period"], "30d");
    assert_eq!(seller_body["summary"]["sales_count"], 1);
    assert_eq!(seller_body["summary"]["total_earned"], 240);
    assert_eq!(seller_body["summary"]["total_commission"], 12);
    assert_eq!(seller_body["summary"]["net_earned"], 228);
    let seller_trades = seller_body["trades"].as_array().unwrap();
    assert_eq!(seller_trades.len(), 1);
    assert_eq!(seller_trades[0]["role"], "sell");
    assert_eq!(seller_trades[0]["counterparty"], "AnalyticsBuyer");

    // 3. Buyer sees purchases_count = 1, total_spent = 240, trade role = "buy", plus item series
    let buyer_res = send(
        &pool,
        "GET",
        "/api/marketplace/analytics?period=all&item_key=minecraft:diamond_pickaxe",
        Some(&buyer_cookie),
        None,
    )
    .await?;
    assert_eq!(buyer_res.status(), StatusCode::OK);
    let buyer_body = body_json(buyer_res).await?;
    assert_eq!(buyer_body["summary"]["purchases_count"], 1);
    assert_eq!(buyer_body["summary"]["total_spent"], 240);
    assert_eq!(buyer_body["trades"][0]["role"], "buy");
    assert_eq!(buyer_body["trades"][0]["counterparty"], "AnalyticsSeller");
    assert_eq!(buyer_body["selected_item_key"], "minecraft:diamond_pickaxe");
    assert!(!buyer_body["top_items"].as_array().unwrap().is_empty());
    assert!(!buyer_body["price_series"].as_array().unwrap().is_empty());

    sqlx::query("DELETE FROM market_orders WHERE id = $1").bind(&order_id).execute(&pool).await?;
    sqlx::query("DELETE FROM market_listings WHERE id = $1").bind(&listing_id).execute(&pool).await?;
    delete_user(&pool, &seller_email).await?;
    delete_user(&pool, &buyer_email).await?;
    Ok(())
}

#[tokio::test]
async fn market_sale_notifies_website_game_discord_and_telegram() -> TestResult {
    let (admin, pool, schema) = isolated_budget_pool().await?;
    let token = test_service_token();
    let (seller_email, seller_cookie, seller_uuid) = paid_player(&pool, 100).await?;
    let seller_uid: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(&seller_email)
        .fetch_one(&pool)
        .await?;

    // Link seller to Discord and Telegram
    sqlx::query("INSERT INTO discord_accounts(user_id, discord_id, discord_username) VALUES($1, '555444', 'SellerDC')")
        .bind(seller_uid)
        .execute(&pool)
        .await?;
    sqlx::query("INSERT INTO telegram_accounts(user_id, telegram_id, telegram_username) VALUES($1, 555445, 'SellerTG')")
        .bind(seller_uid)
        .execute(&pool)
        .await?;

    // Emit the exact marketplace sale notification produced by buy_market_listing / in_game_marketplace_buy
    insert_user_notification(
        &pool,
        seller_uid,
        "market",
        "Лот на Маркетплейсе продан",
        "BuyerOne купил(а) 4 шт. за 400 монет.",
        Some("market"),
    )
    .await;

    // 1. Website bell notifications
    let web = body_json(get_with_cookie(&pool, "/api/notifications", Some(&seller_cookie)).await?).await?;
    assert!(
        web["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["kind"] == "market" && n["message"].as_str().unwrap().contains("400"))
    );

    // 2. Discord pending + ack
    let dc = body_json(get_internal(&pool, "/internal/discord/notifications/pending", Some(&token), "127.0.0.1").await?).await?;
    let dc_item = dc["notifications"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["kind"] == "market_sold" && n["discord_id"] == "555444")
        .expect("discord sale notification");
    let dc_key = dc_item["dedupe_key"].as_str().unwrap().to_string();
    assert_eq!(
        post_internal(&pool, "/internal/discord/notifications/ack", Some(&token), serde_json::json!({ "dedupe_keys": [dc_key] }), "127.0.0.1").await?.status(),
        StatusCode::NO_CONTENT
    );

    // 3. Telegram pending + ack
    let tg = body_json(get_internal(&pool, "/internal/telegram/notifications/pending", Some(&token), "127.0.0.1").await?).await?;
    let tg_item = tg["notifications"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["kind"] == "market_sold" && n["telegram_id"] == 555445)
        .expect("telegram sale notification");
    let tg_key = tg_item["dedupe_key"].as_str().unwrap().to_string();
    assert_eq!(
        post_internal(&pool, "/internal/telegram/notifications/ack", Some(&token), serde_json::json!({ "dedupe_keys": [tg_key] }), "127.0.0.1").await?.status(),
        StatusCode::NO_CONTENT
    );

    // 4. In-game pending + ack
    let game_url = format!("/internal/reports/notifications/pending?uuids={seller_uuid}");
    let gm = body_json(get_internal(&pool, &game_url, Some(&token), "127.0.0.1").await?).await?;
    let gm_item = gm["notifications"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["kind"] == "market_sold" && n["uuid"] == seller_uuid)
        .expect("in-game sale notification");
    let gm_key = gm_item["dedupe_key"].as_str().unwrap().to_string();
    assert_eq!(
        post_internal(&pool, "/internal/reports/notifications/ack", Some(&token), serde_json::json!({ "dedupe_keys": [gm_key] }), "127.0.0.1").await?.status(),
        StatusCode::NO_CONTENT
    );

    drop_budget_pool(admin, pool, schema).await
}
