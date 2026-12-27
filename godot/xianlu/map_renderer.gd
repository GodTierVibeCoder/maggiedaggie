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
var combat_vfx_mode := 2  # 2=Full + Shader Shockwaves, 1=Minimal Pixel Particles, 0=Off
var ambient_fx_enabled := true
var water_shimmer_enabled := true
var weather_motes_enabled := true
var shadows_enabled := true
var aura_rings_enabled := true
var screen_shake_enabled := true
var entity_anim_enabled := true
var floating_numbers_enabled := true
var paused_by_modal := false
var _has_telegraph_overlay := false
var _last_drawn_tile_bounds := Rect2i()
var active_biome_id := ""
var day_phase := "day"
var weather_id := "clear"
var season_id := "spring"
var festival_id := ""
var in_overworld_mode := false
var _ambient_motes: Array[Vector4] = []  # x_norm, y_norm, speed, phase
var _ambient_accum := 0.0
var _ambient_time := 0.0
var npc_role_label_mode := 1  # 0=Hover/Look only, 1=Nearby (<=7 tiles)+Alt, 2=Always
var hide_overhead_professions := false
var hovered_tile := Vector2i(-999, -999)
var zoom_idx := 2
var _role_badge_cache := {}
var _intent_badge_cache := {}

var camera: Camera2D
var shader_mat: ShaderMaterial
var terrain_layer: MapTerrainLayer
var tile_layer: MapTileLayer
var ground_fx_layer: MapGroundFxLayer
var sprites_layer: MapSpriteLayer
var overlay_layer: MapOverlayLayer

const MAX_INDEX_TEXTURES := 256
var index_textures := {}  # "key|tags" -> ImageTexture (or null)
var _index_texture_lru: Array[String] = []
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
var formation_zones: Array[Dictionary] = []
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

# Phase 18 Qud-style VFX engine (zero per-frame particle allocations)
const MAX_PARTICLES := 240
var _particles: Array[Dictionary] = []
var _particle_head := 0
var _entity_lunges := {}   # sid -> {from, to, start_ms, dur_ms}
var _entity_slides := {}   # sid -> {from, to, start_ms, dur_ms}
var _prev_entity_pos := {} # sid -> Vector2i
var _entity_steps := {}    # sid -> {offset, start_ms, dur_ms, hop_px}
var _entity_facing_left := {} # sid -> bool
var _entity_hit_flashes := {} # sid -> start_ms
var _last_map_sig := ""
var _active_beams: Array[Dictionary] = []
var _active_bursts: Array[Dictionary] = []
var _active_afterimages: Array[Dictionary] = []
var _active_pillars: Array[Dictionary] = []
var _active_ink_seals: Array[Dictionary] = []
var _shake_start_ms := 0
var _shake_dur_ms := 0
var _shake_px := 0.0
var _flash_start_ms := 0
var _flash_dur_ms := 0
var _flash_col := Color(1.0, 0.92, 0.65, 0.0)
var _hitstop_until_ms := 0
var _hitstop_freeze_ms := 0
var _shockwaves: Array[Dictionary] = []
var _shockwave_layer: CanvasLayer
var _shockwave_rect: ColorRect
var _shockwave_mat: ShaderMaterial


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


class MapGroundFxLayer extends Node2D:
	var owner_renderer: Node2D
	func _draw() -> void:
		if owner_renderer != null:
			owner_renderer._draw_ground_fx(self)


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

	ground_fx_layer = MapGroundFxLayer.new()
	ground_fx_layer.owner_renderer = self
	ground_fx_layer.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	add_child(ground_fx_layer)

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

	# Pre-allocate 44 ambient mote slots (zero per-frame allocations).
	_ambient_motes.clear()
	for i in 44:
		var fx := fposmod(float(i) * 0.6180339 + 0.13, 1.0)
		var fy := fposmod(float(i) * 0.3719 + 0.09, 1.0)
		var spd := 0.025 + fposmod(float(i) * 0.071, 0.055)
		var ph := float(i) * 1.19
		_ambient_motes.append(Vector4(fx, fy, spd, ph))

	# Pre-allocate 240 crisp pixel particle slots (Qud-style ring buffer).
	_particles.clear()
	for _pi in MAX_PARTICLES:
		_particles.append({
			"alive": false, "x": 0.0, "y": 0.0, "vx": 0.0, "vy": 0.0,
			"grav": 0.0, "size": 3.0, "born_ms": 0, "life_ms": 280, "col": Color.WHITE,
		})

	# Subtle 2D shader distortion ring layer (strictly below UiLayer!).
	var sw_shader: Shader = load("res://shockwave.gdshader") as Shader
	if sw_shader != null:
		_shockwave_layer = CanvasLayer.new()
		_shockwave_layer.layer = 0
		add_child(_shockwave_layer)
		_shockwave_rect = ColorRect.new()
		_shockwave_rect.set_anchors_preset(Control.PRESET_FULL_RECT)
		_shockwave_rect.mouse_filter = Control.MOUSE_FILTER_IGNORE
		_shockwave_rect.color = Color(0, 0, 0, 0)
		_shockwave_rect.visible = false
		_shockwave_mat = ShaderMaterial.new()
		_shockwave_mat.shader = sw_shader
		_shockwave_rect.material = _shockwave_mat
		_shockwave_layer.add_child(_shockwave_rect)
	else:
		_shockwave_layer = null
		_shockwave_rect = null
		_shockwave_mat = null
	set_process(playing)


func clear_transient_caches() -> void:
	_role_badge_cache.clear()
	_intent_badge_cache.clear()
	combat_vfx.clear()
	floating_texts.clear()
	_active_beams.clear()
	_active_bursts.clear()
	_active_afterimages.clear()
	_active_pillars.clear()
	_active_ink_seals.clear()
	_shockwaves.clear()
	_entity_lunges.clear()
	_entity_slides.clear()
	_prev_entity_pos.clear()
	_entity_steps.clear()
	_entity_facing_left.clear()
	_entity_hit_flashes.clear()
	_last_map_sig = ""
	prev_hp.clear()


func cleanup_refs() -> void:
	playing = false
	set_process(false)
	index_textures.clear()
	_index_texture_lru.clear()
	ow_terrain_textures.clear()
	arch_tile_textures.clear()
	entity_textures.clear()
	clear_transient_caches()
	floor_tex = null
	wall_tex = null
	stairs_down_tex = null
	stairs_up_tex = null
	corpse_tex = null
	if terrain_layer != null:
		terrain_layer.owner_renderer = null
	if tile_layer != null:
		tile_layer.owner_renderer = null
	if ground_fx_layer != null:
		ground_fx_layer.owner_renderer = null
	if sprites_layer != null:
		sprites_layer.owner_renderer = null
	if overlay_layer != null:
		overlay_layer.owner_renderer = null
	theme = null
	sim = null


func set_atmosphere_state(biome_id: String, tod: String, in_ow: bool, w_id: String = "clear", s_id: String = "", f_id: String = "") -> void:
	var next_season := s_id.to_lower() if s_id != "" else season_id
	var changed := (biome_id != active_biome_id or tod != day_phase or in_ow != in_overworld_mode or w_id != weather_id or next_season != season_id or f_id != festival_id)
	active_biome_id = biome_id
	day_phase = tod
	in_overworld_mode = in_ow
	weather_id = w_id
	season_id = next_season
	festival_id = f_id
	if changed:
		if ground_fx_layer != null:
			ground_fx_layer.queue_redraw()
		if overlay_layer != null:
			overlay_layer.queue_redraw()


func _process(delta: float) -> void:
	if not playing:
		return
	var now := Time.get_ticks_msec()
	var active_fx := _step_phase18_vfx(delta, now)
	if not combat_vfx.is_empty() or not floating_texts.is_empty() or active_fx:
		var kept: Array[Dictionary] = []
		for v in combat_vfx:
			if now - int(v.start_ms) <= 320:
				kept.append(v)
		var had_vfx := (not combat_vfx.is_empty()) or (not _entity_lunges.is_empty()) or (not _entity_slides.is_empty()) or (not _entity_steps.is_empty()) or (not _entity_hit_flashes.is_empty())
		combat_vfx = kept
		overlay_layer.queue_redraw()
		if had_vfx or active_fx:
			sprites_layer.queue_redraw()
			if ground_fx_layer != null:
				ground_fx_layer.queue_redraw()
		return
	_idle_accum += delta
	if paused_by_modal:
		return
	var has_idle_anim := ambient_fx_enabled and (water_shimmer_enabled or weather_motes_enabled or aura_rings_enabled)
	if has_idle_anim:
		_ambient_time += delta
		_ambient_accum += delta
		if _ambient_accum >= 0.06:
			_ambient_accum = 0.0
			overlay_layer.queue_redraw()
			if ground_fx_layer != null:
				ground_fx_layer.queue_redraw()
	if _has_telegraph_overlay or not formation_zones.is_empty() or bool(tutorial_target.get("active", false)) or bool(pending_tap_tile.get("active", false)) or bool(long_press_preview.get("active", false)) or bool(targeting_dict.get("active", false)):
		_pulse_accum += delta
		if _pulse_accum >= 0.05:
			_pulse_accum = 0.0
			overlay_layer.queue_redraw()
	if entity_anim_enabled and _idle_accum >= 0.18:
		_idle_accum = 0.0
		sprites_layer.queue_redraw()


func set_playing(vis: bool) -> void:
	playing = vis
	set_process(vis)
	terrain_layer.visible = vis
	tile_layer.visible = vis
	if ground_fx_layer != null:
		ground_fx_layer.visible = vis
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
		if ground_fx_layer != null:
			ground_fx_layer.queue_redraw()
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
		if ground_fx_layer != null:
			ground_fx_layer.queue_redraw()
		sprites_layer.queue_redraw()
		overlay_layer.queue_redraw()


func pan_camera_screen_delta(screen_delta: Vector2) -> void:
	camera_pan_offset -= screen_delta / maxf(0.25, camera.zoom.x)
	var lim := Vector2(maxi(1, map_size.x), maxi(1, map_size.y)) * float(TILE) * 0.55
	camera_pan_offset.x = clampf(camera_pan_offset.x, -lim.x, lim.x)
	camera_pan_offset.y = clampf(camera_pan_offset.y, -lim.y, lim.y)
	camera.position = _player_world_pos + camera_pan_offset
	if playing:
		var nb := _visible_tile_bounds()
		if nb != _last_drawn_tile_bounds:
			terrain_layer.queue_redraw()
			tile_layer.queue_redraw()
		if ground_fx_layer != null:
			ground_fx_layer.queue_redraw()
		sprites_layer.queue_redraw()
		overlay_layer.queue_redraw()


func reset_camera_pan() -> void:
	camera_pan_offset = Vector2.ZERO
	camera.position = _player_world_pos
	if playing:
		terrain_layer.queue_redraw()
		tile_layer.queue_redraw()
		if ground_fx_layer != null:
			ground_fx_layer.queue_redraw()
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
	if sim.has_method("formation_zones"):
		formation_zones = sim.formation_zones()
	else:
		formation_zones = []
	_has_telegraph_overlay = false
	for ov in overlays:
		if str(ov.get("glyph", "")) == "!" and int(ov.get("palette_index", 0)) in [27, 29]:
			_has_telegraph_overlay = true
			break
	if not _has_telegraph_overlay:
		for ent in entities:
			if str(ent.get("intent_badge", "")) != "":
				_has_telegraph_overlay = true
				break
	entity_textures.resize(entities.size())
	var now := Time.get_ticks_msec()
	var cur_biome := sim.biome_id() if sim != null else active_biome_id
	var cur_ow := sim.in_overworld_map() if sim != null else in_overworld_mode
	var map_sig := "%dx%d|%s|%s" % [map_size.x, map_size.y, cur_biome, str(cur_ow)]
	if map_sig != _last_map_sig:
		_last_map_sig = map_sig
		_prev_entity_pos.clear()
		_entity_steps.clear()
		_entity_hit_flashes.clear()
		_entity_facing_left.clear()
		_entity_lunges.clear()
		_entity_slides.clear()
	var player_pos_now := _player_tile_pos
	for e in entities:
		if bool(e.is_player):
			player_pos_now = Vector2i(int(e.x), int(e.y))
			break
	var next_hp := {}
	var next_pos := {}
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
					_entity_hit_flashes[eid] = now
					if entity_anim_enabled and not _entity_slides.has(eid):
						var rec_off := Vector2(0.0, 4.0)
						if not bool(e.is_player) and player_pos_now.x >= 0:
							var rv := Vector2(float(int(e.x) - player_pos_now.x), float(int(e.y) - player_pos_now.y))
							rec_off = (rv.normalized() if rv.length_squared() > 0.01 else Vector2.RIGHT) * -6.0
						_entity_slides[eid] = {
							"offset": rec_off,
							"start_ms": now,
							"dur_ms": 75,
						}
		if eid >= 0 and bool(e.is_creature) and not bool(e.dead):
			var cur_pos := Vector2i(int(e.x), int(e.y))
			if _prev_entity_pos.has(eid):
				var old_pos: Vector2i = _prev_entity_pos[eid]
				var d := cur_pos - old_pos
				if d.x < 0:
					_entity_facing_left[eid] = true
				elif d.x > 0:
					_entity_facing_left[eid] = false
				if entity_anim_enabled and d != Vector2i.ZERO and maxi(absi(d.x), absi(d.y)) <= 2 and not _entity_slides.has(eid):
					_entity_steps[eid] = {
						"offset": Vector2(float(-d.x * TILE), float(-d.y * TILE)),
						"start_ms": now,
						"dur_ms": 95,
						"hop_px": 4.5,
					}
					if combat_vfx_mode >= 1 and not in_overworld_mode and _is_tile_visible(old_pos.x, old_pos.y) and old_pos.x >= 0 and old_pos.y >= 0 and old_pos.x < map_size.x and old_pos.y < map_size.y:
						var tc := tiles[old_pos.y * map_size.x + old_pos.x]
						var dust_col := Color.html("#c2b49a")
						if tc in [25, 26, 27, 35, 36]:
							dust_col = Color.html("#7cd8f0")
						elif tc in [33, 34]:
							dust_col = Color.html("#7ec482")
						_spawn_particles((float(old_pos.x) + 0.5) * float(TILE), (float(old_pos.y) + 0.82) * float(TILE), 3, dust_col, 34.0, 200, 25.0)
			next_pos[eid] = cur_pos
	prev_hp = next_hp
	_prev_entity_pos = next_pos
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
		if ground_fx_layer != null:
			ground_fx_layer.queue_redraw()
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
		var hit_pinned := cache_key.begins_with("ow_") or cache_key.begins_with("tile_") or cache_key.begins_with("surf_") or cache_key.begins_with("fac_") or cache_key.begins_with("orbit_sword_") or cache_key.begins_with("floor|") or cache_key.begins_with("wall|") or cache_key.begins_with("stairs_") or cache_key.begins_with("corpse|")
		if not hit_pinned and (_index_texture_lru.is_empty() or _index_texture_lru[_index_texture_lru.size() - 1] != cache_key):
			var old_i := _index_texture_lru.find(cache_key)
			if old_i >= 0:
				_index_texture_lru.remove_at(old_i)
			_index_texture_lru.append(cache_key)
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
	_index_texture_lru.append(cache_key)
	if _index_texture_lru.size() > MAX_INDEX_TEXTURES:
		var kept: Array[String] = []
		var to_drop := _index_texture_lru.size() - MAX_INDEX_TEXTURES
		for ck in _index_texture_lru:
			var is_pinned := ck.begins_with("ow_") or ck.begins_with("tile_") or ck.begins_with("surf_") or ck.begins_with("fac_") or ck.begins_with("orbit_sword_") or ck.begins_with("floor|") or ck.begins_with("wall|") or ck.begins_with("stairs_") or ck.begins_with("corpse|")
			if not is_pinned and to_drop > 0 and not (index_textures.get(ck) in entity_textures):
				index_textures.erase(ck)
				to_drop -= 1
			else:
				kept.append(ck)
		_index_texture_lru = kept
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
	_last_drawn_tile_bounds = b
	var fog_mod := Color(0.5, 0.5, 0.5, 1.0)
	var mw := map_size.x
	var mh := map_size.y
	var edge_dark := Color(0.06, 0.08, 0.11, 0.42)
	var ridge_hi := Color(0.95, 0.96, 0.92, 0.16)
	var bank_rim := Color(0.08, 0.12, 0.14, 0.34)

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
						canvas.draw_set_transform(Vector2(rect.position.x + TILE, rect.position.y), 0.0, Vector2(-1.0, 1.0))
						canvas.draw_texture_rect(atex, Rect2(0.0, 0.0, TILE, TILE), false, mod)
						canvas.draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)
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
						canvas.draw_set_transform(Vector2(rect.position.x + TILE, rect.position.y), 0.0, Vector2(-1.0, 1.0))
						canvas.draw_texture_rect(floor_tex, Rect2(0.0, 0.0, TILE, TILE), false, mod)
						canvas.draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)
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
	var now_ms := Time.get_ticks_msec()
	var now_s := now_ms * 0.003

	# Pass 1: grounded overlays (surfaces & sect facility emblems) under creatures/items/furniture
	for o in overlays:
		var sp_key := str(o.get("sprite", ""))
		if not (sp_key.begins_with("surf_") or sp_key.begins_with("fac_")):
			continue
		var ox := int(o.x)
		var oy := int(o.y)
		if ox < b.position.x or ox >= b.end.x or oy < b.position.y or oy >= b.end.y:
			continue
		var gtex := _load_index_sprite(sp_key)
		if gtex == null:
			continue
		var gseen := visible_cells[oy * map_size.x + ox] == 1
		var gmod := Color.WHITE if gseen else fog_mod
		var gx := float(ox * TILE)
		var gy := float(oy * TILE)
		if ambient_fx_enabled and water_shimmer_enabled and gseen:
			var phase := now_s * 1.15 + float(ox) * 0.73 + float(oy) * 1.19
			if sp_key == "surf_fire" or sp_key == "surf_magma_pool":
				gy += round(sin(phase * 2.1) * 0.8)
				gmod.a = 0.88 + 0.12 * (0.5 + 0.5 * sin(phase * 2.7))
			elif sp_key == "surf_water" or sp_key == "surf_spirit_spring":
				gx += round(sin(phase * 0.9) * 1.0)
			elif sp_key == "surf_poison_mist" or sp_key == "surf_steam_fog":
				gmod.a = 0.74 + 0.18 * (0.5 + 0.5 * sin(phase * 0.8))
		canvas.draw_texture_rect(gtex, Rect2(gx, gy, float(TILE), float(TILE)), false, gmod)

	# Pass 2: Y-sort tall overlays (overworld landmarks) & live entities
	var draw_list: Array[Dictionary] = []
	for o in overlays:
		var sp_key := str(o.get("sprite", ""))
		if sp_key == "" or sp_key.begins_with("surf_") or sp_key.begins_with("fac_"):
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
				"is_creature": false, "flip": false, "sway": 0.0,
			})

	for i in entities.size():
		var e: Dictionary = entities[i]
		if str(e.get("tags", "")).contains("xinmo_riding_hidden"):
			continue
		var ex := int(e.x)
		var ey := int(e.y)
		if ex < b.position.x or ex >= b.end.x or ey < b.position.y or ey >= b.end.y:
			continue
		var dead := bool(e.dead)
		var tex := corpse_tex if dead else entity_textures[i]
		if tex == null:
			continue
		var eid := int(e.get("id", i))
		var is_living_cr := (not dead) and bool(e.is_creature)
		var fp := maxi(1, int(e.get("footprint", 1)))
		var p_ord := 0 if dead else (2 if bool(e.is_creature) else 1)
		var bob := 0.0
		if is_living_cr and entity_anim_enabled:
			bob = round(sin(now_s + float(eid % 19)) * 0.9)
		var sway := 0.0
		if ambient_fx_enabled and entity_anim_enabled and not bool(e.is_creature):
			var sp_low := str(e.get("sprite", "")).to_lower()
			if ("herb" in sp_low) or ("lotus" in sp_low) or ("bamboo" in sp_low) or ("bonsai" in sp_low) or ("peach" in sp_low) or ("tree" in sp_low) or ("reeds" in sp_low):
				sway = round(sin(now_s * 0.7 + float(ex) * 0.9 + float(ey) * 0.5) * 1.0)
		var mod := Color.WHITE
		if is_living_cr and _entity_hit_flashes.has(eid):
			var f_age := now_ms - int(_entity_hit_flashes[eid])
			if f_age >= 0 and f_age <= 95:
				var f_frac := clampf(float(f_age) / 95.0, 0.0, 1.0)
				mod = Color(1.0, 1.0 - 0.48 * (1.0 - f_frac), 1.0, 1.0)
		var orbit_key := ""
		if is_living_cr:
			var tstr := str(e.get("tags", ""))
			for cand in ["orbit_sword_jade", "orbit_sword_gold", "orbit_sword_crimson", "orbit_sword_azure"]:
				if tstr.contains(cand):
					orbit_key = cand
					break
		draw_list.append({
			"y": ey + fp - 1, "pass": p_ord, "id": eid, "x": ex, "tex": tex,
			"mod": mod, "bob": bob, "fp": fp,
			"is_creature": is_living_cr,
			"flip": is_living_cr and bool(_entity_facing_left.get(eid, false)),
			"sway": sway,
			"orbit_key": orbit_key,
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
		var base_dw := float(TILE) * (float(tex.get_width()) / 48.0) * fp_w
		var base_dh := float(TILE) * (float(tex.get_height()) / 48.0) * fp_h
		var step_m := Vector4(0.0, 0.0, 1.0, 1.0)
		var is_cr := bool(item.get("is_creature", false))
		var anim_off := Vector2.ZERO
		if is_cr:
			var eid := int(item.id)
			step_m = _entity_step_motion(eid, now_ms)
			anim_off = _entity_anim_offset(eid)
		var dw := base_dw * step_m.z
		var dh := base_dh * step_m.w
		var cx := (float(item.x) + float(fp) * 0.5) * float(TILE) + anim_off.x + step_m.x + float(item.get("sway", 0.0))
		var px := cx - dw * 0.5
		var py := float(int(item.y) + 1) * float(TILE) - dh + float(item.bob) + anim_off.y + step_m.y
		var dst := Rect2(px, py, dw, dh)
		if bool(item.get("flip", false)):
			canvas.draw_set_transform(Vector2(cx, py), 0.0, Vector2(-1.0, 1.0))
			canvas.draw_texture_rect(tex, Rect2(-dw * 0.5, 0.0, dw, dh), false, item.mod)
			canvas.draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)
		else:
			canvas.draw_texture_rect(tex, dst, false, item.mod)
		var okey := str(item.get("orbit_key", ""))
		if okey != "":
			var otex := _load_index_sprite(okey)
			if otex != null:
				var o_ang := now_s * 0.95 + float(int(item.id) % 7) * 0.9
				var ox := cx + cos(o_ang) * 26.0 * float(fp)
				var oy := py + dh * 0.24 + sin(o_ang) * 9.0
				var rot := sin(o_ang) * 0.22 - 0.12
				canvas.draw_set_transform(Vector2(ox, oy), rot, Vector2.ONE)
				canvas.draw_texture_rect(otex, Rect2(-18.0, -18.0, 36.0, 36.0), false, Color.WHITE)
				canvas.draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)


func _draw_ground_fx(canvas: CanvasItem) -> void:
	if map_size == Vector2i.ZERO or not playing:
		return
	var b := _visible_tile_bounds()
	var mw := map_size.x
	var mh := map_size.y
	var now_ms := Time.get_ticks_msec()
	var t_s := float(now_ms) * 0.0022
	var has_tiles := tiles.size() >= mw * mh and visible_cells.size() >= mw * mh

	if not in_overworld_mode and has_tiles:
		var edge_tuft := Color(0.22, 0.42, 0.25, 0.44)
		var edge_tuft_fog := Color(0.14, 0.24, 0.16, 0.24)
		var crack_col := Color(0.05, 0.06, 0.09, 0.20)
		var pebble_col := Color(0.76, 0.72, 0.62, 0.18)
		var ao_col := Color(0.0, 0.0, 0.0, 0.22)
		for y in range(b.position.y, b.end.y):
			var row_off := y * mw
			for x in range(b.position.x, b.end.x):
				var i := row_off + x
				var code := tiles[i]
				if code == 0:
					continue
				var seen := visible_cells[i] == 1
				var rect := Rect2(x * TILE, y * TILE, TILE, TILE)
				if code == 2 or code == 20:
					# 2.5D connected wall capstones + south/east cast shadows under sprites
					if shadows_enabled:
						if y > 0 and tiles[(y - 1) * mw + x] != 2 and tiles[(y - 1) * mw + x] != 20:
							canvas.draw_rect(Rect2(rect.position.x, rect.position.y, TILE, 2.0), Color(0.82, 0.88, 0.92, 0.20), true)
						if y + 1 < mh:
							var si := (y + 1) * mw + x
							if tiles[si] != 0 and tiles[si] != 2 and tiles[si] != 20:
								canvas.draw_rect(Rect2(x * TILE, (y + 1) * TILE, TILE, 10.0), Color(0.0, 0.0, 0.0, 0.30), true)
						if x + 1 < mw:
							var ei := row_off + x + 1
							if tiles[ei] != 0 and tiles[ei] != 2 and tiles[ei] != 20:
								canvas.draw_rect(Rect2((x + 1) * TILE, y * TILE, 6.0, TILE), Color(0.0, 0.0, 0.0, 0.16), true)
					continue
				# Concave corner ambient occlusion next to walls
				if shadows_enabled:
					var n_wall := (y > 0 and (tiles[(y - 1) * mw + x] == 2 or tiles[(y - 1) * mw + x] == 20))
					var w_wall := (x > 0 and (tiles[row_off + x - 1] == 2 or tiles[row_off + x - 1] == 20))
					var e_wall := (x + 1 < mw and (tiles[row_off + x + 1] == 2 or tiles[row_off + x + 1] == 20))
					if n_wall and w_wall:
						canvas.draw_rect(Rect2(rect.position.x, rect.position.y, 6.0, 6.0), ao_col, true)
					if n_wall and e_wall:
						canvas.draw_rect(Rect2(rect.position.x + TILE - 6.0, rect.position.y, 6.0, 6.0), ao_col, true)
				# Soft grass-tuft fringe transitions onto ground/path tiles
				if code in [1, 21, 38, 40]:
					var tc_col := edge_tuft if seen else edge_tuft_fog
					if y > 0 and (tiles[(y - 1) * mw + x] == 33 or tiles[(y - 1) * mw + x] == 34):
						canvas.draw_rect(Rect2(rect.position.x + 6.0, rect.position.y, 3.0, 3.0), tc_col, true)
						canvas.draw_rect(Rect2(rect.position.x + 21.0, rect.position.y + 1.0, 3.0, 3.0), tc_col, true)
						canvas.draw_rect(Rect2(rect.position.x + 36.0, rect.position.y, 3.0, 3.0), tc_col, true)
					if y + 1 < mh and (tiles[(y + 1) * mw + x] == 33 or tiles[(y + 1) * mw + x] == 34):
						canvas.draw_rect(Rect2(rect.position.x + 9.0, rect.position.y + TILE - 3.0, 3.0, 3.0), tc_col, true)
						canvas.draw_rect(Rect2(rect.position.x + 24.0, rect.position.y + TILE - 4.0, 3.0, 3.0), tc_col, true)
						canvas.draw_rect(Rect2(rect.position.x + 38.0, rect.position.y + TILE - 3.0, 3.0, 3.0), tc_col, true)
					if x > 0 and (tiles[row_off + x - 1] == 33 or tiles[row_off + x - 1] == 34):
						canvas.draw_rect(Rect2(rect.position.x, rect.position.y + 8.0, 3.0, 3.0), tc_col, true)
						canvas.draw_rect(Rect2(rect.position.x + 1.0, rect.position.y + 23.0, 3.0, 3.0), tc_col, true)
						canvas.draw_rect(Rect2(rect.position.x, rect.position.y + 37.0, 3.0, 3.0), tc_col, true)
					if x + 1 < mw and (tiles[row_off + x + 1] == 33 or tiles[row_off + x + 1] == 34):
						canvas.draw_rect(Rect2(rect.position.x + TILE - 3.0, rect.position.y + 10.0, 3.0, 3.0), tc_col, true)
						canvas.draw_rect(Rect2(rect.position.x + TILE - 4.0, rect.position.y + 25.0, 3.0, 3.0), tc_col, true)
						canvas.draw_rect(Rect2(rect.position.x + TILE - 3.0, rect.position.y + 39.0, 3.0, 3.0), tc_col, true)
				# Sparse deterministic ground micro-speckles (cracks/pebbles)
				if code in [1, 21, 38]:
					var h := (x * 37 + y * 73) & 15
					if h == 0:
						canvas.draw_rect(Rect2(rect.position.x + 12.0, rect.position.y + 18.0, 6.0, 1.0), crack_col, true)
						canvas.draw_rect(Rect2(rect.position.x + 17.0, rect.position.y + 19.0, 3.0, 1.0), crack_col, true)
					elif h == 5:
						canvas.draw_rect(Rect2(rect.position.x + 30.0, rect.position.y + 32.0, 2.0, 2.0), pebble_col, true)
						canvas.draw_rect(Rect2(rect.position.x + 33.0, rect.position.y + 34.0, 2.0, 1.0), crack_col, true)
				# Animated water shimmer & hot-spring steam (real local water codes: 25, 26, 27, 35, 36)
				if ambient_fx_enabled and water_shimmer_enabled and seen:
					if code == 26:
						# SwiftRiver: 2-phase sliding current glint dashes
						var dx1 := fposmod(float(x * 13 + y * 7) + t_s * 22.0, 32.0)
						var dx2 := fposmod(float(x * 7 + y * 19) + t_s * 16.0 + 16.0, 34.0)
						canvas.draw_rect(Rect2(rect.position.x + 4.0 + dx1, rect.position.y + 14.0, 9.0, 2.0), Color(0.78, 0.96, 1.0, 0.34), true)
						canvas.draw_rect(Rect2(rect.position.x + 3.0 + dx2, rect.position.y + 30.0, 7.0, 2.0), Color(0.68, 0.92, 1.0, 0.26), true)
					elif code == 25 or code == 35:
						var wave := sin(t_s * 1.4 + float(x) * 1.7 + float(y) * 0.9)
						if wave > 0.22:
							var wx := rect.position.x + 8.0 + fposmod(float(x * 13 + y * 7) + t_s * 10.0, 26.0)
							var wy := rect.position.y + 12.0 + float((x * 5 + y * 11) % 24)
							canvas.draw_rect(Rect2(wx, wy, 7.0, 2.0), Color(0.76, 0.96, 1.0, 0.24 + 0.16 * wave), true)
					elif code == 36:
						var lp := fposmod(t_s * 0.45 + float(x * 3 + y * 5) * 0.21, 1.0)
						var r_c := Vector2(rect.position.x + 24.0, rect.position.y + 26.0)
						canvas.draw_arc(r_c, 4.0 + lp * 13.0, 0.0, TAU, 16, Color(0.78, 0.96, 1.0, 0.26 * (1.0 - lp)), 1.0)
					elif code == 27:
						# HotSpring: warm turquoise shimmer + rising pale steam wisps
						var sp := fposmod(t_s * 0.5 + float(x * 11 + y * 7) * 0.19, 1.0)
						var sx := rect.position.x + 14.0 + sin(t_s * 1.2 + float(x + y)) * 5.0
						var sy := rect.position.y + 30.0 - sp * 22.0
						canvas.draw_rect(Rect2(rect.position.x + 10.0, rect.position.y + 22.0, 28.0, 12.0), Color(0.55, 0.96, 0.92, 0.08 + 0.04 * sin(t_s + float(x))), true)
						canvas.draw_rect(Rect2(sx, sy, 8.0, 3.0), Color(0.92, 0.98, 0.96, 0.28 * (1.0 - sp)), true)

	# Grounded creature contact shadows & pulsing Dao Realm / Weiya / Boss aura rings
	for i in entities.size():
		var e: Dictionary = entities[i]
		if not bool(e.is_creature) or bool(e.dead):
			continue
		var tags := str(e.get("tags", ""))
		if tags.contains("xinmo_riding_hidden"):
			continue
		var ex := int(e.x)
		var ey := int(e.y)
		if ex < b.position.x or ex >= b.end.x or ey < b.position.y or ey >= b.end.y:
			continue
		var eid := int(e.get("id", i))
		var fp := maxi(1, int(e.get("footprint", 1)))
		var g_off := _entity_ground_step_offset(eid, now_ms)
		var anim_off := _entity_anim_offset(eid)
		var foot_x := (float(ex) + float(fp) * 0.5) * float(TILE) + anim_off.x + g_off.x
		var foot_y := float(ey + fp) * float(TILE) - 4.0 + anim_off.y + g_off.y

		# Soft contact shadow oval (shrinks slightly during hop peak)
		if shadows_enabled:
			var hop_shrink := clampf(1.0 + g_off.z * 0.04, 0.72, 1.0)
			var sh_rx := float(fp) * 14.0 * hop_shrink
			var sh_ry := float(fp) * 4.2 * hop_shrink
			canvas.draw_rect(Rect2(foot_x - sh_rx, foot_y - sh_ry * 0.5, sh_rx * 2.0, sh_ry), Color(0.0, 0.0, 0.0, 0.34), true)
			canvas.draw_rect(Rect2(foot_x - sh_rx * 0.72, foot_y - sh_ry * 0.8, sh_rx * 1.44, sh_ry * 1.6), Color(0.0, 0.0, 0.0, 0.16), true)

		# Pulsing Dao Realm / Weiya / Boss aura ring under feet
		if not aura_rings_enabled:
			continue
		var aura_col := Color(0, 0, 0, 0)
		var aura_col2 := Color(0, 0, 0, 0)
		var double_ring := false
		if tags.contains("aura_immortal"):
			aura_col = Color.html("#f5dc78")
			aura_col2 = Color.html("#52ecd8")
			double_ring = true
		elif tags.contains("aura_dao_core"):
			aura_col = Color.html("#ffd97d")
			aura_col2 = Color.html("#5ce8ff")
			double_ring = true
		elif tags.contains("aura_golden_supreme"):
			aura_col = Color.html("#f5cf64")
			aura_col2 = Color.html("#fff0b5")
			double_ring = true
		elif tags.contains("aura_reversed"):
			aura_col = Color.html("#c8d8ff")
			aura_col2 = Color.html("#9b6ef3")
			double_ring = true
		elif tags.contains("aura_unleashed"):
			aura_col = Color.html("#5ce8ff")
			aura_col2 = Color.html("#f5d264")
			double_ring = true
		elif tags.contains("aura_demonic"):
			aura_col = Color.html("#e84558")
		elif tags.contains("aura_golden"):
			aura_col = Color.html("#f0c450")
		elif tags.contains("aura_mad"):
			aura_col = Color.html("#b878f0")
		elif fp >= 2 or str(e.get("role_badge", "")) == "nemesis":
			aura_col = Color.html("#e84a48")
			aura_col2 = Color.html("#f5cf64")
			double_ring = (fp >= 2)
		if aura_col.a > 0.0:
			var ph := t_s * 1.8 + float(eid % 13) * 0.7
			var pulse := 0.5 + 0.5 * sin(ph)
			var rx_a := float(fp) * 18.0 + pulse * 3.5
			var ry_a := float(fp) * 6.8 + pulse * 1.2
			var jx := (sin(t_s * 9.0 + float(eid)) * 1.5) if tags.contains("aura_mad") else 0.0
			canvas.draw_set_transform(Vector2(foot_x + jx, foot_y - 1.0), 0.0, Vector2(1.0, ry_a / maxf(1.0, rx_a)))
			canvas.draw_circle(Vector2.ZERO, rx_a * 0.94, Color(aura_col.r, aura_col.g, aura_col.b, 0.17))
			canvas.draw_arc(Vector2.ZERO, rx_a, 0.0, TAU, 24, Color(aura_col.r, aura_col.g, aura_col.b, 0.62 + 0.30 * pulse), 2.4)
			if double_ring:
				canvas.draw_arc(Vector2.ZERO, rx_a * 1.28, 0.0, TAU, 24, Color(aura_col2.r, aura_col2.g, aura_col2.b, 0.45 + 0.30 * (1.0 - pulse)), 1.8)
			canvas.draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)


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

	# Floor texture variation, optional grid, and fallback stairs glyphs (wall shadows moved to ground_fx_layer)
	for y in range(b.position.y, b.end.y):
		var row_off := y * map_size.x
		for x in range(b.position.x, b.end.x):
			var i := row_off + x
			var code := tiles[i]
			if code == 0:
				continue
			var rect := Rect2(x * TILE, y * TILE, TILE, TILE)
			if code == 1 and ((x * 11 + y * 17) % 13 == 0):
				canvas.draw_rect(rect, Color(0.0, 0.0, 0.0, 0.06), true)
			if show_tile_grid and camera.zoom.x >= 0.65 and visible_cells[i] == 1:
				canvas.draw_rect(rect, Color(1.0, 1.0, 1.0, 0.07), false, 1.0)

			if (code == 3 and not has_sd_tex) or (code == 4 and not has_su_tex):
				var seen := visible_cells[i] == 1
				var glyph := ">" if code == 3 else "<"
				var scol := c_stairs if seen else dim_col
				canvas.draw_string(font, rect.position + Vector2(TILE * 0.25, TILE * 0.75), glyph, HORIZONTAL_ALIGNMENT_LEFT, -1, int(TILE * 0.72), scol)

	# Live formation/array rune perimeters, ley-line links, Array Eye reticles, and status pills.
	if not formation_zones.is_empty():
		var fpulse := 0.5 + 0.5 * sin(float(now_ms) * 0.005)
		var spark_t := fposmod(float(now_ms) * 0.0007, 1.0)
		for fz in formation_zones:
			var fx := int(fz.get("x", 0))
			var fy := int(fz.get("y", 0))
			var fr := int(fz.get("radius", 1))
			if fx + fr < b.position.x or fx - fr >= b.end.x or fy + fr < b.position.y or fy - fr >= b.end.y:
				continue
			var fkind := str(fz.get("kind", ""))
			var fhostile := bool(fz.get("hostile", false))
			var fcol: Color
			if fhostile:
				fcol = Color(0.95, 0.28, 0.26, 1.0)
			elif fkind == "sealing_array" or fkind == "sealing_cage":
				fcol = Color(0.92, 0.42, 0.30, 1.0)
			elif fkind == "defensive_ward":
				fcol = Color(0.95, 0.78, 0.36, 1.0)
			elif fkind == "lightning_trap" or fkind == "lightning_rod":
				fcol = Color(0.28, 0.85, 0.92, 1.0)
			elif fkind == "teleport_beacon":
				fcol = Color(0.88, 0.92, 1.0, 1.0)
			elif fkind == "illusion_veil":
				fcol = Color(0.45, 0.72, 0.95, 1.0)
			else:
				fcol = theme.slot_color(int(fz.get("palette_index", 22)))
			var frect := Rect2(float((fx - fr) * TILE), float((fy - fr) * TILE), float((fr * 2 + 1) * TILE), float((fr * 2 + 1) * TILE))
			canvas.draw_rect(frect, Color(fcol.r, fcol.g, fcol.b, 0.045 + 0.04 * fpulse), true)
			canvas.draw_rect(frect.grow(-1.5), Color(fcol.r, fcol.g, fcol.b, 0.34 + 0.26 * fpulse), false, 1.5)
			var cl := minf(12.0, TILE * 0.38)
			var c_col := Color(fcol.r, fcol.g, fcol.b, 0.85)
			var tl := frect.position + Vector2(1.5, 1.5)
			var tr := Vector2(frect.end.x - 1.5, frect.position.y + 1.5)
			var bl := Vector2(frect.position.x + 1.5, frect.end.y - 1.5)
			var br := frect.end - Vector2(1.5, 1.5)
			canvas.draw_line(tl, tl + Vector2(cl, 0), c_col, 2.2)
			canvas.draw_line(tl, tl + Vector2(0, cl), c_col, 2.2)
			canvas.draw_line(tr, tr + Vector2(-cl, 0), c_col, 2.2)
			canvas.draw_line(tr, tr + Vector2(0, cl), c_col, 2.2)
			canvas.draw_line(bl, bl + Vector2(cl, 0), c_col, 2.2)
			canvas.draw_line(bl, bl + Vector2(0, -cl), c_col, 2.2)
			canvas.draw_line(br, br + Vector2(-cl, 0), c_col, 2.2)
			canvas.draw_line(br, br + Vector2(0, -cl), c_col, 2.2)
			var fcenter := Vector2((fx + 0.5) * TILE, (fy + 0.5) * TILE)
			if fhostile:
				var hr := TILE * (0.42 + 0.08 * fpulse)
				canvas.draw_line(fcenter + Vector2(0, -hr), fcenter + Vector2(hr, 0), c_col, 2.0)
				canvas.draw_line(fcenter + Vector2(hr, 0), fcenter + Vector2(0, hr), c_col, 2.0)
				canvas.draw_line(fcenter + Vector2(0, hr), fcenter + Vector2(-hr, 0), c_col, 2.0)
				canvas.draw_line(fcenter + Vector2(-hr, 0), fcenter + Vector2(0, -hr), c_col, 2.0)
			var flinks = fz.get("links", [])
			if flinks is Array:
				for lk in flinks:
					if lk is Vector2i:
						var lkv: Vector2i = lk
						var lx: int = lkv.x
						var ly: int = lkv.y
						if fx < lx or (fx == lx and fy < ly):
							var lcenter := Vector2((lx + 0.5) * TILE, (ly + 0.5) * TILE)
							canvas.draw_line(fcenter, lcenter, Color(fcol.r, fcol.g, fcol.b, 0.55 + 0.25 * fpulse), 1.8)
							var sp_pos := fcenter.lerp(lcenter, spark_t)
							canvas.draw_circle(sp_pos, 3.0, Color(1.0, 0.96, 0.72, 0.92))
			var fbadge := str(fz.get("badge", ""))
			if fbadge != "" and camera.zoom.x >= 0.75:
				var fsz := font.get_string_size(fbadge, HORIZONTAL_ALIGNMENT_LEFT, -1, 10)
				var fbw := fsz.x + 8.0
				var fbx := fcenter.x - fbw * 0.5
				var fby := float((fy + 1) * TILE) + 1.0
				canvas.draw_rect(Rect2(fbx, fby, fbw, 14.0), Color(0.05, 0.07, 0.11, 0.88), true)
				canvas.draw_rect(Rect2(fbx, fby, fbw, 14.0), Color(fcol.r, fcol.g, fcol.b, 0.82), false, 1.0)
				canvas.draw_string(font, Vector2(fbx + 4.0, fby + 11.0), fbadge, HORIZONTAL_ALIGNMENT_LEFT, -1, 10, hi_col)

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
		elif not has_sp and oglyph != "" and oglyph != " ":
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
			if str(e.get("tags", "")).contains("xinmo_riding_hidden"):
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
	_draw_phase18_vfx(canvas, now_ms)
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

	# Batch 2: Overhead 1-turn enemy intent telegraph icons (always visible in combat).
	if camera.zoom.x >= 0.52:
		for e in entities:
			var ibadge := str(e.get("intent_badge", ""))
			if ibadge == "" or bool(e.get("dead", false)):
				continue
			var ix_i := int(e.x)
			var iy_i := int(e.y)
			if ix_i < b.position.x or ix_i >= b.end.x or iy_i < b.position.y or iy_i >= b.end.y:
				continue
			var itex := _get_intent_badge_tex(ibadge)
			if itex != null:
				var bob_y := -2.0 * absf(sin(float(now_ms) * 0.008))
				canvas.draw_texture_rect(itex, Rect2(float(ix_i * TILE + 1), float(iy_i * TILE + 1) + bob_y, 16.0, 16.0), false)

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
		# Off-screen clamped directional edge beacon so players never rely on raw [x,y] coordinates.
		var vp_sz := get_viewport_rect().size
		if vp_sz.x > 80.0 and vp_sz.y > 80.0:
			var zoom_v := maxf(0.2, camera.zoom.x)
			var world_center := Vector2(rx + float(TILE) * 0.5, ry + float(TILE) * 0.5)
			var screen_pt := (world_center - camera.position) * zoom_v + vp_sz * 0.5
			var pad_x := 88.0
			var pad_y := 88.0
			if screen_pt.x < pad_x or screen_pt.x > vp_sz.x - pad_x or screen_pt.y < pad_y or screen_pt.y > vp_sz.y - pad_y:
				var cx_pt := vp_sz * 0.5
				var dir_v := (screen_pt - cx_pt).normalized()
				var clamped_s := Vector2(
					clampf(screen_pt.x, pad_x, vp_sz.x - pad_x),
					clampf(screen_pt.y, pad_y, vp_sz.y - pad_y)
				)
				var local_pt := (clamped_s - vp_sz * 0.5) / zoom_v + camera.position
				var arrow_ch := "->" if dir_v.x >= 0.4 else ("<-" if dir_v.x <= -0.4 else ("v" if dir_v.y >= 0.0 else "^"))
				var edge_txt := "%s %s" % [arrow_ch, tlabel if tlabel != "" else "Target"]
				var esz := font.get_string_size(edge_txt, HORIZONTAL_ALIGNMENT_LEFT, -1, 11)
				var ew := esz.x + 12.0
				var ex := local_pt.x - ew * 0.5
				var ey := local_pt.y - 9.0
				canvas.draw_rect(Rect2(ex, ey, ew, 18.0), Color(0.08, 0.07, 0.04, 0.94), true)
				canvas.draw_rect(Rect2(ex, ey, ew, 18.0), Color(1.0, 0.86, 0.34, 0.96), false, 1.5)
				canvas.draw_string(font, Vector2(ex + 6.0, ey + 13.0), edge_txt, HORIZONTAL_ALIGNMENT_LEFT, -1, 11, Color(1.0, 0.94, 0.62, 1.0))

	if architect_preview_tile.x >= 0 and architect_preview_tile.y >= 0:
		var ap_rect := Rect2(architect_preview_tile.x * TILE, architect_preview_tile.y * TILE, TILE, TILE)
		var ap_fill := Color(0.35, 0.86, 0.65, 0.28) if architect_preview_valid else Color(0.92, 0.32, 0.32, 0.28)
		var ap_edge := Color(0.35, 0.86, 0.65, 0.90) if architect_preview_valid else Color(0.92, 0.32, 0.32, 0.90)
		canvas.draw_rect(ap_rect, ap_fill, true)
		canvas.draw_rect(ap_rect, ap_edge, false, 2.0)

	# Ambient water shimmer, day/night mood lighting & biome-aware floating motes
	if ambient_fx_enabled and weather_motes_enabled and not in_overworld_mode and map_size.x > 0 and map_size.y > 0:
		_draw_atmosphere_overlay(canvas, now_ms)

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
		elif kind == "crit":
			col = Color(1.0, 0.88, 0.28)
			fsize = 16
		elif kind == "callout":
			col = Color(1.0, 0.94, 0.58)
			fsize = 15
		elif kind == "smash":
			col = Color(1.0, 0.52, 0.24)
			fsize = 15
		elif kind == "status":
			col = Color(0.42, 0.92, 1.0)
			fsize = 13
		var alpha := (1.0 - frac * frac) * (0.90 if kind == "persona" else 1.0)
		col.a = alpha
		var txt := str(ft.get("text", ""))
		canvas.draw_string(font, Vector2(fx + 1.0, fy + 1.0), txt, HORIZONTAL_ALIGNMENT_LEFT, -1, fsize, Color(0.03, 0.04, 0.06, alpha * 0.85))
		canvas.draw_string(font, Vector2(fx, fy), txt, HORIZONTAL_ALIGNMENT_LEFT, -1, fsize, col)
		alive_ft.append(ft)
	floating_texts = alive_ft


func push_floating_text(tx: int, ty: int, text: String, kind: String) -> void:
	if not floating_numbers_enabled:
		return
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
		"storyteller": return Color.html("#f0805c")
		"physician": return Color.html("#6ee6d4")
		"mentor": return Color.html("#f2da8c")
		"examiner": return Color.html("#f5cf64")
		"recruiter": return Color.html("#58e6d2")
		"imperial": return Color.html("#f5d784")
		"nemesis": return Color.html("#ff5a6e")
		"elite": return Color.html("#ff8c42")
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
		"storyteller":
			# Crimson shuoshu drum & rosewood clapper
			fill.call(3, 5, 10, 11, Color.html("#c83d38"))
			fill.call(4, 6, 9, 10, Color.html("#f5e6be"))
			fill.call(6, 7, 7, 8, Color.html("#c83d38"))
			fill.call(11, 3, 12, 12, Color.html("#e8a45c"))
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
		"elite":
			# Crimson-gold spiked star emblem
			fill.call(7, 2, 8, 13, accent)
			fill.call(2, 7, 13, 8, accent)
			fill.call(5, 5, 10, 10, accent)
			fill.call(6, 6, 9, 9, Color.html("#fff0b5"))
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


func _intent_badge_color(intent_key: String) -> Color:
	match intent_key:
		"rush": return Color.html("#ff5a4a")
		"aim": return Color.html("#ff4f6a")
		"heal": return Color.html("#5ee896")
		"brace": return Color.html("#6cc2f5")
		"array": return Color.html("#f5c84c")
		"alarm": return Color.html("#f2a444")
		"flee": return Color.html("#c4cbd4")
		_: return Color.html("#f5d784")


func _get_intent_badge_tex(intent_key: String) -> Texture2D:
	if _intent_badge_cache.has(intent_key):
		return _intent_badge_cache[intent_key] as Texture2D
	var img := Image.create(16, 16, false, Image.FORMAT_RGBA8)
	img.fill(Color(0, 0, 0, 0))
	var accent := _intent_badge_color(intent_key)
	var bg := Color(0.06, 0.04, 0.06, 0.94)
	for y in 16:
		for x in 16:
			var edge := (x == 0 or x == 15 or y == 0 or y == 15)
			var corner := (x == 0 or x == 15) and (y == 0 or y == 15)
			if corner:
				continue
			img.set_pixel(x, y, accent if edge else bg)
	var fill := func(x0: int, y0: int, x1: int, y1: int, col: Color) -> void:
		for py in range(y0, y1 + 1):
			for px in range(x0, x1 + 1):
				if px >= 1 and px <= 14 and py >= 1 and py <= 14:
					img.set_pixel(px, py, col)
	match intent_key:
		"rush":
			# Exclamation bolt (bull-rush windup)
			fill.call(7, 3, 8, 9, accent)
			fill.call(6, 3, 9, 6, Color.html("#fff0d4"))
			fill.call(7, 11, 8, 12, accent)
		"aim":
			# Red crosshair reticle
			fill.call(4, 7, 11, 8, accent)
			fill.call(7, 4, 8, 11, accent)
			fill.call(5, 5, 10, 5, accent)
			fill.call(5, 10, 10, 10, accent)
			fill.call(7, 7, 8, 8, Color.html("#fff2f2"))
		"heal":
			# Emerald drop / cross
			fill.call(7, 3, 8, 12, accent)
			fill.call(4, 7, 11, 8, accent)
			fill.call(7, 7, 8, 8, Color.html("#eafff2"))
		"brace":
			# Blue tower shield
			fill.call(4, 3, 11, 9, accent)
			fill.call(5, 10, 10, 11, accent)
			fill.call(7, 12, 8, 12, accent)
			fill.call(5, 4, 6, 8, Color.html("#d8f2ff"))
		"array":
			# Golden diamond rune
			fill.call(7, 3, 8, 12, accent)
			fill.call(3, 7, 12, 8, accent)
			fill.call(5, 5, 10, 10, accent)
			fill.call(6, 6, 9, 9, bg)
			fill.call(7, 7, 8, 8, Color.html("#fff8cf"))
		"alarm":
			# Bronze temple bell
			fill.call(6, 4, 9, 5, accent)
			fill.call(4, 6, 11, 10, accent)
			fill.call(3, 10, 12, 11, Color.html("#ffd98c"))
			fill.call(7, 12, 8, 12, Color.html("#fff0cf"))
		"flee":
			# Swift retreating chevrons
			fill.call(4, 7, 11, 8, accent)
			fill.call(9, 5, 10, 10, accent)
			fill.call(11, 6, 12, 9, accent)
		_:
			fill.call(7, 4, 8, 9, accent)
			fill.call(7, 11, 8, 12, accent)
	var tex := ImageTexture.create_from_image(img)
	_intent_badge_cache[intent_key] = tex
	return tex


func _draw_atmosphere_overlay(canvas: CanvasItem, now_ms: int) -> void:
	var vp := get_viewport_rect().size
	if camera == null or vp.x <= 1.0 or vp.y <= 1.0:
		return
	var z := maxf(0.1, camera.zoom.x)
	var half := (vp * 0.5) / z
	var cam_tl := camera.position - half
	var view_rect := Rect2(cam_tl, half * 2.0)
	var t_s := float(now_ms) * 0.0022
	var b_low := active_biome_id.to_lower()
	var vis_b := _visible_tile_bounds()

	# 1. Subtle Dawn / Dusk / Night screen-space mood wash + warm lantern halo around player
	var mood_col := Color(0, 0, 0, 0)
	if day_phase == "dawn":
		mood_col = Color(0.95, 0.62, 0.42, 0.065)
	elif day_phase == "dusk":
		mood_col = Color(0.68, 0.34, 0.38, 0.095)
	elif day_phase == "night":
		mood_col = Color(0.06, 0.09, 0.24, 0.16)
	if mood_col.a > 0.0:
		canvas.draw_rect(view_rect, mood_col, true)
	if (day_phase == "night" or day_phase == "dusk") and _player_tile_pos.x >= 0:
		var pcenter := (Vector2(_player_tile_pos) + Vector2(0.5, 0.5)) * float(TILE)
		var pulse := 0.95 + 0.05 * sin(t_s * 1.8)
		var p_str := 1.0 if day_phase == "night" else 0.52
		canvas.draw_circle(pcenter, float(TILE) * 3.4 * pulse, Color(1.0, 0.78, 0.40, 0.025 * p_str))
		canvas.draw_circle(pcenter, float(TILE) * 2.5 * pulse, Color(1.0, 0.82, 0.46, 0.032 * p_str))
		canvas.draw_circle(pcenter, float(TILE) * 1.7 * pulse, Color(1.0, 0.86, 0.54, 0.038 * p_str))
		canvas.draw_circle(pcenter, float(TILE) * 0.95 * pulse, Color(1.0, 0.92, 0.68, 0.044 * p_str))

	# 1b. Dynamic warm light pools around world light sources (capped at 24 visible lights)
	var is_dark_biome := ("cavern" in b_low) or ("crypt" in b_low) or ("realm" in b_low) or ("tomb" in b_low) or ("ruin" in b_low) or ("diyu" in b_low) or ("nether" in b_low) or ("volcan" in b_low) or ("dungeon" in b_low)
	var light_strength := 1.0 if day_phase == "night" else (0.68 if (day_phase == "dusk" or is_dark_biome) else 0.32)
	var light_count := 0
	for e in entities:
		if light_count >= 24:
			break
		if bool(e.is_creature):
			continue
		var lx := int(e.x)
		var ly := int(e.y)
		if lx < vis_b.position.x or lx >= vis_b.end.x or ly < vis_b.position.y or ly >= vis_b.end.y:
			continue
		var sp := str(e.get("sprite", "")).to_lower()
		var lcol := Color(0, 0, 0, 0)
		if ("furn_lantern" in sp) or ("furn_brazier" in sp) or ("furn_incense_brazier" in sp) or ("furn_campfire" in sp) or ("furn_bagua_pill_furnace" in sp):
			lcol = Color(1.0, 0.74, 0.32, 1.0)
		elif ("furn_spirit_pillar" in sp) or ("furn_ascension_pool" in sp) or ("furn_celestial_gate" in sp) or ("furn_jade_bed" in sp):
			lcol = Color(0.42, 0.94, 0.84, 1.0)
		elif "furn_yaochi_peach_tree" in sp:
			lcol = Color(1.0, 0.74, 0.84, 1.0)
		if lcol.a > 0.0:
			var lc := Vector2((float(lx) + 0.5) * float(TILE), (float(ly) + 0.45) * float(TILE))
			var flick := 0.94 + 0.06 * sin(t_s * 3.1 + float(lx * 7 + ly * 13))
			canvas.draw_circle(lc, float(TILE) * 2.4 * flick, Color(lcol.r, lcol.g, lcol.b, 0.036 * light_strength))
			canvas.draw_circle(lc, float(TILE) * 1.8 * flick, Color(lcol.r, lcol.g, lcol.b, 0.042 * light_strength))
			canvas.draw_circle(lc, float(TILE) * 1.25 * flick, Color(lcol.r, lcol.g, lcol.b, 0.048 * light_strength))
			canvas.draw_circle(lc, float(TILE) * 0.75 * flick, Color(lcol.r, lcol.g, lcol.b, 0.056 * light_strength))
			light_count += 1
	for ov in overlays:
		if light_count >= 24:
			break
		var ox := int(ov.x)
		var oy := int(ov.y)
		if ox < vis_b.position.x or ox >= vis_b.end.x or oy < vis_b.position.y or oy >= vis_b.end.y:
			continue
		var og := str(ov.get("glyph", ""))
		var op := int(ov.get("palette_index", 0))
		var ocol := Color(0, 0, 0, 0)
		if og == "^" and op == 28:
			ocol = Color(1.0, 0.54, 0.22, 1.0)
		elif og == "&" and op == 27:
			ocol = Color(1.0, 0.40, 0.18, 1.0)
		elif og == "*" and (op == 29 or op == 31):
			ocol = Color(0.46, 0.96, 0.88, 1.0)
		if ocol.a > 0.0:
			var oc := Vector2((float(ox) + 0.5) * float(TILE), (float(oy) + 0.5) * float(TILE))
			var flick := 0.92 + 0.08 * sin(t_s * 3.6 + float(ox * 5 + oy * 11))
			canvas.draw_circle(oc, float(TILE) * 2.0 * flick, Color(ocol.r, ocol.g, ocol.b, 0.036 * light_strength))
			canvas.draw_circle(oc, float(TILE) * 1.45 * flick, Color(ocol.r, ocol.g, ocol.b, 0.044 * light_strength))
			canvas.draw_circle(oc, float(TILE) * 0.95 * flick, Color(ocol.r, ocol.g, ocol.b, 0.052 * light_strength))
			canvas.draw_circle(oc, float(TILE) * 0.55 * flick, Color(ocol.r, ocol.g, ocol.b, 0.058 * light_strength))
			light_count += 1

	# 1c. Orbiting high-realm qi motes around aura creatures
	for i in entities.size():
		var e: Dictionary = entities[i]
		if not bool(e.is_creature) or bool(e.dead):
			continue
		var tags := str(e.get("tags", ""))
		if tags.contains("xinmo_riding_hidden"):
			continue
		var mote_c := Color(0, 0, 0, 0)
		var mote_n := 0
		if tags.contains("aura_immortal"):
			mote_c = Color.html("#f5dc78")
			mote_n = 3
		elif tags.contains("aura_unleashed"):
			mote_c = Color.html("#5ce8ff")
			mote_n = 3
		elif tags.contains("aura_demonic"):
			mote_c = Color.html("#ff5568")
			mote_n = 2
		elif tags.contains("aura_golden"):
			mote_c = Color.html("#f5cf64")
			mote_n = 2
		if mote_n == 0:
			continue
		var ex := int(e.x)
		var ey := int(e.y)
		if ex < vis_b.position.x or ex >= vis_b.end.x or ey < vis_b.position.y or ey >= vis_b.end.y:
			continue
		var eid := int(e.get("id", i))
		var fp := maxi(1, int(e.get("footprint", 1)))
		var step_m := _entity_step_motion(eid, now_ms)
		var anim_off := _entity_anim_offset(eid)
		var mc := Vector2((float(ex) + float(fp) * 0.5) * float(TILE) + anim_off.x + step_m.x, (float(ey) + float(fp) * 0.5) * float(TILE) + anim_off.y + step_m.y)
		for mi in mote_n:
			var ang := t_s * 1.45 + float(eid % 7) + float(mi) * (TAU / float(mote_n))
			var mx := mc.x + cos(ang) * (17.0 * float(fp))
			var my := mc.y + sin(ang) * (10.0 * float(fp))
			canvas.draw_rect(Rect2(mx - 1.5, my - 1.5, 3.0, 3.0), Color(mote_c.r, mote_c.g, mote_c.b, 0.85), true)

	# 1d. Subtle 3-dot cyan/gold qi wake trailing each orbiting Natal Flying Sword
	var now_sw_s := float(now_ms) * 0.003
	for i in entities.size():
		var e: Dictionary = entities[i]
		if not bool(e.is_creature) or bool(e.dead):
			continue
		var tags := str(e.get("tags", ""))
		if not tags.contains("orbit_sword_"):
			continue
		var ex := int(e.x)
		var ey := int(e.y)
		if ex < vis_b.position.x or ex >= vis_b.end.x or ey < vis_b.position.y or ey >= vis_b.end.y:
			continue
		var wake_c := Color.html("#7fd8e8")
		if tags.contains("orbit_sword_gold"):
			wake_c = Color.html("#f2c85b")
		elif tags.contains("orbit_sword_crimson"):
			wake_c = Color.html("#e89b4f")
		elif tags.contains("orbit_sword_jade"):
			wake_c = Color.html("#7cc48f")
		var eid := int(e.get("id", i))
		var fp := maxi(1, int(e.get("footprint", 1)))
		var step_m := _entity_step_motion(eid, now_ms)
		var anim_off := _entity_anim_offset(eid)
		var cx := (float(ex) + float(fp) * 0.5) * float(TILE) + anim_off.x + step_m.x
		var base_y := float(ey + 1) * float(TILE) - float(TILE) * 0.76 + anim_off.y + step_m.y
		for wi in range(1, 4):
			var w_ang := now_sw_s * 0.95 + float(eid % 7) * 0.9 - float(wi) * 0.28
			var wx := cx + cos(w_ang) * 26.0 * float(fp)
			var wy := base_y + sin(w_ang) * 9.0
			var sz := 4.0 - float(wi) * 0.8
			canvas.draw_rect(Rect2(wx - sz * 0.5, wy - sz * 0.5, sz, sz), Color(wake_c.r, wake_c.g, wake_c.b, 0.75 - float(wi) * 0.20), true)

	# 2b. Phase 19 Live Regional Weather Overlays (zero allocations)
	if ambient_fx_enabled and weather_motes_enabled and weather_id != "" and weather_id != "clear":
		var vw := half.x * 2.0
		var vh := half.y * 2.0
		match weather_id:
			"rainstorm", "thunderstorm":
				canvas.draw_rect(view_rect, Color(0.05, 0.11, 0.20, 0.08), true)
				var rain_col := Color(0.68, 0.88, 1.0, 0.42)
				var drop_len := Vector2(-6.0, 18.0)
				for ri in 36:
					var h1 := fposmod(float(ri) * 0.3719 + 0.13, 1.0)
					var h2 := fposmod(float(ri) * 0.6180 + 0.27, 1.0)
					var spd := 0.85 + 0.35 * fposmod(float(ri) * 0.293, 1.0)
					var u := fposmod(h1 - _ambient_time * 0.22 * spd, 1.0)
					var v := fposmod(h2 + _ambient_time * 0.95 * spd, 1.0)
					var p0 := Vector2(cam_tl.x + u * vw, cam_tl.y + v * vh)
					canvas.draw_line(p0, p0 + drop_len, rain_col, 1.2)
					if ri % 4 == 0:
						var rp := fposmod(_ambient_time * 1.6 + h2, 1.0)
						var rx := cam_tl.x + fposmod(h1 + 0.07, 1.0) * vw
						var ry := cam_tl.y + fposmod(h2 + 0.23, 1.0) * vh
						canvas.draw_arc(Vector2(rx, ry), 2.0 + rp * 8.0, 0.0, TAU, 10, Color(0.75, 0.94, 1.0, 0.28 * (1.0 - rp)), 1.0)
				if weather_id == "thunderstorm" and show_combat_flash:
					var storm_beat := sin(_ambient_time * 0.63) * sin(_ambient_time * 1.71 + 1.1)
					if storm_beat > 0.94:
						canvas.draw_rect(view_rect, Color(0.82, 0.92, 1.0, 0.06), true)
			"blizzard":
				canvas.draw_rect(view_rect, Color(0.84, 0.92, 1.0, 0.09), true)
				for si in 40:
					var h1 := fposmod(float(si) * 0.4137 + 0.09, 1.0)
					var h2 := fposmod(float(si) * 0.7549 + 0.31, 1.0)
					var spd := 0.55 + 0.4 * fposmod(float(si) * 0.317, 1.0)
					var u := fposmod(h1 - _ambient_time * 0.34 * spd + sin(_ambient_time * 1.7 + float(si)) * 0.015, 1.0)
					var v := fposmod(h2 + _ambient_time * 0.48 * spd, 1.0)
					var p0 := Vector2(cam_tl.x + u * vw, cam_tl.y + v * vh)
					var sz := 3.5 if (si % 3 == 0) else 2.5
					canvas.draw_rect(Rect2(p0, Vector2(sz, sz)), Color(0.92, 0.97, 1.0, 0.62), true)
			"sandstorm":
				canvas.draw_rect(view_rect, Color(0.68, 0.48, 0.22, 0.12), true)
				for di in 24:
					var h1 := fposmod(float(di) * 0.531 + 0.05, 1.0)
					var h2 := fposmod(float(di) * 0.293 + 0.17, 1.0)
					var u := fposmod(h1 + _ambient_time * (0.45 + 0.2 * float(di % 3)), 1.0)
					var v := fposmod(h2 + sin(_ambient_time * 2.1 + float(di)) * 0.012, 1.0)
					var rw := 28.0 + float(di % 4) * 14.0
					canvas.draw_rect(Rect2(cam_tl.x + u * vw - rw * 0.5, cam_tl.y + v * vh, rw, 2.0), Color(0.84, 0.66, 0.36, 0.24), true)
			"spirit_mist":
				for mi in 8:
					var h2 := (float(mi) + 0.5) / 8.0
					var shift := fposmod(_ambient_time * (0.04 + 0.015 * float(mi % 3)) + float(mi) * 0.19, 1.0)
					var band_y := cam_tl.y + (h2 + sin(_ambient_time * 0.4 + float(mi)) * 0.025) * vh
					var band_x := cam_tl.x + (shift - 0.25) * vw
					canvas.draw_rect(Rect2(band_x, band_y, vw * 0.55, 22.0 + float(mi % 3) * 12.0), Color(0.28, 0.82, 0.76, 0.11), true)

	# 2c. Phase 6 Live Calendar Festival Ambient Overlays (zero allocations)
	if ambient_fx_enabled and weather_motes_enabled and not in_overworld_mode and festival_id != "":
		var fvw := half.x * 2.0
		var fvh := half.y * 2.0
		match festival_id:
			"lantern_yuanxiao":
				canvas.draw_rect(view_rect, Color(0.95, 0.56, 0.16, 0.055), true)
				for li in 16:
					var h1 := fposmod(float(li) * 0.3719 + 0.08, 1.0)
					var h2 := fposmod(float(li) * 0.6180 + 0.19, 1.0)
					var spd := 0.045 + 0.025 * fposmod(float(li) * 0.273, 1.0)
					var lx := cam_tl.x + fposmod(h1 + sin(_ambient_time * 0.7 + float(li) * 1.3) * 0.022, 1.0) * fvw
					var ly := cam_tl.y + fposmod(h2 - _ambient_time * spd, 1.0) * fvh
					var pulse := 0.82 + 0.18 * sin(_ambient_time * 2.6 + float(li))
					canvas.draw_circle(Vector2(lx, ly), 13.0 + float(li % 3) * 3.0, Color(1.0, 0.68, 0.22, 0.12 * pulse))
					canvas.draw_rect(Rect2(lx - 4.0, ly - 5.5, 8.0, 10.0), Color(0.96, 0.46, 0.16, 0.78), true)
					canvas.draw_rect(Rect2(lx - 2.5, ly - 3.5, 5.0, 6.0), Color(1.0, 0.86, 0.42, 0.90), true)
					canvas.draw_rect(Rect2(lx - 1.0, ly - 1.0, 2.0, 2.5), Color(1.0, 0.98, 0.84, 0.95), true)
			"qingming":
				canvas.draw_rect(view_rect, Color(0.68, 0.86, 0.80, 0.05), true)
				for qi in 20:
					var h1 := fposmod(float(qi) * 0.431 + 0.05, 1.0)
					var h2 := fposmod(float(qi) * 0.717 + 0.11, 1.0)
					var px := cam_tl.x + fposmod(h1 + _ambient_time * 0.03 + sin(_ambient_time * 0.9 + float(qi)) * 0.02, 1.0) * fvw
					var py := cam_tl.y + fposmod(h2 + _ambient_time * (0.04 if (qi % 2 == 0) else -0.05), 1.0) * fvh
					var col := Color(0.92, 0.96, 0.94, 0.44) if (qi % 2 == 0) else Color(0.84, 0.90, 0.92, 0.30)
					canvas.draw_rect(Rect2(px, py, 3.5, 2.5), col, true)
			"mid_autumn_zhongqiu":
				canvas.draw_rect(view_rect, Color(0.76, 0.86, 1.0, 0.075), true)
				for bi in 3:
					var bx := cam_tl.x + (0.18 + float(bi) * 0.30) * fvw
					var shaft := PackedVector2Array([
						Vector2(bx, cam_tl.y),
						Vector2(bx + 76.0, cam_tl.y),
						Vector2(bx - 64.0, cam_tl.y + fvh),
						Vector2(bx - 140.0, cam_tl.y + fvh),
					])
					canvas.draw_colored_polygon(shaft, Color(0.86, 0.92, 1.0, 0.055))
				for mi in 18:
					var h1 := fposmod(float(mi) * 0.517 + 0.12, 1.0)
					var h2 := fposmod(float(mi) * 0.389 + 0.24, 1.0)
					var mx := cam_tl.x + fposmod(h1 + cos(_ambient_time * 0.5 + float(mi)) * 0.02, 1.0) * fvw
					var my := cam_tl.y + fposmod(h2 - _ambient_time * 0.025, 1.0) * fvh
					var tw := 0.45 + 0.55 * sin(_ambient_time * 2.2 + float(mi) * 1.7)
					canvas.draw_circle(Vector2(mx, my), 3.0, Color(0.88, 0.95, 1.0, 0.45 * tw))
			"ghost_zhongyuan":
				canvas.draw_rect(view_rect, Color(0.06, 0.24, 0.26, 0.11), true)
				for gi in 6:
					var gh := (float(gi) + 0.5) / 6.0
					var shift := fposmod(_ambient_time * (0.035 + 0.01 * float(gi % 3)) + float(gi) * 0.17, 1.0)
					var by := cam_tl.y + (gh + sin(_ambient_time * 0.55 + float(gi)) * 0.03) * fvh
					var bx := cam_tl.x + (shift - 0.25) * fvw
					canvas.draw_rect(Rect2(bx, by, fvw * 0.52, 26.0 + float(gi % 3) * 10.0), Color(0.24, 0.88, 0.78, 0.095), true)
				for oi in 14:
					var h1 := fposmod(float(oi) * 0.419 + 0.07, 1.0)
					var h2 := fposmod(float(oi) * 0.691 + 0.15, 1.0)
					var ox := cam_tl.x + fposmod(h1 + sin(_ambient_time * 0.8 + float(oi)) * 0.028, 1.0) * fvw
					var oy := cam_tl.y + fposmod(h2 - _ambient_time * 0.04, 1.0) * fvh
					var gp := 0.60 + 0.40 * sin(_ambient_time * 2.9 + float(oi) * 1.4)
					canvas.draw_circle(Vector2(ox, oy), 9.0, Color(0.28, 0.96, 0.82, 0.14 * gp))
					canvas.draw_circle(Vector2(ox, oy), 3.0, Color(0.76, 1.0, 0.94, 0.82 * gp))

	# 3. Season- & biome-specific ambient drifting particles (pre-allocated pool)
	var mote_kind := "leaf"
	var s_low := season_id.to_lower()
	var is_volcanic := ("star_iron" in b_low) or ("volcan" in b_low) or ("crimson" in b_low) or ("lava" in b_low) or ("ashen" in b_low) or ("badlands" in b_low)
	var is_frozen := ("frozen" in b_low) or ("frost" in b_low) or ("snow" in b_low) or ("ice" in b_low)
	var is_nether := ("nether" in b_low) or ("ghost" in b_low) or ("diyu" in b_low) or ("eclipse" in b_low)
	var is_realm_cave := ("cavern" in b_low) or ("realm" in b_low) or ("ruin" in b_low) or ("tomb" in b_low) or ("crypt" in b_low) or ("dungeon" in b_low)
	var is_heaven := ("jade_cloud" in b_low) or ("yaochi" in b_low) or ("empyrean" in b_low) or ("heaven" in b_low)
	if is_frozen:
		mote_kind = "snow"
	elif is_volcanic:
		mote_kind = "ember"
	elif is_nether:
		mote_kind = "wisp"
	elif is_realm_cave:
		mote_kind = "realm_wisp"
	elif is_heaven:
		mote_kind = "petal" if (s_low == "spring" or ("yaochi" in b_low)) else "qi"
	elif s_low == "winter":
		mote_kind = "snow"
	elif day_phase == "night" or day_phase == "dusk":
		mote_kind = "firefly"
	elif s_low == "spring":
		mote_kind = "petal"
	elif s_low == "autumn":
		mote_kind = "autumn_leaf"

	for i in _ambient_motes.size():
		var m := _ambient_motes[i]
		var u := m.x
		var v := m.y
		var w := 3.0
		var h := 3.0
		var col := Color(0.56, 0.88, 0.62, 0.45)
		match mote_kind:
			"snow":
				u = fposmod(m.x + sin(_ambient_time * 0.9 + m.w) * 0.025 + _ambient_time * 0.01, 1.0)
				v = fposmod(m.y + _ambient_time * m.z * 1.8, 1.0)
				w = 3.0; h = 3.0
				col = Color(0.92, 0.97, 1.0, 0.58)
			"ember":
				u = fposmod(m.x + sin(_ambient_time * 1.4 + m.w) * 0.02, 1.0)
				v = fposmod(m.y - _ambient_time * m.z * 1.9, 1.0)
				w = 2.5; h = 2.5
				col = Color(1.0, 0.52, 0.20, 0.62) if (i % 2 == 0) else Color(1.0, 0.84, 0.36, 0.55)
			"qi":
				u = fposmod(m.x + cos(_ambient_time * 0.6 + m.w) * 0.03, 1.0)
				v = fposmod(m.y - _ambient_time * m.z * 1.1, 1.0)
				w = 3.0; h = 3.0
				col = Color(0.98, 0.86, 0.48, 0.56) if (i % 2 == 0) else Color(0.48, 0.96, 0.88, 0.52)
			"realm_wisp":
				u = fposmod(m.x + sin(_ambient_time * 0.65 + m.w) * 0.035, 1.0)
				v = fposmod(m.y - _ambient_time * m.z * 0.95, 1.0)
				w = 3.0; h = 3.0
				var pulse_r := 0.55 + 0.45 * sin(_ambient_time * 2.1 + m.w)
				col = (Color(0.44, 0.94, 0.82, 0.52 * pulse_r) if (i % 2 == 0) else Color(0.68, 0.88, 1.0, 0.46 * pulse_r))
			"petal":
				u = fposmod(m.x + _ambient_time * m.z * 1.15 + sin(_ambient_time * 1.3 + m.w) * 0.025, 1.0)
				v = fposmod(m.y + _ambient_time * m.z * 1.05, 1.0)
				w = 4.0; h = 2.5
				col = Color(0.98, 0.74, 0.82, 0.58) if (i % 3 != 0) else Color(1.0, 0.94, 0.92, 0.55)
			"autumn_leaf":
				u = fposmod(m.x + _ambient_time * m.z * 1.35 + sin(_ambient_time * 1.5 + m.w) * 0.03, 1.0)
				v = fposmod(m.y + _ambient_time * m.z * 1.1, 1.0)
				w = 4.0; h = 2.5
				col = Color(0.92, 0.54, 0.22, 0.56) if (i % 2 == 0) else Color(0.86, 0.34, 0.20, 0.52)
			"wisp":
				u = fposmod(m.x + sin(_ambient_time * 0.7 + m.w) * 0.03, 1.0)
				v = fposmod(m.y - _ambient_time * m.z * 0.9, 1.0)
				w = 3.0; h = 4.0
				col = Color(0.58, 0.78, 1.0, 0.45) if (i % 3 != 0) else Color(0.88, 0.38, 0.48, 0.48)
			"firefly":
				u = fposmod(m.x + sin(_ambient_time * 0.85 + m.w) * 0.04, 1.0)
				v = fposmod(m.y + cos(_ambient_time * 0.65 + m.w * 1.3) * 0.04, 1.0)
				var blink := 0.25 + 0.75 * maxf(0.0, sin(_ambient_time * 2.6 + m.w))
				w = 3.0; h = 3.0
				col = Color(0.95, 0.90, 0.42, 0.68 * blink)
			_:
				u = fposmod(m.x + _ambient_time * m.z * 1.4, 1.0)
				v = fposmod(m.y + _ambient_time * m.z * 0.9 + sin(_ambient_time * 1.2 + m.w) * 0.02, 1.0)
				w = 4.0; h = 2.0
				col = Color(0.52, 0.86, 0.54, 0.48)
		var mx := cam_tl.x + u * half.x * 2.0
		var my := cam_tl.y + v * half.y * 2.0
		canvas.draw_rect(Rect2(mx, my, w, h), col, true)


# =============================================================================
# Phase 18: Qud-Style Particle Engine, Beams, Lunge/Slide, Pillars & Shockwaves
# =============================================================================

func _slot_color(slot: int) -> Color:
	if theme != null and theme.palette is PackedColorArray and theme.palette.size() > slot and slot >= 0:
		return theme.palette[slot]
	match slot:
		22: return Color.html("#4ed99a")
		26: return Color.html("#e84a48")
		28: return Color.html("#e89442")
		29: return Color.html("#f2c85b")
		30: return Color.html("#45d9e8")
		31: return Color.html("#f2f4f0")
		14: return Color.html("#a8b4c4")
		_: return Color.html("#45d9e8")


func _is_tile_visible(tx: int, ty: int) -> bool:
	if map_size == Vector2i.ZERO:
		return true
	if tx < 0 or ty < 0 or tx >= map_size.x or ty >= map_size.y:
		return false
	return visible_cells[ty * map_size.x + tx] == 1


func _world_to_screen_uv(wpos: Vector2) -> Vector2:
	var vp := get_viewport().get_visible_rect().size
	if vp.x <= 1.0 or vp.y <= 1.0:
		return Vector2(0.5, 0.5)
	var screen_p: Vector2 = get_viewport().get_canvas_transform() * wpos
	return Vector2(clampf(screen_p.x / vp.x, 0.0, 1.0), clampf(screen_p.y / vp.y, 0.0, 1.0))


func trigger_shockwave_world(world_pos: Vector2, tint: Color, max_radius_uv := 0.24, strength := 0.015, duration_ms := 440) -> void:
	if combat_vfx_mode < 2 or _shockwave_rect == null or _shockwave_mat == null or _shockwave_mat.shader == null:
		return
	var now_ms := Time.get_ticks_msec()
	_shockwaves.append({
		"world_pos": world_pos,
		"tint": tint,
		"max_r": max_radius_uv,
		"strength": strength,
		"start_ms": now_ms,
		"dur_ms": duration_ms,
	})
	if _shockwaves.size() > 4:
		_shockwaves.remove_at(0)
	_update_shockwave_shader(now_ms)


func _spawn_particles(wx: float, wy: float, count: int, col: Color, speed := 95.0, life_ms := 340, grav := 60.0) -> void:
	if combat_vfx_mode <= 0 or _particles.is_empty():
		return
	var n := count if combat_vfx_mode >= 2 else maxi(2, count / 3)
	var now_ms := Time.get_ticks_msec()
	for i in n:
		var slot: Dictionary = _particles[_particle_head]
		_particle_head = (_particle_head + 1) % MAX_PARTICLES
		var ang := float(i) * 2.39996 + float(now_ms % 97) * 0.13
		var spd := speed * (0.45 + fposmod(float(i) * 0.371, 0.75))
		slot.alive = true
		slot.x = wx
		slot.y = wy
		slot.vx = cos(ang) * spd
		slot.vy = sin(ang) * spd
		slot.grav = grav
		slot.size = 2.0 + float(i % 3)
		slot.born_ms = now_ms
		slot.life_ms = life_ms + (i % 4) * 45
		slot.col = col if (i % 3 != 0) else col.lerp(Color.WHITE, 0.45)


func push_vfx_events(events: Array) -> void:
	if combat_vfx_mode <= 0 or events.is_empty():
		return
	var now_ms := Time.get_ticks_msec()
	for raw in events:
		if not (raw is Dictionary):
			continue
		var ev: Dictionary = raw
		var kind := str(ev.get("kind", ""))
		match kind:
			"lunge":
				var sid := int(ev.get("actor_sid", 0))
				var fx := int(ev.get("from_x", 0))
				var fy := int(ev.get("from_y", 0))
				var tx := int(ev.get("to_x", 0))
				var ty := int(ev.get("to_y", 0))
				if tx < fx:
					_entity_facing_left[sid] = true
				elif tx > fx:
					_entity_facing_left[sid] = false
				if entity_anim_enabled and (_is_tile_visible(fx, fy) or _is_tile_visible(tx, ty)):
					_entity_lunges[sid] = {
						"dir": Vector2(float(tx - fx), float(ty - fy)).normalized(),
						"start_ms": now_ms,
						"dur_ms": 140,
					}
			"slide":
				var sid := int(ev.get("entity_sid", 0))
				var fx := int(ev.get("from_x", 0))
				var fy := int(ev.get("from_y", 0))
				var tx := int(ev.get("to_x", 0))
				var ty := int(ev.get("to_y", 0))
				var imp := str(ev.get("impact", "none"))
				if entity_anim_enabled and (_is_tile_visible(fx, fy) or _is_tile_visible(tx, ty)):
					_entity_slides[sid] = {
						"offset": Vector2(float(fx - tx) * TILE, float(fy - ty) * TILE),
						"start_ms": now_ms,
						"dur_ms": 120,
					}
					var wx := (float(tx) + 0.5) * TILE
					var wy := (float(ty) + 0.5) * TILE
					match imp:
						"door": _spawn_particles(wx, wy, 14, Color.html("#c48f56"), 130.0, 380, 140.0)
						"wall": _spawn_particles(wx, wy, 16, Color.html("#b4b8c4"), 140.0, 420, 180.0)
						"water": _spawn_particles(wx, wy, 14, Color.html("#45d9e8"), 115.0, 360, 150.0)
						"fire": _spawn_particles(wx, wy, 16, Color.html("#ff7832"), 125.0, 400, -45.0)
			"beam":
				var fx := int(ev.get("from_x", 0))
				var fy := int(ev.get("from_y", 0))
				var tx := int(ev.get("to_x", 0))
				var ty := int(ev.get("to_y", 0))
				if _is_tile_visible(fx, fy) or _is_tile_visible(tx, ty):
					var col := _slot_color(int(ev.get("color_slot", 30)))
					_active_beams.append({
						"from": Vector2((fx + 0.5) * TILE, (fy + 0.5) * TILE),
						"to": Vector2((tx + 0.5) * TILE, (ty + 0.5) * TILE),
						"motif": str(ev.get("motif", "sword_crescent")),
						"col": col,
						"start_ms": now_ms,
						"dur_ms": 300,
					})
			"cell_burst":
				var cx := int(ev.get("cx", 0))
				var cy := int(ev.get("cy", 0))
				if _is_tile_visible(cx, cy):
					var col := _slot_color(int(ev.get("color_slot", 29)))
					var motif := str(ev.get("motif", "sword_crescent"))
					var sw := bool(ev.get("shockwave", false))
					var cells: Array = ev.get("cells", [])
					_active_bursts.append({
						"cx": cx, "cy": cy, "cells": cells, "motif": motif,
						"col": col, "start_ms": now_ms, "dur_ms": 420 if sw else 320,
					})
					var wx := (cx + 0.5) * TILE
					var wy := (cy + 0.5) * TILE
					var p_grav := 35.0
					if motif == "flame_wave" or motif == "fire_burst":
						p_grav = -35.0
					elif motif == "void_shockwave" or motif == "soul_ring":
						p_grav = 0.0
					_spawn_particles(wx, wy, 20 if sw else 10, col, 145.0 if sw else 95.0, 420 if sw else 280, p_grav)
					if sw:
						trigger_shockwave_world(Vector2(wx, wy), col, 0.25, 0.015, 460)
			"afterimage":
				var fx := int(ev.get("from_x", 0))
				var fy := int(ev.get("from_y", 0))
				var tx := int(ev.get("to_x", 0))
				var ty := int(ev.get("to_y", 0))
				if _is_tile_visible(fx, fy) or _is_tile_visible(tx, ty):
					_active_afterimages.append({
						"from": Vector2((fx + 0.5) * TILE, (fy + 0.5) * TILE),
						"to": Vector2((tx + 0.5) * TILE, (ty + 0.5) * TILE),
						"col": _slot_color(int(ev.get("color_slot", 30))),
						"start_ms": now_ms,
						"dur_ms": 320,
					})
			"tribulation_pillar":
				var px := int(ev.get("x", 0))
				var py := int(ev.get("y", 0))
				var sw := bool(ev.get("shockwave", true))
				var wx := (px + 0.5) * TILE
				var wy := (py + 0.5) * TILE
				_active_pillars.append({
					"x": wx, "y": wy, "start_ms": now_ms, "dur_ms": 380,
				})
				_spawn_particles(wx, wy, 28, Color.html("#9beeff"), 185.0, 480, 60.0)
				if sw:
					trigger_shockwave_world(Vector2(wx, wy), Color.html("#7ae8ff"), 0.32, 0.018, 520)
			"ink_slash_seal":
				var ix := int(ev.get("x", 0))
				var iy := int(ev.get("y", 0))
				var stxt := str(ev.get("seal_text", "SEVER"))
				var scol: Color = theme.slot_color(int(ev.get("color_slot", 26))) if theme != null else Color.html("#e0645a")
				_active_ink_seals.append({
					"x": (float(ix) + 0.5) * TILE,
					"y": (float(iy) + 0.5) * TILE,
					"text": stxt,
					"col": scol,
					"start_ms": now_ms,
					"dur_ms": 580,
				})
				var iwx := (float(ix) + 0.5) * TILE
				var iwy := (float(iy) + 0.5) * TILE
				_spawn_particles(iwx, iwy, 18, Color(0.08, 0.09, 0.14, 1.0), 150.0, 340, 40.0)
				if combat_vfx_mode >= 2:
					trigger_shockwave_world(Vector2(iwx, iwy), scol, 0.24, 0.012, 340)
					_hitstop_freeze_ms = now_ms
					_hitstop_until_ms = maxi(_hitstop_until_ms, now_ms + 38)
			"camera_pulse":
				if combat_vfx_mode >= 2:
					if screen_shake_enabled:
						_shake_start_ms = now_ms
						_shake_dur_ms = int(ev.get("duration_ms", 150))
						_shake_px = float(ev.get("shake_px", 4))
						if _shake_px >= 5.0:
							_hitstop_freeze_ms = now_ms
							_hitstop_until_ms = maxi(_hitstop_until_ms, now_ms + 38)
					if show_combat_flash:
						var fcol := _slot_color(int(ev.get("flash_slot", 29)))
						_flash_start_ms = now_ms
						_flash_dur_ms = mini(140, int(ev.get("duration_ms", 150)))
						_flash_col = Color(fcol.r, fcol.g, fcol.b, 0.14)
	if overlay_layer != null:
		overlay_layer.queue_redraw()


func _entity_step_motion(sid: int, now_ms: int) -> Vector4:
	if not _entity_steps.has(sid):
		return Vector4(0.0, 0.0, 1.0, 1.0)
	var eff_ms := _hitstop_freeze_ms if now_ms < _hitstop_until_ms else now_ms
	var st: Dictionary = _entity_steps[sid]
	var dur := maxf(1.0, float(st.dur_ms))
	var frac := float(eff_ms - int(st.start_ms)) / dur
	if frac < 0.0 or frac >= 1.0:
		return Vector4(0.0, 0.0, 1.0, 1.0)
	var rem := pow(1.0 - frac, 2.2)
	var off: Vector2 = st.offset
	var s_wave := sin(frac * PI)
	var hop := -s_wave * float(st.hop_px)
	var sq := s_wave * 0.06
	return Vector4(off.x * rem, off.y * rem + hop, 1.0 - sq * 0.6, 1.0 + sq)


func _entity_ground_step_offset(sid: int, now_ms: int) -> Vector3:
	if not _entity_steps.has(sid):
		return Vector3.ZERO
	var st: Dictionary = _entity_steps[sid]
	var dur := maxf(1.0, float(st.dur_ms))
	var frac := float(now_ms - int(st.start_ms)) / dur
	if frac < 0.0 or frac >= 1.0:
		return Vector3.ZERO
	var rem := pow(1.0 - frac, 2.2)
	var off: Vector2 = st.offset
	var hop := -sin(frac * PI) * float(st.hop_px)
	return Vector3(off.x * rem, off.y * rem, hop)


func _entity_anim_offset(sid: int) -> Vector2:
	var raw_ms := Time.get_ticks_msec()
	var now_ms := _hitstop_freeze_ms if raw_ms < _hitstop_until_ms else raw_ms
	var off := Vector2.ZERO
	if _entity_lunges.has(sid):
		var l: Dictionary = _entity_lunges[sid]
		var frac := float(now_ms - int(l.start_ms)) / maxf(1.0, float(l.dur_ms))
		if frac <= 1.0:
			var punch := sin(clampf(frac, 0.0, 1.0) * PI)
			off += (l.dir as Vector2) * punch * 11.0
	if _entity_slides.has(sid):
		var s: Dictionary = _entity_slides[sid]
		var frac := float(now_ms - int(s.start_ms)) / maxf(1.0, float(s.dur_ms))
		if frac <= 1.0:
			off += (s.offset as Vector2) * (1.0 - ease(frac, 0.4))
	return off


func _step_phase18_vfx(delta: float, now_ms: int) -> bool:
	var any := false
	for sid in _entity_steps.keys():
		var st: Dictionary = _entity_steps[sid]
		if now_ms - int(st.start_ms) > int(st.dur_ms):
			_entity_steps.erase(sid)
		else:
			any = true
	for sid in _entity_hit_flashes.keys():
		if now_ms - int(_entity_hit_flashes[sid]) > 95:
			_entity_hit_flashes.erase(sid)
		else:
			any = true
	for sid in _entity_lunges.keys():
		var l: Dictionary = _entity_lunges[sid]
		if now_ms - int(l.start_ms) > int(l.dur_ms):
			_entity_lunges.erase(sid)
		else:
			any = true
	for sid in _entity_slides.keys():
		var s: Dictionary = _entity_slides[sid]
		if now_ms - int(s.start_ms) > int(s.dur_ms):
			_entity_slides.erase(sid)
		else:
			any = true
	var nb: Array[Dictionary] = []
	for bm in _active_beams:
		if now_ms - int(bm.start_ms) <= int(bm.dur_ms):
			nb.append(bm); any = true
	_active_beams = nb
	var nbu: Array[Dictionary] = []
	for br in _active_bursts:
		if now_ms - int(br.start_ms) <= int(br.dur_ms):
			nbu.append(br); any = true
	_active_bursts = nbu
	var na: Array[Dictionary] = []
	for af in _active_afterimages:
		if now_ms - int(af.start_ms) <= int(af.dur_ms):
			na.append(af); any = true
	_active_afterimages = na
	var np: Array[Dictionary] = []
	for pl in _active_pillars:
		if now_ms - int(pl.start_ms) <= int(pl.dur_ms):
			np.append(pl); any = true
	_active_pillars = np
	var nis: Array[Dictionary] = []
	for sk in _active_ink_seals:
		if now_ms - int(sk.start_ms) <= int(sk.dur_ms):
			nis.append(sk); any = true
	_active_ink_seals = nis
	for p in _particles:
		if bool(p.alive):
			var age := now_ms - int(p.born_ms)
			if age >= int(p.life_ms):
				p.alive = false
			else:
				p.vy = float(p.vy) + float(p.grav) * delta
				p.vx = float(p.vx) * (1.0 - minf(0.8, delta * 3.0))
				p.x = float(p.x) + float(p.vx) * delta
				p.y = float(p.y) + float(p.vy) * delta
				any = true
	if camera != null:
		if screen_shake_enabled and _shake_dur_ms > 0 and now_ms - _shake_start_ms <= _shake_dur_ms:
			var frac := 1.0 - float(now_ms - _shake_start_ms) / maxf(1.0, float(_shake_dur_ms))
			var t := float(now_ms) * 0.08
			camera.offset = Vector2(sin(t * 2.1) * _shake_px * frac, cos(t * 2.7) * _shake_px * frac)
			any = true
		elif camera.offset != Vector2.ZERO:
			camera.offset = Vector2.ZERO
	if _update_shockwave_shader(now_ms):
		any = true
	if _flash_dur_ms > 0 and now_ms - _flash_start_ms <= _flash_dur_ms:
		any = true
	return any


func _update_shockwave_shader(now_ms: int) -> bool:
	if _shockwave_rect == null or _shockwave_mat == null or _shockwave_mat.shader == null:
		return false
	var kept: Array[Dictionary] = []
	for sw in _shockwaves:
		if now_ms - int(sw.start_ms) <= int(sw.dur_ms):
			kept.append(sw)
	_shockwaves = kept
	if _shockwaves.is_empty():
		_shockwave_rect.visible = false
		_shockwave_mat.set_shader_parameter("ring_count", 0)
		return false
	var vp := get_viewport().get_visible_rect().size
	var aspect := Vector2(maxf(0.5, vp.x / maxf(1.0, vp.y)), 1.0)
	var rings: Array[Vector4] = []
	var tints: Array[Color] = []
	for i in 4:
		if i < _shockwaves.size():
			var sw: Dictionary = _shockwaves[i]
			var frac := clampf(float(now_ms - int(sw.start_ms)) / maxf(1.0, float(sw.dur_ms)), 0.0, 1.0)
			var uv := _world_to_screen_uv(sw.world_pos as Vector2)
			var rad := lerpf(0.018, float(sw.max_r), ease(frac, 0.45))
			var strength := float(sw.strength) * (1.0 - frac)
			var tc: Color = sw.tint
			rings.append(Vector4(uv.x, uv.y, rad, strength))
			tints.append(Color(tc.r, tc.g, tc.b, (1.0 - frac) * 0.92))
		else:
			rings.append(Vector4.ZERO)
			tints.append(Color(0, 0, 0, 0))
	_shockwave_mat.set_shader_parameter("ring_count", _shockwaves.size())
	_shockwave_mat.set_shader_parameter("rings", rings)
	_shockwave_mat.set_shader_parameter("ring_tints", tints)
	_shockwave_mat.set_shader_parameter("aspect", aspect)
	_shockwave_rect.visible = true
	return true


func _draw_phase18_vfx(canvas: CanvasItem, now_ms: int) -> void:
	# 1. Afterimage silhouettes along dash paths
	for af in _active_afterimages:
		var frac := clampf(float(now_ms - int(af.start_ms)) / maxf(1.0, float(af.dur_ms)), 0.0, 1.0)
		var col: Color = af.col
		var fpos: Vector2 = af.from
		var tpos: Vector2 = af.to
		for gi in 3:
			var g := float(gi) / 2.5
			var gp := fpos.lerp(tpos, g)
			var a := (1.0 - frac) * (0.35 + g * 0.25)
			canvas.draw_rect(Rect2(gp.x - 10.0, gp.y - 18.0, 20.0, 32.0), Color(col.r, col.g, col.b, a), true)
			canvas.draw_rect(Rect2(gp.x - 12.0, gp.y - 20.0, 24.0, 36.0), Color(1.0, 1.0, 1.0, a * 0.4), false, 1.5)

	# 2. Directional beams (all Dao Forge custom motifs + world motifs)
	for bm in _active_beams:
		var frac := clampf(float(now_ms - int(bm.start_ms)) / maxf(1.0, float(bm.dur_ms)), 0.0, 1.0)
		var alpha := 1.0 - frac * frac
		var col: Color = bm.col
		var p0: Vector2 = bm.from
		var p1: Vector2 = bm.to
		var dir := (p1 - p0)
		var dir_n := dir.normalized() if dir.length_squared() > 0.01 else Vector2.RIGHT
		var perp := dir_n.orthogonal()
		var motif := str(bm.motif)
		match motif:
			"jagged_lightning", "thunder_bolt":
				var segs := 6
				var prev := p0
				for si in range(1, segs + 1):
					var t := float(si) / float(segs)
					var pt := p0.lerp(p1, t)
					if si < segs:
						var jig := sin(float(si) * 3.7 + float(now_ms) * 0.05) * 14.0
						pt += perp * jig
					canvas.draw_line(prev, pt, Color(col.r, col.g, col.b, alpha * 0.85), 5.0)
					canvas.draw_line(prev, pt, Color(1.0, 1.0, 1.0, alpha), 2.0)
					prev = pt
			"flame_wave", "fire_burst":
				canvas.draw_line(p0, p1, Color(col.r, col.g, col.b, alpha * 0.78), 9.0 * (1.0 - frac * 0.3))
				canvas.draw_line(p0, p1, Color(1.0, 0.949, 0.659, alpha * 0.95), 4.0 * (1.0 - frac * 0.35))
				for ei in 6:
					var t := (float(ei) + 0.5) / 6.0
					var ep := p0.lerp(p1, t) + perp * sin(float(ei) * 2.4 + float(now_ms) * 0.03) * 8.0
					var esz := 4.0 + float(ei % 2) * 2.0
					canvas.draw_rect(Rect2(ep - Vector2(esz * 0.5, esz * 0.5), Vector2(esz, esz)), Color(1.0, 0.86, 0.35, alpha * 0.9), true)
			"frost_lance":
				canvas.draw_line(p0, p1, Color(0.55, 0.92, 1.0, alpha * 0.82), 5.0 * (1.0 - frac * 0.35))
				canvas.draw_line(p0, p1, Color(1.0, 1.0, 1.0, alpha), 2.0)
				var tip := p1 + dir_n * 8.0
				var base := p1 - dir_n * 14.0
				var poly := PackedVector2Array([tip, base + perp * 7.0, base - perp * 7.0])
				canvas.draw_colored_polygon(poly, Color(0.75, 0.97, 1.0, alpha * 0.92))
			"sword_crescent", "sword_beam", "blood_slash":
				canvas.draw_line(p0, p1, Color(col.r, col.g, col.b, alpha * 0.82), 5.5 * (1.0 - frac * 0.4))
				canvas.draw_line(p0, p1, Color(1.0, 1.0, 1.0, alpha), 2.0)
				var gl_len := lerpf(10.0, 18.0, 1.0 - frac)
				canvas.draw_line(p1 - perp * gl_len, p1 + perp * gl_len, Color(1.0, 1.0, 1.0, alpha * 0.95), 2.4)
			"ink_seal":
				canvas.draw_line(p0, p1, Color(0.08, 0.10, 0.16, alpha * 0.85), 8.0)
				canvas.draw_line(p0, p1, Color(col.r, col.g, col.b, alpha * 0.92), 3.6)
				for ti in 4:
					var t := (float(ti) + 0.5) / 4.0
					var tp := p0.lerp(p1, t)
					canvas.draw_line(tp - perp * 6.0, tp + perp * 6.0, Color(0.95, 0.80, 0.38, alpha * 0.9), 2.0)
			_:
				canvas.draw_line(p0, p1, Color(col.r, col.g, col.b, alpha * 0.72), 6.0 * (1.0 - frac * 0.4))
				canvas.draw_line(p0, p1, Color(1.0, 1.0, 1.0, alpha), 2.2)
				var mid := p0.lerp(p1, 0.5)
				canvas.draw_arc(mid, lerpf(4.0, 14.0, frac), 0.0, TAU, 16, Color(col.r, col.g, col.b, alpha * 0.85), 2.0)

	# 3. Tile bursts, expanding pixel rings, and all 9 custom Dao Forge motifs
	for br in _active_bursts:
		var frac := clampf(float(now_ms - int(br.start_ms)) / maxf(1.0, float(br.dur_ms)), 0.0, 1.0)
		var alpha := 1.0 - frac
		var col: Color = br.col
		var motif := str(br.motif)
		var center := Vector2((float(br.cx) + 0.5) * TILE, (float(br.cy) + 0.5) * TILE)
		var rad := lerpf(10.0, float(TILE) * 1.45, ease(frac, 0.5))
		canvas.draw_arc(center, rad, 0.0, TAU, 24, Color(col.r, col.g, col.b, alpha * 0.90), 3.0)
		match motif:
			"lotus_bloom", "petal_swirl":
				for pi in 8:
					var ang := float(pi) * (TAU / 8.0) + frac * 0.9
					var tip := center + Vector2(cos(ang), sin(ang)) * rad * 0.95
					canvas.draw_circle(tip, 5.0 * (1.0 - frac * 0.4), Color(col.r, col.g, col.b, alpha * 0.85))
			"sword_crescent":
				canvas.draw_arc(center, rad * 0.9, -0.9, 1.3, 16, Color(1.0, 1.0, 1.0, alpha), 4.0)
			"blood_slash":
				canvas.draw_arc(center, rad * 0.92, -1.0, 1.2, 16, Color(0.18, 0.03, 0.05, alpha * 0.85), 7.0)
				canvas.draw_arc(center, rad * 0.92, -1.0, 1.2, 16, Color(col.r, col.g, col.b, alpha * 0.95), 3.8)
				canvas.draw_arc(center, rad * 0.88, 2.1, 4.3, 16, Color(0.18, 0.03, 0.05, alpha * 0.85), 7.0)
				canvas.draw_arc(center, rad * 0.88, 2.1, 4.3, 16, Color(1.0, 0.82, 0.82, alpha * 0.9), 3.2)
			"flame_wave", "fire_burst":
				for fi in 6:
					var ang := float(fi) * (TAU / 6.0) + frac * 0.45
					var fp := center + Vector2(cos(ang), sin(ang)) * rad * 0.78
					var fh := 12.0 * (1.0 - frac * 0.35)
					canvas.draw_rect(Rect2(fp.x - 4.0, fp.y - fh, 8.0, fh), Color(col.r, col.g, col.b, alpha * 0.9), true)
					canvas.draw_rect(Rect2(fp.x - 2.0, fp.y - fh * 0.7, 4.0, fh * 0.65), Color(1.0, 0.94, 0.62, alpha * 0.95), true)
			"frost_lance", "water_splash":
				for xi in 6:
					var ang := float(xi) * (TAU / 6.0)
					var xp := center + Vector2(cos(ang), sin(ang)) * rad * 1.02
					canvas.draw_line(center, xp, Color(0.65, 0.94, 1.0, alpha * 0.88), 2.4)
					canvas.draw_circle(xp, 3.2 * (1.0 - frac * 0.3), Color(1.0, 1.0, 1.0, alpha * 0.92))
			"jagged_lightning", "thunder_bolt":
				for li in 4:
					var ang := float(li) * (TAU / 4.0) + 0.35
					var rdir := Vector2(cos(ang), sin(ang))
					var rperp := rdir.orthogonal()
					var mid := center + rdir * rad * 0.55 + rperp * sin(float(li) * 4.1 + float(now_ms) * 0.04) * 9.0
					var end_p := center + rdir * rad * 1.08
					canvas.draw_line(center, mid, Color(col.r, col.g, col.b, alpha * 0.9), 3.6)
					canvas.draw_line(mid, end_p, Color(col.r, col.g, col.b, alpha * 0.9), 3.0)
					canvas.draw_line(center, mid, Color(1.0, 1.0, 1.0, alpha), 1.4)
					canvas.draw_line(mid, end_p, Color(1.0, 1.0, 1.0, alpha), 1.2)
			"ink_seal":
				var half_s := rad * 0.74
				var rot := frac * 0.65
				var corners := PackedVector2Array()
				for ci in 4:
					var a := rot + float(ci) * (TAU / 4.0) + PI * 0.25
					corners.append(center + Vector2(cos(a), sin(a)) * half_s * 1.25)
				for ci in 4:
					canvas.draw_line(corners[ci], corners[(ci + 1) % 4], Color(0.08, 0.10, 0.16, alpha * 0.85), 5.0)
					canvas.draw_line(corners[ci], corners[(ci + 1) % 4], Color(col.r, col.g, col.b, alpha * 0.95), 2.4)
				canvas.draw_line(corners[0], corners[2], Color(0.95, 0.80, 0.38, alpha * 0.9), 2.2)
				canvas.draw_line(corners[1], corners[3], Color(0.95, 0.80, 0.38, alpha * 0.9), 2.2)
			"void_shockwave", "soul_ring":
				canvas.draw_arc(center, rad * 0.62, 0.0, TAU, 24, Color(1.0, 1.0, 1.0, alpha * 0.78), 2.2)
			"phantom_dash":
				var dr := rad * 0.85
				var pts := PackedVector2Array([
					center + Vector2(0, -dr),
					center + Vector2(dr * 0.75, 0),
					center + Vector2(0, dr),
					center + Vector2(-dr * 0.75, 0),
				])
				for di in 4:
					canvas.draw_line(pts[di], pts[(di + 1) % 4], Color(col.r, col.g, col.b, alpha * 0.92), 2.6)
				canvas.draw_arc(center, rad * 0.56, 0.0, TAU, 18, Color(1.0, 1.0, 1.0, alpha * 0.65), 1.8)
			"earth_crack":
				for ki in 5:
					var ang := float(ki) * (TAU / 5.0) + 0.2
					var rdir := Vector2(cos(ang), sin(ang))
					var rperp := rdir.orthogonal()
					var kp1 := center + rdir * rad * 0.5 + rperp * ((1.0 if ki % 2 == 0 else -1.0) * 6.0)
					var kp2 := center + rdir * rad * 1.1
					canvas.draw_line(center, kp1, Color(col.r, col.g, col.b, alpha * 0.92), 3.2)
					canvas.draw_line(kp1, kp2, Color(col.r, col.g, col.b, alpha * 0.85), 2.2)
		for cell in br.cells:
			if cell is Array and cell.size() >= 2:
				var rx := float(int(cell[0])) * TILE
				var ry := float(int(cell[1])) * TILE
				canvas.draw_rect(Rect2(rx + 4, ry + 4, TILE - 8, TILE - 8), Color(col.r, col.g, col.b, alpha * 0.22), true)

	# 4. Sky-to-ground Tribulation lightning pillars
	for pl in _active_pillars:
		var frac := clampf(float(now_ms - int(pl.start_ms)) / maxf(1.0, float(pl.dur_ms)), 0.0, 1.0)
		var alpha := 1.0 - frac * frac
		var wx := float(pl.x)
		var wy := float(pl.y)
		var top_y := wy - 480.0
		var w_outer := 26.0 * (1.0 - frac * 0.5)
		var w_inner := 10.0 * (1.0 - frac * 0.4)
		canvas.draw_rect(Rect2(wx - w_outer * 0.5, top_y, w_outer, 480.0 + 18.0), Color(0.45, 0.86, 1.0, alpha * 0.52), true)
		canvas.draw_rect(Rect2(wx - w_inner * 0.5, top_y, w_inner, 480.0 + 12.0), Color(1.0, 1.0, 1.0, alpha * 0.95), true)
		canvas.draw_circle(Vector2(wx, wy), lerpf(16.0, 68.0, frac), Color(0.75, 0.95, 1.0, alpha * 0.45))

	# 4b. Gu Long ink-wash finishing slashes & vermilion square calligraphy seal stamps
	var sfont := ThemeDB.fallback_font
	for sk in _active_ink_seals:
		var frac := clampf(float(now_ms - int(sk.start_ms)) / maxf(1.0, float(sk.dur_ms)), 0.0, 1.0)
		var fade := clampf(1.0 - maxf(0.0, (frac - 0.52) / 0.48), 0.0, 1.0)
		var stroke_p := clampf(frac / 0.22, 0.0, 1.0)
		var center := Vector2(float(sk.x), float(sk.y))
		var p0 := center + Vector2(-46.0, 32.0)
		var p1 := p0.lerp(center + Vector2(52.0, -34.0), stroke_p)
		var ink := Color(0.04, 0.05, 0.09, 0.92 * fade)
		var rim_c: Color = sk.col
		canvas.draw_line(p0, p1, ink, 11.0 * (1.0 - frac * 0.25))
		canvas.draw_line(p0 + Vector2(-2.0, 2.0), p1 + Vector2(2.0, -2.0), Color(rim_c.r, rim_c.g, rim_c.b, 0.85 * fade), 4.5)
		canvas.draw_line(p0, p1, Color(1.0, 0.98, 0.92, (1.0 - frac * 0.6) * fade), 2.2)
		for di in 5:
			var ang := 0.5 + float(di) * 0.9
			var dist := 16.0 + float((di * 13) % 24) * (0.6 + frac * 0.4)
			var dp := center + Vector2(cos(ang), sin(ang)) * dist
			var dsz := 3.0 + float(di % 3)
			canvas.draw_rect(Rect2(dp.x, dp.y, dsz, dsz), Color(0.05, 0.06, 0.10, 0.85 * fade), true)
		var seal_txt := str(sk.text).to_upper()
		var sw_box := maxf(46.0, sfont.get_string_size(seal_txt, HORIZONTAL_ALIGNMENT_LEFT, -1, 11).x + 12.0)
		var sh_box := 22.0
		var stamp_s := lerpf(1.38, 1.0, clampf(frac / 0.16, 0.0, 1.0))
		var seal_pos := center + Vector2(18.0, -42.0)
		var seal_rect := Rect2(-sw_box * 0.5, -sh_box * 0.5, sw_box, sh_box)
		canvas.draw_set_transform(seal_pos, -0.06, Vector2(stamp_s, stamp_s))
		canvas.draw_rect(seal_rect, Color(0.76, 0.14, 0.14, 0.92 * fade), true)
		canvas.draw_rect(seal_rect, Color(0.98, 0.92, 0.82, 0.92 * fade), false, 2.0)
		canvas.draw_rect(seal_rect.grow(-3.0), Color(0.98, 0.92, 0.82, 0.55 * fade), false, 1.0)
		var tsz := sfont.get_string_size(seal_txt, HORIZONTAL_ALIGNMENT_LEFT, -1, 11)
		canvas.draw_string(sfont, Vector2(-tsz.x * 0.5, 4.0), seal_txt, HORIZONTAL_ALIGNMENT_LEFT, -1, 11, Color(1.0, 0.96, 0.88, fade))
		canvas.draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)

	# 5. Pre-allocated crisp pixel particles
	for p in _particles:
		if bool(p.alive):
			var age_f := clampf(float(now_ms - int(p.born_ms)) / maxf(1.0, float(p.life_ms)), 0.0, 1.0)
			var pc: Color = p.col
			pc.a = 1.0 - age_f * age_f
			var sz := float(p.size)
			canvas.draw_rect(Rect2(float(p.x) - sz * 0.5, float(p.y) - sz * 0.5, sz, sz), pc, true)

	# 6. Subtle perimeter screen-edge pulse glow (keeps the center map completely clear)
	if show_combat_flash and _flash_dur_ms > 0 and now_ms - _flash_start_ms <= _flash_dur_ms and camera != null:
		var f_frac := 1.0 - float(now_ms - _flash_start_ms) / maxf(1.0, float(_flash_dur_ms))
		var half := get_viewport().get_visible_rect().size / (2.0 * maxf(0.1, camera.zoom.x))
		var vw := half.x * 2.0
		var vh := half.y * 2.0
		var tl := camera.position - half
		var edge := clampf(minf(vw, vh) * 0.06, 12.0, 42.0)
		var rim := edge * 0.5
		var base_a := _flash_col.a * f_frac
		var c_outer := Color(_flash_col.r, _flash_col.g, _flash_col.b, base_a)
		var c_inner := Color(_flash_col.r, _flash_col.g, _flash_col.b, base_a * 0.35)
		canvas.draw_rect(Rect2(tl.x, tl.y, vw, rim), c_outer, true)
		canvas.draw_rect(Rect2(tl.x, tl.y + vh - rim, vw, rim), c_outer, true)
		canvas.draw_rect(Rect2(tl.x, tl.y + rim, rim, vh - rim * 2.0), c_outer, true)
		canvas.draw_rect(Rect2(tl.x + vw - rim, tl.y + rim, rim, vh - rim * 2.0), c_outer, true)
		canvas.draw_rect(Rect2(tl.x + rim, tl.y + rim, vw - rim * 2.0, rim), c_inner, true)
		canvas.draw_rect(Rect2(tl.x + rim, tl.y + vh - edge, vw - rim * 2.0, rim), c_inner, true)
		canvas.draw_rect(Rect2(tl.x + rim, tl.y + edge, rim, vh - edge * 2.0), c_inner, true)
		canvas.draw_rect(Rect2(tl.x + vw - edge, tl.y + edge, rim, vh - edge * 2.0), c_inner, true)
