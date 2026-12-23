class_name WorldSectStudiosUI
extends CanvasLayer
## Phase 7 (v0.5.30): Split-Pane Visual Studios replacing former 1–9 text modals:
##   1. Sect & Tournament (F6)      , 6 Competing Peaks, Scripture Pavilion, 7-Year Grand Sect Lei-Tai Bracket
##   2. All-Faction War-Table (W)   , All 6 Major, 24 Regional Minor & Custom Sects + 96x96 3-state portraits + Caravans/Sieges
##   3. Imperial Court & Jinshi (I) , Great Qian Dragon-Qi, Princes, Military, Interactive 3-Question Jinshi Palace Exam
##   4. Ecology & Divination (E)    , Beast Tides, 2x2 Yao-King Herald Bosses, Familiar/Flames/Mijing, 6-Line Bagua Hexagram

signal action_performed(res: Dictionary)
signal atlas_spotlight_requested(x: int, y: int, label: String)
signal closed()

const TAB_DEFS := [
	["sect", "Sect & Tournament (F6)"],
	["wars", "All-Faction War-Table (W)"],
	["empire", "Imperial Court & Jinshi (I)"],
	["ecology", "Ecology & Divination (E)"],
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
	layer = 27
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

	var close_btn: Button = ui_theme.make_button("✕ Close", 11, false, "vermilion")
	close_btn.focus_mode = Control.FOCUS_NONE
	close_btn.autowrap_mode = TextServer.AUTOWRAP_OFF
	close_btn.pressed.connect(close_panel)
	hdr.add_child(close_btn)

	# Top Tabs
	var tab_row := HBoxContainer.new()
	tab_row.add_theme_constant_override("separation", 5)
	vbox.add_child(tab_row)
	for td in TAB_DEFS:
		var tid: String = td[0]
		var b: Button = ui_theme.make_button(td[1], 11, false, "vermilion")
		b.focus_mode = Control.FOCUS_NONE
		b.autowrap_mode = TextServer.AUTOWRAP_OFF
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		b.custom_minimum_size = Vector2(0, 28)
		b.pressed.connect(func() -> void: open_tab(tid))
		tab_row.add_child(b)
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
	active_tab = tab_id
	_last_portrait_slug = ""
	_last_raw_key = ""
	visible = true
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
	var is_cmp := is_touch_mode or vp.x <= 860.0 or vp.y <= 460.0
	var w := clampf(vp.x - (16.0 if is_cmp else 90.0), 600.0, 1180.0)
	var h := clampf(vp.y - (16.0 if is_cmp else 70.0), 360.0, 648.0)
	panel.custom_minimum_size = Vector2(w, h)
	panel.size = Vector2(w, h)
	if _custom_pos.x < 0.0:
		panel.position = Vector2(maxf(4.0, (vp.x - w) * 0.5), maxf(4.0, (vp.y - h) * 0.5))
	else:
		panel.position = Vector2(clampf(_custom_pos.x, 2.0, maxf(2.0, vp.x - w)), clampf(_custom_pos.y, 2.0, maxf(2.0, vp.y - h)))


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

	_section_hdr(left, "Scripture Pavilion (Floors 1–5)", "#59c9a5")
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
		hb.add_child(_mk_btn("Contest Vein", func() -> void: _do_action("contest_budget", pidx), false, 10))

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
		drow.add_child(_mk_btn("Declare War", func() -> void: _do_action("declare_war", 0, s_slug), false, 10))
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

	var stats: Label = ui_theme.make_label(11)
	stats.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	stats.text = "Civil Office: %s\nMilitary Rank: %s\nImperial Merit: %d · Eunuchs: %d · Consorts: %d\nWar Formation: %s" % [
		str(d.get("civil_rank", "")), str(d.get("military_rank", "")),
		int(d.get("merit", 0)), int(d.get("eunuchs", 0)), int(d.get("consorts", 0)),
		"ACTIVE" if bool(d.get("war_formation", false)) else "Dormant",
	]
	left.add_child(stats)

	var erow := HFlowContainer.new()
	erow.add_theme_constant_override("h_separation", 4)
	erow.add_theme_constant_override("v_separation", 4)
	left.add_child(erow)
	erow.add_child(_mk_btn("Enlist / Promote Mil.", func() -> void: _do_action("enlist_mil"), false, 10))
	erow.add_child(_mk_btn("Toggle War-Formation", func() -> void: _do_action("toggle_formation"), false, 10))
	erow.add_child(_mk_btn("Police Rogues", func() -> void: _do_action("police_rogues"), false, 10))
	erow.add_child(_mk_btn("Curb Eunuchs", func() -> void: _do_action("curb_eunuchs"), false, 10))
	erow.add_child(_mk_btn("State Preceptor", func() -> void: _do_action("preceptor"), false, 10))
	erow.add_child(_mk_btn("Suppress Rebellion", func() -> void: _do_action("suppress_rebel"), false, 10))
	erow.add_child(_mk_btn("Usurp Throne", func() -> void: _do_action("usurp"), false, 10))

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
	else:
		right.add_child(_mk_btn("★ Convene 3-Question Jinshi Palace Exam", func() -> void: _do_action("start_exam"), true, 12))
		right.add_child(_mk_btn("Quick Essay Submit (Legacy Auto-Check)", func() -> void: _do_action("quick_exam"), false, 10))

	_section_hdr(right, "Recent Imperial Edicts", "#a9c0c9")
	for ed in d.get("edicts", []):
		var el: Label = ui_theme.make_label(10)
		el.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		el.text = "· " + str(ed)
		right.add_child(el)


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
		br.add_child(_mk_btn("Summon 2×2 Yao-King Herald", func() -> void: _do_action("spawn_yao_king", pidx), true, 10))

	_section_hdr(left, "Active Timed Overworld Phenomena", "#f2c86b")
	var timed_sites: Array = d.get("timed_sites", [])
	if timed_sites.is_empty():
		var ts_empty: Label = ui_theme.make_label(10)
		ts_empty.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		ts_empty.text = "No timed world wonders are pinned yet. Use Pin on Atlas below to chart a 14-day site."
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

	_section_hdr(left, "World Wonders & Timed Pins", "#58d2ec")
	var wrow := HFlowContainer.new()
	wrow.add_theme_constant_override("h_separation", 4)
	wrow.add_theme_constant_override("v_separation", 4)
	left.add_child(wrow)
	wrow.add_child(_mk_btn("Evolve Familiar", func() -> void: _do_action("evolve_familiar"), false, 10))
	wrow.add_child(_mk_btn("Cross-Breed Herb", func() -> void: _do_action("cross_breed"), false, 10))
	wrow.add_child(_mk_btn("Fuse Spirit Flame", func() -> void: _do_action("hunt_flame"), false, 10))
	wrow.add_child(_mk_btn("Pin Meteor on Atlas", func() -> void: _do_action("meteor"), false, 10))
	wrow.add_child(_mk_btn("Pin Mirage City", func() -> void: _do_action("mirage_city"), false, 10))
	wrow.add_child(_mk_btn("Pin Anomaly", func() -> void: _do_action("anomaly"), false, 10))
	wrow.add_child(_mk_btn("Pin Mijing Palace", func() -> void: _do_action("mijing"), true, 10))

	var is_night: bool = bool(d.get("is_night", false))
	_section_hdr(left, "Ghost Market (Nighttime Only: %s)" % ("OPEN" if is_night else "Closed Until Dusk"), "#c49bff")
	var gmrow := HFlowContainer.new()
	gmrow.add_theme_constant_override("h_separation", 4)
	gmrow.add_theme_constant_override("v_separation", 4)
	left.add_child(gmrow)
	for gm in [
		["fox_mask", "Fox Mask (45c)"],
		["gu_jar", "Gu Jar (50c)"],
		["venom_larva", "Venom Larva (16c)"],
		["mirage_silk", "Mirage Silk (95c)"],
	]:
		var gcode: String = gm[0]
		var gb := _mk_btn(gm[1], func() -> void: _do_action("ghost_market", 0, gcode), is_night, 10)
		gb.disabled = not is_night
		gmrow.add_child(gb)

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
	right.add_child(_mk_btn("Overreach Heaven's Veil (-HP/-5yr)", func() -> void: _do_action("divine_overreach"), false, 11))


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
