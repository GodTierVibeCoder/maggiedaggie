extends RefCounted
## Title Screen and Character Creation UI.

var sim: XianluSim
var mods_dir := ""

# Title Screen
var title_backdrop: ColorRect
var title_panel: PanelContainer
var title_heading: Label
var title_sub: Label
var title_meta: Label
var title_btn_continue: Button
var title_save_lbl: Label
var title_btn_new: Button
var title_btn_sect: Button
var title_btn_controls: Button
var title_btn_settings: Button
var title_btn_mods: Button
var title_btn_quit: Button

# Character Creation Screen
var char_panel: PanelContainer
var char_title_lbl: Label
var char_portrait_frame: PanelContainer
var char_portrait_tex: TextureRect
var _char_portrait_cache := []
var char_summary_panel: PanelContainer
var char_summary_lbl: Label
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
var char_seed_edit: LineEdit
var char_roll_face_btn: Button
var char_roll_all_btn: Button
var char_roll_name_btn: Button
var char_roll_seed_btn: Button
var char_back_btn: Button
var char_start_btn: Button
var char_all_buttons: Array[Button] = []
var char_all_labels: Array[Label] = []

var char_options_data: Dictionary = {}
var char_age := 19
var char_portrait_seed := 1
var char_world_seed := 42

var _theme
var _callbacks := {}


func build(ui_layer: CanvasLayer, theme, callbacks: Dictionary) -> void:
	_theme = theme
	_callbacks = callbacks
	_build_title_screen(ui_layer)
	_build_char_create_screen(ui_layer)


func _build_title_screen(ui_layer: CanvasLayer) -> void:
	title_backdrop = ColorRect.new()
	title_backdrop.set_anchors_preset(Control.PRESET_FULL_RECT)
	ui_layer.add_child(title_backdrop)

	var center := CenterContainer.new()
	center.set_anchors_preset(Control.PRESET_FULL_RECT)
	title_backdrop.add_child(center)

	title_panel = _theme.make_panel(26)
	title_panel.custom_minimum_size = Vector2(560, 0)
	center.add_child(title_panel)

	var tvbox := VBoxContainer.new()
	tvbox.add_theme_constant_override("separation", 10)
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
	spacer.custom_minimum_size = Vector2(0, 6)
	tvbox.add_child(spacer)

	title_btn_continue = _theme.make_button("Continue Journey", 16, true)
	title_btn_continue.pressed.connect(_on_title_continue)
	tvbox.add_child(title_btn_continue)

	title_save_lbl = _theme.make_label(12)
	title_save_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	tvbox.add_child(title_save_lbl)

	title_btn_new = _theme.make_button("New Journey  —  Character Creation", 16, true)
	title_btn_new.pressed.connect(func() -> void: _callbacks.open_char_create.call(false))
	tvbox.add_child(title_btn_new)

	title_btn_sect = _theme.make_button("Found a Sect  —  Colony Focus Mode", 16, false)
	title_btn_sect.pressed.connect(func() -> void: _callbacks.open_char_create.call(true))
	tvbox.add_child(title_btn_sect)

	title_btn_controls = _theme.make_button("Controls & Cultivation Guide (?)", 15, false)
	title_btn_controls.pressed.connect(func() -> void: _callbacks.open_title_modal.call("controls"))
	tvbox.add_child(title_btn_controls)

	title_btn_settings = _theme.make_button("Settings", 15, false)
	title_btn_settings.pressed.connect(func() -> void: _callbacks.open_settings.call())
	tvbox.add_child(title_btn_settings)

	title_btn_mods = _theme.make_button("Mod Validation Report", 15, false)
	title_btn_mods.pressed.connect(func() -> void: _callbacks.open_title_modal.call("mod_report"))
	tvbox.add_child(title_btn_mods)

	title_btn_quit = _theme.make_button("Quit to Desktop", 15, false)
	title_btn_quit.pressed.connect(func() -> void: _callbacks.quit.call())
	tvbox.add_child(title_btn_quit)

	title_meta = _theme.make_label(12)
	title_meta.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	tvbox.add_child(title_meta)


func _build_char_create_screen(ui_layer: CanvasLayer) -> void:
	char_panel = _theme.make_panel(18)
	char_panel.visible = false
	char_panel.anchor_left = 0.08
	char_panel.anchor_right = 0.92
	char_panel.anchor_top = 0.06
	char_panel.anchor_bottom = 0.94
	ui_layer.add_child(char_panel)

	var root_vbox := VBoxContainer.new()
	root_vbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	root_vbox.add_theme_constant_override("separation", 12)
	char_panel.add_child(root_vbox)

	char_title_lbl = _theme.make_label(24)
	char_title_lbl.text = "Establish Your Path — Character Creation"
	root_vbox.add_child(char_title_lbl)

	var cols := HBoxContainer.new()
	cols.size_flags_vertical = Control.SIZE_EXPAND_FILL
	cols.add_theme_constant_override("separation", 20)
	root_vbox.add_child(cols)

	# Left column: 32x32 portrait preview + reroll + dynamic summary
	var left_col := VBoxContainer.new()
	left_col.custom_minimum_size = Vector2(280, 0)
	left_col.add_theme_constant_override("separation", 8)
	cols.add_child(left_col)

	var pcenter := CenterContainer.new()
	left_col.add_child(pcenter)
	char_portrait_frame = _theme.make_panel(6)
	char_portrait_frame.custom_minimum_size = Vector2(204, 204)
	pcenter.add_child(char_portrait_frame)
	char_portrait_tex = TextureRect.new()
	char_portrait_tex.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	char_portrait_tex.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	char_portrait_tex.custom_minimum_size = Vector2(192, 192)
	char_portrait_frame.add_child(char_portrait_tex)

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

	char_summary_panel = _theme.make_panel(10)
	char_summary_panel.size_flags_vertical = Control.SIZE_EXPAND_FILL
	left_col.add_child(char_summary_panel)
	var sum_scroll := ScrollContainer.new()
	sum_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	sum_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	char_summary_panel.add_child(sum_scroll)
	char_summary_lbl = _theme.make_label(13)
	char_summary_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sum_scroll.add_child(char_summary_lbl)

	# Right column: customization controls
	var right_scroll := ScrollContainer.new()
	right_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	cols.add_child(right_scroll)

	var form := VBoxContainer.new()
	form.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	form.add_theme_constant_override("separation", 8)
	right_scroll.add_child(form)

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
	char_sex_opt.custom_minimum_size = Vector2(150, 0)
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
	char_bg_opt.item_selected.connect(func(_i: int) -> void: _update_char_summary())
	bg_row.add_child(char_bg_opt)

	var root_row := _make_form_row(form, "Spirit Root:")
	char_root_opt = OptionButton.new()
	char_root_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_root_opt.item_selected.connect(func(_i: int) -> void: _update_char_summary())
	root_row.add_child(char_root_opt)

	var t1_row := _make_form_row(form, "Trait 1:")
	char_trait1_opt = OptionButton.new()
	char_trait1_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_trait1_opt.item_selected.connect(func(_i: int) -> void:
		_refresh_trait2_choices()
		_update_char_summary()
	)
	t1_row.add_child(char_trait1_opt)

	var t2_row := _make_form_row(form, "Trait 2:")
	char_trait2_opt = OptionButton.new()
	char_trait2_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_trait2_opt.item_selected.connect(func(_i: int) -> void: _update_char_summary())
	t2_row.add_child(char_trait2_opt)

	var phys_row := _make_form_row(form, "Physique:")
	char_phys_opt = OptionButton.new()
	char_phys_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_phys_opt.item_selected.connect(func(_i: int) -> void: update_char_preview())
	phys_row.add_child(char_phys_opt)

	var mode_row := _make_form_row(form, "Mode:")
	char_mode_opt = OptionButton.new()
	char_mode_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_mode_opt.add_item("Wandering Cultivator (Protagonist)", 0)
	char_mode_opt.add_item("Found a Sect (Colony Mode)", 1)
	char_mode_opt.item_selected.connect(func(_i: int) -> void: _update_char_summary())
	mode_row.add_child(char_mode_opt)

	var death_row := _make_form_row(form, "Fate Rules:")
	char_death_opt = OptionButton.new()
	char_death_opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	char_death_opt.add_item("Checkpoint & Clan Lineage (Reversible)", 0)
	char_death_opt.add_item("Permadeath (Unforgiving Ironman)", 1)
	char_death_opt.item_selected.connect(func(_i: int) -> void: _update_char_summary())
	death_row.add_child(char_death_opt)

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

	_refresh_trait2_choices()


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
	title_backdrop.visible = true
	if sim == null:
		return {}
	var info: Dictionary = sim.title_info(mods_dir)
	var has_save := bool(info.get("has_quicksave", false))
	title_btn_continue.disabled = not has_save
	title_save_lbl.text = str(info.get("quicksave_summary", "")) if has_save else "(No quicksave found yet)"
	var m_cnt := int(info.get("mod_count", 0))
	var m_err := int(info.get("mod_errors", 0))
	title_btn_mods.text = "Mod Validation Report (%d mods, %d errors)" % [m_cnt, m_err]
	title_meta.text = "%s   |   Mods: %d (%d error(s))   |   Build ready" % [str(info.get("biome_name", "Xianlu")), m_cnt, m_err]
	return info


func open_char_create(sect_mode: bool, default_permadeath: bool) -> void:
	title_backdrop.visible = false
	char_panel.visible = true
	char_mode_opt.selected = 1 if sect_mode else 0
	char_death_opt.selected = 1 if default_permadeath else 0
	if sect_mode and char_bg_opt.item_count >= 6:
		char_bg_opt.selected = 5
	char_seed_edit.text = str(char_world_seed)
	update_char_preview()


func hide_all() -> void:
	title_backdrop.visible = false
	char_panel.visible = false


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


func update_char_preview() -> void:
	char_age_lbl.text = "Age %d" % char_age
	if sim != null:
		var sex_s := "female" if char_sex_opt.selected == 1 else "male"
		var wseed := maxi(1, int(char_seed_edit.text)) if char_seed_edit.text.is_valid_int() else char_world_seed
		var p: Dictionary = sim.preview_character_portrait(wseed, char_portrait_seed, sex_s, char_age, _selected_physique_id())
		var psize := int(p.get("size", 0))
		var rgba: PackedByteArray = p.get("rgba", PackedByteArray())
		_theme.update_rgba_texture(char_portrait_tex, _char_portrait_cache, psize, psize, rgba)
	_update_char_summary()


func _update_char_summary() -> void:
	var lines := PackedStringArray()
	var cname := char_name_edit.text.strip_edges()
	lines.append("Name: %s" % (cname if cname != "" else "(Random Jianghu Name)"))
	lines.append("Sex: %s, %d years" % ["Female" if char_sex_opt.selected == 1 else "Male", char_age])

	var bgs: Array = char_options_data.get("backgrounds", [])
	if char_bg_opt.selected >= 0 and char_bg_opt.selected < bgs.size():
		var bg: Dictionary = bgs[char_bg_opt.selected]
		lines.append("")
		lines.append("Origin: %s" % str(bg.name))
		lines.append("  %s" % str(bg.description))

	lines.append("")
	var roots: Array = char_options_data.get("spirit_roots", [])
	if char_root_opt.selected <= 0 or char_root_opt.selected - 1 >= roots.size():
		lines.append("Spirit Root: Random weighted destiny")
	else:
		var r: Dictionary = roots[char_root_opt.selected - 1]
		lines.append("Spirit Root: %s (%d%% speed)" % [str(r.name), int(r.progress_percent)])
		lines.append("  %s" % str(r.description))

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

	char_summary_lbl.text = "\n".join(lines)


func _on_title_continue() -> void:
	if sim == null:
		return
	var perm: bool = _callbacks.default_permadeath.call()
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
	var wseed := maxi(1, int(char_seed_edit.text)) if char_seed_edit.text.is_valid_int() else char_world_seed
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

	var spec := {
		"seed": wseed,
		"name": char_name_edit.text.strip_edges(),
		"sex": "female" if char_sex_opt.selected == 1 else "male",
		"age": char_age,
		"background": bg_id,
		"spirit_root": root_id,
		"traits": ",".join(selected_traits),
		"physique": _selected_physique_id(),
		"portrait_seed": char_portrait_seed,
		"sect_mode": char_mode_opt.selected == 1,
		"permadeath": char_death_opt.selected == 1,
	}
	var err := sim.start_custom_game(mods_dir, spec)
	if err != "":
		char_summary_lbl.text = "Could not start world:\n%s" % err
		return
	_callbacks.enter_playing.call()


func retheme(bg_col: Color, panel_col: Color, hi_col: Color, text_col: Color, dim_col: Color) -> void:
	title_backdrop.color = bg_col
	_theme.set_panel_bg(title_panel, panel_col, hi_col)
	title_heading.add_theme_color_override("font_color", hi_col)
	title_sub.add_theme_color_override("font_color", text_col)
	title_meta.add_theme_color_override("font_color", dim_col)
	title_save_lbl.add_theme_color_override("font_color", dim_col)
	for pair in [
		[title_btn_continue, true],
		[title_btn_new, true],
		[title_btn_sect, false],
		[title_btn_controls, true],
		[title_btn_settings, false],
		[title_btn_mods, false],
		[title_btn_quit, false],
	]:
		_theme.restyle_button(pair[0], bg_col, panel_col, hi_col, text_col, dim_col, pair[1])

	_theme.set_panel_bg(char_panel, bg_col, hi_col)
	_theme.set_panel_bg(char_portrait_frame, panel_col, dim_col)
	_theme.set_panel_bg(char_summary_panel, panel_col, dim_col)
	char_title_lbl.add_theme_color_override("font_color", hi_col)
	char_summary_lbl.add_theme_color_override("font_color", text_col)
	for l in char_all_labels:
		l.add_theme_color_override("font_color", text_col)
	for b in char_all_buttons:
		_theme.restyle_button(b, bg_col, panel_col, hi_col, text_col, dim_col, b == char_start_btn)
