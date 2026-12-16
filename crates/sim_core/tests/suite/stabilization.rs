//! M1.10 stabilization: the turn loop can't spin, replays capture everything, guardians are
//! marked explicitly, and a few rules edge cases. Fixed seeds.

use sim_core::components::{Cultivation, Health, Qi};
use sim_core::content::AutoCollectRules;
use sim_core::dungeon::RealmGuardian;
use sim_core::rng::{SimRng, streams};
use sim_core::{Action, AdvanceOutcome, ContentRegistry, Entity, GridPos, SaveGame, Simulation, TileMap, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn room() -> TileMap {
    TileMap::from_ascii(&["############", "#..........#", "#..........#", "#..........#", "############"])
}

fn scenario_with(content: ContentRegistry, seed: u64) -> (Simulation, Entity) {
    let mut sim = Simulation::with_map(content, seed, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    assert_eq!(sim.advance(), AdvanceOutcome::AwaitingInput);
    (sim, player)
}

fn act(sim: &mut Simulation, action: Action) -> AdvanceOutcome {
    sim.submit(action);
    sim.advance_until_input()
}

fn log_text(sim: &Simulation) -> String {
    sim.log().entries().map(|e| e.text.as_str()).collect::<Vec<_>>().join("\n")
}

fn fill(sim: &mut Simulation, who: Entity, progress: u32, aid: i32) {
    let world = sim.world_mut();
    let mut c = world.get_mut::<Cultivation>(who).unwrap();
    c.progress = progress;
    c.breakthrough_aid = aid;
    let mut q = world.get_mut::<Qi>(who).unwrap();
    q.current = q.max;
}

#[test]
fn a_world_with_nobody_in_control_reports_no_controller() {
    let mut sim = Simulation::with_map(content(), 1, "weeping_jade_caverns", room()).unwrap();
    sim.spawn_creature("lantern_moth", GridPos::new(2, 2), false).unwrap();
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::NoController);
}

#[test]
fn a_stalled_meditation_ends_instead_of_spinning() {
    let mut c = content();
    c.realms.get_mut("mortal").unwrap().meditation_hp_regen = 0;
    let (mut sim, player) = scenario_with(c, 2);
    // At the Mortal bottleneck, qi full, wounded, and meditation can't heal: nothing can change.
    fill(&mut sim, player, 80, 0);
    sim.world_mut().get_mut::<Health>(player).unwrap().current = 10;
    assert_eq!(act(&mut sim, Action::Meditate), AdvanceOutcome::AwaitingInput);
    assert_eq!(sim.time().ticks, 1, "one turn, then the session stops");
    assert!(sim.cultivation(player).is_some_and(|v| !v.meditating));
}

#[test]
fn auto_collect_changes_are_replayed() {
    let mut a = Simulation::new(content(), WorldConfig { seed: 91, ..Default::default() }).unwrap();
    a.advance_until_input();
    act(&mut a, Action::Explore);
    a.set_auto_collect_rules(AutoCollectRules { categories: vec![], ..a.auto_collect_rules().clone() });
    for _ in 0..3 {
        act(&mut a, Action::Wait);
        act(&mut a, Action::Explore);
    }
    let mut replayed = Simulation::replay(content(), a.replay_log().unwrap()).unwrap();
    assert_eq!(replayed.auto_collect_rules(), a.auto_collect_rules());
    assert_eq!(replayed.state_hash(), a.state_hash());
}

#[test]
fn only_the_marked_guardian_conquers_the_realm() {
    let (mut sim, _player) = scenario_with(content(), 3);
    let impostor = sim.spawn_creature("corpse_king", GridPos::new(3, 2), false).unwrap();
    sim.world_mut().get_mut::<Health>(impostor).unwrap().current = 1;
    for _ in 0..30 {
        if sim.entity_views().iter().all(|v| v.entity != impostor) {
            break;
        }
        act(&mut sim, Action::Attack(impostor));
    }
    assert!(sim.entity_views().iter().all(|v| v.entity != impostor), "the impostor died");
    assert!(!sim.realm_cleared(), "an unmarked corpse king is just a corpse king");
}

#[test]
fn the_guardian_mark_survives_save_and_load() {
    let (mut sim, _player) = scenario_with(content(), 4);
    let king = sim.spawn_creature("corpse_king", GridPos::new(8, 2), false).unwrap();
    sim.world_mut().entity_mut(king).insert(RealmGuardian);
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&sim.save().to_json()).unwrap()).unwrap();
    let world = loaded.world_mut();
    assert_eq!(world.query::<&RealmGuardian>().iter(world).count(), 1);
}

#[test]
fn breakthrough_deviations_never_kill() {
    let mut c = content();
    c.realms.get_mut("mortal").unwrap().deviation_chance = 0;
    let (mut sim, player) = scenario_with(c, 5);
    let mut deviated = false;
    for _ in 0..20 {
        fill(&mut sim, player, 80, -100);
        sim.world_mut().get_mut::<Health>(player).unwrap().current = 1;
        act(&mut sim, Action::Breakthrough);
        if sim.world().get::<Cultivation>(player).unwrap().realm == "mortal" {
            deviated = true;
            break;
        }
    }
    assert!(deviated, "a 5% breakthrough should fail at least once");
    assert_eq!(sim.world().get::<Health>(player).unwrap().current, 1, "hurt badly, but alive");
    assert!(log_text(&sim).contains("qi deviation"));
}

#[test]
fn a_manual_can_teach_a_method_and_a_technique() {
    let mut c = content();
    c.items.get_mut("sword_qi_scroll").unwrap().teaches_method = Some("weeping_jade_sutra".into());
    let (mut sim, player) = scenario_with(c, 6);
    for _ in 0..2 {
        let scroll = sim.spawn_item("sword_qi_scroll", GridPos::new(2, 2)).unwrap();
        act(&mut sim, Action::PickUp(scroll));
        act(&mut sim, Action::Use(scroll));
    }
    let view = sim.cultivation(player).unwrap();
    assert_eq!(view.method.as_deref(), Some("Weeping Jade Sutra"));
    assert!(view.techniques.iter().any(|t| t.name == "Sword Qi"));
    assert!(log_text(&sim).contains("already learned everything"), "{}", log_text(&sim));
}

#[test]
fn quality_rules_only_filter_gear() {
    let (mut sim, _player) = scenario_with(content(), 7);
    let jian = sim.spawn_item("rusted_jian", GridPos::new(5, 2)).unwrap();
    let mushroom = sim.spawn_item("lingzhi", GridPos::new(6, 2)).unwrap();
    let rules = AutoCollectRules { min_quality: Some("legendary".into()), ..AutoCollectRules::default() };
    assert!(!sim_core::explore::passes_rules(sim.world(), &rules, jian), "common gear is filtered");
    assert!(sim_core::explore::passes_rules(sim.world(), &rules, mushroom), "food has no quality to judge");
}

#[test]
fn generating_floors_never_consumes_gameplay_randomness() {
    for seed in [1, 2, 3] {
        let sim = Simulation::new(content(), WorldConfig { seed, ..Default::default() }).unwrap();
        assert_eq!(
            sim.world().resource::<SimRng>().state(),
            SimRng::derive(seed, streams::GAMEPLAY).state(),
            "seed {seed}: spawning used the gameplay stream"
        );
    }
}
