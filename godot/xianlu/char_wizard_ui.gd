extends PanelContainer
## 5-Stage Character Creation & World Forge Wizard (Desktop 1280x720+ & Mobile 800x360).
## All Destiny point-buy math, random rollers, boon/flaw conflicts, density scaling,
## and custom sect history live in Rust (`sim_core::destiny`, `scenarios`, `world_history`).

const STAGE_LABELS := ["Origin", "Vessel & Face", "Root & Flaws", "Clan Family", "World & Sects"]
const DENSITY_STEPS := [60, 100, 150, 200]
const EMERGE_STEPS := [0, 100, 250]

var sim: XianluSim
var mods_dir := ""

var _theme
var _callbacks := {}
var _col_bg := Color(0.05, 0.08, 0.11, 1.0)
var _col_panel := Color(0.09, 0.13, 0.17, 1.0)
var _col_hi := Color(0.85, 0.70, 0.36, 1.0)
var _col_text := Color(0.91, 0.89, 0.82, 1.0)
var _col_dim := Color(0.58, 0.64, 0.68, 1.0)
var _col_teal := Color(0.30, 0.79, 0.69, 1.0)
var _col_danger := Color(0.88, 0.35, 0.35, 1.0)
var _col_good := Color(0.39, 0.83, 0.56, 1.0)

var _compact := false
var _stage := 0
var _stage3_mobile_tab := 0
var _scenario_filter := "all"
var _syncing := false
var _last_eval: Dictionary = {}
var char_options_data: Dictionary = {}

# Core character state
var char_world_seed := 42
var char_portrait_seed := 1
var char_age := 19
var char_selected_scenario_id := "lone_wanderer"
var char_selected_species_id := "human"
var char_selected_root_id := "triple_root"
var char_selected_physique_id := "none"
var char_selected_boons: Array[String] = []
var char_selected_flaws: Array[String] = []
var char_portrait_part_idx: Array[int] = []
var _portrait_pinned: Array[bool] = []
var _portrait_transforms: Dictionary = {}
var _portrait_layer_tab := 0
var _portrait_tab_btns: Array[Button] = []
var _portrait_preset_opt: OptionButton
var _portrait_share_edit: LineEdit
var _portrait_share_status: Label
var _family_thumb_caches: Array = []
var char_color_idx: Dictionary = {
	"skin": -1, "hair": -1, "hair_sub": -1, "eyes": -1,
	"eyes_right": -1, "cloth": -1, "trim": -1, "ornament": -1,
}
var char_family_entries: Array[Dictionary] = []

# World Forge & Custom Sects state
var density_settlement := 100
var density_liveliness := 100
var density_realms := 100
var custom_sects: Array[Dictionary] = []
var custom_sect_fate_anchor := false
var weaver_playing := false
var weaver_accum := 0.0
var weaver_current_year := 0
var weaver_target_years := 400
var weaver_category := 0
var weaver_initialized_key := ""
var _weaver_map_cache := []
var _last_weaver_sects_status: Array = []

# Phase 3 Same-World / One-Way Retirement mode (never mutates Title-Screen flow!)
var same_world_mode := false
var same_world_retire := false
var same_world_skip_years := 0

# Header & Footer nodes
var _step_btns: Array[Button] = []
var _btn_rand_all: Button
var _destiny_panel: PanelContainer
var _destiny_lbl: Label
var _stage_containers: Array[Control] = []
var _btn_title: Button
var _btn_prev: Button
var _chk_sandbox: CheckBox
var _chk_tutorial: CheckBox
var _summary_lbl: Label
var _btn_next: Button
var _btn_embark: Button

# Stage 1 nodes
var _scen_filter_btns: Array[Button] = []
var _scen_grid: GridContainer
var _scen_scroll: ScrollContainer
var _char_mode_opt: OptionButton
var _char_death_opt: OptionButton
var _char_bg_opt: OptionButton

# Stage 2 nodes
var _portrait_frame: PanelContainer
var _portrait_tex: TextureRect
var _portrait_cache := []
var _actor_frame: PanelContainer
var _actor_tex: TextureRect
var _actor_cache := []
var _stat_bars: Dictionary = {}
var _stat_vals: Dictionary = {}
var _derived_lbl: Label
var _name_edit: LineEdit
var _sex_opt: OptionButton
var _age_lbl: Label
var _species_flow: HFlowContainer
var _species_note_lbl: Label
var _trait1_opt: OptionButton
var _trait2_opt: OptionButton
var _portrait_slots_vbox: VBoxContainer
var _portrait_slot_lbls: Array[Label] = []
var _color_lbls: Dictionary = {}
var _color_swatches: Dictionary = {}
var _s2_left_scroll: ScrollContainer
var _s2_right_scroll: ScrollContainer

# Stage 3 nodes
var _s3_subtab_row: HBoxContainer
var _s3_subtab_btns: Array[Button] = []
var _s3_cols_box: HBoxContainer
var _s3_col_panels: Array[PanelContainer] = []
var _s3_root_vbox: VBoxContainer
var _s3_boon_vbox: VBoxContainer
var _s3_flaw_vbox: VBoxContainer
var _s3_root_scroll: ScrollContainer
var _s3_boon_scroll: ScrollContainer
var _s3_flaw_scroll: ScrollContainer
var _s3_rootless_banner: PanelContainer

# Stage 4 nodes
var _clan_edit: LineEdit
var _family_rows_vbox: VBoxContainer
var _family_scroll: ScrollContainer
var _family_count_lbl: Label

# Stage 5 nodes
var _s5_new_world_split: HBoxContainer
var _s5_same_world_card: PanelContainer
var _s5_same_world_lbl: Label
var _s5_skip_btns: Array[Button] = []
var _s5_left_scroll: ScrollContainer
var _s5_right_scroll: ScrollContainer
var _size_btns_row: HFlowContainer
var _size_id := "continental"
var _seed_edit: LineEdit
var _density_lbls: Dictionary = {}
var _weaver_span_opt: OptionButton
var _weaver_play_btn: Button
var _weaver_status_lbl: Label
var _weaver_counts_lbl: Label
var _weaver_map_tex: TextureRect
var _sect_pick_xy := Vector2i(-1, -1)
var _sect_pick_lbl: Label
var _last_weaver_dims := Vector2i.ZERO
var _weaver_cat_btns: Array[Button] = []
var _weaver_legend_lbl: Label
var _sect_name_edit: LineEdit
var _sect_trad_opt: OptionButton
var _sect_elem_opt: OptionButton
var _sect_yr_opt: OptionButton
var _sect_fate_btn: Button
var _sect_list_vbox: VBoxContainer
var _sect_count_lbl: Label


func build(theme, callbacks: Dictionary) -> void:
	_theme = theme
	_callbacks = callbacks
	visible = false
	clip_contents = true
	anchor_left = 0.03
	anchor_right = 0.97
	anchor_top = 0.03
	anchor_bottom = 0.97

	if _theme != null:
		_theme.apply_panel_material(self, "lacquer", 10)
	else:
		var style := StyleBoxFlat.new()
		style.bg_color = _col_bg
		style.border_color = _col_hi
		style.set_border_width_all(2)
		style.content_margin_left = 10
		style.content_margin_right = 10
		style.content_margin_top = 8
		style.content_margin_bottom = 8
		add_theme_stylebox_override("panel", style)

	var root_vbox := VBoxContainer.new()
	root_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	root_vbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	root_vbox.add_theme_constant_override("separation", 6)
	add_child(root_vbox)

	_build_header(root_vbox)

	var body_host := Control.new()
	body_host.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	body_host.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body_host.clip_contents = true
	root_vbox.add_child(body_host)

	for i in 5:
		var st := VBoxContainer.new()
		st.set_anchors_preset(Control.PRESET_FULL_RECT)
		st.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		st.size_flags_vertical = Control.SIZE_EXPAND_FILL
		st.add_theme_constant_override("separation", 6)
		st.visible = (i == 0)
		body_host.add_child(st)
		_stage_containers.append(st)

	_build_stage1(_stage_containers[0])
	_build_stage2(_stage_containers[1])
	_build_stage3(_stage_containers[2])
	_build_stage4(_stage_containers[3])
	_build_stage5(_stage_containers[4])

	_build_footer(root_vbox)
	if _theme != null:
		_style_inputs_recursive(self)


func _style_inputs_recursive(node: Node) -> void:
	for child in node.get_children():
		if child is LineEdit or child is OptionButton:
			_theme.style_input(child, "lacquer")
		_style_inputs_recursive(child)


func _build_header(parent: VBoxContainer) -> void:
	var hdr := HBoxContainer.new()
	hdr.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hdr.add_theme_constant_override("separation", 6)
	parent.add_child(hdr)

	var step_scroll := ScrollContainer.new()
	step_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	step_scroll.custom_minimum_size = Vector2(0, 38)
	step_scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	hdr.add_child(step_scroll)

	var step_row := HBoxContainer.new()
	step_row.add_theme_constant_override("separation", 5)
	step_scroll.add_child(step_row)

	for i in STAGE_LABELS.size():
		var idx: int = i
		var btn: Button = _theme.make_button("%d. %s" % [i + 1, STAGE_LABELS[i]], 12, i == 0)
		btn.custom_minimum_size = Vector2(0, 32)
		btn.pressed.connect(func() -> void: set_stage(idx))
		step_row.add_child(btn)
		_step_btns.append(btn)

	_btn_rand_all = _theme.make_button("🎲 Randomize All", 12, false)
	_btn_rand_all.custom_minimum_size = Vector2(0, 32)
	_btn_rand_all.tooltip_text = "Roll a complete legal character within the strict Destiny budget"
	_btn_rand_all.pressed.connect(_on_full_randomize)
	hdr.add_child(_btn_rand_all)

	_destiny_panel = _make_card_panel(_col_panel, _col_hi, 6, 4)
	hdr.add_child(_destiny_panel)
	_destiny_lbl = _theme.make_label(13)
	_destiny_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	_destiny_lbl.text = "Destiny: +5 pts"
	_destiny_panel.add_child(_destiny_lbl)


func _build_footer(parent: VBoxContainer) -> void:
	var foot := HBoxContainer.new()
	foot.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	foot.add_theme_constant_override("separation", 8)
	parent.add_child(foot)

	_btn_title = _theme.make_button("Title (Esc)", 12, false)
	_btn_title.custom_minimum_size = Vector2(0, 34)
	_btn_title.pressed.connect(func() -> void:
		if same_world_mode:
			same_world_mode = false
			same_world_retire = false
			same_world_skip_years = 0
			if _callbacks.has("cancel_same_world"):
				_callbacks.cancel_same_world.call()
			elif _callbacks.has("show_title"):
				_callbacks.show_title.call()
		elif _callbacks.has("show_title"):
			_callbacks.show_title.call()
	)
	foot.add_child(_btn_title)

	_btn_prev = _theme.make_button("← Back", 12, false)
	_btn_prev.custom_minimum_size = Vector2(0, 34)
	_btn_prev.pressed.connect(func() -> void: set_stage(maxi(0, _stage - 1)))
	foot.add_child(_btn_prev)

	_chk_sandbox = CheckBox.new()
	_chk_sandbox.text = "Unbound Sandbox (allow negative)"
	_chk_sandbox.button_pressed = false
	_chk_sandbox.add_theme_color_override("font_color", _col_text)
	_chk_sandbox.add_theme_color_override("icon_normal_color", _col_hi)
	_chk_sandbox.toggled.connect(func(_on: bool) -> void:
		_refresh_stage2_species()
		update_preview()
	)
	foot.add_child(_chk_sandbox)

	_chk_tutorial = CheckBox.new()
	_chk_tutorial.text = "Guided Tutorial"
	_chk_tutorial.button_pressed = false
	_chk_tutorial.add_theme_color_override("font_color", _col_text)
	_chk_tutorial.add_theme_color_override("icon_normal_color", _col_hi)
	_chk_tutorial.toggled.connect(func(_on: bool) -> void: update_preview())
	foot.add_child(_chk_tutorial)

	_summary_lbl = _theme.make_label(11)
	_summary_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_summary_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	_summary_lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	foot.add_child(_summary_lbl)

	_btn_next = _theme.make_button("Next Stage →", 13, true)
	_btn_next.custom_minimum_size = Vector2(124, 34)
	_btn_next.pressed.connect(func() -> void: set_stage(mini(4, _stage + 1)))
	foot.add_child(_btn_next)

	_btn_embark = _theme.make_button("Embark Into the Jianghu", 13, true)
	_btn_embark.custom_minimum_size = Vector2(170, 34)
	_btn_embark.pressed.connect(_on_embark)
	foot.add_child(_btn_embark)


# ---------------------------------------------------------------------------
# Stage 1, Origin & Fate Scenario
# ---------------------------------------------------------------------------
func _build_stage1(root: VBoxContainer) -> void:
	var heading := _make_stage_heading(
		"Stage 1 · Origin & Fate Scenario",
		"Base Destiny Budget: 5 pts, balance heavenly gifts with Karmic Flaws!"
	)
	root.add_child(heading)

	var bar := HFlowContainer.new()
	bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	bar.add_theme_constant_override("h_separation", 6)
	bar.add_theme_constant_override("v_separation", 4)
	root.add_child(bar)

	for pair in [["all", "All"], ["mortal", "Mortal & Jianghu"], ["sect", "Sect & Court"], ["weird", "Non-Human & Weird"]]:
		var fid: String = str(pair[0])
		var flbl: String = str(pair[1])
		var cb: Button = _theme.make_button(flbl, 11, fid == "all")
		cb.custom_minimum_size = Vector2(0, 30)
		cb.pressed.connect(func() -> void:
			_scenario_filter = fid
			_rebuild_scenario_cards()
		)
		bar.add_child(cb)
		_scen_filter_btns.append(cb)

	var sp := Control.new()
	sp.custom_minimum_size = Vector2(12, 0)
	bar.add_child(sp)

	_char_bg_opt = OptionButton.new()
	_char_bg_opt.custom_minimum_size = Vector2(190, 30)
	_char_bg_opt.tooltip_text = "Starting loadout background"
	_char_bg_opt.item_selected.connect(func(_i: int) -> void: update_preview())
	bar.add_child(_char_bg_opt)

	_char_mode_opt = OptionButton.new()
	_char_mode_opt.custom_minimum_size = Vector2(175, 30)
	_char_mode_opt.add_item("Wandering Cultivator", 0)
	_char_mode_opt.add_item("Found a Sect (Colony)", 1)
	_char_mode_opt.item_selected.connect(func(_i: int) -> void: update_preview())
	bar.add_child(_char_mode_opt)

	_char_death_opt = OptionButton.new()
	_char_death_opt.custom_minimum_size = Vector2(165, 30)
	_char_death_opt.add_item("Lineage Save", 0)
	_char_death_opt.add_item("Permadeath (Ironman)", 1)
	_char_death_opt.item_selected.connect(func(_i: int) -> void: update_preview())
	bar.add_child(_char_death_opt)

	_scen_scroll = ScrollContainer.new()
	_scen_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_scen_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_scen_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	root.add_child(_scen_scroll)
	_theme.configure_touch_scroll(_scen_scroll)

	_scen_grid = GridContainer.new()
	_scen_grid.columns = 3
	_scen_grid.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_scen_grid.add_theme_constant_override("h_separation", 8)
	_scen_grid.add_theme_constant_override("v_separation", 8)
	_scen_scroll.add_child(_scen_grid)


func _rebuild_scenario_cards() -> void:
	if _scen_grid == null:
		return
	for c in _scen_grid.get_children():
		_scen_grid.remove_child(c)
		c.queue_free()
	var filter_ids := ["all", "mortal", "sect", "weird"]
	for i in _scen_filter_btns.size():
		if i < filter_ids.size():
			_theme.restyle_button(_scen_filter_btns[i], _col_bg, _col_panel, _col_hi, _col_text, _col_dim, filter_ids[i] == _scenario_filter, 11)
	var list: Array = char_options_data.get("scenarios", [])
	for raw in list:
		var sc: Dictionary = raw
		var cat := str(sc.get("category", "mortal"))
		if _scenario_filter != "all" and cat != _scenario_filter:
			continue
		var sid := str(sc.get("id", ""))
		var is_sel := (sid == char_selected_scenario_id)
		var is_rootless := (sid == "rootless_body_temperer")
		var border := _col_teal if (is_rootless and is_sel) else (_col_hi if is_sel else (_col_teal * 0.65 if is_rootless else _col_dim * 0.65))
		var bg := Color(0.11, 0.21, 0.20, 1.0) if (is_rootless and is_sel) else (Color(0.16, 0.14, 0.09, 1.0) if is_sel else _col_panel)
		var card := _make_card_panel(bg, border, 8, 6)
		card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		var vb := VBoxContainer.new()
		vb.add_theme_constant_override("separation", 3)
		card.add_child(vb)

		var top := HBoxContainer.new()
		top.add_theme_constant_override("separation", 6)
		vb.add_child(top)
		var nm_lbl: Label = _theme.make_label(13 if not _compact else 11)
		nm_lbl.text = str(sc.get("name", sid))
		nm_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		nm_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		nm_lbl.add_theme_color_override("font_color", _col_hi if is_sel else _col_text)
		top.add_child(nm_lbl)

		var diff_lbl: Label = _theme.make_label(10)
		diff_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
		var diff_s := str(sc.get("difficulty", "Normal"))
		diff_lbl.text = "[%s]" % diff_s
		var dcol := _col_danger if diff_s == "Unforgiving" else (Color(0.91, 0.66, 0.29) if diff_s in ["Hard", "Challenging"] else (_col_good if diff_s == "Easy" else _col_teal))
		diff_lbl.add_theme_color_override("font_color", dcol)
		top.add_child(diff_lbl)

		var desc_lbl: Label = _theme.make_label(11 if not _compact else 10)
		desc_lbl.text = str(sc.get("description", ""))
		desc_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		desc_lbl.add_theme_color_override("font_color", _col_dim)
		vb.add_child(desc_lbl)

		var tag_row := HBoxContainer.new()
		tag_row.add_theme_constant_override("separation", 6)
		vb.add_child(tag_row)
		var pts_lbl: Label = _theme.make_label(10)
		pts_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
		pts_lbl.text = "Budget: %d pts" % int(sc.get("destiny_points", 5))
		pts_lbl.add_theme_color_override("font_color", _col_hi)
		tag_row.add_child(pts_lbl)
		if is_rootless:
			var rtag: Label = _theme.make_label(10)
			rtag.autowrap_mode = TextServer.AUTOWRAP_OFF
			rtag.text = "★ Body-God Path"
			rtag.add_theme_color_override("font_color", _col_teal)
			tag_row.add_child(rtag)

		var pick_btn: Button = _theme.make_button("✓ Selected" if is_sel else "Choose Origin", 11, is_sel)
		pick_btn.custom_minimum_size = Vector2(0, 28)
		pick_btn.pressed.connect(func() -> void: _select_scenario(sid))
		vb.add_child(pick_btn)

		_scen_grid.add_child(card)
	_theme.configure_touch_scroll(_scen_scroll)


func _select_scenario(sid: String) -> void:
	char_selected_scenario_id = sid
	var sc := _find_by_id(char_options_data.get("scenarios", []), sid)
	if not sc.is_empty():
		char_selected_species_id = str(sc.get("species", "human"))
		var lock_r := str(sc.get("locked_spirit_root", ""))
		if lock_r != "":
			char_selected_root_id = lock_r
		_chk_tutorial.button_pressed = bool(sc.get("tutorial", false))
	_rebuild_scenario_cards()
	_refresh_stage2_species()
	_rebuild_stage3_lists()
	update_preview()


# ---------------------------------------------------------------------------
# Stage 2, Vessel, Species & 24-Layer Pixel Portrait Studio
# ---------------------------------------------------------------------------
func _build_stage2(root: VBoxContainer) -> void:
	root.add_child(_make_stage_heading(
		"Stage 2 · Vessel, Species & 24-Layer Pixel Portrait Studio",
		"Reroll World never overwrites your portrait seed!"
	))

	var split := HBoxContainer.new()
	split.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	split.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_theme_constant_override("separation", 10)
	root.add_child(split)

	_s2_left_scroll = ScrollContainer.new()
	_s2_left_scroll.custom_minimum_size = Vector2(300, 0)
	_s2_left_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_s2_left_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	split.add_child(_s2_left_scroll)
	_theme.configure_touch_scroll(_s2_left_scroll)

	var left_pane := _make_card_panel(_col_panel, _col_dim * 0.7, 10, 6)
	left_pane.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_s2_left_scroll.add_child(left_pane)
	var lvb := VBoxContainer.new()
	lvb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	lvb.add_theme_constant_override("separation", 6)
	left_pane.add_child(lvb)

	var pic_row := HBoxContainer.new()
	pic_row.alignment = BoxContainer.ALIGNMENT_CENTER
	pic_row.add_theme_constant_override("separation", 8)
	lvb.add_child(pic_row)

	_portrait_frame = _make_card_panel(Color(0.05, 0.08, 0.11, 1.0), _col_hi, 4, 2)
	_portrait_tex = TextureRect.new()
	_portrait_tex.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	_portrait_tex.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	_portrait_tex.custom_minimum_size = Vector2(160, 160)
	_portrait_frame.add_child(_portrait_tex)
	pic_row.add_child(_portrait_frame)

	_actor_frame = _make_card_panel(Color(0.05, 0.08, 0.11, 1.0), _col_dim, 4, 2)
	_actor_frame.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_actor_tex = TextureRect.new()
	_actor_tex.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	_actor_tex.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	_actor_tex.custom_minimum_size = Vector2(84, 84)
	_actor_frame.add_child(_actor_tex)
	pic_row.add_child(_actor_frame)

	var pbtns := HBoxContainer.new()
	pbtns.alignment = BoxContainer.ALIGNMENT_CENTER
	pbtns.add_theme_constant_override("separation", 6)
	lvb.add_child(pbtns)
	var b_reroll: Button = _theme.make_button("Reroll Face", 11, false)
	b_reroll.pressed.connect(func() -> void:
		char_portrait_seed = (char_portrait_seed + 137) % 100000 + 1
		update_preview()
	)
	pbtns.add_child(b_reroll)
	var b_reset: Button = _theme.make_button("Reset Layers", 11, false)
	b_reset.pressed.connect(_reset_portrait_layers)
	pbtns.add_child(b_reset)

	_derived_lbl = _theme.make_label(11)
	_derived_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_derived_lbl.add_theme_color_override("font_color", _col_hi)
	lvb.add_child(_derived_lbl)

	var bar_grid := GridContainer.new()
	bar_grid.columns = 2
	bar_grid.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	bar_grid.add_theme_constant_override("h_separation", 8)
	bar_grid.add_theme_constant_override("v_separation", 4)
	lvb.add_child(bar_grid)
	for pair in [
		["beauty", "Beauty", Color(0.91, 0.53, 0.72)],
		["presence", "Presence", _col_hi],
		["wit", "Wit", Color(0.44, 0.70, 0.95)],
		["constitution", "Constitution", _col_good],
		["willpower", "Willpower", Color(0.63, 0.53, 0.91)],
		["fortune", "Fortune", _col_teal],
	]:
		var key: String = str(pair[0])
		var cap: String = str(pair[1])
		var col: Color = pair[2]
		var sv := VBoxContainer.new()
		sv.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		sv.add_theme_constant_override("separation", 2)
		var sh := HBoxContainer.new()
		var sl: Label = _theme.make_label(10)
		sl.text = cap
		sl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		sl.add_theme_color_override("font_color", _col_dim)
		sh.add_child(sl)
		var vl: Label = _theme.make_label(10)
		vl.autowrap_mode = TextServer.AUTOWRAP_OFF
		vl.text = "50"
		sh.add_child(vl)
		sv.add_child(sh)
		var pb := ProgressBar.new()
		pb.show_percentage = false
		pb.min_value = 0.0
		pb.max_value = 100.0
		pb.value = 50.0
		pb.custom_minimum_size = Vector2(0, 7)
		var fill_sb := StyleBoxFlat.new()
		fill_sb.bg_color = col
		fill_sb.set_corner_radius_all(3)
		pb.add_theme_stylebox_override("fill", fill_sb)
		var bg_sb := StyleBoxFlat.new()
		bg_sb.bg_color = Color(0.05, 0.07, 0.09, 1.0)
		bg_sb.set_corner_radius_all(3)
		pb.add_theme_stylebox_override("background", bg_sb)
		sv.add_child(pb)
		bar_grid.add_child(sv)
		_stat_bars[key] = pb
		_stat_vals[key] = vl

	# Right pane: Name, Sex/Age, Species, Traits, 18-Layer Portrait Studio
	_s2_right_scroll = ScrollContainer.new()
	_s2_right_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_s2_right_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_s2_right_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	split.add_child(_s2_right_scroll)
	_theme.configure_touch_scroll(_s2_right_scroll)

	var rpane := _make_card_panel(_col_panel, _col_dim * 0.7, 10, 6)
	rpane.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_s2_right_scroll.add_child(rpane)
	var rvb := VBoxContainer.new()
	rvb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rvb.add_theme_constant_override("separation", 6)
	rpane.add_child(rvb)

	var name_row := _make_form_row(rvb, "Name:")
	_name_edit = LineEdit.new()
	_name_edit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_name_edit.placeholder_text = "Leave blank for generated Jianghu name"
	_name_edit.text_changed.connect(func(_t: String) -> void: _update_footer_summary())
	name_row.add_child(_name_edit)
	var b_roll_nm: Button = _theme.make_button("🎲 Roll", 11, false)
	b_roll_nm.pressed.connect(func() -> void:
		if sim != null:
			_name_edit.text = sim.roll_random_name(randi())
			_update_footer_summary()
	)
	name_row.add_child(b_roll_nm)

	var sex_row := _make_form_row(rvb, "Sex & Age:")
	_sex_opt = OptionButton.new()
	_sex_opt.custom_minimum_size = Vector2(115, 28)
	_sex_opt.add_item("Male", 0)
	_sex_opt.add_item("Female", 1)
	_sex_opt.item_selected.connect(func(_i: int) -> void: update_preview())
	sex_row.add_child(_sex_opt)
	var b_dec: Button = _theme.make_button(" - ", 11, false)
	b_dec.pressed.connect(func() -> void:
		char_age = maxi(16, char_age - 1)
		update_preview()
	)
	sex_row.add_child(b_dec)
	_age_lbl = _theme.make_label(12)
	_age_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	_age_lbl.custom_minimum_size = Vector2(60, 0)
	_age_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_age_lbl.text = "Age 19"
	sex_row.add_child(_age_lbl)
	var b_inc: Button = _theme.make_button(" + ", 11, false)
	b_inc.pressed.connect(func() -> void:
		char_age = mini(45, char_age + 1)
		update_preview()
	)
	sex_row.add_child(b_inc)

	var sp_lbl: Label = _theme.make_label(11)
	sp_lbl.text = "Vessel / Species"
	sp_lbl.add_theme_color_override("font_color", _col_hi)
	rvb.add_child(sp_lbl)
	_species_flow = HFlowContainer.new()
	_species_flow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_species_flow.add_theme_constant_override("h_separation", 5)
	_species_flow.add_theme_constant_override("v_separation", 4)
	rvb.add_child(_species_flow)
	_species_note_lbl = _theme.make_label(11)
	_species_note_lbl.add_theme_color_override("font_color", _col_dim)
	rvb.add_child(_species_note_lbl)

	var tr_row := _make_form_row(rvb, "Personality:")
	_trait1_opt = OptionButton.new()
	_trait1_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_trait1_opt.item_selected.connect(func(_i: int) -> void:
		_refresh_trait2_choices()
		update_preview()
	)
	tr_row.add_child(_trait1_opt)
	_trait2_opt = OptionButton.new()
	_trait2_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_trait2_opt.item_selected.connect(func(_i: int) -> void: update_preview())
	tr_row.add_child(_trait2_opt)

	var p_hdr: Label = _theme.make_label(11)
	p_hdr.text = "24-Layer Pixel Portrait Studio · 8 Color Channels · 96×96 (XLP5)"
	p_hdr.add_theme_color_override("font_color", _col_hi)
	rvb.add_child(p_hdr)

	var pr_row := HFlowContainer.new()
	pr_row.add_theme_constant_override("h_separation", 4)
	pr_row.add_theme_constant_override("v_separation", 3)
	rvb.add_child(pr_row)
	_portrait_preset_opt = OptionButton.new()
	_portrait_preset_opt.focus_mode = Control.FOCUS_NONE
	_portrait_preset_opt.custom_minimum_size = Vector2(170, 26)
	pr_row.add_child(_portrait_preset_opt)
	var pr_apply: Button = _theme.make_button("Apply Preset", 10, false)
	pr_apply.pressed.connect(_apply_wizard_portrait_preset)
	pr_row.add_child(pr_apply)
	var pr_reroll: Button = _theme.make_button("🎲 Reroll Unpinned", 10, false)
	pr_reroll.pressed.connect(_reroll_unpinned_portrait_layers)
	pr_row.add_child(pr_reroll)

	var sc_row := HBoxContainer.new()
	sc_row.add_theme_constant_override("separation", 4)
	rvb.add_child(sc_row)
	_portrait_share_edit = LineEdit.new()
	_portrait_share_edit.placeholder_text = "XLP5:... Portrait Share Code"
	_portrait_share_edit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sc_row.add_child(_portrait_share_edit)
	var sc_copy: Button = _theme.make_button("Copy Code", 10, false)
	sc_copy.pressed.connect(_copy_wizard_share_code)
	sc_row.add_child(sc_copy)
	var sc_load: Button = _theme.make_button("Import", 10, false)
	sc_load.pressed.connect(_import_wizard_share_code)
	sc_row.add_child(sc_load)

	_portrait_share_status = _theme.make_label(10)
	_portrait_share_status.add_theme_color_override("font_color", _col_teal)
	_portrait_share_status.visible = false
	rvb.add_child(_portrait_share_status)

	var p_tabs := HFlowContainer.new()
	p_tabs.add_theme_constant_override("h_separation", 4)
	p_tabs.add_theme_constant_override("v_separation", 3)
	rvb.add_child(p_tabs)
	_portrait_tab_btns.clear()
	var pt_labels := ["1. Face", "2. Eyes", "3. Hair", "4. Attire", "5. Marks & Aura"]
	for ti in pt_labels.size():
		var t_idx: int = ti
		var tb: Button = _theme.make_button(pt_labels[ti], 10, ti == _portrait_layer_tab)
		tb.custom_minimum_size = Vector2(0, 26)
		tb.pressed.connect(func() -> void:
			_portrait_layer_tab = t_idx
			_render_portrait_layers_page()
		)
		p_tabs.add_child(tb)
		_portrait_tab_btns.append(tb)

	_portrait_slots_vbox = VBoxContainer.new()
	_portrait_slots_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_portrait_slots_vbox.add_theme_constant_override("separation", 3)
	rvb.add_child(_portrait_slots_vbox)


func _refresh_stage2_species() -> void:
	if _species_flow == null:
		return
	for c in _species_flow.get_children():
		_species_flow.remove_child(c)
		c.queue_free()
	var sc := _find_by_id(char_options_data.get("scenarios", []), char_selected_scenario_id)
	var default_sp := str(sc.get("species", "human"))
	var locked_sp := "" if _chk_sandbox.button_pressed else str(sc.get("locked_species", ""))
	if locked_sp != "":
		char_selected_species_id = locked_sp
	for raw in char_options_data.get("species", []):
		var sp: Dictionary = raw
		var sp_id := str(sp.get("id", "human"))
		var cost := 0
		if sp_id != default_sp and sp_id != "human":
			cost = 3 if sp_id in ["sword_spirit", "bronze_automaton"] else 2
		var label_s := "%s%s" % [str(sp.get("name", sp_id)), (" (-%d)" % cost) if cost > 0 else ""]
		var is_sel := (sp_id == char_selected_species_id)
		var b: Button = _theme.make_button(label_s, 11, is_sel)
		b.custom_minimum_size = Vector2(0, 28)
		b.disabled = (locked_sp != "" and sp_id != locked_sp)
		b.pressed.connect(func() -> void:
			char_selected_species_id = sp_id
			_refresh_stage2_species()
			update_preview()
		)
		_species_flow.add_child(b)
	var cur_sp := _find_by_id(char_options_data.get("species", []), char_selected_species_id)
	_species_note_lbl.text = str(cur_sp.get("description", "")) + (" [Locked by Origin]" if locked_sp != "" else "")


func _rebuild_portrait_layers() -> void:
	if _portrait_slots_vbox == null:
		return
	var slots: Array = char_options_data.get("portrait_slots", [])
	char_portrait_part_idx.clear()
	_portrait_pinned.clear()
	for _i in slots.size():
		char_portrait_part_idx.append(0)
		_portrait_pinned.append(false)
	if _portrait_preset_opt != null:
		_portrait_preset_opt.clear()
		for pr in char_options_data.get("portrait_presets", []):
			if pr is Dictionary:
				_portrait_preset_opt.add_item(str(pr.get("label", pr.get("id", "Preset"))))
	_render_portrait_layers_page()


func _render_portrait_layers_page() -> void:
	if _portrait_slots_vbox == null:
		return
	for c in _portrait_slots_vbox.get_children():
		_portrait_slots_vbox.remove_child(c)
		c.queue_free()
	_portrait_slot_lbls.clear()
	_color_lbls.clear()
	_color_swatches.clear()

	for ti in _portrait_tab_btns.size():
		var active := (ti == _portrait_layer_tab)
		_portrait_tab_btns[ti].add_theme_color_override("font_color", _col_hi if active else _col_text)

	var slots: Array = char_options_data.get("portrait_slots", [])
	for idx in slots.size():
		var si: int = idx
		var sdict: Dictionary = slots[si]
		var parts: Array = sdict.get("parts", [])
		if si >= char_portrait_part_idx.size():
			char_portrait_part_idx.append(0)
		if si >= _portrait_pinned.size():
			_portrait_pinned.append(false)
		var placeholder_lbl := Label.new()
		_portrait_slot_lbls.append(placeholder_lbl)
		if int(sdict.get("tab_idx", 0)) != _portrait_layer_tab:
			continue
		var slot_id := str(sdict.get("slot_id", ""))
		var row := HBoxContainer.new()
		row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.add_theme_constant_override("separation", 4)
		_portrait_slots_vbox.add_child(row)

		var pin_b: Button = _theme.make_button("📌" if _portrait_pinned[si] else "○", 10, _portrait_pinned[si])
		pin_b.custom_minimum_size = Vector2(26, 24)
		pin_b.tooltip_text = "Pin layer (locks during Reroll / Preset)"
		pin_b.pressed.connect(func() -> void:
			_portrait_pinned[si] = not _portrait_pinned[si]
			_render_portrait_layers_page()
		)
		row.add_child(pin_b)

		var sl: Label = _theme.make_label(11)
		sl.custom_minimum_size = Vector2(126, 0)
		sl.autowrap_mode = TextServer.AUTOWRAP_OFF
		sl.clip_text = true
		sl.text = str(sdict.get("slot", "Layer"))
		row.add_child(sl)

		var prev_b: Button = _theme.make_button("<", 11, false)
		prev_b.custom_minimum_size = Vector2(24, 24)
		prev_b.pressed.connect(func() -> void: _step_portrait_slot(si, -1))
		row.add_child(prev_b)

		var vl: Label = _theme.make_label(11)
		vl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		vl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		vl.autowrap_mode = TextServer.AUTOWRAP_OFF
		vl.clip_text = true
		var cur_i := clampi(char_portrait_part_idx[si], 0, maxi(0, parts.size() - 1))
		vl.text = "(Auto)" if parts.is_empty() else str(parts[cur_i].name)
		row.add_child(vl)
		_portrait_slot_lbls[si] = vl

		var next_b: Button = _theme.make_button(">", 11, false)
		next_b.custom_minimum_size = Vector2(24, 24)
		next_b.pressed.connect(func() -> void: _step_portrait_slot(si, 1))
		row.add_child(next_b)

		if bool(sdict.get("can_transform", false)):
			var tr_row := HBoxContainer.new()
			tr_row.add_theme_constant_override("separation", 3)
			var pad := Control.new()
			pad.custom_minimum_size = Vector2(156, 0)
			tr_row.add_child(pad)
			var cur_tr: Dictionary = _portrait_transforms.get(slot_id, {"dx": 0, "dy": 0, "flip_x": false})
			for btn_spec in [["←", -1, 0], ["→", 1, 0], ["↑", 0, -1], ["↓", 0, 1]]:
				var dx_d: int = int(btn_spec[1])
				var dy_d: int = int(btn_spec[2])
				var nb: Button = _theme.make_button(str(btn_spec[0]), 9, false)
				nb.custom_minimum_size = Vector2(22, 20)
				nb.pressed.connect(func() -> void: _nudge_wizard_slot(slot_id, dx_d, dy_d, false))
				tr_row.add_child(nb)
			var fl_b: Button = _theme.make_button("⇄", 9, bool(cur_tr.get("flip_x", false)))
			fl_b.custom_minimum_size = Vector2(24, 20)
			fl_b.pressed.connect(func() -> void: _nudge_wizard_slot(slot_id, 0, 0, true))
			tr_row.add_child(fl_b)
			var rs_b: Button = _theme.make_button("0", 9, false)
			rs_b.custom_minimum_size = Vector2(20, 20)
			rs_b.pressed.connect(func() -> void:
				_portrait_transforms.erase(slot_id)
				_render_portrait_layers_page()
				update_preview()
			)
			tr_row.add_child(rs_b)
			var tl: Label = _theme.make_label(9)
			tl.autowrap_mode = TextServer.AUTOWRAP_OFF
			tl.add_theme_color_override("font_color", _col_dim)
			tl.text = "(%+d,%+d)%s" % [int(cur_tr.get("dx", 0)), int(cur_tr.get("dy", 0)), " Flip" if bool(cur_tr.get("flip_x", false)) else ""]
			tr_row.add_child(tl)
			_portrait_slots_vbox.add_child(tr_row)

	var sep_l: Label = _theme.make_label(10)
	sep_l.text = "8-Channel Color Ramps (A = Auto)"
	sep_l.add_theme_color_override("font_color", _col_hi)
	_portrait_slots_vbox.add_child(sep_l)

	var sw_dict: Dictionary = char_options_data.get("color_swatches", {})
	for pair in [
		["skin", "Skin / Tone", "skin"],
		["hair", "Hair Color", "hair"],
		["hair_sub", "2nd Hair", "hair_sub"],
		["eyes", "Left Iris", "eyes"],
		["eyes_right", "Right Iris", "eyes_right"],
		["cloth", "Robes", "cloth"],
		["trim", "Robe Trim", "trim"],
		["ornament", "Ornament", "ornament"],
	]:
		var key: String = str(pair[0])
		var cap: String = str(pair[1])
		var ck: String = str(pair[2])
		var arr: PackedColorArray = sw_dict.get(ck, PackedColorArray())
		if arr.is_empty():
			continue
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 3)
		_portrait_slots_vbox.add_child(row)
		var kl: Label = _theme.make_label(10)
		kl.custom_minimum_size = Vector2(78, 0)
		kl.autowrap_mode = TextServer.AUTOWRAP_OFF
		kl.text = cap
		row.add_child(kl)
		var cur_c := int(char_color_idx.get(key, -1))
		var ab: Button = _theme.make_button("A", 9, cur_c < 0)
		ab.custom_minimum_size = Vector2(20, 18)
		ab.pressed.connect(func() -> void:
			char_color_idx[key] = -1
			_render_portrait_layers_page()
			update_preview()
		)
		row.add_child(ab)
		for ci in arr.size():
			var c_idx: int = ci
			var sw := Button.new()
			sw.focus_mode = Control.FOCUS_NONE
			sw.custom_minimum_size = Vector2(16, 16)
			var st := StyleBoxFlat.new()
			st.bg_color = arr[c_idx]
			st.border_color = Color.html("#ffffff") if cur_c == c_idx else Color(0.15, 0.18, 0.22, 0.9)
			st.set_border_width_all(2 if cur_c == c_idx else 1)
			st.set_corner_radius_all(2)
			sw.add_theme_stylebox_override("normal", st)
			sw.add_theme_stylebox_override("hover", st)
			sw.pressed.connect(func() -> void:
				char_color_idx[key] = c_idx
				_render_portrait_layers_page()
				update_preview()
			)
			row.add_child(sw)


func _nudge_wizard_slot(slot_id: String, ddx: int, ddy: int, toggle_flip: bool) -> void:
	var tr: Dictionary = _portrait_transforms.get(slot_id, {"dx": 0, "dy": 0, "flip_x": false}).duplicate()
	tr["dx"] = clampi(int(tr.get("dx", 0)) + ddx, -6, 6)
	tr["dy"] = clampi(int(tr.get("dy", 0)) + ddy, -6, 6)
	if toggle_flip:
		tr["flip_x"] = not bool(tr.get("flip_x", false))
	if int(tr["dx"]) == 0 and int(tr["dy"]) == 0 and not bool(tr["flip_x"]):
		_portrait_transforms.erase(slot_id)
	else:
		_portrait_transforms[slot_id] = tr
	_render_portrait_layers_page()
	update_preview()


func _apply_wizard_portrait_preset() -> void:
	if _portrait_preset_opt == null:
		return
	var presets: Array = char_options_data.get("portrait_presets", [])
	var idx := _portrait_preset_opt.selected
	if idx < 0 or idx >= presets.size():
		return
	var pr: Dictionary = presets[idx]
	var pmap: Dictionary = pr.get("parts_map", {})
	var slots: Array = char_options_data.get("portrait_slots", [])
	for i in slots.size():
		if i < _portrait_pinned.size() and _portrait_pinned[i]:
			continue
		var sid := str(slots[i].get("slot_id", ""))
		if pmap.has(sid):
			var want := str(pmap[sid])
			var parts: Array = slots[i].get("parts", [])
			for j in parts.size():
				if str(parts[j].get("id", "")) == want:
					char_portrait_part_idx[i] = j
					break
	for ck in ["skin", "hair", "hair_sub", "eyes", "eyes_right", "cloth", "trim", "ornament"]:
		if pr.has(ck):
			char_color_idx[ck] = int(pr[ck])
	_portrait_transforms.clear()
	_render_portrait_layers_page()
	update_preview()
	if _portrait_share_status != null:
		_portrait_share_status.text = "Applied preset: %s" % str(pr.get("label", ""))
		_portrait_share_status.visible = true


func _reroll_unpinned_portrait_layers() -> void:
	char_portrait_seed = (char_portrait_seed + randi_range(17, 997)) % 100000 + 1
	var slots: Array = char_options_data.get("portrait_slots", [])
	for i in slots.size():
		if i < _portrait_pinned.size() and _portrait_pinned[i]:
			continue
		var parts: Array = slots[i].get("parts", [])
		if parts.size() > 1:
			char_portrait_part_idx[i] = randi_range(1, parts.size() - 1)
	_render_portrait_layers_page()
	update_preview()


func _copy_wizard_share_code() -> void:
	if sim == null or _portrait_share_edit == null:
		return
	var code: String = sim.encode_portrait_share_code(collect_spec())
	_portrait_share_edit.text = code
	DisplayServer.clipboard_set(code)
	if _portrait_share_status != null:
		_portrait_share_status.text = "Copied XLP5: Share Code!"
		_portrait_share_status.add_theme_color_override("font_color", _col_teal)
		_portrait_share_status.visible = true


func _import_wizard_share_code() -> void:
	if sim == null or _portrait_share_edit == null:
		return
	var res: Dictionary = sim.decode_portrait_share_code(_portrait_share_edit.text.strip_edges())
	if not bool(res.get("ok", false)):
		if _portrait_share_status != null:
			_portrait_share_status.text = str(res.get("message", "Invalid share code."))
			_portrait_share_status.add_theme_color_override("font_color", _col_danger)
			_portrait_share_status.visible = true
		return
	var parts_arr := str(res.get("portrait_parts", "")).split(",")
	var slots: Array = char_options_data.get("portrait_slots", [])
	for i in slots.size():
		var want := parts_arr[i] if i < parts_arr.size() else ""
		var found := 0
		var parts: Array = slots[i].get("parts", [])
		for j in parts.size():
			if str(parts[j].get("id", "")) == want:
				found = j
				break
		if i < char_portrait_part_idx.size():
			char_portrait_part_idx[i] = found
	for ck in ["skin", "hair", "hair_sub", "eyes", "eyes_right", "cloth", "trim", "ornament"]:
		char_color_idx[ck] = int(res.get("portrait_" + ck, -1))
	var tr_parsed = JSON.parse_string(str(res.get("portrait_transforms", "{}")))
	_portrait_transforms = tr_parsed if tr_parsed is Dictionary else {}
	_render_portrait_layers_page()
	update_preview()
	if _portrait_share_status != null:
		_portrait_share_status.text = "Imported XLP5: portrait code!"
		_portrait_share_status.add_theme_color_override("font_color", _col_good)
		_portrait_share_status.visible = true


func _reset_portrait_layers() -> void:
	for i in char_portrait_part_idx.size():
		char_portrait_part_idx[i] = 0
		if i < _portrait_pinned.size():
			_portrait_pinned[i] = false
	for k in ["skin", "hair", "hair_sub", "eyes", "eyes_right", "cloth", "trim", "ornament"]:
		char_color_idx[k] = -1
	_portrait_transforms.clear()
	_render_portrait_layers_page()
	update_preview()


func _step_portrait_slot(slot_i: int, delta: int) -> void:
	var slots: Array = char_options_data.get("portrait_slots", [])
	if slot_i < 0 or slot_i >= slots.size():
		return
	var parts: Array = slots[slot_i].get("parts", [])
	if parts.is_empty():
		return
	var nxt := posmod(char_portrait_part_idx[slot_i] + delta, parts.size())
	char_portrait_part_idx[slot_i] = nxt
	_portrait_slot_lbls[slot_i].text = str(parts[nxt].name)
	update_preview()


func _step_color_ramp(key: String, delta: int, total: int, ck: String) -> void:
	if total <= 0:
		return
	var cur: int = int(char_color_idx.get(key, -1))
	var nxt := posmod((cur + 1) + delta, total + 1) - 1
	char_color_idx[key] = nxt
	if _color_lbls.has(key):
		(_color_lbls[key] as Label).text = "(Auto)" if nxt < 0 else "Swatch %d/%d" % [nxt + 1, total]
	if _color_swatches.has(key):
		var sw_dict: Dictionary = char_options_data.get("color_swatches", {})
		var arr: PackedColorArray = sw_dict.get(ck, PackedColorArray())
		(_color_swatches[key] as ColorRect).color = arr[nxt] if nxt >= 0 and nxt < arr.size() else Color(0.2, 0.2, 0.25, 0.4)
	update_preview()


# ---------------------------------------------------------------------------
# Stage 3, Spirit Root, Physique & Strict 5-pt Boons / Karmic Flaws Board
# ---------------------------------------------------------------------------
func _build_stage3(root: VBoxContainer) -> void:
	root.add_child(_make_stage_heading(
		"Stage 3 · Spirit Root, Physique & Strict Boons / Karmic Flaws",
		"Take real Karmic Flaws to afford Heavenly Roots & Chaos Embryo!"
	))

	var top_bar := HFlowContainer.new()
	top_bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	top_bar.add_theme_constant_override("h_separation", 6)
	top_bar.add_theme_constant_override("v_separation", 4)
	root.add_child(top_bar)

	var b_fate: Button = _theme.make_button("🎲 Roll Random Fate", 12, true)
	b_fate.custom_minimum_size = Vector2(0, 30)
	b_fate.pressed.connect(_on_roll_random_fate)
	top_bar.add_child(b_fate)

	var b_clr: Button = _theme.make_button("Clear Boons & Flaws", 11, false)
	b_clr.custom_minimum_size = Vector2(0, 30)
	b_clr.pressed.connect(func() -> void:
		char_selected_boons.clear()
		char_selected_flaws.clear()
		_rebuild_stage3_lists()
		update_preview()
	)
	top_bar.add_child(b_clr)

	_s3_subtab_row = HBoxContainer.new()
	_s3_subtab_row.visible = false
	_s3_subtab_row.add_theme_constant_override("separation", 6)
	root.add_child(_s3_subtab_row)
	var tcaps: Array[String] = ["Root & Physique", "Boons (0)", "Flaws (0)"]
	for ti in 3:
		var t_idx: int = ti
		var tcap: String = tcaps[ti]
		var tb: Button = _theme.make_button(tcap, 11, ti == 0)
		tb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		tb.custom_minimum_size = Vector2(0, 30)
		tb.pressed.connect(func() -> void:
			_stage3_mobile_tab = t_idx
			_apply_stage3_visibility()
		)
		_s3_subtab_row.add_child(tb)
		_s3_subtab_btns.append(tb)

	_s3_cols_box = HBoxContainer.new()
	_s3_cols_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_s3_cols_box.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_s3_cols_box.add_theme_constant_override("separation", 8)
	root.add_child(_s3_cols_box)

	var titles := ["Spirit Root & Innate Physique", "Auspicious Boons (22)", "Karmic Flaws & Curses (22)"]
	var tcols := [_col_hi, _col_teal, _col_danger]
	for ci in 3:
		var pan := _make_card_panel(_col_panel, _col_dim * 0.7, 8, 6)
		pan.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		pan.size_flags_vertical = Control.SIZE_EXPAND_FILL
		pan.clip_contents = true
		var cv := VBoxContainer.new()
		cv.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		cv.size_flags_vertical = Control.SIZE_EXPAND_FILL
		cv.add_theme_constant_override("separation", 4)
		pan.add_child(cv)
		var hdr: Label = _theme.make_label(12)
		hdr.text = titles[ci]
		hdr.add_theme_color_override("font_color", tcols[ci])
		cv.add_child(hdr)
		if ci == 0:
			_s3_rootless_banner = _make_card_panel(Color(0.08, 0.21, 0.20, 1.0), _col_teal, 6, 4)
			_s3_rootless_banner.visible = false
			var rl: Label = _theme.make_label(10)
			rl.text = "★ Exclusive Rootless Limit-Break Unlocked: past Body Tempering 9th Layer, forge Unbound Body-God realms on par with Immortals!"
			rl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			rl.add_theme_color_override("font_color", Color(0.82, 0.98, 0.94))
			_s3_rootless_banner.add_child(rl)
			cv.add_child(_s3_rootless_banner)
		var sc := ScrollContainer.new()
		sc.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		sc.size_flags_vertical = Control.SIZE_EXPAND_FILL
		sc.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
		cv.add_child(sc)
		_theme.configure_touch_scroll(sc)
		var inner := VBoxContainer.new()
		inner.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		inner.add_theme_constant_override("separation", 4)
		sc.add_child(inner)
		_s3_cols_box.add_child(pan)
		_s3_col_panels.append(pan)
		if ci == 0:
			_s3_root_scroll = sc
			_s3_root_vbox = inner
		elif ci == 1:
			_s3_boon_scroll = sc
			_s3_boon_vbox = inner
		else:
			_s3_flaw_scroll = sc
			_s3_flaw_vbox = inner


func _apply_stage3_visibility() -> void:
	if _s3_subtab_row == null:
		return
	_s3_subtab_row.visible = _compact
	for i in _s3_col_panels.size():
		_s3_col_panels[i].visible = (not _compact) or (i == _stage3_mobile_tab)
	if _s3_subtab_btns.size() >= 3:
		_s3_subtab_btns[1].text = "Boons (%d)" % char_selected_boons.size()
		_s3_subtab_btns[2].text = "Flaws (%d)" % char_selected_flaws.size()
		for i in 3:
			_theme.restyle_button(_s3_subtab_btns[i], _col_bg, _col_panel, _col_hi, _col_text, _col_dim, i == _stage3_mobile_tab, 11)


func _rebuild_stage3_lists() -> void:
	if _s3_root_vbox == null:
		return
	for vb in [_s3_root_vbox, _s3_boon_vbox, _s3_flaw_vbox]:
		for c in vb.get_children():
			vb.remove_child(c)
			c.queue_free()

	var sc := _find_by_id(char_options_data.get("scenarios", []), char_selected_scenario_id)
	var lock_root := str(sc.get("locked_spirit_root", ""))
	if lock_root != "":
		char_selected_root_id = lock_root

	# Column 1: Spirit Roots + Physiques
	var rh: Label = _theme.make_label(11)
	rh.text = ", Spirit Root%s, " % (" (Locked by Origin)" if lock_root != "" else "")
	rh.add_theme_color_override("font_color", _col_hi)
	_s3_root_vbox.add_child(rh)

	for raw in char_options_data.get("spirit_roots", []):
		var r: Dictionary = raw
		var rid := str(r.get("id", ""))
		var r_cost := int(r.get("destiny_cost", 0))
		var display_delta := -r_cost
		var is_sel := (char_selected_root_id == rid)
		var locked := (lock_root != "" and rid != lock_root)
		var txt := "%s (%d%%)  [%s]" % [str(r.get("name", rid)), int(r.get("progress_percent", 0)), _fmt_delta(display_delta)]
		_add_trait_card(_s3_root_vbox, txt, str(r.get("description", "")), is_sel, locked, _col_hi, func() -> void:
			char_selected_root_id = rid
			_rebuild_stage3_lists()
			update_preview()
		)

	var ph: Label = _theme.make_label(11)
	ph.text = ", Innate Physique / Bloodline, "
	ph.add_theme_color_override("font_color", _col_hi)
	_s3_root_vbox.add_child(ph)

	_add_trait_card(_s3_root_vbox, "Ordinary Mortal Vessel  [0]", "No innate physique or ancient bloodline.", char_selected_physique_id == "none", false, _col_hi, func() -> void:
		char_selected_physique_id = "none"
		_rebuild_stage3_lists()
		update_preview()
	)
	for raw in char_options_data.get("physiques", []):
		var p: Dictionary = raw
		var pid := str(p.get("id", ""))
		var p_cost := int(p.get("destiny_cost", 3))
		var txt := "%s  [%s]" % [str(p.get("name", pid)), _fmt_delta(-p_cost)]
		_add_trait_card(_s3_root_vbox, txt, str(p.get("description", "")), char_selected_physique_id == pid, false, _col_hi, func() -> void:
			char_selected_physique_id = pid
			_rebuild_stage3_lists()
			update_preview()
		)

	# Column 2: 22 Auspicious Boons
	for raw in char_options_data.get("boons", []):
		var b: Dictionary = raw
		var bid := str(b.get("id", ""))
		var cost := int(b.get("cost", 2))
		var is_on := char_selected_boons.has(bid)
		var blocked := (not is_on) and _conflicts_with_selected(bid, str(b.get("excludes", "")))
		var txt := "%s  [-%d]" % [str(b.get("name", bid)), cost]
		_add_trait_card(_s3_boon_vbox, txt, str(b.get("description", "")), is_on, blocked, _col_teal, func() -> void:
			if char_selected_boons.has(bid):
				char_selected_boons.erase(bid)
			else:
				char_selected_boons.append(bid)
			_rebuild_stage3_lists()
			update_preview()
		)

	# Column 3: 22 Karmic Flaws & Curses
	for raw in char_options_data.get("flaws", []):
		var f: Dictionary = raw
		var fid := str(f.get("id", ""))
		var refund := -int(f.get("cost", -2))
		var is_on := char_selected_flaws.has(fid)
		var blocked := (not is_on) and _conflicts_with_selected(fid, str(f.get("excludes", "")))
		var txt := "%s  [+%d]" % [str(f.get("name", fid)), refund]
		_add_trait_card(_s3_flaw_vbox, txt, str(f.get("description", "")), is_on, blocked, _col_danger, func() -> void:
			if char_selected_flaws.has(fid):
				char_selected_flaws.erase(fid)
			else:
				char_selected_flaws.append(fid)
			_rebuild_stage3_lists()
			update_preview()
		)

	if _s3_rootless_banner != null:
		_s3_rootless_banner.visible = (char_selected_root_id == "no_root") or char_selected_flaws.has("shattered_dantian_start")
	_apply_stage3_visibility()
	for sc_node in [_s3_root_scroll, _s3_boon_scroll, _s3_flaw_scroll]:
		_theme.configure_touch_scroll(sc_node)


func _conflicts_with_selected(tid: String, excludes_csv: String) -> bool:
	var excl := excludes_csv.split(",", false)
	for x in char_selected_boons:
		if excl.has(x):
			return true
		var xd := _find_by_id(char_options_data.get("boons", []), x)
		if not xd.is_empty() and str(xd.get("excludes", "")).split(",", false).has(tid):
			return true
	for x in char_selected_flaws:
		if excl.has(x):
			return true
		var xd := _find_by_id(char_options_data.get("flaws", []), x)
		if not xd.is_empty() and str(xd.get("excludes", "")).split(",", false).has(tid):
			return true
	return false


func _add_trait_card(parent: VBoxContainer, title_s: String, desc_s: String, active: bool, disabled_opt: bool, accent: Color, on_press: Callable) -> void:
	var pan := _make_card_panel(
		accent.darkened(0.76) if active else Color(0.06, 0.09, 0.12, 1.0),
		accent if active else (_col_dim * 0.45),
		6,
		4
	)
	if disabled_opt:
		pan.modulate = Color(1, 1, 1, 0.48)
	var vb := VBoxContainer.new()
	vb.add_theme_constant_override("separation", 2)
	pan.add_child(vb)
	var btn: Button = _theme.make_button(("✓ " if active else "") + title_s, 11, active)
	btn.alignment = HORIZONTAL_ALIGNMENT_LEFT
	btn.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	btn.custom_minimum_size = Vector2(0, 28)
	btn.disabled = disabled_opt
	btn.pressed.connect(on_press)
	vb.add_child(btn)
	var dl: Label = _theme.make_label(10)
	dl.text = desc_s
	dl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	dl.add_theme_color_override("font_color", _col_text if active else _col_dim)
	vb.add_child(dl)
	parent.add_child(pan)


func _on_roll_random_fate() -> void:
	if sim == null:
		return
	var rolled: Dictionary = sim.roll_random_fate_spec(collect_spec(), randi())
	if rolled.has("spirit_root"):
		var lr := str(rolled.get("spirit_root", ""))
		if lr != "":
			char_selected_root_id = lr
	char_selected_physique_id = str(rolled.get("physique", "none"))
	char_selected_boons.clear()
	for b in str(rolled.get("boons", "")).split(",", false):
		char_selected_boons.append(b)
	char_selected_flaws.clear()
	for f in str(rolled.get("flaws", "")).split(",", false):
		char_selected_flaws.append(f)
	_rebuild_stage3_lists()
	update_preview()


func _on_full_randomize() -> void:
	if sim == null:
		return
	var rolled: Dictionary = sim.roll_full_random_spec(collect_spec(), randi())
	if rolled.is_empty():
		return
	_syncing = true
	char_selected_scenario_id = str(rolled.get("scenario", char_selected_scenario_id))
	char_selected_species_id = str(rolled.get("species", "human"))
	_name_edit.text = str(rolled.get("name", ""))
	_sex_opt.selected = 1 if str(rolled.get("sex", "male")) == "female" else 0
	char_age = clampi(int(rolled.get("age", 19)), 16, 45)
	char_portrait_seed = maxi(1, int(rolled.get("portrait_seed", randi_range(1, 99999))))
	char_portrait_part_idx.fill(0)
	_portrait_transforms.clear()
	char_color_idx = {
		"skin": -1, "hair": -1, "hair_sub": -1, "eyes": -1,
		"eyes_right": -1, "cloth": -1, "trim": -1, "ornament": -1,
	}
	_chk_tutorial.button_pressed = bool(rolled.get("tutorial", false))
	var bgs: Array = char_options_data.get("backgrounds", [])
	var target_bg := str(rolled.get("background", ""))
	for i in bgs.size():
		if str(bgs[i].id) == target_bg:
			_char_bg_opt.selected = i
			break
	char_selected_root_id = str(rolled.get("spirit_root", "triple_root"))
	char_selected_physique_id = str(rolled.get("physique", "none"))
	char_selected_boons.clear()
	for b in str(rolled.get("boons", "")).split(",", false):
		char_selected_boons.append(b)
	char_selected_flaws.clear()
	for f in str(rolled.get("flaws", "")).split(",", false):
		char_selected_flaws.append(f)
	var rtraits := str(rolled.get("traits", "")).split(",", false)
	var all_traits: Array = char_options_data.get("traits", [])
	_trait1_opt.selected = 0
	if rtraits.size() >= 1:
		for i in all_traits.size():
			if str(all_traits[i].id) == rtraits[0]:
				_trait1_opt.selected = i + 1
				break
	_refresh_trait2_choices()
	if rtraits.size() >= 2:
		for i in _trait2_opt.item_count:
			if str(_trait2_opt.get_item_metadata(i)) == rtraits[1]:
				_trait2_opt.selected = i
				break
	_syncing = false
	_rebuild_scenario_cards()
	_refresh_stage2_species()
	_rebuild_stage3_lists()
	update_preview()


# ---------------------------------------------------------------------------
# Stage 4, Clan & Bloodline Family Designer
# ---------------------------------------------------------------------------
func _build_stage4(root: VBoxContainer) -> void:
	root.add_child(_make_stage_heading(
		"Stage 4 · Clan & Bloodline Family Designer",
		"Golden Core Protector (-4) · Bedridden / Poisoned Kin (+2) · Blood-Rival (+2)"
	))

	var split := HBoxContainer.new()
	split.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	split.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_theme_constant_override("separation", 10)
	root.add_child(split)

	var left_pan := _make_card_panel(_col_panel, _col_dim * 0.7, 10, 6)
	left_pan.custom_minimum_size = Vector2(280, 0)
	left_pan.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_child(left_pan)
	var lvb := VBoxContainer.new()
	lvb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	lvb.add_theme_constant_override("separation", 6)
	left_pan.add_child(lvb)

	var cl_row := _make_form_row(lvb, "Clan:", 52.0)
	_clan_edit = LineEdit.new()
	_clan_edit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_clan_edit.placeholder_text = "e.g. Shen of Willow Ford"
	_clan_edit.text_changed.connect(func(_t: String) -> void: _update_footer_summary())
	cl_row.add_child(_clan_edit)

	var p_hdr: Label = _theme.make_label(11)
	p_hdr.text = "Quick-Add Relative (up to 6)"
	p_hdr.add_theme_color_override("font_color", _col_hi)
	lvb.add_child(p_hdr)

	for preset in [
		["+ Dao-Partner (Spouse)", "spouse", "home_settlement", "mortal", false],
		["+ Sworn Sibling Companion", "sworn_sibling", "travel_companion", "mortal", false],
		["+ Golden Core Protector (-4)", "master", "distant_sect", "golden_core", false],
		["+ Poisoned / Bedridden Kin (+2)", "parent", "home_settlement", "poisoned", false],
		["+ Jealous Blood-Rival (+2)", "rival", "home_settlement", "blood_rival", false],
		["+ Ancestral Spirit Tablet", "parent", "ancestral_tablet", "mortal", false],
	]:
		var rel_id: String = str(preset[1])
		var pl_id: String = str(preset[2])
		var tier_id: String = str(preset[3])
		var obs: bool = bool(preset[4])
		var b: Button = _theme.make_button(str(preset[0]), 11, false)
		b.custom_minimum_size = Vector2(0, 30)
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT
		b.pressed.connect(func() -> void: _add_family_preset(rel_id, pl_id, tier_id, obs))
		lvb.add_child(b)

	var clr_b: Button = _theme.make_button("Clear All Relatives", 11, false)
	clr_b.pressed.connect(func() -> void:
		char_family_entries.clear()
		_rebuild_family_rows()
		update_preview()
	)
	lvb.add_child(clr_b)

	var rpan := _make_card_panel(_col_panel, _col_dim * 0.7, 10, 6)
	rpan.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rpan.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_child(rpan)
	var rvb := VBoxContainer.new()
	rvb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rvb.size_flags_vertical = Control.SIZE_EXPAND_FILL
	rvb.add_theme_constant_override("separation", 6)
	rpan.add_child(rvb)

	_family_count_lbl = _theme.make_label(12)
	_family_count_lbl.text = "Current Lineage (0 / 6)"
	_family_count_lbl.add_theme_color_override("font_color", _col_hi)
	rvb.add_child(_family_count_lbl)

	_family_scroll = ScrollContainer.new()
	_family_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_family_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_family_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	rvb.add_child(_family_scroll)
	_theme.configure_touch_scroll(_family_scroll)

	_family_rows_vbox = VBoxContainer.new()
	_family_rows_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_family_rows_vbox.add_theme_constant_override("separation", 6)
	_family_scroll.add_child(_family_rows_vbox)
	_rebuild_family_rows()


func _add_family_preset(rel_id: String, pl_id: String, tier_id: String, obs: bool) -> void:
	if char_family_entries.size() >= 6:
		return
	var def_name := sim.roll_random_name(randi()) if sim != null else "Lin Wuyou"
	var def_age := 56 if (rel_id in ["master", "parent"]) else 21
	char_family_entries.append({
		"name": def_name,
		"sex": "female" if (char_family_entries.size() % 2 == 0) else "male",
		"age": def_age,
		"relation": rel_id,
		"spirit_root": "",
		"obsessive": obs,
		"placement": pl_id,
		"tier": tier_id,
	})
	_rebuild_family_rows()
	update_preview()


func _rebuild_family_rows() -> void:
	if _family_rows_vbox == null:
		return
	for c in _family_rows_vbox.get_children():
		_family_rows_vbox.remove_child(c)
		c.queue_free()
	if _family_count_lbl != null:
		_family_count_lbl.text = "Current Lineage (%d / 6)" % char_family_entries.size()
	if char_family_entries.is_empty():
		var el: Label = _theme.make_label(12)
		el.text = "No custom relatives yet, embark as a lone orphan, or add kin on the left."
		el.add_theme_color_override("font_color", _col_dim)
		_family_rows_vbox.add_child(el)
		return
	var rel_pairs := [
		["Sworn Sibling", "sworn_sibling"], ["Spouse", "spouse"], ["Sibling", "sibling"],
		["Parent", "parent"], ["Child", "child"], ["Master", "master"],
		["Disciple", "disciple"], ["Rival", "rival"],
	]
	var place_pairs := [
		["Companion", "travel_companion"], ["Home Town", "home_settlement"],
		["Distant Sect", "distant_sect"], ["Ancestor Tablet", "ancestral_tablet"],
	]
	var tiers: Array = char_options_data.get("family_tiers", [])
	_family_thumb_caches.clear()
	for idx in char_family_entries.size():
		var ridx: int = idx
		var entry: Dictionary = char_family_entries[ridx]
		if not entry.has("portrait_seed"):
			entry["portrait_seed"] = (char_world_seed * 31 + ridx * 137 + 17) % 99999 + 1
		var card := _make_card_panel(Color(0.06, 0.09, 0.12, 1.0), _col_dim * 0.55, 6, 4)
		var outer_h := HBoxContainer.new()
		outer_h.add_theme_constant_override("separation", 8)
		card.add_child(outer_h)

		var tframe := _make_card_panel(Color(0.035, 0.045, 0.06, 1.0), _col_hi * 0.8, 2, 2)
		var t_rect := TextureRect.new()
		t_rect.custom_minimum_size = Vector2(48, 48)
		t_rect.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
		t_rect.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		t_rect.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		tframe.add_child(t_rect)
		outer_h.add_child(tframe)
		var tcache := []
		_family_thumb_caches.append(tcache)
		if sim != null:
			var fp: Dictionary = sim.preview_family_member_portrait(
				char_world_seed,
				entry,
				int(char_color_idx.get("skin", -1)),
				int(char_color_idx.get("hair", -1))
			)
			var fsz := int(fp.get("size", 0))
			var frgba: PackedByteArray = fp.get("rgba", PackedByteArray())
			if fsz > 0 and frgba.size() == fsz * fsz * 4:
				_theme.update_rgba_texture(t_rect, tcache, fsz, fsz, frgba)

		var v := VBoxContainer.new()
		v.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		v.add_theme_constant_override("separation", 4)
		outer_h.add_child(v)

		var r1 := HBoxContainer.new()
		r1.add_theme_constant_override("separation", 5)
		v.add_child(r1)
		var ne := LineEdit.new()
		ne.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		ne.text = str(entry.get("name", ""))
		ne.text_changed.connect(func(t: String) -> void: char_family_entries[ridx]["name"] = t)
		r1.add_child(ne)
		var rb: Button = _theme.make_button("🎲", 11, false)
		rb.tooltip_text = "Roll Name"
		rb.pressed.connect(func() -> void:
			if sim != null:
				var nm := sim.roll_random_name(randi())
				char_family_entries[ridx]["name"] = nm
				ne.text = nm
		)
		r1.add_child(rb)
		var fb: Button = _theme.make_button("🎲 Face", 10, false)
		fb.tooltip_text = "Reroll relative's face (blood kin inherit clan hair/skin tones)"
		fb.pressed.connect(func() -> void:
			char_family_entries[ridx]["portrait_seed"] = (int(char_family_entries[ridx].get("portrait_seed", 1)) + randi_range(19, 433)) % 99999 + 1
			_rebuild_family_rows()
		)
		r1.add_child(fb)
		var sb: Button = _theme.make_button("F" if str(entry.get("sex", "female")) == "female" else "M", 11, false)
		sb.pressed.connect(func() -> void:
			var nxt := "male" if str(char_family_entries[ridx].get("sex", "female")) == "female" else "female"
			char_family_entries[ridx]["sex"] = nxt
			sb.text = "F" if nxt == "female" else "M"
			_rebuild_family_rows()
		)
		r1.add_child(sb)
		var al: Label = _theme.make_label(11)
		al.autowrap_mode = TextServer.AUTOWRAP_OFF
		al.text = "Age %d" % int(entry.get("age", 20))
		r1.add_child(al)
		var db: Button = _theme.make_button("✕", 11, false)
		db.pressed.connect(func() -> void:
			char_family_entries.remove_at(ridx)
			_rebuild_family_rows()
			update_preview()
		)
		r1.add_child(db)

		var r2 := HFlowContainer.new()
		r2.add_theme_constant_override("h_separation", 5)
		r2.add_theme_constant_override("v_separation", 3)
		v.add_child(r2)

		var rel_opt := OptionButton.new()
		for j in rel_pairs.size():
			rel_opt.add_item(str(rel_pairs[j][0]), j)
			rel_opt.set_item_metadata(j, str(rel_pairs[j][1]))
			if str(rel_pairs[j][1]) == str(entry.get("relation", "sworn_sibling")):
				rel_opt.selected = j
		rel_opt.item_selected.connect(func(sel: int) -> void:
			char_family_entries[ridx]["relation"] = str(rel_opt.get_item_metadata(sel))
			update_preview()
		)
		r2.add_child(rel_opt)

		var pl_opt := OptionButton.new()
		for j in place_pairs.size():
			pl_opt.add_item(str(place_pairs[j][0]), j)
			pl_opt.set_item_metadata(j, str(place_pairs[j][1]))
			if str(place_pairs[j][1]) == str(entry.get("placement", "travel_companion")):
				pl_opt.selected = j
		pl_opt.item_selected.connect(func(sel: int) -> void:
			char_family_entries[ridx]["placement"] = str(pl_opt.get_item_metadata(sel))
		)
		r2.add_child(pl_opt)

		var tr_opt := OptionButton.new()
		for j in tiers.size():
			var td: Dictionary = tiers[j]
			var ddelta := -int(td.get("destiny_cost", 0))
			tr_opt.add_item("%s [%s]" % [str(td.get("label", "")), _fmt_delta(ddelta)], j)
			tr_opt.set_item_metadata(j, str(td.get("id", "mortal")))
			if str(td.get("id", "mortal")) == str(entry.get("tier", "mortal")):
				tr_opt.selected = j
		tr_opt.item_selected.connect(func(sel: int) -> void:
			char_family_entries[ridx]["tier"] = str(tr_opt.get_item_metadata(sel))
			update_preview()
		)
		r2.add_child(tr_opt)

		var obs_c := CheckBox.new()
		obs_c.text = "Obsessive"
		obs_c.button_pressed = bool(entry.get("obsessive", false))
		obs_c.toggled.connect(func(on: bool) -> void: char_family_entries[ridx]["obsessive"] = on)
		r2.add_child(obs_c)

		_family_rows_vbox.add_child(card)
	_theme.configure_touch_scroll(_family_scroll)


# ---------------------------------------------------------------------------
# Stage 5, World Forge, Density Sliders, Custom Sects & History Weaver
# ---------------------------------------------------------------------------
func _build_stage5(root: VBoxContainer) -> void:
	root.add_child(_make_stage_heading(
		"Stage 5 · World Forge, Density Sliders, Custom Sects & History Weaver",
		"Reroll World keeps your portrait & Destiny choices untouched!"
	))

	_s5_same_world_card = _make_card_panel(_col_panel, _col_teal, 14, 12)
	_s5_same_world_card.visible = false
	_s5_same_world_card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_s5_same_world_card.size_flags_vertical = Control.SIZE_EXPAND_FILL
	root.add_child(_s5_same_world_card)
	var sw_vb := VBoxContainer.new()
	sw_vb.add_theme_constant_override("separation", 10)
	_s5_same_world_card.add_child(sw_vb)
	var sw_hdr: Label = _theme.make_label(16)
	sw_hdr.text = "Continuing in Existing Living World"
	sw_hdr.add_theme_color_override("font_color", _col_hi)
	sw_vb.add_child(sw_hdr)
	_s5_same_world_lbl = _theme.make_label(12)
	_s5_same_world_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_s5_same_world_lbl.text = "All existing factions, borders, towns, history, graves, and retired NPCs remain intact. Choose how many years pass before your new character steps onto the Dao:"
	sw_vb.add_child(_s5_same_world_lbl)
	var sw_row := HBoxContainer.new()
	sw_row.add_theme_constant_override("separation", 8)
	sw_vb.add_child(sw_row)
	for yrs in [0, 5, 20]:
		var yv: int = yrs
		var sb: Button = _theme.make_button("+%d Yr Skip" % yv, 12, yv == same_world_skip_years)
		sb.pressed.connect(func() -> void:
			same_world_skip_years = yv
			for bi in _s5_skip_btns.size():
				var skip_vals: Array[int] = [0, 5, 20]
				var match_y: bool = (skip_vals[bi] == same_world_skip_years)
				_theme.restyle_button(_s5_skip_btns[bi], _col_bg, _col_panel, _col_hi, _col_text, _col_dim, match_y, 12)
			update_preview()
		)
		sw_row.add_child(sb)
		_s5_skip_btns.append(sb)

	var split := HBoxContainer.new()
	_s5_new_world_split = split
	split.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	split.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_theme_constant_override("separation", 10)
	root.add_child(split)

	_s5_left_scroll = ScrollContainer.new()
	_s5_left_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_s5_left_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_s5_left_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	split.add_child(_s5_left_scroll)
	_theme.configure_touch_scroll(_s5_left_scroll)

	var lpan := _make_card_panel(_col_panel, _col_dim * 0.7, 8, 6)
	lpan.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_s5_left_scroll.add_child(lpan)
	var lvb := VBoxContainer.new()
	lvb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	lvb.add_theme_constant_override("separation", 5)
	lpan.add_child(lvb)

	_size_btns_row = HFlowContainer.new()
	_size_btns_row.add_theme_constant_override("h_separation", 5)
	_size_btns_row.add_theme_constant_override("v_separation", 4)
	lvb.add_child(_size_btns_row)

	var seed_row := HBoxContainer.new()
	seed_row.add_theme_constant_override("separation", 6)
	lvb.add_child(seed_row)
	var sl: Label = _theme.make_label(11)
	sl.text = "Seed:"
	sl.autowrap_mode = TextServer.AUTOWRAP_OFF
	seed_row.add_child(sl)
	_seed_edit = LineEdit.new()
	_seed_edit.custom_minimum_size = Vector2(90, 28)
	_seed_edit.text = str(char_world_seed)
	var apply_seed := func(txt: String) -> void:
		if txt.strip_edges().is_valid_int():
			char_world_seed = maxi(1, int(txt.strip_edges()))
			_reconfigure_weaver(true)
			update_preview()
	_seed_edit.text_submitted.connect(apply_seed)
	_seed_edit.focus_exited.connect(func() -> void: apply_seed.call(_seed_edit.text))
	seed_row.add_child(_seed_edit)
	var b_reroll_w: Button = _theme.make_button("Reroll World (Keeps Face!)", 11, false)
	b_reroll_w.pressed.connect(func() -> void:
		char_world_seed = randi_range(1, 999999)
		_seed_edit.text = str(char_world_seed)
		weaver_playing = false
		if _weaver_play_btn != null:
			_weaver_play_btn.text = "Play"
		_reconfigure_weaver(true)
		_step_weaver(weaver_target_years)
		update_preview()
	)
	seed_row.add_child(b_reroll_w)

	# 3 World Density Controls
	var dens_grid := VBoxContainer.new()
	dens_grid.add_theme_constant_override("separation", 3)
	lvb.add_child(dens_grid)
	for pair in [
		["settlement", "Settlements & Markets"],
		["liveliness", "NPCs & Caravans"],
		["realms", "Secret Realms & 7★–9★"],
	]:
		var dkey: String = str(pair[0])
		var dcap: String = str(pair[1])
		var dr := HBoxContainer.new()
		dr.add_theme_constant_override("separation", 5)
		var dl: Label = _theme.make_label(11)
		dl.text = dcap
		dl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		dr.add_child(dl)
		var vl: Label = _theme.make_label(11)
		vl.autowrap_mode = TextServer.AUTOWRAP_OFF
		vl.custom_minimum_size = Vector2(44, 0)
		vl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		vl.text = "100%"
		vl.add_theme_color_override("font_color", _col_hi)
		_density_lbls[dkey] = vl
		var bm: Button = _theme.make_button("-", 11, false)
		bm.custom_minimum_size = Vector2(28, 24)
		bm.pressed.connect(func() -> void: _step_density(dkey, -1))
		var bp: Button = _theme.make_button("+", 11, false)
		bp.custom_minimum_size = Vector2(28, 24)
		bp.pressed.connect(func() -> void: _step_density(dkey, 1))
		dr.add_child(bm)
		dr.add_child(vl)
		dr.add_child(bp)
		dens_grid.add_child(dr)

	var map_frame := _make_card_panel(Color(0.04, 0.06, 0.09, 1.0), _col_hi, 3, 2)
	lvb.add_child(map_frame)
	_weaver_map_tex = TextureRect.new()
	_weaver_map_tex.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	_weaver_map_tex.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	_weaver_map_tex.custom_minimum_size = Vector2(360, 145)
	_weaver_map_tex.mouse_filter = Control.MOUSE_FILTER_STOP
	_weaver_map_tex.gui_input.connect(_on_weaver_map_click)
	map_frame.add_child(_weaver_map_tex)
	_sect_pick_lbl = _theme.make_label(10)
	_sect_pick_lbl.add_theme_color_override("font_color", Color.html("#f2d479"))
	_sect_pick_lbl.text = "Sect Start Site: Click any walkable land tile above (optional)."
	lvb.add_child(_sect_pick_lbl)

	var wctrl := HFlowContainer.new()
	wctrl.add_theme_constant_override("h_separation", 4)
	wctrl.add_theme_constant_override("v_separation", 3)
	lvb.add_child(wctrl)
	_weaver_span_opt = OptionButton.new()
	_weaver_span_opt.add_item("150 Yrs", 150)
	_weaver_span_opt.add_item("400 Yrs", 400)
	_weaver_span_opt.add_item("1,000 Yrs", 1000)
	_weaver_span_opt.selected = 1
	_weaver_span_opt.item_selected.connect(func(i: int) -> void:
		weaver_target_years = _weaver_span_opt.get_item_id(i)
		weaver_playing = false
		_reconfigure_weaver(true)
	)
	wctrl.add_child(_weaver_span_opt)
	_weaver_play_btn = _theme.make_button("Play", 11, true)
	_weaver_play_btn.pressed.connect(func() -> void:
		if weaver_current_year >= weaver_target_years:
			_reconfigure_weaver(true)
			weaver_playing = true
		else:
			_reconfigure_weaver(false)
			weaver_playing = not weaver_playing
		_weaver_play_btn.text = "Pause" if weaver_playing else "Play"
	)
	wctrl.add_child(_weaver_play_btn)
	for step_pair in [["+50 Yrs", 50], ["+100 Yrs", 100], ["Fast-Fwd", 1000]]:
		var sy: int = int(step_pair[1])
		var sb: Button = _theme.make_button(str(step_pair[0]), 11, false)
		sb.pressed.connect(func() -> void:
			_reconfigure_weaver(false)
			weaver_playing = false
			_weaver_play_btn.text = "Play"
			_step_weaver(sy)
		)
		wctrl.add_child(sb)
	var b_rst: Button = _theme.make_button("Reset Yr 0", 11, false)
	b_rst.pressed.connect(func() -> void:
		weaver_playing = false
		_weaver_play_btn.text = "Play"
		_reconfigure_weaver(true)
	)
	wctrl.add_child(b_rst)

	_weaver_status_lbl = _theme.make_label(11)
	_weaver_status_lbl.add_theme_color_override("font_color", _col_hi)
	lvb.add_child(_weaver_status_lbl)
	_weaver_counts_lbl = _theme.make_label(10)
	_weaver_counts_lbl.add_theme_color_override("font_color", _col_dim)
	lvb.add_child(_weaver_counts_lbl)

	var cat_row := HFlowContainer.new()
	cat_row.add_theme_constant_override("h_separation", 4)
	cat_row.add_theme_constant_override("v_separation", 3)
	lvb.add_child(cat_row)
	var cnames := ["Eras", "Figures", "Wars", "Ruins", "Relics", "Towns"]
	for i in cnames.size():
		var cidx: int = i
		var cb: Button = _theme.make_button(cnames[i], 10, i == 0)
		cb.pressed.connect(func() -> void:
			weaver_category = cidx
			_refresh_weaver_encyclopedia()
		)
		cat_row.add_child(cb)
		_weaver_cat_btns.append(cb)

	_weaver_legend_lbl = _theme.make_label(10)
	_weaver_legend_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	lvb.add_child(_weaver_legend_lbl)

	# Right pane: Custom Sect Architect
	_s5_right_scroll = ScrollContainer.new()
	_s5_right_scroll.custom_minimum_size = Vector2(310, 0)
	_s5_right_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_s5_right_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	split.add_child(_s5_right_scroll)
	_theme.configure_touch_scroll(_s5_right_scroll)

	var rpan := _make_card_panel(_col_panel, _col_dim * 0.7, 8, 6)
	rpan.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_s5_right_scroll.add_child(rpan)
	var rvb := VBoxContainer.new()
	rvb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rvb.add_theme_constant_override("separation", 6)
	rpan.add_child(rvb)

	var s_hdr: Label = _theme.make_label(12)
	s_hdr.text = "Custom Sect Architect (Year-0 / Scheduled)"
	s_hdr.add_theme_color_override("font_color", _col_teal)
	rvb.add_child(s_hdr)

	var sn_row := HBoxContainer.new()
	sn_row.add_theme_constant_override("separation", 5)
	rvb.add_child(sn_row)
	_sect_name_edit = LineEdit.new()
	_sect_name_edit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_sect_name_edit.placeholder_text = "e.g. Jade-Lotus Pavilion"
	sn_row.add_child(_sect_name_edit)
	var b_sname: Button = _theme.make_button("🎲 Name", 11, false)
	b_sname.pressed.connect(func() -> void:
		if sim != null:
			var tr := str(_sect_trad_opt.get_item_metadata(_sect_trad_opt.selected)) if _sect_trad_opt.selected >= 0 else "orthodox"
			_sect_name_edit.text = sim.roll_random_sect_name(randi(), tr)
	)
	sn_row.add_child(b_sname)

	var opt_row := HFlowContainer.new()
	opt_row.add_theme_constant_override("h_separation", 5)
	opt_row.add_theme_constant_override("v_separation", 4)
	rvb.add_child(opt_row)
	_sect_trad_opt = OptionButton.new()
	_sect_trad_opt.custom_minimum_size = Vector2(150, 28)
	for tr in [["Orthodox Sword/Dao", "orthodox"], ["Unorthodox / Demonic", "demonic"], ["Monastic (Fomen)", "monastic"], ["Beggars' Sect", "beggar"]]:
		var idx := _sect_trad_opt.item_count
		_sect_trad_opt.add_item(str(tr[0]), idx)
		_sect_trad_opt.set_item_metadata(idx, str(tr[1]))
	opt_row.add_child(_sect_trad_opt)

	_sect_elem_opt = OptionButton.new()
	for el in ["Wood", "Fire", "Earth", "Metal", "Water"]:
		_sect_elem_opt.add_item(el)
	opt_row.add_child(_sect_elem_opt)

	_sect_yr_opt = OptionButton.new()
	for yr in [0, 100, 250]:
		var yi := _sect_yr_opt.item_count
		_sect_yr_opt.add_item("Founded Yr %d" % yr, yr)
		_sect_yr_opt.set_item_metadata(yi, yr)
	opt_row.add_child(_sect_yr_opt)

	_sect_fate_btn = _theme.make_button("Policy: Organic History (Grow or Ruin)", 11, false)
	_sect_fate_btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_sect_fate_btn.pressed.connect(func() -> void:
		custom_sect_fate_anchor = not custom_sect_fate_anchor
		_sect_fate_btn.text = "Policy: Protected Anchor (Survives)" if custom_sect_fate_anchor else "Policy: Organic History (Grow or Ruin)"
		_theme.restyle_button(_sect_fate_btn, _col_bg, _col_panel, _col_hi, _col_text, _col_dim, custom_sect_fate_anchor, 11)
	)
	rvb.add_child(_sect_fate_btn)

	var b_add_sect: Button = _theme.make_button("+ Found Sect in History", 12, true)
	b_add_sect.custom_minimum_size = Vector2(0, 32)
	b_add_sect.pressed.connect(_on_add_custom_sect)
	rvb.add_child(b_add_sect)

	_sect_count_lbl = _theme.make_label(11)
	_sect_count_lbl.text = "Custom Sects in World History (0 / 8)"
	_sect_count_lbl.add_theme_color_override("font_color", _col_hi)
	rvb.add_child(_sect_count_lbl)

	_sect_list_vbox = VBoxContainer.new()
	_sect_list_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_sect_list_vbox.add_theme_constant_override("separation", 5)
	rvb.add_child(_sect_list_vbox)
	_rebuild_custom_sects_list()


func _refresh_size_buttons() -> void:
	if _size_btns_row == null:
		return
	for c in _size_btns_row.get_children():
		_size_btns_row.remove_child(c)
		c.queue_free()
	for raw in char_options_data.get("continent_sizes", []):
		var cs: Dictionary = raw
		var cid := str(cs.get("id", "continental"))
		var b: Button = _theme.make_button(str(cs.get("label", cid)), 10, cid == _size_id)
		b.pressed.connect(func() -> void:
			_size_id = cid
			_refresh_size_buttons()
			_reconfigure_weaver(true)
			update_preview()
		)
		_size_btns_row.add_child(b)


func _step_density(key: String, dir: int) -> void:
	var cur := density_settlement if key == "settlement" else (density_liveliness if key == "liveliness" else density_realms)
	var idx := DENSITY_STEPS.find(cur)
	if idx < 0:
		idx = 1
	idx = clampi(idx + dir, 0, DENSITY_STEPS.size() - 1)
	var nxt: int = DENSITY_STEPS[idx]
	if key == "settlement":
		density_settlement = nxt
	elif key == "liveliness":
		density_liveliness = nxt
	else:
		density_realms = nxt
	if _density_lbls.has(key):
		(_density_lbls[key] as Label).text = "%d%%" % nxt
	_reconfigure_weaver(true)
	update_preview()


func _on_add_custom_sect() -> void:
	if custom_sects.size() >= 8:
		return
	var tr_id := str(_sect_trad_opt.get_item_metadata(_sect_trad_opt.selected)) if _sect_trad_opt.selected >= 0 else "orthodox"
	var nm := _sect_name_edit.text.strip_edges()
	if nm == "" and sim != null:
		nm = sim.roll_random_sect_name(randi(), tr_id)
	elif nm == "":
		nm = "Cloud-Crane Pavilion"
	var el_id := _sect_elem_opt.get_item_text(_sect_elem_opt.selected).to_lower()
	var yr := int(_sect_yr_opt.get_item_metadata(_sect_yr_opt.selected))
	custom_sects.append({
		"name": nm,
		"tradition": tr_id,
		"element": el_id,
		"emergence_year": yr,
		"fate_policy": "protected_anchor" if custom_sect_fate_anchor else "organic_history",
	})
	_sect_name_edit.text = ""
	_reconfigure_weaver(true)
	if weaver_current_year == 0 and _stage == 4:
		_step_weaver(weaver_target_years)
	_rebuild_custom_sects_list()


func _rebuild_custom_sects_list() -> void:
	if _sect_list_vbox == null:
		return
	for c in _sect_list_vbox.get_children():
		_sect_list_vbox.remove_child(c)
		c.queue_free()
	if _sect_count_lbl != null:
		_sect_count_lbl.text = "Custom Sects in World History (%d / 8)" % custom_sects.size()
	if custom_sects.is_empty():
		var el: Label = _theme.make_label(11)
		el.text = "Add custom Year-0 or scheduled sects above and watch history grow them into 4-tile Grand Sects, or crumble them into explorable ruins!"
		el.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		el.add_theme_color_override("font_color", _col_dim)
		_sect_list_vbox.add_child(el)
		return
	for idx in custom_sects.size():
		var sidx: int = idx
		var cs: Dictionary = custom_sects[sidx]
		var st_dict: Dictionary = _last_weaver_sects_status[sidx] if sidx < _last_weaver_sects_status.size() else {}
		var is_ruin := bool(st_dict.get("fallen_ruin", false))
		var status_txt := str(st_dict.get("status", "Pending Yr %d" % int(cs.get("emergence_year", 0))))
		var pol_short := "Protected" if str(cs.get("fate_policy", "")) == "protected_anchor" else "Organic"
		var card := _make_card_panel(
			Color(0.20, 0.08, 0.09, 1.0) if is_ruin else Color(0.06, 0.11, 0.13, 1.0),
			_col_danger if is_ruin else _col_teal,
			6,
			4
		)
		var hb := HBoxContainer.new()
		hb.add_theme_constant_override("separation", 6)
		card.add_child(hb)
		var vb := VBoxContainer.new()
		vb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		var nl: Label = _theme.make_label(12)
		nl.text = str(cs.get("name", ""))
		nl.add_theme_color_override("font_color", _col_danger if is_ruin else _col_text)
		vb.add_child(nl)
		var ml: Label = _theme.make_label(10)
		ml.text = "%s · %s · Yr %d · %s\nStatus: %s" % [
			str(cs.get("tradition", "")).capitalize(),
			str(cs.get("element", "")).capitalize(),
			int(cs.get("emergence_year", 0)),
			pol_short,
			status_txt,
		]
		ml.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		ml.add_theme_color_override("font_color", _col_danger if is_ruin else _col_teal)
		vb.add_child(ml)
		hb.add_child(vb)
		var rem: Button = _theme.make_button("✕", 11, false)
		rem.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		rem.pressed.connect(func() -> void:
			custom_sects.remove_at(sidx)
			_reconfigure_weaver(true)
			_rebuild_custom_sects_list()
		)
		hb.add_child(rem)
		_sect_list_vbox.add_child(card)


func _reconfigure_weaver(force: bool) -> void:
	if sim == null:
		return
	var wseed := maxi(1, int(_seed_edit.text)) if _seed_edit != null and _seed_edit.text.is_valid_int() else char_world_seed
	var key := "%d:%s:%d:%d:%d:%d:%d" % [wseed, _size_id, weaver_target_years, density_settlement, density_liveliness, density_realms, custom_sects.size()]
	if not force and weaver_initialized_key == key:
		return
	weaver_initialized_key = key
	var snap: Dictionary = sim.weaver_configure({
		"seed": wseed,
		"continent_size": _size_id,
		"target_years": weaver_target_years,
		"settlement_density": density_settlement,
		"liveliness_density": density_liveliness,
		"realms_density": density_realms,
		"custom_sects": custom_sects.duplicate(true),
	})
	_apply_weaver_snapshot(snap)


func _step_weaver(delta_years: int) -> void:
	if sim == null:
		return
	var snap: Dictionary = sim.weaver_step(delta_years)
	_apply_weaver_snapshot(snap)


func _apply_weaver_snapshot(snap: Dictionary) -> void:
	if not snap.has("current_year"):
		return
	weaver_current_year = int(snap.current_year)
	weaver_target_years = int(snap.target_years)
	if bool(snap.get("finished", false)):
		weaver_playing = false
		if _weaver_play_btn != null:
			_weaver_play_btn.text = "Play"
	_weaver_status_lbl.text = "Year %d / %d, %s (%s)" % [
		weaver_current_year, weaver_target_years, str(snap.era_name), str(snap.era_theme)
	]
	_weaver_counts_lbl.text = "Sites: %d · Figures: %d · Scars: %d · Ruins: %d · Relics: %d" % [
		int(snap.get("sites_count", 0)),
		int(snap.get("figures_count", 0)),
		int(snap.get("conflicts_count", 0)),
		int(snap.get("fallen_count", 0)),
		int(snap.get("relics_count", 0)),
	]
	_last_weaver_sects_status = snap.get("custom_sects_status", [])
	_last_weaver_dims = Vector2i(int(snap.width), int(snap.height))
	_theme.update_rgba_texture(_weaver_map_tex, _weaver_map_cache, int(snap.width), int(snap.height), snap.rgba)
	_refresh_weaver_encyclopedia()
	_rebuild_custom_sects_list()


func _on_weaver_map_click(event: InputEvent) -> void:
	if not (event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT):
		return
	if sim == null or _weaver_map_tex == null or _last_weaver_dims.x <= 0 or _last_weaver_dims.y <= 0:
		return
	var r := _weaver_map_tex.size
	var mw := float(_last_weaver_dims.x)
	var mh := float(_last_weaver_dims.y)
	var scale := minf(r.x / mw, r.y / mh)
	var draw_sz := Vector2(mw * scale, mh * scale)
	var origin := (r - draw_sz) * 0.5
	var local: Vector2 = event.position - origin
	if local.x < 0.0 or local.y < 0.0 or local.x >= draw_sz.x or local.y >= draw_sz.y:
		return
	var tx := clampi(int(floor(local.x / scale)), 1, _last_weaver_dims.x - 2)
	var ty := clampi(int(floor(local.y / scale)), 1, _last_weaver_dims.y - 2)
	var res: Dictionary = sim.weaver_set_sect_pick(tx, ty)
	if not bool(res.get("ok", false)):
		return
	if not bool(res.get("walkable", false)):
		if _sect_pick_lbl != null:
			_sect_pick_lbl.text = "Tile [%d,%d] (%s) is impassable. Click a walkable land tile." % [tx, ty, str(res.get("terrain", ""))]
		return
	_sect_pick_xy = Vector2i(tx, ty)
	if _sect_pick_lbl != null:
		_sect_pick_lbl.text = "Sect Site [%d,%d]: %s · %s | %s | %s | Near: %s" % [
			tx, ty, str(res.get("province", "")), str(res.get("terrain", "")),
			str(res.get("qi_label", "")), str(res.get("resources", "")), str(res.get("nearest_site", "")),
		]
	var snap: Dictionary = sim.weaver_step(0)
	_apply_weaver_snapshot(snap)


func _refresh_weaver_encyclopedia() -> void:
	if sim == null or _weaver_legend_lbl == null:
		return
	for i in _weaver_cat_btns.size():
		_theme.restyle_button(_weaver_cat_btns[i], _col_bg, _col_panel, _col_hi, _col_text, _col_dim, i == weaver_category, 10)
	var arr: PackedStringArray = sim.weaver_encyclopedia(weaver_category)
	_weaver_legend_lbl.text = "\n".join(arr) if not arr.is_empty() else "(Press Play or +50 Yrs to weave history.)"


func _process(delta: float) -> void:
	if not visible or not weaver_playing:
		return
	weaver_accum += delta
	if weaver_accum >= 0.12:
		weaver_accum = 0.0
		_step_weaver(10)


# ---------------------------------------------------------------------------
# Public API & Synchronization
# ---------------------------------------------------------------------------
func populate_options() -> void:
	if sim == null:
		return
	char_options_data = sim.character_options()
	_char_bg_opt.clear()
	for bg in char_options_data.get("backgrounds", []):
		_char_bg_opt.add_item(str(bg.name))
	_trait1_opt.clear()
	_trait1_opt.add_item("Random Trait")
	for t in char_options_data.get("traits", []):
		_trait1_opt.add_item(str(t.name))
	_refresh_trait2_choices()
	_rebuild_portrait_layers()
	_rebuild_scenario_cards()
	_refresh_stage2_species()
	_rebuild_stage3_lists()
	_refresh_size_buttons()
	_rebuild_family_rows()
	_rebuild_custom_sects_list()


func _refresh_trait2_choices() -> void:
	var traits: Array = char_options_data.get("traits", [])
	var t1_idx := _trait1_opt.selected - 1
	var t1_id := ""
	var t1_excl := PackedStringArray()
	if t1_idx >= 0 and t1_idx < traits.size():
		t1_id = str(traits[t1_idx].id)
		t1_excl = str(traits[t1_idx].excludes).split(",", false)
	_trait2_opt.clear()
	_trait2_opt.add_item("Random Compatible")
	_trait2_opt.set_item_metadata(0, "")
	for t in traits:
		var tid := str(t.id)
		var excl := str(t.excludes).split(",", false)
		if tid == t1_id or t1_excl.has(tid) or (t1_id != "" and excl.has(t1_id)):
			continue
		var ii := _trait2_opt.item_count
		_trait2_opt.add_item(str(t.name))
		_trait2_opt.set_item_metadata(ii, tid)


func open_same_world(retire_living: bool, skip_years: int = 0) -> void:
	same_world_mode = true
	same_world_retire = retire_living
	same_world_skip_years = maxi(0, skip_years)
	open_wizard(false, false, 0)
	if _btn_embark != null:
		_btn_embark.text = "Retire & Embark (+%d Yr)" % same_world_skip_years if retire_living else "Embark Same World (+%d Yr)" % same_world_skip_years


func open_wizard(sect_mode: bool, default_permadeath: bool, start_stage := 0) -> void:
	visible = true
	weaver_playing = false
	if not same_world_mode:
		_btn_embark.text = "Embark on the Dao"
	_char_mode_opt.selected = 1 if sect_mode else 0
	_char_death_opt.selected = 1 if default_permadeath else 0
	if sect_mode:
		char_selected_scenario_id = "sect_outer_disciple"
	if _seed_edit != null:
		_seed_edit.text = str(char_world_seed)
	_rebuild_scenario_cards()
	_refresh_stage2_species()
	_rebuild_stage3_lists()
	_refresh_size_buttons()
	set_stage(start_stage)
	update_preview()


func set_stage(stage_idx: int) -> void:
	_stage = clampi(stage_idx, 0, 4)
	for i in _stage_containers.size():
		_stage_containers[i].visible = (i == _stage)
	for i in _step_btns.size():
		var prefix := "✓ " if i < _stage else ""
		_step_btns[i].text = "%s%d. %s" % [prefix, i + 1, STAGE_LABELS[i]]
		_theme.restyle_button(_step_btns[i], _col_bg, _col_panel, _col_hi, _col_text, _col_dim, i == _stage, 12 if not _compact else 10)
	_btn_prev.disabled = (_stage == 0)
	_btn_next.visible = (_stage < 4)
	_btn_embark.visible = (_stage == 4)
	if _btn_title != null:
		_btn_title.text = ("✕ Cancel (Resume)" if same_world_retire else "← Back") if same_world_mode else "Title (Esc)"
	if _char_mode_opt != null:
		_char_mode_opt.disabled = same_world_mode
	if _char_death_opt != null:
		_char_death_opt.disabled = same_world_mode
	if _s5_new_world_split != null:
		_s5_new_world_split.visible = not same_world_mode
	if _s5_same_world_card != null:
		_s5_same_world_card.visible = same_world_mode
	for bi in _s5_skip_btns.size():
		var skip_vals: Array[int] = [0, 5, 20]
		var match_y: bool = (skip_vals[bi] == same_world_skip_years)
		_theme.restyle_button(_s5_skip_btns[bi], _col_bg, _col_panel, _col_hi, _col_text, _col_dim, match_y, 12)
	if _stage == 4:
		if same_world_mode:
			if _summary_lbl != null:
				_summary_lbl.add_theme_color_override("font_color", _col_teal)
				_summary_lbl.text = "Locked: %s in Existing Living World (+%d Yr skip)" % [
					"Retiring Current Cultivator" if same_world_retire else "New Wanderer",
					same_world_skip_years,
				]
			return
		_reconfigure_weaver(false)
		if weaver_current_year == 0:
			_step_weaver(weaver_target_years)


func open_family_demo() -> void:
	if _clan_edit != null and _clan_edit.text.strip_edges() == "":
		_clan_edit.text = "Shen of Willow Ford"
	if char_family_entries.is_empty():
		char_family_entries = [
			{"name": "Shen Yue", "sex": "female", "age": 19, "relation": "sworn_sibling", "spirit_root": "dual_wood_water", "obsessive": true, "placement": "travel_companion", "tier": "qi_condensation"},
			{"name": "Elder Mu Cang", "sex": "male", "age": 64, "relation": "master", "spirit_root": "heavenly_root", "obsessive": false, "placement": "distant_sect", "tier": "golden_core"},
			{"name": "Lin Bo", "sex": "male", "age": 54, "relation": "parent", "spirit_root": "", "obsessive": false, "placement": "home_settlement", "tier": "poisoned"},
		]
		_rebuild_family_rows()
	set_stage(3)
	update_preview()


func open_weaver_preview(step_yrs: int = 300) -> void:
	if custom_sects.is_empty():
		custom_sects = [
			{"name": "Misty Bamboo Pavilion", "tradition": "orthodox", "element": "wood", "emergence_year": 0, "fate_policy": "protected_anchor"},
			{"name": "Crimson Bell Cloister", "tradition": "monastic", "element": "fire", "emergence_year": 0, "fate_policy": "organic_history"},
		]
	set_stage(4)
	_reconfigure_weaver(true)
	if step_yrs > 0:
		_step_weaver(step_yrs)
	update_preview()


func open_weaver_towns_preview(step_yrs: int = 400) -> void:
	open_weaver_preview(step_yrs)
	weaver_category = 5
	_refresh_weaver_encyclopedia()


func collect_spec() -> Dictionary:
	var wseed := maxi(1, int(_seed_edit.text)) if _seed_edit != null and _seed_edit.text.is_valid_int() else char_world_seed
	var bgs: Array = char_options_data.get("backgrounds", [])
	var bg_id := str(bgs[_char_bg_opt.selected].id) if _char_bg_opt.selected >= 0 and _char_bg_opt.selected < bgs.size() else ""
	var selected_traits := PackedStringArray()
	var traits: Array = char_options_data.get("traits", [])
	if _trait1_opt.selected > 0 and _trait1_opt.selected - 1 < traits.size():
		selected_traits.append(str(traits[_trait1_opt.selected - 1].id))
	if _trait2_opt.selected > 0:
		var t2 := str(_trait2_opt.get_item_metadata(_trait2_opt.selected))
		if t2 != "":
			selected_traits.append(t2)
	var slots: Array = char_options_data.get("portrait_slots", [])
	var part_ids := PackedStringArray()
	for i in slots.size():
		var parts: Array = slots[i].get("parts", [])
		var sel := char_portrait_part_idx[i] if i < char_portrait_part_idx.size() else 0
		part_ids.append(str(parts[sel].id) if sel >= 0 and sel < parts.size() else "")
	var sects_out: Array = custom_sects.duplicate(true)
	if _sect_name_edit != null:
		var typed_sect := _sect_name_edit.text.strip_edges()
		if typed_sect != "" and sects_out.size() < 8:
			var dup := false
			for s in sects_out:
				if s is Dictionary and str(s.get("name", "")).strip_edges().to_lower() == typed_sect.to_lower():
					dup = true
					break
			if not dup:
				var tr_id := str(_sect_trad_opt.get_item_metadata(_sect_trad_opt.selected)) if _sect_trad_opt != null and _sect_trad_opt.selected >= 0 else "orthodox"
				var el_id := _sect_elem_opt.get_item_text(_sect_elem_opt.selected).to_lower() if _sect_elem_opt != null and _sect_elem_opt.selected >= 0 else "wood"
				var yr := int(_sect_yr_opt.get_item_metadata(_sect_yr_opt.selected)) if _sect_yr_opt != null and _sect_yr_opt.selected >= 0 else 0
				sects_out.append({
					"name": typed_sect,
					"tradition": tr_id,
					"element": el_id,
					"emergence_year": yr,
					"fate_policy": "protected_anchor" if custom_sect_fate_anchor else "organic_history",
				})
	return {
		"seed": wseed,
		"continent_size": _size_id,
		"history_years": maxi(weaver_current_year, weaver_target_years),
		"settlement_density": density_settlement,
		"liveliness_density": density_liveliness,
		"realms_density": density_realms,
		"custom_sects": sects_out,
		"scenario": char_selected_scenario_id,
		"species": char_selected_species_id,
		"unbound_sandbox": _chk_sandbox.button_pressed,
		"tutorial": _chk_tutorial.button_pressed,
		"name": _name_edit.text.strip_edges() if _name_edit != null else "",
		"sex": "female" if _sex_opt.selected == 1 else "male",
		"age": char_age,
		"background": bg_id,
		"spirit_root": char_selected_root_id,
		"traits": ",".join(selected_traits),
		"physique": char_selected_physique_id,
		"boons": ",".join(PackedStringArray(char_selected_boons)),
		"flaws": ",".join(PackedStringArray(char_selected_flaws)),
		"portrait_seed": char_portrait_seed,
		"portrait_parts": ",".join(part_ids),
		"portrait_skin": int(char_color_idx.get("skin", -1)),
		"portrait_hair": int(char_color_idx.get("hair", -1)),
		"portrait_hair_sub": int(char_color_idx.get("hair_sub", -1)),
		"portrait_eyes": int(char_color_idx.get("eyes", -1)),
		"portrait_eyes_right": int(char_color_idx.get("eyes_right", -1)),
		"portrait_cloth": int(char_color_idx.get("cloth", -1)),
		"portrait_trim": int(char_color_idx.get("trim", -1)),
		"portrait_ornament": int(char_color_idx.get("ornament", -1)),
		"portrait_transforms": JSON.stringify(_portrait_transforms),
		"sect_mode": _char_mode_opt.selected == 1,
		"sect_start_x": _sect_pick_xy.x,
		"sect_start_y": _sect_pick_xy.y,
		"permadeath": _char_death_opt.selected == 1,
		"clan_name": _clan_edit.text.strip_edges() if _clan_edit != null else "",
		"custom_family": char_family_entries.duplicate(true),
	}


func update_preview() -> void:
	if _syncing or sim == null:
		return
	if _age_lbl != null:
		_age_lbl.text = "Age %d" % char_age
	var spec := collect_spec()
	_last_eval = sim.evaluate_character_spec(spec)
	var psize := int(_last_eval.get("size", 0))
	var rgba: PackedByteArray = _last_eval.get("rgba", PackedByteArray())
	if _portrait_tex != null:
		_theme.update_rgba_texture(_portrait_tex, _portrait_cache, psize, psize, rgba)
	var act: Dictionary = sim.preview_character_actor(spec)
	if act.has("width") and _actor_tex != null:
		_theme.update_rgba_texture(_actor_tex, _actor_cache, int(act.width), int(act.height), act.rgba)
	for key in _stat_bars:
		var val: int = int(_last_eval.get(key, 50))
		(_stat_bars[key] as ProgressBar).value = clampf(float(val), 0.0, 100.0)
		(_stat_vals[key] as Label).text = str(val)
	if _derived_lbl != null:
		_derived_lbl.text = "HP %d · Qi %d · Lifespan %d · San %d" % [
			int(_last_eval.get("max_hp", 24)),
			int(_last_eval.get("max_qi", 10)),
			int(_last_eval.get("lifespan", 75)),
			int(_last_eval.get("sanity", 85)),
		]
	var rem := int(_last_eval.get("remaining", 0))
	var over := bool(_last_eval.get("over_budget", false))
	var sb_on := _chk_sandbox.button_pressed
	if sb_on:
		_destiny_lbl.text = "Destiny: %+d (Sandbox)" % rem
		_destiny_lbl.add_theme_color_override("font_color", _col_hi)
	elif over:
		_destiny_lbl.text = "OVER: %d pts" % rem
		_destiny_lbl.add_theme_color_override("font_color", _col_danger)
	else:
		_destiny_lbl.text = "Destiny: %+d pts" % rem
		_destiny_lbl.add_theme_color_override("font_color", _col_teal if rem >= 1 else _col_hi)
	_btn_embark.disabled = over
	if over:
		_btn_embark.text = "Destiny Overdrawn (%d pts)" % rem
	elif same_world_mode:
		_btn_embark.text = ("Retire & Embark (+%d Yr)" if same_world_retire else "Embark Same World (+%d Yr)") % same_world_skip_years
	else:
		_btn_embark.text = "Embark Into the Jianghu"
	_update_footer_summary()


func _update_footer_summary() -> void:
	if _summary_lbl == null:
		return
	var over := bool(_last_eval.get("over_budget", false))
	var rem := int(_last_eval.get("remaining", 0))
	if over:
		_summary_lbl.add_theme_color_override("font_color", _col_danger)
		_summary_lbl.text = "Balance %d pt(s) with Karmic Flaws or lower gifts." % absi(rem)
	elif same_world_mode:
		_summary_lbl.add_theme_color_override("font_color", _col_teal)
		_summary_lbl.text = "Locked: %s in Existing Living World (+%d Yr skip)" % [
			"Retiring Current Cultivator" if same_world_retire else "New Wanderer",
			same_world_skip_years,
		]
	else:
		_summary_lbl.add_theme_color_override("font_color", _col_dim)
		var nm := _name_edit.text.strip_edges() if _name_edit != null else ""
		_summary_lbl.text = "%s · %d Boon(s) · %d Flaw(s)" % [
			nm if nm != "" else "(Random Name)",
			char_selected_boons.size(),
			char_selected_flaws.size(),
		]


func _on_embark() -> void:
	if sim == null:
		return
	var spec := collect_spec()
	var err := ""
	if same_world_mode:
		err = sim.embark_same_world_custom(spec, same_world_skip_years, same_world_retire)
		if err == "":
			same_world_mode = false
			same_world_retire = false
			same_world_skip_years = 0
	else:
		err = sim.start_custom_game(mods_dir, spec)
	if err != "":
		_summary_lbl.add_theme_color_override("font_color", _col_danger)
		_summary_lbl.text = err
		return
	if _callbacks.has("enter_playing"):
		_callbacks.enter_playing.call()


func apply_layout(vp: Vector2) -> void:
	var win_sz := DisplayServer.window_get_size()
	var is_mobile_os := OS.has_feature("android") or OS.has_feature("ios")
	_compact = is_mobile_os or vp.y < 520.0 or vp.x < 960.0 or (win_sz.x > 0 and win_sz.x < 960) or (win_sz.y > 0 and win_sz.y < 520)
	offset_left = 0.0
	offset_right = 0.0
	offset_top = 0.0
	offset_bottom = 0.0
	anchor_left = 0.015 if _compact else 0.03
	anchor_right = 0.985 if _compact else 0.97
	anchor_top = 0.02 if _compact else 0.03
	anchor_bottom = 0.98 if _compact else 0.97
	if _scen_grid != null:
		_scen_grid.columns = 2 if _compact else 3
	if _portrait_tex != null:
		_portrait_tex.custom_minimum_size = Vector2(96, 96) if _compact else Vector2(160, 160)
		_actor_tex.custom_minimum_size = Vector2(56, 56) if _compact else Vector2(84, 84)
	if _s2_left_scroll != null:
		_s2_left_scroll.custom_minimum_size.x = 205.0 if _compact else 300.0
	if _summary_lbl != null:
		_summary_lbl.visible = not _compact
	if _chk_tutorial != null:
		_chk_tutorial.visible = not _compact
	if _weaver_map_tex != null:
		_weaver_map_tex.custom_minimum_size = Vector2(220, 96) if _compact else Vector2(360, 145)
	_apply_stage3_visibility()


func retheme(bg_col: Color, panel_col: Color, hi_col: Color, text_col: Color, dim_col: Color) -> void:
	_col_bg = bg_col
	_col_panel = panel_col
	_col_hi = hi_col
	_col_text = text_col
	_col_dim = dim_col
	_theme.set_panel_bg(self, bg_col, hi_col)
	for b in [_btn_rand_all, _btn_title, _btn_prev]:
		if b != null:
			_theme.restyle_button(b, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
	for b in [_btn_next, _btn_embark]:
		if b != null:
			_theme.restyle_button(b, bg_col, panel_col, hi_col, text_col, dim_col, true, 13)
	if _chk_sandbox != null:
		_chk_sandbox.add_theme_color_override("font_color", text_col)
		_chk_sandbox.add_theme_color_override("checkbox_unchecked_color", dim_col)
	if _chk_tutorial != null:
		_chk_tutorial.add_theme_color_override("font_color", text_col)
		_chk_tutorial.add_theme_color_override("checkbox_unchecked_color", dim_col)
	_rebuild_scenario_cards()
	_rebuild_stage3_lists()


func _make_stage_heading(title_s: String, sub_s: String) -> HBoxContainer:
	var hb := HBoxContainer.new()
	hb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hb.add_theme_constant_override("separation", 10)
	var tl: Label = _theme.make_label(16 if not _compact else 13)
	tl.text = title_s
	tl.autowrap_mode = TextServer.AUTOWRAP_OFF
	tl.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	tl.add_theme_color_override("font_color", _col_hi)
	hb.add_child(tl)
	var sl: Label = _theme.make_label(11 if not _compact else 10)
	sl.text = sub_s
	sl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sl.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	sl.autowrap_mode = TextServer.AUTOWRAP_OFF
	sl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	sl.add_theme_color_override("font_color", _col_dim)
	hb.add_child(sl)
	return hb


func _make_form_row(parent: VBoxContainer, caption: String, lbl_w: float = 96.0) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 6)
	parent.add_child(row)
	var lbl: Label = _theme.make_label(11)
	lbl.custom_minimum_size = Vector2(lbl_w, 0)
	lbl.text = caption
	lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	lbl.add_theme_color_override("font_color", _col_dim)
	row.add_child(lbl)
	return row


func _make_card_panel(_bg: Color, _border: Color, pad_x: int, pad_y: int) -> PanelContainer:
	if _theme != null:
		return _theme.make_card("lacquer", pad_x, pad_y)
	var p := PanelContainer.new()
	var sb := StyleBoxFlat.new()
	sb.bg_color = _bg
	sb.border_color = _border
	sb.set_border_width_all(1)
	sb.content_margin_left = pad_x
	sb.content_margin_right = pad_x
	sb.content_margin_top = pad_y
	sb.content_margin_bottom = pad_y
	p.add_theme_stylebox_override("panel", sb)
	return p


func _find_by_id(list: Array, target_id: String) -> Dictionary:
	for raw in list:
		var d: Dictionary = raw
		if str(d.get("id", "")) == target_id:
			return d
	return {}


func _fmt_delta(delta: int) -> String:
	return "+%d" % delta if delta > 0 else str(delta)
