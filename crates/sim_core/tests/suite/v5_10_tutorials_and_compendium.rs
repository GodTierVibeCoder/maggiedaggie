//! V5.10 6-Chapter Tutorial Academy, Side-by-Side Comparison Chambers,
//! Safe Practice Protection, Visual Tile/HUD Pulse Snapshots, and Searchable Dao Compendium.

use sim_core::ascension_paths::AscensionPathAction;
use sim_core::components::{
    CreatureKind, Cultivation, Dead, DirectPlayerControl, DisplayName, HarvestableNode, Health,
    Inventory, ItemKind, PlacedFurniture, StableId,
};
use sim_core::crafts::sorted_recipes;
use sim_core::dongfu::{FengShuiGrade, evaluate_feng_shui};
use sim_core::furniture::FurnitureAction;
use sim_core::natal_alchemy::{CauldronFire, NatalAlchemyAction};
use sim_core::tutorial::{
    BIT_COMBAT_TECH, BIT_ENTER_CAVERN, BIT_LOOT_PILL, BIT_MEDITATE, BIT_OVERWORLD, BIT_TALK_ELDER,
    MS_ARCHITECT_OR_KIT, MS_BREAKTHROUGH_ATTEMPTED, query_dao_compendium, tutorial_chapters,
};
use sim_core::{Action, CharacterSpec, ContentRegistry, GridPos, SaveGame, Simulation, Tile, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn academy_sim(chapter: u8, safe_practice: bool) -> Simulation {
    Simulation::new(
        content(),
        WorldConfig {
            seed: 510 + u64::from(chapter),
            continent_size: sim_core::worldgen::ContinentSize::Compact,
            history_years: 150,
            character: Some(CharacterSpec {
                tutorial_chapter: Some(chapter),
                tutorial_safe_practice: Some(safe_practice),
                unbound_sandbox: true,
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap()
}

fn find_entity_by_name(sim: &mut Simulation, substr: &str) -> sim_core::Entity {
    let lower = substr.to_ascii_lowercase();
    sim.world_mut()
        .query::<(sim_core::Entity, &DisplayName, &CreatureKind)>()
        .iter(sim.world())
        .find(|(_, dn, _)| dn.0.to_ascii_lowercase().contains(&lower))
        .map(|(e, _, _)| e)
        .unwrap_or_else(|| panic!("missing entity matching '{substr}'"))
}

fn teleport_adjacent_to(sim: &mut Simulation, target: GridPos) {
    let p = sim.player().unwrap();
    let spot = sim_core::Direction::ALL
        .into_iter()
        .map(|d| target.step(d))
        .find(|&pos| sim.tile_map().is_walkable(pos))
        .unwrap_or(target);
    *sim.world_mut().get_mut::<GridPos>(p).unwrap() = spot;
    sim.refresh_vision();
}

fn pickup_floor_item(sim: &mut Simulation, item_id: &str) -> sim_core::Entity {
    let p = sim.player().unwrap();
    let (item_e, item_pos) = sim
        .world_mut()
        .query::<(sim_core::Entity, &GridPos, &ItemKind)>()
        .iter(sim.world())
        .find(|(_, _, k)| k.0 == item_id)
        .map(|(e, pos, _)| (e, *pos))
        .unwrap_or_else(|| panic!("missing floor item '{item_id}'"));
    *sim.world_mut().get_mut::<GridPos>(p).unwrap() = item_pos;
    sim.refresh_vision();
    sim.submit(Action::PickUp(item_e));
    sim.advance();
    assert!(
        sim.world().get::<Inventory>(p).unwrap().items.contains(&item_e),
        "expected floor item '{item_id}' to be picked up"
    );
    item_e
}

fn loot_supply_chest(sim: &mut Simulation, name_substr: &str) {
    let lower = name_substr.to_ascii_lowercase();
    let (sid, pos) = sim
        .world_mut()
        .query::<(&StableId, &GridPos, &PlacedFurniture, Option<&DisplayName>)>()
        .iter(sim.world())
        .find(|(_, _, _, dn)| dn.is_some_and(|d| d.0.to_ascii_lowercase().contains(&lower)))
        .map(|(s, p, _, _)| (s.0, *p))
        .unwrap_or_else(|| panic!("missing supply chest matching '{name_substr}'"));
    teleport_adjacent_to(sim, pos);
    sim.furniture_action(sid, FurnitureAction::InspectStorage).unwrap();
    sim.take_all_from_world_storage(sid, None).unwrap();
}

#[test]
fn v5_10_all_six_academy_chapters_complete_with_live_examples_and_continue_to_sandbox() {
    assert_eq!(tutorial_chapters().len(), 20);

    // Chapter 1: Willow Ford -> graduation keepsakes -> seamless sandbox continuation.
    let mut ch1 = academy_sim(1, true);
    assert!(ch1.tutorial_state().active);
    assert!(ch1.tutorial_state().academy_mode);
    assert_eq!(ch1.tutorial_state().chapter, 1);
    let snap1 = ch1.tutorial_ui_snapshot();
    assert!(snap1.can_continue_sandbox);
    assert!(snap1.target_tile.is_some(), "step 0 should highlight Mentor Elder Song tile");
    for bit in [
        BIT_TALK_ELDER,
        BIT_MEDITATE,
        BIT_ENTER_CAVERN,
        BIT_COMBAT_TECH,
        BIT_LOOT_PILL,
        BIT_OVERWORLD,
    ] {
        sim_core::tutorial::mark_step(ch1.world_mut(), bit);
    }
    assert!(ch1.tutorial_state().completed);
    ch1.continue_tutorial_in_sandbox();
    assert!(!ch1.tutorial_state().active);
    assert!(!ch1.tutorial_state().safe_practice);

    // Chapter 2: Qi Cultivation, Meridians & Bottleneck Breakthrough (Side-by-side Spirit Vein vs Barren room).
    // Must advance strictly step-by-step: Step 1 -> Step 2 -> Step 3 -> Step 4 (never jumping 1 -> 3).
    let mut ch2 = academy_sim(2, true);
    let p2 = ch2.player().unwrap();
    assert_eq!(ch2.tutorial_ui_snapshot().step_index, 0);
    let elder2 = find_entity_by_name(&mut ch2, "Qingxuan");
    let e2pos = *ch2.world().get::<GridPos>(elder2).unwrap();
    teleport_adjacent_to(&mut ch2, e2pos);
    ch2.submit(Action::Talk(elder2));
    ch2.advance();
    assert_eq!(ch2.tutorial_state().completed_mask & 1, 1);
    assert_eq!(
        ch2.tutorial_ui_snapshot().step_index,
        1,
        "Ch.2 must stop at Step 2/4 (Mend Meridian / Study Sutra) after talking to Elder, never jump to Step 3!"
    );

    let sutra = pickup_floor_item(&mut ch2, "azure_cloud_manual");
    ch2.submit(Action::Use(sutra));
    ch2.advance();
    assert_ne!(ch2.tutorial_state().completed_mask & (1 << 1), 0);
    assert_eq!(ch2.tutorial_ui_snapshot().step_index, 2);

    // Stand on Left Chamber Spirit Vein [7,8] and naturally meditate to bottleneck & full Qi (no manual progress override).
    *ch2.world_mut().get_mut::<GridPos>(p2).unwrap() = GridPos::new(7, 8);
    for _ in 0..8 {
        ch2.submit(Action::Meditate);
        ch2.advance();
        if (ch2.tutorial_state().completed_mask & (1 << 2)) != 0 {
            break;
        }
    }
    assert_ne!(ch2.tutorial_state().completed_mask & (1 << 2), 0);
    assert_eq!(ch2.tutorial_ui_snapshot().step_index, 3);
    ch2.submit(Action::Breakthrough);
    ch2.advance();
    assert_ne!(ch2.tutorial_state().milestone_flags & MS_BREAKTHROUGH_ATTEMPTED, 0);
    assert!(ch2.tutorial_state().completed, "Chapter 2 should complete cleanly: {:?}", ch2.tutorial_state());

    // Chapter 2 alternative path: taking Meridian-Mending Pill (instead of Sutra) also steps 1 -> 2 -> 3 -> 4 cleanly.
    let mut ch2_pill = academy_sim(2, true);
    let p2p = ch2_pill.player().unwrap();
    let e2p = find_entity_by_name(&mut ch2_pill, "Qingxuan");
    let e2p_pos = *ch2_pill.world().get::<GridPos>(e2p).unwrap();
    teleport_adjacent_to(&mut ch2_pill, e2p_pos);
    ch2_pill.submit(Action::Talk(e2p));
    ch2_pill.advance();
    assert_eq!(ch2_pill.tutorial_ui_snapshot().step_index, 1);
    let mend_pill = pickup_floor_item(&mut ch2_pill, "meridian_mending_pill");
    ch2_pill.submit(Action::Use(mend_pill));
    ch2_pill.advance();
    assert_eq!(ch2_pill.tutorial_ui_snapshot().step_index, 2);
    *ch2_pill.world_mut().get_mut::<GridPos>(p2p).unwrap() = GridPos::new(7, 8);
    for _ in 0..8 {
        ch2_pill.submit(Action::Meditate);
        ch2_pill.advance();
        if (ch2_pill.tutorial_state().completed_mask & (1 << 2)) != 0 {
            break;
        }
    }
    assert_eq!(ch2_pill.tutorial_ui_snapshot().step_index, 3);
    ch2_pill.submit(Action::Breakthrough);
    ch2_pill.advance();
    assert!(ch2_pill.tutorial_state().completed);

    // Chapter 3: Harvest -> Stage 1 Plank -> Stage 2 Kit -> Cauldron Brew.
    let mut ch3 = academy_sim(3, true);
    let elder3 = find_entity_by_name(&mut ch3, "Master Lu");
    let e3pos = *ch3.world().get::<GridPos>(elder3).unwrap();
    teleport_adjacent_to(&mut ch3, e3pos);
    ch3.submit(Action::Talk(elder3));
    ch3.advance();

    let tree_pos = GridPos::new(5, 6);
    let tree = ch3
        .world_mut()
        .query::<(sim_core::Entity, &GridPos, &HarvestableNode)>()
        .iter(ch3.world())
        .find(|(_, pos, _)| **pos == tree_pos)
        .map(|(e, _, _)| e)
        .expect("ch3 ironwood tree");
    teleport_adjacent_to(&mut ch3, tree_pos);
    ch3.harvest_node(tree).unwrap();

    // Loot Workshop Supply Chest before crafting Stage 2 kit & brewing cauldron.
    loot_supply_chest(&mut ch3, "Workshop Supply Chest");

    // Stand beside Sawhorse [9,6] and refine logs -> planks.
    teleport_adjacent_to(&mut ch3, GridPos::new(9, 6));
    let saw_idx = sorted_recipes(ch3.content()).iter().position(|r| r.id == "saw_timber_plank").unwrap() as u16;
    ch3.submit(Action::Craft(saw_idx));
    ch3.advance();

    // Stand beside Carpentry Bench [9,8] and craft Ironwood Canopy Bed Kit.
    teleport_adjacent_to(&mut ch3, GridPos::new(9, 8));
    let bed_idx = sorted_recipes(ch3.content()).iter().position(|r| r.id == "craft_carved_bed_kit").unwrap() as u16;
    ch3.submit(Action::Craft(bed_idx));
    ch3.advance();

    // Cauldron Alchemy next to Steady Tripod [21,7].
    teleport_adjacent_to(&mut ch3, GridPos::new(21, 7));
    ch3.natal_alchemy_action(NatalAlchemyAction::BrewEmergentCauldron(CauldronFire::SteadyFlame))
        .unwrap();
    assert!(ch3.tutorial_state().completed, "Chapter 3 should complete cleanly: {:?}", ch3.tutorial_state());

    // Chapter 4: Side-by-Side Live Feng Shui Chambers (Left Supreme vs Right Clashing Baleful).
    let mut ch4 = academy_sim(4, true);
    let left_fs = evaluate_feng_shui(ch4.world(), GridPos::new(7, 6));
    assert!(
        matches!(left_fs.grade, FengShuiGrade::SupremeGrottoHeaven | FengShuiGrade::AuspiciousAbode),
        "Ch.4 Left room should be Auspicious/Supreme: {left_fs:?}"
    );
    assert!(!left_fs.element_clash);
    let right_fs = evaluate_feng_shui(ch4.world(), GridPos::new(23, 7));
    assert!(right_fs.element_clash, "Ch.4 Right room must demonstrate a Fire/Water clash: {right_fs:?}");

    let elder4 = find_entity_by_name(&mut ch4, "Geomancer Lin");
    let e4pos = *ch4.world().get::<GridPos>(elder4).unwrap();
    teleport_adjacent_to(&mut ch4, e4pos);
    ch4.submit(Action::Talk(elder4));
    ch4.advance();
    assert_eq!(ch4.tutorial_ui_snapshot().step_index, 1);
    ch4.tutorial_ui_milestone("feng_shui_overlay");
    assert_eq!(ch4.tutorial_ui_snapshot().step_index, 2);

    // Dismantle clashing furnace at [22,7] -> immediately clears clash & advances step 3 without needing extra turns!
    let furn_sid = ch4
        .world_mut()
        .query::<(&StableId, &GridPos, &PlacedFurniture)>()
        .iter(ch4.world())
        .find(|(_, pos, pf)| **pos == GridPos::new(22, 7) && pf.def_id == "smelting_furnace")
        .map(|(s, _, _)| s.0)
        .expect("ch4 smelting_furnace at 22,7");
    teleport_adjacent_to(&mut ch4, GridPos::new(22, 7));
    ch4.furniture_action(furn_sid, FurnitureAction::StealOrSmash).unwrap();
    assert_eq!(ch4.tutorial_ui_snapshot().step_index, 3);

    // Lay wood floor via Architect tool -> completes step 4!
    loot_supply_chest(&mut ch4, "Dongfu Builder's Chest");
    let p4 = ch4.player().unwrap();
    let p4pos = *ch4.world().get::<GridPos>(p4).unwrap();
    let arch_spot = sim_core::Direction::ALL
        .into_iter()
        .map(|d| p4pos.step(d))
        .find(|&pos| ch4.tile_map().is_walkable(pos) && ch4.tile_map().get(pos) == Tile::Floor)
        .unwrap_or(p4pos);
    ch4.lay_architect_floor(arch_spot, Tile::WoodFloor).unwrap();
    assert_ne!(ch4.tutorial_state().milestone_flags & MS_ARCHITECT_OR_KIT, 0);
    assert!(ch4.tutorial_state().completed, "Chapter 4 should complete cleanly: {:?}", ch4.tutorial_state());

    // Chapter 5: Aura Probe, Commissions/Social, Overworld & World Atlas.
    let mut ch5 = academy_sim(5, true);
    let wanderer = find_entity_by_name(&mut ch5, "Veiled Sword-Wanderer");
    let wpos = *ch5.world().get::<GridPos>(wanderer).unwrap();
    teleport_adjacent_to(&mut ch5, wpos);
    ch5.submit(Action::Probe(wanderer));
    ch5.advance();
    assert_eq!(ch5.tutorial_ui_snapshot().step_index, 1);
    ch5.tutorial_ui_milestone("social_panel");
    assert_eq!(ch5.tutorial_ui_snapshot().step_index, 2);
    ch5.enter_overworld().unwrap();
    assert_eq!(ch5.tutorial_ui_snapshot().step_index, 3);
    ch5.tutorial_ui_milestone("world_atlas");
    assert!(ch5.tutorial_state().completed, "Chapter 5 should complete cleanly: {:?}", ch5.tutorial_state());

    // Chapter 10 (was 6): Ti Xiu, Blood Bath & Pure Soul Sovereign Art ([7] RefineSoulSense must also advance step 4).
    let mut ch6 = academy_sim(10, true);
    let elder6 = find_entity_by_name(&mut ch6, "Sovereign Wuhen");
    let e6pos = *ch6.world().get::<GridPos>(elder6).unwrap();
    teleport_adjacent_to(&mut ch6, e6pos);
    ch6.submit(Action::Talk(elder6));
    ch6.advance();
    assert_eq!(ch6.tutorial_ui_snapshot().step_index, 1);
    let _ = pickup_floor_item(&mut ch6, "meat_bun");
    loot_supply_chest(&mut ch6, "Ascension Supply Chest");
    ch6.ascension_path_action(AscensionPathAction::FeastBeastMeat).unwrap();
    assert_eq!(ch6.tutorial_ui_snapshot().step_index, 2);
    ch6.ascension_path_action(AscensionPathAction::BoilingYaoBloodBath).unwrap();
    assert_eq!(ch6.tutorial_ui_snapshot().step_index, 3);
    ch6.ascension_path_action(AscensionPathAction::RefineSoulSense).unwrap();
    assert!(ch6.tutorial_state().completed, "Chapter 6 should complete cleanly: {:?}", ch6.tutorial_state());

    // Mobile / Touch platform-adaptive tutorial strings never ask the user to Right-click.
    let mobile_chapters = sim_core::tutorial::tutorial_chapters_for(true);
    assert_eq!(mobile_chapters.len(), 20);
    for mc in &mobile_chapters {
        for s in mc.steps {
            assert!(!s.contains("Right-click"), "mobile step should use tap/D-Pad wording: {s}");
        }
    }
    let mob_snap = academy_sim(2, true).tutorial_ui_snapshot_for(true);
    assert!(mob_snap.objective.contains("D-Pad") || mob_snap.objective.contains("Talk"));
}

#[test]
fn v5_10_safe_practice_rescues_lethal_harm_compendium_queries_and_replay_hold() {
    let mut sim = academy_sim(3, true);
    let player = sim.player().unwrap();
    // Cauldron Overdrive blast under Safe Practice must never kill player and keeps HP stabilized.
    // Walk east 1 tile from (12,9) -> (13,9) via recorded Action::Move so ReplayLog stays deterministic!
    sim.submit(Action::Move(sim_core::Direction::E));
    sim.advance();
    let (w_sid, _) = sim
        .world_mut()
        .query::<(&StableId, &GridPos, &PlacedFurniture, Option<&DisplayName>)>()
        .iter(sim.world())
        .find(|(_, _, _, dn)| dn.is_some_and(|d| d.0.contains("Workshop Supply Chest")))
        .map(|(s, p, _, _)| (s.0, *p))
        .expect("Workshop Supply Chest");
    sim.furniture_action(w_sid, FurnitureAction::InspectStorage).unwrap();
    sim.take_all_from_world_storage(w_sid, None).unwrap();
    sim.world_mut().get_mut::<Health>(player).unwrap().current = 4;
    sim.natal_alchemy_action(NatalAlchemyAction::BrewEmergentCauldron(CauldronFire::HeavenlyOverdrive))
        .unwrap();
    assert!(!sim.all_players_dead());
    assert!(sim.world().get::<Health>(player).unwrap().current >= 5);

    // Explicit lethal damage event hits Safe Practice rescue instead of PlayerDead.
    sim.world_mut().get_mut::<Health>(player).unwrap().current = 1;
    let rescued = sim_core::tutorial::try_safe_practice_rescue(sim.world_mut(), player);
    assert!(rescued);
    assert!(sim.world().get::<Health>(player).unwrap().current >= 12);

    // Toggling Safe Practice off/on + UI milestones preserve SaveGame <-> ReplayLog equality.
    sim.set_tutorial_safe_practice(false);
    assert!(!sim.tutorial_state().safe_practice);
    sim.set_tutorial_safe_practice(true);
    sim.tutorial_ui_milestone("feng_shui_overlay");
    let _ = sim.world().get::<Inventory>(player).unwrap().items.len();

    let saved = sim.save();
    let json = saved.to_json();
    let reloaded = SaveGame::from_json(&json).unwrap();
    assert_eq!(reloaded.tutorial, saved.tutorial);
    let mut replayed = Simulation::replay(content(), saved.replay.as_ref().unwrap()).unwrap();
    let resaved = replayed.save();
    assert_eq!(saved.tutorial, resaved.tutorial);

    // Searchable Dao Compendium checks across categories.
    assert!(!query_dao_compendium(4, "feng shui").is_empty());
    assert!(!query_dao_compendium(3, "cauldron").is_empty());
    assert!(!query_dao_compendium(6, "ti xiu").is_empty());
    assert!(query_dao_compendium(0, "").len() >= 20);
}

#[test]
fn phase6_advanced_masterclasses_ch7_to_ch12_zero_reward_and_profession_landmarks() {
    let reg = content();
    // Verify all 8 profession apparel sprites & 4 new NPC definitions exist in creatures.toml.
    for (cid, expected_sprite) in [
        ("merchant", "merchant"),
        ("herbalist", "herbalist"),
        ("blacksmith", "blacksmith"),
        ("shadow_broker", "shadow_broker"),
        ("monastic_abbot", "monastic_monk"),
        ("monastic_disciple", "monastic_disciple"),
        ("vagrant_beggar_elder", "beggar_gaibang"),
        ("beggar_disciple", "beggar_disciple"),
        ("innkeeper", "tavern_innkeeper"),
        ("physician", "wandering_physician"),
    ] {
        let def = reg
            .creatures
            .get(cid)
            .unwrap_or_else(|| panic!("missing creature def {cid}"));
        assert_eq!(
            def.sprite.as_deref().unwrap_or(&def.id),
            expected_sprite,
            "creature {cid} should use distinct sprite {expected_sprite}"
        );
    }

    // Verify OverworldSite::district_info maps Monastery, Beggar Camp, Market Bazaar, Secret Realm & 7★+ Forbidden Ground.
    let mk_site = |kind, faction: &str, danger| sim_core::world_sim::OverworldSite {
        id: 1,
        name: "Test".to_string(),
        kind,
        faction: faction.to_string(),
        biome_id: "willow_ford".to_string(),
        realm_biome: None,
        x: 5,
        y: 5,
        danger,
        prosperity: 50,
        cleared: false,
        active_event: None,
        snapshot: None,
        discovered: true,
        procedural_tag: None,
        gate_rung_cleared: 0,
        footprint: Vec::new(),
    };
    assert_eq!(
        mk_site(sim_core::world_sim::SiteKind::Sect, "golden_bell_monastery", 3).district_info(5, 5, false).unwrap().0,
        "ow_monastery"
    );
    assert_eq!(
        mk_site(sim_core::world_sim::SiteKind::Sect, "beggars_sect", 3).district_info(5, 5, false).unwrap().0,
        "ow_beggar_camp"
    );
    assert_eq!(
        mk_site(sim_core::world_sim::SiteKind::MarketTown, "emerald_market", 1).district_info(5, 5, false).unwrap().0,
        "ow_market_town"
    );
    assert_eq!(
        mk_site(sim_core::world_sim::SiteKind::SecretRealm, "wilds", 4).district_info(5, 5, false).unwrap().0,
        "ow_secret_realm"
    );
    assert_eq!(
        mk_site(sim_core::world_sim::SiteKind::SecretRealm, "wilds", 9).district_info(5, 5, false).unwrap().0,
        "ow_forbidden_ground"
    );

    let count_qi_pills = |sim: &Simulation, p: sim_core::Entity| {
        sim.world()
            .get::<Inventory>(p)
            .unwrap()
            .items
            .iter()
            .filter(|e| sim.world().get::<ItemKind>(**e).is_some_and(|k| k.0 == "qi_gathering_pill"))
            .count()
    };

    // Ch. 9 (was 7): Talk -> Elemental Chemistry -> Dianxue/Medicine -> Steam-Fog Cover (zero reward!).
    let mut ch7 = academy_sim(9, true);
    let p7 = ch7.player().unwrap();
    let stones7 = ch7.wallet(p7).unwrap().low_stones;
    let pills7 = count_qi_pills(&ch7, p7);
    let hua = find_entity_by_name(&mut ch7, "Physician Hua");
    let hpos = *ch7.world().get::<GridPos>(hua).unwrap();
    teleport_adjacent_to(&mut ch7, hpos);
    ch7.submit(Action::Talk(hua));
    ch7.advance();
    assert_eq!(ch7.tutorial_ui_snapshot().step_index, 1);
    // Out-of-order steam-fog visit before step 2 must NOT skip ahead.
    *ch7.world_mut().get_mut::<GridPos>(p7).unwrap() = GridPos::new(22, 8);
    sim_core::tutorial::tick_tutorial(ch7.world_mut());
    assert_eq!(ch7.tutorial_ui_snapshot().step_index, 1);
    sim_core::tutorial::mark_milestone(ch7.world_mut(), sim_core::tutorial::MS_ELEMENTAL_OR_STEAM);
    assert_eq!(ch7.tutorial_ui_snapshot().step_index, 2);
    // Step back off steam fog so Step 3 stops cleanly at step_index 3 before entering fog for Step 4.
    *ch7.world_mut().get_mut::<GridPos>(p7).unwrap() = GridPos::new(14, 12);
    sim_core::tutorial::mark_milestone(ch7.world_mut(), sim_core::tutorial::MS_DIANXUE_OR_MEDICINE);
    assert_eq!(ch7.tutorial_ui_snapshot().step_index, 3);
    *ch7.world_mut().get_mut::<GridPos>(p7).unwrap() = GridPos::new(22, 8);
    sim_core::tutorial::tick_tutorial(ch7.world_mut());
    assert!(ch7.tutorial_state().completed);
    assert_eq!(ch7.wallet(p7).unwrap().low_stones, stones7, "Ch.7 must be zero-reward");
    assert_eq!(count_qi_pills(&ch7, p7), pills7, "Ch.7 must grant no bonus pills");

    // Ch. 6 (was 8): Talk Merchant -> Haggle/Cart -> Auto-Bag/Lock -> Plant Herb Seed (zero reward!).
    let mut ch8 = academy_sim(6, true);
    let p8 = ch8.player().unwrap();
    let stones8 = ch8.wallet(p8).unwrap().low_stones;
    let shen = find_entity_by_name(&mut ch8, "Merchant Shen");
    let spos = *ch8.world().get::<GridPos>(shen).unwrap();
    teleport_adjacent_to(&mut ch8, spos);
    ch8.submit(Action::Talk(shen));
    ch8.advance();
    assert_eq!(ch8.tutorial_ui_snapshot().step_index, 1);
    let shen_sid = ch8.world().get::<StableId>(shen).unwrap().0;
    ch8.roll_merchant_haggle(shen_sid).unwrap();
    assert_eq!(ch8.tutorial_ui_snapshot().step_index, 2);
    loot_supply_chest(&mut ch8, "Merchant Shen");
    ch8.auto_sort_containers().unwrap();
    assert_eq!(ch8.tutorial_ui_snapshot().step_index, 3);
    sim_core::crafts::plant_crop(ch8.world_mut(), p8, "lingzhi").unwrap();
    sim_core::tutorial::tick_tutorial(ch8.world_mut());
    assert!(ch8.tutorial_state().completed);
    assert_eq!(ch8.wallet(p8).unwrap().low_stones, stones8, "Ch.8 must be zero-reward");

    // Ch. 13 (was 9): 5-step Playable Sect Trial Flow (Talk/Start -> Clear Courtyard Stages -> Turn In -> Sect Hub -> Formation Flag).
    let mut ch9 = academy_sim(13, true);
    let p9 = ch9.player().unwrap();
    let stones9 = ch9.wallet(p9).unwrap().low_stones;
    let monk_p = find_entity_by_name(&mut ch9, "Preceptor Abbot");
    let monk_sid = ch9.world().get::<StableId>(monk_p).unwrap().0;
    let mpos = *ch9.world().get::<GridPos>(monk_p).unwrap();
    teleport_adjacent_to(&mut ch9, mpos);
    ch9.sect_trial_dialog_act(monk_sid, "trial_start", "").unwrap();
    sim_core::tutorial::tick_tutorial(ch9.world_mut());
    assert_eq!(ch9.tutorial_ui_snapshot().step_index, 1);
    // Clear Monastic physical stages: Lotus Basin -> Arhat Spar -> 3 Incense Vows.
    let basin_sid = ch9
        .world_mut()
        .query::<(&StableId, &PlacedFurniture)>()
        .iter(ch9.world())
        .find(|(_, pf)| pf.def_id == "lotus_ablution_basin")
        .unwrap()
        .0
        .0;
    let basin_pos = *ch9.world().iter_entities().find(|e| e.get::<StableId>().is_some_and(|s| s.0 == basin_sid)).unwrap().get::<GridPos>().unwrap();
    teleport_adjacent_to(&mut ch9, basin_pos);
    ch9.furniture_action(basin_sid, FurnitureAction::CleanseAndRingBell).unwrap();
    let arhat = find_entity_by_name(&mut ch9, "Arhat Trial Monk");
    ch9.world_mut().get_mut::<Health>(arhat).unwrap().current = 1;
    assert!(sim_core::sect_trials::try_resolve_sect_trial_combat(ch9.world_mut(), arhat, Some(p9)));
    assert_eq!(ch9.sect_politics().active_trial.as_ref().unwrap().stage, 2);
    let brazier_sid = ch9
        .world_mut()
        .query::<(&StableId, &PlacedFurniture)>()
        .iter(ch9.world())
        .find(|(_, pf)| pf.def_id == "ordination_incense_brazier")
        .unwrap()
        .0
        .0;
    let br_pos = *ch9.world().iter_entities().find(|e| e.get::<StableId>().is_some_and(|s| s.0 == brazier_sid)).unwrap().get::<GridPos>().unwrap();
    teleport_adjacent_to(&mut ch9, br_pos);
    for _ in 0..3 {
        ch9.furniture_action(brazier_sid, FurnitureAction::KneelIncenseBrazier).unwrap();
    }
    sim_core::tutorial::tick_tutorial(ch9.world_mut());
    assert_eq!(ch9.tutorial_ui_snapshot().step_index, 2);
    teleport_adjacent_to(&mut ch9, mpos);
    ch9.sect_trial_dialog_act(monk_sid, "trial_turn_in", "").unwrap();
    sim_core::tutorial::tick_tutorial(ch9.world_mut());
    assert_eq!(ch9.tutorial_ui_snapshot().step_index, 3);
    ch9.tutorial_ui_milestone("sect_panel");
    assert_eq!(ch9.tutorial_ui_snapshot().step_index, 4);
    sim_core::crafts::deploy_formation(ch9.world_mut(), p9, "spirit_gathering_array").unwrap();
    sim_core::tutorial::tick_tutorial(ch9.world_mut());
    assert!(ch9.tutorial_state().completed);
    assert_eq!(ch9.wallet(p9).unwrap().low_stones, stones9, "Ch.9 must be zero-reward");

    // Ch. 12 (was 10): Talk Sword-Sage -> Stele/Custom Art -> Natal Fabao -> Cauldron Brew (zero reward!).
    let mut ch10 = academy_sim(12, true);
    let p10 = ch10.player().unwrap();
    let stones10 = ch10.wallet(p10).unwrap().low_stones;
    let yan = find_entity_by_name(&mut ch10, "Sword-Sage Yan");
    let ypos = *ch10.world().get::<GridPos>(yan).unwrap();
    teleport_adjacent_to(&mut ch10, ypos);
    ch10.submit(Action::Talk(yan));
    ch10.advance();
    assert_eq!(ch10.tutorial_ui_snapshot().step_index, 1);
    sim_core::tutorial::mark_milestone(ch10.world_mut(), sim_core::tutorial::MS_CUSTOM_ART);
    assert_eq!(ch10.tutorial_ui_snapshot().step_index, 2);
    sim_core::tutorial::mark_milestone(ch10.world_mut(), sim_core::tutorial::MS_NATAL_FABAO);
    assert_eq!(ch10.tutorial_ui_snapshot().step_index, 3);
    loot_supply_chest(&mut ch10, "Scripture & Pill Chest");
    ch10.natal_alchemy_action(NatalAlchemyAction::BrewEmergentCauldron(CauldronFire::SteadyFlame)).unwrap();
    assert!(ch10.tutorial_state().completed);
    assert_eq!(ch10.wallet(p10).unwrap().low_stones, stones10, "Ch.10 must be zero-reward");

    // Ch. 14 (was 11): Talk Nine-Knot Elder -> Mask/Rumor -> 3-Round Auction -> Sealing Array (zero reward!).
    let mut ch11 = academy_sim(14, true);
    let p11 = ch11.player().unwrap();
    let stones11 = ch11.wallet(p11).unwrap().low_stones;
    let qi_e = find_entity_by_name(&mut ch11, "Nine-Knot Elder Qi");
    let qpos = *ch11.world().get::<GridPos>(qi_e).unwrap();
    teleport_adjacent_to(&mut ch11, qpos);
    ch11.submit(Action::Talk(qi_e));
    ch11.advance();
    assert_eq!(ch11.tutorial_ui_snapshot().step_index, 1);
    let qi_sid = ch11.world().get::<StableId>(qi_e).unwrap().0;
    ch11.converse_npc_topic(qi_sid, "rumors").unwrap();
    assert_eq!(ch11.tutorial_ui_snapshot().step_index, 2);
    ch11.tutorial_ui_milestone("auction_panel");
    assert_eq!(ch11.tutorial_ui_snapshot().step_index, 3);
    sim_core::crafts::deploy_formation(ch11.world_mut(), p11, "four_pillar_sealing_array").unwrap();
    sim_core::tutorial::tick_tutorial(ch11.world_mut());
    assert!(ch11.tutorial_state().completed);
    assert_eq!(ch11.wallet(p11).unwrap().low_stones, stones11, "Ch.11 must be zero-reward");

    // Ch. 16 (was 12): Talk Abbot -> Rootless Body-God Limit-Break (ShatterRootlessCeiling) -> Zero-Qi Art -> Clan/Gate (zero reward!).
    let mut ch12 = academy_sim(16, true);
    let p12 = ch12.player().unwrap();
    let stones12 = ch12.wallet(p12).unwrap().low_stones;
    let abbot = find_entity_by_name(&mut ch12, "Abbot Vajra-Fist");
    let apos = *ch12.world().get::<GridPos>(abbot).unwrap();
    teleport_adjacent_to(&mut ch12, apos);
    ch12.submit(Action::Talk(abbot));
    ch12.advance();
    assert_eq!(ch12.tutorial_ui_snapshot().step_index, 1);
    loot_supply_chest(&mut ch12, "Vajra Armory Chest");
    ch12.ascension_path_action(AscensionPathAction::ShatterRootlessCeiling).unwrap();
    assert_eq!(ch12.tutorial_ui_snapshot().step_index, 2);
    sim_core::tutorial::mark_milestone(ch12.world_mut(), sim_core::tutorial::MS_ZERO_QI_MARTIAL);
    assert_eq!(ch12.tutorial_ui_snapshot().step_index, 3);
    ch12.tutorial_ui_milestone("clan_panel");
    assert!(ch12.tutorial_state().completed);
    assert_eq!(ch12.wallet(p12).unwrap().low_stones, stones12, "Ch.12 must be zero-reward");
}

#[test]
fn all_20_tutorial_chapters_keep_npcs_stationary() {
    for ch in 1..=20u8 {
        let mut sim = academy_sim(ch, true);
        let initial_positions: std::collections::BTreeMap<u64, GridPos> = sim
            .world()
            .iter_entities()
            .filter(|e| {
                e.get::<DirectPlayerControl>().is_none()
                    && e.get::<CreatureKind>().is_some()
                    && e.get::<Dead>().is_none()
            })
            .filter_map(|e| Some((e.get::<StableId>()?.0, *e.get::<GridPos>()?)))
            .collect();
        for _ in 0..30 {
            sim.submit(Action::Wait);
            let _ = sim.advance_until_input();
        }
        for (sid, start_pos) in &initial_positions {
            if let Some(now_pos) = sim
                .world()
                .iter_entities()
                .find(|e| e.get::<StableId>().is_some_and(|s| s.0 == *sid))
                .and_then(|e| e.get::<GridPos>().copied())
            {
                assert_eq!(
                    now_pos, *start_pos,
                    "Tutorial Ch.{ch}: NPC sid={sid} moved from {start_pos:?} to {now_pos:?}!"
                );
            }
        }
    }
}

#[test]
fn playable_sect_entrance_trials_all_5_traditions_writ_custom_and_replay() {
    use sim_core::components::{AuraStance, SpiritRoot};
    use sim_core::sect::SectRank;
    use sim_core::sect_politics::SectPoliticsState;
    use sim_core::world_history::{CustomSectFatePolicy, CustomSectSpec, CustomSectTradition};

    let helper_furn = |sim: &mut Simulation, def_id: &str| -> (u64, GridPos) {
        let e = sim
            .world()
            .iter_entities()
            .find(|e| e.get::<PlacedFurniture>().is_some_and(|pf| pf.def_id == def_id))
            .unwrap_or_else(|| panic!("missing trial furniture {def_id}"));
        (e.get::<StableId>().unwrap().0, *e.get::<GridPos>().unwrap())
    };
    let helper_npc = |sim: &mut Simulation, substr: &str| -> (sim_core::Entity, u64, GridPos) {
        let e = sim
            .world()
            .iter_entities()
            .find(|e| e.get::<DisplayName>().is_some_and(|d| d.0.contains(substr)) && e.get::<Dead>().is_none())
            .unwrap_or_else(|| panic!("missing NPC {substr}"));
        (e.id(), e.get::<StableId>().unwrap().0, *e.get::<GridPos>().unwrap())
    };

    // 1. Orthodox 3-Gate (Evil-Heart Concealment + Prodigy Pillar + Fast Spar -> Direct Inner Disciple) + Replay/Save!
    let mut s_orth = academy_sim(13, true);
    let p = s_orth.player().unwrap();
    if let Some(mut c) = s_orth.world_mut().get_mut::<Cultivation>(p) {
        c.karma = -25;
        c.heart_demon = 50;
    }
    if let Some(mut sr) = s_orth.world_mut().get_mut::<SpiritRoot>(p) {
        sr.0 = "no_root".to_string(); // Ti Xiu pillar-crack prodigy!
    }
    sim_core::weiya::set_aura_stance(s_orth.world_mut(), p, AuraStance::Concealed);
    s_orth.world_mut().resource_mut::<sim_core::tianji_scrolls::TianjiState>().mask_active = true;
    if let Some(mut ls) = s_orth.world_mut().get_mut::<sim_core::skills::LearnedSkills>(p) {
        ls.core.insert(sim_core::skills::SkillId::HeartCalm, sim_core::skills::SkillProgress { level: 10, xp: 0, hinted: true });
        ls.core.insert(sim_core::skills::SkillId::BreathStealth, sim_core::skills::SkillProgress { level: 10, xp: 0, hinted: true });
    }
    let (_, ex_sid, ex_pos) = helper_npc(&mut s_orth, "Proctor Xuan");
    teleport_adjacent_to(&mut s_orth, ex_pos);
    s_orth.sect_trial_dialog_act(ex_sid, "trial_cycle_peak", "").unwrap();
    s_orth.sect_trial_dialog_act(ex_sid, "trial_start_conceal", "").unwrap();
    let (m_sid, m_pos) = helper_furn(&mut s_orth, "jasper_heart_mirror");
    teleport_adjacent_to(&mut s_orth, m_pos);
    s_orth.furniture_action(m_sid, FurnitureAction::TouchHeartMirror).unwrap();
    let (p_sid, p_pos) = helper_furn(&mut s_orth, "elemental_spirit_pillar");
    teleport_adjacent_to(&mut s_orth, p_pos);
    s_orth.furniture_action(p_sid, FurnitureAction::ChannelSpiritPillar).unwrap();
    assert!(s_orth.sect_politics().active_trial.as_ref().unwrap().prodigy_pillar);
    // Mid-trial save round-trip preserves exact state hash.
    let mid_json = s_orth.save().to_json();
    let mut mid_loaded = Simulation::load(content(), &SaveGame::from_json(&mid_json).unwrap()).unwrap();
    assert_eq!(mid_loaded.state_hash(), s_orth.state_hash());
    let (disc_e, _, _) = helper_npc(&mut s_orth, "Senior Trial Disciple");
    s_orth.world_mut().get_mut::<Health>(disc_e).unwrap().current = 1;
    assert!(sim_core::sect_trials::try_resolve_sect_trial_combat(s_orth.world_mut(), disc_e, Some(p)));
    teleport_adjacent_to(&mut s_orth, ex_pos);
    let turn_in_msg = s_orth.sect_trial_dialog_act(ex_sid, "trial_turn_in", "").unwrap();
    assert!(turn_in_msg.contains("Inner Disciple"), "Prodigy must earn Inner Disciple: {turn_in_msg}");
    assert_eq!(s_orth.sect_politics().rank, SectRank::InnerDisciple);
    assert!(s_orth.sect_politics().infiltrated_evil_heart);

    // 2. Demonic 2-rival Blood-Pit + 1 HP knockout toss-out & retry + tally pickup + ruthless finish.
    let mut s_dem = academy_sim(13, true);
    let pd = s_dem.player().unwrap();
    let (_, ov_sid, ov_pos) = helper_npc(&mut s_dem, "Overseer Xue");
    teleport_adjacent_to(&mut s_dem, ov_pos);
    s_dem.sect_trial_dialog_act(ov_sid, "trial_start", "").unwrap();
    // Simulate 1 HP knockout haul-out & recovery retry.
    s_dem.world_mut().get_mut::<Health>(pd).unwrap().current = 1;
    assert!(sim_core::sect_trials::try_resolve_sect_trial_combat(s_dem.world_mut(), pd, None));
    assert!(s_dem.sect_politics().active_trial.as_ref().unwrap().bout_awaiting_retry);
    s_dem.world_mut().get_mut::<Health>(pd).unwrap().current = s_dem.world().get::<Health>(pd).unwrap().max;
    s_dem.sect_trial_dialog_act(ov_sid, "trial_retry_bout", "").unwrap();
    let (r1, _, _) = helper_npc(&mut s_dem, "Blood-Pit Initiate #1");
    let (r2, r2_sid, _) = helper_npc(&mut s_dem, "Blood-Pit Initiate #2");
    s_dem.world_mut().get_mut::<Health>(r1).unwrap().current = 1;
    assert!(sim_core::sect_trials::try_resolve_sect_trial_combat(s_dem.world_mut(), r1, Some(pd)));
    s_dem.world_mut().get_mut::<Health>(r2).unwrap().current = 1;
    assert!(sim_core::sect_trials::try_resolve_sect_trial_combat(s_dem.world_mut(), r2, Some(pd)));
    sim_core::sect_trials::handle_downed_rival_fate(&mut s_dem, r2_sid, true, true).unwrap();
    sim_core::sect_trials::on_trial_item_picked_up(s_dem.world_mut(), "blood_pit_iron_tally");
    let dem_msg = s_dem.sect_trial_dialog_act(ov_sid, "trial_turn_in", "").unwrap();
    assert!(dem_msg.contains("Black Wind"));

    // 3. Monastic Brazier step-away reset check.
    let mut s_mon = academy_sim(13, true);
    let pm = s_mon.player().unwrap();
    let (_, ab_sid, ab_pos) = helper_npc(&mut s_mon, "Preceptor Abbot");
    teleport_adjacent_to(&mut s_mon, ab_pos);
    s_mon.sect_trial_dialog_act(ab_sid, "trial_start", "").unwrap();
    let (b_sid, b_pos) = helper_furn(&mut s_mon, "lotus_ablution_basin");
    teleport_adjacent_to(&mut s_mon, b_pos);
    s_mon.furniture_action(b_sid, FurnitureAction::CleanseAndRingBell).unwrap();
    if let Some(ref mut at) = s_mon.world_mut().resource_mut::<SectPoliticsState>().active_trial {
        at.stage = 2;
    }
    let (br_sid, br_pos) = helper_furn(&mut s_mon, "ordination_incense_brazier");
    teleport_adjacent_to(&mut s_mon, br_pos);
    s_mon.furniture_action(br_sid, FurnitureAction::KneelIncenseBrazier).unwrap();
    assert_eq!(s_mon.sect_politics().active_trial.as_ref().unwrap().sub_progress, 1);
    *s_mon.world_mut().get_mut::<GridPos>(pm).unwrap() = GridPos::new(10, 14);
    sim_core::sect_trials::tick_sect_trial(s_mon.world_mut());
    assert_eq!(s_mon.sect_politics().active_trial.as_ref().unwrap().sub_progress, 0);

    // 4. Beggars' Sect: 2 distinct NPC alms + eavesdrop + stick bout.
    let mut s_beg = academy_sim(13, true);
    let pb = s_beg.player().unwrap();
    let (_, bg_sid, bg_pos) = helper_npc(&mut s_beg, "Elder Nine-Knot");
    let (_, _, p1_pos) = helper_npc(&mut s_beg, "Market Passerby #1");
    let (_, _, p2_pos) = helper_npc(&mut s_beg, "Market Passerby #2");
    teleport_adjacent_to(&mut s_beg, bg_pos);
    s_beg.sect_trial_dialog_act(bg_sid, "trial_start", "").unwrap();
    teleport_adjacent_to(&mut s_beg, p1_pos);
    s_beg.beg_for_alms().unwrap();
    teleport_adjacent_to(&mut s_beg, p2_pos);
    s_beg.beg_for_alms().unwrap();
    assert_eq!(s_beg.sect_politics().active_trial.as_ref().unwrap().stage, 1);
    s_beg.eavesdrop_crowd_secrets().unwrap();
    assert_eq!(s_beg.sect_politics().active_trial.as_ref().unwrap().stage, 2);
    let bg_e = s_beg.world().iter_entities().find(|e| e.get::<StableId>().is_some_and(|s| s.0 == bg_sid)).unwrap().id();
    s_beg.world_mut().get_mut::<Health>(bg_e).unwrap().current = 1;
    assert!(sim_core::sect_trials::try_resolve_sect_trial_combat(s_beg.world_mut(), bg_e, Some(pb)));
    let bg_msg = s_beg.sect_trial_dialog_act(bg_sid, "trial_turn_in", "").unwrap();
    assert!(bg_msg.contains("Nine-Knot") || bg_msg.contains("Beggars"));

    // 5. 35c Sweeper Chores: sweep 3 gate-step debris tiles.
    let mut s_sw = academy_sim(13, true);
    let (_, sw_ex_sid, sw_ex_pos) = helper_npc(&mut s_sw, "Proctor Xuan");
    teleport_adjacent_to(&mut s_sw, sw_ex_pos);
    s_sw.sect_trial_dialog_act(sw_ex_sid, "trial_start_sweeper", "").unwrap();
    for _ in 0..3 {
        let (dsid, dpos) = helper_furn(&mut s_sw, "courtyard_step_debris");
        teleport_adjacent_to(&mut s_sw, dpos);
        s_sw.furniture_action(dsid, FurnitureAction::SweepStepDebris).unwrap();
    }
    assert!(s_sw.sect_politics().active_trial.as_ref().unwrap().ready_to_turn_in());
    s_sw.sect_trial_dialog_act(sw_ex_sid, "trial_turn_in", "").unwrap();
    assert_eq!(s_sw.sect_politics().rank, SectRank::Sweeper);

    // 6. Town Recruiter Trial Invitation Writ + World Forge Custom Sect courtyard check.
    let mut s_town = Simulation::new(
        content(),
        WorldConfig { seed: 9123, biome: Some("market_town".to_string()), ..Default::default() },
    )
    .unwrap();
    s_town.advance_until_input();
    let rec_sid = *s_town.sect_politics().recruiter_leads.keys().next().expect("Market Town must spawn a Sect Envoy Recruiter");
    let writ_msg = s_town.sect_trial_dialog_act(rec_sid, "claim_trial_writ", "").unwrap();
    assert!(writ_msg.contains("Invitation Writ"));
    assert!(
        s_town
            .quest_log()
            .quests
            .iter()
            .any(|q| q.stream == sim_core::quests::QuestStream::SectEntranceTrial)
    );
    let cs = sim_core::world_history::CustomSectEntry {
        faction_id: "custom_monastery_lotus".to_string(),
        spec: CustomSectSpec {
            name: "Iron Lotus Abbey".to_string(),
            tradition: CustomSectTradition::Monastic,
            element: sim_core::content::Element::Metal,
            emergence_year: 0,
            fate_policy: CustomSectFatePolicy::ProtectedAnchor,
        },
        ..Default::default()
    };
    s_town.world_mut().resource_mut::<sim_core::world_sim::WorldState>().history.custom_sects.push(cs);
    assert_eq!(
        sim_core::sect_trials::tradition_for_faction(s_town.world(), "custom_monastery_lotus"),
        sim_core::sect_trials::SectTrialTradition::Monastic
    );
}
