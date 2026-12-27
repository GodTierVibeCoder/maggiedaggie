extends Control
class_name CultivationStudioUI
## Unified Split-Pane Three-Paths Cultivation Studio (`v0.5.12`):
##   - Qi & 14 Meridians (88x104 Seated Lotus Daoist Scroll + Chunked Meditation)
##   - Body / Ti Xiu (88x104 Martial Vajra Body-Crucible Scroll + 500kg Shackles + Chunked Training)
##   - Soul & Mind-Sea (88x104 Shihai Astral Yin-Soul Lotus Scroll + Blades + Chunked Contemplation)
##   - Scriptures & Arts (Carried Manuals, Slotted Techniques & Custom Dao Arts)
## Plus Option B Landscape Split-Seal Breakthrough & Sect Induction Ceremony Popup (`z_index = 48`).

signal action_performed(res: Dictionary)
signal custom_arts_requested()
signal compendium_requested(cat: int, query: String)
signal closed()


const ThreePathsScrollScript = preload("res://three_paths_scroll_ui.gd")
const CeremonyScenePopupScript = preload("res://ceremony_scene_popup_ui.gd")
const WorldDepthCardsScript = preload("res://world_depth_cards.gd")
const SpeciesCardsScript = preload("res://species_studio_cards.gd")

var ui_theme
var sim: XianluSim
var panel: Panel
var root_vbox: VBoxContainer
var title_lbl: Label
var left_col: VBoxContainer
var path_scroll: Control
var node_lbl: Label
var left_bar: ProgressBar
var left_lbl: Label
var tab_row: HFlowContainer
var right_scroll: ScrollContainer
var right_vbox: VBoxContainer
var feedback_panel: PanelContainer
var feedback_lbl: Label

var active_tab := "qi" # "qi" | "body" | "soul" | "arts"
var _tab_buttons: Dictionary = {}
var studio_unlocks := {}
var _last_data: Dictionary = {}
var top_safe_margin: float = 0.0
var sfx_node: Node = null
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1, -1)

# In-tab 5-Layer Modular Custom Dao Art Forge state (Phase 18)
var _forge_kind: String = "martial_strike"
var _forge_delivery: String = "single_strike"
var _forge_dao: String = ""
var _forge_element: String = "auto"
var _forge_payloads: Array[String] = []
var _forge_vows: Array[String] = []
var _forge_power_scale: int = 100
var _forge_bonus_range: int = 0
var _forge_extra_qi: int = 0
var _forge_meridians: Array[String] = []
var _forge_dao_law: String = "balanced"
var _forge_reverse: bool = false
var _forge_vfx_motif: String = "sword_crescent"
var _forge_vfx_color: int = 30
var _forge_callout: String = ""
var _forge_name_text: String = ""
var _forge_name_edit: LineEdit
var _forge_callout_edit: LineEdit
var _forge_btn: Button
var _forge_kind_label_cur: String = "Martial Strike"
var _forge_cost_cur: int = 6
var _forge_name_roll: int = 0
var _forge_edit_art_id: String = ""
var _forge_edit_name: String = ""
var _forge_edit_callout: String = ""
var _forge_confirm_forget_id: String = ""
var _forge_swap_art_id: String = ""
var _forge_swap_old_pid: String = ""
var _forge_fuse_first_id: String = ""
var _forge_teach_art_id: String = ""

const DaoForgeScript = preload("res://dao_forge_ui.gd")

# Option B, Landscape Split-Seal Plaque Ceremony Popup (`z_index = 48`)
var scene_popup: RefCounted
var scene_overlay: ColorRect
var scene_panel: PanelContainer

func setup(p_theme, p_sim: XianluSim) -> void:
	ui_theme = p_theme
	sim = p_sim
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)
	z_index = 40
	visible = false
	_build_ui()
	scene_popup = CeremonyScenePopupScript.new()
	scene_popup.setup(self, ui_theme, func() -> void:
		if panel != null and !panel.visible:
			visible = false
	)
	scene_overlay = scene_popup.scene_overlay
	scene_panel = scene_popup.scene_panel


func _build_ui() -> void:
	panel = ui_theme.make_fixed_panel(10, true, "jade")
	panel.mouse_filter = Control.MOUSE_FILTER_STOP
	panel.clip_contents = true
	panel.visible = false
	add_child(panel)

	root_vbox = VBoxContainer.new()
	root_vbox.anchor_left = 0.0
	root_vbox.anchor_top = 0.0
	root_vbox.anchor_right = 1.0
	root_vbox.anchor_bottom = 1.0
	root_vbox.offset_left = 10.0
	root_vbox.offset_top = 10.0
	root_vbox.offset_right = -10.0
	root_vbox.offset_bottom = -10.0
	root_vbox.add_theme_constant_override("separation", 6)
	panel.add_child(root_vbox)
	var root: VBoxContainer = root_vbox

	var hdr := HBoxContainer.new()
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.gui_input.connect(_on_hdr_input)
	root.add_child(hdr)

	title_lbl = ui_theme.make_label(14)
	title_lbl.text = ui_theme.with_drag_grip("Three-Paths Cultivation Studio")
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	hdr.add_child(title_lbl)

	var help_btn: Button = ui_theme.make_button("?", 11, false, "jade")
	help_btn.tooltip_text = "Open Dao Compendium (Cultivation & Meridians)"
	help_btn.custom_minimum_size = Vector2(28, 0)
	help_btn.pressed.connect(func() -> void: compendium_requested.emit(1, ""))
	hdr.add_child(help_btn)
	var close_btn: Button = ui_theme.make_button("✕ Close", 11, false, "jade")
	close_btn.pressed.connect(func() -> void:
		_release_forge_focus()
		panel.visible = false
		if scene_popup == null or !scene_popup.is_open():
			visible = false
		closed.emit()
	)
	hdr.add_child(close_btn)

	tab_row = HFlowContainer.new()
	tab_row.add_theme_constant_override("h_separation", 4)
	tab_row.add_theme_constant_override("v_separation", 3)
	root.add_child(tab_row)
	for t in [
		["qi", "Qi & Meridians"],
		["body", "Body (Ti Xiu)"],
		["soul", "Soul & Mind-Sea"],
		["arts", "Scriptures & Arts"],
		["species", "Species & Kin"],
	]:
		var tid: String = str(t[0])
		var tb: Button = ui_theme.make_button(str(t[1]), 10, tid == active_tab, "jade")
		tb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		tb.clip_text = true
		tb.pressed.connect(func() -> void:
			_release_forge_focus()
			active_tab = tid
			_last_raw_key = ""
			_clear_feedback()
			_update_tabs()
			refresh()
		)
		tab_row.add_child(tb)
		tb.set_meta("tut_id", "tab:" + tid)
		_tab_buttons[tid] = tb

	# Physical inline status / error alert bar inside the studio window (replaces floating toast!)
	feedback_panel = ui_theme.make_card("jade", 8, 6)
	feedback_panel.visible = false
	root.add_child(feedback_panel)
	feedback_lbl = ui_theme.make_label(10)
	feedback_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	feedback_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	feedback_panel.add_child(feedback_lbl)

	var split := HBoxContainer.new()
	split.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_theme_constant_override("separation", 8)
	root.add_child(split)

	left_col = VBoxContainer.new()
	left_col.size_flags_vertical = Control.SIZE_EXPAND_FILL
	left_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_col.size_flags_stretch_ratio = 0.36
	left_col.add_theme_constant_override("separation", 4)
	split.add_child(left_col)

	path_scroll = ThreePathsScrollScript.new()
	path_scroll.ui_theme_ref = ui_theme
	path_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	path_scroll.custom_minimum_size = Vector2(170, 174)
	path_scroll.node_focused.connect(func(txt: String, status_kind: String) -> void:
		if node_lbl != null:
			node_lbl.text = txt
			var c: Color = Color.html("#8da6ad")
			if status_kind == "healthy":
				c = Color.html("#6ee8c2")
			elif status_kind == "blocked":
				c = Color.html("#f2c85b")
			elif status_kind == "damaged" or status_kind == "severed":
				c = Color.html("#f2795e")
			elif status_kind == "dormant":
				c = Color.html("#a3897f")
			node_lbl.add_theme_color_override("font_color", c)
	)
	left_col.add_child(path_scroll)

	node_lbl = ui_theme.make_label(10)
	node_lbl.text = path_scroll.idle_hint()
	node_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	node_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	node_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	node_lbl.add_theme_color_override("font_color", Color.html("#8da6ad"))
	left_col.add_child(node_lbl)

	left_lbl = ui_theme.make_label(10)
	left_lbl.text = "Tribulation Readiness"
	left_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	left_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	left_col.add_child(left_lbl)

	left_bar = ui_theme.make_bar(Color.html("#35dbae"), 10, "jade")
	left_bar.min_value = 0
	left_bar.max_value = 100
	left_col.add_child(left_bar)

	var rp: PanelContainer = ui_theme.make_card("jade", 8, 8)
	rp.size_flags_vertical = Control.SIZE_EXPAND_FILL
	rp.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rp.size_flags_stretch_ratio = 0.64
	rp.clip_contents = true
	split.add_child(rp)

	right_scroll = ScrollContainer.new()
	right_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(right_scroll)
	rp.add_child(right_scroll)

	right_vbox = VBoxContainer.new()
	right_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_vbox.add_theme_constant_override("separation", 6)
	right_scroll.add_child(right_vbox)

	apply_layout()


func _clear_feedback() -> void:
	if feedback_panel != null:
		feedback_panel.visible = false
	if feedback_lbl != null:
		feedback_lbl.text = ""


func _show_feedback(msg: String, ok: bool) -> void:
	if feedback_panel == null or feedback_lbl == null:
		return
	var trimmed := msg.strip_edges()
	if trimmed.is_empty():
		_clear_feedback()
		return
	feedback_panel.visible = true
	if ok:
		ui_theme.set_panel_bg(feedback_panel, Color.html("#0e201f"), Color.html("#2b6359"))
		feedback_lbl.text = "✓ " + trimmed
		feedback_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8"))
	else:
		ui_theme.set_panel_bg(feedback_panel, Color.html("#2b1514"), Color.html("#eb5e3c"))
		feedback_lbl.text = "⚠ " + trimmed
		feedback_lbl.add_theme_color_override("font_color", Color.html("#ffb4a1"))
	apply_layout()



func dismiss_scene_popup() -> void:
	if scene_popup != null:
		scene_popup.dismiss()


func close_all() -> void:
	_release_forge_focus()
	if panel != null:
		panel.visible = false
	dismiss_scene_popup()
	visible = false


func _layout_scene_popup() -> void:
	if scene_popup != null:
		scene_popup.layout()


func show_scene_popup(scene: Dictionary) -> void:
	if scene_popup != null:
		scene_popup.show_scene(scene)


func _update_tabs() -> void:
	var bg_col: Color = ui_theme.role("ui_background")
	var pan_col: Color = ui_theme.role("ui_panel")
	var hi_col: Color = ui_theme.role("ui_highlight")
	var txt_col: Color = ui_theme.role("ui_text")
	var dim_col: Color = ui_theme.role("ui_text_dim")
	var tx: Dictionary = _last_data.get("tixiu", {})
	var sl: Dictionary = _last_data.get("soul", {})
	var cf: Dictionary = _last_data.get("custom_arts_forge", {})
	var rings_top: Array = _last_data.get("ring_souls", [])
	var active_ring_count := 0
	for raw_r in rings_top:
		if raw_r is Dictionary and not bool((raw_r as Dictionary).get("exorcised", false)):
			active_ring_count += 1
	var body_on := bool(studio_unlocks.get("body_active", false)) or int(tx.get("tier", 0)) > 0 or bool(_last_data.get("dantian_shattered", false))
	var soul_on := bool(studio_unlocks.get("soul_active", false)) or int(sl.get("tier", 0)) > 0 or int(cf.get("realm_order", 0)) >= 3 or active_ring_count > 0
	var sp_hi := bool(studio_unlocks.get("species_highlight", false))
	if _tab_buttons.has("body"):
		var bb: Button = _tab_buttons["body"] as Button
		bb.text = "Body (Ti Xiu)" if body_on else "Body (Dormant)"
		bb.tooltip_text = "Forge your mortal frame or walk Rootless Ti Xiu (accessible anytime)"
	if _tab_buttons.has("soul"):
		var sb: Button = _tab_buttons["soul"] as Button
		if active_ring_count > 0:
			sb.text = "Soul & Ring ★"
		elif soul_on:
			sb.text = "Soul & Mind-Sea"
		else:
			sb.text = "Soul (Foundation+)"
		sb.tooltip_text = "Awaken your Mind-Sea, Yin-Soul, and Grandpa-in-a-Ring vessels"
	if _tab_buttons.has("species"):
		var spb: Button = _tab_buttons["species"] as Button
		spb.text = "Species & Kin ★" if sp_hi else "Species & Kin"
		spb.tooltip_text = "Non-human lineages, beast enclaves, and cross-species arts"
	for tid_v in _tab_buttons.keys():
		var tid: String = str(tid_v)
		var b: Button = _tab_buttons[tid] as Button
		ui_theme.restyle_button(b, bg_col, pan_col, hi_col, txt_col, dim_col, tid == active_tab)


func _on_hdr_input(ev: InputEvent) -> void:
	if ev is InputEventMouseButton and ev.button_index == MOUSE_BUTTON_LEFT:
		if ev.pressed:
			_dragging = true
			_drag_offset = ev.global_position - panel.position
		else:
			_dragging = false
	elif ev is InputEventMouseMotion and _dragging:
		_custom_pos = ev.global_position - _drag_offset
		apply_layout()


func _release_forge_focus() -> void:
	if _forge_name_edit != null and is_instance_valid(_forge_name_edit) and _forge_name_edit.has_focus():
		_forge_name_edit.release_focus()


func toggle_open() -> void:
	if panel.visible:
		_release_forge_focus()
		panel.visible = false
		if scene_popup == null or !scene_popup.is_open():
			visible = false
		closed.emit()
	else:
		open_panel()


func open_panel() -> void:
	visible = true
	panel.visible = true
	apply_layout()
	refresh()
	call_deferred("apply_layout")


func open_tab(tab_id: String) -> void:
	if tab_id in ["qi", "body", "soul", "arts", "species"]:
		active_tab = tab_id
	_clear_feedback()
	visible = true
	panel.visible = true
	apply_layout()
	_update_tabs()
	refresh()
	call_deferred("apply_layout")


func apply_layout() -> void:
	var vp: Vector2 = get_viewport_rect().size
	if vp.x <= 10.0 or vp.y <= 10.0:
		return
	anchor_left = 0.0
	anchor_top = 0.0
	anchor_right = 0.0
	anchor_bottom = 0.0
	offset_left = 0.0
	offset_top = 0.0
	offset_right = vp.x
	offset_bottom = vp.y
	position = Vector2.ZERO
	size = vp
	if scene_popup != null and scene_popup.is_open():
		scene_popup.layout()
		scene_popup.bring_to_front()
	var avail_h: float = maxf(180.0, vp.y - top_safe_margin - 12.0)
	var w: float = clampf(vp.x * 0.90, 520.0, 900.0)
	var h: float = clampf(avail_h * 0.94, minf(avail_h, 240.0), 610.0)
	w = minf(w, vp.x - 16.0)
	h = minf(h, avail_h)
	var pos := Vector2((vp.x - w) * 0.5, top_safe_margin + maxf(2.0, (vp.y - top_safe_margin - h) * 0.5))
	if _custom_pos.x >= 0.0:
		pos = Vector2(
			clampf(_custom_pos.x, 4.0, vp.x - w - 4.0),
			clampf(_custom_pos.y, top_safe_margin + 2.0, maxf(top_safe_margin + 2.0, vp.y - h - 4.0))
		)
	panel.anchor_left = 0.0
	panel.anchor_top = 0.0
	panel.anchor_right = 0.0
	panel.anchor_bottom = 0.0
	panel.custom_minimum_size = Vector2(w, h)
	panel.position = pos
	panel.size = Vector2(w, h)
	panel.offset_left = pos.x
	panel.offset_top = pos.y
	panel.offset_right = pos.x + w
	panel.offset_bottom = pos.y + h
	if path_scroll != null:
		path_scroll.custom_minimum_size = Vector2(118.0, 124.0) if vp.y < 440.0 else Vector2(170.0, 174.0)
		path_scroll.queue_redraw()
	if feedback_lbl != null:
		feedback_lbl.custom_minimum_size.x = maxf(180.0, w - 44.0)


func _do_act(act: String, arg_str: String, arg_i: int) -> void:
	if sim == null:
		return
	var raw: String = sim.cultivation_studio_action(act, arg_str, arg_i)
	var parsed = JSON.parse_string(raw)
	if parsed is Dictionary:
		var ok: bool = bool(parsed.get("ok", false))
		var msg: String = str(parsed.get("message", ""))
		if act == "create_custom_art" and ok:
			_forge_name_text = ""
			_forge_callout = ""
		elif act == "rename_custom_art" and ok:
			_forge_edit_art_id = ""
		elif act == "forget_custom_art" and ok:
			_forge_confirm_forget_id = ""
		elif act == "swap_custom_art_payload" and ok:
			_forge_swap_art_id = ""
			_forge_swap_old_pid = ""
		elif act == "fuse_custom_arts" and ok:
			_forge_fuse_first_id = ""
		elif act == "teach_custom_art" and ok:
			_forge_teach_art_id = ""
		_show_feedback(msg, ok)
		action_performed.emit(parsed)
		if act == "open_custom_arts" and ok:
			panel.visible = false
			visible = false
			custom_arts_requested.emit()
			return
	_last_raw_key = ""
	refresh()


func _set_bar_color(bar: ProgressBar, col: Color) -> void:
	var fill_sb := bar.get_theme_stylebox("fill") as StyleBoxFlat
	if fill_sb != null:
		fill_sb.bg_color = col


var _last_raw_key := ""


func cleanup_refs() -> void:
	if scene_popup != null:
		if scene_popup.has_method("cleanup_refs"):
			scene_popup.cleanup_refs()
		else:
			scene_popup.host_ctrl = null
	if path_scroll != null and path_scroll.has_method("cleanup_refs"):
		path_scroll.cleanup_refs()
	_last_data.clear()
	ui_theme = null
	sim = null


func refresh() -> void:
	if sim == null or !panel.visible:
		return
	var raw: String = sim.cultivation_studio_json()
	var rk := "%s|%d|%s" % [active_tab, int(ui_theme.font_scale_idx), raw]
	if rk == _last_raw_key:
		return
	var parsed = JSON.parse_string(raw)
	if !(parsed is Dictionary) or !bool(parsed.get("ok", false)):
		return
	_last_raw_key = rk
	_last_data = parsed

	var bg_col: Color = ui_theme.role("ui_background")
	var hi_col: Color = ui_theme.role("ui_highlight")
	ui_theme.set_panel_bg(panel, Color(bg_col.r, bg_col.g, bg_col.b, 0.98), hi_col)
	if title_lbl != null:
		title_lbl.add_theme_color_override("font_color", hi_col)
	_update_tabs()

	var target_mode: String = "body" if active_tab == "body" else ("soul" if active_tab == "soul" else "qi")
	if path_scroll.path_mode != target_mode:
		path_scroll.path_mode = target_mode
		path_scroll.active_idx = -1
	path_scroll.meridians = parsed.get("meridians", [])
	path_scroll.qi_cap_pct = int(parsed.get("qi_capacity_pct", 100))
	path_scroll.body_data = parsed.get("tixiu", {})
	path_scroll.soul_data = parsed.get("soul", {})
	path_scroll.heart_demon = int(parsed.get("heart_demon", 0))
	path_scroll.is_xinmo = bool(parsed.get("is_xinmo", false))
	path_scroll.mark_dirty()
	if node_lbl != null and path_scroll.active_idx < 0:
		node_lbl.text = path_scroll.idle_hint()
		node_lbl.add_theme_color_override("font_color", Color.html("#8da6ad"))

	# Update bottom-left path-specific gauge
	if target_mode == "body":
		var tx: Dictionary = parsed.get("tixiu", {})
		var cp: int = int(tx.get("crucible", 0))
		var req: int = int(tx.get("required", 60))
		var bt: int = int(tx.get("tier", 0))
		var ut: int = int(tx.get("unbound_tier", 0))
		var rootless_now: bool = bool(parsed.get("is_rootless", false))
		left_bar.max_value = maxi(1, req if req > 0 else 1)
		left_bar.value = req if req == 0 else mini(cp, req)
		_set_bar_color(left_bar, Color.html("#ff8c3b") if ut >= 1 else Color.html("#eb5e3c"))
		if ut >= 4 and req == 0:
			left_lbl.text = "Eternal World-Breaker Titan (Unbound 4/4)"
		elif ut >= 1 or (bt >= 9 and rootless_now):
			left_lbl.text = "Unbound Crucible: %d / %d · Unbound %d/4" % [cp, req, ut]
		elif req > 0:
			left_lbl.text = "Crucible Progress: %d / %d · Tier %d/9" % [cp, req, bt]
		else:
			left_lbl.text = "Peak Body God (Tier 9/9)"
		left_lbl.add_theme_color_override("font_color", Color.html("#ffd97d") if ut >= 1 else Color.html("#f2cf7e"))
	elif target_mode == "soul":
		var sl: Dictionary = parsed.get("soul", {})
		var se: int = int(sl.get("exp", 0))
		var sreq: int = int(sl.get("required", 70))
		var st: int = int(sl.get("tier", 0))
		left_bar.max_value = maxi(1, sreq if sreq > 0 else 1)
		left_bar.value = sreq if sreq == 0 else mini(se, sreq)
		_set_bar_color(left_bar, Color.html("#a87bf5"))
		left_lbl.text = "Soul Sovereign EXP: %d / %d · Tier %d/6" % [se, sreq, st] if sreq > 0 else "Peak Soul Sovereign (6/6)"
		left_lbl.add_theme_color_override("font_color", Color.html("#dec8ff"))
	else:
		var tread: int = int(parsed.get("tribulation_readiness", 0))
		left_bar.max_value = 100
		left_bar.value = tread
		_set_bar_color(left_bar, Color.html("#35dbae"))
		left_lbl.text = "Tribulation Readiness: %d%% (Qi Flow %d%%)" % [tread, int(parsed.get("qi_capacity_pct", 100))]
		left_lbl.add_theme_color_override("font_color", hi_col)

	for ch in right_vbox.get_children():
		ch.queue_free()
	_forge_name_edit = null
	_forge_btn = null

	if left_col != null:
		left_col.visible = (active_tab != "arts" and active_tab != "species")

	_append_ascension_gate_card(parsed)
	if active_tab == "qi":
		_build_qi_tab(parsed)
	elif active_tab == "body":
		_build_body_tab(parsed)
	elif active_tab == "soul":
		_build_soul_tab(parsed)
	elif active_tab == "species":
		SpeciesCardsScript.build_species_tab(right_vbox, ui_theme, sim, _on_species_done)
	else:
		_build_arts_tab(parsed)
	ui_theme.configure_touch_scroll(right_scroll)
	apply_layout()


func _on_species_done(res: Dictionary) -> void:
	_show_feedback(str(res.get("message", "")), bool(res.get("ok", false)))
	_last_raw_key = ""
	action_performed.emit(res)
	refresh()


func _build_qi_tab(d: Dictionary) -> void:
	var h: Label = ui_theme.make_label(14)
	h.text = str(d.get("stage_label", "Mortal"))
	h.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(h)

	var sub: Label = ui_theme.make_label(11)
	sub.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	sub.text = "Spirit Root: %s  |  Method: %s" % [str(d.get("spirit_root", "Unknown")), str(d.get("method", "None"))]
	right_vbox.add_child(sub)

	var gc: String = str(d.get("golden_core", ""))
	if !gc.is_empty():
		var gcl: Label = ui_theme.make_label(11)
		gcl.text = "Golden Core: " + gc
		gcl.add_theme_color_override("font_color", Color.html("#f2d566"))
		right_vbox.add_child(gcl)

	var qbar: ProgressBar = ui_theme.make_bar(Color.html("#26d1db"), 9, "jade")
	qbar.max_value = maxi(1, int(d.get("max_qi", 1)))
	qbar.value = int(d.get("qi", 0))
	right_vbox.add_child(qbar)

	var ql: Label = ui_theme.make_label(10)
	ql.text = "Qi Pool: %d / %d" % [int(d.get("qi", 0)), int(d.get("max_qi", 0))]
	right_vbox.add_child(ql)
	_append_dantian_fork_card(d)

	var prog: int = int(d.get("progress", 0))
	var preq: int = maxi(1, int(d.get("progress_required", 1)))
	var pbar: ProgressBar = ui_theme.make_bar(Color.html("#35dbae"), 10, "jade")
	pbar.max_value = preq
	pbar.value = mini(prog, preq)
	right_vbox.add_child(pbar)

	var pl: Label = ui_theme.make_label(10)
	pl.text = "Stage Progress: %d / %d" % [prog, preq]
	pl.add_theme_color_override("font_color", Color.html("#8cdcd2"))
	right_vbox.add_child(pl)

	var mhdr: Label = ui_theme.make_label(11)
	mhdr.text = "Chunked Qi Meditation (auto-stops on hostile or bottleneck):"
	mhdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(mhdr)

	var mrow := HFlowContainer.new()
	mrow.add_theme_constant_override("h_separation", 4)
	mrow.add_theme_constant_override("v_separation", 4)
	for spec in [["1 Turn", 1], ["1 Day", 96], ["7 Days", 672], ["Until Bottleneck", 2500]]:
		var b: Button = ui_theme.make_button(str(spec[0]), 10, false, "jade")
		var n: int = int(spec[1])
		b.pressed.connect(func() -> void: _do_act("meditate_chunk", "", n))
		mrow.add_child(b)
	right_vbox.add_child(mrow)

	var ast: Dictionary = d.get("aura_stance", {})
	var cur_stance: String = str(ast.get("key", "unleashed"))
	var ahdr: Label = ui_theme.make_label(11)
	ahdr.text = "Weiya Aura Stance (Non-Combat Intimidation):"
	ahdr.add_theme_color_override("font_color", Color.html("#d4b4ff"))
	right_vbox.add_child(ahdr)

	var arow := HFlowContainer.new()
	arow.add_theme_constant_override("h_separation", 4)
	arow.add_theme_constant_override("v_separation", 4)
	for pair in [
		["Unleashed", "unleashed"],
		["Restrained (Peaceful)", "restrained"],
		["Concealed (Incognito)", "concealed"],
	]:
		var sid: String = str(pair[1])
		var ab: Button = ui_theme.make_button(str(pair[0]), 10, sid == cur_stance, "jade")
		ab.pressed.connect(func() -> void: _do_act("set_aura_stance", sid, 0))
		arow.add_child(ab)
	right_vbox.add_child(arow)

	var adesc: Label = ui_theme.make_label(10)
	adesc.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	adesc.text = str(ast.get("description", ""))
	adesc.add_theme_color_override("font_color", Color.html("#a7bcc2"))
	right_vbox.add_child(adesc)

	if bool(d.get("can_breakthrough", false)):
		var chance: int = int(d.get("breakthrough_chance", 0))
		var bbtn: Button = ui_theme.make_button("★ Attempt Realm Breakthrough (%d%%)" % chance, 12, true, "jade")
		bbtn.set_meta("tut_id", "btn:breakthrough")
		bbtn.tooltip_text = "Failure may inflict qi deviation, meridian damage, or Heart-Demon growth. High-order realms summon lightning tribulations."
		bbtn.pressed.connect(func() -> void: _do_act("breakthrough", "", 0))
		right_vbox.add_child(bbtn)
	else:
		var blocked_why: String = str(d.get("breakthrough_blocked", ""))
		if !blocked_why.is_empty():
			var bwl: Label = ui_theme.make_label(10)
			bwl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			bwl.text = "Breakthrough: " + blocked_why
			bwl.add_theme_color_override("font_color", Color.html("#8da6ad"))
			right_vbox.add_child(bwl)
	var dao_req: int = int(d.get("next_realm_dao_req", 0))
	if dao_req > 0:
		var dao_have: int = int(d.get("total_dao", 0))
		var hd_cur: int = int(d.get("heart_demon", 0))
		var gate_lbl: Label = ui_theme.make_label(10)
		gate_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		gate_lbl.text = "Next Gate: Dao %d/%d · Heart Demon %d/85" % [dao_have, dao_req, hd_cur]
		gate_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8") if (dao_have >= dao_req and hd_cur < 85) else Color.html("#f2c86b"))
		right_vbox.add_child(gate_lbl)

	var ml: Label = ui_theme.make_label(10)
	ml.text = "Meridian Legend: ● Teal=Healthy  ◆ Gold=Blocked  ✖ Red=Damaged"
	ml.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	ml.add_theme_color_override("font_color", Color.html("#8da6ad"))
	right_vbox.add_child(ml)

	var mlist: Array = d.get("meridians", [])
	for m_v in mlist:
		if m_v is Dictionary:
			var m: Dictionary = m_v
			if str(m.get("condition", "healthy")) != "healthy":
				var il: Label = ui_theme.make_label(10)
				il.text = "• %s: %s" % [str(m.get("name", "")), str(m.get("condition", "")).capitalize()]
				il.add_theme_color_override("font_color", Color.html("#f2996a"))
				right_vbox.add_child(il)

	_append_phase3_crucible_and_biguan_cards(d)


func _append_phase3_crucible_and_biguan_cards(d: Dictionary) -> void:
	var cr: Dictionary = d.get("crucible", {})
	if cr.is_empty():
		return

	# Golden Core Crucible Card
	var ccard: PanelContainer = ui_theme.make_card("jade", 8, 6)
	ccard.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var cv := VBoxContainer.new()
	cv.add_theme_constant_override("separation", 4)
	ccard.add_child(cv)

	var ch: Label = ui_theme.make_label(11)
	ch.text = "Golden Core Crucible (Jindan Pinjie)"
	ch.add_theme_color_override("font_color", Color.html("#f2da8c"))
	cv.add_child(ch)

	var proj: Label = ui_theme.make_label(10)
	proj.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	proj.text = "Projected: %s (Total %d = Apt %d + Env %+d)" % [
		str(cr.get("projected_label", "Grade 6")),
		int(cr.get("total_score", 0)),
		int(cr.get("base_aptitude", 0)),
		int(cr.get("environment_score", 0)),
	]
	proj.add_theme_color_override("font_color", Color.html("#ffd97d") if int(cr.get("projected_grade", 9)) <= 2 else Color.html("#cbd8e0"))
	cv.add_child(proj)

	var brk: Label = ui_theme.make_label(10)
	brk.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	brk.text = "FS %+d · Vein %+d · Weather %+d · Meridians %+d · Serenity %+d · Gamble %+d" % [
		int(cr.get("feng_shui_bonus", 0)),
		int(cr.get("vein_bonus", 0)),
		int(cr.get("weather_season_bonus", 0)),
		int(cr.get("meridian_bonus", 0)),
		int(cr.get("serenity_bonus", 0)),
		int(cr.get("gamble_bonus", 0)),
	]
	brk.add_theme_color_override("font_color", Color.html("#8da6ad"))
	cv.add_child(brk)

	var crow := HFlowContainer.new()
	crow.add_theme_constant_override("h_separation", 6)
	crow.add_theme_constant_override("v_separation", 4)
	var armed: bool = bool(cr.get("lightning_gamble_armed", false))
	var gbtn: Button = ui_theme.make_button(
		"⚡ Gamble Armed (+20 / +1 Wave)" if armed else "Beckon Extra Lightning (+20 Score)",
		10,
		armed,
		"vermilion" if armed else "jade"
	)
	gbtn.focus_mode = Control.FOCUS_NONE
	gbtn.pressed.connect(func() -> void: _do_act("toggle_lightning_gamble", "", 0))
	crow.add_child(gbtn)

	if bool(cr.get("can_retemper", false)):
		var rbtn: Button = ui_theme.make_button("Re-Temper Core (" + str(cr.get("retemper_item_name", "Elixir")) + ")", 10, true, "jade")
		rbtn.focus_mode = Control.FOCUS_NONE
		rbtn.pressed.connect(func() -> void: _do_act("retemper_core", "", 0))
		crow.add_child(rbtn)
	cv.add_child(crow)
	right_vbox.add_child(ccard)

	# Biguan Seclusion Card
	var bcard: PanelContainer = ui_theme.make_card("jade", 8, 6)
	bcard.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var bv := VBoxContainer.new()
	bv.add_theme_constant_override("separation", 4)
	bcard.add_child(bv)

	var bh: Label = ui_theme.make_label(11)
	bh.text = "Biguan Seclusion (Closed-Door Retreat)"
	bh.add_theme_color_override("font_color", Color.html("#8ee8c8"))
	bv.add_child(bh)

	var binfo: Label = ui_theme.make_label(10)
	binfo.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	binfo.text = "Sessions: %d · Days: %d · Dao Epiphanies: %d" % [
		int(cr.get("biguan_sessions", 0)),
		int(cr.get("biguan_total_days", 0)),
		int(cr.get("biguan_epiphanies", 0)),
	]
	binfo.add_theme_color_override("font_color", Color.html("#a7bcc2"))
	bv.add_child(binfo)

	var brow := HFlowContainer.new()
	brow.add_theme_constant_override("h_separation", 4)
	brow.add_theme_constant_override("v_separation", 4)
	for pair in [["30 Days", 30], ["90 Days", 90], ["1 Year", 360], ["3 Years", 1080]]:
		var days_val: int = int(pair[1])
		var bb: Button = ui_theme.make_button(str(pair[0]), 10, false, "jade")
		bb.focus_mode = Control.FOCUS_NONE
		if days_val == 30:
			bb.set_meta("tut_id", "btn:biguan")
		bb.pressed.connect(func() -> void: _do_act("biguan_seclude", "", days_val))
		brow.add_child(bb)
	bv.add_child(brow)

	var gates: Array = cr.get("pending_gate_challenges", [])
	if not gates.is_empty():
		var gl: Label = ui_theme.make_label(10)
		gl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		gl.text = "Gate Notice: " + str(gates[gates.size() - 1])
		gl.add_theme_color_override("font_color", Color.html("#ff9e85"))
		bv.add_child(gl)
	right_vbox.add_child(bcard)


func _append_dantian_fork_card(d: Dictionary) -> void:
	var df: Dictionary = d.get("dantian_fork", {})
	if !bool(df.get("shattered", false)):
		return
	var card: PanelContainer = ui_theme.make_card("jade", 8, 8)
	card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	ui_theme.set_panel_bg(card, Color.html("#240d0b"), Color.html("#eb5e3c"))
	var cv := VBoxContainer.new()
	cv.add_theme_constant_override("separation", 5)
	card.add_child(cv)

	var hd: Label = ui_theme.make_label(12)
	hd.text = "⚠ Shattered Lower Dantian Crossroads"
	hd.add_theme_color_override("font_color", Color.html("#ffd97d"))
	cv.add_child(hd)

	var desc: Label = ui_theme.make_label(10)
	desc.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	desc.text = "Qi cannot accumulate in a ruined dantian, either pivot wholly to Unbound Flesh (Ti Xiu & 0-Qi Martial Arts) or pursue one of 3 viable reconstruction routes:"
	desc.add_theme_color_override("font_color", Color.html("#f0c8be"))
	cv.add_child(desc)

	if bool(df.get("vow_active", false)):
		var vow_l: Label = ui_theme.make_label(10)
		vow_l.text = "✓ Flesh Vow Active: +25% Crucible progress on all Body-Tempering rituals!"
		vow_l.add_theme_color_override("font_color", Color.html("#8ee8c8"))
		cv.add_child(vow_l)
	else:
		var vb: Button = ui_theme.make_button("Embrace Unbound Flesh (+25% Crucible & 0-Qi Fist)", 10, true, "jade")
		vb.pressed.connect(func() -> void: _do_act("ascension_act", "EmbraceShatteredDantianTiXiu", 0))
		cv.add_child(vb)

	var r1_ok: bool = bool(df.get("can_patron_miracle", false))
	var r1_btn: Button = ui_theme.make_button("Route 1: Sect / Imperial Miracle Ritual", 10, r1_ok, "jade")
	r1_btn.pressed.connect(func() -> void: _do_act("ascension_act", "PatronMiracleDantianRestore", 0))
	cv.add_child(r1_btn)

	var pstat: Label = ui_theme.make_label(10)
	pstat.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	pstat.text = str(df.get("patron_status", ""))
	pstat.add_theme_color_override("font_color", Color.html("#d4a498"))
	cv.add_child(pstat)

	var n_sid: int = int(df.get("nirvana_pill_sid", 0))
	var r2_btn: Button = ui_theme.make_button("Route 2: Swallow Nine-Turn Nirvana Elixir" if n_sid > 0 else "Route 2: Nirvana Elixir (Craft at Alchemy Tripod)", 10, n_sid > 0, "jade")
	r2_btn.pressed.connect(func() -> void: _do_act("use_dantian_item", str(n_sid), 0))
	cv.add_child(r2_btn)

	var u_sid: int = int(df.get("usurper_sid", 0))
	var r3_btn: Button = ui_theme.make_button("Route 3: Forbidden Blood-Usurper / Core Graft" if u_sid > 0 else "Route 3: Usurper Pill / Plundered Core (Not Carried)", 10, u_sid > 0, "jade")
	r3_btn.pressed.connect(func() -> void: _do_act("use_dantian_item", str(u_sid), 0))
	cv.add_child(r3_btn)

	right_vbox.add_child(card)


func _append_ascension_gate_card(d: Dictionary) -> void:
	var trib_d: Dictionary = d.get("tribulation", {})
	var active: bool = bool(trib_d.get("active", false))
	var gate_open: bool = bool(trib_d.get("celestial_gate_open", false))
	var earth_bound: bool = bool(trib_d.get("earth_bound_sovereign", false))
	var can_summon: bool = bool(trib_d.get("can_summon_ascension", false))
	if !active and !gate_open and !earth_bound and !can_summon:
		return
	var card: PanelContainer = ui_theme.make_card("jade", 8, 8)
	card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	ui_theme.set_panel_bg(card, Color.html("#1a160c") if gate_open else Color.html("#141926"), Color.html("#f2c14e") if gate_open else Color.html("#5bd2eb"))
	var cv := VBoxContainer.new()
	cv.add_theme_constant_override("separation", 4)
	card.add_child(cv)

	var hd: Label = ui_theme.make_label(11)
	if gate_open:
		hd.text = "Golden Celestial Ascension Gate Open!"
		hd.add_theme_color_override("font_color", Color.html("#ffd97d"))
	elif active:
		hd.text = "Heavenly Tribulation Storm: Wave %d (%d left)" % [int(trib_d.get("waves_done", 0)) + 1, int(trib_d.get("waves_left", 0))]
		hd.add_theme_color_override("font_color", Color.html("#8be4fa"))
	elif earth_bound:
		hd.text = "Earth-Bound Sovereign (Defied the Gate) · Steles: %d" % int(trib_d.get("steles_count", 0))
		hd.add_theme_color_override("font_color", Color.html("#ffad85"))
	else:
		hd.text = "Nine-Heavens Ascension Ready · Steles: %d" % int(trib_d.get("steles_count", 0))
		hd.add_theme_color_override("font_color", Color.html("#dec8ff"))
	cv.add_child(hd)

	var row := HFlowContainer.new()
	row.add_theme_constant_override("h_separation", 4)
	row.add_theme_constant_override("v_separation", 4)
	if gate_open:
		var g1: Button = ui_theme.make_button("Step Through Celestial Gate (Ascend)", 10, true, "jade")
		g1.pressed.connect(func() -> void: _do_act("phase8_act", "StepThroughCelestialGate", 0))
		row.add_child(g1)
		var g2: Button = ui_theme.make_button("Defy Gate (Earth-Bound Sovereign)", 10, false, "jade")
		g2.pressed.connect(func() -> void: _do_act("phase8_act", "DefyCelestialGateEarthBound", 0))
		row.add_child(g2)
	elif active:
		var fs_on: bool = bool(trib_d.get("fist_shatter_stance", false))
		var fb: Button = ui_theme.make_button("Fist-Shatter Sky-Thunder: %s" % ("ON" if fs_on else "OFF"), 10, fs_on, "jade")
		fb.pressed.connect(func() -> void: _do_act("phase8_act", "ToggleFistShatterThunderStance", 0))
		row.add_child(fb)
		var sl: Label = ui_theme.make_label(10)
		sl.autowrap_mode = TextServer.AUTOWRAP_OFF
		sl.text = "Punched: %d · Severed: %d" % [int(trib_d.get("bolts_punched", 0)), int(trib_d.get("bolts_severed", 0))]
		sl.add_theme_color_override("font_color", Color.html("#a7bcc2"))
		row.add_child(sl)
	elif can_summon:
		var sb: Button = ui_theme.make_button("Summon Nine-Heavens Ascension (9 Waves)", 10, true, "jade")
		sb.pressed.connect(func() -> void: _do_act("phase8_act", "SummonNineHeavensAscension", 0))
		row.add_child(sb)
	cv.add_child(row)
	right_vbox.add_child(card)


func _build_body_tab(d: Dictionary) -> void:
	_append_dantian_fork_card(d)
	var tx: Dictionary = d.get("tixiu", {})
	var tier: int = int(tx.get("tier", 0))
	var utier: int = int(tx.get("unbound_tier", 0))
	var is_rootless: bool = bool(d.get("is_rootless", false))
	var hybrid_scar: bool = bool(tx.get("hybrid_scar", false))
	var anti_qi: int = int(tx.get("anti_qi_pct", 0))
	var cp: int = int(tx.get("crucible", 0))
	var req: int = int(tx.get("required", 60))
	var vit: int = int(tx.get("vitality", 0))
	var max_vit: int = maxi(1, int(tx.get("max_vitality", 35)))
	var shackles: bool = bool(tx.get("shackles", false))
	var burst: int = int(tx.get("burst_turns", 0))

	var h: Label = ui_theme.make_label(14)
	if utier >= 1:
		h.text = "Unbound Flesh: %s" % str(tx.get("unbound_label", "Unbound"))
		h.add_theme_color_override("font_color", Color.html("#ffd97d"))
	else:
		h.text = "Body Tempering (Ti Xiu): %s" % str(tx.get("realm", "Untempered"))
		h.add_theme_color_override("font_color", Color.html("#f2cf7e"))
	right_vbox.add_child(h)

	if utier >= 1:
		var perk_l: Label = ui_theme.make_label(10)
		perk_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		perk_l.text = "Passive Perks: -%d%% Qi-Spell Damage · World-Shaking Knockback & Wall-Slam · 0-Qi Arts -> World-Breaker Forms%s" % [
			anti_qi,
			"  ·  ⚠ [Hybrid Graft Scar: -50% Unbound Bonus]" if hybrid_scar else "",
		]
		perk_l.add_theme_color_override("font_color", Color.html("#ff9c6e") if !hybrid_scar else Color.html("#ff7e8f"))
		right_vbox.add_child(perk_l)

	var c_bar: ProgressBar = ui_theme.make_bar(Color.html("#eb5e3c"), 10, "jade")
	c_bar.max_value = maxi(1, req if req > 0 else 1)
	c_bar.value = req if req == 0 else mini(cp, req)
	right_vbox.add_child(c_bar)

	var cl: Label = ui_theme.make_label(10)
	cl.text = "Crucible: %d / %d  ·  Blood-Vitality: %d / %d" % [cp, req, vit, max_vit]
	cl.add_theme_color_override("font_color", Color.html("#f0a888"))
	right_vbox.add_child(cl)

	var v_bar: ProgressBar = ui_theme.make_bar(Color.html("#c93c24"), 8, "jade")
	v_bar.max_value = max_vit
	v_bar.value = mini(vit, max_vit)
	right_vbox.add_child(v_bar)

	var meta: Label = ui_theme.make_label(10)
	meta.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	meta.text = "Beast Food/Cores: %d · Blood-Bath Catalysts: %d · Crucible CD: %dt%s%s" % [
		int(tx.get("food_count", 0)),
		int(tx.get("bath_count", 0)),
		int(tx.get("temper_cd", 0)),
		" · 500kg Shackles ON" if shackles else "",
		" · Kinetic Burst %dt" % burst if burst > 0 else "",
	]
	meta.add_theme_color_override("font_color", Color.html("#a7bcc2"))
	right_vbox.add_child(meta)

	var bhdr: Label = ui_theme.make_label(11)
	bhdr.text = "Body Stance Cultivation (+bonus w/ Shackles or Forge/Bath):"
	bhdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(bhdr)

	var brow := HFlowContainer.new()
	brow.add_theme_constant_override("h_separation", 4)
	brow.add_theme_constant_override("v_separation", 4)
	for spec in [["1 Turn", 1], ["1 Day", 96], ["7 Days", 672], ["Until Bottleneck", 2500]]:
		var b: Button = ui_theme.make_button(str(spec[0]), 10, false, "jade")
		var n: int = int(spec[1])
		b.pressed.connect(func() -> void: _do_act("cultivate_body_chunk", "", n))
		brow.add_child(b)
	right_vbox.add_child(brow)

	var rhdr: Label = ui_theme.make_label(11)
	rhdr.text = "Anatomical Regions (5-Part Forging):"
	rhdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(rhdr)

	var rtiers: Array = tx.get("region_tiers", [0, 0, 0, 0, 0])
	var rrow := HFlowContainer.new()
	rrow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rrow.add_theme_constant_override("h_separation", 8)
	rrow.add_theme_constant_override("v_separation", 2)
	var rnames := ["Crown", "Arms", "Spine", "Furnace", "Legs"]
	for ri in 5:
		var rlv: int = int(rtiers[ri]) if ri < rtiers.size() else 0
		var rl: Label = ui_theme.make_label(10)
		rl.autowrap_mode = TextServer.AUTOWRAP_OFF
		rl.text = "[%s T%d]" % [rnames[ri], rlv]
		rl.add_theme_color_override("font_color", Color.html("#ffd97d") if rlv >= 3 else Color.html("#d4b4a0"))
		rrow.add_child(rl)
	right_vbox.add_child(rrow)

	var cinfo: Label = ui_theme.make_label(10)
	cinfo.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	var cparts: Array[String] = []
	for pair in [["nearby_lava", "Lava"], ["nearby_frost", "Frost"], ["nearby_gravity", "Gravity"]]:
		var nv: String = str(tx.get(str(pair[0]), ""))
		if !nv.is_empty():
			cparts.append(nv)
	cinfo.text = ("Nearby Crucibles: " + ", ".join(cparts)) if !cparts.is_empty() else "Nearby Crucibles: None (seek Magma/Frost/Gravity Stele or build Dongfu array)"
	cinfo.add_theme_color_override("font_color", Color.html("#8ee8c8") if !cparts.is_empty() else Color.html("#8da6ad"))
	right_vbox.add_child(cinfo)

	var od_turns: int = int(tx.get("overdrive_turns", 0))
	var exh_turns: int = int(tx.get("exhaustion_turns", 0))
	var tf := HFlowContainer.new()
	tf.add_theme_constant_override("h_separation", 4)
	tf.add_theme_constant_override("v_separation", 4)
	var sh_lbl: String = "Unlatch Shackles" if shackles else "Lock 500kg Shackles"
	for pair in [
		["Feast Beast Meat", "FeastBeastMeat", "ascension_act"],
		["Boiling Blood Bath", "BoilingYaoBloodBath", "ascension_act"],
		[sh_lbl, "ToggleWeightedShackles", "ascension_act"],
		["Overdrive (%dt)" % od_turns if od_turns > 0 else ("Exhausted %dt" % exh_turns if exh_turns > 0 else "Blood Overdrive"), "ToggleBloodFurnaceOverdrive", "phase8_act"],
		["Lava Crucible", "LavaCrucible", "phase8_act"],
		["Glacier Abyss", "GlacierAbyss", "phase8_act"],
		["Titan Gravity", "TitanGravity", "phase8_act"],
	]:
		var act_id: String = str(pair[1])
		var route_cmd: String = str(pair[2])
		var b: Button = ui_theme.make_button(str(pair[0]), 10, (act_id == "ToggleWeightedShackles" and shackles) or (act_id == "ToggleBloodFurnaceOverdrive" and od_turns > 0), "jade")
		if act_id == "FeastBeastMeat":
			b.set_meta("tut_id", "btn:body_feast")
		elif act_id == "BoilingYaoBloodBath":
			b.set_meta("tut_id", "btn:body_bath")
		b.pressed.connect(func() -> void: _do_act(route_cmd, act_id, 0))
		tf.add_child(b)
	right_vbox.add_child(tf)

	var t_hdr: Label = ui_theme.make_label(10)
	t_hdr.text = "Yao-King Dharma Totem: %s  ·  Streak: %d/5" % [str(tx.get("dharma_totem_label", "None")), int(tx.get("over_temper_streak", 0))]
	t_hdr.add_theme_color_override("font_color", Color.html("#f0a888"))
	right_vbox.add_child(t_hdr)

	var tot_row := HFlowContainer.new()
	tot_row.add_theme_constant_override("h_separation", 4)
	tot_row.add_theme_constant_override("v_separation", 4)
	var cur_tot: String = str(tx.get("dharma_totem", "none"))
	for tp in [
		["Dragon-Elephant", "TotemDragonElephant", "dragon_elephant"],
		["Vajra Ape", "TotemVajraApe", "vajra_ape"],
		["White Tiger", "TotemWhiteTiger", "white_tiger"],
		["Basalt Tortoise", "TotemBasaltTortoise", "basalt_tortoise"],
	]:
		var act_t: String = str(tp[1])
		var tb: Button = ui_theme.make_button(str(tp[0]), 10, cur_tot == str(tp[2]), "jade")
		tb.pressed.connect(func() -> void: _do_act("phase8_act", act_t, 0))
		tot_row.add_child(tb)
	if bool(tx.get("has_severed_limb", false)) and tier >= 7:
		var rg: Button = ui_theme.make_button("Regrow Severed Limb (30 BV)", 10, true, "jade")
		rg.pressed.connect(func() -> void: _do_act("phase8_act", "RegrowSeveredLimb", 0))
		tot_row.add_child(rg)
	right_vbox.add_child(tot_row)

	if tier < 9:
		var can_bt: bool = bool(tx.get("can_breakthrough", false))
		var bbtn: Button = ui_theme.make_button("★ Body Realm Breakthrough (%d/%d)" % [cp, req], 11, can_bt, "jade")
		bbtn.pressed.connect(func() -> void: _do_act("ascension_act", "BreakthroughBodyRealm", 0))
		right_vbox.add_child(bbtn)
	elif is_rootless and utier < 4:
		var can_shatter: bool = bool(tx.get("can_shatter_ceiling", false))
		var ureq: int = int(tx.get("unbound_required", 7500))
		var next_lbl: String = str(tx.get("unbound_next_label", "Unbound Flesh"))
		var sbtn: Button = ui_theme.make_button("🔥 Shatter Mortal Body-God Ceiling -> %s (%d/%d)" % [next_lbl, cp, ureq], 11, can_shatter, "jade")
		sbtn.set_meta("tut_id", "btn:shatter_ceiling")
		sbtn.pressed.connect(func() -> void: _do_act("ascension_act", "ShatterRootlessCeiling", 0))
		right_vbox.add_child(sbtn)
	elif !is_rootless and utier == 0:
		var lock_l: Label = ui_theme.make_label(10)
		lock_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		lock_l.text = "Mortal Body-God ceiling reached. Only a pure Rootless mortal (No Spirit Root) can break past Tier 9 into Unbound Flesh I-IV."
		lock_l.add_theme_color_override("font_color", Color.html("#a3897f"))
		right_vbox.add_child(lock_l)

	if bool(tx.get("can_punch_thunder", false)):
		var pbtn: Button = ui_theme.make_button("⚡ Punch Ascension Sky-Thunder!", 11, true, "jade")
		pbtn.pressed.connect(func() -> void: _do_act("ascension_act", "PunchAscensionThunder", 0))
		right_vbox.add_child(pbtn)


func _build_soul_tab(d: Dictionary) -> void:
	var sl: Dictionary = d.get("soul", {})
	var xm: Dictionary = d.get("xinmo", {})
	var tier: int = int(sl.get("tier", 0))
	var exp_v: int = int(sl.get("exp", 0))
	var req: int = int(sl.get("required", 70))
	var force_v: int = int(sl.get("force", 0))
	var max_f: int = maxi(1, int(sl.get("max_force", 30)))
	var blades: int = int(sl.get("blades", 0))
	var sanity: int = int(d.get("sanity", 100))
	var hd: int = int(d.get("heart_demon", 0))
	var is_xm: bool = bool(d.get("is_xinmo", false))
	var in_ms: bool = bool(xm.get("in_mind_sea", false))

	var h: Label = ui_theme.make_label(14)
	h.text = "Pure Soul Sovereign: Tier %d / 6" % tier
	h.add_theme_color_override("font_color", Color.html("#dec8ff"))
	right_vbox.add_child(h)

	var ring_souls: Array = d.get("ring_souls", [])
	for raw_rs in ring_souls:
		if not (raw_rs is Dictionary):
			continue
		var rs: Dictionary = raw_rs
		if bool(rs.get("exorcised", false)):
			continue
		var rsid_s: String = str(int(rs.get("sid", 0)))
		var m_name: String = str(rs.get("mentor_name", "Remnant Soul"))
		var r_dao: String = str(rs.get("dao", "soul")).capitalize()
		var r_eq: bool = bool(rs.get("equipped", false))
		var r_nat: String = str(rs.get("nature_label", "Veiled Nature"))
		var r_rev: bool = bool(rs.get("revealed_nature", false))
		var r_mal: bool = bool(rs.get("malicious", false))
		var r_ero: int = int(rs.get("erosion", 0))
		var r_trust: int = int(rs.get("trust", 0))
		var r_win: int = int(rs.get("takeover_win_pct", 50))
		var r_taught: bool = bool(rs.get("taught_secret", false))
		var r_skill: String = str(rs.get("secret_skill_name", "Secret Art"))
		var r_aid_ready: bool = bool(rs.get("can_breakthrough_aid", false))
		var r_aid_used: bool = bool(rs.get("breakthrough_aid_used", false))
		var r_hist: String = str(rs.get("historical_note", ""))

		var rc := PanelContainer.new()
		rc.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		var rsb := StyleBoxFlat.new()
		rsb.bg_color = Color(0.08, 0.095, 0.135, 0.96)
		rsb.border_color = Color.html("#e06c6c") if r_ero >= 65 else Color.html("#d4af5c")
		rsb.set_border_width_all(1)
		rsb.set_corner_radius_all(5)
		rsb.set_content_margin_all(8)
		rc.add_theme_stylebox_override("panel", rsb)
		var rvb := VBoxContainer.new()
		rvb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		rvb.add_theme_constant_override("separation", 4)
		rc.add_child(rvb)

		var rtop := HBoxContainer.new()
		rtop.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		rtop.add_theme_constant_override("separation", 6)
		var rtitle: Label = ui_theme.make_label(12)
		rtitle.text = "Grandpa-in-a-Ring: %s [%s Dao]" % [m_name, r_dao]
		rtitle.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		rtitle.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		rtitle.add_theme_color_override("font_color", Color.html("#f2da8c"))
		rtop.add_child(rtitle)
		var loc_l: Label = ui_theme.make_label(10)
		loc_l.text = "[Worn]" if r_eq else "[In Pack]"
		loc_l.autowrap_mode = TextServer.AUTOWRAP_OFF
		loc_l.add_theme_color_override("font_color", Color.html("#7edfd4") if r_eq else Color.html("#98aab6"))
		rtop.add_child(loc_l)
		var nat_l: Label = ui_theme.make_label(10)
		nat_l.text = "[%s]" % r_nat
		nat_l.autowrap_mode = TextServer.AUTOWRAP_OFF
		var nat_col := Color.html("#d4af5c") if not r_rev else (Color.html("#f07878") if r_mal else Color.html("#7edfd4"))
		nat_l.add_theme_color_override("font_color", nat_col)
		rtop.add_child(nat_l)
		rvb.add_child(rtop)

		if r_hist != "":
			var hl: Label = ui_theme.make_label(10)
			hl.text = r_hist
			hl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			hl.add_theme_color_override("font_color", Color.html("#c8b37b"))
			rvb.add_child(hl)

		var ero_lbl: Label = ui_theme.make_label(10)
		ero_lbl.text = "Soul Erosion: %d%% / 100%%  ·  Willpower Takeover Win: %d%%" % [r_ero, r_win]
		ero_lbl.add_theme_color_override("font_color", Color.html("#f07878") if r_ero >= 65 else Color.html("#f2c86b"))
		rvb.add_child(ero_lbl)
		var ero_bar: ProgressBar = ui_theme.make_bar(Color.html("#e06c6c") if r_ero >= 65 else Color.html("#d99a4e"), 8, "jade")
		ero_bar.max_value = 100
		ero_bar.value = clampi(r_ero, 0, 100)
		rvb.add_child(ero_bar)

		var tr_note := "(Aid Spent)" if r_aid_used else ("(Breakthrough Aid Ready!)" if r_aid_ready else "(Unlock Aid at 60%)")
		var tr_lbl: Label = ui_theme.make_label(10)
		tr_lbl.text = "Mentor Trust: %d%% / 100%%  %s" % [r_trust, tr_note]
		tr_lbl.add_theme_color_override("font_color", Color.html("#7edfd4"))
		rvb.add_child(tr_lbl)
		var tr_bar: ProgressBar = ui_theme.make_bar(Color.html("#52c9b2"), 8, "jade")
		tr_bar.max_value = 100
		tr_bar.value = clampi(r_trust, 0, 100)
		rvb.add_child(tr_bar)

		var rflow := HFlowContainer.new()
		rflow.add_theme_constant_override("h_separation", 4)
		rflow.add_theme_constant_override("v_separation", 4)
		var b_guide: Button = ui_theme.make_button("Seek Guidance (+Dao/+Soul)", 10, false, "jade")
		b_guide.pressed.connect(func() -> void: _do_act("ring_soul_act", "SeekGuidance|" + rsid_s, 0))
		rflow.add_child(b_guide)

		var b_sec: Button = ui_theme.make_button("Secret Art Learned" if r_taught else ("Learn: " + r_skill), 10, not r_taught, "jade")
		b_sec.disabled = r_taught
		if not r_taught:
			b_sec.pressed.connect(func() -> void: _do_act("ring_soul_act", "LearnSecretSkill|" + rsid_s, 0))
		rflow.add_child(b_sec)

		var b_pow: Button = ui_theme.make_button("Borrow Power (+Qi/+HP)", 10, false, "jade")
		b_pow.pressed.connect(func() -> void: _do_act("ring_soul_act", "BorrowPower|" + rsid_s, 0))
		rflow.add_child(b_pow)

		var b_nou: Button = ui_theme.make_button("Nourish (+Trust, 1S)", 10, false, "jade")
		b_nou.pressed.connect(func() -> void: _do_act("ring_soul_act", "NourishMentor|" + rsid_s, 0))
		rflow.add_child(b_nou)

		var b_calm: Button = ui_theme.make_button("Calm Erosion (-30%)", 10, r_ero >= 65, "jade")
		b_calm.pressed.connect(func() -> void: _do_act("ring_soul_act", "CalmErosion|" + rsid_s, 0))
		rflow.add_child(b_calm)

		if r_aid_ready:
			var b_aid: Button = ui_theme.make_button("★ Breakthrough Aid (+12%)", 10, true, "jade")
			b_aid.pressed.connect(func() -> void: _do_act("ring_soul_act", "MentorBreakthroughAid|" + rsid_s, 0))
			rflow.add_child(b_aid)

		var b_exo: Button = ui_theme.make_button("Exorcise Soul", 10, false, "jade")
		b_exo.pressed.connect(func() -> void: _do_act("ring_soul_act", "Exorcise|" + rsid_s, 0))
		rflow.add_child(b_exo)

		rvb.add_child(rflow)
		right_vbox.add_child(rc)

	var e_bar: ProgressBar = ui_theme.make_bar(Color.html("#a87bf5"), 10, "jade")
	e_bar.max_value = maxi(1, req if req > 0 else 1)
	e_bar.value = req if req == 0 else mini(exp_v, req)
	right_vbox.add_child(e_bar)

	var el: Label = ui_theme.make_label(10)
	el.text = "Soul EXP: %d / %d  ·  Soul-Force: %d / %d" % [exp_v, req, force_v, max_f]
	el.add_theme_color_override("font_color", Color.html("#b9dfff"))
	right_vbox.add_child(el)

	var f_bar: ProgressBar = ui_theme.make_bar(Color.html("#5bd2eb"), 8, "jade")
	f_bar.max_value = max_f
	f_bar.value = mini(force_v, max_f)
	right_vbox.add_child(f_bar)

	var meta: Label = ui_theme.make_label(10)
	meta.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	meta.text = "Sanity: %d%% · Incense/Stones: %d · Blades: %d · Refine CD: %dt · Heart Demon: %d" % [
		sanity,
		int(sl.get("catalyst_count", 0)),
		blades,
		int(sl.get("refine_cd", 0)),
		hd,
	]
	meta.add_theme_color_override("font_color", Color.html("#a7bcc2"))
	right_vbox.add_child(meta)

	var shdr: Label = ui_theme.make_label(11)
	shdr.text = "Soul Contemplation (+bonus at Sanctum/Spirit Vein):"
	shdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(shdr)

	var srow := HFlowContainer.new()
	srow.add_theme_constant_override("h_separation", 4)
	srow.add_theme_constant_override("v_separation", 4)
	for spec in [["1 Turn", 1], ["1 Day", 96], ["7 Days", 672], ["Until Bottleneck", 2500]]:
		var b: Button = ui_theme.make_button(str(spec[0]), 10, false, "jade")
		var n: int = int(spec[1])
		b.pressed.connect(func() -> void: _do_act("cultivate_soul_chunk", "", n))
		srow.add_child(b)
	right_vbox.add_child(srow)

	if tier < 6 and bool(sl.get("can_breakthrough", false)):
		var bts: Button = ui_theme.make_button("★ Soul Sovereign Breakthrough (%d/%d)" % [exp_v, req], 11, true, "jade")
		bts.pressed.connect(func() -> void: _do_act("ascension_act", "BreakthroughSoulTier", 0))
		right_vbox.add_child(bts)

	var sevs: Array = sl.get("severings", [false, false, false])
	var act_trial_raw = sl.get("active_severing_trial", 0)
	var act_trial: int = 0 if act_trial_raw == null else int(act_trial_raw)
	var s_done_cnt: int = (1 if sevs.size() > 0 and bool(sevs[0]) else 0) + (1 if sevs.size() > 1 and bool(sevs[1]) else 0) + (1 if sevs.size() > 2 and bool(sevs[2]) else 0)
	var sv_hdr: Label = ui_theme.make_label(11)
	sv_hdr.text = "Three Soul-Severings (San Zhan): %d / 3 · Choice: %s" % [
		s_done_cnt,
		"Wang Qing (Ruthless)" if str(sl.get("severing_choice", "")) == "wang_qing" else ("You Qing (Passionate)" if str(sl.get("severing_choice", "")) == "you_qing" else "Pending"),
	]
	sv_hdr.add_theme_color_override("font_color", Color.html("#dec8ff"))
	right_vbox.add_child(sv_hdr)

	var sv_row := HFlowContainer.new()
	sv_row.add_theme_constant_override("h_separation", 4)
	sv_row.add_theme_constant_override("v_separation", 4)
	for stg in [1, 2, 3]:
		var done_s: bool = stg - 1 < sevs.size() and bool(sevs[stg - 1])
		var sb_lbl: String = "Severing %d: Done" % stg if done_s else ("Resolve S%d" % stg if act_trial == stg else "Begin Severing %d (T%d)" % [stg, stg + 3])
		var sb: Button = ui_theme.make_button(sb_lbl, 10, act_trial == stg, "jade")
		if done_s:
			sb.disabled = true
		elif act_trial == stg:
			if stg == 1:
				sb.pressed.connect(func() -> void: _do_act("phase8_act", "ResolveSevering1", 1))
			elif stg == 2:
				sb.pressed.connect(func() -> void: _do_act("phase8_act", "ResolveSevering2You", 2))
			else:
				sb.pressed.connect(func() -> void: _do_act("phase8_act", "ResolveSevering3", 3))
		else:
			var s_arg: int = stg
			sb.pressed.connect(func() -> void: _do_act("phase8_act", "BeginSevering", s_arg))
		sv_row.add_child(sb)
	if act_trial == 2:
		var wq: Button = ui_theme.make_button("S2: Wang Qing (Ruthless)", 10, false, "jade")
		wq.pressed.connect(func() -> void: _do_act("phase8_act", "ResolveSevering2Wang", 2))
		sv_row.add_child(wq)
	if bool(sl.get("fenshen_alive", false)):
		var gmode: bool = bool(sl.get("fenshen_guard_mode", false))
		var fg: Button = ui_theme.make_button("Fenshen: %s" % ("Meditate" if gmode else "Follow"), 10, true, "jade")
		fg.pressed.connect(func() -> void: _do_act("phase8_act", "ToggleFenshenOrder", 0))
		sv_row.add_child(fg)
	right_vbox.add_child(sv_row)

	var ahdr: Label = ui_theme.make_label(11)
	ahdr.text = "Grid-Real Soul Arts · Yin-Soul: %dt · Decoys: %d" % [int(sl.get("yin_soul_turns", 0)), int(sl.get("decoy_count", 0))]
	ahdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(ahdr)

	var sf := HFlowContainer.new()
	sf.add_theme_constant_override("h_separation", 4)
	sf.add_theme_constant_override("v_separation", 4)
	var yin_on: bool = int(sl.get("yin_soul_turns", 0)) > 0
	for pair in [
		["Refine Soul Sense", "RefineSoulSense", "ascension_act"],
		["Recall Yin-Soul" if yin_on else "Out-of-Body Yin-Soul", "ToggleOutOfBodyYinSoul", "phase8_act"],
		["Mirror Lotus Decoys", "SpawnMirrorLotusDecoys", "phase8_act"],
		["Illusion Domain", "CastIllusionDomain", "ascension_act"],
		["Conquer / Exit Mind-Sea" if in_ms else "Enter Mind-Sea Arena", "ConquerOrExitMindSea" if in_ms else "EnterMindSea", "ascension_act"],
	]:
		var act_id: String = str(pair[1])
		var route_cmd: String = str(pair[2])
		var b: Button = ui_theme.make_button(str(pair[0]), 10, act_id == "RefineSoulSense" or (yin_on and act_id == "ToggleOutOfBodyYinSoul") or (in_ms and act_id == "ConquerOrExitMindSea"), "jade")
		if act_id == "RefineSoulSense":
			b.set_meta("tut_id", "btn:refine_soul")
		b.pressed.connect(func() -> void: _do_act(route_cmd, act_id, 0))
		sf.add_child(b)
	right_vbox.add_child(sf)

	var weps: Array = sl.get("carried_weapons", [])
	if !weps.is_empty():
		var whdr: Label = ui_theme.make_label(10)
		whdr.text = "Orbiting Spirit-Blade Ring (slot real carried weapons):"
		whdr.add_theme_color_override("font_color", Color.html("#8be4fa"))
		right_vbox.add_child(whdr)
		var wrow := HFlowContainer.new()
		wrow.add_theme_constant_override("h_separation", 4)
		wrow.add_theme_constant_override("v_separation", 4)
		for wv in weps:
			if wv is Dictionary:
				var wdict: Dictionary = wv
				var wsid: int = int(wdict.get("sid", 0))
				var is_b: bool = bool(wdict.get("bound", false))
				var wb: Button = ui_theme.make_button(("Unbind: " if is_b else "Bind: ") + str(wdict.get("name", "blade")), 10, is_b, "jade")
				wb.pressed.connect(func() -> void: _do_act("phase8_act", "UnbindSpiritBlade" if is_b else "BindSpiritBlade", wsid))
				wrow.add_child(wb)
		right_vbox.add_child(wrow)

	if is_xm or in_ms or hd >= 25:
		var xhdr: Label = ui_theme.make_label(11)
		var xm_mode: String = "Riding" if bool(xm.get("riding_host", false)) else ("Vessel" if bool(xm.get("seized_body", false)) else "Shade")
		xhdr.text = "Heart-Demon (Xinmo) [%s] · Host: %s · Erosion %d%% · Masq %d%% · Seeds %d/5" % [
			xm_mode,
			str(xm.get("host_name", "Unknown")),
			int(xm.get("erosion", 0)),
			int(xm.get("masquerade", 0)),
			int(xm.get("demon_seeds", 0)),
		]
		xhdr.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		xhdr.add_theme_color_override("font_color", Color.html("#ff8da1"))
		right_vbox.add_child(xhdr)

		var xf := HFlowContainer.new()
		xf.add_theme_constant_override("h_separation", 4)
		xf.add_theme_constant_override("v_separation", 4)
		for pair in [
			["Whisper Host Flaw", "WhisperHostFlaw"],
			["Maintain Masquerade", "MaintainMasquerade"],
			["Plant Demon-Seed", "PlantDemonSeed"],
			["Body-Hop Seed", "BodyHopDemonSeed"],
		]:
			var act_id: String = str(pair[1])
			var b: Button = ui_theme.make_button(str(pair[0]), 10, false, "jade")
			b.pressed.connect(func() -> void: _do_act("ascension_act", act_id, 0))
			xf.add_child(b)
		right_vbox.add_child(xf)

	WorldDepthCardsScript.add_dream_card(right_vbox, ui_theme, sim, _on_world_depth_done)


func _on_world_depth_done(res: Dictionary) -> void:
	_show_feedback(str(res.get("message", "")), bool(res.get("ok", false)))
	action_performed.emit(res)
	refresh()


func _build_arts_tab(d: Dictionary) -> void:
	var forge_meta: Dictionary = DaoForgeScript.build_forge_card(self, d)
	var revise_cost: int = int(forge_meta.get("revise_cost", 5))
	var founded: Array = forge_meta.get("founded", [])
	var qi_cur: int = int(forge_meta.get("qi_cur", 0))
	var blank_slips: int = int(forge_meta.get("blank_slips", 0))
	var can_fuse_realm: bool = bool(forge_meta.get("can_fuse", false))
	var all_payloads: Array = forge_meta.get("payloads", [])
	var sect_founded: bool = bool(forge_meta.get("sect_founded", false))
	var engraved_ids: Array = forge_meta.get("engraved_art_ids", [])
	var teachable_allies: Array = forge_meta.get("teachable_allies", [])
	var martial_count := 0
	var fuse_first_name := ""
	for fv_cnt in founded:
		if fv_cnt is Dictionary and !bool(fv_cnt.get("is_method", false)):
			martial_count += 1
			if str(fv_cnt.get("id", "")) == _forge_fuse_first_id:
				fuse_first_name = str(fv_cnt.get("name", ""))
	if fuse_first_name.is_empty():
		_forge_fuse_first_id = ""

	# 2. Founded Original Arts
	var fh: Label = ui_theme.make_label(12)
	fh.text = "Founded Original Arts (%d)" % founded.size()
	fh.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(fh)

	if founded.is_empty():
		var fel: Label = ui_theme.make_label(10)
		fel.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		fel.text = "(No original arts founded yet. Reach Foundation+ to forge Martial Arts, or Core Formation+ for Cultivation Scriptures.)"
		fel.add_theme_color_override("font_color", Color.html("#8da6ad"))
		right_vbox.add_child(fel)
	else:
		for av in founded:
			if av is Dictionary:
				var a: Dictionary = av
				var aid: String = str(a.get("id", ""))
				var is_m: bool = bool(a.get("is_method", false))
				var is_act: bool = bool(a.get("is_active_method", false))
				var flaws: Array = a.get("flaws", [])

				var acard: PanelContainer = ui_theme.make_card("jade", 8, 6)
				acard.size_flags_horizontal = Control.SIZE_EXPAND_FILL
				right_vbox.add_child(acard)
				var avb := VBoxContainer.new()
				avb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
				avb.add_theme_constant_override("separation", 3)
				acard.add_child(avb)

				var at: Label = ui_theme.make_label(11)
				at.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
				at.text = "%s  [%s · %s-Grade %d%%]%s" % [
					str(a.get("name", aid)),
					str(a.get("kind_label", "")),
					str(a.get("grade", "mortal")).capitalize(),
					int(a.get("perfection", 0)),
					" [Active]" if is_act else "",
				]
				at.add_theme_color_override("font_color", Color.html("#ffd97d") if is_act else Color.html("#f2f4f0"))
				avb.add_child(at)

				var af: Label = ui_theme.make_label(10)
				af.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
				if flaws.is_empty():
					af.text = "Flawless Comprehension"
					af.add_theme_color_override("font_color", Color.html("#6ee8c2"))
				else:
					var fs_parts: Array = []
					for f_item in flaws:
						fs_parts.append(str(f_item))
					af.text = "Flaws: " + ", ".join(fs_parts)
					af.add_theme_color_override("font_color", Color.html("#ff9e85"))
				avb.add_child(af)

				var badge_parts: Array[String] = []
				var syn_l_val = a.get("synergy_label", null)
				if syn_l_val != null and !str(syn_l_val).is_empty():
					badge_parts.append("Synergy: " + str(syn_l_val))
				var evo_ms: String = str(a.get("evolution_milestone", ""))
				if !evo_ms.is_empty():
					badge_parts.append("Dao Essence: " + evo_ms)
				var fused_arr: Array = a.get("fused_from", [])
				if !fused_arr.is_empty():
					badge_parts.append("Heji Fusion")
				if bool(a.get("is_engraved", false)):
					badge_parts.append("Engraved on Stele")
				var fame_k: int = int(a.get("fame_kills", 0))
				if fame_k > 0:
					badge_parts.append("Fame: %d kills" % fame_k)
				if !badge_parts.is_empty():
					var bl_lbl: Label = ui_theme.make_label(9)
					bl_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
					bl_lbl.text = " | ".join(badge_parts)
					bl_lbl.add_theme_color_override("font_color", Color.html("#f2da8c"))
					avb.add_child(bl_lbl)

				var asum: Label = ui_theme.make_label(10)
				asum.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
				if is_m:
					asum.text = "%d%% Spd · +%d Qi · +%d%% BT · Cap: %s | %s" % [
						int(a.get("speed_pct", 100)),
						int(a.get("qi_bonus", 0)),
						int(a.get("breakthrough_bonus", 0)),
						str(a.get("max_realm", "")).replace("_", " ").capitalize(),
						str(a.get("summary", "")),
					]
				else:
					var dmg_t: String = str(a.get("damage_text", ""))
					var call_t: String = str(a.get("callout", ""))
					var call_part: String = (" | \"%s\"" % call_t) if !call_t.is_empty() else ""
					asum.text = "Dmg %s · Rng %d · %d Qi%s | %s" % [
						dmg_t,
						int(a.get("range", 1)),
						int(a.get("qi_cost", 0)),
						call_part,
						str(a.get("summary", "")),
					]
				asum.add_theme_color_override("font_color", Color.html("#8da6ad"))
				avb.add_child(asum)

				var arow := HFlowContainer.new()
				arow.add_theme_constant_override("h_separation", 4)
				arow.add_theme_constant_override("v_separation", 4)
				if is_m and !is_act:
					var ad_btn: Button = ui_theme.make_button("Adopt Scripture", 10, true, "jade")
					ad_btn.focus_mode = Control.FOCUS_NONE
					ad_btn.pressed.connect(func() -> void: _do_act("adopt_custom_method", aid, 0))
					arow.add_child(ad_btn)
				var art_rev_cost: int = int(a.get("revise_cost", revise_cost))
				var art_can_rev: bool = bool(a.get("can_revise", qi_cur >= art_rev_cost))
				var art_rev_reason: String = str(a.get("revise_block_reason", ""))
				var rev_days_lbl: String = "2d" if is_m else "1d"
				var rv_lbl: String = ("Revise (-%d Qi · %s)" % [art_rev_cost, rev_days_lbl]) if (art_can_rev or art_rev_reason == "") else art_rev_reason
				var rv_btn: Button = ui_theme.make_button(rv_lbl, 10, art_can_rev, "jade")
				rv_btn.focus_mode = Control.FOCUS_NONE
				rv_btn.disabled = !art_can_rev
				rv_btn.pressed.connect(func() -> void: _do_act("revise_custom_art", aid, 0))
				arow.add_child(rv_btn)
				var tr_btn: Button = ui_theme.make_button("Transcribe Jade Slip (%d blank)" % blank_slips, 10, blank_slips > 0, "jade")
				tr_btn.focus_mode = Control.FOCUS_NONE
				tr_btn.pressed.connect(func() -> void: _do_act("transcribe_custom_art", aid, 0))
				arow.add_child(tr_btn)

				var cur_pids: Array = a.get("payload_ids", [])
				var is_swapping: bool = (_forge_swap_art_id == aid)
				if !is_m and int(a.get("revisions", 0)) >= 1 and !cur_pids.is_empty():
					var sw_btn: Button = ui_theme.make_button("Close Swap" if is_swapping else "Swap Payload (-8 Qi)", 10, is_swapping, "jade")
					sw_btn.focus_mode = Control.FOCUS_NONE
					sw_btn.pressed.connect(func() -> void:
						if _forge_swap_art_id == aid:
							_forge_swap_art_id = ""
							_forge_swap_old_pid = ""
						else:
							_forge_swap_art_id = aid
							_forge_swap_old_pid = str(cur_pids[0])
						_last_raw_key = ""
						refresh()
					)
					arow.add_child(sw_btn)

				if !is_m and can_fuse_realm and martial_count >= 2:
					if _forge_fuse_first_id.is_empty():
						var f_sel: Button = ui_theme.make_button("Fuse (Heji)", 10, false, "jade")
						f_sel.focus_mode = Control.FOCUS_NONE
						f_sel.pressed.connect(func() -> void:
							_forge_fuse_first_id = aid
							_last_raw_key = ""
							refresh()
						)
						arow.add_child(f_sel)
					elif _forge_fuse_first_id == aid:
						var f_clr: Button = ui_theme.make_button("Cancel Fusion", 10, true, "jade")
						f_clr.focus_mode = Control.FOCUS_NONE
						f_clr.pressed.connect(func() -> void:
							_forge_fuse_first_id = ""
							_last_raw_key = ""
							refresh()
						)
						arow.add_child(f_clr)
					else:
						var f_go: Button = ui_theme.make_button("Fuse w/ %s (-24 Qi · 4d)" % fuse_first_name, 10, qi_cur >= 24, "vermilion")
						f_go.focus_mode = Control.FOCUS_NONE
						f_go.pressed.connect(func() -> void:
							_do_act("fuse_custom_arts", JSON.stringify({"art_a": _forge_fuse_first_id, "art_b": aid}), 0)
						)
						arow.add_child(f_go)

				if sect_founded and !bool(a.get("is_engraved", false)) and engraved_ids.size() < 3:
					var en_btn: Button = ui_theme.make_button("Engrave Stele (%d/3)" % engraved_ids.size(), 10, false, "jade")
					en_btn.focus_mode = Control.FOCUS_NONE
					en_btn.pressed.connect(func() -> void: _do_act("engrave_sect_stele", aid, 0))
					arow.add_child(en_btn)

				var is_teaching: bool = (_forge_teach_art_id == aid)
				if !teachable_allies.is_empty():
					var tch_btn: Button = ui_theme.make_button("Close Teach" if is_teaching else "Teach Ally (-6 Qi)", 10, is_teaching, "jade")
					tch_btn.focus_mode = Control.FOCUS_NONE
					tch_btn.pressed.connect(func() -> void:
						_forge_teach_art_id = "" if _forge_teach_art_id == aid else aid
						_last_raw_key = ""
						refresh()
					)
					arow.add_child(tch_btn)

				var is_editing: bool = (_forge_edit_art_id == aid)
				var ren_btn: Button = ui_theme.make_button("Cancel Edit" if is_editing else "Rename", 10, is_editing, "jade")
				ren_btn.focus_mode = Control.FOCUS_NONE
				ren_btn.pressed.connect(func() -> void:
					if _forge_edit_art_id == aid:
						_forge_edit_art_id = ""
					else:
						_forge_edit_art_id = aid
						_forge_edit_name = str(a.get("name", ""))
						_forge_edit_callout = str(a.get("callout", ""))
					_last_raw_key = ""
					refresh()
				)
				arow.add_child(ren_btn)

				var arm_forget: bool = (_forge_confirm_forget_id == aid)
				var fg_btn: Button = ui_theme.make_button("Confirm Seal?" if arm_forget else "Seal / Forget", 10, arm_forget, "vermilion")
				fg_btn.focus_mode = Control.FOCUS_NONE
				fg_btn.pressed.connect(func() -> void:
					if _forge_confirm_forget_id == aid:
						_do_act("forget_custom_art", aid, 0)
					else:
						_forge_confirm_forget_id = aid
						_last_raw_key = ""
						refresh()
				)
				arow.add_child(fg_btn)
				avb.add_child(arow)

				if is_editing:
					var erow := HFlowContainer.new()
					erow.add_theme_constant_override("h_separation", 4)
					erow.add_theme_constant_override("v_separation", 4)
					var ne := LineEdit.new()
					ui_theme.style_input(ne, "jade")
					ne.placeholder_text = "New art name"
					ne.max_length = 40
					ne.custom_minimum_size = Vector2(140, 26)
					ne.text = _forge_edit_name
					ne.text_changed.connect(func(nt: String) -> void: _forge_edit_name = nt)
					erow.add_child(ne)
					var ce := LineEdit.new()
					ui_theme.style_input(ce, "jade")
					ce.placeholder_text = "Callout (optional)"
					ce.max_length = 24
					ce.custom_minimum_size = Vector2(120, 26)
					ce.text = _forge_edit_callout
					ce.text_changed.connect(func(ct: String) -> void: _forge_edit_callout = ct)
					erow.add_child(ce)
					var sv_btn: Button = ui_theme.make_button("Save", 10, true, "jade")
					sv_btn.focus_mode = Control.FOCUS_NONE
					sv_btn.pressed.connect(func() -> void:
						_release_forge_focus()
						_do_act("rename_custom_art", JSON.stringify({
							"id": aid,
							"name": _forge_edit_name.strip_edges(),
							"callout": _forge_edit_callout.strip_edges(),
						}), 0)
					)
					erow.add_child(sv_btn)
					avb.add_child(erow)

				if is_swapping and !cur_pids.is_empty():
					var srow1 := HFlowContainer.new()
					srow1.add_theme_constant_override("h_separation", 4)
					srow1.add_theme_constant_override("v_separation", 3)
					var sl1: Label = ui_theme.make_label(9)
					sl1.text = "Replace:"
					srow1.add_child(sl1)
					for opid_v in cur_pids:
						var opid: String = str(opid_v)
						var ob: Button = ui_theme.make_button(opid.replace("_", " ").capitalize(), 9, _forge_swap_old_pid == opid, "jade")
						ob.focus_mode = Control.FOCUS_NONE
						ob.pressed.connect(func() -> void:
							_forge_swap_old_pid = opid
							_last_raw_key = ""
							refresh()
						)
						srow1.add_child(ob)
					avb.add_child(srow1)
					var srow2 := HFlowContainer.new()
					srow2.add_theme_constant_override("h_separation", 4)
					srow2.add_theme_constant_override("v_separation", 3)
					var art_is_sp: bool = (str(a.get("delivery", "")) == "self_pulse")
					for np_v in all_payloads:
						if np_v is Dictionary:
							var npid: String = str(np_v.get("id", ""))
							if cur_pids.has(npid):
								continue
							if art_is_sp and np_v.get("self_pulse_summary", null) == null:
								continue
							var nb: Button = ui_theme.make_button("-> " + str(np_v.get("label", npid)), 9, false, "jade")
							nb.focus_mode = Control.FOCUS_NONE
							nb.tooltip_text = str(np_v.get("self_pulse_summary", "")) if art_is_sp else str(np_v.get("summary", ""))
							nb.pressed.connect(func() -> void:
								_do_act("swap_custom_art_payload", JSON.stringify({
									"id": aid,
									"old_payload": _forge_swap_old_pid,
									"new_payload": npid,
								}), 0)
							)
							srow2.add_child(nb)
					avb.add_child(srow2)

				if is_teaching and !teachable_allies.is_empty():
					var trow := HFlowContainer.new()
					trow.add_theme_constant_override("h_separation", 4)
					trow.add_theme_constant_override("v_separation", 3)
					for al_v in teachable_allies:
						if al_v is Dictionary:
							var al_sid: int = int(al_v.get("sid", 0))
							var al_lbl: String = "%s (%s)" % [str(al_v.get("name", "Ally")), str(al_v.get("role", "Ally"))]
							var ab: Button = ui_theme.make_button("Teach " + al_lbl, 9, qi_cur >= 6, "jade")
							ab.focus_mode = Control.FOCUS_NONE
							ab.pressed.connect(func() -> void:
								_do_act("teach_custom_art", JSON.stringify({"art_id": aid, "target_sid": al_sid}), 0)
							)
							trow.add_child(ab)
					avb.add_child(trow)

	# 3. Carried Scriptures & Cultivation Manuals
	var mh: Label = ui_theme.make_label(12)
	mh.text = "Carried Scriptures & Cultivation Manuals"
	mh.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(mh)

	var manuals: Array = d.get("manuals", [])
	if manuals.is_empty():
		var el: Label = ui_theme.make_label(10)
		el.text = "(No unstudied manuals carried in inventory.)"
		el.add_theme_color_override("font_color", Color.html("#8da6ad"))
		right_vbox.add_child(el)
	else:
		for man_v in manuals:
			if man_v is Dictionary:
				var man: Dictionary = man_v
				var sid: String = str(man.get("sid", 0))
				var b: Button = ui_theme.make_button("Study: " + str(man.get("name", "")), 10, false, "jade")
				b.focus_mode = Control.FOCUS_NONE
				b.alignment = HORIZONTAL_ALIGNMENT_LEFT
				b.pressed.connect(func() -> void: _do_act("use_manual", sid, 0))
				right_vbox.add_child(b)

	# 3. Fragmented Manuals (Canjuan) & Orthodox / Reverse Mode
	_append_phase3_manuals_cards(d)

	# 4. Slotted Techniques
	var th: Label = ui_theme.make_label(12)
	th.text = "Slotted Techniques"
	th.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(th)

	var techs: Array = d.get("techniques", [])
	for t_v in techs:
		if t_v is Dictionary:
			var t: Dictionary = t_v
			var tl: Label = ui_theme.make_label(10)
			tl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			var is_zero_qi: bool = bool(t.get("zero_qi", false))
			var is_ub: bool = bool(t.get("unbound_enhanced", false))
			var cost_tag: String = "0 Qi · Physical Art - World-Breaker!" if is_ub else ("0 Qi · Physical Martial Art" if is_zero_qi else "%d Qi" % int(t.get("qi_cost", 0)))
			tl.text = "[%d] %s (%s · %s) - %s" % [
				int(t.get("slot", 0)) + 1,
				str(t.get("name", "")),
				cost_tag,
				str(t.get("mastery", "")),
				str(t.get("description", "")),
			]
			if is_ub:
				tl.add_theme_color_override("font_color", Color.html("#ffd97d"))
			elif is_zero_qi:
				tl.add_theme_color_override("font_color", Color.html("#ffad85"))
			right_vbox.add_child(tl)


func _append_phase3_manuals_cards(d: Dictionary) -> void:
	var mr: Dictionary = d.get("manuals_ritual", {})
	if mr.is_empty():
		return

	# Orthodox vs Reversed toggle card
	var mcard: PanelContainer = ui_theme.make_card("jade", 8, 6)
	mcard.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var mv := VBoxContainer.new()
	mv.add_theme_constant_override("separation", 4)
	mcard.add_child(mv)

	var is_rev: bool = str(mr.get("mode", "orthodox")) == "reversed"
	var mh: Label = ui_theme.make_label(11)
	mh.text = "Circulation Mode: " + str(mr.get("mode_label", "Orthodox (Zhenglian)"))
	mh.add_theme_color_override("font_color", Color.html("#c8d8ff") if is_rev else Color.html("#8ee8c8"))
	mv.add_child(mh)

	var mdesc: Label = ui_theme.make_label(10)
	mdesc.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	mdesc.text = str(mr.get("mode_summary", ""))
	mdesc.add_theme_color_override("font_color", Color.html("#a7bcc2"))
	mv.add_child(mdesc)

	var tbtn: Button = ui_theme.make_button(
		"Return to Orthodox (Zhenglian)" if is_rev else "Reverse Meridians (Nilian +25% Burst)",
		10,
		is_rev,
		"vermilion" if is_rev else "jade"
	)
	tbtn.focus_mode = Control.FOCUS_NONE
	tbtn.set_meta("tut_id", "btn:toggle_cult_mode")
	tbtn.pressed.connect(func() -> void: _do_act("toggle_cultivation_mode", "", 0))
	mv.add_child(tbtn)
	right_vbox.add_child(mcard)

	# Fragmented Manuals (Canjuan) card
	var fcard: PanelContainer = ui_theme.make_card("jade", 8, 6)
	fcard.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var fv := VBoxContainer.new()
	fv.add_theme_constant_override("separation", 4)
	fcard.add_child(fv)

	var fh: Label = ui_theme.make_label(11)
	fh.text = "Fragmented Manuals (Canjuan) · Deduced %d · Deviations %d" % [
		int(mr.get("deduction_successes", 0)),
		int(mr.get("deduction_deviations", 0)),
	]
	fh.add_theme_color_override("font_color", Color.html("#f2da8c"))
	fv.add_child(fh)

	var sets: Array = mr.get("sets", [])
	for sv in sets:
		if not (sv is Dictionary):
			continue
		var s: Dictionary = sv
		var sid: String = str(s.get("id", ""))
		var parts: Array = s.get("parts", [false, false, false])
		var tag_u := "[U]" if (parts.size() > 0 and bool(parts[0])) else "[ ]"
		var tag_m := "[M]" if (parts.size() > 1 and bool(parts[1])) else "[ ]"
		var tag_l := "[L]" if (parts.size() > 2 and bool(parts[2])) else "[ ]"
		var done: bool = bool(s.get("completed", false))
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 6)
		var lbl: Label = ui_theme.make_label(10)
		lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		lbl.text = "%s  %s%s%s%s" % [str(s.get("name", sid)), tag_u, tag_m, tag_l, " ✓" if done else ""]
		lbl.add_theme_color_override("font_color", Color.html("#6ee8c2") if done else Color.html("#f2f4f0"))
		row.add_child(lbl)

		if bool(s.get("can_assemble", false)):
			var ab: Button = ui_theme.make_button("Assemble 3/3", 10, true, "jade")
			ab.set_meta("tut_id", "btn:assemble_manual")
			ab.focus_mode = Control.FOCUS_NONE
			ab.pressed.connect(func() -> void: _do_act("assemble_manual", sid, 0))
			row.add_child(ab)
		elif bool(s.get("can_deduce", false)):
			var db: Button = ui_theme.make_button("Deduce (%d%%)" % int(s.get("deduce_chance", 40)), 10, false, "vermilion")
			db.focus_mode = Control.FOCUS_NONE
			db.pressed.connect(func() -> void: _do_act("deduce_manual", sid, 0))
			row.add_child(db)
		fv.add_child(row)
	right_vbox.add_child(fcard)
