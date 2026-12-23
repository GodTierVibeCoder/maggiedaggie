//! V4.2 Regional Settlement Architectures, Furniture, Harvestable Nodes,
//! Concealed Basement Trapdoors, Booby-Trapped Chests, and Town Sandbox Tickets vs Theft.

use sim_core::components::{
    ChestTrapKind, DirectPlayerControl, Faction, HarvestableNode, Health, HostileAi, ItemKind, PlacedFurniture, StableId,
};
use sim_core::content::{MapParams, MapStyle};
use sim_core::furniture::{FurnitureAction, populate_floor_architecture, populate_resource_nodes, spawn_furniture};
use sim_core::mapgen::settlement_for_province;
use sim_core::rng::SimRng;
use sim_core::skills::{LearnedSkills, SkillId};
use sim_core::worldgen::ClimateProvince;
use sim_core::{Action, ContentRegistry, GridPos, SaveGame, Simulation, Tile, TileMap};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn plain_room() -> TileMap {
    TileMap::from_ascii(&[
        "################",
        "#..............#",
        "#..............#",
        "#..............#",
        "#..............#",
        "#..............#",
        "#..............#",
        "################",
    ])
}

#[test]
fn regional_settlement_architectures_differ_across_all_6_provinces() {
    let reg = content();
    let params = MapParams {
        width: 104,
        height: 68,
        max_rooms: 10,
        room_min_size: 6,
        room_max_size: 11,
        style: MapStyle::Market,
    };

    let mut distinct_layouts = BTreeSet::new();
    let mut saw_canal = false;
    let mut saw_hot_spring = false;

    for (idx, prov) in ClimateProvince::ALL.iter().enumerate() {
        let mut rng = SimRng::derive(9001 + idx as u64, 1);
        let built = settlement_for_province(&params, *prov, MapStyle::Market, &mut rng);
        assert_eq!(built.map.width(), 104);
        assert_eq!(built.map.height(), 68);
        assert!(!built.buildings.is_empty(), "{prov:?} should place regional buildings");
        distinct_layouts.insert(built.map.to_ascii());

        for y in 0..built.map.height() {
            for x in 0..built.map.width() {
                let t = built.map.get(GridPos::new(x, y));
                if *prov == ClimateProvince::EasternDragonSea && t == Tile::CanalWater {
                    saw_canal = true;
                }
                if *prov == ClimateProvince::NorthernFrozenPeaks && t == Tile::HotSpring {
                    saw_hot_spring = true;
                }
            }
        }
    }

    assert_eq!(distinct_layouts.len(), 6, "all 6 climate provinces must produce distinct town blueprints");
    assert!(saw_canal, "Eastern Dragon Sea water-town should carve canals");
    assert!(saw_hot_spring, "Northern Frozen Peaks should carve a thermal bathhouse spring");

    // Verify furnishing + resource node population into a Simulation.
    let mut sim = Simulation::with_map(reg, 42, "river_village", plain_room()).unwrap();
    let _player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    let mut rng = SimRng::derive(77, 1);
    let built = settlement_for_province(&params, ClimateProvince::CentralJadePlains, MapStyle::Market, &mut rng);
    *sim.world_mut().resource_mut::<TileMap>() = built.map.clone();
    populate_floor_architecture(&mut sim, &built, 0, ClimateProvince::CentralJadePlains, Some("merchant_guild"));
    populate_resource_nodes(&mut sim, ClimateProvince::CentralJadePlains, 6, &mut rng);

    let furn_count = sim.world_mut().query::<&PlacedFurniture>().iter(sim.world()).count();
    let node_count = sim.world_mut().query::<&HarvestableNode>().iter(sim.world()).count();
    assert!(furn_count >= 10, "expected regional buildings to be furnished, got {furn_count}");
    assert!(node_count >= 1, "expected harvestable resource nodes, got {node_count}");
}

#[test]
fn trapdoor_search_and_persistent_basement_roundtrip_without_duplicating_travellers() {
    let reg = content();
    let mut sim = Simulation::with_map(reg, 101, "market_town", plain_room()).unwrap();
    let _player = sim.spawn_creature("wanderer", GridPos::new(3, 3), true).unwrap();
    sim.advance();

    // Concealed merchant manor trapdoor adjacent to player.
    let td = spawn_furniture(
        sim.world_mut(),
        "secret_trapdoor",
        Some("ironwood"),
        GridPos::new(4, 3),
        Some("merchant_guild"),
        false,
        None,
    )
    .expect("spawn trapdoor");
    let td_sid = sim.world().get::<StableId>(td).unwrap().0;
    assert!(sim.world().get::<PlacedFurniture>(td).unwrap().concealed);

    // Concealed trapdoor is hidden from entity_views until searched!
    assert!(
        !sim.entity_views().iter().any(|v| v.id.0 == td_sid),
        "concealed trapdoor must not appear before searching"
    );

    let msg = sim.search_nearby_secrets().unwrap();
    assert!(msg.contains("1 concealed cellar trapdoor"), "{msg}");
    assert!(sim.entity_views().iter().any(|v| v.id.0 == td_sid), "revealed trapdoor should be visible");

    // Descend into basement, drop a marker spirit stone, then exit cleanly.
    sim.furniture_action(td_sid, FurnitureAction::EnterTrapdoor).unwrap();
    assert!(sim.world_state().basement_return.is_some());
    let marker = sim.spawn_item("spirit_stone", GridPos::new(14, 10)).unwrap();
    let marker_sid = sim.world().get::<StableId>(marker).unwrap().0;

    sim.furniture_action(0, FurnitureAction::ExitBasement).unwrap();
    assert!(sim.world_state().basement_return.is_none());

    let player_count = sim.world_mut().query::<&DirectPlayerControl>().iter(sim.world()).count();
    assert_eq!(player_count, 1, "returning from basement must never duplicate the player");

    // Save/load round-trip preserves basement snapshot cleanly.
    let before_hash = sim.state_hash();
    let saved = sim.save().to_json();
    let mut reloaded = Simulation::load(content(), &SaveGame::from_json(&saved).unwrap()).unwrap();
    assert_eq!(reloaded.state_hash(), before_hash);

    // Re-enter basement in reloaded save -> dropped marker spirit stone is still waiting there!
    reloaded.furniture_action(td_sid, FurnitureAction::EnterTrapdoor).unwrap();
    assert!(
        reloaded.entity_views().iter().any(|v| v.id.0 == marker_sid),
        "dropped item inside cellar must persist across exit and re-entry"
    );
}

#[test]
fn booby_trapped_chest_fires_on_open_and_disarm_or_rig_work() {
    let reg = content();
    let mut sim = Simulation::with_map(reg, 202, "market_town", plain_room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(3, 3), true).unwrap();
    sim.advance();
    let hp_before = sim.world().get::<Health>(player).unwrap().current;

    let trapped = spawn_furniture(
        sim.world_mut(),
        "iron_vault_chest",
        Some("iron"),
        GridPos::new(4, 3),
        None,
        false,
        Some(ChestTrapKind::PoisonNeedle),
    )
    .unwrap();
    let trapped_sid = sim.world().get::<StableId>(trapped).unwrap().0;

    let open_msg = sim.furniture_action(trapped_sid, FurnitureAction::OpenChest).unwrap();
    assert!(open_msg.contains("Poison-Needle Spring"), "{open_msg}");
    let hp_after = sim.world().get::<Health>(player).unwrap().current;
    assert!(hp_after < hp_before, "poison needle trap should damage opener: {hp_before} -> {hp_after}");
    assert!(!sim.world().get::<PlacedFurniture>(trapped).unwrap().trap_armed);

    // Rigging an untrapped chest with a Flying Needle arms a PoisonNeedle trap.
    let needle = sim.spawn_item("flying_needle", GridPos::new(3, 3)).unwrap();
    sim.submit(Action::PickUp(needle));
    sim.advance();
    let clean = spawn_furniture(sim.world_mut(), "wooden_chest", Some("wood"), GridPos::new(3, 4), None, false, None).unwrap();
    let clean_sid = sim.world().get::<StableId>(clean).unwrap().0;
    sim.furniture_action(clean_sid, FurnitureAction::RigTrap).unwrap();
    let pf = sim.world().get::<PlacedFurniture>(clean).unwrap();
    assert!(pf.trap_armed && pf.trap == Some(ChestTrapKind::PoisonNeedle));
}

#[test]
fn town_sandbox_ticket_vs_witnessed_and_unwitnessed_theft() {
    let reg = content();
    let mut sim = Simulation::with_map(reg, 303, "market_town", plain_room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(3, 3), true).unwrap();
    let witness = sim.spawn_creature("merchant", GridPos::new(6, 3), false).unwrap();
    sim.world_mut().entity_mut(witness).insert(Faction("merchant_guild".into()));
    sim.advance();

    // Legal requisition using a Town Steward's Claim Ticket keeps karma intact and witness friendly.
    let ticket = sim.spawn_item("town_furniture_ticket", GridPos::new(3, 3)).unwrap();
    sim.submit(Action::PickUp(ticket));
    sim.advance();
    let bench = spawn_furniture(
        sim.world_mut(),
        "tea_table",
        Some("ironwood"),
        GridPos::new(4, 3),
        Some("merchant_guild"),
        false,
        None,
    )
    .unwrap();
    let bench_sid = sim.world().get::<StableId>(bench).unwrap().0;
    let ticket_msg = sim.furniture_action(bench_sid, FurnitureAction::ClaimWithTicket).unwrap();
    assert!(ticket_msg.contains("Steward's Ticket"), "{ticket_msg}");
    assert!(sim.world().get::<HostileAi>(witness).is_none());
    let has_kit = sim
        .inventory(player)
        .unwrap()
        .carried
        .iter()
        .any(|i| sim.world().get::<ItemKind>(i.entity).is_some_and(|k| k.0 == "furniture_kit"));
    assert!(has_kit, "legal ticket claim should grant packed furniture_kit");

    // Witnessed theft of faction-owned chest turns witness hostile!
    let vault = spawn_furniture(
        sim.world_mut(),
        "wooden_chest",
        Some("wood"),
        GridPos::new(4, 4),
        Some("merchant_guild"),
        false,
        None,
    )
    .unwrap();
    let vault_sid = sim.world().get::<StableId>(vault).unwrap().0;
    let steal_msg = sim.furniture_action(vault_sid, FurnitureAction::StealOrSmash).unwrap();
    assert!(steal_msg.contains("STOP, THIEF!"), "{steal_msg}");
    assert!(
        sim.world().get_entity(vault).is_ok(),
        "witnessed furniture theft must leave furniture in place"
    );
    assert_eq!(
        sim_core::crime_justice::active_alert_level(sim.world()),
        sim_core::crime_justice::AlertLevel::GongAlarm,
        "witnessed furniture theft must raise town GongAlarm"
    );

    // Unwitnessed stealth theft (faction owned, no nearby witness) grants BreathStealth XP and stays unseen.
    sim.world_mut().entity_mut(witness).insert(GridPos::new(14, 1));
    let before = sim
        .world()
        .get::<LearnedSkills>(player)
        .map(|l| l.progress(SkillId::BreathStealth))
        .unwrap_or_default();
    let altar = spawn_furniture(
        sim.world_mut(),
        "tea_table",
        Some("bamboo"),
        GridPos::new(2, 3),
        Some("jade_court"),
        false,
        None,
    )
    .unwrap();
    let altar_sid = sim.world().get::<StableId>(altar).unwrap().0;
    let stealth_msg = sim.furniture_action(altar_sid, FurnitureAction::StealOrSmash).unwrap();
    assert!(stealth_msg.contains("unseen"), "{stealth_msg}");
    let after = sim
        .world()
        .get::<LearnedSkills>(player)
        .map(|l| l.progress(SkillId::BreathStealth))
        .unwrap_or_default();
    assert_ne!(after, before, "unwitnessed furniture theft should practice BreathStealth");
}
