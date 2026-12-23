extends RefCounted
## Shared 32-color biome palette theme & Sleek Jade-Lacquer obsidian/gold UI components.

const FONT_SCALES := [0.9, 1.0, 1.15, 1.30]
const KEYBIND_SUFFIXES := [
	" (? / F1)", " (?/F1)", " (Shift+F)", " (Esc)", " (Tab)",
	" (F1)", " (F2)", " (F3)", " (F5)", " (F6)", " (F7)", " (F8)", " (F9)",
	" (?)", " (i)", " (v)", " (m)", " (r)", " (f)", " (t)", " (j)",
	" (M)", " (I)", " (B)", " (L)", " (W)", " (N)", " (P)", " (E)", " (U)", " (])",
]

var palette := PackedColorArray()
var roles := {}
var font_scale_idx := 1
var hide_keybind_labels := false
var _sprite_icon_cache: Dictionary = {}


func clear_sprite_icon_cache() -> void:
	_sprite_icon_cache.clear()


func get_sprite_icon(sim: XianluSim, sprite_key: String, _tags: String = "") -> Texture2D:
	if sim == null or sprite_key == "":
		return null
	if _sprite_icon_cache.has(sprite_key):
		return _sprite_icon_cache[sprite_key]
	var info: Dictionary = sim.sprite_colored_rgba(sprite_key)
	var tex: Texture2D = null
	if info.has("rgba"):
		var w := int(info.get("width", 0))
		var h := int(info.get("height", 0))
		var rgba: PackedByteArray = info.get("rgba", PackedByteArray())
		if w > 0 and h > 0 and rgba.size() == w * h * 4:
			var img := Image.create_from_data(w, h, false, Image.FORMAT_RGBA8, rgba)
			if img != null:
				tex = ImageTexture.create_from_image(img)
	_sprite_icon_cache[sprite_key] = tex
	return tex


func make_sprite_icon(sim: XianluSim, sprite_key: String, size_px: int = 24, tags: String = "") -> TextureRect:
	var tr := TextureRect.new()
	tr.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	tr.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	tr.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	tr.custom_minimum_size = Vector2(float(size_px), float(size_px))
	tr.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	tr.mouse_filter = Control.MOUSE_FILTER_IGNORE
	tr.texture = get_sprite_icon(sim, sprite_key, tags)
	return tr


func strip_keybind(caption: String) -> String:
	if not hide_keybind_labels:
		return caption
	var out := caption
	for sfx in KEYBIND_SUFFIXES:
		if out.ends_with(sfx):
			out = out.substr(0, out.length() - sfx.length())
			break
	if out.begins_with("[") and out.ends_with(" --"):
		return "--"
	return out


func strip_drag_grip(raw_title: String) -> String:
	var clean := raw_title.strip_edges()
	while clean.begins_with("⠿"):
		clean = clean.trim_prefix("⠿").strip_edges()
	return clean


func with_drag_grip(raw_title: String) -> String:
	var clean := strip_drag_grip(raw_title)
	return "⠿ %s" % clean if clean != "" else "⠿"


func slot_color(slot: int) -> Color:
	if palette.is_empty():
		return Color.MAGENTA
	return palette[posmod(slot, palette.size())]


func role(name: String) -> Color:
	return slot_color(int(roles.get(name, 0)))


func scaled_font(base_size: int) -> int:
	var scale: float = FONT_SCALES[clampi(font_scale_idx, 0, FONT_SCALES.size() - 1)]
	return maxi(10, int(round(base_size * scale)))


func _apply_lacquer_style(sb: StyleBoxFlat, bg: Color, border: Color, pad_h: int, pad_v: int, radius: int, shadow := 4) -> void:
	sb.bg_color = bg
	sb.border_width_left = 1
	sb.border_width_right = 1
	sb.border_width_top = 1
	sb.border_width_bottom = 1
	sb.border_color = border
	sb.corner_radius_top_left = radius
	sb.corner_radius_top_right = radius
	sb.corner_radius_bottom_left = radius
	sb.corner_radius_bottom_right = radius
	sb.content_margin_left = pad_h
	sb.content_margin_right = pad_h
	sb.content_margin_top = pad_v
	sb.content_margin_bottom = pad_v
	sb.shadow_size = shadow
	sb.shadow_color = Color(0.0, 0.0, 0.0, 0.36) if shadow > 0 else Color(0, 0, 0, 0)


func make_panel(pad := 8, accent := false) -> PanelContainer:
	var p := PanelContainer.new()
	var sb := StyleBoxFlat.new()
	var bg := Color(0.05, 0.07, 0.11, 0.87)
	var border := Color(0.79, 0.65, 0.36, 0.78) if accent else Color(0.32, 0.44, 0.48, 0.60)
	_apply_lacquer_style(sb, bg, border, pad, pad, 6, 4)
	p.add_theme_stylebox_override("panel", sb)
	return p


func make_fixed_panel(pad := 8, accent := false) -> Panel:
	var p := Panel.new()
	var sb := StyleBoxFlat.new()
	var bg := Color(0.05, 0.07, 0.11, 0.87)
	var border := Color(0.79, 0.65, 0.36, 0.78) if accent else Color(0.32, 0.44, 0.48, 0.60)
	_apply_lacquer_style(sb, bg, border, pad, pad, 6, 4)
	p.add_theme_stylebox_override("panel", sb)
	return p


func set_panel_bg(p: Control, col: Color, border := Color(0, 0, 0, 0)) -> void:
	var sb := p.get_theme_stylebox("panel") as StyleBoxFlat
	if sb != null:
		var sleek := Color(col.r * 0.42 + 0.03, col.g * 0.42 + 0.04, col.b * 0.46 + 0.06, col.a)
		sb.bg_color = sleek
		if border.a > 0.0:
			sb.border_color = Color(border.r, border.g, border.b, 0.72)


func make_label(size: int) -> Label:
	var l := Label.new()
	l.add_theme_font_size_override("font_size", scaled_font(size))
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return l


func make_bar(fill_col: Color, h := 8) -> ProgressBar:
	var bar := ProgressBar.new()
	bar.show_percentage = false
	bar.custom_minimum_size = Vector2(0, h)
	var bg := StyleBoxFlat.new()
	bg.bg_color = Color(0.08, 0.10, 0.14, 0.92)
	bg.corner_radius_top_left = 3
	bg.corner_radius_top_right = 3
	bg.corner_radius_bottom_left = 3
	bg.corner_radius_bottom_right = 3
	var fill := StyleBoxFlat.new()
	fill.bg_color = fill_col
	fill.corner_radius_top_left = 3
	fill.corner_radius_top_right = 3
	fill.corner_radius_bottom_left = 3
	fill.corner_radius_bottom_right = 3
	bar.add_theme_stylebox_override("background", bg)
	bar.add_theme_stylebox_override("fill", fill)
	return bar


func make_button(caption: String, font_size: int, accent := false) -> Button:
	var b := Button.new()
	b.text = caption
	b.add_theme_font_size_override("font_size", font_size)
	var pad_h := 7 if font_size <= 12 else 11
	var pad_v := 3 if font_size <= 12 else 5
	for st in ["normal", "hover", "pressed", "disabled"]:
		var sb := StyleBoxFlat.new()
		var bg := Color(0.11, 0.17, 0.21, 0.92) if accent else Color(0.08, 0.11, 0.16, 0.90)
		var border := Color(0.79, 0.65, 0.36, 0.85) if accent else Color(0.32, 0.44, 0.48, 0.68)
		_apply_lacquer_style(sb, bg, border, pad_h, pad_v, 4, 2)
		b.add_theme_stylebox_override(st, sb)
	return b


func restyle_button(b: Button, bg: Color, panel: Color, hi: Color, text_col: Color, dim_col: Color, accent: bool, base_font := -1) -> void:
	if base_font > 0:
		b.add_theme_font_size_override("font_size", scaled_font(base_font))
	b.add_theme_color_override("font_color", hi if accent else text_col)
	b.add_theme_color_override("font_hover_color", hi)
	b.add_theme_color_override("font_pressed_color", hi)
	b.add_theme_color_override("font_disabled_color", dim_col)
	var border_normal := Color(0.79, 0.65, 0.36, 0.85) if accent else Color(dim_col.r, dim_col.g, dim_col.b, 0.65)
	var sleek_panel := Color(panel.r * 0.45 + 0.04, panel.g * 0.45 + 0.05, panel.b * 0.5 + 0.07, 0.92)
	var norm_bg := sleek_panel.lerp(hi, 0.16) if accent else sleek_panel
	var hov_bg := sleek_panel.lerp(hi, 0.28)
	for pair in [["normal", norm_bg, border_normal], ["hover", hov_bg, hi], ["pressed", hov_bg.darkened(0.15), hi], ["disabled", bg, dim_col]]:
		var sb := b.get_theme_stylebox(pair[0]) as StyleBoxFlat
		if sb != null:
			sb.bg_color = pair[1]
			sb.border_color = pair[2]


func ensure_label_pool(box: VBoxContainer, count: int, base_font_size: int) -> void:
	while box.get_child_count() < count:
		box.add_child(make_label(base_font_size))
	var sz := scaled_font(base_font_size)
	for i in box.get_child_count():
		var lbl := box.get_child(i) as Label
		lbl.visible = i < count
		if lbl.visible:
			lbl.add_theme_font_size_override("font_size", sz)


func configure_touch_scroll(sc: ScrollContainer) -> void:
	if sc == null:
		return
	sc.mouse_filter = Control.MOUSE_FILTER_STOP
	sc.follow_focus = false
	if sc.vertical_scroll_mode == ScrollContainer.SCROLL_MODE_DISABLED:
		sc.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	var vbar := sc.get_v_scroll_bar()
	if vbar != null:
		vbar.custom_minimum_size.x = maxf(vbar.custom_minimum_size.x, 12.0)
	_propagate_scroll_pass(sc)


func _propagate_scroll_pass(node: Node) -> void:
	for child in node.get_children():
		if child is ScrollContainer:
			continue
		if child is Control:
			var ctrl := child as Control
			if ctrl.mouse_filter == Control.MOUSE_FILTER_STOP:
				ctrl.mouse_filter = Control.MOUSE_FILTER_PASS
		_propagate_scroll_pass(child)


func update_rgba_texture(rect: TextureRect, tex_cache: Array, w: int, h: int, rgba: PackedByteArray) -> bool:
	if w <= 0 or h <= 0 or rgba.size() != w * h * 4:
		rect.texture = null
		return false
	var img := Image.create_from_data(w, h, false, Image.FORMAT_RGBA8, rgba)
	if img == null:
		rect.texture = null
		return false
	if tex_cache.size() == 1 and tex_cache[0] is ImageTexture:
		var existing := tex_cache[0] as ImageTexture
		if existing.get_width() == w and existing.get_height() == h:
			existing.update(img)
			rect.texture = existing
			return true
	var created := ImageTexture.create_from_image(img)
	tex_cache.clear()
	tex_cache.append(created)
	rect.texture = created
	return true
