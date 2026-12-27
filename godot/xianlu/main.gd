extends Node2D
## Xianlu's Godot coordinator.
## Connects `XianluSim` with modular theme, batched renderer, title/char-creation, HUD/modals, and synth SFX.
##
## CLI args after `--`: `--seed=<n>`, `--biome=<id>`, `--mods=<dir>`, `--screenshot=<png>`,
## `--screen=title|charcreate|settings|controls|tutorials|changelog|game`, `--skip-title`, `--permadeath`, `--load`,
## `--profile`, `--profile-tab=<n>`.

const CliLauncherScript = preload("res://cli_launcher.gd")
const UiThemeScript = preload("res://ui_theme.gd")
const InventoryBarScript = preload("res://inventory_bar_ui.gd")
const CraftingStudioScript = preload("res://crafting_studio_ui.gd")
const CultivationStudioScript = preload("res://cultivation_studio_ui.gd")
const TradeStudioScript = preload("res://trade_studio_ui.gd")
const DialogueStudioScript = preload("res://dialogue_studio_ui.gd")
const StudioHubScript = preload("res://studio_hub_ui.gd")
const PoiFinderScript = preload("res://poi_finder_ui.gd")
const BulletinBoardScript = preload("res://bulletin_board_ui.gd")
const DevSandboxScript = preload("res://dev_sandbox_ui.gd")
const DeathContinuityScript = preload("res://death_continuity_ui.gd")
const CompanionStudioScript = preload("res://companion_studio_ui.gd")
const CrimeJusticeScript = preload("res://crime_justice_ui.gd")
const CharacterProfileScript = preload("res://character_profile_ui.gd")
const VanityMirrorScript = preload("res://vanity_mirror_ui.gd")
const WorldEventPopupScript = preload("res://world_event_popup_ui.gd")
const JianghuStudiosScript = preload("res://jianghu_studios_ui.gd")
const WorldSectStudiosScript = preload("res://world_sect_studios_ui.gd")
const HeavenCourtDiyuScript = preload("res://heaven_court_diyu_ui.gd")
const ArchitectPaletteScript = preload("res://architect_palette_ui.gd")
const SectCommanderScript = preload("res://sect_commander_ui.gd")
const TutorialGuideOverlayScript = preload("res://tutorial_guide_overlay.gd")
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
const DEV_CHEAT_SEQ := [
	KEY_UP, KEY_UP, KEY_DOWN, KEY_DOWN,
	KEY_LEFT, KEY_RIGHT, KEY_LEFT, KEY_RIGHT,
	KEY_B, KEY_A, KEY_ENTER,
]
var _cheat_key_history: Array[int] = []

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
var poi_finder_ui: Control
var bulletin_board_ui: Control
var dev_sandbox_ui: Control
var death_continuity_ui: Control
var companion_studio_ui: Control
var crime_justice_ui: Control
var character_profile_ui: Control
var vanity_mirror_ui: Control
var world_event_popup_ui: Control
var jianghu_studios_ui: Control
var world_sect_studios_ui: Control
var heaven_court_diyu_ui: Control
var architect_palette_ui: Control
var sect_commander_ui: Control
var tutorial_guide_overlay: Control
var _scene_fade_rect: ColorRect
var _scene_fade_t := 0.0
var _last_fade_zone := ""
var _last_mobile_tut_pad := -1.0
var _last_heavy_overlay := false
var sfx: Node
var ui_layer: CanvasLayer

var drawn_sim_revision := -1
var drawn_ui_revision := -1
var drawn_biome := ""
var _last_quickbar_raw := ""
var _last_crime_raw := ""
var _last_crime_parsed: Dictionary = {}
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
var _open_poi_arg := false
var _open_bulletin_arg := false
var _atlas_mode_arg := -1
var _atlas_zoom_arg := 1
var _atlas_demo_arg := false
var _dev_arena_arg := false
var _demo_death_arg := false
var _demo_diyu_arg := false
var _open_companions_arg := false
var _select_companion_arg := 0
var _demo_pockets_arg := false
var _demo_arrest_arg := false
var _open_profile_arg := false
var _profile_tab_arg := -1
var _demo_profile_swap_arg := false
var _demo_3state_npc_arg := false
var _open_mirror_arg := false
var _open_jianghu_tab_arg := ""
var _open_tianji_locked_arg := false
var _open_phase8_tab_arg := ""
var _open_heaven_tab_arg := ""
var _enable_dev_sandbox_arg := false
var _demo_phase9b_sprites_arg := false
var _demo_gear_overhaul_arg := false
var _inv_select_first_arg := false
var _demo_phase6_arg := false
var _open_phase7_tab_arg := ""
var _open_architect_arg := false
var _demo_phase7_arg := false
var _demo_whisper_dialogue_arg := false
var _demo_yao_king_arg := false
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
var _fps_accum := 0.0
var _suppress_map_tap_until_ms := 0


func _ready() -> void:
	texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	get_tree().root.gui_embed_subwindows = true
	if ThemeDB.fallback_font != null:
		ThemeDB.fallback_font.get_string_size("★·✕⠿⚡", HORIZONTAL_ALIGNMENT_LEFT, -1, 14)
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
			_profile_tab_arg = clampi(profile_tab_arg, 0, 5)
		elif arg == "--profile-tab" and idx + 1 < args.size():
			idx += 1
			profile_tab_arg = int(args[idx])
			_profile_tab_arg = clampi(profile_tab_arg, 0, 5)
		elif arg.begins_with("--tutorial-chapter="):
			tut_chapter_arg = clampi(int(arg.trim_prefix("--tutorial-chapter=")), 1, 20)
		elif arg.begins_with("--char-stage="):
			_char_stage_arg = clampi(int(arg.trim_prefix("--char-stage=")), 1, 5)
		elif arg == "--tutorial-chapter" and idx + 1 < args.size():
			idx += 1
			tut_chapter_arg = clampi(int(args[idx]), 1, 20)
		elif arg.begins_with("--compendium-tab="):
			compendium_tab_arg = clampi(int(arg.trim_prefix("--compendium-tab=")), 0, 8)
		elif arg == "--compendium-tab" and idx + 1 < args.size():
			idx += 1
			compendium_tab_arg = clampi(int(args[idx]), 0, 8)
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
		elif arg == "--open-poi":
			_open_poi_arg = true
		elif arg == "--open-bulletin":
			_open_bulletin_arg = true
		elif arg.begins_with("--atlas-mode="):
			_atlas_mode_arg = clampi(int(arg.trim_prefix("--atlas-mode=")), 0, 3)
		elif arg.begins_with("--atlas-zoom="):
			_atlas_zoom_arg = clampi(int(arg.trim_prefix("--atlas-zoom=")), 1, 4)
		elif arg == "--atlas-demo":
			_atlas_demo_arg = true
		elif arg == "--dev-arena":
			_dev_arena_arg = true
		elif arg == "--demo-death":
			_demo_death_arg = true
		elif arg == "--demo-diyu":
			_demo_diyu_arg = true
		elif arg == "--open-companions":
			_open_companions_arg = true
		elif arg.begins_with("--select-companion="):
			_select_companion_arg = clampi(int(arg.trim_prefix("--select-companion=")), 0, 3)
		elif arg == "--demo-pockets":
			_demo_pockets_arg = true
		elif arg == "--demo-arrest":
			_demo_arrest_arg = true
		elif arg == "--open-profile":
			_open_profile_arg = true
		elif arg == "--demo-profile-swap":
			_demo_profile_swap_arg = true
		elif arg == "--demo-3state-npc":
			_demo_3state_npc_arg = true
		elif arg == "--open-mirror":
			_open_mirror_arg = true
		elif arg == "--open-fabao":
			_open_jianghu_tab_arg = "natal"
		elif arg == "--open-physician":
			_open_jianghu_tab_arg = "physician"
		elif arg == "--open-nemesis":
			_open_jianghu_tab_arg = "nemeses"
		elif arg == "--open-tianji":
			_open_jianghu_tab_arg = "tianji"
		elif arg == "--open-tianji-locked":
			_open_tianji_locked_arg = true
		elif arg == "--open-body-phase8":
			_open_phase8_tab_arg = "body"
		elif arg == "--open-soul-phase8":
			_open_phase8_tab_arg = "soul"
		elif arg == "--open-ascension-phase8":
			_open_phase8_tab_arg = "qi"
		elif arg == "--open-heaven-planes":
			_open_heaven_tab_arg = "planes"
		elif arg == "--open-heaven-court":
			_open_heaven_tab_arg = "court"
		elif arg == "--open-heaven-ministries":
			_open_heaven_tab_arg = "ministries"
		elif arg == "--open-heaven-fiefs":
			_open_heaven_tab_arg = "fiefs"
		elif arg == "--open-heaven-diyu":
			_open_heaven_tab_arg = "diyu"
		elif arg == "--dev-sandbox":
			_enable_dev_sandbox_arg = true
		elif arg == "--demo-phase9b-sprites":
			_demo_phase9b_sprites_arg = true
		elif arg == "--demo-gear-overhaul":
			_demo_gear_overhaul_arg = true
		elif arg == "--inv-select-first":
			_inv_select_first_arg = true
		elif arg == "--open-clan":
			_open_jianghu_tab_arg = "clan"
		elif arg == "--demo-phase6":
			_demo_phase6_arg = true
		elif arg == "--open-sect" or arg == "--open-tournament":
			_open_phase7_tab_arg = "sect"
		elif arg == "--open-wars":
			_open_phase7_tab_arg = "wars"
		elif arg == "--open-empire":
			_open_phase7_tab_arg = "empire"
		elif arg == "--open-ecology":
			_open_phase7_tab_arg = "ecology"
		elif arg == "--open-architect":
			_open_architect_arg = true
		elif arg == "--demo-phase7":
			_demo_phase7_arg = true
		elif arg == "--demo-whisper-dialogue":
			_demo_whisper_dialogue_arg = true
		elif arg == "--demo-yao-king":
			_demo_yao_king_arg = true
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
	if sfx != null:
		sfx.mods_dir = mods_dir
		sfx.sim = sim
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
	if poi_finder_ui != null:
		poi_finder_ui.sim = sim
	if bulletin_board_ui != null:
		bulletin_board_ui.sim = sim
	if dev_sandbox_ui != null:
		dev_sandbox_ui.sim = sim
	if death_continuity_ui != null:
		death_continuity_ui.sim = sim
	if companion_studio_ui != null:
		companion_studio_ui.sim = sim
	if sect_commander_ui != null:
		sect_commander_ui.sim = sim
	if crime_justice_ui != null:
		crime_justice_ui.sim = sim
	if character_profile_ui != null:
		character_profile_ui.sim = sim
	if vanity_mirror_ui != null:
		vanity_mirror_ui.sim = sim
	if world_event_popup_ui != null:
		world_event_popup_ui.sim = sim
	if jianghu_studios_ui != null:
		jianghu_studios_ui.sim = sim
	if world_sect_studios_ui != null:
		world_sect_studios_ui.sim = sim
	if heaven_court_diyu_ui != null:
		heaven_court_diyu_ui.sim = sim
	if architect_palette_ui != null:
		architect_palette_ui.sim = sim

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
	settings_ui.set_test_sfx_callback(func() -> void:
		if sfx != null:
			sfx.play_test_cue()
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

	CliLauncherScript.run_launch_args(self, seed, biome, permadeath, load_save, open_profile, profile_tab_arg, skip_title, screen_arg, action_arg, tut_chapter_arg, compendium_tab_arg, compendium_query_arg)
	call_deferred("_prewarm_font_fallbacks")


func _prewarm_font_fallbacks() -> void:
	var f: Font = ThemeDB.fallback_font
	if f == null:
		return
	var glyphs := "★☆⚔⚖✦✓✕▸▾•·, 🔒🔓⏳🗝💍🪙⚠✝🔍☰⠿"
	for sz in [11, 14]:
		f.get_string_size(glyphs, HORIZONTAL_ALIGNMENT_LEFT, -1, sz)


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
		"is_external_studio_open": func() -> bool:
			return _has_blocking_godot_modal() or (inventory_bar_ui != null and inventory_bar_ui.visible and inventory_bar_ui.split_mode),
		"get_smart_dao_tips": func() -> bool: return bool(settings_ui.settings.get("smart_dao_tips", true)),
		"dismiss_jit_tip": func(tid: String) -> void:
			var arr: Array = settings_ui.settings.get("dismissed_jit_tips", [])
			if tid != "" and not arr.has(tid):
				arr.append(tid)
				settings_ui.settings["dismissed_jit_tips"] = arr
				settings_ui.save_to_disk(),
		"disable_smart_dao_tips": func() -> void:
			settings_ui.settings["smart_dao_tips"] = false
			settings_ui.save_to_disk(),
		"open_tutorials": _open_tutorial_academy,
		"open_retire_wizard": func() -> void: _open_same_world_wizard(true, 0),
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
	crafting_studio_ui.compendium_requested.connect(func(cat: int, q: String) -> void:
		crafting_studio_ui.visible = false
		status_ui.open_compendium(cat, q)
	)

	cultivation_studio_ui = CultivationStudioScript.new()
	ui_layer.add_child(cultivation_studio_ui)
	cultivation_studio_ui.setup(theme, sim)
	cultivation_studio_ui.action_performed.connect(func(_r: Dictionary) -> void: _refresh())
	cultivation_studio_ui.custom_arts_requested.connect(func() -> void: _refresh())
	cultivation_studio_ui.compendium_requested.connect(func(cat: int, q: String) -> void:
		cultivation_studio_ui.close_all()
		status_ui.open_compendium(cat, q)
	)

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
			_close_exclusive_studios(trade_studio_ui)
			trade_studio_ui.is_touch_mode = settings_ui.is_touch_hud_active()
			trade_studio_ui.open_for_vendor(vsid, tab)
	)
	dialogue_studio_ui.hub_requested.connect(func(hid: String, tid: String) -> void:
		if studio_hub_ui != null:
			_close_exclusive_studios(studio_hub_ui)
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
			"sect_hub": _on_toolbar_action("sect_hub")
			"architect": _on_toolbar_action("architect")
			"wars_hub": _on_toolbar_action("wars_hub")
			"heaven_hub": _on_toolbar_action("heaven_hub")
			"open_save_manager": _open_save_manager()
			"open_retire_wizard": _open_same_world_wizard(true, 0)
			"open_settings": _open_settings()
			"open_controls": _on_toolbar_action("controls")
			"open_mods": _on_toolbar_action("mod_manager")
			"open_tutorials": _open_tutorial_academy(1)
			"open_dev_sandbox":
				if dev_sandbox_ui != null:
					dev_sandbox_ui.open_panel()
			"return_title": _show_title_screen()
	)
	poi_finder_ui = PoiFinderScript.new()
	ui_layer.add_child(poi_finder_ui)
	poi_finder_ui.setup(theme, sim)
	poi_finder_ui.pursuit_started.connect(func(msg: String) -> void:
		if status_ui != null and msg != "":
			status_ui.show_toast(msg, "info")
		_refresh()
	)
	bulletin_board_ui = BulletinBoardScript.new()
	ui_layer.add_child(bulletin_board_ui)
	bulletin_board_ui.setup(theme, sim)
	bulletin_board_ui.action_performed.connect(func(_r: Dictionary) -> void: _refresh())
	bulletin_board_ui.atlas_requested.connect(func() -> void: _on_toolbar_action("world_atlas"))
	dev_sandbox_ui = DevSandboxScript.new()
	ui_layer.add_child(dev_sandbox_ui)
	dev_sandbox_ui.setup(theme, sim)
	dev_sandbox_ui.action_executed.connect(func(res: Dictionary) -> void:
		if bool(res.get("zone_changed", false)) or (sim != null and sim.in_dev_arena()):
			drawn_biome = ""
			drawn_sim_revision = -1
			if bool(res.get("zone_changed", false)):
				map_renderer.camera_pan_offset = Vector2.ZERO
		_refresh()
	)
	dev_sandbox_ui.poi_finder_requested.connect(func() -> void:
		if poi_finder_ui != null:
			poi_finder_ui.open_panel()
	)
	death_continuity_ui = DeathContinuityScript.new()
	ui_layer.add_child(death_continuity_ui)
	death_continuity_ui.setup(theme, sim)
	death_continuity_ui.state_changed.connect(func(_msg: String) -> void:
		drawn_biome = ""
		drawn_sim_revision = -1
		map_renderer.camera_pan_offset = Vector2.ZERO
		_refresh()
	)
	death_continuity_ui.open_same_world_wizard.connect(func(yrs: int) -> void:
		_open_same_world_wizard(false, yrs)
	)
	death_continuity_ui.load_quicksave_requested.connect(func() -> void:
		if sim != null:
			sim.trigger_ui_action("load")
			drawn_biome = ""
			drawn_sim_revision = -1
			_refresh()
	)
	death_continuity_ui.return_to_title_requested.connect(_show_title_screen)

	companion_studio_ui = CompanionStudioScript.new()
	ui_layer.add_child(companion_studio_ui)
	companion_studio_ui.setup(theme, sim)
	companion_studio_ui.action_performed.connect(func(_m: String) -> void: _refresh())

	sect_commander_ui = SectCommanderScript.new()
	ui_layer.add_child(sect_commander_ui)
	sect_commander_ui.setup(theme, sim)
	sect_commander_ui.action_performed.connect(func(_r: Dictionary) -> void: _refresh())
	sect_commander_ui.open_architect_requested.connect(func() -> void:
		if architect_palette_ui != null:
			architect_palette_ui.open_panel()
	)

	crime_justice_ui = CrimeJusticeScript.new()
	ui_layer.add_child(crime_justice_ui)
	crime_justice_ui.setup(theme, sim)
	crime_justice_ui.state_changed.connect(func(_m: String) -> void: _refresh())

	character_profile_ui = CharacterProfileScript.new()
	ui_layer.add_child(character_profile_ui)
	character_profile_ui.setup(theme, sim)
	character_profile_ui.action_executed.connect(func(_m: String) -> void: _refresh())
	character_profile_ui.vanity_mirror_requested.connect(func() -> void:
		if vanity_mirror_ui != null:
			vanity_mirror_ui.open_mirror()
	)

	vanity_mirror_ui = VanityMirrorScript.new()
	ui_layer.add_child(vanity_mirror_ui)
	vanity_mirror_ui.setup(theme, sim)
	vanity_mirror_ui.restyle_applied.connect(func(_m: String) -> void:
		if status_ui != null:
			status_ui._hud_portrait_cache.clear()
		_refresh()
	)

	world_event_popup_ui = WorldEventPopupScript.new()
	ui_layer.add_child(world_event_popup_ui)
	world_event_popup_ui.setup(theme, sim)
	world_event_popup_ui.event_resolved.connect(func(_res: Dictionary) -> void:
		_refresh()
	)

	jianghu_studios_ui = JianghuStudiosScript.new()
	ui_layer.add_child(jianghu_studios_ui)
	jianghu_studios_ui.setup(theme, sim)
	jianghu_studios_ui.action_performed.connect(func(_r: Dictionary) -> void: _refresh())
	jianghu_studios_ui.compendium_requested.connect(func(cat: int, q: String) -> void:
		jianghu_studios_ui.close_panel()
		status_ui.open_compendium(cat, q)
	)

	world_sect_studios_ui = WorldSectStudiosScript.new()
	ui_layer.add_child(world_sect_studios_ui)
	world_sect_studios_ui.setup(theme, sim)
	world_sect_studios_ui.action_performed.connect(func(_r: Dictionary) -> void: _refresh())
	world_sect_studios_ui.compendium_requested.connect(func(cat: int, q: String) -> void:
		world_sect_studios_ui.close_panel()
		status_ui.open_compendium(cat, q)
	)
	world_sect_studios_ui.atlas_spotlight_requested.connect(func(sx: int, sy: int, sname: String) -> void:
		_on_toolbar_action("world_atlas")
		if status_ui != null:
			if status_ui.atlas_comp_ctrl != null and status_ui.atlas_comp_ctrl.has_method("spotlight_coord"):
				status_ui.atlas_comp_ctrl.spotlight_coord(sx, sy, sname)
			status_ui.show_toast("Spotlighted %s [%d,%d] on Continental Atlas." % [sname, sx, sy], "info")
		_refresh()
	)
	jianghu_studios_ui.atlas_spotlight_requested.connect(func(sx: int, sy: int, sname: String) -> void:
		_on_toolbar_action("world_atlas")
		if status_ui != null:
			if status_ui.atlas_comp_ctrl != null and status_ui.atlas_comp_ctrl.has_method("spotlight_coord"):
				status_ui.atlas_comp_ctrl.spotlight_coord(sx, sy, sname)
			status_ui.show_toast("Spotlighted %s [%d,%d] on Continental Atlas." % [sname, sx, sy], "info")
		_refresh()
	)

	heaven_court_diyu_ui = HeavenCourtDiyuScript.new()
	ui_layer.add_child(heaven_court_diyu_ui)
	heaven_court_diyu_ui.setup(theme, sim)
	heaven_court_diyu_ui.action_performed.connect(func(_r: Dictionary) -> void: _refresh())
	heaven_court_diyu_ui.compendium_requested.connect(func(cat: int, q: String) -> void:
		heaven_court_diyu_ui.close_panel()
		status_ui.open_compendium(cat, q)
	)

	architect_palette_ui = ArchitectPaletteScript.new()
	ui_layer.add_child(architect_palette_ui)
	architect_palette_ui.setup(theme, sim)
	architect_palette_ui.brush_painted.connect(func(_r: Dictionary) -> void: _refresh())
	architect_palette_ui.sect_studio_requested.connect(func() -> void:
		if world_sect_studios_ui != null:
			world_sect_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
			world_sect_studios_ui.open_tab("sect")
	)
	architect_palette_ui.closed.connect(func() -> void:
		if map_renderer != null:
			map_renderer.architect_preview_tile = Vector2i(-1, -1)
			map_renderer.redraw_overlay()
	)
	if studio_hub_ui != null and studio_hub_ui.has_signal("jianghu_tab_requested"):
		studio_hub_ui.jianghu_tab_requested.connect(func(tid: String) -> void:
			if jianghu_studios_ui != null:
				jianghu_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
				jianghu_studios_ui.open_tab(tid)
		)
	if dialogue_studio_ui != null:
		dialogue_studio_ui.pocket_casing_requested.connect(func(nsid: int) -> void:
			if crime_justice_ui != null:
				crime_justice_ui.open_pocket_casing(nsid)
		)
	tutorial_guide_overlay = TutorialGuideOverlayScript.new()
	ui_layer.add_child(tutorial_guide_overlay)
	if status_ui != null:
		status_ui.sfx_node = sfx
	if inventory_bar_ui != null:
		inventory_bar_ui.sfx_node = sfx
	if crafting_studio_ui != null:
		crafting_studio_ui.sfx_node = sfx
	if cultivation_studio_ui != null:
		cultivation_studio_ui.sfx_node = sfx
	if jianghu_studios_ui != null:
		jianghu_studios_ui.sfx_node = sfx
	if world_sect_studios_ui != null:
		world_sect_studios_ui.sfx_node = sfx
	_scene_fade_rect = ColorRect.new()
	_scene_fade_rect.set_anchors_preset(Control.PRESET_FULL_RECT)
	_scene_fade_rect.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_scene_fade_rect.z_as_relative = false
	_scene_fade_rect.z_index = 90
	_scene_fade_rect.color = Color(0.04, 0.05, 0.08, 0.0)
	_scene_fade_rect.visible = false
	ui_layer.add_child(_scene_fade_rect)
	tutorial_guide_overlay.setup(theme, {
		"inventory": inventory_bar_ui,
		"cultivation": cultivation_studio_ui,
		"crafting": crafting_studio_ui,
		"profile": character_profile_ui,
		"jianghu": jianghu_studios_ui,
		"sect": world_sect_studios_ui,
		"heaven": heaven_court_diyu_ui,
		"diyu": heaven_court_diyu_ui,
		"trade": trade_studio_ui,
		"architect": architect_palette_ui,
		"companions": companion_studio_ui,
		"crime": crime_justice_ui,
		"atlas": status_ui.world_atlas_panel if status_ui != null else null,
		"stance": status_ui.stance_row if status_ui != null else null,
	})
	title_char_ui.build(ui_layer, theme, {
		"open_char_create": _open_char_create,
		"open_save_manager": _open_save_manager,
		"open_dev_arena": _launch_dev_arena_from_title,
		"open_title_modal": func(k: String) -> void: status_ui.open_title_modal(k),
		"open_compendium": func(cat: int) -> void: status_ui.open_compendium(cat, ""),
		"open_settings": _open_settings,
		"enter_playing": _enter_playing,
		"show_title": _show_title_screen,
		"cancel_same_world": _cancel_same_world_wizard,
		"default_permadeath": func() -> bool: return bool(settings_ui.settings.default_permadeath),
		"is_tutorial_completed": func(ch: int) -> bool: return settings_ui.is_tutorial_completed(ch),
		"is_touch_active": func() -> bool: return settings_ui.is_touch_hud_active(),
		"get_safe_practice": func() -> bool: return bool(settings_ui.settings.get("tutorial_safe_practice", true)),
		"set_safe_practice": func(on: bool) -> void:
			settings_ui.settings["tutorial_safe_practice"] = on
			settings_ui.save_to_disk(),
		"get_show_all_studios": func() -> bool: return bool(settings_ui.settings.get("show_all_studios", false)),
		"set_show_all_studios": func(on: bool) -> void:
			settings_ui.settings["show_all_studios"] = on
			settings_ui.save_to_disk()
			if settings_ui != null:
				settings_ui.sync_controls()
			if status_ui != null:
				status_ui.set_show_all_studios_pref(on),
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
		for st_ui in [inventory_bar_ui, crafting_studio_ui, cultivation_studio_ui, trade_studio_ui, dialogue_studio_ui, studio_hub_ui, bulletin_board_ui, dev_sandbox_ui, companion_studio_ui, crime_justice_ui, character_profile_ui, vanity_mirror_ui, jianghu_studios_ui, world_sect_studios_ui, heaven_court_diyu_ui, architect_palette_ui]:
			if st_ui != null and "_custom_pos" in st_ui:
				st_ui._custom_pos = Vector2(-1.0, -1.0)
		if poi_finder_ui != null:
			poi_finder_ui._drag_offset = Vector2.ZERO
	)
	settings_ui._on_open_dev_sandbox = func() -> void:
		if _enable_dev_sandbox_arg and dev_sandbox_ui != null:
			if screen_mode != ScreenMode.PLAYING:
				_launch_dev_arena_from_title()
			else:
				dev_sandbox_ui.open_panel()
	if _enable_dev_sandbox_arg:
		title_char_ui.set_dev_sandbox_enabled(true)
		settings_ui.set_dev_sandbox_enabled(true)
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
	if poi_finder_ui != null and poi_finder_ui.visible:
		poi_finder_ui.apply_layout()
	if bulletin_board_ui != null and bulletin_board_ui.visible:
		bulletin_board_ui.apply_layout()
	if dev_sandbox_ui != null and dev_sandbox_ui.visible:
		dev_sandbox_ui.apply_layout()
	if companion_studio_ui != null and companion_studio_ui.visible:
		companion_studio_ui.apply_layout()
	if sect_commander_ui != null and sect_commander_ui.visible:
		sect_commander_ui.apply_layout()
	if crime_justice_ui != null and crime_justice_ui.visible:
		crime_justice_ui.apply_layout()
	if character_profile_ui != null and character_profile_ui.visible:
		character_profile_ui.apply_layout()
	if vanity_mirror_ui != null and vanity_mirror_ui.visible:
		vanity_mirror_ui.apply_layout()
	if jianghu_studios_ui != null and jianghu_studios_ui.visible:
		jianghu_studios_ui.apply_layout()
	if world_sect_studios_ui != null and world_sect_studios_ui.visible:
		world_sect_studios_ui.apply_layout()
	if heaven_court_diyu_ui != null and heaven_court_diyu_ui.visible:
		heaven_court_diyu_ui.apply_layout()
	if world_event_popup_ui != null and world_event_popup_ui.visible:
		world_event_popup_ui.apply_layout()
	if architect_palette_ui != null and architect_palette_ui.visible:
		architect_palette_ui.apply_layout()
	if death_continuity_ui != null and death_continuity_ui.visible:
		death_continuity_ui.apply_layout()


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
		sfx.set_audio_percentages(
			int(s.get("master_volume_pct", 100)),
			int(s.get("sfx_volume_pct", 70)),
			int(s.get("ambience_volume_pct", 70)),
			int(s.get("music_volume_pct", 70)),
			bool(s.get("mute_all_audio", false)),
			screenshot_path != ""
		)
	Engine.max_fps = settings_ui.effective_fps_limit()
	if DisplayServer.get_name() != "headless":
		DisplayServer.window_set_vsync_mode(
			DisplayServer.VSYNC_ENABLED if bool(s.get("vsync_enabled", true)) else DisplayServer.VSYNC_DISABLED
		)
	map_renderer.show_health_bars = bool(s.get("show_health_bars", true))
	map_renderer.show_tile_grid = bool(s.get("show_tile_grid", false))
	map_renderer.show_combat_flash = bool(s.get("combat_flash_vfx", true))
	map_renderer.npc_role_label_mode = clampi(int(s.get("npc_role_labels", 1)), 0, 2)
	map_renderer.hide_overhead_professions = bool(s.get("disable_overhead_professions", false))
	map_renderer.ambient_fx_enabled = bool(s.get("ambient_fx_enabled", true))
	map_renderer.water_shimmer_enabled = bool(s.get("water_shimmer_enabled", true))
	map_renderer.weather_motes_enabled = bool(s.get("weather_motes_enabled", true))
	map_renderer.shadows_enabled = bool(s.get("shadows_enabled", true))
	map_renderer.aura_rings_enabled = bool(s.get("aura_rings_enabled", true))
	map_renderer.screen_shake_enabled = bool(s.get("screen_shake_enabled", true))
	map_renderer.entity_anim_enabled = bool(s.get("entity_anim_enabled", true))
	map_renderer.floating_numbers_enabled = bool(s.get("floating_numbers_enabled", true))
	map_renderer.combat_vfx_mode = clampi(int(s.get("combat_vfx_mode", 2)), 0, 2)
	if status_ui != null:
		status_ui.set_fps_counter_visible(bool(s.get("show_fps_counter", false)))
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
		status_ui.set_show_all_studios_pref(bool(s.get("show_all_studios", false)))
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


func _close_all_studios_and_modals() -> void:
	if status_ui != null:
		status_ui.visible = true
		if status_ui.modal_panel != null:
			status_ui.modal_panel.visible = false
		if status_ui.compendium_panel != null:
			status_ui.compendium_panel.visible = false
		if status_ui.save_mgr_panel != null:
			status_ui.save_mgr_panel.visible = false
	if settings_ui != null and settings_ui.panel != null:
		settings_ui.panel.visible = false
	if inventory_bar_ui != null:
		inventory_bar_ui.visible = false
	if crafting_studio_ui != null:
		crafting_studio_ui.visible = false
	if cultivation_studio_ui != null:
		cultivation_studio_ui.close_all()
	if trade_studio_ui != null:
		trade_studio_ui.visible = false
	if dialogue_studio_ui != null:
		dialogue_studio_ui.visible = false
	if studio_hub_ui != null:
		studio_hub_ui.visible = false
	if poi_finder_ui != null:
		poi_finder_ui.visible = false
	if bulletin_board_ui != null:
		bulletin_board_ui.visible = false
	if dev_sandbox_ui != null:
		dev_sandbox_ui.visible = false
	if death_continuity_ui != null:
		death_continuity_ui.visible = false
	if companion_studio_ui != null:
		companion_studio_ui.visible = false
	if crime_justice_ui != null:
		crime_justice_ui.visible = false
		crime_justice_ui.mode = ""
	if character_profile_ui != null:
		character_profile_ui.visible = false
	if vanity_mirror_ui != null:
		vanity_mirror_ui.visible = false
	if jianghu_studios_ui != null:
		jianghu_studios_ui.visible = false
	if world_sect_studios_ui != null:
		world_sect_studios_ui.visible = false
	if heaven_court_diyu_ui != null:
		heaven_court_diyu_ui.visible = false
	if architect_palette_ui != null:
		architect_palette_ui.close_panel()


func _close_exclusive_studios(except_ui = null) -> void:
	var vp := get_viewport().get_visible_rect().size
	var is_cmp := vp.x < 920.0 or vp.y < 500.0
	for st_ui in [
		crafting_studio_ui, trade_studio_ui, dialogue_studio_ui, studio_hub_ui,
		bulletin_board_ui, poi_finder_ui, companion_studio_ui,
		jianghu_studios_ui, world_sect_studios_ui, heaven_court_diyu_ui,
	]:
		if st_ui != null and st_ui != except_ui and st_ui.visible:
			if st_ui.has_method("close_panel"):
				st_ui.close_panel()
			else:
				st_ui.visible = false
	if cultivation_studio_ui != null and cultivation_studio_ui != except_ui and cultivation_studio_ui.panel != null and cultivation_studio_ui.panel.visible:
		cultivation_studio_ui.panel.visible = false
		if cultivation_studio_ui.has_method("_release_forge_focus"):
			cultivation_studio_ui._release_forge_focus()
		if cultivation_studio_ui.scene_panel == null or not cultivation_studio_ui.scene_panel.visible:
			cultivation_studio_ui.visible = false
	if character_profile_ui != null and character_profile_ui != except_ui and character_profile_ui.visible:
		character_profile_ui.close_panel()
	if sect_commander_ui != null and sect_commander_ui.gov_panel != null and sect_commander_ui.gov_panel.visible and except_ui != sect_commander_ui:
		sect_commander_ui.gov_panel.visible = false
		sect_commander_ui._active_win = ""
	if status_ui != null and except_ui != status_ui:
		if (status_ui.world_atlas_panel != null and status_ui.world_atlas_panel.visible) or (status_ui.compendium_panel != null and status_ui.compendium_panel.visible) or (status_ui.modal_panel != null and status_ui.modal_panel.visible):
			if sim != null:
				sim.trigger_ui_action("cancel")
			if status_ui.world_atlas_panel != null:
				status_ui.world_atlas_panel.visible = false
			if status_ui.compendium_panel != null:
				status_ui.compendium_panel.visible = false
			if status_ui.modal_panel != null:
				status_ui.modal_panel.visible = false
	if is_cmp:
		if inventory_bar_ui != null and inventory_bar_ui != except_ui and inventory_bar_ui.visible:
			inventory_bar_ui.visible = false
		if architect_palette_ui != null and architect_palette_ui != except_ui and architect_palette_ui.visible:
			architect_palette_ui.close_panel()


func _has_blocking_godot_modal() -> bool:
	if settings_ui != null and settings_ui.panel != null and settings_ui.panel.visible:
		return true
	if status_ui != null and (
		(status_ui.save_mgr_panel != null and status_ui.save_mgr_panel.visible)
		or (status_ui.world_atlas_panel != null and status_ui.world_atlas_panel.visible)
		or (status_ui.compendium_panel != null and status_ui.compendium_panel.visible)
		or (status_ui.modal_panel != null and status_ui.modal_panel.visible)
		or (status_ui.profile_panel != null and status_ui.profile_panel.visible)
	):
		return true
	if death_continuity_ui != null and death_continuity_ui.visible:
		return true
	if cultivation_studio_ui != null and (
		(cultivation_studio_ui.scene_panel != null and cultivation_studio_ui.scene_panel.visible)
		or (cultivation_studio_ui.panel != null and cultivation_studio_ui.panel.visible)
	):
		return true
	if crafting_studio_ui != null and crafting_studio_ui.visible:
		return true
	if dev_sandbox_ui != null and dev_sandbox_ui.visible:
		return true
	if world_event_popup_ui != null and world_event_popup_ui.visible:
		return true
	if sect_commander_ui != null and sect_commander_ui.gov_panel != null and sect_commander_ui.gov_panel.visible:
		return true
	if trade_studio_ui != null and trade_studio_ui.visible:
		return true
	if dialogue_studio_ui != null and dialogue_studio_ui.visible:
		return true
	if studio_hub_ui != null and studio_hub_ui.visible:
		return true
	if bulletin_board_ui != null and bulletin_board_ui.visible:
		return true
	if companion_studio_ui != null and companion_studio_ui.visible:
		return true
	if crime_justice_ui != null and crime_justice_ui.visible:
		return true
	if character_profile_ui != null and character_profile_ui.visible:
		return true
	if vanity_mirror_ui != null and vanity_mirror_ui.visible:
		return true
	if jianghu_studios_ui != null and jianghu_studios_ui.visible:
		return true
	if world_sect_studios_ui != null and world_sect_studios_ui.visible:
		return true
	if heaven_court_diyu_ui != null and heaven_court_diyu_ui.visible:
		return true
	if poi_finder_ui != null and poi_finder_ui.visible:
		return true
	return false


func _is_dragging_any_window() -> bool:
	if (status_ui != null and status_ui.is_dragging_window()) or (settings_ui != null and settings_ui._dragging):
		return true
	for st_ui in [inventory_bar_ui, crafting_studio_ui, cultivation_studio_ui, trade_studio_ui, dialogue_studio_ui, studio_hub_ui, poi_finder_ui, bulletin_board_ui, dev_sandbox_ui, companion_studio_ui, crime_justice_ui, character_profile_ui, vanity_mirror_ui, jianghu_studios_ui, world_sect_studios_ui, heaven_court_diyu_ui, architect_palette_ui]:
		if st_ui != null and "_dragging" in st_ui and bool(st_ui.get("_dragging")):
			return true
	return false


func _reset_studio_caches() -> void:
	if status_ui != null:
		status_ui._last_phase3_hud_key = ""
		if status_ui.atlas_comp_ctrl != null:
			var ac = status_ui.atlas_comp_ctrl
			ac._last_raster_key = ""
			ac._last_raster_data = {}
			ac._world_atlas_cache.clear()
			if "_last_ticker_key" in ac:
				ac._last_ticker_key = ""
			if "_last_factions_key" in ac:
				ac._last_factions_key = ""
			if "_last_waypoints_key" in ac:
				ac._last_waypoints_key = ""
			if "_last_arrays_key" in ac:
				ac._last_arrays_key = ""
	if companion_studio_ui != null:
		companion_studio_ui._portrait_cache.clear()
		companion_studio_ui._selected_sid = 0
		companion_studio_ui._last_raw_key = ""
	if inventory_bar_ui != null:
		inventory_bar_ui._last_raw_key = ""
	if bulletin_board_ui != null:
		bulletin_board_ui._last_raw = ""
	if crime_justice_ui != null:
		crime_justice_ui._last_key = ""
		crime_justice_ui._last_portrait_sid = -1
	if death_continuity_ui != null:
		death_continuity_ui._last_key = ""
	if character_profile_ui != null:
		character_profile_ui._last_sig = ""
		character_profile_ui._portrait_cache.clear()
	if trade_studio_ui != null:
		trade_studio_ui._portrait_cache.clear()
	if crime_justice_ui != null:
		crime_justice_ui._portrait_cache.clear()
	if dialogue_studio_ui != null:
		dialogue_studio_ui._portrait_cache.clear()
	if vanity_mirror_ui != null:
		vanity_mirror_ui._preview_cache.clear()
	if jianghu_studios_ui != null:
		jianghu_studios_ui._tex_cache.clear()
		if "_tex_cache_lru" in jianghu_studios_ui:
			jianghu_studios_ui._tex_cache_lru.clear()
		if "_last_raw_key" in jianghu_studios_ui:
			jianghu_studios_ui._last_raw_key = ""
	if world_sect_studios_ui != null:
		world_sect_studios_ui._last_portrait_slug = ""
		world_sect_studios_ui._leader_tex_cache.clear()
		if "_last_raw_key" in world_sect_studios_ui:
			world_sect_studios_ui._last_raw_key = ""
	if map_renderer != null and map_renderer.has_method("clear_transient_caches"):
		map_renderer.clear_transient_caches()
	if sect_commander_ui != null:
		sect_commander_ui._last_raw_key = ""
	if heaven_court_diyu_ui != null and "_last_raw_key" in heaven_court_diyu_ui:
		heaven_court_diyu_ui._last_raw_key = ""
	for st_ui in [poi_finder_ui, studio_hub_ui, crafting_studio_ui, cultivation_studio_ui, trade_studio_ui, dialogue_studio_ui]:
		if st_ui != null and "_last_raw_key" in st_ui:
			st_ui._last_raw_key = ""
	_last_crime_raw = ""
	_last_crime_parsed = {}


func _exit_tree() -> void:
	if status_ui != null and status_ui.has_method("cleanup_refs"):
		status_ui.cleanup_refs()
	if title_char_ui != null and title_char_ui.has_method("cleanup_refs"):
		title_char_ui.cleanup_refs()
	if cultivation_studio_ui != null and cultivation_studio_ui.has_method("cleanup_refs"):
		cultivation_studio_ui.cleanup_refs()
	if jianghu_studios_ui != null:
		if jianghu_studios_ui.has_method("cleanup_refs"):
			jianghu_studios_ui.cleanup_refs()
		else:
			jianghu_studios_ui._tex_cache.clear()
	if world_event_popup_ui != null and world_event_popup_ui.has_method("cleanup_refs"):
		world_event_popup_ui.cleanup_refs()
	if companion_studio_ui != null:
		companion_studio_ui._portrait_cache.clear()
	if character_profile_ui != null:
		character_profile_ui._portrait_cache.clear()
	if trade_studio_ui != null:
		trade_studio_ui._portrait_cache.clear()
	if crime_justice_ui != null:
		crime_justice_ui._portrait_cache.clear()
	if dialogue_studio_ui != null:
		dialogue_studio_ui._portrait_cache.clear()
	if vanity_mirror_ui != null:
		vanity_mirror_ui._preview_cache.clear()
	if world_sect_studios_ui != null:
		world_sect_studios_ui._leader_tex_cache.clear()
	if theme != null and theme.has_method("cleanup_caches"):
		theme.cleanup_caches()
	if map_renderer != null:
		if map_renderer.has_method("cleanup_refs"):
			map_renderer.cleanup_refs()
		else:
			map_renderer.index_textures.clear()
	if sfx != null and sfx.has_method("cleanup_refs"):
		sfx.cleanup_refs()
	sim = null


func _show_title_screen() -> void:
	screen_mode = ScreenMode.TITLE
	status_ui.title_modal_kind = ""
	held_dir_key = -1
	map_renderer.set_playing(false)
	if sfx != null:
		sfx.update_ambience("title", "clear", "dusk", false, false)
	status_ui.set_gameplay_visible(false)
	_close_all_studios_and_modals()
	_reset_studio_caches()
	_last_fade_zone = ""
	_scene_fade_t = 0.0
	_last_heavy_overlay = false
	if tutorial_guide_overlay != null:
		tutorial_guide_overlay.set_guide(false, "", "", "", "")
	if map_renderer != null:
		map_renderer.tutorial_target = {}
	if _scene_fade_rect != null:
		_scene_fade_rect.visible = false
	var info: Dictionary = title_char_ui.show_title()
	if info.has("palette"):
		theme.palette = info.palette
		theme.roles = info.roles
		theme.clear_sprite_icon_cache()
		map_renderer.set_palette(theme.palette)
	RenderingServer.set_default_clear_color(theme.role("ui_background"))
	_retheme_static_panels()


func _open_char_create(sect_mode: bool) -> void:
	screen_mode = ScreenMode.CHAR_CREATE
	_close_all_studios_and_modals()
	title_char_ui.open_char_create(sect_mode, bool(settings_ui.settings.default_permadeath))
	_retheme_static_panels()


func _open_tutorial_academy(ch := 1) -> void:
	_show_title_screen()
	title_char_ui.open_tutorial_academy(ch)
	_retheme_static_panels()


func _open_settings(tab_idx: int = -1) -> void:
	_sync_window_mode_from_os()
	settings_ui.sync_controls()
	settings_ui.apply_layout(get_viewport().get_visible_rect().size)
	if tab_idx >= 0:
		settings_ui.set_tab(tab_idx)
	elif _settings_tab_arg >= 0:
		settings_ui.set_tab(_settings_tab_arg)
	settings_ui.refresh_mod_diagnostics(sim, mods_dir)
	settings_ui.panel.visible = true
	settings_ui.panel.move_to_front()


func _enter_playing() -> void:
	screen_mode = ScreenMode.PLAYING
	title_char_ui.hide_all()
	_close_all_studios_and_modals()
	if sim != null and sim.has_method("sync_dismissed_jit_tips"):
		var raw_tips: Array = settings_ui.settings.get("dismissed_jit_tips", [])
		var tip_psa := PackedStringArray()
		for tid in raw_tips:
			tip_psa.append(str(tid))
		sim.sync_dismissed_jit_tips(tip_psa)
	if status_ui != null and status_ui.atlas_comp_ctrl != null:
		status_ui.atlas_comp_ctrl._sel_kind = "tile"
		status_ui.atlas_comp_ctrl._sel_id = 0
		status_ui.atlas_comp_ctrl._sel_x = -1
		status_ui.atlas_comp_ctrl._sel_y = -1
		status_ui.atlas_comp_ctrl.world_atlas_spotlight_faction = ""
	_reset_studio_caches()
	_last_fade_zone = ""
	_scene_fade_t = 0.0
	_last_heavy_overlay = false
	if tutorial_guide_overlay != null:
		tutorial_guide_overlay.set_guide(false, "", "", "", "")
	if map_renderer != null:
		map_renderer.tutorial_target = {}
	if _scene_fade_rect != null:
		_scene_fade_rect.visible = false
	status_ui.title_modal_kind = ""
	map_renderer.set_playing(true)
	status_ui.reset_studio_discovery(bool(settings_ui.settings.get("show_all_studios", false)))
	status_ui.set_gameplay_visible(true)
	drawn_sim_revision = -1
	drawn_ui_revision = -1
	drawn_biome = ""
	_last_quickbar_raw = ""
	_last_crime_raw = ""
	_last_crime_parsed = {}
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
		return "Clipboard is empty, copy a Xianlu save JSON first."
	var res: Dictionary = sim.import_save_json(mods_dir, clip)
	var ok := bool(res.get("ok", false))
	var msg := str(res.get("message", "Import failed."))
	if ok:
		if screen_mode == ScreenMode.PLAYING:
			_enter_playing()
		else:
			_show_title_screen()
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
		return "Clipboard is empty, copy a Xianlu .toml mod first."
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


func _enter_dev_arena_now(open_drawer: bool) -> void:
	if sim == null:
		return
	var raw: String = sim.dev_sandbox_action("enter_dev_arena", "")
	var parsed: Variant = JSON.parse_string(raw)
	drawn_biome = ""
	drawn_sim_revision = -1
	map_renderer.camera_pan_offset = Vector2.ZERO
	_refresh()
	if dev_sandbox_ui != null:
		if parsed is Dictionary:
			dev_sandbox_ui.status_lbl.text = str(parsed.get("message", ""))
		if open_drawer:
			dev_sandbox_ui.open_panel()


func _launch_dev_arena_from_title() -> void:
	if sim == null:
		return
	var err := sim.configure(mods_dir, 7777, "", false, false, false)
	if err != "":
		if title_char_ui != null:
			title_char_ui.set_startup_error("Dev Arena error: %s" % err)
		return
	_enter_playing()
	_enter_dev_arena_now(true)


func _open_same_world_wizard(retire_living: bool, skip_years: int) -> void:
	if sim == null:
		return
	if not sim.has_live_session():
		if title_char_ui != null and title_char_ui._latest_save_slot_id != "":
			var lres: Dictionary = sim.load_save_slot(mods_dir, title_char_ui._latest_save_slot_id, bool(settings_ui.settings.default_permadeath))
			if not bool(lres.get("ok", false)):
				return
		else:
			return
	_close_all_studios_and_modals()
	map_renderer.set_playing(false)
	if sfx != null:
		sfx.update_ambience("title", "clear", "dusk", false, false)
	status_ui.set_gameplay_visible(false)
	screen_mode = ScreenMode.CHAR_CREATE
	title_char_ui.open_same_world_char_create(retire_living, skip_years)


func _cancel_same_world_wizard() -> void:
	if sim != null and sim.has_live_session():
		_enter_playing()
	else:
		_show_title_screen()


func _on_toolbar_action(action: String) -> void:
	_suppress_map_tap_until_ms = maxi(_suppress_map_tap_until_ms, Time.get_ticks_msec() + 200)
	if action == "settings":
		_open_settings()
		return
	if action == "mod_manager":
		if settings_ui.panel.visible and settings_ui.active_tab == settings_ui.MODS_TAB_IDX:
			settings_ui.panel.visible = false
		else:
			_close_exclusive_studios(settings_ui)
			_open_settings(settings_ui.MODS_TAB_IDX)
		return
	if action == "controls":
		if status_ui.compendium_panel != null and status_ui.compendium_panel.visible and status_ui.title_modal_kind == "controls_direct":
			status_ui.close_modal(screen_mode == ScreenMode.PLAYING)
		else:
			_close_exclusive_studios(status_ui)
			status_ui.open_compendium(8, "")
		return
	if action == "save_manager":
		_open_save_manager()
		return
	if action == "crime_open" or action == "crime_brig":
		if crime_justice_ui != null:
			var hud_d: Dictionary = crime_justice_ui.sync_from_hud()
			if action == "crime_brig" or bool(hud_d.get("in_brig", false)):
				crime_justice_ui.open_brig_panel()
		_refresh()
		return
	if action == "companions_open" or action.begins_with("companions_open:"):
		status_ui.reveal_studio_on_hotkey("party")
		if companion_studio_ui != null:
			_close_exclusive_studios(companion_studio_ui)
			var csid := int(action.trim_prefix("companions_open:")) if action.contains(":") else 0
			companion_studio_ui.open_panel(csid)
		_refresh()
		return
	if action == "title":
		_show_title_screen()
		return
	if (action == "quests_hub" or action == "quests") and bulletin_board_ui != null:
		if not bulletin_board_ui.visible:
			_close_exclusive_studios(bulletin_board_ui)
		bulletin_board_ui.open_panel()
		_refresh()
		return
	if action == "map_hub":
		_on_toolbar_action("world_atlas")
		return
	if action == "sect_hub" and world_sect_studios_ui != null:
		status_ui.reveal_studio_on_hotkey("sect")
		if not (world_sect_studios_ui.visible and world_sect_studios_ui.active_tab == "sect"):
			_close_exclusive_studios(world_sect_studios_ui)
		world_sect_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
		world_sect_studios_ui.toggle_tab("sect")
		_refresh()
		return
	if action == "wars_hub" and world_sect_studios_ui != null:
		if not (world_sect_studios_ui.visible and world_sect_studios_ui.active_tab == "wars"):
			_close_exclusive_studios(world_sect_studios_ui)
		world_sect_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
		world_sect_studios_ui.toggle_tab("wars")
		_refresh()
		return
	if action == "architect" and architect_palette_ui != null:
		architect_palette_ui.toggle_open()
		_refresh()
		return
	if action == "jianghu_hub" and jianghu_studios_ui != null:
		status_ui.reveal_studio_on_hotkey("jianghu")
		if not (jianghu_studios_ui.visible and jianghu_studios_ui.active_tab == "tianji"):
			_close_exclusive_studios(jianghu_studios_ui)
		jianghu_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
		jianghu_studios_ui.toggle_tab("tianji")
		_refresh()
		return
	if action == "almanac_hub" and jianghu_studios_ui != null:
		status_ui.reveal_studio_on_hotkey("jianghu")
		if not (jianghu_studios_ui.visible and jianghu_studios_ui.active_tab == "almanac"):
			_close_exclusive_studios(jianghu_studios_ui)
		jianghu_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
		jianghu_studios_ui.toggle_tab("almanac")
		_refresh()
		return
	if action == "natal_hub" and jianghu_studios_ui != null:
		if not (jianghu_studios_ui.visible and jianghu_studios_ui.active_tab == "natal"):
			_close_exclusive_studios(jianghu_studios_ui)
		jianghu_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
		jianghu_studios_ui.toggle_tab("natal")
		_refresh()
		return
	if (action == "clan_hub" or action == "family_tree") and jianghu_studios_ui != null:
		if not (jianghu_studios_ui.visible and jianghu_studios_ui.active_tab == "clan"):
			_close_exclusive_studios(jianghu_studios_ui)
		jianghu_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
		jianghu_studios_ui.toggle_tab("clan")
		_refresh()
		return
	if action == "nemesis_board" and jianghu_studios_ui != null:
		if not (jianghu_studios_ui.visible and jianghu_studios_ui.active_tab == "nemeses"):
			_close_exclusive_studios(jianghu_studios_ui)
		jianghu_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
		jianghu_studios_ui.toggle_tab("nemeses")
		_refresh()
		return
	if action == "physician_arts" and jianghu_studios_ui != null:
		if not (jianghu_studios_ui.visible and jianghu_studios_ui.active_tab == "physician"):
			_close_exclusive_studios(jianghu_studios_ui)
		jianghu_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
		jianghu_studios_ui.toggle_tab("physician")
		_refresh()
		return
	if action == "world_hub" and world_sect_studios_ui != null:
		status_ui.reveal_studio_on_hotkey("world")
		if not (world_sect_studios_ui.visible and world_sect_studios_ui.active_tab == "empire"):
			_close_exclusive_studios(world_sect_studios_ui)
		world_sect_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
		world_sect_studios_ui.toggle_tab("empire")
		_refresh()
		return
	if action in ["celestial", "court", "heaven_hub"] and heaven_court_diyu_ui != null:
		status_ui.reveal_studio_on_hotkey("heaven")
		var ht := "court" if action == "court" else "planes"
		if not (heaven_court_diyu_ui.visible and heaven_court_diyu_ui.active_tab == ht):
			_close_exclusive_studios(heaven_court_diyu_ui)
		heaven_court_diyu_ui.is_touch_mode = settings_ui.is_touch_hud_active()
		heaven_court_diyu_ui.toggle_tab(ht)
		_refresh()
		return
	if action == "ecology_hub" and world_sect_studios_ui != null:
		if not (world_sect_studios_ui.visible and world_sect_studios_ui.active_tab == "ecology"):
			_close_exclusive_studios(world_sect_studios_ui)
		world_sect_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
		world_sect_studios_ui.toggle_tab("ecology")
		_refresh()
		return
	if action == "system_hub" and studio_hub_ui != null:
		_close_exclusive_studios(studio_hub_ui)
		studio_hub_ui.open_hub("system", "system")
		_refresh()
		return
	if action == "chronicles_open" and studio_hub_ui != null:
		_close_exclusive_studios(studio_hub_ui)
		studio_hub_ui.open_hub("world", "chronicles")
		_refresh()
		return
	if action == "poi_finder" and poi_finder_ui != null:
		if not poi_finder_ui.visible:
			_close_exclusive_studios(poi_finder_ui)
		poi_finder_ui.toggle_open()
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
		if not crafting_studio_ui.visible:
			_close_exclusive_studios(crafting_studio_ui)
		crafting_studio_ui.toggle_open()
		_refresh()
		return
	if action == "crafting_open" and crafting_studio_ui != null:
		_close_exclusive_studios(crafting_studio_ui)
		crafting_studio_ui.open_panel()
		_refresh()
		return
	if action == "cultivation" and cultivation_studio_ui != null:
		if not cultivation_studio_ui.panel.visible:
			_close_exclusive_studios(cultivation_studio_ui)
		cultivation_studio_ui.toggle_open()
		_refresh()
		return
	if action == "cultivation_open" and cultivation_studio_ui != null:
		_close_exclusive_studios(cultivation_studio_ui)
		cultivation_studio_ui.open_panel()
		_refresh()
		return
	if (action == "body_soul" or action == "cultivation_body") and cultivation_studio_ui != null:
		_close_exclusive_studios(cultivation_studio_ui)
		cultivation_studio_ui.open_tab("body")
		_refresh()
		return
	if action == "cultivation_soul" and cultivation_studio_ui != null:
		_close_exclusive_studios(cultivation_studio_ui)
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
	if action.begins_with("stance_") and sim != null:
		sim.trigger_ui_action(action)
		if sfx != null:
			sfx.play_cue("stance_shift")
		_refresh()
		return
	if action == "world_atlas":
		_close_exclusive_studios(status_ui)
	elif action == "profile":
		_close_exclusive_studios(character_profile_ui)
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
		theme.clear_sprite_icon_cache()
		map_renderer.set_palette(theme.palette)
		map_renderer.update_biome_textures(biome)
		RenderingServer.set_default_clear_color(theme.role("ui_background"))
		_retheme_static_panels()

	var sim_changed := (cur_sim_rev != drawn_sim_revision) or biome_changed
	if sim_changed:
		drawn_sim_revision = cur_sim_rev
		map_renderer.update_world_data()
	var weather_id: String = sim.active_weather_id()
	var tod_id: String = sim.time_of_day_id()
	var in_ow: bool = sim.in_overworld_map()
	var season_badge: String = sim.season_weather_badge() if sim.has_method("season_weather_badge") else ""
	var season_id := "spring"
	if season_badge != "":
		var s_part := season_badge.split("·")[0].strip_edges().to_lower()
		if s_part != "":
			season_id = s_part
	var fest_id: String = sim.active_festival_id() if sim.has_method("active_festival_id") else ""
	map_renderer.set_atmosphere_state(biome, tod_id, in_ow, weather_id, season_id, fest_id)
	if sfx != null:
		sfx.update_ambience(biome, weather_id, tod_id, in_ow, true, sim.music_tension_level())

	if world_sect_studios_ui != null:
		var p7_tab: String = sim.take_intercepted_phase7_modal()
		if p7_tab != "":
			_close_exclusive_studios(world_sect_studios_ui)
			world_sect_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
			world_sect_studios_ui.open_tab(p7_tab)
	if heaven_court_diyu_ui != null:
		var p9_tab: String = sim.take_intercepted_phase9_modal()
		if p9_tab != "":
			_close_exclusive_studios(heaven_court_diyu_ui)
			heaven_court_diyu_ui.is_touch_mode = settings_ui.is_touch_hud_active()
			heaven_court_diyu_ui.open_tab(p9_tab)
	if jianghu_studios_ui != null:
		var pre_jtab: String = sim.take_intercepted_jianghu_modal_tab()
		if pre_jtab != "":
			_close_exclusive_studios(jianghu_studios_ui)
			jianghu_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
			jianghu_studios_ui.open_tab(pre_jtab)

	var crime_raw: String = sim.crime_hud_json()
	var crime_parsed: Variant = _last_crime_parsed
	if crime_raw != _last_crime_raw:
		_last_crime_raw = crime_raw
		crime_parsed = JSON.parse_string(crime_raw)
		_last_crime_parsed = crime_parsed if crime_parsed is Dictionary else {}
	if status_ui.has_method("set_cached_crime_hud_raw"):
		status_ui.set_cached_crime_hud_raw(crime_raw)
	status_ui.refresh_gameplay(get_viewport().get_visible_rect().size)
	var zone_sig := "%s|%s|%d" % [biome, str(status_ui.atlas_loc_lbl.text) if status_ui.atlas_loc_lbl != null else "", int(in_ow)]
	if _last_fade_zone != "" and zone_sig != _last_fade_zone and _scene_fade_rect != null:
		_scene_fade_t = 0.16
		_scene_fade_rect.color = Color(0.04, 0.05, 0.08, 0.48)
		_scene_fade_rect.visible = true
	_last_fade_zone = zone_sig
	if cultivation_studio_ui != null:
		cultivation_studio_ui.studio_unlocks = status_ui.last_studio_unlocks
	map_renderer.tutorial_target = status_ui.get_tutorial_target()
	if tutorial_guide_overlay != null:
		var t_raw: String = sim.tutorial_ui_json()
		var t_d: Variant = JSON.parse_string(t_raw)
		if t_d is Dictionary and bool(t_d.get("active", false)) and not bool(t_d.get("completed", false)):
			tutorial_guide_overlay.set_guide(
				true,
				str(t_d.get("guide_window", "")),
				str(t_d.get("guide_tab", "")),
				str(t_d.get("guide_control", "")),
				str(t_d.get("guide_callout", "")),
			)
		else:
			tutorial_guide_overlay.set_guide(false, "", "", "", "")
	var tut_vis: bool = status_ui != null and status_ui.tutorial_banner_panel != null and status_ui.tutorial_banner_panel.visible
	var mobile_tut_pad := 38.0 if (tut_vis and get_viewport().get_visible_rect().size.y <= 460.0) else 0.0
	if mobile_tut_pad != _last_mobile_tut_pad:
		_last_mobile_tut_pad = mobile_tut_pad
		for st_ui in [jianghu_studios_ui, world_sect_studios_ui, heaven_court_diyu_ui, crafting_studio_ui, cultivation_studio_ui, trade_studio_ui]:
			if st_ui != null:
				st_ui.top_safe_margin = mobile_tut_pad
				if st_ui.visible and st_ui.has_method("apply_layout"):
					st_ui.apply_layout()
	map_renderer.pending_tap_tile = status_ui.get_pending_tap()
	status_ui.set_camera_panned(map_renderer.camera_pan_offset.length() > 24.0)
	map_renderer.update_cursor_and_redraw(sim_changed)
	_drain_notifications()
	if inventory_bar_ui != null and inventory_bar_ui.visible:
		inventory_bar_ui.refresh()
	if crafting_studio_ui != null and crafting_studio_ui.visible:
		crafting_studio_ui.refresh()
	if cultivation_studio_ui != null and cultivation_studio_ui.panel.visible:
		cultivation_studio_ui.refresh()
	if trade_studio_ui != null and trade_studio_ui.visible:
		trade_studio_ui.refresh()
	if bulletin_board_ui != null and bulletin_board_ui.visible:
		bulletin_board_ui.refresh()
	if studio_hub_ui != null and studio_hub_ui.visible:
		studio_hub_ui.refresh()
	if poi_finder_ui != null and poi_finder_ui.visible:
		poi_finder_ui.refresh()
	if companion_studio_ui != null and companion_studio_ui.visible:
		companion_studio_ui.refresh()
	if crime_justice_ui != null:
		if crime_parsed is Dictionary and crime_justice_ui.has_method("sync_from_hud_data"):
			crime_justice_ui.sync_from_hud_data(crime_parsed)
		else:
			crime_justice_ui.sync_from_hud()
	if character_profile_ui != null:
		character_profile_ui.refresh_if_active()
	if jianghu_studios_ui != null:
		if jianghu_studios_ui.visible:
			jianghu_studios_ui.refresh()
	if world_sect_studios_ui != null and world_sect_studios_ui.visible:
		world_sect_studios_ui.refresh()
	if sect_commander_ui != null:
		var cmd_on: bool = sect_commander_ui.sync_state(screen_mode == ScreenMode.PLAYING)
		if status_ui != null and status_ui.has_method("set_sect_commander_hud"):
			status_ui.set_sect_commander_hud(cmd_on)
	if heaven_court_diyu_ui != null and heaven_court_diyu_ui.visible:
		heaven_court_diyu_ui.refresh()
	if architect_palette_ui != null:
		if architect_palette_ui.visible:
			architect_palette_ui.refresh()
		elif map_renderer != null and map_renderer.architect_preview_tile.x >= 0:
			map_renderer.architect_preview_tile = Vector2i(-1, -1)
	if death_continuity_ui != null:
		death_continuity_ui.refresh()
		if death_continuity_ui.visible:
			if inventory_bar_ui != null:
				inventory_bar_ui.visible = false
			if crafting_studio_ui != null:
				crafting_studio_ui.visible = false
			if cultivation_studio_ui != null:
				cultivation_studio_ui.close_all()
			if trade_studio_ui != null:
				trade_studio_ui.visible = false
			if dialogue_studio_ui != null:
				dialogue_studio_ui.visible = false
			if studio_hub_ui != null:
				studio_hub_ui.visible = false
			if bulletin_board_ui != null:
				bulletin_board_ui.visible = false
			if poi_finder_ui != null:
				poi_finder_ui.visible = false
			if companion_studio_ui != null:
				companion_studio_ui.visible = false
			if jianghu_studios_ui != null:
				jianghu_studios_ui.visible = false
			if world_sect_studios_ui != null:
				world_sect_studios_ui.visible = false
			if heaven_court_diyu_ui != null:
				heaven_court_diyu_ui.visible = false
			if character_profile_ui != null:
				character_profile_ui.visible = false
			if vanity_mirror_ui != null:
				vanity_mirror_ui.visible = false
			if crime_justice_ui != null:
				crime_justice_ui.mode = ""
				crime_justice_ui.visible = false
			if architect_palette_ui != null:
				architect_palette_ui.close_panel()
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
	var vfx_arr = parsed.get("vfx", [])
	if vfx_arr is Array and not vfx_arr.is_empty() and map_renderer != null and map_renderer.has_method("push_vfx_events"):
		map_renderer.push_vfx_events(vfx_arr)
		if sfx != null and sfx.has_method("play_vfx_events"):
			sfx.play_vfx_events(vfx_arr, map_renderer._player_tile_pos)
	var ot: Variant = parsed.get("open_trade", null)
	if ot is Dictionary and trade_studio_ui != null:
		if status_ui != null and status_ui.has_open_floating_menu():
			sim.trigger_ui_action("cancel")
		_close_exclusive_studios(trade_studio_ui)
		trade_studio_ui.is_touch_mode = settings_ui.is_touch_hud_active()
		trade_studio_ui.open_for_vendor(int(ot.get("sid", 0)), str(ot.get("tab", "shop")))
	var od: Variant = parsed.get("open_dialogue_sid", null)
	if od != null and dialogue_studio_ui != null:
		var od_sid := int(od)
		if od_sid > 0:
			if status_ui != null and status_ui.has_open_floating_menu():
				sim.trigger_ui_action("cancel")
			_close_exclusive_studios(dialogue_studio_ui)
			dialogue_studio_ui.open_for_npc(od_sid)
	var os_v: Variant = parsed.get("open_storage_sid", null)
	if os_v != null and inventory_bar_ui != null:
		var osid := int(os_v)
		if osid > 0:
			if status_ui != null and status_ui.has_open_floating_menu():
				sim.trigger_ui_action("cancel")
			inventory_bar_ui.open_storage_chest(osid)
	if bool(parsed.get("open_poi_finder", false)) and poi_finder_ui != null:
		if status_ui != null and status_ui.has_open_floating_menu():
			sim.trigger_ui_action("cancel")
		_close_exclusive_studios(poi_finder_ui)
		poi_finder_ui.open_panel()
	var obb: Variant = parsed.get("open_bulletin_board", null)
	if obb is String and obb != "" and bulletin_board_ui != null:
		if status_ui != null and status_ui.has_open_floating_menu():
			sim.trigger_ui_action("cancel")
		_close_exclusive_studios(bulletin_board_ui)
		bulletin_board_ui.open_panel("board")
	if bool(parsed.get("open_vanity_mirror", false)) and vanity_mirror_ui != null:
		if status_ui != null and status_ui.has_open_floating_menu():
			sim.trigger_ui_action("cancel")
		vanity_mirror_ui.open_mirror()
	var wev: Variant = parsed.get("world_event", null)
	if wev is Dictionary and not wev.is_empty() and world_event_popup_ui != null:
		world_event_popup_ui.is_touch_mode = settings_ui.is_touch_hud_active()
		world_event_popup_ui.present_event(wev)
		if sfx != null:
			sfx.play_cue("scroll_read")


func _notification(what: int) -> void:
	if sfx != null and settings_ui != null:
		if what == NOTIFICATION_APPLICATION_FOCUS_OUT and bool(settings_ui.settings.get("mute_on_unfocus", false)):
			sfx.set_focus_muted(true)
		elif what == NOTIFICATION_APPLICATION_FOCUS_IN:
			sfx.set_focus_muted(false)


func _process(delta: float) -> void:
	if status_ui != null and status_ui.fps_counter_visible:
		_fps_accum += delta
		if _fps_accum >= 0.25:
			_fps_accum = 0.0
			status_ui.update_fps_counter(Engine.get_frames_per_second(), delta * 1000.0)
	if status_ui != null:
		status_ui.tick_toast()
	if screen_mode == ScreenMode.PLAYING and sim != null:
		var step_mult: float = sim.overworld_step_delay_mult()
		var interval: float = settings_ui.repeat_interval() * step_mult
		var blocked := _has_blocking_godot_modal() or sim.blocks_movement_repeat()
		if map_renderer != null:
			map_renderer.paused_by_modal = _has_blocking_godot_modal()
		if held_dir_key != -1 and not blocked:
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

		if held_dpad_cmd != "" and not blocked:
			dpad_hold_timer += delta
			if dpad_hold_timer >= REPEAT_DELAY:
				dpad_repeat_timer += delta
				if dpad_repeat_timer >= interval:
					dpad_repeat_timer = 0.0
					_on_toolbar_action(held_dpad_cmd)

		if not blocked and touch_points.size() == 1 and not _touch_panning and not _touch_pinching and not _long_press_fired and not status_ui.has_open_floating_menu():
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

		if not blocked and sim.is_auto_running():
			var auto_int: float = settings_ui.auto_step_interval() * step_mult
			auto_step_timer += delta
			if auto_step_timer >= auto_int:
				auto_step_timer = 0.0
				sim.step_auto()
		else:
			auto_step_timer = 0.0

		if sim.revision() != drawn_ui_revision:
			_refresh()
		var now_heavy := _has_any_overlay_for_tutorial()
		if now_heavy != _last_heavy_overlay:
			_last_heavy_overlay = now_heavy
			if status_ui != null and status_ui.tutorial_hud_ctrl != null:
				var tips_on := bool(settings_ui.settings.get("smart_dao_tips", true)) if settings_ui != null else true
				status_ui.tutorial_hud_ctrl.update_overlay_state(now_heavy, tips_on)
			if tutorial_guide_overlay != null:
				tutorial_guide_overlay.tick(0.0)
		if tutorial_guide_overlay != null:
			tutorial_guide_overlay.tick(delta)
		if _scene_fade_t > 0.0 and _scene_fade_rect != null:
			_scene_fade_t = maxf(0.0, _scene_fade_t - delta)
			var a := (_scene_fade_t / 0.16) * 0.48
			_scene_fade_rect.color = Color(0.04, 0.05, 0.08, a)
			if _scene_fade_t <= 0.0:
				_scene_fade_rect.visible = false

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


func _has_any_overlay_for_tutorial() -> bool:
	var ext_open: bool = _has_blocking_godot_modal() or (inventory_bar_ui != null and inventory_bar_ui.visible and inventory_bar_ui.split_mode)
	if ext_open:
		return true
	if status_ui == null:
		return false
	return (
		(status_ui.modal_panel != null and status_ui.modal_panel.visible)
		or (status_ui.profile_panel != null and status_ui.profile_panel.visible)
		or (status_ui.end_panel != null and status_ui.end_panel.visible)
		or (status_ui.world_atlas_panel != null and status_ui.world_atlas_panel.visible)
		or (status_ui.compendium_panel != null and status_ui.compendium_panel.visible)
		or (status_ui.save_mgr_panel != null and status_ui.save_mgr_panel.visible)
	)


func _cheat_matches_tail(prefix_len: int) -> bool:
	if _cheat_key_history.size() < prefix_len:
		return false
	var start := _cheat_key_history.size() - prefix_len
	for i in range(prefix_len):
		if _cheat_key_history[start + i] != DEV_CHEAT_SEQ[i]:
			return false
	return true


func _unlock_dev_sandbox_via_cheat() -> void:
	_enable_dev_sandbox_arg = true
	if title_char_ui != null:
		title_char_ui.set_dev_sandbox_enabled(true)
	if settings_ui != null:
		settings_ui.set_dev_sandbox_enabled(true)
	if sfx != null:
		sfx.play_cue("breakthrough")
	if screen_mode == ScreenMode.PLAYING:
		if status_ui != null:
			status_ui.show_toast("Dev Sandbox Unlocked! Press F12 anytime to toggle.", "breakthrough")
		if dev_sandbox_ui != null:
			dev_sandbox_ui.open_panel()
	else:
		if status_ui != null:
			status_ui.visible = true
			status_ui.show_toast("Dev Sandbox Unlocked! Click Dev Playtest Arena or press F12.", "breakthrough")
		if title_char_ui != null and title_char_ui.title_meta != null:
			title_char_ui.title_meta.text = "DEV SANDBOX UNLOCKED  |  Press F12 or click Dev Playtest Arena"


func _input(event: InputEvent) -> void:
	if not (event is InputEventKey and event.pressed and not event.echo):
		return
	if event.ctrl_pressed or event.alt_pressed or event.meta_pressed:
		return
	var fowner := get_viewport().gui_get_focus_owner()
	if fowner != null and fowner.is_visible_in_tree() and (fowner is LineEdit or fowner is TextEdit):
		return
	var k: int = KEY_ENTER if event.keycode == KEY_KP_ENTER else int(event.keycode)
	if k == KEY_ENTER and _cheat_matches_tail(10):
		_cheat_key_history.clear()
		get_viewport().set_input_as_handled()
		_unlock_dev_sandbox_via_cheat()
		return
	_cheat_key_history.append(k)
	while _cheat_key_history.size() > 10:
		_cheat_key_history.pop_front()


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

	if event is InputEventKey and event.pressed and not event.echo and event.keycode == KEY_F12 and _enable_dev_sandbox_arg:
		if screen_mode != ScreenMode.PLAYING:
			_launch_dev_arena_from_title()
		elif dev_sandbox_ui != null:
			dev_sandbox_ui.toggle_open()
		get_viewport().set_input_as_handled()
		return

	if settings_ui.panel.visible:
		if event is InputEventKey and event.pressed and not event.echo and (event.keycode == KEY_ESCAPE or (event.keycode == KEY_BRACKETLEFT and settings_ui.active_tab == settings_ui.MODS_TAB_IDX)):
			settings_ui.panel.visible = false
			get_viewport().set_input_as_handled()
		return

	if status_ui.save_mgr_panel != null and status_ui.save_mgr_panel.visible:
		if event is InputEventKey and event.pressed and not event.echo and event.keycode == KEY_ESCAPE:
			status_ui.close_save_manager()
			get_viewport().set_input_as_handled()
		return

	if status_ui.compendium_panel != null and status_ui.compendium_panel.visible and status_ui.title_modal_kind == "controls_direct":
		if event is InputEventKey and event.pressed and not event.echo and (event.keycode == KEY_ESCAPE or event.keycode == KEY_F1 or (event.keycode == KEY_SLASH and event.shift_pressed)):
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
					if title_char_ui.char_wizard != null and title_char_ui.char_wizard.same_world_mode:
						title_char_ui.char_wizard.same_world_mode = false
						title_char_ui.char_wizard.same_world_retire = false
						title_char_ui.char_wizard.same_world_skip_years = 0
						_cancel_same_world_wizard()
					else:
						_show_title_screen()
			elif (event.keycode == KEY_F1 or (event.keycode == KEY_SLASH and event.shift_pressed)) and screen_mode == ScreenMode.TITLE:
				if (status_ui.modal_panel.visible or (status_ui.compendium_panel != null and status_ui.compendium_panel.visible)) and status_ui.title_modal_kind == "controls":
					status_ui.close_modal(false)
				else:
					status_ui.open_title_modal("controls")
		return

	if sim == null:
		return
	var vp := get_viewport().get_visible_rect().size
	if not (event is InputEventKey) and _has_blocking_godot_modal():
		if not touch_points.is_empty():
			touch_points.clear()
			_touch_panning = false
			_touch_pinching = false
		if map_renderer != null and not map_renderer.long_press_preview.is_empty():
			map_renderer.long_press_preview = {}
		return
	if event is InputEventMagnifyGesture:
		map_renderer.set_zoom_continuous(map_renderer.camera.zoom.x * event.factor)
		return
	if event is InputEventPanGesture:
		map_renderer.pan_camera_screen_delta(-event.delta * 16.0)
		status_ui.set_camera_panned(map_renderer.camera_pan_offset.length() > 24.0)
		return
	if event is InputEventScreenTouch:
		_last_touch_ms = Time.get_ticks_msec()
		if _is_dragging_any_window():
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
		if _is_dragging_any_window():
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
		if int(event.device) == InputEvent.DEVICE_ID_EMULATION or Time.get_ticks_msec() - _last_touch_ms < 350:
			return
		var m := get_viewport().get_mouse_position()
		var t: Vector2i = map_renderer.world_tile_under_mouse()
		if architect_palette_ui != null and architect_palette_ui.visible and not _has_blocking_godot_modal():
			if architect_palette_ui.is_point_over_panel(m):
				map_renderer.architect_preview_tile = Vector2i(-1, -1)
			else:
				architect_palette_ui.set_hover_tile(t.x, t.y)
				map_renderer.architect_preview_tile = t
				map_renderer.architect_preview_valid = architect_palette_ui.preview_valid
			map_renderer.redraw_overlay()
		sim.mouse_move(m.x, m.y, t.x, t.y)
		if bool(settings_ui.settings.show_hover_tooltip) and t != last_hover_tile:
			last_hover_tile = t
			map_renderer.hovered_tile = t
			map_renderer.redraw_overlay()
			status_ui.set_hover_text(sim.hover_summary(t.x, t.y))
		return
	if event is InputEventMouseButton and event.pressed:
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
			if architect_palette_ui != null and architect_palette_ui.visible and not _has_blocking_godot_modal():
				if not architect_palette_ui.is_point_over_panel(m):
					if event.button_index == MOUSE_BUTTON_LEFT:
						var at: Vector2i = map_renderer.world_tile_under_mouse()
						architect_palette_ui.paint_at_tile(at.x, at.y)
						_refresh()
						return
					else:
						architect_palette_ui.close_panel()
						_refresh()
						return
			var t: Vector2i = map_renderer.world_tile_under_mouse()
			sim.mouse_click(event.button_index == MOUSE_BUTTON_LEFT, m.x, m.y, t.x, t.y, vp.x, vp.y)
			return

	if death_continuity_ui != null and death_continuity_ui.visible:
		if event is InputEventKey and event.pressed and not event.echo and event.keycode == KEY_F3 and not death_continuity_ui.load_btn.disabled:
			death_continuity_ui.load_quicksave_requested.emit()
		get_viewport().set_input_as_handled()
		return

	if event is InputEventKey:
		if not event.pressed:
			if int(event.keycode) == held_dir_key:
				held_dir_key = -1
			return
		if event.echo:
			return
		if vanity_mirror_ui != null and vanity_mirror_ui.visible:
			if event.keycode == KEY_ESCAPE:
				vanity_mirror_ui.close_panel()
				get_viewport().set_input_as_handled()
			return
		if character_profile_ui != null and character_profile_ui.visible:
			if character_profile_ui.handle_key(event.keycode):
				get_viewport().set_input_as_handled()
			return
		var key: int = event.keycode
		if key == KEY_ESCAPE and status_ui != null and (
			(status_ui.world_atlas_panel != null and status_ui.world_atlas_panel.visible)
			or (status_ui.compendium_panel != null and status_ui.compendium_panel.visible)
			or (status_ui.profile_panel != null and status_ui.profile_panel.visible)
			or (status_ui.modal_panel != null and status_ui.modal_panel.visible)
			or status_ui.has_open_floating_menu()
		):
			sim.key_input(KEY_ESCAPE, false)
			get_viewport().set_input_as_handled()
			return
		if event.alt_pressed and key >= KEY_1 and key <= KEY_4:
			_on_toolbar_action("item_quickbar:%d" % (key - KEY_1))
			get_viewport().set_input_as_handled()
			return
		if key == KEY_ESCAPE:
			if world_sect_studios_ui != null and world_sect_studios_ui.visible:
				world_sect_studios_ui.close_panel()
				get_viewport().set_input_as_handled()
				return
			if heaven_court_diyu_ui != null and heaven_court_diyu_ui.visible:
				heaven_court_diyu_ui.close_panel()
				get_viewport().set_input_as_handled()
				return
			if jianghu_studios_ui != null and jianghu_studios_ui.visible:
				jianghu_studios_ui.close_panel()
				get_viewport().set_input_as_handled()
				return
			if sect_commander_ui != null and sect_commander_ui.gov_panel != null and sect_commander_ui.gov_panel.visible:
				sect_commander_ui.gov_panel.visible = false
				sect_commander_ui._active_win = ""
				get_viewport().set_input_as_handled()
				return
			if dev_sandbox_ui != null and dev_sandbox_ui.visible:
				dev_sandbox_ui.visible = false
				get_viewport().set_input_as_handled()
				return
			if architect_palette_ui != null and architect_palette_ui.visible:
				architect_palette_ui.close_panel()
				get_viewport().set_input_as_handled()
				return
			if bulletin_board_ui != null and bulletin_board_ui.visible:
				bulletin_board_ui.close_panel()
				get_viewport().set_input_as_handled()
				return
			if poi_finder_ui != null and poi_finder_ui.visible:
				poi_finder_ui.close_panel()
				get_viewport().set_input_as_handled()
				return
			if cultivation_studio_ui != null and cultivation_studio_ui.scene_panel != null and cultivation_studio_ui.scene_panel.visible:
				cultivation_studio_ui.dismiss_scene_popup()
				get_viewport().set_input_as_handled()
				return
			if world_event_popup_ui != null and world_event_popup_ui.visible:
				world_event_popup_ui.dismiss_escape()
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
			if crime_justice_ui != null and crime_justice_ui.visible:
				crime_justice_ui.close_panel()
				get_viewport().set_input_as_handled()
				return
			if companion_studio_ui != null and companion_studio_ui.visible:
				companion_studio_ui.close_panel()
				get_viewport().set_input_as_handled()
				return
			if crafting_studio_ui != null and crafting_studio_ui.visible:
				crafting_studio_ui.visible = false
				get_viewport().set_input_as_handled()
				return
			if cultivation_studio_ui != null and cultivation_studio_ui.panel.visible:
				cultivation_studio_ui.panel.visible = false
				if not cultivation_studio_ui.scene_panel.visible:
					cultivation_studio_ui.visible = false
				get_viewport().set_input_as_handled()
				return
			if inventory_bar_ui != null and inventory_bar_ui.visible and not status_ui.has_open_floating_menu():
				inventory_bar_ui._close_drawer()
				if sfx != null:
					sfx.play_cue("ui_click")
				get_viewport().set_input_as_handled()
				return
		if not event.ctrl_pressed and not event.alt_pressed and not event.meta_pressed:
			var fowner_hot := get_viewport().gui_get_focus_owner()
			if fowner_hot != null and fowner_hot.is_visible_in_tree() and (fowner_hot is LineEdit or fowner_hot is TextEdit):
				return
			var modal_lock: bool = (
				(world_event_popup_ui != null and world_event_popup_ui.visible)
				or (crime_justice_ui != null and crime_justice_ui.visible)
				or (dialogue_studio_ui != null and dialogue_studio_ui.visible)
				or (trade_studio_ui != null and trade_studio_ui.visible)
				or (cultivation_studio_ui != null and cultivation_studio_ui.scene_panel != null and cultivation_studio_ui.scene_panel.visible)
			)
			if modal_lock:
				get_viewport().set_input_as_handled()
				return
			if key == KEY_BACKSPACE and poi_finder_ui != null:
				if not poi_finder_ui.visible:
					_close_exclusive_studios(poi_finder_ui)
				poi_finder_ui.toggle_open()
				_refresh()
				get_viewport().set_input_as_handled()
				return
			if key == KEY_I and not event.shift_pressed and inventory_bar_ui != null and not status_ui.has_open_floating_menu():
				inventory_bar_ui.toggle_open()
				_refresh()
				get_viewport().set_input_as_handled()
				return
			if key == KEY_R and crafting_studio_ui != null and not status_ui.has_open_floating_menu():
				if not crafting_studio_ui.visible:
					_close_exclusive_studios(crafting_studio_ui)
				crafting_studio_ui.toggle_open()
				_refresh()
				get_viewport().set_input_as_handled()
				return
			if key == KEY_V and cultivation_studio_ui != null and not status_ui.has_open_floating_menu():
				if not cultivation_studio_ui.panel.visible:
					_close_exclusive_studios(cultivation_studio_ui)
				cultivation_studio_ui.toggle_open()
				_refresh()
				get_viewport().set_input_as_handled()
				return
			if studio_hub_ui != null and not status_ui.has_open_floating_menu():
				var vi_on := bool(settings_ui.settings.get("vi_keys", false))
				if key == KEY_J and (event.shift_pressed or not vi_on):
					if bulletin_board_ui != null:
						if not bulletin_board_ui.visible:
							_close_exclusive_studios(bulletin_board_ui)
						bulletin_board_ui.toggle_open()
					else:
						_close_exclusive_studios(studio_hub_ui)
						studio_hub_ui.open_hub("quests", "active")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_F6 and world_sect_studios_ui != null:
					status_ui.reveal_studio_on_hotkey("sect")
					if not (world_sect_studios_ui.visible and world_sect_studios_ui.active_tab == "sect"):
						_close_exclusive_studios(world_sect_studios_ui)
					world_sect_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
					world_sect_studios_ui.toggle_tab("sect")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_F9 and architect_palette_ui != null:
					architect_palette_ui.toggle_open()
					_refresh()
					get_viewport().set_input_as_handled()
					return
				if (key == KEY_F4 or (key == KEY_C and event.shift_pressed)) and companion_studio_ui != null:
					status_ui.reveal_studio_on_hotkey("party")
					if companion_studio_ui.visible:
						companion_studio_ui.close_panel()
					else:
						_close_exclusive_studios(companion_studio_ui)
						companion_studio_ui.open_panel(0)
					get_viewport().set_input_as_handled()
					return
				if key == KEY_L and (event.shift_pressed or not vi_on) and jianghu_studios_ui != null:
					status_ui.reveal_studio_on_hotkey("jianghu")
					if not (jianghu_studios_ui.visible and jianghu_studios_ui.active_tab == "tianji"):
						_close_exclusive_studios(jianghu_studios_ui)
					jianghu_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
					jianghu_studios_ui.toggle_tab("tianji")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_F8 and jianghu_studios_ui != null:
					status_ui.reveal_studio_on_hotkey("jianghu")
					if not (jianghu_studios_ui.visible and jianghu_studios_ui.active_tab == "nemeses"):
						_close_exclusive_studios(jianghu_studios_ui)
					jianghu_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
					jianghu_studios_ui.toggle_tab("nemeses")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_W and event.shift_pressed and world_sect_studios_ui != null:
					if not (world_sect_studios_ui.visible and world_sect_studios_ui.active_tab == "wars"):
						_close_exclusive_studios(world_sect_studios_ui)
					world_sect_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
					world_sect_studios_ui.toggle_tab("wars")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_I and event.shift_pressed and world_sect_studios_ui != null:
					status_ui.reveal_studio_on_hotkey("world")
					if not (world_sect_studios_ui.visible and world_sect_studios_ui.active_tab == "empire"):
						_close_exclusive_studios(world_sect_studios_ui)
					world_sect_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
					world_sect_studios_ui.toggle_tab("empire")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_F7:
					_close_exclusive_studios(studio_hub_ui)
					studio_hub_ui.open_hub("world", "chronicles")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_E and event.shift_pressed and world_sect_studios_ui != null:
					if not (world_sect_studios_ui.visible and world_sect_studios_ui.active_tab == "ecology"):
						_close_exclusive_studios(world_sect_studios_ui)
					world_sect_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
					world_sect_studios_ui.toggle_tab("ecology")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_U and heaven_court_diyu_ui != null:
					status_ui.reveal_studio_on_hotkey("heaven")
					var utab := "court" if event.shift_pressed else "planes"
					if not (heaven_court_diyu_ui.visible and heaven_court_diyu_ui.active_tab == utab):
						_close_exclusive_studios(heaven_court_diyu_ui)
					heaven_court_diyu_ui.is_touch_mode = settings_ui.is_touch_hud_active()
					heaven_court_diyu_ui.toggle_tab(utab)
					get_viewport().set_input_as_handled()
					return
				if key == KEY_BRACKETRIGHT and heaven_court_diyu_ui != null:
					if not (heaven_court_diyu_ui.visible and heaven_court_diyu_ui.active_tab == "diyu"):
						_close_exclusive_studios(heaven_court_diyu_ui)
					heaven_court_diyu_ui.is_touch_mode = settings_ui.is_touch_hud_active()
					heaven_court_diyu_ui.toggle_tab("diyu")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_N and (event.shift_pressed or (not vi_on and sim.is_normal_input_mode())) and jianghu_studios_ui != null:
					if not (jianghu_studios_ui.visible and jianghu_studios_ui.active_tab == "natal"):
						_close_exclusive_studios(jianghu_studios_ui)
					jianghu_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
					jianghu_studios_ui.toggle_tab("natal")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_P and event.shift_pressed and jianghu_studios_ui != null:
					if not (jianghu_studios_ui.visible and jianghu_studios_ui.active_tab == "physician"):
						_close_exclusive_studios(jianghu_studios_ui)
					jianghu_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
					jianghu_studios_ui.toggle_tab("physician")
					get_viewport().set_input_as_handled()
					return
				if key == KEY_T and not event.shift_pressed and sim.is_normal_input_mode() and jianghu_studios_ui != null:
					if not (jianghu_studios_ui.visible and jianghu_studios_ui.active_tab == "clan"):
						_close_exclusive_studios(jianghu_studios_ui)
					jianghu_studios_ui.is_touch_mode = settings_ui.is_touch_hud_active()
					jianghu_studios_ui.toggle_tab("clan")
					get_viewport().set_input_as_handled()
					return
			if key == KEY_B and event.shift_pressed and cultivation_studio_ui != null and not status_ui.has_open_floating_menu():
				if not cultivation_studio_ui.panel.visible:
					_close_exclusive_studios(cultivation_studio_ui)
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
		if _has_blocking_godot_modal():
			get_viewport().set_input_as_handled()
			return
		if _is_dir_keycode(key):
			held_dir_key = key
			hold_timer = 0.0
			repeat_timer = 0.0
		sim.key_input(key, event.shift_pressed)


func _is_dir_keycode(key: int) -> bool:
	if BASE_DIR_KEYCODES.has(key):
		return true
	return settings_ui != null and bool(settings_ui.settings.get("vi_keys", false)) and VI_DIR_KEYCODES.has(key)
