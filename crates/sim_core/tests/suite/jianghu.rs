//! M6 The Jianghu: overworld map & sites, factions (`[[faction]]`), off-screen NPC lives,
//! faction wars & trade, world events (secret realms, tournaments, beast tides, heavenfall),
//! and save/replay completeness.

use sim_core::content::BiomeKind;
use sim_core::world_sim::{WorldState, step_background_days};
use sim_core::{ContentRegistry, SaveGame, Simulation, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn overworld_sites_and_factions_load_and_render_map() {
    let reg = content();
    assert!(reg.factions.contains_key("azure_cloud_sect"));
    assert!(reg.factions.contains_key("black_wind_bandits"));
    assert!(reg.biomes.get("market_town").is_some_and(|b| b.kind == BiomeKind::Settlement));
    assert!(reg.biomes.get("misty_bamboo_forest").is_some_and(|b| b.kind == BiomeKind::Realm));

    let sim = Simulation::new(content(), WorldConfig { seed: 42, ..Default::default() }).unwrap();
    let ws = sim.world_state();
    assert!(ws.sites.len() >= 6, "overworld should expose multiple destinations");
    assert!(ws.factions.len() >= 6);
    assert!(ws.npcs.len() >= 10, "background Jianghu cultivators seeded");
    let map = sim.overworld_ascii_map();
    assert_eq!(map.len(), 5);
    assert!(map.iter().any(|r| r.contains('@')));
}

#[test]
fn travelling_across_sites_preserves_old_site_companions_and_replays() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 77, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let start_zone = sim.zone_name().to_string();
    let start_hash = sim.state_hash();

    // Travel to Green Bamboo Market (site 1), then Azure Cloud Peaks (site 2), then back to 0.
    sim.travel_to_site(1).unwrap();
    assert_eq!(sim.world_state().current_site, 1);
    assert_eq!(sim.zone_name(), "Green Bamboo Market");
    assert!(sim.time().day() >= 2, "overworld travel advances world days");
    let mpos = sim.player_pos().unwrap();
    assert!(mpos.x > 10 && mpos.y > 8, "market landing should place player near central plaza, got {mpos:?}");

    sim.travel_to_site(2).unwrap();
    assert_eq!(sim.zone_name(), "Azure Cloud Peaks");
    let spos = sim.player_pos().unwrap();
    assert!(spos.x > 10 && spos.y > 8, "sect landing should place player near central courtyard, got {spos:?}");

    sim.travel_to_site(0).unwrap();
    assert_eq!(sim.zone_name(), start_zone, "returning restores original site snapshot");

    // Replaying the travel commands reproduces the exact final state.
    let replay_log = sim.replay_log().cloned().unwrap();
    assert_ne!(sim.state_hash(), start_hash);
    let mut replayed = Simulation::replay(content(), &replay_log).unwrap();
    assert_eq!(sim.state_hash(), replayed.state_hash());
}

#[test]
fn background_simulation_runs_lives_trade_wars_and_world_events() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 99, ..Default::default() }).unwrap();
    sim.advance_until_input();

    // Advance 900 background days (~30 simulated years): guarantees breakthroughs, marriages,
    // births, deaths, faction wars/trade shifts, tournaments, beast tides & heavenfalls.
    step_background_days(sim.world_mut(), 900);

    let ws: &WorldState = sim.world_state();
    assert!(ws.last_simulated_day >= 900);
    assert!(ws.npcs.len() > 16, "background births grew NPC roster: {}", ws.npcs.len());
    assert!(ws.npcs.iter().any(|n| !n.alive), "mortal NPCs age and pass away");
    assert!(ws.chronicles.len() >= 10, "history chronicles recorded");
    assert!(!ws.legends.is_empty(), "legends recorded: {:?}", ws.legends);
    assert!(
        ws.chronicles.iter().any(|c| matches!(c.category.as_str(), "Tournament" | "Beast Tide" | "Secret Realm" | "Heavenfall")),
        "world events fired cleanly"
    );

    // Save/load preserves full WorldState identically.
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(sim.state_hash(), loaded.state_hash());
}
