//! Meridians and the dantian as internal body parts. Fixed seeds.

use sim_core::components::{Body, Cultivation, PartCondition, Qi};
use sim_core::{Action, AdvanceOutcome, ContentRegistry, Entity, GridPos, SaveGame, Simulation, TileMap};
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

fn act(sim: &mut Simulation, action: Action) {
    sim.submit(action);
    sim.advance_until_input();
}

fn log_text(sim: &Simulation) -> String {
    sim.log().entries().map(|e| e.text.as_str()).collect::<Vec<_>>().join("\n")
}

fn set(sim: &mut Simulation, who: Entity, part: &str, condition: PartCondition) {
    let mut body = sim.world_mut().get_mut::<Body>(who).unwrap();
    body.parts.iter_mut().find(|p| p.id == part).unwrap().condition = condition;
    sim_core::cultivation::recompute_stats(sim.world_mut(), who);
}

fn condition(sim: &Simulation, who: Entity, part: &str) -> PartCondition {
    sim.world().get::<Body>(who).unwrap().parts.iter().find(|p| p.id == part).unwrap().condition
}

#[test]
fn humans_have_fourteen_meridians_and_a_dantian_that_are_not_equipment_slots() {
    let (sim, player) = scenario_with(content(), 1);
    let body = sim.world().get::<Body>(player).unwrap();
    assert_eq!(body.parts.iter().filter(|p| p.kind == "meridian").count(), 14);
    assert_eq!(body.parts.iter().filter(|p| p.kind == "dantian").count(), 1);
    let inv = sim.inventory(player).unwrap();
    assert_eq!(inv.equipped.len(), 11, "only the outer body parts are slots");
}

#[test]
fn blocked_and_damaged_meridians_shrink_the_qi_pool() {
    let (mut sim, player) = scenario_with(content(), 2);
    assert_eq!(sim.world().get::<Qi>(player).unwrap().max, 10);
    for part in ["lung", "heart", "liver", "kidney", "spleen", "stomach", "bladder"] {
        set(&mut sim, player, part, PartCondition::Blocked);
    }
    // 7 open (100%) + 7 blocked (50%) = 75% of 10.
    assert_eq!(sim.world().get::<Qi>(player).unwrap().max, 7);
    set(&mut sim, player, "dantian", PartCondition::Severed);
    assert_eq!(sim.world().get::<Qi>(player).unwrap().max, 0, "a shattered dantian holds nothing");
}

#[test]
fn techniques_flow_through_their_meridian() {
    let (mut sim, player) = scenario_with(content(), 3);
    sim.spawn_creature("jackal_bandit", GridPos::new(3, 2), false).unwrap();
    sim.refresh_vision();
    set(&mut sim, player, "pericardium", PartCondition::Blocked);
    assert_eq!(sim.cultivation(player).unwrap().techniques[0].qi_cost, 6, "Iron Palm costs 4, 150% when blocked");
    set(&mut sim, player, "pericardium", PartCondition::Damaged);
    let err = sim.technique_usable(player, 0, GridPos::new(3, 2)).unwrap_err();
    assert!(err.contains("Pericardium Meridian is damaged"), "{err}");
}

#[test]
fn meditation_forces_blocked_meridians_open() {
    let (mut sim, player) = scenario_with(content(), 4);
    set(&mut sim, player, "lung", PartCondition::Blocked);
    act(&mut sim, Action::Meditate);
    assert_eq!(condition(&sim, player, "lung"), PartCondition::Healthy);
    assert!(log_text(&sim).contains("forces open your Lung Meridian"), "{}", log_text(&sim));
}

#[test]
fn mending_pills_heal_the_worst_meridian_first() {
    let (mut sim, player) = scenario_with(content(), 5);
    set(&mut sim, player, "lung", PartCondition::Blocked);
    set(&mut sim, player, "liver", PartCondition::Damaged);
    let pill = sim.spawn_item("meridian_mending_pill", GridPos::new(2, 2)).unwrap();
    act(&mut sim, Action::PickUp(pill));
    act(&mut sim, Action::Use(pill));
    // Two steps, worst first: liver damaged -> blocked -> open.
    assert_eq!(condition(&sim, player, "liver"), PartCondition::Healthy);
    assert_eq!(condition(&sim, player, "lung"), PartCondition::Blocked);
}

#[test]
fn qi_deviations_tear_meridians() {
    let mut c = content();
    c.rules.deviation_meridian_chance = 100;
    c.realms.get_mut("mortal").unwrap().deviation_chance = 0;
    let (mut sim, player) = scenario_with(c, 5);
    for _ in 0..20 {
        {
            let world = sim.world_mut();
            let mut cult = world.get_mut::<Cultivation>(player).unwrap();
            cult.progress = 80;
            cult.breakthrough_aid = -100;
            let mut qi = world.get_mut::<Qi>(player).unwrap();
            qi.current = qi.max;
        }
        act(&mut sim, Action::Breakthrough);
        if log_text(&sim).contains("tears through your") {
            break;
        }
    }
    let body = sim.world().get::<Body>(player).unwrap();
    assert!(body.parts.iter().any(|p| p.kind == "meridian" && p.condition != PartCondition::Healthy), "{}", log_text(&sim));
}

#[test]
fn meridian_damage_survives_save_and_load() {
    let (mut sim, player) = scenario_with(content(), 7);
    set(&mut sim, player, "du_vessel", PartCondition::Damaged);
    let loaded = Simulation::load(content(), &SaveGame::from_json(&sim.save().to_json()).unwrap()).unwrap();
    let mut loaded = loaded;
    let p = loaded.player().unwrap();
    assert_eq!(condition(&loaded, p, "du_vessel"), PartCondition::Damaged);
}
