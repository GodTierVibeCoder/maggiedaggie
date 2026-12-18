extends Control
## Persistent Settings dialog (UI Scale 100%-200%, Touch HUD, Hide Keybinds, Collapsible Drawer, Android Mods, Save Backup).

const SETTINGS_PATH := "user://settings.cfg"
const REPEAT_INTERVALS := [0.11, 0.075, 0.045]
const AUTO_STEP_INTERVALS := [0.055, 0.030, 0.015]
const UI_SCALE_PRESETS := [100, 125, 150, 175, 200]

var settings := {
	"window_mode": 0,
	"font_scale": 1,
	"ui_scale_pct": 0,  # 0 = Auto (155 on Android/iOS, 100 on Desktop)
	"touch_hud_mode": 0,  # 0 = Auto (Mobile), 1 = Always On, 2 = Off
	"touch_tap_mode": -1,  # -1 = Auto (2-Tap when Touch HUD active), 0..3 explicit
	"hide_keybind_labels": -1,  # -1 = Auto (On when Touch HUD active), 0 = Off, 1 = On
	"toolbar_collapsed": -1,  # -1 = Auto (Collapsed when Touch HUD active), 0 = Expanded, 1 = Collapsed
	"default_zoom_idx": 2,
	"repeat_speed": 1,
	"show_health_bars": true,
	"show_toolbar": true,
	"show_hover_tooltip": true,
	"default_permadeath": false,
	"vi_keys": false,
	"sfx_volume": 2,
	"completed_tutorials": [],
	"tutorial_safe_practice": true,
}

var force_touch_hud := false
var override_ui_scale_pct := 0

var panel: PanelContainer
var title_lbl: Label
var header_close_btn: Button
var scroll_box: ScrollContainer
var win_opt: OptionButton
var font_opt: OptionButton
var ui_scale_slider: HSlider
var ui_scale_val_lbl: Label
var ui_scale_preset_btns: Array[Button] = []
var touch_hud_opt: OptionButton
var tap_mode_opt: OptionButton
var hide_keys_chk: CheckButton
var drawer_chk: CheckButton
var zoom_opt: OptionButton
var repeat_opt: OptionButton
var sfx_opt: OptionButton
var hp_chk: CheckButton
var bar_chk: CheckButton
var hover_chk: CheckButton
var perma_chk: CheckButton
var vi_chk: CheckButton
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
var _pending_mod_file_cb: Callable
var _drag_offset := Vector2.ZERO
var _dragging := false

var _on_changed: Callable
var _on_export_save: Callable
var _on_import_save: Callable
var _on_import_mod_file: Callable
var _on_paste_mod: Callable
var _on_reload_mods: Callable
var _zoom_count := 5
var _theme_ref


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
	return REPEAT_INTERVALS[clampi(int(settings.repeat_speed), 0, REPEAT_INTERVALS.size() - 1)]


func auto_step_interval() -> float:
	return AUTO_STEP_INTERVALS[clampi(int(settings.repeat_speed), 0, AUTO_STEP_INTERVALS.size() - 1)]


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
		var half_frac := minf(0.36, 360.0 / maxf(1.0, vp.x))
		panel.anchor_left = 0.5 - half_frac
		panel.anchor_right = 0.5 + half_frac
		panel.anchor_top = 0.06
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


func build(_ui_layer: CanvasLayer, theme, zoom_steps: Array, on_changed: Callable) -> void:
	_theme_ref = theme
	_on_changed = on_changed
	_zoom_count = zoom_steps.size()
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	panel = theme.make_panel(14, true)
	panel.visible = false
	panel.anchor_left = 0.14
	panel.anchor_right = 0.86
	panel.anchor_top = 0.05
	panel.anchor_bottom = 0.95
	add_child(panel)

	var outer_v := VBoxContainer.new()
	outer_v.size_flags_vertical = Control.SIZE_EXPAND_FILL
	outer_v.add_theme_constant_override("separation", 8)
	panel.add_child(outer_v)

	# Pinned header so Done/Close is ALWAYS reachable at 200% UI scale & window is draggable
	var hdr := HBoxContainer.new()
	hdr.add_theme_constant_override("separation", 8)
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.mouse_default_cursor_shape = Control.CURSOR_MOVE
	hdr.gui_input.connect(func(ev: InputEvent) -> void:
		if ev is InputEventMouseButton and ev.button_index == MOUSE_BUTTON_LEFT:
			_dragging = ev.pressed
			get_viewport().set_input_as_handled()
		elif ev is InputEventMouseMotion and _dragging:
			_drag_offset += ev.relative
			_apply_drag_offset(get_viewport_rect().size)
			get_viewport().set_input_as_handled()
		elif ev is InputEventScreenTouch and ev.index == 0:
			_dragging = ev.pressed
			get_viewport().set_input_as_handled()
		elif ev is InputEventScreenDrag and _dragging and ev.index == 0:
			_drag_offset += ev.relative
			_apply_drag_offset(get_viewport_rect().size)
			get_viewport().set_input_as_handled()
	)
	outer_v.add_child(hdr)
	title_lbl = theme.make_label(20)
	title_lbl.text = "⠿ Settings (Saved Automatically)"
	title_lbl.mouse_filter = Control.MOUSE_FILTER_PASS
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hdr.add_child(title_lbl)
	header_close_btn = theme.make_button("✕", 14, true)
	header_close_btn.custom_minimum_size = Vector2(36, 32)
	header_close_btn.pressed.connect(func() -> void: panel.visible = false)
	hdr.add_child(header_close_btn)

	scroll_box = ScrollContainer.new()
	scroll_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll_box.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll_box.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	outer_v.add_child(scroll_box)

	var svbox := VBoxContainer.new()
	svbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	svbox.add_theme_constant_override("separation", 8)
	scroll_box.add_child(svbox)

	# Overall UI Scale (100% - 200%)
	var r_scale := _make_row(svbox, theme, "Overall UI Scale:")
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
	ui_scale_val_lbl.custom_minimum_size = Vector2(54, 0)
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

	# Touch HUD & Controls
	var r_thud := _make_row(svbox, theme, "Touch HUD & D-Pad:")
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

	var r_tap := _make_row(svbox, theme, "Map Tap Behavior:")
	tap_mode_opt = OptionButton.new()
	tap_mode_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tap_mode_opt.add_item("Safe 2-Tap Confirm (>1 tile)", 0)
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

	hide_keys_chk = CheckButton.new()
	hide_keys_chk.text = "Hide keyboard shortcut labels like (i)/(F6)/(Esc) on buttons"
	hide_keys_chk.toggled.connect(func(on: bool) -> void:
		settings.hide_keybind_labels = 1 if on else 0
		save_to_disk()
		_on_changed.call(false)
	)
	svbox.add_child(hide_keys_chk)

	drawer_chk = CheckButton.new()
	drawer_chk.text = "Collapse bottom-right action grid into expandable Menus drawer"
	drawer_chk.toggled.connect(func(on: bool) -> void:
		settings.toolbar_collapsed = 1 if on else 0
		save_to_disk()
		_on_changed.call(false)
	)
	svbox.add_child(drawer_chk)

	var r_win := _make_row(svbox, theme, "Window Mode:")
	win_opt = OptionButton.new()
	win_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	win_opt.add_item("Windowed", 0)
	win_opt.add_item("Maximized", 1)
	win_opt.add_item("Fullscreen", 2)
	win_opt.item_selected.connect(func(i: int) -> void:
		settings.window_mode = i
		save_to_disk()
		_on_changed.call(false)
	)
	r_win.add_child(win_opt)

	var r_font := _make_row(svbox, theme, "UI Text Size:")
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

	var r_zoom := _make_row(svbox, theme, "Default Map Zoom:")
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

	var r_rep := _make_row(svbox, theme, "Hold Repeat Speed:")
	repeat_opt = OptionButton.new()
	repeat_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	repeat_opt.add_item("Slow", 0)
	repeat_opt.add_item("Normal", 1)
	repeat_opt.add_item("Fast", 2)
	repeat_opt.item_selected.connect(func(i: int) -> void:
		settings.repeat_speed = i
		save_to_disk()
		_on_changed.call(false)
	)
	r_rep.add_child(repeat_opt)

	var r_sfx := _make_row(svbox, theme, "SFX Volume:")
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

	hp_chk = CheckButton.new()
	hp_chk.text = "Show creature health bars on map"
	hp_chk.toggled.connect(func(on: bool) -> void:
		settings.show_health_bars = on
		save_to_disk()
		_on_changed.call(false)
	)
	svbox.add_child(hp_chk)

	bar_chk = CheckButton.new()
	bar_chk.text = "Show Quick-Action Drawer / Toolbar"
	bar_chk.toggled.connect(func(on: bool) -> void:
		settings.show_toolbar = on
		save_to_disk()
		_on_changed.call(false)
	)
	svbox.add_child(bar_chk)

	hover_chk = CheckButton.new()
	hover_chk.text = "Show tile hover summary in top HUD"
	hover_chk.toggled.connect(func(on: bool) -> void:
		settings.show_hover_tooltip = on
		save_to_disk()
		_on_changed.call(false)
	)
	svbox.add_child(hover_chk)

	perma_chk = CheckButton.new()
	perma_chk.text = "Default new characters to Permadeath"
	perma_chk.toggled.connect(func(on: bool) -> void:
		settings.default_permadeath = on
		save_to_disk()
		_on_changed.call(false)
	)
	svbox.add_child(perma_chk)

	vi_chk = CheckButton.new()
	vi_chk.text = "Enable Vi-keys movement (hjkl + yubn; 'j' opens Quests when off)"
	vi_chk.toggled.connect(func(on: bool) -> void:
		settings.vi_keys = on
		save_to_disk()
		_on_changed.call(false)
	)
	svbox.add_child(vi_chk)

	var r_backup := _make_row(svbox, theme, "Save Backup:")
	var bhbox := HFlowContainer.new()
	bhbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	bhbox.add_theme_constant_override("h_separation", 8)
	bhbox.add_theme_constant_override("v_separation", 4)
	r_backup.add_child(bhbox)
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
	save_status_lbl.text = "Saves use user:// on Android/macOS (or saves/ on portable PC); export JSON anytime to back up."
	save_status_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	svbox.add_child(save_status_lbl)

	# External .toml Mod Importer (Android user://mods & Desktop)
	var r_mods := _make_row(svbox, theme, "External Mods (.toml):")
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
	svbox.add_child(mod_status_lbl)

	mod_file_dialog = FileDialog.new()
	mod_file_dialog.file_mode = FileDialog.FILE_MODE_OPEN_FILE
	mod_file_dialog.access = FileDialog.ACCESS_FILESYSTEM
	mod_file_dialog.filters = PackedStringArray(["*.toml ; Xianlu TOML Mod"])
	mod_file_dialog.file_selected.connect(func(p: String) -> void:
		if _on_import_mod_file.is_valid() and mod_status_lbl != null:
			mod_status_lbl.text = str(_on_import_mod_file.call(p))
	)
	add_child(mod_file_dialog)

	var sfoot := HBoxContainer.new()
	sfoot.alignment = BoxContainer.ALIGNMENT_END
	outer_v.add_child(sfoot)
	close_btn = theme.make_button("Done (Esc)", 15, true)
	close_btn.pressed.connect(func() -> void: panel.visible = false)
	sfoot.add_child(close_btn)


func set_save_callbacks(on_export: Callable, on_import: Callable) -> void:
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
	lbl.custom_minimum_size = Vector2(150, 0)
	lbl.text = caption
	row.add_child(lbl)
	labels.append(lbl)
	return row


func sync_controls() -> void:
	if win_opt == null:
		return
	win_opt.selected = clampi(int(settings.window_mode), 0, 2)
	font_opt.selected = clampi(int(settings.font_scale), 0, 3)
	var eff_scale := effective_ui_scale_pct()
	if ui_scale_slider != null:
		ui_scale_slider.set_value_no_signal(eff_scale)
	if ui_scale_val_lbl != null:
		var is_auto := int(settings.get("ui_scale_pct", 0)) <= 0 and override_ui_scale_pct <= 0
		ui_scale_val_lbl.text = "%d%%%s" % [eff_scale, " (Auto)" if is_auto else ""]
	if touch_hud_opt != null:
		touch_hud_opt.selected = clampi(int(settings.get("touch_hud_mode", 0)), 0, 2)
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
	if hide_keys_chk != null:
		hide_keys_chk.set_pressed_no_signal(effective_hide_keybinds())
	if drawer_chk != null:
		drawer_chk.set_pressed_no_signal(effective_toolbar_collapsed())
	zoom_opt.selected = clampi(int(settings.default_zoom_idx), 0, maxi(0, _zoom_count - 1))
	repeat_opt.selected = clampi(int(settings.repeat_speed), 0, REPEAT_INTERVALS.size() - 1)
	sfx_opt.selected = clampi(int(settings.sfx_volume), 0, 3)
	hp_chk.set_pressed_no_signal(bool(settings.show_health_bars))
	bar_chk.set_pressed_no_signal(bool(settings.show_toolbar))
	hover_chk.set_pressed_no_signal(bool(settings.show_hover_tooltip))
	perma_chk.set_pressed_no_signal(bool(settings.default_permadeath))
	if vi_chk != null:
		vi_chk.set_pressed_no_signal(bool(settings.vi_keys))


func retheme(theme, bg_col: Color, panel_col: Color, hi_col: Color, text_col: Color, dim_col: Color) -> void:
	var solid_bg := bg_col
	solid_bg.a = 0.97
	theme.set_panel_bg(panel, solid_bg, hi_col)
	title_lbl.add_theme_color_override("font_color", hi_col)
	for l in labels:
		l.add_theme_color_override("font_color", text_col)
	for chk in [hp_chk, bar_chk, hover_chk, perma_chk, vi_chk, hide_keys_chk, drawer_chk]:
		if chk != null:
			chk.add_theme_color_override("font_color", text_col)
	if save_status_lbl != null:
		save_status_lbl.add_theme_color_override("font_color", dim_col)
	if mod_status_lbl != null:
		mod_status_lbl.add_theme_color_override("font_color", dim_col)
	if header_close_btn != null:
		theme.restyle_button(header_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 13)
	for pb in ui_scale_preset_btns:
		theme.restyle_button(pb, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
	for btn in [export_save_btn, import_save_btn, mod_paste_btn, mod_reload_btn]:
		if btn != null:
			theme.restyle_button(btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 13)
	if mod_import_btn != null:
		theme.restyle_button(mod_import_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 13)
	if close_btn != null:
		var close_lbl: String = theme.strip_keybind("Done (Esc)")
		close_btn.text = close_lbl
		theme.restyle_button(close_btn, bg_col, panel_col, hi_col, text_col, dim_col, true)

