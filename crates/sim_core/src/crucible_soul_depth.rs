//! Phase 8: Wild & Dongfu Crucibles, 5-Region *Ti Xiu* Forging, Blood-Furnace Overdrive,
//! Yao-King Dharma Totems, Three Soul-Severings (*San Zhan*), Grid-Real Soul Arts,
//! and the Nine-Heavens Ascension Gate / Earth-Bound Sovereign climax.

use crate::ascension_paths::{
    AscensionPathsState, BodyRegion, BodyTemperingRealm, CrucibleHazard, SoulSeveringChoice,
    YaoDharmaTotem,
};
use crate::components::*;
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::immortal::{AscensionSteleRecord, ImmortalState};
use crate::save::ReplayCommand;
use crate::sim::Simulation;
use crate::surfaces::{SurfaceKind, SurfaceMap};
use crate::systems::{GameTime, TICKS_PER_DAY, label, push_log, push_log_seen};
use crate::world_sim::WorldState;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase8CultivationAction {
    StudioTemperPhysicalCrucible(CrucibleHazard),
    ToggleBloodFurnaceOverdrive,
    ImprintYaoTotem(YaoDharmaTotem),
    RegrowSeveredLimb,
    BeginSoulSeveringTrial(u8),
    ResolveSoulSeveringTrial {
        stage: u8,
        choice: Option<SoulSeveringChoice>,
    },
    ToggleFenshenOrder,
    BindSpiritBlade(u64),
    UnbindSpiritBlade(u64),
    ToggleOutOfBodyYinSoul,
    SpawnMirrorLotusDecoys,
    SummonNineHeavensAscension,
    ToggleFistShatterThunderStance,
    StepThroughCelestialGate,
    DefyCelestialGateEarthBound,
}

pub const fn region_req_exp(tier: u8) -> i32 {
    60 + (tier as i32) * 45
}

pub fn gain_region_exp(world: &mut World, region: BodyRegion, amount: i32) -> bool {
    let idx = region.idx();
    let mut leveled = false;
    if let Some(mut ap) = world.get_resource_mut::<AscensionPathsState>()
        && ap.tixiu.region_tiers[idx] < 9
    {
        ap.tixiu.region_exp[idx] += amount.max(1);
        let req = region_req_exp(ap.tixiu.region_tiers[idx]);
        if ap.tixiu.region_exp[idx] >= req {
            ap.tixiu.region_exp[idx] -= req;
            ap.tixiu.region_tiers[idx] += 1;
            leveled = true;
        }
    }
    if leveled
        && let Some(p) = world
            .query_filtered::<Entity, With<DirectPlayerControl>>()
            .iter(world)
            .next()
    {
        crate::cultivation::recompute_stats(world, p);
        let tier = world.resource::<AscensionPathsState>().tixiu.region_tiers[idx];
        push_log(
            world,
            format!("Anatomical breakthrough! {} forged to Tier {tier}/9.", region.label()),
        );
    }
    leveled
}

/// Detect nearby crucible source: `(is_wild, multiplier_x10, label)`.
pub fn nearby_crucible_source(world: &mut World, pos: GridPos, hazard: CrucibleHazard) -> Option<(bool, i32, &'static str)> {
    let target_surface = match hazard {
        CrucibleHazard::LavaCrucible => Some(SurfaceKind::MagmaPool),
        CrucibleHazard::GlacierAbyss => Some(SurfaceKind::FrostVent),
        CrucibleHazard::TitanGravity => None,
    };
    if let Some(sk) = target_surface {
        let surf = world.resource::<SurfaceMap>();
        for dy in -1..=1 {
            for dx in -1..=1 {
                if surf.get(GridPos::new(pos.x + dx, pos.y + dy)).is_some_and(|c| c.kind == sk) {
                    return Some((
                        true,
                        25,
                        if sk == SurfaceKind::MagmaPool {
                            "Wild Magma Pool (2.5x)"
                        } else {
                            "Wild Frost Vent (2.5x)"
                        },
                    ));
                }
            }
        }
    }
    let (wild_furn, dongfu_furn, wild_lbl, dongfu_lbl) = match hazard {
        CrucibleHazard::LavaCrucible => ("", "dongfu_lava_crucible", "", "Dongfu Lava Crucible (1x)"),
        CrucibleHazard::GlacierAbyss => ("", "dongfu_frost_crucible", "", "Dongfu Frost Crucible (1x)"),
        CrucibleHazard::TitanGravity => (
            "nine_earth_gravity_stele",
            "dongfu_gravity_crucible",
            "Nine-Earth Gravity Stele (2.5x)",
            "Dongfu Gravity Array (1x)",
        ),
    };
    let mut found_dongfu = false;
    let mut q = world.query::<(&GridPos, &PlacedFurniture)>();
    for (gp, pf) in q.iter(world) {
        if gp.chebyshev(pos) <= 2 {
            if !wild_furn.is_empty() && pf.def_id == wild_furn {
                return Some((true, 25, wild_lbl));
            }
            if pf.def_id == dongfu_furn {
                found_dongfu = true;
            }
        }
    }
    if found_dongfu {
        Some((false, 10, dongfu_lbl))
    } else {
        None
    }
}

/// Passive per-turn tick for standing on wild `MagmaPool` or `FrostVent` surfaces.
pub fn on_crucible_surface_tick(world: &mut World) {
    let Some(player) = world
        .query_filtered::<Entity, (With<DirectPlayerControl>, Without<Dead>)>()
        .iter(world)
        .next()
    else {
        return;
    };
    let Some(ppos) = world.get::<GridPos>(player).copied() else {
        return;
    };
    let Some(cell) = world.resource::<SurfaceMap>().get(ppos) else {
        return;
    };
    let tier = world.resource::<AscensionPathsState>().tixiu.realm.tier() as i32;
    match cell.kind {
        SurfaceKind::MagmaPool => {
            let dmg = (6 - tier / 2).max(1);
            if let Some(mut hp) = world.get_mut::<Health>(player) {
                hp.current = (hp.current - dmg).max(1);
            }
            if let Some(mut ap) = world.get_resource_mut::<AscensionPathsState>() {
                ap.tixiu.crucible_progress += 10;
                ap.tixiu.blood_vitality = (ap.tixiu.blood_vitality + 2).min(ap.tixiu.max_blood_vitality);
            }
            gain_region_exp(world, BodyRegion::Arms, 6);
            gain_region_exp(world, BodyRegion::BloodFurnace, 6);
            push_log_seen(
                world,
                &[player],
                format!("Magma Pool sears your flesh (2.5x Crucible +10, -{dmg} HP)."),
            );
        }
        SurfaceKind::FrostVent => {
            let dmg = (4 - tier / 3).max(1);
            if let Some(mut hp) = world.get_mut::<Health>(player) {
                hp.current = (hp.current - dmg).max(1);
            }
            if let Some(mut cult) = world.get_mut::<Cultivation>(player) {
                cult.heart_demon = cult.heart_demon.saturating_sub(2);
            }
            if let Some(mut ap) = world.get_resource_mut::<AscensionPathsState>() {
                ap.tixiu.crucible_progress += 9;
            }
            gain_region_exp(world, BodyRegion::Crown, 6);
            gain_region_exp(world, BodyRegion::Spine, 6);
            push_log_seen(
                world,
                &[player],
                format!("Frost Vent scours your marrow & heart demon -2 (2.5x Crucible +9, -{dmg} HP)."),
            );
        }
        _ => {}
    }
}

/// Per-turn update for `yin_soul_turns`, autonomous Spirit-Blade volleys, and *Fenshen* clone follow/meditate.
pub fn tick_crucible_and_soul_depth(world: &mut World) {
    let ticks = world.resource::<GameTime>().ticks;
    let Some(player) = world
        .query_filtered::<Entity, (With<DirectPlayerControl>, Without<Dead>)>()
        .iter(world)
        .next()
    else {
        return;
    };
    let ppos = world.get::<GridPos>(player).copied().unwrap_or_default();

    // 1. Out-of-Body Yin-Soul timer + automatic snap-back.
    let expired_anchor = {
        let mut ap = world.resource_mut::<AscensionPathsState>();
        if ap.soul.yin_soul_turns > 0 {
            ap.soul.yin_soul_turns -= 1;
            if ap.soul.yin_soul_turns == 0 {
                let a = (ap.soul.yin_soul_anchor_sid.take(), ap.soul.yin_soul_anchor_pos.take());
                Some(a)
            } else {
                None
            }
        } else {
            None
        }
    };
    if let Some((anchor_sid, anchor_pos)) = expired_anchor {
        if let Some(pos) = anchor_pos
            && let Some(mut gp) = world.get_mut::<GridPos>(player)
        {
            *gp = pos;
        }
        if let Some(sid) = anchor_sid
            && let Some(ent) = world.resource::<crate::social::StableIndex>().get(StableId(sid))
        {
            let _ = world.despawn(ent);
        }
        push_log_seen(world, &[player], "Your Yin-Soul snaps back into your resting mortal vessel.");
    }

    // 2. Orbiting Spirit-Blade Ring autonomous volley every 10 ticks against nearest hostile <= 4 tiles.
    let (blade_count, soul_tier) = {
        let ap = world.resource::<AscensionPathsState>();
        (ap.soul.bound_blade_sids.len(), ap.soul.soul_tier as i32)
    };
    if blade_count > 0 && ticks.is_multiple_of(10) {
        let target = world
            .query_filtered::<(Entity, &GridPos, &Faction), (With<Health>, Without<Dead>, With<HostileAi>)>()
            .iter(world)
            .filter(|(e, gp, f)| *e != player && f.0 != "jianghu" && gp.chebyshev(ppos) <= 4)
            .min_by_key(|(_, gp, _)| gp.chebyshev(ppos))
            .map(|(e, _, _)| e);
        if let Some(te) = target {
            let dmg = (blade_count as i32) * (3 + soul_tier * 2);
            let (tn, _) = label(world, te);
            push_log_seen(
                world,
                &[player, te],
                format!("Orbiting Spirit-Blades streak outward, striking {tn} for {dmg} damage!"),
            );
            world
                .resource_mut::<crate::events::EventQueue>()
                .push(crate::events::SimEvent::Damage {
                    target: te,
                    source: Some(player),
                    amount: dmg,
                });
        }
    }

    // 3. Autonomous Fenshen clone: follow player or meditate to restore Soul-Force.
    let (fenshen_sid, guard_mode) = {
        let ap = world.resource::<AscensionPathsState>();
        (ap.soul.fenshen_sid, ap.soul.fenshen_guard_mode)
    };
    if let Some(fsid) = fenshen_sid {
        if let Some(fe) = world.resource::<crate::social::StableIndex>().get(StableId(fsid)) {
            if world.get::<Dead>(fe).is_some() {
                world.resource_mut::<AscensionPathsState>().soul.fenshen_sid = None;
            } else if !guard_mode {
                let fpos = world.get::<GridPos>(fe).copied().unwrap_or(ppos);
                if fpos.chebyshev(ppos) > 2 {
                    let spot = Direction::ALL
                        .iter()
                        .map(|d| ppos.step(*d))
                        .find(|p| world.resource::<TileMap>().is_walkable(*p));
                    if let Some(dest) = spot
                        && let Some(mut gp) = world.get_mut::<GridPos>(fe)
                    {
                        *gp = dest;
                    }
                }
            } else if ticks.is_multiple_of(12) {
                let mut ap = world.resource_mut::<AscensionPathsState>();
                ap.soul.soul_force = (ap.soul.soul_force + 2).min(ap.soul.max_soul_force);
            }
        } else {
            world.resource_mut::<AscensionPathsState>().soul.fenshen_sid = None;
        }
    }

    // 4. Clean up dead decoy IDs.
    let idx_snapshot: Vec<u64> = world.resource::<AscensionPathsState>().soul.decoy_sids.clone();
    if !idx_snapshot.is_empty() {
        let alive: Vec<u64> = idx_snapshot
            .into_iter()
            .filter(|sid| {
                world
                    .resource::<crate::social::StableIndex>()
                    .get(StableId(*sid))
                    .is_some_and(|e| world.get::<Dead>(e).is_none())
            })
            .collect();
        world.resource_mut::<AscensionPathsState>().soul.decoy_sids = alive;
    }

    // 5. Enforce Second Soul-Severing (You Qing) 20% Sanity anchor floor.
    let floor = you_qing_sanity_floor(world);
    if floor > 0
        && let Some(mut ps) = world.get_mut::<crate::persona_stats::PersonaStats>(player)
        && ps.sanity < floor
    {
        ps.sanity = floor;
    }
}

/// *Ti Xiu* Arms Tier 4+: bare-handed wall smash when walking into an interior wall.
pub fn try_arms_smash_wall(world: &mut World, actor: Entity, to: GridPos) -> bool {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return false;
    }
    let arms_tier = world.resource::<AscensionPathsState>().tixiu.region_tiers[BodyRegion::Arms.idx()];
    if arms_tier < 4 {
        return false;
    }
    let (w, h, tile) = {
        let map = world.resource::<TileMap>();
        if !map.in_bounds(to) {
            return false;
        }
        (map.width(), map.height(), map.get(to))
    };
    if tile != Tile::Wall || to.x <= 0 || to.y <= 0 || to.x + 1 >= w || to.y + 1 >= h {
        return false;
    }
    world.resource_mut::<TileMap>().set(to, Tile::Floor);
    gain_region_exp(world, BodyRegion::Arms, 4);
    push_log_seen(world, &[actor], "Your forged Arms shatter the stone wall to rubble!");
    true
}

/// Out-of-Body Yin-Soul slips straight past locked bars/doors while astral roaming.
pub fn yin_soul_active(world: &World, actor: Entity) -> bool {
    world.get::<DirectPlayerControl>(actor).is_some()
        && world.resource::<AscensionPathsState>().soul.yin_soul_turns > 0
}

/// *Ti Xiu* Legs Tier 3+: shrug off ankle root effects (`Yongquan` pin).
pub fn try_legs_shrug_root(world: &World, actor: Entity) -> bool {
    world.get::<DirectPlayerControl>(actor).is_some()
        && world.resource::<AscensionPathsState>().tixiu.region_tiers[BodyRegion::Legs.idx()] >= 3
}

/// *Ti Xiu* Arms Tier 3+: counter-shock melee attackers when struck.
pub fn on_arms_counter_shock(world: &mut World, defender: Entity, attacker: Entity, dmg: i32) {
    if dmg <= 0 || world.get::<DirectPlayerControl>(defender).is_none() {
        return;
    }
    let arms_tier = world.resource::<AscensionPathsState>().tixiu.region_tiers[BodyRegion::Arms.idx()];
    if arms_tier < 3 {
        return;
    }
    let shock = (arms_tier as i32 * 2).min((dmg / 2).max(2));
    push_log_seen(
        world,
        &[defender, attacker],
        format!("Iron-forged recoil jolts the attacker for {shock} counter-shock damage!"),
    );
    world
        .resource_mut::<crate::events::EventQueue>()
        .push(crate::events::SimEvent::Damage {
            target: attacker,
            source: Some(defender),
            amount: shock,
        });
}

/// Handle damage to `yin_soul_vessel` (snap back to player) or `mirror_lotus_decoy` (mental shock detonation).
pub fn on_yin_soul_anchor_or_decoy_hit(world: &mut World, target: Entity, source: Option<Entity>, amount: i32) {
    if amount <= 0 {
        return;
    }
    let Some(sid) = world.get::<StableId>(target).map(|s| s.0) else {
        return;
    };
    let (is_anchor, is_decoy) = {
        let ap = world.resource::<AscensionPathsState>();
        (
            ap.soul.yin_soul_anchor_sid == Some(sid),
            ap.soul.decoy_sids.contains(&sid),
        )
    };
    if is_anchor {
        let snap = {
            let mut ap = world.resource_mut::<AscensionPathsState>();
            ap.soul.yin_soul_turns = 0;
            ap.soul.yin_soul_anchor_sid = None;
            ap.soul.yin_soul_anchor_pos.take()
        };
        if let Some(player) = world
            .query_filtered::<Entity, With<DirectPlayerControl>>()
            .iter(world)
            .next()
        {
            if let Some(pos) = snap
                && let Some(mut gp) = world.get_mut::<GridPos>(player)
            {
                *gp = pos;
            }
            if let Some(mut hp) = world.get_mut::<Health>(player) {
                hp.current = (hp.current - (amount * 3 / 2).max(1)).max(1);
            }
            push_log_seen(
                world,
                &[player],
                format!("Your resting vessel was struck! Yin-Soul violently snaps back (-{} HP)!", (amount * 3 / 2).max(1)),
            );
        }
        let _ = world.despawn(target);
    } else if is_decoy {
        world.resource_mut::<AscensionPathsState>().soul.decoy_sids.retain(|d| *d != sid);
        if let Some(src) = source
            && world.get::<Dead>(src).is_none()
        {
            let shock = 14 + (world.resource::<AscensionPathsState>().soul.soul_tier as i32) * 8;
            push_log_seen(
                world,
                &[src],
                format!("Mirror Lotus Decoy shatters into piercing soul shards ({shock} mental damage)!"),
            );
            world
                .resource_mut::<crate::events::EventQueue>()
                .push(crate::events::SimEvent::Damage {
                    target: src,
                    source: None,
                    amount: shock,
                });
        }
        let _ = world.despawn(target);
    }
}

/// Consume the Third Soul-Severing *Fenshen* clone to revive the player from fatal damage.
pub fn try_soul_fenshen_vessel_revive(world: &mut World, target: Entity) -> bool {
    if world.get::<DirectPlayerControl>(target).is_none() {
        return false;
    }
    let Some(fsid) = world.resource::<AscensionPathsState>().soul.fenshen_sid else {
        return false;
    };
    let Some(fe) = world.resource::<crate::social::StableIndex>().get(StableId(fsid)) else {
        world.resource_mut::<AscensionPathsState>().soul.fenshen_sid = None;
        return false;
    };
    if world.get::<Dead>(fe).is_some() {
        world.resource_mut::<AscensionPathsState>().soul.fenshen_sid = None;
        return false;
    }
    let fpos = world.get::<GridPos>(fe).copied();
    let _ = world.despawn(fe);
    world.resource_mut::<AscensionPathsState>().soul.fenshen_sid = None;
    if let Some(pos) = fpos
        && let Some(mut gp) = world.get_mut::<GridPos>(target)
    {
        *gp = pos;
    }
    if let Some(mut hp) = world.get_mut::<Health>(target) {
        hp.current = (hp.max * 45 / 100).max(1);
    }
    push_log_seen(
        world,
        &[target],
        "Your mortal frame falls, yet your Severed-Self Fenshen flashes in and reforms your vessel (45% HP)!",
    );
    true
}

/// Check if player possesses the Second Severing *You Qing* 20% Sanity anchor floor.
pub fn you_qing_sanity_floor(world: &World) -> u8 {
    let ap = world.resource::<AscensionPathsState>();
    if ap.soul.severings[1] && ap.soul.active_severing_choice == Some(SoulSeveringChoice::PassionateYouQing) {
        20
    } else {
        0
    }
}

/// Comprehend an `ascension_dao_stele` left behind by a prior Ascension or Defiance.
pub fn comprehend_ascension_stele(world: &mut World, actor: Entity) -> String {
    if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
        cult.progress = cult.progress.saturating_add(45);
        cult.heart_demon = cult.heart_demon.saturating_sub(8);
    }
    gain_region_exp(world, BodyRegion::Crown, 25);
    if let Some(mut ap) = world.get_resource_mut::<AscensionPathsState>() {
        ap.soul.soul_exp += 25;
    }
    "You trace the carved Dao marks on the Ascension Stele (+45 Realm Progress, +25 Soul & Crown XP, -8 Heart Demon).".to_string()
}

/// Phase 24: Carve cheeky Dao-graffiti onto an existing Ascension Stele, angering its ancestor phantom.
pub fn vandalize_ascension_stele(
    sim: &mut Simulation,
    player: Entity,
    stele_pos: GridPos,
) -> Result<String, String> {
    {
        let mut hd = sim.world_mut().resource_mut::<crate::heaven_court_depth::HeavenCourtDepthState>();
        hd.stele_graffiti_count = hd.stele_graffiti_count.saturating_add(1);
    }
    crate::titles_epithets::award_player_epithet(sim.world_mut(), "stele_graffiti_menace");
    if let Some(mut ap) = sim.world_mut().get_resource_mut::<AscensionPathsState>() {
        ap.soul.soul_exp += 30;
    }
    if let Some(mut cult) = sim.world_mut().get_mut::<Cultivation>(player) {
        cult.progress = cult.progress.saturating_add(25);
    }
    let spot = Direction::ALL
        .iter()
        .map(|d| stele_pos.step(*d))
        .find(|p| sim.tile_map().is_walkable(*p))
        .unwrap_or(stele_pos);
    if sim.content().creatures.contains_key("diyu_yin_wraith")
        && let Ok(pe) = sim.spawn_creature("diyu_yin_wraith", spot, false)
    {
        if let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(pe) {
            dn.0 = "Offended Ancestor Sword-Intent Phantom".to_string();
        }
        sim.world_mut()
            .entity_mut(pe)
            .remove::<NeutralAi>()
            .insert((ProperName, HostileAi));
    }
    let msg = "You carve 'Founder's footwork is stiff, fixed it' across the Ascension Stele! An outraged Sword-Intent Phantom erupts (+30 Soul XP, +25 Progress)!".to_string();
    crate::systems::push_log(sim.world_mut(), msg.clone());
    Ok(msg)
}

/// Temper legs and spine beside a wild `nine_earth_gravity_stele`.
pub fn temper_at_gravity_stele(world: &mut World, actor: Entity) -> String {
    if let Some(mut hp) = world.get_mut::<Health>(actor) {
        hp.current = (hp.current - (hp.max / 10).max(2)).max(1);
    }
    if let Some(mut ap) = world.get_resource_mut::<AscensionPathsState>() {
        ap.tixiu.crucible_progress += 55;
    }
    gain_region_exp(world, BodyRegion::Legs, 32);
    gain_region_exp(world, BodyRegion::Spine, 28);
    "Crushing Nine-Earth gravity compresses your marrow (+55 Crucible, +32 Legs XP, +28 Spine XP).".to_string()
}

fn spawn_ascension_stele_here(sim: &mut Simulation, path_label: &str) {
    let Some(player) = sim.player() else { return };
    let ppos = sim.player_pos().unwrap_or_default();
    let spot = Direction::ALL
        .iter()
        .map(|d| ppos.step(*d))
        .find(|p| sim.world().resource::<TileMap>().is_walkable(*p))
        .unwrap_or(ppos);
    if sim.content().furniture.contains_key("ascension_dao_stele") {
        let _ = crate::furniture::spawn_furniture(
            sim.world_mut(),
            "ascension_dao_stele",
            Some("spirit_jade"),
            spot,
            None,
            false,
            None,
        );
    }
    let owner_name = sim
        .world()
        .get::<DisplayName>(player)
        .map_or_else(|| "Unnamed Sovereign".to_string(), |n| n.0.clone());
    let day = (sim.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
    let (site_idx, site_name) = {
        let ws = sim.world().resource::<WorldState>();
        let idx = ws.current_site as usize;
        let name = ws.sites.get(idx).map_or_else(|| "Mortal Realm".to_string(), |s| s.name.clone());
        (idx, name)
    };
    sim.world_mut().resource_mut::<ImmortalState>().ascension_steles.push(AscensionSteleRecord {
        site_name,
        site_idx,
        pos: spot,
        owner_name,
        path_label: path_label.to_string(),
        day,
    });
}

fn spawn_phase8_creature_near(sim: &mut Simulation, id: &str, center: GridPos) -> Option<u64> {
    if !sim.content().creatures.contains_key(id) {
        return None;
    }
    let spot = Direction::ALL
        .iter()
        .map(|d| center.step(*d))
        .find(|p| sim.world().resource::<TileMap>().is_walkable(*p))
        .unwrap_or(center);
    let ent = sim.spawn_creature(id, spot, false).ok()?;
    sim.world().get::<StableId>(ent).map(|s| s.0)
}

impl Simulation {
    pub fn phase8_action(&mut self, act: Phase8CultivationAction) -> Result<String, String> {
        self.phase8_action_inner(act, true)
    }

    pub(crate) fn phase8_action_inner(&mut self, act: Phase8CultivationAction, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();

        let msg = match act {
            Phase8CultivationAction::StudioTemperPhysicalCrucible(hazard) => {
                let (is_wild, mult_x10, src_lbl) = nearby_crucible_source(self.world_mut(), ppos, hazard)
                    .ok_or_else(|| {
                        format!(
                            "Stand near a wild {} or build a Dongfu Crucible array first (Masonry recipe at Stonecutter Table).",
                            hazard.label()
                        )
                    })?;
                let (bv, streak) = {
                    let ap = self.world().resource::<AscensionPathsState>();
                    (ap.tixiu.blood_vitality, ap.tixiu.over_temper_streak)
                };
                if bv < 12 {
                    return Err("Need at least 12 Blood-Vitality to temper inside a crucible.".to_string());
                }
                let hp_max = self.world().get::<Health>(player).map_or(20, |h| h.max.max(1));
                let strain_pct = (12 + (streak as i32) * 8).min(45);
                let strain = (hp_max * strain_pct / 100).max(1);
                if let Some(mut hp) = self.world_mut().get_mut::<Health>(player) {
                    hp.current = (hp.current - strain).max(1);
                }
                let base_cp = 40;
                let cp_gain = (base_cp * mult_x10 / 10) + (streak as i32) * 14;
                let (new_streak, exhausted) = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.tixiu.blood_vitality -= 12;
                    ap.tixiu.crucible_progress += cp_gain;
                    ap.tixiu.over_temper_streak = ap.tixiu.over_temper_streak.saturating_add(1).min(5);
                    if ap.tixiu.over_temper_streak >= 4 {
                        ap.tixiu.exhaustion_turns = ap.tixiu.exhaustion_turns.max(15);
                        (ap.tixiu.over_temper_streak, true)
                    } else {
                        (ap.tixiu.over_temper_streak, false)
                    }
                };
                match hazard {
                    CrucibleHazard::LavaCrucible => {
                        gain_region_exp(self.world_mut(), BodyRegion::Arms, if is_wild { 30 } else { 15 });
                        gain_region_exp(self.world_mut(), BodyRegion::BloodFurnace, if is_wild { 30 } else { 15 });
                    }
                    CrucibleHazard::GlacierAbyss => {
                        gain_region_exp(self.world_mut(), BodyRegion::Crown, if is_wild { 30 } else { 15 });
                        gain_region_exp(self.world_mut(), BodyRegion::Spine, if is_wild { 30 } else { 15 });
                        if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                            cult.heart_demon = cult.heart_demon.saturating_sub(if is_wild { 8 } else { 4 });
                        }
                    }
                    CrucibleHazard::TitanGravity => {
                        gain_region_exp(self.world_mut(), BodyRegion::Legs, if is_wild { 35 } else { 18 });
                        gain_region_exp(self.world_mut(), BodyRegion::Spine, if is_wild { 28 } else { 14 });
                    }
                }
                let exh = if exhausted { " Over-tempering triggers Exhaustion (15t)." } else { "" };
                format!("{src_lbl}: +{cp_gain} Crucible, -{strain} HP, Streak {new_streak}/5.{exh}")
            }
            Phase8CultivationAction::ToggleBloodFurnaceOverdrive => {
                let (active, bv) = {
                    let ap = self.world().resource::<AscensionPathsState>();
                    (ap.tixiu.overdrive_turns > 0, ap.tixiu.blood_vitality)
                };
                if active {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.tixiu.overdrive_turns = 0;
                    ap.tixiu.exhaustion_turns = ap.tixiu.exhaustion_turns.max(10);
                    crate::cultivation::recompute_stats(self.world_mut(), player);
                    "Blood-Furnace Overdrive extinguished (10t cooldown exhaustion).".to_string()
                } else {
                    if bv < 20 {
                        return Err("Need at least 20 Blood-Vitality to ignite Blood-Furnace Overdrive.".to_string());
                    }
                    {
                        let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                        ap.tixiu.blood_vitality -= 20;
                        ap.tixiu.overdrive_turns = 10;
                        ap.tixiu.exhaustion_turns = 0;
                    }
                    crate::cultivation::recompute_stats(self.world_mut(), player);
                    "Blood-Furnace Overdrive ignited! (+45% Damage, +20 Speed for 10 turns).".to_string()
                }
            }
            Phase8CultivationAction::ImprintYaoTotem(totem) => {
                if totem == YaoDharmaTotem::None {
                    self.world_mut().resource_mut::<AscensionPathsState>().tixiu.dharma_totem = YaoDharmaTotem::None;
                    crate::cultivation::recompute_stats(self.world_mut(), player);
                    "Dismissed Yao-King Dharma Totem.".to_string()
                } else {
                    let bv = self.world().resource::<AscensionPathsState>().tixiu.blood_vitality;
                    if bv < 15 {
                        return Err("Need at least 15 Blood-Vitality to imprint a Yao-King Dharma Totem.".to_string());
                    }
                    {
                        let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                        ap.tixiu.blood_vitality -= 15;
                        ap.tixiu.dharma_totem = totem;
                    }
                    crate::cultivation::recompute_stats(self.world_mut(), player);
                    format!("Imprinted Yao-King Dharma Totem: {}.", totem.label())
                }
            }
            Phase8CultivationAction::RegrowSeveredLimb => {
                let tier = self.world().resource::<AscensionPathsState>().tixiu.realm.tier();
                if tier < BodyTemperingRealm::DragonElephantSaint.tier() {
                    return Err("Reach Ti Xiu Tier 7 (Dragon-Elephant Body Saint) to regrow severed limbs.".to_string());
                }
                let bv = self.world().resource::<AscensionPathsState>().tixiu.blood_vitality;
                if bv < 30 {
                    return Err("Need 30 Blood-Vitality to regrow a severed limb.".to_string());
                }
                let mut regrown: Option<String> = None;
                if let Some(mut body) = self.world_mut().get_mut::<Body>(player) {
                    for part in &mut body.parts {
                        if !part.internal && part.condition == PartCondition::Severed {
                            part.condition = PartCondition::Healthy;
                            regrown = Some(part.name.clone());
                            break;
                        }
                    }
                }
                let limb = regrown.ok_or("All limbs are intact; nothing requires regrowth.")?;
                self.world_mut().resource_mut::<AscensionPathsState>().tixiu.blood_vitality -= 30;
                format!("Blood-marrow surges forth and regrows your severed {limb}!")
            }
            Phase8CultivationAction::BeginSoulSeveringTrial(stage) => {
                if !(1..=3).contains(&stage) {
                    return Err("Soul-Severing stage must be 1, 2, or 3.".to_string());
                }
                let req_tier = stage + 3; // Stages 1, 2, 3 at Soul Tiers 4, 5, 6.
                let (soul_tier, sevs) = {
                    let ap = self.world().resource::<AscensionPathsState>();
                    (ap.soul.soul_tier, ap.soul.severings)
                };
                if soul_tier < req_tier {
                    return Err(format!("Reach Pure Soul Sovereign Tier {req_tier}/6 for Soul-Severing {stage}."));
                }
                if sevs[(stage - 1) as usize] {
                    return Err(format!("Soul-Severing {stage} is already complete."));
                }
                if stage > 1 && !sevs[(stage - 2) as usize] {
                    return Err(format!("Complete Soul-Severing {} first.", stage - 1));
                }
                let phantom_id = match stage {
                    1 => "three_corpse_phantom",
                    2 => "weeping_memory_phantom",
                    _ => "past_self_dao_shadow",
                };
                let _ = spawn_phase8_creature_near(self, phantom_id, ppos);
                self.world_mut().resource_mut::<AscensionPathsState>().soul.active_severing_trial = Some(stage);
                format!("Soul-Severing {stage} begins! A reflection manifests inside your reality.")
            }
            Phase8CultivationAction::ResolveSoulSeveringTrial { stage, choice } => {
                if !(1..=3).contains(&stage) {
                    return Err("Soul-Severing stage must be 1, 2, or 3.".to_string());
                }
                let active = self.world().resource::<AscensionPathsState>().soul.active_severing_trial;
                if active != Some(stage) {
                    return Err(format!("Start Soul-Severing Trial {stage} first."));
                }
                let summary = match stage {
                    1 => {
                        let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                        ap.soul.severings[0] = true;
                        ap.soul.active_severing_trial = None;
                        ap.soul.max_soul_force += 25;
                        ap.soul.soul_force = ap.soul.max_soul_force;
                        if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                            cult.heart_demon = cult.heart_demon.saturating_sub(20);
                        }
                        "First Severing complete: Mortal Comfort & Fear cut away (+25 Max Soul-Force, -20 Heart Demon).".to_string()
                    }
                    2 => {
                        let ch = choice.unwrap_or(SoulSeveringChoice::PassionateYouQing);
                        {
                            let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                            ap.soul.severings[1] = true;
                            ap.soul.active_severing_trial = None;
                            ap.soul.active_severing_choice = Some(ch);
                            match ch {
                                SoulSeveringChoice::RuthlessWangQing => {
                                    ap.soul.max_soul_force += 35;
                                    ap.soul.soul_force = ap.soul.max_soul_force;
                                }
                                SoulSeveringChoice::PassionateYouQing => {
                                    ap.soul.max_soul_force += 25;
                                    ap.soul.soul_force = ap.soul.max_soul_force;
                                }
                            }
                        }
                        match ch {
                            SoulSeveringChoice::RuthlessWangQing => {
                                let severed_sid = if let Some(p_sid) = self.world().get::<StableId>(player).copied() {
                                    let target_pair = self
                                        .world()
                                        .resource::<crate::social::SocialGraph>()
                                        .relations
                                        .get(&p_sid.0)
                                        .and_then(|rels| {
                                            rels.iter()
                                                .find(|(_, r)| !r.bonds.is_empty())
                                                .map(|(other, r)| (StableId(*other), r.bonds.iter().copied().collect::<Vec<_>>()))
                                        });
                                    if let Some((other_sid, bonds)) = target_pair {
                                        let mut sg = self.world_mut().resource_mut::<crate::social::SocialGraph>();
                                        for b in bonds {
                                            sg.break_bond(p_sid, other_sid, b);
                                        }
                                        Some(other_sid.0)
                                    } else {
                                        None
                                    }
                                } else {
                                    None
                                };
                                self.world_mut().resource_mut::<AscensionPathsState>().soul.severed_bond_sid = severed_sid;
                                "Second Severing (Wang Qing / Ruthless) complete: mortal bond cut (+35 Max Soul-Force).".to_string()
                            }
                            SoulSeveringChoice::PassionateYouQing => {
                                let _ = spawn_phase8_creature_near(self, "karma_chain_enforcer", ppos);
                                "Second Severing (You Qing / Passionate) complete: defiant heart preserved (20% Sanity anchor floor, +25 Max Soul-Force)!".to_string()
                            }
                        }
                    }
                    _ => {
                        let fsid = spawn_phase8_creature_near(self, "soul_fenshen_clone", ppos);
                        let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                        ap.soul.severings[2] = true;
                        ap.soul.active_severing_trial = None;
                        ap.soul.fenshen_sid = fsid;
                        ap.soul.max_soul_force += 40;
                        ap.soul.soul_force = ap.soul.max_soul_force;
                        "Third Severing complete: your Past-Self splits into an autonomous physical Fenshen Clone!".to_string()
                    }
                };
                crate::cultivation::recompute_stats(self.world_mut(), player);
                summary
            }
            Phase8CultivationAction::ToggleFenshenOrder => {
                let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                if ap.soul.fenshen_sid.is_none() {
                    return Err("Complete the Third Soul-Severing to manifest a Fenshen Clone first.".to_string());
                }
                ap.soul.fenshen_guard_mode = !ap.soul.fenshen_guard_mode;
                if ap.soul.fenshen_guard_mode {
                    "Fenshen Clone ordered: Meditate & Anchor (+2 Soul-Force / 12t).".to_string()
                } else {
                    "Fenshen Clone ordered: Follow & Guard.".to_string()
                }
            }
            Phase8CultivationAction::BindSpiritBlade(item_sid) => {
                let max_slots = (1 + self.world().resource::<AscensionPathsState>().soul.soul_tier as usize).min(6);
                let found_name = {
                    let inv = self.world().get::<Inventory>(player).ok_or("No inventory.")?;
                    let mut hit: Option<String> = None;
                    for &ie in &inv.items {
                        if self.world().get::<StableId>(ie).is_some_and(|s| s.0 == item_sid) {
                            let is_blade = self
                                .world()
                                .get::<ItemKind>(ie)
                                .and_then(|k| self.content().items.get(&k.0))
                                .is_some_and(|d| d.category == crate::content::ItemCategory::Weapon);
                            if !is_blade {
                                return Err("Only real weapons (swords, blades, needles) may enter the Orbiting Spirit-Blade Ring.".to_string());
                            }
                            hit = Some(label(self.world(), ie).0);
                            break;
                        }
                    }
                    hit.ok_or("Item not found in inventory.")?
                };
                {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    if ap.soul.bound_blade_sids.contains(&item_sid) {
                        return Err("That weapon is already orbiting your Spirit-Blade Ring.".to_string());
                    }
                    if ap.soul.bound_blade_sids.len() >= max_slots {
                        return Err(format!("Orbiting Spirit-Blade Ring full ({max_slots}/{max_slots} slots)."));
                    }
                    ap.soul.bound_blade_sids.push(item_sid);
                    ap.soul.telekinetic_blades = ap.soul.bound_blade_sids.len() as u8;
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                format!("Bound [{found_name}] into your Orbiting Spirit-Blade Ring!")
            }
            Phase8CultivationAction::UnbindSpiritBlade(item_sid) => {
                {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    let before = ap.soul.bound_blade_sids.len();
                    ap.soul.bound_blade_sids.retain(|s| *s != item_sid);
                    if ap.soul.bound_blade_sids.len() == before {
                        return Err("Weapon is not bound in your Orbiting Spirit-Blade Ring.".to_string());
                    }
                    ap.soul.telekinetic_blades = ap.soul.bound_blade_sids.len() as u8;
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                "Recalled weapon from Orbiting Spirit-Blade Ring.".to_string()
            }
            Phase8CultivationAction::ToggleOutOfBodyYinSoul => {
                let active = self.world().resource::<AscensionPathsState>().soul.yin_soul_turns > 0;
                if active {
                    let (asid, apos) = {
                        let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                        ap.soul.yin_soul_turns = 0;
                        (ap.soul.yin_soul_anchor_sid.take(), ap.soul.yin_soul_anchor_pos.take())
                    };
                    if let Some(pos) = apos
                        && let Some(mut gp) = self.world_mut().get_mut::<GridPos>(player)
                    {
                        *gp = pos;
                    }
                    if let Some(sid) = asid
                        && let Some(ent) = self.world().resource::<crate::social::StableIndex>().get(StableId(sid))
                    {
                        let _ = self.world_mut().despawn(ent);
                    }
                    "Recalled your Yin-Soul back into your mortal body.".to_string()
                } else {
                    let sf = self.world().resource::<AscensionPathsState>().soul.soul_force;
                    if sf < 10 {
                        return Err("Need 10 Soul-Force to project your Yin-Soul out of body.".to_string());
                    }
                    let vsid = spawn_phase8_creature_near(self, "yin_soul_vessel", ppos);
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.soul.soul_force -= 10;
                    ap.soul.yin_soul_turns = 25;
                    ap.soul.yin_soul_anchor_sid = vsid;
                    ap.soul.yin_soul_anchor_pos = Some(ppos);
                    "Yin-Soul steps out of your resting vessel for 25 turns (guard your vessel!).".to_string()
                }
            }
            Phase8CultivationAction::SpawnMirrorLotusDecoys => {
                let sf = self.world().resource::<AscensionPathsState>().soul.soul_force;
                if sf < 12 {
                    return Err("Need 12 Soul-Force to unfold Mirror Lotus Decoys.".to_string());
                }
                let mut spawned = Vec::new();
                for _ in 0..2 {
                    if let Some(sid) = spawn_phase8_creature_near(self, "mirror_lotus_decoy", ppos) {
                        spawned.push(sid);
                    }
                }
                let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                ap.soul.soul_force -= 12;
                ap.soul.decoy_sids.extend(spawned.iter().copied());
                format!("Unfolded {} Mirror Lotus Decoy(s) that detonate in mental shards when struck!", spawned.len())
            }
            Phase8CultivationAction::SummonNineHeavensAscension => {
                let is_ready = {
                    let cult = self.world().get::<Cultivation>(player);
                    let ap = self.world().resource::<AscensionPathsState>();
                    let qi_ready = cult.is_some_and(|c| c.realm == "tribulation_transcendence");
                    let body_ready = ap.tixiu.realm == BodyTemperingRealm::ShatterVoidBodyGod;
                    let soul_ready = ap.soul.soul_tier >= 6;
                    qi_ready || body_ready || soul_ready
                };
                if !is_ready {
                    return Err("Reach Tribulation Transcendence, Body God (Tier 9), or Soul Sovereign (Tier 6) to summon the Nine-Heavens Ascension!".to_string());
                }
                if self.world().resource::<crate::cultivation::TribulationState>().active.is_some() {
                    return Err("A Heavenly Tribulation is already roaring overhead!".to_string());
                }
                let karma = self.world().get::<Cultivation>(player).map_or(0, |c| c.karma);
                crate::cultivation::start_tribulation(
                    self.world_mut(),
                    player,
                    9,
                    karma,
                    None,
                    10,
                );
                {
                    let mut ts = self.world_mut().resource_mut::<crate::cultivation::TribulationState>();
                    ts.ascension_storm = true;
                    ts.bolts_punched = 0;
                    ts.bolts_severed = 0;
                    ts.saboteur_spawned = false;
                }
                "Nine-Heavens Ascension Thunder gathers! 9 waves stand between you and the Golden Celestial Gate!".to_string()
            }
            Phase8CultivationAction::ToggleFistShatterThunderStance => {
                let mut ts = self.world_mut().resource_mut::<crate::cultivation::TribulationState>();
                ts.fist_shatter_stance = !ts.fist_shatter_stance;
                if ts.fist_shatter_stance {
                    "[Fist-Shatter Sky-Thunder] stance raised! Bare fists halve incoming bolts and harvest thunder-marrow!".to_string()
                } else {
                    "[Fist-Shatter Sky-Thunder] stance lowered.".to_string()
                }
            }
            Phase8CultivationAction::StepThroughCelestialGate => {
                if !self.world().resource::<ImmortalState>().celestial_gate_open {
                    return Err("Survive the Nine-Heavens Ascension Tribulation to open the Golden Celestial Gate first.".to_string());
                }
                let path_label = if self.world().resource::<AscensionPathsState>().tixiu.realm == BodyTemperingRealm::ShatterVoidBodyGod {
                    "Body-God Ascension"
                } else if self.world().resource::<AscensionPathsState>().soul.soul_tier >= 6 {
                    "Soul-Sovereign Ascension"
                } else {
                    "Nine-Heavens Qi Ascension"
                };
                spawn_ascension_stele_here(self, path_label);
                self.world_mut().resource_mut::<ImmortalState>().celestial_gate_open = false;
                let res = self.ascend_to_immortal_realm_inner(true, false)?;
                format!("{res} An Ascension Dao Stele remains etched into the mortal earth.")
            }
            Phase8CultivationAction::DefyCelestialGateEarthBound => {
                if !self.world().resource::<ImmortalState>().celestial_gate_open {
                    return Err("No open Golden Celestial Gate to defy.".to_string());
                }
                spawn_ascension_stele_here(self, "Earth-Bound Sovereign (Defied Heaven)");
                {
                    let mut imm = self.world_mut().resource_mut::<ImmortalState>();
                    imm.celestial_gate_open = false;
                    imm.earth_bound_sovereign = true;
                    imm.purge_heat = 45;
                }
                let p_name = self
                    .world()
                    .get::<DisplayName>(player)
                    .map_or_else(|| "Earth-Bound Sovereign".to_string(), |n| n.0.clone());
                let p_id = self.world().get::<StableId>(player).map_or(0, |s| s.0);
                let p_age = self.world().get::<crate::components::Persona>(player).map_or(100, |p| p.age);
                {
                    let mut clan = self.world_mut().resource_mut::<crate::family::ClanState>();
                    clan.reputation += 50;
                    clan.ancestors.push(crate::family::AncestorEntry {
                        id: p_id,
                        name: p_name,
                        realm: "Earth-Bound Sovereign".to_string(),
                        age: p_age,
                        cause: "Defied the Celestial Gate as Earth-Bound Sovereign".to_string(),
                        epithet: "Earth-Bound Patriarch".to_string(),
                    });
                }
                if let Some(mut ap) = self.world_mut().get_resource_mut::<AscensionPathsState>() {
                    ap.tixiu.crucible_progress += 250;
                    ap.soul.max_soul_force += 30;
                }
                "You shatter the Golden Celestial Gate and stay as an Earth-Bound Sovereign! Heaven remembers your defiance.".to_string()
            }
        };

        if record {
            self.push_replay(ReplayCommand::Phase8Act(act));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
