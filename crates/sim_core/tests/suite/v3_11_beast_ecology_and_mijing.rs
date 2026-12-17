//! Milestone V3.11: Beast Ecology, Yao-King Beast Tides, Evolving Mounts/Familiars,
//! Mutant Spirit-Herb Cross-Breeding, Sentient Heavenly Flames, Midnight Ghost Markets,
//! Mirage Cities, Sundering Anomaly Zones, Star-Iron Meteors, 10-Prodigy Mijing Scrambles,
//! Hexagram Fate Divination with Tianji Backlash, and Deterministic Save/Replay Parity.

use sim_core::components::{Cultivation, Health, Inventory, ItemKind, Persona};
use sim_core::ecology_phenomena::PhenomenaAction as P;
use sim_core::{ContentRegistry, SaveGame, Simulation, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn ecology_tides_mounts_mutant_herbs_flames_and_phenomena_work_end_to_end() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 3111, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let player = sim.player().unwrap();

    // 1. Trigger & repel Yao-King Beast Tide across 6 provinces.
    sim.ecology_action(P::MigrateAndCheckBeastTide(2)).unwrap();
    assert!(sim.ecology().active_beast_tide_province.is_some());
    sim.ecology_action(P::MigrateAndCheckBeastTide(2)).unwrap();
    assert!(sim.ecology().active_beast_tide_province.is_none());
    assert_eq!(sim.ecology().tides_repelled, 1);

    // 2. Hatch & evolve Mount/Familiar through Stage 3.
    sim.ecology_action(P::HatchOrEvolveFamiliar).unwrap();
    sim.ecology_action(P::HatchOrEvolveFamiliar).unwrap();
    sim.ecology_action(P::HatchOrEvolveFamiliar).unwrap();
    let fam = sim.ecology().mount_familiar.as_ref().unwrap();
    assert_eq!(fam.stage, 3);
    assert!(fam.combat_bonus >= 12);

    // 3. Spirit-Herb cross-breeding + Sentient Flame capture + Heavenfall Star-Iron Meteor.
    sim.ecology_action(P::CrossBreedSpiritHerbs).unwrap();
    sim.ecology_action(P::HuntSentientFlame).unwrap();
    sim.ecology_action(P::HarvestHeavenfallMeteor).unwrap();
    assert_eq!(sim.ecology().mutant_strains_bred, 1);
    assert_eq!(sim.ecology().tamed_flames.len(), 1);
    assert_eq!(sim.ecology().meteors_harvested, 1);

    let inv_kinds: Vec<String> = sim
        .world()
        .get::<Inventory>(player)
        .unwrap()
        .items
        .iter()
        .filter_map(|e| sim.world().get::<ItemKind>(*e).map(|k| k.0.clone()))
        .collect();
    assert!(inv_kinds.iter().any(|k| k == "golden_mutant_spirit_herb"));
    assert!(inv_kinds.iter().any(|k| k == "sentient_beast_flame_seed"));
    assert!(inv_kinds.iter().any(|k| k == "heavenfall_star_iron"));

    // 4. Midnight Ghost Market, Mirage City, Sundering Anomaly Zone.
    sim.ecology_action(P::VisitMidnightGhostMarket).unwrap();
    sim.ecology_action(P::ExploreMirageCity).unwrap();
    sim.ecology_action(P::BraveSunderingAnomaly).unwrap();
    assert_eq!(sim.ecology().ghost_market_trades, 1);
    assert_eq!(sim.ecology().mirage_discoveries, 1);
    assert_eq!(sim.ecology().anomaly_zone_depth, 1);
}

#[test]
fn mijing_ten_prodigy_scramble_hexagram_backlash_and_replay_parity() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 3112, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let player = sim.player().unwrap();

    // 1. 10-Prodigy 3-Stage Mijing Scramble for youthful mortal cultivator.
    assert_eq!(sim.ecology().mijing.prodigy_roster.len(), 10);
    sim.ecology_action(P::AdvanceMijingScramble).unwrap();
    sim.ecology_action(P::AdvanceMijingScramble).unwrap();
    sim.ecology_action(P::AdvanceMijingScramble).unwrap();
    assert_eq!(sim.ecology().mijing.stage, 3);
    assert_eq!(sim.ecology().mijing.relics_claimed, 1);
    assert!(sim.ecology().mijing.rivals_remaining < 10);

    // 2. Hexagram safe foresight + Tianji overreach lightning/lifespan backlash.
    sim.ecology_action(P::CastHexagramDivination(false)).unwrap();
    assert_eq!(sim.ecology().divination_foresight, 1);
    let hp_before = sim.world().get::<Health>(player).unwrap().current;
    let age_before = sim.world().get::<Persona>(player).unwrap().age;
    sim.ecology_action(P::CastHexagramDivination(true)).unwrap();
    assert_eq!(sim.ecology().tianji_backlash_count, 1);
    assert_eq!(sim.ecology().tianji_lifespan_lost_years, 5);
    assert!(sim.world().get::<Health>(player).unwrap().current < hp_before);
    assert_eq!(sim.world().get::<Persona>(player).unwrap().age, age_before + 5);

    // 3. Age/Realm gating blocks elders over 120 from entering Mijing.
    sim.world_mut().get_mut::<Persona>(player).unwrap().age = 150;
    assert!(sim.ecology_action(P::AdvanceMijingScramble).is_err());
    sim.world_mut().get_mut::<Persona>(player).unwrap().age = 22;
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "true_immortal".to_string();
    assert!(sim.ecology_action(P::AdvanceMijingScramble).is_err());

    // Save/Load & Replay Parity check.
    let save_json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&save_json).unwrap()).unwrap();
    assert_eq!(sim.state_hash(), loaded.state_hash());

    let mut replay_sim = Simulation::new(content(), WorldConfig { seed: 3113, ..Default::default() }).unwrap();
    replay_sim.advance_until_input();
    replay_sim.ecology_action(P::HatchOrEvolveFamiliar).unwrap();
    replay_sim.ecology_action(P::AdvanceMijingScramble).unwrap();
    replay_sim.ecology_action(P::CastHexagramDivination(true)).unwrap();
    let replay_log = replay_sim.replay_log().unwrap().clone();
    let mut replayed = Simulation::replay(content(), &replay_log).unwrap();
    assert_eq!(replay_sim.state_hash(), replayed.state_hash());
}
