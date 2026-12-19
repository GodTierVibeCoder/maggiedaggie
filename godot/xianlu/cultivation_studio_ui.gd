extends Control
class_name CultivationStudioUI
## Split-Pane Cultivation & 14-Meridian Studio (`v0.5.12`) + Centered Breakthrough &
## Sect Induction Ceremony Popup (`z_index = 48`).

signal action_performed(res: Dictionary)
signal custom_arts_requested()
signal closed()

class MeridianChart extends Control:
	var meridians: Array = []
	var qi_cap_pct := 100
	var theme_ref

	func _draw() -> void:
		var sz := size
		if sz.x < 40.0 or sz.y < 40.0:
			return
		var bg := Color(0.05, 0.08, 0.11, 0.92)
		draw_rect(Rect2(Vector2.ZERO, sz), bg, true)
		var cx := sz.x * 0.5
		# Minimalist jade-ink cultivator silhouette
		var sil := Color(0.20, 0.34, 0.36, 0.45)
		draw_circle(Vector2(cx, sz.y * 0.14), minf(sz.x, sz.y) * 0.075, sil)
		draw_rect(Rect2(cx - sz.x * 0.16, sz.y * 0.22, sz.x * 0.32, sz.y * 0.36), sil, true)
		draw_line(Vector2(cx - sz.x * 0.16, sz.y * 0.26), Vector2(cx - sz.x * 0.30, sz.y * 0.52), sil, 8.0)
		draw_line(Vector2(cx + sz.x * 0.16, sz.y * 0.26), Vector2(cx + sz.x * 0.30, sz.y * 0.52), sil, 8.0)
		draw_line(Vector2(cx - sz.x * 0.09, sz.y * 0.58), Vector2(cx - sz.x * 0.12, sz.y * 0.90), sil, 10.0)
		draw_line(Vector2(cx + sz.x * 0.09, sz.y * 0.58), Vector2(cx + sz.x * 0.12, sz.y * 0.90), sil, 10.0)
		# Central Qi vessel spine
		var center_col := Color(0.32, 0.85, 0.78, 0.55)
		draw_line(Vector2(cx, sz.y * 0.16), Vector2(cx, sz.y * 0.58), center_col, 2.0)

		for m in meridians:
			if !(m is Dictionary):
				continue
			var mx := float(m.get("x", 0.5)) * sz.x
			var my := float(m.get("y", 0.5)) * sz.y
			var cond := str(m.get("condition", "healthy"))
			var col := Color(0.34, 0.92, 0.72)
			if cond == "blocked":
				col = Color(0.95, 0.78, 0.30)
			elif cond == "damaged":
				col = Color(0.95, 0.45, 0.30)
			elif cond == "severed":
				col = Color(0.55, 0.18, 0.22)
			var is_dantian := str(m.get("kind", "")) == "dantian"
			var r := 9.0 if is_dantian else 5.5
			draw_line(Vector2(mx, my), Vector2(cx, sz.y * 0.56), Color(col.r, col.g, col.b, 0.28), 1.5)
			draw_circle(Vector2(mx, my), r + 2.5, Color(col.r, col.g, col.b, 0.24))
			draw_circle(Vector2(mx, my), r, col)

var ui_theme
var sim: XianluSim
var panel: PanelContainer
var title_lbl: Label
var meridian_chart: MeridianChart
var trib_bar: ProgressBar
var trib_lbl: Label
var tab_row: HBoxContainer
var right_scroll: ScrollContainer
var right_vbox: VBoxContainer
var feedback_lbl: Label

var active_tab := "qi"
var _tab_buttons: Dictionary = {}
var _last_data: Dictionary = {}
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1, -1)

# Centered Breakthrough / Sect Induction Scene Popup
var scene_panel: PanelContainer
var scene_badge_row: HFlowContainer
var scene_title_lbl: Label
var scene_sub_lbl: Label
var scene_flavor_lbl: Label
var scene_lines_vbox: VBoxContainer


func setup(p_theme, p_sim: XianluSim) -> void:
	ui_theme = p_theme
	sim = p_sim
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)
	z_index = 40
	visible = false
	_build_ui()
	_build_scene_popup()


func _build_ui() -> void:
	panel = ui_theme.make_panel(10, true)
	panel.mouse_filter = Control.MOUSE_FILTER_STOP
	panel.clip_contents = true
	panel.z_index = 40
	add_child(panel)

	var root := VBoxContainer.new()
	root.add_theme_constant_override("separation", 6)
	panel.add_child(root)

	var hdr := HBoxContainer.new()
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.gui_input.connect(_on_hdr_input)
	root.add_child(hdr)

	title_lbl = ui_theme.make_label(14)
	title_lbl.text = ui_theme.with_drag_grip("Cultivation & 14-Meridian Studio")
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	title_lbl.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	hdr.add_child(title_lbl)

	var close_btn: Button = ui_theme.make_button("✕ Close", 11, false)
	close_btn.pressed.connect(func() -> void:
		panel.visible = false
		if !scene_panel.visible:
			visible = false
		closed.emit()
	)
	hdr.add_child(close_btn)

	tab_row = HBoxContainer.new()
	tab_row.add_theme_constant_override("separation", 4)
	root.add_child(tab_row)
	for t in [["qi", "Qi & 14 Meridians"], ["arts", "Scriptures & Arts"], ["alt", "Ti Xiu & Pure Soul"]]:
		var tid: String = t[0]
		var tb: Button = ui_theme.make_button(str(t[1]), 10, tid == active_tab)
		tb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		tb.pressed.connect(func() -> void:
			active_tab = tid
			_update_tabs()
			refresh()
		)
		tab_row.add_child(tb)
		_tab_buttons[tid] = tb

	feedback_lbl = ui_theme.make_label(10)
	feedback_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	feedback_lbl.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
	root.add_child(feedback_lbl)

	var split := HBoxContainer.new()
	split.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_theme_constant_override("separation", 8)
	root.add_child(split)

	var left_col := VBoxContainer.new()
	left_col.size_flags_vertical = Control.SIZE_EXPAND_FILL
	left_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_col.size_flags_stretch_ratio = 0.36
	left_col.add_theme_constant_override("separation", 4)
	split.add_child(left_col)

	meridian_chart = MeridianChart.new()
	meridian_chart.theme_ref = ui_theme
	meridian_chart.size_flags_vertical = Control.SIZE_EXPAND_FILL
	meridian_chart.custom_minimum_size = Vector2(150, 140)
	left_col.add_child(meridian_chart)

	trib_lbl = ui_theme.make_label(10)
	trib_lbl.text = "Tribulation Readiness"
	trib_lbl.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	left_col.add_child(trib_lbl)

	trib_bar = ui_theme.make_bar(Color(0.32, 0.85, 0.72), 10)
	trib_bar.min_value = 0
	trib_bar.max_value = 100
	left_col.add_child(trib_bar)

	var rp: PanelContainer = ui_theme.make_panel(8, false)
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
	right_vbox.add_theme_constant_override("separation", 5)
	right_scroll.add_child(right_vbox)

	apply_layout()


func _build_scene_popup() -> void:
	scene_panel = ui_theme.make_panel(14, true)
	scene_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	scene_panel.clip_contents = true
	scene_panel.z_index = 48
	scene_panel.visible = false
	add_child(scene_panel)

	var vb := VBoxContainer.new()
	vb.add_theme_constant_override("separation", 6)
	scene_panel.add_child(vb)

	scene_badge_row = HFlowContainer.new()
	scene_badge_row.add_theme_constant_override("h_separation", 6)
	vb.add_child(scene_badge_row)

	scene_title_lbl = ui_theme.make_label(18)
	scene_title_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	scene_title_lbl.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	vb.add_child(scene_title_lbl)

	scene_sub_lbl = ui_theme.make_label(12)
	scene_sub_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	scene_sub_lbl.add_theme_color_override("font_color", Color(0.55, 0.90, 0.78))
	vb.add_child(scene_sub_lbl)

	scene_flavor_lbl = ui_theme.make_label(11)
	scene_flavor_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	scene_flavor_lbl.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
	vb.add_child(scene_flavor_lbl)

	scene_lines_vbox = VBoxContainer.new()
	scene_lines_vbox.add_theme_constant_override("separation", 3)
	vb.add_child(scene_lines_vbox)

	var ok_btn: Button = ui_theme.make_button("Continue on the Dao", 12, true)
	ok_btn.pressed.connect(func() -> void:
		scene_panel.visible = false
		if !panel.visible:
			visible = false
	)
	vb.add_child(ok_btn)


func show_scene_popup(scene: Dictionary) -> void:
	visible = true
	scene_panel.visible = true
	scene_title_lbl.text = str(scene.get("title", "Breakthrough"))
	scene_sub_lbl.text = str(scene.get("subtitle", ""))
	scene_flavor_lbl.text = str(scene.get("flavor", ""))
	for ch in scene_badge_row.get_children():
		ch.queue_free()
	for btxt in scene.get("badges", []):
		var bl: Label = ui_theme.make_label(10)
		bl.text = "[ %s ]" % str(btxt)
		bl.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
		scene_badge_row.add_child(bl)
	for ch in scene_lines_vbox.get_children():
		ch.queue_free()
	for line in scene.get("lines", []):
		var ll: Label = ui_theme.make_label(11)
		ll.text = "• " + str(line)
		ll.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		ll.add_theme_color_override("font_color", Color(0.75, 0.96, 0.78))
		scene_lines_vbox.add_child(ll)
	var vp := get_viewport_rect().size
	var pw := clampf(vp.x * 0.72, 340.0, 560.0)
	scene_panel.custom_minimum_size = Vector2(pw, 0)
	scene_panel.reset_size()
	scene_panel.position = Vector2((vp.x - pw) * 0.5, maxf(16.0, (vp.y - 260.0) * 0.45))


func _update_tabs() -> void:
	for tid in _tab_buttons.keys():
		var b: Button = _tab_buttons[tid]
		ui_theme.restyle_button(
			b,
			ui_theme.role("ui_background"),
			ui_theme.role("ui_panel"),
			ui_theme.role("ui_highlight"),
			ui_theme.role("ui_text"),
			ui_theme.role("ui_text_dim"),
			tid == active_tab
		)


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


func toggle_open() -> void:
	if panel.visible:
		panel.visible = false
		if !scene_panel.visible:
			visible = false
		closed.emit()
	else:
		open_panel()


func open_panel() -> void:
	visible = true
	panel.visible = true
	apply_layout()
	refresh()


func apply_layout() -> void:
	var vp := get_viewport_rect().size
	if vp.x <= 10.0 or vp.y <= 10.0:
		return
	var w := clampf(vp.x * 0.88, 520.0, 880.0)
	var h := clampf(vp.y * 0.84, 290.0, 600.0)
	w = minf(w, vp.x - 16.0)
	h = minf(h, vp.y - 16.0)
	panel.custom_minimum_size = Vector2(w, h)
	panel.size = Vector2(w, h)
	if _custom_pos.x >= 0.0:
		panel.position = Vector2(
			clampf(_custom_pos.x, 4.0, vp.x - w - 4.0),
			clampf(_custom_pos.y, 4.0, vp.y - h - 4.0)
		)
	else:
		panel.position = Vector2((vp.x - w) * 0.5, (vp.y - h) * 0.5)


func _do_act(act: String, arg_str: String, arg_i: int) -> void:
	if sim == null:
		return
	var raw: String = sim.cultivation_studio_action(act, arg_str, arg_i)
	var parsed = JSON.parse_string(raw)
	if parsed is Dictionary:
		var ok := bool(parsed.get("ok", false))
		feedback_lbl.text = str(parsed.get("message", ""))
		feedback_lbl.add_theme_color_override("font_color", Color(0.55, 0.92, 0.62) if ok else Color(0.95, 0.55, 0.45))
		action_performed.emit(parsed)
		if act == "open_custom_arts" and ok:
			panel.visible = false
			visible = false
			custom_arts_requested.emit()
			return
	refresh()


func refresh() -> void:
	if sim == null or !panel.visible:
		return
	var raw: String = sim.cultivation_studio_json()
	var parsed = JSON.parse_string(raw)
	if !(parsed is Dictionary) or !parsed.get("ok", false):
		return
	_last_data = parsed

	var bg_col: Color = ui_theme.role("ui_background")
	var hi_col: Color = ui_theme.role("ui_highlight")
	ui_theme.set_panel_bg(panel, Color(bg_col.r, bg_col.g, bg_col.b, 0.98), hi_col)
	if title_lbl != null:
		title_lbl.add_theme_color_override("font_color", hi_col)
	if trib_lbl != null:
		trib_lbl.add_theme_color_override("font_color", hi_col)
	_update_tabs()
	meridian_chart.meridians = parsed.get("meridians", [])
	meridian_chart.qi_cap_pct = int(parsed.get("qi_capacity_pct", 100))
	meridian_chart.queue_redraw()

	var tread := int(parsed.get("tribulation_readiness", 0))
	trib_bar.value = tread
	trib_lbl.text = "Tribulation Readiness: %d%% (Qi Flow %d%%)" % [tread, int(parsed.get("qi_capacity_pct", 100))]

	for ch in right_vbox.get_children():
		ch.queue_free()

	if active_tab == "qi":
		_build_qi_tab(parsed)
	elif active_tab == "arts":
		_build_arts_tab(parsed)
	else:
		_build_alt_tab(parsed)
	ui_theme.configure_touch_scroll(right_scroll)


func _build_qi_tab(d: Dictionary) -> void:
	var h: Label = ui_theme.make_label(14)
	h.text = str(d.get("stage_label", "Mortal"))
	h.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	right_vbox.add_child(h)

	var sub: Label = ui_theme.make_label(11)
	sub.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	sub.text = "Spirit Root: %s  |  Method: %s" % [str(d.get("spirit_root", "Unknown")), str(d.get("method", "None"))]
	right_vbox.add_child(sub)

	var gc := str(d.get("golden_core", ""))
	if !gc.is_empty():
		var gcl: Label = ui_theme.make_label(11)
		gcl.text = "Golden Core: " + gc
		gcl.add_theme_color_override("font_color", Color(0.96, 0.85, 0.40))
		right_vbox.add_child(gcl)

	var qbar: ProgressBar = ui_theme.make_bar(Color(0.26, 0.82, 0.86), 10)
	qbar.max_value = maxi(1, int(d.get("max_qi", 1)))
	qbar.value = int(d.get("qi", 0))
	right_vbox.add_child(qbar)

	var ql: Label = ui_theme.make_label(10)
	ql.text = "Qi: %d / %d   ·   Stage Progress: %d / %d" % [
		int(d.get("qi", 0)),
		int(d.get("max_qi", 0)),
		int(d.get("progress", 0)),
		int(d.get("progress_required", 1)),
	]
	right_vbox.add_child(ql)

	var mhdr: Label = ui_theme.make_label(11)
	mhdr.text = "Chunked Meditation (auto-stops on hostile or bottleneck):"
	mhdr.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	right_vbox.add_child(mhdr)

	var mrow := HFlowContainer.new()
	mrow.add_theme_constant_override("h_separation", 4)
	mrow.add_theme_constant_override("v_separation", 4)
	for spec in [["1 Turn", 1], ["1 Day", 96], ["7 Days", 672], ["Until Bottleneck", 2500]]:
		var b: Button = ui_theme.make_button(str(spec[0]), 10, false)
		var n := int(spec[1])
		b.pressed.connect(func() -> void: _do_act("meditate_chunk", "", n))
		mrow.add_child(b)
	right_vbox.add_child(mrow)

	if bool(d.get("can_breakthrough", false)):
		var chance := int(d.get("breakthrough_chance", 0))
		var bbtn: Button = ui_theme.make_button("★ Attempt Realm Breakthrough (%d%%)" % chance, 12, true)
		bbtn.pressed.connect(func() -> void: _do_act("breakthrough", "", 0))
		right_vbox.add_child(bbtn)

	var ml: Label = ui_theme.make_label(10)
	ml.text = "Meridian Status Legend: ● Teal=Healthy  ● Gold=Blocked  ● Red=Damaged"
	ml.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	ml.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
	right_vbox.add_child(ml)

	var mlist: Array = d.get("meridians", [])
	for m in mlist:
		if m is Dictionary and str(m.get("condition", "healthy")) != "healthy":
			var il: Label = ui_theme.make_label(10)
			il.text = "• %s: %s" % [str(m.get("name", "")), str(m.get("condition", "")).capitalize()]
			il.add_theme_color_override("font_color", Color(0.95, 0.60, 0.42))
			right_vbox.add_child(il)


func _build_arts_tab(d: Dictionary) -> void:
	var mh: Label = ui_theme.make_label(12)
	mh.text = "Carried Scriptures & Cultivation Manuals"
	mh.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	right_vbox.add_child(mh)

	var manuals: Array = d.get("manuals", [])
	if manuals.is_empty():
		var el: Label = ui_theme.make_label(10)
		el.text = "(No unstudied manuals carried in inventory.)"
		el.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
		right_vbox.add_child(el)
	else:
		for man in manuals:
			if man is Dictionary:
				var sid := str(man.get("sid", 0))
				var b: Button = ui_theme.make_button("Study: " + str(man.get("name", "")), 10, false)
				b.alignment = HORIZONTAL_ALIGNMENT_LEFT
				b.pressed.connect(func() -> void: _do_act("use_manual", sid, 0))
				right_vbox.add_child(b)

	var th: Label = ui_theme.make_label(12)
	th.text = "Slotted Techniques"
	th.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	right_vbox.add_child(th)

	var techs: Array = d.get("techniques", [])
	for t in techs:
		if t is Dictionary:
			var tl: Label = ui_theme.make_label(10)
			tl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			tl.text = "[%d] %s (%d Qi · %s) — %s" % [
				int(t.get("slot", 0)) + 1,
				str(t.get("name", "")),
				int(t.get("qi_cost", 0)),
				str(t.get("mastery", "")),
				str(t.get("description", "")),
			]
			right_vbox.add_child(tl)

	var ca_btn: Button = ui_theme.make_button("Open Custom Dao Art Synthesis ▸", 11, true)
	ca_btn.pressed.connect(func() -> void: _do_act("open_custom_arts", "", 0))
	right_vbox.add_child(ca_btn)


func _build_alt_tab(d: Dictionary) -> void:
	var tx: Dictionary = d.get("tixiu", {})
	var sl: Dictionary = d.get("soul", {})

	var th: Label = ui_theme.make_label(12)
	th.text = "Body Tempering (Ti Xiu): %s" % str(tx.get("realm", "Untempered"))
	th.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	right_vbox.add_child(th)

	var tinfo: Label = ui_theme.make_label(10)
	tinfo.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	tinfo.text = "Crucible %d/%d · Vitality %d/%d · Food/Cores: %d · Blood Bath Cats: %d · CD: %dt" % [
		int(tx.get("crucible", 0)),
		int(tx.get("required", 60)),
		int(tx.get("vitality", 0)),
		int(tx.get("max_vitality", 35)),
		int(tx.get("food_count", 0)),
		int(tx.get("bath_count", 0)),
		int(tx.get("temper_cd", 0)),
	]
	right_vbox.add_child(tinfo)

	var tf := HFlowContainer.new()
	tf.add_theme_constant_override("h_separation", 4)
	tf.add_theme_constant_override("v_separation", 3)
	for pair in [
		["Feast Beast Meat", "FeastBeastMeat"],
		["Boiling Blood Bath", "BoilingYaoBloodBath"],
		["Toggle Shackles", "ToggleWeightedShackles"],
		["Lava Crucible", "LavaCrucible"],
		["Glacier Abyss", "GlacierAbyss"],
		["Titan Gravity", "TitanGravity"],
		["Body Breakthrough", "BreakthroughBodyRealm"],
	]:
		var act_id := str(pair[1])
		var b: Button = ui_theme.make_button(str(pair[0]), 10, act_id == "BreakthroughBodyRealm")
		b.pressed.connect(func() -> void: _do_act("ascension_act", act_id, 0))
		tf.add_child(b)
	right_vbox.add_child(tf)

	var sh: Label = ui_theme.make_label(12)
	sh.text = "Pure Soul Sovereign: Tier %d/6" % int(sl.get("tier", 0))
	sh.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	right_vbox.add_child(sh)

	var sinfo: Label = ui_theme.make_label(10)
	sinfo.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	sinfo.text = "Soul EXP %d/%d · Force %d/%d · Incense/Stones: %d · CD: %dt" % [
		int(sl.get("exp", 0)),
		int(sl.get("required", 70)),
		int(sl.get("force", 0)),
		int(sl.get("max_force", 30)),
		int(sl.get("catalyst_count", 0)),
		int(sl.get("refine_cd", 0)),
	]
	right_vbox.add_child(sinfo)

	var sf := HFlowContainer.new()
	sf.add_theme_constant_override("h_separation", 4)
	sf.add_theme_constant_override("v_separation", 3)
	var rsb: Button = ui_theme.make_button("Refine Soul Sense", 10, true)
	rsb.pressed.connect(func() -> void: _do_act("ascension_act", "RefineSoulSense", 0))
	sf.add_child(rsb)
	var apb: Button = ui_theme.make_button("Astral Projection", 10, false)
	apb.pressed.connect(func() -> void: _do_act("ascension_act", "AstralNightProjection", 0))
	sf.add_child(apb)
	right_vbox.add_child(sf)
