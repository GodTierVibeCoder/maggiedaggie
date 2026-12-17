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

const SECT_MERIT_OFFERS: [SectMeritOffer; 11] = [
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
];

/// Static catalog of orthodox sect merit rewards.
pub fn sect_merit_catalog() -> &'static [SectMeritOffer] {
    &SECT_MERIT_OFFERS
}

/// Identity of a participant in a black-market auction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BidderId {
    Player,
    BackgroundNpc(u64),
    Nemesis(u64),
}

/// One rival cultivator or nemesis bidding inside an [`AuctionSession`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuctionBidder {
    pub id: BidderId,
    pub name: String,
    pub faction: String,
    pub rank_note: String,
    pub max_budget: u64,
    pub aggression: i32,
    pub folded: bool,
}

/// A single lot on the black-market auction block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuctionLot {
    pub title: String,
    pub category_note: String,
    pub item: EntitySave,
    pub reserve_copper: u64,
    pub contraband: bool,
    pub consigned_by_player: bool,
}

/// A house lot claimed by an NPC or Nemesis buyer (eligible for post-auction stalking).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WonLotRecord {
    pub winner_id: BidderId,
    pub winner_name: String,
    pub winner_faction: String,
    pub item: EntitySave,
    pub price_paid: u64,
    pub stalked: bool,
}

/// Armed ambush waiting for the player to step out onto the road or dungeon stairs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingAuctionRobbery {
    pub site_biome: String,
    pub nemesis_id: Option<u64>,
    pub target_item_name: String,
}

/// Active or concluded multi-round black-market auction session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuctionSession {
    pub rng: RngState,
    pub session_day: u32,
    pub site_id: u16,
    pub lots: Vec<AuctionLot>,
    pub active_lot: usize,
    pub round: u8,
    pub high_bid: u64,
    pub high_bidder: Option<BidderId>,
    pub bidders: Vec<AuctionBidder>,
    pub won_by_npcs: Vec<WonLotRecord>,
    pub finished: bool,
}

/// Persistent commerce state: merchant restock days, sect merit, active auction, and road ambush flag.
#[derive(Resource, Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CommerceState {
    pub last_restock_day: BTreeMap<u64, u32>,
    pub sect_merit: i32,
    pub auction: Option<AuctionSession>,
    pub pending_robbery: Option<PendingAuctionRobbery>,
}

/// Read-only UI projection of the current black-market auction for frontends.
#[derive(Debug, Clone, PartialEq)]
pub struct AuctionView {
    pub session_day: u32,
    pub lot_title: String,
    pub category_note: String,
    pub reserve_copper: u64,
    pub contraband: bool,
    pub consigned_by_player: bool,
    pub round: u8,
    pub high_bid: u64,
    pub high_bidder: Option<BidderId>,
    pub high_bidder_label: String,
    pub min_raise: u64,
    pub jump_bid: u64,
    pub active_lot: usize,
    pub total_lots: usize,
    pub finished: bool,
    pub player_copper: u64,
    pub consigned_count: usize,
    pub bidders: Vec<AuctionBidder>,
    pub won_by_npcs: Vec<WonLotRecord>,
    pub status_line: String,
}

// ---------------------------------------------------------------------------
// Local ECS & item helpers
// ---------------------------------------------------------------------------

fn ensure_commerce_resource(world: &mut World) {
    if world.get_resource::<CommerceState>().is_none() {
        world.insert_resource(CommerceState::default());
    }
}

fn alloc_stable_id(world: &mut World) -> StableId {
    let mut next = world.resource_mut::<NextStableId>();
    next.0 += 1;
    StableId(next.0)
}

fn place_item_on_ground(world: &mut World, item: Entity, pos: GridPos) {
    if let Ok(mut e) = world.get_entity_mut(item) {
        e.insert(pos);
    }
}

fn give_item_to_inventory_or_ground(world: &mut World, actor: Entity, item: Entity) -> bool {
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

fn item_base_value(world: &World, item: Entity) -> Option<u64> {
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

fn player_entity(world: &mut World) -> Option<Entity> {
    world
        .query_filtered::<(Entity, &StableId), With<DirectPlayerControl>>()
        .iter(world)
        .min_by_key(|(_, id)| **id)
        .map(|(e, _)| e)
}

fn realm_order_of(world: &World, e: Entity) -> u32 {
    let reg = world.resource::<ContentRegistry>();
    world.get::<Cultivation>(e).and_then(|c| reg.realms.get(&c.realm)).map_or(0, |r| r.order)
}

fn occupied_positions(world: &mut World) -> BTreeSet<GridPos> {
    world
        .query_filtered::<&GridPos, (With<BlocksMovement>, Without<Dead>)>()
        .iter(world)
        .copied()
        .collect()
}

fn find_interior_walkable_tile(world: &mut World, rng: &mut SimRng) -> Option<GridPos> {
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
fn spawn_world_creature(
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
                "rustic_breathing_manual",
            ],
        ),
        "herbalist" => (
            &[],
            &[
                "minor_healing_pill",
                "bone_knitting_salve",
                "meridian_mending_pill",
                "soul_cleansing_incense",
                "blood_ginseng",
                "spirit_herb_seed",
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

    if floor == 0 && matches!(biome.as_str(), "market_town" | "black_wind_stronghold") {
        let has_broker = world
            .query_filtered::<&CreatureKind, Without<Dead>>()
            .iter(world)
            .any(|k| k.0 == "shadow_broker");
        if !has_broker {
            let mut rng = SimRng::derive(seed ^ (cur_day as u64).wrapping_mul(0x517C_C1B7_2722_0A95), streams::COMMERCE);
            if let Some(pos) = find_interior_walkable_tile(world, &mut rng) {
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

            for item_id in to_spawn {
                if let Some(item_e) = spawn_standard_item(world, item_id)
                    && let Some(mut inv) = world.get_mut::<Inventory>(entity)
                {
                    inv.items.push(item_e);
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
    let total = {
        let mut cs = world.resource_mut::<CommerceState>();
        cs.sect_merit += gain;
        cs.sect_merit
    };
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
    /// Current orthodox sect merit balance.
    pub fn sect_merit(&self) -> i32 {
        self.world().get_resource::<CommerceState>().map_or(0, |c| c.sect_merit)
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
        self.world_mut().resource_mut::<CommerceState>().sect_merit += merit_gain;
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

        self.world_mut().resource_mut::<CommerceState>().sect_merit += merit_gain;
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

        self.world_mut().resource_mut::<CommerceState>().sect_merit -= offer.merit_cost;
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

// ---------------------------------------------------------------------------
// 5. Live Multi-Round Black-Market Auction
// ---------------------------------------------------------------------------

fn compute_lot_bids(high_bid: u64, has_bidder: bool, reserve_copper: u64) -> (u64, u64) {
    if !has_bidder {
        let min_raise = reserve_copper.max(10);
        let jump_bid = (min_raise * 140).div_ceil(100).max(min_raise + 15);
        (min_raise, jump_bid)
    } else {
        let min_raise = (high_bid * 115).div_ceil(100).max(high_bid + 5);
        let jump_bid = (high_bid * 140).div_ceil(100).max(high_bid + 15);
        (min_raise, jump_bid)
    }
}

fn bidder_label(session: &AuctionSession, id: Option<BidderId>) -> String {
    match id {
        None => "Opening Reserve".to_string(),
        Some(BidderId::Player) => "You".to_string(),
        Some(other) => session
            .bidders
            .iter()
            .find(|b| b.id == other)
            .map_or_else(|| "Unknown Bidder".to_string(), |b| b.name.clone()),
    }
}

fn make_lot_from_item(
    world: &mut World,
    item_id: &str,
    title: String,
    category_note: String,
    reserve_copper: u64,
    contraband: bool,
    organ: Option<OrganSpecimen>,
    quality_override: Option<&str>,
) -> Option<AuctionLot> {
    let item_e = spawn_standard_item(world, item_id)?;
    if let Some(mut inst) = world.get_mut::<ItemInstance>(item_e) {
        if let Some(org) = organ {
            inst.organ = Some(org);
        }
        if let Some(q) = quality_override {
            inst.quality = q.to_string();
            inst.sub_grade = 1;
        }
    }
    let sid = world.get::<StableId>(item_e).map_or(0, |s| s.0);
    let mut save = save_entity(world, sid, item_e);
    save.pos = None;
    world.despawn(item_e);
    Some(AuctionLot {
        title,
        category_note,
        item: save,
        reserve_copper,
        contraband,
        consigned_by_player: false,
    })
}

fn build_auction_lots(world: &mut World, rng: &mut SimRng) -> Vec<AuctionLot> {
    let mut lots = Vec::new();
    let pool = world.resource::<ContentRegistry>().name_pools.get("jianghu_person").cloned();
    let donor_name = |rng: &mut SimRng| -> String {
        pool.as_ref()
            .map_or_else(|| "Unfortunate Genius".to_string(), |p| names::generate(p, rng))
    };

    // Lot 1: Harvested Heavenly Spirit Root specimen.
    let heavenly_roots = [
        ("heavenly_root", "Heavenly Metal Root"),
        ("flame_heavenly_root", "Heavenly Fire Root"),
        ("azure_heavenly_root", "Heavenly Wood Root"),
    ];
    let (root_id, root_name) = heavenly_roots[rng.below(heavenly_roots.len() as u32) as usize];
    let org_root = OrganSpecimen {
        kind: OrganKind::SpiritRoot,
        payload: root_id.to_string(),
        grade: 4,
        donor_id: 990_000 + rng.below(10_000) as u64,
        donor_name: donor_name(rng),
        donor_faction: "azure_cloud_sect".to_string(),
    };
    let root_reserve = 140 + rng.range_inclusive(0, 45) as u64;
    if let Some(lot) = make_lot_from_item(
        world,
        "harvested_spirit_root",
        format!("Severed {root_name}"),
        "Contraband Organ".to_string(),
        root_reserve,
        true,
        Some(org_root),
        None,
    ) {
        lots.push(lot);
    }

    // Lot 2: Forbidden manual or Harvested Golden Core.
    if rng.chance(55) {
        let core_grade = rng.range_inclusive(1, 3) as u8;
        let org_core = OrganSpecimen {
            kind: OrganKind::GoldenCore,
            payload: format!("grade_{core_grade}"),
            grade: core_grade,
            donor_id: 990_000 + rng.below(10_000) as u64,
            donor_name: donor_name(rng),
            donor_faction: "jianghu".to_string(),
        };
        if let Some(lot) = make_lot_from_item(
            world,
            "harvested_golden_core",
            format!("Plundered Grade-{core_grade} Golden Core"),
            "Contraband Core".to_string(),
            220 + rng.range_inclusive(0, 60) as u64,
            true,
            Some(org_core),
            None,
        ) {
            lots.push(lot);
        }
    } else {
        let manual_id = if rng.chance(50) { "crimson_slaughter_manual" } else { "blood_furnace_manual" };
        let m_title = if manual_id == "crimson_slaughter_manual" {
            "Crimson-Lotus Slaughter Canon"
        } else {
            "Blood Furnace Art Manual"
        };
        if let Some(lot) = make_lot_from_item(
            world,
            manual_id,
            m_title.to_string(),
            "Forbidden Manual".to_string(),
            110 + rng.range_inclusive(0, 40) as u64,
            true,
            None,
            None,
        ) {
            lots.push(lot);
        }
    }

    // Lot 3: Contraband elixir or puppet talisman.
    let illicit = [
        ("forbidden_marrow_pill", "Forbidden Marrow-Tempering Pill", "Forbidden Pill", 160u64, true),
        ("corpse_refining_talisman", "Corpse-Refining Puppet Talisman", "Demonic Talisman", 90u64, true),
        ("crimson_core_elixir", "Crimson Nine-Turn Core Elixir", "Forbidden Elixir", 240u64, true),
    ];
    let (id3, t3, cat3, base3, contra3) = illicit[rng.below(illicit.len() as u32) as usize];
    if let Some(lot) = make_lot_from_item(
        world,
        id3,
        t3.to_string(),
        cat3.to_string(),
        base3 + rng.range_inclusive(0, 35) as u64,
        contra3,
        None,
        None,
    ) {
        lots.push(lot);
    }

    // Optional Lot 4: Spirit/Earth treasure or manual.
    if rng.chance(70) {
        let rare = [
            ("spirit_iron_jian", "Fine Spirit-Iron Jian", "Spirit Weapon", 140u64, false, Some("fine")),
            ("jade_storage_ring", "Azure Jade Spatial Ring", "Spatial Relic", 320u64, false, None),
            ("blood_furnace_manual", "Blood Furnace Art Manual", "Forbidden Manual", 95u64, true, None),
            ("heavy_iron_halberd", "Fine Spirit-Iron Halberd", "Spirit Polearm", 105u64, false, Some("fine")),
        ];
        let (id4, t4, cat4, base4, contra4, q4) = rare[rng.below(rare.len() as u32) as usize];
        if let Some(lot) = make_lot_from_item(
            world,
            id4,
            t4.to_string(),
            cat4.to_string(),
            base4 + rng.range_inclusive(0, 30) as u64,
            contra4,
            None,
            q4,
        ) {
            lots.push(lot);
        }
    }

    lots
}

fn build_auction_bidders(world: &World, rng: &mut SimRng) -> Vec<AuctionBidder> {
    let mut bidders = Vec::new();
    let reg = world.resource::<ContentRegistry>();
    let mortal_realms: Vec<&str> = reg
        .realm_ladder()
        .into_iter()
        .filter(|r| r.tier == Tier::Mortal)
        .map(|r| r.name.as_str())
        .collect();

    // Up to 2 active Nemeses first.
    let mut nemeses = world.resource::<NemesisBoard>().ranked();
    nemeses.retain(|r| r.is_active());
    nemeses.sort_by(|a, b| b.knows_player.cmp(&a.knows_player).then(b.grudge.cmp(&a.grudge)).then(a.id.cmp(&b.id)));
    for rec in nemeses.into_iter().take(2) {
        bidders.push(AuctionBidder {
            id: BidderId::Nemesis(rec.id),
            name: rec.title(),
            faction: rec.faction.clone(),
            rank_note: format!("Nemesis Lv {} (Grudge {})", rec.level, rec.grudge),
            max_budget: 230 + rec.rank as u64 * 120 + rec.level as u64 * 25 + rng.range_inclusive(25, 110) as u64,
            aggression: 5 + rec.rank as i32 + if rec.knows_player { 2 } else { 0 },
            folded: false,
        });
    }

    // Fill to 3-4 bidders from living WorldState.npcs.
    let target_total = rng.range_inclusive(3, 4) as usize;
    let mut living_npcs: Vec<_> = world
        .resource::<WorldState>()
        .npcs
        .iter()
        .filter(|n| n.alive)
        .cloned()
        .collect();
    living_npcs.sort_by_key(|n| n.id);
    while bidders.len() < target_total && !living_npcs.is_empty() {
        let idx = rng.below(living_npcs.len() as u32) as usize;
        let npc = living_npcs.remove(idx);
        let rname = mortal_realms.get(npc.realm_idx).copied().unwrap_or("Cultivator");
        let wealth_bonus = world
            .resource::<WorldState>()
            .factions
            .get(&npc.faction)
            .map_or(20, |f| f.wealth.max(0) as u64);
        bidders.push(AuctionBidder {
            id: BidderId::BackgroundNpc(npc.id),
            name: npc.name,
            faction: npc.faction,
            rank_note: format!("{rname} (Age {})", npc.age),
            max_budget: 170 + npc.realm_idx as u64 * 105 + wealth_bonus + rng.range_inclusive(20, 100) as u64,
            aggression: rng.range_inclusive(2, 8),
            folded: false,
        });
    }

    // Fallback synthetic rogue bidders if a hand-built sandbox has empty WorldState.npcs.
    let mut synth_idx = 0u64;
    let pool = reg.name_pools.get("jianghu_person");
    while bidders.len() < 3 {
        synth_idx += 1;
        let name = pool.map_or_else(|| format!("Masked Guest #{synth_idx}"), |p| names::generate(p, rng));
        bidders.push(AuctionBidder {
            id: BidderId::BackgroundNpc(900_000 + synth_idx),
            name,
            faction: "jianghu".to_string(),
            rank_note: "Veiled Rogue Cultivator".to_string(),
            max_budget: 220 + rng.range_inclusive(30, 160) as u64,
            aggression: rng.range_inclusive(3, 7),
            folded: false,
        });
    }

    bidders
}

/// Run one NPC/Nemesis counter-bidding step. Returns an optional log line describing any rival bid.
fn advance_auction_round(session: &mut AuctionSession, jump_shock: bool) -> Option<String> {
    if session.finished || session.active_lot >= session.lots.len() {
        return None;
    }
    let mut rng = SimRng::from_state(session.rng);
    let reserve = session.lots[session.active_lot].reserve_copper;

    if jump_shock {
        let cur_high = session.high_bid;
        for b in &mut session.bidders {
            if b.folded {
                continue;
            }
            if b.max_budget < cur_high
                || (b.aggression <= 4 && b.max_budget < (cur_high * 130) / 100)
                || (b.aggression <= 3 && rng.chance(55))
            {
                b.folded = true;
            }
        }
    }

    let (min_next, jump_next) = compute_lot_bids(session.high_bid, session.high_bidder.is_some(), reserve);

    let mut chosen_idx: Option<usize> = None;
    let mut best_score = -1i64;
    for (idx, b) in session.bidders.iter_mut().enumerate() {
        if b.folded || session.high_bidder == Some(b.id) {
            continue;
        }
        if b.max_budget < min_next {
            b.folded = true;
            continue;
        }
        let will_bid = if session.high_bidder.is_none() {
            true
        } else {
            let pct = (35 + b.aggression * 8).clamp(25, 95) as u32;
            rng.chance(pct)
        };
        if will_bid {
            let score = (b.max_budget as i64) + (b.aggression as i64 * 25) + rng.range_inclusive(0, 40) as i64;
            if score > best_score {
                best_score = score;
                chosen_idx = Some(idx);
            }
        }
    }

    let msg = if let Some(idx) = chosen_idx {
        let b = &session.bidders[idx];
        let bid = if b.aggression >= 7 && b.max_budget >= jump_next && rng.chance(25) {
            jump_next
        } else {
            min_next
        };
        let b_id = b.id;
        let b_name = b.name.clone();
        session.high_bid = bid;
        session.high_bidder = Some(b_id);
        for other in &mut session.bidders {
            if other.id != b_id && other.max_budget < bid {
                other.folded = true;
            }
        }
        Some(format!("{b_name} raises a jade plaque: {bid}c!"))
    } else {
        None
    };

    session.rng = rng.state();
    msg
}

impl Simulation {
    /// Whether the player is in a black-market hub (`market_town` / `black_wind_stronghold` surface)
    /// or standing adjacent (`<= 1`) to a living neutral `"shadow_broker"`.
    pub fn in_auction_hub(&mut self) -> bool {
        let biome_ok = matches!(self.world().resource::<ActiveBiome>().0.as_str(), "market_town" | "black_wind_stronghold")
            && self.current_floor() == 0;
        if biome_ok {
            return true;
        }
        let Some(ppos) = self.player_pos() else {
            return false;
        };
        let world = self.world_mut();
        let mut q = world.query_filtered::<(&GridPos, &CreatureKind), (Without<Dead>, Without<HostileAi>)>();
        q.iter(world).any(|(pos, k)| k.0 == "shadow_broker" && pos.chebyshev(ppos) <= 1)
    }

    /// UI projection of the active or concluded black-market auction, if any.
    pub fn auction_view(&mut self) -> Option<AuctionView> {
        let player_copper = player_entity(self.world_mut())
            .and_then(|p| self.world().get::<Wallet>(p).map(|w| w.total_copper_value()))
            .unwrap_or(0);
        let session = self.world().get_resource::<CommerceState>()?.auction.as_ref()?;
        let total_lots = session.lots.len();
        let consigned_count = session.lots.iter().filter(|l| l.consigned_by_player).count();
        if session.finished || session.active_lot >= total_lots {
            return Some(AuctionView {
                session_day: session.session_day,
                lot_title: "Auction Concluded".to_string(),
                category_note: String::new(),
                reserve_copper: 0,
                contraband: false,
                consigned_by_player: false,
                round: session.round,
                high_bid: 0,
                high_bidder: None,
                high_bidder_label: "Gavel Fallen".to_string(),
                min_raise: 0,
                jump_bid: 0,
                active_lot: total_lots,
                total_lots,
                finished: true,
                player_copper,
                consigned_count,
                bidders: session.bidders.clone(),
                won_by_npcs: session.won_by_npcs.clone(),
                status_line: format!(
                    "Today's auction is finished ({} NPC-won lot(s) eligible to track).",
                    session.won_by_npcs.iter().filter(|w| !w.stalked).count()
                ),
            });
        }

        let lot = &session.lots[session.active_lot];
        let (min_raise, jump_bid) = compute_lot_bids(session.high_bid, session.high_bidder.is_some(), lot.reserve_copper);
        let high_bidder_label = bidder_label(session, session.high_bidder);
        let active_rivals = session.bidders.iter().filter(|b| !b.folded).count();
        let status_line = match session.high_bidder {
            None => format!("Reserve {}c · {active_rivals} rival bidder(s) watching.", lot.reserve_copper),
            Some(BidderId::Player) => format!("You lead at {}c! Pass to settle or await challenges.", session.high_bid),
            Some(_) => format!("{high_bidder_label} leads at {}c · {active_rivals} rival(s) active.", session.high_bid),
        };
        Some(AuctionView {
            session_day: session.session_day,
            lot_title: lot.title.clone(),
            category_note: lot.category_note.clone(),
            reserve_copper: lot.reserve_copper,
            contraband: lot.contraband,
            consigned_by_player: lot.consigned_by_player,
            round: session.round,
            high_bid: session.high_bid,
            high_bidder: session.high_bidder,
            high_bidder_label,
            min_raise,
            jump_bid,
            active_lot: session.active_lot,
            total_lots,
            finished: false,
            player_copper,
            consigned_count,
            bidders: session.bidders.clone(),
            won_by_npcs: session.won_by_npcs.clone(),
            status_line,
        })
    }

    /// Open or resume today's multi-round black-market auction.
    pub fn open_auction(&mut self) -> Result<String, String> {
        if self.is_sect_mode() {
            return Err("Return to embodied control (F6) before attending the black-market auction.".to_string());
        }
        if !self.in_auction_hub() {
            return Err("Visit Green Bamboo Market, Black Wind Stronghold, or a Black-Market Broker to open an auction.".to_string());
        }
        ensure_commerce_resource(self.world_mut());
        let cur_day = self.world().resource::<GameTime>().day() as u32;
        let site_id = self.world().resource::<WorldState>().current_site;

        if let Some(existing) = self.world().resource::<CommerceState>().auction.as_ref()
            && existing.session_day == cur_day
            && existing.site_id == site_id
        {
            let msg = if existing.finished {
                "Today's black-market gavel has fallen; inspect the buyers' ledger or consign an item.".to_string()
            } else {
                format!(
                    "You slip back behind the black curtain (Lot {}/{}: {}).",
                    existing.active_lot + 1,
                    existing.lots.len(),
                    existing.lots[existing.active_lot].title
                )
            };
            self.push_replay(ReplayCommand::OpenAuction);
            return Ok(msg);
        }

        let seed = self.seed();
        let mut rng = SimRng::derive(
            seed ^ (cur_day as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (site_id as u64 + 1).wrapping_mul(0xBF58_476D_1CE4_E5B9),
            streams::COMMERCE,
        );
        let lots = build_auction_lots(self.world_mut(), &mut rng);
        let bidders = build_auction_bidders(self.world(), &mut rng);
        let first_reserve = lots.first().map_or(0, |l| l.reserve_copper);
        let first_title = lots.first().map_or_else(|| "None".to_string(), |l| l.title.clone());
        let lot_count = lots.len();
        let bidder_count = bidders.len();

        let session = AuctionSession {
            rng: rng.state(),
            session_day: cur_day,
            site_id,
            lots,
            active_lot: 0,
            round: 1,
            high_bid: first_reserve,
            high_bidder: None,
            bidders,
            won_by_npcs: Vec::new(),
            finished: lot_count == 0,
        };
        self.world_mut().resource_mut::<CommerceState>().auction = Some(session);
        self.push_replay(ReplayCommand::OpenAuction);
        let msg = format!(
            "A masked auctioneer parts the velvet curtain: {lot_count} rare lot(s), {bidder_count} rival guest(s). Lot 1: {first_title} (reserve {first_reserve}c)."
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Place a player bid (`min_raise` = +15%, or `jump` = +40% shock bid) and let rivals respond once.
    pub fn auction_bid(&mut self, jump: bool) -> Result<String, String> {
        if self.is_sect_mode() {
            return Err("Return to embodied control (F6) to bid.".to_string());
        }
        let player = player_entity(self.world_mut()).ok_or("No embodied bidder.")?;
        let player_copper = self.world().get::<Wallet>(player).map_or(0, |w| w.total_copper_value());

        ensure_commerce_resource(self.world_mut());
        let bid_amount = {
            let cs = self.world().resource::<CommerceState>();
            let session = cs.auction.as_ref().ok_or("No active auction session.")?;
            if session.finished || session.active_lot >= session.lots.len() {
                return Err("Today's auction has already concluded.".to_string());
            }
            if session.high_bidder == Some(BidderId::Player) {
                return Err("You already hold the highest bid — Pass to close or let rivals act.".to_string());
            }
            let lot = &session.lots[session.active_lot];
            let (min_raise, jump_bid) = compute_lot_bids(session.high_bid, session.high_bidder.is_some(), lot.reserve_copper);
            if jump { jump_bid } else { min_raise }
        };

        if player_copper < bid_amount {
            return Err(format!("Need {bid_amount}c worth of coin or stones to bid (you carry {player_copper}c)."));
        }

        let response = {
            let mut cs = self.world_mut().resource_mut::<CommerceState>();
            let session = cs.auction.as_mut().expect("validated");
            session.high_bid = bid_amount;
            session.high_bidder = Some(BidderId::Player);
            session.round = session.round.saturating_add(1);
            advance_auction_round(session, jump)
        };

        self.push_replay(ReplayCommand::AuctionBid { jump });
        let mut msg = if jump {
            format!("You slam down a jump bid of {bid_amount}c!")
        } else {
            format!("You bid {bid_amount}c.")
        };
        if let Some(rival_line) = response {
            msg.push(' ');
            msg.push_str(&rival_line);
        } else {
            msg.push_str(" The hall falls quiet — Pass to claim the hammer.");
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Release cultivation aura to force weaker rival bidders to fold (-5 karma, +15 grudge on Nemeses).
    pub fn auction_intimidate(&mut self) -> Result<String, String> {
        if self.is_sect_mode() {
            return Err("Return to embodied control (F6) first.".to_string());
        }
        let player = player_entity(self.world_mut()).ok_or("No embodied cultivator.")?;
        ensure_commerce_resource(self.world_mut());

        let (aura_power, nemesis_ids) = {
            let world = self.world();
            let cs = world.resource::<CommerceState>();
            let session = cs.auction.as_ref().ok_or("No active auction session.")?;
            if session.finished || session.active_lot >= session.lots.len() {
                return Err("Today's auction has already concluded.".to_string());
            }
            let order = realm_order_of(world, player) as i32;
            let soul_stage = world.get::<ThreePaths>(player).map_or(0, |p| p.soul_stage as i32);
            let demonic_bonus = world.get::<Cultivation>(player).map_or(0, |c| {
                let mut bonus = 0;
                if c.karma < 0 {
                    bonus += 1;
                }
                if c.heart_demon >= 20 {
                    bonus += 1;
                }
                if c.method.as_deref().is_some_and(|m| m.contains("blood") || m.contains("crimson")) {
                    bonus += 1;
                }
                bonus
            });
            let aura = order * 3 + soul_stage * 2 + demonic_bonus;
            let nids: Vec<u64> = session
                .bidders
                .iter()
                .filter_map(|b| match b.id {
                    BidderId::Nemesis(nid) => Some(nid),
                    _ => None,
                })
                .collect();
            (aura, nids)
        };

        crate::cultivation::add_heart_demon(self.world_mut(), player, 0, -5);
        for nid in &nemesis_ids {
            if let Some(rec) = self.world_mut().resource_mut::<NemesisBoard>().get_mut(*nid) {
                rec.grudge = (rec.grudge + 15).min(100);
                rec.knows_player = true;
            }
        }

        // Snapshot bidder resistance thresholds from WorldState / NemesisBoard before mutating CommerceState.
        let resistances: BTreeMap<BidderId, i32> = {
            let world = self.world();
            let session = world.resource::<CommerceState>().auction.as_ref().expect("validated");
            let ws = world.resource::<WorldState>();
            let nb = world.resource::<NemesisBoard>();
            session
                .bidders
                .iter()
                .map(|b| {
                    let res = match b.id {
                        BidderId::Player => i32::MAX,
                        BidderId::BackgroundNpc(id) => {
                            let r_idx = ws.npcs.iter().find(|n| n.id == id).map_or(1, |n| n.realm_idx) as i32;
                            r_idx * 3 + b.aggression / 2
                        }
                        BidderId::Nemesis(id) => {
                            let (rank, lvl) = nb.get(id).map_or((1, 5), |r| (r.rank as i32, r.level as i32));
                            rank * 3 + lvl / 5 + b.aggression / 2
                        }
                    };
                    (b.id, res)
                })
                .collect()
        };

        let mut folded_names = Vec::new();
        {
            let mut cs = self.world_mut().resource_mut::<CommerceState>();
            let session = cs.auction.as_mut().expect("validated");
            for b in &mut session.bidders {
                if !b.folded {
                    let res = resistances.get(&b.id).copied().unwrap_or(4);
                    if aura_power >= res {
                        b.folded = true;
                        folded_names.push(b.name.clone());
                    }
                }
            }
            session.round = session.round.saturating_add(1);
        }

        self.push_replay(ReplayCommand::AuctionIntimidate);
        let msg = if folded_names.is_empty() {
            "You unleash your cultivation pressure (-5 karma), but the hardened guests hold their seats!".to_string()
        } else {
            format!(
                "Your spiritual pressure sweeps the hall (-5 karma)! {} lower their plaques and fold.",
                folded_names.join(", ")
            )
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Pass on further bidding, letting active NPCs settle any contested lot, then resolve the hammer.
    pub fn auction_pass(&mut self) -> Result<String, String> {
        if self.is_sect_mode() {
            return Err("Return to embodied control (F6) first.".to_string());
        }
        let player = player_entity(self.world_mut()).ok_or("No embodied participant.")?;
        ensure_commerce_resource(self.world_mut());

        // 1. Validate & let remaining NPC/Nemesis bidders finalize if player does not lead.
        let (lot, high_bid, high_bidder, runner_up, nemesis_rival) = {
            let mut cs = self.world_mut().resource_mut::<CommerceState>();
            let session = cs.auction.as_mut().ok_or("No active auction session.")?;
            if session.finished || session.active_lot >= session.lots.len() {
                return Err("Today's auction has already concluded.".to_string());
            }
            if session.high_bidder != Some(BidderId::Player) {
                for _ in 0..8 {
                    if advance_auction_round(session, false).is_none() {
                        break;
                    }
                }
            }
            let lot = session.lots[session.active_lot].clone();
            let high_bid = session.high_bid;
            let high_bidder = session.high_bidder;
            let runner_up = session
                .bidders
                .iter()
                .filter(|b| Some(b.id) != high_bidder)
                .max_by_key(|b| (!b.folded, b.max_budget, std::cmp::Reverse(b.id)))
                .cloned();
            let nemesis_rival = session.bidders.iter().find_map(|b| match b.id {
                BidderId::Nemesis(nid) if Some(b.id) != high_bidder => Some(nid),
                _ => None,
            });
            (lot, high_bid, high_bidder, runner_up, nemesis_rival)
        };

        // 2. Settle hammer on ECS World.
        let mut outcome_note: String;
        match high_bidder {
            Some(BidderId::Player) => {
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.pay_copper_value(high_bid));
                if paid {
                    let ids = spawn_entities(self.world_mut(), &[lot.item]);
                    let item_e = ids.values().copied().next();
                    let placed_in_bag = item_e.is_some_and(|e| give_item_to_inventory_or_ground(self.world_mut(), player, e));
                    let place_note = if placed_in_bag { "into your pack" } else { "at your feet" };

                    if lot.contraband || high_bid >= 150 {
                        let site_biome = self.world().resource::<ActiveBiome>().0.clone();
                        self.world_mut().resource_mut::<CommerceState>().pending_robbery = Some(PendingAuctionRobbery {
                            site_biome,
                            nemesis_id: nemesis_rival,
                            target_item_name: lot.title.clone(),
                        });
                    }
                    outcome_note = format!("Hammer falls! You win {} for {high_bid}c ({place_note}).", lot.title);
                } else {
                    add_reputation(self.world_mut(), "emerald_market", -20);
                    if lot.consigned_by_player {
                        let ids = spawn_entities(self.world_mut(), &[lot.item]);
                        if let Some(e) = ids.values().copied().next() {
                            give_item_to_inventory_or_ground(self.world_mut(), player, e);
                        }
                        outcome_note = format!(
                            "You default on {}! The Emerald Guild docks -20 reputation and returns your consigned lot.",
                            lot.title
                        );
                    } else if let Some(ru) = runner_up {
                        let ru_price = lot.reserve_copper.min(ru.max_budget).max(1);
                        let mut cs = self.world_mut().resource_mut::<CommerceState>();
                        if let Some(session) = cs.auction.as_mut() {
                            if let Some(b) = session.bidders.iter_mut().find(|b| b.id == ru.id) {
                                b.max_budget = b.max_budget.saturating_sub(ru_price);
                            }
                            session.won_by_npcs.push(WonLotRecord {
                                winner_id: ru.id,
                                winner_name: ru.name.clone(),
                                winner_faction: ru.faction.clone(),
                                item: lot.item,
                                price_paid: ru_price,
                                stalked: false,
                            });
                        }
                        outcome_note = format!(
                            "You cannot cover {high_bid}c! Broker imposes -20 Emerald Guild rep and sells {} to {} for {ru_price}c.",
                            lot.title, ru.name
                        );
                    } else {
                        outcome_note = format!(
                            "You cannot cover {high_bid}c! The broker voids the sale and imposes -20 Emerald Guild reputation."
                        );
                    }
                }
            }
            Some(winner_id) => {
                let (w_name, w_fac) = {
                    let mut cs = self.world_mut().resource_mut::<CommerceState>();
                    let session = cs.auction.as_mut().expect("validated");
                    if let Some(b) = session.bidders.iter_mut().find(|b| b.id == winner_id) {
                        b.max_budget = b.max_budget.saturating_sub(high_bid);
                        (b.name.clone(), b.faction.clone())
                    } else {
                        ("Unknown Buyer".to_string(), "jianghu".to_string())
                    }
                };
                if lot.consigned_by_player {
                    let payout = (high_bid * 90 / 100).max(1);
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                        w.receive_copper_value(payout);
                    }
                    outcome_note = format!(
                        "{w_name} buys your consigned {} for {high_bid}c! You receive {payout}c (after 10% broker cut).",
                        lot.title
                    );
                } else {
                    let mut cs = self.world_mut().resource_mut::<CommerceState>();
                    if let Some(session) = cs.auction.as_mut() {
                        session.won_by_npcs.push(WonLotRecord {
                            winner_id,
                            winner_name: w_name.clone(),
                            winner_faction: w_fac,
                            item: lot.item,
                            price_paid: high_bid,
                            stalked: false,
                        });
                    }
                    outcome_note = format!("Sold! {w_name} claims {} for {high_bid}c.", lot.title);
                }
            }
            None => {
                if lot.consigned_by_player {
                    let ids = spawn_entities(self.world_mut(), &[lot.item]);
                    if let Some(e) = ids.values().copied().next() {
                        give_item_to_inventory_or_ground(self.world_mut(), player, e);
                    }
                    outcome_note = format!("No bidder met your reserve; {} is returned to you.", lot.title);
                } else {
                    outcome_note = format!("{} goes unsold — reserve unmet.", lot.title);
                }
            }
        }

        // 3. Advance to next lot or mark auction finished.
        {
            let mut cs = self.world_mut().resource_mut::<CommerceState>();
            let session = cs.auction.as_mut().expect("validated");
            session.active_lot += 1;
            if session.active_lot >= session.lots.len() {
                session.finished = true;
                session.high_bid = 0;
                session.high_bidder = None;
                outcome_note.push_str(" The auction concludes.");
            } else {
                session.round = 1;
                session.high_bid = session.lots[session.active_lot].reserve_copper;
                session.high_bidder = None;
                for b in &mut session.bidders {
                    b.folded = false;
                }
                let next_title = &session.lots[session.active_lot].title;
                let next_res = session.lots[session.active_lot].reserve_copper;
                outcome_note.push_str(&format!(" Next up: {next_title} (reserve {next_res}c)."));
            }
        }

        self.push_replay(ReplayCommand::AuctionPass);
        push_log(self.world_mut(), outcome_note.clone());
        Ok(outcome_note)
    }

    /// Consign an unequipped contraband, harvested organ, or valuable item from the player's pack
    /// as a live lot in the current [`AuctionSession`].
    pub fn auction_consign(&mut self, item: Entity) -> Result<String, String> {
        if self.is_sect_mode() {
            return Err("Return to embodied control (F6) first.".to_string());
        }
        if !self.in_auction_hub() {
            return Err("Visit the black-market auction hub to consign items.".to_string());
        }
        ensure_commerce_resource(self.world_mut());
        let cur_day = self.world().resource::<GameTime>().day() as u32;
        if self
            .world()
            .resource::<CommerceState>()
            .auction
            .as_ref()
            .is_none_or(|a| a.session_day != cur_day)
        {
            return Err("Open today's black-market auction first before consigning wares.".to_string());
        }

        let player = player_entity(self.world_mut()).ok_or("No embodied consignor.")?;
        if !self.world().get::<Inventory>(player).is_some_and(|inv| inv.items.contains(&item)) {
            return Err("You can only consign unequipped carried items.".to_string());
        }
        if currency_kind_of(self.world(), item).is_some() {
            return Err("Currency cannot be consigned as an auction lot.".to_string());
        }
        let item_sid = self.world().get::<StableId>(item).map_or(0, |s| s.0);
        if self.world().resource::<crate::family::ClanState>().heirlooms.contains(&item_sid) {
            return Err("Clan heirlooms cannot be pawned at the black market.".to_string());
        }
        if self.world().get::<ItemInstance>(item).is_some_and(|i| i.bound_to.is_some()) {
            return Err("Blood-bound treasures refuse to leave your soul.".to_string());
        }

        let has_organ = self.world().get::<ItemInstance>(item).is_some_and(|i| i.organ.is_some());
        let base_val = item_base_value(self.world(), item);
        if base_val.unwrap_or(0) == 0 && !has_organ {
            return Err("The broker turns up his nose — that item has no auction value.".to_string());
        }
        let reserve = ((base_val.unwrap_or(120) * 80) / 100).max(10);
        let title = display_name(self.world(), item);
        let (category_note, contraband) = {
            let def = item_def(self.world(), item);
            let cat = def.map_or_else(|| "contraband".to_string(), |d| d.category.label().to_string());
            let contra = has_organ || def.is_some_and(|d| d.tags.iter().any(|t| t == "demonic" || t == "contraband"));
            (cat, contra)
        };

        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
            inv.items.retain(|&e| e != item);
        }
        let mut save = save_entity(self.world(), item_sid, item);
        save.pos = None;
        if let Ok(ent) = self.world_mut().get_entity_mut(item) {
            ent.despawn();
        }

        let lot = AuctionLot {
            title: title.clone(),
            category_note,
            item: save,
            reserve_copper: reserve,
            contraband,
            consigned_by_player: true,
        };
        {
            let mut cs = self.world_mut().resource_mut::<CommerceState>();
            let session = cs.auction.as_mut().expect("validated");
            session.lots.push(lot);
            if session.finished {
                session.finished = false;
                session.active_lot = session.lots.len() - 1;
                session.round = 1;
                session.high_bid = reserve;
                session.high_bidder = None;
                for b in &mut session.bidders {
                    b.folded = false;
                }
            }
        }

        self.push_replay(ReplayCommand::AuctionConsign(item_sid));
        let msg = format!("You consign {title} to the black-market block (reserve {reserve}c).");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Track an NPC/Nemesis buyer outside the market crowd (-10 karma) to ambush them for their won lot.
    pub fn auction_stalk_winner(&mut self, won_idx: u8) -> Result<String, String> {
        if self.is_sect_mode() {
            return Err("Return to embodied control (F6) before hunting auction buyers.".to_string());
        }
        ensure_commerce_resource(self.world_mut());
        let record = {
            let cs = self.world().resource::<CommerceState>();
            let session = cs.auction.as_ref().ok_or("No auction ledger to track.")?;
            let rec = session
                .won_by_npcs
                .get(won_idx as usize)
                .ok_or("No such auction buyer record.")?;
            if rec.stalked {
                return Err("You have already tracked down that buyer.".to_string());
            }
            rec.clone()
        };

        let player = player_entity(self.world_mut()).ok_or("No embodied stalker.")?;
        if let Some(session) = self.world_mut().resource_mut::<CommerceState>().auction.as_mut()
            && let Some(rec) = session.won_by_npcs.get_mut(won_idx as usize)
        {
            rec.stalked = true;
        }

        crate::cultivation::add_heart_demon(self.world_mut(), player, 0, -10);

        // Step onto an adjacent wilderness cell when leaving a settled overland town cleanly.
        let overland_step = {
            let ws = self.world().resource::<WorldState>();
            if ws.overland_active && ws.overworld_pos.is_none() && self.current_floor() == 0 && !ws.sites.is_empty() {
                let (cx, cy) = ws.player_overworld_pos();
                [(0, -1), (0, 1), (-1, 0), (1, 0)]
                    .into_iter()
                    .find(|&(dx, dy)| {
                        let (nx, ny) = (cx + dx, cy + dy);
                        let (ow_w, ow_h) = (ws.grid.width(), ws.grid.height());
                        (0..ow_w).contains(&nx) && (0..ow_h).contains(&ny) && ws.site_at(nx, ny).is_none()
                    })
            } else {
                None
            }
        };
        if let Some((dx, dy)) = overland_step {
            let _ = self.step_overland(dx, dy, None, false);
        }

        // Locate an isolated edge tile >= 8 tiles from any peaceful shopkeepers (and move player nearby if needed).
        let shopkeepers: Vec<GridPos> = {
            let world = self.world_mut();
            let mut q = world.query_filtered::<(&GridPos, &CreatureKind), (With<NeutralAi>, Without<Dead>)>();
            q.iter(world)
                .filter(|(_, k)| matches!(k.0.as_str(), "merchant" | "herbalist" | "blacksmith" | "shadow_broker"))
                .map(|(p, _)| *p)
                .collect()
        };
        let ppos = self.player_pos().unwrap_or_default();
        let near_crowd = shopkeepers.iter().any(|sp| sp.chebyshev(ppos) < 8);
        let far_from_shops = |p: GridPos| shopkeepers.iter().all(|sp| sp.chebyshev(p) >= 8);

        let occupied = occupied_positions(self.world_mut());
        let (w, h) = (self.tile_map().width(), self.tile_map().height());
        let edge_candidates: Vec<GridPos> = self
            .tile_map()
            .iter()
            .filter(|(p, t)| t.is_walkable() && !occupied.contains(p) && far_from_shops(*p))
            .map(|(p, _)| p)
            .collect();

        let isolated_spot = edge_candidates
            .iter()
            .copied()
            .filter(|p| (p.x <= 4 || p.x + 5 >= w || p.y <= 4 || p.y + 5 >= h) && (4..=8).contains(&p.chebyshev(ppos)))
            .min_by_key(|p| (p.chebyshev(ppos), p.y, p.x))
            .or_else(|| {
                edge_candidates
                    .iter()
                    .copied()
                    .filter(|p| p.x <= 6 || p.x + 7 >= w || p.y <= 6 || p.y + 7 >= h)
                    .max_by_key(|p| {
                        let min_shop = shopkeepers.iter().map(|s| s.chebyshev(*p)).min().unwrap_or(99);
                        (min_shop, std::cmp::Reverse(p.chebyshev(ppos)))
                    })
            })
            .or_else(|| {
                edge_candidates
                    .iter()
                    .copied()
                    .filter(|p| *p != ppos)
                    .min_by_key(|p| (p.chebyshev(ppos).abs_diff(5), p.y, p.x))
            });

        let mut target_pos = isolated_spot.unwrap_or(ppos);
        if near_crowd && let Some(iso) = isolated_spot {
            let player_spot = edge_candidates
                .iter()
                .copied()
                .filter(|p| *p != iso && (3..=5).contains(&p.chebyshev(iso)))
                .min_by_key(|p| (p.chebyshev(iso), p.y, p.x))
                .or_else(|| self.nearest_free_cell_except(iso, &[player]));
            if let Some(ps) = player_spot
                && ps != iso
                && let Ok(mut em) = self.world_mut().get_entity_mut(player)
            {
                em.insert((ps, AutoTravel(None), Intent(None)));
            }
            target_pos = iso;
        }
        let target_pos = self.nearest_free_cell_except(target_pos, &[]).unwrap_or(target_pos);

        let seed = self.seed();
        let mut rng = SimRng::derive(
            seed ^ (won_idx as u64 + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93) ^ self.time().ticks,
            streams::COMMERCE,
        );
        let buyer_entity = match record.winner_id {
            BidderId::Nemesis(nid) => {
                if let Some(rec) = self.world_mut().resource_mut::<NemesisBoard>().get_mut(nid) {
                    rec.grudge = (rec.grudge + 15).min(100);
                    rec.knows_player = true;
                }
                self.spawn_nemesis(nid, target_pos).or_else(|| {
                    let e = spawn_world_creature(self.world_mut(), "jackal_bandit", target_pos, &mut rng, true)?;
                    self.world_mut().entity_mut(e).insert((
                        DisplayName(record.winner_name.clone()),
                        ProperName,
                        Faction(record.winner_faction.clone()),
                    ));
                    Some(e)
                })
            }
            BidderId::BackgroundNpc(npc_id) => {
                let npc_info = self
                    .world()
                    .resource::<WorldState>()
                    .npcs
                    .iter()
                    .find(|n| n.id == npc_id)
                    .cloned();
                let creature_id = if record.winner_faction == "black_wind_bandits" {
                    "jackal_bandit"
                } else {
                    "sect_disciple"
                };
                let e = spawn_world_creature(self.world_mut(), creature_id, target_pos, &mut rng, true);
                if let Some(ent) = e {
                    let realm_id = npc_info.and_then(|n| {
                        let reg = self.content();
                        let ladder: Vec<_> = reg.realm_ladder().into_iter().filter(|r| r.tier == Tier::Mortal).collect();
                        ladder.get(n.realm_idx).map(|r| r.id.clone())
                    });
                    {
                        let world = self.world_mut();
                        let mut em = world.entity_mut(ent);
                        em.remove::<(NeutralAi, Home)>().insert((
                            DisplayName(record.winner_name.clone()),
                            ProperName,
                            Faction(record.winner_faction.clone()),
                            HostileAi,
                        ));
                        if let Some(rid) = realm_id
                            && let Some(mut cult) = em.get_mut::<Cultivation>()
                        {
                            cult.realm = rid;
                        }
                    }
                    crate::cultivation::recompute_stats(self.world_mut(), ent);
                    if let Some(mut hp) = self.world_mut().get_mut::<Health>(ent) {
                        hp.current = hp.max;
                    }
                    if let Some(mut qi) = self.world_mut().get_mut::<Qi>(ent) {
                        qi.current = qi.max;
                    }
                }
                e
            }
            BidderId::Player => None,
        };

        let lot_label = record.item.name.clone().unwrap_or_else(|| "auction prize".to_string());
        if let Some(buyer) = buyer_entity {
            let spawned = spawn_entities(self.world_mut(), &[record.item]);
            for item_e in spawned.into_values() {
                if let Ok(mut em) = self.world_mut().get_entity_mut(item_e) {
                    em.remove::<GridPos>();
                }
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(buyer) {
                    inv.items.push(item_e);
                }
            }
        }

        self.push_replay(ReplayCommand::AuctionStalkWinner(won_idx));
        self.refresh_vision();
        let msg = format!(
            "You trail {} away from the market lanterns (-10 karma) — they clutch their {lot_label} and draw steel!",
            record.winner_name
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Trigger a post-auction road or cavern ambush if [`CommerceState::pending_robbery`] is armed.
    /// Never fires inside the `market_town` surface.
    pub(crate) fn maybe_trigger_auction_robbery(&mut self) {
        if self.is_sect_mode() {
            return;
        }
        let in_market_surface =
            self.world().resource::<ActiveBiome>().0 == "market_town" && self.current_floor() == 0;
        if in_market_surface {
            return;
        }
        let Some(robbery) = self
            .world_mut()
            .get_resource_mut::<CommerceState>()
            .and_then(|mut c| c.pending_robbery.take())
        else {
            return;
        };
        let Some(ppos) = self.player_pos() else {
            self.world_mut().resource_mut::<CommerceState>().pending_robbery = Some(robbery);
            return;
        };

        let occupied = occupied_positions(self.world_mut());
        let mut ring: Vec<GridPos> = self
            .tile_map()
            .iter()
            .filter(|(p, t)| t.is_walkable() && !occupied.contains(p) && (4..=7).contains(&p.chebyshev(ppos)))
            .map(|(p, _)| p)
            .collect();
        if ring.is_empty() {
            ring = self
                .tile_map()
                .iter()
                .filter(|(p, t)| t.is_walkable() && !occupied.contains(p) && (3..=9).contains(&p.chebyshev(ppos)))
                .map(|(p, _)| p)
                .collect();
        }
        if ring.is_empty() {
            self.world_mut().resource_mut::<CommerceState>().pending_robbery = Some(robbery);
            return;
        }

        let seed = self.seed();
        let tick = self.time().ticks;
        let mut rng = SimRng::derive(seed ^ tick ^ 0xA0C7_10B8_5511_2233, streams::COMMERCE);

        // Check if an outbid active Nemesis is available to lead the ambush personally.
        let present_nemeses: BTreeSet<u64> = {
            let world = self.world_mut();
            let mut q = world.query_filtered::<&NemesisMark, Without<Dead>>();
            q.iter(world).map(|m| m.0).collect()
        };
        let nemesis_ready = robbery.nemesis_id.filter(|nid| {
            !present_nemeses.contains(nid)
                && self.nemesis_board().get(*nid).is_some_and(|r| r.is_active())
        });

        if let Some(nid) = nemesis_ready {
            let pick = ring.remove(rng.below(ring.len() as u32) as usize);
            if let Some(nem_e) = self.spawn_nemesis(nid, pick) {
                let title = {
                    let mut board = self.world_mut().resource_mut::<NemesisBoard>();
                    if let Some(rec) = board.get_mut(nid) {
                        rec.grudge = (rec.grudge + 10).min(100);
                        rec.title()
                    } else {
                        "Your outbid rival".to_string()
                    }
                };
                if let Some(loot) = spawn_standard_item(self.world_mut(), "mid_spirit_stone")
                    && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(nem_e)
                {
                    inv.items.push(loot);
                }
                push_log(
                    self.world_mut(),
                    format!(
                        "AMBUSH! {title} steps across your path: \"Outbid me at {}, thief? That {} is mine!\"",
                        robbery.site_biome, robbery.target_item_name
                    ),
                );
                self.refresh_vision();
                return;
            }
        }

        let count = rng.range_inclusive(1, 2).min(ring.len() as i32) as usize;
        let mut spawned_any = false;
        for i in 0..count {
            let idx = rng.below(ring.len() as u32) as usize;
            let spot = ring.remove(idx);
            let fallback_spot = self.nearest_free_cell_except(spot, &[]).unwrap_or(spot);
            if let Some(thug) = spawn_world_creature(self.world_mut(), "masked_cutthroat", fallback_spot, &mut rng, true) {
                spawned_any = true;
                if i == 0
                    && let Some(extra) = spawn_standard_item(self.world_mut(), "spirit_stone")
                    && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(thug)
                {
                    inv.items.push(extra);
                }
            }
        }
        if spawned_any {
            push_log(
                self.world_mut(),
                format!(
                    "Masked auction cutthroats block the road! \"Hand over the {} and nobody bleeds!\"",
                    robbery.target_item_name
                ),
            );
            self.refresh_vision();
        }
    }
}
