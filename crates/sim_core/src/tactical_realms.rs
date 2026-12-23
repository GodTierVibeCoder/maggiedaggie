//! Phase 11 (`v0.5.30`): Tactical Combat Telegraphs & Secret Realm Set-Pieces.
//! - 2-turn ground danger telegraphs (`PendingTelegraphs`) for giant 2x2 bosses, guardians, and apex attacks.
//! - Secret Realm floor set-pieces: Rival Expedition squads, Array-Node Vault puzzles, and Ancient Inheritance Altars.

use crate::components::*;
use crate::content::{BiomeDef, BiomeKind, Element};
use crate::events::{EventQueue, SimEvent};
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
    let map = world.resource::<crate::grid::TileMap>().clone();
    let cells: Vec<GridPos> = shape
        .cells_around(center)
        .into_iter()
        .filter(|p| map.in_bounds(*p))
        .collect();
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
        for (target, _) in targets {
            world.resource_mut::<EventQueue>().push(SimEvent::Damage {
                target,
                source: None,
                amount: eff_dmg,
            });
        }
        if hits > 0 {
            push_log(
                world,
                format!("{} detonates, slamming {hits} creature(s) for {eff_dmg} damage!", tg.label),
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
            let unlocked = clear_vault_barriers_if_ready(sim.world_mut());
            if unlocked {
                Ok("You smash the final array node (-4 HP, construct awakens)! The Sealed Vault Spirit-Barrier shatters open!".to_string())
            } else {
                Ok("You smash the array node with brute force (-4 HP)! A guardian construct awakens nearby!".to_string())
            }
        }
        ("ancient_inheritance_altar", FurnitureAction::InheritanceAcceptForbidden) => {
            lock_altar_once(sim.world_mut(), fe)?;
            crate::cultivation::add_progress(sim.world_mut(), player, 45);
            if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
                c.karma = (c.karma - 20).clamp(-100, 100);
            }
            if let Some(mut ps) = sim.world_mut().get_mut::<crate::persona_stats::PersonaStats>(player) {
                ps.willpower = (ps.willpower + 3).min(100);
            }
            Ok("Blood-script pours into your sea of consciousness! (+45 cultivation progress, +3 Willpower, -20 Karma).".to_string())
        }
        ("ancient_inheritance_altar", FurnitureAction::InheritanceCopyRubbing) => {
            lock_altar_once(sim.world_mut(), fe)?;
            crate::cultivation::add_progress(sim.world_mut(), player, 18);
            let _ = crate::skills::practice(sim.world_mut(), player, crate::skills::SkillId::TalismanInscription, 12);
            Ok("You bow respectfully and transcribe the clean Dao verses (+18 cultivation progress, +Inscription XP).".to_string())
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
    true
}
