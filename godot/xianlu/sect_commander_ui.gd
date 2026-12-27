class_name SectCommanderUI
extends Control
## Phase 13 (v0.5.30): Dedicated Sect Commander HUD + 5 Governance Windows + Direct Embody Pill.
## Replaces the solo protagonist top plaque & bottom technique bar while commanding the sect.
## Clicking "Control" on ANY disciple moves DirectPlayerControl into them cleanly.

signal action_performed(res: Dictionary)
signal open_architect_requested()

const JOB_CYCLE := ["cultivate", "farm_herbs", "refine_pills", "forge_gear", "paint_talismans", "maintain_formation", "guard", "teach"]
const WIN_TABS := [
	["roster", "1 Roster & Drama"],
	["peaks", "2 Architect & Peaks"],
	["gate", "3 Gate Intake"],
	["expeditions", "4 Expeditions"],
	["laws", "5 Laws & Treasury"],
]

var ui_theme
var sim: XianluSim
var is_touch_mode := false
var in_commander_mode := false
var _last_raw_key := ""
var _active_win := ""
var _switch_open := false
var _last_data := {}

var root_ctrl: Control
var cmd_top_bar: PanelContainer
var cmd_top_lbl: Label
var cmd_strip_panel: PanelContainer
var cmd_strip_vbox: VBoxContainer
var cmd_dock: PanelContainer
var gov_panel: Panel
var gov_title: Label
var gov_feedback: Label
var gov_body: VBoxContainer
var embody_pill: PanelContainer
var embody_lbl: Label
var switch_popup: PanelContainer
var switch_vbox: VBoxContainer


func setup(p_theme, p_sim: XianluSim) -> void:
	ui_theme = p_theme
	sim = p_sim
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	z_index = 2
	visible = false
	_build_ui()


func _build_ui() -> void:
	root_ctrl = Control.new()
	root_ctrl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	root_ctrl.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(root_ctrl)

	# 1. Commander Top Banner
	cmd_top_bar = ui_theme.make_panel(8, true, "vermilion")
	cmd_top_bar.mouse_filter = Control.MOUSE_FILTER_STOP
	root_ctrl.add_child(cmd_top_bar)
	var th := HBoxContainer.new()
	th.add_theme_constant_override("separation", 10)
	cmd_top_bar.add_child(th)
	cmd_top_lbl = ui_theme.make_label(11)
	cmd_top_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cmd_top_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	th.add_child(cmd_top_lbl)
	var ret_btn: Button = ui_theme.make_button("Return to Body (F6)", 10, true, "vermilion")
	ret_btn.focus_mode = Control.FOCUS_NONE
	ret_btn.pressed.connect(func() -> void:
		var ds: Array = _last_data.get("disciples", [])
		if not ds.is_empty():
			_do_act("embody", int(ds[0].get("sid", 0)), "")
		else:
			_do_act("return_commander", 0, "")
	)
	th.add_child(ret_btn)

	# 2. Left Collapsible Disciple Strip
	cmd_strip_panel = ui_theme.make_panel(6, false, "vermilion")
	cmd_strip_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	root_ctrl.add_child(cmd_strip_panel)
	var sscr := ScrollContainer.new()
	sscr.size_flags_vertical = Control.SIZE_EXPAND_FILL
	sscr.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sscr.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(sscr)
	cmd_strip_panel.add_child(sscr)
	cmd_strip_vbox = VBoxContainer.new()
	cmd_strip_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cmd_strip_vbox.add_theme_constant_override("separation", 4)
	sscr.add_child(cmd_strip_vbox)

	# 3. Bottom 5-Window Commander Dock
	cmd_dock = ui_theme.make_panel(6, true, "vermilion")
	cmd_dock.mouse_filter = Control.MOUSE_FILTER_STOP
	root_ctrl.add_child(cmd_dock)
	var dh := HFlowContainer.new()
	dh.add_theme_constant_override("h_separation", 4)
	dh.add_theme_constant_override("v_separation", 3)
	cmd_dock.add_child(dh)
	for wt in WIN_TABS:
		var wid := str(wt[0])
		var wb: Button = ui_theme.make_button(str(wt[1]), 10, false, "vermilion")
		wb.focus_mode = Control.FOCUS_NONE
		wb.pressed.connect(func() -> void:
			if _active_win == wid and gov_panel.visible:
				gov_panel.visible = false
				_active_win = ""
			else:
				_active_win = wid
				gov_panel.visible = true
				_rebuild_gov_panel()
		)
		dh.add_child(wb)

	# 4. Governance Modal Panel
	gov_panel = ui_theme.make_fixed_panel(10, true, "vermilion")
	gov_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	gov_panel.z_as_relative = false
	gov_panel.z_index = 42
	gov_panel.visible = false
	root_ctrl.add_child(gov_panel)
	var gvb := VBoxContainer.new()
	gvb.anchor_right = 1.0
	gvb.anchor_bottom = 1.0
	gvb.offset_left = 10.0
	gvb.offset_top = 8.0
	gvb.offset_right = -10.0
	gvb.offset_bottom = -8.0
	gvb.add_theme_constant_override("separation", 6)
	gov_panel.add_child(gvb)
	var ghdr := HBoxContainer.new()
	gvb.add_child(ghdr)
	gov_title = ui_theme.make_label(13)
	gov_title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	gov_title.add_theme_color_override("font_color", Color.html("#e6c36a"))
	ghdr.add_child(gov_title)
	var gclose: Button = ui_theme.make_button("✕ Close", 10, false, "vermilion")
	gclose.focus_mode = Control.FOCUS_NONE
	gclose.pressed.connect(func() -> void:
		gov_panel.visible = false
		_active_win = ""
	)
	ghdr.add_child(gclose)
	gov_feedback = ui_theme.make_label(10)
	gov_feedback.visible = false
	gvb.add_child(gov_feedback)
	var gscr := ScrollContainer.new()
	gscr.size_flags_vertical = Control.SIZE_EXPAND_FILL
	gscr.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(gscr)
	gvb.add_child(gscr)
	gov_body = VBoxContainer.new()
	gov_body.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	gov_body.add_theme_constant_override("separation", 6)
	gscr.add_child(gov_body)

	# 5. Embodied Control Pill (shown when controlling ANY disciple directly!)
	embody_pill = ui_theme.make_panel(6, true, "vermilion")
	embody_pill.mouse_filter = Control.MOUSE_FILTER_STOP
	embody_pill.visible = false
	root_ctrl.add_child(embody_pill)
	var eh := HBoxContainer.new()
	eh.add_theme_constant_override("separation", 6)
	embody_pill.add_child(eh)
	embody_lbl = ui_theme.make_label(10)
	embody_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	embody_lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	embody_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	embody_lbl.add_theme_color_override("font_color", Color.html("#f2d06b"))
	eh.add_child(embody_lbl)
	var cmd_b: Button = ui_theme.make_button("Sect Commander (F6)", 9, true, "vermilion")
	cmd_b.focus_mode = Control.FOCUS_NONE
	cmd_b.pressed.connect(func() -> void: _do_act("return_commander", 0, ""))
	eh.add_child(cmd_b)
	var sw_b: Button = ui_theme.make_button("Switch Member", 9, false, "vermilion")
	sw_b.focus_mode = Control.FOCUS_NONE
	sw_b.pressed.connect(func() -> void:
		_switch_open = not _switch_open
		switch_popup.visible = _switch_open
		_rebuild_switch_popup()
	)
	eh.add_child(sw_b)

	switch_popup = ui_theme.make_panel(6, true, "vermilion")
	switch_popup.mouse_filter = Control.MOUSE_FILTER_STOP
	switch_popup.z_as_relative = false
	switch_popup.z_index = 43
	switch_popup.visible = false
	root_ctrl.add_child(switch_popup)
	switch_vbox = VBoxContainer.new()
	switch_vbox.add_theme_constant_override("separation", 4)
	switch_popup.add_child(switch_vbox)

	apply_layout()


func apply_layout() -> void:
	if root_ctrl == null:
		return
	var vp := get_viewport().get_visible_rect().size
	var is_cmp := is_touch_mode or vp.x < 920.0 or vp.y < 500.0
	var top_right_margin := 260.0 if vp.x >= 960.0 else 20.0
	cmd_top_bar.position = Vector2(10, 8)
	cmd_top_bar.size = Vector2(maxf(280.0, vp.x - top_right_margin), 44.0)
	cmd_strip_panel.position = Vector2(10, 58)
	cmd_strip_panel.size = Vector2(188.0 if is_cmp else 232.0, clampf(vp.y - (120.0 if is_cmp else 190.0), 110.0, 430.0))
	var dw := minf(640.0, vp.x - 20.0)
	var dock_x := (vp.x - dw - 14.0) if vp.x >= 1180.0 else maxf(10.0, (vp.x - dw) * 0.5)
	dock_x = clampf(dock_x, 10.0, maxf(10.0, vp.x - dw - 10.0))
	var dh := 48.0 if is_cmp else 40.0
	cmd_dock.position = Vector2(dock_x, vp.y - dh - 10.0)
	cmd_dock.size = Vector2(dw, dh)
	var gw := (vp.x - 16.0) if is_cmp else clampf(vp.x - 160.0, 460.0, 820.0)
	var gh := (vp.y - 16.0) if is_cmp else clampf(vp.y - 150.0, 280.0, 490.0)
	gov_panel.position = Vector2(maxf(8.0, (vp.x - gw) * 0.5), maxf(8.0 if is_cmp else 58.0, (vp.y - gh) * 0.5))
	gov_panel.size = Vector2(gw, gh)
	var ew := minf(420.0, vp.x - 20.0)
	embody_pill.position = Vector2(maxf(10.0, (vp.x - ew) * 0.5), 8.0)
	embody_pill.size = Vector2(ew, 32.0)
	switch_popup.position = Vector2(clampf(embody_pill.position.x + 80.0, 8.0, maxf(8.0, vp.x - 288.0)), 44.0)
	switch_popup.size = Vector2(minf(280.0, vp.x - 16.0), minf(200.0, vp.y - 54.0))


func _do_act(act: String, arg1: int, arg2: String) -> void:
	if sim == null:
		return
	var raw: String = sim.sect_commander_action(act, arg1, arg2)
	var parsed: Variant = JSON.parse_string(raw)
	if parsed is Dictionary:
		var msg := str(parsed.get("message", ""))
		if msg != "" and gov_feedback != null:
			gov_feedback.text = msg
			gov_feedback.add_theme_color_override("font_color", Color.html("#8ee8c8") if bool(parsed.get("ok", false)) else Color.html("#ff8e86"))
			gov_feedback.visible = true
		action_performed.emit(parsed)
	_last_raw_key = ""
	sync_state(true)


func sync_state(is_playing: bool) -> bool:
	if not is_playing or sim == null:
		visible = false
		in_commander_mode = false
		return false
	var raw: String = sim.sect_commander_json()
	if raw == _last_raw_key:
		return in_commander_mode
	var parsed: Variant = JSON.parse_string(raw)
	if not (parsed is Dictionary) or not bool(parsed.get("founded", false)):
		visible = false
		in_commander_mode = false
		return false
	_last_data = parsed
	visible = true
	in_commander_mode = bool(parsed.get("in_commander_mode", false))
	var emb_sid := int(parsed.get("embodied_sid", 0))

	cmd_top_bar.visible = in_commander_mode
	cmd_strip_panel.visible = in_commander_mode
	cmd_dock.visible = in_commander_mode
	if not in_commander_mode:
		gov_panel.visible = false
		_active_win = ""
	embody_pill.visible = (not in_commander_mode and emb_sid > 0)
	if not embody_pill.visible:
		_switch_open = false
		switch_popup.visible = false

	if raw == _last_raw_key:
		return in_commander_mode
	_last_raw_key = raw

	if in_commander_mode:
		var raid := "  [RAID ALERT!]" if bool(parsed.get("war_active", false)) else ""
		cmd_top_lbl.text = "%s · Prestige %d · Stones %d · Herbs %d · Pills %d · Ore %d · Tal %d · Array %d%% · FS %s · %d Disciples%s" % [
			str(parsed.get("name", "Sect")),
			int(parsed.get("prestige", 0)),
			int(parsed.get("spirit_stones", 0)),
			int(parsed.get("herb_stock", 0)),
			int(parsed.get("pill_stock", 0)),
			int(parsed.get("ore_stock", 0)),
			int(parsed.get("talisman_stock", 0)),
			int(parsed.get("array_integrity", 0)),
			str(parsed.get("feng_shui", "B")),
			(parsed.get("disciples", []) as Array).size(),
			raid,
		]
		_rebuild_strip(parsed)
		if gov_panel.visible:
			_rebuild_gov_panel()
	elif emb_sid > 0:
		embody_lbl.text = "Controlling: %s (%s)" % [str(parsed.get("embodied_name", "Disciple")), str(parsed.get("embodied_rank", "Member"))]
		if _switch_open:
			_rebuild_switch_popup()
	return in_commander_mode


func _rebuild_strip(d: Dictionary) -> void:
	for c in cmd_strip_vbox.get_children():
		cmd_strip_vbox.remove_child(c)
		c.queue_free()
	var hdr: Label = ui_theme.make_label(11)
	hdr.text = "Sect Roster (Click to Embody)"
	hdr.add_theme_color_override("font_color", Color.html("#e6c36a"))
	cmd_strip_vbox.add_child(hdr)
	for disc in d.get("disciples", []):
		var sid := int(disc.get("sid", 0))
		var card: PanelContainer = ui_theme.make_card("vermilion", 6, 5)
		cmd_strip_vbox.add_child(card)
		var vb := VBoxContainer.new()
		vb.add_theme_constant_override("separation", 2)
		card.add_child(vb)
		var nl: Label = ui_theme.make_label(10)
		nl.text = "%s · Mood %d" % [str(disc.get("name", "")), int(disc.get("mood", 70))]
		vb.add_child(nl)
		var sl: Label = ui_theme.make_label(9)
		sl.text = "%s · %s" % [str(disc.get("rank", "")), str(disc.get("job", ""))]
		sl.add_theme_color_override("font_color", Color.html("#98e0a8"))
		vb.add_child(sl)
		var br := HBoxContainer.new()
		br.add_theme_constant_override("separation", 3)
		vb.add_child(br)
		var cb: Button = ui_theme.make_button("Control", 9, true, "vermilion")
		cb.focus_mode = Control.FOCUS_NONE
		cb.pressed.connect(func() -> void: _do_act("embody", sid, ""))
		br.add_child(cb)
		var jb: Button = ui_theme.make_button("Next Job", 9, false, "vermilion")
		jb.focus_mode = Control.FOCUS_NONE
		var cur_j := str(disc.get("job", "Cultivate")).to_lower().replace(" ", "_")
		var j_idx := JOB_CYCLE.find(cur_j)
		var nxt_j: String = JOB_CYCLE[(j_idx + 1) % JOB_CYCLE.size()]
		jb.pressed.connect(func() -> void: _do_act("set_job", sid, nxt_j))
		br.add_child(jb)


func _rebuild_switch_popup() -> void:
	for c in switch_vbox.get_children():
		switch_vbox.remove_child(c)
		c.queue_free()
	var hl: Label = ui_theme.make_label(10)
	hl.text = "Embody Any Sect Member:"
	hl.add_theme_color_override("font_color", Color.html("#e6c36a"))
	switch_vbox.add_child(hl)
	for disc in _last_data.get("disciples", []):
		var sid := int(disc.get("sid", 0))
		var b: Button = ui_theme.make_button("%s (%s)" % [str(disc.get("name", "")), str(disc.get("rank", ""))], 10, false, "vermilion")
		b.focus_mode = Control.FOCUS_NONE
		b.pressed.connect(func() -> void:
			_switch_open = false
			switch_popup.visible = false
			_do_act("embody", sid, "")
		)
		switch_vbox.add_child(b)


func _rebuild_gov_panel() -> void:
	for c in gov_body.get_children():
		gov_body.remove_child(c)
		c.queue_free()
	var d := _last_data
	match _active_win:
		"roster":
			gov_title.text = "Sect Roster, Promotions & Internal Drama"
			for disc in d.get("disciples", []):
				var sid := int(disc.get("sid", 0))
				var row := HBoxContainer.new()
				row.add_theme_constant_override("separation", 6)
				var l: Label = ui_theme.make_label(10)
				l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
				l.text = "%s (%s) · %s · Loyalty %d · Mood %d" % [str(disc.get("name", "")), str(disc.get("rank", "")), str(disc.get("job", "")), int(disc.get("loyalty", 0)), int(disc.get("mood", 70))]
				row.add_child(l)
				var pb: Button = ui_theme.make_button("Promote", 9, false, "vermilion")
				pb.pressed.connect(func() -> void: _do_act("promote", sid, ""))
				row.add_child(pb)
				var eb: Button = ui_theme.make_button("Control", 9, true, "vermilion")
				eb.pressed.connect(func() -> void: _do_act("embody", sid, ""))
				row.add_child(eb)
				gov_body.add_child(row)
			var drs: Array = d.get("drama_events", [])
			if not drs.is_empty():
				for ev in drs:
					var eid := int(ev.get("id", 0))
					var el: Label = ui_theme.make_label(10)
					el.text = "◆ %s: %s" % [str(ev.get("kind", "")), str(ev.get("summary", ""))]
					el.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
					gov_body.add_child(el)
					var cr := HBoxContainer.new()
					var cs: Array = ev.get("choices", [])
					for ci in cs.size():
						var cidx := ci
						var cb: Button = ui_theme.make_button(str(cs[ci]), 9, ci == 0, "vermilion")
						cb.pressed.connect(func() -> void: _do_act("resolve_drama", eid, str(cidx)))
						cr.add_child(cb)
					gov_body.add_child(cr)
		"peaks":
			gov_title.text = "Architect Mode & Multi-Tile Peak Specializations"
			var ab: Button = ui_theme.make_button("Open Dongfu Architect Brush Palette (F9)", 11, true, "vermilion")
			ab.pressed.connect(func() -> void: open_architect_requested.emit())
			gov_body.add_child(ab)
			var pr := HFlowContainer.new()
			for role in ["Sword Peak", "Alchemy Peak", "Array Peak", "Scripture Peak", "Beast Peak"]:
				var rname := str(role)
				var rb: Button = ui_theme.make_button("Set Current Tile: " + rname, 10, false, "vermilion")
				rb.pressed.connect(func() -> void: _do_act("set_peak_spec", 0, rname))
				pr.add_child(rb)
			gov_body.add_child(pr)
			for ps in d.get("peak_specs", []):
				var pl: Label = ui_theme.make_label(10)
				pl.text = "• Sector [%d,%d]: %s" % [int(ps.get("x", 0)), int(ps.get("y", 0)), str(ps.get("role", ""))]
				gov_body.add_child(pl)
		"gate":
			gov_title.text = "Mountain Gate Intake & Spy Detection"
			var rfb: Button = ui_theme.make_button("Call Fresh Applicants", 10, false, "vermilion")
			rfb.pressed.connect(func() -> void: _do_act("refresh_gate", 0, ""))
			gov_body.add_child(rfb)
			for ap in d.get("applicants", []):
				var aid := int(ap.get("id", 0))
				var tag := " [RIVAL SPY!]" if (bool(ap.get("spy_revealed", false)) and bool(ap.get("is_rival_spy", false))) else (" [Verified Clean]" if bool(ap.get("spy_revealed", false)) else "")
				var al: Label = ui_theme.make_label(10)
				al.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
				al.text = "%s · Talent %d · %s · %s%s\n%s" % [str(ap.get("name", "")), int(ap.get("talent_score", 0)), str(ap.get("root_label", "")), str(ap.get("realm_label", "")), tag, str(ap.get("bio", ""))]
				gov_body.add_child(al)
				var ar := HBoxContainer.new()
				var ib: Button = ui_theme.make_button("Probe Background", 9, false, "vermilion")
				ib.pressed.connect(func() -> void: _do_act("inspect_applicant", aid, ""))
				ar.add_child(ib)
				var rb: Button = ui_theme.make_button("Recruit", 9, true, "vermilion")
				rb.pressed.connect(func() -> void: _do_act("recruit_applicant", aid, ""))
				ar.add_child(rb)
				var db: Button = ui_theme.make_button("Turn Away", 9, false, "vermilion")
				db.pressed.connect(func() -> void: _do_act("reject_applicant", aid, ""))
				ar.add_child(db)
				gov_body.add_child(ar)
		"expeditions":
			gov_title.text = "Overworld Disciple Expeditions"
			var er := HFlowContainer.new()
			for m in [[0, "Mine Jade-Vein Quarry (3d)"], [1, "Harvest Spirit-Herb Valley (3d)"], [2, "Sweep Black-Wind Outpost (4d)"]]:
				var mid := int(m[0])
				var mb: Button = ui_theme.make_button("Dispatch: " + str(m[1]), 10, true, "vermilion")
				mb.pressed.connect(func() -> void: _do_act("launch_expedition", mid, ""))
				er.add_child(mb)
			gov_body.add_child(er)
			for ex in d.get("expeditions", []):
				var xl: Label = ui_theme.make_label(10)
				xl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
				xl.text = "• %s (%s) · %s · %s" % [str(ex.get("target_name", "")), str(ex.get("mission_kind", "")), "DONE" if bool(ex.get("completed", false)) else "Active", str(ex.get("report", ""))]
				gov_body.add_child(xl)
		"laws":
			gov_title.text = "Sect Laws, Stipends & Mountain Gate Lockdown"
			var dl: Label = ui_theme.make_label(10)
			dl.text = "Current Doctrine: %s · Stipend Level: %d · Gate: %s" % [str(d.get("doctrine_label", "")), int(d.get("stipend_level", 1)), "SEALED" if bool(d.get("gate_locked", false)) else "OPEN"]
			gov_body.add_child(dl)
			var dr := HBoxContainer.new()
			for doc in [["righteous", "Righteous"], ["pragmatic", "Pragmatic"], ["demonic", "Demonic"]]:
				var dk := str(doc[0])
				var db: Button = ui_theme.make_button(str(doc[1]), 10, str(d.get("doctrine", "")) == dk, "vermilion")
				db.pressed.connect(func() -> void: _do_act("set_doctrine", 0, dk))
				dr.add_child(db)
			gov_body.add_child(dr)
			var sr := HBoxContainer.new()
			for st in [[0, "Austere Stipend"], [1, "Standard Stipend"], [2, "Generous Stipend"]]:
				var sv := int(st[0])
				var sb: Button = ui_theme.make_button(str(st[1]), 10, int(d.get("stipend_level", 1)) == sv, "vermilion")
				sb.pressed.connect(func() -> void: _do_act("set_stipend", sv, ""))
				sr.add_child(sb)
			gov_body.add_child(sr)
			var gb: Button = ui_theme.make_button("Toggle Mountain Gate Seal", 10, bool(d.get("gate_locked", false)), "vermilion")
			gb.pressed.connect(func() -> void: _do_act("toggle_gate_lock", 0, ""))
			gov_body.add_child(gb)
