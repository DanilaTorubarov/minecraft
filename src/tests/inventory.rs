use super::*;

#[test]
fn skin_validation_decodes_pixels_and_restricts_texture_sources() {
    let png = skin_test_png();
    assert!(clean_skin_png(&png).is_ok());
    assert!(clean_skin_png(&png[..40]).is_err());
    assert!(clean_skin_png(b"not a skin").is_err());
    assert!(clean_skin_png(&vec![0; MAX_SKIN_BYTES + 1]).is_err());
    let hash = "a".repeat(64);
    assert_eq!(texture_from_property(&skin_test_value(&hash)), Some((hash, "classic".into())));
    assert!(texture_from_property(&skin_test_value("../private")).is_none());
    use base64::Engine;
    let other = base64::engine::general_purpose::STANDARD.encode(r#"{"textures":{"SKIN":{"url":"https://attacker.example/skin"}}}"#);
    assert!(texture_from_property(&other).is_none());
}

#[tokio::test]
async fn player_skin_is_owned_and_saved_only_after_matching_game_ack() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let (other_email, other_cookie) = fresh_user(&pool).await?;
    let uuid = test_uuid(&random_ip());
    let outcome = async {
        let code = start_code(&pool, &cookie).await?;
        let linked = claim(&pool, &code, &uuid, "SkinTest").await?;
        let endpoint = format!("/api/players/{uuid}/skin");
        let anonymous = send(&pool, "GET", &endpoint, None, None).await?.status();
        let stranger = send(&pool, "GET", &endpoint, Some(&other_cookie), None).await?.status();
        let png = skin_test_png();
        let wrong_owner = skin_multipart(&pool, &other_cookie, &uuid, true, &png).await?;
        let no_csrf = skin_multipart(&pool, &cookie, &uuid, false, &png).await?;
        let invalid = skin_multipart(&pool, &cookie, &uuid, true, b"invalid").await?;
        let accepted = skin_multipart(&pool, &cookie, &uuid, true, &png).await?;
        let duplicate = skin_multipart(&pool, &cookie, &uuid, true, &png).await?;
        let request_id: String = sqlx::query_scalar("SELECT request_id FROM skin_uploads WHERE uuid=$1").bind(&uuid).fetch_one(&pool).await?;
        let hash = "a".repeat(64);
        let value = skin_test_value(&hash);
        sqlx::query("UPDATE skin_uploads SET status='ready',value=$2,signature='test-signature',png=NULL WHERE uuid=$1").bind(&uuid).bind(&value).execute(&pool).await?;
        let token = test_service_token();
        let unauth_sync = post_internal(&pool,"/internal/skins/sync",None,serde_json::json!({}),&random_ip()).await?.status();
        let stale_ack = post_internal(&pool,"/internal/skins/report",Some(&token),serde_json::json!({"uuid":uuid,"value":value,"request_id":"stale"}),&random_ip()).await?.status();
        let ack = post_internal(&pool,"/internal/skins/report",Some(&token),serde_json::json!({"uuid":uuid,"value":value,"request_id":request_id}),&random_ip()).await?.status();
        let found = body_json(send(&pool,"GET",&endpoint,Some(&cookie),None).await?).await?;
        // The plugin reports "nothing observed" whenever an offline Bedrock player is
        // synchronized; that must not erase the last texture it did observe.
        let empty_report = post_internal(&pool,"/internal/skins/report",Some(&token),serde_json::json!({"uuid":uuid,"value":null}),&random_ip()).await?.status();
        let retained = body_json(send(&pool,"GET",&endpoint,Some(&cookie),None).await?).await?;
        let cooldown = skin_multipart(&pool, &cookie, &uuid, true, &png).await?;
        let unlinked = send(&pool,"DELETE",&format!("/api/link/{uuid}"),Some(&cookie),None).await?.status();
        let remaining: i64 = sqlx::query_scalar("SELECT count(*) FROM skin_uploads WHERE uuid=$1").bind(&uuid).fetch_one(&pool).await?;
        Ok::<_, Box<dyn std::error::Error>>((linked,anonymous,stranger,wrong_owner,no_csrf,invalid,accepted,duplicate,unauth_sync,stale_ack,ack,found,empty_report,retained,cooldown,unlinked,remaining))
    }.await;
    delete_user(&pool,&email).await?;
    delete_user(&pool,&other_email).await?;
    sqlx::query("DELETE FROM player_skins WHERE uuid=$1").bind(&uuid).execute(&pool).await?;
    let (linked,anonymous,stranger,wrong_owner,no_csrf,invalid,accepted,duplicate,unauth_sync,stale_ack,ack,found,empty_report,retained,cooldown,unlinked,remaining) = outcome?;
    assert_eq!(linked, StatusCode::OK);
    assert_eq!(anonymous, StatusCode::UNAUTHORIZED);
    assert_eq!(stranger, StatusCode::NOT_FOUND);
    assert_eq!(wrong_owner, StatusCode::NOT_FOUND);
    assert_eq!(no_csrf, StatusCode::BAD_REQUEST);
    assert_eq!(invalid, StatusCode::BAD_REQUEST);
    assert_eq!(accepted, StatusCode::ACCEPTED);
    assert_eq!(duplicate, StatusCode::CONFLICT);
    assert_eq!(unauth_sync, StatusCode::UNAUTHORIZED);
    assert_eq!(stale_ack, StatusCode::CONFLICT);
    assert_eq!(ack, StatusCode::NO_CONTENT);
    assert_eq!(found["upload"]["status"], "saved");
    assert_eq!(found["texture_hash"], "a".repeat(64));
    assert_eq!(empty_report, StatusCode::NO_CONTENT);
    assert_eq!(retained["texture_hash"], "a".repeat(64));
    assert_eq!(cooldown, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(unlinked, StatusCode::NO_CONTENT);
    assert_eq!(remaining,0);
    Ok(())
}

#[tokio::test]
async fn inventory_snapshot_is_replaced_and_owner_only() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let (other_email, other_cookie) = fresh_user(&pool).await?;
    let uuid = test_uuid(&random_ip());
    let endpoint = format!("/api/players/{uuid}/inventory");
    let outcome = async {
        let linked = claim(&pool, &start_code(&pool, &cookie).await?, &uuid, "InvTest").await?;
        let anonymous = send(&pool, "GET", &endpoint, None, None).await?.status();
        let stranger = send(&pool, "GET", &endpoint, Some(&other_cookie), None).await?.status();
        // No snapshot yet: 200 with null slots, never a made-up inventory.
        let (empty_status, empty) = get_inventory(&pool, Some(&cookie), &uuid).await?;
        let empty_cache = empty.headers().get(header::CACHE_CONTROL).cloned();
        let empty_body = body_json(empty).await?;
        let first = post_inventory(&pool, Some(&test_service_token()), inventory_body(&uuid, "InvTest")).await?;
        // A later snapshot replaces the earlier one: the sword is gone.
        let mut second = inventory_body(&uuid, "InvTest");
        second["slots"][0] = serde_json::json!(null);
        second["slots"][9] = serde_json::json!({ "key": "minecraft:cooked_beef", "amount": 14 });
        let second_status = post_inventory(&pool, Some(&test_service_token()), second).await?;
        let (found_status, found_response) = get_inventory(&pool, Some(&cookie), &uuid).await?;
        let found = body_json(found_response).await?;
        let unlinked = send(&pool, "DELETE", &format!("/api/link/{uuid}"), Some(&cookie), None).await?.status();
        // The snapshot outlives the link; once unlinked it is invisible again.
        let after_unlink = get_inventory(&pool, Some(&cookie), &uuid).await?.0;
        Ok::<_, Box<dyn std::error::Error>>((linked, anonymous, stranger, empty_status, empty_cache, empty_body, first, second_status, found_status, found, unlinked, after_unlink))
    }.await;
    delete_user(&pool, &email).await?;
    delete_user(&pool, &other_email).await?;
    delete_player_inventory(&pool, &uuid).await?;
    let (linked, anonymous, stranger, empty_status, empty_cache, empty_body, first, second_status, found_status, found, unlinked, after_unlink) = outcome?;
    assert_eq!(linked, StatusCode::OK);
    assert_eq!(anonymous, StatusCode::UNAUTHORIZED);
    assert_eq!(stranger, StatusCode::NOT_FOUND);
    assert_eq!(empty_status, StatusCode::OK);
    assert_eq!(empty_cache, Some(header::HeaderValue::from_static("no-store")));
    assert!(empty_body["slots"].is_null());
    assert_eq!(first, StatusCode::OK);
    assert_eq!(second_status, StatusCode::OK);
    assert_eq!(found_status, StatusCode::OK);
    assert_eq!(found["username"], "InvTest");
    assert!(found["updated_at"].is_string());
    assert!(found["slots"][0].is_null());
    assert_eq!(found["slots"][9]["key"], "minecraft:cooked_beef");
    assert_eq!(found["slots"][9]["amount"], 14);
    assert!(found["slots"][9]["icon"].is_null());
    assert_eq!(found["slots"][36]["key"], "minecraft:leather_helmet");
    assert_eq!(unlinked, StatusCode::NO_CONTENT);
    assert_eq!(after_unlink, StatusCode::NOT_FOUND);
    Ok(())
}

#[tokio::test]
async fn item_icons_are_cached_once_and_served_with_inventory() -> TestResult {
    let pool = connect().await?;
    let (email, cookie) = fresh_user(&pool).await?;
    let uuid = test_uuid(&random_ip());
    let token = test_service_token();
    let first_key = format!("invtest-{}:a", random_id().to_lowercase());
    let second_key = format!("invtest-{}:b", random_id().to_lowercase());
    let outcome = async {
        let linked = claim(&pool, &start_code(&pool, &cookie).await?, &uuid, "InvTest").await?;
        let body = serde_json::json!({ "items": [
            { "key": first_key, "icon": INVENTORY_ICON_PNG },
            { "key": second_key, "icon": INVENTORY_ICON_PNG }
        ]});
        let missing = post_internal(&pool, "/internal/items/icons", None, body.clone(), &random_ip()).await?.status();
        let bad_key = post_internal(&pool, "/internal/items/icons", Some(&token), serde_json::json!({ "items": [{ "key": "Bad Key", "icon": INVENTORY_ICON_PNG }] }), &random_ip()).await?.status();
        let unqualified = post_internal(&pool, "/internal/items/icons", Some(&token), serde_json::json!({ "items": [{ "key": "stone_sword", "icon": INVENTORY_ICON_PNG }] }), &random_ip()).await?.status();
        let bad_png = post_internal(&pool, "/internal/items/icons", Some(&token), serde_json::json!({ "items": [{ "key": "invtest:notpng", "icon": "bm90LWEtcG5n" }] }), &random_ip()).await?.status();
        let duplicate = post_internal(&pool, "/internal/items/icons", Some(&token), serde_json::json!({ "items": [
            { "key": first_key, "icon": INVENTORY_ICON_PNG },
            { "key": first_key, "icon": INVENTORY_ICON_PNG }
        ]}), &random_ip()).await?.status();
        let accepted = post_internal(&pool, "/internal/items/icons", Some(&token), body, &random_ip()).await?.status();
        // A later, different upload for the same key must not overwrite it.
        let replacement = post_internal(&pool, "/internal/items/icons", Some(&token), serde_json::json!({ "items": [{ "key": first_key, "icon": INVENTORY_ICON_PNG_OTHER }] }), &random_ip()).await?.status();
        let stored: Option<String> = sqlx::query_scalar("SELECT data_url FROM item_icons WHERE key = $1").bind(&first_key).fetch_optional(&pool).await?;
        // The inventory report names the stored keys and the read answers icons.
        let mut snapshot = inventory_body(&uuid, "InvTest");
        snapshot["slots"][0]["key"] = serde_json::json!(first_key);
        snapshot["slots"][36]["key"] = serde_json::json!(second_key);
        let reported = post_inventory(&pool, Some(&token), snapshot).await?;
        let (status, response) = get_inventory(&pool, Some(&cookie), &uuid).await?;
        let found = body_json(response).await?;
        Ok::<_, Box<dyn std::error::Error>>((linked, missing, bad_key, unqualified, bad_png, duplicate, accepted, replacement, stored, reported, status, found))
    }.await;
    delete_user(&pool, &email).await?;
    delete_player_inventory(&pool, &uuid).await?;
    delete_item_icons(&pool, &[first_key.clone(), second_key.clone()]).await?;
    let (linked, missing, bad_key, unqualified, bad_png, duplicate, accepted, replacement, stored, reported, status, found) = outcome?;
    assert_eq!(linked, StatusCode::OK);
    assert_eq!(missing, StatusCode::UNAUTHORIZED);
    assert_eq!(bad_key, StatusCode::BAD_REQUEST);
    assert_eq!(unqualified, StatusCode::BAD_REQUEST);
    assert_eq!(bad_png, StatusCode::BAD_REQUEST);
    assert_eq!(duplicate, StatusCode::BAD_REQUEST);
    assert_eq!(accepted, StatusCode::OK);
    assert_eq!(replacement, StatusCode::OK);
    assert_eq!(stored, Some(format!("data:image/png;base64,{INVENTORY_ICON_PNG}")));
    assert_eq!(reported, StatusCode::OK);
    assert_eq!(status, StatusCode::OK);
    assert_eq!(found["slots"][0]["icon"], format!("data:image/png;base64,{INVENTORY_ICON_PNG}"));
    assert_eq!(found["slots"][36]["icon"], format!("data:image/png;base64,{INVENTORY_ICON_PNG}"));
    Ok(())
}

#[tokio::test]
async fn admin_inventory_inspect_supports_shulkers_bundles_and_enchanted_books() -> TestResult {
    let pool = connect().await?;
    let token = test_service_token();
    let random = random_id();
    let email_admin = format!("insp_cont_admin_{random}@example.com").to_lowercase();
    let login_admin = format!("inspc_{random}").to_lowercase();
    let target_uuid = test_uuid(&random_ip());
    let nested_icon_key = format!("minecraft:test_nested_gem_{}", random.to_lowercase());

    register_request(&pool, "Admin", &login_admin, &email_admin, "password12345").await?;
    sqlx::query("UPDATE users SET is_admin = true WHERE email = $1")
        .bind(&email_admin).execute(&pool).await?;
    let cookie_admin = login_cookie(&pool, &email_admin, "password12345").await?;

    let icon_resp = post_internal(&pool, "/internal/items/icons", Some(&token), serde_json::json!({
        "items": [{ "key": nested_icon_key, "icon": INVENTORY_ICON_PNG }]
    }), &random_ip()).await?;
    assert_eq!(icon_resp.status(), StatusCode::OK);

    let mut slots_41 = vec![serde_json::Value::Null; INVENTORY_SLOT_COUNT];
    // Slot 0: Enchanted Book with stored spells
    slots_41[0] = serde_json::json!({
        "key": "minecraft:enchanted_book",
        "amount": 1,
        "enchantments": { "minecraft:mending": 1, "minecraft:efficiency": 5 }
    });
    // Slot 1: Yellow Bundle with a nested item
    slots_41[1] = serde_json::json!({
        "key": "minecraft:yellow_bundle",
        "amount": 1,
        "contents": [
            { "key": nested_icon_key, "amount": 12 }
        ]
    });

    let mut ec_27 = vec![serde_json::Value::Null; ENDER_CHEST_SLOT_COUNT];
    // Ender chest slot 2: Blue Shulker Box containing an enchanted book (slot 4) and a bundle (slot 10)
    ec_27[2] = serde_json::json!({
        "key": "minecraft:blue_shulker_box",
        "amount": 1,
        "contents": [
            {
                "slot": 4,
                "key": "minecraft:enchanted_book",
                "amount": 1,
                "enchantments": { "minecraft:sharpness": 5 }
            },
            {
                "slot": 10,
                "key": "minecraft:bundle",
                "amount": 1,
                "contents": [
                    { "key": nested_icon_key, "amount": 3 }
                ]
            }
        ]
    });

    let ok_resp = post_internal(&pool, "/internal/inventory/report", Some(&token), serde_json::json!({
        "uuid": target_uuid, "username": "ContainerUser", "slots": slots_41, "ender_chest": ec_27
    }), &random_ip()).await?;
    assert_eq!(ok_resp.status(), StatusCode::OK);

    // Depth > 2 (container -> container -> container -> item) is rejected with 400
    let mut too_deep = vec![serde_json::Value::Null; INVENTORY_SLOT_COUNT];
    too_deep[0] = serde_json::json!({
        "key": "minecraft:shulker_box",
        "amount": 1,
        "contents": [{
            "key": "minecraft:bundle",
            "amount": 1,
            "contents": [{
                "key": "minecraft:bundle",
                "amount": 1,
                "contents": [{ "key": "minecraft:stone", "amount": 1 }]
            }]
        }]
    });
    let deep_resp = post_internal(&pool, "/internal/inventory/report", Some(&token), serde_json::json!({
        "uuid": target_uuid, "username": "ContainerUser", "slots": too_deep
    }), &random_ip()).await?;
    assert_eq!(deep_resp.status(), StatusCode::BAD_REQUEST);

    let inspect_res = send(&pool, "GET", &format!("/api/admin/players/{target_uuid}/inventory"), Some(&cookie_admin), None).await?;
    assert_eq!(inspect_res.status(), StatusCode::OK);
    let inspect_json = body_json(inspect_res).await?;

    assert_eq!(inspect_json["slots"][0]["key"], "minecraft:enchanted_book");
    assert_eq!(inspect_json["slots"][0]["enchantments"]["minecraft:mending"], 1);
    assert_eq!(inspect_json["slots"][1]["contents"][0]["key"], nested_icon_key);
    assert_eq!(inspect_json["slots"][1]["contents"][0]["icon"], format!("data:image/png;base64,{INVENTORY_ICON_PNG}"));

    let ec_shulker = &inspect_json["ender_chest"][2];
    assert_eq!(ec_shulker["key"], "minecraft:blue_shulker_box");
    assert_eq!(ec_shulker["contents"][0]["slot"], 4);
    assert_eq!(ec_shulker["contents"][0]["enchantments"]["minecraft:sharpness"], 5);
    assert_eq!(ec_shulker["contents"][1]["contents"][0]["key"], nested_icon_key);
    assert_eq!(ec_shulker["contents"][1]["contents"][0]["icon"], format!("data:image/png;base64,{INVENTORY_ICON_PNG}"));

    sqlx::query("DELETE FROM player_inventory WHERE uuid = $1").bind(&target_uuid).execute(&pool).await?;
    sqlx::query("DELETE FROM item_icons WHERE key = $1").bind(&nested_icon_key).execute(&pool).await?;
    delete_user(&pool, &email_admin).await?;
    Ok(())
}
