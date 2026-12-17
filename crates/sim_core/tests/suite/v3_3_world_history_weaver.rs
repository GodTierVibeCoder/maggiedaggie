use sim_core::content::BiomeKind;
use sim_core::world_history::WorldHistoryLedger;
use sim_core::world_sim::SiteKind;
use sim_core::worldgen::{ContinentSize, OverworldTerrain, generate_world_map_sized};
use sim_core::{GridPos, SaveGame, Simulation, WorldConfig};
use std::path::PathBuf;
use std::time::Instant;

fn content() -> sim_core::ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn v3_3_incremental_history_weaver_matches_full_simulation_and_runs_fast() {
    let reg = content();

    // 1. Stepping 10 years 40 times produces the exact same WorldHistoryLedger, grid, & sites
    // as stepping 400 years at once (deterministic incremental Weaver invariant).
    let (mut grid_inc, mut sites_inc) = generate_world_map_sized(
        77,
        "Willow Ford",
        SiteKind::Village,
        "willow_ford",
        "river_village",
        Some("misty_bamboo_forest".to_string()),
        &reg,
        ContinentSize::Continental,
    );
    let mut led_inc = WorldHistoryLedger::new(77, 400);
    for _ in 0..40 {
        led_inc.step_years(&reg, &mut grid_inc, &mut sites_inc, 10);
    }

    let (mut grid_bulk, mut sites_bulk) = generate_world_map_sized(
        77,
        "Willow Ford",
        SiteKind::Village,
        "willow_ford",
        "river_village",
        Some("misty_bamboo_forest".to_string()),
        &reg,
        ContinentSize::Continental,
    );
    let mut led_bulk = WorldHistoryLedger::new(77, 400);
    let t0 = Instant::now();
    led_bulk.step_years(&reg, &mut grid_bulk, &mut sites_bulk, 400);
    let elapsed_ms = t0.elapsed().as_millis();

    assert_eq!(led_inc, led_bulk, "incremental 10-yr Weaver must match bulk 400-yr run identically");
    assert_eq!(grid_inc, grid_bulk, "etched terrain scars must match identically");
    assert_eq!(sites_inc.len(), sites_bulk.len(), "causal ruin/scar site count must match");
    assert!(elapsed_ms < 500, "400-year history weaving took {elapsed_ms} ms");

    // 2. Verify 150, 400, and 1,000-year spans populate eras, figures, scars, fallen sects, & relics.
    let sim150 = Simulation::new(reg.clone(), WorldConfig { seed: 42, history_years: 150, ..Default::default() }).unwrap();
    let sim400 = Simulation::new(reg.clone(), WorldConfig { seed: 42, history_years: 400, ..Default::default() }).unwrap();
    let sim1000 = Simulation::new(reg, WorldConfig { seed: 42, history_years: 1000, ..Default::default() }).unwrap();
    assert_eq!(sim150.world_state().history.current_year, 150);
    assert_eq!(sim400.world_state().history.current_year, 400);
    assert_eq!(sim1000.world_state().history.current_year, 1000);
    assert!(sim400.world_state().history.eras.len() >= 3);
    assert!(sim400.world_state().history.fallen_sects.len() >= 4);
    assert!(sim400.world_state().history.conflicts.len() >= 5);
    assert!(sim400.world_state().history.relics.len() >= 6);
    assert!(!sim400.world_state().history.blood_feuds.is_empty());

    // All 5 Legends Encyclopedia categories format non-empty entries cleanly.
    for cat in 0..5 {
        assert!(!sim400.world_state().history.encyclopedia_lines(cat).is_empty());
    }
}

#[test]
fn v3_3_causal_ruins_scars_ring_souls_and_item_provenance_work() {
    let reg = content();
    let mut sim = Simulation::new(reg.clone(), WorldConfig { seed: 42, history_years: 400, ..Default::default() }).unwrap();

    // 1. Causal Fallen Sect Ruin & Terrain Scars exist in sites and on the grid.
    let ruin_idx = sim
        .world_state()
        .sites
        .iter()
        .position(|s| s.procedural_tag.as_deref().is_some_and(|t| t.starts_with("causal_ruin:")))
        .expect("400-yr world should spawn causal fallen sect ruins");
    let scar_site = sim
        .world_state()
        .sites
        .iter()
        .find(|s| {
            s.procedural_tag
                .as_deref()
                .is_some_and(|t| t.starts_with("sword_scar_canyon:") || t.starts_with("thunder_crater:"))
        })
        .expect("400-yr world should etch causal terrain scars")
        .clone();
    assert!(
        matches!(
            sim.world_state().grid.get(scar_site.x, scar_site.y),
            OverworldTerrain::SpiritValley | OverworldTerrain::Hills | OverworldTerrain::HighPeaks | OverworldTerrain::Road
        )
    );

    // 2. Travel to the Causal Ruin: spawns Patriarch remains, Lost Manual jade slip, and Relic with ItemHistory!
    if let Some(s) = sim.world_mut().resource_mut::<sim_core::world_sim::WorldState>().sites.get_mut(ruin_idx) {
        s.discovered = true;
    }
    sim.travel_to_site(ruin_idx as u16).unwrap();

    let has_corpse = sim
        .world()
        .iter_entities()
        .any(|e| e.contains::<sim_core::components::Corpse>() && e.get::<sim_core::components::DisplayName>().is_some_and(|n| n.0.contains("Patriarch")));
    assert!(has_corpse, "causal ruin must contain the slain Patriarch's corpse remains");

    let has_manual = sim
        .world()
        .iter_entities()
        .any(|e| e.get::<sim_core::components::ItemInstance>().and_then(|i| i.inscribed_art.as_ref()).is_some());
    assert!(has_manual, "causal ruin must spawn the fallen sect's lost manual jade slip");

    let relic_e = sim
        .world()
        .iter_entities()
        .find(|e| e.get::<sim_core::components::ItemInstance>().and_then(|i| i.history.as_ref()).is_some())
        .map(|e| e.id())
        .expect("causal ruin must contain the Patriarch's provenance relic");
    let desc = sim.describe_item(relic_e);
    assert!(desc.iter().any(|l| l.contains("Provenance: Forged by")), "item inspect missing Provenance: {desc:?}");

    // 3. Historical Ring Soul inherits name/note from WorldHistoryLedger.
    let here = sim.player_pos().unwrap();
    let ring = sim.spawn_item("ancient_soul_ring", here).unwrap();
    let ring_data = sim
        .world()
        .get::<sim_core::components::ItemInstance>(ring)
        .and_then(|i| i.ring_soul.as_ref())
        .expect("ancient_soul_ring must init remnant soul");
    assert!(ring_data.historical_note.is_some(), "historical world should populate ring soul note");

    // 4. Clan Heirloom consecration updates ItemHistory & survives Save/Load identically.
    let player = sim.player().unwrap();
    let sword = sim.spawn_item("spirit_iron_jian", here).unwrap();
    sim.world_mut().entity_mut(sword).remove::<GridPos>();
    sim.world_mut().get_mut::<sim_core::components::Inventory>(player).unwrap().items.push(sword);
    sim.submit(sim_core::Action::ToggleHeirloom(sword));
    sim.advance_until_input();
    let sword_desc = sim.describe_item(sword);
    assert!(sword_desc.iter().any(|l| l.contains("Clan Heirloom")), "heirloom provenance missing: {sword_desc:?}");

    let json = sim.save().to_json();
    let mut loaded = Simulation::load(reg, &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(sim.state_hash(), loaded.state_hash());
    let _ = BiomeKind::Realm;
}
