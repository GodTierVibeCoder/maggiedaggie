extends Control
class_name StudioHubUI
## Consolidated Split-Pane Studio Hub (v0.5.20):
## Powers Quests (J), Sect/Wars/Architect (F6), Jianghu (L), World/Empire/Heaven (E), & System (Esc).

signal action_performed(res: Dictionary)
signal godot_action_requested(act: String)
signal jianghu_tab_requested(tab_id: String)
signal closed()

var ui_theme
var sim: XianluSim
var panel: Panel
var title_lbl: Label
var tab_row: HFlowContainer
var feedback_lbl: Label
var lines_scroll: ScrollContainer
var lines_vbox: VBoxContainer
var actions_vbox: VBoxContainer

var active_hub: String = "jianghu"
var active_tab: String = "tianji"
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1.0, -1.0)


func setup(p_theme, p_sim: XianluSim) -> void:
	ui_theme = p_theme
	sim = p_sim
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)
	z_index = 40
	visible = false
	_build_ui()


func _build_ui() -> void:
	panel = ui_theme.make_fixed_panel(10, true)
	panel.mouse_filter = Control.MOUSE_FILTER_STOP
	panel.clip_contents = true
	add_child(panel)

	var root := VBoxContainer.new()
	root.anchor_left = 0.0
	root.anchor_top = 0.0
	root.anchor_right = 1.0
	root.anchor_bottom = 1.0
	root.offset_left = 10.0
	root.offset_top = 10.0
	root.offset_right = -10.0
	root.offset_bottom = -10.0
	root.add_theme_constant_override("separation", 6)
	panel.add_child(root)

	var hdr := HBoxContainer.new()
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.gui_input.connect(_on_hdr_input)
	root.add_child(hdr)

	title_lbl = ui_theme.make_label(14)
	title_lbl.text = ui_theme.with_drag_grip("Studio Hub")
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	title_lbl.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	hdr.add_child(title_lbl)

	var close_btn: Button = ui_theme.make_button("✕ Close", 11, false, "lacquer")
	close_btn.focus_mode = Control.FOCUS_NONE
	close_btn.pressed.connect(close_panel)
	hdr.add_child(close_btn)

	tab_row = HFlowContainer.new()
	tab_row.add_theme_constant_override("h_separation", 4)
	tab_row.add_theme_constant_override("v_separation", 3)
	root.add_child(tab_row)

	feedback_lbl = ui_theme.make_label(10)
	feedback_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	feedback_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8"))
	root.add_child(feedback_lbl)

	var split := HBoxContainer.new()
	split.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_theme_constant_override("separation", 8)
	root.add_child(split)

	var left_pan: PanelContainer = ui_theme.make_card("lacquer", 8, 8)
	left_pan.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_pan.size_flags_vertical = Control.SIZE_EXPAND_FILL
	left_pan.size_flags_stretch_ratio = 1.65
	left_pan.clip_contents = true
	split.add_child(left_pan)
	lines_scroll = ScrollContainer.new()
	lines_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	lines_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(lines_scroll)
	left_pan.add_child(lines_scroll)
	lines_vbox = VBoxContainer.new()
	lines_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	lines_vbox.add_theme_constant_override("separation", 2)
	lines_scroll.add_child(lines_vbox)

	var right_pan: PanelContainer = ui_theme.make_card("lacquer", 8, 8)
	right_pan.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_pan.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_pan.size_flags_stretch_ratio = 0.85
	split.add_child(right_pan)
	var act_scr := ScrollContainer.new()
	act_scr.size_flags_vertical = Control.SIZE_EXPAND_FILL
	act_scr.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(act_scr)
	right_pan.add_child(act_scr)
	actions_vbox = VBoxContainer.new()
	actions_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	actions_vbox.add_theme_constant_override("separation", 4)
	act_scr.add_child(actions_vbox)

	apply_layout()


func open_hub(hub_id: String, tab_id: String = "") -> void:
	if hub_id == "jianghu":
		close_panel()
		jianghu_tab_requested.emit(tab_id if tab_id != "" else "tianji")
		return
	if visible and active_hub == hub_id and (tab_id == "" or active_tab == tab_id):
		close_panel()
		return
	active_hub = hub_id
	active_tab = tab_id
	feedback_lbl.text = ""
	visible = true
	panel.move_to_front()
	apply_layout()
	refresh()


func close_panel() -> void:
	visible = false
	closed.emit()


func apply_layout() -> void:
	if panel == null:
		return
	var vp := get_viewport().get_visible_rect().size
	var is_cmp := vp.x <= 860.0 or vp.y <= 440.0
	var w: float = clampf(vp.x - (16.0 if is_cmp else 120.0), 480.0, 1080.0)
	var h: float = clampf(vp.y - (16.0 if is_cmp else 110.0), 300.0, 610.0)
	panel.custom_minimum_size = Vector2(w, h)
	panel.size = Vector2(w, h)
	if _custom_pos.x < 0.0:
		panel.position = Vector2(maxf(4.0, (vp.x - w) * 0.5), maxf(4.0, (vp.y - h) * 0.5))
	else:
		panel.position = Vector2(clampf(_custom_pos.x, 2.0, maxf(2.0, vp.x - w)), clampf(_custom_pos.y, 2.0, maxf(2.0, vp.y - h)))


var _last_raw_key := ""


func refresh() -> void:
	if sim == null or not visible:
		return
	var raw: String = sim.hub_studio_json(active_hub, active_tab)
	var rk := "%s|%s|%s" % [active_hub, active_tab, raw]
	if rk == _last_raw_key:
		return
	var parsed: Variant = JSON.parse_string(raw)
	if not (parsed is Dictionary) or not bool(parsed.get("ok", false)):
		return
	_last_raw_key = rk
	active_tab = str(parsed.get("active_tab", active_tab))
	title_lbl.text = ui_theme.with_drag_grip(str(parsed.get("title", "Studio Hub")))

	var bg_c: Color = ui_theme.role("ui_background")
	var pan_c: Color = ui_theme.role("ui_panel")
	var hi_c: Color = ui_theme.role("ui_highlight")
	var txt_c: Color = ui_theme.role("ui_text")
	var dim_c: Color = ui_theme.role("ui_text_dim")

	for c in tab_row.get_children():
		tab_row.remove_child(c)
		c.queue_free()
	for t in parsed.get("tabs", []):
		var tid := str(t.get("id", ""))
		var tb: Button = ui_theme.make_button(str(t.get("label", "")), 11, tid == active_tab, "lacquer")
		tb.focus_mode = Control.FOCUS_NONE
		tb.pressed.connect(func() -> void:
			active_tab = tid
			lines_scroll.scroll_vertical = 0
			refresh()
		)
		tab_row.add_child(tb)

	var lines: Array = parsed.get("lines", [])
	ui_theme.ensure_label_pool(lines_vbox, lines.size(), 12)
	for i in lines.size():
		var l: Dictionary = lines[i]
		var lbl := lines_vbox.get_child(i) as Label
		lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		lbl.text = str(l.get("text", ""))
		lbl.add_theme_color_override("font_color", ui_theme.slot_color(int(l.get("slot", 31))))

	for c in actions_vbox.get_children():
		actions_vbox.remove_child(c)
		c.queue_free()
	var ah: Label = ui_theme.make_label(10)
	ah.text = "ACTIONS"
	ah.add_theme_color_override("font_color", Color.html("#e6c36a"))
	actions_vbox.add_child(ah)
	for a in parsed.get("actions", []):
		var cmd := str(a.get("cmd", ""))
		var b: Button = ui_theme.make_button(str(a.get("label", "")), 11, false, "lacquer")
		b.focus_mode = Control.FOCUS_NONE
		b.custom_minimum_size = Vector2(0, 32)
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		b.pressed.connect(func() -> void: _run_action(cmd))
		actions_vbox.add_child(b)
	var _unused := [bg_c, pan_c, hi_c, txt_c, dim_c]


func _run_action(cmd: String) -> void:
	if sim == null:
		return
	var raw: String = sim.hub_studio_action(active_hub, active_tab, cmd)
	var parsed: Variant = JSON.parse_string(raw)
	if parsed is Dictionary:
		var msg := str(parsed.get("message", ""))
		var ok := bool(parsed.get("ok", false))
		if msg != "":
			feedback_lbl.text = msg
			feedback_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8") if ok else Color.html("#ff9e96"))
		action_performed.emit(parsed)
		if cmd == "open_sect_politics":
			visible = false
			godot_action_requested.emit("sect_hub")
			return
		if cmd == "open_architect":
			visible = false
			godot_action_requested.emit("architect")
			return
		if cmd == "war_refresh":
			visible = false
			godot_action_requested.emit("wars_hub")
			return
		if cmd in ["open_court_menu", "open_heaven_panel"]:
			visible = false
			godot_action_requested.emit("heaven_hub")
			return
		var gact: Variant = parsed.get("godot_action", null)
		if gact is String and gact != "":
			visible = false
			godot_action_requested.emit(gact)
			return
		if cmd in ["open_sect_politics", "open_sect_menu", "open_sect_merit", "open_architect", "open_succession", "open_court_menu", "open_heaven_panel", "war_refresh"] or cmd.begins_with("trigger:"):
			visible = false
			closed.emit()
			return
	refresh()


func _on_hdr_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		if event.pressed:
			_dragging = true
			_drag_offset = event.global_position - panel.global_position
			panel.move_to_front()
		else:
			_dragging = false
	elif event is InputEventMouseMotion and _dragging:
		_custom_pos = event.global_position - _drag_offset
		apply_layout()
