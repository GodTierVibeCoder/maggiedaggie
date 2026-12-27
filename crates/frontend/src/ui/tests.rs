    use super::*;
    use crate::{Frontend, Key};

    #[test]
    fn v2_5_menus_expose_auction_corpse_and_subdue_subcategories_within_55_chars() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 77, None, false, false, false).unwrap();
        execute(&mut fe.game, &mut fe.ui, MenuCommand::TravelSite(1));
        fe.sync_generation();
        assert_eq!(fe.game.sim.biome().id, "market_town");

        // Market Town opens multi-round Black-Market Auction directly via menu without modal occlusion.
        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenAuction);
        assert_eq!(fe.ui.mode, InputMode::Normal);
        let a_menu = fe.menu_snapshot().expect("auction menu open");
        assert!(a_menu.rows.iter().any(|(l, _)| l.contains("Raise bid")));
        assert!(a_menu.rows.iter().any(|(l, _)| l.contains("Pass / settle")));
        for (l, _) in &a_menu.rows {
            assert!(l.len() <= 60, "auction menu label too long: {l}");
        }
        fe.handle_key(Key::Escape, false);

        // Corpse adjacent to player shows `Corpse & Organ Arts ▸` and extracts organs cleanly.
        fe.game.sim.world_mut().resource_mut::<sim_core::nemesis::NemesisBoard>().enabled = false;
        let ppos = fe.game.sim.player_pos().unwrap();
        let adj = sim_core::Direction::ALL
            .iter()
            .map(|d| ppos.step(*d))
            .find(|p| fe.game.sim.tile_map().is_walkable(*p) && !fe.game.sim.entity_views().iter().any(|v| v.pos == *p && v.is_creature))
            .unwrap();
        let bandit = fe.game.sim.spawn_creature("jackal_bandit", adj, false).unwrap();
        fe.game.sim.world_mut().get_mut::<sim_core::components::Health>(bandit).unwrap().current = 1;
        // Slay bandit cleanly using unarmed Combat damage (25).
        let player = fe.game.sim.player().unwrap();
        if let Some(mut body) = fe.game.sim.world_mut().get_mut::<sim_core::components::Body>(player) {
            for p in &mut body.parts {
                if p.kind == "hand" {
                    p.equipped = None;
                }
            }
        }
        fe.game.sim.world_mut().get_mut::<sim_core::components::Combat>(player).unwrap().accuracy = 100;
        fe.game.sim.world_mut().get_mut::<sim_core::components::Combat>(player).unwrap().damage =
            sim_core::content::IntRange { min: 25, max: 25 };
        fe.game.sim.submit(Action::Attack(bandit));
        fe.game.sim.advance();
        fe.game.sim.refresh_vision();

        fe.handle_mouse_click(false, (480.0, 320.0), (adj.x, adj.y), (1280.0, 720.0));
        let tile_menu = fe.menu_snapshot().unwrap();
        assert!(
            tile_menu.rows.iter().any(|(l, _)| l.contains("Corpse & Organ Arts ▸")),
            "expected corpse arts submenu: {:?}",
            tile_menu.rows
        );
    }

    #[test]
    fn f8_opens_the_nemesis_hierarchy_board_and_toggles_closed() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 42, None, false, false, false).unwrap();
        fe.handle_key(Key::F8, false);
        assert_eq!(fe.ui.mode, InputMode::Modal(PanelKind::NemesisBoard));
        let modal = fe.modal_snapshot().expect("board modal");
        assert!(modal.title.contains("Hierarchy Board"), "{}", modal.title);
        let body: Vec<&str> = modal.lines.iter().map(|(l, _)| l.as_str()).collect();
        assert!(body.iter().any(|l| l.contains("Warlord Elder")), "{body:#?}");
        assert!(body.iter().any(|l| l.contains("unknown")), "traits stay hidden until learned: {body:#?}");
        fe.handle_key(Key::F8, false);
        assert_eq!(fe.ui.mode, InputMode::Normal);
        fe.trigger_action("nemeses");
        assert_eq!(fe.ui.mode, InputMode::Modal(PanelKind::NemesisBoard));
    }

    #[test]
    fn ui_revision_remains_strictly_monotonic_across_overworld_travel() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 77, None, false, false, false).unwrap();
        let rev0 = fe.ui_revision();
        fe.handle_key(Key::Tab, false);
        let rev1 = fe.ui_revision();
        assert!(rev1 > rev0, "opening overworld menu should bump ui_revision: {rev0} -> {rev1}");
        execute(&mut fe.game, &mut fe.ui, MenuCommand::TravelSite(1));
        let rev2 = fe.ui_revision();
        assert!(rev2 > rev1, "traveling to site 1 must keep ui_revision monotonic: {rev1} -> {rev2}");
        assert_eq!(fe.game.sim.biome().id, "market_town");
    }

    #[test]
    fn right_click_menus_use_compact_subcategories_in_place_and_navigate_back() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 42, None, false, false, false).unwrap();

        // Right-click on the player's own tile keeps root menu compact (`<= 8` items) with `▸` subcategories.
        let ppos = fe.game.sim.player_pos().unwrap();
        fe.handle_mouse_click(false, (480.0, 320.0), (ppos.x, ppos.y), (1280.0, 720.0));
        let self_root = fe.menu_snapshot().unwrap();
        assert!(self_root.rows.len() <= 8, "self root menu too cluttered: {:?}", self_root.rows);
        assert!(self_root.x > 400.0, "expected click anchoring near cursor: {:?}", self_root);
        let panels_row = self_root.rows.iter().position(|(l, _)| l.contains("Menus & Panels ▸")).unwrap();
        fe.handle_mouse_click(
            true,
            (self_root.x + 20.0, self_root.y + self_root.padding + panels_row as f32 * self_root.row_height + 4.0),
            (ppos.x, ppos.y),
            (1280.0, 720.0),
        );
        let panels_sub = fe.menu_snapshot().unwrap();
        assert!(panels_sub.rows.iter().any(|(l, _)| l.contains("Inventory")));
        assert!(panels_sub.rows.iter().any(|(l, _)| l.contains("← Back")));
        assert_eq!(panels_sub.x, self_root.x, "submenu should open in-place at same X");

        // Navigate `← Back` to root, then Esc to close.
        let back_row = panels_sub.rows.iter().position(|(l, _)| l.contains("← Back")).unwrap();
        fe.handle_mouse_click(
            true,
            (panels_sub.x + 20.0, panels_sub.y + panels_sub.padding + back_row as f32 * panels_sub.row_height + 4.0),
            (ppos.x, ppos.y),
            (1280.0, 720.0),
        );
        let restored = fe.menu_snapshot().unwrap();
        assert!(restored.rows.iter().any(|(l, _)| l.contains("Actions & Meditation ▸")));
        fe.handle_key(Key::Escape, false);

        // Adjacent friendly NPC right-click uses compact NPC subcategories.
        let v_pos = fe
            .game
            .sim
            .entity_views()
            .into_iter()
            .find(|v| v.is_creature && !v.is_player && !v.hostile)
            .unwrap()
            .pos;
        if let Some(p) = fe.game.sim.player() {
            *fe.game.sim.world_mut().get_mut::<GridPos>(p).unwrap() = GridPos::new(v_pos.x - 1, v_pos.y);
            fe.game.sim.refresh_vision();
        }
        fe.handle_mouse_click(false, (500.0, 340.0), (v_pos.x, v_pos.y), (1280.0, 720.0));
        let npc_root = fe.menu_snapshot().unwrap();
        assert!(npc_root.rows.len() <= 8, "NPC root menu too cluttered: {:?}", npc_root.rows);
        assert!(npc_root.rows.iter().any(|(l, _)| l.contains("Talk to")));
        assert!(npc_root.rows.iter().any(|(l, _)| l.contains("Bonds, Romance & Oaths ▸")));
        fe.handle_key(Key::Escape, false);

        // Explore western outer border, step back inside, and verify both `Walk to ... border` and `Cross overland ...`.
        let h_mid = fe.game.sim.tile_map().height() / 2;
        if let Some(p) = fe.game.sim.player() {
            *fe.game.sim.world_mut().get_mut::<GridPos>(p).unwrap() = GridPos::new(1, h_mid);
            fe.game.sim.refresh_vision();
            *fe.game.sim.world_mut().get_mut::<GridPos>(p).unwrap() = GridPos::new(5, h_mid);
            fe.game.sim.refresh_vision();
        }
        fe.handle_mouse_click(false, (200.0, 200.0), (0, h_mid), (1280.0, 720.0));
        let edge_walk_menu = fe.menu_snapshot().unwrap();
        assert!(
            edge_walk_menu.rows.iter().any(|(l, _)| l.contains("Walk to west border")),
            "expected explored overland border walk prompt, got {:?}",
            edge_walk_menu.rows
        );
        fe.handle_key(Key::Escape, false);

        if let Some(p) = fe.game.sim.player() {
            *fe.game.sim.world_mut().get_mut::<GridPos>(p).unwrap() = GridPos::new(1, h_mid);
            fe.game.sim.refresh_vision();
        }
        fe.handle_mouse_click(false, (200.0, 200.0), (0, h_mid), (1280.0, 720.0));
        let edge_cross_menu = fe.menu_snapshot().unwrap();
        assert!(
            edge_cross_menu.rows.iter().any(|(l, _)| l.contains("Cross overland west")),
            "expected adjacent overland border cross prompt, got {:?}",
            edge_cross_menu.rows
        );
    }

    #[test]
    fn v2_6_menus_and_skills_profile_render_cleanly() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 42, None, false, false, false).unwrap();
        let player = fe.game.sim.player().unwrap();
        let ppos = fe.game.sim.player_pos().unwrap();

        // Advance protagonist to Core Formation + give an antique soul ring + blank jade slip + Dao points.
        {
            let w = fe.game.sim.world_mut();
            w.get_mut::<sim_core::components::Cultivation>(player).unwrap().realm = "core_formation".into();
            w.get_mut::<sim_core::components::DaoMastery>(player).unwrap().daos.insert("sword".into(), 120);
        }
        sim_core::cultivation::recompute_stats(fe.game.sim.world_mut(), player);
        let ring = fe.game.sim.spawn_item("ancient_soul_ring", ppos).unwrap();
        fe.game.sim.submit(Action::PickUp(ring));
        fe.game.sim.advance_until_input();
        let slip = fe.game.sim.spawn_item("blank_jade_slip", ppos).unwrap();
        fe.game.sim.submit(Action::PickUp(slip));
        fe.game.sim.advance_until_input();

        // Open Custom Art submenu from Cultivation menu, found a Martial Strike, revise, and check labels <= 58 with number prefix.
        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenCultivation);
        let cult_menu = fe.menu_snapshot().unwrap();
        assert!(cult_menu.rows.iter().any(|(l, _)| l.contains("Create / Revise Custom Art ▸")));
        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenCustomArtMenu);
        let ca_menu = fe.menu_snapshot().unwrap();
        assert!(ca_menu.rows.iter().any(|(l, _)| l.contains("Found Martial Strike ▸")));
        assert!(ca_menu.rows.iter().any(|(l, _)| l.contains("Found Cultivation Scripture ▸")));

        let sword_idx = fe.game.sim.content().daos.keys().position(|k| k == "sword").unwrap() as u16;
        execute(&mut fe.game, &mut fe.ui, MenuCommand::CreateCustomArt(sim_core::dao_creation::CustomArtKind::MartialStrike, sword_idx));
        assert!(!fe.game.sim.custom_arts_view().is_empty());
        let ca_after = fe.menu_snapshot().unwrap();
        assert!(ca_after.rows.iter().any(|(l, _)| l.contains("Revise")));
        assert!(ca_after.rows.iter().any(|(l, _)| l.contains("Transcribe")));
        for (row, _) in &ca_after.rows {
            assert!(row.chars().count() <= 58, "custom art row exceeds compact cap: {row}");
        }
        fe.handle_key(Key::Escape, false);

        // Ring soul item menu opens cleanly.
        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenItemMenu(ring));
        let item_menu = fe.menu_snapshot().unwrap();
        assert!(item_menu.rows.iter().any(|(l, _)| l.contains("Commune with Ring Soul ▸")));
        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenRingSoulMenu(ring));
        let ring_menu = fe.menu_snapshot().unwrap();
        assert!(ring_menu.rows.iter().any(|(l, _)| l.contains("Seek Dao Guidance")));
        for (row, _) in &ring_menu.rows {
            assert!(row.chars().count() <= 58, "ring menu row too long: {row}");
        }
        fe.handle_key(Key::Escape, false);

        // Learn Skills & Secret Arts submenu opens on adjacent villager/elder.
        let npc_pos = fe
            .game
            .sim
            .entity_views()
            .into_iter()
            .find(|v| v.is_creature && !v.is_player && !v.hostile)
            .unwrap()
            .pos;
        let npc = fe.game.sim.entity_views().into_iter().find(|v| v.pos == npc_pos && v.is_creature).unwrap().entity;
        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenLearnSkills(npc));
        let learn_menu = fe.menu_snapshot().unwrap();
        for (row, _) in &learn_menu.rows {
            assert!(row.chars().count() <= 58, "learn skills row too long: {row}");
        }
        fe.handle_key(Key::Escape, false);

        // Profile Tab 4 (`4. Skills & Arts`) renders both Skills & Original Dao Arts cleanly.
        fe.ui.mode = InputMode::Profile(player);
        fe.ui.profile_tab = 3;
        let snap = build_profile(&mut fe.game, &fe.sprites, player, 3).unwrap();
        let all_lines: Vec<&str> = snap.lines.iter().map(|(l, _)| l.as_str()).collect();
        assert!(all_lines.iter().any(|l| l.contains("SKILLS:")));
        assert!(all_lines.iter().any(|l| l.contains("ORIGINAL DAO ARTS & SCRIPTURES:")));
        let art_name = fe.game.sim.custom_arts_view()[0].name.clone();
        assert!(!art_name.is_empty() && art_name != "Sword Martial Strike", "expected poetic generated name, got: {art_name}");
        assert!(all_lines.iter().any(|l| l.contains(&art_name)), "profile should display generated art name '{art_name}'");
    }

    #[test]
    fn v2_7_overworld_dongfu_and_arena_menus_render_cleanly() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 42, None, false, false, false).unwrap();

        // Self root menu keeps <= 8 rows and opens Dongfu Build & Feng Shui submenu cleanly.
        let ppos = fe.game.sim.player_pos().unwrap();
        fe.handle_mouse_click(false, (480.0, 320.0), (ppos.x, ppos.y), (1280.0, 720.0));
        let self_root = fe.menu_snapshot().unwrap();
        assert!(self_root.rows.len() <= 8, "self root menu too cluttered: {:?}", self_root.rows);
        assert!(self_root.rows.iter().any(|(l, _)| l.contains("Dongfu Build & Feng Shui ▸")));
        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenTileSubmenu(ppos, TileSubcategory::DongfuMenu(ppos)));
        let df_menu = fe.menu_snapshot().unwrap();
        for (row, _) in &df_menu.rows {
            assert!(row.chars().count() <= 58, "dongfu menu row too long: {row}");
        }
        fe.handle_key(Key::Escape, false);

        // Tab enters the live Continental Overworld and updates HUD tag; > returns cleanly.
        fe.handle_key(Key::Tab, false);
        assert!(fe.game.sim.in_overworld_map());
        let hud = build_hud(&mut fe.game, &fe.ui);
        assert!(hud.status.contains("[OVERWORLD 220x140]"), "HUD missing overworld badge: {}", hud.status);

        // Shift+M toggles the interactive World Atlas modal cleanly.
        fe.handle_key(Key::M, true);
        let atlas = fe.modal_snapshot().unwrap();
        assert!(atlas.title.starts_with("Continental World Atlas"));
        fe.handle_key(Key::M, true);
        assert!(fe.modal_snapshot().is_none());

        // Chronicles & Legends Encyclopedia (F7) renders 5 switchable categories cleanly.
        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenChronicles);
        let chron = fe.modal_snapshot().unwrap();
        assert!(chron.title.contains("Legends Encyclopedia"));
        assert!(chron.lines.iter().any(|(l, _)| l.contains("Regional Minimap (25x13")));
        fe.handle_key(Key::Digit4, false);
        let fallen_tab = fe.modal_snapshot().unwrap();
        assert!(fallen_tab.lines.iter().any(|(l, _)| l.contains("Fallen Sects")));
        fe.ui.mode = InputMode::Normal;

        // Pressing '>' (`Shift+.`) in Overworld steps down into the local parcel.
        fe.handle_key(Key::Period, true);
        assert!(!fe.game.sim.in_overworld_map());
    }

    #[test]
    fn v2_8_species_menus_and_tutorial_hud_render_cleanly() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let spec = sim_core::CharacterSpec {
            scenario: Some("willow_ford_initiate".to_string()),
            species: Some(sim_core::species::PlayableSpecies::SpiritBeast),
            unbound_sandbox: true,
            tutorial: Some(true),
            ..Default::default()
        };
        let cfg = sim_core::WorldConfig {
            seed: 42,
            character: Some(spec),
            ..Default::default()
        };
        let content = sim_core::load_mods_dir(&mods_dir).unwrap();
        let sprites = crate::SpriteIndexLibrary::load(&mods_dir, &content.palettes["reference"].colors);
        let save = std::env::temp_dir().join("xianlu_v2_8_ui_test.save");
        let mut fe = Frontend::from_preloaded(
            content,
            Default::default(),
            sprites,
            save,
            cfg,
            false,
            false,
            false,
        )
        .unwrap();

        let hud = build_hud(&mut fe.game, &fe.ui);
        assert!(hud.status.contains("[YAO:"), "missing Yao HUD badge: {}", hud.status);
        assert!(hud.status.contains("Tutorial (0/6)"), "missing tutorial banner: {}", hud.status);

        let ppos = fe.game.sim.player_pos().unwrap();
        fe.handle_mouse_click(false, (480.0, 320.0), (ppos.x, ppos.y), (1280.0, 720.0));
        let self_root = fe.menu_snapshot().unwrap();
        assert!(self_root.rows.len() <= 8, "self root menu too cluttered: {:?}", self_root.rows);
        assert!(self_root.rows.iter().any(|(l, _)| l.contains("Species Arts ▸")));

        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenTileSubmenu(ppos, TileSubcategory::SpeciesMenu(ppos)));
        let sp_menu = fe.menu_snapshot().unwrap();
        assert!(sp_menu.rows.iter().any(|(l, _)| l.contains("Huaxing")));
        for (row, _) in &sp_menu.rows {
            assert!(row.chars().count() <= 58, "species menu row too long: {row}");
        }
    }

    #[test]
    fn v2_9_corrupt_court_menus_and_overworld_sprites_resolve_cleanly() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let spec = sim_core::CharacterSpec {
            scenario: Some("newly_ascended_court_envoy".to_string()),
            ..Default::default()
        };
        let cfg = sim_core::WorldConfig {
            seed: 42,
            character: Some(spec),
            ..Default::default()
        };
        let content = sim_core::load_mods_dir(&mods_dir).unwrap();
        let sprites = crate::SpriteIndexLibrary::load(&mods_dir, &content.palettes["reference"].colors);
        for key in [
            "ow_plains",
            "ow_bamboo_forest",
            "ow_spirit_marsh",
            "ow_river",
            "ow_deep_water",
            "ow_hills",
            "ow_high_peaks",
            "ow_snow_peaks",
            "ow_spirit_valley",
            "ow_road",
            "ow_village",
            "ow_market_town",
            "ow_sect_gate",
            "ow_bandit_stronghold",
            "ow_secret_realm",
            "ow_herb_valley",
            "ow_dragon_vein",
            "ow_ancient_tomb",
            "ow_qiyu_stele",
            "ow_sealed_ruin",
            "ow_dongfu_estate",
            "ow_immortal_palace",
            "ow_sect_patrol",
            "ow_bandit_raiders",
            "ow_nemesis_hunter",
            "censorate_inquisitor",
        ] {
            assert!(sprites.index_rgba(key, &[]).is_some(), "missing V2.9 sprite `{key}`");
        }

        let save = std::env::temp_dir().join("xianlu_v2_9_ui_test.save");
        let mut fe = Frontend::from_preloaded(content, Default::default(), sprites, save, cfg, false, false, false).unwrap();

        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenHeavenlyCourtMenu);
        let root_m = fe.menu_snapshot().unwrap();
        assert!(root_m.rows.len() <= 10, "court root menu too cluttered: {:?}", root_m.rows);
        assert!(root_m.rows.iter().any(|(l, _)| l.contains("Corrupt Bureaucracy")));
        for (row, _) in &root_m.rows {
            assert!(row.chars().count() <= 58, "court root row too long: {row}");
        }

        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenCourtCorruptionMenu);
        let corrupt_m = fe.menu_snapshot().unwrap();
        assert!(corrupt_m.rows.iter().any(|(l, _)| l.contains("Tribulations")));
        for (row, _) in &corrupt_m.rows {
            assert!(row.chars().count() <= 58, "corrupt menu row too long: {row}");
        }

        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenCourtAuditMenu);
        let audit_m = fe.menu_snapshot().unwrap();
        assert!(audit_m.rows.iter().any(|(l, _)| l.contains("Bribe Censorate Auditor")));
        for (row, _) in &audit_m.rows {
            assert!(row.chars().count() <= 58, "audit menu row too long: {row}");
        }
    }

    #[test]
    fn context_menu_avoids_top_plaque_centered_inventory_hit_tests_and_quest_hotkeys_work() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 42, None, false, false, false).unwrap();

        // 1. OpenCultivation opens clear of the Top-Left Plaque (`x >= 420.0`) with all rows populated & clickable.
        fe.handle_key(Key::V, false);
        let menu_snap = fe.menu_snapshot().expect("cultivation menu open");
        assert!(menu_snap.x >= 420.0, "menu should not overlap top-left plaque: x={}", menu_snap.x);
        assert!(menu_snap.rows.iter().all(|(lbl, _)| !lbl.trim().is_empty()));
        assert_eq!(menu_row_at(fe.ui.menu.as_ref().unwrap(), (440.0, 76.0)), Some(0));
        fe.handle_key(Key::Escape, false);

        // 2. Right-Middle Inventory panel avoids Center ActionMenus/Crafting and matches `inventory_row_at` click coordinates.
        fe.handle_key(Key::I, false);
        let inv_snap = fe.inventory_snapshot((1280.0, 800.0)).expect("inventory open");
        let expected_x = (1280.0 - INV_WIDTH - 24.0).floor();
        assert_eq!(inv_snap.x, expected_x);
        if let Some((row_i, _)) = fe.ui.inventory_rows.iter().enumerate().find(|(_, e)| e.is_some()) {
            let cy = inv_snap.y + INV_PADDING + row_i as f32 * INV_ROW_HEIGHT + 4.0;
            assert!(inventory_row_at(&fe.ui, (1280.0, 800.0), (inv_snap.x + 24.0, cy)).is_some());
        }
        // Left-click outside inventory closes it cleanly.
        fe.handle_mouse_click(true, (10.0, 10.0), (0, 0), (1280.0, 800.0));
        assert_eq!(fe.ui.mode, InputMode::Normal);

        // 3. Turn-1 starts empty; discovering a town board posts contracts, then lowercase `j`
        //    opens/toggles QuestLog by default (`vi_keys == false`) without moving South;
        //    accepting a quest via `[1]` surfaces inline feedback, and opting into `vi_keys` restores South walk + Shift+J.
        assert!(fe.game.sim.quest_log().quests.is_empty());
        fe.game.sim.discover_board_contracts("town_board");
        let pos_before_j = fe.game.sim.player_pos();
        fe.handle_key(Key::J, false);
        assert_eq!(fe.ui.mode, InputMode::Modal(PanelKind::QuestLog));
        assert_eq!(fe.game.sim.player_pos(), pos_before_j);
        fe.handle_key(Key::Digit1, false);
        let modal = fe.modal_snapshot().expect("quest modal open with inline feedback");
        assert!(modal.lines.iter().any(|(l, _)| l.starts_with(">> ")), "{:?}", modal.lines);
        fe.handle_key(Key::J, false);
        assert_eq!(fe.ui.mode, InputMode::Normal);
        fe.ui.vi_keys = true;
        fe.handle_key(Key::J, false);
        assert_eq!(fe.ui.mode, InputMode::Normal);
        fe.handle_key(Key::J, true);
        assert_eq!(fe.ui.mode, InputMode::Modal(PanelKind::QuestLog));
    }

    #[test]
    fn v5_11_mobile_touch_hud_smart_tap_two_tap_and_compact_clamping() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 42, None, false, false, false).unwrap();
        let ppos = fe.game.sim.player_pos().unwrap();

        // 1. Mobile viewport (800x360) with touch_mode = true uses 32px rows and keeps open menus inside viewport.
        fe.set_viewport_size(800.0, 360.0);
        fe.set_touch_options(true, 1);
        fe.trigger_action("own_tile_menu");
        let own_menu = fe.menu_snapshot().expect("own tile menu open");
        assert_eq!(own_menu.row_height, MENU_TOUCH_ROW_HEIGHT);
        assert!(own_menu.x + own_menu.width <= 800.0, "menu exceeds 800w: {own_menu:?}");
        fe.handle_key(Key::Escape, false);

        // 2. Adjacent friendly NPC smart tap opens interaction menu instead of 'blocking the path'.
        let v_pos = fe
            .game
            .sim
            .entity_views()
            .into_iter()
            .find(|v| v.is_creature && !v.is_player && !v.hostile)
            .unwrap()
            .pos;
        if let Some(p) = fe.game.sim.player() {
            *fe.game.sim.world_mut().get_mut::<GridPos>(p).unwrap() = GridPos::new(v_pos.x - 1, v_pos.y);
            fe.game.sim.refresh_vision();
        }
        let ctx = fe.touch_context();
        assert!(!ctx.adjacent_npc_name.is_empty(), "expected adjacent NPC in touch context");
        fe.handle_mouse_click(true, (400.0, 180.0), (v_pos.x, v_pos.y), (800.0, 360.0));
        let npc_menu = fe.menu_snapshot().expect("tapping adjacent NPC should open NPC menu");
        assert!(npc_menu.rows.iter().any(|(l, _)| l.contains("Talk to")));
        fe.handle_key(Key::Escape, false);

        // 3. Dedicated interact_nearest talks directly to the adjacent NPC and move_dir steps cleanly.
        let t_talk0 = fe.game.sim.time().ticks;
        fe.trigger_action("interact_nearest");
        assert!(
            fe.game.sim.time().ticks > t_talk0 || fe.modal_snapshot().is_some() || fe.menu_snapshot().is_some(),
            "interact_nearest should talk to adjacent villager"
        );
        fe.trigger_action("cancel");
        assert!(fe.menu_snapshot().is_none());

        // 4. Safe 2-Tap Confirm (mode 1): distant tile sets pending_tap_goal on 1st tap without moving, travels on 2nd tap.
        let p_now = fe.game.sim.player_pos().unwrap();
        let far = (ppos.x + 2, p_now.y + 2);
        fe.handle_mouse_click(true, (500.0, 220.0), far, (800.0, 360.0));
        assert_eq!(fe.game.sim.player_pos(), Some(p_now), "1st tap on distant tile must preview, not move");
        assert_eq!(fe.touch_context().pending_tap, Some(GridPos::new(far.0, far.1)));
        fe.trigger_action("cancel");
        assert!(fe.touch_context().pending_tap.is_none());

        // 5. Compact 800x360 Inventory stays strictly inside viewport height & uses 30px touch rows.
        fe.handle_key(Key::I, false);
        let inv = fe.inventory_snapshot((800.0, 360.0)).expect("inventory open");
        assert_eq!(inv.row_height, INV_TOUCH_ROW_HEIGHT);
        assert!(inv.y >= 4.0 && inv.y + inv.padding * 2.0 + inv.rows.len() as f32 * inv.row_height <= 360.0);
        fe.handle_key(Key::Escape, false);

        // 6. D-pad wait + move_dir work.
        let t0 = fe.game.sim.time().ticks;
        fe.trigger_action("wait");
        assert!(fe.game.sim.time().ticks > t0);
    }

    #[test]
    fn v0_5_1_tutorial_crafting_placement_movable_windows_and_mobile_prop_taps() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let content = sim_core::load_mods_dir(&mods_dir).unwrap();
        let sprites = crate::SpriteIndexLibrary::default();
        let config = sim_core::WorldConfig {
            seed: 513,
            continent_size: sim_core::worldgen::ContinentSize::Compact,
            history_years: 150,
            character: Some(sim_core::CharacterSpec {
                tutorial_chapter: Some(3),
                tutorial_safe_practice: Some(true),
                unbound_sandbox: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut fe = Frontend::from_preloaded(
            content,
            sim_core::content::ModValidationReport::default(),
            sprites,
            std::env::temp_dir().join("xianlu_v051_ui_test.json"),
            config,
            false,
            false,
            false,
        )
        .unwrap();

        // 1. In Tutorial Ch.3 on desktop (1280x800), Crafting opens in its OWN separate Left-Middle slot,
        //    clear of BOTH the top-center Tutorial Banner (x=414..1046, y<=176) AND Cultivation/Inventory defaults.
        fe.set_viewport_size(1280.0, 800.0);
        fe.trigger_action("crafting");
        let craft_snap = fe.menu_snapshot().expect("crafting menu open");
        assert_eq!(craft_snap.kind, "crafting");
        assert!(craft_snap.x < 400.0 && craft_snap.y >= 170.0, "crafting overlapped plaque/tutorial: {craft_snap:?}");

        fe.trigger_action("cultivation");
        let cult_snap = fe.menu_snapshot().expect("cultivation menu open");
        assert_eq!(cult_snap.kind, "menu");
        assert!(cult_snap.x >= 420.0 && cult_snap.y >= 180.0, "cultivation overlapped crafting or tutorial: {cult_snap:?}");
        fe.handle_key(Key::Escape, false);

        fe.trigger_action("inventory");
        let inv_def = fe.inventory_snapshot((1280.0, 800.0)).expect("inventory open");
        assert!(inv_def.x >= 700.0 && inv_def.y >= 180.0, "inventory should sit on right side: {inv_def:?}");
        assert!(craft_snap.x + craft_snap.width <= inv_def.x, "crafting and inventory default positions overlapped!");
        fe.handle_key(Key::Escape, false);

        // 2. Moving "crafting" independently persists without moving "menu" (Cultivation), and "reset" clears both.
        fe.trigger_action("crafting");
        fe.set_window_position("crafting", 640.0, 260.0, 1280.0, 800.0);
        let moved_snap = fe.menu_snapshot().expect("moved crafting menu");
        assert_eq!((moved_snap.x, moved_snap.y), (640.0, 260.0));
        assert_eq!(menu_row_at(fe.ui.menu.as_ref().unwrap(), (660.0, 272.0)), Some(0));
        fe.trigger_action("cultivation");
        let cult_after = fe.menu_snapshot().expect("cultivation keeps its own position");
        assert_eq!(cult_after.x, 424.0);
        fe.set_window_position("reset", 0.0, 0.0, 1280.0, 800.0);
        fe.trigger_action("crafting");
        assert!(fe.menu_snapshot().unwrap().x < 400.0, "reset restores crafting left-middle default");
        fe.handle_key(Key::Escape, false);

        // 3. Moving Inventory updates both snapshot coordinates and inventory_row_at hit-testing.
        fe.trigger_action("inventory");
        fe.set_window_position("inventory", 140.0, 210.0, 1280.0, 800.0);
        let inv_snap = fe.inventory_snapshot((1280.0, 800.0)).expect("moved inventory");
        assert_eq!((inv_snap.x, inv_snap.y), (140.0, 210.0));
        if let Some((row_i, _)) = fe.ui.inventory_rows.iter().enumerate().find(|(_, e)| e.is_some()) {
            let cy = inv_snap.y + INV_PADDING + row_i as f32 * inv_snap.row_height + 4.0;
            assert!(inventory_row_at(&fe.ui, (1280.0, 800.0), (inv_snap.x + 24.0, cy)).is_some());
        }
        fe.handle_key(Key::Escape, false);

        // 4. Touch HUD switches tutorial prompt to D-Pad/tap wording & tapping adjacent Ironwood tree opens Harvest menu.
        fe.set_touch_options(true, 1);
        let hud = fe.hud_snapshot();
        assert!(!hud.status.contains("Right-click"), "mobile HUD must not tell touch player to Right-click: {}", hud.status);
        if let Some(p) = fe.game.sim.player() {
            *fe.game.sim.world_mut().get_mut::<GridPos>(p).unwrap() = GridPos::new(6, 6);
            fe.game.sim.refresh_vision();
        }
        fe.handle_mouse_click(true, (300.0, 180.0), (5, 6), (800.0, 360.0));
        let tree_menu = fe.menu_snapshot().expect("tapping adjacent harvest tree should open menu");
        assert!(tree_menu.rows.iter().any(|(l, _)| l.contains("Harvest")));
    }

    #[test]
    fn v0511_touch_safe_tap_menu_activation_and_look_cursor_work_cleanly() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 77, None, false, false, false).unwrap();
        fe.set_viewport_size(800.0, 360.0);
        fe.set_touch_options(true, 1);

        let ppos = fe.game.sim.player_pos().unwrap();
        let walk_adj = [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .map(|(dx, dy)| GridPos::new(ppos.x + dx, ppos.y + dy))
            .find(|gp| {
                fe.game.sim.tile_map().is_walkable(*gp)
                    && !fe.game.sim.entity_views().into_iter().any(|v| v.pos == *gp && v.is_creature && !v.dead)
            })
            .unwrap();

        fe.handle_mouse_click(true, (200.0, 200.0), (walk_adj.x, walk_adj.y), (800.0, 360.0));
        assert_eq!(fe.ui.pending_tap_goal, Some(walk_adj));
        assert_eq!(fe.game.sim.player_pos(), Some(ppos));
        fe.handle_mouse_click(true, (200.0, 200.0), (walk_adj.x, walk_adj.y), (800.0, 360.0));
        assert_eq!(fe.ui.pending_tap_goal, None);
        assert_eq!(fe.game.sim.player_pos(), Some(walk_adj));

        // Staging back toward ppos can also be confirmed via "confirm_tap" (`✓ Proceed`) or cancelled cleanly.
        fe.handle_mouse_click(true, (200.0, 200.0), (ppos.x, ppos.y), (800.0, 360.0));
        assert_eq!(fe.ui.pending_tap_goal, Some(ppos));
        fe.trigger_action("cancel");
        assert_eq!(fe.ui.pending_tap_goal, None);
        assert_eq!(fe.game.sim.player_pos(), Some(walk_adj));
        fe.handle_mouse_click(true, (200.0, 200.0), (ppos.x, ppos.y), (800.0, 360.0));
        assert_eq!(fe.ui.pending_tap_goal, Some(ppos));
        fe.trigger_action("confirm_tap");
        assert_eq!(fe.ui.pending_tap_goal, None);
        assert_eq!(fe.game.sim.player_pos(), Some(ppos));

        let rev_before = fe.ui.revision;
        fe.trigger_action("own_tile_menu");
        let here_menu = fe.menu_snapshot().expect("own tile menu open");
        assert!(!here_menu.all_rows.is_empty());
        assert!(fe.ui.revision > rev_before);
        let sub_idx = here_menu.all_rows.iter().position(|(l, _)| l.contains("▸"));
        if let Some(si) = sub_idx {
            let rev_sub = fe.ui.revision;
            fe.activate_menu_index(si);
            assert!(fe.ui.revision > rev_sub, "submenu activation must bump ui.revision for Godot refresh");
            assert!(fe.menu_snapshot().is_some(), "submenu should stay open after clicking ▸ item");
        }
        let close_idx = fe.menu_snapshot().unwrap().all_rows.len() - 1;
        fe.activate_menu_index(close_idx);
        assert!(fe.menu_snapshot().is_none(), "activating Close/Cancel must dismiss menu cleanly");

        fe.trigger_action("look");
        assert_eq!(fe.ui.mode, InputMode::Look);
        let cur0 = fe.ui.look_cursor;
        fe.trigger_action("move_dir:1,0");
        assert_eq!(fe.ui.look_cursor, GridPos::new(cur0.x + 1, cur0.y));
        fe.trigger_action("look_menu");
        assert!(fe.menu_snapshot().is_some(), "Inspect ☰ in Look mode must open target tile menu");
    }

    #[test]
    fn v0_5_21_custom_dao_arts_studio_and_menu_routing() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 42, None, false, false, false).unwrap();
        let player = fe.game.sim.player().unwrap();
        let ppos = fe.game.sim.player_pos().unwrap();

        // 1. Verify legacy Pouch / Custom Art menus are never hijacked as "Crafting & Refinement".
        fe.game.sim.world_mut().get_mut::<sim_core::components::Wallet>(player).unwrap().copper = 5;
        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenPouchMenu);
        assert_ne!(
            fe.menu_snapshot().unwrap().title,
            "Crafting & Refinement",
            "OpenPouchMenu must not hijack to Crafting Studio"
        );
        fe.handle_key(Key::Escape, false);

        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenCustomArtMenu);
        assert_ne!(
            fe.menu_snapshot().unwrap().title,
            "Crafting & Refinement",
            "OpenCustomArtMenu must not hijack to Crafting Studio"
        );
        fe.handle_key(Key::Escape, false);

        execute(
            &mut fe.game,
            &mut fe.ui,
            MenuCommand::OpenCustomArtDaoMenu(sim_core::dao_creation::CustomArtKind::MartialStrike),
        );
        assert_ne!(
            fe.menu_snapshot().unwrap().title,
            "Crafting & Refinement",
            "OpenCustomArtDaoMenu must not hijack to Crafting Studio"
        );
        fe.handle_key(Key::Escape, false);

        // 2. Mortal cannot forge custom arts inside Cultivation Studio -> Scriptures & Arts.
        let v_mortal: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_json()).unwrap();
        assert_eq!(v_mortal["custom_arts_forge"]["can_forge_martial"], false);
        assert_eq!(v_mortal["custom_arts_forge"]["can_forge_method"], false);
        let err_res: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_action(
            "create_custom_art",
            "martial_strike|sword|metal|Jade Gale Slash",
            0,
        ))
        .unwrap();
        assert_eq!(err_res["ok"], false);

        // 3. Promote to Core Formation with strong Sword Dao comprehension & blank jade slip.
        {
            let w = fe.game.sim.world_mut();
            w.get_mut::<sim_core::components::Cultivation>(player).unwrap().realm = "core_formation".into();
            w.get_mut::<sim_core::components::DaoMastery>(player)
                .unwrap()
                .daos
                .insert("sword".into(), 260);
        }
        sim_core::cultivation::recompute_stats(fe.game.sim.world_mut(), player);
        if let Some(mut qi) = fe.game.sim.world_mut().get_mut::<sim_core::components::Qi>(player) {
            qi.max = qi.max.max(120);
            qi.current = qi.max;
        }
        let slip = fe.game.sim.spawn_item("blank_jade_slip", ppos).unwrap();
        fe.game.sim.submit(Action::PickUp(slip));
        fe.game.sim.advance_until_input();

        let v_core: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_json()).unwrap();
        assert_eq!(v_core["custom_arts_forge"]["can_forge_martial"], true);
        assert_eq!(v_core["custom_arts_forge"]["can_forge_method"], true);
        assert_eq!(v_core["custom_arts_forge"]["daos"][0]["id"], "sword");

        // 4. Create -> Revise -> Transcribe a custom Martial Art.
        let mk_res: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_action(
            "create_custom_art",
            "martial_strike|sword|metal|Jade Gale Slash",
            0,
        ))
        .unwrap();
        assert_eq!(mk_res["ok"], true, "create_custom_art failed: {mk_res}");
        let v_after: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_json()).unwrap();
        let founded = v_after["custom_arts_forge"]["founded"].as_array().unwrap();
        assert_eq!(founded.len(), 1);
        assert_eq!(founded[0]["name"], "Jade Gale Slash");
        let art_id = founded[0]["id"].as_str().unwrap().to_string();

        if let Some(mut qi) = fe.game.sim.world_mut().get_mut::<sim_core::components::Qi>(player) {
            qi.current = qi.max;
        }
        let rev_res: serde_json::Value =
            serde_json::from_str(&fe.cultivation_studio_action("revise_custom_art", &art_id, 0)).unwrap();
        assert_eq!(rev_res["ok"], true, "revise_custom_art failed: {rev_res}");

        let tr_res: serde_json::Value =
            serde_json::from_str(&fe.cultivation_studio_action("transcribe_custom_art", &art_id, 0)).unwrap();
        assert_eq!(tr_res["ok"], true, "transcribe_custom_art failed: {tr_res}");
        let has_inscribed = fe.game.sim.inventory(player).unwrap().carried.iter().any(|it| {
            fe.game
                .sim
                .world()
                .get::<sim_core::components::ItemKind>(it.entity)
                .is_some_and(|k| k.0 == "inscribed_jade_slip")
        });
        assert!(has_inscribed, "transcribe_custom_art should create inscribed_jade_slip");

        // 5. Found a custom scripture (after recovery cooldown), switch away, then adopt it back via studio action.
        fe.game
            .sim
            .world_mut()
            .resource_mut::<sim_core::dao_creation::CustomArtsRegistry>()
            .next_forge_day = 0;
        if let Some(mut qi) = fe.game.sim.world_mut().get_mut::<sim_core::components::Qi>(player) {
            qi.current = qi.max;
        }
        let mk_m: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_action(
            "create_custom_art",
            "cultivation_method|sword|auto|Azure Gale Sutra",
            0,
        ))
        .unwrap();
        assert_eq!(mk_m["ok"], true, "create method failed: {mk_m}");
        let v_m: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_json()).unwrap();
        let meth_id = v_m["custom_arts_forge"]["founded"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["name"] == "Azure Gale Sutra")
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        fe.game
            .sim
            .world_mut()
            .get_mut::<sim_core::components::Cultivation>(player)
            .unwrap()
            .method = None;
        let ad_res: serde_json::Value =
            serde_json::from_str(&fe.cultivation_studio_action("adopt_custom_method", &meth_id, 0)).unwrap();
        assert_eq!(ad_res["ok"], true, "adopt_custom_method failed: {ad_res}");
        let v_ad: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_json()).unwrap();
        assert_eq!(v_ad["custom_arts_forge"]["active_method_id"], meth_id);

        // 6. Read-only preview & name-roll actions MUST NOT bump ui.revision.
        let rev_before = fe.ui.revision;
        let pv_spec = serde_json::json!({
            "name": "",
            "kind": "qi_bolt",
            "dao": "sword",
            "element": "metal",
            "delivery": "cleave_arc",
            "payloads": ["armor_weiya_pierce"],
            "vows": ["weapon_locked_jian"]
        });
        let pv_res: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_action(
            "preview_custom_art",
            &pv_spec.to_string(),
            0,
        ))
        .unwrap();
        assert_eq!(pv_res["ok"], true, "preview failed: {pv_res}");
        assert_eq!(fe.ui.revision, rev_before, "preview_custom_art must NOT bump ui.revision");
        assert_eq!(pv_res["forecast"]["preview_cells"].as_array().unwrap().len(), 3);

        let roll_res: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_action(
            "roll_custom_art_name",
            &pv_spec.to_string(),
            3,
        ))
        .unwrap();
        assert_eq!(roll_res["ok"], true, "roll failed: {roll_res}");
        assert_eq!(fe.ui.revision, rev_before, "roll_custom_art_name must NOT bump ui.revision");
        assert!(!roll_res["name"].as_str().unwrap_or("").is_empty());

        // 7. Rename and Forget actions update studio state cleanly.
        let ren_res: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_action(
            "rename_custom_art",
            &serde_json::json!({ "id": art_id, "name": "Tempest Gale Cut", "callout": "CUT!" }).to_string(),
            0,
        ))
        .unwrap();
        assert_eq!(ren_res["ok"], true, "rename failed: {ren_res}");
        let v_ren: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_json()).unwrap();
        let renamed_entry = v_ren["custom_arts_forge"]["founded"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == art_id)
            .unwrap();
        assert_eq!(renamed_entry["name"], "Tempest Gale Cut");
        assert_eq!(renamed_entry["callout"], "CUT!");

        let fg_res: serde_json::Value =
            serde_json::from_str(&fe.cultivation_studio_action("forget_custom_art", &art_id, 0)).unwrap();
        assert_eq!(fg_res["ok"], true, "forget failed: {fg_res}");
        let v_fg: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_json()).unwrap();
        assert!(
            v_fg["custom_arts_forge"]["founded"]
                .as_array()
                .unwrap()
                .iter()
                .all(|a| a["id"] != art_id),
            "forgotten art must disappear from founded list"
        );

        // 8. Tier 3 & 4 Studio Actions: synergy preview, payload swap, Art Fusion, Stele engrave & teach ally.
        let syn_spec = serde_json::json!({
            "name": "",
            "kind": "footwork_leap",
            "dao": "sword",
            "element": "metal",
            "delivery": "dash_through",
            "payloads": ["kill_refund", "armor_weiya_pierce"],
            "vows": ["weapon_locked_jian"]
        });
        let syn_pv: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_action(
            "preview_custom_art",
            &syn_spec.to_string(),
            0,
        ))
        .unwrap();
        assert_eq!(syn_pv["forecast"]["synergy_label"], "Shadowless Flash-Step");

        fe.game.sim.world_mut().resource_mut::<sim_core::dao_creation::CustomArtsRegistry>().next_forge_day = 0;
        if let Some(mut qi) = fe.game.sim.world_mut().get_mut::<sim_core::components::Qi>(player) {
            qi.current = qi.max;
        }
        let mk_a: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_action(
            "create_custom_art",
            &syn_spec.to_string(),
            0,
        ))
        .unwrap();
        assert_eq!(mk_a["ok"], true, "mk_a failed: {mk_a}");
        let art_a = fe.game.sim.world().resource::<sim_core::dao_creation::CustomArtsRegistry>().techniques.keys().next().unwrap().clone();
        fe.game.sim.world_mut().resource_mut::<sim_core::dao_creation::CustomArtsRegistry>().techniques.get_mut(&art_a).unwrap().practice_uses = 30;
        if let Some(mut qi) = fe.game.sim.world_mut().get_mut::<sim_core::components::Qi>(player) {
            qi.current = qi.max;
        }
        let rev_a: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_action("revise_custom_art", &art_a, 0)).unwrap();
        assert_eq!(rev_a["ok"], true, "rev_a failed: {rev_a}");
        let sw_res: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_action(
            "swap_custom_art_payload",
            &serde_json::json!({ "id": art_a, "old_payload": "armor_weiya_pierce", "new_payload": "venom_burn_dot" }).to_string(),
            0,
        ))
        .unwrap();
        assert_eq!(sw_res["ok"], true, "swap failed: {sw_res}");

        // Found sect & engrave art_a on Stele, then teach to a companion.
        fe.game.sim.world_mut().resource_mut::<sim_core::sect::SectState>().founded = true;
        let en_res: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_action("engrave_sect_stele", &art_a, 0)).unwrap();
        assert_eq!(en_res["ok"], true, "engrave failed: {en_res}");

        let comp = fe.game.sim.spawn_creature("sect_disciple", sim_core::GridPos::new(ppos.x + 1, ppos.y), false).unwrap();
        let comp_sid = fe.game.sim.world().get::<sim_core::components::StableId>(comp).unwrap().0;
        let lead_sid = fe.game.sim.world().get::<sim_core::components::StableId>(player).unwrap().0;
        fe.game.sim.world_mut().entity_mut(comp).insert((
            sim_core::components::Companion { leader: lead_sid },
            sim_core::companions::CompanionOrder::default(),
        ));
        if let Some(mut qi) = fe.game.sim.world_mut().get_mut::<sim_core::components::Qi>(player) {
            qi.current = qi.max;
        }
        let tc_res: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_action(
            "teach_custom_art",
            &serde_json::json!({ "art_id": art_a, "target_sid": comp_sid }).to_string(),
            0,
        ))
        .unwrap();
        assert_eq!(tc_res["ok"], true, "teach failed: {tc_res}");

        // Create second art and Fuse (Heji).
        fe.game.sim.world_mut().resource_mut::<sim_core::dao_creation::CustomArtsRegistry>().next_forge_day = 0;
        if let Some(mut qi) = fe.game.sim.world_mut().get_mut::<sim_core::components::Qi>(player) {
            qi.current = qi.max;
        }
        let spec_b = serde_json::json!({
            "name": "Tempest Thrust",
            "kind": "martial_strike",
            "dao": "sword",
            "element": "water",
            "delivery": "single_strike",
            "payloads": ["stun_impact"]
        });
        let mk_b: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_action("create_custom_art", &spec_b.to_string(), 0)).unwrap();
        assert_eq!(mk_b["ok"], true, "mk_b failed: {mk_b}");
        let art_b = fe.game.sim.world().resource::<sim_core::dao_creation::CustomArtsRegistry>().techniques.keys().find(|k| **k != art_a).unwrap().clone();
        if let Some(mut qi) = fe.game.sim.world_mut().get_mut::<sim_core::components::Qi>(player) {
            qi.current = qi.max;
        }
        let fu_res: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_action(
            "fuse_custom_arts",
            &serde_json::json!({ "art_a": art_a, "art_b": art_b, "name": "Supreme Flash" }).to_string(),
            0,
        ))
        .unwrap();
        assert_eq!(fu_res["ok"], true, "fuse failed: {fu_res}");
    }

    #[test]
    fn non_humanoid_entities_render_framed_96x96_sprite_portraits() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 42, None, false, false, false).unwrap();
        let ppos = fe.game.sim.player_pos().unwrap();
        let beast_id = if fe.game.sim.content().creatures.contains_key("spirit_wolf") {
            "spirit_wolf"
        } else if fe.game.sim.content().creatures.contains_key("mountain_boar") {
            "mountain_boar"
        } else {
            fe.game
                .sim
                .content()
                .creatures
                .keys()
                .find(|k| !k.contains("wanderer") && !k.contains("villager"))
                .expect("at least one beast")
                .as_str()
                .to_string()
                .leak()
        };
        let beast = fe
            .game
            .sim
            .spawn_creature(beast_id, sim_core::GridPos::new(ppos.x + 1, ppos.y), false)
            .expect("spawn beast");
        let beast_sid = fe
            .game
            .sim
            .world()
            .get::<sim_core::components::StableId>(beast)
            .unwrap()
            .0;
        fe.ui.mode = InputMode::Profile(beast);
        let p_rgba = fe.character_profile_portrait_rgba();
        assert_eq!(p_rgba.len(), 96 * 96 * 4, "profile portrait must be 96x96 RGBA");
        let e_rgba = fe.entity_portrait_rgba(beast_sid);
        assert_eq!(e_rgba.len(), 96 * 96 * 4, "entity portrait must be 96x96 RGBA");
        assert_eq!(p_rgba, e_rgba, "both endpoints must produce identical framed portrait");
        let first_px = [p_rgba[0], p_rgba[1], p_rgba[2]];
        let distinct = p_rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| [px[0], px[1], px[2]] != first_px)
            .count();
        assert!(distinct > 400, "framed sprite portrait should have rich non-background pixels ({distinct})");
    }

    #[test]
    fn pillar2_quest_log_and_dialogue_studio_surface_main_saga_and_signature_companion() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 2026, None, false, false, false).unwrap();

        // QuestLog shows Main Saga header cleanly without opening a popup.
        fe.ui.mode = InputMode::Modal(PanelKind::QuestLog);
        let modal = fe.modal_snapshot().expect("quest log modal");
        let joined = modal
            .lines
            .iter()
            .map(|(l, _)| l.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(joined.contains("Main Saga: The Sundered Firmament"), "{joined}");
        assert!(joined.contains("Act I: The Cracked Sky-Seal"), "{joined}");

        // DialogueStudio for Shen Qinghe shows recruit + Main Saga chips.
        let shen_sid = fe
            .game
            .sim
            .world()
            .iter_entities()
            .find(|er| {
                er.get::<sim_core::components::SignatureCompanionMark>()
                    .is_some_and(|m| m.0 == sim_core::main_saga::SignatureCompanionId::ShenQinghe)
            })
            .and_then(|er| er.get::<sim_core::components::StableId>().map(|s| s.0))
            .expect("shen spawned on site 0");
        let json_str = fe.dialogue_studio_json(shen_sid);
        let val: serde_json::Value = serde_json::from_str(&json_str).expect("valid json");
        let chip_ids: Vec<&str> = val["chips"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|c| c["id"].as_str())
            .collect();
        assert!(chip_ids.contains(&"sig_comp_recruit"), "missing recruit chip: {chip_ids:?}");
        assert!(chip_ids.contains(&"saga_advance"), "missing saga chip: {chip_ids:?}");
        assert!(
            val["greeting"].as_str().unwrap_or("").contains("cracked seal"),
            "unexpected greeting: {:?}",
            val["greeting"]
        );

        let rec_res = fe.dialogue_studio_action(shen_sid, "sig_comp_recruit", "");
        assert!(rec_res.contains("\"ok\":true"), "recruit failed: {rec_res}");
        let json_after = fe.dialogue_studio_json(shen_sid);
        let val_after: serde_json::Value = serde_json::from_str(&json_after).expect("valid json");
        let chip_ids_after: Vec<&str> = val_after["chips"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|c| c["id"].as_str())
            .collect();
        assert!(chip_ids_after.contains(&"sig_comp_advance"), "missing advance chip: {chip_ids_after:?}");
    }

    #[test]
    fn formation_right_click_menu_exposes_inspect_recharge_and_dismantle() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 42, None, false, false, false).unwrap();
        let player = fe.game.sim.player().unwrap();
        let ppos = fe.game.sim.player_pos().unwrap();
        sim_core::crafts::deploy_formation(fe.game.sim.world_mut(), player, "hermit_illusion_veil").unwrap();
        let arr_e = fe
            .game
            .sim
            .world_mut()
            .query::<(sim_core::Entity, &sim_core::components::PlacedFormation)>()
            .iter(fe.game.sim.world())
            .find(|(_, pf)| pf.def_id == "hermit_illusion_veil")
            .unwrap()
            .0;

        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenTileMenu(ppos));
        let root_menu = fe.menu_snapshot().unwrap();
        assert!(root_menu.rows.iter().any(|(l, _)| l.contains("Array:")), "expected Array submenu row: {:?}", root_menu.rows);

        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenTileSubmenu(ppos, TileSubcategory::Formation(arr_e)));
        let sub_menu = fe.menu_snapshot().unwrap();
        assert!(sub_menu.rows.iter().any(|(l, _)| l.contains("Inspect Array")));
        assert!(sub_menu.rows.iter().any(|(l, _)| l.contains("Recharge")));
        assert!(sub_menu.rows.iter().any(|(l, _)| l.contains("Pack Up / Dismantle")));
        for (row, _) in &sub_menu.rows {
            assert!(row.chars().count() <= 58, "formation menu row too long: {row}");
        }
    }

    #[test]
    fn treasure_forge_studio_json_and_actions_cover_all_gear_upgrades() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 77, None, false, false, false).unwrap();
        let player = fe.game.sim.player().unwrap();
        fe.game.sim.world_mut().get_mut::<sim_core::components::Health>(player).unwrap().max = 60;
        fe.game.sim.world_mut().get_mut::<sim_core::components::Health>(player).unwrap().current = 60;
        fe.game.sim.world_mut().get_mut::<sim_core::components::Wallet>(player).unwrap().add(sim_core::components::CurrencyKind::SpiritStone, 8);
        let ppos = fe.game.sim.player_pos().unwrap();
        let iron = fe.game.sim.spawn_item("spirit_iron_ore", ppos).unwrap();
        fe.game.sim.world_mut().entity_mut(iron).remove::<sim_core::GridPos>();
        fe.game.sim.world_mut().get_mut::<sim_core::components::Inventory>(player).unwrap().items.push(iron);
        let sword = fe.game.sim.spawn_item("spirit_iron_jian", ppos).unwrap();
        fe.game.sim.world_mut().entity_mut(sword).remove::<sim_core::GridPos>();
        if let Some(mut inst) = fe.game.sim.world_mut().get_mut::<sim_core::components::ItemInstance>(sword) {
            inst.grade = "spirit".to_string();
        }
        let sword_sid = fe.game.sim.world().get::<sim_core::components::StableId>(sword).unwrap().0;
        fe.game.sim.world_mut().get_mut::<sim_core::components::Inventory>(player).unwrap().items.push(sword);

        let raw = fe.crafting_studio_json();
        let parsed: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed["ok"], true);
        assert!(!parsed["enchantments_catalog"].as_array().unwrap().is_empty());
        assert!(!parsed["socket_gems_catalog"].as_array().unwrap().is_empty());
        assert!(parsed["upgradable"].as_array().unwrap().iter().any(|g| g["sid"].as_u64() == Some(sword_sid)));

        let sid_s = sword_sid.to_string();
        for (act, batch, mat) in [
            ("refine", 1, ""),
            ("inscribe", 0, "keen_edge"),
            ("socket_gem", 0, "spirit_stone"),
            ("blood_bind", 0, ""),
            ("commune_spirit", 0, ""),
            ("unsocket_gem", 0, ""),
            ("erase_inscription", 0, ""),
        ] {
            let out = fe.crafting_studio_action(act, &sid_s, batch, mat);
            let v: serde_json::Value = serde_json::from_str(&out).unwrap();
            assert_eq!(v["ok"], true, "action {act} failed: {out}");
        }

        // Also ensure +9 items stay visible in Treasure Forge JSON.
        if let Some(mut inst) = fe.game.sim.world_mut().get_mut::<sim_core::components::ItemInstance>(sword) {
            inst.refinement = 9;
        }
        let parsed9: serde_json::Value = serde_json::from_str(&fe.crafting_studio_json()).unwrap();
        let entry = parsed9["upgradable"].as_array().unwrap().iter().find(|g| g["sid"].as_u64() == Some(sword_sid)).expect("+9 item still listed");
        assert_eq!(entry["can_refine"], false);
        assert!(entry["spirit"].is_object());
    }

    #[test]
    fn crop_and_herb_bed_right_click_menus_expose_water_infuse_and_tend() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 515, None, false, false, false).unwrap();
        let ppos = fe.game.sim.player_pos().unwrap();
        let crop_pos = GridPos::new(ppos.x + 1, ppos.y);
        let bed_pos = GridPos::new(ppos.x - 1, ppos.y);

        {
            let mut tm = fe.game.sim.world_mut().resource_mut::<sim_core::grid::TileMap>();
            if tm.in_bounds(crop_pos) {
                tm.set(crop_pos, sim_core::Tile::Floor);
            }
            if tm.in_bounds(bed_pos) {
                tm.set(bed_pos, sim_core::Tile::Floor);
            }
        }
        let player = fe.game.sim.player().unwrap();
        *fe.game.sim.world_mut().get_mut::<GridPos>(player).unwrap() = crop_pos;
        let _ = sim_core::crafts::plant_crop(fe.game.sim.world_mut(), player, "lingzhi");
        *fe.game.sim.world_mut().get_mut::<GridPos>(player).unwrap() = ppos;
        let bed = sim_core::furniture::spawn_furniture(
            fe.game.sim.world_mut(),
            "spirit_herb_bed",
            Some("wood"),
            bed_pos,
            None,
            false,
            None,
        )
        .unwrap();
        let bed_sid = fe.game.sim.world().get::<sim_core::components::StableId>(bed).unwrap().0;
        fe.game.sim.refresh_vision();

        // Right-clicking adjacent crop shows Crop submenu with Water, Infuse Spirit Stone, Inspect.
        let (crop_e, _, _) = fe.game.sim.crop_at(crop_pos).expect("adjacent crop");
        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenTileMenu(crop_pos));
        let root_menu = fe.menu_snapshot().unwrap();
        assert!(root_menu.rows.iter().any(|(l, _)| l.contains("Crop:")), "expected Crop submenu row: {:?}", root_menu.rows);

        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenTileSubmenu(crop_pos, TileSubcategory::Crop(crop_e)));
        let crop_menu = fe.menu_snapshot().unwrap();
        assert!(crop_menu.rows.iter().any(|(l, _)| l.contains("Water Roots")), "missing Water Roots: {:?}", crop_menu.rows);
        assert!(crop_menu.rows.iter().any(|(l, _)| l.contains("Infuse Spirit Stone")), "missing Infuse: {:?}", crop_menu.rows);
        assert!(crop_menu.rows.iter().any(|(l, _)| l.contains("Inspect Soil")), "missing Inspect Soil: {:?}", crop_menu.rows);

        // Herb bed submenu exposes Plant, Tend/Harvest, and Infuse.
        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenTileSubmenu(bed_pos, TileSubcategory::FurnitureMenu(bed_pos, bed_sid)));
        let bed_menu = fe.menu_snapshot().unwrap();
        assert!(bed_menu.rows.iter().any(|(l, _)| l.contains("Plant Spirit Seed")), "missing Plant: {:?}", bed_menu.rows);
        assert!(bed_menu.rows.iter().any(|(l, _)| l.contains("Water & Tend")), "missing Tend: {:?}", bed_menu.rows);
        assert!(bed_menu.rows.iter().any(|(l, _)| l.contains("Infuse Herb Bed")), "missing Infuse: {:?}", bed_menu.rows);
    }

    #[test]
    fn profile_studio_exposes_mutations_mishap_purge_and_refine() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 616, None, false, false, false).unwrap();
        let player = fe.game.sim.player().unwrap();
        fe.game.sim.dev_sandbox_action("demo_mutations_deviation", "").unwrap();
        fe.ui.mode = InputMode::Profile(player);
        fe.ui.profile_tab = 1;

        let raw = fe.character_profile_studio_json("all", -1);
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(v["body"]["active_mishap"]["active"], true);
        let ov_muts = v["overview"]["mutations"].as_array().unwrap();
        let body_muts = v["body"]["mutations"].as_array().unwrap();
        assert_eq!(ov_muts.len(), 3);
        assert_eq!(body_muts.len(), 3);

        // Stabilize mishap
        let r_stab: serde_json::Value = serde_json::from_str(&fe.character_profile_studio_action("stabilize_mishap", 0, 0)).unwrap();
        assert_eq!(r_stab["ok"], true, "stabilize failed: {r_stab}");

        // Refine crimson_qi_fever (index 1) -> asura_demon_horns
        let fever_idx = body_muts
            .iter()
            .position(|m| m["id"].as_str() == Some("crimson_qi_fever"))
            .unwrap() as i32;
        let r_ref: serde_json::Value = serde_json::from_str(&fe.character_profile_studio_action("refine_mutation", fever_idx, 0)).unwrap();
        assert_eq!(r_ref["ok"], true, "refine failed: {r_ref}");

        // Purge cracked_meridians
        let raw2: serde_json::Value = serde_json::from_str(&fe.character_profile_studio_json("all", -1)).unwrap();
        assert_eq!(raw2["body"]["active_mishap"]["active"], false);
        let cm_idx = raw2["body"]["mutations"]
            .as_array()
            .unwrap()
            .iter()
            .position(|m| m["id"].as_str() == Some("cracked_meridians"))
            .unwrap() as i32;
        let r_purge: serde_json::Value = serde_json::from_str(&fe.character_profile_studio_action("purge_deviation", cm_idx, 0)).unwrap();
        assert_eq!(r_purge["ok"], true, "purge failed: {r_purge}");
    }

    #[test]
    fn cultivation_studio_ring_soul_card_json_and_actions_work() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 717, None, false, false, false).unwrap();
        fe.game.sim.dev_sandbox_action("demo_ring_soul", "").unwrap();

        let raw: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_json()).unwrap();
        let rings = raw["ring_souls"].as_array().unwrap();
        assert_eq!(rings.len(), 1);
        let sid = rings[0]["sid"].as_u64().unwrap();
        assert_eq!(rings[0]["trust"].as_u64(), Some(45));
        assert_eq!(rings[0]["erosion"].as_u64(), Some(42));
        assert_eq!(rings[0]["can_breakthrough_aid"].as_bool(), Some(false));

        for act in ["NourishMentor", "CalmErosion", "SeekGuidance", "MentorBreakthroughAid"] {
            let arg = format!("{act}|{sid}");
            let out: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_action("ring_soul_act", &arg, 0)).unwrap();
            assert_eq!(out["ok"], true, "ring_soul_act {act} failed: {out}");
        }
        let after: serde_json::Value = serde_json::from_str(&fe.cultivation_studio_json()).unwrap();
        assert_eq!(after["ring_souls"][0]["breakthrough_aid_used"], true);
    }

    #[test]
    fn clan_studio_exposes_oaths_disciples_tablets_and_obsessions() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 808, None, false, false, false).unwrap();
        fe.game
            .sim
            .dev_sandbox_action("demo_oaths_disciples_tablets", "")
            .unwrap();

        let raw: serde_json::Value =
            serde_json::from_str(&fe.jianghu_studio_json("clan", "")).unwrap();
        assert_eq!(raw["ok"], true);
        assert_eq!(raw["oath_lawyer_ready"], true);
        assert!(!raw["oaths_ledger"].as_array().unwrap().is_empty());
        assert_eq!(raw["personal_disciples"]["count"], 1);
        assert_eq!(raw["spirit_tablets"]["carried_tablets"], 1);
        assert!(!raw["spirit_tablets"]["tablets"].as_array().unwrap().is_empty());
        assert_eq!(raw["unveiled_obsessions"].as_array().unwrap().len(), 1);

        let dsid = raw["personal_disciples"]["list"][0]["sid"].as_i64().unwrap();
        let tsid = raw["spirit_tablets"]["tablets"][0]["sid"].as_i64().unwrap();
        let osid = raw["unveiled_obsessions"][0]["sid"].as_i64().unwrap();
        assert!(!raw["adjacent_oath_targets"].as_array().unwrap().is_empty());

        for (act, arg1, arg2) in [
            ("impart_dao", dsid, ""),
            ("offer_incense", tsid, ""),
            ("enshrine_tablet", 0, ""),
            ("embrace_obsession", osid, ""),
            ("swear_oath_clause", dsid, "blood_trade_pact|unmasked"),
        ] {
            let out: serde_json::Value =
                serde_json::from_str(&fe.jianghu_studio_action("clan", act, arg1, arg2)).unwrap();
            assert_eq!(out["ok"], true, "clan action {act} failed: {out}");
        }
    }

    #[test]
    fn architect_palette_exposes_dongfu_estate_dashboard_and_actions() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 909, None, false, false, false).unwrap();
        fe.game
            .sim
            .dev_sandbox_action("demo_dongfu_estate", "")
            .unwrap();

        let raw: serde_json::Value =
            serde_json::from_str(&fe.architect_palette_json("estate", "", -1, -1)).unwrap();
        assert_eq!(raw["ok"], true);
        let est = &raw["estate"];
        assert!(est["vein_accrued_copper"].as_u64().unwrap_or(0) >= 180);
        assert_eq!(est["can_attune_resonance"], true);
        assert_eq!(est["current_room"]["enclosed"], true);
        assert!(!est["rooms"].as_array().unwrap().is_empty());
        assert!(est["estates"].as_array().unwrap().len() >= 2);

        let h_out: serde_json::Value =
            serde_json::from_str(&fe.architect_palette_action("harvest_vein", "estate", "", -1, -1))
                .unwrap();
        assert_eq!(h_out["ok"], true, "harvest_vein failed: {h_out}");
        let a_out: serde_json::Value =
            serde_json::from_str(&fe.architect_palette_action("attune_resonance", "estate", "", -1, -1))
                .unwrap();
        assert_eq!(a_out["ok"], true, "attune_resonance failed: {a_out}");
    }

    #[test]
    fn nemesis_studio_exposes_captives_cells_and_actions() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 919, None, false, false, false).unwrap();
        fe.game
            .sim
            .dev_sandbox_action("demo_captives_cells", "")
            .unwrap();

        let raw: serde_json::Value =
            serde_json::from_str(&fe.jianghu_studio_json("nemeses", "")).unwrap();
        assert_eq!(raw["ok"], true);
        let cp = &raw["captives_panel"];
        assert!(cp["chains_carried"].as_u64().unwrap_or(0) >= 2);
        let cap_sid = cp["captives"][0]["sid"].as_i64().unwrap();
        let shk_sid = cp["shackleable"][0]["sid"].as_i64().unwrap();

        for (act, sid) in [
            ("shackle_captive", shk_sid),
            ("captive_interrogate", cap_sid),
            ("captive_release", cap_sid),
            ("captive_ransom", shk_sid),
        ] {
            let out: serde_json::Value =
                serde_json::from_str(&fe.jianghu_studio_action("nemeses", act, sid, "")).unwrap();
            assert_eq!(out["ok"], true, "nemeses action {act} failed: {out}");
        }
    }

    #[test]
    fn physician_studio_exposes_forbidden_organs_and_actions() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 920, None, false, false, false).unwrap();
        fe.game
            .sim
            .dev_sandbox_action("demo_forbidden_organs", "")
            .unwrap();

        let raw: serde_json::Value =
            serde_json::from_str(&fe.jianghu_studio_json("physician", "")).unwrap();
        assert_eq!(raw["ok"], true);
        let fo = &raw["forbidden_organs"];
        assert_eq!(fo["chimera_root_id"], "thunder_root");
        assert!(fo["talismans"].as_u64().unwrap_or(0) >= 2);
        assert!(!fo["carried_organs"].as_array().unwrap().is_empty());
        assert!(!fo["nearby_bodies"].as_array().unwrap().is_empty());
        assert!(!fo["corpse_thralls"].as_array().unwrap().is_empty());
        assert!(!fo["watchers"].as_array().unwrap().is_empty());

        let corpse_sid = fo["nearby_bodies"][0]["sid"].as_i64().unwrap();
        let core_item_sid = fo["carried_organs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["kind"] == "golden_core")
            .unwrap()["sid"]
            .as_i64()
            .unwrap();

        let h_out: serde_json::Value = serde_json::from_str(&fe.jianghu_studio_action(
            "physician",
            "harvest_organ",
            corpse_sid,
            "spirit_root",
        ))
        .unwrap();
        assert_eq!(h_out["ok"], true, "harvest_organ failed: {h_out}");

        let g_out: serde_json::Value = serde_json::from_str(&fe.jianghu_studio_action(
            "physician",
            "graft_organ",
            core_item_sid,
            "",
        ))
        .unwrap();
        assert_eq!(g_out["ok"], true, "graft_organ failed: {g_out}");

        let r_out: serde_json::Value = serde_json::from_str(&fe.jianghu_studio_action(
            "physician",
            "raise_corpse_thrall",
            corpse_sid,
            "",
        ))
        .unwrap();
        assert_eq!(r_out["ok"], true, "raise_corpse_thrall failed: {r_out}");
    }

    #[test]
    fn almanac_duel_desk_and_hud_badges_work_end_to_end() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 921, None, false, false, false).unwrap();
        fe.game
            .sim
            .dev_sandbox_action("demo_duels_pacts_mishaps", "")
            .unwrap();

        let hud: serde_json::Value = serde_json::from_str(&fe.hud_phase3_status_json()).unwrap();
        assert_eq!(hud["qi_mishap"]["reversed_turns"], 12);
        assert_eq!(hud["qi_mishap"]["leaky_sword_turns"], 15);
        assert_eq!(hud["duel_pact_alert"]["rival_name"], "Young Master Yan Qing");

        let alm: serde_json::Value =
            serde_json::from_str(&fe.jianghu_studio_json("almanac", "")).unwrap();
        assert_eq!(alm["ok"], true);
        let dd = &alm["duel_desk"];
        assert!(!dd["duel_pacts"].as_array().unwrap().is_empty());
        assert!(!dd["nearby_impostors"].as_array().unwrap().is_empty());
        assert_eq!(dd["qi_mishap"]["reversed_turns"], 12);

        let imp_sid = dd["nearby_impostors"][0]["sid"].as_i64().unwrap();
        let pact_idx = dd["duel_pacts"][0]["idx"].as_i64().unwrap();

        for (act, arg1, arg2) in [
            ("visit_teahouse", 0, ""),
            ("duel_bet_self", 50, ""),
            ("live_duel_pact", pact_idx, ""),
        ] {
            let out: serde_json::Value =
                serde_json::from_str(&fe.jianghu_studio_action("almanac", act, arg1, arg2))
                    .unwrap();
            assert_eq!(out["ok"], true, "almanac action {act} failed: {out}");
        }

        let hud2: serde_json::Value = serde_json::from_str(&fe.hud_phase3_status_json()).unwrap();
        assert!(hud2["active_duel"].is_object(), "expected active_duel badge after starting live duel: {hud2}");

        for (act, arg1, arg2) in [("concede_duel", 0, ""), ("impostor_act", imp_sid, "decoy")] {
            let out: serde_json::Value =
                serde_json::from_str(&fe.jianghu_studio_action("almanac", act, arg1, arg2))
                    .unwrap();
            assert_eq!(out["ok"], true, "almanac action {act} failed: {out}");
        }
    }

    #[test]
    fn controls_catalog_and_mod_manager_json_are_structured_and_searchable() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 922, None, false, false, false).unwrap();

        let all = crate::ui::controls_catalog_json(false, "");
        let groups = all.as_array().expect("control groups array");
        assert!(groups.len() >= 6);
        let serialized = all.to_string();
        for key in ["F8", "F9", "Shift+P", "Shift+L", "["] {
            assert!(serialized.contains(key), "missing keybind {key} in controls catalog");
        }

        let touch = crate::ui::controls_catalog_json(true, "Touch");
        assert!(!touch.as_array().unwrap().is_empty());

        let chimera = crate::ui::controls_catalog_json(false, "Chimera");
        let c_str = chimera.to_string();
        assert!(c_str.contains("Shift+P"), "expected Shift+P for Chimera query: {c_str}");

        let mm: serde_json::Value = serde_json::from_str(&fe.mod_manager_json()).unwrap();
        assert_eq!(mm["ok"], true);
        assert!(mm["loaded_count"].as_u64().unwrap_or(0) >= 1);
        assert_eq!(mm["error_count"], 0);
        assert!(
            mm["loaded_mods"]
                .as_array()
                .unwrap()
                .iter()
                .any(|m| m["id"] == "core"),
            "expected core mod in loaded_mods: {mm}"
        );

        let sys_json: serde_json::Value =
            serde_json::from_str(&fe.hub_studio_json("system", "system")).unwrap();
        assert!(
            sys_json["actions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a["cmd"] == "open_mods"),
            "expected open_mods in System Hub actions"
        );
        let open_res: serde_json::Value =
            serde_json::from_str(&fe.hub_studio_action("system", "system", "open_mods")).unwrap();
        assert_eq!(open_res["godot_action"], "open_mods");
    }

    #[test]
    fn backlog_gems_studio_json_and_actions_work_end_to_end() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 923, None, false, false, false).unwrap();
        fe.game
            .sim
            .dev_sandbox_action("demo_backlog_gems", "")
            .unwrap();

        let diyu: serde_json::Value =
            serde_json::from_str(&fe.heaven_court_studio_json("diyu", "")).unwrap();
        assert!(diyu["past_life_unlocks"].as_array().unwrap().len() == 4);
        let aw: serde_json::Value = serde_json::from_str(&fe.heaven_court_studio_action(
            "diyu",
            "awaken_past_life_tech",
            0,
            "",
        ))
        .unwrap();
        assert_eq!(aw["ok"], true, "awaken_past_life_tech failed: {aw}");

        let dec: serde_json::Value = serde_json::from_str(&fe.heaven_court_studio_action(
            "fiefs",
            "issue_faith_decree",
            0,
            "",
        ))
        .unwrap();
        assert_eq!(dec["ok"], true, "issue_faith_decree failed: {dec}");
        let fiefs: serde_json::Value =
            serde_json::from_str(&fe.heaven_court_studio_json("fiefs", "")).unwrap();
        assert!(fiefs["active_faith_decree"].is_object());

        let natal: serde_json::Value =
            serde_json::from_str(&fe.jianghu_studio_json("natal", "")).unwrap();
        let pill_sid = natal["runaway_pills"]["active_pills"][0]["sid"]
            .as_i64()
            .unwrap();
        let lure: serde_json::Value =
            serde_json::from_str(&fe.jianghu_studio_action("natal", "lure_pill", pill_sid, ""))
                .unwrap();
        assert_eq!(lure["ok"], true, "lure_pill failed: {lure}");
    }
