//! Clans.

use crate::*;

pub(crate) fn is_valid_clan_tag(tag: &str) -> bool {
    let t = tag.trim();
    t.len() >= 2 && t.len() <= 6 && t.chars().all(|c| c.is_ascii_alphanumeric())
}

pub(crate) fn is_valid_clan_name(name: &str) -> bool {
    let t = name.trim();
    t.len() >= 3 && t.len() <= 24 && t.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '_')
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub(crate) struct PublicClanView {
    pub(crate) id: String,
    pub(crate) tag: String,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) leader_uuid: String,
    pub(crate) leader_username: String,
    pub(crate) member_count: i64,
    pub(crate) coins: i64,
    pub(crate) created_at: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub(crate) struct ClanMemberView {
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) role: String,
    pub(crate) joined_at: String,
    pub(crate) is_online: bool,
    #[serde(default)]
    pub(crate) status: String,
    #[serde(default)]
    pub(crate) status_label: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub(crate) struct ClanInviteView {
    pub(crate) id: String,
    pub(crate) clan_id: String,
    pub(crate) clan_tag: String,
    pub(crate) clan_name: String,
    pub(crate) inviter_uuid: String,
    pub(crate) invited_username: String,
    pub(crate) created_at: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub(crate) struct ClanRelationView {
    pub(crate) other_clan_id: String,
    pub(crate) other_clan_tag: String,
    pub(crate) other_clan_name: String,
    pub(crate) status: String,
    pub(crate) created_at: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub(crate) struct ClanTreasuryLogView {
    pub(crate) id: i64,
    pub(crate) player_username: String,
    pub(crate) action: String,
    pub(crate) amount: i64,
    pub(crate) balance_after: i64,
    pub(crate) created_at: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub(crate) struct ClanTerritoryBaseView {
    pub(crate) id: String,
    pub(crate) owner_uuid: String,
    pub(crate) owner_username: String,
    pub(crate) block_index: i32,
    pub(crate) world: String,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) z: i32,
    pub(crate) radius: i32,
    pub(crate) fuel_seconds: i64,
    pub(crate) fuel_tier: i32,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub(crate) struct ClanHomeView {
    pub(crate) world: String,
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) z: f64,
    pub(crate) yaw: f32,
    pub(crate) pitch: f32,
}

#[derive(serde::Serialize)]
pub(crate) struct MyClanResponse {
    pub(crate) in_clan: bool,
    pub(crate) clan: Option<PublicClanView>,
    pub(crate) my_uuid: Option<String>,
    pub(crate) my_role: Option<String>,
    pub(crate) home: Option<ClanHomeView>,
    pub(crate) members: Vec<ClanMemberView>,
    pub(crate) allies: Vec<ClanRelationView>,
    pub(crate) wars: Vec<ClanRelationView>,
    pub(crate) truces: Vec<ClanRelationView>,
    pub(crate) bases: Vec<ClanTerritoryBaseView>,
    pub(crate) treasury_logs: Vec<ClanTreasuryLogView>,
    pub(crate) pending_invites: Vec<ClanInviteView>,
}

pub(crate) async fn list_public_clans(
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<Vec<PublicClanView>>, StatusCode> {
    let rows = sqlx::query(
        "SELECT c.id::text AS id, c.tag, c.name, c.description, c.leader_uuid, c.leader_username,
                (SELECT count(*) FROM clan_members WHERE clan_id = c.id) AS member_count,
                c.coins, c.created_at::text AS created_at
         FROM clans c
         ORDER BY c.coins DESC, c.created_at ASC
         LIMIT 100"
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let clans = rows.into_iter().map(|r| PublicClanView {
        id: r.get("id"),
        tag: r.get("tag"),
        name: r.get("name"),
        description: r.get("description"),
        leader_uuid: r.get("leader_uuid"),
        leader_username: r.get("leader_username"),
        member_count: r.get("member_count"),
        coins: r.get("coins"),
        created_at: r.get("created_at"),
    }).collect();

    Ok(Json(clans))
}

pub(crate) async fn get_my_clan(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<MyClanResponse>, StatusCode> {
    let linked_accounts: Vec<(String, String)> = sqlx::query_as(
        "SELECT uuid, username FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let uuids: Vec<String> = linked_accounts.iter().map(|(u, _)| u.clone()).collect();

    let membership = if !uuids.is_empty() {
        sqlx::query(
            "SELECT cm.clan_id::text AS clan_id, cm.uuid, cm.username, cm.role
             FROM clan_members cm
             WHERE cm.uuid = ANY($1::text[])
             LIMIT 1"
        )
        .bind(&uuids)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?
    } else {
        None
    };

    if let Some(mem) = membership {
        let clan_id_str: String = mem.get("clan_id");
        let my_uuid: String = mem.get("uuid");
        let my_role: String = mem.get("role");

        let clan_row = sqlx::query(
            "SELECT id::text AS id, tag, name, description, leader_uuid, leader_username,
                    (SELECT count(*) FROM clan_members WHERE clan_id = clans.id) AS member_count,
                    coins, home_world, home_x, home_y, home_z, home_yaw, home_pitch, created_at::text AS created_at
             FROM clans WHERE id = $1::uuid"
        )
        .bind(&clan_id_str)
        .fetch_one(&pool)
        .await
        .map_err(|e| internal_error(e))?;

        let clan = PublicClanView {
            id: clan_row.get("id"),
            tag: clan_row.get("tag"),
            name: clan_row.get("name"),
            description: clan_row.get("description"),
            leader_uuid: clan_row.get("leader_uuid"),
            leader_username: clan_row.get("leader_username"),
            member_count: clan_row.get("member_count"),
            coins: clan_row.get("coins"),
            created_at: clan_row.get("created_at"),
        };

        let home: Option<ClanHomeView> = match (
            clan_row.get::<Option<String>, _>("home_world"),
            clan_row.get::<Option<f64>, _>("home_x"),
            clan_row.get::<Option<f64>, _>("home_y"),
            clan_row.get::<Option<f64>, _>("home_z"),
        ) {
            (Some(world), Some(x), Some(y), Some(z)) => Some(ClanHomeView {
                world,
                x,
                y,
                z,
                yaw: clan_row.get::<Option<f32>, _>("home_yaw").unwrap_or(0.0),
                pitch: clan_row.get::<Option<f32>, _>("home_pitch").unwrap_or(0.0),
            }),
            _ => None,
        };

        let member_rows = sqlx::query(
            "SELECT uuid, username, role, joined_at::text AS joined_at
             FROM clan_members
             WHERE clan_id = $1::uuid
             ORDER BY CASE role WHEN 'leader' THEN 1 WHEN 'officer' THEN 2 ELSE 3 END, joined_at ASC"
        )
        .bind(&clan_id_str)
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?;

        let admin_state = GLOBAL_ADMIN_STATE.read().await;
        let mut online_map: std::collections::HashMap<String, (bool, String)> = std::collections::HashMap::new();
        for p in &admin_state.online_players {
            if p.is_vanished {
                continue;
            }
            let is_sleeping = p.is_sleeping || p.status.as_deref() == Some("sleeping");
            let status = if is_sleeping { "sleeping".to_string() } else { "in_game".to_string() };
            online_map.insert(p.uuid.to_lowercase(), (is_sleeping, status));
        }
        drop(admin_state);

        let mut member_uuids = Vec::with_capacity(member_rows.len());
        for mr in &member_rows {
            let u: String = mr.get("uuid");
            member_uuids.push(u);
        }

        let user_links: Vec<(String, i64)> = sqlx::query_as::<_, (String, i64)>(
            "SELECT uuid, user_id FROM minecraft_accounts WHERE uuid = ANY($1)"
        )
        .bind(&member_uuids)
        .fetch_all(&pool)
        .await
        .unwrap_or_default();
        let mut user_link_map: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
        for (u, uid) in user_links {
            user_link_map.insert(u.to_lowercase(), uid);
        }

        let mut members = Vec::with_capacity(member_rows.len());
        for mr in member_rows {
            let u: String = mr.get("uuid");
            let (is_online, status, status_label) = if let Some((is_sleeping, st)) = online_map.get(&u.to_lowercase()) {
                let label = if *is_sleeping { "Sleeping in Bed".to_string() } else { "In Game".to_string() };
                (true, st.clone(), label)
            } else if let Some(uid) = user_link_map.get(&u.to_lowercase()) {
                if is_user_web_online(*uid).await {
                    (true, "online_web".to_string(), "Online on Web".to_string())
                } else {
                    (false, "offline".to_string(), "Offline".to_string())
                }
            } else {
                (false, "offline".to_string(), "Offline".to_string())
            };
            members.push(ClanMemberView {
                is_online,
                uuid: u,
                username: mr.get("username"),
                role: mr.get("role"),
                joined_at: mr.get("joined_at"),
                status,
                status_label,
            });
        }

        let rel_rows = sqlx::query(
            "SELECT cr.status, cr.created_at::text AS created_at,
                    CASE WHEN cr.clan_id_1 = $1::uuid THEN c2.id::text ELSE c1.id::text END AS other_id,
                    CASE WHEN cr.clan_id_1 = $1::uuid THEN c2.tag ELSE c1.tag END AS other_tag,
                    CASE WHEN cr.clan_id_1 = $1::uuid THEN c2.name ELSE c1.name END AS other_name
             FROM clan_relations cr
             JOIN clans c1 ON c1.id = cr.clan_id_1
             JOIN clans c2 ON c2.id = cr.clan_id_2
             WHERE cr.clan_id_1 = $1::uuid OR cr.clan_id_2 = $1::uuid"
        )
        .bind(&clan_id_str)
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?;

        let mut allies = Vec::new();
        let mut wars = Vec::new();
        let mut truces = Vec::new();

        for r in rel_rows {
            let status: String = r.get("status");
            let view = ClanRelationView {
                other_clan_id: r.get("other_id"),
                other_clan_tag: r.get("other_tag"),
                other_clan_name: r.get("other_name"),
                status: status.clone(),
                created_at: r.get("created_at"),
            };
            match status.as_str() {
                "ally" => allies.push(view),
                "war" => wars.push(view),
                "truce" => truces.push(view),
                _ => {}
            }
        }

        let base_rows = sqlx::query(
            "SELECT p.id::text AS id, p.uuid, coalesce(s.username, p.uuid) AS username, p.block_index,
                    p.world, p.x, p.y, p.z, p.radius, p.fuel_seconds, p.fuel_tier
             FROM private_blocks p
             LEFT JOIN player_stats s ON s.uuid = p.uuid
             WHERE p.uuid = ANY($1::text[]) AND p.placed = true
             ORDER BY p.uuid, p.block_index ASC"
        )
        .bind(&member_uuids)
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?;

        let bases = base_rows.into_iter().map(|r| ClanTerritoryBaseView {
            id: r.get("id"),
            owner_uuid: r.get("uuid"),
            owner_username: r.get("username"),
            block_index: r.get("block_index"),
            world: r.get("world"),
            x: r.get("x"),
            y: r.get("y"),
            z: r.get("z"),
            radius: r.get("radius"),
            fuel_seconds: r.get("fuel_seconds"),
            fuel_tier: r.get("fuel_tier"),
        }).collect();

        let log_rows = sqlx::query(
            "SELECT id, player_username, action, amount, balance_after, created_at::text AS created_at
             FROM clan_treasury_log
             WHERE clan_id = $1::uuid
             ORDER BY id DESC LIMIT 25"
        )
        .bind(&clan_id_str)
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?;

        let treasury_logs = log_rows.into_iter().map(|r| ClanTreasuryLogView {
            id: r.get("id"),
            player_username: r.get("player_username"),
            action: r.get("action"),
            amount: r.get("amount"),
            balance_after: r.get("balance_after"),
            created_at: r.get("created_at"),
        }).collect();

        return Ok(Json(MyClanResponse {
            in_clan: true,
            clan: Some(clan),
            my_uuid: Some(my_uuid),
            my_role: Some(my_role),
            home,
            members,
            allies,
            wars,
            truces,
            bases,
            treasury_logs,
            pending_invites: Vec::new(),
        }));
    }

    let invites = if !uuids.is_empty() {
        let inv_rows = sqlx::query(
            "SELECT ci.id::text AS id, ci.clan_id::text AS clan_id, c.tag AS clan_tag, c.name AS clan_name,
                    ci.inviter_uuid, ci.invited_username, ci.created_at::text AS created_at
             FROM clan_invites ci
             JOIN clans c ON c.id = ci.clan_id
             WHERE ci.invited_uuid = ANY($1::text[]) AND ci.expires_at > now()
             ORDER BY ci.created_at DESC"
        )
        .bind(&uuids)
        .fetch_all(&pool)
        .await
        .map_err(|e| internal_error(e))?;

        inv_rows.into_iter().map(|r| ClanInviteView {
            id: r.get("id"),
            clan_id: r.get("clan_id"),
            clan_tag: r.get("clan_tag"),
            clan_name: r.get("clan_name"),
            inviter_uuid: r.get("inviter_uuid"),
            invited_username: r.get("invited_username"),
            created_at: r.get("created_at"),
        }).collect()
    } else {
        Vec::new()
    };

    Ok(Json(MyClanResponse {
        in_clan: false,
        clan: None,
        my_uuid: None,
        my_role: None,
        home: None,
        members: Vec::new(),
        allies: Vec::new(),
        wars: Vec::new(),
        truces: Vec::new(),
        bases: Vec::new(),
        treasury_logs: Vec::new(),
        pending_invites: invites,
    }))
}

#[derive(serde::Deserialize)]
pub(crate) struct CreateClanRequest {
    pub(crate) tag: String,
    pub(crate) name: String,
    pub(crate) description: Option<String>,
}

pub(crate) async fn create_clan(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(body): Json<CreateClanRequest>,
) -> Result<StatusCode, StatusCode> {
    let tag = body.tag.trim().to_uppercase();
    let name = body.name.trim().to_string();
    let description = body.description.unwrap_or_default().trim().to_string();

    if !is_valid_clan_tag(&tag) || !is_valid_clan_name(&name) || description.chars().count() > 500 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let linked_accounts: Vec<(String, String)> = sqlx::query_as(
        "SELECT uuid, username FROM minecraft_accounts WHERE user_id = $1 ORDER BY linked_at ASC"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let (player_uuid, player_username) = match linked_accounts.first() {
        Some(acc) => acc.clone(),
        None => return Err(StatusCode::BAD_REQUEST),
    };
    let all_uuids: Vec<String> = linked_accounts.iter().map(|(u, _)| u.clone()).collect();

    // Ensure none of the user's linked accounts is already in a clan
    let already_in: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM clan_members WHERE uuid = ANY($1::text[]))"
    )
    .bind(&all_uuids)
    .fetch_one(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    if already_in {
        return Err(StatusCode::CONFLICT);
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;

    let clan_id: String = sqlx::query_scalar(
        "INSERT INTO clans (tag, name, description, leader_uuid, leader_username, coins)
         VALUES ($1, $2, $3, $4, $5, 0)
         RETURNING id::text"
    )
    .bind(&tag)
    .bind(&name)
    .bind(&description)
    .bind(&player_uuid)
    .bind(&player_username)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| StatusCode::CONFLICT)?;

    sqlx::query(
        "INSERT INTO clan_members (clan_id, uuid, username, role)
         VALUES ($1::uuid, $2, $3, 'leader')"
    )
    .bind(&clan_id)
    .bind(&player_uuid)
    .bind(&player_username)
    .execute(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(StatusCode::CREATED)
}

#[derive(serde::Deserialize)]
pub(crate) struct InviteClanMemberRequest {
    pub(crate) username: String,
}

pub(crate) async fn invite_clan_member(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(body): Json<InviteClanMemberRequest>,
) -> Result<StatusCode, StatusCode> {
    let target_name = body.username.trim();
    if !is_minecraft_username(target_name) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let caller_member = sqlx::query(
        "SELECT cm.clan_id::text AS clan_id, cm.uuid, cm.role, c.tag
         FROM clan_members cm
         JOIN clans c ON c.id = cm.clan_id
         WHERE cm.uuid = ANY($1::text[])"
    )
    .bind(&linked)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let (clan_id, inviter_uuid, clan_tag) = match caller_member {
        Some(m) => {
            let role: String = m.get("role");
            if role != "leader" && role != "officer" {
                return Err(StatusCode::FORBIDDEN);
            }
            (
                m.get::<String, _>("clan_id"),
                m.get::<String, _>("uuid"),
                m.get::<String, _>("tag"),
            )
        }
        None => return Err(StatusCode::FORBIDDEN),
    };

    // Find target UUID
    let target_uuid: Option<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE lower(username) = lower($1)
         UNION
         SELECT uuid FROM player_stats WHERE lower(username) = lower($1)
         LIMIT 1"
    )
    .bind(target_name)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let target_uuid = match target_uuid {
        Some(u) => u,
        None => return Err(StatusCode::NOT_FOUND),
    };

    // Check if target is already in a clan
    let already_in: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM clan_members WHERE uuid = $1)"
    )
    .bind(&target_uuid)
    .fetch_one(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    if already_in {
        return Err(StatusCode::CONFLICT);
    }

    sqlx::query(
        "INSERT INTO clan_invites (clan_id, inviter_uuid, invited_uuid, invited_username)
         VALUES ($1::uuid, $2, $3, $4)
         ON CONFLICT (clan_id, invited_uuid) DO UPDATE SET created_at = now(), expires_at = now() + interval '1 day'"
    )
    .bind(&clan_id)
    .bind(&inviter_uuid)
    .bind(&target_uuid)
    .bind(target_name)
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    if let Some((target_user_id, target_loc)) =
        resolve_user_id_and_locale_by_uuid(&pool, &target_uuid).await
    {
        let (title, msg) = if target_loc == "en" {
            (
                "Clan invitation received",
                format!("You were invited to join clan [{clan_tag}]."),
            )
        } else {
            (
                "Приглашение в клан",
                format!("Вас пригласили в клан [{clan_tag}]."),
            )
        };
        insert_user_notification(&pool, target_user_id, "clan", title, &msg, Some("clan")).await;
    }

    Ok(StatusCode::OK)
}

pub(crate) async fn accept_clan_invite(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    axum::extract::Path(invite_id): axum::extract::Path<String>,
) -> Result<StatusCode, StatusCode> {
    let invite_id = invite_id.trim().to_lowercase();
    if !is_uuid(&invite_id) {
        return Err(StatusCode::NOT_FOUND);
    }
    let linked: Vec<(String, String)> = sqlx::query_as(
        "SELECT uuid, username FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let uuids: Vec<String> = linked.iter().map(|(u, _)| u.clone()).collect();

    let inv = sqlx::query(
        "SELECT clan_id::text AS clan_id, invited_uuid, invited_username
         FROM clan_invites
         WHERE id = $1::uuid AND invited_uuid = ANY($2::text[]) AND expires_at > now()"
    )
    .bind(&invite_id)
    .bind(&uuids)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let inv = match inv {
        Some(i) => i,
        None => return Err(StatusCode::NOT_FOUND),
    };

    let clan_id: String = inv.get("clan_id");
    let invited_uuid: String = inv.get("invited_uuid");
    let invited_username: String = inv.get("invited_username");

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;

    // Neither the invited account nor any other account owned by this user may already be in a clan.
    let already_in: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM clan_members WHERE uuid = ANY($1::text[]))"
    )
    .bind(&uuids)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    if already_in {
        return Err(StatusCode::CONFLICT);
    }

    sqlx::query(
        "INSERT INTO clan_members (clan_id, uuid, username, role)
         VALUES ($1::uuid, $2, $3, 'member')"
    )
    .bind(&clan_id)
    .bind(&invited_uuid)
    .bind(&invited_username)
    .execute(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    sqlx::query("DELETE FROM clan_invites WHERE id = $1::uuid")
        .bind(&invite_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(StatusCode::OK)
}


pub(crate) async fn decline_clan_invite(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    axum::extract::Path(invite_id): axum::extract::Path<String>,
) -> Result<StatusCode, StatusCode> {
    let invite_id = invite_id.trim().to_lowercase();
    if !is_uuid(&invite_id) {
        return Err(StatusCode::NOT_FOUND);
    }
    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let res = sqlx::query(
        "DELETE FROM clan_invites WHERE id = $1::uuid AND invited_uuid = ANY($2::text[])"
    )
    .bind(&invite_id)
    .bind(&linked)
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    if res.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
pub(crate) struct KickClanMemberRequest {
    pub(crate) uuid: String,
}

pub(crate) async fn kick_clan_member(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(body): Json<KickClanMemberRequest>,
) -> Result<StatusCode, StatusCode> {
    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let caller_mem = sqlx::query(
        "SELECT clan_id::text AS clan_id, role FROM clan_members WHERE uuid = ANY($1::text[])"
    )
    .bind(&linked)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let (clan_id, caller_role) = match caller_mem {
        Some(m) => {
            let r: String = m.get("role");
            if r != "leader" && r != "officer" {
                return Err(StatusCode::FORBIDDEN);
            }
            (m.get::<String, _>("clan_id"), r)
        }
        None => return Err(StatusCode::FORBIDDEN),
    };

    let target_uuid = body.uuid.trim().to_lowercase();
    let target_mem = sqlx::query(
        "SELECT role FROM clan_members WHERE clan_id = $1::uuid AND uuid = $2"
    )
    .bind(&clan_id)
    .bind(&target_uuid)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let target_role: String = match target_mem {
        Some(tm) => tm.get("role"),
        None => return Err(StatusCode::NOT_FOUND),
    };

    if target_role == "leader" {
        return Err(StatusCode::FORBIDDEN);
    }
    if caller_role == "officer" && target_role == "officer" {
        return Err(StatusCode::FORBIDDEN);
    }

    sqlx::query("DELETE FROM clan_members WHERE clan_id = $1::uuid AND uuid = $2")
        .bind(&clan_id)
        .bind(&target_uuid)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;

    Ok(StatusCode::OK)
}

pub(crate) async fn leave_clan(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<StatusCode, StatusCode> {
    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let caller_mem = sqlx::query(
        "SELECT clan_id::text AS clan_id, uuid, role FROM clan_members WHERE uuid = ANY($1::text[])"
    )
    .bind(&linked)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let (clan_id, my_uuid, my_role) = match caller_mem {
        Some(m) => (m.get::<String, _>("clan_id"), m.get::<String, _>("uuid"), m.get::<String, _>("role")),
        None => return Err(StatusCode::BAD_REQUEST),
    };

    if my_role == "leader" {
        let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
        lock_economy(&mut tx).await?;
        let clan_row = sqlx::query("SELECT coins, leader_username FROM clans WHERE id = $1::uuid FOR UPDATE")
            .bind(&clan_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;
        let Some(clan_row) = clan_row else {
            return Err(StatusCode::NOT_FOUND);
        };
        let total_members: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM clan_members WHERE clan_id = $1::uuid"
        )
        .bind(&clan_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

        if total_members > 1 {
            // Leader must transfer leadership or disband
            return Err(StatusCode::CONFLICT);
        } else {
            let treasury: i64 = clan_row.get("coins");
            let leader_username: String = clan_row.get("leader_username");
            if treasury > 0 {
                sqlx::query("INSERT INTO player_stats(uuid, username) VALUES($1, $2) ON CONFLICT (uuid) DO NOTHING")
                    .bind(&my_uuid)
                    .bind(&leader_username)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| internal_error(e))?;
                coin_reason(&mut tx, "clan_disband_refund", &clan_id).await?;
                credit_coins(&mut tx, &my_uuid, treasury).await?;
            }
            // Only member left -> disband clan
            sqlx::query("DELETE FROM clans WHERE id = $1::uuid")
                .bind(&clan_id)
                .execute(&mut *tx)
                .await
                .map_err(|e| internal_error(e))?;
            tx.commit().await.map_err(|e| internal_error(e))?;
            return Ok(StatusCode::OK);
        }
    }

    sqlx::query("DELETE FROM clan_members WHERE clan_id = $1::uuid AND uuid = $2")
        .bind(&clan_id)
        .bind(&my_uuid)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;

    Ok(StatusCode::OK)
}

pub(crate) async fn disband_clan(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<StatusCode, StatusCode> {
    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let caller_mem = sqlx::query(
        "SELECT clan_id::text AS clan_id, role FROM clan_members WHERE uuid = ANY($1::text[])"
    )
    .bind(&linked)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let clan_id = match caller_mem {
        Some(m) => {
            let role: String = m.get("role");
            if role != "leader" {
                return Err(StatusCode::FORBIDDEN);
            }
            m.get::<String, _>("clan_id")
        }
        None => return Err(StatusCode::FORBIDDEN),
    };

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    lock_economy(&mut tx).await?;
    let clan_row = sqlx::query("SELECT coins, leader_uuid, leader_username FROM clans WHERE id = $1::uuid FOR UPDATE")
        .bind(&clan_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    if let Some(clan_row) = clan_row {
        let treasury: i64 = clan_row.get("coins");
        let leader_uuid: String = clan_row.get("leader_uuid");
        let leader_username: String = clan_row.get("leader_username");
        if treasury > 0 {
            sqlx::query("INSERT INTO player_stats(uuid, username) VALUES($1, $2) ON CONFLICT (uuid) DO NOTHING")
                .bind(&leader_uuid)
                .bind(&leader_username)
                .execute(&mut *tx)
                .await
                .map_err(|e| internal_error(e))?;
            coin_reason(&mut tx, "clan_disband_refund", &clan_id).await?;
            credit_coins(&mut tx, &leader_uuid, treasury).await?;
        }
        sqlx::query("DELETE FROM clans WHERE id = $1::uuid")
            .bind(&clan_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;
    }
    tx.commit().await.map_err(|e| internal_error(e))?;

    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
pub(crate) struct PromoteClanMemberRequest {
    pub(crate) uuid: String,
    pub(crate) role: String, // "officer", "member", "leader"
}

pub(crate) async fn promote_clan_member(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(body): Json<PromoteClanMemberRequest>,
) -> Result<StatusCode, StatusCode> {
    if body.role != "officer" && body.role != "member" && body.role != "leader" {
        return Err(StatusCode::BAD_REQUEST);
    }

    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let caller_mem = sqlx::query(
        "SELECT clan_id::text AS clan_id, uuid, role FROM clan_members WHERE uuid = ANY($1::text[])"
    )
    .bind(&linked)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let target_uuid = body.uuid.trim().to_lowercase();
    let (clan_id, caller_uuid) = match caller_mem {
        Some(m) => {
            let r: String = m.get("role");
            if r != "leader" {
                return Err(StatusCode::FORBIDDEN);
            }
            (m.get::<String, _>("clan_id"), m.get::<String, _>("uuid"))
        }
        None => return Err(StatusCode::FORBIDDEN),
    };

    if target_uuid == caller_uuid {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    sqlx::query("SELECT id FROM clans WHERE id = $1::uuid FOR UPDATE")
        .bind(&clan_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    let target_mem = sqlx::query(
        "SELECT username FROM clan_members WHERE clan_id = $1::uuid AND uuid = $2"
    )
    .bind(&clan_id)
    .bind(&target_uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let target_username: String = match target_mem {
        Some(tm) => tm.get("username"),
        None => return Err(StatusCode::NOT_FOUND),
    };

    if body.role == "leader" {
        // Transfer leadership
        sqlx::query("UPDATE clan_members SET role = 'officer' WHERE clan_id = $1::uuid AND uuid = $2")
            .bind(&clan_id)
            .bind(&caller_uuid)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

        sqlx::query("UPDATE clan_members SET role = 'leader' WHERE clan_id = $1::uuid AND uuid = $2")
            .bind(&clan_id)
            .bind(&target_uuid)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;

        sqlx::query("UPDATE clans SET leader_uuid = $2, leader_username = $3 WHERE id = $1::uuid")
            .bind(&clan_id)
            .bind(&target_uuid)
            .bind(&target_username)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;
    } else {
        sqlx::query("UPDATE clan_members SET role = $3 WHERE clan_id = $1::uuid AND uuid = $2")
            .bind(&clan_id)
            .bind(&target_uuid)
            .bind(&body.role)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal_error(e))?;
    }

    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(StatusCode::OK)
}


#[derive(serde::Deserialize)]
pub(crate) struct ClanBankAmountRequest {
    pub(crate) amount: i64,
}

pub(crate) async fn clan_bank_deposit(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(body): Json<ClanBankAmountRequest>,
) -> Result<StatusCode, StatusCode> {
    if body.amount <= 0 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let linked: Vec<(String, String)> = sqlx::query_as(
        "SELECT uuid, username FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let uuids: Vec<String> = linked.iter().map(|(u, _)| u.clone()).collect();

    let caller_mem = sqlx::query(
        "SELECT clan_id::text AS clan_id, uuid, username FROM clan_members WHERE uuid = ANY($1::text[])"
    )
    .bind(&uuids)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let (clan_id, player_uuid, player_username) = match caller_mem {
        Some(m) => (m.get::<String, _>("clan_id"), m.get::<String, _>("uuid"), m.get::<String, _>("username")),
        None => return Err(StatusCode::FORBIDDEN),
    };

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    lock_economy(&mut tx).await?;
    grant_starter(&mut tx, &player_uuid, &player_username).await?;

    coin_reason(&mut tx, "clan_deposit", &clan_id).await?;
    // Deduct coins from player
    let new_player_balance: Option<i64> = sqlx::query_scalar(
        "UPDATE player_stats SET coins = coins - $2 WHERE uuid = $1 AND coins >= $2 RETURNING coins"
    )
    .bind(&player_uuid)
    .bind(body.amount)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    if new_player_balance.is_none() {
        return Err(StatusCode::PAYMENT_REQUIRED);
    }

    // Add coins to clan treasury
    let new_clan_balance: i64 = sqlx::query_scalar(
        "UPDATE clans SET coins = coins + $2, updated_at = now() WHERE id = $1::uuid RETURNING coins"
    )
    .bind(&clan_id)
    .bind(body.amount)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    // Log to treasury history
    sqlx::query(
        "INSERT INTO clan_treasury_log (clan_id, player_uuid, player_username, action, amount, balance_after)
         VALUES ($1::uuid, $2, $3, 'deposit', $4, $5)"
    )
    .bind(&clan_id)
    .bind(&player_uuid)
    .bind(&player_username)
    .bind(body.amount)
    .bind(new_clan_balance)
    .execute(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(StatusCode::OK)
}


pub(crate) async fn clan_bank_withdraw(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(body): Json<ClanBankAmountRequest>,
) -> Result<StatusCode, StatusCode> {
    if body.amount <= 0 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let linked: Vec<(String, String)> = sqlx::query_as(
        "SELECT uuid, username FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let uuids: Vec<String> = linked.iter().map(|(u, _)| u.clone()).collect();

    let caller_mem = sqlx::query(
        "SELECT clan_id::text AS clan_id, uuid, username, role FROM clan_members WHERE uuid = ANY($1::text[])"
    )
    .bind(&uuids)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let (clan_id, player_uuid, player_username) = match caller_mem {
        Some(m) => {
            let r: String = m.get("role");
            if r != "leader" && r != "officer" {
                return Err(StatusCode::FORBIDDEN);
            }
            (m.get::<String, _>("clan_id"), m.get::<String, _>("uuid"), m.get::<String, _>("username"))
        }
        None => return Err(StatusCode::FORBIDDEN),
    };

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    lock_economy(&mut tx).await?;
    grant_starter(&mut tx, &player_uuid, &player_username).await?;

    // Deduct from clan treasury
    let new_clan_balance: Option<i64> = sqlx::query_scalar(
        "UPDATE clans SET coins = coins - $2, updated_at = now() WHERE id = $1::uuid AND coins >= $2 RETURNING coins"
    )
    .bind(&clan_id)
    .bind(body.amount)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let new_clan_balance = match new_clan_balance {
        Some(b) => b,
        None => return Err(StatusCode::PAYMENT_REQUIRED),
    };

    // Add to player coins
    coin_reason(&mut tx, "clan_withdraw", &clan_id).await?;
    credit_coins(&mut tx, &player_uuid, body.amount).await?;

    // Log to treasury history
    sqlx::query(
        "INSERT INTO clan_treasury_log (clan_id, player_uuid, player_username, action, amount, balance_after)
         VALUES ($1::uuid, $2, $3, 'withdraw', $4, $5)"
    )
    .bind(&clan_id)
    .bind(&player_uuid)
    .bind(&player_username)
    .bind(body.amount)
    .bind(new_clan_balance)
    .execute(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(StatusCode::OK)
}
