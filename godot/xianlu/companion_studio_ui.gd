extends Control
class_name CompanionStudioUI
## Phase 3 (v0.5.30): Split-Pane Party & Companions Studio (Shift+C / F4).
## Presence/Rank/Realm party cap (1..=4), 4 Tactical Doctrines (incl. Tribulation Evade),
## Auto-Pill Healing, Gear/Ring equipping, Shared Breakthroughs & Portrait cards.

signal action_performed(msg: String)
signal closed()

var ui_theme
var sim: XianluSim
var panel: Panel
var title_lbl: Label
var cap_lbl: Label
var feedback_lbl: Label
var party_vbox: VBoxContainer
var detail_vbox: VBoxContainer
var _selected_sid := 0
var _portrait_cache := {}
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1.0, -1.0)


func setup(p_theme, p_sim: XianluSim) -> void:
	ui_theme = p_theme
	sim = p_sim
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)
	z_index = 42
	visible = false
	_build_ui()


func _build_ui() -> void:
	panel = ui_theme.make_fixed_panel(10, true, "silk")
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
	title_lbl.text = ui_theme.with_drag_grip("Party & Companions Studio (Shift+C / F4)")
	title_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	hdr.add_child(title_lbl)

	var close_btn: Button = ui_theme.make_button("✕ Close", 11, false, "silk")
	close_btn.focus_mode = Control.FOCUS_NONE
	close_btn.pressed.connect(close_panel)
	hdr.add_child(close_btn)

	cap_lbl = ui_theme.make_label(10)
	cap_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	root.add_child(cap_lbl)

	var squad_row := HFlowContainer.new()
	squad_row.add_theme_constant_override("h_separation", 4)
	squad_row.add_theme_constant_override("v_separation", 3)
	var sq_lbl: Label = ui_theme.make_label(10)
	sq_lbl.text = "All:"
	sq_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	squad_row.add_child(sq_lbl)
	for spec in [["aggressive", "Aggressive"], ["guard", "Guard"], ["support", "Support"], ["hold", "Hold/Evade"]]:
		var did := str(spec[0])
		var sb: Button = ui_theme.make_button(str(spec[1]), 9, false, "silk")
		sb.focus_mode = Control.FOCUS_NONE
		if did == "guard_leader":
			sb.set_meta("tut_id", "btn:doctrine_first")
		sb.pressed.connect(func() -> void: _do_act(0, "all_doctrine:" + did, 0))
		squad_row.add_child(sb)
	var share_btn: Button = ui_theme.make_button("Share Healing Pills", 9, false, "silk")
	share_btn.set_meta("tut_id", "btn:share_pills")
	share_btn.focus_mode = Control.FOCUS_NONE
	share_btn.tooltip_text = "Top up companions to 2 healing pills each from unlocked spare pills (keeps 2+ in your bag)"
	share_btn.pressed.connect(func() -> void: _do_act(0, "share_healing_pills", 0))
	squad_row.add_child(share_btn)
	root.add_child(squad_row)

	feedback_lbl = ui_theme.make_label(10)
	feedback_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	feedback_lbl.add_theme_color_override("font_color", Color("#8ee8c8"))
	root.add_child(feedback_lbl)

	var split := HBoxContainer.new()
	split.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_theme_constant_override("separation", 8)
	root.add_child(split)

	var left_pan: PanelContainer = ui_theme.make_card("silk", 8, 6)
	left_pan.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_pan.size_flags_stretch_ratio = 0.95
	left_pan.clip_contents = true
	split.add_child(left_pan)
	var lscr := ScrollContainer.new()
	lscr.size_flags_vertical = Control.SIZE_EXPAND_FILL
	lscr.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(lscr)
	left_pan.add_child(lscr)
	party_vbox = VBoxContainer.new()
	party_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	party_vbox.add_theme_constant_override("separation", 5)
	lscr.add_child(party_vbox)

	var right_pan: PanelContainer = ui_theme.make_card("silk", 10, 8)
	right_pan.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_pan.size_flags_stretch_ratio = 1.45
	right_pan.clip_contents = true
	split.add_child(right_pan)
	var rscr := ScrollContainer.new()
	rscr.size_flags_vertical = Control.SIZE_EXPAND_FILL
	rscr.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(rscr)
	right_pan.add_child(rscr)
	detail_vbox = VBoxContainer.new()
	detail_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	detail_vbox.add_theme_constant_override("separation", 6)
	rscr.add_child(detail_vbox)

	apply_layout()


func open_panel(select_sid := 0) -> void:
	if visible and select_sid == 0:
		close_panel()
		return
	if select_sid > 0:
		_selected_sid = select_sid
	feedback_lbl.text = ""
	visible = true
	panel.move_to_front()
	apply_layout()
	refresh()


func close_panel() -> void:
	visible = false
	_portrait_cache.clear()
	closed.emit()


func apply_layout() -> void:
	if panel == null:
		return
	var vp: Vector2 = get_viewport_rect().size
	var is_cmp := vp.x <= 860.0 or vp.y <= 440.0
	var pw := minf(vp.x - 16.0, 780.0 if not is_cmp else vp.x - 12.0)
	var ph := minf(vp.y - 24.0, 500.0 if not is_cmp else vp.y - 16.0)
	panel.size = Vector2(pw, ph)
	if _custom_pos.x >= 0.0:
		panel.position = Vector2(clampf(_custom_pos.x, 4.0, maxf(4.0, vp.x - pw - 4.0)), clampf(_custom_pos.y, 4.0, maxf(4.0, vp.y - ph - 4.0)))
	else:
		panel.position = ((vp - panel.size) * 0.5).floor()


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


func _do_act(csid: int, act: String, arg_sid: int) -> void:
	if sim == null:
		return
	var parsed: Variant = JSON.parse_string(sim.companion_studio_act(csid, act, arg_sid))
	if parsed is Dictionary:
		feedback_lbl.text = str(parsed.get("message", ""))
	refresh()
	action_performed.emit(feedback_lbl.text)


func _get_portrait(sid: int) -> Texture2D:
	if _portrait_cache.has(sid):
		return _portrait_cache[sid]
	if sim == null:
		return null
	var d: Dictionary = sim.companion_portrait_rgba(sid)
	if not d.has("rgba"):
		return null
	var img := Image.create_from_data(int(d.width), int(d.height), false, Image.FORMAT_RGBA8, d.rgba)
	var tex := ImageTexture.create_from_image(img)
	if _portrait_cache.size() >= 48:
		_portrait_cache.clear()
	_portrait_cache[sid] = tex
	return tex


var _last_raw_key := ""


func refresh() -> void:
	if sim == null or not visible:
		return
	var bg_col: Color = ui_theme.role("ui_background")
	bg_col.a = 0.96
	var raw: String = sim.companion_studio_json()
	var key := "%s|%d|%d|%s" % [raw, _selected_sid, int(ui_theme.font_scale_idx), str(bg_col)]
	if key == _last_raw_key:
		return
	var panel_col: Color = ui_theme.role("ui_panel")
	var hi_col: Color = ui_theme.role("ui_highlight")
	var text_col: Color = ui_theme.role("ui_text")
	var dim_col: Color = ui_theme.role("ui_text_dim")
	ui_theme.set_panel_bg(panel, bg_col, hi_col)
	title_lbl.add_theme_color_override("font_color", hi_col)

	var parsed: Variant = JSON.parse_string(raw)
	if not (parsed is Dictionary):
		return
	_last_raw_key = key
	var d: Dictionary = parsed
	cap_lbl.text = "Party: %d / %d  (%s)" % [int(d.get("count", 0)), int(d.get("cap", 1)), str(d.get("cap_reason", "Base 1"))]
	cap_lbl.add_theme_color_override("font_color", dim_col)

	for c in party_vbox.get_children():
		party_vbox.remove_child(c)
		c.queue_free()
	for c in detail_vbox.get_children():
		detail_vbox.remove_child(c)
		c.queue_free()

	var party: Array = d.get("party", [])
	var men_val: Variant = d.get("menagerie", {})
	var men: Dictionary = men_val if men_val is Dictionary else {}
	var stowed_arr: Array = men.get("stowed", [])
	var stow_cap := int(men.get("stow_cap", 1))
	var has_bag := bool(men.get("has_beast_bag", false))

	var sel_dict: Dictionary = {}
	for raw_p in party:
		if not (raw_p is Dictionary):
			continue
		var p: Dictionary = raw_p
		var sid := int(p.get("sid", 0))
		if _selected_sid == 0 or sid == _selected_sid:
			sel_dict = p
			if _selected_sid == 0:
				_selected_sid = sid
		var ktag := str(p.get("kind_tag", "cultivator"))
		var badge := " [Puppet]" if ktag == "construct" else (" [Beast]" if ktag == "beast" else "")
		var card: Button = ui_theme.make_button(
			"%s%s  [%s]\nHP %d/%d · %s" % [str(p.get("name", "")), badge, str(p.get("doctrine_label", "Guard")), int(p.get("hp", 0)), int(p.get("max_hp", 1)), str(p.get("realm", ""))],
			10,
			sid == _selected_sid,
		)
		var sp_k := str(p.get("sprite", ""))
		if sp_k != "" and not bool(p.get("has_portrait", false)):
			card.icon = ui_theme.get_sprite_icon(sim, sp_k)
			card.add_theme_constant_override("icon_max_width", 22)
		card.alignment = HORIZONTAL_ALIGNMENT_LEFT
		card.focus_mode = Control.FOCUS_NONE
		card.pressed.connect(func() -> void:
			_selected_sid = sid
			refresh()
		)
		ui_theme.restyle_button(card, bg_col, panel_col, hi_col, text_col, dim_col, sid == _selected_sid, 10)
		party_vbox.add_child(card)

	# Spirit-Beast Pouch & Folded Puppets section (always visible even when active party is empty)
	var men_hdr: Label = ui_theme.make_label(10)
	var bag_note := " (Spirit Sack)" if has_bag else " (Craft Spirit Sack for 6)"
	men_hdr.text = "Beast Pouch & Puppets (%d / %d)%s" % [stowed_arr.size(), stow_cap, bag_note]
	men_hdr.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	men_hdr.add_theme_color_override("font_color", hi_col)
	party_vbox.add_child(men_hdr)
	if stowed_arr.is_empty():
		var m_emp: Label = ui_theme.make_label(9)
		m_emp.text = "(Empty. Fold a Construct or Stow a Spirit Beast to carry it safely.)"
		m_emp.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		m_emp.add_theme_color_override("font_color", dim_col)
		party_vbox.add_child(m_emp)
	else:
		for raw_st in stowed_arr:
			if not (raw_st is Dictionary):
				continue
			var st: Dictionary = raw_st
			var st_sid := int(st.get("sid", 0))
			var st_row := HBoxContainer.new()
			st_row.add_theme_constant_override("separation", 4)
			var st_sp := str(st.get("sprite", ""))
			if st_sp != "":
				st_row.add_child(ui_theme.make_sprite_icon(sim, st_sp, 22))
			var st_lbl: Label = ui_theme.make_label(9)
			st_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			st_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			st_lbl.text = "%s\nHP %d/%d · %s" % [str(st.get("name", "")), int(st.get("hp", 1)), int(st.get("max_hp", 1)), str(st.get("subtitle", ""))]
			st_row.add_child(st_lbl)
			var dep_btn: Button = ui_theme.make_button("Deploy", 9, true, "silk")
			dep_btn.focus_mode = Control.FOCUS_NONE
			dep_btn.pressed.connect(func() -> void: _do_act(0, "release_stowed", st_sid))
			st_row.add_child(dep_btn)
			party_vbox.add_child(st_row)

	if party.is_empty():
		var emp: Label = ui_theme.make_label(11)
		emp.text = "No active companions traveling with you yet.\n\nWarm up villagers/disciples, deploy a Mohist Construct core, or throw a Beast Contract Talisman at weakened wildlife & beasts!"
		emp.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		emp.add_theme_color_override("font_color", dim_col)
		detail_vbox.add_child(emp)
		return

	if sel_dict.is_empty() and party[0] is Dictionary:
		sel_dict = party[0]
		_selected_sid = int(sel_dict.get("sid", 0))

	var csid := int(sel_dict.get("sid", 0))
	var sel_ktag := str(sel_dict.get("kind_tag", "cultivator"))
	var sel_sprite := str(sel_dict.get("sprite", ""))
	var head := HBoxContainer.new()
	head.add_theme_constant_override("separation", 10)
	detail_vbox.add_child(head)
	if bool(sel_dict.get("has_portrait", false)):
		var pt := _get_portrait(csid)
		if pt != null:
			var pf: PanelContainer = ui_theme.make_card("silk", 4, 4)
			pf.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
			head.add_child(pf)
			var tr := TextureRect.new()
			tr.texture = pt
			tr.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
			tr.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
			tr.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
			tr.custom_minimum_size = Vector2(72, 72)
			pf.add_child(tr)
	elif sel_sprite != "":
		var sp_tex: Texture2D = ui_theme.get_sprite_icon(sim, sel_sprite)
		if sp_tex != null:
			var pf2: PanelContainer = ui_theme.make_card("silk", 4, 4)
			pf2.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
			head.add_child(pf2)
			var tr2 := TextureRect.new()
			tr2.texture = sp_tex
			tr2.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
			tr2.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
			tr2.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
			tr2.custom_minimum_size = Vector2(72, 72)
			pf2.add_child(tr2)
	var hvb := VBoxContainer.new()
	hvb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hvb.add_theme_constant_override("separation", 4)
	head.add_child(hvb)
	var n_l: Label = ui_theme.make_label(14)
	n_l.autowrap_mode = TextServer.AUTOWRAP_OFF
	n_l.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	n_l.text = "%s, %s" % [str(sel_dict.get("name", "")), str(sel_dict.get("realm", ""))]
	n_l.add_theme_color_override("font_color", hi_col)
	hvb.add_child(n_l)

	var bars_grid := GridContainer.new()
	bars_grid.columns = 2
	bars_grid.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	bars_grid.add_theme_constant_override("h_separation", 10)
	bars_grid.add_theme_constant_override("v_separation", 2)
	hvb.add_child(bars_grid)

	var hp_cur := int(sel_dict.get("hp", 0))
	var hp_max := maxi(1, int(sel_dict.get("max_hp", 1)))
	var hp_box := VBoxContainer.new()
	hp_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hp_box.add_theme_constant_override("separation", 1)
	var hp_lbl: Label = ui_theme.make_label(9)
	hp_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	hp_lbl.text = "HP %d/%d" % [hp_cur, hp_max]
	hp_lbl.add_theme_color_override("font_color", Color("#df6a64"))
	hp_box.add_child(hp_lbl)
	var hp_bar: ProgressBar = ui_theme.make_bar(Color("#df6a64"), 7, "silk")
	hp_bar.max_value = float(hp_max)
	hp_bar.value = float(hp_cur)
	hp_box.add_child(hp_bar)
	bars_grid.add_child(hp_box)

	var qi_cur := int(sel_dict.get("qi", 0))
	var qi_max := int(sel_dict.get("max_qi", 0))
	var qi_box := VBoxContainer.new()
	qi_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	qi_box.add_theme_constant_override("separation", 1)
	var qi_lbl: Label = ui_theme.make_label(9)
	qi_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	qi_lbl.text = "Qi %d/%d" % [qi_cur, qi_max]
	qi_lbl.add_theme_color_override("font_color", Color("#52c8d8"))
	qi_box.add_child(qi_lbl)
	var qi_bar: ProgressBar = ui_theme.make_bar(Color("#52c8d8"), 7, "silk")
	qi_bar.max_value = float(maxi(1, qi_max))
	qi_bar.value = float(qi_cur if qi_max > 0 else 0)
	qi_box.add_child(qi_bar)
	bars_grid.add_child(qi_box)

	var s_l: Label = ui_theme.make_label(10)
	s_l.autowrap_mode = TextServer.AUTOWRAP_OFF
	s_l.text = "Dao Prog %d%%  ·  Bond XP %d" % [
		int(sel_dict.get("progress", 0)), int(sel_dict.get("bond_xp", 0)),
	]
	s_l.add_theme_color_override("font_color", dim_col)
	hvb.add_child(s_l)

	# Doctrines
	var doc_row := HFlowContainer.new()
	doc_row.add_theme_constant_override("h_separation", 4)
	doc_row.add_theme_constant_override("v_separation", 3)
	detail_vbox.add_child(doc_row)
	var cur_doc := str(sel_dict.get("doctrine", "guard"))
	for dspec in [["aggressive", "Aggressive"], ["guard", "Guard Leader"], ["support", "Support / Ranged"], ["hold", "Hold / Evade Trib"]]:
		var did := str(dspec[0])
		var db: Button = ui_theme.make_button(str(dspec[1]), 10, did == cur_doc, "silk")
		db.focus_mode = Control.FOCUS_NONE
		db.pressed.connect(func() -> void: _do_act(csid, "doctrine:" + did, 0))
		ui_theme.restyle_button(db, bg_col, panel_col, Color("#58e6f5") if did == cur_doc else hi_col, text_col, dim_col, did == cur_doc, 10)
		doc_row.add_child(db)

	# Dedicated Mohist Construct card
	if sel_ktag == "construct":
		var cp_val: Variant = sel_dict.get("construct", null)
		if cp_val is Dictionary:
			var cp: Dictionary = cp_val
			var tier_n := int(cp.get("tier", 1))
			var t_tag := str(cp.get("tier_tag", "Mk.I"))
			var charge := int(cp.get("core_charge", 100))
			var oc_t := int(cp.get("overclock_turns", 0))
			var can_up := bool(cp.get("can_upgrade", false))
			var up_cost := str(cp.get("upgrade_cost_text", ""))
			var c_card: PanelContainer = ui_theme.make_card("silk", 8, 6)
			var c_vb := VBoxContainer.new()
			c_vb.add_theme_constant_override("separation", 4)
			c_card.add_child(c_vb)
			var c_hdr: Label = ui_theme.make_label(11)
			var oc_lbl := (" · OVERDRIVE (%dt)" % oc_t) if oc_t > 0 else ""
			c_hdr.text = "Mohist Construct · Tier %s · Core Charge %d/100%s" % [t_tag, charge, oc_lbl]
			c_hdr.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			c_hdr.add_theme_color_override("font_color", Color("#ffd97d") if oc_t > 0 else hi_col)
			c_vb.add_child(c_hdr)
			var ch_bar: ProgressBar = ui_theme.make_bar(Color("#f0b848"), 6, "silk")
			ch_bar.max_value = 100.0
			ch_bar.value = float(charge)
			c_vb.add_child(ch_bar)
			var c_btns := HFlowContainer.new()
			c_btns.add_theme_constant_override("h_separation", 4)
			c_btns.add_theme_constant_override("v_separation", 3)
			var rep_b: Button = ui_theme.make_button("Repair & Recharge", 9, bool(cp.get("repair_ready", false)), "silk")
			rep_b.focus_mode = Control.FOCUS_NONE
			rep_b.pressed.connect(func() -> void: _do_act(csid, "repair_puppet", 0))
			c_btns.add_child(rep_b)
			var up_lbl := ("Upgrade -> Mk.%d (%s)" % [tier_n + 1, up_cost]) if can_up else "Max Tier (Mk.V)"
			var up_b: Button = ui_theme.make_button(up_lbl, 9, bool(cp.get("upgrade_ready", false)), "silk")
			up_b.disabled = not can_up
			up_b.focus_mode = Control.FOCUS_NONE
			up_b.pressed.connect(func() -> void: _do_act(csid, "upgrade_puppet", 0))
			c_btns.add_child(up_b)
			var oc_b: Button = ui_theme.make_button("Overclock (+12t)", 9, oc_t < 10, "silk")
			oc_b.focus_mode = Control.FOCUS_NONE
			oc_b.pressed.connect(func() -> void: _do_act(csid, "overclock_puppet", 0))
			c_btns.add_child(oc_b)
			var fld_b: Button = ui_theme.make_button("Fold into Pouch", 9, false, "silk")
			fld_b.focus_mode = Control.FOCUS_NONE
			fld_b.pressed.connect(func() -> void: _do_act(csid, "fold_puppet", 0))
			c_btns.add_child(fld_b)
			c_vb.add_child(c_btns)
			detail_vbox.add_child(c_card)

	# Dedicated Spirit-Beast Bloodline card
	if sel_ktag == "beast":
		var tb_val: Variant = sel_dict.get("beast", null)
		if tb_val is Dictionary:
			var tb: Dictionary = tb_val
			var st_lbl := str(tb.get("stage_label", "Wild-Tamed"))
			var aff := str(tb.get("affinity", "Spirit-Wild"))
			var xp_cur := int(tb.get("xp", 0))
			var xp_next: Variant = tb.get("next_xp", null)
			var b_card: PanelContainer = ui_theme.make_card("silk", 8, 6)
			var b_vb := VBoxContainer.new()
			b_vb.add_theme_constant_override("separation", 4)
			b_card.add_child(b_vb)
			var b_hdr: Label = ui_theme.make_label(11)
			var xp_txt := ("%d / %d XP" % [xp_cur, int(xp_next)]) if xp_next != null else "Max Bloodline"
			b_hdr.text = "Spirit-Beast Bloodline · %s · [%s] · %s" % [aff, st_lbl, xp_txt]
			b_hdr.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			b_hdr.add_theme_color_override("font_color", Color("#7ee8a8"))
			b_vb.add_child(b_hdr)
			var bx_bar: ProgressBar = ui_theme.make_bar(Color("#5cd890"), 6, "silk")
			bx_bar.max_value = float(int(xp_next) if xp_next != null else maxi(1, xp_cur))
			bx_bar.value = float(xp_cur if xp_next != null else int(bx_bar.max_value))
			b_vb.add_child(bx_bar)
			var b_btns := HFlowContainer.new()
			b_btns.add_theme_constant_override("h_separation", 4)
			b_btns.add_theme_constant_override("v_separation", 3)
			var fd_b: Button = ui_theme.make_button("Feed & Awaken Bloodline", 9, bool(tb.get("feed_ready", false)), "silk")
			fd_b.focus_mode = Control.FOCUS_NONE
			fd_b.pressed.connect(func() -> void: _do_act(csid, "feed_beast", 0))
			b_btns.add_child(fd_b)
			var stw_b: Button = ui_theme.make_button("Stow in Beast Pouch", 9, false, "silk")
			stw_b.focus_mode = Control.FOCUS_NONE
			stw_b.pressed.connect(func() -> void: _do_act(csid, "stow_beast", 0))
			b_btns.add_child(stw_b)
			b_vb.add_child(b_btns)
			detail_vbox.add_child(b_card)

	# Utility controls
	var util_row := HFlowContainer.new()
	util_row.add_theme_constant_override("h_separation", 5)
	util_row.add_theme_constant_override("v_separation", 3)
	detail_vbox.add_child(util_row)
	if sel_ktag != "construct":
		var ap_on := bool(sel_dict.get("auto_pill", true))
		var ap_b: Button = ui_theme.make_button("Auto-Pill: %s" % ("ON" if ap_on else "OFF"), 10, ap_on, "silk")
		ap_b.focus_mode = Control.FOCUS_NONE
		ap_b.pressed.connect(func() -> void: _do_act(csid, "toggle_auto_pill", 0))
		util_row.add_child(ap_b)
		var feed_b: Button = ui_theme.make_button("Feed Healing Pill", 10, false, "silk")
		feed_b.focus_mode = Control.FOCUS_NONE
		feed_b.pressed.connect(func() -> void: _do_act(csid, "feed_pill", 0))
		util_row.add_child(feed_b)
		var brk_b: Button = ui_theme.make_button("Guide Breakthrough (40c)", 10, true, "silk")
		brk_b.focus_mode = Control.FOCUS_NONE
		brk_b.pressed.connect(func() -> void: _do_act(csid, "guide_breakthrough", 0))
		util_row.add_child(brk_b)
	var dis_b: Button = ui_theme.make_button("Dismiss", 10, false, "silk")
	dis_b.focus_mode = Control.FOCUS_NONE
	dis_b.pressed.connect(func() -> void: _do_act(csid, "dismiss", 0))
	util_row.add_child(dis_b)

	# Equipped gear
	var eq_hdr: Label = ui_theme.make_label(10)
	eq_hdr.text = "Equipped Gear (click to reclaim):"
	eq_hdr.add_theme_color_override("font_color", hi_col)
	detail_vbox.add_child(eq_hdr)
	var eq_arr: Array = sel_dict.get("equipped", [])
	if eq_arr.is_empty():
		var el: Label = ui_theme.make_label(9)
		el.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		el.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		el.text = "(Unarmed / bare robes)"
		el.add_theme_color_override("font_color", dim_col)
		detail_vbox.add_child(el)
	else:
		var eq_flow := HFlowContainer.new()
		eq_flow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		eq_flow.add_theme_constant_override("h_separation", 4)
		eq_flow.add_theme_constant_override("v_separation", 3)
		detail_vbox.add_child(eq_flow)
		for raw_eq in eq_arr:
			if raw_eq is Dictionary:
				var isid := int(raw_eq.get("sid", 0))
				var eb: Button = ui_theme.make_button("[%s] %s" % [str(raw_eq.get("slot", "")), str(raw_eq.get("name", ""))], 9, false, "silk")
				eb.icon = ui_theme.get_sprite_icon(sim, str(raw_eq.get("sprite", "")))
				eb.add_theme_constant_override("icon_max_width", 20)
				eb.focus_mode = Control.FOCUS_NONE
				eb.pressed.connect(func() -> void: _do_act(csid, "unequip_to_player", isid))
				eq_flow.add_child(eb)

	# Player items to give/equip
	var gv_hdr: Label = ui_theme.make_label(10)
	gv_hdr.text = "Give / Equip from Your Bag:"
	gv_hdr.add_theme_color_override("font_color", hi_col)
	detail_vbox.add_child(gv_hdr)
	var p_items: Array = d.get("player_items", [])
	if p_items.is_empty():
		var gl_empty: Label = ui_theme.make_label(9)
		gl_empty.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		gl_empty.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		gl_empty.text = "(No equippable gear or healing pills in your bag)"
		gl_empty.add_theme_color_override("font_color", dim_col)
		detail_vbox.add_child(gl_empty)
	else:
		var gv_flow := HFlowContainer.new()
		gv_flow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		gv_flow.add_theme_constant_override("h_separation", 4)
		gv_flow.add_theme_constant_override("v_separation", 3)
		detail_vbox.add_child(gv_flow)
		for raw_it in p_items:
			if raw_it is Dictionary:
				var isid := int(raw_it.get("sid", 0))
				var tag := "⚔ " if bool(raw_it.get("is_equip", false)) else ("✦ " if bool(raw_it.get("is_pill", false)) else "")
				var gb: Button = ui_theme.make_button(tag + str(raw_it.get("name", "")), 9, false, "silk")
				gb.icon = ui_theme.get_sprite_icon(sim, str(raw_it.get("sprite", "")))
				gb.add_theme_constant_override("icon_max_width", 20)
				gb.focus_mode = Control.FOCUS_NONE
				gb.pressed.connect(func() -> void: _do_act(csid, "give_item", isid))
				gv_flow.add_child(gb)
