extends Control
class_name CraftingStudioUI
## Split-Pane Crafting & Refinement Studio (`v0.5.12`).
## Shows live nearby workstation badges, category tabs, wrapped unclipped ingredient checklists,
## Stage-2 Five-Element material choices, batch crafting (x1 / x5 / Max), and stays open with
## persistent status/error feedback when tapping recipes.

signal action_performed(res: Dictionary)
signal closed()

var ui_theme
var sim: XianluSim
var panel: Panel
var title_lbl: Label
var station_row: HFlowContainer
var feedback_panel: PanelContainer
var feedback_lbl: Label
var tab_row: HFlowContainer
var recipe_scroll: ScrollContainer
var recipe_vbox: VBoxContainer
var detail_scroll: ScrollContainer
var detail_vbox: VBoxContainer

var active_cat := "all"
var selected_id := ""
var selected_material := ""
var _last_data: Dictionary = {}
var _last_raw_key := ""
var _tab_buttons: Dictionary = {}
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1, -1)


func setup(p_theme, p_sim: XianluSim) -> void:
	ui_theme = p_theme
	sim = p_sim
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)
	z_index = 40
	visible = false
	_build_ui()


func _build_ui() -> void:
	panel = ui_theme.make_fixed_panel(10, true, "jade")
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

	# Draggable Header
	var hdr := HBoxContainer.new()
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.gui_input.connect(_on_hdr_input)
	root.add_child(hdr)

	title_lbl = ui_theme.make_label(14)
	title_lbl.text = ui_theme.with_drag_grip("Crafting & Refinement Studio")
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	title_lbl.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	hdr.add_child(title_lbl)

	var natal_btn: Button = ui_theme.make_button("Natal Fabao (N)", 10, false, "jade")
	natal_btn.focus_mode = Control.FOCUS_NONE
	natal_btn.pressed.connect(func() -> void:
		visible = false
		closed.emit()
		var p := get_parent()
		if p != null and p.get_parent() != null and p.get_parent().has_method("_on_toolbar_action"):
			p.get_parent().call("_on_toolbar_action", "natal_hub")
	)
	hdr.add_child(natal_btn)

	var close_btn: Button = ui_theme.make_button("✕ Close", 11, false, "jade")
	close_btn.pressed.connect(func() -> void:
		visible = false
		closed.emit()
	)
	hdr.add_child(close_btn)

	# Live nearby workstation strip
	station_row = HFlowContainer.new()
	station_row.add_theme_constant_override("h_separation", 4)
	station_row.add_theme_constant_override("v_separation", 3)
	root.add_child(station_row)

	# Persistent physical inline status/error alert bar
	feedback_panel = ui_theme.make_card("jade", 8, 6)
	root.add_child(feedback_panel)
	feedback_lbl = ui_theme.make_label(11)
	feedback_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	feedback_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	feedback_lbl.text = "Select a recipe or gear item to inspect requirements, materials, and batch craft."
	feedback_lbl.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
	feedback_panel.add_child(feedback_lbl)

	# Category tabs
	tab_row = HFlowContainer.new()
	tab_row.add_theme_constant_override("h_separation", 4)
	tab_row.add_theme_constant_override("v_separation", 3)
	root.add_child(tab_row)
	var cats := [
		["all", "All"],
		["tools", "Tools"],
		["gear", "Gear"],
		["alchemy", "Alchemy"],
		["cooking", "Cooking"],
		["bags_kits", "Bags & Kits"],
		["upgrade", "Upgrade (+1..+9)"],
	]
	for c in cats:
		var cid: String = c[0]
		var clbl: String = c[1]
		var b: Button = ui_theme.make_button(clbl, 10, cid == active_cat, "jade")
		b.pressed.connect(func() -> void:
			active_cat = cid
			selected_id = ""
			selected_material = ""
			_update_tabs()
			refresh()
		)
		tab_row.add_child(b)
		_tab_buttons[cid] = b

	# Split-pane body
	var split := HBoxContainer.new()
	split.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_theme_constant_override("separation", 8)
	root.add_child(split)

	recipe_scroll = ScrollContainer.new()
	recipe_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	recipe_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	recipe_scroll.size_flags_stretch_ratio = 0.44
	recipe_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(recipe_scroll)
	split.add_child(recipe_scroll)

	recipe_vbox = VBoxContainer.new()
	recipe_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	recipe_vbox.add_theme_constant_override("separation", 3)
	recipe_scroll.add_child(recipe_vbox)

	var detail_panel: PanelContainer = ui_theme.make_card("jade", 8, 8)
	detail_panel.size_flags_vertical = Control.SIZE_EXPAND_FILL
	detail_panel.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	detail_panel.size_flags_stretch_ratio = 0.56
	detail_panel.clip_contents = true
	split.add_child(detail_panel)

	detail_scroll = ScrollContainer.new()
	detail_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	detail_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	detail_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(detail_scroll)
	detail_panel.add_child(detail_scroll)

	detail_vbox = VBoxContainer.new()
	detail_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	detail_vbox.add_theme_constant_override("separation", 6)
	detail_scroll.add_child(detail_vbox)

	apply_layout()


func _update_tabs() -> void:
	for cid in _tab_buttons.keys():
		var b: Button = _tab_buttons[cid]
		ui_theme.restyle_button(
			b,
			ui_theme.role("ui_background"),
			ui_theme.role("ui_panel"),
			ui_theme.role("ui_highlight"),
			ui_theme.role("ui_text"),
			ui_theme.role("ui_text_dim"),
			cid == active_cat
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
	visible = !visible
	if visible:
		apply_layout()
		refresh()
	else:
		closed.emit()


func open_panel() -> void:
	visible = true
	apply_layout()
	refresh()
	call_deferred("apply_layout")


func apply_layout() -> void:
	var vp := get_viewport_rect().size
	if vp.x <= 10.0 or vp.y <= 10.0:
		return
	var w := clampf(vp.x * 0.88, 520.0, 900.0)
	var h := clampf(vp.y * 0.84, 300.0, 620.0)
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
	if feedback_lbl != null:
		feedback_lbl.custom_minimum_size.x = maxf(180.0, w - 44.0)


func _do_craft(act: String, target: String, batch: int, mat_id: String) -> void:
	if sim == null:
		return
	var raw: String = sim.crafting_studio_action(act, target, batch, mat_id)
	var parsed = JSON.parse_string(raw)
	if parsed is Dictionary:
		var ok := bool(parsed.get("ok", false))
		var msg := str(parsed.get("message", ""))
		if feedback_panel != null:
			ui_theme.set_panel_bg(
				feedback_panel,
				Color.html("#0e201f") if ok else Color.html("#2b1514"),
				Color.html("#2b6359") if ok else Color.html("#eb5e3c")
			)
		feedback_lbl.text = ("✓ " if ok else "⚠ ") + msg
		feedback_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8") if ok else Color.html("#ffb4a1"))
		action_performed.emit(parsed)
	refresh()


func refresh() -> void:
	if sim == null or !visible:
		return
	var raw: String = sim.crafting_studio_json()
	var rk := "%s|%s|%s|%d|%s" % [active_cat, selected_id, selected_material, int(ui_theme.font_scale_idx), raw]
	if rk == _last_raw_key:
		return
	var parsed = JSON.parse_string(raw)
	if !(parsed is Dictionary) or !parsed.get("ok", false):
		return
	_last_raw_key = rk
	_last_data = parsed

	for ch in station_row.get_children():
		ch.queue_free()
	var bg_col: Color = ui_theme.role("ui_background")
	var hi_col: Color = ui_theme.role("ui_highlight")
	ui_theme.set_panel_bg(panel, Color(bg_col.r, bg_col.g, bg_col.b, 0.98), hi_col)
	if title_lbl != null:
		title_lbl.add_theme_color_override("font_color", hi_col)
	if feedback_lbl != null and feedback_lbl.text.begins_with("Select a recipe"):
		if feedback_panel != null:
			ui_theme.set_panel_bg(feedback_panel, Color.html("#0c181e"), Color.html("#24404a"))
		feedback_lbl.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
	_update_tabs()
	var st_lbl: Label = ui_theme.make_label(10)
	st_lbl.text = "Stations:"
	st_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	st_lbl.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	st_lbl.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
	station_row.add_child(st_lbl)
	var stations: Array = parsed.get("workstations", [])
	for st in stations:
		if st is Dictionary:
			var ok := bool(st.get("present", false))
			var pill: Label = ui_theme.make_label(10)
			pill.text = ("● %s" if ok else "○ %s") % str(st.get("label", ""))
			pill.autowrap_mode = TextServer.AUTOWRAP_OFF
			pill.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
			pill.tooltip_text = str(st.get("full_name", ""))
			pill.add_theme_color_override("font_color", Color(0.52, 0.92, 0.60) if ok else ui_theme.role("ui_text_dim"))
			station_row.add_child(pill)

	for ch in recipe_vbox.get_children():
		ch.queue_free()
	for ch in detail_vbox.get_children():
		ch.queue_free()

	if active_cat == "upgrade":
		_render_upgrade_pane(parsed)
		return

	var all_recipes: Array = parsed.get("recipes", [])
	var filtered: Array[Dictionary] = []
	for r in all_recipes:
		if r is Dictionary:
			if active_cat == "all" or str(r.get("category", "")) == active_cat:
				filtered.append(r)

	if selected_id.is_empty() and filtered.size() > 0:
		selected_id = str(filtered[0].get("id", ""))

	var chosen: Dictionary = {}
	for r in filtered:
		var rid := str(r.get("id", ""))
		var ready := bool(r.get("ready", false))
		var mark := "✓ " if ready else "· "
		var b: Button = ui_theme.make_button("%s%s" % [mark, str(r.get("name", ""))], 10, rid == selected_id, "jade")
		b.icon = ui_theme.get_sprite_icon(sim, str(r.get("sprite", "")), str(r.get("sprite_tags", "")))
		b.add_theme_constant_override("icon_max_width", 22)
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT
		b.clip_text = true
		b.pressed.connect(func() -> void:
			selected_id = rid
			selected_material = ""
			refresh()
		)
		recipe_vbox.add_child(b)
		if rid == selected_id:
			chosen = r

	if chosen.is_empty():
		var none_l: Label = ui_theme.make_label(11)
		none_l.text = "No recipes in this category."
		none_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		detail_vbox.add_child(none_l)
		return

	var rhdr := HBoxContainer.new()
	rhdr.add_theme_constant_override("separation", 8)
	var ricon: TextureRect = ui_theme.make_sprite_icon(sim, str(chosen.get("sprite", "")), 40, str(chosen.get("sprite_tags", "")))
	rhdr.add_child(ricon)
	var rtitle: Label = ui_theme.make_label(14)
	rtitle.text = str(chosen.get("name", ""))
	rtitle.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rtitle.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	rtitle.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	rhdr.add_child(rtitle)
	detail_vbox.add_child(rhdr)

	var meta: Label = ui_theme.make_label(10)
	meta.text = "%s · Station: %s · Output ×%d" % [
		str(chosen.get("discipline", "")),
		str(chosen.get("station_label", "By Hand")),
		int(chosen.get("output_count", 1)),
	]
	meta.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	meta.add_theme_color_override("font_color", Color(0.55, 0.90, 0.62) if bool(chosen.get("station_ok", false)) else Color(0.95, 0.60, 0.45))
	detail_vbox.add_child(meta)

	var desc := str(chosen.get("description", ""))
	if !desc.is_empty():
		var dl: Label = ui_theme.make_label(11)
		dl.text = desc
		dl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		detail_vbox.add_child(dl)

	var ing_hdr: Label = ui_theme.make_label(11)
	ing_hdr.text = "Required Materials (locked items ignored):"
	ing_hdr.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	detail_vbox.add_child(ing_hdr)

	var ings: Array = chosen.get("ingredients", [])
	for ing in ings:
		if ing is Dictionary:
			var ok := bool(ing.get("ok", false))
			var irow := HBoxContainer.new()
			irow.add_theme_constant_override("separation", 6)
			irow.add_child(ui_theme.make_sprite_icon(sim, str(ing.get("sprite", ing.get("item_id", ""))), 20))
			var il: Label = ui_theme.make_label(11)
			il.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			il.text = "%s %s  (%d / %d)" % [
				"✓" if ok else "✗",
				str(ing.get("name", "")),
				int(ing.get("have", 0)),
				int(ing.get("need", 1)),
			]
			il.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			il.add_theme_color_override("font_color", Color(0.55, 0.92, 0.62) if ok else Color(0.95, 0.55, 0.45))
			irow.add_child(il)
			detail_vbox.add_child(irow)

	var mats: Array = chosen.get("material_choices", [])
	if mats.size() > 0:
		var mhdr: Label = ui_theme.make_label(11)
		mhdr.text = "Material Affinity (Stage-2 Inheritance):"
		mhdr.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
		detail_vbox.add_child(mhdr)
		var mflow := HFlowContainer.new()
		mflow.add_theme_constant_override("h_separation", 4)
		mflow.add_theme_constant_override("v_separation", 3)
		for m in mats:
			if m is Dictionary:
				var mid := str(m.get("id", ""))
				var mb: Button = ui_theme.make_button("%s [%s]" % [str(m.get("name", "")), str(m.get("element", "None"))], 10, mid == selected_material, "jade")
				mb.pressed.connect(func() -> void:
					selected_material = "" if selected_material == mid else mid
					refresh()
				)
				mflow.add_child(mb)
		detail_vbox.add_child(mflow)

	var blocked := str(chosen.get("blocked_reason", ""))
	if !blocked.is_empty():
		var bl: Label = ui_theme.make_label(11)
		bl.text = "Blocked: " + blocked
		bl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		bl.add_theme_color_override("font_color", Color(0.95, 0.55, 0.45))
		detail_vbox.add_child(bl)

	var max_b := int(chosen.get("max_batch", 0))
	var rid_str := str(chosen.get("id", ""))
	var brow := HFlowContainer.new()
	brow.add_theme_constant_override("h_separation", 5)
	brow.add_theme_constant_override("v_separation", 4)
	var c1: Button = ui_theme.make_button("Craft ×1", 11, max_b >= 1, "jade")
	c1.pressed.connect(func() -> void: _do_craft("craft", rid_str, 1, selected_material))
	brow.add_child(c1)

	var c5: Button = ui_theme.make_button("Craft ×5", 11, false, "jade")
	c5.disabled = max_b < 2
	c5.pressed.connect(func() -> void: _do_craft("craft", rid_str, mini(5, max_b), selected_material))
	brow.add_child(c5)

	var cm: Button = ui_theme.make_button("Craft Max (%d)" % max_b, 11, false, "jade")
	cm.disabled = max_b < 1
	cm.pressed.connect(func() -> void: _do_craft("craft", rid_str, maxi(1, max_b), selected_material))
	brow.add_child(cm)
	detail_vbox.add_child(brow)
	ui_theme.configure_touch_scroll(recipe_scroll)
	ui_theme.configure_touch_scroll(detail_scroll)


func _render_upgrade_pane(parsed: Dictionary) -> void:
	var stones := int(parsed.get("spirit_stones", 0))
	var upg: Array = parsed.get("upgradable", [])
	if upg.is_empty():
		var el: Label = ui_theme.make_label(11)
		el.text = "No upgradable weapons/armor below +9."
		el.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		detail_vbox.add_child(el)
		return
	var sel_item: Dictionary = {}
	for it in upg:
		if it is Dictionary:
			var sid := str(it.get("sid", 0))
			if selected_id.is_empty():
				selected_id = sid
			var b: Button = ui_theme.make_button("[%s] %s (+%d)" % [str(it.get("slot_name", "")), str(it.get("display_name", "")), int(it.get("refinement", 0))], 10, sid == selected_id, "jade")
			b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			b.alignment = HORIZONTAL_ALIGNMENT_LEFT
			b.clip_text = true
			b.pressed.connect(func() -> void:
				selected_id = sid
				refresh()
			)
			recipe_vbox.add_child(b)
			if sid == selected_id:
				sel_item = it
	if !sel_item.is_empty():
		var tl: Label = ui_theme.make_label(13)
		tl.text = "Refine %s (+%d -> +%d)" % [str(sel_item.get("display_name", "")), int(sel_item.get("refinement", 0)), int(sel_item.get("refinement", 0)) + 1]
		tl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		tl.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
		detail_vbox.add_child(tl)
		var info: Label = ui_theme.make_label(11)
		info.text = "Uses 1 Spirit Stone or Spirit-Iron Ore (have %d unlocked Spirit Stones)." % stones
		info.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		detail_vbox.add_child(info)
		var rsid := str(sel_item.get("sid", 0))
		var rbtn: Button = ui_theme.make_button("Attempt Spirit Refinement", 11, stones > 0, "jade")
		rbtn.pressed.connect(func() -> void: _do_craft("refine", rsid, 1, ""))
		detail_vbox.add_child(rbtn)
