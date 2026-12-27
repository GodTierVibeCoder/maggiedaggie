class_name WorldSectStudiosUI
extends Control
## Phase 7 (v0.5.30): Split-Pane Visual Studios replacing former 1–9 text modals:
##   1. Sect & Tournament (F6)      , 6 Competing Peaks, Scripture Pavilion, 7-Year Grand Sect Lei-Tai Bracket
##   2. All-Faction War-Table (W)   , All 6 Major, 24 Regional Minor & Custom Sects + 96x96 3-state portraits + Caravans/Sieges
##   3. Imperial Court & Jinshi (I) , Great Qian Dragon-Qi, Princes, Military, Interactive 3-Question Jinshi Palace Exam
##   4. Ecology & Divination (E)    , Beast Tides, 2x2 Yao-King Herald Bosses, Familiar/Flames/Mijing, 6-Line Bagua Hexagram

signal action_performed(res: Dictionary)
signal atlas_spotlight_requested(x: int, y: int, label: String)
signal compendium_requested(cat: int, query: String)
signal closed()

const WorldDepthCardsScript = preload("res://world_depth_cards.gd")

const TAB_DEFS := [
	["sect", "Sect & Tournament (F6)"],
	["wars", "All-Faction War-Table (Shift+W)"],
	["empire", "Imperial Court & Jinshi (Shift+I)"],
	["ecology", "Ecology & Divination (Shift+E)"],
]


class _BaguaHexagramControl:
	extends Control

	var lines: Array = [1, 1, 1, 1, 1, 1]
	var backlash_glow: bool = false

	func _init() -> void:
		custom_minimum_size = Vector2(220, 128)

	func _draw() -> void:
		var w := size.x
		var h := size.y
		draw_rect(Rect2(Vector2.ZERO, size), Color(0.045, 0.06, 0.08, 0.96), true)
		var rim := Color.html("#d45d5d") if backlash_glow else Color.html("#b89a4d")
		draw_rect(Rect2(Vector2.ZERO, size), rim, false, 1.5)
		var bar_w := minf(w - 48.0, 176.0)
		var start_x := (w - bar_w) * 0.5
		var gap := 22.0
		var bar_h := 11.0
		var top_y := (h - (6.0 * bar_h + 5.0 * (gap - bar_h))) * 0.5
		# Draw top-to-bottom (index 5 = top line, index 0 = bottom line).
		for row in range(6):
			var idx := 5 - row
			var val := int(lines[idx]) if idx < lines.size() else 1
			var y := top_y + float(row) * gap
			var col := Color.html("#ff7870") if backlash_glow else (Color.html("#e6c36a") if val == 1 else Color.html("#59c9a5"))
			if val == 1:
				draw_rect(Rect2(start_x, y, bar_w, bar_h), col, true)
			else:
				var seg := (bar_w - 22.0) * 0.5
				draw_rect(Rect2(start_x, y, seg, bar_h), col, true)
				draw_rect(Rect2(start_x + seg + 22.0, y, seg, bar_h), col, true)


var ui_theme
var sim: XianluSim
var is_touch_mode: bool = false
var active_tab: String = "sect"
var top_safe_margin: float = 0.0
var sfx_node: Node = null


func _play_ui_sfx(cue: String) -> void:
	if sfx_node != null and sfx_node.has_method("play_cue"):
		sfx_node.play_cue(cue)
var war_filter: String = "all"
var selected_faction: String = "azure_cloud_sect"

var panel: Panel
var title_lbl: Label
var feedback_lbl: Label
var tab_btns: Dictionary = {}
var content_host: HBoxContainer
var _leader_tex_cache: Array = []
var _last_portrait_slug: String = ""
var _last_raw_key: String = ""
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1.0, -1.0)


func setup(p_theme, p_sim: XianluSim) -> void:
	ui_theme = p_theme
	sim = p_sim
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	z_index = 43
	visible = false
	_build_ui()


func _build_ui() -> void:
	var root_ctrl := Control.new()
	root_ctrl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	root_ctrl.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(root_ctrl)

	panel = ui_theme.make_fixed_panel(10, true, "vermilion")
	panel.mouse_filter = Control.MOUSE_FILTER_STOP
	panel.clip_contents = true
	root_ctrl.add_child(panel)

	var vbox := VBoxContainer.new()
	vbox.anchor_left = 0.0
	vbox.anchor_top = 0.0
	vbox.anchor_right = 1.0
	vbox.anchor_bottom = 1.0
	vbox.offset_left = 10.0
	vbox.offset_top = 8.0
	vbox.offset_right = -10.0
	vbox.offset_bottom = -8.0
	vbox.add_theme_constant_override("separation", 6)
	panel.add_child(vbox)

	# Draggable Header
	var hdr := HBoxContainer.new()
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.gui_input.connect(_on_hdr_input)
	vbox.add_child(hdr)

	title_lbl = ui_theme.make_label(14)
	title_lbl.text = ui_theme.with_drag_grip("Jianghu World, Sect & Dynasty Studios")
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	title_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	title_lbl.add_theme_color_override("font_color", Color.html("#e6c36a"))
	hdr.add_child(title_lbl)

	var help_btn: Button = ui_theme.make_button("?", 11, false, "vermilion")
	help_btn.focus_mode = Control.FOCUS_NONE
	help_btn.tooltip_text = "Open Dao Compendium (Sects, Wars & Empire)"
	help_btn.custom_minimum_size = Vector2(28, 0)
	help_btn.pressed.connect(func() -> void: compendium_requested.emit(5, ""))
	hdr.add_child(help_btn)
	var close_btn: Button = ui_theme.make_button("✕ Close", 11, false, "vermilion")
	close_btn.focus_mode = Control.FOCUS_NONE
	close_btn.autowrap_mode = TextServer.AUTOWRAP_OFF
	close_btn.pressed.connect(close_panel)
	hdr.add_child(close_btn)

	# Top Tabs
	var tab_row := HFlowContainer.new()
	tab_row.add_theme_constant_override("h_separation", 4)
	tab_row.add_theme_constant_override("v_separation", 3)
	vbox.add_child(tab_row)
	for td in TAB_DEFS:
		var tid: String = td[0]
		var b: Button = ui_theme.make_button(td[1], 10, false, "vermilion")
		b.focus_mode = Control.FOCUS_NONE
		b.autowrap_mode = TextServer.AUTOWRAP_OFF
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		b.custom_minimum_size = Vector2(0, 26)
		b.pressed.connect(func() -> void: open_tab(tid))
		tab_row.add_child(b)
		b.set_meta("tut_id", "tab:" + str(tid))
		tab_btns[tid] = b

	# Feedback Banner
	feedback_lbl = ui_theme.make_label(11)
	feedback_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	feedback_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8"))
	feedback_lbl.visible = false
	vbox.add_child(feedback_lbl)

	# Split-Pane Content Host
	content_host = HBoxContainer.new()
	content_host.size_flags_vertical = Control.SIZE_EXPAND_FILL
	content_host.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	content_host.add_theme_constant_override("separation", 8)
	vbox.add_child(content_host)

	apply_layout()


func open_tab(tab_id: String) -> void:
	var was_open := visible
	active_tab = tab_id
	_last_portrait_slug = ""
	_last_raw_key = ""
	visible = true
	_play_ui_sfx("scroll_read" if was_open else "ui_open")
	panel.move_to_front()
	apply_layout()
	refresh()


func toggle_tab(tab_id: String) -> void:
	if visible and active_tab == tab_id:
		close_panel()
	else:
		open_tab(tab_id)


func close_panel() -> void:
	visible = false
	closed.emit()


func apply_layout() -> void:
	if panel == null:
		return
	var vp := get_viewport().get_visible_rect().size
	var is_cmp := is_touch_mode or vp.x <= 900.0 or vp.y <= 480.0
	var avail_h := maxf(180.0, vp.y - top_safe_margin - (12.0 if is_cmp else 70.0))
	var w := clampf(vp.x - (12.0 if is_cmp else 90.0), minf(vp.x - 12.0, 420.0), 1180.0)
	var h := clampf(avail_h, minf(avail_h, 240.0), 648.0)
	panel.custom_minimum_size = Vector2(w, h)
	panel.size = Vector2(w, h)
	if _custom_pos.x < 0.0:
		panel.position = Vector2(maxf(4.0, (vp.x - w) * 0.5), top_safe_margin + maxf(2.0, (vp.y - top_safe_margin - h) * 0.5))
	else:
		panel.position = Vector2(clampf(_custom_pos.x, 2.0, maxf(2.0, vp.x - w)), clampf(_custom_pos.y, top_safe_margin + 2.0, maxf(top_safe_margin + 2.0, vp.y - h)))


func _do_action(act: String, arg1: int = 0, arg2: String = "") -> void:
	if sim == null:
		return
	var raw: String = sim.world_sect_studio_action(active_tab, act, arg1, arg2)
	var parsed: Variant = JSON.parse_string(raw)
	if parsed is Dictionary:
		var msg := str(parsed.get("message", ""))
		var ok := bool(parsed.get("ok", false))
		if msg != "":
			feedback_lbl.text = msg
			feedback_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8") if ok else Color.html("#ff8e86"))
			feedback_lbl.visible = true
		var extra: Variant = parsed.get("extra", null)
		if extra is Dictionary and bool(extra.get("close_into_map", false)):
			action_performed.emit(parsed)
			close_panel()
			return
		if extra is Dictionary and extra.has("spotlight") and extra["spotlight"] is Dictionary:
			var sp: Dictionary = extra["spotlight"]
			visible = false
			atlas_spotlight_requested.emit(int(sp.get("x", 0)), int(sp.get("y", 0)), str(sp.get("name", "")))
			return
		action_performed.emit(parsed)
	refresh()


func refresh() -> void:
	if sim == null or not visible:
		return
	for tid in tab_btns.keys():
		var b: Button = tab_btns[tid]
		var on: bool = (str(tid) == active_tab)
		b.modulate = Color(1.08, 1.02, 0.85) if on else Color(0.84, 0.88, 0.92)
		b.add_theme_color_override("font_color", Color.html("#f2d06b") if on else Color.html("#cdd8de"))

	var sub_arg := war_filter if active_tab == "wars" else ""
	var raw: String = sim.world_sect_studio_json(active_tab, sub_arg)
	var rk := "%s|%s|%s|%s" % [active_tab, sub_arg, selected_faction, raw]
	if rk == _last_raw_key:
		return
	var parsed: Variant = JSON.parse_string(raw)
	if not (parsed is Dictionary) or not bool(parsed.get("ok", false)):
		var err_lbl: Label = ui_theme.make_label(12)
		err_lbl.text = "Unable to load studio data."
		for c in content_host.get_children():
			content_host.remove_child(c)
			c.queue_free()
		content_host.add_child(err_lbl)
		return
	_last_raw_key = rk

	for c in content_host.get_children():
		content_host.remove_child(c)
		c.queue_free()

	match active_tab:
		"sect":
			_build_sect_tab(parsed)
		"wars":
			_build_wars_tab(parsed)
		"empire":
			_build_empire_tab(parsed)
		"ecology":
			_build_ecology_tab(parsed)


func _make_scroll_pane(min_w: float = 0.0, expand: bool = true) -> VBoxContainer:
	var card: PanelContainer = ui_theme.make_card("vermilion", 8, 8)
	var vp := get_viewport().get_visible_rect().size
	var is_cmp := is_touch_mode or vp.x <= 900.0 or vp.y <= 480.0
	if is_cmp:
		card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		card.custom_minimum_size = Vector2(0.0, 0.0)
	else:
		if min_w > 0.0:
			card.custom_minimum_size = Vector2(min_w, 0)
		if expand:
			card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	card.size_flags_vertical = Control.SIZE_EXPAND_FILL
	content_host.add_child(card)
	var scr := ScrollContainer.new()
	scr.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scr.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scr.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(scr)
	card.add_child(scr)
	var vb := VBoxContainer.new()
	vb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	vb.add_theme_constant_override("separation", 5)
	scr.add_child(vb)
	return vb


func _section_hdr(parent: Node, text: String, col_hex: String = "#e6c36a") -> Label:
	var l: Label = ui_theme.make_label(12)
	l.text = text
	l.add_theme_color_override("font_color", Color.html(col_hex))
	parent.add_child(l)
	return l


func _mk_btn(text: String, cb: Callable, accent: bool = false, fsize: int = 11) -> Button:
	var b: Button = ui_theme.make_button(text, fsize, accent, "vermilion")
	b.focus_mode = Control.FOCUS_NONE
	b.autowrap_mode = TextServer.AUTOWRAP_OFF
	b.custom_minimum_size = Vector2(0, 26)
	b.pressed.connect(cb)
	return b


# ---------------------------------------------------------------------------
# Tab 1: Sect & 7-Year Grand Tournament (F6)
# ---------------------------------------------------------------------------
func _build_sect_tab(d: Dictionary) -> void:
	var left := _make_scroll_pane(0.0, true)
	var enrolled := bool(d.get("enrolled", false))
	_section_hdr(left, "Sect Hall, %s" % str(d.get("sect_name", "Unaligned")))

	var info: Label = ui_theme.make_label(11)
	info.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	info.text = "Rank: %s · Peak: %s · Merit: %d\nDoctrine: %s · Patriarch: %s\nScripture Pavilion Clearance: Floor %d / 5" % [
		str(d.get("rank", "")), str(d.get("peak", "")), int(d.get("merit", 0)),
		str(d.get("doctrine", "")), str(d.get("patriarch", "")), int(d.get("clearance", 1)),
	]
	left.add_child(info)

	if bool(d.get("precepts_active", false)) or bool(d.get("mad_monk_asura", false)):
		var pl: Label = ui_theme.make_label(10)
		pl.text = "★ Mad Asura Monk (Kuang Seng · +35% Melee)" if bool(d.get("mad_monk_asura", false)) else "✦ Monastic Precepts Active (%d/3 Violations)" % int(d.get("precept_violations", 0))
		pl.add_theme_color_override("font_color", Color.html("#ff9c78") if bool(d.get("mad_monk_asura", false)) else Color.html("#e6c36a"))
		left.add_child(pl)

	var p_row := HFlowContainer.new()
	p_row.add_theme_constant_override("h_separation", 4)
	p_row.add_theme_constant_override("v_separation", 4)
	left.add_child(p_row)
	p_row.add_child(_mk_btn("Promote Rank", func() -> void: _do_action("promote_rank"), enrolled))
	p_row.add_child(_mk_btn("Political Marriage", func() -> void: _do_action("marriage")))
	p_row.add_child(_mk_btn("Succession Coup", func() -> void: _do_action("coup")))
	p_row.add_child(_mk_btn("Breakaway Sect", func() -> void: _do_action("defect")))
	if bool(d.get("precepts_active", false)):
		p_row.add_child(_mk_btn("Shatter Vows (Asura)", func() -> void: _do_action("asura")))

	_section_hdr(left, "Scripture Pavilion (Floors 1-5)", "#59c9a5")
	var fl_row := HBoxContainer.new()
	fl_row.add_theme_constant_override("separation", 4)
	left.add_child(fl_row)
	for fl in range(1, 6):
		var floor_num := fl
		var fb := _mk_btn("F%d" % fl, func() -> void: _do_action("study_floor", floor_num))
		fb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		fl_row.add_child(fb)

	_section_hdr(left, "Six Competing Peaks & Vein Shares", "#58d2ec")
	for pk in d.get("peaks", []):
		var card: PanelContainer = ui_theme.make_panel(6, bool(pk.get("is_mine", false)))
		left.add_child(card)
		var hb := HBoxContainer.new()
		hb.add_theme_constant_override("separation", 6)
		card.add_child(hb)
		var tv := VBoxContainer.new()
		tv.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		hb.add_child(tv)
		var lbl: Label = ui_theme.make_label(11)
		lbl.text = "%s%s · %s (Vein %d%% · Favor %+d)" % [
			"★ " if bool(pk.get("is_mine", false)) else "",
			str(pk.get("label", "")), str(pk.get("master", "")),
			int(pk.get("vein_share", 0)), int(pk.get("favor", 0)),
		]
		tv.add_child(lbl)
		var bar: ProgressBar = ui_theme.make_bar(Color.html("#59c9a5"), 6, "vermilion")
		bar.max_value = 60.0
		bar.value = float(pk.get("vein_share", 0))
		tv.add_child(bar)
		var pidx := int(pk.get("idx", 0))
		var cv_btn := _mk_btn("Contest Vein", func() -> void: _do_action("contest_budget", pidx), false, 10)
		cv_btn.set_meta("tut_id", "btn:sect_action")
		hb.add_child(cv_btn)

	# Right Pane: 7-Year Grand Sect Lei-Tai Bracket
	var right := _make_scroll_pane(390.0, false)
	var t_data: Dictionary = d.get("tournament", {})
	var t_active := bool(t_data.get("active", false))
	var champs := int(t_data.get("championships_won", 0))
	_section_hdr(right, "7-Year Grand Sect Lei-Tai Bracket")
	var badge_lbl: Label = ui_theme.make_label(10)
	badge_lbl.text = "Six-Peaks Championships Won: %d · Status: %s" % [champs, "LIVE ROUND %d/3" % int(t_data.get("current_round", 1)) if t_active else "Ready to Convene"]
	badge_lbl.add_theme_color_override("font_color", Color.html("#e6c36a") if t_active else Color.html("#a9c0c9"))
	right.add_child(badge_lbl)

	var bouts: Array = t_data.get("bouts", [])
	if bouts.is_empty():
		var hint: Label = ui_theme.make_label(11)
		hint.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		hint.text = "Convene the Grand Tournament to spawn live HonorDuelist Peak prodigies for a 3-round elimination bracket:\n  1. Quarterfinal, Pill Cauldron Hall\n  2. Semifinal, Formation Peak\n  3. Grand Final, Sword Peak\nReward: +60 Merit, +3 Spirit Stones, +10% Peak Vein Share & [Six-Peaks Grand Champion] title!"
		right.add_child(hint)
	else:
		for bt in bouts:
			var is_cur := bool(bt.get("is_current", false))
			var done := bool(bt.get("defeated", false))
			var bc: PanelContainer = ui_theme.make_panel(7, is_cur)
			right.add_child(bc)
			var bv := VBoxContainer.new()
			bc.add_child(bv)
			var st_txt := "✓ DEFEATED" if done else ("▸ CURRENT BOUT" if is_cur else "· UPCOMING")
			var rl: Label = ui_theme.make_label(11)
			rl.text = "Round %d · %s, %s" % [int(bt.get("round", 1)), str(bt.get("label", "")), st_txt]
			rl.add_theme_color_override("font_color", Color.html("#59c9a5") if done else (Color.html("#f2d06b") if is_cur else Color.html("#98b0ba")))
			bv.add_child(rl)
			var ol: Label = ui_theme.make_label(11)
			ol.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			ol.text = "%s [%s]" % [str(bt.get("opponent", "")), str(bt.get("peak", ""))]
			bv.add_child(ol)

	if t_active:
		right.add_child(_mk_btn("★ Step onto the Lei-Tai (Fight 1v1 on Map)", func() -> void:
			_do_action("fight_bout")
			close_panel(), true, 12))
	else:
		right.add_child(_mk_btn("★ Convene 7-Year Grand Tournament", func() -> void: _do_action("start_tournament"), true, 12))

	_section_hdr(right, "Recent Politics Chronicle", "#a9c0c9")
	for line in d.get("log", []):
		var ll: Label = ui_theme.make_label(10)
		ll.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		ll.text = "· " + str(line)
		right.add_child(ll)


# ---------------------------------------------------------------------------
# Tab 2: All-Faction War-Table (W)
# ---------------------------------------------------------------------------
func _build_wars_tab(d: Dictionary) -> void:
	var left := _make_scroll_pane(0.0, true)
	_section_hdr(left, "Continental Factions (%d total · You: %s)" % [int(d.get("total_factions", 0)), str(d.get("player_faction", ""))])

	var frow := HBoxContainer.new()
	frow.add_theme_constant_override("separation", 4)
	left.add_child(frow)
	for fd in [["all", "All Factions"], ["major", "Major & Custom"], ["minor", "Regional Minor"]]:
		var fkey: String = fd[0]
		frow.add_child(_mk_btn(fd[1], func() -> void:
			war_filter = fkey
			refresh(), war_filter == fkey, 10))

	var facs: Array = d.get("factions", [])
	var sel_data: Dictionary = {}
	for f in facs:
		var slug := str(f.get("slug", ""))
		if slug == selected_faction:
			sel_data = f
	if sel_data.is_empty() and not facs.is_empty():
		sel_data = facs[0]
		selected_faction = str(sel_data.get("slug", ""))

	for f in facs:
		var slug := str(f.get("slug", ""))
		var is_sel := (slug == selected_faction)
		var cat := str(f.get("category", "minor")).to_upper()
		var btn_txt := "[%s] %s · Pwr %d · Rep %+d · %d sites · %s" % [
			cat, str(f.get("name", slug)), int(f.get("power", 0)),
			int(f.get("reputation", 0)), int(f.get("sites", 0)), str(f.get("treaty", "Neutral")),
		]
		var fb := _mk_btn(btn_txt, func() -> void:
			selected_faction = slug
			_last_portrait_slug = ""
			refresh(), is_sel, 10)
		fb.alignment = HORIZONTAL_ALIGNMENT_LEFT
		fb.clip_text = true
		fb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		left.add_child(fb)

	# Right Inspector: 96x96 3-state portrait + Diplomacy + Caravans + Sieges
	var right := _make_scroll_pane(390.0, false)
	if not sel_data.is_empty():
		var s_slug := str(sel_data.get("slug", ""))
		var s_name := str(sel_data.get("name", s_slug))
		var pstate := str(sel_data.get("portrait_state", "Silhouette"))
		_section_hdr(right, s_name)

		var pbox := HBoxContainer.new()
		pbox.add_theme_constant_override("separation", 10)
		right.add_child(pbox)

		var pframe: PanelContainer = ui_theme.make_panel(4, true)
		pbox.add_child(pframe)
		var prect := TextureRect.new()
		prect.custom_minimum_size = Vector2(96, 96)
		prect.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
		prect.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		prect.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		pframe.add_child(prect)
		var rgba: PackedByteArray = sim.world_sect_portrait_rgba(s_slug)
		if rgba.size() == 96 * 96 * 4:
			ui_theme.update_rgba_texture(prect, _leader_tex_cache, 96, 96, rgba)

		var pinfo := VBoxContainer.new()
		pinfo.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		pbox.add_child(pinfo)
		var pil: Label = ui_theme.make_label(11)
		pil.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		pil.text = "Portrait: %s\nCategory: %s\nPower: %d · Rep: %+d\nTreaty: %s\nSites Held: %d" % [
			pstate, str(sel_data.get("category", "")).capitalize(),
			int(sel_data.get("power", 0)), int(sel_data.get("reputation", 0)),
			str(sel_data.get("treaty", "Neutral")), int(sel_data.get("sites", 0)),
		]
		pinfo.add_child(pil)

		var drow := HFlowContainer.new()
		drow.add_theme_constant_override("h_separation", 4)
		drow.add_theme_constant_override("v_separation", 4)
		right.add_child(drow)
		drow.add_child(_mk_btn("Sign Alliance", func() -> void: _do_action("alliance", 0, s_slug), true, 10))
		drow.add_child(_mk_btn("90d Non-Aggression", func() -> void: _do_action("nap", 0, s_slug), false, 10))
		drow.add_child(_mk_btn("Marriage Alliance", func() -> void: _do_action("marriage", 0, s_slug), false, 10))
		drow.add_child(_mk_btn("Collect Tribute", func() -> void: _do_action("tribute", 0, s_slug), false, 10))
		var dw_btn := _mk_btn("Declare War", func() -> void: _do_action("declare_war", 0, s_slug), false, 10)
		dw_btn.tooltip_text = "High risk: starts active faction hostilities, patrols, and possible Mountain-Gate sieges."
		drow.add_child(dw_btn)
		if bool(sel_data.get("has_site", false)):
			drow.add_child(_mk_btn("❖ Spotlight on Atlas", func() -> void: _do_action("spotlight_atlas", 0, s_slug), true, 10))

	_section_hdr(right, "Supply Caravans & Gate Sieges", "#58d2ec")
	var cv_row := HFlowContainer.new()
	cv_row.add_theme_constant_override("h_separation", 4)
	cv_row.add_theme_constant_override("v_separation", 4)
	right.add_child(cv_row)
	cv_row.add_child(_mk_btn("Escort Caravan", func() -> void: _do_action("escort_caravan"), false, 10))
	cv_row.add_child(_mk_btn("Escort Skirmish (44x26)", func() -> void: _do_action("caravan_escort_skirmish"), true, 10))
	cv_row.add_child(_mk_btn("Intercept Convoy", func() -> void: _do_action("intercept_caravan"), false, 10))
	cv_row.add_child(_mk_btn("Assault Gate", func() -> void: _do_action("siege_attack"), false, 10))
	cv_row.add_child(_mk_btn("Defend Gate", func() -> void: _do_action("siege_defend"), false, 10))
	var siege: Variant = d.get("active_siege", null)
	if siege is Dictionary:
		var sl: Label = ui_theme.make_label(10)
		sl.text = "ACTIVE SIEGE: %s · Wave %d/%d · Array %d vs Enemy %d" % [
			str(siege.get("site", "")), int(siege.get("wave", 1)), int(siege.get("max_waves", 3)),
			int(siege.get("array_power", 0)), int(siege.get("enemy_strength", 0)),
		]
		sl.add_theme_color_override("font_color", Color.html("#ff9c78"))
		right.add_child(sl)
		right.add_child(_mk_btn("Advance Siege Wave", func() -> void: _do_action("siege_wave"), true, 10))

	for c in d.get("caravans", []):
		var cl: Label = ui_theme.make_label(10)
		cl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		cl.text = "· %s (%dS / %dc · %dd left)" % [str(c.get("route", "")), int(c.get("stones", 0)), int(c.get("copper", 0)), int(c.get("days_left", 0))]
		right.add_child(cl)


# ---------------------------------------------------------------------------
# Tab 3: Imperial Court & Interactive 3-Question Jinshi Exam (I)
# ---------------------------------------------------------------------------
func _build_empire_tab(d: Dictionary) -> void:
	var left := _make_scroll_pane(0.0, true)
	_section_hdr(left, "%s, %s" % [str(d.get("dynasty", "Great Qian")), str(d.get("emperor", ""))])

	var dq := int(d.get("dragon_qi", 0))
	var dql: Label = ui_theme.make_label(11)
	dql.text = "Imperial Dragon-Qi (Longqi): %d / 100 · Unrest: %d%%" % [dq, int(d.get("unrest", 0))]
	left.add_child(dql)
	var dqb: ProgressBar = ui_theme.make_bar(Color.html("#e6c36a"), 10, "vermilion")
	dqb.max_value = 100.0
	dqb.value = float(dq)
	left.add_child(dqb)

	var in_palace := bool(d.get("in_jade_palace", false))
	var coup_on := bool(d.get("palace_coup_active", false))
	var lantern_dim := bool(d.get("palace_longqi_suppressed", false))

	if coup_on:
		var ccard: PanelContainer = ui_theme.make_panel(8, true)
		left.add_child(ccard)
		var cv := VBoxContainer.new()
		cv.add_theme_constant_override("separation", 4)
		ccard.add_child(cv)
		var clbl: Label = ui_theme.make_label(11)
		clbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		clbl.text = "PALACE COUP ACTIVE! A court bloc reached 100% influence and seized the audience gates."
		clbl.add_theme_color_override("font_color", Color.html("#ff7870"))
		cv.add_child(clbl)
		cv.add_child(_mk_btn("Quell Palace Coup (Rank or 60c)", func() -> void: _do_action("quell_coup"), true, 10))

	var stats: Label = ui_theme.make_label(11)
	stats.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	stats.text = "Civil Office: %s\nMilitary Rank: %s\nImperial Merit: %d · Consorts: %d · Longqi Lantern: %s\nWar Formation: %s" % [
		str(d.get("civil_rank", "")), str(d.get("military_rank", "")),
		int(d.get("merit", 0)), int(d.get("consorts", 0)),
		"DIMMED (-75% surcharge)" if lantern_dim else "LIT (Full)",
		"ACTIVE" if bool(d.get("war_formation", false)) else "Dormant",
	]
	left.add_child(stats)

	_section_hdr(left, "Court Factional Triangle", "#f2d06b")
	for row_def in [
		["Six Ministries (Scholars)", int(d.get("ministries", 52)), "#59c9a5"],
		["Inner Court Eunuchs", int(d.get("eunuchs", 42)), "#d99252"],
		["Dragon-Guard Jinyiwei", int(d.get("jinyiwei", 25)), "#ff7870"],
	]:
		var bl: Label = ui_theme.make_label(10)
		bl.text = "%s: %d / 100" % [str(row_def[0]), int(row_def[1])]
		left.add_child(bl)
		var bbar: ProgressBar = ui_theme.make_bar(Color.html(str(row_def[2])), 7, "vermilion")
		bbar.max_value = 100.0
		bbar.value = float(row_def[1])
		left.add_child(bbar)

	var erow := HFlowContainer.new()
	erow.add_theme_constant_override("h_separation", 4)
	erow.add_theme_constant_override("v_separation", 4)
	left.add_child(erow)
	erow.add_child(_mk_btn("Exit Jade Palace" if in_palace else "Enter 3-Wing Jade Palace", func() -> void: _do_action("exit_palace" if in_palace else "enter_palace"), true, 10))
	erow.add_child(_mk_btn("Review Memorial", func() -> void: _do_action("review_memorial"), false, 10))
	erow.add_child(_mk_btn("Enlist / Promote Mil.", func() -> void: _do_action("enlist_mil"), false, 10))
	erow.add_child(_mk_btn("Toggle War-Formation", func() -> void: _do_action("toggle_formation"), false, 10))
	erow.add_child(_mk_btn("Police Rogues", func() -> void: _do_action("police_rogues"), false, 10))
	erow.add_child(_mk_btn("Curb Eunuchs", func() -> void: _do_action("curb_eunuchs"), false, 10))
	erow.add_child(_mk_btn("State Preceptor", func() -> void: _do_action("preceptor"), false, 10))
	erow.add_child(_mk_btn("Suppress Rebellion", func() -> void: _do_action("suppress_rebel"), false, 10))
	erow.add_child(_mk_btn("Usurp Throne", func() -> void: _do_action("usurp"), false, 10))

	_section_hdr(left, "Jinyiwei Dragon-Guard Warrants (Enforced: %d)" % int(d.get("warrants_enforced", 0)), "#ff9e7d")
	var wcard: PanelContainer = ui_theme.make_panel(7, false)
	left.add_child(wcard)
	var wv := VBoxContainer.new()
	wv.add_theme_constant_override("separation", 4)
	wcard.add_child(wv)
	var aw: Variant = d.get("active_warrant", null)
	if aw is Dictionary:
		var wl: Label = ui_theme.make_label(10)
		wl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		wl.text = "Target: %s\nCharge: %s\nSite: %s [%d,%d] · Bounty: +%d merit, +%dc" % [
			str(aw.get("target", "")), str(aw.get("charge", "")),
			str(aw.get("site", "")), int(aw.get("x", 0)), int(aw.get("y", 0)),
			int(aw.get("reward_merit", 18)), int(aw.get("reward_copper", 55)),
		]
		wl.add_theme_color_override("font_color", Color.html("#f2d06b"))
		wv.add_child(wl)
		var wrow := HFlowContainer.new()
		wrow.add_theme_constant_override("h_separation", 4)
		wrow.add_theme_constant_override("v_separation", 4)
		wrow.add_child(_mk_btn("Pin on Atlas", func() -> void: _do_action("pin_warrant"), false, 10))
		wrow.add_child(_mk_btn("Enforce Warrant", func() -> void: _do_action("enforce_warrant"), true, 10))
		wrow.add_child(_mk_btn("Quiet Settlement (+90c)", func() -> void: _do_action("settle_warrant"), false, 10))
		wv.add_child(wrow)
	else:
		var wempty: Label = ui_theme.make_label(10)
		wempty.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		wempty.text = "No open Dragon-Guard arrest warrant. Draw a docket to pin a corrupt official on the Continental Atlas."
		wv.add_child(wempty)
		var iw_btn := _mk_btn("Draw Jinyiwei Warrant", func() -> void: _do_action("issue_warrant"), true, 10)
		iw_btn.set_meta("tut_id", "btn:issue_warrant")
		wv.add_child(iw_btn)

	_section_hdr(left, "Dynastic Succession Princes", "#58d2ec")
	for pr in d.get("princes", []):
		var pc: PanelContainer = ui_theme.make_panel(6, bool(pr.get("backed", false)))
		left.add_child(pc)
		var ph := HBoxContainer.new()
		pc.add_child(ph)
		var pl: Label = ui_theme.make_label(10)
		pl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		pl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		pl.text = "%s (%s · Inf %d)%s" % [str(pr.get("name", "")), str(pr.get("clique", "")), int(pr.get("influence", 0)), " ★ Backed" if bool(pr.get("backed", false)) else ""]
		ph.add_child(pl)
		var pid := int(pr.get("id", 0))
		ph.add_child(_mk_btn("Back", func() -> void: _do_action("back_prince", pid), bool(pr.get("backed", false)), 10))

	# Right Pane: Interactive 3-Question Jinshi Palace Examination
	var right := _make_scroll_pane(420.0, false)
	_section_hdr(right, "Interactive Jinshi Palace Examination")
	var passed_cnt := int(d.get("exams_passed", 0))
	var ex_meta: Label = ui_theme.make_label(10)
	ex_meta.text = "Palace Exams Passed: %d · Pass 3/3 (or 2/3 with Wit >= 75) to ascend Civil Rank!" % passed_cnt
	ex_meta.add_theme_color_override("font_color", Color.html("#a9c0c9"))
	right.add_child(ex_meta)

	var active_exam: Variant = d.get("active_exam", null)
	if active_exam is Dictionary:
		var ec: PanelContainer = ui_theme.make_panel(10, true)
		right.add_child(ec)
		var ev := VBoxContainer.new()
		ev.add_theme_constant_override("separation", 6)
		ec.add_child(ev)
		var sl: Label = ui_theme.make_label(11)
		sl.text = "SCROLL QUESTION %d / 3 · Correct so far: %d" % [int(active_exam.get("step", 1)), int(active_exam.get("correct", 0))]
		sl.add_theme_color_override("font_color", Color.html("#59c9a5"))
		ev.add_child(sl)
		var ql: Label = ui_theme.make_label(12)
		ql.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		ql.text = str(active_exam.get("prompt", ""))
		ql.add_theme_color_override("font_color", Color.html("#f2d06b"))
		ev.add_child(ql)
		var choices: Array = active_exam.get("choices", [])
		var letters := ["A", "B", "C"]
		for ci in range(choices.size()):
			var c_idx := ci
			var cb := _mk_btn("%s. %s" % [letters[ci % 3], str(choices[ci])], func() -> void: _do_action("answer_exam", c_idx), false, 11)
			cb.alignment = HORIZONTAL_ALIGNMENT_LEFT
			cb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			ev.add_child(cb)
		var trick_row := HFlowContainer.new()
		trick_row.add_theme_constant_override("h_separation", 4)
		trick_row.add_theme_constant_override("v_separation", 4)
		ev.add_child(trick_row)
		trick_row.add_child(_mk_btn("Spirit Whisper", func() -> void: _do_action("exam_whisper"), false, 10))
		trick_row.add_child(_mk_btn("Bribe Wine/40c", func() -> void: _do_action("exam_bribe_wine"), false, 10))
		if bool(d.get("has_mute_vow", false)):
			trick_row.add_child(_mk_btn("Zen Glare", func() -> void: _do_action("exam_zen_glare"), true, 10))
		trick_row.add_child(_mk_btn("Awful Poem", func() -> void: _do_action("exam_awful_poem"), false, 10))
	else:
		right.add_child(_mk_btn("★ Convene 3-Question Jinshi Palace Exam", func() -> void: _do_action("start_exam"), true, 12))

	_section_hdr(right, "Jade Seal & Species Decrees", "#f2d06b")
	var dec_row := HFlowContainer.new()
	dec_row.add_theme_constant_override("h_separation", 4)
	dec_row.add_theme_constant_override("v_separation", 4)
	right.add_child(dec_row)
	dec_row.add_child(_mk_btn("Qi-Tax Azure Cloud", func() -> void: _do_action("decree_qi_tax", 0, "azure_cloud_sect"), false, 10))
	dec_row.add_child(_mk_btn("Citizenship: Automatons", func() -> void: _do_action("decree_citizenship", 0, "bronze_automaton"), false, 10))
	dec_row.add_child(_mk_btn("Citizenship: Beasts", func() -> void: _do_action("decree_citizenship", 0, "spirit_beast"), false, 10))
	dec_row.add_child(_mk_btn("Xinmo Throne Edict", func() -> void: _do_action("xinmo_throne_edict", 0), false, 10))
	if bool(d.get("legally_dead_exempt", false)):
		var ld: Label = ui_theme.make_label(10)
		ld.text = "Census Status: Legally Deceased in Diyu (15c Gate Toll Waived!)"
		ld.add_theme_color_override("font_color", Color.html("#8ee8c8"))
		right.add_child(ld)

	_section_hdr(right, "Recent Imperial Edicts", "#a9c0c9")
	for ed in d.get("edicts", []):
		var el: Label = ui_theme.make_label(10)
		el.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		el.text = "· " + str(ed)
		right.add_child(el)

	WorldDepthCardsScript.add_decree_merc_cards(right, ui_theme, sim, _on_world_depth_done)


func _on_world_depth_done(res: Dictionary) -> void:
	var msg := str(res.get("message", ""))
	var ok := bool(res.get("ok", false))
	if msg != "":
		feedback_lbl.text = msg
		feedback_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8") if ok else Color.html("#ff8e86"))
		feedback_lbl.visible = true
	_last_raw_key = ""
	action_performed.emit(res)
	if bool(res.get("close_into_map", false)):
		close_panel()
		return
	refresh()


# ---------------------------------------------------------------------------
# Tab 4: Ecology, 2x2 Yao-King Herald & Bagua Divination (E)
# ---------------------------------------------------------------------------
func _build_ecology_tab(d: Dictionary) -> void:
	var left := _make_scroll_pane(0.0, true)
	var active_tide: Variant = d.get("active_tide", null)
	_section_hdr(left, "Regional Beast Tides · Repelled: %d" % int(d.get("tides_repelled", 0)))
	if active_tide is String and active_tide != "":
		var tl: Label = ui_theme.make_label(11)
		tl.text = "★ ACTIVE BEAST TIDE IN [%s]!" % active_tide
		tl.add_theme_color_override("font_color", Color.html("#ff7b72"))
		left.add_child(tl)

	for pr in d.get("provinces", []):
		var card: PanelContainer = ui_theme.make_panel(6, bool(pr.get("tide_active", false)))
		left.add_child(card)
		var vb := VBoxContainer.new()
		vb.add_theme_constant_override("separation", 3)
		card.add_child(vb)
		var lbl: Label = ui_theme.make_label(11)
		lbl.text = "%s, Pop %d/200 (Flux %+d)%s" % [
			str(pr.get("name", "")), int(pr.get("population", 0)), int(pr.get("flux", 0)),
			" · TIDE ACTIVE" if bool(pr.get("tide_active", false)) else "",
		]
		vb.add_child(lbl)
		var bar: ProgressBar = ui_theme.make_bar(Color.html("#d96a62") if bool(pr.get("tide_active", false)) else Color.html("#59c9a5"), 6, "vermilion")
		bar.max_value = 200.0
		bar.value = float(pr.get("population", 0))
		vb.add_child(bar)
		var br := HBoxContainer.new()
		br.add_theme_constant_override("separation", 4)
		vb.add_child(br)
		var pidx := int(pr.get("idx", 0))
		br.add_child(_mk_btn("Track / Repel Tide", func() -> void: _do_action("migrate_tide", pidx), false, 10))

	_section_hdr(left, "Active Timed Overworld Phenomena", "#f2c86b")
	var timed_sites: Array = d.get("timed_sites", [])
	if timed_sites.is_empty():
		var ts_empty: Label = ui_theme.make_label(10)
		ts_empty.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		ts_empty.text = "No timed world wonders are active yet. Meteors, Mirage Cities, Anomalies, and Mijing Palaces surface organically through world ticks and rumors."
		left.add_child(ts_empty)
	else:
		for ts in timed_sites:
			var tcard: PanelContainer = ui_theme.make_panel(6, true)
			left.add_child(tcard)
			var th := HBoxContainer.new()
			th.add_theme_constant_override("separation", 6)
			tcard.add_child(th)
			var tx := int(ts.get("x", 0))
			var ty := int(ts.get("y", 0))
			var ttitle := str(ts.get("title", "Wonder"))
			var tl: Label = ui_theme.make_label(10)
			tl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			tl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			tl.text = "%s · %s [%d,%d] · Expires Day %d" % [ttitle, str(ts.get("province", "")), tx, ty, int(ts.get("expires_day", 14))]
			th.add_child(tl)
			th.add_child(_mk_btn("Spotlight on Atlas", func() -> void:
				visible = false
				atlas_spotlight_requested.emit(tx, ty, ttitle), true, 10))

	_section_hdr(left, "Cultivation Companions & Alchemy", "#58d2ec")
	var wrow := HFlowContainer.new()
	wrow.add_theme_constant_override("h_separation", 4)
	wrow.add_theme_constant_override("v_separation", 4)
	left.add_child(wrow)
	wrow.add_child(_mk_btn("Evolve Familiar", func() -> void: _do_action("evolve_familiar"), false, 10))
	wrow.add_child(_mk_btn("Cross-Breed Herb", func() -> void: _do_action("cross_breed"), false, 10))
	wrow.add_child(_mk_btn("Fuse Spirit Flame", func() -> void: _do_action("hunt_flame"), false, 10))

	var is_night: bool = bool(d.get("is_night", false))
	_section_hdr(left, "Ghost Market Status (%s)" % ("OPEN AFTER DUSK" if is_night else "Closed Until Dusk"), "#c49bff")
	var gm_note: Label = ui_theme.make_label(10)
	gm_note.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	gm_note.text = "Visit a settlement's Midnight Ghost Market physically after dusk to barter for masks, Gu jars, mirage silk, or ontological shadow trades."
	left.add_child(gm_note)

	var flame_j := int(d.get("flame_jealousy", 0))
	var hijacks := int(d.get("hearth_hijacks", 0))
	var pit_w := int(d.get("gu_pit_wins", 0))
	var pit_l := int(d.get("gu_pit_losses", 0))
	_section_hdr(left, "Flame Temperament & Gu-Pit Ledger", "#ff9e66")
	var p23row := HFlowContainer.new()
	p23row.add_theme_constant_override("h_separation", 4)
	p23row.add_theme_constant_override("v_separation", 4)
	left.add_child(p23row)
	p23row.add_child(_mk_btn("Translate Nearby Beast", func() -> void: _do_action("translate_beast"), false, 10))
	var p23lbl: Label = ui_theme.make_label(10)
	p23lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	p23lbl.text = "Flame Jealousy: %d%% · Hearth Hijacks: %d · Gu-Pit W/L: %d/%d%s" % [
		flame_j, hijacks, pit_w, pit_l,
		(" · " + str(d.get("gu_pit_last_log", ""))) if str(d.get("gu_pit_last_log", "")) != "" else "",
	]
	p23lbl.add_theme_color_override("font_color", Color.html("#f2d06b"))
	left.add_child(p23lbl)

	var mj: Dictionary = d.get("mijing", {})
	var ml: Label = ui_theme.make_label(10)
	ml.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	ml.text = "Mijing: %s (Stage %d/3 · %d rivals · %d relics) · Flames: %d · Meteors: %d · Mirage: %s" % [
		str(mj.get("name", "")), int(mj.get("stage", 0)), int(mj.get("rivals", 10)),
		int(mj.get("relics", 0)), (d.get("flames", []) as Array).size(),
		int(d.get("meteors_harvested", 0)), str(d.get("mirage_province", "")),
	]
	left.add_child(ml)

	# Right Pane: 6-Line Bagua / I-Ching Hexagram Divination
	var right := _make_scroll_pane(320.0, false)
	var hx: Dictionary = d.get("hexagram", {})
	_section_hdr(right, "Bagua / I-Ching Divination")
	var wrap := CenterContainer.new()
	right.add_child(wrap)
	var hex_ctrl := _BaguaHexagramControl.new()
	hex_ctrl.lines = hx.get("lines", [1, 1, 1, 1, 1, 1])
	hex_ctrl.backlash_glow = int(hx.get("backlash", 0)) > 0
	wrap.add_child(hex_ctrl)

	var hname: Label = ui_theme.make_label(12)
	hname.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	hname.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	hname.text = str(hx.get("name", "Unrolled Tortoiseshell"))
	hname.add_theme_color_override("font_color", Color.html("#f2d06b"))
	right.add_child(hname)

	var homen: Label = ui_theme.make_label(11)
	homen.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	homen.text = str(hx.get("omen", ""))
	right.add_child(homen)

	var hmeta: Label = ui_theme.make_label(10)
	hmeta.text = "Foresight: %d · Tianji Backlash: %d · Lifespan Burned: %d yrs" % [
		int(hx.get("foresight", 0)), int(hx.get("backlash", 0)), int(hx.get("lifespan_lost", 0)),
	]
	hmeta.add_theme_color_override("font_color", Color.html("#a9c0c9"))
	right.add_child(hmeta)

	right.add_child(_mk_btn("✦ Cast Clean Hexagram", func() -> void: _do_action("divine_clean"), true, 11))
	var div_b := _mk_btn("Overreach Heaven's Veil (-HP/-5yr)", func() -> void: _do_action("divine_overreach"), false, 11)
	div_b.tooltip_text = "Severe Tianji backlash risk: costs HP, Sanity, and 5 years of lifespan."
	right.add_child(div_b)

	WorldDepthCardsScript.add_weather_mounts_cards(right, ui_theme, sim, _on_world_depth_done)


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
