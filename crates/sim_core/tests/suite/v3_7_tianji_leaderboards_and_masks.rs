use sim_core::components::{Cultivation, Inventory, Wallet};
use sim_core::tianji_scrolls::{RankingBoard, TianjiAction, on_witnessed_feat};
use sim_core::{ContentRegistry, GridPos, SaveGame, Simulation, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn v3_7_four_tianji_leaderboards_fog_of_war_epithets_and_dual_mask_personas() {
    let reg = content();
    let mut sim = Simulation::new(reg, WorldConfig { seed: 307, ..Default::default() }).unwrap();
    sim.advance_until_input();

    // All 4 rankings exist with hidden `???` entries behind fog-of-war initially.
    assert!(sim.tianji().hidden_count() >= 6);
    for b in RankingBoard::ALL {
        assert!(!sim.tianji().board_entries(b).is_empty());
    }
    let hidden_before = sim.tianji().hidden_count();

    // Teahouse gossip + Tianji Booklet + Notice Board uncover entries cleanly.
    let p = sim.player().unwrap();
    sim.world_mut().get_mut::<Wallet>(p).unwrap().copper = 200;
    sim.tianji_action(TianjiAction::BuyTianjiBooklet).unwrap();
    sim.tianji_action(TianjiAction::InspectNoticeBoard).unwrap();
    assert!(sim.tianji().hidden_count() < hidden_before);

    // Witnessed feats earn Dynamic Epithets, Street Fame, bandit deterrence, & merchant face discounts.
    sim.tianji_action(TianjiAction::ClaimFeatEpithet).unwrap();
    sim.tianji_action(TianjiAction::ClaimFeatEpithet).unwrap();
    assert!(sim.tianji().player_epithet.is_some());
    assert!(sim.tianji().bandits_cower);
    assert!(sim.tianji().merchant_face_discount_pct > 0);

    // Equip / carry Thousand-Faces Mask to split true identity vs masked persona & isolated bounty!
    let pos = sim.player_pos().unwrap_or(GridPos::new(1, 1));
    let mask = sim.spawn_item("thousand_faces_mask", pos).unwrap();
    sim.world_mut().entity_mut(mask).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(p).unwrap().items.push(mask);
    sim.tianji_action(TianjiAction::ToggleThousandFacesMask).unwrap();
    assert!(sim.tianji().mask_active);

    on_witnessed_feat(sim.world_mut(), 10, true);
    assert!(sim.tianji().masked_bounty >= 60);
    assert_eq!(sim.tianji().unmasked_bounty, 0);

    sim.tianji_action(TianjiAction::ToggleThousandFacesMask).unwrap();
    assert!(!sim.tianji().mask_active);
    assert_eq!(sim.tianji().active_bounty(), 0);
}

#[test]
fn v3_7_rumors_shadow_contracts_coalitions_tournaments_and_replay_determinism() {
    let reg = content();
    let mut sim = Simulation::new(reg.clone(), WorldConfig { seed: 703, ..Default::default() }).unwrap();
    sim.advance_until_input();

    let p = sim.player().unwrap();
    sim.world_mut().get_mut::<Wallet>(p).unwrap().copper = 250;
    sim.world_mut().get_mut::<Cultivation>(p).unwrap().realm = "qi_condensation".to_string();

    sim.tianji_action(TianjiAction::PlantFalseRumor(1)).unwrap();
    assert_eq!(sim.tianji().active_rumors_planted, 1);

    sim.tianji_action(TianjiAction::HireShadowPavilion(6)).unwrap();
    sim.tianji_action(TianjiAction::LaunchCrusadeCoalition).unwrap();
    sim.tianji_action(TianjiAction::ChallengeRankedTianjiao(0)).unwrap();
    sim.tianji_action(TianjiAction::EnterContinentalGrandTournament).unwrap();
    assert_eq!(sim.tianji().tournaments_won, 1);
    assert_eq!(
        sim.tianji().player_epithet.as_deref(),
        Some("First Pride Under Heaven")
    );

    // Verify clean recorded command stream preserves exact save/load and replay hash.
    let mut rec = Simulation::new(reg.clone(), WorldConfig { seed: 704, ..Default::default() }).unwrap();
    rec.advance_until_input();
    rec.tianji_action(TianjiAction::InspectNoticeBoard).unwrap();
    rec.tianji_action(TianjiAction::ClaimFeatEpithet).unwrap();
    rec.tianji_action(TianjiAction::LaunchCrusadeCoalition).unwrap();
    rec.tianji_action(TianjiAction::ChallengeRankedTianjiao(0)).unwrap();
    rec.tianji_action(TianjiAction::EnterContinentalGrandTournament).unwrap();

    let h = rec.state_hash();
    let save = rec.save();
    let loaded = SaveGame::from_json(&save.to_json()).unwrap();
    assert_eq!(Simulation::load(reg.clone(), &loaded).unwrap().state_hash(), h);
    let rlog = rec.replay_log().expect("replay").clone();
    assert_eq!(Simulation::replay(reg, &rlog).unwrap().state_hash(), h);
}
