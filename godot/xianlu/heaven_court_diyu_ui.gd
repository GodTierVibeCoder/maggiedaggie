extends Control
class_name HeavenCourtDiyuUI

## Phase 9A (v0.5.30): Split-Pane Pixel-Map Heaven, Court & Diyu Studio.
## Left pane renders high-detail 136x152 pixel-art scrolls (Map A Cosmology, Map B Empyrean Court,
## Map C Ten-Hall Diyu) onto a nearest-neighbor ImageTexture with clickable/hoverable gemstone
## hotspots and a 2-column landmark selector grid (zero in-canvas draw_string).
## Right pane provides 5 interactive tabs covering all 16 Mystical Clans, Exams, Ministries,
## Faith Shrines, Avatar Descent, Yaochi Heist, Lingxiao Gauntlet, and Reincarnation.

signal closed
signal action_performed(result: Dictionary)
signal compendium_requested(cat: int, query: String)

var _ui_theme
var sim: XianluSim
var is_touch_mode := false
var top_safe_margin: float = 0.0
var active_tab := "planes"
var _last_data: Dictionary = {}
var _last_raw_key := ""

var backdrop: ColorRect
var panel: Panel
var title_lbl: Label
var status_lbl: Label
var feedback_lbl: Label
var map_frame: PanelContainer
var map_canvas: Control
var close_btn: Button
var _cur_mat: String = "vermilion"
var selected_title_lbl: Label
var selected_sub_lbl: Label
var landmark_grid: GridContainer
var right_scroll: ScrollContainer
var right_box: VBoxContainer
var tab_btns: Dictionary = {}
var _landmark_btns: Dictionary = {}
var _last_landmark_mode := ""
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1.0, -1.0)
var _mobile_pane_bar: HBoxContainer
var _mobile_pane_btns: Array[Button] = []
var _mobile_pane: int = 0
var _left_scroll_node: ScrollContainer

const TABS := [
	["planes", "Planes & Clans"],
	["court", "Court & Exam"],
	["ministries", "Ministries & Raid"],
	["fiefs", "Faith & Descent"],
	["diyu", "Diyu & Cycle"],
]


const HeavenPixelMapCanvasScript = preload("res://heaven_pixel_map_canvas.gd")


func _mk_lbl(size_px: int) -> Label:
	if _ui_theme != null:
		return _ui_theme.make_label(size_px)
	var l := Label.new()
	l.add_theme_font_size_override("font_size", size_px)
	return l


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


func setup(ui_theme, sim_ref: XianluSim) -> void:
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	z_index = 43
	visible = false
	_ui_theme = ui_theme
	sim = sim_ref

	backdrop = ColorRect.new()
	backdrop.color = Color(0.03, 0.04, 0.07, 0.78)
	backdrop.set_anchors_preset(Control.PRESET_FULL_RECT)
	backdrop.gui_input.connect(func(ev: InputEvent) -> void:
		if ev is InputEventMouseButton and ev.pressed and ev.button_index == MOUSE_BUTTON_LEFT:
			close_panel()
	)
	add_child(backdrop)

	panel = ui_theme.make_fixed_panel(12, true, _cur_mat) if ui_theme != null else Panel.new()
	panel.clip_contents = true
	if ui_theme == null:
		var sb := StyleBoxFlat.new()
		sb.bg_color = Color.html("#131a26")
		sb.border_color = Color.html("#d4b46c")
		sb.set_border_width_all(2)
		sb.set_corner_radius_all(0)
		sb.set_content_margin_all(12)
		panel.add_theme_stylebox_override("panel", sb)
	add_child(panel)

	var root := VBoxContainer.new()
	root.anchor_left = 0.0
	root.anchor_top = 0.0
	root.anchor_right = 1.0
	root.anchor_bottom = 1.0
	root.offset_left = 12.0
	root.offset_top = 12.0
	root.offset_right = -12.0
	root.offset_bottom = -12.0
	root.add_theme_constant_override("separation", 8)
	panel.add_child(root)

	# Header
	var hdr := HBoxContainer.new()
	hdr.add_theme_constant_override("separation", 10)
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.gui_input.connect(_on_hdr_input)
	root.add_child(hdr)

	title_lbl = _mk_lbl(17)
	title_lbl.text = ui_theme.with_drag_grip("Immortal Planes, Empyrean Court & Diyu Studio (U)") if ui_theme != null else "Immortal Planes, Empyrean Court & Diyu Studio (U)"
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	title_lbl.add_theme_color_override("font_color", Color.html("#f0d38c"))
	hdr.add_child(title_lbl)

	var help_btn: Button = ui_theme.make_button("?", 11, false, _cur_mat) if ui_theme != null else Button.new()
	help_btn.text = "?"
	help_btn.tooltip_text = "Open Dao Compendium (Heavenly Court & Diyu)"
	help_btn.custom_minimum_size = Vector2(28, 0)
	help_btn.pressed.connect(func() -> void: compendium_requested.emit(5, "Heavenly Court"))
	hdr.add_child(help_btn)
	close_btn = ui_theme.make_button("Close (Esc)", 11, false, _cur_mat) if ui_theme != null else Button.new()
	close_btn.text = "Close (Esc)"
	close_btn.pressed.connect(close_panel)
	hdr.add_child(close_btn)

	# Tabs row
	var tab_row := HFlowContainer.new()
	tab_row.add_theme_constant_override("h_separation", 6)
	tab_row.add_theme_constant_override("v_separation", 4)
	root.add_child(tab_row)
	for td in TABS:
		var tid: String = td[0]
		var btn: Button = ui_theme.make_button(td[1], 11, tid == active_tab, _cur_mat) if ui_theme != null else Button.new()
		btn.text = td[1]
		btn.toggle_mode = true
		btn.pressed.connect(func() -> void: open_tab(tid))
		tab_row.add_child(btn)
		btn.set_meta("tut_id", "tab:" + str(tid))
		tab_btns[tid] = btn

	status_lbl = _mk_lbl(12)
	status_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	status_lbl.add_theme_color_override("font_color", Color.html("#a9c4d8"))
	root.add_child(status_lbl)

	feedback_lbl = _mk_lbl(12)
	feedback_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	feedback_lbl.visible = false
	root.add_child(feedback_lbl)

	# Compact mobile pane switcher (shown only on <920px / touch mode)
	_mobile_pane_bar = HBoxContainer.new()
	_mobile_pane_bar.visible = false
	_mobile_pane_bar.add_theme_constant_override("separation", 6)
	root.add_child(_mobile_pane_bar)
	_mobile_pane_btns.clear()
	for pi in range(2):
		var p_idx := pi
		var plbl := "Map" if pi == 0 else "Actions"
		var pb: Button = ui_theme.make_button(plbl, 10, pi == 0, _cur_mat) if ui_theme != null else Button.new()
		pb.text = plbl
		pb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		pb.custom_minimum_size = Vector2(0, 26)
		pb.focus_mode = Control.FOCUS_NONE
		pb.pressed.connect(func() -> void:
			_mobile_pane = p_idx
			apply_layout()
		)
		_mobile_pane_bar.add_child(pb)
		_mobile_pane_btns.append(pb)

	# Split body: Left pixel-art scroll + selector grid | Right scrollable cards
	var split := HBoxContainer.new()
	split.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_theme_constant_override("separation", 12)
	root.add_child(split)

	var left_scroll := ScrollContainer.new()
	_left_scroll_node = left_scroll
	left_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	left_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	left_scroll.custom_minimum_size = Vector2(304, 0)
	if ui_theme != null:
		ui_theme.configure_touch_scroll(left_scroll)
	split.add_child(left_scroll)

	var left_col := VBoxContainer.new()
	left_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_col.add_theme_constant_override("separation", 6)
	left_scroll.add_child(left_col)
	left_scroll.set_meta("left_scroll", true)
	map_frame = PanelContainer.new()
	map_frame.size_flags_vertical = Control.SIZE_EXPAND_FILL
	if ui_theme != null:
		ui_theme.apply_card_material(map_frame, _cur_mat, 4, 4)
	else:
		var msb := StyleBoxFlat.new()
		msb.bg_color = Color.html("#070b12")
		msb.border_color = Color.html("#6e5f3d")
		msb.set_border_width_all(2)
		msb.set_content_margin_all(4)
		map_frame.add_theme_stylebox_override("panel", msb)
	left_col.add_child(map_frame)

	map_canvas = HeavenPixelMapCanvasScript.new()
	map_canvas.custom_minimum_size = Vector2(272, 304)
	map_canvas.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	map_canvas.size_flags_vertical = Control.SIZE_EXPAND_FILL
	map_canvas.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	map_canvas.landmark_selected.connect(_on_landmark_selected)
	map_frame.add_child(map_canvas)

	selected_title_lbl = _mk_lbl(12)
	selected_title_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	selected_title_lbl.add_theme_color_override("font_color", Color.html("#f0d38c"))
	left_col.add_child(selected_title_lbl)

	selected_sub_lbl = _mk_lbl(11)
	selected_sub_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	selected_sub_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	selected_sub_lbl.add_theme_color_override("font_color", Color.html("#b8cedf"))
	left_col.add_child(selected_sub_lbl)

	landmark_grid = GridContainer.new()
	landmark_grid.columns = 2
	landmark_grid.add_theme_constant_override("h_separation", 6)
	landmark_grid.add_theme_constant_override("v_separation", 4)
	left_col.add_child(landmark_grid)

	right_scroll = ScrollContainer.new()
	right_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	if ui_theme != null:
		ui_theme.configure_touch_scroll(right_scroll)
	split.add_child(right_scroll)

	right_box = VBoxContainer.new()
	right_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_box.add_theme_constant_override("separation", 8)
	right_scroll.add_child(right_box)

	apply_layout()


func apply_layout() -> void:
	var vp := get_viewport().get_visible_rect().size
	var is_cmp := is_touch_mode or vp.x < 920.0 or vp.y < 500.0
	var avail_h := maxf(180.0, vp.y - top_safe_margin - (12.0 if is_cmp else 36.0))
	var pw := clampf(vp.x - (12.0 if is_cmp else 36.0), minf(vp.x - 12.0, 420.0), 1160.0)
	var ph := clampf(avail_h, minf(avail_h, 240.0), 676.0)
	if _custom_pos.x < 0.0:
		panel.position = Vector2((vp.x - pw) * 0.5, top_safe_margin + maxf(2.0, (vp.y - top_safe_margin - ph) * 0.5)).floor()
	else:
		panel.position = Vector2(clampf(_custom_pos.x, 2.0, maxf(2.0, vp.x - pw)), clampf(_custom_pos.y, top_safe_margin + 2.0, maxf(top_safe_margin + 2.0, vp.y - ph)))
	panel.size = Vector2(pw, ph)
	if title_lbl != null:
		title_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
		title_lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		title_lbl.add_theme_font_size_override("font_size", 13 if is_cmp else 17)
	if _mobile_pane_bar != null:
		_mobile_pane_bar.visible = is_cmp
	if is_cmp:
		if _left_scroll_node != null:
			_left_scroll_node.visible = (_mobile_pane == 0)
			_left_scroll_node.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		if right_scroll != null:
			right_scroll.visible = (_mobile_pane == 1)
		for i in range(_mobile_pane_btns.size()):
			var pb: Button = _mobile_pane_btns[i]
			if _ui_theme != null:
				_ui_theme.style_button(pb, _cur_mat, i == _mobile_pane, 10)
	else:
		if _left_scroll_node != null:
			_left_scroll_node.visible = true
			_left_scroll_node.size_flags_horizontal = Control.SIZE_FILL
		if right_scroll != null:
			right_scroll.visible = true
	if map_canvas != null:
		map_canvas.custom_minimum_size = Vector2(220, 176) if is_cmp else Vector2(272, 304)
		var p_node := map_frame.get_parent() if map_frame != null else null
		if p_node != null and p_node.get_parent() is ScrollContainer:
			var lscr := p_node.get_parent() as ScrollContainer
			lscr.custom_minimum_size = Vector2(0, 0) if is_cmp else Vector2(304, 0)


func open_tab(tab: String) -> void:
	if tab in ["planes", "court", "ministries", "fiefs", "diyu"]:
		active_tab = tab
	else:
		active_tab = "planes"
	_last_raw_key = ""
	visible = true
	apply_layout()
	refresh()


func toggle_tab(tab: String) -> void:
	if visible and active_tab == tab:
		close_panel()
	else:
		open_tab(tab)


func close_panel() -> void:
	visible = false
	closed.emit()


func _on_landmark_selected(key: String) -> void:
	_update_landmark_readout()
	for k in _landmark_btns.keys():
		var b: Button = _landmark_btns[k]
		b.button_pressed = (k == key)
		if _ui_theme != null:
			_ui_theme.style_button(b, _cur_mat, k == key, 11)


func _rebuild_landmark_grid() -> void:
	var map_kind: String = map_canvas.active_map_kind()
	if map_kind == _last_landmark_mode and _landmark_btns.size() > 0:
		_on_landmark_selected(map_canvas.selected_key)
		return
	_last_landmark_mode = map_kind
	for c in landmark_grid.get_children():
		c.queue_free()
	_landmark_btns.clear()
	var nodes: Array = map_canvas.current_nodes()
	for nd in nodes:
		var k := str(nd[0])
		var short_lbl := str(nd[4])
		var btn: Button = _ui_theme.make_button(short_lbl, 11, k == map_canvas.selected_key, _cur_mat) if _ui_theme != null else Button.new()
		btn.text = short_lbl
		btn.toggle_mode = true
		btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		btn.custom_minimum_size = Vector2(0, 26 if is_touch_mode else 24)
		btn.add_theme_font_size_override("font_size", 11)
		btn.pressed.connect(func() -> void: map_canvas.select_landmark(k))
		landmark_grid.add_child(btn)
		_landmark_btns[k] = btn
	_on_landmark_selected(map_canvas.selected_key)


func _update_landmark_readout() -> void:
	var info: Array = map_canvas.selected_node_info()
	selected_title_lbl.text = "Selected: %s" % str(info[1])
	selected_sub_lbl.text = str(info[2])


func _clear_right() -> void:
	for c in right_box.get_children():
		c.queue_free()


func _card(title: String, body: String = "") -> VBoxContainer:
	var pc: PanelContainer
	if _ui_theme != null:
		pc = _ui_theme.make_card(_cur_mat, 10, 8)
	else:
		pc = PanelContainer.new()
		var sb := StyleBoxFlat.new()
		sb.bg_color = Color.html("#1a2333")
		sb.border_color = Color.html("#3c4f6b")
		sb.set_border_width_all(1)
		sb.set_corner_radius_all(0)
		sb.set_content_margin_all(8)
		pc.add_theme_stylebox_override("panel", sb)
	right_box.add_child(pc)

	var vb := VBoxContainer.new()
	vb.add_theme_constant_override("separation", 5)
	pc.add_child(vb)

	var tl := _mk_lbl(13)
	tl.text = title
	tl.add_theme_color_override("font_color", Color.html("#f0d38c"))
	vb.add_child(tl)
	if body != "":
		var bl := _mk_lbl(11)
		bl.text = body
		bl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		bl.add_theme_color_override("font_color", Color.html("#c4d0df"))
		vb.add_child(bl)
	return vb


func _chip_row(parent: VBoxContainer) -> HFlowContainer:
	var fr := HFlowContainer.new()
	fr.add_theme_constant_override("h_separation", 6)
	fr.add_theme_constant_override("v_separation", 5)
	parent.add_child(fr)
	return fr


func _chip_label(parent: Container, text: String, hex: String = "#b8d6c9") -> void:
	var l := _mk_lbl(11)
	l.text = text
	l.autowrap_mode = TextServer.AUTOWRAP_OFF
	l.add_theme_color_override("font_color", Color.html(hex))
	parent.add_child(l)


func _act_btn(parent: Container, text: String, act: String, arg1: int = 0, arg2: String = "") -> Button:
	var accent := act in ["travel_plane", "start_clan_trial", "complete_clan_trial", "complete_duel", "enter_living_diyu", "diyu_rescue", "diyu_reincarnate"]
	var b: Button = _ui_theme.make_button(text, 11, accent, _cur_mat) if _ui_theme != null else Button.new()
	b.text = text
	b.custom_minimum_size = Vector2(0, 30 if is_touch_mode else 26)
	match act:
		"defy_quota":
			b.tooltip_text = "High risk: summons a Celestial Enforcer and raises Quota Heat."
		"descend_true_body":
			b.tooltip_text = "High risk: mortal plane rejection strikes inflict heavy damage and crack floors."
		"banquet_flip_table":
			b.tooltip_text = "Turns the Peach Banquet hostile and triggers a Vault Heist escape."
		"enter_living_diyu":
			b.tooltip_text = "Descend physically into the 52x24 Diyu Underworld jailbreak map."
		"extort_lord":
			b.tooltip_text = "Raises Censorate scandal risk for extra Immortal Spirit Jade."
		"impeach_lord":
			b.tooltip_text = "Removes the lord and seizes their office if dossier evidence is sealed."
	b.pressed.connect(func() -> void: _do_action(act, arg1, arg2))
	parent.add_child(b)
	return b


func _do_action(act: String, arg1: int, arg2: String) -> void:
	if sim == null:
		return
	var raw: String = sim.heaven_court_studio_action(active_tab, act, arg1, arg2)
	var parsed: Variant = JSON.parse_string(raw)
	if parsed is Dictionary:
		var ok := bool(parsed.get("ok", false))
		var msg := str(parsed.get("message", ""))
		feedback_lbl.visible = msg != ""
		feedback_lbl.text = msg
		feedback_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8") if ok else Color.html("#ff9e96"))
		action_performed.emit(parsed)
		if bool(parsed.get("close_into_map", false)) and ok:
			close_panel()
			return
	refresh()


func refresh() -> void:
	if sim == null or not visible:
		return
	var next_mat := "obsidian" if active_tab == "diyu" else "vermilion"
	if next_mat != _cur_mat:
		_cur_mat = next_mat
		if _ui_theme != null:
			_ui_theme.apply_panel_material(panel, _cur_mat, 12)
			if map_frame != null:
				_ui_theme.apply_card_material(map_frame, _cur_mat, 4, 4)
			if close_btn != null:
				_ui_theme.style_button(close_btn, _cur_mat, false, 11)
	for tid in tab_btns.keys():
		var b: Button = tab_btns[tid]
		b.button_pressed = (tid == active_tab)
		if _ui_theme != null:
			_ui_theme.style_button(b, _cur_mat, tid == active_tab, 11)

	var raw: String = sim.heaven_court_studio_json(active_tab, "")
	var rk := "%s|%s" % [active_tab, raw]
	if rk == _last_raw_key:
		return
	var parsed: Variant = JSON.parse_string(raw)
	if not (parsed is Dictionary):
		return
	_last_raw_key = rk
	_last_data = parsed

	var cur_world := str(parsed.get("current_world", "mortal_jianghu"))
	map_canvas.mode = active_tab
	map_canvas.current_world = cur_world
	map_canvas.faith_fiefdoms = int(parsed.get("faith_fiefdoms", 0))
	map_canvas.ensure_valid_selection()
	map_canvas.mark_dirty()
	_rebuild_landmark_grid()

	status_lbl.text = "Plane: %s (%s) | Qi %d%% | Dilation 1:%d | Merit %d | Jade %d | Incense %d | Heat %d%% | Evidence %d%%" % [
		str(parsed.get("current_world_name", "")),
		str(parsed.get("world_grid_dims", "")),
		int(parsed.get("qi_density_percent", 100)),
		int(parsed.get("configured_dilation", 12)),
		int(parsed.get("merit", 0)),
		int(parsed.get("immortal_jade", 0)),
		int(parsed.get("incense_power", 0)),
		int(parsed.get("purge_heat", 0)),
		int(parsed.get("corruption_evidence", 0)),
	]

	_clear_right()
	match active_tab:
		"planes":
			_build_planes_tab(parsed)
		"court":
			_build_court_tab(parsed)
		"ministries":
			_build_ministries_tab(parsed)
		"fiefs":
			_build_fiefs_tab(parsed)
		"diyu":
			_build_diyu_tab(parsed)


func _build_planes_tab(d: Dictionary) -> void:
	var c1 := _card(
		"Four Immortal Continents & Planar Laws",
		"Each plane scales to your Mortal Continent size (%s). Total Mystical Clans across Heaven: %d." % [
			str(d.get("mortal_continent_size", "")),
			int(d.get("total_immortal_clans", 16)),
		]
	)
	for p in d.get("planes", []):
		if not (p is Dictionary):
			continue
		var row := _chip_row(c1)
		var tag := "[HERE] " if bool(p.get("current", false)) else ""
		_chip_label(row, "%s%s | Qi %d%% | 1:%d | %s" % [
			tag,
			str(p.get("name", "")),
			int(p.get("qi_pct", 250)),
			int(p.get("time_ratio", 12)),
			str(p.get("law", "")),
		], "#f0d38c" if bool(p.get("current", false)) else "#a9c4d8")
		if not bool(p.get("current", false)):
			_act_btn(row, "Travel", "travel_plane", 0, str(p.get("id", "")))

	var c2 := _card(
		"Mystical Clans, Bloodline Trials & Jade Treasury",
		"Challenge each Sovereign Clan's Bloodline Trial for its permanent heritage art and spend Immortal Spirit Jade in the clan treasury."
	)
	var clans: Array = d.get("plane_clans", [])
	var act_trial: Variant = d.get("active_clan_trial", null)
	if act_trial is Dictionary and not bool(act_trial.get("completed", true)):
		var trow_active := _chip_row(c2)
		var g_alive := bool(act_trial.get("guardian_alive", false))
		_chip_label(
			trow_active,
			"Active Bloodline Trial: %s (%s)" % [
				str(act_trial.get("clan_id", "")),
				"Defeat guardian on map first" if g_alive else "Guardian defeated - claim now!",
			],
			"#ff9e96" if g_alive else "#8ee8c8"
		)
		var ct_btn := _act_btn(trow_active, "Complete Active Trial", "complete_clan_trial")
		ct_btn.disabled = g_alive
		ct_btn.tooltip_text = "Defeat the summoned Bloodline Trial Guardian on the map first." if g_alive else "Claim the clan's permanent heritage art and +1 Immortal Spirit Jade."
	if clans.is_empty():
		_chip_label(c2, "Ascend to an Immortal plane to meet its 4 Sovereign Clans.", "#9fb3c8")
	for cl in clans:
		if not (cl is Dictionary):
			continue
		var cid := str(cl.get("id", ""))
		var crow := _chip_row(c2)
		var col := str(cl.get("color", "#f0d38c"))
		var claimed := bool(cl.get("claimed", false))
		var trial_done := bool(cl.get("trial_done", false))
		_chip_label(crow, "%s (%s): %s" % [str(cl.get("name", "")), str(cl.get("hq_name", "")), str(cl.get("heritage_name", ""))], col)
		if claimed or trial_done:
			_chip_label(crow, "[Mastered]", "#8ee8c8")
		else:
			_act_btn(crow, "Start Trial", "start_clan_trial", 0, cid)
			_chip_label(crow, "(Pass Bloodline Trial)", "#9fb3c8")
		var shop_row := _chip_row(c2)
		for ti in cl.get("treasury", []):
			if ti is Dictionary:
				_act_btn(
					shop_row,
					"Buy %s (%dJ)" % [str(ti.get("label", "")), int(ti.get("cost", 1))],
					"buy_clan_treasury",
					int(ti.get("idx", 0)),
					cid
				)

	var branch_plane: String = str(d.get("immortal_branch_sect_plane", "")) if d.get("immortal_branch_sect_plane", null) != null else ""
	var relayed: Array = d.get("relayed_mortal_roster", [])
	var c_sect := _card(
		"Immortal Branch Sect & Ascension Relay Altar",
		"Branch Plane: %s | Relayed Mortal Kin/Heirs: %d" % [
			branch_plane if branch_plane != "" else "Not Founded",
			relayed.size(),
		]
	)
	var srow_imm := _chip_row(c_sect)
	_act_btn(srow_imm, "Found Immortal Branch Sect (2 Jade)", "found_immortal_sect", 0, "")
	_act_btn(srow_imm, "Pull Mortal Kin/Heirs Upward", "relay_mortal_roster")
	if not relayed.is_empty():
		_chip_label(c_sect, "Relayed: %s" % ", ".join(relayed), "#8ee8c8")

	var c3 := _card(
		"Feisheng Quota, Ascension Pool & 2x2 Apex Boss",
		"Quota Due Day %d | Paid: %d | Quota Heat: %d%% | Planar Apex: %s" % [
			int(d.get("quota_due_day", 30)),
			int(d.get("quota_paid", 0)),
			int(d.get("quota_heat", 0)),
			str(d.get("apex_boss_id", "")),
		]
	)
	var qrow := _chip_row(c3)
	_act_btn(qrow, "Pay Feisheng Jade Quota", "pay_quota")
	_act_btn(qrow, "Defy Tax (Summon Enforcer)", "defy_quota")
	_act_btn(qrow, "Open Ascension Pool Arrivals", "spawn_pool")
	for arr in d.get("pool_arrivals", []):
		if not (arr is Dictionary) or bool(arr.get("resolved", false)):
			continue
		var arow := _chip_row(c3)
		_chip_label(arow, "%s (%s)" % [str(arr.get("name", "")), str(arr.get("relation", ""))], "#ff9e96" if bool(arr.get("is_nemesis", false)) else "#8ee8c8")
		if bool(arr.get("is_nemesis", false)):
			_act_btn(arow, "Confront Rival", "confront_rival", int(arr.get("id", 0)))
		else:
			_act_btn(arow, "Recruit Kin", "recruit_kin", int(arr.get("id", 0)))


func _build_court_tab(d: Dictionary) -> void:
	var c1 := _card(
		"Office, Faction & 2-Stage Celestial Examination",
		"Office: %s | Faction: %s | Exam Stage: %d | Score: %d/3" % [
			str(d.get("office_label", "")),
			str(d.get("faction_label", "")),
			int(d.get("exam_stage", 0)),
			int(d.get("exam_score", 0)),
		]
	)
	var erow := _chip_row(c1)
	_act_btn(erow, "Start 2-Stage Exam", "start_exam")
	if int(d.get("exam_stage", 0)) == 2:
		var ed_alive := bool(d.get("exam_duel_alive", false))
		var cd_btn := _act_btn(erow, "Complete Exam Duel", "complete_duel")
		cd_btn.disabled = ed_alive
		cd_btn.tooltip_text = "Defeat the Celestial Exam opponent on the map first." if ed_alive else "Finalize Stage 2 of the Celestial Examination."
		_chip_label(
			erow,
			"(Examiner still alive)" if ed_alive else "(Opponent defeated - claim!)",
			"#ff9e96" if ed_alive else "#8ee8c8"
		)
	_act_btn(erow, "Pledge Orthodox Court", "pledge_faction", 0, "orthodox_court")
	_act_btn(erow, "Pledge Censorate", "pledge_faction", 0, "censorate_clique")
	_act_btn(erow, "Join Void Rebels", "pledge_faction", 0, "void_rebel_host")

	var disp: Variant = d.get("disputation", null)
	if disp is Dictionary:
		var dc := _card("Stage 1 Dao Disputation", str(disp.get("question", "")))
		var drow := _chip_row(dc)
		var opts: Array = disp.get("options", [])
		for i in range(opts.size()):
			_act_btn(drow, str(opts[i]), "answer_exam", i)
		_act_btn(drow, "Silent Zen Glare (Mute Vow)", "zen_glare_exam")

	var c_stables := _card(
		"Bimawen Cloud-Stables & Tax-Exempt Shrine",
		"Manure Mucked: %d | Stables Unlatched: %s | Tax-Exempt Shrine: %s" % [
			int(d.get("stable_manure_mucked", 0)),
			"YES" if bool(d.get("cloud_stables_unlatched", false)) else "No",
			"YES" if bool(d.get("tax_exempt_shrine_active", false)) else "No",
		]
	)
	var strow := _chip_row(c_stables)
	_act_btn(strow, "Muck Qilin Stables", "muck_stables")
	_act_btn(strow, "Unlatch Cloud-Stables!", "unlatch_stables")
	_act_btn(strow, "Claim Tax-Exempt Shrine", "claim_tax_exempt")

	var c2 := _card("Imperial Censorate Lord Dossiers", "Inspect scandals, launch Field Ledger Raids (+2 Jade), extort silence jade, or impeach and seize offices.")
	for ds in d.get("dossiers", []):
		if not (ds is Dictionary):
			continue
		var idx := int(ds.get("idx", 0))
		var drow := _chip_row(c2)
		_chip_label(drow, "%s (%s): %s" % [str(ds.get("lord_name", "")), str(ds.get("ministry", "")), str(ds.get("scandal", ""))], "#e8d29c" if bool(ds.get("inspected", false)) else "#9fb3c8")
		if not bool(ds.get("inspected", false)):
			_act_btn(drow, "Inspect", "inspect_dossier", idx)
			_act_btn(drow, "Field Ledger Raid", "start_censor_raid", idx)
		elif not bool(ds.get("impeached", false)):
			_act_btn(drow, "Field Ledger Raid", "start_censor_raid", idx)
			if not bool(ds.get("extorted", false)):
				_act_btn(drow, "Extort Jade", "extort_lord", idx)
			_act_btn(drow, "Impeach & Seize", "impeach_lord", idx)

	var c3 := _card("Fengshen Kin Appointments", "Bestow Court posts onto ascended mortal descendants for +5 Merit/day each.")
	var frow := _chip_row(c3)
	_act_btn(frow, "Appoint Kin #1 (Thunder Envoy)", "appoint_fengshen", 0, "thunder_patrol_envoy")
	_act_btn(frow, "Appoint Kin #2 (Jade Scribe)", "appoint_fengshen", 1, "jade_ledger_scribe")
	for fa in d.get("fengshen", []):
		if fa is Dictionary:
			_chip_label(c3, "%s -> %s (+%d Merit/day)" % [str(fa.get("appointee_name", "")), str(fa.get("office_id", "")), int(fa.get("daily_merit_bonus", 5))], "#8ee8c8")


func _build_ministries_tab(d: Dictionary) -> void:
	var c1 := _card(
		"Six-Ministry Lower-World Decrees",
		"Strike mortal foes with Extinction Thunder, bless or curse spirit-veins, or summon Tianbing escorts."
	)
	var mrow := _chip_row(c1)
	_act_btn(mrow, "Extinction Thunder", "ministry_thunder", 0, "Black Wind Stronghold")
	_act_btn(mrow, "Bless Central Vein", "ministry_vein_bless", 0)
	_act_btn(mrow, "Curse Central Vein", "ministry_vein_curse", 0)
	_act_btn(mrow, "Summon Tianbing Escort", "summon_tianbing")
	_act_btn(mrow, "Bribe Censor Auditor", "bribe_censor")

	var c2 := _card(
		"Yaochi Peach Heist & Lingxiao Throne Gauntlet",
		"Active Raid: %s | Heists Won: %d | Sovereign Crowned: %s" % [
			str(d.get("active_raid", "")) if str(d.get("active_raid", "")) != "" else "None",
			int(d.get("yaochi_heists_won", 0)),
			"YES" if bool(d.get("sovereign_crowned", false)) else "No",
		]
	)
	var rrow := _chip_row(c2)
	var pb_btn := _act_btn(rrow, "Enter 36x22 Peach Banquet", "enter_peach_banquet")
	pb_btn.set_meta("tut_id", "btn:peach_banquet")
	_act_btn(rrow, "Enter Yaochi/Bagua Heist Map", "enter_yaochi_heist")
	_act_btn(rrow, "Enter Lingxiao Throne Gauntlet", "enter_lingxiao_gauntlet")
	if bool(d.get("banquet_active", false)):
		_act_btn(rrow, "Sabotage Seating", "banquet_seating")
		_act_btn(rrow, "Spike Jade Nectar", "banquet_spike")
		_act_btn(rrow, "FLIP TABLE -> Vault Heist!", "banquet_flip_table")
	if str(d.get("active_raid", "")) != "":
		_act_btn(rrow, "Exit Raid Map", "exit_raid")


func _build_fiefs_tab(d: Dictionary) -> void:
	var c1 := _card(
		"Mortal Faith Shrines (Xianghuo)",
		"Incense Power: %d | Faith Shield: %d/%d | Shrines: %d" % [
			int(d.get("incense_power", 0)),
			int(d.get("faith_shield_hp", 0)),
			int(d.get("faith_shield_max", 0)),
			int(d.get("faith_fiefdoms", 0)),
		]
	)
	var srow := _chip_row(c1)
	_act_btn(srow, "Consecrate Shrine #0", "consecrate_shrine", 0)
	_act_btn(srow, "Consecrate Shrine #1", "consecrate_shrine", 1)
	_act_btn(srow, "Condense Golden-Body Shield (20)", "spend_xianghuo", 0)
	_act_btn(srow, "Breakthrough Clarity (20)", "spend_xianghuo", 1)
	_act_btn(srow, "Bless Clan Rep (20)", "spend_xianghuo", 2)
	for sh in d.get("faith_shrines", []):
		if sh is Dictionary:
			var shrow := _chip_row(c1)
			var crisis := str(sh.get("crisis", ""))
			_chip_label(shrow, "%s (%d devotees)%s" % [
				str(sh.get("site_name", "")),
				int(sh.get("devotees", 0)),
				" [CRISIS: " + crisis + "]" if crisis != "" else "",
			], "#ff9e96" if crisis != "" else "#8ee8c8")
			_act_btn(shrow, "Miracle (10)", "miracle_shrine", int(sh.get("site_id", 0)))
			_act_btn(shrow, "Suplex Fake-God", "shrine_suplex_weasel", int(sh.get("site_id", 0)))
			_act_btn(shrow, "Franchise Weasel (40%)", "shrine_franchise_weasel", int(sh.get("site_id", 0)))

	var c2 := _card(
		"Cross-World Faith Decrees (30 Xianghuo)",
		"Issue realm-wide mandates fueled by consecrated Mortal Faith Shrines. Issued: %d" % int(d.get("faith_decrees_issued", 0))
	)
	var afd: Variant = d.get("active_faith_decree", null)
	if afd is Dictionary:
		_chip_label(c2, "ACTIVE: %s (Expires D%d) · %s" % [
			str(afd.get("title", "")),
			int(afd.get("expires_day", 0)),
			str(afd.get("summary", "")),
		], "#f2d891")
	var dec_row := _chip_row(c2)
	var fd0 := _act_btn(dec_row, "Golden Harvest Rain", "issue_faith_decree", 0)
	fd0.set_meta("tut_id", "btn:faith_decree")
	_act_btn(dec_row, "Spirit-Tide Revival", "issue_faith_decree", 1)
	_act_btn(dec_row, "Crusade Mandate", "issue_faith_decree", 2)
	_act_btn(dec_row, "Heavenly Tithe", "issue_faith_decree", 3)

	var c3 := _card(
		"Mortal Descent & Time Dilation",
		"Mode: %s | Rejection Strikes: %d | Current Dilation: 1:%d" % [
			str(d.get("descent_label", "")),
			int(d.get("rejection_strikes", 0)),
			int(d.get("configured_dilation", 12)),
		]
	)
	var drow := _chip_row(c2)
	_act_btn(drow, "Descend as Avatar (Safe)", "descend_avatar")
	_act_btn(drow, "Descend True Body (Risk!)", "descend_true_body")
	_act_btn(drow, "Ascend Back to Heaven", "ascend_return")
	_act_btn(drow, "Dilation 1:12", "set_dilation", 12)
	_act_btn(drow, "Dilation 1:36", "set_dilation", 36)
	_act_btn(drow, "Dilation 1:60", "set_dilation", 60)


func _build_diyu_tab(d: Dictionary) -> void:
	var in_diyu := bool(d.get("in_diyu", false))
	var c1 := _card(
		"Ten-Hall Diyu & Six-Paths Reincarnation",
		"In Yellow Springs: %s | Souls Rescued: %d | Reincarnation Cycle: %d | Memory Awakened: %d%%\nInside the 52x24 Diyu Underworld, seek the Book of Life & Death Pedestal, Meng Po Cauldron, and Six-Paths Wheel fixtures." % [
			"Yes" if in_diyu else "No",
			int(d.get("souls_rescued", 0)),
			int(d.get("reincarnation_cycle", 0)),
			int(d.get("awakened_memory_pct", 0)),
		]
	)
	if in_diyu:
		var drow_in := _chip_row(c1)
		_act_btn(drow_in, "Rescue Ancestor Soul", "diyu_rescue")
		var rein_btn := _act_btn(drow_in, "Six-Paths Reincarnation", "diyu_reincarnate")
		rein_btn.set_meta("tut_id", "btn:diyu_reincarnate")

	var c_pl := _card(
		"Awakened Past-Life Techniques (%d%% Memory)" % int(d.get("awakened_memory_pct", 0)),
		"Reincarnating via Meng Po or Six-Paths awakens permanent techniques from prior lives."
	)
	for pl in d.get("past_life_unlocks", []):
		if pl is Dictionary:
			var prow := _chip_row(c_pl)
			var req := int(pl.get("req_pct", 25))
			var unl := bool(pl.get("unlocked", false))
			var can_u := bool(pl.get("can_unlock", false))
			_chip_label(prow, "[%d%%] %s" % [req, str(pl.get("name", ""))], "#8ee8c8" if unl else ("#f2d891" if can_u else "#9fb3c8"))
			if unl:
				_chip_label(prow, "[Awakened]", "#8ee8c8")
			else:
				var ub := _act_btn(prow, "Awaken Technique", "awaken_past_life_tech", int(pl.get("idx", 0)))
				ub.disabled = not can_u
				if not can_u:
					ub.tooltip_text = "Requires %d%% awakened memory (currently %d%%)." % [req, int(d.get("awakened_memory_pct", 0))]

	var c2 := _card(
		"Living Diyu Jailbreak & Meng Po Tricks",
		"Legally-Dead Tax Exempt: %s | Meng Po Bottles: %d/2 | Living Rescue: %s" % [
			"EXEMPT" if bool(d.get("legally_dead_tax_exempt", false)) else "No",
			int(d.get("meng_po_bottles_taken", 0)),
			"ACTIVE" if bool(d.get("living_rescue_mode", false)) else "No",
		]
	)
	var drow2 := _chip_row(c2)
	if not in_diyu:
		_act_btn(drow2, "Enter Living 52x24 Diyu", "enter_living_diyu")
	_act_btn(drow2, "Bribe Wardens (Joss)", "bribe_diyu_joss")
	_act_btn(drow2, "Bottle Meng Po Soup", "bottle_meng_po")
	if in_diyu:
		_act_btn(drow2, "Spilled-Sleeve Reincarnation", "spilled_sleeve_reincarnate")
