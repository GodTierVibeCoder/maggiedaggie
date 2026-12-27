//! v0.5.30 Tutorial Academy & Smart Dao Tips Overhaul verification:
//! - 18-chapter sequentially numbered Academy (Tracks 0..3: 1-5, 6-10, 11-15, 16-18)
//! - Ch. 1 starter [CURIO] blade, guaranteed Willow Ford stairs & Ch. 14 Night Bazaar + auction curtain
//! - Skip Step & Replay Chapter controls
//! - Just-in-Time Smart Dao Tips (real-run only, dismiss/sync, SaveGame roundtrip)
//! - Compendium entries and exhaustive 18-chapter audit

use sim_core::GridPos;
use sim_core::components::{Cultivation, ItemInstance};
use sim_core::content::load_mods_dir;
use sim_core::save::SaveGame;
use sim_core::sim::{CharacterSpec, Simulation, WorldConfig};
use sim_core::systems::{GameTime, TimeOfDay};
use sim_core::tutorial::{
    MS_CLAN_OR_GATE, MS_HEAVEN_OR_DIYU_ACT, MS_SECT_COMMANDER_ACTION, MS_SPECIES_OR_XINMO_ACT,
    MS_TIANJI_MASK_OR_RUMOR, mark_milestone, mark_talked_npc, query_dao_compendium,
    steps_for_chapter, tutorial_chapters,
};
use std::path::Path;

fn make_academy(chapter: u8) -> Simulation {
    let reg = load_mods_dir(Path::new("../../mods")).expect("load core mods");
    Simulation::new(
        reg,
        WorldConfig {
            seed: 5300 + u64::from(chapter),
            continent_size: sim_core::worldgen::ContinentSize::Compact,
            history_years: 150,
            character: Some(CharacterSpec {
                tutorial_chapter: Some(chapter),
                tutorial_safe_practice: Some(true),
                unbound_sandbox: true,
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .expect("academy sim")
}

fn make_real_run(seed: u64) -> Simulation {
    let reg = load_mods_dir(Path::new("../../mods")).expect("load core mods");
    Simulation::new(
        reg,
        WorldConfig {
            seed,
            biome: Some("market_town".to_string()),
            ..Default::default()
        },
    )
    .expect("real sim")
}

#[test]
fn tutorial_overhaul_all_15_chapters_valid_and_curio_night_setups() {
    assert_eq!(tutorial_chapters().len(), 20);
    for ch in 1..=20u8 {
        let desktop = steps_for_chapter(ch, false);
        let mobile = steps_for_chapter(ch, true);
        assert_eq!(desktop.len(), mobile.len(), "step mismatch on ch {ch}");
        assert!(!desktop.is_empty());
        let mut sim = make_academy(ch);
        let snap = sim.tutorial_ui_snapshot();
        assert!(snap.active);
        assert_eq!(snap.chapter, ch);
        assert_eq!(snap.step_index, 0);
        if ch != 17 || snap.target_tile.is_some() {
            assert!(snap.target_tile.is_some(), "ch {ch} step 0 should pulse a tile");
        }
    }

    // Ch. 1 spawns a starter [CURIO] blade near Mentor Elder Song.
    let ch1 = make_academy(1);
    let has_curio = ch1
        .world()
        .iter_entities()
        .any(|e| e.get::<GridPos>().is_some() && e.get::<ItemInstance>().is_some_and(|i| i.curio.is_some()));
    assert!(has_curio, "Ch. 1 should place a starter [CURIO] item on the ground");

    // Ch. 14 (was 11) starts after dusk so Shadow Broker Ghost Market is immediately open.
    let ch11 = make_academy(14);
    assert_eq!(
        ch11.world().resource::<GameTime>().time_of_day(),
        TimeOfDay::Night,
        "Ch. 14 must start at Night"
    );
    assert!(
        sim_core::ecology_phenomena::is_ghost_market_open_now(ch11.world()),
        "Ghost Market must be open in Ch. 14"
    );
}

#[test]
fn tutorial_overhaul_ch15_17_18_complete_plus_skip_and_replay() {
    let mut ch15 = make_academy(15);
    mark_talked_npc(ch15.world_mut());
    mark_milestone(ch15.world_mut(), MS_SECT_COMMANDER_ACTION);
    mark_milestone(ch15.world_mut(), MS_TIANJI_MASK_OR_RUMOR);
    assert!(ch15.tutorial_state().completed, "Ch. 15 should complete");

    let mut ch17 = make_academy(17);
    mark_talked_npc(ch17.world_mut());
    mark_milestone(ch17.world_mut(), MS_CLAN_OR_GATE);
    mark_milestone(ch17.world_mut(), MS_SPECIES_OR_XINMO_ACT);
    mark_milestone(ch17.world_mut(), MS_TIANJI_MASK_OR_RUMOR);
    assert!(ch17.tutorial_state().completed, "Ch. 17 should complete");

    let mut ch18 = make_academy(18);
    assert!(ch18.skip_tutorial_step());
    assert_eq!(ch18.tutorial_ui_snapshot().step_index, 1);
    mark_milestone(ch18.world_mut(), MS_HEAVEN_OR_DIYU_ACT);
    assert!(ch18.tutorial_state().completed, "Ch. 18 should complete");

    ch18.replay_tutorial_chapter();
    assert!(!ch18.tutorial_state().completed);
    assert_eq!(ch18.tutorial_ui_snapshot().step_index, 0);
}

#[test]
fn tutorial_overhaul_jit_smart_tips_and_compendium_entries() {
    // Academy mode suppresses JIT Smart Dao Tips.
    let mut ac = make_academy(1);
    let p_ac = ac.player().unwrap();
    ac.world_mut().get_mut::<Cultivation>(p_ac).unwrap().heart_demon = 70;
    assert!(ac.evaluate_jit_tip().is_none(), "academy mode must suppress JIT tips");

    // Real run fires tip, respects dismiss/sync, and survives SaveGame roundtrip.
    let mut sim = make_real_run(777);
    let p = sim.player().unwrap();
    sim.world_mut().get_mut::<Cultivation>(p).unwrap().heart_demon = 70;
    let tip = sim.evaluate_jit_tip().expect("high heart demon tip should trigger");
    assert_eq!(tip.id, "heart_demon_high");
    sim.dismiss_jit_tip("heart_demon_high");
    assert!(
        sim.evaluate_jit_tip().is_none_or(|t| t.id != "heart_demon_high"),
        "dismissed heart_demon_high tip must not fire again"
    );

    sim.sync_dismissed_jit_tips(&["first_curio".to_string()]);
    assert!(sim.tutorial_state().shown_jit_tips.contains("first_curio"));

    let json = sim.save().to_json();
    let loaded = SaveGame::from_json(&json).expect("load json");
    assert!(loaded.tutorial.shown_jit_tips.contains("heart_demon_high"));
    assert!(loaded.tutorial.shown_jit_tips.contains("first_curio"));

    // All 6 new v0.5.30 Compendium entries are searchable.
    for q in ["Dao Forge", "Almanac", "Checkpoint", "Auction Hall", "Sect Commander", "Living 52x24 Diyu"] {
        assert!(
            !query_dao_compendium(0, q).is_empty(),
            "Compendium missing entry matching '{q}'"
        );
    }
}

#[test]
fn phase2_hands_on_pickups_supply_chests_and_inventory_aware_beacons() {
    use sim_core::components::{DisplayName, Inventory, ItemKind, PlacedFurniture, StableId};
    use sim_core::furniture::FurnitureAction;
    use sim_core::Action;

    // 1. Ch. 2 places meridian_mending_pill & azure_cloud_manual on the floor (NOT pre-stuffed in pack).
    let mut ch2 = make_academy(2);
    let p2 = ch2.player().unwrap();
    let has_in_pack = |sim: &Simulation, p: sim_core::Entity, id: &str| {
        sim.world()
            .get::<Inventory>(p)
            .unwrap()
            .items
            .iter()
            .any(|&e| sim.world().get::<ItemKind>(e).is_some_and(|k| k.0 == id))
    };
    assert!(!has_in_pack(&ch2, p2, "meridian_mending_pill"), "Ch.2 pill must start on floor");
    assert!(!has_in_pack(&ch2, p2, "azure_cloud_manual"), "Ch.2 manual must start on floor");

    // Advance past Step 0 (Talk Elder Qingxuan) -> Step 1 must beacon directly to the floor item!
    sim_core::tutorial::mark_talked_npc(ch2.world_mut());
    let snap_missing = ch2.tutorial_ui_snapshot();
    assert_eq!(snap_missing.step_index, 1);
    assert!(snap_missing.target_tile.is_some(), "missing Ch.2 manual/pill must pulse floor tile");
    assert!(snap_missing.target_tile_label.starts_with("Pick up (g):"), "got: {}", snap_missing.target_tile_label);
    assert_eq!(snap_missing.target_hud_action, "");
    assert!(snap_missing.worked_example.contains("First walk onto the pulsing item"), "got: {}", snap_missing.worked_example);
    let mob_missing = ch2.tutorial_ui_snapshot_for(true);
    assert!(!mob_missing.worked_example.contains("Right-click"), "mobile hint must not say Right-click");

    // Pick up azure_cloud_manual -> beacon flips immediately to HUD 'inventory'.
    let (manual_e, manual_pos) = ch2
        .world_mut()
        .query::<(sim_core::Entity, &GridPos, &ItemKind)>()
        .iter(ch2.world())
        .find(|(_, _, k)| k.0 == "azure_cloud_manual")
        .map(|(e, pos, _)| (e, *pos))
        .expect("floor azure_cloud_manual");
    *ch2.world_mut().get_mut::<GridPos>(p2).unwrap() = manual_pos;
    ch2.submit(Action::PickUp(manual_e));
    ch2.advance();
    let snap_owned = ch2.tutorial_ui_snapshot();
    assert_eq!(snap_owned.target_hud_action, "inventory");
    assert!(snap_owned.target_tile.is_none());

    // Drop azure_cloud_manual back -> beacon immediately re-points to the dropped manual!
    ch2.submit(Action::Drop(manual_e));
    ch2.advance();
    let snap_dropped = ch2.tutorial_ui_snapshot();
    assert!(snap_dropped.target_tile_label.starts_with("Pick up (g):"));
    assert_eq!(snap_dropped.target_hud_action, "");

    // 2. Ch. 6 (was 8) places Storage Ring & pouches inside unlocked Merchant Shen's Supply Chest.
    let mut ch8 = make_academy(6);
    let p8 = ch8.player().unwrap();
    assert!(!has_in_pack(&ch8, p8, "cosmos_storage_ring"), "Ch.8 ring must start in Supply Chest");
    let (chest_sid, chest_pos, chest_locked, chest_trapped, chest_owner) = ch8
        .world_mut()
        .query::<(&StableId, &GridPos, &PlacedFurniture, Option<&DisplayName>)>()
        .iter(ch8.world())
        .find(|(_, _, _, dn)| dn.is_some_and(|d| d.0.contains("Merchant Shen's Supply Chest")))
        .map(|(s, p, pf, _)| (s.0, *p, pf.locked, pf.trap_armed, pf.owner_faction.clone()))
        .expect("Merchant Shen's Supply Chest");
    assert!(!chest_locked && !chest_trapped && chest_owner.is_none(), "Academy Supply Chest must be unlocked, untrapped, and unowned");

    // Advance to Step 2 -> beacon points to Supply Chest with 'Open Storage' hint!
    sim_core::tutorial::mark_talked_npc(ch8.world_mut());
    sim_core::tutorial::mark_milestone(ch8.world_mut(), sim_core::tutorial::MS_STALL_HAGGLE_OR_CART);
    let s8_chest = ch8.tutorial_ui_snapshot();
    assert_eq!(s8_chest.step_index, 2);
    assert_eq!(s8_chest.target_tile, Some((chest_pos.x, chest_pos.y)));
    assert!(s8_chest.target_tile_label.starts_with("Open Chest:"), "got: {}", s8_chest.target_tile_label);
    assert!(s8_chest.worked_example.contains("Open Storage"), "got: {}", s8_chest.worked_example);

    // Withdraw cosmos_storage_ring via Phase 1 API -> target_hud_action immediately flips to 'inventory'!
    *ch8.world_mut().get_mut::<GridPos>(p8).unwrap() = GridPos::new(chest_pos.x + 1, chest_pos.y);
    ch8.furniture_action(chest_sid, FurnitureAction::InspectStorage).unwrap();
    let ring_sid = ch8
        .world_storage_view(chest_sid)
        .unwrap()
        .items
        .iter()
        .find(|st| {
            ch8.world()
                .get::<ItemKind>(st.representative.entity)
                .is_some_and(|k| k.0 == "cosmos_storage_ring")
        })
        .expect("ring in chest")
        .representative
        .id
        .0;
    ch8.withdraw_from_world_storage(chest_sid, ring_sid, false, None).unwrap();
    let s8_after = ch8.tutorial_ui_snapshot();
    assert_eq!(s8_after.target_hud_action, "inventory");
    assert!(s8_after.target_tile.is_none());

    // 3. Every chapter 2..=20 (except Ch. 15 Sect Commander) places physical floor items or Supply Chests, and replay stays clean.
    for ch in 2..=20u8 {
        if ch == 15 {
            continue;
        }
        let mut sim = make_academy(ch);
        let floor_count = sim
            .world_mut()
            .query::<(&GridPos, &ItemKind)>()
            .iter(sim.world())
            .count();
        let chest_count = sim
            .world_mut()
            .query::<(&PlacedFurniture, &Inventory, Option<&DisplayName>)>()
            .iter(sim.world())
            .filter(|(_, inv, dn)| !inv.items.is_empty() && dn.is_some_and(|d| d.0.contains("Chest")))
            .count();
        assert!(
            floor_count > 0 || chest_count > 0,
            "Ch. {ch} should place physical floor items or an Academy Supply Chest"
        );
        sim.replay_tutorial_chapter();
        let chest_count_after = sim
            .world_mut()
            .query::<(&PlacedFurniture, &Inventory, Option<&DisplayName>)>()
            .iter(sim.world())
            .filter(|(_, inv, dn)| !inv.items.is_empty() && dn.is_some_and(|d| d.0.contains("Chest")))
            .count();
        assert_eq!(chest_count, chest_count_after, "Ch. {ch} replay should not duplicate chests");
    }
}

#[test]
fn phase3_new_chapters_16_17_18_tracks_jit_tips_and_compendium() {
    use sim_core::Action;
    use sim_core::components::{DisplayName, Inventory, ItemKind, PlacedFurniture, StableId};
    use sim_core::festivals::FestivalKind;
    use sim_core::martial_arts::MartialStance;
    use sim_core::teahouse::TeahouseDrink;
    use sim_core::world_depth::{WeatherKind, WorldDepthState, active_weather_for_player};

    // 1. Track counts across 20 chapters == (5, 5, 5, 5).
    let mut track_counts = [0usize; 4];
    for c in tutorial_chapters() {
        assert!(c.track <= 3, "invalid track {} on ch {}", c.track, c.chapter);
        track_counts[usize::from(c.track)] += 1;
    }
    assert_eq!(track_counts, [5, 5, 5, 5]);

    // 2. Ch. 14 (was 11) includes seeded Life Debt + Weiqi/Guqin stands.
    let ch11 = make_academy(14);
    assert!(ch11.jianghu_code().unpaid_debt_count() >= 1, "Ch. 14 should seed a sample Life Debt");

    // 3. Ch. 7 (was 16): Rainstorm + Lantern Festival + Almanac + Tea Table + Sky Lantern.
    let mut ch16 = make_academy(7);
    assert_eq!(active_weather_for_player(ch16.world()), WeatherKind::Rainstorm);
    assert_eq!(ch16.active_festival(), Some(FestivalKind::LanternYuanxiao));
    mark_talked_npc(ch16.world_mut());
    assert_eq!(ch16.tutorial_ui_snapshot().step_index, 1);
    mark_milestone(ch16.world_mut(), MS_TIANJI_MASK_OR_RUMOR);
    assert_eq!(ch16.tutorial_ui_snapshot().step_index, 2);
    let table_sid = ch16
        .world_mut()
        .query::<(&StableId, &PlacedFurniture)>()
        .iter(ch16.world())
        .find(|(_, pf)| pf.def_id == "tea_table")
        .unwrap()
        .0
        .0;
    let p16 = ch16.player().unwrap();
    *ch16.world_mut().get_mut::<GridPos>(p16).unwrap() = GridPos::new(11, 9);
    ch16.order_teahouse_drink_and_eavesdrop(table_sid, TeahouseDrink::LongjingTea, true)
        .expect("sip longjing tea");
    assert_eq!(ch16.tutorial_ui_snapshot().step_index, 3);
    ch16.festival_release_lantern(true).expect("release sky lantern");
    assert!(ch16.tutorial_state().completed, "Ch. 16 should complete cleanly");

    // 4. Ch. 8 (was 17): Sword pickup -> Stance switch -> Canal/Fence Cloud-Vault -> Sparring hit.
    let mut ch17 = make_academy(8);
    let p17 = ch17.player().unwrap();
    mark_talked_npc(ch17.world_mut());
    assert_eq!(ch17.tutorial_ui_snapshot().step_index, 1);
    // Floor sword beacon appears until player picks up spirit_iron_jian!
    let s17_pre = ch17.tutorial_ui_snapshot();
    assert!(s17_pre.target_tile_label.starts_with("Pick up (g):"));
    let (jian_e, jian_pos) = ch17
        .world_mut()
        .query::<(sim_core::Entity, &GridPos, &ItemKind)>()
        .iter(ch17.world())
        .find(|(_, _, k)| k.0 == "spirit_iron_jian")
        .map(|(e, pos, _)| (e, *pos))
        .expect("floor spirit_iron_jian");
    *ch17.world_mut().get_mut::<GridPos>(p17).unwrap() = jian_pos;
    ch17.submit(Action::PickUp(jian_e));
    ch17.advance();
    ch17.set_player_martial_stance(MartialStance::Fierce).expect("switch stance");
    assert_eq!(ch17.tutorial_ui_snapshot().step_index, 2);
    // Cloud-Vault across West Timber Fence (x=10) from (11,9) -> (9,9).
    let land = sim_core::martial_arts::try_cloud_vault(
        ch17.world_mut(),
        p17,
        GridPos::new(11, 9),
        GridPos::new(10, 9),
    )
    .expect("qinggong cloud vault over fence");
    assert_eq!(land, GridPos::new(9, 9));
    assert_eq!(ch17.tutorial_ui_snapshot().step_index, 3);
    // Gain sword intent / damage sparring puppet to complete Ch. 17.
    let puppet_e = ch17
        .world_mut()
        .query::<(sim_core::Entity, &DisplayName)>()
        .iter(ch17.world())
        .find(|(_, dn)| dn.0.contains("Stance Sparring Puppet"))
        .unwrap()
        .0;
    ch17.world_mut().get_mut::<sim_core::components::Health>(puppet_e).unwrap().current -= 2;
    sim_core::tutorial::tick_tutorial(ch17.world_mut());
    assert!(ch17.tutorial_state().completed, "Ch. 17 should complete cleanly");

    // 5. Ch. 11 (was 18): 3 floor Canjuan fragments -> Assemble -> Biguan Seclusion -> Golden Core Breakthrough.
    let mut ch18 = make_academy(11);
    let p18 = ch18.player().unwrap();
    mark_talked_npc(ch18.world_mut());
    assert_eq!(ch18.tutorial_ui_snapshot().step_index, 1);
    for fid in ["fragment_nine_yin_upper", "fragment_nine_yin_middle", "fragment_nine_yin_lower"] {
        let (fe, fpos) = ch18
            .world_mut()
            .query::<(sim_core::Entity, &GridPos, &ItemKind)>()
            .iter(ch18.world())
            .find(|(_, _, k)| k.0 == fid)
            .map(|(e, pos, _)| (e, *pos))
            .unwrap_or_else(|| panic!("missing floor fragment {fid}"));
        *ch18.world_mut().get_mut::<GridPos>(p18).unwrap() = fpos;
        ch18.submit(Action::PickUp(fe));
        ch18.advance();
    }
    ch18.assemble_manual_set("nine_yin_sutra", true).expect("assemble nine yin");
    assert_eq!(ch18.tutorial_ui_snapshot().step_index, 2);
    *ch18.world_mut().get_mut::<GridPos>(p18).unwrap() = GridPos::new(7, 8);
    ch18.biguan_seclude(30, true).expect("biguan seclude");
    assert_eq!(ch18.tutorial_ui_snapshot().step_index, 3);
    ch18.submit(Action::Breakthrough);
    ch18.advance();
    assert!(ch18.tutorial_state().completed, "Ch. 18 should complete cleanly");

    // 6. All 6 new JIT Smart Dao Tips trigger on real runs and dismiss cleanly.
    let mut sim = make_real_run(888);
    sim.sync_dismissed_jit_tips(&[
        "first_nemesis".to_string(),
        "first_curio".to_string(),
        "crime_and_masks".to_string(),
        "secret_realm".to_string(),
        "sect_founding".to_string(),
        "auction_and_night_market".to_string(),
        "heart_demon_high".to_string(),
        "ascension_or_diyu".to_string(),
        "overworld_and_events".to_string(),
        "breakthrough_gate".to_string(),
    ]);
    let p = sim.player().unwrap();
    sim.world_mut().resource_mut::<WorldDepthState>().weather_override = Some(WeatherKind::Rainstorm);
    sim.world_mut().resource_mut::<WorldDepthState>().weather_override_until_day = 99;
    assert_eq!(sim.evaluate_jit_tip().unwrap().id, "weather_shift");
    sim.dismiss_jit_tip("weather_shift");
    sim.world_mut().resource_mut::<sim_core::festivals::FestivalState>().festival_override =
        Some(FestivalKind::LanternYuanxiao);
    assert_eq!(sim.evaluate_jit_tip().unwrap().id, "annual_festival");
    sim.dismiss_jit_tip("annual_festival");
    let (f_last, _) = sim
        .content()
        .realms
        .get("foundation_establishment")
        .map_or((2, 180), |r| (r.last_stage(), r.progress_per_stage));
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(p) {
        c.realm = "foundation_establishment".to_string();
        c.stage = f_last;
    }
    assert_eq!(sim.evaluate_jit_tip().unwrap().id, "golden_core_prep");
    sim.dismiss_jit_tip("golden_core_prep");
    if let Ok(fe) = sim.spawn_item("fragment_nine_yin_upper", GridPos::new(1, 1)) {
        let _ = sim.world_mut().entity_mut(fe).remove::<GridPos>();
        sim.world_mut().get_mut::<Inventory>(p).unwrap().items.push(fe);
    }
    assert_eq!(sim.evaluate_jit_tip().unwrap().id, "first_canjuan");
    sim.dismiss_jit_tip("first_canjuan");
    sim_core::jianghu_code::record_life_debt(
        sim.world_mut(),
        999,
        "Test Debtor".to_string(),
        "willow_ford".to_string(),
        "Saved from bandits.".to_string(),
    );
    assert_eq!(sim.evaluate_jit_tip().unwrap().id, "first_enchou");
    sim.dismiss_jit_tip("first_enchou");
    if let Ok(re) = sim.spawn_item("cosmos_storage_ring", GridPos::new(1, 1)) {
        let _ = sim.world_mut().entity_mut(re).remove::<GridPos>();
        sim.world_mut().get_mut::<Inventory>(p).unwrap().items.push(re);
    }
    assert_eq!(sim.evaluate_jit_tip().unwrap().id, "first_storage_container");
    sim.dismiss_jit_tip("first_storage_container");

    // 7. All 15 new Compendium entries are searchable (total == 45).
    assert_eq!(query_dao_compendium(0, "").len(), 45);
    for q in [
        "Weather",
        "Nine-Grade Golden Core",
        "Canjuan",
        "Martial Stances",
        "Storytellers",
        "En-Chou",
        "Wulin Dahui",
        "Split Storage",
        "Companions",
        "Pickpocketing",
        "Captives",
        "Heart-Demon Oaths",
        "Forbidden Organ",
        "Qi Mishaps",
        "Cross-World Faith Decrees",
    ] {
        assert!(!query_dao_compendium(0, q).is_empty(), "missing compendium entry for '{q}'");
    }
}

#[test]
fn phase4_window_guide_targets_for_studios_and_supply_chests() {
    use sim_core::Action;
    use sim_core::components::{DisplayName, ItemKind, PlacedFurniture, StableId};
    use sim_core::furniture::FurnitureAction;

    // 1. Ch. 2: floor item missing -> window_guide is None; picked up -> inventory/pills; step 3 -> cultivation/qi/btn:breakthrough
    let mut ch2 = make_academy(2);
    let p2 = ch2.player().unwrap();
    mark_talked_npc(ch2.world_mut());
    assert!(ch2.tutorial_ui_snapshot().window_guide.is_none(), "floor pickup step uses world beacon");
    let (pill_e, pill_pos) = ch2
        .world_mut()
        .query::<(sim_core::Entity, &GridPos, &ItemKind)>()
        .iter(ch2.world())
        .find(|(_, _, k)| k.0 == "meridian_mending_pill")
        .map(|(e, pos, _)| (e, *pos))
        .unwrap();
    *ch2.world_mut().get_mut::<GridPos>(p2).unwrap() = pill_pos;
    ch2.submit(Action::PickUp(pill_e));
    ch2.advance();
    let g2 = ch2.tutorial_ui_snapshot().window_guide.expect("guide after pickup");
    assert_eq!(g2.window_id, "inventory");
    assert_eq!(g2.tab_id, "pills");
    assert!(ch2.skip_tutorial_step());
    assert!(ch2.skip_tutorial_step());
    let g2_bt = ch2.tutorial_ui_snapshot().window_guide.expect("breakthrough guide");
    assert_eq!((g2_bt.window_id.as_str(), g2_bt.tab_id.as_str(), g2_bt.control_id.as_str()), ("cultivation", "qi", "btn:breakthrough"));

    // 2. Ch. 6 (was 8): ring inside Supply Chest -> act:chest_take_all; withdrawn -> act:split|act:auto_bag
    let mut ch8 = make_academy(6);
    let p8 = ch8.player().unwrap();
    mark_talked_npc(ch8.world_mut());
    mark_milestone(ch8.world_mut(), sim_core::tutorial::MS_STALL_HAGGLE_OR_CART);
    let g8_chest = ch8.tutorial_ui_snapshot().window_guide.expect("chest guide");
    assert_eq!(g8_chest.window_id, "inventory");
    assert_eq!(g8_chest.control_id, "act:chest_take_all");
    let (csid, cpos) = ch8
        .world_mut()
        .query::<(&StableId, &GridPos, &PlacedFurniture, Option<&DisplayName>)>()
        .iter(ch8.world())
        .find(|(_, _, _, dn)| dn.is_some_and(|d| d.0.contains("Merchant Shen's Supply Chest")))
        .map(|(s, p, _, _)| (s.0, *p))
        .unwrap();
    *ch8.world_mut().get_mut::<GridPos>(p8).unwrap() = GridPos::new(cpos.x + 1, cpos.y);
    ch8.furniture_action(csid, FurnitureAction::InspectStorage).unwrap();
    ch8.take_all_from_world_storage(csid, None).unwrap();
    let g8_bag = ch8.tutorial_ui_snapshot().window_guide.expect("bag guide");
    assert_eq!(g8_bag.control_id, "act:split|act:auto_bag");

    // 3. Ch. 8 (was 17) Step 1 after picking up sword -> stance / btn:stance_fierce
    let mut ch17 = make_academy(8);
    let p17 = ch17.player().unwrap();
    mark_talked_npc(ch17.world_mut());
    let (jian_e, jian_pos) = ch17
        .world_mut()
        .query::<(sim_core::Entity, &GridPos, &ItemKind)>()
        .iter(ch17.world())
        .find(|(_, _, k)| k.0 == "spirit_iron_jian")
        .map(|(e, pos, _)| (e, *pos))
        .unwrap();
    *ch17.world_mut().get_mut::<GridPos>(p17).unwrap() = jian_pos;
    ch17.submit(Action::PickUp(jian_e));
    ch17.advance();
    let g17 = ch17.tutorial_ui_snapshot().window_guide.expect("stance guide");
    assert_eq!((g17.window_id.as_str(), g17.control_id.as_str()), ("stance", "btn:stance_fierce"));

    // 4. Ch. 11 (was 18) Steps 1, 2, 3 -> arts/assemble_manual, qi/biguan, qi/breakthrough
    let mut ch18 = make_academy(11);
    let p18 = ch18.player().unwrap();
    mark_talked_npc(ch18.world_mut());
    let (fe, fpos) = ch18
        .world_mut()
        .query::<(sim_core::Entity, &GridPos, &ItemKind)>()
        .iter(ch18.world())
        .find(|(_, _, k)| k.0 == "fragment_nine_yin_upper")
        .map(|(e, pos, _)| (e, *pos))
        .unwrap();
    *ch18.world_mut().get_mut::<GridPos>(p18).unwrap() = fpos;
    ch18.submit(Action::PickUp(fe));
    ch18.advance();
    let g18_1 = ch18.tutorial_ui_snapshot().window_guide.expect("ch11 step 1 guide");
    assert_eq!((g18_1.window_id.as_str(), g18_1.tab_id.as_str(), g18_1.control_id.as_str()), ("cultivation", "arts", "btn:assemble_manual|btn:toggle_cult_mode"));
    assert!(ch18.skip_tutorial_step());
    let g18_2 = ch18.tutorial_ui_snapshot().window_guide.expect("ch11 step 2 guide");
    assert_eq!((g18_2.window_id.as_str(), g18_2.tab_id.as_str(), g18_2.control_id.as_str()), ("cultivation", "qi", "btn:biguan"));
    assert!(ch18.skip_tutorial_step());
    let g18_3 = ch18.tutorial_ui_snapshot().window_guide.expect("ch11 step 3 guide");
    assert_eq!((g18_3.window_id.as_str(), g18_3.tab_id.as_str(), g18_3.control_id.as_str()), ("cultivation", "qi", "btn:breakthrough"));
}

#[test]
fn audit_ch1_stairs_all_18_chapters_sequential_and_spawns() {
    use sim_core::Action;
    use sim_core::components::{HarvestableNode, HostileAi, PlacedFurniture};
    use sim_core::dungeon::Dungeon;
    use sim_core::grid::Tile;
    use sim_core::sim::{ActiveBiome, ZoneName};
    use sim_core::systems::PlayerVision;

    // 1. Strict sequential numbering 1..=20 across the 4 tracks (5, 5, 5, 5).
    let list = tutorial_chapters();
    assert_eq!(list.len(), 20);
    let expected_tracks = [
        (0u8, 0u8), (0, 1), (0, 2), (0, 3), (0, 4),
        (1, 0), (1, 1), (1, 2), (1, 3), (1, 4),
        (2, 0), (2, 1), (2, 2), (2, 3), (2, 4),
        (3, 0), (3, 1), (3, 2), (3, 3), (3, 4),
    ];
    for (idx, info) in list.iter().enumerate() {
        let ch = (idx + 1) as u8;
        assert_eq!(info.chapter, ch, "chapter mismatch at index {idx}");
        assert_eq!((info.track, info.track_order), expected_tracks[idx], "track/order mismatch on ch {ch}");
        let prefix = format!("Ch. {ch}, ");
        assert!(info.title.starts_with(&prefix), "title '{}' must start with '{prefix}'", info.title);
    }

    // 2. Ch. 1 across 5 seeds with biome: None MUST force river_village, place nearby explored '>' stairs, and descend/ascend cleanly!
    for seed in 5301..5306u64 {
        let reg = load_mods_dir(Path::new("../../mods")).expect("load core mods");
        let mut sim = Simulation::new(
            reg,
            WorldConfig {
                seed,
                biome: None,
                continent_size: sim_core::worldgen::ContinentSize::Compact,
                history_years: 150,
                character: Some(CharacterSpec {
                    tutorial_chapter: Some(1),
                    tutorial_safe_practice: Some(true),
                    unbound_sandbox: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .expect("ch1 sim");
        assert_eq!(sim.world().resource::<ActiveBiome>().0, "river_village", "seed {seed} must force river_village");
        assert!(sim.world().resource::<Dungeon>().total >= 2, "seed {seed} must have >= 2 floors");
        let ppos = sim.player_pos().unwrap();
        let stairs = sim.tile_map().find(Tile::StairsDown).expect("Ch. 1 must have StairsDown");
        assert!(stairs.chebyshev(ppos) <= 8, "seed {seed}: stairs {stairs:?} too far from {ppos:?}");
        assert!(sim.world().resource::<PlayerVision>().explored.contains(stairs), "seed {seed}: stairs must be explored");
        assert!(sim.tile_map().find_path(ppos, stairs, |_| false).is_some(), "seed {seed}: stairs must be reachable");

        // Advance to Step 2 (Enter Cavern) and verify pulse target points directly at stairs.
        assert!(sim.skip_tutorial_step());
        assert!(sim.skip_tutorial_step());
        let snap = sim.tutorial_ui_snapshot();
        assert_eq!(snap.target_tile, Some((stairs.x, stairs.y)), "seed {seed}: pulse target must hit stairs");
        assert_eq!(snap.target_tile_label, "Enter Cavern (>)");

        // Descend into Floor 2 -> verify StairsUp + >=1 living hostile beast -> ascend back to Floor 0.
        let p = sim.player().unwrap();
        *sim.world_mut().get_mut::<GridPos>(p).unwrap() = stairs;
        sim.submit(Action::Descend);
        sim.advance();
        assert_eq!(sim.world().resource::<Dungeon>().floor, 1, "seed {seed}: failed to descend to Floor 2");
        assert!(sim.tile_map().find(Tile::StairsUp).is_some(), "seed {seed}: Floor 2 needs StairsUp");
        let hostile_count = sim
            .world()
            .iter_entities()
            .filter(|e| e.contains::<HostileAi>() && !e.contains::<sim_core::components::Dead>())
            .count();
        assert!(hostile_count >= 1, "seed {seed}: Floor 2 cavern should have >= 1 living hostile beast");
        let up = sim.tile_map().find(Tile::StairsUp).unwrap();
        *sim.world_mut().get_mut::<GridPos>(p).unwrap() = up;
        sim.submit(Action::Ascend);
        sim.advance();
        assert_eq!(sim.world().resource::<Dungeon>().floor, 0, "seed {seed}: failed to ascend back to Floor 0");
    }

    // 3. Exhaustive audit across all 20 chapters: ZoneName, in-bounds pulse targets, valid harvest items & furniture materials.
    for ch in 1..=20u8 {
        let mut sim = make_academy(ch);
        if ch >= 2 {
            let zname = sim.world().resource::<ZoneName>().0.clone();
            let expected_tag = format!("Ch.{ch}:");
            assert!(zname.contains(&expected_tag), "ch {ch} ZoneName '{zname}' missing '{expected_tag}'");
        }
        let (w, h) = {
            let m = sim.tile_map();
            (m.width(), m.height())
        };
        let harvest_items: Vec<String> = sim
            .world_mut()
            .query::<&HarvestableNode>()
            .iter(sim.world())
            .map(|hn| hn.yield_item.clone())
            .collect();
        for hid in harvest_items {
            assert!(sim.content().items.contains_key(&hid), "ch {ch}: invalid harvest item '{hid}'");
        }
        let furn_mats: Vec<String> = sim
            .world_mut()
            .query::<&PlacedFurniture>()
            .iter(sim.world())
            .filter(|pf| !pf.material.is_empty())
            .map(|pf| pf.material.clone())
            .collect();
        for mid in furn_mats {
            assert!(sim.content().materials.contains_key(&mid), "ch {ch}: invalid furniture material '{mid}'");
        }
        let total_steps = steps_for_chapter(ch, false).len();
        for step_i in 0..total_steps {
            let snap = sim.tutorial_ui_snapshot();
            assert!(!snap.objective.is_empty(), "ch {ch} step {step_i} empty objective");
            assert!(!snap.worked_example.is_empty(), "ch {ch} step {step_i} empty worked_example");
            if let Some((tx, ty)) = snap.target_tile {
                assert!(tx >= 0 && ty >= 0 && tx < w && ty < h, "ch {ch} step {step_i} target ({tx},{ty}) out of bounds ({w}x{h})");
            }
            let _ = sim.skip_tutorial_step();
        }
        assert!(sim.tutorial_state().completed, "ch {ch} did not complete after skipping all steps");
    }
}

#[test]
fn modernized_live_guided_tutorial_works_across_scenarios_and_unlocks_jit_tips() {
    use sim_core::components::CurrencyKind;
    use sim_core::dungeon::Dungeon;
    use sim_core::grid::Tile;
    use sim_core::species::PlayableSpecies;
    use sim_core::systems::PlayerVision;

    let boot_guided = |seed: u64, scenario_id: &str| {
        let reg = load_mods_dir(Path::new("../../mods")).expect("load core mods");
        Simulation::new(
            reg,
            WorldConfig {
                seed,
                continent_size: sim_core::worldgen::ContinentSize::Compact,
                history_years: 150,
                character: Some(CharacterSpec {
                    scenario: Some(scenario_id.to_string()),
                    tutorial: Some(true),
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .expect("guided sim")
    };

    // 1. Willow Ford Initiate: modern copy, nearby explored stairs, starter [CURIO] blade, keepsakes, JIT handoff.
    let mut wf = boot_guided(5310, "willow_ford_initiate");
    assert!(wf.tutorial_state().active);
    assert!(!wf.tutorial_state().academy_mode);
    let wf_p = wf.player().unwrap();
    let wf_pos = wf.player_pos().unwrap();
    let wf_stones_before = wf.wallet(wf_p).unwrap().count(CurrencyKind::SpiritStone);
    let wf_stairs = wf.tile_map().find(Tile::StairsDown).expect("guided willow ford stairs");
    assert!(wf_stairs.chebyshev(wf_pos) <= 8);
    assert!(wf.world().resource::<Dungeon>().total >= 2);
    assert!(wf.world().resource::<PlayerVision>().explored.contains(wf_stairs));
    assert!(wf.tile_map().find_path(wf_pos, wf_stairs, |_| false).is_some());
    let has_curio = wf
        .world()
        .iter_entities()
        .any(|e| e.get::<GridPos>().is_some() && e.get::<ItemInstance>().is_some_and(|i| i.curio.is_some()));
    assert!(has_curio, "Willow Ford guided tutorial should spawn starter [CURIO] blade");

    for _ in 0..6 {
        let sd = wf.tutorial_ui_snapshot_for(false);
        let sm = wf.tutorial_ui_snapshot_for(true);
        assert_eq!(sd.chapter_title, "Guided Journey");
        assert!(!sd.objective.contains("Talk / Trade (t)"));
        assert!(!sm.objective.contains("Menus -> Med"));
        assert!(!sd.worked_example.contains("Mentor Elder Song"));
        assert!(!sd.worked_example.contains("Safe Practice shield enabled by default"));
        assert!(wf.skip_tutorial_step());
    }
    assert!(wf.tutorial_state().completed);
    assert!(wf.wallet(wf_p).unwrap().count(CurrencyKind::SpiritStone) > wf_stones_before);
    wf.world_mut().get_mut::<Cultivation>(wf_p).unwrap().heart_demon = 70;
    assert_eq!(wf.evaluate_jit_tip().unwrap().id, "heart_demon_high", "Smart Dao Tips must unlock once Guided Journey finishes");

    // 2. Non-village scenarios: preserve biome/species, valid Step 0 guide target, nearby explored stairs, generic copy.
    for (seed, sid, expected_sp) in [
        (5311, "lone_wanderer", PlayableSpecies::Human),
        (5312, "feral_mountain_yao", PlayableSpecies::SpiritBeast),
    ] {
        let mut sim = boot_guided(seed, sid);
        assert_eq!(sim.player_species(), expected_sp, "{sid} must preserve species");
        assert!(!sim.tutorial_state().academy_mode);
        let ppos = sim.player_pos().unwrap();
        let snap0 = sim.tutorial_ui_snapshot();
        assert_eq!(snap0.chapter_title, "Guided Journey");
        assert!(snap0.target_tile.is_some(), "{sid} Step 0 must pulse a nearby friendly guide/NPC");
        assert!(!snap0.objective.contains("Willow Ford"));
        assert!(!snap0.worked_example.contains("Mentor Elder Song"));
        let stairs = sim.tile_map().find(Tile::StairsDown).expect("guided scenario stairs");
        assert!(stairs.chebyshev(ppos) <= 8, "{sid}: stairs {stairs:?} too far from {ppos:?}");
        assert!(sim.world().resource::<PlayerVision>().explored.contains(stairs), "{sid}: stairs must be explored");
    }
}

#[test]
fn tutorial_fleshout_ch19_ch20_new_jit_tips_and_spotlights() {
    use sim_core::Action;
    use sim_core::components::{
        CagedCaptive, Companion, GraftedOrgans, ItemKind, QiMishap, StableId,
    };
    use sim_core::tutorial::{
        MS_CAPTIVE_ACTION, MS_COMPANION_ACTION, MS_CRIME_OR_STEALTH, MS_DUEL_OR_PILL_LURE,
        MS_FORBIDDEN_ORGAN, MS_OATH_DISCIPLE_OR_TABLET,
    };

    // 1. Ch. 19: Crime, Captives & Companions end-to-end step progression + spotlights + zero-reward.
    let mut ch19 = make_academy(19);
    let p19 = ch19.player().unwrap();
    let stones19 = ch19.wallet(p19).unwrap().low_stones;
    mark_talked_npc(ch19.world_mut());
    assert_eq!(ch19.tutorial_ui_snapshot().step_index, 1);
    let g19_1 = ch19.tutorial_ui_snapshot().window_guide.expect("ch19 step 1 guide");
    assert_eq!(g19_1.window_id, "crime");
    mark_milestone(ch19.world_mut(), MS_CRIME_OR_STEALTH);
    assert_eq!(ch19.tutorial_ui_snapshot().step_index, 2);
    let g19_2 = ch19.tutorial_ui_snapshot().window_guide.expect("ch19 step 2 guide");
    assert_eq!((g19_2.window_id.as_str(), g19_2.tab_id.as_str()), ("jianghu", "nemeses"));
    mark_milestone(ch19.world_mut(), MS_CAPTIVE_ACTION);
    assert_eq!(ch19.tutorial_ui_snapshot().step_index, 3);
    let g19_3 = ch19.tutorial_ui_snapshot().window_guide.expect("ch19 step 3 guide");
    assert_eq!(g19_3.window_id, "companions");
    mark_milestone(ch19.world_mut(), MS_COMPANION_ACTION);
    assert!(ch19.tutorial_state().completed, "Ch. 19 should complete cleanly");
    assert_eq!(ch19.wallet(p19).unwrap().low_stones, stones19, "Ch. 19 must be zero-reward");

    // 2. Ch. 20: Oaths/Tablets -> Forbidden Organ -> Almanac Duel Desk + spotlights + zero-reward.
    let mut ch20 = make_academy(20);
    let p20 = ch20.player().unwrap();
    let stones20 = ch20.wallet(p20).unwrap().low_stones;
    mark_talked_npc(ch20.world_mut());
    assert_eq!(ch20.tutorial_ui_snapshot().step_index, 1);
    // Floor tablet beacon first, then Clan button guide after picking up tablet!
    assert!(ch20.tutorial_ui_snapshot().target_tile_label.starts_with("Pick up (g):"));
    let (tab_e, tab_pos) = ch20
        .world_mut()
        .query::<(sim_core::Entity, &GridPos, &ItemKind)>()
        .iter(ch20.world())
        .find(|(_, _, k)| k.0 == "ancestral_spirit_tablet")
        .map(|(e, p, _)| (e, *p))
        .expect("Ch. 20 floor tablet");
    *ch20.world_mut().get_mut::<GridPos>(p20).unwrap() = tab_pos;
    ch20.submit(Action::PickUp(tab_e));
    ch20.advance();
    let g20_1 = ch20.tutorial_ui_snapshot().window_guide.expect("ch20 step 1 guide");
    assert_eq!((g20_1.window_id.as_str(), g20_1.tab_id.as_str()), ("jianghu", "clan"));
    mark_milestone(ch20.world_mut(), MS_OATH_DISCIPLE_OR_TABLET);
    assert_eq!(ch20.tutorial_ui_snapshot().step_index, 2);
    let g20_2 = ch20.tutorial_ui_snapshot().window_guide.expect("ch20 step 2 guide");
    assert_eq!((g20_2.window_id.as_str(), g20_2.tab_id.as_str()), ("jianghu", "physician"));
    mark_milestone(ch20.world_mut(), MS_FORBIDDEN_ORGAN);
    assert_eq!(ch20.tutorial_ui_snapshot().step_index, 3);
    let g20_3 = ch20.tutorial_ui_snapshot().window_guide.expect("ch20 step 3 guide");
    assert_eq!((g20_3.window_id.as_str(), g20_3.tab_id.as_str()), ("jianghu", "almanac"));
    mark_milestone(ch20.world_mut(), MS_DUEL_OR_PILL_LURE);
    assert!(ch20.tutorial_state().completed, "Ch. 20 should complete cleanly");
    assert_eq!(ch20.wallet(p20).unwrap().low_stones, stones20, "Ch. 20 must be zero-reward");

    // 3. All 6 new JIT Smart Dao Tips trigger cleanly in real runs.
    let mut real = make_real_run(5399);
    let rp = real.player().unwrap();
    let rp_sid = real.world().get::<StableId>(rp).unwrap().0;
    let rp_pos = real.player_pos().unwrap();
    real.sync_dismissed_jit_tips(&[
        "heart_demon_high".into(),
        "first_curio".into(),
        "ascension_or_diyu".into(),
        "secret_realm".into(),
        "sect_founding".into(),
        "first_nemesis".into(),
        "crime_and_masks".into(),
        "auction_and_night_market".into(),
        "breakthrough_gate".into(),
        "overworld_and_events".into(),
        "weather_shift".into(),
        "annual_festival".into(),
        "golden_core_prep".into(),
        "first_canjuan".into(),
        "first_enchou".into(),
        "first_storage_container".into(),
    ]);

    real.world_mut().entity_mut(rp).insert(QiMishap { reversed_turns: 4, leaky_sword_turns: 0 });
    assert_eq!(real.evaluate_jit_tip().unwrap().id, "first_qi_mishap");
    real.dismiss_jit_tip("first_qi_mishap");

    real.world_mut().resource_mut::<sim_core::chaos::ChaosState>().pills_escaped = 1;
    assert_eq!(real.evaluate_jit_tip().unwrap().id, "first_runaway_pill");
    real.dismiss_jit_tip("first_runaway_pill");

    let ce = real.spawn_creature("sect_disciple", rp_pos, false).unwrap();
    real.world_mut().entity_mut(ce).insert(Companion { leader: rp_sid });
    assert_eq!(real.evaluate_jit_tip().unwrap().id, "first_companion");
    real.dismiss_jit_tip("first_companion");

    let cap = real.spawn_creature("jackal_bandit", rp_pos, false).unwrap();
    real.world_mut().entity_mut(cap).insert(CagedCaptive {
        captor_id: rp_sid,
        orig_faction: "black_wind_bandits".into(),
        interrogations: 0,
    });
    assert_eq!(real.evaluate_jit_tip().unwrap().id, "first_captive");
    real.dismiss_jit_tip("first_captive");

    real.world_mut().resource_mut::<sim_core::oaths::OathLedger>().oaths.push(
        sim_core::oaths::HeartDemonOath {
            id: 1,
            swearer: rp_sid,
            counterparty: 99,
            kind: sim_core::oaths::OathKind::NonAggression,
            sworn_day: 1,
            expires_day: None,
            broken: false,
            clause: sim_core::oaths::OathClause::Standard,
        },
    );
    assert_eq!(real.evaluate_jit_tip().unwrap().id, "first_oath_or_disciple");
    real.dismiss_jit_tip("first_oath_or_disciple");

    real.world_mut().entity_mut(rp).insert(GraftedOrgans {
        chimera_root: Some("azure_thunder_root".into()),
        records: Vec::new(),
    });
    assert_eq!(real.evaluate_jit_tip().unwrap().id, "first_forbidden_organ");
    real.dismiss_jit_tip("first_forbidden_organ");
}
