use sim_core::components::{PlacedFormation, Wallet};
use sim_core::faction_wars::{TreatyKind, WarDiplomacyAction, player_defense_array_power};
use sim_core::{ContentRegistry, GridPos, SaveGame, Simulation, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn v3_8_territory_capture_treaties_caravans_and_multi_wave_gate_sieges() {
    let reg = content();
    let mut sim = Simulation::new(reg.clone(), WorldConfig { seed: 308, ..Default::default() }).unwrap();
    sim.advance_until_input();

    // 1. Diplomacy Treaties: Alliance, Non-Aggression, Marriage Treaty, War Bounty, Tax.
    sim.war_diplomacy_action(WarDiplomacyAction::SignAlliance(0)).unwrap();
    sim.war_diplomacy_action(WarDiplomacyAction::SignNonAggression(1)).unwrap();
    sim.war_diplomacy_action(WarDiplomacyAction::BrokerMarriageTreaty(2)).unwrap();
    assert!(sim.diplomacy().pacts.iter().any(|p| p.kind == TreatyKind::MarriageTreaty));

    let p = sim.player().unwrap();
    let cop0 = sim.world().get::<Wallet>(p).unwrap().copper;
    sim.war_diplomacy_action(WarDiplomacyAction::CollectTributeOrTax(1)).unwrap();
    assert!(sim.world().get::<Wallet>(p).unwrap().copper > cop0);
    sim.war_diplomacy_action(WarDiplomacyAction::PostWarBounty(4)).unwrap();
    assert_eq!(sim.diplomacy().war_bounties_posted, 1);

    // 2. Supply Caravans: Escort Emerald convoy + Intercept Bandit convoy.
    sim.war_diplomacy_action(WarDiplomacyAction::DispatchOrEscortCaravan).unwrap();
    sim.war_diplomacy_action(WarDiplomacyAction::InterceptRivalCaravan).unwrap();
    assert!(sim.diplomacy().caravans.iter().any(|c| c.intercepted));

    // 3. Frontier Territory Capture & Rebuilding.
    sim.war_diplomacy_action(WarDiplomacyAction::CaptureOrRaidSite(3)).unwrap();
    assert_eq!(sim.diplomacy().sites_captured, 1);
    sim.war_diplomacy_action(WarDiplomacyAction::RebuildAndFortifySite(3)).unwrap();
    assert_eq!(sim.diplomacy().sites_rebuilt, 1);

    // 4. Playable Multi-Wave Mountain-Gate Siege & Defense boosted by player Formations!
    let base_arr = player_defense_array_power(sim.world());
    let fpos = sim.player_pos().unwrap_or(GridPos::new(4, 4));
    sim.world_mut().spawn((
        fpos,
        PlacedFormation {
            def_id: "sword_formation".to_string(),
            owner_id: 1,
            charges: 10,
            spirit_stones: 2,
            siphon_qi: false,
            ancient_seal: false,
            array_skill: 0,
            hostile_array: false,
        },
    ));
    assert!(player_defense_array_power(sim.world()) > base_arr);

    sim.war_diplomacy_action(WarDiplomacyAction::LaunchMountainGateSiege(true)).unwrap();
    assert_eq!(sim.diplomacy().active_siege.as_ref().unwrap().wave, 1);
    sim.war_diplomacy_action(WarDiplomacyAction::AdvanceSiegeWave).unwrap();
    assert_eq!(sim.diplomacy().active_siege.as_ref().unwrap().wave, 2);
    sim.war_diplomacy_action(WarDiplomacyAction::AdvanceSiegeWave).unwrap();
    assert_eq!(sim.diplomacy().active_siege.as_ref().unwrap().wave, 3);
    sim.war_diplomacy_action(WarDiplomacyAction::AdvanceSiegeWave).unwrap();
    assert!(sim.diplomacy().active_siege.is_none());
    assert_eq!(sim.diplomacy().sieges_won, 1);

    // 5. Save/Load & Replay determinism.
    let mut rec = Simulation::new(reg.clone(), WorldConfig { seed: 804, ..Default::default() }).unwrap();
    rec.advance_until_input();
    rec.war_diplomacy_action(WarDiplomacyAction::SignAlliance(0)).unwrap();
    rec.war_diplomacy_action(WarDiplomacyAction::DispatchOrEscortCaravan).unwrap();
    rec.war_diplomacy_action(WarDiplomacyAction::CaptureOrRaidSite(3)).unwrap();
    rec.war_diplomacy_action(WarDiplomacyAction::LaunchMountainGateSiege(false)).unwrap();
    rec.war_diplomacy_action(WarDiplomacyAction::AdvanceSiegeWave).unwrap();

    let h = rec.state_hash();
    let save = rec.save();
    let loaded = SaveGame::from_json(&save.to_json()).unwrap();
    assert_eq!(Simulation::load(reg.clone(), &loaded).unwrap().state_hash(), h);
    let rlog = rec.replay_log().expect("replay").clone();
    assert_eq!(Simulation::replay(reg, &rlog).unwrap().state_hash(), h);
}
