//! v0.5.30 Pillar 4: Mortal Empire 3-Wing Jade Imperial Palace, Factional Triangle,
//! Organic Imperial Memorials, Palace Coup, and Playable Jinyiwei Warrants.

use sim_core::atlas_intel::AtlasIntelState;
use sim_core::components::{DisplayName, PlacedFurniture, StableId, Wallet};
use sim_core::content::load_mods_dir;
use sim_core::furniture::FurnitureAction;
use sim_core::grid::TileMap;
use sim_core::mortal_empire::{
    MortalEmpireState, longqi_qi_cost_surcharge, trigger_imperial_memorial,
};
use sim_core::save::SaveGame;
use sim_core::sim::{Simulation, WorldConfig};
use sim_core::social::Reputation;
use sim_core::wacky_mini::{WackyMiniState, WorldEventKind};
use sim_core::GridPos;
use std::path::Path;

fn make_sim(seed: u64, biome: &str) -> Simulation {
    let reg = load_mods_dir(Path::new("../../mods")).expect("load core mods");
    Simulation::new(
        reg,
        WorldConfig {
            seed,
            biome: Some(biome.to_string()),
            ..Default::default()
        },
    )
    .expect("sim init")
}

#[test]
fn pillar4_jade_palace_3wing_enter_exit_and_props() {
    let mut sim = make_sim(6401, "jade_imperial_capital");
    let player = sim.player().unwrap();
    let outer_zone = sim.zone_name().to_string();
    let outer_pos = sim.player_pos().unwrap();

    // Ensure hostile reputation so Longqi surcharge is measurable.
    sim.world_mut()
        .resource_mut::<Reputation>()
        .add("mortal_imperial_court", -30);
    let surcharge_before = longqi_qi_cost_surcharge(sim.world(), player, 20);
    assert!(surcharge_before > 0, "expected positive Longqi surcharge for hostile rogue");

    let enter_msg = sim.enter_jade_palace().expect("enter jade palace");
    assert!(enter_msg.contains("3-Wing Jade Imperial Palace"), "{enter_msg}");
    assert!(sim.in_jade_palace());
    assert!(sim.world_depth().in_throne_hall);

    let map = sim.world().resource::<TileMap>();
    assert_eq!(map.width(), 38);
    assert_eq!(map.height(), 24);

    // Confirm East Wing lantern, West Wing archive, and key court figures exist.
    let (mut lantern_sid, mut lantern_pos) = (0u64, GridPos::new(0, 0));
    let (mut archive_sid, mut archive_pos) = (0u64, GridPos::new(0, 0));
    let mut found_eunuch = false;
    let mut found_commander = false;
    for er in sim.world().iter_entities() {
        if let Some(pf) = er.get::<PlacedFurniture>() {
            if pf.def_id == "palace_longqi_lantern" {
                lantern_sid = er.get::<StableId>().unwrap().0;
                lantern_pos = *er.get::<GridPos>().unwrap();
            } else if pf.def_id == "imperial_edict_archive" {
                archive_sid = er.get::<StableId>().unwrap().0;
                archive_pos = *er.get::<GridPos>().unwrap();
            }
        }
        if let Some(dn) = er.get::<DisplayName>() {
            if dn.0 == "Chief Eunuch Wei" {
                found_eunuch = true;
            } else if dn.0 == "Dragon-Guard Commander Shen" {
                found_commander = true;
            }
        }
    }
    assert!(lantern_sid > 0, "East Wing Longqi lantern missing");
    assert!(archive_sid > 0, "West Wing edict archive missing");
    assert!(found_eunuch, "Chief Eunuch Wei missing");
    assert!(found_commander, "Dragon-Guard Commander Shen missing");

    // Dim East Wing lantern -> surcharge drops by 75%.
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = GridPos::new(lantern_pos.x, lantern_pos.y + 1);
    sim.furniture_action(lantern_sid, FurnitureAction::TogglePalaceLongqiLantern)
        .expect("toggle lantern");
    assert!(sim.mortal_empire().palace_longqi_suppressed);
    let surcharge_after = longqi_qi_cost_surcharge(sim.world(), player, 20);
    assert!(
        surcharge_after < surcharge_before,
        "expected suppressed surcharge {surcharge_after} < {surcharge_before}"
    );

    // Inspect West Wing archive -> merit rises.
    let merit_before = sim.mortal_empire().imperial_merit;
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = GridPos::new(archive_pos.x, archive_pos.y + 1);
    sim.furniture_action(archive_sid, FurnitureAction::InspectPalaceArchive)
        .expect("inspect archive");
    assert!(sim.mortal_empire().imperial_merit >= merit_before + 8);

    // Exit restores exact outer map and coordinates.
    sim.exit_jade_palace().expect("exit jade palace");
    assert!(!sim.in_jade_palace());
    assert!(!sim.world_depth().in_throne_hall);
    assert_eq!(sim.zone_name(), outer_zone);
    assert_eq!(sim.player_pos().unwrap(), outer_pos);

    let loaded = SaveGame::from_json(&sim.save().to_json()).expect("save roundtrip");
    assert!(loaded.mortal_empire.palace_longqi_suppressed);
    assert!(loaded.mortal_empire.imperial_merit >= merit_before + 8);
}

#[test]
fn pillar4_factional_triangle_memorial_coup_and_warrants() {
    let mut sim = make_sim(6402, "market_town");
    let player = sim.player().unwrap();
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
        w.receive_copper_value(100);
    }

    // Memorial shifts factional triangle cleanly.
    let min_before = sim.mortal_empire().ministries_influence;
    assert!(trigger_imperial_memorial(sim.world_mut(), true));
    assert_eq!(
        sim.world()
            .resource::<WackyMiniState>()
            .pending_event
            .as_ref()
            .map(|e| e.kind),
        Some(WorldEventKind::ImperialMemorial)
    );
    let _ = sim.resolve_pending_world_event(0).expect("resolve memorial choice 0");
    assert_eq!(sim.mortal_empire().ministries_influence, min_before + 12);

    // Pushing a bloc to 100 triggers a Palace Coup; quell clears it cleanly.
    sim.world_mut()
        .resource_mut::<MortalEmpireState>()
        .ministries_influence = 95;
    assert!(trigger_imperial_memorial(sim.world_mut(), true));
    let coup_msg = sim.resolve_pending_world_event(0).expect("trigger coup");
    assert!(coup_msg.contains("Palace Coup"), "{coup_msg}");
    assert!(sim.mortal_empire().palace_coup_active);

    sim.quell_palace_coup().expect("quell coup");
    assert!(!sim.mortal_empire().palace_coup_active);
    assert!(sim.mortal_empire().ministries_influence <= 72);

    // Jinyiwei warrant pins onto AtlasIntelState::omen_pins and resolves cleanly.
    let warrant_msg = sim.issue_jinyiwei_warrant().expect("issue warrant");
    assert!(warrant_msg.contains("Jinyiwei Warrant"), "{warrant_msg}");
    assert!(sim.mortal_empire().active_jinyiwei_warrant.is_some());
    assert!(
        sim.world()
            .resource::<AtlasIntelState>()
            .omen_pins
            .iter()
            .any(|p| p.kind == "warrant"),
        "expected warrant pin on Atlas"
    );

    let merit_before = sim.mortal_empire().imperial_merit;
    let enforced_before = sim.mortal_empire().warrants_enforced;
    sim.resolve_jinyiwei_warrant(false).expect("enforce warrant");
    assert!(sim.mortal_empire().active_jinyiwei_warrant.is_none());
    assert_eq!(sim.mortal_empire().warrants_enforced, enforced_before + 1);
    assert!(sim.mortal_empire().imperial_merit > merit_before);
    assert!(
        !sim.world()
            .resource::<AtlasIntelState>()
            .omen_pins
            .iter()
            .any(|p| p.kind == "warrant"),
        "expected warrant pin cleared on resolve"
    );

    let loaded = SaveGame::from_json(&sim.save().to_json()).expect("save roundtrip");
    assert_eq!(loaded.mortal_empire.warrants_enforced, enforced_before + 1);
}
