class_name ArchitectPaletteUI
extends CanvasLayer
## Phase 7 (v0.5.30): Non-blocking right-docked Dongfu Architect Brush Palette (F9).
## Allows live map hover Feng Shui room-grade delta preview and one-click tile painting
## while WASD movement and camera stay fully active.

signal brush_painted(res: Dictionary)
signal sect_studio_requested()
signal closed()

const CAT_DEFS := [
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
var cat_btns: Dictionary = {}
var brush_vbox: VBoxContainer
var preview_title: Label
var preview_body: Label
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1.0, -1.0)


func setup(p_theme, p_sim: XianluSim) -> void:
	ui_theme = p_theme
	sim = p_sim
	layer = 24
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

	# 5 Category Tabs
	var crow := HBoxContainer.new()
	crow.add_theme_constant_override("separation", 3)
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

	var scr := ScrollContainer.new()
	scr.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scr.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(scr)
	vb.add_child(scr)
	brush_vbox = VBoxContainer.new()
	brush_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	brush_vbox.add_theme_constant_override("separation", 4)
	scr.add_child(brush_vbox)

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
	var w := 308.0
	var h := clampf(vp.y - 310.0, 320.0, 412.0)
	panel.custom_minimum_size = Vector2(w, h)
	panel.size = Vector2(w, h)
	if _custom_pos.x < 0.0:
		panel.position = Vector2(maxf(8.0, vp.x - w - 12.0), 198.0)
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
	if active_cat == "sect":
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
	stock_lbl.text = "Copper: %dc · Plank: %d · Stone: %d · Jade: %d\nParcel Deed: %s" % [
		int(parsed.get("copper", 0)), int(parsed.get("planks", 0)),
		int(parsed.get("stones", 0)), int(parsed.get("jade", 0)),
		"OWNED" if deed_on else "Unclaimed",
	]
	deed_btn.visible = not deed_on
	overlay_btn.text = "Feng Shui: ON" if bool(parsed.get("feng_shui_overlay", false)) else "Feng Shui: OFF"

	for c in brush_vbox.get_children():
		brush_vbox.remove_child(c)
		c.queue_free()

	match active_cat:
		"floor":
			for fb in FLOOR_BRUSHES:
				var fkey: String = fb[0]
				var b := _mk_brush_btn(fb[1], active_arg == fkey, func() -> void:
					active_arg = fkey
					refresh())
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
