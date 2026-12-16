//! Field of view, explored memory, and FOV-driven behaviour. Fixed seeds throughout.

use sim_core::components::Viewshed;
use sim_core::{Action, ContentRegistry, Direction, GridPos, Simulation, TileMap, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

/// Two rooms joined by a door at (6, 2).
fn two_rooms() -> TileMap {
    TileMap::from_ascii(&[
        "#############",
        "#.....#.....#",
        "#...........#",
        "#.....#.....#",
        "#############",
    ])
}

fn scenario(seed: u64, map: TileMap) -> Simulation {
    Simulation::with_map(content(), seed, "weeping_jade_caverns", map).unwrap()
}

#[test]
fn walls_hide_creatures_from_the_player() {
    let mut sim = scenario(1, two_rooms());
    sim.spawn_creature("wanderer", GridPos::new(1, 1), true).unwrap();
    let hidden = sim.spawn_creature("moss_jiangshi", GridPos::new(11, 1), false).unwrap();
    sim.advance();

    assert!(sim.is_visible(GridPos::new(1, 1)));
    assert!(!sim.is_visible(GridPos::new(11, 1)));
    let view = sim.entity_views().into_iter().find(|v| v.entity == hidden).unwrap();
    assert!(!view.visible);
    assert!(sim.describe_tile(GridPos::new(11, 1))[0].contains("haven't explored"));
}

#[test]
fn exploring_grows_memory_and_remembered_tiles_stay_explored() {
    // Start in the west room's corner: the doorway at (6, 2) doesn't line up with (11, 1).
    let mut sim = scenario(2, two_rooms());
    sim.spawn_creature("wanderer", GridPos::new(1, 1), true).unwrap();
    sim.advance();
    let before = sim.player_vision().explored.len();
    assert!(!sim.is_explored(GridPos::new(11, 1)));

    let walk = |sim: &mut Simulation, dirs: &[Direction]| {
        for d in dirs {
            sim.submit(Action::Move(*d));
            sim.advance();
        }
    };
    use Direction::*;
    // Through the door into the east room.
    walk(&mut sim, &[E, E, E, E, SE, E]);
    assert!(sim.is_visible(GridPos::new(11, 1)));
    assert!(sim.player_vision().explored.len() > before);

    // Back to the corner; the east room is remembered but no longer visible.
    walk(&mut sim, &[W, NW, W, W, W, W]);
    assert!(sim.is_explored(GridPos::new(11, 1)));
    assert!(!sim.is_visible(GridPos::new(11, 1)));
    assert!(sim.describe_tile(GridPos::new(11, 1))[0].contains("remembered"));
}

#[test]
fn monsters_use_their_own_field_of_view() {
    let mut sim = scenario(3, two_rooms());
    let player = sim.spawn_creature("wanderer", GridPos::new(1, 1), true).unwrap();
    let jaw = sim.spawn_creature("jackal_bandit", GridPos::new(11, 1), false).unwrap();
    sim.advance();

    let player_pos = GridPos::new(1, 1);
    let jaw_view = sim.world().get::<Viewshed>(jaw).unwrap();
    assert!(!jaw_view.visible.contains(player_pos), "bandit can't see through the wall");

    // FOV is symmetric: the player can't see the bandit either.
    let player_view = sim.world().get::<Viewshed>(player).unwrap();
    assert!(!player_view.visible.contains(GridPos::new(11, 1)));
}

#[test]
fn generated_worlds_start_with_partial_knowledge() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 77, ..Default::default() }).unwrap();
    sim.advance();
    let vision = sim.player_vision();
    let walkable = sim.tile_map().iter().filter(|(_, t)| t.is_walkable()).count();
    assert!(vision.has_player);
    assert!(!vision.visible.is_empty());
    assert!(vision.explored.len() < walkable, "the whole map should not be known at the start");
}

#[test]
fn vision_is_deterministic() {
    let run = |seed| {
        let mut sim = Simulation::new(content(), WorldConfig { seed, ..Default::default() }).unwrap();
        sim.advance();
        for i in 0..30 {
            sim.submit(Action::Move(Direction::ALL[i % 8]));
            sim.advance();
        }
        let v = sim.player_vision();
        (v.visible.iter().collect::<Vec<_>>(), v.explored.iter().collect::<Vec<_>>(), sim.state_hash())
    };
    assert_eq!(run(4242), run(4242));
}
