//! Five-Phase tile surfaces (`Fire`, `Water`, `PoisonMist`, `SpiritSpring`) and turn hazard ticks.

use crate::components::{Dead, Faction, Health};
use crate::content::{BiomeDef, BiomeKind, Element};
use crate::events::{EventQueue, SimEvent};
use crate::grid::{GridPos, Tile};
use crate::mapgen::GeneratedMap;
use crate::rng::{SimRng, streams};
use crate::systems::{GameTime, capitalize, label, push_log_seen};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceKind {
    Fire,
    Water,
    PoisonMist,
    SpiritSpring,
    SpiritVein,
    SteamFog,
    IceSheet,
    BloodPuddle,
    AlcoholSpill,
    MagmaPool,
    FrostVent,
}

impl SurfaceKind {
    pub fn label(self) -> &'static str {
        match self {
            SurfaceKind::Fire => "lingering flame",
            SurfaceKind::Water => "shallow water",
            SurfaceKind::PoisonMist => "miasma mist",
            SurfaceKind::SpiritSpring => "spirit spring",
            SurfaceKind::SpiritVein => "dragon-vein spirit node",
            SurfaceKind::SteamFog => "boiling steam fog",
            SurfaceKind::IceSheet => "ancient spirit-ice sheet",
            SurfaceKind::BloodPuddle => "crimson blood puddle",
            SurfaceKind::AlcoholSpill => "flammable spirit wine spill",
            SurfaceKind::MagmaPool => "earth-fire magma pool",
            SurfaceKind::FrostVent => "extreme-yin frost vent",
        }
    }

    pub fn glyph(self) -> char {
        match self {
            SurfaceKind::Fire => '^',
            SurfaceKind::Water => '~',
            SurfaceKind::PoisonMist => '%',
            SurfaceKind::SpiritSpring => '*',
            SurfaceKind::SpiritVein => '*',
            SurfaceKind::SteamFog => '"',
            SurfaceKind::IceSheet => '=',
            SurfaceKind::BloodPuddle => '~',
            SurfaceKind::AlcoholSpill => '~',
            SurfaceKind::MagmaPool => '&',
            SurfaceKind::FrostVent => '#',
        }
    }

    pub fn palette_index(self) -> u8 {
        match self {
            SurfaceKind::Fire => 28,
            SurfaceKind::Water => 30,
            SurfaceKind::PoisonMist => 20,
            SurfaceKind::SpiritSpring => 31,
            SurfaceKind::SpiritVein => 29,
            SurfaceKind::SteamFog => 23,
            SurfaceKind::IceSheet => 30,
            SurfaceKind::BloodPuddle => 26,
            SurfaceKind::AlcoholSpill => 29,
            SurfaceKind::MagmaPool => 27,
            SurfaceKind::FrostVent => 31,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurfaceCell {
    pub kind: SurfaceKind,
    pub ttl: Option<u8>,
}

/// Active elemental surfaces on the current floor (persisted in saves & `FloorSnapshot`).
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct SurfaceMap(pub BTreeMap<GridPos, SurfaceCell>);

impl Serialize for SurfaceMap {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let entries: Vec<(&GridPos, &SurfaceCell)> = self.0.iter().collect();
        entries.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for SurfaceMap {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let entries = Vec::<(GridPos, SurfaceCell)>::deserialize(deserializer)?;
        Ok(Self(entries.into_iter().collect()))
    }
}

impl SurfaceMap {
    pub fn get(&self, pos: GridPos) -> Option<SurfaceCell> {
        self.0.get(&pos).copied()
    }
}

/// Place or react a surface at `pos`.
pub fn place_surface(world: &mut World, pos: GridPos, kind: SurfaceKind, ttl: Option<u8>) {
    let existing = world.resource::<SurfaceMap>().get(pos).map(|c| c.kind);
    match (existing, kind) {
        (Some(SurfaceKind::Water), SurfaceKind::Fire) => {
            world.resource_mut::<SurfaceMap>().0.remove(&pos);
        }
        (Some(SurfaceKind::Fire), SurfaceKind::Water) => {
            world.resource_mut::<SurfaceMap>().0.insert(pos, SurfaceCell { kind: SurfaceKind::Water, ttl });
        }
        // Permanent spirit springs, dragon veins, and primordial crucibles aren't overwritten by temporary surfaces.
        (Some(SurfaceKind::SpiritSpring | SurfaceKind::SpiritVein | SurfaceKind::MagmaPool | SurfaceKind::FrostVent), _) => {}
        _ => {
            world.resource_mut::<SurfaceMap>().0.insert(pos, SurfaceCell { kind, ttl });
        }
    }
}

/// React a technique's element with the tile surface at `pos`. Returns any bonus detonation damage.
pub fn react_element_at(world: &mut World, pos: GridPos, elem: Element) -> i32 {
    let existing = world.resource::<SurfaceMap>().get(pos).map(|c| c.kind);
    let tile = world.resource::<crate::grid::TileMap>().get(pos);
    let wet = matches!(existing, Some(SurfaceKind::Water | SurfaceKind::BloodPuddle)) || tile.is_water();
    match elem {
        Element::Fire => match existing {
            Some(SurfaceKind::PoisonMist | SurfaceKind::AlcoholSpill) => {
                // Chain-detonate adjacent miasma/alcohol cells and leave obscuring SteamFog.
                world.resource_mut::<SurfaceMap>().0.remove(&pos);
                place_surface(world, pos, SurfaceKind::Fire, Some(4));
                let mut chained = 0i32;
                for d in crate::grid::Direction::ALL {
                    let np = pos.step(d);
                    let adj = world.resource::<SurfaceMap>().get(np).map(|c| c.kind);
                    if matches!(adj, Some(SurfaceKind::PoisonMist | SurfaceKind::AlcoholSpill)) {
                        world.resource_mut::<SurfaceMap>().0.remove(&np);
                        place_surface(world, np, SurfaceKind::Fire, Some(4));
                        chained += 2;
                    } else if adj.is_none() && world.resource::<crate::grid::TileMap>().is_walkable(np) {
                        place_surface(world, np, SurfaceKind::SteamFog, Some(5));
                    }
                }
                6 + chained.min(6)
            }
            Some(SurfaceKind::Water) => {
                world.resource_mut::<SurfaceMap>().0.remove(&pos);
                place_surface(world, pos, SurfaceKind::SteamFog, Some(5));
                0
            }
            _ => {
                place_surface(world, pos, SurfaceKind::Fire, Some(4));
                0
            }
        },
        Element::Water => {
            // Frost + Stunned (or existing IceSheet) -> Brittle Shatter!
            let target_stunned = world
                .query_filtered::<(Entity, &GridPos, &crate::components::CombatStatus), Without<Dead>>()
                .iter(world)
                .any(|(_, p, st)| *p == pos && st.stunned_turns > 0);
            if target_stunned || existing == Some(SurfaceKind::IceSheet) {
                world.resource_mut::<SurfaceMap>().0.remove(&pos);
                crate::systems::push_log(world, "Brittle Shatter! Frost cracks through frozen qi (+8 damage)!");
                8
            } else if wet {
                place_surface(world, pos, SurfaceKind::IceSheet, Some(6));
                2
            } else {
                place_surface(world, pos, SurfaceKind::Water, Some(8));
                0
            }
        }
        Element::Metal => {
            if wet {
                // Lightning/Metal arc across connected wet tiles -> shock + stun!
                let mut visited = std::collections::BTreeSet::from([pos]);
                let mut q = std::collections::VecDeque::from([pos]);
                while let Some(cur) = q.pop_front() {
                    if visited.len() >= 8 {
                        break;
                    }
                    for d in crate::grid::Direction::ALL {
                        let np = cur.step(d);
                        if visited.contains(&np) {
                            continue;
                        }
                        let nw = world
                            .resource::<SurfaceMap>()
                            .get(np)
                            .is_some_and(|c| matches!(c.kind, SurfaceKind::Water | SurfaceKind::BloodPuddle))
                            || world.resource::<crate::grid::TileMap>().get(np).is_water();
                        if nw {
                            visited.insert(np);
                            q.push_back(np);
                        }
                    }
                }
                let victims: Vec<Entity> = world
                    .query_filtered::<(Entity, &GridPos), (With<Health>, Without<Dead>)>()
                    .iter(world)
                    .filter(|(e, p)| world.get::<crate::components::DirectPlayerControl>(*e).is_none() && visited.contains(p))
                    .map(|(e, _)| e)
                    .collect();
                for v in victims {
                    apply_stun(world, v, 1);
                }
                crate::systems::push_log(world, format!("Lightning arcs across {} wet cell(s) (+6 shock, stun)!", visited.len()));
                6
            } else {
                // Sword-array pin roots any living creature standing at `pos`.
                let victim = world
                    .query_filtered::<(Entity, &GridPos), (With<Health>, Without<Dead>)>()
                    .iter(world)
                    .find(|(_, p)| **p == pos)
                    .map(|(e, _)| e);
                if let Some(v) = victim {
                    apply_root(world, v, 2);
                    let (vname, _) = label(world, v);
                    crate::systems::push_log(world, format!("Sword-array pins root {} in place (2t)!", capitalize(&vname)));
                    3
                } else {
                    0
                }
            }
        }
        Element::Wood => {
            // Gale/Wind fans nearby Fire or AlcoholSpill outward into a 2-tile firestorm wall.
            let near_fire = matches!(existing, Some(SurfaceKind::Fire | SurfaceKind::AlcoholSpill))
                || crate::grid::Direction::ALL.iter().any(|d| {
                    matches!(
                        world.resource::<SurfaceMap>().get(pos.step(*d)).map(|c| c.kind),
                        Some(SurfaceKind::Fire | SurfaceKind::AlcoholSpill)
                    )
                });
            if near_fire {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (2, 0), (-2, 0)] {
                    let np = GridPos::new(pos.x + dx, pos.y + dy);
                    if world.resource::<crate::grid::TileMap>().is_walkable(np) {
                        place_surface(world, np, SurfaceKind::Fire, Some(5));
                    }
                }
                crate::systems::push_log(world, "Gale winds fan the flames into a roaring firestorm (+4 damage)!");
                4
            } else {
                0
            }
        }
        Element::Earth => {
            if existing == Some(SurfaceKind::Fire) {
                world.resource_mut::<SurfaceMap>().0.remove(&pos);
                place_surface(world, pos, SurfaceKind::SteamFog, Some(4));
                2
            } else {
                0
            }
        }
    }
}

fn apply_stun(world: &mut World, e: Entity, turns: u8) {
    if let Some(mut st) = world.get_mut::<crate::components::CombatStatus>(e) {
        st.stunned_turns = st.stunned_turns.max(turns);
    } else if world.get_entity(e).is_ok() {
        world.entity_mut(e).insert(crate::components::CombatStatus { stunned_turns: turns, rooted_turns: 0 });
    }
}

fn apply_root(world: &mut World, e: Entity, turns: u8) {
    if let Some(mut st) = world.get_mut::<crate::components::CombatStatus>(e) {
        st.rooted_turns = st.rooted_turns.max(turns);
    } else if world.get_entity(e).is_ok() {
        world.entity_mut(e).insert(crate::components::CombatStatus { stunned_turns: 0, rooted_turns: turns });
    }
}

/// Seed ambient elemental patches onto a freshly generated dungeon floor.
pub fn seed_floor_surfaces(world: &mut World, biome: &BiomeDef, layout: &GeneratedMap, seed: u64, floor: u8) {
    let mut surfaces = SurfaceMap::default();
    if biome.kind == BiomeKind::Settlement {
        world.insert_resource(surfaces);
        return;
    }
    let occupied: std::collections::BTreeSet<GridPos> = {
        let mut q = world.query::<&GridPos>();
        q.iter(world).copied().collect()
    };
    let mut rng = SimRng::derive(seed, streams::MAPGEN + 900 + floor as u64);
    for (idx, room) in layout.rooms.iter().enumerate() {
        if idx == 0 {
            continue;
        }
        if idx == 1 {
            surfaces.0.insert(room.center(), SurfaceCell { kind: SurfaceKind::SpiritSpring, ttl: None });
            continue;
        }
        if rng.chance(55) {
            let p = room.random_cell(&mut rng);
            if matches!(layout.map.get(p), Tile::StairsDown | Tile::StairsUp) || occupied.contains(&p) {
                continue;
            }
            let kind = if biome.id == "weeping_jade_caverns" && rng.chance(55) {
                SurfaceKind::PoisonMist
            } else {
                SurfaceKind::Water
            };
            surfaces.0.insert(p, SurfaceCell { kind, ttl: None });
        }
    }
    if floor >= 1 && layout.rooms.len() >= 3 {
        let vp = layout.rooms[layout.rooms.len() - 1].center();
        if !matches!(layout.map.get(vp), Tile::StairsDown | Tile::StairsUp) && !occupied.contains(&vp) {
            surfaces.0.insert(vp, SurfaceCell { kind: SurfaceKind::SpiritVein, ttl: None });
        }
        // Phase 8: Wild 2.5x primordial crucible patches in dungeon rooms.
        let r2 = &layout.rooms[2];
        let cp = r2.random_cell(&mut rng);
        if !matches!(layout.map.get(cp), Tile::StairsDown | Tile::StairsUp)
            && !occupied.contains(&cp)
            && !surfaces.0.contains_key(&cp)
        {
            let kind = if biome.id == "frost_peaks" || biome.id == "glacial_abyss" || floor.is_multiple_of(2) {
                SurfaceKind::FrostVent
            } else {
                SurfaceKind::MagmaPool
            };
            surfaces.0.insert(cp, SurfaceCell { kind, ttl: None });
        }
    }
    world.insert_resource(surfaces);
}

/// Five-Phase reactive tile chemistry operations (conductive water, steam fog, ignited wine, collapsing pillars, midnight corpses).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FivePhaseReaction {
    LightningOverWater,
    FreezeOrSteam,
    IgniteAlcoholGourd,
    ShatterCavePillar,
    RaiseMidnightJiangshi,
}

pub fn trigger_five_phase_reaction(world: &mut World, origin: GridPos, reaction: FivePhaseReaction) -> String {
    use crate::grid::TileMap;
    match reaction {
        FivePhaseReaction::LightningOverWater => {
            place_surface(world, origin, SurfaceKind::Water, Some(8));
            let mut visited = std::collections::BTreeSet::new();
            let mut queue = std::collections::VecDeque::from([origin]);
            visited.insert(origin);
            while let Some(cur) = queue.pop_front() {
                if visited.len() >= 18 {
                    break;
                }
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let np = GridPos::new(cur.x + dx, cur.y + dy);
                        if !visited.contains(&np)
                            && world
                                .resource::<SurfaceMap>()
                                .get(np)
                                .is_some_and(|c| matches!(c.kind, SurfaceKind::Water | SurfaceKind::BloodPuddle))
                        {
                            visited.insert(np);
                            queue.push_back(np);
                        }
                    }
                }
            }
            let targets: Vec<Entity> = world
                .query_filtered::<(Entity, &GridPos), (With<Health>, Without<Dead>)>()
                .iter(world)
                .filter(|(e, p)| world.get::<crate::components::DirectPlayerControl>(*e).is_none() && visited.contains(p))
                .map(|(e, _)| e)
                .collect();
            let hits = targets.len();
            for t in targets {
                world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: t, source: None, amount: 8 });
            }
            format!("Thunder arcs across {} connected water/blood cells ({hits} foes shocked for 8 lightning damage)!", visited.len())
        }
        FivePhaseReaction::FreezeOrSteam => {
            let cur_kind = world.resource::<SurfaceMap>().get(origin).map(|c| c.kind);
            if cur_kind == Some(SurfaceKind::IceSheet) || cur_kind == Some(SurfaceKind::Fire) {
                place_surface(world, origin, SurfaceKind::SteamFog, Some(8));
                "Boiling Steam Fog erupts over the room, obscuring ranged line-of-sight!".to_string()
            } else {
                place_surface(world, origin, SurfaceKind::IceSheet, Some(10));
                "Frost qi flashes water into slick Ancient Spirit-Ice!".to_string()
            }
        }
        FivePhaseReaction::IgniteAlcoholGourd => {
            place_surface(world, origin, SurfaceKind::AlcoholSpill, Some(4));
            place_surface(world, origin, SurfaceKind::Fire, Some(6));
            let east = GridPos::new(origin.x + 1, origin.y);
            place_surface(world, east, SurfaceKind::Fire, Some(6));
            "Smashed Aged Wine Gourd ignites into an erupting Spirit-Fire carpet!".to_string()
        }
        FivePhaseReaction::ShatterCavePillar => {
            let mut shattered = 0u32;
            for dir in crate::grid::Direction::ALL {
                let p = origin.step(dir);
                let in_interior = {
                    let map = world.resource::<TileMap>();
                    map.in_bounds(p) && p.x > 0 && p.y > 0 && p.x + 1 < map.width() && p.y + 1 < map.height() && map.get(p) == Tile::Wall
                };
                if in_interior {
                    world.resource_mut::<TileMap>().set(p, Tile::Floor);
                    shattered += 1;
                    break;
                }
            }
            format!("Crushing palm shattered {shattered} load-bearing cavern pillar(s), ceiling rubble rains down!")
        }
        FivePhaseReaction::RaiseMidnightJiangshi => {
            let corpses: Vec<Entity> = world
                .query_filtered::<Entity, With<crate::components::Corpse>>()
                .iter(world)
                .take(1)
                .collect();
            let raised_from_corpse = !corpses.is_empty();
            for c in corpses {
                world.entity_mut(c).remove::<crate::components::Corpse>();
            }
            place_surface(world, origin, SurfaceKind::PoisonMist, Some(6));
            if raised_from_corpse {
                "Midnight Yin-qi reanimates an unburied Corpse into a raging Jiangshi!".to_string()
            } else {
                "Midnight Yin mist coalesces over unblessed grave earth (+Miasma)!".to_string()
            }
        }
    }
}

/// Apply per-turn surface hazards & decay, and advance any active Heavenly Tribulation.
pub fn tick_surfaces_and_tribulation(world: &mut World) {
    // Decay timed surfaces.
    let expired: Vec<GridPos> = {
        let mut map = world.resource_mut::<SurfaceMap>();
        let mut drop = Vec::new();
        for (pos, cell) in &mut map.0 {
            if let Some(ttl) = &mut cell.ttl {
                if *ttl <= 1 {
                    drop.push(*pos);
                } else {
                    *ttl -= 1;
                }
            }
        }
        for pos in &drop {
            map.0.remove(pos);
        }
        drop
    };
    let _ = expired;

    // Damage living creatures standing on hazardous surfaces.
    let miasma_tick = world.resource::<GameTime>().ticks.is_multiple_of(3);
    let candidates: Vec<(Entity, GridPos, String)> = {
        let mut q = world.query_filtered::<(Entity, &GridPos, &Faction), (With<Health>, Without<Dead>)>();
        q.iter(world).map(|(e, p, f)| (e, *p, f.0.clone())).collect()
    };
    let victims: Vec<(Entity, SurfaceKind)> = {
        let map = world.resource::<SurfaceMap>();
        candidates
            .into_iter()
            .filter_map(|(e, pos, faction)| {
                let cell = map.get(pos)?;
                match cell.kind {
                    SurfaceKind::Fire => Some((e, cell.kind)),
                    SurfaceKind::PoisonMist if miasma_tick && faction != "undead" => Some((e, cell.kind)),
                    _ => None,
                }
            })
            .collect()
    };
    for (e, kind) in victims {
        let sp = crate::species::species_of(world, e);
        if kind == SurfaceKind::PoisonMist
            && (sp == crate::species::PlayableSpecies::BronzeAutomaton
                || crate::ascension_paths::tixiu_incinerates_poison_and_possession(world, e))
        {
            continue;
        }
        if kind == SurfaceKind::PoisonMist && sp == crate::species::PlayableSpecies::PlantSpirit {
            if let Some(mut h) = world.get_mut::<Health>(e) {
                h.current = (h.current + 1).min(h.max);
            }
            continue;
        }
        if kind == SurfaceKind::Fire
            && world
                .get::<crate::nemesis::NemesisMark>(e)
                .and_then(|m| world.resource::<crate::nemesis::NemesisBoard>().get(m.0))
                .is_some_and(|r| r.adapted_element.as_deref() == Some("fire"))
        {
            continue;
        }
        let amount = match kind {
            SurfaceKind::Fire => {
                let fire_dmg = if sp == crate::species::PlayableSpecies::PlantSpirit { 3 } else { 2 };
                match world.get_mut::<crate::components::ElementalDamageTaken>(e) {
                    Some(mut track) => *track.0.entry("fire".to_string()).or_insert(0) += fire_dmg,
                    None => {
                        let mut m = std::collections::BTreeMap::new();
                        m.insert("fire".to_string(), fire_dmg);
                        world.entity_mut(e).insert(crate::components::ElementalDamageTaken(m));
                    }
                }
                fire_dmg
            }
            SurfaceKind::PoisonMist => 1,
            _ => continue,
        };
        let (who, is_player) = label(world, e);
        let msg = if is_player {
            format!("The {} burns you (-{amount} HP)!", kind.label())
        } else {
            format!("{} is scorched by the {} (-{amount} HP).", capitalize(&who), kind.label())
        };
        push_log_seen(world, &[e], msg);
        world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: e, source: None, amount });
    }

    crate::cultivation::tick_tribulation(world);
    crate::tactical_realms::tick_telegraphs(world);
    crate::crucible_soul_depth::on_crucible_surface_tick(world);
}
