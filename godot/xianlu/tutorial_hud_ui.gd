extends RefCounted
## Tutorial Banner, Smart Dao Tips card, and pulsing HUD target indicator extracted from status_modal_ui.gd.

var _host

var tutorial_banner_panel: PanelContainer
var tut_vbox: VBoxContainer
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
var tut_skip_btn: Button
var tut_replay_btn: Button
var tut_banner_minimized := false

var smart_tip_panel: PanelContainer
var smart_tip_title_lbl: Label
var smart_tip_body_lbl: Label
var _active_jit_tip: Dictionary = {}

var _tut_studio_docked := false
var _tut_docked_mob := false
var _heavy_overlay_open := false
var _tut_hdr_full := ""
var _tut_obj_full := ""
var _last_tut_target := {}
var _pulsed_hud_action := ""
var _pulse_time := 0.0
var _last_tut_key := ""


func build_tutorial_banner(host, theme) -> PanelContainer:
	_host = host
	tutorial_banner_panel = theme.make_panel(8, true)
	tutorial_banner_panel.z_as_relative = false
	tutorial_banner_panel.z_index = 10
	tutorial_banner_panel.visible = false
	tutorial_banner_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	tutorial_banner_panel.offset_left = 420
	tutorial_banner_panel.anchor_right = 1.0
	tutorial_banner_panel.offset_right = -236
	tutorial_banner_panel.offset_top = 12
	host.add_child(tutorial_banner_panel)

	var vbox := VBoxContainer.new()
	vbox.mouse_filter = Control.MOUSE_FILTER_IGNORE
	vbox.add_theme_constant_override("separation", 4)
	tutorial_banner_panel.add_child(vbox)
	tut_vbox = vbox

	tut_drag_hdr = HBoxContainer.new()
	tut_drag_hdr.add_theme_constant_override("separation", 6)
	host._bind_panel_drag(tut_drag_hdr, tutorial_banner_panel, "tutorial", false)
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
		sync_minimized_state()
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
		if _host != null and _host.sim != null:
			var cur: Dictionary = _host._parse_json_dict(_host.sim.tutorial_ui_json())
			_host.sim.set_tutorial_safe_practice(not bool(cur.get("safe_practice", true)))
	)
	tut_brow.add_child(tut_safe_btn)

	tut_comp_btn = theme.make_button("Compendium (?)", 11, false)
	tut_comp_btn.focus_mode = Control.FOCUS_NONE
	tut_comp_btn.pressed.connect(func() -> void:
		if _host == null:
			return
		var ch := 0
		if _host.sim != null:
			ch = int(_host._parse_json_dict(_host.sim.tutorial_ui_json()).get("chapter", 0))
		var ch_cat := ch
		match ch:
			1: ch_cat = 1
			2: ch_cat = 2
			3: ch_cat = 3
			4: ch_cat = 4
			5: ch_cat = 5
			6: ch_cat = 4
			7: ch_cat = 2
			8: ch_cat = 1
			9: ch_cat = 1
			10: ch_cat = 6
			11: ch_cat = 2
			12: ch_cat = 3
			13: ch_cat = 5
			14: ch_cat = 5
			15: ch_cat = 5
			16: ch_cat = 6
			17: ch_cat = 6
			18: ch_cat = 5
			_: ch_cat = 0
		_host.open_compendium(ch_cat, "")
	)
	tut_brow.add_child(tut_comp_btn)

	tut_skip_btn = theme.make_button("Skip Step", 11, false)
	tut_skip_btn.focus_mode = Control.FOCUS_NONE
	tut_skip_btn.tooltip_text = "Skip the current step if you already know it."
	tut_skip_btn.pressed.connect(func() -> void:
		if _host != null and _host.sim != null:
			_host.sim.skip_tutorial_step()
	)
	tut_brow.add_child(tut_skip_btn)

	tut_replay_btn = theme.make_button("Replay", 11, false)
	tut_replay_btn.focus_mode = Control.FOCUS_NONE
	tut_replay_btn.tooltip_text = "Reset this Academy chamber and replay from Step 1."
	tut_replay_btn.pressed.connect(func() -> void:
		if _host != null and _host.sim != null:
			_host.sim.replay_tutorial_chapter()
	)
	tut_brow.add_child(tut_replay_btn)

	tut_continue_btn = theme.make_button("Continue in Full World", 11, true)
	tut_continue_btn.focus_mode = Control.FOCUS_NONE
	tut_continue_btn.visible = false
	tut_continue_btn.pressed.connect(func() -> void:
		if _host != null and _host.sim != null:
			_host.sim.continue_tutorial_in_sandbox()
	)
	tut_brow.add_child(tut_continue_btn)

	tut_academy_btn = theme.make_button("Academy", 11, false)
	tut_academy_btn.focus_mode = Control.FOCUS_NONE
	tut_academy_btn.pressed.connect(func() -> void:
		if _host == null:
			return
		var ch := 1
		if _host.sim != null:
			ch = int(_host._parse_json_dict(_host.sim.tutorial_ui_json()).get("chapter", 1))
		if _host._callbacks.has("open_tutorials"):
			_host._callbacks.open_tutorials.call(ch)
	)
	tut_brow.add_child(tut_academy_btn)
	return tutorial_banner_panel


func build_smart_tip_card(host, theme) -> PanelContainer:
	_host = host
	smart_tip_panel = theme.make_panel(10, true)
	smart_tip_panel.z_index = 12
	smart_tip_panel.visible = false
	smart_tip_panel.offset_left = 12
	smart_tip_panel.offset_top = 112
	smart_tip_panel.offset_right = 368
	smart_tip_panel.offset_bottom = 248
	host.add_child(smart_tip_panel)

	var vb := VBoxContainer.new()
	vb.add_theme_constant_override("separation", 5)
	smart_tip_panel.add_child(vb)

	smart_tip_title_lbl = theme.make_label(12)
	smart_tip_title_lbl.add_theme_color_override("font_color", Color.html("#f2d06b"))
	smart_tip_title_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	vb.add_child(smart_tip_title_lbl)

	smart_tip_body_lbl = theme.make_label(11)
	smart_tip_body_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	vb.add_child(smart_tip_body_lbl)

	var brow := HFlowContainer.new()
	brow.add_theme_constant_override("h_separation", 6)
	brow.add_theme_constant_override("v_separation", 4)
	vb.add_child(brow)

	var read_btn: Button = theme.make_button("Read More (?)", 10, true)
	read_btn.focus_mode = Control.FOCUS_NONE
	read_btn.pressed.connect(func() -> void:
		if _host == null:
			return
		var cat := int(_active_jit_tip.get("compendium_cat", 0))
		var q := str(_active_jit_tip.get("compendium_query", ""))
		_host.open_compendium(cat, q)
	)
	brow.add_child(read_btn)

	var got_btn: Button = theme.make_button("Got It", 10, false)
	got_btn.focus_mode = Control.FOCUS_NONE
	got_btn.pressed.connect(func() -> void:
		if _host == null:
			return
		var tid := str(_active_jit_tip.get("id", ""))
		if _host.sim != null and tid != "":
			_host.sim.dismiss_jit_tip(tid)
		if _host._callbacks.has("dismiss_jit_tip"):
			_host._callbacks.dismiss_jit_tip.call(tid)
		_active_jit_tip = {}
		if smart_tip_panel != null:
			smart_tip_panel.visible = false
	)
	brow.add_child(got_btn)

	var off_btn: Button = theme.make_button("Disable Tips", 10, false)
	off_btn.focus_mode = Control.FOCUS_NONE
	off_btn.pressed.connect(func() -> void:
		if _host == null:
			return
		if _host._callbacks.has("disable_smart_dao_tips"):
			_host._callbacks.disable_smart_dao_tips.call()
		_active_jit_tip = {}
		if smart_tip_panel != null:
			smart_tip_panel.visible = false
	)
	brow.add_child(off_btn)
	return smart_tip_panel


func fit_banner(vp: Vector2) -> void:
	if _host == null or tutorial_banner_panel == null or vp.x <= 10.0 or vp.y <= 10.0:
		return
	var safe: Dictionary = _host._safe_margins(vp)
	var sl := float(safe.get("left", 10.0))
	var sr := float(safe.get("right", 10.0))
	var st := float(safe.get("top", 10.0))
	if _tut_studio_docked:
		var is_mob_h := vp.y < 520.0
		if is_mob_h != _tut_docked_mob:
			_tut_docked_mob = is_mob_h
			sync_minimized_state()
			return
		var sw := clampf(vp.x - sl - sr - (12.0 if is_mob_h else 24.0), 280.0, 760.0 if is_mob_h else 720.0)
		var sx := (vp.x - sw) * 0.5
		tutorial_banner_panel.anchor_left = 0.0
		tutorial_banner_panel.anchor_right = 0.0
		tutorial_banner_panel.anchor_top = 0.0
		tutorial_banner_panel.anchor_bottom = 0.0
		tutorial_banner_panel.offset_left = sx
		tutorial_banner_panel.offset_right = sx + sw
		tutorial_banner_panel.offset_top = 2.0
		tutorial_banner_panel.offset_bottom = 30.0 if is_mob_h else 52.0
		return
	var plaque_w := 246.0 if vp.x < 760.0 else (284.0 if _host._is_compact_vp else 396.0)
	var atlas_w := 136.0 if vp.x < 760.0 else (156.0 if _host._is_compact_vp else 224.0)
	var left_edge := sl + plaque_w + 8.0
	var right_edge := vp.x - sr - (atlas_w + 8.0 if _host.show_minimap_pref else 0.0)
	var avail_w := maxf(240.0, right_edge - left_edge)
	var tut_w := clampf(avail_w, 240.0, 520.0)
	var base_left := left_edge + maxf(0.0, (avail_w - tut_w) * 0.5)
	if tut_obj_lbl != null:
		tut_obj_lbl.custom_minimum_size = Vector2(maxf(180.0, tut_w - 24.0), 0.0)
	if tut_tip_lbl != null:
		tut_tip_lbl.custom_minimum_size = Vector2(maxf(180.0, tut_w - 24.0), 0.0)
	var fit_h := 38.0
	if tut_banner_minimized:
		if tut_drag_hdr != null:
			fit_h = maxf(34.0, tut_drag_hdr.get_combined_minimum_size().y + 14.0)
	elif tut_vbox != null:
		fit_h = clampf(tut_vbox.get_combined_minimum_size().y + 18.0, 84.0, vp.y * 0.40)
	tutorial_banner_panel.anchor_left = 0.0
	tutorial_banner_panel.anchor_right = 0.0
	tutorial_banner_panel.anchor_top = 0.0
	tutorial_banner_panel.anchor_bottom = 0.0
	tutorial_banner_panel.offset_left = base_left
	tutorial_banner_panel.offset_right = base_left + tut_w
	tutorial_banner_panel.offset_top = st
	tutorial_banner_panel.offset_bottom = st + fit_h
	_host._apply_panel_drag_offset(tutorial_banner_panel, "tutorial", vp, true)


func sync_minimized_state() -> void:
	if _host == null:
		return
	var vp: Vector2 = _host.get_viewport_rect().size
	var compact := tut_banner_minimized or _tut_studio_docked
	var docked_mob := _tut_studio_docked and vp.y < 520.0
	_tut_docked_mob = docked_mob
	if tut_collapse_btn != null:
		tut_collapse_btn.text = "▸" if compact else "▾"
		tut_collapse_btn.visible = not docked_mob
	if tutorial_banner_panel != null:
		var sb := tutorial_banner_panel.get_theme_stylebox("panel")
		if sb is StyleBoxFlat:
			var pad_v := 3.0 if docked_mob else 8.0
			(sb as StyleBoxFlat).content_margin_top = pad_v
			(sb as StyleBoxFlat).content_margin_bottom = pad_v
	if tut_vbox != null:
		tut_vbox.alignment = BoxContainer.ALIGNMENT_CENTER if docked_mob else BoxContainer.ALIGNMENT_BEGIN
	if tut_drag_hdr != null:
		tut_drag_hdr.custom_minimum_size = Vector2(0, 20) if docked_mob else Vector2.ZERO
	if tut_hdr_lbl != null:
		if docked_mob:
			var hdr_src := _tut_hdr_full if _tut_hdr_full != "" else tut_hdr_lbl.text
			var step_tag := hdr_src.get_slice("·", 1).strip_edges() if hdr_src.contains("·") else hdr_src
			tut_hdr_lbl.text = "%s  |  %s" % [step_tag, _tut_obj_full] if _tut_obj_full != "" else hdr_src
			tut_hdr_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
			tut_hdr_lbl.custom_minimum_size = Vector2(0, 18)
			tut_hdr_lbl.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
			tut_hdr_lbl.clip_text = true
			tut_hdr_lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
			tut_hdr_lbl.add_theme_font_size_override("font_size", 11)
			if _host._theme != null:
				tut_hdr_lbl.add_theme_color_override("font_color", _host._theme.role("ui_highlight"))
		else:
			if _tut_hdr_full != "":
				tut_hdr_lbl.text = _tut_hdr_full
			tut_hdr_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			tut_hdr_lbl.custom_minimum_size = Vector2.ZERO
			tut_hdr_lbl.clip_text = false
			tut_hdr_lbl.text_overrun_behavior = TextServer.OVERRUN_NO_TRIMMING
			tut_hdr_lbl.add_theme_font_size_override("font_size", 13)
			if _host._theme != null:
				tut_hdr_lbl.add_theme_color_override("font_color", _host._theme.role("ui_text_dim"))
	if tut_obj_lbl != null:
		tut_obj_lbl.visible = not tut_banner_minimized and not docked_mob
	if tut_tip_lbl != null:
		tut_tip_lbl.visible = not compact
	if tut_brow != null:
		tut_brow.visible = not compact
	fit_banner(vp)
	_host.call_deferred("_fit_tutorial_banner", vp)


func refresh_banner(bg_col: Color, panel_col: Color, hi_col: Color, text_col: Color, dim_col: Color) -> void:
	if _host == null or _host.sim == null or tutorial_banner_panel == null:
		return
	var tut_raw: String = _host.sim.tutorial_ui_json()
	var t_key := "%s|%s|%s|%s|%s|%s" % [tut_raw, str(bg_col), str(panel_col), str(hi_col), str(text_col), str(dim_col)]
	if t_key == _last_tut_key:
		return
	_last_tut_key = t_key
	var t: Dictionary = _host._parse_json_dict(tut_raw)
	var active := bool(t.get("active", false))
	var jit_v: Variant = t.get("jit_tip", null)
	if jit_v is Dictionary and not active:
		_active_jit_tip = jit_v
		if smart_tip_panel != null:
			smart_tip_title_lbl.text = "Smart Dao Tip: %s" % str(jit_v.get("title", ""))
			smart_tip_body_lbl.text = str(jit_v.get("body", ""))
	else:
		_active_jit_tip = {}
		if smart_tip_panel != null:
			smart_tip_panel.visible = false
	tutorial_banner_panel.visible = active
	if not active:
		var has_trial_tile := bool(t.get("has_target_tile", false))
		_last_tut_target = {
			"active": has_trial_tile,
			"x": int(t.get("target_x", 0)),
			"y": int(t.get("target_y", 0)),
			"label": str(t.get("target_tile_label", "")),
		} if has_trial_tile else {}
		if _pulsed_hud_action != "":
			clear_pulse()
		else:
			_host.set_process(false)
		return

	var ch := int(t.get("chapter", 1))
	var completed := bool(t.get("completed", false))
	if completed and _host._callbacks.has("mark_tutorial_completed"):
		_host._callbacks.mark_tutorial_completed.call(ch)

	var theme = _host._theme
	theme.set_panel_bg(tutorial_banner_panel, panel_col, hi_col)
	_tut_hdr_full = theme.with_drag_grip("%s · %s" % [str(t.get("chapter_title", "Tutorial")), str(t.get("step_title", ""))])
	_tut_obj_full = "Objective: %s" % str(t.get("objective", ""))
	tut_hdr_lbl.text = _tut_hdr_full
	tut_hdr_lbl.add_theme_color_override("font_color", dim_col)
	tut_obj_lbl.text = _tut_obj_full
	tut_obj_lbl.add_theme_color_override("font_color", hi_col)
	tut_tip_lbl.text = str(t.get("worked_example", ""))
	tut_tip_lbl.add_theme_color_override("font_color", text_col)

	var sp_on := bool(t.get("safe_practice", true))
	tut_safe_btn.text = "Safe Practice: ON" if sp_on else "Safe Practice: OFF"
	theme.restyle_button(tut_safe_btn, bg_col, panel_col, hi_col, text_col, dim_col, sp_on, 11)
	theme.restyle_button(tut_comp_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)
	var is_academy := bool(t.get("academy_mode", false))
	if not is_academy:
		tut_continue_btn.visible = true
		tut_continue_btn.text = "Finish & Close" if completed else "Dismiss"
		tut_continue_btn.tooltip_text = "End the Guided Journey and play freely with Smart Dao Tips."
	else:
		tut_continue_btn.visible = completed and bool(t.get("can_continue_sandbox", false))
		tut_continue_btn.text = "Continue in Full World"
		tut_continue_btn.tooltip_text = ""
	theme.restyle_button(tut_continue_btn, bg_col, panel_col, hi_col, text_col, dim_col, completed or not is_academy, 11)
	if tut_skip_btn != null:
		tut_skip_btn.visible = not completed
		theme.restyle_button(tut_skip_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)
	if tut_replay_btn != null:
		tut_replay_btn.visible = is_academy
		theme.restyle_button(tut_replay_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)
	theme.restyle_button(tut_academy_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)
	if tut_collapse_btn != null:
		theme.restyle_button(tut_collapse_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)
	sync_minimized_state()

	var has_tile := bool(t.get("has_target_tile", false)) and not completed
	_last_tut_target = {
		"active": has_tile,
		"x": int(t.get("target_x", 0)),
		"y": int(t.get("target_y", 0)),
		"label": str(t.get("target_tile_label", "")),
	}
	var hud_act := "" if completed else str(t.get("target_hud_action", ""))
	if completed or hud_act == "":
		clear_pulse()
	else:
		if hud_act != _pulsed_hud_action:
			_pulsed_hud_action = hud_act
			_reset_pulse_modulates()
		_host.set_process(not _heavy_overlay_open and tutorial_banner_panel.visible)


func update_overlay_state(heavy_overlay: bool, tips_on: bool) -> void:
	_heavy_overlay_open = heavy_overlay
	if heavy_overlay:
		_reset_pulse_modulates()
		if _host != null:
			_host.set_process(false)
	elif _pulsed_hud_action != "" and tutorial_banner_panel != null and tutorial_banner_panel.visible:
		if _host != null:
			_host.set_process(true)
	if tutorial_banner_panel != null and tutorial_banner_panel.visible:
		tutorial_banner_panel.modulate.a = 1.0
		tutorial_banner_panel.z_index = 46 if heavy_overlay else 10
		if _tut_studio_docked != heavy_overlay:
			_tut_studio_docked = heavy_overlay
			sync_minimized_state()
	if smart_tip_panel != null:
		smart_tip_panel.visible = tips_on and not heavy_overlay and not _active_jit_tip.is_empty() and (tutorial_banner_panel == null or not tutorial_banner_panel.visible)


func tick_pulse(delta: float) -> void:
	if _host == null or _heavy_overlay_open or _pulsed_hud_action == "" or tutorial_banner_panel == null or not tutorial_banner_panel.visible:
		if _heavy_overlay_open:
			_reset_pulse_modulates()
		if _host != null:
			_host.set_process(false)
		return
	_pulse_time += delta
	var w := 0.5 + 0.5 * sin(_pulse_time * 6.5)
	var pulse_col := Color(1.0, 0.85, 0.35).lerp(Color(1.0, 1.0, 0.88), w)
	var target_pulse := _pulsed_hud_action
	match _pulsed_hud_action:
		"body_soul", "meditate":
			target_pulse = "cultivation"
		"quests":
			target_pulse = "quests_hub"
		"world_atlas", "overworld":
			target_pulse = "map_hub"
		"sect", "diplomacy", "feng_shui_overlay", "architect":
			target_pulse = "sect_hub"
		"family", "natal", "physician", "leaderboards", "nemeses":
			target_pulse = "jianghu_hub"
		"empire", "phenomena", "celestial", "court", "chronicles":
			target_pulse = "world_hub"
		"controls", "save", "save_manager", "settings", "title":
			target_pulse = "system_hub"
	var found_visible_btn := false
	for item in _host.toolbar_buttons:
		var b: Button = item.btn
		if str(item.get("action", "")) == target_pulse:
			if _host.drawer_expanded and _host.drawer_cat_idx != 4 and int(item.get("cat", 0)) != _host.drawer_cat_idx:
				_host.drawer_cat_idx = int(item.get("cat", 0))
				_host.apply_layout(_host.get_viewport().get_visible_rect().size)
			b.modulate = pulse_col
			if _host.drawer_expanded:
				found_visible_btn = true
		else:
			b.modulate = Color.WHITE
	for qd in _host.pinned_quick_btns:
		var qb := qd.btn as Button
		if qb.visible and str(qd.get("action", "")) == target_pulse:
			qb.modulate = pulse_col
			found_visible_btn = true
		else:
			qb.modulate = Color.WHITE
	if _host.drawer_toggle_btn != null:
		var pulse_drawer: bool = (not found_visible_btn) and (target_pulse != "hotbar_1") and (not bool(_host.drawer_expanded))
		_host.drawer_toggle_btn.modulate = pulse_col if pulse_drawer else Color.WHITE
	if _host.hotbar_btns.size() > 0:
		_host.hotbar_btns[0].modulate = pulse_col if target_pulse == "hotbar_1" else Color.WHITE


func _reset_pulse_modulates() -> void:
	if _host == null:
		return
	for item in _host.toolbar_buttons:
		if item.btn != null:
			(item.btn as Button).modulate = Color.WHITE
	for qd in _host.pinned_quick_btns:
		if qd.btn != null:
			(qd.btn as Button).modulate = Color.WHITE
	if _host.drawer_toggle_btn != null:
		_host.drawer_toggle_btn.modulate = Color.WHITE
	if _host.hotbar_btns.size() > 0 and _host.hotbar_btns[0] != null:
		_host.hotbar_btns[0].modulate = Color.WHITE


func clear_pulse() -> void:
	_pulsed_hud_action = ""
	_pulse_time = 0.0
	_reset_pulse_modulates()
	if _host != null:
		_host.set_process(false)


func hide_all() -> void:
	_last_tut_key = ""
	if tutorial_banner_panel != null:
		tutorial_banner_panel.visible = false
	if smart_tip_panel != null:
		smart_tip_panel.visible = false
	_last_tut_target = {}
	clear_pulse()


func invalidate_cache() -> void:
	_last_tut_key = ""


func retheme(bg_col: Color, panel_col: Color, hi_col: Color, text_col: Color, dim_col: Color) -> void:
	_last_tut_key = ""
	if _host != null and _host._theme != null and tut_collapse_btn != null:
		_host._theme.restyle_button(tut_collapse_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 11)


func get_tutorial_target() -> Dictionary:
	return _last_tut_target


func cleanup_refs() -> void:
	_pulsed_hud_action = ""
	_pulse_time = 0.0
	_heavy_overlay_open = false
	_active_jit_tip.clear()
	_last_tut_target.clear()
	_last_tut_key = ""
	_tut_hdr_full = ""
	_tut_obj_full = ""
	tutorial_banner_panel = null
	tut_vbox = null
	tut_drag_hdr = null
	tut_hdr_lbl = null
	tut_collapse_btn = null
	tut_obj_lbl = null
	tut_tip_lbl = null
	tut_brow = null
	tut_safe_btn = null
	tut_comp_btn = null
	tut_continue_btn = null
	tut_academy_btn = null
	tut_skip_btn = null
	tut_replay_btn = null
	smart_tip_panel = null
	smart_tip_title_lbl = null
	smart_tip_body_lbl = null
	_host = null
