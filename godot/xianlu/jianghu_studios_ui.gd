class_name JianghuStudiosUI
extends CanvasLayer
## Phase 6 (v0.5.30): Split-Pane Visual Jianghu Studios (replaces all five 1–9 text modals):
##   1. Fabao & Cauldron (N)      , Benming Fabao pedestal, physical Spirit Avatar, 3-Slot 5-Element Cauldron & Notebook, Puppets, Gu Jar, Wine & Zither
##   2. Physician & Dianxue (P)   , Pixel-art acupoint body chart, targeted Silver-Needle & Three-Corpse Leashes, 5-Phase Chemistry, Bloodline & Spirit-Ice Crisis Wakeup
##   3. Nemesis Pyramid (F8)      , 5-tier Shadow-of-Mordor rival pyramid with 96x96 3-state portraits, Blood-Brothers, Pin on Atlas & Shadow Contract
##   4. Tianji Scrolls (L)        , 4-Roll leaderboard cards with 96x96 3-state portraits + side-by-side True vs. Masked Identity Desk (E4)
##   5. Clan & Lineage (t)        , 4-generation visual family/oath tree with live & sepia-memorial 96x96 portraits, Heir Succession & Heirloom Vault

signal action_performed(res: Dictionary)

const TAB_DEFS := [
	["natal", "Fabao & Cauldron (N)"],
	["physician", "Physician & Dianxue (P)"],
	["nemeses", "Nemesis Pyramid (F8)"],
	["tianji", "Tianji Scrolls (L)"],
	["clan", "Clan & Lineage (t)"],
]

const ACUPOINT_NODES := [
	["mute", "Tanzhong", Vector2i(54, 41), "Silences Qi Arts"],
	["disarm", "Quchi", Vector2i(31, 53), "Disarms Weapon"],
	["rupture", "Dantian", Vector2i(54, 60), "3-Turn Delayed Rupture"],
	["root", "Yongquan", Vector2i(44, 113), "Immobilizes Steps"],
]


class DianxueBodyChart:
	extends Control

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
		for nd in ACUPOINT_NODES:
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
		for nd in ACUPOINT_NODES:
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


var ui_theme: RefCounted = null
var sim: Object = null

var active_tab: String = "tianji"
var _cur_mat: String = "silk"
var is_touch_mode: bool = false
var _last_data: Dictionary = {}
var _tex_cache: Dictionary = {}
var _last_raw_key := ""

# Per-tab interactive selections
var _cauldron_slots: Array[int] = [0, 0, 0]
var _cauldron_fire: String = "steady"
var _selected_bind_sid: int = 0
var _selected_acupoint: String = "mute"
var _selected_med_target_sid: int = 0
var _selected_nemesis_id: int = 0
var _tianji_board: String = "heaven"
var _selected_clan_kind: String = "" # "member" | "ancestor" | "player"
var _selected_clan_id: int = 0
var _selected_gu_id: int = 0
var _selected_nurture_mat_sid: int = 0
var _selected_blood_essence_sid: int = 0

# Shell nodes
var dim_rect: ColorRect
var window_panel: PanelContainer
var left_card_panel: PanelContainer
var right_card_panel: PanelContainer
var close_hdr_btn: Button
var tab_btns: Dictionary = {}
var toast_lbl: Label
var left_scroll: ScrollContainer
var left_vbox: VBoxContainer
var right_scroll: ScrollContainer
var right_vbox: VBoxContainer
var top_alert_panel: PanelContainer
var top_alert_lbl: Label


func _init() -> void:
	layer = 27
	visible = false


func setup(theme_ref: RefCounted, sim_ref: Object) -> void:
	ui_theme = theme_ref
	sim = sim_ref
	_build_shell()


func apply_layout() -> void:
	if window_panel == null:
		return
	var vp := get_viewport().get_visible_rect().size
	if vp.x < 10.0:
		vp = Vector2(1280, 720)
	var mobile := is_touch_mode or vp.x < 920.0
	var pw := vp.x - 16.0 if mobile else minf(1140.0, vp.x - 40.0)
	var ph := vp.y - 16.0 if mobile else minf(660.0, vp.y - 40.0)
	window_panel.custom_minimum_size = Vector2(pw, ph)
	window_panel.size = Vector2(pw, ph)
	window_panel.position = Vector2((vp.x - pw) * 0.5, (vp.y - ph) * 0.5)


func open_tab(tab_name: String) -> void:
	var mapped := tab_name
	match tab_name:
		"fabao", "alchemy": mapped = "natal"
		"arts", "medicine": mapped = "physician"
		"nemesis", "rivals": mapped = "nemeses"
		"scrolls": mapped = "tianji"
		"family", "lineage": mapped = "clan"
	if mapped not in ["natal", "physician", "nemeses", "tianji", "clan"]:
		mapped = "tianji"
	active_tab = mapped
	_last_raw_key = ""
	var mat := "silk"
	if mapped in ["natal", "physician"]:
		mat = "jade"
	elif mapped == "nemeses":
		mat = "obsidian"
	_cur_mat = mat
	if window_panel != null and ui_theme != null:
		ui_theme.apply_panel_material(window_panel, _cur_mat, 12)
	if left_card_panel != null and ui_theme != null:
		ui_theme.apply_card_material(left_card_panel, _cur_mat, 8, 8)
	if right_card_panel != null and ui_theme != null:
		ui_theme.apply_card_material(right_card_panel, _cur_mat, 8, 8)
	if close_hdr_btn != null and ui_theme != null:
		ui_theme.style_button(close_hdr_btn, _cur_mat, false, 11)
	visible = true
	if toast_lbl != null:
		toast_lbl.visible = false
	apply_layout()
	refresh()


func toggle_tab(tab_name: String) -> void:
	var norm := tab_name
	match tab_name:
		"fabao", "alchemy": norm = "natal"
		"arts", "medicine": norm = "physician"
		"nemesis", "rivals": norm = "nemeses"
		"scrolls": norm = "tianji"
		"family", "lineage": norm = "clan"
	if visible and active_tab == norm:
		close_panel()
	else:
		open_tab(norm)


func close_panel() -> void:
	visible = false


func _build_shell() -> void:
	dim_rect = ColorRect.new()
	dim_rect.set_anchors_preset(Control.PRESET_FULL_RECT)
	dim_rect.color = Color(0.015, 0.02, 0.03, 0.72)
	dim_rect.mouse_filter = Control.MOUSE_FILTER_STOP
	add_child(dim_rect)

	window_panel = ui_theme.make_panel(12, true, "silk") if ui_theme != null else _card(Color(0.06, 0.08, 0.105, 0.99), Color.html("#d4af5c"), 10, 12)
	add_child(window_panel)

	var root := VBoxContainer.new()
	root.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	root.size_flags_vertical = Control.SIZE_EXPAND_FILL
	root.add_theme_constant_override("separation", 8)
	window_panel.add_child(root)

	# Top Title + 5 Tabs + Close
	var hdr := HBoxContainer.new()
	hdr.add_theme_constant_override("separation", 6)
	root.add_child(hdr)

	var title := _lbl("Jianghu Studios", 15, Color.html("#f2d891"), false)
	title.custom_minimum_size = Vector2(138, 0)
	hdr.add_child(title)

	var tflow := HBoxContainer.new()
	tflow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tflow.add_theme_constant_override("separation", 4)
	hdr.add_child(tflow)
	for td in TAB_DEFS:
		var tid: String = td[0]
		var tlbl: String = td[1]
		var b := _btn(tlbl, 11, false)
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		b.custom_minimum_size = Vector2(0, 30)
		b.pressed.connect(func() -> void: open_tab(tid))
		tflow.add_child(b)
		tab_btns[tid] = b

	close_hdr_btn = _btn("✕ Close", 11, false)
	close_hdr_btn.custom_minimum_size = Vector2(74, 30)
	close_hdr_btn.pressed.connect(close_panel)
	hdr.add_child(close_hdr_btn)

	top_alert_panel = _card(Color(0.28, 0.08, 0.08, 0.98), Color.html("#e06060"), 6, 6)
	top_alert_panel.visible = false
	root.add_child(top_alert_panel)
	top_alert_lbl = _lbl("", 11, Color.html("#ffd2d2"), true)
	top_alert_panel.add_child(top_alert_lbl)

	toast_lbl = _lbl("", 11, Color.html("#8ee8c8"), true)
	toast_lbl.visible = false
	root.add_child(toast_lbl)

	# Split-Pane Body
	var body := HBoxContainer.new()
	body.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	root.add_child(body)

	left_card_panel = _card(Color(0.075, 0.10, 0.13, 0.96), Color(0.32, 0.39, 0.45, 0.72), 8, 8)
	left_card_panel.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_card_panel.size_flags_vertical = Control.SIZE_EXPAND_FILL
	left_card_panel.size_flags_stretch_ratio = 1.08
	body.add_child(left_card_panel)

	left_scroll = ScrollContainer.new()
	left_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	left_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	left_card_panel.add_child(left_scroll)

	left_vbox = VBoxContainer.new()
	left_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_vbox.add_theme_constant_override("separation", 8)
	left_scroll.add_child(left_vbox)

	right_card_panel = _card(Color(0.07, 0.095, 0.12, 0.96), Color(0.48, 0.42, 0.25, 0.72), 8, 8)
	right_card_panel.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_card_panel.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_card_panel.size_flags_stretch_ratio = 1.0
	body.add_child(right_card_panel)

	right_scroll = ScrollContainer.new()
	right_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	right_card_panel.add_child(right_scroll)

	right_vbox = VBoxContainer.new()
	right_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_vbox.add_theme_constant_override("separation", 8)
	right_scroll.add_child(right_vbox)

	apply_layout()


func refresh() -> void:
	if not visible or sim == null:
		return
	for tid in tab_btns:
		_style_tab(tab_btns[tid], tid == active_tab)
	var sub_arg := ""
	if active_tab == "natal":
		sub_arg = "%d,%d,%d|%s" % [_cauldron_slots[0], _cauldron_slots[1], _cauldron_slots[2], _cauldron_fire]
	elif active_tab == "tianji":
		sub_arg = _tianji_board
	var raw: String = sim.jianghu_studio_json(active_tab, sub_arg)
	var rk := "%s|%s|%d|%d|%s|%d|%d|%s|%d|%d|%d|%s" % [
		active_tab, sub_arg, _selected_bind_sid, _selected_nurture_mat_sid,
		_selected_acupoint, _selected_med_target_sid, _selected_nemesis_id,
		_selected_clan_kind, _selected_clan_id, _selected_gu_id,
		_selected_blood_essence_sid, raw
	]
	if rk == _last_raw_key:
		return
	var parsed = JSON.parse_string(raw)
	if not (parsed is Dictionary) or not bool(parsed.get("ok", false)):
		return
	_last_raw_key = rk
	_last_data = parsed
	_clear(left_vbox)
	_clear(right_vbox)
	top_alert_panel.visible = false
	match active_tab:
		"natal": _render_natal(parsed)
		"physician": _render_physician(parsed)
		"nemeses": _render_nemeses(parsed)
		"tianji": _render_tianji(parsed)
		"clan": _render_clan(parsed)


func _do_action(act: String, arg1: int, arg2: String) -> void:
	if sim == null:
		return
	var raw: String = sim.jianghu_studio_action(active_tab, act, arg1, arg2)
	var parsed = JSON.parse_string(raw)
	if parsed is Dictionary:
		var ok := bool(parsed.get("ok", false))
		var msg := str(parsed.get("message", ""))
		if msg != "":
			toast_lbl.text = msg
			toast_lbl.visible = true
			toast_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8") if ok else Color.html("#f08080"))
		action_performed.emit(parsed)
	refresh()


# ==============================================================================
# TAB 1: Fabao, 3-Slot Emergent Cauldron & Puppets (N + E2)
# ==============================================================================
func _render_natal(d: Dictionary) -> void:
	var fb: Dictionary = d.get("fabao", {})
	var cd: Dictionary = d.get("cauldron", {})

	# Left: Benming Fabao Pedestal
	var fcard := _section(left_vbox, "Benming Fabao Pedestal (Lower Dantian)")
	var tier := int(fb.get("tier", 0))
	var stars := ""
	for i in 9:
		stars += "★" if i < tier else "☆"
	fcard.add_child(_lbl(str(fb.get("name", "Unforged Embryo")), 15, Color.html("#f2d891"), false))
	fcard.add_child(_lbl("Evolution: %s  (%d/9)" % [stars, tier], 13, Color.html("#f2c86b"), false))
	var nour := int(fb.get("nourishment", 0))
	var nbar := _bar(Color.html("#52c9b2"), 14)
	nbar.max_value = maxf(100.0, float(nour))
	nbar.value = float(nour)
	fcard.add_child(nbar)
	fcard.add_child(_lbl("Dantian Nourishment: %d · Spirit: %s (Loyalty %d%%)" % [
		nour, str(fb.get("spirit_name", "")), int(fb.get("spirit_loyalty", 0))
	], 11, Color.html("#b7cbd6"), true))
	var flags_row := HFlowContainer.new()
	flags_row.add_theme_constant_override("h_separation", 6)
	fcard.add_child(flags_row)
	if bool(fb.get("avatar_active", false)):
		flags_row.add_child(_pill("✦ Spirit Avatar Manifested", Color.html("#52c9b2")))
	if bool(fb.get("shattered", false)):
		flags_row.add_child(_pill("⚠ SHATTERED", Color.html("#e06c6c")))
	if bool(fb.get("rogue", false)):
		flags_row.add_child(_pill("⚠ ROGUE SPIRIT", Color.html("#e08850")))

	var fbtns := HFlowContainer.new()
	fbtns.add_theme_constant_override("h_separation", 6)
	fbtns.add_theme_constant_override("v_separation", 4)
	fcard.add_child(fbtns)
	var nurture_mats: Array = d.get("nurture_mats", [])
	if not nurture_mats.is_empty():
		var mat_found := false
		for nm_entry in nurture_mats:
			if int(nm_entry.get("sid", 0)) == _selected_nurture_mat_sid:
				mat_found = true
				break
		if not mat_found:
			_selected_nurture_mat_sid = int(nurture_mats[0].get("sid", 0))
		for nm_entry in nurture_mats:
			var msid := int(nm_entry.get("sid", 0))
			var mb := _btn("Mat: %s" % str(nm_entry.get("name", "")), 9, msid == _selected_nurture_mat_sid)
			mb.pressed.connect(func() -> void:
				_selected_nurture_mat_sid = msid
				refresh()
			)
			fbtns.add_child(mb)
	var nb := _btn("Nurture w/ Material", 11, true)
	nb.disabled = nurture_mats.is_empty()
	nb.pressed.connect(func() -> void: _do_action("nurture_fabao", _selected_nurture_mat_sid, ""))
	fbtns.add_child(nb)
	var avb := _btn("Recall Spirit Avatar" if bool(fb.get("avatar_active", false)) else "Manifest Spirit Avatar", 11, bool(fb.get("avatar_active", false)))
	avb.pressed.connect(func() -> void: _do_action("toggle_avatar", 0, ""))
	fbtns.add_child(avb)

	# Bind / Quench Carried Gear
	var bindable: Array = fb.get("bindable_items", [])
	var bcard := _section(left_vbox, "Bind, Quench & Repair Relics")
	if bindable.is_empty():
		bcard.add_child(_lbl("Carry or equip a weapon/relic to bind or quench.", 11, Color.html("#8da0ad"), true))
	else:
		var sel_cracked := false
		var bind_found := false
		for g in bindable:
			if int(g.get("sid", 0)) == _selected_bind_sid:
				bind_found = true
				sel_cracked = bool(g.get("cracked", false))
				break
		if not bind_found:
			_selected_bind_sid = int(bindable[0].get("sid", 0))
			sel_cracked = bool(bindable[0].get("cracked", false))
		var gflow := HFlowContainer.new()
		gflow.add_theme_constant_override("h_separation", 5)
		gflow.add_theme_constant_override("v_separation", 4)
		bcard.add_child(gflow)
		for g in bindable:
			var gsid := int(g.get("sid", 0))
			var gb := _btn(str(g.get("name", "")), 10, gsid == _selected_bind_sid)
			gb.pressed.connect(func() -> void:
				_selected_bind_sid = gsid
				refresh()
			)
			gflow.add_child(gb)
		var qrow := HFlowContainer.new()
		qrow.add_theme_constant_override("h_separation", 5)
		qrow.add_theme_constant_override("v_separation", 4)
		bcard.add_child(qrow)
		var bnd := _btn("Bind as Natal Fabao", 10, true)
		bnd.pressed.connect(func() -> void: _do_action("bind_item", _selected_bind_sid, ""))
		qrow.add_child(bnd)
		for qm in [["spring", "Quench: Spring"], ["blood", "Quench: Yao Blood"], ["lightning", "Quench: Lightning"]]:
			var qcode: String = qm[0]
			var qb := _btn(qm[1], 10, false)
			qb.pressed.connect(func() -> void: _do_action("quench_item", _selected_bind_sid, qcode))
			qrow.add_child(qb)
		if sel_cracked:
			var rep_b := _btn("Repair Cracked Relic (Ore)", 10, true)
			rep_b.pressed.connect(func() -> void: _do_action("repair_relic", _selected_bind_sid, ""))
			qrow.add_child(rep_b)
		bcard.add_child(_lbl("High-tier quench failures (+4 to +9) crack and drop +1 instead of deleting the relic. Repair with ore.", 9, Color.html("#98b0be"), true))

	# Gu Jar & Aperture Card (Reverend Insanity inspired)
	var has_gu_jar: bool = bool(d.get("has_gu_jar", false))
	var ap_used: int = int(d.get("aperture_used", 0))
	var ap_cap: int = int(d.get("aperture_cap", 2))
	var gu_card := _section(left_vbox, "Gu Jar & Aperture (%d / %d Hosted)" % [ap_used, ap_cap])
	var gu_hdr := HFlowContainer.new()
	gu_hdr.add_theme_constant_override("h_separation", 6)
	gu_hdr.add_theme_constant_override("v_separation", 4)
	gu_card.add_child(gu_hdr)
	gu_hdr.add_child(_pill("Gu Jar: %s" % ("Owned" if has_gu_jar else "Missing"), Color.html("#52c9b2") if has_gu_jar else Color.html("#e06c6c")))
	gu_hdr.add_child(_pill("Gu King: Rank %d/5" % int(d.get("gu_rank", 0)), Color.html("#9c7de0")))
	if not has_gu_jar:
		gu_card.add_child(_lbl("Craft or buy a Hundred Venom Gu Jar (Ghost Market at night or Crafting Studio) to refine new Gu.", 10, Color.html("#e0a090"), true))

	var ref_r1 := _cauldron_slots[0]
	var ref_r2 := _cauldron_slots[1]
	var refine_b := _btn("Refine Gu (Cauldron Slots 1+2)", 10, has_gu_jar)
	refine_b.disabled = not has_gu_jar or ref_r1 == 0 or ref_r2 == 0
	refine_b.pressed.connect(func() -> void: _do_action("gu_refine", 0, "%d,%d" % [ref_r1, ref_r2]))
	gu_hdr.add_child(refine_b)

	var gu_roster: Array = d.get("gu_roster", [])
	if gu_roster.is_empty():
		gu_card.add_child(_lbl("No Gu worms raised yet. Load 2 reagents in Slots 1 and 2 on the right and click Refine Gu.", 10, Color.html("#8da0ad"), true))
	else:
		var sel_gu: Dictionary = {}
		for gw in gu_roster:
			if int(gw.get("id", 0)) == _selected_gu_id:
				sel_gu = gw
				break
		if sel_gu.is_empty():
			sel_gu = gu_roster[0]
			_selected_gu_id = int(sel_gu.get("id", 0))
		for gw in gu_roster:
			var gid := int(gw.get("id", 0))
			var is_sel := (gid == _selected_gu_id)
			var g_col := Color.html("#e06c6c") if bool(gw.get("dormant", false)) else (Color.html("#f2c86b") if bool(gw.get("is_vital", false)) else Color.html("#9c7de0"))
			var gbox := _card(Color(0.11, 0.14, 0.18, 1.0) if is_sel else Color(0.055, 0.08, 0.10, 1.0), Color.html("#fff0aa") if is_sel else g_col, 5, 5)
			gu_card.add_child(gbox)
			var gv := VBoxContainer.new()
			gv.add_theme_constant_override("separation", 3)
			gbox.add_child(gv)
			var flags: PackedStringArray = []
			if bool(gw.get("is_vital", false)):
				flags.append("★ Vital")
			if bool(gw.get("in_aperture", false)):
				flags.append("Hosted")
			else:
				flags.append("Stored")
			if bool(gw.get("dormant", false)):
				flags.append("Dormant")
			if bool(gw.get("injured", false)):
				flags.append("Injured")
			gv.add_child(_lbl("Rank %d %s [%s]" % [int(gw.get("rank", 1)), str(gw.get("species", "")), " · ".join(flags)], 11, g_col.lightened(0.25), true))
			gv.add_child(_lbl("Auto-Eats: %s · %dd left · %s" % [str(gw.get("diet", "")), int(gw.get("hunger_days", 0)), str(gw.get("role", ""))], 9, Color.html("#a4b8c4"), true))
			var gbtns := HFlowContainer.new()
			gbtns.add_theme_constant_override("h_separation", 4)
			gbtns.add_theme_constant_override("v_separation", 3)
			gv.add_child(gbtns)
			var sel_b := _btn("Select", 9, is_sel)
			sel_b.pressed.connect(func() -> void:
				_selected_gu_id = gid
				refresh()
			)
			gbtns.add_child(sel_b)
			var feed_b := _btn("Feed", 9, false)
			feed_b.pressed.connect(func() -> void: _do_action("feed_gu", gid, ""))
			gbtns.add_child(feed_b)
			var host_b := _btn("Store" if bool(gw.get("in_aperture", false)) else "Host", 9, false)
			host_b.pressed.connect(func() -> void: _do_action("gu_host", gid, ""))
			gbtns.add_child(host_b)
			var vital_b := _btn("Bind Vital", 9, false)
			vital_b.disabled = bool(gw.get("is_vital", false))
			vital_b.pressed.connect(func() -> void: _do_action("gu_vital", gid, ""))
			gbtns.add_child(vital_b)
			if bool(gw.get("is_active_moon", false)):
				var cast_b := _btn("Cast Moonlight Slash", 9, true)
				cast_b.pressed.connect(func() -> void: _do_action("gu_cast", gid, ""))
				gbtns.add_child(cast_b)
			if not is_sel and int(sel_gu.get("rank", 0)) == int(gw.get("rank", -1)) and str(sel_gu.get("species", "")) == str(gw.get("species", "")):
				var sel_id_cap := int(sel_gu.get("id", 0))
				var fuse_b := _btn("Fuse w/ Selected", 9, true)
				fuse_b.pressed.connect(func() -> void: _do_action("gu_fuse", _selected_nurture_mat_sid, "%d,%d" % [sel_id_cap, gid]))
				gbtns.add_child(fuse_b)

	# Puppets, Buried Wine Cellar & Zither
	var pcard := _section(left_vbox, "Puppets, Buried Wine Cellar & Zither")
	var info_flow := HFlowContainer.new()
	info_flow.add_theme_constant_override("h_separation", 6)
	info_flow.add_theme_constant_override("v_separation", 4)
	pcard.add_child(info_flow)
	info_flow.add_child(_pill("Wine: %d" % int(d.get("wine_count", 0)), Color.html("#d4af5c")))
	info_flow.add_child(_pill("3-Corpse Pill: %d" % int(d.get("pill_3c_count", 0)), Color.html("#e06c6c")))
	info_flow.add_child(_pill("Talisman: %d" % int(d.get("talisman_count", 0)), Color.html("#b7cbd6")))
	info_flow.add_child(_pill("Guqin: %s" % ("Owned" if bool(d.get("has_guqin", false)) else "None"), Color.html("#6cc7d9")))
	info_flow.add_child(_pill("Zither Aura: %d" % int(d.get("zither_aura", 0)), Color.html("#6cc7d9")))
	var abtns := HFlowContainer.new()
	abtns.add_theme_constant_override("h_separation", 5)
	abtns.add_theme_constant_override("v_separation", 4)
	pcard.add_child(abtns)
	for pair in [
		["cook_wine", "Bury Wine Jar"],
		["banquet_ally", "Alliance Banquet"],
		["banquet_poison", "Poisoned Banquet"],
		["zither_calm", "Clear-Mind Zither"],
		["zither_martial", "Seven-Kill Sonic"],
	]:
		var pa: String = pair[0]
		var ab := _btn(pair[1], 10, false)
		ab.pressed.connect(func() -> void: _do_action(pa, 0, ""))
		abtns.add_child(ab)
	var corpses: Array = d.get("nearby_corpses", [])
	if corpses.is_empty():
		var np_b := _btn("Refine Puppet (Need Adjacent Corpse + Talisman)", 10, false)
		np_b.disabled = true
		abtns.add_child(np_b)
	else:
		for cp in corpses:
			var csid := int(cp.get("sid", 0))
			var cpb := _btn("Refine Corpse: %s" % str(cp.get("name", "Body")), 10, true)
			cpb.pressed.connect(func() -> void: _do_action("refine_puppet", csid, ""))
			abtns.add_child(cpb)
	var cellar_jars: Array = d.get("cellar_jars", [])
	if not cellar_jars.is_empty():
		pcard.add_child(_lbl("Buried Wine Cellar (%d jars):" % cellar_jars.size(), 10, Color.html("#d4af5c"), false))
		var cflow := HFlowContainer.new()
		cflow.add_theme_constant_override("h_separation", 5)
		cflow.add_theme_constant_override("v_separation", 4)
		pcard.add_child(cflow)
		for j in cellar_jars:
			var jidx := int(j.get("idx", 0))
			var jb := _btn("Unearth %s (%dd)" % [str(j.get("reagent", "Wine")), int(j.get("aged_days", 0))], 9, false)
			jb.pressed.connect(func() -> void: _do_action("unearth_wine", jidx, ""))
			cflow.add_child(jb)
	for p in d.get("puppets", []):
		pcard.add_child(_lbl("• Puppet [%s]: %s (%s)" % [str(p.get("name", "")), str(p.get("technique", "")), str(p.get("memory", ""))], 10, Color.html("#cfd9df"), true))

	# Right: 3-Slot Five-Element Cauldron Synthesis (E2)
	var near_cauldron: bool = bool(cd.get("near_cauldron", false))
	var ccard := _section(right_vbox, "3-Slot Five-Element Cauldron (%s)" % ("Cauldron Nearby +8" if near_cauldron else "Field Brazier -10"))
	var reagents: Array = cd.get("reagents", [])
	var elems: Array = cd.get("harmony_elements", ["Empty", "Empty", "Empty"])
	var srow := HBoxContainer.new()
	srow.add_theme_constant_override("separation", 6)
	ccard.add_child(srow)
	for si in 3:
		var chosen_name := "(Empty Slot)"
		for r in reagents:
			if int(r.get("sid", 0)) == _cauldron_slots[si]:
				chosen_name = str(r.get("name", ""))
		var scol := _elem_color(str(elems[si]))
		var slot_box := _card(Color(0.05, 0.07, 0.095, 1.0), scol, 6, 6)
		slot_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		srow.add_child(slot_box)
		var sv := VBoxContainer.new()
		slot_box.add_child(sv)
		sv.add_child(_lbl("Slot %d · %s" % [si + 1, str(elems[si])], 10, scol.lightened(0.2), false))
		var slbl := _lbl(chosen_name, 11, Color.html("#f4eedf"), false)
		slbl.clip_text = true
		sv.add_child(slbl)
		var cap_si := si
		var clb := _btn("Clear", 9, false)
		clb.pressed.connect(func() -> void:
			_cauldron_slots[cap_si] = 0
			refresh()
		)
		sv.add_child(clb)

	var hscore := int(cd.get("harmony_score", 0))
	var hcol := Color.html("#52c9b2") if hscore >= 75 else (Color.html("#d4af5c") if hscore >= 45 else Color.html("#e06060"))
	ccard.add_child(_lbl("Harmony: %d · %s" % [hscore, str(cd.get("harmony_verdict", ""))], 11, hcol, true))
	var hbar := _bar(hcol, 12)
	hbar.max_value = 120.0
	hbar.value = clampf(float(hscore), 0.0, 120.0)
	ccard.add_child(hbar)

	var frow := HFlowContainer.new()
	frow.add_theme_constant_override("h_separation", 5)
	ccard.add_child(frow)
	for fr in [["gentle", "Gentle"], ["steady", "Steady"], ["fierce", "Fierce Yang"], ["overdrive", "Overdrive!"]]:
		var fk: String = fr[0]
		var fb_btn := _btn(fr[1], 10, _cauldron_fire == fk)
		fb_btn.pressed.connect(func() -> void:
			_cauldron_fire = fk
			refresh()
		)
		frow.add_child(fb_btn)

	var brew_btn := _btn("Ignite 3-Slot Cauldron Synthesis", 12, true)
	brew_btn.custom_minimum_size = Vector2(0, 32)
	brew_btn.pressed.connect(func() -> void:
		var arg := "%d,%d,%d|%s" % [_cauldron_slots[0], _cauldron_slots[1], _cauldron_slots[2], _cauldron_fire]
		_do_action("brew_three_slot", 0, arg)
	)
	ccard.add_child(brew_btn)
	var lb := str(cd.get("last_brew", ""))
	if lb != "":
		ccard.add_child(_lbl("Last Result: %s (Blasts: %d)" % [lb, int(cd.get("explosions", 0))], 10, Color.html("#b0c0ca"), true))

	ccard.add_child(_lbl("Tap carried reagents to load into next free slot (real items consumed):", 10, Color.html("#96a8b5"), false))
	var rflow := HFlowContainer.new()
	rflow.add_theme_constant_override("h_separation", 5)
	rflow.add_theme_constant_override("v_separation", 4)
	ccard.add_child(rflow)
	var grouped_reagents: Dictionary = {}
	var group_order: Array[String] = []
	for r in reagents:
		var gkey := "%s|%s" % [str(r.get("kind", "")), str(r.get("name", ""))]
		if not grouped_reagents.has(gkey):
			grouped_reagents[gkey] = {
				"name": str(r.get("name", "")),
				"element": str(r.get("element", "Wood")),
				"sids": [],
			}
			group_order.append(gkey)
		(grouped_reagents[gkey]["sids"] as Array).append(int(r.get("sid", 0)))
	for gkey in group_order:
		var grp: Dictionary = grouped_reagents[gkey]
		var sids: Array = grp["sids"]
		var rel := str(grp["element"])
		var used_cnt := 0
		for sv_id in sids:
			if _cauldron_slots.has(int(sv_id)):
				used_cnt += 1
		var lbl_txt := "[%s] %s" % [rel, str(grp["name"])]
		if sids.size() > 1:
			lbl_txt += " x%d" % sids.size()
		var rb := _btn(lbl_txt, 10, used_cnt > 0)
		rb.add_theme_color_override("font_color", _elem_color(rel).lightened(0.25))
		rb.pressed.connect(func() -> void:
			var free_sid := 0
			for sv_id in sids:
				var sid_i := int(sv_id)
				if not _cauldron_slots.has(sid_i):
					free_sid = sid_i
					break
			if free_sid == 0:
				return
			for j in 3:
				if _cauldron_slots[j] == 0:
					_cauldron_slots[j] = free_sid
					break
			refresh()
		)
		rflow.add_child(rb)

	# Alchemy Recipe Notebook
	var ncard := _section(right_vbox, "Alchemy Recipe Notebook (1-Click Re-Brew)")
	var nb_list: Array = cd.get("notebook", [])
	if nb_list.is_empty():
		ncard.add_child(_lbl("Synthesize harmonious formulas above to record them permanently.", 11, Color.html("#8da0ad"), true))
	else:
		for f in nb_list:
			var fidx := int(f.get("index", 0))
			var nrow := HBoxContainer.new()
			nrow.add_theme_constant_override("separation", 6)
			ncard.add_child(nrow)
			var info_l := _lbl("%s · %s (H%d ×%d)" % [
				str(f.get("result_name", "")), ", ".join(f.get("slots", [])), int(f.get("harmony", 0)), int(f.get("times_brewed", 1))
			], 10, Color.html("#e4decb"), true)
			info_l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			nrow.add_child(info_l)
			var reb := _btn("Re-Brew", 10, true)
			reb.pressed.connect(func() -> void: _do_action("rebrew_notebook", fidx, ""))
			nrow.add_child(reb)


# ==============================================================================
# TAB 2: Physician, Dianxue & Bloodline (P + E6)
# ==============================================================================
func _render_physician(d: Dictionary) -> void:
	var crisis := str(d.get("crisis_wakeup_alert", ""))
	if crisis != "":
		top_alert_lbl.text = "⚠ %s" % crisis
		top_alert_panel.visible = true

	var ac_card := _section(left_vbox, "Dianxue Acupoint Chart & Needles")
	var top_h := HBoxContainer.new()
	top_h.add_theme_constant_override("separation", 10)
	ac_card.add_child(top_h)

	var chart_col := VBoxContainer.new()
	chart_col.add_theme_constant_override("separation", 5)
	top_h.add_child(chart_col)

	var chart := DianxueBodyChart.new()
	var sealed_arr: Array[String] = []
	for s in d.get("sealed_acupoints", []):
		var low := str(s).to_lower()
		if low.contains("mute"): sealed_arr.append("mute")
		elif low.contains("root"): sealed_arr.append("root")
		elif low.contains("disarm"): sealed_arr.append("disarm")
		elif low.contains("rupture"): sealed_arr.append("rupture")
	chart.configure(_selected_acupoint, sealed_arr, bool(d.get("delayed_pending", false)))
	chart.point_selected.connect(func(k: String) -> void:
		_selected_acupoint = k
		refresh()
	)
	chart_col.add_child(chart)

	var caption_lbl := _lbl("", 10, Color.html("#f2d891"), true)
	caption_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	caption_lbl.custom_minimum_size = Vector2(216, 0)
	chart_col.add_child(caption_lbl)

	var update_caption := func(key_name: String) -> void:
		var use_k: String = key_name if key_name != "" else _selected_acupoint
		for nd in ACUPOINT_NODES:
			if str(nd[0]) == use_k:
				var is_sealed_cap: bool = sealed_arr.has(use_k)
				var is_sel_cap: bool = (use_k == _selected_acupoint)
				var sym: String = "✦" if is_sel_cap else ("✖" if is_sealed_cap else "●")
				caption_lbl.text = "%s %s · %s" % [sym, str(nd[1]), str(nd[3])]
				caption_lbl.add_theme_color_override("font_color", Color.html("#f2d891") if is_sel_cap else (Color.html("#f08080") if is_sealed_cap else Color.html("#7edfd4")))
				return
	update_caption.call("")
	chart.point_hovered.connect(func(hk: String) -> void:
		update_caption.call(hk)
	)

	var pt_grid := GridContainer.new()
	pt_grid.columns = 2
	pt_grid.add_theme_constant_override("h_separation", 4)
	pt_grid.add_theme_constant_override("v_separation", 4)
	chart_col.add_child(pt_grid)
	for nd in ACUPOINT_NODES:
		var pk: String = str(nd[0])
		var pname: String = str(nd[1])
		var is_sel_p: bool = (pk == _selected_acupoint)
		var is_sealed_p: bool = sealed_arr.has(pk)
		var p_sym: String = "✦" if is_sel_p else ("✖" if is_sealed_p else "●")
		var pb := _btn("%s %s" % [p_sym, pname], 10, is_sel_p)
		pb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		pb.pressed.connect(func() -> void:
			_selected_acupoint = pk
			refresh()
		)
		pt_grid.add_child(pb)

	var ctrl_v := VBoxContainer.new()
	ctrl_v.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	ctrl_v.add_theme_constant_override("separation", 5)
	top_h.add_child(ctrl_v)

	var ap_desc := ""
	for nd in ACUPOINT_NODES:
		if nd[0] == _selected_acupoint:
			ap_desc = "%s, %s" % [nd[1], nd[3]]
	ctrl_v.add_child(_lbl("Selected Point: %s" % ap_desc, 11, Color.html("#f2d891"), true))
	ctrl_v.add_child(_lbl("Cures: %d · Flaws: %d · Detonations: %d" % [
		int(d.get("diagnoses_cured", 0)), int(d.get("flaws_planted", 0)), int(d.get("delayed_detonations", 0))
	], 10, Color.html("#98b0be"), true))

	var stock_row := HFlowContainer.new()
	stock_row.add_theme_constant_override("h_separation", 5)
	stock_row.add_theme_constant_override("v_separation", 3)
	ctrl_v.add_child(stock_row)
	stock_row.add_child(_pill("Needle Rolls: %d" % int(d.get("needle_rolls", 0)), Color.html("#52c9b2")))
	stock_row.add_child(_pill("Flying Needles: %d" % int(d.get("flying_needles", 0)), Color.html("#6cc7d9")))
	stock_row.add_child(_pill("3-Corpse Pills: %d" % int(d.get("brain_pills", 0)), Color.html("#e06c6c")))
	stock_row.add_child(_pill("Bloodline Essences: %d" % int(d.get("bloodline_essences", 0)), Color.html("#d45b78")))

	ctrl_v.add_child(_lbl("Target (Self or nearby NPC):", 10, Color.html("#c8d0d6"), false))
	var tflow := HFlowContainer.new()
	tflow.add_theme_constant_override("h_separation", 4)
	tflow.add_theme_constant_override("v_separation", 4)
	ctrl_v.add_child(tflow)
	var self_b := _btn("Self / Nearest", 10, _selected_med_target_sid == 0)
	self_b.pressed.connect(func() -> void:
		_selected_med_target_sid = 0
		refresh()
	)
	tflow.add_child(self_b)
	var sel_target_info := ""
	for nt in d.get("nearby_targets", []):
		var nsid := int(nt.get("sid", 0))
		var nm := str(nt.get("name", ""))
		var hp_cur := int(nt.get("hp", 0))
		var hp_max := int(nt.get("max_hp", 0))
		var db_str := str(nt.get("debuff", ""))
		var btn_label := "%s (%dt %d/%d)" % [nm, int(nt.get("dist", 0)), hp_cur, hp_max]
		if db_str != "":
			btn_label += " [%s]" % db_str
		var tb := _btn(btn_label, 10, _selected_med_target_sid == nsid)
		tb.tooltip_text = str(nt.get("title_tag", ""))
		tb.pressed.connect(func() -> void:
			_selected_med_target_sid = nsid
			refresh()
		)
		tflow.add_child(tb)
		if _selected_med_target_sid == nsid:
			sel_target_info = "Target: %s · HP %d/%d%s" % [nm, hp_cur, hp_max, (" · Status: " + db_str) if db_str != "" else ""]
	if sel_target_info != "":
		ctrl_v.add_child(_lbl(sel_target_info, 10, Color.html("#7edfd4"), true))

	var strike_b := _btn("Strike Acupoint (%s)" % _selected_acupoint.capitalize(), 11, true)
	strike_b.pressed.connect(func() -> void: _do_action("acupoint", _selected_med_target_sid, _selected_acupoint))
	ctrl_v.add_child(strike_b)
	var cure_b := _btn("Silver-Needle Cure / Extract Gu", 11, false)
	cure_b.pressed.connect(func() -> void: _do_action("silver_needle", _selected_med_target_sid, ""))
	ctrl_v.add_child(cure_b)
	var flaw_b := _btn("Gold-Needle Covert Meridian Flaw", 10, false)
	flaw_b.pressed.connect(func() -> void: _do_action("gold_flaw", _selected_med_target_sid, ""))
	ctrl_v.add_child(flaw_b)
	var leash_b := _btn("Implant 30-Day Three-Corpse Leash", 10, false)
	leash_b.pressed.connect(func() -> void: _do_action("implant_leash", _selected_med_target_sid, ""))
	ctrl_v.add_child(leash_b)

	# Active Three-Corpse Leashes
	var lcard := _section(left_vbox, "Three-Corpse Brain Pill Leashes")
	var leashes: Array = d.get("leashes", [])
	if leashes.is_empty():
		lcard.add_child(_lbl("No active 30-day antidote leashes.", 11, Color.html("#8da0ad"), false))
	else:
		for l in leashes:
			var lidx := int(l.get("index", 0))
			var lrow := HBoxContainer.new()
			lrow.add_theme_constant_override("separation", 6)
			lcard.add_child(lrow)
			var dl := int(l.get("days_remaining", 0))
			var ll := _lbl("%s, %d days remaining" % [str(l.get("name", "")), dl], 11, Color.html("#e0a870") if dl <= 7 else Color.html("#e4decb"), true)
			ll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			lrow.add_child(ll)
			var ren := _btn("Antidote +30d", 10, true)
			ren.pressed.connect(func() -> void: _do_action("renew_leash", lidx, ""))
			lrow.add_child(ren)

	# Right: Five-Phase Chemistry, AoE Combos, Bloodline & Spirit-Ice
	var chem_card := _section(right_vbox, "Five-Phase Terrain Chemistry")
	for ch in d.get("chemistry_cards", []):
		var cidx := int(ch.get("idx", 0))
		var cr := HBoxContainer.new()
		cr.add_theme_constant_override("separation", 6)
		chem_card.add_child(cr)
		var cl := _lbl("%s, %s" % [str(ch.get("name", "")), str(ch.get("desc", ""))], 10, Color.html("#d4e0e6"), true)
		cl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		cr.add_child(cl)
		var cb := _btn("Trigger", 10, false)
		cb.pressed.connect(func() -> void: _do_action("chemistry", cidx, ""))
		cr.add_child(cb)

	var aoe_card := _section(right_vbox, "AoE Combo Strikes (Chain %d/3)" % int(d.get("combo_chain", 0)))
	var aflow := HFlowContainer.new()
	aflow.add_theme_constant_override("h_separation", 6)
	aoe_card.add_child(aflow)
	for sh in [["line", "Piercing Line"], ["cone", "Sweeping Cone"], ["ring", "360° Sword Ring"]]:
		var sk: String = sh[0]
		var sb := _btn(sh[1], 11, false)
		sb.pressed.connect(func() -> void: _do_action("combo", 0, sk))
		aflow.add_child(sb)

	var bl_card := _section(right_vbox, "Bloodline Purity & Atavism")
	var pur := int(d.get("bloodline_purity", 25))
	bl_card.add_child(_lbl("Purity: %d%% %s %s" % [
		pur,
		"· [Atavism Awakened]" if bool(d.get("atavism_awakened", false)) else "",
		"· [Dual-Physique]" if bool(d.get("dual_physique", false)) else "",
	], 11, Color.html("#f2c86b"), false))
	var bbar := _bar(Color.html("#d45b78"), 14)
	bbar.max_value = 100.0
	bbar.value = float(pur)
	bl_card.add_child(bbar)
	var bbtns := HFlowContainer.new()
	bbtns.add_theme_constant_override("h_separation", 6)
	bl_card.add_child(bbtns)
	var bt := _btn("Temper Bloodline (+25%)", 10, false)
	bt.pressed.connect(func() -> void: _do_action("bloodline_temper", 0, ""))
	bbtns.add_child(bt)
	var ba := _btn("Cast Ancestral Secret Art", 10, true)
	ba.pressed.connect(func() -> void: _do_action("bloodline_art", 0, ""))
	bbtns.add_child(ba)

	var ice_card := _section(right_vbox, "Spirit-Ice Self-Entombment (E6 Crisis Wakeup)")
	ice_card.add_child(_lbl("Total Years Frozen: %d yr (halts Five Decays)" % int(d.get("entombed_years_total", 0)), 11, Color.html("#8cdaf0"), false))
	var rep := str(d.get("last_hibernation_report", ""))
	if rep != "":
		ice_card.add_child(_lbl(rep, 10, Color.html("#cfd9df"), true))
	var iflow := HFlowContainer.new()
	iflow.add_theme_constant_override("h_separation", 6)
	ice_card.add_child(iflow)
	for yrs in [10, 30, 60]:
		var yv: int = yrs
		var ib := _btn("Hibernate %d yr" % yv, 10, false)
		ib.pressed.connect(func() -> void: _do_action("spirit_ice", yv, ""))
		iflow.add_child(ib)


# ==============================================================================
# TAB 3: Nemesis Pyramid (F8)
# ==============================================================================
func _render_nemeses(d: Dictionary) -> void:
	var tiers: Array = d.get("tiers", [])
	var found_sel: Dictionary = {}
	var first_card: Dictionary = {}

	var pcard := _section(left_vbox, "Jianghu Nemesis Hierarchy (Copper: %dc)" % int(d.get("player_copper", 0)))
	for t in tiers:
		var rk := int(t.get("rank", 0))
		var rlbl := str(t.get("label", ""))
		var cards: Array = t.get("cards", [])
		pcard.add_child(_lbl("Tier %d, %s" % [rk + 1, rlbl], 11, Color.html("#f2d891"), false))
		var row := HFlowContainer.new()
		row.add_theme_constant_override("h_separation", 6)
		row.add_theme_constant_override("v_separation", 6)
		pcard.add_child(row)
		if cards.is_empty():
			row.add_child(_lbl("(Vacant)", 10, Color.html("#697d8a"), false))
			continue
		for c in cards:
			if first_card.is_empty():
				first_card = c
			var cid := int(c.get("id", 0))
			if cid == _selected_nemesis_id:
				found_sel = c
			var id_st := str(c.get("identity_state", "known"))
			var border := Color.html("#e06c6c") if id_st == "masked" else (Color.html("#6e8496") if id_st == "silhouette" else Color.html("#d4af5c"))
			var is_sel := (cid == _selected_nemesis_id)
			var card_p := _card(Color(0.11, 0.14, 0.18, 1.0) if is_sel else Color(0.055, 0.08, 0.10, 1.0), border if not is_sel else Color.html("#fff0aa"), 6, 5)
			card_p.custom_minimum_size = Vector2(180, 0)
			row.add_child(card_p)
			var hb := HBoxContainer.new()
			hb.add_theme_constant_override("separation", 6)
			card_p.add_child(hb)
			var tex := _portrait_rect("nemesis", cid, Vector2(52, 52), border)
			hb.add_child(tex)
			var vb := VBoxContainer.new()
			vb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			hb.add_child(vb)
			var nm_l := _lbl(str(c.get("name", "???")), 11, Color.html("#f4eedf"), false)
			nm_l.clip_text = true
			vb.add_child(nm_l)
			var bb_id := int(c.get("blood_brother_id", 0))
			var sub_txt := "Grudge %d · Lv.%d%s" % [int(c.get("grudge", 0)), int(c.get("level", 1)), " · [Sworn]" if bb_id > 0 else ""]
			vb.add_child(_lbl(sub_txt, 9, Color.html("#d98b6c") if int(c.get("grudge", 0)) >= 50 else Color.html("#98b0be"), false))
			var sel_b := _btn("Inspect", 9, is_sel)
			sel_b.pressed.connect(func() -> void:
				_selected_nemesis_id = cid
				refresh()
			)
			vb.add_child(sel_b)

	if found_sel.is_empty():
		found_sel = first_card
		if not found_sel.is_empty():
			_selected_nemesis_id = int(found_sel.get("id", 0))

	# Right: Rival Dossier
	var dcard := _section(right_vbox, "Rival Dossier")
	if found_sel.is_empty():
		dcard.add_child(_lbl("No rivals recorded on the Nemesis Board yet.", 11, Color.html("#8da0ad"), true))
		return
	var rid := int(found_sel.get("id", 0))
	var id_state := str(found_sel.get("identity_state", "known"))
	var bcol := Color.html("#e06c6c") if id_state == "masked" else (Color.html("#6e8496") if id_state == "silhouette" else Color.html("#d4af5c"))
	var top := HBoxContainer.new()
	top.add_theme_constant_override("separation", 10)
	dcard.add_child(top)
	top.add_child(_portrait_rect("nemesis", rid, Vector2(116, 116), bcol))
	var info_v := VBoxContainer.new()
	info_v.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	info_v.add_theme_constant_override("separation", 4)
	top.add_child(info_v)
	info_v.add_child(_lbl("%s" % str(found_sel.get("name", "???")), 16, Color.html("#f4eedf"), false))
	info_v.add_child(_lbl("« %s » · %s (Lv.%d)" % [str(found_sel.get("epithet", "")), str(found_sel.get("rank_label", "")), int(found_sel.get("level", 1))], 11, Color.html("#f2c86b"), true))
	info_v.add_child(_pill(id_state.capitalize() + " · " + str(found_sel.get("status", "")), bcol))
	info_v.add_child(_lbl("Faction: %s · Wins: %d · Fled: %d" % [str(found_sel.get("faction", "")), int(found_sel.get("wins", 0)), int(found_sel.get("escapes", 0))], 10, Color.html("#9bb0bc"), true))
	var grudge := int(found_sel.get("grudge", 0))
	dcard.add_child(_lbl("Grudge Meter: %d / 100" % grudge, 11, Color.html("#e08870"), false))
	var gbar := _bar(Color.html("#d95353"), 14)
	gbar.max_value = 100.0
	gbar.value = float(grudge)
	dcard.add_child(gbar)

	var bb_name := str(found_sel.get("blood_brother_name", ""))
	if bb_name != "":
		var bbid := int(found_sel.get("blood_brother_id", 0))
		var bbb := _btn("✦ Blood-Brother: %s (Jump)" % bb_name, 10, false)
		bbb.pressed.connect(func() -> void:
			_selected_nemesis_id = bbid
			refresh()
		)
		dcard.add_child(bbb)
	var tr := str(found_sel.get("stolen_trophy", ""))
	if tr != "":
		dcard.add_child(_lbl("Stolen Trophy: %s" % tr, 10, Color.html("#f2c86b"), true))
	for sc in found_sel.get("scars", []):
		dcard.add_child(_lbl("Scar: %s" % str(sc), 10, Color.html("#e0a090"), true))
	var ad := str(found_sel.get("adapted_element", ""))
	if ad != "":
		dcard.add_child(_lbl("Adapted Element: %s (-50%% dmg)" % ad, 10, Color.html("#7edfd4"), false))
	for tk in found_sel.get("traits_known", []):
		dcard.add_child(_lbl("• %s" % str(tk), 10, Color.html("#d4e0e6"), true))
	var hid := int(found_sel.get("traits_hidden", 0))
	if hid > 0:
		dcard.add_child(_lbl("(%d unprobed trait(s) hidden)" % hid, 10, Color.html("#7a8d9a"), false))

	var acts := HFlowContainer.new()
	acts.add_theme_constant_override("h_separation", 6)
	dcard.add_child(acts)
	var pin_b := _btn("Pin on World Atlas", 11, true)
	pin_b.pressed.connect(func() -> void: _do_action("pin_atlas", rid, ""))
	acts.add_child(pin_b)
	var ctr_b := _btn("Shadow Contract (85c)", 11, false)
	ctr_b.pressed.connect(func() -> void: _do_action("shadow_contract", rid, ""))
	acts.add_child(ctr_b)

	var hcard := _section(right_vbox, "Feud Chronicle")
	for hline in found_sel.get("history", []):
		hcard.add_child(_lbl("• %s" % str(hline), 10, Color.html("#c4d0d8"), true))


# ==============================================================================
# TAB 4: Tianji Pavilion Scrolls & Dual-Identity Desk (L + E4)
# ==============================================================================
func _render_tianji(d: Dictionary) -> void:
	# Left: 4 Roll Tabs + #1..#10 Portrait Cards
	var rflow := HBoxContainer.new()
	rflow.add_theme_constant_override("separation", 4)
	left_vbox.add_child(rflow)
	for br in [["heaven", "Heaven"], ["prodigy", "Prodigy"], ["bounty", "Scarlet Bounty"], ["relics", "Divine Relics"]]:
		var bk: String = br[0]
		var bb := _btn(br[1], 10, _tianji_board == bk)
		bb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		bb.pressed.connect(func() -> void:
			_tianji_board = bk
			refresh()
		)
		rflow.add_child(bb)

	var rcard := _section(left_vbox, "%s (Hidden: %d)" % [str(d.get("board_label", "")), int(d.get("hidden_count", 0))])
	for e in d.get("entries", []):
		var rk := int(e.get("rank", 1))
		var gidx := int(e.get("global_idx", 0))
		var id_st := str(e.get("identity_state", "silhouette"))
		var bcol := Color.html("#d4af5c") if bool(e.get("is_player", false)) else (Color.html("#e06c6c") if id_st == "masked" else (Color.html("#6e8496") if id_st == "silhouette" else Color.html("#52c9b2")))
		var card_p := _card(Color(0.055, 0.08, 0.105, 1.0), bcol, 6, 6)
		rcard.add_child(card_p)
		var hb := HBoxContainer.new()
		hb.add_theme_constant_override("separation", 8)
		card_p.add_child(hb)
		if _tianji_board != "relics":
			hb.add_child(_portrait_rect("tianji_%s" % _tianji_board, rk, Vector2(60, 60), bcol))
		else:
			var rbox := _card(Color(0.10, 0.16, 0.17, 1.0), Color.html("#52c9b2"), 4, 4)
			rbox.custom_minimum_size = Vector2(60, 60)
			var rl := _lbl("炎\n#%d" % rk, 14, Color.html("#f2c86b"), false)
			rl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
			rl.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
			rbox.add_child(rl)
			hb.add_child(rbox)
		var vb := VBoxContainer.new()
		vb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		hb.add_child(vb)
		vb.add_child(_lbl("#%d  %s%s" % [rk, str(e.get("name", "???")), " [YOU]" if bool(e.get("is_player", false)) else (" [SLAIN]" if bool(e.get("eliminated", false)) else "")], 12, Color.html("#f4eedf"), false))
		vb.add_child(_lbl("%s · %s · Score %d" % [str(e.get("epithet", "")), str(e.get("realm", "")), int(e.get("power", 0))], 10, Color.html("#b0c4d0"), true))
		if not bool(e.get("is_player", false)) and not bool(e.get("eliminated", false)):
			var ebtns := HFlowContainer.new()
			ebtns.add_theme_constant_override("h_separation", 4)
			vb.add_child(ebtns)
			if _tianji_board == "prodigy":
				var chb := _btn("Challenge", 9, true)
				chb.pressed.connect(func() -> void: _do_action("challenge", rk - 1, ""))
				ebtns.add_child(chb)
			var shb := _btn("Shadow Hit (35c)", 9, false)
			shb.pressed.connect(func() -> void: _do_action("shadow_hit", gidx, ""))
			ebtns.add_child(shb)
			var rmb := _btn("False Rumor (20c)", 9, false)
			rmb.pressed.connect(func() -> void: _do_action("plant_rumor", gidx, ""))
			ebtns.add_child(rmb)

	# Right: Dual-Identity Desk (True Face vs. Masked Alias)
	var di: Dictionary = d.get("dual_identity", {})
	var dcard := _section(right_vbox, "Dual-Identity Desk (True Face vs. Masked Alias)")
	var cols := HBoxContainer.new()
	cols.add_theme_constant_override("separation", 8)
	dcard.add_child(cols)

	var mask_on := bool(di.get("mask_active", false))
	var d_tier := str(di.get("disguise_tier", "none"))
	var d_label := str(di.get("disguise_label", "No Disguise Owned"))
	var mask_locked := (d_tier == "none" and not mask_on)
	# True Face card
	var tc := _card(Color(0.08, 0.115, 0.14, 1.0), Color.html("#d4af5c") if not mask_on else Color(0.32, 0.38, 0.44, 0.6), 6, 8)
	tc.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cols.add_child(tc)
	var tv := VBoxContainer.new()
	tc.add_child(tv)
	tv.add_child(_lbl("TRUE FACE" + (" [ACTIVE]" if not mask_on else ""), 10, Color.html("#f2d891"), false))
	var tw := CenterContainer.new()
	tw.add_child(_portrait_rect("player_true", 0, Vector2(96, 96), Color.html("#d4af5c")))
	tv.add_child(tw)
	tv.add_child(_lbl(str(di.get("true_name", "")), 12, Color.html("#f4eedf"), false))
	tv.add_child(_lbl("%s" % str(di.get("true_title", "")), 10, Color.html("#7edfd4"), true))
	tv.add_child(_lbl("%s« %s »" % ["🔒 " if bool(di.get("true_sticky", false)) else "", str(di.get("true_epithet", ""))], 10, Color.html("#f2c86b"), true))
	tv.add_child(_lbl("Bounty: %dc · Fame: %d" % [int(di.get("true_bounty", 0)), int(di.get("street_fame", 0))], 10, Color.html("#e0a090"), false))

	# Masked Alias card (locked when no disguise item is carried)
	var mc := _card(Color(0.08, 0.08, 0.095, 1.0) if mask_locked else Color(0.11, 0.08, 0.10, 1.0), Color(0.36, 0.40, 0.45, 0.7) if mask_locked else (Color.html("#e06c6c") if mask_on else Color(0.32, 0.38, 0.44, 0.6)), 6, 8)
	mc.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cols.add_child(mc)
	var mv := VBoxContainer.new()
	mc.add_child(mv)
	if mask_locked:
		mv.add_child(_lbl("MASKED ALIAS [LOCKED]", 10, Color.html("#a0aab4"), false))
		var mw_lock := CenterContainer.new()
		mw_lock.add_child(_portrait_rect("nemesis", 0, Vector2(96, 96), Color(0.36, 0.40, 0.45, 0.9)))
		mv.add_child(mw_lock)
		mv.add_child(_lbl("No Disguise Owned", 12, Color.html("#cfd9df"), false))
		mv.add_child(_lbl("Acquire a disguise first:\n• Tier 1: Silk Veil (Loom)\n• Tier 2: Porcelain Fox Mask (Ghost Market at night, cracks on 25% HP hit)\n• Tier 3: Thousand Faces Mask (Mirage Silk + Beast Core)", 9, Color.html("#98b0be"), true))
	else:
		mv.add_child(_lbl("MASKED ALIAS" + (" [ACTIVE]" if mask_on else "") + " · " + d_label, 10, Color.html("#f09898"), false))
		var mw := CenterContainer.new()
		mw.add_child(_portrait_rect("player_masked", 0, Vector2(96, 96), Color.html("#e06c6c")))
		mv.add_child(mw)
		mv.add_child(_lbl(str(di.get("masked_alias", "")), 12, Color.html("#f4eedf"), false))
		mv.add_child(_lbl("%s« %s »" % ["🔒 " if bool(di.get("masked_sticky", false)) else "", str(di.get("masked_epithet", ""))], 10, Color.html("#f0b090"), true))
		mv.add_child(_lbl("Masked Bounty: %dc" % int(di.get("masked_bounty", 0)), 10, Color.html("#e07070"), false))

	var tacts := HFlowContainer.new()
	tacts.add_theme_constant_override("h_separation", 6)
	tacts.add_theme_constant_override("v_separation", 5)
	dcard.add_child(tacts)
	var mask_btn_lbl := "Remove Mask" if mask_on else ("Wear Mask (Locked)" if mask_locked else "Wear %s" % d_label)
	var mask_b := _btn(mask_btn_lbl, 11, mask_on)
	mask_b.disabled = mask_locked
	mask_b.pressed.connect(func() -> void: _do_action("toggle_mask", 0, ""))
	tacts.add_child(mask_b)
	var erase_b := _btn("Erase Wanted Alias (60c/2S) [E4]", 10, false)
	erase_b.pressed.connect(func() -> void: _do_action("erase_alias", 0, ""))
	tacts.add_child(erase_b)
	var bcnt := int(di.get("booklet_count", 0))
	var rd_b := _btn("Unroll Carried Booklet (%d) [E4]" % bcnt, 10, bcnt > 0)
	rd_b.pressed.connect(func() -> void: _do_action("read_booklet", 0, ""))
	tacts.add_child(rd_b)
	var buy_b := _btn("Buy Tianji Booklet (12c)", 10, false)
	buy_b.pressed.connect(func() -> void: _do_action("buy_booklet", 0, ""))
	tacts.add_child(buy_b)
	var ins_b := _btn("Inspect Bounty Board", 10, false)
	ins_b.pressed.connect(func() -> void: _do_action("inspect_board", 0, ""))
	tacts.add_child(ins_b)
	var spin_b := _btn("Spin Legend (%dc)" % int(di.get("spin_cost", 25)), 10, false)
	spin_b.pressed.connect(func() -> void: _do_action("spin_legend", 0, ""))
	tacts.add_child(spin_b)
	var cru_b := _btn("Righteous Crusade", 10, false)
	cru_b.pressed.connect(func() -> void: _do_action("crusade", 0, ""))
	tacts.add_child(cru_b)
	var tour_b := _btn("Enter Grand Tournament", 10, true)
	tour_b.pressed.connect(func() -> void: _do_action("tournament", 0, ""))
	tacts.add_child(tour_b)

	var champ := str(di.get("tournament_champion", ""))
	if champ != "":
		dcard.add_child(_lbl("Current #1 Tianjiao Champion: %s" % champ, 11, Color.html("#f2c86b"), false))


# ==============================================================================
# TAB 5: Clan & Visual Lineage Tree (t)
# ==============================================================================
func _render_clan(d: Dictionary) -> void:
	var pc: Dictionary = d.get("player_card", {})
	var hdr := _section(left_vbox, "%s · Generation %d · Rep %d" % [
		str(d.get("clan_name", "Unnamed Lineage")), int(d.get("generation", 1)), int(d.get("reputation", 0))
	])
	var first_entry: Dictionary = {}
	var first_kind := "player"

	# 1. Ancestral Spirit Hall (sepia memorial 96x96 portraits)
	hdr.add_child(_lbl("I. Ancestral Spirit Hall", 11, Color.html("#d4af5c"), false))
	var af := HFlowContainer.new()
	af.add_theme_constant_override("h_separation", 6)
	af.add_theme_constant_override("v_separation", 6)
	hdr.add_child(af)
	var ancestors: Array = d.get("ancestors", [])
	if ancestors.is_empty():
		af.add_child(_lbl("(No enshrined ancestors yet)", 10, Color.html("#788b97"), false))
	else:
		for a in ancestors:
			var aid := int(a.get("id", 0))
			if first_entry.is_empty():
				first_entry = a
				first_kind = "ancestor"
			af.add_child(_clan_card("clan_ancestor", aid, str(a.get("name", "")), "%s · Age %d" % [str(a.get("realm", "")), int(a.get("age", 0))], Color.html("#b8955c"), "ancestor", a))

	# 2. Elders & Masters
	var elders: Array = d.get("elders", [])
	if not elders.is_empty():
		hdr.add_child(_lbl("II. Elders & Masters", 11, Color.html("#7edfd4"), false))
		var ef := HFlowContainer.new()
		ef.add_theme_constant_override("h_separation", 6)
		hdr.add_child(ef)
		for m in elders:
			ef.add_child(_clan_card("clan_member", int(m.get("id", 0)), str(m.get("name", "")), str(m.get("bond", "")), Color.html("#52c9b2"), "member", m))

	# 3. Current Generation: You, Spouse & Sworn Kin
	hdr.add_child(_lbl("III. Current Generation (You, Spouse & Sworn Kin)", 11, Color.html("#f2d891"), false))
	var pf := HFlowContainer.new()
	pf.add_theme_constant_override("h_separation", 6)
	pf.add_theme_constant_override("v_separation", 6)
	hdr.add_child(pf)
	var pid := int(pc.get("id", 0))
	pf.add_child(_clan_card("player_true", pid, "%s (YOU)" % str(pc.get("name", "")), str(pc.get("realm", "")), Color.html("#f2c86b"), "player", pc))
	for m in d.get("peers", []):
		if first_entry.is_empty():
			first_entry = m
			first_kind = "member"
		pf.add_child(_clan_card("clan_member", int(m.get("id", 0)), str(m.get("name", "")), "%s · %s" % [str(m.get("bond", "")), str(m.get("stage", ""))], Color.html("#52c9b2"), "member", m))

	# 4. Children & Personal Disciples
	hdr.add_child(_lbl("IV. Heirs & Personal Disciples", 11, Color.html("#98e0a8"), false))
	var cf := HFlowContainer.new()
	cf.add_theme_constant_override("h_separation", 6)
	cf.add_theme_constant_override("v_separation", 6)
	hdr.add_child(cf)
	var kids: Array = d.get("children", [])
	if kids.is_empty():
		cf.add_child(_lbl("(No heirs or disciples yet)", 10, Color.html("#788b97"), false))
	else:
		for m in kids:
			cf.add_child(_clan_card("clan_member", int(m.get("id", 0)), str(m.get("name", "")), "%s · Age %d" % [str(m.get("bond", "")), int(m.get("age", 0))], Color.html("#7fd49a"), "member", m))

	# Resolve selected relative/ancestor inspector
	var sel_data: Dictionary = pc
	var sel_kind := "player"
	if _selected_clan_kind == "ancestor":
		for a in ancestors:
			if int(a.get("id", 0)) == _selected_clan_id:
				sel_data = a
				sel_kind = "ancestor"
				break
	elif _selected_clan_kind == "member":
		for arr in [elders, d.get("peers", []), kids]:
			for m in arr:
				if int(m.get("id", 0)) == _selected_clan_id:
					sel_data = m
					sel_kind = "member"
					break
	elif not first_entry.is_empty() and _selected_clan_kind == "":
		sel_data = first_entry
		sel_kind = first_kind
		_selected_clan_id = int(first_entry.get("id", 0))
		_selected_clan_kind = first_kind

	# Right: Selected Relative Inspector + Heirloom Vault
	var icard := _section(right_vbox, "Spirit Tablet & Kin Inspector")
	var pkind := "clan_ancestor" if sel_kind == "ancestor" else ("player_true" if sel_kind == "player" else "clan_member")
	var sid := int(sel_data.get("id", 0))
	var top := HBoxContainer.new()
	top.add_theme_constant_override("separation", 10)
	icard.add_child(top)
	top.add_child(_portrait_rect(pkind, sid, Vector2(108, 108), Color.html("#d4af5c")))
	var iv := VBoxContainer.new()
	iv.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	iv.add_theme_constant_override("separation", 4)
	top.add_child(iv)
	iv.add_child(_lbl(str(sel_data.get("name", "")), 15, Color.html("#f4eedf"), false))
	var ep := str(sel_data.get("epithet", ""))
	if ep != "":
		iv.add_child(_lbl("« %s »" % ep, 11, Color.html("#f2c86b"), true))
	if sel_kind == "ancestor":
		iv.add_child(_lbl("Realm: %s · Age %d · %s" % [str(sel_data.get("realm", "")), int(sel_data.get("age", 0)), str(sel_data.get("cause", ""))], 11, Color.html("#c8b692"), true))
	else:
		iv.add_child(_lbl("Bond: %s · Stage: %s" % [str(sel_data.get("bond", "Patriarch")), str(sel_data.get("stage", sel_data.get("realm", "Mortal")))], 11, Color.html("#7edfd4"), true))
	if sel_kind == "member" and bool(sel_data.get("can_succeed", false)):
		var suc_b := _btn("Continue Lineage as This Heir", 11, true)
		suc_b.pressed.connect(func() -> void: _do_action("succeed_as", sid, ""))
		icard.add_child(suc_b)
	if sel_kind == "member" and int(sel_data.get("age", 0)) >= 16:
		var hrow := HFlowContainer.new()
		hrow.add_theme_constant_override("h_separation", 4)
		hrow.add_theme_constant_override("v_separation", 4)
		for hp_spec in [["party", "Keep in Party"], ["sect", "Assign to Sect"], ["roam", "Send to Roam Jianghu"]]:
			var hp_key := str(hp_spec[0])
			var hb := _btn(str(hp_spec[1]), 10, hp_key == "roam")
			hb.pressed.connect(func() -> void: _do_action("heir_path", sid, hp_key))
			hrow.add_child(hb)
		icard.add_child(hrow)

	var rom_b := _btn("Romance Preference: %s (Cycle)" % str(d.get("romance_pref", "all")).capitalize(), 10, false)
	rom_b.pressed.connect(func() -> void: _do_action("cycle_romance", 0, ""))
	icard.add_child(rom_b)

	# Phase 12: Proactive Family & Companion Events
	var evs: Array = d.get("pending_events", [])
	if not evs.is_empty():
		var ecard := _section(right_vbox, "Active Family & Companion Matters")
		for ev in evs:
			var eid := int(ev.get("id", 0))
			ecard.add_child(_lbl("◆ %s (Day %d)" % [str(ev.get("title", "")), int(ev.get("day", 0))], 11, Color.html("#f2d06b"), true))
			ecard.add_child(_lbl(str(ev.get("summary", "")), 10, Color.html("#cfd8de"), true))
			var crow := HFlowContainer.new()
			crow.add_theme_constant_override("h_separation", 4)
			crow.add_theme_constant_override("v_separation", 4)
			var choices: Array = ev.get("choices", [])
			for ci in choices.size():
				var cidx := ci
				var cb := _btn(str(choices[ci]), 10, ci == 0)
				cb.pressed.connect(func() -> void: _do_action("bond_event", eid, str(cidx)))
				crow.add_child(cb)
			ecard.add_child(crow)

	# Phase 12: Roaming Heirs, 3-Year Duel Pacts & Jade-Slip Letters
	var r_heirs: Array = d.get("roaming_heirs", [])
	var pacts: Array = d.get("duel_pacts", [])
	var letters: Array = d.get("jade_letters", [])
	if not r_heirs.is_empty() or not pacts.is_empty() or not letters.is_empty():
		var lcard := _section(right_vbox, "Roaming Heirs, Duel Pacts & Jade-Slip Letters")
		for rh in r_heirs:
			var tag := " [Tianji Prodigy]" if bool(rh.get("tianji_ranked", false)) else ""
			lcard.add_child(_lbl("• %s (Age %d · Tier %d · %s)%s" % [str(rh.get("name", "")), int(rh.get("age", 0)), int(rh.get("realm_idx", 1)), str(rh.get("current_region", "")), tag], 10, Color.html("#98e0a8"), true))
		for pk in pacts:
			var pidx := int(pk.get("idx", 0))
			var done := bool(pk.get("resolved", false))
			lcard.add_child(_lbl("⚔ %s (Due Day %d)%s" % [str(pk.get("rival_name", "")), int(pk.get("due_day", 0)), " [Won]" if done else ""], 10, Color.html("#f2a66b"), true))
			if not done:
				var db := _btn("Fulfill Three-Year Duel Pact", 10, true)
				db.pressed.connect(func() -> void: _do_action("duel_pact", pidx, ""))
				lcard.add_child(db)
		for lt in letters:
			var lid := int(lt.get("id", 0))
			var gift := int(lt.get("gift_copper", 0))
			var claimed := bool(lt.get("claimed", false))
			lcard.add_child(_lbl("✉ %s: %s" % [str(lt.get("title", "")), str(lt.get("body", ""))], 10, Color.html("#ff968a") if bool(lt.get("is_distress", false)) else Color.html("#d4e4ed"), true))
			if gift > 0 and not claimed:
				var gb := _btn("Claim Gift (+%dc)" % gift, 10, true)
				gb.pressed.connect(func() -> void: _do_action("claim_letter", lid, ""))
				lcard.add_child(gb)

	var vcard := _section(right_vbox, "Clan Heirloom Vault")
	var hlist: Array = d.get("heirlooms", [])
	if hlist.is_empty():
		vcard.add_child(_lbl("No consecrated heirlooms yet.", 10, Color.html("#8da0ad"), false))
	else:
		for hn in hlist:
			vcard.add_child(_lbl("✦ %s" % str(hn), 11, Color.html("#f2d891"), true))
	vcard.add_child(_lbl("Consecrate / unmark carried item:", 10, Color.html("#c8d0d6"), false))
	var iflow := HFlowContainer.new()
	iflow.add_theme_constant_override("h_separation", 5)
	iflow.add_theme_constant_override("v_separation", 4)
	vcard.add_child(iflow)
	for it in d.get("consecratable", []):
		var isid := int(it.get("sid", 0))
		var ish := bool(it.get("is_heirloom", false))
		var ib := _btn("%s%s" % ["✦ " if ish else "", str(it.get("name", ""))], 10, ish)
		ib.pressed.connect(func() -> void: _do_action("toggle_heirloom", isid, ""))
		iflow.add_child(ib)


func _clan_card(pkind: String, pid: int, title_s: String, sub_s: String, border: Color, sel_kind: String, _data: Dictionary) -> PanelContainer:
	var is_sel := (_selected_clan_kind == sel_kind and _selected_clan_id == pid)
	var cp := _card(Color(0.11, 0.14, 0.18, 1.0) if is_sel else Color(0.055, 0.08, 0.10, 1.0), Color.html("#fff0aa") if is_sel else border, 6, 5)
	cp.custom_minimum_size = Vector2(198, 0)
	var hb := HBoxContainer.new()
	hb.add_theme_constant_override("separation", 6)
	cp.add_child(hb)
	hb.add_child(_portrait_rect(pkind, pid, Vector2(48, 48), border))
	var vb := VBoxContainer.new()
	vb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hb.add_child(vb)
	var nl := _lbl(title_s, 10, Color.html("#f4eedf"), false)
	nl.clip_text = true
	nl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	vb.add_child(nl)
	var sl := _lbl(sub_s, 9, Color.html("#a4b8c4"), false)
	sl.clip_text = true
	sl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	vb.add_child(sl)
	var b := _btn("View", 9, is_sel)
	b.pressed.connect(func() -> void:
		_selected_clan_kind = sel_kind
		_selected_clan_id = pid
		refresh()
	)
	vb.add_child(b)
	return cp


# ==============================================================================
# Helpers
# ==============================================================================
func _portrait_rect(kind: String, id_val: int, sz: Vector2, border: Color) -> PanelContainer:
	var frame := _card(Color(0.035, 0.045, 0.06, 1.0), border, 4, 2)
	var tex := TextureRect.new()
	tex.custom_minimum_size = sz
	tex.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	tex.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	tex.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	var key := "%s:%d" % [kind, id_val]
	var bytes: PackedByteArray = sim.jianghu_portrait_rgba(kind, id_val)
	if bytes.size() == 96 * 96 * 4:
		var img := Image.create_from_data(96, 96, false, Image.FORMAT_RGBA8, bytes)
		if _tex_cache.has(key):
			var itex: ImageTexture = _tex_cache[key]
			itex.update(img)
			tex.texture = itex
		else:
			var ntex := ImageTexture.create_from_image(img)
			_tex_cache[key] = ntex
			tex.texture = ntex
	frame.add_child(tex)
	return frame


func _elem_color(el: String) -> Color:
	match el:
		"Fire": return Color.html("#e0684c")
		"Water": return Color.html("#52a8e0")
		"Metal": return Color.html("#d4c080")
		"Earth": return Color.html("#b08a58")
		_: return Color.html("#5ec27e")


func _section(parent: VBoxContainer, heading: String) -> VBoxContainer:
	var card := _card(Color(0.055, 0.075, 0.098, 0.96), Color(0.28, 0.35, 0.42, 0.65), 6, 8)
	parent.add_child(card)
	var vb := VBoxContainer.new()
	vb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	vb.add_theme_constant_override("separation", 5)
	card.add_child(vb)
	vb.add_child(_lbl(heading, 12, Color.html("#f2d891"), true))
	return vb


func _card(_bg: Color, _border: Color, _rad: int, pad: int) -> PanelContainer:
	if ui_theme != null:
		return ui_theme.make_card(_cur_mat, pad, pad)
	var p := PanelContainer.new()
	var s := StyleBoxFlat.new()
	s.bg_color = _bg
	s.border_color = _border
	s.set_border_width_all(1)
	s.content_margin_left = pad
	s.content_margin_right = pad
	s.content_margin_top = pad
	s.content_margin_bottom = pad
	p.add_theme_stylebox_override("panel", s)
	return p


func _pill(txt: String, col: Color) -> PanelContainer:
	var p := _card(col * Color(0.25, 0.25, 0.25, 0.9), col, 4, 3)
	var l := _lbl(txt, 10, col.lightened(0.32), false)
	p.add_child(l)
	return p


func _lbl(txt: String, sz: int, col: Color, wrap: bool) -> Label:
	var l := Label.new()
	l.text = txt
	l.add_theme_font_size_override("font_size", sz)
	l.add_theme_color_override("font_color", col)
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART if wrap else TextServer.AUTOWRAP_OFF
	return l


func _btn(txt: String, sz: int, active: bool) -> Button:
	var b := Button.new()
	b.text = txt
	b.focus_mode = Control.FOCUS_NONE
	b.add_theme_font_size_override("font_size", sz)
	b.clip_text = false
	_style_tab(b, active)
	return b


func _style_tab(b: Button, active: bool) -> void:
	if ui_theme != null:
		ui_theme.style_button(b, _cur_mat, active, b.get_theme_font_size("font_size"))
		return
	var s := StyleBoxFlat.new()
	s.bg_color = Color(0.18, 0.24, 0.22, 1.0) if active else Color(0.08, 0.11, 0.14, 0.96)
	s.border_color = Color.html("#d4af5c") if active else Color(0.30, 0.37, 0.44, 0.72)
	s.set_border_width_all(1)
	s.content_margin_left = 8
	s.content_margin_right = 8
	s.content_margin_top = 4
	s.content_margin_bottom = 4
	b.add_theme_stylebox_override("normal", s)
	b.add_theme_color_override("font_color", Color.html("#f8e4a8") if active else Color.html("#d8dfe6"))


func _bar(col: Color, h: float) -> ProgressBar:
	if ui_theme != null:
		return ui_theme.make_bar(col, int(h), _cur_mat)
	var pb := ProgressBar.new()
	pb.show_percentage = false
	pb.custom_minimum_size = Vector2(0, h)
	return pb


func _clear(node: Node) -> void:
	for c in node.get_children():
		node.remove_child(c)
		c.queue_free()
