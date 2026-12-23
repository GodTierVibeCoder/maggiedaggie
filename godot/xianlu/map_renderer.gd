extends Node2D
## Camera-culled, texture-batched 2.5D tile, Y-sorted 48x48/48x72/96x96 sprite, shadow & combat VFX renderer.

const TILE := 48
const ZOOM_STEPS := [0.5, 0.75, 1.0, 1.5, 2.0]

var theme
var sim: XianluSim
var playing := false
var show_health_bars := true
var show_tile_grid := false
var show_combat_flash := true
var npc_role_label_mode := 1  # 0=Hover/Look only, 1=Nearby (<=7 tiles)+Alt, 2=Always
var hide_overhead_professions := false
var hovered_tile := Vector2i(-999, -999)
var zoom_idx := 2
var _role_badge_cache := {}

var camera: Camera2D
var shader_mat: ShaderMaterial
var terrain_layer: MapTerrainLayer
var tile_layer: MapTileLayer
var sprites_layer: MapSpriteLayer
var overlay_layer: MapOverlayLayer

var index_textures := {}  # "key|tags" -> ImageTexture (or null)
var ow_terrain_textures := {}  # 10..19 -> Texture2D
var arch_tile_textures := {}  # 20..27 -> Texture2D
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
var targeting_dict := {}
var tutorial_target := {}
var pending_tap_tile := {}
var architect_preview_tile := Vector2i(-1, -1)
var architect_preview_valid := false
var long_press_preview := {}
var pursuit_path := PackedVector2Array()

var camera_pan_offset := Vector2.ZERO
var _player_world_pos := Vector2.ZERO
var _player_tile_pos := Vector2i(-999, -999)

var prev_hp := {}
var combat_vfx: Array[Dictionary] = []
var floating_texts: Array[Dictionary] = []
var _idle_accum := 0.0
var _pulse_accum := 0.0


class MapTerrainLayer extends Node2D:
	var owner_renderer: Node2D
	func _draw() -> void:
		if owner_renderer != null:
			owner_renderer._draw_terrain_fallback(self)


class MapTileLayer extends Node2D:
	var owner_renderer: Node2D
	func _draw() -> void:
		if owner_renderer != null:
			owner_renderer._draw_tiles(self)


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

	tile_layer = MapTileLayer.new()
	tile_layer.owner_renderer = self
	tile_layer.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	tile_layer.material = shader_mat
	add_child(tile_layer)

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


func _process(delta: float) -> void:
	if not playing:
		return
	var now := Time.get_ticks_msec()
	if not combat_vfx.is_empty() or not floating_texts.is_empty():
		var kept: Array[Dictionary] = []
		for v in combat_vfx:
			if now - int(v.start_ms) <= 320:
				kept.append(v)
		var had_vfx := not combat_vfx.is_empty()
		combat_vfx = kept
		overlay_layer.queue_redraw()
		if had_vfx:
			sprites_layer.queue_redraw()
		return
	_idle_accum += delta
	var has_telegraph := false
	for ov in overlays:
		if str(ov.get("glyph", "")) == "!" and int(ov.get("palette_index", 0)) in [27, 29]:
			has_telegraph = true
			break
	if has_telegraph or bool(tutorial_target.get("active", false)) or bool(pending_tap_tile.get("active", false)) or bool(long_press_preview.get("active", false)) or bool(targeting_dict.get("active", false)):
		_pulse_accum += delta
		if _pulse_accum >= 0.05:
			_pulse_accum = 0.0
			overlay_layer.queue_redraw()
	if _idle_accum >= 0.18:
		_idle_accum = 0.0
		sprites_layer.queue_redraw()


func set_playing(vis: bool) -> void:
	playing = vis
	terrain_layer.visible = vis
	tile_layer.visible = vis
	sprites_layer.visible = vis
	overlay_layer.visible = vis


func set_palette(pal: PackedColorArray) -> void:
	shader_mat.set_shader_parameter("palette", pal)


func set_zoom_index(idx: int, redraw := true) -> void:
	zoom_idx = clampi(idx, 0, ZOOM_STEPS.size() - 1)
	var z: float = ZOOM_STEPS[zoom_idx]
	camera.zoom = Vector2(z, z)
	if redraw and playing:
		terrain_layer.queue_redraw()
		tile_layer.queue_redraw()
		sprites_layer.queue_redraw()
		overlay_layer.queue_redraw()


func step_zoom(delta_step: int) -> void:
	set_zoom_index(zoom_idx + delta_step)


func set_zoom_continuous(z: float) -> void:
	var nz := clampf(z, 0.45, 2.50)
	camera.zoom = Vector2(nz, nz)
	var best_i := 0
	var best_d := 999.0
	for i in ZOOM_STEPS.size():
		var d := absf(float(ZOOM_STEPS[i]) - nz)
		if d < best_d:
			best_d = d
			best_i = i
	zoom_idx = best_i
	if playing:
		terrain_layer.queue_redraw()
		tile_layer.queue_redraw()
		sprites_layer.queue_redraw()
		overlay_layer.queue_redraw()


func pan_camera_screen_delta(screen_delta: Vector2) -> void:
	camera_pan_offset -= screen_delta / maxf(0.25, camera.zoom.x)
	var lim := Vector2(maxi(1, map_size.x), maxi(1, map_size.y)) * float(TILE) * 0.55
	camera_pan_offset.x = clampf(camera_pan_offset.x, -lim.x, lim.x)
	camera_pan_offset.y = clampf(camera_pan_offset.y, -lim.y, lim.y)
	camera.position = _player_world_pos + camera_pan_offset
	if playing:
		terrain_layer.queue_redraw()
		tile_layer.queue_redraw()
		sprites_layer.queue_redraw()
		overlay_layer.queue_redraw()


func reset_camera_pan() -> void:
	camera_pan_offset = Vector2.ZERO
	camera.position = _player_world_pos
	if playing:
		terrain_layer.queue_redraw()
		tile_layer.queue_redraw()
		sprites_layer.queue_redraw()
		overlay_layer.queue_redraw()


func world_tile_at_screen(screen_pos: Vector2) -> Vector2i:
	var vp := get_viewport_rect().size
	var world_pt := (screen_pos - vp * 0.5) / maxf(0.2, camera.zoom.x) + camera.position
	return Vector2i(floori(world_pt.x / float(TILE)), floori(world_pt.y / float(TILE)))


func update_biome_textures(biome: String) -> void:
	# Keep index_textures cached across biome transitions: pixels hold palette slots (0..31)
	# and palette.gdshader recolors them live on the GPU.
	floor_tex = _first_index_sprite(["%s_floor" % biome, "floor"])
	wall_tex = _first_index_sprite(["%s_wall" % biome, "wall"])
	stairs_down_tex = _load_index_sprite("stairs_down")
	stairs_up_tex = _load_index_sprite("stairs_up")
	corpse_tex = _load_index_sprite("corpse")
	if ow_terrain_textures.is_empty():
		var ow_keys := {
			10: "ow_plains", 11: "ow_bamboo_forest", 12: "ow_spirit_marsh",
			13: "ow_river", 14: "ow_deep_water", 15: "ow_hills",
			16: "ow_high_peaks", 17: "ow_snow_peaks", 18: "ow_spirit_valley",
			19: "ow_road",
			28: "ow_desert_dunes", 29: "ow_frozen_tundra", 30: "ow_badlands_ash",
			31: "ow_miasma_jungle", 32: "ow_coastal_sand",
		}
		for code in ow_keys:
			ow_terrain_textures[code] = _load_index_sprite(ow_keys[code])
	if arch_tile_textures.is_empty():
		var arch_keys := {
			20: "tile_window",
			21: "tile_paved_road",
			22: "tile_wood_floor",
			23: "tile_jade_floor",
			24: "tile_bridge",
			25: "tile_canal_water",
			26: "tile_swift_river",
			27: "tile_hot_spring",
			33: "tile_bamboo_grove",
			34: "tile_tall_grass",
			35: "tile_spirit_paddy",
			36: "tile_lotus_pond",
			37: "tile_cliff_edge",
			38: "tile_dirt_trail",
			39: "tile_timber_fence",
			40: "tile_stone_steps",
		}
		for code in arch_keys:
			arch_tile_textures[code] = _load_index_sprite(arch_keys[code])


func update_world_data() -> void:
	map_size = sim.map_size()
	tiles = sim.tiles()
	visible_cells = sim.visibility()
	entities = sim.entities()
	overlays = sim.overlays()
	entity_textures.resize(entities.size())
	var now := Time.get_ticks_msec()
	var next_hp := {}
	for i in entities.size():
		var e: Dictionary = entities[i]
		entity_textures[i] = _load_index_sprite(str(e.sprite), str(e.get("tags", "")))
		var eid := int(e.get("id", -1))
		var hp := int(e.get("hp", -1))
		if eid >= 0 and hp >= 0:
			next_hp[eid] = hp
			if prev_hp.has(eid):
				var old_hp := int(prev_hp[eid])
				if hp < old_hp and old_hp > 0:
					combat_vfx.append({
						"x": int(e.x),
						"y": int(e.y),
						"start_ms": now,
						"dmg": old_hp - hp,
						"hostile": bool(e.get("hostile", false)),
					})
	prev_hp = next_hp
	if entities.size() > 0:
		for e in entities:
			if bool(e.is_player):
				var pt := Vector2i(int(e.x), int(e.y))
				_player_world_pos = Vector2(pt.x * TILE + TILE * 0.5, pt.y * TILE + TILE * 0.5)
				if pt != _player_tile_pos:
					_player_tile_pos = pt
					camera_pan_offset = Vector2.ZERO
				camera.position = _player_world_pos + camera_pan_offset
				break


func update_cursor_and_redraw(sim_changed: bool) -> void:
	cursor_dict = sim.cursor()
	targeting_dict = sim.targeting_overlay()
	pursuit_path = sim.pursuit_path_points() if sim != null and sim.has_method("pursuit_path_points") else PackedVector2Array()
	if sim_changed:
		terrain_layer.queue_redraw()
		tile_layer.queue_redraw()
		sprites_layer.queue_redraw()
	overlay_layer.queue_redraw()


func redraw_overlay() -> void:
	overlay_layer.queue_redraw()


func world_tile_under_mouse() -> Vector2i:
	var m := sprites_layer.get_local_mouse_position()
	return Vector2i(floori(m.x / TILE), floori(m.y / TILE))


func _load_index_sprite(key: String, tags := "") -> Texture2D:
	if key == "" or sim == null:
		return null
	var cache_key := "%s|%s" % [key, tags]
	if index_textures.has(cache_key):
		return index_textures[cache_key]
	var info := sim.sprite_index_image(key, tags)
	var tex: Texture2D = null
	if info.has("rgba"):
		var w := int(info.width)
		var h := int(info.height)
		var img := Image.create_from_data(w, h, false, Image.FORMAT_RGBA8, info.rgba)
		if img != null:
			tex = ImageTexture.create_from_image(img)
	index_textures[cache_key] = tex
	return tex


func _first_index_sprite(keys: Array) -> Texture2D:
	for k in keys:
		var t := _load_index_sprite(str(k))
		if t != null:
			return t
	return null


func _visible_tile_bounds() -> Rect2i:
	var vp := get_viewport_rect().size / camera.zoom
	var half := vp * 0.5
	var tl := camera.position - half
	var br := camera.position + half
	var x0 := maxi(0, floori(tl.x / TILE) - 2)
	var y0 := maxi(0, floori(tl.y / TILE) - 2)
	var x1 := mini(map_size.x, ceili(br.x / TILE) + 2)
	var y1 := mini(map_size.y, ceili(br.y / TILE) + 2)
	if x1 <= x0 or y1 <= y0:
		return Rect2i(0, 0, 0, 0)
	return Rect2i(x0, y0, x1 - x0, y1 - y0)


func _draw_terrain_fallback(canvas: CanvasItem) -> void:
	if map_size == Vector2i.ZERO or not playing:
		return
	var b := _visible_tile_bounds()
	var c_floor: Color = theme.role("floor")
	var c_floor_alt: Color = theme.role("floor_alt")
	var c_wall: Color = theme.role("wall")
	var c_dim: Color = theme.role("floor_remembered")
	var c_wdim: Color = theme.role("wall_remembered")
	var has_floor_tex := floor_tex != null
	var has_wall_tex := wall_tex != null
	var c_bg: Color = theme.role("ui_background")

	for y in range(b.position.y, b.end.y):
		var row_off := y * map_size.x
		for x in range(b.position.x, b.end.x):
			var i := row_off + x
			var code := tiles[i]
			if code == 0:
				continue
			if ((code >= 10 and code <= 19) or (code >= 28 and code <= 32)) and ow_terrain_textures.has(code) and ow_terrain_textures[code] != null:
				continue
			if code >= 20 and code <= 27 and arch_tile_textures.has(code) and arch_tile_textures[code] != null:
				continue
			if code >= 33 and code <= 40 and arch_tile_textures.has(code) and arch_tile_textures[code] != null:
				continue
			var is_wall := code == 2
			if (is_wall and has_wall_tex) or (code == 1 and has_floor_tex):
				continue
			var seen := visible_cells[i] == 1
			var rect := Rect2(x * TILE, y * TILE, TILE, TILE)
			var col: Color
			if not seen:
				col = c_wdim if (is_wall or code == 20) else c_dim
			elif is_wall:
				col = c_wall
			elif code == 20:
				col = theme.slot_color(30).lerp(c_wall, 0.55)
			elif code == 21:
				col = theme.slot_color(10)
			elif code == 22:
				col = theme.slot_color(13)
			elif code == 23:
				col = theme.slot_color(19)
			elif code == 24:
				col = theme.slot_color(28)
			elif code == 25:
				col = theme.slot_color(30).darkened(0.25)
			elif code == 26:
				col = theme.slot_color(30)
			elif code == 27:
				col = theme.slot_color(22)
			elif code == 33:
				col = theme.slot_color(17)
			elif code == 34:
				col = theme.slot_color(19)
			elif code == 35:
				col = theme.slot_color(20)
			elif code == 36:
				col = theme.slot_color(14)
			elif code == 37:
				col = theme.slot_color(1)
			elif code == 38:
				col = theme.slot_color(10)
			elif code == 39:
				col = theme.slot_color(11)
			elif code == 40:
				col = theme.slot_color(13)
			elif (x * 7 + y * 13 + x * y) % 9 == 0:
				col = c_floor_alt
			else:
				col = c_floor
			canvas.draw_rect(rect, col)


func _draw_tiles(canvas: CanvasItem) -> void:
	if map_size == Vector2i.ZERO or not playing:
		return
	var b := _visible_tile_bounds()
	var fog_mod := Color(0.5, 0.5, 0.5, 1.0)
	var mw := map_size.x
	var mh := map_size.y
	var edge_dark := Color(0.06, 0.08, 0.11, 0.42)
	var ridge_hi := Color(0.95, 0.96, 0.92, 0.16)
	var bank_rim := Color(0.08, 0.12, 0.14, 0.34)
	var floor_flip_src := Rect2(floor_tex.get_width(), 0, -floor_tex.get_width(), floor_tex.get_height()) if floor_tex != null else Rect2()
	var grass_tex: Texture2D = arch_tile_textures.get(34)
	var grass_flip_src := Rect2(grass_tex.get_width(), 0, -grass_tex.get_width(), grass_tex.get_height()) if grass_tex != null else Rect2()

	for y in range(b.position.y, b.end.y):
		var row_off := y * mw
		for x in range(b.position.x, b.end.x):
			var i := row_off + x
			var code := tiles[i]
			if code == 0:
				continue
			var seen := visible_cells[i] == 1
			var rect := Rect2(x * TILE, y * TILE, TILE, TILE)
			var mod := Color.WHITE if seen else fog_mod
			if (code >= 10 and code <= 19) or (code >= 28 and code <= 32):
				var otex: Texture2D = ow_terrain_textures.get(code)
				if otex != null:
					canvas.draw_texture_rect(otex, rect, false, mod)
					continue
			if (code >= 20 and code <= 27) or (code >= 33 and code <= 40):
				var atex: Texture2D = arch_tile_textures.get(code)
				if atex != null:
					if code == 34 and ((x * 31 + y * 17) & 3) == 1:
						canvas.draw_texture_rect_region(atex, rect, grass_flip_src, mod)
					else:
						canvas.draw_texture_rect(atex, rect, false, mod)
					if code == 25 or code == 26:
						if y > 0 and tiles[i - mw] != 25 and tiles[i - mw] != 26 and tiles[i - mw] != 0:
							canvas.draw_rect(Rect2(rect.position.x, rect.position.y, TILE, 3), bank_rim)
						if y + 1 < mh and tiles[i + mw] != 25 and tiles[i + mw] != 26 and tiles[i + mw] != 0:
							canvas.draw_rect(Rect2(rect.position.x, rect.position.y + TILE - 3, TILE, 3), bank_rim)
						if x > 0 and tiles[i - 1] != 25 and tiles[i - 1] != 26 and tiles[i - 1] != 0:
							canvas.draw_rect(Rect2(rect.position.x, rect.position.y, 3, TILE), bank_rim)
						if x + 1 < mw and tiles[i + 1] != 25 and tiles[i + 1] != 26 and tiles[i + 1] != 0:
							canvas.draw_rect(Rect2(rect.position.x + TILE - 3, rect.position.y, 3, TILE), bank_rim)
					continue
			if code == 2:
				if wall_tex != null:
					canvas.draw_texture_rect(wall_tex, rect, false, mod)
					if y > 0 and tiles[i - mw] != 2 and tiles[i - mw] != 0:
						canvas.draw_rect(Rect2(rect.position.x, rect.position.y, TILE, 2), ridge_hi)
					if y + 1 < mh and tiles[i + mw] != 2 and tiles[i + mw] != 0:
						canvas.draw_rect(Rect2(rect.position.x, rect.position.y + TILE - 4, TILE, 4), edge_dark)
			else:
				if floor_tex != null:
					var h_var := (x * 13 + y * 29 + (x * y)) & 7
					if code == 1 and h_var == 2:
						canvas.draw_texture_rect_region(floor_tex, rect, floor_flip_src, mod)
					else:
						canvas.draw_texture_rect(floor_tex, rect, false, mod)
					if y > 0 and tiles[i - mw] == 2:
						canvas.draw_rect(Rect2(rect.position.x, rect.position.y, TILE, 4), edge_dark)
				if code == 3 and stairs_down_tex != null:
					canvas.draw_texture_rect(stairs_down_tex, rect, false, mod)
				elif code == 4 and stairs_up_tex != null:
					canvas.draw_texture_rect(stairs_up_tex, rect, false, mod)


func _draw_sprites(canvas: CanvasItem) -> void:
	if map_size == Vector2i.ZERO or not playing:
		return
	var b := _visible_tile_bounds()
	var fog_mod := Color(0.5, 0.5, 0.5, 1.0)
	var now_s := Time.get_ticks_msec() * 0.003

	# Y-sort tall overlays & live entities (static terrain/floor/wall live on tile_layer)
	var draw_list: Array[Dictionary] = []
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
			draw_list.append({
				"y": oy, "pass": 0, "id": ox, "x": ox, "tex": otex,
				"mod": Color.WHITE if oseen else fog_mod, "bob": 0.0,
			})

	for i in entities.size():
		var e: Dictionary = entities[i]
		var ex := int(e.x)
		var ey := int(e.y)
		if ex < b.position.x or ex >= b.end.x or ey < b.position.y or ey >= b.end.y:
			continue
		var dead := bool(e.dead)
		var tex := corpse_tex if dead else entity_textures[i]
		if tex == null:
			continue
		var eid := int(e.get("id", i))
		var fp := maxi(1, int(e.get("footprint", 1)))
		var p_ord := 0 if dead else (2 if bool(e.is_creature) else 1)
		var bob := 0.0
		if not dead and bool(e.is_creature):
			bob = round(sin(now_s + float(eid % 19)) * 0.9)
		draw_list.append({
			"y": ey + fp - 1, "pass": p_ord, "id": eid, "x": ex, "tex": tex,
			"mod": Color.WHITE, "bob": bob, "fp": fp,
		})

	draw_list.sort_custom(func(a: Dictionary, b_it: Dictionary) -> bool:
		if int(a.y) != int(b_it.y):
			return int(a.y) < int(b_it.y)
		if int(a.pass) != int(b_it.pass):
			return int(a.pass) < int(b_it.pass)
		return int(a.id) < int(b_it.id)
	)

	for item in draw_list:
		var tex: Texture2D = item.tex
		var fp := maxi(1, int(item.get("fp", 1)))
		var fp_w := 1.0 if (fp >= 2 and tex.get_width() >= 48 * fp) else float(fp)
		var fp_h := 1.0 if (fp >= 2 and tex.get_height() >= 48 * fp) else float(fp)
		var dw := float(TILE) * (float(tex.get_width()) / 48.0) * fp_w
		var dh := float(TILE) * (float(tex.get_height()) / 48.0) * fp_h
		var px := (float(item.x) + float(fp) * 0.5) * float(TILE) - dw * 0.5
		var py := float(int(item.y) + 1) * float(TILE) - dh + float(item.bob)
		canvas.draw_texture_rect(tex, Rect2(px, py, dw, dh), false, item.mod)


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
	var now_ms := Time.get_ticks_msec()

	# 2.5D connected wall capstones + cast south/east floor shadows + floor texture variation
	for y in range(b.position.y, b.end.y):
		var row_off := y * map_size.x
		for x in range(b.position.x, b.end.x):
			var i := row_off + x
			var code := tiles[i]
			if code == 0:
				continue
			var rect := Rect2(x * TILE, y * TILE, TILE, TILE)
			if code == 2 or code == 20:
				if y > 0 and tiles[(y - 1) * map_size.x + x] != 2 and tiles[(y - 1) * map_size.x + x] != 20:
					canvas.draw_rect(Rect2(rect.position.x, rect.position.y, TILE, 2.0), Color(0.82, 0.88, 0.92, 0.20), true)
				if y + 1 < map_size.y:
					var si := (y + 1) * map_size.x + x
					if tiles[si] != 0 and tiles[si] != 2 and tiles[si] != 20:
						canvas.draw_rect(Rect2(x * TILE, (y + 1) * TILE, TILE, 10.0), Color(0.0, 0.0, 0.0, 0.30), true)
				if x + 1 < map_size.x:
					var ei := y * map_size.x + x + 1
					if tiles[ei] != 0 and tiles[ei] != 2 and tiles[ei] != 20:
						canvas.draw_rect(Rect2((x + 1) * TILE, y * TILE, 6.0, TILE), Color(0.0, 0.0, 0.0, 0.16), true)
			elif code == 1 and ((x * 11 + y * 17) % 13 == 0):
				canvas.draw_rect(rect, Color(0.0, 0.0, 0.0, 0.06), true)
			if show_tile_grid and camera.zoom.x >= 0.65 and visible_cells[i] == 1:
				canvas.draw_rect(rect, Color(1.0, 1.0, 1.0, 0.07), false, 1.0)

			if (code == 3 and not has_sd_tex) or (code == 4 and not has_su_tex):
				var seen := visible_cells[i] == 1
				var glyph := ">" if code == 3 else "<"
				var scol := c_stairs if seen else dim_col
				canvas.draw_string(font, rect.position + Vector2(TILE * 0.25, TILE * 0.75), glyph, HORIZONTAL_ALIGNMENT_LEFT, -1, int(TILE * 0.72), scol)

	for o in overlays:
		var ox := int(o.x)
		var oy := int(o.y)
		if ox < b.position.x or ox >= b.end.x or oy < b.position.y or oy >= b.end.y:
			continue
		var sp_key := str(o.get("sprite", ""))
		var oglyph := str(o.get("glyph", ""))
		var opal := int(o.palette_index)
		var is_telegraph := (oglyph == "!" and (opal == 27 or opal == 29))
		var has_sp := sp_key != "" and _load_index_sprite(sp_key) != null
		if is_telegraph:
			var orect := Rect2(ox * TILE, oy * TILE, TILE, TILE)
			var pulse := 0.5 + 0.5 * sin(float(now_ms) * 0.011)
			var tcol := Color(0.95, 0.28, 0.26, 1.0) if opal == 27 else Color(0.98, 0.78, 0.28, 1.0)
			canvas.draw_rect(orect.grow(-2.0), Color(tcol.r, tcol.g, tcol.b, 0.16 + 0.14 * pulse), true)
			canvas.draw_rect(orect.grow(-2.0), Color(tcol.r, tcol.g, tcol.b, 0.78 + 0.22 * pulse), false, 2.0)
		elif not has_sp:
			var orect := Rect2(ox * TILE, oy * TILE, TILE, TILE)
			var ocol: Color = theme.slot_color(opal)
			var ofill := ocol
			ofill.a = 0.22
			canvas.draw_rect(orect, ofill, true)
			canvas.draw_string(font, orect.position + Vector2(TILE * 0.14, TILE * 0.42), oglyph, HORIZONTAL_ALIGNMENT_LEFT, -1, int(TILE * 0.42), ocol)
		var btext := str(o.get("banner", ""))
		if btext != "" and camera.zoom.x >= 0.75:
			var tsz := font.get_string_size(btext, HORIZONTAL_ALIGNMENT_LEFT, -1, 11)
			var bw := tsz.x + 10.0
			var bx := (ox + 0.5) * TILE - bw * 0.5
			var by := (oy + 1.0) * TILE + 2.0
			canvas.draw_rect(Rect2(bx, by, bw, 16.0), Color(0.05, 0.07, 0.11, 0.86), true)
			canvas.draw_rect(Rect2(bx, by, bw, 16.0), Color(0.79, 0.65, 0.36, 0.72), false, 1.0)
			canvas.draw_string(font, Vector2(bx + 5.0, by + 12.0), btext, HORIZONTAL_ALIGNMENT_LEFT, -1, 11, hi_col)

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
			var fp := maxi(1, int(e.get("footprint", 1)))
			if bool(e.is_creature) and not is_dead:
				if fp >= 2:
					var frect := Rect2(float(ex * TILE) + 2.0, float(ey * TILE) + 2.0, float(fp * TILE) - 4.0, float(fp * TILE) - 4.0)
					canvas.draw_rect(frect, Color(0.75, 0.16, 0.18, 0.16), true)
					canvas.draw_rect(frect, Color(0.95, 0.72, 0.28, 0.85), false, 2.0)
				if tex != null:
					canvas.draw_rect(Rect2(float(ex * TILE) + 11.0 * float(fp), float((ey + fp) * TILE) - 5.0, float(fp * TILE) - 22.0 * float(fp), 4.0), Color(0.0, 0.0, 0.0, 0.38), true)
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
					var bar_w := float(fp * TILE - 12)
					var bx := float(ex * TILE) + 6.0
					var by := float((ey + fp) * TILE) - 5.0
					canvas.draw_rect(Rect2(bx, by, bar_w, 3.0), Color(0, 0, 0, 0.78), true)
					var fill_col := danger_col if bool(e.get("hostile", false)) else hi_col
					canvas.draw_rect(Rect2(bx, by, bar_w * ratio, 3.0), fill_col, true)

	# <110 ms combat slash/flash + floating damage popups
	for v in combat_vfx:
		var age := now_ms - int(v.start_ms)
		if age < 0 or age > 320:
			continue
		var vx := float(int(v.x)) * TILE
		var vy := float(int(v.y)) * TILE
		if age <= 110 and show_combat_flash:
			var prog := float(age) / 110.0
			var slash_col := Color(1.0, 0.96, 0.78, 1.0 - prog * 0.65)
			canvas.draw_rect(Rect2(vx + 6, vy + 6, TILE - 12, TILE - 12), Color(1.0, 0.35, 0.35, 0.25 * (1.0 - prog)), true)
			canvas.draw_line(Vector2(vx + 8, vy + TILE - 10), Vector2(vx + TILE - 8, vy + 8), slash_col, 3.0)
		var dmg := int(v.dmg)
		if dmg > 0:
			var rise := float(age) * 0.06
			var alpha := clampf(1.0 - float(age) / 320.0, 0.0, 1.0)
			var pcol := Color(1.0, 0.36, 0.34, alpha) if not bool(v.hostile) else Color(1.0, 0.88, 0.42, alpha)
			canvas.draw_string(font, Vector2(vx + TILE * 0.3, vy + 10.0 - rise), "-%d" % dmg, HORIZONTAL_ALIGNMENT_LEFT, -1, 14, pcol)

	# Phase 1B: Overhead pixel-art NPC profession badges & readable role pills
	if not hide_overhead_professions and camera.zoom.x >= 0.58:
		var alt_held := Input.is_key_pressed(KEY_ALT)
		var tut_active := bool(tutorial_target.get("active", false))
		var tut_pos := Vector2i(int(tutorial_target.get("x", -999)), int(tutorial_target.get("y", -999)))
		var drawn_pills: Array[Rect2] = []
		for e in entities:
			var rbadge := str(e.get("role_badge", ""))
			if rbadge == "" or bool(e.get("dead", false)):
				continue
			var rx_i := int(e.x)
			var ry_i := int(e.y)
			if rx_i < b.position.x or rx_i >= b.end.x or ry_i < b.position.y or ry_i >= b.end.y:
				continue
			var btex := _get_role_badge_tex(rbadge)
			if btex != null:
				canvas.draw_texture_rect(btex, Rect2(float(rx_i * TILE + TILE - 17), float(ry_i * TILE + 1), 16.0, 16.0), false)
			var rtitle := str(e.get("role_title", ""))
			if rtitle == "" or (tut_active and Vector2i(rx_i, ry_i) == tut_pos):
				continue
			var dist := maxi(absi(rx_i - _player_tile_pos.x), absi(ry_i - _player_tile_pos.y))
			var is_hov := Vector2i(rx_i, ry_i) == hovered_tile
			var is_cur := cursor_dict.has("x") and Vector2i(int(cursor_dict.x), int(cursor_dict.y)) == Vector2i(rx_i, ry_i)
			var show_lbl := (
				npc_role_label_mode == 2
				or (npc_role_label_mode == 1 and dist <= 7 and rbadge != "stall")
				or alt_held
				or is_hov
				or is_cur
			)
			if show_lbl and camera.zoom.x >= 0.65:
				var show_full := is_hov or is_cur or alt_held
				var disp_lbl := rtitle if show_full else rtitle.split("·")[0].strip_edges()
				var border_c := _role_badge_color(rbadge)
				var tsz := font.get_string_size(disp_lbl, HORIZONTAL_ALIGNMENT_LEFT, -1, 10)
				var bw := tsz.x + 10.0
				var bx := float(rx_i * TILE) + float(TILE) * 0.5 - bw * 0.5
				var by := float(ry_i * TILE) - 16.0
				var pill_rect := Rect2(bx, by, bw, 15.0)
				for _stagger in 2:
					var collides := false
					for prev_r in drawn_pills:
						if pill_rect.intersects(prev_r.grow(1.0)):
							collides = true
							break
					if not collides:
						break
					by -= 16.0
					pill_rect.position.y = by
				drawn_pills.append(pill_rect)
				canvas.draw_rect(pill_rect, Color(0.04, 0.07, 0.11, 0.90), true)
				canvas.draw_rect(pill_rect, Color(border_c.r, border_c.g, border_c.b, 0.88), false, 1.0)
				canvas.draw_string(font, Vector2(bx + 5.0, by + 11.0), disp_lbl, HORIZONTAL_ALIGNMENT_LEFT, -1, 10, border_c)

	if bool(targeting_dict.get("active", false)):
		var teff := str(targeting_dict.get("effect", "bolt"))
		var trange := int(targeting_dict.get("range", 1))
		var tlabel := str(targeting_dict.get("label", ""))
		var base_c := Color(0.36, 0.86, 0.98, 1.0)
		match teff:
			"strike": base_c = Color(1.0, 0.72, 0.28, 1.0)
			"leap": base_c = Color(0.38, 0.94, 0.68, 1.0)
			"throw": base_c = Color(0.96, 0.78, 0.38, 1.0)
		var pulse_t := 0.5 + 0.5 * sin(float(now_ms) * 0.008)
		var tcells: PackedInt32Array = targeting_dict.get("cells", PackedInt32Array())
		var cell_set := {}
		var c_idx := 0
		while c_idx + 1 < tcells.size():
			var cx := int(tcells[c_idx])
			var cy := int(tcells[c_idx + 1])
			cell_set[Vector2i(cx, cy)] = true
			c_idx += 2
		var fill_c := Color(base_c.r, base_c.g, base_c.b, 0.14 + 0.08 * pulse_t)
		var edge_c := Color(base_c.r, base_c.g, base_c.b, 0.78)
		for cp in cell_set.keys():
			var cr := Rect2(cp.x * TILE, cp.y * TILE, TILE, TILE)
			canvas.draw_rect(cr, fill_c, true)
			# Draw crisp outer perimeter border lines only on reachable ring edges
			if not cell_set.has(Vector2i(cp.x, cp.y - 1)):
				canvas.draw_line(cr.position, cr.position + Vector2(TILE, 0), edge_c, 2.0)
			if not cell_set.has(Vector2i(cp.x, cp.y + 1)):
				canvas.draw_line(cr.position + Vector2(0, TILE), cr.position + Vector2(TILE, TILE), edge_c, 2.0)
			if not cell_set.has(Vector2i(cp.x - 1, cp.y)):
				canvas.draw_line(cr.position, cr.position + Vector2(0, TILE), edge_c, 2.0)
			if not cell_set.has(Vector2i(cp.x + 1, cp.y)):
				canvas.draw_line(cr.position + Vector2(TILE, 0), cr.position + Vector2(TILE, TILE), edge_c, 2.0)
		var tline: PackedInt32Array = targeting_dict.get("line", PackedInt32Array())
		var l_idx := 0
		var line_c := Color(base_c.r, base_c.g, base_c.b, 0.34)
		while l_idx + 1 < tline.size():
			var lx := int(tline[l_idx])
			var ly := int(tline[l_idx + 1])
			canvas.draw_rect(Rect2(lx * TILE + 6, ly * TILE + 6, TILE - 12, TILE - 12), line_c, true)
			l_idx += 2
		if cursor_dict.has("x") and tlabel != "":
			var pill_txt := "%s · Range %d" % [tlabel, trange]
			var tsz := font.get_string_size(pill_txt, HORIZONTAL_ALIGNMENT_LEFT, -1, 11)
			var bw := tsz.x + 12.0
			var bx := (float(int(cursor_dict.x)) + 0.5) * TILE - bw * 0.5
			var by := float(int(cursor_dict.y)) * TILE - 20.0
			canvas.draw_rect(Rect2(bx, by, bw, 17.0), Color(0.05, 0.08, 0.12, 0.92), true)
			canvas.draw_rect(Rect2(bx, by, bw, 17.0), edge_c, false, 1.5)
			canvas.draw_string(font, Vector2(bx + 6.0, by + 13.0), pill_txt, HORIZONTAL_ALIGNMENT_LEFT, -1, 11, base_c)

	if cursor_dict.has("x"):
		var crect := Rect2(int(cursor_dict.x) * TILE, int(cursor_dict.y) * TILE, TILE, TILE)
		var col: Color = theme.slot_color(int(cursor_dict.slot))
		var fill := col
		fill.a = 0.25
		canvas.draw_rect(crect, fill, true)
		canvas.draw_rect(crect, col, false, 2.0)

	if bool(tutorial_target.get("active", false)):
		var tx := int(tutorial_target.get("x", 0))
		var ty := int(tutorial_target.get("y", 0))
		var pulse := 0.5 + 0.5 * sin(float(now_ms) * 0.007)
		var bounce := 5.0 * absf(sin(float(now_ms) * 0.005))
		var pad := 2.0 + pulse * 4.0
		var rx := float(tx * TILE)
		var ry := float(ty * TILE)
		var outer := Rect2(rx - pad, ry - pad, float(TILE) + pad * 2.0, float(TILE) + pad * 2.0)
		var glow := Color(1.0, 0.86, 0.34, 0.30 + 0.45 * pulse)
		canvas.draw_rect(Rect2(rx, ry, float(TILE), float(TILE)), Color(1.0, 0.86, 0.34, 0.12 + 0.16 * pulse), true)
		canvas.draw_rect(outer, glow, false, 3.0)
		canvas.draw_rect(Rect2(rx + 2.0, ry + 2.0, float(TILE - 4), float(TILE - 4)), Color(1.0, 0.94, 0.58, 0.85), false, 2.0)
		var arrow_pos := Vector2(rx + float(TILE) * 0.5 - 5.0, ry - 8.0 - bounce)
		canvas.draw_string(font, arrow_pos, "v", HORIZONTAL_ALIGNMENT_LEFT, -1, 14, Color(1.0, 0.90, 0.36, 0.98))
		var tlabel := str(tutorial_target.get("label", ""))
		if tlabel != "":
			var tsz := font.get_string_size(tlabel, HORIZONTAL_ALIGNMENT_LEFT, -1, 11)
			var bw := tsz.x + 12.0
			var bx := rx + float(TILE) * 0.5 - bw * 0.5
			var by := ry - 28.0 - bounce
			canvas.draw_rect(Rect2(bx, by, bw, 17.0), Color(0.05, 0.07, 0.11, 0.92), true)
			canvas.draw_rect(Rect2(bx, by, bw, 17.0), Color(1.0, 0.86, 0.34, 0.92), false, 1.5)
			canvas.draw_string(font, Vector2(bx + 6.0, by + 13.0), tlabel, HORIZONTAL_ALIGNMENT_LEFT, -1, 11, Color(1.0, 0.93, 0.62, 1.0))

	if architect_preview_tile.x >= 0 and architect_preview_tile.y >= 0:
		var ap_rect := Rect2(architect_preview_tile.x * TILE, architect_preview_tile.y * TILE, TILE, TILE)
		var ap_fill := Color(0.35, 0.86, 0.65, 0.28) if architect_preview_valid else Color(0.92, 0.32, 0.32, 0.28)
		var ap_edge := Color(0.35, 0.86, 0.65, 0.90) if architect_preview_valid else Color(0.92, 0.32, 0.32, 0.90)
		canvas.draw_rect(ap_rect, ap_fill, true)
		canvas.draw_rect(ap_rect, ap_edge, false, 2.0)

	if bool(pending_tap_tile.get("active", false)):
		var px := float(int(pending_tap_tile.get("x", 0)) * TILE)
		var py := float(int(pending_tap_tile.get("y", 0)) * TILE)
		var pulse_p := 0.5 + 0.5 * sin(float(now_ms) * 0.008)
		var fill_p := Color(0.32, 0.85, 0.72, 0.16 + 0.14 * pulse_p)
		var edge_p := Color(0.55, 0.96, 0.82, 0.92)
		canvas.draw_rect(Rect2(px + 2.0, py + 2.0, float(TILE - 4), float(TILE - 4)), fill_p, true)
		canvas.draw_rect(Rect2(px + 1.0, py + 1.0, float(TILE - 2), float(TILE - 2)), edge_p, false, 2.0)
		var msg := "Tap again -> Walk"
		var tsz := font.get_string_size(msg, HORIZONTAL_ALIGNMENT_LEFT, -1, 11)
		var bw := tsz.x + 12.0
		var bx := px + float(TILE) * 0.5 - bw * 0.5
		var by := py - 21.0
		canvas.draw_rect(Rect2(bx, by, bw, 16.0), Color(0.05, 0.08, 0.12, 0.90), true)
		canvas.draw_rect(Rect2(bx, by, bw, 16.0), edge_p, false, 1.0)
		canvas.draw_string(font, Vector2(bx + 6.0, by + 12.0), msg, HORIZONTAL_ALIGNMENT_LEFT, -1, 11, edge_p)

	if pursuit_path.size() > 0:
		var dot_col := Color(0.55, 0.96, 0.84, 0.88)
		var ring_col := Color(0.98, 0.86, 0.36, 0.94)
		for pi in pursuit_path.size():
			var pp: Vector2 = pursuit_path[pi]
			var cx := (pp.x + 0.5) * float(TILE)
			var cy := (pp.y + 0.5) * float(TILE)
			if pi == pursuit_path.size() - 1:
				var dr := Rect2(pp.x * float(TILE) + 4.0, pp.y * float(TILE) + 4.0, float(TILE - 8), float(TILE - 8))
				canvas.draw_rect(dr, Color(0.32, 0.85, 0.72, 0.14), true)
				canvas.draw_rect(dr, ring_col, false, 2.0)
			else:
				canvas.draw_circle(Vector2(cx, cy), 4.5, dot_col)
				canvas.draw_circle(Vector2(cx, cy), 6.0, Color(0.05, 0.08, 0.12, 0.55), false, 1.0)

	if bool(long_press_preview.get("active", false)):
		var lx := float(int(long_press_preview.get("x", 0)) * TILE) + float(TILE) * 0.5
		var ly := float(int(long_press_preview.get("y", 0)) * TILE) + float(TILE) * 0.5
		var prog := clampf(float(long_press_preview.get("progress", 0.0)), 0.05, 1.0)
		canvas.draw_arc(Vector2(lx, ly), float(TILE) * 0.46, -PI * 0.5, -PI * 0.5 + TAU * prog, 24, Color(1.0, 0.88, 0.40, 0.95), 3.0)

	# V0.5.12 rising fade-out floating combat/heal/loot/XP labels
	var alive_ft: Array[Dictionary] = []
	for ft in floating_texts:
		var born := int(ft.get("born_ms", now_ms))
		var age := float(now_ms - born)
		var kind := str(ft.get("kind", "loot"))
		var max_age := 1450.0 if kind == "persona" else 1150.0
		if age > max_age:
			continue
		var frac := clampf(age / max_age, 0.0, 1.0)
		var fx := float(int(ft.get("x", 0)) * TILE) + float(TILE) * 0.2
		var fy := float(int(ft.get("y", 0)) * TILE) - float(int(ft.get("stack", 0)) * 15) - (8.0 + frac * 22.0 if kind == "persona" else 6.0 + frac * 34.0)
		var col := Color(0.98, 0.86, 0.42)
		var fsize := 13
		if kind == "dmg":
			col = Color(0.98, 0.42, 0.36)
		elif kind == "heal":
			col = Color(0.45, 0.96, 0.58)
		elif kind == "qi":
			col = Color(0.40, 0.88, 0.98)
		elif kind == "persona":
			col = Color(0.93, 0.87, 0.58)
			fsize = 12
		elif kind == "weiya":
			col = Color(0.84, 0.68, 0.98)
		elif kind == "pierce":
			col = Color(1.0, 0.56, 0.32)
			fsize = 14
		var alpha := (1.0 - frac * frac) * (0.90 if kind == "persona" else 1.0)
		col.a = alpha
		var txt := str(ft.get("text", ""))
		canvas.draw_string(font, Vector2(fx + 1.0, fy + 1.0), txt, HORIZONTAL_ALIGNMENT_LEFT, -1, fsize, Color(0.03, 0.04, 0.06, alpha * 0.85))
		canvas.draw_string(font, Vector2(fx, fy), txt, HORIZONTAL_ALIGNMENT_LEFT, -1, fsize, col)
		alive_ft.append(ft)
	floating_texts = alive_ft


func push_floating_text(tx: int, ty: int, text: String, kind: String) -> void:
	var now_t := Time.get_ticks_msec()
	var stack := 0
	for ft in floating_texts:
		if int(ft.get("x", -999)) == tx and int(ft.get("y", -999)) == ty and (now_t - int(ft.get("born_ms", 0))) < 550:
			stack += 1
	floating_texts.append({
		"x": tx,
		"y": ty,
		"text": text,
		"kind": kind,
		"stack": stack,
		"born_ms": now_t,
	})
	if overlay_layer != null:
		overlay_layer.queue_redraw()


func _role_badge_color(role_key: String) -> Color:
	match role_key:
		"merchant": return Color.html("#f5cf64")
		"herbalist": return Color.html("#6de09a")
		"blacksmith": return Color.html("#e8a45c")
		"broker": return Color.html("#c48cf7")
		"monk": return Color.html("#f4c258")
		"beggar": return Color.html("#8ec787")
		"innkeeper": return Color.html("#eba267")
		"physician": return Color.html("#6ee6d4")
		"mentor": return Color.html("#f2da8c")
		"examiner": return Color.html("#f5cf64")
		"recruiter": return Color.html("#58e6d2")
		"imperial": return Color.html("#f5d784")
		"nemesis": return Color.html("#ff5a6e")
		"stall": return Color.html("#e0aa60")
		_: return Color.html("#cbd8e0")


func _get_role_badge_tex(role_key: String) -> Texture2D:
	if _role_badge_cache.has(role_key):
		return _role_badge_cache[role_key] as Texture2D
	var img := Image.create(16, 16, false, Image.FORMAT_RGBA8)
	img.fill(Color(0, 0, 0, 0))
	var accent := _role_badge_color(role_key)
	var bg := Color(0.05, 0.08, 0.12, 0.94)
	for y in 16:
		for x in 16:
			var edge := (x == 0 or x == 15 or y == 0 or y == 15)
			var corner := (x == 0 or x == 15) and (y == 0 or y == 15)
			if corner:
				continue
			img.set_pixel(x, y, accent if edge else bg)
	var set_px := func(px: int, py: int, col: Color) -> void:
		if px >= 1 and px <= 14 and py >= 1 and py <= 14:
			img.set_pixel(px, py, col)
	var fill := func(x0: int, y0: int, x1: int, y1: int, col: Color) -> void:
		for py in range(y0, y1 + 1):
			for px in range(x0, x1 + 1):
				set_px.call(px, py, col)
	match role_key:
		"merchant":
			# Ancient square-hole coin
			fill.call(4, 3, 11, 12, accent)
			fill.call(3, 4, 12, 11, accent)
			fill.call(6, 6, 9, 9, bg)
			fill.call(5, 4, 10, 4, Color.html("#fff3b8"))
		"herbalist":
			# 3-leaf medicinal sprig
			fill.call(7, 8, 8, 12, accent)
			fill.call(6, 3, 9, 7, accent)
			fill.call(3, 6, 6, 8, accent)
			fill.call(9, 6, 12, 8, accent)
			set_px.call(7, 4, Color.html("#d8ffe6"))
		"blacksmith":
			# Anvil silhouette
			fill.call(3, 5, 12, 7, Color.html("#cfd9e0"))
			fill.call(5, 8, 10, 10, accent)
			fill.call(3, 11, 12, 12, Color.html("#8c9aa6"))
		"broker":
			# Veiled violet lantern
			fill.call(6, 3, 9, 3, Color.html("#f2da8c"))
			fill.call(4, 4, 11, 10, accent)
			fill.call(6, 6, 9, 8, Color.html("#f4ddff"))
			fill.call(6, 11, 9, 12, Color.html("#f2da8c"))
		"monk":
			# Golden prayer-bead ring / temple bell dot
			fill.call(5, 3, 10, 4, accent)
			fill.call(4, 5, 11, 10, accent)
			fill.call(6, 6, 9, 9, bg)
			fill.call(7, 7, 8, 8, Color.html("#fff0b5"))
			fill.call(6, 11, 9, 12, Color.html("#e0645a"))
		"beggar":
			# Bamboo bowl & red wine gourd knot
			fill.call(3, 8, 12, 11, accent)
			fill.call(4, 12, 11, 12, Color.html("#578852"))
			fill.call(6, 4, 9, 7, Color.html("#e0645a"))
			fill.call(7, 3, 8, 3, Color.html("#f2c85b"))
		"innkeeper":
			# Clay wine jar with red seal
			fill.call(5, 6, 10, 12, accent)
			fill.call(6, 4, 9, 5, Color.html("#e0645a"))
			fill.call(7, 8, 8, 10, Color.html("#fff3d4"))
		"physician":
			# Jade celadon cross / vial
			fill.call(7, 3, 8, 12, accent)
			fill.call(3, 7, 12, 8, accent)
			set_px.call(7, 7, Color.html("#f2ffe8"))
			set_px.call(8, 8, Color.html("#f2ffe8"))
		"mentor":
			# Golden exclamation scroll
			fill.call(7, 3, 8, 8, accent)
			fill.call(7, 10, 8, 12, accent)
		"examiner":
			# Golden gate-seal / bronze gong emblem
			fill.call(4, 3, 11, 5, accent)
			fill.call(3, 6, 4, 12, Color.html("#e89b4f"))
			fill.call(11, 6, 12, 12, Color.html("#e89b4f"))
			fill.call(6, 7, 9, 10, accent)
			set_px.call(7, 8, Color.html("#fff3d4"))
			set_px.call(8, 8, Color.html("#fff3d4"))
		"recruiter":
			# Jade mountain gate crest
			fill.call(3, 5, 12, 6, accent)
			fill.call(5, 3, 10, 4, accent)
			fill.call(4, 7, 5, 12, Color.html("#f2da8c"))
			fill.call(10, 7, 11, 12, Color.html("#f2da8c"))
		"imperial":
			# Crown / dragon seal
			fill.call(3, 10, 12, 12, accent)
			fill.call(4, 6, 11, 9, accent)
			fill.call(3, 4, 4, 6, Color.html("#fff3b8"))
			fill.call(7, 3, 8, 6, Color.html("#fff3b8"))
			fill.call(11, 4, 12, 6, Color.html("#fff3b8"))
		"nemesis":
			# Crimson skull
			fill.call(4, 3, 11, 9, accent)
			fill.call(5, 10, 10, 12, accent)
			fill.call(5, 6, 6, 7, bg)
			fill.call(9, 6, 10, 7, bg)
		"stall":
			# Striped market awning + counter
			for x in range(3, 13):
				fill.call(x, 3, x, 6, accent if (x % 2 == 0) else Color.html("#fff0cf"))
			fill.call(4, 7, 4, 12, Color.html("#a67c52"))
			fill.call(11, 7, 11, 12, Color.html("#a67c52"))
			fill.call(3, 9, 12, 11, Color.html("#c49058"))
	var tex := ImageTexture.create_from_image(img)
	_role_badge_cache[role_key] = tex
	return tex
