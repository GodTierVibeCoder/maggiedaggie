extends Control
## Title Screen and Character Creation UI.

const XIANLU_VERSION := "v0.5.12"

var sim: XianluSim
var mods_dir := ""

# Title Screen
var title_backdrop: ColorRect
var title_scroll: ScrollContainer
var title_panel: PanelContainer
var title_heading: Label
var title_sub: Label
var title_meta: Label
var title_btn_continue: Button
var title_save_lbl: Label
var title_btn_saves: Button
var title_btn_new: Button
var title_btn_sect: Button
var title_btn_tutorials: Button
var title_btn_controls: Button
var title_btn_settings: Button
var title_btn_mods: Button
var title_btn_changelog: Button
var title_btn_discord: Button
var title_btn_quit: Button
var _latest_save_slot_id := "quicksave"

# Character Creation Screen
var char_panel: PanelContainer
var char_title_lbl: Label
var char_left_scroll: ScrollContainer
var char_right_scroll: ScrollContainer
var char_left_col: VBoxContainer
var char_portrait_frame: PanelContainer
var char_portrait_tex: TextureRect
var _char_portrait_cache := []
var char_actor_frame: PanelContainer
var char_actor_tex: TextureRect
var _char_actor_cache := []
var char_destiny_lbl: Label
var char_summary_panel: PanelContainer
var char_summary_lbl: Label
var char_tab_origin_btn: Button
var char_tab_portrait_btn: Button
var char_tab_weaver_btn: Button
var char_tab_family_btn: Button
var char_origin_vbox: VBoxContainer
var char_portrait_vbox: VBoxContainer
var char_weaver_vbox: VBoxContainer
var char_family_vbox: VBoxContainer
var char_clan_edit: LineEdit
var char_family_rows_vbox: VBoxContainer
var char_family_entries: Array[Dictionary] = []
var weaver_span_opt: OptionButton
var weaver_play_btn: Button
var weaver_status_lbl: Label
var weaver_counts_lbl: Label
var weaver_map_tex: TextureRect
var _weaver_map_cache := []
var weaver_legend_lbl: Label
var weaver_cat_btns: Array[Button] = []
var weaver_playing := false
var weaver_accum := 0.0
var weaver_current_year := 400
var weaver_target_years := 400
var weaver_category := 0
var weaver_initialized_key := ""
var char_scenario_opt: OptionButton
var char_species_opt: OptionButton
var char_sandbox_chk: CheckBox
var char_tutorial_chk: CheckBox
var char_name_edit: LineEdit
var char_sex_opt: OptionButton
var char_age_lbl: Label
var char_age_dec_btn: Button
var char_age_inc_btn: Button
var char_bg_opt: OptionButton
var char_root_opt: OptionButton
var char_trait1_opt: OptionButton
var char_trait2_opt: OptionButton
var char_phys_opt: OptionButton
var char_mode_opt: OptionButton
var char_death_opt: OptionButton
var char_continent_opt: OptionButton
var char_seed_edit: LineEdit
var char_roll_face_btn: Button
var char_roll_all_btn: Button
var char_roll_name_btn: Button
var char_roll_seed_btn: Button
var char_reset_portrait_btn: Button
var char_back_btn: Button
var char_start_btn: Button
var char_all_buttons: Array[Button] = []
var char_all_labels: Array[Label] = []
var char_all_checks: Array[CheckBox] = []

# 6-Chapter Tutorial Academy Screen
var tutorial_panel: PanelContainer
var tut_left_scroll: ScrollContainer
var tut_steps_scroll: ScrollContainer
var tut_detail_panel: PanelContainer
var tut_heading_lbl: Label
var tut_chap_title_lbl: Label
var tut_chap_diff_lbl: Label
var tut_chap_sum_lbl: Label
var tut_chap_example_lbl: Label
var tut_steps_box: VBoxContainer
var tut_safe_chk: CheckBox
var tut_back_btn: Button
var tut_comp_btn: Button
var tut_start_btn: Button
var tut_chap_btns: Array[Button] = []
var tut_chapters_cache: Array = []
var _tut_cache_mobile := false
var selected_tutorial_chapter := 1

var char_options_data: Dictionary = {}
var char_age := 19
var char_portrait_seed := 1
var char_world_seed := 42
var char_portrait_part_idx: Array[int] = []
var char_portrait_slot_lbls: Array[Label] = []
var char_color_idx: Dictionary = {"skin": -1, "hair": -1, "eyes": -1, "eyes_right": -1, "cloth": -1}
var char_color_lbls: Dictionary = {}
var char_color_swatches: Dictionary = {}
var _char_syncing := false
var _last_eval: Dictionary = {}
var _col_text := Color.WHITE
var _col_hi := Color.GOLD
var _col_danger := Color.INDIAN_RED

var _theme
var _callbacks := {}


func build(_ui_layer: CanvasLayer, theme, callbacks: Dictionary) -> void:
	_theme = theme
	_callbacks = callbacks
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_build_title_screen()
	_build_tutorial_screen()
	_build_char_create_screen()


func _build_title_screen() -> void:
	title_backdrop = ColorRect.new()
	title_backdrop.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(title_backdrop)

	title_scroll = ScrollContainer.new()
	title_scroll.set_anchors_preset(Control.PRESET_FULL_RECT)
	title_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	title_backdrop.add_child(title_scroll)

	var center := CenterContainer.new()
	center.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	center.size_flags_vertical = Control.SIZE_EXPAND_FILL
	title_scroll.add_child(center)

	var pad_margin := MarginContainer.new()
	pad_margin.add_theme_constant_override("margin_top", 10)
	pad_margin.add_theme_constant_override("margin_bottom", 10)
	pad_margin.add_theme_constant_override("margin_left", 10)
	pad_margin.add_theme_constant_override("margin_right", 10)
	center.add_child(pad_margin)

	title_panel = _theme.make_panel(22)
	title_panel.custom_minimum_size = Vector2(560, 0)
	pad_margin.add_child(title_panel)

	var tvbox := VBoxContainer.new()
	tvbox.add_theme_constant_override("separation", 8)
	title_panel.add_child(tvbox)

	title_heading = _theme.make_label(34)
	title_heading.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	title_heading.text = "仙 路   ·   X I A N L U"
	tvbox.add_child(title_heading)

	title_sub = _theme.make_label(15)
	title_sub.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	title_sub.text = "Cultivation Roguelike · Family & Lineage · Jianghu & Heavenly Court"
	tvbox.add_child(title_sub)

	var spacer := Control.new()
	spacer.custom_minimum_size = Vector2(0, 4)
	tvbox.add_child(spacer)

	title_btn_continue = _theme.make_button("Continue Journey", 16, true)
	title_btn_continue.pressed.connect(_on_title_continue)
	tvbox.add_child(title_btn_continue)

	title_save_lbl = _theme.make_label(12)
	title_save_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	tvbox.add_child(title_save_lbl)

	title_btn_saves = _theme.make_button("Load & Manage Saves", 15, false)
	title_btn_saves.pressed.connect(func() -> void:
		if _callbacks.has("open_save_manager"):
			_callbacks.open_save_manager.call()
	)
	tvbox.add_child(title_btn_saves)

	title_btn_new = _theme.make_button("New Journey  —  Character Creation", 16, true)
	title_btn_new.pressed.connect(func() -> void: _callbacks.open_char_create.call(false))
	tvbox.add_child(title_btn_new)

	title_btn_sect = _theme.make_button("Found a Sect  —  Colony Focus Mode", 16, false)
	title_btn_sect.pressed.connect(func() -> void: _callbacks.open_char_create.call(true))
	tvbox.add_child(title_btn_sect)

	title_btn_tutorials = _theme.make_button("Tutorials  —  6-Chapter Academy", 16, true)
	title_btn_tutorials.pressed.connect(func() -> void: open_tutorial_academy(selected_tutorial_chapter))
	tvbox.add_child(title_btn_tutorials)

	title_btn_controls = _theme.make_button("Dao Compendium & Controls (?)", 15, false)
	title_btn_controls.pressed.connect(func() -> void: _callbacks.open_title_modal.call("controls"))
	tvbox.add_child(title_btn_controls)

	title_btn_settings = _theme.make_button("Settings  —  UI Scale, Touch & Mods", 15, false)
	title_btn_settings.pressed.connect(func() -> void: _callbacks.open_settings.call())
	tvbox.add_child(title_btn_settings)

	title_btn_mods = _theme.make_button("Mod Validation Report", 15, false)
	title_btn_mods.pressed.connect(func() -> void: _callbacks.open_title_modal.call("mod_report"))
	tvbox.add_child(title_btn_mods)

	var foot_row := HBoxContainer.new()
	foot_row.add_theme_constant_override("separation", 8)
	tvbox.add_child(foot_row)

	title_btn_changelog = _theme.make_button("What's New (%s)" % XIANLU_VERSION, 14, false)
	title_btn_changelog.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_btn_changelog.pressed.connect(func() -> void: _callbacks.open_title_modal.call("changelog"))
	foot_row.add_child(title_btn_changelog)

	title_btn_discord = _theme.make_button("Join Discord", 14, false)
	title_btn_discord.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_btn_discord.tooltip_text = "Open the Xianlu community Discord server (https://discord.gg/2wW9WBNRtT)"
	title_btn_discord.pressed.connect(func() -> void: OS.shell_open("https://discord.gg/2wW9WBNRtT"))
	foot_row.add_child(title_btn_discord)

	title_btn_quit = _theme.make_button("Quit to Desktop", 14, false)
	title_btn_quit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_btn_quit.pressed.connect(func() -> void: _callbacks.quit.call())
	foot_row.add_child(title_btn_quit)

	_theme.configure_touch_scroll(title_scroll)
	title_meta = _theme.make_label(12)
	title_meta.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	tvbox.add_child(title_meta)


func _build_char_create_screen() -> void:
	char_panel = _theme.make_panel(14, true)
	char_panel.visible = false
	char_panel.anchor_left = 0.03
	char_panel.anchor_right = 0.97
	char_panel.anchor_top = 0.03
	char_panel.anchor_bottom = 0.97
	add_child(char_panel)

	var root_vbox := VBoxContainer.new()
	root_vbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	root_vbox.add_theme_constant_override("separation", 8)
	char_panel.add_child(root_vbox)

	char_title_lbl = _theme.make_label(22)
	char_title_lbl.text = "Establish Your Path — Character & Paperdoll Studio"
	root_vbox.add_child(char_title_lbl)

	var cols := HBoxContainer.new()
	cols.size_flags_vertical = Control.SIZE_EXPAND_FILL
	cols.add_theme_constant_override("separation", 18)
	root_vbox.add_child(cols)

	# Left column: Synchronized 96x96 Portrait (2x) + 48x48 Map Actor (2x) + Destiny + Persona summary (scrollable on phones)
	char_left_scroll = ScrollContainer.new()
	char_left_scroll.custom_minimum_size = Vector2(340, 0)
	char_left_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	char_left_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	cols.add_child(char_left_scroll)

	var left_col := VBoxContainer.new()
	char_left_col = left_col
	left_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_col.add_theme_constant_override("separation", 6)
	char_left_scroll.add_child(left_col)

	var pcenter := HBoxContainer.new()
	pcenter.alignment = BoxContainer.ALIGNMENT_CENTER
	pcenter.add_theme_constant_override("separation", 10)
	left_col.add_child(pcenter)
	char_portrait_frame = _theme.make_panel(5, true)
	char_portrait_frame.custom_minimum_size = Vector2(204, 204)
	pcenter.add_child(char_portrait_frame)
	char_portrait_tex = TextureRect.new()
	char_portrait_tex.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	char_portrait_tex.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	char_portrait_tex.custom_minimum_size = Vector2(192, 192)
	char_portrait_frame.add_child(char_portrait_tex)

	char_actor_frame = _theme.make_panel(6, false)
	char_actor_frame.custom_minimum_size = Vector2(110, 110)
	char_actor_frame.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	pcenter.add_child(char_actor_frame)
	char_actor_tex = TextureRect.new()
	char_actor_tex.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	char_actor_tex.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	char_actor_tex.custom_minimum_size = Vector2(96, 96)
	char_actor_frame.add_child(char_actor_tex)

	var face_btns := HBoxContainer.new()
	face_btns.alignment = BoxContainer.ALIGNMENT_CENTER
	face_btns.add_theme_constant_override("separation", 8)
	left_col.add_child(face_btns)
	char_roll_face_btn = _theme.make_button("Reroll Face", 13, false)
	char_roll_face_btn.pressed.connect(func() -> void:
		char_portrait_seed = (char_portrait_seed + 137) % 100000 + 1
		update_char_preview()
	)
	face_btns.add_child(char_roll_face_btn)
	char_all_buttons.append(char_roll_face_btn)

	char_roll_all_btn = _theme.make_button("Randomize All", 13, false)
	char_roll_all_btn.pressed.connect(_randomize_character)
	face_btns.add_child(char_roll_all_btn)
	char_all_buttons.append(char_roll_all_btn)

	char_destiny_lbl = _theme.make_label(14)
	char_destiny_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	char_destiny_lbl.text = "Destiny Points: 0 / 12"
	left_col.add_child(char_destiny_lbl)

	char_summary_panel = _theme.make_panel(10)
	char_summary_panel.size_flags_vertical = Control.SIZE_EXPAND_FILL
	left_col.add_child(char_summary_panel)
	var sum_scroll := ScrollContainer.new()
	sum_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	sum_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	char_summary_panel.add_child(sum_scroll)
	char_summary_lbl = _theme.make_label(12)
	char_summary_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sum_scroll.add_child(char_summary_lbl)
	_theme.configure_touch_scroll(sum_scroll)

	# Right column: tabbed Origin & Destiny / 11-Layer Portrait Studio
	var right_col := VBoxContainer.new()
	right_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_col.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_col.add_theme_constant_override("separation", 6)
	cols.add_child(right_col)

	var tab_bar := HFlowContainer.new()
	tab_bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tab_bar.add_theme_constant_override("h_separation", 6)
	tab_bar.add_theme_constant_override("v_separation", 4)
	right_col.add_child(tab_bar)
	char_tab_origin_btn = _theme.make_button("Origin, Species & Destiny", 13, true)
	char_tab_origin_btn.pressed.connect(func() -> void: _set_char_tab(0))
	tab_bar.add_child(char_tab_origin_btn)
	char_all_buttons.append(char_tab_origin_btn)
	char_tab_portrait_btn = _theme.make_button("Portrait Studio (18 Layers & L/R Eyes)", 13, false)
	char_tab_portrait_btn.pressed.connect(func() -> void: _set_char_tab(1))
	tab_bar.add_child(char_tab_portrait_btn)
	char_all_buttons.append(char_tab_portrait_btn)
	char_tab_weaver_btn = _theme.make_button("World History Weaver (Legends)", 13, false)
	char_tab_weaver_btn.pressed.connect(func() -> void: _set_char_tab(2))
	tab_bar.add_child(char_tab_weaver_btn)
	char_all_buttons.append(char_tab_weaver_btn)
	char_tab_family_btn = _theme.make_button("Family & Clan", 13, false)
	char_tab_family_btn.pressed.connect(func() -> void: _set_char_tab(3))
	tab_bar.add_child(char_tab_family_btn)
	char_all_buttons.append(char_tab_family_btn)

	var right_scroll := ScrollContainer.new()
	char_right_scroll = right_scroll
	right_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	right_col.add_child(right_scroll)
	_theme.configure_touch_scroll(right_scroll)
	_theme.configure_touch_scroll(char_left_scroll)

	var right_stack := VBoxContainer.new()
	right_stack.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_scroll.add_child(right_stack)

	char_origin_vbox = VBoxContainer.new()
	char_origin_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_origin_vbox.add_theme_constant_override("separation", 5)
	right_stack.add_child(char_origin_vbox)

	char_portrait_vbox = VBoxContainer.new()
	char_portrait_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_portrait_vbox.add_theme_constant_override("separation", 4)
	char_portrait_vbox.visible = false
	right_stack.add_child(char_portrait_vbox)

	char_weaver_vbox = VBoxContainer.new()
	char_weaver_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_weaver_vbox.add_theme_constant_override("separation", 6)
	char_weaver_vbox.visible = false
	right_stack.add_child(char_weaver_vbox)
	_build_weaver_tab()

	char_family_vbox = VBoxContainer.new()
	char_family_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_family_vbox.add_theme_constant_override("separation", 6)
	char_family_vbox.visible = false
	right_stack.add_child(char_family_vbox)
	_build_family_tab()

	var form := char_origin_vbox

	var scen_row := _make_form_row(form, "Scenario:")
	char_scenario_opt = OptionButton.new()
	char_scenario_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_scenario_opt.item_selected.connect(func(_i: int) -> void: _on_scenario_selected())
	scen_row.add_child(char_scenario_opt)

	var sp_row := _make_form_row(form, "Species:")
	char_species_opt = OptionButton.new()
	char_species_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_species_opt.item_selected.connect(func(_i: int) -> void: update_char_preview())
	sp_row.add_child(char_species_opt)

	var opt_row := _make_form_row(form, "Play Rules:")
	char_sandbox_chk = CheckBox.new()
	char_sandbox_chk.text = "Unbound Sandbox (bypass budget/species lock)"
	char_sandbox_chk.toggled.connect(func(_on: bool) -> void:
		_sync_species_lock()
		update_char_preview()
	)
	opt_row.add_child(char_sandbox_chk)
	char_all_checks.append(char_sandbox_chk)
	char_tutorial_chk = CheckBox.new()
	char_tutorial_chk.text = "Guided Village Tutorial"
	char_tutorial_chk.button_pressed = true
	char_tutorial_chk.toggled.connect(func(_on: bool) -> void: update_char_preview())
	opt_row.add_child(char_tutorial_chk)
	char_all_checks.append(char_tutorial_chk)

	var name_row := _make_form_row(form, "Name:")
	char_name_edit = LineEdit.new()
	char_name_edit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_name_edit.placeholder_text = "Leave blank for generated Jianghu name"
	char_name_edit.text_changed.connect(func(_t: String) -> void: _update_char_summary())
	name_row.add_child(char_name_edit)
	char_roll_name_btn = _theme.make_button("Roll", 13, false)
	char_roll_name_btn.pressed.connect(func() -> void:
		if sim != null:
			char_name_edit.text = sim.roll_random_name(randi())
			_update_char_summary()
	)
	name_row.add_child(char_roll_name_btn)
	char_all_buttons.append(char_roll_name_btn)

	var sex_row := _make_form_row(form, "Sex & Age:")
	char_sex_opt = OptionButton.new()
	char_sex_opt.custom_minimum_size = Vector2(140, 0)
	char_sex_opt.add_item("Male", 0)
	char_sex_opt.add_item("Female", 1)
	char_sex_opt.item_selected.connect(func(_i: int) -> void: update_char_preview())
	sex_row.add_child(char_sex_opt)
	char_age_dec_btn = _theme.make_button(" - ", 13, false)
	char_age_dec_btn.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	char_age_dec_btn.pressed.connect(func() -> void:
		char_age = maxi(16, char_age - 1)
		update_char_preview()
	)
	sex_row.add_child(char_age_dec_btn)
	char_all_buttons.append(char_age_dec_btn)
	char_age_lbl = _theme.make_label(14)
	char_age_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	char_age_lbl.custom_minimum_size = Vector2(72, 0)
	char_age_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	char_age_lbl.text = "Age 19"
	sex_row.add_child(char_age_lbl)
	char_all_labels.append(char_age_lbl)
	char_age_inc_btn = _theme.make_button(" + ", 13, false)
	char_age_inc_btn.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	char_age_inc_btn.pressed.connect(func() -> void:
		char_age = mini(45, char_age + 1)
		update_char_preview()
	)
	sex_row.add_child(char_age_inc_btn)
	char_all_buttons.append(char_age_inc_btn)

	var bg_row := _make_form_row(form, "Origin:")
	char_bg_opt = OptionButton.new()
	char_bg_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_bg_opt.item_selected.connect(func(_i: int) -> void: update_char_preview())
	bg_row.add_child(char_bg_opt)

	var root_row := _make_form_row(form, "Spirit Root:")
	char_root_opt = OptionButton.new()
	char_root_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_root_opt.item_selected.connect(func(_i: int) -> void: update_char_preview())
	root_row.add_child(char_root_opt)

	var t1_row := _make_form_row(form, "Trait 1:")
	char_trait1_opt = OptionButton.new()
	char_trait1_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_trait1_opt.item_selected.connect(func(_i: int) -> void:
		_refresh_trait2_choices()
		update_char_preview()
	)
	t1_row.add_child(char_trait1_opt)

	var t2_row := _make_form_row(form, "Trait 2:")
	char_trait2_opt = OptionButton.new()
	char_trait2_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_trait2_opt.item_selected.connect(func(_i: int) -> void: update_char_preview())
	t2_row.add_child(char_trait2_opt)

	var phys_row := _make_form_row(form, "Physique:")
	char_phys_opt = OptionButton.new()
	char_phys_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_phys_opt.item_selected.connect(func(_i: int) -> void: update_char_preview())
	phys_row.add_child(char_phys_opt)

	var mode_row := _make_form_row(form, "Mode & Fate:")
	char_mode_opt = OptionButton.new()
	char_mode_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_mode_opt.add_item("Wandering Cultivator", 0)
	char_mode_opt.add_item("Found a Sect (Colony)", 1)
	char_mode_opt.item_selected.connect(func(_i: int) -> void: update_char_preview())
	mode_row.add_child(char_mode_opt)

	char_death_opt = OptionButton.new()
	char_death_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_death_opt.add_item("Lineage Save (Checkpoint)", 0)
	char_death_opt.add_item("Permadeath (Ironman)", 1)
	char_death_opt.item_selected.connect(func(_i: int) -> void: update_char_preview())
	mode_row.add_child(char_death_opt)

	var world_row := _make_form_row(form, "Continent Size:")
	char_continent_opt = OptionButton.new()
	char_continent_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_continent_opt.item_selected.connect(func(_i: int) -> void: update_char_preview())
	world_row.add_child(char_continent_opt)

	var seed_row := _make_form_row(form, "World Seed:")
	char_seed_edit = LineEdit.new()
	char_seed_edit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_seed_edit.text_changed.connect(func(_t: String) -> void: update_char_preview())
	seed_row.add_child(char_seed_edit)
	char_roll_seed_btn = _theme.make_button("New Seed", 13, false)
	char_roll_seed_btn.pressed.connect(func() -> void:
		char_world_seed = randi_range(1, 999999)
		char_seed_edit.text = str(char_world_seed)
		update_char_preview()
	)
	seed_row.add_child(char_roll_seed_btn)
	char_all_buttons.append(char_roll_seed_btn)

	var footer := HBoxContainer.new()
	footer.alignment = BoxContainer.ALIGNMENT_END
	footer.add_theme_constant_override("separation", 12)
	root_vbox.add_child(footer)
	char_back_btn = _theme.make_button("Back to Title (Esc)", 15, false)
	char_back_btn.pressed.connect(func() -> void: _callbacks.show_title.call())
	footer.add_child(char_back_btn)
	char_all_buttons.append(char_back_btn)

	char_start_btn = _theme.make_button("Begin Cultivation", 16, true)
	char_start_btn.pressed.connect(_on_begin_cultivation)
	footer.add_child(char_start_btn)
	char_all_buttons.append(char_start_btn)


func _set_char_tab(tab_idx: int) -> void:
	char_origin_vbox.visible = (tab_idx == 0)
	char_portrait_vbox.visible = (tab_idx == 1)
	char_weaver_vbox.visible = (tab_idx == 2)
	char_family_vbox.visible = (tab_idx == 3)
	char_tab_origin_btn.disabled = (tab_idx == 0)
	char_tab_portrait_btn.disabled = (tab_idx == 1)
	char_tab_weaver_btn.disabled = (tab_idx == 2)
	char_tab_family_btn.disabled = (tab_idx == 3)
	if tab_idx == 2:
		_ensure_weaver_initialized(false)
		if weaver_current_year == 0:
			_step_weaver(weaver_target_years)


func _build_weaver_tab() -> void:
	var ctrl_row := HBoxContainer.new()
	ctrl_row.add_theme_constant_override("separation", 6)
	char_weaver_vbox.add_child(ctrl_row)

	weaver_span_opt = OptionButton.new()
	weaver_span_opt.add_item("150 Yrs (Recent)", 150)
	weaver_span_opt.add_item("400 Yrs (Standard)", 400)
	weaver_span_opt.add_item("1,000 Yrs (Mythic)", 1000)
	weaver_span_opt.selected = 1
	weaver_span_opt.item_selected.connect(func(i: int) -> void:
		weaver_target_years = weaver_span_opt.get_item_id(i)
		weaver_playing = false
		_ensure_weaver_initialized(true)
	)
	ctrl_row.add_child(weaver_span_opt)

	weaver_play_btn = _theme.make_button("Play", 12, true)
	weaver_play_btn.pressed.connect(func() -> void:
		if weaver_target_years > 0 and weaver_current_year >= weaver_target_years:
			_ensure_weaver_initialized(true)
			weaver_playing = true
		else:
			_ensure_weaver_initialized(false)
			weaver_playing = not weaver_playing
		weaver_play_btn.text = "Pause" if weaver_playing else "Play"
	)
	ctrl_row.add_child(weaver_play_btn)
	char_all_buttons.append(weaver_play_btn)

	for pair in [["+10 Yrs", 10], ["+50 Yrs", 50], ["Fast-Fwd", 1000]]:
		var step_yrs: int = pair[1]
		var b: Button = _theme.make_button(str(pair[0]), 12, false)
		b.pressed.connect(func() -> void:
			_ensure_weaver_initialized(false)
			weaver_playing = false
			weaver_play_btn.text = "Play"
			_step_weaver(step_yrs)
		)
		ctrl_row.add_child(b)
		char_all_buttons.append(b)

	var reset_hist_btn: Button = _theme.make_button("Reset History", 12, false)
	reset_hist_btn.tooltip_text = "Rewind the World History timeline back to Year 0 without changing your world seed or portrait"
	reset_hist_btn.pressed.connect(func() -> void:
		weaver_playing = false
		if weaver_play_btn != null:
			weaver_play_btn.text = "Play"
		_ensure_weaver_initialized(true)
	)
	ctrl_row.add_child(reset_hist_btn)
	char_all_buttons.append(reset_hist_btn)

	var reroll_btn: Button = _theme.make_button("Reroll World", 12, false)
	reroll_btn.pressed.connect(func() -> void:
		char_world_seed = randi_range(1, 999999)
		char_seed_edit.text = str(char_world_seed)
		weaver_playing = false
		if weaver_play_btn != null:
			weaver_play_btn.text = "Play"
		_ensure_weaver_initialized(true)
		_step_weaver(weaver_target_years)
		update_char_preview()
	)
	ctrl_row.add_child(reroll_btn)
	char_all_buttons.append(reroll_btn)

	var embark_btn: Button = _theme.make_button("Embark Here", 12, true)
	embark_btn.pressed.connect(_on_begin_cultivation)
	ctrl_row.add_child(embark_btn)
	char_all_buttons.append(embark_btn)

	weaver_status_lbl = _theme.make_label(14)
	char_weaver_vbox.add_child(weaver_status_lbl)
	char_all_labels.append(weaver_status_lbl)
	weaver_counts_lbl = _theme.make_label(12)
	char_weaver_vbox.add_child(weaver_counts_lbl)
	char_all_labels.append(weaver_counts_lbl)

	var map_frame: PanelContainer = _theme.make_panel(4, true)
	char_weaver_vbox.add_child(map_frame)
	weaver_map_tex = TextureRect.new()
	weaver_map_tex.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	weaver_map_tex.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	weaver_map_tex.custom_minimum_size = Vector2(440, 220)
	map_frame.add_child(weaver_map_tex)

	var cat_row := HBoxContainer.new()
	cat_row.add_theme_constant_override("separation", 6)
	char_weaver_vbox.add_child(cat_row)
	var cat_names := ["1. Eras & Events", "2. Figures & Clans", "3. Wars & Scars", "4. Fallen Sects", "5. Relics & Manuals", "6. World & Towns"]
	for i in cat_names.size():
		var cidx: int = i
		var cb: Button = _theme.make_button(cat_names[i], 11, i == 0)
		cb.pressed.connect(func() -> void:
			weaver_category = cidx
			_refresh_weaver_encyclopedia()
		)
		cat_row.add_child(cb)
		weaver_cat_btns.append(cb)
		char_all_buttons.append(cb)

	weaver_legend_lbl = _theme.make_label(12)
	char_weaver_vbox.add_child(weaver_legend_lbl)
	char_all_labels.append(weaver_legend_lbl)


func _ensure_weaver_initialized(force: bool) -> void:
	if sim == null:
		return
	var wseed := maxi(1, int(char_seed_edit.text)) if char_seed_edit.text.is_valid_int() else char_world_seed
	var sizes: Array = char_options_data.get("continent_sizes", [])
	var sz_id := str(sizes[char_continent_opt.selected].id) if char_continent_opt.selected >= 0 and char_continent_opt.selected < sizes.size() else "continental"
	var key := "%d:%s:%d" % [wseed, sz_id, weaver_target_years]
	if not force and weaver_initialized_key == key:
		return
	weaver_initialized_key = key
	var snap: Dictionary = sim.weaver_reset(wseed, sz_id, weaver_target_years)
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
		if weaver_play_btn != null:
			weaver_play_btn.text = "Play"
	weaver_status_lbl.text = "Year %d / %d — %s (%s)" % [
		weaver_current_year, weaver_target_years, str(snap.era_name), str(snap.era_theme)
	]
	weaver_counts_lbl.text = "Figures: %d   Wars & Scars (Violet): %d   Fallen Sects (Red Ruins): %d   Relics: %d" % [
		int(snap.figures_count), int(snap.conflicts_count), int(snap.fallen_count), int(snap.relics_count)
	]
	_theme.update_rgba_texture(weaver_map_tex, _weaver_map_cache, int(snap.width), int(snap.height), snap.rgba)
	_refresh_weaver_encyclopedia()


func _refresh_weaver_encyclopedia() -> void:
	if sim == null or weaver_legend_lbl == null:
		return
	for i in weaver_cat_btns.size():
		if is_instance_valid(weaver_cat_btns[i]):
			weaver_cat_btns[i].disabled = (i == weaver_category)
	var arr: PackedStringArray = sim.weaver_encyclopedia(weaver_category)
	weaver_legend_lbl.text = "\n".join(arr) if not arr.is_empty() else "(Press Play or +50 Yrs to weave history.)"


func _build_family_tab() -> void:
	var intro: Label = _theme.make_label(13)
	intro.text = "Design your Clan Surname and up to 6 starting relatives, companions, sect contacts, or ancestral tablets:"
	char_family_vbox.add_child(intro)
	char_all_labels.append(intro)

	var clan_row := _make_form_row(char_family_vbox, "Clan Name:")
	char_clan_edit = LineEdit.new()
	char_clan_edit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_clan_edit.placeholder_text = "Optional lineage/clan name (e.g. Shen of Willow Ford)"
	char_clan_edit.text_changed.connect(func(_t: String) -> void: _update_char_summary())
	clan_row.add_child(char_clan_edit)

	var add_row := HBoxContainer.new()
	add_row.add_theme_constant_override("separation", 6)
	char_family_vbox.add_child(add_row)
	for preset in [
		["+ Sworn Sibling", "sworn_sibling", "travel_companion", false],
		["+ Spouse", "spouse", "home_settlement", false],
		["+ Master", "master", "distant_sect", false],
		["+ Obsessive Admirer", "friend_obs", "home_settlement", true],
		["+ Ancestor Tablet", "parent", "ancestral_tablet", false],
	]:
		var rel_id: String = str(preset[1])
		var place_id: String = str(preset[2])
		var obs: bool = bool(preset[3])
		var b: Button = _theme.make_button(str(preset[0]), 11, false)
		b.pressed.connect(func() -> void: _add_family_preset(rel_id, place_id, obs))
		add_row.add_child(b)
		char_all_buttons.append(b)
	var clr_btn: Button = _theme.make_button("Clear All", 11, false)
	clr_btn.pressed.connect(func() -> void:
		char_family_entries.clear()
		_rebuild_family_rows()
		_update_char_summary()
	)
	add_row.add_child(clr_btn)
	char_all_buttons.append(clr_btn)

	char_family_rows_vbox = VBoxContainer.new()
	char_family_rows_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_family_rows_vbox.add_theme_constant_override("separation", 6)
	char_family_vbox.add_child(char_family_rows_vbox)
	_rebuild_family_rows()


func _add_family_preset(rel_id: String, place_id: String, obs: bool) -> void:
	if char_family_entries.size() >= 6:
		return
	var actual_rel := "sibling" if rel_id == "friend_obs" else rel_id
	var default_name := sim.roll_random_name(randi()) if sim != null else "Lin Wuyou"
	var def_age := 48 if rel_id == "master" or place_id == "ancestral_tablet" else 21
	char_family_entries.append({
		"name": default_name,
		"sex": "female" if (char_family_entries.size() % 2 == 0) else "male",
		"age": def_age,
		"relation": actual_rel,
		"spirit_root": "",
		"obsessive": obs,
		"placement": place_id,
	})
	_rebuild_family_rows()
	_update_char_summary()


func _rebuild_family_rows() -> void:
	if char_family_rows_vbox == null:
		return
	for c in char_family_rows_vbox.get_children():
		char_family_rows_vbox.remove_child(c)
		c.queue_free()
	char_all_labels = char_all_labels.filter(func(x) -> bool: return is_instance_valid(x) and not x.is_queued_for_deletion())
	char_all_buttons = char_all_buttons.filter(func(x) -> bool: return is_instance_valid(x) and not x.is_queued_for_deletion())
	char_all_checks = char_all_checks.filter(func(x) -> bool: return is_instance_valid(x) and not x.is_queued_for_deletion())

	if char_family_entries.is_empty():
		var empty_lbl: Label = _theme.make_label(12)
		empty_lbl.text = "(No custom kin added yet — use the preset buttons above to craft starting family, sect elders, companions, or ancestors.)"
		char_family_rows_vbox.add_child(empty_lbl)
		char_all_labels.append(empty_lbl)
		return

	var rel_pairs := [
		["Sworn Sibling", "sworn_sibling"],
		["Spouse", "spouse"],
		["Sibling", "sibling"],
		["Parent", "parent"],
		["Child", "child"],
		["Master", "master"],
		["Disciple", "disciple"],
		["Rival", "rival"],
	]
	var place_pairs := [
		["Companion", "travel_companion"],
		["Home Town", "home_settlement"],
		["Distant Sect", "distant_sect"],
		["Ancestor Tablet", "ancestral_tablet"],
	]
	var roots: Array = char_options_data.get("spirit_roots", [])

	for idx in char_family_entries.size():
		var ridx: int = idx
		var entry: Dictionary = char_family_entries[ridx]
		var box: PanelContainer = _theme.make_panel(6, false)
		char_family_rows_vbox.add_child(box)
		var v := VBoxContainer.new()
		v.add_theme_constant_override("separation", 4)
		box.add_child(v)

		var row1 := HBoxContainer.new()
		row1.add_theme_constant_override("separation", 6)
		v.add_child(row1)
		var name_ed := LineEdit.new()
		name_ed.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		name_ed.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		name_ed.custom_minimum_size = Vector2(180, 28)
		name_ed.text = str(entry.get("name", ""))
		name_ed.placeholder_text = "Relative Name"
		name_ed.text_changed.connect(func(t: String) -> void:
			char_family_entries[ridx]["name"] = t
			_update_char_summary()
		)
		row1.add_child(name_ed)

		var roll_b: Button = _theme.make_button("Roll", 11, false)
		roll_b.pressed.connect(func() -> void:
			if sim != null:
				var nm := sim.roll_random_name(randi())
				char_family_entries[ridx]["name"] = nm
				name_ed.text = nm
				_update_char_summary()
		)
		row1.add_child(roll_b)
		char_all_buttons.append(roll_b)

		var sex_b: Button = _theme.make_button("F" if str(entry.get("sex", "female")) == "female" else "M", 11, false)
		sex_b.pressed.connect(func() -> void:
			var cur := str(char_family_entries[ridx].get("sex", "female"))
			var nxt := "male" if cur == "female" else "female"
			char_family_entries[ridx]["sex"] = nxt
			sex_b.text = "F" if nxt == "female" else "M"
			_update_char_summary()
		)
		row1.add_child(sex_b)
		char_all_buttons.append(sex_b)

		var age_lbl: Label = _theme.make_label(12)
		age_lbl.custom_minimum_size = Vector2(58, 0)
		age_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		age_lbl.text = "Age %d" % int(entry.get("age", 20))
		row1.add_child(age_lbl)
		char_all_labels.append(age_lbl)

		var age_dec: Button = _theme.make_button("-", 11, false)
		age_dec.pressed.connect(func() -> void:
			var a := maxi(14, int(char_family_entries[ridx].get("age", 20)) - 2)
			char_family_entries[ridx]["age"] = a
			age_lbl.text = "Age %d" % a
		)
		row1.add_child(age_dec)
		char_all_buttons.append(age_dec)

		var age_inc: Button = _theme.make_button("+", 11, false)
		age_inc.pressed.connect(func() -> void:
			var a := mini(95, int(char_family_entries[ridx].get("age", 20)) + 2)
			char_family_entries[ridx]["age"] = a
			age_lbl.text = "Age %d" % a
		)
		row1.add_child(age_inc)
		char_all_buttons.append(age_inc)

		var rem_b: Button = _theme.make_button("X", 11, false)
		rem_b.pressed.connect(func() -> void:
			char_family_entries.remove_at(ridx)
			_rebuild_family_rows()
			_update_char_summary()
		)
		row1.add_child(rem_b)
		char_all_buttons.append(rem_b)

		var row2 := HBoxContainer.new()
		row2.add_theme_constant_override("separation", 6)
		v.add_child(row2)

		var rel_opt := OptionButton.new()
		for j in rel_pairs.size():
			rel_opt.add_item(str(rel_pairs[j][0]), j)
			rel_opt.set_item_metadata(j, str(rel_pairs[j][1]))
			if str(rel_pairs[j][1]) == str(entry.get("relation", "sworn_sibling")):
				rel_opt.selected = j
		rel_opt.item_selected.connect(func(sel: int) -> void:
			char_family_entries[ridx]["relation"] = str(rel_opt.get_item_metadata(sel))
			_update_char_summary()
		)
		row2.add_child(rel_opt)

		var pl_opt := OptionButton.new()
		for j in place_pairs.size():
			pl_opt.add_item(str(place_pairs[j][0]), j)
			pl_opt.set_item_metadata(j, str(place_pairs[j][1]))
			if str(place_pairs[j][1]) == str(entry.get("placement", "travel_companion")):
				pl_opt.selected = j
		pl_opt.item_selected.connect(func(sel: int) -> void:
			char_family_entries[ridx]["placement"] = str(pl_opt.get_item_metadata(sel))
			_update_char_summary()
		)
		row2.add_child(pl_opt)

		var sr_opt := OptionButton.new()
		sr_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		sr_opt.add_item("Root: Auto", 0)
		sr_opt.set_item_metadata(0, "")
		for j in roots.size():
			sr_opt.add_item(str(roots[j].name), j + 1)
			sr_opt.set_item_metadata(j + 1, str(roots[j].id))
			if str(roots[j].id) == str(entry.get("spirit_root", "")):
				sr_opt.selected = j + 1
		sr_opt.item_selected.connect(func(sel: int) -> void:
			char_family_entries[ridx]["spirit_root"] = str(sr_opt.get_item_metadata(sel))
		)
		row2.add_child(sr_opt)

		var obs_chk := CheckBox.new()
		obs_chk.text = "Obsessive"
		obs_chk.button_pressed = bool(entry.get("obsessive", false))
		obs_chk.toggled.connect(func(on: bool) -> void:
			char_family_entries[ridx]["obsessive"] = on
			_update_char_summary()
		)
		row2.add_child(obs_chk)
		char_all_checks.append(obs_chk)
	if char_right_scroll != null:
		_theme.configure_touch_scroll(char_right_scroll)


func open_family_demo() -> void:
	if char_clan_edit != null and char_clan_edit.text.strip_edges() == "":
		char_clan_edit.text = "Shen of Willow Ford"
	if char_family_entries.is_empty():
		char_family_entries = [
			{"name": "Shen Yue", "sex": "female", "age": 19, "relation": "sworn_sibling", "spirit_root": "dual_wood_water", "obsessive": true, "placement": "travel_companion"},
			{"name": "Lin Qinghe", "sex": "female", "age": 22, "relation": "spouse", "spirit_root": "ice_root", "obsessive": false, "placement": "home_settlement"},
			{"name": "Elder Mu Cang", "sex": "male", "age": 64, "relation": "master", "spirit_root": "heavenly_root", "obsessive": false, "placement": "distant_sect"},
			{"name": "Patriarch Shen Lie", "sex": "male", "age": 88, "relation": "parent", "spirit_root": "", "obsessive": false, "placement": "ancestral_tablet"},
		]
		_rebuild_family_rows()
	_set_char_tab(3)
	_update_char_summary()


func open_weaver_towns_preview(step_yrs: int = 400) -> void:
	_set_char_tab(2)
	_ensure_weaver_initialized(true)
	if step_yrs > 0:
		_step_weaver(step_yrs)
	weaver_category = 5
	_refresh_weaver_encyclopedia()


func _process(delta: float) -> void:
	if not char_panel.visible or not weaver_playing:
		return
	weaver_accum += delta
	if weaver_accum >= 0.12:
		weaver_accum = 0.0
		_step_weaver(10)


func open_weaver_preview(step_yrs: int = 300) -> void:
	_set_char_tab(2)
	_ensure_weaver_initialized(true)
	if step_yrs > 0:
		_step_weaver(step_yrs)


func _rebuild_portrait_studio() -> void:
	for c in char_portrait_vbox.get_children():
		char_portrait_vbox.remove_child(c)
		c.queue_free()
	char_all_labels = char_all_labels.filter(func(x) -> bool: return is_instance_valid(x) and not x.is_queued_for_deletion())
	char_all_buttons = char_all_buttons.filter(func(x) -> bool: return is_instance_valid(x) and not x.is_queued_for_deletion())
	char_portrait_part_idx.clear()
	char_portrait_slot_lbls.clear()
	char_color_lbls.clear()
	char_color_swatches.clear()

	var top := HBoxContainer.new()
	top.add_theme_constant_override("separation", 8)
	char_portrait_vbox.add_child(top)
	var intro: Label = _theme.make_label(13)
	intro.text = "Customize every pixel-art portrait layer & ramp (0 = Auto seed roll):"
	intro.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	top.add_child(intro)
	char_all_labels.append(intro)
	char_reset_portrait_btn = _theme.make_button("Reset Layers", 12, false)
	char_reset_portrait_btn.pressed.connect(_reset_portrait_layers)
	top.add_child(char_reset_portrait_btn)
	char_all_buttons.append(char_reset_portrait_btn)

	var slots: Array = char_options_data.get("portrait_slots", [])
	for idx in slots.size():
		char_portrait_part_idx.append(0)
		var slot_dict: Dictionary = slots[idx]
		var parts: Array = slot_dict.get("parts", [])
		var row := _make_form_row(char_portrait_vbox, "%s:" % str(slot_dict.get("slot", "Layer")))
		var prev_b: Button = _theme.make_button("<", 12, false)
		prev_b.pressed.connect(func() -> void: _step_portrait_slot(idx, -1))
		row.add_child(prev_b)
		char_all_buttons.append(prev_b)

		var val_lbl: Label = _theme.make_label(13)
		val_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		val_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		val_lbl.text = "(Auto)" if parts.is_empty() else str(parts[0].name)
		row.add_child(val_lbl)
		char_portrait_slot_lbls.append(val_lbl)
		char_all_labels.append(val_lbl)

		var next_b: Button = _theme.make_button(">", 12, false)
		next_b.pressed.connect(func() -> void: _step_portrait_slot(idx, 1))
		row.add_child(next_b)
		char_all_buttons.append(next_b)

	var counts: Dictionary = char_options_data.get("color_counts", {})
	for pair in [
		["skin", "Skin / Tone", "skin"],
		["hair", "Hair Color", "hair"],
		["eyes", "Left Iris (E)", "eyes"],
		["eyes_right", "Right Iris (e) Heterochromia", "eyes"],
		["cloth", "Clothing", "cloth"],
	]:
		var key: String = pair[0]
		var caption: String = pair[1]
		var count_key: String = pair[2]
		var total: int = int(counts.get(count_key, 0))
		var row := _make_form_row(char_portrait_vbox, "%s:" % caption)
		var prev_b: Button = _theme.make_button("<", 12, false)
		prev_b.pressed.connect(func() -> void: _step_color_ramp(key, -1, total, count_key))
		row.add_child(prev_b)
		char_all_buttons.append(prev_b)

		var sw := ColorRect.new()
		sw.custom_minimum_size = Vector2(20, 20)
		sw.color = Color(0.2, 0.2, 0.25, 0.35)
		row.add_child(sw)
		char_color_swatches[key] = sw

		var clbl: Label = _theme.make_label(13)
		clbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		clbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		clbl.text = "(Auto)"
		row.add_child(clbl)
		char_color_lbls[key] = clbl
		char_all_labels.append(clbl)

		var next_b: Button = _theme.make_button(">", 12, false)
		next_b.pressed.connect(func() -> void: _step_color_ramp(key, 1, total, count_key))
		row.add_child(next_b)
		char_all_buttons.append(next_b)
	if char_right_scroll != null:
		_theme.configure_touch_scroll(char_right_scroll)


func _reset_portrait_layers() -> void:
	for i in char_portrait_part_idx.size():
		char_portrait_part_idx[i] = 0
		if i < char_portrait_slot_lbls.size():
			char_portrait_slot_lbls[i].text = "(Auto)"
	for k in ["skin", "hair", "eyes", "eyes_right", "cloth"]:
		char_color_idx[k] = -1
		if char_color_lbls.has(k):
			char_color_lbls[k].text = "(Auto)"
		if char_color_swatches.has(k):
			(char_color_swatches[k] as ColorRect).color = Color(0.2, 0.2, 0.25, 0.35)
	update_char_preview()


func _step_portrait_slot(slot_i: int, delta: int) -> void:
	var slots: Array = char_options_data.get("portrait_slots", [])
	if slot_i < 0 or slot_i >= slots.size():
		return
	var parts: Array = slots[slot_i].get("parts", [])
	if parts.is_empty():
		return
	var cur := char_portrait_part_idx[slot_i]
	var nxt := posmod(cur + delta, parts.size())
	char_portrait_part_idx[slot_i] = nxt
	char_portrait_slot_lbls[slot_i].text = str(parts[nxt].name)
	update_char_preview()


func _step_color_ramp(key: String, delta: int, total: int, swatch_key := "") -> void:
	if total <= 0:
		return
	var cur: int = int(char_color_idx.get(key, -1))
	var choices := total + 1
	var nxt := posmod((cur + 1) + delta, choices) - 1
	char_color_idx[key] = nxt
	if char_color_lbls.has(key):
		char_color_lbls[key].text = "(Auto)" if nxt < 0 else "Swatch #%d / %d" % [nxt + 1, total]
	if char_color_swatches.has(key):
		var sw := char_color_swatches[key] as ColorRect
		var sk := swatch_key if swatch_key != "" else key
		var sw_dict: Dictionary = char_options_data.get("color_swatches", {})
		var arr: PackedColorArray = sw_dict.get(sk, PackedColorArray())
		if nxt >= 0 and nxt < arr.size():
			sw.color = arr[nxt]
		else:
			sw.color = Color(0.2, 0.2, 0.25, 0.35)
	update_char_preview()


func _make_form_row(parent: VBoxContainer, caption: String) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	parent.add_child(row)
	var lbl: Label = _theme.make_label(14)
	lbl.custom_minimum_size = Vector2(115, 0)
	lbl.text = caption
	row.add_child(lbl)
	char_all_labels.append(lbl)
	return row


func populate_options() -> void:
	if sim == null:
		return
	char_options_data = sim.character_options()

	char_scenario_opt.clear()
	for sc in char_options_data.get("scenarios", []):
		char_scenario_opt.add_item("[%s] %s (%d pts)" % [str(sc.difficulty), str(sc.name), int(sc.destiny_points)])

	char_species_opt.clear()
	for sp in char_options_data.get("species", []):
		char_species_opt.add_item(str(sp.name))

	char_bg_opt.clear()
	for bg in char_options_data.get("backgrounds", []):
		char_bg_opt.add_item(str(bg.name))

	char_root_opt.clear()
	char_root_opt.add_item("Random Destiny (Weighted)")
	for r in char_options_data.get("spirit_roots", []):
		char_root_opt.add_item("%s (%d%% speed)" % [str(r.name), int(r.progress_percent)])

	char_trait1_opt.clear()
	char_trait1_opt.add_item("Random Trait")
	for t in char_options_data.get("traits", []):
		char_trait1_opt.add_item(str(t.name))

	char_phys_opt.clear()
	char_phys_opt.add_item("Fate Roll (Default)")
	char_phys_opt.add_item("Mortal Flesh (None)")
	for p in char_options_data.get("physiques", []):
		char_phys_opt.add_item("%s (%s)" % [str(p.name), str(p.kind).capitalize()])

	char_continent_opt.clear()
	for cs in char_options_data.get("continent_sizes", []):
		char_continent_opt.add_item(str(cs.label))
	if char_continent_opt.item_count > 1:
		char_continent_opt.selected = 1

	_refresh_trait2_choices()
	_rebuild_portrait_studio()
	_on_scenario_selected()


func _select_opt_by_id(opt: OptionButton, list: Array, target_id: String, offset: int = 0) -> void:
	if target_id == "":
		return
	for i in list.size():
		if str(list[i].id) == target_id and i + offset < opt.item_count:
			opt.selected = i + offset
			return


func _on_scenario_selected() -> void:
	if _char_syncing:
		return
	_char_syncing = true
	var scenarios: Array = char_options_data.get("scenarios", [])
	if char_scenario_opt.selected >= 0 and char_scenario_opt.selected < scenarios.size():
		var sc: Dictionary = scenarios[char_scenario_opt.selected]
		var sp_id := str(sc.get("species", "human"))
		_select_opt_by_id(char_species_opt, char_options_data.get("species", []), sp_id)
		char_tutorial_chk.button_pressed = bool(sc.get("tutorial", false))
	_char_syncing = false
	_sync_species_lock()
	update_char_preview()


func _sync_species_lock() -> void:
	var scenarios: Array = char_options_data.get("scenarios", [])
	var locked := false
	if not char_sandbox_chk.button_pressed and char_scenario_opt.selected >= 0 and char_scenario_opt.selected < scenarios.size():
		var locked_sp := str(scenarios[char_scenario_opt.selected].get("locked_species", ""))
		if locked_sp != "":
			_select_opt_by_id(char_species_opt, char_options_data.get("species", []), locked_sp)
			locked = true
	char_species_opt.disabled = locked


func _refresh_trait2_choices() -> void:
	var traits: Array = char_options_data.get("traits", [])
	var t1_idx := char_trait1_opt.selected - 1
	var t1_id := ""
	var t1_excl: PackedStringArray = PackedStringArray()
	if t1_idx >= 0 and t1_idx < traits.size():
		t1_id = str(traits[t1_idx].id)
		t1_excl = str(traits[t1_idx].excludes).split(",", false)

	var prev_text := char_trait2_opt.get_item_text(char_trait2_opt.selected) if char_trait2_opt.item_count > 0 else ""
	char_trait2_opt.clear()
	char_trait2_opt.add_item("Random Compatible Trait")
	char_trait2_opt.set_item_metadata(0, "")
	for t in traits:
		var tid := str(t.id)
		var excl := str(t.excludes).split(",", false)
		if tid == t1_id or t1_excl.has(tid) or (t1_id != "" and excl.has(t1_id)):
			continue
		var item_i := char_trait2_opt.item_count
		char_trait2_opt.add_item(str(t.name))
		char_trait2_opt.set_item_metadata(item_i, tid)
	for i in char_trait2_opt.item_count:
		if char_trait2_opt.get_item_text(i) == prev_text:
			char_trait2_opt.selected = i
			return
	char_trait2_opt.selected = 0


func show_title() -> Dictionary:
	char_panel.visible = false
	if tutorial_panel != null:
		tutorial_panel.visible = false
	title_backdrop.visible = true
	if sim == null:
		return {}
	var info: Dictionary = sim.title_info(mods_dir)
	var has_save := bool(info.get("has_quicksave", false))
	var save_cnt := int(info.get("save_count", 0))
	_latest_save_slot_id = str(info.get("latest_slot_id", "quicksave"))
	title_btn_continue.disabled = not has_save
	title_save_lbl.text = str(info.get("quicksave_summary", "")) if has_save else "(No saves found yet — start a New Journey or Import Save)"
	if title_btn_saves != null:
		title_btn_saves.text = "Load & Manage Saves (%d)" % save_cnt if save_cnt > 0 else "Load & Manage Saves (Import)"
	var m_cnt := int(info.get("mod_count", 0))
	var m_err := int(info.get("mod_errors", 0))
	title_btn_mods.text = "Mod Validation Report (%d mods, %d errors)" % [m_cnt, m_err]
	title_meta.text = "%s   |   %s   |   Mods: %d (%d error(s))" % [XIANLU_VERSION, str(info.get("biome_name", "Xianlu")), m_cnt, m_err]
	return info


func open_char_create(sect_mode: bool, default_permadeath: bool) -> void:
	title_backdrop.visible = false
	char_panel.visible = true
	weaver_playing = false
	_set_char_tab(0)
	var scenarios: Array = char_options_data.get("scenarios", [])
	if sect_mode:
		_select_opt_by_id(char_scenario_opt, scenarios, "sect_outer_disciple")
		_on_scenario_selected()
	elif scenarios.size() > 0:
		_select_opt_by_id(char_scenario_opt, scenarios, "lone_wanderer")
		_on_scenario_selected()
	char_mode_opt.selected = 1 if sect_mode else 0
	char_death_opt.selected = 1 if default_permadeath else 0
	if sect_mode and char_bg_opt.item_count >= 6:
		char_bg_opt.selected = 5
	char_seed_edit.text = str(char_world_seed)
	update_char_preview()


func hide_all() -> void:
	title_backdrop.visible = false
	char_panel.visible = false
	if tutorial_panel != null:
		tutorial_panel.visible = false


func set_startup_error(msg: String) -> void:
	title_meta.text = msg


func _randomize_character() -> void:
	char_world_seed = randi_range(1, 999999)
	char_portrait_seed = randi_range(1, 99999)
	char_seed_edit.text = str(char_world_seed)
	if sim != null:
		char_name_edit.text = sim.roll_random_name(char_world_seed ^ char_portrait_seed)
	char_sex_opt.selected = randi_range(0, 1)
	char_age = randi_range(17, 26)
	if char_bg_opt.item_count > 0:
		char_bg_opt.selected = randi_range(0, char_bg_opt.item_count - 1)
	if char_root_opt.item_count > 1:
		char_root_opt.selected = randi_range(1, char_root_opt.item_count - 1)
	if char_trait1_opt.item_count > 1:
		char_trait1_opt.selected = randi_range(1, char_trait1_opt.item_count - 1)
	_refresh_trait2_choices()
	if char_trait2_opt.item_count > 1:
		char_trait2_opt.selected = randi_range(1, char_trait2_opt.item_count - 1)
	if char_phys_opt.item_count > 2 and randi_range(0, 2) == 0:
		char_phys_opt.selected = randi_range(2, char_phys_opt.item_count - 1)
	else:
		char_phys_opt.selected = 1
	update_char_preview()


func _selected_physique_id() -> String:
	if char_phys_opt.selected == 0:
		return "random"
	if char_phys_opt.selected == 1:
		return "none"
	var list: Array = char_options_data.get("physiques", [])
	var i := char_phys_opt.selected - 2
	if i >= 0 and i < list.size():
		return str(list[i].id)
	return "random"


func _collect_char_spec() -> Dictionary:
	var wseed := maxi(1, int(char_seed_edit.text)) if char_seed_edit.text.is_valid_int() else char_world_seed
	var scenarios: Array = char_options_data.get("scenarios", [])
	var sc_id := str(scenarios[char_scenario_opt.selected].id) if char_scenario_opt.selected >= 0 and char_scenario_opt.selected < scenarios.size() else ""
	var species_list: Array = char_options_data.get("species", [])
	var sp_id := str(species_list[char_species_opt.selected].id) if char_species_opt.selected >= 0 and char_species_opt.selected < species_list.size() else "human"
	var bgs: Array = char_options_data.get("backgrounds", [])
	var bg_id := str(bgs[char_bg_opt.selected].id) if char_bg_opt.selected >= 0 and char_bg_opt.selected < bgs.size() else ""
	var roots: Array = char_options_data.get("spirit_roots", [])
	var root_id := str(roots[char_root_opt.selected - 1].id) if char_root_opt.selected > 0 and char_root_opt.selected - 1 < roots.size() else ""

	var selected_traits: PackedStringArray = PackedStringArray()
	var traits: Array = char_options_data.get("traits", [])
	if char_trait1_opt.selected > 0 and char_trait1_opt.selected - 1 < traits.size():
		selected_traits.append(str(traits[char_trait1_opt.selected - 1].id))
	if char_trait2_opt.selected > 0:
		var t2_meta := str(char_trait2_opt.get_item_metadata(char_trait2_opt.selected))
		if t2_meta != "":
			selected_traits.append(t2_meta)

	var slots: Array = char_options_data.get("portrait_slots", [])
	var part_ids: PackedStringArray = PackedStringArray()
	for i in slots.size():
		var parts: Array = slots[i].get("parts", [])
		var sel := char_portrait_part_idx[i] if i < char_portrait_part_idx.size() else 0
		if sel >= 0 and sel < parts.size():
			part_ids.append(str(parts[sel].id))
		else:
			part_ids.append("")

	var sizes: Array = char_options_data.get("continent_sizes", [])
	var sz_id := str(sizes[char_continent_opt.selected].id) if char_continent_opt.selected >= 0 and char_continent_opt.selected < sizes.size() else "continental"

	return {
		"seed": wseed,
		"continent_size": sz_id,
		"history_years": weaver_current_year if char_weaver_vbox != null and char_weaver_vbox.visible else weaver_target_years,
		"scenario": sc_id,
		"species": sp_id,
		"unbound_sandbox": char_sandbox_chk.button_pressed,
		"tutorial": char_tutorial_chk.button_pressed,
		"name": char_name_edit.text.strip_edges(),
		"sex": "female" if char_sex_opt.selected == 1 else "male",
		"age": char_age,
		"background": bg_id,
		"spirit_root": root_id,
		"traits": ",".join(selected_traits),
		"physique": _selected_physique_id(),
		"portrait_seed": char_portrait_seed,
		"portrait_parts": ",".join(part_ids),
		"portrait_skin": int(char_color_idx.get("skin", -1)),
		"portrait_hair": int(char_color_idx.get("hair", -1)),
		"portrait_eyes": int(char_color_idx.get("eyes", -1)),
		"portrait_eyes_right": int(char_color_idx.get("eyes_right", -1)),
		"portrait_cloth": int(char_color_idx.get("cloth", -1)),
		"sect_mode": char_mode_opt.selected == 1,
		"permadeath": char_death_opt.selected == 1,
		"clan_name": char_clan_edit.text.strip_edges() if char_clan_edit != null else "",
		"custom_family": char_family_entries.duplicate(true),
	}


func update_char_preview() -> void:
	if _char_syncing:
		return
	char_age_lbl.text = "Age %d" % char_age
	if sim != null:
		var spec := _collect_char_spec()
		_last_eval = sim.evaluate_character_spec(spec)
		var psize := int(_last_eval.get("size", 0))
		var rgba: PackedByteArray = _last_eval.get("rgba", PackedByteArray())
		_theme.update_rgba_texture(char_portrait_tex, _char_portrait_cache, psize, psize, rgba)
		var act := sim.preview_character_actor(spec)
		if act.has("width"):
			_theme.update_rgba_texture(char_actor_tex, _char_actor_cache, int(act.width), int(act.height), act.rgba)
		var spent := int(_last_eval.get("spent", 0))
		var budget := int(_last_eval.get("budget", 12))
		var over := bool(_last_eval.get("over_budget", false))
		if char_sandbox_chk.button_pressed:
			char_destiny_lbl.text = "Destiny Points: %d (Unbound Sandbox)" % spent
		elif over:
			char_destiny_lbl.text = "Destiny Points: %d / %d  [OVER BUDGET]" % [spent, budget]
		else:
			char_destiny_lbl.text = "Destiny Points: %d / %d" % [spent, budget]
		char_destiny_lbl.add_theme_color_override("font_color", _col_danger if over else _col_hi)
		char_start_btn.disabled = over
	_update_char_summary()


func _update_char_summary() -> void:
	var lines := PackedStringArray()
	var cname := char_name_edit.text.strip_edges()
	lines.append("Name: %s" % (cname if cname != "" else "(Random Jianghu Name)"))
	lines.append("Sex: %s, %d years" % ["Female" if char_sex_opt.selected == 1 else "Male", char_age])
	var pline := str(_last_eval.get("persona_line", ""))
	if pline != "":
		lines.append("Persona: %s" % pline)

	var scenarios: Array = char_options_data.get("scenarios", [])
	if char_scenario_opt.selected >= 0 and char_scenario_opt.selected < scenarios.size():
		var sc: Dictionary = scenarios[char_scenario_opt.selected]
		lines.append("Scenario: [%s] %s" % [str(sc.difficulty), str(sc.name)])
		lines.append("  %s" % str(sc.description))

	var species_list: Array = char_options_data.get("species", [])
	if char_species_opt.selected >= 0 and char_species_opt.selected < species_list.size():
		var sp: Dictionary = species_list[char_species_opt.selected]
		lines.append("Species: %s" % str(sp.name))
		lines.append("  %s" % str(sp.description))

	var bd := str(_last_eval.get("breakdown", ""))
	if bd != "":
		lines.append("Destiny Cost: %s" % bd)

	var bgs: Array = char_options_data.get("backgrounds", [])
	if char_bg_opt.selected >= 0 and char_bg_opt.selected < bgs.size():
		var bg: Dictionary = bgs[char_bg_opt.selected]
		lines.append("Origin: %s — %s" % [str(bg.name), str(bg.description)])

	var roots: Array = char_options_data.get("spirit_roots", [])
	if char_root_opt.selected <= 0 or char_root_opt.selected - 1 >= roots.size():
		lines.append("Spirit Root: Random weighted destiny")
	else:
		var r: Dictionary = roots[char_root_opt.selected - 1]
		lines.append("Spirit Root: %s (%d%% speed)" % [str(r.name), int(r.progress_percent)])

	var t_names: PackedStringArray = []
	var traits: Array = char_options_data.get("traits", [])
	if char_trait1_opt.selected > 0 and char_trait1_opt.selected - 1 < traits.size():
		t_names.append(str(traits[char_trait1_opt.selected - 1].name))
	if char_trait2_opt.selected > 0:
		t_names.append(char_trait2_opt.get_item_text(char_trait2_opt.selected))
	lines.append("Traits: %s" % (", ".join(t_names) if not t_names.is_empty() else "Rolled at birth"))

	var phys_list: Array = char_options_data.get("physiques", [])
	if char_phys_opt.selected == 0:
		lines.append("Physique: Fate roll (random)")
	elif char_phys_opt.selected == 1:
		lines.append("Physique: Ordinary mortal flesh")
	elif char_phys_opt.selected - 2 >= 0 and char_phys_opt.selected - 2 < phys_list.size():
		var p: Dictionary = phys_list[char_phys_opt.selected - 2]
		lines.append("Physique: %s — %s" % [str(p.name), str(p.description)])

	var sizes: Array = char_options_data.get("continent_sizes", [])
	if char_continent_opt.selected >= 0 and char_continent_opt.selected < sizes.size():
		lines.append("World Scale: %s" % str(sizes[char_continent_opt.selected].label))

	var clan_str := char_clan_edit.text.strip_edges() if char_clan_edit != null else ""
	if clan_str != "" or not char_family_entries.is_empty():
		lines.append("Clan: %s | Custom Ties: %d" % [clan_str if clan_str != "" else "(Unnamed)", char_family_entries.size()])

	char_summary_lbl.text = "\n".join(lines)


func _on_title_continue() -> void:
	if sim == null:
		return
	var perm: bool = _callbacks.default_permadeath.call()
	if _latest_save_slot_id != "" and sim.has_method("load_save_slot"):
		var res: Dictionary = sim.load_save_slot(mods_dir, _latest_save_slot_id, perm)
		if bool(res.get("ok", false)):
			_callbacks.enter_playing.call()
			return
		title_meta.text = "Load error: %s" % str(res.get("message", "Unknown error"))
		return
	var err := sim.start_custom_game(mods_dir, {
		"seed": char_world_seed,
		"load_quicksave": true,
		"permadeath": perm,
	})
	if err != "":
		title_meta.text = "Load error: %s" % err
		return
	_callbacks.enter_playing.call()


func _on_begin_cultivation() -> void:
	if sim == null:
		return
	var spec := _collect_char_spec()
	var err := sim.start_custom_game(mods_dir, spec)
	if err != "":
		char_summary_lbl.text = "Could not start world:\n%s" % err
		return
	_callbacks.enter_playing.call()


func apply_layout(vp: Vector2) -> void:
	var compact := vp.y < 520.0 or vp.x < 920.0
	if title_panel != null:
		title_panel.custom_minimum_size = Vector2(minf(560.0, maxf(280.0, vp.x - 28.0)), 0)
	if char_panel != null:
		char_panel.offset_left = 0.0
		char_panel.offset_right = 0.0
		char_panel.offset_top = 0.0
		char_panel.offset_bottom = 0.0
		if compact:
			char_panel.anchor_left = 0.02
			char_panel.anchor_right = 0.98
			char_panel.anchor_top = 0.02
			char_panel.anchor_bottom = 0.98
		else:
			char_panel.anchor_left = 0.03
			char_panel.anchor_right = 0.97
			char_panel.anchor_top = 0.03
			char_panel.anchor_bottom = 0.97
	if char_left_scroll != null:
		char_left_scroll.custom_minimum_size.x = minf(240.0, vp.x * 0.34) if compact else 340.0
	if char_portrait_frame != null:
		char_portrait_frame.custom_minimum_size = Vector2(124, 124) if compact else Vector2(204, 204)
		char_portrait_tex.custom_minimum_size = Vector2(114, 114) if compact else Vector2(192, 192)
		char_actor_frame.custom_minimum_size = Vector2(72, 72) if compact else Vector2(110, 110)
		char_actor_tex.custom_minimum_size = Vector2(64, 64) if compact else Vector2(96, 96)
	if tutorial_panel != null:
		tutorial_panel.offset_left = 0.0
		tutorial_panel.offset_right = 0.0
		tutorial_panel.offset_top = 0.0
		tutorial_panel.offset_bottom = 0.0
		tutorial_panel.anchor_left = 0.02 if compact else 0.05
		tutorial_panel.anchor_right = 0.98 if compact else 0.95
		tutorial_panel.anchor_top = 0.03 if compact else 0.06
		tutorial_panel.anchor_bottom = 0.97 if compact else 0.94
	if tut_left_scroll != null:
		tut_left_scroll.custom_minimum_size.x = clampf(vp.x * 0.32, 180.0, 340.0)
	if tut_back_btn != null and tut_comp_btn != null:
		tut_back_btn.text = "Back" if vp.x < 720.0 else _theme.strip_keybind("Back to Title (Esc)")
		tut_comp_btn.text = "Compendium" if vp.x < 720.0 else _theme.strip_keybind("Search Dao Compendium (?)")


func retheme(bg_col: Color, panel_col: Color, hi_col: Color, text_col: Color, dim_col: Color) -> void:
	_col_text = text_col
	_col_hi = hi_col
	title_backdrop.color = bg_col
	_theme.set_panel_bg(title_panel, panel_col, hi_col)
	title_heading.add_theme_color_override("font_color", hi_col)
	title_sub.add_theme_color_override("font_color", text_col)
	title_meta.add_theme_color_override("font_color", dim_col)
	title_save_lbl.add_theme_color_override("font_color", dim_col)
	if title_btn_controls != null:
		var ctrl_cap: String = _theme.strip_keybind("Dao Compendium & Controls (?)")
		title_btn_controls.text = ctrl_cap
	if char_back_btn != null:
		var cback_cap: String = _theme.strip_keybind("Back to Title (Esc)")
		char_back_btn.text = cback_cap
	if tut_back_btn != null:
		var tback_cap: String = _theme.strip_keybind("Back to Title (Esc)")
		tut_back_btn.text = tback_cap
	if tut_comp_btn != null:
		var tcomp_cap: String = _theme.strip_keybind("Search Dao Compendium (?)")
		tut_comp_btn.text = tcomp_cap
	for pair in [
		[title_btn_continue, true],
		[title_btn_saves, false],
		[title_btn_new, true],
		[title_btn_sect, false],
		[title_btn_tutorials, true],
		[title_btn_controls, true],
		[title_btn_settings, false],
		[title_btn_mods, false],
		[title_btn_changelog, false],
		[title_btn_discord, false],
		[title_btn_quit, false],
	]:
		if pair[0] != null:
			_theme.restyle_button(pair[0], bg_col, panel_col, hi_col, text_col, dim_col, pair[1])

	if tutorial_panel != null:
		_theme.set_panel_bg(tutorial_panel, bg_col, hi_col)
		if tut_detail_panel != null:
			_theme.set_panel_bg(tut_detail_panel, panel_col, dim_col)
		tut_heading_lbl.add_theme_color_override("font_color", hi_col)
		tut_chap_title_lbl.add_theme_color_override("font_color", hi_col)
		tut_chap_diff_lbl.add_theme_color_override("font_color", dim_col)
		tut_chap_sum_lbl.add_theme_color_override("font_color", text_col)
		tut_chap_example_lbl.add_theme_color_override("font_color", hi_col)
		tut_safe_chk.add_theme_color_override("font_color", text_col)
		for l_node in tut_steps_box.get_children():
			if l_node is Label:
				(l_node as Label).add_theme_color_override("font_color", text_col)
		for i in tut_chap_btns.size():
			_theme.restyle_button(tut_chap_btns[i], bg_col, panel_col, hi_col, text_col, dim_col, (i + 1) == selected_tutorial_chapter, 13)
		_theme.restyle_button(tut_back_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 14)
		_theme.restyle_button(tut_comp_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 14)
		_theme.restyle_button(tut_start_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 15)
	_theme.configure_touch_scroll(tut_left_scroll)
	_theme.configure_touch_scroll(tut_steps_scroll)

	_theme.set_panel_bg(char_panel, bg_col, hi_col)
	_theme.set_panel_bg(char_portrait_frame, panel_col, hi_col)
	_theme.set_panel_bg(char_actor_frame, panel_col, dim_col)
	_theme.set_panel_bg(char_summary_panel, panel_col, dim_col)
	char_title_lbl.add_theme_color_override("font_color", hi_col)
	char_summary_lbl.add_theme_color_override("font_color", text_col)
	if char_destiny_lbl != null:
		var over := bool(_last_eval.get("over_budget", false))
		char_destiny_lbl.add_theme_color_override("font_color", _col_danger if over else hi_col)
	char_all_labels = char_all_labels.filter(func(x) -> bool: return is_instance_valid(x))
	char_all_buttons = char_all_buttons.filter(func(x) -> bool: return is_instance_valid(x))
	for l in char_all_labels:
		l.add_theme_color_override("font_color", text_col)
	for ck in char_all_checks:
		if is_instance_valid(ck):
			ck.add_theme_color_override("font_color", text_col)
	for b in char_all_buttons:
		_theme.restyle_button(b, bg_col, panel_col, hi_col, text_col, dim_col, b == char_start_btn)


func _build_tutorial_screen() -> void:
	tutorial_panel = _theme.make_panel(16, true)
	tutorial_panel.visible = false
	tutorial_panel.clip_contents = true
	tutorial_panel.anchor_left = 0.05
	tutorial_panel.anchor_right = 0.95
	tutorial_panel.anchor_top = 0.06
	tutorial_panel.anchor_bottom = 0.94
	add_child(tutorial_panel)

	var outer := VBoxContainer.new()
	outer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	outer.size_flags_vertical = Control.SIZE_EXPAND_FILL
	outer.add_theme_constant_override("separation", 10)
	tutorial_panel.add_child(outer)

	tut_heading_lbl = _theme.make_label(22)
	tut_heading_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tut_heading_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	tut_heading_lbl.text = "Xianlu Tutorial Academy — 6 Hands-On Chapters (Playable in Any Order)"
	outer.add_child(tut_heading_lbl)

	var cols := HBoxContainer.new()
	cols.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cols.size_flags_vertical = Control.SIZE_EXPAND_FILL
	cols.add_theme_constant_override("separation", 16)
	outer.add_child(cols)

	tut_left_scroll = ScrollContainer.new()
	tut_left_scroll.custom_minimum_size = Vector2(360, 0)
	tut_left_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	tut_left_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	cols.add_child(tut_left_scroll)
	_theme.configure_touch_scroll(tut_left_scroll)

	var left_col := VBoxContainer.new()
	left_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_col.add_theme_constant_override("separation", 8)
	tut_left_scroll.add_child(left_col)
	for i in 6:
		var ch := i + 1
		var btn: Button = _theme.make_button("Chapter %d" % ch, 13, i == 0)
		btn.alignment = HORIZONTAL_ALIGNMENT_LEFT
		btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		btn.custom_minimum_size = Vector2(0, 40)
		btn.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		btn.pressed.connect(func() -> void:
			selected_tutorial_chapter = ch
			_refresh_tutorial_academy()
		)
		left_col.add_child(btn)
		tut_chap_btns.append(btn)

	tut_detail_panel = _theme.make_panel(14)
	tut_detail_panel.clip_contents = true
	tut_detail_panel.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tut_detail_panel.size_flags_vertical = Control.SIZE_EXPAND_FILL
	cols.add_child(tut_detail_panel)

	var right_col := VBoxContainer.new()
	right_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_col.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_col.add_theme_constant_override("separation", 8)
	tut_detail_panel.add_child(right_col)

	tut_chap_title_lbl = _theme.make_label(20)
	tut_chap_title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tut_chap_title_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	right_col.add_child(tut_chap_title_lbl)
	tut_chap_diff_lbl = _theme.make_label(13)
	tut_chap_diff_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tut_chap_diff_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	right_col.add_child(tut_chap_diff_lbl)
	tut_chap_sum_lbl = _theme.make_label(14)
	tut_chap_sum_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tut_chap_sum_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	right_col.add_child(tut_chap_sum_lbl)
	tut_chap_example_lbl = _theme.make_label(13)
	tut_chap_example_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tut_chap_example_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	right_col.add_child(tut_chap_example_lbl)

	var steps_scroll := ScrollContainer.new()
	tut_steps_scroll = steps_scroll
	steps_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	steps_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	steps_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	right_col.add_child(steps_scroll)
	tut_steps_box = VBoxContainer.new()
	tut_steps_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tut_steps_box.add_theme_constant_override("separation", 5)
	steps_scroll.add_child(tut_steps_box)
	_theme.configure_touch_scroll(steps_scroll)

	tut_safe_chk = CheckBox.new()
	tut_safe_chk.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	tut_safe_chk.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tut_safe_chk.text = "Safe Practice Protection (Auto-rescue & heal on lethal hazards, drowning, or cauldron blasts)"
	tut_safe_chk.button_pressed = true
	tut_safe_chk.toggled.connect(func(on: bool) -> void:
		if _callbacks.has("set_safe_practice"):
			_callbacks.set_safe_practice.call(on)
	)
	right_col.add_child(tut_safe_chk)

	var foot := HBoxContainer.new()
	foot.add_theme_constant_override("separation", 10)
	outer.add_child(foot)
	tut_back_btn = _theme.make_button("Back to Title (Esc)", 14, false)
	tut_back_btn.pressed.connect(func() -> void: _callbacks.show_title.call())
	foot.add_child(tut_back_btn)
	tut_comp_btn = _theme.make_button("Search Dao Compendium (?)", 14, false)
	tut_comp_btn.pressed.connect(func() -> void:
		if _callbacks.has("open_compendium"):
			_callbacks.open_compendium.call(selected_tutorial_chapter)
		else:
			_callbacks.open_title_modal.call("controls")
	)
	foot.add_child(tut_comp_btn)
	var sp := Control.new()
	sp.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	foot.add_child(sp)
	tut_start_btn = _theme.make_button("Start Chapter Lesson", 15, true)
	tut_start_btn.pressed.connect(_start_selected_tutorial)
	foot.add_child(tut_start_btn)


func open_tutorial_academy(select_ch := 1) -> void:
	selected_tutorial_chapter = clampi(select_ch, 1, 6)
	title_backdrop.visible = false
	char_panel.visible = false
	if tutorial_panel != null:
		tutorial_panel.visible = true
	if _callbacks.has("get_safe_practice"):
		tut_safe_chk.set_pressed_no_signal(bool(_callbacks.get_safe_practice.call()))
	_refresh_tutorial_academy()


func _refresh_tutorial_academy() -> void:
	if sim == null or tutorial_panel == null:
		return
	var is_mobile := bool(_callbacks.is_touch_active.call()) if _callbacks.has("is_touch_active") else false
	if tut_chapters_cache.is_empty() or _tut_cache_mobile != is_mobile:
		var raw_tut := ""
		if sim.has_method("tutorial_chapters_json_for"):
			raw_tut = sim.tutorial_chapters_json_for(is_mobile)
		elif sim.has_method("tutorial_chapters_json"):
			raw_tut = sim.tutorial_chapters_json()
		var parsed: Variant = JSON.parse_string(raw_tut)
		if parsed is Array and not parsed.is_empty():
			tut_chapters_cache = parsed
			_tut_cache_mobile = is_mobile
	for i in mini(tut_chap_btns.size(), tut_chapters_cache.size()):
		var c: Dictionary = tut_chapters_cache[i]
		var ch := int(c.get("chapter", i + 1))
		var done := bool(_callbacks.is_tutorial_completed.call(ch)) if _callbacks.has("is_tutorial_completed") else false
		var marker := "▸ " if ch == selected_tutorial_chapter else ""
		var prefix := "[OK] " if done else ""
		tut_chap_btns[i].text = "%s%s%s" % [marker, prefix, str(c.get("title", "Chapter %d" % ch))]
	var sel_idx := clampi(selected_tutorial_chapter - 1, 0, maxi(0, tut_chapters_cache.size() - 1))
	if sel_idx < tut_chapters_cache.size():
		var cur: Dictionary = tut_chapters_cache[sel_idx]
		var done := bool(_callbacks.is_tutorial_completed.call(selected_tutorial_chapter)) if _callbacks.has("is_tutorial_completed") else false
		var status_tag := " · Completed [OK]" if done else ""
		tut_chap_title_lbl.text = str(cur.get("title", ""))
		tut_chap_diff_lbl.text = "Focus: %s%s" % [str(cur.get("difficulty", "")), status_tag]
		tut_chap_sum_lbl.text = str(cur.get("summary", ""))
		tut_chap_example_lbl.text = "Live Side-by-Side Comparison: %s" % str(cur.get("live_example", ""))
		for child in tut_steps_box.get_children():
			tut_steps_box.remove_child(child)
			child.queue_free()
		var steps: Array = cur.get("steps", [])
		for si in steps.size():
			var slbl: Label = _theme.make_label(13)
			slbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			slbl.custom_minimum_size = Vector2(180, 0)
			slbl.text = "  %d. %s" % [si + 1, str(steps[si])]
			slbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			slbl.add_theme_color_override("font_color", _col_text)
			tut_steps_box.add_child(slbl)
		tut_start_btn.text = "Replay Chapter %d Lesson" % selected_tutorial_chapter if done else "Start Chapter %d Lesson" % selected_tutorial_chapter
	var bg_col: Color = _theme.role("ui_background")
	var panel_col: Color = _theme.role("ui_panel")
	var hi_col: Color = _theme.role("ui_highlight")
	var text_col: Color = _theme.role("ui_text")
	var dim_col: Color = _theme.role("ui_text_dim")
	_theme.set_panel_bg(tutorial_panel, bg_col, hi_col)
	if tut_detail_panel != null:
		_theme.set_panel_bg(tut_detail_panel, panel_col, dim_col)
	for i in tut_chap_btns.size():
		_theme.restyle_button(tut_chap_btns[i], bg_col, panel_col, hi_col, text_col, dim_col, (i + 1) == selected_tutorial_chapter, 13)
	_theme.restyle_button(tut_start_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 15)
	_theme.configure_touch_scroll(tut_left_scroll)
	_theme.configure_touch_scroll(tut_steps_scroll)


func _start_selected_tutorial() -> void:
	if sim == null:
		return
	var err := sim.start_custom_game(mods_dir, {
		"seed": maxi(1, abs(char_world_seed)),
		"unbound_sandbox": true,
		"continent_size": "compact",
		"history_years": 150,
		"tutorial_chapter": selected_tutorial_chapter,
		"tutorial_safe_practice": tut_safe_chk.button_pressed,
	})
	if err != "":
		tut_chap_diff_lbl.text = "Startup error: %s" % err
		return
	_callbacks.enter_playing.call()
