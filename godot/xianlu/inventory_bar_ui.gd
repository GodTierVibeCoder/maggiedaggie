extends Control
class_name InventoryBarUI
## Non-blocking Keep-Open Inventory & Unified Storage Drawer (`v0.5.30`).
## Handles main pack browsing, Storage Rings & Specialty Pouches, and World Chests/Cabinets
## inside a single responsive Split-Pane transfer UI on Desktop and Mobile.

signal action_performed(res: Dictionary)
signal open_item_context_requested()
signal closed()

var ui_theme
var sim: XianluSim
var panel: PanelContainer
var title_lbl: Label
var weight_lbl: Label
var storage_strip_row: HFlowContainer
var qbar_row: HBoxContainer
var mobile_switch_row: HBoxContainer
var mobile_left_btn: Button
var mobile_right_btn: Button
var body_hbox: HBoxContainer
var left_col: VBoxContainer
var split_source_row: HFlowContainer
var filter_banner: PanelContainer
var filter_banner_lbl: Label
var filter_split_btn: Button
var tab_row: HBoxContainer
var list_scroll: ScrollContainer
var list_vbox: VBoxContainer
var split_sep: VSeparator
var right_col: VBoxContainer
var right_hdr_icon: TextureRect
var right_hdr_title: Label
var right_hdr_sub: Label
var right_warn_lbl: Label
var right_actions_row: HFlowContainer
var right_coin_box: VBoxContainer
var right_coin_lbl: Label
var right_coin_btns: HFlowContainer
var right_scroll: ScrollContainer
var right_vbox: VBoxContainer

var wide_mode := false
var active_tab := "all"
var active_sort := "category"
var selected_sid := 0
var selected_right_sid := 0
var storage_filter_sid := -1
var split_mode := false
var split_target_ring_sid := 0
var split_left_source_sid := 0
var mobile_pane := "left"

var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1, -1)
var sfx_node: Node = null


func _play_ui_sfx(cue: String) -> void:
	if sfx_node != null and sfx_node.has_method("play_cue"):
		sfx_node.play_cue(cue)
var _last_json_data: Dictionary = {}
var _tab_buttons: Dictionary = {}
var sort_btn: Button
var wide_btn: Button
var split_btn: Button
var _q_buttons: Array[Button] = []
var _q_clear_buttons: Array[Button] = []
var _autoloot_row: HFlowContainer
var _autoloot_open := false
var _autoloot_toggle_btn: Button
var _al_skip_btn: Button
var _al_curio_btn: Button
var _al_autobag_btn: Button
var _al_val_btn: Button
var _last_raw_key := ""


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

	split_btn = ui_theme.make_button("Split", 10, false, "lacquer")
	split_btn.tooltip_text = "Toggle Split-Pane transfer view for Storage Rings, Pouches & Chests"
	split_btn.set_meta("tut_id", "act:split")
	split_btn.pressed.connect(_on_split_btn_pressed)
	hdr.add_child(split_btn)

	var autobag_btn: Button = ui_theme.make_button("Auto-Bag", 10, false, "lacquer")
	autobag_btn.tooltip_text = "Auto-sort herbs, pills, beast cores & swords into owned specialty bags/rings"
	autobag_btn.set_meta("tut_id", "act:auto_bag")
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
	close_btn.pressed.connect(_close_drawer)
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

	_autoloot_toggle_btn = ui_theme.make_button("Auto-Loot", 10, false, "lacquer")
	_autoloot_toggle_btn.tooltip_text = "Show/hide Auto-Explore & Auto-Pickup filter rules"
	_autoloot_toggle_btn.pressed.connect(func() -> void:
		_autoloot_open = not _autoloot_open
		if _autoloot_row != null:
			_autoloot_row.visible = _autoloot_open
	)
	meta_row.add_child(_autoloot_toggle_btn)

	_autoloot_row = HFlowContainer.new()
	_autoloot_row.visible = false
	_autoloot_row.add_theme_constant_override("h_separation", 4)
	_autoloot_row.add_theme_constant_override("v_separation", 3)
	root.add_child(_autoloot_row)
	_al_skip_btn = ui_theme.make_button("Skip Crude/Com", 9, false, "lacquer")
	_al_skip_btn.pressed.connect(func() -> void: _do_action("set_auto_collect", 0, "skip_crude_gear"))
	_autoloot_row.add_child(_al_skip_btn)
	_al_curio_btn = ui_theme.make_button("Keep Curios", 9, true, "lacquer")
	_al_curio_btn.pressed.connect(func() -> void: _do_action("set_auto_collect", 0, "always_curios"))
	_autoloot_row.add_child(_al_curio_btn)
	_al_autobag_btn = ui_theme.make_button("Auto-Bag Pick", 9, false, "lacquer")
	_al_autobag_btn.pressed.connect(func() -> void: _do_action("set_auto_collect", 0, "auto_bag_pickup"))
	_autoloot_row.add_child(_al_autobag_btn)
	_al_val_btn = ui_theme.make_button("Val: All", 9, false, "lacquer")
	_al_val_btn.pressed.connect(func() -> void:
		var cur_p: String = str(_last_json_data.get("auto_collect", {}).get("value_preset", "all"))
		var next_arg := "val_balanced" if cur_p == "all" else ("val_high" if cur_p == "balanced" else "val_all")
		_do_action("set_auto_collect", 0, next_arg)
	)
	_autoloot_row.add_child(_al_val_btn)

	# Interactive Storage Strip (All / Loose Pack / Owned Rings & Pouches / Nearby Chests)
	storage_strip_row = HFlowContainer.new()
	storage_strip_row.add_theme_constant_override("h_separation", 4)
	storage_strip_row.add_theme_constant_override("v_separation", 3)
	storage_strip_row.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	storage_strip_row.visible = false
	root.add_child(storage_strip_row)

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

	# Mobile two-tab switcher (only shown in split_mode on compact viewports)
	mobile_switch_row = HBoxContainer.new()
	mobile_switch_row.add_theme_constant_override("separation", 4)
	mobile_switch_row.visible = false
	root.add_child(mobile_switch_row)
	mobile_left_btn = ui_theme.make_button("Pack", 10, true, "lacquer")
	mobile_left_btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	mobile_left_btn.custom_minimum_size = Vector2(0, 28)
	mobile_left_btn.pressed.connect(func() -> void:
		mobile_pane = "left"
		_last_raw_key = ""
		refresh()
	)
	mobile_switch_row.add_child(mobile_left_btn)
	mobile_right_btn = ui_theme.make_button("Storage", 10, false, "lacquer")
	mobile_right_btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	mobile_right_btn.custom_minimum_size = Vector2(0, 28)
	mobile_right_btn.pressed.connect(func() -> void:
		mobile_pane = "right"
		_last_raw_key = ""
		refresh()
	)
	mobile_switch_row.add_child(mobile_right_btn)

	# Main split-pane body
	body_hbox = HBoxContainer.new()
	body_hbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body_hbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	body_hbox.add_theme_constant_override("separation", 6)
	root.add_child(body_hbox)

	# Left Column (Main Pack / Source)
	left_col = VBoxContainer.new()
	left_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_col.size_flags_vertical = Control.SIZE_EXPAND_FILL
	left_col.size_flags_stretch_ratio = 1.0
	left_col.add_theme_constant_override("separation", 4)
	body_hbox.add_child(left_col)

	split_source_row = HFlowContainer.new()
	split_source_row.add_theme_constant_override("h_separation", 3)
	split_source_row.add_theme_constant_override("v_separation", 2)
	split_source_row.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	split_source_row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	split_source_row.visible = false
	left_col.add_child(split_source_row)

	filter_banner = ui_theme.make_card("lacquer", 6, 3)
	filter_banner.visible = false
	var fbh := HBoxContainer.new()
	fbh.add_theme_constant_override("separation", 4)
	filter_banner.add_child(fbh)
	filter_banner_lbl = ui_theme.make_label(9)
	filter_banner_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	filter_banner_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	fbh.add_child(filter_banner_lbl)
	filter_split_btn = ui_theme.make_button("Split Transfer", 9, true, "lacquer")
	filter_split_btn.pressed.connect(func() -> void:
		if storage_filter_sid > 0:
			split_target_ring_sid = storage_filter_sid
		split_mode = true
		mobile_pane = "right"
		_last_raw_key = ""
		apply_layout()
		refresh()
	)
	fbh.add_child(filter_split_btn)
	left_col.add_child(filter_banner)

	tab_row = HBoxContainer.new()
	tab_row.add_theme_constant_override("separation", 3)
	left_col.add_child(tab_row)
	var tabs := [["all", "All"], ["gear", "Gear"], ["pills", "Pills"], ["mats", "Mats"], ["bags", "Bags"]]
	for t in tabs:
		var tid: String = t[0]
		var tlabel: String = t[1]
		var tb: Button = ui_theme.make_button(tlabel, 10, tid == active_tab, "lacquer")
		tb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		tb.set_meta("tut_id", "tab:" + tid)
		tb.pressed.connect(func() -> void:
			active_tab = tid
			_update_tab_styles()
			refresh()
		)
		tab_row.add_child(tb)
		_tab_buttons[tid] = tb

	list_scroll = ScrollContainer.new()
	list_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	list_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	list_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(list_scroll)
	left_col.add_child(list_scroll)

	list_vbox = VBoxContainer.new()
	list_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	list_vbox.add_theme_constant_override("separation", 3)
	list_scroll.add_child(list_vbox)

	# Separator + Right Column (World Chest / Target Storage Ring)
	split_sep = VSeparator.new()
	split_sep.visible = false
	body_hbox.add_child(split_sep)

	right_col = VBoxContainer.new()
	right_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_col.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_col.size_flags_stretch_ratio = 1.0
	right_col.add_theme_constant_override("separation", 4)
	right_col.visible = false
	body_hbox.add_child(right_col)

	var rhdr := HBoxContainer.new()
	rhdr.add_theme_constant_override("separation", 6)
	rhdr.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	right_col.add_child(rhdr)

	right_hdr_icon = TextureRect.new()
	right_hdr_icon.custom_minimum_size = Vector2(28, 28)
	right_hdr_icon.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	right_hdr_icon.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	rhdr.add_child(right_hdr_icon)

	var rhdr_txt := VBoxContainer.new()
	rhdr_txt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rhdr_txt.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	rhdr_txt.add_theme_constant_override("separation", 1)
	rhdr.add_child(rhdr_txt)

	right_hdr_title = ui_theme.make_label(11)
	right_hdr_title.clip_text = true
	right_hdr_title.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	right_hdr_title.custom_minimum_size = Vector2(80, 16)
	rhdr_txt.add_child(right_hdr_title)

	right_hdr_sub = ui_theme.make_label(9)
	right_hdr_sub.clip_text = true
	right_hdr_sub.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	right_hdr_sub.custom_minimum_size = Vector2(80, 14)
	rhdr_txt.add_child(right_hdr_sub)

	right_warn_lbl = ui_theme.make_label(9)
	right_warn_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	right_warn_lbl.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	right_warn_lbl.visible = false
	right_col.add_child(right_warn_lbl)

	right_actions_row = HFlowContainer.new()
	right_actions_row.add_theme_constant_override("h_separation", 4)
	right_actions_row.add_theme_constant_override("v_separation", 2)
	right_actions_row.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	right_actions_row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_col.add_child(right_actions_row)

	right_coin_box = VBoxContainer.new()
	right_coin_box.add_theme_constant_override("separation", 2)
	right_coin_box.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	right_coin_box.visible = false
	right_col.add_child(right_coin_box)

	right_coin_lbl = ui_theme.make_label(9)
	right_coin_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	right_coin_lbl.clip_text = true
	right_coin_lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	right_coin_box.add_child(right_coin_lbl)

	right_coin_btns = HFlowContainer.new()
	right_coin_btns.add_theme_constant_override("h_separation", 4)
	right_coin_btns.add_theme_constant_override("v_separation", 2)
	right_coin_btns.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	right_coin_btns.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_coin_box.add_child(right_coin_btns)

	right_scroll = ScrollContainer.new()
	right_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(right_scroll)
	right_col.add_child(right_scroll)

	right_vbox = VBoxContainer.new()
	right_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_vbox.add_theme_constant_override("separation", 3)
	right_scroll.add_child(right_vbox)

	apply_layout()


func _close_drawer() -> void:
	var had_chest: bool = _last_json_data.get("active_chest", null) is Dictionary
	visible = false
	split_mode = false
	selected_right_sid = 0
	if had_chest and sim != null:
		sim.inventory_studio_action("close_chest", 0, "")
	_last_raw_key = ""
	closed.emit()


func _on_split_btn_pressed() -> void:
	var active_chest_v: Variant = _last_json_data.get("active_chest", null)
	if active_chest_v is Dictionary:
		_do_action("close_chest", 0, "")
		split_mode = false
		selected_right_sid = 0
		_last_raw_key = ""
		apply_layout()
		refresh()
		return
	var containers: Array = _last_json_data.get("containers", [])
	if split_mode:
		split_mode = false
		selected_right_sid = 0
	else:
		if containers.size() == 0:
			return
		split_mode = true
		if split_target_ring_sid <= 0 and containers[0] is Dictionary:
			split_target_ring_sid = int(containers[0].get("sid", 0))
		mobile_pane = "right"
		if sim != null:
			sim.inventory_studio_action("mark_split", 0, "")
	_last_raw_key = ""
	apply_layout()
	refresh()


func _is_compact_vp(vp: Vector2) -> bool:
	return vp.y < 520.0 or vp.x < 920.0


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
	if visible:
		_close_drawer()
	else:
		open_panel()


func open_panel() -> void:
	visible = true
	_last_raw_key = ""
	_play_ui_sfx("ui_open")
	apply_layout()
	refresh()


func open_storage_chest(_chest_sid: int) -> void:
	visible = true
	split_mode = true
	mobile_pane = "right"
	selected_sid = 0
	selected_right_sid = 0
	split_left_source_sid = 0
	_last_raw_key = ""
	_play_ui_sfx("door")
	apply_layout()
	refresh()


func apply_layout() -> void:
	var vp := get_viewport_rect().size
	if vp.x <= 10.0 or vp.y <= 10.0:
		return
	var compact := _is_compact_vp(vp)
	var target_w := 372.0 if wide_mode else 284.0
	if split_mode:
		if compact:
			target_w = minf(vp.x - 16.0, 420.0)
		else:
			target_w = clampf(vp.x * 0.58, 560.0, 740.0)
	elif compact:
		target_w = minf(vp.x * 0.48 if wide_mode else vp.x * 0.39, target_w)
	target_w = clampf(target_w, 232.0, vp.x - 16.0)
	var top_pad := 42.0 if (compact and split_mode) else (104.0 if compact else (78.0 if split_mode else 156.0))
	var bot_pad := 30.0 if (compact and split_mode) else (58.0 if compact else (136.0 if split_mode else 118.0))
	var target_h := clampf(vp.y - top_pad - bot_pad, 180.0, 540.0 if split_mode else 560.0)
	panel.custom_minimum_size = Vector2(target_w, target_h)
	panel.size = Vector2(target_w, target_h)
	if _custom_pos.x >= 0.0:
		panel.position = Vector2(
			clampf(_custom_pos.x, 4.0, vp.x - target_w - 4.0),
			clampf(_custom_pos.y, 4.0, vp.y - target_h - 4.0)
		)
	else:
		panel.position = Vector2(clampf(vp.x - target_w - 8.0, 4.0, maxf(4.0, vp.x - target_w - 4.0)), top_pad)


func _do_action(act: String, sid: int, arg: String) -> void:
	if sim == null:
		return
	var raw: String = sim.inventory_studio_action(act, sid, arg)
	var parsed = JSON.parse_string(raw)
	if parsed is Dictionary:
		action_performed.emit(parsed)
		if act == "open_item_menu" and parsed.get("ok", false):
			open_item_context_requested.emit()
		if act == "open_chest" and parsed.get("ok", false):
			split_mode = true
			mobile_pane = "right"
			selected_right_sid = 0
			_play_ui_sfx("door")
			apply_layout()
		elif parsed.get("ok", false):
			if act in ["chest_deposit_coin", "chest_withdraw_coin"]:
				_play_ui_sfx("coin")
			elif act in ["chest_withdraw_one", "chest_withdraw_stack", "chest_deposit_one", "chest_deposit_stack", "chest_take_all", "chest_deposit_matching", "auto_bag", "move_to_container"]:
				_play_ui_sfx("pickup")
	_last_raw_key = ""
	refresh()


func _find_container(containers: Array, csid: int) -> Dictionary:
	for c in containers:
		if c is Dictionary and int(c.get("sid", 0)) == csid:
			return c
	return {}


func _clear_children(node: Node) -> void:
	for ch in node.get_children():
		node.remove_child(ch)
		ch.queue_free()


func _withdraw_arg(chest_sid: int) -> String:
	if split_left_source_sid > 0:
		return "%d:%d" % [chest_sid, split_left_source_sid]
	return str(chest_sid)


func _take_all_arg() -> String:
	if split_left_source_sid > 0:
		return str(split_left_source_sid)
	return ""


func refresh() -> void:
	if sim == null or !visible:
		return
	var bg_col: Color = ui_theme.role("ui_background")
	var vp := get_viewport_rect().size
	var compact := _is_compact_vp(vp)
	var raw: String = sim.inventory_studio_json(active_tab, active_sort)
	var key := "%s|%d|%d|%s|%s|%d|%d|%d|%d|%d|%s|%d|%s" % [
		raw, selected_sid, selected_right_sid, active_tab, active_sort,
		int(wide_mode), int(split_mode), storage_filter_sid, split_target_ring_sid,
		split_left_source_sid, mobile_pane, int(compact), str(bg_col),
	]
	if key == _last_raw_key:
		return
	var parsed = JSON.parse_string(raw)
	if !(parsed is Dictionary) or !parsed.get("ok", false):
		return
	_last_raw_key = key
	_last_json_data = parsed

	var containers: Array = parsed.get("containers", [])
	var nearby_chests: Array = parsed.get("nearby_chests", [])
	var active_chest_v: Variant = parsed.get("active_chest", null)
	var has_chest: bool = active_chest_v is Dictionary
	var active_chest: Dictionary = active_chest_v if has_chest else {}

	# Auto-enter split mode when a world chest is open; auto-exit ring split if no rings left
	var prev_split := split_mode
	if has_chest:
		split_mode = true
	elif split_mode:
		if containers.is_empty():
			split_mode = false
			split_target_ring_sid = 0
		elif _find_container(containers, split_target_ring_sid).is_empty():
			split_target_ring_sid = int((containers[0] as Dictionary).get("sid", 0))
	if split_left_source_sid > 0 and _find_container(containers, split_left_source_sid).is_empty():
		split_left_source_sid = 0
	if storage_filter_sid > 0 and _find_container(containers, storage_filter_sid).is_empty():
		storage_filter_sid = -1
	if prev_split != split_mode:
		apply_layout()

	var hi_col: Color = ui_theme.role("ui_highlight")
	var txt_col: Color = ui_theme.role("ui_text")
	var dim_col: Color = ui_theme.role("ui_text_dim")
	ui_theme.set_panel_bg(panel, Color(bg_col.r, bg_col.g, bg_col.b, 0.96), hi_col)
	if title_lbl != null:
		title_lbl.text = ui_theme.with_drag_grip("Storage & Inventory" if split_mode else "Inventory")
		title_lbl.add_theme_color_override("font_color", hi_col)

	if split_btn != null:
		if has_chest:
			split_btn.text = "Close Chest"
			split_btn.visible = true
			ui_theme.style_button(split_btn, "lacquer", true, 10)
		else:
			split_btn.text = "Single" if split_mode else "Split"
			split_btn.visible = not containers.is_empty()
			ui_theme.style_button(split_btn, "lacquer", split_mode, 10)
	if wide_btn != null:
		wide_btn.visible = not split_mode

	_update_tab_styles()
	var w := float(parsed.get("weight", 0.0))
	var cap := float(parsed.get("capacity", 0.0))
	var ring_b := float(parsed.get("spatial_ring_bonus", 0.0))
	var pouch := str(parsed.get("pouch", "0c"))
	var armor := int(parsed.get("armor", 0))
	var ring_txt := (" (+%.0f Ring)" % ring_b) if ring_b > 0.0 else ""
	weight_lbl.text = "%.1f/%.1f wt%s · ARM %d · %s" % [w, cap, ring_txt, armor, pouch]
	weight_lbl.add_theme_color_override("font_color", hi_col if w > cap * 0.9 else txt_col)

	var ac: Dictionary = parsed.get("auto_collect", {})
	if _al_skip_btn != null:
		var skip_on := bool(ac.get("skip_crude_gear", false))
		_al_skip_btn.text = "Skip Junk: ON" if skip_on else "Skip Junk: OFF"
		ui_theme.style_button(_al_skip_btn, "lacquer", skip_on, 9)
	if _al_curio_btn != null:
		var cur_on := bool(ac.get("always_curios", true))
		_al_curio_btn.text = "Curios: ON" if cur_on else "Curios: OFF"
		ui_theme.style_button(_al_curio_btn, "lacquer", cur_on, 9)
	if _al_autobag_btn != null:
		var ab_on := bool(ac.get("auto_bag_pickup", false))
		_al_autobag_btn.text = "Auto-Bag: ON" if ab_on else "Auto-Bag: OFF"
		ui_theme.style_button(_al_autobag_btn, "lacquer", ab_on, 9)
	if _al_val_btn != null:
		var vp_s := str(ac.get("value_preset", "all"))
		_al_val_btn.text = "Val: " + ("High" if vp_s == "high" else ("Bal" if vp_s == "balanced" else "All"))

	var all_items: Array = parsed.get("items", [])
	var loose_count := 0
	for it in all_items:
		if it is Dictionary and int(it.get("container_sid", 0)) == 0:
			loose_count += int(it.get("count", 1))

	# Interactive Storage Strip
	_clear_children(storage_strip_row)
	if not containers.is_empty() or not nearby_chests.is_empty():
		storage_strip_row.visible = true
		var all_b: Button = ui_theme.make_button("All", 9, (not split_mode and storage_filter_sid == -1), "lacquer")
		all_b.pressed.connect(func() -> void:
			storage_filter_sid = -1
			if not has_chest:
				split_mode = false
			_last_raw_key = ""
			apply_layout()
			refresh()
		)
		storage_strip_row.add_child(all_b)

		var pack_b: Button = ui_theme.make_button("Pack (%d)" % loose_count, 9, (not split_mode and storage_filter_sid == 0), "lacquer")
		pack_b.pressed.connect(func() -> void:
			storage_filter_sid = 0
			if has_chest:
				split_left_source_sid = 0
				mobile_pane = "left"
			else:
				split_mode = false
			_last_raw_key = ""
			apply_layout()
			refresh()
		)
		storage_strip_row.add_child(pack_b)

		for c in containers:
			if not (c is Dictionary):
				continue
			var csid := int(c.get("sid", 0))
			var cname := str(c.get("name", "Bag")).left(12)
			var ccnt := int(c.get("item_count", 0))
			var csaved := float(c.get("saved_weight", 0.0))
			var c_active := (split_mode and not has_chest and split_target_ring_sid == csid) or (not split_mode and storage_filter_sid == csid)
			var lbl := "%s (%d · -%.1fw)" % [cname, ccnt, csaved] if csaved > 0.0 else "%s (%d)" % [cname, ccnt]
			var cb: Button = ui_theme.make_button(lbl, 9, c_active, "lacquer")
			cb.icon = ui_theme.get_sprite_icon(sim, str(c.get("sprite", "")), str(c.get("sprite_tags", "")))
			cb.add_theme_constant_override("icon_max_width", 16)
			cb.tooltip_text = "%s (%.2fx wt · Saved %.1f wt)" % [str(c.get("name", "Bag")), float(c.get("weight_mult", 1.0)), csaved]
			cb.pressed.connect(func() -> void:
				if has_chest:
					split_left_source_sid = csid
					mobile_pane = "left"
				elif split_mode:
					split_target_ring_sid = csid
					selected_right_sid = 0
					mobile_pane = "right"
				else:
					storage_filter_sid = csid
				_last_raw_key = ""
				refresh()
			)
			storage_strip_row.add_child(cb)

		for nc in nearby_chests:
			if not (nc is Dictionary):
				continue
			var nsid := int(nc.get("sid", 0))
			var nname := str(nc.get("name", "Chest")).left(12)
			var ncnt := int(nc.get("item_count", 0))
			var trapped := bool(nc.get("trap_armed", false))
			var n_active := has_chest and int(active_chest.get("sid", 0)) == nsid
			var nlbl := "%s%s (%d)" % ["! " if trapped else "", nname, ncnt]
			var nb: Button = ui_theme.make_button(nlbl, 9, n_active, "lacquer")
			nb.icon = ui_theme.get_sprite_icon(sim, str(nc.get("sprite", "")), "")
			nb.add_theme_constant_override("icon_max_width", 16)
			nb.tooltip_text = "Open adjacent storage: %s" % str(nc.get("name", "Chest"))
			nb.pressed.connect(func() -> void: _do_action("open_chest", nsid, ""))
			storage_strip_row.add_child(nb)
	else:
		storage_strip_row.visible = false

	# Quickbar Q1..Q4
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
	qbar_row.visible = not (compact and split_mode)

	# Build left & right item lists
	var left_items: Array = []
	var right_items: Array = []
	var target_ring: Dictionary = {}
	if has_chest:
		right_items = active_chest.get("items", [])
		for it in all_items:
			if it is Dictionary and int(it.get("container_sid", 0)) == split_left_source_sid:
				left_items.append(it)
	elif split_mode:
		target_ring = _find_container(containers, split_target_ring_sid)
		var tr_sid := int(target_ring.get("sid", 0))
		for it in all_items:
			if it is Dictionary:
				var cs := int(it.get("container_sid", 0))
				if cs == tr_sid:
					right_items.append(it)
				elif cs == 0:
					left_items.append(it)
	else:
		if storage_filter_sid == -1:
			left_items = all_items
		else:
			for it in all_items:
				if it is Dictionary and int(it.get("container_sid", 0)) == storage_filter_sid:
					left_items.append(it)

	# Mobile pane switcher in split mode
	var show_mobile_tabs := split_mode and compact
	mobile_switch_row.visible = show_mobile_tabs
	if show_mobile_tabs:
		var left_src_lbl := "Pack"
		if has_chest and split_left_source_sid > 0:
			var sc := _find_container(containers, split_left_source_sid)
			left_src_lbl = str(sc.get("name", "Ring")).left(10)
		var right_tgt_lbl := str(active_chest.get("name", "Chest")).left(10) if has_chest else str(target_ring.get("name", "Ring")).left(10)
		mobile_left_btn.text = "%s (%d)" % [left_src_lbl, left_items.size()]
		mobile_right_btn.text = "%s (%d)" % [right_tgt_lbl, right_items.size()]
		ui_theme.style_button(mobile_left_btn, "lacquer", mobile_pane == "left", 10)
		ui_theme.style_button(mobile_right_btn, "lacquer", mobile_pane == "right", 10)
		left_col.visible = (mobile_pane == "left")
		split_sep.visible = false
		right_col.visible = (mobile_pane == "right")
	else:
		left_col.visible = true
		split_sep.visible = split_mode
		right_col.visible = split_mode

	# Left source switcher (when transferring directly between Pack/Ring <-> World Chest)
	_clear_children(split_source_row)
	if split_mode and has_chest and not containers.is_empty():
		split_source_row.visible = true
		var src_l: Label = ui_theme.make_label(9)
		src_l.text = "From:"
		src_l.autowrap_mode = TextServer.AUTOWRAP_OFF
		src_l.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		src_l.add_theme_color_override("font_color", dim_col)
		split_source_row.add_child(src_l)
		var pk_b: Button = ui_theme.make_button("Pack", 9, split_left_source_sid == 0, "lacquer")
		pk_b.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		pk_b.custom_minimum_size = Vector2(0, 22)
		pk_b.pressed.connect(func() -> void:
			split_left_source_sid = 0
			selected_sid = 0
			_last_raw_key = ""
			refresh()
		)
		split_source_row.add_child(pk_b)
		for c in containers:
			if c is Dictionary:
				var csid := int(c.get("sid", 0))
				var sb: Button = ui_theme.make_button(str(c.get("name", "Ring")).left(10), 9, split_left_source_sid == csid, "lacquer")
				sb.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
				sb.custom_minimum_size = Vector2(0, 22)
				sb.pressed.connect(func() -> void:
					split_left_source_sid = csid
					selected_sid = 0
					_last_raw_key = ""
					refresh()
				)
				split_source_row.add_child(sb)
	else:
		split_source_row.visible = false

	# Filter banner when viewing a specific Ring/Pouch in normal (non-split) mode
	if not split_mode and storage_filter_sid > 0:
		var fc := _find_container(containers, storage_filter_sid)
		if not fc.is_empty():
			filter_banner.visible = true
			filter_banner_lbl.text = "Viewing %s (%.2fx wt · -%.1f wt saved)" % [
				str(fc.get("name", "Container")),
				float(fc.get("weight_mult", 1.0)),
				float(fc.get("saved_weight", 0.0)),
			]
			filter_banner_lbl.add_theme_color_override("font_color", hi_col)
		else:
			filter_banner.visible = false
	else:
		filter_banner.visible = false

	# Render Left List
	var prev_scroll := list_scroll.scroll_vertical
	_clear_children(list_vbox)

	var equipped: Array = parsed.get("equipped", [])
	if not split_mode and (active_tab == "all" or active_tab == "gear") and storage_filter_sid == -1:
		if equipped.size() > 0:
			var eh: Label = ui_theme.make_label(10)
			eh.text = "EQUIPPED (%d)" % equipped.size()
			eh.add_theme_color_override("font_color", hi_col)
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
					sl.add_theme_color_override("font_color", hi_col)
					svb.add_child(sl)
			list_vbox.add_child(scard)

	var ih: Label = ui_theme.make_label(10)
	if split_mode:
		var src_name := "LOOSE MAIN PACK"
		if has_chest and split_left_source_sid > 0:
			src_name = str(_find_container(containers, split_left_source_sid).get("name", "RING")).to_upper()
		ih.text = "%s (%d stacks)" % [src_name, left_items.size()]
	else:
		ih.text = "CARRIED (%d stacks / %d total)" % [left_items.size(), int(parsed.get("total_entities", 0))]
	ih.add_theme_color_override("font_color", hi_col)
	list_vbox.add_child(ih)

	if left_items.is_empty():
		var empty_l: Label = ui_theme.make_label(11)
		empty_l.text = "(No items here.)"
		empty_l.add_theme_color_override("font_color", dim_col)
		list_vbox.add_child(empty_l)
	else:
		for it in left_items:
			if it is Dictionary:
				_add_item_row(it, has_chest, active_chest, target_ring)
	ui_theme.configure_touch_scroll(list_scroll)
	list_scroll.set_deferred("scroll_vertical", prev_scroll)

	# Render Right Pane (World Chest OR Selected Storage Ring/Pouch)
	if split_mode:
		_render_right_pane(parsed, containers, has_chest, active_chest, target_ring, hi_col, txt_col, dim_col)


func _render_right_pane(
	parsed: Dictionary,
	containers: Array,
	has_chest: bool,
	active_chest: Dictionary,
	target_ring: Dictionary,
	hi_col: Color,
	_txt_col: Color,
	dim_col: Color,
) -> void:
	_clear_children(right_actions_row)
	_clear_children(right_coin_btns)
	var prev_rscroll := right_scroll.scroll_vertical
	_clear_children(right_vbox)

	if has_chest:
		var csid := int(active_chest.get("sid", 0))
		right_hdr_icon.texture = ui_theme.get_sprite_icon(sim, str(active_chest.get("sprite", "")), "")
		right_hdr_title.text = str(active_chest.get("name", "Storage Chest"))
		right_hdr_title.add_theme_color_override("font_color", hi_col)
		right_hdr_sub.text = "%d item(s) · %.1f wt" % [int(active_chest.get("total_items", 0)), float(active_chest.get("total_weight", 0.0))]
		right_hdr_sub.add_theme_color_override("font_color", dim_col)

		if bool(active_chest.get("is_stolen_risk", false)):
			var fac := str(active_chest.get("owner_faction", "Faction")).replace("_", " ").capitalize()
			right_warn_lbl.text = "[%s PROPERTY: TAKING = THEFT]" % fac.to_upper()
			right_warn_lbl.add_theme_color_override("font_color", Color.html("#f07f73"))
			right_warn_lbl.visible = true
		else:
			right_warn_lbl.visible = false

		var ta_btn: Button = ui_theme.make_button("Take All", 9, true, "lacquer")
		ta_btn.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		ta_btn.custom_minimum_size = Vector2(0, 22)
		ta_btn.set_meta("tut_id", "act:chest_take_all")
		ta_btn.pressed.connect(func() -> void: _do_action("chest_take_all", csid, _take_all_arg()))
		right_actions_row.add_child(ta_btn)

		var dm_btn: Button = ui_theme.make_button("Deposit Matching", 9, false, "lacquer")
		dm_btn.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		dm_btn.custom_minimum_size = Vector2(0, 22)
		dm_btn.tooltip_text = "Deposit unlocked loose pack items matching types already inside this chest"
		dm_btn.pressed.connect(func() -> void: _do_action("chest_deposit_matching", csid, ""))
		right_actions_row.add_child(dm_btn)

		var cc_btn: Button = ui_theme.make_button("Close Chest", 9, false, "lacquer")
		cc_btn.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		cc_btn.custom_minimum_size = Vector2(0, 22)
		cc_btn.pressed.connect(func() -> void:
			_do_action("close_chest", 0, "")
			split_mode = false
			apply_layout()
		)
		right_actions_row.add_child(cc_btn)

		# Coin bar
		var c_copper := int(active_chest.get("copper", 0))
		var c_stones := int(active_chest.get("low_stones", 0))
		var p_copper := int(parsed.get("player_copper", 0))
		var p_stones := int(parsed.get("player_low_stones", 0))
		right_coin_box.visible = true
		right_coin_lbl.text = "Chest Coin: %dc · %d SS" % [c_copper, c_stones]
		right_coin_lbl.add_theme_color_override("font_color", hi_col)

		if c_copper > 0 or c_stones > 0:
			var tc_btn: Button = ui_theme.make_button("Take Coin", 9, false, "lacquer")
			tc_btn.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
			tc_btn.custom_minimum_size = Vector2(0, 22)
			tc_btn.pressed.connect(func() -> void: _do_action("chest_coin", csid, "take_all_coin"))
			right_coin_btns.add_child(tc_btn)
		if p_copper > 0:
			var d10_btn: Button = ui_theme.make_button("+10c", 9, false, "lacquer")
			d10_btn.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
			d10_btn.custom_minimum_size = Vector2(0, 22)
			d10_btn.pressed.connect(func() -> void: _do_action("chest_coin", csid, "dep_10c"))
			right_coin_btns.add_child(d10_btn)
		if p_stones > 0:
			var d1s_btn: Button = ui_theme.make_button("+1 SS", 9, false, "lacquer")
			d1s_btn.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
			d1s_btn.custom_minimum_size = Vector2(0, 22)
			d1s_btn.pressed.connect(func() -> void: _do_action("chest_coin", csid, "dep_1s"))
			right_coin_btns.add_child(d1s_btn)

		var citems: Array = active_chest.get("items", [])
		if citems.is_empty():
			var el: Label = ui_theme.make_label(11)
			el.text = "(Chest is empty. Use → on pack items to deposit.)"
			el.add_theme_color_override("font_color", dim_col)
			el.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			right_vbox.add_child(el)
		else:
			for it in citems:
				if it is Dictionary:
					_add_right_item_row(it, true, csid, 0)
	else:
		var rsid := int(target_ring.get("sid", 0))
		right_hdr_icon.texture = ui_theme.get_sprite_icon(sim, str(target_ring.get("sprite", "")), str(target_ring.get("sprite_tags", "")))
		right_hdr_title.text = str(target_ring.get("name", "Storage Ring"))
		right_hdr_title.add_theme_color_override("font_color", hi_col)
		right_hdr_sub.text = "%.2fx wt · %d item(s) · -%.1f wt saved" % [
			float(target_ring.get("weight_mult", 1.0)),
			int(target_ring.get("item_count", 0)),
			float(target_ring.get("saved_weight", 0.0)),
		]
		right_hdr_sub.add_theme_color_override("font_color", dim_col)
		right_warn_lbl.visible = false
		right_coin_box.visible = false

		if containers.size() > 1:
			for c in containers:
				if c is Dictionary:
					var csid := int(c.get("sid", 0))
					var rb: Button = ui_theme.make_button(str(c.get("name", "Bag")).left(11), 9, csid == rsid, "lacquer")
					rb.pressed.connect(func() -> void:
						split_target_ring_sid = csid
						selected_right_sid = 0
						_last_raw_key = ""
						refresh()
					)
					right_actions_row.add_child(rb)
		var ab_btn: Button = ui_theme.make_button("Auto-Bag All", 9, true, "lacquer")
		ab_btn.pressed.connect(func() -> void: _do_action("auto_bag", 0, ""))
		right_actions_row.add_child(ab_btn)

		var all_items: Array = parsed.get("items", [])
		var ritems: Array = []
		for it in all_items:
			if it is Dictionary and int(it.get("container_sid", 0)) == rsid:
				ritems.append(it)
		if ritems.is_empty():
			var el: Label = ui_theme.make_label(11)
			el.text = "(Container is empty. Use → on pack items to store.)"
			el.add_theme_color_override("font_color", dim_col)
			el.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			right_vbox.add_child(el)
		else:
			for it in ritems:
				if it is Dictionary:
					_add_right_item_row(it, false, 0, rsid)

	ui_theme.configure_touch_scroll(right_scroll)
	right_scroll.set_deferred("scroll_vertical", prev_rscroll)


func _add_item_inspect_card(data: Dictionary, is_equipped: bool, target_vbox: VBoxContainer = null) -> void:
	var dest_vbox := target_vbox if target_vbox != null else list_vbox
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

	if bool(data.get("curio_hidden", false)):
		var chl: Label = ui_theme.make_label(9)
		chl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		chl.text = "CURIO [?]: Unappraised relic. Appraise to reveal its anomalous power, quirk, and origin."
		chl.add_theme_color_override("font_color", Color.html("#e6c36a"))
		vb.add_child(chl)
	elif bool(data.get("has_curio", false)):
		var cbox: PanelContainer = ui_theme.make_panel(4, false, "lacquer")
		var cvb := VBoxContainer.new()
		cvb.add_theme_constant_override("separation", 1)
		cbox.add_child(cvb)
		var c_hdr: Label = ui_theme.make_label(9)
		c_hdr.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		c_hdr.text = "CURIO · %s" % str(data.get("curio_epithet", "Anomalous Relic"))
		c_hdr.add_theme_color_override("font_color", Color.html("#f2d06b"))
		cvb.add_child(c_hdr)
		var c_pwr := str(data.get("curio_power", ""))
		if !c_pwr.is_empty():
			var cpl: Label = ui_theme.make_label(9)
			cpl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			cpl.text = "Power: " + c_pwr
			cpl.add_theme_color_override("font_color", Color.html("#7ae8ff"))
			cvb.add_child(cpl)
		var c_drw := str(data.get("curio_drawback", ""))
		if !c_drw.is_empty():
			var cdl: Label = ui_theme.make_label(9)
			cdl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			cdl.text = "Quirk: " + c_drw
			cdl.add_theme_color_override("font_color", Color.html("#f07f73"))
			cvb.add_child(cdl)
		var c_ori := str(data.get("curio_origin", ""))
		if !c_ori.is_empty():
			var col_lbl: Label = ui_theme.make_label(9)
			col_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			col_lbl.text = "Origin: " + c_ori
			col_lbl.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
			cvb.add_child(col_lbl)
		vb.add_child(cbox)

	dest_vbox.add_child(card)


func _format_item_label(it: Dictionary, show_bag: bool) -> String:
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
	if bool(it.get("curio_hidden", false)):
		prefixes += "[?CURIO]"
	elif bool(it.get("has_curio", false)):
		prefixes += "[CURIO]"
	if pin >= 0:
		prefixes += "[Q%d]" % (pin + 1)
	if !prefixes.is_empty():
		prefixes += " "

	var count_s := (" ×%d" % cnt) if cnt > 1 else ""
	var bag_s := (" [%s]" % cname.left(6)) if (show_bag and !cname.is_empty()) else ""
	var delta_s := ""
	var gd = it.get("gear_delta", null)
	if gd is Dictionary:
		var da := int(gd.get("atk", 0))
		var dd := int(gd.get("def", 0))
		if da != 0 or dd != 0:
			delta_s = " [%+dA/%+dD]" % [da, dd]
	return "%s%s%s%s%s (%.1f)" % [prefixes, str(it.get("display_name", "Item")), count_s, bag_s, delta_s, wt]


func _add_equipped_row(eq: Dictionary) -> void:
	var sid := int(eq.get("sid", 0))
	var locked := bool(eq.get("locked", false))
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 3)
	var tag := "🔒 " if locked else ""
	if bool(eq.get("has_curio", false)):
		tag += "[CURIO] "
	var eq_txt := "%s%s: %s" % [tag, str(eq.get("part_name", "")), str(eq.get("display_name", ""))]
	var b: Button = ui_theme.make_button(eq_txt, 10, sid == selected_sid, "lacquer")
	if bool(eq.get("has_curio", false)):
		var tt := "%s\nCurio: %s\nPower: %s" % [eq_txt, str(eq.get("curio_epithet", "")), str(eq.get("curio_power", ""))]
		var cd := str(eq.get("curio_drawback", ""))
		if !cd.is_empty():
			tt += "\nQuirk: " + cd
		b.tooltip_text = tt
	else:
		b.tooltip_text = eq_txt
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
		_add_item_inspect_card(eq, true, list_vbox)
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


func _add_item_row(it: Dictionary, has_chest: bool, active_chest: Dictionary, target_ring: Dictionary) -> void:
	var sid := int(it.get("rep_sid", 0))
	var cnt := int(it.get("count", 1))
	var locked := bool(it.get("locked", false))
	var unapp := bool(it.get("unappraised", false))
	var is_fake := bool(it.get("counterfeit", false))
	var is_cont := bool(it.get("is_container", false))
	var cname := str(it.get("container_name", ""))
	var pin := int(it.get("pinned_slot", -1))

	var label_txt := _format_item_label(it, not split_mode)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 2)

	var b: Button = ui_theme.make_button(label_txt, 10, sid == selected_sid, "lacquer")
	b.icon = ui_theme.get_sprite_icon(sim, str(it.get("sprite", it.get("def_id", ""))), str(it.get("sprite_tags", "")))
	b.set_meta("tut_id", "item:" + str(it.get("def_id", "")))
	b.add_theme_constant_override("icon_max_width", 22)
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	b.clip_text = true
	if bool(it.get("has_curio", false)):
		var tt := "%s\nCurio: %s\nPower: %s" % [label_txt, str(it.get("curio_epithet", "")), str(it.get("curio_power", ""))]
		var cd := str(it.get("curio_drawback", ""))
		if !cd.is_empty():
			tt += "\nQuirk: " + cd
		var co := str(it.get("curio_origin", ""))
		if !co.is_empty():
			tt += "\nOrigin: " + co
		b.tooltip_text = tt
	elif bool(it.get("curio_hidden", false)):
		b.tooltip_text = label_txt + "\nUnappraised Curio: appraise to reveal its power & quirk."
	else:
		b.tooltip_text = label_txt
	b.pressed.connect(func() -> void:
		selected_sid = 0 if selected_sid == sid else sid
		refresh()
	)
	row.add_child(b)

	# 1-click Split Transfer arrows (`→` / `»`)
	if split_mode:
		if has_chest:
			var csid := int(active_chest.get("sid", 0))
			if not locked:
				var m1: Button = ui_theme.make_button("→", 10, false, "lacquer")
				m1.custom_minimum_size = Vector2(26, 0)
				m1.tooltip_text = "Deposit 1 into %s" % str(active_chest.get("name", "Chest"))
				m1.pressed.connect(func() -> void: _do_action("chest_deposit_one", sid, str(csid)))
				row.add_child(m1)
				if cnt > 1:
					var ma: Button = ui_theme.make_button("»", 10, false, "lacquer")
					ma.custom_minimum_size = Vector2(26, 0)
					ma.tooltip_text = "Deposit all %d into %s" % [cnt, str(active_chest.get("name", "Chest"))]
					ma.pressed.connect(func() -> void: _do_action("chest_deposit_stack", sid, str(csid)))
					row.add_child(ma)
		elif not is_cont:
			var rsid := int(target_ring.get("sid", 0))
			if rsid > 0:
				var m1: Button = ui_theme.make_button("→", 10, false, "lacquer")
				m1.custom_minimum_size = Vector2(26, 0)
				m1.tooltip_text = "Store 1 inside %s" % str(target_ring.get("name", "Container"))
				m1.pressed.connect(func() -> void: _do_action("move_container_one", sid, str(rsid)))
				row.add_child(m1)
				if cnt > 1:
					var ma: Button = ui_theme.make_button("»", 10, false, "lacquer")
					ma.custom_minimum_size = Vector2(26, 0)
					ma.tooltip_text = "Store all %d inside %s" % [cnt, str(target_ring.get("name", "Container"))]
					ma.pressed.connect(func() -> void: _do_action("move_container_stack", sid, str(rsid)))
					row.add_child(ma)

	list_vbox.add_child(row)

	if selected_sid == sid:
		_add_item_inspect_card(it, false, list_vbox)
		var acts := HFlowContainer.new()
		acts.add_theme_constant_override("h_separation", 3)
		acts.add_theme_constant_override("v_separation", 2)

		var can_use := bool(it.get("can_use", false))
		var can_eq := bool(it.get("can_equip", false))
		if can_use:
			var ubtn: Button = ui_theme.make_button(str(it.get("use_verb", "Use")).capitalize(), 9, true, "lacquer")
			ubtn.set_meta("tut_id", "act:use_or_equip")
			ubtn.set_meta("tut_item_def", str(it.get("def_id", "")))
			ubtn.pressed.connect(func() -> void: _do_action("use_or_equip", sid, ""))
			acts.add_child(ubtn)
		if can_eq:
			var ebtn: Button = ui_theme.make_button("Equip", 9, !can_use, "lacquer")
			ebtn.set_meta("tut_id", "act:equip")
			ebtn.set_meta("tut_item_def", str(it.get("def_id", "")))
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

		if !is_cont:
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


func _add_right_item_row(it: Dictionary, is_chest: bool, chest_sid: int, _ring_sid: int) -> void:
	var sid := int(it.get("rep_sid", 0))
	var cnt := int(it.get("count", 1))
	var label_txt := _format_item_label(it, false)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 2)

	var p1: Button = ui_theme.make_button("←", 10, false, "lacquer")
	p1.custom_minimum_size = Vector2(26, 0)
	p1.tooltip_text = "Take 1" if is_chest else "Pull 1 to main pack"
	p1.pressed.connect(func() -> void:
		if is_chest:
			_do_action("chest_withdraw_one", sid, _withdraw_arg(chest_sid))
		else:
			_do_action("move_container_one", sid, "0")
	)
	row.add_child(p1)

	if cnt > 1:
		var pa: Button = ui_theme.make_button("«", 10, false, "lacquer")
		pa.custom_minimum_size = Vector2(26, 0)
		pa.tooltip_text = "Take all %d" % cnt if is_chest else "Pull all %d to main pack" % cnt
		pa.pressed.connect(func() -> void:
			if is_chest:
				_do_action("chest_withdraw_stack", sid, _withdraw_arg(chest_sid))
			else:
				_do_action("move_container_stack", sid, "0")
		)
		row.add_child(pa)

	var b: Button = ui_theme.make_button(label_txt, 10, sid == selected_right_sid, "lacquer")
	b.icon = ui_theme.get_sprite_icon(sim, str(it.get("sprite", it.get("def_id", ""))), str(it.get("sprite_tags", "")))
	b.add_theme_constant_override("icon_max_width", 22)
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	b.clip_text = true
	b.tooltip_text = label_txt
	b.pressed.connect(func() -> void:
		selected_right_sid = 0 if selected_right_sid == sid else sid
		refresh()
	)
	row.add_child(b)
	right_vbox.add_child(row)

	if selected_right_sid == sid:
		_add_item_inspect_card(it, false, right_vbox)
