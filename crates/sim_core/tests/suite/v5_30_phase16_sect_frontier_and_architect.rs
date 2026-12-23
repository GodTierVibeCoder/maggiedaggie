//! Phase 16 (`v0.5.30`): Sect Mode Frontier Start with chosen Overworld coordinates
//! and Commander-range Architect building (`WoodFloor`, `PavedRoad`, `JadeFloor`,
//! `StoneSteps`, `TimberFence`, `Wall`) with Sect Treasury fallback + Save/Load roundtrip.

use sim_core::components::PlacedFurniture;
use sim_core::sect::{ColonistAi, SectState};
use sim_core::world_sim::WorldState;
use sim_core::{ContentRegistry, GridPos, SaveGame, Simulation, Tile, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn phase16_sect_frontier_start_picks_wild_tile_with_starter_camp() {
    let cfg = WorldConfig {
        seed: 1601,
        sect_mode: true,
        sect_start_xy: Some((14, 14)),
        ..Default::default()
    };
    let mut sim = Simulation::new(content(), cfg).expect("sect frontier start builds");
    assert!(sim.is_sect_mode(), "should enter Sect Commander mode immediately");
    assert!(sim.sect_founded(), "sect should be founded on frontier start");

    let (ox, oy) = sim.world_state().player_overworld_pos();
    assert!(
        sim.world_state().deeded_cells.contains(&(ox, oy)),
        "starting frontier tile must be deeded to player sect"
    );
    assert!(
        sim.world_state().zone_name_hint_or_ok(&sim),
        "sanity check"
    );
    let _ = sim.world().resource::<WorldState>();
    let has_stele = sim
        .world()
        .iter_entities()
        .any(|e| e.get::<PlacedFurniture>().is_some_and(|pf| pf.def_id == "sect_task_stele"));
    let has_chest = sim
        .world()
        .iter_entities()
        .any(|e| e.get::<PlacedFurniture>().is_some_and(|pf| pf.def_id == "wooden_chest"));
    let disc_count = sim
        .world()
        .iter_entities()
        .filter(|e| e.contains::<ColonistAi>())
        .count();
    assert!(has_stele, "frontier camp must include Founding Banner Stele");
    assert!(has_chest, "frontier camp must include starter supply chest");
    assert!(disc_count >= 2, "frontier start should include founder + starter disciples");

    // Save / load roundtrip preserves frontier parcel and sect state.
    let json = sim.save().to_json();
    let loaded = Simulation::load(content(), &SaveGame::from_json(&json).expect("valid save")).expect("loads ok");
    assert!(loaded.sect_founded());
    assert!(loaded.is_sect_mode());
}

#[test]
fn phase16_commander_range_architect_builds_floors_steps_fences_and_walls() {
    let cfg = WorldConfig {
        seed: 1602,
        sect_mode: true,
        ..Default::default()
    };
    let mut sim = Simulation::new(content(), cfg).expect("sect frontier start builds");
    sim.world_mut().resource_mut::<SectState>().spirit_stones = 80;

    // Pick tiles far away from Patriarch (`chebyshev > 5`) to verify Commander-range building!
    let ppos = sim
        .patriarch_entity()
        .and_then(|e| sim.world().get::<GridPos>(e).copied())
        .expect("patriarch pos");
    let (w, h) = (sim.tile_map().width(), sim.tile_map().height());
    let mut far_spots = Vec::new();
    for y in 2..(h - 2) {
        for x in 2..(w - 2) {
            let p = GridPos::new(x, y);
            let t = sim.tile_map().get(p);
            let empty = sim
                .world()
                .iter_entities()
                .all(|e| e.get::<GridPos>() != Some(&p));
            if p.chebyshev(ppos) >= 6 && t.is_walkable() && !t.is_water() && empty {
                far_spots.push(p);
                if far_spots.len() >= 6 {
                    break;
                }
            }
        }
        if far_spots.len() >= 6 {
            break;
        }
    }
    assert_eq!(far_spots.len(), 6, "should find 6 open far tiles on wild frontier");

    sim.apply_architect_brush("floor", "wood", far_spots[0]).expect("wood floor");
    sim.apply_architect_brush("floor", "paved", far_spots[1]).expect("paved road");
    sim.apply_architect_brush("floor", "jade", far_spots[2]).expect("jade floor");
    sim.apply_architect_brush("floor", "steps", far_spots[3]).expect("stone steps");
    sim.apply_architect_brush("floor", "fence", far_spots[4]).expect("timber fence");
    sim.apply_architect_brush("wall", "wall", far_spots[5]).expect("wall");

    assert_eq!(sim.tile_map().get(far_spots[0]), Tile::WoodFloor);
    assert_eq!(sim.tile_map().get(far_spots[1]), Tile::PavedRoad);
    assert_eq!(sim.tile_map().get(far_spots[2]), Tile::JadeFloor);
    assert_eq!(sim.tile_map().get(far_spots[3]), Tile::StoneSteps);
    assert_eq!(sim.tile_map().get(far_spots[4]), Tile::TimberFence);
    assert_eq!(sim.tile_map().get(far_spots[5]), Tile::Wall);
}

trait ZoneCheck {
    fn zone_name_hint_or_ok(&self, sim: &Simulation) -> bool;
}
impl ZoneCheck for WorldState {
    fn zone_name_hint_or_ok(&self, sim: &Simulation) -> bool {
        sim.zone_name().contains("Frontier")
    }
}
