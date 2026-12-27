//! Multi-floor secret realms: stairs, persistence, depth scaling, the guardian. Fixed seeds.

use sim_core::components::Health;
use sim_core::{Action, AdvanceOutcome, ContentRegistry, Direction, Entity, GridPos, SaveGame, Simulation, Tile, WorldConfig};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn realm(seed: u64) -> Simulation {
    let mut sim = Simulation::new(content(), WorldConfig { seed, biome: Some("weeping_jade_caverns".into()), ..Default::default() }).unwrap();
    sim.advance_until_input();
    sim
}

fn act(sim: &mut Simulation, action: Action) -> AdvanceOutcome {
    sim.submit(action);
    sim.advance_until_input()
}

fn log_text(sim: &Simulation) -> String {
    sim.log().entries().map(|e| e.text.as_str()).collect::<Vec<_>>().join("\n")
}

fn player_pos(sim: &mut Simulation) -> GridPos {
    sim.entity_views().into_iter().find(|v| v.is_player).unwrap().pos
}

fn teleport(sim: &mut Simulation, to: GridPos) {
    let player = sim.player().unwrap();
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = to;
    sim.refresh_vision();
}

/// Stand on the stairs and take them (heals first so wandering monsters can't end the test).
fn take_stairs(sim: &mut Simulation, down: bool) {
    let tile = if down { Tile::StairsDown } else { Tile::StairsUp };
    let stairs = sim.tile_map().find(tile).expect("stairs exist");
    teleport(sim, stairs);
    let player = sim.player().unwrap();
    let mut hp = sim.world_mut().get_mut::<Health>(player).unwrap();
    hp.current = hp.max;
    act(sim, if down { Action::Descend } else { Action::Ascend });
}

fn ids_on_floor(sim: &mut Simulation) -> BTreeSet<u64> {
    let mut skip = BTreeSet::new();
    if let Some(player) = sim.player() {
        skip.insert(player);
        if let Some(inv) = sim.world().get::<sim_core::components::Inventory>(player) {
            skip.extend(inv.items.iter().copied());
        }
        if let Some(body) = sim.world().get::<sim_core::components::Body>(player) {
            skip.extend(body.equipped());
        }
    }
    let world = sim.world_mut();
    world
        .query::<(Entity, &sim_core::components::StableId)>()
        .iter(world)
        .filter(|(e, _)| !skip.contains(e))
        .map(|(_, id)| id.0)
        .collect()
}

#[test]
fn a_realm_has_three_floors_with_stairs() {
    let sim = realm(1);
    assert_eq!((sim.current_floor(), sim.floor_count()), (0, 3));
    assert!(sim.tile_map().find(Tile::StairsDown).is_some());
    assert!(sim.tile_map().find(Tile::StairsUp).is_none(), "no way up from the entrance");
}

#[test]
fn stairs_must_be_underfoot() {
    let mut sim = realm(2);
    act(&mut sim, Action::Descend);
    assert!(log_text(&sim).contains("no stairs leading down"));
    assert_eq!(sim.current_floor(), 0);
    assert_eq!(sim.time().ticks, 0);
}

#[test]
fn descending_and_returning_keeps_each_floor_as_it_was() {
    let mut sim = realm(3);
    let floor0 = ids_on_floor(&mut sim);

    take_stairs(&mut sim, true);
    assert_eq!(sim.current_floor(), 1);
    let here = player_pos(&mut sim);
    assert_eq!(sim.tile_map().get(here), Tile::StairsUp, "arrive on the up stairs");
    assert!(log_text(&sim).contains("You descend to floor 2 of 3."));
    let floor1 = ids_on_floor(&mut sim);
    assert!(floor0.is_disjoint(&floor1), "a new floor has its own inhabitants");

    take_stairs(&mut sim, false);
    assert_eq!(sim.current_floor(), 0);
    let here = player_pos(&mut sim);
    assert_eq!(sim.tile_map().get(here), Tile::StairsDown, "arrive on the down stairs");
    let back = ids_on_floor(&mut sim);
    assert!(back.is_subset(&floor0), "the first floor was restored, not regenerated");

    take_stairs(&mut sim, true);
    let returned = ids_on_floor(&mut sim);
    assert!(
        returned.is_subset(&floor1),
        "and the second floor too: extra={:?}\nlog={}",
        returned.difference(&floor1).collect::<Vec<_>>(),
        log_text(&sim)
    );
}

#[test]
fn deeper_loot_only_appears_deeper() {
    for seed in 10..20 {
        let mut sim = realm(seed);
        for view in sim.entity_views().into_iter().filter(|v| !v.is_creature) {
            assert_ne!(view.kind.as_deref(), Some("spirit_iron_jian"), "seed {seed}: min_depth 2 loot on floor 1");
        }
    }
}

#[test]
fn the_last_floor_holds_the_guardian_and_killing_it_conquers_the_realm() {
    let mut sim = realm(4);
    take_stairs(&mut sim, true);
    take_stairs(&mut sim, true);
    assert_eq!(sim.current_floor(), 2);
    assert!(sim.tile_map().find(Tile::StairsDown).is_none(), "nowhere deeper to go");

    let guardian: Entity = sim
        .entity_views()
        .into_iter()
        .find(|v| v.kind.as_deref() == Some("corpse_king"))
        .map(|v| v.entity)
        .expect("guardian spawned on the last floor");
    let gpos = sim.entity_views().into_iter().find(|v| v.entity == guardian).unwrap().pos;
    let beside = Direction::ALL
        .iter()
        .map(|d| gpos.step(*d))
        .find(|p| sim.tile_map().is_walkable(*p) && sim.entity_views().iter().all(|v| v.pos != *p || !v.is_creature))
        .unwrap();
    teleport(&mut sim, beside);
    sim.world_mut().get_mut::<Health>(guardian).unwrap().current = 1;
    for _ in 0..40 {
        if sim.realm_cleared() {
            break;
        }
        let player = sim.player().unwrap();
        sim.world_mut().get_mut::<Health>(player).unwrap().current = 24;
        act(&mut sim, Action::Attack(guardian));
    }
    assert!(sim.realm_cleared(), "{}", log_text(&sim));
    assert!(sim.run_stats().kills >= 1, "{}", log_text(&sim));
    assert_eq!(sim.run_stats().deepest_floor, 2);
    assert!(log_text(&sim).contains("heart of the secret realm is yours"));
    // The guardian drops its treasures.
    let drops: Vec<String> = sim.items_at(gpos).into_iter().map(|i| i.name).collect();
    assert!(drops.iter().any(|n| n == "Weeping Jade Sutra"), "{drops:?}");
}

#[test]
fn saves_carry_every_floor() {
    let mut original = realm(5);
    take_stairs(&mut original, true);
    let save = SaveGame::from_json(&original.save().to_json()).unwrap();
    assert_eq!(save.dungeon.floor, 1);
    assert_eq!(save.dungeon.stored.len(), 1, "the entrance floor is stored");

    let mut loaded = Simulation::load(content(), &save).unwrap();
    assert_eq!(loaded.state_hash(), original.state_hash());
    take_stairs(&mut original, false);
    take_stairs(&mut loaded, false);
    assert_eq!(loaded.current_floor(), 0);
    assert_eq!(loaded.state_hash(), original.state_hash());
}

#[test]
fn replays_follow_the_player_between_floors() {
    let mut original = realm(6);
    // Walk to the stairs using real commands so the replay log contains the whole journey.
    let stairs = original.tile_map().find(Tile::StairsDown).unwrap();
    act(&mut original, Action::TravelTo(stairs));
    if player_pos(&mut original) == stairs {
        act(&mut original, Action::Descend);
    }
    for _ in 0..5 {
        act(&mut original, Action::Wait);
    }
    let log = original.replay_log().unwrap().clone();
    let mut replayed = Simulation::replay(content(), &log).unwrap();
    assert_eq!(replayed.current_floor(), original.current_floor());
    assert_eq!(replayed.state_hash(), original.state_hash());
}
