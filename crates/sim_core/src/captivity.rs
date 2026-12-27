//! Stronghold imprisonment, prison breaks, meridian seals, and capturing beaten foes.

use crate::components::*;
use crate::content::{ContentRegistry, FormationKind};
use crate::dungeon::RealmGuardian;
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::knowledge::{KNOW_ALL, reveal_to_player};
use crate::nemesis::{NemesisBoard, NemesisMark, NemesisStatus};
use crate::rng::SimRng;
use crate::save::ReplayCommand;
use crate::sect::{ColonistAi, FacilityKind, SettlementJobBoard};
use crate::sim::{PlayerCommands, Simulation};
use crate::skills::{SkillId, practice, skill_level};
use crate::social::{add_reputation, has_memory, remember};
use crate::systems::{capitalize, label, push_log};
use crate::world_sim::{SiteKind, WorldState};
use bevy_ecs::prelude::*;

/// Returns `Some(door)` if any `PrisonDoor` stands at `to` and blocks `actor`
/// (player-controlled or bearing an active `MeridianSeal`).
pub fn blocks_prison_door(world: &World, actor: Entity, to: GridPos) -> Option<Entity> {
    if world.get::<DirectPlayerControl>(actor).is_none() && world.get::<MeridianSeal>(actor).is_none() {
        return None;
    }
    let door_id = world.components().component_id::<PrisonDoor>()?;
    let mut best: Option<(u64, Entity)> = None;
    for arch in world.archetypes().iter().filter(|a| a.contains(door_id)) {
        for arch_e in arch.entities() {
            let e = arch_e.id();
            if world.get::<PrisonDoor>(e).is_some() && world.get::<GridPos>(e) == Some(&to) {
                let sid = world.get::<StableId>(e).map_or(u64::MAX, |s| s.0);
                if best.is_none_or(|(best_sid, _)| sid < best_sid) {
                    best = Some((sid, e));
                }
            }
        }
    }
    best.map(|(_, e)| e)
}

/// Whether `actor`'s qi circulation is locked by active meridian-sealing needles.
pub fn is_sealed(world: &World, actor: Entity) -> bool {
    world.get::<MeridianSeal>(actor).is_some_and(|s| s.layers > 0)
}

/// Erode active meridian-sealing needles during meditation. Returns a log message if a layer loosened or shattered.
pub fn erode_seal_on_meditate(world: &mut World, actor: Entity) -> Option<String> {
    let soul_stage = world.get::<ThreePaths>(actor).map_or(0, |p| p.soul_stage);
    let step = 1 + u8::from(soul_stage >= 1);
    let shattered = {
        let mut seal = world.get_mut::<MeridianSeal>(actor)?;
        if seal.layers == 0 {
            return None;
        }
        seal.layers = seal.layers.saturating_sub(step);
        seal.layers == 0
    };
    if shattered {
        if let Ok(mut em) = world.get_entity_mut(actor) {
            em.remove::<MeridianSeal>();
        }
        if let Some(mut qi) = world.get_mut::<Qi>(actor) {
            qi.current = qi.max;
        }
        Some("With a sharp chime, your inner qi shatters the last meridian-sealing needle!".to_string())
    } else {
        Some("Your cycling qi loosens one sealing needle.".to_string())
    }
}

fn embodied_player(world: &mut World) -> Option<(Entity, u64)> {
    let mut q = world.query_filtered::<(Entity, &StableId), (With<DirectPlayerControl>, Without<Dead>)>();
    q.iter(world).min_by_key(|(_, id)| **id).map(|(e, id)| (e, id.0))
}

#[derive(Clone, Copy)]
struct BrigSite {
    bx: i32,
    by: i32,
    door_pos: GridPos,
    guard_pos: GridPos,
    chest_pos: GridPos,
    tier: u8,
    wall_count: usize,
}

fn choose_brig_site(map: &TileMap) -> BrigSite {
    let (w, h) = (map.width(), map.height());
    let (x_min, x_max) = if w >= 9 { (2, w - 7) } else { (1, (w - 6).max(1)) };
    let (y_min, y_max) = if h >= 9 { (2, h - 7) } else { (1, (h - 6).max(1)) };

    let is_stairs = |p: GridPos| matches!(map.get(p), Tile::StairsUp | Tile::StairsDown);
    let interior = |p: GridPos| p.x >= 1 && p.x < w - 1 && p.y >= 1 && p.y < h - 1;

    let mut best: Option<BrigSite> = None;

    for by in y_min..=y_max {
        for bx in x_min..=x_max {
            if bx + 4 >= w - 1 || by + 4 >= h - 1 {
                continue;
            }
            let mut has_stairs = false;
            let mut wall_count = 0usize;
            for yy in by..by + 5 {
                for xx in bx..bx + 5 {
                    let p = GridPos::new(xx, yy);
                    if is_stairs(p) {
                        has_stairs = true;
                        break;
                    }
                    if map.get(p) == Tile::Wall {
                        wall_count += 1;
                    }
                }
                if has_stairs {
                    break;
                }
            }
            if has_stairs {
                continue;
            }

            let sides = [
                (GridPos::new(bx + 2, by), GridPos::new(0, -1), GridPos::new(1, 0)),
                (GridPos::new(bx + 2, by + 4), GridPos::new(0, 1), GridPos::new(1, 0)),
                (GridPos::new(bx, by + 2), GridPos::new(-1, 0), GridPos::new(0, 1)),
                (GridPos::new(bx + 4, by + 2), GridPos::new(1, 0), GridPos::new(0, 1)),
            ];

            for (door_pos, out, perp) in sides {
                let guard_pos = GridPos::new(door_pos.x + out.x, door_pos.y + out.y);
                if !interior(guard_pos) || is_stairs(guard_pos) {
                    continue;
                }
                let side1 = GridPos::new(guard_pos.x + perp.x, guard_pos.y + perp.y);
                let side2 = GridPos::new(guard_pos.x - perp.x, guard_pos.y - perp.y);

                let (chest_pos, chest_walkable) = if interior(side1) && !is_stairs(side1) && map.is_walkable(side1) {
                    (side1, true)
                } else if interior(side2) && !is_stairs(side2) && map.is_walkable(side2) {
                    (side2, true)
                } else if interior(side1) && !is_stairs(side1) {
                    (side1, false)
                } else if interior(side2) && !is_stairs(side2) {
                    (side2, false)
                } else {
                    (guard_pos, map.is_walkable(guard_pos))
                };

                let guard_walkable = map.is_walkable(guard_pos);
                let tier = if guard_walkable && chest_walkable && wall_count == 25 {
                    0
                } else if guard_walkable && chest_walkable {
                    1
                } else if guard_walkable {
                    2
                } else {
                    3
                };

                let candidate = BrigSite { bx, by, door_pos, guard_pos, chest_pos, tier, wall_count };
                let replace = match best {
                    None => true,
                    Some(prev) => (candidate.tier, std::cmp::Reverse(candidate.wall_count)) < (prev.tier, std::cmp::Reverse(prev.wall_count)),
                };
                if replace {
                    best = Some(candidate);
                }
            }
        }
    }

    best.unwrap_or_else(|| {
        let bx = x_min.min((w - 6).max(1));
        let by = y_min.min((h - 6).max(1));
        let door_pos = GridPos::new(bx + 2, by + 4);
        let guard_pos = GridPos::new(bx + 2, (by + 5).min(h - 2));
        let chest_pos = GridPos::new((bx + 3).min(w - 2), guard_pos.y);
        BrigSite { bx, by, door_pos, guard_pos, chest_pos, tier: 3, wall_count: 0 }
    })
}

fn connect_brig_corridor(map: &mut TileMap, start: GridPos, brig: BrigSite) {
    let in_brig = |p: GridPos| p.x >= brig.bx && p.x < brig.bx + 5 && p.y >= brig.by && p.y < brig.by + 5;
    let is_existing_walkable = |p: GridPos| !in_brig(p) && p != brig.guard_pos && p != brig.chest_pos && map.is_walkable(p);
    if Direction::ALL.iter().any(|d| is_existing_walkable(start.step(*d))) {
        return;
    }

    let target = map
        .iter()
        .filter(|(p, t)| t.is_walkable() && !in_brig(*p) && *p != brig.guard_pos && *p != brig.chest_pos)
        .min_by_key(|(p, _)| (p.chebyshev(start), p.y, p.x))
        .map(|(p, _)| p);
    let Some(goal) = target else { return };

    // Carve an L-shaped corridor from `start` to `goal` without touching stairs or the brig box.
    let mut cur = start;
    while cur.x != goal.x {
        cur.x += (goal.x - cur.x).signum();
        if !in_brig(cur) && !matches!(map.get(cur), Tile::StairsUp | Tile::StairsDown) {
            map.set(cur, Tile::Floor);
        }
    }
    while cur.y != goal.y {
        cur.y += (goal.y - cur.y).signum();
        if !in_brig(cur) && !matches!(map.get(cur), Tile::StairsUp | Tile::StairsDown) {
            map.set(cur, Tile::Floor);
        }
    }
}

fn collect_chest_items(world: &mut World, player: Entity, chest_pos: GridPos) -> usize {
    let mut items: Vec<(u64, Entity)> = {
        let mut q = world.query_filtered::<(Entity, &StableId, &GridPos), With<ItemKind>>();
        q.iter(world)
            .filter(|(_, _, pos)| **pos == chest_pos)
            .map(|(e, sid, _)| (sid.0, e))
            .collect()
    };
    items.sort_by_key(|(sid, _)| *sid);
    let count = items.len();
    for (_, item) in items {
        if let Ok(mut e) = world.get_entity_mut(item) {
            e.remove::<GridPos>();
        }
        if let Some(mut inv) = world.get_mut::<Inventory>(player)
            && !inv.items.contains(&item)
        {
            inv.items.push(item);
        }
    }
    count
}

fn clear_seal_and_restore_qi(world: &mut World, player: Entity) {
    if let Ok(mut em) = world.get_entity_mut(player) {
        em.remove::<MeridianSeal>();
    }
    if let Some(mut qi) = world.get_mut::<Qi>(player) {
        qi.current = qi.max;
    }
}

fn flip_nearby_wardens_hostile(world: &mut World, origin: GridPos, radius: i32) {
    let wardens: Vec<Entity> = {
        let mut q = world.query_filtered::<(Entity, &GridPos), (With<PrisonWarden>, Without<Dead>)>();
        q.iter(world).filter(|(_, pos)| pos.chebyshev(origin) <= radius).map(|(e, _)| e).collect()
    };
    for w in wardens {
        if let Ok(mut em) = world.get_entity_mut(w) {
            em.remove::<NeutralAi>();
            em.insert(HostileAi);
        }
    }
}

fn calm_nearby_wardens(world: &mut World, origin: GridPos, radius: i32) {
    let wardens: Vec<Entity> = {
        let mut q = world.query_filtered::<(Entity, &GridPos), (With<PrisonWarden>, Without<Dead>)>();
        q.iter(world).filter(|(_, pos)| pos.chebyshev(origin) <= radius).map(|(e, _)| e).collect()
    };
    for w in wardens {
        if let Ok(mut em) = world.get_entity_mut(w) {
            em.remove::<HostileAi>();
            em.insert(NeutralAi);
        }
    }
}

fn stronghold_exit_cell(map: &TileMap, avoid_center: GridPos, avoid_box: Option<(i32, i32)>) -> GridPos {
    let in_box = |p: GridPos| {
        avoid_box.is_some_and(|(bx, by)| p.x >= bx && p.x < bx + 5 && p.y >= by && p.y < by + 5)
    };
    if let Some(stairs) = map.find(Tile::StairsUp).filter(|p| !in_box(*p)) {
        return stairs;
    }
    // Prefer an interior room/courtyard walkable tile with 4 walkable neighbors away from the brig.
    let room_cell = map
        .iter()
        .filter(|(p, t)| {
            t.is_walkable()
                && !in_box(*p)
                && p.chebyshev(avoid_center) >= 8
                && Direction::ALL.iter().all(|d| map.is_walkable(p.step(*d)))
        })
        .map(|(p, _)| p)
        .next();
    if let Some(pos) = room_cell {
        return pos;
    }
    map.iter()
        .filter(|(p, t)| t.is_walkable() && !in_box(*p))
        .max_by_key(|(p, _)| (p.chebyshev(avoid_center), std::cmp::Reverse((p.y, p.x))))
        .map(|(p, _)| p)
        .unwrap_or(avoid_center)
}

impl Simulation {
    /// Haul a defeated player into a bandit stronghold brig, sealing their meridians and piling
    /// their gear outside the cell bars under guard.
    pub(crate) fn imprison_player_in_stronghold(&mut self, captor: Entity, nemesis_id: Option<u64>) {
        let captor_exists = self.world().get_entity(captor).is_ok();
        let faction = captor_exists
            .then(|| self.world().get::<Faction>(captor).map(|f| f.0.clone()))
            .flatten()
            .unwrap_or_else(|| "black_wind_bandits".to_string());
        let captor_name = if captor_exists {
            capitalize(&label(self.world(), captor).0)
        } else {
            "Your captor".to_string()
        };
        let personality: Vec<String> = if captor_exists {
            self.world().get::<PersonalityTraits>(captor).map(|t| t.0.clone()).unwrap_or_default()
        } else {
            Vec::new()
        };

        if captor_exists {
            crate::nemesis::withdraw_entity(self.world_mut(), captor);
        }

        let (rank, level) = nemesis_id
            .and_then(|id| self.nemesis_board().get(id))
            .map_or((1u8, 2u8), |r| (r.rank, r.level));
        let mut ransom_copper: u64 = 120 + rank as u64 * 80 + level as u64 * 25;
        if personality.iter().any(|t| t == "greedy") {
            ransom_copper = ransom_copper * 5 / 4;
        }

        // Travel to matching BanditFortress (or any BanditFortress) on floor 0 if overworld is active.
        let fort_id = {
            let ws = self.world_state();
            if ws.overland_active && !ws.sites.is_empty() {
                ws.sites
                    .iter()
                    .filter(|s| s.kind == SiteKind::BanditFortress && s.faction == faction)
                    .min_by_key(|s| s.id)
                    .or_else(|| {
                        ws.sites
                            .iter()
                            .filter(|s| s.kind == SiteKind::BanditFortress)
                            .min_by_key(|s| s.id)
                    })
                    .map(|s| s.id)
            } else {
                None
            }
        };

        if let Some(id) = fort_id {
            let here = {
                let ws = self.world_state();
                ws.overworld_pos.is_none() && ws.current_site == id
            };
            if !here {
                let _ = self.travel_to_site_with(id, false, false);
            }
            if let Some((player, _)) = embodied_player(self.world_mut()) {
                while self.current_floor() > 0 {
                    let before = self.current_floor();
                    self.change_floor(player, -1);
                    if self.current_floor() == before {
                        break;
                    }
                }
            }
        }

        let Some((player, player_sid)) = embodied_player(self.world_mut()) else { return };
        let fort_name = fort_id
            .and_then(|id| self.world_state().sites.get(id as usize).map(|s| s.name.clone()))
            .unwrap_or_else(|| self.zone_name().to_string());

        // Carve the deterministic 5x5 brig room.
        let mut map = self.tile_map().clone();
        let brig = choose_brig_site(&map);
        for yy in brig.by..brig.by + 5 {
            for xx in brig.bx..brig.bx + 5 {
                let p = GridPos::new(xx, yy);
                let inner = xx > brig.bx && xx < brig.bx + 4 && yy > brig.by && yy < brig.by + 4;
                if inner || p == brig.door_pos {
                    map.set(p, Tile::Floor);
                } else if !matches!(map.get(p), Tile::StairsUp | Tile::StairsDown) {
                    map.set(p, Tile::Wall);
                }
            }
        }
        if !matches!(map.get(brig.guard_pos), Tile::StairsUp | Tile::StairsDown) {
            map.set(brig.guard_pos, Tile::Floor);
        }
        if !matches!(map.get(brig.chest_pos), Tile::StairsUp | Tile::StairsDown) {
            map.set(brig.chest_pos, Tile::Floor);
        }
        if brig.tier == 3 {
            connect_brig_corridor(&mut map, brig.guard_pos, brig);
        }
        self.world_mut().insert_resource(map.clone());

        let cell_center = GridPos::new(brig.bx + 2, brig.by + 2);
        let in_brig = |p: GridPos| p.x >= brig.bx && p.x < brig.bx + 5 && p.y >= brig.by && p.y < brig.by + 5;
        let gate = stronghold_exit_cell(&map, cell_center, Some((brig.bx, brig.by)));

        // Displace any non-player entities trapped inside the newly carved 5x5 brig (or blocking guard_pos).
        let displaced: Vec<Entity> = {
            let world = self.world_mut();
            let mut q = world.query::<(Entity, &StableId, &GridPos)>();
            let mut list: Vec<(u64, Entity)> = q
                .iter(world)
                .filter(|(e, _, pos)| *e != player && (in_brig(**pos) || **pos == brig.guard_pos))
                .map(|(e, sid, _)| (sid.0, e))
                .collect();
            list.sort_by_key(|(sid, _)| *sid);
            list.into_iter().map(|(_, e)| e).collect()
        };
        for ent in displaced {
            let is_companion = self.world().get::<Companion>(ent).is_some_and(|c| c.leader == player_sid);
            let target = if is_companion { gate } else { brig.chest_pos };
            let spot = self
                .nearest_free_cell_except(target, &[])
                .filter(|p| !in_brig(*p) && *p != brig.guard_pos)
                .unwrap_or(gate);
            if let Ok(mut em) = self.world_mut().get_entity_mut(ent) {
                em.insert(spot);
            }
        }

        // Place all player companions at the stronghold gate/entry tile.
        let companions: Vec<Entity> = {
            let world = self.world_mut();
            let mut q = world.query_filtered::<(Entity, &StableId, &Companion), Without<Dead>>();
            let mut list: Vec<(u64, Entity)> = q
                .iter(world)
                .filter(|(_, _, c)| c.leader == player_sid)
                .map(|(e, sid, _)| (sid.0, e))
                .collect();
            list.sort_by_key(|(sid, _)| *sid);
            list.into_iter().map(|(_, e)| e).collect()
        };
        for comp in companions {
            let spot = self
                .nearest_free_cell_except(gate, &[])
                .filter(|p| !in_brig(*p) && *p != brig.guard_pos)
                .unwrap_or(gate);
            if let Ok(mut em) = self.world_mut().get_entity_mut(comp) {
                em.insert((spot, AutoTravel(None), Intent(None)));
            }
        }

        // Strip equipped & inventory items from player and pile them at chest_pos (keep Wallet).
        let mut confiscated = Vec::new();
        {
            let world = self.world_mut();
            if let Some(mut body) = world.get_mut::<Body>(player) {
                for part in &mut body.parts {
                    if let Some(item) = part.equipped.take() {
                        confiscated.push(item);
                    }
                }
            }
            if let Some(mut inv) = world.get_mut::<Inventory>(player) {
                confiscated.append(&mut inv.items);
            }
            for item in confiscated {
                if let Ok(mut em) = world.get_entity_mut(item) {
                    em.insert(brig.chest_pos);
                }
            }
        }

        // Seal player inside the 3x3 cell center.
        {
            let world = self.world_mut();
            if let Ok(mut em) = world.get_entity_mut(player) {
                em.insert((
                    cell_center,
                    AutoTravel(None),
                    Intent(None),
                    MeridianSeal {
                        layers: 3,
                        captor_id: nemesis_id,
                        faction: faction.clone(),
                        ransom_copper,
                        chest_pos: brig.chest_pos,
                    },
                ));
                em.remove::<Meditating>();
                em.remove::<crate::explore::AutoExplore>();
            }
            if let Some(mut qi) = world.get_mut::<Qi>(player) {
                qi.current = 0;
            }
            if let Some(mut hp) = world.get_mut::<Health>(player) {
                hp.current = (hp.max / 2).max(1);
            }
        }

        // Spawn PrisonDoor (no BlocksMovement so FOV stays open and only blocked actors are stopped).
        let door_sid = self.alloc_stable_id_pub();
        self.world_mut().spawn((
            door_sid,
            brig.door_pos,
            DisplayName("spirit-iron cell bars".to_string()),
            Appearance { glyph: '+', palette_index: 14, sprite: None },
            PrisonDoor {
                hp: 25,
                lock_dc: 18,
                faction: faction.clone(),
                ransom_copper,
            },
        ));

        // Spawn PrisonWarden guard outside the cell bars.
        let warden_creature = if self.content().creatures.contains_key("jackal_bandit") {
            Some("jackal_bandit".to_string())
        } else {
            self.content().creatures.keys().next().cloned()
        };
        if let Some(cid) = warden_creature
            && let Ok(warden) = self.spawn_creature(&cid, brig.guard_pos, false)
        {
            let mut em = self.world_mut().entity_mut(warden);
            em.remove::<HostileAi>();
            em.insert((
                NeutralAi,
                Home(brig.guard_pos),
                DisplayName("Stronghold Jailer".to_string()),
                ProperName,
                Faction(faction.clone()),
                PrisonWarden {
                    faction,
                    ransom_copper,
                    chest_pos: brig.chest_pos,
                },
            ));
        }

        push_log(
            self.world_mut(),
            format!(
                "You wake chained inside a spirit-iron cell of {fort_name} ({captor_name}'s brig). Your gear lies piled outside the bars, and silver needles seal your meridians!"
            ),
        );
        self.refresh_vision();
    }

    /// Haul a player arrested by local constables into a deterministic 5x5 Yamen / Law-Hall brig
    /// **on the current settlement floor** (never warps away to a distant Bandit Fortress).
    pub(crate) fn imprison_player_in_settlement_brig(
        &mut self,
        captor_sid: u64,
        faction: &str,
        sentence_days: u8,
        fine_copper: u64,
    ) -> String {
        let Some((player, player_sid)) = embodied_player(self.world_mut()) else {
            return "No embodied cultivator.".to_string();
        };
        let zone_name = self.zone_name().to_string();
        let settlement_key = crate::crime_justice::current_settlement_key(self.world());

        let mut map = self.tile_map().clone();
        let brig = choose_brig_site(&map);
        for yy in brig.by..brig.by + 5 {
            for xx in brig.bx..brig.bx + 5 {
                let p = GridPos::new(xx, yy);
                let inner = xx > brig.bx && xx < brig.bx + 4 && yy > brig.by && yy < brig.by + 4;
                if inner || p == brig.door_pos {
                    map.set(p, Tile::Floor);
                } else if !matches!(map.get(p), Tile::StairsUp | Tile::StairsDown) {
                    map.set(p, Tile::Wall);
                }
            }
        }
        if !matches!(map.get(brig.guard_pos), Tile::StairsUp | Tile::StairsDown) {
            map.set(brig.guard_pos, Tile::Floor);
        }
        if !matches!(map.get(brig.chest_pos), Tile::StairsUp | Tile::StairsDown) {
            map.set(brig.chest_pos, Tile::Floor);
        }
        if brig.tier == 3 {
            connect_brig_corridor(&mut map, brig.guard_pos, brig);
        }
        self.world_mut().insert_resource(map.clone());

        let cell_center = GridPos::new(brig.bx + 2, brig.by + 2);
        let in_brig = |p: GridPos| p.x >= brig.bx && p.x < brig.bx + 5 && p.y >= brig.by && p.y < brig.by + 5;
        let gate = stronghold_exit_cell(&map, cell_center, Some((brig.bx, brig.by)));

        // Displace non-player entities inside the carved brig box.
        let displaced: Vec<Entity> = {
            let world = self.world_mut();
            let mut q = world.query::<(Entity, &StableId, &GridPos)>();
            let mut list: Vec<(u64, Entity)> = q
                .iter(world)
                .filter(|(e, _, pos)| *e != player && (in_brig(**pos) || **pos == brig.guard_pos))
                .map(|(e, sid, _)| (sid.0, e))
                .collect();
            list.sort_by_key(|(sid, _)| *sid);
            list.into_iter().map(|(_, e)| e).collect()
        };
        for ent in displaced {
            let is_comp = self.world().get::<Companion>(ent).is_some_and(|c| c.leader == player_sid);
            let target = if is_comp { gate } else { brig.chest_pos };
            let spot = self
                .nearest_free_cell_except(target, &[])
                .filter(|p| !in_brig(*p) && *p != brig.guard_pos)
                .unwrap_or(gate);
            if let Ok(mut em) = self.world_mut().get_entity_mut(ent) {
                em.insert(spot);
            }
        }

        // Confiscate equipped + carried items to chest_pos (keeping Wallet so bribes/ransom still work).
        let mut confiscated = Vec::new();
        let mut forfeited_stolen = std::collections::BTreeSet::new();
        {
            let world = self.world_mut();
            if let Some(mut body) = world.get_mut::<Body>(player) {
                for part in &mut body.parts {
                    if let Some(item) = part.equipped.take() {
                        confiscated.push(item);
                    }
                }
            }
            if let Some(mut inv) = world.get_mut::<Inventory>(player) {
                confiscated.append(&mut inv.items);
            }
            for item in confiscated {
                if world.get::<ItemInstance>(item).is_some_and(|i| i.is_stolen())
                    && let Some(sid) = world.get::<StableId>(item).map(|s| s.0)
                {
                    forfeited_stolen.insert(sid);
                }
                if let Ok(mut em) = world.get_entity_mut(item) {
                    em.insert(brig.chest_pos);
                }
            }
        }

        let layers = (2 + sentence_days / 3).min(4);
        {
            let world = self.world_mut();
            if let Ok(mut em) = world.get_entity_mut(player) {
                em.insert((
                    cell_center,
                    AutoTravel(None),
                    Intent(None),
                    MeridianSeal {
                        layers,
                        captor_id: (captor_sid != 0).then_some(captor_sid),
                        faction: faction.to_string(),
                        ransom_copper: fine_copper.max(30),
                        chest_pos: brig.chest_pos,
                    },
                ));
                em.remove::<Meditating>();
                em.remove::<crate::explore::AutoExplore>();
            }
            if let Some(mut qi) = world.get_mut::<Qi>(player) {
                qi.current = 0;
            }
            if let Some(mut hp) = world.get_mut::<Health>(player) {
                hp.current = hp.current.max((hp.max / 2).max(1));
            }
        }

        // Remove any prior PrisonDoor on this floor before spawning a fresh one.
        let old_doors: Vec<Entity> = self
            .world()
            .iter_entities()
            .filter(|er| er.get::<PrisonDoor>().is_some())
            .map(|er| er.id())
            .collect();
        for d in old_doors {
            if self.world().get_entity(d).is_ok() {
                self.world_mut().despawn(d);
            }
        }

        let door_sid = self.alloc_stable_id_pub();
        self.world_mut().spawn((
            door_sid,
            brig.door_pos,
            DisplayName("yamen spirit-iron cell bars".to_string()),
            Appearance { glyph: '+', palette_index: 14, sprite: None },
            PrisonDoor {
                hp: 30,
                lock_dc: 18,
                faction: faction.to_string(),
                ransom_copper: fine_copper.max(30),
            },
        ));

        let warden_cid = if self.content().creatures.contains_key("iron_badge_constable") {
            "iron_badge_constable"
        } else if self.content().creatures.contains_key("imperial_guard") {
            "imperial_guard"
        } else {
            "militia_watchman"
        };
        if self.content().creatures.contains_key(warden_cid)
            && let Ok(warden) = self.spawn_creature(warden_cid, brig.guard_pos, false)
        {
            let mut em = self.world_mut().entity_mut(warden);
            em.remove::<HostileAi>();
            em.insert((
                NeutralAi,
                Home(brig.guard_pos),
                DisplayName("Yamen Brig Jailer".to_string()),
                ProperName,
                Faction(faction.to_string()),
                PrisonWarden {
                    faction: faction.to_string(),
                    ransom_copper: fine_copper.max(30),
                    chest_pos: brig.chest_pos,
                },
            ));
        }

        // Calm hostile town guards outside the cell and record the active sentence.
        let guards: Vec<Entity> = self
            .world()
            .iter_entities()
            .filter(|er| {
                er.get::<Dead>().is_none()
                    && er.get::<HostileAi>().is_some()
                    && er.get::<Faction>().is_some_and(|f| f.0 == faction)
            })
            .map(|er| er.id())
            .collect();
        for g in guards {
            if let Ok(mut em) = self.world_mut().get_entity_mut(g) {
                em.remove::<HostileAi>();
                em.insert(NeutralAi);
            }
        }
        let active_nem = self
            .world()
            .get_resource::<crate::nemesis::NemesisBoard>()
            .and_then(|nb| {
                nb.records
                    .iter()
                    .find(|r| r.is_active())
                    .map(|r| (r.name.clone(), r.creature.clone()))
            });
        let (cm_name, cm_kind) = active_nem.unwrap_or_else(|| ("Smiling Rat-Thief Hu".to_string(), "jackal_bandit".to_string()));
        let cm_pos = GridPos::new(brig.bx + 1, brig.by + 2);
        let cm_spawn_kind = if self.content().creatures.contains_key(&cm_kind) {
            cm_kind.as_str()
        } else {
            "jackal_bandit"
        };
        let mut cellmate_sid: Option<u64> = None;
        if self.content().creatures.contains_key(cm_spawn_kind)
            && let Ok(cm) = self.spawn_creature(cm_spawn_kind, cm_pos, false)
        {
            cellmate_sid = self.world().get::<StableId>(cm).map(|s| s.0);
            let mut em = self.world_mut().entity_mut(cm);
            em.remove::<HostileAi>();
            em.insert((
                NeutralAi,
                Home(cm_pos),
                DisplayName(cm_name.clone()),
                ProperName,
                MeridianSeal {
                    layers: 1,
                    captor_id: (captor_sid != 0).then_some(captor_sid),
                    faction: faction.to_string(),
                    ransom_copper: 40,
                    chest_pos: brig.chest_pos,
                },
            ));
        }
        let hairpin_note = if skill_level(self.world(), player, SkillId::Pickpocketing) >= 5 {
            " (You palmed a bent hairpin past the search.)"
        } else {
            ""
        };
        self.world_mut()
            .resource_mut::<crate::crime_justice::CrimeJusticeState>()
            .active_sentence = Some(crate::crime_justice::ActiveBrigSentence {
                settlement_key,
                faction: faction.to_string(),
                remaining_days: sentence_days.max(1),
                chest_pos: brig.chest_pos,
                forfeited_stolen_sids: forfeited_stolen,
                cellmate_sid,
                cellmate_name: cm_name.clone(),
                cellmate_freed: false,
            });
        self.refresh_vision();
        let msg = format!(
            "Locked inside the {zone_name} yamen brig ({sentence_days}-day sentence, {layers} seal needle(s)) alongside cellmate {cm_name}. Your gear lies piled outside the bars.{hairpin_note}"
        );
        push_log(self.world_mut(), msg.clone());
        msg
    }

    /// Interact with your local Yamen brig cellmate (`"taunt"`, `"truce"`, or `"free_riot"`).
    pub fn brig_cellmate_action(&mut self, act: &str) -> Result<String, String> {
        let (player, _) = embodied_player(self.world_mut())
            .ok_or_else(|| "You have no living body.".to_string())?;
        let ppos = self.world().get::<GridPos>(player).copied().ok_or("Nowhere to stand.")?;
        let (cm_sid, cm_name) = self
            .world()
            .resource::<crate::crime_justice::CrimeJusticeState>()
            .active_sentence
            .as_ref()
            .and_then(|s| Some((s.cellmate_sid?, s.cellmate_name.clone())))
            .ok_or("You share this cell with nobody.")?;
        let cm_e = self
            .world()
            .iter_entities()
            .find(|er| er.get::<Dead>().is_none() && er.get::<StableId>().is_some_and(|s| s.0 == cm_sid))
            .map(|er| er.id())
            .ok_or("Your cellmate is no longer here.")?;
        let door_e = self
            .world_mut()
            .query::<(Entity, &GridPos, &PrisonDoor)>()
            .iter(self.world())
            .min_by_key(|(_, pos, _)| pos.chebyshev(ppos))
            .map(|(e, _, _)| e);

        let msg = match act {
            "taunt" => {
                if let Some(de) = door_e
                    && let Some(mut d) = self.world_mut().get_mut::<PrisonDoor>(de)
                {
                    d.lock_dc = d.lock_dc.saturating_sub(4).max(6);
                }
                crate::persona_stats::grow_persona_stat(
                    self.world_mut(),
                    player,
                    crate::persona_stats::PersonaAttr::Presence,
                    1,
                    "taunting a furious cellmate",
                );
                format!("{cm_name} snarls and violently rattles the cell bars, loosening the lock (-4 DC)!")
            }
            "truce" => {
                if crate::social::has_memory(self.world(), cm_e) {
                    crate::social::remember(self.world_mut(), cm_e, player, "swore a quiet jailhouse truce", 20, true);
                }
                if let Some(de) = door_e
                    && let Some(mut d) = self.world_mut().get_mut::<PrisonDoor>(de)
                {
                    d.lock_dc = d.lock_dc.saturating_sub(5).max(6);
                }
                if let Some(mut nb) = self.world_mut().get_resource_mut::<crate::nemesis::NemesisBoard>()
                    && let Some(rec) = nb.records.iter_mut().find(|r| r.name == cm_name)
                {
                    rec.grudge = (rec.grudge - 15).max(0);
                }
                format!("You share a whispered jailhouse truce with {cm_name}. They slip you a hairpin (-5 lock DC, +20 opinion)!")
            }
            "free_riot" => {
                if let Some(de) = door_e
                    && self.world().get_entity(de).is_ok()
                {
                    self.world_mut().despawn(de);
                }
                self.world_mut()
                    .entity_mut(cm_e)
                    .remove::<MeridianSeal>()
                    .remove::<NeutralAi>()
                    .insert(HostileAi);
                if let Some(s) = self
                    .world_mut()
                    .resource_mut::<crate::crime_justice::CrimeJusticeState>()
                    .active_sentence
                    .as_mut()
                {
                    s.cellmate_freed = true;
                }
                flip_nearby_wardens_hostile(self.world_mut(), ppos, 12);
                format!("You pick {cm_name}'s shackles first! They roar and charge the jailer in a chaotic brig riot!")
            }
            _ => return Err("Unknown cellmate action.".to_string()),
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Perform an action inside or adjacent to a stronghold prison cell (`PickLock`, `SmashDoor`,
    /// `BribeWarden`, or `PayRansom`).
    pub fn prison_action(&mut self, act: PrisonAction) -> Result<String, String> {
        let (player, _) = embodied_player(self.world_mut())
            .ok_or_else(|| "You have no living body to act with.".to_string())?;
        let ppos = self
            .world()
            .get::<GridPos>(player)
            .copied()
            .ok_or_else(|| "You have nowhere to stand.".to_string())?;

        let seal = self.world().get::<MeridianSeal>(player).cloned();
        let door: Option<(Entity, GridPos, PrisonDoor)> = {
            let world = self.world_mut();
            let mut q = world.query::<(Entity, &StableId, &GridPos, &PrisonDoor)>();
            q.iter(world)
                .filter(|(_, _, pos, _)| pos.chebyshev(ppos) <= 3)
                .min_by_key(|(_, sid, pos, _)| (pos.chebyshev(ppos), **sid))
                .map(|(e, _, pos, d)| (e, *pos, d.clone()))
        };
        let warden_any: Option<(Entity, GridPos, PrisonWarden, bool)> = {
            let world = self.world_mut();
            let mut q = world.query_filtered::<(Entity, &StableId, &GridPos, &PrisonWarden, Has<HostileAi>), Without<Dead>>();
            q.iter(world)
                .filter(|(_, _, pos, _, _)| pos.chebyshev(ppos) <= 8)
                .min_by_key(|(_, sid, pos, _, _)| (pos.chebyshev(ppos), **sid))
                .map(|(e, _, pos, w, hostile)| (e, *pos, w.clone(), hostile))
        };

        let msg = match act {
            PrisonAction::PickLock => {
                let (door_e, door_pos, door_data) =
                    door.ok_or_else(|| "There are no locked cell bars within reach.".to_string())?;
                let stealth = skill_level(self.world(), player, SkillId::BreathStealth) as i32;
                let tinker = skill_level(self.world(), player, SkillId::FurnaceTamer) as i32;
                let soul = self.world().get::<ThreePaths>(player).map_or(0, |p| p.soul_stage as i32);
                let roll = self.world_mut().resource_mut::<SimRng>().range_inclusive(1, 20);
                let total = stealth * 4 + tinker * 3 + soul * 4 + roll;
                if total >= door_data.lock_dc {
                    if let Ok(em) = self.world_mut().get_entity_mut(door_e) {
                        em.despawn();
                    }
                    practice(self.world_mut(), player, SkillId::BreathStealth, 2);
                    format!(
                        "With deft fingers, you slip the spirit-iron lock cleanly (rolled {total} vs DC {}). The cell bars swing open silently!",
                        door_data.lock_dc
                    )
                } else {
                    practice(self.world_mut(), player, SkillId::BreathStealth, 1);
                    if total <= door_data.lock_dc - 5 {
                        flip_nearby_wardens_hostile(self.world_mut(), door_pos, 12);
                        format!(
                            "Your pick snaps with a sharp clang (rolled {total} vs DC {})! The jailer hears the noise and charges!",
                            door_data.lock_dc
                        )
                    } else {
                        format!(
                            "You probe the spirit-iron tumblers without popping the lock (rolled {total} vs DC {}).",
                            door_data.lock_dc
                        )
                    }
                }
            }
            PrisonAction::SmashDoor => {
                let (door_e, door_pos, _) =
                    door.ok_or_else(|| "There are no cell bars within reach to smash.".to_string())?;
                let body_stage = self.world().get::<ThreePaths>(player).map_or(0, |p| p.body_stage as i32);
                let iron_fist = skill_level(self.world(), player, SkillId::IronFist) as i32;
                let heavy_impact = skill_level(self.world(), player, SkillId::HeavyImpact) as i32;
                let dmg = 4 + body_stage * 4 + iron_fist * 2 + heavy_impact * 2;
                let rem_hp = {
                    let mut d = self.world_mut().get_mut::<PrisonDoor>(door_e).expect("door exists");
                    d.hp -= dmg;
                    d.hp
                };
                practice(self.world_mut(), player, SkillId::IronFist, 1);
                practice(self.world_mut(), player, SkillId::HeavyImpact, 1);
                flip_nearby_wardens_hostile(self.world_mut(), door_pos, 12);
                if rem_hp <= 0 {
                    if let Ok(em) = self.world_mut().get_entity_mut(door_e) {
                        em.despawn();
                    }
                    format!("You shatter the spirit-iron bars for {dmg} damage! The jailer rushes to cut you down!")
                } else {
                    format!("You hammer the spirit-iron bars for {dmg} damage ({rem_hp} HP left)! The jailer turns hostile!")
                }
            }
            PrisonAction::BribeWarden => {
                let Some((warden_e, _wpos, warden_data, is_hostile)) = warden_any else {
                    return Err("No jailer is within earshot to bribe.".to_string());
                };
                if is_hostile {
                    return Err("The jailer is already hostile and refuses your coin!".to_string());
                }
                let cost = (warden_data.ransom_copper * 40 / 100).max(1);
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.pay_copper_value(cost));
                if !paid {
                    return Err(format!("You need {cost} copper worth of coin or stones to bribe the jailer."));
                }
                if let Some(mut ww) = self.world_mut().get_mut::<Wallet>(warden_e) {
                    ww.receive_copper_value(cost);
                }
                if let Some((door_e, _, _)) = door
                    && let Ok(em) = self.world_mut().get_entity_mut(door_e)
                {
                    em.despawn();
                }
                let chest_pos = seal.as_ref().map_or(warden_data.chest_pos, |s| s.chest_pos);
                let world = self.world_mut();
                clear_seal_and_restore_qi(world, player);
                let recovered = collect_chest_items(world, player, chest_pos);
                if recovered > 0 {
                    format!(
                        "You slip {cost} copper through the bars. The jailer unlocks the cell, pulls the sealing needles, and tosses your {recovered} piece(s) of gear back to you."
                    )
                } else {
                    format!(
                        "You slip {cost} copper through the bars. The jailer unlocks the cell and pulls the meridian-sealing needles."
                    )
                }
            }
            PrisonAction::PayRansom => {
                if door.is_none() && seal.is_none() && warden_any.as_ref().is_none_or(|(_, _, _, h)| *h) {
                    return Err("You are not currently held captive here.".to_string());
                }
                let (ransom_copper, chest_pos, faction) = if let Some((_, _, w, _)) = &warden_any {
                    (w.ransom_copper, seal.as_ref().map_or(w.chest_pos, |s| s.chest_pos), w.faction.clone())
                } else if let Some(s) = &seal {
                    (s.ransom_copper, s.chest_pos, s.faction.clone())
                } else if let Some((_, _, d)) = &door {
                    (d.ransom_copper, d_fallback_chest_pos(ppos), d.faction.clone())
                } else {
                    unreachable!("checked above");
                };
                let cost = ransom_copper.max(1);
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.pay_copper_value(cost));
                if !paid {
                    return Err(format!("You need {cost} copper worth of coin or stones to pay the ransom."));
                }
                if let Some((door_e, _, _)) = door
                    && let Ok(em) = self.world_mut().get_entity_mut(door_e)
                {
                    em.despawn();
                }
                let exit = {
                    let map = self.tile_map();
                    stronghold_exit_cell(map, ppos, None)
                };
                let spot = self.nearest_free_cell_except(exit, &[player]).unwrap_or(exit);
                {
                    let world = self.world_mut();
                    clear_seal_and_restore_qi(world, player);
                    let _ = collect_chest_items(world, player, chest_pos);
                    calm_nearby_wardens(world, ppos, 12);
                    add_reputation(world, &faction, 5);
                    if let Ok(mut em) = world.get_entity_mut(player) {
                        em.insert((spot, AutoTravel(None), Intent(None)));
                    }
                }
                format!(
                    "You pay the {cost}-copper ransom. The jailers draw out the meridian needles, return your gear, and escort you to the stronghold exit."
                )
            }
        };

        push_log(self.world_mut(), msg.clone());
        self.push_replay(ReplayCommand::PrisonAction(act));
        self.world_mut().resource_mut::<PlayerCommands>().0.push_back(Action::Wait);
        self.advance_until_input();
        self.refresh_vision();
        Ok(msg)
    }

}

pub fn estimate_ransom_copper(world: &World, target: Entity) -> u64 {
    let reg = world.resource::<ContentRegistry>();
    let realm_order = world
        .get::<Cultivation>(target)
        .and_then(|c| reg.realms.get(&c.realm).map(|r| r.order as u64))
        .unwrap_or(0);
    let nem_bonus = world
        .get::<NemesisMark>(target)
        .and_then(|m| world.get_resource::<NemesisBoard>().and_then(|b| b.get(m.0)))
        .map_or(0u64, |r| r.rank as u64 * 60 + r.level as u64 * 15);
    80 + realm_order * 60 + nem_bonus
}

pub fn estimate_indoctrinate_chance(
    world: &World,
    player: Entity,
    target: Entity,
    interrogations: u8,
) -> u32 {
    let reg = world.resource::<ContentRegistry>();
    let realm_order = |e: Entity| -> i32 {
        world
            .get::<Cultivation>(e)
            .and_then(|c| reg.realms.get(&c.realm).map(|r| r.order as i32))
            .unwrap_or(0)
    };
    let realm_diff = realm_order(player) - realm_order(target);
    let tongue = skill_level(world, player, SkillId::SilverTongue) as i32;
    (45 + realm_diff * 12 + tongue * 5 + interrogations as i32 * 12).clamp(5, 95) as u32
}

impl Simulation {
    /// Shackle an adjacent weakened person (`hp * 4 <= max`) using `meridian_sealing_chains`,
    /// a deployed `SealingCage` formation, or a sect `GuardPost`.
    pub fn shackle_captive(&mut self, target: Entity) -> Result<String, String> {
        let (player, player_sid) = embodied_player(self.world_mut())
            .ok_or_else(|| "No embodied cultivator.".to_string())?;
        if target == player {
            return Err("You cannot shackle yourself.".to_string());
        }
        if self.world().get_entity(target).is_err() || self.world().get::<Dead>(target).is_some() {
            return Err("There is no living captive there.".to_string());
        }
        if self.world().get::<CagedCaptive>(target).is_some() {
            return Err("They are already bound in meridian-sealing chains.".to_string());
        }
        if self.world().get::<RealmGuardian>(target).is_some() {
            return Err("A Realm Guardian cannot be bound in mortal shackles.".to_string());
        }
        if self.world().get::<Persona>(target).is_none() {
            return Err("Only intelligent people can be taken captive.".to_string());
        }

        let ppos = self.world().get::<GridPos>(player).copied().ok_or("Nowhere to stand.")?;
        let tpos = self.world().get::<GridPos>(target).copied().ok_or("Target has no position.")?;
        if ppos.chebyshev(tpos) > 1 {
            return Err("Stand beside them to clamp the meridian-sealing chains.".to_string());
        }
        let weakened = self.world().get::<Health>(target).is_some_and(|h| h.current * 4 <= h.max);
        if !weakened {
            return Err("Weaken them below a quarter of their health before shackling them!".to_string());
        }

        let in_sealing_cage = {
            let world = self.world_mut();
            let reg = world.resource::<ContentRegistry>().clone();
            let mut q = world.query::<(&GridPos, &PlacedFormation)>();
            q.iter(world).any(|(fpos, pf)| {
                reg.formations
                    .get(&pf.def_id)
                    .is_some_and(|def| def.kind == FormationKind::SealingCage && tpos.chebyshev(*fpos) <= def.radius)
            })
        };
        let in_guard_post = self
            .world()
            .resource::<SettlementJobBoard>()
            .facilities
            .iter()
            .any(|(fp, k)| *k == FacilityKind::GuardPost && tpos.chebyshev(*fp) <= 2);

        let chain_item = if !in_sealing_cage && !in_guard_post {
            let item = self.world().get::<Inventory>(player).and_then(|inv| {
                inv.items
                    .iter()
                    .copied()
                    .find(|&it| self.world().get::<ItemKind>(it).is_some_and(|k| k.0 == "meridian_sealing_chains"))
            });
            if item.is_none() {
                return Err("You need spirit-iron meridian chains (or a Sealing Cage / Sect Guard Post) to shackle them.".to_string());
            }
            item
        } else {
            None
        };

        if let Some(item) = chain_item {
            if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                && let Some(idx) = inv.items.iter().position(|&e| e == item)
            {
                inv.items.remove(idx);
            }
            if let Ok(em) = self.world_mut().get_entity_mut(item) {
                em.despawn();
            }
        }

        let target_sid = self.world().get::<StableId>(target).map_or(0, |s| s.0);
        let orig_faction = self
            .world()
            .get::<Faction>(target)
            .map(|f| f.0.clone())
            .unwrap_or_else(|| "jianghu".to_string());
        let tname = capitalize(&label(self.world(), target).0);
        let nemesis_id = self.world().get::<NemesisMark>(target).map(|m| m.0);

        {
            let world = self.world_mut();
            if let Ok(mut em) = world.get_entity_mut(target) {
                em.remove::<(HostileAi, NeutralAi, Companion, ColonistAi, Meditating)>();
                em.insert((
                    CagedCaptive {
                        captor_id: player_sid,
                        orig_faction,
                        interrogations: 0,
                    },
                    Intent(None),
                    AutoTravel(None),
                ));
            }
            if let Some(mut qi) = world.get_mut::<Qi>(target) {
                qi.current = 0;
            }
            if let Some(nid) = nemesis_id
                && let Some(rec) = world.resource_mut::<NemesisBoard>().get_mut(nid)
            {
                rec.status = NemesisStatus::Captured;
            }
        }

        let msg = format!("You clamp spirit-iron chains onto {tname}, sealing their meridians!");
        push_log(self.world_mut(), msg.clone());
        if self.active_duel_active() {
            crate::duels::breach_honor_duel(self.world_mut(), "shackling an opponent during an honor duel");
        }
        self.push_replay(ReplayCommand::ShackleCaptive { target: target_sid });
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_CAPTIVE_ACTION);
        self.refresh_vision();
        Ok(msg)
    }

    /// Deal with an adjacent `CagedCaptive` (`Ransom`, `Interrogate`, or `Indoctrinate`).
    pub fn captive_action(&mut self, target: Entity, act: CaptiveAction) -> Result<String, String> {
        let (player, player_sid) = embodied_player(self.world_mut())
            .ok_or_else(|| "No embodied cultivator.".to_string())?;
        if self.world().get_entity(target).is_err() || self.world().get::<Dead>(target).is_some() {
            return Err("That captive is no longer alive.".to_string());
        }
        let captive = self
            .world()
            .get::<CagedCaptive>(target)
            .cloned()
            .ok_or_else(|| "They are not a shackled captive.".to_string())?;
        let ppos = self.world().get::<GridPos>(player).copied().ok_or("Nowhere to stand.")?;
        let tpos = self.world().get::<GridPos>(target).copied().ok_or("Target has no position.")?;
        if ppos.chebyshev(tpos) > 1 {
            return Err("Stand beside your captive first.".to_string());
        }

        let target_sid = self.world().get::<StableId>(target).map_or(0, |s| s.0);
        let tname = capitalize(&label(self.world(), target).0);
        let nemesis_id = self.world().get::<NemesisMark>(target).map(|m| m.0);

        let msg = match act {
            CaptiveAction::Ransom => {
                let ransom_copper = estimate_ransom_copper(self.world(), target);

                {
                    let world = self.world_mut();
                    if let Some(mut w) = world.get_mut::<Wallet>(player) {
                        w.receive_copper_value(ransom_copper);
                    }
                    let deduct = ((ransom_copper / 10) as i32).max(5);
                    if let Some(fac) = world.resource_mut::<WorldState>().factions.get_mut(&captive.orig_faction) {
                        fac.wealth = (fac.wealth - deduct).max(0);
                    }
                    if has_memory(world, target) {
                        remember(world, target, player, "ransomed me back to my faction", -15, true);
                    }
                    add_reputation(world, &captive.orig_faction, 5);
                    if let Some(nid) = nemesis_id
                        && let Some(rec) = world.resource_mut::<NemesisBoard>().get_mut(nid)
                    {
                        rec.status = NemesisStatus::Active;
                        rec.grudge = (rec.grudge + 10).min(100);
                    }
                    crate::nemesis::withdraw_entity(world, target);
                }
                format!(
                    "Envoys deliver {ransom_copper} copper worth of coin to buy {tname}'s freedom. They slip away nursing a deeper grudge."
                )
            }
            CaptiveAction::Interrogate => {
                {
                    let world = self.world_mut();
                    if let Some(mut c) = world.get_mut::<CagedCaptive>(target) {
                        c.interrogations = c.interrogations.saturating_add(1);
                    }
                    practice(world, player, SkillId::SilverTongue, 2);
                    reveal_to_player(world, target, KNOW_ALL);
                    crate::nemesis::reveal_all(world, target);
                    if has_memory(world, target) {
                        remember(world, target, player, "interrogated me in chains", -15, true);
                    }
                }
                let mut intel = Vec::new();
                {
                    let mut board = self.world_mut().resource_mut::<NemesisBoard>();
                    let mut ids: Vec<u64> = board
                        .records
                        .iter()
                        .filter(|r| {
                            r.is_active()
                                && r.faction == captive.orig_faction
                                && Some(r.id) != nemesis_id
                                && (r.revealed as usize) < r.traits.len()
                        })
                        .map(|r| r.id)
                        .collect();
                    ids.sort();
                    for id in ids.into_iter().take(2) {
                        if let Some(r) = board.get_mut(id) {
                            let idx = r.revealed as usize;
                            if let Some(tr) = r.traits.get(idx).copied() {
                                r.revealed += 1;
                                intel.push(format!("{}, {}", r.title(), tr.label()));
                            }
                        }
                    }
                }
                if intel.is_empty() {
                    format!("You interrogate {tname}, laying bare every secret of their meridians and arts.")
                } else {
                    format!(
                        "You interrogate {tname}, uncovering all their secrets and extracting intelligence on: {}.",
                        intel.join("; ")
                    )
                }
            }
            CaptiveAction::Indoctrinate => {
                let chance = estimate_indoctrinate_chance(
                    self.world(),
                    player,
                    target,
                    captive.interrogations,
                );
                let success = self.world_mut().resource_mut::<SimRng>().chance(chance);
                if success {
                    let player_faction = self
                        .world()
                        .get::<Faction>(player)
                        .map(|f| f.0.clone())
                        .unwrap_or_else(|| "jianghu".to_string());
                    let world = self.world_mut();
                    practice(world, player, SkillId::SilverTongue, 2);
                    if let Ok(mut em) = world.get_entity_mut(target) {
                        em.remove::<(CagedCaptive, HostileAi, NeutralAi)>();
                        em.insert((Faction(player_faction), Companion { leader: player_sid }));
                    }
                    if has_memory(world, target) {
                        remember(world, target, player, "converted me to their Dao", 40, false);
                    }
                    if let Some(nid) = nemesis_id
                        && let Some(rec) = world.resource_mut::<NemesisBoard>().get_mut(nid)
                    {
                        rec.status = NemesisStatus::Turned;
                        rec.grudge = 0;
                    }
                    format!("With patient persuasion ({chance}%), {tname} casts off their old allegiance and swears loyalty to you!")
                } else {
                    let world = self.world_mut();
                    practice(world, player, SkillId::SilverTongue, 1);
                    if has_memory(world, target) {
                        remember(world, target, player, "tried to break my allegiance", -10, true);
                    }
                    format!("{tname} spits defiantly and resists your persuasion ({chance}% chance).")
                }
            }
            CaptiveAction::ReleaseMercy => {
                let world = self.world_mut();
                if let Ok(mut em) = world.get_entity_mut(target) {
                    em.remove::<CagedCaptive>();
                    em.insert(NeutralAi);
                }
                add_reputation(world, &captive.orig_faction, 10);
                if let Some(mut c) = world.get_mut::<Cultivation>(player) {
                    c.karma += 5;
                }
                if has_memory(world, target) {
                    remember(world, target, player, "released me from chains with mercy", 20, false);
                }
                if let Some(nid) = nemesis_id
                    && let Some(rec) = world.resource_mut::<NemesisBoard>().get_mut(nid)
                {
                    rec.status = NemesisStatus::Reconciled;
                    rec.grudge = rec.grudge.saturating_sub(35);
                }
                format!("You unclamp {tname}'s meridian chains and release them in mercy (+10 faction rep, +5 Karma).")
            }
        };

        push_log(self.world_mut(), msg.clone());
        self.push_replay(ReplayCommand::CaptiveAction { target: target_sid, act });
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_CAPTIVE_ACTION);
        self.refresh_vision();
        Ok(msg)
    }

    pub fn shackle_captive_by_sid(&mut self, target_sid: u64) -> Result<String, String> {
        let target = self
            .entity_by_id(StableId(target_sid))
            .ok_or_else(|| "Target is no longer present.".to_string())?;
        self.shackle_captive(target)
    }

    pub fn captive_action_by_sid(&mut self, target_sid: u64, act: CaptiveAction) -> Result<String, String> {
        let target = self
            .entity_by_id(StableId(target_sid))
            .ok_or_else(|| "Captive is no longer present.".to_string())?;
        self.captive_action(target, act)
    }
}

fn d_fallback_chest_pos(ppos: GridPos) -> GridPos {
    GridPos::new(ppos.x, ppos.y.saturating_sub(2))
}
