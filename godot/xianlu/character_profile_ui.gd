class_name CharacterProfileUI
extends Control
## Phase 5 (`v0.5.30`): Graphical Split-Pane Character Status & Lineage Studio (`f`).
## Matches the approved visual prototype with Persistent Left Hero Column + 6 card-based tabs,
## 3-state identity portraits (Known Face / Masked Figure / Unknown Rumor), and direct Tab 2
## Paper-Doll **Unequip** & inline **Gear Swap** (`[±ATK / ±DEF / Δwt]` deltas from Pack & Rings).

signal action_executed(msg: String)
signal vanity_mirror_requested()
signal closed()

const TAB_LABELS := [
	"1. Overview",
	"2. Body & Gear",
	"3. Paths & Karma",
	"4. Skills & Arts",
	"5. Rings & Pack",
	"6. Bonds & Standing",
]

var ui_theme
var sim: XianluSim
var panel: PanelContainer
var title_lbl: Label
var intel_pill_lbl: Label
var mirror_btn: Button
var probe_btn: Button
var tab_btns: Array[Button] = []
var status_toast_lbl: Label

# Left Persistent Hero Column
var hero_col: VBoxContainer
var portrait_frame: PanelContainer
var portrait_tex: TextureRect
var _portrait_cache := []
var identity_badge_panel: PanelContainer
var identity_badge_lbl: Label
var hero_name_lbl: Label
var hero_epithet_lbl: Label
var hero_realm_lbl: Label
var hero_meta_lbl: Label
var hp_bar: ProgressBar
var hp_val_lbl: Label
var qi_bar: ProgressBar
var qi_val_lbl: Label
var prog_bar: ProgressBar
var prog_val_lbl: Label
var san_bar: ProgressBar
var san_val_lbl: Label
var chip_atk_lbl: Label
var chip_def_lbl: Label
var chip_spd_lbl: Label
var chip_load_lbl: Label
var aura_btn: Button
var badges_flow: HFlowContainer

# Right Scrollable Tab Content
var content_scroll: ScrollContainer
var content_vbox: VBoxContainer

var _skill_filter := "all"
var _swap_slot_idx := -1
var _last_sig := ""
var _last_data: Dictionary = {}
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1.0, -1.0)


func setup(p_theme, p_sim: XianluSim) -> void:
	ui_theme = p_theme
	sim = p_sim
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	z_index = 44
	visible = false

	panel = PanelContainer.new()
	panel.mouse_filter = Control.MOUSE_FILTER_STOP
	panel.clip_contents = true
	if ui_theme != null:
		ui_theme.apply_panel_material(panel, "lacquer", 10)
	else:
		var ps := StyleBoxFlat.new()
		ps.bg_color = Color(0.055, 0.075, 0.095, 0.97)
		ps.border_color = Color(0.84, 0.69, 0.36, 0.95)
		ps.set_border_width_all(2)
		ps.set_corner_radius_all(0)
		ps.content_margin_left = 10
		ps.content_margin_right = 10
		ps.content_margin_top = 8
		ps.content_margin_bottom = 8
		panel.add_theme_stylebox_override("panel", ps)
	add_child(panel)

	var root := VBoxContainer.new()
	root.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	root.size_flags_vertical = Control.SIZE_EXPAND_FILL
	root.add_theme_constant_override("separation", 6)
	panel.add_child(root)

	# --- Header Bar ---
	var hdr := HBoxContainer.new()
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.add_theme_constant_override("separation", 6)
	hdr.gui_input.connect(_on_hdr_input)
	root.add_child(hdr)

	title_lbl = _lbl("⠿ Character Status & Lineage", 14, Color.html("#f2da8c"), false)
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_lbl.mouse_filter = Control.MOUSE_FILTER_PASS
	hdr.add_child(title_lbl)

	intel_pill_lbl = _lbl("", 11, Color.html("#7edfd4"), false)
	hdr.add_child(intel_pill_lbl)

	mirror_btn = _btn("🪞 Vanity Mirror", 11, true)
	mirror_btn.visible = false
	mirror_btn.pressed.connect(func() -> void: vanity_mirror_requested.emit())
	hdr.add_child(mirror_btn)

	probe_btn = _btn("👁 Probe Aura (P)", 11, true)
	probe_btn.set_meta("tut_id", "btn:probe")
	probe_btn.visible = false
	probe_btn.pressed.connect(func() -> void: _do_action("probe", 0, 0))
	hdr.add_child(probe_btn)

	var close_btn := _btn("✕ Close (Esc)", 11, false)
	close_btn.pressed.connect(close_panel)
	hdr.add_child(close_btn)

	# --- 6-Tab Bar ---
	var tab_scroll := ScrollContainer.new()
	tab_scroll.custom_minimum_size = Vector2(0, 32)
	tab_scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	tab_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	if ui_theme != null:
		ui_theme.configure_touch_scroll(tab_scroll)
	root.add_child(tab_scroll)

	var tab_row := HBoxContainer.new()
	tab_row.add_theme_constant_override("separation", 5)
	tab_scroll.add_child(tab_row)
	for i in TAB_LABELS.size():
		var ti: int = i
		var tb := _btn(TAB_LABELS[i], 11, i == 0)
		tb.custom_minimum_size = Vector2(0, 28)
		tb.pressed.connect(func() -> void:
			_swap_slot_idx = -1
			_do_action("set_tab", ti, 0)
		)
		tab_row.add_child(tb)
		tb.set_meta("tut_id", "tab:" + str(i))
		tab_btns.append(tb)

	status_toast_lbl = _lbl("", 11, Color.html("#8ee8c8"), false)
	status_toast_lbl.visible = false
	root.add_child(status_toast_lbl)

	# --- Split-Pane Body ---
	var body := HBoxContainer.new()
	body.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	root.add_child(body)

	var hero_scroll := ScrollContainer.new()
	hero_scroll.name = "HeroScroll"
	hero_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	hero_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	hero_scroll.custom_minimum_size = Vector2(262, 0)
	if ui_theme != null:
		ui_theme.configure_touch_scroll(hero_scroll)
	body.add_child(hero_scroll)

	var hero_card := _card(Color(0.08, 0.11, 0.14, 0.98), Color(0.55, 0.46, 0.25, 0.85), 8, 8)
	hero_card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hero_scroll.add_child(hero_card)

	hero_col = VBoxContainer.new()
	hero_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hero_col.add_theme_constant_override("separation", 5)
	hero_card.add_child(hero_col)

	_build_hero_column()

	var right_card := _card(Color(0.065, 0.09, 0.115, 0.96), Color(0.30, 0.36, 0.42, 0.7), 6, 8)
	right_card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_card.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_child(right_card)

	content_scroll = ScrollContainer.new()
	content_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	content_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	content_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	if ui_theme != null:
		ui_theme.configure_touch_scroll(content_scroll)
	right_card.add_child(content_scroll)

	content_vbox = VBoxContainer.new()
	content_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	content_vbox.add_theme_constant_override("separation", 7)
	content_scroll.add_child(content_vbox)


func _build_hero_column() -> void:
	var pwrap := CenterContainer.new()
	hero_col.add_child(pwrap)

	portrait_frame = _card(Color(0.04, 0.05, 0.07, 1.0), Color.html("#d4af5c"), 6, 4)
	pwrap.add_child(portrait_frame)

	portrait_tex = TextureRect.new()
	portrait_tex.custom_minimum_size = Vector2(144, 144)
	portrait_tex.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	portrait_tex.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	portrait_tex.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	portrait_frame.add_child(portrait_tex)

	var bwrap := CenterContainer.new()
	hero_col.add_child(bwrap)
	identity_badge_panel = _card(Color(0.11, 0.18, 0.19, 1.0), Color.html("#52c9b2"), 4, 2)
	bwrap.add_child(identity_badge_panel)
	identity_badge_lbl = _lbl("Known Face", 10, Color.html("#9ff0e0"), false)
	identity_badge_panel.add_child(identity_badge_lbl)

	hero_name_lbl = _lbl("Wanderer", 15, Color.html("#f4eedf"), false)
	hero_name_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	hero_name_lbl.clip_text = true
	hero_name_lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	hero_name_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hero_col.add_child(hero_name_lbl)

	hero_epithet_lbl = _lbl("", 11, Color.html("#f2c86b"), false)
	hero_epithet_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	hero_epithet_lbl.clip_text = true
	hero_epithet_lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	hero_epithet_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hero_epithet_lbl.visible = false
	hero_col.add_child(hero_epithet_lbl)

	hero_realm_lbl = _lbl("Mortal", 11, Color.html("#7edfd4"), false)
	hero_realm_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	hero_realm_lbl.clip_text = true
	hero_realm_lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	hero_col.add_child(hero_realm_lbl)

	hero_meta_lbl = _lbl("", 10, Color.html("#9fb0bd"), false)
	hero_meta_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	hero_meta_lbl.clip_text = true
	hero_meta_lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	hero_col.add_child(hero_meta_lbl)

	var vitals_pairs := [
		["HP", Color.html("#d95353")],
		["Qi", Color.html("#4eb8cf")],
		["Dao", Color.html("#b08ae6")],
		["Sanity", Color.html("#e0b254")],
	]
	for i in vitals_pairs.size():
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 6)
		hero_col.add_child(row)
		var kl := _lbl(str(vitals_pairs[i][0]), 10, Color.html("#c8d0d6"), false)
		kl.custom_minimum_size = Vector2(36, 0)
		row.add_child(kl)
		var bar := _make_bar(vitals_pairs[i][1], 14.0)
		bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.add_child(bar)
		var vl := _lbl(", ", 10, Color.html("#ece6d8"), false)
		vl.custom_minimum_size = Vector2(62, 0)
		vl.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		row.add_child(vl)
		match i:
			0:
				hp_bar = bar
				hp_val_lbl = vl
			1:
				qi_bar = bar
				qi_val_lbl = vl
			2:
				prog_bar = bar
				prog_val_lbl = vl
			3:
				san_bar = bar
				san_val_lbl = vl

	var cgrid := GridContainer.new()
	cgrid.columns = 2
	cgrid.add_theme_constant_override("h_separation", 4)
	cgrid.add_theme_constant_override("v_separation", 4)
	hero_col.add_child(cgrid)

	chip_atk_lbl = _add_stat_chip(cgrid, "ATK", ", ")
	chip_def_lbl = _add_stat_chip(cgrid, "DEF", ", ")
	chip_spd_lbl = _add_stat_chip(cgrid, "SPD", ", ")
	chip_load_lbl = _add_stat_chip(cgrid, "LOAD", ", ")

	aura_btn = _btn("Aura: Restrained", 10, false)
	aura_btn.custom_minimum_size = Vector2(0, 26)
	aura_btn.pressed.connect(func() -> void: _do_action("cycle_aura", 0, 0))
	hero_col.add_child(aura_btn)

	badges_flow = HFlowContainer.new()
	badges_flow.add_theme_constant_override("h_separation", 4)
	badges_flow.add_theme_constant_override("v_separation", 4)
	hero_col.add_child(badges_flow)


func _add_stat_chip(grid: GridContainer, cap: String, val: String) -> Label:
	var c := _card(Color(0.05, 0.075, 0.10, 0.95), Color(0.32, 0.38, 0.44, 0.65), 4, 4)
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var hb := HBoxContainer.new()
	hb.add_theme_constant_override("separation", 4)
	c.add_child(hb)
	var cl := _lbl(cap, 10, Color.html("#97a8b4"), false)
	hb.add_child(cl)
	var vl := _lbl(val, 10, Color.html("#f2da8c"), false)
	vl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	vl.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	hb.add_child(vl)
	grid.add_child(c)
	return vl


func apply_layout() -> void:
	if panel == null:
		return
	var vp := get_viewport_rect().size
	if vp.x <= 10.0 or vp.y <= 10.0:
		return
	var compact := vp.x < 900.0 or vp.y < 520.0
	var pw := clampf(vp.x * (0.96 if compact else 0.86), 540.0, 1120.0)
	var ph := clampf(vp.y * (0.94 if compact else 0.84), 310.0, 640.0)
	panel.size = Vector2(pw, ph)
	if portrait_tex != null:
		var ps := 96.0 if compact else 144.0
		portrait_tex.custom_minimum_size = Vector2(ps, ps)
	var hscr := panel.find_child("HeroScroll", true, false) as ScrollContainer
	if hscr != null:
		hscr.custom_minimum_size = Vector2(196, 0) if compact else Vector2(262, 0)
	if _custom_pos.x >= 0.0:
		panel.position = Vector2(
			clampf(_custom_pos.x, 4.0, maxf(4.0, vp.x - pw - 4.0)),
			clampf(_custom_pos.y, 4.0, maxf(4.0, vp.y - ph - 4.0))
		)
	else:
		panel.position = Vector2(maxf(4.0, (vp.x - pw) * 0.5), maxf(4.0, (vp.y - ph) * 0.5))


func open_self(tab_idx: int = -1) -> void:
	if sim == null:
		return
	_swap_slot_idx = -1
	_last_sig = ""
	var t := tab_idx if tab_idx >= 0 else 0
	sim.character_profile_studio_action("open_self", t, 0)
	visible = true
	apply_layout()
	refresh_if_active(true)


func open_entity(target_sid: int, tab_idx: int = 0) -> void:
	if sim == null:
		return
	_swap_slot_idx = -1
	_last_sig = ""
	sim.character_profile_studio_action("open_entity", tab_idx, target_sid)
	visible = true
	apply_layout()
	refresh_if_active(true)


func open_swap_drawer(part_idx: int) -> void:
	_swap_slot_idx = part_idx
	_last_sig = ""
	refresh_if_active(true)


func set_tab(tab_idx: int) -> void:
	_swap_slot_idx = -1
	_do_action("set_tab", clampi(tab_idx, 0, 5), 0)


func close_panel() -> void:
	visible = false
	_swap_slot_idx = -1
	_last_sig = ""
	if sim != null:
		sim.character_profile_studio_action("close", 0, 0)
	closed.emit()


func handle_key(key: int) -> bool:
	if not visible:
		return false
	if key == KEY_ESCAPE or key == KEY_F:
		close_panel()
		return true
	if key >= KEY_1 and key <= KEY_6:
		set_tab(key - KEY_1)
		return true
	if key == KEY_TAB:
		set_tab((int(_last_data.get("active_tab", 0)) + 1) % 6)
		return true
	if key == KEY_P and bool(_last_data.get("can_probe", false)):
		_do_action("probe", 0, 0)
		return true
	return false


func refresh_if_active(force: bool = false) -> void:
	if sim == null:
		visible = false
		return
	var raw: String = sim.character_profile_studio_json(_skill_filter, _swap_slot_idx)
	if raw == "" or raw == "{\"active\":false}":
		if visible:
			visible = false
			_last_sig = ""
		return
	var parsed = JSON.parse_string(raw)
	if not (parsed is Dictionary) or not bool(parsed.get("active", false)):
		if visible:
			visible = false
			_last_sig = ""
		return
	if not visible:
		visible = true
		apply_layout()
	var sig := "%s|%d|%s" % [_skill_filter, _swap_slot_idx, raw]
	if not force and sig == _last_sig:
		return
	_last_sig = sig
	_last_data = parsed
	_render(parsed)


func _do_action(act: String, arg_idx: int, item_sid: int) -> void:
	if sim == null:
		return
	var res_raw: String = sim.character_profile_studio_action(act, arg_idx, item_sid)
	var res = JSON.parse_string(res_raw)
	if res is Dictionary:
		var msg := str(res.get("message", ""))
		if msg != "":
			status_toast_lbl.text = msg
			status_toast_lbl.visible = true
			status_toast_lbl.add_theme_color_override(
				"font_color",
				Color.html("#8ee8c8") if bool(res.get("ok", false)) else Color.html("#f08080")
			)
		if act == "equip_slot" and bool(res.get("ok", false)):
			_swap_slot_idx = -1
		action_executed.emit(msg)
	_last_sig = ""
	refresh_if_active(true)


func _render(d: Dictionary) -> void:
	var is_player := bool(d.get("is_player", false))
	var id_state := str(d.get("identity_state", "known"))
	var disp_name := str(d.get("display_name", "Wanderer"))
	var intel_k := int(d.get("intel_known", 6))
	var intel_t := int(d.get("intel_total", 6))
	title_lbl.text = "⠿ %s" % ("Character Status & Lineage" if is_player else "Inspect: %s" % disp_name)
	intel_pill_lbl.text = "" if is_player else "Intel %d/%d" % [intel_k, intel_t]
	mirror_btn.visible = is_player and bool(d.get("near_vanity_mirror", false))
	probe_btn.visible = bool(d.get("can_probe", false))

	var active_tab := clampi(int(d.get("active_tab", 0)), 0, 5)
	for i in tab_btns.size():
		_style_tab(tab_btns[i], i == active_tab)

	# 3-State Identity Portrait (or framed sprite portrait card) & Frame Accent
	var rgba: PackedByteArray = sim.character_profile_portrait_rgba()
	if rgba.size() == 96 * 96 * 4:
		portrait_tex.visible = true
		ui_theme.update_rgba_texture(portrait_tex, _portrait_cache, 96, 96, rgba)
	else:
		portrait_tex.texture = null
	var border_col := Color.html("#d4af5c")
	var badge_bg := Color(0.11, 0.18, 0.19, 1.0)
	if id_state == "masked":
		border_col = Color.html("#e06c6c")
		badge_bg = Color(0.24, 0.10, 0.12, 1.0)
	elif id_state == "silhouette":
		border_col = Color.html("#6e8496")
		badge_bg = Color(0.10, 0.13, 0.17, 1.0)
	var pf_cur: StyleBox = portrait_frame.get_theme_stylebox("panel")
	if pf_cur is StyleBoxFlat:
		var pf_st: StyleBoxFlat = (pf_cur as StyleBoxFlat).duplicate()
		pf_st.border_color = border_col
		portrait_frame.add_theme_stylebox_override("panel", pf_st)
	else:
		portrait_frame.self_modulate = border_col.lerp(Color.WHITE, 0.35)
	var ib_cur: StyleBox = identity_badge_panel.get_theme_stylebox("panel")
	if ib_cur is StyleBoxFlat:
		var ib_st: StyleBoxFlat = (ib_cur as StyleBoxFlat).duplicate()
		ib_st.bg_color = badge_bg
		ib_st.border_color = border_col
		identity_badge_panel.add_theme_stylebox_override("panel", ib_st)
	else:
		identity_badge_panel.self_modulate = border_col.lerp(Color.WHITE, 0.25)
	identity_badge_lbl.text = str(d.get("identity_label", "Known Face"))
	identity_badge_lbl.add_theme_color_override("font_color", border_col.lightened(0.25))

	hero_name_lbl.text = disp_name
	var ot := str(d.get("official_title", ""))
	var ep := str(d.get("epithet", ""))
	var combined_title := ""
	if ot != "" and ep != "":
		combined_title = "%s · « %s »" % [ot, ep]
	elif ot != "":
		combined_title = ot
	elif ep != "":
		combined_title = "« %s »" % ep
	hero_epithet_lbl.visible = combined_title != ""
	hero_epithet_lbl.text = combined_title
	hero_realm_lbl.text = str(d.get("realm_badge", "Mortal"))
	hero_meta_lbl.text = "%s · %s" % [str(d.get("species_line", "")), str(d.get("age_sex_lifespan", ""))]

	_set_bar(hp_bar, hp_val_lbl, float(d.get("hp_cur", 0)), float(d.get("hp_max", 1)), str(d.get("hp_text", ", ")))
	_set_bar(qi_bar, qi_val_lbl, float(d.get("qi_cur", 0)), float(d.get("qi_max", 1)), str(d.get("qi_text", ", ")))
	_set_bar(prog_bar, prog_val_lbl, float(d.get("prog_cur", 0)), float(d.get("prog_max", 1)), str(d.get("prog_text", ", ")))
	_set_bar(san_bar, san_val_lbl, float(d.get("sanity_val", 100)), 100.0, "%d/100" % int(d.get("sanity_val", 100)))

	chip_atk_lbl.text = str(d.get("atk_text", ", "))
	var armor_v := int(d.get("armor", -1))
	chip_def_lbl.text = "???" if armor_v < 0 else str(armor_v)
	var spd_v := int(d.get("speed", -1))
	chip_spd_lbl.text = "???" if spd_v < 0 else ("%d (%.2fx)" % [spd_v, float(spd_v) / 100.0])
	chip_load_lbl.text = str(d.get("load_text", ", "))

	aura_btn.visible = is_player
	if is_player:
		aura_btn.text = "Aura: %s (Cycle)" % str(d.get("aura_stance", "Restrained"))

	_clear(badges_flow)
	for b in d.get("badges", []):
		badges_flow.add_child(_pill(str(b), Color.html("#d97e54")))

	_clear(content_vbox)
	match active_tab:
		0: _render_tab_overview(d.get("overview", {}), d)
		1: _render_tab_body(d.get("body", {}), is_player)
		2: _render_tab_paths(d.get("paths", {}))
		3: _render_tab_skills(d.get("skills_tab", {}))
		4: _render_tab_wealth(d.get("wealth", {}))
		_: _render_tab_bonds(d.get("bonds", {}), is_player)


func _render_tab_overview(ov: Dictionary, root_d: Dictionary) -> void:
	# 5-Stat Persona Card
	var pcard := _section_card("Five-Stat Persona & Bearing")
	if not bool(ov.get("persona_known", false)):
		pcard.add_child(_lbl("Visage & Psyche: ??? (Converse or Probe Aura to read their bearing.)", 11, Color.html("#8da0ad"), true))
	else:
		for st in ov.get("five_stats", []):
			if not (st is Dictionary):
				continue
			var row := HBoxContainer.new()
			row.add_theme_constant_override("separation", 8)
			pcard.add_child(row)
			var kl := _lbl(str(st.get("key", "")), 11, Color.html("#f2da8c"), false)
			kl.custom_minimum_size = Vector2(92, 0)
			row.add_child(kl)
			var val := float(st.get("value", 50))
			var bar := _make_bar(Color.html("#52c9b2"), 13.0)
			bar.custom_minimum_size = Vector2(120, 13)
			bar.max_value = 100.0
			bar.value = clampf(val, 0.0, 100.0)
			row.add_child(bar)
			var vl := _lbl("%d" % int(val), 11, Color.html("#f4eedf"), false)
			vl.custom_minimum_size = Vector2(30, 0)
			vl.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
			row.add_child(vl)
			var nl := _lbl(str(st.get("note", "")), 10, Color.html("#98aab6"), false)
			nl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			nl.clip_text = true
			row.add_child(nl)
		var vrow := HFlowContainer.new()
		vrow.add_theme_constant_override("h_separation", 6)
		vrow.add_theme_constant_override("v_separation", 4)
		pcard.add_child(vrow)
		vrow.add_child(_pill("Visage: %s" % str(ov.get("beauty_text", "")), Color.html("#d4af5c")))
		vrow.add_child(_pill("Hygiene: %s" % str(ov.get("hygiene_text", "")), Color.html("#6cc7d9")))
		vrow.add_child(_pill("Sanity: %s" % str(ov.get("sanity_text", "")), Color.html("#e0b254")))
		var botch := int(ov.get("sculpt_botches", 0))
		if botch > 0:
			vrow.add_child(_pill("Bone-Sculpt Scars: %d" % botch, Color.html("#e06c6c")))
	content_vbox.add_child(pcard.get_parent())

	# Spirit Root & Innate Physiques Card
	var rcard := _section_card("Spirit Root & Innate Physiques")
	if not bool(ov.get("root_known", false)):
		rcard.add_child(_lbl("Spirit root & physique: ??? (hidden behind spiritual fog).", 11, Color.html("#8da0ad"), true))
	else:
		var sr = ov.get("spirit_root", null)
		if sr is Dictionary:
			rcard.add_child(_lbl("Root: %s  (%d%% Cultivation Speed)" % [str(sr.get("name", "")), int(sr.get("speed_pct", 100))], 12, Color.html("#7edfd4"), false))
		else:
			rcard.add_child(_lbl("Root: None / Rootless Mortal Vessel", 11, Color.html("#c8d0d6"), false))
		for ph in ov.get("physiques", []):
			if ph is Dictionary:
				rcard.add_child(_lbl("★ %s, %s" % [str(ph.get("name", "")), str(ph.get("desc", ""))], 11, Color.html("#f2da8c"), true))
	var mishap := str(ov.get("mishap_warning", ""))
	if mishap != "":
		rcard.add_child(_lbl("⚠ Active Qi Mishap: %s" % mishap, 11, Color.html("#f07878"), true))
	var ov_muts: Array = ov.get("mutations", [])
	if not ov_muts.is_empty():
		var mrow := HFlowContainer.new()
		mrow.add_theme_constant_override("h_separation", 5)
		mrow.add_theme_constant_override("v_separation", 4)
		rcard.add_child(mrow)
		for raw_m in ov_muts:
			if raw_m is Dictionary:
				var md: Dictionary = raw_m
				var mcol := Color.html("#e06c6c") if bool(md.get("harmful", false)) else Color.html("#7edfd4")
				mrow.add_child(_pill(str(md.get("badge", md.get("name", ""))), mcol))
	var trib := str(ov.get("pending_tribulation", ""))
	if trib != "":
		rcard.add_child(_lbl("⚡ Pending Tribulation: %s" % trib, 11, Color.html("#f07878"), true))
	var core := str(ov.get("golden_core", ""))
	if core != "":
		rcard.add_child(_lbl("◎ Golden Core: %s" % core, 11, Color.html("#f2c86b"), false))
	content_vbox.add_child(rcard.get_parent())

	# Temperament & Origin Card
	var tcard := _section_card("Nature, Allegiance & Origin")
	var alg := HFlowContainer.new()
	alg.add_theme_constant_override("h_separation", 6)
	tcard.add_child(alg)
	alg.add_child(_pill("Faction: %s" % str(root_d.get("allegiance", "Independent")), Color.html("#98aab6")))
	var cl := str(root_d.get("clan_line", ""))
	if cl != "":
		alg.add_child(_pill("Clan: %s" % cl, Color.html("#d4af5c")))
	for tr in ov.get("traits", []):
		if tr is Dictionary:
			tcard.add_child(_lbl("• %s, %s" % [str(tr.get("name", "")), str(tr.get("desc", ""))], 11, Color.html("#e4decb"), true))
	var od := str(ov.get("origin_desc", ""))
	if od != "":
		tcard.add_child(_lbl(od, 10, Color.html("#96a8b5"), true))
	content_vbox.add_child(tcard.get_parent())

	# Phase 6: Titles (Minghao) & Street Epithets (Waihao) Ledger
	var tl: Dictionary = root_d.get("titles_ledger", {})
	var is_self := bool(root_d.get("is_player", false))
	var id_st := str(root_d.get("identity_state", "known"))
	var ecard := _section_card("Titles (Minghao) & Street Epithets (Waihao)")
	var active_mod := str(tl.get("active_modifiers", "Pure Fame"))
	var mask_tag := "  [Masked Alias Ledger]" if bool(tl.get("masked_view", false)) else ""
	ecard.add_child(_lbl("Active Modifiers: %s%s" % [active_mod, mask_tag], 11, Color.html("#7edfd4"), false))
	if not is_self:
		if id_st == "silhouette":
			ecard.add_child(_lbl("Titles & reputation veiled behind rumors (???).", 11, Color.html("#8da0ad"), true))
		else:
			var n_off := str(tl.get("active_official_label", ""))
			var n_epi := str(tl.get("active_epithet_label", ""))
			ecard.add_child(_lbl("Official Office: %s" % (n_off if n_off != "" else "None"), 11, Color.html("#f2da8c"), false))
			ecard.add_child(_lbl("Street Epithet: %s" % (("« %s »" % n_epi) if n_epi != "" else "Unmarked"), 11, Color.html("#e4decb"), false))
	else:
		ecard.add_child(_lbl("Official Titles (Minghao, freely switchable):", 10, Color.html("#c8d0d6"), false))
		var oflow := HFlowContainer.new()
		oflow.add_theme_constant_override("h_separation", 5)
		oflow.add_theme_constant_override("v_separation", 4)
		ecard.add_child(oflow)
		var off_none_btn := _btn("None", 10, str(tl.get("active_official", "")) == "")
		off_none_btn.pressed.connect(func() -> void: _do_action("select_official_title", -1, 0))
		oflow.add_child(off_none_btn)
		var officials: Array = tl.get("officials", [])
		for oi in officials.size():
			var oentry = officials[oi]
			if not (oentry is Dictionary):
				continue
			var oact := bool(oentry.get("active", false))
			var obtn := _btn("%s%s" % ["✓ " if oact else "", str(oentry.get("label", ""))], 10, oact)
			obtn.tooltip_text = str(oentry.get("source", ""))
			var cap_oi := oi
			obtn.pressed.connect(func() -> void: _do_action("select_official_title", cap_oi, 0))
			oflow.add_child(obtn)

		ecard.add_child(_lbl("Witnessed Street Epithets (Waihao, 🔒 Sticky cannot unequip for free):", 10, Color.html("#c8d0d6"), false))
		var eflow := HFlowContainer.new()
		eflow.add_theme_constant_override("h_separation", 5)
		eflow.add_theme_constant_override("v_separation", 4)
		ecard.add_child(eflow)
		var epi_clear_btn := _btn("Clear", 10, false)
		epi_clear_btn.pressed.connect(func() -> void: _do_action("select_epithet", -1, 0))
		eflow.add_child(epi_clear_btn)
		var epithets: Array = tl.get("epithets", [])
		for ei in epithets.size():
			var eentry = epithets[ei]
			if not (eentry is Dictionary):
				continue
			var eact := bool(eentry.get("active", false))
			var esticky := bool(eentry.get("sticky", false))
			var prefix := "🔒 " if esticky else ("✓ " if eact else "")
			var ebtn := _btn("%s«%s» (P%d)" % [prefix, str(eentry.get("label", "")), int(eentry.get("prestige", 0))], 10, eact)
			ebtn.tooltip_text = "%s\n%s" % [str(eentry.get("reason", "")), str(eentry.get("modifiers", ""))]
			if esticky:
				ebtn.add_theme_color_override("font_color", Color.html("#f0a090"))
			var cap_ei := ei
			ebtn.pressed.connect(func() -> void: _do_action("select_epithet", cap_ei, 0))
			eflow.add_child(ebtn)
		var spin_cost := int(tl.get("spin_cost", 25))
		var spin_btn := _btn("Pay Tianji Storytellers: Spin New Legend (%dc)" % spin_cost, 10, false)
		spin_btn.pressed.connect(func() -> void: _do_action("spin_new_legend", 0, 0))
		ecard.add_child(spin_btn)
	content_vbox.add_child(ecard.get_parent())


func _render_tab_body(b: Dictionary, is_player: bool) -> void:
	if not bool(b.get("known", false)):
		var vc := _section_card("Body & Meridian Network")
		vc.add_child(_lbl("Meridians & equipped gear are veiled (spar, bond, or Probe Aura with P).", 11, Color.html("#8da0ad"), true))
		content_vbox.add_child(vc.get_parent())
		return

	var hdr_row := HFlowContainer.new()
	hdr_row.add_theme_constant_override("h_separation", 6)
	hdr_row.add_theme_constant_override("v_separation", 4)
	content_vbox.add_child(hdr_row)
	var flow_pct := int(b.get("qi_flow_pct", 100))
	hdr_row.add_child(_pill("Qi Flow Capacity: %d%%" % flow_pct, Color.html("#52c9b2") if flow_pct >= 75 else Color.html("#e06c6c")))
	var sp_p := int(b.get("speed_penalty", 0))
	var ac_p := int(b.get("acc_penalty", 0))
	if sp_p != 0 or ac_p != 0:
		hdr_row.add_child(_pill("Injury Penalties: SPD %+d / ACC %+d" % [sp_p, ac_p], Color.html("#e06c6c")))

	var gsum: Dictionary = b.get("gear_summary", {})
	var asets: Array = b.get("active_sets", [])
	if int(gsum.get("atk_res", 0)) > 0 or int(gsum.get("def_res", 0)) > 0 or int(gsum.get("hp_pct", 0)) > 0 or int(gsum.get("qi_pct", 0)) > 0 or asets.size() > 0:
		var gcard := _section_card("Gear Resonance & Active Sets")
		var rparts: Array[String] = []
		if int(gsum.get("atk_res", 0)) > 0:
			rparts.append("ATK Res +%d%%" % int(gsum.get("atk_res", 0)))
		if int(gsum.get("def_res", 0)) > 0:
			rparts.append("DEF Res +%d%%" % int(gsum.get("def_res", 0)))
		if int(gsum.get("hp_pct", 0)) > 0:
			rparts.append("HP +%d%%" % int(gsum.get("hp_pct", 0)))
		if int(gsum.get("qi_pct", 0)) > 0:
			rparts.append("Qi +%d%%" % int(gsum.get("qi_pct", 0)))
		if int(gsum.get("crit", 0)) > 0:
			rparts.append("Crit +%d%%" % int(gsum.get("crit", 0)))
		if int(gsum.get("lifesteal", 0)) > 0:
			rparts.append("LS +%d%%" % int(gsum.get("lifesteal", 0)))
		if int(gsum.get("rend", 0)) > 0:
			rparts.append("Rend +%d%%" % int(gsum.get("rend", 0)))
		if int(gsum.get("trib_ward", 0)) > 0:
			rparts.append("Trib Ward +%d%%" % int(gsum.get("trib_ward", 0)))
		if bool(gsum.get("weiya_pierce", false)):
			rparts.append("Weiya Pierce")
		if !rparts.is_empty():
			gcard.add_child(_lbl(" · ".join(rparts), 11, Color.html("#7edfd4"), true))
		for aset in asets:
			if aset is Dictionary:
				var blist: Array = aset.get("bonuses", [])
				var bstrs: Array[String] = []
				for bt in blist:
					bstrs.append(str(bt))
				gcard.add_child(_lbl("Set: %s (%d/4) - %s" % [str(aset.get("name", "")), int(aset.get("count", 0)), " | ".join(bstrs)], 10, Color.html("#f2da8c"), true))
		content_vbox.add_child(gcard.get_parent())

	var ecard := _section_card("External Paper-Doll & Direct Gear Swap" if is_player else "External Limbs & Equipped Gear")
	var slots: Array = b.get("paper_doll_slots", [])
	var swap_idx := int(b.get("swap_slot_idx", -1))
	var candidates: Array = b.get("swap_candidates", [])

	for raw_s in slots:
		if not (raw_s is Dictionary):
			continue
		var s: Dictionary = raw_s
		var part_idx := int(s.get("part_idx", 0))
		var healthy := bool(s.get("healthy", true))
		var severed := bool(s.get("severed", false))
		var eq_name := str(s.get("equipped_name", ""))
		var row_card := _card(Color(0.08, 0.115, 0.145, 0.96), Color.html("#e06c6c") if not healthy else Color(0.28, 0.36, 0.42, 0.7), 6, 5)
		var rvb := VBoxContainer.new()
		rvb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		rvb.add_theme_constant_override("separation", 4)
		row_card.add_child(rvb)

		var top_r := HBoxContainer.new()
		top_r.add_theme_constant_override("separation", 6)
		rvb.add_child(top_r)

		var icon_rect := _make_item_icon(str(s.get("sprite_key", "")), str(s.get("sprite_tags", "")), 28)
		top_r.add_child(icon_rect)

		var slot_info := VBoxContainer.new()
		slot_info.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		slot_info.add_theme_constant_override("separation", 1)
		top_r.add_child(slot_info)

		var sh := HBoxContainer.new()
		sh.add_theme_constant_override("separation", 6)
		slot_info.add_child(sh)
		var sn := _lbl(str(s.get("part_name", "")), 12, Color.html("#f2da8c"), false)
		sh.add_child(sn)
		sh.add_child(_pill(str(s.get("condition", "Healthy")), Color.html("#52c9b2") if healthy else Color.html("#e06c6c")))

		var eq_disp := "(Empty slot)" if eq_name == "" else eq_name
		var el := _lbl(eq_disp, 11, Color.html("#98aab6") if eq_name == "" else Color.html("#f4eedf"), false)
		el.clip_text = true
		slot_info.add_child(el)
		var est := str(s.get("equipped_stats", ""))
		if est != "":
			slot_info.add_child(_lbl(est, 10, Color.html("#7edfd4"), false))

		if is_player:
			if bool(s.get("can_swap", false)) and not severed:
				var is_open := (swap_idx == part_idx)
				var sw_btn := _btn("Close ▴" if is_open else "Swap ▾", 10, is_open)
				sw_btn.custom_minimum_size = Vector2(62, 26)
				sw_btn.pressed.connect(func() -> void:
					_swap_slot_idx = -1 if swap_idx == part_idx else part_idx
					_last_sig = ""
					refresh_if_active(true)
				)
				top_r.add_child(sw_btn)
			if bool(s.get("can_unequip", false)):
				var uq_btn := _btn("Unequip", 10, false)
				uq_btn.custom_minimum_size = Vector2(64, 26)
				uq_btn.pressed.connect(func() -> void: _do_action("unequip_slot", part_idx, 0))
				top_r.add_child(uq_btn)

		# Inline Gear Swap Candidate Drawer
		if is_player and swap_idx == part_idx:
			var drawer := _card(Color(0.05, 0.08, 0.11, 0.98), Color.html("#52c9b2"), 6, 5)
			var dvb := VBoxContainer.new()
			dvb.add_theme_constant_override("separation", 4)
			drawer.add_child(dvb)
			dvb.add_child(_lbl("Matching %s Gear in Pack & Spatial Rings:" % str(s.get("slot_kind", "")), 10, Color.html("#7edfd4"), false))
			if candidates.is_empty():
				dvb.add_child(_lbl("No matching gear in Pack or Spatial Storage Rings.", 10, Color.html("#8da0ad"), false))
			else:
				for raw_c in candidates:
					if not (raw_c is Dictionary):
						continue
					var cand: Dictionary = raw_c
					var c_sid := int(cand.get("item_sid", 0))
					var cr := HBoxContainer.new()
					cr.add_theme_constant_override("separation", 6)
					dvb.add_child(cr)
					cr.add_child(_make_item_icon(str(cand.get("sprite_key", "")), str(cand.get("sprite_tags", "")), 24))
					var cv := VBoxContainer.new()
					cv.size_flags_horizontal = Control.SIZE_EXPAND_FILL
					cv.add_theme_constant_override("separation", 0)
					cr.add_child(cv)
					var cnt := int(cand.get("count", 1))
					var nm_txt := "%s%s  [%s]" % [str(cand.get("name", "")), (" x%d" % cnt) if cnt > 1 else "", str(cand.get("source", "Pack"))]
					var nml := _lbl(nm_txt, 11, Color.html("#f4eedf"), false)
					nml.clip_text = true
					cv.add_child(nml)
					var da := int(cand.get("atk_delta", 0))
					var dd := int(cand.get("def_delta", 0))
					var d_col := Color.html("#6be09a") if (da + dd > 0) else (Color.html("#f07878") if (da + dd < 0) else Color.html("#98aab6"))
					cv.add_child(_lbl("%s  ·  %s" % [str(cand.get("delta_text", "")), str(cand.get("stats_text", ""))], 10, d_col, false))
					var eq_b := _btn("Equip", 10, true)
					eq_b.custom_minimum_size = Vector2(56, 26)
					eq_b.pressed.connect(func() -> void: _do_action("equip_slot", part_idx, c_sid))
					cr.add_child(eq_b)
			rvb.add_child(drawer)

		ecard.add_child(row_card)
	content_vbox.add_child(ecard.get_parent())

	# Mutations & Qi-Deviation Card
	var mut_list: Array = b.get("mutations", [])
	var amishap: Dictionary = b.get("active_mishap", {})
	var m_active := bool(amishap.get("active", false))
	var can_stab := bool(amishap.get("can_stabilize", false))
	var mut_card := _section_card("Mutations & Qi-Deviation")
	if m_active or (is_player and can_stab):
		var alert_col := Color.html("#e06c6c") if m_active else Color.html("#d4af5c")
		var ac := _card(Color(0.14, 0.07, 0.08, 0.96) if m_active else Color(0.09, 0.11, 0.14, 0.96), alert_col, 6, 5)
		var ahb := HBoxContainer.new()
		ahb.add_theme_constant_override("separation", 6)
		ac.add_child(ahb)
		var atxt := ("Active Qi Mishap: %s" % str(amishap.get("summary", ""))) if m_active else "Heart-demon tremors stir inside your qi channels."
		var al := _lbl(atxt, 10, Color.html("#f5a6a6") if m_active else Color.html("#f2da8c"), true)
		al.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		ahb.add_child(al)
		if is_player and can_stab:
			var sbtn := _btn("Stabilize Qi (10 Qi / 1S)", 10, true)
			sbtn.custom_minimum_size = Vector2(0, 26)
			sbtn.pressed.connect(func() -> void: _do_action("stabilize_mishap", 0, 0))
			ahb.add_child(sbtn)
		mut_card.add_child(ac)
	if mut_list.is_empty():
		mut_card.add_child(_lbl("No physical mutations or qi-deviation scars.", 10, Color.html("#8da0ad"), true))
	else:
		for raw_mu in mut_list:
			if not (raw_mu is Dictionary):
				continue
			var mu: Dictionary = raw_mu
			var mu_idx := int(mu.get("idx", 0))
			var mu_harm := bool(mu.get("harmful", false))
			var mu_col := Color.html("#e06c6c") if mu_harm else Color.html("#52c9b2")
			var mc_row := _card(Color(0.08, 0.105, 0.135, 0.96), mu_col, 6, 5)
			var mvb := VBoxContainer.new()
			mvb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			mvb.add_theme_constant_override("separation", 3)
			mc_row.add_child(mvb)

			var mtop := HBoxContainer.new()
			mtop.add_theme_constant_override("separation", 6)
			mvb.add_child(mtop)
			mtop.add_child(_lbl(str(mu.get("name", "")), 11, Color.html("#f4eedf"), false))
			mtop.add_child(_pill("Deviation" if mu_harm else "Mutation", mu_col))
			var mod_lbl := _lbl(str(mu.get("modifiers_text", "")), 10, Color.html("#f2da8c") if not mu_harm else Color.html("#f07878"), false)
			mod_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			mtop.add_child(mod_lbl)

			mvb.add_child(_lbl(str(mu.get("description", "")), 10, Color.html("#9eb0bd"), true))

			if is_player:
				var can_p := bool(mu.get("can_purge", false))
				var can_r := bool(mu.get("can_refine", false))
				if can_p or can_r:
					var act_row := HFlowContainer.new()
					act_row.add_theme_constant_override("h_separation", 6)
					act_row.add_theme_constant_override("v_separation", 4)
					mvb.add_child(act_row)
					if can_p:
						var pbtn := _btn("Purge (2S / Detox)", 10, false)
						pbtn.custom_minimum_size = Vector2(0, 26)
						pbtn.pressed.connect(func() -> void: _do_action("purge_deviation", mu_idx, 0))
						act_row.add_child(pbtn)
					if can_r:
						var rname := str(mu.get("refines_into_name", ""))
						var rbtn := _btn("Refine -> %s (2S)" % rname, 10, true)
						rbtn.custom_minimum_size = Vector2(0, 26)
						rbtn.pressed.connect(func() -> void: _do_action("refine_mutation", mu_idx, 0))
						act_row.add_child(rbtn)
			mut_card.add_child(mc_row)
	content_vbox.add_child(mut_card.get_parent())

	# 14 Internal Meridians & Dantians Grid
	var mcard := _section_card("Internal Meridians & Dantians")
	var mgrid := GridContainer.new()
	mgrid.columns = 2
	mgrid.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	mgrid.add_theme_constant_override("h_separation", 6)
	mgrid.add_theme_constant_override("v_separation", 4)
	mcard.add_child(mgrid)
	for m in b.get("internal_meridians", []):
		if not (m is Dictionary):
			continue
		var ok := bool(m.get("healthy", true))
		var mc := _card(Color(0.075, 0.105, 0.13, 0.95), Color.html("#3e8f7e") if ok else Color.html("#d95353"), 5, 4)
		mc.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		var mh := HBoxContainer.new()
		mh.add_theme_constant_override("separation", 4)
		mc.add_child(mh)
		var mn := _lbl(str(m.get("name", "")), 10, Color.html("#e4decb"), false)
		mn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		mn.clip_text = true
		mh.add_child(mn)
		mh.add_child(_lbl(str(m.get("condition", "Healthy")), 10, Color.html("#6be09a") if ok else Color.html("#f07878"), false))
		mgrid.add_child(mc)
	content_vbox.add_child(mcard.get_parent())


func _render_tab_paths(p: Dictionary) -> void:
	if not bool(p.get("known", false)):
		var vc := _section_card("Three Paths & Karma")
		vc.add_child(_lbl("Cultivation state, karma & heart demons remain veiled.", 11, Color.html("#8da0ad"), true))
		content_vbox.add_child(vc.get_parent())
		return

	var pcard := _section_card("Three Cultivation Paths")
	pcard.add_child(_lbl("Qi Path: %s  |  Method: %s (%s)" % [str(p.get("qi_realm", "")), str(p.get("method_name", "")), str(p.get("method_elem", ""))], 11, Color.html("#7edfd4"), true))
	pcard.add_child(_lbl("Body (Ti Xiu): %s  |  Soul (Mind-Sea): %s" % [str(p.get("body_stage", "")), str(p.get("soul_stage", ""))], 11, Color.html("#f2da8c"), true))
	var gc := str(p.get("golden_core", ""))
	if gc != "":
		pcard.add_child(_lbl("Golden Core Formation: %s" % gc, 11, Color.html("#f2c86b"), false))
	var cm := str(p.get("cultivation_mode", ""))
	if cm != "":
		var ep := int(p.get("biguan_epiphanies", 0))
		pcard.add_child(_lbl("Circulation Mode: %s  ·  Biguan Epiphanies: %d" % [cm, ep], 10, Color.html("#8ee8c8"), false))
	content_vbox.add_child(pcard.get_parent())

	var kcard := _section_card("Karma, Toxicity & Heart Demon")
	var karma := int(p.get("karma", 0))
	_add_gauge_row(kcard, "Karma", "%+d (%s)" % [karma, str(p.get("karma_label", "Balanced"))], float(clampi(karma + 100, 0, 200)), 200.0, Color.html("#6cc7d9") if karma >= 0 else Color.html("#e06c6c"))
	var tox := int(p.get("pill_toxicity", 0))
	_add_gauge_row(kcard, "Toxicity", "%d/100" % tox, float(tox), 100.0, Color.html("#d97e54") if tox >= 50 else Color.html("#52c9b2"))
	var xinmo := int(p.get("heart_demon", 0))
	_add_gauge_row(kcard, "Xinmo", "%d/100" % xinmo, float(xinmo), 100.0, Color.html("#e06c6c") if xinmo >= 25 else Color.html("#b08ae6"))
	content_vbox.add_child(kcard.get_parent())

	var notes: Array = p.get("sect_ethos_notes", [])
	var oaths: Array = p.get("oaths", [])
	if not notes.is_empty() or not oaths.is_empty():
		var ocard := _section_card("Precepts, Covers & Sworn Oaths")
		for n in notes:
			ocard.add_child(_lbl("◆ %s" % str(n), 11, Color.html("#f2da8c"), true))
		for o in oaths:
			ocard.add_child(_lbl("⚔ %s" % str(o), 11, Color.html("#f07878"), true))
		content_vbox.add_child(ocard.get_parent())


func _render_tab_skills(s: Dictionary) -> void:
	if not bool(s.get("known", false)):
		var vc := _section_card("Skills, Arts & Daos")
		vc.add_child(_lbl("Learned proficiencies & techniques are hidden (spar, train, or Probe).", 11, Color.html("#8da0ad"), true))
		content_vbox.add_child(vc.get_parent())
		return

	var banner := _card(Color(0.08, 0.12, 0.15, 0.96), Color.html("#d4af5c"), 6, 5)
	var bvb := VBoxContainer.new()
	bvb.add_theme_constant_override("separation", 2)
	banner.add_child(bvb)
	bvb.add_child(_lbl("Skill XP Rate: %d%%  ·  2× Inspiration: %d XP  ·  Tea/Incense: %dt  ·  Dormant: %d" % [
		int(s.get("xp_rate_pct", 100)), int(s.get("inspiration_xp", 0)), int(s.get("tea_turns", 0)), int(s.get("unawakened_skills", 0))
	], 11, Color.html("#f2da8c"), true))
	var sts: Array = s.get("saint_titles", [])
	if not sts.is_empty():
		bvb.add_child(_lbl("Dao Saint Titles: %s" % ", ".join(PackedStringArray(sts)), 10, Color.html("#7edfd4"), true))
	content_vbox.add_child(banner)

	var frow := HFlowContainer.new()
	frow.add_theme_constant_override("h_separation", 5)
	frow.add_theme_constant_override("v_separation", 4)
	content_vbox.add_child(frow)
	for fp in [["all", "All"], ["martial", "Martial"], ["footwork", "Footwork"], ["cultivation", "Cultivation"], ["crafts", "Crafts"]]:
		var fkey := str(fp[0])
		var fb := _btn(str(fp[1]), 10, _skill_filter == fkey)
		fb.custom_minimum_size = Vector2(0, 26)
		fb.pressed.connect(func() -> void:
			_skill_filter = fkey
			_last_sig = ""
			refresh_if_active(true)
		)
		frow.add_child(fb)

	var scard := _section_card("Awakened Proficiencies (Cap Lv.100)")
	var skills: Array = s.get("skills", [])
	if skills.is_empty():
		scard.add_child(_lbl("No awakened skills match this filter yet.", 11, Color.html("#8da0ad"), false))
	else:
		var sgrid := GridContainer.new()
		sgrid.columns = 2
		sgrid.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		sgrid.add_theme_constant_override("h_separation", 6)
		sgrid.add_theme_constant_override("v_separation", 6)
		scard.add_child(sgrid)
		for sk in skills:
			if not (sk is Dictionary):
				continue
			var c := _card(Color(0.075, 0.11, 0.14, 0.96), Color(0.32, 0.42, 0.48, 0.7), 6, 5)
			c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			var cv := VBoxContainer.new()
			cv.add_theme_constant_override("separation", 2)
			c.add_child(cv)
			var lv := int(sk.get("level", 1))
			var ml := str(sk.get("milestone", ""))
			cv.add_child(_lbl("%s  Lv.%d%s" % [str(sk.get("name", "")), lv, (" [%s]" % ml) if ml != "" else ""], 11, Color.html("#f2da8c") if lv >= 100 else Color.html("#f4eedf"), false))
			var bar := _make_bar(Color.html("#52c9b2"), 10.0)
			bar.max_value = maxf(1.0, float(sk.get("next_xp", 1)))
			bar.value = float(sk.get("xp", 0))
			cv.add_child(bar)
			cv.add_child(_lbl("%s · %d/%d XP" % [str(sk.get("category", "")), int(sk.get("xp", 0)), int(sk.get("next_xp", 1))], 9, Color.html("#98aab6"), false))
			sgrid.add_child(c)
	content_vbox.add_child(scard.get_parent())

	var techs: Array = s.get("techniques", [])
	if not techs.is_empty():
		var tcard := _section_card("Slotted Techniques")
		for t in techs:
			if t is Dictionary:
				_add_gauge_row(tcard, str(t.get("name", "")), "%s (%d qi)" % [str(t.get("mastery", "")), int(t.get("qi_cost", 0))], float(t.get("exp", 0)), float(t.get("next_exp", 1)), Color.html("#b08ae6"))
		content_vbox.add_child(tcard.get_parent())

	var daos: Array = s.get("daos", [])
	if not daos.is_empty():
		var dcard := _section_card("Dao Insights")
		for dao in daos:
			if dao is Dictionary:
				_add_gauge_row(dcard, str(dao.get("name", "")), "%d pts (+%d%%)" % [int(dao.get("points", 0)), int(dao.get("bonus_pct", 0))], float(int(dao.get("points", 0)) % 100), 100.0, Color.html("#f2c86b"))
		content_vbox.add_child(dcard.get_parent())

	var martial: Dictionary = s.get("martial", {})
	if not martial.is_empty():
		var mcard := _section_card("Martial Choreography & Qinggong")
		var st_line := "Stance: %s  (%s)" % [str(martial.get("stance", "Still")), str(martial.get("stance_summary", ""))]
		mcard.add_child(_lbl(st_line, 11, Color.html("#f2da8c"), true))
		var ch := int(martial.get("still_charges", 0))
		var mom := int(martial.get("swift_momentum", 0))
		var qg_parts: Array[String] = []
		if bool(martial.get("can_water", false)):
			qg_parts.append("Water-Stride")
		if bool(martial.get("can_vault", false)):
			qg_parts.append("Cloud-Vault")
		var orb_k := str(martial.get("orbit_sword", ""))
		if orb_k != "":
			qg_parts.append("Orbiting Flying Sword")
		var extra_str := "Draw Charges: %d/3  ·  Swift Momentum: %dt  ·  Qinggong: %s" % [ch, mom, (", ".join(qg_parts) if not qg_parts.is_empty() else "Locked (Lv 2+ Qinggong)")]
		mcard.add_child(_lbl(extra_str, 10, Color.html("#9be3e8"), true))
		var intents: Array = martial.get("intents", [])
		if not intents.is_empty():
			var ibits: Array[String] = []
			for it in intents:
				if it is Dictionary:
					ibits.append("%s %s (%s, %d XP)" % [str(it.get("kind", "")), str(it.get("roman", "0")), str(it.get("title", "Dormant")), int(it.get("exp", 0))])
			mcard.add_child(_lbl("Weapon Intent: " + "  ·  ".join(ibits), 10, Color.html("#a8dfa6"), true))
		content_vbox.add_child(mcard.get_parent())

	var arts: Array = s.get("custom_arts", [])
	if not arts.is_empty():
		var acard := _section_card("Original Dao Arts")
		for a in arts:
			if a is Dictionary:
				acard.add_child(_lbl("★ %s [%s], %s" % [str(a.get("name", "")), str(a.get("kind", "")), str(a.get("summary", ""))], 11, Color.html("#f2da8c"), true))
		content_vbox.add_child(acard.get_parent())


func _render_tab_wealth(w: Dictionary) -> void:
	if not bool(w.get("known", false)):
		var vc := _section_card("Wealth, Rings & Pack")
		vc.add_child(_lbl("Carried relics, pouches & spirit stones are masked.", 11, Color.html("#8da0ad"), true))
		content_vbox.add_child(vc.get_parent())
		return

	var wcard := _section_card("Currency Pouch & Carry Capacity")
	wcard.add_child(_lbl("Pouch (0.0 wt): %s" % str(w.get("wallet_short", "0c")), 12, Color.html("#f2da8c"), false))
	var crow := HFlowContainer.new()
	crow.add_theme_constant_override("h_separation", 6)
	wcard.add_child(crow)
	for cn in w.get("wallet_coins", []):
		if cn is Dictionary:
			crow.add_child(_pill("%dx %s" % [int(cn.get("count", 0)), str(cn.get("name", ""))], Color.html("#d4af5c")))
	var cw := float(w.get("carry_weight", 0.0))
	var cc := float(w.get("carry_capacity", 1.0))
	var sb := float(w.get("spatial_bonus", 0.0))
	_add_gauge_row(wcard, "Carry Load", "%.1f / %.1f%s" % [cw, cc, (" (+%.0f Ring)" % sb) if sb > 0.0 else ""], cw, cc, Color.html("#e06c6c") if cw > cc else Color.html("#52c9b2"))
	content_vbox.add_child(wcard.get_parent())

	var conts: Array = w.get("containers", [])
	if not conts.is_empty():
		var rcard := _section_card("Spatial Storage Rings & Auto-Sort Bags")
		for ct in conts:
			if ct is Dictionary:
				rcard.add_child(_lbl("◎ %s  ·  %d item(s)  ·  -%.1f wt saved" % [str(ct.get("name", "")), int(ct.get("item_count", 0)), float(ct.get("saved_weight", 0.0))], 11, Color.html("#7edfd4"), false))
		content_vbox.add_child(rcard.get_parent())

	var icard := _section_card("Carried Inventory Preview")
	var items: Array = w.get("carried", [])
	if items.is_empty():
		icard.add_child(_lbl("(Pack empty)", 11, Color.html("#8da0ad"), false))
	else:
		for it in items:
			if not (it is Dictionary):
				continue
			var ir := HBoxContainer.new()
			ir.add_theme_constant_override("separation", 6)
			icard.add_child(ir)
			ir.add_child(_make_item_icon(str(it.get("sprite_key", "")), str(it.get("sprite_tags", "")), 22))
			var cnt := int(it.get("count", 1))
			var cn_s := str(it.get("container_name", ""))
			var lk := " [LOCK]" if bool(it.get("locked", false)) else ""
			var tag := (" · [%s]" % cn_s) if cn_s != "" else ""
			var il := _lbl("%s%s%s%s" % [str(it.get("name", "")), (" x%d" % cnt) if cnt > 1 else "", lk, tag], 11, Color.html("#e4decb"), false)
			il.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			il.clip_text = true
			ir.add_child(il)
			var iw := float(it.get("weight", 0.0))
			if iw > 0.0:
				ir.add_child(_lbl("%.1f wt" % iw, 10, Color.html("#98aab6"), false))
	content_vbox.add_child(icard.get_parent())


func _render_tab_bonds(b: Dictionary, is_player: bool) -> void:
	var jc = b.get("jianghu_code", null)
	if is_player and jc is Dictionary:
		var in_ow := bool(jc.get("in_overworld", false))
		var face := int(jc.get("face", 50))
		var renown := int(jc.get("public_renown", 20))
		var skarma := int(jc.get("secret_karma", 0))
		var is_wj := bool(jc.get("is_weijunzi", false))
		var unmasked := bool(jc.get("unmasked_hypocrite", false))
		var glance_ok := bool(jc.get("glance_ready", false))

		# Card 1: Jianghu Code: Face (Mianzi), Renown & Weijunzi Mask
		var jcard := _section_card("Jianghu Code: Face (Mianzi) & Weijunzi Mask")
		var jhdr := HBoxContainer.new()
		jhdr.add_theme_constant_override("separation", 8)
		jhdr.add_child(_make_item_icon("mask_weijunzi", "", 24))
		if is_wj:
			jhdr.add_child(_pill("WEIJUNZI MASK ACTIVE", Color.html("#d48fff")))
		elif unmasked:
			jhdr.add_child(_pill("UNMASKED HYPOCRITE", Color.html("#f07878")))
		else:
			jhdr.add_child(_pill("TRUE FACE", Color.html("#6be09a")))
		if glance_ok:
			jhdr.add_child(_pill("Glance Ready (<=5t)", Color.html("#f2c86b")))
		jcard.add_child(jhdr)

		_add_gauge_row(jcard, "Face (Mianzi)", "%d/100 [%s]" % [face, str(jc.get("face_label", ""))], float(face), 100.0, Color.html("#f2c86b"))
		_add_gauge_row(jcard, "Public Renown", "%d/100" % renown, float(renown), 100.0, Color.html("#6be09a"))
		_add_gauge_row(jcard, "Secret Karma", "%d/100" % skarma, float(skarma), 100.0, Color.html("#e06c6c"))

		var evs: Array = jc.get("evidence", [])
		if not evs.is_empty():
			jcard.add_child(_lbl("Incriminating Evidence & Witnesses:", 10, Color.html("#f2da8c"), false))
			for ev in evs:
				if not (ev is Dictionary):
					continue
				var erow := HBoxContainer.new()
				erow.add_theme_constant_override("separation", 6)
				var eid := int(ev.get("id", 0))
				var destroyed := bool(ev.get("destroyed", false))
				var etxt := "Witness %s: %s (Day %d)" % [str(ev.get("witness_name", "")), str(ev.get("deed", "")), int(ev.get("day", 1))]
				var elbl := _lbl(etxt, 10, Color.html("#8da0ad") if destroyed else Color.html("#e4decb"), true)
				elbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
				erow.add_child(elbl)
				if destroyed:
					erow.add_child(_pill("Silenced", Color.html("#728390")))
				else:
					var sbtn := _btn("Silence (25c)", 10, true)
					var cap_eid := eid
					sbtn.pressed.connect(func() -> void: _do_action("silence_evidence", 0, cap_eid))
					erow.add_child(sbtn)
				jcard.add_child(erow)

		if bool(jc.get("can_expose", false)) and not unmasked:
			var exp_row := HBoxContainer.new()
			var exp_btn := _btn("Drop Gentleman's Mask", 10, false)
			exp_btn.add_theme_color_override("font_color", Color.html("#f09090"))
			exp_btn.pressed.connect(func() -> void: _do_action("expose_hypocrite", 0, 0))
			exp_row.add_child(exp_btn)
			jcard.add_child(exp_row)
		content_vbox.add_child(jcard.get_parent())

		# Card 2: En-Chou Ledger (Life Debts & Blood Feuds)
		var ecard := _section_card("En-Chou Ledger (Life Debts & Blood Feuds)")
		var enhdr := HBoxContainer.new()
		enhdr.add_theme_constant_override("separation", 6)
		enhdr.add_child(_make_item_icon("token_life_debt", "", 22))
		enhdr.add_child(_lbl("Life Debts (En)", 11, Color.html("#7edfd4"), false))
		ecard.add_child(enhdr)

		var debts: Array = jc.get("life_debts", [])
		if debts.is_empty():
			ecard.add_child(_lbl("(No life debts owed yet. Spare weak foes or rescue allies.)", 10, Color.html("#8da0ad"), true))
		for db in debts:
			if not (db is Dictionary):
				continue
			var drow := HBoxContainer.new()
			drow.add_theme_constant_override("separation", 6)
			var did := int(db.get("id", 0))
			var repaid := bool(db.get("repaid", false))
			var dtxt := "%s (%s, Day %d)" % [str(db.get("debtor_name", "")), str(db.get("reason", "")), int(db.get("day_owed", 1))]
			var dlbl := _lbl(dtxt, 10, Color.html("#8da0ad") if repaid else Color.html("#f4eedf"), true)
			dlbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			drow.add_child(dlbl)
			if repaid:
				drow.add_child(_pill("Repaid", Color.html("#728390")))
			elif not in_ow:
				var cbtn := _btn("Call in En", 10, true)
				var cap_did := did
				cbtn.pressed.connect(func() -> void: _do_action("call_life_debt", 0, cap_did))
				drow.add_child(cbtn)
			ecard.add_child(drow)

		var chhdr := HBoxContainer.new()
		chhdr.add_theme_constant_override("separation", 6)
		chhdr.add_child(_make_item_icon("token_blood_feud", "", 22))
		chhdr.add_child(_lbl("Blood Feuds (Chou)", 11, Color.html("#f07878"), false))
		ecard.add_child(chhdr)

		var feuds: Array = jc.get("blood_feuds", [])
		if feuds.is_empty():
			ecard.add_child(_lbl("(No active blood feuds stalking your trail.)", 10, Color.html("#8da0ad"), true))
		for fd in feuds:
			if not (fd is Dictionary):
				continue
			var frow := HBoxContainer.new()
			frow.add_theme_constant_override("separation", 6)
			var fid := int(fd.get("id", 0))
			var matured := bool(fd.get("matured", false))
			var emerged := bool(fd.get("emerged", false))
			var resolved := bool(fd.get("resolved", false))
			var ftxt := "%s for %s (%d/%dd, Tier %d)" % [
				str(fd.get("avenger_name", "")),
				str(fd.get("slain_kin", "")),
				int(fd.get("days_elapsed", 0)),
				int(fd.get("maturity_days", 45)),
				int(fd.get("realm_tier", 1)),
			]
			var flbl := _lbl(ftxt, 10, Color.html("#8da0ad") if resolved else Color.html("#f4eedf"), true)
			flbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			frow.add_child(flbl)
			if resolved:
				frow.add_child(_pill("Resolved", Color.html("#728390")))
			elif emerged:
				frow.add_child(_pill("Emerged", Color.html("#f07878")))
			elif matured:
				frow.add_child(_pill("Matured! Hunting", Color.html("#f07878")))
				if not in_ow:
					var fbtn := _btn("Confront", 10, false)
					var cap_fid := fid
					fbtn.pressed.connect(func() -> void: _do_action("summon_blood_feud", 0, cap_fid))
					frow.add_child(fbtn)
			else:
				frow.add_child(_pill("Training", Color.html("#d4af5c")))
			ecard.add_child(frow)
		content_vbox.add_child(ecard.get_parent())

	var att = b.get("attitude_toward_player", null)
	if att is Dictionary:
		var acard := _section_card("Attitude Toward You")
		var op := int(att.get("opinion", 0))
		_add_gauge_row(acard, "Opinion", "%+d (%s)" % [op, str(att.get("word", ""))], float(clampi(op + 100, 0, 200)), 200.0, Color.html("#6be09a") if op >= 0 else Color.html("#f07878"))
		var rnote := str(att.get("recruit_note", ""))
		if rnote != "":
			acard.add_child(_lbl(rnote, 11, Color.html("#f2da8c"), true))
		for rs in att.get("reasons", []):
			acard.add_child(_lbl("• %s" % str(rs), 10, Color.html("#98aab6"), true))
		content_vbox.add_child(acard.get_parent())

	var obs = b.get("obsession", null)
	if obs is Dictionary:
		var ocard := _section_card("Obsessive Fixation")
		var ov := int(obs.get("val", 0))
		_add_gauge_row(ocard, "Devotion", "%d/100 [%s]" % [ov, str(obs.get("state", "Veiled"))], float(ov), 100.0, Color.html("#e06c6c"))
		var ks: Array = obs.get("keepsakes", [])
		if not ks.is_empty():
			ocard.add_child(_lbl("Pilfered keepsakes: %s" % ", ".join(PackedStringArray(ks)), 10, Color.html("#f07878"), true))
		content_vbox.add_child(ocard.get_parent())

	var fcard := _section_card("Clan Lineage & Faction Standing")
	var cs := str(b.get("clan_summary", ""))
	if cs != "":
		fcard.add_child(_lbl("Lineage: %s" % cs, 11, Color.html("#f2da8c"), false))
	var facs: Array = b.get("factions", [])
	if facs.is_empty() and cs == "":
		fcard.add_child(_lbl("No notable faction standing recorded yet.", 11, Color.html("#8da0ad"), false))
	for fac in facs:
		if fac is Dictionary:
			var fv := int(fac.get("value", 0))
			_add_gauge_row(fcard, str(fac.get("name", "")), "%+d" % fv, float(clampi(fv + 100, 0, 200)), 200.0, Color.html("#52c9b2") if fv >= 0 else Color.html("#e06c6c"))
	content_vbox.add_child(fcard.get_parent())

	var discs: Array = b.get("disciples", [])
	if is_player or not discs.is_empty():
		var dcard := _section_card("Personal Inner Disciples (%d/%d)" % [discs.size(), int(b.get("disciples_max", 3))])
		if discs.is_empty():
			dcard.add_child(_lbl("(None mentored yet, propose bond to a junior cultivator.)", 11, Color.html("#8da0ad"), false))
		for ds in discs:
			if ds is Dictionary:
				dcard.add_child(_lbl("★ %s (%s)" % [str(ds.get("name", "")), str(ds.get("stage", ""))], 11, Color.html("#f4eedf"), false))
		content_vbox.add_child(dcard.get_parent())

	if bool(b.get("known_relations", false)):
		var rels: Array = b.get("relations", [])
		if not rels.is_empty():
			var rcard := _section_card("Personal History & Ties")
			for rl in rels:
				if rl is Dictionary:
					var rop := int(rl.get("opinion", 0))
					var rline := "%s, %s (%+d)" % [str(rl.get("name", "")), str(rl.get("word", "")), rop]
					rcard.add_child(_lbl(rline, 11, Color.html("#6be09a") if rop >= 0 else Color.html("#f07878"), false))
			content_vbox.add_child(rcard.get_parent())


# --- UI Helper Builders (strict AUTOWRAP_OFF on headers/chips/HBox labels!) ---
func _lbl(txt: String, sz: int, col: Color, wrap: bool) -> Label:
	var l: Label = ui_theme.make_label(sz)
	l.text = txt
	l.add_theme_color_override("font_color", col)
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART if wrap else TextServer.AUTOWRAP_OFF
	return l


func _btn(txt: String, sz: int, accent: bool) -> Button:
	var b: Button = ui_theme.make_button(txt, sz, accent, "lacquer")
	b.focus_mode = Control.FOCUS_NONE
	return b


func _card(_bg: Color, _border: Color, pad_x: int, pad_y: int) -> PanelContainer:
	if ui_theme != null:
		return ui_theme.make_card("lacquer", pad_x, pad_y)
	var p := PanelContainer.new()
	var s := StyleBoxFlat.new()
	s.bg_color = _bg
	s.border_color = _border
	s.set_border_width_all(1)
	s.content_margin_left = pad_x
	s.content_margin_right = pad_x
	s.content_margin_top = pad_y
	s.content_margin_bottom = pad_y
	p.add_theme_stylebox_override("panel", s)
	return p


func _section_card(title: String) -> VBoxContainer:
	var p := _card(Color(0.08, 0.11, 0.14, 0.96), Color(0.38, 0.34, 0.24, 0.8), 8, 7)
	p.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var vb := VBoxContainer.new()
	vb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	vb.add_theme_constant_override("separation", 5)
	p.add_child(vb)
	vb.add_child(_lbl(title, 12, Color.html("#f2da8c"), false))
	return vb


func _pill(txt: String, col: Color) -> PanelContainer:
	var p := _card(Color(col.r * 0.22, col.g * 0.22, col.b * 0.22, 0.95), col, 6, 2)
	p.add_child(_lbl(txt, 10, col.lightened(0.35), false))
	return p


func _make_bar(fill_col: Color, h: float) -> ProgressBar:
	if ui_theme != null:
		return ui_theme.make_bar(fill_col, int(h), "lacquer")
	var bar := ProgressBar.new()
	bar.show_percentage = false
	bar.custom_minimum_size = Vector2(0, h)
	return bar


func _set_bar(bar: ProgressBar, lbl: Label, cur: float, mx: float, txt: String) -> void:
	bar.max_value = maxf(1.0, mx)
	bar.value = clampf(cur, 0.0, bar.max_value)
	lbl.text = txt


func _add_gauge_row(parent: VBoxContainer, label_s: String, val_s: String, cur: float, mx: float, col: Color) -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	parent.add_child(row)
	var kl := _lbl(label_s, 11, Color.html("#e4decb"), false)
	kl.custom_minimum_size = Vector2(128, 0)
	kl.clip_text = true
	row.add_child(kl)
	var bar := _make_bar(col, 12.0)
	bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	bar.max_value = maxf(1.0, mx)
	bar.value = clampf(cur, 0.0, bar.max_value)
	row.add_child(bar)
	var vl := _lbl(val_s, 10, Color.html("#f2da8c"), false)
	vl.custom_minimum_size = Vector2(104, 0)
	vl.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	row.add_child(vl)


func _style_tab(b: Button, active: bool) -> void:
	if ui_theme != null:
		ui_theme.style_button(b, "lacquer", active, 11)
		return
	b.add_theme_color_override("font_color", Color.html("#f7e5ad") if active else Color.html("#b9c4cc"))


func _make_item_icon(sprite_key: String, _tags: String, sz: int) -> TextureRect:
	var tr := TextureRect.new()
	tr.custom_minimum_size = Vector2(sz, sz)
	tr.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	tr.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	tr.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	if sprite_key == "" or sim == null or ui_theme == null:
		return tr
	tr.texture = ui_theme.get_sprite_icon(sim, sprite_key)
	return tr


func _clear(node: Node) -> void:
	for c in node.get_children():
		node.remove_child(c)
		c.queue_free()


func _on_hdr_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		if event.pressed:
			_dragging = true
			_drag_offset = event.global_position - panel.position
		else:
			_dragging = false
	elif event is InputEventMouseMotion and _dragging:
		_custom_pos = event.global_position - _drag_offset
		apply_layout()
