//! Milestone V3.12: All 4 Walkable/Flyable Immortal Plane Overworlds & Distinct Physics,
//! Living Celestial Ministries/Ancient Clans/Demon Kingdoms, Lower-World Faith Fiefdoms,
//! Physical Ascension Pool Spawns, Millennial Peach Banquet & Vault Heist Rebellion,
//! Usurping the Celestial Emperor, Configurable 1:12–1:60 Time Dilation,
//! Ghost Underworld (*Diyu*) Book of Life & Death Soul Rescue & Same-World Reincarnation.

use sim_core::components::{Cultivation, Persona};
use sim_core::diyu_celestial::{CelestialDiyuAction as C, ImmortalPlaneLaw, PolityKind};
use sim_core::family::{AncestorEntry, ClanState};
use sim_core::nemesis::NemesisBoard;
use sim_core::{Action, CharacterSpec, ContentRegistry, SaveGame, Simulation, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn four_immortal_planes_build_walkable_overworlds_with_distinct_physics_and_polities() {
    let reg = content();
    for law in ImmortalPlaneLaw::ALL {
        assert!(
            reg.worlds.contains_key(law.world_id()),
            "missing immortal world `{}`",
            law.world_id()
        );
    }

    let mut sim = Simulation::new(
        reg,
        WorldConfig {
            seed: 3121,
            character: Some(CharacterSpec {
                scenario: Some("newly_ascended_court_envoy".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    sim.advance_until_input();

    // Every one of the 4 Immortal Worlds builds a full ContinentSize-matched OverworldGrid (`220x140` default)!
    for (idx, law) in ImmortalPlaneLaw::ALL.iter().enumerate() {
        sim.celestial_diyu_action(C::SurveyPlaneOverworldAndPhysics(idx as u8)).unwrap();
        assert_eq!(sim.immortal_state().current_world, law.world_id());
        let ws = sim.world_state();
        assert_eq!(ws.grid.width(), 220);
        assert_eq!(ws.grid.height(), 140);
        assert!(!ws.sites.is_empty());
        assert!(ws.overworld_pos.is_some());
    }
    assert_eq!(sim.celestial_diyu().surveyed_planes.len(), 4);

    // Parleying and provoking Ministries, Ancient Clans & Demon Kingdoms updates SocialGraph & NemesisBoard.
    assert!(sim.celestial_diyu().polities.iter().any(|p| p.kind == PolityKind::CelestialMinistry));
    assert!(sim.celestial_diyu().polities.iter().any(|p| p.kind == PolityKind::AncientImmortalClan));
    assert!(sim.celestial_diyu().polities.iter().any(|p| p.kind == PolityKind::DemonKingdom));

    sim.celestial_diyu_action(C::EngageCelestialPolity(0, false)).unwrap();
    sim.celestial_diyu_action(C::EngageCelestialPolity(2, true)).unwrap();
    assert!(sim.world().resource::<NemesisBoard>().records.iter().any(|r| r.name.contains("Xuanming")));
}

#[test]
fn faith_fiefdoms_ascension_pool_peach_heist_usurpation_dilation_and_diyu_reincarnation() {
    let reg = content();
    let mut sim = Simulation::new(
        reg,
        WorldConfig {
            seed: 3122,
            character: Some(CharacterSpec {
                scenario: Some("newly_ascended_court_envoy".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    sim.advance_until_input();
    let player = sim.player().unwrap();

    // 1. Configurable 1:60 cross-world time dilation accelerates mortal years on seclusion!
    sim.celestial_diyu_action(C::SetCrossWorldTimeDilation(60)).unwrap();
    let years_before = sim.immortal_state().mortal_years_elapsed;
    sim.submit(Action::Seclude(1));
    sim.advance_until_input();
    assert!(
        sim.immortal_state().mortal_years_elapsed >= years_before + 60,
        "1:60 dilation should advance >=60 mortal years in 1 immortal year of seclusion"
    );

    // 2. Faith/Incense Fiefdoms, Ascension Pool spawn, Peach Banquet, Vault Heist & Usurpation.
    sim.celestial_diyu_action(C::EstablishLowerWorldFaithFiefdom).unwrap();
    sim.celestial_diyu_action(C::AttendMillennialPeachBanquet).unwrap();
    sim.celestial_diyu_action(C::MaterializeAtAscensionPool).unwrap();
    assert_eq!(sim.celestial_diyu().ascension_pool_spawns, 1);

    sim.celestial_diyu_action(C::StagePeachAndPillVaultHeist).unwrap();
    assert_eq!(sim.celestial_diyu().vault_heists_staged, 1);
    assert!(sim.immortal_state().celestial_war_active);

    sim.celestial_diyu_action(C::UsurpCelestialEmperor).unwrap();
    assert!(sim.celestial_diyu().is_celestial_emperor);
    assert_eq!(sim.immortal_state().office.as_deref(), Some("empyrean_grand_regent"));

    // 3. Diyu Yellow Springs Book of Life & Death Soul Rescue + Reincarnation with Sealed Memories.
    sim.world_mut().resource_mut::<ClanState>().ancestors.push(AncestorEntry {
        id: 999_001,
        name: "Ancestor Shen Wu".to_string(),
        realm: "Golden Core".to_string(),
        age: 180,
        cause: "Fallen guarding Sword Peak".to_string(),
        epithet: String::new(),
    });
    sim.celestial_diyu_action(C::DescendYellowSpringsSoulRescue).unwrap();
    assert_eq!(sim.celestial_diyu().souls_rescued_book_of_life, 1);
    assert!(sim.celestial_diyu().in_diyu_yellow_springs);

    sim.celestial_diyu_action(C::ReincarnateWithSealedMemories).unwrap();
    assert_eq!(sim.celestial_diyu().reincarnation_cycle, 1);
    assert!(sim.celestial_diyu().sealed_past_life_memories);
    assert_eq!(sim.celestial_diyu().awakened_memory_pct, 25);
    assert_eq!(sim.world().get::<Persona>(player).unwrap().age, 16);
    assert_eq!(sim.world().get::<Cultivation>(player).unwrap().realm, "mortal");

    // 4. Save/Load & Replay state_hash parity.
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(sim.state_hash(), loaded.state_hash());

    let mut rsim = Simulation::new(
        content(),
        WorldConfig {
            seed: 3123,
            character: Some(CharacterSpec {
                scenario: Some("newly_ascended_court_envoy".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    rsim.advance_until_input();
    rsim.celestial_diyu_action(C::EstablishLowerWorldFaithFiefdom).unwrap();
    rsim.celestial_diyu_action(C::AttendMillennialPeachBanquet).unwrap();
    rsim.celestial_diyu_action(C::DescendYellowSpringsSoulRescue).unwrap();
    let log = rsim.replay_log().unwrap().clone();
    let mut replayed = Simulation::replay(content(), &log).unwrap();
    assert_eq!(rsim.state_hash(), replayed.state_hash());
}
