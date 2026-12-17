extends Control
## Persistent Settings dialog (window mode, font scale, default zoom, repeat speed, SFX volume).

const SETTINGS_PATH := "user://settings.cfg"
const REPEAT_INTERVALS := [0.11, 0.075, 0.045]
const AUTO_STEP_INTERVALS := [0.055, 0.030, 0.015]

var settings := {
	"window_mode": 0,
	"font_scale": 1,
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

var panel: PanelContainer
var title_lbl: Label
var win_opt: OptionButton
var font_opt: OptionButton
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
var close_btn: Button
var labels: Array[Label] = []

var _on_changed: Callable
var _on_export_save: Callable
var _on_import_save: Callable
var _zoom_count := 5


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


func build(_ui_layer: CanvasLayer, theme, zoom_steps: Array, on_changed: Callable) -> void:
	_on_changed = on_changed
	_zoom_count = zoom_steps.size()
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	panel = theme.make_panel(18)
	panel.visible = false
	panel.anchor_left = 0.24
	panel.anchor_right = 0.76
	panel.anchor_top = 0.14
	add_child(panel)

	var svbox := VBoxContainer.new()
	svbox.add_theme_constant_override("separation", 10)
	panel.add_child(svbox)

	title_lbl = theme.make_label(22)
	title_lbl.text = "Settings (Saved Automatically)"
	svbox.add_child(title_lbl)

	var r_win := _make_row(svbox, theme, "Window Mode:")
	win_opt = OptionButton.new()
	win_opt.custom_minimum_size = Vector2(200, 0)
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
	font_opt.custom_minimum_size = Vector2(200, 0)
	font_opt.add_item("Compact (90%)", 0)
	font_opt.add_item("Standard (100%)", 1)
	font_opt.add_item("Large (115%)", 2)
	font_opt.item_selected.connect(func(i: int) -> void:
		settings.font_scale = i
		save_to_disk()
		_on_changed.call(false)
	)
	r_font.add_child(font_opt)

	var r_zoom := _make_row(svbox, theme, "Default Map Zoom:")
	zoom_opt = OptionButton.new()
	zoom_opt.custom_minimum_size = Vector2(200, 0)
	for idx in zoom_steps.size():
		zoom_opt.add_item("%sx" % str(zoom_steps[idx]), idx)
	zoom_opt.item_selected.connect(func(i: int) -> void:
		settings.default_zoom_idx = i
		save_to_disk()
		_on_changed.call(true)
	)
	r_zoom.add_child(zoom_opt)

	var r_rep := _make_row(svbox, theme, "Key Hold Speed:")
	repeat_opt = OptionButton.new()
	repeat_opt.custom_minimum_size = Vector2(200, 0)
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
	sfx_opt.custom_minimum_size = Vector2(200, 0)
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
	bar_chk.text = "Show top Quick-Action Toolbar"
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
	var bhbox := HBoxContainer.new()
	bhbox.add_theme_constant_override("separation", 8)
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
	save_status_lbl.text = "Saves use user:// (IndexedDB in Browser); export JSON anytime to back up."
	save_status_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	svbox.add_child(save_status_lbl)

	var sfoot := HBoxContainer.new()
	sfoot.alignment = BoxContainer.ALIGNMENT_END
	svbox.add_child(sfoot)
	close_btn = theme.make_button("Done (Esc)", 15, true)
	close_btn.pressed.connect(func() -> void: panel.visible = false)
	sfoot.add_child(close_btn)


func set_save_callbacks(on_export: Callable, on_import: Callable) -> void:
	_on_export_save = on_export
	_on_import_save = on_import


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
	row.add_theme_constant_override("separation", 12)
	parent.add_child(row)
	var lbl: Label = theme.make_label(14)
	lbl.custom_minimum_size = Vector2(180, 0)
	lbl.text = caption
	row.add_child(lbl)
	labels.append(lbl)
	return row


func sync_controls() -> void:
	if win_opt == null:
		return
	win_opt.selected = clampi(int(settings.window_mode), 0, 2)
	font_opt.selected = clampi(int(settings.font_scale), 0, 2)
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
	for chk in [hp_chk, bar_chk, hover_chk, perma_chk, vi_chk]:
		if chk != null:
			chk.add_theme_color_override("font_color", text_col)
	if save_status_lbl != null:
		save_status_lbl.add_theme_color_override("font_color", dim_col)
	if export_save_btn != null:
		theme.restyle_button(export_save_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 13)
	if import_save_btn != null:
		theme.restyle_button(import_save_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 13)
	theme.restyle_button(close_btn, bg_col, panel_col, hi_col, text_col, dim_col, true)
