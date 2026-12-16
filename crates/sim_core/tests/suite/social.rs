//! M2 foundations: stable-id index, the social graph, and save completeness. Fixed seeds.

use sim_core::components::StableId;
use sim_core::social::Bond;
use sim_core::{Action, AdvanceOutcome, ContentRegistry, Entity, GridPos, SaveGame, Simulation, Tile, TileMap, WorldConfig};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn room() -> TileMap {
    TileMap::from_ascii(&["############", "#..........#", "#..........#", "#..........#", "############"])
}

fn scenario(seed: u64) -> (Simulation, Entity) {
    let mut sim = Simulation::with_map(content(), seed, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    assert_eq!(sim.advance(), AdvanceOutcome::AwaitingInput);
    (sim, player)
}

fn id(sim: &Simulation, e: Entity) -> StableId {
    *sim.world().get::<StableId>(e).unwrap()
}

fn load(sim: &mut Simulation) -> Simulation {
    Simulation::load(content(), &SaveGame::from_json(&sim.save().to_json()).unwrap()).unwrap()
}

#[test]
fn the_stable_index_tracks_spawns_despawns_and_floors() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 3, biome: Some("weeping_jade_caverns".into()), ..Default::default() }).unwrap();
    sim.advance_until_input();
    let player = sim.player().unwrap();
    let pid = id(&sim, player);
    assert_eq!(sim.entity_by_id(pid), Some(player));
    let world = sim.world_mut();
    let live = world.query::<&StableId>().iter(world).count();
    assert_eq!(sim.world().resource::<sim_core::social::StableIndex>().len(), live);

    // Take the stairs: the old floor's entities leave the index, the new floor's join it.
    let stairs = sim.tile_map().find(Tile::StairsDown).unwrap();
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = stairs;
    sim.submit(Action::Descend);
    sim.advance_until_input();
    assert_eq!(sim.current_floor(), 1);
    let world = sim.world_mut();
    let live = world.query::<&StableId>().iter(world).count();
    assert_eq!(sim.world().resource::<sim_core::social::StableIndex>().len(), live);
    assert_eq!(sim.entity_by_id(pid), Some(player), "the traveller is still indexed");
}

#[test]
fn opinions_are_explained_by_memories_that_fade() {
    let (mut sim, player) = scenario(1);
    let bandit = sim.spawn_creature("jackal_bandit", GridPos::new(8, 2), false).unwrap();
    let (p, b) = (id(&sim, player), id(&sim, bandit));
    sim.remember(b, p, "spared my life", 40, false);
    sim.remember(b, p, "stole my dinner", -30, true);
    let view = sim.relation(b, p).unwrap();
    assert_eq!(view.opinion, 10);
    assert_eq!(view.reasons[0], ("spared my life".to_string(), 40), "strongest reason first");

    // After the fade time passes, only the permanent memory is left.
    let fade = sim.content().rules.memory_fade_ticks;
    sim.world_mut().resource_mut::<sim_core::systems::GameTime>().ticks += fade;
    assert_eq!(sim.opinion_of(b, p), 40);
    assert_eq!(sim.opinion_of(p, b), 0, "opinions are directed");
}

#[test]
fn repeated_reasons_refresh_instead_of_stacking() {
    let (mut sim, player) = scenario(2);
    let other = sim.spawn_creature("jackal_bandit", GridPos::new(8, 2), false).unwrap();
    let (p, o) = (id(&sim, player), id(&sim, other));
    for _ in 0..5 {
        sim.remember(o, p, "insulted my mother", -20, false);
    }
    assert_eq!(sim.opinion_of(o, p), -20);
}

#[test]
fn bonds_are_reciprocal() {
    let (mut sim, player) = scenario(3);
    let elder = sim.spawn_creature("jackal_bandit", GridPos::new(8, 2), false).unwrap();
    let (p, e) = (id(&sim, player), id(&sim, elder));
    sim.bond(p, e, Bond::Master);
    sim.bond(p, e, Bond::SwornSibling);
    assert_eq!(sim.relation(p, e).unwrap().bonds, vec![Bond::SwornSibling, Bond::Master]);
    assert_eq!(sim.relation(e, p).unwrap().bonds, vec![Bond::SwornSibling, Bond::Disciple]);
}

#[test]
fn people_remember_who_attacked_them() {
    let (mut sim, player) = scenario(4);
    let bandit = sim.spawn_creature("jackal_bandit", GridPos::new(3, 2), false).unwrap();
    sim.submit(Action::Attack(bandit));
    sim.advance_until_input();
    let (p, b) = (id(&sim, player), id(&sim, bandit));
    let view = sim.relation(b, p).expect("the bandit remembers");
    assert!(view.opinion < 0);
    assert!(view.reasons.iter().any(|(r, _)| r == "attacked me"));
}

#[test]
fn the_social_graph_survives_save_and_load() {
    let (mut sim, player) = scenario(5);
    let other = sim.spawn_creature("jackal_bandit", GridPos::new(8, 2), false).unwrap();
    let (p, o) = (id(&sim, player), id(&sim, other));
    sim.remember(o, p, "shared a jar of wine", 25, false);
    sim.bond(o, p, Bond::Friend);
    let loaded = load(&mut sim);
    assert_eq!(loaded.social(), sim.social());
    assert_eq!(loaded.relation(o, p), sim.relation(o, p));
}

/// Every component on every entity must survive a save/load round trip. Adding a component
/// without teaching the save format about it fails here.
#[test]
fn saves_capture_every_component() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 11, ..Default::default() }).unwrap();
    sim.advance_until_input();
    for _ in 0..6 {
        sim.submit(Action::Explore);
        sim.advance_until_input();
    }
    let components = |sim: &mut Simulation| -> BTreeMap<u64, Vec<String>> {
        let world = sim.world_mut();
        let entities: Vec<(Entity, u64)> = world.query::<(Entity, &StableId)>().iter(world).map(|(e, id)| (e, id.0)).collect();
        entities
            .into_iter()
            .map(|(e, id)| {
                let mut names: Vec<String> =
                    world.inspect_entity(e).unwrap().map(|(_, info)| format!("{:?}", info.name())).collect();
                names.sort();
                (id, names)
            })
            .collect()
    };
    let before = components(&mut sim);
    let mut loaded = load(&mut sim);
    let after = components(&mut loaded);
    assert_eq!(before.len(), after.len());
    for (id, names) in &before {
        assert_eq!(Some(names), after.get(id), "entity {id} lost or gained components on load");
    }
}
