extends Node2D
## Xianlu's Godot front-end (first slice). All rules live in the Rust `XianluSim`
## (sim_core via the godot_bridge GDExtension); this script only draws what it reports
## and turns key presses into actions.
##
## Command-line user args (after `--`): `--seed=<n>`, `--screenshot=<png path>`.

const TILE := 32
const LOG_LINES := 8

const MOVE_KEYS := {
	KEY_W: Vector2i(0, -1), KEY_UP: Vector2i(0, -1), KEY_K: Vector2i(0, -1), KEY_KP_8: Vector2i(0, -1),
	KEY_S: Vector2i(0, 1), KEY_DOWN: Vector2i(0, 1), KEY_J: Vector2i(0, 1), KEY_KP_2: Vector2i(0, 1),
	KEY_A: Vector2i(-1, 0), KEY_LEFT: Vector2i(-1, 0), KEY_H: Vector2i(-1, 0), KEY_KP_4: Vector2i(-1, 0),
	KEY_D: Vector2i(1, 0), KEY_RIGHT: Vector2i(1, 0), KEY_L: Vector2i(1, 0), KEY_KP_6: Vector2i(1, 0),
	KEY_Q: Vector2i(-1, -1), KEY_Y: Vector2i(-1, -1), KEY_KP_7: Vector2i(-1, -1),
	KEY_E: Vector2i(1, -1), KEY_U: Vector2i(1, -1), KEY_KP_9: Vector2i(1, -1),
	KEY_Z: Vector2i(-1, 1), KEY_B: Vector2i(-1, 1), KEY_KP_1: Vector2i(-1, 1),
	KEY_C: Vector2i(1, 1), KEY_N: Vector2i(1, 1), KEY_KP_3: Vector2i(1, 1),
}

var sim: XianluSim
var mods_dir := ""
var palette := PackedColorArray()
var roles := {}
var sprites := {}  # sprite key -> Texture2D (or null when missing)
var drawn_revision := -1
var tiles := PackedByteArray()
var visible_cells := PackedByteArray()
var map_size := Vector2i.ZERO
var entities: Array[Dictionary] = []
var floor_tex: Texture2D
var wall_tex: Texture2D
var stairs_down_tex: Texture2D
var stairs_up_tex: Texture2D

var camera: Camera2D
var hud: Label
var log_label: Label
var screenshot_path := ""
var frames := 0


func _ready() -> void:
	var seed := int(Time.get_unix_time_from_system())
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--seed="):
			seed = int(arg.trim_prefix("--seed="))
		elif arg.begins_with("--screenshot="):
			screenshot_path = arg.trim_prefix("--screenshot=")

	camera = Camera2D.new()
	add_child(camera)
	var ui := CanvasLayer.new()
	add_child(ui)
	hud = Label.new()
	hud.position = Vector2(12, 8)
	hud.add_theme_font_size_override("font_size", 16)
	ui.add_child(hud)
	log_label = Label.new()
	log_label.anchor_top = 1.0
	log_label.anchor_bottom = 1.0
	log_label.offset_left = 12
	log_label.offset_top = -170
	log_label.offset_right = 1260
	log_label.add_theme_font_size_override("font_size", 14)
	log_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	ui.add_child(log_label)

	sim = XianluSim.new()
	mods_dir = ProjectSettings.globalize_path("res://").path_join("../../mods").simplify_path()
	var err := sim.load_mods(mods_dir)
	if err != "":
		push_error("Could not load mods from %s: %s" % [mods_dir, err])
		return
	_start(seed)


func _start(seed: int) -> void:
	var err := sim.new_game(seed)
	if err != "":
		push_error(err)
		return
	drawn_revision = -1


func _load_sprite(key: String) -> Texture2D:
	if key == "":
		return null
	if sprites.has(key):
		return sprites[key]
	var path := mods_dir.path_join("core/sprites/%s.png" % key)
	var tex: Texture2D = null
	if FileAccess.file_exists(path):
		var image := Image.load_from_file(path)
		if image != null:
			tex = ImageTexture.create_from_image(image)
	sprites[key] = tex
	return tex


func _first_sprite(keys: Array) -> Texture2D:
	for key in keys:
		var tex := _load_sprite(key)
		if tex != null:
			return tex
	return null


func _role(name: String) -> Color:
	if palette.is_empty():
		return Color.MAGENTA
	return palette[int(roles.get(name, 0)) % palette.size()]


func _refresh() -> void:
	palette = sim.palette()
	roles = sim.roles()
	var biome := sim.biome_id()
	floor_tex = _first_sprite(["%s_floor" % biome, "floor"])
	wall_tex = _first_sprite(["%s_wall" % biome, "wall"])
	stairs_down_tex = _first_sprite(["%s_stairs_down" % biome, "stairs_down"])
	stairs_up_tex = _first_sprite(["%s_stairs_up" % biome, "stairs_up"])
	RenderingServer.set_default_clear_color(_role("ui_background"))

	map_size = sim.map_size()
	tiles = sim.tiles()
	visible_cells = sim.visibility()
	entities = sim.entities()
	var h: Dictionary = sim.hud()
	if h.has("x"):
		camera.position = Vector2(h.x * TILE + TILE / 2.0, h.y * TILE + TILE / 2.0)

	var status := "%s   HP %d/%d   Qi %d/%d   %s   Progress %d/%d" % [
		h.get("name", "?"), h.get("hp", 0), h.get("max_hp", 0), h.get("qi", 0), h.get("max_qi", 0),
		h.get("stage", ""), h.get("progress", 0), h.get("progress_required", 0)]
	status += "\n%s (%s), floor %d/%d   Turn %d   seed %d" % [
		h.get("zone", ""), h.get("biome", ""), h.get("floor", 0), h.get("floors", 0), h.get("turn", 0), h.get("seed", 0)]
	if sim.outcome() == "player_dead":
		status += "\nYOU HAVE DIED.  F5: new world"
	else:
		status += "\nMove: WASD/arrows/hjkl/numpad   Wait: .   Get: g   Explore: o   Meditate: m   Stairs: > <   Click: walk   F5: new world"
	hud.text = status
	hud.add_theme_color_override("font_color", _role("ui_text"))
	log_label.text = "\n".join(sim.log_lines(LOG_LINES))
	log_label.add_theme_color_override("font_color", _role("ui_text"))
	queue_redraw()


func _process(_delta: float) -> void:
	if sim == null:
		return
	if sim.revision() != drawn_revision:
		drawn_revision = sim.revision()
		_refresh()
	if screenshot_path != "":
		frames += 1
		if frames == 30:
			await RenderingServer.frame_post_draw
			get_viewport().get_texture().get_image().save_png(screenshot_path)
			get_tree().quit()


func _draw() -> void:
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
			var tex: Texture2D = wall_tex if is_wall else floor_tex
			if seen and tex != null:
				draw_texture_rect(tex, rect, false)
			else:
				var role := "wall" if is_wall else "floor"
				if not seen:
					role += "_remembered"
				elif not is_wall and (x * 7 + y * 13 + x * y) % 9 == 0:
					role = "floor_alt"
				draw_rect(rect, _role(role))
			if code == 3 or code == 4:
				var stairs: Texture2D = stairs_down_tex if code == 3 else stairs_up_tex
				if stairs != null:
					draw_texture_rect(stairs, rect, false)
				else:
					draw_string(font, rect.position + Vector2(8, 24), ">" if code == 3 else "<", HORIZONTAL_ALIGNMENT_LEFT, -1, 24, _role("stairs_down"))
	# Items first, then creatures on top.
	for pass_creatures in [false, true]:
		for e in entities:
			if bool(e.is_creature) != pass_creatures:
				continue
			var rect := Rect2(int(e.x) * TILE, int(e.y) * TILE, TILE, TILE)
			var tex := _load_sprite(e.sprite) if not e.dead else null
			if tex != null:
				draw_texture_rect(tex, rect, false)
			else:
				var glyph: String = "%" if e.dead else e.glyph
				var col := _role("ui_danger") if e.dead else palette[int(e.palette_index) % palette.size()]
				draw_string(font, rect.position + Vector2(8, 24), glyph, HORIZONTAL_ALIGNMENT_LEFT, -1, 24, col)


func _unhandled_input(event: InputEvent) -> void:
	if sim == null:
		return
	if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		var cell := Vector2i((get_global_mouse_position() / TILE).floor())
		sim.act_travel(cell.x, cell.y)
		return
	if not (event is InputEventKey) or not event.pressed:
		return
	var key: int = event.keycode
	if key == KEY_F5:
		_start(int(sim.hud().get("seed", 0)) + 1)
	elif event.shift_pressed and key == KEY_PERIOD:
		sim.act_descend()
	elif event.shift_pressed and key == KEY_COMMA:
		sim.act_ascend()
	elif MOVE_KEYS.has(key):
		var d: Vector2i = MOVE_KEYS[key]
		sim.act_move(d.x, d.y)
	elif key == KEY_PERIOD or key == KEY_SPACE or key == KEY_KP_5:
		sim.act_wait()
	elif key == KEY_G or key == KEY_COMMA:
		sim.act_pick_up()
	elif key == KEY_O:
		sim.act_explore()
	elif key == KEY_M:
		sim.act_meditate()
