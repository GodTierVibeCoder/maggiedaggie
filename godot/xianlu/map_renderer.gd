extends Node2D
## Camera-culled, texture-batched 2D tile, sprite, surface overlay, and health-bar renderer.

const TILE := 48
const ZOOM_STEPS := [0.5, 0.75, 1.0, 1.5, 2.0]

var theme
var sim: XianluSim
var playing := false
var show_health_bars := true
var zoom_idx := 2

var camera: Camera2D
var shader_mat: ShaderMaterial
var terrain_layer: MapTerrainLayer
var sprites_layer: MapSpriteLayer
var overlay_layer: MapOverlayLayer

var index_textures := {}  # "key|tags" -> ImageTexture (or null)
var ow_terrain_textures := {}  # 10..19 -> Texture2D
var floor_tex: Texture2D
var wall_tex: Texture2D
var stairs_down_tex: Texture2D
var stairs_up_tex: Texture2D
var corpse_tex: Texture2D

var map_size := Vector2i.ZERO
var tiles := PackedByteArray()
var visible_cells := PackedByteArray()
var entities: Array[Dictionary] = []
var entity_textures: Array[Texture2D] = []
var overlays: Array[Dictionary] = []
var cursor_dict := {}


class MapTerrainLayer extends Node2D:
	var owner_renderer: Node2D
	func _draw() -> void:
		if owner_renderer != null:
			owner_renderer._draw_terrain_fallback(self)


class MapSpriteLayer extends Node2D:
	var owner_renderer: Node2D
	func _draw() -> void:
		if owner_renderer != null:
			owner_renderer._draw_sprites(self)


class MapOverlayLayer extends Node2D:
	var owner_renderer: Node2D
	func _draw() -> void:
		if owner_renderer != null:
			owner_renderer._draw_overlay(self)


func setup(p_theme) -> void:
	theme = p_theme
	shader_mat = ShaderMaterial.new()
	shader_mat.shader = load("res://palette.gdshader")

	terrain_layer = MapTerrainLayer.new()
	terrain_layer.owner_renderer = self
	terrain_layer.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	add_child(terrain_layer)

	sprites_layer = MapSpriteLayer.new()
	sprites_layer.owner_renderer = self
	sprites_layer.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	sprites_layer.material = shader_mat
	add_child(sprites_layer)

	overlay_layer = MapOverlayLayer.new()
	overlay_layer.owner_renderer = self
	overlay_layer.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	add_child(overlay_layer)

	camera = Camera2D.new()
	add_child(camera)


func set_playing(vis: bool) -> void:
	playing = vis
	terrain_layer.visible = vis
	sprites_layer.visible = vis
	overlay_layer.visible = vis


func set_palette(pal: PackedColorArray) -> void:
	shader_mat.set_shader_parameter("palette", pal)


func set_zoom_index(idx: int, redraw := true) -> void:
	zoom_idx = clampi(idx, 0, ZOOM_STEPS.size() - 1)
	var z: float = ZOOM_STEPS[zoom_idx]
	if camera != null:
		camera.zoom = Vector2(z, z)
	if redraw and playing:
		terrain_layer.queue_redraw()
		sprites_layer.queue_redraw()
		overlay_layer.queue_redraw()


func step_zoom(delta_step: int) -> void:
	set_zoom_index(zoom_idx + delta_step, true)


func update_biome_textures(biome: String) -> void:
	floor_tex = _first_index_sprite(["%s_floor" % biome, "floor"])
	wall_tex = _first_index_sprite(["%s_wall" % biome, "wall"])
	stairs_down_tex = _first_index_sprite(["%s_stairs_down" % biome, "stairs_down"])
	stairs_up_tex = _first_index_sprite(["%s_stairs_up" % biome, "stairs_up"])
	corpse_tex = _load_index_sprite("corpse")
	ow_terrain_textures = {
		10: _load_index_sprite("ow_plains"),
		11: _load_index_sprite("ow_bamboo_forest"),
		12: _load_index_sprite("ow_spirit_marsh"),
		13: _load_index_sprite("ow_river"),
		14: _load_index_sprite("ow_deep_water"),
		15: _load_index_sprite("ow_hills"),
		16: _load_index_sprite("ow_high_peaks"),
		17: _load_index_sprite("ow_snow_peaks"),
		18: _load_index_sprite("ow_spirit_valley"),
		19: _load_index_sprite("ow_road"),
	}


func update_world_data() -> void:
	map_size = sim.map_size()
	tiles = sim.tiles()
	visible_cells = sim.visibility()
	entities = sim.entities()
	entity_textures.resize(entities.size())
	for i in entities.size():
		var e: Dictionary = entities[i]
		if bool(e.dead):
			entity_textures[i] = null
		else:
			entity_textures[i] = _load_index_sprite(str(e.sprite), str(e.get("tags", "")))
	overlays = sim.overlays()
	var pp := sim.player_pos()
	camera.position = Vector2(pp.x * TILE + TILE / 2.0, pp.y * TILE + TILE / 2.0)


func update_cursor_and_redraw(sim_changed: bool) -> void:
	cursor_dict = sim.cursor()
	if sim_changed:
		terrain_layer.queue_redraw()
		sprites_layer.queue_redraw()
	overlay_layer.queue_redraw()


func redraw_overlay() -> void:
	if overlay_layer != null:
		overlay_layer.queue_redraw()


func world_tile_under_mouse() -> Vector2i:
	return Vector2i((get_global_mouse_position() / TILE).floor())


func _load_index_sprite(key: String, tags := "") -> Texture2D:
	if key == "" or sim == null:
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


func _visible_tile_bounds() -> Rect2i:
	if map_size == Vector2i.ZERO:
		return Rect2i()
	var vp := get_viewport_rect().size
	var z := maxf(camera.zoom.x, 0.1)
	var half := (vp * 0.5) / z
	var tl := camera.position - half
	var br := camera.position + half
	var x0 := clampi(int(floor(tl.x / TILE)) - 1, 0, map_size.x)
	var y0 := clampi(int(floor(tl.y / TILE)) - 1, 0, map_size.y)
	var x1 := clampi(int(ceil(br.x / TILE)) + 1, 0, map_size.x)
	var y1 := clampi(int(ceil(br.y / TILE)) + 1, 0, map_size.y)
	return Rect2i(x0, y0, maxi(0, x1 - x0), maxi(0, y1 - y0))


func _draw_terrain_fallback(canvas: CanvasItem) -> void:
	if map_size == Vector2i.ZERO or not playing:
		return
	var has_floor_tex := floor_tex != null
	var has_wall_tex := wall_tex != null
	if has_floor_tex and has_wall_tex:
		return
	var b := _visible_tile_bounds()
	var c_wall: Color = theme.role("wall")
	var c_wall_rem: Color = theme.role("wall_remembered")
	var c_floor: Color = theme.role("floor")
	var c_floor_alt: Color = theme.role("floor_alt")
	var c_floor_rem: Color = theme.role("floor_remembered")
	var fog_mod := Color(0.5, 0.5, 0.5, 1.0)
	for y in range(b.position.y, b.end.y):
		var row_off := y * map_size.x
		for x in range(b.position.x, b.end.x):
			var i := row_off + x
			var code := tiles[i]
			if code == 0:
				continue
			if code >= 10 and code <= 19:
				if ow_terrain_textures.get(code) != null:
					continue
			var is_wall := code == 2
			if has_wall_tex if is_wall else has_floor_tex:
				continue
			var seen := visible_cells[i] == 1
			var rect := Rect2(x * TILE, y * TILE, TILE, TILE)
			var col: Color
			if is_wall:
				col = c_wall if seen else c_wall_rem
			elif not seen:
				col = c_floor_rem
			elif (x * 7 + y * 13 + x * y) % 9 == 0:
				col = c_floor_alt
			else:
				col = c_floor
			canvas.draw_rect(rect, col)


func _draw_sprites(canvas: CanvasItem) -> void:
	if map_size == Vector2i.ZERO or not playing:
		return
	var b := _visible_tile_bounds()
	var floor_rects: Array[Rect2] = []
	var floor_dim_rects: Array[Rect2] = []
	var wall_rects: Array[Rect2] = []
	var wall_dim_rects: Array[Rect2] = []
	var sd_rects: Array[Rect2] = []
	var sd_dim_rects: Array[Rect2] = []
	var su_rects: Array[Rect2] = []
	var su_dim_rects: Array[Rect2] = []

	var fog_mod := Color(0.5, 0.5, 0.5, 1.0)
	for y in range(b.position.y, b.end.y):
		var row_off := y * map_size.x
		for x in range(b.position.x, b.end.x):
			var i := row_off + x
			var code := tiles[i]
			if code == 0:
				continue
			var seen := visible_cells[i] == 1
			var rect := Rect2(x * TILE, y * TILE, TILE, TILE)
			if code >= 10 and code <= 19:
				var otex: Texture2D = ow_terrain_textures.get(code)
				if otex != null:
					canvas.draw_texture_rect(otex, rect, false, Color.WHITE if seen else fog_mod)
					continue
			if code == 2:
				if wall_tex != null:
					if seen:
						wall_rects.append(rect)
					else:
						wall_dim_rects.append(rect)
			else:
				if floor_tex != null:
					if seen:
						floor_rects.append(rect)
					else:
						floor_dim_rects.append(rect)
				if code == 3 and stairs_down_tex != null:
					if seen:
						sd_rects.append(rect)
					else:
						sd_dim_rects.append(rect)
				elif code == 4 and stairs_up_tex != null:
					if seen:
						su_rects.append(rect)
					else:
						su_dim_rects.append(rect)

	if floor_tex != null:
		for r in floor_dim_rects:
			canvas.draw_texture_rect(floor_tex, r, false, fog_mod)
		for r in floor_rects:
			canvas.draw_texture_rect(floor_tex, r, false, Color.WHITE)
	if wall_tex != null:
		for r in wall_dim_rects:
			canvas.draw_texture_rect(wall_tex, r, false, fog_mod)
		for r in wall_rects:
			canvas.draw_texture_rect(wall_tex, r, false, Color.WHITE)
	if stairs_down_tex != null:
		for r in sd_dim_rects:
			canvas.draw_texture_rect(stairs_down_tex, r, false, fog_mod)
		for r in sd_rects:
			canvas.draw_texture_rect(stairs_down_tex, r, false, Color.WHITE)
	if stairs_up_tex != null:
		for r in su_dim_rects:
			canvas.draw_texture_rect(stairs_up_tex, r, false, fog_mod)
		for r in su_rects:
			canvas.draw_texture_rect(stairs_up_tex, r, false, Color.WHITE)

	for o in overlays:
		var sp_key := str(o.get("sprite", ""))
		if sp_key == "":
			continue
		var ox := int(o.x)
		var oy := int(o.y)
		if ox < b.position.x or ox >= b.end.x or oy < b.position.y or oy >= b.end.y:
			continue
		var otex := _load_index_sprite(sp_key)
		if otex != null:
			var oseen := visible_cells[oy * map_size.x + ox] == 1
			canvas.draw_texture_rect(otex, Rect2(ox * TILE, oy * TILE, TILE, TILE), false, Color.WHITE if oseen else fog_mod)

	for i in entities.size():
		var e: Dictionary = entities[i]
		if not bool(e.dead) or corpse_tex == null:
			continue
		var ex := int(e.x)
		var ey := int(e.y)
		if ex < b.position.x or ex >= b.end.x or ey < b.position.y or ey >= b.end.y:
			continue
		canvas.draw_texture_rect(corpse_tex, Rect2(ex * TILE, ey * TILE, TILE, TILE), false, Color.WHITE)

	for pass_creatures in [false, true]:
		for i in entities.size():
			var e: Dictionary = entities[i]
			if bool(e.is_creature) != pass_creatures or bool(e.dead):
				continue
			var tex := entity_textures[i]
			if tex == null:
				continue
			var ex := int(e.x)
			var ey := int(e.y)
			if ex < b.position.x or ex >= b.end.x or ey < b.position.y or ey >= b.end.y:
				continue
			canvas.draw_texture_rect(tex, Rect2(ex * TILE, ey * TILE, TILE, TILE), false, Color.WHITE)


func _draw_overlay(canvas: CanvasItem) -> void:
	if map_size == Vector2i.ZERO or not playing:
		return
	var b := _visible_tile_bounds()
	var font := ThemeDB.fallback_font
	var c_stairs: Color = theme.role("stairs_down")
	var dim_col: Color = theme.role("ui_text_dim")
	var hi_col: Color = theme.role("ui_highlight")
	var danger_col: Color = theme.role("ui_danger")
	var has_sd_tex := stairs_down_tex != null
	var has_su_tex := stairs_up_tex != null

	var fog_mod := Color(0.5, 0.5, 0.5, 1.0)
	for y in range(b.position.y, b.end.y):
		var row_off := y * map_size.x
		for x in range(b.position.x, b.end.x):
			var i := row_off + x
			var code := tiles[i]
			if code != 3 and code != 4:
				continue
			var has_stair_tex := has_sd_tex if code == 3 else has_su_tex
			if not has_stair_tex:
				var seen := visible_cells[i] == 1
				var rect := Rect2(x * TILE, y * TILE, TILE, TILE)
				var glyph := ">" if code == 3 else "<"
				var scol := c_stairs if seen else dim_col
				canvas.draw_string(font, rect.position + Vector2(TILE * 0.25, TILE * 0.75), glyph, HORIZONTAL_ALIGNMENT_LEFT, -1, int(TILE * 0.72), scol)

	for o in overlays:
		var ox := int(o.x)
		var oy := int(o.y)
		if ox < b.position.x or ox >= b.end.x or oy < b.position.y or oy >= b.end.y:
			continue
		var sp_key := str(o.get("sprite", ""))
		var has_sp := sp_key != "" and _load_index_sprite(sp_key) != null
		if not has_sp:
			var orect := Rect2(ox * TILE, oy * TILE, TILE, TILE)
			var ocol: Color = theme.slot_color(int(o.palette_index))
			var ofill := ocol
			ofill.a = 0.22
			canvas.draw_rect(orect, ofill, true)
			canvas.draw_string(font, orect.position + Vector2(TILE * 0.14, TILE * 0.42), str(o.glyph), HORIZONTAL_ALIGNMENT_LEFT, -1, int(TILE * 0.42), ocol)
		var btext := str(o.get("banner", ""))
		if btext != "" and camera.zoom.x >= 0.75:
			var tsz := font.get_string_size(btext, HORIZONTAL_ALIGNMENT_LEFT, -1, 11)
			var bw := tsz.x + 8.0
			var bx := (ox + 0.5) * TILE - bw * 0.5
			var by := (oy + 1.0) * TILE + 1.0
			canvas.draw_rect(Rect2(bx, by, bw, 15.0), Color(0.04, 0.04, 0.08, 0.80), true)
			canvas.draw_rect(Rect2(bx, by, bw, 15.0), Color(hi_col.r, hi_col.g, hi_col.b, 0.55), false, 1.0)
			canvas.draw_string(font, Vector2(bx + 4.0, by + 11.5), btext, HORIZONTAL_ALIGNMENT_LEFT, -1, 11, hi_col)

	for pass_creatures in [false, true]:
		for i in entities.size():
			var e: Dictionary = entities[i]
			if bool(e.is_creature) != pass_creatures:
				continue
			var ex := int(e.x)
			var ey := int(e.y)
			if ex < b.position.x or ex >= b.end.x or ey < b.position.y or ey >= b.end.y:
				continue
			var is_dead := bool(e.dead)
			var tex := corpse_tex if is_dead else entity_textures[i]
			if tex == null:
				var rect := Rect2(ex * TILE, ey * TILE, TILE, TILE)
				var glyph := "%" if is_dead else str(e.glyph)
				var col: Color = danger_col if is_dead else theme.slot_color(int(e.palette_index))
				canvas.draw_string(font, rect.position + Vector2(TILE * 0.25, TILE * 0.75), glyph, HORIZONTAL_ALIGNMENT_LEFT, -1, int(TILE * 0.72), col)
			if show_health_bars and bool(e.is_creature) and not bool(e.dead):
				var hp := int(e.get("hp", -1))
				var max_hp := int(e.get("max_hp", -1))
				if max_hp > 0 and hp >= 0 and hp < max_hp:
					var ratio := clampf(float(hp) / float(max_hp), 0.0, 1.0)
					var bar_w := float(TILE - 12)
					var bx := ex * TILE + 6.0
					var by := ey * TILE + float(TILE) - 5.0
					canvas.draw_rect(Rect2(bx, by, bar_w, 3.0), Color(0, 0, 0, 0.75), true)
					var fill_col := danger_col if bool(e.get("hostile", false)) else hi_col
					canvas.draw_rect(Rect2(bx, by, bar_w * ratio, 3.0), fill_col, true)

	if cursor_dict.has("x"):
		var crect := Rect2(int(cursor_dict.x) * TILE, int(cursor_dict.y) * TILE, TILE, TILE)
		var col: Color = theme.slot_color(int(cursor_dict.slot))
		var fill := col
		fill.a = 0.25
		canvas.draw_rect(crect, fill, true)
		canvas.draw_rect(crect, col, false, 2.0)
