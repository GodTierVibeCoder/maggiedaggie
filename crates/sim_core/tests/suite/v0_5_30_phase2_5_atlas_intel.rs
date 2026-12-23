//! Phase 2.5 (`v0.5.30`) deterministic tests for the 3-Tier Fog-of-Intel World Atlas:
//! 1. Distant supply trains, roving parties & steles start hidden (Tier 0); seeding rumors creates
//!    jittered Tier 1 `?` search circles whose center != true pos while containing true pos.
//! 2. Overworld Divine Sense scales with Cultivation Realm & Pure Soul Tier, applies Nemesis stealth
//!    concealment penalty, and `buy_informant` / `divine_rumor` promote Tier 1 -> Tier 2 cleanly
//!    with full `SaveGame` roundtrip & `Simulation::replay` `state_hash()` parity.

use sim_core::ascension_paths::AscensionPathsState;
use sim_core::atlas_intel::{deterministic_rumor_jitter, resolve_subject_true_pos, stealth_sense_penalty_for_roving};
use sim_core::components::{Cultivation, Qi, Wallet};
use sim_core::nemesis::NemesisBoard;
use sim_core::overworld_map::{RovingKind, RovingParty};
use sim_core::{ContentRegistry, SaveGame, Simulation, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn distant_parties_and_steles_stay_hidden_until_rumored_or_sensed() {
    let reg = content();
    let mut sim = Simulation::new(
        reg,
        WorldConfig {
            seed: 2501,
            biome: Some("river_village".into()),
            ..Default::default()
        },
    )
    .unwrap();
    sim.advance_until_input();

    // Turn 1: zero rumors seeded yet, and distant targets are not pinpointed.
    assert!(sim.atlas_intel().rumors.is_empty());
    let (sense_r, _) = sim.overworld_divine_sense_radius();
    assert_eq!(sense_r, 3, "mortal baseline Overworld Divine Sense should be 3 tiles");

    let (w, h) = sim.world_state().ow_dims();
    let (jx, jy) = deterministic_rumor_jitter(2501, "supply_caravan:1", 0, 50, 50, w, h);
    assert_ne!((jx, jy), (50, 50), "rumor center must be jittered away from true coords");
    assert!((jx - 50).abs().max((jy - 50).abs()) <= 3, "jitter stays inside base_radius");

    // Seeding teahouse rumors adds 1..=2 Tier-1 fuzzy zones without leaking exact coordinates.
    let added = sim.seed_local_atlas_rumors("Willow Ford Teahouse");
    assert!(added >= 1, "expected at least 1 rumor zone seeded from teahouse");
    assert_eq!(sim.seed_local_atlas_rumors("Willow Ford Teahouse"), 0, "idempotent per site/week/source");

    let ws = sim.world_state();
    let dip = sim.diplomacy();
    let eco = sim.ecology();
    for r in &sim.atlas_intel().rumors {
        assert!(!r.pinpointed, "newly heard rumors must start as Tier 1 unverified");
        if let Some((tx, ty, _)) = resolve_subject_true_pos(&r.subject_key, ws, dip, eco) {
            assert_ne!((r.center_x, r.center_y), (tx, ty), "rumor zone center must not leak exact true pos");
            let d = (r.center_x - tx).abs().max((r.center_y - ty).abs());
            assert!(d <= r.base_radius, "true pos ({tx},{ty}) must lie inside search radius {}", r.base_radius);
        }
    }
}

#[test]
fn divine_sense_scaling_stealth_contest_and_informant_pinpoint_replay_parity() {
    let reg = content();
    let mut sim = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 2502,
            biome: Some("market_town".into()),
            ..Default::default()
        },
    )
    .unwrap();
    sim.advance_until_input();

    let (base_r, _) = sim.overworld_divine_sense_radius();
    assert_eq!(base_r, 3);

    // Pure Soul Tier 2 boosts Divine Sense dramatically.
    sim.world_mut().resource_mut::<AscensionPathsState>().soul.soul_tier = 2;
    let (soul_r, soul_lbl) = sim.overworld_divine_sense_radius();
    assert!(soul_r >= 11, "expected Core/Soul T2 sense >= 11, got {soul_r} ({soul_lbl})");

    // Nemesis hunters impose higher stealth concealment than caravans/bandits.
    let nem = sim.world().resource::<NemesisBoard>();
    let p_car = RovingParty { id: 1, kind: RovingKind::Caravan, name: "C".into(), faction: "emerald_market".into(), x: 0, y: 0, goal: (1, 1), cooldown_until_tick: 0 };
    let p_ban = RovingParty { id: 2, kind: RovingKind::BanditRaiders, name: "B".into(), faction: "black_wind_bandits".into(), x: 0, y: 0, goal: (1, 1), cooldown_until_tick: 0 };
    let p_nem = RovingParty { id: 3, kind: RovingKind::NemesisHunter(99), name: "N".into(), faction: "black_wind_bandits".into(), x: 0, y: 0, goal: (1, 1), cooldown_until_tick: 0 };
    assert_eq!(stealth_sense_penalty_for_roving(&p_car, nem), 0);
    assert_eq!(stealth_sense_penalty_for_roving(&p_ban, nem), 2);
    assert!(stealth_sense_penalty_for_roving(&p_nem, nem) >= 4);

    // Reset back to Mortal baseline to test Informant & Divination replay-safe upgrades!
    let mut rsim = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 2503,
            biome: Some("market_town".into()),
            ..Default::default()
        },
    )
    .unwrap();
    rsim.advance_until_input();
    let player = rsim.player().unwrap();
    if let Some(mut w) = rsim.world_mut().get_mut::<Wallet>(player) {
        w.copper = w.copper.max(100);
    }
    if let Some(mut c) = rsim.world_mut().get_mut::<Cultivation>(player) {
        c.realm = "foundation_establishment".to_string();
    }
    if let Some(mut q) = rsim.world_mut().get_mut::<Qi>(player) {
        q.max = q.max.max(60);
        q.current = 60;
    }

    // Seed rumors via replay-safe board discovery (`town_board`).
    rsim.quest_board_action("discover", 0, "town_board").unwrap();
    let rumor_ids: Vec<u32> = rsim.atlas_intel().rumors.iter().map(|r| r.id).collect();
    assert!(!rumor_ids.is_empty(), "town_board discover should seed Atlas rumors");

    let r0 = rumor_ids[0];
    let msg1 = rsim.atlas_intel_action("buy_informant", r0).unwrap();
    assert!(msg1.contains("Informant confirmed"));
    assert!(rsim.atlas_intel().rumors.iter().find(|r| r.id == r0).unwrap().pinpointed);

    if rumor_ids.len() >= 2 {
        let r1 = rumor_ids[1];
        let msg2 = rsim.atlas_intel_action("divine_rumor", r1).unwrap();
        assert!(msg2.contains("Heaven-Sense sweep"));
        assert!(rsim.atlas_intel().rumors.iter().find(|r| r.id == r1).unwrap().pinpointed);
    }

    // SaveGame roundtrip hash parity.
    let save_json = rsim.save().to_json();
    let mut loaded = Simulation::load(reg.clone(), &SaveGame::from_json(&save_json).unwrap()).unwrap();
    assert_eq!(rsim.state_hash(), loaded.state_hash());
    assert_eq!(rsim.atlas_intel().pinpointed_keys, loaded.atlas_intel().pinpointed_keys);

    // Confirm ReplayLog parity on a clean fresh run (without direct world_mut setup).
    let mut clean = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 2504,
            biome: Some("market_town".into()),
            ..Default::default()
        },
    )
    .unwrap();
    clean.advance_until_input();
    clean.quest_board_action("discover", 0, "town_board").unwrap();
    let clean_r0 = clean.atlas_intel().rumors[0].id;
    let _ = clean.atlas_intel_action("buy_informant", clean_r0);
    let log = clean.replay_log().cloned().unwrap();
    let mut replayed = Simulation::replay(reg, &log).unwrap();
    assert_eq!(clean.state_hash(), replayed.state_hash());
}
