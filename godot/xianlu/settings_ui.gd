extends Control
## Persistent 6-Tab Settings dialog (Display & Perf, Audio, Windows & HUD, Touch & D-Pad, Gameplay, Mods & Saves).

const SETTINGS_PATH := "user://settings.cfg"
const REPEAT_INTERVALS := [0.11, 0.075, 0.045, 0.024]
const AUTO_STEP_INTERVALS := [0.055, 0.030, 0.015, 0.007]
const FPS_LIMIT_VALUES := [30, 60, 120, 0]
const UI_SCALE_PRESETS := [100, 125, 150, 175, 200]
const DPAD_SCALE_PRESETS := [75, 100, 125, 150]
const HOTBAR_SCALE_PRESETS := [75, 100, 125, 150]
const TAB_NAMES := ["Display & Perf", "Audio", "Windows & HUD", "Touch & D-Pad", "Gameplay", "Mods & Saves"]
const MODS_TAB_IDX := 5

var settings := {
	"window_mode": 0,
	"font_scale": 1,
	"ui_scale_pct": 0,
	"hotbar_scale_pct": 100,
	"touch_hud_mode": 0,
	"touch_tap_mode": -1,
	"dpad_scale_pct": 100,
	"context_pill_scale_pct": 100,
	"log_width_px": 0,
	"log_height_px": 0,
	"dpad_opacity_pct": 90,
	"dpad_side": 0,
	"long_press_ms": 350,
	"touch_haptics": true,
	"hide_keybind_labels": -1,
	"toolbar_collapsed": -1,
	"remember_window_positions": true,
	"window_offsets": {},
	"hud_opacity_pct": 92,
	"log_height_mode": 1,
	"show_minimap": true,
	"npc_role_labels": 1,
	"disable_overhead_professions": false,
	"ambient_fx_enabled": true,
	"water_shimmer_enabled": true,
	"weather_motes_enabled": true,
	"shadows_enabled": true,
	"aura_rings_enabled": true,
	"screen_shake_enabled": true,
	"entity_anim_enabled": true,
	"floating_numbers_enabled": true,
	"combat_vfx_mode": 2,
	"show_tile_grid": false,
	"combat_flash_vfx": true,
	"fps_limit_idx": 1,
	"vsync_enabled": true,
	"show_fps_counter": false,
	"default_zoom_idx": 2,
	"repeat_speed": 1,
	"show_health_bars": true,
	"show_toolbar": true,
	"show_all_studios": false,
	"show_hover_tooltip": true,
	"default_permadeath": false,
	"vi_keys": false,
	"stop_explore_harvest": false,
	"stop_explore_npc": false,
	"sfx_volume": 2,
	"ambience_volume": 2,
	"music_volume": 2,
	"master_volume_pct": 100,
	"sfx_volume_pct": 70,
	"ambience_volume_pct": 70,
	"music_volume_pct": 70,
	"mute_all_audio": false,
	"mute_on_unfocus": false,
	"audio_pct_schema": 2,
	"completed_tutorials": [],
	"tutorial_chapter_schema": 2,
	"tutorial_safe_practice": true,
	"smart_dao_tips": true,
	"dismissed_jit_tips": [],
}

var force_touch_hud := false
var override_ui_scale_pct := 0
var active_tab := 0

var panel: PanelContainer
var title_lbl: Label
var header_close_btn: Button
var tab_btns: Array[Button] = []
var tab_containers: Array[VBoxContainer] = []
var scroll_box: ScrollContainer

# Tab 0: Display & Performance
var win_opt: OptionButton
var font_opt: OptionButton
var ui_scale_slider: HSlider
var ui_scale_val_lbl: Label
var ui_scale_preset_btns: Array[Button] = []
var zoom_opt: OptionButton
var grid_chk: CheckButton
var perf_preset_btns: Array[Button] = []
var fps_limit_opt: OptionButton
var vsync_chk: CheckButton
var fps_counter_chk: CheckButton
var combat_vfx_opt: OptionButton
var ambient_fx_chk: CheckButton
var weather_motes_chk: CheckButton
var water_shimmer_chk: CheckButton
var shadows_chk: CheckButton
var aura_rings_chk: CheckButton
var flash_chk: CheckButton
var shake_chk: CheckButton
var entity_anim_chk: CheckButton
var floating_nums_chk: CheckButton
var perf_status_lbl: Label

# Tab 1: Audio
var master_vol_slider: HSlider
var master_vol_val_lbl: Label
var music_vol_slider: HSlider
var music_vol_val_lbl: Label
var sfx_vol_slider: HSlider
var sfx_vol_val_lbl: Label
var amb_vol_slider: HSlider
var amb_vol_val_lbl: Label
var mute_all_chk: CheckButton
var mute_unfocus_chk: CheckButton
var test_sfx_btn: Button
var audio_btns: Array[Button] = []
var sfx_opt: OptionButton
var amb_opt: OptionButton
var music_opt: OptionButton

# Tab 2: Windows & HUD
var reset_windows_btn: Button
var remember_windows_chk: CheckButton
var hotbar_scale_slider: HSlider
var hotbar_scale_val_lbl: Label
var hotbar_scale_preset_btns: Array[Button] = []
var hud_opacity_slider: HSlider
var hud_opacity_val_lbl: Label
var log_height_opt: OptionButton
var minimap_chk: CheckButton
var disable_overhead_roles_chk: CheckButton
var npc_role_opt: OptionButton
var bar_chk: CheckButton
var show_all_studios_chk: CheckButton
var drawer_chk: CheckButton
var hide_keys_chk: CheckButton
var hp_chk: CheckButton
var hover_chk: CheckButton
var window_reset_status_lbl: Label

# Tab 3: Touch & D-Pad
var touch_hud_opt: OptionButton
var dpad_scale_slider: HSlider
var dpad_scale_val_lbl: Label
var dpad_scale_preset_btns: Array[Button] = []
var ctx_pill_slider: HSlider
var ctx_pill_val_lbl: Label
var dpad_opacity_slider: HSlider
var dpad_opacity_val_lbl: Label
var dpad_side_opt: OptionButton
var tap_mode_opt: OptionButton
var long_press_slider: HSlider
var long_press_val_lbl: Label
var haptics_chk: CheckButton

# Tab 4: Gameplay
var repeat_opt: OptionButton
var stop_harvest_chk: CheckButton
var stop_npc_chk: CheckButton
var safe_tut_chk: CheckButton
var smart_tips_chk: CheckButton
var perma_chk: CheckButton
var vi_chk: CheckButton
var reset_tut_btn: Button
var reset_jit_btn: Button
var dev_sandbox_btn: Button
var reset_all_btn: Button
var gameplay_status_lbl: Label
var _on_open_dev_sandbox: Callable = Callable()

# Tab 5: Mods & Saves
var open_save_mgr_btn: Button
var export_save_btn: Button
var import_save_btn: Button
var save_status_lbl: Label
var mod_import_btn: Button
var mod_paste_btn: Button
var mod_reload_btn: Button
var mod_status_lbl: Label
var mod_diag_vbox: VBoxContainer
var _sim_ref = null
var _mods_dir_ref: String = ""
var mod_file_dialog: FileDialog

var close_btn: Button
var labels: Array[Label] = []
var section_headings: Array[Label] = []
var _drag_offset := Vector2.ZERO
var _dragging := false

var _on_changed: Callable
var _on_window_mode_changed: Callable
var _on_reset_windows: Callable
var _on_open_save_mgr: Callable
var _on_export_save: Callable
var _on_import_save: Callable
var _on_import_mod_file: Callable
var _on_paste_mod: Callable
var _on_reload_mods: Callable
var _on_test_sfx: Callable = Callable()
var _zoom_count := 5
var _theme_ref


func _default_settings_copy() -> Dictionary:
	return {
		"window_mode": 0,
		"font_scale": 1,
		"ui_scale_pct": 0,
		"hotbar_scale_pct": 100,
		"touch_hud_mode": 0,
		"touch_tap_mode": -1,
		"dpad_scale_pct": 100,
		"context_pill_scale_pct": 100,
		"log_width_px": 0,
		"log_height_px": 0,
		"dpad_opacity_pct": 90,
		"dpad_side": 0,
		"long_press_ms": 350,
		"touch_haptics": true,
		"hide_keybind_labels": -1,
		"toolbar_collapsed": -1,
		"remember_window_positions": true,
		"window_offsets": {},
		"hud_opacity_pct": 92,
		"log_height_mode": 1,
		"show_minimap": true,
		"npc_role_labels": 1,
		"disable_overhead_professions": false,
		"ambient_fx_enabled": true,
		"water_shimmer_enabled": true,
		"weather_motes_enabled": true,
		"shadows_enabled": true,
		"aura_rings_enabled": true,
		"screen_shake_enabled": true,
		"entity_anim_enabled": true,
		"floating_numbers_enabled": true,
		"combat_vfx_mode": 2,
		"show_tile_grid": false,
		"combat_flash_vfx": true,
		"fps_limit_idx": 1,
		"vsync_enabled": true,
		"show_fps_counter": false,
		"default_zoom_idx": 2,
		"repeat_speed": 1,
		"show_health_bars": true,
		"show_toolbar": true,
		"show_all_studios": false,
		"show_hover_tooltip": true,
		"default_permadeath": false,
		"vi_keys": false,
		"stop_explore_harvest": false,
		"stop_explore_npc": false,
		"smart_dao_tips": true,
		"dismissed_jit_tips": [],
		"sfx_volume": 2,
		"ambience_volume": 2,
		"music_volume": 2,
		"master_volume_pct": 100,
		"sfx_volume_pct": 70,
		"ambience_volume_pct": 70,
		"music_volume_pct": 70,
		"mute_all_audio": false,
		"mute_on_unfocus": false,
		"audio_pct_schema": 2,
		"completed_tutorials": [],
		"tutorial_chapter_schema": 2,
		"tutorial_safe_practice": true,
	}


func _is_mobile_platform() -> bool:
	if force_touch_hud:
		return true
	return OS.has_feature("android") or OS.has_feature("ios")


func is_touch_hud_active() -> bool:
	var m := int(settings.get("touch_hud_mode", 0))
	if m == 1 or force_touch_hud:
		return true
	if m == 2:
		return false
	return _is_mobile_platform()


func effective_ui_scale_pct() -> int:
	if override_ui_scale_pct >= 100:
		return clampi(override_ui_scale_pct, 100, 200)
	var v := int(settings.get("ui_scale_pct", 0))
	if v <= 0:
		return 155 if is_touch_hud_active() else 100
	return clampi(v, 100, 200)


func effective_dpad_scale() -> float:
	return float(clampi(int(settings.get("dpad_scale_pct", 100)), 60, 160)) / 100.0


func effective_context_pill_scale() -> float:
	return float(clampi(int(settings.get("context_pill_scale_pct", 100)), 70, 140)) / 100.0


func effective_hotbar_scale() -> float:
	return float(clampi(int(settings.get("hotbar_scale_pct", 100)), 70, 160)) / 100.0


func effective_hide_keybinds() -> bool:
	var v := int(settings.get("hide_keybind_labels", -1))
	if v < 0:
		return is_touch_hud_active()
	return v == 1


func effective_toolbar_collapsed() -> bool:
	var v := int(settings.get("toolbar_collapsed", -1))
	if v < 0:
		return is_touch_hud_active()
	return v == 1


func effective_touch_tap_mode() -> int:
	var v := int(settings.get("touch_tap_mode", -1))
	if v < 0:
		return 1 if is_touch_hud_active() else 0
	return clampi(v, 0, 3)


func effective_fps_limit() -> int:
	var idx := clampi(int(settings.get("fps_limit_idx", 1)), 0, FPS_LIMIT_VALUES.size() - 1)
	return FPS_LIMIT_VALUES[idx]


func load_from_disk() -> void:
	var cfg := ConfigFile.new()
	if cfg.load(SETTINGS_PATH) == OK:
		for key in settings.keys():
			settings[key] = cfg.get_value("xianlu", key, settings[key])
		var changed := false
		var schema := int(cfg.get_value("xianlu", "tutorial_chapter_schema", 1))
		if schema < 2:
			var arr: Variant = settings.get("completed_tutorials", [])
			if arr is Array and not arr.is_empty():
				var remap := {
					1: 1, 2: 2, 3: 3, 4: 4, 5: 5,
					8: 6, 16: 7, 17: 8, 7: 9, 6: 10,
					18: 11, 10: 12, 9: 13, 11: 14, 13: 15,
					12: 16, 14: 17, 15: 18,
				}
				var next_arr: Array = []
				for old_v in arr:
					var old_id := int(old_v)
					if remap.has(old_id):
						var new_id: int = int(remap[old_id])
						if not next_arr.has(new_id):
							next_arr.append(new_id)
				settings["completed_tutorials"] = next_arr
			settings["tutorial_chapter_schema"] = 2
			changed = true
		var a_schema := int(cfg.get_value("xianlu", "audio_pct_schema", 1))
		if a_schema < 2:
			var map_pct := [0, 35, 70, 100]
			settings["sfx_volume_pct"] = map_pct[clampi(int(settings.get("sfx_volume", 2)), 0, 3)]
			settings["ambience_volume_pct"] = map_pct[clampi(int(settings.get("ambience_volume", 2)), 0, 3)]
			settings["music_volume_pct"] = map_pct[clampi(int(settings.get("music_volume", 2)), 0, 3)]
			settings["master_volume_pct"] = 100
			settings["audio_pct_schema"] = 2
			changed = true
		if changed:
			save_to_disk()


func save_to_disk() -> void:
	var cfg := ConfigFile.new()
	for key in settings.keys():
		cfg.set_value("xianlu", key, settings[key])
	cfg.save(SETTINGS_PATH)


func repeat_interval() -> float:
	return REPEAT_INTERVALS[clampi(int(settings.get("repeat_speed", 1)), 0, REPEAT_INTERVALS.size() - 1)]


func auto_step_interval() -> float:
	return AUTO_STEP_INTERVALS[clampi(int(settings.get("repeat_speed", 1)), 0, AUTO_STEP_INTERVALS.size() - 1)]


func reset_position() -> void:
	_drag_offset = Vector2.ZERO
	apply_layout(get_viewport_rect().size)


func set_tab(idx: int) -> void:
	active_tab = clampi(idx, 0, TAB_NAMES.size() - 1)
	for i in tab_containers.size():
		tab_containers[i].visible = (i == active_tab)
	if scroll_box != null:
		scroll_box.scroll_vertical = 0
	_restyle_tabs()


func _restyle_tabs() -> void:
	if _theme_ref == null or _theme_ref.palette.is_empty():
		return
	var bg_col: Color = _theme_ref.role("ui_background")
	var panel_col: Color = _theme_ref.role("ui_panel")
	var hi_col: Color = _theme_ref.role("ui_highlight")
	var text_col: Color = _theme_ref.role("ui_text")
	var dim_col: Color = _theme_ref.role("ui_text_dim")
	for i in tab_btns.size():
		_theme_ref.restyle_button(tab_btns[i], bg_col, panel_col, hi_col, text_col, dim_col, i == active_tab, 12)


func apply_layout(vp: Vector2) -> void:
	if panel == null:
		return
	var compact := vp.x < 960.0 or vp.y < 520.0
	if compact:
		panel.anchor_left = 0.04
		panel.anchor_right = 0.96
		panel.anchor_top = 0.03
		panel.anchor_bottom = 0.97
	else:
		var half_frac := minf(0.36, 420.0 / maxf(1.0, vp.x))
		var center_x := 0.50
		panel.anchor_left = center_x - half_frac
		panel.anchor_right = center_x + half_frac
		panel.anchor_top = 0.05
		panel.anchor_bottom = 0.94
	_apply_drag_offset(vp)


func _apply_drag_offset(vp: Vector2) -> void:
	if panel == null:
		return
	var base_l := panel.anchor_left * vp.x
	var base_r := panel.anchor_right * vp.x
	var base_t := panel.anchor_top * vp.y
	var base_b := panel.anchor_bottom * vp.y
	var min_dx := 4.0 - base_l
	var max_dx := (vp.x - 4.0) - base_r
	var min_dy := 4.0 - base_t
	var max_dy := (vp.y - 4.0) - base_b
	var dx := clampf(_drag_offset.x, minf(min_dx, max_dx), maxf(min_dx, max_dx))
	var dy := clampf(_drag_offset.y, minf(min_dy, max_dy), maxf(min_dy, max_dy))
	_drag_offset = Vector2(dx, dy)
	panel.offset_left = dx
	panel.offset_right = dx
	panel.offset_top = dy
	panel.offset_bottom = dy


func _make_section_card(parent: VBoxContainer, theme, heading: String) -> VBoxContainer:
	var pc := PanelContainer.new()
	var sb := StyleBoxFlat.new()
	sb.bg_color = Color(0.05, 0.075, 0.10, 0.92)
	sb.border_color = Color(0.45, 0.56, 0.58, 0.45)
	sb.set_border_width_all(1)
	sb.set_corner_radius_all(6)
	sb.content_margin_left = 10
	sb.content_margin_right = 10
	sb.content_margin_top = 8
	sb.content_margin_bottom = 8
	pc.add_theme_stylebox_override("panel", sb)
	parent.add_child(pc)

	var v := VBoxContainer.new()
	v.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	v.add_theme_constant_override("separation", 6)
	pc.add_child(v)

	var hl: Label = theme.make_label(13)
	hl.text = heading
	hl.add_theme_color_override("font_color", Color.html("#f2d891"))
	v.add_child(hl)
	section_headings.append(hl)
	return v


func _make_pct_slider_row(
	parent: VBoxContainer,
	theme,
	caption: String,
	key: String,
	min_v: int,
	max_v: int,
	step_v: int,
	live_preview: bool,
	btn_bucket: Array[Button],
) -> Array:
	var row := _make_row(parent, theme, caption)
	var h := HBoxContainer.new()
	h.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	h.add_theme_constant_override("separation", 6)
	row.add_child(h)

	var b_minus: Button = theme.make_button("-", 13, false)
	b_minus.custom_minimum_size = Vector2(30, 28)
	h.add_child(b_minus)
	btn_bucket.append(b_minus)

	var slider := HSlider.new()
	slider.min_value = min_v
	slider.max_value = max_v
	slider.step = step_v
	slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	h.add_child(slider)

	var b_plus: Button = theme.make_button("+", 13, false)
	b_plus.custom_minimum_size = Vector2(30, 28)
	h.add_child(b_plus)
	btn_bucket.append(b_plus)

	var v_lbl: Label = theme.make_label(13)
	v_lbl.custom_minimum_size = Vector2(48, 0)
	h.add_child(v_lbl)
	labels.append(v_lbl)

	b_minus.pressed.connect(func() -> void:
		settings[key] = clampi(int(settings.get(key, 70)) - step_v * 2, min_v, max_v)
		save_to_disk()
		_on_changed.call(false)
	)
	b_plus.pressed.connect(func() -> void:
		settings[key] = clampi(int(settings.get(key, 70)) + step_v * 2, min_v, max_v)
		save_to_disk()
		_on_changed.call(false)
	)
	slider.value_changed.connect(func(v: float) -> void:
		var iv := clampi(int(round(v)), min_v, max_v)
		v_lbl.text = "%d%%" % iv
		if live_preview:
			settings[key] = iv
			_on_changed.call(false)
	)
	slider.drag_ended.connect(func(_c: bool) -> void:
		settings[key] = clampi(int(round(slider.value)), min_v, max_v)
		save_to_disk()
		_on_changed.call(false)
	)
	return [slider, v_lbl]


func apply_perf_preset(preset: String) -> void:
	match preset:
		"ultra":
			settings["combat_vfx_mode"] = 2
			settings["combat_flash_vfx"] = true
			settings["ambient_fx_enabled"] = true
			settings["weather_motes_enabled"] = true
			settings["water_shimmer_enabled"] = true
			settings["shadows_enabled"] = true
			settings["aura_rings_enabled"] = true
			settings["screen_shake_enabled"] = true
			settings["entity_anim_enabled"] = true
			settings["floating_numbers_enabled"] = true
			settings["fps_limit_idx"] = 2  # 120 FPS
		"smooth":
			settings["combat_vfx_mode"] = 0
			settings["combat_flash_vfx"] = false
			settings["ambient_fx_enabled"] = false
			settings["weather_motes_enabled"] = false
			settings["water_shimmer_enabled"] = false
			settings["shadows_enabled"] = false
			settings["aura_rings_enabled"] = false
			settings["screen_shake_enabled"] = false
			settings["entity_anim_enabled"] = false
			settings["floating_numbers_enabled"] = false
			settings["fps_limit_idx"] = 0  # 30 FPS
		_:
			settings["combat_vfx_mode"] = 1
			settings["combat_flash_vfx"] = true
			settings["ambient_fx_enabled"] = true
			settings["weather_motes_enabled"] = true
			settings["water_shimmer_enabled"] = true
			settings["shadows_enabled"] = true
			settings["aura_rings_enabled"] = true
			settings["screen_shake_enabled"] = true
			settings["entity_anim_enabled"] = true
			settings["floating_numbers_enabled"] = true
			settings["fps_limit_idx"] = 1  # 60 FPS
	save_to_disk()
	if perf_status_lbl != null:
		perf_status_lbl.text = "Applied %s preset." % preset.capitalize()
	_on_changed.call(false)


func build(_ui_layer: CanvasLayer, theme, zoom_steps: Array, on_changed: Callable) -> void:
	_theme_ref = theme
	_on_changed = on_changed
	_zoom_count = zoom_steps.size()
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	z_index = 95
	panel = theme.make_panel(14, true)
	panel.visible = false
	panel.anchor_left = 0.14
	panel.anchor_right = 0.86
	panel.anchor_top = 0.05
	panel.anchor_bottom = 0.94
	add_child(panel)

	var outer_v := VBoxContainer.new()
	outer_v.size_flags_vertical = Control.SIZE_EXPAND_FILL
	outer_v.add_theme_constant_override("separation", 8)
	panel.add_child(outer_v)

	# Pinned header (draggable via mouse or touch)
	var hdr := HBoxContainer.new()
	hdr.add_theme_constant_override("separation", 8)
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.mouse_default_cursor_shape = Control.CURSOR_MOVE
	hdr.gui_input.connect(func(ev: InputEvent) -> void:
		if ev is InputEventMouseButton and ev.button_index == MOUSE_BUTTON_LEFT and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
			_dragging = ev.pressed
			if _dragging:
				panel.move_to_front()
			elif bool(settings.get("remember_window_positions", true)):
				var wo: Dictionary = settings.get("window_offsets", {}).duplicate()
				wo["settings"] = [_drag_offset.x, _drag_offset.y]
				settings["window_offsets"] = wo
				save_to_disk()
			get_viewport().set_input_as_handled()
		elif ev is InputEventMouseMotion and _dragging and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
			_drag_offset += (ev as InputEventMouseMotion).relative
			_apply_drag_offset(get_viewport_rect().size)
			get_viewport().set_input_as_handled()
		elif ev is InputEventScreenTouch and ev.index == 0:
			_dragging = ev.pressed
			if _dragging:
				panel.move_to_front()
			elif bool(settings.get("remember_window_positions", true)):
				var wo: Dictionary = settings.get("window_offsets", {}).duplicate()
				wo["settings"] = [_drag_offset.x, _drag_offset.y]
				settings["window_offsets"] = wo
				save_to_disk()
			get_viewport().set_input_as_handled()
		elif ev is InputEventScreenDrag and _dragging and ev.index == 0:
			_drag_offset += (ev as InputEventScreenDrag).relative
			_apply_drag_offset(get_viewport_rect().size)
			get_viewport().set_input_as_handled()
	)
	outer_v.add_child(hdr)
	title_lbl = theme.make_label(20)
	title_lbl.text = theme.with_drag_grip("Settings (Saved Automatically)")
	title_lbl.mouse_filter = Control.MOUSE_FILTER_PASS
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hdr.add_child(title_lbl)
	header_close_btn = theme.make_button("✕", 14, true)
	header_close_btn.custom_minimum_size = Vector2(36, 32)
	header_close_btn.pressed.connect(func() -> void: panel.visible = false)
	hdr.add_child(header_close_btn)

	# 6 Category Tabs
	var tab_flow := HFlowContainer.new()
	tab_flow.add_theme_constant_override("h_separation", 6)
	tab_flow.add_theme_constant_override("v_separation", 4)
	outer_v.add_child(tab_flow)
	for ti in TAB_NAMES.size():
		var tidx := ti
		var tbtn: Button = theme.make_button(TAB_NAMES[ti], 12, ti == 0)
		tbtn.focus_mode = Control.FOCUS_NONE
		tbtn.pressed.connect(func() -> void: set_tab(tidx))
		tab_flow.add_child(tbtn)
		tab_btns.append(tbtn)

	scroll_box = ScrollContainer.new()
	scroll_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll_box.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll_box.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	outer_v.add_child(scroll_box)

	var scroll_root := VBoxContainer.new()
	scroll_root.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll_box.add_child(scroll_root)

	for ti in TAB_NAMES.size():
		var tv := VBoxContainer.new()
		tv.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		tv.add_theme_constant_override("separation", 8)
		tv.visible = (ti == 0)
		scroll_root.add_child(tv)
		tab_containers.append(tv)

	_build_tab_display_perf(tab_containers[0], theme, zoom_steps)
	_build_tab_audio(tab_containers[1], theme)
	_build_tab_windows_hud(tab_containers[2], theme)
	_build_tab_touch_dpad(tab_containers[3], theme)
	_build_tab_gameplay(tab_containers[4], theme)
	_build_tab_mods_saves(tab_containers[5], theme)

	var sfoot := HBoxContainer.new()
	sfoot.alignment = BoxContainer.ALIGNMENT_END
	outer_v.add_child(sfoot)
	close_btn = theme.make_button("Done (Esc)", 15, true)
	close_btn.pressed.connect(func() -> void: panel.visible = false)
	sfoot.add_child(close_btn)
	theme.configure_touch_scroll(scroll_box)


func _build_tab_display_perf(parent: VBoxContainer, theme, zoom_steps: Array) -> void:
	var disp_card := _make_section_card(parent, theme, "Display & Scaling")

	var r_scale := _make_row(disp_card, theme, "Overall UI Scale:")
	var scale_box := VBoxContainer.new()
	scale_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scale_box.add_theme_constant_override("separation", 4)
	r_scale.add_child(scale_box)

	var s_top := HBoxContainer.new()
	s_top.add_theme_constant_override("separation", 6)
	scale_box.add_child(s_top)
	var btn_minus: Button = theme.make_button("-", 13, false)
	btn_minus.custom_minimum_size = Vector2(30, 28)
	btn_minus.pressed.connect(func() -> void:
		override_ui_scale_pct = 0
		settings.ui_scale_pct = clampi(effective_ui_scale_pct() - 10, 100, 200)
		save_to_disk()
		_on_changed.call(false)
	)
	s_top.add_child(btn_minus)
	ui_scale_preset_btns.append(btn_minus)

	ui_scale_slider = HSlider.new()
	ui_scale_slider.min_value = 100
	ui_scale_slider.max_value = 200
	ui_scale_slider.step = 5
	ui_scale_slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	ui_scale_slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	ui_scale_slider.value_changed.connect(func(v: float) -> void:
		if ui_scale_val_lbl != null:
			ui_scale_val_lbl.text = "%d%%" % int(round(v))
	)
	ui_scale_slider.drag_ended.connect(func(_changed: bool) -> void:
		override_ui_scale_pct = 0
		settings.ui_scale_pct = clampi(int(round(ui_scale_slider.value)), 100, 200)
		save_to_disk()
		_on_changed.call(false)
	)
	s_top.add_child(ui_scale_slider)

	var btn_plus: Button = theme.make_button("+", 13, false)
	btn_plus.custom_minimum_size = Vector2(30, 28)
	btn_plus.pressed.connect(func() -> void:
		override_ui_scale_pct = 0
		settings.ui_scale_pct = clampi(effective_ui_scale_pct() + 10, 100, 200)
		save_to_disk()
		_on_changed.call(false)
	)
	s_top.add_child(btn_plus)
	ui_scale_preset_btns.append(btn_plus)

	ui_scale_val_lbl = theme.make_label(13)
	ui_scale_val_lbl.custom_minimum_size = Vector2(68, 0)
	s_top.add_child(ui_scale_val_lbl)
	labels.append(ui_scale_val_lbl)

	var s_presets := HFlowContainer.new()
	s_presets.add_theme_constant_override("h_separation", 4)
	s_presets.add_theme_constant_override("v_separation", 4)
	scale_box.add_child(s_presets)
	for pct in UI_SCALE_PRESETS:
		var pval: int = pct
		var pbtn: Button = theme.make_button("%d%%" % pval, 12, false)
		pbtn.pressed.connect(func() -> void:
			override_ui_scale_pct = 0
			settings.ui_scale_pct = pval
			save_to_disk()
			_on_changed.call(false)
		)
		s_presets.add_child(pbtn)
		ui_scale_preset_btns.append(pbtn)

	var r_font := _make_row(disp_card, theme, "UI Text Size:")
	font_opt = OptionButton.new()
	font_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	font_opt.add_item("Compact (90%)", 0)
	font_opt.add_item("Standard (100%)", 1)
	font_opt.add_item("Large (115%)", 2)
	font_opt.add_item("Extra Large (130%)", 3)
	font_opt.item_selected.connect(func(i: int) -> void:
		settings.font_scale = i
		save_to_disk()
		_on_changed.call(false)
	)
	r_font.add_child(font_opt)

	var r_win := _make_row(disp_card, theme, "Window Mode:")
	win_opt = OptionButton.new()
	win_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	win_opt.add_item("Windowed", 0)
	win_opt.add_item("Maximized", 1)
	win_opt.add_item("Fullscreen", 2)
	win_opt.item_selected.connect(func(i: int) -> void:
		settings.window_mode = i
		save_to_disk()
		if _on_window_mode_changed.is_valid():
			_on_window_mode_changed.call(i)
		_on_changed.call(false)
	)
	r_win.add_child(win_opt)

	var r_zoom := _make_row(disp_card, theme, "Default Map Zoom:")
	zoom_opt = OptionButton.new()
	zoom_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for idx in zoom_steps.size():
		zoom_opt.add_item("%sx" % str(zoom_steps[idx]), idx)
	zoom_opt.item_selected.connect(func(i: int) -> void:
		settings.default_zoom_idx = i
		save_to_disk()
		_on_changed.call(true)
	)
	r_zoom.add_child(zoom_opt)

	grid_chk = CheckButton.new()
	grid_chk.text = "Show faint tile grid lines over map"
	grid_chk.toggled.connect(func(on: bool) -> void:
		settings.show_tile_grid = on
		save_to_disk()
		_on_changed.call(false)
	)
	disp_card.add_child(grid_chk)

	# Performance & Frame Rate card
	var perf_card := _make_section_card(parent, theme, "Performance & Frame Rate")
	var r_pre := _make_row(perf_card, theme, "Quick Preset:")
	var pre_flow := HFlowContainer.new()
	pre_flow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	pre_flow.add_theme_constant_override("h_separation", 6)
	pre_flow.add_theme_constant_override("v_separation", 4)
	r_pre.add_child(pre_flow)
	for pr in [["ultra", "Ultra"], ["balanced", "Balanced"], ["smooth", "Smooth (Low-End)"]]:
		var pk: String = pr[0]
		var pl: String = pr[1]
		var pb: Button = theme.make_button(pl, 12, pk == "balanced")
		pb.pressed.connect(func() -> void: apply_perf_preset(pk))
		pre_flow.add_child(pb)
		perf_preset_btns.append(pb)

	perf_status_lbl = theme.make_label(11)
	perf_status_lbl.text = "Use Smooth (Low-End) on laptops or phones to halt idle redraws and save battery."
	perf_status_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	perf_card.add_child(perf_status_lbl)

	var r_fps := _make_row(perf_card, theme, "Frame Rate Cap:")
	fps_limit_opt = OptionButton.new()
	fps_limit_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	fps_limit_opt.add_item("30 FPS (Battery Saver)", 0)
	fps_limit_opt.add_item("60 FPS (Standard)", 1)
	fps_limit_opt.add_item("120 FPS (Smooth)", 2)
	fps_limit_opt.add_item("Unlimited", 3)
	fps_limit_opt.item_selected.connect(func(i: int) -> void:
		settings.fps_limit_idx = i
		save_to_disk()
		_on_changed.call(false)
	)
	r_fps.add_child(fps_limit_opt)

	vsync_chk = CheckButton.new()
	vsync_chk.text = "Enable VSync (prevents screen tearing)"
	vsync_chk.toggled.connect(func(on: bool) -> void:
		settings.vsync_enabled = on
		save_to_disk()
		_on_changed.call(false)
	)
	perf_card.add_child(vsync_chk)

	fps_counter_chk = CheckButton.new()
	fps_counter_chk.text = "Show live FPS & frame-time counter"
	fps_counter_chk.toggled.connect(func(on: bool) -> void:
		settings.show_fps_counter = on
		save_to_disk()
		_on_changed.call(false)
	)
	perf_card.add_child(fps_counter_chk)

	var r_vfx := _make_row(perf_card, theme, "Combat VFX Mode:")
	combat_vfx_opt = OptionButton.new()
	combat_vfx_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	combat_vfx_opt.add_item("Full + Shader Shockwaves", 2)
	combat_vfx_opt.add_item("Minimal Pixel Particles", 1)
	combat_vfx_opt.add_item("Off", 0)
	combat_vfx_opt.item_selected.connect(func(idx: int) -> void:
		settings.combat_vfx_mode = int(combat_vfx_opt.get_item_id(idx))
		save_to_disk()
		_on_changed.call(false)
	)
	r_vfx.add_child(combat_vfx_opt)

	# Granular Visual Effects card
	var fx_card := _make_section_card(parent, theme, "Visual Effects & Smoothness Toggles")
	ambient_fx_chk = CheckButton.new()
	ambient_fx_chk.text = "Master ambient FX (lighting tint & atmosphere)"
	ambient_fx_chk.toggled.connect(func(on: bool) -> void:
		settings.ambient_fx_enabled = on
		save_to_disk()
		_on_changed.call(false)
	)
	fx_card.add_child(ambient_fx_chk)

	weather_motes_chk = CheckButton.new()
	weather_motes_chk.text = "Weather rain/snow overlays & floating spirit motes"
	weather_motes_chk.toggled.connect(func(on: bool) -> void:
		settings.weather_motes_enabled = on
		save_to_disk()
		_on_changed.call(false)
	)
	fx_card.add_child(weather_motes_chk)

	water_shimmer_chk = CheckButton.new()
	water_shimmer_chk.text = "Animated water shimmer & hot-spring steam"
	water_shimmer_chk.toggled.connect(func(on: bool) -> void:
		settings.water_shimmer_enabled = on
		save_to_disk()
		_on_changed.call(false)
	)
	fx_card.add_child(water_shimmer_chk)

	shadows_chk = CheckButton.new()
	shadows_chk.text = "2.5D wall cast shadows & creature contact shadows"
	shadows_chk.toggled.connect(func(on: bool) -> void:
		settings.shadows_enabled = on
		save_to_disk()
		_on_changed.call(false)
	)
	fx_card.add_child(shadows_chk)

	aura_rings_chk = CheckButton.new()
	aura_rings_chk.text = "Pulsing Dao Realm, Weiya & boss aura rings"
	aura_rings_chk.toggled.connect(func(on: bool) -> void:
		settings.aura_rings_enabled = on
		save_to_disk()
		_on_changed.call(false)
	)
	fx_card.add_child(aura_rings_chk)

	flash_chk = CheckButton.new()
	flash_chk.text = "Combat hit slash & screen-flash VFX"
	flash_chk.toggled.connect(func(on: bool) -> void:
		settings.combat_flash_vfx = on
		save_to_disk()
		_on_changed.call(false)
	)
	fx_card.add_child(flash_chk)

	shake_chk = CheckButton.new()
	shake_chk.text = "Camera screen shake on heavy blows & tribulations"
	shake_chk.toggled.connect(func(on: bool) -> void:
		settings.screen_shake_enabled = on
		save_to_disk()
		_on_changed.call(false)
	)
	fx_card.add_child(shake_chk)

	entity_anim_chk = CheckButton.new()
	entity_anim_chk.text = "Entity step-hop, recoil & idle foliage sway animations"
	entity_anim_chk.toggled.connect(func(on: bool) -> void:
		settings.entity_anim_enabled = on
		save_to_disk()
		_on_changed.call(false)
	)
	fx_card.add_child(entity_anim_chk)

	floating_nums_chk = CheckButton.new()
	floating_nums_chk.text = "Floating damage, heal & callout numbers"
	floating_nums_chk.toggled.connect(func(on: bool) -> void:
		settings.floating_numbers_enabled = on
		save_to_disk()
		_on_changed.call(false)
	)
	fx_card.add_child(floating_nums_chk)


func _build_tab_audio(parent: VBoxContainer, theme) -> void:
	var master_card := _make_section_card(parent, theme, "Master & Focus Audio")
	var m_pair := _make_pct_slider_row(master_card, theme, "Master Volume:", "master_volume_pct", 0, 100, 5, true, audio_btns)
	master_vol_slider = m_pair[0]
	master_vol_val_lbl = m_pair[1]

	mute_all_chk = CheckButton.new()
	mute_all_chk.text = "Mute all game audio"
	mute_all_chk.toggled.connect(func(on: bool) -> void:
		settings.mute_all_audio = on
		save_to_disk()
		_on_changed.call(false)
	)
	master_card.add_child(mute_all_chk)

	mute_unfocus_chk = CheckButton.new()
	mute_unfocus_chk.text = "Mute audio while window is unfocused (alt-tabbed)"
	mute_unfocus_chk.toggled.connect(func(on: bool) -> void:
		settings.mute_on_unfocus = on
		save_to_disk()
		_on_changed.call(false)
	)
	master_card.add_child(mute_unfocus_chk)

	var ch_card := _make_section_card(parent, theme, "Channels (0% to 100%)")
	var mu_pair := _make_pct_slider_row(ch_card, theme, "Music Volume:", "music_volume_pct", 0, 100, 5, true, audio_btns)
	music_vol_slider = mu_pair[0]
	music_vol_val_lbl = mu_pair[1]

	var sx_pair := _make_pct_slider_row(ch_card, theme, "SFX Volume:", "sfx_volume_pct", 0, 100, 5, true, audio_btns)
	sfx_vol_slider = sx_pair[0]
	sfx_vol_val_lbl = sx_pair[1]

	var test_row := HBoxContainer.new()
	test_row.alignment = BoxContainer.ALIGNMENT_END
	ch_card.add_child(test_row)
	test_sfx_btn = theme.make_button("Test SFX Chime", 12, true)
	test_sfx_btn.pressed.connect(func() -> void:
		if _on_test_sfx.is_valid():
			_on_test_sfx.call()
	)
	test_row.add_child(test_sfx_btn)
	audio_btns.append(test_sfx_btn)

	var am_pair := _make_pct_slider_row(ch_card, theme, "Ambience Volume:", "ambience_volume_pct", 0, 100, 5, true, audio_btns)
	amb_vol_slider = am_pair[0]
	amb_vol_val_lbl = am_pair[1]

	var hint_l: Label = theme.make_label(11)
	hint_l.text = "Drag any slider to preview volume live. Changes save automatically when released."
	hint_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	hint_l.add_theme_color_override("font_color", Color.html("#98b0be"))
	ch_card.add_child(hint_l)


func _build_tab_touch_dpad(parent: VBoxContainer, theme) -> void:
	var t_card := _make_section_card(parent, theme, "Virtual D-Pad & Controls")
	var r_thud := _make_row(t_card, theme, "Touch HUD Mode:")
	touch_hud_opt = OptionButton.new()
	touch_hud_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	touch_hud_opt.add_item("Auto (Mobile / Touch)", 0)
	touch_hud_opt.add_item("Always Show Virtual D-Pad", 1)
	touch_hud_opt.add_item("Off (Keyboard & Mouse)", 2)
	touch_hud_opt.item_selected.connect(func(i: int) -> void:
		force_touch_hud = false
		settings.touch_hud_mode = i
		save_to_disk()
		_on_changed.call(false)
	)
	r_thud.add_child(touch_hud_opt)

	var r_dpad := _make_row(t_card, theme, "Virtual D-Pad Size:")
	var dbox := VBoxContainer.new()
	dbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	dbox.add_theme_constant_override("separation", 4)
	r_dpad.add_child(dbox)

	var dtop := HBoxContainer.new()
	dtop.add_theme_constant_override("separation", 6)
	dbox.add_child(dtop)
	var d_minus: Button = theme.make_button("-", 13, false)
	d_minus.custom_minimum_size = Vector2(30, 28)
	d_minus.pressed.connect(func() -> void:
		settings.dpad_scale_pct = clampi(int(settings.get("dpad_scale_pct", 100)) - 10, 60, 160)
		save_to_disk()
		_on_changed.call(false)
	)
	dtop.add_child(d_minus)
	dpad_scale_preset_btns.append(d_minus)

	dpad_scale_slider = HSlider.new()
	dpad_scale_slider.min_value = 60
	dpad_scale_slider.max_value = 160
	dpad_scale_slider.step = 5
	dpad_scale_slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	dpad_scale_slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	dpad_scale_slider.value_changed.connect(func(v: float) -> void:
		if dpad_scale_val_lbl != null:
			dpad_scale_val_lbl.text = "%d%%" % int(round(v))
	)
	dpad_scale_slider.drag_ended.connect(func(_changed: bool) -> void:
		settings.dpad_scale_pct = clampi(int(round(dpad_scale_slider.value)), 60, 160)
		save_to_disk()
		_on_changed.call(false)
	)
	dtop.add_child(dpad_scale_slider)

	var d_plus: Button = theme.make_button("+", 13, false)
	d_plus.custom_minimum_size = Vector2(30, 28)
	d_plus.pressed.connect(func() -> void:
		settings.dpad_scale_pct = clampi(int(settings.get("dpad_scale_pct", 100)) + 10, 60, 160)
		save_to_disk()
		_on_changed.call(false)
	)
	dtop.add_child(d_plus)
	dpad_scale_preset_btns.append(d_plus)

	dpad_scale_val_lbl = theme.make_label(13)
	dpad_scale_val_lbl.custom_minimum_size = Vector2(54, 0)
	dtop.add_child(dpad_scale_val_lbl)
	labels.append(dpad_scale_val_lbl)

	var dpresets := HFlowContainer.new()
	dpresets.add_theme_constant_override("h_separation", 4)
	dpresets.add_theme_constant_override("v_separation", 4)
	dbox.add_child(dpresets)
	for pct in DPAD_SCALE_PRESETS:
		var dpval: int = pct
		var dpbtn: Button = theme.make_button("%d%%" % dpval, 12, false)
		dpbtn.pressed.connect(func() -> void:
			settings.dpad_scale_pct = dpval
			save_to_disk()
			_on_changed.call(false)
		)
		dpresets.add_child(dpbtn)
		dpad_scale_preset_btns.append(dpbtn)

	var r_cp := _make_row(t_card, theme, "Context Pills Size:")
	var cp_row := HBoxContainer.new()
	cp_row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cp_row.add_theme_constant_override("separation", 6)
	r_cp.add_child(cp_row)
	ctx_pill_slider = HSlider.new()
	ctx_pill_slider.min_value = 70
	ctx_pill_slider.max_value = 140
	ctx_pill_slider.step = 5
	ctx_pill_slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	ctx_pill_slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	ctx_pill_slider.value_changed.connect(func(v: float) -> void:
		if ctx_pill_val_lbl != null:
			ctx_pill_val_lbl.text = "%d%%" % int(round(v))
	)
	ctx_pill_slider.drag_ended.connect(func(_changed: bool) -> void:
		settings.context_pill_scale_pct = clampi(int(round(ctx_pill_slider.value)), 70, 140)
		save_to_disk()
		_on_changed.call(false)
	)
	cp_row.add_child(ctx_pill_slider)
	ctx_pill_val_lbl = theme.make_label(13)
	ctx_pill_val_lbl.custom_minimum_size = Vector2(54, 0)
	cp_row.add_child(ctx_pill_val_lbl)
	labels.append(ctx_pill_val_lbl)

	var r_dop := _make_row(t_card, theme, "D-Pad Opacity:")
	var dop_row := HBoxContainer.new()
	dop_row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	dop_row.add_theme_constant_override("separation", 6)
	r_dop.add_child(dop_row)
	dpad_opacity_slider = HSlider.new()
	dpad_opacity_slider.min_value = 35
	dpad_opacity_slider.max_value = 100
	dpad_opacity_slider.step = 5
	dpad_opacity_slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	dpad_opacity_slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	dpad_opacity_slider.value_changed.connect(func(v: float) -> void:
		if dpad_opacity_val_lbl != null:
			dpad_opacity_val_lbl.text = "%d%%" % int(round(v))
	)
	dpad_opacity_slider.drag_ended.connect(func(_c: bool) -> void:
		settings.dpad_opacity_pct = clampi(int(round(dpad_opacity_slider.value)), 35, 100)
		save_to_disk()
		_on_changed.call(false)
	)
	dop_row.add_child(dpad_opacity_slider)
	dpad_opacity_val_lbl = theme.make_label(13)
	dpad_opacity_val_lbl.custom_minimum_size = Vector2(54, 0)
	dop_row.add_child(dpad_opacity_val_lbl)
	labels.append(dpad_opacity_val_lbl)

	var g_card := _make_section_card(parent, theme, "Layout & Touch Gestures")
	var r_side := _make_row(g_card, theme, "D-Pad Screen Side:")
	dpad_side_opt = OptionButton.new()
	dpad_side_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	dpad_side_opt.add_item("Bottom-Left (Standard)", 0)
	dpad_side_opt.add_item("Bottom-Right (Left-Handed Swap)", 1)
	dpad_side_opt.item_selected.connect(func(i: int) -> void:
		settings.dpad_side = i
		save_to_disk()
		_on_changed.call(false)
	)
	r_side.add_child(dpad_side_opt)

	var r_tap := _make_row(g_card, theme, "Map Tap Behavior:")
	tap_mode_opt = OptionButton.new()
	tap_mode_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tap_mode_opt.add_item("Safe 2-Tap Confirm (Map & Atlas)", 0)
	tap_mode_opt.add_item("Single Step Toward Tap", 1)
	tap_mode_opt.add_item("Direct Auto-Walk on Tap", 2)
	tap_mode_opt.add_item("D-Pad Only (Tap = Tile Menu)", 3)
	tap_mode_opt.item_selected.connect(func(i: int) -> void:
		var map_idx := [1, 2, 0, 3]
		settings.touch_tap_mode = map_idx[clampi(i, 0, 3)]
		save_to_disk()
		_on_changed.call(false)
	)
	r_tap.add_child(tap_mode_opt)

	var r_lp := _make_row(g_card, theme, "Long-Press Delay:")
	var lp_row := HBoxContainer.new()
	lp_row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	lp_row.add_theme_constant_override("separation", 6)
	r_lp.add_child(lp_row)
	long_press_slider = HSlider.new()
	long_press_slider.min_value = 200
	long_press_slider.max_value = 600
	long_press_slider.step = 25
	long_press_slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	long_press_slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	long_press_slider.value_changed.connect(func(v: float) -> void:
		if long_press_val_lbl != null:
			long_press_val_lbl.text = "%d ms" % int(round(v))
	)
	long_press_slider.drag_ended.connect(func(_c: bool) -> void:
		settings.long_press_ms = clampi(int(round(long_press_slider.value)), 200, 600)
		save_to_disk()
		_on_changed.call(false)
	)
	lp_row.add_child(long_press_slider)
	long_press_val_lbl = theme.make_label(13)
	long_press_val_lbl.custom_minimum_size = Vector2(60, 0)
	lp_row.add_child(long_press_val_lbl)
	labels.append(long_press_val_lbl)

	haptics_chk = CheckButton.new()
	haptics_chk.text = "Enable touch haptic feedback on D-Pad & long-press"
	haptics_chk.toggled.connect(func(on: bool) -> void:
		settings.touch_haptics = on
		save_to_disk()
		_on_changed.call(false)
	)
	g_card.add_child(haptics_chk)


func _build_tab_windows_hud(parent: VBoxContainer, theme) -> void:
	var w_card := _make_section_card(parent, theme, "Window Positions & Opacity")
	var r_winpos := _make_row(w_card, theme, "Window Layout:")
	var whbox := HFlowContainer.new()
	whbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	whbox.add_theme_constant_override("h_separation", 8)
	whbox.add_theme_constant_override("v_separation", 4)
	r_winpos.add_child(whbox)
	reset_windows_btn = theme.make_button("Reset All Window Positions", 13, true)
	reset_windows_btn.pressed.connect(func() -> void:
		settings.window_offsets = {}
		reset_position()
		save_to_disk()
		if _on_reset_windows.is_valid():
			_on_reset_windows.call()
		if window_reset_status_lbl != null:
			window_reset_status_lbl.text = "Restored non-overlapping default positions for all windows & HUD panels."
	)
	whbox.add_child(reset_windows_btn)

	window_reset_status_lbl = theme.make_label(12)
	window_reset_status_lbl.text = "Drag any window or HUD card by its ⠿ grip bar (mouse or touch)."
	w_card.add_child(window_reset_status_lbl)

	remember_windows_chk = CheckButton.new()
	remember_windows_chk.text = "Remember dragged window positions across sessions"
	remember_windows_chk.toggled.connect(func(on: bool) -> void:
		settings.remember_window_positions = on
		save_to_disk()
	)
	w_card.add_child(remember_windows_chk)

	var r_hbscale := _make_row(w_card, theme, "Technique Bar Scale:")
	var hbbox := VBoxContainer.new()
	hbbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hbbox.add_theme_constant_override("separation", 4)
	r_hbscale.add_child(hbbox)

	var hbtop := HBoxContainer.new()
	hbtop.add_theme_constant_override("separation", 6)
	hbbox.add_child(hbtop)
	var hb_minus: Button = theme.make_button("-", 13, false)
	hb_minus.custom_minimum_size = Vector2(30, 28)
	hb_minus.pressed.connect(func() -> void:
		settings.hotbar_scale_pct = clampi(int(settings.get("hotbar_scale_pct", 100)) - 10, 70, 160)
		save_to_disk()
		_on_changed.call(false)
	)
	hbtop.add_child(hb_minus)
	hotbar_scale_preset_btns.append(hb_minus)

	hotbar_scale_slider = HSlider.new()
	hotbar_scale_slider.min_value = 70
	hotbar_scale_slider.max_value = 160
	hotbar_scale_slider.step = 5
	hotbar_scale_slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hotbar_scale_slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	hotbar_scale_slider.value_changed.connect(func(v: float) -> void:
		if hotbar_scale_val_lbl != null:
			hotbar_scale_val_lbl.text = "%d%%" % int(round(v))
	)
	hotbar_scale_slider.drag_ended.connect(func(_c: bool) -> void:
		settings.hotbar_scale_pct = clampi(int(round(hotbar_scale_slider.value)), 70, 160)
		save_to_disk()
		_on_changed.call(false)
	)
	hbtop.add_child(hotbar_scale_slider)

	var hb_plus: Button = theme.make_button("+", 13, false)
	hb_plus.custom_minimum_size = Vector2(30, 28)
	hb_plus.pressed.connect(func() -> void:
		settings.hotbar_scale_pct = clampi(int(settings.get("hotbar_scale_pct", 100)) + 10, 70, 160)
		save_to_disk()
		_on_changed.call(false)
	)
	hbtop.add_child(hb_plus)
	hotbar_scale_preset_btns.append(hb_plus)

	hotbar_scale_val_lbl = theme.make_label(13)
	hotbar_scale_val_lbl.custom_minimum_size = Vector2(54, 0)
	hbtop.add_child(hotbar_scale_val_lbl)
	labels.append(hotbar_scale_val_lbl)

	var hbpresets := HFlowContainer.new()
	hbpresets.add_theme_constant_override("h_separation", 4)
	hbpresets.add_theme_constant_override("v_separation", 4)
	hbbox.add_child(hbpresets)
	for pct in HOTBAR_SCALE_PRESETS:
		var hbpval: int = pct
		var hbpbtn: Button = theme.make_button("%d%%" % hbpval, 12, false)
		hbpbtn.pressed.connect(func() -> void:
			settings.hotbar_scale_pct = hbpval
			save_to_disk()
			_on_changed.call(false)
		)
		hbpresets.add_child(hbpbtn)
		hotbar_scale_preset_btns.append(hbpbtn)

	var op_pair := _make_pct_slider_row(w_card, theme, "HUD Panel Opacity:", "hud_opacity_pct", 60, 100, 5, true, hotbar_scale_preset_btns)
	hud_opacity_slider = op_pair[0]
	hud_opacity_val_lbl = op_pair[1]

	var hud_card := _make_section_card(parent, theme, "HUD Panels & Map Labels")
	var r_log := _make_row(hud_card, theme, "Chronicle Log Size:")
	log_height_opt = OptionButton.new()
	log_height_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	log_height_opt.add_item("Compact", 0)
	log_height_opt.add_item("Standard", 1)
	log_height_opt.add_item("Tall", 2)
	log_height_opt.add_item("Hidden", 3)
	log_height_opt.item_selected.connect(func(i: int) -> void:
		settings.log_height_mode = i
		save_to_disk()
		_on_changed.call(false)
	)
	r_log.add_child(log_height_opt)

	minimap_chk = CheckButton.new()
	minimap_chk.text = "Show top-right Mini-Atlas card"
	minimap_chk.toggled.connect(func(on: bool) -> void:
		settings.show_minimap = on
		save_to_disk()
		_on_changed.call(false)
	)
	hud_card.add_child(minimap_chk)

	disable_overhead_roles_chk = CheckButton.new()
	disable_overhead_roles_chk.text = "Disable overhead NPC profession & role displays"
	disable_overhead_roles_chk.toggled.connect(func(on: bool) -> void:
		settings.disable_overhead_professions = on
		if npc_role_opt != null:
			npc_role_opt.disabled = on
		save_to_disk()
		_on_changed.call(false)
	)
	hud_card.add_child(disable_overhead_roles_chk)

	var r_role := _make_row(hud_card, theme, "NPC Profession Labels:")
	npc_role_opt = OptionButton.new()
	npc_role_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	npc_role_opt.add_item("Hover / Look Only", 0)
	npc_role_opt.add_item("Nearby Specialists (Default)", 1)
	npc_role_opt.add_item("Always Show All", 2)
	npc_role_opt.item_selected.connect(func(i: int) -> void:
		settings.npc_role_labels = i
		save_to_disk()
		_on_changed.call(false)
	)
	r_role.add_child(npc_role_opt)

	bar_chk = CheckButton.new()
	bar_chk.text = "Show Quick-Action Drawer / Toolbar"
	bar_chk.toggled.connect(func(on: bool) -> void:
		settings.show_toolbar = on
		save_to_disk()
		_on_changed.call(false)
	)
	hud_card.add_child(bar_chk)

	show_all_studios_chk = CheckButton.new()
	show_all_studios_chk.text = "Show all late-game studios immediately (Veteran HUD)"
	show_all_studios_chk.toggled.connect(func(on: bool) -> void:
		settings.show_all_studios = on
		save_to_disk()
		_on_changed.call(false)
	)
	hud_card.add_child(show_all_studios_chk)

	drawer_chk = CheckButton.new()
	drawer_chk.text = "Collapse bottom-right action grid into expandable Menus drawer"
	drawer_chk.toggled.connect(func(on: bool) -> void:
		settings.toolbar_collapsed = 1 if on else 0
		save_to_disk()
		_on_changed.call(false)
	)
	hud_card.add_child(drawer_chk)

	hide_keys_chk = CheckButton.new()
	hide_keys_chk.text = "Hide keyboard shortcut labels like (i)/(F6)/(Esc) on buttons"
	hide_keys_chk.toggled.connect(func(on: bool) -> void:
		settings.hide_keybind_labels = 1 if on else 0
		save_to_disk()
		_on_changed.call(false)
	)
	hud_card.add_child(hide_keys_chk)

	hp_chk = CheckButton.new()
	hp_chk.text = "Show creature health bars on map"
	hp_chk.toggled.connect(func(on: bool) -> void:
		settings.show_health_bars = on
		save_to_disk()
		_on_changed.call(false)
	)
	hud_card.add_child(hp_chk)

	hover_chk = CheckButton.new()
	hover_chk.text = "Show tile hover summary in top HUD"
	hover_chk.toggled.connect(func(on: bool) -> void:
		settings.show_hover_tooltip = on
		save_to_disk()
		_on_changed.call(false)
	)
	hud_card.add_child(hover_chk)


func _build_tab_gameplay(parent: VBoxContainer, theme) -> void:
	var g_card := _make_section_card(parent, theme, "Controls & Automation")
	var r_rep := _make_row(g_card, theme, "Hold / Auto Speed:")
	repeat_opt = OptionButton.new()
	repeat_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	repeat_opt.add_item("Slow", 0)
	repeat_opt.add_item("Normal", 1)
	repeat_opt.add_item("Fast", 2)
	repeat_opt.add_item("Turbo", 3)
	repeat_opt.item_selected.connect(func(i: int) -> void:
		settings.repeat_speed = i
		save_to_disk()
		_on_changed.call(false)
	)
	r_rep.add_child(repeat_opt)

	stop_harvest_chk = CheckButton.new()
	stop_harvest_chk.text = "Auto-Explore: Pause near spotted herbs, trees, or mineral nodes"
	stop_harvest_chk.toggled.connect(func(on: bool) -> void:
		settings.stop_explore_harvest = on
		save_to_disk()
		_on_changed.call(false)
	)
	g_card.add_child(stop_harvest_chk)

	stop_npc_chk = CheckButton.new()
	stop_npc_chk.text = "Auto-Explore: Pause near neutral NPCs & wandering merchants"
	stop_npc_chk.toggled.connect(func(on: bool) -> void:
		settings.stop_explore_npc = on
		save_to_disk()
		_on_changed.call(false)
	)
	g_card.add_child(stop_npc_chk)

	safe_tut_chk = CheckButton.new()
	safe_tut_chk.text = "Enable Safe Practice protection in Tutorial Academy by default"
	safe_tut_chk.toggled.connect(func(on: bool) -> void:
		settings.tutorial_safe_practice = on
		save_to_disk()
	)
	g_card.add_child(safe_tut_chk)

	smart_tips_chk = CheckButton.new()
	smart_tips_chk.text = "Smart Dao Tips (First-time contextual hints during real runs)"
	smart_tips_chk.toggled.connect(func(on: bool) -> void:
		settings.smart_dao_tips = on
		save_to_disk()
		_on_changed.call(false)
	)
	g_card.add_child(smart_tips_chk)

	perma_chk = CheckButton.new()
	perma_chk.text = "Default new characters to Permadeath"
	perma_chk.toggled.connect(func(on: bool) -> void:
		settings.default_permadeath = on
		save_to_disk()
		_on_changed.call(false)
	)
	g_card.add_child(perma_chk)

	vi_chk = CheckButton.new()
	vi_chk.text = "Enable Vi-keys movement (hjkl + yubn; 'j' opens Quests when off)"
	vi_chk.toggled.connect(func(on: bool) -> void:
		settings.vi_keys = on
		save_to_disk()
		_on_changed.call(false)
	)
	g_card.add_child(vi_chk)

	var r_card := _make_section_card(parent, theme, "Resets & Tools")
	var rhbox := HFlowContainer.new()
	rhbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rhbox.add_theme_constant_override("h_separation", 8)
	rhbox.add_theme_constant_override("v_separation", 4)
	r_card.add_child(rhbox)

	reset_tut_btn = theme.make_button("Reset Tutorial Badges", 13, false)
	reset_tut_btn.pressed.connect(func() -> void:
		settings.completed_tutorials = []
		save_to_disk()
		if gameplay_status_lbl != null:
			gameplay_status_lbl.text = "Cleared all [OK] Tutorial Academy completion badges."
	)
	rhbox.add_child(reset_tut_btn)

	reset_jit_btn = theme.make_button("Reset Smart Tips", 13, false)
	reset_jit_btn.pressed.connect(func() -> void:
		settings.dismissed_jit_tips = []
		save_to_disk()
		if gameplay_status_lbl != null:
			gameplay_status_lbl.text = "Cleared all dismissed Smart Dao Tips."
	)
	rhbox.add_child(reset_jit_btn)

	dev_sandbox_btn = theme.make_button("Open Playtest Sandbox (F12)", 13, false)
	dev_sandbox_btn.visible = false
	dev_sandbox_btn.pressed.connect(func() -> void:
		panel.visible = false
		if _on_open_dev_sandbox.is_valid():
			_on_open_dev_sandbox.call()
	)
	rhbox.add_child(dev_sandbox_btn)

	reset_all_btn = theme.make_button("Reset All Settings", 13, false)
	reset_all_btn.pressed.connect(func() -> void:
		var done_tuts: Variant = settings.get("completed_tutorials", [])
		var keep_wm: int = int(settings.get("window_mode", 0))
		settings = _default_settings_copy()
		settings["completed_tutorials"] = done_tuts
		settings["window_mode"] = keep_wm
		force_touch_hud = false
		override_ui_scale_pct = 0
		reset_position()
		save_to_disk()
		if _on_reset_windows.is_valid():
			_on_reset_windows.call()
		_on_changed.call(true)
		if gameplay_status_lbl != null:
			gameplay_status_lbl.text = "Restored all Settings to defaults."
	)
	rhbox.add_child(reset_all_btn)

	gameplay_status_lbl = theme.make_label(12)
	gameplay_status_lbl.text = ""
	gameplay_status_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	r_card.add_child(gameplay_status_lbl)


func _build_tab_mods_saves(parent: VBoxContainer, theme) -> void:
	var s_card := _make_section_card(parent, theme, "Save Slots & Backup")
	var bhbox := HFlowContainer.new()
	bhbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	bhbox.add_theme_constant_override("h_separation", 8)
	bhbox.add_theme_constant_override("v_separation", 4)
	s_card.add_child(bhbox)
	open_save_mgr_btn = theme.make_button("Open Save Manager", 13, true)
	open_save_mgr_btn.pressed.connect(func() -> void:
		panel.visible = false
		if _on_open_save_mgr.is_valid():
			_on_open_save_mgr.call()
	)
	bhbox.add_child(open_save_mgr_btn)
	export_save_btn = theme.make_button("Export Save JSON", 13, false)
	export_save_btn.pressed.connect(func() -> void:
		if _on_export_save.is_valid() and save_status_lbl != null:
			save_status_lbl.text = str(_on_export_save.call())
	)
	bhbox.add_child(export_save_btn)
	import_save_btn = theme.make_button("Import Clipboard", 13, false)
	import_save_btn.pressed.connect(func() -> void:
		if _on_import_save.is_valid() and save_status_lbl != null:
			save_status_lbl.text = str(_on_import_save.call())
	)
	bhbox.add_child(import_save_btn)

	save_status_lbl = theme.make_label(12)
	save_status_lbl.text = "Saves live in persistent user://saves across versions on PC & Android; lock copies in Save Manager!"
	save_status_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	s_card.add_child(save_status_lbl)

	var m_card := _make_section_card(parent, theme, "External Mods & Validation Diagnostics")
	var mhbox := HFlowContainer.new()
	mhbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	mhbox.add_theme_constant_override("h_separation", 8)
	mhbox.add_theme_constant_override("v_separation", 4)
	m_card.add_child(mhbox)
	mod_import_btn = theme.make_button("Import .toml File", 13, true)
	mod_import_btn.pressed.connect(func() -> void:
		if mod_file_dialog != null:
			mod_file_dialog.popup_centered_ratio(0.75)
	)
	mhbox.add_child(mod_import_btn)
	mod_paste_btn = theme.make_button("Paste Mod TOML", 13, false)
	mod_paste_btn.pressed.connect(func() -> void:
		if _on_paste_mod.is_valid() and mod_status_lbl != null:
			mod_status_lbl.text = str(_on_paste_mod.call())
			refresh_mod_diagnostics(_sim_ref, _mods_dir_ref)
	)
	mhbox.add_child(mod_paste_btn)
	mod_reload_btn = theme.make_button("Reload Mods", 13, false)
	mod_reload_btn.pressed.connect(func() -> void:
		if _on_reload_mods.is_valid() and mod_status_lbl != null:
			mod_status_lbl.text = str(_on_reload_mods.call())
			refresh_mod_diagnostics(_sim_ref, _mods_dir_ref)
	)
	mhbox.add_child(mod_reload_btn)

	mod_status_lbl = theme.make_label(12)
	mod_status_lbl.text = "Place <mod_id>/mod.toml + content .toml under user://mods (or Android/data/com.nubyll.xianlu/files/mods)."
	mod_status_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	m_card.add_child(mod_status_lbl)

	mod_diag_vbox = VBoxContainer.new()
	mod_diag_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	mod_diag_vbox.add_theme_constant_override("separation", 6)
	m_card.add_child(mod_diag_vbox)

	mod_file_dialog = FileDialog.new()
	mod_file_dialog.file_mode = FileDialog.FILE_MODE_OPEN_FILE
	mod_file_dialog.access = FileDialog.ACCESS_FILESYSTEM
	mod_file_dialog.filters = PackedStringArray(["*.toml ; Xianlu TOML Mod"])
	mod_file_dialog.file_selected.connect(func(p: String) -> void:
		if _on_import_mod_file.is_valid() and mod_status_lbl != null:
			mod_status_lbl.text = str(_on_import_mod_file.call(p))
			refresh_mod_diagnostics(_sim_ref, _mods_dir_ref)
	)
	add_child(mod_file_dialog)


func set_window_mode_callback(on_wm: Callable) -> void:
	_on_window_mode_changed = on_wm


func set_window_reset_callback(on_reset: Callable) -> void:
	_on_reset_windows = on_reset


func set_save_callbacks(on_open_mgr: Callable, on_export: Callable, on_import: Callable) -> void:
	_on_open_save_mgr = on_open_mgr
	_on_export_save = on_export
	_on_import_save = on_import


func set_mod_callbacks(on_import_file: Callable, on_paste: Callable, on_reload: Callable, summary: String) -> void:
	_on_import_mod_file = on_import_file
	_on_paste_mod = on_paste
	_on_reload_mods = on_reload
	if mod_status_lbl != null and summary != "":
		mod_status_lbl.text = summary


func set_test_sfx_callback(cb: Callable) -> void:
	_on_test_sfx = cb


func _mk_mod_pill(txt: String, col: Color) -> PanelContainer:
	var pc := PanelContainer.new()
	var sb := StyleBoxFlat.new()
	sb.bg_color = Color(col.r, col.g, col.b, 0.16)
	sb.border_color = col
	sb.set_border_width_all(1)
	sb.set_corner_radius_all(4)
	sb.content_margin_left = 7
	sb.content_margin_right = 7
	sb.content_margin_top = 2
	sb.content_margin_bottom = 2
	pc.add_theme_stylebox_override("panel", sb)
	var l: Label = _theme_ref.make_label(11)
	l.text = txt
	l.autowrap_mode = TextServer.AUTOWRAP_OFF
	l.add_theme_color_override("font_color", col)
	pc.add_child(l)
	return pc


func _mk_mod_card(bg: Color, border: Color) -> PanelContainer:
	var pc := PanelContainer.new()
	var sb := StyleBoxFlat.new()
	sb.bg_color = bg
	sb.border_color = border
	sb.set_border_width_all(1)
	sb.set_corner_radius_all(5)
	sb.content_margin_left = 9
	sb.content_margin_right = 9
	sb.content_margin_top = 6
	sb.content_margin_bottom = 6
	pc.add_theme_stylebox_override("panel", sb)
	return pc


func refresh_mod_diagnostics(sim_ref, mods_dir: String) -> void:
	_sim_ref = sim_ref
	_mods_dir_ref = mods_dir
	if sim_ref == null or mod_diag_vbox == null or _theme_ref == null or not sim_ref.has_method("mod_manager_json"):
		return
	for ch in mod_diag_vbox.get_children():
		mod_diag_vbox.remove_child(ch)
		ch.queue_free()
	var parsed: Variant = JSON.parse_string(str(sim_ref.mod_manager_json(mods_dir)))
	if not (parsed is Dictionary):
		return

	var pills := HFlowContainer.new()
	pills.add_theme_constant_override("h_separation", 6)
	pills.add_theme_constant_override("v_separation", 4)
	mod_diag_vbox.add_child(pills)
	var l_cnt := int(parsed.get("loaded_count", 0))
	var e_cnt := int(parsed.get("error_count", 0))
	var q_cnt := int(parsed.get("quarantined_count", 0))
	var o_cnt := int(parsed.get("override_count", 0))
	pills.add_child(_mk_mod_pill("Loaded Mods: %d" % l_cnt, Color.html("#52c9b2")))
	pills.add_child(_mk_mod_pill("Errors: %d" % e_cnt, Color.html("#52c9b2") if e_cnt == 0 else Color.html("#e06c6c")))
	pills.add_child(_mk_mod_pill("Quarantined: %d" % q_cnt, Color.html("#8da0ad") if q_cnt == 0 else Color.html("#e0a870")))
	pills.add_child(_mk_mod_pill("Overrides: %d" % o_cnt, Color.html("#6cc7d9")))

	var dir_lbl: Label = _theme_ref.make_label(11)
	dir_lbl.text = "Mods Directory: %s" % str(parsed.get("mods_dir", mods_dir))
	dir_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	dir_lbl.add_theme_color_override("font_color", Color.html("#98b0be"))
	mod_diag_vbox.add_child(dir_lbl)

	var lh: Label = _theme_ref.make_label(13)
	lh.text = "Loaded Mods (Dependency Order)"
	lh.add_theme_color_override("font_color", Color.html("#f2d891"))
	mod_diag_vbox.add_child(lh)

	var mods: Array = parsed.get("loaded_mods", [])
	if mods.is_empty():
		var empty_l: Label = _theme_ref.make_label(12)
		empty_l.text = "No mods loaded yet."
		empty_l.add_theme_color_override("font_color", Color.html("#98b0be"))
		mod_diag_vbox.add_child(empty_l)
	else:
		for m in mods:
			if not (m is Dictionary):
				continue
			var card := _mk_mod_card(Color(0.055, 0.085, 0.11, 0.95), Color.html("#4a7c82"))
			mod_diag_vbox.add_child(card)
			var mv := VBoxContainer.new()
			mv.add_theme_constant_override("separation", 2)
			card.add_child(mv)
			var mh := HBoxContainer.new()
			mh.add_theme_constant_override("separation", 6)
			mv.add_child(mh)
			var ml: Label = _theme_ref.make_label(12)
			ml.text = "%s (%s)" % [str(m.get("name", m.get("id", ""))), str(m.get("id", ""))]
			ml.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			ml.add_theme_color_override("font_color", Color.html("#f4eedf"))
			mh.add_child(ml)
			mh.add_child(_mk_mod_pill("v%s" % str(m.get("version", "0.1")), Color.html("#f2d891")))
			var deps: Array = m.get("dependencies", [])
			if not deps.is_empty():
				var dl: Label = _theme_ref.make_label(11)
				dl.text = "Requires: %s" % ", ".join(deps)
				dl.add_theme_color_override("font_color", Color.html("#7edfd4"))
				dl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
				mv.add_child(dl)
			var desc := str(m.get("description", ""))
			if desc != "":
				var desc_l: Label = _theme_ref.make_label(11)
				desc_l.text = desc
				desc_l.add_theme_color_override("font_color", Color.html("#b7cbd6"))
				desc_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
				mv.add_child(desc_l)

	var vh: Label = _theme_ref.make_label(13)
	vh.text = "Validation & Quarantine Diagnostics"
	vh.add_theme_color_override("font_color", Color.html("#f2d891"))
	mod_diag_vbox.add_child(vh)

	var errs: Array = parsed.get("errors", [])
	var quar: Array = parsed.get("quarantined_mods", [])
	if errs.is_empty() and quar.is_empty():
		var ok_card := _mk_mod_card(Color(0.05, 0.14, 0.10, 0.95), Color.html("#52c9b2"))
		mod_diag_vbox.add_child(ok_card)
		var ok_l: Label = _theme_ref.make_label(12)
		ok_l.text = "All mod files passed validation with 0 errors."
		ok_l.add_theme_color_override("font_color", Color.html("#8ee8c8"))
		ok_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		ok_card.add_child(ok_l)
	else:
		var err_card := _mk_mod_card(Color(0.18, 0.06, 0.06, 0.95), Color.html("#e06c6c"))
		mod_diag_vbox.add_child(err_card)
		var ev := VBoxContainer.new()
		ev.add_theme_constant_override("separation", 3)
		err_card.add_child(ev)
		if not quar.is_empty():
			var ql: Label = _theme_ref.make_label(11)
			ql.text = "Quarantined Mods: %s" % ", ".join(quar)
			ql.add_theme_color_override("font_color", Color.html("#f2b45a"))
			ql.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			ev.add_child(ql)
		for err in errs:
			var el: Label = _theme_ref.make_label(11)
			el.text = "· %s" % str(err)
			el.add_theme_color_override("font_color", Color.html("#ffb3b3"))
			el.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			ev.add_child(el)

	var overrides: Array = parsed.get("overrides", [])
	if not overrides.is_empty():
		var oh: Label = _theme_ref.make_label(13)
		oh.text = "Definition Overrides (%d)" % overrides.size()
		oh.add_theme_color_override("font_color", Color.html("#f2d891"))
		mod_diag_vbox.add_child(oh)
		var ov_card := _mk_mod_card(Color(0.06, 0.08, 0.11, 0.95), Color.html("#6cc7d9"))
		mod_diag_vbox.add_child(ov_card)
		var ov_v := VBoxContainer.new()
		ov_v.add_theme_constant_override("separation", 2)
		ov_card.add_child(ov_v)
		for ov in overrides:
			var ol: Label = _theme_ref.make_label(11)
			ol.text = "· %s" % str(ov)
			ol.add_theme_color_override("font_color", Color.html("#c4d6e0"))
			ol.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			ov_v.add_child(ol)


func is_tutorial_completed(ch: int) -> bool:
	var arr: Variant = settings.get("completed_tutorials", [])
	if not (arr is Array):
		return false
	return arr.has(ch) or arr.has(float(ch))


func mark_tutorial_completed(ch: int) -> void:
	var arr: Variant = settings.get("completed_tutorials", [])
	var next: Array = arr.duplicate() if arr is Array else []
	if not next.has(ch) and not next.has(float(ch)):
		next.append(ch)
		settings["completed_tutorials"] = next
		save_to_disk()


func _make_row(parent: VBoxContainer, theme, caption: String) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	parent.add_child(row)
	var lbl: Label = theme.make_label(13)
	lbl.custom_minimum_size = Vector2(150, 0)
	lbl.text = caption
	row.add_child(lbl)
	labels.append(lbl)
	return row


func _sync_pct_pair(slider: HSlider, lbl: Label, val: int) -> void:
	if slider != null:
		slider.set_value_no_signal(val)
	if lbl != null:
		lbl.text = "%d%%" % val


func sync_controls() -> void:
	if win_opt == null:
		return
	win_opt.selected = clampi(int(settings.get("window_mode", 0)), 0, 2)
	font_opt.selected = clampi(int(settings.get("font_scale", 1)), 0, 3)
	var eff_scale := effective_ui_scale_pct()
	if ui_scale_slider != null:
		ui_scale_slider.set_value_no_signal(eff_scale)
	if ui_scale_val_lbl != null:
		var is_auto := int(settings.get("ui_scale_pct", 0)) <= 0 and override_ui_scale_pct <= 0
		ui_scale_val_lbl.text = "%d%%%s" % [eff_scale, " (Auto)" if is_auto else ""]
	zoom_opt.selected = clampi(int(settings.get("default_zoom_idx", 2)), 0, maxi(0, _zoom_count - 1))
	if grid_chk != null:
		grid_chk.set_pressed_no_signal(bool(settings.get("show_tile_grid", false)))
	if fps_limit_opt != null:
		fps_limit_opt.selected = clampi(int(settings.get("fps_limit_idx", 1)), 0, FPS_LIMIT_VALUES.size() - 1)
	if vsync_chk != null:
		vsync_chk.set_pressed_no_signal(bool(settings.get("vsync_enabled", true)))
	if fps_counter_chk != null:
		fps_counter_chk.set_pressed_no_signal(bool(settings.get("show_fps_counter", false)))
	if combat_vfx_opt != null:
		var vmode := clampi(int(settings.get("combat_vfx_mode", 2)), 0, 2)
		for vi in combat_vfx_opt.item_count:
			if combat_vfx_opt.get_item_id(vi) == vmode:
				combat_vfx_opt.selected = vi
				break
	if ambient_fx_chk != null:
		ambient_fx_chk.set_pressed_no_signal(bool(settings.get("ambient_fx_enabled", true)))
	if weather_motes_chk != null:
		weather_motes_chk.set_pressed_no_signal(bool(settings.get("weather_motes_enabled", true)))
	if water_shimmer_chk != null:
		water_shimmer_chk.set_pressed_no_signal(bool(settings.get("water_shimmer_enabled", true)))
	if shadows_chk != null:
		shadows_chk.set_pressed_no_signal(bool(settings.get("shadows_enabled", true)))
	if aura_rings_chk != null:
		aura_rings_chk.set_pressed_no_signal(bool(settings.get("aura_rings_enabled", true)))
	if flash_chk != null:
		flash_chk.set_pressed_no_signal(bool(settings.get("combat_flash_vfx", true)))
	if shake_chk != null:
		shake_chk.set_pressed_no_signal(bool(settings.get("screen_shake_enabled", true)))
	if entity_anim_chk != null:
		entity_anim_chk.set_pressed_no_signal(bool(settings.get("entity_anim_enabled", true)))
	if floating_nums_chk != null:
		floating_nums_chk.set_pressed_no_signal(bool(settings.get("floating_numbers_enabled", true)))

	# Tab 1: Audio
	_sync_pct_pair(master_vol_slider, master_vol_val_lbl, clampi(int(settings.get("master_volume_pct", 100)), 0, 100))
	_sync_pct_pair(music_vol_slider, music_vol_val_lbl, clampi(int(settings.get("music_volume_pct", 70)), 0, 100))
	_sync_pct_pair(sfx_vol_slider, sfx_vol_val_lbl, clampi(int(settings.get("sfx_volume_pct", 70)), 0, 100))
	_sync_pct_pair(amb_vol_slider, amb_vol_val_lbl, clampi(int(settings.get("ambience_volume_pct", 70)), 0, 100))
	if mute_all_chk != null:
		mute_all_chk.set_pressed_no_signal(bool(settings.get("mute_all_audio", false)))
	if mute_unfocus_chk != null:
		mute_unfocus_chk.set_pressed_no_signal(bool(settings.get("mute_on_unfocus", false)))

	# Tab 2: Windows & HUD
	if remember_windows_chk != null:
		remember_windows_chk.set_pressed_no_signal(bool(settings.get("remember_window_positions", true)))
	var hb_pct := clampi(int(settings.get("hotbar_scale_pct", 100)), 70, 160)
	if hotbar_scale_slider != null:
		hotbar_scale_slider.set_value_no_signal(hb_pct)
	if hotbar_scale_val_lbl != null:
		hotbar_scale_val_lbl.text = "%d%%" % hb_pct
	_sync_pct_pair(hud_opacity_slider, hud_opacity_val_lbl, clampi(int(settings.get("hud_opacity_pct", 92)), 60, 100))
	if log_height_opt != null:
		log_height_opt.selected = clampi(int(settings.get("log_height_mode", 1)), 0, 3)
	if minimap_chk != null:
		minimap_chk.set_pressed_no_signal(bool(settings.get("show_minimap", true)))
	var hide_prof := bool(settings.get("disable_overhead_professions", false))
	if disable_overhead_roles_chk != null:
		disable_overhead_roles_chk.set_pressed_no_signal(hide_prof)
	if npc_role_opt != null:
		npc_role_opt.selected = clampi(int(settings.get("npc_role_labels", 1)), 0, 2)
		npc_role_opt.disabled = hide_prof
	if bar_chk != null:
		bar_chk.set_pressed_no_signal(bool(settings.get("show_toolbar", true)))
	if show_all_studios_chk != null:
		show_all_studios_chk.set_pressed_no_signal(bool(settings.get("show_all_studios", false)))
	if drawer_chk != null:
		drawer_chk.set_pressed_no_signal(effective_toolbar_collapsed())
	if hide_keys_chk != null:
		hide_keys_chk.set_pressed_no_signal(effective_hide_keybinds())
	if hp_chk != null:
		hp_chk.set_pressed_no_signal(bool(settings.get("show_health_bars", true)))
	if hover_chk != null:
		hover_chk.set_pressed_no_signal(bool(settings.get("show_hover_tooltip", true)))

	# Tab 3: Touch & D-Pad
	if touch_hud_opt != null:
		touch_hud_opt.selected = clampi(int(settings.get("touch_hud_mode", 0)), 0, 2)
	var dp_pct := clampi(int(settings.get("dpad_scale_pct", 100)), 60, 160)
	if dpad_scale_slider != null:
		dpad_scale_slider.set_value_no_signal(dp_pct)
	if dpad_scale_val_lbl != null:
		dpad_scale_val_lbl.text = "%d%%" % dp_pct
	var cp_pct := clampi(int(settings.get("context_pill_scale_pct", 100)), 70, 140)
	if ctx_pill_slider != null:
		ctx_pill_slider.set_value_no_signal(cp_pct)
	if ctx_pill_val_lbl != null:
		ctx_pill_val_lbl.text = "%d%%" % cp_pct
	var dp_op := clampi(int(settings.get("dpad_opacity_pct", 90)), 35, 100)
	if dpad_opacity_slider != null:
		dpad_opacity_slider.set_value_no_signal(dp_op)
	if dpad_opacity_val_lbl != null:
		dpad_opacity_val_lbl.text = "%d%%" % dp_op
	if dpad_side_opt != null:
		dpad_side_opt.selected = clampi(int(settings.get("dpad_side", 0)), 0, 1)
	if tap_mode_opt != null:
		var tmode := effective_touch_tap_mode()
		var idx := 0
		if tmode == 2:
			idx = 1
		elif tmode == 0:
			idx = 2
		elif tmode == 3:
			idx = 3
		tap_mode_opt.selected = idx
	var lp_ms := clampi(int(settings.get("long_press_ms", 350)), 200, 600)
	if long_press_slider != null:
		long_press_slider.set_value_no_signal(lp_ms)
	if long_press_val_lbl != null:
		long_press_val_lbl.text = "%d ms" % lp_ms
	if haptics_chk != null:
		haptics_chk.set_pressed_no_signal(bool(settings.get("touch_haptics", true)))

	# Tab 4: Gameplay
	if repeat_opt != null:
		repeat_opt.selected = clampi(int(settings.get("repeat_speed", 1)), 0, REPEAT_INTERVALS.size() - 1)
	if stop_harvest_chk != null:
		stop_harvest_chk.set_pressed_no_signal(bool(settings.get("stop_explore_harvest", false)))
	if stop_npc_chk != null:
		stop_npc_chk.set_pressed_no_signal(bool(settings.get("stop_explore_npc", false)))
	if safe_tut_chk != null:
		safe_tut_chk.set_pressed_no_signal(bool(settings.get("tutorial_safe_practice", true)))
	if smart_tips_chk != null:
		smart_tips_chk.set_pressed_no_signal(bool(settings.get("smart_dao_tips", true)))
	if perma_chk != null:
		perma_chk.set_pressed_no_signal(bool(settings.get("default_permadeath", false)))
	if vi_chk != null:
		vi_chk.set_pressed_no_signal(bool(settings.get("vi_keys", false)))


func retheme(theme, bg_col: Color, panel_col: Color, hi_col: Color, text_col: Color, dim_col: Color) -> void:
	var solid_bg := bg_col
	solid_bg.a = 0.97
	theme.set_panel_bg(panel, solid_bg, hi_col)
	title_lbl.add_theme_color_override("font_color", hi_col)
	for i in tab_btns.size():
		theme.restyle_button(tab_btns[i], bg_col, panel_col, hi_col, text_col, dim_col, i == active_tab, 12)
	for l in labels:
		l.add_theme_color_override("font_color", text_col)
	for sh in section_headings:
		sh.add_theme_color_override("font_color", hi_col)
	for chk in [
		grid_chk, vsync_chk, fps_counter_chk, ambient_fx_chk, weather_motes_chk,
		water_shimmer_chk, shadows_chk, aura_rings_chk, flash_chk, shake_chk,
		entity_anim_chk, floating_nums_chk, mute_all_chk, mute_unfocus_chk,
		haptics_chk, remember_windows_chk, minimap_chk, disable_overhead_roles_chk,
		bar_chk, show_all_studios_chk, drawer_chk, hide_keys_chk, hp_chk, hover_chk,
		stop_harvest_chk, stop_npc_chk, safe_tut_chk, smart_tips_chk, perma_chk, vi_chk,
	]:
		if chk != null:
			chk.add_theme_color_override("font_color", text_col)
	for dl in [perf_status_lbl, window_reset_status_lbl, gameplay_status_lbl, save_status_lbl, mod_status_lbl]:
		if dl != null:
			dl.add_theme_color_override("font_color", dim_col)
	if header_close_btn != null:
		theme.restyle_button(header_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 13)
	for pb in ui_scale_preset_btns:
		theme.restyle_button(pb, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
	for pfb in perf_preset_btns:
		theme.restyle_button(pfb, bg_col, panel_col, hi_col, text_col, dim_col, pfb.text == "Balanced", 12)
	for abn in audio_btns:
		theme.restyle_button(abn, bg_col, panel_col, hi_col, text_col, dim_col, abn == test_sfx_btn, 12)
	for db in dpad_scale_preset_btns:
		theme.restyle_button(db, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
	for hb in hotbar_scale_preset_btns:
		theme.restyle_button(hb, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
	for btn in [export_save_btn, import_save_btn, mod_paste_btn, mod_reload_btn, reset_tut_btn, reset_jit_btn, reset_all_btn]:
		if btn != null:
			theme.restyle_button(btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 13)
	for ab in [reset_windows_btn, open_save_mgr_btn, mod_import_btn]:
		if ab != null:
			theme.restyle_button(ab, bg_col, panel_col, hi_col, text_col, dim_col, true, 13)
	if close_btn != null:
		var close_lbl: String = theme.strip_keybind("Done (Esc)")
		close_btn.text = close_lbl
		theme.restyle_button(close_btn, bg_col, panel_col, hi_col, text_col, dim_col, true)


func set_dev_sandbox_enabled(on: bool) -> void:
	if dev_sandbox_btn != null:
		dev_sandbox_btn.visible = on
