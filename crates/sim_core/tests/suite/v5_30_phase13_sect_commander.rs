//! Phase 13 (`v0.5.30`): Sect Commander HUD, 5 Governance Windows & Direct Embody Any Disciple tests.

use sim_core::components::{DirectPlayerControl, StableId};
use sim_core::sect::{ColonistAi, SectState};
use sim_core::sect_commander::{SectLawDoctrine, tick_sect_commander};
use sim_core::systems::{GameTime, TICKS_PER_DAY};
use sim_core::{ContentRegistry, GridPos, SaveGame, Simulation, TileMap};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn courtyard() -> TileMap {
    TileMap::from_ascii(&[
        "###################",
        "#.................#",
        "#.................#",
        "#.................#",
        "#.................#",
        "#.................#",
        "#.................#",
        "###################",
    ])
}

#[test]
fn phase13_embody_any_disciple_and_return_to_commander() {
    let reg = content();
    let mut sim = Simulation::with_map(reg, 1301, "weeping_jade_caverns", courtyard()).unwrap();
    let patriarch = sim.spawn_creature("wanderer", GridPos::new(5, 3), true).unwrap();
    let patriarch_sid = sim.world().get::<StableId>(patriarch).unwrap().0;

    sim.found_sect(Some("Cloud Sword Sect".to_string())).unwrap();
    sim.world_mut().resource_mut::<SectState>().spirit_stones = 100;
    sim.recruit_outer_disciple().unwrap();
    sim.recruit_outer_disciple().unwrap();

    let disc_sids: Vec<u64> = sim
        .world()
        .iter_entities()
        .filter(|e| e.contains::<ColonistAi>() && e.get::<StableId>().is_some_and(|s| s.0 != patriarch_sid))
        .filter_map(|e| e.get::<StableId>().map(|s| s.0))
        .collect();
    assert!(disc_sids.len() >= 2);
    let d1 = disc_sids[0];
    let d2 = disc_sids[1];

    // Switch to Sect Commander cursor mode.
    sim.return_to_sect_commander().unwrap();
    assert!(sim.is_sect_mode());
    assert_eq!(sim.world().resource::<SectState>().embodied_member_id, None);

    // Embody disciple #1 directly.
    sim.embody_sect_member(d1).unwrap();
    assert!(!sim.is_sect_mode());
    assert_eq!(sim.world().resource::<SectState>().embodied_member_id, Some(d1));
    let p1 = sim.player().unwrap();
    assert_eq!(sim.world().get::<StableId>(p1).unwrap().0, d1);

    // Switch directly from disciple #1 to disciple #2; #1 resumes ColonistAi.
    sim.embody_sect_member(d2).unwrap();
    let p2 = sim.player().unwrap();
    assert_eq!(sim.world().get::<StableId>(p2).unwrap().0, d2);
    assert!(sim.world().iter_entities().any(|e| {
        e.get::<StableId>().is_some_and(|s| s.0 == d1)
            && e.contains::<ColonistAi>()
            && !e.contains::<DirectPlayerControl>()
    }));

    // Return to Commander Mode cleanly.
    sim.return_to_sect_commander().unwrap();
    assert!(sim.is_sect_mode());
}

#[test]
fn phase13_gate_intake_spy_probe_expeditions_laws_and_save() {
    let reg = content();
    let mut sim = Simulation::with_map(reg.clone(), 1302, "weeping_jade_caverns", courtyard()).unwrap();
    sim.spawn_creature("wanderer", GridPos::new(5, 3), true).unwrap();
    sim.found_sect(Some("Jade Pill Sect".to_string())).unwrap();
    sim.world_mut().resource_mut::<SectState>().spirit_stones = 60;
    sim.recruit_outer_disciple().unwrap();

    // Gate intake & spy probing.
    sim.sect_commander_action("refresh_gate", 0, "").unwrap();
    assert_eq!(sim.sect_commander().gate_applicants.len(), 3);
    let aid = sim.sect_commander().gate_applicants[0].id;
    let probe_msg = sim.sect_commander_action("inspect_applicant", aid as i64, "").unwrap();
    assert!(!probe_msg.is_empty());
    assert!(sim.sect_commander().gate_applicants[0].spy_revealed);
    sim.sect_commander_action("recruit_applicant", aid as i64, "").unwrap();

    // Launch Overworld expedition & fast-forward 4 days to collect loot!
    let stones_before = sim.world().resource::<SectState>().spirit_stones;
    sim.sect_commander_action("launch_expedition", 0, "").unwrap();
    assert_eq!(sim.sect_commander().expeditions.len(), 1);
    sim.world_mut().resource_mut::<GameTime>().ticks = TICKS_PER_DAY * 4;
    tick_sect_commander(sim.world_mut());
    assert!(sim.sect_commander().expeditions[0].completed);
    assert!(sim.world().resource::<SectState>().spirit_stones > stones_before);

    // Doctrine, stipend, gate lock & peak specialization.
    sim.sect_commander_action("set_doctrine", 0, "righteous").unwrap();
    sim.sect_commander_action("set_stipend", 2, "").unwrap();
    sim.sect_commander_action("toggle_gate_lock", 0, "").unwrap();
    sim.sect_commander_action("set_peak_spec", 0, "Alchemy Peak").unwrap();
    assert_eq!(sim.sect_commander().doctrine, SectLawDoctrine::Righteous);
    assert_eq!(sim.sect_commander().stipend_level, 2);
    assert!(sim.sect_commander().gate_locked);
    assert_eq!(sim.sect_commander().peak_specs.len(), 1);

    // Sample disciple drama resolution.
    sim.sect_commander_action("trigger_drama_sample", 0, "").unwrap();
    let eid = sim.sect_commander().drama_events[0].id;
    sim.sect_commander_action("resolve_drama", eid as i64, "0").unwrap();
    assert!(sim.sect_commander().drama_events.is_empty());

    // Save/load preserves SectCommanderState cleanly.
    let json = sim.save().to_json();
    let loaded = Simulation::load(reg, &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(loaded.sect_commander().doctrine, SectLawDoctrine::Righteous);
    assert_eq!(loaded.sect_commander().peak_specs.len(), 1);
    assert!(loaded.sect_commander().gate_locked);
}
