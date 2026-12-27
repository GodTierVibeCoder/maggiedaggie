extends Control
## Lightweight collapsible Dev & Playtest Sandbox Drawer (F12 on PC / Settings button on Mobile).
## Zero simulation overhead when closed; provides 1-click setups for testing breakthroughs,
## Rootless/Dantian forks, Market Bazaar stalls, workstations, loot rings, and dungeon refreshes.

signal action_executed(res: Dictionary)
signal poi_finder_requested()
signal closed()

var ui_theme
var sim: XianluSim
var panel: PanelContainer
var status_lbl: Label
var scroll: ScrollContainer
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1.0, -1.0)


func setup(p_theme, p_sim: XianluSim) -> void:
	ui_theme = p_theme
	sim = p_sim
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	z_index = 49
	visible = false

	panel = ui_theme.make_panel(10, true)
	panel.mouse_filter = Control.MOUSE_FILTER_STOP
	add_child(panel)

	var vbox := VBoxContainer.new()
	vbox.add_theme_constant_override("separation", 6)
	panel.add_child(vbox)

	var hdr := HBoxContainer.new()
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.gui_input.connect(_on_hdr_input)
	vbox.add_child(hdr)

	var title: Label = ui_theme.make_label(13)
	title.text = "⠿ Dev / Playtest Sandbox (F12)"
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title.mouse_filter = Control.MOUSE_FILTER_PASS
	title.add_theme_color_override("font_color", Color.html("#f2da8c"))
	hdr.add_child(title)

	var close_btn: Button = ui_theme.make_button("✕", 11, false)
	close_btn.focus_mode = Control.FOCUS_NONE
	close_btn.custom_minimum_size = Vector2(28, 24)
	close_btn.pressed.connect(func() -> void:
		visible = false
		closed.emit()
	)
	hdr.add_child(close_btn)

	status_lbl = ui_theme.make_label(10)
	status_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	status_lbl.text = "1-click playtest tools. Zero overhead while closed."
	status_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8"))
	vbox.add_child(status_lbl)

	var arena_box := VBoxContainer.new()
	arena_box.add_theme_constant_override("separation", 4)
	vbox.add_child(arena_box)

	var arena_top := HBoxContainer.new()
	arena_top.add_theme_constant_override("separation", 6)
	arena_box.add_child(arena_top)

	var btn_enter_arena: Button = ui_theme.make_button("★ Teleport to Dev Playtest Arena Map", 11, true)
	btn_enter_arena.focus_mode = Control.FOCUS_NONE
	btn_enter_arena.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	btn_enter_arena.custom_minimum_size = Vector2(0, 34)
	btn_enter_arena.pressed.connect(func() -> void: _run("enter_dev_arena", ""))
	arena_top.add_child(btn_enter_arena)

	var btn_leave_arena: Button = ui_theme.make_button("↩ Return to Previous Map", 11, false)
	btn_leave_arena.focus_mode = Control.FOCUS_NONE
	btn_leave_arena.custom_minimum_size = Vector2(0, 34)
	btn_leave_arena.pressed.connect(func() -> void: _run("leave_dev_arena", ""))
	arena_top.add_child(btn_leave_arena)

	var arena_sub := HBoxContainer.new()
	arena_sub.add_theme_constant_override("separation", 6)
	arena_box.add_child(arena_sub)

	var btn_reset_fog: Button = ui_theme.make_button("Reset Fog & Signpost Test", 11, false)
	btn_reset_fog.focus_mode = Control.FOCUS_NONE
	btn_reset_fog.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	btn_reset_fog.custom_minimum_size = Vector2(0, 28)
	btn_reset_fog.pressed.connect(func() -> void: _run("reset_poi_fog", ""))
	arena_sub.add_child(btn_reset_fog)

	var btn_open_poi: Button = ui_theme.make_button("Open POI Finder (Bksp)", 11, false)
	btn_open_poi.focus_mode = Control.FOCUS_NONE
	btn_open_poi.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	btn_open_poi.custom_minimum_size = Vector2(0, 28)
	btn_open_poi.pressed.connect(func() -> void:
		visible = false
		closed.emit()
		poi_finder_requested.emit()
	)
	arena_sub.add_child(btn_open_poi)

	scroll = ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	vbox.add_child(scroll)

	var grid := GridContainer.new()
	grid.columns = 2
	grid.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	grid.add_theme_constant_override("h_separation", 6)
	grid.add_theme_constant_override("v_separation", 6)
	scroll.add_child(grid)

	var buttons := [
		["Fill to Bottleneck", "fill_bottleneck", ""],
		["+1 Major Realm (Popup)", "force_breakthrough", ""],
		["Demo Qi Ceremony", "demo_ceremony", "qi"],
		["Demo Body Ceremony", "demo_ceremony", "body"],
		["Demo Soul Ceremony", "demo_ceremony", "soul"],
		["Demo Sect Induction", "demo_ceremony", "sect"],
		["Rootless Peak Body (9th)", "set_rootless_peak", ""],
		["+1 Unbound Limit-Break", "force_unbound_breakthrough", ""],
		["Shatter Lower Dantian", "shatter_dantian", ""],
		["Shatter + 3 Rebuild Routes", "grant_dantian_routes", ""],
		["Restore Dantian & Meridians", "heal_dantian", ""],
		["Spawn 7 Workstations + Mats", "spawn_workstations", ""],
		["Spawn Bazaar Stalls & Vendors", "spawn_bazaar", ""],
		["8-Profession Apparel Lineup", "spawn_professions_lineup", ""],
		["Sprite Revamp Gallery", "demo_sprite_revamp", ""],
		["Demo Overworld Landmarks", "demo_overworld_landmarks", ""],
		["Demo Trade Stall & Cart", "demo_trade_stall", ""],
		["Demo Dialogue NPCs", "demo_dialogue_npc", ""],
		["Drop 10-Item Stack + Rings", "spawn_loot_ring", ""],
		["Full Heal + Persona Popups", "boost_persona_heal", ""],
		["Weiya + 4 Trumps", "spawn_weiya_test", ""],
		["Lv.100 Skills + 6 Life + 8× XP", "demo_skills_100", ""],
		["4 Sect Trials + Evil Infiltrator", "spawn_sect_trials", ""],
		["Mythic 420×260 + 9★ Atlas", "generate_mythic_atlas", ""],
		["3×3 Capital (Overworld)", "warp_capital_overworld", ""],
		["Capital Gate Toll", "warp_capital_gate", ""],
		["Enter Imperial Capital", "warp_capital_interior", ""],
		["4-Tile Multi-Peak Sect", "warp_grand_sect", ""],
		["Demo Biaoju Cart Ambush", "demo_biaoju_ambush", ""],
		["Seed Atlas Rumors & Siege (M)", "demo_atlas_rumors", ""],
		["Spawn Party (Shift+C)", "demo_spawn_party", ""],
		["Demo Death Continuity Screen", "demo_trigger_death", ""],
		["Enter Ten-Hall Diyu Trial", "demo_enter_diyu", ""],
		["Crime: Gong + Ring + Fence", "demo_crime_setup", ""],
		["Cycle Town Alert (Lv 0→3)", "cycle_town_alert", ""],
		["Trigger Arrest Confrontation", "trigger_arrest_demo", ""],
		["Phase 5 Profiles & Mirror", "demo_phase5_profiles", ""],
		["Phase 6 Jianghu & Titles Demo", "demo_phase6_jianghu", ""],
		["Phase 7 Sect/War/Exam/Eco Demo", "demo_phase7_studios", ""],
		["Phase 8 Crucibles, Soul & Gate", "demo_phase8_ascension", ""],
		["Phase 9A Heaven Continents", "demo_phase9_heaven", ""],
		["Phase 9B Sprites & 2x2 Bosses", "demo_phase9b_sprites", ""],
		["Phase 25 Part VII Wacky Minis", "demo_part7_wacky", ""],
		["Reset Local Dungeon Refresh", "refresh_dungeon", ""],
	]
	for item in buttons:
		var lbl: String = str(item[0])
		var cmd: String = str(item[1])
		var arg: String = str(item[2])
		var b: Button = ui_theme.make_button(lbl, 11, false)
		b.focus_mode = Control.FOCUS_NONE
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		b.custom_minimum_size = Vector2(0, 32)
		b.pressed.connect(func() -> void: _run(cmd, arg))
		grid.add_child(b)

	ui_theme.configure_touch_scroll(scroll)
	apply_layout()


func _run(cmd: String, arg: String) -> void:
	if sim == null:
		return
	var raw: String = sim.dev_sandbox_action(cmd, arg)
	var parsed: Variant = JSON.parse_string(raw)
	if parsed is Dictionary:
		var ok: bool = bool(parsed.get("ok", false))
		var msg: String = str(parsed.get("message", ""))
		status_lbl.text = msg
		status_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8") if ok else Color.html("#ffb4a1"))
		if ok and cmd in ["demo_ceremony", "force_breakthrough", "force_unbound_breakthrough"]:
			visible = false
			closed.emit()
		action_executed.emit(parsed)


func toggle_open() -> void:
	visible = not visible
	if visible:
		apply_layout()
		move_to_front()
		if ui_theme != null:
			var bg: Color = ui_theme.role("ui_background")
			ui_theme.set_panel_bg(panel, Color(bg.r, bg.g, bg.b, 0.97), Color.html("#caa95c"))
	else:
		closed.emit()


func open_panel() -> void:
	visible = true
	apply_layout()
	move_to_front()
	if ui_theme != null:
		var bg: Color = ui_theme.role("ui_background")
		ui_theme.set_panel_bg(panel, Color(bg.r, bg.g, bg.b, 0.97), Color.html("#caa95c"))


func apply_layout() -> void:
	if panel == null:
		return
	var vp: Vector2 = get_viewport_rect().size
	if vp.x <= 10.0 or vp.y <= 10.0:
		return
	var w: float = clampf(vp.x * 0.48, 380.0, 560.0)
	var h: float = clampf(vp.y * 0.74, 290.0, 440.0)
	w = minf(w, vp.x - 16.0)
	h = minf(h, vp.y - 16.0)
	var pos := Vector2.ZERO
	if _custom_pos.x >= 0.0:
		pos = Vector2(
			clampf(_custom_pos.x, 4.0, vp.x - w - 4.0),
			clampf(_custom_pos.y, 4.0, vp.y - h - 4.0)
		)
	else:
		pos = Vector2((vp.x - w) * 0.5, maxf(12.0, (vp.y - h) * 0.35))
	panel.anchor_left = 0.0
	panel.anchor_right = 0.0
	panel.anchor_top = 0.0
	panel.anchor_bottom = 0.0
	panel.offset_left = pos.x
	panel.offset_top = pos.y
	panel.offset_right = pos.x + w
	panel.offset_bottom = pos.y + h
	if status_lbl != null:
		status_lbl.custom_minimum_size = Vector2(maxf(180.0, w - 24.0), 0.0)
	if scroll != null:
		scroll.custom_minimum_size = Vector2(maxf(180.0, w - 24.0), maxf(110.0, h - 152.0))


func _on_hdr_input(ev: InputEvent) -> void:
	if ev is InputEventMouseButton and ev.button_index == MOUSE_BUTTON_LEFT and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
		if ev.pressed:
			_dragging = true
			_drag_offset = ev.global_position - panel.position
		else:
			_dragging = false
	elif ev is InputEventMouseMotion and _dragging and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
		_custom_pos = ev.global_position - _drag_offset
		apply_layout()
	elif ev is InputEventScreenTouch and ev.index == 0:
		if ev.pressed:
			_dragging = true
			_drag_offset = ev.position - panel.position
		else:
			_dragging = false
	elif ev is InputEventScreenDrag and _dragging and ev.index == 0:
		_custom_pos = panel.position + ev.relative
		apply_layout()
		get_viewport().set_input_as_handled()
