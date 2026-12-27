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
    #[serde(default = "default_clan_level")]
    pub(crate) level: i32,
    #[serde(default)]
    pub(crate) xp: i64,
    #[serde(default = "default_clan_tag_color")]
    pub(crate) tag_color: String,
    #[serde(default)]
    pub(crate) announcement: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) avatar_url: Option<String>,
    #[serde(default)]
    pub(crate) max_members: i64,
    #[serde(default)]
    pub(crate) home_cooldown_secs: i64,
    #[serde(default)]
    pub(crate) max_homes: i64,
    #[serde(default)]
    pub(crate) market_fee_discount_pct: i64,
    #[serde(default)]
    pub(crate) quest_bonus_pct: i64,
    #[serde(default)]
    pub(crate) next_level_xp: Option<i64>,
    #[serde(default)]
    pub(crate) next_level_cost: Option<i64>,
    #[serde(default)]
    pub(crate) friendly_fire: bool,
    #[serde(default)]
    pub(crate) war_kills: i32,
    #[serde(default)]
    pub(crate) war_deaths: i32,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub(crate) struct ClanWarRequestView {
    pub(crate) id: String,
    pub(crate) direction: String, // "incoming" | "outgoing"
    pub(crate) other_clan_id: String,
    pub(crate) other_clan_tag: String,
    pub(crate) other_clan_name: String,
    pub(crate) created_at: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub(crate) struct ClanWarKillView {
    pub(crate) id: i64,
    pub(crate) killer_clan_tag: String,
    pub(crate) victim_clan_tag: String,
    pub(crate) killer_username: String,
    pub(crate) victim_username: String,
    pub(crate) created_at: String,
}

fn default_clan_level() -> i32 { 1 }
fn default_clan_tag_color() -> String { "default".to_string() }

#[derive(Clone, Copy, Debug)]
pub(crate) struct ClanLevelSpec {
    pub(crate) level: i32,
    pub(crate) xp_required: i64,
    pub(crate) upgrade_cost: i64,
    pub(crate) max_members: i64,
    pub(crate) home_cooldown_secs: i64,
    pub(crate) max_homes: i64,
    pub(crate) market_fee_discount_pct: i64,
    pub(crate) quest_bonus_pct: i64,
}

pub(crate) const CLAN_LEVELS: [ClanLevelSpec; 5] = [
    ClanLevelSpec { level: 1, xp_required: 0,     upgrade_cost: 0,      max_members: 5,  home_cooldown_secs: 60, max_homes: 1, market_fee_discount_pct: 0,  quest_bonus_pct: 0  },
    ClanLevelSpec { level: 2, xp_required: 500,   upgrade_cost: 5_000,  max_members: 8,  home_cooldown_secs: 45, max_homes: 1, market_fee_discount_pct: 10, quest_bonus_pct: 5  },
    ClanLevelSpec { level: 3, xp_required: 1_500, upgrade_cost: 15_000, max_members: 12, home_cooldown_secs: 30, max_homes: 2, market_fee_discount_pct: 15, quest_bonus_pct: 10 },
    ClanLevelSpec { level: 4, xp_required: 3_500, upgrade_cost: 40_000, max_members: 16, home_cooldown_secs: 20, max_homes: 2, market_fee_discount_pct: 20, quest_bonus_pct: 15 },
    ClanLevelSpec { level: 5, xp_required: 7_000, upgrade_cost: 80_000, max_members: 24, home_cooldown_secs: 10, max_homes: 3, market_fee_discount_pct: 25, quest_bonus_pct: 20 },
];

pub(crate) fn clan_level_spec(level: i32) -> ClanLevelSpec {
    let idx = (level.clamp(1, 5) - 1) as usize;
    CLAN_LEVELS[idx]
}

pub(crate) fn next_clan_level_spec(level: i32) -> Option<ClanLevelSpec> {
    if level < 1 || level >= 5 {
        None
    } else {
        Some(CLAN_LEVELS[level as usize])
    }
}

pub(crate) fn is_valid_clan_tag_color_for_level(color: &str, level: i32) -> bool {
    match color {
        "default" => true,
        "aqua" | "green" | "gold" | "blue" => level >= 2,
        "rose" | "purple" | "amber" => level >= 3,
        "grad_oasis" | "grad_sunset" | "grad_emerald" => level >= 4,
        "grad_aurora" | "grad_gold" => level >= 5,
        _ => false,
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub(crate) struct ClanQuestView {
    pub(crate) id: String,
    pub(crate) period_key: String,
    pub(crate) kind: String,
    pub(crate) title_en: String,
    pub(crate) title_ru: String,
    pub(crate) target: i64,
    pub(crate) progress: i64,
    pub(crate) xp_reward: i64,
    pub(crate) coin_reward: i64,
    pub(crate) status: String,
    pub(crate) completed_at: Option<String>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) avatar_url: Option<String>,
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
    #[serde(default)]
    pub(crate) quests: Vec<ClanQuestView>,
    #[serde(default)]
    pub(crate) war_requests: Vec<ClanWarRequestView>,
    #[serde(default)]
    pub(crate) war_kills_log: Vec<ClanWarKillView>,
}

pub(crate) async fn list_public_clans(
    State(pool): State<sqlx::PgPool>,
) -> Result<Json<Vec<PublicClanView>>, StatusCode> {
    let rows = sqlx::query(
        "SELECT c.id::text AS id, c.tag, c.name, c.description, c.leader_uuid, c.leader_username,
                (SELECT count(*) FROM clan_members WHERE clan_id = c.id) AS member_count,
                c.coins, c.created_at::text AS created_at,
                c.level, c.xp, c.tag_color, c.announcement, c.avatar_data_url,
                c.friendly_fire, c.war_kills, c.war_deaths
         FROM clans c
         ORDER BY c.level DESC, c.xp DESC, c.coins DESC, c.created_at ASC
         LIMIT 100"
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let clans = rows.into_iter().map(|r| {
        let level: i32 = r.get("level");
        let spec = clan_level_spec(level);
        let next = next_clan_level_spec(level);
        PublicClanView {
            id: r.get("id"),
            tag: r.get("tag"),
            name: r.get("name"),
            description: r.get("description"),
            leader_uuid: r.get("leader_uuid"),
            leader_username: r.get("leader_username"),
            member_count: r.get("member_count"),
            coins: r.get("coins"),
            created_at: r.get("created_at"),
            level,
            xp: r.get("xp"),
            tag_color: r.get("tag_color"),
            announcement: r.get("announcement"),
            avatar_url: r.get("avatar_data_url"),
            max_members: spec.max_members,
            home_cooldown_secs: spec.home_cooldown_secs,
            max_homes: spec.max_homes,
            market_fee_discount_pct: spec.market_fee_discount_pct,
            quest_bonus_pct: spec.quest_bonus_pct,
            next_level_xp: next.map(|n| n.xp_required),
            next_level_cost: next.map(|n| n.upgrade_cost),
            friendly_fire: r.get("friendly_fire"),
            war_kills: r.get("war_kills"),
            war_deaths: r.get("war_deaths"),
        }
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
                    coins, home_world, home_x, home_y, home_z, home_yaw, home_pitch, created_at::text AS created_at,
                    level, xp, tag_color, announcement, avatar_data_url,
                    friendly_fire, war_kills, war_deaths
             FROM clans WHERE id = $1::uuid"
        )
        .bind(&clan_id_str)
        .fetch_one(&pool)
        .await
        .map_err(|e| internal_error(e))?;

        let quests = sync_clan_xp_and_quests(&pool, &clan_id_str).await.unwrap_or_default();
        // Refresh xp/coins after syncing quests/activity.
        let (synced_level, synced_xp, synced_coins): (i32, i64, i64) = sqlx::query_as(
            "SELECT level, xp, coins FROM clans WHERE id = $1::uuid"
        )
        .bind(&clan_id_str)
        .fetch_one(&pool)
        .await
        .unwrap_or((clan_row.get("level"), clan_row.get("xp"), clan_row.get("coins")));
        let spec = clan_level_spec(synced_level);
        let next = next_clan_level_spec(synced_level);

        let clan = PublicClanView {
            id: clan_row.get("id"),
            tag: clan_row.get("tag"),
            name: clan_row.get("name"),
            description: clan_row.get("description"),
            leader_uuid: clan_row.get("leader_uuid"),
            leader_username: clan_row.get("leader_username"),
            member_count: clan_row.get("member_count"),
            coins: synced_coins,
            created_at: clan_row.get("created_at"),
            level: synced_level,
            xp: synced_xp,
            tag_color: clan_row.get("tag_color"),
            announcement: clan_row.get("announcement"),
            avatar_url: clan_row.get("avatar_data_url"),
            max_members: spec.max_members,
            home_cooldown_secs: spec.home_cooldown_secs,
            max_homes: spec.max_homes,
            market_fee_discount_pct: spec.market_fee_discount_pct,
            quest_bonus_pct: spec.quest_bonus_pct,
            next_level_xp: next.map(|n| n.xp_required),
            next_level_cost: next.map(|n| n.upgrade_cost),
            friendly_fire: clan_row.get("friendly_fire"),
            war_kills: clan_row.get("war_kills"),
            war_deaths: clan_row.get("war_deaths"),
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

        let user_links: Vec<(String, i64, Option<String>)> = sqlx::query_as::<_, (String, i64, Option<String>)>(
            "SELECT ma.uuid, ma.user_id, u.avatar_data_url
             FROM minecraft_accounts ma
             JOIN users u ON u.id = ma.user_id
             WHERE ma.uuid = ANY($1)"
        )
        .bind(&member_uuids)
        .fetch_all(&pool)
        .await
        .unwrap_or_default();
        let mut user_link_map: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
        let mut avatar_map: std::collections::HashMap<String, String> = std::collections::HashMap::new();
        for (u, uid, av) in user_links {
            let key = u.to_lowercase();
            user_link_map.insert(key.clone(), uid);
            if let Some(url) = av {
                avatar_map.insert(key, url);
            }
        }

        let mut members = Vec::with_capacity(member_rows.len());
        for mr in member_rows {
            let u: String = mr.get("uuid");
            let u_lower = u.to_lowercase();
            let (is_online, status, status_label) = if let Some((is_sleeping, st)) = online_map.get(&u_lower) {
                let label = if *is_sleeping { "Sleeping in Bed".to_string() } else { "In Game".to_string() };
                (true, st.clone(), label)
            } else if let Some(uid) = user_link_map.get(&u_lower) {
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
                avatar_url: avatar_map.get(&u_lower).cloned(),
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

        let wr_rows = sqlx::query(
            "SELECT wr.id::text AS id,
                    CASE WHEN wr.target_clan_id = $1::uuid THEN 'incoming' ELSE 'outgoing' END AS direction,
                    CASE WHEN wr.target_clan_id = $1::uuid THEN wr.challenger_clan_id::text ELSE wr.target_clan_id::text END AS other_clan_id,
                    c.tag AS other_clan_tag, c.name AS other_clan_name, wr.created_at::text AS created_at
             FROM clan_war_requests wr
             JOIN clans c ON c.id = CASE WHEN wr.target_clan_id = $1::uuid THEN wr.challenger_clan_id ELSE wr.target_clan_id END
             WHERE (wr.target_clan_id = $1::uuid OR wr.challenger_clan_id = $1::uuid) AND wr.status = 'pending'
             ORDER BY wr.created_at DESC"
        )
        .bind(&clan_id_str)
        .fetch_all(&pool)
        .await
        .unwrap_or_default();
        let war_requests = wr_rows.into_iter().map(|r| ClanWarRequestView {
            id: r.get("id"),
            direction: r.get("direction"),
            other_clan_id: r.get("other_clan_id"),
            other_clan_tag: r.get("other_clan_tag"),
            other_clan_name: r.get("other_clan_name"),
            created_at: r.get("created_at"),
        }).collect();

        let wk_rows = sqlx::query(
            "SELECT wk.id, kc.tag AS killer_clan_tag, vc.tag AS victim_clan_tag,
                    wk.killer_username, wk.victim_username, wk.created_at::text AS created_at
             FROM clan_war_kills wk
             JOIN clans kc ON kc.id = wk.killer_clan_id
             JOIN clans vc ON vc.id = wk.victim_clan_id
             WHERE wk.killer_clan_id = $1::uuid OR wk.victim_clan_id = $1::uuid
             ORDER BY wk.id DESC LIMIT 25"
        )
        .bind(&clan_id_str)
        .fetch_all(&pool)
        .await
        .unwrap_or_default();
        let war_kills_log = wk_rows.into_iter().map(|r| ClanWarKillView {
            id: r.get("id"),
            killer_clan_tag: r.get("killer_clan_tag"),
            victim_clan_tag: r.get("victim_clan_tag"),
            killer_username: r.get("killer_username"),
            victim_username: r.get("victim_username"),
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
            quests,
            war_requests,
            war_kills_log,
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
        quests: Vec::new(),
        war_requests: Vec::new(),
        war_kills_log: Vec::new(),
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

    // Enforce level-based member cap before inserting.
    let (level, member_count): (i32, i64) = sqlx::query_as(
        "SELECT c.level, (SELECT count(*) FROM clan_members WHERE clan_id = c.id)::BIGINT
         FROM clans c WHERE c.id = $1::uuid FOR UPDATE"
    )
    .bind(&clan_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    if member_count >= clan_level_spec(level).max_members {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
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



// --- Phase 1: Clan Levels, Hybrid XP, Weekly Quests, Settings & Avatar -------

async fn sync_clan_xp_and_quests(
    pool: &sqlx::PgPool,
    clan_id: &str,
) -> Result<Vec<ClanQuestView>, StatusCode> {
    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;

    let (blocks, mobs, playtime, fish): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT COALESCE(SUM(ps.blocks_broken + ps.blocks_placed), 0)::BIGINT,
                COALESCE(SUM(ps.mobs_killed), 0)::BIGINT,
                COALESCE(SUM(ps.play_seconds), 0)::BIGINT,
                COALESCE(SUM(ps.fish_caught), 0)::BIGINT
         FROM clan_members cm
         LEFT JOIN player_stats ps ON ps.uuid = cm.uuid
         WHERE cm.clan_id = $1::uuid"
    )
    .bind(clan_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let raw_activity_xp = blocks / 100 + mobs / 10 + playtime / 600 + fish / 3;
    let prev_snapshot: i64 = sqlx::query_scalar(
        "SELECT activity_xp_snapshot FROM clans WHERE id = $1::uuid FOR UPDATE"
    )
    .bind(clan_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    if raw_activity_xp > prev_snapshot {
        let delta = raw_activity_xp - prev_snapshot;
        sqlx::query(
            "UPDATE clans SET xp = xp + $1, activity_xp_snapshot = $2, updated_at = now()
             WHERE id = $3::uuid"
        )
        .bind(delta)
        .bind(raw_activity_xp)
        .bind(clan_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    }

    let period_key: String = sqlx::query_scalar("SELECT to_char(now(), 'IYYY-\"W\"IW')")
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    let defs: [(&str, &str, &str, i64, i64, i64, i64); 4] = [
        ("blocks", "Build & Mine", "Стройка и добыча", 1_000, blocks, 250, 500),
        ("mobs", "Monster Patrol", "Охота на мобов", 150, mobs, 250, 500),
        ("playtime", "Active Squad", "Время в игре", 10_800, playtime, 200, 400),
        ("fish", "Fishing Trip", "Совместная рыбалка", 30, fish, 150, 300),
    ];

    for (kind, title_en, title_ru, target, current_total, xp_reward, coin_reward) in defs {
        sqlx::query(
            "INSERT INTO clan_quests (clan_id, period_key, kind, title_en, title_ru, target, baseline, progress, xp_reward, coin_reward)
             VALUES ($1::uuid, $2, $3, $4, $5, $6, $7, 0, $8, $9)
             ON CONFLICT (clan_id, period_key, kind) DO NOTHING"
        )
        .bind(clan_id)
        .bind(&period_key)
        .bind(kind)
        .bind(title_en)
        .bind(title_ru)
        .bind(target)
        .bind(current_total)
        .bind(xp_reward)
        .bind(coin_reward)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

        let row: (String, i64, i64, String, i64, i64) = sqlx::query_as(
            "SELECT id::text, baseline, target, status, xp_reward, coin_reward
             FROM clan_quests
             WHERE clan_id = $1::uuid AND period_key = $2 AND kind = $3
             FOR UPDATE"
        )
        .bind(clan_id)
        .bind(&period_key)
        .bind(kind)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

        let (qid, baseline, qtarget, qstatus, qxp, qcoins) = row;
        if qstatus == "active" {
            let progress = (current_total - baseline).clamp(0, qtarget);
            if progress >= qtarget {
                sqlx::query(
                    "UPDATE clan_quests SET progress = $1, status = 'completed', completed_at = now() WHERE id = $2::uuid"
                )
                .bind(qtarget)
                .bind(&qid)
                .execute(&mut *tx)
                .await
                .map_err(|e| internal_error(e))?;

                let new_balance: i64 = sqlx::query_scalar(
                    "UPDATE clans SET xp = xp + $1, coins = coins + $2, updated_at = now()
                     WHERE id = $3::uuid RETURNING coins"
                )
                .bind(qxp)
                .bind(qcoins)
                .bind(clan_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(|e| internal_error(e))?;

                if qcoins > 0 {
                    sqlx::query(
                        "INSERT INTO clan_treasury_log (clan_id, player_uuid, player_username, action, amount, balance_after)
                         VALUES ($1::uuid, 'system', 'Clan Quest', 'quest_reward', $2, $3)"
                    )
                    .bind(clan_id)
                    .bind(qcoins)
                    .bind(new_balance)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| internal_error(e))?;
                }
            } else {
                sqlx::query("UPDATE clan_quests SET progress = $1 WHERE id = $2::uuid")
                    .bind(progress)
                    .bind(&qid)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| internal_error(e))?;
            }
        }
    }

    let qrows = sqlx::query(
        "SELECT id::text AS id, period_key, kind, title_en, title_ru, target, progress,
                xp_reward, coin_reward, status, completed_at::text AS completed_at
         FROM clan_quests
         WHERE clan_id = $1::uuid AND period_key = $2
         ORDER BY CASE kind WHEN 'blocks' THEN 1 WHEN 'mobs' THEN 2 WHEN 'playtime' THEN 3 ELSE 4 END"
    )
    .bind(clan_id)
    .bind(&period_key)
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    tx.commit().await.map_err(|e| internal_error(e))?;

    Ok(qrows.into_iter().map(|r| ClanQuestView {
        id: r.get("id"),
        period_key: r.get("period_key"),
        kind: r.get("kind"),
        title_en: r.get("title_en"),
        title_ru: r.get("title_ru"),
        target: r.get("target"),
        progress: r.get("progress"),
        xp_reward: r.get("xp_reward"),
        coin_reward: r.get("coin_reward"),
        status: r.get("status"),
        completed_at: r.get("completed_at"),
    }).collect())
}

pub(crate) async fn upgrade_clan_level(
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
    if linked.is_empty() {
        return Err(StatusCode::FORBIDDEN);
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let caller: Option<(String, String, String, String)> = sqlx::query_as(
        "SELECT clan_id::text, uuid, username, role FROM clan_members WHERE uuid = ANY($1::text[]) LIMIT 1"
    )
    .bind(&linked)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let (clan_id, caller_uuid, caller_name, role) = caller.ok_or(StatusCode::FORBIDDEN)?;
    if role != "leader" && role != "officer" {
        return Err(StatusCode::FORBIDDEN);
    }

    let (level, xp, coins): (i32, i64, i64) = sqlx::query_as(
        "SELECT level, xp, coins FROM clans WHERE id = $1::uuid FOR UPDATE"
    )
    .bind(&clan_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let next = next_clan_level_spec(level).ok_or(StatusCode::CONFLICT)?;
    if xp < next.xp_required {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    if coins < next.upgrade_cost {
        return Err(StatusCode::PAYMENT_REQUIRED);
    }

    let new_balance = coins - next.upgrade_cost;
    sqlx::query(
        "UPDATE clans SET level = $1, coins = $2, updated_at = now() WHERE id = $3::uuid"
    )
    .bind(next.level)
    .bind(new_balance)
    .bind(&clan_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    sqlx::query(
        "INSERT INTO clan_treasury_log (clan_id, player_uuid, player_username, action, amount, balance_after)
         VALUES ($1::uuid, $2, $3, 'upgrade', $4, $5)"
    )
    .bind(&clan_id)
    .bind(&caller_uuid)
    .bind(&caller_name)
    .bind(next.upgrade_cost)
    .bind(new_balance)
    .execute(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(StatusCode::OK)
}



#[derive(serde::Deserialize)]
pub(crate) struct UpdateClanSettingsRequest {
    pub(crate) description: Option<String>,
    pub(crate) announcement: Option<String>,
    pub(crate) tag_color: Option<String>,
    pub(crate) friendly_fire: Option<bool>,
}

pub(crate) async fn update_clan_settings(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(body): Json<UpdateClanSettingsRequest>,
) -> Result<StatusCode, StatusCode> {
    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    if linked.is_empty() {
        return Err(StatusCode::FORBIDDEN);
    }

    let caller: Option<(String, String)> = sqlx::query_as(
        "SELECT clan_id::text, role FROM clan_members WHERE uuid = ANY($1::text[]) LIMIT 1"
    )
    .bind(&linked)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let (clan_id, role) = caller.ok_or(StatusCode::FORBIDDEN)?;
    if role != "leader" && role != "officer" {
        return Err(StatusCode::FORBIDDEN);
    }

    let (level, cur_desc, cur_ann, cur_color, cur_ff): (i32, String, String, String, bool) = sqlx::query_as(
        "SELECT level, description, announcement, tag_color, friendly_fire FROM clans WHERE id = $1::uuid"
    )
    .bind(&clan_id)
    .fetch_one(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let next_desc = body.description.as_deref().map(str::trim).unwrap_or(&cur_desc);
    if next_desc.chars().count() > 280 || next_desc.chars().any(|c| (c.is_control() && c != '\n') || c == '§') {
        return Err(StatusCode::BAD_REQUEST);
    }
    let next_ann = body.announcement.as_deref().map(str::trim).unwrap_or(&cur_ann);
    if next_ann.chars().count() > 280 || next_ann.chars().any(|c| (c.is_control() && c != '\n') || c == '§') {
        return Err(StatusCode::BAD_REQUEST);
    }
    if next_ann != cur_ann && level < 2 && !next_ann.is_empty() {
        return Err(StatusCode::FORBIDDEN);
    }
    let next_color = body.tag_color.as_deref().map(str::trim).unwrap_or(&cur_color);
    if !is_valid_clan_tag_color_for_level(next_color, level) {
        return Err(StatusCode::FORBIDDEN);
    }

    let next_ff = body.friendly_fire.unwrap_or(cur_ff);

    sqlx::query(
        "UPDATE clans SET description = $1, announcement = $2, tag_color = $3, friendly_fire = $4, updated_at = now()
         WHERE id = $5::uuid"
    )
    .bind(next_desc)
    .bind(next_ann)
    .bind(next_color)
    .bind(next_ff)
    .bind(&clan_id)
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    Ok(StatusCode::OK)
}

pub(crate) async fn update_clan_avatar(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(body): Json<AvatarUpdateInput>,
) -> Result<StatusCode, StatusCode> {
    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    if linked.is_empty() {
        return Err(StatusCode::FORBIDDEN);
    }
    let caller: Option<(String, String)> = sqlx::query_as(
        "SELECT clan_id::text, role FROM clan_members WHERE uuid = ANY($1::text[]) LIMIT 1"
    )
    .bind(&linked)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let (clan_id, role) = caller.ok_or(StatusCode::FORBIDDEN)?;
    if role != "leader" && role != "officer" {
        return Err(StatusCode::FORBIDDEN);
    }
    let level: i32 = sqlx::query_scalar("SELECT level FROM clans WHERE id = $1::uuid")
        .bind(&clan_id)
        .fetch_one(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    if level < 3 {
        return Err(StatusCode::FORBIDDEN);
    }
    let data_url = validate_avatar_data_url(&body.data_url)?;
    sqlx::query("UPDATE clans SET avatar_data_url = $1, updated_at = now() WHERE id = $2::uuid")
        .bind(data_url)
        .bind(&clan_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    Ok(StatusCode::OK)
}

pub(crate) async fn delete_clan_avatar(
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
    if linked.is_empty() {
        return Err(StatusCode::FORBIDDEN);
    }
    let caller: Option<(String, String)> = sqlx::query_as(
        "SELECT clan_id::text, role FROM clan_members WHERE uuid = ANY($1::text[]) LIMIT 1"
    )
    .bind(&linked)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let (clan_id, role) = caller.ok_or(StatusCode::FORBIDDEN)?;
    if role != "leader" && role != "officer" {
        return Err(StatusCode::FORBIDDEN);
    }
    sqlx::query("UPDATE clans SET avatar_data_url = NULL, updated_at = now() WHERE id = $1::uuid")
        .bind(&clan_id)
        .execute(&pool)
        .await
        .map_err(|e| internal_error(e))?;
    Ok(StatusCode::NO_CONTENT)
}

// --- Phase 2: Mutual War Requests & War Kill Log -----------------------------

pub(crate) async fn accept_clan_war_request(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(request_id): Path<String>,
) -> Result<StatusCode, StatusCode> {
    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let caller: Option<(String, String)> = sqlx::query_as(
        "SELECT clan_id::text, role FROM clan_members WHERE uuid = ANY($1::text[]) LIMIT 1"
    )
    .bind(&linked)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let (my_clan_id, role) = caller.ok_or(StatusCode::FORBIDDEN)?;
    if role != "leader" && role != "officer" {
        return Err(StatusCode::FORBIDDEN);
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let req: Option<(String, String)> = sqlx::query_as(
        "SELECT challenger_clan_id::text, target_clan_id::text
         FROM clan_war_requests
         WHERE id = $1::uuid AND status = 'pending' FOR UPDATE"
    )
    .bind(&request_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    let (challenger_id, target_id) = req.ok_or(StatusCode::NOT_FOUND)?;
    if target_id != my_clan_id {
        return Err(StatusCode::FORBIDDEN);
    }

    let (c1, c2) = if challenger_id < target_id {
        (&challenger_id, &target_id)
    } else {
        (&target_id, &challenger_id)
    };
    sqlx::query("UPDATE clan_war_requests SET status = 'accepted' WHERE id = $1::uuid")
        .bind(&request_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    sqlx::query(
        "INSERT INTO clan_relations (clan_id_1, clan_id_2, status, initiated_by)
         VALUES ($1::uuid, $2::uuid, 'war', $3::uuid)
         ON CONFLICT (clan_id_1, clan_id_2) DO UPDATE SET status = 'war', initiated_by = EXCLUDED.initiated_by"
    )
    .bind(c1)
    .bind(c2)
    .bind(&challenger_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(StatusCode::OK)
}



pub(crate) async fn decline_clan_war_request(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Path(request_id): Path<String>,
) -> Result<StatusCode, StatusCode> {
    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let caller: Option<(String, String)> = sqlx::query_as(
        "SELECT clan_id::text, role FROM clan_members WHERE uuid = ANY($1::text[]) LIMIT 1"
    )
    .bind(&linked)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let (my_clan_id, role) = caller.ok_or(StatusCode::FORBIDDEN)?;
    if role != "leader" && role != "officer" {
        return Err(StatusCode::FORBIDDEN);
    }

    let updated = sqlx::query(
        "UPDATE clan_war_requests SET status = 'declined'
         WHERE id = $1::uuid AND status = 'pending' AND (target_clan_id = $2::uuid OR challenger_clan_id = $2::uuid)"
    )
    .bind(&request_id)
    .bind(&my_clan_id)
    .execute(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    if updated.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::OK)
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalWarKillInput {
    pub(crate) killer_uuid: String,
    pub(crate) killer_username: String,
    pub(crate) victim_uuid: String,
    pub(crate) victim_username: String,
}

pub(crate) async fn internal_record_war_kill(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<InternalWarKillInput>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    let killer_uuid = body.killer_uuid.trim().to_ascii_lowercase();
    let victim_uuid = body.victim_uuid.trim().to_ascii_lowercase();
    if !is_uuid(&killer_uuid) || !is_uuid(&victim_uuid) || killer_uuid == victim_uuid {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let killer_clan: Option<String> = sqlx::query_scalar(
        "SELECT clan_id::text FROM clan_members WHERE lower(uuid) = $1 LIMIT 1"
    )
    .bind(&killer_uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    let victim_clan: Option<String> = sqlx::query_scalar(
        "SELECT clan_id::text FROM clan_members WHERE lower(uuid) = $1 LIMIT 1"
    )
    .bind(&victim_uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    let (kc, vc) = match (killer_clan, victim_clan) {
        (Some(k), Some(v)) if k != v => (k, v),
        _ => return Ok(StatusCode::NO_CONTENT),
    };

    let (c1, c2) = if kc < vc { (&kc, &vc) } else { (&vc, &kc) };
    let at_war: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM clan_relations WHERE clan_id_1 = $1::uuid AND clan_id_2 = $2::uuid AND status = 'war')"
    )
    .bind(c1)
    .bind(c2)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;
    if !at_war {
        return Ok(StatusCode::NO_CONTENT);
    }

    sqlx::query(
        "INSERT INTO clan_war_kills (killer_clan_id, victim_clan_id, killer_uuid, killer_username, victim_uuid, victim_username)
         VALUES ($1::uuid, $2::uuid, $3, $4, $5, $6)"
    )
    .bind(&kc)
    .bind(&vc)
    .bind(&killer_uuid)
    .bind(body.killer_username.trim())
    .bind(&victim_uuid)
    .bind(body.victim_username.trim())
    .execute(&mut *tx)
    .await
    .map_err(|e| internal_error(e))?;

    sqlx::query("UPDATE clans SET war_kills = war_kills + 1, xp = xp + 10, updated_at = now() WHERE id = $1::uuid")
        .bind(&kc)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;
    sqlx::query("UPDATE clans SET war_deaths = war_deaths + 1, updated_at = now() WHERE id = $1::uuid")
        .bind(&vc)
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error(e))?;

    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(StatusCode::OK)
}

// --- Phase 3: Clan Chat (/cc + Web + Discord Thread Bridge) w/ Anti-Spam ----

pub(crate) const CLAN_CHAT_MAX_LEN: usize = 256;
pub(crate) const CLAN_CHAT_MIN_INTERVAL_SECS: i64 = 2;
pub(crate) const CLAN_CHAT_BURST_LIMIT: i64 = 5;
pub(crate) const CLAN_CHAT_BURST_WINDOW_SECS: i64 = 10;

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub(crate) struct ClanChatMessageView {
    pub(crate) id: i64,
    pub(crate) clan_id: String,
    pub(crate) clan_tag: String,
    pub(crate) sender_uuid: Option<String>,
    pub(crate) sender_username: String,
    pub(crate) source: String,
    pub(crate) body: String,
    pub(crate) created_at: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct SendClanChatRequest {
    pub(crate) body: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct InternalSendClanChatRequest {
    pub(crate) clan_tag: Option<String>,
    pub(crate) sender_uuid: Option<String>,
    pub(crate) sender_username: String,
    pub(crate) source: String,
    pub(crate) body: String,
    pub(crate) discord_thread_id: Option<i64>,
}

#[derive(serde::Deserialize)]
pub(crate) struct ClanChatSinceQuery {
    pub(crate) after_id: Option<i64>,
    pub(crate) limit: Option<i64>,
}

#[derive(serde::Serialize)]
pub(crate) struct DiscordPendingClanChatDto {
    pub(crate) id: i64,
    pub(crate) clan_id: String,
    pub(crate) clan_tag: String,
    pub(crate) clan_name: String,
    pub(crate) discord_thread_id: Option<i64>,
    pub(crate) sender_username: String,
    pub(crate) source: String,
    pub(crate) body: String,
    pub(crate) created_at: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct DiscordAckClanChatRequest {
    pub(crate) message_ids: Vec<i64>,
    pub(crate) clan_id: Option<String>,
    pub(crate) discord_thread_id: Option<i64>,
}

fn clean_clan_chat_body(raw: &str) -> Result<String, StatusCode> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.chars().count() > CLAN_CHAT_MAX_LEN
        || trimmed.chars().any(|c| c.is_control() || c == '§')
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(trimmed.to_string())
}

async fn check_clan_chat_spam(
    pool: &sqlx::PgPool,
    clan_id: &str,
    sender_username: &str,
) -> Result<(), StatusCode> {
    let recent_2s: bool = sqlx::query_scalar(
        "SELECT EXISTS(
            SELECT 1 FROM clan_chat_messages
            WHERE clan_id = $1::uuid
              AND lower(sender_username) = lower($2)
              AND created_at > now() - ($3::bigint * interval '1 second')
        )"
    )
    .bind(clan_id)
    .bind(sender_username)
    .bind(CLAN_CHAT_MIN_INTERVAL_SECS)
    .fetch_one(pool)
    .await
    .map_err(|e| internal_error(e))?;
    if recent_2s {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    let burst_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::BIGINT FROM clan_chat_messages
         WHERE clan_id = $1::uuid
           AND lower(sender_username) = lower($2)
           AND created_at > now() - ($3::bigint * interval '1 second')"
    )
    .bind(clan_id)
    .bind(sender_username)
    .bind(CLAN_CHAT_BURST_WINDOW_SECS)
    .fetch_one(pool)
    .await
    .map_err(|e| internal_error(e))?;
    if burst_count >= CLAN_CHAT_BURST_LIMIT {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    Ok(())
}

pub(crate) async fn get_clan_chat(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
) -> Result<Json<Vec<ClanChatMessageView>>, StatusCode> {
    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    if linked.is_empty() {
        return Err(StatusCode::FORBIDDEN);
    }
    let clan_id: Option<String> = sqlx::query_scalar(
        "SELECT clan_id::text FROM clan_members WHERE uuid = ANY($1::text[]) LIMIT 1"
    )
    .bind(&linked)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let clan_id = clan_id.ok_or(StatusCode::FORBIDDEN)?;

    let rows = sqlx::query(
        "SELECT m.id, m.clan_id::text AS clan_id, c.tag AS clan_tag, m.sender_uuid,
                m.sender_username, m.source, m.body, m.created_at::text AS created_at
         FROM clan_chat_messages m
         JOIN clans c ON c.id = m.clan_id
         WHERE m.clan_id = $1::uuid
         ORDER BY m.id DESC
         LIMIT 60"
    )
    .bind(&clan_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    let mut msgs: Vec<ClanChatMessageView> = rows.into_iter().map(|r| ClanChatMessageView {
        id: r.get("id"),
        clan_id: r.get("clan_id"),
        clan_tag: r.get("clan_tag"),
        sender_uuid: r.get("sender_uuid"),
        sender_username: r.get("sender_username"),
        source: r.get("source"),
        body: r.get("body"),
        created_at: r.get("created_at"),
    }).collect();
    msgs.reverse();
    Ok(Json(msgs))
}

pub(crate) async fn send_clan_chat_web(
    State(pool): State<sqlx::PgPool>,
    SessionUser { user_id }: SessionUser,
    Json(input): Json<SendClanChatRequest>,
) -> Result<Json<ClanChatMessageView>, StatusCode> {
    let body = clean_clan_chat_body(&input.body)?;
    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM minecraft_accounts WHERE user_id = $1"
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    if linked.is_empty() {
        return Err(StatusCode::FORBIDDEN);
    }
    let member: Option<(String, String, String, String)> = sqlx::query_as(
        "SELECT cm.clan_id::text, c.tag, cm.uuid, cm.username
         FROM clan_members cm
         JOIN clans c ON c.id = cm.clan_id
         WHERE cm.uuid = ANY($1::text[])
         LIMIT 1"
    )
    .bind(&linked)
    .fetch_optional(&pool)
    .await
    .map_err(|e| internal_error(e))?;
    let (clan_id, clan_tag, sender_uuid, sender_username) = member.ok_or(StatusCode::FORBIDDEN)?;

    check_clan_chat_spam(&pool, &clan_id, &sender_username).await?;

    let row = sqlx::query(
        "INSERT INTO clan_chat_messages (clan_id, sender_uuid, sender_username, source, body, discord_synced)
         VALUES ($1::uuid, $2, $3, 'web', $4, false)
         RETURNING id, created_at::text AS created_at"
    )
    .bind(&clan_id)
    .bind(&sender_uuid)
    .bind(&sender_username)
    .bind(&body)
    .fetch_one(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    Ok(Json(ClanChatMessageView {
        id: row.get("id"),
        clan_id,
        clan_tag,
        sender_uuid: Some(sender_uuid),
        sender_username,
        source: "web".to_string(),
        body,
        created_at: row.get("created_at"),
    }))
}

pub(crate) async fn internal_send_clan_chat(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(input): Json<InternalSendClanChatRequest>,
) -> Result<Json<ClanChatMessageView>, StatusCode> {
    require_service_token(&headers)?;
    let body = clean_clan_chat_body(&input.body)?;
    let source = input.source.trim().to_ascii_lowercase();
    if source != "game" && source != "discord" {
        return Err(StatusCode::BAD_REQUEST);
    }
    let sender_username = input.sender_username.trim();
    if sender_username.is_empty() || sender_username.chars().count() > 64 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let (clan_id, clan_tag): (String, String) = if let Some(tid) = input.discord_thread_id {
        sqlx::query_as("SELECT id::text, tag FROM clans WHERE discord_thread_id = $1 LIMIT 1")
            .bind(tid)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?
            .ok_or(StatusCode::NOT_FOUND)?
    } else if let Some(uuid) = input.sender_uuid.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        sqlx::query_as(
            "SELECT cm.clan_id::text, c.tag
             FROM clan_members cm JOIN clans c ON c.id = cm.clan_id
             WHERE lower(cm.uuid) = lower($1) LIMIT 1"
        )
        .bind(uuid)
        .fetch_optional(&pool)
        .await
        .map_err(|e| internal_error(e))?
        .ok_or(StatusCode::NOT_FOUND)?
    } else if let Some(tag) = input.clan_tag.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        sqlx::query_as("SELECT id::text, tag FROM clans WHERE upper(tag) = upper($1) LIMIT 1")
            .bind(tag)
            .fetch_optional(&pool)
            .await
            .map_err(|e| internal_error(e))?
            .ok_or(StatusCode::NOT_FOUND)?
    } else {
        return Err(StatusCode::BAD_REQUEST);
    };

    check_clan_chat_spam(&pool, &clan_id, sender_username).await?;

    let discord_synced = source == "discord";
    let row = sqlx::query(
        "INSERT INTO clan_chat_messages (clan_id, sender_uuid, sender_username, source, body, discord_synced)
         VALUES ($1::uuid, $2, $3, $4, $5, $6)
         RETURNING id, created_at::text AS created_at"
    )
    .bind(&clan_id)
    .bind(input.sender_uuid.as_deref())
    .bind(sender_username)
    .bind(&source)
    .bind(&body)
    .bind(discord_synced)
    .fetch_one(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    Ok(Json(ClanChatMessageView {
        id: row.get("id"),
        clan_id,
        clan_tag,
        sender_uuid: input.sender_uuid,
        sender_username: sender_username.to_string(),
        source,
        body,
        created_at: row.get("created_at"),
    }))
}

pub(crate) async fn internal_clan_chat_since(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Query(query): Query<ClanChatSinceQuery>,
) -> Result<Json<Vec<ClanChatMessageView>>, StatusCode> {
    require_service_token(&headers)?;
    let after_id = query.after_id.unwrap_or(0).max(0);
    let limit = query.limit.unwrap_or(50).clamp(1, 100);

    let rows = sqlx::query(
        "SELECT m.id, m.clan_id::text AS clan_id, c.tag AS clan_tag, m.sender_uuid,
                m.sender_username, m.source, m.body, m.created_at::text AS created_at
         FROM clan_chat_messages m
         JOIN clans c ON c.id = m.clan_id
         WHERE m.id > $1 AND m.source <> 'game'
         ORDER BY m.id ASC
         LIMIT $2"
    )
    .bind(after_id)
    .bind(limit)
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    Ok(Json(rows.into_iter().map(|r| ClanChatMessageView {
        id: r.get("id"),
        clan_id: r.get("clan_id"),
        clan_tag: r.get("clan_tag"),
        sender_uuid: r.get("sender_uuid"),
        sender_username: r.get("sender_username"),
        source: r.get("source"),
        body: r.get("body"),
        created_at: r.get("created_at"),
    }).collect()))
}

pub(crate) async fn internal_clan_chat_discord_pending(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<DiscordPendingClanChatDto>>, StatusCode> {
    require_service_token(&headers)?;
    let rows = sqlx::query(
        "SELECT m.id, m.clan_id::text AS clan_id, c.tag AS clan_tag, c.name AS clan_name,
                c.discord_thread_id, m.sender_username, m.source, m.body, m.created_at::text AS created_at
         FROM clan_chat_messages m
         JOIN clans c ON c.id = m.clan_id
         WHERE m.discord_synced = false
         ORDER BY m.id ASC
         LIMIT 50"
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    Ok(Json(rows.into_iter().map(|r| DiscordPendingClanChatDto {
        id: r.get("id"),
        clan_id: r.get("clan_id"),
        clan_tag: r.get("clan_tag"),
        clan_name: r.get("clan_name"),
        discord_thread_id: r.get("discord_thread_id"),
        sender_username: r.get("sender_username"),
        source: r.get("source"),
        body: r.get("body"),
        created_at: r.get("created_at"),
    }).collect()))
}

pub(crate) async fn internal_clan_chat_discord_ack(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<DiscordAckClanChatRequest>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if let (Some(cid), Some(tid)) = (body.clan_id.as_deref(), body.discord_thread_id) {
        sqlx::query("UPDATE clans SET discord_thread_id = $1 WHERE id = $2::uuid")
            .bind(tid)
            .bind(cid)
            .execute(&pool)
            .await
            .map_err(|e| internal_error(e))?;
    }
    if !body.message_ids.is_empty() {
        sqlx::query("UPDATE clan_chat_messages SET discord_synced = true WHERE id = ANY($1::bigint[])")
            .bind(&body.message_ids)
            .execute(&pool)
            .await
            .map_err(|e| internal_error(e))?;
    }
    Ok(StatusCode::OK)
}

#[derive(serde::Serialize)]
pub(crate) struct DiscordClanRosterDto {
    pub(crate) clan_id: String,
    pub(crate) clan_tag: String,
    pub(crate) clan_name: String,
    pub(crate) discord_thread_id: Option<i64>,
    pub(crate) member_discord_ids: Vec<String>,
}

/// Returns all active clans with their linked members' Discord IDs so the bot can
/// keep private clan chat threads created, populated, and pruned automatically.
pub(crate) async fn internal_clan_chat_discord_roster(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
) -> Result<Json<Vec<DiscordClanRosterDto>>, StatusCode> {
    require_service_token(&headers)?;
    let rows = sqlx::query(
        "SELECT c.id::text AS clan_id,
                c.tag AS clan_tag,
                c.name AS clan_name,
                c.discord_thread_id,
                COALESCE(
                    array_agg(DISTINCT da.discord_id) FILTER (WHERE da.discord_id IS NOT NULL),
                    ARRAY[]::text[]
                ) AS member_discord_ids
         FROM clans c
         LEFT JOIN clan_members cm ON cm.clan_id = c.id
         LEFT JOIN minecraft_accounts ma ON lower(ma.uuid) = lower(cm.uuid)
         LEFT JOIN discord_accounts da ON da.user_id = ma.user_id
         GROUP BY c.id, c.tag, c.name, c.discord_thread_id
         ORDER BY c.tag ASC"
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| internal_error(e))?;

    Ok(Json(rows.into_iter().map(|r| DiscordClanRosterDto {
        clan_id: r.get("clan_id"),
        clan_tag: r.get("clan_tag"),
        clan_name: r.get("clan_name"),
        discord_thread_id: r.get("discord_thread_id"),
        member_discord_ids: r.get("member_discord_ids"),
    }).collect()))
}
