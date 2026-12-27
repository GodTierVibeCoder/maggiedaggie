class_name JianghuStudiosUI
extends Control
## Phase 6 (v0.5.30): Split-Pane Visual Jianghu Studios (replaces all five 1–9 text modals):
##   1. Fabao & Cauldron (N)      , Benming Fabao pedestal, physical Spirit Avatar, 3-Slot 5-Element Cauldron & Notebook, Puppets, Gu Jar, Wine & Zither
##   2. Physician & Dianxue (P)   , Pixel-art acupoint body chart, targeted Silver-Needle & Three-Corpse Leashes, 5-Phase Chemistry, Bloodline & Spirit-Ice Crisis Wakeup
##   3. Nemesis Pyramid (F8)      , 5-tier Shadow-of-Mordor rival pyramid with 96x96 3-state portraits, Blood-Brothers, Pin on Atlas & Shadow Contract
##   4. Tianji Scrolls (L)        , 4-Roll leaderboard cards with 96x96 3-state portraits + side-by-side True vs. Masked Identity Desk (E4)
##   5. Clan & Lineage (t)        , 4-generation visual family/oath tree with live & sepia-memorial 96x96 portraits, Heir Succession & Heirloom Vault

signal action_performed(res: Dictionary)
signal atlas_spotlight_requested(x: int, y: int, label: String)
signal compendium_requested(cat: int, query: String)

const BodyTabsScript = preload("res://jianghu_studios_body_tabs.gd")
const WorldTabsScript = preload("res://jianghu_studios_world_tabs.gd")
const MAX_PORTRAIT_CACHE := 48

const TAB_DEFS := [
	["natal", "Fabao & Cauldron (Shift+N)"],
	["physician", "Physician & Dianxue (Shift+P)"],
	["nemeses", "Nemesis Pyramid (F8)"],
	["tianji", "Tianji Scrolls (Shift+L)"],
	["almanac", "Jianghu Almanac"],
	["clan", "Clan & Lineage (t)"],
]

const ACUPOINT_NODES := [
	["mute", "Tanzhong", Vector2i(54, 41), "Silences Qi Arts"],
	["disarm", "Quchi", Vector2i(31, 53), "Disarms Weapon"],
	["rupture", "Dantian", Vector2i(54, 60), "3-Turn Delayed Rupture"],
	["root", "Yongquan", Vector2i(44, 113), "Immobilizes Steps"],
]



var ui_theme: RefCounted = null
var sim: Object = null

var active_tab: String = "tianji"
var _cur_mat: String = "silk"
var is_touch_mode: bool = false
var _last_data: Dictionary = {}
var _tex_cache: Dictionary = {}
var _tex_cache_lru: Array[String] = []
var _last_raw_key := ""

# Per-tab interactive selections
var _cauldron_slots: Array[int] = [0, 0, 0]
var _cauldron_fire: String = "steady"
var _selected_bind_sid: int = 0
var _selected_acupoint: String = "mute"
var _selected_med_target_sid: int = 0
var _selected_nemesis_id: int = 0
var _tianji_board: String = "heaven"
var _selected_clan_kind: String = "" # "member" | "ancestor" | "player"
var _selected_clan_id: int = 0
var _clan_oath_kind: String = "non_aggression"
var _clan_oath_clause: String = "standard"
var _clan_oath_target_sid: int = 0
var _selected_gu_id: int = 0
var _selected_nurture_mat_sid: int = 0
var _selected_blood_essence_sid: int = 0

# Shell nodes
var dim_rect: ColorRect
var window_panel: PanelContainer
var left_card_panel: PanelContainer
var right_card_panel: PanelContainer
var close_hdr_btn: Button
var tab_btns: Dictionary = {}
var toast_lbl: Label
var left_scroll: ScrollContainer
var left_vbox: VBoxContainer
var right_scroll: ScrollContainer
var right_vbox: VBoxContainer
var top_alert_panel: PanelContainer
var top_alert_lbl: Label
var _mobile_pane_bar: HBoxContainer
var _mobile_pane_btns: Array[Button] = []
var _mobile_pane: int = 0
var top_safe_margin: float = 0.0
var sfx_node: Node = null


func _play_ui_sfx(cue: String) -> void:
	if sfx_node != null and sfx_node.has_method("play_cue"):
		sfx_node.play_cue(cue)


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	z_index = 43
	visible = false


func setup(theme_ref: RefCounted, sim_ref: Object) -> void:
	ui_theme = theme_ref
	sim = sim_ref
	set_anchors_preset(Control.PRESET_FULL_RECT)
	_build_shell()


func apply_layout() -> void:
	if window_panel == null:
		return
	var vp := get_viewport().get_visible_rect().size
	if vp.x < 10.0:
		vp = Vector2(1280, 720)
	var mobile := is_touch_mode or vp.x < 920.0
	var pad_y := 8.0 if mobile else 20.0
	var avail_h := maxf(180.0, vp.y - top_safe_margin - pad_y * 2.0)
	var pw := vp.x - 16.0 if mobile else minf(1140.0, vp.x - 40.0)
	var ph := avail_h if mobile else minf(660.0, avail_h)
	window_panel.custom_minimum_size = Vector2(pw, ph)
	window_panel.size = Vector2(pw, ph)
	window_panel.position = Vector2((vp.x - pw) * 0.5, top_safe_margin + maxf(2.0, (vp.y - top_safe_margin - ph) * 0.5))
	if _mobile_pane_bar != null:
		_mobile_pane_bar.visible = mobile
		if mobile:
			if left_card_panel != null:
				left_card_panel.visible = (_mobile_pane == 0)
			if right_card_panel != null:
				right_card_panel.visible = (_mobile_pane == 1)
			for i in _mobile_pane_btns.size():
				_style_tab(_mobile_pane_btns[i], i == _mobile_pane)
		else:
			if left_card_panel != null:
				left_card_panel.visible = true
			if right_card_panel != null:
				right_card_panel.visible = true


func open_tab(tab_name: String) -> void:
	var mapped := tab_name
	match tab_name:
		"fabao", "alchemy": mapped = "natal"
		"arts", "medicine": mapped = "physician"
		"nemesis", "rivals": mapped = "nemeses"
		"scrolls": mapped = "tianji"
		"journal", "rumors": mapped = "almanac"
		"family", "lineage": mapped = "clan"
	if mapped not in ["natal", "physician", "nemeses", "tianji", "almanac", "clan"]:
		mapped = "tianji"
	active_tab = mapped
	_last_raw_key = ""
	var mat := "silk"
	if mapped in ["natal", "physician"]:
		mat = "jade"
	elif mapped == "nemeses":
		mat = "obsidian"
	_cur_mat = mat
	if window_panel != null and ui_theme != null:
		ui_theme.apply_panel_material(window_panel, _cur_mat, 12)
	if left_card_panel != null and ui_theme != null:
		ui_theme.apply_card_material(left_card_panel, _cur_mat, 8, 8)
	if right_card_panel != null and ui_theme != null:
		ui_theme.apply_card_material(right_card_panel, _cur_mat, 8, 8)
	if close_hdr_btn != null and ui_theme != null:
		ui_theme.style_button(close_hdr_btn, _cur_mat, false, 11)
	var was_open := visible
	visible = true
	if toast_lbl != null:
		toast_lbl.visible = false
	_play_ui_sfx("scroll_read" if was_open else "ui_open")
	apply_layout()
	refresh()


func toggle_tab(tab_name: String) -> void:
	var norm := tab_name
	match tab_name:
		"fabao", "alchemy": norm = "natal"
		"arts", "medicine": norm = "physician"
		"nemesis", "rivals": norm = "nemeses"
		"scrolls": norm = "tianji"
		"journal", "rumors": norm = "almanac"
		"family", "lineage": norm = "clan"
	if visible and active_tab == norm:
		close_panel()
	else:
		open_tab(norm)


func close_panel() -> void:
	visible = false


func _build_shell() -> void:
	dim_rect = ColorRect.new()
	dim_rect.set_anchors_preset(Control.PRESET_FULL_RECT)
	dim_rect.color = Color(0.015, 0.02, 0.03, 0.72)
	dim_rect.mouse_filter = Control.MOUSE_FILTER_STOP
	dim_rect.gui_input.connect(func(ev: InputEvent) -> void:
		if ev is InputEventMouseButton and ev.pressed and ev.button_index == MOUSE_BUTTON_LEFT:
			close_panel()
	)
	add_child(dim_rect)

	window_panel = ui_theme.make_panel(12, true, "silk") if ui_theme != null else _card(Color(0.06, 0.08, 0.105, 0.99), Color.html("#d4af5c"), 10, 12)
	add_child(window_panel)

	var root := VBoxContainer.new()
	root.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	root.size_flags_vertical = Control.SIZE_EXPAND_FILL
	root.add_theme_constant_override("separation", 8)
	window_panel.add_child(root)

	# Top Title + 5 Tabs + Close
	var hdr := HBoxContainer.new()
	hdr.add_theme_constant_override("separation", 6)
	root.add_child(hdr)

	var title := _lbl("Jianghu Studios", 15, Color.html("#f2d891"), false)
	title.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	hdr.add_child(title)

	var tflow := HFlowContainer.new()
	tflow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tflow.add_theme_constant_override("h_separation", 4)
	tflow.add_theme_constant_override("v_separation", 3)
	hdr.add_child(tflow)
	for td in TAB_DEFS:
		var tid: String = td[0]
		var tlbl: String = td[1]
		var b := _btn(tlbl, 10, false)
		b.custom_minimum_size = Vector2(0, 26)
		b.pressed.connect(func() -> void: open_tab(tid))
		tflow.add_child(b)
		b.set_meta("tut_id", "tab:" + str(tid))
		tab_btns[tid] = b

	var help_btn := _btn("?", 11, false)
	help_btn.tooltip_text = "Open Dao Compendium (Jianghu & Almanac)"
	help_btn.custom_minimum_size = Vector2(28, 30)
	help_btn.pressed.connect(func() -> void: compendium_requested.emit(2, ""))
	hdr.add_child(help_btn)
	close_hdr_btn = _btn("✕ Close", 11, false)
	close_hdr_btn.custom_minimum_size = Vector2(74, 30)
	close_hdr_btn.pressed.connect(close_panel)
	hdr.add_child(close_hdr_btn)

	top_alert_panel = _card(Color(0.28, 0.08, 0.08, 0.98), Color.html("#e06060"), 6, 6)
	top_alert_panel.visible = false
	root.add_child(top_alert_panel)
	top_alert_lbl = _lbl("", 11, Color.html("#ffd2d2"), true)
	top_alert_panel.add_child(top_alert_lbl)

	toast_lbl = _lbl("", 11, Color.html("#8ee8c8"), true)
	toast_lbl.visible = false
	root.add_child(toast_lbl)

	# Compact mobile pane switcher (shown only on <920px / touch mode)
	_mobile_pane_bar = HBoxContainer.new()
	_mobile_pane_bar.visible = false
	_mobile_pane_bar.add_theme_constant_override("separation", 6)
	root.add_child(_mobile_pane_bar)
	_mobile_pane_btns.clear()
	for pi in range(2):
		var p_idx := pi
		var pb := _btn("Left Pane" if pi == 0 else "Right Pane", 10, pi == 0)
		pb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		pb.custom_minimum_size = Vector2(0, 26)
		pb.pressed.connect(func() -> void:
			_mobile_pane = p_idx
			apply_layout()
		)
		_mobile_pane_bar.add_child(pb)
		_mobile_pane_btns.append(pb)

	# Split-Pane Body
	var body := HBoxContainer.new()
	body.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	root.add_child(body)

	left_card_panel = _card(Color(0.075, 0.10, 0.13, 0.96), Color(0.32, 0.39, 0.45, 0.72), 8, 8)
	left_card_panel.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_card_panel.size_flags_vertical = Control.SIZE_EXPAND_FILL
	left_card_panel.size_flags_stretch_ratio = 1.08
	body.add_child(left_card_panel)

	left_scroll = ScrollContainer.new()
	left_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	left_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	if ui_theme != null:
		ui_theme.configure_touch_scroll(left_scroll)
	left_card_panel.add_child(left_scroll)

	left_vbox = VBoxContainer.new()
	left_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_vbox.add_theme_constant_override("separation", 8)
	left_scroll.add_child(left_vbox)

	right_card_panel = _card(Color(0.07, 0.095, 0.12, 0.96), Color(0.48, 0.42, 0.25, 0.72), 8, 8)
	right_card_panel.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_card_panel.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_card_panel.size_flags_stretch_ratio = 1.0
	body.add_child(right_card_panel)

	right_scroll = ScrollContainer.new()
	right_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	if ui_theme != null:
		ui_theme.configure_touch_scroll(right_scroll)
	right_card_panel.add_child(right_scroll)

	right_vbox = VBoxContainer.new()
	right_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_vbox.add_theme_constant_override("separation", 8)
	right_scroll.add_child(right_vbox)

	apply_layout()


func refresh() -> void:
	if not visible or sim == null:
		return
	for tid in tab_btns:
		_style_tab(tab_btns[tid], tid == active_tab)
	var sub_arg := ""
	if active_tab == "natal":
		sub_arg = "%d,%d,%d|%s" % [_cauldron_slots[0], _cauldron_slots[1], _cauldron_slots[2], _cauldron_fire]
	elif active_tab == "tianji":
		sub_arg = _tianji_board
	var raw: String = sim.jianghu_studio_json(active_tab, sub_arg)
	var rk := "%s|%s|%d|%d|%s|%d|%d|%s|%d|%d|%d|%s" % [
		active_tab, sub_arg, _selected_bind_sid, _selected_nurture_mat_sid,
		_selected_acupoint, _selected_med_target_sid, _selected_nemesis_id,
		_selected_clan_kind, _selected_clan_id, _selected_gu_id,
		_selected_blood_essence_sid, raw
	]
	if rk == _last_raw_key:
		return
	var parsed = JSON.parse_string(raw)
	if not (parsed is Dictionary) or not bool(parsed.get("ok", false)):
		return
	_last_raw_key = rk
	_last_data = parsed
	_clear(left_vbox)
	_clear(right_vbox)
	top_alert_panel.visible = false
	match active_tab:
		"natal": BodyTabsScript.render_natal(self, parsed)
		"physician": BodyTabsScript.render_physician(self, parsed)
		"nemeses": WorldTabsScript.render_nemeses(self, parsed)
		"tianji": WorldTabsScript.render_tianji(self, parsed)
		"almanac": WorldTabsScript.render_almanac(self, parsed)
		"clan": WorldTabsScript.render_clan(self, parsed)


func _do_action(act: String, arg1: int, arg2: String) -> void:
	if sim == null:
		return
	var raw: String = sim.jianghu_studio_action(active_tab, act, arg1, arg2)
	var parsed = JSON.parse_string(raw)
	if parsed is Dictionary:
		var ok := bool(parsed.get("ok", false))
		var msg := str(parsed.get("message", ""))
		if msg != "":
			toast_lbl.text = msg
			toast_lbl.visible = true
			toast_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8") if ok else Color.html("#f08080"))
		action_performed.emit(parsed)
	refresh()



func _on_world_depth_done(res: Dictionary) -> void:
	var ok := bool(res.get("ok", false))
	var msg := str(res.get("message", ""))
	if msg != "":
		toast_lbl.text = msg
		toast_lbl.visible = true
		toast_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8") if ok else Color.html("#f08080"))
	_last_raw_key = ""
	action_performed.emit(res)
	refresh()


# ==============================================================================
# Helpers
# ==============================================================================
func _portrait_rect(kind: String, id_val: int, sz: Vector2, border: Color) -> PanelContainer:
	var frame := _card(Color(0.035, 0.045, 0.06, 1.0), border, 4, 2)
	var tex := TextureRect.new()
	tex.custom_minimum_size = sz
	tex.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	tex.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	tex.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	var key := "%s:%d" % [kind, id_val]
	var bytes: PackedByteArray = sim.jianghu_portrait_rgba(kind, id_val)
	if bytes.size() == 96 * 96 * 4:
		var img := Image.create_from_data(96, 96, false, Image.FORMAT_RGBA8, bytes)
		if _tex_cache.has(key):
			var itex: ImageTexture = _tex_cache[key]
			itex.update(img)
			tex.texture = itex
			var old_i := _tex_cache_lru.find(key)
			if old_i >= 0:
				_tex_cache_lru.remove_at(old_i)
			_tex_cache_lru.append(key)
		else:
			var ntex := ImageTexture.create_from_image(img)
			_tex_cache[key] = ntex
			_tex_cache_lru.append(key)
			while _tex_cache_lru.size() > MAX_PORTRAIT_CACHE:
				var evict_k: String = _tex_cache_lru.pop_front()
				_tex_cache.erase(evict_k)
			tex.texture = ntex
	frame.add_child(tex)
	return frame


func _elem_color(el: String) -> Color:
	match el:
		"Fire": return Color.html("#e0684c")
		"Water": return Color.html("#52a8e0")
		"Metal": return Color.html("#d4c080")
		"Earth": return Color.html("#b08a58")
		_: return Color.html("#5ec27e")


func _section(parent: VBoxContainer, heading: String) -> VBoxContainer:
	var card := _card(Color(0.055, 0.075, 0.098, 0.96), Color(0.28, 0.35, 0.42, 0.65), 6, 8)
	parent.add_child(card)
	var vb := VBoxContainer.new()
	vb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	vb.add_theme_constant_override("separation", 5)
	card.add_child(vb)
	vb.add_child(_lbl(heading, 12, Color.html("#f2d891"), true))
	return vb


func _card(_bg: Color, _border: Color, _rad: int, pad: int) -> PanelContainer:
	if ui_theme != null:
		return ui_theme.make_card(_cur_mat, pad, pad)
	var p := PanelContainer.new()
	var s := StyleBoxFlat.new()
	s.bg_color = _bg
	s.border_color = _border
	s.set_border_width_all(1)
	s.content_margin_left = pad
	s.content_margin_right = pad
	s.content_margin_top = pad
	s.content_margin_bottom = pad
	p.add_theme_stylebox_override("panel", s)
	return p


func _pill(txt: String, col: Color) -> PanelContainer:
	var p := _card(col * Color(0.25, 0.25, 0.25, 0.9), col, 4, 3)
	var l := _lbl(txt, 10, col.lightened(0.32), false)
	p.add_child(l)
	return p


func _lbl(txt: String, sz: int, col: Color, wrap: bool) -> Label:
	var l := Label.new()
	l.text = txt
	l.add_theme_font_size_override("font_size", sz)
	l.add_theme_color_override("font_color", col)
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART if wrap else TextServer.AUTOWRAP_OFF
	return l


func _btn(txt: String, sz: int, active: bool) -> Button:
	var b := Button.new()
	b.text = txt
	b.focus_mode = Control.FOCUS_NONE
	b.add_theme_font_size_override("font_size", sz)
	b.clip_text = false
	_style_tab(b, active)
	return b


func _style_tab(b: Button, active: bool) -> void:
	if ui_theme != null:
		ui_theme.style_button(b, _cur_mat, active, b.get_theme_font_size("font_size"))
		return
	var s := StyleBoxFlat.new()
	s.bg_color = Color(0.18, 0.24, 0.22, 1.0) if active else Color(0.08, 0.11, 0.14, 0.96)
	s.border_color = Color.html("#d4af5c") if active else Color(0.30, 0.37, 0.44, 0.72)
	s.set_border_width_all(1)
	s.content_margin_left = 8
	s.content_margin_right = 8
	s.content_margin_top = 4
	s.content_margin_bottom = 4
	b.add_theme_stylebox_override("normal", s)
	b.add_theme_color_override("font_color", Color.html("#f8e4a8") if active else Color.html("#d8dfe6"))


func _bar(col: Color, h: float) -> ProgressBar:
	if ui_theme != null:
		return ui_theme.make_bar(col, int(h), _cur_mat)
	var pb := ProgressBar.new()
	pb.show_percentage = false
	pb.custom_minimum_size = Vector2(0, h)
	return pb


func _clear(node: Node) -> void:
	for c in node.get_children():
		node.remove_child(c)
		c.queue_free()


func cleanup_refs() -> void:
	_tex_cache.clear()
	_tex_cache_lru.clear()
	_last_data.clear()
	ui_theme = null
	sim = null
