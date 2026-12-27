//! Phase 25 (Part VII): 6 Brand-New Wacky Mini-Systems.
//!
//! 1. Cultivation MLM ("Sovereign Ascension Pyramid" sects)
//! 2. Wandering "Old Beggar" Scam-Manual Roulette (10c / 50c / 200c)
//! 3. Haunted Roadside Inns with weird midnight wooden-board rules
//! 4. Jianghu Tabloid Broadsheets (7-day gossip rag with dynamic hooks & rival commentary)
//! 5. Cursed Estate-Sale Mystery Boxes at Auctions (ladle+debt / Heaven manual / Old Monster)
//! 6. Celestial Weather-Betting & Spirit-Umbrella Cartels (unified with `world_depth.rs`)
//!
//! Determinism: uses isolated `SimRng::derive` streams, ordered structures, and `#[serde(default)]`
//! save fields. Zero em-dashes.

use crate::components::{
    Cultivation, Dead, DirectPlayerControl, DisguisedOldMonster, DisplayName, Faction, Health,
    HostileAi, Inventory, ItemKind, ProperName, Qi, StableId, Wallet,
};
use crate::crime_justice::{CrimeJusticeState, current_settlement_key};
use crate::grid::GridPos;
use crate::items::spawn_standard_item;
use crate::nemesis::NemesisBoard;
use crate::persona_stats::{PersonaStats, adjust_sanity};
use crate::rng::{SimRng, WorldSeed, streams};
use crate::sim::Simulation;
use crate::skills::{SkillId, practice};
use crate::systems::{GameTime, push_log};
use crate::titles_epithets::{EarnedTitles, award_player_epithet};
use crate::world_depth::{WeatherKind, WorldDepthState, active_weather_for_player, next_week_weather_forecast};
use crate::world_sim::WorldState;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

/// One printed headline inside the 7-day Jianghu Tabloid Broadsheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TabloidStory {
    pub title: String,
    pub woodblock_icon: String,
    pub body: String,
    pub rival_comment: String,
}

impl Default for TabloidStory {
    fn default() -> Self {
        Self {
            title: String::new(),
            woodblock_icon: "gossip".to_string(),
            body: String::new(),
            rival_comment: String::new(),
        }
    }
}

/// Active teahouse wager on the regional weather 7 days ahead (3:1 payout).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeatherBet {
    pub target_weather: WeatherKind,
    pub wager_copper: u64,
    pub placed_day: u32,
    pub settle_day: u32,
}

/// One selectable choice inside an organic in-world encounter popup.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorldEventChoice {
    pub label: String,
    pub hint: String,
    pub accent: bool,
    pub gate_tag: String,
    pub disabled: bool,
}

/// Kind of organic Part VII / procedural in-world encounter.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorldEventKind {
    #[default]
    OldBeggarScam,
    HauntedInnArrival,
    HauntedInnStep,
    MlmPitch,
    MlmApproach,
    TabloidHawker,
    WeatherBookie,
    UmbrellaFrenzy,
    Checkpoint,
    ImperialMemorial,
    Procedural,
    MainSaga,
    CompanionArc,
}

/// Context where the player is naturally wandering when an encounter checks to fire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrganicEventContext {
    RoadTravel,
    SettlementStroll,
    TeahouseVisit,
}

/// Pending atmospheric encounter popup queued by organic gameplay.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PendingWorldEvent {
    pub id: u64,
    pub kind: WorldEventKind,
    pub badge: String,
    pub title: String,
    pub body: String,
    pub choices: Vec<WorldEventChoice>,
    pub rarity: String,
    pub actor_tag: String,
    pub chain_progress: String,
    pub blueprint_id: String,
    pub outcomes: Vec<crate::proc_events::ResolvedChoiceOutcome>,
}

/// Persistent Phase 25 (Part VII) wacky mini-system state.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WackyMiniState {
    // 1. Cultivation MLM ("Sovereign Ascension Pyramid")
    pub mlm_active: bool,
    pub mlm_rank: u8,
    pub mlm_direct_recruits: Vec<String>,
    pub mlm_downline_cousins: u32,
    pub mlm_daily_qi_harvested: u32,
    pub mlm_heat: u8,
    pub mlm_busts: u32,
    pub mlm_last_log: String,
    // 2. Wandering Old Beggar Scam-Manual Roulette
    pub beggar_rolls: u32,
    pub beggar_scams_bought: u32,
    pub beggar_jackpots: u32,
    pub beggar_last_result: String,
    // 3. Haunted Roadside Inns with Midnight Rules
    pub haunted_inn_active: bool,
    pub haunted_inn_rules: Vec<String>,
    pub haunted_inn_step: u8,
    pub haunted_inn_rules_broken: u8,
    pub haunted_inn_stays_survived: u32,
    pub haunted_inn_last_log: String,
    // 4. Jianghu Tabloid Broadsheets (7-day cycle)
    pub tabloid_issue_num: u32,
    pub tabloid_last_day: u32,
    pub tabloid_headlines: Vec<TabloidStory>,
    pub tabloid_recent_hooks: Vec<(String, String)>,
    pub tabloids_bought: u32,
    // 5. Cursed Estate-Sale Mystery Boxes
    pub estate_boxes_cracked: u32,
    pub estate_debt_copper: u64,
    pub estate_last_outcome: String,
    // 6. Weather Betting & Spirit-Umbrella Cartel
    pub weather_bet: Option<WeatherBet>,
    pub weather_bets_won: u32,
    pub weather_bets_lost: u32,
    pub umbrella_cartel_active_until_day: u32,
    pub umbrella_cartel_profits: u64,
    // Organic in-world encounter delivery
    pub pending_event: Option<PendingWorldEvent>,
    pub next_event_id: u64,
    pub last_organic_event_day: u32,
    pub organic_event_steps: u32,
    pub last_tabloid_hawked_issue: u32,
}

const MLM_RECRUIT_NAMES: &[&str] = &[
    "Gullible Cousin Zhou",
    "Sleepy Outer Disciple Lin",
    "Hopeful Herb-Boy Meng",
    "Ambitious Turnip-Vendor Wu",
    "Wide-Eyed Novice Tang",
    "Borrowed-Copper Junior Sun",
    "Third-Uncle's Nephew Chen",
    "Sweaty Courtyard Sweeper Gao",
];

const HAUNTED_RULES_POOL: &[&str] = &[
    "Do not answer if someone calls your name twice after midnight.",
    "Leave one rice bowl outside Room 4 before snuffing the lamp.",
    "Never look at the innkeeper's shadow when pouring tea.",
    "Knock three times on the bedpost if the bronze bell rings backwards.",
    "Do not open the window for anyone claiming to deliver warm buns.",
    "Keep both boots facing the door or wear a bamboo hat in bed.",
];

fn player_entity(world: &World) -> Option<Entity> {
    world
        .iter_entities()
        .find(|er| er.contains::<DirectPlayerControl>() && er.get::<Dead>().is_none())
        .map(|er| er.id())
}

fn give_item_to_player(world: &mut World, player: Entity, item_id: &str) -> Option<Entity> {
    let e = spawn_standard_item(world, item_id)?;
    let added = if let Some(mut inv) = world.get_mut::<Inventory>(player) {
        inv.items.push(e);
        true
    } else {
        false
    };
    if !added && let Some(ppos) = world.get::<GridPos>(player).copied() {
        world.entity_mut(e).insert(ppos);
    }
    Some(e)
}

fn is_overland(world: &World) -> bool {
    world
        .get_resource::<WorldState>()
        .is_some_and(|ws| ws.overland_active && ws.in_overworld_map)
}

fn spawn_local_hostile(
    world: &mut World,
    player: Entity,
    preferred_ids: &[&str],
    display_name: &str,
    extra_hp: i32,
    is_old_monster: bool,
    gift_item: Option<&str>,
) -> Option<Entity> {
    if is_overland(world) {
        return None;
    }
    let ppos = world.get::<GridPos>(player).copied()?;
    let reg = world.resource::<crate::content::ContentRegistry>().clone();
    let cid = preferred_ids
        .iter()
        .copied()
        .find(|id| reg.creatures.contains_key(*id))?;
    let def = reg.creatures.get(cid)?;
    let spot = [
        GridPos::new(ppos.x + 1, ppos.y),
        GridPos::new(ppos.x - 1, ppos.y),
        GridPos::new(ppos.x, ppos.y + 1),
        GridPos::new(ppos.x, ppos.y - 1),
        GridPos::new(ppos.x + 1, ppos.y + 1),
        GridPos::new(ppos.x - 1, ppos.y - 1),
    ]
    .into_iter()
    .find(|p| world.resource::<crate::grid::TileMap>().in_bounds(*p) && world.resource::<crate::grid::TileMap>().is_walkable(*p))
    .unwrap_or(ppos);

    let next_id = {
        let mut n = world.resource_mut::<crate::sim::NextStableId>();
        n.0 += 1;
        n.0
    };
    let e = world
        .spawn((
            StableId(next_id),
            crate::components::CreatureKind(cid.to_string()),
            DisplayName(display_name.to_string()),
            ProperName,
            spot,
            Faction("black_wind_bandits".to_string()),
            Health { current: def.max_hp + extra_hp, max: def.max_hp + extra_hp },
            crate::components::Energy { current: 0, speed: def.speed },
            crate::components::Combat { damage: def.damage, accuracy: def.accuracy, armor: def.armor },
            crate::components::Vision { radius: def.sight_radius },
            crate::components::BlocksMovement,
            HostileAi,
            crate::components::Intent(None),
        ))
        .id();
    if is_old_monster {
        world.entity_mut(e).insert(DisguisedOldMonster {
            unveiled: true,
            hostile: true,
            realm_tier: 3,
            reward_given: false,
        });
    }
    if let Some(gift_id) = gift_item
        && let Some(item_e) = spawn_standard_item(world, gift_id)
    {
        world.entity_mut(e).insert(Inventory { items: vec![item_e], capacity: 20.0 });
    }
    Some(e)
}

/// Push a recent deed hook for the 7-day Jianghu Tabloid Broadsheet (keeps last 12).
pub fn push_tabloid_hook(world: &mut World, icon: &str, headline: impl Into<String>) {
    if world.get_resource::<WackyMiniState>().is_none() {
        world.insert_resource(WackyMiniState::default());
    }
    let mut wm = world.resource_mut::<WackyMiniState>();
    wm.tabloid_recent_hooks.push((icon.to_string(), headline.into()));
    if wm.tabloid_recent_hooks.len() > 12 {
        wm.tabloid_recent_hooks.remove(0);
    }
}

/// True when Rainstorm/Thunderstorm or a player-invoked rainstorm cartel window is active.
pub fn is_rain_cartel_active(world: &World) -> bool {
    let w = active_weather_for_player(world);
    if matches!(w, WeatherKind::Rainstorm | WeatherKind::Thunderstorm) {
        return true;
    }
    let cur_day = world.get_resource::<GameTime>().map_or(0, |t| t.day() as u32);
    world
        .get_resource::<WackyMiniState>()
        .is_some_and(|wm| wm.umbrella_cartel_active_until_day >= cur_day && wm.umbrella_cartel_active_until_day > 0)
}

/// Bust an overheated Cultivation MLM pyramid: reset downline, award sticky epithet, spawn avengers.
pub fn bust_mlm_pyramid(world: &mut World) -> String {
    let (recruits, cousins) = {
        let Some(mut wm) = world.get_resource_mut::<WackyMiniState>() else {
            return String::new();
        };
        let r = wm.mlm_direct_recruits.len();
        let c = wm.mlm_downline_cousins;
        wm.mlm_active = false;
        wm.mlm_rank = 0;
        wm.mlm_direct_recruits.clear();
        wm.mlm_downline_cousins = 0;
        wm.mlm_heat = 0;
        wm.mlm_busts = wm.mlm_busts.saturating_add(1);
        (r, c)
    };
    let skey = current_settlement_key(world);
    if let Some(mut cj) = world.get_resource_mut::<CrimeJusticeState>() {
        cj.ledgers.entry(skey).or_default().unmasked_heat_copper += 45;
    }
    award_player_epithet(world, "pyramid_qi_swindler");
    push_tabloid_hook(
        world,
        "mlm_bust",
        format!("Law-Enforcement Hall busts Sovereign Ascension Pyramid ({recruits} recruits, {cousins} cousins)!"),
    );
    if let Some(player) = player_entity(world) {
        let _ = spawn_local_hostile(
            world,
            player,
            &["law_enforcement_elder", "sect_elder"],
            "Law-Enforcement Hall Bailiff",
            10,
            false,
            Some("spirit_stone"),
        );
        let _ = spawn_local_hostile(
            world,
            player,
            &["sect_disciple", "jackal_bandit"],
            "Furious Downline Cousin",
            4,
            false,
            None,
        );
    }
    let msg = format!(
        "BUSTED! Sect Law-Enforcement Hall kicks in your door over the pyramid scheme ({recruits} recruits, {cousins} cousins)! +45 town heat, sticky epithet gained, angry avengers arrive!"
    );
    if let Some(mut wm) = world.get_resource_mut::<WackyMiniState>() {
        wm.mlm_last_log = msg.clone();
    }
    push_log(world, msg.clone());
    msg
}

/// Publish a fresh 7-day Jianghu Tabloid issue weaving recent hooks, sticky epithets, and Nemesis mockery.
pub fn publish_tabloid_issue(world: &mut World, day: u32) -> u32 {
    if world.get_resource::<WackyMiniState>().is_none() {
        world.insert_resource(WackyMiniState::default());
    }
    let pname = player_entity(world)
        .and_then(|p| world.get::<DisplayName>(p).map(|d| d.0.clone()))
        .unwrap_or_else(|| "A Mysterious Junior".to_string());
    let sticky_epi = player_entity(world)
        .and_then(|p| world.get::<EarnedTitles>(p))
        .and_then(|et| et.active_epithet_entry(false))
        .map(|e| e.label.clone());
    let nemesis_name = world
        .get_resource::<NemesisBoard>()
        .and_then(|nb| nb.ranked().into_iter().find(|n| n.is_active()).map(|n| n.name.clone()))
        .unwrap_or_else(|| "A Smug Teahouse Elder".to_string());
    let last_rumor = world
        .get_resource::<WorldState>()
        .and_then(|ws| ws.rumors.last().map(|r| r.rendered.clone()));
    let hooks: Vec<(String, String)> = world
        .resource::<WackyMiniState>()
        .tabloid_recent_hooks
        .iter()
        .rev()
        .take(2)
        .cloned()
        .collect();

    let mut stories = Vec::new();
    // Inject 1 live dynamic world headline pulled from active systems.
    let live_headline: Option<(String, String, String)> = if let Some((title, holder)) = world
        .get_resource::<crate::wulin_assembly::WulinAssemblyState>()
        .and_then(|w| w.five_greats.iter().next().map(|(k, v)| (k.clone(), v.clone())))
    {
        Some((
            "sword".to_string(),
            format!("FIVE GREATS CROWNED: {title}"),
            format!("{holder} seized the Cloud-Terrace title while rival sects sharpen knives below!"),
        ))
    } else if world
        .get_resource::<crate::jianghu_code::JianghuCodeState>()
        .is_some_and(|jc| jc.unmasked_hypocrite)
    {
        Some((
            "cartoon_face".to_string(),
            "WEIJUNZI MASK SHATTERED!".to_string(),
            format!("Tea-houses roar over {pname}'s exposed righteous hypocrisy! Even dogs bark at their seal."),
        ))
    } else if let Some(w) = world
        .get_resource::<crate::mortal_empire::MortalEmpireState>()
        .and_then(|e| e.active_jinyiwei_warrant.as_ref())
    {
        Some((
            "bounty".to_string(),
            format!("JINYIWEI MANHUNT: {}", w.target_name),
            format!("Crimson warrant posted at {} [{},{}] for {} ({}c reward).", w.target_site, w.x, w.y, w.charge, w.reward_copper),
        ))
    } else if let Some(fest) = crate::festivals::active_festival(world) {
        Some((
            "lantern".to_string(),
            format!("SPECIAL EDITION: {}", fest.label().to_ascii_uppercase()),
            fest.summary().to_string(),
        ))
    } else {
        world
            .get_resource::<crate::legacy_arts::LegacyArtsState>()
            .and_then(|la| la.inheritance_caves.iter().rev().find(|c| c.claimed_by.is_none()))
            .map(|cave| (
                "scroll".to_string(),
                format!("SEALED CAVE DISCOVERED NEAR {}", cave.site_name.to_ascii_uppercase()),
                format!("Rumors speak of {}'s sealed legacy waiting at [{},{}].", cave.founder_name, cave.overworld_xy.0, cave.overworld_xy.1),
            ))
    };
    if let Some((icon, title, body)) = live_headline {
        stories.push(TabloidStory {
            title,
            woodblock_icon: icon,
            body,
            rival_comment: format!("{nemesis_name}: 'Another loud chapter for the gullible crowd.'"),
        });
    }
    for (icon, text) in hooks {
        if stories.len() >= 3 {
            break;
        }
        stories.push(TabloidStory {
            title: format!("SCOOP: {}", icon.replace('_', " ").to_ascii_uppercase()),
            woodblock_icon: icon,
            body: text,
            rival_comment: format!("{nemesis_name} sneers: 'Typical shameless theatrics from {pname}.'"),
        });
    }
    if let Some(epi) = sticky_epi {
        stories.push(TabloidStory {
            title: format!("STREET NICKNAME WATCH: {epi}"),
            woodblock_icon: "cartoon_face".to_string(),
            body: format!("Woodblock sketch shows {pname} blushing furiously as tea-sellers shout '{epi}!'"),
            rival_comment: format!("{nemesis_name}: 'Frame this page and nail it to their sect gate.'"),
        });
    }
    if let Some(rumor) = last_rumor {
        stories.push(TabloidStory {
            title: "TEAHOUSE WHISPER COLUMN".to_string(),
            woodblock_icon: "gossip".to_string(),
            body: rumor,
            rival_comment: "Editor's note: We exaggerated by forty percent for ink readability.".to_string(),
        });
    }
    if stories.is_empty() {
        stories.push(TabloidStory {
            title: "QUIET WEEK IN THE CAPITAL".to_string(),
            woodblock_icon: "gossip".to_string(),
            body: format!("Local gossips anxiously await {pname}'s next cauldron explosion or tavern brawl."),
            rival_comment: format!("{nemesis_name}: 'Suspiciously quiet. Definitely scheming something stupid.'"),
        });
    }

    let mut wm = world.resource_mut::<WackyMiniState>();
    wm.tabloid_issue_num = wm.tabloid_issue_num.saturating_add(1);
    wm.tabloid_last_day = day;
    wm.tabloid_headlines = stories;
    wm.tabloid_issue_num
}

/// Daily tick invoked from `world_depth::tick_world_depth_day`.
pub fn tick_wacky_mini_day(world: &mut World, day: u32) {
    if world.get_resource::<WackyMiniState>().is_none() {
        world.insert_resource(WackyMiniState::default());
    }

    // 1. Cultivation MLM passive flow & heat climb.
    let mlm_tick = {
        let mut wm = world.resource_mut::<WackyMiniState>();
        if wm.mlm_active && !wm.mlm_direct_recruits.is_empty() {
            let direct = wm.mlm_direct_recruits.len() as u32;
            wm.mlm_downline_cousins = wm.mlm_downline_cousins.saturating_add(direct.min(3));
            let qi_gain = (direct * 2 + wm.mlm_downline_cousins).min(35);
            let copper_fee = ((direct + wm.mlm_downline_cousins) / 2).max(1);
            wm.mlm_daily_qi_harvested = wm.mlm_daily_qi_harvested.saturating_add(qi_gain);
            wm.mlm_heat = wm.mlm_heat.saturating_add(8 + direct.min(8) as u8);
            let bust = wm.mlm_heat >= 80;
            wm.mlm_last_log = format!("Downline tithe: +{qi_gain} Qi progress, +{copper_fee}c ({} heat).", wm.mlm_heat);
            Some((qi_gain, copper_fee, bust))
        } else {
            None
        }
    };
    if let Some((qi_gain, copper_fee, bust)) = mlm_tick {
        if let Some(player) = player_entity(world) {
            if let Some(mut c) = world.get_mut::<Cultivation>(player) {
                c.progress = c.progress.saturating_add(qi_gain);
            }
            if let Some(mut w) = world.get_mut::<Wallet>(player) {
                w.receive_copper_value(copper_fee as u64);
            }
        }
        if bust {
            bust_mlm_pyramid(world);
        }
    }

    // 2. 7-day Jianghu Tabloid publication.
    let should_publish = {
        let wm = world.resource::<WackyMiniState>();
        (wm.tabloid_issue_num == 0 && day >= 1) || day >= wm.tabloid_last_day.saturating_add(7)
    };
    if should_publish {
        let issue = publish_tabloid_issue(world, day);
        push_log(world, format!("[Jianghu Tabloid] Issue #{issue} hits teahouse counters (2c)!"));
    }

    // 3. Weather Bet settlement.
    let settle = {
        let wm = world.resource::<WackyMiniState>();
        wm.weather_bet.clone().filter(|b| day >= b.settle_day)
    };
    if let Some(bet) = settle {
        settle_weather_bet(world, bet, false);
    }
}

fn settle_weather_bet(world: &mut World, bet: WeatherBet, miracle_match: bool) -> String {
    let actual = active_weather_for_player(world);
    let won = if miracle_match {
        matches!(bet.target_weather, WeatherKind::Rainstorm | WeatherKind::Thunderstorm)
    } else {
        actual == bet.target_weather
    };
    {
        let mut wm = world.resource_mut::<WackyMiniState>();
        wm.weather_bet = None;
        if won {
            wm.weather_bets_won = wm.weather_bets_won.saturating_add(1);
        } else {
            wm.weather_bets_lost = wm.weather_bets_lost.saturating_add(1);
        }
    }
    if won {
        let payout = bet.wager_copper.saturating_mul(3);
        if let Some(player) = player_entity(world)
            && let Some(mut w) = world.get_mut::<Wallet>(player)
        {
            w.receive_copper_value(payout);
        }
        let msg = format!(
            "Weather Bet WON! Skies turned {} right on cue: +{payout}c (3:1 payout)!",
            if miracle_match { "stormy" } else { actual.label() }
        );
        push_log(world, msg.clone());
        msg
    } else {
        let msg = format!(
            "Weather Bet LOST: wagered {}c on {}, got {}. Teahouse bookie grins politely.",
            bet.wager_copper,
            bet.target_weather.label(),
            actual.label()
        );
        push_log(world, msg.clone());
        msg
    }
}

/// Core estate-box cracker callable from both `Simulation` and `items::handle_used`.
pub fn crack_estate_box_on_world(world: &mut World, actor: Entity, box_entity: Entity) -> Result<String, String> {
    let seed = world.get_resource::<WorldSeed>().map_or(11, |s| s.0);
    let count = world.get_resource::<WackyMiniState>().map_or(0, |wm| wm.estate_boxes_cracked);
    let mut rng = SimRng::derive(seed ^ (count as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15), streams::COMMERCE + 77);
    let roll = rng.range_inclusive(1, 100) as u8;
    crack_estate_box_with_roll(world, actor, box_entity, roll)
}

pub fn crack_estate_box_with_roll(
    world: &mut World,
    actor: Entity,
    box_entity: Entity,
    roll_1_to_100: u8,
) -> Result<String, String> {
    if let Some(mut inv) = world.get_mut::<Inventory>(actor) {
        inv.items.retain(|&e| e != box_entity);
    }
    if let Ok(ent) = world.get_entity_mut(box_entity) {
        ent.despawn();
    }
    if world.get_resource::<WackyMiniState>().is_none() {
        world.insert_resource(WackyMiniState::default());
    }
    let roll = roll_1_to_100.clamp(1, 100);
    let outcome = if roll <= 45 {
        let _ = give_item_to_player(world, actor, "rusty_estate_ladle");
        if crate::continuity::is_legally_dead_tax_exempt(world) {
            "Estate Box cracked! You pull out a dusty rusty ladle and 400c of unpaid debts, then wave your Diyu death certificate so the clerk cancels it on the spot!".to_string()
        } else {
            {
                let mut wm = world.resource_mut::<WackyMiniState>();
                wm.estate_debt_copper = wm.estate_debt_copper.saturating_add(400);
            }
            let skey = current_settlement_key(world);
            if let Some(mut cj) = world.get_resource_mut::<CrimeJusticeState>() {
                cj.ledgers.entry(skey).or_default().unmasked_heat_copper += 60;
            }
            "Estate Box cracked! Inside sits a dusty rusty ladle plus 400c of unpaid tavern tabs now stamped to your name (+60 town heat)!".to_string()
        }
    } else if roll <= 70 {
        let manuals = ["taiyi_sword_manual", "phoenix_nirvana_manual", "empyrean_canon_manual"];
        let pick = manuals[(roll as usize) % manuals.len()];
        let _ = give_item_to_player(world, actor, pick);
        let _ = give_item_to_player(world, actor, "mid_spirit_stone");
        push_tabloid_hook(world, "estate_jackpot", format!("Blind 35c estate box yields priceless {pick}!"));
        format!("JACKPOT! The dusty estate chest coughs up a priceless {pick} and a mid-grade spirit stone!")
    } else {
        let _ = spawn_local_hostile(
            world,
            actor,
            &["sect_elder", "law_enforcement_elder"],
            "Furious Box-Dwelling Old Monster",
            25,
            true,
            Some("mid_spirit_stone"),
        );
        push_tabloid_hook(
            world,
            "estate_monster",
            "Cultivator opens 35c blind estate box and wakes up a furious squatting Golden-Core Old Monster!",
        );
        "The lid explodes off! A Furious Box-Dwelling Old Monster tumbles out roaring: 'WHO BOUGHT MY BED FOR THIRTY-FIVE COPPER?!'".to_string()
    };
    {
        let mut wm = world.resource_mut::<WackyMiniState>();
        wm.estate_boxes_cracked = wm.estate_boxes_cracked.saturating_add(1);
        wm.estate_last_outcome = outcome.clone();
    }
    push_log(world, outcome.clone());
    Ok(outcome)
}

impl Simulation {
    pub fn wacky_mini(&self) -> &WackyMiniState {
        self.world().resource::<WackyMiniState>()
    }

    /// MLM #1: Buy the shady traveling Daoist's Downline Jade Slip starter kit (35c).
    pub fn mlm_buy_starter_kit(&mut self) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if self.wacky_mini().mlm_active {
            return Err("Your Sovereign Ascension Pyramid is already active.".to_string());
        }
        let paid = self
            .world_mut()
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.pay_copper_value(35));
        if !paid {
            return Err("Need 35c for the Downline Jade Slip starter kit.".to_string());
        }
        let _ = give_item_to_player(self.world_mut(), player, "downline_jade_slip");
        let msg = "You buy a glowing Downline Jade Slip (35c)! Sovereign Ascension Pyramid Rank 1 opened (+12 heat).".to_string();
        {
            let mut wm = self.world_mut().resource_mut::<WackyMiniState>();
            wm.mlm_active = true;
            wm.mlm_rank = 1;
            wm.mlm_heat = wm.mlm_heat.saturating_add(12);
            wm.mlm_last_log = msg.clone();
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// MLM #2: Pitch an Outer Disciple over cheap tea (10c). Triggers Law-Enforcement bust at >= 80 heat.
    pub fn mlm_recruit_disciple(&mut self) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if !self.wacky_mini().mlm_active {
            return Err("Buy the Downline Jade Slip starter kit (35c) first.".to_string());
        }
        let paid = self
            .world_mut()
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.pay_copper_value(10));
        if !paid {
            return Err("Need 10c for tea and glossy jade pamphlets.".to_string());
        }
        let (rec_name, rank, heat, should_bust) = {
            let mut wm = self.world_mut().resource_mut::<WackyMiniState>();
            let idx = (wm.mlm_direct_recruits.len() + wm.mlm_busts as usize) % MLM_RECRUIT_NAMES.len();
            let name = MLM_RECRUIT_NAMES[idx].to_string();
            wm.mlm_direct_recruits.push(name.clone());
            wm.mlm_downline_cousins = wm.mlm_downline_cousins.saturating_add(1);
            let n = wm.mlm_direct_recruits.len();
            wm.mlm_rank = if n >= 6 { 3 } else if n >= 3 { 2 } else { 1 };
            wm.mlm_heat = wm.mlm_heat.saturating_add(16);
            (name, wm.mlm_rank, wm.mlm_heat, wm.mlm_heat >= 80)
        };
        if should_bust {
            return Ok(bust_mlm_pyramid(self.world_mut()));
        }
        let msg = format!("{rec_name} signs up for your downline (Rank {rank}, heat {heat}/80)!");
        self.world_mut().resource_mut::<WackyMiniState>().mlm_last_log = msg.clone();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// MLM #3: Collect an immediate Qi dividend pulse from your active downline (+10 heat).
    pub fn mlm_harvest_now(&mut self) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let (qi_gain, copper_fee, heat, should_bust) = {
            let mut wm = self.world_mut().resource_mut::<WackyMiniState>();
            if !wm.mlm_active || wm.mlm_direct_recruits.is_empty() {
                return Err("Recruit at least one gullible disciple before harvesting dividends.".to_string());
            }
            let direct = wm.mlm_direct_recruits.len() as u32;
            let qg = (direct * 3 + wm.mlm_downline_cousins).min(40);
            let cf = ((direct + wm.mlm_downline_cousins) / 2).max(2);
            wm.mlm_daily_qi_harvested = wm.mlm_daily_qi_harvested.saturating_add(qg);
            wm.mlm_heat = wm.mlm_heat.saturating_add(10);
            (qg, cf, wm.mlm_heat, wm.mlm_heat >= 80)
        };
        if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
            c.progress = c.progress.saturating_add(qi_gain);
        }
        if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
            w.receive_copper_value(copper_fee as u64);
        }
        if should_bust {
            return Ok(bust_mlm_pyramid(self.world_mut()));
        }
        let msg = format!("Collected downline tithe: +{qi_gain} Qi progress, +{copper_fee}c (heat {heat}/80).");
        self.world_mut().resource_mut::<WackyMiniState>().mlm_last_log = msg.clone();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Wandering Old Beggar Scam-Manual Roulette (tier 1=10c, 2=50c, 3=200c).
    pub fn buy_old_beggar_manual(&mut self, tier: u8) -> Result<String, String> {
        let seed = self.seed();
        let rolls = self.wacky_mini().beggar_rolls;
        let mut rng = SimRng::derive(
            seed ^ (rolls as u64 + 1).wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ (tier as u64 * 17),
            streams::COMMERCE + 89,
        );
        let roll = rng.range_inclusive(1, 100) as u8;
        self.buy_old_beggar_manual_with_roll(tier, roll)
    }

    /// Deterministic helper for the Old Beggar roulette (80% scam, 15% flawed draft, 5% Heaven scripture).
    pub fn buy_old_beggar_manual_with_roll(&mut self, tier: u8, roll_1_to_100: u8) -> Result<String, String> {
        let t = tier.clamp(1, 3);
        let cost: u64 = match t {
            1 => 10,
            2 => 50,
            _ => 200,
        };
        let player = self.player().ok_or("No active protagonist.")?;
        let paid = self
            .world_mut()
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.pay_copper_value(cost));
        if !paid {
            return Err(format!("Need {cost}c for the beggar's 'peerless' secret manual."));
        }
        let roll = roll_1_to_100.clamp(1, 100);
        let msg = if roll <= 80 {
            let _ = give_item_to_player(self.world_mut(), player, "foot_massage_manual");
            practice(self.world_mut(), player, SkillId::Herbalism, 2);
            award_player_epithet(self.world_mut(), "gullible_junior");
            push_tabloid_hook(
                self.world_mut(),
                "beggar_scam",
                format!("Weeping beggar fleeces buyer for {cost}c with Nine-Yang Foot-Massage Notes!"),
            );
            let mut wm = self.world_mut().resource_mut::<WackyMiniState>();
            wm.beggar_scams_bought = wm.beggar_scams_bought.saturating_add(1);
            format!("SCAM! Paid {cost}c for 'Nine-Yang Foot-Massage Notes' (+Medicine practice, sticky 'Gullible Junior'!).")
        } else if roll <= 95 {
            if let Some(ie) = give_item_to_player(self.world_mut(), player, "inscribed_jade_slip") {
                self.world_mut()
                    .entity_mut(ie)
                    .insert((DisplayName("Upside-Down Toad-Breathing Draft".to_string()), ProperName));
            }
            if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                c.progress = c.progress.saturating_add(12);
                c.heart_demon = c.heart_demon.saturating_add(3).min(120);
            }
            format!("Flawed Draft ({cost}c): 'Upside-Down Toad-Breathing' (+12 Qi progress, +3 Heart Demon, strange burping).")
        } else {
            let scriptures = [
                "phoenix_nirvana_manual",
                "taiyi_sword_manual",
                "qinglong_empyrean_manual",
                "empyrean_canon_manual",
            ];
            let pick = scriptures[(t as usize + roll as usize) % scriptures.len()];
            let _ = give_item_to_player(self.world_mut(), player, pick);
            if t == 3
                && let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player)
            {
                c.progress = c.progress.saturating_add(20);
            }
            award_player_epithet(self.world_mut(), "beggar_alley_fated_one");
            push_tabloid_hook(
                self.world_mut(),
                "beggar_jackpot",
                format!("Alleyway beggar accidentally sells real {pick} for {cost}c!"),
            );
            let mut wm = self.world_mut().resource_mut::<WackyMiniState>();
            wm.beggar_jackpots = wm.beggar_jackpots.saturating_add(1);
            format!("JACKPOT! The grubby parchment peels away to reveal an authentic Heaven-grade {pick}!")
        };
        {
            let mut wm = self.world_mut().resource_mut::<WackyMiniState>();
            wm.beggar_rolls = wm.beggar_rolls.saturating_add(1);
            wm.beggar_last_result = msg.clone();
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Check into a Haunted Roadside Inn featuring 3 wooden-board midnight rules.
    pub fn enter_haunted_roadside_inn(&mut self) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if self.wacky_mini().haunted_inn_active {
            return Err("You are already inside a Haunted Roadside Inn. Obey or break the next rule!".to_string());
        }
        let free = crate::species::species_of(self.world(), player) == crate::species::PlayableSpecies::YinGhost
            || crate::continuity::is_legally_dead_tax_exempt(self.world());
        if !free {
            let paid = self
                .world_mut()
                .get_mut::<Wallet>(player)
                .is_some_and(|mut w| w.pay_copper_value(5));
            if !paid {
                return Err("Need 5c for a candle and a creaky cot at the roadside inn.".to_string());
            }
        }
        let seed = self.seed();
        let survived = self.wacky_mini().haunted_inn_stays_survived;
        let specs = crate::proc_systems::roll_haunted_inn_rules(seed, survived as u64, survived >= 2);
        let rules = specs
            .iter()
            .enumerate()
            .map(|(i, s)| format!("Rule {}: {} ({})", i + 1, s.text, s.reward_hint))
            .collect::<Vec<_>>();
        let fee_note = if free { "free under ghost courtesy" } else { "5c room fee" };
        let msg = format!("Checked into Haunted Roadside Inn ({fee_note}). Read the wooden board: 3 rules before dawn.");
        {
            let mut wm = self.world_mut().resource_mut::<WackyMiniState>();
            wm.haunted_inn_active = true;
            wm.haunted_inn_rules = rules;
            wm.haunted_inn_step = 0;
            wm.haunted_inn_rules_broken = 0;
            wm.haunted_inn_last_log = msg.clone();
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Resolve one midnight rule step inside the Haunted Roadside Inn.
    pub fn haunted_inn_resolve_step(&mut self, obey_rule: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if !self.wacky_mini().haunted_inn_active {
            return Err("Check into a Haunted Roadside Inn first.".to_string());
        }
        if !obey_rule {
            {
                let mut wm = self.world_mut().resource_mut::<WackyMiniState>();
                wm.haunted_inn_active = false;
                wm.haunted_inn_rules_broken = wm.haunted_inn_rules_broken.saturating_add(1);
            }
            adjust_sanity(self.world_mut(), player, -6, "breaking a haunted inn rule");
            award_player_epithet(self.world_mut(), "inn_rule_breaker");
            push_tabloid_hook(
                self.world_mut(),
                "ghost_inn",
                "Guest stares straight at the haunted innkeeper's shadow and triggers a midnight riot!",
            );
            let _ = spawn_local_hostile(
                self.world_mut(),
                player,
                &["diyu_yin_wraith", "moss_jiangshi"],
                "Room-4 Shadow Innkeeper",
                18,
                false,
                Some("spirit_stone"),
            );
            let msg = "You brazenly break the midnight rule! The candle turns jade-green and the Room-4 Shadow Innkeeper lunges from the rafters!".to_string();
            self.world_mut().resource_mut::<WackyMiniState>().haunted_inn_last_log = msg.clone();
            push_log(self.world_mut(), msg.clone());
            return Ok(msg);
        }

        let step = {
            let mut wm = self.world_mut().resource_mut::<WackyMiniState>();
            wm.haunted_inn_step = wm.haunted_inn_step.saturating_add(1);
            wm.haunted_inn_step
        };
        if let Some(mut ps) = self.world_mut().get_mut::<PersonaStats>(player) {
            ps.sanity = ps.sanity.saturating_add(4).min(100);
        }
        crate::cultivation::gain_soul_exp(self.world_mut(), player, 5);
        if step >= 3 {
            if let Some(mut hp) = self.world_mut().get_mut::<Health>(player) {
                hp.current = hp.max;
            }
            if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                q.current = q.max;
            }
            if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                c.heart_demon = c.heart_demon.saturating_sub(8);
            }
            let _ = give_item_to_player(self.world_mut(), player, "soul_cleansing_incense");
            let _ = give_item_to_player(self.world_mut(), player, "mid_spirit_stone");
            award_player_epithet(self.world_mut(), "midnight_rule_keeper");
            let msg = "Dawn breaks safely! You kept all 3 midnight rules: full HP/Qi, -8 Heart Demon, plus rare Yin incense and a mid spirit stone!".to_string();
            let mut wm = self.world_mut().resource_mut::<WackyMiniState>();
            wm.haunted_inn_active = false;
            wm.haunted_inn_stays_survived = wm.haunted_inn_stays_survived.saturating_add(1);
            wm.haunted_inn_last_log = msg.clone();
            push_log(self.world_mut(), msg.clone());
            Ok(msg)
        } else {
            let msg = format!("Rule {step}/3 obeyed cleanly. Footsteps pause outside your door (+4 Sanity, +5 Soul exp).");
            self.world_mut().resource_mut::<WackyMiniState>().haunted_inn_last_log = msg.clone();
            push_log(self.world_mut(), msg.clone());
            Ok(msg)
        }
    }

    /// Buy the latest 2c Jianghu Tabloid Broadsheet (auto-publishes a fresh issue if none yet or >= 7 days old).
    pub fn buy_jianghu_tabloid(&mut self) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let paid = self
            .world_mut()
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.pay_copper_value(2));
        if !paid {
            return Err("Need 2c to buy a fresh Jianghu Tabloid Broadsheet.".to_string());
        }
        let day = self.world().resource::<GameTime>().day() as u32;
        let need_issue = {
            let wm = self.wacky_mini();
            wm.tabloid_issue_num == 0 || day >= wm.tabloid_last_day.saturating_add(7)
        };
        let issue = if need_issue {
            publish_tabloid_issue(self.world_mut(), day)
        } else {
            self.wacky_mini().tabloid_issue_num
        };
        let _ = give_item_to_player(self.world_mut(), player, "jianghu_tabloid");
        practice(self.world_mut(), player, SkillId::SilverTongue, 2);
        {
            let mut tj = self.world_mut().resource_mut::<crate::tianji_scrolls::TianjiState>();
            tj.street_fame = tj.street_fame.saturating_add(2);
        }
        let headline = {
            let mut wm = self.world_mut().resource_mut::<WackyMiniState>();
            wm.tabloids_bought = wm.tabloids_bought.saturating_add(1);
            wm.tabloid_headlines
                .first()
                .map(|s| s.title.clone())
                .unwrap_or_else(|| "Fresh ink and loud rumors".to_string())
        };
        let msg = format!("Bought Jianghu Tabloid Issue #{issue} (2c): '{headline}' (+2 Street Fame).");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Crack a carried `cursed_estate_box` (by `item_sid` or first carried if `0`).
    pub fn crack_estate_mystery_box(&mut self, item_sid: u64) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let box_e = self.find_carried_estate_box(player, item_sid)?;
        crack_estate_box_on_world(self.world_mut(), player, box_e)
    }

    pub fn crack_estate_mystery_box_with_roll(&mut self, item_sid: u64, roll_1_to_100: u8) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let box_e = self.find_carried_estate_box(player, item_sid)?;
        crack_estate_box_with_roll(self.world_mut(), player, box_e, roll_1_to_100)
    }

    fn find_carried_estate_box(&self, player: Entity, item_sid: u64) -> Result<Entity, String> {
        let inv = self
            .world()
            .get::<Inventory>(player)
            .ok_or("You carry no pack.")?;
        inv.items
            .iter()
            .copied()
            .find(|&e| {
                self.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "cursed_estate_box")
                    && (item_sid == 0 || self.world().get::<StableId>(e).is_some_and(|s| s.0 == item_sid))
            })
            .ok_or_else(|| "No sealed bronze estate-sale chest in your pack.".to_string())
    }

    /// Place a 3:1 teahouse bet on the weather 7 days ahead (10..=200c).
    pub fn place_weather_bet(&mut self, weather_id: &str, wager: u64) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if self.wacky_mini().weather_bet.is_some() {
            return Err("You already have an open weather wager with the teahouse bookie.".to_string());
        }
        let target = match weather_id.to_ascii_lowercase().as_str() {
            "clear" => WeatherKind::Clear,
            "rain" | "rainstorm" => WeatherKind::Rainstorm,
            "storm" | "thunder" | "thunderstorm" => WeatherKind::Thunderstorm,
            "blizzard" => WeatherKind::Blizzard,
            "sandstorm" => WeatherKind::Sandstorm,
            "mist" | "spirit_mist" => WeatherKind::SpiritMist,
            _ => return Err(format!("Unknown weather type: {weather_id}")),
        };
        let amt = wager.clamp(10, 200);
        let paid = self
            .world_mut()
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.pay_copper_value(amt));
        if !paid {
            return Err(format!("Need {amt}c to place that weather bet."));
        }
        let day = self.world().resource::<GameTime>().day() as u32;
        let settle_day = day.saturating_add(7);
        let (_fday, forecast) = next_week_weather_forecast(self.world());
        self.world_mut().resource_mut::<WackyMiniState>().weather_bet = Some(WeatherBet {
            target_weather: target,
            wager_copper: amt,
            placed_day: day,
            settle_day,
        });
        let msg = format!(
            "Wagered {amt}c on {} by Day {settle_day} (3:1 payout). Almanac hints: {}.",
            target.label(),
            forecast.label()
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Invoke a Rainstorm Miracle (free with Court Office, otherwise 15 Qi + 1 spirit stone or thunder talisman).
    pub fn summon_cartel_rainstorm(&mut self) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let has_office = self.immortal_state().office.is_some();
        if !has_office {
            let qi_cur = self.world().get::<Qi>(player).map_or(0, |q| q.current);
            if qi_cur < 15 {
                return Err("Need 15 Qi to summon a local rainstorm (or hold a Heavenly Court Office).".to_string());
            }
            let talisman = self.world().get::<Inventory>(player).and_then(|inv| {
                inv.items
                    .iter()
                    .copied()
                    .find(|&e| self.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "thunder_talisman"))
            });
            if let Some(te) = talisman {
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.retain(|&e| e != te);
                }
                if let Ok(ent) = self.world_mut().get_entity_mut(te) {
                    ent.despawn();
                }
            } else {
                let paid_stone = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.spend(crate::components::CurrencyKind::SpiritStone, 1));
                if !paid_stone {
                    return Err("Need 1 low spirit stone or a Sky-Thunder Talisman to conjure rain.".to_string());
                }
            }
            if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                q.current -= 15;
            }
        }
        let day = self.world().resource::<GameTime>().day() as u32;
        {
            let mut wd = self.world_mut().resource_mut::<WorldDepthState>();
            wd.weather_override = Some(WeatherKind::Rainstorm);
            wd.weather_override_until_day = day.saturating_add(3);
        }
        let wet_seed = self.seed() ^ day as u64;
        crate::world_depth::wet_random_outdoor_tiles(self.world_mut(), wet_seed);
        self.world_mut()
            .resource_mut::<WackyMiniState>()
            .umbrella_cartel_active_until_day = day.saturating_add(3);
        let active_bet = self.wacky_mini().weather_bet.clone();
        let bet_note = if active_bet.is_some() {
            {
                let mut wm = self.world_mut().resource_mut::<WackyMiniState>();
                wm.weather_bet = None;
                wm.weather_bets_lost = wm.weather_bets_lost.saturating_add(1);
            }
            let skey = current_settlement_key(self.world());
            if let Some(mut cj) = self.world_mut().get_resource_mut::<CrimeJusticeState>() {
                cj.ledgers.entry(skey).or_default().unmasked_heat_copper += 25;
            }
            " Teahouse bookie spots your unnatural cloud-sealing talisman! Weather bet voided (+25 town heat)!".to_string()
        } else {
            String::new()
        };
        let msg = format!(
            "Rainstorm Miracle unleashed! Heavy downpours soak the bazaar for 3 days: bamboo hats & spirit umbrellas surge to 300% markup!{bet_note}"
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Hawk every carried `bamboo_hat` and `spirit_umbrella` directly to soaked cultivators at 300% markup.
    pub fn hawk_umbrellas_in_storm(&mut self) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if !is_rain_cartel_active(self.world()) {
            return Err("No storm yet! Wait for rain or summon a Rainstorm Miracle before gouging prices.".to_string());
        }
        let rain_items: Vec<(Entity, u64)> = self
            .world()
            .get::<Inventory>(player)
            .map(|inv| {
                inv.items
                    .iter()
                    .copied()
                    .filter_map(|e| {
                        let k = self.world().get::<ItemKind>(e)?.0.as_str();
                        let base = match k {
                            "spirit_umbrella" => 18u64,
                            "bamboo_hat" => 5u64,
                            _ => return None,
                        };
                        Some((e, base))
                    })
                    .collect()
            })
            .unwrap_or_default();
        if rain_items.is_empty() {
            return Err("Buy out bamboo hats or spirit umbrellas from merchants before hawking in the rain.".to_string());
        }
        let count = rain_items.len();
        let mut revenue = 0u64;
        for (ie, base) in rain_items {
            revenue = revenue.saturating_add(base * 3);
            if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                inv.items.retain(|&e| e != ie);
            }
            if let Ok(ent) = self.world_mut().get_entity_mut(ie) {
                ent.despawn();
            }
        }
        if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
            w.receive_copper_value(revenue);
        }
        {
            let mut wm = self.world_mut().resource_mut::<WackyMiniState>();
            wm.umbrella_cartel_profits = wm.umbrella_cartel_profits.saturating_add(revenue);
        }
        award_player_epithet(self.world_mut(), "rainstorm_umbrella_baron");
        push_tabloid_hook(
            self.world_mut(),
            "umbrella_cartel",
            format!("Opportunist hawks {count} umbrella(s)/hat(s) to soaked nobles at 300% markup for {revenue}c!"),
        );
        let msg = format!("Cartel jackpot! Sold {count} rain-gear item(s) to shivering cultivators at 300% markup for +{revenue}c!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Resolve a choice clicked inside an organic in-world encounter popup.
    pub fn resolve_pending_world_event(&mut self, choice_idx: u8) -> Result<String, String> {
        let ev = self
            .world_mut()
            .resource_mut::<WackyMiniState>()
            .pending_event
            .take()
            .ok_or("No active world encounter to resolve.")?;
        let msg = if ev.kind == WorldEventKind::Procedural {
            crate::proc_events::resolve_proc_event(self, &ev, choice_idx)?
        } else {
            self.resolve_legacy_wacky_event(ev.kind, choice_idx)?
        };
        if ev.kind != WorldEventKind::Checkpoint
            && self.world().resource::<WorldDepthState>().pending_checkpoint.is_some()
        {
            let _ = queue_checkpoint_world_event(self.world_mut());
        }
        if let Some(mut pq) = self.world_mut().get_resource_mut::<crate::scene_popups::ScenePopupQueue>() {
            pq.push_toast(msg.clone(), "gold");
        }
        Ok(msg)
    }

    pub(crate) fn resolve_legacy_wacky_event(&mut self, kind: WorldEventKind, choice_idx: u8) -> Result<String, String> {
        let msg = match (kind, choice_idx) {
            (WorldEventKind::OldBeggarScam, 0) => self.buy_old_beggar_manual(1)?,
            (WorldEventKind::OldBeggarScam, 1) => self.buy_old_beggar_manual(2)?,
            (WorldEventKind::OldBeggarScam, 2) => self.buy_old_beggar_manual(3)?,
            (WorldEventKind::OldBeggarScam, _) => "You tuck your sleeve and brush past the weeping old beggar.".to_string(),
            (WorldEventKind::HauntedInnArrival, 0) => {
                let res = self.enter_haunted_roadside_inn()?;
                let _ = trigger_specific_world_event(self.world_mut(), WorldEventKind::HauntedInnStep);
                res
            }
            (WorldEventKind::HauntedInnArrival, _) => "You tighten your cloak and camp under the cold pines outside.".to_string(),
            (WorldEventKind::HauntedInnStep, 0) => {
                let res = self.haunted_inn_resolve_step(true)?;
                if self.wacky_mini().haunted_inn_active {
                    let _ = trigger_specific_world_event(self.world_mut(), WorldEventKind::HauntedInnStep);
                }
                res
            }
            (WorldEventKind::HauntedInnStep, _) => self.haunted_inn_resolve_step(false)?,
            (WorldEventKind::MlmPitch, 0) => self.mlm_buy_starter_kit()?,
            (WorldEventKind::MlmPitch, _) => "You tell the glowing-robed Daoist to pitch his pyramid to a wild boar.".to_string(),
            (WorldEventKind::MlmApproach, 0) => {
                if self.wacky_mini().mlm_heat >= 60 {
                    let mut wm = self.world_mut().resource_mut::<WackyMiniState>();
                    wm.mlm_heat = wm.mlm_heat.saturating_sub(15);
                    wm.mlm_last_log = "Laid low in a teahouse cellar (-15 heat).".to_string();
                    "You stash your jade slips behind a pickled-turnip vat (-15 pyramid heat).".to_string()
                } else {
                    self.mlm_recruit_disciple()?
                }
            }
            (WorldEventKind::MlmApproach, 1) => self.mlm_harvest_now()?,
            (WorldEventKind::MlmApproach, 2) => {
                if self.wacky_mini().mlm_heat >= 60 {
                    self.mlm_recruit_disciple()?
                } else {
                    "You wave the eager novice off until another afternoon.".to_string()
                }
            }
            (WorldEventKind::MlmApproach, _) => "You slip quietly down a side alley before anyone spots your slip.".to_string(),
            (WorldEventKind::TabloidHawker, 0) => self.buy_jianghu_tabloid()?,
            (WorldEventKind::TabloidHawker, _) => "You shoo the cackling newsboy away before he reads aloud.".to_string(),
            (WorldEventKind::WeatherBookie, 0) => self.place_weather_bet("rainstorm", 20)?,
            (WorldEventKind::WeatherBookie, 1) => self.place_weather_bet("thunderstorm", 20)?,
            (WorldEventKind::WeatherBookie, 2) => self.place_weather_bet("clear", 20)?,
            (WorldEventKind::WeatherBookie, _) => "You sip your tea and leave the bookie's almanac untouched.".to_string(),
            (WorldEventKind::UmbrellaFrenzy, 0) => self.hawk_umbrellas_in_storm()?,
            (WorldEventKind::UmbrellaFrenzy, _) => "You keep your dry hats and umbrellas under your own cloak.".to_string(),
            (WorldEventKind::Checkpoint, choice_idx) => {
                let cp_choice = match choice_idx {
                    1 => crate::world_depth::CheckpointChoice::PayBribe,
                    2 => crate::world_depth::CheckpointChoice::FlashRank,
                    3 => crate::world_depth::CheckpointChoice::BreakThrough,
                    _ => crate::world_depth::CheckpointChoice::PassInspection,
                };
                match self.resolve_checkpoint(cp_choice) {
                    Ok(res) => res,
                    Err(err) => {
                        let _ = queue_checkpoint_world_event(self.world_mut());
                        return Err(err);
                    }
                }
            }
            (WorldEventKind::ImperialMemorial, choice_idx) => self.resolve_imperial_memorial(choice_idx)?,
            (WorldEventKind::MainSaga, choice_idx) => crate::main_saga::resolve_saga_world_event(self, choice_idx)?,
            (WorldEventKind::CompanionArc, choice_idx) => crate::main_saga::resolve_companion_world_event(self, choice_idx)?,
            (WorldEventKind::Procedural, _) => "The encounter passes quietly.".to_string(),
        };
        Ok(msg)
    }
}

fn next_event_id(world: &mut World) -> u64 {
    if world.get_resource::<WackyMiniState>().is_none() {
        world.insert_resource(WackyMiniState::default());
    }
    let mut wm = world.resource_mut::<WackyMiniState>();
    wm.next_event_id = wm.next_event_id.saturating_add(1).max(1);
    wm.next_event_id
}

fn count_rain_gear(world: &World, player: Entity) -> u32 {
    world.get::<Inventory>(player).map_or(0, |inv| {
        inv.items
            .iter()
            .filter(|&&e| {
                world
                    .get::<ItemKind>(e)
                    .is_some_and(|k| matches!(k.0.as_str(), "bamboo_hat" | "spirit_umbrella"))
            })
            .count() as u32
    })
}

/// Surface an active `WorldDepthState::pending_checkpoint` as a live `PendingWorldEvent` popup.
/// Pauses `AutoTravel` cleanly and disables unavailable bribe/seal options without softlocking.
pub fn queue_checkpoint_world_event(world: &mut World) -> bool {
    let Some(cp) = world
        .get_resource::<WorldDepthState>()
        .and_then(|wd| wd.pending_checkpoint.clone())
    else {
        return false;
    };
    if world.get_resource::<WackyMiniState>().is_none() {
        world.insert_resource(WackyMiniState::default());
    }
    if world
        .resource::<WackyMiniState>()
        .pending_event
        .is_some()
    {
        return false;
    }
    let player = player_entity(world);
    let copper = player
        .and_then(|p| world.get::<Wallet>(p))
        .map_or(0, Wallet::total_copper_value);
    let has_rank = world
        .get_resource::<crate::mortal_empire::MortalEmpireState>()
        .is_some_and(|e| e.civil_rank as u8 >= 1 || e.military_rank as u8 >= 1);
    let flagged = cp.karma_flagged || cp.bounty_flagged;
    let can_bribe = copper >= cp.bribe_copper;
    let rarity = if cp.karma_flagged && cp.bounty_flagged {
        "crisis"
    } else {
        "uncommon"
    };
    let ev_id = next_event_id(world);
    let inspect_hint = if flagged {
        format!("Flagged! {}c fine (or yamen debt writ)", cp.fine_copper)
    } else {
        "Papers clean, pass peacefully".to_string()
    };
    let mut flags = Vec::new();
    if cp.karma_flagged {
        flags.push("Demonic Karma");
    }
    if cp.bounty_flagged {
        flags.push("Active Bounty");
    }
    if cp.contraband_flagged {
        flags.push("Contraband Suspicion");
    }
    let flag_line = if flags.is_empty() {
        String::new()
    } else {
        format!("\n\nCheckpoint Flags: {}", flags.join(" · "))
    };
    let choices = vec![
        WorldEventChoice {
            label: "Pass Inspection".to_string(),
            hint: inspect_hint,
            accent: !flagged,
            gate_tag: String::new(),
            disabled: false,
        },
        WorldEventChoice {
            label: format!("Pay Bribe ({}c)", cp.bribe_copper),
            hint: "Slip past the gate barrier quietly".to_string(),
            accent: false,
            gate_tag: if can_bribe { String::new() } else { "Need Copper".to_string() },
            disabled: !can_bribe,
        },
        WorldEventChoice {
            label: "Flash Imperial Seal".to_string(),
            hint: "Wave your official rank seal to clear at once".to_string(),
            accent: has_rank,
            gate_tag: if has_rank { String::new() } else { "Imperial Rank".to_string() },
            disabled: !has_rank,
        },
        WorldEventChoice {
            label: "Break Through!".to_string(),
            hint: "Smash the gate barrier (-10 Court Rep)".to_string(),
            accent: false,
            gate_tag: String::new(),
            disabled: false,
        },
    ];
    let mut wm = world.resource_mut::<WackyMiniState>();
    wm.pending_event = Some(PendingWorldEvent {
        id: ev_id,
        kind: WorldEventKind::Checkpoint,
        badge: "Border Customs".to_string(),
        title: format!("Checkpoint Entering {}", cp.province),
        body: format!(
            "Armored border guards drop the timber barrier across the bridge into {}.\n\n\"Halt! {}\"{flag_line}",
            cp.province, cp.reason
        ),
        choices,
        rarity: rarity.to_string(),
        actor_tag: "Imperial Gate Guard".to_string(),
        ..Default::default()
    });
    if let Some(p) = player
        && let Some(mut at) = world.get_mut::<crate::components::AutoTravel>(p)
    {
        at.0 = None;
    }
    true
}

/// Queue a specific organic Part VII encounter popup immediately (never overwrites an open non-step popup).
pub fn trigger_specific_world_event(world: &mut World, kind: WorldEventKind) -> bool {
    if world.get_resource::<WackyMiniState>().is_none() {
        world.insert_resource(WackyMiniState::default());
    }
    if world.resource::<WackyMiniState>().pending_event.is_some() {
        return false;
    }
    let day = world.get_resource::<GameTime>().map_or(1, |t| t.day() as u32);
    let seed = world.get_resource::<WorldSeed>().map_or(19, |s| s.0);
    let ev_id = next_event_id(world);
    let mk = |label: &str, hint: &str, accent: bool| WorldEventChoice {
        label: label.to_string(),
        hint: hint.to_string(),
        accent,
        ..Default::default()
    };

    let (badge, title, body, choices) = match kind {
        WorldEventKind::OldBeggarScam => (
            "Alley Encounter",
            "Toothless Beggar Offers a 'Peerless Manual'".to_string(),
            "A ragged old man with gleaming eyes slides beside you from behind a lantern post and whispers that your bone structure screams Chosen One. He pulls three suspiciously greasy pamphlets from his sleeve.".to_string(),
            vec![
                mk("Buy Grubby Pamphlet (10c)", "80% scam, small miracle chance", true),
                mk("Buy Silk-Bound Scroll (50c)", "Higher bragging rights, same odds", false),
                mk("Buy Dusty Relic (200c)", "Bonus Qi progress if authentic", false),
                mk("Brush past him", "Walk away cleanly", false),
            ],
        ),
        WorldEventKind::HauntedInnArrival => {
            let free = player_entity(world).is_some_and(|p| {
                crate::species::species_of(world, p) == crate::species::PlayableSpecies::YinGhost
                    || crate::continuity::is_legally_dead_tax_exempt(world)
            });
            let offset = (seed.wrapping_add(world.resource::<WackyMiniState>().haunted_inn_stays_survived as u64)
                % HAUNTED_RULES_POOL.len() as u64) as usize;
            let r1 = format!("Rule 1: {}", HAUNTED_RULES_POOL[offset % HAUNTED_RULES_POOL.len()]);
            let r2 = format!("Rule 2: {}", HAUNTED_RULES_POOL[(offset + 1) % HAUNTED_RULES_POOL.len()]);
            let r3 = format!("Rule 3: {}", HAUNTED_RULES_POOL[(offset + 2) % HAUNTED_RULES_POOL.len()]);
            let fee = if free { "Free (ghost courtesy)" } else { "5c room fee" };
            (
                "Roadside Stopover",
                "Lantern-Lit Haunted Roadside Inn".to_string(),
                format!(
                    "Fog coils around a lonely timber inn at the bend in the road. Beside the door hangs a warped wooden board carved with fresh fingernail marks:\n\n{r1}\n{r2}\n{r3}"
                ),
                vec![
                    mk(&format!("Take Room 4 ({fee})"), "Keep all 3 rules for Yin loot & full rest", true),
                    mk("Camp out on the cold road", "Skip the inn safely", false),
                ],
            )
        }
        WorldEventKind::HauntedInnStep => {
            let (step, rules) = {
                let wm = world.resource::<WackyMiniState>();
                (wm.haunted_inn_step, wm.haunted_inn_rules.clone())
            };
            let idx = (step as usize).min(rules.len().saturating_sub(1));
            let active_rule = rules.get(idx).cloned().unwrap_or_else(|| "Keep the lamp lit until sunrise.".to_string());
            let cue = match step {
                0 => "A cold tap-tap-tap echoes twice outside your paper window, followed by a voice mimicking your own.",
                1 => "Footsteps pause right beside Room 4 as your tea cup ripples in widening black rings.",
                _ => "The innkeeper stands motionless beneath a swaying red lantern. His shadow does not match his arms.",
            };
            (
                "Midnight Taboo",
                format!("Haunted Inn: Hour {}/3", step + 1),
                format!("{cue}\n\nWooden board reminder:\n{active_rule}"),
                vec![
                    mk("Obey the Midnight Rule", "+4 Sanity, +5 Soul exp, step toward dawn", true),
                    mk("Break the Rule!", "Summon Room-4 Shadow Innkeeper boss", false),
                ],
            )
        }
        WorldEventKind::MlmPitch => (
            "Street Hustle",
            "Sovereign Ascension Downline Pitch".to_string(),
            "A grinning Daoist in a mirror-slick robe waves a jade slip etched with three glowing arrows pointing upward. 'Why meditate alone when three gullible outer disciples and their cousins can tithe ten percent straight to your dantian?'".to_string(),
            vec![
                mk("Buy Downline Jade Slip (35c)", "Start passive Qi & copper tithes (+12 heat)", true),
                mk("Tell him to scram", "Keep your dignity intact", false),
            ],
        ),
        WorldEventKind::MlmApproach => {
            let (rank, recruits, cousins, heat) = {
                let wm = world.resource::<WackyMiniState>();
                (wm.mlm_rank, wm.mlm_direct_recruits.len(), wm.mlm_downline_cousins, wm.mlm_heat)
            };
            if heat >= 60 {
                (
                    "Pyramid Panic",
                    format!("Law-Enforcement Heat {heat}/80!"),
                    format!("Your panicked cousin whispers from behind a barrel: 'Elders from the Law-Enforcement Hall are asking who sold {recruits} disciples and {cousins} cousins those glowing jade slips!'"),
                    vec![
                        mk("Lay low behind pickle vats", "-15 pyramid heat", true),
                        mk("Harvest one last Qi tithe!", "Immediate payout (+10 heat, bust risk)", false),
                        mk("Recruit one more anyway (10c)", "Triggers bust if heat hits 80", false),
                        mk("Slip away quietly", "Change nothing", false),
                    ],
                )
            } else {
                (
                    "Downline Whisper",
                    format!("Ascension Pyramid Rank {rank}"),
                    format!("An eager outer novice tugs at your sleeve holding a warm teapot: 'Senior, I heard your downline has {recruits} recruits and {cousins} cousins already. Can I get in on the ground floor?' (Heat {heat}/80)"),
                    vec![
                        mk("Pitch them over tea (10c)", "+1 recruit, +1 cousin, +16 heat", true),
                        mk("Harvest quick Qi tithe", "Collect dividend now (+10 heat)", false),
                        mk("Wave them off", "Wait for another day", false),
                    ],
                )
            }
        }
        WorldEventKind::TabloidHawker => {
            if world.resource::<WackyMiniState>().tabloid_issue_num == 0
                || day >= world.resource::<WackyMiniState>().tabloid_last_day.saturating_add(7)
            {
                let _ = publish_tabloid_issue(world, day.max(1));
            }
            let (issue, preview) = {
                let wm = world.resource::<WackyMiniState>();
                let p = wm
                    .tabloid_headlines
                    .first()
                    .map(|s| format!("{}: {}\n\"{}\"", s.title, s.body, s.rival_comment))
                    .unwrap_or_else(|| "Fresh scandals, warped woodblock cartoons, and venomous rival quotes!".to_string());
                (wm.tabloid_issue_num, p)
            };
            world.resource_mut::<WackyMiniState>().last_tabloid_hawked_issue = issue;
            (
                "Teahouse Gossip",
                format!("Extra! Jianghu Tabloid Issue #{issue}"),
                format!("An ink-stained newsboy leaps onto a crate waving damp broadsheets:\n\n{preview}"),
                vec![
                    mk("Buy Fresh Broadsheet (2c)", "+2 Street Fame & Silver Tongue", true),
                    mk("Shoo the brat away", "Skip this issue", false),
                ],
            )
        }
        WorldEventKind::WeatherBookie => {
            let (fday, forecast) = next_week_weather_forecast(world);
            (
                "Teahouse Odds",
                "Almanac Weather Bookie".to_string(),
                format!("A squinting tea-shop bookie slides an abacus across the bamboo table. 'Care to wager 20 copper at 3:1 odds on what the skies do around Day {fday}? The farmer's almanac hints at: {}.'", forecast.label()),
                vec![
                    mk("Bet 20c on Rainstorm (3:1)", "Pays 60c if natural skies match", true),
                    mk("Bet 20c on Thunderstorm (3:1)", "Pays 60c if natural skies match", false),
                    mk("Bet 20c on Clear Skies (3:1)", "Pays 60c if natural skies match", false),
                    mk("Decline", "Keep your copper", false),
                ],
            )
        }
        WorldEventKind::UmbrellaFrenzy => {
            let cnt = player_entity(world).map_or(0, |p| count_rain_gear(world, p));
            (
                "Storm Surge",
                "Soaked Cultivators Beg for Rain Gear!".to_string(),
                format!("Sheets of rain pound the flagstones! Three drenched young masters spot the {cnt} bamboo hat(s)/spirit umbrella(s) strapped to your pack and frantically wave handfuls of copper at triple price!"),
                vec![
                    mk(&format!("Sell all {cnt} at 300% markup!"), "Huge profit + Umbrella Baron epithet", true),
                    mk("Keep your rain gear", "Stay dry instead", false),
                ],
            )
        }
        WorldEventKind::Checkpoint => {
            return queue_checkpoint_world_event(world);
        }
        WorldEventKind::ImperialMemorial => {
            return crate::mortal_empire::trigger_imperial_memorial(world, true);
        }
        WorldEventKind::MainSaga | WorldEventKind::CompanionArc => {
            return false;
        }
        WorldEventKind::Procedural => {
            return crate::proc_events::maybe_trigger_proc_event(
                world,
                crate::proc_events::EventTriggerContext::RoadTravel,
            );
        }
    };

    let mut wm = world.resource_mut::<WackyMiniState>();
    wm.pending_event = Some(PendingWorldEvent {
        id: ev_id,
        kind,
        badge: badge.to_string(),
        title,
        body,
        choices,
        ..Default::default()
    });
    if !matches!(kind, WorldEventKind::HauntedInnStep) {
        wm.last_organic_event_day = day.max(1);
        wm.organic_event_steps = 0;
    }
    true
}

/// Naturally roll and queue a contextual Part VII encounter while playing (never spams).
pub fn maybe_trigger_organic_world_event(world: &mut World, ctx: OrganicEventContext) -> bool {
    if world.get_resource::<WackyMiniState>().is_none() {
        world.insert_resource(WackyMiniState::default());
    }
    if world.resource::<WackyMiniState>().pending_event.is_some() {
        return false;
    }
    if world
        .get_resource::<crate::continuity::DiyuContinuityState>()
        .is_some_and(|d| d.in_diyu_trial)
        || world
            .iter_entities()
            .any(|er| er.contains::<crate::sect::CommanderCursor>())
        || world
            .get_resource::<crate::tutorial::TutorialState>()
            .is_some_and(|t| t.active && !t.completed && t.chapter > 0 && t.chapter <= 15)
    {
        return false;
    }
    let Some(player) = player_entity(world) else {
        return false;
    };
    let Some(ppos) = world.get::<GridPos>(player).copied() else {
        return false;
    };
    let in_danger = world.iter_entities().any(|er| {
        er.id() != player
            && er.get::<Dead>().is_none()
            && er.contains::<HostileAi>()
            && er.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 6)
    });
    if in_danger {
        return false;
    }
    // Delegate to the Batch E procedural storylet engine (also covers Part VII legacy hustles!).
    let pctx = crate::proc_events::EventTriggerContext::from_legacy(ctx);
    let asc = world
        .get_resource::<crate::immortal::ImmortalState>()
        .is_some_and(|im| im.ascended && im.current_world != "mortal_jianghu");
    if asc && matches!(ctx, OrganicEventContext::RoadTravel | OrganicEventContext::SettlementStroll)
        && crate::proc_events::maybe_trigger_proc_event(world, crate::proc_events::EventTriggerContext::UpperContinentsHeaven)
    {
        return true;
    }
    crate::proc_events::maybe_trigger_proc_event(world, pctx)
}

#[allow(dead_code)]
fn legacy_trigger_unused(world: &mut World, ctx: OrganicEventContext) -> bool {
    let Some(player) = player_entity(world) else {
        return false;
    };

    let day = world.get_resource::<GameTime>().map_or(1, |t| t.day() as u32);
    let seed = world.get_resource::<WorldSeed>().map_or(23, |s| s.0);
    let (steps, last_day, mlm_active, unread_tabloid, has_bet) = {
        let mut wm = world.resource_mut::<WackyMiniState>();
        wm.organic_event_steps = wm.organic_event_steps.saturating_add(1);
        let unread = wm.tabloid_issue_num > wm.last_tabloid_hawked_issue;
        (
            wm.organic_event_steps,
            wm.last_organic_event_day,
            wm.mlm_active,
            unread,
            wm.weather_bet.is_some(),
        )
    };

    match ctx {
        OrganicEventContext::TeahouseVisit => {
            if day <= last_day && last_day > 0 {
                return false;
            }
            let kind = if unread_tabloid {
                WorldEventKind::TabloidHawker
            } else if !has_bet {
                WorldEventKind::WeatherBookie
            } else {
                WorldEventKind::OldBeggarScam
            };
            trigger_specific_world_event(world, kind)
        }
        OrganicEventContext::RoadTravel | OrganicEventContext::SettlementStroll => {
            let cooldown_ok = steps >= 20 && (day > last_day || (last_day == 0 && steps >= 25));
            if !cooldown_ok {
                return false;
            }
            let mut rng = SimRng::derive(
                seed ^ (day as u64 * 0x9E37_79B9) ^ (steps as u64 * 0xBF58_476D),
                streams::WORLD_SIM + 777,
            );
            if !rng.chance(28) {
                return false;
            }
            let weather = active_weather_for_player(world);
            let is_night = world
                .get_resource::<GameTime>()
                .is_some_and(|t| t.time_of_day() == crate::systems::TimeOfDay::Night);
            let kind = match ctx {
                OrganicEventContext::RoadTravel => {
                    if is_night || matches!(weather, WeatherKind::Rainstorm | WeatherKind::Blizzard | WeatherKind::Thunderstorm) {
                        WorldEventKind::HauntedInnArrival
                    } else if unread_tabloid {
                        WorldEventKind::TabloidHawker
                    } else if rng.chance(50) {
                        WorldEventKind::HauntedInnArrival
                    } else {
                        WorldEventKind::OldBeggarScam
                    }
                }
                OrganicEventContext::SettlementStroll => {
                    let rain_gear = count_rain_gear(world, player);
                    if matches!(weather, WeatherKind::Rainstorm | WeatherKind::Thunderstorm) && rain_gear > 0 {
                        WorldEventKind::UmbrellaFrenzy
                    } else if unread_tabloid {
                        WorldEventKind::TabloidHawker
                    } else if mlm_active {
                        WorldEventKind::MlmApproach
                    } else {
                        match rng.range_inclusive(1, 3) {
                            1 => WorldEventKind::OldBeggarScam,
                            2 => WorldEventKind::MlmPitch,
                            _ => if !has_bet { WorldEventKind::WeatherBookie } else { WorldEventKind::OldBeggarScam },
                        }
                    }
                }
                OrganicEventContext::TeahouseVisit => WorldEventKind::TabloidHawker,
            };
            trigger_specific_world_event(world, kind)
        }
    }
}
