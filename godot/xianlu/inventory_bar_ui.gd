extends Control
class_name InventoryBarUI
## Non-blocking Keep-Open Inventory Drawer (`v0.5.12`).
## Stays docked cleanly on the right edge (Slim/Wide toggle + draggable header) so movement
## (WASD / Virtual D-Pad / map taps) keeps working freely while browsing, locking, sorting,
## storing into Spatial Rings/sub-containers, or pinning items to Quickbar Q1..Q4.

signal action_performed(res: Dictionary)
signal open_item_context_requested()
signal closed()

var ui_theme
var sim: XianluSim
var panel: PanelContainer
var title_lbl: Label
var weight_lbl: Label
var container_lbl: Label
var qbar_row: HBoxContainer
var tab_row: HBoxContainer
var list_scroll: ScrollContainer
var list_vbox: VBoxContainer
var wide_mode := false
var active_tab := "all"
var active_sort := "category"
var selected_sid := 0
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1, -1)
var _last_json_data: Dictionary = {}
var _tab_buttons: Dictionary = {}
var sort_btn: Button
var wide_btn: Button
var _q_buttons: Array[Button] = []
var _q_clear_buttons: Array[Button] = []


func setup(p_theme, p_sim: XianluSim) -> void:
	ui_theme = p_theme
	sim = p_sim
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)
	z_index = 26
	visible = false
	_build_ui()


func _build_ui() -> void:
	panel = ui_theme.make_panel(8, true)
	panel.mouse_filter = Control.MOUSE_FILTER_STOP
	panel.clip_contents = true
	add_child(panel)

	var root := VBoxContainer.new()
	root.add_theme_constant_override("separation", 5)
	panel.add_child(root)

	# Draggable Header
	var hdr := HBoxContainer.new()
	hdr.add_theme_constant_override("separation", 4)
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.gui_input.connect(_on_hdr_input)
	root.add_child(hdr)

	title_lbl = ui_theme.make_label(13)
	title_lbl.text = ui_theme.with_drag_grip("Inventory")
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	hdr.add_child(title_lbl)

	var autobag_btn: Button = ui_theme.make_button("Auto-Bag", 10, false, "lacquer")
	autobag_btn.tooltip_text = "Auto-sort herbs, pills, beast cores & swords into owned specialty bags/rings"
	autobag_btn.pressed.connect(func() -> void: _do_action("auto_bag", 0, ""))
	hdr.add_child(autobag_btn)

	wide_btn = ui_theme.make_button("Wide", 10, false, "lacquer")
	wide_btn.pressed.connect(func() -> void:
		wide_mode = !wide_mode
		wide_btn.text = "Slim" if wide_mode else "Wide"
		apply_layout()
	)
	hdr.add_child(wide_btn)

	var close_btn: Button = ui_theme.make_button("✕", 11, false, "lacquer")
	close_btn.pressed.connect(func() -> void:
		visible = false
		closed.emit()
	)
	hdr.add_child(close_btn)

	# Weight / Spatial Ring Bonus bar
	var meta_row := HBoxContainer.new()
	meta_row.add_theme_constant_override("separation", 6)
	root.add_child(meta_row)

	weight_lbl = ui_theme.make_label(11)
	weight_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	weight_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	meta_row.add_child(weight_lbl)

	sort_btn = ui_theme.make_button("Sort: Cat", 10, false, "lacquer")
	sort_btn.pressed.connect(func() -> void:
		match active_sort:
			"category": active_sort = "quality"
			"quality": active_sort = "weight"
			"weight": active_sort = "name"
			_: active_sort = "category"
		sort_btn.text = "Sort: " + active_sort.left(4).capitalize()
		refresh()
	)
	meta_row.add_child(sort_btn)

	container_lbl = ui_theme.make_label(10)
	container_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	container_lbl.visible = false
	root.add_child(container_lbl)

	# Pinned Quickbar preview Q1..Q4
	qbar_row = HBoxContainer.new()
	qbar_row.add_theme_constant_override("separation", 3)
	root.add_child(qbar_row)
	_q_buttons.clear()
	_q_clear_buttons.clear()
	for i in range(4):
		var slot_box := HBoxContainer.new()
		slot_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		slot_box.add_theme_constant_override("separation", 1)
		var qb: Button = ui_theme.make_button("Q%d: -" % (i + 1), 9, false, "lacquer")
		qb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		qb.clip_text = true
		var idx := i
		qb.pressed.connect(func() -> void: _do_action("use_quickbar", 0, str(idx)))
		qb.gui_input.connect(func(ev: InputEvent) -> void:
			if ev is InputEventMouseButton and ev.pressed and ev.button_index == MOUSE_BUTTON_RIGHT:
				_do_action("unpin_quickbar", 0, str(idx))
				qb.accept_event()
		)
		var xb: Button = ui_theme.make_button("✕", 9, false, "lacquer")
		xb.custom_minimum_size = Vector2(18, 0)
		xb.tooltip_text = "Remove item from Q%d" % (i + 1)
		xb.visible = false
		xb.pressed.connect(func() -> void: _do_action("unpin_quickbar", 0, str(idx)))
		slot_box.add_child(qb)
		slot_box.add_child(xb)
		qbar_row.add_child(slot_box)
		_q_buttons.append(qb)
		_q_clear_buttons.append(xb)

	# Category filter tabs
	tab_row = HBoxContainer.new()
	tab_row.add_theme_constant_override("separation", 3)
	root.add_child(tab_row)
	var tabs := [["all", "All"], ["gear", "Gear"], ["pills", "Pills"], ["mats", "Mats"], ["bags", "Bags"]]
	for t in tabs:
		var tid: String = t[0]
		var tlabel: String = t[1]
		var tb: Button = ui_theme.make_button(tlabel, 10, tid == active_tab, "lacquer")
		tb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		tb.pressed.connect(func() -> void:
			active_tab = tid
			_update_tab_styles()
			refresh()
		)
		tab_row.add_child(tb)
		_tab_buttons[tid] = tb

	# Scrollable list of equipped + stacked carried items
	list_scroll = ScrollContainer.new()
	list_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	list_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	list_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(list_scroll)
	root.add_child(list_scroll)

	list_vbox = VBoxContainer.new()
	list_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	list_vbox.add_theme_constant_override("separation", 3)
	list_scroll.add_child(list_vbox)

	apply_layout()


func _update_tab_styles() -> void:
	for tid in _tab_buttons.keys():
		var b: Button = _tab_buttons[tid]
		ui_theme.restyle_button(
			b,
			ui_theme.role("ui_background"),
			ui_theme.role("ui_panel"),
			ui_theme.role("ui_highlight"),
			ui_theme.role("ui_text"),
			ui_theme.role("ui_text_dim"),
			tid == active_tab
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


func apply_layout() -> void:
	var vp := get_viewport_rect().size
	if vp.x <= 10.0 or vp.y <= 10.0:
		return
	var compact := vp.y < 520.0 or vp.x < 920.0
	var target_w := 372.0 if wide_mode else 284.0
	if compact:
		target_w = minf(vp.x * 0.48 if wide_mode else vp.x * 0.39, target_w)
	target_w = clampf(target_w, 232.0, vp.x - 16.0)
	var top_pad := 104.0 if compact else 156.0
	var bot_pad := 58.0 if compact else 118.0
	var target_h := clampf(vp.y - top_pad - bot_pad, 180.0, 560.0)
	panel.custom_minimum_size = Vector2(target_w, target_h)
	panel.size = Vector2(target_w, target_h)
	if _custom_pos.x >= 0.0:
		panel.position = Vector2(
			clampf(_custom_pos.x, 4.0, vp.x - target_w - 4.0),
			clampf(_custom_pos.y, 4.0, vp.y - target_h - 4.0)
		)
	else:
		panel.position = Vector2(vp.x - target_w - 8.0, top_pad)


func _do_action(act: String, sid: int, arg: String) -> void:
	if sim == null:
		return
	var raw: String = sim.inventory_studio_action(act, sid, arg)
	var parsed = JSON.parse_string(raw)
	if parsed is Dictionary:
		action_performed.emit(parsed)
		if act == "open_item_menu" and parsed.get("ok", false):
			open_item_context_requested.emit()
	refresh()


var _last_raw_key := ""


func refresh() -> void:
	if sim == null or !visible:
		return
	var bg_col: Color = ui_theme.role("ui_background")
	var raw: String = sim.inventory_studio_json(active_tab, active_sort)
	var key := "%s|%d|%s|%s|%d|%d|%s" % [raw, selected_sid, active_tab, active_sort, int(wide_mode), int(ui_theme.font_scale_idx), str(bg_col)]
	if key == _last_raw_key:
		return
	var parsed = JSON.parse_string(raw)
	if !(parsed is Dictionary) or !parsed.get("ok", false):
		return
	_last_raw_key = key
	_last_json_data = parsed
	var hi_col: Color = ui_theme.role("ui_highlight")
	ui_theme.set_panel_bg(panel, Color(bg_col.r, bg_col.g, bg_col.b, 0.96), hi_col)
	if title_lbl != null:
		title_lbl.add_theme_color_override("font_color", hi_col)
	_update_tab_styles()
	var w := float(parsed.get("weight", 0.0))
	var cap := float(parsed.get("capacity", 0.0))
	var ring_b := float(parsed.get("spatial_ring_bonus", 0.0))
	var pouch := str(parsed.get("pouch", "0c"))
	var armor := int(parsed.get("armor", 0))
	var ring_txt := (" (+%.0f Ring)" % ring_b) if ring_b > 0.0 else ""
	weight_lbl.text = "%.1f/%.1f wt%s · ARM %d · %s" % [w, cap, ring_txt, armor, pouch]
	weight_lbl.add_theme_color_override("font_color", ui_theme.role("ui_highlight") if w > cap * 0.9 else ui_theme.role("ui_text"))

	var containers: Array = parsed.get("containers", [])
	if containers.size() > 0:
		var cparts: Array[String] = []
		for c in containers:
			if c is Dictionary:
				cparts.append("%s (%d, -%.1f wt)" % [str(c.get("name", "Bag")), int(c.get("item_count", 0)), float(c.get("saved_weight", 0.0))])
		container_lbl.text = "Containers: " + " | ".join(cparts)
		container_lbl.visible = true
		container_lbl.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
	else:
		container_lbl.visible = false

	var qb: Array = parsed.get("quickbar", [])
	for i in range(mini(4, _q_buttons.size())):
		var entry: Dictionary = qb[i] if i < qb.size() and qb[i] is Dictionary else {}
		var nm := str(entry.get("name", ""))
		var cnt := int(entry.get("count", 0))
		if nm.is_empty():
			_q_buttons[i].text = "Q%d: -" % (i + 1)
			_q_buttons[i].icon = null
			_q_buttons[i].tooltip_text = "Pin an item here for Alt+%d quick-use" % (i + 1)
			if i < _q_clear_buttons.size():
				_q_clear_buttons[i].visible = false
		else:
			_q_buttons[i].text = "Q%d: %s ×%d" % [i + 1, nm.left(7), cnt]
			_q_buttons[i].icon = ui_theme.get_sprite_icon(sim, str(entry.get("sprite", "")), str(entry.get("sprite_tags", "")))
			_q_buttons[i].add_theme_constant_override("icon_max_width", 18)
			_q_buttons[i].tooltip_text = "%s (×%d) - Click / Alt+%d: Use · Right-Click / ✕: Remove" % [nm, cnt, i + 1]
			if i < _q_clear_buttons.size():
				_q_clear_buttons[i].visible = true

	var prev_scroll := list_scroll.scroll_vertical
	for ch in list_vbox.get_children():
		list_vbox.remove_child(ch)
		ch.queue_free()

	var equipped: Array = parsed.get("equipped", [])
	if active_tab == "all" or active_tab == "gear":
		if equipped.size() > 0:
			var eh: Label = ui_theme.make_label(10)
			eh.text = "EQUIPPED (%d)" % equipped.size()
			eh.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
			list_vbox.add_child(eh)
			for eq in equipped:
				if eq is Dictionary:
					_add_equipped_row(eq)
		var asets: Array = parsed.get("active_sets", [])
		if asets.size() > 0:
			var scard: PanelContainer = ui_theme.make_card("lacquer", 6, 4)
			scard.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			var svb := VBoxContainer.new()
			svb.add_theme_constant_override("separation", 1)
			scard.add_child(svb)
			for aset in asets:
				if aset is Dictionary:
					var sl: Label = ui_theme.make_label(9)
					sl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
					var blist: Array = aset.get("bonuses", [])
					var bstrs: Array[String] = []
					for bt in blist:
						bstrs.append(str(bt))
					sl.text = "Set: %s (%d/4) · %s" % [str(aset.get("name", "")), int(aset.get("count", 0)), " | ".join(bstrs)]
					sl.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
					svb.add_child(sl)
			list_vbox.add_child(scard)

	var items: Array = parsed.get("items", [])
	var ih: Label = ui_theme.make_label(10)
	ih.text = "CARRIED (%d stacks / %d total)" % [items.size(), int(parsed.get("total_entities", 0))]
	ih.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	list_vbox.add_child(ih)

	if items.is_empty():
		var empty_l: Label = ui_theme.make_label(11)
		empty_l.text = "(No items in this category.)"
		empty_l.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
		list_vbox.add_child(empty_l)
	else:
		for it in items:
			if it is Dictionary:
				_add_item_row(it)
	ui_theme.configure_touch_scroll(list_scroll)
	list_scroll.set_deferred("scroll_vertical", prev_scroll)


func _add_item_inspect_card(data: Dictionary, is_equipped: bool) -> void:
	var card: PanelContainer = ui_theme.make_card("lacquer", 6, 4)
	card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var bg_c: Color = ui_theme.role("ui_panel")
	ui_theme.set_panel_bg(card, Color(bg_c.r * 0.85, bg_c.g * 0.85, bg_c.b * 0.9, 0.94), ui_theme.role("ui_highlight").darkened(0.35))
	var vb := VBoxContainer.new()
	vb.add_theme_constant_override("separation", 2)
	card.add_child(vb)

	var top_hbox := HBoxContainer.new()
	top_hbox.add_theme_constant_override("separation", 8)
	var sp_key := str(data.get("sprite", ""))
	if sp_key == "":
		sp_key = str(data.get("def_id", ""))
	var preview_icon: TextureRect = ui_theme.make_sprite_icon(sim, sp_key, 40, str(data.get("sprite_tags", "")))
	top_hbox.add_child(preview_icon)
	var title_box := VBoxContainer.new()
	title_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_box.add_theme_constant_override("separation", 1)
	var ilbl: Label = ui_theme.make_label(10)
	ilbl.text = str(data.get("display_name", "Item"))
	ilbl.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	title_box.add_child(ilbl)
	top_hbox.add_child(title_box)
	vb.add_child(top_hbox)

	var stats: Array[String] = []
	var gr := str(data.get("grade", ""))
	if !gr.is_empty():
		stats.append(gr)
	var ql := str(data.get("quality", ""))
	if !ql.is_empty():
		stats.append(ql.capitalize())
	var slot := str(data.get("part_name", "")) if is_equipped else str(data.get("equip_slot", ""))
	if !slot.is_empty():
		stats.append("Slot: " + slot.capitalize())
	var dmg := str(data.get("damage", ""))
	if !dmg.is_empty():
		stats.append("DMG " + dmg)
	var arm := int(data.get("armor", 0))
	if arm > 0:
		stats.append("ARM " + str(arm))
	var tdmg := str(data.get("thrown_damage", ""))
	if !tdmg.is_empty():
		stats.append("Throw " + tdmg)
	var dur := str(data.get("durability", ""))
	if !dur.is_empty():
		stats.append("Dur " + dur)
	var chg := int(data.get("charges", -1))
	if chg >= 0:
		stats.append("Charges " + str(chg))
	var mat := str(data.get("material", ""))
	if !mat.is_empty():
		stats.append(mat.capitalize())
	var val := int(data.get("value", 0))
	if val > 0:
		stats.append("%dc" % val)
	if bool(data.get("broken", false)):
		stats.append("[BROKEN]")
	if bool(data.get("cracked", false)):
		stats.append("[CRACKED -50%]")
	if bool(data.get("bound", false)):
		stats.append("[BOUND]")
	if bool(data.get("spirit", false)):
		stats.append("[SPIRIT]")
	if bool(data.get("unique_relic", false)):
		stats.append("[UNIQUE]")
	var res_pct := int(data.get("resonance_pct", 0))
	if res_pct > 0:
		stats.append("Res +%d%%" % res_pct)
	if bool(data.get("unappraised", false)):
		stats.append("[UNAPPRAISED]")

	if !stats.is_empty():
		var sl: Label = ui_theme.make_label(9)
		sl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		sl.text = " · ".join(stats)
		sl.add_theme_color_override("font_color", ui_theme.role("ui_text"))
		vb.add_child(sl)

	var extra_parts: Array[String] = []
	var encs: Array = data.get("enchantments", [])
	if !encs.is_empty():
		var en_strs: Array[String] = []
		for e in encs:
			en_strs.append(str(e))
		extra_parts.append("Inscriptions: " + ", ".join(en_strs))
	var socks: Array = data.get("sockets", [])
	if !socks.is_empty():
		var sk_strs: Array[String] = []
		for s in socks:
			sk_strs.append(str(s))
		extra_parts.append("Sockets: " + ", ".join(sk_strs))
	if !extra_parts.is_empty():
		var el: Label = ui_theme.make_label(9)
		el.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		el.text = " | ".join(extra_parts)
		el.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
		vb.add_child(el)

	var gmods := str(data.get("gear_mods", ""))
	if !gmods.is_empty():
		var ml: Label = ui_theme.make_label(9)
		ml.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		ml.text = "Traits: " + gmods
		ml.add_theme_color_override("font_color", ui_theme.role("ui_text"))
		vb.add_child(ml)

	var sname := str(data.get("set_name", ""))
	if !sname.is_empty():
		var scnt := int(data.get("set_count", 0))
		var sblist: Array = data.get("set_bonuses", [])
		var sbstrs: Array[String] = []
		for sb in sblist:
			sbstrs.append(str(sb))
		var stl: Label = ui_theme.make_label(9)
		stl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		stl.text = "Set: %s (%d/4) - %s" % [sname, scnt, " · ".join(sbstrs)]
		stl.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
		vb.add_child(stl)

	var desc := str(data.get("description", ""))
	if !desc.is_empty():
		var dl: Label = ui_theme.make_label(9)
		dl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		dl.text = desc
		dl.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
		vb.add_child(dl)

	list_vbox.add_child(card)


func _add_equipped_row(eq: Dictionary) -> void:
	var sid := int(eq.get("sid", 0))
	var locked := bool(eq.get("locked", false))
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 3)
	var tag := "🔒 " if locked else ""
	var b: Button = ui_theme.make_button("%s%s: %s" % [tag, str(eq.get("part_name", "")), str(eq.get("display_name", ""))], 10, sid == selected_sid, "lacquer")
	b.icon = ui_theme.get_sprite_icon(sim, str(eq.get("sprite", eq.get("def_id", ""))), str(eq.get("sprite_tags", "")))
	b.add_theme_constant_override("icon_max_width", 22)
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	b.clip_text = true
	b.pressed.connect(func() -> void:
		selected_sid = 0 if selected_sid == sid else sid
		refresh()
	)
	row.add_child(b)
	list_vbox.add_child(row)

	if selected_sid == sid:
		_add_item_inspect_card(eq, true)
		var acts := HBoxContainer.new()
		acts.add_theme_constant_override("separation", 3)
		var ubtn: Button = ui_theme.make_button("Unequip", 9, true, "lacquer")
		ubtn.pressed.connect(func() -> void: _do_action("unequip", sid, ""))
		acts.add_child(ubtn)
		var lbtn: Button = ui_theme.make_button("Unlock" if locked else "Lock", 9, false, "lacquer")
		lbtn.pressed.connect(func() -> void: _do_action("toggle_lock", sid, ""))
		acts.add_child(lbtn)
		var mbtn: Button = ui_theme.make_button("More ▸", 9, false, "lacquer")
		mbtn.pressed.connect(func() -> void: _do_action("open_item_menu", sid, ""))
		acts.add_child(mbtn)
		list_vbox.add_child(acts)


func _add_item_row(it: Dictionary) -> void:
	var sid := int(it.get("rep_sid", 0))
	var cnt := int(it.get("count", 1))
	var locked := bool(it.get("locked", false))
	var unapp := bool(it.get("unappraised", false))
	var stolen := bool(it.get("stolen", false))
	var is_fake := bool(it.get("counterfeit", false))
	var is_fake_exp := bool(it.get("counterfeit_exposed", false))
	var cname := str(it.get("container_name", ""))
	var wt := float(it.get("total_weight", 0.0))
	var pin := int(it.get("pinned_slot", -1))

	var prefixes := ""
	if locked:
		prefixes += "🔒"
	if stolen:
		prefixes += "[STOLEN]"
	if is_fake_exp:
		prefixes += "[FAKE]"
	elif is_fake:
		prefixes += "[FORGED]"
	if unapp:
		prefixes += "?"
	if pin >= 0:
		prefixes += "[Q%d]" % (pin + 1)
	if !prefixes.is_empty():
		prefixes += " "

	var count_s := (" ×%d" % cnt) if cnt > 1 else ""
	var bag_s := (" [%s]" % cname.left(6)) if !cname.is_empty() else ""
	var delta_s := ""
	var gd = it.get("gear_delta", null)
	if gd is Dictionary:
		var da := int(gd.get("atk", 0))
		var dd := int(gd.get("def", 0))
		if da != 0 or dd != 0:
			delta_s = " [%+dA/%+dD]" % [da, dd]

	var label_txt := "%s%s%s%s%s (%.1f)" % [prefixes, str(it.get("display_name", "Item")), count_s, bag_s, delta_s, wt]
	var b: Button = ui_theme.make_button(label_txt, 10, sid == selected_sid, "lacquer")
	b.icon = ui_theme.get_sprite_icon(sim, str(it.get("sprite", it.get("def_id", ""))), str(it.get("sprite_tags", "")))
	b.add_theme_constant_override("icon_max_width", 22)
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	b.clip_text = true
	b.tooltip_text = label_txt
	b.pressed.connect(func() -> void:
		selected_sid = 0 if selected_sid == sid else sid
		refresh()
	)
	list_vbox.add_child(b)

	if selected_sid == sid:
		_add_item_inspect_card(it, false)
		var acts := HFlowContainer.new()
		acts.add_theme_constant_override("h_separation", 3)
		acts.add_theme_constant_override("v_separation", 2)

		var can_use := bool(it.get("can_use", false))
		var can_eq := bool(it.get("can_equip", false))
		if can_use:
			var ubtn: Button = ui_theme.make_button(str(it.get("use_verb", "Use")).capitalize(), 9, true, "lacquer")
			ubtn.pressed.connect(func() -> void: _do_action("use_or_equip", sid, ""))
			acts.add_child(ubtn)
		if can_eq:
			var ebtn: Button = ui_theme.make_button("Equip", 9, !can_use, "lacquer")
			ebtn.pressed.connect(func() -> void: _do_action("equip", sid, ""))
			acts.add_child(ebtn)
		if can_use or can_eq:
			var pin_btn: Button = ui_theme.make_button("Unpin" if pin >= 0 else "Pin Q", 9, false, "lacquer")
			pin_btn.pressed.connect(func() -> void:
				if pin >= 0:
					_do_action("unpin_quickbar", sid, str(pin))
				else:
					_do_action("pin_quickbar", sid, "auto")
			)
			acts.add_child(pin_btn)

		var lbtn: Button = ui_theme.make_button("Unlock" if locked else "Lock", 9, false, "lacquer")
		lbtn.pressed.connect(func() -> void: _do_action("toggle_lock", sid, ""))
		acts.add_child(lbtn)

		if !bool(it.get("is_container", false)):
			var bag_btn: Button = ui_theme.make_button("Unbag" if !cname.is_empty() else "Bag", 9, false, "lacquer")
			bag_btn.pressed.connect(func() -> void: _do_action("toggle_container", sid, ""))
			acts.add_child(bag_btn)

		if unapp:
			var abtn: Button = ui_theme.make_button("Appraise", 9, true, "lacquer")
			abtn.pressed.connect(func() -> void: _do_action("appraise", sid, ""))
			acts.add_child(abtn)

		if bool(_last_json_data.get("has_rubbing", false)) and str(it.get("def_id", "")) != "stone_stele_rubbing" and not is_fake:
			var fbtn: Button = ui_theme.make_button("Forge Fake", 9, false, "lacquer")
			fbtn.pressed.connect(func() -> void: _do_action("forge_counterfeit", sid, ""))
			acts.add_child(fbtn)

		var mbtn: Button = ui_theme.make_button("More ▸", 9, false, "lacquer")
		mbtn.pressed.connect(func() -> void: _do_action("open_item_menu", sid, ""))
		acts.add_child(mbtn)

		if !locked:
			var d1: Button = ui_theme.make_button("Drop 1", 9, false, "lacquer")
			d1.pressed.connect(func() -> void: _do_action("drop_one", sid, ""))
			acts.add_child(d1)
			if cnt > 1:
				var da_btn: Button = ui_theme.make_button("Drop ×%d" % cnt, 9, false, "lacquer")
				da_btn.pressed.connect(func() -> void: _do_action("drop_stack", sid, ""))
				acts.add_child(da_btn)
		list_vbox.add_child(acts)
