//! M9 Commerce: periodic settlement shop restocking, orthodox sect merit exchanges,
//! and multi-round black-market auctions with consignments, intimidation, winner stalking,
//! and post-auction road ambushes.
//!
//! All randomness flows deterministically through [`SimRng`] using [`streams::COMMERCE`]
//! and ordered [`BTreeMap`]s (never `HashMap`) so local combat/mapgen RNG is untouched.

use crate::components::*;
use crate::content::{ContentRegistry, ItemCategory, Tier};
use crate::dungeon::Dungeon;
use crate::grid::{GridPos, TileMap};
use crate::items::{carried_weight, currency_kind_of, display_name, effective_capacity, item_def, spawn_standard_item, stat_percent};
use crate::names;
use crate::nemesis::{NemesisBoard, NemesisMark};
use crate::persona_stats::PersonaStats;
use crate::portrait;
use crate::rng::{RngState, SimRng, WorldSeed, streams};
use crate::save::{EntitySave, ReplayCommand, save_entity, spawn_entities};
use crate::sect::SectState;
use crate::sim::{ActiveBiome, NextStableId, Simulation};
use crate::skills::LearnedSkills;
use crate::social::{add_reputation, reputation_of};
use crate::systems::{GameTime, label, push_log, push_log_seen};
use crate::world_sim::WorldState;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// One curated orthodox reward available in the Sect Merit Exchange.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectMeritOffer {
    pub item_id: &'static str,
    pub name: &'static str,
    pub merit_cost: i32,
    pub min_rep: i32,
}

const SECT_MERIT_OFFERS: [SectMeritOffer; 14] = [
    SectMeritOffer { item_id: "qi_gathering_pill", name: "Qi Gathering Pill", merit_cost: 10, min_rep: 0 },
    SectMeritOffer { item_id: "meridian_mending_pill", name: "Meridian-Mending Pill", merit_cost: 18, min_rep: 0 },
    SectMeritOffer { item_id: "ancestral_spirit_tablet", name: "Ancestral Spirit Tablet", merit_cost: 25, min_rep: 0 },
    SectMeritOffer { item_id: "sealing_cage_flag", name: "Crimson Sealing-Array Flag", merit_cost: 32, min_rep: 5 },
    SectMeritOffer { item_id: "meridian_sealing_chains", name: "Spirit-Iron Meridian Chains", merit_cost: 40, min_rep: 5 },
    SectMeritOffer { item_id: "heaven_opening_pill", name: "Heaven-Opening Pill", merit_cost: 45, min_rep: 10 },
    SectMeritOffer { item_id: "storage_pouch", name: "Heaven-and-Earth Storage Pouch", merit_cost: 65, min_rep: 10 },
    SectMeritOffer { item_id: "weeping_jade_sutra", name: "Weeping Jade Sutra", merit_cost: 75, min_rep: 15 },
    SectMeritOffer { item_id: "tribulation_ward_jade", name: "Substitute Soul-Ward Jade", merit_cost: 85, min_rep: 20 },
    SectMeritOffer { item_id: "azure_cloud_manual", name: "Azure Cloud Sutra", merit_cost: 120, min_rep: 25 },
    SectMeritOffer {
        item_id: "jade_lotus_rebirth_pill",
        name: "Nine-Turn Jade Lotus Rebirth Pill",
        merit_cost: 150,
        min_rep: 30,
    },
    SectMeritOffer {
        item_id: "earth_grounding_ward_talisman",
        name: "Earth-Grounding Tribulation Talisman",
        merit_cost: 42,
        min_rep: 10,
    },
    SectMeritOffer {
        item_id: "nine_heavens_aegis_talisman",
        name: "Nine-Heavens Aegis Talisman",
        merit_cost: 110,
        min_rep: 25,
    },
    SectMeritOffer {
        item_id: "substitute_fate_scapegoat_talisman",
        name: "Fate-Substitute Scapegoat Talisman",
        merit_cost: 240,
        min_rep: 45,
    },
];

/// Static catalog of orthodox sect merit rewards.
pub fn sect_merit_catalog() -> &'static [SectMeritOffer] {
    &SECT_MERIT_OFFERS
}


pub mod auctions;
pub use auctions::*;
pub mod auction_hall;
pub use auction_hall::*;

/// Per-merchant daily bargaining state for the split-pane Trade Studio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HaggleSession {
    pub day: u32,
    pub discount_pct: i32,
    pub patience: i32,
    pub rolls: u8,
}

impl HaggleSession {
    pub fn fresh(day: u32) -> Self {
        Self { day, discount_pct: 0, patience: 100, rolls: 0 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CounterfeitBoomerang {
    pub buyer_name: String,
    pub nemesis_id: Option<u64>,
    pub lot_title: String,
    pub price_paid: u64,
    pub trigger_day: u32,
}

/// Persistent commerce state: merchant restock days, daily haggles, sect merit, active auction, and road ambush flag.
#[derive(Resource, Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CommerceState {
    pub last_restock_day: BTreeMap<u64, u32>,
    #[serde(default)]
    pub haggles: BTreeMap<u64, HaggleSession>,
    pub sect_merit: i32,
    pub auction: Option<AuctionSession>,
    pub pending_robbery: Option<PendingAuctionRobbery>,
    #[serde(default)]
    pub pending_counterfeit_boomerangs: Vec<CounterfeitBoomerang>,
}

/// Current day's [`HaggleSession`] for `merchant` (returns a fresh 100%-patience session if none today).
pub fn haggle_session_for(world: &World, merchant: Entity) -> HaggleSession {
    let cur_day = world.resource::<GameTime>().day() as u32;
    let Some(sid) = world.get::<StableId>(merchant).map(|s| s.0) else {
        return HaggleSession::fresh(cur_day);
    };
    world
        .get_resource::<CommerceState>()
        .and_then(|cs| cs.haggles.get(&sid).copied())
        .filter(|h| h.day == cur_day)
        .unwrap_or_else(|| HaggleSession::fresh(cur_day))
}

/// Today's active haggle discount percentage (`0` when no bargain has been rolled today),
/// plus active Street Epithet modifier, Tianji Face discount, and Imperial Decree tariff.
pub fn active_haggle_discount(world: &World, merchant: Entity) -> i32 {
    let base = haggle_session_for(world, merchant).discount_pct;
    let epi_bonus = world
        .iter_entities()
        .find_map(|er| er.contains::<DirectPlayerControl>().then_some(er.id()))
        .map_or(0, |p| crate::titles_epithets::active_epithet_modifiers(world, p).trade_discount_pct);
    let tianji_bonus = world
        .get_resource::<crate::tianji_scrolls::TianjiState>()
        .map_or(0, |t| t.merchant_face_discount_pct);
    let decree_delta = world
        .get_resource::<crate::world_depth::WorldDepthState>()
        .map_or(0, |wd| wd.active_decree.price_delta_pct());
    // Higher decree price delta lowers discount (raises buy price).
    (base + epi_bonus + tianji_bonus - decree_delta).clamp(-30, 40)
}


// ---------------------------------------------------------------------------
// Local ECS & item helpers
// ---------------------------------------------------------------------------

fn add_unified_sect_merit(world: &mut World, gain: i32) -> i32 {
    ensure_commerce_resource(world);
    let mut legacy = 0u32;
    if let Some(mut cs) = world.get_resource_mut::<CommerceState>()
        && cs.sect_merit > 0
    {
        legacy = cs.sect_merit as u32;
        cs.sect_merit = 0;
    }
    if let Some(mut pol) = world.get_resource_mut::<crate::sect_politics::SectPoliticsState>() {
        pol.merit = pol.merit.saturating_add(legacy).saturating_add(gain.max(0) as u32);
        pol.merit as i32
    } else {
        let mut cs = world.resource_mut::<CommerceState>();
        cs.sect_merit = cs.sect_merit.saturating_add(gain);
        cs.sect_merit
    }
}

fn spend_unified_sect_merit(world: &mut World, cost: i32) {
    ensure_commerce_resource(world);
    let mut legacy = 0u32;
    if let Some(mut cs) = world.get_resource_mut::<CommerceState>()
        && cs.sect_merit > 0
    {
        legacy = cs.sect_merit as u32;
        cs.sect_merit = 0;
    }
    let c = cost.max(0) as u32;
    if let Some(mut pol) = world.get_resource_mut::<crate::sect_politics::SectPoliticsState>() {
        pol.merit = pol.merit.saturating_add(legacy).saturating_sub(c);
    } else {
        let mut cs = world.resource_mut::<CommerceState>();
        cs.sect_merit = cs.sect_merit.saturating_sub(cost);
    }
}

pub(super) fn ensure_commerce_resource(world: &mut World) {
    if world.get_resource::<CommerceState>().is_none() {
        world.insert_resource(CommerceState::default());
    }
}

pub(super) fn alloc_stable_id(world: &mut World) -> StableId {
    let mut next = world.resource_mut::<NextStableId>();
    next.0 += 1;
    StableId(next.0)
}

pub(super) fn place_item_on_ground(world: &mut World, item: Entity, pos: GridPos) {
    if let Ok(mut e) = world.get_entity_mut(item) {
        e.insert(pos);
    }
}

pub(super) fn give_item_to_inventory_or_ground(world: &mut World, actor: Entity, item: Entity) -> bool {
    if let Ok(mut e) = world.get_entity_mut(item) {
        e.remove::<GridPos>();
    }
    let weight = item_def(world, item).map_or(0.0, |d| d.weight);
    let can_carry = world.get::<Inventory>(actor).is_some()
        && carried_weight(world, actor) + weight <= effective_capacity(world, actor) + 1e-4;
    if can_carry && let Some(mut inv) = world.get_mut::<Inventory>(actor) {
        inv.items.push(item);
        return true;
    }
    let pos = world.get::<GridPos>(actor).copied().unwrap_or_default();
    place_item_on_ground(world, item, pos);
    false
}

pub(super) fn item_base_value(world: &World, item: Entity) -> Option<u64> {
    if currency_kind_of(world, item).is_some() {
        return None;
    }
    if let Some(sid) = world.get::<StableId>(item).map(|s| s.0)
        && world.resource::<crate::family::ClanState>().heirlooms.contains(&sid)
    {
        return None;
    }
    if let Some(inst) = world.get::<ItemInstance>(item)
        && inst.bound_to.is_some()
    {
        return None;
    }
    let def = item_def(world, item)?;
    if def.value == 0 {
        return None;
    }
    let pct = stat_percent(world, item, None).max(25) as u64;
    let mut val = (def.value as u64 * pct + 50) / 100;
    if world.get::<ItemInstance>(item).is_some_and(|i| i.is_broken()) {
        val = (val / 2).max(1);
    }
    Some(val.max(2))
}

pub(super) fn player_entity(world: &mut World) -> Option<Entity> {
    world
        .query_filtered::<(Entity, &StableId), With<DirectPlayerControl>>()
        .iter(world)
        .min_by_key(|(_, id)| **id)
        .map(|(e, _)| e)
}

pub(super) fn realm_order_of(world: &World, e: Entity) -> u32 {
    let reg = world.resource::<ContentRegistry>();
    world.get::<Cultivation>(e).and_then(|c| reg.realms.get(&c.realm)).map_or(0, |r| r.order)
}

pub(super) fn occupied_positions(world: &mut World) -> BTreeSet<GridPos> {
    world
        .query_filtered::<&GridPos, (With<BlocksMovement>, Without<Dead>)>()
        .iter(world)
        .copied()
        .collect()
}

pub(super) fn find_interior_walkable_tile(world: &mut World, rng: &mut SimRng) -> Option<GridPos> {
    let occupied = occupied_positions(world);
    let map = world.resource::<TileMap>();
    let (w, h) = (map.width(), map.height());
    let interior: Vec<GridPos> = map
        .iter()
        .filter(|(p, t)| {
            t.is_walkable()
                && p.x > 1
                && p.x + 2 < w
                && p.y > 1
                && p.y + 2 < h
                && !occupied.contains(p)
        })
        .map(|(p, _)| p)
        .collect();
    if !interior.is_empty() {
        let idx = rng.below(interior.len() as u32) as usize;
        return Some(interior[idx]);
    }
    let fallback: Vec<GridPos> = map
        .iter()
        .filter(|(p, t)| t.is_walkable() && !occupied.contains(p))
        .map(|(p, _)| p)
        .collect();
    if fallback.is_empty() {
        None
    } else {
        Some(fallback[rng.below(fallback.len() as u32) as usize])
    }
}

/// Spawn a creature directly onto `&mut World` using an explicit `COMMERCE` RNG stream.
pub(super) fn spawn_world_creature(
    world: &mut World,
    creature_id: &str,
    pos: GridPos,
    rng: &mut SimRng,
    force_hostile: bool,
) -> Option<Entity> {
    let def = world.resource::<ContentRegistry>().creatures.get(creature_id)?.clone();
    let seed = world.resource::<WorldSeed>().0;
    let id = alloc_stable_id(world);
    let personal_name = def.name_pool.as_ref().and_then(|pool_id| {
        let pool = world.resource::<ContentRegistry>().name_pools.get(pool_id)?.clone();
        Some(names::generate(&pool, rng))
    });
    let body = {
        let reg = world.resource::<ContentRegistry>();
        Body {
            parts: def
                .body
                .as_ref()
                .and_then(|plan| reg.body_plans.get(plan))
                .map(|plan| plan.parts.iter().map(BodyPart::from_def).collect())
                .unwrap_or_default(),
        }
    };

    let mut e = world.spawn((
        (
            id,
            CreatureKind(def.id.clone()),
            DisplayName(personal_name.clone().unwrap_or_else(|| def.name.clone())),
            Appearance { glyph: def.glyph, palette_index: def.palette_index.0, sprite: def.sprite.clone() },
            pos,
        ),
        (
            Energy { current: 0, speed: def.speed },
            Health { current: def.max_hp, max: def.max_hp },
            Combat { damage: def.damage, accuracy: def.accuracy, armor: def.armor },
            Faction(def.faction.clone()),
            Vision { radius: def.sight_radius },
        ),
        (BlocksMovement, Intent::default(), AutoTravel::default(), Viewshed::default()),
        (body, Inventory { items: Vec::new(), capacity: def.carry_capacity }, Wallet::default(), LearnedSkills::default()),
    ));

    if force_hostile || def.ai == crate::content::AiKind::Hostile {
        e.insert(HostileAi);
    } else if def.ai == crate::content::AiKind::Neutral {
        e.insert((NeutralAi, Home(pos)));
    }
    if personal_name.is_some() {
        e.insert(ProperName);
    }
    let creature = e.id();

    if def.name_pool.is_some() {
        let reg = world.resource::<ContentRegistry>().clone();
        let mut p_rng = portrait::persona_rng(seed, id);
        let age = def.age.unwrap_or(crate::content::IntRange { min: 18, max: 60 });
        let persona = portrait::roll_persona(&mut p_rng, age);
        let traits = portrait::roll_traits(&reg, &mut p_rng, 2);
        let root = portrait::roll_spirit_root(&reg, &mut p_rng, false);
        let face = portrait::generate(&reg, persona, &mut p_rng);
        let physique = if !force_hostile && def.ai == crate::content::AiKind::Neutral && p_rng.chance(18) {
            portrait::roll_physique(&reg, &mut p_rng)
        } else {
            None
        };
        let is_npc_cultivator = def.realm.as_deref().is_some_and(|r| r != "mortal");
        let final_root = if is_npc_cultivator && root.as_deref() == Some("no_root") {
            let mut organ_rng = portrait::persona_rng(seed ^ 0x096A_0001, id);
            portrait::roll_spirit_root(&reg, &mut organ_rng, true).or(root)
        } else {
            root
        };
        let mut em = world.entity_mut(creature);
        em.insert((persona, PersonalityTraits(traits), RomancePref::default()));
        if let Some(r) = final_root {
            em.insert(SpiritRoot(r));
        }
        if let Some(phys) = physique {
            em.insert(InnatePhysiques(vec![phys]));
        } else {
            em.insert(InnatePhysiques::default());
        }
        if let Some(face) = face {
            em.insert(face);
        }
    }

    let realm = {
        let reg = world.resource::<ContentRegistry>();
        def.realm
            .as_ref()
            .and_then(|r| reg.realms.get(r))
            .or_else(|| reg.lowest_realm())
            .cloned()
    };
    if let Some(realm) = realm {
        let core_grade = (realm.order >= 4).then(|| {
            let mut core_rng = portrait::persona_rng(seed ^ 0xC04E_0003, id);
            core_rng.range_inclusive(2, 6) as u8
        });
        world.entity_mut(creature).insert((
            Cultivation {
                realm: realm.id.clone(),
                stage: 0,
                progress: 0,
                method: def.method.clone(),
                breakthrough_aid: 0,
                heart_demon: 0,
                karma: 0,
                golden_core_grade: core_grade,
                pill_repeats: BTreeMap::new(),
                last_spar_day: 0,
                last_train_day: 0,
            },
            Qi { current: realm.max_qi, max: realm.max_qi },
            Techniques(def.techniques.clone()),
            Mutations::default(),
            ThreePaths::default(),
            DaoMastery::default(),
        ));
    }

    for start in &def.equipment {
        if start.chance >= 100 || rng.chance(start.chance) {
            let equip_kind = world
                .resource::<ContentRegistry>()
                .items
                .get(&start.item)
                .and_then(|d| d.equip.clone())
                .unwrap_or_default();
            if let Some(item) = spawn_standard_item(world, &start.item) {
                let mut placed = false;
                if let Some(mut body) = world.get_mut::<Body>(creature)
                    && let Some(part) = body.parts.iter_mut().find(|p| p.kind == equip_kind && !p.internal && p.equipped.is_none())
                {
                    part.equipped = Some(item);
                    placed = true;
                }
                if !placed && let Some(mut inv) = world.get_mut::<Inventory>(creature) {
                    inv.items.push(item);
                }
            }
        }
    }
    for start in &def.inventory {
        if start.chance >= 100 || rng.chance(start.chance) {
            if let Some(ck) = CurrencyKind::from_item_id(&start.item) {
                if let Some(mut w) = world.get_mut::<Wallet>(creature) {
                    w.add(ck, 1);
                }
            } else if let Some(item) = spawn_standard_item(world, &start.item)
                && let Some(mut inv) = world.get_mut::<Inventory>(creature)
            {
                inv.items.push(item);
            }
        }
    }
    crate::cultivation::recompute_stats(world, creature);
    if let Some(mut hp) = world.get_mut::<Health>(creature) {
        hp.current = hp.max;
    }
    if let Some(mut qi) = world.get_mut::<Qi>(creature) {
        qi.current = qi.max;
    }
    Some(creature)
}

// ---------------------------------------------------------------------------
// 3. Shop Restocking
// ---------------------------------------------------------------------------

fn curated_pool_for_role(kind: &str) -> (&'static [&'static str], &'static [&'static str]) {
    match kind {
        "merchant" => (
            &[],
            &[
                "meat_bun",
                "minor_healing_pill",
                "qi_gathering_pill",
                "spirit_stone",
                "whetstone",
                "storage_pouch",
                "water_gourd",
                "bamboo_hat",
                "spirit_umbrella",
                "rustic_breathing_manual",
                "earth_grounding_ward_talisman",
            ],
        ),
        "herbalist" => (
            &[],
            &[
                "minor_healing_pill",
                "bone_knitting_salve",
                "meridian_mending_pill",
                "jade_marrow_cleansing_pill",
                "soul_cleansing_incense",
                "blood_ginseng",
                "spirit_herb_seed",
                "lingzhi_spore_packet",
                "frost_lotus_seed",
                "lingzhi",
                "qi_gathering_pill",
            ],
        ),
        "blacksmith" => (
            &["meridian_sealing_chains"],
            &[
                "meridian_sealing_chains",
                "whetstone",
                "bronze_prosthetic_arm",
                "spirit_iron_ore",
                "bronze_pill_furnace",
                "spirit_iron_jian",
                "notched_dao",
                "ironwood_jian",
                "constable_iron_spear",
                "hemp_fist_wraps",
                "leather_bracers",
                "cloth_travel_leggings",
                "straw_sandals",
                "hemp_rope_sash",
                "copper_ward_ring",
                "azure_cloud_jian",
                "black_wind_blood_dao",
                "vajra_copper_gauntlets",
                "cloud_step_boots",
                "spirit_gathering_band",
                "frost_jade_jian",
                "imperial_brigandine",
            ],
        ),
        "shadow_broker" => (
            &["corpse_refining_talisman", "meridian_sealing_chains"],
            &[
                "corpse_refining_talisman",
                "meridian_sealing_chains",
                "mid_spirit_stone",
                "beast_contract_talisman",
                "sealing_cage_flag",
                "trap_array_flag",
                "earth_fire_essence",
                "blood_tempering_pill",
                "earth_grounding_ward_talisman",
                "nine_heavens_aegis_talisman",
            ],
        ),
        _ => (&[], &[]),
    }
}

/// Ensure black-market hubs have a live `"shadow_broker"` and restock settlement merchants
/// every 3 days with fresh coin/stones and 1–3 curated role items.
pub fn restock_settlement_merchants(world: &mut World) {
    ensure_commerce_resource(world);
    let seed = world.resource::<WorldSeed>().0;
    let cur_day = world.resource::<GameTime>().day() as u32;
    let biome = world.get_resource::<ActiveBiome>().map(|b| b.0.clone()).unwrap_or_default();
    let floor = world.get_resource::<Dungeon>().map_or(0, |d| d.floor);

    if floor == 0 && matches!(biome.as_str(), "market_town" | "black_wind_stronghold" | "jade_imperial_capital") {
        let has_broker = world
            .query_filtered::<&CreatureKind, Without<Dead>>()
            .iter(world)
            .any(|k| k.0 == "shadow_broker");
        if !has_broker {
            let mut rng = SimRng::derive(seed ^ (cur_day as u64).wrapping_mul(0x517C_C1B7_2722_0A95), streams::COMMERCE);
            let curtain_pos = world.iter_entities().find_map(|er| {
                if er.get::<PlacedFurniture>().is_some_and(|pf| pf.def_id == "auction_velvet_curtain") {
                    er.get::<GridPos>().copied()
                } else {
                    None
                }
            });
            let near_curtain = curtain_pos.and_then(|cp| {
                let map = world.resource::<TileMap>();
                let mut best: Option<GridPos> = None;
                for dy in -2i32..=2 {
                    for dx in -2i32..=2 {
                        let p = GridPos::new(cp.x + dx, cp.y + dy);
                        if p == cp || !map.in_bounds(p) || !map.is_walkable(p) || map.get(p).is_water() {
                            continue;
                        }
                        let blocked = world.iter_entities().any(|er| {
                            er.get::<Dead>().is_none()
                                && er.get::<GridPos>().copied() == Some(p)
                                && er.get::<BlocksMovement>().is_some()
                        });
                        if !blocked {
                            best = Some(p);
                            break;
                        }
                    }
                    if best.is_some() {
                        break;
                    }
                }
                best
            });
            if let Some(pos) = near_curtain.or_else(|| find_interior_walkable_tile(world, &mut rng)) {
                let _ = spawn_world_creature(world, "shadow_broker", pos, &mut rng, false);
            }
        }
    }

    let mut merchants: Vec<(u64, Entity, String)> = {
        let mut q = world.query_filtered::<(Entity, &StableId, &CreatureKind), (With<NeutralAi>, Without<Dead>)>();
        q.iter(world)
            .filter(|(_, _, k)| matches!(k.0.as_str(), "merchant" | "herbalist" | "blacksmith" | "shadow_broker"))
            .map(|(e, sid, k)| (sid.0, e, k.0.clone()))
            .collect()
    };
    merchants.sort_by_key(|(sid, _, _)| *sid);

    for (sid, entity, kind) in merchants {
        let should_restock = {
            let cs = world.resource::<CommerceState>();
            match cs.last_restock_day.get(&sid) {
                None => true,
                Some(&prev) => cur_day >= prev.saturating_add(3),
            }
        };
        if !should_restock {
            continue;
        }

        // Top up Wallet minimums.
        if world.get::<Wallet>(entity).is_none() {
            world.entity_mut(entity).insert(Wallet::default());
        }
        if let Some(mut w) = world.get_mut::<Wallet>(entity) {
            match kind.as_str() {
                "merchant" => {
                    w.copper = w.copper.max(150);
                    w.low_stones = w.low_stones.max(6);
                }
                "shadow_broker" => {
                    w.copper = w.copper.max(220);
                    w.low_stones = w.low_stones.max(10);
                }
                "herbalist" | "blacksmith" => {
                    w.copper = w.copper.max(60);
                    w.low_stones = w.low_stones.max(3);
                }
                _ => {}
            }
        }

        // Replenish 1-3 curated role items if missing (`Inventory` count < 8).
        let existing: Vec<String> = world
            .get::<Inventory>(entity)
            .map(|inv| {
                inv.items
                    .iter()
                    .filter_map(|e| world.get::<ItemKind>(*e).map(|k| k.0.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let inv_count = existing.len();
        if inv_count < 8 {
            let room = 8 - inv_count;
            let mut rng = SimRng::derive(
                seed ^ sid.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (cur_day as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9),
                streams::COMMERCE,
            );
            let (mandatory, pool) = curated_pool_for_role(&kind);
            let existing_set: BTreeSet<&str> = existing.iter().map(String::as_str).collect();

            let mut missing_mandatory: Vec<&str> = mandatory
                .iter()
                .copied()
                .filter(|id| !existing_set.contains(id) && world.resource::<ContentRegistry>().items.contains_key(*id))
                .collect();
            let mut missing_other: Vec<&str> = pool
                .iter()
                .copied()
                .filter(|id| {
                    !existing_set.contains(id)
                        && !missing_mandatory.contains(id)
                        && world.resource::<ContentRegistry>().items.contains_key(*id)
                })
                .collect();

            let target_count = rng.range_inclusive(1, 3).max(missing_mandatory.len().min(3) as i32) as usize;
            let max_add = target_count.min(room);
            let mut to_spawn: Vec<&str> = Vec::new();
            for id in missing_mandatory.drain(..) {
                if to_spawn.len() >= max_add {
                    break;
                }
                to_spawn.push(id);
            }
            while to_spawn.len() < max_add && !missing_other.is_empty() {
                let idx = rng.below(missing_other.len() as u32) as usize;
                to_spawn.push(missing_other.remove(idx));
            }

            for (idx, item_id) in to_spawn.into_iter().enumerate() {
                if let Some(item_e) = spawn_standard_item(world, item_id) {
                    // Tag occasional mystery antique (45% secretly counterfeit!) on broker/merchant stalls.
                    if idx == 0
                        && matches!(kind.as_str(), "shadow_broker" | "merchant")
                        && rng.chance(if kind == "shadow_broker" { 50 } else { 25 })
                        && let Some(mut inst) = world.get_mut::<ItemInstance>(item_e)
                    {
                        inst.unappraised = true;
                        if rng.chance(45) {
                            inst.counterfeit = true;
                            inst.counterfeit_exposed = false;
                        }
                    }
                    if let Some(mut inv) = world.get_mut::<Inventory>(entity) {
                        inv.items.push(item_e);
                    }
                }
            }
        }

        world.resource_mut::<CommerceState>().last_restock_day.insert(sid, cur_day);
    }
}

// ---------------------------------------------------------------------------
// 4. Sect Merit System
// ---------------------------------------------------------------------------

/// Award orthodox sect merit (+3..=+25) when a `DirectPlayerControl` character slays
/// bandits, undead, heart demons, or nemeses.
pub(crate) fn award_kill_merit(world: &mut World, killer: Entity, victim: Entity) {
    if world.get::<DirectPlayerControl>(killer).is_none() {
        return;
    }
    let is_nemesis = world.get::<NemesisMark>(victim).is_some();
    let faction = world.get::<Faction>(victim).map(|f| f.0.as_str()).unwrap_or("");
    let is_evil_faction = matches!(
        faction,
        "black_wind_bandits" | "bandits" | "undead" | "heart_demons" | "blood_saber_cult"
    );
    if !is_nemesis && !is_evil_faction {
        return;
    }

    let order = realm_order_of(world, victim) as i32;
    let mut gain = 3 + order * 3;
    if is_nemesis {
        let rank_bonus = world
            .get::<NemesisMark>(victim)
            .and_then(|m| world.resource::<NemesisBoard>().get(m.0).map(|r| r.rank as i32 * 2))
            .unwrap_or(0);
        gain += 8 + rank_bonus;
    }
    if world.get::<crate::dungeon::RealmGuardian>(victim).is_some() {
        gain += 8;
    }
    let gain = gain.clamp(3, 25);

    ensure_commerce_resource(world);
    let total = add_unified_sect_merit(world, gain);
    let (vname, _) = label(world, victim);
    push_log_seen(
        world,
        &[killer],
        format!("Slaying {vname} earns +{gain} Orthodox Sect Merit (total {total})."),
    );
}

fn sect_participant(world: &mut World) -> Option<Entity> {
    player_entity(world).or_else(|| {
        let pid = world.resource::<SectState>().patriarch_id?;
        world
            .query_filtered::<(Entity, &StableId), Without<Dead>>()
            .iter(world)
            .find(|(_, sid)| sid.0 == pid)
            .map(|(e, _)| e)
    })
}

impl Simulation {
    /// Days remaining until `merchant_sid`'s next 3-day caravan restock.
    pub fn restock_days_remaining(&self, merchant_sid: u64) -> u32 {
        let cur_day = self.world().resource::<GameTime>().day() as u32;
        let last = self
            .world()
            .get_resource::<CommerceState>()
            .and_then(|cs| cs.last_restock_day.get(&merchant_sid).copied())
            .unwrap_or(cur_day);
        3u32.saturating_sub(cur_day.saturating_sub(last).min(3))
    }

    /// Roll a deterministic bargaining attempt with `merchant_sid` for the current day.
    pub fn roll_merchant_haggle(&mut self, merchant_sid: u64) -> Result<String, String> {
        ensure_commerce_resource(self.world_mut());
        let player = player_entity(self.world_mut()).ok_or("No active protagonist.")?;
        let merchant = self
            .world()
            .iter_entities()
            .find_map(|er| er.get::<StableId>().is_some_and(|s| s.0 == merchant_sid).then_some(er.id()))
            .ok_or("Merchant not found nearby.")?;
        if !crate::interact::can_trade_entities(self.world(), player, merchant) {
            return Err("They are not willing to bargain with you.".to_string());
        }
        if !crate::interact::in_trade_reach(self.world(), player, merchant) {
            return Err("Step closer to the merchant or their market stall counter.".to_string());
        }
        let (mname, _) = label(self.world(), merchant);
        let cur_day = self.world().resource::<GameTime>().day() as u32;
        let mut h = haggle_session_for(self.world(), merchant);
        if h.patience <= 15 {
            return Err(format!(
                "{}'s patience is exhausted ({}%), come back tomorrow.",
                crate::systems::capitalize(&mname),
                h.patience
            ));
        }

        let seed = self.seed();
        let mut rng = SimRng::derive(
            seed ^ merchant_sid.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ ((cur_day as u64) << 16) ^ (h.rolls as u64 + 1),
            streams::COMMERCE,
        );
        let silver = self
            .world()
            .get::<LearnedSkills>(player)
            .map_or(0, |s| s.level(crate::skills::SkillId::SilverTongue)) as i32;
        let appraisal = self
            .world()
            .get::<LearnedSkills>(player)
            .map_or(0, |s| s.level(crate::skills::SkillId::Appraisal)) as i32;
        let presence = self
            .world()
            .get::<PersonaStats>(player)
            .map_or(50i32, |ps| ps.presence as i32);
        let op = crate::interact::opinion(self.world(), merchant, player);
        let chance = (42 + silver * 2 + appraisal + op / 3 + (presence - 50) / 5 + (h.patience - 50) / 3).clamp(20, 90) as u32;

        h.rolls = h.rolls.saturating_add(1);
        let msg = if rng.chance(chance) {
            let gain = rng.range_inclusive(4, 8) + (appraisal / 20).min(4);
            h.discount_pct = (h.discount_pct + gain).clamp(-10, 25);
            h.patience = (h.patience - rng.range_inclusive(18, 25)).max(0);
            crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::SilverTongue, 1);
            crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::Appraisal, 1);
            format!(
                "Haggle succeeded! +{gain}% better rate (now {}% discount, patience {}%).",
                h.discount_pct, h.patience
            )
        } else {
            h.patience = (h.patience - rng.range_inclusive(28, 38)).max(0);
            if h.patience == 0 {
                h.discount_pct = h.discount_pct.min(-5);
                if crate::social::has_memory(self.world(), merchant) {
                    crate::social::remember(self.world_mut(), merchant, player, "pestered me at the stall", -4, true);
                }
                format!(
                    "{} snaps their abacus shut! Patience exhausted (5% surcharge applied today).",
                    crate::systems::capitalize(&mname)
                )
            } else {
                format!(
                    "{} waves away your counter-offer (patience {}%).",
                    crate::systems::capitalize(&mname),
                    h.patience
                )
            }
        };
        self.world_mut().resource_mut::<CommerceState>().haggles.insert(merchant_sid, h);
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_STALL_HAGGLE_OR_CART);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Atomically settle a combined Buy + Sell shopping cart with net copper difference.
    pub fn execute_batch_trade(
        &mut self,
        merchant_sid: u64,
        buy_sids: &[u64],
        sell_sids: &[u64],
    ) -> Result<String, String> {
        ensure_commerce_resource(self.world_mut());
        let player = player_entity(self.world_mut()).ok_or("No active protagonist.")?;
        let merchant = self
            .world()
            .iter_entities()
            .find_map(|er| er.get::<StableId>().is_some_and(|s| s.0 == merchant_sid).then_some(er.id()))
            .ok_or("Merchant not found nearby.")?;
        if !crate::interact::can_trade_entities(self.world(), player, merchant) {
            return Err("They refuse to trade right now.".to_string());
        }
        if !crate::interact::in_trade_reach(self.world(), player, merchant) {
            return Err("Step closer to the merchant or their market stall counter.".to_string());
        }

        let buy_set: BTreeSet<u64> = buy_sids.iter().copied().filter(|&s| s != 0).collect();
        let sell_set: BTreeSet<u64> = sell_sids.iter().copied().filter(|&s| s != 0).collect();
        if buy_set.is_empty() && sell_set.is_empty() {
            return Err("Your trade cart is empty.".to_string());
        }

        let (mname, _) = label(self.world(), merchant);
        let mut buy_items: Vec<(Entity, u64, f32)> = Vec::with_capacity(buy_set.len());
        let mut sell_items: Vec<(Entity, u64, f32)> = Vec::with_capacity(sell_set.len());
        let mut buy_total = 0u64;
        let mut sell_total = 0u64;
        let mut buy_wt = 0.0f32;
        let mut sell_wt = 0.0f32;

        {
            let world = self.world();
            let minv = world.get::<Inventory>(merchant).ok_or("Merchant has no stall inventory.")?;
            for sid in &buy_set {
                let Some(item) = minv
                    .items
                    .iter()
                    .copied()
                    .find(|&e| world.get::<StableId>(e).is_some_and(|s| s.0 == *sid))
                else {
                    return Err("One of the queued stall items is no longer available.".to_string());
                };
                let def = item_def(world, item).ok_or("An item in the buy cart cannot be bought.")?;
                let price = crate::interact::buy_price_copper(world, player, merchant, item)
                    .ok_or("An item in the buy cart is not for sale.")?;
                buy_total = buy_total.saturating_add(price);
                buy_wt += def.weight;
                buy_items.push((item, price, def.weight));
            }

            let pinv = world.get::<Inventory>(player).ok_or("No pack inventory available.")?;
            for sid in &sell_set {
                let Some(item) = pinv
                    .items
                    .iter()
                    .copied()
                    .find(|&e| world.get::<StableId>(e).is_some_and(|s| s.0 == *sid))
                else {
                    return Err("One of the queued pack items is no longer in your bag.".to_string());
                };
                if crate::storage_stacking::item_locked(world, item) {
                    return Err(format!(
                        "{} is [LOCKED], unlock it before selling.",
                        display_name(world, item)
                    ));
                }
                if world.get::<ItemInstance>(item).is_some_and(|i| i.is_stolen())
                    && !crate::crime_justice::is_underworld_fence(world, merchant)
                {
                    return Err(format!(
                        "{} refuses hot [STOLEN] goods ({}), visit a Shadow Broker or reforge it!",
                        crate::systems::capitalize(&mname),
                        display_name(world, item)
                    ));
                }
                let def = item_def(world, item).ok_or("An item in the sell cart cannot be sold.")?;
                let price = crate::interact::sell_price_copper(world, player, merchant, item)
                    .ok_or("Merchant has no interest in one of your queued items.")?;
                sell_total = sell_total.saturating_add(price);
                sell_wt += def.weight;
                sell_items.push((item, price, def.weight));
            }

            let projected_wt = carried_weight(world, player) - sell_wt + buy_wt;
            if projected_wt > effective_capacity(world, player) + 1e-4 {
                return Err(format!(
                    "Pack too heavy after trade ({projected_wt:.1}/{:.1} wt).",
                    effective_capacity(world, player)
                ));
            }
        }

        let mut exposed_fake: Option<(Entity, i32, i32)> = None;
        for (item, _, _) in &sell_items {
            let is_fake = self
                .world()
                .get::<ItemInstance>(*item)
                .is_some_and(|i| i.is_unexposed_counterfeit());
            if is_fake {
                let dc = crate::crime_justice::scholar_appraisal_dc(self.world(), merchant);
                let ins = crate::skills::effective_skill_power(crate::skills::skill_level(self.world(), player, crate::skills::SkillId::TalismanInscription));
                let slv = crate::skills::effective_skill_power(crate::skills::skill_level(self.world(), player, crate::skills::SkillId::SilverTongue));
                let app = crate::skills::effective_skill_power(crate::skills::skill_level(self.world(), player, crate::skills::SkillId::Appraisal)) / 2;
                let roll = self.world_mut().resource_mut::<SimRng>().range_inclusive(1, 20);
                let score = ins + slv + app + roll;
                if score < dc {
                    exposed_fake = Some((*item, score, dc));
                    break;
                }
                crate::cultivation::add_heart_demon(self.world_mut(), player, 2, -3);
            }
        }
        if let Some((fake_e, score, dc)) = exposed_fake {
            if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(fake_e) {
                inst.counterfeit_exposed = true;
            }
            let mpos = self.world().get::<GridPos>(merchant).copied().unwrap_or(GridPos::new(1, 1));
            let mfac = self.world().get::<Faction>(merchant).map(|f| f.0.clone()).unwrap_or_default();
            let _ = crate::crime_justice::report_witnessed_crime(self, &mfac, mpos, "Peddling counterfeit antique", 30, 1);
            return Err(format!(
                "FAKE! {} spots fresh ink on the forged stele seal ({score} vs DC {dc}), sale aborted and watchmen alerted!",
                crate::systems::capitalize(&mname)
            ));
        }

        if buy_total > sell_total {
            let net_due = buy_total - sell_total;
            let p_have = self.world().get::<Wallet>(player).map_or(0, |w| w.total_copper_value());
            if p_have < net_due
                || !self.world_mut().get_mut::<Wallet>(player).is_some_and(|mut w| w.pay_copper_value(net_due))
            {
                return Err(format!("Need {net_due}c net to settle this cart (you carry {p_have}c)."));
            }
            if let Some(mut mw) = self.world_mut().get_mut::<Wallet>(merchant) {
                mw.receive_copper_value(net_due);
            }
        } else if sell_total > buy_total {
            let net_gain = sell_total - buy_total;
            let m_have = self.world().get::<Wallet>(merchant).map_or(0, |w| w.total_copper_value());
            if m_have < net_gain
                || !self.world_mut().get_mut::<Wallet>(merchant).is_some_and(|mut w| w.pay_copper_value(net_gain))
            {
                return Err(format!(
                    "{} only has {m_have}c left to pay the {net_gain}c balance.",
                    crate::systems::capitalize(&mname)
                ));
            }
            if let Some(mut pw) = self.world_mut().get_mut::<Wallet>(player) {
                pw.receive_copper_value(net_gain);
            }
        }

        let mfac = self
            .world()
            .get::<Faction>(merchant)
            .map_or_else(|| "emerald_market".to_string(), |f| f.0.clone());
        for (item, _, wt) in &sell_items {
            if let Some(exp) = self.world().get::<ItemInstance>(*item).and_then(|i| i.mirage_expires_day) {
                let iname = display_name(self.world(), *item);
                self.world_mut()
                    .resource_mut::<crate::ecology_phenomena::EcologyPhenomenaState>()
                    .mirage_sand_victims
                    .push((mfac.clone(), iname, exp));
            }
            if let Some(mut pinv) = self.world_mut().get_mut::<Inventory>(player) {
                pinv.items.retain(|&e| e != *item);
            }
            let room = effective_capacity(self.world(), merchant) - carried_weight(self.world(), merchant);
            if room + 1e-4 >= *wt {
                if let Some(mut minv) = self.world_mut().get_mut::<Inventory>(merchant) {
                    minv.items.push(*item);
                }
            } else if let Ok(ent) = self.world_mut().get_entity_mut(*item) {
                ent.despawn();
            }
        }
        for (item, _, _) in &buy_items {
            if let Some(mut minv) = self.world_mut().get_mut::<Inventory>(merchant) {
                minv.items.retain(|&e| e != *item);
            }
            if let Some(mut pinv) = self.world_mut().get_mut::<Inventory>(player) {
                pinv.items.push(*item);
            }
        }

        let xp = (buy_items.len() + sell_items.len()).min(4) as u32;
        if xp > 0 {
            crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::SilverTongue, xp);
        }
        if crate::social::has_memory(self.world(), merchant) {
            crate::social::remember(self.world_mut(), merchant, player, "traded fairly with me", 2, false);
        }
        let net_txt = if buy_total > sell_total {
            format!("paid -{}c net", buy_total - sell_total)
        } else if sell_total > buy_total {
            format!("received +{}c net", sell_total - buy_total)
        } else {
            "even barter (0c net)".to_string()
        };
        let msg = format!(
            "Settled cart with {mname}: bought {}, sold {} ({net_txt}).",
            buy_items.len(),
            sell_items.len()
        );
        self.world_mut()
            .resource_mut::<crate::scene_popups::ScenePopupQueue>()
            .push_toast(msg.clone(), "info");
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_STALL_HAGGLE_OR_CART);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Current orthodox sect merit balance (unified on `SectPoliticsState::merit`).
    pub fn sect_merit(&self) -> i32 {
        let legacy = self
            .world()
            .get_resource::<CommerceState>()
            .map_or(0, |c| c.sect_merit.max(0));
        let pol = self
            .world()
            .get_resource::<crate::sect_politics::SectPoliticsState>()
            .map_or(0, |p| p.merit as i32);
        pol.saturating_add(legacy)
    }

    /// Whether the player can currently access the Sect Merit Exchange (founded sect OR
    /// adjacent alive non-hostile `sect_elder`), provided karma > -35 and Azure Cloud rep > -30.
    pub fn can_use_sect_exchange(&mut self) -> Result<String, String> {
        let actor = sect_participant(self.world_mut());
        if let Some(a) = actor
            && self.world().get::<Cultivation>(a).is_some_and(|c| c.karma <= -35)
        {
            return Err("Your demonic karma (-35 or worse) bars you from the orthodox Merit Exchange.".to_string());
        }
        let rep = reputation_of(self.world(), "azure_cloud_sect");
        if rep <= -30 {
            return Err("Azure Cloud Sect refuses all dealings with you (reputation -30 or worse).".to_string());
        }

        let sect = self.world().resource::<SectState>().clone();
        if sect.founded {
            return Ok(format!("{} Merit Pavilion", sect.name));
        }

        let Some(ppos) = self.player_pos() else {
            return Err("No embodied cultivator to visit the Merit Exchange.".to_string());
        };
        let world = self.world_mut();
        let mut q = world.query_filtered::<(&GridPos, &CreatureKind, Option<&DisplayName>), (Without<Dead>, Without<HostileAi>)>();
        let elder = q
            .iter(world)
            .filter(|(pos, kind, _)| kind.0 == "sect_elder" && pos.chebyshev(ppos) <= 1)
            .min_by_key(|(pos, _, _)| pos.chebyshev(ppos))
            .map(|(_, _, dn)| dn.map_or_else(|| "Azure Cloud Elder".to_string(), |n| n.0.clone()));
        match elder {
            Some(name) => Ok(format!("{name}'s Merit Ledger")),
            None => Err("Stand beside an Azure Cloud Elder or found your own sect (F6) to access the Merit Exchange.".to_string()),
        }
    }

    /// Donate `low_stones` low-grade spirit stones from pouch for sect merit and reputation.
    pub fn sect_merit_donate_stones(&mut self, low_stones: u32) -> Result<String, String> {
        if low_stones == 0 {
            return Err("Choose at least 1 low-grade spirit stone to donate.".to_string());
        }
        let hall = self.can_use_sect_exchange()?;
        ensure_commerce_resource(self.world_mut());
        let donor = sect_participant(self.world_mut()).ok_or("No cultivator available to donate.")?;
        let have = self.world().get::<Wallet>(donor).map_or(0, |w| w.low_stones);
        if have < low_stones {
            return Err(format!("You only hold {have} low-grade spirit stone(s) in your pouch."));
        }
        let spent = self
            .world_mut()
            .get_mut::<Wallet>(donor)
            .is_some_and(|mut w| w.spend(CurrencyKind::SpiritStone, low_stones));
        if !spent {
            return Err("Unable to draw spirit stones from your pouch.".to_string());
        }

        let merit_gain = (low_stones as i32).saturating_mul(10);
        let rep_gain = (low_stones as i32).clamp(1, 5);
        add_unified_sect_merit(self.world_mut(), merit_gain);
        add_reputation(self.world_mut(), "azure_cloud_sect", rep_gain);
        let total = self.sect_merit();
        self.push_replay(ReplayCommand::SectDonateStones(low_stones));
        let msg = format!(
            "You donate {low_stones} spirit stone(s) to {hall}: +{merit_gain} merit (total {total}), +{rep_gain} Azure Cloud rep."
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Donate an unequipped carried item to the Merit Exchange. Turning in `"demonic"` manuals
    /// or harvested organs yields extra merit and `+5` karma.
    pub fn sect_merit_donate_item(&mut self, item: Entity) -> Result<String, String> {
        let hall = self.can_use_sect_exchange()?;
        ensure_commerce_resource(self.world_mut());
        let donor = sect_participant(self.world_mut()).ok_or("No cultivator available to donate.")?;
        if !self.world().get::<Inventory>(donor).is_some_and(|inv| inv.items.contains(&item)) {
            return Err("You can only donate unequipped items from your pack.".to_string());
        }
        let val = item_base_value(self.world(), item)
            .ok_or("That item cannot be donated (currency, heirlooms, and blood-bound relics are excluded).")?;
        let item_sid = self.world().get::<StableId>(item).map_or(0, |s| s.0);
        let item_name = display_name(self.world(), item);
        let (is_demonic_manual, is_organ, is_contraband) = {
            let world = self.world();
            let def = item_def(world, item);
            let inst = world.get::<ItemInstance>(item);
            let is_organ = inst.is_some_and(|i| i.organ.is_some()) || def.is_some_and(|d| d.grafts_organ);
            let is_demonic = def.is_some_and(|d| d.tags.iter().any(|t| t == "demonic"));
            let is_demonic_manual = is_demonic && def.is_some_and(|d| d.category == ItemCategory::Manual);
            let is_contraband = is_demonic || def.is_some_and(|d| d.tags.iter().any(|t| t == "contraband"));
            (is_demonic_manual, is_organ, is_contraband)
        };

        let is_purged_evil = is_demonic_manual || is_organ || is_contraband;
        let merit_gain = if is_purged_evil {
            ((val * 3) / 4).max(15) as i32
        } else {
            (val / 2).max(2) as i32
        };
        let rep_gain = if is_purged_evil { 4 } else { 2 };

        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(donor) {
            inv.items.retain(|&e| e != item);
        }
        if let Ok(ent) = self.world_mut().get_entity_mut(item) {
            ent.despawn();
        }

        add_unified_sect_merit(self.world_mut(), merit_gain);
        add_reputation(self.world_mut(), "azure_cloud_sect", rep_gain);
        let karma_note = if is_purged_evil {
            crate::cultivation::add_heart_demon(self.world_mut(), donor, 0, 5);
            " (+5 karma for surrendering forbidden wares)"
        } else {
            ""
        };
        let total = self.sect_merit();
        self.push_replay(ReplayCommand::SectDonateItem(item_sid));
        let msg = format!(
            "You surrender the {item_name} to {hall}: +{merit_gain} merit (total {total}), +{rep_gain} rep{karma_note}."
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Redeem sect merit for a curated orthodox reward from [`sect_merit_catalog`].
    pub fn sect_merit_exchange(&mut self, offer_idx: u8) -> Result<String, String> {
        let hall = self.can_use_sect_exchange()?;
        ensure_commerce_resource(self.world_mut());
        let offer = sect_merit_catalog()
            .get(offer_idx as usize)
            .copied()
            .ok_or("Unknown sect merit reward.")?;

        let rep = reputation_of(self.world(), "azure_cloud_sect");
        if rep < offer.min_rep {
            return Err(format!(
                "{} requires at least {} Azure Cloud reputation (currently {rep}).",
                offer.name, offer.min_rep
            ));
        }
        let have_merit = self.sect_merit();
        if have_merit < offer.merit_cost {
            return Err(format!(
                "Need {} sect merit for {} (you have {have_merit}).",
                offer.merit_cost, offer.name
            ));
        }

        let recipient = sect_participant(self.world_mut()).ok_or("No cultivator available to receive the reward.")?;
        let item_e = spawn_standard_item(self.world_mut(), offer.item_id)
            .ok_or_else(|| format!("Catalog item `{}` is not defined in loaded mods.", offer.item_id))?;

        spend_unified_sect_merit(self.world_mut(), offer.merit_cost);
        let in_bag = give_item_to_inventory_or_ground(self.world_mut(), recipient, item_e);
        self.push_replay(ReplayCommand::SectMeritExchange(offer_idx));
        let place_note = if in_bag { "into your pack" } else { "at your feet (pack full)" };
        let rem = self.sect_merit();
        let msg = format!(
            "Exchanged {} merit at {hall} for {} ({place_note}; {rem} merit left).",
            offer.merit_cost, offer.name
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
