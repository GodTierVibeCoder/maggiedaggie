//! M2.2 the river village: settlements above realms, neutral villagers, talking and gifts.

use sim_core::components::{HostileAi, Inventory, NeutralAi, StableId};
use sim_core::content::BiomeKind;
use sim_core::{Action, ContentRegistry, Direction, Entity, GridPos, Simulation, Tile, TileMap, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn village(seed: u64) -> Simulation {
    let mut sim = Simulation::new(content(), WorldConfig { seed, ..Default::default() }).unwrap();
    sim.advance_until_input();
    sim
}

fn act(sim: &mut Simulation, action: Action) {
    sim.submit(action);
    sim.advance_until_input();
}

fn log_text(sim: &Simulation) -> String {
    sim.log().entries().map(|e| e.text.as_str()).collect::<Vec<_>>().join("\n")
}

/// A one-room scene with the player at (2,2) and a villager at (3,2).
fn scene(seed: u64) -> (Simulation, Entity, Entity) {
    let map = TileMap::from_ascii(&["##########", "#........#", "#........#", "#........#", "##########"]);
    let mut sim = Simulation::with_map(content(), seed, "river_village", map).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    let villager = sim.spawn_creature("villager", GridPos::new(3, 2), false).unwrap();
    sim.advance_until_input();
    // Keep the villager put so adjacency holds for the test.
    *sim.world_mut().get_mut::<GridPos>(villager).unwrap() = GridPos::new(3, 2);
    (sim, player, villager)
}

fn id(sim: &Simulation, e: Entity) -> StableId {
    *sim.world().get::<StableId>(e).unwrap()
}

#[test]
fn runs_begin_in_a_village_above_a_realm() {
    let mut sim = village(1);
    assert_eq!(sim.biome().kind, BiomeKind::Settlement);
    assert_eq!(sim.current_floor(), 0);
    assert_eq!(sim.floor_count(), 4, "village + three realm floors");
    let views = sim.entity_views();
    assert!(views.iter().any(|v| v.is_creature && !v.is_player), "the village has people");
    assert!(views.iter().all(|v| !v.hostile), "villagers are not hostile");
    let world = sim.world_mut();
    assert!(world.query::<&NeutralAi>().iter(world).count() >= 3);
}

#[test]
fn the_village_stairs_lead_into_the_realm() {
    let mut sim = village(2);
    let village_zone = sim.zone_name().to_string();
    let stairs = sim.tile_map().find(Tile::StairsDown).expect("cave mouth stairs");
    let player = sim.player().unwrap();
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = stairs;
    act(&mut sim, Action::Descend);
    assert_eq!(sim.current_floor(), 1);
    assert_eq!(sim.biome().kind, BiomeKind::Realm);
    assert_ne!(sim.zone_name(), village_zone);
    assert!(log_text(&sim).contains("You climb down into"), "{}", log_text(&sim));
    // And back out again.
    let up = sim.tile_map().find(Tile::StairsUp).unwrap();
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = up;
    act(&mut sim, Action::Ascend);
    assert_eq!(sim.zone_name(), village_zone);
    assert_eq!(sim.biome().kind, BiomeKind::Settlement);
}

#[test]
fn bumping_a_villager_does_not_attack_them() {
    let (mut sim, _player, villager) = scene(3);
    act(&mut sim, Action::Move(Direction::E));
    assert!(sim.world().get::<NeutralAi>(villager).is_some(), "still peaceful");
    assert!(log_text(&sim).contains("in the way"), "{}", log_text(&sim));
}

#[test]
fn talking_and_gifts_warm_people_up() {
    let (mut sim, player, villager) = scene(4);
    act(&mut sim, Action::Talk(villager));
    assert!(log_text(&sim).contains(": \""), "{}", log_text(&sim));
    let before = sim.opinion_of(id(&sim, villager), id(&sim, player));
    assert!(before > 0, "a chat leaves a good impression");

    let bun = sim.spawn_item("meat_bun", GridPos::new(2, 2)).unwrap();
    act(&mut sim, Action::PickUp(bun));
    act(&mut sim, Action::Give(bun, villager));
    assert!(sim.world().get::<Inventory>(villager).unwrap().items.contains(&bun));
    let after = sim.relation(id(&sim, villager), id(&sim, player)).unwrap();
    assert!(after.opinion > before);
    assert!(after.reasons.iter().any(|(r, _)| r.starts_with("gave me a")), "{:?}", after.reasons);
}

#[test]
fn attacking_a_villager_turns_them_hostile() {
    let (mut sim, _player, villager) = scene(5);
    act(&mut sim, Action::Attack(villager));
    assert!(sim.world().get::<HostileAi>(villager).is_some() || sim.entity_views().iter().all(|v| v.entity != villager));
    assert!(log_text(&sim).contains("turns on you"), "{}", log_text(&sim));
}
