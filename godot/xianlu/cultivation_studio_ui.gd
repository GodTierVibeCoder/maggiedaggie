extends Control
class_name CultivationStudioUI
## Unified Split-Pane Three-Paths Cultivation Studio (`v0.5.12`):
##   - Qi & 14 Meridians (88x104 Seated Lotus Daoist Scroll + Chunked Meditation)
##   - Body / Ti Xiu (88x104 Martial Vajra Body-Crucible Scroll + 500kg Shackles + Chunked Training)
##   - Soul & Mind-Sea (88x104 Shihai Astral Yin-Soul Lotus Scroll + Blades + Chunked Contemplation)
##   - Scriptures & Arts (Carried Manuals, Slotted Techniques & Custom Dao Arts)
## Plus Option B Landscape Split-Seal Breakthrough & Sect Induction Ceremony Popup (`z_index = 48`).

signal action_performed(res: Dictionary)
signal custom_arts_requested()
signal closed()


const ThreePathsScrollScript = preload("res://three_paths_scroll_ui.gd")
const CeremonyScenePopupScript = preload("res://ceremony_scene_popup_ui.gd")

var ui_theme
var sim: XianluSim
var panel: Panel
var root_vbox: VBoxContainer
var title_lbl: Label
var left_col: VBoxContainer
var path_scroll: Control
var node_lbl: Label
var left_bar: ProgressBar
var left_lbl: Label
var tab_row: HBoxContainer
var right_scroll: ScrollContainer
var right_vbox: VBoxContainer
var feedback_panel: PanelContainer
var feedback_lbl: Label

var active_tab := "qi" # "qi" | "body" | "soul" | "arts"
var _tab_buttons: Dictionary = {}
var _last_data: Dictionary = {}
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1, -1)

# In-tab Custom Dao Art Synthesis Forge state (v0.5.21 forward-port)
var _forge_kind: String = "martial_strike"
var _forge_dao: String = ""
var _forge_element: String = "auto"
var _forge_name_text: String = ""
var _forge_name_edit: LineEdit
var _forge_btn: Button
var _forge_kind_label_cur: String = "Martial Strike"
var _forge_cost_cur: int = 6

# Option B, Landscape Split-Seal Plaque Ceremony Popup (`z_index = 48`)
var scene_popup: RefCounted
var scene_overlay: ColorRect
var scene_panel: PanelContainer

func setup(p_theme, p_sim: XianluSim) -> void:
	ui_theme = p_theme
	sim = p_sim
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)
	z_index = 40
	visible = false
	_build_ui()
	scene_popup = CeremonyScenePopupScript.new()
	scene_popup.setup(self, ui_theme, func() -> void:
		if panel != null and !panel.visible:
			visible = false
	)
	scene_overlay = scene_popup.scene_overlay
	scene_panel = scene_popup.scene_panel


func _build_ui() -> void:
	panel = ui_theme.make_fixed_panel(10, true, "jade")
	panel.mouse_filter = Control.MOUSE_FILTER_STOP
	panel.clip_contents = true
	panel.visible = false
	add_child(panel)

	root_vbox = VBoxContainer.new()
	root_vbox.anchor_left = 0.0
	root_vbox.anchor_top = 0.0
	root_vbox.anchor_right = 1.0
	root_vbox.anchor_bottom = 1.0
	root_vbox.offset_left = 10.0
	root_vbox.offset_top = 10.0
	root_vbox.offset_right = -10.0
	root_vbox.offset_bottom = -10.0
	root_vbox.add_theme_constant_override("separation", 6)
	panel.add_child(root_vbox)
	var root: VBoxContainer = root_vbox

	var hdr := HBoxContainer.new()
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.gui_input.connect(_on_hdr_input)
	root.add_child(hdr)

	title_lbl = ui_theme.make_label(14)
	title_lbl.text = ui_theme.with_drag_grip("Three-Paths Cultivation Studio")
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	hdr.add_child(title_lbl)

	var close_btn: Button = ui_theme.make_button("✕ Close", 11, false, "jade")
	close_btn.pressed.connect(func() -> void:
		_release_forge_focus()
		panel.visible = false
		if scene_popup == null or !scene_popup.is_open():
			visible = false
		closed.emit()
	)
	hdr.add_child(close_btn)

	tab_row = HBoxContainer.new()
	tab_row.add_theme_constant_override("separation", 4)
	root.add_child(tab_row)
	for t in [
		["qi", "Qi & 14 Meridians"],
		["body", "Body (Ti Xiu)"],
		["soul", "Soul & Mind-Sea"],
		["arts", "Scriptures & Arts"],
	]:
		var tid: String = str(t[0])
		var tb: Button = ui_theme.make_button(str(t[1]), 10, tid == active_tab, "jade")
		tb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		tb.clip_text = true
		tb.pressed.connect(func() -> void:
			_release_forge_focus()
			active_tab = tid
			_last_raw_key = ""
			_clear_feedback()
			_update_tabs()
			refresh()
		)
		tab_row.add_child(tb)
		_tab_buttons[tid] = tb

	# Physical inline status / error alert bar inside the studio window (replaces floating toast!)
	feedback_panel = ui_theme.make_card("jade", 8, 6)
	feedback_panel.visible = false
	root.add_child(feedback_panel)
	feedback_lbl = ui_theme.make_label(10)
	feedback_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	feedback_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	feedback_panel.add_child(feedback_lbl)

	var split := HBoxContainer.new()
	split.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_theme_constant_override("separation", 8)
	root.add_child(split)

	left_col = VBoxContainer.new()
	left_col.size_flags_vertical = Control.SIZE_EXPAND_FILL
	left_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_col.size_flags_stretch_ratio = 0.36
	left_col.add_theme_constant_override("separation", 4)
	split.add_child(left_col)

	path_scroll = ThreePathsScrollScript.new()
	path_scroll.ui_theme_ref = ui_theme
	path_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	path_scroll.custom_minimum_size = Vector2(170, 174)
	path_scroll.node_focused.connect(func(txt: String, status_kind: String) -> void:
		if node_lbl != null:
			node_lbl.text = txt
			var c: Color = Color.html("#8da6ad")
			if status_kind == "healthy":
				c = Color.html("#6ee8c2")
			elif status_kind == "blocked":
				c = Color.html("#f2c85b")
			elif status_kind == "damaged" or status_kind == "severed":
				c = Color.html("#f2795e")
			elif status_kind == "dormant":
				c = Color.html("#a3897f")
			node_lbl.add_theme_color_override("font_color", c)
	)
	left_col.add_child(path_scroll)

	node_lbl = ui_theme.make_label(10)
	node_lbl.text = path_scroll.idle_hint()
	node_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	node_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	node_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	node_lbl.add_theme_color_override("font_color", Color.html("#8da6ad"))
	left_col.add_child(node_lbl)

	left_lbl = ui_theme.make_label(10)
	left_lbl.text = "Tribulation Readiness"
	left_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	left_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	left_col.add_child(left_lbl)

	left_bar = ui_theme.make_bar(Color.html("#35dbae"), 10, "jade")
	left_bar.min_value = 0
	left_bar.max_value = 100
	left_col.add_child(left_bar)

	var rp: PanelContainer = ui_theme.make_card("jade", 8, 8)
	rp.size_flags_vertical = Control.SIZE_EXPAND_FILL
	rp.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rp.size_flags_stretch_ratio = 0.64
	rp.clip_contents = true
	split.add_child(rp)

	right_scroll = ScrollContainer.new()
	right_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(right_scroll)
	rp.add_child(right_scroll)

	right_vbox = VBoxContainer.new()
	right_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_vbox.add_theme_constant_override("separation", 6)
	right_scroll.add_child(right_vbox)

	apply_layout()


func _clear_feedback() -> void:
	if feedback_panel != null:
		feedback_panel.visible = false
	if feedback_lbl != null:
		feedback_lbl.text = ""


func _show_feedback(msg: String, ok: bool) -> void:
	if feedback_panel == null or feedback_lbl == null:
		return
	var trimmed := msg.strip_edges()
	if trimmed.is_empty():
		_clear_feedback()
		return
	feedback_panel.visible = true
	if ok:
		ui_theme.set_panel_bg(feedback_panel, Color.html("#0e201f"), Color.html("#2b6359"))
		feedback_lbl.text = "✓ " + trimmed
		feedback_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8"))
	else:
		ui_theme.set_panel_bg(feedback_panel, Color.html("#2b1514"), Color.html("#eb5e3c"))
		feedback_lbl.text = "⚠ " + trimmed
		feedback_lbl.add_theme_color_override("font_color", Color.html("#ffb4a1"))
	apply_layout()



func dismiss_scene_popup() -> void:
	if scene_popup != null:
		scene_popup.dismiss()


func close_all() -> void:
	if panel != null:
		panel.visible = false
	dismiss_scene_popup()
	visible = false


func _layout_scene_popup() -> void:
	if scene_popup != null:
		scene_popup.layout()


func show_scene_popup(scene: Dictionary) -> void:
	if scene_popup != null:
		scene_popup.show_scene(scene)


func _update_tabs() -> void:
	var bg_col: Color = ui_theme.role("ui_background")
	var pan_col: Color = ui_theme.role("ui_panel")
	var hi_col: Color = ui_theme.role("ui_highlight")
	var txt_col: Color = ui_theme.role("ui_text")
	var dim_col: Color = ui_theme.role("ui_text_dim")
	for tid_v in _tab_buttons.keys():
		var tid: String = str(tid_v)
		var b: Button = _tab_buttons[tid] as Button
		ui_theme.restyle_button(b, bg_col, pan_col, hi_col, txt_col, dim_col, tid == active_tab)


func _on_hdr_input(ev: InputEvent) -> void:
	if ev is InputEventMouseButton and ev.button_index == MOUSE_BUTTON_LEFT:
		if ev.pressed:
			_dragging = true
			_drag_offset = ev.global_position - panel.position
		else:
			_dragging = false
	elif ev is InputEventMouseMotion and _dragging:
		_custom_pos = ev.global_position - _drag_offset
		apply_layout()


func _release_forge_focus() -> void:
	if _forge_name_edit != null and is_instance_valid(_forge_name_edit) and _forge_name_edit.has_focus():
		_forge_name_edit.release_focus()


func toggle_open() -> void:
	if panel.visible:
		_release_forge_focus()
		panel.visible = false
		if scene_popup == null or !scene_popup.is_open():
			visible = false
		closed.emit()
	else:
		open_panel()


func open_panel() -> void:
	visible = true
	panel.visible = true
	apply_layout()
	refresh()
	call_deferred("apply_layout")


func open_tab(tab_id: String) -> void:
	if tab_id in ["qi", "body", "soul", "arts"]:
		active_tab = tab_id
	_clear_feedback()
	visible = true
	panel.visible = true
	apply_layout()
	_update_tabs()
	refresh()
	call_deferred("apply_layout")


func apply_layout() -> void:
	var vp: Vector2 = get_viewport_rect().size
	if vp.x <= 10.0 or vp.y <= 10.0:
		return
	anchor_left = 0.0
	anchor_top = 0.0
	anchor_right = 0.0
	anchor_bottom = 0.0
	offset_left = 0.0
	offset_top = 0.0
	offset_right = vp.x
	offset_bottom = vp.y
	position = Vector2.ZERO
	size = vp
	if scene_popup != null and scene_popup.is_open():
		scene_popup.layout()
		scene_popup.bring_to_front()
	var w: float = clampf(vp.x * 0.90, 520.0, 900.0)
	var h: float = clampf(vp.y * 0.85, 290.0, 610.0)
	w = minf(w, vp.x - 16.0)
	h = minf(h, vp.y - 16.0)
	var pos := Vector2((vp.x - w) * 0.5, (vp.y - h) * 0.5)
	if _custom_pos.x >= 0.0:
		pos = Vector2(
			clampf(_custom_pos.x, 4.0, vp.x - w - 4.0),
			clampf(_custom_pos.y, 4.0, vp.y - h - 4.0)
		)
	panel.anchor_left = 0.0
	panel.anchor_top = 0.0
	panel.anchor_right = 0.0
	panel.anchor_bottom = 0.0
	panel.custom_minimum_size = Vector2(w, h)
	panel.position = pos
	panel.size = Vector2(w, h)
	panel.offset_left = pos.x
	panel.offset_top = pos.y
	panel.offset_right = pos.x + w
	panel.offset_bottom = pos.y + h
	if path_scroll != null:
		path_scroll.custom_minimum_size = Vector2(118.0, 124.0) if vp.y < 440.0 else Vector2(170.0, 174.0)
		path_scroll.queue_redraw()
	if feedback_lbl != null:
		feedback_lbl.custom_minimum_size.x = maxf(180.0, w - 44.0)


func _do_act(act: String, arg_str: String, arg_i: int) -> void:
	if sim == null:
		return
	var raw: String = sim.cultivation_studio_action(act, arg_str, arg_i)
	var parsed = JSON.parse_string(raw)
	if parsed is Dictionary:
		var ok: bool = bool(parsed.get("ok", false))
		var msg: String = str(parsed.get("message", ""))
		if act == "create_custom_art" and ok:
			_forge_name_text = ""
		_show_feedback(msg, ok)
		action_performed.emit(parsed)
		if act == "open_custom_arts" and ok:
			panel.visible = false
			visible = false
			custom_arts_requested.emit()
			return
	_last_raw_key = ""
	refresh()


func _set_bar_color(bar: ProgressBar, col: Color) -> void:
	var fill_sb := bar.get_theme_stylebox("fill") as StyleBoxFlat
	if fill_sb != null:
		fill_sb.bg_color = col


var _last_raw_key := ""


func cleanup_refs() -> void:
	if scene_popup != null:
		scene_popup.host_ctrl = null


func refresh() -> void:
	if sim == null or !panel.visible:
		return
	var raw: String = sim.cultivation_studio_json()
	var rk := "%s|%d|%s" % [active_tab, int(ui_theme.font_scale_idx), raw]
	if rk == _last_raw_key:
		return
	var parsed = JSON.parse_string(raw)
	if !(parsed is Dictionary) or !bool(parsed.get("ok", false)):
		return
	_last_raw_key = rk
	_last_data = parsed

	var bg_col: Color = ui_theme.role("ui_background")
	var hi_col: Color = ui_theme.role("ui_highlight")
	ui_theme.set_panel_bg(panel, Color(bg_col.r, bg_col.g, bg_col.b, 0.98), hi_col)
	if title_lbl != null:
		title_lbl.add_theme_color_override("font_color", hi_col)
	_update_tabs()

	var target_mode: String = "body" if active_tab == "body" else ("soul" if active_tab == "soul" else "qi")
	if path_scroll.path_mode != target_mode:
		path_scroll.path_mode = target_mode
		path_scroll.active_idx = -1
	path_scroll.meridians = parsed.get("meridians", [])
	path_scroll.qi_cap_pct = int(parsed.get("qi_capacity_pct", 100))
	path_scroll.body_data = parsed.get("tixiu", {})
	path_scroll.soul_data = parsed.get("soul", {})
	path_scroll.heart_demon = int(parsed.get("heart_demon", 0))
	path_scroll.is_xinmo = bool(parsed.get("is_xinmo", false))
	path_scroll.mark_dirty()
	if node_lbl != null and path_scroll.active_idx < 0:
		node_lbl.text = path_scroll.idle_hint()
		node_lbl.add_theme_color_override("font_color", Color.html("#8da6ad"))

	# Update bottom-left path-specific gauge
	if target_mode == "body":
		var tx: Dictionary = parsed.get("tixiu", {})
		var cp: int = int(tx.get("crucible", 0))
		var req: int = int(tx.get("required", 60))
		var bt: int = int(tx.get("tier", 0))
		var ut: int = int(tx.get("unbound_tier", 0))
		var rootless_now: bool = bool(parsed.get("is_rootless", false))
		left_bar.max_value = maxi(1, req if req > 0 else 1)
		left_bar.value = req if req == 0 else mini(cp, req)
		_set_bar_color(left_bar, Color.html("#ff8c3b") if ut >= 1 else Color.html("#eb5e3c"))
		if ut >= 4 and req == 0:
			left_lbl.text = "Eternal World-Breaker Titan (Unbound 4/4)"
		elif ut >= 1 or (bt >= 9 and rootless_now):
			left_lbl.text = "Unbound Crucible: %d / %d · Unbound %d/4" % [cp, req, ut]
		elif req > 0:
			left_lbl.text = "Crucible Progress: %d / %d · Tier %d/9" % [cp, req, bt]
		else:
			left_lbl.text = "Peak Body God (Tier 9/9)"
		left_lbl.add_theme_color_override("font_color", Color.html("#ffd97d") if ut >= 1 else Color.html("#f2cf7e"))
	elif target_mode == "soul":
		var sl: Dictionary = parsed.get("soul", {})
		var se: int = int(sl.get("exp", 0))
		var sreq: int = int(sl.get("required", 70))
		var st: int = int(sl.get("tier", 0))
		left_bar.max_value = maxi(1, sreq if sreq > 0 else 1)
		left_bar.value = sreq if sreq == 0 else mini(se, sreq)
		_set_bar_color(left_bar, Color.html("#a87bf5"))
		left_lbl.text = "Soul Sovereign EXP: %d / %d · Tier %d/6" % [se, sreq, st] if sreq > 0 else "Peak Soul Sovereign (6/6)"
		left_lbl.add_theme_color_override("font_color", Color.html("#dec8ff"))
	else:
		var tread: int = int(parsed.get("tribulation_readiness", 0))
		left_bar.max_value = 100
		left_bar.value = tread
		_set_bar_color(left_bar, Color.html("#35dbae"))
		left_lbl.text = "Tribulation Readiness: %d%% (Qi Flow %d%%)" % [tread, int(parsed.get("qi_capacity_pct", 100))]
		left_lbl.add_theme_color_override("font_color", hi_col)

	for ch in right_vbox.get_children():
		ch.queue_free()
	_forge_name_edit = null
	_forge_btn = null

	if left_col != null:
		left_col.visible = (active_tab != "arts")

	_append_ascension_gate_card(parsed)
	if active_tab == "qi":
		_build_qi_tab(parsed)
	elif active_tab == "body":
		_build_body_tab(parsed)
	elif active_tab == "soul":
		_build_soul_tab(parsed)
	else:
		_build_arts_tab(parsed)
	ui_theme.configure_touch_scroll(right_scroll)
	apply_layout()


func _build_qi_tab(d: Dictionary) -> void:
	var h: Label = ui_theme.make_label(14)
	h.text = str(d.get("stage_label", "Mortal"))
	h.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(h)

	var sub: Label = ui_theme.make_label(11)
	sub.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	sub.text = "Spirit Root: %s  |  Method: %s" % [str(d.get("spirit_root", "Unknown")), str(d.get("method", "None"))]
	right_vbox.add_child(sub)

	var gc: String = str(d.get("golden_core", ""))
	if !gc.is_empty():
		var gcl: Label = ui_theme.make_label(11)
		gcl.text = "Golden Core: " + gc
		gcl.add_theme_color_override("font_color", Color.html("#f2d566"))
		right_vbox.add_child(gcl)

	var qbar: ProgressBar = ui_theme.make_bar(Color.html("#26d1db"), 9, "jade")
	qbar.max_value = maxi(1, int(d.get("max_qi", 1)))
	qbar.value = int(d.get("qi", 0))
	right_vbox.add_child(qbar)

	var ql: Label = ui_theme.make_label(10)
	ql.text = "Qi Pool: %d / %d" % [int(d.get("qi", 0)), int(d.get("max_qi", 0))]
	right_vbox.add_child(ql)
	_append_dantian_fork_card(d)

	var prog: int = int(d.get("progress", 0))
	var preq: int = maxi(1, int(d.get("progress_required", 1)))
	var pbar: ProgressBar = ui_theme.make_bar(Color.html("#35dbae"), 10, "jade")
	pbar.max_value = preq
	pbar.value = mini(prog, preq)
	right_vbox.add_child(pbar)

	var pl: Label = ui_theme.make_label(10)
	pl.text = "Stage Progress: %d / %d" % [prog, preq]
	pl.add_theme_color_override("font_color", Color.html("#8cdcd2"))
	right_vbox.add_child(pl)

	var mhdr: Label = ui_theme.make_label(11)
	mhdr.text = "Chunked Qi Meditation (auto-stops on hostile or bottleneck):"
	mhdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(mhdr)

	var mrow := HFlowContainer.new()
	mrow.add_theme_constant_override("h_separation", 4)
	mrow.add_theme_constant_override("v_separation", 4)
	for spec in [["1 Turn", 1], ["1 Day", 96], ["7 Days", 672], ["Until Bottleneck", 2500]]:
		var b: Button = ui_theme.make_button(str(spec[0]), 10, false, "jade")
		var n: int = int(spec[1])
		b.pressed.connect(func() -> void: _do_act("meditate_chunk", "", n))
		mrow.add_child(b)
	right_vbox.add_child(mrow)

	var ast: Dictionary = d.get("aura_stance", {})
	var cur_stance: String = str(ast.get("key", "unleashed"))
	var ahdr: Label = ui_theme.make_label(11)
	ahdr.text = "Weiya Aura Stance (Non-Combat Intimidation):"
	ahdr.add_theme_color_override("font_color", Color.html("#d4b4ff"))
	right_vbox.add_child(ahdr)

	var arow := HFlowContainer.new()
	arow.add_theme_constant_override("h_separation", 4)
	arow.add_theme_constant_override("v_separation", 4)
	for pair in [
		["Unleashed", "unleashed"],
		["Restrained (Peaceful)", "restrained"],
		["Concealed (Incognito)", "concealed"],
	]:
		var sid: String = str(pair[1])
		var ab: Button = ui_theme.make_button(str(pair[0]), 10, sid == cur_stance, "jade")
		ab.pressed.connect(func() -> void: _do_act("set_aura_stance", sid, 0))
		arow.add_child(ab)
	right_vbox.add_child(arow)

	var adesc: Label = ui_theme.make_label(10)
	adesc.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	adesc.text = str(ast.get("description", ""))
	adesc.add_theme_color_override("font_color", Color.html("#a7bcc2"))
	right_vbox.add_child(adesc)

	if bool(d.get("can_breakthrough", false)):
		var chance: int = int(d.get("breakthrough_chance", 0))
		var bbtn: Button = ui_theme.make_button("★ Attempt Realm Breakthrough (%d%%)" % chance, 12, true, "jade")
		bbtn.pressed.connect(func() -> void: _do_act("breakthrough", "", 0))
		right_vbox.add_child(bbtn)
	else:
		var blocked_why: String = str(d.get("breakthrough_blocked", ""))
		if !blocked_why.is_empty():
			var bwl: Label = ui_theme.make_label(10)
			bwl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			bwl.text = "Breakthrough: " + blocked_why
			bwl.add_theme_color_override("font_color", Color.html("#8da6ad"))
			right_vbox.add_child(bwl)

	var ml: Label = ui_theme.make_label(10)
	ml.text = "Meridian Legend: ● Teal=Healthy  ◆ Gold=Blocked  ✖ Red=Damaged"
	ml.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	ml.add_theme_color_override("font_color", Color.html("#8da6ad"))
	right_vbox.add_child(ml)

	var mlist: Array = d.get("meridians", [])
	for m_v in mlist:
		if m_v is Dictionary:
			var m: Dictionary = m_v
			if str(m.get("condition", "healthy")) != "healthy":
				var il: Label = ui_theme.make_label(10)
				il.text = "• %s: %s" % [str(m.get("name", "")), str(m.get("condition", "")).capitalize()]
				il.add_theme_color_override("font_color", Color.html("#f2996a"))
				right_vbox.add_child(il)


func _append_dantian_fork_card(d: Dictionary) -> void:
	var df: Dictionary = d.get("dantian_fork", {})
	if !bool(df.get("shattered", false)):
		return
	var card: PanelContainer = ui_theme.make_card("jade", 8, 8)
	card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	ui_theme.set_panel_bg(card, Color.html("#240d0b"), Color.html("#eb5e3c"))
	var cv := VBoxContainer.new()
	cv.add_theme_constant_override("separation", 5)
	card.add_child(cv)

	var hd: Label = ui_theme.make_label(12)
	hd.text = "⚠ Shattered Lower Dantian Crossroads"
	hd.add_theme_color_override("font_color", Color.html("#ffd97d"))
	cv.add_child(hd)

	var desc: Label = ui_theme.make_label(10)
	desc.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	desc.text = "Qi cannot accumulate in a ruined dantian, either pivot wholly to Unbound Flesh (Ti Xiu & 0-Qi Martial Arts) or pursue one of 3 viable reconstruction routes:"
	desc.add_theme_color_override("font_color", Color.html("#f0c8be"))
	cv.add_child(desc)

	if bool(df.get("vow_active", false)):
		var vow_l: Label = ui_theme.make_label(10)
		vow_l.text = "✓ Flesh Vow Active: +25% Crucible progress on all Body-Tempering rituals!"
		vow_l.add_theme_color_override("font_color", Color.html("#8ee8c8"))
		cv.add_child(vow_l)
	else:
		var vb: Button = ui_theme.make_button("Embrace Unbound Flesh (+25% Crucible & 0-Qi Fist)", 10, true, "jade")
		vb.pressed.connect(func() -> void: _do_act("ascension_act", "EmbraceShatteredDantianTiXiu", 0))
		cv.add_child(vb)

	var r1_ok: bool = bool(df.get("can_patron_miracle", false))
	var r1_btn: Button = ui_theme.make_button("Route 1: Sect / Imperial Miracle Ritual", 10, r1_ok, "jade")
	r1_btn.pressed.connect(func() -> void: _do_act("ascension_act", "PatronMiracleDantianRestore", 0))
	cv.add_child(r1_btn)

	var pstat: Label = ui_theme.make_label(9)
	pstat.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	pstat.text = str(df.get("patron_status", ""))
	pstat.add_theme_color_override("font_color", Color.html("#d4a498"))
	cv.add_child(pstat)

	var n_sid: int = int(df.get("nirvana_pill_sid", 0))
	var r2_btn: Button = ui_theme.make_button("Route 2: Swallow Nine-Turn Nirvana Elixir" if n_sid > 0 else "Route 2: Nirvana Elixir (Craft at Alchemy Tripod)", 10, n_sid > 0, "jade")
	r2_btn.pressed.connect(func() -> void: _do_act("use_dantian_item", str(n_sid), 0))
	cv.add_child(r2_btn)

	var u_sid: int = int(df.get("usurper_sid", 0))
	var r3_btn: Button = ui_theme.make_button("Route 3: Forbidden Blood-Usurper / Core Graft" if u_sid > 0 else "Route 3: Usurper Pill / Plundered Core (Not Carried)", 10, u_sid > 0, "jade")
	r3_btn.pressed.connect(func() -> void: _do_act("use_dantian_item", str(u_sid), 0))
	cv.add_child(r3_btn)

	right_vbox.add_child(card)


func _append_ascension_gate_card(d: Dictionary) -> void:
	var trib_d: Dictionary = d.get("tribulation", {})
	var active: bool = bool(trib_d.get("active", false))
	var gate_open: bool = bool(trib_d.get("celestial_gate_open", false))
	var earth_bound: bool = bool(trib_d.get("earth_bound_sovereign", false))
	var can_summon: bool = bool(trib_d.get("can_summon_ascension", false))
	if !active and !gate_open and !earth_bound and !can_summon:
		return
	var card: PanelContainer = ui_theme.make_card("jade", 8, 8)
	card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	ui_theme.set_panel_bg(card, Color.html("#1a160c") if gate_open else Color.html("#141926"), Color.html("#f2c14e") if gate_open else Color.html("#5bd2eb"))
	var cv := VBoxContainer.new()
	cv.add_theme_constant_override("separation", 4)
	card.add_child(cv)

	var hd: Label = ui_theme.make_label(11)
	if gate_open:
		hd.text = "Golden Celestial Ascension Gate Open!"
		hd.add_theme_color_override("font_color", Color.html("#ffd97d"))
	elif active:
		hd.text = "Heavenly Tribulation Storm: Wave %d (%d left)" % [int(trib_d.get("waves_done", 0)) + 1, int(trib_d.get("waves_left", 0))]
		hd.add_theme_color_override("font_color", Color.html("#8be4fa"))
	elif earth_bound:
		hd.text = "Earth-Bound Sovereign (Defied the Gate) · Steles: %d" % int(trib_d.get("steles_count", 0))
		hd.add_theme_color_override("font_color", Color.html("#ffad85"))
	else:
		hd.text = "Nine-Heavens Ascension Ready · Steles: %d" % int(trib_d.get("steles_count", 0))
		hd.add_theme_color_override("font_color", Color.html("#dec8ff"))
	cv.add_child(hd)

	var row := HFlowContainer.new()
	row.add_theme_constant_override("h_separation", 4)
	row.add_theme_constant_override("v_separation", 4)
	if gate_open:
		var g1: Button = ui_theme.make_button("Step Through Celestial Gate (Ascend)", 10, true, "jade")
		g1.pressed.connect(func() -> void: _do_act("phase8_act", "StepThroughCelestialGate", 0))
		row.add_child(g1)
		var g2: Button = ui_theme.make_button("Defy Gate (Earth-Bound Sovereign)", 10, false, "jade")
		g2.pressed.connect(func() -> void: _do_act("phase8_act", "DefyCelestialGateEarthBound", 0))
		row.add_child(g2)
	elif active:
		var fs_on: bool = bool(trib_d.get("fist_shatter_stance", false))
		var fb: Button = ui_theme.make_button("Fist-Shatter Sky-Thunder: %s" % ("ON" if fs_on else "OFF"), 10, fs_on, "jade")
		fb.pressed.connect(func() -> void: _do_act("phase8_act", "ToggleFistShatterThunderStance", 0))
		row.add_child(fb)
		var sl: Label = ui_theme.make_label(9)
		sl.text = "Punched: %d · Severed: %d" % [int(trib_d.get("bolts_punched", 0)), int(trib_d.get("bolts_severed", 0))]
		sl.add_theme_color_override("font_color", Color.html("#a7bcc2"))
		row.add_child(sl)
	elif can_summon:
		var sb: Button = ui_theme.make_button("Summon Nine-Heavens Ascension (9 Waves)", 10, true, "jade")
		sb.pressed.connect(func() -> void: _do_act("phase8_act", "SummonNineHeavensAscension", 0))
		row.add_child(sb)
	cv.add_child(row)
	right_vbox.add_child(card)


func _build_body_tab(d: Dictionary) -> void:
	_append_dantian_fork_card(d)
	var tx: Dictionary = d.get("tixiu", {})
	var tier: int = int(tx.get("tier", 0))
	var utier: int = int(tx.get("unbound_tier", 0))
	var is_rootless: bool = bool(d.get("is_rootless", false))
	var hybrid_scar: bool = bool(tx.get("hybrid_scar", false))
	var anti_qi: int = int(tx.get("anti_qi_pct", 0))
	var cp: int = int(tx.get("crucible", 0))
	var req: int = int(tx.get("required", 60))
	var vit: int = int(tx.get("vitality", 0))
	var max_vit: int = maxi(1, int(tx.get("max_vitality", 35)))
	var shackles: bool = bool(tx.get("shackles", false))
	var burst: int = int(tx.get("burst_turns", 0))

	var h: Label = ui_theme.make_label(14)
	if utier >= 1:
		h.text = "Unbound Flesh: %s" % str(tx.get("unbound_label", "Unbound"))
		h.add_theme_color_override("font_color", Color.html("#ffd97d"))
	else:
		h.text = "Body Tempering (Ti Xiu): %s" % str(tx.get("realm", "Untempered"))
		h.add_theme_color_override("font_color", Color.html("#f2cf7e"))
	right_vbox.add_child(h)

	if utier >= 1:
		var perk_l: Label = ui_theme.make_label(10)
		perk_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		perk_l.text = "Passive Perks: -%d%% Qi-Spell Damage · World-Shaking Knockback & Wall-Slam · 0-Qi Arts -> World-Breaker Forms%s" % [
			anti_qi,
			"  ·  ⚠ [Hybrid Graft Scar: -50% Unbound Bonus]" if hybrid_scar else "",
		]
		perk_l.add_theme_color_override("font_color", Color.html("#ff9c6e") if !hybrid_scar else Color.html("#ff7e8f"))
		right_vbox.add_child(perk_l)

	var c_bar: ProgressBar = ui_theme.make_bar(Color.html("#eb5e3c"), 10, "jade")
	c_bar.max_value = maxi(1, req if req > 0 else 1)
	c_bar.value = req if req == 0 else mini(cp, req)
	right_vbox.add_child(c_bar)

	var cl: Label = ui_theme.make_label(10)
	cl.text = "Crucible: %d / %d  ·  Blood-Vitality: %d / %d" % [cp, req, vit, max_vit]
	cl.add_theme_color_override("font_color", Color.html("#f0a888"))
	right_vbox.add_child(cl)

	var v_bar: ProgressBar = ui_theme.make_bar(Color.html("#c93c24"), 8, "jade")
	v_bar.max_value = max_vit
	v_bar.value = mini(vit, max_vit)
	right_vbox.add_child(v_bar)

	var meta: Label = ui_theme.make_label(10)
	meta.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	meta.text = "Beast Food/Cores: %d · Blood-Bath Catalysts: %d · Crucible CD: %dt%s%s" % [
		int(tx.get("food_count", 0)),
		int(tx.get("bath_count", 0)),
		int(tx.get("temper_cd", 0)),
		" · 500kg Shackles ON" if shackles else "",
		" · Kinetic Burst %dt" % burst if burst > 0 else "",
	]
	meta.add_theme_color_override("font_color", Color.html("#a7bcc2"))
	right_vbox.add_child(meta)

	var bhdr: Label = ui_theme.make_label(11)
	bhdr.text = "Body Stance Cultivation (+bonus w/ Shackles or Forge/Bath):"
	bhdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(bhdr)

	var brow := HFlowContainer.new()
	brow.add_theme_constant_override("h_separation", 4)
	brow.add_theme_constant_override("v_separation", 4)
	for spec in [["1 Turn", 1], ["1 Day", 96], ["7 Days", 672], ["Until Bottleneck", 2500]]:
		var b: Button = ui_theme.make_button(str(spec[0]), 10, false, "jade")
		var n: int = int(spec[1])
		b.pressed.connect(func() -> void: _do_act("cultivate_body_chunk", "", n))
		brow.add_child(b)
	right_vbox.add_child(brow)

	var rhdr: Label = ui_theme.make_label(11)
	rhdr.text = "Anatomical Regions (5-Part Forging):"
	rhdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(rhdr)

	var rtiers: Array = tx.get("region_tiers", [0, 0, 0, 0, 0])
	var rrow := HFlowContainer.new()
	rrow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rrow.add_theme_constant_override("h_separation", 8)
	rrow.add_theme_constant_override("v_separation", 2)
	var rnames := ["Crown", "Arms", "Spine", "Furnace", "Legs"]
	for ri in 5:
		var rlv: int = int(rtiers[ri]) if ri < rtiers.size() else 0
		var rl: Label = ui_theme.make_label(9)
		rl.autowrap_mode = TextServer.AUTOWRAP_OFF
		rl.text = "[%s T%d]" % [rnames[ri], rlv]
		rl.add_theme_color_override("font_color", Color.html("#ffd97d") if rlv >= 3 else Color.html("#d4b4a0"))
		rrow.add_child(rl)
	right_vbox.add_child(rrow)

	var cinfo: Label = ui_theme.make_label(9)
	cinfo.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	var cparts: Array[String] = []
	for pair in [["nearby_lava", "Lava"], ["nearby_frost", "Frost"], ["nearby_gravity", "Gravity"]]:
		var nv: String = str(tx.get(str(pair[0]), ""))
		if !nv.is_empty():
			cparts.append(nv)
	cinfo.text = ("Nearby Crucibles: " + ", ".join(cparts)) if !cparts.is_empty() else "Nearby Crucibles: None (seek Magma/Frost/Gravity Stele or build Dongfu array)"
	cinfo.add_theme_color_override("font_color", Color.html("#8ee8c8") if !cparts.is_empty() else Color.html("#8da6ad"))
	right_vbox.add_child(cinfo)

	var od_turns: int = int(tx.get("overdrive_turns", 0))
	var exh_turns: int = int(tx.get("exhaustion_turns", 0))
	var tf := HFlowContainer.new()
	tf.add_theme_constant_override("h_separation", 4)
	tf.add_theme_constant_override("v_separation", 4)
	var sh_lbl: String = "Unlatch Shackles" if shackles else "Lock 500kg Shackles"
	for pair in [
		["Feast Beast Meat", "FeastBeastMeat", "ascension_act"],
		["Boiling Blood Bath", "BoilingYaoBloodBath", "ascension_act"],
		[sh_lbl, "ToggleWeightedShackles", "ascension_act"],
		["Overdrive (%dt)" % od_turns if od_turns > 0 else ("Exhausted %dt" % exh_turns if exh_turns > 0 else "Blood Overdrive"), "ToggleBloodFurnaceOverdrive", "phase8_act"],
		["Lava Crucible", "LavaCrucible", "phase8_act"],
		["Glacier Abyss", "GlacierAbyss", "phase8_act"],
		["Titan Gravity", "TitanGravity", "phase8_act"],
	]:
		var act_id: String = str(pair[1])
		var route_cmd: String = str(pair[2])
		var b: Button = ui_theme.make_button(str(pair[0]), 10, (act_id == "ToggleWeightedShackles" and shackles) or (act_id == "ToggleBloodFurnaceOverdrive" and od_turns > 0), "jade")
		b.pressed.connect(func() -> void: _do_act(route_cmd, act_id, 0))
		tf.add_child(b)
	right_vbox.add_child(tf)

	var t_hdr: Label = ui_theme.make_label(10)
	t_hdr.text = "Yao-King Dharma Totem: %s  ·  Streak: %d/5" % [str(tx.get("dharma_totem_label", "None")), int(tx.get("over_temper_streak", 0))]
	t_hdr.add_theme_color_override("font_color", Color.html("#f0a888"))
	right_vbox.add_child(t_hdr)

	var tot_row := HFlowContainer.new()
	tot_row.add_theme_constant_override("h_separation", 4)
	tot_row.add_theme_constant_override("v_separation", 4)
	var cur_tot: String = str(tx.get("dharma_totem", "none"))
	for tp in [
		["Dragon-Elephant", "TotemDragonElephant", "dragon_elephant"],
		["Vajra Ape", "TotemVajraApe", "vajra_ape"],
		["White Tiger", "TotemWhiteTiger", "white_tiger"],
		["Basalt Tortoise", "TotemBasaltTortoise", "basalt_tortoise"],
	]:
		var act_t: String = str(tp[1])
		var tb: Button = ui_theme.make_button(str(tp[0]), 9, cur_tot == str(tp[2]), "jade")
		tb.pressed.connect(func() -> void: _do_act("phase8_act", act_t, 0))
		tot_row.add_child(tb)
	if bool(tx.get("has_severed_limb", false)) and tier >= 7:
		var rg: Button = ui_theme.make_button("Regrow Severed Limb (30 BV)", 9, true, "jade")
		rg.pressed.connect(func() -> void: _do_act("phase8_act", "RegrowSeveredLimb", 0))
		tot_row.add_child(rg)
	right_vbox.add_child(tot_row)

	if tier < 9:
		var can_bt: bool = bool(tx.get("can_breakthrough", false))
		var bbtn: Button = ui_theme.make_button("★ Body Realm Breakthrough (%d/%d)" % [cp, req], 11, can_bt, "jade")
		bbtn.pressed.connect(func() -> void: _do_act("ascension_act", "BreakthroughBodyRealm", 0))
		right_vbox.add_child(bbtn)
	elif is_rootless and utier < 4:
		var can_shatter: bool = bool(tx.get("can_shatter_ceiling", false))
		var ureq: int = int(tx.get("unbound_required", 7500))
		var next_lbl: String = str(tx.get("unbound_next_label", "Unbound Flesh"))
		var sbtn: Button = ui_theme.make_button("🔥 Shatter Mortal Body-God Ceiling -> %s (%d/%d)" % [next_lbl, cp, ureq], 11, can_shatter, "jade")
		sbtn.pressed.connect(func() -> void: _do_act("ascension_act", "ShatterRootlessCeiling", 0))
		right_vbox.add_child(sbtn)
	elif !is_rootless and utier == 0:
		var lock_l: Label = ui_theme.make_label(10)
		lock_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		lock_l.text = "Mortal Body-God ceiling reached. Only a pure Rootless mortal (No Spirit Root) can shatter past Tier 9 into Unbound Flesh I–IV."
		lock_l.add_theme_color_override("font_color", Color.html("#a3897f"))
		right_vbox.add_child(lock_l)

	if bool(tx.get("can_punch_thunder", false)):
		var pbtn: Button = ui_theme.make_button("⚡ Punch Ascension Sky-Thunder!", 11, true, "jade")
		pbtn.pressed.connect(func() -> void: _do_act("ascension_act", "PunchAscensionThunder", 0))
		right_vbox.add_child(pbtn)


func _build_soul_tab(d: Dictionary) -> void:
	var sl: Dictionary = d.get("soul", {})
	var xm: Dictionary = d.get("xinmo", {})
	var tier: int = int(sl.get("tier", 0))
	var exp_v: int = int(sl.get("exp", 0))
	var req: int = int(sl.get("required", 70))
	var force_v: int = int(sl.get("force", 0))
	var max_f: int = maxi(1, int(sl.get("max_force", 30)))
	var blades: int = int(sl.get("blades", 0))
	var sanity: int = int(d.get("sanity", 100))
	var hd: int = int(d.get("heart_demon", 0))
	var is_xm: bool = bool(d.get("is_xinmo", false))
	var in_ms: bool = bool(xm.get("in_mind_sea", false))

	var h: Label = ui_theme.make_label(14)
	h.text = "Pure Soul Sovereign: Tier %d / 6" % tier
	h.add_theme_color_override("font_color", Color.html("#dec8ff"))
	right_vbox.add_child(h)

	var e_bar: ProgressBar = ui_theme.make_bar(Color.html("#a87bf5"), 10, "jade")
	e_bar.max_value = maxi(1, req if req > 0 else 1)
	e_bar.value = req if req == 0 else mini(exp_v, req)
	right_vbox.add_child(e_bar)

	var el: Label = ui_theme.make_label(10)
	el.text = "Soul EXP: %d / %d  ·  Soul-Force: %d / %d" % [exp_v, req, force_v, max_f]
	el.add_theme_color_override("font_color", Color.html("#b9dfff"))
	right_vbox.add_child(el)

	var f_bar: ProgressBar = ui_theme.make_bar(Color.html("#5bd2eb"), 8, "jade")
	f_bar.max_value = max_f
	f_bar.value = mini(force_v, max_f)
	right_vbox.add_child(f_bar)

	var meta: Label = ui_theme.make_label(10)
	meta.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	meta.text = "Sanity: %d%% · Incense/Stones: %d · Blades: %d · Refine CD: %dt · Heart Demon: %d" % [
		sanity,
		int(sl.get("catalyst_count", 0)),
		blades,
		int(sl.get("refine_cd", 0)),
		hd,
	]
	meta.add_theme_color_override("font_color", Color.html("#a7bcc2"))
	right_vbox.add_child(meta)

	var shdr: Label = ui_theme.make_label(11)
	shdr.text = "Soul Contemplation (+bonus at Sanctum/Spirit Vein):"
	shdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(shdr)

	var srow := HFlowContainer.new()
	srow.add_theme_constant_override("h_separation", 4)
	srow.add_theme_constant_override("v_separation", 4)
	for spec in [["1 Turn", 1], ["1 Day", 96], ["7 Days", 672], ["Until Bottleneck", 2500]]:
		var b: Button = ui_theme.make_button(str(spec[0]), 10, false, "jade")
		var n: int = int(spec[1])
		b.pressed.connect(func() -> void: _do_act("cultivate_soul_chunk", "", n))
		srow.add_child(b)
	right_vbox.add_child(srow)

	if tier < 6 and bool(sl.get("can_breakthrough", false)):
		var bts: Button = ui_theme.make_button("★ Soul Sovereign Breakthrough (%d/%d)" % [exp_v, req], 11, true, "jade")
		bts.pressed.connect(func() -> void: _do_act("ascension_act", "BreakthroughSoulTier", 0))
		right_vbox.add_child(bts)

	var sevs: Array = sl.get("severings", [false, false, false])
	var act_trial: int = int(sl.get("active_severing_trial", 0))
	var s_done_cnt: int = int(bool(sevs[0])) + int(bool(sevs[1])) + int(bool(sevs[2]))
	var sv_hdr: Label = ui_theme.make_label(11)
	sv_hdr.text = "Three Soul-Severings (San Zhan): %d / 3 · Choice: %s" % [
		s_done_cnt,
		"Wang Qing (Ruthless)" if str(sl.get("severing_choice", "")) == "wang_qing" else ("You Qing (Passionate)" if str(sl.get("severing_choice", "")) == "you_qing" else "Pending"),
	]
	sv_hdr.add_theme_color_override("font_color", Color.html("#dec8ff"))
	right_vbox.add_child(sv_hdr)

	var sv_row := HFlowContainer.new()
	sv_row.add_theme_constant_override("h_separation", 4)
	sv_row.add_theme_constant_override("v_separation", 4)
	for stg in [1, 2, 3]:
		var done_s: bool = stg - 1 < sevs.size() and bool(sevs[stg - 1])
		var sb_lbl: String = "Severing %d: Done" % stg if done_s else ("Resolve S%d" % stg if act_trial == stg else "Begin Severing %d (T%d)" % [stg, stg + 3])
		var sb: Button = ui_theme.make_button(sb_lbl, 9, act_trial == stg, "jade")
		if done_s:
			sb.disabled = true
		elif act_trial == stg:
			if stg == 1:
				sb.pressed.connect(func() -> void: _do_act("phase8_act", "ResolveSevering1", 1))
			elif stg == 2:
				sb.pressed.connect(func() -> void: _do_act("phase8_act", "ResolveSevering2You", 2))
			else:
				sb.pressed.connect(func() -> void: _do_act("phase8_act", "ResolveSevering3", 3))
		else:
			var s_arg: int = stg
			sb.pressed.connect(func() -> void: _do_act("phase8_act", "BeginSevering", s_arg))
		sv_row.add_child(sb)
	if act_trial == 2:
		var wq: Button = ui_theme.make_button("S2: Wang Qing (Ruthless)", 9, false, "jade")
		wq.pressed.connect(func() -> void: _do_act("phase8_act", "ResolveSevering2Wang", 2))
		sv_row.add_child(wq)
	if bool(sl.get("fenshen_alive", false)):
		var gmode: bool = bool(sl.get("fenshen_guard_mode", false))
		var fg: Button = ui_theme.make_button("Fenshen: %s" % ("Meditate" if gmode else "Follow"), 9, true, "jade")
		fg.pressed.connect(func() -> void: _do_act("phase8_act", "ToggleFenshenOrder", 0))
		sv_row.add_child(fg)
	right_vbox.add_child(sv_row)

	var ahdr: Label = ui_theme.make_label(11)
	ahdr.text = "Grid-Real Soul Arts · Yin-Soul: %dt · Decoys: %d" % [int(sl.get("yin_soul_turns", 0)), int(sl.get("decoy_count", 0))]
	ahdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(ahdr)

	var sf := HFlowContainer.new()
	sf.add_theme_constant_override("h_separation", 4)
	sf.add_theme_constant_override("v_separation", 4)
	var yin_on: bool = int(sl.get("yin_soul_turns", 0)) > 0
	for pair in [
		["Refine Soul Sense", "RefineSoulSense", "ascension_act"],
		["Recall Yin-Soul" if yin_on else "Out-of-Body Yin-Soul", "ToggleOutOfBodyYinSoul", "phase8_act"],
		["Mirror Lotus Decoys", "SpawnMirrorLotusDecoys", "phase8_act"],
		["Illusion Domain", "CastIllusionDomain", "ascension_act"],
		["Conquer / Exit Mind-Sea" if in_ms else "Enter Mind-Sea Arena", "ConquerOrExitMindSea" if in_ms else "EnterMindSea", "ascension_act"],
	]:
		var act_id: String = str(pair[1])
		var route_cmd: String = str(pair[2])
		var b: Button = ui_theme.make_button(str(pair[0]), 10, act_id == "RefineSoulSense" or (yin_on and act_id == "ToggleOutOfBodyYinSoul") or (in_ms and act_id == "ConquerOrExitMindSea"), "jade")
		b.pressed.connect(func() -> void: _do_act(route_cmd, act_id, 0))
		sf.add_child(b)
	right_vbox.add_child(sf)

	var weps: Array = sl.get("carried_weapons", [])
	if !weps.is_empty():
		var whdr: Label = ui_theme.make_label(10)
		whdr.text = "Orbiting Spirit-Blade Ring (slot real carried weapons):"
		whdr.add_theme_color_override("font_color", Color.html("#8be4fa"))
		right_vbox.add_child(whdr)
		var wrow := HFlowContainer.new()
		wrow.add_theme_constant_override("h_separation", 4)
		wrow.add_theme_constant_override("v_separation", 4)
		for wv in weps:
			if wv is Dictionary:
				var wdict: Dictionary = wv
				var wsid: int = int(wdict.get("sid", 0))
				var is_b: bool = bool(wdict.get("bound", false))
				var wb: Button = ui_theme.make_button(("Unbind: " if is_b else "Bind: ") + str(wdict.get("name", "blade")), 9, is_b, "jade")
				wb.pressed.connect(func() -> void: _do_act("phase8_act", "UnbindSpiritBlade" if is_b else "BindSpiritBlade", wsid))
				wrow.add_child(wb)
		right_vbox.add_child(wrow)

	if is_xm or in_ms or hd >= 25:
		var xhdr: Label = ui_theme.make_label(11)
		xhdr.text = "Heart-Demon (Xinmo) · Host: %s · Erosion %d%% · Seeds %d/5" % [
			str(xm.get("host_name", "Unknown")),
			int(xm.get("erosion", 0)),
			int(xm.get("demon_seeds", 0)),
		]
		xhdr.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		xhdr.add_theme_color_override("font_color", Color.html("#ff8da1"))
		right_vbox.add_child(xhdr)

		var xf := HFlowContainer.new()
		xf.add_theme_constant_override("h_separation", 4)
		xf.add_theme_constant_override("v_separation", 4)
		for pair in [
			["Whisper Host Flaw", "WhisperHostFlaw"],
			["Maintain Masquerade", "MaintainMasquerade"],
			["Plant Demon-Seed", "PlantDemonSeed"],
			["Body-Hop Seed", "BodyHopDemonSeed"],
		]:
			var act_id: String = str(pair[1])
			var b: Button = ui_theme.make_button(str(pair[0]), 10, false, "jade")
			b.pressed.connect(func() -> void: _do_act("ascension_act", act_id, 0))
			xf.add_child(b)
		right_vbox.add_child(xf)


func _build_arts_tab(d: Dictionary) -> void:
	var forge: Dictionary = d.get("custom_arts_forge", {})
	var can_martial: bool = bool(forge.get("can_forge_martial", false))
	var can_method: bool = bool(forge.get("can_forge_method", false))
	var qi_cur: int = int(forge.get("qi_cur", int(d.get("qi", 0))))
	var qi_max: int = int(d.get("max_qi", qi_cur))
	var forge_cost: int = int(forge.get("forge_cost", 6))
	var revise_cost: int = int(forge.get("revise_cost", 5))
	var blank_slips: int = int(forge.get("blank_slips", 0))
	var art_kinds: Array = forge.get("art_kinds", [])
	var elements: Array = forge.get("elements", [])
	var daos: Array = forge.get("daos", [])
	var founded: Array = forge.get("founded", [])

	if _forge_dao.is_empty() and !daos.is_empty() and daos[0] is Dictionary:
		_forge_dao = str(daos[0].get("id", "sword"))

	var sel_dao: Dictionary = {}
	for dv in daos:
		if dv is Dictionary and str(dv.get("id", "")) == _forge_dao:
			sel_dao = dv
			break
	if sel_dao.is_empty() and !daos.is_empty() and daos[0] is Dictionary:
		sel_dao = daos[0]
		_forge_dao = str(sel_dao.get("id", "sword"))

	var sel_kind_label := "Martial Strike"
	var sel_requires_core := false
	for kv in art_kinds:
		if kv is Dictionary and str(kv.get("id", "")) == _forge_kind:
			sel_kind_label = str(kv.get("label", sel_kind_label))
			sel_requires_core = bool(kv.get("requires_core", false))
			break
	_forge_kind_label_cur = sel_kind_label
	_forge_cost_cur = forge_cost

	# 1. Custom Dao Art Synthesis Forge Card
	var fcard: PanelContainer = ui_theme.make_card("jade", 8, 8)
	fcard.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_vbox.add_child(fcard)

	var fv := VBoxContainer.new()
	fv.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	fv.add_theme_constant_override("separation", 5)
	fcard.add_child(fv)

	var fhdr := VBoxContainer.new()
	fhdr.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	fhdr.add_theme_constant_override("separation", 1)
	fv.add_child(fhdr)

	var ftitle: Label = ui_theme.make_label(13)
	ftitle.autowrap_mode = TextServer.AUTOWRAP_OFF
	ftitle.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	ftitle.text = "Custom Dao Art Synthesis"
	ftitle.add_theme_color_override("font_color", Color.html("#f2da8c"))
	fhdr.add_child(ftitle)

	var fmeta: Label = ui_theme.make_label(10)
	fmeta.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	fmeta.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	fmeta.text = "Qi: %d/%d · Foundation+ Martial · Core+ Scripture · Slips: %d" % [qi_cur, qi_max, blank_slips]
	fmeta.add_theme_color_override("font_color", Color.html("#8cdcd2"))
	fhdr.add_child(fmeta)

	var khdr: Label = ui_theme.make_label(10)
	khdr.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	khdr.text = "1. Art Form:"
	khdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	fv.add_child(khdr)

	var kflow := HFlowContainer.new()
	kflow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	kflow.add_theme_constant_override("h_separation", 4)
	kflow.add_theme_constant_override("v_separation", 4)
	for kv in art_kinds:
		if kv is Dictionary:
			var kid: String = str(kv.get("id", ""))
			var klbl: String = str(kv.get("label", kid))
			if bool(kv.get("requires_core", false)) and !can_method:
				klbl += " [Core+]"
			var kb: Button = ui_theme.make_button(klbl, 10, kid == _forge_kind, "jade")
			kb.focus_mode = Control.FOCUS_NONE
			kb.tooltip_text = str(kv.get("summary", ""))
			kb.pressed.connect(func() -> void:
				_release_forge_focus()
				_forge_kind = kid
				_last_raw_key = ""
				refresh()
			)
			kflow.add_child(kb)
	fv.add_child(kflow)

	var dhdr: Label = ui_theme.make_label(10)
	dhdr.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	dhdr.text = "2. Dao Path (sorted by comprehension):"
	dhdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	fv.add_child(dhdr)

	var dflow := HFlowContainer.new()
	dflow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	dflow.add_theme_constant_override("h_separation", 4)
	dflow.add_theme_constant_override("v_separation", 4)
	for dv in daos:
		if dv is Dictionary:
			var did: String = str(dv.get("id", ""))
			var dlbl: String = "%s (%d)" % [str(dv.get("short_label", did)), int(dv.get("points", 0))]
			var db: Button = ui_theme.make_button(dlbl, 10, did == _forge_dao, "jade")
			db.focus_mode = Control.FOCUS_NONE
			db.tooltip_text = str(dv.get("name", did))
			db.pressed.connect(func() -> void:
				_release_forge_focus()
				_forge_dao = did
				_last_raw_key = ""
				refresh()
			)
			dflow.add_child(db)
	fv.add_child(dflow)

	var ehdr: Label = ui_theme.make_label(10)
	ehdr.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	ehdr.text = "3. Five-Element Affinity:"
	ehdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	fv.add_child(ehdr)

	var eflow := HFlowContainer.new()
	eflow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	eflow.add_theme_constant_override("h_separation", 4)
	eflow.add_theme_constant_override("v_separation", 4)
	for ev in elements:
		if ev is Dictionary:
			var eid: String = str(ev.get("id", "auto"))
			var eb: Button = ui_theme.make_button(str(ev.get("label", eid)), 10, eid == _forge_element, "jade")
			eb.focus_mode = Control.FOCUS_NONE
			eb.pressed.connect(func() -> void:
				_release_forge_focus()
				_forge_element = eid
				_last_raw_key = ""
				refresh()
			)
			eflow.add_child(eb)
	fv.add_child(eflow)

	var nhdr: Label = ui_theme.make_label(10)
	nhdr.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	nhdr.text = "4. Custom Name (Optional):"
	nhdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	fv.add_child(nhdr)

	var nrow := HBoxContainer.new()
	nrow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	nrow.add_theme_constant_override("separation", 4)
	_forge_name_edit = LineEdit.new()
	ui_theme.style_input(_forge_name_edit, "jade")
	_forge_name_edit.placeholder_text = "Optional custom name (blank = auto)"
	_forge_name_edit.max_length = 40
	_forge_name_edit.text = _forge_name_text
	_forge_name_edit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_forge_name_edit.add_theme_font_size_override("font_size", ui_theme.scaled_font(11))
	_forge_name_edit.text_changed.connect(func(new_txt: String) -> void:
		_forge_name_text = new_txt
		if _forge_btn != null and is_instance_valid(_forge_btn):
			var disp := _forge_name_text.strip_edges()
			var label_target := disp if !disp.is_empty() else _forge_kind_label_cur
			_forge_btn.text = "★ Forge %s (-%d Qi)" % [label_target, _forge_cost_cur]
	)
	nrow.add_child(_forge_name_edit)

	var clr_btn: Button = ui_theme.make_button("Clear", 10, false, "jade")
	clr_btn.focus_mode = Control.FOCUS_NONE
	clr_btn.pressed.connect(func() -> void:
		_forge_name_text = ""
		if _forge_name_edit != null and is_instance_valid(_forge_name_edit):
			_forge_name_edit.text = ""
		if _forge_btn != null and is_instance_valid(_forge_btn):
			_forge_btn.text = "★ Forge %s (-%d Qi)" % [_forge_kind_label_cur, _forge_cost_cur]
	)
	nrow.add_child(clr_btn)
	fv.add_child(nrow)

	if !sel_dao.is_empty():
		var is_leap: bool = (_forge_kind == "footwork_leap")
		var p_grade: String = str(sel_dao.get("leap_grade" if is_leap else "base_grade", "mortal")).capitalize()
		var p_perf: int = int(sel_dao.get("leap_perfection" if is_leap else "base_perfection", 45))
		var p_flaws: int = int(sel_dao.get("leap_flaws" if is_leap else "base_flaws", 0))
		var flaw_txt: String = "Flawless" if p_flaws == 0 else ("%d Initial Flaw(s) (revisable)" % p_flaws)
		var fprev: Label = ui_theme.make_label(10)
		fprev.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		fprev.text = "Forecast: %s · %s-Grade (%d%% perfection) · %s" % [
			str(sel_dao.get("name", _forge_dao)),
			p_grade,
			p_perf,
			flaw_txt,
		]
		fprev.add_theme_color_override("font_color", Color.html("#6ee8c2") if p_flaws == 0 else Color.html("#f2c85b"))
		fv.add_child(fprev)

	var gate_ok: bool = can_method if sel_requires_core else can_martial
	if !gate_ok:
		var gl: Label = ui_theme.make_label(10)
		gl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		gl.text = "Requires Core Formation+ to found Cultivation Scriptures." if sel_requires_core else "Requires Foundation Establishment+ to forge Martial Arts."
		gl.add_theme_color_override("font_color", Color.html("#ffb46e"))
		fv.add_child(gl)

	var disp_target := _forge_name_text.strip_edges()
	var btn_target := disp_target if !disp_target.is_empty() else sel_kind_label
	_forge_btn = ui_theme.make_button("★ Forge %s (-%d Qi)" % [btn_target, forge_cost], 11, gate_ok and qi_cur >= forge_cost, "jade")
	_forge_btn.focus_mode = Control.FOCUS_NONE
	_forge_btn.custom_minimum_size = Vector2(0, 32)
	_forge_btn.pressed.connect(func() -> void:
		_release_forge_focus()
		var clean_name := _forge_name_text.replace("|", " ").strip_edges()
		var payload := "%s|%s|%s|%s" % [_forge_kind, _forge_dao, _forge_element, clean_name]
		_do_act("create_custom_art", payload, 0)
	)
	fv.add_child(_forge_btn)

	# 2. Founded Original Arts
	var fh: Label = ui_theme.make_label(12)
	fh.text = "Founded Original Arts (%d)" % founded.size()
	fh.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(fh)

	if founded.is_empty():
		var fel: Label = ui_theme.make_label(10)
		fel.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		fel.text = "(No original arts founded yet. Reach Foundation+ to forge Martial Arts, or Core Formation+ for Cultivation Scriptures.)"
		fel.add_theme_color_override("font_color", Color.html("#8da6ad"))
		right_vbox.add_child(fel)
	else:
		for av in founded:
			if av is Dictionary:
				var a: Dictionary = av
				var aid: String = str(a.get("id", ""))
				var is_m: bool = bool(a.get("is_method", false))
				var is_act: bool = bool(a.get("is_active_method", false))
				var flaws: Array = a.get("flaws", [])

				var acard: PanelContainer = ui_theme.make_card("jade", 8, 6)
				acard.size_flags_horizontal = Control.SIZE_EXPAND_FILL
				right_vbox.add_child(acard)
				var avb := VBoxContainer.new()
				avb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
				avb.add_theme_constant_override("separation", 3)
				acard.add_child(avb)

				var at: Label = ui_theme.make_label(11)
				at.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
				at.text = "%s  [%s · %s-Grade %d%%]%s" % [
					str(a.get("name", aid)),
					str(a.get("kind_label", "")),
					str(a.get("grade", "mortal")).capitalize(),
					int(a.get("perfection", 0)),
					" [Active]" if is_act else "",
				]
				at.add_theme_color_override("font_color", Color.html("#ffd97d") if is_act else Color.html("#f2f4f0"))
				avb.add_child(at)

				var af: Label = ui_theme.make_label(10)
				af.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
				if flaws.is_empty():
					af.text = "✓ Flawless Comprehension"
					af.add_theme_color_override("font_color", Color.html("#6ee8c2"))
				else:
					var fs_parts: Array = []
					for f_item in flaws:
						fs_parts.append(str(f_item))
					af.text = "Flaws: " + ", ".join(fs_parts)
					af.add_theme_color_override("font_color", Color.html("#ff9e85"))
				avb.add_child(af)

				var asum: Label = ui_theme.make_label(10)
				asum.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
				asum.text = str(a.get("summary", ""))
				asum.add_theme_color_override("font_color", Color.html("#8da6ad"))
				avb.add_child(asum)

				var arow := HFlowContainer.new()
				arow.add_theme_constant_override("h_separation", 4)
				arow.add_theme_constant_override("v_separation", 4)
				if is_m and !is_act:
					var ad_btn: Button = ui_theme.make_button("Adopt Scripture", 10, true, "jade")
					ad_btn.focus_mode = Control.FOCUS_NONE
					ad_btn.pressed.connect(func() -> void: _do_act("adopt_custom_method", aid, 0))
					arow.add_child(ad_btn)
				var rv_btn: Button = ui_theme.make_button("Revise (-%d Qi)" % revise_cost, 10, !flaws.is_empty() and qi_cur >= revise_cost, "jade")
				rv_btn.focus_mode = Control.FOCUS_NONE
				rv_btn.pressed.connect(func() -> void: _do_act("revise_custom_art", aid, 0))
				arow.add_child(rv_btn)
				var tr_btn: Button = ui_theme.make_button("Transcribe Jade Slip (%d blank)" % blank_slips, 10, blank_slips > 0, "jade")
				tr_btn.focus_mode = Control.FOCUS_NONE
				tr_btn.pressed.connect(func() -> void: _do_act("transcribe_custom_art", aid, 0))
				arow.add_child(tr_btn)
				avb.add_child(arow)

	# 3. Carried Scriptures & Cultivation Manuals
	var mh: Label = ui_theme.make_label(12)
	mh.text = "Carried Scriptures & Cultivation Manuals"
	mh.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(mh)

	var manuals: Array = d.get("manuals", [])
	if manuals.is_empty():
		var el: Label = ui_theme.make_label(10)
		el.text = "(No unstudied manuals carried in inventory.)"
		el.add_theme_color_override("font_color", Color.html("#8da6ad"))
		right_vbox.add_child(el)
	else:
		for man_v in manuals:
			if man_v is Dictionary:
				var man: Dictionary = man_v
				var sid: String = str(man.get("sid", 0))
				var b: Button = ui_theme.make_button("Study: " + str(man.get("name", "")), 10, false, "jade")
				b.focus_mode = Control.FOCUS_NONE
				b.alignment = HORIZONTAL_ALIGNMENT_LEFT
				b.pressed.connect(func() -> void: _do_act("use_manual", sid, 0))
				right_vbox.add_child(b)

	# 4. Slotted Techniques
	var th: Label = ui_theme.make_label(12)
	th.text = "Slotted Techniques"
	th.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(th)

	var techs: Array = d.get("techniques", [])
	for t_v in techs:
		if t_v is Dictionary:
			var t: Dictionary = t_v
			var tl: Label = ui_theme.make_label(10)
			tl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			var is_zero_qi: bool = bool(t.get("zero_qi", false))
			var is_ub: bool = bool(t.get("unbound_enhanced", false))
			var cost_tag: String = "0 Qi · Physical Art - World-Breaker!" if is_ub else ("0 Qi · Physical Martial Art" if is_zero_qi else "%d Qi" % int(t.get("qi_cost", 0)))
			tl.text = "[%d] %s (%s · %s) - %s" % [
				int(t.get("slot", 0)) + 1,
				str(t.get("name", "")),
				cost_tag,
				str(t.get("mastery", "")),
				str(t.get("description", "")),
			]
			if is_ub:
				tl.add_theme_color_override("font_color", Color.html("#ffd97d"))
			elif is_zero_qi:
				tl.add_theme_color_override("font_color", Color.html("#ffad85"))
			right_vbox.add_child(tl)
