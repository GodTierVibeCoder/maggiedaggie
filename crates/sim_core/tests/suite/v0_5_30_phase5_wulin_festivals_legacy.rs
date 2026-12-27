//! Phase 5 (v0.5.30): Grand Wulin Dahui, Four Arts, Festivals & Legacy Caves tests.

use sim_core::components::*;
use sim_core::content::{ContentRegistry, load_mods_dir};
use sim_core::cultivation::crucible::evaluate_crucible;
use sim_core::festivals::{FestivalKind, FestivalState, GhostTradeOffer, active_festival_for_day};
use sim_core::save::SaveGame;
use sim_core::scene_popups::{ScenePopupQueue, VfxEvent};
use sim_core::sim::{Simulation, WorldConfig};
use sim_core::titles_epithets::EarnedTitles;
use sim_core::wulin_assembly::{FiveGreatsTitle, WulinBanquetAction};
use std::path::PathBuf;

fn load_core() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    load_mods_dir(&dir).expect("load mods")
}

fn spawn_phase5_sim(seed: u64) -> Simulation {
    let mut sim = Simulation::new(
        load_core(),
        WorldConfig {
            seed,
            biome: Some("river_village".to_string()),
            ..Default::default()
        },
    )
    .expect("new sim");
    let _ = sim
        .dev_sandbox_action("demo_v053_phase5_wulin_and_legacy", "")
        .expect("setup phase5");
    sim
}

fn find_sid_by_name(sim: &Simulation, name: &str) -> u64 {
    sim.world()
        .iter_entities()
        .find_map(|er| {
            (er.get::<DisplayName>().is_some_and(|d| d.0 == name) && !er.contains::<Dead>())
                .then(|| er.get::<StableId>().map(|s| s.0))
                .flatten()
        })
        .expect("entity by name")
}

#[test]
fn wulin_dahui_peak_assembly_three_phases_and_five_greats() {
    let mut sim = spawn_phase5_sim(5101);
    let player = sim.player().expect("player");

    assert!(!sim.in_wulin_peak());
    sim.enter_wulin_assembly(true).expect("enter peak");
    assert!(sim.in_wulin_peak());

    // Cannot claim Five Greats before prevailing in debate or duel.
    assert!(
        sim.wulin_claim_five_greats(FiveGreatsTitle::EasternSwordSovereign, true)
            .is_err()
    );

    // Phase 1: Banquet poison plot.
    let face_before = sim.jianghu_code().face;
    sim.wulin_banquet_action(WulinBanquetAction::SpotPoisonPlot, true)
        .expect("banquet poison");
    assert!(sim.wulin_assembly().poison_plot_spotted);
    assert!(sim.jianghu_code().face >= face_before + 12);

    // Phase 2: Dao Debate & Cloud-Terrace Peak Duel.
    sim.wulin_dao_debate(true).expect("dao debate");
    assert!(sim.wulin_assembly().debate_done);
    sim.wulin_cloud_duel_bout(true).expect("cloud duel");
    assert!(sim.wulin_assembly().duel_won);

    // Phase 3: Crown Eastern Sword Sovereign & claim Supreme Nine-Yin True Scripture.
    sim.wulin_claim_five_greats(FiveGreatsTitle::EasternSwordSovereign, true)
        .expect("claim five greats");
    assert_eq!(sim.wulin_assembly().assemblies_won, 1);
    assert!(sim.wulin_assembly().pursuit_ambush_armed);
    assert_eq!(
        sim.world()
            .get::<EarnedTitles>(player)
            .and_then(|et| et.active_official.as_deref()),
        Some("eastern_sword_sovereign")
    );
    let has_manual = sim
        .world()
        .get::<Inventory>(player)
        .expect("inv")
        .items
        .iter()
        .any(|&it| {
            sim.world()
                .get::<ItemKind>(it)
                .is_some_and(|k| k.0 == "jiuyin_true_scripture_complete")
        });
    assert!(has_manual, "expected Supreme Nine-Yin True Scripture");
    assert!(
        sim.world()
            .resource::<ScenePopupQueue>()
            .scenes
            .iter()
            .any(|s| s.kind == "wulin_five_greats")
    );

    // Descend back to saved courtyard cleanly.
    sim.exit_wulin_assembly(true).expect("exit peak");
    assert!(!sim.in_wulin_peak());
}

#[test]
fn four_arts_weiqi_guqin_duet_and_persistent_cliff_poem() {
    let mut sim = spawn_phase5_sim(5102);
    let player = sim.player().expect("player");
    let prog_before = sim.world().get::<Cultivation>(player).expect("cult").progress;
    let demon_before = sim.world().get::<Cultivation>(player).expect("cult").heart_demon;

    sim.play_weiqi_match(true).expect("weiqi match");
    assert_eq!(sim.legacy_arts().weiqi_matches_won, 1);
    assert!(sim.world().get::<Cultivation>(player).expect("cult").progress >= prog_before + 35);
    assert!(sim.world().get::<Cultivation>(player).expect("cult").heart_demon < demon_before);

    sim.play_moonlit_guqin_duet(true).expect("guqin duet");
    assert_eq!(sim.legacy_arts().guqin_duets_played, 1);
    assert!(sim.legacy_arts().sonic_sword_resonance_turns >= 20);

    sim.carve_cliff_poem(
        "Mist Over Plum Landing",
        "One frost stroke wakes the quiet bamboo sea.",
        true,
    )
    .expect("carve poem");
    assert_eq!(sim.legacy_arts().carved_poems.len(), 1);
    sim.admire_cliff_poem(0, true).expect("admire poem");
    assert_eq!(sim.legacy_arts().carved_poems[0].admirers, 1);
}

#[test]
fn hidden_sweeper_monk_humble_epiphany_vs_arrogance() {
    let mut sim = spawn_phase5_sim(5103);
    let player = sim.player().expect("player");
    let monk_sid = find_sid_by_name(&sim, "Old Temple Sweeper");

    // Humble greeting grants Dao Mastery, clears Heart Demon, gifts sutra & ceremony popup.
    let dao_before = sim
        .world()
        .get::<DaoMastery>(player)
        .and_then(|d| d.daos.get("sword").copied())
        .unwrap_or(0);
    sim.interact_hidden_sweeper(monk_sid, true, true)
        .expect("humble greeting");
    assert_eq!(sim.legacy_arts().sweeper_epiphanies, 1);
    let dao_after = sim
        .world()
        .get::<DaoMastery>(player)
        .and_then(|d| d.daos.get("sword").copied())
        .unwrap_or(0);
    assert!(dao_after >= dao_before + 25);
    assert!(
        sim.world()
            .resource::<ScenePopupQueue>()
            .scenes
            .iter()
            .any(|s| s.kind == "sweeper_epiphany")
    );
    // Second humble greeting politely declines duplicate gift.
    assert!(sim.interact_hidden_sweeper(monk_sid, true, true).is_err());

    // Arrogant dismissal costs Face (-6).
    let face_before = sim.jianghu_code().face;
    sim.interact_hidden_sweeper(monk_sid, false, true)
        .expect("dismissive greeting");
    assert_eq!(sim.jianghu_code().face, face_before - 6);
}

#[test]
fn calendar_festivals_mid_autumn_crucible_and_ghost_market() {
    assert_eq!(active_festival_for_day(14), Some(FestivalKind::LanternYuanxiao));
    assert_eq!(active_festival_for_day(44), Some(FestivalKind::Qingming));
    assert_eq!(active_festival_for_day(74), Some(FestivalKind::MidAutumnZhongqiu));
    assert_eq!(active_festival_for_day(104), Some(FestivalKind::GhostZhongyuan));
    assert_eq!(active_festival_for_day(2), None);

    let mut sim = spawn_phase5_sim(5104);
    let player = sim.player().expect("player");

    // Verify Mid-Autumn adds +15 to Crucible weather/season score.
    sim.world_mut().resource_mut::<FestivalState>().festival_override =
        Some(FestivalKind::LanternYuanxiao);
    let base_rep = evaluate_crucible(sim.world(), player);
    sim.world_mut().resource_mut::<FestivalState>().festival_override =
        Some(FestivalKind::MidAutumnZhongqiu);
    let moon_rep = evaluate_crucible(sim.world(), player);
    assert_eq!(
        moon_rep.weather_season_bonus,
        base_rep.weather_season_bonus + 15
    );

    sim.festival_release_lantern(true).expect("lantern");
    sim.festival_qingming_offering(true).expect("qingming");
    sim.festival_mid_autumn_toast(true).expect("mid autumn");
    assert_eq!(sim.festivals().lanterns_released, 1);
    assert_eq!(sim.festivals().qingming_offerings, 1);
    assert_eq!(sim.festivals().mid_autumn_toasts, 1);

    // Ghost Market trades lifespan/karma/face for forbidden relics.
    let age_before = sim.world().get::<Persona>(player).expect("persona").age;
    let karma_before = sim.world().get::<Cultivation>(player).expect("cult").karma;
    let face_before = sim.jianghu_code().face;
    sim.festival_ghost_market_trade(GhostTradeOffer::NetherMoonPill, true)
        .expect("nether pill");
    sim.festival_ghost_market_trade(GhostTradeOffer::GhostMistTalisman, true)
        .expect("mist talisman");
    sim.festival_ghost_market_trade(GhostTradeOffer::StolenFragmentScroll, true)
        .expect("stolen scroll");
    assert_eq!(sim.world().get::<Persona>(player).expect("persona").age, age_before + 5);
    assert_eq!(sim.world().get::<Cultivation>(player).expect("cult").karma, karma_before - 15);
    assert_eq!(sim.jianghu_code().face, face_before - 12);
    assert_eq!(sim.festivals().ghost_trades_made, 3);
}

#[test]
fn chuan_gong_and_inheritance_cave_legacy_transfer() {
    let mut sim = spawn_phase5_sim(5105);
    let player = sim.player().expect("player");
    let disc_sid = find_sid_by_name(&sim, "Disciple Lin Yue");
    let disc_e = sim.entity_by_id(StableId(disc_sid)).expect("disc ent");

    let age_before = sim.world().get::<Persona>(player).expect("persona").age;
    let dhp_before = sim.world().get::<Health>(disc_e).expect("disc hp").max;
    sim.impart_chuan_gong(disc_sid, true).expect("chuan gong");
    assert_eq!(sim.world().get::<Persona>(player).expect("persona").age, age_before + 10);
    assert_eq!(sim.world().get::<Health>(disc_e).expect("disc hp").max, dhp_before + 25);
    assert_eq!(sim.legacy_arts().chuan_gong_history.len(), 1);

    // Seal & unseal Inheritance Cave.
    sim.carve_inheritance_cave("Guard the lanterns, trust your blade.", true)
        .expect("carve cave");
    assert_eq!(sim.legacy_arts().inheritance_caves.len(), 1);
    sim.claim_inheritance_cave(0, true).expect("claim cave");
    assert!(sim.legacy_arts().inheritance_caves[0].claimed_by.is_some());
    assert!(
        sim.world()
            .resource::<ScenePopupQueue>()
            .vfx
            .iter()
            .any(|v| matches!(v, VfxEvent::CellBurst { motif, .. } if motif == "festival_lantern_chime"))
    );
}

#[test]
fn phase5_save_load_and_replay_parity() {
    let mut sim = spawn_phase5_sim(5106);
    sim.play_weiqi_match(true).expect("weiqi");
    sim.festival_release_lantern(true).expect("lantern");
    sim.carve_cliff_poem("River Echo", "Still water splits a descending moon.", true)
        .expect("poem");
    sim.carve_inheritance_cave("Leave no regret behind.", true)
        .expect("cave");

    let snap = sim.save();
    let json = serde_json::to_string(&snap).expect("serialize");
    let parsed: SaveGame = serde_json::from_str(&json).expect("deserialize");
    let loaded = Simulation::load(load_core(), &parsed).expect("load");
    assert_eq!(loaded.wulin_assembly(), sim.wulin_assembly());
    assert_eq!(loaded.festivals(), sim.festivals());
    assert_eq!(loaded.legacy_arts(), sim.legacy_arts());

    let rsim = Simulation::new(
        load_core(),
        WorldConfig {
            seed: 5107,
            biome: Some("river_village".to_string()),
            ..Default::default()
        },
    )
    .expect("fresh sim");
    let log = rsim.replay_log().expect("replay log").clone();
    let replayed = Simulation::replay(load_core(), &log).expect("replay ok");
    assert_eq!(replayed.wulin_assembly(), rsim.wulin_assembly());
    assert_eq!(replayed.festivals(), rsim.festivals());
    assert_eq!(replayed.legacy_arts(), rsim.legacy_arts());
}
