extends Control
## Title Screen and Character Creation UI.

const XIANLU_VERSION := "v0.5.30"
const CharWizardUiScript = preload("res://char_wizard_ui.gd")

var sim: XianluSim:
	set(v):
		sim = v
		if char_wizard != null:
			char_wizard.sim = v
var mods_dir := "":
	set(v):
		mods_dir = v
		if char_wizard != null:
			char_wizard.mods_dir = v
var char_wizard: PanelContainer
var char_world_seed := 42:
	set(v):
		char_world_seed = v
		if char_wizard != null:
			char_wizard.char_world_seed = v

# Title Screen
var title_backdrop: ColorRect
var title_scroll: ScrollContainer
var title_panel: PanelContainer
var title_heading: Label
var title_sub: Label
var title_meta: Label
var title_btn_continue: Button
var title_save_lbl: Label
var title_btn_saves: Button
var title_btn_new: Button
var title_btn_sect: Button
var title_btn_tutorials: Button
var title_btn_dev_arena: Button
var title_btn_controls: Button
var title_btn_settings: Button
var title_btn_mods: Button
var title_btn_changelog: Button
var title_btn_discord: Button
var title_btn_quit: Button
var _latest_save_slot_id := "quicksave"

# Character Creation Screen (hosted in char_wizard_ui.gd)
var char_panel: PanelContainer

# 20-Chapter Tutorial Academy Screen
var tutorial_panel: PanelContainer
var tut_left_scroll: ScrollContainer
var tut_steps_scroll: ScrollContainer
var tut_detail_panel: PanelContainer
var tut_heading_lbl: Label
var tut_progress_lbl: Label
var tut_next_btn: Button
var tut_chap_title_lbl: Label
var tut_chap_diff_lbl: Label
var tut_chap_sum_lbl: Label
var tut_chap_example_lbl: Label
var tut_steps_box: VBoxContainer
var tut_safe_chk: CheckBox
var tut_back_btn: Button
var tut_comp_btn: Button
var tut_start_btn: Button
var tut_tier_tab := 0
var tut_tier_btns: Array[Button] = []
var tut_chap_btns: Array[Button] = []
var tut_chapters_cache: Array = []
var _tut_cache_mobile := false
var selected_tutorial_chapter := 1
var _last_eval: Dictionary = {}
var _col_text := Color.WHITE
var _col_hi := Color.GOLD
var _col_danger := Color.INDIAN_RED

var _theme
var _callbacks := {}


func build(_ui_layer: CanvasLayer, theme, callbacks: Dictionary) -> void:
	_theme = theme
	_callbacks = callbacks
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_build_title_screen()
	_build_tutorial_screen()
	_build_char_create_screen()


class TitleAtmosphereLayer extends Control:
	var _t := 0.0
	var _accum := 0.0
	var _motes: Array[Vector4] = []  # x_norm, y_norm, speed, phase

	func _init() -> void:
		mouse_filter = Control.MOUSE_FILTER_IGNORE
		set_anchors_preset(Control.PRESET_FULL_RECT)
		for i in 22:
			var fx := fposmod(float(i) * 0.6180339 + 0.07, 1.0)
			var fy := fposmod(float(i) * 0.3719 + 0.12, 1.0)
			var spd := 0.012 + fposmod(float(i) * 0.13, 0.022)
			var ph := float(i) * 1.37
			_motes.append(Vector4(fx, fy, spd, ph))

	func _process(delta: float) -> void:
		if not is_visible_in_tree():
			return
		_t += delta
		_accum += delta
		if _accum >= 0.033:
			_accum = 0.0
			queue_redraw()

	func _draw() -> void:
		var sz := size
		if sz.x <= 1.0 or sz.y <= 1.0:
			return
		# Subtle drifting twilight mist bands across lower third
		var mist_y1 := sz.y * 0.72 + sin(_t * 0.35) * 8.0
		var mist_y2 := sz.y * 0.84 + cos(_t * 0.25) * 6.0
		draw_rect(Rect2(0.0, mist_y1, sz.x, 34.0), Color(0.24, 0.38, 0.50, 0.11), true)
		draw_rect(Rect2(0.0, mist_y2, sz.x, 42.0), Color(0.18, 0.28, 0.42, 0.14), true)
		# Floating golden lantern motes & pale-jade spirit wisps
		for i in _motes.size():
			var m := _motes[i]
			var px := fposmod(m.x + sin(_t * 0.45 + m.w) * 0.018, 1.0) * sz.x
			var py := fposmod(m.y - _t * m.z, 1.0) * sz.y
			var alpha := 0.32 + 0.38 * (0.5 + 0.5 * sin(_t * 1.9 + m.w))
			var col := Color(0.98, 0.84, 0.46, alpha) if (i % 3 != 0) else Color(0.56, 0.94, 0.86, alpha * 0.85)
			draw_rect(Rect2(roundf(px), roundf(py), 3.0, 3.0), col, true)
			draw_rect(Rect2(roundf(px) - 2.0, roundf(py) - 2.0, 7.0, 7.0), Color(col.r, col.g, col.b, alpha * 0.18), true)


func _build_title_screen() -> void:
	title_backdrop = ColorRect.new()
	title_backdrop.set_anchors_preset(Control.PRESET_FULL_RECT)
	title_backdrop.color = Color(0.035, 0.05, 0.10, 1.0)
	add_child(title_backdrop)

	var pano_tex: Texture2D = _theme._load_ui_tex("title_panorama")
	if pano_tex != null:
		var pano := TextureRect.new()
		pano.texture = pano_tex
		pano.set_anchors_preset(Control.PRESET_FULL_RECT)
		pano.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		pano.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_COVERED
		pano.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
		pano.mouse_filter = Control.MOUSE_FILTER_IGNORE
		title_backdrop.add_child(pano)

		var scrim := ColorRect.new()
		scrim.set_anchors_preset(Control.PRESET_FULL_RECT)
		scrim.color = Color(0.03, 0.05, 0.09, 0.28)
		scrim.mouse_filter = Control.MOUSE_FILTER_IGNORE
		title_backdrop.add_child(scrim)

	var atmo := TitleAtmosphereLayer.new()
	title_backdrop.add_child(atmo)

	title_scroll = ScrollContainer.new()
	title_scroll.set_anchors_preset(Control.PRESET_FULL_RECT)
	title_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	title_backdrop.add_child(title_scroll)

	var center := CenterContainer.new()
	center.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	center.size_flags_vertical = Control.SIZE_EXPAND_FILL
	title_scroll.add_child(center)

	var pad_margin := MarginContainer.new()
	pad_margin.add_theme_constant_override("margin_top", 10)
	pad_margin.add_theme_constant_override("margin_bottom", 10)
	pad_margin.add_theme_constant_override("margin_left", 10)
	pad_margin.add_theme_constant_override("margin_right", 10)
	center.add_child(pad_margin)

	title_panel = _theme.make_panel(22)
	title_panel.custom_minimum_size = Vector2(560, 0)
	pad_margin.add_child(title_panel)

	var tvbox := VBoxContainer.new()
	tvbox.add_theme_constant_override("separation", 8)
	title_panel.add_child(tvbox)

	title_heading = _theme.make_label(34)
	title_heading.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	title_heading.text = "仙 路   ·   X I A N L U"
	tvbox.add_child(title_heading)

	title_sub = _theme.make_label(15)
	title_sub.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	title_sub.text = "Cultivation Roguelike · Family & Lineage · Jianghu & Heavenly Court"
	tvbox.add_child(title_sub)

	var spacer := Control.new()
	spacer.custom_minimum_size = Vector2(0, 4)
	tvbox.add_child(spacer)

	title_btn_continue = _theme.make_button("Continue Journey", 16, true)
	title_btn_continue.pressed.connect(_on_title_continue)
	tvbox.add_child(title_btn_continue)

	title_save_lbl = _theme.make_label(12)
	title_save_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	tvbox.add_child(title_save_lbl)

	title_btn_saves = _theme.make_button("Load & Manage Saves", 15, false)
	title_btn_saves.pressed.connect(func() -> void:
		if _callbacks.has("open_save_manager"):
			_callbacks.open_save_manager.call()
	)
	tvbox.add_child(title_btn_saves)

	title_btn_new = _theme.make_button("New Journey: Character Creation", 16, true)
	title_btn_new.pressed.connect(func() -> void: _callbacks.open_char_create.call(false))
	tvbox.add_child(title_btn_new)

	title_btn_sect = _theme.make_button("Found a Sect: Colony Focus Mode", 16, false)
	title_btn_sect.pressed.connect(func() -> void: _callbacks.open_char_create.call(true))
	tvbox.add_child(title_btn_sect)

	title_btn_tutorials = _theme.make_button("Tutorials: 20-Chapter Academy", 16, true)
	title_btn_tutorials.pressed.connect(func() -> void: open_tutorial_academy(selected_tutorial_chapter))
	tvbox.add_child(title_btn_tutorials)

	title_btn_dev_arena = _theme.make_button("Dev Playtest Arena (F12)", 15, false)
	title_btn_dev_arena.visible = false
	title_btn_dev_arena.pressed.connect(func() -> void:
		if _callbacks.has("open_dev_arena"):
			_callbacks.open_dev_arena.call()
	)
	tvbox.add_child(title_btn_dev_arena)

	title_btn_controls = _theme.make_button("Dao Compendium & Controls (?)", 15, false)
	title_btn_controls.pressed.connect(func() -> void: _callbacks.open_title_modal.call("controls"))
	tvbox.add_child(title_btn_controls)

	title_btn_settings = _theme.make_button("Settings: UI Scale, Touch & Mods", 15, false)
	title_btn_settings.pressed.connect(func() -> void: _callbacks.open_settings.call())
	tvbox.add_child(title_btn_settings)

	title_btn_mods = _theme.make_button("Mod Manager", 15, false)
	title_btn_mods.pressed.connect(func() -> void: _callbacks.open_title_modal.call("mod_report"))
	tvbox.add_child(title_btn_mods)

	var foot_row := HBoxContainer.new()
	foot_row.add_theme_constant_override("separation", 8)
	tvbox.add_child(foot_row)

	title_btn_changelog = _theme.make_button("What's New (%s)" % XIANLU_VERSION, 14, false)
	title_btn_changelog.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_btn_changelog.pressed.connect(func() -> void: _callbacks.open_title_modal.call("changelog"))
	foot_row.add_child(title_btn_changelog)

	title_btn_discord = _theme.make_button("Join Discord", 14, false)
	title_btn_discord.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_btn_discord.tooltip_text = "Open the Xianlu community Discord server (https://discord.gg/2wW9WBNRtT)"
	title_btn_discord.pressed.connect(func() -> void: OS.shell_open("https://discord.gg/2wW9WBNRtT"))
	foot_row.add_child(title_btn_discord)

	title_btn_quit = _theme.make_button("Quit to Desktop", 14, false)
	title_btn_quit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_btn_quit.pressed.connect(func() -> void: _callbacks.quit.call())
	foot_row.add_child(title_btn_quit)

	_theme.configure_touch_scroll(title_scroll)
	title_meta = _theme.make_label(12)
	title_meta.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	tvbox.add_child(title_meta)


func _build_char_create_screen() -> void:
	char_wizard = CharWizardUiScript.new()
	char_wizard.sim = sim
	char_wizard.mods_dir = mods_dir
	char_wizard.char_world_seed = char_world_seed
	char_wizard.build(_theme, _callbacks)
	add_child(char_wizard)
	char_panel = char_wizard


func populate_options() -> void:
	if char_wizard != null:
		char_wizard.sim = sim
		char_wizard.mods_dir = mods_dir
		char_wizard.populate_options()


func set_wizard_stage(stage_idx: int) -> void:
	if char_wizard != null:
		char_wizard.set_stage(stage_idx)


func open_family_demo() -> void:
	if char_wizard != null:
		char_wizard.open_family_demo()


func open_weaver_preview(step_yrs: int = 300) -> void:
	if char_wizard != null:
		char_wizard.open_weaver_preview(step_yrs)


func open_weaver_towns_preview(step_yrs: int = 400) -> void:
	if char_wizard != null:
		char_wizard.open_weaver_towns_preview(step_yrs)


func show_title() -> Dictionary:
	if char_wizard != null:
		char_wizard.visible = false
	if tutorial_panel != null:
		tutorial_panel.visible = false
	title_backdrop.visible = true
	if sim == null:
		return {}
	var info: Dictionary = sim.title_info(mods_dir)
	var has_save := bool(info.get("has_quicksave", false))
	var save_cnt := int(info.get("save_count", 0))
	_latest_save_slot_id = str(info.get("latest_slot_id", "quicksave"))
	var qsum := str(info.get("quicksave_summary", ""))
	title_btn_continue.disabled = not has_save
	if has_save:
		var cname := qsum.split("·")[0].strip_edges()
		title_btn_continue.text = ("Continue Journey: %s" % cname) if cname != "" else "Continue Journey"
		title_save_lbl.text = qsum
		title_save_lbl.add_theme_color_override("font_color", Color.html("#f2d891"))
	else:
		title_btn_continue.text = "Continue Journey"
		title_save_lbl.text = "(No saves found yet, start a New Journey or Import Save)"
		title_save_lbl.add_theme_color_override("font_color", Color.html("#98b0be"))
	if title_btn_saves != null:
		title_btn_saves.text = "Load & Manage Saves (%d)" % save_cnt if save_cnt > 0 else "Load & Manage Saves (Import)"
	var m_cnt := int(info.get("mod_count", 0))
	var m_err := int(info.get("mod_errors", 0))
	title_btn_mods.text = "Mod Manager (%d mods, %d errors)" % [m_cnt, m_err]
	title_meta.text = "%s   |   %s   |   Mods: %d (%d error(s))" % [XIANLU_VERSION, str(info.get("biome_name", "Xianlu")), m_cnt, m_err]
	return info


func open_char_create(sect_mode: bool, default_permadeath: bool) -> void:
	title_backdrop.visible = false
	if tutorial_panel != null:
		tutorial_panel.visible = false
	if char_wizard != null:
		char_wizard.same_world_mode = false
		char_wizard.same_world_retire = false
		char_wizard.sim = sim
		char_wizard.mods_dir = mods_dir
		char_wizard.char_world_seed = char_world_seed
		char_wizard.open_wizard(sect_mode, default_permadeath, 0)


func open_same_world_char_create(retire_living: bool, skip_years: int = 0) -> void:
	title_backdrop.visible = false
	if tutorial_panel != null:
		tutorial_panel.visible = false
	if char_wizard != null:
		char_wizard.sim = sim
		char_wizard.mods_dir = mods_dir
		char_wizard.char_world_seed = char_world_seed
		char_wizard.open_same_world(retire_living, skip_years)


func hide_all() -> void:
	title_backdrop.visible = false
	if char_wizard != null:
		char_wizard.visible = false
	if tutorial_panel != null:
		tutorial_panel.visible = false


func set_startup_error(msg: String) -> void:
	title_meta.text = msg


func _on_title_continue() -> void:
	if sim == null:
		return
	var perm: bool = _callbacks.default_permadeath.call()
	if _latest_save_slot_id != "" and sim.has_method("load_save_slot"):
		var res: Dictionary = sim.load_save_slot(mods_dir, _latest_save_slot_id, perm)
		if bool(res.get("ok", false)):
			_callbacks.enter_playing.call()
			return
		title_meta.text = "Load error: %s" % str(res.get("message", "Unknown error"))
		return
	var err := sim.start_custom_game(mods_dir, {
		"seed": char_world_seed,
		"load_quicksave": true,
		"permadeath": perm,
	})
	if err != "":
		title_meta.text = "Load error: %s" % err
		return
	_callbacks.enter_playing.call()


func apply_layout(vp: Vector2) -> void:
	var compact := vp.y < 520.0 or vp.x < 920.0
	if title_panel != null:
		title_panel.custom_minimum_size = Vector2(minf(560.0, maxf(280.0, vp.x - 28.0)), 0)
	if char_wizard != null:
		char_wizard.apply_layout(vp)
	if tutorial_panel != null:
		tutorial_panel.offset_left = 0.0
		tutorial_panel.offset_right = 0.0
		tutorial_panel.offset_top = 0.0
		tutorial_panel.offset_bottom = 0.0
		tutorial_panel.anchor_left = 0.02 if compact else 0.05
		tutorial_panel.anchor_right = 0.98 if compact else 0.95
		tutorial_panel.anchor_top = 0.03 if compact else 0.06
		tutorial_panel.anchor_bottom = 0.97 if compact else 0.94
	if tut_heading_lbl != null:
		tut_heading_lbl.add_theme_font_size_override("font_size", 16 if compact else 22)
	if tut_left_scroll != null:
		tut_left_scroll.custom_minimum_size.x = clampf(vp.x * 0.30, 175.0, 340.0)
	if tut_back_btn != null and tut_comp_btn != null:
		tut_back_btn.text = "Back" if vp.x < 720.0 else _theme.strip_keybind("Back to Title (Esc)")
		tut_comp_btn.text = "Compendium" if vp.x < 720.0 else _theme.strip_keybind("Search Dao Compendium (?)")


func retheme(bg_col: Color, panel_col: Color, hi_col: Color, text_col: Color, dim_col: Color) -> void:
	_col_text = text_col
	_col_hi = hi_col
	title_backdrop.color = bg_col
	_theme.set_panel_bg(title_panel, panel_col, hi_col)
	title_heading.add_theme_color_override("font_color", hi_col)
	title_sub.add_theme_color_override("font_color", text_col)
	title_meta.add_theme_color_override("font_color", dim_col)
	title_save_lbl.add_theme_color_override("font_color", dim_col)
	if title_btn_controls != null:
		var ctrl_cap: String = _theme.strip_keybind("Dao Compendium & Controls (?)")
		title_btn_controls.text = ctrl_cap
	if tut_back_btn != null:
		var tback_cap: String = _theme.strip_keybind("Back to Title (Esc)")
		tut_back_btn.text = tback_cap
	if tut_comp_btn != null:
		var tcomp_cap: String = _theme.strip_keybind("Search Dao Compendium (?)")
		tut_comp_btn.text = tcomp_cap
	for pair in [
		[title_btn_continue, true],
		[title_btn_saves, false],
		[title_btn_new, true],
		[title_btn_sect, false],
		[title_btn_tutorials, true],
		[title_btn_dev_arena, false],
		[title_btn_controls, true],
		[title_btn_settings, false],
		[title_btn_mods, false],
		[title_btn_changelog, false],
		[title_btn_discord, false],
		[title_btn_quit, false],
	]:
		if pair[0] != null:
			_theme.restyle_button(pair[0], bg_col, panel_col, hi_col, text_col, dim_col, pair[1])

	if tutorial_panel != null:
		_theme.set_panel_bg(tutorial_panel, bg_col, hi_col)
		if tut_detail_panel != null:
			_theme.set_panel_bg(tut_detail_panel, panel_col, dim_col)
		tut_heading_lbl.add_theme_color_override("font_color", hi_col)
		tut_chap_title_lbl.add_theme_color_override("font_color", hi_col)
		tut_chap_diff_lbl.add_theme_color_override("font_color", dim_col)
		tut_chap_sum_lbl.add_theme_color_override("font_color", text_col)
		tut_chap_example_lbl.add_theme_color_override("font_color", hi_col)
		tut_safe_chk.add_theme_color_override("font_color", text_col)
		for l_node in tut_steps_box.get_children():
			if l_node is Label:
				(l_node as Label).add_theme_color_override("font_color", text_col)
		for i in tut_chap_btns.size():
			var btn_ch := int(tut_chap_btns[i].get_meta("chapter_id", i + 1))
			_theme.restyle_button(tut_chap_btns[i], bg_col, panel_col, hi_col, text_col, dim_col, btn_ch == selected_tutorial_chapter, 13)
		_theme.restyle_button(tut_back_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 14)
		_theme.restyle_button(tut_comp_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 14)
		_theme.restyle_button(tut_start_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 15)
	_theme.configure_touch_scroll(tut_left_scroll)
	_theme.configure_touch_scroll(tut_steps_scroll)
	if char_wizard != null:
		char_wizard.retheme(bg_col, panel_col, hi_col, text_col, dim_col)


func _build_tutorial_screen() -> void:
	tutorial_panel = _theme.make_panel(16, true)
	tutorial_panel.visible = false
	tutorial_panel.clip_contents = true
	tutorial_panel.anchor_left = 0.05
	tutorial_panel.anchor_right = 0.95
	tutorial_panel.anchor_top = 0.06
	tutorial_panel.anchor_bottom = 0.94
	add_child(tutorial_panel)

	var outer := VBoxContainer.new()
	outer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	outer.size_flags_vertical = Control.SIZE_EXPAND_FILL
	outer.add_theme_constant_override("separation", 10)
	tutorial_panel.add_child(outer)

	tut_heading_lbl = _theme.make_label(22)
	tut_heading_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tut_heading_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	tut_heading_lbl.text = "Xianlu Tutorial Academy, 20 Hands-On Chapters (Zero-Reward Sandbox)"
	outer.add_child(tut_heading_lbl)

	var prog_row := HBoxContainer.new()
	prog_row.add_theme_constant_override("separation", 10)
	outer.add_child(prog_row)
	tut_progress_lbl = _theme.make_label(13)
	tut_progress_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tut_progress_lbl.text = "Academy Mastery: 0 / 20 Completed"
	prog_row.add_child(tut_progress_lbl)
	tut_next_btn = _theme.make_button("Suggested Next: Ch. 1", 12, true)
	tut_next_btn.pressed.connect(func() -> void:
		var nxt := _first_incomplete_chapter()
		selected_tutorial_chapter = nxt
		tut_tier_tab = _tier_for_chapter(nxt)
		_refresh_tutorial_academy()
	)
	prog_row.add_child(tut_next_btn)

	var tier_row := HFlowContainer.new()
	tier_row.add_theme_constant_override("h_separation", 8)
	tier_row.add_theme_constant_override("v_separation", 4)
	tier_row.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	tier_row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	outer.add_child(tier_row)
	var track_names := [
		"1. Foundations (5)",
		"2. World & Combat (5)",
		"3. Core & Jianghu (5)",
		"4. Grandmaster (5)",
	]
	for ti in 4:
		var t_idx := ti
		var tbtn: Button = _theme.make_button(track_names[ti], 13, ti == 0)
		tbtn.custom_minimum_size = Vector2(120, 32)
		tbtn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		tbtn.pressed.connect(func() -> void:
			tut_tier_tab = t_idx
			var tr_list := _chapters_in_track(t_idx)
			if not tr_list.is_empty():
				var cur_in_track := false
				for tc in tr_list:
					if int(tc.get("chapter", 0)) == selected_tutorial_chapter:
						cur_in_track = true
						break
				if not cur_in_track:
					selected_tutorial_chapter = int(tr_list[0].get("chapter", 1))
			_refresh_tutorial_academy()
		)
		tier_row.add_child(tbtn)
		tut_tier_btns.append(tbtn)

	var cols := HBoxContainer.new()
	cols.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cols.size_flags_vertical = Control.SIZE_EXPAND_FILL
	cols.add_theme_constant_override("separation", 16)
	outer.add_child(cols)

	tut_left_scroll = ScrollContainer.new()
	tut_left_scroll.custom_minimum_size = Vector2(360, 0)
	tut_left_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	tut_left_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	cols.add_child(tut_left_scroll)
	_theme.configure_touch_scroll(tut_left_scroll)

	var left_col := VBoxContainer.new()
	left_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_col.add_theme_constant_override("separation", 8)
	tut_left_scroll.add_child(left_col)
	for i in 20:
		var btn: Button = _theme.make_button("Chapter %d" % (i + 1), 13, i == 0)
		btn.alignment = HORIZONTAL_ALIGNMENT_LEFT
		btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		btn.custom_minimum_size = Vector2(0, 40)
		btn.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		btn.set_meta("chapter_id", i + 1)
		btn.visible = false
		var b_ref := btn
		btn.pressed.connect(func() -> void:
			var ch_id := int(b_ref.get_meta("chapter_id", 1))
			selected_tutorial_chapter = ch_id
			tut_tier_tab = _tier_for_chapter(ch_id)
			_refresh_tutorial_academy()
		)
		left_col.add_child(btn)
		tut_chap_btns.append(btn)

	tut_detail_panel = _theme.make_panel(14)
	tut_detail_panel.clip_contents = true
	tut_detail_panel.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tut_detail_panel.size_flags_vertical = Control.SIZE_EXPAND_FILL
	cols.add_child(tut_detail_panel)

	var right_col := VBoxContainer.new()
	right_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_col.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_col.add_theme_constant_override("separation", 8)
	tut_detail_panel.add_child(right_col)

	tut_chap_title_lbl = _theme.make_label(20)
	tut_chap_title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tut_chap_title_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	right_col.add_child(tut_chap_title_lbl)
	tut_chap_diff_lbl = _theme.make_label(13)
	tut_chap_diff_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tut_chap_diff_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	right_col.add_child(tut_chap_diff_lbl)
	tut_chap_sum_lbl = _theme.make_label(14)
	tut_chap_sum_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tut_chap_sum_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	right_col.add_child(tut_chap_sum_lbl)
	tut_chap_example_lbl = _theme.make_label(13)
	tut_chap_example_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tut_chap_example_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	right_col.add_child(tut_chap_example_lbl)

	var steps_scroll := ScrollContainer.new()
	tut_steps_scroll = steps_scroll
	steps_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	steps_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	steps_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	right_col.add_child(steps_scroll)
	tut_steps_box = VBoxContainer.new()
	tut_steps_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tut_steps_box.add_theme_constant_override("separation", 5)
	steps_scroll.add_child(tut_steps_box)
	_theme.configure_touch_scroll(steps_scroll)

	tut_safe_chk = CheckBox.new()
	tut_safe_chk.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	tut_safe_chk.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tut_safe_chk.text = "Safe Practice Protection (Auto-rescue & heal on lethal hazards, drowning, or cauldron blasts)"
	tut_safe_chk.button_pressed = true
	tut_safe_chk.toggled.connect(func(on: bool) -> void:
		if _callbacks.has("set_safe_practice"):
			_callbacks.set_safe_practice.call(on)
	)
	right_col.add_child(tut_safe_chk)

	var foot := HBoxContainer.new()
	foot.add_theme_constant_override("separation", 10)
	outer.add_child(foot)
	tut_back_btn = _theme.make_button("Back to Title (Esc)", 14, false)
	tut_back_btn.pressed.connect(func() -> void: _callbacks.show_title.call())
	foot.add_child(tut_back_btn)
	tut_comp_btn = _theme.make_button("Search Dao Compendium (?)", 14, false)
	tut_comp_btn.pressed.connect(func() -> void:
		if _callbacks.has("open_compendium"):
			var ch_cat := selected_tutorial_chapter
			match ch_cat:
				1: ch_cat = 1
				2: ch_cat = 2
				3: ch_cat = 3
				4: ch_cat = 4
				5: ch_cat = 5
				6: ch_cat = 4
				7: ch_cat = 2
				8: ch_cat = 1
				9: ch_cat = 1
				10: ch_cat = 6
				11: ch_cat = 2
				12: ch_cat = 3
				13: ch_cat = 5
				14: ch_cat = 5
				15: ch_cat = 5
				16: ch_cat = 6
				17: ch_cat = 6
				18: ch_cat = 5
				_: ch_cat = 0
			_callbacks.open_compendium.call(ch_cat)
		else:
			_callbacks.open_title_modal.call("controls")
	)
	foot.add_child(tut_comp_btn)
	var sp := Control.new()
	sp.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	foot.add_child(sp)
	tut_start_btn = _theme.make_button("Start Chapter Lesson", 15, true)
	tut_start_btn.pressed.connect(_start_selected_tutorial)
	foot.add_child(tut_start_btn)


func _tier_for_chapter(ch: int) -> int:
	for c in tut_chapters_cache:
		if c is Dictionary and int(c.get("chapter", 0)) == ch:
			return clampi(int(c.get("track", 0)), 0, 3)
	match ch:
		1, 2, 3, 4, 5: return 0
		6, 7, 8, 9, 10: return 1
		11, 12, 13, 14, 15: return 2
		_: return 3


func _chapters_in_track(track_idx: int) -> Array:
	var list: Array = []
	for c in tut_chapters_cache:
		if c is Dictionary and int(c.get("track", _tier_for_chapter(int(c.get("chapter", 1))))) == track_idx:
			list.append(c)
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool:
		var oa := int(a.get("track_order", int(a.get("chapter", 0))))
		var ob := int(b.get("track_order", int(b.get("chapter", 0))))
		if oa != ob:
			return oa < ob
		return int(a.get("chapter", 0)) < int(b.get("chapter", 0))
	)
	return list


func _first_incomplete_chapter() -> int:
	for ti in 4:
		var tr_list := _chapters_in_track(ti)
		for c in tr_list:
			var ch := int(c.get("chapter", 1))
			var done := bool(_callbacks.is_tutorial_completed.call(ch)) if _callbacks.has("is_tutorial_completed") else false
			if not done:
				return ch
	for ch in range(1, 21):
		var done := bool(_callbacks.is_tutorial_completed.call(ch)) if _callbacks.has("is_tutorial_completed") else false
		if not done:
			return ch
	return 1


func open_tutorial_academy(select_ch := 1) -> void:
	selected_tutorial_chapter = clampi(select_ch, 1, 20)
	tut_tier_tab = _tier_for_chapter(selected_tutorial_chapter)
	title_backdrop.visible = false
	char_panel.visible = false
	if tutorial_panel != null:
		tutorial_panel.visible = true
	if _callbacks.has("get_safe_practice"):
		tut_safe_chk.set_pressed_no_signal(bool(_callbacks.get_safe_practice.call()))
	_refresh_tutorial_academy()


func _refresh_tutorial_academy() -> void:
	if sim == null or tutorial_panel == null:
		return
	var is_mobile := bool(_callbacks.is_touch_active.call()) if _callbacks.has("is_touch_active") else false
	if tut_chapters_cache.is_empty() or _tut_cache_mobile != is_mobile:
		var raw_tut := ""
		if sim.has_method("tutorial_chapters_json_for"):
			raw_tut = sim.tutorial_chapters_json_for(is_mobile)
		elif sim.has_method("tutorial_chapters_json"):
			raw_tut = sim.tutorial_chapters_json()
		var parsed: Variant = JSON.parse_string(raw_tut)
		if parsed is Array and not parsed.is_empty():
			tut_chapters_cache = parsed
			_tut_cache_mobile = is_mobile
	var total_ch := maxi(20, tut_chapters_cache.size())
	var done_count := 0
	for ch_i in range(1, total_ch + 1):
		if _callbacks.has("is_tutorial_completed") and bool(_callbacks.is_tutorial_completed.call(ch_i)):
			done_count += 1
	if tut_progress_lbl != null:
		tut_progress_lbl.text = "Academy Mastery: %d / %d Completed" % [done_count, total_ch]
	if tut_next_btn != null:
		var nxt_ch := _first_incomplete_chapter()
		tut_next_btn.text = "All Mastered!" if done_count >= total_ch else ("Suggested Next: Ch. %d" % nxt_ch)
		tut_next_btn.disabled = done_count >= total_ch
	var tr_list := _chapters_in_track(tut_tier_tab)
	for i in tut_chap_btns.size():
		if i < tr_list.size():
			var c: Dictionary = tr_list[i]
			var ch := int(c.get("chapter", i + 1))
			var done := bool(_callbacks.is_tutorial_completed.call(ch)) if _callbacks.has("is_tutorial_completed") else false
			var marker := "▸ " if ch == selected_tutorial_chapter else ""
			var prefix := "[OK] " if done else ""
			tut_chap_btns[i].set_meta("chapter_id", ch)
			tut_chap_btns[i].text = "%s%s%s" % [marker, prefix, str(c.get("title", "Chapter %d" % ch))]
			tut_chap_btns[i].visible = true
		else:
			tut_chap_btns[i].visible = false
	var sel_idx := clampi(selected_tutorial_chapter - 1, 0, maxi(0, tut_chapters_cache.size() - 1))
	if sel_idx < tut_chapters_cache.size():
		var cur: Dictionary = tut_chapters_cache[sel_idx]
		var done := bool(_callbacks.is_tutorial_completed.call(selected_tutorial_chapter)) if _callbacks.has("is_tutorial_completed") else false
		var status_tag := " · Completed [OK]" if done else ""
		tut_chap_title_lbl.text = str(cur.get("title", ""))
		tut_chap_diff_lbl.text = "Focus: %s%s" % [str(cur.get("difficulty", "")), status_tag]
		tut_chap_sum_lbl.text = str(cur.get("summary", ""))
		tut_chap_example_lbl.text = "Live Side-by-Side Comparison: %s" % str(cur.get("live_example", ""))
		for child in tut_steps_box.get_children():
			tut_steps_box.remove_child(child)
			child.queue_free()
		var steps: Array = cur.get("steps", [])
		for si in steps.size():
			var slbl: Label = _theme.make_label(13)
			slbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			slbl.custom_minimum_size = Vector2(180, 0)
			slbl.text = "  %d. %s" % [si + 1, str(steps[si])]
			slbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			slbl.add_theme_color_override("font_color", _col_text)
			tut_steps_box.add_child(slbl)
		tut_start_btn.text = "Replay Chapter %d Lesson" % selected_tutorial_chapter if done else "Start Chapter %d Lesson" % selected_tutorial_chapter
	var bg_col: Color = _theme.role("ui_background")
	var panel_col: Color = _theme.role("ui_panel")
	var hi_col: Color = _theme.role("ui_highlight")
	var text_col: Color = _theme.role("ui_text")
	var dim_col: Color = _theme.role("ui_text_dim")
	_theme.set_panel_bg(tutorial_panel, bg_col, hi_col)
	if tut_detail_panel != null:
		_theme.set_panel_bg(tut_detail_panel, panel_col, dim_col)
	for ti in tut_tier_btns.size():
		_theme.restyle_button(tut_tier_btns[ti], bg_col, panel_col, hi_col, text_col, dim_col, ti == tut_tier_tab, 13)
	for i in tut_chap_btns.size():
		var btn_ch := int(tut_chap_btns[i].get_meta("chapter_id", i + 1))
		_theme.restyle_button(tut_chap_btns[i], bg_col, panel_col, hi_col, text_col, dim_col, btn_ch == selected_tutorial_chapter, 13)
	_theme.restyle_button(tut_start_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 15)
	_theme.configure_touch_scroll(tut_left_scroll)
	_theme.configure_touch_scroll(tut_steps_scroll)


func _start_selected_tutorial() -> void:
	if sim == null:
		return
	var spec := {
		"seed": maxi(1, abs(char_world_seed)),
		"unbound_sandbox": true,
		"continent_size": "compact",
		"history_years": 150,
		"tutorial_chapter": selected_tutorial_chapter,
		"tutorial_safe_practice": tut_safe_chk.button_pressed,
	}
	if selected_tutorial_chapter == 1:
		spec["biome"] = "river_village"
	var err := sim.start_custom_game(mods_dir, spec)
	if err != "":
		tut_chap_diff_lbl.text = "Startup error: %s" % err
		return
	_callbacks.enter_playing.call()


func set_dev_sandbox_enabled(on: bool) -> void:
	if title_btn_dev_arena != null:
		title_btn_dev_arena.visible = on


func cleanup_refs() -> void:
	if char_wizard != null and char_wizard.has_method("cleanup_refs"):
		char_wizard.cleanup_refs()
	tut_chapters_cache.clear()
	_last_eval.clear()
	_callbacks.clear()
	_theme = null
	sim = null
