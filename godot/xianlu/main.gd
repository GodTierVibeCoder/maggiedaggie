extends Node2D
## Xianlu's Godot coordinator.
## Connects `XianluSim` with modular theme, batched renderer, title/char-creation, HUD/modals, and synth SFX.
##
## CLI args after `--`: `--seed=<n>`, `--biome=<id>`, `--mods=<dir>`, `--screenshot=<png>`,
## `--screen=title|charcreate|settings|controls|tutorials|changelog|game`, `--skip-title`, `--permadeath`, `--load`,
## `--profile`, `--profile-tab=<n>`.

const UiThemeScript = preload("res://ui_theme.gd")
const InventoryBarScript = preload("res://inventory_bar_ui.gd")
const CraftingStudioScript = preload("res://crafting_studio_ui.gd")
const CultivationStudioScript = preload("res://cultivation_studio_ui.gd")
const TradeStudioScript = preload("res://trade_studio_ui.gd")
const DialogueStudioScript = preload("res://dialogue_studio_ui.gd")
const StudioHubScript = preload("res://studio_hub_ui.gd")
const REPEAT_DELAY := 0.24
const BASE_DIR_KEYCODES := [
	KEY_W, KEY_UP, KEY_KP_8,
	KEY_S, KEY_DOWN, KEY_KP_2,
	KEY_A, KEY_LEFT, KEY_KP_4,
	KEY_D, KEY_RIGHT, KEY_KP_6,
	KEY_Q, KEY_KP_7,
	KEY_E, KEY_KP_9,
	KEY_Z, KEY_KP_1,
	KEY_C, KEY_KP_3,
]
const VI_DIR_KEYCODES := [
	KEY_K, KEY_J, KEY_H, KEY_L,
	KEY_Y, KEY_U, KEY_B, KEY_N,
]

enum ScreenMode { TITLE, CHAR_CREATE, PLAYING }

var sim: XianluSim
var mods_dir := ""
var screen_mode: int = ScreenMode.TITLE

var theme
var map_renderer: Node2D
var settings_ui: Control
var title_char_ui: Control
var status_ui: Control
var inventory_bar_ui: Control
var crafting_studio_ui: Control
var cultivation_studio_ui: Control
var trade_studio_ui: Control
var dialogue_studio_ui: Control
var studio_hub_ui: Control
var sfx: Node
var ui_layer: CanvasLayer

var drawn_sim_revision := -1
var drawn_ui_revision := -1
var drawn_biome := ""
var _last_quickbar_raw := ""
var last_hover_tile := Vector2i(-999, -999)

var screenshot_path := ""
var frames := 0
var held_dir_key := -1
var hold_timer := 0.0
var repeat_timer := 0.0
var auto_step_timer := 0.0
var _expand_drawer_arg := false
var _settings_tab_arg := -1
var _dpad_scale_arg := 0
var _hotbar_scale_arg := 0
var _saves_dir_arg := ""
var _open_inv_arg := false
var _open_craft_arg := false
var _open_cult_arg := false
var _cult_tab_arg := ""
var _demo_bt_arg := ""
var _open_trade_arg := false
var _trade_tab_arg := "shop"
var _trade_demo_cart_arg := false
var _open_dialogue_arg := false
var _open_hub_arg := ""
var _char_stage_arg := 1

var held_dpad_cmd := ""
var dpad_hold_timer := 0.0
var dpad_repeat_timer := 0.0

var touch_points := {}
var _touch_start_pos := Vector2.ZERO
var _touch_start_ms := 0
var _touch_panning := false
var _touch_pinching := false
var _pinch_prev_dist := 0.0
var _pinch_max_delta := 0.0
var _long_press_fired := false
var _last_touch_ms := -1000
var _suppress_map_tap_until_ms := 0


func _ready() -> void:
	texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	get_tree().root.gui_embed_subwindows = true
	var seed := int(Time.get_unix_time_from_system())
	var biome := ""
	var permadeath := false
	var load_save := false
	var open_profile := false
	var profile_tab_arg := -1
	var skip_title := false
	var screen_arg := ""
	var action_arg := ""
	var tut_chapter_arg := 0
	var compendium_tab_arg := -1
	var compendium_query_arg := ""
	var touch_hud_arg := false
	var ui_scale_arg := 0
	var win_size_arg := ""
	_settings_tab_arg = -1
	_dpad_scale_arg = 0
	_hotbar_scale_arg = 0
	_saves_dir_arg = ""

	var args := OS.get_cmdline_user_args()
	var idx := 0
	while idx < args.size():
		var arg: String = args[idx]
		if arg.begins_with("--seed="):
			seed = int(arg.trim_prefix("--seed="))
		elif arg == "--seed" and idx + 1 < args.size():
			idx += 1
			seed = int(args[idx])
		elif arg.begins_with("--biome="):
			biome = arg.trim_prefix("--biome=")
		elif arg == "--biome" and idx + 1 < args.size():
			idx += 1
			biome = args[idx]
		elif arg.begins_with("--mods="):
			mods_dir = arg.trim_prefix("--mods=")
		elif arg == "--mods" and idx + 1 < args.size():
			idx += 1
			mods_dir = args[idx]
		elif arg.begins_with("--screenshot="):
			screenshot_path = arg.trim_prefix("--screenshot=")
		elif arg == "--screenshot" and idx + 1 < args.size():
			idx += 1
			screenshot_path = args[idx]
		elif arg.begins_with("--screen="):
			screen_arg = arg.trim_prefix("--screen=")
		elif arg == "--screen" and idx + 1 < args.size():
			idx += 1
			screen_arg = args[idx]
		elif arg.begins_with("--action="):
			action_arg = arg.trim_prefix("--action=")
		elif arg == "--skip-title":
			skip_title = true
		elif arg == "--permadeath":
			permadeath = true
		elif arg == "--load":
			load_save = true
		elif arg == "--profile":
			open_profile = true
		elif arg == "--atlas":
			action_arg = "world_atlas"
		elif arg.begins_with("--profile-tab="):
			profile_tab_arg = int(arg.trim_prefix("--profile-tab="))
		elif arg == "--profile-tab" and idx + 1 < args.size():
			idx += 1
			profile_tab_arg = int(args[idx])
		elif arg.begins_with("--tutorial-chapter="):
			tut_chapter_arg = clampi(int(arg.trim_prefix("--tutorial-chapter=")), 1, 12)
		elif arg.begins_with("--char-stage="):
			_char_stage_arg = clampi(int(arg.trim_prefix("--char-stage=")), 1, 5)
		elif arg == "--tutorial-chapter" and idx + 1 < args.size():
			idx += 1
			tut_chapter_arg = clampi(int(args[idx]), 1, 12)
		elif arg.begins_with("--compendium-tab="):
			compendium_tab_arg = clampi(int(arg.trim_prefix("--compendium-tab=")), 0, 6)
		elif arg == "--compendium-tab" and idx + 1 < args.size():
			idx += 1
			compendium_tab_arg = clampi(int(args[idx]), 0, 6)
		elif arg.begins_with("--compendium-query="):
			compendium_query_arg = arg.trim_prefix("--compendium-query=")
		elif arg == "--touch-hud":
			touch_hud_arg = true
		elif arg == "--expand-drawer":
			_expand_drawer_arg = true
		elif arg == "--open-inv":
			_open_inv_arg = true
		elif arg == "--open-craft":
			_open_craft_arg = true
		elif arg == "--open-cult":
			_open_cult_arg = true
		elif arg.begins_with("--cult-tab="):
			_cult_tab_arg = arg.trim_prefix("--cult-tab=")
		elif arg.begins_with("--demo-breakthrough="):
			_demo_bt_arg = arg.trim_prefix("--demo-breakthrough=")
		elif arg == "--open-trade":
			_open_trade_arg = true
		elif arg.begins_with("--trade-tab="):
			_trade_tab_arg = arg.trim_prefix("--trade-tab=")
		elif arg == "--trade-demo-cart":
			_trade_demo_cart_arg = true
		elif arg == "--open-dialogue":
			_open_dialogue_arg = true
		elif arg.begins_with("--open-hub="):
			_open_hub_arg = arg.trim_prefix("--open-hub=")
		elif arg.begins_with("--ui-scale="):
			ui_scale_arg = clampi(int(arg.trim_prefix("--ui-scale=")), 100, 200)
		elif arg.begins_with("--dpad-scale="):
			_dpad_scale_arg = clampi(int(arg.trim_prefix("--dpad-scale=")), 60, 160)
		elif arg.begins_with("--hotbar-scale="):
			_hotbar_scale_arg = clampi(int(arg.trim_prefix("--hotbar-scale=")), 70, 160)
		elif arg.begins_with("--saves-dir="):
			_saves_dir_arg = arg.trim_prefix("--saves-dir=")
		elif arg.begins_with("--settings-tab="):
			_settings_tab_arg = clampi(int(arg.trim_prefix("--settings-tab=")), 0, 4)
		elif arg.begins_with("--window-size="):
			win_size_arg = arg.trim_prefix("--window-size=")
		idx += 1

	if win_size_arg.contains("x"):
		var wh := win_size_arg.split("x")
		if wh.size() == 2:
			var ww := clampi(int(wh[0]), 480, 3840)
			var hh := clampi(int(wh[1]), 320, 2160)
			DisplayServer.window_set_size(Vector2i(ww, hh))

	if mods_dir == "":
		var res_root := ProjectSettings.globalize_path("res://")
		var packaged_mods := res_root.path_join("mods").simplify_path()
		var exe_mods := OS.get_executable_path().get_base_dir().path_join("mods").simplify_path()
		var dev_mods := res_root.path_join("../../mods").simplify_path()
		if DirAccess.dir_exists_absolute(packaged_mods.path_join("core")):
			mods_dir = packaged_mods
		elif DirAccess.dir_exists_absolute(exe_mods.path_join("core")):
			mods_dir = exe_mods
		elif DirAccess.dir_exists_absolute(dev_mods.path_join("core")):
			mods_dir = dev_mods
		else:
			DirAccess.make_dir_recursive_absolute(ProjectSettings.globalize_path("user://mods"))
			mods_dir = ProjectSettings.globalize_path("user://mods")

	if OS.has_feature("android"):
		_sync_android_external_mods(mods_dir)

	theme = UiThemeScript.new()
	settings_ui = $UiLayer/SettingsModal
	settings_ui.load_from_disk()
	if touch_hud_arg:
		settings_ui.force_touch_hud = true
	if ui_scale_arg >= 100:
		settings_ui.override_ui_scale_pct = ui_scale_arg
	if _dpad_scale_arg >= 60:
		settings_ui.settings.dpad_scale_pct = _dpad_scale_arg
	if _hotbar_scale_arg >= 70:
		settings_ui.settings.hotbar_scale_pct = _hotbar_scale_arg
	theme.font_scale_idx = clampi(int(settings_ui.settings.font_scale), 0, 3)

	_build_scene_modules()
	get_viewport().size_changed.connect(_on_viewport_resized)
	if win_size_arg == "" and int(settings_ui.settings.get("window_mode", 0)) != 0:
		_apply_window_mode_explicit(int(settings_ui.settings.get("window_mode", 0)))
	else:
		_sync_window_mode_from_os()
	_apply_settings(false, true)

	sim = XianluSim.new()
	sim.set_vi_keys(bool(settings_ui.settings.get("vi_keys", false)))
	var saves_root := _saves_dir_arg.strip_edges()
	if saves_root == "":
		saves_root = ProjectSettings.globalize_path("user://saves")
	DirAccess.make_dir_recursive_absolute(saves_root)
	if _saves_dir_arg.strip_edges() == "":
		_migrate_legacy_portable_saves(saves_root)
	sim.set_save_path(saves_root.path_join("quicksave.json"))
	map_renderer.sim = sim
	title_char_ui.sim = sim
	title_char_ui.mods_dir = mods_dir
	status_ui.sim = sim
	if inventory_bar_ui != null:
		inventory_bar_ui.sim = sim
	if crafting_studio_ui != null:
		crafting_studio_ui.sim = sim
	if cultivation_studio_ui != null:
		cultivation_studio_ui.sim = sim
	if trade_studio_ui != null:
		trade_studio_ui.sim = sim
	if dialogue_studio_ui != null:
		dialogue_studio_ui.sim = sim
	if studio_hub_ui != null:
		studio_hub_ui.sim = sim

	var preload_err := sim.preload_mods(mods_dir)
	if preload_err != "":
		push_error("Could not load Xianlu mods (%s): %s" % [mods_dir, preload_err])
		_show_title_screen()
		title_char_ui.set_startup_error("Startup error: %s" % preload_err)
		return

	settings_ui.set_mod_callbacks(
		_import_mod_file,
		_paste_mod_toml,
		_reload_user_mods,
		"%s\nMods folder: %s" % [sim.list_user_mods_summary(mods_dir), mods_dir]
	)
	sim.set_touch_options(settings_ui.is_touch_hud_active(), settings_ui.effective_touch_tap_mode())
	sim.set_explore_stop_prefs(bool(settings_ui.settings.get("stop_explore_harvest", false)), bool(settings_ui.settings.get("stop_explore_npc", false)))
	if bool(settings_ui.settings.get("remember_window_positions", true)):
		var saved_wo: Variant = settings_ui.settings.get("window_offsets", {})
		if saved_wo is Dictionary and not saved_wo.is_empty():
			status_ui.set_all_window_offsets(saved_wo)
			var vp_init := get_viewport_rect().size
			for rk in ["crafting", "menu", "popup", "inventory"]:
				if saved_wo.has(rk) and saved_wo[rk] is Array and saved_wo[rk].size() >= 2:
					sim.set_window_position(rk, float(saved_wo[rk][0]), float(saved_wo[rk][1]), vp_init.x, vp_init.y)
			if saved_wo.has("settings") and saved_wo["settings"] is Array and saved_wo["settings"].size() >= 2:
				settings_ui._drag_offset = Vector2(float(saved_wo["settings"][0]), float(saved_wo["settings"][1]))
				settings_ui.apply_layout(vp_init)
	_on_viewport_resized()

	title_char_ui.populate_options()
	title_char_ui.char_world_seed = maxi(1, abs(seed))

	var direct_to_game := load_save or open_profile or biome != "" or skip_title or screen_arg == "game" or (screenshot_path != "" and screen_arg == "")
	if tut_chapter_arg >= 1 and screen_arg != "tutorials":
		var err := sim.start_custom_game(mods_dir, {
			"seed": maxi(1, abs(seed)),
			"unbound_sandbox": true,
			"continent_size": "compact",
			"history_years": 150,
			"tutorial_chapter": tut_chapter_arg,
			"tutorial_safe_practice": bool(settings_ui.settings.get("tutorial_safe_practice", true)),
		})
		if err != "":
			push_error("Could not start Tutorial Ch.%d: %s" % [tut_chapter_arg, err])
			_show_title_screen()
			title_char_ui.set_startup_error("Startup error: %s" % err)
			return
		_enter_playing()
		if action_arg != "":
			if action_arg == "sect_politics":
				sim.trigger_ui_action("sect")
				sim.activate_menu_item(0)
			elif action_arg == "aim_skill_1":
				sim.key_input(KEY_1, false)
			elif action_arg == "open_capital_gate_menu":
				var gp := sim.player_pos()
				var vp_sz := get_viewport().get_visible_rect().size
				sim.mouse_click(false, 640.0, 260.0, gp.x, gp.y - 2, vp_sz.x, vp_sz.y)
			else:
				sim.trigger_ui_action(action_arg)
			_refresh()
		if _open_inv_arg and inventory_bar_ui != null:
			inventory_bar_ui.open_panel()
		if _open_craft_arg and crafting_studio_ui != null:
			crafting_studio_ui.open_panel()
		if (_open_cult_arg or _cult_tab_arg != "") and cultivation_studio_ui != null:
			cultivation_studio_ui.open_tab(_cult_tab_arg if _cult_tab_arg != "" else "qi")
		if _demo_bt_arg != "" and cultivation_studio_ui != null:
			_show_demo_breakthrough(_demo_bt_arg)
		if action_arg == "open_proctor_dialogue" and dialogue_studio_ui != null:
			var ex_sid := 0
			for e in sim.entities():
				if e is Dictionary and str(e.get("role_badge", "")) == "examiner":
					ex_sid = int(e.get("id", 0))
					break
			dialogue_studio_ui.open_for_npc(ex_sid)
		elif _open_dialogue_arg and dialogue_studio_ui != null:
			dialogue_studio_ui.open_for_npc(0)
	elif direct_to_game:
		var err := sim.configure(mods_dir, seed, biome, permadeath or bool(settings_ui.settings.default_permadeath), load_save, open_profile)
		if err != "":
			push_error("Could not start Xianlu (mods=%s): %s" % [mods_dir, err])
			_show_title_screen()
			title_char_ui.set_startup_error("Startup error: %s" % err)
			return
		_enter_playing()
		if profile_tab_arg >= 0:
			sim.trigger_ui_action("profile_tab:%d" % profile_tab_arg)
			_refresh()
		if action_arg != "":
			if action_arg == "sect_politics":
				sim.trigger_ui_action("sect")
				sim.activate_menu_item(0)
			elif action_arg == "aim_skill_1":
				sim.key_input(KEY_1, false)
			elif action_arg == "open_capital_gate_menu":
				var gp := sim.player_pos()
				var vp_sz := get_viewport().get_visible_rect().size
				sim.mouse_click(false, 640.0, 260.0, gp.x, gp.y - 2, vp_sz.x, vp_sz.y)
			else:
				sim.trigger_ui_action(action_arg)
			_refresh()
		if _open_inv_arg and inventory_bar_ui != null:
			inventory_bar_ui.open_panel()
		if _open_craft_arg and crafting_studio_ui != null:
			crafting_studio_ui.open_panel()
		if (_open_cult_arg or _cult_tab_arg != "") and cultivation_studio_ui != null:
			cultivation_studio_ui.open_tab(_cult_tab_arg if _cult_tab_arg != "" else "qi")
		if _demo_bt_arg != "" and cultivation_studio_ui != null:
			_show_demo_breakthrough(_demo_bt_arg)
		if _open_trade_arg and trade_studio_ui != null:
			trade_studio_ui.is_touch_mode = settings_ui.is_touch_hud_active()
			if _trade_tab_arg == "auction":
				sim.trade_studio_action(0, "auction_open", "{}")
			trade_studio_ui.open_for_vendor(0, _trade_tab_arg)
			if _trade_demo_cart_arg:
				trade_studio_ui.seed_demo_cart()
		if _open_dialogue_arg and dialogue_studio_ui != null:
			dialogue_studio_ui.open_for_npc(0)
			if action_arg == "demo_topic":
				dialogue_studio_ui._do_action("topic", "sect_ethos")
		if _open_hub_arg != "" and studio_hub_ui != null:
			var hp := _open_hub_arg.split(":", false, 1)
			studio_hub_ui.open_hub(hp[0], hp[1] if hp.size() > 1 else "")
	else:
		_show_title_screen()
		if screen_arg == "charcreate":
			_open_char_create(false)
			if _char_stage_arg == 4:
				title_char_ui.open_family_demo()
			elif _char_stage_arg == 5:
				title_char_ui.open_weaver_preview(400)
			else:
				title_char_ui.set_wizard_stage(_char_stage_arg - 1)
		elif screen_arg == "weaver":
			_open_char_create(false)
			title_char_ui.open_weaver_preview(300)
		elif screen_arg == "weaver_towns":
			_open_char_create(false)
			title_char_ui.open_weaver_towns_preview(400)
		elif screen_arg == "charfamily":
			_open_char_create(false)
			title_char_ui.open_family_demo()
		elif screen_arg == "settings":
			_open_settings()
		elif screen_arg == "controls" or screen_arg == "compendium":
			if compendium_tab_arg >= 0 or compendium_query_arg != "" or screen_arg == "compendium":
				status_ui.open_compendium(maxi(0, compendium_tab_arg), compendium_query_arg)
			else:
				status_ui.open_title_modal("controls")
		elif screen_arg == "tutorials":
			_open_tutorial_academy(maxi(1, tut_chapter_arg))
		elif screen_arg == "saves":
			_open_save_manager()
		elif screen_arg == "changelog" or screen_arg == "patchnotes":
			status_ui.open_title_modal("changelog")


func _build_scene_modules() -> void:
	sfx = $Sfx
	map_renderer = $MapViewport
	map_renderer.setup(theme)
	ui_layer = $UiLayer
	status_ui = $UiLayer/HudModalLayer
	status_ui.build(ui_layer, theme, {
		"toolbar_action": _on_toolbar_action,
		"refresh_now": _refresh,
		"suppress_map_tap": func(ms: int) -> void:
			_suppress_map_tap_until_ms = maxi(_suppress_map_tap_until_ms, Time.get_ticks_msec() + ms),
		"return_to_title": _show_title_screen,
		"close_modal": func() -> void: status_ui.close_modal(screen_mode == ScreenMode.PLAYING),
		"mark_tutorial_completed": func(ch: int) -> void: settings_ui.mark_tutorial_completed(ch),
		"open_tutorials": _open_tutorial_academy,
		"load_save_slot": _load_save_slot,
		"import_save_clip": _import_save_backup,
		"refresh_title_if_idle": _refresh_title_if_idle,
		"adjust_hotbar_scale": _adjust_hotbar_scale,
		"dpad_hold_start": _on_dpad_hold_start,
		"dpad_hold_end": _on_dpad_hold_end,
		"center_camera": func() -> void:
			map_renderer.reset_camera_pan()
			status_ui.set_camera_panned(false),
		"save_window_offsets": func(offsets: Dictionary) -> void:
			if not bool(settings_ui.settings.get("remember_window_positions", true)):
				return
			var merged: Dictionary = settings_ui.settings.get("window_offsets", {}).duplicate()
			for k in offsets:
				merged[k] = offsets[k]
			settings_ui.settings["window_offsets"] = merged
			settings_ui.save_to_disk(),
		"save_rust_window_pos": func(wkind: String, wx: float, wy: float) -> void:
			if not bool(settings_ui.settings.get("remember_window_positions", true)):
				return
			var merged: Dictionary = settings_ui.settings.get("window_offsets", {}).duplicate()
			merged[wkind] = [wx, wy]
			settings_ui.settings["window_offsets"] = merged
			settings_ui.save_to_disk(),
	})

	title_char_ui = $UiLayer/TitleCharScreen
	inventory_bar_ui = InventoryBarScript.new()
	ui_layer.add_child(inventory_bar_ui)
	inventory_bar_ui.setup(theme, sim)
	inventory_bar_ui.action_performed.connect(func(_r: Dictionary) -> void: _refresh())
	inventory_bar_ui.open_item_context_requested.connect(func() -> void: _refresh())

	crafting_studio_ui = CraftingStudioScript.new()
	ui_layer.add_child(crafting_studio_ui)
	crafting_studio_ui.setup(theme, sim)
	crafting_studio_ui.action_performed.connect(func(_r: Dictionary) -> void: _refresh())

	cultivation_studio_ui = CultivationStudioScript.new()
	ui_layer.add_child(cultivation_studio_ui)
	cultivation_studio_ui.setup(theme, sim)
	cultivation_studio_ui.action_performed.connect(func(_r: Dictionary) -> void: _refresh())
	cultivation_studio_ui.custom_arts_requested.connect(func() -> void: _refresh())

	trade_studio_ui = TradeStudioScript.new()
	ui_layer.add_child(trade_studio_ui)
	trade_studio_ui.setup(theme, sim)
	trade_studio_ui.action_performed.connect(func(_r: Dictionary) -> void: _refresh())

	dialogue_studio_ui = DialogueStudioScript.new()
	ui_layer.add_child(dialogue_studio_ui)
	dialogue_studio_ui.setup(theme, sim)
	dialogue_studio_ui.action_performed.connect(func(_r: Dictionary) -> void: _refresh())
	dialogue_studio_ui.trade_requested.connect(func(vsid: int, tab: String) -> void:
		if trade_studio_ui != null:
			trade_studio_ui.is_touch_mode = settings_ui.is_touch_hud_active()
			trade_studio_ui.open_for_vendor(vsid, tab)
	)
	dialogue_studio_ui.hub_requested.connect(func(hid: String, tid: String) -> void:
		if studio_hub_ui != null:
			studio_hub_ui.open_hub(hid, tid)
	)

	studio_hub_ui = StudioHubScript.new()
	ui_layer.add_child(studio_hub_ui)
	studio_hub_ui.setup(theme, sim)
	studio_hub_ui.action_performed.connect(func(_r: Dictionary) -> void: _refresh())
	studio_hub_ui.godot_action_requested.connect(func(act: String) -> void:
		match act:
			"world_atlas": _on_toolbar_action("world_atlas")
			"crafting_open": _on_toolbar_action("crafting_open")
			"open_save_manager": _open_save_manager()
			"open_settings": _open_settings()
			"open_controls": _on_toolbar_action("controls")
			"open_tutorials": _open_tutorial_academy(1)
			"return_title": _show_title_screen()
	)
	title_char_ui.build(ui_layer, theme, {
		"open_char_create": _open_char_create,
		"open_save_manager": _open_save_manager,
		"open_title_modal": func(k: String) -> void: status_ui.open_title_modal(k),
		"open_compendium": func(cat: int) -> void: status_ui.open_compendium(cat, ""),
		"open_settings": _open_settings,
		"enter_playing": _enter_playing,
		"show_title": _show_title_screen,
		"default_permadeath": func() -> bool: return bool(settings_ui.settings.default_permadeath),
		"is_tutorial_completed": func(ch: int) -> bool: return settings_ui.is_tutorial_completed(ch),
		"is_touch_active": func() -> bool: return settings_ui.is_touch_hud_active(),
		"get_safe_practice": func() -> bool: return bool(settings_ui.settings.get("tutorial_safe_practice", true)),
		"set_safe_practice": func(on: bool) -> void:
			settings_ui.settings["tutorial_safe_practice"] = on
			settings_ui.save_to_disk(),
		"quit": func() -> void: get_tree().quit(),
	})

	settings_ui.build(ui_layer, theme, map_renderer.ZOOM_STEPS, func(update_zoom: bool) -> void:
		_apply_settings(true, update_zoom)
	)
	settings_ui.set_window_mode_callback(_apply_window_mode_explicit)
	settings_ui.set_save_callbacks(_open_save_manager, _export_save_backup, _import_save_backup)
	settings_ui.set_window_reset_callback(func() -> void:
		if status_ui != null:
			status_ui.reset_all_window_positions()
	)
	ui_layer.move_child(status_ui, 1)
	ui_layer.move_child(settings_ui, -1)


func _is_desktop_windowed_platform() -> bool:
	return screenshot_path == "" and not OS.has_feature("android") and not OS.has_feature("ios")


func _apply_window_mode_explicit(mode_idx: int) -> void:
	if not _is_desktop_windowed_platform():
		return
	var mode := DisplayServer.WINDOW_MODE_WINDOWED
	match mode_idx:
		1: mode = DisplayServer.WINDOW_MODE_MAXIMIZED
		2: mode = DisplayServer.WINDOW_MODE_FULLSCREEN
	var cur := DisplayServer.window_get_mode()
	if mode_idx == 2 and (cur == DisplayServer.WINDOW_MODE_FULLSCREEN or cur == DisplayServer.WINDOW_MODE_EXCLUSIVE_FULLSCREEN):
		return
	if cur != mode:
		DisplayServer.window_set_mode(mode)


func _sync_window_mode_from_os() -> void:
	if not _is_desktop_windowed_platform() or settings_ui == null:
		return
	var cur := DisplayServer.window_get_mode()
	if cur == DisplayServer.WINDOW_MODE_MINIMIZED:
		return
	var mapped := 0
	if cur == DisplayServer.WINDOW_MODE_FULLSCREEN or cur == DisplayServer.WINDOW_MODE_EXCLUSIVE_FULLSCREEN:
		mapped = 2
	elif cur == DisplayServer.WINDOW_MODE_MAXIMIZED:
		mapped = 1
	if int(settings_ui.settings.get("window_mode", 0)) != mapped:
		settings_ui.settings["window_mode"] = mapped
		settings_ui.save_to_disk()
		settings_ui.sync_controls()


func _on_viewport_resized() -> void:
	_sync_window_mode_from_os()
	var vp := get_viewport().get_visible_rect().size
	if settings_ui != null:
		settings_ui.apply_layout(vp)
	if title_char_ui != null:
		title_char_ui.apply_layout(vp)
	if status_ui != null:
		status_ui.apply_layout(vp)
	if inventory_bar_ui != null and inventory_bar_ui.visible:
		inventory_bar_ui.apply_layout()
	if crafting_studio_ui != null and crafting_studio_ui.visible:
		crafting_studio_ui.apply_layout()
	if cultivation_studio_ui != null:
		cultivation_studio_ui.apply_layout()
	if trade_studio_ui != null:
		trade_studio_ui.is_touch_mode = settings_ui.is_touch_hud_active()
		if trade_studio_ui.visible:
			trade_studio_ui.apply_layout()
			trade_studio_ui.refresh()
	if dialogue_studio_ui != null and dialogue_studio_ui.visible:
		dialogue_studio_ui.apply_layout()
	if studio_hub_ui != null and studio_hub_ui.visible:
		studio_hub_ui.apply_layout()


func _apply_settings(reapply_visuals: bool, update_zoom: bool) -> void:
	var s: Dictionary = settings_ui.settings

	var scale_pct: int = settings_ui.effective_ui_scale_pct()
	get_tree().root.content_scale_factor = float(scale_pct) / 100.0

	var touch_on: bool = settings_ui.is_touch_hud_active()
	var hide_keys: bool = settings_ui.effective_hide_keybinds()
	var collapsed_pref: bool = settings_ui.effective_toolbar_collapsed()

	settings_ui.sync_controls()
	theme.font_scale_idx = clampi(int(s.font_scale), 0, 3)
	theme.hide_keybind_labels = hide_keys
	if sfx != null:
		sfx.set_volume_level(int(s.sfx_volume), screenshot_path != "")
	map_renderer.show_health_bars = bool(s.get("show_health_bars", true))
	map_renderer.show_tile_grid = bool(s.get("show_tile_grid", false))
	map_renderer.show_combat_flash = bool(s.get("combat_flash_vfx", true))
	map_renderer.npc_role_label_mode = clampi(int(s.get("npc_role_labels", 1)), 0, 2)
	if update_zoom:
		map_renderer.set_zoom_index(int(s.get("default_zoom_idx", 2)), true)
	if status_ui != null:
		status_ui.touch_tap_mode = int(s.get("touch_tap_mode", 1))
		status_ui.configure_mobile_ui(touch_on, hide_keys, collapsed_pref, bool(s.get("show_toolbar", true)), _expand_drawer_arg)
		status_ui.configure_hud_prefs(
			settings_ui.effective_dpad_scale(),
			float(clampi(int(s.get("dpad_opacity_pct", 90)), 35, 100)) / 100.0,
			clampi(int(s.get("dpad_side", 0)), 0, 1),
			float(clampi(int(s.get("hud_opacity_pct", 92)), 60, 100)) / 100.0,
			bool(s.get("show_minimap", true)),
			clampi(int(s.get("log_height_mode", 1)), 0, 3),
			settings_ui.effective_hotbar_scale(),
			settings_ui.effective_context_pill_scale()
		)
		_expand_drawer_arg = false
		if not bool(s.get("show_hover_tooltip", true)):
			status_ui.set_hover_text("")
	if sim != null:
		sim.set_vi_keys(bool(s.get("vi_keys", false)))
		sim.set_touch_options(touch_on, settings_ui.effective_touch_tap_mode())
		sim.set_explore_stop_prefs(bool(s.get("stop_explore_harvest", false)), bool(s.get("stop_explore_npc", false)))

	_on_viewport_resized()

	if reapply_visuals:
		drawn_ui_revision = -1
		map_renderer.redraw_overlay()
		_retheme_static_panels()


func _retheme_static_panels() -> void:
	if theme.palette.is_empty():
		return
	var bg_col: Color = theme.role("ui_background")
	var panel_col: Color = theme.role("ui_panel")
	var hi_col: Color = theme.role("ui_highlight")
	var text_col: Color = theme.role("ui_text")
	var dim_col: Color = theme.role("ui_text_dim")
	status_ui.retheme(bg_col, panel_col, hi_col, text_col, dim_col)
	title_char_ui.retheme(bg_col, panel_col, hi_col, text_col, dim_col)
	settings_ui.retheme(theme, bg_col, panel_col, hi_col, text_col, dim_col)


func _show_title_screen() -> void:
	screen_mode = ScreenMode.TITLE
	status_ui.title_modal_kind = ""
	held_dir_key = -1
	map_renderer.set_playing(false)
	status_ui.set_gameplay_visible(false)
	settings_ui.panel.visible = false
	status_ui.modal_panel.visible = false
	if status_ui.compendium_panel != null:
		status_ui.compendium_panel.visible = false
	if status_ui.save_mgr_panel != null:
		status_ui.save_mgr_panel.visible = false
	if inventory_bar_ui != null:
		inventory_bar_ui.visible = false
	if crafting_studio_ui != null:
		crafting_studio_ui.visible = false
	if cultivation_studio_ui != null:
		cultivation_studio_ui.visible = false
	if trade_studio_ui != null:
		trade_studio_ui.visible = false
	if dialogue_studio_ui != null:
		dialogue_studio_ui.visible = false
	if studio_hub_ui != null:
		studio_hub_ui.visible = false
	var info: Dictionary = title_char_ui.show_title()
	if info.has("palette"):
		theme.palette = info.palette
		theme.roles = info.roles
		map_renderer.set_palette(theme.palette)
	RenderingServer.set_default_clear_color(theme.role("ui_background"))
	_retheme_static_panels()


func _open_char_create(sect_mode: bool) -> void:
	screen_mode = ScreenMode.CHAR_CREATE
	settings_ui.panel.visible = false
	status_ui.modal_panel.visible = false
	if status_ui.compendium_panel != null:
		status_ui.compendium_panel.visible = false
	if status_ui.save_mgr_panel != null:
		status_ui.save_mgr_panel.visible = false
	if inventory_bar_ui != null:
		inventory_bar_ui.visible = false
	if crafting_studio_ui != null:
		crafting_studio_ui.visible = false
	if cultivation_studio_ui != null:
		cultivation_studio_ui.visible = false
	title_char_ui.open_char_create(sect_mode, bool(settings_ui.settings.default_permadeath))
	_retheme_static_panels()


func _open_tutorial_academy(ch := 1) -> void:
	_show_title_screen()
	title_char_ui.open_tutorial_academy(ch)
	_retheme_static_panels()


func _open_settings() -> void:
	_sync_window_mode_from_os()
	settings_ui.sync_controls()
	settings_ui.apply_layout(get_viewport().get_visible_rect().size)
	if _settings_tab_arg >= 0:
		settings_ui.set_tab(_settings_tab_arg)
	settings_ui.panel.visible = true
	settings_ui.panel.move_to_front()


func _enter_playing() -> void:
	screen_mode = ScreenMode.PLAYING
	title_char_ui.hide_all()
	settings_ui.panel.visible = false
	status_ui.modal_panel.visible = false
	if status_ui.save_mgr_panel != null:
		status_ui.save_mgr_panel.visible = false
	if inventory_bar_ui != null:
		inventory_bar_ui.visible = false
	if crafting_studio_ui != null:
		crafting_studio_ui.visible = false
	if cultivation_studio_ui != null:
		cultivation_studio_ui.visible = false
	if trade_studio_ui != null:
		trade_studio_ui.visible = false
	if dialogue_studio_ui != null:
		dialogue_studio_ui.visible = false
	if studio_hub_ui != null:
		studio_hub_ui.visible = false
	status_ui.title_modal_kind = ""
	map_renderer.set_playing(true)
	status_ui.set_gameplay_visible(true)
	drawn_sim_revision = -1
	drawn_ui_revision = -1
	drawn_biome = ""
	_last_quickbar_raw = ""
	last_hover_tile = Vector2i(-999, -999)
	status_ui.set_hover_text("")
	map_renderer.set_zoom_index(int(settings_ui.settings.default_zoom_idx), false)
	_refresh()


func _export_save_backup() -> String:
	if sim == null:
		return "Simulation not ready."
	var json_text: String = sim.export_save_json(mods_dir)
	if json_text == "":
		return "No live run or quicksave to export yet."
	DisplayServer.clipboard_set(json_text)
	DirAccess.make_dir_recursive_absolute(ProjectSettings.globalize_path("user://saves"))
	var f := FileAccess.open("user://saves/xianlu_backup.json", FileAccess.WRITE)
	if f != null:
		f.store_string(json_text)
		f.close()
	return "Copied save JSON to clipboard & wrote user://saves/xianlu_backup.json."


func _import_save_backup() -> String:
	if sim == null:
		return "Simulation not ready."
	var clip := DisplayServer.clipboard_get().strip_edges()
	if clip == "":
		return "Clipboard is empty — copy a Xianlu save JSON first."
	var res: Dictionary = sim.import_save_json(mods_dir, clip)
	var ok := bool(res.get("ok", false))
	var msg := str(res.get("message", "Import failed."))
	if ok:
		if screen_mode == ScreenMode.PLAYING:
			_refresh()
		else:
			title_char_ui.show_title()
	return msg


func _sync_android_external_mods(target_mods_dir: String) -> void:
	var readme := "Xianlu External Mods Guide (.toml)\nPlace folders like <mod_id>/mod.toml + items.toml here, or use Settings -> Import .toml File / Paste Mod TOML inside Xianlu!\n\nExample mod.toml:\nid = \"my_mod\"\nname = \"My Custom Mod\"\nversion = \"0.1.0\"\nauthor = \"Cultivator\"\ndependencies = [\"core\"]\n"
	DirAccess.make_dir_recursive_absolute(target_mods_dir)
	var rf := FileAccess.open(target_mods_dir.path_join("README_MODS.txt"), FileAccess.WRITE)
	if rf != null:
		rf.store_string(readme)
		rf.close()
	var ext_root := "/storage/emulated/0/Android/data/com.nubyll.xianlu/files/mods"
	if not DirAccess.dir_exists_absolute(ext_root):
		DirAccess.make_dir_recursive_absolute(ext_root)
	if DirAccess.dir_exists_absolute(ext_root):
		var erf := FileAccess.open(ext_root.path_join("README_MODS.txt"), FileAccess.WRITE)
		if erf != null:
			erf.store_string(readme)
			erf.close()
		var d := DirAccess.open(ext_root)
		if d != null:
			d.list_dir_begin()
			var sub := d.get_next()
			while sub != "":
				if d.current_is_dir() and not sub.begins_with(".") and sub != "core":
					_copy_mod_tree(ext_root.path_join(sub), target_mods_dir.path_join(sub))
				sub = d.get_next()
			d.list_dir_end()


func _copy_mod_tree(src: String, dst: String) -> void:
	DirAccess.make_dir_recursive_absolute(dst)
	var d := DirAccess.open(src)
	if d == null:
		return
	d.list_dir_begin()
	var entry := d.get_next()
	while entry != "":
		if not entry.begins_with("."):
			var sp := src.path_join(entry)
			var dp := dst.path_join(entry)
			if d.current_is_dir():
				_copy_mod_tree(sp, dp)
			elif entry.ends_with(".toml") or entry.ends_with(".png"):
				var f_in := FileAccess.open(sp, FileAccess.READ)
				if f_in != null:
					var data := f_in.get_buffer(f_in.get_length())
					f_in.close()
					var f_out := FileAccess.open(dp, FileAccess.WRITE)
					if f_out != null:
						f_out.store_buffer(data)
						f_out.close()
		entry = d.get_next()
	d.list_dir_end()


func _import_mod_file(file_path: String) -> String:
	if sim == null:
		return "Simulation not ready."
	var f := FileAccess.open(file_path, FileAccess.READ)
	if f == null:
		return "Could not read file: %s" % file_path
	var text := f.get_as_text()
	f.close()
	var res: Dictionary = sim.install_user_mod_toml(mods_dir, file_path.get_file(), text)
	_refresh_title_if_idle()
	return str(res.get("message", "Mod import finished."))


func _paste_mod_toml() -> String:
	if sim == null:
		return "Simulation not ready."
	var clip := DisplayServer.clipboard_get().strip_edges()
	if clip == "":
		return "Clipboard is empty — copy a Xianlu .toml mod first."
	var res: Dictionary = sim.install_user_mod_toml(mods_dir, "clipboard_mod.toml", clip)
	_refresh_title_if_idle()
	return str(res.get("message", "Mod import finished."))


func _reload_user_mods() -> String:
	if sim == null:
		return "Simulation not ready."
	if OS.has_feature("android"):
		_sync_android_external_mods(mods_dir)
	var res: Dictionary = sim.reload_mods(mods_dir)
	_refresh_title_if_idle()
	return "%s\nMods folder: %s" % [str(res.get("message", "")), mods_dir]


func _refresh_title_if_idle() -> void:
	if screen_mode == ScreenMode.TITLE and title_char_ui != null:
		title_char_ui.show_title()


func _on_dpad_hold_start(dir_cmd: String) -> void:
	held_dpad_cmd = dir_cmd
	dpad_hold_timer = 0.0
	dpad_repeat_timer = 0.0
	if bool(settings_ui.settings.get("touch_haptics", true)) and (OS.has_feature("android") or OS.has_feature("ios")):
		Input.vibrate_handheld(8)
	_on_toolbar_action(dir_cmd)


func _on_dpad_hold_end() -> void:
	held_dpad_cmd = ""
	dpad_hold_timer = 0.0
	dpad_repeat_timer = 0.0


func _open_save_manager() -> void:
	if status_ui != null:
		status_ui.open_save_manager(mods_dir, screen_mode == ScreenMode.PLAYING)


func _load_save_slot(slot_id: String) -> Dictionary:
	if sim == null or not sim.has_method("load_save_slot"):
		return {"ok": false, "message": "Save manager not available."}
	var res: Dictionary = sim.load_save_slot(mods_dir, slot_id, bool(settings_ui.settings.default_permadeath))
	if bool(res.get("ok", false)):
		_enter_playing()
	return res


func _adjust_hotbar_scale(delta_pct: int) -> void:
	var cur := clampi(int(settings_ui.settings.get("hotbar_scale_pct", 100)), 70, 160)
	settings_ui.settings["hotbar_scale_pct"] = 100 if delta_pct == 0 else clampi(cur + delta_pct, 70, 160)
	settings_ui.save_to_disk()
	_apply_settings(true, false)


func _migrate_legacy_portable_saves(target_saves_dir: String) -> void:
	var candidates: Array[String] = [
		OS.get_executable_path().get_base_dir().path_join("saves"),
		mods_dir.get_base_dir().path_join("saves"),
	]
	var app_userdata_root: String = target_saves_dir.get_base_dir().get_base_dir()
	if app_userdata_root != "" and DirAccess.dir_exists_absolute(app_userdata_root):
		var root_dir := DirAccess.open(app_userdata_root)
		if root_dir != null:
			root_dir.list_dir_begin()
			var sub_name: String = root_dir.get_next()
			while sub_name != "":
				if root_dir.current_is_dir() and sub_name.begins_with("Xianlu - build "):
					candidates.append(app_userdata_root.path_join(sub_name).path_join("saves"))
				sub_name = root_dir.get_next()
			root_dir.list_dir_end()
	for src_dir: String in candidates:
		if src_dir == "" or src_dir.simplify_path() == target_saves_dir.simplify_path():
			continue
		if not DirAccess.dir_exists_absolute(src_dir):
			continue
		var d := DirAccess.open(src_dir)
		if d == null:
			continue
		d.list_dir_begin()
		var fname := d.get_next()
		while fname != "":
			if not d.current_is_dir() and fname.ends_with(".json"):
				var src_path: String = src_dir.path_join(fname)
				var dst_path: String = target_saves_dir.path_join(fname)
				if FileAccess.file_exists(dst_path):
					dst_path = target_saves_dir.path_join("legacy_%s" % fname)
				if not FileAccess.file_exists(dst_path):
					var f_in := FileAccess.open(src_path, FileAccess.READ)
					if f_in != null:
						var txt := f_in.get_as_text()
						f_in.close()
						var f_out := FileAccess.open(dst_path, FileAccess.WRITE)
						if f_out != null:
							f_out.store_string(txt)
							f_out.close()
			fname = d.get_next()
		d.list_dir_end()


func _on_toolbar_action(action: String) -> void:
	_suppress_map_tap_until_ms = maxi(_suppress_map_tap_until_ms, Time.get_ticks_msec() + 200)
	if action == "settings":
		_open_settings()
		return
	if action == "save_manager":
		_open_save_manager()
		return
	if action == "title":
		_show_title_screen()
		return
	if action == "quests_hub" and studio_hub_ui != null:
		studio_hub_ui.open_hub("quests", "active")
		_refresh()
		return
	if action == "map_hub":
		_on_toolbar_action("world_atlas")
		return
	if action == "sect_hub" and studio_hub_ui != null:
		studio_hub_ui.open_hub("sect", "hall")
		_refresh()
		return
	if action == "jianghu_hub" and studio_hub_ui != null:
		studio_hub_ui.open_hub("jianghu", "tianji")
		_refresh()
		return
	if action == "natal_hub" and studio_hub_ui != null:
		studio_hub_ui.open_hub("jianghu", "natal")
		_refresh()
		return
	if action == "world_hub" and studio_hub_ui != null:
		studio_hub_ui.open_hub("world", "empire")
		_refresh()
		return
	if action == "ecology_hub" and studio_hub_ui != null:
		studio_hub_ui.open_hub("world", "ecology")
		_refresh()
		return
	if action == "system_hub" and studio_hub_ui != null:
		studio_hub_ui.open_hub("system", "system")
		_refresh()
		return
	if action == "inventory" and inventory_bar_ui != null:
		inventory_bar_ui.toggle_open()
		_refresh()
		return
	if action == "inventory_open" and inventory_bar_ui != null:
		inventory_bar_ui.open_panel()
		_refresh()
		return
	if action == "crafting" and crafting_studio_ui != null:
		crafting_studio_ui.toggle_open()
		_refresh()
		return
	if action == "crafting_open" and crafting_studio_ui != null:
		crafting_studio_ui.open_panel()
		_refresh()
		return
	if action == "cultivation" and cultivation_studio_ui != null:
		cultivation_studio_ui.toggle_open()
		_refresh()
		return
	if action == "cultivation_open" and cultivation_studio_ui != null:
		cultivation_studio_ui.open_panel()
		_refresh()
		return
	if (action == "body_soul" or action == "cultivation_body") and cultivation_studio_ui != null:
		cultivation_studio_ui.open_tab("body")
		_refresh()
		return
	if action == "cultivation_soul" and cultivation_studio_ui != null:
		cultivation_studio_ui.open_tab("soul")
		_refresh()
		return
	if action.begins_with("item_quickbar:") and sim != null:
		var qidx := action.trim_prefix("item_quickbar:")
		sim.inventory_studio_action("use_quickbar", 0, qidx)
		_refresh()
		return
	if action.begins_with("unpin_quickbar:") and sim != null:
		var uidx := action.trim_prefix("unpin_quickbar:")
		sim.inventory_studio_action("unpin_quickbar", 0, uidx)
		_refresh()
		return
	if sim != null:
		sim.trigger_ui_action(action)
		_refresh()


func _refresh() -> void:
	if screen_mode != ScreenMode.PLAYING or sim == null:
		return
	var cur_sim_rev := sim.sim_revision()
	drawn_ui_revision = sim.revision()

	var biome := sim.biome_id()
	var biome_changed := biome != drawn_biome
	if biome_changed:
		drawn_biome = biome
		theme.palette = sim.palette()
		theme.roles = sim.roles()
		map_renderer.set_palette(theme.palette)
		map_renderer.update_biome_textures(biome)
		RenderingServer.set_default_clear_color(theme.role("ui_background"))
		_retheme_static_panels()

	var sim_changed := (cur_sim_rev != drawn_sim_revision) or biome_changed
	if sim_changed:
		drawn_sim_revision = cur_sim_rev
		map_renderer.update_world_data()

	status_ui.refresh_gameplay(get_viewport().get_visible_rect().size)
	map_renderer.tutorial_target = status_ui.get_tutorial_target()
	map_renderer.pending_tap_tile = status_ui.get_pending_tap()
	status_ui.set_camera_panned(map_renderer.camera_pan_offset.length() > 24.0)
	map_renderer.update_cursor_and_redraw(sim_changed)
	_drain_notifications()
	if inventory_bar_ui != null and inventory_bar_ui.visible:
		inventory_bar_ui.refresh()
	if sim != null:
		var qb_raw: String = sim.item_quickbar_json()
		if qb_raw != _last_quickbar_raw:
			_last_quickbar_raw = qb_raw
			var qb_parsed: Variant = JSON.parse_string(qb_raw)
			if qb_parsed is Array:
				status_ui.refresh_item_quickbar(qb_parsed)


func _drain_notifications() -> void:
	if sim == null:
		return
	var raw: String = sim.drain_ui_notifications_json()
	var parsed = JSON.parse_string(raw)
	if !(parsed is Dictionary):
		return
	var sc = parsed.get("scene", null)
	if sc is Dictionary and cultivation_studio_ui != null:
		cultivation_studio_ui.show_scene_popup(sc)
	for t in parsed.get("toasts", []):
		if t is Dictionary and status_ui != null:
			status_ui.show_toast(str(t.get("text", "")), str(t.get("kind", "info")))
	for ft in parsed.get("floating", []):
		if ft is Dictionary and map_renderer != null:
			map_renderer.push_floating_text(
				int(ft.get("x", 0)),
				int(ft.get("y", 0)),
				str(ft.get("text", "")),
				str(ft.get("kind", "loot"))
			)
	var ot: Variant = parsed.get("open_trade", null)
	if ot is Dictionary and trade_studio_ui != null:
		if status_ui != null and status_ui.menu_panel != null:
			sim.trigger_ui_action("cancel")
		trade_studio_ui.is_touch_mode = settings_ui.is_touch_hud_active()
		trade_studio_ui.open_for_vendor(int(ot.get("sid", 0)), str(ot.get("tab", "shop")))
	var od: Variant = parsed.get("open_dialogue_sid", null)
	if od != null and dialogue_studio_ui != null:
		var od_sid := int(od)
		if od_sid > 0:
			if status_ui != null and status_ui.has_open_floating_menu():
				sim.trigger_ui_action("cancel")
			dialogue_studio_ui.open_for_npc(od_sid)


func _has_blocking_godot_modal() -> bool:
	if trade_studio_ui != null and trade_studio_ui.visible:
		return true
	if dialogue_studio_ui != null and dialogue_studio_ui.visible:
		return true
	if studio_hub_ui != null and studio_hub_ui.visible:
		return true
	if crafting_studio_ui != null and crafting_studio_ui.visible:
		return true
	if cultivation_studio_ui != null:
		if cultivation_studio_ui.panel != null and cultivation_studio_ui.panel.visible:
			return true
		if cultivation_studio_ui.scene_panel != null and cultivation_studio_ui.scene_panel.visible:
			return true
	if status_ui != null:
		if status_ui.world_atlas_panel != null and status_ui.world_atlas_panel.visible:
			return true
		if status_ui.compendium_panel != null and status_ui.compendium_panel.visible:
			return true
		if status_ui.profile_panel != null and status_ui.profile_panel.visible:
			return true
		if status_ui.modal_panel != null and status_ui.modal_panel.visible:
			return true
	return false


func _is_dragging_any_studio() -> bool:
	if status_ui != null and status_ui.is_dragging_window():
		return true
	if settings_ui != null and settings_ui._dragging:
		return true
	if inventory_bar_ui != null and inventory_bar_ui._dragging:
		return true
	if crafting_studio_ui != null and crafting_studio_ui._dragging:
		return true
	if cultivation_studio_ui != null and cultivation_studio_ui._dragging:
		return true
	if trade_studio_ui != null and trade_studio_ui._dragging:
		return true
	if dialogue_studio_ui != null and dialogue_studio_ui._dragging:
		return true
	if studio_hub_ui != null and studio_hub_ui._dragging:
		return true
	return false


func _process(delta: float) -> void:
	if status_ui != null:
		status_ui.tick_toast()
	if screen_mode == ScreenMode.PLAYING and sim != null:
		var modal_blocked := _has_blocking_godot_modal()
		var interval: float = settings_ui.repeat_interval()
		if held_dir_key != -1 and not settings_ui.panel.visible and not modal_blocked and not sim.blocks_movement_repeat():
			if Input.is_key_pressed(held_dir_key):
				hold_timer += delta
				if hold_timer >= REPEAT_DELAY:
					repeat_timer += delta
					if repeat_timer >= interval:
						repeat_timer = 0.0
						sim.key_input(held_dir_key, Input.is_key_pressed(KEY_SHIFT))
			else:
				held_dir_key = -1
				hold_timer = 0.0
				repeat_timer = 0.0
		else:
			held_dir_key = -1
			hold_timer = 0.0
			repeat_timer = 0.0

		if modal_blocked:
			held_dpad_cmd = ""
		if held_dpad_cmd != "" and not settings_ui.panel.visible and not modal_blocked:
			dpad_hold_timer += delta
			if dpad_hold_timer >= REPEAT_DELAY:
				dpad_repeat_timer += delta
				if dpad_repeat_timer >= interval:
					dpad_repeat_timer = 0.0
					_on_toolbar_action(held_dpad_cmd)

		if not modal_blocked and touch_points.size() == 1 and not _touch_panning and not _touch_pinching and not _long_press_fired and not status_ui.has_open_floating_menu():
			var held_ms := Time.get_ticks_msec() - _touch_start_ms
			var lp_thresh := clampi(int(settings_ui.settings.get("long_press_ms", 350)), 200, 600)
			var lp_tile: Vector2i = map_renderer.world_tile_at_screen(_touch_start_pos)
			if held_ms >= 120 and held_ms < lp_thresh:
				map_renderer.long_press_preview = {
					"active": true,
					"x": lp_tile.x,
					"y": lp_tile.y,
					"progress": float(held_ms - 120) / float(maxi(40, lp_thresh - 120)),
				}
			elif held_ms >= lp_thresh:
				_long_press_fired = true
				_suppress_map_tap_until_ms = Time.get_ticks_msec() + 260
				map_renderer.long_press_preview = {}
				var vp_lp := get_viewport_rect().size
				sim.mouse_click(false, _touch_start_pos.x, _touch_start_pos.y, lp_tile.x, lp_tile.y, vp_lp.x, vp_lp.y)
				if bool(settings_ui.settings.get("touch_haptics", true)) and (OS.has_feature("android") or OS.has_feature("ios")):
					Input.vibrate_handheld(18)
				_refresh()
		else:
			if not map_renderer.long_press_preview.is_empty():
				map_renderer.long_press_preview = {}

		if not settings_ui.panel.visible and not modal_blocked and not sim.blocks_movement_repeat() and sim.is_auto_running():
			var auto_int: float = settings_ui.auto_step_interval()
			auto_step_timer += delta
			if auto_step_timer >= auto_int:
				auto_step_timer = 0.0
				sim.step_auto()
		else:
			auto_step_timer = 0.0

		if sim.revision() != drawn_ui_revision:
			_refresh()

		if sfx != null:
			var cues := sim.drain_audio_cues()
			for cue in cues:
				sfx.play_cue(cue)

	if screenshot_path != "":
		frames += 1
		if frames == 2:
			_on_viewport_resized()
			if screen_mode == ScreenMode.PLAYING:
				drawn_ui_revision = -1
				_refresh()
		if frames == 20:
			await RenderingServer.frame_post_draw
			get_viewport().get_texture().get_image().save_png(screenshot_path)
			get_tree().quit()


func _unhandled_input(event: InputEvent) -> void:
	if _is_desktop_windowed_platform() and event is InputEventKey and event.pressed and not event.echo:
		if event.keycode == KEY_F11 or (event.keycode == KEY_ENTER and event.alt_pressed):
			var next_wm := 0 if int(settings_ui.settings.get("window_mode", 0)) == 2 else 2
			settings_ui.settings["window_mode"] = next_wm
			settings_ui.save_to_disk()
			_apply_window_mode_explicit(next_wm)
			settings_ui.sync_controls()
			get_viewport().set_input_as_handled()
			return

	if settings_ui.panel.visible:
		if event is InputEventKey and event.pressed and event.keycode == KEY_ESCAPE:
			settings_ui.panel.visible = false
			get_viewport().set_input_as_handled()
		return

	if status_ui.save_mgr_panel != null and status_ui.save_mgr_panel.visible:
		if event is InputEventKey and event.pressed and not event.echo and event.keycode == KEY_ESCAPE:
			status_ui.close_save_manager()
			get_viewport().set_input_as_handled()
		return

	if status_ui.compendium_panel != null and status_ui.compendium_panel.visible and status_ui.title_modal_kind == "controls_direct":
		if event is InputEventKey and event.pressed and not event.echo and event.keycode == KEY_ESCAPE:
			status_ui.close_modal(screen_mode == ScreenMode.PLAYING)
			get_viewport().set_input_as_handled()
		return

	if screen_mode != ScreenMode.PLAYING:
		if event is InputEventKey and event.pressed and not event.echo:
			if event.keycode == KEY_ESCAPE:
				if status_ui.modal_panel.visible or (status_ui.compendium_panel != null and status_ui.compendium_panel.visible):
					status_ui.close_modal(false)
				elif title_char_ui.tutorial_panel != null and title_char_ui.tutorial_panel.visible:
					_show_title_screen()
				elif screen_mode == ScreenMode.CHAR_CREATE:
					_show_title_screen()
			elif (event.keycode == KEY_F1 or (event.keycode == KEY_SLASH and event.shift_pressed)) and screen_mode == ScreenMode.TITLE:
				if (status_ui.modal_panel.visible or (status_ui.compendium_panel != null and status_ui.compendium_panel.visible)) and status_ui.title_modal_kind == "controls":
					status_ui.close_modal(false)
				else:
					status_ui.open_title_modal("controls")
		return

	if sim == null:
		return
	var focus_owner := get_viewport().gui_get_focus_owner()
	if focus_owner is LineEdit or focus_owner is TextEdit:
		if event is InputEventKey and event.pressed and event.keycode == KEY_ESCAPE:
			focus_owner.release_focus()
			get_viewport().set_input_as_handled()
		return
	var vp := get_viewport().get_visible_rect().size
	var modal_blocked := _has_blocking_godot_modal()
	var dragging_studio := _is_dragging_any_studio()
	if event is InputEventMagnifyGesture or event is InputEventPanGesture:
		if modal_blocked or dragging_studio:
			return
		if event is InputEventMagnifyGesture:
			map_renderer.set_zoom_continuous(map_renderer.camera.zoom.x * event.factor)
		else:
			map_renderer.pan_camera_screen_delta(-event.delta * 16.0)
			status_ui.set_camera_panned(map_renderer.camera_pan_offset.length() > 24.0)
		return
	if event is InputEventScreenTouch:
		_last_touch_ms = Time.get_ticks_msec()
		if modal_blocked or dragging_studio:
			touch_points.clear()
			_touch_panning = false
			_touch_pinching = false
			if map_renderer != null:
				map_renderer.long_press_preview = {}
			return
		if event.pressed:
			touch_points[event.index] = event.position
			if touch_points.size() == 1:
				_touch_start_pos = event.position
				_touch_start_ms = _last_touch_ms
				_touch_panning = false
				_touch_pinching = false
				_long_press_fired = false
			elif touch_points.size() == 2:
				var keys_arr := touch_points.keys()
				var p0: Vector2 = touch_points[keys_arr[0]]
				var p1: Vector2 = touch_points[keys_arr[1]]
				_pinch_prev_dist = p0.distance_to(p1)
				_pinch_max_delta = 0.0
				_touch_pinching = true
				_touch_panning = false
				_long_press_fired = false
				map_renderer.long_press_preview = {}
		else:
			if _touch_pinching and touch_points.size() == 2:
				var keys_r := touch_points.keys()
				var rp0: Vector2 = touch_points[keys_r[0]]
				var rp1: Vector2 = touch_points[keys_r[1]]
				var mid := (rp0 + rp1) * 0.5
				var held_two := _last_touch_ms - _touch_start_ms
				if _pinch_max_delta < 18.0 and held_two < 280:
					var mt: Vector2i = map_renderer.world_tile_at_screen(mid)
					sim.mouse_click(false, mid.x, mid.y, mt.x, mt.y, vp.x, vp.y)
					_refresh()
			elif touch_points.size() == 1 and not _touch_panning and not _touch_pinching and not _long_press_fired:
				if _last_touch_ms >= _suppress_map_tap_until_ms and event.position.distance_to(_touch_start_pos) <= 18.0:
					if status_ui.has_open_floating_menu():
						_suppress_map_tap_until_ms = _last_touch_ms + 240
						_on_toolbar_action("cancel")
					else:
						var tap_tile: Vector2i = map_renderer.world_tile_at_screen(event.position)
						sim.mouse_click(true, event.position.x, event.position.y, tap_tile.x, tap_tile.y, vp.x, vp.y)
						_refresh()
			touch_points.erase(event.index)
			map_renderer.long_press_preview = {}
			if touch_points.is_empty():
				_touch_panning = false
				_touch_pinching = false
		return
	if event is InputEventScreenDrag:
		_last_touch_ms = Time.get_ticks_msec()
		if modal_blocked or dragging_studio:
			touch_points.clear()
			_touch_panning = false
			_touch_pinching = false
			if map_renderer != null:
				map_renderer.long_press_preview = {}
			return
		touch_points[event.index] = event.position
		if touch_points.size() >= 2:
			var dkeys := touch_points.keys()
			var dp0: Vector2 = touch_points[dkeys[0]]
			var dp1: Vector2 = touch_points[dkeys[1]]
			var new_dist := dp0.distance_to(dp1)
			if _pinch_prev_dist > 12.0 and new_dist > 12.0:
				_pinch_max_delta += absf(new_dist - _pinch_prev_dist)
				map_renderer.set_zoom_continuous(map_renderer.camera.zoom.x * (new_dist / _pinch_prev_dist))
			_pinch_prev_dist = new_dist
			_touch_pinching = true
		elif touch_points.size() == 1 and not _touch_pinching:
			if _touch_panning or event.position.distance_to(_touch_start_pos) > 14.0:
				_touch_panning = true
				map_renderer.long_press_preview = {}
				map_renderer.pan_camera_screen_delta(event.relative)
				status_ui.set_camera_panned(map_renderer.camera_pan_offset.length() > 24.0)
		return
	if event is InputEventMouseMotion:
		if modal_blocked or dragging_studio:
			return
		if int(event.device) == InputEvent.DEVICE_ID_EMULATION or Time.get_ticks_msec() - _last_touch_ms < 350:
			return
		var m := get_viewport().get_mouse_position()
		var t: Vector2i = map_renderer.world_tile_under_mouse()
		sim.mouse_move(m.x, m.y, t.x, t.y)
		if bool(settings_ui.settings.show_hover_tooltip) and t != last_hover_tile:
			last_hover_tile = t
			map_renderer.hovered_tile = t
			map_renderer.redraw_overlay()
			status_ui.set_hover_text(sim.hover_summary(t.x, t.y))
		return
	if event is InputEventMouseButton and event.pressed:
		if modal_blocked or dragging_studio:
			return
		if int(event.device) == InputEvent.DEVICE_ID_EMULATION or Time.get_ticks_msec() - _last_touch_ms < 350:
			return
		var m := get_viewport().get_mouse_position()
		if event.button_index == MOUSE_BUTTON_WHEEL_UP:
			if not sim.mouse_wheel(1.0, m.x, m.y):
				map_renderer.step_zoom(1)
			return
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
			if not sim.mouse_wheel(-1.0, m.x, m.y):
				map_renderer.step_zoom(-1)
			return
		elif event.button_index == MOUSE_BUTTON_LEFT or event.button_index == MOUSE_BUTTON_RIGHT:
			if status_ui.has_open_floating_menu():
				_on_toolbar_action("cancel")
				return
			var t: Vector2i = map_renderer.world_tile_under_mouse()
			sim.mouse_click(event.button_index == MOUSE_BUTTON_LEFT, m.x, m.y, t.x, t.y, vp.x, vp.y)
			return

	if event is InputEventKey:
		if not event.pressed:
			if int(event.keycode) == held_dir_key:
				held_dir_key = -1
			return
		if event.echo:
			return
		var key: int = event.keycode
		if event.alt_pressed and key >= KEY_1 and key <= KEY_4:
			_on_toolbar_action("item_quickbar:%d" % (key - KEY_1))
			get_viewport().set_input_as_handled()
			return
		if key == KEY_ESCAPE:
			if cultivation_studio_ui != null and cultivation_studio_ui.scene_panel != null and cultivation_studio_ui.scene_panel.visible:
				cultivation_studio_ui.dismiss_scene_popup()
				get_viewport().set_input_as_handled()
				return
			if trade_studio_ui != null and trade_studio_ui.visible:
				trade_studio_ui.close_panel()
				get_viewport().set_input_as_handled()
				return
			if dialogue_studio_ui != null and dialogue_studio_ui.visible:
				dialogue_studio_ui.close_panel()
				get_viewport().set_input_as_handled()
				return
			if studio_hub_ui != null and studio_hub_ui.visible:
				studio_hub_ui.close_panel()
				get_viewport().set_input_as_handled()
				return
			if crafting_studio_ui != null and crafting_studio_ui.visible:
				crafting_studio_ui.visible = false
				get_viewport().set_input_as_handled()
				return
			if cultivation_studio_ui != null and cultivation_studio_ui.panel.visible:
				cultivation_studio_ui._release_forge_focus()
				cultivation_studio_ui.panel.visible = false
				if not cultivation_studio_ui.scene_panel.visible:
					cultivation_studio_ui.visible = false
				get_viewport().set_input_as_handled()
				return
			if status_ui != null:
				var rust_modal_open: bool = (
					(status_ui.world_atlas_panel != null and status_ui.world_atlas_panel.visible)
					or (status_ui.compendium_panel != null and status_ui.compendium_panel.visible)
					or (status_ui.profile_panel != null and status_ui.profile_panel.visible)
					or (status_ui.modal_panel != null and status_ui.modal_panel.visible)
				)
				if rust_modal_open:
					status_ui.close_modal(true)
					get_viewport().set_input_as_handled()
					return
			if inventory_bar_ui != null and inventory_bar_ui.visible and not status_ui.has_open_floating_menu():
				inventory_bar_ui.visible = false
				get_viewport().set_input_as_handled()
				return
		if modal_blocked:
			if not event.ctrl_pressed and not event.alt_pressed and not event.meta_pressed:
				if key == KEY_R and crafting_studio_ui != null and crafting_studio_ui.visible:
					crafting_studio_ui.visible = false
					_refresh()
					get_viewport().set_input_as_handled()
				elif key == KEY_V and cultivation_studio_ui != null and cultivation_studio_ui.panel.visible:
					cultivation_studio_ui._release_forge_focus()
					cultivation_studio_ui.panel.visible = false
					if not cultivation_studio_ui.scene_panel.visible:
						cultivation_studio_ui.visible = false
					_refresh()
					get_viewport().set_input_as_handled()
			return
		if not event.ctrl_pressed and not event.alt_pressed and not event.meta_pressed:
			if key == KEY_I and not event.shift_pressed and inventory_bar_ui != null and not status_ui.has_open_floating_menu():
				inventory_bar_ui.toggle_open()
				_refresh()
				get_viewport().set_input_as_handled()
				return
			if key == KEY_R and crafting_studio_ui != null and not status_ui.has_open_floating_menu():
				crafting_studio_ui.toggle_open()
				_refresh()
				get_viewport().set_input_as_handled()
				return
			if key == KEY_V and cultivation_studio_ui != null and not status_ui.has_open_floating_menu():
				cultivation_studio_ui.toggle_open()
				_refresh()
				get_viewport().set_input_as_handled()
				return
			if studio_hub_ui != null and not status_ui.has_open_floating_menu():
				var vi_on := bool(settings_ui.settings.get("vi_keys", false))
				if key == KEY_J and (event.shift_pressed or not vi_on):
					studio_hub_ui.open_hub("quests", "active")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_F6:
					studio_hub_ui.open_hub("sect", "hall")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_L and event.shift_pressed:
					studio_hub_ui.open_hub("jianghu", "tianji")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_F8:
					studio_hub_ui.open_hub("jianghu", "nemeses")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_W and event.shift_pressed:
					studio_hub_ui.open_hub("sect", "wars")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_I and event.shift_pressed:
					studio_hub_ui.open_hub("world", "empire")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_F7:
					studio_hub_ui.open_hub("world", "chronicles")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_E and event.shift_pressed:
					studio_hub_ui.open_hub("world", "ecology")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_U and event.shift_pressed:
					studio_hub_ui.open_hub("world", "heaven")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_N and event.shift_pressed:
					studio_hub_ui.open_hub("jianghu", "natal")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_P and event.shift_pressed:
					studio_hub_ui.open_hub("jianghu", "physician")
					get_viewport().set_input_as_handled()
					return
			if key == KEY_B and event.shift_pressed and cultivation_studio_ui != null and not status_ui.has_open_floating_menu():
				if not cultivation_studio_ui.panel.visible:
					cultivation_studio_ui.open_tab("body")
				elif cultivation_studio_ui.active_tab == "body":
					cultivation_studio_ui.open_tab("soul")
				else:
					cultivation_studio_ui.panel.visible = false
					if not cultivation_studio_ui.scene_panel.visible:
						cultivation_studio_ui.visible = false
				_refresh()
				get_viewport().set_input_as_handled()
				return
		if key == KEY_MINUS or key == KEY_KP_SUBTRACT:
			map_renderer.step_zoom(-1)
			return
		elif key == KEY_EQUAL or key == KEY_KP_ADD:
			map_renderer.step_zoom(1)
			return
		if _is_dir_keycode(key):
			held_dir_key = key
			hold_timer = 0.0
			repeat_timer = 0.0
		sim.key_input(key, event.shift_pressed)


func _show_demo_breakthrough(path_kind: String) -> void:
	if path_kind == "body":
		cultivation_studio_ui.show_scene_popup({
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
		cultivation_studio_ui.show_scene_popup({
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
		cultivation_studio_ui.show_scene_popup({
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


func _is_dir_keycode(key: int) -> bool:
	if BASE_DIR_KEYCODES.has(key):
		return true
	return settings_ui != null and bool(settings_ui.settings.get("vi_keys", false)) and VI_DIR_KEYCODES.has(key)
