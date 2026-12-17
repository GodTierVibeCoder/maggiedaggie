//! V4.3 & V4.4 Two-Stage Material Crafting, Workstations, Public Fees,
//! Furniture Kit Assembly, Feng Shui Room Roles & Clashes, Chronic Exposure, and Architect Mode.

use sim_core::components::{
    Body, Cultivation, Durability, FengShuiExposure, HarvestableNode, Health, ItemInstance, ItemKind, PartCondition,
    PlacedFurniture, StableId, Wallet,
};
use sim_core::crafts::sorted_recipes;
use sim_core::dongfu::{FengShuiGrade, RoomRole, evaluate_feng_shui, tick_feng_shui_exposure};
use sim_core::furniture::{spawn_furniture, spawn_harvest_node};
use sim_core::items::effective_damage;
use sim_core::{Action, ContentRegistry, GridPos, SaveGame, Simulation, Tile, TileMap};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn workshop_and_water_map() -> TileMap {
    TileMap::from_ascii(&[
        "##################",
        "#........##......#",
        "#........##......#",
        "#...~....##......#",
        "#...~............#",
        "#........##......#",
        "#........##......#",
        "##################",
    ])
}

#[test]
fn harvest_stage1_refine_and_stage2_furniture_and_gear_inherit_material() {
    let reg = content();
    let mut sim = Simulation::with_map(reg, 411, "market_town", workshop_and_water_map()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(3, 2), true).unwrap();
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "foundation_establishment".into();
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    sim.world_mut().get_mut::<Wallet>(player).unwrap().copper = 50;
    sim.advance();

    // 1. Harvest an Ironwood timber tree node -> yields tagged Ironwood Timber Log.
    let node = spawn_harvest_node(
        sim.world_mut(),
        "timber_tree",
        "ironwood",
        "raw_timber_log",
        2,
        GridPos::new(2, 2),
    );
    let harvest_msg = sim.harvest_node(node).unwrap();
    assert!(harvest_msg.to_lowercase().contains("ironwood"), "{harvest_msg}");

    // Place benches nearby cleanly.
    spawn_furniture(sim.world_mut(), "sawhorse_bench", Some("wood"), GridPos::new(3, 1), None, false, None).unwrap();
    spawn_furniture(sim.world_mut(), "carpentry_bench", Some("ironwood"), GridPos::new(4, 1), None, false, None).unwrap();
    spawn_furniture(sim.world_mut(), "spirit_loom", Some("wood"), GridPos::new(5, 1), None, false, None).unwrap();

    // 2. Stage 1: Saw Timber Logs into 2x Ironwood Timber Planks.
    let saw_idx = sorted_recipes(sim.content()).iter().position(|r| r.id == "saw_timber_plank").unwrap() as u16;
    sim.submit(Action::Craft(saw_idx));
    sim.advance();
    let inv_after_saw = sim.inventory(player).unwrap();
    let plank_e = inv_after_saw
        .carried
        .iter()
        .find(|i| sim.world().get::<ItemKind>(i.entity).is_some_and(|k| k.0 == "timber_plank"))
        .expect("crafted plank")
        .entity;
    assert_eq!(
        sim.world().get::<ItemInstance>(plank_e).unwrap().material_id.as_deref(),
        Some("ironwood")
    );

    // 3. Stage 2: Weave cloth bolt + craft Ironwood Carved Canopy Bed Kit, then assemble via Action::Use!
    let silk = sim.spawn_item("raw_spirit_silk", GridPos::new(3, 2)).unwrap();
    sim.submit(Action::PickUp(silk));
    sim.advance();
    let weave_idx = sorted_recipes(sim.content()).iter().position(|r| r.id == "weave_cloth_bolt").unwrap() as u16;
    sim.submit(Action::Craft(weave_idx));
    sim.advance();

    let bed_idx = sorted_recipes(sim.content()).iter().position(|r| r.id == "craft_carved_bed_kit").unwrap() as u16;
    sim.submit(Action::Craft(bed_idx));
    sim.advance();
    let bed_kit = sim
        .inventory(player)
        .unwrap()
        .carried
        .into_iter()
        .find(|i| sim.world().get::<ItemInstance>(i.entity).is_some_and(|inst| inst.furniture_def.as_deref() == Some("carved_bed")))
        .expect("carved bed kit");
    assert!(bed_kit.display_name.to_lowercase().contains("ironwood"), "{}", bed_kit.display_name);

    sim.submit(Action::Use(bed_kit.entity));
    sim.advance();
    let placed_bed = sim
        .world_mut()
        .query::<&PlacedFurniture>()
        .iter(sim.world())
        .find(|pf| pf.def_id == "carved_bed")
        .expect("assembled bed furniture");
    assert_eq!(placed_bed.material, "ironwood");

    // 4. Material inheritance on gear + public workstation fee!
    // Public merchant-owned smithing_anvil charges 8 copper cash.
    spawn_furniture(
        sim.world_mut(),
        "smithing_anvil",
        Some("iron"),
        GridPos::new(2, 1),
        Some("merchant_guild"),
        false,
        None,
    )
    .unwrap();
    for _ in 0..2 {
        let ingot = sim.spawn_item("metal_ingot", GridPos::new(3, 2)).unwrap();
        sim.world_mut().get_mut::<ItemInstance>(ingot).unwrap().material_id = Some("star_iron".to_string());
        sim.submit(Action::PickUp(ingot));
        sim.advance();
    }
    let forge_jian_idx = sorted_recipes(sim.content())
        .iter()
        .position(|r| r.id == "forge_ingot_spirit_jian")
        .unwrap() as u16;
    sim.submit(Action::Craft(forge_jian_idx));
    sim.advance();

    assert_eq!(sim.world().get::<Wallet>(player).unwrap().copper, 42, "public smithing anvil deducts 8c fee");
    let star_jian = sim
        .inventory(player)
        .unwrap()
        .carried
        .into_iter()
        .find(|i| sim.world().get::<ItemKind>(i.entity).is_some_and(|k| k.0 == "spirit_iron_jian"))
        .expect("forged star-iron jian");
    assert!(star_jian.display_name.to_lowercase().contains("star-iron"), "{}", star_jian.display_name);
    let dur = sim.world().get::<ItemInstance>(star_jian.entity).unwrap().durability.unwrap();
    assert!(dur.max > 100, "star_iron (hardness 260) must scale durability above baseline: {dur:?}");
    let dmg = effective_damage(sim.world(), star_jian.entity, Some(player)).unwrap();
    assert!(dmg.max > 5, "star_iron material adds hardness bonus damage: {dmg:?}");
    let _ = Durability { current: 1, max: 1 };
    let _ = sim.world_mut().query::<&HarvestableNode>().iter(sim.world()).count();
}

#[test]
fn feng_shui_room_roles_clashes_overlay_and_chronic_exposure_consequences() {
    let reg = content();
    let chamber = TileMap::from_ascii(&[
        "############",
        "#..........#",
        "#..#####...#",
        "#..#...#...#",
        "#..#...#...#",
        "#..##.##...#",
        "#..........#",
        "############",
    ]);
    let mut sim = Simulation::with_map(reg, 512, "river_village", chamber).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(5, 4), true).unwrap();
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().method = Some("azure_cloud_sutra".into());
    sim.advance();

    // South door encloses the 3x2 room cleanly!
    spawn_furniture(sim.world_mut(), "wooden_door", Some("wood"), GridPos::new(5, 5), None, true, None).unwrap();
    spawn_furniture(sim.world_mut(), "dao_bookshelf", Some("ironwood"), GridPos::new(4, 3), None, false, None).unwrap();
    spawn_furniture(sim.world_mut(), "jade_meditation_bed", Some("spirit_jade"), GridPos::new(6, 3), None, false, None).unwrap();

    let rooms = sim.inspect_feng_shui_rooms();
    let chamber_room = rooms
        .iter()
        .find(|r| r.report.room_tiles == 6)
        .unwrap_or_else(|| panic!("expected 6-tile enclosed chamber in {rooms:?}"));
    assert_eq!(chamber_room.report.room_role, RoomRole::ScriptureLibrary);
    assert!(matches!(chamber_room.report.grade, FengShuiGrade::AuspiciousAbode | FengShuiGrade::SupremeGrottoHeaven));
    assert!(!chamber_room.report.element_clash);

    // Meditating inside Auspicious room builds auspicious_ticks cleanly.
    sim.submit(Action::Meditate);
    sim.advance();
    assert!(
        sim.world().get::<FengShuiExposure>(player).unwrap().auspicious_ticks >= 10,
        "auspicious room meditation builds positive exposure"
    );

    // Now create an overcoming Water + Fire element clash inside the room + remove jade bed -> Baleful clash!
    spawn_furniture(sim.world_mut(), "smelting_furnace", Some("basalt"), GridPos::new(4, 4), None, false, None).unwrap();
    spawn_furniture(sim.world_mut(), "medicinal_bath_tub", Some("wood"), GridPos::new(6, 4), None, false, None).unwrap();
    let clash_report = evaluate_feng_shui(sim.world(), GridPos::new(5, 4));
    assert!(clash_report.element_clash, "Water tub next to Fire furnace must clash: {:?}", clash_report.notes);

    // Prolonged seclusion in a clashing room escalates Heart-Demon -> meridian injury -> lethal HP loss!
    let mut saw_injured_meridian = false;
    for _ in 0..18 {
        tick_feng_shui_exposure(sim.world_mut(), player, true);
        if sim
            .world()
            .get::<Body>(player)
            .is_some_and(|b| b.parts.iter().any(|p| matches!(p.condition, PartCondition::Damaged | PartCondition::Blocked)))
        {
            saw_injured_meridian = true;
        }
    }
    let hd = sim.world().get::<Cultivation>(player).unwrap().heart_demon;
    let hp = sim.world().get::<Health>(player).unwrap().current;
    assert!(hd > 0, "prolonged Baleful clash exposure should raise Heart-Demons: {hd}");
    assert!(saw_injured_meridian || hp < 20, "chronic bad Feng Shui must injure meridians/HP: injured={saw_injured_meridian}, hp={hp}");
}

#[test]
fn architect_mode_floor_window_bridge_and_save_replay_determinism() {
    let reg = content();
    let mut sim = Simulation::with_map(reg, 613, "river_village", workshop_and_water_map()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(3, 2), true).unwrap();
    sim.advance();

    for id in ["timber_plank", "timber_plank", "timber_plank", "timber_plank", "polished_jade_slab"] {
        let it = sim.spawn_item(id, GridPos::new(3, 2)).unwrap();
        sim.submit(Action::PickUp(it));
        sim.advance();
    }

    // Build Bridge over CanalWater (4, 3), JadeFloor at (3, 2), Lattice Window at (5, 2)!
    sim.lay_architect_floor(GridPos::new(4, 3), Tile::Bridge).unwrap();
    assert_eq!(sim.tile_map().get(GridPos::new(4, 3)), Tile::Bridge);

    sim.lay_architect_floor(GridPos::new(3, 2), Tile::JadeFloor).unwrap();
    assert_eq!(sim.tile_map().get(GridPos::new(3, 2)), Tile::JadeFloor);

    sim.build_architect_wall(GridPos::new(5, 2), true).unwrap();
    assert_eq!(sim.tile_map().get(GridPos::new(5, 2)), Tile::Window);

    // Place crafted furniture_kit using place_furniture_kit!
    spawn_furniture(sim.world_mut(), "carpentry_bench", None, GridPos::new(2, 2), None, false, None).unwrap();
    let kit_e = sim.spawn_item("furniture_kit", GridPos::new(3, 2)).unwrap();
    sim.world_mut().get_mut::<ItemInstance>(kit_e).unwrap().furniture_def = Some("tea_table".to_string());
    sim.world_mut().get_mut::<ItemInstance>(kit_e).unwrap().material_id = Some("bamboo".to_string());
    sim.submit(Action::PickUp(kit_e));
    sim.advance();
    let kit_sid = sim.world().get::<StableId>(kit_e).unwrap().0;
    sim.place_furniture_kit(kit_e, GridPos::new(2, 3)).unwrap();
    assert!(
        sim.entity_views().iter().any(|v| v.pos == GridPos::new(2, 3) && v.name.contains("tea table")),
        "placed furniture_kit should appear at chosen tile (kit sid={kit_sid}, player={player:?})"
    );

    // Save/load preserves exact state_hash!
    let expected = sim.state_hash();
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), expected);
}
