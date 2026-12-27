//! v0.5.30 Pillar 2: World Atlas Choreography, Omen Pins & Cartographers verification:
//! - divine_atlas_omens projects deterministic amber Omen Pins & prunes expired ones
//! - buy_province_chart debits via pay_copper_value and marks province charted + landmarks revealed
//! - AtlasIntelState::omen_pins survives SaveGame roundtrip

use sim_core::atlas_intel::{ATLAS_PROVINCES, AtlasOmenPin};
use sim_core::components::Wallet;
use sim_core::content::load_mods_dir;
use sim_core::save::SaveGame;
use sim_core::sim::{Simulation, WorldConfig};
use std::path::Path;

fn make_sim(seed: u64) -> Simulation {
    let reg = load_mods_dir(Path::new("../../mods")).expect("load core mods");
    Simulation::new(
        reg,
        WorldConfig {
            seed,
            biome: Some("market_town".to_string()),
            ..Default::default()
        },
    )
    .expect("sim init")
}

#[test]
fn pillar2_divine_omens_project_and_expire_cleanly() {
    let mut sim = make_sim(6201);
    // Insert an expired pin first to verify pruning.
    sim.world_mut()
        .resource_mut::<sim_core::atlas_intel::AtlasIntelState>()
        .omen_pins
        .push(AtlasOmenPin {
            id: 99,
            kind: "meteor".to_string(),
            label: "Stale Meteor".to_string(),
            x: 10,
            y: 10,
            expires_day: 0,
        });
    // Advance day to 2 so expires_day 0 is strictly expired.
    sim.world_mut().resource_mut::<sim_core::systems::GameTime>().ticks =
        sim_core::systems::TICKS_PER_DAY * 2;

    let msg = sim.atlas_intel_action("divine_omens", 0).expect("divine omens");
    assert!(msg.contains("Omen Pin"), "unexpected msg: {msg}");
    let pins_len = {
        let pins = &sim.atlas_intel().omen_pins;
        assert!(!pins.is_empty(), "should project at least 1 omen pin");
        assert!(pins.iter().all(|p| p.label != "Stale Meteor"), "expired pin must be pruned");
        pins.len()
    };

    let json = sim.save().to_json();
    let loaded = SaveGame::from_json(&json).expect("load save");
    assert_eq!(loaded.atlas_intel.omen_pins.len(), pins_len);
}

#[test]
fn pillar2_buy_province_chart_debits_wallet_and_charts_province() {
    let mut sim = make_sim(6202);
    let player = sim.player().unwrap();
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
        w.copper = 0;
        w.low_stones = 0;
        w.mid_stones = 0;
        w.high_stones = 0;
        w.immortal_jade = 0;
    }
    assert!(
        sim.atlas_intel_action("buy_province_chart", 1).is_err(),
        "must fail without 65c equivalent"
    );

    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
        w.receive_copper_value(100);
    }
    let msg = sim
        .atlas_intel_action("buy_province_chart", 1)
        .expect("buy chart with silver/copper");
    assert!(msg.contains("Chart (-65c)"), "unexpected msg: {msg}");
    let pid = ATLAS_PROVINCES[1].id();
    assert!(sim.atlas_intel().charted_provinces.contains(pid));
    assert_eq!(
        sim.world().get::<Wallet>(player).unwrap().total_copper_value(),
        35
    );
}
