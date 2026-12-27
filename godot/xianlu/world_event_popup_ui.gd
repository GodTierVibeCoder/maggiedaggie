extends Control
## Organic In-World Encounter Popup (Part VII): fires naturally during travel, town strolls,
## and teahouse visits instead of sitting inside a Studio button dashboard.

signal event_resolved(result: Dictionary)

var ui_theme: RefCounted = null
var sim: Object = null
var is_touch_mode: bool = false

var _shown_event_id: int = 0
var _choice_count: int = 0

var dim_rect: ColorRect
var panel: PanelContainer
var badge_lbl: Label
var actor_tag_lbl: Label
var title_lbl: Label
var body_lbl: Label
var choices_vbox: VBoxContainer
var scroll: ScrollContainer
var _enabled_indices: Array = []


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_TOP_LEFT)
	z_index = 47
	visible = false


func setup(theme_ref: RefCounted, sim_ref: Object) -> void:
	ui_theme = theme_ref
	sim = sim_ref
	_build_ui()


func _build_ui() -> void:
	dim_rect = ColorRect.new()
	dim_rect.set_anchors_preset(Control.PRESET_TOP_LEFT)
	dim_rect.color = Color(0.015, 0.02, 0.03, 0.68)
	dim_rect.mouse_filter = Control.MOUSE_FILTER_STOP
	add_child(dim_rect)

	panel = ui_theme.make_panel(14, true, "silk") if ui_theme != null else PanelContainer.new()
	panel.set_anchors_preset(Control.PRESET_TOP_LEFT)
	panel.clip_contents = true
	var sb := StyleBoxFlat.new()
	sb.bg_color = Color(0.055, 0.078, 0.11, 0.98)
	sb.border_color = Color.html("#d4af5c")
	sb.set_border_width_all(2)
	sb.set_corner_radius_all(6)
	sb.set_content_margin_all(14)
	panel.add_theme_stylebox_override("panel", sb)
	add_child(panel)

	var root := VBoxContainer.new()
	root.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	root.size_flags_vertical = Control.SIZE_EXPAND_FILL
	root.add_theme_constant_override("separation", 8)
	panel.add_child(root)

	badge_lbl = ui_theme.make_label(10) if ui_theme != null else Label.new()
	badge_lbl.add_theme_color_override("font_color", Color.html("#7ae8ff"))
	root.add_child(badge_lbl)

	actor_tag_lbl = ui_theme.make_label(10) if ui_theme != null else Label.new()
	actor_tag_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	actor_tag_lbl.add_theme_color_override("font_color", Color.html("#b9d8c9"))
	actor_tag_lbl.visible = false
	root.add_child(actor_tag_lbl)

	title_lbl = ui_theme.make_label(16) if ui_theme != null else Label.new()
	title_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	title_lbl.add_theme_color_override("font_color", Color.html("#f2d06b"))
	root.add_child(title_lbl)

	scroll = ScrollContainer.new()
	scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	if ui_theme != null:
		ui_theme.configure_touch_scroll(scroll)
	root.add_child(scroll)

	var inner := VBoxContainer.new()
	inner.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	inner.add_theme_constant_override("separation", 10)
	scroll.add_child(inner)

	body_lbl = ui_theme.make_label(12) if ui_theme != null else Label.new()
	body_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	body_lbl.add_theme_color_override("font_color", Color.html("#e4eef4"))
	inner.add_child(body_lbl)

	choices_vbox = VBoxContainer.new()
	choices_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	choices_vbox.add_theme_constant_override("separation", 6)
	inner.add_child(choices_vbox)

	apply_layout()


func apply_layout() -> void:
	if panel == null:
		return
	var vp := get_viewport().get_visible_rect().size
	if vp.x < 10.0:
		vp = Vector2(1280, 720)
	position = Vector2.ZERO
	size = vp
	if dim_rect != null:
		dim_rect.position = Vector2.ZERO
		dim_rect.size = vp
	var mobile := is_touch_mode or vp.x < 920.0 or vp.y < 440.0
	var pw := (vp.x - 24.0) if mobile else minf(vp.x - 32.0, 560.0)
	var ph := minf(vp.y - 24.0, 316.0) if mobile else minf(vp.y - 60.0, 360.0)
	panel.anchor_left = 0.0
	panel.anchor_top = 0.0
	panel.anchor_right = 0.0
	panel.anchor_bottom = 0.0
	panel.custom_minimum_size = Vector2(pw, ph)
	panel.size = Vector2(pw, ph)
	var px := maxf(4.0, roundf((vp.x - pw) * 0.5))
	var py := maxf(4.0, roundf((vp.y - ph) * 0.5))
	panel.position = Vector2(px, py)
	panel.offset_left = px
	panel.offset_top = py
	panel.offset_right = px + pw
	panel.offset_bottom = py + ph
	if scroll != null:
		scroll.custom_minimum_size = Vector2(maxf(200.0, pw - 28.0), maxf(120.0, ph - 104.0))
	if title_lbl != null:
		title_lbl.add_theme_font_size_override("font_size", 14 if mobile else 16)
	if body_lbl != null:
		body_lbl.add_theme_font_size_override("font_size", 11 if mobile else 12)


func present_event(ev: Dictionary) -> void:
	var ev_id := int(ev.get("id", 0))
	if ev_id <= 0 or (visible and ev_id == _shown_event_id):
		return
	_shown_event_id = ev_id
	var rarity_str := str(ev.get("rarity", "common"))
	var border_hex := "#d4af5c"
	match rarity_str:
		"fated_qiyu": border_hex = "#f5d46e"
		"crisis": border_hex = "#e06666"
		"rare": border_hex = "#6ec8e8"
		"uncommon": border_hex = "#73cfa4"
	var psb := StyleBoxFlat.new()
	psb.bg_color = Color(0.055, 0.078, 0.11, 0.98)
	psb.border_color = Color.html(border_hex)
	psb.set_border_width_all(2)
	psb.set_corner_radius_all(6)
	psb.set_content_margin_all(14)
	panel.add_theme_stylebox_override("panel", psb)

	var badge_txt := str(ev.get("badge", "Encounter")).to_upper()
	var chain_txt := str(ev.get("chain_progress", ""))
	if chain_txt != "" and badge_txt.find(chain_txt) == -1:
		badge_txt = "%s · %s" % [badge_txt, chain_txt]
	badge_lbl.text = badge_txt
	badge_lbl.add_theme_color_override("font_color", Color.html(border_hex))
	var atag := str(ev.get("actor_tag", ""))
	actor_tag_lbl.text = atag
	actor_tag_lbl.visible = atag != ""
	title_lbl.text = str(ev.get("title", "Strange Encounter"))
	body_lbl.text = str(ev.get("body", ""))

	for child in choices_vbox.get_children():
		choices_vbox.remove_child(child)
		child.queue_free()

	var choices: Array = ev.get("choices", [])
	_choice_count = choices.size()
	_enabled_indices.clear()
	for i in range(choices.size()):
		var c: Variant = choices[i]
		if not (c is Dictionary):
			continue
		var idx := i
		var gate_txt := str(c.get("gate_tag", ""))
		var label_txt := str(c.get("label", "Continue"))
		if gate_txt != "":
			label_txt = "%s %s" % [gate_txt, label_txt]
		var hint_txt := str(c.get("hint", ""))
		var btn_txt := label_txt if hint_txt == "" else "%s  (%s)" % [label_txt, hint_txt]
		var accent := bool(c.get("accent", false))
		var is_dis := bool(c.get("disabled", false))
		if not is_dis:
			_enabled_indices.append(idx)
		var b: Button = ui_theme.make_button(btn_txt, 11, accent and not is_dis, "silk") if ui_theme != null else Button.new()
		if ui_theme == null:
			b.text = btn_txt
		b.disabled = is_dis
		b.tooltip_text = hint_txt
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT
		b.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		b.custom_minimum_size = Vector2(0, 34)
		b.focus_mode = Control.FOCUS_NONE
		b.pressed.connect(func() -> void: _pick_choice(idx))
		choices_vbox.add_child(b)

	if scroll != null:
		scroll.scroll_vertical = 0
	visible = true
	apply_layout()
	move_to_front()


func _pick_choice(idx: int) -> void:
	if sim == null:
		visible = false
		return
	visible = false
	_shown_event_id = 0
	var raw: String = sim.world_depth_action("resolve_world_event", idx, "")
	var parsed: Variant = JSON.parse_string(raw)
	event_resolved.emit(parsed if parsed is Dictionary else {"ok": false})


func dismiss_escape() -> void:
	if not visible:
		return
	var safe_idx := int(_enabled_indices[_enabled_indices.size() - 1]) if not _enabled_indices.is_empty() else maxi(0, _choice_count - 1)
	_pick_choice(safe_idx)


func cleanup_refs() -> void:
	_enabled_indices.clear()
	ui_theme = null
	sim = null
