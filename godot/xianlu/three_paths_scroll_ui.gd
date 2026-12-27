extends Control
## Interactive 88x104 pixel-art scroll chart for Qi (14 Meridians), Body (Ti Xiu) & Soul (Shihai).

signal node_focused(info_text: String, status_kind: String)

const PW := 88
const PH := 104

var path_mode := "qi" # "qi" | "body" | "soul"
var meridians: Array = []
var body_data: Dictionary = {}
var soul_data: Dictionary = {}
var qi_cap_pct := 100
var heart_demon := 0
var is_xinmo := false
var ui_theme_ref
var active_idx := -1
var _img: Image
var _tex: ImageTexture
var _dirty := true
var _node_pts: Array[Dictionary] = []
var _last_dst := Rect2()

func _init() -> void:
	resized.connect(func() -> void: queue_redraw())

func _ready() -> void:
	texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	mouse_filter = Control.MOUSE_FILTER_STOP
	gui_input.connect(_on_gui_input)
	_dirty = true

func mark_dirty() -> void:
	_dirty = true
	queue_redraw()

func idle_hint() -> String:
	if path_mode == "body":
		var sh_txt := " · 500kg Shackles ON" if bool(body_data.get("shackles", false)) else ""
		return "Hover/tap crucible node%s" % sh_txt
	elif path_mode == "soul":
		var bl: int = int(soul_data.get("blades", 0))
		return "Hover/tap soul node · %d Spirit-Blade%s" % [bl, "" if bl == 1 else "s"]
	return "Hover/tap an acupoint · Qi Flow %d%%" % qi_cap_pct

func _on_gui_input(ev: InputEvent) -> void:
	var pos := Vector2(-1, -1)
	var is_tap := false
	if ev is InputEventMouseMotion:
		pos = ev.position
	elif ev is InputEventMouseButton and ev.pressed and ev.button_index == MOUSE_BUTTON_LEFT:
		pos = ev.position
		is_tap = true
	elif ev is InputEventScreenTouch and ev.pressed:
		pos = ev.position
		is_tap = true
	else:
		return
	if _last_dst.size.x <= 1.0 or _node_pts.is_empty():
		return
	var px: float = (pos.x - _last_dst.position.x) * float(PW) / _last_dst.size.x
	var py: float = (pos.y - _last_dst.position.y) * float(PH) / _last_dst.size.y
	var best := -1
	var best_d := 7.5
	for i in _node_pts.size():
		var np: Dictionary = _node_pts[i]
		var d: float = Vector2(px - float(np.x), py - float(np.y)).length()
		if d < best_d:
			best_d = d
			best = i
	if best != active_idx and (best >= 0 or !is_tap):
		active_idx = best
		_dirty = true
		queue_redraw()
		_emit_active()

func _emit_active() -> void:
	if active_idx >= 0 and active_idx < _node_pts.size():
		var np: Dictionary = _node_pts[active_idx]
		var nm: String = str(np.get("name", "Node"))
		var cond: String = str(np.get("condition", "healthy"))
		var detail: String = str(np.get("detail", cond.capitalize()))
		var dot := "●"
		if cond == "blocked" or cond == "dormant":
			dot = "◆"
		elif cond == "damaged" or cond == "severed":
			dot = "✖"
		node_focused.emit("%s %s, %s" % [dot, nm, detail], cond)
	else:
		node_focused.emit(idle_hint(), "idle")

func _px(x: int, y: int, c: Color) -> void:
	if x >= 0 and x < PW and y >= 0 and y < PH:
		_img.set_pixel(x, y, c)

func _blend_px(x: int, y: int, c: Color) -> void:
	if x < 0 or x >= PW or y < 0 or y >= PH:
		return
	var dst: Color = _img.get_pixel(x, y)
	var a: float = c.a
	_img.set_pixel(x, y, Color(
		dst.r * (1.0 - a) + c.r * a,
		dst.g * (1.0 - a) + c.g * a,
		dst.b * (1.0 - a) + c.b * a,
		1.0
	))

func _hline(x0: int, x1: int, y: int, c: Color) -> void:
	var a: int = mini(x0, x1)
	var b: int = maxi(x0, x1)
	for x in range(a, b + 1):
		_px(x, y, c)

func _hline_sym(cx: int, y: int, half_w: int, c: Color) -> void:
	for dx in range(-half_w, half_w + 1):
		_px(cx + dx, y, c)

func _line_px(x0: int, y0: int, x1: int, y1: int, c: Color, dashed := false) -> void:
	var dx: int = absi(x1 - x0)
	var dy: int = -absi(y1 - y0)
	var sx: int = 1 if x0 < x1 else -1
	var sy: int = 1 if y0 < y1 else -1
	var err: int = dx + dy
	var step: int = 0
	var cx: int = x0
	var cy: int = y0
	while true:
		if !dashed or (step % 2 == 0):
			_blend_px(cx, cy, c)
		if cx == x1 and cy == y1:
			break
		var e2: int = 2 * err
		if e2 >= dy:
			err += dy
			cx += sx
		if e2 <= dx:
			err += dx
			cy += sy
		step += 1

func _circle_ring(cx: int, cy: int, r: int, c: Color, dot_step := 1) -> void:
	var steps: int = maxi(16, r * 6)
	var i := 0
	while i < steps:
		var ang: float = TAU * float(i) / float(steps)
		_blend_px(cx + int(round(cos(ang) * float(r))), cy + int(round(sin(ang) * float(r))), c)
		i += dot_step

func _draw_corner_fret(ox: int, oy: int, sx: int, sy: int, gold: Color, gold_hi: Color) -> void:
	var pts: Array[Vector2i] = [
		Vector2i(0, 0), Vector2i(1, 0), Vector2i(2, 0), Vector2i(3, 0), Vector2i(4, 0), Vector2i(5, 0), Vector2i(6, 0),
		Vector2i(0, 1), Vector2i(0, 2), Vector2i(0, 3), Vector2i(0, 4), Vector2i(0, 5), Vector2i(0, 6),
		Vector2i(2, 2), Vector2i(3, 2), Vector2i(4, 2), Vector2i(2, 3), Vector2i(2, 4),
		Vector2i(4, 3), Vector2i(4, 4), Vector2i(3, 4),
	]
	for p in pts:
		var col: Color = gold_hi if (p.x == 0 and p.y == 0) or (p.x == 2 and p.y == 2) else gold
		_px(ox + p.x * sx, oy + p.y * sy, col)

func _draw_scroll_frame(bg_inner: Color, bg_outer: Color, gold: Color, gold_hi: Color, trim: Color) -> void:
	for y in PH:
		for x in PW:
			var dx: float = (float(x) - 44.0) / 49.0
			var dy: float = (float(y) - 48.0) / 58.0
			var t: float = clampf(dx * dx + dy * dy, 0.0, 1.0)
			_img.set_pixel(x, y, bg_inner.lerp(bg_outer, t))
	for x in PW:
		_px(x, 0, gold)
		_px(x, PH - 1, gold)
		if x >= 2 and x <= PW - 3:
			_px(x, 2, trim)
			_px(x, PH - 3, trim)
	for y in PH:
		_px(0, y, gold)
		_px(PW - 1, y, gold)
		if y >= 2 and y <= PH - 3:
			_px(2, y, trim)
			_px(PW - 3, y, trim)
	_draw_corner_fret(2, 2, 1, 1, gold, gold_hi)
	_draw_corner_fret(PW - 3, 2, -1, 1, gold, gold_hi)
	_draw_corner_fret(2, PH - 3, 1, -1, gold, gold_hi)
	_draw_corner_fret(PW - 3, PH - 3, -1, -1, gold, gold_hi)

func _draw_reticle(cx: int, cy: int, r: int, col: Color) -> void:
	var offs: Array[Vector2i] = [
		Vector2i(-r, -r), Vector2i(-r + 1, -r), Vector2i(-r, -r + 1),
		Vector2i(r, -r), Vector2i(r - 1, -r), Vector2i(r, -r + 1),
		Vector2i(-r, r), Vector2i(-r + 1, r), Vector2i(-r, r - 1),
		Vector2i(r, r), Vector2i(r - 1, r), Vector2i(r, r - 1),
	]
	for d in offs:
		_px(cx + d.x, cy + d.y, col)

func _draw_jewel(cx: int, cy: int, col: Color, core_col: Color, is_big: bool, is_active: bool) -> void:
	if is_big:
		var halo := Color(col.r, col.g, col.b, 0.34)
		for dy in range(-4, 5):
			for dx in range(-4, 5):
				var m: int = absi(dx) + absi(dy)
				if m == 5 or m == 4:
					_blend_px(cx + dx, cy + dy, halo)
		for dy in range(-3, 4):
			for dx in range(-3, 4):
				var m: int = absi(dx) + absi(dy)
				if m <= 3:
					_px(cx + dx, cy + dy, col if m >= 2 else core_col)
		_px(cx, cy, Color(1.0, 1.0, 1.0, 1.0))
		if is_active:
			_draw_reticle(cx, cy, 5, core_col)
	else:
		var soft := Color(col.r, col.g, col.b, 0.35)
		for d in [Vector2i(-2, 0), Vector2i(2, 0), Vector2i(0, -2), Vector2i(0, 2), Vector2i(-1, -1), Vector2i(1, -1), Vector2i(-1, 1), Vector2i(1, 1)]:
			_blend_px(cx + d.x, cy + d.y, soft)
		for d in [Vector2i(-1, 0), Vector2i(1, 0), Vector2i(0, -1), Vector2i(0, 1)]:
			_px(cx + d.x, cy + d.y, col)
		_px(cx, cy, core_col)
		if is_active:
			_draw_reticle(cx, cy, 4, Color.html("#f2da8c"))

# ---------------- QI & 14 MERIDIANS SCROLL ----------------
func _node_coord(id_str: String, kind_str: String, m_dict: Dictionary) -> Vector2i:
	match id_str:
		"dantian", "yaodan", "sword_heart", "yin_core", "spirit_seed":
			return Vector2i(44, 54)
		"core_furnace":
			return Vector2i(44, 38)
		"du_vessel":
			return Vector2i(44, 14)
		"ren_vessel":
			return Vector2i(44, 35)
		"lung":
			return Vector2i(35, 31)
		"heart":
			return Vector2i(53, 31)
		"large_intestine":
			return Vector2i(25, 41)
		"small_intestine":
			return Vector2i(63, 41)
		"pericardium":
			return Vector2i(21, 52)
		"triple_burner":
			return Vector2i(67, 52)
		"liver":
			return Vector2i(36, 45)
		"gallbladder":
			return Vector2i(52, 45)
		"spleen":
			return Vector2i(27, 63)
		"stomach":
			return Vector2i(61, 63)
		"kidney":
			return Vector2i(35, 71)
		"bladder":
			return Vector2i(53, 71)
	if kind_str == "dantian":
		return Vector2i(44, 54)
	var fx: int = clampi(int(round(float(m_dict.get("x", 0.5)) * float(PW))), 14, PW - 14)
	var fy: int = clampi(int(round(float(m_dict.get("y", 0.5)) * float(PH))), 12, PH - 16)
	return Vector2i(fx, fy)

func _node_path(id_str: String) -> Array[Vector2i]:
	match id_str:
		"du_vessel":
			return [Vector2i(44, 14), Vector2i(44, 54)]
		"ren_vessel":
			return [Vector2i(44, 24), Vector2i(44, 35), Vector2i(44, 54)]
		"lung":
			return [Vector2i(44, 35), Vector2i(35, 31), Vector2i(25, 41)]
		"heart":
			return [Vector2i(44, 35), Vector2i(53, 31), Vector2i(63, 41)]
		"large_intestine":
			return [Vector2i(35, 31), Vector2i(25, 41), Vector2i(21, 52)]
		"small_intestine":
			return [Vector2i(53, 31), Vector2i(63, 41), Vector2i(67, 52)]
		"pericardium":
			return [Vector2i(25, 41), Vector2i(21, 52)]
		"triple_burner":
			return [Vector2i(63, 41), Vector2i(67, 52)]
		"liver":
			return [Vector2i(44, 54), Vector2i(36, 45)]
		"gallbladder":
			return [Vector2i(44, 54), Vector2i(52, 45)]
		"spleen":
			return [Vector2i(44, 54), Vector2i(27, 63)]
		"stomach":
			return [Vector2i(44, 54), Vector2i(61, 63)]
		"kidney":
			return [Vector2i(27, 63), Vector2i(35, 71), Vector2i(44, 54)]
		"bladder":
			return [Vector2i(61, 63), Vector2i(53, 71), Vector2i(44, 54)]
	return []

func _cond_color(cond: String) -> Color:
	match cond:
		"blocked":
			return Color.html("#eebc42")
		"damaged":
			return Color.html("#eb5e3c")
		"severed":
			return Color.html("#7c2632")
	return Color.html("#35dbae")

func _draw_qi_scroll() -> void:
	_draw_scroll_frame(
		Color.html("#081116"),
		Color.html("#060b0f"),
		Color.html("#8e7642"),
		Color.html("#bca05e"),
		Color.html("#1f3c42")
	)
	_circle_ring(44, 40, 26, Color(0.08, 0.19, 0.23, 0.85), 2)
	_circle_ring(44, 40, 21, Color(0.11, 0.26, 0.30, 0.90), 3)
	for ang_i in 8:
		var ang: float = TAU * float(ang_i) / 8.0
		_px(44 + int(round(cos(ang) * 29.0)), 40 + int(round(sin(ang) * 29.0)), Color.html("#285157"))

	# Carved jade lotus meditation dais
	var dark := Color.html("#112629")
	var shade := Color.html("#173234")
	var mid := Color.html("#26504e")
	var lit := Color.html("#3b736d")
	var edge := Color.html("#9c8246")
	var edge_hi := Color.html("#d4b76e")
	var cx := 44
	for y in range(84, 90):
		var hw: int = 26 if y < 86 else (28 if y < 88 else 30)
		for dx in range(-hw, hw + 1):
			var col: Color = dark
			if y == 84:
				col = edge if absi(dx) < hw else edge_hi
			elif y == 88:
				col = shade
			elif y == 89:
				col = Color.html("#0a1618")
			elif absi(dx) == hw:
				col = Color.html("#0d1e21")
			elif dx % 6 == 0:
				col = mid
			_px(cx + dx, y, col)
	var petal_centers := [-22, -13, -5, 5, 13, 22]
	for pc_v in petal_centers:
		var pc: int = int(pc_v)
		for py in range(76, 84):
			var hw: int = int(clampf(1.0 + sin(float(py - 76) / 7.0 * PI) * 4.5, 1.0, 5.0))
			for dx in range(-hw, hw + 1):
				var col: Color = mid
				if py == 76 or (absi(dx) == hw and py < 81) or (dx == 0 and py >= 78 and py <= 81):
					col = lit
				elif py >= 82 or absi(dx) == hw:
					col = shade
				_px(cx + pc + dx, py, col)
	for py in range(75, 84):
		var hw: int = int(clampf(1.0 + sin(float(py - 75) / 8.0 * PI) * 5.0, 1.0, 5.0))
		for dx in range(-hw, hw + 1):
			var col: Color = lit if (py <= 77 or (dx == 0 and py <= 80)) else (mid if absi(dx) < hw else shade)
			_px(cx + dx, py, col)
	for gx_v in [-20, -10, 0, 10, 20]:
		_px(cx + int(gx_v), 84, edge_hi)

	# Seated Daoist cultivator silhouette
	var out_c := Color.html("#0b161b")
	var sh_c := Color.html("#152a32")
	var mid_c := Color.html("#203f4a")
	var lit_c := Color.html("#2e5966")
	var trim_c := Color.html("#437a86")
	var skin_sh := Color.html("#213d46")
	var skin_mid := Color.html("#2e525d")
	var hair_c := Color.html("#101f26")
	var gold_c := Color.html("#caa95c")
	var gold_hi := Color.html("#f2da8c")

	for y in range(8, 14):
		var hw: int = 2 if y == 8 else (3 if y <= 12 else 4)
		_px(cx - hw, y, out_c)
		_px(cx + hw, y, out_c)
		for dx in range(-hw + 1, hw):
			_px(cx + dx, y, Color.html("#193039") if y == 9 and dx <= 1 else hair_c)
	for hx in range(38, 51):
		_px(hx, 10, gold_hi if (hx == 38 or hx == 50) else gold_c)
	_hline_sym(cx, 12, 3, gold_c)
	_px(cx, 12, gold_hi)

	var head_w: Array[int] = [4, 5, 6, 6, 6, 6, 6, 6, 5, 4, 3]
	for i in head_w.size():
		var y: int = 14 + i
		var hw: int = head_w[i]
		_px(cx - hw, y, out_c)
		_px(cx + hw, y, out_c)
		for dx in range(-hw + 1, hw):
			var col: Color = skin_mid
			if y <= 16 or (y == 17 and absi(dx) >= 4):
				col = hair_c
			elif absi(dx) >= hw - 1:
				col = skin_sh
			_px(cx + dx, y, col)
	_hline_sym(cx - 2, 19, 1, Color.html("#13262c"))
	_hline_sym(cx + 2, 19, 1, Color.html("#13262c"))
	_hline_sym(cx, 22, 1, Color.html("#193038"))

	for y in [25, 26]:
		_px(cx - 3, y, out_c)
		_px(cx + 3, y, out_c)
		for dx in range(-2, 3):
			_px(cx + dx, y, skin_sh if absi(dx) == 2 else skin_mid)

	var body_w: Array[int] = [
		7, 10, 13, 15, 16, 17, 18, 19, 20, 21,
		22, 23, 24, 24, 25, 25, 26, 26, 27, 27,
		27, 27, 26, 25, 25, 25, 24, 24, 23, 22, 21,
	]
	for i in body_w.size():
		var y: int = 27 + i
		var hw: int = body_w[i]
		var lit_in: int = 6 if i < 12 else 5
		_px(cx - hw, y, out_c)
		_px(cx + hw, y, out_c)
		for dx in range(-hw + 1, hw):
			var adx: int = absi(dx)
			var col: Color = mid_c
			if adx >= hw - 2:
				col = sh_c
			elif adx <= lit_in:
				col = lit_c
			_px(cx + dx, y, col)
		if y >= 36 and y <= 55:
			var crease: int = 11 + int((y - 36) / 6.0)
			if crease < hw - 2:
				_px(cx - crease, y, sh_c)
				_px(cx + crease, y, sh_c)
		if y >= 27 and y <= 41:
			var lx: int = maxi(0, 6 - int(float(y - 27) / 2.2))
			_px(cx - lx, y, trim_c)
			_px(cx + lx, y, trim_c)

	for y in range(48, 51):
		_hline_sym(cx, y, 12, Color.html("#356672") if y == 49 else Color.html("#1a343c"))
	for y in range(47, 52):
		for dx in range(-2, 3):
			_px(cx + dx, y, gold_c if (y == 47 or y == 51 or absi(dx) == 2) else gold_hi)
	_px(cx, 49, Color.html("#35dbae"))

	var leg_w: Array[int] = [
		22, 24, 26, 27, 29, 30, 30, 30, 30, 30,
		29, 29, 28, 26, 24, 22, 19,
	]
	for i in leg_w.size():
		var y: int = 58 + i
		var hw: int = leg_w[i]
		_px(cx - hw, y, out_c)
		_px(cx + hw, y, out_c)
		for dx in range(-hw + 1, hw):
			var adx: int = absi(dx)
			var col: Color = mid_c
			if y >= 71 or adx >= hw - 2:
				col = sh_c
			elif y <= 63 and adx >= 8 and adx <= hw - 5:
				col = lit_c
			_px(cx + dx, y, col)
	_hline_sym(cx, 74, 22, out_c)

	_node_pts.clear()
	for i in meridians.size():
		var m_var = meridians[i]
		if !(m_var is Dictionary):
			continue
		var m: Dictionary = m_var
		var id_s: String = str(m.get("id", ""))
		var kind_s: String = str(m.get("kind", ""))
		var cond_s: String = str(m.get("condition", "healthy"))
		var pt: Vector2i = _node_coord(id_s, kind_s, m)
		_node_pts.append({
			"x": pt.x,
			"y": pt.y,
			"id": id_s,
			"kind": kind_s,
			"name": str(m.get("name", id_s)),
			"condition": cond_s,
			"detail": cond_s.capitalize(),
		})
		var base_col: Color = _cond_color(cond_s)
		var line_col := Color(base_col.r, base_col.g, base_col.b, 0.58 if cond_s == "healthy" else 0.72)
		var path: Array[Vector2i] = _node_path(id_s)
		if path.size() >= 2:
			for pi in range(path.size() - 1):
				_line_px(path[pi].x, path[pi].y, path[pi + 1].x, path[pi + 1].y, line_col, cond_s == "severed")
		elif kind_s != "dantian":
			_line_px(pt.x, pt.y, 44, 54, line_col, cond_s == "severed")

	var dantian_idx := -1
	for i in _node_pts.size():
		var np: Dictionary = _node_pts[i]
		if str(np.kind) == "dantian":
			dantian_idx = i
			continue
		_draw_jewel(int(np.x), int(np.y), _cond_color(str(np.condition)), Color(0.92, 1.0, 0.97), false, i == active_idx)
	if dantian_idx >= 0:
		var dn: Dictionary = _node_pts[dantian_idx]
		_draw_jewel(int(dn.x), int(dn.y), _cond_color(str(dn.condition)), Color.html("#f2da8c"), true, dantian_idx == active_idx)

# ---------------- BODY (TI XIU) VAJRA CRUCIBLE SCROLL ----------------
func _draw_flame(fx: int, fy: int, fh: int, flip: int) -> void:
	for i in fh:
		var w: int = maxi(1, int(round((1.0 - float(i) / float(maxi(1, fh))) * 4.5)))
		var sway: int = int(round(sin(float(i) * 0.45) * 1.4)) * flip
		for dx in range(-w, w + 1):
			var ad: int = absi(dx)
			var col: Color = Color.html("#f6d268") if float(i) > float(fh) * 0.68 else (Color.html("#f2953a") if ad <= 1 else Color.html("#c93c24"))
			col.a = 0.90 if float(i) > float(fh) * 0.78 else 0.72
			_blend_px(fx + sway + dx, fy - i, col)

func _draw_body_scroll() -> void:
	_draw_scroll_frame(
		Color.html("#180c09"),
		Color.html("#090505"),
		Color.html("#b8853d"),
		Color.html("#f2cf7e"),
		Color.html("#4c2618")
	)
	var cx := 44
	var tier: int = int(body_data.get("tier", 0))
	var shackles: bool = bool(body_data.get("shackles", false))
	var heat_strength: float = 0.22 + float(tier) * 0.025
	for y in range(18, 86):
		for x in range(10, 78):
			var d: float = Vector2((float(x) - float(cx)) / 28.0, (float(y) - 48.0) / 34.0).length()
			if d < 1.0:
				var hc: Color = Color.html("#eb5e3c") if y > 62 else Color.html("#a8341c")
				hc.a = (1.0 - d) * heat_strength
				_blend_px(x, y, hc)

	_circle_ring(cx, 44, 30, Color(0.65, 0.30, 0.14, 0.65), 2)
	_circle_ring(cx, 44, 24, Color(0.88, 0.54, 0.24, 0.50), 3)

	# Carved stone forging pedestal (y = 84..90)
	for y in range(84, 91):
		var hw: int = 27 if y < 86 else (29 if y < 88 else 31)
		for dx in range(-hw, hw + 1):
			var col: Color = Color.html("#1f1512")
			if y == 84:
				col = Color.html("#f2da8c") if absi(dx) == hw else Color.html("#a8743a")
			elif y == 85:
				col = Color.html("#35221a")
			elif y >= 89:
				col = Color.html("#0b0605")
			elif dx % 8 == 0:
				col = Color.html("#2b1b16")
			_px(cx + dx, y, col)

	# Rising Blood-Furnace flames (height grows with Ti Xiu tier)
	var f_main: int = clampi(14 + tier * 2, 14, 30)
	var f_mid: int = clampi(10 + tier, 10, 20)
	_draw_flame(17, 83, f_main, 1)
	_draw_flame(71, 83, f_main, -1)
	_draw_flame(24, 82, f_mid, -1)
	_draw_flame(64, 82, f_mid, 1)
	if tier >= 2:
		_draw_flame(21, 46, 12 + tier, 1)
		_draw_flame(67, 46, 12 + tier, -1)

	var out_c := Color.html("#120807")
	var sh_c := Color.html("#361a14")
	var mid_c := Color.html("#59291e")
	var lit_c := Color.html("#8c442c")
	var rim_c := Color.html("#cc7a40")
	var hair_c := Color.html("#160d0b")
	var gold_c := Color.html("#caa95c")
	var gold_hi := Color.html("#f2da8c")

	# Topknot & headband
	for y in range(7, 14):
		var hw: int = 2 if y == 7 else (3 if y <= 11 else 4)
		_hline_sym(cx, y, hw, out_c)
		for dx in range(-hw + 1, hw):
			_px(cx + dx, y, hair_c)
	_hline_sym(cx, 11, 4, gold_c)
	_px(cx, 11, gold_hi)

	# Head with fierce martial brow
	var hw_head: Array[int] = [4, 5, 6, 6, 6, 6, 5, 4, 3]
	for i in hw_head.size():
		var y: int = 13 + i
		var hw: int = hw_head[i]
		_px(cx - hw, y, out_c)
		_px(cx + hw, y, out_c)
		for dx in range(-hw + 1, hw):
			var col: Color = mid_c
			if y <= 14:
				col = hair_c
			elif absi(dx) >= hw - 1:
				col = sh_c
			elif absi(dx) <= 2 and y >= 15 and y <= 19:
				col = lit_c
			_px(cx + dx, y, col)
	_hline(cx - 3, cx - 1, 17, gold_hi)
	_hline(cx + 1, cx + 3, 17, gold_hi)
	_hline_sym(cx, 20, 1, Color.html("#26120e"))

	# Thick neck & muscular shoulders/torso
	for y in range(22, 25):
		_px(cx - 4, y, out_c)
		_px(cx + 4, y, out_c)
		for dx in range(-3, 4):
			_px(cx + dx, y, sh_c if absi(dx) == 3 else lit_c)
	var torso_w: Array[int] = [11, 15, 17, 19, 20, 20, 19, 18, 17, 16, 15, 13, 12, 12, 11, 11, 12, 12, 13, 13, 12, 12, 12]
	for i in torso_w.size():
		var y: int = 25 + i
		var hw: int = torso_w[i]
		_px(cx - hw, y, out_c)
		_px(cx + hw, y, out_c)
		for dx in range(-hw + 1, hw):
			var ad: int = absi(dx)
			var col: Color = mid_c
			if ad >= hw - 2:
				col = sh_c
			elif y <= 32 and ad >= 3 and ad <= 10:
				col = lit_c
			elif y > 32 and ad <= 5:
				col = lit_c
			elif ad == hw - 3 and y <= 34:
				col = rim_c
			_px(cx + dx, y, col)
		if y >= 29 and y <= 33:
			_px(cx, y, sh_c)
			if y == 33:
				_hline_sym(cx, y, 8, sh_c)
		if y >= 34 and y <= 44 and y % 3 == 0:
			_hline_sym(cx, y, 4, sh_c)
		if y >= 30 and y <= 42:
			_px(cx - 12, y, out_c)
			_px(cx + 12, y, out_c)

	# Braced martial arms & fists
	for side_v in [-1, 1]:
		var side: int = int(side_v)
		var ax: int = cx + side * 19
		for y in range(32, 51):
			var off_x: int = int(round(sin(float(y - 32) / 18.0 * PI) * 3.0)) * side
			var fx: int = ax + off_x
			for dx in range(-3, 4):
				var is_e: bool = absi(dx) == 3 or y == 50
				_px(fx + dx, y, out_c if is_e else (lit_c if absi(dx) <= 1 else mid_c))
		var fcx: int = cx + side * 16
		for y in range(47, 54):
			for dx in range(-3, 4):
				var is_e: bool = y == 47 or y == 53 or absi(dx) == 3
				_px(fcx + dx, y, out_c if is_e else (rim_c if y <= 50 else mid_c))

	# Crimson waist sash & gold buckle
	for y in range(47, 53):
		_hline_sym(cx, y, 12, out_c if (y == 47 or y == 52) else Color.html("#8c281c"))
	_hline_sym(cx, 49, 11, gold_c)
	for y in range(48, 52):
		for dx in range(-2, 3):
			_px(cx + dx, y, gold_c if (y == 48 or y == 51 or absi(dx) == 2) else gold_hi)
	_px(cx, 49, Color.html("#eb5e3c"))

	# Wide Horse-Stance (Mabu) thighs, knees & boots
	for y in range(53, 84):
		var t: float = float(y - 53) / 30.0
		var gap: int = maxi(0, int(round(t * 9.0)) + (2 if y > 60 else 0))
		var leg_out: int = 13 + int(round(float(y - 53) * 0.7)) if y < 63 else (20 + int(round(float(y - 63) * 0.15)) if y < 76 else 22)
		var is_boot: bool = y >= 76
		for side_v in [-1, 1]:
			var side: int = int(side_v)
			for d in range(gap, leg_out + 1):
				var x: int = cx + side * d
				var is_edge: bool = d == gap or d == leg_out or y == 83
				var col: Color = out_c
				if !is_edge:
					if is_boot:
						col = gold_c if y == 76 else Color.html("#261411")
					elif d < gap + 3 or d > leg_out - 2:
						col = sh_c
					elif d > gap + 3 and d < leg_out - 3 and y < 69:
						col = lit_c
					else:
						col = mid_c
				_px(x, y, col)

	# Optional 500kg Black-Iron Shackles on wrists & ankles
	if shackles:
		for cuff_v in [[cx - 16, 46, 4], [cx + 16, 46, 4], [cx - 16, 74, 6], [cx + 16, 74, 6]]:
			var cuff: Array = cuff_v
			var bx: int = int(cuff[0])
			var by: int = int(cuff[1])
			var bhw: int = int(cuff[2])
			_hline_sym(bx, by, bhw, Color.html("#12181c"))
			_hline_sym(bx, by + 1, bhw, Color.html("#52626d"))
			_hline_sym(bx, by + 2, bhw, Color.html("#2e3840"))
			_px(bx - bhw, by + 1, Color.html("#8ea0ad"))
			_px(bx + bhw, by + 1, Color.html("#8ea0ad"))
		_line_px(cx - 10, 76, cx, 80, Color.html("#6a7c87"), true)
		_line_px(cx + 10, 76, cx, 80, Color.html("#6a7c87"), true)
		_line_px(cx - 10, 77, cx, 81, Color.html("#262f35"), true)
		_line_px(cx + 10, 77, cx, 81, Color.html("#262f35"), true)

	# Molten veins linking the 9 Body Crucible nodes
	var v_col := Color(0.95, 0.62, 0.24, 0.72)
	_line_px(44, 15, 44, 60, v_col)
	_line_px(30, 29, 58, 29, v_col)
	_line_px(44, 41, 33, 71, v_col)
	_line_px(44, 41, 55, 71, v_col)

	var r_tiers: Array = body_data.get("region_tiers", [0, 0, 0, 0, 0])
	var od_turns: int = int(body_data.get("overdrive_turns", 0))
	var defs: Array = [
		[44, 15, "Crown (Will)", 0, false],
		[30, 29, "L. Arm (Smash)", 1, false],
		[58, 29, "R. Arm (Smash)", 1, false],
		[44, 31, "Vajra Chest", 3, false],
		[44, 41, "Heart Blood-Furnace", 3, true],
		[44, 51, "Golden Spine Marrow", 2, false],
		[44, 60, "Iron Viscera", 3, false],
		[33, 71, "L. Femur (Unroot)", 4, false],
		[55, 71, "R. Femur (Unroot)", 4, false],
	]
	_node_pts.clear()
	for i in defs.size():
		var d: Array = defs[i]
		var nx: int = int(d[0])
		var ny: int = int(d[1])
		var nm: String = str(d[2])
		var r_idx: int = int(d[3])
		var r_lv: int = int(r_tiers[r_idx]) if r_idx < r_tiers.size() else 0
		var is_heart: bool = bool(d[4])
		var lit_node: bool = r_lv > 0 or tier >= 1 or (is_heart and od_turns > 0)
		var cond_s: String = "healthy" if lit_node else "dormant"
		_node_pts.append({
			"x": nx,
			"y": ny,
			"name": nm,
			"condition": cond_s,
			"detail": "Region Tier %d/9%s" % [r_lv, " · OVERDRIVE" if is_heart and od_turns > 0 else ""],
		})
		var jcol: Color = (Color.html("#ff4a2b") if is_heart and od_turns > 0 else (Color.html("#ff7c3b") if is_heart else Color.html("#f2c14e"))) if lit_node else Color.html("#594238")
		var core: Color = Color.html("#fff4cc") if lit_node else Color.html("#856558")
		_draw_jewel(nx, ny, jcol, core, is_heart, i == active_idx)

# ---------------- SOUL & MIND-SEA (SHIHAI) SCROLL ----------------
func _draw_spirit_blade(bx: int, by: int, dir: int, dim: bool) -> void:
	for i in 11:
		var col: Color = Color.html("#ffffff") if i < 2 else (Color.html("#8be4fa") if i < 7 else Color.html("#f2da8c"))
		if dim:
			col.a = 0.28
			_blend_px(bx, by + i * dir, col)
		else:
			_px(bx, by + i * dir, col)
			if i >= 2 and i <= 6:
				_blend_px(bx - 1, by + i * dir, Color(0.35, 0.82, 0.95, 0.45))
			if i == 7:
				_px(bx - 2, by + i * dir, Color.html("#caa95c"))
				_px(bx + 2, by + i * dir, Color.html("#caa95c"))
				_px(bx - 1, by + i * dir, Color.html("#f2da8c"))
				_px(bx + 1, by + i * dir, Color.html("#f2da8c"))

func _draw_soul_scroll() -> void:
	_draw_scroll_frame(
		Color.html("#121024"),
		Color.html("#06060d"),
		Color.html("#9e88c4"),
		Color.html("#dec8ff"),
		Color.html("#2d2952")
	)
	var cx := 44
	var tier: int = int(soul_data.get("tier", 0))
	var blades: int = clampi(int(soul_data.get("blades", 0)), 0, 6)
	var illusion_on: bool = int(soul_data.get("illusion_turns", 0)) > 0

	for y in range(10, 78):
		for x in range(8, 80):
			var d: float = Vector2((float(x) - float(cx)) / 28.0, (float(y) - 38.0) / 28.0).length()
			if d < 1.0:
				var mc := Color(0.43, 0.30, 0.84, (1.0 - d) * (0.34 if illusion_on else 0.24))
				_blend_px(x, y, mc)

	# Crimson Xinmo shadow-wisps at upper corners when Heart Demon or Xinmo is active
	if heart_demon > 0 or is_xinmo:
		_line_px(10, 12, 18, 21, Color(0.79, 0.22, 0.33, 0.50), true)
		_line_px(13, 9, 22, 16, Color(0.56, 0.13, 0.23, 0.44), true)
		_line_px(78, 12, 70, 21, Color(0.79, 0.22, 0.33, 0.50), true)
		_px(14, 15, Color.html("#ff5c77"))
		_px(74, 15, Color.html("#ff5c77"))

	# Concentric Divine-Sense Halo Rings scaled by Soul Tier
	_circle_ring(cx, 36, 17, Color(0.80, 0.70, 1.0, 0.72), 3)
	if tier >= 1:
		_circle_ring(cx, 36, 23, Color(0.36, 0.82, 0.92, 0.65), 2)
	if tier >= 2:
		_circle_ring(cx, 36, 29, Color(0.48, 0.36, 0.79, 0.55), 2)
	for i in 8:
		var a: float = TAU * float(i) / 8.0
		_px(cx + int(round(cos(a) * 31.0)), 36 + int(round(sin(a) * 31.0)), Color.html("#e2d2ff"))

	# Shimmering Mind-Sea (Shihai) water waves at base (y = 72..98)
	for y in range(72, 99):
		for x in range(3, 85):
			var wave: bool = sin(float(x) * 0.22 + float(y) * 0.9) > 0.58
			var depth: float = float(y - 72) / 26.0
			var base_c: Color = Color.html("#1b2b4a") if depth < 0.35 else (Color.html("#121d36") if depth < 0.70 else Color.html("#0b1224"))
			_px(x, y, (Color.html("#59d2f2") if depth < 0.45 else Color.html("#3a6ba3")) if wave else base_c)

	# Nine-petal Violet-Gold Soul Lotus (y = 62..75)
	var petals := [-20, -13, -6, 0, 6, 13, 20]
	for idx in petals.size():
		var pc: int = int(petals[idx])
		var top: int = 62 if idx == 3 else (64 if absi(pc) < 10 else 66)
		for py in range(top, 76):
			var hw: int = maxi(1, int(round(1.0 + sin(float(py - top) / float(maxi(1, 75 - top)) * PI) * 4.2)))
			for dx in range(-hw, hw + 1):
				var col: Color = Color.html("#e8cfff") if py <= top + 2 else (Color.html("#6238a8") if absi(dx) == hw else (Color.html("#d8b4ff") if dx == 0 else Color.html("#8d5bd4")))
				_px(cx + pc + dx, py, col)
	_hline_sym(cx, 75, 22, Color.html("#f2da8c"))

	# Floating Radiant Astral Yin-Soul Avatar in lotus pose (y = 12..59)
	var a_out := Color.html("#271e4a")
	var a_sh := Color.html("#3b4a8c")
	var a_mid := Color.html("#5893c7")
	var a_lit := Color.html("#8be4fa")
	var a_core := Color.html("#e8fbff")

	for y in range(12, 17):
		_hline_sym(cx, y, 2 if y == 12 else 3, a_sh)
	_hline_sym(cx, 14, 5, Color.html("#e8d2ff"))
	var s_head: Array[int] = [4, 5, 5, 5, 5, 4, 3]
	for i in s_head.size():
		var y: int = 17 + i
		var hw: int = s_head[i]
		_px(cx - hw, y, a_out)
		_px(cx + hw, y, a_out)
		for dx in range(-hw + 1, hw):
			_px(cx + dx, y, a_core if absi(dx) <= 2 and y >= 19 else a_lit)
	_px(cx - 2, 20, Color.html("#3a6ba3"))
	_px(cx + 2, 20, Color.html("#3a6ba3"))

	var s_body: Array[int] = [7, 10, 12, 13, 14, 15, 15, 15, 14, 14, 13, 12, 11, 11, 10, 10, 12, 14, 16, 17, 18, 17, 15, 12, 9, 6, 3]
	for i in s_body.size():
		var y: int = 25 + i
		var hw: int = s_body[i]
		_px(cx - hw, y, a_out)
		_px(cx + hw, y, a_out)
		for dx in range(-hw + 1, hw):
			var ad: int = absi(dx)
			var col: Color = a_mid
			if ad >= hw - 2:
				col = a_sh
			elif ad <= 2 and i < 12:
				col = a_core
			elif ad <= 4 and i < 16:
				col = a_lit
			if y == 45 and ad < 8:
				col = Color.html("#e8d2ff")
			_px(cx + dx, y, col)
	_line_px(cx - 10, 50, cx - 18, 63, Color(0.55, 0.89, 0.98, 0.65))
	_line_px(cx + 10, 50, cx + 18, 63, Color(0.55, 0.89, 0.98, 0.65))

	# Three Soul-Severing (San Zhan) Seal Marks above the Niwan Crown
	var sevs: Array = soul_data.get("severings", [false, false, false])
	for si in 3:
		var sx: int = cx - 10 + si * 10
		var lit_s: bool = si < sevs.size() and bool(sevs[si])
		_draw_jewel(sx, 8, Color.html("#ffd97d") if lit_s else Color.html("#3c305c"), Color.html("#ffffff") if lit_s else Color.html("#6e5d94"), false, false)

	# Orbiting Telekinetic Spirit-Blades (bright for real bound/active count, faint phantom slots if 0)
	var bound_sids: Array = soul_data.get("bound_blade_sids", [])
	var show_blades: int = maxi(blades, bound_sids.size())
	var blade_slots: Array = [
		[16, 28, 1],
		[72, 28, 1],
		[22, 54, -1],
		[66, 54, -1],
		[11, 41, 1],
		[77, 41, 1],
	]
	var show_count: int = clampi(show_blades, 0, 6) if show_blades > 0 else 2
	for bi in show_count:
		var bs: Array = blade_slots[bi]
		_draw_spirit_blade(int(bs[0]), int(bs[1]), int(bs[2]), show_blades == 0)

	var s_defs: Array = [
		[44, 16, "Upper Niwan Crown", Color.html("#cbb3ff"), false, "Tier %d/6 Resonance" % tier],
		[44, 28, "Sea of Consciousness", Color.html("#5bd2eb"), true, "Soul-Force %d/%d" % [int(soul_data.get("force", 0)), int(soul_data.get("max_force", 30))]],
		[31, 38, "L. Yin-Soul Orbit", Color.html("#8be4fa"), false, "Astral %dt" % int(soul_data.get("astral_turns", 0))],
		[57, 38, "R. Yin-Soul Orbit", Color.html("#8be4fa"), false, "Illusion %dt" % int(soul_data.get("illusion_turns", 0))],
		[44, 46, "Astral Lotus Heart", Color.html("#b084f5"), false, "%d Spirit-Blades" % blades],
		[44, 67, "Nine-Petal Soul Lotus", Color.html("#f2da8c"), false, "Mind-Sea Anchor"],
	]
	_node_pts.clear()
	for i in s_defs.size():
		var sd: Array = s_defs[i]
		var nx: int = int(sd[0])
		var ny: int = int(sd[1])
		_node_pts.append({
			"x": nx,
			"y": ny,
			"name": str(sd[2]),
			"condition": "healthy",
			"detail": str(sd[5]),
		})
		_draw_jewel(nx, ny, sd[3] as Color, Color(1.0, 1.0, 1.0), bool(sd[4]), i == active_idx)

func _rebuild_pixel_scroll() -> void:
	_dirty = false
	if _img == null:
		_img = Image.create(PW, PH, false, Image.FORMAT_RGBA8)
	if path_mode == "body":
		_draw_body_scroll()
	elif path_mode == "soul":
		_draw_soul_scroll()
	else:
		_draw_qi_scroll()
	if _tex == null:
		_tex = ImageTexture.create_from_image(_img)
	else:
		_tex.update(_img)

func _draw() -> void:
	var sz: Vector2 = size
	if sz.x < 40.0 or sz.y < 40.0:
		return
	var bg_s: String = "#0a0505" if path_mode == "body" else ("#06060d" if path_mode == "soul" else "#070d11")
	draw_rect(Rect2(Vector2.ZERO, sz), Color.html(bg_s), true)
	if _dirty or _tex == null:
		_rebuild_pixel_scroll()
	var scale_f: float = minf(sz.x / float(PW), sz.y / float(PH))
	if scale_f >= 2.0:
		scale_f = floorf(scale_f)
	var dst_sz := Vector2(float(PW) * scale_f, float(PH) * scale_f)
	var dst_pos := Vector2(maxf(0.0, (sz.x - dst_sz.x) * 0.5), maxf(0.0, (sz.y - dst_sz.y) * 0.5))
	_last_dst = Rect2(dst_pos.floor(), dst_sz.floor())
	draw_texture_rect(_tex, _last_dst, false)


func _exit_tree() -> void:
	cleanup_refs()


func cleanup_refs() -> void:
	_img = null
	_tex = null
