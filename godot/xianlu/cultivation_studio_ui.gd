extends Control
class_name CultivationStudioUI
## Split-Pane Cultivation & 14-Meridian Studio (`v0.5.12`) + Centered Breakthrough &
## Sect Induction Ceremony Popup (`z_index = 48`).

signal action_performed(res: Dictionary)
signal custom_arts_requested()
signal closed()

class MeridianChart extends Control:
	signal acupoint_focused(info_text: String, cond: String)

	const PW := 88
	const PH := 104

	var meridians: Array = []
	var qi_cap_pct := 100
	var ui_theme_ref
	var active_idx := -1
	var _img: Image
	var _tex: ImageTexture
	var _dirty := true
	var _node_pts: Array[Dictionary] = []
	var _last_dst := Rect2()

	func _ready() -> void:
		texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
		mouse_filter = Control.MOUSE_FILTER_STOP
		gui_input.connect(_on_gui_input)
		_dirty = true

	func mark_dirty() -> void:
		_dirty = true
		queue_redraw()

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
		var px := (pos.x - _last_dst.position.x) * float(PW) / _last_dst.size.x
		var py := (pos.y - _last_dst.position.y) * float(PH) / _last_dst.size.y
		var best := -1
		var best_d := 7.0
		for i in _node_pts.size():
			var np: Dictionary = _node_pts[i]
			var d := Vector2(px - float(np.x), py - float(np.y)).length()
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
			var nm := str(np.get("name", "Meridian"))
			var cond := str(np.get("condition", "healthy"))
			var dot := "●"
			if cond == "blocked":
				dot = "◆"
			elif cond == "damaged" or cond == "severed":
				dot = "✖"
			acupoint_focused.emit("%s %s — %s" % [dot, nm, cond.capitalize()], cond)
		else:
			acupoint_focused.emit("Hover/tap an acupoint · Qi Flow %d%%" % qi_cap_pct, "idle")

	func _px(x: int, y: int, c: Color) -> void:
		if x >= 0 and x < PW and y >= 0 and y < PH:
			_img.set_pixel(x, y, c)

	func _blend_px(x: int, y: int, c: Color) -> void:
		if x < 0 or x >= PW or y < 0 or y >= PH:
			return
		var dst := _img.get_pixel(x, y)
		var a := c.a
		_img.set_pixel(x, y, Color(
			dst.r * (1.0 - a) + c.r * a,
			dst.g * (1.0 - a) + c.g * a,
			dst.b * (1.0 - a) + c.b * a,
			1.0
		))

	func _hline_sym(cx: int, y: int, half_w: int, c: Color) -> void:
		for dx in range(-half_w, half_w + 1):
			_px(cx + dx, y, c)

	func _line_px(x0: int, y0: int, x1: int, y1: int, c: Color, dashed := false) -> void:
		var dx := absi(x1 - x0)
		var dy := -absi(y1 - y0)
		var sx := 1 if x0 < x1 else -1
		var sy := 1 if y0 < y1 else -1
		var err := dx + dy
		var step := 0
		var cx := x0
		var cy := y0
		while true:
			if !dashed or (step % 2 == 0):
				_blend_px(cx, cy, c)
			if cx == x1 and cy == y1:
				break
			var e2 := 2 * err
			if e2 >= dy:
				err += dy
				cx += sx
			if e2 <= dx:
				err += dx
				cy += sy
			step += 1

	func _circle_ring(cx: int, cy: int, r: int, c: Color, dot_step := 1) -> void:
		var steps := maxi(16, r * 6)
		for i in range(0, steps, dot_step):
			var ang := TAU * float(i) / float(steps)
			_blend_px(cx + int(round(cos(ang) * float(r))), cy + int(round(sin(ang) * float(r))), c)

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
		var fx := clampi(int(round(float(m_dict.get("x", 0.5)) * float(PW))), 14, PW - 14)
		var fy := clampi(int(round(float(m_dict.get("y", 0.5)) * float(PH))), 12, PH - 16)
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

	func _draw_corner_fret(ox: int, oy: int, sx: int, sy: int, gold: Color, gold_hi: Color) -> void:
		var pts := [
			Vector2i(0, 0), Vector2i(1, 0), Vector2i(2, 0), Vector2i(3, 0), Vector2i(4, 0), Vector2i(5, 0), Vector2i(6, 0),
			Vector2i(0, 1), Vector2i(0, 2), Vector2i(0, 3), Vector2i(0, 4), Vector2i(0, 5), Vector2i(0, 6),
			Vector2i(2, 2), Vector2i(3, 2), Vector2i(4, 2), Vector2i(2, 3), Vector2i(2, 4),
			Vector2i(4, 3), Vector2i(4, 4), Vector2i(3, 4),
		]
		for p in pts:
			var col := gold_hi if (p.x == 0 and p.y == 0) or (p.x == 2 and p.y == 2) else gold
			_px(ox + p.x * sx, oy + p.y * sy, col)

	func _draw_lotus_dais() -> void:
		var dark := Color.html("#112629")
		var shade := Color.html("#173234")
		var mid := Color.html("#26504e")
		var lit := Color.html("#3b736d")
		var edge := Color.html("#9c8246")
		var edge_hi := Color.html("#d4b76e")
		var cx := 44

		# Lower carved pedestal shadow & rim
		for y in range(84, 90):
			var hw := 26 if y < 86 else (28 if y < 88 else 30)
			for dx in range(-hw, hw + 1):
				var col := dark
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

		# Upper overlapping jade lotus petals (y = 75..83)
		var petal_centers := [-22, -13, -5, 5, 13, 22]
		for pc in petal_centers:
			for py in range(76, 84):
				var t := float(py - 76)
				var hw := int(clampf(1.0 + sin(t / 7.0 * PI) * 4.5, 1.0, 5.0))
				for dx in range(-hw, hw + 1):
					var x: int = cx + int(pc) + dx
					var col := mid
					if py == 76 or (absi(dx) == hw and py < 81):
						col = lit
					elif dx == 0 and py >= 78 and py <= 81:
						col = lit
					elif py >= 82 or absi(dx) == hw:
						col = shade
					_px(x, py, col)
		# Center front lotus petal (slightly higher & brighter)
		for py in range(75, 84):
			var t := float(py - 75)
			var hw := int(clampf(1.0 + sin(t / 8.0 * PI) * 5.0, 1.0, 5.0))
			for dx in range(-hw, hw + 1):
				var col := lit if (py <= 77 or (dx == 0 and py <= 80)) else (mid if absi(dx) < hw else shade)
				_px(cx + dx, py, col)
		# Gold trim beads along dais rim
		for gx in [-20, -10, 0, 10, 20]:
			_px(cx + gx, 84, edge_hi)
		# Subtle horizontal dais top glow behind legs
		for dx in range(-28, 29):
			_blend_px(cx + dx, 75, Color(0.24, 0.46, 0.43, 0.35))

	func _draw_cultivator() -> void:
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
		var cx := 44

		# Helper: fill row with dark outline, left/right shading
		var fill_robe_row := func(y: int, hw: int, lit_inner: int) -> void:
			_px(cx - hw, y, out_c)
			_px(cx + hw, y, out_c)
			for dx in range(-hw + 1, hw):
				var adx := absi(dx)
				var col := mid_c
				if adx >= hw - 2:
					col = sh_c
				elif adx <= lit_inner:
					col = lit_c
				_px(cx + dx, y, col)

		# 1. Daoist topknot (y = 8..13) & golden hairpin
		for y in range(8, 14):
			var hw := 2 if y == 8 else (3 if y <= 12 else 4)
			_px(cx - hw, y, out_c)
			_px(cx + hw, y, out_c)
			for dx in range(-hw + 1, hw):
				_px(cx + dx, y, Color.html("#193039") if y == 9 and dx <= 1 else hair_c)
		# Horizontal hairpin at y = 10
		for hx in range(38, 51):
			_px(hx, 10, gold_hi if (hx == 38 or hx == 50) else gold_c)
		_px(37, 10, out_c)
		_px(51, 10, out_c)
		# Gold crown band at base of topknot
		_hline_sym(cx, 12, 3, gold_c)
		_px(cx, 12, gold_hi)

		# 2. Head, ears, hair crown & serene closed eyes (y = 14..24)
		var head_w := {14: 4, 15: 5, 16: 6, 17: 6, 18: 6, 19: 6, 20: 6, 21: 6, 22: 5, 23: 4, 24: 3}
		for y in range(14, 25):
			var hw: int = head_w[y]
			_px(cx - hw, y, out_c)
			_px(cx + hw, y, out_c)
			for dx in range(-hw + 1, hw):
				var col := skin_mid
				if y <= 16 or (y == 17 and absi(dx) >= 4):
					col = hair_c
				elif absi(dx) >= hw - 1:
					col = skin_sh
				_px(cx + dx, y, col)
		# Ears
		_px(cx - 7, 19, out_c)
		_px(cx - 7, 20, out_c)
		_px(cx + 7, 19, out_c)
		_px(cx + 7, 20, out_c)
		_px(cx - 6, 19, skin_sh)
		_px(cx + 6, 19, skin_sh)
		# Serene closed-eye meditation lines
		_hline_sym(cx - 2, 19, 1, Color.html("#13262c"))
		_hline_sym(cx + 2, 19, 1, Color.html("#13262c"))
		# Subtle nose ridge & calm mouth
		_px(cx, 20, Color.html("#3d6874"))
		_px(cx, 21, Color.html("#3d6874"))
		_hline_sym(cx, 22, 1, Color.html("#193038"))

		# 3. Neck (y = 25..26)
		for y in [25, 26]:
			_px(cx - 3, y, out_c)
			_px(cx + 3, y, out_c)
			for dx in range(-2, 3):
				_px(cx + dx, y, skin_sh if absi(dx) == 2 else skin_mid)

		# 4. Shoulders, torso & draped wide sleeves (y = 27..57)
		var body_w := [
			7, 10, 13, 15, 16, 17, 18, 19, 20, 21,
			22, 23, 24, 24, 25, 25, 26, 26, 27, 27,
			27, 27, 26, 25, 25, 25, 24, 24, 23, 22, 21,
		]
		for i in body_w.size():
			var y := 27 + i
			var hw: int = body_w[i]
			var lit_in := 6 if i < 12 else 5
			fill_robe_row.call(y, hw, lit_in)
			# Carve dark sleeve-torso shadow crease separating arms from torso
			if y >= 36 and y <= 55:
				var crease := 11 + int((y - 36) / 6.0)
				if crease < hw - 2:
					_px(cx - crease, y, sh_c)
					_px(cx + crease, y, sh_c)
					_px(cx - crease - 1, y, out_c)
					_px(cx + crease + 1, y, out_c)
			# Y-shaped crossed hanfu collar lapel
			if y >= 27 and y <= 41:
				var ly := y - 27
				var lx := maxi(0, 6 - int(ly / 2.2))
				_px(cx - lx, y, trim_c)
				_px(cx + lx, y, trim_c)
				if lx > 1:
					_px(cx - lx + 1, y, lit_c)
					_px(cx + lx - 1, y, lit_c)
			if y >= 42 and y <= 47:
				_px(cx - 1, y, trim_c)
				_px(cx + 1, y, trim_c)
			# Subtle sleeve fold highlights
			if y >= 40 and y <= 54:
				_px(cx - hw + 4, y, lit_c)
				_px(cx + hw - 4, y, lit_c)

		# Draped cuffs & resting meditation hands on inner knees (y = 50..55)
		for y in range(50, 56):
			for side in [-1, 1]:
				var hx: int = cx + int(side) * 20
				for dx in range(-3, 4):
					var col := trim_c if (y == 50 or absi(dx) == 3) else sh_c
					if y >= 52 and y <= 54 and absi(dx) <= 1:
						col = skin_mid
					_px(hx + dx, y, col)

		# Gold-clasped waist sash belt (y = 48..50)
		for y in range(48, 51):
			for dx in range(-12, 13):
				var col := Color.html("#356672") if y == 49 else Color.html("#1a343c")
				_px(cx + dx, y, col)
		# Ornate center jade-gold buckle
		for y in range(47, 52):
			for dx in range(-2, 3):
				var is_edge := y == 47 or y == 51 or absi(dx) == 2
				_px(cx + dx, y, gold_c if is_edge else gold_hi)
		_px(cx, 49, Color.html("#35dbae"))

		# Flowing inner center robe pleats below sash (y = 51..61)
		for y in range(51, 62):
			for dx in [-4, 4]:
				_px(cx + dx, y, sh_c)
			_px(cx, y, trim_c if y % 2 == 0 else lit_c)

		# 5. Folded cross-legged lotus base (y = 58..74)
		var leg_w := [
			22, 24, 26, 27, 29, 30, 30, 30, 30, 30,
			29, 29, 28, 26, 24, 22, 19,
		]
		for i in leg_w.size():
			var y := 58 + i
			var hw: int = leg_w[i]
			_px(cx - hw, y, out_c)
			_px(cx + hw, y, out_c)
			for dx in range(-hw + 1, hw):
				var adx := absi(dx)
				var col := mid_c
				if y >= 71 or adx >= hw - 2:
					col = sh_c
				elif y <= 63 and adx >= 8 and adx <= hw - 5:
					col = lit_c
				elif (y == 65 or y == 68) and adx < 22 and adx > 6:
					col = sh_c
				_px(cx + dx, y, col)
			# Upper knee seam creases
			if y >= 62 and y <= 69:
				var fdx := 14 + int((y - 62) * 0.4)
				_px(cx - fdx, y, trim_c)
				_px(cx + fdx, y, trim_c)

		# Tucked lotus-pose upturned soles (y = 69..72)
		for side in [-1, 1]:
			var fx: int = cx + int(side) * 9
			for dy in range(0, 4):
				for dx in range(-2, 3):
					var is_e := dy == 0 or dy == 3 or absi(dx) == 2
					_px(fx + dx, 69 + dy, out_c if is_e else skin_sh)

		# Clean robe bottom border resting on lotus dais
		_hline_sym(cx, 74, 22, out_c)

	func _draw_acupoint_jewel(cx: int, cy: int, col: Color, is_dantian: bool, is_active: bool) -> void:
		if is_dantian:
			var gold_core := Color.html("#f2da8c")
			var halo := Color(col.r, col.g, col.b, 0.30)
			for dy in range(-4, 5):
				for dx in range(-4, 5):
					var m := absi(dx) + absi(dy)
					if m == 5 or m == 4:
						_blend_px(cx + dx, cy + dy, halo)
			for dy in range(-3, 4):
				for dx in range(-3, 4):
					var m := absi(dx) + absi(dy)
					if m <= 3:
						_px(cx + dx, cy + dy, col if m >= 2 else gold_core)
			_px(cx, cy, Color(0.95, 1.0, 0.96, 1.0))
			if is_active:
				_draw_reticle(cx, cy, 5, gold_core)
		else:
			var soft := Color(col.r, col.g, col.b, 0.32)
			for d in [Vector2i(-2, 0), Vector2i(2, 0), Vector2i(0, -2), Vector2i(0, 2), Vector2i(-1, -1), Vector2i(1, -1), Vector2i(-1, 1), Vector2i(1, 1)]:
				_blend_px(cx + d.x, cy + d.y, soft)
			for d in [Vector2i(-1, 0), Vector2i(1, 0), Vector2i(0, -1), Vector2i(0, 1)]:
				_px(cx + d.x, cy + d.y, col)
			_px(cx, cy, Color(0.92, 1.0, 0.97, 1.0))
			if is_active:
				_draw_reticle(cx, cy, 4, Color.html("#f2da8c"))

	func _draw_reticle(cx: int, cy: int, r: int, col: Color) -> void:
		for d in [
			Vector2i(-r, -r), Vector2i(-r + 1, -r), Vector2i(-r, -r + 1),
			Vector2i(r, -r), Vector2i(r - 1, -r), Vector2i(r, -r + 1),
			Vector2i(-r, r), Vector2i(-r + 1, r), Vector2i(-r, r - 1),
			Vector2i(r, r), Vector2i(r - 1, r), Vector2i(r, r - 1),
		]:
			_px(cx + d.x, cy + d.y, col)

	func _rebuild_pixel_scroll() -> void:
		_dirty = false
		if _img == null:
			_img = Image.create(PW, PH, false, Image.FORMAT_RGBA8)
		var bg_inner := Color.html("#081116")
		var bg_outer := Color.html("#060b0f")
		var gold := Color.html("#8e7642")
		var gold_hi := Color.html("#bca05e")
		var trim := Color.html("#1f3c42")

		# Radial midnight-jade scroll ground vignette
		for y in PH:
			for x in PW:
				var dx := (float(x) - 44.0) / 48.0
				var dy := (float(y) - 48.0) / 58.0
				var t := clampf(dx * dx + dy * dy, 0.0, 1.0)
				_img.set_pixel(x, y, bg_inner.lerp(bg_outer, t))

		# Scroll frame border & antique inner teal trim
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
		# Chinese huiwen fretwork corner brackets
		_draw_corner_fret(2, 2, 1, 1, gold, gold_hi)
		_draw_corner_fret(PW - 3, 2, -1, 1, gold, gold_hi)
		_draw_corner_fret(2, PH - 3, 1, -1, gold, gold_hi)
		_draw_corner_fret(PW - 3, PH - 3, -1, -1, gold, gold_hi)

		# Subtle dotted Microcosmic Orbit / Bagua halo circles behind torso
		_circle_ring(44, 40, 26, Color(0.08, 0.19, 0.23, 0.85), 2)
		_circle_ring(44, 40, 21, Color(0.11, 0.26, 0.30, 0.90), 3)
		for ang_i in 8:
			var ang := TAU * float(ang_i) / 8.0
			_px(44 + int(round(cos(ang) * 29.0)), 40 + int(round(sin(ang) * 29.0)), Color.html("#285157"))

		# Carved jade lotus meditation dais + shaded seated cultivator
		_draw_lotus_dais()
		_draw_cultivator()

		# Resolve meridian coordinates & draw crisp 1px Bresenham pathways first
		_node_pts.clear()
		for i in meridians.size():
			var m_var = meridians[i]
			if !(m_var is Dictionary):
				continue
			var m: Dictionary = m_var
			var id_s := str(m.get("id", ""))
			var kind_s := str(m.get("kind", ""))
			var cond_s := str(m.get("condition", "healthy"))
			var pt := _node_coord(id_s, kind_s, m)
			_node_pts.append({
				"x": pt.x,
				"y": pt.y,
				"id": id_s,
				"kind": kind_s,
				"name": str(m.get("name", id_s)),
				"condition": cond_s,
			})
			var base_col := _cond_color(cond_s)
			var line_col := Color(base_col.r, base_col.g, base_col.b, 0.58 if cond_s == "healthy" else 0.72)
			var path := _node_path(id_s)
			if path.size() >= 2:
				for pi in range(path.size() - 1):
					_line_px(path[pi].x, path[pi].y, path[pi + 1].x, path[pi + 1].y, line_col, cond_s == "severed")
			elif kind_s != "dantian":
				_line_px(pt.x, pt.y, 44, 54, line_col, cond_s == "severed")

		# Draw acupoint jewels over pathways (dantian drawn last so golden core gleams on top)
		var dantian_idx := -1
		for i in _node_pts.size():
			var np: Dictionary = _node_pts[i]
			if str(np.kind) == "dantian":
				dantian_idx = i
				continue
			_draw_acupoint_jewel(int(np.x), int(np.y), _cond_color(str(np.condition)), false, i == active_idx)
		if dantian_idx >= 0:
			var dn: Dictionary = _node_pts[dantian_idx]
			_draw_acupoint_jewel(int(dn.x), int(dn.y), _cond_color(str(dn.condition)), true, dantian_idx == active_idx)

		if _tex == null:
			_tex = ImageTexture.create_from_image(_img)
		else:
			_tex.update(_img)

	func _draw() -> void:
		var sz := size
		if sz.x < 40.0 or sz.y < 40.0:
			return
		draw_rect(Rect2(Vector2.ZERO, sz), Color.html("#070d11"), true)
		if _dirty or _tex == null:
			_rebuild_pixel_scroll()
		var scale_f := minf(sz.x / float(PW), sz.y / float(PH))
		if scale_f >= 2.0:
			scale_f = floorf(scale_f)
		var dst_sz := Vector2(float(PW) * scale_f, float(PH) * scale_f)
		var dst_pos := (sz - dst_sz) * 0.5
		_last_dst = Rect2(dst_pos.floor(), dst_sz.floor())
		draw_texture_rect(_tex, _last_dst, false)

var ui_theme
var sim: XianluSim
var panel: PanelContainer
var title_lbl: Label
var meridian_chart: MeridianChart
var acupoint_lbl: Label
var trib_bar: ProgressBar
var trib_lbl: Label
var tab_row: HBoxContainer
var right_scroll: ScrollContainer
var right_vbox: VBoxContainer
var feedback_lbl: Label

var active_tab := "qi"
var _tab_buttons: Dictionary = {}
var _last_data: Dictionary = {}
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1, -1)

# Centered Breakthrough / Sect Induction Scene Popup
var scene_panel: PanelContainer
var scene_badge_row: HFlowContainer
var scene_title_lbl: Label
var scene_sub_lbl: Label
var scene_flavor_lbl: Label
var scene_lines_vbox: VBoxContainer


func setup(p_theme, p_sim: XianluSim) -> void:
	ui_theme = p_theme
	sim = p_sim
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)
	z_index = 40
	visible = false
	_build_ui()
	_build_scene_popup()


func _build_ui() -> void:
	panel = ui_theme.make_panel(10, true)
	panel.mouse_filter = Control.MOUSE_FILTER_STOP
	panel.clip_contents = true
	panel.z_index = 40
	add_child(panel)

	var root := VBoxContainer.new()
	root.add_theme_constant_override("separation", 6)
	panel.add_child(root)

	var hdr := HBoxContainer.new()
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.gui_input.connect(_on_hdr_input)
	root.add_child(hdr)

	title_lbl = ui_theme.make_label(14)
	title_lbl.text = ui_theme.with_drag_grip("Cultivation & 14-Meridian Studio")
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	title_lbl.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	hdr.add_child(title_lbl)

	var close_btn: Button = ui_theme.make_button("✕ Close", 11, false)
	close_btn.pressed.connect(func() -> void:
		panel.visible = false
		if !scene_panel.visible:
			visible = false
		closed.emit()
	)
	hdr.add_child(close_btn)

	tab_row = HBoxContainer.new()
	tab_row.add_theme_constant_override("separation", 4)
	root.add_child(tab_row)
	for t in [["qi", "Qi & 14 Meridians"], ["arts", "Scriptures & Arts"], ["alt", "Ti Xiu & Pure Soul"]]:
		var tid: String = t[0]
		var tb: Button = ui_theme.make_button(str(t[1]), 10, tid == active_tab)
		tb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		tb.pressed.connect(func() -> void:
			active_tab = tid
			_update_tabs()
			refresh()
		)
		tab_row.add_child(tb)
		_tab_buttons[tid] = tb

	feedback_lbl = ui_theme.make_label(10)
	feedback_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	feedback_lbl.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
	root.add_child(feedback_lbl)

	var split := HBoxContainer.new()
	split.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_theme_constant_override("separation", 8)
	root.add_child(split)

	var left_col := VBoxContainer.new()
	left_col.size_flags_vertical = Control.SIZE_EXPAND_FILL
	left_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_col.size_flags_stretch_ratio = 0.38
	left_col.add_theme_constant_override("separation", 4)
	split.add_child(left_col)

	meridian_chart = MeridianChart.new()
	meridian_chart.ui_theme_ref = ui_theme
	meridian_chart.size_flags_vertical = Control.SIZE_EXPAND_FILL
	meridian_chart.custom_minimum_size = Vector2(176, 170)
	meridian_chart.acupoint_focused.connect(func(txt: String, cond: String) -> void:
		if acupoint_lbl != null:
			acupoint_lbl.text = txt
			var c := Color(0.45, 0.92, 0.74)
			if cond == "blocked":
				c = Color(0.96, 0.80, 0.36)
			elif cond == "damaged" or cond == "severed":
				c = Color(0.95, 0.48, 0.36)
			elif cond == "idle":
				c = ui_theme.role("ui_text_dim")
			acupoint_lbl.add_theme_color_override("font_color", c)
	)
	left_col.add_child(meridian_chart)

	acupoint_lbl = ui_theme.make_label(10)
	acupoint_lbl.text = "Hover/tap an acupoint · Qi Flow 100%"
	acupoint_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	acupoint_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	acupoint_lbl.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
	left_col.add_child(acupoint_lbl)

	trib_lbl = ui_theme.make_label(10)
	trib_lbl.text = "Tribulation Readiness"
	trib_lbl.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	left_col.add_child(trib_lbl)

	trib_bar = ui_theme.make_bar(Color(0.32, 0.85, 0.72), 10)
	trib_bar.min_value = 0
	trib_bar.max_value = 100
	left_col.add_child(trib_bar)

	var rp: PanelContainer = ui_theme.make_panel(8, false)
	rp.size_flags_vertical = Control.SIZE_EXPAND_FILL
	rp.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rp.size_flags_stretch_ratio = 0.62
	rp.clip_contents = true
	split.add_child(rp)

	right_scroll = ScrollContainer.new()
	right_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(right_scroll)
	rp.add_child(right_scroll)

	right_vbox = VBoxContainer.new()
	right_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_vbox.add_theme_constant_override("separation", 5)
	right_scroll.add_child(right_vbox)

	apply_layout()


func _build_scene_popup() -> void:
	scene_panel = ui_theme.make_panel(14, true)
	scene_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	scene_panel.clip_contents = true
	scene_panel.z_index = 48
	scene_panel.visible = false
	add_child(scene_panel)

	var vb := VBoxContainer.new()
	vb.add_theme_constant_override("separation", 6)
	scene_panel.add_child(vb)

	scene_badge_row = HFlowContainer.new()
	scene_badge_row.add_theme_constant_override("h_separation", 6)
	vb.add_child(scene_badge_row)

	scene_title_lbl = ui_theme.make_label(18)
	scene_title_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	scene_title_lbl.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	vb.add_child(scene_title_lbl)

	scene_sub_lbl = ui_theme.make_label(12)
	scene_sub_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	scene_sub_lbl.add_theme_color_override("font_color", Color(0.55, 0.90, 0.78))
	vb.add_child(scene_sub_lbl)

	scene_flavor_lbl = ui_theme.make_label(11)
	scene_flavor_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	scene_flavor_lbl.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
	vb.add_child(scene_flavor_lbl)

	scene_lines_vbox = VBoxContainer.new()
	scene_lines_vbox.add_theme_constant_override("separation", 3)
	vb.add_child(scene_lines_vbox)

	var ok_btn: Button = ui_theme.make_button("Continue on the Dao", 12, true)
	ok_btn.pressed.connect(func() -> void:
		scene_panel.visible = false
		if !panel.visible:
			visible = false
	)
	vb.add_child(ok_btn)


func show_scene_popup(scene: Dictionary) -> void:
	visible = true
	scene_panel.visible = true
	scene_title_lbl.text = str(scene.get("title", "Breakthrough"))
	scene_sub_lbl.text = str(scene.get("subtitle", ""))
	scene_flavor_lbl.text = str(scene.get("flavor", ""))
	for ch in scene_badge_row.get_children():
		ch.queue_free()
	for btxt in scene.get("badges", []):
		var bl: Label = ui_theme.make_label(10)
		bl.text = "[ %s ]" % str(btxt)
		bl.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
		scene_badge_row.add_child(bl)
	for ch in scene_lines_vbox.get_children():
		ch.queue_free()
	for line in scene.get("lines", []):
		var ll: Label = ui_theme.make_label(11)
		ll.text = "• " + str(line)
		ll.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		ll.add_theme_color_override("font_color", Color(0.75, 0.96, 0.78))
		scene_lines_vbox.add_child(ll)
	var vp := get_viewport_rect().size
	var pw := clampf(vp.x * 0.72, 340.0, 560.0)
	scene_panel.custom_minimum_size = Vector2(pw, 0)
	scene_panel.reset_size()
	scene_panel.position = Vector2((vp.x - pw) * 0.5, maxf(16.0, (vp.y - 260.0) * 0.45))


func _update_tabs() -> void:
	for tid in _tab_buttons.keys():
		var b: Button = _tab_buttons[tid]
		ui_theme.restyle_button(
			b,
			ui_theme.role("ui_background"),
			ui_theme.role("ui_panel"),
			ui_theme.role("ui_highlight"),
			ui_theme.role("ui_text"),
			ui_theme.role("ui_text_dim"),
			tid == active_tab
		)


func _on_hdr_input(ev: InputEvent) -> void:
	if ev is InputEventMouseButton and ev.button_index == MOUSE_BUTTON_LEFT:
		if ev.pressed:
			_dragging = true
			_drag_offset = ev.global_position - panel.position
		else:
			_dragging = false
	elif ev is InputEventMouseMotion and _dragging:
		_custom_pos = ev.global_position - _drag_offset
		apply_layout()


func toggle_open() -> void:
	if panel.visible:
		panel.visible = false
		if !scene_panel.visible:
			visible = false
		closed.emit()
	else:
		open_panel()


func open_panel() -> void:
	visible = true
	panel.visible = true
	apply_layout()
	refresh()


func apply_layout() -> void:
	var vp := get_viewport_rect().size
	if vp.x <= 10.0 or vp.y <= 10.0:
		return
	var w := clampf(vp.x * 0.88, 520.0, 880.0)
	var h := clampf(vp.y * 0.84, 290.0, 600.0)
	w = minf(w, vp.x - 16.0)
	h = minf(h, vp.y - 16.0)
	panel.custom_minimum_size = Vector2(w, h)
	panel.size = Vector2(w, h)
	if _custom_pos.x >= 0.0:
		panel.position = Vector2(
			clampf(_custom_pos.x, 4.0, vp.x - w - 4.0),
			clampf(_custom_pos.y, 4.0, vp.y - h - 4.0)
		)
	else:
		panel.position = Vector2((vp.x - w) * 0.5, (vp.y - h) * 0.5)


func _do_act(act: String, arg_str: String, arg_i: int) -> void:
	if sim == null:
		return
	var raw: String = sim.cultivation_studio_action(act, arg_str, arg_i)
	var parsed = JSON.parse_string(raw)
	if parsed is Dictionary:
		var ok := bool(parsed.get("ok", false))
		feedback_lbl.text = str(parsed.get("message", ""))
		feedback_lbl.add_theme_color_override("font_color", Color(0.55, 0.92, 0.62) if ok else Color(0.95, 0.55, 0.45))
		action_performed.emit(parsed)
		if act == "open_custom_arts" and ok:
			panel.visible = false
			visible = false
			custom_arts_requested.emit()
			return
	refresh()


func refresh() -> void:
	if sim == null or !panel.visible:
		return
	var raw: String = sim.cultivation_studio_json()
	var parsed = JSON.parse_string(raw)
	if !(parsed is Dictionary) or !parsed.get("ok", false):
		return
	_last_data = parsed

	var bg_col: Color = ui_theme.role("ui_background")
	var hi_col: Color = ui_theme.role("ui_highlight")
	ui_theme.set_panel_bg(panel, Color(bg_col.r, bg_col.g, bg_col.b, 0.98), hi_col)
	if title_lbl != null:
		title_lbl.add_theme_color_override("font_color", hi_col)
	if trib_lbl != null:
		trib_lbl.add_theme_color_override("font_color", hi_col)
	_update_tabs()
	meridian_chart.meridians = parsed.get("meridians", [])
	meridian_chart.qi_cap_pct = int(parsed.get("qi_capacity_pct", 100))
	meridian_chart.mark_dirty()
	if acupoint_lbl != null and meridian_chart.active_idx < 0:
		acupoint_lbl.text = "Hover/tap an acupoint · Qi Flow %d%%" % meridian_chart.qi_cap_pct
		acupoint_lbl.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))

	var tread := int(parsed.get("tribulation_readiness", 0))
	trib_bar.value = tread
	trib_lbl.text = "Tribulation Readiness: %d%% (Qi Flow %d%%)" % [tread, int(parsed.get("qi_capacity_pct", 100))]

	for ch in right_vbox.get_children():
		ch.queue_free()

	if active_tab == "qi":
		_build_qi_tab(parsed)
	elif active_tab == "arts":
		_build_arts_tab(parsed)
	else:
		_build_alt_tab(parsed)
	ui_theme.configure_touch_scroll(right_scroll)


func _build_qi_tab(d: Dictionary) -> void:
	var h: Label = ui_theme.make_label(14)
	h.text = str(d.get("stage_label", "Mortal"))
	h.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	right_vbox.add_child(h)

	var sub: Label = ui_theme.make_label(11)
	sub.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	sub.text = "Spirit Root: %s  |  Method: %s" % [str(d.get("spirit_root", "Unknown")), str(d.get("method", "None"))]
	right_vbox.add_child(sub)

	var gc := str(d.get("golden_core", ""))
	if !gc.is_empty():
		var gcl: Label = ui_theme.make_label(11)
		gcl.text = "Golden Core: " + gc
		gcl.add_theme_color_override("font_color", Color(0.96, 0.85, 0.40))
		right_vbox.add_child(gcl)

	var qbar: ProgressBar = ui_theme.make_bar(Color(0.26, 0.82, 0.86), 10)
	qbar.max_value = maxi(1, int(d.get("max_qi", 1)))
	qbar.value = int(d.get("qi", 0))
	right_vbox.add_child(qbar)

	var ql: Label = ui_theme.make_label(10)
	ql.text = "Qi: %d / %d   ·   Stage Progress: %d / %d" % [
		int(d.get("qi", 0)),
		int(d.get("max_qi", 0)),
		int(d.get("progress", 0)),
		int(d.get("progress_required", 1)),
	]
	right_vbox.add_child(ql)

	var mhdr: Label = ui_theme.make_label(11)
	mhdr.text = "Chunked Meditation (auto-stops on hostile or bottleneck):"
	mhdr.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	right_vbox.add_child(mhdr)

	var mrow := HFlowContainer.new()
	mrow.add_theme_constant_override("h_separation", 4)
	mrow.add_theme_constant_override("v_separation", 4)
	for spec in [["1 Turn", 1], ["1 Day", 96], ["7 Days", 672], ["Until Bottleneck", 2500]]:
		var b: Button = ui_theme.make_button(str(spec[0]), 10, false)
		var n := int(spec[1])
		b.pressed.connect(func() -> void: _do_act("meditate_chunk", "", n))
		mrow.add_child(b)
	right_vbox.add_child(mrow)

	if bool(d.get("can_breakthrough", false)):
		var chance := int(d.get("breakthrough_chance", 0))
		var bbtn: Button = ui_theme.make_button("★ Attempt Realm Breakthrough (%d%%)" % chance, 12, true)
		bbtn.pressed.connect(func() -> void: _do_act("breakthrough", "", 0))
		right_vbox.add_child(bbtn)

	var ml: Label = ui_theme.make_label(10)
	ml.text = "Meridian Status Legend: ● Teal=Healthy  ● Gold=Blocked  ● Red=Damaged"
	ml.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	ml.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
	right_vbox.add_child(ml)

	var mlist: Array = d.get("meridians", [])
	for m in mlist:
		if m is Dictionary and str(m.get("condition", "healthy")) != "healthy":
			var il: Label = ui_theme.make_label(10)
			il.text = "• %s: %s" % [str(m.get("name", "")), str(m.get("condition", "")).capitalize()]
			il.add_theme_color_override("font_color", Color(0.95, 0.60, 0.42))
			right_vbox.add_child(il)


func _build_arts_tab(d: Dictionary) -> void:
	var mh: Label = ui_theme.make_label(12)
	mh.text = "Carried Scriptures & Cultivation Manuals"
	mh.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	right_vbox.add_child(mh)

	var manuals: Array = d.get("manuals", [])
	if manuals.is_empty():
		var el: Label = ui_theme.make_label(10)
		el.text = "(No unstudied manuals carried in inventory.)"
		el.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
		right_vbox.add_child(el)
	else:
		for man in manuals:
			if man is Dictionary:
				var sid := str(man.get("sid", 0))
				var b: Button = ui_theme.make_button("Study: " + str(man.get("name", "")), 10, false)
				b.alignment = HORIZONTAL_ALIGNMENT_LEFT
				b.pressed.connect(func() -> void: _do_act("use_manual", sid, 0))
				right_vbox.add_child(b)

	var th: Label = ui_theme.make_label(12)
	th.text = "Slotted Techniques"
	th.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	right_vbox.add_child(th)

	var techs: Array = d.get("techniques", [])
	for t in techs:
		if t is Dictionary:
			var tl: Label = ui_theme.make_label(10)
			tl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			tl.text = "[%d] %s (%d Qi · %s) — %s" % [
				int(t.get("slot", 0)) + 1,
				str(t.get("name", "")),
				int(t.get("qi_cost", 0)),
				str(t.get("mastery", "")),
				str(t.get("description", "")),
			]
			right_vbox.add_child(tl)

	var ca_btn: Button = ui_theme.make_button("Open Custom Dao Art Synthesis ▸", 11, true)
	ca_btn.pressed.connect(func() -> void: _do_act("open_custom_arts", "", 0))
	right_vbox.add_child(ca_btn)


func _build_alt_tab(d: Dictionary) -> void:
	var tx: Dictionary = d.get("tixiu", {})
	var sl: Dictionary = d.get("soul", {})

	var th: Label = ui_theme.make_label(12)
	th.text = "Body Tempering (Ti Xiu): %s" % str(tx.get("realm", "Untempered"))
	th.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	right_vbox.add_child(th)

	var tinfo: Label = ui_theme.make_label(10)
	tinfo.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	tinfo.text = "Crucible %d/%d · Vitality %d/%d · Food/Cores: %d · Blood Bath Cats: %d · CD: %dt" % [
		int(tx.get("crucible", 0)),
		int(tx.get("required", 60)),
		int(tx.get("vitality", 0)),
		int(tx.get("max_vitality", 35)),
		int(tx.get("food_count", 0)),
		int(tx.get("bath_count", 0)),
		int(tx.get("temper_cd", 0)),
	]
	right_vbox.add_child(tinfo)

	var tf := HFlowContainer.new()
	tf.add_theme_constant_override("h_separation", 4)
	tf.add_theme_constant_override("v_separation", 3)
	for pair in [
		["Feast Beast Meat", "FeastBeastMeat"],
		["Boiling Blood Bath", "BoilingYaoBloodBath"],
		["Toggle Shackles", "ToggleWeightedShackles"],
		["Lava Crucible", "LavaCrucible"],
		["Glacier Abyss", "GlacierAbyss"],
		["Titan Gravity", "TitanGravity"],
		["Body Breakthrough", "BreakthroughBodyRealm"],
	]:
		var act_id := str(pair[1])
		var b: Button = ui_theme.make_button(str(pair[0]), 10, act_id == "BreakthroughBodyRealm")
		b.pressed.connect(func() -> void: _do_act("ascension_act", act_id, 0))
		tf.add_child(b)
	right_vbox.add_child(tf)

	var sh: Label = ui_theme.make_label(12)
	sh.text = "Pure Soul Sovereign: Tier %d/6" % int(sl.get("tier", 0))
	sh.add_theme_color_override("font_color", ui_theme.role("ui_highlight"))
	right_vbox.add_child(sh)

	var sinfo: Label = ui_theme.make_label(10)
	sinfo.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	sinfo.text = "Soul EXP %d/%d · Force %d/%d · Incense/Stones: %d · CD: %dt" % [
		int(sl.get("exp", 0)),
		int(sl.get("required", 70)),
		int(sl.get("force", 0)),
		int(sl.get("max_force", 30)),
		int(sl.get("catalyst_count", 0)),
		int(sl.get("refine_cd", 0)),
	]
	right_vbox.add_child(sinfo)

	var sf := HFlowContainer.new()
	sf.add_theme_constant_override("h_separation", 4)
	sf.add_theme_constant_override("v_separation", 3)
	var rsb: Button = ui_theme.make_button("Refine Soul Sense", 10, true)
	rsb.pressed.connect(func() -> void: _do_act("ascension_act", "RefineSoulSense", 0))
	sf.add_child(rsb)
	var apb: Button = ui_theme.make_button("Astral Projection", 10, false)
	apb.pressed.connect(func() -> void: _do_act("ascension_act", "AstralNightProjection", 0))
	sf.add_child(apb)
	right_vbox.add_child(sf)
