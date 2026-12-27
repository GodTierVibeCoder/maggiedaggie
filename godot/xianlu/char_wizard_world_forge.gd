extends RefCounted
## Stage 5 World Forge, Density Sliders, Custom Sect Architect & History Weaver
## extracted from char_wizard_ui.gd.

const DENSITY_STEPS := [60, 100, 150, 200]
const EMERGE_STEPS := [0, 100, 250]

var _host

# World Forge & Custom Sects state
var density_settlement := 100
var density_liveliness := 100
var density_realms := 100
var custom_sects: Array[Dictionary] = []
var custom_sect_fate_anchor := false
var weaver_playing := false
var weaver_accum := 0.0
var weaver_current_year := 0
var weaver_target_years := 400
var weaver_category := 0
var weaver_initialized_key := ""
var _weaver_map_cache := []
var _last_weaver_sects_status: Array = []

# Stage 5 nodes
var _s5_new_world_split: HBoxContainer
var _s5_same_world_card: PanelContainer
var _s5_same_world_lbl: Label
var _s5_skip_btns: Array[Button] = []
var _s5_left_scroll: ScrollContainer
var _s5_right_scroll: ScrollContainer
var _size_btns_row: HFlowContainer
var _size_id := "continental"
var _seed_edit: LineEdit
var _density_lbls: Dictionary = {}
var _weaver_span_opt: OptionButton
var _weaver_play_btn: Button
var _weaver_status_lbl: Label
var _weaver_counts_lbl: Label
var _weaver_map_tex: TextureRect
var _sect_pick_xy := Vector2i(-1, -1)
var _sect_pick_lbl: Label
var _last_weaver_dims := Vector2i.ZERO
var _weaver_cat_btns: Array[Button] = []
var _weaver_legend_lbl: Label
var _sect_name_edit: LineEdit
var _sect_trad_opt: OptionButton
var _sect_elem_opt: OptionButton
var _sect_yr_opt: OptionButton
var _sect_fate_btn: Button
var _sect_list_vbox: VBoxContainer
var _sect_count_lbl: Label


func build_stage5(host, root: VBoxContainer) -> void:
	_host = host
	var theme = host._theme
	root.add_child(host._make_stage_heading(
		"Stage 5 · World Forge, Density Sliders, Custom Sects & History Weaver",
		"Reroll World keeps your portrait & Destiny choices untouched!"
	))

	_s5_same_world_card = host._make_card_panel(host._col_panel, host._col_teal, 14, 12)
	_s5_same_world_card.visible = false
	_s5_same_world_card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_s5_same_world_card.size_flags_vertical = Control.SIZE_EXPAND_FILL
	root.add_child(_s5_same_world_card)
	var sw_vb := VBoxContainer.new()
	sw_vb.add_theme_constant_override("separation", 10)
	_s5_same_world_card.add_child(sw_vb)
	var sw_hdr: Label = theme.make_label(16)
	sw_hdr.text = "Continuing in Existing Living World"
	sw_hdr.add_theme_color_override("font_color", host._col_hi)
	sw_vb.add_child(sw_hdr)
	_s5_same_world_lbl = theme.make_label(12)
	_s5_same_world_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_s5_same_world_lbl.text = "All existing factions, borders, towns, history, graves, and retired NPCs remain intact. Choose how many years pass before your new character steps onto the Dao:"
	sw_vb.add_child(_s5_same_world_lbl)
	var sw_row := HBoxContainer.new()
	sw_row.add_theme_constant_override("separation", 8)
	sw_vb.add_child(sw_row)
	for yrs in [0, 5, 20]:
		var yv: int = yrs
		var sb: Button = theme.make_button("+%d Yr Skip" % yv, 12, yv == host.same_world_skip_years)
		sb.pressed.connect(func() -> void:
			if _host == null:
				return
			_host.same_world_skip_years = yv
			apply_same_world_ui(_host.same_world_mode, _host.same_world_skip_years)
			_host.update_preview()
		)
		sw_row.add_child(sb)
		_s5_skip_btns.append(sb)

	var split := HBoxContainer.new()
	_s5_new_world_split = split
	split.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	split.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_theme_constant_override("separation", 10)
	root.add_child(split)

	_s5_left_scroll = ScrollContainer.new()
	_s5_left_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_s5_left_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_s5_left_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	split.add_child(_s5_left_scroll)
	theme.configure_touch_scroll(_s5_left_scroll)

	var lpan: PanelContainer = host._make_card_panel(host._col_panel, host._col_dim * 0.7, 8, 6)
	lpan.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_s5_left_scroll.add_child(lpan)
	var lvb := VBoxContainer.new()
	lvb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	lvb.add_theme_constant_override("separation", 5)
	lpan.add_child(lvb)

	_size_btns_row = HFlowContainer.new()
	_size_btns_row.add_theme_constant_override("h_separation", 5)
	_size_btns_row.add_theme_constant_override("v_separation", 4)
	lvb.add_child(_size_btns_row)

	var seed_row := HBoxContainer.new()
	seed_row.add_theme_constant_override("separation", 6)
	lvb.add_child(seed_row)
	var sl: Label = theme.make_label(11)
	sl.text = "Seed:"
	sl.autowrap_mode = TextServer.AUTOWRAP_OFF
	seed_row.add_child(sl)
	_seed_edit = LineEdit.new()
	_seed_edit.custom_minimum_size = Vector2(90, 28)
	_seed_edit.text = str(host.char_world_seed)
	var apply_seed := func(txt: String) -> void:
		if _host == null:
			return
		if txt.strip_edges().is_valid_int():
			_host.char_world_seed = maxi(1, int(txt.strip_edges()))
			reconfigure_weaver(true)
			_host.update_preview()
	_seed_edit.text_submitted.connect(apply_seed)
	_seed_edit.focus_exited.connect(func() -> void: apply_seed.call(_seed_edit.text))
	seed_row.add_child(_seed_edit)
	var b_reroll_w: Button = theme.make_button("Reroll World (Keeps Face!)", 11, false)
	b_reroll_w.pressed.connect(func() -> void:
		if _host == null:
			return
		_host.char_world_seed = randi_range(1, 999999)
		_seed_edit.text = str(_host.char_world_seed)
		set_playing(false)
		reconfigure_weaver(true)
		step_weaver(weaver_target_years)
		_host.update_preview()
	)
	seed_row.add_child(b_reroll_w)

	var sel_row := HFlowContainer.new()
	sel_row.add_theme_constant_override("h_separation", 4)
	sel_row.add_theme_constant_override("v_separation", 3)
	for pair in [["terrain", "Reroll Terrain"], ["factions", "Reroll Factions"], ["history", "Re-run History"]]:
		var smode := str(pair[0])
		var sb: Button = theme.make_button(str(pair[1]), 10, false)
		sb.pressed.connect(func() -> void:
			if _host == null or _host.sim == null or not _host.sim.has_method("weaver_reroll_selective"):
				return
			set_playing(false)
			var snap: Dictionary = _host.sim.weaver_reroll_selective(smode, {
				"seed": _host.char_world_seed,
				"continent_size": _size_id,
				"target_years": weaver_target_years,
				"settlement_density": density_settlement,
				"liveliness_density": density_liveliness,
				"realms_density": density_realms,
				"custom_sects": custom_sects.duplicate(true),
			})
			apply_weaver_snapshot(snap)
			_host.update_preview()
		)
		sel_row.add_child(sb)
	lvb.add_child(sel_row)

	# 3 World Density Controls
	var dens_grid := VBoxContainer.new()
	dens_grid.add_theme_constant_override("separation", 3)
	lvb.add_child(dens_grid)
	for pair in [
		["settlement", "Settlements & Markets"],
		["liveliness", "NPCs & Caravans"],
		["realms", "Secret Realms & 7★-9★"],
	]:
		var dkey: String = str(pair[0])
		var dcap: String = str(pair[1])
		var dr := HBoxContainer.new()
		dr.add_theme_constant_override("separation", 5)
		var dl: Label = theme.make_label(11)
		dl.text = dcap
		dl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		dr.add_child(dl)
		var vl: Label = theme.make_label(11)
		vl.autowrap_mode = TextServer.AUTOWRAP_OFF
		vl.custom_minimum_size = Vector2(44, 0)
		vl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		vl.text = "100%"
		vl.add_theme_color_override("font_color", host._col_hi)
		_density_lbls[dkey] = vl
		var bm: Button = theme.make_button("-", 11, false)
		bm.custom_minimum_size = Vector2(28, 24)
		bm.pressed.connect(func() -> void: step_density(dkey, -1))
		var bp: Button = theme.make_button("+", 11, false)
		bp.custom_minimum_size = Vector2(28, 24)
		bp.pressed.connect(func() -> void: step_density(dkey, 1))
		dr.add_child(bm)
		dr.add_child(vl)
		dr.add_child(bp)
		dens_grid.add_child(dr)

	var map_frame: PanelContainer = host._make_card_panel(Color(0.04, 0.06, 0.09, 1.0), host._col_hi, 3, 2)
	lvb.add_child(map_frame)
	_weaver_map_tex = TextureRect.new()
	_weaver_map_tex.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	_weaver_map_tex.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	_weaver_map_tex.custom_minimum_size = Vector2(360, 145)
	_weaver_map_tex.mouse_filter = Control.MOUSE_FILTER_STOP
	_weaver_map_tex.gui_input.connect(on_weaver_map_click)
	map_frame.add_child(_weaver_map_tex)
	_sect_pick_lbl = theme.make_label(10)
	_sect_pick_lbl.add_theme_color_override("font_color", Color.html("#f2d479"))
	_sect_pick_lbl.text = "Sect Start Site: Click any walkable land tile above (optional)."
	lvb.add_child(_sect_pick_lbl)

	var wctrl := HFlowContainer.new()
	wctrl.add_theme_constant_override("h_separation", 4)
	wctrl.add_theme_constant_override("v_separation", 3)
	lvb.add_child(wctrl)
	_weaver_span_opt = OptionButton.new()
	_weaver_span_opt.add_item("150 Yrs", 150)
	_weaver_span_opt.add_item("400 Yrs", 400)
	_weaver_span_opt.add_item("1,000 Yrs", 1000)
	_weaver_span_opt.selected = 1
	_weaver_span_opt.item_selected.connect(func(i: int) -> void:
		weaver_target_years = _weaver_span_opt.get_item_id(i)
		set_playing(false)
		reconfigure_weaver(true)
	)
	wctrl.add_child(_weaver_span_opt)
	_weaver_play_btn = theme.make_button("Play", 11, true)
	_weaver_play_btn.pressed.connect(func() -> void:
		if weaver_current_year >= weaver_target_years:
			reconfigure_weaver(true)
			set_playing(true)
		else:
			reconfigure_weaver(false)
			set_playing(not weaver_playing)
	)
	wctrl.add_child(_weaver_play_btn)
	for step_pair in [["+50 Yrs", 50], ["+100 Yrs", 100], ["Fast-Fwd", 1000]]:
		var sy: int = int(step_pair[1])
		var sb: Button = theme.make_button(str(step_pair[0]), 11, false)
		sb.pressed.connect(func() -> void:
			reconfigure_weaver(false)
			set_playing(false)
			step_weaver(sy)
		)
		wctrl.add_child(sb)
	var b_rst: Button = theme.make_button("Reset Yr 0", 11, false)
	b_rst.pressed.connect(func() -> void:
		set_playing(false)
		reconfigure_weaver(true)
	)
	wctrl.add_child(b_rst)

	_weaver_status_lbl = theme.make_label(11)
	_weaver_status_lbl.add_theme_color_override("font_color", host._col_hi)
	lvb.add_child(_weaver_status_lbl)
	_weaver_counts_lbl = theme.make_label(10)
	_weaver_counts_lbl.add_theme_color_override("font_color", host._col_dim)
	lvb.add_child(_weaver_counts_lbl)

	var cat_row := HFlowContainer.new()
	cat_row.add_theme_constant_override("h_separation", 4)
	cat_row.add_theme_constant_override("v_separation", 3)
	lvb.add_child(cat_row)
	var cnames := ["Eras", "Figures", "Wars", "Ruins", "Relics", "Towns"]
	for i in cnames.size():
		var cidx: int = i
		var cb: Button = theme.make_button(cnames[i], 10, i == 0)
		cb.pressed.connect(func() -> void:
			weaver_category = cidx
			refresh_weaver_encyclopedia()
		)
		cat_row.add_child(cb)
		_weaver_cat_btns.append(cb)

	_weaver_legend_lbl = theme.make_label(10)
	_weaver_legend_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	lvb.add_child(_weaver_legend_lbl)

	# Right pane: Custom Sect Architect
	_s5_right_scroll = ScrollContainer.new()
	_s5_right_scroll.custom_minimum_size = Vector2(310, 0)
	_s5_right_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_s5_right_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	split.add_child(_s5_right_scroll)
	theme.configure_touch_scroll(_s5_right_scroll)

	var rpan: PanelContainer = host._make_card_panel(host._col_panel, host._col_dim * 0.7, 8, 6)
	rpan.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_s5_right_scroll.add_child(rpan)
	var rvb := VBoxContainer.new()
	rvb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rvb.add_theme_constant_override("separation", 6)
	rpan.add_child(rvb)

	var s_hdr: Label = theme.make_label(12)
	s_hdr.text = "Custom Sect Architect (Year-0 / Scheduled)"
	s_hdr.add_theme_color_override("font_color", host._col_teal)
	rvb.add_child(s_hdr)

	var sn_row := HBoxContainer.new()
	sn_row.add_theme_constant_override("separation", 5)
	rvb.add_child(sn_row)
	_sect_name_edit = LineEdit.new()
	_sect_name_edit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_sect_name_edit.placeholder_text = "e.g. Jade-Lotus Pavilion"
	sn_row.add_child(_sect_name_edit)
	var b_sname: Button = theme.make_button("🎲 Name", 11, false)
	b_sname.pressed.connect(func() -> void:
		if _host != null and _host.sim != null:
			var tr := str(_sect_trad_opt.get_item_metadata(_sect_trad_opt.selected)) if _sect_trad_opt.selected >= 0 else "orthodox"
			_sect_name_edit.text = _host.sim.roll_random_sect_name(randi(), tr)
	)
	sn_row.add_child(b_sname)

	var opt_row := HFlowContainer.new()
	opt_row.add_theme_constant_override("h_separation", 5)
	opt_row.add_theme_constant_override("v_separation", 4)
	rvb.add_child(opt_row)
	_sect_trad_opt = OptionButton.new()
	_sect_trad_opt.custom_minimum_size = Vector2(150, 28)
	for tr in [["Orthodox Sword/Dao", "orthodox"], ["Unorthodox / Demonic", "demonic"], ["Monastic (Fomen)", "monastic"], ["Beggars' Sect", "beggar"]]:
		var idx := _sect_trad_opt.item_count
		_sect_trad_opt.add_item(str(tr[0]), idx)
		_sect_trad_opt.set_item_metadata(idx, str(tr[1]))
	opt_row.add_child(_sect_trad_opt)

	_sect_elem_opt = OptionButton.new()
	for el in ["Wood", "Fire", "Earth", "Metal", "Water"]:
		_sect_elem_opt.add_item(el)
	opt_row.add_child(_sect_elem_opt)

	_sect_yr_opt = OptionButton.new()
	for yr in [0, 100, 250]:
		var yi := _sect_yr_opt.item_count
		_sect_yr_opt.add_item("Founded Yr %d" % yr, yr)
		_sect_yr_opt.set_item_metadata(yi, yr)
	opt_row.add_child(_sect_yr_opt)

	_sect_fate_btn = theme.make_button("Policy: Organic History (Grow or Ruin)", 11, false)
	_sect_fate_btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_sect_fate_btn.pressed.connect(func() -> void:
		if _host == null:
			return
		custom_sect_fate_anchor = not custom_sect_fate_anchor
		_sect_fate_btn.text = "Policy: Protected Anchor (Survives)" if custom_sect_fate_anchor else "Policy: Organic History (Grow or Ruin)"
		_host._theme.restyle_button(_sect_fate_btn, _host._col_bg, _host._col_panel, _host._col_hi, _host._col_text, _host._col_dim, custom_sect_fate_anchor, 11)
	)
	rvb.add_child(_sect_fate_btn)

	var b_add_sect: Button = theme.make_button("+ Found Sect in History", 12, true)
	b_add_sect.custom_minimum_size = Vector2(0, 32)
	b_add_sect.pressed.connect(on_add_custom_sect)
	rvb.add_child(b_add_sect)

	_sect_count_lbl = theme.make_label(11)
	_sect_count_lbl.text = "Custom Sects in World History (0 / 8)"
	_sect_count_lbl.add_theme_color_override("font_color", host._col_hi)
	rvb.add_child(_sect_count_lbl)

	_sect_list_vbox = VBoxContainer.new()
	_sect_list_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_sect_list_vbox.add_theme_constant_override("separation", 5)
	rvb.add_child(_sect_list_vbox)
	rebuild_custom_sects_list()


func set_playing(playing: bool) -> void:
	weaver_playing = playing
	if _weaver_play_btn != null:
		_weaver_play_btn.text = "Pause" if weaver_playing else "Play"
	if _host != null:
		_host._sync_process_state()


func sync_seed_from_host() -> void:
	if _host != null and _seed_edit != null:
		_seed_edit.text = str(_host.char_world_seed)


func apply_same_world_ui(same_world_mode: bool, skip_years: int) -> void:
	if _s5_new_world_split != null:
		_s5_new_world_split.visible = not same_world_mode
	if _s5_same_world_card != null:
		_s5_same_world_card.visible = same_world_mode
	if _host == null:
		return
	var skip_vals: Array[int] = [0, 5, 20]
	for bi in _s5_skip_btns.size():
		var match_y: bool = (skip_vals[bi] == skip_years)
		_host._theme.restyle_button(_s5_skip_btns[bi], _host._col_bg, _host._col_panel, _host._col_hi, _host._col_text, _host._col_dim, match_y, 12)


func apply_layout(compact: bool) -> void:
	if _weaver_map_tex != null:
		_weaver_map_tex.custom_minimum_size = Vector2(220, 96) if compact else Vector2(360, 145)


func collect_world_fields(fallback_seed: int) -> Dictionary:
	var wseed := maxi(1, int(_seed_edit.text)) if _seed_edit != null and _seed_edit.text.is_valid_int() else fallback_seed
	var sects_out: Array = custom_sects.duplicate(true)
	if _sect_name_edit != null:
		var typed_sect := _sect_name_edit.text.strip_edges()
		if typed_sect != "" and sects_out.size() < 8:
			var dup := false
			for s in sects_out:
				if s is Dictionary and str(s.get("name", "")).strip_edges().to_lower() == typed_sect.to_lower():
					dup = true
					break
			if not dup:
				var tr_id := str(_sect_trad_opt.get_item_metadata(_sect_trad_opt.selected)) if _sect_trad_opt != null and _sect_trad_opt.selected >= 0 else "orthodox"
				var el_id := _sect_elem_opt.get_item_text(_sect_elem_opt.selected).to_lower() if _sect_elem_opt != null and _sect_elem_opt.selected >= 0 else "wood"
				var yr := int(_sect_yr_opt.get_item_metadata(_sect_yr_opt.selected)) if _sect_yr_opt != null and _sect_yr_opt.selected >= 0 else 0
				sects_out.append({
					"name": typed_sect,
					"tradition": tr_id,
					"element": el_id,
					"emergence_year": yr,
					"fate_policy": "protected_anchor" if custom_sect_fate_anchor else "organic_history",
				})
	return {
		"seed": wseed,
		"continent_size": _size_id,
		"history_years": maxi(weaver_current_year, weaver_target_years),
		"settlement_density": density_settlement,
		"liveliness_density": density_liveliness,
		"realms_density": density_realms,
		"custom_sects": sects_out,
		"sect_start_x": _sect_pick_xy.x,
		"sect_start_y": _sect_pick_xy.y,
	}


func refresh_size_buttons() -> void:
	if _host == null or _size_btns_row == null:
		return
	for c in _size_btns_row.get_children():
		_size_btns_row.remove_child(c)
		c.queue_free()
	for raw in _host.char_options_data.get("continent_sizes", []):
		var cs: Dictionary = raw
		var cid := str(cs.get("id", "continental"))
		var b: Button = _host._theme.make_button(str(cs.get("label", cid)), 10, cid == _size_id)
		b.pressed.connect(func() -> void:
			if _host == null:
				return
			_size_id = cid
			refresh_size_buttons()
			reconfigure_weaver(true)
			_host.update_preview()
		)
		_size_btns_row.add_child(b)


func step_density(key: String, dir: int) -> void:
	var cur := density_settlement if key == "settlement" else (density_liveliness if key == "liveliness" else density_realms)
	var idx := DENSITY_STEPS.find(cur)
	if idx < 0:
		idx = 1
	idx = clampi(idx + dir, 0, DENSITY_STEPS.size() - 1)
	var nxt: int = DENSITY_STEPS[idx]
	if key == "settlement":
		density_settlement = nxt
	elif key == "liveliness":
		density_liveliness = nxt
	else:
		density_realms = nxt
	if _density_lbls.has(key):
		(_density_lbls[key] as Label).text = "%d%%" % nxt
	reconfigure_weaver(true)
	if _host != null:
		_host.update_preview()


func on_add_custom_sect() -> void:
	if _host == null or custom_sects.size() >= 8:
		return
	var tr_id := str(_sect_trad_opt.get_item_metadata(_sect_trad_opt.selected)) if _sect_trad_opt.selected >= 0 else "orthodox"
	var nm := _sect_name_edit.text.strip_edges()
	if nm == "" and _host.sim != null:
		nm = _host.sim.roll_random_sect_name(randi(), tr_id)
	elif nm == "":
		nm = "Cloud-Crane Pavilion"
	var el_id := _sect_elem_opt.get_item_text(_sect_elem_opt.selected).to_lower()
	var yr := int(_sect_yr_opt.get_item_metadata(_sect_yr_opt.selected))
	custom_sects.append({
		"name": nm,
		"tradition": tr_id,
		"element": el_id,
		"emergence_year": yr,
		"fate_policy": "protected_anchor" if custom_sect_fate_anchor else "organic_history",
	})
	_sect_name_edit.text = ""
	reconfigure_weaver(true)
	if weaver_current_year == 0 and _host._stage == 4:
		step_weaver(weaver_target_years)
	rebuild_custom_sects_list()


func rebuild_custom_sects_list() -> void:
	if _host == null or _sect_list_vbox == null:
		return
	for c in _sect_list_vbox.get_children():
		_sect_list_vbox.remove_child(c)
		c.queue_free()
	if _sect_count_lbl != null:
		_sect_count_lbl.text = "Custom Sects in World History (%d / 8)" % custom_sects.size()
	if custom_sects.is_empty():
		var el: Label = _host._theme.make_label(11)
		el.text = "Add custom Year-0 or scheduled sects above and watch history grow them into 4-tile Grand Sects, or crumble them into explorable ruins!"
		el.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		el.add_theme_color_override("font_color", _host._col_dim)
		_sect_list_vbox.add_child(el)
		return
	for idx in custom_sects.size():
		var sidx: int = idx
		var cs: Dictionary = custom_sects[sidx]
		var st_dict: Dictionary = _last_weaver_sects_status[sidx] if sidx < _last_weaver_sects_status.size() else {}
		var is_ruin := bool(st_dict.get("fallen_ruin", false))
		var status_txt := str(st_dict.get("status", "Pending Yr %d" % int(cs.get("emergence_year", 0))))
		var pol_short := "Protected" if str(cs.get("fate_policy", "")) == "protected_anchor" else "Organic"
		var card: PanelContainer = _host._make_card_panel(
			Color(0.20, 0.08, 0.09, 1.0) if is_ruin else Color(0.06, 0.11, 0.13, 1.0),
			_host._col_danger if is_ruin else _host._col_teal,
			6,
			4
		)
		var hb := HBoxContainer.new()
		hb.add_theme_constant_override("separation", 6)
		card.add_child(hb)
		var vb := VBoxContainer.new()
		vb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		var nl: Label = _host._theme.make_label(12)
		nl.text = str(cs.get("name", ""))
		nl.add_theme_color_override("font_color", _host._col_danger if is_ruin else _host._col_text)
		vb.add_child(nl)
		var ml: Label = _host._theme.make_label(10)
		ml.text = "%s · %s · Yr %d · %s\nStatus: %s" % [
			str(cs.get("tradition", "")).capitalize(),
			str(cs.get("element", "")).capitalize(),
			int(cs.get("emergence_year", 0)),
			pol_short,
			status_txt,
		]
		ml.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		ml.add_theme_color_override("font_color", _host._col_danger if is_ruin else _host._col_teal)
		vb.add_child(ml)
		hb.add_child(vb)
		var rem: Button = _host._theme.make_button("✕", 11, false)
		rem.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		rem.pressed.connect(func() -> void:
			custom_sects.remove_at(sidx)
			reconfigure_weaver(true)
			rebuild_custom_sects_list()
		)
		hb.add_child(rem)
		_sect_list_vbox.add_child(card)


func reconfigure_weaver(force: bool) -> void:
	if _host == null or _host.sim == null:
		return
	var wseed := maxi(1, int(_seed_edit.text)) if _seed_edit != null and _seed_edit.text.is_valid_int() else int(_host.char_world_seed)
	var key := "%d:%s:%d:%d:%d:%d:%d" % [wseed, _size_id, weaver_target_years, density_settlement, density_liveliness, density_realms, custom_sects.size()]
	if not force and weaver_initialized_key == key:
		return
	weaver_initialized_key = key
	var snap: Dictionary = _host.sim.weaver_configure({
		"seed": wseed,
		"continent_size": _size_id,
		"target_years": weaver_target_years,
		"settlement_density": density_settlement,
		"liveliness_density": density_liveliness,
		"realms_density": density_realms,
		"custom_sects": custom_sects.duplicate(true),
	})
	apply_weaver_snapshot(snap)


func step_weaver(delta_years: int) -> void:
	if _host == null or _host.sim == null:
		return
	var snap: Dictionary = _host.sim.weaver_step(delta_years)
	apply_weaver_snapshot(snap)


func apply_weaver_snapshot(snap: Dictionary) -> void:
	if _host == null or not snap.has("current_year"):
		return
	weaver_current_year = int(snap.current_year)
	weaver_target_years = int(snap.target_years)
	if bool(snap.get("finished", false)):
		set_playing(false)
	if _weaver_status_lbl != null:
		_weaver_status_lbl.text = "Year %d / %d, %s (%s)" % [
			weaver_current_year, weaver_target_years, str(snap.era_name), str(snap.era_theme)
		]
	if _weaver_counts_lbl != null:
		_weaver_counts_lbl.text = "Sites: %d · Figures: %d · Scars: %d · Ruins: %d · Relics: %d" % [
			int(snap.get("sites_count", 0)),
			int(snap.get("figures_count", 0)),
			int(snap.get("conflicts_count", 0)),
			int(snap.get("fallen_count", 0)),
			int(snap.get("relics_count", 0)),
		]
	_last_weaver_sects_status = snap.get("custom_sects_status", [])
	_last_weaver_dims = Vector2i(int(snap.width), int(snap.height))
	_host._theme.update_rgba_texture(_weaver_map_tex, _weaver_map_cache, int(snap.width), int(snap.height), snap.rgba)
	refresh_weaver_encyclopedia()
	rebuild_custom_sects_list()


func on_weaver_map_click(event: InputEvent) -> void:
	if not (event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT):
		return
	if _host == null or _host.sim == null or _weaver_map_tex == null or _last_weaver_dims.x <= 0 or _last_weaver_dims.y <= 0:
		return
	var r := _weaver_map_tex.size
	var mw := float(_last_weaver_dims.x)
	var mh := float(_last_weaver_dims.y)
	var scale := minf(r.x / mw, r.y / mh)
	var draw_sz := Vector2(mw * scale, mh * scale)
	var origin := (r - draw_sz) * 0.5
	var local: Vector2 = event.position - origin
	if local.x < 0.0 or local.y < 0.0 or local.x >= draw_sz.x or local.y >= draw_sz.y:
		return
	var tx := clampi(int(floor(local.x / scale)), 1, _last_weaver_dims.x - 2)
	var ty := clampi(int(floor(local.y / scale)), 1, _last_weaver_dims.y - 2)
	var res: Dictionary = _host.sim.weaver_set_sect_pick(tx, ty)
	if not bool(res.get("ok", false)):
		return
	if not bool(res.get("walkable", false)):
		if _sect_pick_lbl != null:
			_sect_pick_lbl.text = "Tile [%d,%d] (%s) is impassable. Click a walkable land tile." % [tx, ty, str(res.get("terrain", ""))]
		return
	_sect_pick_xy = Vector2i(tx, ty)
	if _sect_pick_lbl != null:
		_sect_pick_lbl.text = "Sect Site [%d,%d]: %s · %s | %s | %s | Near: %s" % [
			tx, ty, str(res.get("province", "")), str(res.get("terrain", "")),
			str(res.get("qi_label", "")), str(res.get("resources", "")), str(res.get("nearest_site", "")),
		]
	var snap: Dictionary = _host.sim.weaver_step(0)
	apply_weaver_snapshot(snap)


func refresh_weaver_encyclopedia() -> void:
	if _host == null or _host.sim == null or _weaver_legend_lbl == null:
		return
	for i in _weaver_cat_btns.size():
		_host._theme.restyle_button(_weaver_cat_btns[i], _host._col_bg, _host._col_panel, _host._col_hi, _host._col_text, _host._col_dim, i == weaver_category, 10)
	var arr: PackedStringArray = _host.sim.weaver_encyclopedia(weaver_category)
	_weaver_legend_lbl.text = "\n".join(arr) if not arr.is_empty() else "(Press Play or +50 Yrs to weave history.)"


func tick(delta: float) -> void:
	if _host == null or not _host.visible or not weaver_playing:
		return
	weaver_accum += delta
	if weaver_accum >= 0.12:
		weaver_accum = 0.0
		step_weaver(10)


func cleanup_refs() -> void:
	weaver_playing = false
	weaver_accum = 0.0
	if _weaver_map_tex != null:
		_weaver_map_tex.texture = null
	_weaver_map_cache.clear()
	_last_weaver_sects_status.clear()
	custom_sects.clear()
	_s5_skip_btns.clear()
	_density_lbls.clear()
	_weaver_cat_btns.clear()
	_s5_new_world_split = null
	_s5_same_world_card = null
	_s5_same_world_lbl = null
	_s5_left_scroll = null
	_s5_right_scroll = null
	_size_btns_row = null
	_seed_edit = null
	_weaver_span_opt = null
	_weaver_play_btn = null
	_weaver_status_lbl = null
	_weaver_counts_lbl = null
	_weaver_map_tex = null
	_sect_pick_lbl = null
	_weaver_legend_lbl = null
	_sect_name_edit = null
	_sect_trad_opt = null
	_sect_elem_opt = null
	_sect_yr_opt = null
	_sect_fate_btn = null
	_sect_list_vbox = null
	_sect_count_lbl = null
	_host = null
