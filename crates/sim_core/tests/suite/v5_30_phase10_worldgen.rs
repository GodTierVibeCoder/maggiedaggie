//! Phase 10 (`v0.5.30`): Unique World & Tile Generation Overhaul tests.
//! - 8 new terrain tiles (ASCII round-trip, walkability, sight blocking, save/load round-trip)
//! - Overworld-terrain-driven organic wilderness + road/river neighbor alignment + determinism
//! - 4 town topologies & 5 doctrine-driven sect architectures (distinct tiles, connectivity, open borders)

use sim_core::content::{MapParams, MapStyle};
use sim_core::mapgen::{
    SectArchetype, TownTopology, WildernessNeighbors, apply_town_topology_for_test,
    sect_layout_for_archetype, wilderness_for_terrain,
};
use sim_core::rng::{SimRng, streams};
use sim_core::worldgen::{ClimateProvince, OverworldTerrain};
use sim_core::{ContentRegistry, GridPos, SaveGame, Simulation, Tile, TileMap};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn count_tile(map: &TileMap, target: Tile) -> usize {
    map.iter().filter(|(_, t)| *t == target).count()
}

fn assert_cardinal_borders_open(map: &TileMap, label: &str) {
    let (w, h) = (map.width(), map.height());
    for head in [
        GridPos::new(0, h / 2),
        GridPos::new(w - 1, h / 2),
        GridPos::new(w / 2, 0),
        GridPos::new(w / 2, h - 1),
    ] {
        assert!(map.is_walkable(head), "{label}: border {head:?} must be open");
    }
}

#[test]
fn phase10_eight_new_tiles_roundtrip_ascii_flags_and_save_load() {
    let cases = [
        (Tile::BambooGrove, 'T', false, true, false),
        (Tile::TallGrass, 'g', true, false, true),
        (Tile::SpiritPaddy, 'p', true, false, true),
        (Tile::LotusPond, 'L', false, false, false),
        (Tile::CliffEdge, '^', false, false, false),
        (Tile::DirtTrail, 'd', true, false, true),
        (Tile::TimberFence, 'f', false, false, false),
        (Tile::StoneSteps, 's', true, false, true),
    ];
    for (tile, ch, walkable, blocks_sight, floor_like) in cases {
        assert_eq!(tile.ascii_char(), ch);
        assert_eq!(Tile::from_ascii_char(ch), tile);
        assert_eq!(tile.is_walkable(), walkable, "{tile:?} walkability");
        assert_eq!(tile.blocks_sight(), blocks_sight, "{tile:?} blocks_sight");
        assert_eq!(tile.is_floor_like(), floor_like, "{tile:?} floor_like");
        assert!(!tile.is_water(), "{tile:?} must not trigger swimming sweep");
    }

    let map = TileMap::from_ascii(&[
        "###########",
        "#TgpL^dfs.#",
        "#.........#",
        "###########",
    ]);
    let mut sim = Simulation::with_map(content(), 1010, "weeping_jade_caverns", map).unwrap();
    sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    let json = sim.save().to_json();
    let loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    for (x, (tile, _, _, _, _)) in cases.iter().enumerate() {
        assert_eq!(loaded.tile_map().get(GridPos::new(1 + x as i32, 1)), *tile);
    }
}

#[test]
fn phase10_wilderness_is_terrain_driven_neighbor_aligned_and_deterministic() {
    let p = MapParams { width: 104, height: 68, max_rooms: 12, room_min_size: 4, room_max_size: 8, style: MapStyle::RoomsAndCorridors };
    let nb = WildernessNeighbors {
        road_n: true,
        road_s: true,
        road_e: false,
        road_w: false,
        river_n: false,
        river_s: false,
        river_e: true,
        river_w: true,
    };

    let b1 = wilderness_for_terrain(&p, OverworldTerrain::BambooForest, ClimateProvince::CentralJadePlains, nb, &mut SimRng::derive(555, streams::MAPGEN));
    let b2 = wilderness_for_terrain(&p, OverworldTerrain::BambooForest, ClimateProvince::CentralJadePlains, nb, &mut SimRng::derive(555, streams::MAPGEN));
    assert_eq!(b1.map.to_ascii(), b2.map.to_ascii(), "wilderness_for_terrain must be deterministic");
    assert!(count_tile(&b1.map, Tile::BambooGrove) > 40, "bamboo forest must feature BambooGrove thickets");
    assert!(count_tile(&b1.map, Tile::SwiftRiver) > 40, "east-west river neighbor must spawn SwiftRiver");
    assert!(count_tile(&b1.map, Tile::Bridge) > 0, "road crossing river must place Bridge");
    assert_eq!(b1.map.get(GridPos::new(52, 0)), Tile::PavedRoad, "north road edge must align PavedRoad");
    assert_cardinal_borders_open(&b1.map, "BambooForest");

    let marsh = wilderness_for_terrain(&p, OverworldTerrain::SpiritMarsh, ClimateProvince::SouthernMiasmaRainforest, WildernessNeighbors::default(), &mut SimRng::derive(556, streams::MAPGEN));
    assert!(count_tile(&marsh.map, Tile::LotusPond) > 10 || count_tile(&marsh.map, Tile::CanalWater) > 10);
    assert_cardinal_borders_open(&marsh.map, "SpiritMarsh");

    let peaks = wilderness_for_terrain(&p, OverworldTerrain::HighPeaks, ClimateProvince::NorthernFrozenPeaks, WildernessNeighbors::default(), &mut SimRng::derive(557, streams::MAPGEN));
    assert!(count_tile(&peaks.map, Tile::CliffEdge) > 30, "HighPeaks must feature CliffEdge ridges");
    assert_cardinal_borders_open(&peaks.map, "HighPeaks");

    let valley = wilderness_for_terrain(&p, OverworldTerrain::SpiritValley, ClimateProvince::CentralJadePlains, WildernessNeighbors::default(), &mut SimRng::derive(558, streams::MAPGEN));
    assert!(count_tile(&valley.map, Tile::SpiritPaddy) > 10, "SpiritValley must feature SpiritPaddy plots");
    assert_cardinal_borders_open(&valley.map, "SpiritValley");
}

#[test]
fn phase10_town_topologies_and_sect_archetypes_are_distinct_and_connected() {
    let tp = MapParams { width: 112, height: 74, max_rooms: 14, room_min_size: 4, room_max_size: 7, style: MapStyle::Market };
    for topo in TownTopology::ALL {
        let g = apply_town_topology_for_test(&tp, ClimateProvince::CentralJadePlains, MapStyle::Market, topo, &mut SimRng::derive(777, streams::MAPGEN));
        assert_cardinal_borders_open(&g.map, &format!("{topo:?}"));
        let root = g.rooms[0].center();
        for room in &g.rooms {
            assert!(g.map.find_path(root, room.center(), |_| false).is_some(), "{topo:?}: unreachable room {room:?}");
        }
        match topo {
            TownTopology::RiverBendCanal => assert!(count_tile(&g.map, Tile::CanalWater) > 0),
            TownTopology::RingPlazaMarket => assert!(count_tile(&g.map, Tile::DirtTrail) > 0),
            TownTopology::TerracedHillside => {
                assert!(count_tile(&g.map, Tile::StoneSteps) > 0);
                assert!(count_tile(&g.map, Tile::SpiritPaddy) > 0);
                assert_eq!(count_tile(&g.map, Tile::CliffEdge), 0, "terraced village must not spawn sheer mountain chasms");
            }
            TownTopology::CrookedPostRoad => assert!(count_tile(&g.map, Tile::DirtTrail) > 0),
        }
    }

    let sp = MapParams { width: 128, height: 84, max_rooms: 16, room_min_size: 5, room_max_size: 8, style: MapStyle::Sect };
    for arch in SectArchetype::ALL {
        let g = sect_layout_for_archetype(&sp, 3, arch, &mut SimRng::derive(888, streams::MAPGEN));
        assert_cardinal_borders_open(&g.map, &format!("{arch:?}"));
        let root = g.rooms[0].center();
        for room in &g.rooms {
            assert!(g.map.find_path(root, room.center(), |_| false).is_some(), "{arch:?}: unreachable room {room:?}");
        }
        match arch {
            SectArchetype::CloudPeakSword => {
                assert!(count_tile(&g.map, Tile::CliffEdge) > 20);
                assert!(count_tile(&g.map, Tile::StoneSteps) > 0);
            }
            SectArchetype::MonasticCloister => {
                assert!(count_tile(&g.map, Tile::LotusPond) > 4);
                assert!(count_tile(&g.map, Tile::BambooGrove) > 10);
            }
            SectArchetype::AlchemyHerbValley => assert!(count_tile(&g.map, Tile::SpiritPaddy) > 20),
            SectArchetype::BanditCragFortress => assert!(count_tile(&g.map, Tile::TimberFence) > 20),
            SectArchetype::ImmortalCelestialIsle => {
                assert!(count_tile(&g.map, Tile::CliffEdge) > 40);
                assert!(count_tile(&g.map, Tile::Bridge) > 4);
            }
        }
    }
}

#[test]
fn phase10_settlements_keep_houses_dry_and_avoid_diagonal_grass_or_stub_fences() {
    let tp = MapParams {
        width: 112,
        height: 74,
        max_rooms: 14,
        room_min_size: 4,
        room_max_size: 7,
        style: MapStyle::Market,
    };
    for prov in ClimateProvince::ALL {
        for topo in TownTopology::ALL {
            let label = format!("{prov:?}/{topo:?}");
            let g = apply_town_topology_for_test(
                &tp,
                prov,
                MapStyle::Market,
                topo,
                &mut SimRng::derive(2026 + prov as u64 * 17 + topo as u64, streams::MAPGEN),
            );
            let (w, h) = (g.map.width(), g.map.height());
            assert_eq!(count_tile(&g.map, Tile::CliffEdge), 0, "{label}: villages/towns must not spawn CliffEdge");
            assert_cardinal_borders_open(&g.map, &label);
            assert!(g.rooms.len() >= 5, "{label}: expected >= 5 rooms, got {}", g.rooms.len());

            // 1. Connectivity from central square to every room.
            let root = g.rooms[0].center();
            for room in &g.rooms {
                assert!(
                    g.map.find_path(root, room.center(), |_| false).is_some(),
                    "{label}: unreachable room {room:?}"
                );
            }

            // 2. Every building (except Square & CaveMouth) has zero water within 2 tiles of its interior.
            for &(r, role) in &g.buildings {
                if matches!(role, sim_core::mapgen::BuildingRole::Square | sim_core::mapgen::BuildingRole::CaveMouth) {
                    continue;
                }
                for y in (r.y - 2).max(0)..=(r.y + r.h + 1).min(h - 1) {
                    for x in (r.x - 2).max(0)..=(r.x + r.w + 1).min(w - 1) {
                        let t = g.map.get(GridPos::new(x, y));
                        assert!(
                            !t.is_water() && t != Tile::HotSpring,
                            "{label}: building {role:?} {r:?} too close to water {t:?} at ({x}, {y})"
                        );
                    }
                }
            }

            // 3. Every doorway is walkable, dry, and opens onto at least one walkable dry orthogonal neighbor.
            for &door in &g.doors {
                let dt = g.map.get(door);
                assert!(g.map.is_walkable(door) && !dt.is_water(), "{label}: blocked/wet doorway at {door:?} ({dt:?})");
                let dry_adj = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| {
                    let np = GridPos::new(door.x + dx, door.y + dy);
                    g.map.in_bounds(np) && g.map.is_walkable(np) && !g.map.get(np).is_water()
                });
                assert!(dry_adj, "{label}: doorway {door:?} has no walkable dry neighbor");
            }

            // 4. Zero isolated 1-tile TimberFence stubs.
            for (p, t) in g.map.iter() {
                if t == Tile::TimberFence {
                    let orth = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                        .iter()
                        .filter(|&&(dx, dy)| {
                            let np = GridPos::new(p.x + dx, p.y + dy);
                            g.map.in_bounds(np) && g.map.get(np) == Tile::TimberFence
                        })
                        .count();
                    assert!(orth >= 1, "{label}: isolated 1-tile TimberFence stub at {p:?}");
                }
            }

            // 5. TallGrass forms coherent meadows (>= 75% have an orthogonal TallGrass neighbor).
            let mut grass_total = 0usize;
            let mut grass_linked = 0usize;
            for (p, t) in g.map.iter() {
                if t == Tile::TallGrass {
                    grass_total += 1;
                    let has_adj = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| {
                        let np = GridPos::new(p.x + dx, p.y + dy);
                        g.map.in_bounds(np) && g.map.get(np) == Tile::TallGrass
                    });
                    if has_adj {
                        grass_linked += 1;
                    }
                }
            }
            if grass_total >= 8 {
                assert!(
                    grass_linked * 4 >= grass_total * 3,
                    "{label}: fragmented TallGrass ({grass_linked}/{grass_total} linked)"
                );
            }
        }
    }
}

#[test]
fn phase10_skirmish_uses_terrain_mapgen_and_human_skin_ramps_stay_in_range() {
    use sim_core::WorldConfig;
    use sim_core::overworld_map::{RovingKind, RovingParty, drop_into_skirmish};

    // 1. Human protagonist and villagers emit only skin_ramp_0..=skin_ramp_3 (never non-human 4..=6).
    for seed in [1u64, 42, 77, 101, 2026] {
        let mut sim = Simulation::new(content(), WorldConfig { seed, ..Default::default() }).unwrap();
        let views = sim.entity_views();
        let mut checked = 0usize;
        for v in views {
            if !v.is_creature || v.dead {
                continue;
            }
            for tag in &v.sprite_tags {
                if let Some(rest) = tag.strip_prefix("skin_ramp_") {
                    let idx: usize = rest.parse().expect("numeric skin_ramp index");
                    assert!(idx <= 3, "seed {seed} entity {} emitted out-of-range human {tag}", v.name);
                    checked += 1;
                }
            }
        }
        assert!(checked > 0, "seed {seed}: expected at least one human skin_ramp tag");
    }

    // 2. Dropping into an overworld skirmish on BambooForest / HighPeaks generates terrain-authentic tiles.
    let sim = Simulation::new(content(), WorldConfig { seed: 3030, ..Default::default() }).unwrap();
    let (bamboo_xy, peaks_xy) = {
        let g = &sim.world_state().grid;
        let mut b = None;
        let mut pk = None;
        for y in 2..g.height() - 2 {
            for x in 2..g.width() - 2 {
                match g.get(x, y) {
                    OverworldTerrain::BambooForest if b.is_none() => b = Some((x, y)),
                    OverworldTerrain::HighPeaks if pk.is_none() => pk = Some((x, y)),
                    _ => {}
                }
            }
        }
        (b, pk)
    };
    let party = RovingParty {
        id: 999,
        kind: RovingKind::BanditRaiders,
        name: "Test Raiders".to_string(),
        faction: "black_wind".to_string(),
        x: 0,
        y: 0,
        goal: (0, 0),
        cooldown_until_tick: 0,
    };
    if let Some((bx, by)) = bamboo_xy {
        let mut s = Simulation::new(content(), WorldConfig { seed: 3030, ..Default::default() }).unwrap();
        s.world_mut().resource_mut::<sim_core::world_sim::WorldState>().overworld_pos = Some((bx, by));
        let mut p = party.clone();
        p.x = bx;
        p.y = by;
        drop_into_skirmish(&mut s, &p).unwrap();
        assert!(
            count_tile(s.tile_map(), Tile::BambooGrove) > 30,
            "BambooForest skirmish must generate BambooGrove tiles via wilderness_for_terrain"
        );
    } else if let Some((px, py)) = peaks_xy {
        let mut s = Simulation::new(content(), WorldConfig { seed: 3030, ..Default::default() }).unwrap();
        s.world_mut().resource_mut::<sim_core::world_sim::WorldState>().overworld_pos = Some((px, py));
        let mut p = party.clone();
        p.x = px;
        p.y = py;
        drop_into_skirmish(&mut s, &p).unwrap();
        assert!(
            count_tile(s.tile_map(), Tile::CliffEdge) > 20,
            "HighPeaks skirmish must generate CliffEdge tiles via wilderness_for_terrain"
        );
    } else {
        panic!("seed 3030 world had neither BambooForest nor HighPeaks");
    }
}
