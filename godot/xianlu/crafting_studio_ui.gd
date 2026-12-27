extends Control
class_name CraftingStudioUI
## Split-Pane Crafting & Refinement Studio (`v0.5.12`).
## Shows live nearby workstation badges, category tabs, wrapped unclipped ingredient checklists,
## Stage-2 Five-Element material choices, batch crafting (x1 / x5 / Max), and stays open with
## persistent status/error feedback when tapping recipes.

signal action_performed(res: Dictionary)
signal compendium_requested(cat: int, query: String)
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
var top_safe_margin: float = 0.0
var sfx_node: Node = null


func _play_ui_sfx(cue: String) -> void:
	if sfx_node != null and sfx_node.has_method("play_cue"):
		sfx_node.play_cue(cue)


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

	var salvage_btn: Button = ui_theme.make_button("Salvage Junk", 10, false, "jade")
	salvage_btn.tooltip_text = "Break down unlocked Crude/Common weapons & armor into scrap (skips locked, curio, set, refined & unique items)"
	salvage_btn.pressed.connect(func() -> void: _do_craft("salvage_junk", "", 1, ""))
	hdr.add_child(salvage_btn)

	var repeat_btn: Button = ui_theme.make_button("Repeat x5", 10, false, "jade")
	repeat_btn.tooltip_text = "Repeat your most recent crafted recipe up to 5 times"
	repeat_btn.pressed.connect(func() -> void: _do_craft("repeat_last_craft", "", 5, ""))
	hdr.add_child(repeat_btn)

	var natal_btn: Button = ui_theme.make_button("Natal Fabao (N)", 10, false, "jade")
	natal_btn.set_meta("tut_id", "btn:natal_fabao")
	natal_btn.focus_mode = Control.FOCUS_NONE
	natal_btn.pressed.connect(func() -> void:
		visible = false
		closed.emit()
		var p := get_parent()
		if p != null and p.get_parent() != null and p.get_parent().has_method("_on_toolbar_action"):
			p.get_parent().call("_on_toolbar_action", "natal_hub")
	)
	hdr.add_child(natal_btn)

	var help_btn: Button = ui_theme.make_button("?", 11, false, "jade")
	help_btn.tooltip_text = "Open Dao Compendium (Crafting & Alchemy)"
	help_btn.custom_minimum_size = Vector2(28, 0)
	help_btn.pressed.connect(func() -> void: compendium_requested.emit(3, ""))
	hdr.add_child(help_btn)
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
		["upgrade", "Treasure Forge"],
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
		b.set_meta("tut_id", "tab:" + cid)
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
	_play_ui_sfx("ui_open")
	apply_layout()
	refresh()
	call_deferred("apply_layout")


func apply_layout() -> void:
	var vp := get_viewport_rect().size
	if vp.x <= 10.0 or vp.y <= 10.0:
		return
	var avail_h := maxf(180.0, vp.y - top_safe_margin - 12.0)
	var w := clampf(vp.x * 0.88, 520.0, 900.0)
	var h := clampf(avail_h * 0.92, minf(avail_h, 240.0), 620.0)
	w = minf(w, vp.x - 16.0)
	h = minf(h, avail_h)
	var pos := Vector2((vp.x - w) * 0.5, top_safe_margin + maxf(2.0, (vp.y - top_safe_margin - h) * 0.5))
	if _custom_pos.x >= 0.0:
		pos = Vector2(
			clampf(_custom_pos.x, 4.0, vp.x - w - 4.0),
			clampf(_custom_pos.y, top_safe_margin + 2.0, maxf(top_safe_margin + 2.0, vp.y - h - 4.0))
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
		if ok and act in ["craft", "refine", "repeat_last_craft", "inscribe", "socket_gem", "unsocket_gem", "erase_inscription", "blood_bind", "commune_spirit"]:
			_play_ui_sfx("craft")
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
		var is_pinned := bool(r.get("pinned", false))
		var mark := ("★ " if is_pinned else "") + ("✓ " if ready else "· ")
		var b: Button = ui_theme.make_button("%s%s" % [mark, str(r.get("name", ""))], 10, rid == selected_id, "jade")
		b.icon = ui_theme.get_sprite_icon(sim, str(r.get("sprite", "")), str(r.get("sprite_tags", "")))
		b.set_meta("tut_id", "recipe:" + rid)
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
	var pin_btn: Button = ui_theme.make_button("★ Unpin" if bool(chosen.get("pinned", false)) else "☆ Pin", 10, bool(chosen.get("pinned", false)), "jade")
	pin_btn.focus_mode = Control.FOCUS_NONE
	pin_btn.tooltip_text = "Pin this recipe to the top of your crafting list"
	pin_btn.pressed.connect(func() -> void: _do_craft("toggle_pin_recipe", str(chosen.get("id", "")), 1, ""))
	rhdr.add_child(pin_btn)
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
			var chest_n := int(ing.get("chest_have", 0))
			var chest_tag := " (%d in chest)" % chest_n if chest_n > 0 else ""
			il.text = "%s %s  (%d / %d)%s" % [
				"✓" if ok else "✗",
				str(ing.get("name", "")),
				int(ing.get("have", 0)),
				int(ing.get("need", 1)),
				chest_tag,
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
	c1.set_meta("tut_id", "btn:craft_1")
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


func _five_phase_generates(a: String, b: String) -> bool:
	return (
		(a == "Wood" and b == "Fire")
		or (a == "Fire" and b == "Earth")
		or (a == "Earth" and b == "Metal")
		or (a == "Metal" and b == "Water")
		or (a == "Water" and b == "Wood")
	)


func _is_harmony_candidate(cand_elem: String, existing_elems: Array, mat_elem: String) -> bool:
	if cand_elem == "":
		return false
	for ex in existing_elems:
		var es := str(ex)
		if _five_phase_generates(cand_elem, es) or _five_phase_generates(es, cand_elem):
			return true
	if mat_elem != "":
		if cand_elem == mat_elem or _five_phase_generates(cand_elem, mat_elem) or _five_phase_generates(mat_elem, cand_elem):
			return true
	return false


func _render_upgrade_pane(parsed: Dictionary) -> void:
	var refine_cats := int(parsed.get("refine_catalysts", 0))
	var has_station := bool(parsed.get("has_forge_station", false))
	var upg: Array = parsed.get("upgradable", [])
	var hi_col: Color = ui_theme.role("ui_highlight")
	var dim_col: Color = ui_theme.role("ui_text_dim")
	var ok_col := Color(0.55, 0.92, 0.62)
	var warn_col := Color(0.95, 0.60, 0.45)
	var gold_col := Color(0.96, 0.80, 0.36)

	if upg.is_empty():
		var el: Label = ui_theme.make_label(11)
		el.text = "No weapons, armor, trinkets, or tools carried."
		el.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		detail_vbox.add_child(el)
		return

	var valid_sel := false
	for it in upg:
		if it is Dictionary and str(int(it.get("sid", 0))) == selected_id:
			valid_sel = true
			break
	if not valid_sel:
		var first_it: Variant = upg[0]
		if first_it is Dictionary:
			selected_id = str(int(first_it.get("sid", 0)))

	var sel_item: Dictionary = {}
	for it in upg:
		if it is Dictionary:
			var sid := str(int(it.get("sid", 0)))
			var ref_lv := int(it.get("refinement", 0))
			var enchs: Array = it.get("enchantments", [])
			var socks: Array = it.get("sockets", [])
			var has_sp := (it.get("spirit", null) is Dictionary)
			var tag_parts: Array[String] = []
			if ref_lv > 0:
				tag_parts.append("+%d" % ref_lv)
			if enchs.size() > 0:
				tag_parts.append("R%d/2" % enchs.size())
			if socks.size() > 0:
				tag_parts.append("S%d/2" % socks.size())
			if has_sp:
				tag_parts.append("✦")
			var tags := (" [" + " ".join(tag_parts) + "]") if tag_parts.size() > 0 else ""
			var slot_lbl := str(it.get("slot_name", "Bag"))
			var b: Button = ui_theme.make_button("[%s] %s%s" % [slot_lbl, str(it.get("display_name", "")), tags], 10, sid == selected_id, "jade")
			b.icon = ui_theme.get_sprite_icon(sim, str(it.get("sprite", it.get("def_id", ""))), str(it.get("sprite_tags", "")))
			b.add_theme_constant_override("icon_max_width", 22)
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

	if sel_item.is_empty():
		return

	var rsid := str(int(sel_item.get("sid", 0)))
	var ref_lv := int(sel_item.get("refinement", 0))
	var can_ref := bool(sel_item.get("can_refine", ref_lv < 9))
	var mat_name := str(sel_item.get("material_name", ""))
	var mat_elem := str(sel_item.get("material_element", ""))
	var harmony_txt := str(sel_item.get("elemental_harmony", ""))
	var dmg_str := str(sel_item.get("damage_str", ""))
	var arm_val := int(sel_item.get("armor", 0))
	var res_pct := int(sel_item.get("resonance_pct", 0))
	var pass_sum := str(sel_item.get("passive_summary", ""))

	# Item Overview Header
	var hdr := HBoxContainer.new()
	hdr.add_theme_constant_override("separation", 8)
	hdr.add_child(ui_theme.make_sprite_icon(sim, str(sel_item.get("sprite", sel_item.get("def_id", ""))), 40, str(sel_item.get("sprite_tags", ""))))
	var hbox_v := VBoxContainer.new()
	hbox_v.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hbox_v.add_theme_constant_override("separation", 2)
	var tl: Label = ui_theme.make_label(13)
	tl.text = str(sel_item.get("display_name", ""))
	tl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	tl.add_theme_color_override("font_color", hi_col)
	hbox_v.add_child(tl)
	var sub_bits: Array[String] = ["%s / %s" % [str(sel_item.get("grade_name", "Mortal")), str(sel_item.get("quality_name", "Common"))]]
	if mat_name != "":
		var ms := mat_name + ((" (" + mat_elem + ")") if mat_elem != "" else "")
		sub_bits.append(ms)
	if bool(sel_item.get("equipped", false)):
		sub_bits.append("Equipped: " + str(sel_item.get("slot_name", "")))
	var sub_l: Label = ui_theme.make_label(10)
	sub_l.text = " · ".join(sub_bits)
	sub_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	sub_l.add_theme_color_override("font_color", dim_col)
	hbox_v.add_child(sub_l)
	hdr.add_child(hbox_v)
	detail_vbox.add_child(hdr)

	var stat_bits: Array[String] = ["Realm Resonance: +%d%%" % res_pct]
	if dmg_str != "":
		stat_bits.append("ATK " + dmg_str)
	if arm_val > 0:
		stat_bits.append("DEF +%d" % arm_val)
	var sl: Label = ui_theme.make_label(10)
	sl.text = " · ".join(stat_bits)
	sl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	sl.add_theme_color_override("font_color", ok_col)
	detail_vbox.add_child(sl)
	if pass_sum != "":
		var pl: Label = ui_theme.make_label(10)
		pl.text = pass_sum
		pl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		pl.add_theme_color_override("font_color", dim_col)
		detail_vbox.add_child(pl)
	if harmony_txt != "":
		var hl: Label = ui_theme.make_label(10)
		hl.text = "★ " + harmony_txt
		hl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		hl.add_theme_color_override("font_color", gold_col)
		detail_vbox.add_child(hl)

	# Card 1: Spirit Refinement (+0..+9)
	var c1: PanelContainer = ui_theme.make_card("jade", 6, 6)
	var v1 := VBoxContainer.new()
	v1.add_theme_constant_override("separation", 4)
	c1.add_child(v1)
	var c1_hdr: Label = ui_theme.make_label(11)
	c1_hdr.text = "1. Spirit Refinement (+%d / +9)" % ref_lv
	c1_hdr.add_theme_color_override("font_color", hi_col)
	v1.add_child(c1_hdr)
	var c1_info: Label = ui_theme.make_label(10)
	c1_info.text = "Draws 1 unlocked Spirit Stone, Spirit-Iron Ore, or Mid Stone from bag, pouch, or nearby chests (%d ready)." % refine_cats
	c1_info.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	c1_info.add_theme_color_override("font_color", dim_col)
	v1.add_child(c1_info)
	var rbtn: Button = ui_theme.make_button(("Refine +%d -> +%d" % [ref_lv, ref_lv + 1]) if can_ref else "Maxed (+9)", 10, can_ref and refine_cats > 0, "jade")
	rbtn.disabled = (not can_ref) or refine_cats <= 0
	rbtn.pressed.connect(func() -> void: _do_craft("refine", rsid, 1, ""))
	v1.add_child(rbtn)
	detail_vbox.add_child(c1)

	# Card 2: Rune Inscriptions (N/2)
	var enchs: Array = sel_item.get("enchantments", [])
	var remove_fee_lbl := "Free" if has_station else "1 SS"
	var c2: PanelContainer = ui_theme.make_card("jade", 6, 6)
	var v2 := VBoxContainer.new()
	v2.add_theme_constant_override("separation", 4)
	c2.add_child(v2)
	var c2_hdr: Label = ui_theme.make_label(11)
	c2_hdr.text = "2. Rune Inscriptions (%d / 2) · Remove: %s" % [enchs.size(), remove_fee_lbl]
	c2_hdr.add_theme_color_override("font_color", hi_col)
	v2.add_child(c2_hdr)

	var existing_ids: Array = []
	var existing_elems: Array = []
	for en in enchs:
		if en is Dictionary:
			var eid := str(en.get("id", ""))
			var eelem := str(en.get("element", ""))
			var sidx := int(en.get("slot_idx", 0))
			existing_ids.append(eid)
			if eelem != "":
				existing_elems.append(eelem)
			var erow := HBoxContainer.new()
			erow.add_theme_constant_override("separation", 6)
			var elbl: Label = ui_theme.make_label(10)
			elbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			elbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			var etag := ("[" + eelem + "] ") if eelem != "" else ""
			elbl.text = "● %s%s (%s)" % [etag, str(en.get("name", "")), str(en.get("summary", ""))]
			elbl.add_theme_color_override("font_color", ok_col)
			erow.add_child(elbl)
			var erase_btn: Button = ui_theme.make_button("Erase (%s)" % remove_fee_lbl, 9, false, "jade")
			erase_btn.pressed.connect(func() -> void: _do_craft("erase_inscription", rsid, sidx, ""))
			erow.add_child(erase_btn)
			v2.add_child(erow)

	if enchs.size() < 2:
		var cat_list: Array = parsed.get("enchantments_catalog", [])
		var ready_cands: Array[Dictionary] = []
		var other_cands: Array[Dictionary] = []
		for ec in cat_list:
			if ec is Dictionary:
				var ec_id := str(ec.get("id", ""))
				if ec_id in existing_ids:
					continue
				if bool(ec.get("ready", false)):
					ready_cands.append(ec)
				else:
					other_cands.append(ec)
		var ordered_cands: Array[Dictionary] = []
		ordered_cands.append_array(ready_cands)
		ordered_cands.append_array(other_cands)
		for ec in ordered_cands:
			var ec_id := str(ec.get("id", ""))
			var ec_elem := str(ec.get("element", ""))
			var ec_ready := bool(ec.get("ready", false))
			var ec_have := int(ec.get("have", 0))
			var ec_harm := _is_harmony_candidate(ec_elem, existing_elems, mat_elem)
			var crow := HBoxContainer.new()
			crow.add_theme_constant_override("separation", 5)
			crow.add_child(ui_theme.make_sprite_icon(sim, str(ec.get("catalyst_sprite", "")), 20))
			var clbl: Label = ui_theme.make_label(9)
			clbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			clbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			var harm_tag := "[★ Harmony] " if ec_harm else ""
			var elem_tag := ("[" + ec_elem + "] ") if ec_elem != "" else ""
			clbl.text = "%s%s%s\n%s · %s (%d/1)" % [
				harm_tag,
				elem_tag,
				str(ec.get("name", "")),
				str(ec.get("summary", "")),
				str(ec.get("catalyst_name", "")),
				ec_have,
			]
			clbl.add_theme_color_override("font_color", gold_col if (ec_harm and ec_ready) else (ok_col if ec_ready else dim_col))
			crow.add_child(clbl)
			var ibtn: Button = ui_theme.make_button("Inscribe", 9, ec_ready, "jade")
			ibtn.disabled = not ec_ready
			ibtn.pressed.connect(func() -> void: _do_craft("inscribe", rsid, 0, ec_id))
			crow.add_child(ibtn)
			v2.add_child(crow)
	detail_vbox.add_child(c2)

	# Card 3: Spirit Sockets (N/2)
	var socks: Array = sel_item.get("sockets", [])
	var c3: PanelContainer = ui_theme.make_card("jade", 6, 6)
	var v3 := VBoxContainer.new()
	v3.add_theme_constant_override("separation", 4)
	c3.add_child(v3)
	var c3_hdr: Label = ui_theme.make_label(11)
	c3_hdr.text = "3. Spirit Sockets (%d / 2) · Remove: %s" % [socks.size(), remove_fee_lbl]
	c3_hdr.add_theme_color_override("font_color", hi_col)
	v3.add_child(c3_hdr)

	for sk in socks:
		if sk is Dictionary:
			var s_idx := int(sk.get("slot_idx", 0))
			var srow := HBoxContainer.new()
			srow.add_theme_constant_override("separation", 5)
			srow.add_child(ui_theme.make_sprite_icon(sim, str(sk.get("sprite", "")), 20))
			var slbl: Label = ui_theme.make_label(10)
			slbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			slbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			slbl.text = "%s (%s)" % [str(sk.get("name", "")), str(sk.get("summary", ""))]
			slbl.add_theme_color_override("font_color", ok_col)
			srow.add_child(slbl)
			var ubtn: Button = ui_theme.make_button("Unsocket (%s)" % remove_fee_lbl, 9, false, "jade")
			ubtn.pressed.connect(func() -> void: _do_craft("unsocket_gem", rsid, s_idx, ""))
			srow.add_child(ubtn)
			v3.add_child(srow)

	if socks.size() < 2:
		var gems: Array = parsed.get("socket_gems_catalog", [])
		if gems.is_empty():
			var gl_empty: Label = ui_theme.make_label(10)
			gl_empty.text = "No Spirit Stones or Beast Cores in bag, pouch, or nearby chests."
			gl_empty.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			gl_empty.add_theme_color_override("font_color", dim_col)
			v3.add_child(gl_empty)
		else:
			for gm in gems:
				if gm is Dictionary:
					var gid := str(gm.get("item_id", ""))
					var ghave := int(gm.get("have", 0))
					var grow := HBoxContainer.new()
					grow.add_theme_constant_override("separation", 5)
					grow.add_child(ui_theme.make_sprite_icon(sim, str(gm.get("sprite", gid)), 20))
					var glbl: Label = ui_theme.make_label(9)
					glbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
					glbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
					glbl.text = "%s (×%d) · %s" % [str(gm.get("name", "")), ghave, str(gm.get("summary", ""))]
					grow.add_child(glbl)
					var sbtn: Button = ui_theme.make_button("Socket", 9, true, "jade")
					sbtn.pressed.connect(func() -> void: _do_craft("socket_gem", rsid, 0, gid))
					grow.add_child(sbtn)
					v3.add_child(grow)
	detail_vbox.add_child(c3)

	# Card 4: Blood-Binding & Artifact Spirit
	var c4: PanelContainer = ui_theme.make_card("jade", 6, 6)
	var v4 := VBoxContainer.new()
	v4.add_theme_constant_override("separation", 4)
	c4.add_child(v4)
	var c4_hdr: Label = ui_theme.make_label(11)
	c4_hdr.text = "4. Blood-Binding & Artifact Spirit"
	c4_hdr.add_theme_color_override("font_color", hi_col)
	v4.add_child(c4_hdr)

	var sp_data: Variant = sel_item.get("spirit", null)
	var bound_me := bool(sel_item.get("bound_to_player", false))
	var bound_other := bool(sel_item.get("bound_to_other", false))
	var can_awake := bool(sel_item.get("can_awaken_spirit", false))

	if sp_data is Dictionary:
		var sp: Dictionary = sp_data
		var sp_name := str(sp.get("name", "Artifact Spirit"))
		var sp_tier := str(sp.get("tier_label", "Awakened"))
		var sp_op := int(sp.get("opinion", 0))
		var sp_next: Variant = sp.get("next_opinion", null)
		var sp_cd := int(sp.get("cooldown_left", 0))
		var sp_mult := int(sp.get("res_mult_pct", 100))
		var sp_flat := int(sp.get("flat_bonus", 0))
		var sp_crit := int(sp.get("crit_chance", 0))
		var sp_qi := int(sp.get("qi_on_hit", 0))
		var next_txt := (" (next tier at %d)" % int(sp_next)) if sp_next != null else " (Max Bond)"
		var sp_l1: Label = ui_theme.make_label(10)
		sp_l1.text = "✦ %s · [%s] · Opinion %d/100%s" % [sp_name, sp_tier, sp_op, next_txt]
		sp_l1.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		sp_l1.add_theme_color_override("font_color", gold_col)
		v4.add_child(sp_l1)
		var bonus_bits: Array[String] = ["%d%% Res Mult" % sp_mult]
		if sp_flat > 0:
			bonus_bits.append("+%d ATK/DEF" % sp_flat)
		if sp_crit > 0:
			bonus_bits.append("+%d%% Crit" % sp_crit)
		if sp_qi > 0:
			bonus_bits.append("+%d Qi/hit" % sp_qi)
		var sp_l2: Label = ui_theme.make_label(10)
		sp_l2.text = "Bonuses: " + ", ".join(bonus_bits)
		sp_l2.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		sp_l2.add_theme_color_override("font_color", ok_col)
		v4.add_child(sp_l2)
		var cbtn: Button = ui_theme.make_button(("Resting (%dt)" % sp_cd) if sp_cd > 0 else "Commune with Spirit", 10, sp_cd <= 0, "jade")
		cbtn.disabled = sp_cd > 0
		cbtn.pressed.connect(func() -> void: _do_craft("commune_spirit", rsid, 0, ""))
		v4.add_child(cbtn)
	elif bound_me:
		var bl: Label = ui_theme.make_label(10)
		bl.text = "Blood-Bound (+15% Resonance, never drops on sever)."
		bl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		bl.add_theme_color_override("font_color", ok_col)
		v4.add_child(bl)
		if can_awake:
			var abtn: Button = ui_theme.make_button("Awaken Artifact Spirit (-4 HP)", 10, true, "jade")
			abtn.pressed.connect(func() -> void: _do_craft("blood_bind", rsid, 0, ""))
			v4.add_child(abtn)
		else:
			var hl2: Label = ui_theme.make_label(10)
			hl2.text = "Refine to +4+ (or use Spirit-grade+) to awaken an Artifact Spirit."
			hl2.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			hl2.add_theme_color_override("font_color", dim_col)
			v4.add_child(hl2)
	else:
		var bl2: Label = ui_theme.make_label(10)
		if bound_other:
			bl2.text = "Bound to another owner (-50% power). Blood-bind to claim it (+15% Resonance)."
			bl2.add_theme_color_override("font_color", warn_col)
		else:
			bl2.text = "Grants +15% Resonance and never drops on sever. Awakens an Artifact Spirit on Spirit-grade+ or +4+ gear."
			bl2.add_theme_color_override("font_color", dim_col)
		bl2.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		v4.add_child(bl2)
		var bbtn: Button = ui_theme.make_button("Blood-Bind (-4 HP)", 10, true, "jade")
		bbtn.pressed.connect(func() -> void: _do_craft("blood_bind", rsid, 0, ""))
		v4.add_child(bbtn)

	detail_vbox.add_child(c4)
	ui_theme.configure_touch_scroll(recipe_scroll)
	ui_theme.configure_touch_scroll(detail_scroll)
