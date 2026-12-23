extends Control
class_name DeathContinuityUI
## Phase 3 (v0.5.30): Responsive 4-Path Death Screen & Ten-Hall Diyu Trial Entry.
## Works on both Desktop (1280x720+) and Mobile (800x360), including Permadeath!

signal state_changed(msg: String)
signal open_same_world_wizard(skip_years: int)
signal load_quicksave_requested()
signal return_to_title_requested()

var ui_theme
var sim: XianluSim
var dim_rect: ColorRect
var panel: Panel
var title_lbl: Label
var summary_lbl: Label
var status_lbl: Label
var diyu_box: VBoxContainer
var fate_box: VBoxContainer
var weapon_row: HFlowContainer
var diyu_enter_btn: Button
var diyu_note_lbl: Label
var heirs_box: VBoxContainer
var skip_row: HBoxContainer
var meng_po_btn: Button
var new_wanderer_btn: Button
var load_btn: Button
var title_btn: Button

var _selected_weapon := "spectral_jian"
var _selected_skip := 0
var _last_key := ""


func setup(p_theme, p_sim: XianluSim) -> void:
	ui_theme = p_theme
	sim = p_sim
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)
	z_index = 90
	visible = false
	_build_ui()


func _build_ui() -> void:
	var dim := ColorRect.new()
	dim.color = Color(0.02, 0.03, 0.05, 0.78)
	dim.set_anchors_preset(Control.PRESET_FULL_RECT)
	dim.mouse_filter = Control.MOUSE_FILTER_STOP
	add_child(dim)
	dim_rect = dim

	panel = ui_theme.make_fixed_panel(14, true, "obsidian")
	panel.mouse_filter = Control.MOUSE_FILTER_STOP
	panel.clip_contents = true
	add_child(panel)

	var root := VBoxContainer.new()
	root.anchor_left = 0.0
	root.anchor_top = 0.0
	root.anchor_right = 1.0
	root.anchor_bottom = 1.0
	root.offset_left = 14.0
	root.offset_top = 12.0
	root.offset_right = -14.0
	root.offset_bottom = -12.0
	root.add_theme_constant_override("separation", 8)
	panel.add_child(root)

	title_lbl = ui_theme.make_label(26)
	title_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	title_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	title_lbl.text = "YOU HAVE FALLEN"
	root.add_child(title_lbl)

	summary_lbl = ui_theme.make_label(12)
	summary_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	summary_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	root.add_child(summary_lbl)

	status_lbl = ui_theme.make_label(11)
	status_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	status_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	status_lbl.add_theme_color_override("font_color", Color("#ffe38a"))
	root.add_child(status_lbl)

	var scroll := ScrollContainer.new()
	scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(scroll)
	root.add_child(scroll)

	var cols := HBoxContainer.new()
	cols.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cols.add_theme_constant_override("separation", 12)
	scroll.add_child(cols)

	# Left Column: Defy the Underworld (Playable 3-Room Ten-Hall Diyu Trial)
	var left_pan: PanelContainer = ui_theme.make_card("obsidian", 10, 10)
	left_pan.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cols.add_child(left_pan)
	diyu_box = VBoxContainer.new()
	diyu_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	diyu_box.add_theme_constant_override("separation", 6)
	left_pan.add_child(diyu_box)

	var d_hdr: Label = ui_theme.make_label(16)
	d_hdr.text = "⚔ Defy Diyu, Refuse Meng Po's Bowl"
	d_hdr.add_theme_color_override("font_color", Color("#76f2d8"))
	diyu_box.add_child(d_hdr)

	diyu_note_lbl = ui_theme.make_label(11)
	diyu_note_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	diyu_box.add_child(diyu_note_lbl)

	var w_lbl: Label = ui_theme.make_label(11)
	w_lbl.text = "Choose 1 Spectral Starter Weapon (dissolves on return):"
	w_lbl.add_theme_color_override("font_color", Color("#f2c85b"))
	diyu_box.add_child(w_lbl)

	weapon_row = HFlowContainer.new()
	weapon_row.add_theme_constant_override("h_separation", 5)
	weapon_row.add_theme_constant_override("v_separation", 5)
	diyu_box.add_child(weapon_row)

	diyu_enter_btn = ui_theme.make_button("⚔ March Into Yellow Springs (3-Room Trial)", 13, true, "obsidian")
	diyu_enter_btn.focus_mode = Control.FOCUS_NONE
	diyu_enter_btn.pressed.connect(func() -> void:
		if sim == null:
			return
		var parsed: Variant = JSON.parse_string(sim.death_continuity_act("enter_diyu", _selected_weapon))
		if parsed is Dictionary:
			status_lbl.text = str(parsed.get("message", ""))
			if bool(parsed.get("ok", false)):
				_last_key = ""
				visible = false
				state_changed.emit(status_lbl.text)
	)
	diyu_box.add_child(diyu_enter_btn)

	# Right Column: Accept Fate (3 Same-World Paths)
	var right_pan: PanelContainer = ui_theme.make_card("obsidian", 10, 10)
	right_pan.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cols.add_child(right_pan)
	fate_box = VBoxContainer.new()
	fate_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	fate_box.add_theme_constant_override("separation", 6)
	right_pan.add_child(fate_box)

	var f_hdr: Label = ui_theme.make_label(16)
	f_hdr.text = "☯ Accept Fate, Continue in This World"
	f_hdr.add_theme_color_override("font_color", Color("#f2c85b"))
	fate_box.add_child(f_hdr)

	var h_lbl: Label = ui_theme.make_label(11)
	h_lbl.text = "1. Succeed as Living Heir / Sworn Kin:"
	fate_box.add_child(h_lbl)
	heirs_box = VBoxContainer.new()
	heirs_box.add_theme_constant_override("separation", 4)
	fate_box.add_child(heirs_box)

	fate_box.add_child(HSeparator.new())

	meng_po_btn = ui_theme.make_button("2. Drink Meng Po's Soup (Reincarnate Age 16)", 12, false, "obsidian")
	meng_po_btn.focus_mode = Control.FOCUS_NONE
	meng_po_btn.pressed.connect(func() -> void:
		if sim == null:
			return
		var parsed: Variant = JSON.parse_string(sim.death_continuity_act("drink_meng_po", ""))
		if parsed is Dictionary:
			status_lbl.text = str(parsed.get("message", ""))
			if bool(parsed.get("ok", false)):
				_last_key = ""
				visible = false
				state_changed.emit(status_lbl.text)
	)
	fate_box.add_child(meng_po_btn)

	fate_box.add_child(HSeparator.new())

	var nw_lbl: Label = ui_theme.make_label(11)
	nw_lbl.text = "3. New Wanderer in This Same World (Grave & Loot Persist):"
	fate_box.add_child(nw_lbl)
	skip_row = HBoxContainer.new()
	skip_row.add_theme_constant_override("separation", 6)
	fate_box.add_child(skip_row)
	for yrs in [0, 5, 20]:
		var yv: int = yrs
		var sb: Button = ui_theme.make_button("+%d Yr" % yv, 11, yv == _selected_skip, "obsidian")
		sb.focus_mode = Control.FOCUS_NONE
		sb.pressed.connect(func() -> void:
			_selected_skip = yv
			_last_key = ""
			refresh()
		)
		skip_row.add_child(sb)

	new_wanderer_btn = ui_theme.make_button("Create New Wanderer (Same World) →", 12, true, "obsidian")
	new_wanderer_btn.focus_mode = Control.FOCUS_NONE
	new_wanderer_btn.pressed.connect(func() -> void:
		visible = false
		open_same_world_wizard.emit(_selected_skip)
	)
	fate_box.add_child(new_wanderer_btn)

	# Footer bar
	var ftr := HBoxContainer.new()
	ftr.alignment = BoxContainer.ALIGNMENT_CENTER
	ftr.add_theme_constant_override("separation", 12)
	root.add_child(ftr)

	load_btn = ui_theme.make_button("Load Quicksave (F3)", 12, false, "obsidian")
	load_btn.focus_mode = Control.FOCUS_NONE
	load_btn.pressed.connect(func() -> void: load_quicksave_requested.emit())
	ftr.add_child(load_btn)

	title_btn = ui_theme.make_button("Return to Title Screen", 12, false, "obsidian")
	title_btn.focus_mode = Control.FOCUS_NONE
	title_btn.pressed.connect(func() -> void: return_to_title_requested.emit())
	ftr.add_child(title_btn)


func apply_layout() -> void:
	if panel == null:
		return
	var vp: Vector2 = get_viewport_rect().size
	size = vp
	if dim_rect != null:
		dim_rect.position = Vector2.ZERO
		dim_rect.size = vp
	var is_cmp := vp.x <= 860.0 or vp.y <= 440.0
	var pw := minf(vp.x - 24.0, 960.0 if not is_cmp else vp.x - 12.0)
	var ph := minf(vp.y - 24.0, 560.0 if not is_cmp else vp.y - 14.0)
	panel.size = Vector2(pw, ph)
	panel.position = ((vp - panel.size) * 0.5).floor()


func refresh() -> void:
	if sim == null:
		return
	var raw: String = sim.death_continuity_json()
	var key := "%s|%s|%d" % [raw, _selected_weapon, _selected_skip]
	if key == _last_key:
		return
	_last_key = key
	var parsed: Variant = JSON.parse_string(raw)
	if not (parsed is Dictionary) or not bool((parsed as Dictionary).get("active", false)):
		visible = false
		return
	var d: Dictionary = parsed
	visible = true
	apply_layout()
	move_to_front()

	var bg_col: Color = ui_theme.role("ui_background")
	bg_col.a = 0.97
	var panel_col: Color = ui_theme.role("ui_panel")
	var hi_col: Color = ui_theme.role("ui_highlight")
	var text_col: Color = ui_theme.role("ui_text")
	var dim_col: Color = ui_theme.role("ui_text_dim")
	var danger_col: Color = ui_theme.role("ui_danger")
	ui_theme.set_panel_bg(panel, bg_col, danger_col)
	title_lbl.add_theme_color_override("font_color", danger_col)
	title_lbl.text = "SOUL SHATTERED IN DIYU" if bool(d.get("in_diyu_trial", false)) else "YOU HAVE FALLEN"

	var perm_tag := "  ·  PERMADEATH" if bool(d.get("permadeath", false)) else ""
	summary_lbl.text = "%s (%s) fell at %s%s\nYear %d  ·  Turns: %d  ·  Foes Slain: %d  ·  Karma: %d" % [
		str(d.get("name", "Wanderer")), str(d.get("realm", "Mortal")), str(d.get("zone", "")),
		perm_tag, int(d.get("current_year", 400)), int(d.get("turns", 0)),
		int(d.get("kills", 0)), int(d.get("karma", 0)),
	]
	summary_lbl.add_theme_color_override("font_color", text_col)

	var exhausted := bool(d.get("diyu_exhausted", false))
	var esc := int(d.get("hell_grudge_escapes", 0))
	if exhausted:
		diyu_note_lbl.text = "Your Ghost-Soul shattered inside the Ten Halls, no further Diyu defiance remains for this life. Choose an Accept Fate option on the right."
		diyu_enter_btn.disabled = true
	else:
		diyu_note_lbl.text = "Fight naked with your Realm, Skills & Arts (0 real items carried) across 3 sealed chambers:\nNaihe Bridge → Karmic Sin-Mirror → Book of Life & Death.\nWake at 25%% HP (Yin-Chilled) at your nearest shrine while ALL gear & coins wait on your corpse pin!\nPrior Escapes: %d  ·  Wardens: %s" % [
			esc, str(d.get("warden_tier", "")),
		]
		diyu_enter_btn.disabled = false
	diyu_note_lbl.add_theme_color_override("font_color", text_col if not exhausted else danger_col)

	for c in weapon_row.get_children():
		weapon_row.remove_child(c)
		c.queue_free()
	var weapons: Array = d.get("spectral_weapons", [])
	for raw_w in weapons:
		if not (raw_w is Dictionary):
			continue
		var w: Dictionary = raw_w
		var wid := str(w.get("id", "spectral_jian"))
		var sel := (wid == _selected_weapon)
		var wb: Button = ui_theme.make_button(str(w.get("label", wid)), 10, sel, "obsidian")
		wb.tooltip_text = str(w.get("desc", ""))
		wb.focus_mode = Control.FOCUS_NONE
		wb.disabled = exhausted
		wb.pressed.connect(func() -> void:
			_selected_weapon = wid
			_last_key = ""
			refresh()
		)
		ui_theme.restyle_button(wb, bg_col, panel_col, Color("#76f2d8") if sel else hi_col, text_col, dim_col, sel, 10)
		weapon_row.add_child(wb)

	for c in heirs_box.get_children():
		heirs_box.remove_child(c)
		c.queue_free()
	var heirs: Array = d.get("heirs", [])
	if heirs.is_empty():
		var nh: Label = ui_theme.make_label(10)
		nh.text = "No living heirs or sworn kin available to succeed."
		nh.add_theme_color_override("font_color", dim_col)
		heirs_box.add_child(nh)
	else:
		for raw_h in heirs:
			if not (raw_h is Dictionary):
				continue
			var h: Dictionary = raw_h
			var hid := int(h.get("id", 0))
			var hb: Button = ui_theme.make_button("♛ %s (%s · %s)" % [str(h.get("name", "")), str(h.get("relation", "")), str(h.get("realm", ""))], 11, false, "obsidian")
			hb.focus_mode = Control.FOCUS_NONE
			hb.pressed.connect(func() -> void:
				var parsed_h: Variant = JSON.parse_string(sim.death_continuity_act("succeed_heir", str(hid)))
				if parsed_h is Dictionary:
					status_lbl.text = str(parsed_h.get("message", ""))
					if bool(parsed_h.get("ok", false)):
						_last_key = ""
						visible = false
						state_changed.emit(status_lbl.text)
			)
			ui_theme.restyle_button(hb, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)
			heirs_box.add_child(hb)

	var skip_vals := [0, 5, 20]
	for i in skip_row.get_child_count():
		var sb := skip_row.get_child(i) as Button
		if sb != null and i < skip_vals.size():
			ui_theme.restyle_button(sb, bg_col, panel_col, hi_col, text_col, dim_col, skip_vals[i] == _selected_skip, 11)

	var cyc := int(d.get("reincarnation_cycle", 0))
	meng_po_btn.text = "2. Drink Meng Po's Soup (Age 16 · Cycle #%d)" % (cyc + 1)
	load_btn.disabled = bool(d.get("permadeath", false))
	ui_theme.restyle_button(diyu_enter_btn, bg_col, panel_col, Color("#76f2d8"), text_col, dim_col, not exhausted, 13)
	ui_theme.restyle_button(meng_po_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
	ui_theme.restyle_button(new_wanderer_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 12)
	ui_theme.restyle_button(load_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
	ui_theme.restyle_button(title_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
