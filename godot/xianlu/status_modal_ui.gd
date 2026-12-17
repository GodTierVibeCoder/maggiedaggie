extends Control
## Sleek Floating Jade-Lacquer Gameplay HUD, pooled context menu, inventory, 6-tab Elin Status Window, end screen & modals.

var sim: XianluSim

var top_panel: PanelContainer
var hud_portrait_frame: PanelContainer
var hud_portrait_rect: TextureRect
var _hud_portrait_cache := []
var hud_name_lbl: Label
var hud_realm_lbl: Label
var hud_hp_bar: ProgressBar
var hud_hp_lbl: Label
var hud_qi_bar: ProgressBar
var hud_qi_lbl: Label
var hud_dao_bar: ProgressBar
var hud_san_bar: ProgressBar
var hud_meta_lbl: Label
var hud_label: Label
var help_label: Label
var info_label: Label
var hover_label: Label

var atlas_panel: PanelContainer
var atlas_rect: TextureRect
var _atlas_cache := []
var atlas_loc_lbl: Label
var atlas_day_lbl: Label

var bottom_panel: PanelContainer
var log_rich: RichTextLabel

var hotbar_panel: PanelContainer
var hotbar_box: HBoxContainer
var hotbar_btns: Array[Button] = []
var toolbar_box: HFlowContainer
var toolbar_buttons: Array[Dictionary] = []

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
var modal_action_box: HFlowContainer
var modal_action_btns: Array[Button] = []
var modal_footer: Label
var modal_close_btn: Button
var last_modal_title := ""
var title_modal_kind := ""

var world_atlas_panel: PanelContainer
var world_atlas_title: Label
var world_atlas_close_btn: Button
var world_atlas_tab_btns: Array[Button] = []
var world_atlas_zoom_btns: Array[Button] = []
var world_atlas_scroll: ScrollContainer
var world_atlas_tex: TextureRect
var _world_atlas_cache := []
var world_atlas_info_lbl: Label
var world_atlas_footer_lbl: Label
var world_atlas_arrays_box: VBoxContainer
var world_atlas_overlay_mode := 0
var world_atlas_zoom := 1
var _world_atlas_w := 220
var _world_atlas_h := 140
var _world_atlas_btns_list: Array[Button] = []

var tutorial_banner_panel: PanelContainer
var tut_hdr_lbl: Label
var tut_obj_lbl: Label
var tut_tip_lbl: Label
var tut_safe_btn: Button
var tut_comp_btn: Button
var tut_continue_btn: Button
var tut_academy_btn: Button
var _last_tut_target := {}
var _pulsed_hud_action := ""
var _pulse_time := 0.0

var compendium_panel: PanelContainer
var compendium_title_lbl: Label
var compendium_search: LineEdit
var compendium_clear_btn: Button
var compendium_close_btn: Button
var compendium_tab_btns: Array[Button] = []
var compendium_rich: RichTextLabel
var compendium_footer_lbl: Label
var compendium_category := 0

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

	# 1. Top-Left Cultivator Plaque (Sleek Jade-Lacquer floating card leaving 85%+ open map)
	top_panel = theme.make_panel(8, true)
	top_panel.offset_left = 12
	top_panel.offset_top = 12
	top_panel.offset_right = 408
	add_child(top_panel)

	var p_outer := VBoxContainer.new()
	p_outer.add_theme_constant_override("separation", 4)
	top_panel.add_child(p_outer)

	var p_row := HBoxContainer.new()
	p_row.add_theme_constant_override("separation", 10)
	p_outer.add_child(p_row)

	hud_portrait_frame = theme.make_panel(3, true)
	hud_portrait_frame.custom_minimum_size = Vector2(92, 92)
	hud_portrait_frame.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	p_row.add_child(hud_portrait_frame)
	hud_portrait_rect = TextureRect.new()
	hud_portrait_rect.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	hud_portrait_rect.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	hud_portrait_rect.custom_minimum_size = Vector2(84, 84)
	hud_portrait_frame.add_child(hud_portrait_rect)

	var p_stats := VBoxContainer.new()
	p_stats.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	p_stats.add_theme_constant_override("separation", 2)
	p_row.add_child(p_stats)

	var head_row := HBoxContainer.new()
	p_stats.add_child(head_row)
	hud_name_lbl = theme.make_label(14)
	hud_name_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hud_name_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	head_row.add_child(hud_name_lbl)
	hud_realm_lbl = theme.make_label(12)
	hud_realm_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	head_row.add_child(hud_realm_lbl)

	var hp_r := HBoxContainer.new()
	hp_r.add_theme_constant_override("separation", 6)
	p_stats.add_child(hp_r)
	hud_hp_bar = theme.make_bar(Color(0.86, 0.30, 0.30), 8)
	hud_hp_bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hud_hp_bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	hp_r.add_child(hud_hp_bar)
	hud_hp_lbl = theme.make_label(11)
	hud_hp_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	hp_r.add_child(hud_hp_lbl)

	var qi_r := HBoxContainer.new()
	qi_r.add_theme_constant_override("separation", 6)
	p_stats.add_child(qi_r)
	hud_qi_bar = theme.make_bar(Color(0.32, 0.76, 0.72), 8)
	hud_qi_bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hud_qi_bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	qi_r.add_child(hud_qi_bar)
	hud_qi_lbl = theme.make_label(11)
	hud_qi_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	qi_r.add_child(hud_qi_lbl)

	var sub_bars := HBoxContainer.new()
	sub_bars.add_theme_constant_override("separation", 6)
	p_stats.add_child(sub_bars)
	hud_dao_bar = theme.make_bar(Color(0.84, 0.68, 0.32), 6)
	hud_dao_bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sub_bars.add_child(hud_dao_bar)
	hud_san_bar = theme.make_bar(Color(0.66, 0.48, 0.84), 6)
	hud_san_bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sub_bars.add_child(hud_san_bar)

	hud_meta_lbl = theme.make_label(11)
	p_stats.add_child(hud_meta_lbl)

	hud_label = theme.make_label(12)
	hud_label.visible = false
	help_label = theme.make_label(11)
	info_label = theme.make_label(12)
	hover_label = theme.make_label(12)
	hover_label.visible = false
	p_outer.add_child(hud_label)
	p_outer.add_child(info_label)
	p_outer.add_child(hover_label)
	p_outer.add_child(help_label)

	# 2. Top-Right Mini-Atlas & World Clock
	atlas_panel = theme.make_panel(8, true)
	atlas_panel.anchor_left = 1.0
	atlas_panel.anchor_right = 1.0
	atlas_panel.offset_left = -228
	atlas_panel.offset_top = 12
	atlas_panel.offset_right = -12
	add_child(atlas_panel)
	var avbox := VBoxContainer.new()
	avbox.add_theme_constant_override("separation", 4)
	atlas_panel.add_child(avbox)
	atlas_rect = TextureRect.new()
	atlas_rect.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	atlas_rect.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	atlas_rect.custom_minimum_size = Vector2(198, 108)
	atlas_rect.mouse_filter = Control.MOUSE_FILTER_STOP
	atlas_rect.gui_input.connect(func(ev: InputEvent) -> void:
		if ev is InputEventMouseButton and ev.pressed and ev.button_index == MOUSE_BUTTON_LEFT:
			_callbacks.toolbar_action.call("world_atlas")
	)
	avbox.add_child(atlas_rect)
	atlas_loc_lbl = theme.make_label(11)
	avbox.add_child(atlas_loc_lbl)
	atlas_day_lbl = theme.make_label(11)
	avbox.add_child(atlas_day_lbl)

	# 3. Bottom-Left Translucent Chronicle Feed
	bottom_panel = theme.make_panel(8)
	bottom_panel.anchor_top = 1.0
	bottom_panel.anchor_bottom = 1.0
	bottom_panel.offset_left = 12
	bottom_panel.offset_top = -152
	bottom_panel.offset_right = 510
	bottom_panel.offset_bottom = -12
	add_child(bottom_panel)
	log_rich = RichTextLabel.new()
	log_rich.bbcode_enabled = true
	log_rich.scroll_following = true
	log_rich.fit_content = false
	log_rich.add_theme_font_size_override("normal_font_size", theme.scaled_font(13))
	log_rich.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	log_rich.size_flags_vertical = Control.SIZE_EXPAND_FILL
	bottom_panel.add_child(log_rich)

	# 4. Bottom-Right Technique Hotbar + Compact Menu Pills
	hotbar_panel = theme.make_panel(6)
	hotbar_panel.anchor_left = 1.0
	hotbar_panel.anchor_top = 1.0
	hotbar_panel.anchor_right = 1.0
	hotbar_panel.anchor_bottom = 1.0
	hotbar_panel.offset_left = -748
	hotbar_panel.offset_top = -112
	hotbar_panel.offset_right = -12
	hotbar_panel.offset_bottom = -12
	hotbar_panel.grow_vertical = Control.GROW_DIRECTION_BEGIN
	add_child(hotbar_panel)
	var hvbox := VBoxContainer.new()
	hvbox.add_theme_constant_override("separation", 4)
	hotbar_panel.add_child(hvbox)

	hotbar_box = HBoxContainer.new()
	hotbar_box.add_theme_constant_override("separation", 4)
	hvbox.add_child(hotbar_box)
	for slot_i in 8:
		var kidx := slot_i
		var hb: Button = theme.make_button("[%d] --" % (slot_i + 1), 11, slot_i == 0)
		hb.focus_mode = Control.FOCUS_NONE
		hb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		hb.pressed.connect(func() -> void:
			if sim != null:
				sim.key_input(KEY_1 + kidx, false)
		)
		hotbar_box.add_child(hb)
		hotbar_btns.append(hb)

	toolbar_box = HFlowContainer.new()
	toolbar_box.add_theme_constant_override("h_separation", 4)
	toolbar_box.add_theme_constant_override("v_separation", 3)
	hvbox.add_child(toolbar_box)
	var defs := [
		["Inv (i)", "inventory", false],
		["Cult (v)", "cultivation", false],
		["Med (m)", "meditate", false],
		["Craft (r)", "crafting", false],
		["Status (f)", "profile", false],
		["Clan (t)", "family", false],
		["Map (Tab)", "overworld", false],
		["Atlas (M)", "world_atlas", true],
		["Sect (F6)", "sect", false],
		["Quests (j)", "quests", false],
		["Empire (I)", "empire", false],
		["Paths (B)", "body_soul", false],
		["Scrolls (L)", "leaderboards", false],
		["Wars (W)", "diplomacy", false],
		["Fabao (N)", "natal", false],
		["Arts (P)", "physician", false],
		["World (E)", "phenomena", false],
		["Heaven (U)", "celestial", true],
		["Court (])", "court", false],
		["Logs (F7)", "chronicles", false],
		["Rivals (F8)", "nemeses", false],
		["FengShui (Shift+F)", "feng_shui_overlay", true],
		["Arch (F9)", "architect", false],
		["Help (?)", "controls", true],
		["Save (F2)", "save", false],
		["Cfg", "settings", false],
		["Title", "title", false],
	]
	for item in defs:
		var lbl := str(item[0])
		var act := str(item[1])
		var accent := bool(item[2])
		var btn: Button = theme.make_button(lbl, 11, accent)
		btn.focus_mode = Control.FOCUS_NONE
		btn.pressed.connect(func() -> void: _callbacks.toolbar_action.call(act))
		toolbar_box.add_child(btn)
		toolbar_buttons.append({"btn": btn, "accent": accent, "action": act})

	# Pooled floating context menu
	menu_panel = theme.make_panel(6, true)
	menu_panel.visible = false
	menu_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(menu_panel)
	menu_box = VBoxContainer.new()
	menu_box.mouse_filter = Control.MOUSE_FILTER_IGNORE
	menu_box.add_theme_constant_override("separation", 0)
	menu_panel.add_child(menu_box)
	menu_footer_lbl = theme.make_label(12)
	menu_footer_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	menu_footer_lbl.visible = false
	menu_box.add_child(menu_footer_lbl)

	# Inventory panel
	inv_panel = theme.make_panel(10, true)
	inv_panel.visible = false
	inv_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(inv_panel)
	inv_box = VBoxContainer.new()
	inv_box.mouse_filter = Control.MOUSE_FILTER_IGNORE
	inv_box.add_theme_constant_override("separation", 0)
	inv_panel.add_child(inv_box)

	# Profile / Status window (6-tab Elin style with 192x192 2x crisp portrait)
	profile_panel = theme.make_panel(12, true)
	profile_panel.visible = false
	profile_panel.anchor_left = 0.06
	profile_panel.anchor_right = 0.94
	profile_panel.anchor_top = 0.09
	profile_panel.anchor_bottom = 0.89
	add_child(profile_panel)
	var phbox := HBoxContainer.new()
	phbox.add_theme_constant_override("separation", 18)
	profile_panel.add_child(phbox)

	profile_frame = theme.make_panel(6, true)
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
	end_panel = theme.make_panel(14, true)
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
	modal_panel = theme.make_panel(14, true)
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

	modal_action_box = HFlowContainer.new()
	modal_action_box.visible = false
	modal_action_box.add_theme_constant_override("h_separation", 6)
	modal_action_box.add_theme_constant_override("v_separation", 4)
	mvbox.add_child(modal_action_box)
	for a_idx in 9:
		var slot_idx := a_idx
		var ab: Button = theme.make_button("[%d]" % (slot_idx + 1), 12, false)
		ab.focus_mode = Control.FOCUS_NONE
		ab.pressed.connect(func() -> void:
			if sim != null:
				sim.key_input(KEY_1 + slot_idx, false)
		)
		modal_action_box.add_child(ab)
		modal_action_btns.append(ab)

	modal_footer = theme.make_label(13)
	mvbox.add_child(modal_footer)

	_build_world_atlas_modal(theme)
	_build_tutorial_banner(theme)
	_build_compendium_modal(theme)


func set_gameplay_visible(vis: bool) -> void:
	top_panel.visible = vis
	atlas_panel.visible = vis
	bottom_panel.visible = vis
	hotbar_panel.visible = vis
	if not vis:
		menu_panel.visible = false
		inv_panel.visible = false
		profile_panel.visible = false
		end_panel.visible = false
		if tutorial_banner_panel != null:
			tutorial_banner_panel.visible = false
		if world_atlas_panel != null:
			world_atlas_panel.visible = false
		if compendium_panel != null:
			compendium_panel.visible = false
		if compendium_search != null:
			compendium_search.release_focus()
		_last_tut_target = {}
		_pulsed_hud_action = ""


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
	if compendium_search != null:
		compendium_search.release_focus()
	if title_modal_kind == "controls_direct":
		if compendium_panel != null:
			compendium_panel.visible = false
		title_modal_kind = ""
		return
	if not screen_playing:
		modal_panel.visible = false
		if compendium_panel != null:
			compendium_panel.visible = false
		title_modal_kind = ""
	elif sim != null:
		sim.key_input(KEY_ESCAPE, false)


func retheme(bg_col: Color, panel_col: Color, hi_col: Color, text_col: Color, dim_col: Color) -> void:
	hud_name_lbl.add_theme_font_size_override("font_size", _theme.scaled_font(14))
	hud_realm_lbl.add_theme_font_size_override("font_size", _theme.scaled_font(12))
	help_label.add_theme_font_size_override("font_size", _theme.scaled_font(11))
	info_label.add_theme_font_size_override("font_size", _theme.scaled_font(12))
	hover_label.add_theme_font_size_override("font_size", _theme.scaled_font(12))
	log_rich.add_theme_font_size_override("normal_font_size", _theme.scaled_font(13))
	for hb in hotbar_btns:
		_theme.restyle_button(hb, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)
	for item in toolbar_buttons:
		_theme.restyle_button(item.btn, bg_col, panel_col, hi_col, text_col, dim_col, bool(item.accent), 11)
	_theme.restyle_button(modal_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false)
	_theme.restyle_button(profile_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false)
	_theme.restyle_button(end_load_btn, bg_col, panel_col, hi_col, text_col, dim_col, false)
	_theme.restyle_button(end_title_btn, bg_col, panel_col, hi_col, text_col, dim_col, true)
	for ab in modal_action_btns:
		_theme.restyle_button(ab, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)


func refresh_gameplay(vp: Vector2) -> void:
	var text_col: Color = _theme.role("ui_text")
	var dim_col: Color = _theme.role("ui_text_dim")
	var hi_col: Color = _theme.role("ui_highlight")
	var danger_col: Color = _theme.role("ui_danger")
	var panel_col: Color = _theme.role("ui_panel")
	panel_col.a = 0.87
	var bg_col: Color = _theme.role("ui_background")
	bg_col.a = 0.90

	_theme.set_panel_bg(top_panel, panel_col, hi_col)
	_theme.set_panel_bg(hud_portrait_frame, bg_col, hi_col)
	_theme.set_panel_bg(atlas_panel, panel_col, hi_col)
	_theme.set_panel_bg(bottom_panel, panel_col, dim_col)
	_theme.set_panel_bg(hotbar_panel, panel_col, dim_col)

	var h: Dictionary = _parse_json_dict(sim.hud_json())
	var hp := int(h.get("hp", 0))
	var hp_max := maxi(1, int(h.get("hp_max", 1)))
	var qi := int(h.get("qi", 0))
	var qi_max := maxi(1, int(h.get("qi_max", 1)))
	var prog := int(h.get("progress", 0))
	var prog_max := maxi(1, int(h.get("progress_max", 1)))
	var san := int(h.get("sanity", 90))
	var hyg := int(h.get("hygiene", 85))

	hud_name_lbl.text = str(h.get("name", "Wanderer"))
	hud_name_lbl.add_theme_color_override("font_color", danger_col if bool(h.get("status_danger", false)) else hi_col)
	hud_realm_lbl.text = str(h.get("realm_stage", "Mortal"))
	hud_realm_lbl.add_theme_color_override("font_color", text_col)

	hud_hp_bar.max_value = hp_max
	hud_hp_bar.value = clampi(hp, 0, hp_max)
	hud_hp_lbl.text = "HP %d/%d" % [hp, hp_max]
	hud_hp_lbl.add_theme_color_override("font_color", danger_col if hp * 3 <= hp_max else text_col)

	hud_qi_bar.max_value = qi_max
	hud_qi_bar.value = clampi(qi, 0, qi_max)
	hud_qi_lbl.text = "Qi %d/%d" % [qi, qi_max]
	hud_qi_lbl.add_theme_color_override("font_color", text_col)

	hud_dao_bar.max_value = prog_max
	hud_dao_bar.value = clampi(prog, 0, prog_max)
	hud_san_bar.max_value = 100
	hud_san_bar.value = clampi(san, 0, 100)

	hud_meta_lbl.text = "%s · San %d%% · Hyg %d%% · %s" % [
		str(h.get("wallet_text", "0c")), san, hyg, str(h.get("beauty_text", ""))
	]
	hud_meta_lbl.add_theme_color_override("font_color", danger_col if san <= 35 else dim_col)

	var raw_help := str(h.get("help", ""))
	if raw_help.begins_with("Move:"):
		help_label.text = "WASD / Click: Move & Act · Right-Click: Menu · ?: Controls"
	else:
		help_label.text = raw_help
	help_label.add_theme_color_override("font_color", dim_col)
	var info_str := str(h.get("info", ""))
	info_label.visible = info_str != ""
	info_label.text = info_str
	info_label.add_theme_color_override("font_color", hi_col)
	hover_label.add_theme_color_override("font_color", hi_col)

	var pp := sim.player_portrait_rgba()
	if pp.has("size"):
		var psize := int(pp.size)
		_theme.update_rgba_texture(hud_portrait_rect, _hud_portrait_cache, psize, psize, pp.rgba)

	var mm := sim.minimap_rgba()
	if mm.has("width"):
		_theme.update_rgba_texture(atlas_rect, _atlas_cache, int(mm.width), int(mm.height), mm.rgba)
	atlas_loc_lbl.text = str(h.get("location_text", ""))
	atlas_loc_lbl.add_theme_color_override("font_color", hi_col)
	atlas_day_lbl.text = str(h.get("day_text", ""))
	atlas_day_lbl.add_theme_color_override("font_color", dim_col)

	var hotbar_arr: Array = h.get("hotbar", [])
	for i in hotbar_btns.size():
		var hb := hotbar_btns[i]
		if i < hotbar_arr.size():
			hb.text = str(hotbar_arr[i])
			hb.disabled = false
			_theme.restyle_button(hb, bg_col, panel_col, hi_col, text_col, dim_col, true, 11)
		else:
			hb.text = "[%d] --" % (i + 1)
			hb.disabled = true
			_theme.restyle_button(hb, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)

	var bb_lines: PackedStringArray = PackedStringArray()
	for raw_l in h.get("log_lines", []):
		var s := str(raw_l).replace("[", "[lb]")
		var tag_col := "#" + text_col.to_html(false)
		if "Psychosis" in str(raw_l):
			tag_col = "#c792ea"
		elif "damage" in str(raw_l) or "vomits" in str(raw_l) or "CRACK" in str(raw_l) or "died" in str(raw_l):
			tag_col = "#f07178"
		elif "breakthrough" in str(raw_l).to_lower() or "Dao" in str(raw_l) or "Spring" in str(raw_l):
			tag_col = "#f2c85b"
		bb_lines.append("[color=%s]%s[/color]" % [tag_col, s])
	if bb_lines.is_empty():
		bb_lines.append("[color=#7f93a6]Your journey begins — move, talk to villagers, or right-click any tile.[/color]")
	log_rich.text = "\n".join(bb_lines)

	_refresh_menu(bg_col, panel_col, text_col, dim_col)
	_refresh_inventory(vp, bg_col, hi_col)
	_refresh_profile(bg_col, panel_col, text_col, hi_col, dim_col)
	_refresh_end_screen(bg_col, text_col, dim_col)
	display_modal_dict(_parse_json_dict(sim.modal_panel_json()))
	_refresh_tutorial_banner(bg_col, panel_col, hi_col, text_col, dim_col)

	var heavy_overlay: bool = modal_panel.visible or profile_panel.visible or end_panel.visible or (world_atlas_panel != null and world_atlas_panel.visible) or (compendium_panel != null and compendium_panel.visible)
	top_panel.modulate.a = 0.25 if heavy_overlay else 1.0
	atlas_panel.modulate.a = 0.25 if heavy_overlay else 1.0
	if tutorial_banner_panel != null and tutorial_banner_panel.visible:
		tutorial_banner_panel.modulate.a = 0.18 if heavy_overlay else 1.0


func _refresh_menu(bg_col: Color, panel_col: Color, text_col: Color, dim_col: Color) -> void:
	var m: Dictionary = _parse_json_dict(sim.menu_json())
	if not bool(m.get("active", false)):
		menu_panel.visible = false
		return
	var rows: Array = m.get("rows", [])
	menu_panel.visible = true
	menu_panel.position = Vector2(float(m.x), float(m.y))
	menu_panel.custom_minimum_size = Vector2(float(m.width), 0)
	_theme.set_panel_bg(menu_panel, bg_col, _theme.role("ui_highlight"))

	var need := rows.size()
	while menu_rows.size() < need:
		var rp := PanelContainer.new()
		rp.mouse_filter = Control.MOUSE_FILTER_IGNORE
		var sb := StyleBoxFlat.new()
		sb.bg_color = Color(0, 0, 0, 0)
		sb.content_margin_left = 8
		sb.content_margin_right = 8
		sb.content_margin_top = 0
		sb.content_margin_bottom = 0
		sb.corner_radius_top_left = 3
		sb.corner_radius_top_right = 3
		sb.corner_radius_bottom_left = 3
		sb.corner_radius_bottom_right = 3
		rp.add_theme_stylebox_override("panel", sb)
		var rl: Label = _theme.make_label(14)
		rl.mouse_filter = Control.MOUSE_FILTER_IGNORE
		rl.autowrap_mode = TextServer.AUTOWRAP_OFF
		rl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		rl.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
		rp.add_child(rl)
		menu_box.add_child(rp)
		menu_rows.append({"panel": rp, "lbl": rl, "sb": sb})

	var row_w := float(m.width) - 12.0
	var row_h := float(m.row_height)
	var font_sz: int = _theme.scaled_font(14)
	var hi_col: Color = _theme.role("ui_highlight")
	var hover_bg := Color(panel_col.r * 0.55 + 0.08, panel_col.g * 0.55 + 0.09, panel_col.b * 0.60 + 0.11, 0.95)
	for i in menu_rows.size():
		var entry := menu_rows[i]
		var rp := entry.panel as PanelContainer
		rp.visible = i < need
		if not rp.visible:
			continue
		var r: Dictionary = rows[i]
		var rl := entry.lbl as Label
		var sb := entry.sb as StyleBoxFlat
		rl.custom_minimum_size = Vector2(maxf(0.0, row_w - 16.0), row_h)
		rl.text = str(r.get("label", ""))
		rl.add_theme_font_size_override("font_size", font_sz)
		if bool(r.get("hovered", false)):
			sb.bg_color = hover_bg
			rl.add_theme_color_override("font_color", hi_col)
		else:
			sb.bg_color = Color(0, 0, 0, 0)
			rl.add_theme_color_override("font_color", text_col)

	var raw_f: Variant = m.get("footer", null)
	var footer_s := str(raw_f) if raw_f is String else ""
	menu_footer_lbl.visible = footer_s != ""
	menu_footer_lbl.text = footer_s
	menu_footer_lbl.add_theme_color_override("font_color", dim_col)
	menu_box.move_child(menu_footer_lbl, menu_box.get_child_count() - 1)


func _refresh_inventory(vp: Vector2, bg_col: Color, hi_col: Color) -> void:
	var inv: Dictionary = _parse_json_dict(sim.inventory_panel_json(vp.x, vp.y))
	if not bool(inv.get("active", false)):
		inv_panel.visible = false
		return
	var rows: Array = inv.get("rows", [])
	inv_panel.visible = true
	var pad: float = float(inv.padding)
	var rh: float = float(inv.row_height)
	var w: float = float(inv.width)
	var h: float = pad * 2.0 + rows.size() * rh
	inv_panel.position = Vector2(float(inv.x), float(inv.y))
	inv_panel.custom_minimum_size = Vector2(w, h)
	_theme.set_panel_bg(inv_panel, bg_col, hi_col)
	_theme.ensure_label_pool(inv_box, rows.size(), 15)
	for i in rows.size():
		var r: Dictionary = rows[i]
		var lbl := inv_box.get_child(i) as Label
		lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
		lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
		lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		lbl.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
		lbl.custom_minimum_size = Vector2(maxf(0.0, w - pad * 2.0), rh)
		lbl.text = str(r.get("label", ""))
		lbl.add_theme_color_override("font_color", _theme.slot_color(int(r.get("slot", 0))))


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
		lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		hdr.add_child(lbl)
		var vlbl: Label = _theme.make_label(12)
		vlbl.autowrap_mode = TextServer.AUTOWRAP_OFF
		hdr.add_child(vlbl)
		var bar: ProgressBar = _theme.make_bar(hi_col, 7)
		cell.add_child(bar)
		profile_gauges_box.add_child(cell)
		profile_gauge_cells.append({"cell": cell, "lbl": lbl, "vlbl": vlbl, "bar": bar})

	for i in profile_gauge_cells.size():
		var gd: Dictionary = profile_gauge_cells[i]
		gd.cell.visible = i < gauges.size()
		if not gd.cell.visible:
			continue
		var g: Dictionary = gauges[i]
		var col: Color = _theme.slot_color(int(g.slot))
		gd.lbl.text = str(g.label)
		gd.lbl.add_theme_color_override("font_color", dim_col)
		gd.vlbl.text = str(g.value_text)
		gd.vlbl.add_theme_color_override("font_color", col)
		var fill_sb := gd.bar.get_theme_stylebox("fill") as StyleBoxFlat
		if fill_sb != null:
			fill_sb.bg_color = col
		gd.bar.max_value = 100.0
		gd.bar.value = float(g.ratio) * 100.0

	var psize := int(p.portrait_size)
	var rgba := sim.profile_portrait_rgba()
	var ok: bool = _theme.update_rgba_texture(profile_portrait, _profile_portrait_cache, psize, psize, rgba)
	profile_portrait.visible = ok
	profile_no_portrait.visible = not ok
	profile_no_portrait.add_theme_color_override("font_color", dim_col)

	var lines: Array = p.lines
	_theme.ensure_label_pool(profile_lines_box, lines.size(), 14)
	for i in lines.size():
		var line: Dictionary = lines[i]
		var lbl := profile_lines_box.get_child(i) as Label
		lbl.text = str(line.text)
		lbl.add_theme_color_override("font_color", _theme.slot_color(int(line.slot)))
	profile_footer.text = str(p.footer)
	profile_footer.add_theme_font_size_override("font_size", _theme.scaled_font(13))
	profile_footer.add_theme_color_override("font_color", dim_col)


func _refresh_end_screen(bg_col: Color, text_col: Color, dim_col: Color) -> void:
	var e: Dictionary = _parse_json_dict(sim.end_screen_json())
	if not bool(e.get("active", false)):
		end_panel.visible = false
		return
	end_panel.visible = true
	var hi_col: Color = _theme.role("ui_highlight")
	var panel_col: Color = _theme.role("ui_panel")
	var title_col: Color = _theme.slot_color(int(e.title_slot))
	_theme.set_panel_bg(end_panel, bg_col, title_col)
	end_title.text = str(e.title)
	end_title.add_theme_color_override("font_color", title_col)
	var lines: Array = e.lines
	_theme.ensure_label_pool(end_lines_box, lines.size(), 16)
	for i in lines.size():
		var lbl := end_lines_box.get_child(i) as Label
		lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		lbl.text = str(lines[i])
		lbl.add_theme_color_override("font_color", text_col)
	end_footer.text = str(e.footer)
	end_footer.add_theme_color_override("font_color", dim_col)
	_theme.restyle_button(end_load_btn, bg_col, panel_col, hi_col, text_col, dim_col, false)
	_theme.restyle_button(end_title_btn, bg_col, panel_col, hi_col, text_col, dim_col, true)
	for ab in modal_action_btns:
		_theme.restyle_button(ab, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)


func display_modal_dict(m: Dictionary) -> void:
	if not bool(m.get("active", false)):
		modal_panel.visible = false
		if world_atlas_panel != null:
			world_atlas_panel.visible = false
		if compendium_panel != null and title_modal_kind != "controls_direct":
			compendium_panel.visible = false
			if compendium_search != null:
				compendium_search.release_focus()
		last_modal_title = ""
		return
	var title_s := str(m.get("title", ""))
	if title_s.begins_with("Continental World Atlas") and world_atlas_panel != null:
		modal_panel.visible = false
		if compendium_panel != null:
			compendium_panel.visible = false
		_refresh_world_atlas_modal(title_s)
		return
	if title_s.begins_with("Xianlu Controls") and compendium_panel != null:
		modal_panel.visible = false
		if world_atlas_panel != null:
			world_atlas_panel.visible = false
		if not compendium_panel.visible:
			compendium_panel.visible = true
			_refresh_compendium()
		return
	if world_atlas_panel != null:
		world_atlas_panel.visible = false
	if compendium_panel != null:
		compendium_panel.visible = false
		if compendium_search != null:
			compendium_search.release_focus()
	modal_panel.visible = true
	var hi_col: Color = _theme.role("ui_highlight")
	var text_col: Color = _theme.role("ui_text")
	var dim_col: Color = _theme.role("ui_text_dim")
	var bg_col: Color = _theme.role("ui_background")
	bg_col.a = 0.96
	var panel_col: Color = _theme.role("ui_panel")
	_theme.set_panel_bg(modal_panel, bg_col, hi_col)
	_theme.restyle_button(modal_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false)
	if title_s != last_modal_title:
		last_modal_title = title_s
		modal_scroll.scroll_vertical = 0
	modal_title.text = title_s
	modal_title.add_theme_font_size_override("font_size", _theme.scaled_font(22))
	modal_title.add_theme_color_override("font_color", hi_col)
	var lines: Array = m.get("lines", [])
	_theme.ensure_label_pool(modal_lines_box, lines.size(), 15)
	var has_hotkey_1 := false
	for i in lines.size():
		var l: Dictionary = lines[i]
		var lbl := modal_lines_box.get_child(i) as Label
		var lt := str(l.text)
		lbl.text = lt
		lbl.add_theme_color_override("font_color", _theme.slot_color(int(l.slot)))
		if "[1]" in lt:
			has_hotkey_1 = true
	var is_chronicles := title_s.begins_with("Legends Encyclopedia")
	var show_actions := title_modal_kind == "" and (has_hotkey_1 or is_chronicles)
	modal_action_box.visible = show_actions
	if show_actions:
		var max_slot := 5 if is_chronicles else 9
		for ai in modal_action_btns.size():
			var ab := modal_action_btns[ai]
			ab.visible = ai < max_slot
			if ab.visible:
				_theme.restyle_button(ab, bg_col, panel_col, hi_col, text_col, dim_col, is_chronicles, 12)
	modal_footer.text = str(m.get("footer", ""))
	modal_footer.add_theme_font_size_override("font_size", _theme.scaled_font(13))
	modal_footer.add_theme_color_override("font_color", dim_col)


func _build_world_atlas_modal(theme) -> void:
	world_atlas_panel = theme.make_panel(12, true)
	world_atlas_panel.visible = false
	world_atlas_panel.anchor_left = 0.04
	world_atlas_panel.anchor_right = 0.96
	world_atlas_panel.anchor_top = 0.06
	world_atlas_panel.anchor_bottom = 0.94
	add_child(world_atlas_panel)

	var vbox := VBoxContainer.new()
	vbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	vbox.add_theme_constant_override("separation", 6)
	world_atlas_panel.add_child(vbox)

	var hdr := HBoxContainer.new()
	hdr.add_theme_constant_override("separation", 6)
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
			_refresh_world_atlas_modal(world_atlas_title.text)
		)
		hdr.add_child(b)
		world_atlas_tab_btns.append(b)

	for zi in [1, 2, 3]:
		var zval: int = zi
		var zb: Button = theme.make_button("%dx" % zval, 12, zval == 1)
		zb.focus_mode = Control.FOCUS_NONE
		zb.pressed.connect(func() -> void:
			world_atlas_zoom = zval
			_refresh_world_atlas_modal(world_atlas_title.text)
		)
		hdr.add_child(zb)
		world_atlas_zoom_btns.append(zb)

	world_atlas_close_btn = theme.make_button("Close (Esc)", 12, false)
	world_atlas_close_btn.focus_mode = Control.FOCUS_NONE
	world_atlas_close_btn.pressed.connect(func() -> void:
		if sim != null:
			sim.trigger_ui_action("world_atlas")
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
	world_atlas_tex.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT
	world_atlas_tex.mouse_filter = Control.MOUSE_FILTER_STOP
	world_atlas_tex.gui_input.connect(_on_world_atlas_input)
	world_atlas_scroll.add_child(world_atlas_tex)

	var side := VBoxContainer.new()
	side.custom_minimum_size = Vector2(270, 0)
	side.add_theme_constant_override("separation", 6)
	body.add_child(side)

	world_atlas_info_lbl = theme.make_label(13)
	side.add_child(world_atlas_info_lbl)

	var arr_hdr: Label = theme.make_label(13)
	arr_hdr.text = "Provincial Teleport Arrays & Major Sites:"
	side.add_child(arr_hdr)

	var arr_scroll := ScrollContainer.new()
	arr_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	side.add_child(arr_scroll)
	world_atlas_arrays_box = VBoxContainer.new()
	world_atlas_arrays_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	world_atlas_arrays_box.add_theme_constant_override("separation", 4)
	arr_scroll.add_child(world_atlas_arrays_box)

	world_atlas_footer_lbl = theme.make_label(13)
	vbox.add_child(world_atlas_footer_lbl)


func _atlas_coords_from_pos(pos: Vector2) -> Vector2i:
	var sz := world_atlas_tex.size
	if sz.x <= 0.0 or sz.y <= 0.0:
		return Vector2i(-1, -1)
	var tx := clampi(int(floor(pos.x * float(_world_atlas_w) / sz.x)), 0, _world_atlas_w - 1)
	var ty := clampi(int(floor(pos.y * float(_world_atlas_h) / sz.y)), 0, _world_atlas_h - 1)
	return Vector2i(tx, ty)


func _on_world_atlas_input(ev: InputEvent) -> void:
	if sim == null:
		return
	if ev is InputEventMouseMotion:
		var tc := _atlas_coords_from_pos(ev.position)
		if tc.x >= 0:
			world_atlas_footer_lbl.text = sim.atlas_tile_info(tc.x, tc.y) + "   |   Left-click map to travel here"
	elif ev is InputEventMouseButton and ev.pressed and ev.button_index == MOUSE_BUTTON_LEFT:
		var tc := _atlas_coords_from_pos(ev.position)
		if tc.x >= 0:
			world_atlas_footer_lbl.text = sim.atlas_travel_to(tc.x, tc.y)


func _refresh_world_atlas_modal(title_s: String) -> void:
	if sim == null:
		return
	world_atlas_panel.visible = true
	var hi_col: Color = _theme.role("ui_highlight")
	var text_col: Color = _theme.role("ui_text")
	var dim_col: Color = _theme.role("ui_text_dim")
	var bg_col: Color = _theme.role("ui_background")
	bg_col.a = 0.96
	var panel_col: Color = _theme.role("ui_panel")
	_theme.set_panel_bg(world_atlas_panel, bg_col, hi_col)
	world_atlas_title.text = title_s
	world_atlas_title.add_theme_color_override("font_color", hi_col)
	_theme.restyle_button(world_atlas_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
	for i in world_atlas_tab_btns.size():
		_theme.restyle_button(world_atlas_tab_btns[i], bg_col, panel_col, hi_col, text_col, dim_col, i == world_atlas_overlay_mode, 12)
	for i in world_atlas_zoom_btns.size():
		_theme.restyle_button(world_atlas_zoom_btns[i], bg_col, panel_col, hi_col, text_col, dim_col, (i + 1) == world_atlas_zoom, 12)

	var d: Dictionary = sim.world_atlas_data(world_atlas_overlay_mode)
	if not d.has("width"):
		return
	_world_atlas_w = int(d.width)
	_world_atlas_h = int(d.height)
	_theme.update_rgba_texture(world_atlas_tex, _world_atlas_cache, _world_atlas_w, _world_atlas_h, d.rgba)
	world_atlas_tex.custom_minimum_size = Vector2(_world_atlas_w * 3 * world_atlas_zoom, _world_atlas_h * 3 * world_atlas_zoom)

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
		c.queue_free()
	var sites: Array = d.get("sites", [])
	var shown := 0
	for s in sites:
		var is_array := str(s.get("tag", "")) == "provincial_teleport_array"
		if is_array or shown < 10:
			var prefix := "[ARRAY] " if is_array else ""
			var btn: Button = _theme.make_button("%s%s [%d,%d]" % [prefix, str(s.name), int(s.x), int(s.y)], 11, is_array)
			btn.focus_mode = Control.FOCUS_NONE
			var sid := int(s.id)
			var sx := int(s.x)
			var sy := int(s.y)
			btn.pressed.connect(func() -> void:
				if is_array:
					world_atlas_footer_lbl.text = sim.atlas_teleport_array(sid)
				else:
					world_atlas_footer_lbl.text = sim.atlas_travel_to(sx, sy)
			)
			_theme.restyle_button(btn, bg_col, panel_col, hi_col, text_col, dim_col, is_array, 11)
			world_atlas_arrays_box.add_child(btn)
			shown += 1


func _process(delta: float) -> void:
	if _pulsed_hud_action == "" or not tutorial_banner_panel.visible:
		return
	_pulse_time += delta
	var w := 0.5 + 0.5 * sin(_pulse_time * 6.5)
	var pulse_col := Color(1.0, 0.85, 0.35).lerp(Color(1.0, 1.0, 0.88), w)
	for item in toolbar_buttons:
		var b: Button = item.btn
		if str(item.get("action", "")) == _pulsed_hud_action:
			b.modulate = pulse_col
		else:
			b.modulate = Color.WHITE
	if hotbar_btns.size() > 0:
		hotbar_btns[0].modulate = pulse_col if _pulsed_hud_action == "hotbar_1" else Color.WHITE


func get_tutorial_target() -> Dictionary:
	return _last_tut_target


func _build_tutorial_banner(theme) -> void:
	tutorial_banner_panel = theme.make_panel(8, true)
	tutorial_banner_panel.visible = false
	tutorial_banner_panel.offset_left = 420
	tutorial_banner_panel.anchor_right = 1.0
	tutorial_banner_panel.offset_right = -236
	tutorial_banner_panel.offset_top = 12
	add_child(tutorial_banner_panel)

	var vbox := VBoxContainer.new()
	vbox.add_theme_constant_override("separation", 4)
	tutorial_banner_panel.add_child(vbox)

	tut_hdr_lbl = theme.make_label(13)
	vbox.add_child(tut_hdr_lbl)
	tut_obj_lbl = theme.make_label(14)
	tut_obj_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	vbox.add_child(tut_obj_lbl)
	tut_tip_lbl = theme.make_label(12)
	tut_tip_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	vbox.add_child(tut_tip_lbl)

	var brow := HBoxContainer.new()
	brow.add_theme_constant_override("separation", 6)
	vbox.add_child(brow)
	tut_safe_btn = theme.make_button("Safe Practice: ON", 11, false)
	tut_safe_btn.focus_mode = Control.FOCUS_NONE
	tut_safe_btn.pressed.connect(func() -> void:
		if sim != null:
			var cur := _parse_json_dict(sim.tutorial_ui_json())
			sim.set_tutorial_safe_practice(not bool(cur.get("safe_practice", true)))
	)
	brow.add_child(tut_safe_btn)

	tut_comp_btn = theme.make_button("Compendium (?)", 11, false)
	tut_comp_btn.focus_mode = Control.FOCUS_NONE
	tut_comp_btn.pressed.connect(func() -> void:
		var ch := 0
		if sim != null:
			ch = int(_parse_json_dict(sim.tutorial_ui_json()).get("chapter", 0))
		open_compendium(ch, "")
	)
	brow.add_child(tut_comp_btn)

	tut_continue_btn = theme.make_button("Continue in Full World", 11, true)
	tut_continue_btn.focus_mode = Control.FOCUS_NONE
	tut_continue_btn.visible = false
	tut_continue_btn.pressed.connect(func() -> void:
		if sim != null:
			sim.continue_tutorial_in_sandbox()
	)
	brow.add_child(tut_continue_btn)

	tut_academy_btn = theme.make_button("Academy", 11, false)
	tut_academy_btn.focus_mode = Control.FOCUS_NONE
	tut_academy_btn.pressed.connect(func() -> void:
		var ch := 1
		if sim != null:
			ch = int(_parse_json_dict(sim.tutorial_ui_json()).get("chapter", 1))
		if _callbacks.has("open_tutorials"):
			_callbacks.open_tutorials.call(ch)
	)
	brow.add_child(tut_academy_btn)


func _refresh_tutorial_banner(bg_col: Color, panel_col: Color, hi_col: Color, text_col: Color, dim_col: Color) -> void:
	if sim == null or tutorial_banner_panel == null:
		return
	var t: Dictionary = _parse_json_dict(sim.tutorial_ui_json())
	var active := bool(t.get("active", false))
	tutorial_banner_panel.visible = active
	if not active:
		_last_tut_target = {}
		if _pulsed_hud_action != "":
			_pulsed_hud_action = ""
			for item in toolbar_buttons:
				(item.btn as Button).modulate = Color.WHITE
			if hotbar_btns.size() > 0:
				hotbar_btns[0].modulate = Color.WHITE
		return

	var ch := int(t.get("chapter", 1))
	var completed := bool(t.get("completed", false))
	if completed and _callbacks.has("mark_tutorial_completed"):
		_callbacks.mark_tutorial_completed.call(ch)

	_theme.set_panel_bg(tutorial_banner_panel, panel_col, hi_col)
	tut_hdr_lbl.text = "%s · %s" % [str(t.get("chapter_title", "Tutorial")), str(t.get("step_title", ""))]
	tut_hdr_lbl.add_theme_color_override("font_color", dim_col)
	tut_obj_lbl.text = "Objective: %s" % str(t.get("objective", ""))
	tut_obj_lbl.add_theme_color_override("font_color", hi_col)
	tut_tip_lbl.text = str(t.get("worked_example", ""))
	tut_tip_lbl.add_theme_color_override("font_color", text_col)

	var sp_on := bool(t.get("safe_practice", true))
	tut_safe_btn.text = "Safe Practice: ON" if sp_on else "Safe Practice: OFF"
	_theme.restyle_button(tut_safe_btn, bg_col, panel_col, hi_col, text_col, dim_col, sp_on, 11)
	_theme.restyle_button(tut_comp_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)
	tut_continue_btn.visible = completed and bool(t.get("can_continue_sandbox", false))
	_theme.restyle_button(tut_continue_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 11)
	_theme.restyle_button(tut_academy_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)

	var has_tile := bool(t.get("has_target_tile", false)) and not completed
	_last_tut_target = {
		"active": has_tile,
		"x": int(t.get("target_x", 0)),
		"y": int(t.get("target_y", 0)),
		"label": str(t.get("target_tile_label", "")),
	}
	var hud_act := "" if completed else str(t.get("target_hud_action", ""))
	if hud_act != _pulsed_hud_action:
		_pulsed_hud_action = hud_act
		for item in toolbar_buttons:
			(item.btn as Button).modulate = Color.WHITE
		if hotbar_btns.size() > 0:
			hotbar_btns[0].modulate = Color.WHITE


func _build_compendium_modal(theme) -> void:
	compendium_panel = theme.make_panel(14, true)
	compendium_panel.visible = false
	compendium_panel.anchor_left = 0.05
	compendium_panel.anchor_right = 0.95
	compendium_panel.anchor_top = 0.06
	compendium_panel.anchor_bottom = 0.94
	add_child(compendium_panel)

	var vbox := VBoxContainer.new()
	vbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	vbox.add_theme_constant_override("separation", 8)
	compendium_panel.add_child(vbox)

	var hdr := HBoxContainer.new()
	hdr.add_theme_constant_override("separation", 8)
	vbox.add_child(hdr)
	compendium_title_lbl = theme.make_label(20)
	compendium_title_lbl.text = "Dao Compendium & Controls Encyclopedia (? / F1)"
	compendium_title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hdr.add_child(compendium_title_lbl)

	compendium_search = LineEdit.new()
	compendium_search.placeholder_text = "Search mechanics, hotkeys, Feng Shui, alchemy, Ti Xiu..."
	compendium_search.custom_minimum_size = Vector2(320, 0)
	compendium_search.text_changed.connect(func(_new_t: String) -> void: _refresh_compendium())
	compendium_search.gui_input.connect(func(ev: InputEvent) -> void:
		if ev is InputEventKey and ev.pressed and ev.keycode == KEY_ESCAPE:
			compendium_search.release_focus()
			_callbacks.close_modal.call()
			compendium_panel.visible = false
			get_viewport().set_input_as_handled()
	)
	hdr.add_child(compendium_search)

	compendium_clear_btn = theme.make_button("Clear", 12, false)
	compendium_clear_btn.focus_mode = Control.FOCUS_NONE
	compendium_clear_btn.pressed.connect(func() -> void:
		compendium_search.text = ""
		_refresh_compendium()
	)
	hdr.add_child(compendium_clear_btn)

	compendium_close_btn = theme.make_button("Close (Esc)", 13, false)
	compendium_close_btn.focus_mode = Control.FOCUS_NONE
	compendium_close_btn.pressed.connect(func() -> void:
		compendium_search.release_focus()
		compendium_panel.visible = false
		_callbacks.close_modal.call()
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
			_refresh_compendium()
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


func open_compendium(cat := 0, query := "") -> void:
	if compendium_panel == null:
		return
	compendium_category = clampi(cat, 0, 6)
	if query != "":
		compendium_search.text = query
	title_modal_kind = "controls_direct"
	modal_panel.visible = false
	compendium_panel.visible = true
	_refresh_compendium()


func _refresh_compendium() -> void:
	if sim == null or compendium_panel == null:
		return
	var hi_col: Color = _theme.role("ui_highlight")
	var text_col: Color = _theme.role("ui_text")
	var dim_col: Color = _theme.role("ui_text_dim")
	var bg_col: Color = _theme.role("ui_background")
	bg_col.a = 0.97
	var panel_col: Color = _theme.role("ui_panel")
	_theme.set_panel_bg(compendium_panel, bg_col, hi_col)
	compendium_title_lbl.add_theme_color_override("font_color", hi_col)
	compendium_footer_lbl.add_theme_color_override("font_color", dim_col)
	_theme.restyle_button(compendium_clear_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
	_theme.restyle_button(compendium_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 13)
	for i in compendium_tab_btns.size():
		_theme.restyle_button(compendium_tab_btns[i], bg_col, panel_col, hi_col, text_col, dim_col, i == compendium_category, 12)

	var d: Dictionary = _parse_json_dict(sim.dao_compendium_json(compendium_category, compendium_search.text))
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
			var ccol: Color = _theme.slot_color(int(cl.get("slot", 0)))
			var chex: String = "#" + ccol.to_html(false)
			blocks.append("[color=%s]%s[/color]" % [chex, ct])
	if blocks.is_empty():
		blocks.append("[color=%s]No entries match '%s'. Clear the filter or switch chapter tabs.[/color]" % [dim_hex, compendium_search.text.replace("[", "[lb]")])
	compendium_rich.text = "\n".join(blocks)
	compendium_rich.add_theme_font_size_override("normal_font_size", _theme.scaled_font(14))
	compendium_rich.scroll_to_line(0)
