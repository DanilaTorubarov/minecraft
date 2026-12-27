//! Prices, rules, issuance budget, quests and repairs.

use crate::*;

pub(crate) async fn coin_reason(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    reason: &str,
    reference: &str,
) -> Result<(), StatusCode> {
    sqlx::query(
        "SELECT set_config('economy.reason',$1,true),set_config('economy.reference',$2,true)",
    )
    .bind(reason)
    .bind(reference)
    .execute(&mut **tx)
    .await
    .map_err(|e| market_db(e))?;
    Ok(())
}

#[derive(Clone, serde::Serialize)]
pub(crate) struct EconomyPolicy {
    pub(crate) level: i32,
    pub(crate) commission_bps: i32,
    pub(crate) target_per_player: i64,
}
pub(crate) async fn economy_policy<'e, E>(executor: E) -> Result<EconomyPolicy, StatusCode>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    let row = sqlx::query(
        "SELECT level,commission_bps,target_per_player FROM economy_policy WHERE singleton",
    )
    .fetch_one(executor)
    .await
    .map_err(|e| market_db(e))?;
    Ok(EconomyPolicy {
        level: row.get("level"),
        commission_bps: row.get("commission_bps"),
        target_per_player: row.get("target_per_player"),
    })
}
pub(crate) async fn public_economy(State(pool): State<sqlx::PgPool>) -> Result<impl IntoResponse, StatusCode> {
    let policy=economy_policy(&pool).await?;
    Ok(([(header::CACHE_CONTROL,"no-store")],Json(serde_json::json!({
        "level":policy.level,
        "commission_bps":policy.commission_bps,
        "target_per_player":policy.target_per_player,
        "recovery_days":ECONOMY_RECOVERY_DAYS,
        "newcomer_days":ECONOMY_NEWCOMER_DAYS,
        "newcomer_reserve_percent":20,
        "max_daily_allowance":ECONOMY_MAX_ALLOWANCE,
        "repair_unit_price":ECONOMY_REPAIR_PRICE,
        "repair_unit_prices":{
            "iron":ECONOMY_REPAIR_PRICE,
            "gold":ECONOMY_GOLD_REPAIR_PRICE,
            "diamond":ECONOMY_DIAMOND_REPAIR_PRICE,
            "netherite":ECONOMY_NETHERITE_REPAIR_PRICE
        },
        "private_block_travel_available":false,
        "private_block_travel_price":ECONOMY_TRAVEL_PRICE,
        "private_block_prices":PRIVATE_BLOCK_PRICES,
        "miner_pickaxe_prices":MINER_PICKAXE_PRICES,
        "breach_charge_price":BREACH_CHARGE_PRICE,
        "raid_tnt_price":RAID_TNT_PRICE
    }))))
}

/// Every price and rule that the website or the plugin shows. The constants in this file
/// are the only source: neither keeps numbers of its own. The plugin also ships this
/// answer as `game-rules.json`, for the moments before it can reach the panel, and
/// `plugin_ships_the_current_rules` keeps that copy current.
pub(crate) fn game_rules() -> serde_json::Value {
    let tiers = |f: &dyn Fn(i32) -> i64| (1..=4).map(f).collect::<Vec<_>>();
    let radii = |on_map: bool| {
        (1..=PRIVATE_BLOCK_PRICES.len())
            .map(|cores| tiers(&|tier| i64::from(fuel_radius_for_cores_at(cores, tier, on_map))))
            .collect::<Vec<_>>()
    };
    let quests: Vec<_> = STARTER_QUESTS
        .iter()
        .map(|(kind, target, reward)| serde_json::json!({"kind": kind, "target": target, "reward": reward}))
        .collect();
    serde_json::json!({
        "service_reserve": ECONOMY_SERVICE_RESERVE,
        "max_linked_accounts": MAX_LINKED_ACCOUNTS,
        "private": {
            "prices": PRIVATE_BLOCK_PRICES,
            "reserves": (1..=PRIVATE_BLOCK_PRICES.len() as i32).map(private_block_reserve).collect::<Vec<_>>(),
            "travel_price": ECONOMY_TRAVEL_PRICE,
        },
        "fuel": {
            "max_seconds": MAX_STORED_FUEL,
            "crystal_seconds": tiers(&fuel_duration),
            // [linked cores - 1][tier - 1], in blocks from the core.
            "radius_on_map": radii(true),
            "radius_off_map": radii(false),
        },
        "pickaxe": {
            "prices": MINER_PICKAXE_PRICES,
            "reserves": tiers(&miner_pickaxe_reserve),
        },
        "raid": {"breach_price": BREACH_CHARGE_PRICE, "tnt_price": RAID_TNT_PRICE},
        "mine": {
            "duration_seconds": MINE_EXPEDITION_DURATION_SECONDS,
            "cooldown_seconds": MINE_EXPEDITION_COOLDOWN_SECONDS,
        },
        "repair": {
            "iron": ECONOMY_REPAIR_PRICE,
            "gold": ECONOMY_GOLD_REPAIR_PRICE,
            "diamond": ECONOMY_DIAMOND_REPAIR_PRICE,
            "netherite": ECONOMY_NETHERITE_REPAIR_PRICE,
            "units_per_day": REPAIR_UNITS_PER_DAY,
        },
        "minigames": {
            "min_bet": MINIGAME_MIN_BET,
            "max_bet": MINIGAME_HARD_MAX_BET_DEFAULT,
            "mines": MINES_PRESETS.iter().map(|preset| preset.mines).collect::<Vec<_>>(),
        },
        "starter_quests": quests,
    })
}

/// The bet limit is the one rule an operator can change without a new build.
pub(crate) fn live_game_rules() -> impl IntoResponse {
    let mut rules = game_rules();
    rules["minigames"]["max_bet"] = serde_json::json!(minigame_hard_max_bet());
    ([(header::CACHE_CONTROL, "no-store")], Json(rules))
}

pub(crate) async fn public_game_rules() -> impl IntoResponse {
    live_game_rules()
}

pub(crate) async fn internal_game_rules(headers: HeaderMap) -> Result<impl IntoResponse, StatusCode> {
    require_service_token(&headers)?;
    Ok(live_game_rules())
}

/// Defaults shared by the production activity query and virtual players.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub(crate) struct EconomyActivityRules {
    pub(crate) seconds: i64,
    pub(crate) days: i64,
    pub(crate) seconds_per_day: i64,
}
impl Default for EconomyActivityRules {
    fn default() -> Self {
        Self {
            seconds: 7200,
            days: 3,
            seconds_per_day: 300,
        }
    }
}
impl EconomyActivityRules {
    pub(crate) fn from_env() -> Self {
        let base = Self::default();
        Self {
            seconds: env_i64("ECONOMY_ACTIVE_SECONDS", base.seconds).clamp(300, 1_209_600),
            days: env_i64("ECONOMY_ACTIVE_DAYS", base.days).clamp(1, 14),
            seconds_per_day: env_i64("ECONOMY_ACTIVE_DAY_SECONDS", base.seconds_per_day)
                .clamp(60, 86400),
        }
    }
    #[cfg(test)]
    pub(crate) fn qualifies(self, days: &[i64]) -> bool {
        days.iter().sum::<i64>() >= self.seconds
            && days.iter().filter(|&&s| s >= self.seconds_per_day).count() as i64 >= self.days
    }
}

pub(crate) const ECONOMY_RECOVERY_DAYS: i64 = 60;
pub(crate) const ECONOMY_NEWCOMER_DAYS: i64 = 14;
pub(crate) const ECONOMY_MAX_ALLOWANCE: i64 = 1200;
pub(crate) const ECONOMY_TRAVEL_PRICE: i64 = 25;
pub(crate) const ECONOMY_REPAIR_PRICE: i64 = 35;
pub(crate) const ECONOMY_GOLD_REPAIR_PRICE: i64 = 50;
pub(crate) const ECONOMY_DIAMOND_REPAIR_PRICE: i64 = 200;
pub(crate) const ECONOMY_NETHERITE_REPAIR_PRICE: i64 = 600;
pub(crate) const ECONOMY_SERVICE_RESERVE: i64 = 1000;
#[cfg(test)]
pub(crate) const ECONOMY_STARTER_BREAD: i32 = 16;

pub(crate) fn daily_issuance_budget(
    policy: EconomyControl,
    burn_ema: i64,
    grants: i64,
    previous: i64,
    eligible: usize,
    recovery: i64,
) -> i64 {
    if policy.active_ema == 0 || eligible == 0 {
        return 0;
    }
    let target = i128::from(policy.active_ema) * i128::from(policy.target_per_player) / 1000;
    let desired = (i128::from(burn_ema)
        + (target - i128::from(policy.money_ema)) / i128::from(recovery)
        - i128::from(grants))
    .max(0);
    let step = (i128::from(previous) / 10).max(eligible as i128 * 25);
    desired
        .clamp(
            (i128::from(previous) - step).max(0),
            i128::from(previous) + step,
        )
        .min(eligible as i128 * i128::from(ECONOMY_MAX_ALLOWANCE))
        .min(i128::from(i64::MAX)) as i64
}
pub(crate) fn fair_economy_allowances(
    budget: i64,
    eligible: &[bool],
    newcomers: &[bool],
    rotation: usize,
) -> Vec<i64> {
    assert_eq!(eligible.len(), newcomers.len());
    let mut shares = vec![0; eligible.len()];
    let all: Vec<_> = (0..eligible.len()).filter(|&i| eligible[i]).collect();
    let new: Vec<_> = all.iter().copied().filter(|&i| newcomers[i]).collect();
    let reserve = if new.is_empty() { 0 } else { budget / 5 };
    for (pot, ids) in [(budget - reserve, &all), (reserve, &new)] {
        if ids.is_empty() {
            continue;
        }
        for (j, &id) in ids.iter().enumerate() {
            let rank = (j + ids.len() - rotation % ids.len()) % ids.len();
            shares[id] +=
                pot / ids.len() as i64 + i64::from((rank as i64) < pot % ids.len() as i64);
        }
    }
    for share in &mut shares {
        *share = (*share).min(ECONOMY_MAX_ALLOWANCE);
    }
    shares
}
#[cfg(test)]
pub(crate) fn legacy_starter_contract_items(completed: i64, needs_starter: bool) -> (i32, i32, i32) {
    let iron = if needs_starter {
        match completed {
            0 => 3,
            1..=3 => 8,
            _ => 0,
        }
    } else {
        0
    };
    let bread = if needs_starter && completed == 0 {
        ECONOMY_STARTER_BREAD
    } else {
        0
    };
    (iron, bread, if completed < 10 { 5 } else { 0 })
}
pub(crate) const REPAIR_UNITS_PER_DAY: i32 = 3;
pub(crate) fn repair_units(damage: i32, max_damage: i32, used: i32) -> i32 {
    let per_unit = (max_damage + 3) / 4;
    if damage <= 0 || per_unit <= 0 {
        return 0;
    }
    ((damage + per_unit - 1) / per_unit).min((REPAIR_UNITS_PER_DAY - used).max(0))
}
pub(crate) fn iron_repair_key(key: &str) -> bool {
    matches!(
        key,
        "minecraft:iron_axe"
            | "minecraft:iron_pickaxe"
            | "minecraft:iron_shovel"
            | "minecraft:iron_hoe"
            | "minecraft:iron_sword"
            | "minecraft:iron_helmet"
            | "minecraft:iron_chestplate"
            | "minecraft:iron_leggings"
            | "minecraft:iron_boots"
    )
}
pub(crate) fn golden_armor_repair_key(key: &str) -> bool {
    matches!(
        key,
        "minecraft:golden_helmet"
            | "minecraft:golden_chestplate"
            | "minecraft:golden_leggings"
            | "minecraft:golden_boots"
    )
}
pub(crate) fn diamond_armor_repair_key(key: &str) -> bool {
    matches!(
        key,
        "minecraft:diamond_helmet"
            | "minecraft:diamond_chestplate"
            | "minecraft:diamond_leggings"
            | "minecraft:diamond_boots"
    )
}
pub(crate) fn netherite_armor_repair_key(key: &str) -> bool {
    matches!(
        key,
        "minecraft:netherite_helmet"
            | "minecraft:netherite_chestplate"
            | "minecraft:netherite_leggings"
            | "minecraft:netherite_boots"
    )
}
pub(crate) fn repair_unit_price(key: &str) -> Option<i64> {
    if iron_repair_key(key) {
        Some(ECONOMY_REPAIR_PRICE)
    } else if golden_armor_repair_key(key) {
        Some(ECONOMY_GOLD_REPAIR_PRICE)
    } else if diamond_armor_repair_key(key) {
        Some(ECONOMY_DIAMOND_REPAIR_PRICE)
    } else if netherite_armor_repair_key(key) {
        Some(ECONOMY_NETHERITE_REPAIR_PRICE)
    } else {
        None
    }
}
pub(crate) fn is_repairable_key(key: &str) -> bool {
    repair_unit_price(key).is_some()
}
pub(crate) async fn lock_economy(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>) -> Result<(), StatusCode> {
    sqlx::query("SELECT singleton FROM economy_policy WHERE singleton FOR UPDATE")
        .fetch_one(&mut **tx)
        .await
        .map_err(|e| market_db(e))?;
    Ok(())
}
pub(crate) async fn expire_player_contracts(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    uuid: &str,
) -> Result<(), StatusCode> {
    let rows=sqlx::query("UPDATE economy_contracts SET status='expired' WHERE uuid=$1 AND status='active' AND kind NOT LIKE 'starter_%' AND expires_at<=now() RETURNING reward,budget_day::text AS budget_day")
        .bind(uuid).fetch_all(&mut **tx).await.map_err(|e| market_db(e))?;
    for row in rows {
        if let Some(day) = row.get::<Option<String>, _>("budget_day") {
            let reward: i64 = row.get("reward");
            sqlx::query(
                "UPDATE economy_allowances SET reserved=reserved-$3 WHERE day=$1::date AND uuid=$2",
            )
            .bind(&day)
            .bind(uuid)
            .bind(reward)
            .execute(&mut **tx)
            .await
            .map_err(|e| market_db(e))?;
            sqlx::query("UPDATE economy_budgets SET reserved=reserved-$2 WHERE day=$1::date")
                .bind(&day)
                .bind(reward)
                .execute(&mut **tx)
                .await
                .map_err(|e| market_db(e))?;
        }
    }
    Ok(())
}

/// The same deterministic daily policy transition is used by SQL and simulations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct EconomyControl {
    pub(crate) initialized: bool,
    pub(crate) level: i32,
    pub(crate) commission_bps: i32,
    pub(crate) active_ema: i64,
    pub(crate) money_ema: i64,
    pub(crate) signal: i32,
    pub(crate) signal_days: i32,
    pub(crate) target_per_player: i64,
}
impl Default for EconomyControl {
    fn default() -> Self {
        Self {
            initialized: false,
            level: 0,
            commission_bps: 200,
            active_ema: 0,
            money_ema: 0,
            signal: 0,
            signal_days: 0,
            target_per_player: 70_000,
        }
    }
}
pub(crate) fn next_economy_control(prior: EconomyControl, players: i64, money: i64) -> EconomyControl {
    let active = if prior.initialized {
        (prior.active_ema * 3 + players * 1000) / 4
    } else {
        players * 1000
    };
    let supply = if prior.initialized {
        (prior.money_ema as i128 * 3 + money as i128) / 4
    } else {
        money as i128
    } as i64;
    let target = (active as i128 * prior.target_per_player as i128 / 1000) as i64;
    let signal = if target == 0 || players == 0 {
        0
    } else if supply as i128 * 100 > target as i128 * 110 {
        1
    } else if (supply as i128) * 100 < (target as i128) * 90 {
        -1
    } else {
        0
    };
    let days = if signal != 0 && signal == prior.signal {
        prior.signal_days.min(1000) + 1
    } else if signal == 0 {
        0
    } else {
        1
    };
    let level = (prior.level + if days >= 2 { signal } else { 0 }).clamp(-2, 2);
    let desired = [0, 100, 200, 350, 500][(level + 2) as usize];
    EconomyControl {
        initialized: true,
        level,
        commission_bps: prior.commission_bps + (desired - prior.commission_bps).clamp(-25, 25),
        active_ema: active,
        money_ema: supply,
        signal,
        signal_days: days,
        target_per_player: prior.target_per_player,
    }
}

// UTC day boundaries everywhere, including the plugin. Review at most once per
// day; missing days are not replayed as invented observations after downtime.
pub(crate) async fn review_economy(pool: &sqlx::PgPool) -> Result<(), StatusCode> {
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    review_economy_tx(&mut tx).await?;
    tx.commit().await.map_err(|e| market_db(e))
}
pub(crate) async fn review_economy_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
) -> Result<(), StatusCode> {
    let policy=sqlx::query("SELECT *,reviewed_day=current_date AS reviewed FROM economy_policy WHERE singleton FOR UPDATE")
        .fetch_one(&mut **tx).await.map_err(|e| market_db(e))?;
    if policy.get::<Option<bool>, _>("reviewed") == Some(true) {
        return Ok(());
    }
    let activity_rules = EconomyActivityRules::from_env();
    let measured=sqlx::query("WITH active AS (SELECT a.uuid,m.user_id FROM economy_activity a LEFT JOIN minecraft_accounts m USING(uuid) WHERE a.day BETWEEN current_date-13 AND current_date GROUP BY a.uuid,m.user_id HAVING sum(a.active_seconds)>=$1 AND count(*) FILTER(WHERE a.active_seconds>=$2)>=$3),
        held AS (SELECT uuid,sum(bet)::bigint AS coins FROM minigame_rounds WHERE status='active' AND created_at>now()-$4*interval '1 second' GROUP BY uuid),
        promised AS (SELECT uuid,sum(reward)::bigint AS coins FROM economy_contracts WHERE status='active' GROUP BY uuid),
        mail AS (SELECT recipient_uuid AS uuid,sum(coins)::bigint AS coins FROM mail_parcels WHERE status='pending' AND coins>0 GROUP BY recipient_uuid),
        banks AS (SELECT COALESCE(sum(u.bank_coins),0)::bigint AS coins FROM users u WHERE u.id IN (SELECT DISTINCT user_id FROM active WHERE user_id IS NOT NULL)),
        clan_treasuries AS (SELECT COALESCE(sum(c.coins),0)::bigint AS coins FROM clans c WHERE c.id IN (SELECT DISTINCT cm.clan_id FROM clan_members cm JOIN active a ON a.uuid=cm.uuid))
        SELECT count(*)::bigint AS players,(coalesce(sum(s.coins+coalesce(h.coins,0)+coalesce(p.coins,0)+coalesce(ml.coins,0)),0)+(SELECT coins FROM banks)+(SELECT coins FROM clan_treasuries))::bigint AS money,coalesce(sum(p.coins),0)::bigint AS committed FROM active a JOIN player_stats s USING(uuid) LEFT JOIN held h USING(uuid) LEFT JOIN promised p USING(uuid) LEFT JOIN mail ml USING(uuid)")
        .bind(activity_rules.seconds)
        .bind(activity_rules.seconds_per_day)
        .bind(activity_rules.days)
        .bind(MINIGAME_ROUND_TTL_SECONDS)
        .fetch_one(&mut **tx).await.map_err(|e| market_db(e))?;
    let players: i64 = measured.get("players");
    let money: i64 = measured.get("money");
    let prior_control = EconomyControl {
        initialized: policy.get::<Option<bool>, _>("reviewed").is_some(),
        level: policy.get("level"),
        commission_bps: policy.get("commission_bps"),
        active_ema: policy.get("active_ema"),
        money_ema: policy.get("money_ema"),
        signal: policy.get("signal"),
        signal_days: policy.get("signal_days"),
        target_per_player: policy.get("target_per_player"),
    };
    let next = if std::env::var("ECONOMY_AUTOMATION").as_deref() == Ok("false") {
        prior_control
    } else {
        next_economy_control(prior_control, players, money)
    };

    let EconomyControl {
        level,
        commission_bps: fee,
        active_ema: active,
        money_ema: supply,
        signal,
        signal_days: days,
        ..
    } = next;
    let target = (active as i128 * next.target_per_player as i128 / 1000) as i64;
    sqlx::query("UPDATE economy_policy SET level=$1,commission_bps=$2,active_ema=$3,money_ema=$4,signal=$5,signal_days=$6,reviewed_day=current_date WHERE singleton")
        .bind(level).bind(fee).bind(active).bind(supply).bind(signal).bind(days).execute(&mut **tx).await.map_err(|e| market_db(e))?;
    sqlx::query("INSERT INTO economy_reviews(day,active_players,active_money,active_ema,money_ema,target,level,commission_bps) VALUES(current_date,$1,$2,$3,$4,$5,$6,$7)")
        .bind(players).bind(money).bind(active).bind(supply).bind(target).bind(level).bind(fee).execute(&mut **tx).await.map_err(|e| market_db(e))?;
    // All grants, allocations, reservations and settlements share the policy lock.
    // Allocate only known identities from completed activity days: logging in
    // earlier cannot claim another player's share. New arrivals earn items/XP
    // immediately and join the next day's coin allocation after five active minutes.
    let cohort=sqlx::query("SELECT p.uuid,p.starter_granted_at::date>current_date-$1::int AS newcomer FROM economy_players p JOIN economy_activity a USING(uuid) WHERE p.starter_granted_at::date<current_date AND a.day BETWEEN current_date-13 AND current_date-1 GROUP BY p.uuid HAVING sum(a.active_seconds)>=300 ORDER BY p.uuid")
        .bind(ECONOMY_NEWCOMER_DAYS).fetch_all(&mut **tx).await.map_err(|e| market_db(e))?;
    let burn:i64=sqlx::query_scalar("SELECT coalesce(-sum(delta),0)::bigint FROM coin_ledger WHERE created_at>=current_date-interval '1 day' AND created_at<current_date AND reason IN ('market_commission','economy_service','economy_service_refund')")
        .fetch_one(&mut **tx).await.map_err(|e| market_db(e))?;
    // Committed stakes are not burned. Attribute lazy expiry to its actual TTL,
    // and settled wins/losses to settlement rather than the earlier stake debit.
    let games:i64=sqlx::query_scalar("SELECT coalesce(sum(bet-payout),0)::bigint FROM minigame_rounds WHERE (status='settled' OR created_at+($1*interval '1 second')<=now()) AND (CASE WHEN outcome='expired' OR status='active' THEN created_at+($1*interval '1 second') ELSE settled_at END)>=current_date-interval '1 day' AND (CASE WHEN outcome='expired' OR status='active' THEN created_at+($1*interval '1 second') ELSE settled_at END)<current_date")
        .bind(MINIGAME_ROUND_TTL_SECONDS).fetch_one(&mut **tx).await.map_err(|e| market_db(e))?;
    let grants:i64=sqlx::query_scalar("SELECT coalesce(sum(delta),0)::bigint FROM coin_ledger WHERE reason='starter_grant' AND created_at>=current_date-interval '1 day' AND created_at<current_date")
        .fetch_one(&mut **tx).await.map_err(|e| market_db(e))?;
    let burn_ema =
        ((i128::from(policy.get::<i64, _>("burn_ema")) * 6 + i128::from(burn) + i128::from(games))
            / 7)
        .clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;
    let automation = std::env::var("ECONOMY_AUTOMATION").as_deref() != Ok("false");
    let newcomers: Vec<bool> = cohort.iter().map(|r| r.get("newcomer")).collect();
    let newcomer_count = newcomers.iter().filter(|&&n| n).count() as i64;
    let raw_budget = if automation {
        daily_issuance_budget(
            next,
            burn_ema,
            grants,
            policy.get("issuance_budget"),
            cohort.len(),
            ECONOMY_RECOVERY_DAYS,
        )
    } else {
        policy
            .get::<i64, _>("issuance_budget")
            .min(cohort.len() as i64 * ECONOMY_MAX_ALLOWANCE)
    };
    // On a freshly launched server (active_ema == 0), fund the daily pool for every
    // eligible newcomer's guaranteed minimum allowance instead of leaving budget at 0.
    let newcomer_floor = newcomer_count.saturating_mul(ECONOMY_NEWCOMER_MIN_ALLOWANCE);
    let budget = if next.active_ema == 0 {
        raw_budget.max(newcomer_floor)
    } else {
        raw_budget
    };
    let inserted=sqlx::query("INSERT INTO economy_budgets(day,budget,eligible,previous_grants,burn_ema) VALUES(current_date,$1,$2,$3,$4) ON CONFLICT DO NOTHING")
        .bind(budget).bind(cohort.len() as i64).bind(grants).bind(burn_ema).execute(&mut **tx).await.map_err(|e| market_db(e))?.rows_affected();
    if inserted > 0 {
        let rotation: i64 =
            sqlx::query_scalar("SELECT (extract(epoch FROM current_date)/86400)::bigint")
                .fetch_one(&mut **tx)
                .await
                .map_err(|e| market_db(e))?;
        let allowances = fair_economy_allowances(
            budget,
            &vec![true; cohort.len()],
            &newcomers,
            rotation as usize,
        );
        for (row, amount) in cohort.iter().zip(allowances) {
            let is_newcomer = row.get::<bool, _>("newcomer");
            let final_amount = if is_newcomer {
                amount.max(ECONOMY_NEWCOMER_MIN_ALLOWANCE)
            } else {
                amount
            };
            sqlx::query("INSERT INTO economy_allowances(day,uuid,allowance,newcomer) VALUES(current_date,$1,$2,$3)")
                .bind(row.get::<String,_>("uuid")).bind(final_amount).bind(is_newcomer).execute(&mut **tx).await.map_err(|e| market_db(e))?;
        }
    }
    sqlx::query("UPDATE economy_policy SET issuance_budget=$1,burn_ema=$2 WHERE singleton")
        .bind(budget)
        .bind(burn_ema)
        .execute(&mut **tx)
        .await
        .map_err(|e| market_db(e))?;
    sqlx::query("UPDATE economy_reviews SET issuance_budget=$1,burn_ema=$2,committed_rewards=$3 WHERE day=current_date")
        .bind(budget).bind(burn_ema).bind(measured.get::<i64,_>("committed")).execute(&mut **tx).await.map_err(|e| market_db(e))?;
    Ok(())
}

pub(crate) const ECONOMY_NEWCOMER_MIN_ALLOWANCE: i64 = 500;

pub(crate) async fn ensure_newcomer_allowance(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    uuid: &str,
) -> Result<Option<i64>, StatusCode> {
    let existing: Option<i64> = sqlx::query_scalar(
        "SELECT allowance-reserved-paid FROM economy_allowances WHERE day=current_date AND uuid=$1",
    )
    .bind(uuid)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| market_db(e))?;
    if existing.is_some() {
        return Ok(existing);
    }
    let is_newcomer: bool = sqlx::query_scalar(
        "SELECT starter_granted_at::date > current_date - $2::int FROM economy_players WHERE uuid=$1",
    )
    .bind(uuid)
    .bind(ECONOMY_NEWCOMER_DAYS)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| market_db(e))?
    .unwrap_or(false);
    if !is_newcomer {
        return Ok(None);
    }
    sqlx::query(
        "INSERT INTO economy_allowances(day,uuid,allowance,newcomer)
         VALUES(current_date,$1,$2,true)
         ON CONFLICT (day,uuid) DO NOTHING",
    )
    .bind(uuid)
    .bind(ECONOMY_NEWCOMER_MIN_ALLOWANCE)
    .execute(&mut **tx)
    .await
    .map_err(|e| market_db(e))?;
    sqlx::query_scalar(
        "SELECT allowance-reserved-paid FROM economy_allowances WHERE day=current_date AND uuid=$1",
    )
    .bind(uuid)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| market_db(e))
}

pub(crate) async fn economy_worker(pool: sqlx::PgPool) {
    loop {
        if let Err(error) = review_economy(&pool).await {
            eprintln!("Economy review failed: {error}");
        }
        if let Err(error) = return_unclaimed_heads(&pool).await {
            eprintln!("Returning unclaimed head money failed: {error}");
        }
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
    }
}

#[derive(serde::Deserialize)]
pub(crate) struct EconomyPlayerInput {
    pub(crate) uuid: String,
    pub(crate) username: String,
}
pub(crate) fn normalize_economy_player(body: &mut EconomyPlayerInput) -> Result<(), StatusCode> {
    body.uuid = body.uuid.trim().to_lowercase();
    body.username = body.username.trim().to_owned();
    if !is_uuid(&body.uuid) || !is_minecraft_username(&body.username) {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(())
}
pub(crate) async fn grant_starter(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    uuid: &str,
    username: &str,
) -> Result<(), StatusCode> {
    lock_economy(tx).await?;
    // Lock policy before identity everywhere, including report replay and services.
    let fresh = sqlx::query("INSERT INTO economy_players(uuid) VALUES($1) ON CONFLICT DO NOTHING")
        .bind(uuid)
        .execute(&mut **tx)
        .await
        .map_err(|e| market_db(e))?
        .rows_affected()
        > 0;
    sqlx::query("SELECT uuid FROM economy_players WHERE uuid=$1 FOR UPDATE")
        .bind(uuid)
        .fetch_one(&mut **tx)
        .await
        .map_err(|e| market_db(e))?;
    if fresh {
        coin_reason(tx, "starter_grant", uuid).await?;
        sqlx::query("INSERT INTO player_stats(uuid,username,coins) VALUES($1,$2,$3) ON CONFLICT(uuid) DO UPDATE SET coins=player_stats.coins+EXCLUDED.coins")
            .bind(uuid).bind(username).bind(ECONOMY_STARTER_GRANT).execute(&mut **tx).await.map_err(|e| market_db(e))?;
    }
    Ok(())
}
pub(crate) async fn reconcile_starter_contract(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    uuid: &str,
) -> Result<(), StatusCode> {
    let player = sqlx::query(
        "SELECT starter_completed, starter_step FROM economy_players WHERE uuid=$1 FOR UPDATE",
    )
    .bind(uuid)
    .fetch_one(&mut **tx)
    .await
    .map_err(|e| market_db(e))?;
    let starter_completed: bool = player.get("starter_completed");
    let starter_step: i32 = player.get("starter_step");

    let active_row = sqlx::query(
        "SELECT id, kind FROM economy_contracts WHERE uuid=$1 AND status='active' LIMIT 1",
    )
    .bind(uuid)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| market_db(e))?;

    if starter_completed {
        if let Some(row) = active_row {
            let active_id: String = row.get("id");
            let active_kind: String = row.get("kind");
            if active_kind.starts_with("starter_") {
                sqlx::query(
                    "DELETE FROM economy_contracts WHERE id=$1 AND status='active' AND kind LIKE 'starter_%' AND NOT EXISTS(SELECT 1 FROM economy_tasks WHERE contract_id=$1)",
                )
                .bind(&active_id)
                .execute(&mut **tx)
                .await
                .map_err(|e| market_db(e))?;
            }
        }
        return Ok(());
    }

    let (desired_kind, desired_target, desired_reward) = starter_quest_by_step(starter_step);
    if let Some(row) = active_row {
        let active_id: String = row.get("id");
        let active_kind: String = row.get("kind");
        if active_kind == desired_kind || !active_kind.starts_with("starter_") {
            return Ok(());
        }
        sqlx::query(
            "DELETE FROM economy_contracts WHERE id=$1 AND status='active' AND kind LIKE 'starter_%' AND NOT EXISTS(SELECT 1 FROM economy_tasks WHERE contract_id=$1)",
        )
        .bind(&active_id)
        .execute(&mut **tx)
        .await
        .map_err(|e| market_db(e))?;
    }

    let level = economy_policy(&mut **tx).await?.level;
    sqlx::query(
        "INSERT INTO economy_contracts(id,uuid,target,reward,policy_level,budget_day,kind,expires_at) VALUES($1,$2,$3,$4,$5,NULL,$6,now()+interval '365 days')",
    )
    .bind(new_round_id()?)
    .bind(uuid)
    .bind(desired_target)
    .bind(desired_reward)
    .bind(level)
    .bind(desired_kind)
    .execute(&mut **tx)
    .await
    .map_err(|e| market_db(e))?;
    Ok(())
}
pub(crate) async fn economy_session(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(mut body): Json<EconomyPlayerInput>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    normalize_economy_player(&mut body)?;
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    review_economy_tx(&mut tx).await?;
    grant_starter(&mut tx, &body.uuid, &body.username).await?;
    expire_player_contracts(&mut tx, &body.uuid).await?;
    reconcile_starter_contract(&mut tx, &body.uuid).await?;
    let view = contract_view(&mut tx, &body.uuid).await?;
    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(Json(view))
}

pub(crate) fn zero_quest_counter(value: &i32) -> bool {
    *value == 0
}
pub(crate) const STARTER_QUEST_COUNT: i32 = 36;
pub(crate) const STARTER_QUESTS: [(&str, i32, i64); 36] = [
    ("starter_wood", 16, 150),
    ("starter_05", 32, 150),
    ("starter_07", 4, 150),
    ("starter_08", 2, 160),
    ("starter_09", 16, 175),
    ("starter_06", 16, 150),
    ("starter_bed", 1, 150),
    ("starter_private", 1, 300),
    ("starter_13", 16, 200),
    ("starter_iron", 10, 250),
    ("starter_14", 1, 200),
    ("starter_15", 4, 220),
    ("starter_25", 12, 300),
    ("starter_26", 8, 300),
    ("starter_27", 12, 325),
    ("starter_28", 12, 325),
    ("starter_29", 4, 400),
    ("starter_36", 24, 600),
    ("starter_23", 16, 250),
    ("starter_18", 8, 250),
    ("starter_17", 12, 220),
    ("starter_11", 16, 190),
    ("starter_19", 32, 250),
    ("starter_12", 16, 200),
    ("starter_10", 8, 175),
    ("starter_20", 6, 250),
    ("starter_21", 6, 275),
    ("starter_22", 32, 275),
    ("starter_24", 1, 300),
    ("starter_16", 5, 220),
    ("starter_30", 1, 425),
    ("starter_32", 8, 450),
    ("starter_31", 3, 425),
    ("starter_33", 16, 450),
    ("starter_34", 15, 500),
    ("starter_35", 10, 500),
];
pub(crate) fn is_daily_quest_kind(kind: &str) -> bool {
    matches!(
        kind,
        "hunting" | "fishing" | "farming" | "mining" | "lumberjack" | "smelting" | "ranching"
    )
}
pub(crate) fn starter_quest_by_step(step: i32) -> (&'static str, i32, i64) {
    let idx = usize::try_from((step - 1).clamp(0, STARTER_QUEST_COUNT - 1)).unwrap_or(0);
    STARTER_QUESTS[idx]
}
pub(crate) fn starter_quest_step_of(kind: &str) -> Option<(i32, i32, i64)> {
    STARTER_QUESTS
        .iter()
        .position(|(k, _, _)| *k == kind)
        .map(|idx| (idx as i32 + 1, STARTER_QUESTS[idx].1, STARTER_QUESTS[idx].2))
}
pub(crate) fn is_valid_quest_kind(kind: &str) -> bool {
    is_daily_quest_kind(kind) || starter_quest_step_of(kind).is_some()
}
#[derive(serde::Deserialize, serde::Serialize)]
pub(crate) struct EconomyDay {
    pub(crate) day: String,
    pub(crate) active_seconds: i32,
    pub(crate) kills: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    pub(crate) fish_caught: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    pub(crate) crops_harvested: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    pub(crate) iron_mined: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    pub(crate) iron_smelted: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    pub(crate) wood_collected: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    pub(crate) bed_used: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    pub(crate) private_placed: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    pub(crate) smelted_any: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    pub(crate) ranching_actions: i32,
    #[serde(default, skip_serializing_if = "zero_quest_counter")]
    pub(crate) starter_progress: i32,
    pub(crate) contract_id: Option<String>,
}
#[derive(serde::Deserialize, serde::Serialize)]
pub(crate) struct EconomyReport {
    pub(crate) id: String,
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) days: Vec<EconomyDay>,
}
pub(crate) async fn report_economy(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<EconomyReport>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.id)
        || !is_uuid(&body.uuid)
        || !is_minecraft_username(&body.username)
        || body.days.is_empty()
        || body.days.len() > 1000
        || body.days.iter().any(|d| {
            !(0..=86400).contains(&d.active_seconds)
                || [
                    d.kills,
                    d.fish_caught,
                    d.crops_harvested,
                    d.iron_mined,
                    d.iron_smelted,
                    d.wood_collected,
                    d.bed_used,
                    d.private_placed,
                    d.smelted_any,
                    d.ranching_actions,
                    d.starter_progress,
                ]
                .iter()
                .any(|v| !(0..=10000).contains(v))
                || (d.day.len() != 10
                    || !d.day.bytes().enumerate().all(|(i, c)| {
                        if i == 4 || i == 7 {
                            c == b'-'
                        } else {
                            c.is_ascii_digit()
                        }
                    }))
                || d.contract_id.as_ref().is_some_and(|s| !is_uuid(s))
        })
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let hash = hash_token(&serde_json::to_string(&body).map_err(|_| StatusCode::BAD_REQUEST)?);
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    let inserted = sqlx::query(
        "INSERT INTO economy_reports(id,payload_hash) VALUES($1,$2) ON CONFLICT DO NOTHING",
    )
    .bind(&body.id)
    .bind(&hash)
    .execute(&mut *tx)
    .await
    .map_err(|e| market_db(e))?
    .rows_affected();
    if inserted == 0 {
        let existing: String =
            sqlx::query_scalar("SELECT payload_hash FROM economy_reports WHERE id=$1")
                .bind(&body.id)
                .fetch_one(&mut *tx)
                .await
                .map_err(|e| market_db(e))?;
        return if existing == hash {
            Ok(Json(serde_json::json!({"replayed": true})))
        } else {
            Err(StatusCode::CONFLICT)
        };
    }
    review_economy_tx(&mut tx).await?;
    grant_starter(&mut tx, &body.uuid, &body.username).await?;
    let mut completed_contracts = Vec::new();
    for day in &body.days {
        let valid: bool = sqlx::query_scalar("SELECT $1::date<=current_date")
            .bind(&day.day)
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| StatusCode::BAD_REQUEST)?;
        if !valid {
            return Err(StatusCode::BAD_REQUEST);
        }
        sqlx::query("INSERT INTO economy_activity(uuid,day,active_seconds) VALUES($1,$2::date,$3) ON CONFLICT(uuid,day) DO UPDATE SET active_seconds=least(86400,economy_activity.active_seconds+EXCLUDED.active_seconds)")
            .bind(&body.uuid).bind(&day.day).bind(day.active_seconds).execute(&mut *tx).await.map_err(|e| market_db(e))?;
        if let Some(id) = &day.contract_id {
            // Reports can arrive late, but only kills measured during the accepted
            // contract's UTC day range can advance it. Plugin also checks exact expiry.
            let row = sqlx::query(
                "UPDATE economy_contracts SET
                    progress = least(target, progress + CASE kind
                        WHEN 'hunting' THEN $3
                        WHEN 'fishing' THEN $5
                        WHEN 'farming' THEN $6
                        WHEN 'mining' THEN $7
                        WHEN 'lumberjack' THEN $9
                        WHEN 'smelting' THEN $12
                        WHEN 'ranching' THEN $13
                        WHEN 'starter_wood' THEN $9
                        WHEN 'starter_bed' THEN $10
                        WHEN 'starter_iron' THEN $7
                        WHEN 'starter_private' THEN $11
                        ELSE $14
                    END),
                    secondary_progress = least(target, secondary_progress + CASE WHEN kind='starter_iron' THEN $8 ELSE 0 END)
                WHERE id=$1 AND uuid=$2 AND status='active' AND (kind LIKE 'starter_%' OR $4::date BETWEEN created_at::date AND expires_at::date)
                RETURNING kind,target,progress,secondary_progress,reward,budget_day::text AS budget_day,reward_iron,reward_bread,reward_xp"
            )
            .bind(id)
            .bind(&body.uuid)
            .bind(day.kills)
            .bind(&day.day)
            .bind(day.fish_caught)
            .bind(day.crops_harvested)
            .bind(day.iron_mined)
            .bind(day.iron_smelted)
            .bind(day.wood_collected)
            .bind(day.bed_used)
            .bind(day.private_placed)
            .bind(day.smelted_any)
            .bind(day.ranching_actions)
            .bind(day.starter_progress)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| market_db(e))?;
            if let Some(row) = row {
                let kind = row.get::<String, _>("kind");
                let target = row.get::<i32, _>("target");
                let progress = row.get::<i32, _>("progress");
                let secondary = row.get::<i32, _>("secondary_progress");
                let completed = progress == target && (kind != "starter_iron" || secondary == target);
                if completed {
                    let reward: i64 = row.get("reward");
                    coin_reason(&mut tx, "quest_reward", id).await?;
                    if reward > 0 {
                        credit_coins(&mut tx, &body.uuid, reward).await?;
                    }
                    if let Some(day) = row.get::<Option<String>, _>("budget_day") {
                        if reward > 0 {
                            sqlx::query("UPDATE economy_allowances SET reserved=reserved-$3,paid=paid+$3 WHERE day=$1::date AND uuid=$2").bind(&day).bind(&body.uuid).bind(reward).execute(&mut *tx).await.map_err(|e| market_db(e))?;
                            sqlx::query("UPDATE economy_budgets SET reserved=reserved-$2,issued=issued+$2 WHERE day=$1::date").bind(&day).bind(reward).execute(&mut *tx).await.map_err(|e| market_db(e))?;
                        }
                    }
                    let iron: i32 = row.get("reward_iron");
                    let bread: i32 = row.get("reward_bread");
                    let xp: i32 = row.get("reward_xp");
                    if iron + bread + xp > 0 {
                        sqlx::query("INSERT INTO economy_tasks(id,uuid,kind,contract_id,iron,bread,xp) VALUES($1,$2,'reward',$1,$3,$4,$5)").bind(id).bind(&body.uuid).bind(iron).bind(bread).bind(xp).execute(&mut *tx).await.map_err(|e| market_db(e))?;
                    }
                    let (is_starter, next_step, starter_done) = match starter_quest_step_of(&kind) {
                        Some((step, _, _)) => (true, step + 1, step >= STARTER_QUEST_COUNT),
                        None => (false, 1, false),
                    };
                    sqlx::query(
                        "UPDATE economy_players SET
                            quest_earned = quest_earned + $2,
                            contracts_completed = contracts_completed + 1,
                            starter_step = CASE WHEN $3 THEN greatest(starter_step, $4) ELSE starter_step END,
                            starter_completed = starter_completed OR $5
                         WHERE uuid = $1",
                    )
                    .bind(&body.uuid)
                    .bind(reward)
                    .bind(is_starter)
                    .bind(next_step)
                    .bind(starter_done)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| market_db(e))?;
                    sqlx::query("UPDATE economy_contracts SET status='paid' WHERE id=$1")
                        .bind(id)
                        .execute(&mut *tx)
                        .await
                        .map_err(|e| market_db(e))?;
                    completed_contracts.push(serde_json::json!({
                        "id": id,
                        "kind": kind,
                        "reward": reward
                    }));
                    if is_starter && !starter_done {
                        reconcile_starter_contract(&mut tx, &body.uuid).await?;
                    }
                }
            }
        }
    }
    let active_contract = contract_view(&mut tx, &body.uuid).await?;
    let coins: i64 = sqlx::query_scalar("SELECT coalesce(coins, 0) FROM player_stats WHERE uuid=$1")
        .bind(&body.uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| market_db(e))?
        .unwrap_or(0);
    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(Json(serde_json::json!({
        "completed": completed_contracts,
        "active_contract": active_contract,
        "coins": coins
    })))
}
pub(crate) fn contract_terms(earned: i64, level: i32) -> (i32, i64) {
    let excess = (earned - 100_000).max(0) as i128;
    let target = (10 + earned as i128 / 5000 + excess * excess / 1_000_000_000).min(2000) as i32;
    let reward = if earned < 10_000 {
        500
    } else {
        500 * (10_000 - i64::from(level) * 1000) / 10_000
    };
    (target, reward)
}
pub(crate) fn quest_target(kind: &str, hunting: i32) -> i32 {
    if let Some((_, target, _)) = starter_quest_step_of(kind) {
        return target;
    }
    match kind {
        "fishing" => (hunting + 1) / 2,
        "farming" => (hunting * 16 + 9) / 10,
        "mining" => (hunting * 12 + 5) / 10,
        "lumberjack" => (hunting * 20 + 5) / 10,
        "smelting" => (hunting * 16 + 5) / 10,
        "ranching" => (hunting * 6 + 5) / 10,
        _ => hunting,
    }
}
pub(crate) async fn contract_view(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    uuid: &str,
) -> Result<serde_json::Value, StatusCode> {
    let row=sqlx::query("SELECT id,kind,target,progress,secondary_progress,reward,reward_iron,reward_bread,reward_xp,status,extract(epoch FROM expires_at)::bigint AS expires FROM economy_contracts WHERE uuid=$1 ORDER BY (status = 'active') DESC, created_at DESC, id DESC LIMIT 1")
        .bind(uuid).fetch_optional(&mut **tx).await.map_err(|e| market_db(e))?;
    Ok(row.map(|r|serde_json::json!({"id":r.get::<String,_>("id"),"kind":r.get::<String,_>("kind"),"target":r.get::<i32,_>("target"),"progress":r.get::<i32,_>("progress"),"secondary_progress":r.get::<i32,_>("secondary_progress"),"reward":r.get::<i64,_>("reward"),"status":r.get::<String,_>("status"),"expires":r.get::<i64,_>("expires"),"iron":r.get::<i32,_>("reward_iron"),"bread":r.get::<i32,_>("reward_bread"),"xp":r.get::<i32,_>("reward_xp")})).unwrap_or(serde_json::Value::Null))
}
#[derive(serde::Deserialize)]
pub(crate) struct ContractInput {
    pub(crate) uuid: String,
    pub(crate) username: String,
    #[serde(default)]
    pub(crate) start: bool,
    #[serde(default)]
    pub(crate) kind: Option<String>,
}
pub(crate) async fn economy_contract(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<ContractInput>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid) || !is_minecraft_username(&body.username) {
        return Err(StatusCode::BAD_REQUEST);
    }
    if body
        .kind
        .as_deref()
        .is_some_and(|kind| !is_valid_quest_kind(kind))
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    review_economy_tx(&mut tx).await?;
    grant_starter(&mut tx, &body.uuid, &body.username).await?;
    expire_player_contracts(&mut tx, &body.uuid).await?;
    reconcile_starter_contract(&mut tx, &body.uuid).await?;
    let active: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM economy_contracts WHERE uuid=$1 AND status='active')",
    )
    .bind(&body.uuid)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;
    if body.start && !active {
        let player = sqlx::query(
            "SELECT quest_earned,contracts_completed,starter_completed,starter_step FROM economy_players WHERE uuid=$1",
        )
        .bind(&body.uuid)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;
        let starter_completed: bool = player.get("starter_completed");
        if starter_completed {
            let count: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM economy_contracts WHERE uuid=$1 AND created_at>=date_trunc('day',now()) AND kind NOT LIKE 'starter_%'",
            )
            .bind(&body.uuid)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| market_db(e))?;
            if count >= ECONOMY_DAILY_CONTRACT_LIMIT {
                return Err(StatusCode::TOO_MANY_REQUESTS);
            }
        }
        let level = economy_policy(&mut *tx).await?.level;
        let (hunting_target, base_reward) = contract_terms(player.get("quest_earned"), level);
        let kind = if starter_completed {
            let requested = body.kind.as_deref().unwrap_or("hunting");
            if is_daily_quest_kind(requested) {
                requested
            } else {
                "hunting"
            }
        } else {
            starter_quest_by_step(player.get::<i32, _>("starter_step")).0
        };
        let target = quest_target(kind, hunting_target);
        let remaining: Option<i64> = ensure_newcomer_allowance(&mut tx, &body.uuid).await?;
        let reward = if let Some((_, _, starter_coin_reward)) = starter_quest_step_of(kind) {
            starter_coin_reward
        } else {
            base_reward.min(remaining.unwrap_or(0))
        };
        if reward == 0 && !kind.starts_with("starter_") {
            return Err(StatusCode::PAYMENT_REQUIRED);
        }
        if !kind.starts_with("starter_") && remaining.is_some() && reward > 0 {
            sqlx::query("UPDATE economy_allowances SET reserved=reserved+$2 WHERE day=current_date AND uuid=$1").bind(&body.uuid).bind(reward).execute(&mut *tx).await.map_err(|e| market_db(e))?;
            // The newcomer minimum is promised on top of the day's fair shares, so a
            // small budget grows by exactly what is reserved beyond it. Allowances
            // still bound every player, and with them the day's total issuance.
            sqlx::query("UPDATE economy_budgets SET budget=greatest(budget,reserved+issued+$1),reserved=reserved+$1 WHERE day=current_date")
                .bind(reward)
                .execute(&mut *tx)
                .await
                .map_err(|e| market_db(e))?;
        }
        if kind.starts_with("starter_") {
            sqlx::query("INSERT INTO economy_contracts(id,uuid,target,reward,policy_level,budget_day,kind,expires_at) VALUES($1,$2,$3,$4,$5,NULL,$6,now()+interval '365 days')")
                .bind(new_round_id()?).bind(&body.uuid).bind(target).bind(reward).bind(level).bind(kind).execute(&mut *tx).await.map_err(|e| market_db(e))?;
        } else {
            sqlx::query("INSERT INTO economy_contracts(id,uuid,target,reward,policy_level,budget_day,kind) VALUES($1,$2,$3,$4,$5,current_date,$6)")
                .bind(new_round_id()?).bind(&body.uuid).bind(target).bind(reward).bind(level).bind(kind).execute(&mut *tx).await.map_err(|e| market_db(e))?;
        }
    }
    let view = contract_view(&mut tx, &body.uuid).await?;
    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(Json(view))
}
#[derive(serde::Deserialize)]
pub(crate) struct QuestsOverviewInput {
    pub(crate) uuid: String,
    pub(crate) username: String,
}
pub(crate) async fn economy_quests_overview(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<QuestsOverviewInput>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.uuid) || !is_minecraft_username(&body.username) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    review_economy_tx(&mut tx).await?;
    grant_starter(&mut tx, &body.uuid, &body.username).await?;
    expire_player_contracts(&mut tx, &body.uuid).await?;
    reconcile_starter_contract(&mut tx, &body.uuid).await?;

    let player = sqlx::query(
        "SELECT quest_earned, contracts_completed, starter_completed, starter_step FROM economy_players WHERE uuid=$1",
    )
    .bind(&body.uuid)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;

    let coins: i64 = sqlx::query_scalar("SELECT coalesce(coins, 0) FROM player_stats WHERE uuid=$1")
        .bind(&body.uuid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| market_db(e))?
        .unwrap_or(0);
    let earned: i64 = player.get("quest_earned");
    let starter_completed: bool = player.get("starter_completed");
    let starter_step: i32 = player.get("starter_step");

    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM economy_contracts WHERE uuid=$1 AND created_at>=date_trunc('day',now()) AND kind NOT LIKE 'starter_%'",
    )
    .bind(&body.uuid)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;

    let level = economy_policy(&mut *tx).await?.level;
    let (hunting_target, base_reward) = contract_terms(earned, level);
    let remaining: Option<i64> = ensure_newcomer_allowance(&mut tx, &body.uuid).await?;

    let funded_reward = base_reward.min(remaining.unwrap_or(0));
    let active_contract = contract_view(&mut tx, &body.uuid).await?;

    tx.commit().await.map_err(|e| market_db(e))?;

    Ok(Json(serde_json::json!({
        "starter_completed": starter_completed,
        "starter_step": starter_step,
        "starter_total": STARTER_QUEST_COUNT,
        "daily_completed_today": count,
        "daily_limit": ECONOMY_DAILY_CONTRACT_LIMIT,
        "coins": coins,
        "reward": funded_reward,
        "base_reward": base_reward,
        "hunting_target": hunting_target,
        "fishing_target": quest_target("fishing", hunting_target),
        "farming_target": quest_target("farming", hunting_target),
        "mining_target": quest_target("mining", hunting_target),
        "lumberjack_target": quest_target("lumberjack", hunting_target),
        "smelting_target": quest_target("smelting", hunting_target),
        "ranching_target": quest_target("ranching", hunting_target),
        "active_contract": active_contract,
    })))
}
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct EconomyRepair {
    pub(crate) uuid: String,
    pub(crate) username: String,
    pub(crate) id: String,
    pub(crate) slot: i32,
    pub(crate) fingerprint: String,
    pub(crate) key: String,
    pub(crate) damage: i32,
    pub(crate) max_damage: i32,
    #[serde(default)]
    pub(crate) expected_price: i64,
    #[serde(default)]
    pub(crate) expected_units: i32,
    #[serde(default)]
    pub(crate) quote_expires: i64,
}
pub(crate) fn validate_repair(body: &EconomyRepair) -> Result<(), StatusCode> {
    if !is_uuid(&body.uuid)
        || !is_uuid(&body.id)
        || !is_minecraft_username(&body.username)
        || !(0..=40).contains(&body.slot)
        || !is_repairable_key(&body.key)
        || body.fingerprint.len() != 64
        || !body
            .fingerprint
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        || !(1..=10000).contains(&body.max_damage)
        || body.damage <= 0
        || body.damage > body.max_damage
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(())
}
pub(crate) async fn repair_used(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    uuid: &str,
) -> Result<i32, StatusCode> {
    sqlx::query_scalar("SELECT coalesce(sum(repair_units),0)::int FROM economy_tasks WHERE uuid=$1 AND kind='repair' AND status<>'conflict' AND created_at>=date_trunc('day',now())")
        .bind(uuid).fetch_one(&mut **tx).await.map_err(|e| market_db(e))
}
pub(crate) async fn repair_quote(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<EconomyRepair>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    validate_repair(&body)?;
    let unit_price = repair_unit_price(&body.key).ok_or(StatusCode::BAD_REQUEST)?;
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    lock_economy(&mut tx).await?;
    let units = repair_units(
        body.damage,
        body.max_damage,
        repair_used(&mut tx, &body.uuid).await?,
    );
    if units == 0 {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    let expires: i64 = sqlx::query_scalar("SELECT extract(epoch FROM now())::bigint+60")
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;
    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(Json(
        serde_json::json!({"price":i64::from(units)*unit_price,"unit_price":unit_price,"units":units,"quote_expires":expires,"wallet_reserve":ECONOMY_SERVICE_RESERVE}),
    ))
}
pub(crate) async fn buy_repair(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<EconomyRepair>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    validate_repair(&body)?;
    let unit_price = repair_unit_price(&body.key).ok_or(StatusCode::BAD_REQUEST)?;
    let hash = hash_token(&serde_json::to_string(&body).map_err(|_| StatusCode::BAD_REQUEST)?);
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    lock_economy(&mut tx).await?;
    // Receipt recovery precedes quote expiry: retry cannot buy another repair.
    if let Some(row) =
        sqlx::query("SELECT uuid,kind,payload_hash,status,price FROM economy_tasks WHERE id=$1")
            .bind(&body.id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| market_db(e))?
    {
        if row.get::<String, _>("uuid") != body.uuid
            || row.get::<String, _>("kind") != "repair"
            || row.get::<String, _>("payload_hash") != hash
        {
            return Err(StatusCode::CONFLICT);
        }
        return Ok(Json(
            serde_json::json!({"id":body.id,"status":row.get::<String,_>("status"),"price":row.get::<i64,_>("price")}),
        ));
    }
    let valid: bool = sqlx::query_scalar(
        "SELECT $1>=extract(epoch FROM now())::bigint AND $1<=extract(epoch FROM now())::bigint+60",
    )
    .bind(body.quote_expires)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;
    let units = repair_units(
        body.damage,
        body.max_damage,
        repair_used(&mut tx, &body.uuid).await?,
    );
    if !valid
        || units == 0
        || units != body.expected_units
        || body.expected_price != i64::from(units) * unit_price
    {
        return Err(StatusCode::PRECONDITION_FAILED);
    }
    if sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM economy_tasks WHERE uuid=$1 AND kind='repair' AND status='pending')").bind(&body.uuid).fetch_one(&mut *tx).await.map_err(|e| market_db(e))? {return Err(StatusCode::CONFLICT);}
    grant_starter(&mut tx, &body.uuid, &body.username).await?;
    coin_reason(&mut tx, "economy_service", &body.id).await?;
    let balance: Option<i64> = sqlx::query_scalar(
        "UPDATE player_stats SET coins=coins-$2 WHERE uuid=$1 AND coins>=$2+$3 RETURNING coins",
    )
    .bind(&body.uuid)
    .bind(body.expected_price)
    .bind(ECONOMY_SERVICE_RESERVE)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?;
    if balance.is_none() {
        return Err(StatusCode::PAYMENT_REQUIRED);
    }
    sqlx::query("INSERT INTO economy_tasks(id,uuid,kind,slot,fingerprint,item_key,damage,max_damage,repair_units,price,payload_hash) VALUES($1,$2,'repair',$3,$4,$5,$6,$7,$8,$9,$10)")
        .bind(&body.id).bind(&body.uuid).bind(body.slot).bind(&body.fingerprint).bind(&body.key).bind(body.damage).bind(body.max_damage).bind(units).bind(body.expected_price).bind(hash).execute(&mut *tx).await.map_err(|e| market_db(e))?;
    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(Json(
        serde_json::json!({"id":body.id,"status":"pending","price":body.expected_price}),
    ))
}
pub(crate) async fn unavailable_private_block_travel(headers: HeaderMap) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    // The private-block system is not implemented. Never debit for a missing destination.
    Err(StatusCode::SERVICE_UNAVAILABLE)
}
pub(crate) async fn sync_economy_tasks(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    require_service_token(&headers)?;
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    let rows=sqlx::query("SELECT * FROM (SELECT DISTINCT ON(uuid) * FROM economy_tasks WHERE status='pending' ORDER BY uuid,sequence) t ORDER BY last_checked_at NULLS FIRST,sequence LIMIT 25")
        .fetch_all(&mut *tx).await.map_err(|e| market_db(e))?;
    let mut tasks = Vec::new();
    for r in rows {
        let id: String = r.get("id");
        sqlx::query("UPDATE economy_tasks SET last_checked_at=now() WHERE id=$1")
            .bind(&id)
            .execute(&mut *tx)
            .await
            .map_err(|e| market_db(e))?;
        tasks.push(serde_json::json!({"id":id,"uuid":r.get::<String,_>("uuid"),"kind":r.get::<String,_>("kind"),"iron":r.get::<i32,_>("iron"),"bread":r.get::<i32,_>("bread"),"xp":r.get::<i32,_>("xp"),"slot":r.get::<Option<i32>,_>("slot"),"fingerprint":r.get::<Option<String>,_>("fingerprint"),"key":r.get::<Option<String>,_>("item_key"),"damage":r.get::<Option<i32>,_>("damage"),"max_damage":r.get::<Option<i32>,_>("max_damage"),"units":r.get::<i32,_>("repair_units")}));
    }
    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(Json(serde_json::Value::Array(tasks)))
}
#[derive(serde::Deserialize)]
pub(crate) struct EconomyTaskReport {
    pub(crate) id: String,
    pub(crate) uuid: String,
    pub(crate) status: String,
}
pub(crate) async fn report_economy_task(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    Json(body): Json<EconomyTaskReport>,
) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    if !is_uuid(&body.id)
        || !is_uuid(&body.uuid)
        || !matches!(body.status.as_str(), "done" | "conflict")
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut tx = pool.begin().await.map_err(|e| market_db(e))?;
    lock_economy(&mut tx).await?;
    let row = sqlx::query(
        "SELECT kind,status,price FROM economy_tasks WHERE id=$1 AND uuid=$2 FOR UPDATE",
    )
    .bind(&body.id)
    .bind(&body.uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| market_db(e))?
    .ok_or(StatusCode::NOT_FOUND)?;
    let status: String = row.get("status");
    if status != "pending" {
        return if status == body.status {
            Ok(StatusCode::OK)
        } else {
            Err(StatusCode::CONFLICT)
        };
    }
    if body.status == "conflict" {
        if row.get::<String, _>("kind") != "repair" {
            return Err(StatusCode::BAD_REQUEST);
        }
        coin_reason(&mut tx, "economy_service_refund", &body.id).await?;
        credit_coins(&mut tx, &body.uuid, row.get("price")).await?;
    }
    sqlx::query("UPDATE economy_tasks SET status=$2 WHERE id=$1")
        .bind(&body.id)
        .bind(&body.status)
        .execute(&mut *tx)
        .await
        .map_err(|e| market_db(e))?;
    tx.commit().await.map_err(|e| market_db(e))?;
    Ok(StatusCode::OK)
}
