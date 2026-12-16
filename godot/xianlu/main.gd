extends Node2D
## Xianlu's Godot front-end.
## All rules live in `sim_core` and all UI/input state lives in `frontend` via `XianluSim`.
## This script renders tiles/sprites with the active biome's 32-color palette shader and
## forwards keyboard/mouse events.
##
## CLI args after `--`: `--seed=<n>`, `--biome=<id>`, `--mods=<dir>`, `--screenshot=<png>`,
## `--permadeath`, `--load`, `--profile`.

const TILE := 48
const REPEAT_DELAY := 0.28
const REPEAT_INTERVAL := 0.075

const DIR_KEYCODES := [
	KEY_W, KEY_UP, KEY_K, KEY_KP_8,
	KEY_S, KEY_DOWN, KEY_J, KEY_KP_2,
	KEY_A, KEY_LEFT, KEY_H, KEY_KP_4,
	KEY_D, KEY_RIGHT, KEY_L, KEY_KP_6,
	KEY_Q, KEY_Y, KEY_KP_7,
	KEY_E, KEY_U, KEY_KP_9,
	KEY_Z, KEY_B, KEY_KP_1,
	KEY_C, KEY_N, KEY_KP_3,
]

var sim: XianluSim
var mods_dir := ""
var palette := PackedColorArray()
var roles := {}
var index_textures := {}  # "key|tags" -> ImageTexture (or null)
var drawn_revision := -1
var tiles := PackedByteArray()
var visible_cells := PackedByteArray()
var map_size := Vector2i.ZERO
var entities: Array[Dictionary] = []
var overlays: Array[Dictionary] = []

var floor_tex: Texture2D
var wall_tex: Texture2D
var stairs_down_tex: Texture2D
var stairs_up_tex: Texture2D

var map_sprites: MapSpriteLayer
var map_overlay: MapOverlayLayer
var camera: Camera2D
var ui_layer: CanvasLayer

var top_panel: PanelContainer
var hud_label: Label
var help_label: Label
var info_label: Label

var bottom_panel: PanelContainer
var log_label: Label

var menu_panel: PanelContainer
var menu_box: VBoxContainer
var menu_rows: Array[PanelContainer] = []

var inv_panel: PanelContainer
var inv_box: VBoxContainer

var profile_panel: PanelContainer
var profile_frame: PanelContainer
var profile_portrait: TextureRect
var profile_no_portrait: Label
var profile_title: Label
var profile_lines_box: VBoxContainer
var profile_footer: Label

var end_panel: PanelContainer
var end_title: Label
var end_lines_box: VBoxContainer
var end_footer: Label

var modal_panel: PanelContainer
var modal_title: Label
var modal_lines_box: VBoxContainer
var modal_footer: Label

var shader_mat: ShaderMaterial
var screenshot_path := ""
var frames := 0
var held_dir_key := -1
var hold_timer := 0.0
var repeat_timer := 0.0
var zoom_steps := [0.5, 0.75, 1.0, 1.5, 2.0]
var zoom_idx := 2


class MapSpriteLayer extends Node2D:
	var main: Node2D
	func _draw() -> void:
		if main != null:
			main._draw_sprites(self)


class MapOverlayLayer extends Node2D:
	var main: Node2D
	func _draw() -> void:
		if main != null:
			main._draw_overlay(self)


func _ready() -> void:
	texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	var seed := int(Time.get_unix_time_from_system())
	var biome := ""
	var permadeath := false
	var load_save := false
	var open_profile := false

	var args := OS.get_cmdline_user_args()
	var idx := 0
	while idx < args.size():
		var arg := args[idx]
		if arg.begins_with("--seed="):
			seed = int(arg.trim_prefix("--seed="))
		elif arg == "--seed" and idx + 1 < args.size():
			idx += 1
			seed = int(args[idx])
		elif arg.begins_with("--biome="):
			biome = arg.trim_prefix("--biome=")
		elif arg == "--biome" and idx + 1 < args.size():
			idx += 1
			biome = args[idx]
		elif arg.begins_with("--mods="):
			mods_dir = arg.trim_prefix("--mods=")
		elif arg == "--mods" and idx + 1 < args.size():
			idx += 1
			mods_dir = args[idx]
		elif arg.begins_with("--screenshot="):
			screenshot_path = arg.trim_prefix("--screenshot=")
		elif arg == "--screenshot" and idx + 1 < args.size():
			idx += 1
			screenshot_path = args[idx]
		elif arg == "--permadeath":
			permadeath = true
		elif arg == "--load":
			load_save = true
		elif arg == "--profile":
			open_profile = true
		idx += 1

	if mods_dir == "":
		var res_root := ProjectSettings.globalize_path("res://")
		var packaged_mods := res_root.path_join("mods").simplify_path()
		var exe_mods := OS.get_executable_path().get_base_dir().path_join("mods").simplify_path()
		var dev_mods := res_root.path_join("../../mods").simplify_path()
		if DirAccess.dir_exists_absolute(packaged_mods.path_join("core")):
			mods_dir = packaged_mods
		elif DirAccess.dir_exists_absolute(exe_mods.path_join("core")):
			mods_dir = exe_mods
		else:
			mods_dir = dev_mods

	_build_layers_and_ui()

	sim = XianluSim.new()
	var err := sim.configure(mods_dir, seed, biome, permadeath, load_save, open_profile)
	if err != "":
		push_error("Could not start Xianlu (mods=%s): %s" % [mods_dir, err])
		hud_label.text = "Startup error: %s" % err
		return
	_refresh()


func _build_layers_and_ui() -> void:
	shader_mat = ShaderMaterial.new()
	shader_mat.shader = load("res://palette.gdshader")

	map_sprites = MapSpriteLayer.new()
	map_sprites.main = self
	map_sprites.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	map_sprites.material = shader_mat
	add_child(map_sprites)

	map_overlay = MapOverlayLayer.new()
	map_overlay.main = self
	map_overlay.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	add_child(map_overlay)

	camera = Camera2D.new()
	add_child(camera)

	ui_layer = CanvasLayer.new()
	add_child(ui_layer)

	# Top HUD bar
	top_panel = _make_panel()
	top_panel.anchor_right = 1.0
	top_panel.offset_left = 8
	top_panel.offset_top = 8
	top_panel.offset_right = -8
	ui_layer.add_child(top_panel)
	var top_vbox := VBoxContainer.new()
	top_vbox.add_theme_constant_override("separation", 2)
	top_panel.add_child(top_vbox)
	hud_label = _make_label(16)
	help_label = _make_label(13)
	info_label = _make_label(14)
	top_vbox.add_child(hud_label)
	top_vbox.add_child(help_label)
	top_vbox.add_child(info_label)

	# Bottom log bar
	bottom_panel = _make_panel()
	bottom_panel.anchor_top = 1.0
	bottom_panel.anchor_bottom = 1.0
	bottom_panel.anchor_right = 1.0
	bottom_panel.offset_left = 8
	bottom_panel.offset_top = -170
	bottom_panel.offset_right = -8
	bottom_panel.offset_bottom = -8
	ui_layer.add_child(bottom_panel)
	log_label = _make_label(14)
	bottom_panel.add_child(log_label)

	# Floating context menu
	menu_panel = _make_panel()
	menu_panel.visible = false
	ui_layer.add_child(menu_panel)
	menu_box = VBoxContainer.new()
	menu_box.add_theme_constant_override("separation", 0)
	menu_panel.add_child(menu_box)

	# Inventory panel
	inv_panel = _make_panel()
	inv_panel.visible = false
	ui_layer.add_child(inv_panel)
	inv_box = VBoxContainer.new()
	inv_box.add_theme_constant_override("separation", 0)
	inv_panel.add_child(inv_box)

	# Profile panel
	profile_panel = _make_panel()
	profile_panel.visible = false
	profile_panel.anchor_left = 0.10
	profile_panel.anchor_right = 0.90
	profile_panel.offset_top = 120
	ui_layer.add_child(profile_panel)
	var phbox := HBoxContainer.new()
	phbox.add_theme_constant_override("separation", 18)
	profile_panel.add_child(phbox)

	profile_frame = _make_panel()
	profile_frame.custom_minimum_size = Vector2(204, 204)
	profile_frame.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	phbox.add_child(profile_frame)
	var pcenter := CenterContainer.new()
	profile_frame.add_child(pcenter)
	profile_portrait = TextureRect.new()
	profile_portrait.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	profile_portrait.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	profile_portrait.custom_minimum_size = Vector2(192, 192)
	pcenter.add_child(profile_portrait)
	profile_no_portrait = _make_label(14)
	profile_no_portrait.text = "(no likeness)"
	pcenter.add_child(profile_no_portrait)

	var pvbox := VBoxContainer.new()
	pvbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	pvbox.add_theme_constant_override("separation", 4)
	phbox.add_child(pvbox)
	profile_title = _make_label(22)
	pvbox.add_child(profile_title)
	profile_lines_box = VBoxContainer.new()
	profile_lines_box.add_theme_constant_override("separation", 3)
	pvbox.add_child(profile_lines_box)
	profile_footer = _make_label(13)
	pvbox.add_child(profile_footer)

	# End screen overlay
	end_panel = _make_panel()
	end_panel.visible = false
	end_panel.anchor_left = 0.22
	end_panel.anchor_right = 0.78
	end_panel.anchor_top = 0.28
	ui_layer.add_child(end_panel)
	var evbox := VBoxContainer.new()
	evbox.alignment = BoxContainer.ALIGNMENT_CENTER
	evbox.add_theme_constant_override("separation", 8)
	end_panel.add_child(evbox)
	end_title = _make_label(28)
	end_title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	evbox.add_child(end_title)
	end_lines_box = VBoxContainer.new()
	end_lines_box.add_theme_constant_override("separation", 4)
	evbox.add_child(end_lines_box)
	end_footer = _make_label(14)
	end_footer.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	evbox.add_child(end_footer)

	# Generic modal panel (used by M3-M9 views)
	modal_panel = _make_panel()
	modal_panel.visible = false
	modal_panel.anchor_left = 0.14
	modal_panel.anchor_right = 0.86
	modal_panel.offset_top = 120
	ui_layer.add_child(modal_panel)
	var mvbox := VBoxContainer.new()
	mvbox.add_theme_constant_override("separation", 6)
	modal_panel.add_child(mvbox)
	modal_title = _make_label(22)
	mvbox.add_child(modal_title)
	modal_lines_box = VBoxContainer.new()
	modal_lines_box.add_theme_constant_override("separation", 3)
	mvbox.add_child(modal_lines_box)
	modal_footer = _make_label(13)
	mvbox.add_child(modal_footer)


func _make_panel(pad := 8) -> PanelContainer:
	var p := PanelContainer.new()
	var sb := StyleBoxFlat.new()
	sb.bg_color = Color(0.1, 0.1, 0.1, 0.9)
	sb.content_margin_left = pad
	sb.content_margin_right = pad
	sb.content_margin_top = pad
	sb.content_margin_bottom = pad
	p.add_theme_stylebox_override("panel", sb)
	return p


func _set_panel_bg(p: PanelContainer, col: Color) -> void:
	var sb := p.get_theme_stylebox("panel") as StyleBoxFlat
	if sb != null:
		sb.bg_color = col


func _make_label(size: int) -> Label:
	var l := Label.new()
	l.add_theme_font_size_override("font_size", size)
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return l


func _slot_color(slot: int) -> Color:
	if palette.is_empty():
		return Color.MAGENTA
	return palette[posmod(slot, palette.size())]


func _role(name: String) -> Color:
	return _slot_color(int(roles.get(name, 0)))


func _load_index_sprite(key: String, tags := "") -> Texture2D:
	if key == "":
		return null
	var cache_key := key + "|" + tags
	if index_textures.has(cache_key):
		return index_textures[cache_key]
	var d: Dictionary = sim.sprite_index_image(key, tags)
	var tex: Texture2D = null
	if d.has("rgba"):
		var img := Image.create_from_data(int(d.width), int(d.height), false, Image.FORMAT_RGBA8, d.rgba)
		if img != null:
			tex = ImageTexture.create_from_image(img)
	index_textures[cache_key] = tex
	return tex


func _first_index_sprite(keys: Array) -> Texture2D:
	for k in keys:
		var tex := _load_index_sprite(k)
		if tex != null:
			return tex
	return null


func _refresh() -> void:
	drawn_revision = sim.revision()
	palette = sim.palette()
	roles = sim.roles()
	shader_mat.set_shader_parameter("palette", palette)

	var biome := sim.biome_id()
	floor_tex = _first_index_sprite(["%s_floor" % biome, "floor"])
	wall_tex = _first_index_sprite(["%s_wall" % biome, "wall"])
	stairs_down_tex = _first_index_sprite(["%s_stairs_down" % biome, "stairs_down"])
	stairs_up_tex = _first_index_sprite(["%s_stairs_up" % biome, "stairs_up"])
	RenderingServer.set_default_clear_color(_role("ui_background"))

	map_size = sim.map_size()
	tiles = sim.tiles()
	visible_cells = sim.visibility()
	entities = sim.entities()
	overlays = sim.overlays()
	var pp := sim.player_pos()
	camera.position = Vector2(pp.x * TILE + TILE / 2.0, pp.y * TILE + TILE / 2.0)

	var text_col := _role("ui_text")
	var dim_col := _role("ui_text_dim")
	var hi_col := _role("ui_highlight")
	var danger_col := _role("ui_danger")
	var panel_col := _role("ui_panel")
	panel_col.a = 0.88
	var bg_col := _role("ui_background")

	_set_panel_bg(top_panel, panel_col)
	_set_panel_bg(bottom_panel, panel_col)

	var h: Dictionary = sim.hud()
	hud_label.text = str(h.get("status", ""))
	hud_label.add_theme_color_override("font_color", danger_col if bool(h.get("status_danger", false)) else text_col)
	help_label.text = str(h.get("help", ""))
	help_label.add_theme_color_override("font_color", dim_col)
	var info_str := str(h.get("info", ""))
	info_label.visible = info_str != ""
	info_label.text = info_str
	info_label.add_theme_color_override("font_color", hi_col)

	var log_arr: PackedStringArray = h.get("log_lines", PackedStringArray())
	log_label.text = "\n".join(log_arr)
	log_label.add_theme_color_override("font_color", text_col)

	_refresh_menu(bg_col, panel_col, text_col, dim_col)
	_refresh_inventory(bg_col)
	_refresh_profile(bg_col, panel_col, hi_col, dim_col)
	_refresh_end_screen(bg_col, text_col, dim_col)
	_refresh_modal(bg_col, hi_col, dim_col)

	map_sprites.queue_redraw()
	map_overlay.queue_redraw()


func _refresh_menu(bg_col: Color, panel_col: Color, text_col: Color, dim_col: Color) -> void:
	var m: Dictionary = sim.menu()
	if not m.has("rows"):
		menu_panel.visible = false
		return
	menu_panel.visible = true
	menu_panel.position = Vector2(float(m.x), float(m.y))
	menu_panel.custom_minimum_size = Vector2(float(m.width), 0)
	_set_panel_bg(menu_panel, bg_col)

	for ch in menu_box.get_children():
		menu_box.remove_child(ch)
		ch.queue_free()
	menu_rows.clear()

	for r in m.rows:
		var row_panel := _make_panel(4)
		row_panel.custom_minimum_size = Vector2(float(m.width) - 12.0, float(m.row_height))
		_set_panel_bg(row_panel, panel_col if bool(r.hovered) else Color(0, 0, 0, 0))
		var lbl := _make_label(14)
		lbl.text = str(r.label)
		lbl.add_theme_color_override("font_color", text_col)
		row_panel.add_child(lbl)
		menu_box.add_child(row_panel)
		menu_rows.append(row_panel)

	if m.has("footer"):
		var footer_lbl := _make_label(12)
		footer_lbl.text = str(m.footer)
		footer_lbl.add_theme_color_override("font_color", dim_col)
		menu_box.add_child(footer_lbl)


func _refresh_inventory(bg_col: Color) -> void:
	var vp := get_viewport_rect().size
	var inv: Dictionary = sim.inventory_panel(vp.x, vp.y)
	if not inv.has("rows"):
		inv_panel.visible = false
		return
	inv_panel.visible = true
	inv_panel.position = Vector2(float(inv.x), float(inv.y))
	inv_panel.custom_minimum_size = Vector2(float(inv.width), 0)
	_set_panel_bg(inv_panel, bg_col)
	for ch in inv_box.get_children():
		inv_box.remove_child(ch)
		ch.queue_free()
	for r in inv.rows:
		var lbl := _make_label(14)
		lbl.custom_minimum_size = Vector2(float(inv.width) - 16.0, float(inv.row_height))
		lbl.text = str(r.label)
		lbl.add_theme_color_override("font_color", _slot_color(int(r.slot)))
		inv_box.add_child(lbl)


func _refresh_profile(bg_col: Color, panel_col: Color, hi_col: Color, dim_col: Color) -> void:
	var p: Dictionary = sim.profile_panel()
	if not p.has("title"):
		profile_panel.visible = false
		return
	profile_panel.visible = true
	_set_panel_bg(profile_panel, bg_col)
	_set_panel_bg(profile_frame, panel_col)
	profile_title.text = str(p.title)
	profile_title.add_theme_color_override("font_color", hi_col)

	var psize := int(p.get("portrait_size", 0))
	var rgba: PackedByteArray = p.get("portrait_rgba", PackedByteArray())
	if psize > 0 and rgba.size() == psize * psize * 4:
		var img := Image.create_from_data(psize, psize, false, Image.FORMAT_RGBA8, rgba)
		profile_portrait.texture = ImageTexture.create_from_image(img)
		profile_portrait.visible = true
		profile_no_portrait.visible = false
	else:
		profile_portrait.texture = null
		profile_portrait.visible = false
		profile_no_portrait.visible = true
		profile_no_portrait.add_theme_color_override("font_color", dim_col)

	for ch in profile_lines_box.get_children():
		profile_lines_box.remove_child(ch)
		ch.queue_free()
	for r in p.lines:
		var lbl := _make_label(14)
		lbl.text = str(r.text)
		lbl.add_theme_color_override("font_color", _slot_color(int(r.slot)))
		profile_lines_box.add_child(lbl)
	profile_footer.text = str(p.get("footer", ""))
	profile_footer.add_theme_color_override("font_color", dim_col)


func _refresh_end_screen(bg_col: Color, text_col: Color, dim_col: Color) -> void:
	var e: Dictionary = sim.end_screen()
	if not e.has("title"):
		end_panel.visible = false
		return
	end_panel.visible = true
	_set_panel_bg(end_panel, bg_col)
	end_title.text = str(e.title)
	end_title.add_theme_color_override("font_color", _slot_color(int(e.title_slot)))
	for ch in end_lines_box.get_children():
		end_lines_box.remove_child(ch)
		ch.queue_free()
	for line in e.lines:
		var lbl := _make_label(16)
		lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		lbl.text = line
		lbl.add_theme_color_override("font_color", text_col)
		end_lines_box.add_child(lbl)
	end_footer.text = str(e.footer)
	end_footer.add_theme_color_override("font_color", dim_col)


func _refresh_modal(bg_col: Color, hi_col: Color, dim_col: Color) -> void:
	var m: Dictionary = sim.modal_panel()
	if not m.has("title"):
		modal_panel.visible = false
		return
	modal_panel.visible = true
	_set_panel_bg(modal_panel, bg_col)
	modal_title.text = str(m.title)
	modal_title.add_theme_color_override("font_color", hi_col)
	for ch in modal_lines_box.get_children():
		modal_lines_box.remove_child(ch)
		ch.queue_free()
	for r in m.lines:
		var lbl := _make_label(14)
		lbl.text = str(r.text)
		lbl.add_theme_color_override("font_color", _slot_color(int(r.slot)))
		modal_lines_box.add_child(lbl)
	modal_footer.text = str(m.get("footer", ""))
	modal_footer.add_theme_color_override("font_color", dim_col)


func _process(delta: float) -> void:
	if sim == null:
		return
	# Movement auto-repeat while a direction key stays held and no modal blocks it.
	if held_dir_key != -1 and not sim.blocks_movement_repeat():
		if Input.is_key_pressed(held_dir_key):
			hold_timer += delta
			if hold_timer >= REPEAT_DELAY:
				repeat_timer += delta
				if repeat_timer >= REPEAT_INTERVAL:
					repeat_timer = 0.0
					sim.key_input(held_dir_key, Input.is_key_pressed(KEY_SHIFT))
		else:
			held_dir_key = -1
			hold_timer = 0.0
			repeat_timer = 0.0
	else:
		held_dir_key = -1
		hold_timer = 0.0
		repeat_timer = 0.0

	if sim.revision() != drawn_revision:
		_refresh()

	if screenshot_path != "":
		frames += 1
		if frames == 20:
			await RenderingServer.frame_post_draw
			get_viewport().get_texture().get_image().save_png(screenshot_path)
			get_tree().quit()


func _draw_sprites(canvas: CanvasItem) -> void:
	if map_size == Vector2i.ZERO:
		return
	for y in map_size.y:
		for x in map_size.x:
			var i := y * map_size.x + x
			var code := tiles[i]
			if code == 0 or visible_cells[i] != 1:
				continue
			var rect := Rect2(x * TILE, y * TILE, TILE, TILE)
			var is_wall := code == 2
			var tex: Texture2D = wall_tex if is_wall else floor_tex
			if tex != null:
				canvas.draw_texture_rect(tex, rect, false)
			if code == 3 or code == 4:
				var stairs: Texture2D = stairs_down_tex if code == 3 else stairs_up_tex
				if stairs != null:
					canvas.draw_texture_rect(stairs, rect, false)
	for pass_creatures in [false, true]:
		for e in entities:
			if bool(e.is_creature) != pass_creatures or bool(e.dead):
				continue
			var tex := _load_index_sprite(str(e.sprite), str(e.get("tags", "")))
			if tex != null:
				var rect := Rect2(int(e.x) * TILE, int(e.y) * TILE, TILE, TILE)
				canvas.draw_texture_rect(tex, rect, false)


func _draw_overlay(canvas: CanvasItem) -> void:
	if map_size == Vector2i.ZERO:
		return
	var font := ThemeDB.fallback_font
	for y in map_size.y:
		for x in map_size.x:
			var i := y * map_size.x + x
			var code := tiles[i]
			if code == 0:
				continue
			var seen := visible_cells[i] == 1
			var rect := Rect2(x * TILE, y * TILE, TILE, TILE)
			var is_wall := code == 2
			var has_tex := seen and ((wall_tex if is_wall else floor_tex) != null)
			if not has_tex:
				var role := "wall" if is_wall else "floor"
				if not seen:
					role += "_remembered"
				elif not is_wall and (x * 7 + y * 13 + x * y) % 9 == 0:
					role = "floor_alt"
				canvas.draw_rect(rect, _role(role))
			if code == 3 or code == 4:
				var stairs: Texture2D = stairs_down_tex if code == 3 else stairs_up_tex
				if not (seen and stairs != null):
					var glyph := ">" if code == 3 else "<"
					var col := _role("stairs_down") if seen else _role("ui_text_dim")
					canvas.draw_string(font, rect.position + Vector2(TILE * 0.25, TILE * 0.75), glyph, HORIZONTAL_ALIGNMENT_LEFT, -1, int(TILE * 0.72), col)

	for o in overlays:
		var orect := Rect2(int(o.x) * TILE, int(o.y) * TILE, TILE, TILE)
		var ocol := _slot_color(int(o.palette_index))
		var ofill := ocol
		ofill.a = 0.22
		canvas.draw_rect(orect, ofill, true)
		canvas.draw_string(font, orect.position + Vector2(TILE * 0.14, TILE * 0.42), str(o.glyph), HORIZONTAL_ALIGNMENT_LEFT, -1, int(TILE * 0.42), ocol)

	for pass_creatures in [false, true]:
		for e in entities:
			if bool(e.is_creature) != pass_creatures:
				continue
			var tex := _load_index_sprite(str(e.sprite), str(e.get("tags", ""))) if not bool(e.dead) else null
			if tex == null:
				var rect := Rect2(int(e.x) * TILE, int(e.y) * TILE, TILE, TILE)
				var glyph: String = "%" if bool(e.dead) else str(e.glyph)
				var col := _role("ui_danger") if bool(e.dead) else _slot_color(int(e.palette_index))
				canvas.draw_string(font, rect.position + Vector2(TILE * 0.25, TILE * 0.75), glyph, HORIZONTAL_ALIGNMENT_LEFT, -1, int(TILE * 0.72), col)

	var c: Dictionary = sim.cursor()
	if c.has("x"):
		var crect := Rect2(int(c.x) * TILE, int(c.y) * TILE, TILE, TILE)
		var col := _slot_color(int(c.slot))
		var fill := col
		fill.a = 0.25
		canvas.draw_rect(crect, fill, true)
		canvas.draw_rect(crect, col, false, 2.0)


func _world_tile_under_mouse() -> Vector2i:
	return Vector2i((get_global_mouse_position() / TILE).floor())


func _apply_zoom(delta_step: int) -> void:
	zoom_idx = clampi(zoom_idx + delta_step, 0, zoom_steps.size() - 1)
	var z: float = zoom_steps[zoom_idx]
	camera.zoom = Vector2(z, z)


func _unhandled_input(event: InputEvent) -> void:
	if sim == null:
		return
	var vp := get_viewport().get_visible_rect().size
	if event is InputEventMouseMotion:
		var m := get_viewport().get_mouse_position()
		var t := _world_tile_under_mouse()
		sim.mouse_move(m.x, m.y, t.x, t.y)
		return
	if event is InputEventMouseButton and event.pressed:
		var m := get_viewport().get_mouse_position()
		if event.button_index == MOUSE_BUTTON_WHEEL_UP:
			if not sim.mouse_wheel(1.0, m.x, m.y):
				_apply_zoom(1)
			return
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
			if not sim.mouse_wheel(-1.0, m.x, m.y):
				_apply_zoom(-1)
			return
		elif event.button_index == MOUSE_BUTTON_LEFT or event.button_index == MOUSE_BUTTON_RIGHT:
			var t := _world_tile_under_mouse()
			sim.mouse_click(event.button_index == MOUSE_BUTTON_LEFT, m.x, m.y, t.x, t.y, vp.x, vp.y)
			return

	if event is InputEventKey:
		if not event.pressed:
			if int(event.keycode) == held_dir_key:
				held_dir_key = -1
			return
		if event.echo:
			return
		var key: int = event.keycode
		if key == KEY_MINUS or key == KEY_KP_SUBTRACT:
			_apply_zoom(-1)
			return
		elif key == KEY_EQUAL or key == KEY_KP_ADD:
			_apply_zoom(1)
			return
		if DIR_KEYCODES.has(key):
			held_dir_key = key
			hold_timer = 0.0
			repeat_timer = 0.0
		sim.key_input(key, event.shift_pressed)
