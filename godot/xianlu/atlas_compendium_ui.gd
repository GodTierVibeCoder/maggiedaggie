extends RefCounted
## Interactive Continental World Atlas & Searchable Dao Compendium modals.

var _host

var world_atlas_panel: PanelContainer
var world_atlas_title: Label
var world_atlas_close_btn: Button
var world_atlas_tab_btns: Array[Button] = []
var world_atlas_zoom_btns: Array[Button] = []
var world_atlas_scroll: ScrollContainer
var world_atlas_arr_scroll: ScrollContainer
var world_atlas_tex: TextureRect
var _world_atlas_cache := []
var world_atlas_info_lbl: Label
var world_atlas_footer_lbl: Label
var world_atlas_arrays_box: VBoxContainer
var world_atlas_overlay_mode := 0
var world_atlas_zoom := 1
var _world_atlas_w := 220
var _world_atlas_h := 140
var _world_atlas_base_title := "Continental World Atlas"
var _atlas_press_pos := Vector2.ZERO
var _atlas_has_press := false
var _atlas_pending_tile := Vector2i(-1, -1)
var _atlas_pending_array_id := -1

var compendium_panel: PanelContainer
var compendium_title_lbl: Label
var compendium_search: LineEdit
var compendium_clear_btn: Button
var compendium_close_btn: Button
var compendium_tab_btns: Array[Button] = []
var compendium_rich: RichTextLabel
var compendium_footer_lbl: Label
var compendium_category := 0


func build_world_atlas(host, theme) -> PanelContainer:
	_host = host
	world_atlas_panel = theme.make_panel(12, true)
	world_atlas_panel.visible = false
	world_atlas_panel.anchor_left = 0.04
	world_atlas_panel.anchor_right = 0.96
	world_atlas_panel.anchor_top = 0.06
	world_atlas_panel.anchor_bottom = 0.94
	host.add_child(world_atlas_panel)

	var vbox := VBoxContainer.new()
	vbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	vbox.add_theme_constant_override("separation", 6)
	world_atlas_panel.add_child(vbox)

	var hdr := HBoxContainer.new()
	hdr.add_theme_constant_override("separation", 6)
	host._bind_panel_drag(hdr, world_atlas_panel, "world_atlas")
	vbox.add_child(hdr)
	world_atlas_title = theme.make_label(20)
	world_atlas_title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hdr.add_child(world_atlas_title)

	var tabs := ["Terrain & Provinces", "Faction Territory", "Spirit-Vein Density", "Landmarks & Fog"]
	for i in tabs.size():
		var tidx := i
		var b: Button = theme.make_button(tabs[i], 12, i == 0)
		b.focus_mode = Control.FOCUS_NONE
		b.pressed.connect(func() -> void:
			world_atlas_overlay_mode = tidx
			refresh_world_atlas(_world_atlas_base_title)
		)
		hdr.add_child(b)
		world_atlas_tab_btns.append(b)

	for zi in [1, 2, 3]:
		var zval: int = zi
		var zb: Button = theme.make_button("%dx" % zval, 12, zval == 1)
		zb.focus_mode = Control.FOCUS_NONE
		zb.pressed.connect(func() -> void:
			world_atlas_zoom = zval
			refresh_world_atlas(_world_atlas_base_title)
		)
		hdr.add_child(zb)
		world_atlas_zoom_btns.append(zb)

	var step_btn: Button = theme.make_button("Step Overworld (Tab)", 11, false)
	step_btn.focus_mode = Control.FOCUS_NONE
	step_btn.pressed.connect(func() -> void:
		if _host._callbacks.has("toolbar_action"):
			_host._callbacks.toolbar_action.call("overworld")
	)
	hdr.add_child(step_btn)

	var eco_btn: Button = theme.make_button("Ecology (E)", 11, false)
	eco_btn.focus_mode = Control.FOCUS_NONE
	eco_btn.pressed.connect(func() -> void:
		if _host._callbacks.has("toolbar_action"):
			_host._callbacks.toolbar_action.call("ecology_hub")
	)
	hdr.add_child(eco_btn)

	world_atlas_close_btn = theme.make_button("Close (Esc)", 12, false)
	world_atlas_close_btn.focus_mode = Control.FOCUS_NONE
	world_atlas_close_btn.pressed.connect(func() -> void:
		if _host.sim != null:
			_host.sim.trigger_ui_action("world_atlas")
	)
	hdr.add_child(world_atlas_close_btn)

	var body := HBoxContainer.new()
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	vbox.add_child(body)

	world_atlas_scroll = ScrollContainer.new()
	world_atlas_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	world_atlas_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_child(world_atlas_scroll)

	world_atlas_tex = TextureRect.new()
	world_atlas_tex.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	world_atlas_tex.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	world_atlas_tex.stretch_mode = TextureRect.STRETCH_SCALE
	world_atlas_tex.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	world_atlas_tex.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	world_atlas_tex.mouse_filter = Control.MOUSE_FILTER_PASS
	world_atlas_tex.gui_input.connect(_on_world_atlas_input)
	world_atlas_scroll.add_child(world_atlas_tex)
	theme.configure_touch_scroll(world_atlas_scroll)

	var side := VBoxContainer.new()
	side.custom_minimum_size = Vector2(290, 0)
	side.add_theme_constant_override("separation", 6)
	body.add_child(side)

	world_atlas_info_lbl = theme.make_label(13)
	side.add_child(world_atlas_info_lbl)

	var arr_hdr: Label = theme.make_label(13)
	arr_hdr.text = "Provincial Teleport Arrays & Major Sites:"
	side.add_child(arr_hdr)

	var arr_scroll := ScrollContainer.new()
	arr_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	arr_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	side.add_child(arr_scroll)
	world_atlas_arr_scroll = arr_scroll
	world_atlas_arrays_box = VBoxContainer.new()
	world_atlas_arrays_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	theme.configure_touch_scroll(arr_scroll)
	world_atlas_arrays_box.add_theme_constant_override("separation", 4)
	arr_scroll.add_child(world_atlas_arrays_box)

	world_atlas_footer_lbl = theme.make_label(13)
	vbox.add_child(world_atlas_footer_lbl)
	return world_atlas_panel


func _atlas_coords_from_pos(pos: Vector2) -> Vector2i:
	var sz := world_atlas_tex.size
	if sz.x <= 0.0 or sz.y <= 0.0:
		return Vector2i(-1, -1)
	var tx := clampi(int(floor(pos.x * float(_world_atlas_w) / sz.x)), 0, _world_atlas_w - 1)
	var ty := clampi(int(floor(pos.y * float(_world_atlas_h) / sz.y)), 0, _world_atlas_h - 1)
	return Vector2i(tx, ty)


func _needs_two_tap() -> bool:
	return _host != null and _host.is_atlas_two_tap_confirm()


func _handle_atlas_map_tap(tc: Vector2i) -> void:
	if _host == null or _host.sim == null or tc.x < 0:
		return
	if _needs_two_tap():
		if _atlas_pending_tile.x >= 0 and absi(tc.x - _atlas_pending_tile.x) <= 1 and absi(tc.y - _atlas_pending_tile.y) <= 1:
			var dest := _atlas_pending_tile
			_atlas_pending_tile = Vector2i(-1, -1)
			_atlas_pending_array_id = -1
			world_atlas_footer_lbl.text = _host.sim.atlas_travel_to(dest.x, dest.y)
		else:
			_atlas_pending_tile = tc
			_atlas_pending_array_id = -1
			world_atlas_footer_lbl.text = "Tap [%d,%d] again to confirm travel — %s" % [tc.x, tc.y, _host.sim.atlas_tile_info(tc.x, tc.y)]
	else:
		_atlas_pending_tile = Vector2i(-1, -1)
		_atlas_pending_array_id = -1
		world_atlas_footer_lbl.text = _host.sim.atlas_travel_to(tc.x, tc.y)


func _on_world_atlas_input(ev: InputEvent) -> void:
	if _host.sim == null:
		return
	if ev is InputEventMouseMotion and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
		var tc := _atlas_coords_from_pos(ev.position)
		if tc.x >= 0:
			world_atlas_footer_lbl.text = _host.sim.atlas_tile_info(tc.x, tc.y) + "   |   Click map to travel here"
	elif ev is InputEventScreenTouch and ev.index == 0:
		if ev.pressed:
			_atlas_press_pos = ev.position
			_atlas_has_press = true
		elif _atlas_has_press:
			_atlas_has_press = false
			if ev.position.distance_to(_atlas_press_pos) < 16.0:
				_handle_atlas_map_tap(_atlas_coords_from_pos(ev.position))
	elif ev is InputEventMouseButton and ev.button_index == MOUSE_BUTTON_LEFT and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
		if ev.pressed:
			_atlas_press_pos = ev.position
			_atlas_has_press = true
		elif _atlas_has_press:
			_atlas_has_press = false
			if ev.position.distance_to(_atlas_press_pos) < 16.0:
				_handle_atlas_map_tap(_atlas_coords_from_pos(ev.position))


func refresh_world_atlas(title_s: String) -> void:
	if _host.sim == null or world_atlas_panel == null:
		return
	var sim = _host.sim
	var theme = _host._theme
	var just_opened := not world_atlas_panel.visible
	world_atlas_panel.visible = true
	if just_opened:
		_atlas_pending_tile = Vector2i(-1, -1)
		_atlas_pending_array_id = -1
	var hi_col: Color = theme.role("ui_highlight")
	var text_col: Color = theme.role("ui_text")
	var dim_col: Color = theme.role("ui_text_dim")
	var bg_col: Color = theme.role("ui_background")
	bg_col.a = 0.96
	var panel_col: Color = theme.role("ui_panel")
	theme.set_panel_bg(world_atlas_panel, bg_col, hi_col)
	var clean_title: String = theme.strip_drag_grip(title_s)
	if clean_title != "":
		_world_atlas_base_title = clean_title
	world_atlas_title.text = theme.with_drag_grip(_world_atlas_base_title)
	world_atlas_title.add_theme_color_override("font_color", hi_col)
	theme.restyle_button(world_atlas_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
	for i in world_atlas_tab_btns.size():
		theme.restyle_button(world_atlas_tab_btns[i], bg_col, panel_col, hi_col, text_col, dim_col, i == world_atlas_overlay_mode, 12)
	for i in world_atlas_zoom_btns.size():
		theme.restyle_button(world_atlas_zoom_btns[i], bg_col, panel_col, hi_col, text_col, dim_col, (i + 1) == world_atlas_zoom, 12)

	var d: Dictionary = sim.world_atlas_data(world_atlas_overlay_mode)
	if not d.has("width"):
		return
	_world_atlas_w = int(d.width)
	_world_atlas_h = int(d.height)
	theme.update_rgba_texture(world_atlas_tex, _world_atlas_cache, _world_atlas_w, _world_atlas_h, d.rgba)
	var vp_fallback: Vector2 = _host.get_viewport_rect().size
	var avail_w := world_atlas_scroll.size.x - 16.0 if world_atlas_scroll.size.x >= 120.0 else maxf(360.0, vp_fallback.x * 0.62)
	var avail_h := world_atlas_scroll.size.y - 16.0 if world_atlas_scroll.size.y >= 120.0 else maxf(240.0, vp_fallback.y * 0.68)
	var fit_px := maxf(3.0, floor(minf(avail_w / float(maxi(1, _world_atlas_w)), avail_h / float(maxi(1, _world_atlas_h)))))
	world_atlas_tex.custom_minimum_size = Vector2(_world_atlas_w, _world_atlas_h) * fit_px * float(world_atlas_zoom)

	world_atlas_info_lbl.text = (
		"Pos: [%d,%d] · %dx%d\nProvince: %s\nTerrain: %s\nSkiff: %s | Mount: %s\nSword-Flight: %s" % [
			int(d.player_x), int(d.player_y), _world_atlas_w, _world_atlas_h,
			str(d.province), str(d.terrain),
			"Ready" if bool(d.has_skiff) else "None",
			"Ready (-45%)" if bool(d.has_mount) else "None",
			"Active" if bool(d.sword_flight) else "Off",
		]
	)
	world_atlas_info_lbl.add_theme_color_override("font_color", text_col)
	world_atlas_footer_lbl.add_theme_color_override("font_color", hi_col)
	if world_atlas_footer_lbl.text == "":
		world_atlas_footer_lbl.text = "Hover over the map to inspect climate provinces, or click anywhere to chart overland travel."

	for c in world_atlas_arrays_box.get_children():
		world_atlas_arrays_box.remove_child(c)
		c.queue_free()
	var sites: Array = d.get("sites", [])
	var shown := 0
	for s in sites:
		var is_array := str(s.get("tag", "")) == "provincial_teleport_array"
		if is_array or shown < 10:
			var prefix := "[ARRAY] " if is_array else ""
			var btn_lbl := "%s%s [%d,%d]" % [prefix, str(s.name), int(s.x), int(s.y)]
			var btn: Button = theme.make_button(btn_lbl, 11, is_array)
			btn.tooltip_text = btn_lbl
			btn.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			btn.alignment = HORIZONTAL_ALIGNMENT_LEFT
			btn.focus_mode = Control.FOCUS_NONE
			var sid := int(s.id)
			var sx := int(s.x)
			var sy := int(s.y)
			var sname := str(s.name)
			btn.pressed.connect(func() -> void:
				if _needs_two_tap():
					if is_array:
						if _atlas_pending_array_id == sid:
							_atlas_pending_array_id = -1
							_atlas_pending_tile = Vector2i(-1, -1)
							world_atlas_footer_lbl.text = sim.atlas_teleport_array(sid)
						else:
							_atlas_pending_array_id = sid
							_atlas_pending_tile = Vector2i(-1, -1)
							world_atlas_footer_lbl.text = "Tap %s [%d,%d] again to confirm teleport." % [sname, sx, sy]
					else:
						var target_tc := Vector2i(sx, sy)
						if _atlas_pending_tile == target_tc:
							_atlas_pending_tile = Vector2i(-1, -1)
							_atlas_pending_array_id = -1
							world_atlas_footer_lbl.text = sim.atlas_travel_to(sx, sy)
						else:
							_atlas_pending_tile = target_tc
							_atlas_pending_array_id = -1
							world_atlas_footer_lbl.text = "Tap %s [%d,%d] again to confirm travel." % [sname, sx, sy]
				else:
					_atlas_pending_tile = Vector2i(-1, -1)
					_atlas_pending_array_id = -1
					if is_array:
						world_atlas_footer_lbl.text = sim.atlas_teleport_array(sid)
					else:
						world_atlas_footer_lbl.text = sim.atlas_travel_to(sx, sy)
			)
			theme.restyle_button(btn, bg_col, panel_col, hi_col, text_col, dim_col, is_array, 11)
			world_atlas_arrays_box.add_child(btn)
			shown += 1
	theme.configure_touch_scroll(world_atlas_arr_scroll)


func build_compendium(host, theme) -> PanelContainer:
	_host = host
	compendium_panel = theme.make_panel(14, true)
	compendium_panel.visible = false
	compendium_panel.anchor_left = 0.05
	compendium_panel.anchor_right = 0.95
	compendium_panel.anchor_top = 0.06
	compendium_panel.anchor_bottom = 0.94
	host.add_child(compendium_panel)

	var vbox := VBoxContainer.new()
	vbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	vbox.add_theme_constant_override("separation", 8)
	compendium_panel.add_child(vbox)

	var hdr := HBoxContainer.new()
	hdr.add_theme_constant_override("separation", 8)
	host._bind_panel_drag(hdr, compendium_panel, "compendium")
	vbox.add_child(hdr)
	compendium_title_lbl = theme.make_label(20)
	compendium_title_lbl.text = theme.with_drag_grip("Dao Compendium & Controls Encyclopedia (? / F1)")
	compendium_title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hdr.add_child(compendium_title_lbl)

	compendium_search = LineEdit.new()
	compendium_search.placeholder_text = "Search mechanics, hotkeys, Feng Shui, alchemy, Ti Xiu..."
	compendium_search.custom_minimum_size = Vector2(320, 0)
	compendium_search.text_changed.connect(func(_new_t: String) -> void: refresh_compendium())
	compendium_search.gui_input.connect(func(ev: InputEvent) -> void:
		if ev is InputEventKey and ev.pressed and ev.keycode == KEY_ESCAPE:
			compendium_search.release_focus()
			_host._callbacks.close_modal.call()
			compendium_panel.visible = false
			_host.get_viewport().set_input_as_handled()
	)
	hdr.add_child(compendium_search)

	compendium_clear_btn = theme.make_button("Clear", 12, false)
	compendium_clear_btn.focus_mode = Control.FOCUS_NONE
	compendium_clear_btn.pressed.connect(func() -> void:
		compendium_search.text = ""
		refresh_compendium()
	)
	hdr.add_child(compendium_clear_btn)

	compendium_close_btn = theme.make_button("Close (Esc)", 13, false)
	compendium_close_btn.focus_mode = Control.FOCUS_NONE
	compendium_close_btn.pressed.connect(func() -> void:
		compendium_search.release_focus()
		compendium_panel.visible = false
		_host._callbacks.close_modal.call()
	)
	hdr.add_child(compendium_close_btn)

	var tabs_row := HFlowContainer.new()
	tabs_row.add_theme_constant_override("h_separation", 6)
	tabs_row.add_theme_constant_override("v_separation", 4)
	vbox.add_child(tabs_row)
	var cat_names := [
		"All & Controls", "1. Survival", "2. Cultivation",
		"3. Craft & Alchemy", "4. Feng Shui", "5. Jianghu & Atlas", "6. Alt Paths"
	]
	for ci in cat_names.size():
		var cid := ci
		var tb: Button = theme.make_button(cat_names[ci], 12, ci == 0)
		tb.focus_mode = Control.FOCUS_NONE
		tb.pressed.connect(func() -> void:
			compendium_category = cid
			refresh_compendium()
		)
		tabs_row.add_child(tb)
		compendium_tab_btns.append(tb)

	compendium_rich = RichTextLabel.new()
	compendium_rich.bbcode_enabled = true
	compendium_rich.scroll_following = false
	compendium_rich.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	compendium_rich.size_flags_vertical = Control.SIZE_EXPAND_FILL
	compendium_rich.add_theme_font_size_override("normal_font_size", theme.scaled_font(14))
	vbox.add_child(compendium_rich)

	compendium_footer_lbl = theme.make_label(12)
	compendium_footer_lbl.text = "Filter by Tutorial Chapter tab or search any keyword   |   Esc to close"
	vbox.add_child(compendium_footer_lbl)
	return compendium_panel


func open_compendium(cat := 0, query := "") -> void:
	if compendium_panel == null:
		return
	compendium_category = clampi(cat, 0, 6)
	if query != "":
		compendium_search.text = query
	_host.title_modal_kind = "controls_direct"
	_host.modal_panel.visible = false
	compendium_panel.visible = true
	refresh_compendium()


func refresh_compendium() -> void:
	if _host.sim == null or compendium_panel == null:
		return
	var theme = _host._theme
	var hi_col: Color = theme.role("ui_highlight")
	var text_col: Color = theme.role("ui_text")
	var dim_col: Color = theme.role("ui_text_dim")
	var bg_col: Color = theme.role("ui_background")
	bg_col.a = 0.97
	var panel_col: Color = theme.role("ui_panel")
	theme.set_panel_bg(compendium_panel, bg_col, hi_col)
	compendium_title_lbl.add_theme_color_override("font_color", hi_col)
	compendium_footer_lbl.add_theme_color_override("font_color", dim_col)
	compendium_close_btn.text = theme.strip_keybind("Close (Esc)")
	theme.restyle_button(compendium_clear_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
	theme.restyle_button(compendium_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 13)
	for i in compendium_tab_btns.size():
		theme.restyle_button(compendium_tab_btns[i], bg_col, panel_col, hi_col, text_col, dim_col, i == compendium_category, 12)

	var d: Dictionary = _host._parse_json_dict(_host.sim.dao_compendium_json(compendium_category, compendium_search.text))
	var entries: Array = d.get("entries", [])
	var controls: Array = d.get("controls", [])
	var hi_hex := "#" + hi_col.to_html(false)
	var txt_hex := "#" + text_col.to_html(false)
	var dim_hex := "#" + dim_col.to_html(false)
	var blocks: PackedStringArray = PackedStringArray()
	for e in entries:
		var t_s := str(e.get("title", "")).replace("[", "[lb]")
		var k_s := str(e.get("hotkeys", "")).replace("[", "[lb]")
		var s_s := str(e.get("summary", "")).replace("[", "[lb]")
		var ex_s := str(e.get("worked_example", "")).replace("[", "[lb]")
		blocks.append("[color=%s][b]%s[/b][/color]  [color=%s][lb]%s[rb][/color]\n[color=%s]%s[/color]\n[color=#8fd49e]Worked Example: %s[/color]\n" % [
			hi_hex, t_s, dim_hex, k_s, txt_hex, s_s, ex_s
		])
	if not controls.is_empty():
		blocks.append("[color=%s][b]─── Keyboard & Mouse Controls Reference ───[/b][/color]" % hi_hex)
		for cl in controls:
			var ct := str(cl.get("text", "")).replace("[", "[lb]")
			var ccol: Color = theme.slot_color(int(cl.get("slot", int(theme.roles.get("ui_text", 31)))))
			var chex: String = "#" + ccol.to_html(false)
			blocks.append("[color=%s]%s[/color]" % [chex, ct])
	if blocks.is_empty():
		blocks.append("[color=%s]No entries match '%s'. Clear the filter or switch chapter tabs.[/color]" % [dim_hex, compendium_search.text.replace("[", "[lb]")])
	compendium_rich.text = "\n".join(blocks)
	compendium_rich.add_theme_font_size_override("normal_font_size", theme.scaled_font(14))
	compendium_rich.scroll_to_line(0)
