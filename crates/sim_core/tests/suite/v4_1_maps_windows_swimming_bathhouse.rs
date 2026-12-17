//! V4.1 Tiered Large Maps, Architectural Terrain Tiles, Window LOS,
//! Swimming (River Sweep & Drowning vs Qinggong), and Bathhouse Hot-Spring Buffs.

use sim_core::components::{Cultivation, Health, Qi, SwimState, Techniques, BathhouseBuff};
use sim_core::fov::compute_fov_with;
use sim_core::persona_stats::{PersonaStats, social_visage_profile};
use sim_core::{Action, ContentRegistry, Direction, GridPos, SaveGame, Simulation, Tile, TileMap};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn tiered_map_dimensions_and_tile_ascii_roundtrip_hold() {
    let reg = content();
    assert_eq!((reg.biomes["river_village"].map.width, reg.biomes["river_village"].map.height), (104, 68));
    assert_eq!((reg.biomes["market_town"].map.width, reg.biomes["market_town"].map.height), (128, 84));
    assert_eq!((reg.biomes["azure_cloud_sect"].map.width, reg.biomes["azure_cloud_sect"].map.height), (128, 84));
    assert_eq!((reg.biomes["jade_imperial_capital"].map.width, reg.biomes["jade_imperial_capital"].map.height), (144, 96));
    assert_eq!((reg.biomes["empyrean_palace"].map.width, reg.biomes["empyrean_palace"].map.height), (144, 96));
    assert_eq!((reg.biomes["weeping_jade_caverns"].map.width, reg.biomes["weeping_jade_caverns"].map.height), (112, 74));
    assert_eq!((reg.biomes["mind_sea_arena"].map.width, reg.biomes["mind_sea_arena"].map.height), (36, 26));

    let map = TileMap::from_ascii(&[
        "##########",
        "#:,;=\"~%h#",
        "#>..<....#",
        "##########",
    ]);
    let ascii = map.to_ascii();
    let rt = TileMap::from_ascii(&ascii.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(map, rt);
    assert!(!map.get(GridPos::new(5, 1)).is_walkable(), "window blocks walking");
    assert!(!map.get(GridPos::new(5, 1)).blocks_sight(), "window passes line of sight");
    assert!(map.get(GridPos::new(6, 1)).is_water());
    assert!(map.get(GridPos::new(7, 1)).is_water());
    assert_eq!(map.get(GridPos::new(8, 1)), Tile::HotSpring);
}

#[test]
fn window_passes_line_of_sight_while_closed_door_blocks_fov() {
    let map = TileMap::from_ascii(&[
        "###########",
        "#...\".....#",
        "#...#.....#",
        "#.........#",
        "###########",
    ]);
    // Standing outside at (2, 1), looking through Window at (4, 1) sees inside room (6, 1)!
    let fov_open = compute_fov_with(&map, GridPos::new(2, 1), 8, |_| false);
    assert!(fov_open.contains(GridPos::new(6, 1)), "lattice window lets sight pass into room");

    // Treating doorway (4, 3) as a closed opaque door blocks sight into (6, 3), while window still sees!
    let closed_door = GridPos::new(4, 3);
    let fov_closed = compute_fov_with(&map, GridPos::new(2, 3), 8, |p| p == closed_door);
    assert!(fov_closed.contains(closed_door));
    assert!(!fov_closed.contains(GridPos::new(6, 3)), "closed door hides interior behind it");
}

#[test]
fn dry_preferred_path_uses_bridge_over_river_and_non_qinggong_swimming_hazards_work() {
    // River bisecting map with a single Bridge at y=1.
    let map = TileMap::from_ascii(&[
        "#########",
        "#..~~~..#",
        "#..===..#",
        "#..%%%..#",
        "#..%%%..#",
        "#########",
    ]);
    let dry_path = map
        .find_dry_preferred_path(GridPos::new(1, 3), GridPos::new(7, 3), |_| false)
        .expect("path across bridge");
    assert!(dry_path.iter().all(|p| !map.get(*p).is_water()), "AI/auto-travel should route over the Bridge: {dry_path:?}");

    // Swimming without Qinggong/Foundation loses breath, risks downstream sweep, and can drown!
    let river_map = TileMap::from_ascii(&[
        "#########",
        "#..%%%%.#",
        "#..%%%%.#",
        "#..%%%%.#",
        "#..%%%%.#",
        "#########",
    ]);
    let mut sim = Simulation::with_map(content(), 77, "river_village", river_map).unwrap();
    let p = sim.spawn_creature("wanderer", GridPos::new(2, 1), true).unwrap();
    sim.world_mut().get_mut::<Cultivation>(p).unwrap().realm = "mortal".to_string();
    sim.world_mut().get_mut::<Health>(p).unwrap().current = 9;
    sim.world_mut().get_mut::<Health>(p).unwrap().max = 9;
    sim.advance_until_input();

    // Step east into SwiftRiver!
    sim.submit(Action::Move(Direction::E));
    sim.advance_until_input();
    assert!(sim.world().get::<SwimState>(p).is_some(), "entering river attaches SwimState");

    // Keep treading water until breath runs out and actor drowns.
    for _ in 0..12 {
        sim.submit(Action::Wait);
        let out = sim.advance_until_input();
        if out == sim_core::AdvanceOutcome::PlayerDead {
            break;
        }
    }
    assert!(sim.all_players_dead(), "staying in rapids without breath should drown a mortal");

    // With cloud_step technique, actor skims dry with zero SwimState breath loss!
    let mut skim_sim = Simulation::with_map(
        content(),
        78,
        "river_village",
        TileMap::from_ascii(&["#######", "#.%%%%#", "#######"]),
    ).unwrap();
    let sp = skim_sim.spawn_creature("wanderer", GridPos::new(1, 1), true).unwrap();
    skim_sim.world_mut().get_mut::<Techniques>(sp).unwrap().0.push("cloud_step".to_string());
    skim_sim.advance_until_input();
    skim_sim.submit(Action::Move(Direction::E));
    skim_sim.advance_until_input();
    assert!(skim_sim.world().get::<SwimState>(sp).is_none(), "cloud_step skims over water without breath drain");
}

#[test]
fn hot_spring_grants_bathhouse_buff_bonuses_and_preserves_state_hash() {
    let map = TileMap::from_ascii(&[
        "########",
        "#.h....#",
        "#......#",
        "########",
    ]);
    let mut sim = Simulation::with_map(content(), 99, "river_village", map).unwrap();
    let p = sim.spawn_creature("wanderer", GridPos::new(1, 1), true).unwrap();
    let npc = sim.spawn_creature("villager", GridPos::new(4, 1), false).unwrap();
    sim.world_mut().get_mut::<Cultivation>(p).unwrap().method = Some("azure_cloud_sutra".to_string());
    sim.world_mut().get_mut::<Health>(p).unwrap().current = 12;
    sim.world_mut().entity_mut(p).insert(PersonaStats { beauty: 10, hygiene: 30, ..Default::default() });
    sim.world_mut().get_mut::<Qi>(p).unwrap().current = 10;
    sim.advance_until_input();

    let base_rate = sim_core::cultivation::meditation_progress_rate(sim.world(), p);
    // Step into HotSpring at (2, 1)!
    sim.submit(Action::Move(Direction::E));
    sim.advance_until_input();

    assert!(sim.world().get::<BathhouseBuff>(p).is_some(), "hot spring grants Radiant Spring Glow");
    assert_eq!(sim.world().get::<PersonaStats>(p).unwrap().hygiene, 100);
    assert!(sim.world().get::<Health>(p).unwrap().current >= 15);
    assert!(sim_core::cultivation::meditation_progress_rate(sim.world(), p) > base_rate);
    assert_eq!(social_visage_profile(sim.world(), npc, p).effective_beauty, 22, "+12 beauty buff");

    // Save/load preserves exact SwimState/BathhouseBuff and new Tile variants!
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(sim.state_hash(), loaded.state_hash());
}
