//! The message log only reports what the player can see or spiritually sense. Fixed seeds.

use sim_core::components::Cultivation;
use sim_core::{Action, AdvanceOutcome, ContentRegistry, GridPos, Simulation, TileMap};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

/// Two rooms split by a wall at x = 4.
fn split_rooms() -> TileMap {
    TileMap::from_ascii(&["############", "#...#......#", "#...#......#", "#...#......#", "############"])
}

/// A bandit and a jiangshi (enemies of each other) brawl behind the wall while the player waits.
fn brawl(player_at: GridPos, realm: &str) -> String {
    let mut sim = Simulation::with_map(content(), 21, "weeping_jade_caverns", split_rooms()).unwrap();
    let player = sim.spawn_creature("wanderer", player_at, true).unwrap();
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = realm.to_string();
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    sim.spawn_creature("jackal_bandit", GridPos::new(5, 2), false).unwrap();
    sim.spawn_creature("moss_jiangshi", GridPos::new(6, 2), false).unwrap();
    assert_eq!(sim.advance(), AdvanceOutcome::AwaitingInput);
    for _ in 0..40 {
        sim.submit(Action::Wait);
        sim.advance();
    }
    sim.log().entries().map(|e| e.text.as_str()).collect::<Vec<_>>().join("\n")
}

fn mentions_fighting(log: &str) -> bool {
    ["hits", "misses", "glances off", "dies"].iter().any(|w| log.contains(w))
}

#[test]
fn unseen_fights_stay_out_of_the_log() {
    let log = brawl(GridPos::new(1, 2), "mortal");
    assert!(!mentions_fighting(&log), "the player can't see past the wall:\n{log}");
}

#[test]
fn spiritual_sense_perceives_through_walls() {
    // Qi Condensation senses 2 cells: the bandit at (5,2) is within range of (3,2).
    let log = brawl(GridPos::new(3, 2), "qi_condensation");
    assert!(mentions_fighting(&log), "the brawl should be sensed:\n{log}");
}
