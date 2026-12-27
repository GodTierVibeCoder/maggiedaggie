class_name VanityMirrorUI
extends Control
## Phase 5 (`v0.5.30`): Mid-Run Bronze Cloud-Dragon Vanity Mirror Studio.
## Full 24-layer 96x96 portrait restyling, 8 color channels, ±6px nudge & horizontal flip,
## 8 Archetype Presets, and XLP5: Share Code copy/import for living cultivators.

signal restyle_applied(msg: String)
signal closed()

const LAYER_TABS := [
	"1. Face",
	"2. Eyes",
	"3. Hair",
	"4. Attire",
	"5. Marks & Aura",
]

const COLOR_CHANNELS := [
	["skin", "Skin"],
	["hair", "Hair"],
	["hair_sub", "2nd Hair"],
	["eyes", "Left Eye"],
	["eyes_right", "Right Eye"],
	["cloth", "Robes"],
	["trim", "Trim"],
	["ornament", "Ornament"],
]

var ui_theme
var sim: XianluSim
var panel: PanelContainer
var preview_tex: TextureRect
var _preview_cache := []
var preset_opt: OptionButton
var share_edit: LineEdit
var status_lbl: Label
var apply_btn: Button
var tab_btns: Array[Button] = []
var layers_vbox: VBoxContainer
var colors_vbox: VBoxContainer

var _opts: Dictionary = {}
var _active_tab := 0
var _base_meta: Dictionary = {}
var _slot_part_ids: Array[String] = []
var _pinned: Array[bool] = []
var _transforms: Dictionary = {}
var _color_idx: Dictionary = {
	"skin": -1, "hair": -1, "hair_sub": -1, "eyes": -1,
	"eyes_right": -1, "cloth": -1, "trim": -1, "ornament": -1,
}
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1.0, -1.0)


func setup(p_theme, p_sim: XianluSim) -> void:
	ui_theme = p_theme
	sim = p_sim
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	z_index = 46
	visible = false

	panel = PanelContainer.new()
	panel.mouse_filter = Control.MOUSE_FILTER_STOP
	panel.clip_contents = true
	if ui_theme != null:
		ui_theme.apply_panel_material(panel, "silk", 10)
	else:
		var ps := StyleBoxFlat.new()
		ps.bg_color = Color(0.055, 0.075, 0.095, 0.98)
		ps.border_color = Color(0.86, 0.72, 0.38, 0.96)
		ps.set_border_width_all(2)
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

	var hdr := HBoxContainer.new()
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.add_theme_constant_override("separation", 6)
	hdr.gui_input.connect(_on_hdr_input)
	root.add_child(hdr)

	var title := _lbl("⠿ Bronze Cloud-Dragon Vanity Mirror (96×96 Studio)", 14, Color.html("#f2da8c"), false)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title.mouse_filter = Control.MOUSE_FILTER_PASS
	hdr.add_child(title)

	var close_b := _btn("✕ Close", 11, false)
	close_b.pressed.connect(close_panel)
	hdr.add_child(close_b)

	status_lbl = _lbl("Adjust your reflection across 24 pixel layers & 8 recolor ramps.", 11, Color.html("#7edfd4"), false)
	root.add_child(status_lbl)

	var body := HBoxContainer.new()
	body.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	root.add_child(body)

	# --- Left Preview Column ---
	var left_scroll := ScrollContainer.new()
	left_scroll.name = "LeftPreviewScroll"
	left_scroll.custom_minimum_size = Vector2(236, 0)
	left_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	left_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	if ui_theme != null:
		ui_theme.configure_touch_scroll(left_scroll)
	body.add_child(left_scroll)

	var left_col := VBoxContainer.new()
	left_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_col.add_theme_constant_override("separation", 6)
	left_scroll.add_child(left_col)

	var pframe := _card(Color(0.035, 0.045, 0.06, 1.0), Color.html("#d4af5c"), 8, 8)
	var cc := CenterContainer.new()
	pframe.add_child(cc)
	preview_tex = TextureRect.new()
	preview_tex.custom_minimum_size = Vector2(192, 192)
	preview_tex.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	preview_tex.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	preview_tex.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	cc.add_child(preview_tex)
	left_col.add_child(pframe)

	var pr_row := HBoxContainer.new()
	pr_row.add_theme_constant_override("separation", 4)
	left_col.add_child(pr_row)
	preset_opt = OptionButton.new()
	preset_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	preset_opt.focus_mode = Control.FOCUS_NONE
	pr_row.add_child(preset_opt)
	var pr_apply := _btn("Preset", 10, false)
	pr_apply.pressed.connect(_apply_selected_preset)
	pr_row.add_child(pr_apply)

	var reroll_b := _btn("🎲 Reroll Unpinned", 11, false)
	reroll_b.pressed.connect(_reroll_unpinned)
	left_col.add_child(reroll_b)

	share_edit = LineEdit.new()
	if ui_theme != null:
		ui_theme.style_input(share_edit, "silk")
	share_edit.placeholder_text = "XLP5:... Share Code"
	share_edit.custom_minimum_size = Vector2(0, 26)
	left_col.add_child(share_edit)

	var sc_row := HBoxContainer.new()
	sc_row.add_theme_constant_override("separation", 4)
	left_col.add_child(sc_row)
	var sc_copy := _btn("Copy Code", 10, false)
	sc_copy.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sc_copy.pressed.connect(_copy_share_code)
	sc_row.add_child(sc_copy)
	var sc_load := _btn("Import", 10, false)
	sc_load.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sc_load.pressed.connect(_import_share_code)
	sc_row.add_child(sc_load)

	apply_btn = _btn("★ Apply Restyle", 12, true)
	apply_btn.custom_minimum_size = Vector2(0, 34)
	apply_btn.pressed.connect(_apply_restyle)
	left_col.add_child(apply_btn)

	# --- Right Controls Column ---
	var right_col := VBoxContainer.new()
	right_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_col.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_col.add_theme_constant_override("separation", 6)
	body.add_child(right_col)

	var ccard := _card(Color(0.075, 0.105, 0.135, 0.96), Color(0.35, 0.42, 0.48, 0.7), 6, 5)
	colors_vbox = VBoxContainer.new()
	colors_vbox.add_theme_constant_override("separation", 3)
	ccard.add_child(colors_vbox)
	right_col.add_child(ccard)

	var trow := HFlowContainer.new()
	trow.add_theme_constant_override("h_separation", 5)
	trow.add_theme_constant_override("v_separation", 4)
	right_col.add_child(trow)
	for i in LAYER_TABS.size():
		var ti: int = i
		var tb := _btn(LAYER_TABS[i], 10, i == 0)
		tb.custom_minimum_size = Vector2(0, 26)
		tb.pressed.connect(func() -> void:
			_active_tab = ti
			_rebuild_layers()
		)
		trow.add_child(tb)
		tab_btns.append(tb)

	var lcard := _card(Color(0.065, 0.09, 0.115, 0.96), Color(0.32, 0.38, 0.44, 0.7), 6, 6)
	lcard.size_flags_vertical = Control.SIZE_EXPAND_FILL
	var lscroll := ScrollContainer.new()
	lscroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	lscroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	lscroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	if ui_theme != null:
		ui_theme.configure_touch_scroll(lscroll)
	lcard.add_child(lscroll)
	layers_vbox = VBoxContainer.new()
	layers_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	layers_vbox.add_theme_constant_override("separation", 4)
	lscroll.add_child(layers_vbox)
	right_col.add_child(lcard)


func apply_layout() -> void:
	if panel == null:
		return
	var vp := get_viewport_rect().size
	if vp.x <= 10.0 or vp.y <= 10.0:
		return
	var compact := vp.x < 900.0 or vp.y < 520.0
	var pw := clampf(vp.x * (0.97 if compact else 0.80), minf(vp.x - 12.0, 560.0), 980.0)
	var ph := clampf(vp.y * (0.95 if compact else 0.84), minf(vp.y - 12.0, 320.0), 620.0)
	panel.size = Vector2(pw, ph)
	if preview_tex != null:
		var ps := 96.0 if compact else 192.0
		preview_tex.custom_minimum_size = Vector2(ps, ps)
		var lscr := panel.find_child("LeftPreviewScroll", true, false) as ScrollContainer
		if lscr != null:
			lscr.custom_minimum_size = Vector2(196, 0) if compact else Vector2(236, 0)
	if _custom_pos.x >= 0.0:
		panel.position = Vector2(
			clampf(_custom_pos.x, 4.0, maxf(4.0, vp.x - pw - 4.0)),
			clampf(_custom_pos.y, 4.0, maxf(4.0, vp.y - ph - 4.0))
		)
	else:
		panel.position = Vector2(maxf(4.0, (vp.x - pw) * 0.5), maxf(4.0, (vp.y - ph) * 0.5))


func open_mirror() -> void:
	if sim == null:
		return
	_opts = sim.character_options()
	var raw: String = sim.vanity_mirror_json()
	var parsed = JSON.parse_string(raw)
	if not (parsed is Dictionary) or not bool(parsed.get("ok", false)):
		return
	_base_meta = parsed
	_slot_part_ids.clear()
	_pinned.clear()
	var sp: Array = parsed.get("slot_parts", [])
	var slots: Array = _opts.get("portrait_slots", [])
	for i in slots.size():
		_slot_part_ids.append(str(sp[i]) if i < sp.size() else "")
		_pinned.append(false)
	_transforms = (parsed.get("transforms", {}) as Dictionary).duplicate(true)
	for pair in COLOR_CHANNELS:
		var ck := str(pair[0])
		_color_idx[ck] = int(parsed.get(ck, -1))
	share_edit.text = str(parsed.get("share_code", ""))
	var near := bool(parsed.get("near_mirror", false))
	apply_btn.disabled = not near
	status_lbl.text = "Ready, click ★ Apply Restyle to save your new visage." if near else "Preview Mode (stand within 2 tiles of a Bronze Vanity Mirror to save)."
	status_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8") if near else Color.html("#e0b254"))

	preset_opt.clear()
	for pr in _opts.get("portrait_presets", []):
		if pr is Dictionary:
			preset_opt.add_item(str(pr.get("label", pr.get("id", "Preset"))))

	_rebuild_colors()
	_rebuild_layers()
	_refresh_preview()
	visible = true
	apply_layout()


func close_panel() -> void:
	if share_edit != null:
		share_edit.release_focus()
	visible = false
	closed.emit()


func _build_spec_dict() -> Dictionary:
	return {
		"seed": int(_base_meta.get("world_seed", 42)),
		"portrait_seed": 1,
		"sex": str(_base_meta.get("sex", "male")),
		"age": int(_base_meta.get("age", 19)),
		"species": str(_base_meta.get("species", "human")),
		"physique": str(_base_meta.get("physique", "")),
		"portrait_parts": ",".join(PackedStringArray(_slot_part_ids)),
		"portrait_skin": int(_color_idx.get("skin", -1)),
		"portrait_hair": int(_color_idx.get("hair", -1)),
		"portrait_hair_sub": int(_color_idx.get("hair_sub", -1)),
		"portrait_eyes": int(_color_idx.get("eyes", -1)),
		"portrait_eyes_right": int(_color_idx.get("eyes_right", -1)),
		"portrait_cloth": int(_color_idx.get("cloth", -1)),
		"portrait_trim": int(_color_idx.get("trim", -1)),
		"portrait_ornament": int(_color_idx.get("ornament", -1)),
		"portrait_transforms": JSON.stringify(_transforms),
	}


func _refresh_preview() -> void:
	if sim == null or preview_tex == null:
		return
	var ev: Dictionary = sim.evaluate_character_spec(_build_spec_dict())
	var sz := int(ev.get("size", 0))
	var rgba: PackedByteArray = ev.get("rgba", PackedByteArray())
	if sz > 0 and rgba.size() == sz * sz * 4:
		ui_theme.update_rgba_texture(preview_tex, _preview_cache, sz, sz, rgba)


func _rebuild_colors() -> void:
	_clear(colors_vbox)
	var sw_dict: Dictionary = _opts.get("color_swatches", {})
	for pair in COLOR_CHANNELS:
		var ck := str(pair[0])
		var cap := str(pair[1])
		var arr: PackedColorArray = sw_dict.get(ck, PackedColorArray())
		if arr.is_empty():
			continue
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 3)
		colors_vbox.add_child(row)
		var kl := _lbl(cap, 10, Color.html("#d4c8a6"), false)
		kl.custom_minimum_size = Vector2(62, 0)
		row.add_child(kl)
		var cur := int(_color_idx.get(ck, -1))
		var auto_b := _btn("A", 9, cur < 0)
		auto_b.custom_minimum_size = Vector2(20, 18)
		auto_b.pressed.connect(func() -> void:
			_color_idx[ck] = -1
			_rebuild_colors()
			_refresh_preview()
		)
		row.add_child(auto_b)
		for i in arr.size():
			var idx: int = i
			var sw := Button.new()
			sw.focus_mode = Control.FOCUS_NONE
			sw.custom_minimum_size = Vector2(18, 18)
			var st := StyleBoxFlat.new()
			st.bg_color = arr[idx]
			st.border_color = Color.html("#ffffff") if cur == idx else Color(0.15, 0.18, 0.22, 0.9)
			st.set_border_width_all(2 if cur == idx else 1)
			st.set_corner_radius_all(2)
			sw.add_theme_stylebox_override("normal", st)
			sw.add_theme_stylebox_override("hover", st)
			sw.pressed.connect(func() -> void:
				_color_idx[ck] = idx
				_rebuild_colors()
				_refresh_preview()
			)
			row.add_child(sw)


func _rebuild_layers() -> void:
	for i in tab_btns.size():
		var active := (i == _active_tab)
		tab_btns[i].add_theme_color_override("font_color", Color.html("#f7e5ad") if active else Color.html("#b9c4cc"))
	_clear(layers_vbox)
	var slots: Array = _opts.get("portrait_slots", [])
	for i in slots.size():
		var si: int = i
		var sd: Dictionary = slots[si]
		if int(sd.get("tab_idx", 0)) != _active_tab:
			continue
		var slot_id := str(sd.get("slot_id", ""))
		var parts: Array = sd.get("parts", [])
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 4)
		layers_vbox.add_child(row)

		var pin_b := _btn("📌" if _pinned[si] else "○", 10, _pinned[si])
		pin_b.custom_minimum_size = Vector2(26, 24)
		pin_b.pressed.connect(func() -> void:
			_pinned[si] = not _pinned[si]
			_rebuild_layers()
		)
		row.add_child(pin_b)

		var kl := _lbl(str(sd.get("slot", slot_id)), 10, Color.html("#f2da8c"), false)
		kl.custom_minimum_size = Vector2(118, 0)
		kl.clip_text = true
		row.add_child(kl)

		var prev_b := _btn("<", 10, false)
		prev_b.custom_minimum_size = Vector2(22, 24)
		prev_b.pressed.connect(func() -> void: _step_slot(si, parts, -1))
		row.add_child(prev_b)

		var opt := OptionButton.new()
		opt.focus_mode = Control.FOCUS_NONE
		opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		var cur_id := _slot_part_ids[si] if si < _slot_part_ids.size() else ""
		for j in parts.size():
			var pd: Dictionary = parts[j]
			opt.add_item(str(pd.get("name", "")), j)
			opt.set_item_metadata(j, str(pd.get("id", "")))
			if str(pd.get("id", "")) == cur_id:
				opt.selected = j
		opt.item_selected.connect(func(sel: int) -> void:
			_slot_part_ids[si] = str(opt.get_item_metadata(sel))
			_refresh_preview()
		)
		row.add_child(opt)

		var next_b := _btn(">", 10, false)
		next_b.custom_minimum_size = Vector2(22, 24)
		next_b.pressed.connect(func() -> void: _step_slot(si, parts, 1))
		row.add_child(next_b)

		if bool(sd.get("can_transform", false)):
			var tr_row := HBoxContainer.new()
			tr_row.add_theme_constant_override("separation", 3)
			var pad := Control.new()
			pad.custom_minimum_size = Vector2(148, 0)
			tr_row.add_child(pad)
			var cur_tr: Dictionary = _transforms.get(slot_id, {"dx": 0, "dy": 0, "flip_x": false})
			for btn_spec in [["←", -1, 0], ["→", 1, 0], ["↑", 0, -1], ["↓", 0, 1]]:
				var dx_d: int = int(btn_spec[1])
				var dy_d: int = int(btn_spec[2])
				var nb := _btn(str(btn_spec[0]), 9, false)
				nb.custom_minimum_size = Vector2(22, 20)
				nb.pressed.connect(func() -> void: _nudge_slot(slot_id, dx_d, dy_d, false))
				tr_row.add_child(nb)
			var fl := _btn("⇄", 9, bool(cur_tr.get("flip_x", false)))
			fl.custom_minimum_size = Vector2(24, 20)
			fl.pressed.connect(func() -> void: _nudge_slot(slot_id, 0, 0, true))
			tr_row.add_child(fl)
			var rst := _btn("0", 9, false)
			rst.custom_minimum_size = Vector2(20, 20)
			rst.pressed.connect(func() -> void:
				_transforms.erase(slot_id)
				_rebuild_layers()
				_refresh_preview()
			)
			tr_row.add_child(rst)
			tr_row.add_child(_lbl("(%+d,%+d)%s" % [int(cur_tr.get("dx", 0)), int(cur_tr.get("dy", 0)), " Flip" if bool(cur_tr.get("flip_x", false)) else ""], 9, Color.html("#98aab6"), false))
			layers_vbox.add_child(tr_row)


func _step_slot(si: int, parts: Array, delta: int) -> void:
	if parts.is_empty():
		return
	var cur := 0
	for j in parts.size():
		if str(parts[j].get("id", "")) == _slot_part_ids[si]:
			cur = j
			break
	var nxt := posmod(cur + delta, parts.size())
	_slot_part_ids[si] = str(parts[nxt].get("id", ""))
	_rebuild_layers()
	_refresh_preview()


func _nudge_slot(slot_id: String, ddx: int, ddy: int, toggle_flip: bool) -> void:
	var tr: Dictionary = _transforms.get(slot_id, {"dx": 0, "dy": 0, "flip_x": false}).duplicate()
	tr["dx"] = clampi(int(tr.get("dx", 0)) + ddx, -6, 6)
	tr["dy"] = clampi(int(tr.get("dy", 0)) + ddy, -6, 6)
	if toggle_flip:
		tr["flip_x"] = not bool(tr.get("flip_x", false))
	if int(tr["dx"]) == 0 and int(tr["dy"]) == 0 and not bool(tr["flip_x"]):
		_transforms.erase(slot_id)
	else:
		_transforms[slot_id] = tr
	_rebuild_layers()
	_refresh_preview()


func _apply_selected_preset() -> void:
	var presets: Array = _opts.get("portrait_presets", [])
	var idx := preset_opt.selected
	if idx < 0 or idx >= presets.size():
		return
	var pr: Dictionary = presets[idx]
	var pmap: Dictionary = pr.get("parts_map", {})
	var slots: Array = _opts.get("portrait_slots", [])
	for i in slots.size():
		if _pinned[i]:
			continue
		var sid := str(slots[i].get("slot_id", ""))
		if pmap.has(sid):
			_slot_part_ids[i] = str(pmap[sid])
	for pair in COLOR_CHANNELS:
		var ck := str(pair[0])
		if pr.has(ck):
			_color_idx[ck] = int(pr[ck])
	_transforms.clear()
	_rebuild_colors()
	_rebuild_layers()
	_refresh_preview()
	status_lbl.text = "Applied preset: %s" % str(pr.get("label", ""))


func _reroll_unpinned() -> void:
	var slots: Array = _opts.get("portrait_slots", [])
	for i in slots.size():
		if _pinned[i]:
			continue
		var parts: Array = slots[i].get("parts", [])
		if parts.size() > 1:
			_slot_part_ids[i] = str(parts[randi_range(1, parts.size() - 1)].get("id", ""))
	_rebuild_layers()
	_refresh_preview()


func _copy_share_code() -> void:
	if sim == null:
		return
	var code: String = sim.encode_portrait_share_code(_build_spec_dict())
	share_edit.text = code
	DisplayServer.clipboard_set(code)
	status_lbl.text = "Copied XLP5: Share Code to clipboard!"


func _import_share_code() -> void:
	if sim == null:
		return
	var res: Dictionary = sim.decode_portrait_share_code(share_edit.text.strip_edges())
	if not bool(res.get("ok", false)):
		status_lbl.text = str(res.get("message", "Invalid share code."))
		status_lbl.add_theme_color_override("font_color", Color.html("#f07878"))
		return
	var parts_csv := str(res.get("portrait_parts", ""))
	var arr := parts_csv.split(",")
	var slots: Array = _opts.get("portrait_slots", [])
	for i in slots.size():
		_slot_part_ids[i] = arr[i] if i < arr.size() else ""
	for pair in COLOR_CHANNELS:
		var ck := str(pair[0])
		_color_idx[ck] = int(res.get("portrait_" + ck, -1))
	var tr_parsed = JSON.parse_string(str(res.get("portrait_transforms", "{}")))
	_transforms = tr_parsed if tr_parsed is Dictionary else {}
	_rebuild_colors()
	_rebuild_layers()
	_refresh_preview()
	status_lbl.text = "Imported XLP5: portrait code!"
	status_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8"))


func _apply_restyle() -> void:
	if sim == null:
		return
	var raw: String = sim.apply_vanity_mirror_restyle(_build_spec_dict())
	var res = JSON.parse_string(raw)
	if res is Dictionary:
		var msg := str(res.get("message", ""))
		status_lbl.text = msg
		status_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8") if bool(res.get("ok", false)) else Color.html("#f07878"))
		if bool(res.get("ok", false)):
			restyle_applied.emit(msg)


func _lbl(txt: String, sz: int, col: Color, wrap: bool) -> Label:
	var l: Label = ui_theme.make_label(sz)
	l.text = txt
	l.add_theme_color_override("font_color", col)
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART if wrap else TextServer.AUTOWRAP_OFF
	return l


func _btn(txt: String, sz: int, accent: bool) -> Button:
	var b: Button = ui_theme.make_button(txt, sz, accent, "silk")
	b.focus_mode = Control.FOCUS_NONE
	return b


func _card(_bg: Color, _border: Color, pad_x: int, pad_y: int) -> PanelContainer:
	if ui_theme != null:
		return ui_theme.make_card("silk", pad_x, pad_y)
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
