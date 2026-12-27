extends RefCounted
## Extracted CLI demo & direct-launch routing helper for main.gd.

static func run_launch_args(
	host,
	seed: int,
	biome: String,
	permadeath: bool,
	load_save: bool,
	open_profile: bool,
	profile_tab_arg: int,
	skip_title: bool,
	screen_arg: String,
	action_arg: String,
	tut_chapter_arg: int,
	compendium_tab_arg: int,
	compendium_query_arg: String
) -> void:
	var direct_to_game: bool = load_save or open_profile or biome != "" or skip_title or screen_arg == "game" or (host.screenshot_path != "" and screen_arg == "")
	if tut_chapter_arg >= 1 and screen_arg != "tutorials":
		var err: String = host.sim.start_custom_game(host.mods_dir, {
			"seed": maxi(1, abs(seed)),
			"unbound_sandbox": true,
			"continent_size": "compact",
			"history_years": 150,
			"tutorial_chapter": tut_chapter_arg,
			"tutorial_safe_practice": bool(host.settings_ui.settings.get("tutorial_safe_practice", true)),
		})
		if err != "":
			push_error("Could not start Tutorial Ch.%d: %s" % [tut_chapter_arg, err])
			host._show_title_screen()
			host.title_char_ui.set_startup_error("Startup error: %s" % err)
			return
		host._enter_playing()
		if action_arg != "":
			if action_arg == "sect_politics":
				host.sim.trigger_ui_action("sect")
				host.sim.activate_menu_item(0)
			elif action_arg == "aim_skill_1":
				host.sim.key_input(KEY_1, false)
			elif action_arg == "open_capital_gate_menu":
				var gp: Vector2i = host.sim.player_pos()
				var vp_sz: Vector2 = host.get_viewport().get_visible_rect().size
				host.sim.mouse_click(false, 640.0, 260.0, gp.x, gp.y - 2, vp_sz.x, vp_sz.y)
			else:
				host.sim.trigger_ui_action(action_arg)
			host._refresh()
		if host._open_inv_arg and host.inventory_bar_ui != null:
			if host._inv_select_first_arg:
				host.inventory_bar_ui.wide_mode = true
				if host.inventory_bar_ui.wide_btn != null:
					host.inventory_bar_ui.wide_btn.text = "Slim"
				var inv_raw: String = host.sim.inventory_studio_json("all", "category")
				var inv_parsed: Variant = JSON.parse_string(inv_raw)
				if inv_parsed is Dictionary:
					var eq_arr: Array = inv_parsed.get("equipped", [])
					if eq_arr.size() > 0 and eq_arr[0] is Dictionary:
						host.inventory_bar_ui.selected_sid = int(eq_arr[0].get("sid", 0))
			host.inventory_bar_ui.open_panel()
		if host._open_craft_arg and host.crafting_studio_ui != null:
			host.crafting_studio_ui.open_panel()
		if (host._open_cult_arg or host._cult_tab_arg != "") and host.cultivation_studio_ui != null:
			host.cultivation_studio_ui.open_tab(host._cult_tab_arg if host._cult_tab_arg != "" else "qi")
		if host._demo_bt_arg != "" and host.cultivation_studio_ui != null:
			show_demo_breakthrough(host, host._demo_bt_arg)
		if action_arg == "open_proctor_dialogue" and host.dialogue_studio_ui != null:
			var ex_sid := 0
			for e in host.sim.entities():
				if e is Dictionary and str(e.get("role_badge", "")) == "examiner":
					ex_sid = int(e.get("id", 0))
					break
			host.dialogue_studio_ui.open_for_npc(ex_sid)
		elif host._open_dialogue_arg and host.dialogue_studio_ui != null:
			host.dialogue_studio_ui.open_for_npc(0)
	elif direct_to_game:
		var err: String = host.sim.configure(host.mods_dir, seed, biome, permadeath or bool(host.settings_ui.settings.default_permadeath), load_save, open_profile)
		if err != "":
			push_error("Could not start Xianlu (mods=%s): %s" % [host.mods_dir, err])
			host._show_title_screen()
			host.title_char_ui.set_startup_error("Startup error: %s" % err)
			return
		host._enter_playing()
		if host._demo_gear_overhaul_arg:
			host.sim.dev_sandbox_action("demo_gear_overhaul", "")
			host._refresh()
		if profile_tab_arg >= 0:
			host.sim.trigger_ui_action("profile_tab:%d" % profile_tab_arg)
			host._refresh()
		if action_arg != "":
			if action_arg == "sect_politics":
				host.sim.trigger_ui_action("sect")
				host.sim.activate_menu_item(0)
			elif action_arg == "aim_skill_1":
				host.sim.key_input(KEY_1, false)
			elif action_arg == "open_capital_gate_menu":
				var gp: Vector2i = host.sim.player_pos()
				var vp_sz: Vector2 = host.get_viewport().get_visible_rect().size
				host.sim.mouse_click(false, 640.0, 260.0, gp.x, gp.y - 2, vp_sz.x, vp_sz.y)
			else:
				host.sim.trigger_ui_action(action_arg)
			host._refresh()
		if host._open_inv_arg and host.inventory_bar_ui != null:
			if host._inv_select_first_arg:
				host.inventory_bar_ui.wide_mode = true
				if host.inventory_bar_ui.wide_btn != null:
					host.inventory_bar_ui.wide_btn.text = "Slim"
				var inv_raw: String = host.sim.inventory_studio_json("all", "category")
				var inv_parsed: Variant = JSON.parse_string(inv_raw)
				if inv_parsed is Dictionary:
					var eq_arr: Array = inv_parsed.get("equipped", [])
					if eq_arr.size() > 0 and eq_arr[0] is Dictionary:
						host.inventory_bar_ui.selected_sid = int(eq_arr[0].get("sid", 0))
			host.inventory_bar_ui.open_panel()
		if host._open_craft_arg and host.crafting_studio_ui != null:
			host.crafting_studio_ui.open_panel()
		if (host._open_cult_arg or host._cult_tab_arg != "") and host.cultivation_studio_ui != null:
			host.cultivation_studio_ui.open_tab(host._cult_tab_arg if host._cult_tab_arg != "" else "qi")
		if host._demo_bt_arg != "" and host.cultivation_studio_ui != null:
			show_demo_breakthrough(host, host._demo_bt_arg)
		if host._open_trade_arg and host.trade_studio_ui != null:
			host.trade_studio_ui.is_touch_mode = host.settings_ui.is_touch_hud_active()
			if host._trade_tab_arg == "auction":
				host.sim.trade_studio_action(0, "auction_open", "{}")
			host.trade_studio_ui.open_for_vendor(0, host._trade_tab_arg)
			if host._trade_demo_cart_arg:
				host.trade_studio_ui.seed_demo_cart()
		if host._open_dialogue_arg and host.dialogue_studio_ui != null:
			host.dialogue_studio_ui.open_for_npc(0)
			if action_arg == "demo_topic":
				host.dialogue_studio_ui._do_action("topic", "sect_ethos")
		if host._open_hub_arg != "" and host.studio_hub_ui != null:
			var hp: PackedStringArray = str(host._open_hub_arg).split(":", false, 1)
			host.studio_hub_ui.open_hub(hp[0], hp[1] if hp.size() > 1 else "")
		if host._dev_arena_arg and host.dev_sandbox_ui != null:
			host._enter_dev_arena_now(not (host._open_poi_arg or host._open_bulletin_arg or host._atlas_mode_arg >= 0))
		if host._open_poi_arg and host.poi_finder_ui != null:
			host.poi_finder_ui.open_panel()
		if host._open_bulletin_arg and host.bulletin_board_ui != null:
			host.bulletin_board_ui.open_panel()
		if host._atlas_demo_arg:
			host.sim.dev_sandbox_action("demo_atlas_rumors", "")
		if host._atlas_mode_arg >= 0 and host.status_ui != null and host.status_ui.atlas_comp_ctrl != null:
			host.status_ui.atlas_comp_ctrl.world_atlas_overlay_mode = host._atlas_mode_arg
			host.status_ui.atlas_comp_ctrl.world_atlas_zoom = host._atlas_zoom_arg
			host.sim.trigger_ui_action("world_atlas")
			host._refresh()
			if host._atlas_demo_arg:
				host.status_ui.atlas_comp_ctrl.select_demo_item(host._atlas_zoom_arg)
		if host._open_companions_arg and host.companion_studio_ui != null:
			host.sim.dev_sandbox_action("demo_spawn_party", "")
			var sel_csid := 0
			if host._select_companion_arg > 0:
				var cdata: Variant = JSON.parse_string(host.sim.companion_studio_json())
				if cdata is Dictionary:
					var carr: Array = cdata.get("party", [])
					if host._select_companion_arg < carr.size() and carr[host._select_companion_arg] is Dictionary:
						sel_csid = int(carr[host._select_companion_arg].get("sid", 0))
			host.companion_studio_ui.open_panel(sel_csid)
			host._refresh()
		if host._demo_diyu_arg:
			host.sim.dev_sandbox_action("demo_enter_diyu", "")
			host.drawn_biome = ""
			host.drawn_sim_revision = -1
			host._refresh()
		if host._demo_death_arg and host.death_continuity_ui != null:
			host.sim.dev_sandbox_action("demo_trigger_death", "")
			host.death_continuity_ui.refresh()
			host._refresh()
		if host._demo_pockets_arg and host.crime_justice_ui != null:
			host.sim.dev_sandbox_action("demo_crime_setup", "")
			var pois_raw: String = host.sim.poi_directory_json()
			var pdata: Variant = JSON.parse_string(pois_raw)
			var elder_sid := 0
			if pdata is Dictionary:
				for pe in pdata.get("entries", []):
					if pe is Dictionary and str(pe.get("label", "")).contains("Elder Mu"):
						elder_sid = int(pe.get("sid", 0))
						break
			if elder_sid > 0:
				host.crime_justice_ui.open_pocket_casing(elder_sid)
			host._refresh()
		if host._demo_arrest_arg and host.crime_justice_ui != null:
			host.sim.dev_sandbox_action("demo_crime_setup", "")
			host.sim.dev_sandbox_action("trigger_arrest_demo", "")
			host.crime_justice_ui.sync_from_hud()
			host._refresh()
		if host._open_profile_arg and host.character_profile_ui != null:
			host.character_profile_ui.open_self(host._profile_tab_arg if host._profile_tab_arg >= 0 else 0)
			host._refresh()
		if host._demo_profile_swap_arg and host.character_profile_ui != null:
			host.sim.dev_sandbox_action("demo_phase5_profiles", "")
			host.character_profile_ui.open_self(1)
			host.character_profile_ui.open_swap_drawer(0)
			host._refresh()
		if host._demo_3state_npc_arg and host.character_profile_ui != null:
			var d5_raw: String = host.sim.dev_sandbox_action("demo_phase5_profiles", "")
			var d5_res: Variant = JSON.parse_string(d5_raw)
			var masked_sid := 0
			if d5_res is Dictionary:
				var msg5 := str(d5_res.get("message", ""))
				var rx := RegEx.new()
				rx.compile("Masked=(\\d+)")
				var m := rx.search(msg5)
				if m != null:
					masked_sid = int(m.get_string(1))
			if masked_sid == 0:
				var pois_raw5: String = host.sim.poi_directory_json()
				var pd5: Variant = JSON.parse_string(pois_raw5)
				if pd5 is Dictionary:
					for pe in pd5.get("entries", []):
						if pe is Dictionary and (str(pe.get("label", "")).contains("Crimson-Iron") or str(pe.get("label", "")).contains("Shadow") or str(pe.get("label", "")).contains("Masked")):
							masked_sid = int(pe.get("sid", 0))
							break
			if masked_sid > 0:
				host.character_profile_ui.open_entity(masked_sid, 0)
			else:
				host.character_profile_ui.open_self(0)
			host._refresh()
		if host._open_mirror_arg and host.vanity_mirror_ui != null:
			host.sim.dev_sandbox_action("demo_phase5_profiles", "")
			host.vanity_mirror_ui.open_mirror()
			host._refresh()
		if host._demo_phase6_arg:
			host.sim.dev_sandbox_action("demo_phase6_jianghu", "")
			host._refresh()
		if host._open_jianghu_tab_arg != "" and host.jianghu_studios_ui != null:
			host.sim.dev_sandbox_action("demo_phase6_jianghu", "")
			host.jianghu_studios_ui.is_touch_mode = host.settings_ui.is_touch_hud_active()
			host.jianghu_studios_ui.open_tab(host._open_jianghu_tab_arg)
			host._refresh()
		if host._open_tianji_locked_arg and host.jianghu_studios_ui != null:
			host.jianghu_studios_ui.is_touch_mode = host.settings_ui.is_touch_hud_active()
			host.jianghu_studios_ui.open_tab("tianji")
			host._refresh()
		if host._open_phase8_tab_arg != "" and host.cultivation_studio_ui != null:
			host.sim.dev_sandbox_action("demo_phase8_ascension", "")
			host.cultivation_studio_ui.open_tab(host._open_phase8_tab_arg)
			host._refresh()
		if host._demo_phase7_arg:
			host.sim.dev_sandbox_action("demo_phase7_studios", "")
			host._refresh()
		if host._open_phase7_tab_arg != "" and host.world_sect_studios_ui != null:
			host.sim.dev_sandbox_action("demo_phase7_studios", "")
			host.world_sect_studios_ui.is_touch_mode = host.settings_ui.is_touch_hud_active()
			host.world_sect_studios_ui.open_tab(host._open_phase7_tab_arg)
			host._refresh()
		if host._open_heaven_tab_arg != "" and host.heaven_court_diyu_ui != null:
			host.sim.dev_sandbox_action("demo_phase9_heaven", "")
			host.heaven_court_diyu_ui.is_touch_mode = host.settings_ui.is_touch_hud_active()
			host.heaven_court_diyu_ui.open_tab(host._open_heaven_tab_arg)
			host._refresh()
		if host._demo_phase9b_sprites_arg:
			host.sim.dev_sandbox_action("demo_phase9b_sprites", "")
			host._refresh()
		if host._open_architect_arg and host.architect_palette_ui != null:
			host.sim.dev_sandbox_action("demo_phase7_studios", "")
			host.architect_palette_ui.open_panel()
			var p_ents: Array = host.sim.entities()
			for pe in p_ents:
				if bool(pe.get("is_player", false)):
					var hx := int(pe.get("x", 0)) + 1
					var hy := int(pe.get("y", 0))
					host.architect_palette_ui.set_hover_tile(hx, hy)
					host.map_renderer.architect_preview_tile = Vector2i(hx, hy)
					host.map_renderer.architect_preview_valid = host.architect_palette_ui.preview_valid
					break
			host._refresh()
		if host._demo_yao_king_arg:
			host.sim.dev_sandbox_action("demo_phase7_studios", "")
			host.sim.world_sect_studio_action("ecology", "spawn_yao_king", 0, "")
			host._refresh()
		if host._demo_whisper_dialogue_arg and host.dialogue_studio_ui != null:
			host.sim.dev_sandbox_action("demo_phase7_studios", "")
			var sp_sid := 0
			for en in host.sim.entities():
				if bool(en.get("is_creature", false)) and not bool(en.get("is_player", false)) and not bool(en.get("dead", false)):
					sp_sid = int(en.get("id", 0))
					break
			if sp_sid > 0:
				host.dialogue_studio_ui.open_for_npc(sp_sid)
				host.dialogue_studio_ui._do_action("topic", "whisper_0")
			host._refresh()
	else:
		host._show_title_screen()
		if screen_arg == "charcreate":
			host._open_char_create(false)
			if host._char_stage_arg == 4:
				host.title_char_ui.open_family_demo()
			elif host._char_stage_arg == 5:
				host.title_char_ui.open_weaver_preview(400)
			else:
				host.title_char_ui.set_wizard_stage(host._char_stage_arg - 1)
		elif screen_arg == "weaver":
			host._open_char_create(false)
			host.title_char_ui.open_weaver_preview(300)
		elif screen_arg == "weaver_towns":
			host._open_char_create(false)
			host.title_char_ui.open_weaver_towns_preview(400)
		elif screen_arg == "charfamily":
			host._open_char_create(false)
			host.title_char_ui.open_family_demo()
		elif screen_arg == "settings":
			host._open_settings()
		elif screen_arg == "controls" or screen_arg == "compendium":
			if compendium_tab_arg >= 0 or compendium_query_arg != "" or screen_arg == "compendium":
				host.status_ui.open_compendium(maxi(0, compendium_tab_arg), compendium_query_arg)
			else:
				host.status_ui.open_title_modal("controls")
		elif screen_arg == "tutorials":
			host._open_tutorial_academy(maxi(1, tut_chapter_arg))
		elif screen_arg == "saves":
			host._open_save_manager()
		elif screen_arg == "changelog" or screen_arg == "patchnotes":
			host.status_ui.open_title_modal("changelog")


static func show_demo_breakthrough(host, path_kind: String) -> void:
	if path_kind == "body":
		host.cultivation_studio_ui.show_scene_popup({
			"kind": "breakthrough",
			"icon": "body",
			"title": "Body Forged: 1. Sinew & Skin",
			"subtitle": "Ti Xiu Tier 1 · Marrow-Fire Survived",
			"flavor": "Bone snaps and reforms with thunderous crackle as molten vitality scours away mortal weakness.",
			"lines": [
				"Max HP: 24 -> 40 (+16)",
				"Melee Power: 2 -> 5 (+3)",
				"Defense / Armor: 0 -> 2 (+2)",
				"Marrow-Fire Trial: -9 HP survived (70% safe)",
			],
			"badges": ["Ti Xiu", "Body Tier 1"],
		})
	elif path_kind == "soul":
		host.cultivation_studio_ui.show_scene_popup({
			"kind": "breakthrough",
			"icon": "soul",
			"title": "Pure Soul Sovereign Tier 1/6",
			"subtitle": "Divine Sense Ascends",
			"flavor": "Your sea of consciousness stills like mirror-jade, expanding outward past flesh and stone.",
			"lines": [
				"Soul-Force: 30 -> 48 (+18)",
				"Orbiting Blades: 1 -> 2 Spirit-Blades",
				"Divine Sense: Tier 1/6",
				"Sanity Stabilized: 71 -> 82 (+11)",
			],
			"badges": ["Pure Soul", "Tier 1/6"],
		})
	else:
		host.cultivation_studio_ui.show_scene_popup({
			"kind": "breakthrough",
			"icon": "qi",
			"title": "Breakthrough: Body Tempering",
			"subtitle": "Heaven & Earth Qi Resonate",
			"flavor": "Old bottlenecks shatter like winter ice as spiritual qi pours through every opened meridian.",
			"lines": [
				"Max HP: 24 -> 32 (+8)",
				"Max Qi: 10 -> 25 (+15)",
				"Attack Power: 2 -> 4 (+2)",
				"Lifespan Ceiling: ~100 years",
			],
			"badges": ["Qi Path", "Body Tempering"],
		})


