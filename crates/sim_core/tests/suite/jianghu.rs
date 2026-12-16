//! M6 The Jianghu: overworld map & sites, factions (`[[faction]]`), off-screen NPC lives,
//! faction wars & trade, world events (secret realms, tournaments, beast tides, heavenfall),
//! and save/replay completeness.

use sim_core::content::BiomeKind;
use sim_core::world_sim::{WorldState, step_background_days};
use sim_core::{Action, ContentRegistry, Direction, GridPos, SaveGame, Simulation, WorldConfig};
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

#[test]
fn overland_edge_walking_crosses_wilderness_into_market_town_and_saves() {
    assert_eq!(sim_core::systems::TICKS_PER_DAY, 960);
    let mut sim = Simulation::new(content(), WorldConfig { seed: 42, ..Default::default() }).unwrap();
    sim.advance_until_input();
    assert_eq!(sim.world_state().player_overworld_pos(), (1, 2));

    // Stepping 300 turns still stays inside Day 1 under slower 960-tick days.
    sim.world_mut().resource_mut::<sim_core::systems::GameTime>().ticks = 300;
    assert_eq!(sim.time().day(), 1);
    sim.world_mut().resource_mut::<sim_core::systems::GameTime>().ticks = 0;

    // Walk east off the village outer border (w - 2 -> w - 1) into overland wilderness [2,2].
    let (w, h) = (sim.tile_map().width(), sim.tile_map().height());
    let player = sim.player().unwrap();
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = GridPos::new(w - 2, h / 2);
    sim.refresh_vision();
    sim.submit(Action::Move(Direction::E));
    sim.advance_until_input();

    assert_eq!(sim.world_state().player_overworld_pos(), (2, 2));
    assert_eq!(sim.world_state().overworld_pos, Some((2, 2)));
    assert!(sim.zone_name().contains("[2,2]"), "expected wilderness tile name, got {}", sim.zone_name());
    let arrived_wilds = sim.player_pos().unwrap();
    assert!(arrived_wilds.x <= 4, "expected western arrival in wilderness, got {arrived_wilds:?}");
    assert!(sim.time().ticks >= 480, "half-day overland walk should advance ticks");

    // Walk east off wilderness [2,2] into Green Bamboo Market [3,2].
    let (ww, wh) = (sim.tile_map().width(), sim.tile_map().height());
    let player = sim.player().unwrap();
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = GridPos::new(ww - 2, wh / 2);
    sim.refresh_vision();
    sim.submit(Action::Move(Direction::E));
    sim.advance_until_input();

    assert_eq!(sim.world_state().player_overworld_pos(), (3, 2));
    assert_eq!(sim.world_state().overworld_pos, None);
    assert_eq!(sim.zone_name(), "Green Bamboo Market");
    let arrived_mkt = sim.player_pos().unwrap();
    assert!(arrived_mkt.x <= 4, "expected western arrival at market town, got {arrived_mkt:?}");

    // Walk back west into [2,2] wilderness and verify save/load preserves everything cleanly.
    let (mw, mh) = (sim.tile_map().width(), sim.tile_map().height());
    let player = sim.player().unwrap();
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = GridPos::new(1, mh / 2);
    sim.refresh_vision();
    sim.submit(Action::Move(Direction::W));
    sim.advance_until_input();
    assert_eq!(sim.world_state().player_overworld_pos(), (2, 2));
    assert!(sim.player_pos().unwrap().x >= mw - 5);

    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(sim.state_hash(), loaded.state_hash());
}

#[test]
fn overland_walk_replay_and_slower_days_are_deterministic() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 88, ..Default::default() }).unwrap();
    sim.advance_until_input();
    sim.walk_overland(1, 0).unwrap();
    assert_eq!(sim.world_state().player_overworld_pos(), (2, 2));
    assert_eq!(sim.time().ticks, 480);
    assert_eq!(sim.time().day(), 1);

    sim.walk_overland(1, 0).unwrap();
    assert_eq!(sim.world_state().player_overworld_pos(), (3, 2));
    assert_eq!(sim.zone_name(), "Green Bamboo Market");
    assert_eq!(sim.time().ticks, 960);
    assert_eq!(sim.time().day(), 2);

    let log = sim.replay_log().cloned().unwrap();
    let mut replayed = Simulation::replay(content(), &log).unwrap();
    assert_eq!(sim.state_hash(), replayed.state_hash());
}
