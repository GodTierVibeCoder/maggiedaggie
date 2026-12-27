//! Turn loop, rules and determinism. Every test uses a fixed seed.

use sim_core::components::{DirectPlayerControl, Health};
use sim_core::{Action, AdvanceOutcome, ContentRegistry, Direction, GridPos, Simulation, TileMap, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn open_room() -> TileMap {
    TileMap::from_ascii(&[
        "############",
        "#..........#",
        "#..........#",
        "#..........#",
        "#..........#",
        "############",
    ])
}

fn scenario(seed: u64, map: TileMap) -> Simulation {
    Simulation::with_map(content(), seed, "weeping_jade_caverns", map).unwrap()
}

fn log_text(sim: &Simulation) -> String {
    sim.log().entries().map(|e| e.text.as_str()).collect::<Vec<_>>().join("\n")
}

fn pos_of(sim: &mut Simulation, entity: sim_core::Entity) -> GridPos {
    sim.entity_views().into_iter().find(|v| v.entity == entity).map(|v| v.pos).expect("entity exists")
}

#[test]
fn same_seed_produces_identical_runs() {
    let script = [Direction::E, Direction::S, Direction::W, Direction::N, Direction::SE, Direction::NW];
    let mut a = Simulation::new(content(), WorldConfig { seed: 1234, ..Default::default() }).unwrap();
    let mut b = Simulation::new(content(), WorldConfig { seed: 1234, ..Default::default() }).unwrap();
    assert_eq!(a.tile_map(), b.tile_map());
    assert_eq!(a.biome().id, b.biome().id);
    assert_eq!(a.state_hash(), b.state_hash());

    for i in 0..60 {
        let action = if i % 4 == 3 { Action::Wait } else { Action::Move(script[i % script.len()]) };
        a.submit(action);
        b.submit(action);
        let (ra, rb) = (a.advance(), b.advance());
        assert_eq!(ra, rb, "step {i}");
        assert_eq!(a.state_hash(), b.state_hash(), "diverged at step {i}");
        if ra == AdvanceOutcome::PlayerDead {
            break;
        }
    }
    assert_eq!(log_text(&a), log_text(&b));
}

#[test]
fn different_seeds_produce_different_worlds() {
    let mut base = Simulation::new(content(), WorldConfig { seed: 1, ..Default::default() }).unwrap();
    let base_hash = base.state_hash();
    let differs = (2..6).any(|seed| {
        let mut other = Simulation::new(content(), WorldConfig { seed, ..Default::default() }).unwrap();
        other.tile_map() != base.tile_map() || other.state_hash() != base_hash
    });
    assert!(differs);
}

#[test]
fn generated_world_starts_on_players_turn() {
    for seed in [7, 8, 9] {
        let mut sim = Simulation::new(content(), WorldConfig { seed, ..Default::default() }).unwrap();
        assert_eq!(sim.advance(), AdvanceOutcome::AwaitingInput);
        assert_eq!(sim.time().ticks, 0);
        let player = sim.player().unwrap();
        let start = pos_of(&mut sim, player);
        assert!(sim.tile_map().is_walkable(start));
    }
}

#[test]
fn unknown_biome_or_protagonist_is_an_error() {
    let bad_biome = WorldConfig { biome: Some("moon".into()), ..Default::default() };
    assert!(Simulation::new(content(), bad_biome).is_err());
    let bad_body = WorldConfig { protagonist: "ghost".into(), ..Default::default() };
    assert!(Simulation::new(content(), bad_body).is_err());
}

#[test]
fn walls_block_movement_and_cost_no_time() {
    let mut sim = scenario(1, open_room());
    let player = sim.spawn_creature("wanderer", GridPos::new(1, 1), true).unwrap();
    assert_eq!(sim.advance(), AdvanceOutcome::AwaitingInput);

    sim.submit(Action::Move(Direction::N));
    assert_eq!(sim.advance(), AdvanceOutcome::AwaitingInput);
    assert_eq!(pos_of(&mut sim, player), GridPos::new(1, 1));
    assert_eq!(sim.time().ticks, 0);
    assert!(log_text(&sim).contains("bump into the wall"));

    sim.submit(Action::Move(Direction::E));
    assert_eq!(sim.advance(), AdvanceOutcome::AwaitingInput);
    assert_eq!(pos_of(&mut sim, player), GridPos::new(2, 1));
    assert_eq!(sim.time().ticks, 1);
}

#[test]
fn bump_attacking_kills_a_weak_creature() {
    let mut sim = scenario(42, open_room());
    sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    let fly = sim.spawn_creature("lantern_moth", GridPos::new(3, 2), false).unwrap();
    sim.advance();

    for _ in 0..60 {
        let Some(view) = sim.entity_views().into_iter().find(|v| v.entity == fly) else { break };
        let player = sim.player().unwrap();
        let ppos = pos_of(&mut sim, player);
        // Moving into the lantern moth's cell is a bump attack.
        sim.submit(Direction::toward(ppos, view.pos).map_or(Action::Wait, Action::Move));
        assert_ne!(sim.advance(), AdvanceOutcome::PlayerDead);
    }
    assert!(sim.entity_views().iter().all(|v| v.entity != fly), "lantern moth should be dead and despawned");
    let log = log_text(&sim);
    assert!(log.contains("The lantern moth dies."), "{log}");
    assert!(log.contains("You hit the lantern moth"), "{log}");
}

#[test]
fn hostiles_chase_a_visible_player() {
    let map = TileMap::from_ascii(&["##############", "#............#", "##############"]);
    let mut sim = scenario(5, map);
    let player = sim.spawn_creature("wanderer", GridPos::new(1, 1), true).unwrap();
    let jaw = sim.spawn_creature("jackal_bandit", GridPos::new(7, 1), false).unwrap();
    sim.advance();

    let start = pos_of(&mut sim, jaw).chebyshev(pos_of(&mut sim, player));
    // Equal speeds and the player wins ties (lower stable id), so the bandit's first
    // move happens during the second wait: 4 waits => 3 bandit moves.
    for _ in 0..4 {
        sim.submit(Action::Wait);
        sim.advance();
    }
    let now = pos_of(&mut sim, jaw).chebyshev(pos_of(&mut sim, player));
    assert_eq!(now, start - 3, "bandit closes one cell per turn");
}

#[test]
fn travel_walks_to_goal_one_turn_per_step() {
    let mut sim = scenario(3, open_room());
    let player = sim.spawn_creature("wanderer", GridPos::new(1, 1), true).unwrap();
    sim.advance();
    let goal = GridPos::new(9, 4);
    sim.submit(Action::TravelTo(goal));
    assert_eq!(sim.advance(), AdvanceOutcome::AwaitingInput);
    assert_eq!(pos_of(&mut sim, player), goal);
    assert_eq!(sim.time().ticks, GridPos::new(1, 1).chebyshev(goal) as u64);
}

#[test]
fn travel_stops_when_a_hostile_comes_into_view() {
    let map = TileMap::from_ascii(&[
        "################",
        "#.....#........#",
        "#..............#",
        "#.....#........#",
        "################",
    ]);
    let mut sim = scenario(11, map);
    let player = sim.spawn_creature("wanderer", GridPos::new(1, 2), true).unwrap();
    sim.spawn_creature("moss_jiangshi", GridPos::new(13, 1), false).unwrap();
    sim.advance();

    let goal = GridPos::new(14, 3);
    sim.submit(Action::TravelTo(goal));
    assert_eq!(sim.advance(), AdvanceOutcome::AwaitingInput);
    assert_ne!(pos_of(&mut sim, player), goal);
    assert!(log_text(&sim).contains("You stop: you spot the moss-grown jiangshi."));
}

#[test]
fn player_death_is_reported() {
    let mut sim = scenario(9, open_room());
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    sim.spawn_creature("moss_jiangshi", GridPos::new(3, 2), false).unwrap();
    sim.world_mut().get_mut::<Health>(player).unwrap().current = 1;
    sim.advance();

    let mut outcome = AdvanceOutcome::AwaitingInput;
    for _ in 0..200 {
        sim.submit(Action::Wait);
        outcome = sim.advance();
        if outcome == AdvanceOutcome::PlayerDead {
            break;
        }
    }
    assert_eq!(outcome, AdvanceOutcome::PlayerDead);
    assert!(log_text(&sim).contains("You die..."));
    assert!(sim.entity_views().iter().any(|v| v.is_player && v.dead));
}

#[test]
fn control_is_just_a_component() {
    let mut sim = scenario(2, open_room());
    let first = sim.spawn_creature("wanderer", GridPos::new(1, 1), true).unwrap();
    let second = sim.spawn_creature("wanderer", GridPos::new(5, 3), false).unwrap();
    sim.advance();

    // Hand control to the second body (as colony mode will when switching characters).
    sim.world_mut().entity_mut(first).remove::<DirectPlayerControl>();
    sim.world_mut().entity_mut(second).insert(DirectPlayerControl);
    assert_eq!(sim.player(), Some(second));

    sim.submit(Action::Move(Direction::E));
    assert_eq!(sim.advance(), AdvanceOutcome::AwaitingInput);
    assert_eq!(pos_of(&mut sim, second), GridPos::new(6, 3));
}

#[test]
fn protagonists_and_zones_get_generated_names() {
    let make = |seed| Simulation::new(content(), WorldConfig { seed, ..Default::default() }).unwrap();
    let mut a = make(31);
    let mut b = make(31);
    let name_of_player = |sim: &mut Simulation| sim.entity_views().into_iter().find(|v| v.is_player).unwrap().name;

    let name = name_of_player(&mut a);
    assert_ne!(name, "wanderer", "the wanderer gets a personal name");
    assert!(name.contains(' ') && name.chars().next().unwrap().is_uppercase(), "{name}");
    assert_eq!(name, name_of_player(&mut b), "names are deterministic per seed");
    assert_eq!(a.zone_name(), b.zone_name());
    assert!(!a.zone_name().contains('{'), "{}", a.zone_name());

    let player_pos = a.entity_views().into_iter().find(|v| v.is_player).unwrap().pos;
    assert!(a.describe_tile(player_pos).iter().any(|l| l.starts_with(&format!("{name}, wanderer"))));

    let names: std::collections::BTreeSet<String> = (40..60).map(|s| name_of_player(&mut make(s))).collect();
    assert!(names.len() > 10, "names vary across seeds: {names:?}");
}

#[test]
fn named_people_are_not_called_the() {
    let mut sim = scenario(32, open_room());
    sim.spawn_creature("wanderer", GridPos::new(1, 1), true).unwrap();
    // A second, hostile-faction-free wanderer would never fight; instead name a bandit by hand.
    let bandit = sim.spawn_creature("jackal_bandit", GridPos::new(2, 1), false).unwrap();
    sim.world_mut().entity_mut(bandit).insert((
        sim_core::components::DisplayName("Mo Shan".into()),
        sim_core::components::ProperName,
    ));
    sim.advance();
    for _ in 0..10 {
        sim.submit(Action::Wait);
        sim.advance();
    }
    let log = log_text(&sim);
    assert!(log.contains("Mo Shan hits you") || log.contains("Mo Shan misses you"), "{log}");
    assert!(!log.contains("the Mo Shan"), "{log}");
}

#[test]
fn equipped_weapons_and_headgear_emit_single_non_duplicate_overlays() {
    use sim_core::components::Body;
    let mut sim = scenario(77, open_room());
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    sim.advance();

    let weapon_tags = |sim: &mut Simulation, e: sim_core::Entity| -> Vec<String> {
        sim.entity_views()
            .into_iter()
            .find(|v| v.entity == e)
            .unwrap()
            .sprite_tags
            .into_iter()
            .filter(|t| t.starts_with("eq_") || t.starts_with("wep_"))
            .collect()
    };
    let head_tags = |sim: &mut Simulation, e: sim_core::Entity| -> Vec<String> {
        sim.entity_views()
            .into_iter()
            .find(|v| v.entity == e)
            .unwrap()
            .sprite_tags
            .into_iter()
            .filter(|t| t.starts_with("hat_") || t.starts_with("mask_"))
            .collect()
    };
    let equip_on_part = |sim: &mut Simulation, part_id: &str, item_id: &str| {
        let item = sim.spawn_item(item_id, GridPos::new(2, 2)).unwrap();
        let body = sim.world_mut().get_mut::<Body>(player).unwrap();
        let mut body = body;
        let part = body.parts.iter_mut().find(|p| p.id == part_id).unwrap();
        part.equipped = Some(item);
    };
    let clear_part = |sim: &mut Simulation, part_id: &str| {
        let mut body = sim.world_mut().get_mut::<Body>(player).unwrap();
        let part = body.parts.iter_mut().find(|p| p.id == part_id).unwrap();
        part.equipped = None;
    };

    // 1. Starting wanderer with rusted_jian emits exactly eq_jian (never legacy wep_*).
    assert_eq!(weapon_tags(&mut sim, player), vec!["eq_jian".to_string()]);

    // 2. Unequipped emits zero weapon overlays.
    clear_part(&mut sim, "right_hand");
    clear_part(&mut sim, "left_hand");
    assert!(weapon_tags(&mut sim, player).is_empty());

    // 3. Each weapon archetype emits only its single matching eq_* tag.
    for (item_id, expected_tag) in [
        ("notched_dao", "eq_dao"),
        ("constable_iron_spear", "eq_spear"),
        ("bamboo_beating_staff", "eq_staff"),
        ("iron_rib_scholar_fan", "eq_fan"),
    ] {
        equip_on_part(&mut sim, "right_hand", item_id);
        assert_eq!(
            weapon_tags(&mut sim, player),
            vec![expected_tag.to_string()],
            "expected only {expected_tag} for {item_id}"
        );
        clear_part(&mut sim, "right_hand");
    }

    // 4. Dual-wielding emits at most 1 weapon overlay tag (right hand wins).
    equip_on_part(&mut sim, "right_hand", "rusted_jian");
    equip_on_part(&mut sim, "left_hand", "notched_dao");
    assert_eq!(weapon_tags(&mut sim, player), vec!["eq_jian".to_string()]);

    // 5. Headgear / masks emit only 1 tag (never double-stacking hat_douli / hat_mask).
    for (item_id, expected_tag) in [
        ("bamboo_hat", "hat_bamboo"),
        ("silk_face_veil", "mask_veil"),
        ("porcelain_fox_mask", "mask_fox"),
    ] {
        equip_on_part(&mut sim, "head", item_id);
        assert_eq!(
            head_tags(&mut sim, player),
            vec![expected_tag.to_string()],
            "expected only {expected_tag} for {item_id}"
        );
        clear_part(&mut sim, "head");
    }

    // 6. Baked-weapon NPCs emit zero weapon overlay tags.
    let guard = sim.spawn_creature("imperial_guard", GridPos::new(5, 2), false).unwrap();
    let bandit = sim.spawn_creature("jackal_bandit", GridPos::new(6, 2), false).unwrap();
    assert!(weapon_tags(&mut sim, guard).is_empty(), "imperial_guard has baked weapon");
    assert!(weapon_tags(&mut sim, bandit).is_empty(), "jackal_bandit has baked weapon");
}
