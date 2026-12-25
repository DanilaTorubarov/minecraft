//! Test-only virtual world: there is no route, production RNG seed or real wallet.
//! Simulates the coin economy over a year with the production rules.

use crate::*;
use std::collections::BTreeMap;

const DAYS: usize = 365;
const SEEDS: [u64; 8] = [7, 19, 42, 101, 365, 2026, 65537, 99991];
const SCENARIOS: [&str; 12] = [
    "stable_20",
    "growth_5_to_20",
    "half_leave",
    "wealthy_return",
    "low_turnover",
    "heavy_minigames",
    "hoarders",
    "alternate_accounts",
    "item_shortage",
    "afk_accounts",
    "abundant_goods",
    "low_item_demand",
];

// Uncalibrated sensitivity envelope, not estimates of Minecraft productivity.
#[derive(Clone, Copy, Debug, serde::Serialize)]
struct Model {
    name: &'static str,
    iron_per_hour: i64,
    food_per_hour: i64,
    kills_per_minute: i64,
    iron_wear_per_hour: i64,
    // How players value a minute of their time, in percent of what a first
    // daily quest pays per minute. It sets the lowest price a seller accepts
    // and the highest a buyer pays. Unmeasured; see TIME_VALUE_SENSITIVITY.
    time_value_percent: [i64; 2],
}
const MODELS: [Model; 5] = [
    Model {
        name: "reference",
        iron_per_hour: 24,
        food_per_hour: 12,
        kills_per_minute: 2,
        iron_wear_per_hour: 2,
        time_value_percent: [10, 100],
    },
    Model {
        name: "constrained_supply",
        iron_per_hour: 6,
        food_per_hour: 3,
        kills_per_minute: 2,
        iron_wear_per_hour: 2,
        time_value_percent: [10, 100],
    },
    Model {
        name: "productive_supply",
        iron_per_hour: 72,
        food_per_hour: 36,
        kills_per_minute: 2,
        iron_wear_per_hour: 2,
        time_value_percent: [10, 100],
    },
    Model {
        name: "slow_combat",
        iron_per_hour: 24,
        food_per_hour: 12,
        kills_per_minute: 1,
        iron_wear_per_hour: 2,
        time_value_percent: [10, 100],
    },
    Model {
        name: "high_wear",
        iron_per_hour: 24,
        food_per_hour: 12,
        kills_per_minute: 2,
        iron_wear_per_hour: 6,
        time_value_percent: [10, 100],
    },
];

const TIME_VALUE_SENSITIVITY: [Model; 2] = [
    Model { name: "cheap_time", time_value_percent: [5, 30], ..MODELS[0] },
    Model { name: "expensive_time", time_value_percent: [50, 150], ..MODELS[0] },
];

// Assumed minutes per starter quest at the reference rates, in the order of
// STARTER_QUESTS. Ore and Food scale with the model's gathering rates; Kills
// uses its combat rate. Rewards always come from the production table.
#[derive(Clone, Copy)]
enum Work { Fixed(i64), Ore(i64), Food(i64), Kills(i64), Iron }
use Work::{Fixed, Food, Iron, Kills, Ore};
const STARTER_WORK: [Work; STARTER_QUEST_COUNT as usize] = [
    Fixed(4), Fixed(3), Fixed(3), Fixed(2), Ore(10), Fixed(2), Fixed(8), Fixed(3), Ore(10),
    Iron, Fixed(2), Fixed(3), Ore(15), Ore(15), Ore(20), Fixed(3), Ore(30), Ore(10),
    Fixed(6), Kills(8), Fixed(8), Fixed(5), Fixed(6), Food(10), Food(8), Fixed(8),
    Fixed(8), Food(12), Fixed(15), Fixed(3), Fixed(3), Fixed(10), Fixed(25), Ore(15),
    Kills(15), Fixed(5),
];
const STARTER_SMELTING_MINUTES: i64 = 5;
// Placing a private core needs one bought first; four armor pieces need iron.
const STARTER_CORE_STEP: usize = 7;
const STARTER_IRON_STEP: usize = 9;
const STARTER_ARMOR_STEP: usize = 11;
const STARTER_ARMOR_IRON: i64 = 24;
fn div_up(value: i64, by: i64) -> i64 {
    (value + by - 1) / by
}
fn starter_minutes(step: usize, model: Model) -> i64 {
    match STARTER_WORK[step] {
        Fixed(minutes) => minutes,
        Ore(minutes) => div_up(minutes * MODELS[0].iron_per_hour, model.iron_per_hour),
        Food(minutes) => div_up(minutes * MODELS[0].food_per_hour, model.food_per_hour),
        Kills(kills) => contract_minutes(kills, model),
        Iron => div_up(600, model.iron_per_hour) + STARTER_SMELTING_MINUTES,
    }
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
struct Experiment {
    name: &'static str,
    recovery_days: i64,
    service_uptake_percent: u64,
    starter_materials: bool,
    travel_available: bool,
    production_timing: bool,
    // Whether coins spent on cores, pickaxes and raid items fund later quests.
    // Production counts only commission, repairs and casino losses.
    shops_fund_quests: bool,
}
const IMPLEMENTED: Experiment = Experiment { name: "implemented", recovery_days: ECONOMY_RECOVERY_DAYS, service_uptake_percent: 35, starter_materials: false, travel_available: false, production_timing: true, shops_fund_quests: false };
const EXPERIMENTS: [Experiment; 7] = [
    Experiment {
        name: "budget_30",
        recovery_days: 30,
        service_uptake_percent: 0,
        starter_materials: false,
        travel_available: true,
        production_timing: false,
        shops_fund_quests: true,
    },
    Experiment {
        name: "budget_60",
        recovery_days: 60,
        service_uptake_percent: 0,
        starter_materials: false,
        travel_available: true,
        production_timing: false,
        shops_fund_quests: true,
    },
    Experiment {
        name: "budget_120",
        recovery_days: 120,
        service_uptake_percent: 0,
        starter_materials: false,
        travel_available: true,
        production_timing: false,
        shops_fund_quests: true,
    },
    Experiment {
        name: "services_35",
        recovery_days: 60,
        service_uptake_percent: 35,
        starter_materials: false,
        travel_available: true,
        production_timing: false,
        shops_fund_quests: true,
    },
    Experiment {
        name: "services_70",
        recovery_days: 60,
        service_uptake_percent: 70,
        starter_materials: false,
        travel_available: true,
        production_timing: false,
        shops_fund_quests: true,
    },
    Experiment {
        name: "starter_materials",
        recovery_days: 60,
        service_uptake_percent: 35,
        starter_materials: true,
        travel_available: true,
        production_timing: false,
        shops_fund_quests: true,
    },
    // The live rules with one change, to show what that change alone does.
    Experiment { name: "shops_fund_quests", shops_fund_quests: true, ..IMPLEMENTED },
];
const TRAVEL_PRICE: i64 = ECONOMY_TRAVEL_PRICE;
const REPAIR_PRICE: i64 = ECONOMY_REPAIR_PRICE;
const PRIVATE_PRICES: [i64; 3] = PRIVATE_BLOCK_PRICES;
const PICKAXE_PRICES: [i64; 4] = MINER_PICKAXE_PRICES;
const BREACH_PRICE: i64 = BREACH_CHARGE_PRICE;
const TNT_PRICE: i64 = RAID_TNT_PRICE;
const SERVICE_RESERVE: i64 = ECONOMY_SERVICE_RESERVE;
const NEWCOMER_DAYS: usize = ECONOMY_NEWCOMER_DAYS as usize;
const MAX_DAILY_ALLOWANCE: i64 = ECONOMY_MAX_ALLOWANCE;

// Production arithmetic is shared; historical candidates also explore same-day grants.
fn issuance_budget(
    policy: EconomyControl,
    burn_ema: i64,
    grants: i64,
    previous: i64,
    eligible: usize,
    recovery: i64,
) -> i64 {
    daily_issuance_budget(policy, burn_ema, grants, previous, eligible, recovery)
}
fn allocate_budget(budget: i64, eligible: &[bool], newcomers: &[bool], rotation: usize) -> Vec<i64> {
    fair_economy_allowances(budget, eligible, newcomers, rotation)
}
fn experimental_goods(a: &Agent, experiment: Option<Experiment>) -> [i64; 2] {
    if !experiment.is_some_and(|e| e.starter_materials) { return [0; 2]; }
    let (iron, bread, _) = legacy_starter_contract_items(a.contracts_done, !a.has_kit);
    [i64::from(iron), i64::from(bread) / i64::from(ECONOMY_STARTER_BREAD)]
}
fn progression_unlocked(a: &Agent) -> bool {
    a.contracts_done >= 10 && a.mining_minutes >= 120
}

/// SplitMix64 v1, specified here rather than depending on rand's changing defaults.
struct SimRng(u64);
impl SimRng {
    fn below(&mut self, bound: u64) -> Result<u64, StatusCode> {
        assert!(bound > 0);
        let accepted = u64::MAX - u64::MAX % bound;
        loop {
            self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
            let mut n = self.0;
            n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
            n ^= n >> 31;
            if n < accepted {
                return Ok(n % bound);
            }
        }
    }
    fn n(&mut self, bound: u64) -> u64 {
        self.below(bound).unwrap()
    }
}

#[derive(Clone)]
struct Agent {
    kind: usize, // newcomer/casual/regular/dedicated/trader/gambler/hoarder
    joined: usize,
    one_day: bool,
    balance: i64,
    earned: i64,
    grant_count: usize,
    activity: [i64; 14],
    stock: [i64; 2], // tradable iron, food bundles, after personal reserves
    asks: [i64; 2],
    sold: [i64; 2],
    kit_iron: i64,
    kit_food: i64,
    has_kit: bool,
    kit_day: Option<usize>,
    axe_day: Option<usize>,
    axe_minutes: Option<i64>,
    kit_minutes: Option<i64>,
    active_minutes: i64,
    skill_pct: i64,
    production_remainder: [i64; 2],
    wear_remainder: [i64; 2],
    needs: [i64; 2],
    contracts_done: i64,
    mining_minutes: i64,
    time_position: i64, // place inside the model's time_value_percent range
    cost: [i64; 2],     // coins the player's own time makes one unit worth today
    starter_step: usize,
    starter_minutes: i64,
    starter_mined: i64,
    minefall_streak: i32,
    minefall_streak_min_bet: i64,
    private_blocks: usize,
    pickaxe_tier: usize,
}
impl Agent {
    fn new(kind: usize, joined: usize, rng: &mut SimRng) -> Self {
        Self {
            kind,
            joined,
            one_day: false,
            balance: ECONOMY_STARTER_GRANT,
            earned: 0,
            grant_count: 1,
            activity: [0; 14],
            stock: [0; 2],
            asks: [0; 2],
            sold: [0; 2],
            kit_iron: 0,
            kit_food: 0,
            has_kit: false,
            kit_day: None,
            axe_day: None,
            axe_minutes: None,
            kit_minutes: None,
            active_minutes: 0,
            skill_pct: 75 + rng.n(51) as i64,
            time_position: rng.n(101) as i64,
            cost: [1; 2],
            production_remainder: [0; 2],
            wear_remainder: [0; 2],
            needs: [27, 1],
            contracts_done: 0,
            mining_minutes: 0,
            starter_step: 0,
            starter_minutes: 0,
            starter_mined: 0,
            minefall_streak: 0,
            minefall_streak_min_bet: i64::MAX,
            private_blocks: 0,
            pickaxe_tier: 0,
        }
    }
    fn milestones(&mut self, day: usize) {
        if self.kit_iron >= 3 && self.axe_day.is_none() {
            self.axe_day = Some(day);
            self.axe_minutes = Some(self.active_minutes);
        }
        if self.kit_iron >= 27 && self.kit_food >= 1 && !self.has_kit {
            self.has_kit = true;
            self.kit_day = Some(day);
            self.kit_minutes = Some(self.active_minutes);
        }
    }
    fn use_goods(&mut self, good: usize, amount: i64) {
        self.needs[good] -= amount;
        if !self.has_kit {
            if good == 0 {
                self.kit_iron += amount;
            } else {
                self.kit_food += amount;
            }
        }
    }
    fn onboarded(&self) -> bool {
        self.starter_step >= STARTER_QUESTS.len()
    }
    /// Coins a player keeps aside until the required private core is placed.
    fn core_reserve(&self) -> i64 {
        if self.starter_step <= STARTER_CORE_STEP && self.private_blocks == 0 {
            PRIVATE_PRICES[0]
        } else {
            0
        }
    }
    /// What one minute of this player's time is worth to them, in coins.
    fn wage(&self, model: Model) -> f64 {
        let [low, high] = model.time_value_percent;
        let percent = low as f64 + (high - low) as f64 * self.time_position as f64 / 100.0;
        let (kills, reward) = contract_terms(0, 0);
        reward as f64 / contract_minutes(i64::from(kills), model) as f64 * percent / 100.0
    }
    /// Today's own cost of one unit. Nobody sells below it: they would rather
    /// keep the time. Nobody buys above it: they would rather gather.
    fn price_own_time(&mut self, rates: [i64; 2], model: Model) {
        let wage = self.wage(model);
        self.cost = rates.map(|rate| (wage * 6000.0 / rate as f64).ceil().max(1.0) as i64);
        for good in 0..2 {
            self.asks[good] = self.asks[good].max(self.cost[good]);
        }
    }
    fn qualifies(&self) -> bool {
        EconomyActivityRules::default().qualifies(&self.activity)
    }
}
#[derive(Default, serde::Serialize)]
struct Accounting {
    opening: i64,
    grants: i64,
    starter_quests: i64,
    starter_steps: usize,
    quests: i64,
    stakes: i64,
    payouts: i64,
    commission: i64,
    services: i64,
    travel_uses: usize,
    repaired_iron: i64,
    contract_goods: [i64; 2],
    trade_volume: i64,
    trades: usize,
    rounds: usize,
    contracts: usize,
    quest_minutes: i64,
    gathering_minutes: i64,
    // Play time spent on neither quests nor tradable goods.
    own_time_minutes: i64,
    minefall_rounds: usize,
    self_supplied: [i64; 2],
    produced: [i64; 2],
    consumed: [i64; 2],
    private_blocks_bought: usize,
    private_block_coins: i64,
    pickaxes_bought: usize,
    pickaxe_coins: i64,
    raid_items_bought: usize,
    raid_item_coins: i64,
}
#[derive(Debug, Clone, serde::Serialize, PartialEq)]
struct Day {
    day: usize,
    identities: usize,
    present: usize,
    qualified: i64,
    total_money: i64,
    active_money: i64,
    target: i64,
    level: i32,
    fee_bps: i32,
    issued: i64, // daily quests, paid from the budget
    starter_issued: i64, // starter quests, outside the budget
    casino_pool: i64,
    net_games: i64,
    fees: i64,
    trade_volume: i64,
    median_balance: i64,
    top_tenth_share: f64,
    starter_quote: Option<i64>,
    beginner_minutes: Option<i64>,
    beginner_days: Option<usize>,
    beginner_beyond_year: bool,
    iron_sale_price: Option<i64>,
    food_sale_price: Option<i64>,
    axes_owned: usize,
    kits_owned: usize,
    unmet_iron: i64,
    quest_minutes: i64,
    gathering_minutes: i64,
    own_time_minutes: i64,
    issuance_budget: Option<i64>,
    unused_allowance: Option<i64>,
    newcomer_issued: i64,
    services: i64,
    progression_unlocked: usize,
    fresh_daily_allowance: Option<i64>,
}
#[derive(serde::Serialize)]
struct Run {
    scenario: String,
    model: Model,
    mode: String,
    experiment: Option<Experiment>,
    seed: u64,
    accounting: Accounting,
    days: Vec<Day>,
    acceptance: Acceptance,
    late_newcomers: usize,
    late_newcomers_with_kit: usize,
    newcomer_cohorts: Vec<Cohort>,
}
#[derive(serde::Serialize)]
struct Cohort {
    joined_day: usize,
    players: usize,
    axes: usize,
    kits: usize,
    kits_within_60_minutes: usize,
    // Completion-only quantiles are always accompanied by censored counts.
    incomplete: usize,
    axe_active_minutes_p90: Option<i64>,
    kit_active_minutes_p90: Option<i64>,
    kit_calendar_days_p90: Option<i64>,
}
fn percentile(mut values: Vec<i64>) -> Option<i64> {
    values.sort_unstable();
    (!values.is_empty()).then(|| values[((values.len() - 1) * 90 + 99) / 100])
}
fn cohort(agents: &[Agent], joined: usize) -> Cohort {
    let group: Vec<_> = agents
        .iter()
        .filter(|a| a.joined == joined && !a.one_day)
        .collect();
    let kits = group.iter().filter(|a| a.has_kit).count();
    Cohort {
        joined_day: joined + 1,
        players: group.len(),
        axes: group.iter().filter(|a| a.axe_day.is_some()).count(),
        kits,
        kits_within_60_minutes: group
            .iter()
            .filter(|a| a.kit_minutes.is_some_and(|m| m <= 60))
            .count(),
        incomplete: group.len() - kits,
        axe_active_minutes_p90: percentile(
            group.iter().filter_map(|a| a.axe_minutes).collect(),
        ),
        kit_active_minutes_p90: percentile(
            group.iter().filter_map(|a| a.kit_minutes).collect(),
        ),
        kit_calendar_days_p90: percentile(
            group
                .iter()
                .filter_map(|a| a.kit_day.map(|d| (d - joined + 1) as i64))
                .collect(),
        ),
    }
}
#[derive(Default, serde::Serialize)]
struct Acceptance {
    tail_money_ratio: Option<f64>,
    tail_basket_availability: f64,
    tail_beginner_minutes_p90: Option<i64>,
    tail_beginner_beyond_year_days: usize,
    money_target_met: bool,
    starter_affordability_met: bool,
}
fn present(scenario: &str, id: usize, day: usize, joined: usize, one_day: bool) -> bool {
    if day < joined {
        return false;
    }
    if scenario == "half_leave" && day >= 120 && id < 10 {
        return false;
    }
    if scenario == "wealthy_return" && id < 3 && (45..240).contains(&day) {
        return false;
    }
    if one_day && day != joined {
        return false;
    }
    if day >= 300 && (17..20).contains(&id) {
        return false;
    }
    true
}
fn minutes(kind: usize) -> i64 {
    [30, 20, 60, 120, 60, 90, 90][kind]
}

// A hypothetical fresh player: the real grant, the real starter quests in order,
// then daily quests. It buys the basket with those coins and mines iron itself only
// where the armor quest needs more than it can pay for. Prices, level and allowance are held at today's values;
// this is an affordability probe, not additional coins in the simulated world.
fn affordability(
    price: i64,
    level: i32,
    model: Model,
    allowance: Option<i64>,
) -> Option<(i64, usize)> {
    let (mut balance, mut earned, mut time) = (ECONOMY_STARTER_GRANT, 0, 0);
    if balance >= price {
        return Some((0, 0));
    }
    let mut owed = price;
    let session = minutes(0);
    for (step, &(_, _, reward)) in STARTER_QUESTS.iter().enumerate() {
        if step == STARTER_CORE_STEP {
            balance -= PRIVATE_PRICES[0];
        } else if step == STARTER_ARMOR_STEP {
            let unit = div_up(price, 28); // 27 iron and one food bundle
            let bought = (balance / unit).min(STARTER_ARMOR_IRON);
            balance -= bought * unit;
            time += div_up((STARTER_ARMOR_IRON - bought) * 60, model.iron_per_hour);
            owed = (owed - STARTER_ARMOR_IRON * unit).max(0);
        }
        if balance < 0 {
            return None;
        }
        time += starter_minutes(step, model);
        balance += reward;
        earned += reward;
        // The core must be paid for before the quest after it counts as spare.
        let kept = if step < STARTER_CORE_STEP { PRIVATE_PRICES[0] } else { 0 };
        if balance - kept >= owed {
            return Some((time, div_up(time, session) as usize));
        }
    }
    for day in div_up(time, session) as usize + 1..=DAYS {
        let mut left = allowance.unwrap_or(i64::MAX);
        for _ in 0..ECONOMY_DAILY_CONTRACT_LIMIT {
            let (kills, base) = contract_terms(earned, level);
            let reward = base.min(left);
            if reward == 0 {
                break;
            }
            time += contract_minutes(i64::from(kills), model);
            balance += reward;
            earned += reward;
            left -= reward;
            if balance >= owed {
                return Some((time, day));
            }
        }
    }
    None
}
fn contract_minutes(kills: i64, model: Model) -> i64 {
    3 + (kills + model.kills_per_minute - 1) / model.kills_per_minute
}
// A unit for private use is worth the player's own time, or the market price when
// that is lower, affordable and in stock. Sale value uses the player's posted
// price and the lagged, observed sell-through. Agents never inspect future
// transactions or unopened minigame cells.
fn gather_choice(
    a: &Agent,
    rates: [i64; 2],
    sell_through: [f64; 2],
    market: [Option<i64>; 2],
    bps: i32,
) -> (usize, f64) {
    (0..2)
        .map(|g| {
            let unit = if a.needs[g] > 0 {
                market[g]
                    .filter(|&price| a.balance - a.core_reserve() >= price * a.needs[g])
                    .map_or(a.cost[g], |price| price.min(a.cost[g])) as f64
            } else {
                a.asks[g] as f64 * sell_through[g] * (1.0 - f64::from(bps) / 10000.0)
            };
            (g, rates[g] as f64 / 6000.0 * unit)
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap()
}
fn gathering_rates(
    model: Model,
    kind: usize,
    skill: i64,
    weather: i64,
    supply: i64,
    scarcity: i64,
) -> [i64; 2] {
    let specialty = if kind == 4 { 150 } else { 100 };
    [model.iron_per_hour, model.food_per_hour].map(|rate| {
        (rate * 100 * supply * skill * specialty * weather / 1_000_000 / scarcity).max(1)
    })
}
fn produce_minute(remainder: &mut i64, hundredths_per_hour: i64) -> i64 {
    *remainder += hundredths_per_hour;
    let units = *remainder / 6000;
    *remainder %= 6000;
    units
}
fn prefer_contract(reward: i64, duration: i64, gathering_value: f64) -> bool {
    reward as f64 / duration as f64 >= gathering_value
}
fn quote(agents: &[Agent], present: &[bool]) -> Option<i64> {
    let mut total = 0;
    for (good, required) in [(0, 27), (1, 1)] {
        let mut offers: Vec<(i64, i64)> = agents
            .iter()
            .zip(present)
            .filter(|(_, p)| **p)
            .filter(|(a, _)| a.stock[good] > 0)
            .map(|(a, _)| (a.asks[good], a.stock[good]))
            .collect();
        offers.sort_unstable();
        let mut remaining = required;
        for (price, stock) in offers {
            let amount = remaining.min(stock);
            total += amount * price;
            remaining -= amount;
            if remaining == 0 {
                break;
            }
        }
        if remaining > 0 {
            return None;
        }
    }
    Some(total)
}
fn buy(
    agents: &mut [Agent],
    present: &[bool],
    buyer: usize,
    good: usize,
    wanted: i64,
    bps: i32,
    accounting: &mut Accounting,
    prices: &mut Vec<i64>,
    mut budget: i64,
) -> i64 {
    let mut offers: Vec<usize> = (0..agents.len())
        .filter(|&i| i != buyer && present[i] && agents[i].stock[good] > 0)
        .collect();
    offers.sort_by_key(|&i| (agents[i].asks[good], i));
    let mut remaining = wanted;
    for seller in offers {
        let price = agents[seller].asks[good];
        if price > agents[buyer].cost[good] {
            break; // gathering it is cheaper than this and every later offer
        }
        let amount = remaining
            .min(agents[seller].stock[good])
            .min(agents[buyer].balance.min(budget) / price);
        if amount == 0 {
            continue;
        }
        // Each offer is one newly quoted listing. A single purchase closes
        // that simulated offer; it pays the real cumulative-ceiling helper.
        let gross = amount * price;
        let fee = market_commission(0, gross, i64::from(bps));
        agents[buyer].balance -= gross;
        agents[seller].balance += gross - fee;
        agents[seller].stock[good] -= amount;
        agents[seller].sold[good] += amount;
        accounting.consumed[good] += amount;
        budget -= gross;
        accounting.trade_volume += gross;
        accounting.commission += fee;
        accounting.trades += 1;
        prices.push(price);
        remaining -= amount;
        if remaining == 0 {
            break;
        }
    }
    wanted - remaining
}
/// Multipliers of real production drops, computed once per pickaxe: replaying the
/// physics for every bet of every virtual year would take hours in CI.
fn minefall_drops() -> &'static [Vec<i64>; 4] {
    static DROPS: std::sync::OnceLock<[Vec<i64>; 4]> = std::sync::OnceLock::new();
    DROPS.get_or_init(|| {
        use MinefallPickaxe::{Diamond, Iron, Stone, Wooden};
        [Wooden, Stone, Iron, Diamond].map(|pickaxe| {
            let mut rng = SimRng(0x6d696e65);
            let seeds: Vec<u32> = (0..4096).map(|_| rng.n(1 << 32) as u32).collect();
            in_parallel(&seeds, |&seed| simulate_minefall_physics(pickaxe, seed).multiplier_x100)
        })
    })
}
fn play(
    agents: &mut [Agent],
    id: usize,
    level: i32,
    heavy: bool,
    rng: &mut SimRng,
    pool: &mut i64,
    accounting: &mut Accounting,
) {
    let rounds = if heavy {
        30
    } else if agents[id].kind == 5 {
        8
    } else {
        1
    };
    for round in 0..rounds {
        let a = &mut agents[id];
        let fraction = if heavy { 10 } else { 4 };
        let bet = (a.balance * fraction / 100).clamp(MINIGAME_MIN_BET, effective_max_bet(*pool));
        if a.balance - a.core_reserve() < bet {
            break;
        }
        let scale = casino_pool_rtp_scale_bps(*pool);
        let multiplier = match round % 3 {
            0 => spin_chest_using_pool(level, scale, |b| rng.below(b)).unwrap().mult_x100,
            1 => {
                let preset = &MINES_PRESETS[rng.n(4) as usize];
                let board =
                    new_mines_state_using_pool(preset, level, scale, |b| rng.below(b)).unwrap();
                let mut multiplier = MINES_START_X100;
                // Blind, fixed-depth strategy: no access to unopened values when
                // choosing cells. Reveals use the production Fisher-Yates deal.
                let depth = if heavy { 2 + rng.n(3) as usize } else { 2 };
                for content in board.board.iter().take(depth) {
                    if content == "tnt" {
                        multiplier = 0;
                        break;
                    }
                    multiplier += mines_boost(preset, content);
                }
                multiplier
            }
            _ => {
                accounting.minefall_rounds += 1;
                let guaranteed = a.minefall_streak >= MINEFALL_PITY_LIMIT
                    && bet <= a.minefall_streak_min_bet;
                match roll_minefall_reel(guaranteed, |b| rng.below(b)).unwrap() {
                    Some(pickaxe) => {
                        a.minefall_streak = 0;
                        a.minefall_streak_min_bet = i64::MAX;
                        let drops = &minefall_drops()[pickaxe as usize];
                        let found = drops[rng.n(drops.len() as u64) as usize];
                        if found > 0 {
                            (found * minefall_payout_scale_bps(level, scale) / 10_000).max(1)
                        } else {
                            0
                        }
                    }
                    None => {
                        a.minefall_streak = (a.minefall_streak + 1).min(MINEFALL_PITY_LIMIT);
                        a.minefall_streak_min_bet = a.minefall_streak_min_bet.min(bet);
                        0
                    }
                }
            }
        };
        // Same split as casino_pool_credit_stake/casino_pool_debit_payout: part of
        // the stake is burned, the rest funds payouts, which the pool caps.
        a.balance -= bet;
        *pool += bet - (bet * CASINO_HOUSE_BURN_BPS + 5_000) / 10_000;
        let payout = minigame_payout_round(bet, multiplier).min(*pool);
        *pool -= payout;
        a.balance += payout;
        accounting.stakes += bet;
        accounting.payouts += payout;
        accounting.rounds += 1;
    }
}
fn median(values: &mut [i64]) -> Option<i64> {
    if values.is_empty() {
        None
    } else {
        values.sort_unstable();
        Some(values[values.len() / 2])
    }
}
fn simulate(scenario: &str, seed: u64, adaptive: bool, days: usize) -> Run {
    simulate_model(scenario, seed, adaptive, days, MODELS[0])
}
fn simulate_model(scenario: &str, seed: u64, adaptive: bool, days: usize, model: Model) -> Run {
    simulate_experiment(scenario, seed, adaptive, days, model, if adaptive {Some(IMPLEMENTED)} else {None})
}
fn simulate_experiment(
    scenario: &str,
    seed: u64,
    adaptive: bool,
    days: usize,
    model: Model,
    experiment: Option<Experiment>,
) -> Run {
    let mut rng = SimRng(seed);
    let mut identity_rng = SimRng(seed ^ 0x8ebc6af09c88c6e3);
    let initial = if scenario == "growth_5_to_20" {
        5
    } else if scenario == "afk_accounts" {
        40
    } else {
        20
    };
    let mut agents: Vec<Agent> = (0..initial)
        .map(|id| {
            Agent::new(
                if scenario == "hoarders" { 6 } else { id % 7 },
                0,
                &mut identity_rng,
            )
        })
        .collect();
    let mut accounting = Accounting {
        grants: initial as i64 * ECONOMY_STARTER_GRANT,
        ..Accounting::default()
    };
    if scenario == "wealthy_return" {
        // Explicit opening endowments, not quest issuance or real balances.
        for a in agents.iter_mut().take(3) {
            a.balance += 500_000;
            accounting.opening += 500_000;
        }
    }
    let mut policy = EconomyControl::default();
    let mut trace = Vec::new();
    let mut casino_pool = CASINO_POOL_SEED;
    let mut market: [Option<i64>; 2] = [None; 2]; // yesterday's cheapest closing offer
    let mut sell_through = [0.25_f64; 2]; // unmeasured initial expectation; updated from actual offers/sales
    let mut burn_ema = 0;
    let mut previous_budget = 0;
    let mut prior_grants = 0;
    let mut previous_day_grants = 0;
    for day in 0..days {
        if scenario == "growth_5_to_20" && (10..160).contains(&day) && day % 10 == 0 {
            agents.push(Agent::new(0, day, &mut identity_rng));
            accounting.grants += ECONOMY_STARTER_GRANT;
        }
        // Replace three regulars with newcomers on day 300. Old wallets stay
        // intact and age out of the activity window; current headcount is stable.
        if day == 300 {
            for _ in 0..3 {
                agents.push(Agent::new(0, day, &mut identity_rng));
                accounting.grants += ECONOMY_STARTER_GRANT;
            }
        }
        if scenario == "alternate_accounts" && day % 7 == 0 {
            for _ in 0..4 {
                let mut alt = Agent::new(0, day, &mut identity_rng);
                alt.one_day = true;
                agents.push(alt);
                accounting.grants += ECONOMY_STARTER_GRANT;
            }
        }
        let present: Vec<bool> = agents
            .iter()
            .enumerate()
            .map(|(id, a)| present(scenario, id, day, a.joined, a.one_day))
            .collect();
        for a in &mut agents {
            a.activity[day % 14] = 0;
            a.sold = [0; 2];
        }
        // Review at the start of the UTC day, as the production worker does.
        let qualified: Vec<&Agent> = agents.iter().filter(|a| a.qualifies()).collect();
        // An open starter quest is a promised reward, which production counts too.
        let active_money = qualified
            .iter()
            .map(|a| a.balance + STARTER_QUESTS.get(a.starter_step).map_or(0, |q| q.2))
            .sum();
        let active = qualified.len() as i64;
        let prior = policy;
        policy = next_economy_control(policy, active, active_money);
        if !adaptive {
            policy.level = 0;
            policy.commission_bps = 200;
        }
        assert!((-2..=2).contains(&policy.level));
        assert!((0..=500).contains(&policy.commission_bps));
        assert!((policy.commission_bps - prior.commission_bps).abs() <= 25);
        let eligible: Vec<bool> = agents
            .iter()
            .enumerate()
            .map(|(id, a)| {
                if experiment.is_some_and(|e| e.production_timing) {
                    a.joined < day && a.activity.iter().sum::<i64>() >= 300
                } else {present[id] && (a.joined == day || a.activity.iter().sum::<i64>() >= 300)}
            })
            .collect();
        let newcomer: Vec<bool> = agents
            .iter()
            .map(|a| day - a.joined < NEWCOMER_DAYS)
            .collect();
        let budget = experiment.map(|e| {
            issuance_budget(
                policy,
                burn_ema,
                if e.production_timing {previous_day_grants} else {accounting.grants - prior_grants},
                previous_budget,
                eligible.iter().filter(|&&v| v).count(),
                e.recovery_days,
            )
        });
        previous_day_grants = accounting.grants - prior_grants;
        prior_grants = accounting.grants;
        previous_budget = budget.unwrap_or(0);
        // Production raises every newcomer to a guaranteed daily minimum, on top of
        // the shared budget when that is too small.
        let floor = if experiment.is_some_and(|e| e.production_timing) {
            ECONOMY_NEWCOMER_MIN_ALLOWANCE
        } else {
            0
        };
        let mut allowances = budget.map(|b| {
            let mut shares = allocate_budget(b, &eligible, &newcomer, day);
            for (id, share) in shares.iter_mut().enumerate() {
                if newcomer[id] && day >= agents[id].joined {
                    *share = (*share).max(floor);
                }
            }
            shares
        });
        let promised: i64 = allowances.iter().flatten().sum();
        // Separate hypothetical entrant, not an extra wallet or a drawn grant.
        let fresh_allowance = budget.map(|b| {
            let mut elig = eligible.clone();
            elig.push(true);
            let mut new = newcomer.clone();
            new.push(true);
            (*allocate_budget(b, &elig, &new, day).last().unwrap()).max(floor)
        });
        let before_services = accounting.services;
        let mut newcomer_issued = 0;
        let before_issued = accounting.quests;
        let before_starter = accounting.starter_quests;
        let before_repairs = accounting.repaired_iron;
        let before_own_time = accounting.own_time_minutes;
        let before_games = accounting.stakes - accounting.payouts;
        let before_fees = accounting.commission;
        let before_volume = accounting.trade_volume;
        let before_quest_minutes = accounting.quest_minutes;
        let before_gathering_minutes = accounting.gathering_minutes;
        for id in 0..agents.len() {
            if !present[id] {
                continue;
            }
            let afk = scenario == "afk_accounts" && (20..40).contains(&id);
            let mut playing = minutes(agents[id].kind);
            if agents[id].one_day {
                playing = 10;
            }
            // Common exogenous draws: policy/game branches cannot shift next
            // day's attendance or productivity in the paired run.
            let mut daily_rng = SimRng(
                seed ^ (day as u64 + 1).wrapping_mul(0xa0761d6478bd642f)
                    ^ (id as u64 + 1).wrapping_mul(0xe7037ed1a0b428db),
            );
            if !afk && daily_rng.n(100) < 15 {
                playing /= 2;
            }
            if afk {
                playing = 0;
            }
            agents[id].activity[day % 14] = playing * 60;
            agents[id].active_minutes += playing;
            if afk {
                continue;
            }
            let scarcity = if scenario == "item_shortage" && day >= 120 {
                8
            } else {
                1
            };
            let supply = if scenario == "abundant_goods" { 3 } else { 1 };
            let weather = 80 + daily_rng.n(41) as i64;
            let rates = gathering_rates(
                model,
                agents[id].kind,
                agents[id].skill_pct,
                weather,
                supply,
                scarcity,
            );
            agents[id].price_own_time(rates, model);
            let mut service_rng = SimRng(
                seed ^ (day as u64 + 1).wrapping_mul(0x589965cc75374cc3)
                    ^ (id as u64 + 1).wrapping_mul(0x1d8e4e27c47d124f),
            );
            let uses_services = experiment
                .is_some_and(|e| service_rng.n(100) < e.service_uptake_percent)
                && scenario != "hoarders"
                && agents[id].kind != 6;
            if agents[id].has_kit {
                // Wear/food demand follows actual play, with carried fractional
                // units. Outstanding needs are capped: no infinite backlog.
                for g in 0..2 {
                    let rate = if g == 0 {
                        if scenario == "low_item_demand" {
                            1
                        } else {
                            model.iron_wear_per_hour
                        }
                    } else {
                        1
                    };
                    agents[id].wear_remainder[g] += playing * rate;
                    let units = agents[id].wear_remainder[g] / 60;
                    agents[id].wear_remainder[g] %= 60;
                    agents[id].needs[g] =
                        (agents[id].needs[g] + units).min(if g == 0 { 12 } else { 3 });
                }
            }
            // Repair substitutes for wear demand, not tradable iron. The
            // agent may decline, and protects its first 1,000 coins.
            if uses_services && agents[id].has_kit
                && market[0].map_or(agents[id].cost[0], |p| p.min(agents[id].cost[0])) > REPAIR_PRICE
            {
                let units = agents[id].needs[0]
                    .min(3)
                    .min((agents[id].balance - 1000).max(0) / REPAIR_PRICE);
                agents[id].balance -= units * REPAIR_PRICE;
                agents[id].needs[0] -= units;
                accounting.services += units * REPAIR_PRICE;
                accounting.repaired_iron += units;
            }
            // Modeled sinks for newly added features: Private Territory Cores, Prospector Pickaxes, and Raiding Equipment.
            if uses_services {
                // 1. Private Territory Blocks (prices and reserves from production)
                if agents[id].private_blocks < 3 {
                    let pb_index = agents[id].private_blocks;
                    let price = PRIVATE_PRICES[pb_index];
                    let reserve = private_block_reserve((pb_index + 1) as i32);
                    let ready = match pb_index {
                        0 => agents[id].has_kit || agents[id].contracts_done >= 3,
                        1 => agents[id].contracts_done >= 10 && agents[id].balance >= reserve + price * 3 / 2,
                        _ => agents[id].contracts_done >= 20 && agents[id].balance >= reserve + price * 2,
                    };
                    if ready && agents[id].balance >= reserve + price {
                        agents[id].balance -= price;
                        agents[id].private_blocks += 1;
                        accounting.services += price;
                        accounting.private_blocks_bought += 1;
                        accounting.private_block_coins += price;
                    }
                }

                // 2. Prospector Pickaxes (prices and reserves from production)
                if agents[id].pickaxe_tier < 4 {
                    let pick_tier = agents[id].pickaxe_tier;
                    let price = PICKAXE_PRICES[pick_tier];
                    let reserve = miner_pickaxe_reserve((pick_tier + 1) as i32)
                        .max(agents[id].core_reserve());
                    let wants_pickaxe = agents[id].kind == 4 || agents[id].has_kit || agents[id].mining_minutes >= 30;
                    if wants_pickaxe && agents[id].balance >= reserve + price {
                        agents[id].balance -= price;
                        agents[id].pickaxe_tier += 1;
                        accounting.services += price;
                        accounting.pickaxes_bought += 1;
                        accounting.pickaxe_coins += price;
                    }
                }

                // 3. Raiding & Breaching Items (prices from production)
                if agents[id].private_blocks >= 1 && (agents[id].kind == 3 || agents[id].kind == 5 || service_rng.n(100) < 15) {
                    if agents[id].balance >= SERVICE_RESERVE + BREACH_PRICE * 2 && service_rng.n(100) < 10 {
                        agents[id].balance -= BREACH_PRICE;
                        accounting.services += BREACH_PRICE;
                        accounting.raid_items_bought += 1;
                        accounting.raid_item_coins += BREACH_PRICE;
                    } else if agents[id].balance >= SERVICE_RESERVE + TNT_PRICE * 2 && service_rng.n(100) < 20 {
                        agents[id].balance -= TNT_PRICE;
                        accounting.services += TNT_PRICE;
                        accounting.raid_items_bought += 1;
                        accounting.raid_item_coins += TNT_PRICE;
                    }
                }
            }
            let mut remaining = playing;
            let mut completed = 0;
            let mut gathered = 0;
            let mut worked = 0;
            let mut own_time = 0;
            while remaining > 0 {
                // Put existing reserves to use before considering a purchase.
                for g in 0..2 {
                    let used = agents[id].stock[g].min(agents[id].needs[g]);
                    agents[id].stock[g] -= used;
                    agents[id].use_goods(g, used);
                    accounting.consumed[g] += used;
                    accounting.self_supplied[g] += used;
                }
                agents[id].milestones(day);
                let (good, gathering_value) = gather_choice(
                    &agents[id], rates, sell_through, market, policy.commission_bps,
                );
                // Starter quests come one at a time, have no daily limit and are
                // not paid from the budget. Daily quests open after the last one,
                // so players follow the chain whenever the next step is possible.
                if !agents[id].onboarded() {
                    let step = agents[id].starter_step;
                    let reward = STARTER_QUESTS[step].2;
                    let possible = match step {
                        STARTER_CORE_STEP => agents[id].private_blocks > 0
                            || agents[id].balance >= PRIVATE_PRICES[0],
                        STARTER_ARMOR_STEP => agents[id].kit_iron >= STARTER_ARMOR_IRON,
                        _ => true,
                    };
                    if possible {
                        remaining -= 1;
                        if step == STARTER_IRON_STEP && agents[id].starter_mined < 10 {
                            // Real iron from shared labor, kept by the player.
                            gathered += 1;
                            agents[id].mining_minutes += 1;
                            let units =
                                produce_minute(&mut agents[id].production_remainder[0], rates[0]);
                            agents[id].starter_mined += units;
                            agents[id].stock[0] += units;
                            accounting.produced[0] += units;
                            continue;
                        }
                        worked += 1;
                        agents[id].starter_minutes += 1;
                        let needed = if step == STARTER_IRON_STEP {
                            STARTER_SMELTING_MINUTES
                        } else {
                            starter_minutes(step, model)
                        };
                        if agents[id].starter_minutes < needed {
                            continue;
                        }
                        if step == STARTER_CORE_STEP && agents[id].private_blocks == 0 {
                            agents[id].balance -= PRIVATE_PRICES[0];
                            agents[id].private_blocks = 1;
                            accounting.services += PRIVATE_PRICES[0];
                            accounting.private_blocks_bought += 1;
                            accounting.private_block_coins += PRIVATE_PRICES[0];
                        }
                        let goods = experimental_goods(&agents[id], experiment);
                        for g in 0..2 {
                            agents[id].stock[g] += goods[g];
                            accounting.contract_goods[g] += goods[g];
                        }
                        agents[id].balance += reward;
                        agents[id].earned += reward;
                        agents[id].contracts_done += 1;
                        agents[id].starter_minutes = 0;
                        agents[id].starter_step += 1;
                        accounting.starter_quests += reward;
                        accounting.starter_steps += 1;
                        continue;
                    }
                }
                let (target, base_reward) = contract_terms(agents[id].earned, policy.level);
                let reward = allowances
                    .as_ref()
                    .map_or(base_reward, |a| base_reward.min(a[id]));
                let goods = experimental_goods(&agents[id], experiment);
                let material_value: i64 = (0..2)
                    .map(|g| goods[g].min(agents[id].needs[g]) * agents[id].asks[g])
                    .sum();
                // Nontransferable progression has a small explicit assumed
                // utility until ten contracts; it is never counted as coins.
                let progression_value =
                    if experiment.is_some_and(|e| !e.production_timing) && agents[id].contracts_done < 10 {
                        5
                    } else {
                        0
                    };
                let utility = reward + material_value + progression_value;
                let normal_duration = contract_minutes(i64::from(target), model);
                let travel = experiment.is_some_and(|e| e.travel_available) && uses_services
                    && agents[id].balance >= 1000 + TRAVEL_PRICE
                    && utility * 2 > TRAVEL_PRICE * normal_duration;
                let duration = normal_duration - if travel { 2 } else { 0 };
                let travel_cost = if travel { TRAVEL_PRICE } else { 0 };
                if agents[id].onboarded()
                    && completed < ECONOMY_DAILY_CONTRACT_LIMIT
                    && remaining >= duration
                    && utility > travel_cost
                    && (scenario == "hoarders"
                        || prefer_contract(utility - travel_cost, duration, gathering_value))
                {
                    remaining -= duration;
                    worked += duration;
                    completed += 1;
                    agents[id].balance += reward - travel_cost;
                    agents[id].earned += reward;
                    agents[id].contracts_done += 1;
                    if let Some(a) = &mut allowances {
                        a[id] -= reward;
                    }
                    if newcomer[id] {
                        newcomer_issued += reward;
                    }
                    accounting.quests += reward;
                    accounting.services += travel_cost;
                    accounting.travel_uses += usize::from(travel);
                    accounting.contracts += 1;
                    for g in 0..2 {
                        agents[id].stock[g] += goods[g];
                        accounting.contract_goods[g] += goods[g];
                    }
                } else if gathering_value < agents[id].wage(model) {
                    // Nothing here is worth the player's time today: they build,
                    // explore or chat instead of piling up goods nobody buys.
                    remaining -= 1;
                    own_time += 1;
                } else {
                    // One minute goes to ONE good. Fractional yield survives
                    // short sessions instead of disappearing on daily rounding.
                    remaining -= 1;
                    gathered += 1;
                    if good == 0 {
                        agents[id].mining_minutes += 1;
                    }
                    let units =
                        produce_minute(&mut agents[id].production_remainder[good], rates[good]);
                    agents[id].stock[good] += units;
                    accounting.produced[good] += units;
                }
            }
            // Last-minute production is available for personal use today.
            for g in 0..2 {
                let used = agents[id].stock[g].min(agents[id].needs[g]);
                agents[id].stock[g] -= used;
                agents[id].use_goods(g, used);
                accounting.consumed[g] += used;
                accounting.self_supplied[g] += used;
            }
            agents[id].milestones(day);
            accounting.quest_minutes += worked;
            accounting.gathering_minutes += gathered;
            accounting.own_time_minutes += own_time;
            assert_eq!(
                worked + gathered + own_time,
                playing,
                "labor cannot produce two goods and quest simultaneously"
            );
            assert!(completed <= ECONOMY_DAILY_CONTRACT_LIMIT);
            assert_eq!(agents[id].grant_count, 1);
            if scenario != "hoarders"
                && scenario != "low_turnover"
                && (agents[id].kind == 5 || scenario == "heavy_minigames")
            {
                play(
                    &mut agents,
                    id,
                    policy.level,
                    scenario == "heavy_minigames",
                    &mut rng,
                    &mut casino_pool,
                    &mut accounting,
                );
            }
        }
        let trading_open =
            scenario != "hoarders" && (scenario != "low_turnover" || day % 7 == 0);
        let price = if trading_open {
            quote(&agents, &present)
        } else {
            None
        };
        let offered: [i64; 2] = std::array::from_fn(|g| {
            agents
                .iter()
                .zip(&present)
                .filter(|(_, p)| **p)
                .map(|(a, _)| a.stock[g])
                .sum()
        });
        let mut iron_prices = Vec::new();
        let mut food_prices = Vec::new();
        // Shuffle buyers: no permanent source-order advantage in scarce markets.
        let mut buyers: Vec<usize> = (0..agents.len()).filter(|&id| present[id]).collect();
        for index in (1..buyers.len()).rev() {
            let swap = rng.n(index as u64 + 1) as usize;
            buyers.swap(index, swap);
        }
        if trading_open {
            for buyer in buyers {
                if scenario == "afk_accounts" && (20..40).contains(&buyer) {
                    continue;
                }
                let new = !agents[buyer].has_kit;
                let wanted = agents[buyer].needs[0];
                // Established buyers spend at most half the current wallet on
                // iron; newcomers prioritize completing their starter kit.
                let budget = if new {
                    (agents[buyer].balance - agents[buyer].core_reserve()).max(0)
                } else {
                    agents[buyer].balance / 2
                };
                let iron = buy(
                    &mut agents,
                    &present,
                    buyer,
                    0,
                    wanted,
                    policy.commission_bps,
                    &mut accounting,
                    &mut iron_prices,
                    budget,
                );
                let budget = (agents[buyer].balance - agents[buyer].core_reserve()).max(0);
                let food_wanted = agents[buyer].needs[1];
                let food = buy(
                    &mut agents,
                    &present,
                    buyer,
                    1,
                    food_wanted,
                    policy.commission_bps,
                    &mut accounting,
                    &mut food_prices,
                    budget,
                );
                agents[buyer].use_goods(0, iron);
                agents[buyer].use_goods(1, food);
                agents[buyer].milestones(day);
            }
        }
        // Players learn from an open market only. An empty shelf with somebody
        // still wanting the good is a shortage, not a lack of demand.
        let mut shortage = [false; 2];
        if trading_open {
            let mut traded = [median(&mut iron_prices), median(&mut food_prices)];
            for g in 0..2 {
                let open = || agents.iter().zip(&present).filter(|(_, p)| **p).map(|(a, _)| a);
                let left: i64 = open().map(|a| a.stock[g]).sum();
                let sold: i64 = open().map(|a| a.sold[g]).sum();
                shortage[g] = left == 0 && open().any(|a| a.needs[g] > 0 && a.balance > 0);
                if shortage[g] || offered[g] > 0 {
                    let observed = if shortage[g] {
                        1.0
                    } else {
                        sold as f64 / offered[g] as f64
                    };
                    sell_through[g] = 0.75 * sell_through[g] + 0.25 * observed;
                }
                market[g] = open().filter(|a| a.stock[g] > 0).map(|a| a.asks[g]).min();
                traded[g] = traded[g].or(market[g]);
            }
            // Asking prices respond to a seller's own sales and stock and to visible
            // shortages, never to the 70k monetary target. The floor is the seller's
            // own time, so unsold goods are not dumped for one coin.
            for (id, a) in agents.iter_mut().enumerate() {
                if !present[id] {
                    continue;
                }
                for good in 0..2 {
                    let up = (a.asks[good] + (a.asks[good] / 20).max(1)).min(1_000_000_000);
                    a.asks[good] = if (a.sold[good] > 0 && a.stock[good] < 10)
                        || (a.stock[good] == 0 && shortage[good])
                    {
                        up
                    } else if a.sold[good] == 0 && a.stock[good] > 0 {
                        a.asks[good] - (a.asks[good] / 50).max(1)
                    } else if a.stock[good] == 0 {
                        traded[good].unwrap_or(a.asks[good])
                    } else {
                        a.asks[good]
                    }
                    .max(a.cost[good]);
                }
            }
        }
        let total = agents.iter().map(|a| a.balance).sum::<i64>();
        assert!(agents.iter().all(|a| a.balance >= 0));
        assert_eq!(
            total,
            accounting.opening + accounting.grants + accounting.starter_quests
                + accounting.quests + accounting.payouts
                - accounting.stakes
                - accounting.commission
                - accounting.services,
            "coin conservation {scenario} seed {seed} day {day}"
        );
        for good in 0..2 {
            assert_eq!(
                accounting.produced[good] + accounting.contract_goods[good],
                accounting.consumed[good] + agents.iter().map(|a| a.stock[good]).sum::<i64>(),
                "goods conservation {scenario} day {day}"
            );
        }
        let daily_issued = accounting.quests - before_issued;
        // Accepting a quest above the shared budget grows that day's book, which only
        // the newcomer minimum can cause.
        let budget = budget.map(|b| {
            assert!(daily_issued <= promised);
            let floors = newcomer.iter().filter(|&&n| n).count() as i64 * floor;
            assert!(daily_issued <= b + floors);
            b.max(daily_issued)
        });
        let services = accounting.services - before_services;
        let recycled = if experiment.is_some_and(|e| !e.shops_fund_quests) {
            (accounting.repaired_iron - before_repairs) * REPAIR_PRICE
        } else {
            services
        };
        let removed = accounting.stakes - accounting.payouts - before_games
            + accounting.commission
            - before_fees
            + recycled;
        burn_ema = (burn_ema * 6 + removed) / 7;
        let probe = price.and_then(|p| affordability(p, policy.level, model, fresh_allowance));
        let mut balances: Vec<i64> = agents
            .iter()
            .zip(&present)
            .filter(|(_, p)| **p)
            .map(|(a, _)| a.balance)
            .collect();
        let mid = median(&mut balances).unwrap_or(0);
        let present_money: i64 = balances.iter().sum();
        let top = balances
            .iter()
            .rev()
            .take((balances.len() + 9) / 10)
            .sum::<i64>();
        trace.push(Day {
            day: day + 1,
            identities: agents.len(),
            present: present.iter().filter(|&&p| p).count(),
            qualified: active,
            total_money: total,
            active_money,
            target: policy.active_ema * policy.target_per_player / 1000,
            level: policy.level,
            fee_bps: policy.commission_bps,
            issued: daily_issued,
            starter_issued: accounting.starter_quests - before_starter,
            casino_pool,
            net_games: accounting.stakes - accounting.payouts - before_games,
            fees: accounting.commission - before_fees,
            trade_volume: accounting.trade_volume - before_volume,
            median_balance: mid,
            top_tenth_share: if present_money > 0 {
                top as f64 / present_money as f64
            } else {
                0.0
            },
            starter_quote: price,
            beginner_minutes: probe.map(|p| p.0),
            beginner_days: probe.map(|p| p.1),
            beginner_beyond_year: price.is_some() && probe.is_none(),
            iron_sale_price: median(&mut iron_prices),
            food_sale_price: median(&mut food_prices),
            axes_owned: agents
                .iter()
                .zip(&present)
                .filter(|(a, p)| **p && a.axe_day.is_some())
                .count(),
            kits_owned: agents
                .iter()
                .zip(&present)
                .filter(|(a, p)| **p && a.has_kit)
                .count(),
            unmet_iron: agents
                .iter()
                .zip(&present)
                .filter(|(_, p)| **p)
                .map(|(a, _)| a.needs[0])
                .sum(),
            quest_minutes: accounting.quest_minutes - before_quest_minutes,
            gathering_minutes: accounting.gathering_minutes - before_gathering_minutes,
            own_time_minutes: accounting.own_time_minutes - before_own_time,
            issuance_budget: budget,
            unused_allowance: budget.map(|b| b - daily_issued),
            newcomer_issued,
            services,
            progression_unlocked: agents
                .iter()
                .zip(&present)
                .filter(|(a, p)| **p && progression_unlocked(a))
                .count(),
            fresh_daily_allowance: fresh_allowance,
        });
    }
    let tail = &trace[trace.len().saturating_sub(90)..];
    let ratios: Vec<f64> = tail
        .iter()
        .filter(|d| d.qualified > 0)
        .map(|d| {
            d.active_money as f64
                / (d.qualified * EconomyControl::default().target_per_player) as f64
        })
        .collect();
    let ratio = if ratios.is_empty() {
        None
    } else {
        Some(ratios.iter().sum::<f64>() / ratios.len() as f64)
    };
    let availability =
        tail.iter().filter(|d| d.starter_quote.is_some()).count() as f64 / tail.len() as f64;
    let mut times: Vec<i64> = tail
        .iter()
        .filter(|d| d.starter_quote.is_some())
        .map(|d| d.beginner_minutes.unwrap_or(i64::MAX))
        .collect();
    times.sort_unstable();
    let p90 = if times.is_empty() {
        None
    } else {
        let value = times[((times.len() - 1) * 90 + 99) / 100];
        if value == i64::MAX { None } else { Some(value) }
    };
    let beyond = tail.iter().filter(|d| d.beginner_beyond_year).count();
    let late: Vec<&Agent> = agents.iter().filter(|a| a.joined == 300).collect();
    Run {
        late_newcomers: late.len(),
        late_newcomers_with_kit: late.iter().filter(|a| a.has_kit).count(),
        scenario: scenario.into(),
        model,
        experiment,
        newcomer_cohorts: [0, 300]
            .into_iter()
            .filter(|&d| d < days)
            .map(|d| cohort(&agents, d))
            .collect(),
        mode: if adaptive {
            "adaptive"
        } else {
            "fixed_baseline"
        }
        .into(),
        seed,
        accounting,
        days: trace,
        acceptance: Acceptance {
            tail_money_ratio: ratio,
            tail_basket_availability: availability,
            tail_beginner_minutes_p90: p90,
            tail_beginner_beyond_year_days: beyond,
            money_target_met: ratio.is_some_and(|r| (0.5..=1.5).contains(&r)),
            starter_affordability_met: availability >= 0.8 && p90.is_some_and(|m| m <= 60),
        },
    }
}

#[test]
fn economy_simulation_is_reproducible_and_exposes_missing_sinks() {
    let a = simulate_experiment("hoarders", 42, true, 365, MODELS[0], None);
    let b = simulate_experiment("hoarders", 42, true, 365, MODELS[0], None);
    assert_eq!(
        serde_json::to_string(&a).unwrap(),
        serde_json::to_string(&b).unwrap()
    );
    assert_eq!(a.accounting.commission, 0);
    assert_eq!(a.accounting.stakes, 0);
    assert!(
        a.days.iter().all(|d| d.starter_quote.is_none()),
        "private hoards are not market offers"
    );
    assert!(
        !a.acceptance.money_target_met,
        "a controller with positive issuance and no sinks cannot promise a bounded money supply"
    );
    assert!(
        a.days
            .windows(2)
            .all(|w| w[1].total_money + w[1].services >= w[0].total_money),
        "only the core required by the starter quests ever leaves a wallet"
    );
    let afk = simulate("afk_accounts", 7, true, 30);
    assert!(afk.days.iter().all(|d| d.qualified <= 20));
    assert!(afk.days.last().unwrap().identities == 40);
}

#[test]
fn economy_simulation_rng_and_fractional_productivity_have_fixed_units() {
    let mut rng = SimRng(0);
    assert_eq!(rng.n(1_u64 << 32), 0x7b1dcdaf);
    assert_eq!(rng.n(1_u64 << 32), 0xa1b965f4);
    assert_eq!(gathering_rates(MODELS[0], 2, 100, 100, 1, 1), [2400, 1200]);
    assert_eq!(gathering_rates(MODELS[0], 2, 100, 100, 1, 8), [300, 150]);
    let mut remainder = 0;
    assert_eq!(
        (0..60)
            .map(|_| produce_minute(&mut remainder, 2400))
            .sum::<i64>(),
        24
    );
    assert_eq!(remainder, 0);
    assert_eq!(
        (0..60)
            .map(|_| produce_minute(&mut remainder, 37))
            .sum::<i64>(),
        0
    );
    assert_eq!(
        (0..120)
            .map(|_| produce_minute(&mut remainder, 37))
            .sum::<i64>(),
        1
    );
    assert_eq!(remainder, 660, "small yields survive separate sessions");
    assert_eq!(percentile(vec![]), None);
}

#[test]
fn economy_simulation_players_respond_to_work_value_and_keep_partial_gear() {
    assert!(prefer_contract(250, 8, 2.0));
    assert!(!prefer_contract(250, 8, 50.0));
    let mut a = Agent::new(0, 0, &mut SimRng(42));
    let rates = [2400, 1200]; // hundredths of a good/hour
    a.price_own_time(rates, MODELS[0]);
    let none = [None; 2];
    let private = gather_choice(&a, rates, [0.0; 2], none, 500);
    assert!(private.1 > 0.0, "private needs survive an empty market");
    a.needs = [0; 2];
    assert_eq!(gather_choice(&a, rates, [0.0; 2], none, 500).1, 0.0);
    assert!(
        gather_choice(&a, rates, [1.0; 2], none, 0).1
            > gather_choice(&a, rates, [1.0; 2], none, 500).1
    );
    a.needs = [27, 1];
    a.starter_step = STARTER_CORE_STEP + 1;
    a.balance = 10_000;
    assert!(
        gather_choice(&a, rates, [0.0; 2], [Some(1); 2], 500).1 < a.wage(MODELS[0]),
        "a cheap stocked market beats gathering for private use"
    );
    a.active_minutes = 30;
    a.use_goods(0, 3);
    a.milestones(0);
    assert_eq!(a.axe_day, Some(0));
    assert!(
        !a.has_kit,
        "an axe is a useful milestone before a full armor set"
    );
    a.use_goods(0, 24);
    a.use_goods(1, 1);
    a.milestones(1);
    assert!(a.has_kit);
    let unfinished = Agent::new(0, 0, &mut SimRng(43));
    let c = cohort(&[a, unfinished], 0);
    assert_eq!((c.players, c.kits, c.incomplete), (2, 1, 1));
}

#[test]
fn economy_simulation_sensitivity_and_common_attendance() {
    let slow = simulate_model("stable_20", 42, true, 45, MODELS[1]);
    let fast = simulate_model("stable_20", 42, true, 45, MODELS[2]);
    assert!(fast.accounting.self_supplied[0] > 0);
    assert!(fast.accounting.gathering_minutes > 0 && fast.accounting.quest_minutes > 0);
    assert!(fast.accounting.produced[0] > slow.accounting.produced[0]);
    for model in MODELS {
        let a = simulate_model("stable_20", 7, true, 320, model);
        let b = simulate_model("stable_20", 7, false, 320, model);
        assert_eq!(
            a.days.iter().map(|d| d.qualified).collect::<Vec<_>>(),
            b.days.iter().map(|d| d.qualified).collect::<Vec<_>>()
        );
        assert_eq!(
            a.accounting.quest_minutes + a.accounting.gathering_minutes
                + a.accounting.own_time_minutes,
            b.accounting.quest_minutes + b.accounting.gathering_minutes
                + b.accounting.own_time_minutes
        );
    }
}

#[test]
fn economy_experiment_budget_is_bounded_fair_and_reserves_newcomers() {
    let policy = EconomyControl {
        active_ema: 20_000,
        money_ema: 1_400_000,
        ..EconomyControl::default()
    };
    assert_eq!(issuance_budget(policy, 0, 0, 0, 20, 60), 0);
    assert_eq!(
        issuance_budget(policy, 2000, 0, 0, 20, 60),
        500,
        "daily expansion bounded"
    );
    assert_eq!(
        issuance_budget(policy, 2000, 2000, 0, 20, 60),
        0,
        "new grants consume funding"
    );
    assert_eq!(
        issuance_budget(EconomyControl::default(), 1000, 0, 2000, 20, 60),
        0
    );
    let a = allocate_budget(
        1000,
        &[true, true, true, false],
        &[false, false, true, true],
        0,
    );
    assert_eq!(a.iter().sum::<i64>(), 1000);
    assert_eq!(a[3], 0);
    assert!(a[2] > a[0] && a[2] > a[1]);
    let mut totals = [0; 3];
    for day in 0..3 {
        let a = allocate_budget(2, &[true; 3], &[false; 3], day);
        for i in 0..3 {
            totals[i] += a[i];
        }
    }
    assert_eq!(
        totals, [2; 3],
        "rounding cannot permanently favor login order"
    );
    // Starter income is not budget funded: a zero allowance only stops daily quests.
    let probe = |price, allowance| affordability(price, 0, MODELS[0], allowance);
    assert_eq!(probe(100, Some(0)), Some((0, 0)));
    let first_seven: i64 = (0..7).map(|step| starter_minutes(step, MODELS[0])).sum();
    assert_eq!(probe(785, Some(0)), Some((first_seven, 2)), "the core is kept aside");
    assert_eq!(probe(100_000_000, Some(0)), None);
    assert!(probe(2_000, Some(0)).unwrap().0 > first_seven);
    assert!(probe(1_000_000, Some(500)).unwrap().0 > probe(20_000, Some(500)).unwrap().0);
    let mut a = Agent::new(0, 0, &mut SimRng(42));
    a.balance = 1_000_000;
    a.contracts_done = 10;
    assert!(
        !progression_unlocked(&a),
        "money cannot substitute for personal mining"
    );
    a.mining_minutes = 120;
    assert!(progression_unlocked(&a));
    let mut goods = [0; 2];
    for count in 0..10 {
        a.contracts_done = count;
        let reward = experimental_goods(&a, Some(EXPERIMENTS[5]));
        for g in 0..2 {
            goods[g] += reward[g];
        }
    }
    assert_eq!(goods, [27, 1], "starter materials are finite per identity");
}

#[test]
fn economy_current_onboarding_uses_personal_labor_without_free_materials() {
    let run=simulate("stable_20",42,true,90);
    assert_eq!(run.accounting.contract_goods,[0,0]);assert_eq!(run.accounting.travel_uses,0);
    assert!(run.accounting.produced[0]>0 && run.accounting.gathering_minutes>0);
    assert!(run.days.iter().all(|day|day.issued<=day.issuance_budget.unwrap()));
}

#[test]
fn economy_simulation_pays_every_starter_quest_and_the_newcomer_minimum() {
    let total: i64 = STARTER_QUESTS.iter().map(|quest| quest.2).sum();
    assert_eq!(STARTER_QUESTS[STARTER_CORE_STEP].0, "starter_private");
    assert_eq!(STARTER_QUESTS[STARTER_IRON_STEP].0, "starter_iron");
    assert_eq!(STARTER_QUESTS[STARTER_ARMOR_STEP].0, "starter_15");
    let run = simulate("stable_20", 42, true, 120);
    assert_eq!(run.accounting.starter_steps, 20 * STARTER_QUESTS.len());
    assert_eq!(run.accounting.starter_quests, 20 * total);
    assert_eq!(run.accounting.starter_quests, run.days.iter().map(|d| d.starter_issued).sum::<i64>());
    // Nobody waits for a budget that starts at zero to earn the first coins.
    assert!(run.days[0].starter_issued > 0 && run.days[0].issued == 0);
    let growth = simulate("growth_5_to_20", 42, true, 170);
    assert!(growth.days.iter().any(|d| d.newcomer_issued >= ECONOMY_NEWCOMER_MIN_ALLOWANCE));
}

#[test]
fn economy_simulation_market_stays_alive_and_never_sells_below_labor() {
    for model in MODELS {
        let run = simulate_model("stable_20", 42, true, 365, model);
        let late = &run.days[180..];
        let cheapest = late.iter().filter_map(|d| d.iron_sale_price).min();
        assert!(cheapest.is_some_and(|p| p > 1), "{}: {cheapest:?}", model.name);
        assert!(late.iter().map(|d| d.trade_volume).sum::<i64>() > 0, "{}", model.name);
    }
}

#[test]
fn economy_simulation_minefall_pays_the_published_return() {
    let share = [700, 200, 80, 20]; // the tiers of roll_minefall_reel
    let average: f64 = minefall_drops()
        .iter()
        .zip(share)
        .map(|(drops, share)| drops.iter().sum::<i64>() as f64 / drops.len() as f64 * share as f64)
        .sum::<f64>() / 100_000.0;
    // The seven-miss guarantee adds the last points to the published 95%.
    let hit = MINEFALL_HIT_PER_1000 as f64 / 1000.0;
    assert!((0.88..=0.98).contains(&(average * hit)), "minefall returns {}", average * hit);
    let (mut agents, mut rng) = (vec![Agent::new(5, 0, &mut SimRng(1))], SimRng(11));
    let mut books = Accounting::default();
    agents[0].starter_step = STARTER_QUESTS.len();
    for _ in 0..4_000 {
        agents[0].balance = 25_000; // a 1,000-coin stake at the neutral pool
        let mut pool = CASINO_POOL_SEED;
        play(&mut agents, 0, 0, false, &mut rng, &mut pool, &mut books);
    }
    assert_eq!(books.minefall_rounds, 8_000);
    let returned = books.payouts as f64 / books.stakes as f64;
    assert!((0.85..0.99).contains(&returned), "all three games return {returned}");
}
#[test]
fn economy_experiment_variants_reconcile_and_do_not_require_service_use() {
    for experiment in EXPERIMENTS.into_iter().chain([IMPLEMENTED]) {
        let run = simulate_experiment("stable_20", 42, true, 90, MODELS[0], Some(experiment));
        assert!(
            run.days
                .iter()
                .all(|d| d.issued <= d.issuance_budget.unwrap())
        );
        assert!(
            run.days
                .iter()
                .all(|d| d.issued + d.unused_allowance.unwrap() == d.issuance_budget.unwrap())
        );
        assert!(run.days.iter().all(|d| d.newcomer_issued <= d.issued));
        if experiment.service_uptake_percent == 0 {
            assert_eq!(run.accounting.services, 20 * PRIVATE_PRICES[0]);
        } else if experiment.travel_available {
            assert!(run.accounting.travel_uses > 0);
        } else {
            assert_eq!(run.accounting.travel_uses, 0);
        }
        if !experiment.starter_materials {
            assert_eq!(run.accounting.contract_goods, [0; 2]);
        }
    }
    let no_sinks =
        simulate_experiment("hoarders", 7, true, DAYS, MODELS[0], Some(EXPERIMENTS[3]));
    assert_eq!(no_sinks.accounting.services, 23 * PRIVATE_PRICES[0]);
    assert_eq!(no_sinks.accounting.stakes, 0);
    assert!(
        no_sinks.days.last().unwrap().total_money < 2_000_000,
        "budget must bound issuance even when voluntary sinks are unused"
    );
    let a = simulate_experiment(
        "item_shortage",
        19,
        true,
        150,
        MODELS[1],
        Some(EXPERIMENTS[5]),
    );
    let b = simulate_experiment(
        "item_shortage",
        19,
        true,
        150,
        MODELS[1],
        Some(EXPERIMENTS[5]),
    );
    assert_eq!(
        serde_json::to_string(&a).unwrap(),
        serde_json::to_string(&b).unwrap()
    );
}

#[test]
fn economy_simulation_incorporates_new_gameplay_sinks() {
    let run = simulate_experiment("stable_20", 42, true, 365, MODELS[0], Some(IMPLEMENTED));
    println!("=== YEAR SIMULATION RESULTS (stable_20, reference model, 365 days) ===");
    println!("Money target met: {}", run.acceptance.money_target_met);
    println!("Starter affordability met: {}", run.acceptance.starter_affordability_met);
    println!("Tail active money ratio: {:?}", run.acceptance.tail_money_ratio);
    println!("Tail starter basket availability: {:.1}%", run.acceptance.tail_basket_availability * 100.0);
    println!("Final total coins: {}", run.days.last().unwrap().total_money);
    println!("Total quests issued: {}", run.accounting.quests);
    println!("Total services burned: {}", run.accounting.services);
    println!("  - Repaired iron units: {} ({} coins)", run.accounting.repaired_iron, run.accounting.repaired_iron * REPAIR_PRICE);
    println!("  - Private blocks bought: {} ({} coins)", run.accounting.private_blocks_bought, run.accounting.private_block_coins);
    println!("  - Prospector pickaxes bought: {} ({} coins)", run.accounting.pickaxes_bought, run.accounting.pickaxe_coins);
    println!("  - Raid items bought: {} ({} coins)", run.accounting.raid_items_bought, run.accounting.raid_item_coins);
    println!("Minigame stakes: {}, payouts: {}, net burn: {}", run.accounting.stakes, run.accounting.payouts, run.accounting.stakes - run.accounting.payouts);
    println!("Market trade volume: {}, commission fee burn: {}", run.accounting.trade_volume, run.accounting.commission);
    println!("Total trades: {}", run.accounting.trades);

    let growth = simulate_experiment("growth_5_to_20", 42, true, 365, MODELS[0], Some(IMPLEMENTED));
    println!("=== YEAR SIMULATION RESULTS (growth_5_to_20, reference model, 365 days) ===");
    println!("Money target met: {}", growth.acceptance.money_target_met);
    println!("Starter affordability met: {}", growth.acceptance.starter_affordability_met);
    println!("Tail active money ratio: {:?}", growth.acceptance.tail_money_ratio);
    println!("Tail starter basket availability: {:.1}%", growth.acceptance.tail_basket_availability * 100.0);
    println!("Final total coins: {}", growth.days.last().unwrap().total_money);
    println!("Total services burned: {}", growth.accounting.services);
    println!("  - Private blocks bought: {} ({} coins)", growth.accounting.private_blocks_bought, growth.accounting.private_block_coins);
    println!("  - Prospector pickaxes bought: {} ({} coins)", growth.accounting.pickaxes_bought, growth.accounting.pickaxe_coins);
    println!("  - Raid items bought: {} ({} coins)", growth.accounting.raid_items_bought, growth.accounting.raid_item_coins);

    assert!(run.accounting.private_blocks_bought > 0, "agents purchase private blocks");
    assert!(run.accounting.private_block_coins > 0);
    assert!(run.accounting.pickaxes_bought > 0, "agents purchase prospector pickaxes");
    assert!(run.accounting.pickaxe_coins > 0);
    assert!(run.accounting.raid_items_bought > 0, "agents invest in raiding gear");
    assert!(run.accounting.raid_item_coins > 0);

    let total_new_sinks = run.accounting.private_block_coins
        + run.accounting.pickaxe_coins
        + run.accounting.raid_item_coins;
    assert!(run.accounting.services >= total_new_sinks);

    let final_coins = run.days.last().unwrap().total_money;
    let expected_coins = run.accounting.opening + run.accounting.grants + run.accounting.starter_quests
        + run.accounting.quests + run.accounting.payouts
        - run.accounting.stakes
        - run.accounting.commission
        - run.accounting.services;
    assert_eq!(final_coins, expected_coins, "coin conservation must hold with all new sinks");

    let hoarders = simulate_experiment("hoarders", 42, true, 90, MODELS[0], None);
    assert_eq!(hoarders.accounting.private_blocks_bought, 20, "only the starter quest's core");
    assert_eq!(hoarders.accounting.pickaxes_bought, 0);
    assert_eq!(hoarders.accounting.raid_items_bought, 0);
    assert_eq!(hoarders.accounting.services, 20 * PRIVATE_PRICES[0]);
}

/// Runs independent worlds on all cores and returns them in input order, so
/// reports stay byte-identical regardless of scheduling.
fn in_parallel<T: Sync, R: Send>(jobs: &[T], run: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut done: Vec<(usize, R)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(job) = jobs.get(i) else { return mine };
                        mine.push((i, run(job)));
                    }
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, r)| r).collect()
}

fn comparison_record(r: &Run, name: &str) -> serde_json::Value {
    serde_json::json!({"variant":name,"model":r.model,"scenario":r.scenario,"seed":r.seed,
        "acceptance":r.acceptance,"accounting":r.accounting,"newcomer_cohorts":r.newcomer_cohorts,
        "final_day":r.days.last(),
        "reference_money_path":if r.model.name=="reference" && r.scenario=="stable_20" {
            r.days.iter().map(|d|if d.qualified>0 {Some(d.active_money as f64/(d.qualified*70000) as f64)} else {None}).collect::<Vec<_>>()
        } else {vec![]},
        "tail_mean_quest_minutes": r.days.iter().rev().take(90).map(|d|d.quest_minutes).sum::<i64>() as f64 /90.0,
        "tail_mean_gathering_minutes":r.days.iter().rev().take(90).map(|d|d.gathering_minutes).sum::<i64>() as f64 /90.0})
}
fn run_experiments(output: &str, baseline: &[Run]) {
    let mut records: Vec<_> = baseline
        .iter()
        .filter(|r| r.mode == "adaptive")
        .map(|r| comparison_record(r, "current"))
        .collect();
    for experiment in EXPERIMENTS {
        let mut jobs = Vec::new();
        for model in MODELS {
            for scenario in SCENARIOS {
                for seed in SEEDS {
                    jobs.push((model, scenario, seed));
                }
            }
        }
        let runs = in_parallel(&jobs, |&(model, scenario, seed)| {
            simulate_experiment(scenario, seed, true, DAYS, model, Some(experiment))
        });
        let directory = format!("{output}/experiments/{}", experiment.name);
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(
            format!("{directory}/runs.json"),
            serde_json::to_vec(&runs).unwrap(),
        )
        .unwrap();
        for r in &runs {
            records.push(comparison_record(r, experiment.name));
        }
        eprintln!(
            "Experimental variant {}: 480 virtual years, all accounting/labor/budget invariants passed",
            experiment.name
        );
    }
    std::fs::write(
        format!("{output}/comparison.json"),
        serde_json::to_vec(&records).unwrap(),
    )
    .unwrap();
    let mut text = String::from(
        "# Experimental economy comparison\n\nCurrent means the implemented coin-only budget policy, with private-block travel disabled, prior-day eligibility and the 500-coin newcomer minimum. Every variant pays the real starter quests. All assumptions, prices and service participation are uncalibrated. Each variant runs all five assumption sets, twelve scenarios and eight seeds; current production and frozen-neutral controls remain in the parent report. Candidate results cannot unlock the current release gate.\n\nNormal-population results below pool stable and growing populations: sixteen runs and 48 late newcomers per row. Money and market goals retain their previous thresholds; kit completion within 60 session minutes is an additional separate diagnostic. Unfinished players remain in the denominator.\n\n| Variant / assumptions | Money passed | Market affordability passed | Both passed | Late kits | Late kits within 60 min |\n|---|---:|---:|---:|---:|---:|\n",
    );
    let mut verdicts = Vec::new();
    for name in std::iter::once("current").chain(EXPERIMENTS.iter().map(|e| e.name)) {
        let mut full = 0;
        for model in MODELS {
            let group: Vec<_> = records
                .iter()
                .filter(|r| {
                    r["variant"] == name
                        && r["model"]["name"] == model.name
                        && matches!(
                            r["scenario"].as_str(),
                            Some("stable_20" | "growth_5_to_20")
                        )
                })
                .collect();
            let money = group
                .iter()
                .filter(|r| r["acceptance"]["money_target_met"] == true)
                .count();
            let market = group
                .iter()
                .filter(|r| r["acceptance"]["starter_affordability_met"] == true)
                .count();
            let both = group
                .iter()
                .filter(|r| {
                    r["acceptance"]["money_target_met"] == true
                        && r["acceptance"]["starter_affordability_met"] == true
                })
                .count();
            full += both;
            let cohorts: Vec<_> = group
                .iter()
                .flat_map(|r| r["newcomer_cohorts"].as_array().unwrap())
                .filter(|c| c["joined_day"] == 301)
                .collect();
            let total: u64 = cohorts.iter().map(|c| c["players"].as_u64().unwrap()).sum();
            let kits: u64 = cohorts.iter().map(|c| c["kits"].as_u64().unwrap()).sum();
            let timely: u64 = cohorts
                .iter()
                .map(|c| c["kits_within_60_minutes"].as_u64().unwrap())
                .sum();
            text.push_str(&format!("| {name} / {} | {money}/16 | {market}/16 | {both}/16 | {kits}/{total} | {timely}/{total} |\n",model.name));
        }
        verdicts.push(serde_json::json!({"variant":name,"normal_runs":80,"both_passed":full,"passed":full==80}));
    }
    text.push_str("\n## Declared experiments\n\nIssuance replaces unlimited contract coins with recent signed net removal plus a smoothed target-supply correction over 30/60/120 days. New grants subtract from that budget; expansion/contraction is limited to max(10% of yesterday, 25 coins per eligible player) per day. Funding is capped at 1,200/eligible identity/day. Twenty percent is reserved for identities in their first fourteen days. Current uses known prior-day identities with five recent active minutes, whether present today or absent; historical candidates use present identities and immediate arrivals. Current subtracts yesterday's grants; historical candidates subtract same-day grants. Rounding priority rotates daily, no first-come pool. Unspent allowances expire, not promised rewards; there are no pending multi-day contracts in this model. Each offered reward is fixed before its simulated work.\n\nServices cost 25 coins to save two contract-travel minutes, or the production repair price per iron-equivalent (up to three/day). They require a protected 1,000-coin wallet reserve and economic benefit at the player's reservation values. Willingness is 0%, 35% or 70% per day; hoarders always refuse. Actual spend is lower than willingness, never automatically imposed. Repairs meet wear needs without creating tradable ingots. A starter-material variant grants 3/8/8/8 iron and one initial food bundle through at most the first four completed contracts while still unequipped: finite NPC-created goods, separately reconciled from mining.\n\nBudgeted variants value the first ten nontransferable contract progress points at an assumed five coins each, to model some noncurrency motivation. Difficulty retains the production lifetime-coin earning curve; noncurrency progression is tracked separately. The reported personal progression gate requires ten contracts and 120 iron-gathering minutes; it does not model advanced recipes, item trading or player demand for those recipes. It is not evidence that rich players will choose mining.\n\nMarket affordability probes use the actual candidate daily allowance for a hypothetical new entrant, fixed at the day's budget/price/policy for up to a year. Materials, self-gathering and service benefits are excluded from that coin-only probe and included in actual cohort progression. The baseline probe remains unchanged. Zero allowance is not treated as unlimited income.\n\nLimitations: daily allowances can offer smaller coin rewards; agents may choose gathering instead. Historical candidates include hypothetical travel; current production has no travel benefit or charge. Current has repairs; no new free materials or bonus XP. shops_fund_quests is the current policy with one change: coins spent on cores, pickaxes and raid items are counted as removed money and so fund later daily quests, which production does not do. Historical material/XP assumptions remain candidate comparisons. The current agent model uses the hunting repeatable route; API/plugin tests cover fishing and farming, whose action rates are not calibrated here. SQL/API tests verify production reservations and durable delivery; multi-day promises, outages and multi-session quest progress are not represented in this agent model. Affordability probes follow the starter quests, pay for the required core and armor iron, then hold the hypothetical share fixed. The repair benefit is approximated as iron-equivalent wear, rather than executing Bukkit durability rules. Historical XP has assumed utility; the diagnostic mining gate is not a production crafting restriction. Starter-quest minutes are assumptions; their rewards are the production table. Carried agent progress does not emulate 24-hour expiry or furnace parallelism; do not infer live completion times from it. Raw full traces are in experiments/<variant>/runs.json; comparison.json includes every scenario, accounting totals and censored cohorts. Do not deploy a candidate solely because its pooled averages look favorable.\n");
    std::fs::write(format!("{output}/comparison.md"), &text).unwrap();
    std::fs::write(
        format!("{output}/experiment-acceptance.json"),
        serde_json::to_vec_pretty(&verdicts).unwrap(),
    )
    .unwrap();
}

#[test]
#[ignore = "full seeded year suite; run by CI and scripts/simulate-economy.sh"]
fn economy_simulation_year() {
    let output =
        std::env::var("ECONOMY_SIM_OUTPUT").unwrap_or_else(|_| "reports/economy".into());
    std::fs::create_dir_all(&output).unwrap();
    let minutes: Vec<i64> =
        (0..STARTER_QUESTS.len()).map(|step| starter_minutes(step, MODELS[0])).collect();
    let assumptions = serde_json::json!({"calibration":"synthetic sensitivity envelope; no live measurements","labor":"minute budget shared between combat, iron and food; gathering adapts to private needs and lagged sell-through","eligible_kills_per_minute":"per model","travel_minutes_per_contract":3,"daily_play_minutes_by_kind":[30,20,60,120,60,90,90],"skill_percent_range":[75,125],"daily_productivity_percent_range":[80,120],"trader_productivity_percent":150,"time_value_percent_of_first_daily_quest":"per model, spread evenly over players","seller_floor_and_buyer_limit":"own time per unit at today's yield","starter_minutes_reference":minutes,"casino_pool_start":CASINO_POOL_SEED,"starter_axe_iron":3,"starter_iron":27,"starter_food_bundles":1,"food_use_per_active_hour":1,"outstanding_need_caps":[12,3],"sell_through_ema_new_weight":0.25,"initial_sell_through":0.25,"price_sample":"market open after self-use, before purchases; concurrent full basket availability","kit_probe_limit_contracts":DAYS*ECONOMY_DAILY_CONTRACT_LIMIT as usize,"cohort_timing":"active minutes measured through end of completion session, conservative; incomplete players censored","release_gate_scenarios":["stable_20","growth_5_to_20"],"release_gate_models":"all five; existing thresholds unchanged","paired_exogenous_streams":["attendance","productivity"],"limitations":["no measured Minecraft productivity","all 36 starter quests in order with production rewards but assumed minutes, then the hunting route; other daily routes uncalibrated","only the first core, 10 mined iron and 24 armor iron of the starter quests touch modeled goods","only iron and food are traded","private teleport, clans, gifts and core fuel are not modeled","gamblers play a fixed number of rounds a day","repair benefit approximates iron-equivalent wear; no equipment durability or crafting engine","pending commitments covered by SQL tests rather than agent model","diagnostic mining gate is not a production crafting restriction","no long-lived pinned listings","no causal claim from endogenous RNG branches"]});
    std::fs::write(format!("{output}/manifest.json"),serde_json::to_vec_pretty(&serde_json::json!({
        "schema_version":6,"implemented_policy":IMPLEMENTED,"models":MODELS,"experiments":EXPERIMENTS,"experiment_rules":{"newcomer_days":NEWCOMER_DAYS,"newcomer_reserve_percent":20,"max_daily_allowance":MAX_DAILY_ALLOWANCE,"travel_price":TRAVEL_PRICE,"repair_price":REPAIR_PRICE,"private_block_prices":PRIVATE_PRICES,"miner_pickaxe_prices":PICKAXE_PRICES,"breach_charge_price":BREACH_PRICE,"raid_tnt_price":TNT_PRICE,"service_reserve":SERVICE_RESERVE,"daily_budget_step_percent":10,"daily_budget_step_floor_per_player":25,"burn_ema_new_weight":"1/7","progression_contracts":10,"progression_mining_minutes":120,"progression_point_assumed_coin_utility":5,"starter_contract_iron":[3,8,8,8],"starter_contract_food":[1,0,0,0],"release_gate":"implemented policy only; thresholds unchanged"},"rng":"SplitMix64 v1 with rejection sampling","days":DAYS,"seeds":SEEDS,"scenarios":SCENARIOS,
        "source_sha256":hash_token(concat!(include_str!("economy.rs"), include_str!("minigames.rs"), include_str!("market.rs"), include_str!("economy_simulation.rs"))),"initial_policy":EconomyControl::default(),"activity_rules":EconomyActivityRules::default(),
        "assumptions":assumptions
    })).unwrap()).unwrap();
    let mut jobs = Vec::new();
    for model in MODELS {
        for scenario in SCENARIOS {
            for seed in SEEDS {
                for adaptive in [true, false] {
                    jobs.push((model, scenario, seed, adaptive));
                }
            }
        }
    }
    let runs = in_parallel(&jobs, |&(model, scenario, seed, adaptive)| {
        simulate_model(scenario, seed, adaptive, DAYS, model)
    });
    let mut aggregate = BTreeMap::<String, Vec<&Run>>::new();
    for run in &runs {
        aggregate
            .entry(format!(
                "{} / {} / {}",
                run.model.name, run.scenario, run.mode
            ))
            .or_default()
            .push(run);
    }
    let mut summary = String::from(
        "# Economy simulation results\n\nSynthetic scenarios, not observed Minecraft prices. Production rules, five assumption sets × twelve scenarios × eight seeds × two policies = 960 virtual years; adaptive policy is paired with frozen neutral policy.\n\nAcceptance thresholds chosen before running: last-90-day mean active money per qualifying player between 0.5× and 1.5×70,000; starter basket available on at least 80% of those days and its 90th-percentile beginner earning time at most 60 active minutes. Model basket: 27 iron ingots and one food bundle; common sticks assumed freely available. Market quotes are sampled before purchases. This remains a quest-funded full-market-basket test; actual self-gathered and mixed-route progression is reported separately without weakening the gate.\n\n| Scenario / policy | Money target passed | Starter affordability passed | Median final total coins |\n|---|---:|---:|---:|\n",
    );
    for (name, group) in &aggregate {
        let mut totals: Vec<i64> = group
            .iter()
            .map(|r| r.days.last().unwrap().total_money)
            .collect();
        let money = group
            .iter()
            .filter(|r| r.acceptance.money_target_met)
            .count();
        let prices = group
            .iter()
            .filter(|r| r.acceptance.starter_affordability_met)
            .count();
        summary.push_str(&format!(
            "| {name} | {money}/8 | {prices}/8 | {} |\n",
            median(&mut totals).unwrap()
        ));
    }
    summary.push_str("\nFinal total includes inactive wallets; money acceptance uses qualifying wallets only. Three original regulars retire on day 300 and three newcomers replace them; old balances are retained.\n\n| Reference assumptions, adaptive, seed 42 | Day-30 starter quote | Day-365 starter quote | Day-365 earning minutes | Late newcomers with kit by year end |\n|---|---:|---:|---:|---:|\n");
    for r in runs
        .iter()
        .filter(|r| r.mode == "adaptive" && r.seed == 42 && r.model.name == "reference")
    {
        let old = &r.days[29];
        let last = r.days.last().unwrap();
        let quote = |d: &Day| {
            d.starter_quote
                .map(|p| p.to_string())
                .unwrap_or_else(|| "No complete basket".into())
        };
        let time = last
            .beginner_minutes
            .map(|m| m.to_string())
            .unwrap_or_else(|| {
                if last.beginner_beyond_year {
                    "Beyond one-year probe".into()
                } else {
                    "No complete basket".into()
                }
            });
        summary.push_str(&format!(
            "| {} | {} | {} | {} | {}/{} |\n",
            r.scenario,
            quote(old),
            quote(last),
            time,
            r.late_newcomers_with_kit,
            r.late_newcomers
        ));
    }
    summary.push_str("\n### Assumption sensitivity (adaptive policy, stable population)\n\nThese are uncalibrated hypotheses, not measured mining rates. Each result includes eight seeds. Cohort minutes count entire sessions; unfinished players remain in the completion denominator.\n\n| Assumptions | Money passed | Market affordability passed | Late kits acquired | Completed late kit minutes p90 |\n|---|---:|---:|---:|---:|\n");
    for model in MODELS {
        let group: Vec<_> = runs
            .iter()
            .filter(|r| {
                r.model.name == model.name && r.scenario == "stable_20" && r.mode == "adaptive"
            })
            .collect();
        let late: Vec<_> = group
            .iter()
            .flat_map(|r| r.newcomer_cohorts.iter().filter(|c| c.joined_day == 301))
            .collect();
        let done: usize = late.iter().map(|c| c.kits).sum();
        let all: usize = late.iter().map(|c| c.players).sum();
        let p90s: Vec<_> = late
            .iter()
            .filter_map(|c| c.kit_active_minutes_p90)
            .collect();
        summary.push_str(&format!(
            "| {} | {}/8 | {}/8 | {done}/{all} | {} |\n",
            model.name,
            group
                .iter()
                .filter(|r| r.acceptance.money_target_met)
                .count(),
            group
                .iter()
                .filter(|r| r.acceptance.starter_affordability_met)
                .count(),
            percentile(p90s)
                .map(|v| format!("{v} (p90 of cohort p90s)"))
                .unwrap_or_else(|| "No completed kits".into())
        ));
    }
    summary.push_str("\n### How much players value their time\n\nThe least certain assumption: sellers never go below their own time, buyers never above it. The live policy is rerun with cheaper and more expensive time (percent of a first daily quest's pay per minute). These runs inform, but do not change, the release gate.\n\n| Time value | Scenario | Money passed | Market affordability passed | Median money ratio, last 90 days | Median starter kit price, last 90 days |\n|---|---|---:|---:|---:|---:|\n");
    for model in std::iter::once(MODELS[0]).chain(TIME_VALUE_SENSITIVITY) {
        for scenario in ["stable_20", "growth_5_to_20"] {
            let group = in_parallel(&SEEDS, |&seed| simulate_model(scenario, seed, true, DAYS, model));
            let mut ratios: Vec<i64> = group
                .iter()
                .filter_map(|r| r.acceptance.tail_money_ratio.map(|v| (v * 100.0).round() as i64))
                .collect();
            let mut kits: Vec<i64> = group
                .iter()
                .flat_map(|r| r.days.iter().rev().take(90).filter_map(|d| d.starter_quote))
                .collect();
            let [low, high] = model.time_value_percent;
            summary.push_str(&format!(
                "| {low}-{high}% | {scenario} | {}/8 | {}/8 | {:.2} | {} |\n",
                group.iter().filter(|r| r.acceptance.money_target_met).count(),
                group.iter().filter(|r| r.acceptance.starter_affordability_met).count(),
                median(&mut ratios).unwrap_or(0) as f64 / 100.0,
                median(&mut kits).map_or_else(|| "No complete kit".into(), |v| v.to_string()),
            ));
        }
    }
    summary.push_str("\nAxes (3 iron), full kits, calendar days, active minutes and incomplete counts for starting and late cohorts are in runs.json. Day-301 newcomers face the actual evolving market, spend a finite play budget, self-gather and buy individual pieces; they do not use the frozen-price probe. Starter basket availability can fail while players successfully equip themselves. Labor choice uses posted personal reservation prices and lagged sales, without future information.\n");
    summary.push_str("\nKnown limits: starter-quest minutes, the value of time, gathering rates, eligible kills/minute, demand, seller price changes and minigame participation are explicit behavioral assumptions. The model does not reproduce Minecraft navigation, AuthMe, spawn tagging, client behavior or bot detection. Empty markets have no invented price. Hoarding and inactive alternate accounts can break monetary targets; extra accounts are identities, not proven humans. Existing SQL tests cover transactional retries and concurrency; this suite covers long-run arithmetic and modeled behavior.\n");
    summary.push_str("\n[Experimental policy comparison](comparison.md) evaluates seven alternatives across all assumption sets and scenarios (3,360 additional virtual years). These experimental rules are not deployed; the current release gate above remains in force.\n");
    std::fs::write(format!("{output}/summary.md"), &summary).unwrap();
    std::fs::write(
        format!("{output}/runs.json"),
        serde_json::to_vec(&runs).unwrap(),
    )
    .unwrap();
    let mut csv = String::from(
        "model,scenario,mode,seed,day,identities,present,qualified,total_money,active_money,target,level,fee_bps,issued,net_games,fees,trade_volume,median_balance,top_tenth_share,starter_quote,beginner_minutes,beginner_days,beginner_beyond_year,iron_sale_price,food_sale_price,axes_owned,kits_owned,unmet_iron,quest_minutes,gathering_minutes,starter_issued,own_time_minutes,casino_pool\n",
    );
    for r in &runs {
        for d in &r.days {
            let opt = |v: Option<i64>| v.map(|x| x.to_string()).unwrap_or_default();
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.6},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                r.model.name,
                r.scenario,
                r.mode,
                r.seed,
                d.day,
                d.identities,
                d.present,
                d.qualified,
                d.total_money,
                d.active_money,
                d.target,
                d.level,
                d.fee_bps,
                d.issued,
                d.net_games,
                d.fees,
                d.trade_volume,
                d.median_balance,
                d.top_tenth_share,
                opt(d.starter_quote),
                opt(d.beginner_minutes),
                d.beginner_days.map(|x| x.to_string()).unwrap_or_default(),
                d.beginner_beyond_year,
                opt(d.iron_sale_price),
                opt(d.food_sale_price),
                d.axes_owned, d.kits_owned, d.unmet_iron, d.quest_minutes, d.gathering_minutes,
                d.starter_issued, d.own_time_minutes, d.casino_pool
            ));
        }
    }
    std::fs::write(format!("{output}/daily.csv"), csv).unwrap();
    println!("{summary}");
    let failures: Vec<String> = runs
        .iter()
        .filter(|r| {
            r.mode == "adaptive"
                && matches!(r.scenario.as_str(), "stable_20" | "growth_5_to_20")
                && (!r.acceptance.money_target_met || !r.acceptance.starter_affordability_met)
        })
        .map(|r| {
            format!(
                "{} / {} seed {}: money={}, affordability={}",
                r.model.name,
                r.scenario,
                r.seed,
                r.acceptance.money_target_met,
                r.acceptance.starter_affordability_met
            )
        })
        .collect();
    std::fs::write(format!("{output}/acceptance.json"),serde_json::to_vec_pretty(&serde_json::json!({"passed":failures.is_empty(),"failures":failures,"strict":std::env::var("ECONOMY_SIM_STRICT").as_deref()==Ok("1")})).unwrap()).unwrap();
    run_experiments(&output, &runs);
    if !failures.is_empty() {
        eprintln!(
            "Economic acceptance FAILED in {} normal-population runs; accounting invariants passed. See {output}/acceptance.json",
            failures.len()
        );
    }
    if std::env::var("ECONOMY_SIM_STRICT").as_deref() == Ok("1") {
        assert!(
            failures.is_empty(),
            "economic release acceptance failed; see {output}/summary.md and acceptance.json"
        );
    }
}
