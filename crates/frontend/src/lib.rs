//! Engine-agnostic front-end over `sim_core`.
//!
//! Handles all keyboard/mouse input state machines, context menus, inventory/profile/modal
//! screens, and biome-palette sprite indexing without depending on Bevy or Godot.

pub mod game;
pub mod input;
pub mod sprites;
pub mod ui;

pub use game::{Game, default_save_path};
pub use input::{Frontend, Key, TouchContextSnapshot};
pub use sprites::{SpriteIndexLibrary, hydrate_external_portrait_pngs};
pub use ui::{EndScreenSnapshot, HudSnapshot, InventorySnapshot, MenuSnapshot, ModalSnapshot, ProfileGauge, ProfileSnapshot};

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn mods_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods")
    }

    #[test]
    fn inventory_look_targeting_profile_and_save_load_work_without_window() {
        let mut fe = Frontend::load(&mods_dir(), 42, None, false, false, false).unwrap();
        assert!(fe.sprites.len() >= 20);

        // Open inventory -> pick 'a' (wielded weapon) -> item menu opens.
        fe.handle_key(Key::I, false);
        assert!(fe.inventory_snapshot((1280.0, 800.0)).is_some());
        fe.handle_key(Key::A, false);
        assert!(fe.menu_snapshot().is_some());
        fe.handle_key(Key::Escape, false);
        fe.handle_key(Key::Escape, false);
        assert!(fe.inventory_snapshot((1280.0, 800.0)).is_none());

        // Look mode + Enter opens tile context menu at player's feet.
        fe.handle_key(Key::X, false);
        assert!(fe.cursor_snapshot().is_some());
        fe.handle_key(Key::Enter, false);
        let menu = fe.menu_snapshot().unwrap();
        assert!(menu.rows.iter().any(|(label, _)| label.contains("Character profile") || label.contains("Status window")));
        fe.handle_key(Key::Escape, false);
        fe.handle_key(Key::Escape, false);

        // Profile screen exposes 96x96 RGBA portrait & 6 switchable status tabs.
        fe.handle_key(Key::F, false);
        let prof = fe.profile_snapshot().unwrap();
        assert_eq!(prof.portrait_size, 96);
        assert_eq!(prof.portrait_rgba.len(), 96 * 96 * 4);
        assert_eq!(prof.tabs.len(), 6);
        assert_eq!(prof.active_tab, 0);
        fe.handle_key(Key::Digit4, false);
        let skills_tab = fe.profile_snapshot().unwrap();
        assert_eq!(skills_tab.active_tab, 3);
        fe.handle_key(Key::F, false);

        // Technique slot 1 (Iron Palm) aims and Tab cycles / Esc cancels.
        fe.handle_key(Key::Digit1, false);
        assert!(fe.cursor_snapshot().is_some());
        fe.handle_key(Key::Tab, false);
        fe.handle_key(Key::Escape, false);

        // Auto-collect settings menu toggles and keeps open.
        fe.handle_key(Key::P, false);
        assert!(fe.menu_snapshot().is_some());
        fe.handle_key(Key::Digit1, false);
        assert!(fe.menu_snapshot().is_some());
        fe.handle_key(Key::Escape, false);

        // Mod Validation Report modal opens with `[` and reports 0 errors.
        fe.handle_key(Key::BracketLeft, false);
        let mod_modal = fe.modal_snapshot().unwrap();
        assert!(mod_modal.title.contains("0 error(s)"));
        fe.handle_key(Key::Escape, false);

        // Controls guide opens with F1, `?`, or toolbar `controls` action and toggles off.
        fe.handle_key(Key::F1, false);
        let ctrl_modal = fe.modal_snapshot().unwrap();
        assert!(ctrl_modal.title.contains("Controls"));
        fe.handle_key(Key::F1, false);
        assert!(fe.modal_snapshot().is_none());

        fe.handle_key(Key::Slash, true);
        assert!(fe.modal_snapshot().is_some());
        fe.trigger_action("controls");
        assert!(fe.modal_snapshot().is_none());

        // Shift+F toggles Visual Feng Shui Overlay and F9 opens Architect Mode menu cleanly.
        assert!(!fe.ui.feng_shui_overlay);
        fe.handle_key(Key::F, true);
        assert!(fe.ui.feng_shui_overlay);
        fe.handle_key(Key::F, true);
        assert!(!fe.ui.feng_shui_overlay);

        fe.handle_key(Key::F9, false);
        let arch_menu = fe.menu_snapshot().expect("architect mode menu open");
        assert!(arch_menu.rows.iter().any(|(l, _)| l.contains("Lay Wood Floor")));
        fe.handle_key(Key::Escape, false);
    }

    #[test]
    fn playtest_frontend_full_ui_modals_v4_crafting_and_overworld_transition() {
        let mut fe = Frontend::load(&mods_dir(), 777, None, false, false, false).unwrap();
        let mut rev = fe.ui_revision();

        // 1. Every modal trigger_action opens cleanly with non-empty title & content and toggles off.
        let modal_actions = [
            "family",
            "chronicles",
            "world_atlas",
            "quests",
            "empire",
            "body_soul",
            "leaderboards",
            "diplomacy",
            "natal",
            "physician",
            "phenomena",
            "celestial",
            "sect_overview",
            "nemeses",
            "mod_report",
            "controls",
        ];
        for action in modal_actions {
            fe.trigger_action(action);
            let modal = fe
                .modal_snapshot()
                .unwrap_or_else(|| panic!("trigger_action(\"{action}\") failed to open modal"));
            assert!(!modal.title.trim().is_empty(), "empty modal title for {action}");
            assert!(!modal.lines.is_empty(), "empty modal lines for {action}");
            let next_rev = fe.ui_revision();
            assert!(next_rev > rev, "revision must advance when opening {action}");
            fe.trigger_action(action);
            assert!(fe.modal_snapshot().is_none(), "trigger_action(\"{action}\") failed to toggle off");
            rev = fe.ui_revision();
        }

        // 2. Menu/overlay trigger actions: profile tabs, crafting, cultivation, sect, court, feng shui, architect.
        fe.trigger_action("profile");
        for tab in 0..6 {
            fe.trigger_action(&format!("profile_tab:{tab}"));
            let prof = fe.profile_snapshot().expect("profile open");
            assert_eq!(prof.active_tab, tab);
            assert!(!prof.tabs[tab].is_empty());
        }
        fe.trigger_action("profile");
        assert!(fe.profile_snapshot().is_none());

        for menu_action in ["crafting", "cultivation", "sect", "court", "architect"] {
            fe.trigger_action(menu_action);
            let m = fe
                .menu_snapshot()
                .unwrap_or_else(|| panic!("trigger_action(\"{menu_action}\") failed to open menu"));
            assert!(!m.rows.is_empty(), "empty menu rows for {menu_action}");
            fe.handle_key(Key::Escape, false);
            assert!(fe.menu_snapshot().is_none(), "Escape failed to close {menu_action}");
        }

        fe.trigger_action("feng_shui_overlay");
        assert!(fe.ui.feng_shui_overlay);
        fe.trigger_action("feng_shui_overlay");
        assert!(!fe.ui.feng_shui_overlay);

        // 3. Overworld transition + travel + save/load round-trip.
        fe.trigger_action("overworld");
        let ow_rev = fe.ui_revision();
        assert!(ow_rev > rev);
        if fe.game.sim.in_overworld_map() {
            let start_pos = fe.game.sim.player_pos().unwrap();
            fe.handle_key(Key::D, false);
            let after_pos = fe.game.sim.player_pos().unwrap();
            assert_ne!(start_pos, after_pos, "expected player movement on overworld map");
        }
        fe.trigger_action("save");
        assert!(fe.ui_revision() > ow_rev);
    }

    #[test]
    fn embedded_core_sprites_and_save_json_export_import_work_without_mods_folder() {
        let mut fe = Frontend::load(
            std::path::Path::new("__nonexistent_wasm_sandbox__"),
            777,
            None,
            false,
            false,
            false,
        )
        .expect("embedded core mods & sprites should load without disk mods folder");
        assert!(fe.sprites.len() >= 200, "got {} sprites", fe.sprites.len());
        assert!(fe.sprites.problems.is_empty(), "{:?}", fe.sprites.problems);

        let before_hash = fe.game.sim.state_hash();
        let json = fe.game.export_save_json().expect("export save json");
        assert!(json.contains("\"seed\""));

        assert!(fe.game.import_save_json("{broken").is_err());
        assert_eq!(fe.game.sim.state_hash(), before_hash);

        let summary = fe.game.import_save_json(&json).expect("import valid save json");
        assert!(summary.contains("Imported"));
        assert_eq!(fe.game.sim.state_hash(), before_hash);
    }

    #[test]
    fn v0_5_12_studios_and_full_inventory_snapshot() {
        let mut fe = Frontend::load(&mods_dir(), 51299, None, false, false, false).unwrap();
        let p = fe.game.sim.player().unwrap();
        let pos = fe.game.sim.player_pos().unwrap();
        for _ in 0..32 {
            let e = fe.game.sim.spawn_item("lingzhi", pos).unwrap();
            fe.game.sim.world_mut().entity_mut(e).remove::<sim_core::GridPos>();
            fe.game.sim.world_mut().get_mut::<sim_core::components::Inventory>(p).unwrap().items.push(e);
        }
        // Classic inventory snapshot must NOT truncate past page 1 on compact screens!
        fe.handle_key(Key::I, false);
        let snap = fe.inventory_snapshot((800.0, 360.0)).expect("inv snapshot");
        assert!(snap.rows.len() > 30, "Expected >30 rows without truncation, got {}", snap.rows.len());
        fe.handle_key(Key::Escape, false);

        // Split-pane studio JSON snapshots parse cleanly.
        let inv_v: serde_json::Value = serde_json::from_str(&fe.inventory_studio_json("all", "category")).unwrap();
        assert_eq!(inv_v["ok"], true);
        assert!(inv_v["total_entities"].as_u64().unwrap() >= 32);
        let eq0 = &inv_v["equipped"].as_array().unwrap()[0];
        assert!(eq0.get("description").and_then(|v| v.as_str()).is_some_and(|s| !s.is_empty()));
        assert_eq!(eq0["equip_slot"], "hand");
        assert!(eq0.get("durability").and_then(|v| v.as_str()).is_some_and(|s| s.contains('/')));
        let wep_sid = eq0["sid"].as_u64().unwrap();
        let it0 = &inv_v["items"].as_array().unwrap()[0];
        assert!(it0.get("description").is_some());
        assert!(it0.get("equip_slot").is_some());
        assert!(it0.get("durability").is_some());
        let ueq_res: serde_json::Value = serde_json::from_str(&fe.inventory_studio_action("unequip", wep_sid, "")).unwrap();
        assert_eq!(ueq_res["ok"], true);
        let eq_res: serde_json::Value = serde_json::from_str(&fe.inventory_studio_action("equip", wep_sid, "")).unwrap();
        assert_eq!(eq_res["ok"], true);

        let craft_v: serde_json::Value = serde_json::from_str(&fe.crafting_studio_json()).unwrap();
        assert_eq!(craft_v["ok"], true);
        assert!(craft_v["workstations"].as_array().unwrap().len() >= 5);
        assert!(!craft_v["recipes"].as_array().unwrap().is_empty());

        let cult_v: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_json()).unwrap();
        assert_eq!(cult_v["ok"], true);
        assert!(!cult_v["meridians"].as_array().unwrap().is_empty());

        // Skill range overlay highlights reachable cells when aiming technique slot 1.
        fe.handle_key(Key::Digit1, false);
        let ov = fe.targeting_overlay_snapshot().expect("targeting overlay active");
        assert!(ov.range >= 1 && !ov.cells.is_empty());
        fe.handle_key(Key::Escape, false);

        // Quickbar auto-clears when last pinned consumable is used.
        let bun = fe.game.sim.spawn_item("meat_bun", pos).unwrap();
        let bun_sid = fe.game.sim.world().get::<sim_core::components::StableId>(bun).unwrap().0;
        fe.game.sim.world_mut().entity_mut(bun).remove::<sim_core::GridPos>();
        fe.game.sim.world_mut().get_mut::<sim_core::components::Inventory>(p).unwrap().items.push(bun);
        let pin_res: serde_json::Value = serde_json::from_str(&fe.inventory_studio_action("pin_quickbar", bun_sid, "0")).unwrap();
        assert_eq!(pin_res["ok"], true);
        assert_eq!(fe.ui.item_quickbar[0].as_deref(), Some("meat_bun"));
        // Remove all other meat_buns so consuming the last one hits 0!
        let extras: Vec<_> = fe.game.sim.world().get::<sim_core::components::Inventory>(p).unwrap().items.iter().copied()
            .filter(|&e| e != bun && fe.game.sim.world().get::<sim_core::components::ItemKind>(e).is_some_and(|k| k.0 == "meat_bun"))
            .collect();
        for ex in extras {
            fe.game.sim.world_mut().get_mut::<sim_core::components::Inventory>(p).unwrap().items.retain(|&x| x != ex);
        }
        let use_res: serde_json::Value = serde_json::from_str(&fe.inventory_studio_action("use_quickbar", 0, "0")).unwrap();
        assert_eq!(use_res["ok"], true);
        assert_eq!(fe.ui.item_quickbar[0], None, "Depleted quickbar slot must auto-clear to None");
    }

    #[test]
    fn phase5_trade_dialogue_and_hub_studios_json_roundtrip() {
        let mut fe = Frontend::load(&mods_dir(), 52020, None, false, false, false).unwrap();
        let p = fe.game.sim.player().unwrap();
        let ppos = fe.game.sim.player_pos().unwrap();
        if let Some(mut w) = fe.game.sim.world_mut().get_mut::<sim_core::components::Wallet>(p) {
            w.copper = w.copper.max(350);
        }
        for item_id in ["blood_ginseng", "blood_ginseng", "spirit_iron_ore", "lingzhi", "meat_bun"] {
            if let Ok(e) = fe.game.sim.spawn_item(item_id, ppos) {
                fe.game.sim.world_mut().entity_mut(e).remove::<sim_core::GridPos>();
                fe.game.sim.world_mut().get_mut::<sim_core::components::Inventory>(p).unwrap().items.push(e);
            }
        }
        let herb_pos = [
            sim_core::GridPos::new(ppos.x + 1, ppos.y),
            sim_core::GridPos::new(ppos.x - 1, ppos.y),
            sim_core::GridPos::new(ppos.x, ppos.y + 1),
            sim_core::GridPos::new(ppos.x, ppos.y - 1),
        ]
        .into_iter()
        .find(|&gp| fe.game.sim.tile_map().is_walkable(gp))
        .unwrap_or(ppos);
        let herb = fe.game.sim.spawn_creature("herbalist", herb_pos, false).unwrap();
        if let Some(mut w) = fe.game.sim.world_mut().get_mut::<sim_core::components::Wallet>(herb) {
            w.copper = w.copper.max(400);
        }
        for item_id in ["minor_healing_pill", "qi_gathering_pill", "blood_ginseng"] {
            if let Ok(it) = fe.game.sim.spawn_item(item_id, herb_pos) {
                fe.game.sim.world_mut().entity_mut(it).remove::<sim_core::GridPos>();
                fe.game.sim.world_mut().get_mut::<sim_core::components::Inventory>(herb).unwrap().items.push(it);
            }
        }
        let trade_v: serde_json::Value = serde_json::from_str(&fe.trade_studio_json(0)).unwrap();
        assert_eq!(trade_v["ok"], true);
        assert_eq!(trade_v["has_vendor"], true);
        let vsid = trade_v["vendor_sid"].as_u64().unwrap();
        assert!(vsid > 0);
        assert!(!trade_v["vendor_items"].as_array().unwrap().is_empty());
        assert!(!trade_v["player_items"].as_array().unwrap().is_empty());

        let hag_v: serde_json::Value = serde_json::from_str(&fe.trade_studio_action(vsid, "roll_haggle", "{}")).unwrap();
        assert_eq!(hag_v["ok"], true);

        let dlg_v: serde_json::Value = serde_json::from_str(&fe.dialogue_studio_json(vsid)).unwrap();
        assert_eq!(dlg_v["ok"], true);
        assert!(!dlg_v["topics"].as_array().unwrap().is_empty());
        assert!(!dlg_v["chips"].as_array().unwrap().is_empty());
        let dlg_act: serde_json::Value = serde_json::from_str(&fe.dialogue_studio_action(vsid, "topic", "stall_wares")).unwrap();
        assert_eq!(dlg_act["ok"], true);

        for (hub, tab) in [
            ("quests", "active"),
            ("sect", "hall"),
            ("sect", "wars"),
            ("sect", "arch"),
            ("jianghu", "tianji"),
            ("jianghu", "clan"),
            ("jianghu", "nemeses"),
            ("world", "empire"),
            ("world", "chronicles"),
            ("world", "ecology"),
            ("world", "heaven"),
            ("system", "system"),
        ] {
            let hv: serde_json::Value = serde_json::from_str(&fe.hub_studio_json(hub, tab)).unwrap();
            assert_eq!(hv["ok"], true, "hub {hub}:{tab} failed");
            assert!(!hv["actions"].as_array().unwrap().is_empty(), "hub {hub}:{tab} missing actions");
        }
    }

    #[test]
    fn item_quickbar_json_matches_inventory_studio_and_prunes_depleted() {
        let mut fe = Frontend::load(&mods_dir(), 42, None, false, false, false).unwrap();
        let player = fe.game.sim.controlled_creature().unwrap();
        let pos = fe.game.sim.player_pos().unwrap();
        let bun_e = fe.game.sim.spawn_item("meat_bun", pos).expect("spawn meat bun");
        fe.game
            .sim
            .world_mut()
            .get_mut::<sim_core::components::Inventory>(player)
            .unwrap()
            .items
            .push(bun_e);
        let bun_sid = fe
            .game
            .sim
            .world()
            .get::<sim_core::components::StableId>(bun_e)
            .unwrap()
            .0;
        let pin_res: serde_json::Value =
            serde_json::from_str(&fe.inventory_studio_action("pin_quickbar", bun_sid, "0")).unwrap();
        assert_eq!(pin_res["ok"], true);

        let full_inv: serde_json::Value =
            serde_json::from_str(&fe.inventory_studio_json("all", "category")).unwrap();
        let fast_qb: serde_json::Value = serde_json::from_str(&fe.item_quickbar_json()).unwrap();
        assert_eq!(fast_qb, full_inv["quickbar"]);
        assert!(fast_qb[0]["count"].as_u64().unwrap() >= 1);

        // Pin a nonexistent item id into slot 1 and ensure item_quickbar_json prunes it cleanly.
        fe.ui.item_quickbar[1] = Some("nonexistent_depleted_pill".to_string());
        let pruned_qb: serde_json::Value = serde_json::from_str(&fe.item_quickbar_json()).unwrap();
        assert_eq!(pruned_qb[1]["def_id"], "");
        assert_eq!(pruned_qb[1]["count"], 0);
    }

    #[test]
    fn bulletin_board_inspect_skips_autosave_but_site_travel_writes_compact_save() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "xianlu_autosave_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let save_path = tmp_dir.join("quicksave.json");
        let autosave_path = tmp_dir.join("autosave.json");

        let (content, mod_report) =
            sim_core::content::load_mods_dir_or_embedded(&mods_dir()).unwrap();
        let sprites = SpriteIndexLibrary::default();
        let mut fe = Frontend::from_preloaded(
            content,
            mod_report,
            sprites,
            save_path,
            sim_core::WorldConfig { seed: 9012, ..Default::default() },
            false,
            false,
            false,
        )
        .unwrap();
        fe.game.autosave_enabled = true;

        // Triggering InspectBulletinBoard via FurnitureAct must NOT bump generation or write autosave.json.
        let gen_before = fe.game.generation;
        crate::ui::execute(
            &mut fe.game,
            &mut fe.ui,
            crate::ui::MenuCommand::FurnitureAct(
                0,
                sim_core::furniture::FurnitureAction::InspectBulletinBoard,
            ),
        );
        fe.maybe_autosave_on_travel();
        assert_eq!(fe.game.generation, gen_before, "InspectBulletinBoard must not bump generation");
        assert!(
            !autosave_path.exists(),
            "InspectBulletinBoard must not trigger disk autosave"
        );

        // Actual site travel MUST write a compact autosave.json that roundtrips cleanly.
        let cur_site = fe.game.sim.world_state().current_site;
        let dest_site = fe
            .game
            .sim
            .world_state()
            .sites
            .iter()
            .find(|s| s.id != cur_site)
            .expect("expected at least two sites")
            .id;
        crate::ui::execute(
            &mut fe.game,
            &mut fe.ui,
            crate::ui::MenuCommand::TravelSite(dest_site),
        );
        fe.maybe_autosave_on_travel();
        assert!(
            autosave_path.exists(),
            "TravelSite must write autosave.json when autosave_enabled is true"
        );
        let raw = std::fs::read_to_string(&autosave_path).unwrap();
        assert!(
            !raw.contains('\n'),
            "autosave.json should be written as compact single-line JSON"
        );
        let parsed = sim_core::SaveGame::read_from(&autosave_path)
            .expect("compact autosave.json must roundtrip via SaveGame::read_from");
        assert_eq!(parsed.seed, 9012);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn phase1_unified_storage_chest_and_ring_json_flow() {
        let mut fe = Frontend::load(
            &mods_dir(),
            9123,
            Some("river_village".to_string()),
            false,
            false,
            false,
        )
        .expect("load frontend");
        let player = fe.game.sim.player().expect("player");
        let ppos = fe.game.sim.player_pos().expect("ppos");
        let chest = sim_core::furniture::spawn_furniture(
            fe.game.sim.world_mut(),
            "wooden_chest",
            Some("wood"),
            sim_core::GridPos::new(ppos.x + 1, ppos.y),
            None,
            false,
            None,
        )
        .expect("spawn chest");
        let chest_sid = fe
            .game
            .sim
            .world()
            .get::<sim_core::components::StableId>(chest)
            .expect("sid")
            .0;

        let give = |fe: &mut Frontend, def_id: &str| -> u64 {
            let e = fe.game.sim.spawn_item(def_id, ppos).expect("spawn item");
            let sid = fe
                .game
                .sim
                .world()
                .get::<sim_core::components::StableId>(e)
                .unwrap()
                .0;
            let _ = fe
                .game
                .sim
                .world_mut()
                .entity_mut(e)
                .remove::<sim_core::GridPos>();
            fe.game
                .sim
                .world_mut()
                .get_mut::<sim_core::components::Inventory>(player)
                .unwrap()
                .items
                .push(e);
            sid
        };
        let ring_sid = give(&mut fe, "cosmos_storage_ring");
        let h1 = give(&mut fe, "blood_ginseng");
        let h2 = give(&mut fe, "blood_ginseng");

        // Nearby chest & enriched container sprite appear in JSON.
        let v0: serde_json::Value =
            serde_json::from_str(&fe.inventory_studio_json("all", "category")).unwrap();
        assert!(v0["nearby_chests"].as_array().unwrap().iter().any(|c| c["sid"].as_u64() == Some(chest_sid)));
        assert!(
            v0["containers"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["sid"].as_u64() == Some(ring_sid) && !c["sprite"].as_str().unwrap_or("").is_empty())
        );

        // Open chest -> active_chest populates.
        let open_r: serde_json::Value =
            serde_json::from_str(&fe.inventory_studio_action("open_chest", chest_sid, "")).unwrap();
        assert_eq!(open_r["ok"], true, "open_chest failed: {open_r}");
        let v1: serde_json::Value =
            serde_json::from_str(&fe.inventory_studio_json("all", "category")).unwrap();
        assert_eq!(v1["active_chest"]["sid"].as_u64(), Some(chest_sid));

        // Deposit 1 ginseng, then deposit matching moves the 2nd loose ginseng.
        let dep1: serde_json::Value = serde_json::from_str(
            &fe.inventory_studio_action("chest_deposit_one", h1, &chest_sid.to_string()),
        )
        .unwrap();
        assert_eq!(dep1["ok"], true, "deposit_one failed: {dep1}");
        let dm: serde_json::Value = serde_json::from_str(
            &fe.inventory_studio_action("chest_deposit_matching", chest_sid, ""),
        )
        .unwrap();
        assert_eq!(dm["ok"], true, "deposit_matching failed: {dm}");
        let v2: serde_json::Value =
            serde_json::from_str(&fe.inventory_studio_json("all", "category")).unwrap();
        assert_eq!(v2["active_chest"]["total_items"].as_u64(), Some(2));

        // Withdraw whole stack directly into cosmos_storage_ring.
        let wd: serde_json::Value = serde_json::from_str(&fe.inventory_studio_action(
            "chest_withdraw_stack",
            h1,
            &format!("{chest_sid}:{ring_sid}"),
        ))
        .unwrap();
        assert_eq!(wd["ok"], true, "withdraw_stack failed: {wd}");
        let v3: serde_json::Value =
            serde_json::from_str(&fe.inventory_studio_json("all", "category")).unwrap();
        assert_eq!(v3["active_chest"]["total_items"].as_u64(), Some(0));
        assert!(v3["containers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["sid"].as_u64() == Some(ring_sid) && c["item_count"].as_u64() == Some(2)));

        // Walking far away auto-clears active_chest.
        if let Some(mut gp) = fe.game.sim.world_mut().get_mut::<sim_core::GridPos>(player) {
            *gp = sim_core::GridPos::new(ppos.x + 10, ppos.y + 10);
        }
        let v4: serde_json::Value =
            serde_json::from_str(&fe.inventory_studio_json("all", "category")).unwrap();
        assert!(v4["active_chest"].is_null());
        let _ = h2;
    }

    #[test]
    fn meshing_pass_crafting_chest_have_and_almanac_standing_json() {
        let mut fe = Frontend::load(
            &mods_dir(),
            9912,
            Some("river_village".to_string()),
            false,
            false,
            false,
        )
        .expect("load frontend");
        let player = fe.game.sim.player().unwrap();
        let ppos = fe.game.sim.player_pos().unwrap();
        let chest = sim_core::furniture::spawn_furniture(
            fe.game.sim.world_mut(),
            "wooden_chest",
            Some("wood"),
            sim_core::GridPos::new(ppos.x + 1, ppos.y),
            None,
            false,
            None,
        )
        .unwrap();
        let log_e = fe.game.sim.spawn_item("raw_timber_log", ppos).unwrap();
        let _ = fe.game.sim.world_mut().entity_mut(log_e).remove::<sim_core::GridPos>();
        fe.game.sim.world_mut().entity_mut(chest).insert(sim_core::components::Inventory::default());
        fe.game.sim.world_mut().get_mut::<sim_core::components::Inventory>(chest).unwrap().items.push(log_e);
        let _ = player;

        let craft_v: serde_json::Value = serde_json::from_str(&fe.crafting_studio_json()).unwrap();
        let has_chest_have = craft_v["recipes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| {
                r["ingredients"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|ing| ing["item_id"] == "raw_timber_log" && ing["chest_have"].as_u64() == Some(1))
            });
        assert!(has_chest_have, "expected crafting_studio_json to report chest_have == 1 for raw_timber_log");

        let alm_v: serde_json::Value = serde_json::from_str(&fe.jianghu_studio_json("almanac", "")).unwrap();
        assert!(alm_v["standing"]["face"].is_number(), "expected standing.face in almanac JSON");
        assert!(alm_v["standing"]["alert_label"].is_string(), "expected standing.alert_label in almanac JSON");
    }

    #[test]
    fn tutorial_studio_open_milestones_advance_ch7_ch15_ch17_ch18() {
        let mut fe = Frontend::load(
            &mods_dir(),
            9920,
            Some("river_village".to_string()),
            false,
            false,
            false,
        )
        .expect("load frontend");

        // Ch. 7 (Weather & Almanac): Talk -> open Almanac advances Step 1.
        sim_core::tutorial::setup_tutorial_chapter(&mut fe.game.sim, 7, true);
        sim_core::tutorial::mark_talked_npc(fe.game.sim.world_mut());
        assert_eq!(fe.game.sim.tutorial_ui_snapshot().step_index, 1);
        let _ = fe.jianghu_studio_json("almanac", "");
        assert_eq!(fe.game.sim.tutorial_ui_snapshot().step_index, 2);

        // Ch. 15 (Sect Commander): Talk -> open Sect Studio advances Step 1.
        sim_core::tutorial::setup_tutorial_chapter(&mut fe.game.sim, 15, true);
        sim_core::tutorial::mark_talked_npc(fe.game.sim.world_mut());
        assert_eq!(fe.game.sim.tutorial_ui_snapshot().step_index, 1);
        let _ = fe.world_sect_studio_json("sect", "");
        assert_eq!(fe.game.sim.tutorial_ui_snapshot().step_index, 2);

        // Ch. 17 (Non-Human & Xinmo): Talk -> open Species Studio advances Step 1.
        sim_core::tutorial::setup_tutorial_chapter(&mut fe.game.sim, 17, true);
        sim_core::tutorial::mark_talked_npc(fe.game.sim.world_mut());
        assert_eq!(fe.game.sim.tutorial_ui_snapshot().step_index, 1);
        let _ = fe.species_studio_json();
        assert_eq!(fe.game.sim.tutorial_ui_snapshot().step_index, 2);

        // Ch. 18 (Heaven Court & Living Diyu): Talk -> open Heaven/Diyu Studio advances Step 1.
        sim_core::tutorial::setup_tutorial_chapter(&mut fe.game.sim, 18, true);
        sim_core::tutorial::mark_talked_npc(fe.game.sim.world_mut());
        assert_eq!(fe.game.sim.tutorial_ui_snapshot().step_index, 1);
        let _ = fe.heaven_court_studio_json("planes", "");
        assert_eq!(fe.game.sim.tutorial_ui_snapshot().step_index, 2);
    }

    #[test]
    fn tutorial_highlights_clear_immediately_with_idempotent_revisions() {
        let mut fe = Frontend::load(
            &mods_dir(),
            9924,
            Some("river_village".to_string()),
            false,
            false,
            false,
        )
        .expect("load frontend");

        // 1. Ch. 7 Almanac open bumps ui_revision ONCE (zero infinite refresh loops on repeat polls).
        sim_core::tutorial::setup_tutorial_chapter(&mut fe.game.sim, 7, true);
        sim_core::tutorial::mark_talked_npc(fe.game.sim.world_mut());
        assert_eq!(fe.game.sim.tutorial_ui_snapshot().step_index, 1);
        let rev0 = fe.ui_revision();
        let _ = fe.jianghu_studio_json("almanac", "");
        let rev1 = fe.ui_revision();
        assert_eq!(fe.game.sim.tutorial_ui_snapshot().step_index, 2);
        assert!(rev1 > rev0, "first Almanac open must bump ui_revision");
        let _ = fe.jianghu_studio_json("almanac", "");
        assert_eq!(fe.ui_revision(), rev1, "repeat Almanac poll must not bump ui_revision");

        // 2. Ch. 6 Split Storage: looting ring -> mark_split clears act:split immediately -> Step 3.
        sim_core::tutorial::setup_tutorial_chapter(&mut fe.game.sim, 6, true);
        sim_core::tutorial::mark_talked_npc(fe.game.sim.world_mut());
        sim_core::tutorial::mark_milestone(fe.game.sim.world_mut(), sim_core::tutorial::MS_STALL_HAGGLE_OR_CART);
        let p6 = fe.game.sim.player().unwrap();
        let (csid, cpos) = fe
            .game
            .sim
            .world_mut()
            .query::<(&sim_core::components::StableId, &sim_core::GridPos, &sim_core::components::PlacedFurniture, Option<&sim_core::components::DisplayName>)>()
            .iter(fe.game.sim.world())
            .find(|(_, _, _, dn)| dn.is_some_and(|d| d.0.contains("Merchant Shen's Supply Chest")))
            .map(|(s, p, _, _)| (s.0, *p))
            .unwrap();
        *fe.game.sim.world_mut().get_mut::<sim_core::GridPos>(p6).unwrap() = sim_core::GridPos::new(cpos.x + 1, cpos.y);
        fe.game.sim.furniture_action(csid, sim_core::furniture::FurnitureAction::InspectStorage).unwrap();
        fe.game.sim.take_all_from_world_storage(csid, None).unwrap();
        let g6_pre = fe.game.sim.tutorial_ui_snapshot().window_guide.expect("split guide");
        assert_eq!(g6_pre.control_id, "act:split|act:auto_bag");
        let _ = fe.inventory_studio_action("mark_split", 0, "");
        let snap6_post = fe.game.sim.tutorial_ui_snapshot();
        assert_eq!(snap6_post.step_index, 3);
        assert_eq!(snap6_post.window_guide.unwrap().control_id, "item:spirit_herb_seed");

        // 3. Ch. 10 FeastBeastMeat advances Step 1 -> Step 2 immediately on snapshot.
        sim_core::tutorial::setup_tutorial_chapter(&mut fe.game.sim, 10, true);
        sim_core::tutorial::mark_talked_npc(fe.game.sim.world_mut());
        assert_eq!(fe.game.sim.tutorial_ui_snapshot().step_index, 1);
        let p10 = fe.game.sim.player().unwrap();
        let (bun_e, bun_pos) = fe
            .game
            .sim
            .world_mut()
            .query::<(sim_core::Entity, &sim_core::GridPos, &sim_core::components::ItemKind)>()
            .iter(fe.game.sim.world())
            .find(|(_, _, k)| k.0 == "meat_bun")
            .map(|(e, p, _)| (e, *p))
            .unwrap();
        *fe.game.sim.world_mut().get_mut::<sim_core::GridPos>(p10).unwrap() = bun_pos;
        fe.game.sim.submit(sim_core::Action::PickUp(bun_e));
        fe.game.sim.advance();
        fe.game.sim.ascension_path_action(sim_core::ascension_paths::AscensionPathAction::FeastBeastMeat).unwrap();
        assert_eq!(fe.game.sim.tutorial_ui_snapshot().step_index, 2);
    }
}
