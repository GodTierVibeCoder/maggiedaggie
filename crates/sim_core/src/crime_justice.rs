//! Phase 4 (`v0.5.30`): 5-Part Jianghu Crime, 4-Stage Settlement Alarms,
//! Sabotagable Gongs, 4 Constable Tiers, Arrest Confrontations, Black-Market Fencing
//! & `E4` Counterfeit Relics.
//!
//! All randomness is derived deterministically from [`SimRng`] using isolated streams
//! (`streams::COMMERCE + 401..=409`, `streams::SPAWNING + 944`) and ordered `BTreeMap`/`BTreeSet`.

use crate::components::*;
use crate::content::ContentRegistry;
use crate::cultivation::WeatherKind;
use crate::furniture::{FurnitureAction, spawn_furniture};
use crate::grid::{GridPos, Tile};
use crate::items::{display_name, item_def, spawn_standard_item};
use crate::overworld_map::{RovingKind, RovingParty};
use crate::persona_stats::PersonaStats;
use crate::quests::{QuestEntry, QuestLog, QuestObjectiveKind, QuestStatus, QuestStream};
use crate::rng::{SimRng, streams};
use crate::save::ReplayCommand;
use crate::scene_popups::ScenePopupQueue;
use crate::sim::Simulation;
use crate::skills::{SkillId, effective_skill_power, practice, skill_level};
use crate::social::{add_reputation, remember};
use crate::storage_stacking::seed_elder_storage_ring_guaranteed;
use crate::systems::{GameTime, TICKS_PER_DAY, TimeOfDay, capitalize, label, push_log};
use crate::tianji_scrolls::TianjiState;
use crate::world_history::ItemHistory;
use crate::world_sim::WorldState;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

// ---------------------------------------------------------------------------
// Alert Ladder, Arrest Choices & Data Structures
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertLevel {
    #[default]
    Calm = 0,
    Suspicious = 1,
    GongAlarm = 2,
    MartialLockdown = 3,
}

impl AlertLevel {
    pub fn code(self) -> u8 {
        self as u8
    }

    pub fn from_code(c: u8) -> Self {
        match c {
            0 => Self::Calm,
            1 => Self::Suspicious,
            2 => Self::GongAlarm,
            _ => Self::MartialLockdown,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Calm => "Calm",
            Self::Suspicious => "Suspicious",
            Self::GongAlarm => "Gong Alarm",
            Self::MartialLockdown => "Martial Lockdown",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::Calm => "",
            Self::Suspicious => "?",
            Self::GongAlarm => "!",
            Self::MartialLockdown => "!!",
        }
    }

    pub fn default_cooldown(self) -> u32 {
        match self {
            Self::Calm => 0,
            Self::Suspicious => 60,
            Self::GongAlarm => 140,
            Self::MartialLockdown => 260,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArrestChoice {
    PayFineAndForfeit,
    AttemptBribe,
    SurrenderToBrig,
    ResistArrest,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SettlementCrimeLedger {
    pub faction: String,
    pub alert: AlertLevel,
    pub cooldown_ticks: u32,
    pub last_crime_pos: Option<GridPos>,
    pub unmasked_heat_copper: u64,
    pub masked_heat_copper: u64,
    pub charges: Vec<String>,
    pub shutters_locked: bool,
    pub reinforcements_spawned_tier: u8,
    pub bounty_posted: bool,
}

impl SettlementCrimeLedger {
    pub fn active_heat(&self, mask_active: bool) -> u64 {
        if mask_active {
            self.masked_heat_copper
        } else {
            self.unmasked_heat_copper
        }
    }

    pub fn add_charge(&mut self, charge: impl Into<String>) {
        let s = charge.into();
        if !self.charges.iter().any(|c| c == &s) {
            self.charges.push(s);
            if self.charges.len() > 6 {
                self.charges.remove(0);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PendingArrestConfrontation {
    pub guard_sid: u64,
    pub guard_name: String,
    pub guard_tier: u8,
    pub faction: String,
    pub settlement_key: String,
    pub charges: Vec<String>,
    pub bounty_copper: u64,
    pub fine_copper: u64,
    pub bribe_copper: u64,
    pub bribe_chance_pct: u32,
    pub stolen_count: usize,
    pub sentence_days: u8,
    pub compass_pierced_mask: bool,
}

impl Default for PendingArrestConfrontation {
    fn default() -> Self {
        Self {
            guard_sid: 0,
            guard_name: "Constable".to_string(),
            guard_tier: 1,
            faction: "villagers".to_string(),
            settlement_key: "local".to_string(),
            charges: Vec::new(),
            bounty_copper: 0,
            fine_copper: 30,
            bribe_copper: 20,
            bribe_chance_pct: 50,
            stolen_count: 0,
            sentence_days: 2,
            compass_pierced_mask: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ActiveBrigSentence {
    pub settlement_key: String,
    pub faction: String,
    pub remaining_days: u8,
    pub chest_pos: GridPos,
    pub forfeited_stolen_sids: BTreeSet<u64>,
    #[serde(default)]
    pub cellmate_sid: Option<u64>,
    #[serde(default)]
    pub cellmate_name: String,
    #[serde(default)]
    pub cellmate_freed: bool,
}

impl Default for ActiveBrigSentence {
    fn default() -> Self {
        Self {
            settlement_key: String::new(),
            faction: String::new(),
            remaining_days: 2,
            chest_pos: GridPos::new(1, 1),
            forfeited_stolen_sids: BTreeSet::new(),
            cellmate_sid: None,
            cellmate_name: String::new(),
            cellmate_freed: false,
        }
    }
}

#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CrimeJusticeState {
    pub ledgers: BTreeMap<String, SettlementCrimeLedger>,
    pub muffled_gongs: BTreeMap<u64, u64>,
    pub seeded_pockets: BTreeSet<u64>,
    pub guard_ability_cd: BTreeMap<u64, u64>,
    pub snared_until_tick: u64,
    pub resist_cooldown_until_tick: u64,
    pub pending_arrest: Option<PendingArrestConfrontation>,
    pub active_sentence: Option<ActiveBrigSentence>,
    pub pending_capture_guard: Option<u64>,
    #[serde(default)]
    pub framed_arrests: u32,
    #[serde(default)]
    pub stench_hesitate_until: u64,
    /// Tracks active UI request triggered from context menus (e.g. "pocket:<sid>").
    #[serde(skip)]
    pub pending_ui_request: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PocketEntryView {
    /// `0` = Coin Pouch, otherwise item `StableId`.
    pub item_sid: u64,
    pub name: String,
    pub category: String,
    pub weight: f32,
    pub est_value: u64,
    pub chance_pct: u32,
    pub container_count: usize,
    pub is_key_or_token: bool,
    pub is_ring: bool,
    pub is_coin: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PocketCasingView {
    pub npc_sid: u64,
    pub npc_name: String,
    pub realm_name: String,
    pub vigilance_lv: u16,
    pub can_reach: bool,
    pub factors: Vec<String>,
    pub entries: Vec<PocketEntryView>,
    pub alert_level: AlertLevel,
    pub alert_label: String,
}

// ---------------------------------------------------------------------------
// Classification & Helper Predicates
// ---------------------------------------------------------------------------

/// `1..=4` constable/enforcer tier for law-enforcement creatures (`0` if not a guard).
pub fn constable_tier_of(kind: &str) -> u8 {
    match kind {
        "militia_watchman" => 1,
        "iron_badge_constable" => 2,
        "six_doors_catcher" | "imperial_guard" => 3,
        "law_enforcement_elder" | "censorate_inquisitor" | "heavenly_enforcer" => 4,
        _ => 0,
    }
}

pub fn constable_tier_label(tier: u8) -> &'static str {
    match tier {
        1 => "Tier 1 · Militia Watchman",
        2 => "Tier 2 · Iron-Badge Constable",
        3 => "Tier 3 · Golden-Seal Six-Doors Catcher",
        4 => "Tier 4 · Law-Enforcement Elder",
        _ => "Citizen",
    }
}

pub fn is_alarm_gong_def(def_id: &str) -> bool {
    matches!(def_id, "town_alarm_gong" | "sect_bell_tower")
}

pub fn is_stele_rubbing_source(def_id: &str) -> bool {
    matches!(
        def_id,
        "sword_scar_stele" | "sect_task_stele" | "jasper_heart_mirror" | "ancestral_altar"
    )
}

/// Whether `vendor` belongs to the underworld/black market and will trade `[Stolen]` items
/// or launder their provenance.
pub fn is_underworld_fence(world: &World, vendor: Entity) -> bool {
    let kind = world.get::<CreatureKind>(vendor).map(|k| k.0.as_str()).unwrap_or("");
    let fac = world.get::<Faction>(vendor).map(|f| f.0.as_str()).unwrap_or("");
    matches!(kind, "shadow_broker" | "vagrant_beggar_elder" | "beggar_disciple")
        || matches!(
            fac,
            "black_wind_bandits" | "bandits" | "blood_saber_cult" | "beggars_sect"
        )
}

pub fn current_settlement_key(world: &World) -> String {
    if let Some(ws) = world.get_resource::<WorldState>()
        && !ws.sites.is_empty()
        && !ws.in_overworld_map
        && ws.overworld_pos.is_none()
    {
        return format!("site:{}", ws.current_site);
    }
    let zone = world
        .get_resource::<crate::sim::ZoneName>()
        .map_or("local", |z| z.0.as_str());
    format!("zone:{zone}")
}

pub fn current_settlement_faction(world: &World) -> String {
    if let Some(ws) = world.get_resource::<WorldState>()
        && !ws.in_overworld_map
        && ws.overworld_pos.is_none()
        && let Some(site) = ws.sites.iter().find(|s| s.id == ws.current_site)
        && !site.faction.is_empty()
    {
        return site.faction.clone();
    }
    "emerald_market".to_string()
}

pub fn is_gong_muffled(world: &World, gong_sid: u64) -> bool {
    let now = world.resource::<GameTime>().ticks;
    world
        .get_resource::<CrimeJusticeState>()
        .and_then(|cj| cj.muffled_gongs.get(&gong_sid).copied())
        .is_some_and(|until| until > now)
}

pub fn is_player_snared(world: &World, actor: Entity) -> bool {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return false;
    }
    let now = world.resource::<GameTime>().ticks;
    world
        .get_resource::<CrimeJusticeState>()
        .is_some_and(|cj| cj.snared_until_tick > now)
}

pub fn player_has_item_kind(world: &World, player: Entity, item_id: &str) -> bool {
    world.get::<Inventory>(player).is_some_and(|inv| {
        inv.items
            .iter()
            .any(|&e| world.get::<ItemKind>(e).is_some_and(|k| k.0 == item_id))
    })
}

pub fn active_alert_level(world: &World) -> AlertLevel {
    let key = current_settlement_key(world);
    world
        .get_resource::<CrimeJusticeState>()
        .and_then(|cj| cj.ledgers.get(&key))
        .map_or(AlertLevel::Calm, |l| l.alert)
}

pub fn active_local_heat(world: &World) -> u64 {
    let key = current_settlement_key(world);
    let mask = world
        .get_resource::<TianjiState>()
        .is_some_and(|t| t.mask_active);
    world
        .get_resource::<CrimeJusticeState>()
        .and_then(|cj| cj.ledgers.get(&key))
        .map_or(0, |l| l.active_heat(mask))
}

pub fn shutters_locked_here(world: &World) -> bool {
    let key = current_settlement_key(world);
    world
        .get_resource::<CrimeJusticeState>()
        .and_then(|cj| cj.ledgers.get(&key))
        .is_some_and(|l| l.shutters_locked)
}

pub fn active_disguise_is_cheap(world: &World, player: Entity) -> bool {
    let has_thousand_faces = world.get::<Body>(player).is_some_and(|b| {
        b.equipped()
            .any(|e| world.get::<ItemKind>(e).is_some_and(|k| k.0 == "thousand_faces_mask"))
    }) || player_has_item_kind(world, player, "thousand_faces_mask");
    !has_thousand_faces
}

pub fn player_wears_mask_or_veil(world: &World, player: Entity) -> bool {
    let tianji_mask = world
        .get_resource::<TianjiState>()
        .is_some_and(|t| t.mask_active);
    let worn_mask = world.get::<Body>(player).is_some_and(|b| {
        b.equipped().any(|e| {
            world.get::<ItemKind>(e).is_some_and(|k| {
                matches!(
                    k.0.as_str(),
                    "silk_face_veil" | "porcelain_fox_mask" | "thousand_faces_mask"
                )
            })
        })
    });
    tianji_mask || worn_mask
}

/// Read-only list of stolen items carried by `player` (`(entity, sid, origin_faction)`).
pub fn carried_stolen_items(world: &World, player: Entity) -> Vec<(Entity, u64, String)> {
    let Some(inv) = world.get::<Inventory>(player) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for &e in &inv.items {
        if let (Some(sid), Some(inst)) = (world.get::<StableId>(e), world.get::<ItemInstance>(e))
            && let Some(fac) = inst.stolen_from.as_deref()
        {
            out.push((e, sid.0, fac.to_string()));
        }
    }
    out
}

/// Buyer appraisal DC for catching counterfeit `ItemHistory` antiques.
pub fn scholar_appraisal_dc(world: &World, buyer: Entity) -> i32 {
    let kind = world.get::<CreatureKind>(buyer).map(|k| k.0.as_str()).unwrap_or("");
    match kind {
        "sect_elder" | "monastic_abbot" | "censorate_inquisitor" | "law_enforcement_elder" => 32,
        "shadow_broker" => 30,
        "blacksmith" | "herbalist" | "physician" | "village_elder" => 22,
        _ => 14,
    }
}

/// Compute laundering fee to scrub `[Stolen]` origin tags from `item`.
pub fn launder_fee_copper(world: &World, item: Entity) -> u64 {
    let base = item_def(world, item).map_or(20, |d| d.value as u64);
    let in_beggars = world
        .get_resource::<crate::sect_politics::SectPoliticsState>()
        .and_then(|s| s.enrolled_faction.as_deref())
        .is_some_and(|f| f == "beggars_sect");
    let pct = if in_beggars { 12u64 } else { 25u64 };
    (base * pct).div_ceil(100).max(10)
}

fn find_entity_by_sid(world: &World, sid: u64) -> Option<Entity> {
    world
        .iter_entities()
        .find_map(|er| er.get::<StableId>().is_some_and(|s| s.0 == sid).then_some(er.id()))
}

fn has_unmuffled_gong_on_floor(world: &World) -> (bool, bool) {
    let mut found_any = false;
    let mut found_unmuffled = false;
    for er in world.iter_entities() {
        if let (Some(pf), Some(sid)) = (er.get::<PlacedFurniture>(), er.get::<StableId>())
            && is_alarm_gong_def(&pf.def_id)
        {
            found_any = true;
            if !is_gong_muffled(world, sid.0) {
                found_unmuffled = true;
            }
        }
    }
    (found_any, found_unmuffled)
}

fn lock_or_unlock_faction_shutters(world: &mut World, faction: &str, lock: bool) -> usize {
    let reg = world.resource::<ContentRegistry>().clone();
    let targets: Vec<Entity> = world
        .iter_entities()
        .filter(|er| {
            er.get::<PlacedFurniture>().is_some_and(|pf| {
                pf.owner_faction.as_deref() == Some(faction)
                    && reg
                        .furniture
                        .get(&pf.def_id)
                        .is_some_and(|d| d.category == crate::content::FurnitureCategory::Door)
            })
        })
        .map(|er| er.id())
        .collect();
    let mut changed = 0usize;
    for e in targets {
        if let Some(mut pf) = world.get_mut::<PlacedFurniture>(e) {
            if lock && !pf.locked {
                pf.closed = true;
                pf.locked = true;
                changed += 1;
            } else if !lock && pf.locked {
                pf.locked = false;
                changed += 1;
            }
        }
        if lock {
            let closed_sprite = world
                .get::<PlacedFurniture>(e)
                .and_then(|pf| reg.furniture.get(&pf.def_id))
                .map_or_else(|| "furn_door".to_string(), |d| d.sprite.clone());
            if let Some(mut app) = world.get_mut::<Appearance>(e) {
                app.sprite = Some(closed_sprite);
            }
            if let Ok(mut em) = world.get_entity_mut(e) {
                em.insert(BlocksMovement);
            }
        }
    }
    if changed > 0 {
        crate::systems::invalidate_all_viewsheds(world);
    }
    changed
}

fn calm_local_guards(world: &mut World, faction: &str) {
    let guards: Vec<Entity> = world
        .iter_entities()
        .filter(|er| {
            er.get::<Dead>().is_none()
                && er.get::<HostileAi>().is_some()
                && (er.get::<Faction>().is_some_and(|f| f.0 == faction)
                    || er.get::<CreatureKind>().is_some_and(|k| constable_tier_of(&k.0) > 0))
        })
        .map(|er| er.id())
        .collect();
    for g in guards {
        if let Ok(mut em) = world.get_entity_mut(g) {
            em.remove::<HostileAi>();
            em.insert(NeutralAi);
        }
    }
}

fn turn_local_guards_hostile(world: &mut World, faction: &str, origin: GridPos, radius: i32) {
    let guards: Vec<Entity> = world
        .iter_entities()
        .filter(|er| {
            er.get::<Dead>().is_none()
                && er.get::<NeutralAi>().is_some()
                && er.get::<GridPos>().is_some_and(|p| p.chebyshev(origin) <= radius)
                && (er.get::<Faction>().is_some_and(|f| f.0 == faction)
                    || er.get::<CreatureKind>().is_some_and(|k| constable_tier_of(&k.0) > 0))
        })
        .map(|er| er.id())
        .collect();
    for g in guards {
        if let Ok(mut em) = world.get_entity_mut(g) {
            em.remove::<NeutralAi>();
            em.insert((HostileAi, AuraStance::Unleashed));
        }
    }
}

// ---------------------------------------------------------------------------
// Settlement Alarm Gong & 4-Tier Constable Spawning
// ---------------------------------------------------------------------------

/// Place a sabotagable alarm gong/bell and baseline settlement guards using an isolated RNG stream
/// so existing mapgen, chest, and resource-node determinism stays intact.
pub fn populate_settlement_law_and_gongs(
    sim: &mut Simulation,
    owner_faction: Option<&str>,
    floor: u8,
) {
    if floor != 0 {
        return;
    }
    let active_biome = sim.world().resource::<crate::sim::ActiveBiome>().0.clone();
    let is_sect = active_biome.contains("sect")
        || active_biome.contains("stronghold")
        || active_biome.contains("monastery");
    let is_settlement = is_sect
        || matches!(
            active_biome.as_str(),
            "river_village" | "market_town" | "jade_imperial_capital"
        );
    if !is_settlement {
        return;
    }

    let seed = sim.seed();
    let (w, h) = (sim.tile_map().width(), sim.tile_map().height());
    let mut rng = SimRng::derive(
        seed ^ ((w as u64) << 12) ^ ((h as u64) << 4),
        streams::SPAWNING + 944,
    );

    let default_fac = owner_faction.unwrap_or(if is_sect {
        "azure_cloud_sect"
    } else if active_biome == "jade_imperial_capital" {
        "mortal_imperial_court"
    } else if active_biome == "market_town" {
        "emerald_market"
    } else {
        "villagers"
    });

    // 1. Place physical sabotagable town_alarm_gong or sect_bell_tower near plaza/center.
    let gong_id = if is_sect { "sect_bell_tower" } else { "town_alarm_gong" };
    if sim.content().furniture.contains_key(gong_id) {
        let already = sim
            .world()
            .iter_entities()
            .any(|e| e.get::<PlacedFurniture>().is_some_and(|pf| is_alarm_gong_def(&pf.def_id)));
        if !already {
            let anchor = sim
                .tile_map()
                .find(Tile::StairsDown)
                .unwrap_or_else(|| GridPos::new(w / 2, h / 2));
            let mut chosen = None;
            for r in 2..=12i32 {
                for dy in -r..=r {
                    for dx in -r..=r {
                        let p = GridPos::new(anchor.x + dx, anchor.y + dy);
                        if !sim.tile_map().in_bounds(p) || !sim.tile_map().is_walkable(p) {
                            continue;
                        }
                        if matches!(
                            sim.tile_map().get(p),
                            Tile::StairsDown | Tile::StairsUp | Tile::HotSpring
                        ) {
                            continue;
                        }
                        let blocked = sim.world().iter_entities().any(|e| {
                            e.get::<GridPos>() == Some(&p)
                                && (e.get::<PlacedFurniture>().is_some()
                                    || e.get::<BlocksMovement>().is_some())
                        });
                        if !blocked {
                            chosen = Some(p);
                            break;
                        }
                    }
                    if chosen.is_some() {
                        break;
                    }
                }
                if chosen.is_some() {
                    break;
                }
            }
            if let Some(gp) = chosen {
                let mat = if is_sect { "spirit_jade" } else { "bronze" };
                if let Some(ge) =
                    spawn_furniture(sim.world_mut(), gong_id, Some(mat), gp, Some(default_fac), false, None)
                    && let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(ge)
                {
                    dn.0 = if is_sect {
                        "Spirit-Jade Law Bell [Muffle / Ring]".to_string()
                    } else {
                        "Bronze Town Alarm Gong [Muffle / Ring]".to_string()
                    };
                }
            }
        }
    }

    // 2. Spawn baseline law-enforcement patrol tiers.
    let spawn_list: &[&str] = match active_biome.as_str() {
        "river_village" => &["militia_watchman"],
        "market_town" => {
            if rng.chance(55) {
                &["militia_watchman", "iron_badge_constable", "six_doors_catcher"]
            } else {
                &["militia_watchman", "iron_badge_constable"]
            }
        }
        "jade_imperial_capital" => &["six_doors_catcher", "iron_badge_constable"],
        _ if is_sect => &["iron_badge_constable", "law_enforcement_elder"],
        _ => &[],
    };

    let anchor = sim
        .tile_map()
        .find(Tile::StairsDown)
        .unwrap_or_else(|| GridPos::new(w / 2, h / 2));
    for (idx, cid) in spawn_list.iter().enumerate() {
        if !sim.content().creatures.contains_key(*cid) {
            continue;
        }
        let target = GridPos::new(
            (anchor.x + ((idx as i32) * 3 - 2)).clamp(2, (w - 3).max(2)),
            (anchor.y + 3 + (idx as i32 % 2)).clamp(2, (h - 3).max(2)),
        );
        let Some(pos) = sim.nearest_free_cell_except(target, &[]) else {
            continue;
        };
        if let Ok(ge) = sim.spawn_creature_with_rng(cid, pos, false, Some(&mut rng)) {
            let mut em = sim.world_mut().entity_mut(ge);
            em.remove::<HostileAi>();
            em.insert((NeutralAi, Home(pos), Faction(default_fac.to_string())));
        }
    }
}

// ---------------------------------------------------------------------------
// Witnessed Crime, 4-Stage Alarm Escalation & Reinforcements
// ---------------------------------------------------------------------------

pub fn report_witnessed_crime(
    sim: &mut Simulation,
    faction: &str,
    crime_pos: GridPos,
    charge: &str,
    heat_add: u64,
    severity: u8,
) -> String {
    let key = current_settlement_key(sim.world());
    let mask_active = sim
        .world()
        .get_resource::<TianjiState>()
        .is_some_and(|t| t.mask_active);
    let (has_any_gong, has_unmuffled) = has_unmuffled_gong_on_floor(sim.world());
    let gongs_all_muffled = has_any_gong && !has_unmuffled;

    let mut desired = AlertLevel::from_code(severity.clamp(1, 3));
    if gongs_all_muffled && severity < 3 {
        desired = AlertLevel::Suspicious;
    }

    let (new_alert, spawn_tier, post_bounty, total_heat) = {
        let heat_red = crate::main_saga::signature_companion_heat_reduction_pct(sim.world());
        let eff_heat_add = if heat_red > 0 {
            heat_add.saturating_mul(100u64.saturating_sub(heat_red)) / 100
        } else {
            heat_add
        };
        let mut cj = sim.world_mut().resource_mut::<CrimeJusticeState>();
        let ledger = cj.ledgers.entry(key.clone()).or_insert_with(|| SettlementCrimeLedger {
            faction: faction.to_string(),
            ..Default::default()
        });
        ledger.faction = faction.to_string();
        if mask_active {
            ledger.masked_heat_copper = ledger.masked_heat_copper.saturating_add(eff_heat_add);
        } else {
            ledger.unmasked_heat_copper = ledger.unmasked_heat_copper.saturating_add(eff_heat_add);
        }
        ledger.add_charge(charge);
        ledger.last_crime_pos = Some(crime_pos);
        if desired > ledger.alert {
            ledger.alert = desired;
        }
        if ledger.alert.code() >= 2 && ledger.unmasked_heat_copper + ledger.masked_heat_copper >= 140 {
            ledger.alert = AlertLevel::MartialLockdown;
        }
        ledger.cooldown_ticks = ledger.alert.default_cooldown();
        let need_spawn = ledger.alert.code() > ledger.reinforcements_spawned_tier
            && ledger.alert.code() >= 2;
        if need_spawn {
            ledger.reinforcements_spawned_tier = ledger.alert.code();
        }
        let need_bounty = (ledger.alert == AlertLevel::MartialLockdown || (!mask_active && ledger.unmasked_heat_copper >= 100))
            && !ledger.bounty_posted;
        if need_bounty {
            ledger.bounty_posted = true;
        }
        (
            ledger.alert,
            if need_spawn { ledger.alert.code() } else { 0 },
            need_bounty,
            ledger.active_heat(mask_active),
        )
    };
    crate::jianghu_code::on_crime_committed(sim.world_mut(), faction, charge, heat_add, mask_active);
    if !mask_active && total_heat >= 50 {
        let cname = format!("Catcher of {}", faction.replace('_', " "));
        crate::nemesis::mint_social_nemesis(
            sim.world_mut(),
            &cname,
            "imperial_guard",
            faction,
            40,
            "wanted on active town warrant",
        );
    }

    if new_alert == AlertLevel::Suspicious {
        if gongs_all_muffled && severity >= 2 {
            let msg = format!(
                "Witnesses shout 'Thief!' toward the alarm stand, only a dull muffled thud answers! (Capped at Lv 1 Suspicious, +{heat_add}c heat)"
            );
            push_log(sim.world_mut(), msg.clone());
            sim.world_mut()
                .resource_mut::<ScenePopupQueue>()
                .push_toast("Muffled gong deadens the alarm (Lv 1 ?)!", "gold");
            return msg;
        }
        let msg = format!("Suspicious activity spotted ({charge})! Local watchmen raise lanterns (Lv 1 ? {total_heat}c heat).");
        push_log(sim.world_mut(), msg.clone());
        return msg;
    }

    // Lv 2 Gong Alarm: bolt faction doors & summon Tier 2 Constable reinforcements.
    if new_alert >= AlertLevel::GongAlarm {
        crate::titles_epithets::award_player_epithet(sim.world_mut(), "the_gong_ringer");
        let locked_n = lock_or_unlock_faction_shutters(sim.world_mut(), faction, true);
        if let Some(ledger) = sim.world_mut().resource_mut::<CrimeJusticeState>().ledgers.get_mut(&key) {
            ledger.shutters_locked = true;
        }
        if spawn_tier >= 2 {
            spawn_alarm_reinforcements(sim, faction, crime_pos, spawn_tier);
        }
        let shut_note = if locked_n > 0 {
            format!(" {locked_n} shop shutter(s) bolt shut.")
        } else {
            String::new()
        };
        if new_alert == AlertLevel::MartialLockdown {
            if post_bounty {
                post_wanted_bounty_and_pursuit(sim, faction, total_heat, mask_active, charge);
            }
            let msg = format!(
                "MARTIAL LOCKDOWN (Lv 3 !!): '{charge}'!{shut_note} Six-Doors Catchers & Law Elders sweep the streets ({total_heat}c bounty)!"
            );
            push_log(sim.world_mut(), msg.clone());
            sim.world_mut()
                .resource_mut::<ScenePopupQueue>()
                .push_toast("Lv 3 Martial Lockdown! Wanted poster posted!", "danger");
            return msg;
        }
        let msg = format!(
            "CLANG, CLANG! Gong Alarm (Lv 2 !): '{charge}'!{shut_note} Constables mobilize ({total_heat}c heat)."
        );
        push_log(sim.world_mut(), msg.clone());
        sim.world_mut()
            .resource_mut::<ScenePopupQueue>()
            .push_toast("Lv 2 Gong Alarm! Shutters locked!", "danger");
        return msg;
    }
    String::new()
}

fn spawn_alarm_reinforcements(sim: &mut Simulation, faction: &str, crime_pos: GridPos, alert_code: u8) {
    let ids: &[&str] = if alert_code >= 3 {
        let is_sect = faction.contains("sect") || faction.contains("monastery");
        if is_sect {
            &["six_doors_catcher", "law_enforcement_elder"]
        } else {
            &["six_doors_catcher", "iron_badge_constable"]
        }
    } else {
        &["iron_badge_constable"]
    };
    let mut rng = SimRng::derive(
        sim.seed() ^ ((alert_code as u64) << 24) ^ sim.time().ticks,
        streams::SPAWNING + 945,
    );
    let anchor = sim.tile_map().find(Tile::StairsDown).unwrap_or(crime_pos);
    for (i, cid) in ids.iter().enumerate() {
        if !sim.content().creatures.contains_key(*cid) {
            continue;
        }
        let base = GridPos::new(anchor.x + (i as i32 * 2 - 1), anchor.y + 2);
        if let Some(spot) = sim.nearest_free_cell_except(base, &[])
            && let Ok(ge) = sim.spawn_creature_with_rng(cid, spot, false, Some(&mut rng))
        {
            let mut em = sim.world_mut().entity_mut(ge);
            em.remove::<HostileAi>();
            em.insert((NeutralAi, Home(spot), Faction(faction.to_string())));
        }
    }
}

fn post_wanted_bounty_and_pursuit(
    sim: &mut Simulation,
    faction: &str,
    heat_copper: u64,
    mask_active: bool,
    charge: &str,
) {
    // 1. Update Tianji Bounty roll (masked vs true identity).
    let (player_name, site_info) = {
        let pn = sim
            .player()
            .and_then(|p| sim.world().get::<DisplayName>(p).map(|d| d.0.clone()))
            .unwrap_or_else(|| "Wanderer".to_string());
        let ws = sim.world().resource::<WorldState>();
        let si = ws
            .sites
            .iter()
            .find(|s| s.id == ws.current_site)
            .map(|s| (s.name.clone(), s.x, s.y));
        (pn, si)
    };
    let alias = {
        let mut tj = sim.world_mut().resource_mut::<TianjiState>();
        if mask_active {
            tj.masked_bounty = tj.masked_bounty.saturating_add(heat_copper as u32);
            tj.masked_alias.clone()
        } else {
            tj.unmasked_bounty = tj.unmasked_bounty.saturating_add(heat_copper as u32);
            player_name
        }
    };

    // 2. Post Wanted Poster onto QuestLog / Bulletin Board (idempotent key).
    let day = sim.world().resource::<GameTime>().day() as u32;
    let (sname, sx, sy) = site_info.unwrap_or_else(|| ("Local Prefecture".to_string(), 0, 0));
    let poster_key = format!("wanted:{faction}:{alias}:{day}");
    {
        let mut ql = sim.world_mut().resource_mut::<QuestLog>();
        if ql.posted_keys.insert(poster_key) {
            let id = ql.next_id;
            ql.next_id = ql.next_id.saturating_add(1);
            ql.quests.push(QuestEntry {
                id,
                stream: QuestStream::TownGuildBoard,
                title: format!("WANTED: {alias} ({heat_copper}c Bounty)"),
                issuer_faction: faction.to_string(),
                description: format!("Posted at {sname} for [{charge}]. Six-Doors Catchers are authorized to arrest on sight."),
                objective: QuestObjectiveKind::ClearRivalThreat,
                target_count: 1,
                progress: 0,
                reward_copper: heat_copper.max(80),
                reward_stones: 0,
                reward_merit: 0,
                reward_rep: 10,
                status: QuestStatus::Available,
                target_coords: Some((sx, sy)),
                target_site_name: Some(sname.clone()),
                star_rating: 3,
                deadline_day: Some(day + 14),
                pinned_on_atlas: true,
                source_board: "wanted_poster".to_string(),
                biaoju_dest_site: None,
            });
        }
    }

    // 3. Spawn Overworld Six-Doors Bounty Pursuit roving party near the site.
    let ticks = sim.world().resource::<GameTime>().ticks;
    let mut ws = sim.world_mut().resource_mut::<WorldState>();
    if !ws.grid.is_empty() && !ws.roving_parties.iter().any(|p| p.name.contains("Six-Doors Bounty")) {
        let next_id = ws
            .roving_parties
            .iter()
            .map(|p| p.id)
            .max()
            .unwrap_or(100)
            .saturating_add(1);
        let (px, py) = ws.player_overworld_pos();
        ws.roving_parties.push(RovingParty {
            id: next_id,
            kind: RovingKind::SectPatrol,
            name: format!("Six-Doors Bounty Catchers ({faction})"),
            faction: faction.to_string(),
            x: px,
            y: py,
            goal: (sx.max(1), sy.max(1)),
            cooldown_until_tick: ticks + 20,
        });
    }
}

/// Returns `Some(reason)` if an active Lv 2+ alarm with nearby guards bars casually fleeing off the border.
pub fn check_border_escape_blocked(sim: &mut Simulation) -> Option<String> {
    if sim.in_overworld_map() {
        return None;
    }
    let alert = active_alert_level(sim.world());
    if alert < AlertLevel::GongAlarm {
        return None;
    }
    let ppos = sim.player_pos()?;
    let nearby_guard = sim.world().iter_entities().any(|er| {
        er.get::<Dead>().is_none()
            && er.get::<CreatureKind>().is_some_and(|k| constable_tier_of(&k.0) > 0)
            && er.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 7)
    });
    nearby_guard.then(|| {
        "City gates are barred under active Gong Alarm! Shake off the pursuing Constables (or settle your warrant / muffle the gong first)."
            .to_string()
    })
}

// ---------------------------------------------------------------------------
// Per-Turn Guard Tactics, Truth-Seeing Compass & Arrest Interception
// ---------------------------------------------------------------------------

pub fn tick_crime_and_guards(sim: &mut Simulation) {
    if sim.in_overworld_map() {
        return;
    }
    let Some(player) = sim.player() else { return };
    if sim.world().get::<Dead>(player).is_some() {
        return;
    }
    let Some(ppos) = sim.player_pos() else { return };
    let now = sim.world().resource::<GameTime>().ticks;
    let key = current_settlement_key(sim.world());

    // Prune expired muffled gongs cleanly.
    sim.world_mut()
        .resource_mut::<CrimeJusticeState>()
        .muffled_gongs
        .retain(|_, until| *until > now);

    let (alert, faction, last_pos, is_sealed_in_brig) = {
        let cj = sim.world().resource::<CrimeJusticeState>();
        let l = cj.ledgers.get(&key);
        let in_brig = sim.world().get::<MeridianSeal>(player).is_some() && cj.active_sentence.is_some();
        (
            l.map_or(AlertLevel::Calm, |x| x.alert),
            l.map_or_else(|| current_settlement_faction(sim.world()), |x| x.faction.clone()),
            l.and_then(|x| x.last_crime_pos),
            in_brig,
        )
    };

    // Collect living guards on this floor sorted by StableId for deterministic execution.
    let mut guards: Vec<(u64, Entity, GridPos, u8, String, bool, bool)> = sim
        .world()
        .iter_entities()
        .filter_map(|er| {
            if er.get::<Dead>().is_some() || er.get::<DirectPlayerControl>().is_some() {
                return None;
            }
            let tier = constable_tier_of(&er.get::<CreatureKind>()?.0);
            if tier == 0 {
                return None;
            }
            let sid = er.get::<StableId>()?.0;
            let pos = *er.get::<GridPos>()?;
            let name = er.get::<DisplayName>().map_or_else(|| "Constable".to_string(), |d| d.0.clone());
            let hostile = er.get::<HostileAi>().is_some();
            let sees_player = er.get::<Viewshed>().is_some_and(|v| v.visible.contains(ppos));
            Some((sid, er.id(), pos, tier, name, hostile, sees_player))
        })
        .collect();
    guards.sort_by_key(|g| g.0);

    let any_guard_sees = guards.iter().any(|g| g.6);

    // 1. Decay alert cooldown when out of guard LOS.
    if alert != AlertLevel::Calm && !any_guard_sees && !is_sealed_in_brig {
        let stepped_down = {
            let mut cj = sim.world_mut().resource_mut::<CrimeJusticeState>();
            if let Some(l) = cj.ledgers.get_mut(&key) {
                if l.cooldown_ticks > 1 {
                    l.cooldown_ticks -= 1;
                    None
                } else {
                    let prev = l.alert;
                    l.alert = AlertLevel::from_code(prev.code().saturating_sub(1));
                    l.cooldown_ticks = l.alert.default_cooldown();
                    if l.alert == AlertLevel::Calm {
                        l.shutters_locked = false;
                        l.reinforcements_spawned_tier = 0;
                    }
                    Some(l.alert)
                }
            } else {
                None
            }
        };
        if let Some(new_lv) = stepped_down {
            if new_lv == AlertLevel::Calm {
                lock_or_unlock_faction_shutters(sim.world_mut(), &faction, false);
                calm_local_guards(sim.world_mut(), &faction);
                push_log(sim.world_mut(), "Town alarms quiet down, shop shutters unbolt and patrols stand down (Lv 0 Calm).");
            } else {
                push_log(sim.world_mut(), format!("Heat cools slightly, settlement alert drops to {} ({}).", new_lv.label(), new_lv.badge()));
            }
        }
    }

    // 2. Active Tier 1–4 Guard Abilities & Truth-Seeing Compass.
    let mut compass_pierced = false;
    for (gsid, _ge, gpos, tier, gname, is_hostile, sees_player) in &guards {
        if !sees_player {
            continue;
        }
        let dist = gpos.chebyshev(ppos);
        // Tier 3+ Truth-Seeing Brass Compass pierces cheap disguises on sight within 5 tiles!
        if *tier >= 3 && dist <= 5 && player_wears_mask_or_veil(sim.world(), player) {
            let stealth = skill_level(sim.world(), player, SkillId::BreathStealth);
            let cheap = active_disguise_is_cheap(sim.world(), player);
            let pierce = (cheap && stealth < 18) || (!cheap && stealth < 8);
            if pierce && alert >= AlertLevel::Suspicious {
                let transferred = {
                    let mut cj = sim.world_mut().resource_mut::<CrimeJusticeState>();
                    let l = cj.ledgers.entry(key.clone()).or_default();
                    let m = l.masked_heat_copper;
                    l.unmasked_heat_copper = l.unmasked_heat_copper.saturating_add(m);
                    l.masked_heat_copper = 0;
                    m
                };
                if let Some(mut tj) = sim.world_mut().get_resource_mut::<TianjiState>()
                    && tj.mask_active
                {
                    tj.mask_active = false;
                    tj.unmasked_bounty = tj.unmasked_bounty.saturating_add(transferred as u32);
                }
                compass_pierced = true;
                push_log(
                    sim.world_mut(),
                    format!("{gname}'s Truth-Seeing Brass Compass flares crimson, your disguise is pierced!"),
                );
                sim.world_mut()
                    .resource_mut::<ScenePopupQueue>()
                    .push_floating(ppos, "Disguise Pierced!", "danger");
            }
        }

        // Combat enforcer signatures (only when actively hostile).
        if !is_hostile || is_sealed_in_brig {
            continue;
        }
        let cd_ready = sim
            .world()
            .resource::<CrimeJusticeState>()
            .guard_ability_cd
            .get(gsid)
            .copied()
            .unwrap_or(0)
            <= now;
        if !cd_ready {
            continue;
        }
        match *tier {
            2 if (2..=4).contains(&dist) => {
                sim.world_mut()
                    .resource_mut::<CrimeJusticeState>()
                    .guard_ability_cd
                    .insert(*gsid, now + 12);
                sim.world_mut().resource_mut::<CrimeJusticeState>().snared_until_tick = now + 2;
                push_log(
                    sim.world_mut(),
                    format!("CLANG! {gname} hurls a weighted iron chain-bola around your legs (snared 2 turns)!"),
                );
                sim.world_mut()
                    .resource_mut::<ScenePopupQueue>()
                    .push_floating(ppos, "Chain-Bola Snared!", "warn");
            }
            3 if (2..=5).contains(&dist) => {
                sim.world_mut()
                    .resource_mut::<CrimeJusticeState>()
                    .guard_ability_cd
                    .insert(*gsid, now + 14);
                if let Some(mut q) = sim.world_mut().get_mut::<Qi>(player) {
                    q.current = q.current.saturating_sub(12);
                }
                let has_seal = sim.world().get::<MeridianSeal>(player).is_some();
                if has_seal {
                    if let Some(mut ms) = sim.world_mut().get_mut::<MeridianSeal>(player) {
                        ms.layers = (ms.layers + 1).min(5);
                    }
                } else {
                    sim.world_mut().entity_mut(player).insert(MeridianSeal {
                        layers: 1,
                        captor_id: None,
                        faction: faction.clone(),
                        ransom_copper: 80,
                        chest_pos: ppos,
                    });
                }
                push_log(
                    sim.world_mut(),
                    format!("ZING! {gname} flicks a Meridian-Sealing Silver Needle (-12 Qi, +1 seal layer)!"),
                );
            }
            4 if (2..=6).contains(&dist) => {
                sim.world_mut()
                    .resource_mut::<CrimeJusticeState>()
                    .guard_ability_cd
                    .insert(*gsid, now + 15);
                let p_ord = sim
                    .world()
                    .get::<Cultivation>(player)
                    .and_then(|c| sim.content().realms.get(&c.realm))
                    .map_or(0, |r| r.order as i32);
                let dmg = 16 + p_ord * 3;
                sim.world_mut().resource_mut::<CrimeJusticeState>().snared_until_tick = now + 1;
                sim.world_mut().resource_mut::<crate::events::EventQueue>().push(
                    crate::events::SimEvent::Damage {
                        target: player,
                        source: Some(*_ge),
                        amount: dmg,
                    },
                );
                push_log(
                    sim.world_mut(),
                    format!("WHOOSH! {gname} deploys a Flying-Sword Lockdown Array ({dmg} dmg, pinned)!"),
                );
                sim.world_mut()
                    .resource_mut::<ScenePopupQueue>()
                    .push_floating(ppos, "⚔ Sword-Prison!", "danger");
            }
            _ => {}
        }
    }

    // 3. Tier 1 Watchman runs to an unmuffled gong if player is spotted during Lv 1 Suspicious.
    if alert == AlertLevel::Suspicious && any_guard_sees {
        let gong_pos_opt = sim.world().iter_entities().find_map(|er| {
            let pf = er.get::<PlacedFurniture>()?;
            let sid = er.get::<StableId>()?;
            if is_alarm_gong_def(&pf.def_id) && !is_gong_muffled(sim.world(), sid.0) {
                er.get::<GridPos>().copied()
            } else {
                None
            }
        });
        if let Some(gong_pos) = gong_pos_opt {
            if guards.iter().any(|g| g.3 == 1 && g.2.chebyshev(gong_pos) <= 2) {
                let _ = report_witnessed_crime(sim, &faction, ppos, "Spotted by Watchman", 0, 2);
            } else if let Some(lp) = last_pos
                && lp == ppos
            {
                // Keep alert warm while seen.
                if let Some(l) = sim.world_mut().resource_mut::<CrimeJusticeState>().ledgers.get_mut(&key) {
                    l.cooldown_ticks = AlertLevel::Suspicious.default_cooldown();
                }
            }
        }
    }

    // 4. Intercept adjacent wanted player with Arrest Confrontation Modal!
    let (has_pending, resist_cd) = {
        let cj = sim.world().resource::<CrimeJusticeState>();
        (cj.pending_arrest.is_some(), cj.resist_cooldown_until_tick)
    };
    let mask_active = sim
        .world()
        .get_resource::<TianjiState>()
        .is_some_and(|t| t.mask_active);
    let active_heat = sim
        .world()
        .resource::<CrimeJusticeState>()
        .ledgers
        .get(&key)
        .map_or(0, |l| l.active_heat(mask_active));
    if !is_sealed_in_brig
        && !has_pending
        && now >= resist_cd
        && (alert >= AlertLevel::Suspicious && active_heat >= 25)
        && let Some((gsid, _ge, _gpos, tier, gname, _, _)) = guards
            .iter()
            .find(|g| g.6 && g.2.chebyshev(ppos) <= 2)
            .cloned()
    {
        let hygiene = sim
            .world()
            .get::<PersonaStats>(player)
            .map_or(85, |p| p.hygiene);
        let stench_cd = sim.world().resource::<CrimeJusticeState>().stench_hesitate_until;
        if tier == 1 && hygiene <= 15 && now >= stench_cd {
            sim.world_mut().resource_mut::<CrimeJusticeState>().stench_hesitate_until = now + 15;
            push_log(
                sim.world_mut(),
                "The watchman gags at your corpse-stench and refuses to touch you without bamboo tongs!",
            );
        } else if tier > 1 || hygiene > 15 {
            queue_arrest_confrontation(sim, gsid, &gname, tier, &faction, &key, compass_pierced);
        }
    }
}

pub fn queue_arrest_confrontation(
    sim: &mut Simulation,
    guard_sid: u64,
    guard_name: &str,
    guard_tier: u8,
    faction: &str,
    settlement_key: &str,
    compass_pierced_mask: bool,
) {
    let Some(player) = sim.player() else { return };
    let mask_active = sim
        .world()
        .get_resource::<TianjiState>()
        .is_some_and(|t| t.mask_active);
    let (bounty_copper, charges) = {
        let cj = sim.world().resource::<CrimeJusticeState>();
        cj.ledgers
            .get(settlement_key)
            .map_or((35, vec!["Disturbing the peace".to_string()]), |l| {
                let h = l.active_heat(mask_active).max(l.unmasked_heat_copper).max(25);
                let ch = if l.charges.is_empty() {
                    vec!["Disturbing the peace".to_string()]
                } else {
                    l.charges.clone()
                };
                (h, ch)
            })
    };
    let stolen_count = carried_stolen_items(sim.world(), player).len();
    let fine_copper = (bounty_copper.saturating_mul(2)).max(30);
    let bribe_copper = (bounty_copper * (60 + guard_tier as u64 * 25) / 100).max(25);
    let silver = skill_level(sim.world(), player, SkillId::SilverTongue) as i32;
    let presence = sim
        .world()
        .get::<PersonaStats>(player)
        .map_or(50, |p| p.presence as i32);
    let bribe_chance_pct = (45 + silver * 3 + (presence - 50) / 4 - guard_tier as i32 * 10)
        .clamp(12, 92) as u32;
    let sentence_days = (2 + (bounty_copper / 60) as u8).clamp(2, 7);

    sim.clear_auto_modes(player);
    sim.world_mut().resource_mut::<CrimeJusticeState>().pending_arrest =
        Some(PendingArrestConfrontation {
            guard_sid,
            guard_name: guard_name.to_string(),
            guard_tier,
            faction: faction.to_string(),
            settlement_key: settlement_key.to_string(),
            charges,
            bounty_copper,
            fine_copper,
            bribe_copper,
            bribe_chance_pct,
            stolen_count,
            sentence_days,
            compass_pierced_mask,
        });
    push_log(
        sim.world_mut(),
        format!(
            "HALT! {guard_name} ({}) steps in front of you: \"By order of the yamen, answer for your crimes ({bounty_copper}c bounty)!\"",
            constable_tier_label(guard_tier)
        ),
    );
}

/// Intercept lethal blows from local constables when player carries an active warrant so
/// law enforcement hauls them to the local settlement brig instead of killing them.
pub fn try_constable_capture_player(world: &mut World, victim: Entity, killer: Option<Entity>) -> bool {
    if world.get::<DirectPlayerControl>(victim).is_none() {
        return false;
    }
    let Some(attacker) = killer else { return false };
    let tier = world
        .get::<CreatureKind>(attacker)
        .map_or(0, |k| constable_tier_of(&k.0));
    if tier == 0 {
        return false;
    }
    let alert = active_alert_level(world);
    if alert == AlertLevel::Calm {
        return false;
    }
    if world.get::<MeridianSeal>(victim).is_some()
        && world
            .get_resource::<CrimeJusticeState>()
            .is_some_and(|cj| cj.active_sentence.is_some())
    {
        return false;
    }
    let gsid = world.get::<StableId>(attacker).map_or(0, |s| s.0);
    if let Some(mut hp) = world.get_mut::<Health>(victim) {
        hp.current = 1;
    }
    world
        .resource_mut::<CrimeJusticeState>()
        .pending_capture_guard = Some(gsid);
    push_log(
        world,
        "You drop to one knee under iron chains! Constables haul you unconscious toward the local yamen brig!",
    );
    true
}

// ---------------------------------------------------------------------------
// Simulation API: Pocket Casing, Stealing, Gongs, Arrest, Brig, Laundering, E4
// ---------------------------------------------------------------------------

impl Simulation {
    pub(crate) fn ensure_pockets_seeded_pub(&mut self, npc_sid: u64) {
        self.ensure_pockets_seeded_inner(npc_sid);
    }

    fn ensure_pockets_seeded_inner(&mut self, npc_sid: u64) {
        if self
            .world()
            .resource::<CrimeJusticeState>()
            .seeded_pockets
            .contains(&npc_sid)
        {
            return;
        }
        let Some(npc) = find_entity_by_sid(self.world(), npc_sid) else {
            return;
        };
        let (kind, realm_ord) = {
            let ck = self
                .world()
                .get::<CreatureKind>(npc)
                .map(|k| k.0.clone())
                .unwrap_or_default();
            let ord = self
                .world()
                .get::<Cultivation>(npc)
                .and_then(|c| self.content().realms.get(&c.realm))
                .map_or(0, |r| r.order);
            (ck, ord)
        };
        self.world_mut()
            .resource_mut::<CrimeJusticeState>()
            .seeded_pockets
            .insert(npc_sid);

        let mut rng = SimRng::derive(
            self.seed() ^ 0xC41E_90C7 ^ npc_sid.wrapping_mul(0x9E37_79B9_7F4A_7C15),
            streams::COMMERCE + 401,
        );

        let already_has = |world: &World, ent: Entity, id: &str| {
            world.get::<Inventory>(ent).is_some_and(|inv| {
                inv.items
                    .iter()
                    .any(|&it| world.get::<ItemKind>(it).is_some_and(|k| k.0 == id))
            })
        };
        let give = |sim: &mut Simulation, id: &str| {
            if sim.content().items.contains_key(id)
                && !already_has(sim.world(), npc, id)
                && let Some(ie) = spawn_standard_item(sim.world_mut(), id)
                && let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(npc)
            {
                inv.items.push(ie);
            }
        };

        let tier = constable_tier_of(&kind);
        if tier > 0 {
            give(self, "iron_prison_key");
            if tier >= 2 {
                give(self, "meridian_sealing_chains");
            }
        } else if matches!(kind.as_str(), "sect_elder" | "monastic_abbot") || realm_ord >= 3 {
            let has_ring = self.world().get::<Inventory>(npc).is_some_and(|inv| {
                inv.items.iter().any(|&it| {
                    item_def(self.world(), it)
                        .is_some_and(|d| d.container_kind.as_deref() == Some("storage_ring"))
                })
            });
            if !has_ring {
                let rtier = realm_ord.clamp(1, 3) as u8;
                seed_elder_storage_ring_guaranteed(self.world_mut(), npc, rtier, &mut rng);
            }
            give(self, "sect_identity_token");
        } else if matches!(kind.as_str(), "sect_disciple" | "sect_recruiter" | "monastic_disciple") {
            give(self, "sect_identity_token");
            if rng.chance(60) {
                give(self, "qi_gathering_pill");
            }
        } else if matches!(kind.as_str(), "merchant" | "shadow_broker" | "innkeeper") {
            if rng.chance(65) {
                give(self, "iron_prison_key");
            }
            if rng.chance(55) {
                give(self, "stone_stele_rubbing");
            } else {
                give(self, "aged_spirit_wine");
            }
        } else if matches!(kind.as_str(), "village_elder" | "physician" | "herbalist") {
            give(self, "meridian_mending_pill");
            if rng.chance(50) {
                give(self, "stone_stele_rubbing");
            }
        }
    }

    /// Deterministically seed & open pocket casing for an adjacent/nearby non-hostile NPC.
    pub fn case_npc_pockets(&mut self, npc_sid: u64) -> Result<String, String> {
        self.case_npc_pockets_inner(npc_sid, true)
    }

    pub(crate) fn case_npc_pockets_inner(&mut self, npc_sid: u64, record: bool) -> Result<String, String> {
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let npc = find_entity_by_sid(self.world(), npc_sid).ok_or("Target is no longer here.")?;
        if self.world().get::<Dead>(npc).is_some() {
            return Err("Loot their remains directly instead of casing pockets.".to_string());
        }
        let npos = self
            .world()
            .get::<GridPos>(npc)
            .copied()
            .ok_or("Target has no position.")?;
        if ppos.chebyshev(npos) > 2 {
            return Err("Step within 2 tiles to discreetly case their sleeves and pockets.".to_string());
        }
        let was_seeded = self
            .world()
            .resource::<CrimeJusticeState>()
            .seeded_pockets
            .contains(&npc_sid);
        self.ensure_pockets_seeded_inner(npc_sid);
        if record && !was_seeded {
            self.push_replay(ReplayCommand::CaseNpcPockets(npc_sid));
        }
        let nname = label(self.world(), npc).0;
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_CRIME_OR_STEALTH);
        Ok(format!("Casing {nname}'s sleeves and belt pouch..."))
    }

    /// Strictly read-only pocket casing odds & contents view (`&self`, never mutates RNG or ECS).
    pub fn pocket_casing_view(&self, npc_sid: u64) -> Result<PocketCasingView, String> {
        let (player, ppos) = self
            .world()
            .iter_entities()
            .find_map(|er| {
                if er.get::<DirectPlayerControl>().is_some() && er.get::<Dead>().is_none() {
                    Some((er.id(), *er.get::<GridPos>()?))
                } else {
                    None
                }
            })
            .ok_or("No active protagonist.")?;
        let npc = find_entity_by_sid(self.world(), npc_sid).ok_or("Target is no longer here.")?;
        let npos = self
            .world()
            .get::<GridPos>(npc)
            .copied()
            .ok_or("Target is not on this map.")?;
        let nname = label(self.world(), npc).0;
        let can_reach = ppos.chebyshev(npos) <= 1;

        let pp_lv = skill_level(self.world(), player, SkillId::Pickpocketing) as i32;
        let st_lv = skill_level(self.world(), player, SkillId::BreathStealth) as i32;
        let wit = self
            .world()
            .get::<PersonaStats>(player)
            .map_or(50, |p| p.wit as i32);
        let t_realm = self
            .world()
            .get::<Cultivation>(npc)
            .and_then(|c| self.content().realms.get(&c.realm))
            .map_or(0, |r| r.order as i32);
        let realm_name = self
            .world()
            .get::<Cultivation>(npc)
            .and_then(|c| self.content().realms.get(&c.realm))
            .map_or_else(|| "Mortal".to_string(), |r| r.name.clone());
        let t_vig = skill_level(self.world(), npc, SkillId::DivineVigilance) as i32;

        let tod = self.world().resource::<GameTime>().time_of_day();
        let weather = crate::cultivation::current_weather(self.world());
        let tod_bonus = match tod {
            TimeOfDay::Night => 16,
            TimeOfDay::Dusk => 8,
            _ => 0,
        };
        let weather_bonus = match weather {
            WeatherKind::Thunderstorm | WeatherKind::SpiritFog | WeatherKind::Rain => 10,
            _ => 0,
        };
        let has_mask = player_wears_mask_or_veil(self.world(), player);
        let mask_bonus = if has_mask { 8 } else { 0 };
        let sleeping = tod == TimeOfDay::Night
            && self
                .world()
                .get::<CreatureKind>(npc)
                .is_some_and(|k| constable_tier_of(&k.0) == 0);
        let sleep_bonus = if sleeping { 18 } else { 0 };

        let alert = active_alert_level(self.world());
        let alert_pen = alert.code() as i32 * 12;
        let witnesses = self
            .world()
            .iter_entities()
            .filter(|er| {
                er.id() != player
                    && er.id() != npc
                    && er.get::<Dead>().is_none()
                    && er.get::<NeutralAi>().is_some()
                    && er.get::<GridPos>().is_some_and(|p| p.chebyshev(npos) <= 5)
            })
            .count() as i32;
        let witness_pen = witnesses.min(4) * 7;

        let mut factors = vec![
            format!("Pickpocket Lv.{pp_lv} (+{})", pp_lv * 2),
            format!("Stealth Lv.{st_lv} (+{st_lv})"),
            format!("Wit {wit} (+{})", (wit - 40) / 5),
        ];
        if tod_bonus > 0 {
            factors.push(format!("{} (+{tod_bonus}%)", tod.label()));
        }
        if weather_bonus > 0 {
            factors.push(format!("{} (+{weather_bonus}%)", weather.label()));
        }
        if mask_bonus > 0 {
            factors.push("Masked/Veiled (+8%)".to_string());
        }
        if sleep_bonus > 0 {
            factors.push("Drowsy/Sleeping (+18%)".to_string());
        }
        if t_realm > 0 {
            factors.push(format!("{realm_name} (-{}%)", t_realm * 9));
        }
        if t_vig > 0 {
            factors.push(format!("Vigilance Lv.{t_vig} (-{}%)", t_vig * 2));
        }
        if alert_pen > 0 {
            factors.push(format!("Alert {} (-{alert_pen}%)", alert.label()));
        }
        if witness_pen > 0 {
            factors.push(format!("{witnesses} Witness(es) (-{witness_pen}%)"));
        }

        let epi_susp = crate::titles_epithets::active_epithet_modifiers(self.world(), player).suspicion_delta;
        if epi_susp != 0 {
            factors.push(format!("Epithet Suspicion ({:+}%)", -epi_susp));
        }
        let (_, _, _, gu_susp, _, _) = crate::gu_worms::active_gu_bonuses(self.world(), player);
        let shadow_veil_bonus = if crate::dao_creation::active_custom_method(self.world(), player)
            .is_some_and(|m| m.dao_law == crate::dao_creation::ScriptureLaw::ShadowVeil)
        {
            10
        } else {
            0
        };
        let cur_day = self.world().resource::<GameTime>().day() as u32;
        let shadow_mortgaged = self
            .world()
            .get_resource::<crate::ecology_phenomena::EcologyPhenomenaState>()
            .is_some_and(|e| e.shadow_mortgaged_until_day >= cur_day && e.shadow_mortgaged_until_day > 0);
        let shadow_bonus = if shadow_mortgaged {
            factors.push("Shadow Mortgaged (+20%)".to_string());
            20
        } else {
            0
        };
        let base_chance = 48 + pp_lv * 2 + st_lv + (wit - 40) / 5 + tod_bonus + weather_bonus
            + mask_bonus
            + sleep_bonus
            + gu_susp / 2
            + shadow_veil_bonus
            + shadow_bonus
            - epi_susp
            - t_realm * 9
            - t_vig * 2
            - alert_pen
            - witness_pen;

        let mut entries = Vec::new();
        let purse = self.world().get::<Wallet>(npc).map_or(0, |w| w.total_copper_value());
        if purse > 0 {
            entries.push(PocketEntryView {
                item_sid: 0,
                name: format!("Belt Coin Pouch (~{purse}c total)"),
                category: "coin".to_string(),
                weight: 0.1,
                est_value: purse * 55 / 100,
                chance_pct: (base_chance + 6).clamp(5, 95) as u32,
                container_count: 0,
                is_key_or_token: false,
                is_ring: false,
                is_coin: true,
            });
        }

        if let Some(inv) = self.world().get::<Inventory>(npc) {
            let nested_counts: BTreeMap<u64, usize> = {
                let mut m = BTreeMap::new();
                for &it in &inv.items {
                    if let Some(cid) = self.world().get::<ItemInstance>(it).and_then(|i| i.container_sid) {
                        *m.entry(cid).or_insert(0) += 1;
                    }
                }
                m
            };

            for &it in &inv.items {
                // Skip nested contents stored inside a carried Spatial Ring so stealing the ring grabs them all.
                if self
                    .world()
                    .get::<ItemInstance>(it)
                    .and_then(|i| i.container_sid)
                    .is_some()
                {
                    continue;
                }
                let Some(def) = item_def(self.world(), it) else { continue };
                let Some(sid) = self.world().get::<StableId>(it).map(|s| s.0) else { continue };
                let is_ring = def.container_kind.as_deref() == Some("storage_ring");
                let is_key_or_token = matches!(
                    def.id.as_str(),
                    "iron_prison_key" | "sect_identity_token" | "stone_stele_rubbing"
                );
                let nested = nested_counts.get(&sid).copied().unwrap_or(0);
                let wt_pen = (def.weight * 8.0) as i32;
                let rare_pen = if is_ring { 12 } else if def.value >= 120 { 8 } else { 0 };
                let chance = (base_chance - wt_pen - rare_pen).clamp(5, 95) as u32;
                let label_name = if is_ring && nested > 0 {
                    format!("{} ({nested} hidden item(s)!)", display_name(self.world(), it))
                } else {
                    display_name(self.world(), it)
                };
                entries.push(PocketEntryView {
                    item_sid: sid,
                    name: label_name,
                    category: def.category.label().to_string(),
                    weight: def.weight,
                    est_value: def.value as u64,
                    chance_pct: chance,
                    container_count: nested,
                    is_key_or_token,
                    is_ring,
                    is_coin: false,
                });
            }
        }

        Ok(PocketCasingView {
            npc_sid,
            npc_name: nname,
            realm_name,
            vigilance_lv: t_vig.max(0) as u16,
            can_reach,
            factors,
            entries,
            alert_level: alert,
            alert_label: alert.label().to_string(),
        })
    }

    /// Attempt to steal a specific pocket entry (`item_sid == 0` for coin purse, else actual item `StableId`).
    pub fn pickpocket_target(&mut self, npc_sid: u64, item_sid: u64) -> Result<String, String> {
        self.pickpocket_target_inner(npc_sid, item_sid, true)
    }

    pub(crate) fn pickpocket_target_inner(
        &mut self,
        npc_sid: u64,
        item_sid: u64,
        record: bool,
    ) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let npc = find_entity_by_sid(self.world(), npc_sid).ok_or("Target is no longer here.")?;
        if self.world().get::<Dead>(npc).is_some() {
            return Err("They are already dead, search their body instead.".to_string());
        }
        let npos = self
            .world()
            .get::<GridPos>(npc)
            .copied()
            .ok_or("Target has no position.")?;
        if ppos.chebyshev(npos) > 1 {
            return Err("Stand directly beside them to slip your fingers into their sleeve.".to_string());
        }

        self.ensure_pockets_seeded_inner(npc_sid);
        let view = self.pocket_casing_view(npc_sid)?;
        let entry = view
            .entries
            .iter()
            .find(|e| e.item_sid == item_sid)
            .cloned()
            .ok_or("That pocket slot is empty now.")?;

        let t_name = label(self.world(), npc).0;
        let t_fac = self
            .world()
            .get::<Faction>(npc)
            .map(|f| f.0.clone())
            .unwrap_or_else(|| current_settlement_faction(self.world()));
        let t_tier = self
            .world()
            .get::<CreatureKind>(npc)
            .map_or(0, |k| constable_tier_of(&k.0));

        let roll = self.world_mut().resource_mut::<SimRng>().range_inclusive(1, 100) as u32;
        let msg = if roll <= entry.chance_pct {
            if item_sid == 0 {
                let total = self
                    .world()
                    .get::<Wallet>(npc)
                    .map_or(0, |w| w.total_copper_value());
                let take_pct = self.world_mut().resource_mut::<SimRng>().range_inclusive(35, 70) as u64;
                let stolen_c = ((total * take_pct) / 100).max(1).min(total);
                if let Some(mut nw) = self.world_mut().get_mut::<Wallet>(npc) {
                    let _ = nw.pay_copper_value(stolen_c);
                }
                if let Some(mut pw) = self.world_mut().get_mut::<Wallet>(player) {
                    pw.receive_copper_value(stolen_c);
                }
                let bonus_stone = if skill_level(self.world(), player, SkillId::Pickpocketing) >= 15
                    && self
                        .world()
                        .get::<Wallet>(npc)
                        .is_some_and(|w| w.low_stones > 0)
                {
                    if let Some(mut nw) = self.world_mut().get_mut::<Wallet>(npc) {
                        nw.low_stones -= 1;
                    }
                    if let Some(mut pw) = self.world_mut().get_mut::<Wallet>(player) {
                        pw.low_stones += 1;
                    }
                    " + 1 Spirit Stone"
                } else {
                    ""
                };
                practice(self.world_mut(), player, SkillId::Pickpocketing, 5);
                practice(self.world_mut(), player, SkillId::BreathStealth, 3);
                crate::cultivation::add_heart_demon(self.world_mut(), player, 2, -2);
                let auc_loss = if bonus_stone.is_empty() { stolen_c } else { stolen_c + 100 };
                let auc_note = crate::commerce::auction_hall::on_auction_guest_pickpocketed(self.world_mut(), npc, auc_loss);
                self.world_mut()
                    .resource_mut::<ScenePopupQueue>()
                    .push_floating(ppos, format!("+{stolen_c}c"), "loot");
                format!(
                    "Silk-fingers! Lifted {stolen_c}c{bonus_stone} from {t_name}'s pouch unseen ({roll} ≤ {}%).{auc_note}",
                    entry.chance_pct
                )
            } else {
                let target_ent = find_entity_by_sid(self.world(), item_sid)
                    .ok_or("That item slipped out of reach.")?;
                let nested: Vec<Entity> = self
                    .world()
                    .get::<Inventory>(npc)
                    .map(|inv| {
                        inv.items
                            .iter()
                            .copied()
                            .filter(|&it| {
                                self.world()
                                    .get::<ItemInstance>(it)
                                    .is_some_and(|i| i.container_sid == Some(item_sid))
                            })
                            .collect()
                    })
                    .unwrap_or_default();

                let mut moved = vec![target_ent];
                moved.extend(nested.iter().copied());
                if let Some(mut ninv) = self.world_mut().get_mut::<Inventory>(npc) {
                    ninv.items.retain(|it| !moved.contains(it));
                }
                for &me in &moved {
                    if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(me) {
                        inst.stolen_from = Some(t_fac.clone());
                    }
                    if let Some(mut pinv) = self.world_mut().get_mut::<Inventory>(player)
                        && !pinv.items.contains(&me)
                    {
                        pinv.items.push(me);
                    }
                }
                let xp = if entry.is_ring || entry.is_key_or_token { 9 } else { 5 };
                if entry.is_ring {
                    crate::titles_epithets::award_player_epithet(self.world_mut(), "moonlight_vault_ghost");
                }
                practice(self.world_mut(), player, SkillId::Pickpocketing, xp);
                practice(self.world_mut(), player, SkillId::BreathStealth, 3);
                crate::cultivation::add_heart_demon(self.world_mut(), player, 3, -3);
                let extra = if nested.is_empty() {
                    String::new()
                } else {
                    format!(" (+{} treasures sealed inside!)", nested.len())
                };
                let auc_note = crate::commerce::auction_hall::on_auction_guest_pickpocketed(
                    self.world_mut(),
                    npc,
                    entry.est_value,
                );
                self.world_mut()
                    .resource_mut::<ScenePopupQueue>()
                    .push_floating(ppos, format!("Stole {}", entry.name), "loot");
                format!(
                    "Cloud-sleeve! You lifted [{}] from {t_name}{extra}, marked [STOLEN] ({roll} ≤ {}%).{auc_note}",
                    entry.name, entry.chance_pct
                )
            }
        } else if roll <= entry.chance_pct + 8 {
            // Near-miss: target grows suspicious without instant full gong alarm.
            practice(self.world_mut(), player, SkillId::Pickpocketing, 2);
            if crate::social::has_memory(self.world(), npc) {
                remember(self.world_mut(), npc, player, "brushed awkwardly against my purse", -8, true);
            }
            let _ = report_witnessed_crime(self, &t_fac, npos, "Suspicious rummaging", 15, 1);
            format!(
                "Close call! {t_name} clutches their sleeve and narrows their eyes ({roll} vs {}%, Lv 1 Suspicious).",
                entry.chance_pct
            )
        } else {
            // Caught red-handed!
            crate::titles_epithets::award_player_epithet(self.world_mut(), "sticky_fingers");
            practice(self.world_mut(), player, SkillId::Pickpocketing, 1);
            crate::cultivation::add_heart_demon(self.world_mut(), player, 5, -6);
            add_reputation(self.world_mut(), &t_fac, -12);
            let heat = if entry.is_ring { 120 } else if entry.is_key_or_token { 65 } else { 35 };
            let alarm_msg = report_witnessed_crime(
                self,
                &t_fac,
                npos,
                &format!("Pickpocketing {}", t_name),
                heat,
                2,
            );
            // Queue immediate arrest prompt if target is a constable or a constable stands within 3 tiles.
            let near_constable = if t_tier > 0 {
                Some((npc_sid, t_name.clone(), t_tier))
            } else {
                self.world().iter_entities().find_map(|er| {
                    if er.get::<Dead>().is_some() {
                        return None;
                    }
                    let tr = constable_tier_of(&er.get::<CreatureKind>()?.0);
                    (tr > 0 && er.get::<GridPos>().is_some_and(|p| p.chebyshev(ppos) <= 3))
                        .then(|| {
                            (
                                er.get::<StableId>().map_or(0, |s| s.0),
                                er.get::<DisplayName>().map_or_else(|| "Constable".to_string(), |d| d.0.clone()),
                                tr,
                            )
                        })
                })
            };
            if let Some((gsid, gname, gtier)) = near_constable {
                let skey = current_settlement_key(self.world());
                queue_arrest_confrontation(self, gsid, &gname, gtier, &t_fac, &skey, false);
            }
            format!("CAUGHT! {t_name} catches your wrist ({roll} vs {}%)! {alarm_msg}", entry.chance_pct)
        };

        if record {
            self.push_replay(ReplayCommand::PickpocketTarget { npc_sid, item_sid });
        }
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_CRIME_OR_STEALTH);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Resolve one of the 4 Arrest Confrontation choices.
    pub fn resolve_arrest_choice(&mut self, choice: ArrestChoice) -> Result<String, String> {
        self.resolve_arrest_choice_inner(choice, true)
    }

    pub(crate) fn resolve_arrest_choice_inner(
        &mut self,
        choice: ArrestChoice,
        record: bool,
    ) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let arrest = self
            .world_mut()
            .resource_mut::<CrimeJusticeState>()
            .pending_arrest
            .take()
            .ok_or("No Constable is arresting you right now.")?;
        let now = self.world().resource::<GameTime>().ticks;

        let msg = match choice {
            ArrestChoice::PayFineAndForfeit => {
                let have = self
                    .world()
                    .get::<Wallet>(player)
                    .map_or(0, |w| w.total_copper_value());
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.pay_copper_value(arrest.fine_copper));
                if !paid {
                    // Put prompt back so player can pick Surrender / Bribe / Resist!
                    self.world_mut().resource_mut::<CrimeJusticeState>().pending_arrest = Some(arrest.clone());
                    return Err(format!(
                        "Need {}c to pay the 2× fine (you carry {have}c). Try Bribe, Surrender, or Resist!",
                        arrest.fine_copper
                    ));
                }
                let stolen = carried_stolen_items(self.world(), player);
                let mut forfeited = 0usize;
                for (ie, _sid, origin) in stolen {
                    if arrest.guard_tier >= 3 || origin == arrest.faction {
                        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                            inv.items.retain(|&x| x != ie);
                        }
                        if self.world().get_entity(ie).is_ok() {
                            self.world_mut().despawn(ie);
                        }
                        forfeited += 1;
                    }
                }
                clear_settlement_warrant(self.world_mut(), &arrest.settlement_key, &arrest.faction);
                format!(
                    "You pay the {}c fine and forfeit {forfeited} [Stolen] item(s). {} clears your warrant and unbolts the town shutters.",
                    arrest.fine_copper, arrest.guard_name
                )
            }
            ArrestChoice::AttemptBribe => {
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.pay_copper_value(arrest.bribe_copper));
                if !paid {
                    self.world_mut().resource_mut::<CrimeJusticeState>().pending_arrest = Some(arrest.clone());
                    return Err(format!(
                        "Need {}c to slip a discreet bribe.",
                        arrest.bribe_copper
                    ));
                }
                let mut rng = SimRng::derive(
                    self.seed() ^ arrest.guard_sid.wrapping_mul(0x517C) ^ now,
                    streams::COMMERCE + 404,
                );
                let roll = rng.range_inclusive(1, 100) as u32;
                if roll <= arrest.bribe_chance_pct {
                    clear_settlement_warrant(self.world_mut(), &arrest.settlement_key, &arrest.faction);
                    practice(self.world_mut(), player, SkillId::SilverTongue, 4);
                    format!(
                        "{} pockets your {}c quietly and waves you on, \"Stay out of sight!\" ({roll} ≤ {}%, warrant cleared).",
                        arrest.guard_name, arrest.bribe_copper, arrest.bribe_chance_pct
                    )
                } else {
                    self.world_mut().resource_mut::<CrimeJusticeState>().resist_cooldown_until_tick =
                        now + 30;
                    let ppos = self.player_pos().unwrap_or(GridPos::new(1, 1));
                    let _ = report_witnessed_crime(self, &arrest.faction, ppos, "Attempted Bribery", 40, 2);
                    turn_local_guards_hostile(self.world_mut(), &arrest.faction, ppos, 18);
                    format!(
                        "BRIBE REJECTED! {} slaps your {}c aside ({roll} vs {}%), \"Trying to buy the yamen?! Seize them!\"",
                        arrest.guard_name, arrest.bribe_copper, arrest.bribe_chance_pct
                    )
                }
            }
            ArrestChoice::SurrenderToBrig => {
                let mut m = self.imprison_player_in_settlement_brig(
                    arrest.guard_sid,
                    &arrest.faction,
                    arrest.sentence_days,
                    arrest.fine_copper,
                );
                m.push_str(" Choose 'Serve Sentence' to wait it out legally, or break free with a lockpick / Yamen Master Key!");
                m
            }
            ArrestChoice::ResistArrest => {
                crate::titles_epithets::award_player_epithet(self.world_mut(), "river_duck_runaway");
                self.world_mut().resource_mut::<CrimeJusticeState>().resist_cooldown_until_tick =
                    now + 35;
                let ppos = self.player_pos().unwrap_or(GridPos::new(1, 1));
                let _ = report_witnessed_crime(self, &arrest.faction, ppos, "Resisting Arrest", 60, 3);
                turn_local_guards_hostile(self.world_mut(), &arrest.faction, ppos, 22);
                format!(
                    "You knock {}'s hand away and draw steel! Martial Lockdown (Lv 3 !!), nearby Constables attack!",
                    arrest.guard_name
                )
            }
        };

        if record {
            self.push_replay(ReplayCommand::CrimeArrestChoice(choice));
        }
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_CRIME_OR_STEALTH);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Legally serve out an active settlement brig sentence: fast-forwards days, forfeits `[Stolen]`
    /// evidence, returns all legal gear, clears heat & unlocks shutters.
    pub fn serve_brig_sentence(&mut self) -> Result<String, String> {
        self.serve_brig_sentence_inner(true)
    }

    pub(crate) fn serve_brig_sentence_inner(&mut self, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let sentence = self
            .world_mut()
            .resource_mut::<CrimeJusticeState>()
            .active_sentence
            .take()
            .ok_or("You are not currently serving a settlement brig sentence.")?;

        let days = sentence.remaining_days.max(1);
        self.world_mut().resource_mut::<GameTime>().ticks += (days as u64) * TICKS_PER_DAY;
        if let Ok(mut em) = self.world_mut().get_entity_mut(player) {
            em.remove::<MeridianSeal>();
        }
        if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
            qi.current = qi.max;
        }
        if let Some(mut hp) = self.world_mut().get_mut::<Health>(player) {
            hp.current = hp.max;
        }

        // Despawn nearby PrisonDoor(s).
        let doors: Vec<Entity> = self
            .world()
            .iter_entities()
            .filter(|er| er.get::<PrisonDoor>().is_some())
            .map(|er| er.id())
            .collect();
        for d in doors {
            if self.world().get_entity(d).is_ok() {
                self.world_mut().despawn(d);
            }
        }

        // Return legal items from chest_pos and forfeit `[Stolen]` contraband.
        let mut chest_items: Vec<Entity> = self
            .world()
            .iter_entities()
            .filter(|er| {
                er.get::<ItemKind>().is_some()
                    && er.get::<GridPos>().copied() == Some(sentence.chest_pos)
            })
            .map(|er| er.id())
            .collect();
        chest_items.sort_by_key(|e| self.world().get::<StableId>(*e).map_or(0, |s| s.0));
        let mut returned = 0usize;
        let mut forfeited = 0usize;
        for it in chest_items {
            let is_stolen = self
                .world()
                .get::<ItemInstance>(it)
                .is_some_and(|i| i.is_stolen());
            if is_stolen {
                if self.world().get_entity(it).is_ok() {
                    self.world_mut().despawn(it);
                }
                forfeited += 1;
            } else {
                if let Ok(mut em) = self.world_mut().get_entity_mut(it) {
                    em.remove::<GridPos>();
                }
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                    && !inv.items.contains(&it)
                {
                    inv.items.push(it);
                }
                returned += 1;
            }
        }

        // Move player to town square exit.
        let exit = self
            .tile_map()
            .find(Tile::StairsDown)
            .unwrap_or_else(|| GridPos::new(self.tile_map().width() / 2, self.tile_map().height() / 2));
        if let Some(spot) = self.nearest_free_cell_except(exit, &[player]) {
            self.world_mut().entity_mut(player).insert(spot);
        }
        clear_settlement_warrant(self.world_mut(), &sentence.settlement_key, &sentence.faction);
        self.refresh_vision();

        let msg = format!(
            "You serve {days} day(s) in the yamen brig. Authorities confiscate {forfeited} [Stolen] item(s), return {returned} personal item(s), pull the sealing needles, and release you to the square."
        );
        if record {
            self.push_replay(ReplayCommand::ServeBrigSentence);
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Unlock an adjacent `PrisonDoor` silently using a carried `iron_prison_key`.
    pub fn use_prison_master_key(&mut self) -> Result<String, String> {
        self.use_prison_master_key_inner(true)
    }

    pub(crate) fn use_prison_master_key_inner(&mut self, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if !player_has_item_kind(self.world(), player, "iron_prison_key") {
            return Err("You need a yamen spirit-iron master key to unlock the bars silently.".to_string());
        }
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let door = self.world().iter_entities().find_map(|er| {
            let dp = *er.get::<GridPos>()?;
            (er.get::<PrisonDoor>().is_some() && dp.chebyshev(ppos) <= 3).then_some(er.id())
        });
        let Some(door_e) = door else {
            return Err("No locked cell door is within reach.".to_string());
        };
        if self.world().get_entity(door_e).is_ok() {
            self.world_mut().despawn(door_e);
        }
        practice(self.world_mut(), player, SkillId::BreathStealth, 3);
        let msg = "Your yamen master key slides home with a whisper-quiet click! The cell bars swing open silently, recover your gear outside!".to_string();
        if record {
            self.push_replay(ReplayCommand::UsePrisonMasterKey);
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Launder `[Stolen]` tags via an adjacent Underworld Fence (`shadow_broker` / *Gaibang* Beggar).
    pub fn launder_stolen_items(&mut self, vendor_sid: u64, item_sids: &[u64]) -> Result<String, String> {
        self.launder_stolen_items_inner(vendor_sid, item_sids, true)
    }

    pub(crate) fn launder_stolen_items_inner(
        &mut self,
        vendor_sid: u64,
        item_sids: &[u64],
        record: bool,
    ) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let vendor = find_entity_by_sid(self.world(), vendor_sid).ok_or("Fence broker not found.")?;
        if !is_underworld_fence(self.world(), vendor) {
            return Err("Only an Underworld Broker or Beggars' Sect fence can launder [Stolen] provenance.".to_string());
        }
        let targets: Vec<(Entity, u64)> = self
            .world()
            .get::<Inventory>(player)
            .map(|inv| {
                inv.items
                    .iter()
                    .copied()
                    .filter_map(|e| {
                        let sid = self.world().get::<StableId>(e)?.0;
                        let is_st = self
                            .world()
                            .get::<ItemInstance>(e)
                            .is_some_and(|i| i.is_stolen());
                        if !is_st {
                            return None;
                        }
                        if !item_sids.is_empty() && !item_sids.contains(&sid) {
                            return None;
                        }
                        Some((e, launder_fee_copper(self.world(), e)))
                    })
                    .collect()
            })
            .unwrap_or_default();
        if targets.is_empty() {
            return Err("You carry no [Stolen] items matching that selection.".to_string());
        }
        let total_fee: u64 = targets.iter().map(|(_, f)| *f).sum();
        let have = self
            .world()
            .get::<Wallet>(player)
            .map_or(0, |w| w.total_copper_value());
        let paid = self
            .world_mut()
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.pay_copper_value(total_fee));
        if !paid {
            return Err(format!("Need {total_fee}c to scrub hallmarks off {} item(s) (you carry {have}c).", targets.len()));
        }
        if let Some(mut vw) = self.world_mut().get_mut::<Wallet>(vendor) {
            vw.receive_copper_value(total_fee);
        }
        let count = targets.len();
        for (ie, _) in targets {
            if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(ie) {
                inst.stolen_from = None;
            }
        }
        practice(self.world_mut(), player, SkillId::SilverTongue, 2);
        let vname = label(self.world(), vendor).0;
        let msg = format!(
            "{vname} files away old sect hallmarks and stamps clean provenance onto {count} item(s) for {total_fee}c!"
        );
        if record {
            self.push_replay(ReplayCommand::LaunderStolenItems {
                vendor_sid,
                item_sids: item_sids.to_vec(),
            });
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Take an ancient `stone_stele_rubbing` from an adjacent stele/mirror/altar.
    pub fn take_stele_rubbing(&mut self, target_sid: u64) -> Result<String, String> {
        self.take_stele_rubbing_inner(target_sid, true)
    }

    pub(crate) fn take_stele_rubbing_inner(&mut self, target_sid: u64, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let ent = find_entity_by_sid(self.world(), target_sid).ok_or("No stele or altar there.")?;
        let tpos = self
            .world()
            .get::<GridPos>(ent)
            .copied()
            .ok_or("Target has no position.")?;
        if ppos.chebyshev(tpos) > 1 {
            return Err("Stand directly beside the stele or altar to press an ink-rubbing.".to_string());
        }
        let ok_source = self
            .world()
            .get::<PlacedFurniture>(ent)
            .is_some_and(|pf| is_stele_rubbing_source(&pf.def_id))
            || self
                .world()
                .get::<ItemKind>(ent)
                .is_some_and(|k| k.0 == "sword_scar_stele");
        if !ok_source {
            return Err("That object bears no carved inscription worth rubbing.".to_string());
        }

        // Free with blank_jade_slip, else 5c lampblack paper.
        let used_slip = self
            .world()
            .get::<Inventory>(player)
            .and_then(|inv| {
                inv.items
                    .iter()
                    .copied()
                    .find(|&e| self.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "blank_jade_slip"))
            });
        if let Some(slip) = used_slip {
            if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                inv.items.retain(|&x| x != slip);
            }
            if self.world().get_entity(slip).is_ok() {
                self.world_mut().despawn(slip);
            }
        } else if !self
            .world_mut()
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.pay_copper_value(5))
        {
            return Err("Need 5c for lampblack & rice-paper (or 1 blank jade slip) to take a rubbing.".to_string());
        }

        if let Some(rub) = spawn_standard_item(self.world_mut(), "stone_stele_rubbing")
            && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
        {
            inv.items.push(rub);
        }
        practice(self.world_mut(), player, SkillId::TalismanInscription, 2);
        let tname = label(self.world(), ent).0;
        let msg = format!("You press damp rice-paper against the {tname} and lift an ancient stele ink-rubbing!");
        if record {
            self.push_replay(ReplayCommand::TakeSteleRubbing(target_sid));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Consume 1 `stone_stele_rubbing` to forge a `2.4×`-value counterfeit `ItemHistory` on an owned item.
    pub fn forge_counterfeit_relic(&mut self, item_sid: u64) -> Result<String, String> {
        self.forge_counterfeit_relic_inner(item_sid, true)
    }

    pub(crate) fn forge_counterfeit_relic_inner(
        &mut self,
        item_sid: u64,
        record: bool,
    ) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let target = find_entity_by_sid(self.world(), item_sid).ok_or("Item not found.")?;
        let owned = self
            .world()
            .get::<Inventory>(player)
            .is_some_and(|inv| inv.items.contains(&target));
        if !owned {
            return Err("Carry the item unequipped in your pack to forge ancient provenance.".to_string());
        }
        if self.world().get::<ItemKind>(target).is_some_and(|k| k.0 == "stone_stele_rubbing") {
            return Err("Select a relic, weapon, or trinket to stamp, not the rubbing itself.".to_string());
        }
        let rubbing = self
            .world()
            .get::<Inventory>(player)
            .and_then(|inv| {
                inv.items
                    .iter()
                    .copied()
                    .find(|&e| self.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "stone_stele_rubbing"))
            })
            .ok_or("Need an ancient stele ink-rubbing (take one from any stele, mirror, or altar).")?;
        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
            inv.items.retain(|&x| x != rubbing);
        }
        if self.world().get_entity(rubbing).is_ok() {
            self.world_mut().despawn(rubbing);
        }

        let (creator, forged_year, era_name) = {
            let ws = self.world().resource::<WorldState>();
            let fig = ws
                .history
                .figures
                .first()
                .map_or("Ancient Sword-Patriarch Xuan", |f| f.name.as_str());
            let yr = ws.history.current_year.saturating_sub(180).max(1);
            (fig.to_string(), yr, ws.history.active_era_name().to_string())
        };
        if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(target) {
            inst.history = Some(ItemHistory {
                artifact_title: Some(format!("'Ancient' {creator} Relic")),
                creator: creator.clone(),
                forged_year,
                era_name: era_name.clone(),
                past_owners: vec![creator.clone()],
                notable_kills: vec!["Sealed inside ancient ruins (inked seal)".to_string()],
                provenance_events: vec![format!("Yr {forged_year} ({era_name}): Inscribed with authentic-looking stele seal.")],
            });
            inst.counterfeit = true;
            inst.counterfeit_exposed = false;
            inst.unappraised = false;
        }
        practice(self.world_mut(), player, SkillId::TalismanInscription, 4);
        practice(self.world_mut(), player, SkillId::Appraisal, 2);
        let iname = display_name(self.world(), target);
        let msg = format!(
            "Masterful forgery! Pressed {creator}'s stele seal onto {iname}, worth ~2.4× until exposed by a sharp scholar!"
        );
        if record {
            self.push_replay(ReplayCommand::ForgeCounterfeitRelic(item_sid));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Appraise ANY item (player-owned OR on a nearby vendor stall!), exposing vendor counterfeits.
    pub fn appraise_any_item(&mut self, item_sid: u64) -> Result<String, String> {
        self.appraise_any_item_inner(item_sid, true)
    }

    pub(crate) fn appraise_any_item_inner(&mut self, item_sid: u64, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let item_e = find_entity_by_sid(self.world(), item_sid).ok_or("Item not found.")?;
        let app_lv = skill_level(self.world(), player, SkillId::Appraisal);
        let vig_lv = skill_level(self.world(), player, SkillId::DivineVigilance);
        let app_pwr = effective_skill_power(app_lv) + effective_skill_power(vig_lv) / 2;

        let (was_unappraised, is_fake, already_exposed) = self
            .world()
            .get::<ItemInstance>(item_e)
            .map_or((false, false, false), |i| {
                (i.unappraised, i.counterfeit, i.counterfeit_exposed)
            });

        let mut newly_exposed = false;
        if is_fake && !already_exposed && (app_pwr >= 10 || app_lv >= 8) {
            if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(item_e) {
                inst.counterfeit_exposed = true;
                inst.unappraised = false;
            }
            newly_exposed = true;
            practice(self.world_mut(), player, SkillId::Appraisal, 6);
        } else if was_unappraised {
            // Check player's normal appraise_item path if player owns it.
            let is_owned = self
                .world()
                .get::<Inventory>(player)
                .is_some_and(|i| i.items.contains(&item_e));
            if is_owned {
                return self.appraise_item_inner(item_sid, record);
            }
            if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(item_e) {
                inst.unappraised = false;
            }
            practice(self.world_mut(), player, SkillId::Appraisal, 3);
        } else {
            practice(self.world_mut(), player, SkillId::Appraisal, 2);
        }

        let nm = display_name(self.world(), item_e);
        let msg = if newly_exposed {
            format!("AHA! Your keen Appraisal spots fresh lampblack on [{nm}], EXPOSED COUNTERFEIT (value slashed 80%)!")
        } else if is_fake && already_exposed {
            format!("[{nm}] is already exposed as a counterfeit antique.")
        } else {
            let base_val = item_def(self.world(), item_e).map_or(0, |d| d.value);
            format!("Appraised [{nm}]: genuine craftsmanship (base est. {base_val}c).")
        };
        if record {
            self.push_replay(ReplayCommand::AppraiseAnyItem(item_sid));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Muffle or decoy-ring a nearby `town_alarm_gong` or `sect_bell_tower`.
    pub(crate) fn alarm_gong_action_inner(
        &mut self,
        fe: Entity,
        fpos: GridPos,
        def_id: &str,
        owner_faction: Option<&str>,
        act: FurnitureAction,
    ) -> String {
        let Some(player) = self.player() else {
            return "No active protagonist.".to_string();
        };
        let Some(fsid) = self.world().get::<StableId>(fe).map(|s| s.0) else {
            return "Broken gong.".to_string();
        };
        let now = self.world().resource::<GameTime>().ticks;
        match act {
            FurnitureAction::MuffleAlarmGong => {
                if is_gong_muffled(self.world(), fsid) {
                    return "This alarm gong is already wedged with damp silk and silenced.".to_string();
                }
                let has_cloth = player_has_item_kind(self.world(), player, "cloth_bolt")
                    || player_has_item_kind(self.world(), player, "raw_spirit_silk");
                let st = skill_level(self.world(), player, SkillId::BreathStealth) as i32;
                let ft = skill_level(self.world(), player, SkillId::FurnaceTamer) as i32;
                let wit = self
                    .world()
                    .get::<PersonaStats>(player)
                    .map_or(50, |p| p.wit as i32);
                let roll = self.world_mut().resource_mut::<SimRng>().range_inclusive(1, 20);
                let dc = if def_id == "sect_bell_tower" { 16 } else { 12 };
                let total = roll + st * 3 + ft * 2 + wit / 5 + if has_cloth { 10 } else { 0 };
                let msg = if total >= dc {
                    self.world_mut()
                        .resource_mut::<CrimeJusticeState>()
                        .muffled_gongs
                        .insert(fsid, now + 180);
                    practice(self.world_mut(), player, SkillId::BreathStealth, 3);
                    if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(fe)
                        && !dn.0.contains("[Muffled]")
                    {
                        dn.0 = format!("{} [Muffled]", dn.0);
                    }
                    "You wedge damp silk and moss inside the rim, the alarm gong is silenced for 180 turns! (Stealth +3)".to_string()
                } else {
                    let fac = owner_faction
                        .map(str::to_string)
                        .unwrap_or_else(|| current_settlement_faction(self.world()));
                    let _ = report_witnessed_crime(self, &fac, fpos, "Tampering with alarm gong", 15, 1);
                    format!("Your hand slips with a dull scrape ({total} vs DC {dc}), watchmen glance suspiciously toward the gong!")
                };
                crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_CRIME_OR_STEALTH);
                msg
            }
            FurnitureAction::RingAlarmGong => {
                if is_gong_muffled(self.world(), fsid) {
                    return "Thud... the muffled gong gives off only a weak leather bump.".to_string();
                }
                let fac = owner_faction
                    .map(str::to_string)
                    .unwrap_or_else(|| current_settlement_faction(self.world()));
                let key = current_settlement_key(self.world());
                {
                    let mut cj = self.world_mut().resource_mut::<CrimeJusticeState>();
                    let l = cj.ledgers.entry(key).or_insert_with(|| SettlementCrimeLedger {
                        faction: fac.clone(),
                        ..Default::default()
                    });
                    l.last_crime_pos = Some(fpos);
                    if l.alert == AlertLevel::Calm {
                        l.alert = AlertLevel::Suspicious;
                        l.cooldown_ticks = AlertLevel::Suspicious.default_cooldown();
                    }
                }
                // Pull nearby guards' home/attention toward the decoy gong!
                let guards: Vec<Entity> = self
                    .world()
                    .iter_entities()
                    .filter(|er| {
                        er.get::<Dead>().is_none()
                            && er.get::<NeutralAi>().is_some()
                            && er.get::<CreatureKind>().is_some_and(|k| constable_tier_of(&k.0) > 0)
                            && er.get::<GridPos>().is_some_and(|p| p.chebyshev(fpos) <= 18)
                    })
                    .map(|er| er.id())
                    .collect();
                for ge in guards {
                    if let Ok(mut em) = self.world_mut().get_entity_mut(ge) {
                        em.insert(AutoTravel(Some(fpos)));
                    }
                }
                let framed_msgs = trigger_hot_potato_frisk(self.world_mut(), fpos);
                let mut out = "BOOOONG! You strike the alarm gong as a decoy, nearby watchmen rush toward the sound!".to_string();
                if !framed_msgs.is_empty() {
                    out.push(' ');
                    out.push_str(&framed_msgs.join(" "));
                }
                out
            }
            _ => String::new(),
        }
    }

    /// Expose a player's attempted sale of `[Stolen]` goods to an orthodox merchant.
    pub fn peddle_stolen_to_vendor(&mut self, vendor_sid: u64, item_sid: u64) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let vendor = find_entity_by_sid(self.world(), vendor_sid).ok_or("Merchant not found.")?;
        let item_e = find_entity_by_sid(self.world(), item_sid).ok_or("Item not found.")?;
        let is_fence = is_underworld_fence(self.world(), vendor);
        if is_fence {
            return self.execute_batch_trade(vendor_sid, &[], &[item_sid]);
        }
        let origin = self
            .world()
            .get::<ItemInstance>(item_e)
            .and_then(|i| i.stolen_from.clone())
            .ok_or("That item is not marked [Stolen].")?;
        let vfac = self
            .world()
            .get::<Faction>(vendor)
            .map(|f| f.0.clone())
            .unwrap_or_else(|| current_settlement_faction(self.world()));
        let vname = capitalize(&label(self.world(), vendor).0);
        let vpos = self.world().get::<GridPos>(vendor).copied().unwrap_or(GridPos::new(1, 1));
        if crate::social::has_memory(self.world(), vendor) {
            remember(self.world_mut(), vendor, player, "tried to sell me stolen goods", -15, true);
        }
        let sev = if origin == vfac { 2 } else { 1 };
        let alarm_msg = report_witnessed_crime(self, &vfac, vpos, "Possession of stolen goods", 35, sev);
        let msg = format!("{vname} recoils: \"This bears stolen hallmarks! Guards!\" {alarm_msg}");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Read-only helper returning whether player carries a `stone_stele_rubbing`.
    pub fn player_has_stele_rubbing(&mut self) -> bool {
        self.player()
            .is_some_and(|p| player_has_item_kind(self.world(), p, "stone_stele_rubbing"))
    }

    /// Reverse-pickpocket: slip an unlocked carried item silently into an adjacent NPC's sleeve.
    pub fn plant_item_on_target(&mut self, npc_sid: u64, item_sid: u64) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let npc = find_entity_by_sid(self.world(), npc_sid).ok_or("Target is no longer here.")?;
        if self.world().get::<Dead>(npc).is_some() {
            return Err("Cannot plant items on a corpse.".to_string());
        }
        let npos = self.world().get::<GridPos>(npc).copied().ok_or("Target has no position.")?;
        if ppos.chebyshev(npos) > 1 {
            return Err("Step directly beside them to slip an item into their sleeve.".to_string());
        }
        let item_e = find_entity_by_sid(self.world(), item_sid).ok_or("Item not found in your pack.")?;
        let in_bag = self
            .world()
            .get::<Inventory>(player)
            .is_some_and(|inv| inv.items.contains(&item_e));
        if !in_bag {
            return Err("Only unequipped carried items can be planted.".to_string());
        }
        if crate::storage_stacking::item_locked(self.world(), item_e) {
            return Err("Unlock that item before planting it.".to_string());
        }
        if self.world().get::<ItemInstance>(item_e).is_some_and(|i| i.bound_to.is_some()) {
            return Err("Blood-bound treasures refuse to slip into another's sleeve.".to_string());
        }
        if self.world().resource::<crate::family::ClanState>().heirlooms.contains(&item_sid) {
            return Err("Clan heirlooms cannot be planted as evidence.".to_string());
        }
        let pp_lv = skill_level(self.world(), player, SkillId::Pickpocketing) as i32;
        let st_lv = skill_level(self.world(), player, SkillId::BreathStealth) as i32;
        let wit = self.world().get::<PersonaStats>(player).map_or(50, |p| p.wit as i32);
        let t_vig = skill_level(self.world(), npc, SkillId::DivineVigilance) as i32;
        let t_realm = self
            .world()
            .get::<Cultivation>(npc)
            .and_then(|c| self.content().realms.get(&c.realm))
            .map_or(0, |r| r.order as i32);
        let chance = (58 + pp_lv * 2 + st_lv + (wit - 40) / 5 - t_vig * 2 - t_realm * 6).clamp(15, 95) as u32;
        let roll = self.world_mut().resource_mut::<SimRng>().range_inclusive(1, 100) as u32;
        let tname = label(self.world(), npc).0;
        let iname = crate::items::display_name(self.world(), item_e);
        if roll <= chance {
            if let Some(mut pinv) = self.world_mut().get_mut::<Inventory>(player) {
                pinv.items.retain(|&x| x != item_e);
            }
            if let Some(mut ninv) = self.world_mut().get_mut::<Inventory>(npc) {
                ninv.items.push(item_e);
            } else {
                self.world_mut()
                    .entity_mut(npc)
                    .insert(Inventory { items: vec![item_e], ..Default::default() });
            }
            practice(self.world_mut(), player, SkillId::Pickpocketing, 4);
            practice(self.world_mut(), player, SkillId::BreathStealth, 2);
            let msg = format!(
                "Slipped {iname} silently into {tname}'s sleeve! Ring an alarm gong to watch constables frisk them."
            );
            crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_CRIME_OR_STEALTH);
            push_log(self.world_mut(), msg.clone());
            Ok(msg)
        } else {
            let t_fac = self
                .world()
                .get::<Faction>(npc)
                .map(|f| f.0.clone())
                .unwrap_or_else(|| current_settlement_faction(self.world()));
            if crate::social::has_memory(self.world(), npc) {
                remember(self.world_mut(), npc, player, "tried to plant contraband on me", -15, false);
            }
            let alarm = report_witnessed_crime(self, &t_fac, ppos, "Reverse-Pickpocket Tampering", 15, 1);
            let msg = format!("Caught! {tname} grabs your wrist as you try to slip {iname} in. {alarm}");
            push_log(self.world_mut(), msg.clone());
            Err(msg)
        }
    }
}

/// Hot-Potato Arrest: when an alarm gong rings, frisk nearby non-constable NPCs carrying `[Stolen]` or counterfeit goods.
pub fn trigger_hot_potato_frisk(world: &mut World, gong_pos: GridPos) -> Vec<String> {
    let player_sid = world
        .iter_entities()
        .find_map(|er| er.contains::<DirectPlayerControl>().then(|| er.get::<StableId>().map(|s| s.0)))
        .flatten();
    let day = world.resource::<GameTime>().day() as u32;
    let suspects: Vec<(Entity, u64, String, Vec<Entity>)> = world
        .iter_entities()
        .filter_map(|er| {
            let e = er.id();
            if er.contains::<DirectPlayerControl>() || er.get::<Dead>().is_some() {
                return None;
            }
            let kind = er.get::<CreatureKind>().map(|k| k.0.as_str()).unwrap_or("");
            if constable_tier_of(kind) > 0 {
                return None;
            }
            if er.get::<GridPos>().is_none_or(|p| p.chebyshev(gong_pos) > 14) {
                return None;
            }
            let inv = er.get::<Inventory>()?;
            let bad: Vec<Entity> = inv
                .items
                .iter()
                .copied()
                .filter(|&it| {
                    world
                        .get::<ItemInstance>(it)
                        .is_some_and(|i| i.is_stolen() || i.counterfeit)
                })
                .collect();
            if bad.is_empty() {
                return None;
            }
            let sid = er.get::<StableId>().map_or(0, |s| s.0);
            let name = label(world, e).0;
            Some((e, sid, name, bad))
        })
        .collect();

    let mut out = Vec::new();
    for (ne, nsid, nname, bad_items) in suspects {
        if let Some(mut inv) = world.get_mut::<Inventory>(ne) {
            inv.items.retain(|it| !bad_items.contains(it));
        }
        for it in bad_items {
            if world.get_entity(it).is_ok() {
                world.despawn(it);
            }
        }
        world
            .entity_mut(ne)
            .remove::<HostileAi>()
            .insert((NeutralAi, CombatStatus { stunned_turns: 25, rooted_turns: 25 }));
        world.resource_mut::<CrimeJusticeState>().framed_arrests = world
            .resource::<CrimeJusticeState>()
            .framed_arrests
            .saturating_add(1);
        let oath_ok = player_sid.is_some_and(|psid| {
            world
                .resource::<crate::oaths::OathLedger>()
                .has_non_aggression(psid, nsid, day)
        });
        let oath_note = if oath_ok {
            crate::titles_epithets::award_player_epithet(world, "hot_potato_framer");
            " (Your literal Heart-Demon Oath stays 100% unbroken!)"
        } else {
            ""
        };
        let msg = format!(
            "Constables tackle {nname} after finding contraband tucked in their sleeve!{oath_note}"
        );
        push_log(world, msg.clone());
        world
            .resource_mut::<ScenePopupQueue>()
            .push_toast(msg.clone(), "warn");
        out.push(msg);
    }
    out
}

pub fn clear_settlement_warrant(world: &mut World, settlement_key: &str, faction: &str) {
    if let Some(l) = world
        .resource_mut::<CrimeJusticeState>()
        .ledgers
        .get_mut(settlement_key)
    {
        l.alert = AlertLevel::Calm;
        l.cooldown_ticks = 0;
        l.unmasked_heat_copper = 0;
        l.masked_heat_copper = 0;
        l.charges.clear();
        l.shutters_locked = false;
        l.reinforcements_spawned_tier = 0;
        l.bounty_posted = false;
        l.last_crime_pos = None;
    }
    lock_or_unlock_faction_shutters(world, faction, false);
    calm_local_guards(world, faction);
}
