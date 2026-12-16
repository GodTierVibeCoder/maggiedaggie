//! M2 relationships: spar, train, threaten, dismiss, bond ceremonies, gratitude debts,
//! blood feuds, faction reputation, gossip, and day/night daily routines. Fixed seeds.

use sim_core::components::{
    Companion, Cultivation, Health, Home, NeutralAi, PersonalityTraits, Qi, StableId,
};
use sim_core::social::Bond;
use sim_core::systems::TimeOfDay;
use sim_core::{Action, ContentRegistry, Entity, GridPos, Simulation, TileMap};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn act(sim: &mut Simulation, action: Action) {
    sim.submit(action);
    sim.advance_until_input();
}

fn id(sim: &Simulation, e: Entity) -> StableId {
    *sim.world().get::<StableId>(e).unwrap()
}

fn log_text(sim: &Simulation) -> String {
    sim.log().entries().map(|e| e.text.as_str()).collect::<Vec<_>>().join("\n")
}

fn village_scene(seed: u64) -> (Simulation, Entity, Entity, Entity) {
    let map = TileMap::from_ascii(&[
        "################",
        "#..>...........#",
        "#..............#",
        "#........####..#",
        "#........#..#..#",
        "#........#.b...#",
        "#........####..#",
        "################",
    ]);
    let mut sim = Simulation::with_map(content(), seed, "river_village", map).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(4, 2), true).unwrap();
    let v1 = sim.spawn_creature("villager", GridPos::new(5, 2), false).unwrap();
    let v2 = sim.spawn_creature("blacksmith", GridPos::new(10, 4), false).unwrap();
    *sim.world_mut().get_mut::<Home>(v1).unwrap() = Home(GridPos::new(10, 4));
    *sim.world_mut().get_mut::<Home>(v2).unwrap() = Home(GridPos::new(10, 4));
    sim.advance_until_input();
    *sim.world_mut().get_mut::<GridPos>(v1).unwrap() = GridPos::new(5, 2);
    *sim.world_mut().get_mut::<GridPos>(v2).unwrap() = GridPos::new(6, 2);
    (sim, player, v1, v2)
}

#[test]
fn sparring_is_non_lethal_grants_progress_and_can_spark_rivalry() {
    let (mut sim, player, v1, _) = village_scene(1);
    sim.world_mut().get_mut::<PersonalityTraits>(v1).unwrap().0 = vec!["proud".to_string()];
    let min_hp_t = (sim.world().get::<Health>(v1).unwrap().max / 4).max(1);

    act(&mut sim, Action::Spar(v1));
    assert!(sim.world().get::<Health>(v1).unwrap().current >= min_hp_t);
    assert!(sim.world().get::<Cultivation>(player).unwrap().progress > 0);
    assert!(sim.opinion_of(id(&sim, v1), id(&sim, player)) > 0);
    assert!(sim.relation(id(&sim, v1), id(&sim, player)).unwrap().bonds.contains(&Bond::Rival));
}

#[test]
fn training_and_bond_oaths_work_reciprocally() {
    let (mut sim, player, v1, _) = village_scene(2);
    // Strangers won't train or swear an oath.
    act(&mut sim, Action::Train(v1));
    assert!(log_text(&sim).contains("stranger"));

    sim.remember(id(&sim, v1), id(&sim, player), "shared tea", 60, false);
    act(&mut sim, Action::ProposeBond(v1, Bond::SwornSibling));
    let rel = sim.relation(id(&sim, v1), id(&sim, player)).unwrap();
    assert!(rel.bonds.contains(&Bond::SwornSibling));
    assert!(sim.relation(id(&sim, player), id(&sim, v1)).unwrap().bonds.contains(&Bond::SwornSibling));

    act(&mut sim, Action::Train(v1));
    assert!(sim.world().get::<Cultivation>(player).unwrap().progress >= 10);
}

#[test]
fn master_disciple_and_dismiss_companion() {
    let (mut sim, player, v1, _) = village_scene(3);
    sim.world_mut().get_mut::<PersonalityTraits>(v1).unwrap().0.clear();
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "qi_condensation".to_string();
    sim.world_mut().get_mut::<Qi>(player).unwrap().max = 50;
    sim.remember(id(&sim, v1), id(&sim, player), "saved goat", 45, false);

    act(&mut sim, Action::ProposeBond(v1, Bond::Disciple));
    assert!(sim.relation(id(&sim, v1), id(&sim, player)).unwrap().bonds.contains(&Bond::Master));
    assert!(sim.relation(id(&sim, player), id(&sim, v1)).unwrap().bonds.contains(&Bond::Disciple));

    act(&mut sim, Action::Recruit(v1));
    assert!(sim.world().get::<Companion>(v1).is_some());
    act(&mut sim, Action::Dismiss(v1));
    assert!(sim.world().get::<Companion>(v1).is_none());
    assert!(sim.world().get::<NeutralAi>(v1).is_some());
}

#[test]
fn threaten_yields_when_stronger_and_hurts_reputation() {
    let (mut sim, player, v1, _) = village_scene(4);
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "core_formation".to_string();
    let stone = sim.spawn_item("spirit_stone", GridPos::new(5, 2)).unwrap();
    sim.world_mut().entity_mut(stone).remove::<GridPos>();
    sim.world_mut().get_mut::<sim_core::components::Inventory>(v1).unwrap().items.push(stone);

    act(&mut sim, Action::Threaten(v1));
    assert!(sim.world().get::<sim_core::components::Inventory>(player).unwrap().items.contains(&stone));
    assert!(sim.reputation().get("willow_ford") < 0);
}

#[test]
fn killing_kin_propagates_nemesis_feud_and_saves_reputation() {
    let (mut sim, player, v1, v2) = village_scene(5);
    sim.bond(id(&sim, v1), id(&sim, v2), Bond::SwornSibling);

    // Move v2 away and weaken v1 for a quick lethal blow.
    *sim.world_mut().get_mut::<GridPos>(v2).unwrap() = GridPos::new(10, 4);
    sim.world_mut().get_mut::<Health>(v1).unwrap().current = 1;
    act(&mut sim, Action::Attack(v1));

    let feud = sim.relation(id(&sim, v2), id(&sim, player)).expect("sworn sibling remembers the murder");
    assert!(feud.bonds.contains(&Bond::Nemesis), "{feud:?}");
    assert!(feud.opinion <= -60);
    assert!(sim.reputation().get("willow_ford") <= -40);

    // Reputation & nemesis survive save/load.
    let saved = sim.save().to_json();
    let loaded = Simulation::load(content(), &sim_core::SaveGame::from_json(&saved).unwrap()).unwrap();
    assert_eq!(loaded.reputation(), sim.reputation());
    assert_eq!(loaded.relation(id(&sim, v2), id(&sim, player)), Some(feud));
}

#[test]
fn healing_injured_villager_earns_gratitude_and_gossip_spreads() {
    let (mut sim, player, v1, v2) = village_scene(6);
    {
        let mut hp = sim.world_mut().get_mut::<Health>(v1).unwrap();
        hp.current = 2; // badly wounded (< 50%)
    }
    let pill = sim.spawn_item("minor_healing_pill", GridPos::new(4, 2)).unwrap();
    act(&mut sim, Action::PickUp(pill));
    act(&mut sim, Action::Give(pill, v1));

    let rel = sim.relation(id(&sim, v1), id(&sim, player)).unwrap();
    assert!(rel.reasons.iter().any(|(r, _)| r.contains("saved my life")), "{rel:?}");

    // Move v1 beside v2 and step into a gossip tick.
    *sim.world_mut().get_mut::<GridPos>(v1).unwrap() = GridPos::new(5, 2);
    *sim.world_mut().get_mut::<GridPos>(v2).unwrap() = GridPos::new(6, 2);
    for _ in 0..20 {
        act(&mut sim, Action::Wait);
    }
    let heard = sim.relation(id(&sim, v2), id(&sim, player));
    assert!(heard.as_ref().is_some_and(|r| r.opinion > 0), "{heard:?}");
}

#[test]
fn villagers_follow_dusk_square_and_night_home_routines() {
    let (mut sim, _player, v1, _v2) = village_scene(7);
    *sim.world_mut().get_mut::<GridPos>(v1).unwrap() = GridPos::new(11, 2);
    // Advance into Dusk (~60% of day) -> moves toward stairs at (3, 1).
    let start_dist = GridPos::new(11, 2).chebyshev(GridPos::new(3, 1));
    sim.world_mut().resource_mut::<sim_core::systems::GameTime>().ticks =
        sim_core::systems::TICKS_PER_DAY * 60 / 100;
    assert_eq!(sim.time().time_of_day(), TimeOfDay::Dusk);
    for _ in 0..6 {
        act(&mut sim, Action::Wait);
    }
    let dusk_pos = *sim.world().get::<GridPos>(v1).unwrap();
    assert!(dusk_pos.chebyshev(GridPos::new(3, 1)) < start_dist, "moved toward dusk square: {dusk_pos:?}");

    // Advance into Night (~80% of day) -> moves back toward Home(10, 4).
    let night_start = dusk_pos.chebyshev(GridPos::new(10, 4));
    sim.world_mut().resource_mut::<sim_core::systems::GameTime>().ticks =
        sim_core::systems::TICKS_PER_DAY * 80 / 100;
    assert_eq!(sim.time().time_of_day(), TimeOfDay::Night);
    for _ in 0..8 {
        act(&mut sim, Action::Wait);
    }
    let night_pos = *sim.world().get::<GridPos>(v1).unwrap();
    assert!(night_pos.chebyshev(GridPos::new(10, 4)) < night_start, "went home for night: {night_pos:?}");
}
