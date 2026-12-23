extends Control
## Fog-gated local NPC & POI Directory (`Backspace` / `🔍 Find`), Town Gate Signpost indicator,
## live search, category tabs, and 1-click dynamic Auto-Walk / Talk / Trade pursuit.

signal closed
signal pursuit_started(message: String)

var _theme
var sim: XianluSim
var panel: PanelContainer
var drag_hdr: HBoxContainer
var title_lbl: Label
var status_lbl: Label
var close_btn: Button
var search_edit: LineEdit
var clear_btn: Button
var tab_btns: Array[Button] = []
var list_scroll: ScrollContainer
var list_vbox: VBoxContainer
var footer_lbl: Label

var active_cat := "all"
var _entries: Array = []
var _revealed := false
var _last_raw_key := ""
var _divine_sense := 0
var _zone_name := ""
var _drag_offset := Vector2.ZERO
var _dragging := false
var _drag_start := Vector2.ZERO
var _drag_orig := Vector2.ZERO

const CAT_DEFS := [
	["all", "All"],
	["people", "People & Shops"],
	["quests", "Quests & Trials"],
	["stations", "Stations & Shrines"],
	["stairs", "Stairs & Nodes"],
]


func setup(theme, p_sim: XianluSim) -> void:
	_theme = theme
	sim = p_sim
	visible = false
	z_index = 40
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE

	panel = _theme.make_panel(10, true)
	panel.clip_contents = true
	panel.mouse_filter = Control.MOUSE_FILTER_STOP
	add_child(panel)

	var vb := VBoxContainer.new()
	vb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	vb.size_flags_vertical = Control.SIZE_EXPAND_FILL
	vb.add_theme_constant_override("separation", 5)
	panel.add_child(vb)

	# Draggable header bar
	drag_hdr = HBoxContainer.new()
	drag_hdr.add_theme_constant_override("separation", 6)
	drag_hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	drag_hdr.gui_input.connect(_on_drag_input)
	vb.add_child(drag_hdr)

	title_lbl = _theme.make_label(14)
	title_lbl.text = _theme.with_drag_grip("Points of Interest & Auto-Walk")
	title_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	title_lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_lbl.mouse_filter = Control.MOUSE_FILTER_PASS
	drag_hdr.add_child(title_lbl)

	close_btn = _theme.make_button("✕ Close", 11, false)
	close_btn.focus_mode = Control.FOCUS_NONE
	close_btn.pressed.connect(close_panel)
	drag_hdr.add_child(close_btn)

	# Discovery status pill line
	status_lbl = _theme.make_label(11)
	status_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	vb.add_child(status_lbl)

	# Search bar
	var srow := HBoxContainer.new()
	srow.add_theme_constant_override("separation", 5)
	vb.add_child(srow)

	search_edit = LineEdit.new()
	search_edit.placeholder_text = "Filter NPCs, shops, stations, stairs, nodes..."
	search_edit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	search_edit.clear_button_enabled = true
	search_edit.text_changed.connect(func(_t: String) -> void: _rebuild_list())
	search_edit.gui_input.connect(func(ev: InputEvent) -> void:
		if ev is InputEventKey and ev.pressed and not ev.echo and ev.keycode == KEY_ESCAPE:
			close_panel()
			accept_event()
	)
	srow.add_child(search_edit)

	clear_btn = _theme.make_button("Clear", 11, false)
	clear_btn.focus_mode = Control.FOCUS_NONE
	clear_btn.pressed.connect(func() -> void:
		search_edit.text = ""
		_rebuild_list()
	)
	srow.add_child(clear_btn)

	# Category filter row
	var cat_row := HFlowContainer.new()
	cat_row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cat_row.add_theme_constant_override("h_separation", 4)
	cat_row.add_theme_constant_override("v_separation", 4)
	vb.add_child(cat_row)

	tab_btns.clear()
	for cd in CAT_DEFS:
		var cid: String = str(cd[0])
		var clbl: String = str(cd[1])
		var b: Button = _theme.make_button(clbl, 11, cid == active_cat)
		b.focus_mode = Control.FOCUS_NONE
		b.pressed.connect(func() -> void:
			active_cat = cid
			_rebuild_list()
		)
		cat_row.add_child(b)
		tab_btns.append(b)

	# Scrollable entry list
	list_scroll = ScrollContainer.new()
	list_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	list_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	list_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	vb.add_child(list_scroll)
	_theme.configure_touch_scroll(list_scroll)

	list_vbox = VBoxContainer.new()
	list_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	list_vbox.add_theme_constant_override("separation", 4)
	list_scroll.add_child(list_vbox)

	footer_lbl = _theme.make_label(11)
	footer_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	vb.add_child(footer_lbl)

	apply_layout()


func open_panel() -> void:
	visible = true
	move_to_front()
	apply_layout()
	refresh()
	if not OS.has_feature("android") and not OS.has_feature("ios") and search_edit != null:
		search_edit.grab_focus()


func close_panel() -> void:
	visible = false
	closed.emit()


func toggle_open() -> void:
	if visible:
		close_panel()
	else:
		open_panel()


func apply_layout() -> void:
	if panel == null:
		return
	var vp := get_viewport_rect().size
	if vp.x <= 1.0:
		vp = Vector2(1280, 720)
	var compact := vp.y <= 460.0 or vp.x <= 880.0
	var pw := clampf(vp.x * (0.90 if compact else 0.56), 340.0, 760.0)
	var ph := clampf(vp.y * (0.86 if compact else 0.76), 240.0, 560.0)
	var ox := (vp.x - pw) * 0.5 + _drag_offset.x
	var oy := (vp.y - ph) * 0.5 + _drag_offset.y
	ox = clampf(ox, 6.0, maxf(6.0, vp.x - pw - 6.0))
	oy = clampf(oy, 6.0, maxf(6.0, vp.y - ph - 6.0))
	panel.position = Vector2(ox, oy)
	panel.size = Vector2(pw, ph)


func refresh() -> void:
	if sim == null or _theme == null or not visible:
		return
	var raw: String = sim.poi_directory_json()
	var rk := "%s|%s|%s" % [active_cat, search_edit.text if search_edit != null else "", raw]
	if rk == _last_raw_key:
		return
	var parsed: Variant = JSON.parse_string(raw)
	if not (parsed is Dictionary):
		return
	_last_raw_key = rk
	_revealed = bool(parsed.get("revealed", false))
	_divine_sense = int(parsed.get("divine_sense", 0))
	_zone_name = str(parsed.get("zone_name", ""))
	var arr: Variant = parsed.get("entries", [])
	_entries = arr if arr is Array else []
	_retheme()
	_rebuild_list()


func _retheme() -> void:
	var bg_col: Color = _theme.role("ui_background")
	bg_col.a = 0.96
	var panel_col: Color = _theme.role("ui_panel")
	var hi_col: Color = _theme.role("ui_highlight")
	var text_col: Color = _theme.role("ui_text")
	var dim_col: Color = _theme.role("ui_text_dim")
	_theme.set_panel_bg(panel, bg_col, hi_col)
	title_lbl.add_theme_color_override("font_color", hi_col)
	_theme.restyle_button(close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)
	_theme.restyle_button(clear_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)

	var disc_txt := "Town Directory Unlocked" if _revealed else "Fog-Gated, Read a Gate Signpost to reveal town"
	if _divine_sense > 0:
		disc_txt += "   ·   Divine Sense (%d tiles)" % _divine_sense
	if _zone_name != "":
		status_lbl.text = "%s   |   %s" % [_zone_name, disc_txt]
	else:
		status_lbl.text = disc_txt
	status_lbl.add_theme_color_override("font_color", Color(0.55, 0.92, 0.72) if _revealed else hi_col)
	footer_lbl.text = "Backspace: Toggle Finder  ·  Auto-walk tracks moving NPCs, opens unlocked doors, prefers bridges & stops on danger."
	footer_lbl.add_theme_color_override("font_color", dim_col)


func _entry_accent(role_tag: String, category: String) -> Color:
	match role_tag:
		"signpost": return Color(0.98, 0.85, 0.38)
		"examiner", "recruiter", "trial": return Color(0.96, 0.78, 0.34)
		"merchant", "herbalist", "blacksmith", "vendor", "stall": return Color(0.46, 0.88, 0.68)
		"hostile": return Color(0.94, 0.42, 0.42)
		"stairs": return Color(0.56, 0.80, 0.98)
		"chest", "loot": return Color(0.84, 0.68, 0.98)
		_:
			if category == "stations":
				return Color(0.76, 0.86, 0.92)
			return _theme.role("ui_text")


func _rebuild_list() -> void:
	if list_vbox == null or _theme == null:
		return
	for c in list_vbox.get_children():
		list_vbox.remove_child(c)
		c.queue_free()

	var q := search_edit.text.strip_edges().to_lower() if search_edit != null else ""
	var bg_col: Color = _theme.role("ui_background")
	var panel_col: Color = _theme.role("ui_panel")
	var hi_col: Color = _theme.role("ui_highlight")
	var text_col: Color = _theme.role("ui_text")
	var dim_col: Color = _theme.role("ui_text_dim")

	# Count per category
	var counts := {"all": 0, "people": 0, "quests": 0, "stations": 0, "stairs": 0}
	var filtered: Array = []
	for raw in _entries:
		if not (raw is Dictionary):
			continue
		var cat := str(raw.get("category", "people"))
		var lbl := str(raw.get("label", ""))
		var sub := str(raw.get("sublabel", ""))
		var role := str(raw.get("role_tag", ""))
		if q != "" and not (lbl.to_lower().contains(q) or sub.to_lower().contains(q) or role.to_lower().contains(q)):
			continue
		counts["all"] = int(counts["all"]) + 1
		if counts.has(cat):
			counts[cat] = int(counts[cat]) + 1
		if active_cat == "all" or cat == active_cat:
			filtered.append(raw)

	for i in tab_btns.size():
		var cid: String = str(CAT_DEFS[i][0])
		var clbl: String = str(CAT_DEFS[i][1])
		tab_btns[i].text = "%s (%d)" % [clbl, int(counts.get(cid, 0))]
		_theme.restyle_button(tab_btns[i], bg_col, panel_col, hi_col, text_col, dim_col, cid == active_cat, 11)

	if filtered.is_empty():
		var empty_lbl: Label = _theme.make_label(12)
		empty_lbl.text = "No known points of interest match your filter yet.\nExplore to reveal rooms, or read a Town Gate Directory Signpost!"
		empty_lbl.add_theme_color_override("font_color", dim_col)
		empty_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		list_vbox.add_child(empty_lbl)
		return

	for raw in filtered:
		var e: Dictionary = raw
		var row_card := PanelContainer.new()
		row_card.mouse_filter = Control.MOUSE_FILTER_PASS
		var sb := StyleBoxFlat.new()
		sb.bg_color = Color(panel_col.r, panel_col.g, panel_col.b, 0.72)
		sb.border_color = _entry_accent(str(e.get("role_tag", "")), str(e.get("category", ""))) * Color(1, 1, 1, 0.55)
		sb.set_border_width_all(1)
		sb.set_corner_radius_all(5)
		sb.content_margin_left = 8
		sb.content_margin_right = 8
		sb.content_margin_top = 5
		sb.content_margin_bottom = 5
		row_card.add_theme_stylebox_override("panel", sb)

		var hbox := HBoxContainer.new()
		hbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		hbox.add_theme_constant_override("separation", 6)
		hbox.mouse_filter = Control.MOUSE_FILTER_PASS
		row_card.add_child(hbox)

		var info_vb := VBoxContainer.new()
		info_vb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		info_vb.add_theme_constant_override("separation", 1)
		info_vb.mouse_filter = Control.MOUSE_FILTER_PASS
		hbox.add_child(info_vb)

		var pos_d: Dictionary = e.get("pos", {}) if e.get("pos", null) is Dictionary else {}
		var tx := int(pos_d.get("x", 0))
		var ty := int(pos_d.get("y", 0))
		var sid := int(e.get("sid", 0))
		var dist := int(e.get("distance", 0))

		var name_lbl: Label = _theme.make_label(12)
		name_lbl.text = str(e.get("label", "Unknown"))
		name_lbl.add_theme_color_override("font_color", _entry_accent(str(e.get("role_tag", "")), str(e.get("category", ""))))
		name_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		name_lbl.mouse_filter = Control.MOUSE_FILTER_PASS
		info_vb.add_child(name_lbl)

		var sub_lbl: Label = _theme.make_label(10)
		sub_lbl.text = "%s  ·  [%d,%d] · %dd  ·  %s" % [
			str(e.get("sublabel", "")), tx, ty, dist, str(e.get("source_tag", "Spotted")),
		]
		sub_lbl.add_theme_color_override("font_color", dim_col)
		sub_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		sub_lbl.mouse_filter = Control.MOUSE_FILTER_PASS
		info_vb.add_child(sub_lbl)

		var btn_row := HBoxContainer.new()
		btn_row.add_theme_constant_override("separation", 4)
		btn_row.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		hbox.add_child(btn_row)

		if bool(e.get("is_signpost", false)):
			var rs_btn: Button = _theme.make_button("Read Sign", 11, true)
			rs_btn.focus_mode = Control.FOCUS_NONE
			rs_btn.pressed.connect(func() -> void: _do_pursuit("read_sign", sid, tx, ty))
			_theme.restyle_button(rs_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 11)
			btn_row.add_child(rs_btn)
		elif str(e.get("role_tag", "")) == "board":
			var bd_btn: Button = _theme.make_button("Go Read", 11, true)
			bd_btn.focus_mode = Control.FOCUS_NONE
			bd_btn.pressed.connect(func() -> void: _do_pursuit("open_board", sid, tx, ty))
			_theme.restyle_button(bd_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 11)
			btn_row.add_child(bd_btn)
		else:
			if bool(e.get("can_trade", false)):
				var tr_btn: Button = _theme.make_button("Go Trade", 11, true)
				tr_btn.focus_mode = Control.FOCUS_NONE
				tr_btn.pressed.connect(func() -> void: _do_pursuit("go_trade", sid, tx, ty))
				_theme.restyle_button(tr_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 11)
				btn_row.add_child(tr_btn)
			if bool(e.get("can_talk", false)):
				var tk_btn: Button = _theme.make_button("Go Talk", 11, false)
				tk_btn.focus_mode = Control.FOCUS_NONE
				tk_btn.pressed.connect(func() -> void: _do_pursuit("go_talk", sid, tx, ty))
				_theme.restyle_button(tk_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)
				btn_row.add_child(tk_btn)
			var go_btn: Button = _theme.make_button("Go To", 11, not bool(e.get("can_talk", false)) and not bool(e.get("can_trade", false)))
			go_btn.focus_mode = Control.FOCUS_NONE
			var act_kind := "go_to" if bool(e.get("is_entity", false)) or sid == 0 else "go_prop"
			go_btn.pressed.connect(func() -> void: _do_pursuit(act_kind, sid, tx, ty))
			_theme.restyle_button(go_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)
			btn_row.add_child(go_btn)

		list_vbox.add_child(row_card)
	_theme.configure_touch_scroll(list_scroll)


func _do_pursuit(action: String, sid: int, tx: int, ty: int) -> void:
	if sim == null:
		return
	var raw: String = sim.poi_directory_action(action, sid, tx, ty)
	var parsed: Variant = JSON.parse_string(raw)
	if parsed is Dictionary:
		var ok := bool(parsed.get("ok", false))
		var msg := str(parsed.get("message", ""))
		if ok:
			close_panel()
			pursuit_started.emit(msg)
		else:
			footer_lbl.text = msg
			footer_lbl.add_theme_color_override("font_color", Color(0.96, 0.46, 0.44))


func _on_drag_input(ev: InputEvent) -> void:
	if ev is InputEventMouseButton and ev.button_index == MOUSE_BUTTON_LEFT and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
		if ev.pressed:
			_dragging = true
			_drag_start = ev.global_position
			_drag_orig = _drag_offset
			move_to_front()
		else:
			_dragging = false
	elif ev is InputEventMouseMotion and _dragging and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
		_drag_offset = _drag_orig + (ev.global_position - _drag_start)
		apply_layout()
	elif ev is InputEventScreenTouch and ev.index == 0:
		if ev.pressed:
			_dragging = true
			_drag_start = ev.position
			_drag_orig = _drag_offset
			move_to_front()
		else:
			_dragging = false
	elif ev is InputEventScreenDrag and _dragging and ev.index == 0:
		_drag_offset += ev.relative
		apply_layout()
		get_viewport().set_input_as_handled()
