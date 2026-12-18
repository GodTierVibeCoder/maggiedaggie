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
var log_drag_hdr: HBoxContainer
var log_drag_lbl: Label
var log_rich: RichTextLabel

var hotbar_panel: PanelContainer
var hotbar_box: HBoxContainer
var hotbar_btns: Array[Button] = []
var pinned_quick_btns: Array[Dictionary] = []
var hotbar_scale_box: HBoxContainer
var hotbar_scale_minus_btn: Button
var hotbar_scale_pct_btn: Button
var hotbar_scale_plus_btn: Button
var drawer_toggle_btn: Button
var toolbar_scroll: ScrollContainer
var toolbar_box: HFlowContainer
var toolbar_buttons: Array[Dictionary] = []

var touch_hud_container: HBoxContainer
var touch_dpad_panel: PanelContainer
var touch_dpad_btns: Array[Button] = []
var touch_actions_panel: PanelContainer
var touch_actions_grid: GridContainer
var touch_btn_talk: Button
var touch_btn_npc_menu: Button
var touch_btn_pickup: Button
var touch_btn_stairs: Button
var touch_btn_here: Button
var touch_btn_center: Button
var touch_btn_cancel: Button
var touch_btn_log: Button

var touch_hud_active := false
var hide_keybinds := false
var _show_toolbar_pref := true
var _drawer_collapsed_pref := false
var drawer_expanded := true
var compact_log_expanded := false
var _is_compact_vp := false
var _camera_panned := false
var touch_dpad_scale := 1.0
var touch_dpad_opacity := 0.90
var touch_dpad_side := 0  # 0 = Bottom-Left, 1 = Bottom-Right
var hotbar_scale := 1.0
var hud_opacity := 0.90
var show_minimap_pref := true
var log_height_mode := 1  # 0 = Compact, 1 = Standard, 2 = Tall, 3 = Hidden
var _active_menu_win_kind := "menu"

var menu_panel: PanelContainer
var menu_drag_bar: PanelContainer
var menu_drag_lbl: Label
var menu_drag_close_btn: Button
var menu_box: VBoxContainer
var menu_rows: Array[Dictionary] = []
var menu_footer_lbl: Label

var inv_panel: PanelContainer
var inv_drag_bar: PanelContainer
var inv_drag_lbl: Label
var inv_drag_close_btn: Button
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
var tut_drag_hdr: HBoxContainer
var tut_hdr_lbl: Label
var tut_collapse_btn: Button
var tut_obj_lbl: Label
var tut_tip_lbl: Label
var tut_brow: HBoxContainer
var tut_safe_btn: Button
var tut_comp_btn: Button
var tut_continue_btn: Button
var tut_academy_btn: Button
var tut_banner_minimized := false
var _panel_offsets := {}
var _active_drag_count := 0
var _last_tut_target := {}
var _last_pending_tap := {}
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

var save_mgr_panel: PanelContainer
var save_mgr_title_lbl: Label
var save_mgr_close_btn: Button
var save_mgr_dir_lbl: Label
var save_mgr_status_lbl: Label
var save_mgr_label_row: HBoxContainer
var save_mgr_label_edit: LineEdit
var save_mgr_quicksave_btn: Button
var save_mgr_new_locked_btn: Button
var save_mgr_new_slot_btn: Button
var save_mgr_import_btn: Button
var save_mgr_list_vbox: VBoxContainer
var save_mgr_card_panels: Array[PanelContainer] = []
var save_mgr_card_btns: Array[Dictionary] = []
var save_mgr_card_lbls: Array[Dictionary] = []
var save_mgr_mods_dir := ""
var save_mgr_is_playing := false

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
	_bind_panel_drag(head_row, top_panel, "hud_top", false)
	p_stats.add_child(head_row)
	hud_name_lbl = theme.make_label(14)
	hud_name_lbl.mouse_filter = Control.MOUSE_FILTER_PASS
	hud_name_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hud_name_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	hud_name_lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	head_row.add_child(hud_name_lbl)
	hud_realm_lbl = theme.make_label(12)
	hud_realm_lbl.mouse_filter = Control.MOUSE_FILTER_PASS
	hud_realm_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hud_realm_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	hud_realm_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	hud_realm_lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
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
	atlas_loc_lbl.mouse_filter = Control.MOUSE_FILTER_PASS
	avbox.add_child(atlas_loc_lbl)
	atlas_day_lbl = theme.make_label(11)
	atlas_day_lbl.mouse_filter = Control.MOUSE_FILTER_PASS
	avbox.add_child(atlas_day_lbl)
	_bind_panel_drag(atlas_loc_lbl, atlas_panel, "hud_atlas", false)
	_bind_panel_drag(atlas_day_lbl, atlas_panel, "hud_atlas", false)

	# 3. Bottom-Left Translucent Chronicle Feed
	bottom_panel = theme.make_panel(8)
	bottom_panel.anchor_top = 1.0
	bottom_panel.anchor_bottom = 1.0
	bottom_panel.offset_left = 12
	bottom_panel.offset_top = -152
	bottom_panel.offset_right = 510
	bottom_panel.offset_bottom = -12
	add_child(bottom_panel)
	var bvbox := VBoxContainer.new()
	bvbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	bvbox.add_theme_constant_override("separation", 2)
	bottom_panel.add_child(bvbox)
	log_drag_hdr = HBoxContainer.new()
	_bind_panel_drag(log_drag_hdr, bottom_panel, "hud_log", true)
	bvbox.add_child(log_drag_hdr)
	log_drag_lbl = theme.make_label(11)
	log_drag_lbl.text = "⠿ Chronicle"
	log_drag_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	log_drag_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	log_drag_lbl.mouse_filter = Control.MOUSE_FILTER_PASS
	log_drag_hdr.add_child(log_drag_lbl)
	log_rich = RichTextLabel.new()
	log_rich.bbcode_enabled = true
	log_rich.scroll_following = true
	log_rich.fit_content = false
	log_rich.add_theme_font_size_override("normal_font_size", theme.scaled_font(13))
	log_rich.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	log_rich.size_flags_vertical = Control.SIZE_EXPAND_FILL
	bvbox.add_child(log_rich)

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

	var top_row := HBoxContainer.new()
	top_row.add_theme_constant_override("separation", 4)
	hvbox.add_child(top_row)

	hotbar_box = HBoxContainer.new()
	hotbar_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hotbar_box.add_theme_constant_override("separation", 4)
	top_row.add_child(hotbar_box)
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

	var quick_defs := [
		["Inv (i)", "Inv", "inventory"],
		["Status (f)", "Status", "profile"],
		["Craft (r)", "Craft", "crafting"],
		["Quests (j)", "Quests", "quests"],
	]
	for qd in quick_defs:
		var qfull := str(qd[0])
		var qshort := str(qd[1])
		var qact := str(qd[2])
		var qb: Button = theme.make_button(qfull, 11, false)
		qb.focus_mode = Control.FOCUS_NONE
		qb.visible = false
		qb.pressed.connect(func() -> void:
			_callbacks.toolbar_action.call(qact)
		)
		top_row.add_child(qb)
		pinned_quick_btns.append({"btn": qb, "full": qfull, "short": qshort, "action": qact})

	hotbar_scale_box = HBoxContainer.new()
	hotbar_scale_box.add_theme_constant_override("separation", 2)
	top_row.add_child(hotbar_scale_box)
	hotbar_scale_minus_btn = theme.make_button("-", 11, false)
	hotbar_scale_minus_btn.focus_mode = Control.FOCUS_NONE
	hotbar_scale_minus_btn.tooltip_text = "Shrink Technique & Action Bar"
	hotbar_scale_minus_btn.pressed.connect(func() -> void:
		if _callbacks.has("adjust_hotbar_scale"):
			_callbacks.adjust_hotbar_scale.call(-10)
	)
	hotbar_scale_box.add_child(hotbar_scale_minus_btn)
	hotbar_scale_pct_btn = theme.make_button("100%", 11, false)
	hotbar_scale_pct_btn.focus_mode = Control.FOCUS_NONE
	hotbar_scale_pct_btn.tooltip_text = "Reset Technique & Action Bar scale to 100%"
	hotbar_scale_pct_btn.pressed.connect(func() -> void:
		if _callbacks.has("adjust_hotbar_scale"):
			_callbacks.adjust_hotbar_scale.call(0)
	)
	hotbar_scale_box.add_child(hotbar_scale_pct_btn)
	hotbar_scale_plus_btn = theme.make_button("+", 11, false)
	hotbar_scale_plus_btn.focus_mode = Control.FOCUS_NONE
	hotbar_scale_plus_btn.tooltip_text = "Enlarge Technique & Action Bar"
	hotbar_scale_plus_btn.pressed.connect(func() -> void:
		if _callbacks.has("adjust_hotbar_scale"):
			_callbacks.adjust_hotbar_scale.call(10)
	)
	hotbar_scale_box.add_child(hotbar_scale_plus_btn)

	drawer_toggle_btn = theme.make_button("▾ Hide", 11, true)
	drawer_toggle_btn.focus_mode = Control.FOCUS_NONE
	drawer_toggle_btn.pressed.connect(func() -> void:
		drawer_expanded = not drawer_expanded
		apply_layout(get_viewport_rect().size)
	)
	top_row.add_child(drawer_toggle_btn)

	toolbar_scroll = ScrollContainer.new()
	toolbar_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	toolbar_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hvbox.add_child(toolbar_scroll)

	toolbar_box = HFlowContainer.new()
	toolbar_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	toolbar_box.add_theme_constant_override("h_separation", 4)
	toolbar_box.add_theme_constant_override("v_separation", 4)
	toolbar_scroll.add_child(toolbar_box)
	var defs := [
		["Inv (i)", "Inv", "inventory", false],
		["Cult (v)", "Cult", "cultivation", false],
		["Med (m)", "Med", "meditate", false],
		["Craft (r)", "Craft", "crafting", false],
		["Status (f)", "Status", "profile", false],
		["Clan (t)", "Clan", "family", false],
		["Map (Tab)", "Map", "overworld", false],
		["Atlas (M)", "Atlas", "world_atlas", true],
		["Sect (F6)", "Sect", "sect", false],
		["Quests (j)", "Quests", "quests", false],
		["Empire (I)", "Empire", "empire", false],
		["Paths (B)", "Paths", "body_soul", false],
		["Scrolls (L)", "Scrolls", "leaderboards", false],
		["Wars (W)", "Wars", "diplomacy", false],
		["Fabao (N)", "Fabao", "natal", false],
		["Arts (P)", "Arts", "physician", false],
		["World (E)", "World", "phenomena", false],
		["Heaven (U)", "Heaven", "celestial", true],
		["Court (])", "Court", "court", false],
		["Logs (F7)", "Logs", "chronicles", false],
		["Rivals (F8)", "Rivals", "nemeses", false],
		["FengShui (Shift+F)", "FengShui", "feng_shui_overlay", true],
		["Arch (F9)", "Arch", "architect", false],
		["Help (?)", "Help", "controls", true],
		["Save (F2)", "Save", "save", false],
		["Saves", "Saves", "save_manager", true],
		["Cfg", "Settings", "settings", false],
		["Title", "Title", "title", false],
	]
	for item in defs:
		var lbl := str(item[0])
		var short_lbl := str(item[1])
		var act := str(item[2])
		var accent := bool(item[3])
		var btn: Button = theme.make_button(lbl, 11, accent)
		btn.focus_mode = Control.FOCUS_NONE
		btn.pressed.connect(func() -> void:
			if touch_hud_active and _drawer_collapsed_pref and not act in ["meditate", "feng_shui_overlay", "save"]:
				drawer_expanded = false
				apply_layout(get_viewport_rect().size)
			_callbacks.toolbar_action.call(act)
		)
		toolbar_box.add_child(btn)
		toolbar_buttons.append({"btn": btn, "accent": accent, "action": act, "full": lbl, "short": short_lbl})

	# 5. Bottom-Left 8-Way Virtual D-Pad + Context Quick-Action Pills (for Mobile/Touch HUD)
	touch_hud_container = HBoxContainer.new()
	touch_hud_container.visible = false
	touch_hud_container.anchor_left = 0.0
	touch_hud_container.anchor_top = 1.0
	touch_hud_container.anchor_right = 0.0
	touch_hud_container.anchor_bottom = 1.0
	touch_hud_container.grow_vertical = Control.GROW_DIRECTION_BEGIN
	touch_hud_container.add_theme_constant_override("separation", 8)
	add_child(touch_hud_container)

	touch_dpad_panel = theme.make_panel(6, true)
	touch_hud_container.add_child(touch_dpad_panel)
	var dgrid := GridContainer.new()
	dgrid.columns = 3
	dgrid.add_theme_constant_override("h_separation", 4)
	dgrid.add_theme_constant_override("v_separation", 4)
	touch_dpad_panel.add_child(dgrid)
	var dpad_defs := [
		["↖", "-1,-1"], ["↑", "0,-1"], ["↗", "1,-1"],
		["←", "-1,0"],  ["●", "wait"], ["→", "1,0"],
		["↙", "-1,1"],  ["↓", "0,1"],  ["↘", "1,1"],
	]
	for dd in dpad_defs:
		var cap := str(dd[0])
		var dcmd := str(dd[1])
		var db: Button = theme.make_button(cap, 15, dcmd == "wait")
		db.focus_mode = Control.FOCUS_NONE
		db.custom_minimum_size = Vector2(44, 40)
		if dcmd == "wait":
			db.pressed.connect(func() -> void: _callbacks.toolbar_action.call("wait"))
		else:
			var full_dir := "move_dir:" + dcmd
			db.button_down.connect(func() -> void:
				if _callbacks.has("dpad_hold_start"):
					_callbacks.dpad_hold_start.call(full_dir)
				else:
					_callbacks.toolbar_action.call(full_dir)
			)
			db.button_up.connect(func() -> void:
				if _callbacks.has("dpad_hold_end"):
					_callbacks.dpad_hold_end.call()
			)
		dgrid.add_child(db)
		touch_dpad_btns.append(db)

	touch_actions_panel = theme.make_panel(6, false)
	touch_actions_panel.size_flags_vertical = Control.SIZE_SHRINK_END
	touch_hud_container.add_child(touch_actions_panel)
	touch_actions_grid = GridContainer.new()
	touch_actions_grid.columns = 2
	touch_actions_grid.add_theme_constant_override("h_separation", 5)
	touch_actions_grid.add_theme_constant_override("v_separation", 5)
	touch_actions_panel.add_child(touch_actions_grid)

	touch_btn_talk = theme.make_button("Talk", 12, true)
	touch_btn_talk.custom_minimum_size = Vector2(78, 38)
	touch_btn_talk.focus_mode = Control.FOCUS_NONE
	touch_btn_talk.pressed.connect(func() -> void: _callbacks.toolbar_action.call("interact_nearest"))
	touch_actions_grid.add_child(touch_btn_talk)

	touch_btn_npc_menu = theme.make_button("Interact ☰", 12, true)
	touch_btn_npc_menu.custom_minimum_size = Vector2(78, 38)
	touch_btn_npc_menu.focus_mode = Control.FOCUS_NONE
	touch_btn_npc_menu.pressed.connect(func() -> void: _callbacks.toolbar_action.call("interact_menu"))
	touch_actions_grid.add_child(touch_btn_npc_menu)

	touch_btn_pickup = theme.make_button("Pick Up", 12, true)
	touch_btn_pickup.custom_minimum_size = Vector2(78, 38)
	touch_btn_pickup.focus_mode = Control.FOCUS_NONE
	touch_btn_pickup.pressed.connect(func() -> void: _callbacks.toolbar_action.call("pickup"))
	touch_actions_grid.add_child(touch_btn_pickup)

	touch_btn_stairs = theme.make_button("Descend", 12, true)
	touch_btn_stairs.custom_minimum_size = Vector2(78, 38)
	touch_btn_stairs.focus_mode = Control.FOCUS_NONE
	touch_btn_stairs.pressed.connect(func() -> void: _callbacks.toolbar_action.call("stairs_or_enter"))
	touch_actions_grid.add_child(touch_btn_stairs)

	touch_btn_here = theme.make_button("Here ☰", 12, false)
	touch_btn_here.custom_minimum_size = Vector2(78, 38)
	touch_btn_here.focus_mode = Control.FOCUS_NONE
	touch_btn_here.pressed.connect(func() -> void: _callbacks.toolbar_action.call("own_tile_menu"))
	touch_actions_grid.add_child(touch_btn_here)

	touch_btn_center = theme.make_button("Center", 12, true)
	touch_btn_center.custom_minimum_size = Vector2(78, 38)
	touch_btn_center.focus_mode = Control.FOCUS_NONE
	touch_btn_center.pressed.connect(func() -> void:
		if _callbacks.has("center_camera"):
			_callbacks.center_camera.call()
	)
	touch_actions_grid.add_child(touch_btn_center)

	touch_btn_cancel = theme.make_button("✕ Back", 12, true)
	touch_btn_cancel.custom_minimum_size = Vector2(78, 38)
	touch_btn_cancel.focus_mode = Control.FOCUS_NONE
	touch_btn_cancel.pressed.connect(func() -> void: _callbacks.toolbar_action.call("cancel"))
	touch_actions_grid.add_child(touch_btn_cancel)

	touch_btn_log = theme.make_button("Log", 12, false)
	touch_btn_log.custom_minimum_size = Vector2(64, 38)
	touch_btn_log.focus_mode = Control.FOCUS_NONE
	touch_btn_log.pressed.connect(func() -> void:
		compact_log_expanded = not compact_log_expanded
		apply_layout(get_viewport_rect().size)
	)
	touch_actions_grid.add_child(touch_btn_log)

	# Tutorial banner built BEFORE floating menus & inventory so Crafting / Context Menus always draw & click ON TOP
	_build_tutorial_banner(theme)

	# Inventory panel + draggable header grip bar
	inv_drag_bar = _make_drag_bar(theme, "⠿ Inventory", func() -> void:
		_callbacks.toolbar_action.call("inventory")
	)
	inv_drag_lbl = inv_drag_bar.get_meta("drag_lbl") as Label
	inv_drag_close_btn = inv_drag_bar.get_meta("close_btn") as Button
	add_child(inv_drag_bar)

	inv_panel = theme.make_panel(10, true)
	inv_panel.visible = false
	inv_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	inv_panel.gui_input.connect(_on_floating_rust_panel_input)
	add_child(inv_panel)
	inv_box = VBoxContainer.new()
	inv_box.mouse_filter = Control.MOUSE_FILTER_IGNORE
	inv_box.add_theme_constant_override("separation", 0)
	inv_panel.add_child(inv_box)
	_bind_rust_window_drag(inv_drag_bar, inv_panel, "inventory")

	# Pooled floating context / crafting / cultivation / architect menu + draggable grip bar (above Inventory)
	menu_drag_bar = _make_drag_bar(theme, "⠿ Window", func() -> void:
		_callbacks.toolbar_action.call("cancel")
	)
	menu_drag_lbl = menu_drag_bar.get_meta("drag_lbl") as Label
	menu_drag_close_btn = menu_drag_bar.get_meta("close_btn") as Button
	add_child(menu_drag_bar)

	menu_panel = theme.make_panel(6, true)
	menu_panel.visible = false
	menu_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	menu_panel.gui_input.connect(_on_floating_rust_panel_input)
	add_child(menu_panel)
	menu_box = VBoxContainer.new()
	menu_box.mouse_filter = Control.MOUSE_FILTER_IGNORE
	menu_box.add_theme_constant_override("separation", 0)
	menu_panel.add_child(menu_box)
	menu_footer_lbl = theme.make_label(12)
	menu_footer_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	menu_footer_lbl.visible = false
	menu_box.add_child(menu_footer_lbl)
	_bind_rust_window_drag(menu_drag_bar, menu_panel, "menu_dynamic")

	# Profile / Status window (6-tab Elin style with 192x192 2x crisp portrait)
	profile_panel = theme.make_panel(12, true)
	profile_panel.visible = false
	profile_panel.anchor_left = 0.04
	profile_panel.anchor_right = 0.88
	profile_panel.anchor_top = 0.08
	profile_panel.anchor_bottom = 0.88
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
	_bind_panel_drag(phead, profile_panel, "profile")
	pvbox.add_child(phead)
	profile_title = theme.make_label(20)
	profile_title.mouse_filter = Control.MOUSE_FILTER_PASS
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
	modal_panel.anchor_left = 0.16
	modal_panel.anchor_right = 0.94
	modal_panel.anchor_top = 0.11
	modal_panel.anchor_bottom = 0.89
	add_child(modal_panel)
	var mvbox := VBoxContainer.new()
	mvbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	mvbox.add_theme_constant_override("separation", 8)
	modal_panel.add_child(mvbox)

	var mhead := HBoxContainer.new()
	_bind_panel_drag(mhead, modal_panel, "modal")
	mvbox.add_child(mhead)
	modal_title = theme.make_label(22)
	modal_title.mouse_filter = Control.MOUSE_FILTER_PASS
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
	_build_compendium_modal(theme)
	_build_save_manager_modal(theme)


func _safe_margins(vp: Vector2) -> Dictionary:
	var pad_x := 10.0
	var pad_y := 10.0
	var win_sz := Vector2(DisplayServer.window_get_size())
	var safe := Rect2i(DisplayServer.get_display_safe_area())
	if win_sz.x > 0.0 and win_sz.y > 0.0 and safe.size.x > 0 and safe.size.y > 0:
		var sx := vp.x / win_sz.x
		var sy := vp.y / win_sz.y
		var left_px := maxf(pad_x, float(safe.position.x) * sx + 4.0)
		var right_px := maxf(pad_x, (win_sz.x - float(safe.end.x)) * sx + 4.0)
		var top_px := maxf(pad_y, float(safe.position.y) * sy + 4.0)
		var bottom_px := maxf(pad_y, (win_sz.y - float(safe.end.y)) * sy + 4.0)
		return {"left": left_px, "right": right_px, "top": top_px, "bottom": bottom_px}
	return {"left": pad_x, "right": pad_x, "top": pad_y, "bottom": pad_y}


func configure_mobile_ui(p_touch_hud: bool, p_hide_keys: bool, p_collapsed_pref: bool, p_show_toolbar: bool, expand_now := false) -> void:
	var prev_touch := touch_hud_active
	var prev_coll_pref := _drawer_collapsed_pref
	touch_hud_active = p_touch_hud
	hide_keybinds = p_hide_keys
	_show_toolbar_pref = p_show_toolbar
	_drawer_collapsed_pref = p_collapsed_pref
	if expand_now:
		drawer_expanded = true
	elif prev_coll_pref != p_collapsed_pref or prev_touch != p_touch_hud:
		drawer_expanded = not p_collapsed_pref
	apply_layout(get_viewport_rect().size)


func configure_hud_prefs(p_dpad_scale: float, p_dpad_opacity: float, p_dpad_side: int, p_hud_opacity: float, p_show_minimap: bool, p_log_height_mode: int, p_hotbar_scale := 1.0) -> void:
	touch_dpad_scale = clampf(p_dpad_scale, 0.60, 1.60)
	touch_dpad_opacity = clampf(p_dpad_opacity, 0.35, 1.0)
	touch_dpad_side = clampi(p_dpad_side, 0, 1)
	hotbar_scale = clampf(p_hotbar_scale, 0.70, 1.60)
	hud_opacity = clampf(p_hud_opacity, 0.60, 1.0)
	show_minimap_pref = p_show_minimap
	log_height_mode = clampi(p_log_height_mode, 0, 3)
	apply_layout(get_viewport_rect().size)


func get_all_window_offsets() -> Dictionary:
	var out := {}
	for k in _panel_offsets:
		var v: Vector2 = _panel_offsets[k]
		out[str(k)] = [v.x, v.y]
	return out


func set_all_window_offsets(saved: Dictionary) -> void:
	_panel_offsets.clear()
	for k in saved:
		var arr: Variant = saved[k]
		if arr is Array and arr.size() >= 2:
			_panel_offsets[str(k)] = Vector2(float(arr[0]), float(arr[1]))
	apply_layout(get_viewport_rect().size)


func reset_all_window_positions() -> void:
	_panel_offsets.clear()
	var vp := get_viewport_rect().size
	if sim != null:
		sim.set_window_position("reset", 0.0, 0.0, vp.x, vp.y)
	apply_layout(vp)
	if _callbacks.has("save_window_offsets"):
		_callbacks.save_window_offsets.call(get_all_window_offsets())


func set_camera_panned(panned: bool) -> void:
	_camera_panned = panned
	if touch_btn_center != null:
		touch_btn_center.visible = touch_hud_active and panned


func apply_layout(vp: Vector2) -> void:
	if top_panel == null:
		return
	var safe := _safe_margins(vp)
	var sl := float(safe.get("left", 10.0))
	var sr := float(safe.get("right", 10.0))
	var st := float(safe.get("top", 10.0))
	var sb := float(safe.get("bottom", 10.0))
	_is_compact_vp = vp.y < 520.0 or vp.x < 960.0

	# Top-Left Player Plaque (draggable via head_row)
	var plaque_w := 246.0 if vp.x < 760.0 else (284.0 if _is_compact_vp else 396.0)
	top_panel.anchor_left = 0.0
	top_panel.anchor_right = 0.0
	top_panel.anchor_top = 0.0
	top_panel.anchor_bottom = 0.0
	top_panel.offset_left = sl
	top_panel.offset_top = st
	top_panel.offset_right = sl + plaque_w
	top_panel.offset_bottom = st + 148.0
	_apply_panel_drag_offset(top_panel, "hud_top", vp, true)
	if _is_compact_vp:
		hud_portrait_frame.custom_minimum_size = Vector2(54, 54)
		hud_portrait_rect.custom_minimum_size = Vector2(46, 46)
	else:
		hud_portrait_frame.custom_minimum_size = Vector2(92, 92)
		hud_portrait_rect.custom_minimum_size = Vector2(84, 84)

	# Top-Right Mini-Atlas (draggable via atlas labels)
	var atlas_w := 128.0 if vp.x < 760.0 else (142.0 if _is_compact_vp else 216.0)
	atlas_panel.anchor_left = 1.0
	atlas_panel.anchor_right = 1.0
	atlas_panel.anchor_top = 0.0
	atlas_panel.anchor_bottom = 0.0
	atlas_panel.offset_right = -sr
	atlas_panel.offset_left = -sr - atlas_w
	atlas_panel.offset_top = st
	atlas_panel.offset_bottom = st + (98.0 if _is_compact_vp else 160.0)
	_apply_panel_drag_offset(atlas_panel, "hud_atlas", vp, true)
	atlas_rect.custom_minimum_size = Vector2(110, 54) if vp.x < 760.0 else (Vector2(122, 62) if _is_compact_vp else Vector2(198, 108))

	# Tutorial Banner (top-center, draggable & collapsible)
	if tutorial_banner_panel != null:
		tutorial_banner_panel.anchor_left = 0.0
		tutorial_banner_panel.anchor_right = 1.0
		tutorial_banner_panel.anchor_top = 0.0
		tutorial_banner_panel.anchor_bottom = 0.0
		tutorial_banner_panel.offset_left = sl + plaque_w + 8.0
		tutorial_banner_panel.offset_right = -sr - (atlas_w + 8.0 if show_minimap_pref else 0.0)
		tutorial_banner_panel.offset_top = st
		tutorial_banner_panel.offset_bottom = st + 136.0
		_apply_panel_drag_offset(tutorial_banner_panel, "tutorial", vp, false)

	# Touch HUD (8-Way D-Pad + Context Quick-Action Pills) with dedicated size, opacity & handedness
	var dbtn_sz := (Vector2(40, 36) if _is_compact_vp else Vector2(46, 42)) * touch_dpad_scale
	var dgrid_h := dbtn_sz.y * 3.0 + 22.0
	if touch_hud_container != null:
		touch_hud_container.modulate.a = touch_dpad_opacity
		var swap_right := touch_dpad_side == 1
		if swap_right:
			touch_hud_container.anchor_left = 1.0
			touch_hud_container.anchor_right = 1.0
			touch_hud_container.grow_horizontal = Control.GROW_DIRECTION_BEGIN
			touch_hud_container.offset_right = -sr
			touch_hud_container.offset_left = -sr - 10.0
		else:
			touch_hud_container.anchor_left = 0.0
			touch_hud_container.anchor_right = 0.0
			touch_hud_container.grow_horizontal = Control.GROW_DIRECTION_END
			touch_hud_container.offset_left = sl
			touch_hud_container.offset_right = sl + 10.0
		touch_hud_container.anchor_top = 1.0
		touch_hud_container.anchor_bottom = 1.0
		touch_hud_container.grow_vertical = Control.GROW_DIRECTION_BEGIN
		touch_hud_container.offset_bottom = -sb
		touch_hud_container.offset_top = -sb - dgrid_h
		var dpad_font := clampi(int(round(15.0 * clampf(touch_dpad_scale, 0.72, 1.45))), 11, 22)
		for db in touch_dpad_btns:
			db.custom_minimum_size = dbtn_sz
			db.add_theme_font_size_override("font_size", _theme.scaled_font(dpad_font))
		var act_scale := clampf(touch_dpad_scale, 0.76, 1.38)
		var abtn_w := (72.0 if _is_compact_vp else 80.0) * act_scale
		var abtn_h := (32.0 if _is_compact_vp else 38.0) * act_scale
		var af_sz := clampi(int(round(12.0 * act_scale)), 10, 17)
		for ab in [touch_btn_talk, touch_btn_npc_menu, touch_btn_pickup, touch_btn_stairs, touch_btn_here, touch_btn_center, touch_btn_cancel, touch_btn_log]:
			if ab != null:
				ab.custom_minimum_size = Vector2(abtn_w, abtn_h)
				ab.add_theme_font_size_override("font_size", _theme.scaled_font(af_sz))
		if touch_btn_log != null:
			touch_btn_log.visible = touch_hud_active and _is_compact_vp

	# Chronicle Log (Bottom-Left or opposite D-Pad; supports Compact / Standard / Tall / Hidden + drag)
	var log_heights := [92.0, 140.0, 220.0, 0.0]
	var std_log_h: float = log_heights[clampi(log_height_mode, 0, 3)]
	var swap_drawer_left := touch_hud_active and touch_dpad_side == 1

	# Bottom-Right (or Bottom-Left when Left-Handed D-Pad) Scalable Hotbar + Collapsible Menu Drawer
	var base_drawer_w := minf(440.0, vp.x * 0.50) if (touch_hud_active or _is_compact_vp) else 720.0
	var max_avail_w := maxf(260.0, vp.x - sl - sr - (324.0 if (not touch_hud_active and log_height_mode != 3) else 16.0))
	var drawer_w := clampf(base_drawer_w * hotbar_scale, 260.0, max_avail_w)

	if touch_hud_active:
		bottom_panel.anchor_top = 1.0
		bottom_panel.anchor_bottom = 1.0
		if swap_drawer_left:
			bottom_panel.anchor_left = 1.0
			bottom_panel.anchor_right = 1.0
			bottom_panel.offset_right = -sr
			bottom_panel.offset_left = -sr - (plaque_w if _is_compact_vp else 330.0)
		else:
			bottom_panel.anchor_left = 0.0
			bottom_panel.anchor_right = 0.0
			bottom_panel.offset_left = sl
			bottom_panel.offset_right = sl + (plaque_w if _is_compact_vp else 330.0)
		var stack_pad := dgrid_h + 10.0
		var log_h_m := (124.0 if compact_log_expanded else 70.0) if _is_compact_vp else maxf(68.0, std_log_h - 40.0)
		bottom_panel.offset_bottom = -sb - stack_pad
		bottom_panel.offset_top = -sb - stack_pad - log_h_m
	else:
		var desk_log_w := minf(498.0, maxf(300.0, vp.x - sl - sr - drawer_w - 14.0))
		bottom_panel.anchor_left = 0.0
		bottom_panel.anchor_right = 0.0
		bottom_panel.anchor_top = 1.0
		bottom_panel.anchor_bottom = 1.0
		bottom_panel.offset_left = sl
		bottom_panel.offset_right = sl + desk_log_w
		bottom_panel.offset_bottom = -sb
		bottom_panel.offset_top = -sb - maxf(64.0, std_log_h)
	_apply_panel_drag_offset(bottom_panel, "hud_log", vp, true)

	var hb_font_px := clampi(int(round(11.0 * hotbar_scale)), 9, 20)
	var hb_btn_h := round((30.0 if (touch_hud_active or _is_compact_vp) else 25.0) * hotbar_scale)
	var scaled_hb_font: int = _theme.scaled_font(hb_font_px)
	if swap_drawer_left:
		hotbar_panel.anchor_left = 0.0
		hotbar_panel.anchor_right = 0.0
		hotbar_panel.offset_left = sl
		hotbar_panel.offset_right = sl + drawer_w
	else:
		hotbar_panel.anchor_left = 1.0
		hotbar_panel.anchor_right = 1.0
		hotbar_panel.offset_right = -sr
		hotbar_panel.offset_left = -sr - drawer_w
	hotbar_panel.anchor_top = 1.0
	hotbar_panel.anchor_bottom = 1.0
	hotbar_panel.offset_bottom = -sb
	hotbar_panel.offset_top = -sb - round(44.0 * hotbar_scale)
	if toolbar_scroll != null:
		var show_drawer: bool = _show_toolbar_pref and drawer_expanded
		toolbar_scroll.visible = show_drawer
		if show_drawer:
			var max_dw := drawer_w - 18.0
			var max_dh := minf(196.0 * hotbar_scale, vp.y * (0.54 if _is_compact_vp else 0.44))
			toolbar_scroll.custom_minimum_size = Vector2(max_dw, max_dh)
		else:
			toolbar_scroll.custom_minimum_size = Vector2.ZERO
	if hotbar_scale_box != null:
		hotbar_scale_box.visible = drawer_expanded
		if hotbar_scale_pct_btn != null:
			hotbar_scale_pct_btn.text = "%d%%" % int(round(hotbar_scale * 100.0))
			hotbar_scale_pct_btn.custom_minimum_size = Vector2(round(40.0 * clampf(hotbar_scale, 0.85, 1.35)), hb_btn_h)
			hotbar_scale_pct_btn.add_theme_font_size_override("font_size", scaled_hb_font)
		for sbtn in [hotbar_scale_minus_btn, hotbar_scale_plus_btn]:
			if sbtn != null:
				sbtn.custom_minimum_size = Vector2(round(24.0 * clampf(hotbar_scale, 0.85, 1.35)), hb_btn_h)
				sbtn.add_theme_font_size_override("font_size", scaled_hb_font)
	for hb in hotbar_btns:
		hb.custom_minimum_size.y = hb_btn_h
		hb.add_theme_font_size_override("font_size", scaled_hb_font)
	if drawer_toggle_btn != null:
		drawer_toggle_btn.visible = _show_toolbar_pref
		drawer_toggle_btn.text = "▾ Hide" if drawer_expanded else "☰ Menus"
		drawer_toggle_btn.custom_minimum_size.y = hb_btn_h
		drawer_toggle_btn.add_theme_font_size_override("font_size", scaled_hb_font)
	var show_pinned := (not drawer_expanded) or (not _show_toolbar_pref)
	for qd in pinned_quick_btns:
		var qb := qd.btn as Button
		qb.visible = show_pinned
		qb.text = str(qd.short) if hide_keybinds else str(qd.full)
		qb.custom_minimum_size.y = hb_btn_h
		qb.add_theme_font_size_override("font_size", scaled_hb_font)
	for item in toolbar_buttons:
		var tb := item.btn as Button
		tb.text = str(item.short) if hide_keybinds else str(item.full)
		tb.custom_minimum_size.y = hb_btn_h
		tb.add_theme_font_size_override("font_size", scaled_hb_font)
	if toolbar_scroll != null:
		var show_drawer_post: bool = _show_toolbar_pref and drawer_expanded
		if show_drawer_post:
			var max_dw_post := drawer_w - 18.0
			var max_dh_post := minf(196.0 * hotbar_scale, vp.y * (0.54 if _is_compact_vp else 0.44))
			if toolbar_box != null:
				toolbar_box.custom_minimum_size.x = maxf(180.0, max_dw_post - 8.0)
			var fit_h := maxf(hb_btn_h + 8.0, toolbar_box.get_combined_minimum_size().y + 6.0) if toolbar_box != null else max_dh_post
			toolbar_scroll.custom_minimum_size = Vector2(max_dw_post, minf(fit_h, max_dh_post))
		else:
			toolbar_scroll.custom_minimum_size = Vector2.ZERO
		hotbar_panel.reset_size()

	# Staggered Non-Overlapping Modals & Profile Panel
	var m_top := 0.03 if _is_compact_vp else 0.08
	var m_bot := 0.97 if _is_compact_vp else 0.88
	if profile_panel != null:
		profile_panel.anchor_left = 0.03 if _is_compact_vp else 0.04
		profile_panel.anchor_right = 0.97 if _is_compact_vp else 0.88
		profile_panel.anchor_top = m_top
		profile_panel.anchor_bottom = m_bot
		_reset_anchor_offsets(profile_panel)
		_apply_panel_drag_offset(profile_panel, "profile", vp, true)
		profile_frame.custom_minimum_size = Vector2(118, 118) if _is_compact_vp else Vector2(204, 204)
		profile_portrait.custom_minimum_size = Vector2(108, 108) if _is_compact_vp else Vector2(192, 192)
	if modal_panel != null:
		modal_panel.anchor_left = 0.04 if _is_compact_vp else 0.16
		modal_panel.anchor_right = 0.96 if _is_compact_vp else 0.94
		modal_panel.anchor_top = m_top if _is_compact_vp else 0.11
		modal_panel.anchor_bottom = m_bot if _is_compact_vp else 0.89
		_reset_anchor_offsets(modal_panel)
		_apply_panel_drag_offset(modal_panel, "modal", vp, true)
	if world_atlas_panel != null:
		world_atlas_panel.anchor_left = 0.04
		world_atlas_panel.anchor_right = 0.96
		world_atlas_panel.anchor_top = 0.06
		world_atlas_panel.anchor_bottom = 0.94
		_reset_anchor_offsets(world_atlas_panel)
		_apply_panel_drag_offset(world_atlas_panel, "world_atlas", vp, true)
	if compendium_panel != null:
		compendium_panel.anchor_left = 0.03 if _is_compact_vp else 0.07
		compendium_panel.anchor_right = 0.97 if _is_compact_vp else 0.93
		compendium_panel.anchor_top = m_top if _is_compact_vp else 0.07
		compendium_panel.anchor_bottom = m_bot if _is_compact_vp else 0.92
		_reset_anchor_offsets(compendium_panel)
		_apply_panel_drag_offset(compendium_panel, "compendium", vp, true)
	if save_mgr_panel != null:
		save_mgr_panel.anchor_left = 0.03 if _is_compact_vp else 0.11
		save_mgr_panel.anchor_right = 0.97 if _is_compact_vp else 0.89
		save_mgr_panel.anchor_top = m_top if _is_compact_vp else 0.07
		save_mgr_panel.anchor_bottom = m_bot if _is_compact_vp else 0.92
		_reset_anchor_offsets(save_mgr_panel)
		_apply_panel_drag_offset(save_mgr_panel, "save_mgr", vp, true)


func set_gameplay_visible(vis: bool) -> void:
	top_panel.visible = vis
	atlas_panel.visible = vis and show_minimap_pref
	bottom_panel.visible = vis and (log_height_mode != 3)
	hotbar_panel.visible = vis
	if touch_hud_container != null:
		touch_hud_container.visible = vis and touch_hud_active
	if not vis:
		menu_panel.visible = false
		if menu_drag_bar != null:
			menu_drag_bar.visible = false
		inv_panel.visible = false
		if inv_drag_bar != null:
			inv_drag_bar.visible = false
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
	_show_toolbar_pref = vis
	apply_layout(get_viewport_rect().size)


func set_hover_text(summary: String) -> void:
	hover_label.visible = summary != ""
	hover_label.text = summary


func open_title_modal(kind: String) -> void:
	if sim == null:
		return
	title_modal_kind = kind
	if kind == "changelog":
		var hi_slot := int(_theme.roles.get("ui_highlight", 29))
		var txt_slot := int(_theme.roles.get("ui_text", 31))
		display_modal_dict({
			"active": true,
			"title": "Xianlu Patch Notes — v0.5.11",
			"footer": "See CHANGELOG.md & ROADMAP.md inside the release folder for full details.",
			"lines": [
				{"text": "Multi-Slot Save Manager, Cross-Version Compatibility & Protected Copies:", "slot": hi_slot},
				{"text": "  • Main Menu 'Load & Manage Saves' + In-Game 'Saves' modal lets you load any save on Desktop & Mobile", "slot": txt_slot},
				{"text": "  • Save [LOCKED] Protected Copies that Quicksave (F2) & Travel Autosave never overwrite unless unlocked", "slot": txt_slot},
				{"text": "  • Cross-version save migration & persistent user://saves transfer cleanly across versions with [v0.5.11] badges", "slot": txt_slot},
				{"text": "", "slot": txt_slot},
				{"text": "Scalable Technique Bar, Tutorial Academy Fix & Draggable Windows:", "slot": hi_slot},
				{"text": "  • Technique & Action Bar Scale (70%-160%) in Settings + compact -/100%/+ controls inside Menus drawer", "slot": txt_slot},
				{"text": "  • Fixed Tutorial Academy chapter list & lesson detail panel display + defensive multi-platform rendering", "slot": txt_slot},
				{"text": "  • Drag Crafting, Menus, Inventory, Profile, Settings, World Atlas, Modals & HUD cards by ⠿ grip bar", "slot": txt_slot},
				{"text": "  • Virtual D-Pad Size (60%-160%), 5-Tab Settings, Auto-Explore stop rules & readable Patch Notes colors", "slot": txt_slot},
				{"text": "", "slot": txt_slot},
				{"text": "What's Next (Preview):", "slot": hi_slot},
				{"text": "  • Upcoming Updates: Dedicated Graphical System Windows, Inventory & Storage Rings, Elin-style Skills & Pixel Art upgrades!", "slot": txt_slot},
			],
		})
		return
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
	var hb_font_sz := clampi(int(round(11.0 * hotbar_scale)), 9, 20)
	for hb in hotbar_btns:
		_theme.restyle_button(hb, bg_col, panel_col, hi_col, text_col, dim_col, false, hb_font_sz)
	for sb in [hotbar_scale_minus_btn, hotbar_scale_pct_btn, hotbar_scale_plus_btn]:
		if sb != null:
			_theme.restyle_button(sb, bg_col, panel_col, hi_col, text_col, dim_col, false, hb_font_sz)
	if drawer_toggle_btn != null:
		_theme.restyle_button(drawer_toggle_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, hb_font_sz)
	for qd in pinned_quick_btns:
		_theme.restyle_button(qd.btn, bg_col, panel_col, hi_col, text_col, dim_col, false, hb_font_sz)
	for item in toolbar_buttons:
		var tb := item.btn as Button
		tb.text = str(item.short) if hide_keybinds else str(item.full)
		_theme.restyle_button(tb, bg_col, panel_col, hi_col, text_col, dim_col, bool(item.accent), hb_font_sz)
	if save_mgr_panel != null and save_mgr_panel.visible:
		_refresh_save_manager()
	for db in touch_dpad_btns:
		_theme.restyle_button(db, bg_col, panel_col, hi_col, text_col, dim_col, db.text == "●", 14)
	for ab_t in [
		[touch_btn_talk, true], [touch_btn_npc_menu, true], [touch_btn_pickup, true],
		[touch_btn_stairs, true], [touch_btn_here, false], [touch_btn_center, true],
		[touch_btn_cancel, true], [touch_btn_log, false],
	]:
		if ab_t[0] != null:
			_theme.restyle_button(ab_t[0], bg_col, panel_col, hi_col, text_col, dim_col, bool(ab_t[1]), 12)
	if touch_dpad_panel != null:
		_theme.set_panel_bg(touch_dpad_panel, panel_col, hi_col)
		_theme.set_panel_bg(touch_actions_panel, panel_col, dim_col)
	if menu_drag_bar != null:
		_theme.set_panel_bg(menu_drag_bar, panel_col, hi_col)
		menu_drag_lbl.add_theme_color_override("font_color", hi_col)
		_theme.restyle_button(menu_drag_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)
	if inv_drag_bar != null:
		_theme.set_panel_bg(inv_drag_bar, panel_col, hi_col)
		inv_drag_lbl.add_theme_color_override("font_color", hi_col)
		_theme.restyle_button(inv_drag_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)
	if tut_collapse_btn != null:
		_theme.restyle_button(tut_collapse_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)
	var close_lbl: String = _theme.strip_keybind("Close (Esc)")
	modal_close_btn.text = close_lbl
	profile_close_btn.text = close_lbl
	var probe_lbl: String = _theme.strip_keybind("Probe Aura (P)")
	profile_probe_btn.text = probe_lbl
	_theme.restyle_button(modal_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false)
	_theme.restyle_button(profile_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false)
	_theme.restyle_button(end_load_btn, bg_col, panel_col, hi_col, text_col, dim_col, false)
	_theme.restyle_button(end_title_btn, bg_col, panel_col, hi_col, text_col, dim_col, true)
	for ab in modal_action_btns:
		_theme.restyle_button(ab, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)


func refresh_gameplay(vp: Vector2) -> void:
	if sim != null:
		sim.set_viewport_size(vp.x, vp.y)
	apply_layout(vp)
	var text_col: Color = _theme.role("ui_text")
	var dim_col: Color = _theme.role("ui_text_dim")
	var hi_col: Color = _theme.role("ui_highlight")
	var danger_col: Color = _theme.role("ui_danger")
	var panel_col: Color = _theme.role("ui_panel")
	panel_col.a = clampf(hud_opacity * 0.94, 0.45, 0.98)
	var bg_col: Color = _theme.role("ui_background")
	bg_col.a = clampf(hud_opacity, 0.55, 0.98)

	_theme.set_panel_bg(top_panel, panel_col, hi_col)
	_theme.set_panel_bg(hud_portrait_frame, bg_col, hi_col)
	_theme.set_panel_bg(atlas_panel, panel_col, hi_col)
	_theme.set_panel_bg(bottom_panel, panel_col, dim_col)
	if log_drag_lbl != null:
		log_drag_lbl.add_theme_color_override("font_color", dim_col)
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
	if touch_hud_active or _is_compact_vp:
		help_label.visible = false
	else:
		help_label.visible = true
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
	var max_slots := hotbar_btns.size()
	if touch_hud_active or _is_compact_vp:
		max_slots = clampi(maxi(1, hotbar_arr.size()), 1, 4)
	for i in hotbar_btns.size():
		var hb := hotbar_btns[i]
		hb.visible = i < max_slots
		if not hb.visible:
			continue
		if i < hotbar_arr.size():
			var raw_cap := str(hotbar_arr[i])
			if hide_keybinds:
				var lb_i := raw_cap.find("[")
				var rb_i := raw_cap.rfind("]")
				if lb_i >= 0 and rb_i > lb_i:
					raw_cap = raw_cap.substr(lb_i + 1, rb_i - lb_i - 1)
			hb.text = raw_cap
			hb.disabled = false
			_theme.restyle_button(hb, bg_col, panel_col, hi_col, text_col, dim_col, true, 11)
		else:
			hb.text = "--" if hide_keybinds else "[%d] --" % (i + 1)
			hb.disabled = true
			_theme.restyle_button(hb, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)

	if touch_hud_container != null:
		var npc_s := str(h.get("adjacent_npc_name", ""))
		var obj_s := str(h.get("adjacent_object_name", ""))
		var g_cnt := int(h.get("ground_item_count", 0))
		var stairs_s := str(h.get("stairs_label", ""))
		var can_cancel := bool(h.get("can_cancel", false))
		if touch_btn_talk != null:
			touch_btn_talk.visible = npc_s != ""
			touch_btn_talk.text = "Talk: %s" % npc_s.left(10)
		if touch_btn_npc_menu != null:
			touch_btn_npc_menu.visible = (npc_s != "" or obj_s != "")
			touch_btn_npc_menu.text = "NPC ☰" if npc_s != "" else ("Use: %s" % obj_s.left(9))
		if touch_btn_pickup != null:
			touch_btn_pickup.visible = g_cnt > 0
			touch_btn_pickup.text = "Get (%d)" % g_cnt
		if touch_btn_stairs != null:
			touch_btn_stairs.visible = stairs_s != ""
			touch_btn_stairs.text = stairs_s
		if touch_btn_center != null:
			touch_btn_center.visible = touch_hud_active and _camera_panned
		if touch_btn_cancel != null:
			touch_btn_cancel.visible = can_cancel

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
		var start_tip := (
			"Your journey begins — use the D-Pad, tap Talk/Get, or long-press any tile."
			if touch_hud_active
			else "Your journey begins — move, talk to villagers, or right-click any tile."
		)
		bb_lines.append("[color=#7f93a6]%s[/color]" % start_tip)
	log_rich.text = "\n".join(bb_lines)

	_refresh_menu(bg_col, panel_col, text_col, dim_col)
	_refresh_inventory(vp, bg_col, hi_col)
	_refresh_profile(bg_col, panel_col, text_col, hi_col, dim_col)
	_refresh_end_screen(bg_col, text_col, dim_col)
	display_modal_dict(_parse_json_dict(sim.modal_panel_json()))
	_refresh_tutorial_banner(bg_col, panel_col, hi_col, text_col, dim_col)

	_last_pending_tap = {
		"active": bool(h.get("has_pending_tap", false)),
		"x": int(h.get("pending_tap_x", 0)),
		"y": int(h.get("pending_tap_y", 0)),
	}
	var heavy_overlay: bool = modal_panel.visible or profile_panel.visible or end_panel.visible or (world_atlas_panel != null and world_atlas_panel.visible) or (compendium_panel != null and compendium_panel.visible)
	top_panel.modulate.a = 0.25 if heavy_overlay else 1.0
	atlas_panel.visible = show_minimap_pref
	atlas_panel.modulate.a = 0.25 if heavy_overlay else 1.0
	if touch_hud_container != null:
		touch_hud_container.visible = touch_hud_active and not heavy_overlay
	if log_height_mode == 3:
		bottom_panel.visible = false
	elif touch_hud_active and _is_compact_vp:
		bottom_panel.visible = (compact_log_expanded or not heavy_overlay) and not heavy_overlay
	else:
		bottom_panel.visible = true
	if tutorial_banner_panel != null and tutorial_banner_panel.visible:
		tutorial_banner_panel.modulate.a = 0.18 if heavy_overlay else 1.0


func _refresh_menu(bg_col: Color, panel_col: Color, text_col: Color, dim_col: Color) -> void:
	var m: Dictionary = _parse_json_dict(sim.menu_json())
	if not bool(m.get("active", false)):
		menu_panel.visible = false
		if menu_drag_bar != null:
			menu_drag_bar.visible = false
		return
	var rows: Array = m.get("rows", [])
	_active_menu_win_kind = str(m.get("kind", "menu"))
	var menu_title := str(m.get("title", "Window"))
	var bar_h := 30.0 if touch_hud_active else 25.0
	menu_panel.visible = true
	menu_panel.position = Vector2(float(m.x), float(m.y))
	menu_panel.custom_minimum_size = Vector2(float(m.width), 0)
	var hi_col_menu: Color = _theme.role("ui_highlight")
	_theme.set_panel_bg(menu_panel, bg_col, hi_col_menu)
	if menu_drag_bar != null:
		menu_drag_bar.visible = true
		menu_drag_bar.position = Vector2(float(m.x), maxf(2.0, float(m.y) - bar_h))
		menu_drag_bar.custom_minimum_size = Vector2(float(m.width), bar_h)
		menu_drag_bar.size = Vector2(float(m.width), bar_h)
		_theme.set_panel_bg(menu_drag_bar, panel_col, hi_col_menu)
		menu_drag_lbl.text = "⠿ %s" % menu_title
		menu_drag_lbl.add_theme_color_override("font_color", hi_col_menu)
		_theme.restyle_button(menu_drag_close_btn, bg_col, panel_col, hi_col_menu, text_col, dim_col, false, 11)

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
		if inv_drag_bar != null:
			inv_drag_bar.visible = false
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
	if inv_drag_bar != null:
		var ibar_h := 30.0 if touch_hud_active else 25.0
		inv_drag_bar.visible = true
		inv_drag_bar.position = Vector2(float(inv.x), maxf(2.0, float(inv.y) - ibar_h))
		inv_drag_bar.custom_minimum_size = Vector2(w, ibar_h)
		inv_drag_bar.size = Vector2(w, ibar_h)
		_theme.set_panel_bg(inv_drag_bar, _theme.role("ui_panel"), hi_col)
		inv_drag_lbl.add_theme_color_override("font_color", hi_col)
		_theme.restyle_button(inv_drag_close_btn, bg_col, _theme.role("ui_panel"), hi_col, _theme.role("ui_text"), _theme.role("ui_text_dim"), false, 11)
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
		lbl.add_theme_color_override("font_color", _theme.slot_color(int(r.get("slot", int(_theme.roles.get("ui_text", 31))))))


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
	profile_title.text = "⠿ %s" % title_s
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
	modal_title.text = "⠿ %s" % title_s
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
		lbl.add_theme_color_override("font_color", _theme.slot_color(int(l.get("slot", int(_theme.roles.get("ui_text", 31))))))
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
	_bind_panel_drag(hdr, world_atlas_panel, "world_atlas")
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
	world_atlas_title.text = "⠿ %s" % title_s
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
	var found_visible_btn := false
	for item in toolbar_buttons:
		var b: Button = item.btn
		if str(item.get("action", "")) == _pulsed_hud_action:
			b.modulate = pulse_col
			if drawer_expanded and _show_toolbar_pref:
				found_visible_btn = true
		else:
			b.modulate = Color.WHITE
	for qd in pinned_quick_btns:
		var qb := qd.btn as Button
		if qb.visible and str(qd.get("action", "")) == _pulsed_hud_action:
			qb.modulate = pulse_col
			found_visible_btn = true
		else:
			qb.modulate = Color.WHITE
	if drawer_toggle_btn != null:
		var pulse_drawer := (not found_visible_btn) and (_pulsed_hud_action != "hotbar_1") and (not drawer_expanded) and _show_toolbar_pref
		drawer_toggle_btn.modulate = pulse_col if pulse_drawer else Color.WHITE
	if hotbar_btns.size() > 0:
		hotbar_btns[0].modulate = pulse_col if _pulsed_hud_action == "hotbar_1" else Color.WHITE


func get_tutorial_target() -> Dictionary:
	return _last_tut_target


func get_pending_tap() -> Dictionary:
	return _last_pending_tap


func _build_tutorial_banner(theme) -> void:
	tutorial_banner_panel = theme.make_panel(8, true)
	tutorial_banner_panel.visible = false
	tutorial_banner_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	tutorial_banner_panel.offset_left = 420
	tutorial_banner_panel.anchor_right = 1.0
	tutorial_banner_panel.offset_right = -236
	tutorial_banner_panel.offset_top = 12
	add_child(tutorial_banner_panel)

	var vbox := VBoxContainer.new()
	vbox.mouse_filter = Control.MOUSE_FILTER_IGNORE
	vbox.add_theme_constant_override("separation", 4)
	tutorial_banner_panel.add_child(vbox)

	tut_drag_hdr = HBoxContainer.new()
	tut_drag_hdr.add_theme_constant_override("separation", 6)
	_bind_panel_drag(tut_drag_hdr, tutorial_banner_panel, "tutorial", false)
	vbox.add_child(tut_drag_hdr)
	tut_hdr_lbl = theme.make_label(13)
	tut_hdr_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tut_hdr_lbl.mouse_filter = Control.MOUSE_FILTER_PASS
	tut_drag_hdr.add_child(tut_hdr_lbl)
	tut_collapse_btn = theme.make_button("▾", 11, false)
	tut_collapse_btn.custom_minimum_size = Vector2(26, 22)
	tut_collapse_btn.focus_mode = Control.FOCUS_NONE
	tut_collapse_btn.pressed.connect(func() -> void:
		tut_banner_minimized = not tut_banner_minimized
		_sync_tutorial_minimized_state()
	)
	tut_drag_hdr.add_child(tut_collapse_btn)

	tut_obj_lbl = theme.make_label(14)
	tut_obj_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	tut_obj_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	vbox.add_child(tut_obj_lbl)
	tut_tip_lbl = theme.make_label(12)
	tut_tip_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	tut_tip_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	vbox.add_child(tut_tip_lbl)

	tut_brow = HBoxContainer.new()
	tut_brow.mouse_filter = Control.MOUSE_FILTER_IGNORE
	tut_brow.add_theme_constant_override("separation", 6)
	vbox.add_child(tut_brow)
	tut_safe_btn = theme.make_button("Safe Practice: ON", 11, false)
	tut_safe_btn.focus_mode = Control.FOCUS_NONE
	tut_safe_btn.pressed.connect(func() -> void:
		if sim != null:
			var cur := _parse_json_dict(sim.tutorial_ui_json())
			sim.set_tutorial_safe_practice(not bool(cur.get("safe_practice", true)))
	)
	tut_brow.add_child(tut_safe_btn)

	tut_comp_btn = theme.make_button("Compendium (?)", 11, false)
	tut_comp_btn.focus_mode = Control.FOCUS_NONE
	tut_comp_btn.pressed.connect(func() -> void:
		var ch := 0
		if sim != null:
			ch = int(_parse_json_dict(sim.tutorial_ui_json()).get("chapter", 0))
		open_compendium(ch, "")
	)
	tut_brow.add_child(tut_comp_btn)

	tut_continue_btn = theme.make_button("Continue in Full World", 11, true)
	tut_continue_btn.focus_mode = Control.FOCUS_NONE
	tut_continue_btn.visible = false
	tut_continue_btn.pressed.connect(func() -> void:
		if sim != null:
			sim.continue_tutorial_in_sandbox()
	)
	tut_brow.add_child(tut_continue_btn)

	tut_academy_btn = theme.make_button("Academy", 11, false)
	tut_academy_btn.focus_mode = Control.FOCUS_NONE
	tut_academy_btn.pressed.connect(func() -> void:
		var ch := 1
		if sim != null:
			ch = int(_parse_json_dict(sim.tutorial_ui_json()).get("chapter", 1))
		if _callbacks.has("open_tutorials"):
			_callbacks.open_tutorials.call(ch)
	)
	tut_brow.add_child(tut_academy_btn)


func _sync_tutorial_minimized_state() -> void:
	if tut_collapse_btn != null:
		tut_collapse_btn.text = "▸" if tut_banner_minimized else "▾"
	if tut_obj_lbl != null:
		tut_obj_lbl.visible = not tut_banner_minimized
	if tut_tip_lbl != null:
		tut_tip_lbl.visible = not tut_banner_minimized
	if tut_brow != null:
		tut_brow.visible = not tut_banner_minimized
	if tutorial_banner_panel != null:
		tutorial_banner_panel.reset_size()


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
			for qd in pinned_quick_btns:
				(qd.btn as Button).modulate = Color.WHITE
			if drawer_toggle_btn != null:
				drawer_toggle_btn.modulate = Color.WHITE
			if hotbar_btns.size() > 0:
				hotbar_btns[0].modulate = Color.WHITE
		return

	var ch := int(t.get("chapter", 1))
	var completed := bool(t.get("completed", false))
	if completed and _callbacks.has("mark_tutorial_completed"):
		_callbacks.mark_tutorial_completed.call(ch)

	_theme.set_panel_bg(tutorial_banner_panel, panel_col, hi_col)
	tut_hdr_lbl.text = "⠿ %s · %s" % [str(t.get("chapter_title", "Tutorial")), str(t.get("step_title", ""))]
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
	if tut_collapse_btn != null:
		_theme.restyle_button(tut_collapse_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)
	_sync_tutorial_minimized_state()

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
		for qd in pinned_quick_btns:
			(qd.btn as Button).modulate = Color.WHITE
		if drawer_toggle_btn != null:
			drawer_toggle_btn.modulate = Color.WHITE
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
	_bind_panel_drag(hdr, compendium_panel, "compendium")
	vbox.add_child(hdr)
	compendium_title_lbl = theme.make_label(20)
	compendium_title_lbl.text = "⠿ Dao Compendium & Controls Encyclopedia (? / F1)"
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


func _build_save_manager_modal(theme) -> void:
	save_mgr_panel = theme.make_panel(14, true)
	save_mgr_panel.visible = false
	save_mgr_panel.anchor_left = 0.11
	save_mgr_panel.anchor_right = 0.89
	save_mgr_panel.anchor_top = 0.07
	save_mgr_panel.anchor_bottom = 0.92
	add_child(save_mgr_panel)

	var vbox := VBoxContainer.new()
	vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	vbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	vbox.add_theme_constant_override("separation", 8)
	save_mgr_panel.add_child(vbox)

	var hdr := HBoxContainer.new()
	hdr.add_theme_constant_override("separation", 8)
	_bind_panel_drag(hdr, save_mgr_panel, "save_mgr")
	vbox.add_child(hdr)
	save_mgr_title_lbl = theme.make_label(20)
	save_mgr_title_lbl.text = "⠿ Save Manager — Cross-Version Saves & Protected Copies"
	save_mgr_title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hdr.add_child(save_mgr_title_lbl)

	save_mgr_close_btn = theme.make_button("Close (Esc)", 13, false)
	save_mgr_close_btn.focus_mode = Control.FOCUS_NONE
	save_mgr_close_btn.pressed.connect(close_save_manager)
	hdr.add_child(save_mgr_close_btn)

	save_mgr_label_row = HBoxContainer.new()
	save_mgr_label_row.add_theme_constant_override("separation", 6)
	vbox.add_child(save_mgr_label_row)
	save_mgr_label_edit = LineEdit.new()
	save_mgr_label_edit.placeholder_text = "Optional slot label (e.g. Before Foundation Tribulation)"
	save_mgr_label_edit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	save_mgr_label_row.add_child(save_mgr_label_edit)

	var actions_flow := HFlowContainer.new()
	actions_flow.add_theme_constant_override("h_separation", 8)
	actions_flow.add_theme_constant_override("v_separation", 6)
	vbox.add_child(actions_flow)

	save_mgr_quicksave_btn = theme.make_button("Quicksave (F2)", 13, false)
	save_mgr_quicksave_btn.focus_mode = Control.FOCUS_NONE
	save_mgr_quicksave_btn.pressed.connect(func() -> void:
		if sim == null:
			return
		var res: Dictionary = sim.save_to_slot(save_mgr_mods_dir, "quicksave", "Quicksave", false, true)
		save_mgr_status_lbl.text = str(res.get("message", "Quicksave complete."))
		_refresh_save_manager()
	)
	actions_flow.add_child(save_mgr_quicksave_btn)

	save_mgr_new_locked_btn = theme.make_button("+ Save Protected Copy [LOCKED]", 13, true)
	save_mgr_new_locked_btn.focus_mode = Control.FOCUS_NONE
	save_mgr_new_locked_btn.pressed.connect(func() -> void:
		if sim == null:
			return
		var lbl := save_mgr_label_edit.text.strip_edges() if save_mgr_label_edit != null else ""
		var res: Dictionary = sim.save_to_slot(save_mgr_mods_dir, "new_copy", lbl, true, false)
		save_mgr_status_lbl.text = str(res.get("message", "Protected copy saved."))
		if bool(res.get("ok", false)) and save_mgr_label_edit != null:
			save_mgr_label_edit.text = ""
		_refresh_save_manager()
	)
	actions_flow.add_child(save_mgr_new_locked_btn)

	save_mgr_new_slot_btn = theme.make_button("+ Save Unlocked Slot", 13, false)
	save_mgr_new_slot_btn.focus_mode = Control.FOCUS_NONE
	save_mgr_new_slot_btn.pressed.connect(func() -> void:
		if sim == null:
			return
		var lbl := save_mgr_label_edit.text.strip_edges() if save_mgr_label_edit != null else ""
		var res: Dictionary = sim.save_to_slot(save_mgr_mods_dir, "new_copy", lbl, false, false)
		save_mgr_status_lbl.text = str(res.get("message", "Save slot written."))
		if bool(res.get("ok", false)) and save_mgr_label_edit != null:
			save_mgr_label_edit.text = ""
		_refresh_save_manager()
	)
	actions_flow.add_child(save_mgr_new_slot_btn)

	save_mgr_import_btn = theme.make_button("Import Save from Clipboard", 13, false)
	save_mgr_import_btn.focus_mode = Control.FOCUS_NONE
	save_mgr_import_btn.pressed.connect(func() -> void:
		if _callbacks.has("import_save_clip"):
			save_mgr_status_lbl.text = str(_callbacks.import_save_clip.call())
		_refresh_save_manager()
	)
	actions_flow.add_child(save_mgr_import_btn)

	save_mgr_status_lbl = theme.make_label(12)
	save_mgr_status_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	save_mgr_status_lbl.text = "Protected [LOCKED] copies are never overwritten by Quicksave (F2) or Region-Travel Autosave."
	vbox.add_child(save_mgr_status_lbl)

	var scroll := ScrollContainer.new()
	scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	vbox.add_child(scroll)

	save_mgr_list_vbox = VBoxContainer.new()
	save_mgr_list_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	save_mgr_list_vbox.add_theme_constant_override("separation", 8)
	scroll.add_child(save_mgr_list_vbox)

	save_mgr_dir_lbl = theme.make_label(11)
	save_mgr_dir_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	vbox.add_child(save_mgr_dir_lbl)


func open_save_manager(p_mods_dir: String, is_playing: bool) -> void:
	if save_mgr_panel == null:
		return
	save_mgr_mods_dir = p_mods_dir
	save_mgr_is_playing = is_playing
	save_mgr_panel.visible = true
	save_mgr_panel.move_to_front()
	apply_layout(get_viewport_rect().size)
	_refresh_save_manager()


func close_save_manager() -> void:
	if save_mgr_label_edit != null:
		save_mgr_label_edit.release_focus()
	if save_mgr_panel != null:
		save_mgr_panel.visible = false
	if _callbacks.has("refresh_title_if_idle"):
		_callbacks.refresh_title_if_idle.call()


func _refresh_save_manager() -> void:
	if sim == null or save_mgr_panel == null:
		return
	var hi_col: Color = _theme.role("ui_highlight")
	var text_col: Color = _theme.role("ui_text")
	var dim_col: Color = _theme.role("ui_text_dim")
	var danger_col: Color = _theme.role("ui_danger")
	var bg_col: Color = _theme.role("ui_background")
	bg_col.a = 0.97
	var panel_col: Color = _theme.role("ui_panel")
	_theme.set_panel_bg(save_mgr_panel, bg_col, hi_col)
	save_mgr_title_lbl.add_theme_color_override("font_color", hi_col)
	save_mgr_status_lbl.add_theme_color_override("font_color", hi_col)
	save_mgr_dir_lbl.add_theme_color_override("font_color", dim_col)
	save_mgr_close_btn.text = _theme.strip_keybind("Close (Esc)")
	_theme.restyle_button(save_mgr_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 13)

	var can_save_live := save_mgr_is_playing
	save_mgr_label_row.visible = can_save_live
	save_mgr_quicksave_btn.visible = can_save_live
	save_mgr_new_locked_btn.visible = can_save_live
	save_mgr_new_slot_btn.visible = can_save_live
	_theme.restyle_button(save_mgr_quicksave_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 13)
	_theme.restyle_button(save_mgr_new_locked_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 13)
	_theme.restyle_button(save_mgr_new_slot_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 13)
	_theme.restyle_button(save_mgr_import_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 13)

	var sdir := sim.saves_directory_path(save_mgr_mods_dir) if sim.has_method("saves_directory_path") else "user://saves"
	save_mgr_dir_lbl.text = "Cross-Version Save Folder: %s  (older saves auto-migrate across updates; Android APKs upgrade in-place)" % sdir

	for ch in save_mgr_list_vbox.get_children():
		save_mgr_list_vbox.remove_child(ch)
		ch.queue_free()

	var slots: Array = sim.list_saves(save_mgr_mods_dir) if sim.has_method("list_saves") else []
	if slots.is_empty():
		var empty_lbl: Label = _theme.make_label(14)
		empty_lbl.text = "No saves found yet. Start a New Journey or click 'Import Save from Clipboard'."
		empty_lbl.add_theme_color_override("font_color", dim_col)
		empty_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		save_mgr_list_vbox.add_child(empty_lbl)
		return

	for sdict in slots:
		var slot_id := str(sdict.get("slot_id", ""))
		var kind := str(sdict.get("kind", "copy"))
		var is_locked := bool(sdict.get("locked", false))
		var is_legacy := bool(sdict.get("is_legacy", false))
		var ver_str := str(sdict.get("game_version", "v0.5.11"))
		var kind_badge := "[QUICKSAVE]" if kind == "quicksave" else ("[AUTOSAVE · TRAVEL]" if kind == "autosave" else ("[LOCKED COPY]" if is_locked else "[SAVED SLOT]"))
		var ver_badge := "[%s · Legacy Migrated]" % ver_str if is_legacy else "[%s]" % ver_str

		var card: PanelContainer = _theme.make_panel(10, is_locked)
		card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		_theme.set_panel_bg(card, panel_col, hi_col if is_locked else dim_col)
		save_mgr_list_vbox.add_child(card)

		var cv := VBoxContainer.new()
		cv.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		cv.add_theme_constant_override("separation", 4)
		card.add_child(cv)

		var top_line := HBoxContainer.new()
		top_line.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		top_line.add_theme_constant_override("separation", 8)
		cv.add_child(top_line)
		var name_lbl: Label = _theme.make_label(15)
		name_lbl.text = str(sdict.get("label", slot_id))
		name_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
		name_lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		name_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		name_lbl.add_theme_color_override("font_color", hi_col if is_locked else text_col)
		top_line.add_child(name_lbl)

		var badges_lbl: Label = _theme.make_label(12)
		badges_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
		badges_lbl.text = "%s  %s" % [kind_badge, ver_badge]
		badges_lbl.add_theme_color_override("font_color", hi_col if (is_locked or is_legacy) else dim_col)
		top_line.add_child(badges_lbl)

		var detail_lbl: Label = _theme.make_label(13)
		detail_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		detail_lbl.text = "%s   |   Seed %s   |   %s" % [
			str(sdict.get("summary_line", "")),
			str(sdict.get("seed", 1)),
			str(sdict.get("formatted_time", "")),
		]
		detail_lbl.add_theme_color_override("font_color", dim_col)
		cv.add_child(detail_lbl)

		var brow := HFlowContainer.new()
		brow.add_theme_constant_override("h_separation", 6)
		brow.add_theme_constant_override("v_separation", 4)
		cv.add_child(brow)

		var sid := slot_id
		var load_btn: Button = _theme.make_button("Load Save", 12, true)
		load_btn.focus_mode = Control.FOCUS_NONE
		load_btn.pressed.connect(func() -> void:
			if _callbacks.has("load_save_slot"):
				var lres: Dictionary = _callbacks.load_save_slot.call(sid)
				if not bool(lres.get("ok", false)):
					save_mgr_status_lbl.text = str(lres.get("message", "Load failed."))
		)
		_theme.restyle_button(load_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 12)
		brow.add_child(load_btn)

		if save_mgr_is_playing and kind != "autosave" and not is_locked:
			var cur_lbl := str(sdict.get("label", sid))
			var ov_btn: Button = _theme.make_button("Overwrite Here", 12, false)
			ov_btn.focus_mode = Control.FOCUS_NONE
			ov_btn.pressed.connect(func() -> void:
				var res: Dictionary = sim.save_to_slot(save_mgr_mods_dir, sid, cur_lbl, false, false)
				save_mgr_status_lbl.text = str(res.get("message", "Saved."))
				_refresh_save_manager()
			)
			_theme.restyle_button(ov_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
			brow.add_child(ov_btn)

		var cp_btn: Button = _theme.make_button("Copy & Lock", 12, false)
		cp_btn.focus_mode = Control.FOCUS_NONE
		cp_btn.pressed.connect(func() -> void:
			var note := save_mgr_label_edit.text.strip_edges() if (save_mgr_label_edit != null and save_mgr_is_playing) else ""
			var res: Dictionary = sim.duplicate_save_slot(save_mgr_mods_dir, sid, note, true)
			save_mgr_status_lbl.text = str(res.get("message", "Protected copy created."))
			_refresh_save_manager()
		)
		_theme.restyle_button(cp_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
		brow.add_child(cp_btn)

		if kind == "copy":
			var lock_btn: Button = _theme.make_button("Unlock" if is_locked else "Lock Copy", 12, false)
			lock_btn.focus_mode = Control.FOCUS_NONE
			lock_btn.pressed.connect(func() -> void:
				var res: Dictionary = sim.set_save_slot_locked(save_mgr_mods_dir, sid, not is_locked)
				save_mgr_status_lbl.text = str(res.get("message", "Updated lock."))
				_refresh_save_manager()
			)
			_theme.restyle_button(lock_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
			brow.add_child(lock_btn)

		var exp_btn: Button = _theme.make_button("Copy JSON", 12, false)
		exp_btn.focus_mode = Control.FOCUS_NONE
		exp_btn.pressed.connect(func() -> void:
			var js := sim.export_save_slot_json(save_mgr_mods_dir, sid)
			if js != "":
				DisplayServer.clipboard_set(js)
				save_mgr_status_lbl.text = "Copied JSON for '%s' to clipboard." % sid
			else:
				save_mgr_status_lbl.text = "Could not export save JSON."
		)
		_theme.restyle_button(exp_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
		brow.add_child(exp_btn)

		var del_btn: Button = _theme.make_button("Locked (Safe)" if is_locked else "Delete", 12, false)
		del_btn.focus_mode = Control.FOCUS_NONE
		del_btn.disabled = is_locked
		if is_locked:
			del_btn.tooltip_text = "Unlock this protected copy first to allow deleting."
		del_btn.pressed.connect(func() -> void:
			var res: Dictionary = sim.delete_save_slot(save_mgr_mods_dir, sid)
			save_mgr_status_lbl.text = str(res.get("message", "Deleted."))
			_refresh_save_manager()
		)
		_theme.restyle_button(del_btn, bg_col, panel_col, hi_col, text_col if not is_locked else danger_col, dim_col, false, 12)
		brow.add_child(del_btn)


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
	compendium_close_btn.text = _theme.strip_keybind("Close (Esc)")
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
			var ccol: Color = _theme.slot_color(int(cl.get("slot", int(_theme.roles.get("ui_text", 31)))))
			var chex: String = "#" + ccol.to_html(false)
			blocks.append("[color=%s]%s[/color]" % [chex, ct])
	if blocks.is_empty():
		blocks.append("[color=%s]No entries match '%s'. Clear the filter or switch chapter tabs.[/color]" % [dim_hex, compendium_search.text.replace("[", "[lb]")])
	compendium_rich.text = "\n".join(blocks)
	compendium_rich.add_theme_font_size_override("normal_font_size", _theme.scaled_font(14))
	compendium_rich.scroll_to_line(0)


func is_dragging_window() -> bool:
	return _active_drag_count > 0


func _make_drag_bar(theme, title_text: String, on_close: Callable) -> PanelContainer:
	var bar: PanelContainer = theme.make_panel(2, true)
	bar.visible = false
	bar.mouse_filter = Control.MOUSE_FILTER_STOP
	bar.mouse_default_cursor_shape = Control.CURSOR_MOVE
	var hb := HBoxContainer.new()
	hb.mouse_filter = Control.MOUSE_FILTER_IGNORE
	hb.add_theme_constant_override("separation", 6)
	bar.add_child(hb)
	var lbl: Label = theme.make_label(11)
	lbl.text = title_text
	lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	hb.add_child(lbl)
	var xbtn: Button = theme.make_button("✕", 11, false)
	xbtn.custom_minimum_size = Vector2(24, 18)
	xbtn.focus_mode = Control.FOCUS_NONE
	xbtn.pressed.connect(on_close)
	hb.add_child(xbtn)
	bar.set_meta("drag_lbl", lbl)
	bar.set_meta("close_btn", xbtn)
	return bar


func _on_floating_rust_panel_input(ev: InputEvent) -> void:
	if sim == null:
		return
	var vp := get_viewport_rect().size
	if ev is InputEventScreenTouch:
		if not ev.pressed and ev.index == 0:
			sim.mouse_click(true, ev.position.x, ev.position.y, 0, 0, vp.x, vp.y)
		get_viewport().set_input_as_handled()
		return
	if int(ev.device) == InputEvent.DEVICE_ID_EMULATION:
		return
	var gp := get_viewport().get_mouse_position()
	if ev is InputEventMouseMotion:
		sim.mouse_move(gp.x, gp.y, 0, 0)
		get_viewport().set_input_as_handled()
	elif ev is InputEventMouseButton and ev.pressed:
		if ev.button_index == MOUSE_BUTTON_WHEEL_UP:
			sim.mouse_wheel(1.0, gp.x, gp.y)
			get_viewport().set_input_as_handled()
		elif ev.button_index == MOUSE_BUTTON_WHEEL_DOWN:
			sim.mouse_wheel(-1.0, gp.x, gp.y)
			get_viewport().set_input_as_handled()
		elif ev.button_index == MOUSE_BUTTON_LEFT or ev.button_index == MOUSE_BUTTON_RIGHT:
			sim.mouse_click(ev.button_index == MOUSE_BUTTON_LEFT, gp.x, gp.y, 0, 0, vp.x, vp.y)
			get_viewport().set_input_as_handled()


func _notify_drag_saved() -> void:
	if _callbacks.has("save_window_offsets"):
		_callbacks.save_window_offsets.call(get_all_window_offsets())


func _bind_rust_window_drag(handle: Control, panel: PanelContainer, win_kind: String) -> void:
	var st := {"dragging": false}
	handle.mouse_default_cursor_shape = Control.CURSOR_MOVE
	handle.gui_input.connect(func(ev: InputEvent) -> void:
		var is_press := false
		var is_release := false
		var delta := Vector2.ZERO
		if ev is InputEventMouseButton and ev.button_index == MOUSE_BUTTON_LEFT and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
			is_press = ev.pressed
			is_release = not ev.pressed
		elif ev is InputEventScreenTouch and ev.index == 0:
			is_press = ev.pressed
			is_release = not ev.pressed
		elif ev is InputEventMouseMotion and bool(st.dragging) and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
			delta = (ev as InputEventMouseMotion).relative
		elif ev is InputEventScreenDrag and bool(st.dragging) and ev.index == 0:
			delta = (ev as InputEventScreenDrag).relative
		else:
			return

		if is_press:
			if not bool(st.dragging):
				_active_drag_count += 1
			st.dragging = true
			panel.move_to_front()
			handle.move_to_front()
			get_viewport().set_input_as_handled()
		elif is_release:
			if bool(st.dragging):
				_active_drag_count = maxi(0, _active_drag_count - 1)
			st.dragging = false
			_notify_drag_saved()
			get_viewport().set_input_as_handled()
		elif delta != Vector2.ZERO:
			var vp := get_viewport_rect().size
			var bar_h := handle.size.y if handle.size.y > 0.0 else 26.0
			var next_pos: Vector2 = panel.position + delta
			next_pos.x = clampf(next_pos.x, 4.0, maxf(4.0, vp.x - panel.size.x - 4.0))
			next_pos.y = clampf(next_pos.y, bar_h + 2.0, maxf(bar_h + 2.0, vp.y - panel.size.y - 4.0))
			panel.position = next_pos
			handle.position = Vector2(next_pos.x, maxf(2.0, next_pos.y - bar_h))
			var target_kind := _active_menu_win_kind if win_kind == "menu_dynamic" else win_kind
			if sim != null:
				sim.set_window_position(target_kind, next_pos.x, next_pos.y, vp.x, vp.y)
			if _callbacks.has("save_rust_window_pos"):
				_callbacks.save_rust_window_pos.call(target_kind, next_pos.x, next_pos.y)
			get_viewport().set_input_as_handled()
	)


func _reset_anchor_offsets(panel: Control) -> void:
	panel.offset_left = 0.0
	panel.offset_right = 0.0
	panel.offset_top = 0.0
	panel.offset_bottom = 0.0


func _apply_panel_drag_offset(panel: Control, key: String, vp: Vector2, adjust_bottom: bool) -> void:
	if panel == null:
		return
	var off: Vector2 = _panel_offsets.get(key, Vector2.ZERO)
	if off == Vector2.ZERO:
		return
	var w := maxf(160.0, (panel.anchor_right - panel.anchor_left) * vp.x + panel.offset_right - panel.offset_left)
	var h := maxf(64.0, (panel.anchor_bottom - panel.anchor_top) * vp.y + panel.offset_bottom - panel.offset_top) if adjust_bottom else maxf(48.0, panel.size.y)
	var base_l := panel.anchor_left * vp.x + panel.offset_left
	var base_t := panel.anchor_top * vp.y + panel.offset_top
	var clamped_x := clampf(base_l + off.x, 4.0, maxf(4.0, vp.x - w - 4.0)) - base_l
	var clamped_y := clampf(base_t + off.y, 4.0, maxf(4.0, vp.y - h - 4.0)) - base_t
	_panel_offsets[key] = Vector2(clamped_x, clamped_y)
	panel.offset_left += clamped_x
	panel.offset_right += clamped_x
	panel.offset_top += clamped_y
	if adjust_bottom:
		panel.offset_bottom += clamped_y


func _bind_panel_drag(handle: Control, target_panel: Control, key: String, _adjust_bottom := true) -> void:
	var st := {"dragging": false}
	handle.mouse_filter = Control.MOUSE_FILTER_STOP
	handle.mouse_default_cursor_shape = Control.CURSOR_MOVE
	handle.gui_input.connect(func(ev: InputEvent) -> void:
		var is_press := false
		var is_release := false
		var delta := Vector2.ZERO
		if ev is InputEventMouseButton and ev.button_index == MOUSE_BUTTON_LEFT and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
			is_press = ev.pressed
			is_release = not ev.pressed
		elif ev is InputEventScreenTouch and ev.index == 0:
			is_press = ev.pressed
			is_release = not ev.pressed
		elif ev is InputEventMouseMotion and bool(st.dragging) and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
			delta = (ev as InputEventMouseMotion).relative
		elif ev is InputEventScreenDrag and bool(st.dragging) and ev.index == 0:
			delta = (ev as InputEventScreenDrag).relative
		else:
			return

		if is_press:
			if not bool(st.dragging):
				_active_drag_count += 1
			st.dragging = true
			if target_panel != null:
				target_panel.move_to_front()
			get_viewport().set_input_as_handled()
		elif is_release:
			if bool(st.dragging):
				_active_drag_count = maxi(0, _active_drag_count - 1)
			st.dragging = false
			_notify_drag_saved()
			get_viewport().set_input_as_handled()
		elif delta != Vector2.ZERO:
			var prev: Vector2 = _panel_offsets.get(key, Vector2.ZERO)
			_panel_offsets[key] = prev + delta
			apply_layout(get_viewport_rect().size)
			get_viewport().set_input_as_handled()
	)
