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
const MAX_SPRITE_ICON_CACHE := 160
var _sprite_icon_lru: Array[String] = []
var _ui_tex_cache: Dictionary = {}
var _9slice_cache: Dictionary = {}
var _bar_bg_cache: Dictionary = {}
var _empty_sb: StyleBoxEmpty = StyleBoxEmpty.new()


func cleanup_caches() -> void:
	_sprite_icon_cache.clear()
	_sprite_icon_lru.clear()
	_ui_tex_cache.clear()
	_9slice_cache.clear()
	_bar_bg_cache.clear()
	_empty_sb = null


func _get_empty_sb() -> StyleBoxEmpty:
	if _empty_sb == null:
		_empty_sb = StyleBoxEmpty.new()
	return _empty_sb


func _load_ui_tex(name: String) -> Texture2D:
	if _ui_tex_cache.has(name):
		return _ui_tex_cache[name]
	var tex: Texture2D = null
	var res_path := "res://assets/ui/%s.png" % name
	if ResourceLoader.exists(res_path):
		var loaded := ResourceLoader.load(res_path)
		if loaded is Texture2D:
			tex = loaded
	if tex == null and FileAccess.file_exists(res_path):
		var bytes := FileAccess.get_file_as_bytes(res_path)
		if bytes.size() > 0:
			var img := Image.new()
			if img.load_png_from_buffer(bytes) == OK and not img.is_empty():
				tex = ImageTexture.create_from_image(img)
	if tex == null:
		var abs_path := ProjectSettings.globalize_path(res_path)
		if FileAccess.file_exists(abs_path):
			var img := Image.load_from_file(abs_path)
			if img != null and not img.is_empty():
				tex = ImageTexture.create_from_image(img)
	_ui_tex_cache[name] = tex
	return tex


func _make_9slice(name: String, margin: float, pad_h: int, pad_v: int) -> StyleBoxTexture:
	var ckey := "%s|%d|%d|%d" % [name, int(margin), pad_h, pad_v]
	if _9slice_cache.has(ckey):
		return _9slice_cache[ckey]
	var tex := _load_ui_tex(name)
	if tex == null:
		return null
	var sb := StyleBoxTexture.new()
	sb.texture = tex
	sb.texture_margin_left = margin
	sb.texture_margin_right = margin
	sb.texture_margin_top = margin
	sb.texture_margin_bottom = margin
	sb.content_margin_left = float(pad_h)
	sb.content_margin_right = float(pad_h)
	sb.content_margin_top = float(pad_v)
	sb.content_margin_bottom = float(pad_v)
	sb.axis_stretch_horizontal = StyleBoxTexture.AXIS_STRETCH_MODE_TILE
	sb.axis_stretch_vertical = StyleBoxTexture.AXIS_STRETCH_MODE_TILE
	_9slice_cache[ckey] = sb
	return sb


func _panel_style(material: String, pad: int, accent: bool) -> StyleBox:
	var key := material if material in ["lacquer", "silk", "jade", "vermilion", "obsidian"] else "lacquer"
	var sb_tex := _make_9slice("frame_%s" % key, 12.0, pad, pad)
	if sb_tex != null:
		return sb_tex
	var sb := StyleBoxFlat.new()
	var bg := Color(0.05, 0.07, 0.11, 0.90)
	var border := Color(0.79, 0.65, 0.36, 0.80) if accent else Color(0.32, 0.44, 0.48, 0.62)
	_apply_lacquer_style(sb, bg, border, pad, pad, 0, 4)
	return sb


func _norm_mat(material: String) -> String:
	return material if material in ["lacquer", "silk", "jade", "vermilion", "obsidian"] else "lacquer"


func _card_style(material: String, pad_h: int, pad_v: int) -> StyleBox:
	var key := _norm_mat(material)
	var sb_tex := _make_9slice("card_%s" % key, 6.0, pad_h, pad_v)
	if sb_tex != null:
		return sb_tex
	var sb := StyleBoxFlat.new()
	_apply_lacquer_style(sb, Color(0.06, 0.08, 0.12, 0.95), Color(0.32, 0.44, 0.48, 0.72), pad_h, pad_v, 0, 2)
	return sb


func _mat_accent_colors(material: String) -> Dictionary:
	match _norm_mat(material):
		"silk":
			return {"bar": "#5c7991", "div": "#3e556b", "norm_fg": "#d7e3ee", "acc_fg": "#e8fff8", "hi_fg": "#a9cce0", "dim_fg": "#6b7d8f"}
		"jade":
			return {"bar": "#3f8f87", "div": "#28615d", "norm_fg": "#cde8e4", "acc_fg": "#e8fff8", "hi_fg": "#7ef5e3", "dim_fg": "#5d7f7d"}
		"vermilion":
			return {"bar": "#b88644", "div": "#6e4b28", "norm_fg": "#e8d6be", "acc_fg": "#fff2d6", "hi_fg": "#f2d68d", "dim_fg": "#8a705e"}
		"obsidian":
			return {"bar": "#6b4875", "div": "#423859", "norm_fg": "#d5cce0", "acc_fg": "#ffe4e8", "hi_fg": "#e06372", "dim_fg": "#726482"}
		_:
			return {"bar": "#806333", "div": "#364559", "norm_fg": "#d8e0e8", "acc_fg": "#fff2d6", "hi_fg": "#f0d38c", "dim_fg": "#6e7b8a"}


func apply_panel_material(p: Control, material: String, pad := 10) -> void:
	if p == null:
		return
	var key := _norm_mat(material)
	p.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	p.set_meta("ui_mat", key)
	p.add_theme_stylebox_override("panel", _panel_style(key, pad, true))


func apply_card_material(p: Control, material := "lacquer", pad_h := 8, pad_v := 7) -> void:
	if p == null:
		return
	var key := _norm_mat(material)
	p.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	p.set_meta("ui_mat", key)
	p.add_theme_stylebox_override("panel", _card_style(key, pad_h, pad_v))


func make_card(material := "lacquer", pad_h := 8, pad_v := 7) -> PanelContainer:
	var p := PanelContainer.new()
	apply_card_material(p, material, pad_h, pad_v)
	return p


func make_divider(material := "lacquer") -> ColorRect:
	var cols := _mat_accent_colors(material)
	var cr := ColorRect.new()
	cr.color = Color.html(str(cols["div"]))
	cr.custom_minimum_size = Vector2(0, 1)
	cr.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	return cr


func style_input(ctrl: Control, material := "lacquer") -> void:
	if ctrl == null:
		return
	var key := _norm_mat(material)
	var cols := _mat_accent_colors(key)
	ctrl.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	ctrl.set_meta("ui_mat", key)
	var sb := _card_style(key, 6, 4)
	ctrl.add_theme_stylebox_override("normal", sb)
	ctrl.add_theme_stylebox_override("hover", sb)
	ctrl.add_theme_stylebox_override("pressed", sb)
	ctrl.add_theme_stylebox_override("focus", _get_empty_sb())
	ctrl.add_theme_color_override("font_color", Color.html(str(cols["norm_fg"])))
	ctrl.add_theme_color_override("font_placeholder_color", Color.html(str(cols["dim_fg"])))


func clear_sprite_icon_cache() -> void:
	_sprite_icon_cache.clear()
	_sprite_icon_lru.clear()


func get_sprite_icon(sim: XianluSim, sprite_key: String, _tags: String = "") -> Texture2D:
	if sim == null or sprite_key == "":
		return null
	if _sprite_icon_cache.has(sprite_key):
		var old_i := _sprite_icon_lru.find(sprite_key)
		if old_i >= 0:
			_sprite_icon_lru.remove_at(old_i)
		_sprite_icon_lru.append(sprite_key)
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
	_sprite_icon_lru.append(sprite_key)
	while _sprite_icon_lru.size() > MAX_SPRITE_ICON_CACHE:
		var evict_k: String = _sprite_icon_lru.pop_front()
		_sprite_icon_cache.erase(evict_k)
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


func make_panel(pad := 8, accent := false, material := "lacquer") -> PanelContainer:
	var p := PanelContainer.new()
	p.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	p.add_theme_stylebox_override("panel", _panel_style(material, pad, accent))
	return p


func make_fixed_panel(pad := 8, accent := false, material := "lacquer") -> Panel:
	var p := Panel.new()
	p.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	p.add_theme_stylebox_override("panel", _panel_style(material, pad, accent))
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


func make_bar(fill_col: Color, h := 10, material := "lacquer") -> ProgressBar:
	var bar := ProgressBar.new()
	bar.show_percentage = false
	bar.custom_minimum_size = Vector2(0, h)
	var mat_key := _norm_mat(material)
	var bg: StyleBoxFlat
	if _bar_bg_cache.has(mat_key):
		bg = _bar_bg_cache[mat_key]
	else:
		var cols := _mat_accent_colors(mat_key)
		bg = StyleBoxFlat.new()
		bg.bg_color = Color(0.04, 0.06, 0.08, 0.96)
		bg.border_width_left = 1
		bg.border_width_right = 1
		bg.border_width_top = 1
		bg.border_width_bottom = 1
		bg.border_color = Color.html(str(cols["bar"]))
		_bar_bg_cache[mat_key] = bg
	var fill := StyleBoxFlat.new()
	fill.bg_color = fill_col
	fill.border_width_top = 1
	fill.border_color = fill_col.lightened(0.32)
	fill.border_width_bottom = 1
	bar.add_theme_stylebox_override("background", bg)
	bar.add_theme_stylebox_override("fill", fill)
	return bar


func style_button(b: Button, material := "lacquer", accent := false, font_size := -1) -> void:
	if b == null:
		return
	var key := _norm_mat(material)
	var cols := _mat_accent_colors(key)
	b.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	b.set_meta("ui_mat", key)
	if font_size > 0:
		b.add_theme_font_size_override("font_size", font_size)
	var fsz := b.get_theme_font_size("font_size")
	var pad_h := 8 if fsz <= 12 else 12
	var pad_v := 4 if fsz <= 12 else 6
	var norm_key := "btn_%s_%s" % [key, "accent" if accent else "normal"]
	var hov_key := "btn_%s_hover" % key
	var pre_key := "btn_%s_pressed" % key
	var dis_key := "btn_%s_normal" % key
	var acc_key := "btn_%s_accent" % key
	var pairs := [
		["normal", norm_key],
		["hover", hov_key],
		["pressed", acc_key if b.toggle_mode else pre_key],
		["disabled", dis_key],
	]
	if b.toggle_mode:
		pairs.append(["hover_pressed", acc_key])
	for pair in pairs:
		var tex_sb := _make_9slice(pair[1], 6.0, pad_h, pad_v)
		if tex_sb != null:
			b.add_theme_stylebox_override(pair[0], tex_sb)
		else:
			var sb := StyleBoxFlat.new()
			var bg := Color(0.54, 0.14, 0.16, 0.95) if accent else Color(0.10, 0.14, 0.20, 0.92)
			var border := Color.html(str(cols["bar"]))
			_apply_lacquer_style(sb, bg, border, pad_h, pad_v, 0, 2)
			b.add_theme_stylebox_override(pair[0], sb)
	b.add_theme_stylebox_override("focus", _get_empty_sb())
	b.add_theme_color_override("font_color", Color.html(str(cols["acc_fg"] if accent else cols["norm_fg"])))
	b.add_theme_color_override("font_hover_color", Color.html(str(cols["hi_fg"])))
	b.add_theme_color_override("font_pressed_color", Color.html(str(cols["acc_fg"])))
	b.add_theme_color_override("font_hover_pressed_color", Color.html(str(cols["acc_fg"])))
	b.add_theme_color_override("font_disabled_color", Color.html(str(cols["dim_fg"])))


func make_button(caption: String, font_size: int, accent := false, material := "lacquer") -> Button:
	var b := Button.new()
	b.text = caption
	style_button(b, material, accent, font_size)
	return b


func restyle_button(b: Button, bg: Color, panel: Color, hi: Color, text_col: Color, dim_col: Color, accent: bool, base_font := -1) -> void:
	if base_font > 0:
		b.add_theme_font_size_override("font_size", scaled_font(base_font))
	var mat := _norm_mat(str(b.get_meta("ui_mat", "lacquer")))
	if b.get_theme_stylebox("normal") is StyleBoxTexture:
		style_button(b, mat, accent)
		return
	b.add_theme_color_override("font_color", Color.html("#fff2d6") if accent else text_col)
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
	sc.scroll_deadzone = 12
	if sc.vertical_scroll_mode == ScrollContainer.SCROLL_MODE_DISABLED:
		sc.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	var vbar := sc.get_v_scroll_bar()
	if vbar != null:
		vbar.custom_minimum_size.x = maxf(vbar.custom_minimum_size.x, 12.0)
	_propagate_scroll_pass(sc)


func refresh_touch_scroll(sc: ScrollContainer) -> void:
	if sc == null:
		return
	_propagate_scroll_pass(sc)


func _propagate_scroll_pass(node: Node) -> void:
	for child in node.get_children():
		if child is ScrollContainer or child is LineEdit or child is TextEdit or child is OptionButton or child is HSlider or child is SpinBox:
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
