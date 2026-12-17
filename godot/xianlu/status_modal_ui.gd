extends Control
## Gameplay HUD, pooled context menu, inventory, 6-tab Elin Status Window, end screen & modals.

var sim: XianluSim

var top_panel: PanelContainer
var hud_label: Label
var help_label: Label
var info_label: Label
var hover_label: Label
var toolbar_box: HFlowContainer
var toolbar_buttons: Array[Dictionary] = []

var bottom_panel: PanelContainer
var log_label: Label

var menu_panel: PanelContainer
var menu_box: VBoxContainer
var menu_rows: Array[Dictionary] = []
var menu_footer_lbl: Label

var inv_panel: PanelContainer
var inv_box: VBoxContainer

var profile_panel: PanelContainer
var profile_frame: PanelContainer
var profile_portrait: TextureRect
var _profile_portrait_cache := []
var profile_no_portrait: Label
var profile_title: Label
var profile_probe_btn: Button
var profile_tabs_box: HFlowContainer
var profile_tab_btns: Array[Button] = []
var profile_gauges_box: GridContainer
var profile_gauge_cells: Array[Dictionary] = []
var profile_scroll: ScrollContainer
var profile_lines_box: VBoxContainer
var profile_footer: Label
var profile_close_btn: Button
var last_profile_title := ""
var last_profile_tab := -1

var end_panel: PanelContainer
var end_title: Label
var end_lines_box: VBoxContainer
var end_footer: Label
var end_load_btn: Button
var end_title_btn: Button

var modal_panel: PanelContainer
var modal_title: Label
var modal_scroll: ScrollContainer
var modal_lines_box: VBoxContainer
var modal_footer: Label
var modal_close_btn: Button
var last_modal_title := ""
var title_modal_kind := ""

var _theme
var _callbacks := {}


func _parse_json_dict(raw: String) -> Dictionary:
	var v: Variant = JSON.parse_string(raw)
	return v if v is Dictionary else {}


func build(_ui_layer: CanvasLayer, theme, callbacks: Dictionary) -> void:
	_theme = theme
	_callbacks = callbacks
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE

	# Top HUD bar
	top_panel = theme.make_panel()
	top_panel.anchor_right = 1.0
	top_panel.offset_left = 8
	top_panel.offset_top = 8
	top_panel.offset_right = -8
	add_child(top_panel)
	var top_vbox := VBoxContainer.new()
	top_vbox.add_theme_constant_override("separation", 3)
	top_panel.add_child(top_vbox)
	hud_label = theme.make_label(16)
	help_label = theme.make_label(13)
	info_label = theme.make_label(14)
	hover_label = theme.make_label(13)
	hover_label.visible = false
	top_vbox.add_child(hud_label)
	top_vbox.add_child(help_label)
	top_vbox.add_child(info_label)
	top_vbox.add_child(hover_label)

	toolbar_box = HFlowContainer.new()
	toolbar_box.add_theme_constant_override("h_separation", 6)
	toolbar_box.add_theme_constant_override("v_separation", 4)
	top_vbox.add_child(toolbar_box)
	var defs := [
		["Inv (i)", "inventory", false],
		["Cult (v)", "cultivation", false],
		["Med (m)", "meditate", false],
		["Craft (r)", "crafting", false],
		["Profile (f)", "profile", false],
		["Clan (t)", "family", false],
		["Overworld (Tab)", "overworld", false],
		["Sect (F6)", "sect", false],
		["Court (])", "court", false],
		["Chronicles (F7)", "chronicles", false],
		["Nemeses (F8)", "nemeses", false],
		["Controls (?)", "controls", true],
		["Save (F2)", "save", false],
		["Settings", "settings", false],
		["Title", "title", false],
	]
	for item in defs:
		var lbl := str(item[0])
		var act := str(item[1])
		var accent := bool(item[2])
		var btn: Button = theme.make_button(lbl, 12, accent)
		btn.focus_mode = Control.FOCUS_NONE
		btn.pressed.connect(func() -> void: _callbacks.toolbar_action.call(act))
		toolbar_box.add_child(btn)
		toolbar_buttons.append({"btn": btn, "accent": accent})

	# Bottom log bar
	bottom_panel = theme.make_panel()
	bottom_panel.anchor_top = 1.0
	bottom_panel.anchor_bottom = 1.0
	bottom_panel.anchor_right = 1.0
	bottom_panel.offset_left = 8
	bottom_panel.offset_top = -170
	bottom_panel.offset_right = -8
	bottom_panel.offset_bottom = -8
	add_child(bottom_panel)
	log_label = theme.make_label(14)
	bottom_panel.add_child(log_label)

	# Pooled floating context menu
	menu_panel = theme.make_panel()
	menu_panel.visible = false
	add_child(menu_panel)
	menu_box = VBoxContainer.new()
	menu_box.add_theme_constant_override("separation", 0)
	menu_panel.add_child(menu_box)
	menu_footer_lbl = theme.make_label(12)
	menu_footer_lbl.visible = false
	menu_box.add_child(menu_footer_lbl)

	# Inventory panel
	inv_panel = theme.make_panel()
	inv_panel.visible = false
	add_child(inv_panel)
	inv_box = VBoxContainer.new()
	inv_box.add_theme_constant_override("separation", 0)
	inv_panel.add_child(inv_box)

	# Profile / Status window (6-tab Elin style)
	profile_panel = theme.make_panel(12)
	profile_panel.visible = false
	profile_panel.anchor_left = 0.06
	profile_panel.anchor_right = 0.94
	profile_panel.anchor_top = 0.09
	profile_panel.anchor_bottom = 0.89
	add_child(profile_panel)
	var phbox := HBoxContainer.new()
	phbox.add_theme_constant_override("separation", 18)
	profile_panel.add_child(phbox)

	profile_frame = theme.make_panel()
	profile_frame.custom_minimum_size = Vector2(204, 204)
	profile_frame.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	phbox.add_child(profile_frame)
	var pcenter := CenterContainer.new()
	profile_frame.add_child(pcenter)
	profile_portrait = TextureRect.new()
	profile_portrait.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	profile_portrait.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	profile_portrait.custom_minimum_size = Vector2(192, 192)
	pcenter.add_child(profile_portrait)
	profile_no_portrait = theme.make_label(14)
	profile_no_portrait.text = "(no likeness)"
	pcenter.add_child(profile_no_portrait)

	var pvbox := VBoxContainer.new()
	pvbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	pvbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	pvbox.add_theme_constant_override("separation", 6)
	phbox.add_child(pvbox)

	var phead := HBoxContainer.new()
	phead.add_theme_constant_override("separation", 8)
	pvbox.add_child(phead)
	profile_title = theme.make_label(20)
	profile_title.autowrap_mode = TextServer.AUTOWRAP_OFF
	profile_title.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	profile_title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	phead.add_child(profile_title)
	profile_probe_btn = theme.make_button("Probe Aura (P)", 13, true)
	profile_probe_btn.focus_mode = Control.FOCUS_NONE
	profile_probe_btn.visible = false
	profile_probe_btn.pressed.connect(func() -> void:
		if sim != null:
			sim.trigger_ui_action("profile_probe")
	)
	phead.add_child(profile_probe_btn)
	profile_close_btn = theme.make_button("Close (Esc)", 13, false)
	profile_close_btn.focus_mode = Control.FOCUS_NONE
	profile_close_btn.pressed.connect(func() -> void:
		if sim != null:
			sim.key_input(KEY_ESCAPE, false)
	)
	phead.add_child(profile_close_btn)

	profile_tabs_box = HFlowContainer.new()
	profile_tabs_box.add_theme_constant_override("h_separation", 6)
	profile_tabs_box.add_theme_constant_override("v_separation", 4)
	pvbox.add_child(profile_tabs_box)

	profile_gauges_box = GridContainer.new()
	profile_gauges_box.columns = 2
	profile_gauges_box.add_theme_constant_override("h_separation", 14)
	profile_gauges_box.add_theme_constant_override("v_separation", 6)
	profile_gauges_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	pvbox.add_child(profile_gauges_box)

	profile_scroll = ScrollContainer.new()
	profile_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	profile_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	pvbox.add_child(profile_scroll)
	profile_lines_box = VBoxContainer.new()
	profile_lines_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	profile_lines_box.add_theme_constant_override("separation", 3)
	profile_scroll.add_child(profile_lines_box)

	profile_footer = theme.make_label(13)
	pvbox.add_child(profile_footer)

	# End screen overlay
	end_panel = theme.make_panel(14)
	end_panel.visible = false
	end_panel.anchor_left = 0.22
	end_panel.anchor_right = 0.78
	end_panel.anchor_top = 0.24
	add_child(end_panel)
	var evbox := VBoxContainer.new()
	evbox.alignment = BoxContainer.ALIGNMENT_CENTER
	evbox.add_theme_constant_override("separation", 8)
	end_panel.add_child(evbox)
	end_title = theme.make_label(28)
	end_title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	evbox.add_child(end_title)
	end_lines_box = VBoxContainer.new()
	end_lines_box.add_theme_constant_override("separation", 4)
	evbox.add_child(end_lines_box)
	end_footer = theme.make_label(14)
	end_footer.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	evbox.add_child(end_footer)
	var ebtns := HBoxContainer.new()
	ebtns.alignment = BoxContainer.ALIGNMENT_CENTER
	ebtns.add_theme_constant_override("separation", 12)
	evbox.add_child(ebtns)
	end_load_btn = theme.make_button("Load Quicksave (F3)", 14, false)
	end_load_btn.focus_mode = Control.FOCUS_NONE
	end_load_btn.pressed.connect(func() -> void:
		if sim != null:
			sim.trigger_ui_action("load")
	)
	ebtns.add_child(end_load_btn)
	end_title_btn = theme.make_button("Return to Title Screen", 14, true)
	end_title_btn.focus_mode = Control.FOCUS_NONE
	end_title_btn.pressed.connect(func() -> void: _callbacks.return_to_title.call())
	ebtns.add_child(end_title_btn)

	# Generic scrollable modal panel
	modal_panel = theme.make_panel(14)
	modal_panel.visible = false
	modal_panel.anchor_left = 0.12
	modal_panel.anchor_right = 0.88
	modal_panel.anchor_top = 0.10
	modal_panel.anchor_bottom = 0.88
	add_child(modal_panel)
	var mvbox := VBoxContainer.new()
	mvbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	mvbox.add_theme_constant_override("separation", 8)
	modal_panel.add_child(mvbox)

	var mhead := HBoxContainer.new()
	mvbox.add_child(mhead)
	modal_title = theme.make_label(22)
	modal_title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	mhead.add_child(modal_title)
	modal_close_btn = theme.make_button("Close (Esc)", 13, false)
	modal_close_btn.focus_mode = Control.FOCUS_NONE
	modal_close_btn.pressed.connect(func() -> void: _callbacks.close_modal.call())
	mhead.add_child(modal_close_btn)

	modal_scroll = ScrollContainer.new()
	modal_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	modal_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	mvbox.add_child(modal_scroll)
	modal_lines_box = VBoxContainer.new()
	modal_lines_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	modal_lines_box.add_theme_constant_override("separation", 3)
	modal_scroll.add_child(modal_lines_box)

	modal_footer = theme.make_label(13)
	mvbox.add_child(modal_footer)


func set_gameplay_visible(vis: bool) -> void:
	top_panel.visible = vis
	bottom_panel.visible = vis
	if not vis:
		menu_panel.visible = false
		inv_panel.visible = false
		profile_panel.visible = false
		end_panel.visible = false


func set_toolbar_visible(vis: bool) -> void:
	toolbar_box.visible = vis


func set_hover_text(summary: String) -> void:
	hover_label.visible = summary != ""
	hover_label.text = summary


func open_title_modal(kind: String) -> void:
	if sim == null:
		return
	title_modal_kind = kind
	var m: Dictionary = sim.controls_preview() if kind == "controls" else sim.mod_report_preview()
	display_modal_dict(m)


func close_modal(screen_playing: bool) -> void:
	if not screen_playing:
		modal_panel.visible = false
		title_modal_kind = ""
	elif sim != null:
		sim.key_input(KEY_ESCAPE, false)


func retheme(bg_col: Color, panel_col: Color, hi_col: Color, text_col: Color, dim_col: Color) -> void:
	hud_label.add_theme_font_size_override("font_size", _theme.scaled_font(16))
	help_label.add_theme_font_size_override("font_size", _theme.scaled_font(13))
	info_label.add_theme_font_size_override("font_size", _theme.scaled_font(14))
	hover_label.add_theme_font_size_override("font_size", _theme.scaled_font(13))
	log_label.add_theme_font_size_override("font_size", _theme.scaled_font(14))
	for item in toolbar_buttons:
		_theme.restyle_button(item.btn, bg_col, panel_col, hi_col, text_col, dim_col, bool(item.accent), 12)
	_theme.restyle_button(modal_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false)
	_theme.restyle_button(profile_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false)
	_theme.restyle_button(end_load_btn, bg_col, panel_col, hi_col, text_col, dim_col, false)
	_theme.restyle_button(end_title_btn, bg_col, panel_col, hi_col, text_col, dim_col, true)


func refresh_gameplay(vp: Vector2) -> void:
	var text_col: Color = _theme.role("ui_text")
	var dim_col: Color = _theme.role("ui_text_dim")
	var hi_col: Color = _theme.role("ui_highlight")
	var danger_col: Color = _theme.role("ui_danger")
	var panel_col: Color = _theme.role("ui_panel")
	panel_col.a = 0.88
	var bg_col: Color = _theme.role("ui_background")

	_theme.set_panel_bg(top_panel, panel_col, dim_col)
	_theme.set_panel_bg(bottom_panel, panel_col, dim_col)

	var h: Dictionary = _parse_json_dict(sim.hud_json())
	hud_label.text = str(h.get("status", ""))
	hud_label.add_theme_color_override("font_color", danger_col if bool(h.get("status_danger", false)) else text_col)
	help_label.text = str(h.get("help", ""))
	help_label.add_theme_color_override("font_color", dim_col)
	var info_str := str(h.get("info", ""))
	info_label.visible = info_str != ""
	info_label.text = info_str
	info_label.add_theme_color_override("font_color", hi_col)
	hover_label.add_theme_color_override("font_color", dim_col)

	var log_arr: PackedStringArray = PackedStringArray()
	for line in h.get("log_lines", []):
		log_arr.append(str(line))
	log_label.text = "\n".join(log_arr)
	log_label.add_theme_color_override("font_color", text_col)

	_refresh_menu(bg_col, panel_col, text_col, dim_col)
	_refresh_inventory(vp, bg_col, hi_col)
	_refresh_profile(bg_col, panel_col, text_col, hi_col, dim_col)
	_refresh_end_screen(bg_col, text_col, dim_col)
	display_modal_dict(_parse_json_dict(sim.modal_panel_json()))


func _refresh_menu(bg_col: Color, panel_col: Color, text_col: Color, dim_col: Color) -> void:
	var m: Dictionary = _parse_json_dict(sim.menu_json())
	if not bool(m.get("active", false)):
		menu_panel.visible = false
		return
	var rows: Array = m.rows
	menu_panel.visible = true
	menu_panel.position = Vector2(float(m.x), float(m.y))
	menu_panel.custom_minimum_size = Vector2(float(m.width), 0)
	_theme.set_panel_bg(menu_panel, bg_col, dim_col)

	var need := rows.size()
	while menu_rows.size() < need:
		var rp: PanelContainer = _theme.make_panel(4)
		var rl: Label = _theme.make_label(14)
		rp.add_child(rl)
		menu_box.add_child(rp)
		menu_rows.append({"panel": rp, "lbl": rl})

	var row_w := float(m.width) - 12.0
	var row_h := float(m.row_height)
	var font_sz: int = _theme.scaled_font(14)
	for i in menu_rows.size():
		var entry := menu_rows[i]
		var rp := entry.panel as PanelContainer
		rp.visible = i < need
		if rp.visible:
			var r: Dictionary = rows[i]
			var rl := entry.lbl as Label
			rp.custom_minimum_size = Vector2(row_w, row_h)
			_theme.set_panel_bg(rp, panel_col if bool(r.hovered) else Color(0, 0, 0, 0), Color(0, 0, 0, 0))
			rl.text = str(r.label)
			rl.add_theme_font_size_override("font_size", font_sz)
			rl.add_theme_color_override("font_color", text_col)

	if m.get("footer") != null and str(m.get("footer")) != "":
		menu_footer_lbl.visible = true
		menu_footer_lbl.text = str(m.footer)
		menu_footer_lbl.add_theme_font_size_override("font_size", _theme.scaled_font(12))
		menu_footer_lbl.add_theme_color_override("font_color", dim_col)
		menu_box.move_child(menu_footer_lbl, menu_box.get_child_count() - 1)
	else:
		menu_footer_lbl.visible = false


func _refresh_inventory(vp: Vector2, bg_col: Color, hi_col: Color) -> void:
	var inv: Dictionary = _parse_json_dict(sim.inventory_panel_json(vp.x, vp.y))
	if not bool(inv.get("active", false)):
		inv_panel.visible = false
		return
	inv_panel.visible = true
	inv_panel.position = Vector2(float(inv.x), float(inv.y))
	inv_panel.custom_minimum_size = Vector2(float(inv.width), 0)
	_theme.set_panel_bg(inv_panel, bg_col, hi_col)
	var rows: Array = inv.rows
	_theme.ensure_label_pool(inv_box, rows.size(), 14)
	var w := float(inv.width) - 16.0
	var rh := float(inv.row_height)
	for i in rows.size():
		var r: Dictionary = rows[i]
		var lbl := inv_box.get_child(i) as Label
		lbl.custom_minimum_size = Vector2(w, rh)
		lbl.text = str(r.label)
		lbl.add_theme_color_override("font_color", _theme.slot_color(int(r.slot)))


func _refresh_profile(bg_col: Color, panel_col: Color, text_col: Color, hi_col: Color, dim_col: Color) -> void:
	var p: Dictionary = _parse_json_dict(sim.profile_panel_json())
	if not bool(p.get("active", false)):
		profile_panel.visible = false
		last_profile_title = ""
		last_profile_tab = -1
		return
	profile_panel.visible = true
	_theme.set_panel_bg(profile_panel, bg_col, hi_col)
	_theme.set_panel_bg(profile_frame, panel_col, dim_col)
	var title_s := str(p.title)
	var active_tab := int(p.get("active_tab", 0))
	if title_s != last_profile_title or active_tab != last_profile_tab:
		last_profile_title = title_s
		last_profile_tab = active_tab
		profile_scroll.scroll_vertical = 0
	profile_title.text = title_s
	profile_title.add_theme_font_size_override("font_size", _theme.scaled_font(20))
	profile_title.add_theme_color_override("font_color", hi_col)

	var can_probe := bool(p.get("can_probe", false))
	profile_probe_btn.visible = can_probe
	_theme.restyle_button(profile_probe_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 13)
	_theme.restyle_button(profile_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 13)

	var tabs_raw: Array = p.get("tabs", [])
	var tabs := PackedStringArray()
	for t in tabs_raw:
		tabs.append(str(t))
	while profile_tab_btns.size() < tabs.size():
		var idx := profile_tab_btns.size()
		var tb: Button = _theme.make_button("", 12, false)
		tb.focus_mode = Control.FOCUS_NONE
		tb.pressed.connect(func() -> void:
			if sim != null:
				sim.trigger_ui_action("profile_tab:%d" % idx)
		)
		profile_tabs_box.add_child(tb)
		profile_tab_btns.append(tb)
	for i in profile_tab_btns.size():
		var tb := profile_tab_btns[i]
		tb.visible = i < tabs.size()
		if tb.visible:
			tb.text = tabs[i]
			_theme.restyle_button(tb, bg_col, panel_col, hi_col, text_col, dim_col, i == active_tab, 12)

	var gauges: Array = p.get("gauges", [])
	profile_gauges_box.visible = not gauges.is_empty()
	while profile_gauge_cells.size() < gauges.size():
		var cell := VBoxContainer.new()
		cell.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		cell.add_theme_constant_override("separation", 2)
		var hdr := HBoxContainer.new()
		cell.add_child(hdr)
		var lbl: Label = _theme.make_label(12)
		lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
		lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		hdr.add_child(lbl)
		var val: Label = _theme.make_label(12)
		val.autowrap_mode = TextServer.AUTOWRAP_OFF
		val.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		hdr.add_child(val)
		var bar := ProgressBar.new()
		bar.custom_minimum_size = Vector2(0, 10)
		bar.min_value = 0.0
		bar.max_value = 1.0
		bar.show_percentage = false
		var bg_sb := StyleBoxFlat.new()
		bg_sb.border_width_left = 1
		bg_sb.border_width_right = 1
		bg_sb.border_width_top = 1
		bg_sb.border_width_bottom = 1
		bar.add_theme_stylebox_override("background", bg_sb)
		var fill_sb := StyleBoxFlat.new()
		bar.add_theme_stylebox_override("fill", fill_sb)
		cell.add_child(bar)
		profile_gauges_box.add_child(cell)
		profile_gauge_cells.append({ "box": cell, "lbl": lbl, "val": val, "bar": bar, "bg": bg_sb, "fill": fill_sb })

	var cap_sz: int = _theme.scaled_font(12)
	for i in profile_gauge_cells.size():
		var c: Dictionary = profile_gauge_cells[i]
		var box := c.box as VBoxContainer
		box.visible = i < gauges.size()
		if box.visible:
			var g: Dictionary = gauges[i]
			var lbl := c.lbl as Label
			var val := c.val as Label
			var bar := c.bar as ProgressBar
			var bg_sb := c.bg as StyleBoxFlat
			var fill_sb := c.fill as StyleBoxFlat
			lbl.text = str(g.get("label", ""))
			lbl.add_theme_font_size_override("font_size", cap_sz)
			lbl.add_theme_color_override("font_color", text_col)
			val.text = str(g.get("value_text", ""))
			val.add_theme_font_size_override("font_size", cap_sz)
			val.add_theme_color_override("font_color", _theme.slot_color(int(g.get("slot", 0))))
			bar.value = clampf(float(g.get("ratio", 0.0)), 0.0, 1.0)
			bg_sb.bg_color = bg_col.darkened(0.25)
			bg_sb.border_color = dim_col
			fill_sb.bg_color = _theme.slot_color(int(g.get("slot", 0)))

	var psize := int(p.get("portrait_size", 0))
	var rgba: PackedByteArray = sim.profile_portrait_rgba() if psize > 0 else PackedByteArray()
	if _theme.update_rgba_texture(profile_portrait, _profile_portrait_cache, psize, psize, rgba):
		profile_portrait.visible = true
		profile_no_portrait.visible = false
	else:
		profile_portrait.visible = false
		profile_no_portrait.visible = true
		profile_no_portrait.add_theme_color_override("font_color", dim_col)

	var lines: Array = p.lines
	_theme.ensure_label_pool(profile_lines_box, lines.size(), 14)
	for i in lines.size():
		var r: Dictionary = lines[i]
		var lbl := profile_lines_box.get_child(i) as Label
		lbl.text = str(r.text)
		lbl.add_theme_color_override("font_color", _theme.slot_color(int(r.slot)))
	profile_footer.text = str(p.get("footer", ""))
	profile_footer.add_theme_color_override("font_color", dim_col)


func _refresh_end_screen(bg_col: Color, text_col: Color, dim_col: Color) -> void:
	var e: Dictionary = _parse_json_dict(sim.end_screen_json())
	if not bool(e.get("active", false)):
		end_panel.visible = false
		return
	end_panel.visible = true
	_theme.set_panel_bg(end_panel, bg_col, _theme.role("ui_highlight"))
	end_title.text = str(e.title)
	end_title.add_theme_color_override("font_color", _theme.slot_color(int(e.title_slot)))
	var lines_raw: Array = e.get("lines", [])
	_theme.ensure_label_pool(end_lines_box, lines_raw.size(), 16)
	for i in lines_raw.size():
		var lbl := end_lines_box.get_child(i) as Label
		lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		lbl.text = str(lines_raw[i])
		lbl.add_theme_color_override("font_color", text_col)
	end_footer.text = str(e.footer)
	end_footer.add_theme_color_override("font_color", dim_col)


func display_modal_dict(m: Dictionary) -> void:
	if (m.has("active") and not bool(m.get("active", false))) or not m.has("title"):
		modal_panel.visible = false
		last_modal_title = ""
		return
	var bg_col: Color = _theme.role("ui_background")
	var hi_col: Color = _theme.role("ui_highlight")
	var dim_col: Color = _theme.role("ui_text_dim")
	modal_panel.visible = true
	_theme.set_panel_bg(modal_panel, bg_col, hi_col)
	var title_s := str(m.title)
	if title_s != last_modal_title:
		last_modal_title = title_s
		modal_scroll.scroll_vertical = 0
	modal_title.text = title_s
	modal_title.add_theme_color_override("font_color", hi_col)
	var lines: Array = m.lines
	_theme.ensure_label_pool(modal_lines_box, lines.size(), 14)
	for i in lines.size():
		var r: Dictionary = lines[i]
		var lbl := modal_lines_box.get_child(i) as Label
		lbl.text = str(r.text)
		lbl.add_theme_color_override("font_color", _theme.slot_color(int(r.slot)))
	modal_footer.text = str(m.get("footer", ""))
	modal_footer.add_theme_color_override("font_color", dim_col)
