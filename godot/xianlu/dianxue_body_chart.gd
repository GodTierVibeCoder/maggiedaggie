extends Control
## Interactive pixel-art Dianxue Acupoint Body Chart canvas.

const JianghuACUPOINT_NODES := [
	["mute", "Tanzhong", Vector2i(54, 41), "Silences Qi Arts"],
	["disarm", "Quchi", Vector2i(31, 53), "Disarms Weapon"],
	["rupture", "Dantian", Vector2i(54, 60), "3-Turn Delayed Rupture"],
	["root", "Yongquan", Vector2i(44, 113), "Immobilizes Steps"],
]

signal point_selected(key: String)
signal point_hovered(key: String)

const PW := 108
const PH := 128

var selected_key: String = "mute"
var sealed_keys: Array[String] = []
var delayed_pending: bool = false
var _hover_key: String = ""
var _img: Image
var _base_img: Image
var _tex: ImageTexture
var _dirty: bool = true
var _last_dst: Rect2 = Rect2()

func _init() -> void:
	custom_minimum_size = Vector2(216, 256)
	texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	mouse_filter = Control.MOUSE_FILTER_STOP
	resized.connect(func() -> void: queue_redraw())

func _exit_tree() -> void:
	_img = null
	_base_img = null
	_tex = null

func configure(sel: String, sealed: Array[String], pending: bool) -> void:
	selected_key = sel
	sealed_keys = sealed
	delayed_pending = pending
	_dirty = true
	queue_redraw()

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

func _hline_sym(cx: int, y: int, half_w: int, c: Color) -> void:
	for dx in range(-half_w, half_w + 1):
		_px(cx + dx, y, c)

func _line_px(x0: int, y0: int, x1: int, y1: int, c: Color, dashed: bool = false) -> void:
	var dx: int = absi(x1 - x0)
	var dy: int = -absi(y1 - y0)
	var sx: int = 1 if x0 < x1 else -1
	var sy: int = 1 if y0 < y1 else -1
	var err: int = dx + dy
	var step: int = 0
	var cx: int = x0
	var cy: int = y0
	while true:
		if not dashed or (step % 2 == 0):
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

func _circle_ring(cx: int, cy: int, r: int, c: Color, dot_step: int = 1) -> void:
	var steps: int = maxi(20, r * 6)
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

func _draw_scroll_frame() -> void:
	var bg_inner := Color.html("#09161b")
	var bg_outer := Color.html("#04090c")
	var gold := Color.html("#9a7e44")
	var gold_hi := Color.html("#ecd084")
	var trim := Color.html("#1e3f47")
	for y in PH:
		for x in PW:
			var dx: float = (float(x) - 54.0) / 60.0
			var dy: float = (float(y) - 58.0) / 72.0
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

func _draw_plinth(cx: int) -> void:
	var p_dark := Color.html("#0f2226")
	var p_shade := Color.html("#173136")
	var p_mid := Color.html("#22494d")
	var p_lit := Color.html("#316368")
	var gold := Color.html("#9a7e44")
	var gold_hi := Color.html("#ecd084")
	# Soft pedestal glow under feet
	for y in range(112, 116):
		for dx in range(-20, 21):
			var a: float = clampf((1.0 - float(absi(dx)) / 22.0) * 0.25, 0.0, 0.25)
			_blend_px(cx + dx, y, Color(0.24, 0.72, 0.64, a))
	# Two-tier carved bronze-jade medical plinth (y = 115..123)
	for y in range(115, 124):
		var hw: int = 24 if y < 118 else (28 if y < 121 else 32)
		for dx in range(-hw, hw + 1):
			var ad: int = absi(dx)
			var col: Color = p_dark
			if y == 115:
				col = gold_hi if (ad == hw or ad % 10 == 0) else gold
			elif y == 118:
				col = gold if ad < hw else gold_hi
			elif y == 123:
				col = Color.html("#071012")
			elif ad == hw:
				col = Color.html("#0b181b")
			elif y == 116 or y == 119:
				col = p_lit if dx % 6 != 0 else p_mid
			elif dx % 6 == 0:
				col = p_mid
			else:
				col = p_shade
			_px(cx + dx, y, col)

func _draw_body_silhouette(cx: int) -> void:
	var out_c := Color.html("#081216")
	var sh_c := Color.html("#142b33")
	var mid_c := Color.html("#214550")
	var lit_c := Color.html("#326472")
	var hi_c := Color.html("#4b8a99")
	var hair_c := Color.html("#0f1e24")
	var gold_c := Color.html("#caa758")
	var gold_hi := Color.html("#f4dc92")

	# Subtle ambient aura behind torso
	for y in range(14, 96):
		for x in range(18, 90):
			var d: float = Vector2((float(x) - float(cx)) / 34.0, (float(y) - 52.0) / 42.0).length()
			if d < 1.0:
				_blend_px(x, y, Color(0.18, 0.56, 0.54, (1.0 - d) * 0.14))

	# Topknot & gold hairpin (y = 7..13)
	for y in range(7, 14):
		var hw: int = 2 if y == 7 else (3 if y <= 11 else 4)
		_px(cx - hw, y, out_c)
		_px(cx + hw, y, out_c)
		for dx in range(-hw + 1, hw):
			_px(cx + dx, y, Color.html("#1d353e") if (y == 8 and dx <= 1) else hair_c)
	for hx in range(cx - 7, cx + 8):
		_px(hx, 10, gold_hi if (hx == cx - 7 or hx == cx + 7 or hx == cx) else gold_c)
	_hline_sym(cx, 13, 4, gold_c)
	_px(cx, 13, gold_hi)

	# Sculpted head & jawline (y = 14..25)
	var head_w: Array[int] = [4, 5, 6, 7, 7, 7, 7, 6, 6, 5, 4, 3]
	for i in head_w.size():
		var y: int = 14 + i
		var hw: int = head_w[i]
		_px(cx - hw, y, out_c)
		_px(cx + hw, y, out_c)
		for dx in range(-hw + 1, hw):
			var ad: int = absi(dx)
			var col: Color = mid_c
			if y <= 16 or (y == 17 and ad >= 5):
				col = hair_c
			elif ad >= hw - 1:
				col = sh_c
			elif ad <= 2 and y >= 18 and y <= 23:
				col = hi_c if (dx == 0 and y >= 19 and y <= 21) else lit_c
			_px(cx + dx, y, col)
	# Ears
	for ey in [18, 19, 20]:
		_px(cx - 8, ey, out_c)
		_px(cx - 7, ey, sh_c if ey == 20 else lit_c)
		_px(cx + 8, ey, out_c)
		_px(cx + 7, ey, sh_c if ey == 20 else lit_c)
	# Serene brows, eyes & mouth
	_hline_sym(cx - 2, 18, 1, sh_c)
	_hline_sym(cx + 2, 18, 1, sh_c)
	_px(cx - 3, 19, out_c)
	_px(cx - 2, 19, Color.html("#0d1c22"))
	_px(cx + 2, 19, Color.html("#0d1c22"))
	_px(cx + 3, 19, out_c)
	_hline_sym(cx, 23, 1, sh_c)

	# Neck & collarbone highlight (y = 26..31)
	var neck_w: Array[int] = [3, 3, 4, 4, 6, 9]
	for i in neck_w.size():
		var y: int = 26 + i
		var hw: int = neck_w[i]
		_px(cx - hw, y, out_c)
		_px(cx + hw, y, out_c)
		for dx in range(-hw + 1, hw):
			var ad: int = absi(dx)
			var col: Color = mid_c
			if ad >= hw - 1:
				col = sh_c
			elif ad <= 1 or (y == 31 and ad >= 2 and ad <= 7):
				col = lit_c
			_px(cx + dx, y, col)

	# Sculpted standing thighs, knees, calves & bare feet (y = 67..114)
	for y in range(67, 115):
		var gap: int = 1
		var leg_out: int = 13
		if y <= 76:
			gap = 1 if y < 71 else 2
			leg_out = 13 if y < 72 else 12
		elif y <= 87:
			gap = 3
			leg_out = 12 if y < 82 else 11
		elif y <= 92:
			gap = 4
			leg_out = 10
		elif y <= 101:
			gap = 4
			leg_out = 11 if (y >= 95 and y <= 98) else 10
		elif y <= 108:
			gap = 5
			leg_out = 10 if y < 105 else 9
		else:
			gap = 5
			leg_out = 12 if y >= 111 else 10
		for side_v in [-1, 1]:
			var side: int = int(side_v)
			for d in range(gap, leg_out + 1):
				var x: int = cx + side * d
				var is_edge: bool = (d == gap or d == leg_out or y == 114)
				var col: Color = out_c
				if not is_edge:
					var mid_leg: int = (gap + leg_out) / 2
					if d == gap + 1 or d == leg_out - 1:
						col = sh_c
					elif absi(d - mid_leg) <= 1 and y >= 70 and y <= 104:
						col = hi_c if (y >= 88 and y <= 91) else lit_c
					elif y >= 111:
						col = lit_c if d >= gap + 2 and d <= leg_out - 2 else mid_c
					else:
						col = mid_c
				_px(x, y, col)
		# Subtle knee cap shading
		if y == 89 or y == 90:
			_px(cx - 7, y, hi_c)
			_px(cx + 7, y, hi_c)

	# Open anatomical arms, elbows, forearms & palms (y = 33..74)
	for side_v in [-1, 1]:
		var side: int = int(side_v)
		for y in range(33, 69):
			var t: float = 0.0
			var center_x: float = float(cx + side * 16)
			var arm_hw: int = 3
			if y <= 53:
				t = float(y - 33) / 20.0
				center_x = float(cx) + float(side) * (16.0 + t * 7.0)
				arm_hw = 4 if y < 38 else 3
			else:
				t = float(y - 53) / 15.0
				center_x = float(cx) + float(side) * (23.0 + t * 5.0)
				arm_hw = 3 if y < 63 else 2
			var icx: int = int(round(center_x))
			for dx in range(-arm_hw, arm_hw + 1):
				var is_edge: bool = (absi(dx) == arm_hw or y == 33)
				var col: Color = out_c
				if not is_edge:
					if absi(dx) == arm_hw - 1:
						col = sh_c
					elif dx == 0:
						col = hi_c if (y >= 34 and y <= 40) else lit_c
					else:
						col = mid_c
				_px(icx + dx, y, col)
		# Open palm & thumb spur (y = 68..74)
		var pcx: int = cx + side * 28
		for py in range(68, 74):
			var phw: int = 3 if py <= 71 else 2
			for dx in range(-phw, phw + 1):
				var is_e: bool = (absi(dx) == phw or py == 73)
				_px(pcx + dx, py, out_c if is_e else (lit_c if absi(dx) <= 1 and py <= 71 else mid_c))
		# Thumb & finger tips
		_px(pcx - side * 3, 69, lit_c)
		_px(pcx - side * 4, 70, out_c)
		_px(pcx - 1, 74, out_c)
		_px(pcx + 1, 74, out_c)
		_px(pcx, 74, sh_c)

	# Anatomical torso: shoulders, pectorals, ribcage, abs, sash & hips (y = 32..66)
	var torso_w: Array[int] = [
		13, 16, 16, 15, 15, 14, 14, 14, 13, 13, 13, 12,
		11, 11, 10, 10, 10, 10, 10, 10, 11, 11, 11, 11,
		12, 12, 12, 12, 13, 13, 13, 13, 13, 13, 13,
	]
	for i in torso_w.size():
		var y: int = 32 + i
		var hw: int = torso_w[i]
		_px(cx - hw, y, out_c)
		_px(cx + hw, y, out_c)
		for dx in range(-hw + 1, hw):
			var ad: int = absi(dx)
			var col: Color = mid_c
			if ad >= hw - 1:
				col = sh_c
			elif y >= 34 and y <= 41 and ad >= 2 and ad <= 9:
				col = hi_c if (y >= 36 and y <= 38 and ad >= 4 and ad <= 7) else lit_c
			elif y >= 43 and y <= 56 and ad <= 4:
				col = lit_c
			elif y >= 63 and ad >= 3 and ad <= 9:
				col = lit_c
			_px(cx + dx, y, col)
		# Sternum groove & under-pec contour
		if y >= 33 and y <= 42:
			_px(cx, y, sh_c)
		if y == 42:
			_hline_sym(cx, y, 10, sh_c)
			_px(cx, y, out_c)
		# Abdominal creases
		if y == 46 or y == 50 or y == 54:
			_hline_sym(cx, y, 4, sh_c)
		# Ribcage outer muscle lines
		if y >= 44 and y <= 54:
			_px(cx - 7, y, sh_c)
			_px(cx + 7, y, sh_c)

	# Daoist waist sash & bronze-gold clasp framing Dantian (54, 60)
	for y in range(57, 63):
		_hline_sym(cx, y, 12, out_c if (y == 57 or y == 62) else Color.html("#1a3840"))
		if y == 59 or y == 60:
			_hline_sym(cx, y, 11, Color.html("#2f6873"))
	for y in range(57, 63):
		for dx in range(-3, 4):
			var is_rim: bool = (y == 57 or y == 62 or absi(dx) == 3)
			_px(cx + dx, y, gold_c if is_rim else Color.html("#152f36"))
	_px(cx - 3, 57, gold_hi)
	_px(cx + 3, 57, gold_hi)

func _draw_meridians(cx: int) -> void:
	var main_c := Color(0.21, 0.78, 0.70, 0.78)
	var sub_c := Color(0.14, 0.47, 0.45, 0.72)

	# Central Conception / Governing midline & parallel trunk channels
	_line_px(cx, 12, cx, 64, main_c)
	_line_px(cx - 4, 34, cx - 4, 58, sub_c)
	_line_px(cx + 4, 34, cx + 4, 58, sub_c)

	# Symmetric arm channels through Quchi (31/77, 53) to palms
	for side_v in [-1, 1]:
		var s: int = int(side_v)
		_line_px(cx, 33, cx + s * 16, 34, sub_c)
		_line_px(cx + s * 16, 34, cx + s * 23, 53, main_c)
		_line_px(cx + s * 23, 53, cx + s * 28, 67, main_c)
		_line_px(cx + s * 28, 67, cx + s * 29, 71, sub_c)
		# Symmetric leg channels to Yongquan (44/64, 113)
		_line_px(cx, 60, cx + s * 7, 68, sub_c)
		_line_px(cx + s * 7, 68, cx + s * 8, 89, main_c)
		_line_px(cx + s * 8, 89, cx + s * 8, 107, main_c)
		_line_px(cx + s * 8, 107, cx + s * 10, 113, sub_c)

	# Minor reference acupoint sparks (1px-2px)
	var spark_hi := Color.html("#9ff7e8")
	var spark_mid := Color.html("#35dbae")
	var minor_pts: Array[Vector2i] = [
		Vector2i(54, 12), # Baihui
		Vector2i(38, 34), Vector2i(70, 34), # Jianyu
		Vector2i(77, 53), # R. Quchi
		Vector2i(26, 67), Vector2i(82, 67), # Neiguan
		Vector2i(46, 89), Vector2i(62, 89), # Zusanli
		Vector2i(64, 113), # R. Yongquan
	]
	for mp in minor_pts:
		_px(mp.x, mp.y, spark_hi)
		_blend_px(mp.x - 1, mp.y, spark_mid * Color(1, 1, 1, 0.55))
		_blend_px(mp.x + 1, mp.y, spark_mid * Color(1, 1, 1, 0.55))
		_blend_px(mp.x, mp.y - 1, spark_mid * Color(1, 1, 1, 0.55))
		_blend_px(mp.x, mp.y + 1, spark_mid * Color(1, 1, 1, 0.55))

func _draw_reticle(cx: int, cy: int, r: int, col: Color) -> void:
	var offs: Array[Vector2i] = [
		Vector2i(-r, -r), Vector2i(-r + 1, -r), Vector2i(-r, -r + 1),
		Vector2i(r, -r), Vector2i(r - 1, -r), Vector2i(r, -r + 1),
		Vector2i(-r, r), Vector2i(-r + 1, r), Vector2i(-r, r - 1),
		Vector2i(r, r), Vector2i(r - 1, r), Vector2i(r, r - 1),
	]
	for d in offs:
		_px(cx + d.x, cy + d.y, col)

func _draw_jewel(cx: int, cy: int, col: Color, core_col: Color, is_big: bool, is_active: bool, is_hover: bool) -> void:
	var halo := Color(col.r, col.g, col.b, 0.36 if is_active else 0.28)
	if is_big:
		for dy in range(-4, 5):
			for dx in range(-4, 5):
				var m: int = absi(dx) + absi(dy)
				if m == 4 or m == 5:
					_blend_px(cx + dx, cy + dy, halo)
		for dy in range(-3, 4):
			for dx in range(-3, 4):
				var m: int = absi(dx) + absi(dy)
				if m <= 3:
					_px(cx + dx, cy + dy, col if m >= 2 else core_col)
	else:
		for dy in range(-3, 4):
			for dx in range(-3, 4):
				var m: int = absi(dx) + absi(dy)
				if m == 3:
					_blend_px(cx + dx, cy + dy, halo)
		for dy in range(-2, 3):
			for dx in range(-2, 3):
				var m: int = absi(dx) + absi(dy)
				if m <= 2:
					_px(cx + dx, cy + dy, col if m >= 2 else core_col)
	_px(cx, cy, Color(1.0, 1.0, 1.0, 1.0))
	if is_hover and not is_active:
		_draw_reticle(cx, cy, 4, Color(0.95, 0.90, 0.65, 0.85))
	if is_active:
		_draw_reticle(cx, cy, 5, Color.html("#fff2b2"))

func _rebuild_chart() -> void:
	_dirty = false
	if _img == null:
		_img = Image.create(PW, PH, false, Image.FORMAT_RGBA8)
	if _base_img == null:
		var cx := 54
		_draw_scroll_frame()
		_circle_ring(cx, 46, 34, Color(0.11, 0.25, 0.29, 0.82), 2)
		_circle_ring(cx, 46, 27, Color(0.14, 0.32, 0.36, 0.86), 3)
		for ang_i in 8:
			var ang: float = TAU * float(ang_i) / 8.0
			_px(cx + int(round(cos(ang) * 37.0)), 46 + int(round(sin(ang) * 37.0)), Color.html("#3a6e75"))
		_draw_plinth(cx)
		_draw_body_silhouette(cx)
		_draw_meridians(cx)
		_base_img = _img.duplicate()
	else:
		_img.copy_from(_base_img)

	# Draw interactive acupoint jewels on top of channels
	for nd in JianghuACUPOINT_NODES:
		var k: String = nd[0]
		var pt: Vector2i = nd[2]
		var is_sel: bool = (k == selected_key)
		var is_hov: bool = (k == _hover_key)
		var is_sealed: bool = sealed_keys.has(k)
		var col: Color = Color.html("#f2c86b") if is_sel else (Color.html("#e65c5c") if is_sealed else Color.html("#35dbae"))
		if k == "rupture" and delayed_pending:
			col = Color.html("#ff5a36")
		var core: Color = Color.html("#fff2b2") if is_sel else Color(0.92, 1.0, 0.97)
		_draw_jewel(pt.x, pt.y, col, core, k == "rupture", is_sel, is_hov)

	if _tex == null:
		_tex = ImageTexture.create_from_image(_img)
	else:
		_tex.update(_img)

func _draw() -> void:
	var sz: Vector2 = size
	if sz.x < 40.0 or sz.y < 40.0:
		return
	draw_rect(Rect2(Vector2.ZERO, sz), Color.html("#04090c"), true)
	if _dirty or _tex == null:
		_rebuild_chart()
	var scale_f: float = minf(sz.x / float(PW), sz.y / float(PH))
	if scale_f >= 2.0:
		scale_f = floorf(scale_f)
	var dst_sz := Vector2(float(PW) * scale_f, float(PH) * scale_f)
	var dst_pos := Vector2(maxf(0.0, (sz.x - dst_sz.x) * 0.5), maxf(0.0, (sz.y - dst_sz.y) * 0.5))
	_last_dst = Rect2(dst_pos.floor(), dst_sz.floor())
	draw_texture_rect(_tex, _last_dst, false)

func _gui_input(event: InputEvent) -> void:
	if _last_dst.size.x <= 1.0 or _last_dst.size.y <= 1.0:
		return
	var pos := Vector2(-1, -1)
	var is_tap := false
	if event is InputEventMouseMotion:
		pos = event.position
	elif event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		pos = event.position
		is_tap = true
	elif event is InputEventScreenTouch and event.pressed:
		pos = event.position
		is_tap = true
	else:
		return
	var px: float = (pos.x - _last_dst.position.x) * float(PW) / _last_dst.size.x
	var py: float = (pos.y - _last_dst.position.y) * float(PH) / _last_dst.size.y
	var best_k := ""
	var best_d := 16.0
	for nd in JianghuACUPOINT_NODES:
		var pt: Vector2i = nd[2]
		var d: float = Vector2(px - float(pt.x), py - float(pt.y)).length()
		if d < best_d:
			best_d = d
			best_k = str(nd[0])
	if is_tap:
		if best_k != "" and best_k != selected_key:
			selected_key = best_k
			_dirty = true
			queue_redraw()
			point_selected.emit(best_k)
	elif best_k != _hover_key:
		_hover_key = best_k
		_dirty = true
		queue_redraw()
		point_hovered.emit(_hover_key)

