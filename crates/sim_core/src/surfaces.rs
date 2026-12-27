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

    pub fn sprite_key(self) -> &'static str {
        match self {
            SurfaceKind::Fire => "surf_fire",
            SurfaceKind::Water => "surf_water",
            SurfaceKind::PoisonMist => "surf_poison_mist",
            SurfaceKind::SpiritSpring => "surf_spirit_spring",
            SurfaceKind::SpiritVein => "surf_spirit_vein",
            SurfaceKind::SteamFog => "surf_steam_fog",
            SurfaceKind::IceSheet => "surf_ice_sheet",
            SurfaceKind::BloodPuddle => "surf_blood_puddle",
            SurfaceKind::AlcoholSpill => "surf_alcohol_spill",
            SurfaceKind::MagmaPool => "surf_magma_pool",
            SurfaceKind::FrostVent => "surf_frost_vent",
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
        (Some(SurfaceKind::SpiritSpring), SurfaceKind::SpiritVein) => {
            world.resource_mut::<SurfaceMap>().0.insert(pos, SurfaceCell { kind: SurfaceKind::SpiritVein, ttl });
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
    let base = react_element_at_inner(world, pos, elem);
    if base <= 0 {
        return 0;
    }
    let player_opt = world
        .query_filtered::<Entity, With<crate::components::DirectPlayerControl>>()
        .iter(world)
        .next();
    let Some(player) = player_opt else {
        return base;
    };
    let mut bonus = 0;
    if let Some((Element::Fire, tier)) = crate::dongfu::dongfu_elemental_resonance(world, player) {
        bonus += 2 * tier as i32;
    }
    let mut total = base + bonus;
    if crate::cultivation::has_keystone(world, player, crate::cultivation::BuildKeystone::SurfaceAlchemist) {
        total = (total * 135 + 50) / 100;
    }
    total
}

/// True when the active floor is exposed to outdoor regional weather.
pub fn is_outdoor_surface(world: &World) -> bool {
    if world.get_resource::<crate::dungeon::Dungeon>().is_some_and(|d| d.floor > 0) {
        return false;
    }
    if world
        .get_resource::<crate::world_sim::WorldState>()
        .is_some_and(|ws| ws.auction_hall_return.is_some() || ws.basement_return.is_some())
    {
        return false;
    }
    if world
        .get_resource::<crate::continuity::DiyuContinuityState>()
        .is_some_and(|st| st.in_diyu_trial)
    {
        return false;
    }
    if let Some(ab) = world.get_resource::<crate::sim::ActiveBiome>() {
        let id = ab.0.to_ascii_lowercase();
        for tok in ["cavern", "cave", "crypt", "abyss", "diyu", "vault", "palace", "tomb"] {
            if id.contains(tok) {
                return false;
            }
        }
    }
    true
}

fn outdoor_weather(world: &World) -> crate::world_depth::WeatherKind {
    if is_outdoor_surface(world) {
        crate::world_depth::active_weather_for_player(world)
    } else {
        crate::world_depth::WeatherKind::Clear
    }
}

fn react_element_at_inner(world: &mut World, pos: GridPos, elem: Element) -> i32 {
    use crate::world_depth::WeatherKind;
    let existing = world.resource::<SurfaceMap>().get(pos).map(|c| c.kind);
    let tile = world.resource::<crate::grid::TileMap>().get(pos);
    let weather = outdoor_weather(world);
    let rainy = matches!(weather, WeatherKind::Rainstorm | WeatherKind::Thunderstorm);
    let wet = matches!(existing, Some(SurfaceKind::Water | SurfaceKind::BloodPuddle))
        || tile.is_water()
        || (rainy && elem == Element::Metal);
    match elem {
        Element::Fire => {
            let li_bonus = if crate::ecology_phenomena::active_hexagram(world) == Some(4) { 2 } else { 0 };
            let rain_pen = if rainy { 2 } else { 0 };
            match existing {
            Some(SurfaceKind::PoisonMist | SurfaceKind::AlcoholSpill) => {
                // Chain-detonate adjacent miasma/alcohol cells and leave obscuring SteamFog.
                world.resource_mut::<SurfaceMap>().0.remove(&pos);
                place_surface(world, pos, SurfaceKind::Fire, Some(if rainy { 2 } else { 4 }));
                let mut chained = 0i32;
                for d in crate::grid::Direction::ALL {
                    let np = pos.step(d);
                    let adj = world.resource::<SurfaceMap>().get(np).map(|c| c.kind);
                    if matches!(adj, Some(SurfaceKind::PoisonMist | SurfaceKind::AlcoholSpill)) {
                        world.resource_mut::<SurfaceMap>().0.remove(&np);
                        place_surface(world, np, SurfaceKind::Fire, Some(if rainy { 2 } else { 4 }));
                        chained += 2;
                    } else if adj.is_none() && world.resource::<crate::grid::TileMap>().is_walkable(np) {
                        place_surface(world, np, SurfaceKind::SteamFog, Some(5));
                    }
                }
                (6 + chained.min(6) + li_bonus - rain_pen).max(0)
            }
            Some(SurfaceKind::Water) => {
                world.resource_mut::<SurfaceMap>().0.remove(&pos);
                place_surface(world, pos, SurfaceKind::SteamFog, Some(5));
                (li_bonus - rain_pen).max(0)
            }
            _ => {
                if rainy {
                    place_surface(world, pos, SurfaceKind::SteamFog, Some(4));
                    0
                } else {
                    place_surface(world, pos, SurfaceKind::Fire, Some(4));
                    li_bonus
                }
            }
        }
        }
        Element::Water => {
            let rain_bonus = if rainy { 2 } else { 0 };
            // Frost + Stunned (or existing IceSheet) -> Brittle Shatter!
            let target_stunned = world
                .query_filtered::<(Entity, &GridPos, &crate::components::CombatStatus), Without<Dead>>()
                .iter(world)
                .any(|(_, p, st)| *p == pos && st.stunned_turns > 0);
            if target_stunned || existing == Some(SurfaceKind::IceSheet) {
                world.resource_mut::<SurfaceMap>().0.remove(&pos);
                let bliz_bonus = if weather == WeatherKind::Blizzard { 3 } else { 0 };
                crate::systems::push_log(world, "Brittle Shatter! Frost cracks through frozen qi (+8 damage)!");
                8 + bliz_bonus
            } else if weather == WeatherKind::Blizzard {
                place_surface(world, pos, SurfaceKind::IceSheet, Some(7));
                crate::systems::push_log(world, "Blizzard qi flash-freezes the ground into slick spirit-ice!");
                3
            } else if wet {
                place_surface(world, pos, SurfaceKind::IceSheet, Some(6));
                2 + rain_bonus
            } else {
                place_surface(world, pos, SurfaceKind::Water, Some(8));
                rain_bonus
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
                let storm_bonus = if weather == WeatherKind::Thunderstorm {
                    crate::systems::push_log(world, "Thunderstorm supercharges the arc (+2)!");
                    2
                } else {
                    0
                };
                crate::systems::push_log(world, format!("Lightning arcs across {} wet cell(s) (+6 shock, stun)!", visited.len()));
                6 + storm_bonus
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
            let sand_bonus = if weather == WeatherKind::Sandstorm { 2 } else { 0 };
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
                4 + sand_bonus
            } else {
                sand_bonus
            }
        }
        Element::Earth => {
            let sand_bonus = if weather == WeatherKind::Sandstorm { 2 } else { 0 };
            if existing == Some(SurfaceKind::Fire) {
                world.resource_mut::<SurfaceMap>().0.remove(&pos);
                place_surface(world, pos, SurfaceKind::SteamFog, Some(4));
                2 + sand_bonus
            } else {
                sand_bonus
            }
        }
    }
}

pub fn apply_stun(world: &mut World, e: Entity, turns: u8) {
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
            let mut impact_pos = origin;
            for dir in crate::grid::Direction::ALL {
                let p = origin.step(dir);
                let in_interior = {
                    let map = world.resource::<TileMap>();
                    map.in_bounds(p) && p.x > 0 && p.y > 0 && p.x + 1 < map.width() && p.y + 1 < map.height() && map.get(p) == Tile::Wall
                };
                if in_interior {
                    world.resource_mut::<TileMap>().set(p, Tile::Floor);
                    impact_pos = p;
                    shattered += 1;
                    break;
                }
            }
            let mut hits = 0u32;
            if shattered > 0 {
                let victims: Vec<Entity> = world
                    .iter_entities()
                    .filter(|e| {
                        e.get::<crate::components::Health>().is_some()
                            && e.get::<crate::components::Dead>().is_none()
                            && e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(impact_pos) <= 1)
                    })
                    .map(|e| e.id())
                    .collect();
                for ve in victims {
                    world
                        .resource_mut::<crate::events::EventQueue>()
                        .push(crate::events::SimEvent::Damage {
                            target: ve,
                            source: None,
                            amount: 6,
                        });
                    hits += 1;
                }
                if hits > 0 {
                    crate::systems::process_events(world);
                }
            }
            format!("Crushing palm shattered {shattered} load-bearing cavern pillar(s), ceiling rubble hits {hits} creature(s) for 6 dmg!")
        }
        FivePhaseReaction::RaiseMidnightJiangshi => {
            let corpse = world
                .iter_entities()
                .filter(|e| {
                    e.contains::<crate::components::Corpse>()
                        && e.get::<crate::components::Health>().is_some()
                        && e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(origin) <= 8)
                })
                .min_by_key(|e| e.get::<GridPos>().map_or(99, |gp| gp.chebyshev(origin)))
                .map(|e| e.id());
            let raised_from_corpse = corpse.is_some();
            if let Some(c) = corpse {
                let new_hp = world.get::<crate::components::Health>(c).map_or(12, |h| (h.max / 2).max(1));
                let mut em = world.entity_mut(c);
                em.remove::<crate::components::Dead>();
                em.remove::<crate::components::Corpse>();
                em.remove::<crate::components::NeutralAi>();
                em.insert((
                    crate::components::HostileAi,
                    crate::components::BlocksMovement,
                    crate::components::Faction("undead".to_string()),
                    crate::components::Energy { current: 0, speed: 90 },
                    crate::components::DisplayName("Raging Jiangshi".to_string()),
                ));
                if let Some(mut hp) = world.get_mut::<crate::components::Health>(c) {
                    hp.current = new_hp;
                }
                if let Some(mut app) = world.get_mut::<crate::components::Appearance>(c) {
                    app.sprite = Some("moss_jiangshi".to_string());
                }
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
    use crate::world_depth::WeatherKind;
    let weather = outdoor_weather(world);
    let freeze_tick = weather == WeatherKind::Blizzard
        && world.resource::<GameTime>().ticks.is_multiple_of(4);
    let rainy = matches!(weather, WeatherKind::Rainstorm | WeatherKind::Thunderstorm);
    // Decay timed surfaces (weather accelerates rain extinguishing fire, sand drying water, blizzard freezing puddles).
    let expired: Vec<GridPos> = {
        let mut map = world.resource_mut::<SurfaceMap>();
        let mut drop = Vec::new();
        let mut frozen = 0u8;
        for (pos, cell) in &mut map.0 {
            if freeze_tick && frozen < 4 && cell.kind == SurfaceKind::Water && cell.ttl.is_some() {
                cell.kind = SurfaceKind::IceSheet;
                cell.ttl = Some(6);
                frozen += 1;
                continue;
            }
            if let Some(ttl) = &mut cell.ttl {
                let extra = if (rainy && cell.kind == SurfaceKind::Fire)
                    || (weather == WeatherKind::Sandstorm && cell.kind == SurfaceKind::Water)
                {
                    1
                } else {
                    0
                };
                let step = 1 + extra;
                if *ttl <= step {
                    drop.push(*pos);
                } else {
                    *ttl -= step;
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
                .get::<crate::components::TacticalState>(e)
                .is_some_and(|t| t.quirk == Some(crate::components::EliteQuirk::FireImmune))
        {
            if let Some(mut h) = world.get_mut::<Health>(e) {
                h.current = (h.current + 2).min(h.max);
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
        let max_hp = world.get::<Health>(e).map_or(20, |h| h.max.max(20));
        let amount = match kind {
            SurfaceKind::Fire => {
                let pct_dmg = (max_hp * 3 / 100).max(2);
                let fire_dmg = if sp == crate::species::PlayableSpecies::PlantSpirit {
                    (pct_dmg * 3 / 2).max(3)
                } else {
                    pct_dmg
                };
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
            SurfaceKind::PoisonMist => (max_hp * 3 / 100).max(1),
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

/// Phase 23: Ice-Sheet Curling physics! Sliding across `SurfaceKind::IceSheet` carries momentum
/// straight ahead up to 4 tiles, slamming into blockers or bowling targets into Magma/Fire/Telegraphs.
pub fn resolve_ice_sheet_slide(world: &mut World, entity: Entity, from: GridPos, to: GridPos) {
    if world.get::<Dead>(entity).is_some()
        || world.get::<crate::sect::CommanderCursor>(entity).is_some()
        || from.chebyshev(to) != 1
    {
        return;
    }
    if world.resource::<SurfaceMap>().get(to).map(|c| c.kind) != Some(SurfaceKind::IceSheet) {
        return;
    }
    let Some(dir) = crate::grid::Direction::toward(from, to) else {
        return;
    };
    let mut cur = to;
    let mut slammed = false;
    for _ in 0..4 {
        let next = cur.step(dir);
        let can_step = {
            let map = world.resource::<crate::grid::TileMap>();
            map.in_bounds(next) && map.is_walkable(next)
        };
        if !can_step {
            slammed = true;
            break;
        }
        let blocked = world.iter_entities().any(|er| {
            er.id() != entity
                && er.get::<Dead>().is_none()
                && er.get::<crate::components::BlocksMovement>().is_some()
                && er.get::<GridPos>().copied() == Some(next)
        });
        if blocked {
            slammed = true;
            break;
        }
        cur = next;
        let still_ice = world.resource::<SurfaceMap>().get(cur).map(|c| c.kind) == Some(SurfaceKind::IceSheet);
        if !still_ice {
            break;
        }
    }
    if cur != to
        && let Some(mut gp) = world.get_mut::<GridPos>(entity)
    {
        *gp = cur;
    }
    let (who, _) = label(world, entity);
    let ent_max_hp = world.get::<Health>(entity).map_or(20, |h| h.max.max(20));
    if slammed {
        let slam_dmg = (ent_max_hp * 3 / 100).max(2);
        world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: entity, source: None, amount: slam_dmg });
        push_log_seen(world, &[entity], format!("{} skids across the spirit-ice and slams into an obstacle (-{slam_dmg} HP)!", capitalize(&who)));
    }
    let haz = world.resource::<SurfaceMap>().get(cur).map(|c| c.kind);
    let in_tg = world
        .get_resource::<crate::tactical_realms::PendingTelegraphs>()
        .is_some_and(|pt| pt.entries.iter().any(|t| t.cells.contains(&cur)));
    if matches!(haz, Some(SurfaceKind::MagmaPool | SurfaceKind::Fire)) {
        let haz_dmg = (ent_max_hp * 6 / 100).max(6);
        world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: entity, source: None, amount: haz_dmg });
        push_log_seen(world, &[entity], format!("ICE CURLING BULLSEYE! {} skids straight into the hazard (-{haz_dmg} HP)!", capitalize(&who)));
    } else if in_tg {
        push_log_seen(world, &[entity], format!("ICE CURLING BULLSEYE! {} skids straight into a telegraphed danger zone!", capitalize(&who)));
    }
}
