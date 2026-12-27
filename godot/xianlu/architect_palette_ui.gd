class_name ArchitectPaletteUI
extends Control
## Phase 7 (v0.5.30): Non-blocking right-docked Dongfu Architect Brush Palette (F9).
## Allows live map hover Feng Shui room-grade delta preview and one-click tile painting
## while WASD movement and camera stay fully active.

signal brush_painted(res: Dictionary)
signal sect_studio_requested()
signal closed()

const CAT_DEFS := [
	["estate", "Estate"],
	["floor", "Floors"],
	["wall", "Walls/Dig"],
	["station", "Stations"],
	["kit", "Kits"],
	["sect", "Sect"],
]

const FLOOR_BRUSHES := [
	["wood", "Wood Floor (1x Plank)"],
	["paved", "Flagstone (1x Stone)"],
	["jade", "Jade Tile (1x Jade)"],
	["steps", "Stone Steps (1x Stone)"],
	["fence", "Timber Fence (1x Plank)"],
	["bridge", "Bridge (2x Plank)"],
]

const WALL_BRUSHES := [
	["wall", "Chamber Wall (1x Stone/Plank)"],
	["window", "Lattice Window (1x Plank)"],
	["dig", "Dig Wall Open (Free)"],
]

var ui_theme
var sim: XianluSim
var active_cat: String = "floor"
var active_arg: String = "jade"
var hover_tile := Vector2i(-1, -1)
var preview_valid: bool = false

var panel: Panel
var stock_lbl: Label
var overlay_btn: Button
var deed_btn: Button
var vein_btn: Button
var cat_btns: Dictionary = {}
var brush_scroll: ScrollContainer
var brush_vbox: VBoxContainer
var preview_title: Label
var preview_body: Label
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1.0, -1.0)


func setup(p_theme, p_sim: XianluSim) -> void:
	ui_theme = p_theme
	sim = p_sim
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	z_index = 35
	visible = false
	_build_ui()


func _build_ui() -> void:
	var root_ctrl := Control.new()
	root_ctrl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	root_ctrl.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(root_ctrl)

	panel = ui_theme.make_fixed_panel(8, true, "vermilion")
	panel.mouse_filter = Control.MOUSE_FILTER_STOP
	panel.clip_contents = true
	root_ctrl.add_child(panel)

	var vb := VBoxContainer.new()
	vb.anchor_left = 0.0
	vb.anchor_top = 0.0
	vb.anchor_right = 1.0
	vb.anchor_bottom = 1.0
	vb.offset_left = 8.0
	vb.offset_top = 8.0
	vb.offset_right = -8.0
	vb.offset_bottom = -8.0
	vb.add_theme_constant_override("separation", 5)
	panel.add_child(vb)

	# Draggable Header
	var hdr := HBoxContainer.new()
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.gui_input.connect(_on_hdr_input)
	vb.add_child(hdr)

	var tlbl: Label = ui_theme.make_label(12)
	tlbl.text = ui_theme.with_drag_grip("Architect Palette (F9)")
	tlbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tlbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	tlbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	tlbl.add_theme_color_override("font_color", Color.html("#e6c36a"))
	hdr.add_child(tlbl)

	var cbtn: Button = ui_theme.make_button("✕", 11, false, "vermilion")
	cbtn.focus_mode = Control.FOCUS_NONE
	cbtn.autowrap_mode = TextServer.AUTOWRAP_OFF
	cbtn.pressed.connect(close_panel)
	hdr.add_child(cbtn)

	stock_lbl = ui_theme.make_label(10)
	stock_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	stock_lbl.add_theme_color_override("font_color", Color.html("#a9c0c9"))
	vb.add_child(stock_lbl)

	var top_acts := HBoxContainer.new()
	top_acts.add_theme_constant_override("separation", 4)
	vb.add_child(top_acts)
	overlay_btn = ui_theme.make_button("Feng Shui Overlay", 10, false, "vermilion")
	overlay_btn.focus_mode = Control.FOCUS_NONE
	overlay_btn.autowrap_mode = TextServer.AUTOWRAP_OFF
	overlay_btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	overlay_btn.pressed.connect(func() -> void: _palette_act("toggle_overlay"))
	top_acts.add_child(overlay_btn)

	deed_btn = ui_theme.make_button("Buy Deed (60c)", 10, false, "vermilion")
	deed_btn.focus_mode = Control.FOCUS_NONE
	deed_btn.autowrap_mode = TextServer.AUTOWRAP_OFF
	deed_btn.pressed.connect(func() -> void: _palette_act("buy_deed"))
	top_acts.add_child(deed_btn)

	var vein_row := HBoxContainer.new()
	vein_row.add_theme_constant_override("separation", 4)
	vb.add_child(vein_row)
	vein_btn = ui_theme.make_button("Nurture Vein -> Rk 1 (200c)", 10, true, "vermilion")
	vein_btn.focus_mode = Control.FOCUS_NONE
	vein_btn.autowrap_mode = TextServer.AUTOWRAP_OFF
	vein_btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	vein_btn.clip_text = true
	vein_btn.pressed.connect(func() -> void: _palette_act("upgrade_vein"))
	vein_row.add_child(vein_btn)

	# 6 Category Tabs (3x2 grid so all fit cleanly on desktop and mobile)
	var crow := GridContainer.new()
	crow.columns = 3
	crow.add_theme_constant_override("h_separation", 3)
	crow.add_theme_constant_override("v_separation", 3)
	vb.add_child(crow)
	for cd in CAT_DEFS:
		var ck: String = cd[0]
		var cb: Button = ui_theme.make_button(cd[1], 10, false, "vermilion")
		cb.focus_mode = Control.FOCUS_NONE
		cb.autowrap_mode = TextServer.AUTOWRAP_OFF
		cb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		cb.custom_minimum_size = Vector2(0, 24)
		cb.pressed.connect(func() -> void:
			active_cat = ck
			if ck == "floor":
				active_arg = "jade"
			elif ck == "wall":
				active_arg = "wall"
			elif ck == "station":
				active_arg = "0"
			else:
				active_arg = ""
			refresh())
		crow.add_child(cb)
		cat_btns[ck] = cb

	brush_scroll = ScrollContainer.new()
	brush_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	brush_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(brush_scroll)
	vb.add_child(brush_scroll)
	brush_vbox = VBoxContainer.new()
	brush_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	brush_vbox.add_theme_constant_override("separation", 4)
	brush_scroll.add_child(brush_vbox)

	# Bottom Live Feng Shui Hover Delta Card
	var pcard: PanelContainer = ui_theme.make_card("vermilion", 8, 6)
	vb.add_child(pcard)
	var pv := VBoxContainer.new()
	pv.add_theme_constant_override("separation", 2)
	pcard.add_child(pv)
	preview_title = ui_theme.make_label(11)
	preview_title.text = "Hover a map tile to preview"
	preview_title.add_theme_color_override("font_color", Color.html("#e6c36a"))
	pv.add_child(preview_title)
	preview_body = ui_theme.make_label(10)
	preview_body.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	preview_body.text = "Left-click within 2 tiles to paint · WASD stays live."
	pv.add_child(preview_body)

	apply_layout()


func open_panel() -> void:
	visible = true
	apply_layout()
	refresh()


func toggle_open() -> void:
	if visible:
		close_panel()
	else:
		open_panel()


func close_panel() -> void:
	visible = false
	hover_tile = Vector2i(-1, -1)
	preview_valid = false
	closed.emit()


func apply_layout() -> void:
	if panel == null:
		return
	var vp := get_viewport().get_visible_rect().size
	var is_cmp := vp.y < 520.0 or vp.x < 920.0
	var w := clampf(vp.x * 0.36, 224.0, 288.0) if is_cmp else 348.0
	var h := clampf(vp.y - 72.0, 210.0, 320.0) if is_cmp else clampf(vp.y - 220.0, 340.0, 480.0)
	panel.custom_minimum_size = Vector2(w, h)
	panel.size = Vector2(w, h)
	if _custom_pos.x < 0.0:
		var py := 48.0 if is_cmp else 198.0
		panel.position = Vector2(maxf(6.0, vp.x - w - (8.0 if is_cmp else 12.0)), py)
	else:
		panel.position = Vector2(clampf(_custom_pos.x, 2.0, maxf(2.0, vp.x - w)), clampf(_custom_pos.y, 2.0, maxf(2.0, vp.y - h)))


func is_point_over_panel(screen_pos: Vector2) -> bool:
	return visible and panel != null and panel.get_global_rect().has_point(screen_pos)


func set_hover_tile(tx: int, ty: int) -> void:
	if hover_tile.x == tx and hover_tile.y == ty:
		return
	hover_tile = Vector2i(tx, ty)
	refresh_preview_only()


func paint_at_tile(tx: int, ty: int) -> Dictionary:
	if sim == null or not visible:
		return {"ok": false}
	if active_cat in ["sect", "estate"]:
		return {"ok": false}
	var raw: String = sim.architect_palette_action("paint", active_cat, active_arg, tx, ty)
	var parsed: Variant = JSON.parse_string(raw)
	if parsed is Dictionary:
		preview_title.text = str(parsed.get("message", ""))
		preview_title.add_theme_color_override("font_color", Color.html("#8ee8c8") if bool(parsed.get("ok", false)) else Color.html("#ff8e86"))
		brush_painted.emit(parsed)
		refresh()
		return parsed
	return {"ok": false}


func _palette_act(act: String) -> void:
	if sim == null:
		return
	var raw: String = sim.architect_palette_action(act, active_cat, active_arg, hover_tile.x, hover_tile.y)
	var parsed: Variant = JSON.parse_string(raw)
	if parsed is Dictionary:
		preview_title.text = str(parsed.get("message", ""))
		brush_painted.emit(parsed)
	refresh()


func refresh_preview_only() -> void:
	if sim == null or not visible:
		return
	var raw: String = sim.architect_palette_json(active_cat, active_arg, hover_tile.x, hover_tile.y)
	var parsed: Variant = JSON.parse_string(raw)
	if parsed is Dictionary and bool(parsed.get("ok", false)):
		_apply_preview_dict(parsed.get("preview", {}))


func refresh() -> void:
	if sim == null or not visible:
		return
	for ck in cat_btns.keys():
		var b: Button = cat_btns[ck]
		var on: bool = (str(ck) == active_cat)
		b.modulate = Color(1.08, 1.02, 0.85) if on else Color(0.84, 0.88, 0.92)
		b.add_theme_color_override("font_color", Color.html("#f2d06b") if on else Color.html("#cdd8de"))

	var raw: String = sim.architect_palette_json(active_cat, active_arg, hover_tile.x, hover_tile.y)
	var parsed: Variant = JSON.parse_string(raw)
	if not (parsed is Dictionary) or not bool(parsed.get("ok", false)):
		return

	var deed_on := bool(parsed.get("deed_owned", false))
	var wealth := int(parsed.get("copper", 0))
	var vtier := int(parsed.get("vein_tier", 0))
	var vname := str(parsed.get("vein_name", "Dormant Earth"))
	var vmed := int(parsed.get("vein_med_pct", 0))
	var vmax := bool(parsed.get("vein_maxed", false))
	var vcost := int(parsed.get("vein_next_cost", 0))
	stock_lbl.text = "Wealth: %dc · Plank: %d · Stone: %d · Jade: %d\nDeed: %s · Vein Rk %d: %s (+%d%% Med)" % [
		wealth, int(parsed.get("planks", 0)),
		int(parsed.get("stones", 0)), int(parsed.get("jade", 0)),
		"OWNED" if deed_on else "Unclaimed",
		vtier, vname, vmed,
	]
	deed_btn.visible = not deed_on
	if vmax:
		vein_btn.text = "Spirit Vein: Rank 5 MAX"
		vein_btn.disabled = true
	elif not deed_on:
		vein_btn.text = "Buy Deed to Nurture Vein (%dc)" % vcost
		vein_btn.disabled = true
	else:
		vein_btn.text = "Nurture Vein -> Rk %d (%dc)" % [vtier + 1, vcost]
		vein_btn.disabled = wealth < vcost
	overlay_btn.text = "Feng Shui: ON" if bool(parsed.get("feng_shui_overlay", false)) else "Feng Shui: OFF"

	for c in brush_vbox.get_children():
		brush_vbox.remove_child(c)
		c.queue_free()

	match active_cat:
		"estate":
			_render_estate_dashboard(parsed)
		"floor":
			var _first_fl := true
			for fb in FLOOR_BRUSHES:
				var fkey: String = fb[0]
				var b := _mk_brush_btn(fb[1], active_arg == fkey, func() -> void:
					active_arg = fkey
					refresh())
				if _first_fl:
					b.set_meta("tut_id", "btn:architect_build")
					_first_fl = false
				brush_vbox.add_child(b)
		"wall":
			for wb in WALL_BRUSHES:
				var wkey: String = wb[0]
				var b := _mk_brush_btn(wb[1], active_arg == wkey, func() -> void:
					active_arg = wkey
					refresh())
				brush_vbox.add_child(b)
		"station":
			for st in parsed.get("stations", []):
				var idx_s := str(int(st.get("idx", 0)))
				var lbl := "%s [%s · %dc]" % [str(st.get("label", "")), str(st.get("element", "")), int(st.get("cost_copper", 0))]
				var b := _mk_brush_btn(lbl, active_arg == idx_s, func() -> void:
					active_arg = idx_s
					refresh(), str(st.get("sprite", "")))
				brush_vbox.add_child(b)
		"kit":
			var kits: Array = parsed.get("kits", [])
			if kits.is_empty():
				var nl: Label = ui_theme.make_label(10)
				nl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
				nl.text = "No assembled furniture kits in your pack. Craft one at a Carpentry Bench (R)."
				brush_vbox.add_child(nl)
			for k in kits:
				var ksid := str(int(k.get("sid", 0)))
				var b := _mk_brush_btn(str(k.get("label", "Kit")), active_arg == ksid, func() -> void:
					active_arg = ksid
					refresh(), str(k.get("sprite", "")), str(k.get("sprite_tags", "")))
				brush_vbox.add_child(b)
		"sect":
			var sl: Label = ui_theme.make_label(10)
			sl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			sl.text = "Manage your sect's 6 competing Peaks, Scripture Pavilion floors, and the 7-Year Grand Lei-Tai Tournament inside the Sect Studio."
			brush_vbox.add_child(sl)
			brush_vbox.add_child(_mk_brush_btn("★ Open Sect & Tournament Studio (F6)", true, func() -> void:
				sect_studio_requested.emit()))

	_apply_preview_dict(parsed.get("preview", {}))


func _mk_estate_card(title_txt: String, border_col: Color) -> VBoxContainer:
	var c: PanelContainer = ui_theme.make_card("vermilion", 8, 6)
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var sb := c.get_theme_stylebox("panel")
	if sb is StyleBoxFlat:
		var dup := (sb as StyleBoxFlat).duplicate()
		dup.border_color = border_col
		c.add_theme_stylebox_override("panel", dup)
	brush_vbox.add_child(c)
	var vb := VBoxContainer.new()
	vb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	vb.add_theme_constant_override("separation", 3)
	c.add_child(vb)
	var tl: Label = ui_theme.make_label(11)
	tl.text = title_txt
	tl.autowrap_mode = TextServer.AUTOWRAP_OFF
	tl.add_theme_color_override("font_color", border_col.lightened(0.18))
	vb.add_child(tl)
	return vb


func _mk_estate_lbl(txt: String, col: Color, wrap: bool = true, sz: int = 10) -> Label:
	var l: Label = ui_theme.make_label(sz)
	l.text = txt
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART if wrap else TextServer.AUTOWRAP_OFF
	l.add_theme_color_override("font_color", col)
	return l


func _render_estate_dashboard(parsed: Dictionary) -> void:
	var est: Dictionary = parsed.get("estate", {})
	var deed_on := bool(parsed.get("deed_owned", false))
	var vtier := int(parsed.get("vein_tier", 0))
	var vname := str(parsed.get("vein_name", "Dormant Earth"))
	var vmed := int(parsed.get("vein_med_pct", 0))
	var vfs := int(parsed.get("vein_fs_bonus", 0))
	var valch := int(est.get("vein_alchemy_bonus", 0))
	var vbt := int(est.get("vein_bt_bonus", 0))
	var vyield := int(est.get("vein_daily_yield", 0))
	var vacc_d := int(est.get("vein_accrued_days", 0))
	var vacc_c := int(est.get("vein_accrued_copper", 0))
	var calms_hd := bool(est.get("vein_calms_hd", false))
	var veil_on := bool(est.get("illusion_veil", false))
	var res_elem := str(est.get("resonance_element", ""))
	var res_tier := int(est.get("resonance_tier", 0))
	var can_attune := bool(est.get("can_attune_resonance", false))

	# 1. Parcel, Deed & Resonance Card
	var pvb := _mk_estate_card("Parcel, Deed & Resonance", Color.html("#d4af5c"))
	pvb.add_child(_mk_estate_lbl("Parcel [%d, %d] · %s" % [int(est.get("parcel_x", 0)), int(est.get("parcel_y", 0)), str(est.get("jurisdiction", "Unclaimed Wilds"))], Color.html("#f4eedf"), true, 10))
	pvb.add_child(_mk_estate_lbl("Deed: %s · Illusion Veil: %s" % ["OWNED" if deed_on else "Unclaimed", "Active" if veil_on else "None"], Color.html("#7edfd4") if deed_on else Color.html("#c8d0d6"), true, 10))
	var res_txt := ("%s-Element (Tier %d)" % [res_elem, res_tier]) if res_tier >= 1 and res_elem != "" else "Unattuned"
	pvb.add_child(_mk_estate_lbl("Dongfu Resonance: %s" % res_txt, Color.html("#f2d06b") if res_tier >= 1 else Color.html("#a4b8c4"), false, 10))
	if can_attune:
		var ab: Button = ui_theme.make_button("Attune Dongfu Resonance", 10, true, "vermilion")
		ab.focus_mode = Control.FOCUS_NONE
		ab.autowrap_mode = TextServer.AUTOWRAP_OFF
		ab.pressed.connect(func() -> void: _palette_act("attune_resonance"))
		pvb.add_child(ab)

	# 2. Spirit Vein & Essence Card
	var vvb := _mk_estate_card("Spirit Vein & Essence", Color.html("#52c9b2"))
	vvb.add_child(_mk_estate_lbl("Rank %d · %s" % [vtier, vname], Color.html("#f4eedf"), true, 10))
	var hd_note := " · Calms Heart-Demon" if calms_hd else ""
	vvb.add_child(_mk_estate_lbl("Med +%d%% · FS +%d · Alch +%d · BT +%d%% · Yield %dc/d%s" % [vmed, vfs, valch, vbt, vyield, hd_note], Color.html("#a9d6cc"), true, 10))
	var hlbl := ("Harvest Essence (+%dc · %dd)" % [vacc_c, vacc_d]) if vacc_c > 0 else ("Collected Today" if vtier >= 1 else "Nurture Vein to Rk 1+")
	var hb: Button = ui_theme.make_button(hlbl, 10, vacc_c > 0, "vermilion")
	hb.set_meta("tut_id", "btn:dongfu_harvest_vein")
	hb.focus_mode = Control.FOCUS_NONE
	hb.autowrap_mode = TextServer.AUTOWRAP_OFF
	hb.disabled = vacc_c <= 0
	hb.pressed.connect(func() -> void: _palette_act("harvest_vein"))
	vvb.add_child(hb)

	# 3. Current Room Feng Shui Card
	var cr: Dictionary = est.get("current_room", {})
	var gshort := str(cr.get("grade_short", "Balanced"))
	var gcol := Color.html("#f2c86b") if gshort == "Supreme" else (Color.html("#59c9a5") if gshort == "Auspicious" else (Color.html("#ff7870") if gshort == "Baleful" else Color.html("#7edfd4")))
	var fvb := _mk_estate_card("Current Room Feng Shui", gcol)
	var enc_txt := "Enclosed" if bool(cr.get("enclosed", false)) else "Open Air"
	fvb.add_child(_mk_estate_lbl("%s · %s (%+d pts) · %d tiles · %s" % [str(cr.get("role", "Chamber")), gshort, int(cr.get("score", 0)), int(cr.get("room_tiles", 0)), enc_txt], gcol.lightened(0.22), true, 10))
	fvb.add_child(_mk_estate_lbl("Bonus: Med +%d%% · Alchemy +%d" % [int(cr.get("meditation_pct", 0)), int(cr.get("alchemy_bonus", 0))], Color.html("#cfd8de"), false, 10))
	var clashes: Array[String] = []
	if bool(cr.get("scorching_wood_clash", false)):
		clashes.append("Scorching Wood Clash")
	if bool(cr.get("molten_slag_clash", false)):
		clashes.append("Molten Slag Clash")
	if bool(cr.get("element_clash", false)):
		clashes.append("Element Clash")
	if not clashes.is_empty():
		fvb.add_child(_mk_estate_lbl("⚠ " + " · ".join(clashes), Color.html("#ff7870"), true, 10))
	var notes: Array = cr.get("notes", [])
	if notes.is_empty():
		fvb.add_child(_mk_estate_lbl("No special room modifiers detected.", Color.html("#8da0ad"), true, 9))
	else:
		for n in notes:
			fvb.add_child(_mk_estate_lbl("• " + str(n), Color.html("#cfd8de"), true, 9))

	# 4. Floor Rooms & Owned Estates Cards
	var rvb := _mk_estate_card("Floor Rooms & Owned Estates", Color.html("#7ea8d8"))
	var rooms: Array = est.get("rooms", [])
	rvb.add_child(_mk_estate_lbl("Enclosed Rooms on Floor (%d):" % rooms.size(), Color.html("#a4c8f0"), false, 10))
	if rooms.is_empty():
		rvb.add_child(_mk_estate_lbl("  (None explored yet)", Color.html("#8da0ad"), false, 9))
	else:
		for rm in rooms:
			var ctag := " [CLASH]" if bool(rm.get("has_clash", false)) else ""
			var rcol := Color.html("#ff8e86") if bool(rm.get("has_clash", false)) else Color.html("#dce4ea")
			rvb.add_child(_mk_estate_lbl("• %s · %s (%+d) · %dt%s" % [str(rm.get("role", "")), str(rm.get("grade_short", "")), int(rm.get("score", 0)), int(rm.get("tiles", 0)), ctag], rcol, true, 9))

	var estates: Array = est.get("estates", [])
	rvb.add_child(_mk_estate_lbl("Owned Dongfu Estates (%d):" % estates.size(), Color.html("#f2d891"), false, 10))
	if estates.is_empty():
		rvb.add_child(_mk_estate_lbl("  (No deeded or built parcels yet)", Color.html("#8da0ad"), false, 9))
	else:
		for eo in estates:
			var htag := " [HERE]" if bool(eo.get("is_here", false)) else ""
			var dtag := "Deed" if bool(eo.get("deeded", false)) else "Unclaimed"
			rvb.add_child(_mk_estate_lbl("• [%d,%d] · %s · Vein Rk %d · %d builds%s" % [int(eo.get("x", 0)), int(eo.get("y", 0)), dtag, int(eo.get("vein_tier", 0)), int(eo.get("builds", 0)), htag], Color.html("#f4eedf") if bool(eo.get("is_here", false)) else Color.html("#c8d0d6"), true, 9))


func _apply_preview_dict(pv: Variant) -> void:
	if not (pv is Dictionary) or not bool(pv.get("has_hover", false)):
		preview_valid = false
		return
	preview_valid = bool(pv.get("valid", false))
	var dscore := int(pv.get("delta_score", 0))
	var dsign := "+" if dscore >= 0 else ""
	preview_title.text = "Tile (%d,%d), %s" % [int(pv.get("x", 0)), int(pv.get("y", 0)), "READY" if preview_valid else "BLOCKED"]
	preview_title.add_theme_color_override("font_color", Color.html("#59c9a5") if preview_valid else Color.html("#ff8e86"))
	preview_body.text = "%s\nCost: %s\nRoom: %s · %s (%+d pts)\nFeng Shui Delta: %s%d (%s)" % [
		str(pv.get("reason", "")),
		str(pv.get("cost_label", "--")),
		str(pv.get("cur_role", "")), str(pv.get("cur_grade", "")), int(pv.get("cur_score", 0)),
		dsign, dscore, str(pv.get("delta_note", "")),
	]


func _mk_brush_btn(text: String, selected: bool, cb: Callable, sprite_key: String = "", sprite_tags: String = "") -> Button:
	var b: Button = ui_theme.make_button(("▸ " if selected else "") + text, 10, selected, "vermilion")
	if sprite_key != "":
		b.icon = ui_theme.get_sprite_icon(sim, sprite_key, sprite_tags)
		b.add_theme_constant_override("icon_max_width", 22)
	b.focus_mode = Control.FOCUS_NONE
	b.autowrap_mode = TextServer.AUTOWRAP_OFF
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	b.clip_text = true
	b.custom_minimum_size = Vector2(0, 26)
	b.pressed.connect(cb)
	return b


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
