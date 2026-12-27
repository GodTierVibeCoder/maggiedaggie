use sim_core::components::{Cultivation, SignatureCompanionMark, StableId};
use sim_core::main_saga::{
    SagaAct, SagaStance, SignatureCompanionId, has_saga_rival_on_nemesis_board,
    record_saga_lintel_progress, signature_companion_breakthrough_bonus,
    signature_companion_cauldron_harmony_bonus, signature_companion_heat_reduction_pct,
    signature_companion_meditate_heart_demon_relief, signature_companion_sword_dmg_pct,
    trigger_companion_setpiece_banter,
};
use sim_core::quests::{QuestStatus, QuestStream};
use sim_core::{Simulation, WorldConfig, load_mods_dir};
use std::path::PathBuf;

fn content() -> sim_core::ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    load_mods_dir(&dir).expect("load mods")
}

#[test]
fn pillar2_main_saga_full_five_act_arc_and_three_endings() {
    // Test all 3 Act V ideological endings and full save/load roundtrip.
    for (ending_choice, expected_title) in [
        (0u8, "Arbiter of the Mended Firmament"),
        (1u8, "Sovereign of the Mortal Sky"),
        (2u8, "Unbound Breaker of Decrees"),
    ] {
        let mut sim = Simulation::new(content(), WorldConfig { seed: 2026, ..Default::default() }).expect("new sim");
        // Zero Turn-1 forced popups and zero thin-air Turn-1 quests!
        assert!(sim.wacky_mini().pending_event.is_none(), "Main Saga must never force Turn-1 popup");
        assert_eq!(sim.main_saga().act, SagaAct::Act1CrackedSkySeal);
        assert!(
            sim.quest_log().quests.is_empty(),
            "fresh run must start with zero thin-air quests; Main Saga sits silently in MainSagaState"
        );

        // Act I -> II
        sim.trigger_saga_beat().expect("act 1 beat");
        assert!(
            sim.quest_log()
                .quests
                .iter()
                .any(|q| q.stream == QuestStream::MainSaga && q.status == QuestStatus::Active),
            "Main Saga quest must enter QuestLog once the player engages the saga"
        );
        sim.resolve_pending_world_event(ending_choice).expect("resolve act 1");
        assert_eq!(sim.main_saga().act, SagaAct::Act2ThreeBrokenLintels);
        assert!(has_saga_rival_on_nemesis_board(sim.world()), "Saga Rival must enter NemesisBoard");
        assert_eq!(sim.main_saga().lintel_sites.len(), 3);

        // Act II: visit/read all 3 lintels
        let lintels = sim.main_saga().lintel_sites.clone();
        for site in lintels {
            assert!(record_saga_lintel_progress(sim.world_mut(), site));
        }
        assert_eq!(sim.main_saga().lintels_visited.len(), 3);
        sim.trigger_saga_beat().expect("act 2 climax");
        sim.resolve_pending_world_event(0).expect("resolve act 2");
        assert_eq!(sim.main_saga().act, SagaAct::Act3CourtMarketShadow);

        // Save/load roundtrip mid-saga
        let saved = sim.save();
        let mut sim = Simulation::load(content(), &saved).expect("reload mid-saga");
        assert_eq!(sim.main_saga().act, SagaAct::Act3CourtMarketShadow);
        assert_eq!(sim.main_saga().lintels_visited.len(), 3);

        // Act III -> IV
        sim.trigger_saga_beat().expect("act 3 beat");
        sim.resolve_pending_world_event(ending_choice).expect("resolve act 3");
        assert_eq!(sim.main_saga().act, SagaAct::Act4SkyScarSanctum);
        assert!(sim.main_saga().seal_acquired);

        // Act IV -> V (duel branch for choice 0, willpower trial for 1/2)
        if ending_choice == 0 {
            let p = sim.player().expect("player");
            sim.world_mut().get_mut::<Cultivation>(p).unwrap().heart_demon = 20;
            sim.trigger_saga_beat().expect("act 4 duel");
            sim.resolve_pending_world_event(0).expect("spawn rival");
            let rival_sid = sim.main_saga().rival_entity_sid.expect("rival spawned");
            let rival_ent = sim
                .world()
                .iter_entities()
                .find(|er| er.get::<StableId>().is_some_and(|s| s.0 == rival_sid))
                .expect("rival entity")
                .id();
            sim_core::main_saga::on_entity_death(sim.world_mut(), rival_ent);
            assert!(sim.main_saga().rival_defeated);
        } else {
            let p = sim.player().expect("player");
            sim.world_mut().get_mut::<Cultivation>(p).unwrap().heart_demon = 25;
            sim.trigger_saga_beat().expect("act 4 trial");
            sim.resolve_pending_world_event(1).expect("willpower trial");
            assert_eq!(sim.world().get::<Cultivation>(p).unwrap().heart_demon, 10);
        }
        assert_eq!(sim.main_saga().act, SagaAct::Act5NineGateReckoning);

        // Act V -> Epilogue
        sim.trigger_saga_beat().expect("act 5 beat");
        sim.resolve_pending_world_event(ending_choice).expect("resolve act 5");
        assert_eq!(sim.main_saga().act, SagaAct::EpilogueComplete);
        assert_eq!(sim.main_saga().ending_title.as_deref(), Some(expected_title));
        let expected_stance = match ending_choice {
            0 => SagaStance::OrthodoxRestoration,
            1 => SagaStance::SovereignDefiance,
            _ => SagaStance::RootlessUnbinding,
        };
        assert_eq!(sim.main_saga().stance, expected_stance);
        assert!(
            sim.quest_log()
                .quests
                .iter()
                .any(|q| q.stream == QuestStream::MainSaga && q.status == QuestStatus::Claimed),
            "Main Saga quest must flip to Claimed at epilogue"
        );
    }
}

#[test]
fn pillar2_four_signature_companions_spawn_recruit_arcs_passives_and_banter() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 4040, ..Default::default() }).expect("new sim");
    let player = sim.player().expect("player");

    // Shen Qinghe spawns naturally on starting site 0 without forced popups.
    assert!(
        sim.world()
            .iter_entities()
            .any(|er| er.get::<SignatureCompanionMark>().is_some_and(|m| m.0 == SignatureCompanionId::ShenQinghe)),
        "Shen Qinghe must spawn on site 0"
    );

    // Spawn any remaining signature companions at their assigned home sites.
    for cid in SignatureCompanionId::ALL {
        let home = sim.main_saga().companions[&cid].home_site_id;
        sim.spawn_signature_companions_for_site(home);
    }

    // Recruit and advance all 4 companions through all 3 arc stages.
    for cid in SignatureCompanionId::ALL {
        sim.recruit_signature_companion(cid).expect("recruit");
        for expected_stage in 1..=3u8 {
            sim.trigger_companion_arc_beat(cid).expect("beat");
            sim.resolve_pending_world_event(0).expect("resolve beat");
            assert_eq!(sim.main_saga().companions[&cid].arc_stage, expected_stage);
        }
    }

    // Verify Stage-3 passive bonuses.
    assert_eq!(signature_companion_sword_dmg_pct(sim.world(), player), 12);
    assert_eq!(signature_companion_cauldron_harmony_bonus(sim.world()), 12);
    assert_eq!(signature_companion_breakthrough_bonus(sim.world(), player), 10);
    assert_eq!(signature_companion_meditate_heart_demon_relief(sim.world(), player), 3);
    assert_eq!(signature_companion_heat_reduction_pct(sim.world()), 25);

    // Verify reactive setpiece banter fires once per (companion, setpiece).
    let first = trigger_companion_setpiece_banter(sim.world_mut(), "auction_hall");
    assert_eq!(first.len(), 4, "all 4 recruited companions should comment once on auction_hall");
    let second = trigger_companion_setpiece_banter(sim.world_mut(), "auction_hall");
    assert!(second.is_empty(), "banter must not repeat for the same setpiece");

    // Verify save/load roundtrip preserves companion progress and marks.
    let saved = sim.save();
    let mut reloaded = Simulation::load(content(), &saved).expect("reload");
    let rp = reloaded.player().unwrap();
    assert_eq!(signature_companion_sword_dmg_pct(reloaded.world(), rp), 12);
    assert_eq!(reloaded.main_saga().companions[&SignatureCompanionId::BaiTiesheng].arc_stage, 3);
    assert!(
        reloaded
            .world()
            .iter_entities()
            .any(|er| er.get::<SignatureCompanionMark>().is_some_and(|m| m.0 == SignatureCompanionId::ShenQinghe)),
        "SignatureCompanionMark must persist across save/load"
    );
}
