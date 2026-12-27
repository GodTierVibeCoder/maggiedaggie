extends Control
class_name DialogueStudioUI
## Mood-Reactive Conversational Dialogue Studio with Portrait, Opinion Gauge,
## Branching Lore/Role Topics & Profession Quick-Action Chips (v0.5.20).

signal trade_requested(vendor_sid: int, tab: String)
signal hub_requested(hub_id: String, tab_id: String)
signal pocket_casing_requested(npc_sid: int)
signal action_performed(res: Dictionary)
signal closed()

var ui_theme
var sim: XianluSim
var panel: Panel
var title_lbl: Label
var npc_portrait: TextureRect
var _portrait_cache: Array = []
var npc_name_lbl: Label
var npc_role_lbl: Label
var npc_realm_lbl: Label
var npc_mood_lbl: Label
var npc_mood_bar: ProgressBar
var npc_info_lbl: Label
var left_card: PanelContainer
var topics_scr: ScrollContainer
var thread_scroll: ScrollContainer
var thread_vbox: VBoxContainer
var topics_vbox: VBoxContainer
var chips_row: HFlowContainer

var npc_sid: int = 0
var _last_portrait_sid: int = -1
var _last_data: Dictionary = {}
var _thread_entries: Array = []
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1.0, -1.0)


func setup(p_theme, p_sim: XianluSim) -> void:
	ui_theme = p_theme
	sim = p_sim
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)
	z_index = 41
	visible = false
	_build_ui()


func _build_ui() -> void:
	panel = ui_theme.make_fixed_panel(10, true, "silk")
	panel.mouse_filter = Control.MOUSE_FILTER_STOP
	panel.clip_contents = true
	add_child(panel)

	var root := VBoxContainer.new()
	root.anchor_left = 0.0
	root.anchor_top = 0.0
	root.anchor_right = 1.0
	root.anchor_bottom = 1.0
	root.offset_left = 8.0
	root.offset_top = 8.0
	root.offset_right = -8.0
	root.offset_bottom = -8.0
	root.add_theme_constant_override("separation", 6)
	panel.add_child(root)

	# Draggable Header
	var hdr := HBoxContainer.new()
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.gui_input.connect(_on_hdr_input)
	root.add_child(hdr)

	title_lbl = ui_theme.make_label(13)
	title_lbl.text = ui_theme.with_drag_grip("Conversational Dialogue Studio")
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	title_lbl.add_theme_color_override("font_color", Color.html("#e6c36a"))
	hdr.add_child(title_lbl)

	var close_btn: Button = ui_theme.make_button("✕ Close", 11, false, "silk")
	close_btn.focus_mode = Control.FOCUS_NONE
	close_btn.pressed.connect(close_panel)
	hdr.add_child(close_btn)

	# Split body: Left NPC Portrait Card | Right Thread + Topics + Chips
	var split := HBoxContainer.new()
	split.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_theme_constant_override("separation", 8)
	root.add_child(split)

	left_card = ui_theme.make_card("silk", 8, 8)
	left_card.custom_minimum_size = Vector2(210, 0)
	left_card.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_child(left_card)
	var lv := VBoxContainer.new()
	lv.add_theme_constant_override("separation", 5)
	lv.alignment = BoxContainer.ALIGNMENT_BEGIN
	left_card.add_child(lv)

	var port_wrap := CenterContainer.new()
	lv.add_child(port_wrap)
	var pframe: PanelContainer = ui_theme.make_card("silk", 4, 4)
	port_wrap.add_child(pframe)
	npc_portrait = TextureRect.new()
	npc_portrait.custom_minimum_size = Vector2(96, 96)
	npc_portrait.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	npc_portrait.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	npc_portrait.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	pframe.add_child(npc_portrait)

	npc_name_lbl = ui_theme.make_label(13)
	npc_name_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	npc_name_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	npc_name_lbl.add_theme_color_override("font_color", Color.html("#e6c36a"))
	lv.add_child(npc_name_lbl)

	npc_role_lbl = ui_theme.make_label(10)
	npc_role_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	npc_role_lbl.add_theme_color_override("font_color", Color.html("#59c9a5"))
	lv.add_child(npc_role_lbl)

	npc_realm_lbl = ui_theme.make_label(10)
	npc_realm_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	npc_realm_lbl.add_theme_color_override("font_color", Color.html("#a9c0c9"))
	lv.add_child(npc_realm_lbl)

	npc_mood_lbl = ui_theme.make_label(10)
	lv.add_child(npc_mood_lbl)
	npc_mood_bar = ui_theme.make_bar(Color.html("#59c9a5"), 8, "silk")
	npc_mood_bar.max_value = 100.0
	lv.add_child(npc_mood_bar)

	npc_info_lbl = ui_theme.make_label(10)
	npc_info_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	npc_info_lbl.add_theme_color_override("font_color", Color.html("#a9c0c9"))
	lv.add_child(npc_info_lbl)

	var right_pan: PanelContainer = ui_theme.make_card("silk", 8, 8)
	right_pan.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_pan.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_pan.clip_contents = true
	split.add_child(right_pan)
	var rv := VBoxContainer.new()
	rv.size_flags_vertical = Control.SIZE_EXPAND_FILL
	rv.add_theme_constant_override("separation", 5)
	right_pan.add_child(rv)

	thread_scroll = ScrollContainer.new()
	thread_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	thread_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(thread_scroll)
	rv.add_child(thread_scroll)
	thread_vbox = VBoxContainer.new()
	thread_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	thread_vbox.add_theme_constant_override("separation", 4)
	thread_scroll.add_child(thread_vbox)

	var top_sep: Label = ui_theme.make_label(10)
	top_sep.text = "CONVERSATION TOPICS:"
	top_sep.add_theme_color_override("font_color", Color.html("#e6c36a"))
	rv.add_child(top_sep)

	topics_scr = ScrollContainer.new()
	topics_scr.custom_minimum_size = Vector2(0, 112)
	topics_scr.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(topics_scr)
	rv.add_child(topics_scr)
	topics_vbox = VBoxContainer.new()
	topics_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	topics_vbox.add_theme_constant_override("separation", 3)
	topics_scr.add_child(topics_vbox)

	var chip_sep: Label = ui_theme.make_label(10)
	chip_sep.text = "QUICK ACTIONS:"
	chip_sep.add_theme_color_override("font_color", Color.html("#58d2ec"))
	rv.add_child(chip_sep)

	chips_row = HFlowContainer.new()
	chips_row.add_theme_constant_override("h_separation", 4)
	chips_row.add_theme_constant_override("v_separation", 3)
	rv.add_child(chips_row)

	apply_layout()


func open_for_npc(p_npc_sid: int) -> void:
	npc_sid = p_npc_sid
	_last_portrait_sid = -1
	_thread_entries.clear()
	visible = true
	panel.move_to_front()
	apply_layout()
	refresh()
	if _last_data.get("ok", false):
		_thread_entries.append({"who": "npc", "text": str(_last_data.get("greeting", ""))})
		_render_thread()


func close_panel() -> void:
	visible = false
	closed.emit()


func apply_layout() -> void:
	if panel == null:
		return
	var vp := get_viewport().get_visible_rect().size
	var is_cmp := vp.x <= 860.0 or vp.y <= 440.0
	var w: float = clampf(vp.x - (16.0 if is_cmp else 180.0), 480.0, 960.0)
	var h: float = clampf(vp.y - (16.0 if is_cmp else 120.0), 310.0, 560.0)
	panel.custom_minimum_size = Vector2(w, h)
	panel.size = Vector2(w, h)
	npc_portrait.custom_minimum_size = Vector2(64, 64) if is_cmp else Vector2(96, 96)
	if left_card != null:
		left_card.custom_minimum_size = Vector2(148, 0) if is_cmp else Vector2(210, 0)
	if topics_scr != null:
		topics_scr.custom_minimum_size = Vector2(0, 64 if is_cmp else 112)
	if _custom_pos.x < 0.0:
		panel.position = Vector2(maxf(4.0, (vp.x - w) * 0.5), maxf(4.0, (vp.y - h) * 0.5))
	else:
		panel.position = Vector2(clampf(_custom_pos.x, 2.0, maxf(2.0, vp.x - w)), clampf(_custom_pos.y, 2.0, maxf(2.0, vp.y - h)))


var _last_raw_key := ""


func refresh() -> void:
	if sim == null or not visible:
		return
	var raw: String = sim.dialogue_studio_json(npc_sid)
	var rk := "%d|%d|%s" % [npc_sid, _thread_entries.size(), raw]
	if rk == _last_raw_key:
		return
	var parsed: Variant = JSON.parse_string(raw)
	if not (parsed is Dictionary):
		return
	_last_raw_key = rk
	_last_data = parsed
	if not bool(parsed.get("ok", false)):
		npc_name_lbl.text = str(parsed.get("message", "No one nearby."))
		return
	npc_sid = int(parsed.get("npc_sid", npc_sid))
	npc_name_lbl.text = str(parsed.get("name", "Wayfarer"))
	npc_role_lbl.text = str(parsed.get("role_badge", ""))
	npc_realm_lbl.text = "%s · %s" % [str(parsed.get("realm", "")), str(parsed.get("faction_label", ""))]
	var op := int(parsed.get("opinion", 0))
	npc_mood_lbl.text = "Mood: %s (%+d)" % [str(parsed.get("mood", "Neutral")), op]
	npc_mood_bar.value = float(parsed.get("mood_pct", 50))
	npc_info_lbl.text = str(parsed.get("known_info", ""))

	if npc_sid != _last_portrait_sid:
		_last_portrait_sid = npc_sid
		var rgba: PackedByteArray = sim.entity_portrait_rgba(npc_sid)
		npc_portrait.visible = rgba.size() == 96 * 96 * 4
		if npc_portrait.visible:
			ui_theme.update_rgba_texture(npc_portrait, _portrait_cache, 96, 96, rgba)

	for c in topics_vbox.get_children():
		topics_vbox.remove_child(c)
		c.queue_free()
	var ordered_topics: Array = []
	for t in parsed.get("topics", []):
		if bool(t.get("is_whisper", false)):
			ordered_topics.append(t)
	for t in parsed.get("topics", []):
		if not bool(t.get("is_whisper", false)):
			ordered_topics.append(t)
	for t in ordered_topics:
		var tid := str(t.get("id", ""))
		var is_whisper := bool(t.get("is_whisper", false))
		var prefix := "❖ " if is_whisper else "▸ "
		var b: Button = ui_theme.make_button("%s[%s] %s" % [prefix, str(t.get("tag", "")), str(t.get("label", ""))], 11, false, "silk")
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT
		b.focus_mode = Control.FOCUS_NONE
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		b.custom_minimum_size = Vector2(0, 26)
		if is_whisper:
			b.modulate = Color(1.0, 0.72, 0.75)
			b.add_theme_color_override("font_color", Color.html("#ff6b7a"))
		b.pressed.connect(func() -> void: _do_action("topic", tid))
		topics_vbox.add_child(b)

	for c in chips_row.get_children():
		chips_row.remove_child(c)
		c.queue_free()
	for ch in parsed.get("chips", []):
		var cid := str(ch.get("id", ""))
		var b: Button = ui_theme.make_button(str(ch.get("label", "")), 10, bool(ch.get("accent", false)), "silk")
		b.focus_mode = Control.FOCUS_NONE
		b.custom_minimum_size = Vector2(0, 28)
		b.disabled = bool(ch.get("disabled", false))
		var ch_tip := str(ch.get("tooltip", ""))
		if ch_tip != "":
			b.tooltip_text = ch_tip
		b.pressed.connect(func() -> void: _do_action(cid, ""))
		chips_row.add_child(b)

	_render_thread()


func _render_thread() -> void:
	for c in thread_vbox.get_children():
		thread_vbox.remove_child(c)
		c.queue_free()
	for entry in _thread_entries:
		var is_player := str(entry.get("who", "")) == "player"
		var is_whisper := bool(entry.get("whisper", false))
		var bub: PanelContainer = ui_theme.make_card("silk", 8, 6)
		if is_whisper:
			bub.modulate = Color(1.0, 0.80, 0.82)
		thread_vbox.add_child(bub)
		var lbl: Label = ui_theme.make_label(11)
		lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		lbl.text = ("%s: " % ("You" if is_player else npc_name_lbl.text)) + str(entry.get("text", ""))
		var col: Color = Color.html("#ff7b88") if is_whisper else (Color.html("#8ee8c8") if is_player else ui_theme.role("ui_text"))
		lbl.add_theme_color_override("font_color", col)
		bub.add_child(lbl)
	thread_scroll.call_deferred("set_v_scroll", 999999)


func _do_action(act: String, arg: String) -> void:
	if sim == null:
		return
	var raw: String = sim.dialogue_studio_action(npc_sid, act, arg)
	var parsed: Variant = JSON.parse_string(raw)
	if parsed is Dictionary:
		var pl := str(parsed.get("player_line", ""))
		var msg := str(parsed.get("message", ""))
		if pl != "":
			_thread_entries.append({"who": "player", "text": pl, "whisper": act == "topic" and arg.begins_with("whisper_")})
		if msg != "":
			_thread_entries.append({"who": "npc", "text": msg})
		action_performed.emit(parsed)
		var trade_tab: Variant = parsed.get("open_trade_tab", null)
		if trade_tab is String and trade_tab != "":
			visible = false
			trade_requested.emit(npc_sid, trade_tab)
			return
		var hub_req: Variant = parsed.get("open_hub", null)
		if hub_req is Dictionary:
			visible = false
			hub_requested.emit(str(hub_req.get("hub", "")), str(hub_req.get("tab", "")))
			return
		if act == "pickpocket":
			visible = false
			pocket_casing_requested.emit(npc_sid)
			return
		if act in ["sect_merit", "learn_skill", "give_gift", "settle_warrant", "enter_auction_hall", "exit_auction_hall"]:
			visible = false
			closed.emit()
			return
	refresh()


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
