extends Control
## Persistent 5-Tab Settings dialog (Display, Touch & D-Pad, Windows & HUD, Gameplay & Audio, Mods & Saves).

const SETTINGS_PATH := "user://settings.cfg"
const REPEAT_INTERVALS := [0.11, 0.075, 0.045, 0.024]
const AUTO_STEP_INTERVALS := [0.055, 0.030, 0.015, 0.007]
const UI_SCALE_PRESETS := [100, 125, 150, 175, 200]
const DPAD_SCALE_PRESETS := [75, 100, 125, 150]
const HOTBAR_SCALE_PRESETS := [75, 100, 125, 150]
const TAB_NAMES := ["Display", "Touch & D-Pad", "Windows & HUD", "Gameplay & Audio", "Mods & Saves"]

var settings := {
	"window_mode": 0,
	"font_scale": 1,
	"ui_scale_pct": 0,  # 0 = Auto (155 on Android/iOS, 100 on Desktop)
	"hotbar_scale_pct": 100,  # 70..160 (Desktop & Mobile Technique/Action Bar scale)
	"touch_hud_mode": 0,  # 0 = Auto (Mobile), 1 = Always On, 2 = Off
	"touch_tap_mode": -1,  # -1 = Auto (2-Tap when Touch HUD active), 0..3 explicit
	"dpad_scale_pct": 100,  # 60..160
	"context_pill_scale_pct": 100,  # 70..140 (decoupled from D-Pad size)
	"log_width_px": 0,  # 0 = responsive auto width
	"log_height_px": 0,  # 0 = responsive auto height
	"dpad_opacity_pct": 90,  # 35..100
	"dpad_side": 0,  # 0 = Bottom-Left, 1 = Bottom-Right (Left-Handed)
	"long_press_ms": 350,  # 200..600
	"touch_haptics": true,
	"hide_keybind_labels": -1,  # -1 = Auto (On when Touch HUD active), 0 = Off, 1 = On
	"toolbar_collapsed": -1,  # -1 = Auto (Collapsed when Touch HUD active), 0 = Expanded, 1 = Collapsed
	"remember_window_positions": true,
	"window_offsets": {},
	"hud_opacity_pct": 92,  # 60..100
	"log_height_mode": 1,  # 0 = Compact, 1 = Standard, 2 = Tall, 3 = Hidden
	"show_minimap": true,
	"npc_role_labels": 1,
	"disable_overhead_professions": false,
	"show_tile_grid": false,
	"combat_flash_vfx": true,
	"default_zoom_idx": 2,
	"repeat_speed": 1,
	"show_health_bars": true,
	"show_toolbar": true,
	"show_hover_tooltip": true,
	"default_permadeath": false,
	"vi_keys": false,
	"stop_explore_harvest": false,
	"stop_explore_npc": false,
	"sfx_volume": 2,
	"completed_tutorials": [],
	"tutorial_safe_practice": true,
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

# Tab 0: Display
var win_opt: OptionButton
var font_opt: OptionButton
var ui_scale_slider: HSlider
var ui_scale_val_lbl: Label
var ui_scale_preset_btns: Array[Button] = []
var zoom_opt: OptionButton
var grid_chk: CheckButton
var flash_chk: CheckButton

# Tab 1: Touch & D-Pad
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
var drawer_chk: CheckButton
var hide_keys_chk: CheckButton
var hp_chk: CheckButton
var hover_chk: CheckButton
var window_reset_status_lbl: Label

# Tab 3: Gameplay & Audio
var sfx_opt: OptionButton
var repeat_opt: OptionButton
var stop_harvest_chk: CheckButton
var stop_npc_chk: CheckButton
var safe_tut_chk: CheckButton
var perma_chk: CheckButton
var vi_chk: CheckButton
var reset_tut_btn: Button
var dev_sandbox_btn: Button
var reset_all_btn: Button
var gameplay_status_lbl: Label
var _on_open_dev_sandbox: Callable = Callable()

# Tab 4: Mods & Saves
var open_save_mgr_btn: Button
var export_save_btn: Button
var import_save_btn: Button
var save_status_lbl: Label
var mod_import_btn: Button
var mod_paste_btn: Button
var mod_reload_btn: Button
var mod_status_lbl: Label
var mod_file_dialog: FileDialog

var close_btn: Button
var labels: Array[Label] = []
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
		"show_tile_grid": false,
		"combat_flash_vfx": true,
		"default_zoom_idx": 2,
		"repeat_speed": 1,
		"show_health_bars": true,
		"show_toolbar": true,
		"show_hover_tooltip": true,
		"default_permadeath": false,
		"vi_keys": false,
		"stop_explore_harvest": false,
		"stop_explore_npc": false,
		"sfx_volume": 2,
		"completed_tutorials": [],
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


func load_from_disk() -> void:
	var cfg := ConfigFile.new()
	if cfg.load(SETTINGS_PATH) == OK:
		for key in settings.keys():
			settings[key] = cfg.get_value("xianlu", key, settings[key])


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
		var half_frac := minf(0.32, 370.0 / maxf(1.0, vp.x))
		var center_x := 0.50
		panel.anchor_left = center_x - half_frac
		panel.anchor_right = center_x + half_frac
		panel.anchor_top = 0.06
		panel.anchor_bottom = 0.93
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


func build(_ui_layer: CanvasLayer, theme, zoom_steps: Array, on_changed: Callable) -> void:
	_theme_ref = theme
	_on_changed = on_changed
	_zoom_count = zoom_steps.size()
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	z_index = 95
	panel = theme.make_panel(14, true)
	panel.visible = false
	panel.anchor_left = 0.18
	panel.anchor_right = 0.82
	panel.anchor_top = 0.06
	panel.anchor_bottom = 0.93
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

	# 5 Category Tabs (HFlowContainer wraps cleanly on compact screens at 200% UI scale)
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

	_build_tab_display(tab_containers[0], theme, zoom_steps)
	_build_tab_touch_dpad(tab_containers[1], theme)
	_build_tab_windows_hud(tab_containers[2], theme)
	_build_tab_gameplay_audio(tab_containers[3], theme)
	_build_tab_mods_saves(tab_containers[4], theme)

	var sfoot := HBoxContainer.new()
	sfoot.alignment = BoxContainer.ALIGNMENT_END
	outer_v.add_child(sfoot)
	close_btn = theme.make_button("Done (Esc)", 15, true)
	close_btn.pressed.connect(func() -> void: panel.visible = false)
	sfoot.add_child(close_btn)
	theme.configure_touch_scroll(scroll_box)


func _build_tab_display(parent: VBoxContainer, theme, zoom_steps: Array) -> void:
	# Overall UI Scale (100% - 200%)
	var r_scale := _make_row(parent, theme, "Overall UI Scale:")
	var scale_box := VBoxContainer.new()
	scale_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scale_box.add_theme_constant_override("separation", 4)
	r_scale.add_child(scale_box)

	var s_top := HBoxContainer.new()
	s_top.add_theme_constant_override("separation", 6)
	scale_box.add_child(s_top)
	var btn_minus: Button = theme.make_button("-", 14, false)
	btn_minus.custom_minimum_size = Vector2(32, 30)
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

	var btn_plus: Button = theme.make_button("+", 14, false)
	btn_plus.custom_minimum_size = Vector2(32, 30)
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

	var r_font := _make_row(parent, theme, "UI Text Size:")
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

	var r_win := _make_row(parent, theme, "Window Mode:")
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

	var r_zoom := _make_row(parent, theme, "Default Map Zoom:")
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
	parent.add_child(grid_chk)

	flash_chk = CheckButton.new()
	flash_chk.text = "Show combat hit slash & screen-flash VFX"
	flash_chk.toggled.connect(func(on: bool) -> void:
		settings.combat_flash_vfx = on
		save_to_disk()
		_on_changed.call(false)
	)
	parent.add_child(flash_chk)


func _build_tab_touch_dpad(parent: VBoxContainer, theme) -> void:
	var r_thud := _make_row(parent, theme, "Touch HUD Mode:")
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

	# Separate Virtual D-Pad & Touch Action Button Size Slider (60% - 160%)
	var r_dpad := _make_row(parent, theme, "Virtual D-Pad Size:")
	var dbox := VBoxContainer.new()
	dbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	dbox.add_theme_constant_override("separation", 4)
	r_dpad.add_child(dbox)

	var dtop := HBoxContainer.new()
	dtop.add_theme_constant_override("separation", 6)
	dbox.add_child(dtop)
	var d_minus: Button = theme.make_button("-", 14, false)
	d_minus.custom_minimum_size = Vector2(32, 30)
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

	var d_plus: Button = theme.make_button("+", 14, false)
	d_plus.custom_minimum_size = Vector2(32, 30)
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

	# Context Action Pills Scale (70% - 140%, independent of D-Pad)
	var r_cp := _make_row(parent, theme, "Context Pills Size:")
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

	# D-Pad Opacity (35% - 100%)
	var r_dop := _make_row(parent, theme, "D-Pad Opacity:")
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

	var r_side := _make_row(parent, theme, "D-Pad Screen Side:")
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

	var r_tap := _make_row(parent, theme, "Map Tap Behavior:")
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

	var r_lp := _make_row(parent, theme, "Long-Press Delay:")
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
	parent.add_child(haptics_chk)


func _build_tab_windows_hud(parent: VBoxContainer, theme) -> void:
	var r_winpos := _make_row(parent, theme, "Window Layout:")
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
	parent.add_child(window_reset_status_lbl)

	remember_windows_chk = CheckButton.new()
	remember_windows_chk.text = "Remember dragged window positions across sessions"
	remember_windows_chk.toggled.connect(func(on: bool) -> void:
		settings.remember_window_positions = on
		save_to_disk()
	)
	parent.add_child(remember_windows_chk)

	# Scalable Technique Hotbar & Action Bar (70% - 160%, Desktop & Mobile)
	var r_hbscale := _make_row(parent, theme, "Technique Bar Scale:")
	var hbbox := VBoxContainer.new()
	hbbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hbbox.add_theme_constant_override("separation", 4)
	r_hbscale.add_child(hbbox)

	var hbtop := HBoxContainer.new()
	hbtop.add_theme_constant_override("separation", 6)
	hbbox.add_child(hbtop)
	var hb_minus: Button = theme.make_button("-", 14, false)
	hb_minus.custom_minimum_size = Vector2(32, 30)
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

	var hb_plus: Button = theme.make_button("+", 14, false)
	hb_plus.custom_minimum_size = Vector2(32, 30)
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

	var r_hudop := _make_row(parent, theme, "HUD Panel Opacity:")
	var hop_row := HBoxContainer.new()
	hop_row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hop_row.add_theme_constant_override("separation", 6)
	r_hudop.add_child(hop_row)
	hud_opacity_slider = HSlider.new()
	hud_opacity_slider.min_value = 60
	hud_opacity_slider.max_value = 100
	hud_opacity_slider.step = 5
	hud_opacity_slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hud_opacity_slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	hud_opacity_slider.value_changed.connect(func(v: float) -> void:
		if hud_opacity_val_lbl != null:
			hud_opacity_val_lbl.text = "%d%%" % int(round(v))
	)
	hud_opacity_slider.drag_ended.connect(func(_c: bool) -> void:
		settings.hud_opacity_pct = clampi(int(round(hud_opacity_slider.value)), 60, 100)
		save_to_disk()
		_on_changed.call(false)
	)
	hop_row.add_child(hud_opacity_slider)
	hud_opacity_val_lbl = theme.make_label(13)
	hud_opacity_val_lbl.custom_minimum_size = Vector2(54, 0)
	hop_row.add_child(hud_opacity_val_lbl)
	labels.append(hud_opacity_val_lbl)

	var r_log := _make_row(parent, theme, "Chronicle Log Size:")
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
	parent.add_child(minimap_chk)

	disable_overhead_roles_chk = CheckButton.new()
	disable_overhead_roles_chk.text = "Disable overhead NPC profession & role displays"
	disable_overhead_roles_chk.toggled.connect(func(on: bool) -> void:
		settings.disable_overhead_professions = on
		if npc_role_opt != null:
			npc_role_opt.disabled = on
		save_to_disk()
		_on_changed.call(false)
	)
	parent.add_child(disable_overhead_roles_chk)

	var r_role := _make_row(parent, theme, "NPC Profession Labels:")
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
	parent.add_child(bar_chk)

	drawer_chk = CheckButton.new()
	drawer_chk.text = "Collapse bottom-right action grid into expandable Menus drawer"
	drawer_chk.toggled.connect(func(on: bool) -> void:
		settings.toolbar_collapsed = 1 if on else 0
		save_to_disk()
		_on_changed.call(false)
	)
	parent.add_child(drawer_chk)

	hide_keys_chk = CheckButton.new()
	hide_keys_chk.text = "Hide keyboard shortcut labels like (i)/(F6)/(Esc) on buttons"
	hide_keys_chk.toggled.connect(func(on: bool) -> void:
		settings.hide_keybind_labels = 1 if on else 0
		save_to_disk()
		_on_changed.call(false)
	)
	parent.add_child(hide_keys_chk)

	hp_chk = CheckButton.new()
	hp_chk.text = "Show creature health bars on map"
	hp_chk.toggled.connect(func(on: bool) -> void:
		settings.show_health_bars = on
		save_to_disk()
		_on_changed.call(false)
	)
	parent.add_child(hp_chk)

	hover_chk = CheckButton.new()
	hover_chk.text = "Show tile hover summary in top HUD"
	hover_chk.toggled.connect(func(on: bool) -> void:
		settings.show_hover_tooltip = on
		save_to_disk()
		_on_changed.call(false)
	)
	parent.add_child(hover_chk)


func _build_tab_gameplay_audio(parent: VBoxContainer, theme) -> void:
	var r_sfx := _make_row(parent, theme, "SFX Volume:")
	sfx_opt = OptionButton.new()
	sfx_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sfx_opt.add_item("Muted", 0)
	sfx_opt.add_item("Quiet", 1)
	sfx_opt.add_item("Normal", 2)
	sfx_opt.add_item("Loud", 3)
	sfx_opt.item_selected.connect(func(i: int) -> void:
		settings.sfx_volume = i
		save_to_disk()
		_on_changed.call(false)
	)
	r_sfx.add_child(sfx_opt)

	var r_rep := _make_row(parent, theme, "Hold / Auto Speed:")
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
	parent.add_child(stop_harvest_chk)

	stop_npc_chk = CheckButton.new()
	stop_npc_chk.text = "Auto-Explore: Pause near neutral NPCs & wandering merchants"
	stop_npc_chk.toggled.connect(func(on: bool) -> void:
		settings.stop_explore_npc = on
		save_to_disk()
		_on_changed.call(false)
	)
	parent.add_child(stop_npc_chk)

	safe_tut_chk = CheckButton.new()
	safe_tut_chk.text = "Enable Safe Practice protection in Tutorial Academy by default"
	safe_tut_chk.toggled.connect(func(on: bool) -> void:
		settings.tutorial_safe_practice = on
		save_to_disk()
	)
	parent.add_child(safe_tut_chk)

	perma_chk = CheckButton.new()
	perma_chk.text = "Default new characters to Permadeath"
	perma_chk.toggled.connect(func(on: bool) -> void:
		settings.default_permadeath = on
		save_to_disk()
		_on_changed.call(false)
	)
	parent.add_child(perma_chk)

	vi_chk = CheckButton.new()
	vi_chk.text = "Enable Vi-keys movement (hjkl + yubn; 'j' opens Quests when off)"
	vi_chk.toggled.connect(func(on: bool) -> void:
		settings.vi_keys = on
		save_to_disk()
		_on_changed.call(false)
	)
	parent.add_child(vi_chk)

	var r_rst := _make_row(parent, theme, "Resets:")
	var rhbox := HFlowContainer.new()
	rhbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rhbox.add_theme_constant_override("h_separation", 8)
	rhbox.add_theme_constant_override("v_separation", 4)
	r_rst.add_child(rhbox)

	reset_tut_btn = theme.make_button("Reset Tutorial Badges", 13, false)
	reset_tut_btn.pressed.connect(func() -> void:
		settings.completed_tutorials = []
		save_to_disk()
		if gameplay_status_lbl != null:
			gameplay_status_lbl.text = "Cleared all [OK] Tutorial Academy completion badges."
	)
	rhbox.add_child(reset_tut_btn)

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
	gameplay_status_lbl.text = "Gameplay tuning & Tutorial progress tools."
	parent.add_child(gameplay_status_lbl)


func _build_tab_mods_saves(parent: VBoxContainer, theme) -> void:
	var r_backup := _make_row(parent, theme, "Save Slots & Backup:")
	var bhbox := HFlowContainer.new()
	bhbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	bhbox.add_theme_constant_override("h_separation", 8)
	bhbox.add_theme_constant_override("v_separation", 4)
	r_backup.add_child(bhbox)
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
	parent.add_child(save_status_lbl)

	var r_mods := _make_row(parent, theme, "External Mods (.toml):")
	var mhbox := HFlowContainer.new()
	mhbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	mhbox.add_theme_constant_override("h_separation", 8)
	mhbox.add_theme_constant_override("v_separation", 4)
	r_mods.add_child(mhbox)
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
	)
	mhbox.add_child(mod_paste_btn)
	mod_reload_btn = theme.make_button("Reload Mods", 13, false)
	mod_reload_btn.pressed.connect(func() -> void:
		if _on_reload_mods.is_valid() and mod_status_lbl != null:
			mod_status_lbl.text = str(_on_reload_mods.call())
	)
	mhbox.add_child(mod_reload_btn)

	mod_status_lbl = theme.make_label(12)
	mod_status_lbl.text = "Place <mod_id>/mod.toml + content .toml under user://mods (or Android/data/com.nubyll.xianlu/files/mods)."
	mod_status_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	parent.add_child(mod_status_lbl)

	mod_file_dialog = FileDialog.new()
	mod_file_dialog.file_mode = FileDialog.FILE_MODE_OPEN_FILE
	mod_file_dialog.access = FileDialog.ACCESS_FILESYSTEM
	mod_file_dialog.filters = PackedStringArray(["*.toml ; Xianlu TOML Mod"])
	mod_file_dialog.file_selected.connect(func(p: String) -> void:
		if _on_import_mod_file.is_valid() and mod_status_lbl != null:
			mod_status_lbl.text = str(_on_import_mod_file.call(p))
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
	var lbl: Label = theme.make_label(14)
	lbl.custom_minimum_size = Vector2(155, 0)
	lbl.text = caption
	row.add_child(lbl)
	labels.append(lbl)
	return row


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
	if flash_chk != null:
		flash_chk.set_pressed_no_signal(bool(settings.get("combat_flash_vfx", true)))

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

	if remember_windows_chk != null:
		remember_windows_chk.set_pressed_no_signal(bool(settings.get("remember_window_positions", true)))
	var hb_pct := clampi(int(settings.get("hotbar_scale_pct", 100)), 70, 160)
	if hotbar_scale_slider != null:
		hotbar_scale_slider.set_value_no_signal(hb_pct)
	if hotbar_scale_val_lbl != null:
		hotbar_scale_val_lbl.text = "%d%%" % hb_pct
	var hud_op := clampi(int(settings.get("hud_opacity_pct", 92)), 60, 100)
	if hud_opacity_slider != null:
		hud_opacity_slider.set_value_no_signal(hud_op)
	if hud_opacity_val_lbl != null:
		hud_opacity_val_lbl.text = "%d%%" % hud_op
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
	if drawer_chk != null:
		drawer_chk.set_pressed_no_signal(effective_toolbar_collapsed())
	if hide_keys_chk != null:
		hide_keys_chk.set_pressed_no_signal(effective_hide_keybinds())
	if hp_chk != null:
		hp_chk.set_pressed_no_signal(bool(settings.get("show_health_bars", true)))
	if hover_chk != null:
		hover_chk.set_pressed_no_signal(bool(settings.get("show_hover_tooltip", true)))

	if sfx_opt != null:
		sfx_opt.selected = clampi(int(settings.get("sfx_volume", 2)), 0, 3)
	if repeat_opt != null:
		repeat_opt.selected = clampi(int(settings.get("repeat_speed", 1)), 0, REPEAT_INTERVALS.size() - 1)
	if stop_harvest_chk != null:
		stop_harvest_chk.set_pressed_no_signal(bool(settings.get("stop_explore_harvest", false)))
	if stop_npc_chk != null:
		stop_npc_chk.set_pressed_no_signal(bool(settings.get("stop_explore_npc", false)))
	if safe_tut_chk != null:
		safe_tut_chk.set_pressed_no_signal(bool(settings.get("tutorial_safe_practice", true)))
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
	for chk in [
		grid_chk, flash_chk, haptics_chk, remember_windows_chk, minimap_chk,
		bar_chk, drawer_chk, hide_keys_chk, hp_chk, hover_chk,
		stop_harvest_chk, stop_npc_chk, safe_tut_chk, perma_chk, vi_chk,
	]:
		if chk != null:
			chk.add_theme_color_override("font_color", text_col)
	for dl in [window_reset_status_lbl, gameplay_status_lbl, save_status_lbl, mod_status_lbl]:
		if dl != null:
			dl.add_theme_color_override("font_color", dim_col)
	if header_close_btn != null:
		theme.restyle_button(header_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 13)
	for pb in ui_scale_preset_btns:
		theme.restyle_button(pb, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
	for db in dpad_scale_preset_btns:
		theme.restyle_button(db, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
	for hb in hotbar_scale_preset_btns:
		theme.restyle_button(hb, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
	for btn in [export_save_btn, import_save_btn, mod_paste_btn, mod_reload_btn, reset_tut_btn, reset_all_btn]:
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
