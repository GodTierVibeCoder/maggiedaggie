//! Milestone V2.9: Corrupt Heavenly Court Bureaucracy, Censorate Audits,
//! Cross-World Ancestral Incense Smuggling, Newly Ascended Envoy Scenario,
//! and Complete 24x24 Pixel-Art Overworld Terrain/Landmark Sprites & Banners.

use sim_core::components::{BuildKind, Cultivation, CreatureKind, Qi, SpiritTablet};
use sim_core::immortal::CourtCorruptionAction as C;
use sim_core::nemesis::{NemesisBoard, NemesisStatus};
use sim_core::social::Reputation;
use sim_core::worldgen::OverworldTerrain;
use sim_core::{Action, CharacterSpec, ContentRegistry, GridPos, SaveGame, Simulation, WorldConfig};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn newly_ascended_court_envoy_starts_in_heaven_with_office_and_stored_mortal_plane() {
    let sim = Simulation::new(
        content(),
        WorldConfig {
            seed: 42,
            character: Some(CharacterSpec {
                scenario: Some("newly_ascended_court_envoy".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    let ov = sim.immortal_overview();
    assert!(ov.ascended);
    assert_eq!(sim.immortal_state().current_world, "jade_cloud_heaven");
    assert_eq!(sim.immortal_state().office.as_deref(), Some("thunder_patrol_envoy"));
    assert_eq!(ov.time_ratio, 12);
    assert!(sim.immortal_state().stored_planes.contains_key("mortal_jianghu"));
}

#[test]
fn corrupt_bureaucracy_rigs_tribulations_smites_nemeses_and_triggers_censorate_audits() {
    let reg = content();
    let mut sim = Simulation::new(
        reg,
        WorldConfig {
            seed: 77,
            character: Some(CharacterSpec {
                scenario: Some("newly_ascended_court_envoy".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();

    // Pass celestial exam & claim Rank 2 Jade Ledger Attendant.
    sim.take_celestial_exam().unwrap();
    sim.claim_court_office("jade_ledger_scribe").unwrap();

    // Setup foul mortal reputation/karma so WhitewashOwnKarma has visible effect.
    let p = sim.player().unwrap();
    sim.world_mut().get_mut::<Cultivation>(p).unwrap().karma = -35;
    sim.world_mut().get_mut::<Cultivation>(p).unwrap().heart_demon = 25;
    sim.world_mut().resource_mut::<Reputation>().add("willow_ford", -20);

    sim.court_corruption_action(C::BlessKinTribulation).unwrap();
    assert_eq!(sim.immortal_state().tribulation_blessings, 1);

    let before_hd = sim.world().get::<Cultivation>(p).unwrap().heart_demon;
    sim.court_corruption_action(C::OrbitalSmiteNemesis(0)).unwrap();
    assert!(sim.world().get::<Cultivation>(p).unwrap().heart_demon < before_hd);
    assert!(
        sim.world()
            .resource::<NemesisBoard>()
            .records
            .iter()
            .any(|r| r.status == NemesisStatus::Slain),
        "Orbital smite must slay top Nemesis record"
    );

    sim.court_corruption_action(C::WhitewashOwnKarma).unwrap();
    assert!(sim.world().get::<Cultivation>(p).unwrap().karma >= 0);
    assert_eq!(sim.world().resource::<Reputation>().get("willow_ford"), 0);

    // Framing a mortal sect yields 1 Immortal Jade kickback & opens Censorate Audit at >= 50 evidence.
    let jade_before = sim.wallet(p).unwrap().immortal_jade;
    sim.court_corruption_action(C::PlantFabricatedBounty(0)).unwrap();
    assert_eq!(sim.wallet(p).unwrap().immortal_jade, jade_before + 1);
    assert!(sim.immortal_state().pending_audit);

    // Censorate Audit countermeasures: Bribe -> Burn -> Frame -> Defy.
    sim.court_corruption_action(C::BribeCensorAuditor).unwrap();
    assert!(!sim.immortal_state().pending_audit);

    sim.world_mut().get_mut::<Qi>(p).unwrap().current = 20;
    sim.court_corruption_action(C::BurnJadeLedgers).unwrap();
    assert_eq!(sim.immortal_state().corruption_evidence, 5);

    sim.court_corruption_action(C::FrameRivalOfficial).unwrap();
    assert_eq!(sim.immortal_state().corruption_evidence, 0);

    sim.court_corruption_action(C::DefyAuditSquad).unwrap();
    assert!(
        sim.world()
            .iter_entities()
            .any(|e| e.get::<CreatureKind>().is_some_and(|k| k.0 == "censorate_inquisitor")),
        "Defying warrant must spawn Censorate Inquisitors"
    );

    // Promote to Rank 6 Imperial Censor and extort corrupt officials cleanly.
    sim.world_mut().get_mut::<Cultivation>(p).unwrap().realm = "heaven_immortal".to_string();
    sim_core::cultivation::recompute_stats(sim.world_mut(), p);
    sim.world_mut().resource_mut::<sim_core::immortal::ImmortalState>().merit = 250;
    sim.claim_court_office("imperial_censor").unwrap();
    let jade_pre_extort = sim.wallet(p).unwrap().immortal_jade;
    sim.court_corruption_action(C::ExtortCorruptLords).unwrap();
    assert_eq!(sim.wallet(p).unwrap().immortal_jade, jade_pre_extort + 1);
    assert_eq!(sim.immortal_state().corruption_evidence, 0);
}

#[test]
fn cross_world_smuggled_altar_jade_delivers_high_stone_on_mortal_incense() {
    let reg = content();
    let mut sim = Simulation::new(
        reg,
        WorldConfig {
            seed: 91,
            character: Some(CharacterSpec {
                scenario: Some("newly_ascended_court_envoy".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();

    sim.court_corruption_action(C::SmuggleAltarJade).unwrap();
    sim.court_corruption_action(C::SmuggleAltarScripture).unwrap();
    assert!(sim.immortal_state().smuggled_altar_blessings >= 2);

    sim.travel_world("mortal_jianghu").unwrap();
    let p = sim.player().unwrap();
    let tab_pos = sim.player_pos().unwrap();
    let _ = sim_core::oaths::enshrine_spirit_tablet(sim.world_mut(), p);
    let tablet = sim
        .world()
        .iter_entities()
        .find(|e| e.contains::<SpiritTablet>() && e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(tab_pos) <= 1))
        .expect("enshrined Spirit Tablet")
        .id();

    let high_before = sim.wallet(p).unwrap().high_stones;
    sim.world_mut().get_mut::<sim_core::components::Wallet>(p).unwrap().copper = 100;
    sim.submit(Action::OfferIncense(tablet));
    sim.advance();
    assert!(sim.wallet(p).unwrap().high_stones > high_before);
}

#[test]
fn overworld_pixel_art_tiles_landmarks_dongfu_and_roving_sprites_resolve_cleanly() {
    let mut codes = BTreeSet::new();
    for t in [
        OverworldTerrain::Plains,
        OverworldTerrain::BambooForest,
        OverworldTerrain::SpiritMarsh,
        OverworldTerrain::River,
        OverworldTerrain::DeepWater,
        OverworldTerrain::Hills,
        OverworldTerrain::HighPeaks,
        OverworldTerrain::SnowPeaks,
        OverworldTerrain::SpiritValley,
        OverworldTerrain::Road,
    ] {
        assert!(codes.insert(t.tile_code()), "duplicate overworld tile code");
        assert!(t.sprite().starts_with("ow_"));
    }
    assert_eq!(codes.len(), 10);

    let mut sim = Simulation::new(content(), WorldConfig { seed: 42, ..Default::default() }).unwrap();
    // Mark a Dongfu parcel away from site 0 so its estate sprite renders in Overworld overlays.
    let ppos = sim.player_pos().unwrap();
    let adj = GridPos::new(ppos.x + 1, ppos.y);
    let _ = sim.construct_dongfu(adj, BuildKind::HerbPlot);
    let (sx, sy) = (sim.world_state().sites[0].x, sim.world_state().sites[0].y);
    sim.world_mut()
        .resource_mut::<sim_core::world_sim::WorldState>()
        .dongfu_parcels
        .push((sx + 2, sy, 1));

    sim.enter_overworld().unwrap();
    let views = sim.overlay_views();
    assert!(
        views.iter().any(|v| v.sprite.as_deref() == Some("ow_village") && v.banner.is_some()),
        "expected ow_village landmark sprite & banner: {views:#?}"
    );
    assert!(
        views.iter().any(|v| v.sprite.as_deref() == Some("ow_dongfu_estate")),
        "expected ow_dongfu_estate sprite in explored Overworld overlays"
    );
}

#[test]
fn v2_9_court_corruption_save_and_replay_preserve_state_hash() {
    let reg = content();
    let mut sim = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 55,
            character: Some(CharacterSpec {
                scenario: Some("newly_ascended_court_envoy".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();

    sim.take_celestial_exam().unwrap();
    sim.court_corruption_action(C::BlessKinTribulation).unwrap();
    sim.court_corruption_action(C::SmuggleAltarJade).unwrap();
    sim.court_corruption_action(C::BurnJadeLedgers).unwrap();
    sim.submit(Action::Wait);
    sim.advance();

    let save = sim.save();
    let json = save.to_json();
    let mut loaded = Simulation::load(reg.clone(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), sim.state_hash());

    let log = sim.replay_log().unwrap().clone();
    let mut replayed = Simulation::replay(reg, &log).unwrap();
    assert_eq!(replayed.state_hash(), sim.state_hash());
}
