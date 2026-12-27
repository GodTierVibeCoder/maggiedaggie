//! Multi-floor secret realms: stairs, per-floor persistence, depth scaling, the guardian.
//!
//! Only the active floor exists in the ECS world. When the player changes floors, everything
//! on the old floor except the travellers (the player and what they carry) is snapshotted with
//! the save system's [`EntitySave`] format and despawned. Returning restores it exactly; a floor
//! never visited before is generated from its own deterministic RNG streams.

use crate::components::*;
use crate::content::BiomeDef;
use crate::fov::TileSet;
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::mapgen::{self, GeneratedMap};
use crate::rng::{SimRng, WorldSeed, streams};
use crate::save::{EntitySave, save_entity, spawn_entities};
use crate::sim::{SimError, Simulation};
use crate::systems::{PlayerVision, label, push_log};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};

/// Floor `n` uses RNG streams offset by `FLOOR_STREAM_BASE * (n + 1)`.
const FLOOR_STREAM_BASE: u64 = 100;

/// A floor the player isn't on, frozen exactly as it was left.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FloorSnapshot {
    pub floor: u8,
    pub map: Vec<String>,
    pub explored: Vec<String>,
    pub entities: Vec<EntitySave>,
    #[serde(default)]
    pub surfaces: crate::surfaces::SurfaceMap,
}

/// The secret realm the player is in.
#[derive(Resource, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dungeon {
    /// Active floor (0 = entrance).
    pub floor: u8,
    pub total: u8,
    /// The guardian has fallen.
    pub cleared: bool,
    /// Floors visited and left.
    pub stored: Vec<FloorSnapshot>,
    /// Biome of each floor (empty = every floor uses the starting biome). A settlement on the
    /// surface is floor 0, with the realm's floors below it.
    #[serde(default)]
    pub biomes: Vec<String>,
    /// Zone name of each floor (parallel to `biomes`).
    #[serde(default)]
    pub zone_names: Vec<String>,
    /// Per-site seed offset so distinct overworld realms get unique deeper floors.
    #[serde(default)]
    pub seed_offset: u64,
    /// Game tick when the realm guardian was last slain (triggers refresh after cooldown).
    #[serde(default)]
    pub cleared_at_tick: Option<u64>,
    /// Last tick when the player was on surface floor 0 (for periodic respawn refresh).
    #[serde(default)]
    pub last_surface_tick: Option<u64>,
    /// Incremented each time a cleared/stale dungeon refreshes its deeper floors.
    #[serde(default)]
    pub refresh_cycle: u32,
    /// Batch F: Active procedural Secret Realm law/puzzle/mutator profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub realm_profile: Option<crate::proc_systems::SecretRealmProfile>,
}

impl Default for Dungeon {
    fn default() -> Self {
        Self {
            floor: 0,
            total: 1,
            cleared: false,
            stored: Vec::new(),
            biomes: Vec::new(),
            zone_names: Vec::new(),
            seed_offset: 0,
            cleared_at_tick: None,
            last_surface_tick: None,
            refresh_cycle: 0,
            realm_profile: None,
        }
    }
}

impl Dungeon {
    /// Biome id of `floor`, if floors have their own biomes.
    pub fn biome_of(&self, floor: u8) -> Option<&str> {
        self.biomes.get(floor as usize).map(String::as_str)
    }

    /// How deep `floor` is within its own biome (0 = that biome's first floor).
    pub fn depth_in_biome(&self, floor: u8) -> u32 {
        let Some(biome) = self.biome_of(floor) else { return floor as u32 };
        let first = self.biomes.iter().position(|b| b == biome).unwrap_or(0);
        floor as u32 - first as u32
    }
}

/// Summary numbers for end-of-run screens.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunStats {
    pub kills: u32,
    pub deepest_floor: u8,
}

/// Set by `resolve_intent` when someone takes the stairs: the traveller and the floor delta.
/// Applied after the turn.
#[derive(Resource, Debug, Default)]
pub struct PendingFloorChange(pub Option<(Entity, i8)>);

/// Marks the secret realm's guardian; its death clears the realm.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct RealmGuardian;

/// Rooms-and-corridors layout for one floor, with stairs down (unless last) and up (unless first).
pub fn floor_layout(biome: &BiomeDef, seed: u64, floor: u8, total: u8) -> GeneratedMap {
    let mut rng = SimRng::derive(seed, streams::MAPGEN + FLOOR_STREAM_BASE * (floor as u64 + 1));
    let mut layout = match biome.map.style {
        crate::content::MapStyle::RoomsAndCorridors => mapgen::rooms_and_corridors(&biome.map, &mut rng),
        crate::content::MapStyle::Village => mapgen::village(&biome.map, &mut rng),
        crate::content::MapStyle::Market => mapgen::market(&biome.map, &mut rng),
        crate::content::MapStyle::Sect => mapgen::sect_courtyard(&biome.map, &mut rng),
    };
    let last = layout.rooms.len().saturating_sub(1);
    if floor + 1 < total && last > 0 {
        layout.map.set(layout.rooms[last].center(), Tile::StairsDown);
    }
    if floor > 0 {
        layout.map.set(layout.rooms[0].center(), Tile::StairsUp);
    }
    layout
}

pub(crate) fn tileset_rows(set: &TileSet, map: &TileMap) -> Vec<String> {
    (0..map.height())
        .map(|y| (0..map.width()).map(|x| if set.contains(GridPos::new(x, y)) { '1' } else { '0' }).collect())
        .collect()
}

pub(crate) fn rows_to_tileset(rows: &[String], map: &TileMap) -> TileSet {
    let mut set = TileSet::for_map(map);
    for (y, row) in rows.iter().enumerate() {
        for (x, c) in row.chars().enumerate() {
            if c == '1' {
                set.insert(GridPos::new(x as i32, y as i32));
            }
        }
    }
    set
}

/// Death bookkeeping: kill counts and the guardian conquering the realm.
pub fn on_creature_death(world: &mut World, victim: Entity, killer: Option<Entity>) {
    if killer.is_some_and(|k| world.get::<DirectPlayerControl>(k).is_some()) {
        world.resource_mut::<RunStats>().kills += 1;
    }
    crate::immortal::on_immortal_enemy_slain(world, victim, killer);
    let is_guardian = world.get::<RealmGuardian>(victim).is_some();
    if is_guardian && !world.resource::<Dungeon>().cleared {
        let now_ticks = world.resource::<crate::systems::GameTime>().ticks;
        {
            let mut d = world.resource_mut::<Dungeon>();
            d.cleared = true;
            d.cleared_at_tick = Some(now_ticks);
        }
        let (name, _) = label(world, victim);
        push_log(world, format!("{} falls. The heart of the secret realm is yours! (Depths will replenish in 3 days.)", crate::systems::capitalize(&name)));
        crate::world_sim::record_realm_conquest(world, &name);
        let _ = crate::main_saga::trigger_companion_setpiece_banter(world, "secret_realm");
        let cur_site = world.resource::<crate::world_sim::WorldState>().current_site;
        crate::main_saga::on_lore_read(world, cur_site);
    }
}

impl Simulation {
    /// Biome definition of `floor` (falls back to the active biome).
    pub(crate) fn floor_biome(&self, floor: u8) -> BiomeDef {
        let reg = self.content();
        self.world()
            .resource::<Dungeon>()
            .biome_of(floor)
            .and_then(|id| reg.biomes.get(id))
            .cloned()
            .unwrap_or_else(|| self.biome().clone())
    }

    pub fn current_floor(&self) -> u8 {
        self.world().resource::<Dungeon>().floor
    }

    pub fn floor_count(&self) -> u8 {
        self.world().resource::<Dungeon>().total
    }

    /// The realm's guardian has been defeated.
    pub fn realm_cleared(&self) -> bool {
        self.world().resource::<Dungeon>().cleared
    }

    pub fn run_stats(&self) -> RunStats {
        *self.world().resource::<RunStats>()
    }

    /// Spawn a floor's creatures, loot and (on the last floor) its guardian.
    pub(crate) fn populate_floor(&mut self, biome: &BiomeDef, layout: &GeneratedMap, floor: u8, total: u8) -> Result<(), SimError> {
        let seed = self.world().resource::<WorldSeed>().0;
        let mut rng = SimRng::derive(seed, streams::SPAWNING + FLOOR_STREAM_BASE * (floor as u64 + 1));
        let depth = self.world().resource::<Dungeon>().depth_in_biome(floor);
        let spawns: Vec<_> = biome.spawns.iter().filter(|s| s.min_depth <= depth).cloned().collect();
        let loot: Vec<_> = biome.loot.iter().filter(|l| l.min_depth <= depth).cloned().collect();
        let max_creatures = biome.creatures_per_room.max + biome.depth_extra_creatures * depth as i32;

        for (i, room) in layout.rooms.iter().enumerate() {
            // The entry room stays empty in realms; a village square has people in it.
            if i > 0 || biome.kind == crate::content::BiomeKind::Settlement {
                let count = rng.range_inclusive(biome.creatures_per_room.min, max_creatures);
                for _ in 0..count {
                    let Some(entry) = rng.pick_weighted(&spawns, |s| s.weight) else { break };
                    if let Some(pos) = self.find_free_cell_in(room, &mut rng) {
                        self.spawn_creature_with_rng(&entry.creature, pos, false, Some(&mut rng))?;
                    }
                }
            }
            let count = rng.range_inclusive(biome.items_per_room.min, biome.items_per_room.max);
            for _ in 0..count {
                let Some(entry) = rng.pick_weighted(&loot, |l| l.weight) else { break };
                let pos = room.random_cell(&mut rng);
                self.spawn_loot(&entry.item, pos, &mut rng)?;
            }
        }

        let site_danger = self
            .world()
            .get_resource::<crate::world_sim::WorldState>()
            .and_then(|ws| ws.sites.get(ws.current_site as usize))
            .map_or(1u8, |s| s.danger.clamp(1, 9));
        let danger_realm: Option<&'static str> = match site_danger {
            6 => Some("core_formation"),
            7 => Some("nascent_soul"),
            8 => Some("void_refinement"),
            9 => Some("earth_immortal"),
            _ => None,
        };
        if floor + 1 == total
            && let Some(guardian) = &biome.guardian
            && let Some(room) = layout.rooms.last().filter(|_| layout.rooms.len() > 1)
        {
            let pos = self.nearest_free_cell(room.center()).unwrap_or(room.center());
            let guardian = self.spawn_creature_with_rng(guardian, pos, false, Some(&mut rng))?;
            self.world_mut().entity_mut(guardian).insert(RealmGuardian);
            if let Some(rm_id) = danger_realm
                && self.content().realms.contains_key(rm_id)
            {
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(guardian) {
                    c.realm = rm_id.to_string();
                    c.stage = 0;
                }
                crate::skills::sync_npc_skills_to_realm(self.world_mut(), guardian);
                crate::cultivation::recompute_stats(self.world_mut(), guardian);
                if let Some(mut h) = self.world_mut().get_mut::<Health>(guardian) {
                    h.current = h.max;
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(guardian) {
                    q.current = q.max;
                }
            }
            let ring_tier = if site_danger >= 8 { 3 } else { (depth.min(2) as u8) + 1 };
            crate::storage_stacking::seed_elder_storage_ring(self.world_mut(), guardian, ring_tier, &mut rng);
        }
        if floor == 0 && biome.kind == crate::content::BiomeKind::Settlement {
            let (prov, fac) = {
                let ws = self.world().resource::<crate::world_sim::WorldState>();
                let site = ws.sites.get(ws.current_site as usize);
                let prov = site
                    .map(|s| ws.grid.province_at(s.x, s.y))
                    .unwrap_or(crate::worldgen::ClimateProvince::CentralJadePlains);
                let fac = site.map(|s| s.faction.clone());
                (prov, fac)
            };
            crate::furniture::populate_floor_architecture(self, layout, floor, prov, fac.as_deref());
        }
        crate::surfaces::seed_floor_surfaces(self.world_mut(), biome, layout, seed, floor);
        crate::tactical_realms::spawn_secret_realm_setpieces(self, biome, layout, floor, seed);
        if biome.kind == crate::content::BiomeKind::Realm {
            let mut elite_rng = SimRng::derive(seed, streams::SPAWNING + 1150 + floor as u64);
            let quirks = EliteQuirk::ALL;
            // Assign an EliteQuirk to any floor guardian spawned above.
            let guardians: Vec<Entity> = self
                .world()
                .iter_entities()
                .filter(|er| er.get::<Dead>().is_none() && er.get::<RealmGuardian>().is_some())
                .map(|er| er.id())
                .collect();
            for ge in guardians {
                let q = quirks[elite_rng.below(quirks.len() as u32) as usize];
                match self.world_mut().get_mut::<TacticalState>(ge) {
                    Some(mut ts) => ts.quirk = Some(q),
                    None => {
                        self.world_mut().entity_mut(ge).insert(TacticalState {
                            quirk: Some(q),
                            ..Default::default()
                        });
                    }
                }
            }
            // Promote 1 hostile non-guardian creature away from the entry room to a Named Floor Elite.
            if layout.rooms.len() >= 2 {
                let entry_room = layout.rooms[0];
                let candidates: Vec<Entity> = self
                    .world()
                    .iter_entities()
                    .filter(|er| {
                        er.get::<Dead>().is_none()
                            && er.get::<HostileAi>().is_some()
                            && er.get::<RealmGuardian>().is_none()
                            && er.get::<RivalExpeditionMember>().is_none()
                            && er.get::<TacticalState>().is_none_or(|t| t.quirk.is_none())
                            && er.get::<GridPos>().is_some_and(|p| {
                                !(p.x >= entry_room.x
                                    && p.x < entry_room.x + entry_room.w
                                    && p.y >= entry_room.y
                                    && p.y < entry_room.y + entry_room.h)
                            })
                    })
                    .map(|er| er.id())
                    .collect();
                if !candidates.is_empty() {
                    let chosen = candidates[elite_rng.below(candidates.len() as u32) as usize];
                    let q = quirks[elite_rng.below(quirks.len() as u32) as usize];
                    if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(chosen) {
                        dn.0 = format!("{} {}", q.title_prefix(), dn.0);
                    }
                    if let Some(mut hp) = self.world_mut().get_mut::<Health>(chosen) {
                        hp.max = (hp.max * 140 / 100).max(hp.max + 6);
                        hp.current = hp.max;
                    }
                    if let Some(mut cb) = self.world_mut().get_mut::<Combat>(chosen) {
                        cb.damage.min += 2;
                        cb.damage.max += 2;
                    }
                    self.world_mut().entity_mut(chosen).insert(TacticalState {
                        quirk: Some(q),
                        ..Default::default()
                    });
                }
            }
        }
        if biome.kind != crate::content::BiomeKind::Settlement
            && floor >= 2
            && layout.rooms.len() >= 4
            && self.content().furniture.contains_key("nine_earth_gravity_stele")
        {
            let g_room = &layout.rooms[layout.rooms.len() / 2];
            if let Some(spot) = self.find_free_cell_in(g_room, &mut rng) {
                let _ = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "nine_earth_gravity_stele",
                    Some("basalt"),
                    spot,
                    None,
                    false,
                    None,
                );
            }
        }
        if biome.kind == crate::content::BiomeKind::Realm {
            let prov = {
                let ws = self.world().resource::<crate::world_sim::WorldState>();
                ws.sites
                    .get(ws.current_site as usize)
                    .map(|s| ws.grid.province_at(s.x, s.y))
                    .unwrap_or(crate::worldgen::ClimateProvince::CentralJadePlains)
            };
            let realm_nodes = (8 + depth as usize * 2).min(15);
            let mut node_rng = SimRng::derive(seed ^ (depth as u64), streams::SPAWNING + 920);
            crate::furniture::populate_resource_nodes(self, prov, realm_nodes, &mut node_rng);
        }
        if biome.kind == crate::content::BiomeKind::Realm && depth >= 1 && layout.rooms.len() >= 2 {
            let mid = &layout.rooms[layout.rooms.len() / 2];
            if rng.chance(24) && self.content().items.contains_key("sword_scar_stele") {
                let spot = self.find_free_cell_in(mid, &mut rng).unwrap_or(mid.center());
                let _ = self.spawn_item("sword_scar_stele", spot);
            }
            if rng.chance(18)
                && self.content().creatures.contains_key("sealed_ancient_cultivator")
                && self.content().formations.contains_key("nine_chain_suppression_seal")
            {
                let seal_room = &layout.rooms[1];
                let center = self.find_free_cell_in(seal_room, &mut rng).unwrap_or(seal_room.center());
                if let Ok(prisoner) = self.spawn_creature_with_rng("sealed_ancient_cultivator", center, false, Some(&mut rng)) {
                    let psid = self.world().get::<StableId>(prisoner).map_or(1, |s| s.0);
                    let pname = self.world().get::<DisplayName>(prisoner).map_or_else(|| "Ancient Elder".to_string(), |n| n.0.clone());
                    let skill_id = self
                        .world_mut()
                        .resource_mut::<crate::skills::SkillRegistry>()
                        .insert_generated(seed ^ psid ^ 0xA9C1_0001, pname, Some("seal"));
                    let righteous = psid.is_multiple_of(2);
                    self.world_mut().entity_mut(prisoner).insert(AncientPrisoner {
                        skill_id,
                        dao: "seal".to_string(),
                        righteous,
                        bargained: false,
                    });
                    let form_sid = self.next_stable_id();
                    self.world_mut().spawn((
                        form_sid,
                        center,
                        DisplayName("Nine-Chain Heaven-Locking Seal".to_string()),
                        Appearance { glyph: '^', palette_index: 28, sprite: Some("sealing_array_flag".to_string()) },
                        PlacedFormation {
                            def_id: "nine_chain_suppression_seal".to_string(),
                            owner_id: 0,
                            charges: 0,
                            spirit_stones: 35,
                            siphon_qi: false,
                            ancient_seal: true,
                            array_skill: 6,
                            hostile_array: false,
                        },
                    ));
                }
            }
            // Spawn a crackable hostile dungeon Array Eye (Zhenyan) on deeper floors (45% chance).
            if floor >= 2 && layout.rooms.len() >= 3 {
                let mut eye_rng = SimRng::derive(seed ^ (floor as u64).wrapping_mul(0xE7E0_A123), streams::SPAWNING + 995);
                if eye_rng.chance(45) {
                    let room = &layout.rooms[1 + eye_rng.below((layout.rooms.len() - 1) as u32) as usize];
                    let eye_pos = room.center();
                    let eye_def = if eye_rng.chance(60) { "lightning_trap_array" } else { "defensive_ward_array" };
                    if self.content().formations.contains_key(eye_def) && self.world().resource::<TileMap>().is_walkable(eye_pos) {
                        let eye_sid = self.next_stable_id();
                        let eye_name = if eye_def == "lightning_trap_array" {
                            "Hostile Thunder Array Eye"
                        } else {
                            "Hostile Ward Array Eye"
                        };
                        self.world_mut().spawn((
                            eye_sid,
                            eye_pos,
                            DisplayName(eye_name.to_string()),
                            Appearance { glyph: '^', palette_index: 26, sprite: Some("trap_array_flag".to_string()) },
                            PlacedFormation {
                                def_id: eye_def.to_string(),
                                owner_id: 0,
                                charges: 2,
                                spirit_stones: 0,
                                siphon_qi: false,
                                ancient_seal: false,
                                array_skill: (floor * 3).min(20),
                                hostile_array: true,
                            },
                        ));
                    }
                }
            }
        }
        if floor == 0 && biome.kind == crate::content::BiomeKind::Settlement {
            crate::non_human_world::maybe_seed_disguised_non_humans_on_floor(self, seed, floor);
        }
        Ok(())
    }

    fn find_free_cell_in(&mut self, room: &mapgen::Room, rng: &mut SimRng) -> Option<GridPos> {
        let occupied = self.occupied_cells(&[]);
        (0..12).map(|_| room.random_cell(rng)).find(|p| !occupied.contains(p))
    }

    fn occupied_cells(&mut self, except: &[Entity]) -> BTreeSet<GridPos> {
        let world = self.world_mut();
        world
            .query_filtered::<(Entity, &GridPos), (With<BlocksMovement>, Without<Dead>)>()
            .iter(world)
            .filter(|(e, _)| !except.contains(e))
            .map(|(_, p)| *p)
            .collect()
    }

    /// Closest walkable, unoccupied cell to `start` (breadth-first).
    pub(crate) fn nearest_free_cell(&mut self, start: GridPos) -> Option<GridPos> {
        let player: Vec<Entity> = self.player().into_iter().collect();
        self.nearest_free_cell_except(start, &player)
    }

    /// Closest walkable cell to `start` not occupied by anyone except `except`.
    pub(crate) fn nearest_free_cell_except(&mut self, start: GridPos, except: &[Entity]) -> Option<GridPos> {
        let occupied = self.occupied_cells(except);
        let map = self.tile_map().clone();
        let mut seen = BTreeSet::from([start]);
        let mut queue = VecDeque::from([start]);
        while let Some(pos) = queue.pop_front() {
            if map.is_walkable(pos) && !occupied.contains(&pos) {
                return Some(pos);
            }
            for dir in Direction::ALL {
                let next = pos.step(dir);
                if map.in_bounds(next) && seen.insert(next) {
                    queue.push_back(next);
                }
            }
        }
        None
    }

    /// Move `traveller` (and everything it carries) `delta` floors. The active floor follows it.
    pub(crate) fn change_floor(&mut self, traveller: Entity, delta: i8) {
        if self.world().get_entity(traveller).is_err() {
            return;
        }
        let player = traveller;
        let (floor, total) = {
            let d = self.world().resource::<Dungeon>();
            (d.floor, d.total)
        };
        let target = floor as i16 + delta as i16;
        if target < 0 || target >= total as i16 {
            return;
        }
        let target = target as u8;

        let now_ticks = self.time().ticks;
        let refreshed_depths = {
            let mut dungeon = self.world_mut().resource_mut::<Dungeon>();
            if floor == 0 && target >= 1 {
                let cleared_ready = dungeon.cleared
                    && now_ticks.saturating_sub(dungeon.cleared_at_tick.unwrap_or(now_ticks)) >= 3 * crate::systems::TICKS_PER_DAY;
                let stale_ready = !dungeon.cleared
                    && !dungeon.stored.is_empty()
                    && dungeon.last_surface_tick.is_some_and(|t| now_ticks.saturating_sub(t) >= 7 * crate::systems::TICKS_PER_DAY);
                if cleared_ready || stale_ready {
                    dungeon.refresh_cycle = dungeon.refresh_cycle.saturating_add(1);
                    dungeon.seed_offset = dungeon.seed_offset.wrapping_add(0x9E37_79B9_u64.wrapping_mul(dungeon.refresh_cycle as u64));
                    dungeon.cleared = false;
                    dungeon.cleared_at_tick = None;
                    dungeon.stored.retain(|s| s.floor == 0);
                    true
                } else {
                    false
                }
            } else {
                if target == 0 {
                    dungeon.last_surface_tick = Some(now_ticks);
                }
                false
            }
        };
        if refreshed_depths {
            push_log(self.world_mut(), "New spirit beasts and freshly crystallized ore veins have reclaimed the depths below!".to_string());
        }

        // 1. Freeze the current floor (everything except the travellers: the traveller, their
        //    living companions, and everything any of them carries). Nemeses slip away instead.
        crate::nemesis::withdraw_all(self.world_mut());
        let world = self.world_mut();
        let leader_id = world.get::<StableId>(player).map(|id| id.0);
        let companions: Vec<Entity> = world
            .query_filtered::<(Entity, &Companion), Without<Dead>>()
            .iter(world)
            .filter(|(_, c)| Some(c.leader) == leader_id)
            .map(|(e, _)| e)
            .collect();
        let stalkers = crate::oaths::cross_floor_stalkers(world, player);
        let mut travellers = BTreeSet::from([player]);
        for member in std::iter::once(player).chain(companions.iter().copied()).chain(stalkers.iter().copied()) {
            travellers.insert(member);
            if let Some(inv) = world.get::<Inventory>(member) {
                travellers.extend(inv.items.iter().copied());
            }
            if let Some(body) = world.get::<Body>(member) {
                travellers.extend(body.equipped());
            }
        }
        let mut staying: Vec<(u64, Entity)> = world
            .query::<(Entity, &StableId)>()
            .iter(world)
            .filter(|(e, _)| !travellers.contains(e))
            .map(|(e, id)| (id.0, e))
            .collect();
        staying.sort();
        let entities: Vec<EntitySave> = staying.iter().map(|(id, e)| save_entity(world, *id, *e)).collect();
        for (_, e) in &staying {
            world.despawn(*e);
        }
        let old_map = world.resource::<TileMap>().clone();
        let explored = tileset_rows(&world.resource::<PlayerVision>().explored, &old_map);
        let surfaces = std::mem::take(&mut *world.resource_mut::<crate::surfaces::SurfaceMap>());
        let snapshot = FloorSnapshot { floor, map: old_map.to_ascii(), explored, entities, surfaces };
        let restored = {
            let mut dungeon = world.resource_mut::<Dungeon>();
            dungeon.stored.retain(|s| s.floor != floor);
            dungeon.stored.push(snapshot);
            let found = dungeon.stored.iter().position(|s| s.floor == target);
            found.map(|i| dungeon.stored.remove(i))
        };

        // 2. Arrive: restore the target floor, or generate it the first time.
        let is_fresh_floor = restored.is_none();
        let (map, explored) = match restored {
            Some(snap) => {
                let rows: Vec<&str> = snap.map.iter().map(String::as_str).collect();
                let map = TileMap::from_ascii(&rows);
                let explored = rows_to_tileset(&snap.explored, &map);
                let world = self.world_mut();
                world.insert_resource(map.clone());
                world.insert_resource(snap.surfaces);
                spawn_entities(world, &snap.entities);
                (map, explored)
            }
            None => {
                let biome = self.floor_biome(target);
                let seed = self.seed() ^ self.world().resource::<Dungeon>().seed_offset;
                let layout = floor_layout(&biome, seed, target, total);
                self.world_mut().insert_resource(layout.map.clone());
                if let Err(e) = self.populate_floor(&biome, &layout, target, total) {
                    let tick = self.time().ticks;
                    self.world_mut().resource_mut::<crate::events::MessageLog>().push(tick, format!("[error] {e}"));
                }
                let explored = TileSet::for_map(&layout.map);
                (layout.map, explored)
            }
        };

        // 3. Place the player on the matching stairs, companions & any yandere stalkers around them.
        let stairs = if delta > 0 { Tile::StairsUp } else { Tile::StairsDown };
        let landing = map.find(stairs).or_else(|| map.iter().find(|(_, t)| t.is_walkable()).map(|(p, _)| p)).unwrap_or_default();
        let mut unplaced: Vec<Entity> = std::iter::once(player)
            .chain(companions.iter().copied())
            .chain(stalkers.iter().copied())
            .collect();
        let landing = self.nearest_free_cell_except(landing, &unplaced).unwrap_or(landing);
        unplaced.retain(|e| *e != player);
        let world = self.world_mut();
        if let Ok(mut e) = world.get_entity_mut(player) {
            e.insert((landing, AutoTravel(None), Intent(None)));
            e.remove::<Meditating>();
            e.remove::<crate::explore::AutoExplore>();
        }
        for member in companions.clone() {
            let spot = self.nearest_free_cell_except(landing, &unplaced).unwrap_or(landing);
            unplaced.retain(|e| *e != member);
            if let Ok(mut e) = self.world_mut().get_entity_mut(member) {
                e.insert((spot, AutoTravel(None), Intent(None)));
            }
        }
        let stalker_ring: Vec<GridPos> = self
            .world()
            .resource::<TileMap>()
            .iter()
            .filter(|(p, t)| t.is_walkable() && p.chebyshev(landing) >= 3 && p.chebyshev(landing) <= 6)
            .map(|(p, _)| p)
            .collect();
        for stalker in &stalkers {
            let spot = stalker_ring
                .iter()
                .copied()
                .find(|p| self.nearest_free_cell_except(*p, &unplaced) == Some(*p))
                .unwrap_or_else(|| self.nearest_free_cell_except(landing, &unplaced).unwrap_or(landing));
            unplaced.retain(|e| *e != *stalker);
            if let Ok(mut e) = self.world_mut().get_entity_mut(*stalker) {
                e.insert((spot, AutoTravel(None), Intent(None)));
            }
        }
        if !stalkers.is_empty() {
            push_log(self.world_mut(), "Faint footsteps echo behind you on the stairs...");
        }
        let world = self.world_mut();
        {
            let mut dungeon = world.resource_mut::<Dungeon>();
            dungeon.floor = target;
        }
        // Floors may belong to different biomes (a settlement above a realm).
        let (biome_id, zone) = {
            let d = world.resource::<Dungeon>();
            (d.biome_of(target).map(str::to_string), d.zone_names.get(target as usize).cloned())
        };
        let zone_changed = biome_id.as_ref().is_some_and(|id| *id != world.resource::<crate::sim::ActiveBiome>().0);
        if let Some(id) = biome_id {
            world.insert_resource(crate::sim::ActiveBiome(id));
        }
        if let Some(zone) = zone {
            world.insert_resource(crate::sim::ZoneName(zone));
        }
        {
            let mut stats = world.resource_mut::<RunStats>();
            stats.deepest_floor = stats.deepest_floor.max(target);
        }
        {
            let mut vision = world.resource_mut::<PlayerVision>();
            vision.explored = explored;
            vision.visible = TileSet::for_map(&map);
        }
        let zone = world.resource::<crate::sim::ZoneName>().0.clone();
        let text = match (delta > 0, zone_changed) {
            (true, true) => format!("You climb down into {zone}."),
            (false, true) => format!("You climb back out to {zone}."),
            (true, false) => format!("You descend to floor {} of {total}.", target + 1),
            (false, false) => format!("You climb back up to floor {} of {total}.", target + 1),
        };
        push_log(world, text);
        crate::poi_directory::reset_floor_directory(world);
        if target > 0 {
            self.maybe_trigger_auction_robbery();
            if is_fresh_floor {
                let (site_id, seed_val) = {
                    let ws = self.world().resource::<crate::world_sim::WorldState>();
                    (ws.current_site, self.seed())
                };
                let prof = self
                    .world()
                    .resource::<crate::world_sim::WorldState>()
                    .realm_profiles
                    .get(&site_id)
                    .cloned()
                    .unwrap_or_else(|| crate::proc_systems::SecretRealmProfile::generate(seed_val, site_id.wrapping_add(target as u16)));
                let summary = prof.summary_line();
                let haz = prof.hazard_surface();
                let is_miasma = prof.ancient_law == crate::proc_systems::RealmAncientLaw::WeepingMiasma;
                self.world_mut().resource_mut::<Dungeon>().realm_profile = Some(prof);
                if is_miasma {
                    let ppos = self.player_pos().unwrap_or(GridPos::new(10, 10));
                    for dx in [-2, 2] {
                        let hp = GridPos::new(ppos.x + dx, ppos.y);
                        if self.tile_map().is_walkable(hp) {
                            crate::surfaces::place_surface(self.world_mut(), hp, haz, Some(12));
                        }
                    }
                }
                push_log(self.world_mut(), format!("[Realm Profile] {summary}"));
                let _ = crate::proc_events::maybe_trigger_proc_event(
                    self.world_mut(),
                    crate::proc_events::EventTriggerContext::DungeonSecretRealm,
                );
            }
        }
        self.refresh_vision();
    }

    /// Switch to stored floor `target`, carrying `carry_items` across floors cleanly.
    pub(crate) fn switch_floor_preserving(&mut self, target: u8, carry_items: &[Entity]) {
        let floor = self.current_floor();
        if floor == target {
            return;
        }
        let carry_set: BTreeSet<Entity> = carry_items.iter().copied().collect();
        let world = self.world_mut();
        let mut staying: Vec<(u64, Entity)> = world
            .query::<(Entity, &StableId)>()
            .iter(world)
            .filter(|(e, _)| !carry_set.contains(e))
            .map(|(e, id)| (id.0, e))
            .collect();
        staying.sort();
        let entities: Vec<EntitySave> = staying.iter().map(|(id, e)| save_entity(world, *id, *e)).collect();
        for (_, e) in &staying {
            world.despawn(*e);
        }
        let old_map = world.resource::<TileMap>().clone();
        let explored = tileset_rows(&world.resource::<PlayerVision>().explored, &old_map);
        let surfaces = std::mem::take(&mut *world.resource_mut::<crate::surfaces::SurfaceMap>());
        let snapshot = FloorSnapshot { floor, map: old_map.to_ascii(), explored, entities, surfaces };
        let restored = {
            let mut dungeon = world.resource_mut::<Dungeon>();
            dungeon.stored.retain(|s| s.floor != floor);
            dungeon.stored.push(snapshot);
            dungeon.stored.iter().position(|s| s.floor == target).map(|i| dungeon.stored.remove(i))
        };
        if let Some(snap) = restored {
            let rows: Vec<&str> = snap.map.iter().map(String::as_str).collect();
            let map = TileMap::from_ascii(&rows);
            let explored = rows_to_tileset(&snap.explored, &map);
            let world = self.world_mut();
            world.insert_resource(map.clone());
            world.insert_resource(snap.surfaces);
            spawn_entities(world, &snap.entities);
            let mut dungeon = world.resource_mut::<Dungeon>();
            dungeon.floor = target;
            let (biome_id, zone) = (
                dungeon.biome_of(target).map(str::to_string),
                dungeon.zone_names.get(target as usize).cloned(),
            );
            if let Some(id) = biome_id {
                world.insert_resource(crate::sim::ActiveBiome(id));
            }
            if let Some(zone) = zone {
                world.insert_resource(crate::sim::ZoneName(zone));
            }
            let mut vision = world.resource_mut::<PlayerVision>();
            vision.explored = explored;
            vision.visible = TileSet::for_map(&map);
        }
        crate::poi_directory::reset_floor_directory(self.world_mut());
    }
}
