extends Node2D
## Xianlu's Godot front-end.
## All rules live in `sim_core` and all UI/input state lives in `frontend` via `XianluSim`.
## This script renders tiles/sprites with the active biome's 32-color palette shader,
## provides the Title Screen, Character Creation, Settings, and Quick-Action HUD toolbar,
## and forwards keyboard/mouse events.
##
## CLI args after `--`: `--seed=<n>`, `--biome=<id>`, `--mods=<dir>`, `--screenshot=<png>`,
## `--screen=title|charcreate|settings|controls|game`, `--skip-title`, `--permadeath`, `--load`, `--profile`.

const TILE := 48
const REPEAT_DELAY := 0.24
const SETTINGS_PATH := "user://settings.cfg"
const ZOOM_STEPS := [0.5, 0.75, 1.0, 1.5, 2.0]
const FONT_SCALES := [0.9, 1.0, 1.15]
const REPEAT_INTERVALS := [0.11, 0.075, 0.045]
const AUTO_STEP_INTERVALS := [0.055, 0.030, 0.015]

const DIR_KEYCODES := [
	KEY_W, KEY_UP, KEY_K, KEY_KP_8,
	KEY_S, KEY_DOWN, KEY_J, KEY_KP_2,
	KEY_A, KEY_LEFT, KEY_H, KEY_KP_4,
	KEY_D, KEY_RIGHT, KEY_L, KEY_KP_6,
	KEY_Q, KEY_Y, KEY_KP_7,
	KEY_E, KEY_U, KEY_KP_9,
	KEY_Z, KEY_B, KEY_KP_1,
	KEY_C, KEY_N, KEY_KP_3,
]

enum ScreenMode { TITLE, CHAR_CREATE, PLAYING }

var sim: XianluSim
var mods_dir := ""
var screen_mode: int = ScreenMode.TITLE
var palette := PackedColorArray()
var roles := {}
var index_textures := {}  # "key|tags" -> ImageTexture (or null)

var drawn_sim_revision := -1
var drawn_ui_revision := -1
var drawn_biome := ""
var last_modal_title := ""
var last_profile_title := ""
var last_profile_tab := -1
var last_hover_tile := Vector2i(-999, -999)

var tiles := PackedByteArray()
var visible_cells := PackedByteArray()
var map_size := Vector2i.ZERO
var entities: Array[Dictionary] = []
var overlays: Array[Dictionary] = []

var floor_tex: Texture2D
var wall_tex: Texture2D
var stairs_down_tex: Texture2D
var stairs_up_tex: Texture2D

var map_sprites: MapSpriteLayer
var map_overlay: MapOverlayLayer
var camera: Camera2D
var ui_layer: CanvasLayer

# Gameplay HUD containers
var top_panel: PanelContainer
var hud_label: Label
var help_label: Label
var info_label: Label
var hover_label: Label
var toolbar_box: HFlowContainer
var toolbar_buttons: Array[Dictionary] = []

var bottom_panel: PanelContainer
var log_label: Label

var menu_panel: PanelContainer
var menu_box: VBoxContainer
var menu_rows: Array[PanelContainer] = []

var inv_panel: PanelContainer
var inv_box: VBoxContainer

var profile_panel: PanelContainer
var profile_frame: PanelContainer
var profile_portrait: TextureRect
var profile_no_portrait: Label
var profile_title: Label
var profile_probe_btn: Button
var profile_tabs_box: HFlowContainer
var profile_tab_btns: Array[Button] = []
var profile_gauges_box: GridContainer
var profile_gauge_cells: Array[Dictionary] = []
var profile_scroll: ScrollContainer
var profile_lines_box: VBoxContainer
var profile_footer: Label
var profile_close_btn: Button

var end_panel: PanelContainer
var end_title: Label
var end_lines_box: VBoxContainer
var end_footer: Label
var end_load_btn: Button
var end_title_btn: Button

var modal_panel: PanelContainer
var modal_title: Label
var modal_scroll: ScrollContainer
var modal_lines_box: VBoxContainer
var modal_footer: Label
var modal_close_btn: Button

# Title Screen
var title_backdrop: ColorRect
var title_panel: PanelContainer
var title_heading: Label
var title_sub: Label
var title_meta: Label
var title_btn_continue: Button
var title_save_lbl: Label
var title_btn_new: Button
var title_btn_sect: Button
var title_btn_controls: Button
var title_btn_settings: Button
var title_btn_mods: Button
var title_btn_quit: Button

# Character Creation Screen
var char_panel: PanelContainer
var char_title_lbl: Label
var char_portrait_frame: PanelContainer
var char_portrait_tex: TextureRect
var char_summary_panel: PanelContainer
var char_summary_lbl: Label
var char_name_edit: LineEdit
var char_sex_opt: OptionButton
var char_age_lbl: Label
var char_age_dec_btn: Button
var char_age_inc_btn: Button
var char_bg_opt: OptionButton
var char_root_opt: OptionButton
var char_trait1_opt: OptionButton
var char_trait2_opt: OptionButton
var char_phys_opt: OptionButton
var char_mode_opt: OptionButton
var char_death_opt: OptionButton
var char_seed_edit: LineEdit
var char_roll_face_btn: Button
var char_roll_all_btn: Button
var char_roll_name_btn: Button
var char_roll_seed_btn: Button
var char_back_btn: Button
var char_start_btn: Button
var char_all_buttons: Array[Button] = []
var char_all_labels: Array[Label] = []

var char_options_data: Dictionary = {}
var char_age := 19
var char_portrait_seed := 1
var char_world_seed := 42

# Settings Overlay
var settings_panel: PanelContainer
var settings_title_lbl: Label
var settings_win_opt: OptionButton
var settings_font_opt: OptionButton
var settings_zoom_opt: OptionButton
var settings_repeat_opt: OptionButton
var settings_sfx_opt: OptionButton
var settings_hp_chk: CheckButton
var settings_bar_chk: CheckButton
var settings_hover_chk: CheckButton
var settings_perma_chk: CheckButton
var settings_close_btn: Button
var settings_labels: Array[Label] = []

var settings := {
	"window_mode": 0,
	"font_scale": 1,
	"default_zoom_idx": 2,
	"repeat_speed": 1,
	"show_health_bars": true,
	"show_toolbar": true,
	"show_hover_tooltip": true,
	"default_permadeath": false,
	"sfx_volume": 2,
}

# Pre-game modal state (Controls / Mod Report opened from Title Screen)
var title_modal_kind := ""

var sfx: Node
var shader_mat: ShaderMaterial
var screenshot_path := ""
var frames := 0
var held_dir_key := -1
var hold_timer := 0.0
var repeat_timer := 0.0
var auto_step_timer := 0.0
var zoom_idx := 2


class MapSpriteLayer extends Node2D:
	var main: Node2D
	func _draw() -> void:
		if main != null:
			main._draw_sprites(self)


class MapOverlayLayer extends Node2D:
	var main: Node2D
	func _draw() -> void:
		if main != null:
			main._draw_overlay(self)


func _ready() -> void:
	texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	var seed := int(Time.get_unix_time_from_system())
	var biome := ""
	var permadeath := false
	var load_save := false
	var open_profile := false
	var profile_tab_arg := -1
	var skip_title := false
	var screen_arg := ""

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
		elif arg == "--skip-title":
			skip_title = true
		elif arg == "--permadeath":
			permadeath = true
		elif arg == "--load":
			load_save = true
		elif arg == "--profile":
			open_profile = true
		elif arg.begins_with("--profile-tab="):
			profile_tab_arg = int(arg.trim_prefix("--profile-tab="))
		elif arg == "--profile-tab" and idx + 1 < args.size():
			idx += 1
			profile_tab_arg = int(args[idx])
		idx += 1

	if mods_dir == "":
		var res_root := ProjectSettings.globalize_path("res://")
		var packaged_mods := res_root.path_join("mods").simplify_path()
		var exe_mods := OS.get_executable_path().get_base_dir().path_join("mods").simplify_path()
		var dev_mods := res_root.path_join("../../mods").simplify_path()
		if DirAccess.dir_exists_absolute(packaged_mods.path_join("core")):
			mods_dir = packaged_mods
		elif DirAccess.dir_exists_absolute(exe_mods.path_join("core")):
			mods_dir = exe_mods
		else:
			mods_dir = dev_mods

	_load_settings()
	_build_layers_and_ui()
	_apply_settings(false)

	sim = XianluSim.new()
	var preload_err := sim.preload_mods(mods_dir)
	if preload_err != "":
		push_error("Could not load Xianlu mods (%s): %s" % [mods_dir, preload_err])
		_show_title_screen()
		title_meta.text = "Startup error: %s" % preload_err
		return

	_populate_char_create_options()
	char_world_seed = maxi(1, abs(seed))

	var direct_to_game := load_save or open_profile or biome != "" or skip_title or screen_arg == "game" or (screenshot_path != "" and screen_arg == "")
	if direct_to_game:
		var err := sim.configure(mods_dir, seed, biome, permadeath or bool(settings.default_permadeath), load_save, open_profile)
		if err != "":
			push_error("Could not start Xianlu (mods=%s): %s" % [mods_dir, err])
			_show_title_screen()
			title_meta.text = "Startup error: %s" % err
			return
		_enter_playing()
		if profile_tab_arg >= 0:
			sim.trigger_ui_action("profile_tab:%d" % profile_tab_arg)
			_refresh()
	else:
		_show_title_screen()
		if screen_arg == "charcreate":
			_open_char_create(false)
		elif screen_arg == "settings":
			_open_settings()
		elif screen_arg == "controls":
			_open_title_modal("controls")


# ---------------------------------------------------------------------------
# UI Construction
# ---------------------------------------------------------------------------

func _build_layers_and_ui() -> void:
	sfx = load("res://sfx.gd").new()
	add_child(sfx)

	shader_mat = ShaderMaterial.new()
	shader_mat.shader = load("res://palette.gdshader")

	map_sprites = MapSpriteLayer.new()
	map_sprites.main = self
	map_sprites.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	map_sprites.material = shader_mat
	add_child(map_sprites)

	map_overlay = MapOverlayLayer.new()
	map_overlay.main = self
	map_overlay.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	add_child(map_overlay)

	camera = Camera2D.new()
	add_child(camera)

	ui_layer = CanvasLayer.new()
	add_child(ui_layer)

	_build_gameplay_hud()
	_build_title_screen()
	_build_char_create_screen()
	_build_settings_panel()
	ui_layer.move_child(modal_panel, -1)
	ui_layer.move_child(settings_panel, -1)


func _build_gameplay_hud() -> void:
	# Top HUD bar
	top_panel = _make_panel()
	top_panel.anchor_right = 1.0
	top_panel.offset_left = 8
	top_panel.offset_top = 8
	top_panel.offset_right = -8
	ui_layer.add_child(top_panel)
	var top_vbox := VBoxContainer.new()
	top_vbox.add_theme_constant_override("separation", 3)
	top_panel.add_child(top_vbox)
	hud_label = _make_label(16)
	help_label = _make_label(13)
	info_label = _make_label(14)
	hover_label = _make_label(13)
	hover_label.visible = false
	top_vbox.add_child(hud_label)
	top_vbox.add_child(help_label)
	top_vbox.add_child(info_label)
	top_vbox.add_child(hover_label)

	toolbar_box = HFlowContainer.new()
	toolbar_box.add_theme_constant_override("h_separation", 6)
	toolbar_box.add_theme_constant_override("v_separation", 4)
	top_vbox.add_child(toolbar_box)
	var defs := [
		["Inv (i)", "inventory", false],
		["Cult (v)", "cultivation", false],
		["Med (m)", "meditate", false],
		["Craft (r)", "crafting", false],
		["Profile (f)", "profile", false],
		["Clan (t)", "family", false],
		["Overworld (Tab)", "overworld", false],
		["Sect (F6)", "sect", false],
		["Court (])", "court", false],
		["Chronicles (F7)", "chronicles", false],
		["Controls (?)", "controls", true],
		["Save (F2)", "save", false],
		["Settings", "settings", false],
		["Title", "title", false],
	]
	for item in defs:
		var lbl: String = str(item[0])
		var act: String = str(item[1])
		var accent: bool = bool(item[2])
		var btn := _make_button(lbl, 12, accent)
		btn.focus_mode = Control.FOCUS_NONE
		btn.pressed.connect(func() -> void: _on_toolbar_action(act))
		toolbar_box.add_child(btn)
		toolbar_buttons.append({"btn": btn, "accent": accent})

	# Bottom log bar
	bottom_panel = _make_panel()
	bottom_panel.anchor_top = 1.0
	bottom_panel.anchor_bottom = 1.0
	bottom_panel.anchor_right = 1.0
	bottom_panel.offset_left = 8
	bottom_panel.offset_top = -170
	bottom_panel.offset_right = -8
	bottom_panel.offset_bottom = -8
	ui_layer.add_child(bottom_panel)
	log_label = _make_label(14)
	bottom_panel.add_child(log_label)

	# Floating context menu
	menu_panel = _make_panel()
	menu_panel.visible = false
	ui_layer.add_child(menu_panel)
	menu_box = VBoxContainer.new()
	menu_box.add_theme_constant_override("separation", 0)
	menu_panel.add_child(menu_box)

	# Inventory panel
	inv_panel = _make_panel()
	inv_panel.visible = false
	ui_layer.add_child(inv_panel)
	inv_box = VBoxContainer.new()
	inv_box.add_theme_constant_override("separation", 0)
	inv_panel.add_child(inv_box)

	# Profile / Status window (6-tab Elin style with ScrollContainer & Visual Gauges)
	profile_panel = _make_panel(12)
	profile_panel.visible = false
	profile_panel.anchor_left = 0.06
	profile_panel.anchor_right = 0.94
	profile_panel.anchor_top = 0.09
	profile_panel.anchor_bottom = 0.89
	ui_layer.add_child(profile_panel)
	var phbox := HBoxContainer.new()
	phbox.add_theme_constant_override("separation", 18)
	profile_panel.add_child(phbox)

	profile_frame = _make_panel()
	profile_frame.custom_minimum_size = Vector2(204, 204)
	profile_frame.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	phbox.add_child(profile_frame)
	var pcenter := CenterContainer.new()
	profile_frame.add_child(pcenter)
	profile_portrait = TextureRect.new()
	profile_portrait.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	profile_portrait.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	profile_portrait.custom_minimum_size = Vector2(192, 192)
	pcenter.add_child(profile_portrait)
	profile_no_portrait = _make_label(14)
	profile_no_portrait.text = "(no likeness)"
	pcenter.add_child(profile_no_portrait)

	var pvbox := VBoxContainer.new()
	pvbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	pvbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	pvbox.add_theme_constant_override("separation", 6)
	phbox.add_child(pvbox)

	var phead := HBoxContainer.new()
	phead.add_theme_constant_override("separation", 8)
	pvbox.add_child(phead)
	profile_title = _make_label(20)
	profile_title.autowrap_mode = TextServer.AUTOWRAP_OFF
	profile_title.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	profile_title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	phead.add_child(profile_title)
	profile_probe_btn = _make_button("Probe Aura (P)", 13, true)
	profile_probe_btn.focus_mode = Control.FOCUS_NONE
	profile_probe_btn.visible = false
	profile_probe_btn.pressed.connect(func() -> void:
		if sim != null:
			sim.trigger_ui_action("profile_probe")
	)
	phead.add_child(profile_probe_btn)
	profile_close_btn = _make_button("Close (Esc)", 13, false)
	profile_close_btn.focus_mode = Control.FOCUS_NONE
	profile_close_btn.pressed.connect(func() -> void:
		if sim != null:
			sim.key_input(KEY_ESCAPE, false)
	)
	phead.add_child(profile_close_btn)

	profile_tabs_box = HFlowContainer.new()
	profile_tabs_box.add_theme_constant_override("h_separation", 6)
	profile_tabs_box.add_theme_constant_override("v_separation", 4)
	pvbox.add_child(profile_tabs_box)

	profile_gauges_box = GridContainer.new()
	profile_gauges_box.columns = 2
	profile_gauges_box.add_theme_constant_override("h_separation", 14)
	profile_gauges_box.add_theme_constant_override("v_separation", 6)
	profile_gauges_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	pvbox.add_child(profile_gauges_box)

	profile_scroll = ScrollContainer.new()
	profile_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	profile_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	pvbox.add_child(profile_scroll)
	profile_lines_box = VBoxContainer.new()
	profile_lines_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	profile_lines_box.add_theme_constant_override("separation", 3)
	profile_scroll.add_child(profile_lines_box)

	profile_footer = _make_label(13)
	pvbox.add_child(profile_footer)

	# End screen overlay
	end_panel = _make_panel(14)
	end_panel.visible = false
	end_panel.anchor_left = 0.22
	end_panel.anchor_right = 0.78
	end_panel.anchor_top = 0.24
	ui_layer.add_child(end_panel)
	var evbox := VBoxContainer.new()
	evbox.alignment = BoxContainer.ALIGNMENT_CENTER
	evbox.add_theme_constant_override("separation", 8)
	end_panel.add_child(evbox)
	end_title = _make_label(28)
	end_title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	evbox.add_child(end_title)
	end_lines_box = VBoxContainer.new()
	end_lines_box.add_theme_constant_override("separation", 4)
	evbox.add_child(end_lines_box)
	end_footer = _make_label(14)
	end_footer.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	evbox.add_child(end_footer)
	var ebtns := HBoxContainer.new()
	ebtns.alignment = BoxContainer.ALIGNMENT_CENTER
	ebtns.add_theme_constant_override("separation", 12)
	evbox.add_child(ebtns)
	end_load_btn = _make_button("Load Quicksave (F3)", 14, false)
	end_load_btn.focus_mode = Control.FOCUS_NONE
	end_load_btn.pressed.connect(func() -> void:
		if sim != null:
			sim.trigger_ui_action("load")
	)
	ebtns.add_child(end_load_btn)
	end_title_btn = _make_button("Return to Title Screen", 14, true)
	end_title_btn.focus_mode = Control.FOCUS_NONE
	end_title_btn.pressed.connect(_return_to_title)
	ebtns.add_child(end_title_btn)

	# Generic scrollable modal panel (in-game & title Controls / Mod Report)
	modal_panel = _make_panel(14)
	modal_panel.visible = false
	modal_panel.anchor_left = 0.12
	modal_panel.anchor_right = 0.88
	modal_panel.anchor_top = 0.10
	modal_panel.anchor_bottom = 0.88
	ui_layer.add_child(modal_panel)
	var mvbox := VBoxContainer.new()
	mvbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	mvbox.add_theme_constant_override("separation", 8)
	modal_panel.add_child(mvbox)

	var mhead := HBoxContainer.new()
	mvbox.add_child(mhead)
	modal_title = _make_label(22)
	modal_title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	mhead.add_child(modal_title)
	modal_close_btn = _make_button("Close (Esc)", 13, false)
	modal_close_btn.focus_mode = Control.FOCUS_NONE
	modal_close_btn.pressed.connect(_close_modal_any)
	mhead.add_child(modal_close_btn)

	modal_scroll = ScrollContainer.new()
	modal_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	modal_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	mvbox.add_child(modal_scroll)
	modal_lines_box = VBoxContainer.new()
	modal_lines_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	modal_lines_box.add_theme_constant_override("separation", 3)
	modal_scroll.add_child(modal_lines_box)

	modal_footer = _make_label(13)
	mvbox.add_child(modal_footer)


func _build_title_screen() -> void:
	title_backdrop = ColorRect.new()
	title_backdrop.set_anchors_preset(Control.PRESET_FULL_RECT)
	ui_layer.add_child(title_backdrop)

	var center := CenterContainer.new()
	center.set_anchors_preset(Control.PRESET_FULL_RECT)
	title_backdrop.add_child(center)

	title_panel = _make_panel(26)
	title_panel.custom_minimum_size = Vector2(560, 0)
	center.add_child(title_panel)

	var tvbox := VBoxContainer.new()
	tvbox.add_theme_constant_override("separation", 10)
	title_panel.add_child(tvbox)

	title_heading = _make_label(34)
	title_heading.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	title_heading.text = "仙 路   ·   X I A N L U"
	tvbox.add_child(title_heading)

	title_sub = _make_label(15)
	title_sub.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	title_sub.text = "Cultivation Roguelike · Family & Lineage · Jianghu & Heavenly Court"
	tvbox.add_child(title_sub)

	var spacer := Control.new()
	spacer.custom_minimum_size = Vector2(0, 6)
	tvbox.add_child(spacer)

	title_btn_continue = _make_button("Continue Journey", 16, true)
	title_btn_continue.pressed.connect(_on_title_continue)
	tvbox.add_child(title_btn_continue)

	title_save_lbl = _make_label(12)
	title_save_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	tvbox.add_child(title_save_lbl)

	title_btn_new = _make_button("New Journey  —  Character Creation", 16, true)
	title_btn_new.pressed.connect(func() -> void: _open_char_create(false))
	tvbox.add_child(title_btn_new)

	title_btn_sect = _make_button("Found a Sect  —  Colony Focus Mode", 16, false)
	title_btn_sect.pressed.connect(func() -> void: _open_char_create(true))
	tvbox.add_child(title_btn_sect)

	title_btn_controls = _make_button("Controls & Cultivation Guide (?)", 15, false)
	title_btn_controls.pressed.connect(func() -> void: _open_title_modal("controls"))
	tvbox.add_child(title_btn_controls)

	title_btn_settings = _make_button("Settings", 15, false)
	title_btn_settings.pressed.connect(_open_settings)
	tvbox.add_child(title_btn_settings)

	title_btn_mods = _make_button("Mod Validation Report", 15, false)
	title_btn_mods.pressed.connect(func() -> void: _open_title_modal("mod_report"))
	tvbox.add_child(title_btn_mods)

	title_btn_quit = _make_button("Quit to Desktop", 15, false)
	title_btn_quit.pressed.connect(func() -> void: get_tree().quit())
	tvbox.add_child(title_btn_quit)

	title_meta = _make_label(12)
	title_meta.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	tvbox.add_child(title_meta)


func _build_char_create_screen() -> void:
	char_panel = _make_panel(18)
	char_panel.visible = false
	char_panel.anchor_left = 0.08
	char_panel.anchor_right = 0.92
	char_panel.anchor_top = 0.06
	char_panel.anchor_bottom = 0.94
	ui_layer.add_child(char_panel)

	var root_vbox := VBoxContainer.new()
	root_vbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	root_vbox.add_theme_constant_override("separation", 12)
	char_panel.add_child(root_vbox)

	char_title_lbl = _make_label(24)
	char_title_lbl.text = "Establish Your Path — Character Creation"
	root_vbox.add_child(char_title_lbl)

	var cols := HBoxContainer.new()
	cols.size_flags_vertical = Control.SIZE_EXPAND_FILL
	cols.add_theme_constant_override("separation", 20)
	root_vbox.add_child(cols)

	# Left column: 32x32 portrait preview + reroll + dynamic summary
	var left_col := VBoxContainer.new()
	left_col.custom_minimum_size = Vector2(280, 0)
	left_col.add_theme_constant_override("separation", 8)
	cols.add_child(left_col)

	var pcenter := CenterContainer.new()
	left_col.add_child(pcenter)
	char_portrait_frame = _make_panel(6)
	char_portrait_frame.custom_minimum_size = Vector2(204, 204)
	pcenter.add_child(char_portrait_frame)
	char_portrait_tex = TextureRect.new()
	char_portrait_tex.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	char_portrait_tex.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	char_portrait_tex.custom_minimum_size = Vector2(192, 192)
	char_portrait_frame.add_child(char_portrait_tex)

	var face_btns := HBoxContainer.new()
	face_btns.alignment = BoxContainer.ALIGNMENT_CENTER
	face_btns.add_theme_constant_override("separation", 8)
	left_col.add_child(face_btns)
	char_roll_face_btn = _make_button("Reroll Face", 13, false)
	char_roll_face_btn.pressed.connect(func() -> void:
		char_portrait_seed = (char_portrait_seed + 137) % 100000 + 1
		_update_char_preview()
	)
	face_btns.add_child(char_roll_face_btn)
	char_all_buttons.append(char_roll_face_btn)

	char_roll_all_btn = _make_button("Randomize All", 13, false)
	char_roll_all_btn.pressed.connect(_randomize_character)
	face_btns.add_child(char_roll_all_btn)
	char_all_buttons.append(char_roll_all_btn)

	char_summary_panel = _make_panel(10)
	char_summary_panel.size_flags_vertical = Control.SIZE_EXPAND_FILL
	left_col.add_child(char_summary_panel)
	var sum_scroll := ScrollContainer.new()
	sum_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	sum_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	char_summary_panel.add_child(sum_scroll)
	char_summary_lbl = _make_label(13)
	char_summary_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sum_scroll.add_child(char_summary_lbl)

	# Right column: customization controls
	var right_scroll := ScrollContainer.new()
	right_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	cols.add_child(right_scroll)

	var form := VBoxContainer.new()
	form.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	form.add_theme_constant_override("separation", 8)
	right_scroll.add_child(form)

	# Name
	var name_row := _make_form_row(form, "Name:")
	char_name_edit = LineEdit.new()
	char_name_edit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_name_edit.placeholder_text = "Leave blank for generated Jianghu name"
	char_name_edit.text_changed.connect(func(_t: String) -> void: _update_char_summary())
	name_row.add_child(char_name_edit)
	char_roll_name_btn = _make_button("Roll", 13, false)
	char_roll_name_btn.pressed.connect(func() -> void:
		if sim != null:
			char_name_edit.text = sim.roll_random_name(randi())
			_update_char_summary()
	)
	name_row.add_child(char_roll_name_btn)
	char_all_buttons.append(char_roll_name_btn)

	# Sex + Age
	var sex_row := _make_form_row(form, "Sex & Age:")
	char_sex_opt = OptionButton.new()
	char_sex_opt.custom_minimum_size = Vector2(150, 0)
	char_sex_opt.add_item("Male", 0)
	char_sex_opt.add_item("Female", 1)
	char_sex_opt.item_selected.connect(func(_i: int) -> void: _update_char_preview())
	sex_row.add_child(char_sex_opt)
	char_age_dec_btn = _make_button(" - ", 13, false)
	char_age_dec_btn.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	char_age_dec_btn.pressed.connect(func() -> void:
		char_age = maxi(16, char_age - 1)
		_update_char_preview()
	)
	sex_row.add_child(char_age_dec_btn)
	char_all_buttons.append(char_age_dec_btn)
	char_age_lbl = _make_label(14)
	char_age_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	char_age_lbl.custom_minimum_size = Vector2(72, 0)
	char_age_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	char_age_lbl.text = "Age 19"
	sex_row.add_child(char_age_lbl)
	char_all_labels.append(char_age_lbl)
	char_age_inc_btn = _make_button(" + ", 13, false)
	char_age_inc_btn.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	char_age_inc_btn.pressed.connect(func() -> void:
		char_age = mini(45, char_age + 1)
		_update_char_preview()
	)
	sex_row.add_child(char_age_inc_btn)
	char_all_buttons.append(char_age_inc_btn)

	# Background
	var bg_row := _make_form_row(form, "Origin:")
	char_bg_opt = OptionButton.new()
	char_bg_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_bg_opt.item_selected.connect(func(_i: int) -> void: _update_char_summary())
	bg_row.add_child(char_bg_opt)

	# Spirit Root
	var root_row := _make_form_row(form, "Spirit Root:")
	char_root_opt = OptionButton.new()
	char_root_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_root_opt.item_selected.connect(func(_i: int) -> void: _update_char_summary())
	root_row.add_child(char_root_opt)

	# Trait 1 & Trait 2
	var t1_row := _make_form_row(form, "Trait 1:")
	char_trait1_opt = OptionButton.new()
	char_trait1_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_trait1_opt.item_selected.connect(func(_i: int) -> void:
		_refresh_trait2_choices()
		_update_char_summary()
	)
	t1_row.add_child(char_trait1_opt)

	var t2_row := _make_form_row(form, "Trait 2:")
	char_trait2_opt = OptionButton.new()
	char_trait2_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_trait2_opt.item_selected.connect(func(_i: int) -> void: _update_char_summary())
	t2_row.add_child(char_trait2_opt)

	# Physique
	var phys_row := _make_form_row(form, "Physique:")
	char_phys_opt = OptionButton.new()
	char_phys_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_phys_opt.item_selected.connect(func(_i: int) -> void: _update_char_preview())
	phys_row.add_child(char_phys_opt)

	# Starting Mode
	var mode_row := _make_form_row(form, "Mode:")
	char_mode_opt = OptionButton.new()
	char_mode_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_mode_opt.add_item("Wandering Cultivator (Protagonist)", 0)
	char_mode_opt.add_item("Found a Sect (Colony Mode)", 1)
	char_mode_opt.item_selected.connect(func(_i: int) -> void: _update_char_summary())
	mode_row.add_child(char_mode_opt)

	# Death Mode
	var death_row := _make_form_row(form, "Fate Rules:")
	char_death_opt = OptionButton.new()
	char_death_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_death_opt.add_item("Checkpoint & Clan Lineage (Reversible)", 0)
	char_death_opt.add_item("Permadeath (Unforgiving Ironman)", 1)
	char_death_opt.item_selected.connect(func(_i: int) -> void: _update_char_summary())
	death_row.add_child(char_death_opt)

	# World Seed
	var seed_row := _make_form_row(form, "World Seed:")
	char_seed_edit = LineEdit.new()
	char_seed_edit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_seed_edit.text_changed.connect(func(_t: String) -> void: _update_char_preview())
	seed_row.add_child(char_seed_edit)
	char_roll_seed_btn = _make_button("New Seed", 13, false)
	char_roll_seed_btn.pressed.connect(func() -> void:
		char_world_seed = randi_range(1, 999999)
		char_seed_edit.text = str(char_world_seed)
		_update_char_preview()
	)
	seed_row.add_child(char_roll_seed_btn)
	char_all_buttons.append(char_roll_seed_btn)

	# Footer buttons
	var footer := HBoxContainer.new()
	footer.alignment = BoxContainer.ALIGNMENT_END
	footer.add_theme_constant_override("separation", 12)
	root_vbox.add_child(footer)
	char_back_btn = _make_button("Back to Title (Esc)", 15, false)
	char_back_btn.pressed.connect(_show_title_screen)
	footer.add_child(char_back_btn)
	char_all_buttons.append(char_back_btn)

	char_start_btn = _make_button("Begin Cultivation", 16, true)
	char_start_btn.pressed.connect(_on_begin_cultivation)
	footer.add_child(char_start_btn)
	char_all_buttons.append(char_start_btn)


func char_all_btn_ref() -> Button:
	return char_roll_all_btn


func _make_form_row(parent: VBoxContainer, caption: String) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	parent.add_child(row)
	var lbl := _make_label(14)
	lbl.custom_minimum_size = Vector2(115, 0)
	lbl.text = caption
	row.add_child(lbl)
	char_all_labels.append(lbl)
	return row


func _build_settings_panel() -> void:
	settings_panel = _make_panel(18)
	settings_panel.visible = false
	settings_panel.anchor_left = 0.24
	settings_panel.anchor_right = 0.76
	settings_panel.anchor_top = 0.14
	ui_layer.add_child(settings_panel)

	var svbox := VBoxContainer.new()
	svbox.add_theme_constant_override("separation", 10)
	settings_panel.add_child(svbox)

	settings_title_lbl = _make_label(22)
	settings_title_lbl.text = "Settings (Saved Automatically)"
	svbox.add_child(settings_title_lbl)

	var r_win := _make_settings_row(svbox, "Window Mode:")
	settings_win_opt = OptionButton.new()
	settings_win_opt.custom_minimum_size = Vector2(200, 0)
	settings_win_opt.add_item("Windowed", 0)
	settings_win_opt.add_item("Maximized", 1)
	settings_win_opt.add_item("Fullscreen", 2)
	settings_win_opt.item_selected.connect(func(i: int) -> void:
		settings.window_mode = i
		_save_and_apply_settings()
	)
	r_win.add_child(settings_win_opt)

	var r_font := _make_settings_row(svbox, "UI Text Size:")
	settings_font_opt = OptionButton.new()
	settings_font_opt.custom_minimum_size = Vector2(200, 0)
	settings_font_opt.add_item("Compact (90%)", 0)
	settings_font_opt.add_item("Standard (100%)", 1)
	settings_font_opt.add_item("Large (115%)", 2)
	settings_font_opt.item_selected.connect(func(i: int) -> void:
		settings.font_scale = i
		_save_and_apply_settings()
	)
	r_font.add_child(settings_font_opt)

	var r_zoom := _make_settings_row(svbox, "Default Map Zoom:")
	settings_zoom_opt = OptionButton.new()
	settings_zoom_opt.custom_minimum_size = Vector2(200, 0)
	for idx in ZOOM_STEPS.size():
		settings_zoom_opt.add_item("%sx" % str(ZOOM_STEPS[idx]), idx)
	settings_zoom_opt.item_selected.connect(func(i: int) -> void:
		settings.default_zoom_idx = i
		zoom_idx = i
		_save_and_apply_settings()
	)
	r_zoom.add_child(settings_zoom_opt)

	var r_rep := _make_settings_row(svbox, "Key Hold Speed:")
	settings_repeat_opt = OptionButton.new()
	settings_repeat_opt.custom_minimum_size = Vector2(200, 0)
	settings_repeat_opt.add_item("Slow", 0)
	settings_repeat_opt.add_item("Normal", 1)
	settings_repeat_opt.add_item("Fast", 2)
	settings_repeat_opt.item_selected.connect(func(i: int) -> void:
		settings.repeat_speed = i
		_save_and_apply_settings()
	)
	r_rep.add_child(settings_repeat_opt)

	var r_sfx := _make_settings_row(svbox, "SFX Volume:")
	settings_sfx_opt = OptionButton.new()
	settings_sfx_opt.custom_minimum_size = Vector2(200, 0)
	settings_sfx_opt.add_item("Muted", 0)
	settings_sfx_opt.add_item("Quiet", 1)
	settings_sfx_opt.add_item("Normal", 2)
	settings_sfx_opt.add_item("Loud", 3)
	settings_sfx_opt.item_selected.connect(func(i: int) -> void:
		settings.sfx_volume = i
		_save_and_apply_settings()
	)
	r_sfx.add_child(settings_sfx_opt)

	settings_hp_chk = CheckButton.new()
	settings_hp_chk.text = "Show creature health bars on map"
	settings_hp_chk.toggled.connect(func(on: bool) -> void:
		settings.show_health_bars = on
		_save_and_apply_settings()
	)
	svbox.add_child(settings_hp_chk)

	settings_bar_chk = CheckButton.new()
	settings_bar_chk.text = "Show top Quick-Action Toolbar"
	settings_bar_chk.toggled.connect(func(on: bool) -> void:
		settings.show_toolbar = on
		_save_and_apply_settings()
	)
	svbox.add_child(settings_bar_chk)

	settings_hover_chk = CheckButton.new()
	settings_hover_chk.text = "Show tile hover summary in top HUD"
	settings_hover_chk.toggled.connect(func(on: bool) -> void:
		settings.show_hover_tooltip = on
		_save_and_apply_settings()
	)
	svbox.add_child(settings_hover_chk)

	settings_perma_chk = CheckButton.new()
	settings_perma_chk.text = "Default new characters to Permadeath"
	settings_perma_chk.toggled.connect(func(on: bool) -> void:
		settings.default_permadeath = on
		_save_and_apply_settings()
	)
	svbox.add_child(settings_perma_chk)

	var sfoot := HBoxContainer.new()
	sfoot.alignment = BoxContainer.ALIGNMENT_END
	svbox.add_child(sfoot)
	settings_close_btn = _make_button("Done (Esc)", 15, true)
	settings_close_btn.pressed.connect(func() -> void: settings_panel.visible = false)
	sfoot.add_child(settings_close_btn)


func _make_settings_row(parent: VBoxContainer, caption: String) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 12)
	parent.add_child(row)
	var lbl := _make_label(14)
	lbl.custom_minimum_size = Vector2(180, 0)
	lbl.text = caption
	row.add_child(lbl)
	settings_labels.append(lbl)
	return row


# ---------------------------------------------------------------------------
# Styled Helpers & Pooling
# ---------------------------------------------------------------------------

func _make_panel(pad := 8) -> PanelContainer:
	var p := PanelContainer.new()
	var sb := StyleBoxFlat.new()
	sb.bg_color = Color(0.1, 0.1, 0.1, 0.92)
	sb.border_width_left = 1
	sb.border_width_right = 1
	sb.border_width_top = 1
	sb.border_width_bottom = 1
	sb.border_color = Color(0.35, 0.35, 0.35, 0.8)
	sb.content_margin_left = pad
	sb.content_margin_right = pad
	sb.content_margin_top = pad
	sb.content_margin_bottom = pad
	p.add_theme_stylebox_override("panel", sb)
	return p


func _set_panel_bg(p: PanelContainer, col: Color, border := Color(0, 0, 0, 0)) -> void:
	var sb := p.get_theme_stylebox("panel") as StyleBoxFlat
	if sb != null:
		sb.bg_color = col
		if border.a > 0.0:
			sb.border_color = border


func _make_label(size: int) -> Label:
	var l := Label.new()
	l.add_theme_font_size_override("font_size", _scaled_font(size))
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return l


func _make_button(caption: String, font_size: int, accent := false) -> Button:
	var b := Button.new()
	b.text = caption
	b.add_theme_font_size_override("font_size", font_size)
	var pad_h := 7 if font_size <= 12 else 10
	var pad_v := 3 if font_size <= 12 else 5
	for st in ["normal", "hover", "pressed", "disabled"]:
		var sb := StyleBoxFlat.new()
		sb.bg_color = Color(0.18, 0.22, 0.26, 0.95) if accent else Color(0.14, 0.15, 0.18, 0.95)
		sb.border_width_left = 1
		sb.border_width_right = 1
		sb.border_width_top = 1
		sb.border_width_bottom = 1
		sb.border_color = Color(0.65, 0.65, 0.55, 0.9) if accent else Color(0.4, 0.4, 0.45, 0.8)
		sb.content_margin_left = pad_h
		sb.content_margin_right = pad_h
		sb.content_margin_top = pad_v
		sb.content_margin_bottom = pad_v
		b.add_theme_stylebox_override(st, sb)
	return b


func _restyle_button(b: Button, bg: Color, panel: Color, hi: Color, text_col: Color, dim_col: Color, accent: bool, base_font := -1) -> void:
	if base_font > 0:
		b.add_theme_font_size_override("font_size", _scaled_font(base_font))
	b.add_theme_color_override("font_color", hi if accent else text_col)
	b.add_theme_color_override("font_hover_color", hi)
	b.add_theme_color_override("font_pressed_color", hi)
	b.add_theme_color_override("font_disabled_color", dim_col)
	var border_normal := hi if accent else dim_col
	var norm_bg := panel.lerp(hi, 0.12) if accent else panel
	var hov_bg := panel.lerp(hi, 0.24)
	var dis_bg := bg
	for pair in [["normal", norm_bg, border_normal], ["hover", hov_bg, hi], ["pressed", hov_bg.darkened(0.15), hi], ["disabled", dis_bg, dim_col]]:
		var sb := b.get_theme_stylebox(pair[0]) as StyleBoxFlat
		if sb != null:
			sb.bg_color = pair[1]
			sb.border_color = pair[2]


func _scaled_font(base_size: int) -> int:
	var scale: float = FONT_SCALES[clampi(int(settings.font_scale), 0, FONT_SCALES.size() - 1)]
	return maxi(10, int(round(base_size * scale)))


func _ensure_label_pool(box: VBoxContainer, count: int, base_font_size: int) -> void:
	while box.get_child_count() < count:
		box.add_child(_make_label(base_font_size))
	var sz := _scaled_font(base_font_size)
	for i in box.get_child_count():
		var lbl := box.get_child(i) as Label
		lbl.visible = i < count
		if lbl.visible:
			lbl.add_theme_font_size_override("font_size", sz)


func _slot_color(slot: int) -> Color:
	if palette.is_empty():
		return Color.MAGENTA
	return palette[posmod(slot, palette.size())]


func _role(name: String) -> Color:
	return _slot_color(int(roles.get(name, 0)))


# ---------------------------------------------------------------------------
# Settings Persistence
# ---------------------------------------------------------------------------

func _load_settings() -> void:
	var cfg := ConfigFile.new()
	if cfg.load(SETTINGS_PATH) == OK:
		for key in settings.keys():
			settings[key] = cfg.get_value("xianlu", key, settings[key])
	zoom_idx = clampi(int(settings.default_zoom_idx), 0, ZOOM_STEPS.size() - 1)


func _save_and_apply_settings() -> void:
	var cfg := ConfigFile.new()
	for key in settings.keys():
		cfg.set_value("xianlu", key, settings[key])
	cfg.save(SETTINGS_PATH)
	_apply_settings(true)


func _apply_settings(reapply_visuals: bool) -> void:
	if screenshot_path == "":
		var mode := DisplayServer.WINDOW_MODE_WINDOWED
		match int(settings.window_mode):
			1: mode = DisplayServer.WINDOW_MODE_MAXIMIZED
			2: mode = DisplayServer.WINDOW_MODE_FULLSCREEN
		if DisplayServer.window_get_mode() != mode:
			DisplayServer.window_set_mode(mode)

	if settings_win_opt != null:
		settings_win_opt.selected = clampi(int(settings.window_mode), 0, 2)
		settings_font_opt.selected = clampi(int(settings.font_scale), 0, 2)
		settings_zoom_opt.selected = clampi(int(settings.default_zoom_idx), 0, ZOOM_STEPS.size() - 1)
		settings_repeat_opt.selected = clampi(int(settings.repeat_speed), 0, REPEAT_INTERVALS.size() - 1)
		if settings_sfx_opt != null:
			settings_sfx_opt.selected = clampi(int(settings.sfx_volume), 0, 3)
		settings_hp_chk.set_pressed_no_signal(bool(settings.show_health_bars))
		settings_bar_chk.set_pressed_no_signal(bool(settings.show_toolbar))
		settings_hover_chk.set_pressed_no_signal(bool(settings.show_hover_tooltip))
		settings_perma_chk.set_pressed_no_signal(bool(settings.default_permadeath))

	if sfx != null:
		sfx.set_volume_level(int(settings.sfx_volume), screenshot_path != "")

	var z: float = ZOOM_STEPS[clampi(zoom_idx, 0, ZOOM_STEPS.size() - 1)]
	if camera != null:
		camera.zoom = Vector2(z, z)
	if toolbar_box != null:
		toolbar_box.visible = bool(settings.show_toolbar)
	if hover_label != null and not bool(settings.show_hover_tooltip):
		hover_label.visible = false

	if reapply_visuals:
		drawn_ui_revision = -1
		if map_overlay != null:
			map_overlay.queue_redraw()
		_retheme_static_panels()


# ---------------------------------------------------------------------------
# Title Screen, Character Creation, Settings Flow
# ---------------------------------------------------------------------------

func _apply_title_palette() -> void:
	var info: Dictionary = sim.title_info(mods_dir)
	if info.has("palette"):
		palette = info.palette
		roles = info.roles
		shader_mat.set_shader_parameter("palette", palette)
	var bg_col := _role("ui_background")
	RenderingServer.set_default_clear_color(bg_col)
	_retheme_static_panels()


func _retheme_static_panels() -> void:
	if palette.is_empty():
		return
	var bg_col := _role("ui_background")
	var panel_col := _role("ui_panel")
	var text_col := _role("ui_text")
	var dim_col := _role("ui_text_dim")
	var hi_col := _role("ui_highlight")
	var border := dim_col

	# HUD font sizes
	hud_label.add_theme_font_size_override("font_size", _scaled_font(16))
	help_label.add_theme_font_size_override("font_size", _scaled_font(13))
	info_label.add_theme_font_size_override("font_size", _scaled_font(14))
	hover_label.add_theme_font_size_override("font_size", _scaled_font(13))
	log_label.add_theme_font_size_override("font_size", _scaled_font(14))
	for item in toolbar_buttons:
		_restyle_button(item.btn, bg_col, panel_col, hi_col, text_col, dim_col, bool(item.accent), 12)

	# Title panel
	title_backdrop.color = bg_col
	_set_panel_bg(title_panel, panel_col, hi_col)
	title_heading.add_theme_color_override("font_color", hi_col)
	title_sub.add_theme_color_override("font_color", text_col)
	title_meta.add_theme_color_override("font_color", dim_col)
	title_save_lbl.add_theme_color_override("font_color", dim_col)
	for pair in [
		[title_btn_continue, true],
		[title_btn_new, true],
		[title_btn_sect, false],
		[title_btn_controls, true],
		[title_btn_settings, false],
		[title_btn_mods, false],
		[title_btn_quit, false],
	]:
		_restyle_button(pair[0], bg_col, panel_col, hi_col, text_col, dim_col, pair[1])

	# Character creation panel
	_set_panel_bg(char_panel, bg_col, hi_col)
	_set_panel_bg(char_portrait_frame, panel_col, border)
	_set_panel_bg(char_summary_panel, panel_col, border)
	char_title_lbl.add_theme_color_override("font_color", hi_col)
	char_summary_lbl.add_theme_color_override("font_color", text_col)
	for l in char_all_labels:
		l.add_theme_color_override("font_color", text_col)
	for b in char_all_buttons:
		var is_acc := (b == char_start_btn)
		_restyle_button(b, bg_col, panel_col, hi_col, text_col, dim_col, is_acc)

	# Settings panel
	var solid_bg := bg_col
	solid_bg.a = 0.97
	_set_panel_bg(settings_panel, solid_bg, hi_col)
	settings_title_lbl.add_theme_color_override("font_color", hi_col)
	for l in settings_labels:
		l.add_theme_color_override("font_color", text_col)
	for chk in [settings_hp_chk, settings_bar_chk, settings_hover_chk, settings_perma_chk]:
		chk.add_theme_color_override("font_color", text_col)
	_restyle_button(settings_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, true)
	_restyle_button(modal_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false)
	_restyle_button(profile_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false)
	_restyle_button(end_load_btn, bg_col, panel_col, hi_col, text_col, dim_col, false)
	_restyle_button(end_title_btn, bg_col, panel_col, hi_col, text_col, dim_col, true)


func _show_title_screen() -> void:
	screen_mode = ScreenMode.TITLE
	title_modal_kind = ""
	held_dir_key = -1
	_set_gameplay_visible(false)
	char_panel.visible = false
	settings_panel.visible = false
	modal_panel.visible = false
	title_backdrop.visible = true

	if sim != null:
		_apply_title_palette()
		var info: Dictionary = sim.title_info(mods_dir)
		var has_save := bool(info.get("has_quicksave", false))
		title_btn_continue.disabled = not has_save
		title_save_lbl.text = str(info.get("quicksave_summary", "")) if has_save else "(No quicksave found yet)"
		var m_cnt := int(info.get("mod_count", 0))
		var m_err := int(info.get("mod_errors", 0))
		title_btn_mods.text = "Mod Validation Report (%d mods, %d errors)" % [m_cnt, m_err]
		title_meta.text = "%s   |   Mods: %d (%d error(s))   |   Build ready" % [str(info.get("biome_name", "Xianlu")), m_cnt, m_err]


func _set_gameplay_visible(vis: bool) -> void:
	map_sprites.visible = vis
	map_overlay.visible = vis
	top_panel.visible = vis
	bottom_panel.visible = vis
	if not vis:
		menu_panel.visible = false
		inv_panel.visible = false
		profile_panel.visible = false
		end_panel.visible = false


func _open_settings() -> void:
	_apply_settings(false)
	settings_panel.visible = true


func _open_title_modal(kind: String) -> void:
	if sim == null:
		return
	title_modal_kind = kind
	var m: Dictionary = sim.controls_preview() if kind == "controls" else sim.mod_report_preview()
	_display_modal_dict(m)


func _close_modal_any() -> void:
	if screen_mode != ScreenMode.PLAYING:
		modal_panel.visible = false
		title_modal_kind = ""
	elif sim != null:
		sim.key_input(KEY_ESCAPE, false)


func _on_title_continue() -> void:
	if sim == null:
		return
	var err := sim.start_custom_game(mods_dir, {
		"seed": char_world_seed,
		"load_quicksave": true,
		"permadeath": bool(settings.default_permadeath),
	})
	if err != "":
		title_meta.text = "Load error: %s" % err
		return
	_enter_playing()


func _return_to_title() -> void:
	_show_title_screen()


func _populate_char_create_options() -> void:
	char_options_data = sim.character_options()
	char_bg_opt.clear()
	for bg in char_options_data.get("backgrounds", []):
		char_bg_opt.add_item(str(bg.name))

	char_root_opt.clear()
	char_root_opt.add_item("Random Destiny (Weighted)")
	for r in char_options_data.get("spirit_roots", []):
		char_root_opt.add_item("%s (%d%% speed)" % [str(r.name), int(r.progress_percent)])

	char_trait1_opt.clear()
	char_trait1_opt.add_item("Random Trait")
	for t in char_options_data.get("traits", []):
		char_trait1_opt.add_item(str(t.name))

	char_phys_opt.clear()
	char_phys_opt.add_item("Fate Roll (Default)")
	char_phys_opt.add_item("Mortal Flesh (None)")
	for p in char_options_data.get("physiques", []):
		char_phys_opt.add_item("%s (%s)" % [str(p.name), str(p.kind).capitalize()])

	_refresh_trait2_choices()


func _refresh_trait2_choices() -> void:
	var traits: Array = char_options_data.get("traits", [])
	var t1_idx := char_trait1_opt.selected - 1
	var t1_id := ""
	var t1_excl: PackedStringArray = PackedStringArray()
	if t1_idx >= 0 and t1_idx < traits.size():
		t1_id = str(traits[t1_idx].id)
		t1_excl = str(traits[t1_idx].excludes).split(",", false)

	var prev_text := char_trait2_opt.get_item_text(char_trait2_opt.selected) if char_trait2_opt.item_count > 0 else ""
	char_trait2_opt.clear()
	char_trait2_opt.add_item("Random Compatible Trait")
	char_trait2_opt.set_item_metadata(0, "")
	for t in traits:
		var tid := str(t.id)
		var excl := str(t.excludes).split(",", false)
		if tid == t1_id or t1_excl.has(tid) or (t1_id != "" and excl.has(t1_id)):
			continue
		var item_i := char_trait2_opt.item_count
		char_trait2_opt.add_item(str(t.name))
		char_trait2_opt.set_item_metadata(item_i, tid)
	for i in char_trait2_opt.item_count:
		if char_trait2_opt.get_item_text(i) == prev_text:
			char_trait2_opt.selected = i
			return
	char_trait2_opt.selected = 0


func _open_char_create(sect_mode: bool) -> void:
	screen_mode = ScreenMode.CHAR_CREATE
	title_backdrop.visible = false
	settings_panel.visible = false
	modal_panel.visible = false
	char_panel.visible = true
	char_mode_opt.selected = 1 if sect_mode else 0
	char_death_opt.selected = 1 if bool(settings.default_permadeath) else 0
	if sect_mode and char_bg_opt.item_count >= 6:
		char_bg_opt.selected = 5
	char_seed_edit.text = str(char_world_seed)
	_retheme_static_panels()
	_update_char_preview()


func _randomize_character() -> void:
	char_world_seed = randi_range(1, 999999)
	char_portrait_seed = randi_range(1, 99999)
	char_seed_edit.text = str(char_world_seed)
	if sim != null:
		char_name_edit.text = sim.roll_random_name(char_world_seed ^ char_portrait_seed)
	char_sex_opt.selected = randi_range(0, 1)
	char_age = randi_range(17, 26)
	if char_bg_opt.item_count > 0:
		char_bg_opt.selected = randi_range(0, char_bg_opt.item_count - 1)
	if char_root_opt.item_count > 1:
		char_root_opt.selected = randi_range(1, char_root_opt.item_count - 1)
	if char_trait1_opt.item_count > 1:
		char_trait1_opt.selected = randi_range(1, char_trait1_opt.item_count - 1)
	_refresh_trait2_choices()
	if char_trait2_opt.item_count > 1:
		char_trait2_opt.selected = randi_range(1, char_trait2_opt.item_count - 1)
	if char_phys_opt.item_count > 2 and randi_range(0, 2) == 0:
		char_phys_opt.selected = randi_range(2, char_phys_opt.item_count - 1)
	else:
		char_phys_opt.selected = 1
	_update_char_preview()


func _selected_physique_id() -> String:
	if char_phys_opt.selected == 0:
		return "random"
	if char_phys_opt.selected == 1:
		return "none"
	var list: Array = char_options_data.get("physiques", [])
	var i := char_phys_opt.selected - 2
	if i >= 0 and i < list.size():
		return str(list[i].id)
	return "random"


func _update_char_preview() -> void:
	char_age_lbl.text = "Age %d" % char_age
	if sim != null:
		var sex_s := "female" if char_sex_opt.selected == 1 else "male"
		var wseed := maxi(1, int(char_seed_edit.text)) if char_seed_edit.text.is_valid_int() else char_world_seed
		var p: Dictionary = sim.preview_character_portrait(wseed, char_portrait_seed, sex_s, char_age, _selected_physique_id())
		var psize := int(p.get("size", 0))
		var rgba: PackedByteArray = p.get("rgba", PackedByteArray())
		if psize > 0 and rgba.size() == psize * psize * 4:
			var img := Image.create_from_data(psize, psize, false, Image.FORMAT_RGBA8, rgba)
			char_portrait_tex.texture = ImageTexture.create_from_image(img)
	_update_char_summary()


func _update_char_summary() -> void:
	var lines := PackedStringArray()
	var cname := char_name_edit.text.strip_edges()
	lines.append("Name: %s" % (cname if cname != "" else "(Random Jianghu Name)"))
	lines.append("Sex: %s, %d years" % ["Female" if char_sex_opt.selected == 1 else "Male", char_age])

	var bgs: Array = char_options_data.get("backgrounds", [])
	if char_bg_opt.selected >= 0 and char_bg_opt.selected < bgs.size():
		var bg: Dictionary = bgs[char_bg_opt.selected]
		lines.append("")
		lines.append("Origin: %s" % str(bg.name))
		lines.append("  %s" % str(bg.description))

	lines.append("")
	var roots: Array = char_options_data.get("spirit_roots", [])
	if char_root_opt.selected <= 0 or char_root_opt.selected - 1 >= roots.size():
		lines.append("Spirit Root: Random weighted destiny")
	else:
		var r: Dictionary = roots[char_root_opt.selected - 1]
		lines.append("Spirit Root: %s (%d%% speed)" % [str(r.name), int(r.progress_percent)])
		lines.append("  %s" % str(r.description))

	var t_names: PackedStringArray = []
	var traits: Array = char_options_data.get("traits", [])
	if char_trait1_opt.selected > 0 and char_trait1_opt.selected - 1 < traits.size():
		t_names.append(str(traits[char_trait1_opt.selected - 1].name))
	if char_trait2_opt.selected > 0:
		t_names.append(char_trait2_opt.get_item_text(char_trait2_opt.selected))
	lines.append("Traits: %s" % (", ".join(t_names) if not t_names.is_empty() else "Rolled at birth"))

	var phys_list: Array = char_options_data.get("physiques", [])
	if char_phys_opt.selected == 0:
		lines.append("Physique: Fate roll (random)")
	elif char_phys_opt.selected == 1:
		lines.append("Physique: Ordinary mortal flesh")
	elif char_phys_opt.selected - 2 >= 0 and char_phys_opt.selected - 2 < phys_list.size():
		var p: Dictionary = phys_list[char_phys_opt.selected - 2]
		lines.append("Physique: %s — %s" % [str(p.name), str(p.description)])

	char_summary_lbl.text = "\n".join(lines)


func _on_begin_cultivation() -> void:
	if sim == null:
		return
	var wseed := maxi(1, int(char_seed_edit.text)) if char_seed_edit.text.is_valid_int() else char_world_seed
	var bgs: Array = char_options_data.get("backgrounds", [])
	var bg_id := str(bgs[char_bg_opt.selected].id) if char_bg_opt.selected >= 0 and char_bg_opt.selected < bgs.size() else ""
	var roots: Array = char_options_data.get("spirit_roots", [])
	var root_id := str(roots[char_root_opt.selected - 1].id) if char_root_opt.selected > 0 and char_root_opt.selected - 1 < roots.size() else ""

	var selected_traits: PackedStringArray = PackedStringArray()
	var traits: Array = char_options_data.get("traits", [])
	if char_trait1_opt.selected > 0 and char_trait1_opt.selected - 1 < traits.size():
		selected_traits.append(str(traits[char_trait1_opt.selected - 1].id))
	if char_trait2_opt.selected > 0:
		var t2_meta := str(char_trait2_opt.get_item_metadata(char_trait2_opt.selected))
		if t2_meta != "":
			selected_traits.append(t2_meta)

	var spec := {
		"seed": wseed,
		"name": char_name_edit.text.strip_edges(),
		"sex": "female" if char_sex_opt.selected == 1 else "male",
		"age": char_age,
		"background": bg_id,
		"spirit_root": root_id,
		"traits": ",".join(selected_traits),
		"physique": _selected_physique_id(),
		"portrait_seed": char_portrait_seed,
		"sect_mode": char_mode_opt.selected == 1,
		"permadeath": char_death_opt.selected == 1,
	}
	var err := sim.start_custom_game(mods_dir, spec)
	if err != "":
		char_summary_lbl.text = "Could not start world:\n%s" % err
		return
	_enter_playing()


func _enter_playing() -> void:
	screen_mode = ScreenMode.PLAYING
	title_backdrop.visible = false
	char_panel.visible = false
	settings_panel.visible = false
	modal_panel.visible = false
	title_modal_kind = ""
	_set_gameplay_visible(true)
	drawn_sim_revision = -1
	drawn_ui_revision = -1
	drawn_biome = ""
	last_hover_tile = Vector2i(-999, -999)
	hover_label.visible = false
	zoom_idx = clampi(int(settings.default_zoom_idx), 0, ZOOM_STEPS.size() - 1)
	var z: float = ZOOM_STEPS[zoom_idx]
	camera.zoom = Vector2(z, z)
	_refresh()


func _on_toolbar_action(action: String) -> void:
	if action == "settings":
		_open_settings()
		return
	if action == "title":
		_return_to_title()
		return
	if sim != null:
		sim.trigger_ui_action(action)


# ---------------------------------------------------------------------------
# Sprite Cache & Refresh Pipeline
# ---------------------------------------------------------------------------

func _load_index_sprite(key: String, tags := "") -> Texture2D:
	if key == "":
		return null
	var cache_key := key + "|" + tags
	if index_textures.has(cache_key):
		return index_textures[cache_key]
	var d: Dictionary = sim.sprite_index_image(key, tags)
	var tex: Texture2D = null
	if d.has("rgba"):
		var img := Image.create_from_data(int(d.width), int(d.height), false, Image.FORMAT_RGBA8, d.rgba)
		if img != null:
			tex = ImageTexture.create_from_image(img)
	index_textures[cache_key] = tex
	return tex


func _first_index_sprite(keys: Array) -> Texture2D:
	for k in keys:
		var tex := _load_index_sprite(k)
		if tex != null:
			return tex
	return null


func _refresh() -> void:
	if screen_mode != ScreenMode.PLAYING or sim == null:
		return
	var cur_sim_rev := sim.sim_revision()
	var cur_ui_rev := sim.revision()
	drawn_ui_revision = cur_ui_rev

	var biome := sim.biome_id()
	if biome != drawn_biome:
		drawn_biome = biome
		palette = sim.palette()
		roles = sim.roles()
		shader_mat.set_shader_parameter("palette", palette)
		floor_tex = _first_index_sprite(["%s_floor" % biome, "floor"])
		wall_tex = _first_index_sprite(["%s_wall" % biome, "wall"])
		stairs_down_tex = _first_index_sprite(["%s_stairs_down" % biome, "stairs_down"])
		stairs_up_tex = _first_index_sprite(["%s_stairs_up" % biome, "stairs_up"])
		RenderingServer.set_default_clear_color(_role("ui_background"))
		_retheme_static_panels()

	var sim_changed := cur_sim_rev != drawn_sim_revision
	if sim_changed:
		drawn_sim_revision = cur_sim_rev
		map_size = sim.map_size()
		tiles = sim.tiles()
		visible_cells = sim.visibility()
		entities = sim.entities()
		overlays = sim.overlays()
		var pp := sim.player_pos()
		camera.position = Vector2(pp.x * TILE + TILE / 2.0, pp.y * TILE + TILE / 2.0)

	var text_col := _role("ui_text")
	var dim_col := _role("ui_text_dim")
	var hi_col := _role("ui_highlight")
	var danger_col := _role("ui_danger")
	var panel_col := _role("ui_panel")
	panel_col.a = 0.88
	var bg_col := _role("ui_background")

	_set_panel_bg(top_panel, panel_col, dim_col)
	_set_panel_bg(bottom_panel, panel_col, dim_col)

	var h: Dictionary = sim.hud()
	hud_label.text = str(h.get("status", ""))
	hud_label.add_theme_color_override("font_color", danger_col if bool(h.get("status_danger", false)) else text_col)
	help_label.text = str(h.get("help", ""))
	help_label.add_theme_color_override("font_color", dim_col)
	var info_str := str(h.get("info", ""))
	info_label.visible = info_str != ""
	info_label.text = info_str
	info_label.add_theme_color_override("font_color", hi_col)
	hover_label.add_theme_color_override("font_color", dim_col)

	var log_arr: PackedStringArray = h.get("log_lines", PackedStringArray())
	log_label.text = "\n".join(log_arr)
	log_label.add_theme_color_override("font_color", text_col)

	_refresh_menu(bg_col, panel_col, text_col, dim_col)
	_refresh_inventory(bg_col, hi_col)
	_refresh_profile(bg_col, panel_col, hi_col, dim_col)
	_refresh_end_screen(bg_col, text_col, dim_col)
	_display_modal_dict(sim.modal_panel())

	if sim_changed:
		map_sprites.queue_redraw()
	map_overlay.queue_redraw()


func _refresh_menu(bg_col: Color, panel_col: Color, text_col: Color, dim_col: Color) -> void:
	var m: Dictionary = sim.menu()
	if not m.has("rows"):
		menu_panel.visible = false
		return
	menu_panel.visible = true
	menu_panel.position = Vector2(float(m.x), float(m.y))
	menu_panel.custom_minimum_size = Vector2(float(m.width), 0)
	_set_panel_bg(menu_panel, bg_col, dim_col)

	for ch in menu_box.get_children():
		menu_box.remove_child(ch)
		ch.queue_free()
	menu_rows.clear()

	for r in m.rows:
		var row_panel := _make_panel(4)
		row_panel.custom_minimum_size = Vector2(float(m.width) - 12.0, float(m.row_height))
		_set_panel_bg(row_panel, panel_col if bool(r.hovered) else Color(0, 0, 0, 0), Color(0, 0, 0, 0))
		var lbl := _make_label(14)
		lbl.text = str(r.label)
		lbl.add_theme_color_override("font_color", text_col)
		row_panel.add_child(lbl)
		menu_box.add_child(row_panel)
		menu_rows.append(row_panel)

	if m.has("footer"):
		var footer_lbl := _make_label(12)
		footer_lbl.text = str(m.footer)
		footer_lbl.add_theme_color_override("font_color", dim_col)
		menu_box.add_child(footer_lbl)


func _refresh_inventory(bg_col: Color, hi_col: Color) -> void:
	var vp := get_viewport_rect().size
	var inv: Dictionary = sim.inventory_panel(vp.x, vp.y)
	if not inv.has("rows"):
		inv_panel.visible = false
		return
	inv_panel.visible = true
	inv_panel.position = Vector2(float(inv.x), float(inv.y))
	inv_panel.custom_minimum_size = Vector2(float(inv.width), 0)
	_set_panel_bg(inv_panel, bg_col, hi_col)
	var rows: Array = inv.rows
	_ensure_label_pool(inv_box, rows.size(), 14)
	var w := float(inv.width) - 16.0
	var rh := float(inv.row_height)
	for i in rows.size():
		var r: Dictionary = rows[i]
		var lbl := inv_box.get_child(i) as Label
		lbl.custom_minimum_size = Vector2(w, rh)
		lbl.text = str(r.label)
		lbl.add_theme_color_override("font_color", _slot_color(int(r.slot)))


func _refresh_profile(bg_col: Color, panel_col: Color, hi_col: Color, dim_col: Color) -> void:
	var p: Dictionary = sim.profile_panel()
	if not p.has("title"):
		profile_panel.visible = false
		last_profile_title = ""
		last_profile_tab = -1
		return
	var text_col := _role("ui_text")
	profile_panel.visible = true
	_set_panel_bg(profile_panel, bg_col, hi_col)
	_set_panel_bg(profile_frame, panel_col, dim_col)
	var title_s := str(p.title)
	var active_tab := int(p.get("active_tab", 0))
	if title_s != last_profile_title or active_tab != last_profile_tab:
		last_profile_title = title_s
		last_profile_tab = active_tab
		profile_scroll.scroll_vertical = 0
	profile_title.text = title_s
	profile_title.add_theme_font_size_override("font_size", _scaled_font(20))
	profile_title.add_theme_color_override("font_color", hi_col)

	var can_probe := bool(p.get("can_probe", false))
	profile_probe_btn.visible = can_probe
	_restyle_button(profile_probe_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 13)
	_restyle_button(profile_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 13)

	var tabs: PackedStringArray = p.get("tabs", PackedStringArray())
	while profile_tab_btns.size() < tabs.size():
		var idx := profile_tab_btns.size()
		var tb := _make_button("", 12, false)
		tb.focus_mode = Control.FOCUS_NONE
		tb.pressed.connect(func() -> void:
			if sim != null:
				sim.trigger_ui_action("profile_tab:%d" % idx)
		)
		profile_tabs_box.add_child(tb)
		profile_tab_btns.append(tb)
	for i in profile_tab_btns.size():
		var tb := profile_tab_btns[i]
		tb.visible = i < tabs.size()
		if tb.visible:
			tb.text = tabs[i]
			_restyle_button(tb, bg_col, panel_col, hi_col, text_col, dim_col, i == active_tab, 12)

	var gauges: Array = p.get("gauges", [])
	profile_gauges_box.visible = not gauges.is_empty()
	while profile_gauge_cells.size() < gauges.size():
		var cell := VBoxContainer.new()
		cell.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		cell.add_theme_constant_override("separation", 2)
		var hdr := HBoxContainer.new()
		cell.add_child(hdr)
		var lbl := _make_label(12)
		lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
		lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		hdr.add_child(lbl)
		var val := _make_label(12)
		val.autowrap_mode = TextServer.AUTOWRAP_OFF
		val.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		hdr.add_child(val)
		var bar := ProgressBar.new()
		bar.custom_minimum_size = Vector2(0, 10)
		bar.min_value = 0.0
		bar.max_value = 1.0
		bar.show_percentage = false
		var bg_sb := StyleBoxFlat.new()
		bg_sb.border_width_left = 1
		bg_sb.border_width_right = 1
		bg_sb.border_width_top = 1
		bg_sb.border_width_bottom = 1
		bar.add_theme_stylebox_override("background", bg_sb)
		var fill_sb := StyleBoxFlat.new()
		bar.add_theme_stylebox_override("fill", fill_sb)
		cell.add_child(bar)
		profile_gauges_box.add_child(cell)
		profile_gauge_cells.append({ "box": cell, "lbl": lbl, "val": val, "bar": bar, "bg": bg_sb, "fill": fill_sb })

	var cap_sz := _scaled_font(12)
	for i in profile_gauge_cells.size():
		var c: Dictionary = profile_gauge_cells[i]
		var box := c.box as VBoxContainer
		box.visible = i < gauges.size()
		if box.visible:
			var g: Dictionary = gauges[i]
			var lbl := c.lbl as Label
			var val := c.val as Label
			var bar := c.bar as ProgressBar
			var bg_sb := c.bg as StyleBoxFlat
			var fill_sb := c.fill as StyleBoxFlat
			lbl.text = str(g.get("label", ""))
			lbl.add_theme_font_size_override("font_size", cap_sz)
			lbl.add_theme_color_override("font_color", text_col)
			val.text = str(g.get("value_text", ""))
			val.add_theme_font_size_override("font_size", cap_sz)
			val.add_theme_color_override("font_color", _slot_color(int(g.get("slot", 0))))
			bar.value = clampf(float(g.get("ratio", 0.0)), 0.0, 1.0)
			bg_sb.bg_color = bg_col.darkened(0.25)
			bg_sb.border_color = dim_col
			fill_sb.bg_color = _slot_color(int(g.get("slot", 0)))

	var psize := int(p.get("portrait_size", 0))
	var rgba: PackedByteArray = p.get("portrait_rgba", PackedByteArray())
	if psize > 0 and rgba.size() == psize * psize * 4:
		var img := Image.create_from_data(psize, psize, false, Image.FORMAT_RGBA8, rgba)
		profile_portrait.texture = ImageTexture.create_from_image(img)
		profile_portrait.visible = true
		profile_no_portrait.visible = false
	else:
		profile_portrait.texture = null
		profile_portrait.visible = false
		profile_no_portrait.visible = true
		profile_no_portrait.add_theme_color_override("font_color", dim_col)

	var lines: Array = p.lines
	_ensure_label_pool(profile_lines_box, lines.size(), 14)
	for i in lines.size():
		var r: Dictionary = lines[i]
		var lbl := profile_lines_box.get_child(i) as Label
		lbl.text = str(r.text)
		lbl.add_theme_color_override("font_color", _slot_color(int(r.slot)))
	profile_footer.text = str(p.get("footer", ""))
	profile_footer.add_theme_color_override("font_color", dim_col)


func _refresh_end_screen(bg_col: Color, text_col: Color, dim_col: Color) -> void:
	var e: Dictionary = sim.end_screen()
	if not e.has("title"):
		end_panel.visible = false
		return
	end_panel.visible = true
	_set_panel_bg(end_panel, bg_col, _role("ui_highlight"))
	end_title.text = str(e.title)
	end_title.add_theme_color_override("font_color", _slot_color(int(e.title_slot)))
	var lines: PackedStringArray = e.lines
	_ensure_label_pool(end_lines_box, lines.size(), 16)
	for i in lines.size():
		var lbl := end_lines_box.get_child(i) as Label
		lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		lbl.text = lines[i]
		lbl.add_theme_color_override("font_color", text_col)
	end_footer.text = str(e.footer)
	end_footer.add_theme_color_override("font_color", dim_col)


func _display_modal_dict(m: Dictionary) -> void:
	if not m.has("title"):
		modal_panel.visible = false
		last_modal_title = ""
		return
	var bg_col := _role("ui_background")
	var hi_col := _role("ui_highlight")
	var dim_col := _role("ui_text_dim")
	modal_panel.visible = true
	_set_panel_bg(modal_panel, bg_col, hi_col)
	var title_s := str(m.title)
	if title_s != last_modal_title:
		last_modal_title = title_s
		modal_scroll.scroll_vertical = 0
	modal_title.text = title_s
	modal_title.add_theme_color_override("font_color", hi_col)
	var lines: Array = m.lines
	_ensure_label_pool(modal_lines_box, lines.size(), 14)
	for i in lines.size():
		var r: Dictionary = lines[i]
		var lbl := modal_lines_box.get_child(i) as Label
		lbl.text = str(r.text)
		lbl.add_theme_color_override("font_color", _slot_color(int(r.slot)))
	modal_footer.text = str(m.get("footer", ""))
	modal_footer.add_theme_color_override("font_color", dim_col)


# ---------------------------------------------------------------------------
# Process & Optimized Drawing (with Camera Frustum Culling)
# ---------------------------------------------------------------------------

func _process(delta: float) -> void:
	if screen_mode == ScreenMode.PLAYING and sim != null:
		var interval: float = REPEAT_INTERVALS[clampi(int(settings.repeat_speed), 0, REPEAT_INTERVALS.size() - 1)]
		if held_dir_key != -1 and not settings_panel.visible and not sim.blocks_movement_repeat():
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

		if not settings_panel.visible and not sim.blocks_movement_repeat() and sim.is_auto_running():
			var auto_int: float = AUTO_STEP_INTERVALS[clampi(int(settings.repeat_speed), 0, AUTO_STEP_INTERVALS.size() - 1)]
			auto_step_timer += delta
			if auto_step_timer >= auto_int:
				auto_step_timer = 0.0
				sim.step_auto()
		else:
			auto_step_timer = 0.0

		if sim.revision() != drawn_ui_revision:
			_refresh()

		if sfx != null:
			for cue in sim.drain_audio_cues():
				sfx.play_cue(cue)

	if screenshot_path != "":
		frames += 1
		if frames == 20:
			await RenderingServer.frame_post_draw
			get_viewport().get_texture().get_image().save_png(screenshot_path)
			get_tree().quit()


func _visible_tile_bounds() -> Rect2i:
	if map_size == Vector2i.ZERO:
		return Rect2i()
	var vp := get_viewport_rect().size
	var z := maxf(camera.zoom.x, 0.1)
	var half := (vp * 0.5) / z
	var tl := camera.position - half
	var br := camera.position + half
	var x0 := clampi(int(floor(tl.x / TILE)) - 1, 0, map_size.x)
	var y0 := clampi(int(floor(tl.y / TILE)) - 1, 0, map_size.y)
	var x1 := clampi(int(ceil(br.x / TILE)) + 1, 0, map_size.x)
	var y1 := clampi(int(ceil(br.y / TILE)) + 1, 0, map_size.y)
	return Rect2i(x0, y0, maxi(0, x1 - x0), maxi(0, y1 - y0))


func _draw_sprites(canvas: CanvasItem) -> void:
	if map_size == Vector2i.ZERO or screen_mode != ScreenMode.PLAYING:
		return
	var b := _visible_tile_bounds()
	for y in range(b.position.y, b.end.y):
		for x in range(b.position.x, b.end.x):
			var i := y * map_size.x + x
			var code := tiles[i]
			if code == 0 or visible_cells[i] != 1:
				continue
			var rect := Rect2(x * TILE, y * TILE, TILE, TILE)
			var is_wall := code == 2
			var tex: Texture2D = wall_tex if is_wall else floor_tex
			if tex != null:
				canvas.draw_texture_rect(tex, rect, false)
			if code == 3 or code == 4:
				var stairs: Texture2D = stairs_down_tex if code == 3 else stairs_up_tex
				if stairs != null:
					canvas.draw_texture_rect(stairs, rect, false)
	for pass_creatures in [false, true]:
		for e in entities:
			if bool(e.is_creature) != pass_creatures or bool(e.dead):
				continue
			var ex := int(e.x)
			var ey := int(e.y)
			if ex < b.position.x or ex >= b.end.x or ey < b.position.y or ey >= b.end.y:
				continue
			var tex := _load_index_sprite(str(e.sprite), str(e.get("tags", "")))
			if tex != null:
				var rect := Rect2(ex * TILE, ey * TILE, TILE, TILE)
				canvas.draw_texture_rect(tex, rect, false)


func _draw_overlay(canvas: CanvasItem) -> void:
	if map_size == Vector2i.ZERO or screen_mode != ScreenMode.PLAYING:
		return
	var b := _visible_tile_bounds()
	var font := ThemeDB.fallback_font
	for y in range(b.position.y, b.end.y):
		for x in range(b.position.x, b.end.x):
			var i := y * map_size.x + x
			var code := tiles[i]
			if code == 0:
				continue
			var seen := visible_cells[i] == 1
			var rect := Rect2(x * TILE, y * TILE, TILE, TILE)
			var is_wall := code == 2
			var has_tex := seen and ((wall_tex if is_wall else floor_tex) != null)
			if not has_tex:
				var role := "wall" if is_wall else "floor"
				if not seen:
					role += "_remembered"
				elif not is_wall and (x * 7 + y * 13 + x * y) % 9 == 0:
					role = "floor_alt"
				canvas.draw_rect(rect, _role(role))
			if code == 3 or code == 4:
				var stairs: Texture2D = stairs_down_tex if code == 3 else stairs_up_tex
				if not (seen and stairs != null):
					var glyph := ">" if code == 3 else "<"
					var col := _role("stairs_down") if seen else _role("ui_text_dim")
					canvas.draw_string(font, rect.position + Vector2(TILE * 0.25, TILE * 0.75), glyph, HORIZONTAL_ALIGNMENT_LEFT, -1, int(TILE * 0.72), col)

	for o in overlays:
		var ox := int(o.x)
		var oy := int(o.y)
		if ox < b.position.x or ox >= b.end.x or oy < b.position.y or oy >= b.end.y:
			continue
		var orect := Rect2(ox * TILE, oy * TILE, TILE, TILE)
		var ocol := _slot_color(int(o.palette_index))
		var ofill := ocol
		ofill.a = 0.22
		canvas.draw_rect(orect, ofill, true)
		canvas.draw_string(font, orect.position + Vector2(TILE * 0.14, TILE * 0.42), str(o.glyph), HORIZONTAL_ALIGNMENT_LEFT, -1, int(TILE * 0.42), ocol)

	var show_bars := bool(settings.get("show_health_bars", true))
	var hi_col := _role("ui_highlight")
	var danger_col := _role("ui_danger")
	for pass_creatures in [false, true]:
		for e in entities:
			if bool(e.is_creature) != pass_creatures:
				continue
			var ex := int(e.x)
			var ey := int(e.y)
			if ex < b.position.x or ex >= b.end.x or ey < b.position.y or ey >= b.end.y:
				continue
			var tex := _load_index_sprite(str(e.sprite), str(e.get("tags", ""))) if not bool(e.dead) else null
			if tex == null:
				var rect := Rect2(ex * TILE, ey * TILE, TILE, TILE)
				var glyph: String = "%" if bool(e.dead) else str(e.glyph)
				var col := danger_col if bool(e.dead) else _slot_color(int(e.palette_index))
				canvas.draw_string(font, rect.position + Vector2(TILE * 0.25, TILE * 0.75), glyph, HORIZONTAL_ALIGNMENT_LEFT, -1, int(TILE * 0.72), col)
			if show_bars and bool(e.is_creature) and not bool(e.dead):
				var hp := int(e.get("hp", -1))
				var max_hp := int(e.get("max_hp", -1))
				if max_hp > 0 and hp >= 0 and hp < max_hp:
					var ratio := clampf(float(hp) / float(max_hp), 0.0, 1.0)
					var bar_w := float(TILE - 12)
					var bx := ex * TILE + 6.0
					var by := ey * TILE + float(TILE) - 5.0
					canvas.draw_rect(Rect2(bx, by, bar_w, 3.0), Color(0, 0, 0, 0.75), true)
					var fill_col := danger_col if bool(e.get("hostile", false)) else hi_col
					canvas.draw_rect(Rect2(bx, by, bar_w * ratio, 3.0), fill_col, true)

	var c: Dictionary = sim.cursor()
	if c.has("x"):
		var crect := Rect2(int(c.x) * TILE, int(c.y) * TILE, TILE, TILE)
		var col := _slot_color(int(c.slot))
		var fill := col
		fill.a = 0.25
		canvas.draw_rect(crect, fill, true)
		canvas.draw_rect(crect, col, false, 2.0)


# ---------------------------------------------------------------------------
# Input Routing
# ---------------------------------------------------------------------------

func _world_tile_under_mouse() -> Vector2i:
	return Vector2i((get_global_mouse_position() / TILE).floor())


func _apply_zoom(delta_step: int) -> void:
	zoom_idx = clampi(zoom_idx + delta_step, 0, ZOOM_STEPS.size() - 1)
	var z: float = ZOOM_STEPS[zoom_idx]
	camera.zoom = Vector2(z, z)
	map_sprites.queue_redraw()
	map_overlay.queue_redraw()


func _unhandled_input(event: InputEvent) -> void:
	if settings_panel.visible:
		if event is InputEventKey and event.pressed and event.keycode == KEY_ESCAPE:
			settings_panel.visible = false
			get_viewport().set_input_as_handled()
		return

	if screen_mode != ScreenMode.PLAYING:
		if event is InputEventKey and event.pressed and not event.echo:
			if event.keycode == KEY_ESCAPE:
				if modal_panel.visible:
					_close_modal_any()
				elif screen_mode == ScreenMode.CHAR_CREATE:
					_show_title_screen()
			elif (event.keycode == KEY_F1 or (event.keycode == KEY_SLASH and event.shift_pressed)) and screen_mode == ScreenMode.TITLE:
				if modal_panel.visible and title_modal_kind == "controls":
					_close_modal_any()
				else:
					_open_title_modal("controls")
		return

	if sim == null:
		return
	var vp := get_viewport().get_visible_rect().size
	if event is InputEventMouseMotion:
		var m := get_viewport().get_mouse_position()
		var t := _world_tile_under_mouse()
		sim.mouse_move(m.x, m.y, t.x, t.y)
		if bool(settings.show_hover_tooltip) and t != last_hover_tile:
			last_hover_tile = t
			var summary := sim.hover_summary(t.x, t.y)
			hover_label.visible = summary != ""
			hover_label.text = summary
		return
	if event is InputEventMouseButton and event.pressed:
		var m := get_viewport().get_mouse_position()
		if event.button_index == MOUSE_BUTTON_WHEEL_UP:
			if not sim.mouse_wheel(1.0, m.x, m.y):
				_apply_zoom(1)
			return
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
			if not sim.mouse_wheel(-1.0, m.x, m.y):
				_apply_zoom(-1)
			return
		elif event.button_index == MOUSE_BUTTON_LEFT or event.button_index == MOUSE_BUTTON_RIGHT:
			var t := _world_tile_under_mouse()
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
		if key == KEY_MINUS or key == KEY_KP_SUBTRACT:
			_apply_zoom(-1)
			return
		elif key == KEY_EQUAL or key == KEY_KP_ADD:
			_apply_zoom(1)
			return
		if DIR_KEYCODES.has(key):
			held_dir_key = key
			hold_timer = 0.0
			repeat_timer = 0.0
		sim.key_input(key, event.shift_pressed)
