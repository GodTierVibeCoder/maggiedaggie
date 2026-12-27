//! Phase 11 (`v0.5.30`): Tactical Combat Telegraphs & Secret Realm Set-Pieces.
//! - 2-turn ground danger telegraphs (`PendingTelegraphs`) for giant 2x2 bosses, guardians, and apex attacks.
//! - Secret Realm floor set-pieces: Rival Expedition squads, Array-Node Vault puzzles, and Ancient Inheritance Altars.

use crate::components::*;
use crate::content::{BiomeDef, BiomeKind, Element};
use crate::furniture::{FurnitureAction, spawn_furniture};
use crate::grid::{Direction, GridPos};
use crate::mapgen::GeneratedMap;
use crate::rng::{SimRng, streams};
use crate::sim::Simulation;
use crate::systems::push_log;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Geometric footprint for a ground-telegraphed attack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TelegraphShape {
    Ring3x3,
    Cross5,
    Line5(Direction),
}

impl TelegraphShape {
    pub fn cells_around(self, center: GridPos) -> Vec<GridPos> {
        let mut out = Vec::new();
        match self {
            Self::Ring3x3 => {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        out.push(GridPos::new(center.x + dx, center.y + dy));
                    }
                }
            }
            Self::Cross5 => {
                out.push(center);
                for step in 1..=2 {
                    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        out.push(GridPos::new(center.x + dx * step, center.y + dy * step));
                    }
                }
            }
            Self::Line5(dir) => {
                let (dx, dy) = dir.delta();
                for step in 0..5 {
                    out.push(GridPos::new(center.x + dx * step, center.y + dy * step));
                }
            }
        }
        out
    }
}

/// A live telegraphed danger zone counting down to detonation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroundTelegraph {
    pub id: u64,
    pub source_sid: u64,
    pub label: String,
    pub center: GridPos,
    pub cells: Vec<GridPos>,
    pub turns_left: u8,
    pub damage: i32,
    #[serde(default)]
    pub element: Option<Element>,
    #[serde(default)]
    pub is_tribulation: bool,
}

/// Active ground telegraphs on the current floor (persisted in saves).
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingTelegraphs {
    #[serde(default)]
    pub next_id: u64,
    #[serde(default)]
    pub entries: Vec<GroundTelegraph>,
}

/// Schedule a telegraphed danger zone on the active map.
#[allow(clippy::too_many_arguments)]
pub fn declare_telegraph(
    world: &mut World,
    source_sid: u64,
    center: GridPos,
    shape: TelegraphShape,
    label: &str,
    damage: i32,
    element: Option<Element>,
    delay_turns: u8,
) -> u64 {
    let cells: Vec<GridPos> = {
        let map = world.resource::<crate::grid::TileMap>();
        shape
            .cells_around(center)
            .into_iter()
            .filter(|p| map.in_bounds(*p))
            .collect()
    };
    let id = {
        let mut pt = world.resource_mut::<PendingTelegraphs>();
        pt.next_id = pt.next_id.wrapping_add(1);
        let nid = pt.next_id;
        pt.entries.push(GroundTelegraph {
            id: nid,
            source_sid,
            label: label.to_string(),
            center,
            cells,
            turns_left: delay_turns.max(1),
            damage: damage.max(1),
            element,
            is_tribulation: false,
        });
        nid
    };
    push_log(
        world,
        format!("Danger! {} telegraphs a strike ({} turn(s) remaining)!", label, delay_turns.max(1)),
    );
    id
}

/// Count down active ground telegraphs and detonate any reaching zero.
pub fn tick_telegraphs(world: &mut World) {
    let firing: Vec<GroundTelegraph> = {
        let mut pt = world.resource_mut::<PendingTelegraphs>();
        let mut ready = Vec::new();
        let mut keep = Vec::new();
        for mut t in pt.entries.drain(..) {
            if t.turns_left <= 1 {
                t.turns_left = 0;
                ready.push(t);
            } else {
                t.turns_left -= 1;
                keep.push(t);
            }
        }
        pt.entries = keep;
        ready
    };

    for tg in firing {
        let hit_set: BTreeSet<GridPos> = tg.cells.iter().copied().collect();
        let targets: Vec<(Entity, GridPos)> = world
            .query_filtered::<(Entity, &StableId, &GridPos), (With<Health>, Without<Dead>)>()
            .iter(world)
            .filter(|(_, sid, p)| sid.0 != tg.source_sid && hit_set.contains(*p))
            .map(|(e, _, p)| (e, *p))
            .collect();

        let mut bonus_total = 0;
        if let Some(elem) = tg.element {
            for &pos in &tg.cells {
                bonus_total += crate::surfaces::react_element_at(world, pos, elem);
            }
        }
        let eff_dmg = tg.damage + (bonus_total / tg.cells.len().max(1) as i32);
        let hits = targets.len();
        let src_ent = world
            .get_resource::<crate::social::StableIndex>()
            .and_then(|idx| idx.get(StableId(tg.source_sid)));
        let mut last_dmg = eff_dmg;
        for (target, _) in targets {
            let t_max = world.get::<Health>(target).map_or(40, |h| h.max.max(20));
            let scaled_dmg = eff_dmg.max(t_max * 22 / 100);
            last_dmg = scaled_dmg;
            crate::systems::deal_systemic_damage(world, target, src_ent, scaled_dmg);
        }
        if hits > 0 {
            push_log(
                world,
                format!("{} detonates, slamming {hits} creature(s) for {last_dmg} damage!", tg.label),
            );
        } else {
            push_log(
                world,
                format!("{} strikes empty ground cleanly!", tg.label),
            );
        }
    }
}

/// Spawn Secret Realm set-pieces on deeper `BiomeKind::Realm` floors:
/// - 1 Rival Expedition Party (2-3 named disciples from a competing sect/clan)
/// - 1 Sealed Treasury Vault guarded by `vault_spirit_barrier` + 2 `vault_array_node` props
/// - 1 Ancient Inheritance Altar with 3 risk/reward choices
pub fn spawn_secret_realm_setpieces(
    sim: &mut Simulation,
    biome: &BiomeDef,
    layout: &GeneratedMap,
    floor: u8,
    seed: u64,
) {
    spawn_dungeon_tactical_setpieces(sim, biome, layout, floor, seed);
    if biome.kind != BiomeKind::Realm || layout.rooms.len() < 4 {
        return;
    }
    let reg = sim.content().clone();
    let mut rng = SimRng::derive(seed, streams::SPAWNING + 1100 + floor as u64);
    let is_imm = sim.immortal_state().current_world != "mortal_jianghu";

    // 1. Rival Expedition Party (2-3 named disciples exploring room 1).
    let sect_choices: &[(&str, &str)] = if is_imm {
        &[
            ("imm_clan_taiyi_sword", "Taiyi Sword Clan"),
            ("imm_clan_phoenix_zhuque", "Zhuque Phoenix Clan"),
            ("imm_clan_white_tiger_slaughter", "Baihu Slaughter Hall"),
        ]
    } else {
        &[
            ("azure_cloud_sect", "Azure Cloud Sect"),
            ("black_wind_bandits", "Black Wind Raiders"),
            ("crimson_lotus", "Crimson Lotus Hall"),
        ]
    };
    let (rival_fac, rival_sect_name) = sect_choices[rng.below(sect_choices.len() as u32) as usize];
    let squad_kind = if is_imm && reg.creatures.contains_key("heavenly_enforcer") {
        "heavenly_enforcer"
    } else if reg.creatures.contains_key("sect_disciple") {
        "sect_disciple"
    } else {
        "jackal_bandit"
    };
    let squad_room = &layout.rooms[1];
    let party_size = rng.range_inclusive(2, 3) as usize;
    for i in 0..party_size {
        if let Some(spot) = sim.nearest_free_cell_except(squad_room.random_cell(&mut rng), &[])
            && let Ok(e) = sim.spawn_creature_with_rng(squad_kind, spot, false, Some(&mut rng))
        {
            let title = if i == 0 { "Senior Disciple" } else { "Scout" };
            sim.world_mut()
                .entity_mut(e)
                .remove::<HostileAi>()
                .insert((
                    NeutralAi,
                    Faction(rival_fac.to_string()),
                    DisplayName(format!("{rival_sect_name} {title}")),
                    RivalExpeditionMember {
                        sect_name: rival_sect_name.to_string(),
                        is_leader: i == 0,
                    },
                ));
        }
    }

    // 2. Sealed Treasury Vault + 2 Array Nodes in separate chambers.
    if reg.furniture.contains_key("vault_array_node") && reg.furniture.contains_key("vault_spirit_barrier") {
        let vault_room = &layout.rooms[layout.rooms.len() - 2];
        let vcenter = vault_room.center();
        let barrier_spot = sim.nearest_free_cell_except(vcenter, &[]).unwrap_or(vcenter);
        let _ = spawn_furniture(
            sim.world_mut(),
            "vault_spirit_barrier",
            Some("spirit_jade"),
            barrier_spot,
            None,
            true,
            None,
        );
        // Put a treasure chest right behind the barrier inside the same chamber.
        if reg.furniture.contains_key("wooden_chest") {
            let chest_spot = Direction::ALL
                .iter()
                .map(|d| barrier_spot.step(*d))
                .find(|p| sim.tile_map().is_walkable(*p) && *p != barrier_spot)
                .unwrap_or(barrier_spot);
            if let Some(chest) = spawn_furniture(
                sim.world_mut(),
                "wooden_chest",
                Some("spirit_jade"),
                chest_spot,
                None,
                true,
                None,
            ) {
                if let Some(mut pf) = sim.world_mut().get_mut::<PlacedFurniture>(chest) {
                    pf.locked = true;
                }
                let loot_id = if is_imm && reg.items.contains_key("immortal_spirit_jade") {
                    "immortal_spirit_jade"
                } else if reg.items.contains_key("mid_spirit_stone") {
                    "mid_spirit_stone"
                } else {
                    "low_spirit_stone"
                };
                if let Ok(item) = sim.spawn_item(loot_id, chest_spot) {
                    sim.world_mut().entity_mut(item).remove::<GridPos>();
                    if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(chest) {
                        inv.items.push(item);
                    }
                }
            }
        }
        // Place 2 Elemental Array Nodes in distinct rooms so players hunt them down.
        let r_a = &layout.rooms[1];
        let r_b = &layout.rooms[2.min(layout.rooms.len() - 1)];
        for node_room in [r_a, r_b] {
            if let Some(nspot) = sim.nearest_free_cell_except(node_room.random_cell(&mut rng), &[]) {
                let _ = spawn_furniture(
                    sim.world_mut(),
                    "vault_array_node",
                    Some("bronze"),
                    nspot,
                    None,
                    false,
                    None,
                );
            }
        }
    }

    // 3. Ancient Inheritance Altar in room 2.
    if reg.furniture.contains_key("ancient_inheritance_altar") {
        let altar_room = &layout.rooms[2];
        let aspot = sim.nearest_free_cell_except(altar_room.center(), &[]).unwrap_or(altar_room.center());
        if !matches!(sim.tile_map().get(aspot), crate::grid::Tile::StairsDown | crate::grid::Tile::StairsUp) {
            let _ = spawn_furniture(
                sim.world_mut(),
                "ancient_inheritance_altar",
                Some("spirit_jade"),
                aspot,
                None,
                false,
                None,
            );
        }
    }
}

/// Handle interactions with Secret Realm Array Nodes and Ancient Inheritance Altars.
pub fn handle_secret_realm_furniture(
    sim: &mut Simulation,
    player: Entity,
    fe: Entity,
    fpos: GridPos,
    def_id: &str,
    act: FurnitureAction,
) -> Result<String, String> {
    match (def_id, act) {
        ("vault_array_node", FurnitureAction::DecodeArrayNode) => {
            if let Ok(ent) = sim.world_mut().get_entity_mut(fe) {
                ent.despawn();
            }
            let _ = crate::skills::practice(sim.world_mut(), player, crate::skills::SkillId::ArrayComprehension, 14);
            let unlocked = clear_vault_barriers_if_ready(sim.world_mut());
            if unlocked {
                Ok("You carefully unravel the final seal glyph! All array nodes neutralized, and the Sealed Vault Spirit-Barrier shatters open!".to_string())
            } else {
                Ok("You decode and silently deactivate one Elemental Array Node (+Formation XP).".to_string())
            }
        }
        ("vault_array_node", FurnitureAction::SmashArrayNode) => {
            if let Ok(ent) = sim.world_mut().get_entity_mut(fe) {
                ent.despawn();
            }
            // Brute-force backlash + construct guardian wakeup.
            if let Some(mut hp) = sim.world_mut().get_mut::<Health>(player) {
                hp.current = (hp.current - 4).max(1);
            }
            let ckind = if sim.content().creatures.contains_key("bronze_puppet") {
                "bronze_puppet"
            } else {
                "jackal_bandit"
            };
            let spawn_spot = Direction::ALL
                .iter()
                .map(|d| fpos.step(*d))
                .find(|p| sim.tile_map().is_walkable(*p))
                .unwrap_or(fpos);
            if let Ok(g) = sim.spawn_creature(ckind, spawn_spot, false) {
                sim.world_mut().entity_mut(g).remove::<NeutralAi>().insert(HostileAi);
            }
            // Phase 23: Griefing masterclass! Awakened Vault Guardian slams nearby Rival Expedition members!
            let nearby_rival = sim.world().iter_entities().find_map(|er| {
                (er.get::<Dead>().is_none()
                    && er.get::<RivalExpeditionMember>().is_some()
                    && er.get::<GridPos>().is_some_and(|p| p.chebyshev(fpos) <= 6))
                .then(|| (er.id(), er.get::<DisplayName>().map_or_else(|| "rival".to_string(), |d| d.0.clone())))
            });
            let grief_note = if let Some((re, rname)) = nearby_rival {
                if let Some(mut hp) = sim.world_mut().get_mut::<Health>(re) {
                    hp.current = (hp.current - 8).max(1);
                }
                format!(" Griefing masterclass! The awakened Vault Guardian slams {rname} (-8 HP) while you slip past!")
            } else {
                String::new()
            };
            let unlocked = clear_vault_barriers_if_ready(sim.world_mut());
            if unlocked {
                Ok(format!("You smash the final array node (-4 HP, construct awakens)! The Sealed Vault Spirit-Barrier shatters open!{grief_note}"))
            } else {
                Ok(format!("You smash the array node with brute force (-4 HP)! A guardian construct awakens nearby!{grief_note}"))
            }
        }
        ("ancient_inheritance_altar", FurnitureAction::InheritanceAcceptForbidden) => {
            lock_altar_once(sim.world_mut(), fe)?;
            let stage_req = sim
                .world()
                .get::<Cultivation>(player)
                .and_then(|c| sim.content().realms.get(&c.realm))
                .map_or(80, |r| r.progress_per_stage);
            let gain = (stage_req * 18 / 100).max(45);
            crate::cultivation::add_progress(sim.world_mut(), player, gain);
            if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
                c.karma = (c.karma - 20).clamp(-100, 100);
            }
            if let Some(mut ps) = sim.world_mut().get_mut::<crate::persona_stats::PersonaStats>(player) {
                ps.willpower = (ps.willpower + 3).min(100);
            }
            Ok(format!("Blood-script pours into your sea of consciousness! (+{gain} cultivation progress, +3 Willpower, -20 Karma)."))
        }
        ("ancient_inheritance_altar", FurnitureAction::InheritanceCopyRubbing) => {
            lock_altar_once(sim.world_mut(), fe)?;
            let stage_req = sim
                .world()
                .get::<Cultivation>(player)
                .and_then(|c| sim.content().realms.get(&c.realm))
                .map_or(80, |r| r.progress_per_stage);
            let gain = (stage_req * 8 / 100).max(18);
            crate::cultivation::add_progress(sim.world_mut(), player, gain);
            let _ = crate::skills::practice(sim.world_mut(), player, crate::skills::SkillId::TalismanInscription, 12);
            Ok(format!("You bow respectfully and transcribe the clean Dao verses (+{gain} cultivation progress, +Inscription XP)."))
        }
        ("ancient_inheritance_altar", FurnitureAction::InheritancePlunderRelic) => {
            lock_altar_once(sim.world_mut(), fe)?;
            let loot_id = if sim.content().items.contains_key("heavenfall_star_iron") {
                "heavenfall_star_iron"
            } else if sim.content().items.contains_key("mid_spirit_stone") {
                "mid_spirit_stone"
            } else {
                "low_spirit_stone"
            };
            if let Ok(item) = sim.spawn_item(loot_id, fpos) {
                let salt = sim.world().get::<StableId>(item).map_or(0, |s| s.0);
                crate::proc_systems::attach_procedural_curio(
                    sim.world_mut(),
                    item,
                    salt.wrapping_add(fpos.x as u64 * 31 + fpos.y as u64),
                    "Ancient Inheritance Altar".to_string(),
                );
                sim.world_mut().entity_mut(item).remove::<GridPos>();
                if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(player) {
                    inv.items.push(item);
                }
            }
            let gkind = if sim.content().creatures.contains_key("moss_jiangshi") {
                "moss_jiangshi"
            } else {
                "jackal_bandit"
            };
            let spawn_spot = Direction::ALL
                .iter()
                .map(|d| fpos.step(*d))
                .find(|p| sim.tile_map().is_walkable(*p))
                .unwrap_or(fpos);
            if let Ok(g) = sim.spawn_creature(gkind, spawn_spot, false) {
                sim.world_mut().entity_mut(g).remove::<NeutralAi>().insert(HostileAi);
            }
            Ok(format!("You pry free a buried relic ({loot_id})! An ancient remnant guardian rises to defend the tomb!"))
        }
        _ => Err("That action cannot be used on this Secret Realm fixture.".to_string()),
    }
}

fn lock_altar_once(world: &mut World, fe: Entity) -> Result<(), String> {
    let Some(mut pf) = world.get_mut::<PlacedFurniture>(fe) else {
        return Err("Altar missing.".to_string());
    };
    if pf.locked {
        return Err("This Ancient Inheritance Altar has already been claimed.".to_string());
    }
    pf.locked = true;
    Ok(())
}

fn clear_vault_barriers_if_ready(world: &mut World) -> bool {
    let nodes_left = world
        .iter_entities()
        .filter(|e| e.get::<PlacedFurniture>().is_some_and(|pf| pf.def_id == "vault_array_node"))
        .count();
    if nodes_left > 0 {
        return false;
    }
    let barriers: Vec<Entity> = world
        .iter_entities()
        .filter(|e| e.get::<PlacedFurniture>().is_some_and(|pf| pf.def_id == "vault_spirit_barrier"))
        .map(|e| e.id())
        .collect();
    for b in barriers {
        if let Ok(ent) = world.get_entity_mut(b) {
            ent.despawn();
        }
    }
    let locked_chests: Vec<Entity> = world
        .iter_entities()
        .filter(|e| {
            e.get::<PlacedFurniture>().is_some_and(|pf| {
                pf.def_id == "wooden_chest"
                    && pf.locked
                    && pf.material == "spirit_jade"
            })
        })
        .map(|e| e.id())
        .collect();
    for ce in locked_chests {
        if let Some(mut pf) = world.get_mut::<PlacedFurniture>(ce) {
            pf.locked = false;
        }
    }
    true
}

/// Phase 23: Active Mijing Rival Expedition AI hunts `vault_array_node`s and `ancient_inheritance_altar`s!
pub fn tick_rival_expedition_ai(world: &mut World) {
    let rivals: Vec<(Entity, GridPos, String)> = world
        .iter_entities()
        .filter_map(|er| {
            if er.get::<Dead>().is_some() || er.get::<RivalExpeditionMember>().is_none() {
                return None;
            }
            let pos = er.get::<GridPos>().copied()?;
            let nm = er.get::<DisplayName>().map_or_else(|| "Rival Disciple".to_string(), |d| d.0.clone());
            Some((er.id(), pos, nm))
        })
        .collect();
    if rivals.is_empty() {
        return;
    }
    for (re, rpos, rname) in rivals {
        let target = world
            .iter_entities()
            .filter_map(|er| {
                let pf = er.get::<PlacedFurniture>()?;
                let gp = er.get::<GridPos>().copied()?;
                let is_node = pf.def_id == "vault_array_node";
                let is_altar = pf.def_id == "ancient_inheritance_altar" && !pf.locked;
                (is_node || is_altar).then_some((gp.chebyshev(rpos), er.id(), gp, is_node))
            })
            .min_by_key(|(d, _, _, _)| *d);
        let Some((dist, te, tpos, is_node)) = target else {
            continue;
        };
        if dist <= 1 {
            if is_node {
                if let Ok(ent) = world.get_entity_mut(te) {
                    ent.despawn();
                }
                let _ = clear_vault_barriers_if_ready(world);
                push_log(world, format!("Rival {rname} decodes an Elemental Array Node ahead of you!"));
            } else {
                if let Some(mut pf) = world.get_mut::<PlacedFurniture>(te) {
                    pf.locked = true;
                }
                push_log(world, format!("Rival {rname} plunders the Ancient Inheritance Altar before you!"));
            }
        } else if let Some(dir) = Direction::toward(rpos, tpos) {
            let next = rpos.step(dir);
            let walkable = {
                let map = world.resource::<crate::grid::TileMap>();
                map.in_bounds(next) && map.is_walkable(next)
            };
            let occupied = world.iter_entities().any(|er| {
                er.id() != re
                    && er.get::<Dead>().is_none()
                    && er.get::<BlocksMovement>().is_some()
                    && er.get::<GridPos>().copied() == Some(next)
            });
            if walkable && !occupied
                && let Some(mut gp) = world.get_mut::<GridPos>(re)
            {
                *gp = next;
            }
        }
    }
}

/// Returns true if `def_id` is an interactive Batch 2 dungeon combat set-piece.
pub fn is_dungeon_setpiece_def(def_id: &str) -> bool {
    matches!(def_id, "lamp_oil_jar" | "hanging_temple_bell" | "cracked_stone_pillar")
}

/// Find an interactive dungeon set-piece entity at `pos`, if any.
pub fn setpiece_at(world: &World, pos: GridPos) -> Option<Entity> {
    world.iter_entities().find_map(|er| {
        let pf = er.get::<PlacedFurniture>()?;
        (er.get::<GridPos>().copied() == Some(pos) && is_dungeon_setpiece_def(&pf.def_id))
            .then_some(er.id())
    })
}

/// Spawn interactive dungeon combat set-pieces (lamp-oil vats, hanging temple bells, cracked pillars)
/// on `BiomeKind::Realm` floors using an isolated derived RNG stream so existing spawns never shift.
pub fn spawn_dungeon_tactical_setpieces(
    sim: &mut Simulation,
    biome: &BiomeDef,
    layout: &GeneratedMap,
    floor: u8,
    seed: u64,
) {
    if biome.kind != BiomeKind::Realm || layout.rooms.len() < 2 {
        return;
    }
    let reg = sim.content().clone();
    let mut rng = SimRng::derive(seed, streams::SPAWNING + 1160 + floor as u64);
    let room_count = layout.rooms.len();
    let is_clear_spot = |s: &Simulation, p: GridPos| -> bool {
        s.tile_map().is_walkable(p)
            && !matches!(
                s.tile_map().get(p),
                crate::grid::Tile::StairsDown | crate::grid::Tile::StairsUp
            )
    };

    if reg.furniture.contains_key("lamp_oil_jar") {
        for slot in 0..2usize {
            let ridx = (1 + slot) % room_count;
            let cand = layout.rooms[ridx].random_cell(&mut rng);
            if let Some(spot) = sim.nearest_free_cell_except(cand, &[])
                && is_clear_spot(sim, spot)
            {
                let _ = spawn_furniture(sim.world_mut(), "lamp_oil_jar", Some("sandstone"), spot, None, false, None);
            }
        }
    }
    if reg.furniture.contains_key("hanging_temple_bell") {
        let ridx = (room_count / 2).max(1).min(room_count - 1);
        let cand = layout.rooms[ridx].random_cell(&mut rng);
        if let Some(spot) = sim.nearest_free_cell_except(cand, &[])
            && is_clear_spot(sim, spot)
        {
            let _ = spawn_furniture(sim.world_mut(), "hanging_temple_bell", Some("bronze"), spot, None, false, None);
        }
    }
    if reg.furniture.contains_key("cracked_stone_pillar") {
        let pillars = if room_count >= 5 { 2 } else { 1 };
        for slot in 0..pillars {
            let ridx = (room_count - 1).saturating_sub(slot).max(1);
            let cand = layout.rooms[ridx].random_cell(&mut rng);
            if let Some(spot) = sim.nearest_free_cell_except(cand, &[])
                && is_clear_spot(sim, spot)
            {
                let _ = spawn_furniture(sim.world_mut(), "cracked_stone_pillar", Some("basalt"), spot, None, false, None);
            }
        }
    }
}

/// Trigger an interactive dungeon combat set-piece (`lamp_oil_jar`, `hanging_temple_bell`, `cracked_stone_pillar`).
pub fn trigger_dungeon_setpiece(
    world: &mut World,
    actor: Entity,
    fe: Entity,
    elem: Option<Element>,
) -> Result<String, String> {
    let (Some(fpos), Some(pf)) = (
        world.get::<GridPos>(fe).copied(),
        world.get::<PlacedFurniture>(fe).cloned(),
    ) else {
        return Err("Set-piece fixture is missing.".to_string());
    };
    let actor_pos = world.get::<GridPos>(actor).copied();

    match pf.def_id.as_str() {
        "lamp_oil_jar" => {
            if let Ok(ent) = world.get_entity_mut(fe) {
                ent.despawn();
            }
            let mut cells = Vec::new();
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let cp = GridPos::new(fpos.x + dx, fpos.y + dy);
                    if world.resource::<crate::grid::TileMap>().in_bounds(cp)
                        && world.resource::<crate::grid::TileMap>().is_walkable(cp)
                    {
                        cells.push(cp);
                        crate::surfaces::place_surface(world, cp, crate::surfaces::SurfaceKind::AlcoholSpill, Some(8));
                    }
                }
            }
            let ignite = matches!(elem, Some(Element::Fire | Element::Metal));
            let cell_pairs: Vec<(i32, i32)> = cells.iter().map(|p| (p.x, p.y)).collect();
            if ignite {
                let _ = crate::surfaces::react_element_at(world, fpos, Element::Fire);
                let targets: Vec<Entity> = world
                    .query_filtered::<(Entity, &GridPos), (With<Health>, Without<Dead>)>()
                    .iter(world)
                    .filter(|(_, p)| cells.contains(p))
                    .map(|(e, _)| e)
                    .collect();
                for t in targets {
                    crate::systems::deal_systemic_damage(world, t, Some(actor), 8);
                }
                let mut q = world.resource_mut::<crate::scene_popups::ScenePopupQueue>();
                q.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                    cx: fpos.x, cy: fpos.y, cells: cell_pairs, motif: "fire_burst".to_string(), color_slot: 28, shockwave: true,
                });
                q.push_vfx(crate::scene_popups::VfxEvent::CameraPulse { shake_px: 5, duration_ms: 170, flash_slot: 28 });
                q.push_floating(fpos, "OIL BLAST!", "smash");
                let msg = "BOOM! The shattered oil vat erupts into a blazing 3x3 inferno!".to_string();
                push_log(world, msg.clone());
                Ok(msg)
            } else {
                let mut q = world.resource_mut::<crate::scene_popups::ScenePopupQueue>();
                q.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                    cx: fpos.x, cy: fpos.y, cells: cell_pairs, motif: "water_splash".to_string(), color_slot: 29, shockwave: false,
                });
                q.push_floating(fpos, "OIL SPLASH!", "status");
                let msg = "The lamp-oil vat shatters, drenching the surrounding 3x3 area in flammable oil!".to_string();
                push_log(world, msg.clone());
                Ok(msg)
            }
        }
        "hanging_temple_bell" => {
            if pf.locked {
                return Err("This temple bell has already cracked and rung hollow.".to_string());
            }
            if let Some(mut pfm) = world.get_mut::<PlacedFurniture>(fe) {
                pfm.locked = true;
            }
            let actor_is_ranged = actor_pos.is_some_and(|ap| ap.chebyshev(fpos) >= 2);
            let stunned_targets: Vec<Entity> = world
                .query_filtered::<(Entity, &GridPos), (With<Health>, Without<Dead>)>()
                .iter(world)
                .filter(|(e, p)| {
                    p.chebyshev(fpos) <= 4
                        && !(*e == actor && actor_is_ranged)
                        && !(!actor_is_ranged && *e == actor)
                })
                .map(|(e, _)| e)
                .collect();
            let hit_count = stunned_targets.len();
            for t in stunned_targets {
                crate::surfaces::apply_stun(world, t, 2);
                crate::systems::deal_systemic_damage(world, t, Some(actor), 4);
            }
            // Pull nearby hostile creatures slightly toward the ringing bell (floor alert).
            let alerted: Vec<(Entity, GridPos)> = world
                .query_filtered::<(Entity, &GridPos), (With<HostileAi>, Without<Dead>)>()
                .iter(world)
                .filter(|(_, p)| p.chebyshev(fpos) > 4 && p.chebyshev(fpos) <= 14)
                .map(|(e, p)| (e, *p))
                .collect();
            let alert_count = alerted.len();
            for (he, hp) in alerted {
                if let Some(dir) = Direction::toward(hp, fpos) {
                    let next = hp.step(dir);
                    if world.resource::<crate::grid::TileMap>().is_walkable(next)
                        && !world.iter_entities().any(|er| {
                            er.get::<Dead>().is_none()
                                && er.get::<BlocksMovement>().is_some()
                                && er.get::<GridPos>().copied() == Some(next)
                        })
                        && let Some(mut gp) = world.get_mut::<GridPos>(he)
                    {
                        *gp = next;
                    }
                }
            }
            let mut q = world.resource_mut::<crate::scene_popups::ScenePopupQueue>();
            q.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                cx: fpos.x, cy: fpos.y, cells: vec![(fpos.x, fpos.y)], motif: "void_shockwave".to_string(), color_slot: 29, shockwave: true,
            });
            q.push_vfx(crate::scene_popups::VfxEvent::CameraPulse { shake_px: 5, duration_ms: 180, flash_slot: 29 });
            q.push_floating(fpos, "SONIC GONG!", "crit");
            let msg = format!("BONG! The temple bell unleashes a stunning shockwave ({hit_count} stunned, {alert_count} alerted)!");
            push_log(world, msg.clone());
            Ok(msg)
        }
        "cracked_stone_pillar" => {
            if let Ok(ent) = world.get_entity_mut(fe) {
                ent.despawn();
            }
            let mut collapse_cells = vec![fpos];
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                if collapse_cells.len() >= 3 {
                    break;
                }
                let cp = GridPos::new(fpos.x + dx, fpos.y + dy);
                if world.resource::<crate::grid::TileMap>().in_bounds(cp)
                    && world.resource::<crate::grid::TileMap>().is_walkable(cp)
                    && !matches!(
                        world.resource::<crate::grid::TileMap>().get(cp),
                        crate::grid::Tile::StairsDown | crate::grid::Tile::StairsUp
                    )
                {
                    collapse_cells.push(cp);
                }
            }
            let victims: Vec<(Entity, GridPos)> = world
                .query_filtered::<(Entity, &GridPos), (With<Health>, Without<Dead>)>()
                .iter(world)
                .filter(|(_, p)| collapse_cells.contains(p))
                .map(|(e, p)| (e, *p))
                .collect();
            for (v, vp) in victims {
                // Push victim onto a safe walkable cell outside the rubble before converting tiles.
                let safe = Direction::ALL
                    .iter()
                    .map(|d| vp.step(*d))
                    .find(|p| {
                        !collapse_cells.contains(p)
                            && world.resource::<crate::grid::TileMap>().in_bounds(*p)
                            && world.resource::<crate::grid::TileMap>().is_walkable(*p)
                            && !world.iter_entities().any(|er| {
                                er.get::<Dead>().is_none()
                                    && er.get::<BlocksMovement>().is_some()
                                    && er.get::<GridPos>().copied() == Some(*p)
                            })
                    });
                if let Some(sp) = safe
                    && let Some(mut gp) = world.get_mut::<GridPos>(v)
                {
                    *gp = sp;
                }
                crate::systems::deal_systemic_damage(world, v, Some(actor), 10);
                crate::surfaces::apply_stun(world, v, 1);
            }
            let mut blocked = 0usize;
            for &cp in &collapse_cells {
                let is_stair = matches!(
                    world.resource::<crate::grid::TileMap>().get(cp),
                    crate::grid::Tile::StairsDown | crate::grid::Tile::StairsUp
                );
                let someone_here = world.iter_entities().any(|er| {
                    er.get::<Dead>().is_none()
                        && er.get::<BlocksMovement>().is_some()
                        && er.get::<GridPos>().copied() == Some(cp)
                });
                if !is_stair && !someone_here {
                    world.resource_mut::<crate::grid::TileMap>().set(cp, crate::grid::Tile::Wall);
                    blocked += 1;
                }
            }
            crate::systems::invalidate_all_viewsheds(world);
            let cell_pairs: Vec<(i32, i32)> = collapse_cells.iter().map(|p| (p.x, p.y)).collect();
            let mut q = world.resource_mut::<crate::scene_popups::ScenePopupQueue>();
            q.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                cx: fpos.x, cy: fpos.y, cells: cell_pairs, motif: "earth_crack".to_string(), color_slot: 14, shockwave: true,
            });
            q.push_vfx(crate::scene_popups::VfxEvent::CameraPulse { shake_px: 6, duration_ms: 200, flash_slot: 14 });
            q.push_floating(fpos, "PILLAR COLLAPSE!", "smash");
            let msg = format!("CRACK! The pillar collapses into {blocked} tile(s) of blocking rubble!");
            push_log(world, msg.clone());
            Ok(msg)
        }
        _ => Err("That fixture is not an interactive combat set-piece.".to_string()),
    }
}
