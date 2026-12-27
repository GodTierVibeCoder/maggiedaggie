use sim_core::quests::{QuestObjectiveKind, QuestStatus, QuestStream, ReputationTier};
use sim_core::sect::SectRank;
use sim_core::sect_politics::{CouncilMotion, SectDoctrine, SectPeak, SectPoliticsAction};
use sim_core::{CharacterSpec, ContentRegistry, SaveGame, Simulation, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn v3_4_living_sect_career_six_peaks_council_law_hall_and_coup_work() {
    let reg = content();
    let mut sim = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 42,
            character: Some(CharacterSpec {
                scenario: Some("bullied_sweeper_secret_ring".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    sim.advance_until_input();

    // 1. Starts at Sweeper rank with a Senior Bully; defying bully awards merit cleanly.
    assert_eq!(sim.sect_politics().rank, SectRank::Sweeper);
    assert!(sim.sect_politics().bully_name.is_some());
    sim.sect_politics_act(SectPoliticsAction::DefyBully).unwrap();
    assert!(sim.sect_politics().bully_name.is_none());

    // 2. 7-Year Recruitment Trial & climb from Sweeper -> Outer -> Inner -> Core -> Elder -> Young Sect Master.
    sim.sect_politics_act(SectPoliticsAction::TakeRecruitmentTrial).unwrap();
    assert_eq!(sim.sect_politics().rank, SectRank::OuterDisciple);

    // Contest Peak budget, read Scripture Pavilion Floor 2, frame rival in Law-Enforcement Hall, & promote.
    sim.contest_peak_budget(SectPeak::SwordPeak).unwrap();
    let floor2_msg = sim.sect_politics_act(SectPoliticsAction::StudyScriptureFloor(2)).unwrap();
    assert!(floor2_msg.contains("Scripture Pavilion Floor 2"));
    assert!(sim.sect_politics_act(SectPoliticsAction::StudyScriptureFloor(5)).is_err());

    let frame_msg = sim.sect_politics_act(SectPoliticsAction::FrameRivalElder(0)).unwrap();
    assert!(frame_msg.contains("Law-Enforcement Hall Verdict"));

    sim.world_mut().resource_mut::<sim_core::sect_politics::SectPoliticsState>().merit = 500;
    let p = sim.player().unwrap();
    if let Some(mut cult) = sim.world_mut().get_mut::<sim_core::components::Cultivation>(p) {
        cult.realm = "core_formation".to_string();
    }
    sim_core::cultivation::recompute_stats(sim.world_mut(), p);
    sim.refresh_vision();

    while sim.sect_politics().rank < SectRank::CoreDisciple {
        sim.sect_politics_act(SectPoliticsAction::PromoteRank).unwrap();
    }
    assert_eq!(sim.sect_politics().rank, SectRank::CoreDisciple);

    // 3. Council of Elders Vote with Spirit Stone bribery shifts Doctrine & launches Crusade (weakens Patriarch).
    if let Some(mut w) = sim.world_mut().get_mut::<sim_core::components::Wallet>(p) {
        w.low_stones = 30;
    }
    sim.council_vote(CouncilMotion::ShiftDoctrine(SectDoctrine::ExpansionistHegemon), 5).unwrap();
    assert_eq!(sim.sect_politics().doctrine, SectDoctrine::ExpansionistHegemon);
    sim.council_vote(CouncilMotion::DeclareRivalCrusade, 5).unwrap();
    assert!(sim.sect_politics().patriarch_weakened);

    // 4. Patriarch Succession Coup seizes the Patriarch seat and unifies with SectState (`founded = true`).
    let coup_msg = sim.sect_politics_act(SectPoliticsAction::LaunchSuccessionCoup).unwrap();
    assert!(coup_msg.contains("ascended as Patriarch"));
    assert_eq!(sim.sect_politics().rank, SectRank::Patriarch);
    assert!(sim.sect_overview().state.founded);

    // Study Floor 5 unlocked for Patriarch!
    sim.sect_politics_act(SectPoliticsAction::StudyScriptureFloor(5)).unwrap();

    // Verify Save/Load roundtrip preserves exact sect politics state.
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(reg, &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(sim.state_hash(), loaded.state_hash());
}

#[test]
fn v3_4_five_sect_scenarios_and_four_stream_quests_and_rep_tiers_work() {
    let reg = content();

    // 1. All 6 Reputation Privilege Tiers match standing thresholds cleanly.
    assert_eq!(ReputationTier::from_score(-60), ReputationTier::Hated);
    assert_eq!(ReputationTier::from_score(-25), ReputationTier::Suspicious);
    assert_eq!(ReputationTier::from_score(5), ReputationTier::Neutral);
    assert_eq!(ReputationTier::from_score(30), ReputationTier::Respected);
    assert_eq!(ReputationTier::from_score(65), ReputationTier::Revered);
    assert_eq!(ReputationTier::from_score(90), ReputationTier::HonoraryElder);
    assert_eq!(ReputationTier::Revered.price_multiplier_percent(), 80);

    // 2. Last Survivor of a Ruined Worldgen Sect binds to real fallen_sects[0] + discovers its ruin!
    let mut sim = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 42,
            character: Some(CharacterSpec {
                scenario: Some("last_survivor_ruined_sect".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(sim.sect_politics().ruined_origin_sect.is_some());
    let ruin_site = sim
        .world_state()
        .sites
        .iter()
        .find(|s| s.procedural_tag.as_deref() == Some("causal_ruin:0"))
        .expect("causal_ruin:0 exists");
    assert!(ruin_site.discovered, "Last Survivor scenario starts with their sect ruins discovered");

    // 3. Test Undercover Mole & Defection breakaway.
    let mut mole = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 77,
            character: Some(CharacterSpec {
                scenario: Some("undercover_rival_sect_mole".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(mole.sect_politics().covert_handler_faction.as_deref(), Some("black_wind_bandits"));
    // V0.5.12: Mortal Outer Disciple cannot break away instantly on Turn 1.
    assert!(mole.sect_politics_act(SectPoliticsAction::DefectBreakaway).is_err());
    if let Some(mp) = mole.player() {
        if let Some(mut c) = mole.world_mut().get_mut::<sim_core::components::Cultivation>(mp) {
            c.realm = "foundation_establishment".to_string();
        }
        if let Some(mut w) = mole.world_mut().get_mut::<sim_core::components::Wallet>(mp) {
            w.copper = w.copper.max(200);
        }
    }
    mole.world_mut().resource_mut::<sim_core::sect_politics::SectPoliticsState>().rank = SectRank::InnerDisciple;
    // Also cannot erect a Breakaway Sect inside an existing Sect HQ; step onto unclaimed ground first.
    mole.world_mut().resource_mut::<sim_core::world_sim::WorldState>().overworld_pos = Some((0, 0));
    mole.world_mut().resource_mut::<sim_core::world_sim::WorldState>().current_site = 0;
    mole.world_mut().resource_mut::<sim_core::world_sim::WorldState>().sites.clear();
    mole.sect_politics_act(SectPoliticsAction::DefectBreakaway).unwrap();
    assert!(mole.sect_politics().expelled_from.contains("azure_cloud_sect"));
    assert_eq!(mole.sect_politics().rank, SectRank::Patriarch);

    // 4. Four-Stream Systemic Quests: Turn-1 starts empty (zero thin-air quests); test legacy explicit seeding, accept, claim & save/load.
    sim.advance_until_input();
    assert!(sim.quest_log().quests.is_empty(), "fresh run must start with zero thin-air quests");
    let replay_log = sim.replay_log().cloned().unwrap();
    let mut replayed = Simulation::replay(reg.clone(), &replay_log).unwrap();
    assert_eq!(sim.state_hash(), replayed.state_hash());

    sim.world_mut()
        .resource_mut::<sim_core::quests::QuestLog>()
        .seed_initial_commissions("azure_cloud_sect");
    let streams: Vec<_> = sim.quest_log().quests.iter().map(|q| q.stream).collect();
    assert!(streams.contains(&QuestStream::SectTaskHall));
    assert!(streams.contains(&QuestStream::TownGuildBoard));
    assert!(streams.contains(&QuestStream::PersonalNpcVow));
    assert!(streams.contains(&QuestStream::WorldEventCall));

    // Accept Commission #1 (`SectTaskHall`) and advance it via combat kill hook.
    let q1 = sim.quest_log().quests[0].id;
    sim.accept_quest(q1).unwrap();
    assert_eq!(sim.quest_log().quests[0].status, QuestStatus::Active);

    // Accept Commission #3 (`PersonalNpcVow`: Gather 1 herb/stone) -> pick up starting spirit_stone? Wait:
    // test real completion by spawning a herb before testing save/load on accepted quest #1!
    let q3 = sim.quest_log().quests[2].id;
    sim.accept_quest(q3).unwrap();
    assert_eq!(sim.quest_log().quests[2].status, QuestStatus::Active);

    // Simulate objective completion & claim reward cleanly.
    sim.world_mut().resource_mut::<sim_core::quests::QuestLog>().advance_objective(QuestObjectiveKind::SlayHostiles, 2);
    assert_eq!(sim.quest_log().quests[0].status, QuestStatus::Completed);
    let claim_msg = sim.claim_quest_reward(q1).unwrap();
    assert!(claim_msg.contains("Completed"));
    assert_eq!(sim.quest_log().quests[0].status, QuestStatus::Claimed);

    let save_json = sim.save().to_json();
    let mut loaded = Simulation::load(reg, &SaveGame::from_json(&save_json).unwrap()).unwrap();
    assert_eq!(sim.state_hash(), loaded.state_hash());
}
