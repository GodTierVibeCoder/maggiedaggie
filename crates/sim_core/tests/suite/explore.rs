//! Auto-explore and auto-collect. Fixed seeds throughout.

use sim_core::components::Health;
use sim_core::content::{AutoCollectRules, ItemCategory};
use sim_core::{Action, AdvanceOutcome, ContentRegistry, GridPos, SaveGame, Simulation, TileMap, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

/// A long hall: far beyond the starting view radius (10).
fn long_hall(stairs: bool) -> TileMap {
    let mut middle: String = "#".to_string() + &".".repeat(48) + "#";
    if stairs {
        middle.replace_range(40..41, ">");
    }
    let wall = "#".repeat(50);
    TileMap::from_ascii(&[wall.as_str(), middle.as_str(), wall.as_str()])
}

fn scenario(map: TileMap) -> Simulation {
    let mut sim = Simulation::with_map(content(), 7, "weeping_jade_caverns", map).unwrap();
    sim.spawn_creature("wanderer", GridPos::new(1, 1), true).unwrap();
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    sim
}

fn act(sim: &mut Simulation, action: Action) -> AdvanceOutcome {
    sim.submit(action);
    sim.advance_until_input()
}

fn log_text(sim: &Simulation) -> String {
    sim.log().entries().map(|e| e.text.as_str()).collect::<Vec<_>>().join("\n")
}

fn player_x(sim: &mut Simulation) -> i32 {
    sim.entity_views().into_iter().find(|v| v.is_player).unwrap().pos.x
}

#[test]
fn exploring_walks_the_whole_map() {
    let mut sim = scenario(long_hall(false));
    let before = sim.player_vision().explored.len();
    act(&mut sim, Action::Explore);
    assert!(sim.player_vision().explored.len() > before);
    assert!(sim.is_explored(GridPos::new(48, 1)), "the far end has been seen");
    assert!(log_text(&sim).contains("explored everything you can reach"), "{}", log_text(&sim));
    assert!(!sim.is_exploring());
}

#[test]
fn finding_stairs_pauses_exploration() {
    let mut sim = scenario(long_hall(true));
    act(&mut sim, Action::Explore);
    assert!(log_text(&sim).contains("found stairs leading down"), "{}", log_text(&sim));
    let paused_at = player_x(&mut sim);
    assert!(paused_at < 40);

    act(&mut sim, Action::Explore);
    assert!(log_text(&sim).contains("explored everything you can reach. The stairs down are known"), "{}", log_text(&sim));
}

#[test]
fn enemies_in_sight_stop_exploration() {
    let mut sim = scenario(long_hall(false));
    sim.spawn_creature("lantern_moth", GridPos::new(40, 1), false).unwrap();
    act(&mut sim, Action::Explore);
    assert!(log_text(&sim).contains("You stop exploring: you spot the lantern moth."), "{}", log_text(&sim));
}

#[test]
fn exploration_collects_items_that_pass_the_rules() {
    let mut sim = scenario(long_hall(false));
    let lingzhi = sim.spawn_item("lingzhi", GridPos::new(20, 1)).unwrap();
    let stone = sim.spawn_item("throwing_stone", GridPos::new(25, 1)).unwrap();
    let gourd = sim.spawn_item("water_gourd", GridPos::new(30, 1)).unwrap();
    act(&mut sim, Action::Explore);

    let player = sim.player().unwrap();
    let carried: Vec<_> = sim.inventory(player).unwrap().carried.into_iter().map(|i| i.entity).collect();
    assert!(carried.contains(&lingzhi), "food worth 10 per weight is collected");
    assert!(carried.contains(&gourd), "a water gourd matches the liquid rule");
    assert!(!carried.contains(&stone), "a worthless stone is left behind");
    assert_eq!(sim.items_at(GridPos::new(25, 1)).len(), 1);
}

#[test]
fn rules_can_be_changed_by_the_player() {
    let mut sim = scenario(long_hall(false));
    let lingzhi = sim.spawn_item("lingzhi", GridPos::new(20, 1)).unwrap();
    let mut rules = sim.auto_collect_rules().clone();
    rules.categories.retain(|c| *c != ItemCategory::Food);
    sim.set_auto_collect_rules(rules);
    act(&mut sim, Action::Explore);
    let player = sim.player().unwrap();
    assert!(sim.inventory(player).unwrap().carried.iter().all(|i| i.entity != lingzhi));
}

#[test]
fn too_hurt_to_explore() {
    let mut sim = scenario(long_hall(false));
    let player = sim.player().unwrap();
    sim.world_mut().get_mut::<Health>(player).unwrap().current = 5;
    act(&mut sim, Action::Explore);
    assert!(log_text(&sim).contains("too badly hurt to explore"));
    assert_eq!(sim.time().ticks, 0);
}

#[test]
fn rules_and_exploration_survive_save_and_replay() {
    let mut original = Simulation::new(content(), WorldConfig { seed: 90, ..Default::default() }).unwrap();
    original.advance_until_input();
    original.set_auto_collect_rules(AutoCollectRules { min_value_per_weight: 5.0, ..original.auto_collect_rules().clone() });
    let loaded = Simulation::load(content(), &SaveGame::from_json(&original.save().to_json()).unwrap()).unwrap();
    assert_eq!(loaded.auto_collect_rules(), original.auto_collect_rules());

    // Exploration in a generated world is deterministic and replayable.
    let mut a = Simulation::new(content(), WorldConfig { seed: 91, ..Default::default() }).unwrap();
    a.advance_until_input();
    for _ in 0..4 {
        act(&mut a, Action::Explore);
        act(&mut a, Action::Wait);
    }
    let mut replayed = Simulation::replay(content(), a.replay_log().unwrap()).unwrap();
    assert_eq!(replayed.state_hash(), a.state_hash());
}
