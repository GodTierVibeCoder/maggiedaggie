extends RefCounted
## Shared 32-color biome palette theme, panel/button styling, and pooled UI helpers.

const FONT_SCALES := [0.9, 1.0, 1.15]

var palette := PackedColorArray()
var roles := {}
var font_scale_idx := 1


func slot_color(slot: int) -> Color:
	if palette.is_empty():
		return Color.MAGENTA
	return palette[posmod(slot, palette.size())]


func role(name: String) -> Color:
	return slot_color(int(roles.get(name, 0)))


func scaled_font(base_size: int) -> int:
	var scale: float = FONT_SCALES[clampi(font_scale_idx, 0, FONT_SCALES.size() - 1)]
	return maxi(10, int(round(base_size * scale)))


func make_panel(pad := 8) -> PanelContainer:
	var p := PanelContainer.new()
	var sb := StyleBoxFlat.new()
	sb.bg_color = Color(0.1, 0.1, 0.1, 0.92)
	sb.border_width_left = 1
	sb.border_width_right = 1
	sb.border_width_top = 1
	sb.border_width_bottom = 1
	sb.border_color = Color(0.35, 0.35, 0.35, 0.8)
	sb.content_margin_left = pad
	sb.content_margin_right = pad
	sb.content_margin_top = pad
	sb.content_margin_bottom = pad
	p.add_theme_stylebox_override("panel", sb)
	return p


func set_panel_bg(p: PanelContainer, col: Color, border := Color(0, 0, 0, 0)) -> void:
	var sb := p.get_theme_stylebox("panel") as StyleBoxFlat
	if sb != null:
		sb.bg_color = col
		if border.a > 0.0:
			sb.border_color = border


func make_label(size: int) -> Label:
	var l := Label.new()
	l.add_theme_font_size_override("font_size", scaled_font(size))
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return l


func make_button(caption: String, font_size: int, accent := false) -> Button:
	var b := Button.new()
	b.text = caption
	b.add_theme_font_size_override("font_size", font_size)
	var pad_h := 7 if font_size <= 12 else 10
	var pad_v := 3 if font_size <= 12 else 5
	for st in ["normal", "hover", "pressed", "disabled"]:
		var sb := StyleBoxFlat.new()
		sb.bg_color = Color(0.18, 0.22, 0.26, 0.95) if accent else Color(0.14, 0.15, 0.18, 0.95)
		sb.border_width_left = 1
		sb.border_width_right = 1
		sb.border_width_top = 1
		sb.border_width_bottom = 1
		sb.border_color = Color(0.65, 0.65, 0.55, 0.9) if accent else Color(0.4, 0.4, 0.45, 0.8)
		sb.content_margin_left = pad_h
		sb.content_margin_right = pad_h
		sb.content_margin_top = pad_v
		sb.content_margin_bottom = pad_v
		b.add_theme_stylebox_override(st, sb)
	return b


func restyle_button(b: Button, bg: Color, panel: Color, hi: Color, text_col: Color, dim_col: Color, accent: bool, base_font := -1) -> void:
	if base_font > 0:
		b.add_theme_font_size_override("font_size", scaled_font(base_font))
	b.add_theme_color_override("font_color", hi if accent else text_col)
	b.add_theme_color_override("font_hover_color", hi)
	b.add_theme_color_override("font_pressed_color", hi)
	b.add_theme_color_override("font_disabled_color", dim_col)
	var border_normal := hi if accent else dim_col
	var norm_bg := panel.lerp(hi, 0.12) if accent else panel
	var hov_bg := panel.lerp(hi, 0.24)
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
