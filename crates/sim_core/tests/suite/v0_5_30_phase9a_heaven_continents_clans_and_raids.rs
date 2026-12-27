use sim_core::components::{Cultivation, CurrencyKind, Health, MultiTileFootprint, Wallet};
use sim_core::content::load_mods_dir;
use sim_core::diyu_celestial::CelestialDiyuState;
use sim_core::heaven_court_depth::{
    HeavenCourtAction, IMMORTAL_CLANS, MortalDescentMode, build_full_immortal_continent,
    clans_for_plane,
};
use sim_core::immortal::ImmortalState;
use sim_core::world_sim::WorldState;
use sim_core::worldgen::ContinentSize;
use sim_core::{Simulation, WorldConfig};
use std::path::Path;

fn make_sim(seed: u64, size: ContinentSize) -> Simulation {
    let reg = load_mods_dir(Path::new("../../mods")).expect("load mods");
    Simulation::new(
        reg,
        WorldConfig {
            seed,
            continent_size: size,
            ..Default::default()
        },
    )
    .expect("create sim")
}

#[test]
fn full_scale_immortal_continents_and_16_mystical_clans() {
    let reg = load_mods_dir(Path::new("../../mods")).expect("load mods");
    assert_eq!(IMMORTAL_CLANS.len(), 16, "4 mystical clans per Immortal plane");

    for world_id in [
        "jade_cloud_heaven",
        "star_iron_battlefield",
        "eternal_night_nether_heaven",
        "empyrean_court_capital",
    ] {
        let clans = clans_for_plane(world_id);
        assert_eq!(clans.len(), 4, "{world_id} must have 4 mystical clans");

        let ws = build_full_immortal_continent(42, world_id, &reg, ContinentSize::Continental);
        assert_eq!(ws.grid.width(), 220);
        assert_eq!(ws.grid.height(), 140);
        assert!(ws.sites.len() >= 5, "{world_id} should have citadel + 4 clan seats");
        assert!(ws.npcs.len() >= 24, "{world_id} should have 24+ Immortal NPCs");
        for tpl in clans {
            assert!(ws.factions.contains_key(tpl.id), "missing clan {}", tpl.id);
        }
    }

    let grand = build_full_immortal_continent(99, "jade_cloud_heaven", &reg, ContinentSize::Grand);
    assert_eq!(grand.grid.width(), 300);
    assert_eq!(grand.grid.height(), 180);
}

#[test]
fn clan_heritages_phoenix_revive_and_apex_boss_footprint() {
    let mut sim = make_sim(101, ContinentSize::Compact);
    let player = sim.controlled_creature().expect("player");
    let hp_before = sim.world().get::<Health>(player).unwrap().max;

    // Earn standing (+40) before claiming clan heritage (no free shortcut skip).
    sim.world_mut().resource_mut::<sim_core::social::Reputation>().add("imm_clan_phoenix_zhuque", 45);
    let msg = sim
        .heaven_court_action(HeavenCourtAction::ClaimClanHeritage("imm_clan_phoenix_zhuque".to_string()))
        .expect("claim phoenix heritage");
    assert!(msg.contains("Phoenix Nirvana Flame"));
    let hp_after = sim.world().get::<Health>(player).unwrap().max;
    assert!(hp_after >= hp_before + 100);

    // Phoenix Nirvana auto-revives a lethal hit once.
    sim.world_mut().get_mut::<Health>(player).unwrap().current = 0;
    assert!(sim_core::heaven_court_depth::try_phoenix_nirvana_revive(sim.world_mut(), player));
    assert!(sim.world().get::<Health>(player).unwrap().current > 0);
    assert!(!sim_core::heaven_court_depth::try_phoenix_nirvana_revive(sim.world_mut(), player));

    // Spawn 2x2 Apex Boss.
    sim.heaven_court_action(HeavenCourtAction::SpawnPlanarApexBoss)
        .expect("spawn apex boss");
    let has_2x2 = sim
        .world()
        .iter_entities()
        .any(|e| e.get::<MultiTileFootprint>().is_some_and(|fp| fp.width == 2 && fp.height == 2));
    assert!(has_2x2, "planar apex boss must use 2x2 footprint");
}

#[test]
fn exam_dossiers_fengshen_shrines_and_avatar_descent() {
    let mut sim = make_sim(202, ContinentSize::Compact);
    let player = sim.controlled_creature().expect("player");
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "true_immortal".to_string();
    sim.world_mut().get_mut::<Wallet>(player).unwrap().add(CurrencyKind::ImmortalSpiritJade, 5);
    sim.world_mut().resource_mut::<ImmortalState>().ascended = true;
    sim.world_mut().resource_mut::<ImmortalState>().merit = 100;

    // 2-Stage Celestial Exam
    sim.heaven_court_action(HeavenCourtAction::StartTwoStageCelestialExam).unwrap();
    sim.heaven_court_action(HeavenCourtAction::AnswerCelestialDisputation(0)).unwrap();
    sim.heaven_court_action(HeavenCourtAction::AnswerCelestialDisputation(1)).unwrap();
    sim.heaven_court_action(HeavenCourtAction::AnswerCelestialDisputation(2)).unwrap();
    assert_eq!(sim.heaven_depth().exam_stage, 2);
    // Defeat the Examiner Guard legitimately before completing Stage 2.
    if let Some(dsid) = sim.heaven_depth().exam_duel_sid {
        let de = sim
            .world()
            .iter_entities()
            .find(|e| e.get::<sim_core::components::StableId>().is_some_and(|s| s.0 == dsid))
            .map(|e| e.id());
        if let Some(ent) = de {
            sim.world_mut().entity_mut(ent).insert(sim_core::components::Dead);
        }
    }
    sim.heaven_court_action(HeavenCourtAction::CompleteExamDuel).unwrap();
    assert_eq!(sim.heaven_depth().exam_stage, 3);
    assert!(sim.immortal_state().merit >= 200);

    // Censorate Dossier -> Inspect -> Extort -> Impeach
    sim.heaven_court_action(HeavenCourtAction::CensorInspectDossier(0)).unwrap();
    sim.heaven_court_action(HeavenCourtAction::CensorExtortLord(0)).unwrap();
    sim.heaven_court_action(HeavenCourtAction::CensorImpeachAndSeizeOffice(0)).unwrap();
    assert_eq!(sim.immortal_state().office.as_deref(), Some("jade_ledger_scribe"));

    // Fengshen appointment
    sim.heaven_court_action(HeavenCourtAction::AppointFengshenKin {
        office_id: "thunder_patrol_envoy".to_string(),
        kin_idx: 0,
    })
    .unwrap();
    assert_eq!(sim.heaven_depth().fengshen_appointments.len(), 1);

    // Mortal Faith Shrine & Golden-Body Shield
    sim.heaven_court_action(HeavenCourtAction::ConsecrateMortalSiteShrine(0)).unwrap();
    assert_eq!(sim.world().resource::<CelestialDiyuState>().faith_fiefdoms, 1);
    sim.heaven_court_action(HeavenCourtAction::SpendXianghuoPower(0)).unwrap();
    let rem = sim_core::heaven_court_depth::absorb_faith_shield(sim.world_mut(), player, 100);
    assert_eq!(rem, 0);
    assert_eq!(sim.heaven_depth().faith_shield_hp, 80);

    // Avatar vs True-Body Descent round-trip
    sim.dev_sandbox_action("demo_phase9_heaven", "").unwrap();
    assert_eq!(sim.immortal_state().current_world, "jade_cloud_heaven");
    assert_eq!(sim.world().resource::<WorldState>().grid.width(), 80);
    sim.heaven_court_action(HeavenCourtAction::DescendToMortalJianghu { as_avatar: true }).unwrap();
    assert!(matches!(sim.heaven_depth().descent_mode, MortalDescentMode::LowerRealmAvatar { .. }));
    let p_now = sim.controlled_creature().unwrap();
    assert_eq!(sim.world().get::<Cultivation>(p_now).unwrap().realm, "tribulation_transcendence");
    sim.heaven_court_action(HeavenCourtAction::AscendBackFromMortalVisit).unwrap();
    let p_back = sim.controlled_creature().unwrap();
    assert_eq!(sim.world().get::<Cultivation>(p_back).unwrap().realm, "true_immortal");
}

#[test]
fn yaochi_heist_and_lingxiao_gauntlet_maps_round_trip() {
    let mut sim = make_sim(303, ContinentSize::Compact);
    sim.dev_sandbox_action("demo_phase9_heaven", "").unwrap();

    sim.heaven_court_action(HeavenCourtAction::EnterYaochiBaguaHeistMap).unwrap();
    assert!(sim.heaven_depth().active_raid.is_some());
    assert!(sim.zone_name().contains("Yaochi"));
    sim.heaven_court_action(HeavenCourtAction::LootCelestialVaultFixture).unwrap();
    assert_eq!(sim.heaven_depth().yaochi_heists_won, 1);
    sim.heaven_court_action(HeavenCourtAction::ExitCelestialRaidMap).unwrap();
    assert!(sim.heaven_depth().active_raid.is_none());

    sim.heaven_court_action(HeavenCourtAction::EnterLingxiaoThroneGauntlet).unwrap();
    assert!(sim.zone_name().contains("Lingxiao"));
    sim.heaven_court_action(HeavenCourtAction::ExitCelestialRaidMap).unwrap();
    assert!(sim.heaven_depth().active_raid.is_none());

    // Save / load preserves HeavenCourtDepthState cleanly.
    let json = sim.save().to_json();
    let loaded = sim_core::SaveGame::from_json(&json).expect("deserialize");
    assert_eq!(loaded.heaven_depth.yaochi_heists_won, 1);
}
