extends Control
class_name CrimeJusticeUI
## Phase 4 (v0.5.30): Adaptive Pocket-Casing & Pickpocketing drawer,
## 4-Choice Arrest Confrontation modal, and Yamen Brig Cell Control card.
## Zero game rules live here; all odds, rolls, warrants & penalties come from Rust sim_core.

signal state_changed(msg: String)
signal closed()

var ui_theme
var sim: XianluSim

var panel: Panel
var title_lbl: Label
var sub_lbl: Label
var banner_lbl: Label
var portrait_rect: TextureRect
var _portrait_cache: Array = []
var target_name_lbl: Label
var target_meta_lbl: Label
var factors_flow: HFlowContainer
var body_scroll: ScrollContainer
var body_vbox: VBoxContainer
var footer_note_lbl: Label
var action_box: HFlowContainer
var close_btn: Button

var mode: String = ""  # "" | "pocket" | "arrest" | "brig"
var _npc_sid: int = 0
var _last_portrait_sid: int = -1
var _last_hud: Dictionary = {}
var _last_key: String = ""
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1.0, -1.0)


func setup(p_theme, p_sim: XianluSim) -> void:
	ui_theme = p_theme
	sim = p_sim
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)
	z_index = 46
	visible = false
	_build_ui()


func _build_ui() -> void:
	panel = ui_theme.make_fixed_panel(10, true, "obsidian")
	var sb := panel.get_theme_stylebox("panel") as StyleBoxFlat
	if sb != null:
		sb.bg_color = Color(0.05, 0.07, 0.11, 0.96)
	panel.mouse_filter = Control.MOUSE_FILTER_STOP
	panel.clip_contents = true
	add_child(panel)

	var root := VBoxContainer.new()
	root.anchor_left = 0.0
	root.anchor_top = 0.0
	root.anchor_right = 1.0
	root.anchor_bottom = 1.0
	root.offset_left = 10.0
	root.offset_top = 8.0
	root.offset_right = -10.0
	root.offset_bottom = -8.0
	root.add_theme_constant_override("separation", 6)
	panel.add_child(root)

	# Draggable Header
	var hdr := HBoxContainer.new()
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.gui_input.connect(_on_hdr_input)
	hdr.add_theme_constant_override("separation", 6)
	root.add_child(hdr)

	title_lbl = ui_theme.make_label(13)
	title_lbl.text = ui_theme.with_drag_grip("Jianghu Law & Shadows")
	title_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	title_lbl.add_theme_color_override("font_color", Color.html("#e6c36a"))
	hdr.add_child(title_lbl)

	sub_lbl = ui_theme.make_label(10)
	sub_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	sub_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	sub_lbl.add_theme_color_override("font_color", Color.html("#58d2ec"))
	hdr.add_child(sub_lbl)

	close_btn = ui_theme.make_button("✕ Close", 11, false, "obsidian")
	close_btn.focus_mode = Control.FOCUS_NONE
	close_btn.pressed.connect(close_panel)
	hdr.add_child(close_btn)

	banner_lbl = ui_theme.make_label(10)
	banner_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	banner_lbl.visible = false
	banner_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8"))
	root.add_child(banner_lbl)

	# Split body: Left Portrait/Meta Card | Right Scrollable List + Actions
	var split := HBoxContainer.new()
	split.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	split.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_theme_constant_override("separation", 8)
	root.add_child(split)

	var left_card: PanelContainer = ui_theme.make_card("obsidian", 8, 8)
	left_card.custom_minimum_size = Vector2(180, 0)
	left_card.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_child(left_card)
	var lv := VBoxContainer.new()
	lv.add_theme_constant_override("separation", 4)
	left_card.add_child(lv)

	var pw := CenterContainer.new()
	lv.add_child(pw)
	var pf: PanelContainer = ui_theme.make_card("obsidian", 4, 4)
	pw.add_child(pf)
	portrait_rect = TextureRect.new()
	portrait_rect.custom_minimum_size = Vector2(88, 88)
	portrait_rect.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	portrait_rect.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	portrait_rect.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	pf.add_child(portrait_rect)

	target_name_lbl = ui_theme.make_label(12)
	target_name_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	target_name_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	target_name_lbl.add_theme_color_override("font_color", Color.html("#e6c36a"))
	lv.add_child(target_name_lbl)

	target_meta_lbl = ui_theme.make_label(10)
	target_meta_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	target_meta_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	target_meta_lbl.add_theme_color_override("font_color", Color.html("#a9c0c9"))
	lv.add_child(target_meta_lbl)

	var right_col := VBoxContainer.new()
	right_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_col.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_col.add_theme_constant_override("separation", 5)
	split.add_child(right_col)

	factors_flow = HFlowContainer.new()
	factors_flow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	factors_flow.add_theme_constant_override("h_separation", 4)
	factors_flow.add_theme_constant_override("v_separation", 3)
	right_col.add_child(factors_flow)

	body_scroll = ScrollContainer.new()
	body_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	body_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(body_scroll)
	right_col.add_child(body_scroll)
	body_vbox = VBoxContainer.new()
	body_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	body_vbox.add_theme_constant_override("separation", 4)
	body_scroll.add_child(body_vbox)

	footer_note_lbl = ui_theme.make_label(9)
	footer_note_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	footer_note_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	footer_note_lbl.add_theme_color_override("font_color", Color.html("#a9c0c9"))
	footer_note_lbl.visible = false
	right_col.add_child(footer_note_lbl)

	action_box = HFlowContainer.new()
	action_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	action_box.add_theme_constant_override("h_separation", 6)
	action_box.add_theme_constant_override("v_separation", 4)
	right_col.add_child(action_box)

	apply_layout()


func open_pocket_casing(p_npc_sid: int) -> void:
	if sim == null:
		return
	mode = "pocket"
	_npc_sid = p_npc_sid
	_last_portrait_sid = -1
	_last_key = ""
	banner_lbl.visible = false
	var raw: String = sim.open_pocket_casing_json(p_npc_sid)
	var parsed: Variant = JSON.parse_string(raw)
	if parsed is Dictionary and bool(parsed.get("ok", false)):
		visible = true
		panel.move_to_front()
		apply_layout()
		_render_pocket(parsed)
	else:
		var msg := "Cannot reach target's pockets."
		if parsed is Dictionary:
			msg = str(parsed.get("message", msg))
		_set_banner(msg, true)
		visible = true
		panel.move_to_front()
		apply_layout()


func open_brig_panel() -> void:
	mode = "brig"
	_last_key = ""
	banner_lbl.visible = false
	visible = true
	panel.move_to_front()
	apply_layout()
	sync_from_hud()


func close_panel() -> void:
	if mode == "arrest" and bool(_last_hud.get("has_pending_arrest", false)):
		# Arrest confrontation must be answered (Pay / Bribe / Surrender / Resist).
		_set_banner("Choose how to answer the Constable: Pay Fine, Bribe, Surrender, or Resist!", true)
		return
	mode = ""
	visible = false
	closed.emit()


func apply_layout() -> void:
	if panel == null:
		return
	var vp := get_viewport().get_visible_rect().size
	var is_cmp := vp.x <= 860.0 or vp.y <= 440.0
	var w: float = clampf(vp.x - (18.0 if is_cmp else 220.0), 480.0, 860.0)
	var h: float = clampf(vp.y - (20.0 if is_cmp else 160.0), 290.0, 480.0)
	panel.custom_minimum_size = Vector2(w, h)
	panel.size = Vector2(w, h)
	portrait_rect.custom_minimum_size = Vector2(64, 64) if is_cmp else Vector2(88, 88)
	if _custom_pos.x < 0.0:
		panel.position = Vector2(maxf(4.0, (vp.x - w) * 0.5), maxf(4.0, (vp.y - h) * 0.5))
	else:
		panel.position = Vector2(clampf(_custom_pos.x, 2.0, maxf(2.0, vp.x - w)), clampf(_custom_pos.y, 2.0, maxf(2.0, vp.y - h)))


func sync_from_hud() -> Dictionary:
	if sim == null:
		return {}
	var raw: String = sim.crime_hud_json()
	var parsed: Variant = JSON.parse_string(raw)
	if not (parsed is Dictionary):
		return {}
	return sync_from_hud_data(parsed)


func sync_from_hud_data(parsed: Dictionary) -> Dictionary:
	if sim == null:
		return {}
	_last_hud = parsed

	var pending_req: String = str(parsed.get("pending_ui_request", ""))
	if pending_req != "" and sim.has_method("take_crime_ui_request"):
		pending_req = sim.take_crime_ui_request()
	if pending_req.begins_with("pocket:"):
		var psid := int(pending_req.trim_prefix("pocket:"))
		if psid > 0:
			open_pocket_casing(psid)

	if bool(parsed.get("has_pending_arrest", false)):
		mode = "arrest"
		visible = true
		panel.move_to_front()
		apply_layout()
		_render_arrest(parsed.get("pending_arrest", {}))
		return parsed

	if mode == "arrest":
		mode = ""
		visible = false
	elif mode == "brig" and visible:
		if not bool(parsed.get("in_brig", false)):
			mode = ""
			visible = false
		else:
			_render_brig(parsed)
	elif mode == "pocket" and visible:
		var praw: String = sim.pocket_casing_json(_npc_sid)
		var pparsed: Variant = JSON.parse_string(praw)
		if pparsed is Dictionary and bool(pparsed.get("ok", false)):
			_render_pocket(pparsed)
	return parsed


func _set_banner(msg: String, is_err: bool = false) -> void:
	banner_lbl.text = msg
	banner_lbl.visible = msg.strip_edges() != ""
	banner_lbl.add_theme_color_override("font_color", Color.html("#f07f73") if is_err else Color.html("#8ee8c8"))


func _clear_children(node: Node) -> void:
	for c in node.get_children():
		node.remove_child(c)
		c.queue_free()


func _update_portrait(psid: int) -> void:
	if psid <= 0:
		portrait_rect.visible = false
		return
	if psid == _last_portrait_sid:
		return
	_last_portrait_sid = psid
	var rgba: PackedByteArray = sim.entity_portrait_rgba(psid)
	portrait_rect.visible = rgba.size() == 96 * 96 * 4
	if portrait_rect.visible:
		ui_theme.update_rgba_texture(portrait_rect, _portrait_cache, 96, 96, rgba)


func _add_chip(text: String, color_hex: String) -> void:
	var p: PanelContainer = ui_theme.make_card("obsidian", 6, 4)
	var l: Label = ui_theme.make_label(9)
	l.autowrap_mode = TextServer.AUTOWRAP_OFF
	l.text = text
	l.add_theme_color_override("font_color", Color.html(color_hex))
	p.add_child(l)
	factors_flow.add_child(p)


func _render_pocket(d: Dictionary) -> void:
	var key := JSON.stringify(d)
	if key == _last_key:
		return
	_last_key = key

	title_lbl.text = ui_theme.with_drag_grip("Sleeve & Pocket Casing")
	var alert_lv := int(d.get("alert_level", 0))
	sub_lbl.text = "Alert Lv.%d: %s" % [alert_lv, str(d.get("alert_label", "Calm"))]
	close_btn.disabled = false

	var nsid := int(d.get("npc_sid", _npc_sid))
	_update_portrait(nsid)
	target_name_lbl.text = str(d.get("npc_name", "Mark"))
	var can_reach := bool(d.get("can_reach", false))
	target_meta_lbl.text = "%s\nVigilance Lv.%d\n%s" % [
		str(d.get("realm_name", "Mortal")),
		int(d.get("vigilance_lv", 0)),
		"✓ Within Sleeve Reach" if can_reach else "⚠ Step Adjacent to Steal",
	]

	_clear_children(factors_flow)
	for f in d.get("factors", []):
		var fs := str(f)
		var col := "#8ee8c8" if fs.contains("(+") else ("#f07f73" if fs.contains("(-") else "#a9c0c9")
		_add_chip(fs, col)

	_clear_children(body_vbox)
	var entries: Array = d.get("entries", [])
	if entries.is_empty():
		var empty_l: Label = ui_theme.make_label(11)
		empty_l.text = "Their pockets appear completely empty."
		body_vbox.add_child(empty_l)
	else:
		for e in entries:
			var card: PanelContainer = ui_theme.make_card("obsidian", 8, 6)
			card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			var row := HBoxContainer.new()
			row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			row.add_theme_constant_override("separation", 6)
			card.add_child(row)

			var info := VBoxContainer.new()
			info.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			info.add_theme_constant_override("separation", 1)
			row.add_child(info)

			var is_ring := bool(e.get("is_ring", false))
			var is_key := bool(e.get("is_key_or_token", false))
			var prefix := "💍 " if is_ring else ("🗝 " if is_key else ("🪙 " if bool(e.get("is_coin", false)) else "• "))
			var nl: Label = ui_theme.make_label(11)
			nl.text = prefix + str(e.get("name", "Item"))
			nl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			nl.add_theme_color_override("font_color", Color.html("#f2da8c") if is_ring else (Color.html("#58d2ec") if is_key else Color.html("#f4f1ea")))
			info.add_child(nl)

			var meta: Label = ui_theme.make_label(9)
			meta.text = "%s · %.1f wt · est. %dc" % [
				str(e.get("category", "")),
				float(e.get("weight", 0.0)),
				int(e.get("est_value", 0)),
			]
			meta.add_theme_color_override("font_color", Color.html("#a9c0c9"))
			info.add_child(meta)

			var pct := int(e.get("chance_pct", 5))
			var odds_lbl: Label = ui_theme.make_label(12)
			odds_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
			odds_lbl.text = "%d%%" % pct
			odds_lbl.custom_minimum_size = Vector2(44, 0)
			odds_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
			var ocol := "#59c9a5" if pct >= 65 else ("#e6c36a" if pct >= 35 else "#f07f73")
			odds_lbl.add_theme_color_override("font_color", Color.html(ocol))
			row.add_child(odds_lbl)

			var isid := int(e.get("item_sid", 0))
			var steal_b: Button = ui_theme.make_button("Steal", 10, pct >= 45, "obsidian")
			steal_b.set_meta("tut_id", "btn:pickpocket_first")
			steal_b.focus_mode = Control.FOCUS_NONE
			steal_b.disabled = not can_reach
			steal_b.pressed.connect(func() -> void: _do_crime_act("pickpocket_slot", nsid, isid))
			row.add_child(steal_b)

			body_vbox.add_child(card)

	var plantable: Array = d.get("plantable_items", [])
	var phdr: Label = ui_theme.make_label(10)
	phdr.text = "Reverse-Pickpocket: Plant Item (Hot-Potato Framing)"
	phdr.add_theme_color_override("font_color", Color.html("#f2a66b"))
	body_vbox.add_child(phdr)
	if plantable.is_empty():
		var pempty: Label = ui_theme.make_label(9)
		pempty.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		pempty.text = "(Carry unlocked [Stolen] or counterfeit items to slip into their sleeve.)"
		pempty.add_theme_color_override("font_color", Color.html("#a9c0c9"))
		body_vbox.add_child(pempty)
	else:
		for pit in plantable:
			if not (pit is Dictionary):
				continue
			var pcard: PanelContainer = ui_theme.make_card("obsidian", 8, 5)
			pcard.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			var prow := HBoxContainer.new()
			prow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			prow.add_theme_constant_override("separation", 6)
			pcard.add_child(prow)
			var hot := bool(pit.get("is_hot", false))
			var pnl: Label = ui_theme.make_label(10)
			pnl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			pnl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			pnl.text = ("%s%s" % ["[HOT] " if hot else "", str(pit.get("name", "Item"))])
			pnl.add_theme_color_override("font_color", Color.html("#f07f73") if hot else Color.html("#f4f1ea"))
			prow.add_child(pnl)
			var pisid := int(pit.get("item_sid", 0))
			var pb: Button = ui_theme.make_button("Plant", 10, hot, "obsidian")
			pb.set_meta("tut_id", "btn:plant_first")
			pb.focus_mode = Control.FOCUS_NONE
			pb.disabled = not can_reach
			pb.pressed.connect(func() -> void: _do_crime_act("plant_slot", nsid, pisid))
			prow.add_child(pb)
			body_vbox.add_child(pcard)

	_clear_children(action_box)
	action_box.visible = false
	footer_note_lbl.text = "Stolen items carry [STOLEN] heat until laundered by a Shadow Broker / Beggar fence or reforged at an anvil."
	footer_note_lbl.visible = true


func _render_arrest(a: Dictionary) -> void:
	var key := "arrest:" + JSON.stringify(a)
	if key == _last_key:
		return
	_last_key = key

	title_lbl.text = ui_theme.with_drag_grip("⚖ Yamen Arrest Confrontation")
	sub_lbl.text = str(a.get("guard_tier_label", "Constable"))
	close_btn.disabled = true

	var gsid := int(a.get("guard_sid", 0))
	_update_portrait(gsid)
	target_name_lbl.text = str(a.get("guard_name", "Constable"))
	var pierce_txt := "\n⚠ Truth-Seeing Compass PIERCED your disguise!" if bool(a.get("compass_pierced_mask", false)) else ""
	target_meta_lbl.text = "Faction: %s\nBounty: %dc\nStolen Items: %d%s" % [
		str(a.get("faction", "")).replace("_", " ").capitalize(),
		int(a.get("bounty_copper", 0)),
		int(a.get("stolen_count", 0)),
		pierce_txt,
	]

	_clear_children(factors_flow)
	_add_chip("Charges:", "#f2da8c")
	for ch in a.get("charges", []):
		_add_chip(str(ch), "#f07f73")

	_clear_children(body_vbox)
	var quote: Label = ui_theme.make_label(11)
	quote.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	quote.text = "\"Halt by authority of the Six-Doors & Law Hall! Settle your debt cleanly, come quietly to the brig, or face martial arrest.\""
	quote.add_theme_color_override("font_color", Color.html("#f4f1ea"))
	body_vbox.add_child(quote)

	var detail: Label = ui_theme.make_label(10)
	detail.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	detail.text = "• Pay 2× Fine (%dc) & forfeit local [Stolen] items to clear your warrant immediately.\n• Attempt Bribe (%dc, %d%% chance) to keep your contraband and walk.\n• Surrender to Local Brig (%d-day sentence, Serve Sentence legally OR break out!).\n• Resist Arrest, escalates to Lv 3 Martial Lockdown (!!) and hostile guards." % [
		int(a.get("fine_copper", 30)),
		int(a.get("bribe_copper", 25)),
		int(a.get("bribe_chance_pct", 50)),
		int(a.get("sentence_days", 2)),
	]
	detail.add_theme_color_override("font_color", Color.html("#a9c0c9"))
	body_vbox.add_child(detail)

	_clear_children(action_box)
	footer_note_lbl.visible = false
	action_box.visible = true
	var b_fine: Button = ui_theme.make_button("Pay %dc Fine" % int(a.get("fine_copper", 30)), 11, true, "obsidian")
	b_fine.focus_mode = Control.FOCUS_NONE
	b_fine.pressed.connect(func() -> void: _do_crime_act("arrest_pay_fine", 0, 0))
	action_box.add_child(b_fine)

	var b_bribe: Button = ui_theme.make_button("Bribe %dc (%d%%)" % [int(a.get("bribe_copper", 25)), int(a.get("bribe_chance_pct", 50))], 11, false, "obsidian")
	b_bribe.focus_mode = Control.FOCUS_NONE
	b_bribe.pressed.connect(func() -> void: _do_crime_act("arrest_bribe", 0, 0))
	action_box.add_child(b_bribe)

	var b_brig: Button = ui_theme.make_button("Surrender (%dd Brig)" % int(a.get("sentence_days", 2)), 11, false, "obsidian")
	b_brig.focus_mode = Control.FOCUS_NONE
	b_brig.pressed.connect(func() -> void: _do_crime_act("arrest_surrender", 0, 0))
	action_box.add_child(b_brig)

	var b_res: Button = ui_theme.make_button("⚔ Resist Arrest", 11, false, "obsidian")
	b_res.focus_mode = Control.FOCUS_NONE
	b_res.add_theme_color_override("font_color", Color.html("#f07f73"))
	b_res.pressed.connect(func() -> void: _do_crime_act("arrest_resist", 0, 0))
	action_box.add_child(b_res)


func _render_brig(h: Dictionary) -> void:
	var key := "brig:" + JSON.stringify(h)
	if key == _last_key:
		return
	_last_key = key

	title_lbl.text = ui_theme.with_drag_grip("[Brig] Settlement Yamen Brig")
	sub_lbl.text = "Sentence: %d Day(s)" % int(h.get("sentence_days", 2))
	close_btn.disabled = false
	_update_portrait(0)
	target_name_lbl.text = "Meridians Sealed"
	target_meta_lbl.text = "Sealing Needles: %d\nMaster Key: %s" % [
		int(h.get("seal_layers", 0)),
		"YES" if bool(h.get("has_master_key", false)) else "No",
	]

	_clear_children(factors_flow)
	_add_chip("Confiscated gear rests outside cell bars.", "#e6c36a")

	_clear_children(body_vbox)
	var txt: Label = ui_theme.make_label(11)
	txt.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	txt.text = "Choose a peaceful release or attempt a daring jailbreak:\n• Serve Sentence fast-forwards time, clears your warrant & returns legal items (forfeiting [Stolen] evidence).\n• Master Key / Pick Lock opens the cell silently so you can reclaim ALL items, including contraband!\n• Smash Bars is loud and turns the jailer hostile."
	body_vbox.add_child(txt)

	_clear_children(action_box)
	footer_note_lbl.visible = false
	action_box.visible = true
	var b_serve: Button = ui_theme.make_button("⏳ Serve %dd Sentence" % int(h.get("sentence_days", 2)), 11, true, "obsidian")
	b_serve.focus_mode = Control.FOCUS_NONE
	b_serve.pressed.connect(func() -> void: _do_crime_act("serve_sentence", 0, 0))
	action_box.add_child(b_serve)

	var b_key: Button = ui_theme.make_button("🗝 Master Key", 11, bool(h.get("has_master_key", false)), "obsidian")
	b_key.focus_mode = Control.FOCUS_NONE
	b_key.disabled = not bool(h.get("has_master_key", false))
	b_key.pressed.connect(func() -> void: _do_crime_act("use_master_key", 0, 0))
	action_box.add_child(b_key)

	var b_pick: Button = ui_theme.make_button("Pick Lock", 11, false, "obsidian")
	b_pick.focus_mode = Control.FOCUS_NONE
	b_pick.pressed.connect(func() -> void: _do_crime_act("brig_pick_lock", 0, 0))
	action_box.add_child(b_pick)

	var b_smash: Button = ui_theme.make_button("Smash Bars", 11, false, "obsidian")
	b_smash.focus_mode = Control.FOCUS_NONE
	b_smash.pressed.connect(func() -> void: _do_crime_act("brig_smash", 0, 0))
	action_box.add_child(b_smash)

	var cm_name := str(h.get("cellmate_name", ""))
	if cm_name != "" and not bool(h.get("cellmate_freed", false)):
		var cm_l: Label = ui_theme.make_label(10)
		cm_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		cm_l.text = "Cellmate: %s (shackled beside you)" % cm_name
		cm_l.add_theme_color_override("font_color", Color.html("#f2a66b"))
		body_vbox.add_child(cm_l)
		var b_taunt: Button = ui_theme.make_button("Taunt Cellmate", 10, false, "obsidian")
		b_taunt.focus_mode = Control.FOCUS_NONE
		b_taunt.pressed.connect(func() -> void: _do_crime_act("brig_taunt_cellmate", 0, 0))
		action_box.add_child(b_taunt)
		var b_truce: Button = ui_theme.make_button("Jailhouse Truce", 10, false, "obsidian")
		b_truce.focus_mode = Control.FOCUS_NONE
		b_truce.pressed.connect(func() -> void: _do_crime_act("brig_truce_cellmate", 0, 0))
		action_box.add_child(b_truce)
		var b_riot: Button = ui_theme.make_button("Free Cellmate (Riot!)", 10, true, "obsidian")
		b_riot.focus_mode = Control.FOCUS_NONE
		b_riot.pressed.connect(func() -> void: _do_crime_act("brig_free_cellmate", 0, 0))
		action_box.add_child(b_riot)

	var b_bribe: Button = ui_theme.make_button("Bribe Jailer", 11, false, "obsidian")
	b_bribe.focus_mode = Control.FOCUS_NONE
	b_bribe.pressed.connect(func() -> void: _do_crime_act("brig_bribe", 0, 0))
	action_box.add_child(b_bribe)


func _do_crime_act(act: String, tsid: int, isid: int) -> void:
	if sim == null:
		return
	var raw: String = sim.crime_action_json(act, tsid, isid)
	var parsed: Variant = JSON.parse_string(raw)
	if parsed is Dictionary:
		var ok := bool(parsed.get("ok", false))
		var msg := str(parsed.get("message", ""))
		_set_banner(msg, not ok)
		_last_key = ""
		if ok and act in ["arrest_pay_fine", "arrest_bribe", "arrest_resist", "serve_sentence"]:
			mode = ""
			visible = false
		elif ok and act == "arrest_surrender":
			mode = "brig"
		sync_from_hud()
		state_changed.emit(msg)


func _on_hdr_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		if event.pressed:
			_dragging = true
			_drag_offset = get_global_mouse_position() - panel.global_position
			panel.move_to_front()
		else:
			_dragging = false
	elif event is InputEventMouseMotion and _dragging:
		var vp := get_viewport().get_visible_rect().size
		var np := get_global_mouse_position() - _drag_offset
		_custom_pos = Vector2(
			clampf(np.x, 2.0, maxf(2.0, vp.x - panel.size.x)),
			clampf(np.y, 2.0, maxf(2.0, vp.y - panel.size.y))
		)
		panel.position = _custom_pos
