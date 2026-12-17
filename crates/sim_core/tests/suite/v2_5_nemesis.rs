//! V2.5 Nemesis System: promotions, escape talismans, cheating death, capture instead of
//! death, trophies, off-screen rivalry, ambushes, garrisons, verdicts, and save/load.

use sim_core::components::{Body, Cultivation, Health, Inventory, PersonalityTraits};
use sim_core::nemesis::{NemesisBoard, NemesisMark, NemesisStatus, NemesisTrait, NemesisVerdict, Promotion, promote};
use sim_core::world_sim::step_background_days;
use sim_core::{Action, AdvanceOutcome, ContentRegistry, GridPos, SaveGame, Simulation, TileMap, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn arena() -> TileMap {
    let mut rows = vec!["####################".to_string()];
    for _ in 0..12 {
        rows.push(format!("#{}#", ".".repeat(18)));
    }
    rows.push("####################".to_string());
    let refs: Vec<&str> = rows.iter().map(String::as_str).collect();
    TileMap::from_ascii(&refs)
}

fn sandbox(seed: u64) -> Simulation {
    let mut sim = Simulation::with_map(content(), seed, "weeping_jade_caverns", arena()).unwrap();
    sim.enable_nemesis_system();
    sim
}

fn log_text(sim: &Simulation) -> String {
    sim.log().entries().map(|e| e.text.as_str()).collect::<Vec<_>>().join("\n")
}

#[test]
fn generated_worlds_seed_a_hierarchy_board_but_sandboxes_stay_off() {
    let sim = Simulation::new(content(), WorldConfig { seed: 42, ..Default::default() }).unwrap();
    let board = sim.nemesis_board();
    assert!(board.enabled);
    assert!(board.records.len() >= 5, "{board:?}");
    assert!(board.records.iter().any(|r| r.rank == 3), "a Warlord Elder leads the bandits");
    assert!(board.records.iter().all(|r| !r.knows_player && r.revealed == 0));

    let plain = Simulation::with_map(content(), 1, "weeping_jade_caverns", arena()).unwrap();
    assert!(!plain.nemesis_board().enabled);
    assert!(plain.nemesis_board().records.is_empty());
}

#[test]
fn a_fleeing_bandit_joins_the_board_and_ambushes_later_with_a_taunt() {
    let mut sim = sandbox(5);
    let player = sim.spawn_creature("wanderer", GridPos::new(3, 6), true).unwrap();
    let bandit = sim.spawn_creature("jackal_bandit", GridPos::new(4, 6), false).unwrap();
    let id = promote(sim.world_mut(), bandit, Promotion::Fled).expect("promoted");
    {
        let rec = sim.nemesis_board().get(id).unwrap().clone();
        assert!(rec.knows_player);
        assert_eq!(rec.times_fled, 1);
        assert!(rec.grudge >= 25);
        assert_eq!(rec.epithet, "the Slippery");
        assert_eq!(sim.world_mut().get::<NemesisMark>(bandit).map(|m| m.0), Some(id));
    }
    sim_core::nemesis::withdraw_entity(sim.world_mut(), bandit);
    assert!(sim.world_mut().get_entity(bandit).is_err());

    sim.world_mut().resource_mut::<NemesisBoard>().pending_ambush = Some(id);
    sim.advance();
    sim.submit(Action::Wait);
    sim.advance();
    let log = log_text(&sim);
    assert!(log.contains("AMBUSH!"), "{log}");
    assert!(log.contains("I ran from you once"), "{log}");
    let views = sim.entity_views();
    let ppos = views.iter().find(|v| v.entity == player).unwrap().pos;
    let ambusher = views.iter().find(|v| v.name == sim.nemesis_board().get(id).unwrap().name && !v.dead).expect("ambusher on map");
    assert!(ambusher.pos.chebyshev(ppos) <= 9);
    let rec = sim.nemesis_board().get(id).unwrap();
    assert_eq!(rec.encounters, 2);
    assert_eq!(rec.revealed, 1, "each encounter reveals one trait");
    assert!(sim.nemesis_board().pending_ambush.is_none());
}

#[test]
fn left_for_dead_nemeses_return_scarred_and_hardened() {
    let mut sim = sandbox(9);
    sim.spawn_creature("wanderer", GridPos::new(3, 6), true).unwrap();
    let bandit = sim.spawn_creature("jackal_bandit", GridPos::new(4, 6), false).unwrap();
    let id = promote(sim.world_mut(), bandit, Promotion::LeftForDead).unwrap();
    assert!(matches!(sim.nemesis_board().get(id).unwrap().status, NemesisStatus::Missing { .. }));
    assert_eq!(sim.nemesis_board().get(id).unwrap().status_label(), "Slain? (body never found)");
    sim_core::nemesis::withdraw_entity(sim.world_mut(), bandit);

    step_background_days(sim.world_mut(), 15);
    let rec = sim.nemesis_board().get(id).unwrap();
    assert_eq!(rec.status, NemesisStatus::Active);
    assert_eq!(rec.epithet, "the Scarred");
    assert_eq!(rec.scars.len(), 1);
    assert!(rec.traits.contains(&NemesisTrait::ScarHardened));
    assert!(rec.rank >= 1);
}

#[test]
fn defeat_by_a_person_can_mean_capture_ransom_and_a_stolen_trophy() {
    let mut captured_seeds = 0;
    for seed in 1..40u64 {
        let mut sim = sandbox(seed);
        let player = sim.spawn_creature("wanderer", GridPos::new(3, 6), true).unwrap();
        let bandit = sim.spawn_creature("jackal_bandit", GridPos::new(4, 6), false).unwrap();
        sim.world_mut().entity_mut(bandit).insert(PersonalityTraits(vec!["greedy".into(), "kind".into()]));
        sim.world_mut().get_mut::<Health>(player).unwrap().current = 1;
        sim.advance();
        let mut outcome = AdvanceOutcome::AwaitingInput;
        for _ in 0..200 {
            sim.submit(Action::Wait);
            outcome = sim.advance();
            if outcome == AdvanceOutcome::PlayerDead || log_text(&sim).contains("You wake") {
                break;
            }
        }
        let log = log_text(&sim);
        if !log.contains("You wake") {
            assert_eq!(outcome, AdvanceOutcome::PlayerDead, "seed {seed}: {log}");
            continue;
        }
        captured_seeds += 1;
        assert_ne!(outcome, AdvanceOutcome::PlayerDead);
        assert!(log.contains("stays the killing blow"), "{log}");
        assert!(log.contains("as a trophy"), "{log}");
        // The captor left with their prize; the player lives and was moved away from the fight.
        assert!(sim.world_mut().get_entity(bandit).is_err());
        assert!(sim.world_mut().get::<Health>(player).unwrap().current >= 1);
        let board = sim.nemesis_board().clone();
        let rec = board.records.iter().find(|r| r.times_beat_player == 1).expect("captor promoted");
        assert!(rec.epithet.starts_with("Breaker of"), "{rec:?}");
        assert_eq!(rec.rank, 1);
        assert_eq!(rec.trophies.len(), 1, "took the player's weapon");
        assert!(board.last_capture_day.is_some());
        assert!(
            sim.world_mut().resource::<sim_core::systems::GameTime>().ticks >= sim_core::systems::TICKS_PER_DAY,
            "days pass in captivity"
        );

        // The trophy comes back when the captor finally falls.
        let id = rec.id;
        let trophy_name = rec.trophies[0].name.clone().unwrap();
        let e = sim.spawn_nemesis(id, GridPos::new(10, 6)).expect("respawn");
        let world = sim.world_mut();
        let mut carried: Vec<sim_core::Entity> = world.get::<Inventory>(e).map(|i| i.items.clone()).unwrap_or_default();
        carried.extend(world.get::<Body>(e).map(|b| b.equipped().collect::<Vec<_>>()).unwrap_or_default());
        let names: Vec<String> = carried.iter().map(|i| sim_core::items::display_name(world, *i)).collect();
        assert!(names.contains(&trophy_name), "{names:?} lacks {trophy_name}");
        break;
    }
    assert!(captured_seeds >= 1, "some seed should spare the player");
}

#[test]
fn a_second_defeat_within_the_cooldown_is_permanent() {
    let mut sim = sandbox(3);
    let player = sim.spawn_creature("wanderer", GridPos::new(3, 6), true).unwrap();
    sim.spawn_creature("jackal_bandit", GridPos::new(4, 6), false).unwrap();
    sim.world_mut().resource_mut::<NemesisBoard>().last_capture_day = Some(1);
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
    let rec = sim.nemesis_board().records.first().expect("killer promoted");
    assert!(rec.epithet.starts_with("Slayer of"));
    assert_eq!(rec.rank, 2);
}

#[test]
fn verdicts_humiliate_and_mercy_reshape_the_feud() {
    let mut sim = sandbox(11);
    let player = sim.spawn_creature("wanderer", GridPos::new(3, 6), true).unwrap();
    let a = sim.spawn_creature("jackal_bandit", GridPos::new(4, 6), false).unwrap();
    let id = promote(sim.world_mut(), a, Promotion::Fled).unwrap();
    assert!(!sim.nemesis_verdict_available(a), "must be beaten first");
    {
        let mut hp = sim.world_mut().get_mut::<Health>(a).unwrap();
        hp.current = 1;
    }
    assert!(sim.nemesis_verdict_available(a));
    sim.nemesis_verdict(a, NemesisVerdict::Humiliate).unwrap();
    let rec = sim.nemesis_board().get(id).unwrap();
    assert!(rec.traits.contains(&NemesisTrait::Cowardly));
    assert!(rec.known_traits().any(|t| t == NemesisTrait::Cowardly), "shame is public knowledge");
    assert!(sim.world_mut().get_entity(a).is_err());

    // Mercy, twice, ends a mild feud.
    let b = sim.spawn_creature("jackal_bandit", GridPos::new(2, 6), false).unwrap();
    let bid = promote(sim.world_mut(), b, Promotion::Fled).unwrap();
    sim.world_mut().get_mut::<Health>(b).unwrap().current = 1;
    let karma = |sim: &mut Simulation| sim.world_mut().get::<Cultivation>(player).map_or(0, |c| c.karma);
    let karma_before = karma(&mut sim);
    sim.nemesis_verdict(b, NemesisVerdict::Mercy).unwrap();
    let rec = sim.nemesis_board().get(bid).unwrap();
    assert_eq!(rec.status, NemesisStatus::Reconciled, "{rec:?}");
    assert_eq!(karma(&mut sim), karma_before + 3);
    let replay_has_verdicts = sim.replay_log().is_none();
    assert!(replay_has_verdicts, "hand-built sandboxes record no replay");
}

#[test]
fn the_board_lives_off_screen_and_survives_save_and_load() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 21, ..Default::default() }).unwrap();
    sim.advance_until_input();
    for _ in 0..4 {
        step_background_days(sim.world_mut(), 60);
    }
    let ws = sim.world_state();
    assert!(ws.chronicles.iter().any(|c| c.category == "Nemesis"), "duels/promotions are chronicled");
    let leveled = sim.nemesis_board().records.iter().any(|r| r.level > 2 + r.rank * 2 + 2);
    assert!(leveled, "officers train in seclusion");

    let save = sim.save();
    let json = save.to_json();
    let loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(loaded.nemesis_board(), sim.nemesis_board());
}

#[test]
fn bandit_officers_garrison_their_stronghold_and_carry_marks_through_saves() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 42, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let stronghold = sim
        .world_state()
        .sites
        .iter()
        .find(|s| s.kind == sim_core::world_sim::SiteKind::BanditFortress)
        .map(|s| s.id)
        .expect("stronghold");
    sim.travel_to_site(stronghold).unwrap();
    let officers: Vec<_> = sim.entity_views().into_iter().filter(|v| !v.dead && sim.nemesis_board().records.iter().any(|r| r.name == v.name)).collect();
    assert!(!officers.is_empty(), "officers wait at their stronghold");
    assert!(sim.nemesis_board().records.iter().filter(|r| r.knows_player).count() >= 1);

    let hash = sim.state_hash();
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), hash);
    let marks = {
        let w = loaded.world_mut();
        w.query::<&NemesisMark>().iter(w).count()
    };
    assert_eq!(marks, officers.len());

    // Replaying the run (including garrisons) is deterministic.
    let replayed = Simulation::replay(content(), sim.replay_log().unwrap()).unwrap();
    assert_eq!(replayed.nemesis_board(), sim.nemesis_board());
}
