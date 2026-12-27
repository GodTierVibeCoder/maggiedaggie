extends Control
## Sleek Floating Jade-Lacquer Gameplay HUD, pooled context menu, inventory, 6-tab Elin Status Window, end screen & modals.

const SaveManagerUi = preload("res://save_manager_ui.gd")
const AtlasCompendiumUi = preload("res://atlas_compendium_ui.gd")
const TutorialHudUi = preload("res://tutorial_hud_ui.gd")

var sim: XianluSim
var save_mgr_ctrl
var atlas_comp_ctrl
var tutorial_hud_ctrl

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
var hud_companions_row: HFlowContainer
var _last_phase3_hud_key := ""
var _cached_crime_hud_raw := ""
var hud_label: Label
var help_label: Label
var info_label: Label
var hover_label: Label
var fps_lbl: Label
var fps_counter_visible := false

var atlas_panel: PanelContainer
var atlas_rect: TextureRect
var _atlas_cache := []
var atlas_loc_lbl: Label
var atlas_day_lbl: Label
var atlas_find_btn: Button

var bottom_panel: PanelContainer
var log_drag_hdr: HBoxContainer
var log_drag_lbl: Label
var log_rich: RichTextLabel

var hotbar_panel: PanelContainer
var hvbox_ref: VBoxContainer
var stance_row: HBoxContainer
var stance_btns: Dictionary = {}
var stance_info_lbl: Label
var _last_stance_sig := ""
var hotbar_box: HBoxContainer
var hotbar_btns: Array[Button] = []
var pinned_quick_btns: Array[Dictionary] = []
var hotbar_scale_box: HBoxContainer
var hotbar_scale_minus_btn: Button
var hotbar_scale_pct_btn: Button
var hotbar_scale_plus_btn: Button
var drawer_toggle_btn: Button
var drawer_cat_row: HFlowContainer
var drawer_cat_btns: Array[Button] = []
var drawer_cat_idx := 0
var toolbar_scroll: ScrollContainer
var toolbar_box: HFlowContainer
var toolbar_buttons: Array[Dictionary] = []
var show_all_studios_pref := false
var _studio_unlocks := {"party": false, "sect": false, "jianghu": false, "world": false, "heaven": false}
var last_studio_unlocks := {}
var _manual_studio_unlocks := {}
var _studio_unlocks_seeded := false
var _fresh_studio_glow_ms := {}
const STUDIO_UNSEAL_LABELS := {
	"party": "Party & Bonds (F4)",
	"sect": "Sect Management (F6)",
	"jianghu": "Jianghu & Scrolls (Shift+L)",
	"world": "World & Empire (Shift+I)",
	"heaven": "Heaven & Diyu (U)",
}

var touch_hud_container: HBoxContainer
var touch_dpad_panel: PanelContainer
var touch_dpad_btns: Array[Button] = []
var touch_actions_panel: PanelContainer
var touch_actions_grid: GridContainer
var touch_btn_proceed: Button
var touch_btn_talk: Button
var touch_btn_npc_menu: Button
var touch_btn_pickup: Button
var touch_btn_stairs: Button
var touch_btn_here: Button
var touch_btn_look: Button
var touch_btn_find: Button
var touch_btn_center: Button
var touch_btn_cancel: Button
var touch_btn_log: Button

var touch_hud_active := false
var touch_tap_mode := 1
var _look_mode_active := false
var _targeting_mode_active := false
var hide_keybinds := false
var _show_toolbar_pref := true
var _drawer_collapsed_pref := false
var drawer_expanded := true
var compact_log_expanded := false
var _is_compact_vp := false
var _camera_panned := false
var touch_dpad_scale := 1.0
var context_pill_scale := 1.0
var touch_dpad_opacity := 0.90
var touch_dpad_side := 0  # 0 = Bottom-Left, 1 = Bottom-Right
var hotbar_scale := 1.0
var hud_opacity := 0.90
var show_minimap_pref := true
var log_height_mode := 1  # 0 = Compact, 1 = Standard, 2 = Tall, 3 = Hidden
var log_width_preset := 1  # 0 = Compact, 1 = Wide, 2 = Extra-Wide
var item_qbar_row: HBoxContainer
var item_qbar_btns: Array[Button] = []
var toast_panel: PanelContainer
var toast_lbl: Label
var _toast_hide_at_ms := 0
var _active_menu_win_kind := "menu"

var menu_panel: PanelContainer
var menu_drag_bar: PanelContainer
var menu_drag_lbl: Label
var menu_drag_close_btn: Button
var menu_outer_vbox: VBoxContainer
var menu_scroll: ScrollContainer
var menu_box: VBoxContainer
var menu_rows: Array[Dictionary] = []
var menu_footer_lbl: Label
var _was_menu_visible := false
var _last_menu_signature := ""
var _last_menu_hovered_idx := -1
var _menu_guard_until_ms := 0

var inv_panel: PanelContainer
var inv_drag_bar: PanelContainer
var inv_drag_lbl: Label
var inv_drag_close_btn: Button
var inv_scroll: ScrollContainer
var inv_box: VBoxContainer
var inv_rows: Array[Button] = []
var _portrait_press_pos := Vector2.ZERO
var _portrait_has_press := false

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
var tutorial_banner_panel: PanelContainer
var sfx_node: Node = null
var smart_tip_panel: PanelContainer
var tut_banner_minimized: bool:
	get: return bool(tutorial_hud_ctrl.tut_banner_minimized) if tutorial_hud_ctrl != null else false
	set(v):
		if tutorial_hud_ctrl != null:
			tutorial_hud_ctrl.tut_banner_minimized = v
var tut_collapse_btn: Button:
	get: return tutorial_hud_ctrl.tut_collapse_btn if tutorial_hud_ctrl != null else null
var _panel_offsets := {}
var _active_drag_count := 0
var _last_pending_tap := {}

var compendium_panel: PanelContainer
var compendium_search: LineEdit
var save_mgr_panel: PanelContainer
var _last_menu_key := ""
var _last_inv_key := ""
var _last_modal_key := ""
var _last_portrait_sim_rev: int = -1
var _last_minimap_sim_rev: int = -1
var _layout_dirty: bool = true
var _last_layout_vp := Vector2.ZERO
var _last_profile_key := ""
var _last_end_key := ""
var _last_tut_key: String:
	get: return str(tutorial_hud_ctrl._last_tut_key) if tutorial_hud_ctrl != null else ""
	set(v):
		if tutorial_hud_ctrl != null:
			tutorial_hud_ctrl._last_tut_key = v
var _last_log_bbcode := ""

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
	top_panel.z_index = 0
	top_panel.offset_left = 12
	top_panel.offset_top = 12
	top_panel.offset_right = 408
	add_child(top_panel)

	fps_lbl = theme.make_label(10)
	fps_lbl.text = "60 FPS"
	fps_lbl.visible = false
	fps_lbl.anchor_left = 1.0
	fps_lbl.anchor_right = 1.0
	fps_lbl.offset_left = -128
	fps_lbl.offset_right = -12
	fps_lbl.offset_top = 4
	fps_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	fps_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8"))
	fps_lbl.add_theme_color_override("font_outline_color", Color(0, 0, 0, 0.85))
	fps_lbl.add_theme_constant_override("outline_size", 3)
	add_child(fps_lbl)

	var p_outer := VBoxContainer.new()
	p_outer.add_theme_constant_override("separation", 4)
	top_panel.add_child(p_outer)

	var p_row := HBoxContainer.new()
	p_row.add_theme_constant_override("separation", 10)
	p_outer.add_child(p_row)

	hud_portrait_frame = theme.make_panel(3, true)
	hud_portrait_frame.custom_minimum_size = Vector2(92, 92)
	hud_portrait_frame.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	hud_portrait_frame.mouse_filter = Control.MOUSE_FILTER_STOP
	hud_portrait_frame.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	hud_portrait_frame.tooltip_text = "Open Character Status & Profile (f)"
	hud_portrait_frame.gui_input.connect(_on_hud_portrait_input)
	p_row.add_child(hud_portrait_frame)
	hud_portrait_rect = TextureRect.new()
	hud_portrait_rect.mouse_filter = Control.MOUSE_FILTER_IGNORE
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
	hud_meta_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hud_meta_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	hud_meta_lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	p_stats.add_child(hud_meta_lbl)

	hud_companions_row = HFlowContainer.new()
	hud_companions_row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hud_companions_row.add_theme_constant_override("h_separation", 4)
	hud_companions_row.add_theme_constant_override("v_separation", 2)
	p_outer.add_child(hud_companions_row)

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
	atlas_panel.z_index = 0
	atlas_panel.clip_contents = true
	atlas_panel.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	atlas_panel.anchor_left = 1.0
	atlas_panel.anchor_right = 1.0
	atlas_panel.offset_left = -236
	atlas_panel.offset_top = 12
	atlas_panel.offset_right = -12
	add_child(atlas_panel)
	var avbox := VBoxContainer.new()
	avbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	avbox.add_theme_constant_override("separation", 4)
	atlas_panel.add_child(avbox)
	atlas_rect = TextureRect.new()
	atlas_rect.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	atlas_rect.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	atlas_rect.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	atlas_rect.custom_minimum_size = Vector2(198, 108)
	atlas_rect.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	atlas_rect.mouse_filter = Control.MOUSE_FILTER_STOP
	atlas_rect.gui_input.connect(func(ev: InputEvent) -> void:
		if ev is InputEventMouseButton and ev.pressed and ev.button_index == MOUSE_BUTTON_LEFT and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
			_callbacks.toolbar_action.call("world_atlas")
		elif ev is InputEventScreenTouch and not ev.pressed and ev.index == 0:
			_callbacks.toolbar_action.call("world_atlas")
	)
	avbox.add_child(atlas_rect)
	atlas_loc_lbl = theme.make_label(11)
	atlas_loc_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	atlas_loc_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	atlas_loc_lbl.mouse_filter = Control.MOUSE_FILTER_PASS
	avbox.add_child(atlas_loc_lbl)
	atlas_day_lbl = theme.make_label(11)
	atlas_day_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	atlas_day_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	atlas_day_lbl.mouse_filter = Control.MOUSE_FILTER_PASS
	avbox.add_child(atlas_day_lbl)
	atlas_find_btn = theme.make_button("Find (Bksp)", 11, false)
	atlas_find_btn.focus_mode = Control.FOCUS_NONE
	atlas_find_btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	atlas_find_btn.pressed.connect(func() -> void: _callbacks.toolbar_action.call("poi_finder"))
	avbox.add_child(atlas_find_btn)
	_bind_panel_drag(atlas_loc_lbl, atlas_panel, "hud_atlas", false)
	_bind_panel_drag(atlas_day_lbl, atlas_panel, "hud_atlas", false)

	# 3. Bottom-Left Translucent Chronicle Feed
	bottom_panel = theme.make_panel(10, false, "silk")
	bottom_panel.z_index = 0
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
	log_drag_lbl.text = theme.with_drag_grip("Chronicle")
	log_drag_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	log_drag_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	log_drag_lbl.mouse_filter = Control.MOUSE_FILTER_PASS
	log_drag_hdr.add_child(log_drag_lbl)
	var log_w_btn: Button = theme.make_button("↔", 10, false)
	log_w_btn.tooltip_text = "Cycle Chronicle width (Compact / Wide / Extra-Wide)"
	log_w_btn.pressed.connect(func() -> void:
		log_width_preset = (log_width_preset + 1) % 3
		apply_layout(get_viewport_rect().size)
	)
	log_drag_hdr.add_child(log_w_btn)
	var log_h_btn: Button = theme.make_button("↕", 10, false)
	log_h_btn.tooltip_text = "Cycle Chronicle height (Compact / Standard / Tall)"
	log_h_btn.pressed.connect(func() -> void:
		log_height_mode = (log_height_mode + 1) % 3
		apply_layout(get_viewport_rect().size)
	)
	log_drag_hdr.add_child(log_h_btn)
	log_rich = RichTextLabel.new()
	log_rich.bbcode_enabled = true
	log_rich.scroll_following = true
	log_rich.fit_content = false
	log_rich.add_theme_font_size_override("normal_font_size", theme.scaled_font(13))
	log_rich.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	log_rich.size_flags_vertical = Control.SIZE_EXPAND_FILL
	bvbox.add_child(log_rich)

	# 4. Bottom-Right Split Bars: Item Quickbar + Wrapping Technique Bar + Fixed Action Strip
	hotbar_panel = theme.make_panel(6)
	hotbar_panel.z_index = 5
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
	hvbox_ref = hvbox
	hvbox.add_theme_constant_override("separation", 3)
	hotbar_panel.add_child(hvbox)

	# Row 0: Compact 4-pip Martial Stance Strip (zero-turn toggle [H])
	stance_row = HBoxContainer.new()
	stance_row.add_theme_constant_override("separation", 3)
	hvbox.add_child(stance_row)
	stance_btns.clear()
	for sp in [
		["fierce", "Fierce", "Fierce (Gang): +15% DMG, breaks Brace & knocks foes back"],
		["yielding", "Yield", "Yielding (Rou): +10 dodge, ripostes misses & throws Rush attackers"],
		["swift", "Swift", "Swift (Qing): +8 ACC, +10% crit, sidesteps Aim bolts"],
		["still", "Still", "Still (Jing): -18% DMG taken, builds up to 3 Draw charges"],
	]:
		var skey := str(sp[0])
		var sb: Button = theme.make_button(str(sp[1]), 10, false)
		sb.focus_mode = Control.FOCUS_NONE
		sb.tooltip_text = str(sp[2]) + " [H to cycle]"
		sb.custom_minimum_size = Vector2(46, 20)
		sb.pressed.connect(func() -> void:
			if sfx_node != null and sfx_node.has_method("play_cue"):
				sfx_node.play_cue("stance_shift")
			_callbacks.toolbar_action.call("stance_" + skey)
		)
		stance_row.add_child(sb)
		sb.set_meta("tut_id", "btn:stance_" + skey)
		stance_btns[skey] = sb
	stance_info_lbl = theme.make_label(10)
	stance_info_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	stance_info_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	stance_row.add_child(stance_info_lbl)

	# Row 1: Pinned Item Quickbar (Q1..Q4, Alt+1..4), shown when any item pinned
	item_qbar_row = HBoxContainer.new()
	item_qbar_row.add_theme_constant_override("separation", 3)
	item_qbar_row.visible = false
	hvbox.add_child(item_qbar_row)
	item_qbar_btns.clear()
	for qi in range(4):
		var q_slot := qi
		var iqb: Button = theme.make_button("Q%d" % (qi + 1), 10, false)
		iqb.focus_mode = Control.FOCUS_NONE
		iqb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		iqb.clip_text = true
		iqb.pressed.connect(func() -> void:
			_callbacks.toolbar_action.call("item_quickbar:%d" % q_slot)
		)
		iqb.gui_input.connect(func(ev: InputEvent) -> void:
			if ev is InputEventMouseButton and ev.pressed and ev.button_index == MOUSE_BUTTON_RIGHT:
				_callbacks.toolbar_action.call("unpin_quickbar:%d" % q_slot)
				iqb.accept_event()
		)
		item_qbar_row.add_child(iqb)
		item_qbar_btns.append(iqb)

	# Row 2: Separate Technique Bar (never pushes action buttons off-screen)
	hotbar_box = HBoxContainer.new()
	hotbar_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hotbar_box.add_theme_constant_override("separation", 3)
	hvbox.add_child(hotbar_box)
	for slot_i in 8:
		var kidx := slot_i
		var hb: Button = theme.make_button("[%d] --" % (slot_i + 1), 10, slot_i == 0)
		hb.focus_mode = Control.FOCUS_NONE
		hb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		hb.clip_text = true
		hb.pressed.connect(func() -> void:
			if sim != null:
				sim.key_input(KEY_1 + kidx, false)
		)
		hotbar_box.add_child(hb)
		hotbar_btns.append(hb)

	# Row 3: Fixed Core Action Strip (always visible regardless of technique count)
	var top_row := HBoxContainer.new()
	top_row.add_theme_constant_override("separation", 3)
	hvbox.add_child(top_row)

	var quick_defs := [
		["Inv (i)", "Inv", "inventory"],
		["Cult (v)", "Cult", "cultivation"],
		["Craft (r)", "Craft", "crafting"],
		["Status (f)", "Status", "profile"],
		["Quests (j)", "Quests", "quests"],
	]
	for qd in quick_defs:
		var qfull := str(qd[0])
		var qshort := str(qd[1])
		var qact := str(qd[2])
		var qb: Button = theme.make_button(qfull, 10, false)
		qb.focus_mode = Control.FOCUS_NONE
		qb.visible = false
		qb.pressed.connect(func() -> void:
			_callbacks.toolbar_action.call(qact)
		)
		top_row.add_child(qb)
		pinned_quick_btns.append({"btn": qb, "full": qfull, "short": qshort, "action": qact})

	# Non-blocking top-center Toast Banner (`z_index = 92`)
	toast_panel = theme.make_panel(8, true)
	toast_panel.z_index = 92
	toast_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	toast_panel.anchor_left = 0.5
	toast_panel.anchor_right = 0.5
	toast_panel.anchor_top = 0.0
	toast_panel.anchor_bottom = 0.0
	toast_panel.grow_horizontal = Control.GROW_DIRECTION_BOTH
	toast_panel.offset_left = -160
	toast_panel.offset_right = 160
	toast_panel.offset_top = 12
	toast_panel.offset_bottom = 44
	toast_panel.visible = false
	add_child(toast_panel)
	toast_lbl = theme.make_label(12)
	toast_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	toast_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	toast_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	toast_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	toast_panel.add_child(toast_lbl)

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

	drawer_cat_row = HFlowContainer.new()
	drawer_cat_row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	drawer_cat_row.add_theme_constant_override("h_separation", 4)
	drawer_cat_row.add_theme_constant_override("v_separation", 3)
	hvbox.add_child(drawer_cat_row)
	var cat_labels := ["Core", "Dao & Build", "Jianghu", "System", "All"]
	for ci in cat_labels.size():
		var cid := ci
		var cb: Button = theme.make_button(cat_labels[ci], 11, ci == 0)
		cb.focus_mode = Control.FOCUS_NONE
		cb.pressed.connect(func() -> void:
			drawer_cat_idx = cid
			apply_layout(get_viewport().get_visible_rect().size)
			var bg_c: Color = _theme.role("ui_background")
			var pan_c: Color = _theme.role("ui_panel")
			var hi_c: Color = _theme.role("ui_highlight")
			var txt_c: Color = _theme.role("ui_text")
			var dim_c: Color = _theme.role("ui_text_dim")
			var hb_sz := clampi(int(round(11.0 * hotbar_scale)), 9, 20)
			for j in drawer_cat_btns.size():
				_theme.restyle_button(drawer_cat_btns[j], bg_c, pan_c, hi_c, txt_c, dim_c, j == drawer_cat_idx, hb_sz)
		)
		drawer_cat_row.add_child(cb)
		drawer_cat_btns.append(cb)

	toolbar_scroll = ScrollContainer.new()
	toolbar_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	toolbar_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hvbox.add_child(toolbar_scroll)

	toolbar_box = HFlowContainer.new()
	toolbar_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	toolbar_box.add_theme_constant_override("h_separation", 4)
	toolbar_box.add_theme_constant_override("v_separation", 4)
	toolbar_scroll.add_child(toolbar_box)
	theme.configure_touch_scroll(toolbar_scroll)
	var defs := [
		["Inv (i)", "Inv", "inventory", false, 0],
		["Cult (v)", "Cult", "cultivation", false, 0],
		["Craft (r)", "Craft", "crafting", false, 0],
		["Status (f)", "Status", "profile", false, 0],
		["Quests (j)", "Quests", "quests_hub", false, 0],
		["Map (M)", "Map", "map_hub", true, 0],
		["Party (F4)", "Party", "companions_open", false, 0, "party"],
		["Sect (F6)", "Sect", "sect_hub", false, 0, "sect"],
		["Jianghu (Shift+L)", "Jianghu", "jianghu_hub", true, 0, "jianghu"],
		["World (Shift+I)", "World", "world_hub", false, 0, "world"],
		["Heaven (U)", "Heaven", "heaven_hub", false, 0, "heaven"],
		["System", "System", "system_hub", true, 0, ""],
	]
	for item in defs:
		var lbl := str(item[0])
		var short_lbl := str(item[1])
		var act := str(item[2])
		var accent := bool(item[3])
		var cat := int(item[4])
		var gate := str(item[5]) if item.size() > 5 else ""
		var btn: Button = theme.make_button(lbl, 11, accent)
		btn.focus_mode = Control.FOCUS_NONE
		btn.pressed.connect(func() -> void:
			if gate != "" and _fresh_studio_glow_ms.has(gate):
				_fresh_studio_glow_ms.erase(gate)
				if _theme != null:
					_theme.restyle_button(btn, _theme.role("ui_background"), _theme.role("ui_panel"), _theme.role("ui_highlight"), _theme.role("ui_text"), _theme.role("ui_text_dim"), accent, clampi(int(round(11.0 * hotbar_scale)), 9, 20))
			if touch_hud_active and _drawer_collapsed_pref and not act in ["meditate", "feng_shui_overlay", "save"]:
				drawer_expanded = false
				apply_layout(get_viewport().get_visible_rect().size)
			_callbacks.toolbar_action.call(act)
		)
		toolbar_box.add_child(btn)
		toolbar_buttons.append({"btn": btn, "accent": accent, "action": act, "full": lbl, "short": short_lbl, "cat": cat, "gate": gate})

	# 5. Bottom-Left 8-Way Virtual D-Pad + Context Quick-Action Pills (for Mobile/Touch HUD)
	touch_hud_container = HBoxContainer.new()
	touch_hud_container.z_index = 0
	touch_hud_container.mouse_filter = Control.MOUSE_FILTER_IGNORE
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

	touch_btn_proceed = theme.make_button("✓ Proceed", 12, true)
	touch_btn_proceed.custom_minimum_size = Vector2(78, 38)
	touch_btn_proceed.focus_mode = Control.FOCUS_NONE
	touch_btn_proceed.visible = false
	touch_btn_proceed.pressed.connect(func() -> void: _callbacks.toolbar_action.call("confirm_tap"))
	touch_actions_grid.add_child(touch_btn_proceed)

	touch_btn_talk = theme.make_button("Talk", 12, true)
	touch_btn_talk.custom_minimum_size = Vector2(78, 38)
	touch_btn_talk.focus_mode = Control.FOCUS_NONE
	touch_btn_talk.pressed.connect(func() -> void: _callbacks.toolbar_action.call("interact_nearest"))
	touch_actions_grid.add_child(touch_btn_talk)

	touch_btn_npc_menu = theme.make_button("Interact ☰", 12, true)
	touch_btn_npc_menu.custom_minimum_size = Vector2(78, 38)
	touch_btn_npc_menu.focus_mode = Control.FOCUS_NONE
	touch_btn_npc_menu.pressed.connect(func() -> void:
		if _look_mode_active:
			_callbacks.toolbar_action.call("look_menu")
		else:
			_callbacks.toolbar_action.call("interact_menu")
	)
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

	touch_btn_look = theme.make_button("Look 🔍", 12, false)
	touch_btn_look.custom_minimum_size = Vector2(78, 38)
	touch_btn_look.focus_mode = Control.FOCUS_NONE
	touch_btn_look.pressed.connect(func() -> void: _callbacks.toolbar_action.call("look"))
	touch_actions_grid.add_child(touch_btn_look)

	touch_btn_find = theme.make_button("Find", 12, false)
	touch_btn_find.custom_minimum_size = Vector2(78, 38)
	touch_btn_find.focus_mode = Control.FOCUS_NONE
	touch_btn_find.pressed.connect(func() -> void: _callbacks.toolbar_action.call("poi_finder"))
	touch_actions_grid.add_child(touch_btn_find)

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
	tutorial_hud_ctrl = TutorialHudUi.new()
	tutorial_banner_panel = tutorial_hud_ctrl.build_tutorial_banner(self, theme)
	smart_tip_panel = tutorial_hud_ctrl.build_smart_tip_card(self, theme)
	set_process(false)

	# Inventory panel + draggable header grip bar
	inv_drag_bar = _make_drag_bar(theme, "Inventory", func() -> void:
		_callbacks.toolbar_action.call("inventory")
	)
	inv_drag_bar.z_index = 25
	inv_drag_lbl = inv_drag_bar.get_meta("drag_lbl") as Label
	inv_drag_close_btn = inv_drag_bar.get_meta("close_btn") as Button
	add_child(inv_drag_bar)

	inv_panel = theme.make_panel(10, true)
	inv_panel.z_index = 25
	inv_panel.visible = false
	inv_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	inv_panel.gui_input.connect(_on_floating_rust_panel_input)
	add_child(inv_panel)
	inv_scroll = ScrollContainer.new()
	inv_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	inv_scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	inv_panel.add_child(inv_scroll)
	inv_box = VBoxContainer.new()
	inv_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	inv_box.add_theme_constant_override("separation", 2)
	inv_scroll.add_child(inv_box)
	theme.configure_touch_scroll(inv_scroll)
	_bind_rust_window_drag(inv_drag_bar, inv_panel, "inventory")

	# Pooled floating context / crafting / cultivation / architect menu + draggable grip bar (above Inventory)
	menu_drag_bar = _make_drag_bar(theme, "Window", func() -> void:
		if Time.get_ticks_msec() < _menu_guard_until_ms:
			return
		_menu_guard_until_ms = Time.get_ticks_msec() + 180
		if _callbacks.has("suppress_map_tap"):
			_callbacks.suppress_map_tap.call(240)
		_callbacks.toolbar_action.call("cancel")
	)
	menu_drag_bar.z_index = 35
	menu_drag_lbl = menu_drag_bar.get_meta("drag_lbl") as Label
	menu_drag_close_btn = menu_drag_bar.get_meta("close_btn") as Button
	add_child(menu_drag_bar)

	menu_panel = theme.make_panel(6, true)
	menu_panel.z_index = 35
	menu_panel.visible = false
	menu_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	menu_panel.gui_input.connect(_on_floating_rust_panel_input)
	add_child(menu_panel)
	menu_outer_vbox = VBoxContainer.new()
	menu_outer_vbox.mouse_filter = Control.MOUSE_FILTER_IGNORE
	menu_outer_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	menu_outer_vbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	menu_outer_vbox.add_theme_constant_override("separation", 4)
	menu_panel.add_child(menu_outer_vbox)
	menu_scroll = ScrollContainer.new()
	menu_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	menu_scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	menu_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	menu_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	menu_outer_vbox.add_child(menu_scroll)
	menu_box = VBoxContainer.new()
	menu_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	menu_box.add_theme_constant_override("separation", 2)
	menu_scroll.add_child(menu_box)
	menu_footer_lbl = theme.make_label(12)
	menu_footer_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	menu_footer_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	menu_footer_lbl.visible = false
	menu_outer_vbox.add_child(menu_footer_lbl)
	theme.configure_touch_scroll(menu_scroll)
	_bind_rust_window_drag(menu_drag_bar, menu_panel, "menu_dynamic")

	# Profile / Status window (6-tab Elin style with 192x192 2x crisp portrait)
	profile_panel = theme.make_panel(12, true)
	profile_panel.z_index = 45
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
	profile_probe_btn = theme.make_button("Probe Aura (Shift+P)", 13, true)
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
	theme.configure_touch_scroll(profile_scroll)

	profile_footer = theme.make_label(13)
	pvbox.add_child(profile_footer)

	# End screen overlay
	end_panel = theme.make_panel(14, true)
	end_panel.z_index = 45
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
	modal_panel.z_index = 45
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
	theme.configure_touch_scroll(modal_scroll)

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

	atlas_comp_ctrl = AtlasCompendiumUi.new()
	world_atlas_panel = atlas_comp_ctrl.build_world_atlas(self, theme)
	world_atlas_panel.z_index = 45
	compendium_panel = atlas_comp_ctrl.build_compendium(self, theme)
	compendium_panel.z_index = 45
	compendium_search = atlas_comp_ctrl.compendium_search
	save_mgr_ctrl = SaveManagerUi.new()
	save_mgr_panel = save_mgr_ctrl.build(self, theme)
	save_mgr_panel.z_index = 45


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
	_last_menu_key = ""
	_last_inv_key = ""
	_last_modal_key = ""
	var prev_touch := touch_hud_active
	var prev_coll_pref := _drawer_collapsed_pref
	touch_hud_active = p_touch_hud
	hide_keybinds = p_hide_keys
	_show_toolbar_pref = p_show_toolbar
	_drawer_collapsed_pref = p_collapsed_pref
	if expand_now:
		drawer_expanded = true
	elif not p_show_toolbar:
		drawer_expanded = false
	elif prev_coll_pref != p_collapsed_pref or prev_touch != p_touch_hud:
		drawer_expanded = not p_collapsed_pref
	_layout_dirty = true
	apply_layout(get_viewport_rect().size)


func configure_hud_prefs(p_dpad_scale: float, p_dpad_opacity: float, p_dpad_side: int, p_hud_opacity: float, p_show_minimap: bool, p_log_height_mode: int, p_hotbar_scale := 1.0, p_ctx_pill_scale := 1.0) -> void:
	_last_menu_key = ""
	_last_inv_key = ""
	_last_modal_key = ""
	_last_profile_key = ""
	_last_end_key = ""
	_last_tut_key = ""
	touch_dpad_scale = clampf(p_dpad_scale, 0.60, 1.60)
	context_pill_scale = clampf(p_ctx_pill_scale, 0.70, 1.40)
	touch_dpad_opacity = clampf(p_dpad_opacity, 0.35, 1.0)
	touch_dpad_side = clampi(p_dpad_side, 0, 1)
	hotbar_scale = clampf(p_hotbar_scale, 0.70, 1.60)
	hud_opacity = clampf(p_hud_opacity, 0.60, 1.0)
	if p_show_minimap and not show_minimap_pref:
		_last_minimap_sim_rev = -1
	show_minimap_pref = p_show_minimap
	log_height_mode = clampi(p_log_height_mode, 0, 3)
	_layout_dirty = true
	apply_layout(get_viewport_rect().size)


func show_toast(msg: String, kind := "info") -> void:
	if toast_panel == null or toast_lbl == null or msg.strip_edges().is_empty():
		return
	var vp := get_viewport_rect().size
	var max_w := minf(560.0, maxf(260.0, vp.x - 24.0))
	var tw := clampf(float(msg.length()) * 7.8 + 40.0, 260.0, max_w)
	var bg_col: Color = _theme.role("ui_background") if _theme != null else Color.html("#0a151b")
	var col := Color.html("#e6fff5") if kind == "unseal" else (Color.html("#8ee8c8") if kind == "info" else Color.html("#ffb4a1"))
	var border_col := Color.html("#4ed99a") if kind == "unseal" else (Color.html("#2b6359") if kind == "info" else Color.html("#eb5e3c"))
	toast_panel.offset_left = -tw * 0.5
	toast_panel.offset_right = tw * 0.5
	toast_panel.offset_top = 12.0
	toast_panel.custom_minimum_size = Vector2(tw, 36.0 if kind == "unseal" else 32.0)
	toast_lbl.custom_minimum_size = Vector2(maxf(200.0, tw - 24.0), 0.0)
	toast_lbl.text = msg
	toast_lbl.add_theme_color_override("font_color", col)
	if _theme != null:
		var tbg := Color.html("#102a26") if kind == "unseal" else Color(bg_col.r, bg_col.g, bg_col.b, 0.96)
		_theme.set_panel_bg(toast_panel, tbg, border_col)
	toast_panel.visible = true
	toast_panel.move_to_front()
	_toast_hide_at_ms = Time.get_ticks_msec() + (3600 if kind == "unseal" else 2800)


func reset_studio_discovery(show_all: bool) -> void:
	show_all_studios_pref = show_all
	_studio_unlocks_seeded = false
	_manual_studio_unlocks.clear()
	_fresh_studio_glow_ms.clear()
	_studio_unlocks = {"party": false, "sect": false, "jianghu": false, "world": false, "heaven": false}
	_apply_toolbar_visibility()


func _is_studio_gate_visible(gate: String) -> bool:
	if show_all_studios_pref or gate == "":
		return true
	return bool(_studio_unlocks.get(gate, false)) or bool(_manual_studio_unlocks.get(gate, false))


func reveal_studio_on_hotkey(gate: String) -> void:
	if gate == "" or bool(_manual_studio_unlocks.get(gate, false)):
		return
	_manual_studio_unlocks[gate] = true
	if _apply_toolbar_visibility():
		apply_layout(get_viewport().get_visible_rect().size)


func set_show_all_studios_pref(show_all: bool) -> void:
	if show_all_studios_pref == show_all:
		return
	show_all_studios_pref = show_all
	_fresh_studio_glow_ms.clear()
	if _theme != null:
		var hb_sz := clampi(int(round(11.0 * hotbar_scale)), 9, 20)
		for item in toolbar_buttons:
			_theme.restyle_button(item.btn, _theme.role("ui_background"), _theme.role("ui_panel"), _theme.role("ui_highlight"), _theme.role("ui_text"), _theme.role("ui_text_dim"), bool(item.accent), hb_sz)
	if _apply_toolbar_visibility():
		apply_layout(get_viewport().get_visible_rect().size)


func _apply_toolbar_visibility() -> bool:
	var changed := false
	for item in toolbar_buttons:
		var tb := item.btn as Button
		var gate := str(item.get("gate", ""))
		var vis := _is_studio_gate_visible(gate)
		if tb.visible != vis:
			tb.visible = vis
			changed = true
	return changed


func sync_studio_unlocks(unlocks: Dictionary, show_all: bool) -> void:
	last_studio_unlocks = unlocks.duplicate()
	var show_changed := (show_all_studios_pref != show_all)
	show_all_studios_pref = show_all
	var now_ms := Time.get_ticks_msec()
	var expired_glows: Array[String] = []
	for gk in _fresh_studio_glow_ms.keys():
		if now_ms >= int(_fresh_studio_glow_ms[gk]):
			expired_glows.append(str(gk))
	for gk in expired_glows:
		_fresh_studio_glow_ms.erase(gk)
	if not _studio_unlocks_seeded:
		for g in STUDIO_UNSEAL_LABELS.keys():
			_studio_unlocks[g] = bool(unlocks.get(g, false))
		_studio_unlocks_seeded = true
		if _apply_toolbar_visibility() or show_changed:
			apply_layout(get_viewport().get_visible_rect().size)
		return
	var newly_unsealed: Array[String] = []
	for g in STUDIO_UNSEAL_LABELS.keys():
		var was_on := bool(_studio_unlocks.get(g, false))
		var now_on := bool(unlocks.get(g, false))
		if now_on and not was_on:
			_studio_unlocks[g] = true
			if not show_all_studios_pref and not bool(_manual_studio_unlocks.get(g, false)):
				newly_unsealed.append(str(g))
				_fresh_studio_glow_ms[g] = now_ms + 12000
	var vis_changed := _apply_toolbar_visibility() or show_changed or not expired_glows.is_empty()
	if not newly_unsealed.is_empty():
		var first_g := newly_unsealed[0]
		show_toast("New Path Unsealed: %s" % str(STUDIO_UNSEAL_LABELS.get(first_g, first_g)), "unseal")
		vis_changed = true
	if vis_changed:
		apply_layout(get_viewport().get_visible_rect().size)
		if _theme != null:
			var hb_sz := clampi(int(round(11.0 * hotbar_scale)), 9, 20)
			for item in toolbar_buttons:
				var gate := str(item.get("gate", ""))
				if gate != "" and _fresh_studio_glow_ms.has(gate):
					_theme.restyle_button(item.btn, Color.html("#102a26"), Color.html("#163832"), Color.html("#4ed99a"), Color.html("#e6fff5"), _theme.role("ui_text_dim"), true, hb_sz)
				else:
					_theme.restyle_button(item.btn, _theme.role("ui_background"), _theme.role("ui_panel"), _theme.role("ui_highlight"), _theme.role("ui_text"), _theme.role("ui_text_dim"), bool(item.accent), hb_sz)


func tick_toast() -> void:
	if toast_panel != null and toast_panel.visible and Time.get_ticks_msec() >= _toast_hide_at_ms:
		toast_panel.visible = false


func refresh_item_quickbar(qb: Array) -> void:
	if item_qbar_row == null or item_qbar_btns.is_empty():
		return
	var any_pinned := false
	for i in range(mini(4, item_qbar_btns.size())):
		var entry: Dictionary = qb[i] if i < qb.size() and qb[i] is Dictionary else {}
		var nm := str(entry.get("name", ""))
		var cnt := int(entry.get("count", 0))
		if nm.is_empty():
			item_qbar_btns[i].visible = false
		else:
			any_pinned = true
			item_qbar_btns[i].visible = true
			item_qbar_btns[i].text = "Q%d %s ×%d" % [i + 1, nm.left(8), cnt]
			item_qbar_btns[i].tooltip_text = "%s (×%d), Click / Alt+%d: Use · Right-Click: Remove" % [nm, cnt, i + 1]
	item_qbar_row.visible = any_pinned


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
	_layout_dirty = true
	apply_layout(get_viewport_rect().size)


func reset_all_window_positions() -> void:
	_panel_offsets.clear()
	var vp := get_viewport_rect().size
	if sim != null:
		sim.set_window_position("reset", 0.0, 0.0, vp.x, vp.y)
	_layout_dirty = true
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
	_layout_dirty = false
	_last_layout_vp = vp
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

	# Top-Right Mini-Atlas (draggable via atlas labels, flush inside top-right margin)
	var atlas_w := 136.0 if vp.x < 760.0 else (156.0 if _is_compact_vp else 224.0)
	var rect_h := 56.0 if vp.x < 760.0 else (66.0 if _is_compact_vp else 108.0)
	atlas_rect.custom_minimum_size = Vector2(atlas_w - 18.0, rect_h)
	atlas_panel.anchor_left = 1.0
	atlas_panel.anchor_right = 1.0
	atlas_panel.anchor_top = 0.0
	atlas_panel.anchor_bottom = 0.0
	atlas_panel.offset_right = -sr
	atlas_panel.offset_left = -sr - atlas_w
	atlas_panel.offset_top = st
	var atlas_req_h := maxf(98.0 if _is_compact_vp else 156.0, atlas_panel.get_combined_minimum_size().y)
	atlas_panel.offset_bottom = st + atlas_req_h
	_apply_panel_drag_offset(atlas_panel, "hud_atlas", vp, true)

	# Tutorial Banner (top-center, draggable & collapsible, content-hugging height)
	if tutorial_banner_panel != null:
		_fit_tutorial_banner(vp)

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
		var act_scale := clampf(context_pill_scale, 0.70, 1.40)
		var abtn_w := (72.0 if _is_compact_vp else 80.0) * act_scale
		var abtn_h := (32.0 if _is_compact_vp else 38.0) * act_scale
		var af_sz := clampi(int(round(12.0 * act_scale)), 10, 17)
		for ab in [touch_btn_proceed, touch_btn_talk, touch_btn_npc_menu, touch_btn_pickup, touch_btn_stairs, touch_btn_here, touch_btn_look, touch_btn_find, touch_btn_center, touch_btn_cancel, touch_btn_log]:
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
		var m_log_w := clampf(vp.x * 0.44, 290.0, 460.0) if _is_compact_vp else 360.0
		if log_width_preset == 0:
			m_log_w = minf(m_log_w, 236.0)
		elif log_width_preset == 2:
			m_log_w = clampf(vp.x * 0.62, 340.0, 560.0)
		if swap_drawer_left:
			bottom_panel.anchor_left = 1.0
			bottom_panel.anchor_right = 1.0
			bottom_panel.offset_right = -sr
			bottom_panel.offset_left = -sr - m_log_w
		else:
			bottom_panel.anchor_left = 0.0
			bottom_panel.anchor_right = 0.0
			bottom_panel.offset_left = sl
			bottom_panel.offset_right = sl + m_log_w
		var stack_pad := dgrid_h + 10.0
		var log_h_m := (124.0 if compact_log_expanded else 76.0) if _is_compact_vp else maxf(72.0, std_log_h - 36.0)
		bottom_panel.offset_bottom = -sb - stack_pad
		bottom_panel.offset_top = -sb - stack_pad - log_h_m
	else:
		var base_dw := 360.0 if log_width_preset == 0 else (640.0 if log_width_preset == 2 else 498.0)
		var desk_log_w := minf(base_dw, maxf(300.0, vp.x - sl - sr - drawer_w - 14.0))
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
	var hb_btn_h: float = roundf((30.0 if (touch_hud_active or _is_compact_vp) else 25.0) * hotbar_scale)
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
		var show_drawer: bool = drawer_expanded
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
		drawer_toggle_btn.visible = true
		drawer_toggle_btn.text = "▾ Hide" if drawer_expanded else ("☰" if not _show_toolbar_pref else "☰ Menus")
		drawer_toggle_btn.custom_minimum_size.y = hb_btn_h
		drawer_toggle_btn.add_theme_font_size_override("font_size", scaled_hb_font)
	var show_pinned := (not drawer_expanded) and _show_toolbar_pref
	for qd in pinned_quick_btns:
		var qb := qd.btn as Button
		qb.visible = show_pinned
		qb.text = str(qd.short) if hide_keybinds else str(qd.full)
		qb.custom_minimum_size.y = hb_btn_h
		qb.add_theme_font_size_override("font_size", scaled_hb_font)
	if drawer_cat_row != null:
		drawer_cat_row.visible = false
	for item in toolbar_buttons:
		var tb := item.btn as Button
		tb.visible = _is_studio_gate_visible(str(item.get("gate", "")))
		tb.text = str(item.short) if hide_keybinds else str(item.full)
		tb.custom_minimum_size.y = hb_btn_h
		tb.add_theme_font_size_override("font_size", scaled_hb_font)
	if toolbar_scroll != null:
		var show_drawer_post: bool = drawer_expanded
		if show_drawer_post:
			var max_dw_post := drawer_w - 18.0
			var max_dh_post := minf(220.0 * hotbar_scale, vp.y * (0.52 if _is_compact_vp else 0.44))
			var wrap_w := maxf(180.0, max_dw_post - 8.0)
			if toolbar_box != null:
				toolbar_box.custom_minimum_size.x = wrap_w
			if drawer_cat_row != null:
				drawer_cat_row.custom_minimum_size.x = wrap_w
			var est_rows := 1
			var row_x := 0.0
			for item in toolbar_buttons:
				var tb := item.btn as Button
				if tb == null or not tb.visible:
					continue
				var bw := maxf(tb.get_combined_minimum_size().x, float(tb.text.length()) * float(scaled_hb_font) * 0.62 + 22.0)
				if row_x > 0.0 and row_x + bw + 4.0 > wrap_w:
					est_rows += 1
					row_x = bw
				else:
					row_x += (4.0 if row_x > 0.0 else 0.0) + bw
			var est_h := float(est_rows) * (hb_btn_h + 4.0) + 4.0
			var fit_h := maxf(est_h, toolbar_box.get_combined_minimum_size().y + 6.0) if toolbar_box != null else max_dh_post
			toolbar_scroll.custom_minimum_size = Vector2(max_dw_post, minf(fit_h, max_dh_post))
		else:
			toolbar_scroll.custom_minimum_size = Vector2.ZERO
	_pin_hotbar_bottom(sb)
	call_deferred("_pin_hotbar_bottom", sb)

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
		world_atlas_panel.anchor_left = 0.02 if _is_compact_vp else 0.04
		world_atlas_panel.anchor_right = 0.98 if _is_compact_vp else 0.96
		world_atlas_panel.anchor_top = 0.02 if _is_compact_vp else 0.06
		world_atlas_panel.anchor_bottom = 0.98 if _is_compact_vp else 0.94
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
	_last_portrait_sim_rev = -1
	_last_minimap_sim_rev = -1
	_layout_dirty = true
	_last_profile_key = ""
	_last_end_key = ""
	_last_tut_key = ""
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
		if tutorial_hud_ctrl != null:
			tutorial_hud_ctrl.hide_all()
		if world_atlas_panel != null:
			world_atlas_panel.visible = false
		if compendium_panel != null:
			compendium_panel.visible = false
		if compendium_search != null:
			compendium_search.release_focus()


func set_toolbar_visible(vis: bool) -> void:
	_show_toolbar_pref = vis
	_layout_dirty = true
	apply_layout(get_viewport_rect().size)


func set_hover_text(summary: String) -> void:
	hover_label.visible = summary != ""
	hover_label.text = summary


func set_fps_counter_visible(on: bool) -> void:
	fps_counter_visible = on
	if fps_lbl != null:
		fps_lbl.visible = on


func update_fps_counter(fps: int, ms: float) -> void:
	if fps_lbl != null and fps_counter_visible:
		fps_lbl.text = "%d FPS · %.1fms" % [fps, ms]


func open_title_modal(kind: String) -> void:
	if sim == null:
		return
	title_modal_kind = kind
	if kind == "changelog":
		var hi_slot := int(_theme.roles.get("ui_highlight", 29))
		var txt_slot := int(_theme.roles.get("ui_text", 31))
		display_modal_dict({
			"active": true,
			"title": "Xianlu Patch Notes, v0.5.30 (Latest)",
			"footer": "See CHANGELOG.md & ROADMAP_PUBLIC.md in the release folder for full history & upcoming plans.",
			"lines": [
				{"text": "Handcrafted Art, 5-Material Dark UI & Sampled Soundtrack (v0.5.30):", "slot": hi_slot},
				{"text": "  • 524 handcrafted layered Aseprite sprites (15 live gear/mutation overlays + 96x96 2x2 apex bosses), 96x96 24-layer portraits with Face/Mask/Silhouette identity states, twilight title panorama & live weather overlays", "slot": txt_slot},
				{"text": "  • 9-track CC0-sampled pentatonic soundtrack (Dizi, Erhu, Guzheng, Guqin, Pipa, percussion & intense boss theme) with tactile SFX synth and scrollable master/music/SFX volume + performance preset toggles in Settings", "slot": txt_slot},
				{"text": "", "slot": txt_slot},
				{"text": "Cultivation, Martial Choreography, Gear & Custom Dao Forge:", "slot": hi_slot},
				{"text": "  • 11-slot gear with 8 sets, boss uniques & procedural [CURIO] items; 5-Layer Custom Dao Forge with Qud-style pixel VFX & shockwave rings; Unified Split-Pane Storage UI for pack, Storage Rings & world chests", "slot": txt_slot},
				{"text": "  • Martial Choreography (4 stances, clashes, Qinggong vaulting, orbiting swords), Nine-Grade Golden Core Crucible, Biguan seclusion, Torn Manuals (Canjuan), Rainy Inns/Teahouses, Wulin Dahui & yearly refreshing festivals", "slot": txt_slot},
				{"text": "  • 6 playable non-human paths with evolution loops, 5 hidden enclaves & true parasitic host-riding Heart Demon (Xinmo) gameplay", "slot": txt_slot},
				{"text": "", "slot": txt_slot},
				{"text": "Living World, Sects, Empire, Heaven & Diyu:", "slot": hi_slot},
				{"text": "  • 3-Tier World Atlas (M) with animated caravans, siege arcs, wind lanes, omen/warrant pins & 65c province charts; Backspace POI Finder; Living Lore steles/murals; organic world events; enterable 30x22 Grand Velvet Auction Hall & nocturnal Ghost Market", "slot": txt_slot},
				{"text": "  • Dedicated Sect Commander HUD (F6) with Embody Any Disciple, Sect Treasury Coffer, Dongfu Estate & Spirit Vein dashboard (F9), 38x24 3-Wing Jade Imperial Palace with Factional Triangle & Jinyiwei Warrants", "slot": txt_slot},
				{"text": "  • 4 full-size Immortal Continents, 16 Mystical Clans, Heaven Court & Diyu Pixel-Map Studio (U / ]), Cross-World Faith Decrees, playable 36x22 Millennial Peach Banquet & 52x24 Living Diyu jailbreak", "slot": txt_slot},
				{"text": "", "slot": txt_slot},
				{"text": "6 System Overhauls, Systemic Meshing & 20-Chapter Academy:", "slot": hi_slot},
				{"text": "  • Overhauled Oaths & Ancestral Lineage, Dongfu Estate, Captives & Cells (F8), Forbidden Organ Alchemy & Corpse Thralls (Shift+P), Honor Duels / Lei-Tai / Qi Mishaps (Shift+L Duel Desk), plus Controls & Mod Manager Studios", "slot": txt_slot},
				{"text": "  • Cross-system meshing: craft from nearby unlocked chests, weather-reactive Five-Phase combat surfaces, companion stances & Chuan Gong, Jianghu Code (En-Chou & Weijunzi), Runaway Pill chases & Inheritance Caves", "slot": txt_slot},
				{"text": "  • 20-Chapter Tutorial Academy across 4 tracks with hands-on pickups & pulsing gold button spotlights, 22 Smart Dao Tips, 45-entry searchable Dao Compendium (? / F1) & mobile 800x360 pane switchers", "slot": txt_slot},
			],
		})
		return
	if kind == "controls":
		open_compendium(8, "")
		return
	if kind == "mod_report":
		if _callbacks.has("toolbar_action"):
			_callbacks.toolbar_action.call("mod_manager")
		return
	var m: Dictionary = sim.mod_report_preview()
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
	_last_menu_key = ""
	_last_inv_key = ""
	_last_modal_key = ""
	_last_portrait_sim_rev = -1
	_last_minimap_sim_rev = -1
	_layout_dirty = true
	_last_profile_key = ""
	_last_end_key = ""
	_last_tut_key = ""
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
	for ci in drawer_cat_btns.size():
		_theme.restyle_button(drawer_cat_btns[ci], bg_col, panel_col, hi_col, text_col, dim_col, ci == drawer_cat_idx, hb_font_sz)
	for item in toolbar_buttons:
		var tb := item.btn as Button
		tb.text = str(item.short) if hide_keybinds else str(item.full)
		_theme.restyle_button(tb, bg_col, panel_col, hi_col, text_col, dim_col, bool(item.accent), hb_font_sz)
	if save_mgr_panel != null and save_mgr_panel.visible:
		_refresh_save_manager()
	for db in touch_dpad_btns:
		_theme.restyle_button(db, bg_col, panel_col, hi_col, text_col, dim_col, db.text == "●" or db.text == "✓", 14)
	if atlas_find_btn != null:
		_theme.restyle_button(atlas_find_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)
	for ab_t in [
		[touch_btn_proceed, true], [touch_btn_talk, true], [touch_btn_npc_menu, true], [touch_btn_pickup, true],
		[touch_btn_stairs, true], [touch_btn_here, false], [touch_btn_look, _look_mode_active], [touch_btn_find, false],
		[touch_btn_center, true], [touch_btn_cancel, true], [touch_btn_log, false],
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
	if tutorial_hud_ctrl != null:
		tutorial_hud_ctrl.retheme(bg_col, panel_col, hi_col, text_col, dim_col)
	var close_lbl: String = _theme.strip_keybind("Close (Esc)")
	modal_close_btn.text = close_lbl
	profile_close_btn.text = close_lbl
	var probe_lbl: String = _theme.strip_keybind("Probe Aura (Shift+P)")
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
	if _layout_dirty or vp != _last_layout_vp:
		apply_layout(vp)
	var cur_sim_rev: int = sim.sim_revision() if sim != null else -1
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
	var raw_unlocks: Variant = h.get("studio_unlocks", {})
	if raw_unlocks is Dictionary:
		sync_studio_unlocks(raw_unlocks, show_all_studios_pref)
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

	if cur_sim_rev != _last_portrait_sim_rev:
		_last_portrait_sim_rev = cur_sim_rev
		var pp := sim.player_portrait_rgba()
		if pp.has("size"):
			var psize := int(pp.size)
			_theme.update_rgba_texture(hud_portrait_rect, _hud_portrait_cache, psize, psize, pp.rgba)

	if show_minimap_pref and cur_sim_rev != _last_minimap_sim_rev:
		_last_minimap_sim_rev = cur_sim_rev
		var mm := sim.minimap_rgba()
		if mm.has("width"):
			_theme.update_rgba_texture(atlas_rect, _atlas_cache, int(mm.width), int(mm.height), mm.rgba)
	atlas_loc_lbl.text = str(h.get("location_text", ""))
	atlas_loc_lbl.add_theme_color_override("font_color", hi_col)
	var day_s := str(h.get("day_text", ""))
	var wb: String = sim.season_weather_badge()
	var drink_lbl := str(h.get("teahouse_drink_label", ""))
	var drink_t := int(h.get("teahouse_drink_turns", 0))
	var drink_s := " · %s (%dt)" % [drink_lbl, drink_t] if (drink_lbl != "" and drink_t > 0) else ""
	atlas_day_lbl.text = day_s + ("\n" + wb if wb != "" else "") + drink_s
	atlas_day_lbl.add_theme_color_override("font_color", dim_col)

	var cur_stance := str(h.get("martial_stance", "still"))
	var draw_ch := int(h.get("still_charges", 0))
	var swift_m := int(h.get("swift_momentum", 0))
	var top_int := str(h.get("top_intent", ""))
	var has_orb := str(h.get("orbit_sword", "")) != ""
	var stance_sig := "%s|%d|%d|%s|%d" % [cur_stance, draw_ch, swift_m, top_int, int(has_orb)]
	if stance_sig != _last_stance_sig and not stance_btns.is_empty():
		_last_stance_sig = stance_sig
		for skey in stance_btns:
			var sb: Button = stance_btns[skey]
			var active := (str(skey) == cur_stance)
			_theme.restyle_button(sb, bg_col, panel_col, hi_col, text_col, dim_col, active, 10)
		if stance_info_lbl != null:
			stance_info_lbl.visible = not (touch_hud_active or _is_compact_vp)
			var bits: Array[String] = []
			if cur_stance == "still" and draw_ch > 0:
				bits.append("Draw " + "●".repeat(draw_ch) + "○".repeat(maxi(0, 3 - draw_ch)))
			elif cur_stance == "swift" and swift_m > 0:
				bits.append("Mom %dt" % swift_m)
			if top_int != "":
				bits.append(top_int)
			if has_orb:
				bits.append("Orbit Sword")
			stance_info_lbl.text = " · ".join(bits) if not bits.is_empty() else "[H] Stance"
			stance_info_lbl.add_theme_color_override("font_color", hi_col if not bits.is_empty() else dim_col)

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
		var has_pt := bool(h.get("has_pending_tap", false))
		_look_mode_active = bool(h.get("look_mode", false))
		_targeting_mode_active = bool(h.get("targeting_mode", false))
		if touch_dpad_btns.size() > 4 and touch_dpad_btns[4] != null:
			touch_dpad_btns[4].text = "✓" if (_look_mode_active or _targeting_mode_active or has_pt) else "●"
		if touch_btn_proceed != null:
			touch_btn_proceed.visible = touch_hud_active and has_pt and not _look_mode_active
		if touch_btn_look != null:
			touch_btn_look.visible = touch_hud_active
			touch_btn_look.text = "Exit 🔍" if _look_mode_active else "Look 🔍"
			_theme.restyle_button(touch_btn_look, bg_col, panel_col, hi_col, text_col, dim_col, _look_mode_active, 12)
		if touch_btn_talk != null:
			touch_btn_talk.visible = npc_s != "" and not _look_mode_active
			touch_btn_talk.text = "Talk: %s" % npc_s.left(10)
		if touch_btn_npc_menu != null:
			touch_btn_npc_menu.visible = _look_mode_active or (npc_s != "" or obj_s != "")
			if _look_mode_active:
				touch_btn_npc_menu.text = "Inspect ☰"
			else:
				touch_btn_npc_menu.text = "NPC ☰" if npc_s != "" else ("Use: %s" % obj_s.left(9))
		if touch_btn_pickup != null:
			touch_btn_pickup.visible = g_cnt > 0 and not _look_mode_active
			touch_btn_pickup.text = "Get (%d)" % g_cnt
		if touch_btn_stairs != null:
			touch_btn_stairs.visible = stairs_s != "" and not _look_mode_active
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
			"Your journey begins, use the D-Pad, tap Talk/Get, or long-press any tile."
			if touch_hud_active
			else "Your journey begins, move, talk to villagers, or right-click any tile."
		)
		bb_lines.append("[color=#7f93a6]%s[/color]" % start_tip)
	var new_bb := "\n".join(bb_lines)
	if new_bb != _last_log_bbcode:
		_last_log_bbcode = new_bb
		log_rich.text = new_bb

	_refresh_menu(bg_col, panel_col, text_col, dim_col)
	_refresh_inventory(vp, bg_col, hi_col)
	_refresh_profile(bg_col, panel_col, text_col, hi_col, dim_col)
	_refresh_end_screen(bg_col, text_col, dim_col)
	_refresh_phase3_hud_badges()
	var modal_raw: String = sim.modal_panel_json()
	var m_key := "%s|%s|%s" % [modal_raw, str(bg_col), str(hi_col)]
	if m_key != _last_modal_key:
		_last_modal_key = m_key
		display_modal_dict(_parse_json_dict(modal_raw))
	_refresh_tutorial_banner(bg_col, panel_col, hi_col, text_col, dim_col)

	_last_pending_tap = {
		"active": bool(h.get("has_pending_tap", false)),
		"x": int(h.get("pending_tap_x", 0)),
		"y": int(h.get("pending_tap_y", 0)),
	}
	var ext_studio_open: bool = bool(_callbacks.is_external_studio_open.call()) if _callbacks.has("is_external_studio_open") else false
	var heavy_overlay: bool = modal_panel.visible or profile_panel.visible or end_panel.visible or (world_atlas_panel != null and world_atlas_panel.visible) or (compendium_panel != null and compendium_panel.visible) or (save_mgr_panel != null and save_mgr_panel.visible) or ext_studio_open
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
	if tutorial_hud_ctrl != null:
		var tips_on := bool(_callbacks.get_smart_dao_tips.call()) if _callbacks.has("get_smart_dao_tips") else true
		tutorial_hud_ctrl.update_overlay_state(heavy_overlay, tips_on)


func _refresh_menu(bg_col: Color, panel_col: Color, text_col: Color, dim_col: Color) -> void:
	var menu_raw: String = sim.menu_json()
	var hi_col_menu: Color = _theme.role("ui_highlight")
	var cache_key := "%s|%s|%s|%s|%s" % [menu_raw, str(bg_col), str(panel_col), str(hi_col_menu), str(int(get_viewport_rect().size.y))]
	if cache_key == _last_menu_key:
		return
	_last_menu_key = cache_key
	var m: Dictionary = _parse_json_dict(menu_raw)
	if not bool(m.get("active", false)):
		menu_panel.visible = false
		_was_menu_visible = false
		_last_menu_signature = ""
		_last_menu_hovered_idx = -1
		if menu_drag_bar != null:
			menu_drag_bar.visible = false
		return
	var rows: Array = m.get("all_rows", [])
	if rows.is_empty():
		rows = m.get("rows", [])
	_active_menu_win_kind = str(m.get("kind", "menu"))
	var menu_title := str(m.get("title", "Window"))
	# Redirect legacy Cultivation & Crafting menus straight into the new split-pane studios
	if menu_title == "Cultivation & Arts":
		menu_panel.visible = false
		_was_menu_visible = false
		if menu_drag_bar != null:
			menu_drag_bar.visible = false
		sim.trigger_ui_action("cancel")
		if _callbacks.has("toolbar_action"):
			_callbacks.toolbar_action.call("cultivation_open")
		return
	if menu_title == "Crafting & Refinement":
		menu_panel.visible = false
		_was_menu_visible = false
		if menu_drag_bar != null:
			menu_drag_bar.visible = false
		sim.trigger_ui_action("cancel")
		if _callbacks.has("toolbar_action"):
			_callbacks.toolbar_action.call("crafting_open")
		return
	var sig := "%s|%s|%d" % [_active_menu_win_kind, menu_title, rows.size()]
	if not _was_menu_visible or sig != _last_menu_signature:
		_menu_guard_until_ms = Time.get_ticks_msec() + 220
		_was_menu_visible = true
		_last_menu_signature = sig
		_last_menu_hovered_idx = -1
		if menu_scroll != null:
			menu_scroll.scroll_vertical = 0
	var vp := get_viewport_rect().size
	var bar_h := 30.0 if touch_hud_active else 25.0
	var menu_w := float(m.width)
	var row_h := float(m.row_height)
	var pad := float(m.padding)
	var raw_f: Variant = m.get("footer", null)
	var footer_s := str(raw_f) if raw_f is String else ""
	var footer_h := 24.0 if footer_s != "" else 0.0
	var max_scroll_h := maxf(130.0, vp.y - float(m.y) - pad * 2.0 - footer_h - 18.0)
	var content_h := float(rows.size()) * (row_h + 2.0) + 4.0
	var scroll_h := clampf(content_h, minf(48.0, max_scroll_h), max_scroll_h)
	menu_panel.visible = true
	menu_panel.position = Vector2(float(m.x), float(m.y))
	menu_panel.custom_minimum_size = Vector2(menu_w, scroll_h + pad * 2.0 + footer_h)
	menu_panel.size = Vector2.ZERO
	_theme.set_panel_bg(menu_panel, bg_col, hi_col_menu)
	if menu_scroll != null:
		menu_scroll.custom_minimum_size = Vector2(maxf(120.0, menu_w - pad * 2.0), scroll_h)
	if menu_drag_bar != null:
		menu_drag_bar.visible = true
		menu_drag_bar.position = Vector2(float(m.x), maxf(2.0, float(m.y) - bar_h))
		menu_drag_bar.custom_minimum_size = Vector2(menu_w, bar_h)
		menu_drag_bar.size = Vector2(menu_w, bar_h)
		_theme.set_panel_bg(menu_drag_bar, panel_col, hi_col_menu)
		menu_drag_lbl.text = _theme.with_drag_grip(menu_title)
		menu_drag_lbl.add_theme_color_override("font_color", hi_col_menu)
		_theme.restyle_button(menu_drag_close_btn, bg_col, panel_col, hi_col_menu, text_col, dim_col, false, 11)
		menu_drag_bar.move_to_front()
	menu_panel.move_to_front()

	var need := rows.size()
	while menu_rows.size() < need:
		var idx := menu_rows.size()
		var btn: Button = _theme.make_button("", 14, false)
		btn.alignment = HORIZONTAL_ALIGNMENT_LEFT
		btn.focus_mode = Control.FOCUS_NONE
		btn.mouse_filter = Control.MOUSE_FILTER_PASS
		btn.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		btn.pressed.connect(func() -> void:
			_on_menu_row_activated(idx)
		)
		menu_box.add_child(btn)
		menu_rows.append({"btn": btn})

	var row_w := maxf(100.0, menu_w - pad * 2.0 - 14.0)
	var font_sz: int = clampi(_theme.scaled_font(14), 11, 24)
	var hi_col: Color = _theme.role("ui_highlight")
	var hovered_idx := -1
	for i in menu_rows.size():
		var btn := menu_rows[i].btn as Button
		btn.visible = i < need
		if not btn.visible:
			continue
		var r: Dictionary = rows[i]
		var is_hov := bool(r.get("hovered", false))
		if is_hov:
			hovered_idx = i
		btn.custom_minimum_size = Vector2(row_w, row_h)
		btn.text = str(r.get("label", ""))
		_theme.restyle_button(btn, bg_col, panel_col, hi_col, text_col, dim_col, is_hov, 14)
		btn.add_theme_font_size_override("font_size", font_sz)
		btn.mouse_filter = Control.MOUSE_FILTER_PASS

	menu_footer_lbl.visible = footer_s != ""
	menu_footer_lbl.text = footer_s
	menu_footer_lbl.add_theme_color_override("font_color", dim_col)
	if menu_scroll != null:
		_theme.configure_touch_scroll(menu_scroll)
		if hovered_idx >= 0 and hovered_idx != _last_menu_hovered_idx:
			_last_menu_hovered_idx = hovered_idx
			var target_y := float(hovered_idx) * (row_h + 2.0)
			if target_y < float(menu_scroll.scroll_vertical):
				menu_scroll.scroll_vertical = int(target_y)
			elif target_y + row_h > float(menu_scroll.scroll_vertical) + scroll_h:
				menu_scroll.scroll_vertical = int(maxf(0.0, target_y + row_h - scroll_h))


func _on_menu_row_activated(idx: int) -> void:
	if sim == null or Time.get_ticks_msec() < _menu_guard_until_ms:
		return
	_menu_guard_until_ms = Time.get_ticks_msec() + 200
	if _callbacks.has("suppress_map_tap"):
		_callbacks.suppress_map_tap.call(240)
	sim.activate_menu_item(idx)
	if _callbacks.has("refresh_now"):
		_callbacks.refresh_now.call()


func _refresh_inventory(vp: Vector2, _bg_col: Color, _hi_col: Color) -> void:
	# Legacy floating text inventory window retired, always redirect into the Keep-Open Inventory Drawer.
	if inv_panel != null:
		inv_panel.visible = false
	if inv_drag_bar != null:
		inv_drag_bar.visible = false
	var inv_raw: String = sim.inventory_panel_json(vp.x, vp.y)
	if inv_raw == _last_inv_key:
		return
	_last_inv_key = inv_raw
	var inv: Dictionary = _parse_json_dict(inv_raw)
	if bool(inv.get("active", false)):
		sim.trigger_ui_action("cancel")
		if _callbacks.has("toolbar_action"):
			_callbacks.toolbar_action.call("inventory_open")


func _on_inv_row_activated(row_idx: int) -> void:
	if sim == null or Time.get_ticks_msec() < _menu_guard_until_ms:
		return
	_menu_guard_until_ms = Time.get_ticks_msec() + 200
	if _callbacks.has("suppress_map_tap"):
		_callbacks.suppress_map_tap.call(240)
	sim.activate_inventory_row(row_idx)
	if _callbacks.has("refresh_now"):
		_callbacks.refresh_now.call()


func _refresh_profile(_bg_col: Color, _panel_col: Color, _text_col: Color, _hi_col: Color, _dim_col: Color) -> void:
	# Phase 5 (`v0.5.30`): CharacterProfileUI replaces the legacy text profile_panel.
	profile_panel.visible = false
	last_profile_title = ""
	last_profile_tab = -1


func set_cached_crime_hud_raw(raw: String) -> void:
	_cached_crime_hud_raw = raw


func _exit_tree() -> void:
	cleanup_refs()


func cleanup_refs() -> void:
	set_process(false)
	if tutorial_hud_ctrl != null:
		tutorial_hud_ctrl.cleanup_refs()
		tutorial_hud_ctrl = null
	tutorial_banner_panel = null
	smart_tip_panel = null
	if atlas_comp_ctrl != null:
		if atlas_comp_ctrl.world_atlas_overlay != null:
			atlas_comp_ctrl.world_atlas_overlay.owner_ctrl = null
		if atlas_comp_ctrl.world_atlas_minimap_inset != null:
			atlas_comp_ctrl.world_atlas_minimap_inset.owner_ctrl = null
		atlas_comp_ctrl._world_atlas_cache.clear()
		atlas_comp_ctrl._host = null
		atlas_comp_ctrl = null
	if save_mgr_ctrl != null:
		save_mgr_ctrl._host = null
		save_mgr_ctrl = null
	if hud_portrait_rect != null:
		hud_portrait_rect.texture = null
	if atlas_rect != null:
		atlas_rect.texture = null
	if profile_portrait != null:
		profile_portrait.texture = null
	_hud_portrait_cache.clear()
	_atlas_cache.clear()
	_profile_portrait_cache.clear()
	_panel_offsets.clear()
	_last_pending_tap.clear()
	_callbacks.clear()


func _refresh_phase3_hud_badges() -> void:
	if sim == null or hud_companions_row == null:
		return
	var raw: String = sim.hud_phase3_status_json()
	var craw: String = _cached_crime_hud_raw if _cached_crime_hud_raw != "" else sim.crime_hud_json()
	_cached_crime_hud_raw = ""
	var combo_key := raw + "|" + craw
	if combo_key == _last_phase3_hud_key:
		return
	_last_phase3_hud_key = combo_key
	for c in hud_companions_row.get_children():
		hud_companions_row.remove_child(c)
		c.queue_free()
	var cd: Dictionary = _parse_json_dict(craw)
	var alv := int(cd.get("alert_level", 0))
	if alv > 0:
		var ab: Button = _theme.make_button("%s Lv.%d %s" % [str(cd.get("alert_badge", "?")), alv, str(cd.get("alert_label", ""))], 9, alv >= 2)
		ab.focus_mode = Control.FOCUS_NONE
		ab.add_theme_color_override("font_color", Color("#f07f73") if alv >= 2 else Color("#e6c36a"))
		ab.pressed.connect(func() -> void: _callbacks.toolbar_action.call("crime_open"))
		hud_companions_row.add_child(ab)
	if bool(cd.get("in_brig", false)):
		var bb: Button = _theme.make_button("[Brig] (%dd)" % int(cd.get("sentence_days", 2)), 9, true)
		bb.focus_mode = Control.FOCUS_NONE
		bb.pressed.connect(func() -> void: _callbacks.toolbar_action.call("crime_brig"))
		hud_companions_row.add_child(bb)
	var d: Dictionary = _parse_json_dict(raw)
	if bool(d.get("in_diyu_trial", false)):
		var db: Button = _theme.make_button("⚔ DIYU HALL %d/3" % int(d.get("diyu_stage", 1)), 9, true)
		db.focus_mode = Control.FOCUS_NONE
		db.pressed.connect(func() -> void: _callbacks.toolbar_action.call("companions_open"))
		hud_companions_row.add_child(db)
	var chill := int(d.get("yin_chilled_turns", 0))
	if chill > 0:
		var cl: Label = _theme.make_label(9)
		cl.text = "❄ Yin-Chilled (%dt)" % chill
		cl.autowrap_mode = TextServer.AUTOWRAP_OFF
		cl.add_theme_color_override("font_color", Color("#76f2d8"))
		hud_companions_row.add_child(cl)
	var qm_v: Variant = d.get("qi_mishap", null)
	if qm_v is Dictionary:
		var rev_t := int(qm_v.get("reversed_turns", 0))
		if rev_t > 0:
			var rb: Button = _theme.make_button("⇄ Reversed (%dt +35%% Art)" % rev_t, 9, false)
			rb.focus_mode = Control.FOCUS_NONE
			rb.tooltip_text = "Reversed Meridians: inverted movement steps, +35% technique power. Click to open Profile & purge."
			rb.add_theme_color_override("font_color", Color("#ff85c0"))
			rb.pressed.connect(func() -> void: _callbacks.toolbar_action.call("profile"))
			hud_companions_row.add_child(rb)
		var leak_t := int(qm_v.get("leaky_sword_turns", 0))
		if leak_t > 0:
			var lb: Button = _theme.make_button("✦ Leaky Sword-Qi (%dt)" % leak_t, 9, false)
			lb.focus_mode = Control.FOCUS_NONE
			lb.tooltip_text = "Leaky Sword-Qi: stray beams slice walls or bystanders. Click to open Profile & purge."
			lb.add_theme_color_override("font_color", Color("#f2b45a"))
			lb.pressed.connect(func() -> void: _callbacks.toolbar_action.call("profile"))
			hud_companions_row.add_child(lb)
	var ad_v: Variant = d.get("active_duel", null)
	if ad_v is Dictionary:
		var foul := bool(ad_v.get("foul", false))
		var d_txt := "⚔ %s: %s (%d/%d)%s" % [
			str(ad_v.get("label", "Honor Duel")),
			str(ad_v.get("opponent_name", "Rival")),
			int(ad_v.get("opponent_hp", 0)),
			int(ad_v.get("opponent_max_hp", 1)),
			" [FOUL]" if foul else "",
		]
		var db_duel: Button = _theme.make_button(d_txt, 9, true)
		db_duel.focus_mode = Control.FOCUS_NONE
		db_duel.tooltip_text = "Active 1v1 Honor Duel. Click to open Honor Duels & Almanac."
		db_duel.add_theme_color_override("font_color", Color("#f07f73") if foul else Color("#f2d891"))
		db_duel.pressed.connect(func() -> void: _callbacks.toolbar_action.call("almanac_hub"))
		hud_companions_row.add_child(db_duel)
	else:
		var pa_v: Variant = d.get("duel_pact_alert", null)
		if pa_v is Dictionary:
			var overdue := bool(pa_v.get("overdue", false))
			var due_txt := "OVERDUE" if overdue else "%dd left" % int(pa_v.get("days_left", 0))
			var pb: Button = _theme.make_button("⚔ 3-Yr Pact: %s (%s)" % [str(pa_v.get("rival_name", "Rival")), due_txt], 9, overdue)
			pb.focus_mode = Control.FOCUS_NONE
			pb.tooltip_text = "Three-Year Duel Pact pending. Click to open Honor Duels & Almanac."
			pb.add_theme_color_override("font_color", Color("#f07f73") if overdue else Color("#f2c86b"))
			pb.pressed.connect(func() -> void: _callbacks.toolbar_action.call("almanac_hub"))
			hud_companions_row.add_child(pb)
	for raw_c in d.get("companions", []):
		if not (raw_c is Dictionary):
			continue
		var cinfo: Dictionary = raw_c
		var csid := int(cinfo.get("sid", 0))
		var cb: Button = _theme.make_button("%s %d/%d [%s]" % [str(cinfo.get("name", "")), int(cinfo.get("hp", 0)), int(cinfo.get("max_hp", 1)), str(cinfo.get("doc", "Guard"))], 9, false)
		cb.focus_mode = Control.FOCUS_NONE
		cb.pressed.connect(func() -> void: _callbacks.toolbar_action.call("companions_open:%d" % csid))
		hud_companions_row.add_child(cb)


func _refresh_end_screen(bg_col: Color, text_col: Color, dim_col: Color) -> void:
	var end_raw: String = sim.end_screen_json()
	var e_key := "%s|%s|%s|%s" % [end_raw, str(bg_col), str(text_col), str(dim_col)]
	if e_key == _last_end_key:
		return
	_last_end_key = e_key
	var e: Dictionary = _parse_json_dict(end_raw)
	# Death Continuity UI replaces legacy YOU HAVE DIED panel; keep end_panel strictly for victory!
	if not bool(e.get("active", false)) or str(e.get("title", "")) == "YOU HAVE DIED":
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
	if title_s.begins_with("Rootless Ti Xiu"):
		modal_panel.visible = false
		if sim != null:
			sim.trigger_ui_action("cancel")
		if _callbacks.has("toolbar_action"):
			_callbacks.toolbar_action.call("cultivation_body")
		return
	if title_s.begins_with("Jianghu Quest Log"):
		modal_panel.visible = false
		if sim != null:
			sim.trigger_ui_action("cancel")
		if _callbacks.has("toolbar_action"):
			_callbacks.toolbar_action.call("quests")
		return
	if title_s.begins_with("Legends Encyclopedia"):
		modal_panel.visible = false
		if sim != null:
			sim.trigger_ui_action("cancel")
		if _callbacks.has("toolbar_action"):
			_callbacks.toolbar_action.call("chronicles_open")
		return
	if title_s.begins_with("Mod Load & Validation Report"):
		modal_panel.visible = false
		if sim != null:
			sim.trigger_ui_action("cancel")
		if _callbacks.has("toolbar_action"):
			_callbacks.toolbar_action.call("mod_manager")
		return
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
		if sim != null:
			sim.trigger_ui_action("cancel")
		open_compendium(8, "")
		return
	if world_atlas_panel != null:
		world_atlas_panel.visible = false
	if compendium_panel != null:
		compendium_panel.visible = false
		if compendium_search != null:
			compendium_search.release_focus()
	modal_panel.visible = true
	modal_panel.move_to_front()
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
	modal_title.text = _theme.with_drag_grip(title_s)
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


func _refresh_world_atlas_modal(title_s: String) -> void:
	if atlas_comp_ctrl != null:
		atlas_comp_ctrl.refresh_world_atlas(title_s)


func _process(delta: float) -> void:
	if tutorial_hud_ctrl == null:
		set_process(false)
		return
	tutorial_hud_ctrl.tick_pulse(delta)


func get_tutorial_target() -> Dictionary:
	return tutorial_hud_ctrl.get_tutorial_target() if tutorial_hud_ctrl != null else {}


func get_pending_tap() -> Dictionary:
	return _last_pending_tap


func _pin_hotbar_bottom(sb_val: float) -> void:
	if hotbar_panel == null or hvbox_ref == null:
		return
	var hb_h := maxf(36.0, hvbox_ref.get_combined_minimum_size().y + 14.0)
	hotbar_panel.offset_bottom = -sb_val
	hotbar_panel.offset_top = -sb_val - hb_h


func _fit_tutorial_banner(vp: Vector2) -> void:
	if tutorial_hud_ctrl != null:
		tutorial_hud_ctrl.fit_banner(vp)


func _sync_tutorial_minimized_state() -> void:
	if tutorial_hud_ctrl != null:
		tutorial_hud_ctrl.sync_minimized_state()


func _refresh_tutorial_banner(bg_col: Color, panel_col: Color, hi_col: Color, text_col: Color, dim_col: Color) -> void:
	if tutorial_hud_ctrl != null:
		tutorial_hud_ctrl.refresh_banner(bg_col, panel_col, hi_col, text_col, dim_col)


func open_save_manager(p_mods_dir: String, is_playing: bool) -> void:
	if save_mgr_ctrl != null:
		save_mgr_ctrl.open_modal(p_mods_dir, is_playing)


func close_save_manager() -> void:
	if save_mgr_ctrl != null:
		save_mgr_ctrl.close_modal()


func _refresh_save_manager() -> void:
	if save_mgr_ctrl != null:
		save_mgr_ctrl.refresh()


func open_compendium(cat := 0, query := "") -> void:
	if atlas_comp_ctrl != null:
		atlas_comp_ctrl.open_compendium(cat, query)


func _refresh_compendium() -> void:
	if atlas_comp_ctrl != null:
		atlas_comp_ctrl.refresh_compendium()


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
	lbl.text = theme.with_drag_grip(title_text)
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


func is_atlas_two_tap_confirm() -> bool:
	return touch_hud_active and touch_tap_mode == 1


func has_open_floating_menu() -> bool:
	return menu_panel != null and menu_panel.visible


func _on_hud_portrait_input(ev: InputEvent) -> void:
	if _callbacks.is_empty():
		return
	if ev is InputEventScreenTouch and ev.index == 0:
		if ev.pressed:
			_portrait_press_pos = ev.position
			_portrait_has_press = true
		elif _portrait_has_press:
			_portrait_has_press = false
			if ev.position.distance_to(_portrait_press_pos) < 20.0:
				if _callbacks.has("suppress_map_tap"):
					_callbacks.suppress_map_tap.call(240)
				_callbacks.toolbar_action.call("profile")
		get_viewport().set_input_as_handled()
	elif ev is InputEventMouseButton and ev.pressed and ev.button_index == MOUSE_BUTTON_LEFT and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
		_callbacks.toolbar_action.call("profile")
		get_viewport().set_input_as_handled()


func _on_floating_rust_panel_input(ev: InputEvent) -> void:
	if ev is InputEventScreenTouch or ev is InputEventScreenDrag:
		get_viewport().set_input_as_handled()
	elif ev is InputEventMouseButton and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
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
			if target_panel != null and not key.begins_with("hud_"):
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


func set_sect_commander_hud(commanding: bool) -> void:
	if top_panel != null:
		top_panel.visible = not commanding
	if hotbar_panel != null:
		hotbar_panel.visible = not commanding
