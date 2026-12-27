extends Control
## Split-Pane Visual Bulletin Board & Biaoju Caravan Contract Studio (`J`).
## Replaces the legacy numbered Quest modal on both desktop (1280×720) and mobile (800×360).

signal action_performed(res: Dictionary)
signal atlas_requested()
signal closed()

var _theme
var sim: XianluSim
var panel: PanelContainer
var title_lbl: Label
var tally_badge: Label
var cart_bar_box: VBoxContainer
var cart_lbl: Label
var cart_bar: ProgressBar
var feedback_lbl: Label
var tab_btns: Dictionary = {}
var list_scroll: ScrollContainer
var list_vbox: VBoxContainer
var _card_pool: Array[Button] = []
var empty_lbl: Label
var detail_scroll: ScrollContainer
var detail_title: Label
var detail_meta: Label
var detail_desc: Label
var detail_rewards: Label
var detail_actions: HFlowContainer

var active_tab := "all"
var selected_quest_id := 0
var _contracts_cache: Array = []
var _last_raw := ""
var _last_tab := ""
var _last_sel := -1
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1.0, -1.0)

const TABS := [
	["all", "All"],
	["board", "Posted Board"],
	["active", "Active"],
	["biaoju", "Biaoju Escorts"],
	["done", "Completed"],
]


func setup(theme, p_sim: XianluSim) -> void:
	_theme = theme
	sim = p_sim
	visible = false
	z_index = 42
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE

	panel = _theme.make_panel(10, true, "silk")
	panel.clip_contents = true
	panel.mouse_filter = Control.MOUSE_FILTER_STOP
	add_child(panel)

	var root := VBoxContainer.new()
	root.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	root.size_flags_vertical = Control.SIZE_EXPAND_FILL
	root.add_theme_constant_override("separation", 6)
	panel.add_child(root)

	# Draggable Header
	var hdr := HBoxContainer.new()
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.add_theme_constant_override("separation", 8)
	hdr.gui_input.connect(_on_drag_input)
	root.add_child(hdr)

	title_lbl = _theme.make_label(15)
	title_lbl.text = _theme.with_drag_grip("Bulletin Board & Biaoju Commissions (J)")
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	title_lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	title_lbl.mouse_filter = Control.MOUSE_FILTER_PASS
	hdr.add_child(title_lbl)

	tally_badge = _theme.make_label(11)
	tally_badge.autowrap_mode = TextServer.AUTOWRAP_OFF
	tally_badge.mouse_filter = Control.MOUSE_FILTER_PASS
	hdr.add_child(tally_badge)

	var atlas_btn: Button = _theme.make_button("Atlas (M)", 11, false, "silk")
	atlas_btn.focus_mode = Control.FOCUS_NONE
	atlas_btn.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	atlas_btn.pressed.connect(func() -> void:
		close_panel()
		atlas_requested.emit()
	)
	hdr.add_child(atlas_btn)

	var close_btn: Button = _theme.make_button("✕ Close", 11, false, "silk")
	close_btn.focus_mode = Control.FOCUS_NONE
	close_btn.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	close_btn.pressed.connect(close_panel)
	hdr.add_child(close_btn)

	# Active Spirit-Ox Cart Bar (visible when an escort is underway)
	cart_bar_box = VBoxContainer.new()
	cart_bar_box.visible = false
	cart_bar_box.add_theme_constant_override("separation", 2)
	root.add_child(cart_bar_box)
	cart_lbl = _theme.make_label(11)
	cart_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	cart_bar_box.add_child(cart_lbl)
	cart_bar = ProgressBar.new()
	cart_bar.custom_minimum_size = Vector2(0, 12)
	cart_bar.show_percentage = false
	cart_bar_box.add_child(cart_bar)

	# Category filter tabs
	var tab_row := HFlowContainer.new()
	tab_row.add_theme_constant_override("h_separation", 4)
	tab_row.add_theme_constant_override("v_separation", 4)
	root.add_child(tab_row)
	for t in TABS:
		var tid := str(t[0])
		var tl := str(t[1])
		var b: Button = _theme.make_button(tl, 11, tid == active_tab, "silk")
		b.focus_mode = Control.FOCUS_NONE
		b.pressed.connect(func() -> void:
			active_tab = tid
			refresh()
		)
		tab_row.add_child(b)
		tab_btns[tid] = b

	feedback_lbl = _theme.make_label(10)
	feedback_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	feedback_lbl.text = "Contracts come from Town Bulletin Boards, Sect Task Steles, Teahouse Tables, Biaoju Desks & NPC troubles."
	root.add_child(feedback_lbl)

	# Split Pane Body
	var split := HBoxContainer.new()
	split.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	split.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_theme_constant_override("separation", 8)
	root.add_child(split)

	var left_pan: PanelContainer = _theme.make_card("silk", 8, 6)
	left_pan.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_pan.size_flags_vertical = Control.SIZE_EXPAND_FILL
	left_pan.size_flags_stretch_ratio = 1.15
	left_pan.clip_contents = true
	split.add_child(left_pan)
	list_scroll = ScrollContainer.new()
	list_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	list_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	list_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	left_pan.add_child(list_scroll)
	list_vbox = VBoxContainer.new()
	list_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	list_vbox.add_theme_constant_override("separation", 5)
	list_scroll.add_child(list_vbox)
	empty_lbl = _theme.make_label(11)
	empty_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	empty_lbl.text = "No posted notices here yet.\n\nVisit a Town Bulletin Board, Sect Task Stele, Teahouse Rumor Table, or Biaoju Escort Desk, or ask an NPC about local troubles!"
	empty_lbl.visible = false
	list_vbox.add_child(empty_lbl)
	_theme.configure_touch_scroll(list_scroll)

	var right_pan: PanelContainer = _theme.make_card("silk", 10, 8)
	right_pan.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_pan.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_pan.size_flags_stretch_ratio = 1.0
	right_pan.clip_contents = true
	split.add_child(right_pan)
	detail_scroll = ScrollContainer.new()
	detail_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	detail_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	detail_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	right_pan.add_child(detail_scroll)
	var dvb := VBoxContainer.new()
	dvb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	dvb.add_theme_constant_override("separation", 6)
	detail_scroll.add_child(dvb)
	detail_title = _theme.make_label(14)
	detail_title.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	dvb.add_child(detail_title)
	detail_meta = _theme.make_label(11)
	detail_meta.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	dvb.add_child(detail_meta)
	detail_desc = _theme.make_label(12)
	detail_desc.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	dvb.add_child(detail_desc)
	detail_rewards = _theme.make_label(11)
	detail_rewards.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	dvb.add_child(detail_rewards)
	detail_actions = HFlowContainer.new()
	detail_actions.add_theme_constant_override("h_separation", 6)
	detail_actions.add_theme_constant_override("v_separation", 4)
	dvb.add_child(detail_actions)
	_theme.configure_touch_scroll(detail_scroll)

	# Pre-allocate 6 pooled contract card buttons so first open never allocates mid-frame.
	for _i in range(6):
		var pre: Button = _theme.make_button("", 11, false, "silk")
		pre.focus_mode = Control.FOCUS_NONE
		pre.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		pre.alignment = HORIZONTAL_ALIGNMENT_LEFT
		pre.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		pre.mouse_filter = Control.MOUSE_FILTER_PASS
		pre.visible = false
		pre.pressed.connect(func() -> void:
			selected_quest_id = int(pre.get_meta("qid", 0))
			refresh()
		)
		list_vbox.add_child(pre)
		_card_pool.append(pre)

	apply_layout()


func open_panel(preferred_tab: String = "") -> void:
	if preferred_tab != "":
		active_tab = preferred_tab
	visible = true
	move_to_front()
	apply_layout()
	refresh()


func toggle_open() -> void:
	if visible:
		close_panel()
	else:
		open_panel()


func close_panel() -> void:
	visible = false
	closed.emit()


func apply_layout() -> void:
	if panel == null:
		return
	var vp: Vector2 = get_viewport().get_visible_rect().size
	if vp.x <= 10.0 or vp.y <= 10.0:
		return
	var is_cmp := vp.x <= 860.0 or vp.y <= 440.0
	var w: float = clampf(vp.x - (20.0 if is_cmp else 180.0), 480.0, 980.0)
	var h: float = clampf(vp.y - (20.0 if is_cmp else 130.0), 290.0, 560.0)
	var pos := Vector2(maxf(4.0, (vp.x - w) * 0.5), maxf(4.0, (vp.y - h) * 0.5))
	if _custom_pos.x >= 0.0:
		pos = Vector2(clampf(_custom_pos.x, 4.0, maxf(4.0, vp.x - w - 4.0)), clampf(_custom_pos.y, 4.0, maxf(4.0, vp.y - h - 4.0)))
	panel.anchor_left = 0.0
	panel.anchor_right = 0.0
	panel.anchor_top = 0.0
	panel.anchor_bottom = 0.0
	panel.offset_left = pos.x
	panel.offset_top = pos.y
	panel.offset_right = pos.x + w
	panel.offset_bottom = pos.y + h


func _stars(n: int) -> String:
	var c := clampi(n, 1, 9)
	return "★".repeat(mini(c, 5)) + ("+%d" % (c - 5) if c > 5 else "")


func refresh() -> void:
	if sim == null or not visible:
		return
	var bg_col: Color = _theme.role("ui_background")
	var panel_col: Color = _theme.role("ui_panel")
	var hi_col: Color = _theme.role("ui_highlight")
	var text_col: Color = _theme.role("ui_text")
	var dim_col: Color = _theme.role("ui_text_dim")
	var danger_col: Color = _theme.role("ui_danger")
	_theme.set_panel_bg(panel, Color(bg_col.r, bg_col.g, bg_col.b, 0.97), hi_col)
	title_lbl.add_theme_color_override("font_color", hi_col)
	tally_badge.add_theme_color_override("font_color", Color.html("#f2c85b"))
	feedback_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8"))

	var raw: String = sim.bulletin_board_json(active_tab)
	var style_key := "%d|%s" % [int(_theme.font_scale_idx), str(bg_col)]
	if (raw + "|" + style_key) == _last_raw and active_tab == _last_tab and selected_quest_id == _last_sel:
		return
	var parsed: Variant = JSON.parse_string(raw)
	if not (parsed is Dictionary) or not bool(parsed.get("ok", false)):
		return
	_last_raw = raw + "|" + style_key
	_last_tab = active_tab

	var bj: Dictionary = parsed.get("biaoju", {}) if parsed.get("biaoju", null) is Dictionary else {}
	var next_t: Variant = bj.get("next_threshold", null)
	var t_prog := "%d/%d" % [int(bj.get("tally_merit", 0)), int(next_t)] if next_t != null else "%d MAX" % int(bj.get("tally_merit", 0))
	tally_badge.text = "Biaoju: %s (%s) · Won %d" % [str(bj.get("rank_label", "Iron Tally")), t_prog, int(bj.get("escorts_completed", 0))]

	var ae: Variant = bj.get("active_escort", null)
	if ae is Dictionary:
		cart_bar_box.visible = true
		var chp := int(ae.get("cart_hp", 0))
		var cmhp := maxi(1, int(ae.get("cart_max_hp", 1)))
		var mode_s := "AMBUSH WAVE %d/%d" % [int(ae.get("wave", 1)), int(ae.get("total_waves", 2))] if bool(ae.get("in_skirmish", false)) else ("Ambush Repelled!" if bool(ae.get("ambush_resolved", false)) else "En Route -> %s" % str(ae.get("dest_name", "")))
		cart_lbl.text = "Spirit-Ox Caravan Cart: %d/%d HP  ·  %s" % [chp, cmhp, mode_s]
		cart_lbl.add_theme_color_override("font_color", Color.html("#7cc48f") if chp * 100 >= cmhp * 75 else danger_col)
		cart_bar.max_value = float(cmhp)
		cart_bar.value = float(chp)
	else:
		cart_bar_box.visible = false

	for tid in tab_btns.keys():
		_theme.restyle_button(tab_btns[tid], bg_col, panel_col, hi_col, text_col, dim_col, tid == active_tab, 11)

	_contracts_cache = parsed.get("contracts", []) if parsed.get("contracts", null) is Array else []

	if _contracts_cache.is_empty():
		_last_sel = selected_quest_id
		for pb in _card_pool:
			pb.visible = false
		empty_lbl.visible = true
		empty_lbl.add_theme_color_override("font_color", dim_col)
		_render_detail({}, bg_col, panel_col, hi_col, text_col, dim_col, danger_col)
		return

	empty_lbl.visible = false
	var selected: Dictionary = {}
	for item in _contracts_cache:
		if item is Dictionary and int(item.get("id", -1)) == selected_quest_id:
			selected = item
			break
	if selected.is_empty() and _contracts_cache[0] is Dictionary:
		selected = _contracts_cache[0]
		selected_quest_id = int(selected.get("id", 0))

	var used := 0
	var added_new := false
	for raw_q in _contracts_cache:
		if not (raw_q is Dictionary):
			continue
		var q: Dictionary = raw_q
		var qid := int(q.get("id", 0))
		var is_sel := (qid == selected_quest_id)
		var st := str(q.get("status", "available"))
		var card: Button
		if used < _card_pool.size():
			card = _card_pool[used]
		else:
			card = _theme.make_button("", 11, false, "silk")
			card.focus_mode = Control.FOCUS_NONE
			card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			card.alignment = HORIZONTAL_ALIGNMENT_LEFT
			card.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			card.mouse_filter = Control.MOUSE_FILTER_PASS
			card.pressed.connect(func() -> void:
				selected_quest_id = int(card.get_meta("qid", 0))
				refresh()
			)
			list_vbox.add_child(card)
			_card_pool.append(card)
			added_new = true
		used += 1
		card.visible = true
		card.set_meta("qid", qid)
		var coords_s := " [%d,%d]" % [int(q.get("target_x", 0)), int(q.get("target_y", 0))] if bool(q.get("has_coords", false)) else ""
		var badge := "READY" if st == "completed" else ("ACTIVE" if st == "active" else ("DONE" if st == "claimed" else "POSTED"))
		var bj_tag := "[BIAOJU] " if bool(q.get("is_biaoju", false)) else ""
		card.text = "%s[%s] %s%s\n%s · %s · %d/%d" % [
			bj_tag, _stars(int(q.get("star_rating", 1))), str(q.get("title", "Contract")), coords_s,
			badge, str(q.get("stream_label", "")), int(q.get("progress", 0)), int(q.get("target_count", 1)),
		]
		var border := hi_col if (is_sel or st == "completed") else (Color.html("#7cc48f") if st == "active" else Color(dim_col.r, dim_col.g, dim_col.b, 0.55))
		_theme.restyle_button(card, bg_col, panel_col, border, text_col, dim_col, is_sel, 11)
	for i in range(used, _card_pool.size()):
		_card_pool[i].visible = false
	var _unused_added := added_new
	_last_sel = selected_quest_id
	_render_detail(selected, bg_col, panel_col, hi_col, text_col, dim_col, danger_col)


func _render_detail(q: Dictionary, bg_col: Color, panel_col: Color, hi_col: Color, text_col: Color, dim_col: Color, danger_col: Color) -> void:
	for c in detail_actions.get_children():
		detail_actions.remove_child(c)
		c.queue_free()
	if q.is_empty():
		detail_title.text = "Select a Notice or Commission"
		detail_title.add_theme_color_override("font_color", dim_col)
		detail_meta.text = ""
		detail_desc.text = "Walk beside a physical town bulletin board, sect task stele, teahouse rumor table, or Biaoju desk (use Backspace POI Finder to auto-walk right to one!)."
		detail_desc.add_theme_color_override("font_color", text_col)
		detail_rewards.text = ""
		return

	var qid := int(q.get("id", 0))
	var st := str(q.get("status", "available"))
	detail_title.text = "[%s] %s" % [_stars(int(q.get("star_rating", 1))), str(q.get("title", "Contract"))]
	detail_title.add_theme_color_override("font_color", hi_col)

	var coord_s := "%s [%d,%d]" % [str(q.get("target_site_name", "Target")), int(q.get("target_x", 0)), int(q.get("target_y", 0))] if bool(q.get("has_coords", false)) else "Open / Local"
	var dl_s := (" · Deadline: %dd left" % int(q.get("days_left", 0))) if q.get("deadline_day", null) != null else ""
	detail_meta.text = "%s · Issuer: %s\nLocation: %s%s\nProgress: %d/%d (%s)" % [
		str(q.get("stream_label", "")), str(q.get("issuer_label", "")),
		coord_s, dl_s, int(q.get("progress", 0)), int(q.get("target_count", 1)), st.to_upper(),
	]
	detail_meta.add_theme_color_override("font_color", dim_col)
	detail_desc.text = str(q.get("description", ""))
	detail_desc.add_theme_color_override("font_color", text_col)
	detail_rewards.text = "Rewards: %dc · %d Spirit Stones · %d Merit · +%d Rep%s" % [
		int(q.get("reward_copper", 0)), int(q.get("reward_stones", 0)),
		int(q.get("reward_merit", 0)), int(q.get("reward_rep", 0)),
		"\nBiaoju Pristine Bonus: +50% Spirit Stones if Spirit-Ox Cart >75% HP" if bool(q.get("is_biaoju", false)) else "",
	]
	detail_rewards.add_theme_color_override("font_color", Color.html("#f2c85b"))

	if st == "available":
		var ab: Button = _theme.make_button("★ Accept Contract", 12, true, "silk")
		ab.focus_mode = Control.FOCUS_NONE
		ab.pressed.connect(func() -> void: _act("accept", qid, ""))
		_theme.restyle_button(ab, bg_col, panel_col, hi_col, text_col, dim_col, true, 12)
		detail_actions.add_child(ab)
	elif st == "completed":
		var cb: Button = _theme.make_button("★ Claim Reward", 12, true, "silk")
		cb.focus_mode = Control.FOCUS_NONE
		cb.pressed.connect(func() -> void: _act("claim", qid, ""))
		_theme.restyle_button(cb, bg_col, panel_col, Color.html("#7cc48f"), text_col, dim_col, true, 12)
		detail_actions.add_child(cb)

	if bool(q.get("has_coords", false)) and st != "claimed":
		var pin_lbl := "Unpin from Atlas" if bool(q.get("pinned_on_atlas", false)) else "Pin & View on Atlas"
		var pb: Button = _theme.make_button(pin_lbl, 11, false, "silk")
		pb.focus_mode = Control.FOCUS_NONE
		pb.pressed.connect(func() -> void:
			var was_pinned := bool(q.get("pinned_on_atlas", false))
			_act("toggle_pin", qid, "")
			if not was_pinned:
				close_panel()
				atlas_requested.emit()
		)
		_theme.restyle_button(pb, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)
		detail_actions.add_child(pb)

	if st in ["available", "active"] and str(q.get("stream_label", "")) != "Sect Entrance Trial":
		var db: Button = _theme.make_button("Abandon", 11, false, "silk")
		db.focus_mode = Control.FOCUS_NONE
		db.pressed.connect(func() -> void: _act("abandon", qid, ""))
		_theme.restyle_button(db, bg_col, panel_col, danger_col, text_col, dim_col, false, 11)
		detail_actions.add_child(db)


func _act(act: String, qid: int, arg: String) -> void:
	if sim == null:
		return
	var raw: String = sim.bulletin_board_action(act, qid, arg)
	var parsed: Variant = JSON.parse_string(raw)
	if parsed is Dictionary:
		var ok := bool(parsed.get("ok", false))
		feedback_lbl.text = str(parsed.get("message", ""))
		feedback_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8") if ok else Color.html("#ff9e96"))
		action_performed.emit(parsed)
	refresh()


func _on_drag_input(ev: InputEvent) -> void:
	if ev is InputEventMouseButton and ev.button_index == MOUSE_BUTTON_LEFT and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
		if ev.pressed:
			_dragging = true
			_drag_offset = ev.global_position - panel.position
		else:
			_dragging = false
	elif ev is InputEventMouseMotion and _dragging and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
		_custom_pos = ev.global_position - _drag_offset
		apply_layout()
	elif ev is InputEventScreenTouch and ev.index == 0:
		if ev.pressed:
			_dragging = true
			_drag_offset = ev.position - panel.position
		else:
			_dragging = false
	elif ev is InputEventScreenDrag and _dragging and ev.index == 0:
		_custom_pos = panel.position + ev.relative
		apply_layout()
		get_viewport().set_input_as_handled()
