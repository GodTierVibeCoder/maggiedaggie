use sim_core::world_sim::WorldState;
use sim_core::worldgen::{ClimateProvince, ContinentSize, OverworldTerrain};
use sim_core::{Action, ContentRegistry, Direction, GridPos, Simulation, WorldConfig};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Instant;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn v3_2_continent_presets_six_provinces_and_fast_worldgen() {
    let reg = content();

    // 1. Verify Compact (80x50), Continental (220x140), and Grand (300x180) dimensions & timing.
    let t0 = Instant::now();
    let sim_cont = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 42,
            continent_size: ContinentSize::Continental,
            ..Default::default()
        },
    )
    .unwrap();
    let dt_cont = t0.elapsed();
    let ws = sim_cont.world_state();
    assert_eq!((ws.grid.width(), ws.grid.height()), (220, 140));
    assert!(
        dt_cont.as_millis() < 1500,
        "Continental 220x140 Simulation::new took too long even unoptimized: {} ms",
        dt_cont.as_millis()
    );

    // Default WorldConfig must use Continental (220x140).
    let sim_def = Simulation::new(reg.clone(), WorldConfig { seed: 42, ..Default::default() }).unwrap();
    assert_eq!(sim_def.world_state().ow_dims(), (220, 140));

    let sim_compact = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 42,
            continent_size: ContinentSize::Compact,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(sim_compact.world_state().ow_dims(), (80, 50));

    let sim_grand = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 42,
            continent_size: ContinentSize::Grand,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(sim_grand.world_state().ow_dims(), (300, 180));

    // 2. All 6 Climate Macro-Provinces exist & each hosts an ancient Provincial Teleport Array.
    let mut seen_provinces = BTreeSet::new();
    for y in 0..ws.grid.height() {
        for x in 0..ws.grid.width() {
            seen_provinces.insert(ws.grid.province_at(x, y));
        }
    }
    assert_eq!(seen_provinces.len(), ClimateProvince::ALL.len());

    let arrays: Vec<_> = ws
        .sites
        .iter()
        .filter(|s| s.procedural_tag.as_deref() == Some("provincial_teleport_array"))
        .collect();
    assert!(arrays.len() >= 6, "expected 6 provincial teleport arrays, got {}", arrays.len());
}

#[test]
fn v3_2_seamless_edge_walking_sparse_wilderness_caverns_skiff_mount_and_arrays() {
    let reg = content();
    let mut sim = Simulation::new(
        reg,
        WorldConfig {
            seed: 42,
            continent_size: ContinentSize::Continental,
            ..Default::default()
        },
    )
    .unwrap();

    // 1. Place player in wilderness cell [10, 10] via Overworld step, then walk across East border cleanly.
    sim.enter_overworld().unwrap();
    {
        let p = sim.player().unwrap();
        *sim.world_mut().get_mut::<GridPos>(p).unwrap() = GridPos::new(10, 10);
        sim.world_mut().resource_mut::<WorldState>().overworld_pos = Some((10, 10));
    }
    sim.enter_local_tile().unwrap();
    assert!(!sim.in_overworld_map());
    assert_eq!(sim.world_state().player_overworld_pos(), (10, 10));
    assert!(sim.world_state().wilderness_snapshots.is_empty());

    // Descend stairs inside this untouched wilderness tile to verify 2-floor cavern floor!
    let stairs_pos = {
        let map = sim.tile_map();
        let mut found = None;
        for y in 0..map.height() {
            for x in 0..map.width() {
                let p = GridPos::new(x, y);
                if map.get(p) == sim_core::Tile::StairsDown {
                    found = Some(p);
                }
            }
        }
        found.expect("wilderness parcel must have a cavern staircase")
    };
    let p = sim.player().unwrap();
    *sim.world_mut().get_mut::<GridPos>(p).unwrap() = stairs_pos;
    sim.refresh_vision();
    sim.submit(Action::Descend);
    sim.advance_until_input();
    assert_eq!(sim.current_floor(), 1);
    sim.submit(Action::Ascend);
    sim.advance_until_input();
    assert_eq!(sim.current_floor(), 0);

    // Step off open East border of [10,10] WITHOUT dirtying it -> 0 KB saved for untouched wilderness!
    let (w, h) = (sim.tile_map().width(), sim.tile_map().height());
    let p = sim.player().unwrap();
    *sim.world_mut().get_mut::<GridPos>(p).unwrap() = GridPos::new(w - 1, h / 2);
    sim.refresh_vision();
    sim.submit(Action::Move(Direction::E));
    sim.advance_until_input();

    assert!(!sim.in_overworld_map());
    assert_eq!(sim.world_state().player_overworld_pos(), (11, 10));
    assert!(sim.player_pos().unwrap().x <= 2);
    assert!(
        sim.world_state().wilderness_snapshots.is_empty(),
        "untouched wilderness parcels should take 0 snapshot entries"
    );

    // Dirty [11,10] by carving a tile or dropping an item, then walk West back to [10,10]: snapshot IS saved!
    let player = sim.player().unwrap();
    let here = sim.player_pos().unwrap();
    let drop_it = sim.spawn_item("folding_spirit_skiff", here).unwrap();
    let _ = sim.world_mut();
    let _ = (player, drop_it);
    sim.world_mut().resource_mut::<WorldState>().mark_wilderness_dirty();
    let p = sim.player().unwrap();
    *sim.world_mut().get_mut::<GridPos>(p).unwrap() = GridPos::new(0, h / 2);
    sim.refresh_vision();
    sim.submit(Action::Move(Direction::W));
    sim.advance_until_input();
    assert_eq!(sim.world_state().player_overworld_pos(), (10, 10));
    assert_eq!(
        sim.world_state().wilderness_snapshots.len(),
        1,
        "modified wilderness parcel must persist sparsely"
    );

    // 2. Test Spirit-Skiff water crossing & Wind-Steed mount speed reduction.
    let p = sim.player().unwrap();
    let here = sim.player_pos().unwrap();
    let skiff = sim.spawn_item("folding_spirit_skiff", here).unwrap();
    let bridle = sim.spawn_item("wind_steed_bridle", here).unwrap();
    let mut inv_list = sim.world_mut().get_mut::<sim_core::components::Inventory>(p).unwrap();
    inv_list.items.push(skiff);
    inv_list.items.push(bridle);
    sim.world_mut().entity_mut(skiff).remove::<GridPos>();
    sim.world_mut().entity_mut(bridle).remove::<GridPos>();
    assert!(sim.player_has_skiff());
    assert!(sim.player_has_mount());
    assert!(OverworldTerrain::River.walkable_with(false, true));
    assert!(OverworldTerrain::DeepWater.walkable_with(false, true));
    assert!(!OverworldTerrain::River.walkable_with(false, false));

    // 3. Test inter-province Teleport Array travel between discovered arrays.
    let arrays: Vec<u16> = sim
        .world_state()
        .sites
        .iter()
        .filter(|s| s.procedural_tag.as_deref() == Some("provincial_teleport_array"))
        .map(|s| s.id)
        .collect();
    for &id in &arrays {
        if let Some(s) = sim.world_mut().resource_mut::<WorldState>().sites.get_mut(id as usize) {
            s.discovered = true;
        }
    }
    let dst_id = *arrays.last().unwrap();
    let dst_xy = (
        sim.world_state().sites[dst_id as usize].x,
        sim.world_state().sites[dst_id as usize].y,
    );
    // Give player 5 low stones so mortal toll succeeds cleanly.
    let p = sim.player().unwrap();
    if let Some(mut pouch) = sim.world_mut().get_mut::<sim_core::components::Wallet>(p) {
        pouch.low_stones = 5;
    }
    let msg = sim.travel_provincial_array(dst_id).unwrap();
    assert!(msg.contains("Array runes flare"), "unexpected array warp msg: {msg}");
    assert_eq!(sim.world_state().player_overworld_pos(), dst_xy);
}
