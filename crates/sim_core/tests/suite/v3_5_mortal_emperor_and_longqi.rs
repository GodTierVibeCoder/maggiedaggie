use sim_core::components::{Cultivation, Faction, Wallet};
use sim_core::mortal_empire::{
    CivilRank, ImperialAction, MilitaryRank, longqi_qi_cost_surcharge, on_imperial_casualty,
    war_formation_combat_bonus,
};
use sim_core::world_sim::SiteKind;
use sim_core::{ContentRegistry, SaveGame, Simulation, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn v3_5_jade_capital_placement_civil_military_ladders_and_war_formation() {
    let reg = content();
    let mut sim = Simulation::new(reg, WorldConfig { seed: 305, ..Default::default() }).unwrap();
    sim.advance_until_input();

    // Preserves indices [1] and [2] while placing Jade Imperial Capital as ImperialCapital.
    let ws = sim.world_state();
    assert_eq!(ws.sites[1].name, "Green Bamboo Market");
    assert_eq!(ws.sites[2].name, "Azure Cloud Peaks");
    let cap = ws
        .sites
        .iter()
        .find(|s| s.kind == SiteKind::ImperialCapital)
        .expect("Jade Imperial Capital must exist on overworld");
    assert_eq!(cap.biome_id, "jade_imperial_capital");
    assert_eq!(cap.faction, "mortal_imperial_court");
    let cap_id = cap.id;

    // Travel into Jade Imperial Capital (after lifting hostile checks or normal road travel).
    sim.travel_to_site(cap_id).unwrap();
    assert_eq!(sim.world().resource::<sim_core::sim::ActiveBiome>().0, "jade_imperial_capital");

    // Military War-Formation is locked before reaching FrontierGeneral / DragonGuardCommander.
    assert!(sim.imperial_action(ImperialAction::ToggleWarFormation).is_err());

    // Civil ladder: starts Commoner -> can advance step-by-step up to GrandChancellor.
    assert_eq!(sim.mortal_empire().civil_rank, CivilRank::Commoner);
    let p = sim.player().unwrap();
    sim.world_mut().get_mut::<Cultivation>(p).unwrap().progress = 30;
    for _ in 0..12 {
        if sim.mortal_empire().civil_rank == CivilRank::GrandChancellor {
            break;
        }
        let _ = sim.imperial_action(ImperialAction::TakeImperialExam);
    }
    assert_eq!(sim.mortal_empire().civil_rank, CivilRank::GrandChancellor);

    // Military ladder + War-Formation combat bonus.
    for _ in 0..10 {
        if sim.mortal_empire().military_rank == MilitaryRank::EnfeoffedDuke {
            break;
        }
        let _ = sim.imperial_action(ImperialAction::EnlistOrPromoteMilitary);
    }
    assert_eq!(sim.mortal_empire().military_rank, MilitaryRank::EnfeoffedDuke);
    sim.imperial_action(ImperialAction::ToggleWarFormation).unwrap();
    assert!(sim.mortal_empire().war_formation_active);
    let (war_dmg, war_armor) = war_formation_combat_bonus(sim.world(), p);
    assert!(war_dmg >= 4 && war_armor >= 4);

    // Dragon-Guard policing rewards Karma, Dragon-Qi, & Copper.
    let copper_before = sim.world().get::<Wallet>(p).unwrap().copper;
    sim.imperial_action(ImperialAction::PoliceRogueCultivators).unwrap();
    assert!(sim.world().get::<Wallet>(p).unwrap().copper > copper_before);
}

#[test]
fn v3_5_longqi_suppression_royal_karma_backlash_intrigue_and_replay_determinism() {
    let reg = content();
    let mut sim = Simulation::new(reg.clone(), WorldConfig { seed: 503, ..Default::default() }).unwrap();
    sim.advance_until_input();

    let cap_id = sim
        .world_state()
        .sites
        .iter()
        .find(|s| s.kind == SiteKind::ImperialCapital)
        .unwrap()
        .id;
    sim.travel_to_site(cap_id).unwrap();

    let player = sim.player().unwrap();
    // Neutral visitor in Capital is NOT penalized by Longqi; hostile cultivator IS penalized!
    assert_eq!(longqi_qi_cost_surcharge(sim.world(), player, 5), 0);
    sim.world_mut()
        .resource_mut::<sim_core::social::Reputation>()
        .add("mortal_imperial_court", -25);
    assert!(longqi_qi_cost_surcharge(sim.world(), player, 5) > 0);

    // Slaying an Imperial Court unit triggers -25 Heaven Karma & Dragon-Qi recoil.
    let karma_before = sim.world().get::<Cultivation>(player).unwrap().karma;
    let dq_before = sim.mortal_empire().dragon_qi;
    let guard = sim
        .world_mut()
        .spawn((Faction("mortal_imperial_court".to_string()),))
        .id();
    on_imperial_casualty(sim.world_mut(), player, guard);
    sim.world_mut().despawn(guard);
    assert_eq!(sim.world().get::<Cultivation>(player).unwrap().karma, karma_before - 25);
    assert_eq!(sim.mortal_empire().dragon_qi, dq_before - 4);

    // Becoming State Preceptor (Guoshi) exempts player from Longqi Qi suppression.
    sim.world_mut().resource_mut::<sim_core::mortal_empire::MortalEmpireState>().imperial_merit = 40;
    sim.imperial_action(ImperialAction::BecomeStatePreceptor).unwrap();
    assert!(sim.mortal_empire().is_state_preceptor);
    assert_eq!(longqi_qi_cost_surcharge(sim.world(), player, 5), 0);

    // Dynastic Intrigue: Curb Eunuchs/Consorts & Back Crown Prince to Ascension (>= 90% influence).
    sim.imperial_action(ImperialAction::CurbEunuchsAndConsorts).unwrap();
    sim.imperial_action(ImperialAction::BackPrince(0)).unwrap();
    sim.imperial_action(ImperialAction::BackPrince(0)).unwrap();
    sim.imperial_action(ImperialAction::BackPrince(0)).unwrap();
    assert!(sim.mortal_empire().emperor_name.contains("Crown Prince"));

    // Suppress Rebellion & Usurp the Dragon Throne to found player Dynasty!
    sim.imperial_action(ImperialAction::SuppressRebellion).unwrap();
    sim.imperial_action(ImperialAction::UsurpDragonThrone).unwrap();
    assert!(sim.mortal_empire().player_is_emperor);
    assert!(sim.mortal_empire().dynasty_name.contains("Dynasty"));

    // Save/Load preserves exact mutated state hash.
    let expected_hash = sim.state_hash();
    let save = sim.save();
    let json = save.to_json();
    let loaded_save = SaveGame::from_json(&json).unwrap();
    let mut reloaded = Simulation::load(reg.clone(), &loaded_save).unwrap();
    assert_eq!(reloaded.state_hash(), expected_hash);

    // Pure recorded command stream preserves exact Replay determinism.
    let mut sim_rec = Simulation::new(reg.clone(), WorldConfig { seed: 504, ..Default::default() }).unwrap();
    sim_rec.advance_until_input();
    let cap2 = sim_rec
        .world_state()
        .sites
        .iter()
        .find(|s| s.kind == SiteKind::ImperialCapital)
        .unwrap()
        .id;
    sim_rec.travel_to_site(cap2).unwrap();
    sim_rec.imperial_action(ImperialAction::CurbEunuchsAndConsorts).unwrap();
    sim_rec.imperial_action(ImperialAction::EnlistOrPromoteMilitary).unwrap();
    sim_rec.imperial_action(ImperialAction::BackPrince(0)).unwrap();
    sim_rec.imperial_action(ImperialAction::SuppressRebellion).unwrap();
    sim_rec.imperial_action(ImperialAction::BecomeStatePreceptor).unwrap();
    sim_rec.imperial_action(ImperialAction::PoliceRogueCultivators).unwrap();
    sim_rec.imperial_action(ImperialAction::UsurpDragonThrone).unwrap();
    let rec_hash = sim_rec.state_hash();
    let replay_log = sim_rec.replay_log().expect("replay log present").clone();
    let mut replayed = Simulation::replay(reg, &replay_log).unwrap();
    assert_eq!(replayed.state_hash(), rec_hash);
}
