//! Who is online.

use crate::*;

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct AccountPresenceView {
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) status: String, // "in_game", "sleeping", "online_web", "offline"
    pub(crate) status_label: String, // "In Game", "Sleeping in Bed", "Online on Web", "Offline"
    pub(crate) world: Option<String>,
    pub(crate) ping: Option<i32>,
    pub(crate) is_sleeping: bool,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct UserPresenceResponse {
    pub(crate) user_status: String, // "in_game", "sleeping", "online_web", "offline"
    pub(crate) user_status_label: String,
    pub(crate) in_game: bool,
    pub(crate) in_game_account: Option<AccountPresenceView>,
    pub(crate) accounts: Vec<AccountPresenceView>,
}

pub(crate) async fn get_presence(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<UserPresenceResponse>, StatusCode> {
    record_web_presence(user_id).await;

    let linked_rows = sqlx::query(
        "SELECT uuid, username FROM minecraft_accounts WHERE user_id = $1 ORDER BY linked_at ASC"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let admin_state = GLOBAL_ADMIN_STATE.read().await;
    let mut online_map: std::collections::HashMap<String, &AdminOnlinePlayerDto> = std::collections::HashMap::new();
    for p in &admin_state.online_players {
        online_map.insert(p.uuid.to_lowercase(), p);
        online_map.insert(p.username.to_lowercase(), p);
    }

    let mut accounts = Vec::with_capacity(linked_rows.len());
    let mut in_game = false;
    let mut in_game_account: Option<AccountPresenceView> = None;
    let mut has_sleeping = false;

    for row in linked_rows {
        let uuid: String = row.try_get("uuid").map_err(|e| internal_error(e))?;
        let username: String = row.try_get("username").map_err(|e| internal_error(e))?;

        let online_entry = online_map.get(&uuid.to_lowercase()).or_else(|| online_map.get(&username.to_lowercase()));
        let acc = if let Some(p) = online_entry {
            in_game = true;
            let is_sleeping = p.is_sleeping || p.status.as_deref() == Some("sleeping");
            if is_sleeping {
                has_sleeping = true;
            }
            let status = if is_sleeping { "sleeping".to_string() } else { "in_game".to_string() };
            let status_label = if is_sleeping { "Sleeping in Bed".to_string() } else { "In Game".to_string() };
            AccountPresenceView {
                uuid,
                username,
                status,
                status_label,
                world: p.world.clone(),
                ping: p.ping,
                is_sleeping,
            }
        } else {
            AccountPresenceView {
                uuid,
                username,
                status: "offline".to_string(),
                status_label: "Offline".to_string(),
                world: None,
                ping: None,
                is_sleeping: false,
            }
        };

        if (acc.status == "in_game" || acc.status == "sleeping")
            && (in_game_account.is_none() || acc.status == "sleeping")
        {
            in_game_account = Some(acc.clone());
        }
        accounts.push(acc);
    }
    drop(admin_state);

    let (user_status, user_status_label) = if has_sleeping {
        ("sleeping".to_string(), "Sleeping in Bed".to_string())
    } else if in_game {
        ("in_game".to_string(), "In Game".to_string())
    } else {
        ("online_web".to_string(), "Online on Web".to_string())
    };

    Ok(Json(UserPresenceResponse {
        user_status,
        user_status_label,
        in_game,
        in_game_account,
        accounts,
    }))
}

#[derive(serde::Deserialize)]
pub(crate) struct PresenceLookupRequest {
    pub(crate) uuids: Vec<String>,
}

pub(crate) async fn lookup_presence(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<PresenceLookupRequest>,
) -> Result<Json<Vec<AccountPresenceView>>, StatusCode> {
    if input.uuids.len() > 100 {
        return Err(StatusCode::BAD_REQUEST);
    }
    record_web_presence(user_id).await;

    let normalized_uuids: Vec<String> = input.uuids.into_iter().map(|u| u.trim().to_lowercase()).collect();

    let admin_state = GLOBAL_ADMIN_STATE.read().await;
    let mut online_map: std::collections::HashMap<String, &AdminOnlinePlayerDto> = std::collections::HashMap::new();
    // A vanished staff member must look offline here, as in the game's player list.
    for p in admin_state.online_players.iter().filter(|p| !p.is_vanished) {
        online_map.insert(p.uuid.to_lowercase(), p);
        online_map.insert(p.username.to_lowercase(), p);
    }

    let user_links: Vec<(String, String, i64)> = sqlx::query_as::<_, (String, String, i64)>(
        "SELECT uuid, username, user_id FROM minecraft_accounts WHERE uuid = ANY($1)"
    )
    .bind(&normalized_uuids)
    .fetch_all(&pool)
    .await
    .unwrap_or_default();

    let mut link_map: std::collections::HashMap<String, (String, i64)> = std::collections::HashMap::new();
    for (u, name, uid) in user_links {
        link_map.insert(u.to_lowercase(), (name, uid));
    }

    let mut results = Vec::with_capacity(normalized_uuids.len());
    for u in normalized_uuids {
        if let Some(p) = online_map.get(&u.to_lowercase()) {
            let is_sleeping = p.is_sleeping || p.status.as_deref() == Some("sleeping");
            results.push(AccountPresenceView {
                uuid: u,
                username: p.username.clone(),
                status: if is_sleeping { "sleeping".to_string() } else { "in_game".to_string() },
                status_label: if is_sleeping { "Sleeping in Bed".to_string() } else { "In Game".to_string() },
                world: p.world.clone(),
                ping: p.ping,
                is_sleeping,
            });
        } else if let Some((name, uid)) = link_map.get(&u.to_lowercase()) {
            let is_web = is_user_web_online(*uid).await;
            results.push(AccountPresenceView {
                uuid: u,
                username: name.clone(),
                status: if is_web { "online_web".to_string() } else { "offline".to_string() },
                status_label: if is_web { "Online on Web".to_string() } else { "Offline".to_string() },
                world: None,
                ping: None,
                is_sleeping: false,
            });
        } else {
            results.push(AccountPresenceView {
                uuid: u,
                username: String::new(),
                status: "offline".to_string(),
                status_label: "Offline".to_string(),
                world: None,
                ping: None,
                is_sleeping: false,
            });
        }
    }
    drop(admin_state);

    Ok(Json(results))
}
