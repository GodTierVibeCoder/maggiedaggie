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
