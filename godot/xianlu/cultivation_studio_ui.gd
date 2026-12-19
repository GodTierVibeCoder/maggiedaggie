extends Control
class_name CultivationStudioUI
## Unified Split-Pane Three-Paths Cultivation Studio (`v0.5.12`):
##   - Qi & 14 Meridians (88x104 Seated Lotus Daoist Scroll + Chunked Meditation)
##   - Body / Ti Xiu (88x104 Martial Vajra Body-Crucible Scroll + 500kg Shackles + Chunked Training)
##   - Soul & Mind-Sea (88x104 Shihai Astral Yin-Soul Lotus Scroll + Blades + Chunked Contemplation)
##   - Scriptures & Arts (Carried Manuals, Slotted Techniques & Custom Dao Arts)
## Plus Option B Landscape Split-Seal Breakthrough & Sect Induction Ceremony Popup (`z_index = 48`).

signal action_performed(res: Dictionary)
signal custom_arts_requested()
signal closed()

class ThreePathsScroll extends Control:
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
			node_focused.emit("%s %s — %s" % [dot, nm, detail], cond)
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

		var defs: Array = [
			[44, 15, "Martial Crown", 9, false],
			[30, 29, "L. Dragon-Elephant Shoulder", 7, false],
			[58, 29, "R. Dragon-Elephant Shoulder", 7, false],
			[44, 31, "Vajra Chest", 6, false],
			[44, 41, "Heart Blood-Furnace", 4, true],
			[44, 51, "Golden Spine Marrow", 5, false],
			[44, 60, "Iron Viscera", 3, false],
			[33, 71, "L. Bronze Femur", 2, false],
			[55, 71, "R. Bronze Femur", 2, false],
		]
		_node_pts.clear()
		for i in defs.size():
			var d: Array = defs[i]
			var nx: int = int(d[0])
			var ny: int = int(d[1])
			var nm: String = str(d[2])
			var req_t: int = int(d[3])
			var is_heart: bool = bool(d[4])
			var lit_node: bool = tier >= req_t or (tier == 0 and is_heart)
			var cond_s: String = "healthy" if lit_node else "dormant"
			_node_pts.append({
				"x": nx,
				"y": ny,
				"name": nm,
				"condition": cond_s,
				"detail": "Forged (Tier %d+)" % req_t if tier >= req_t else "Unlocks at Body Tier %d/9" % req_t,
			})
			var jcol: Color = (Color.html("#ff7c3b") if is_heart else Color.html("#f2c14e")) if lit_node else Color.html("#594238")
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

		# Orbiting Telekinetic Spirit-Blades (bright for active count, faint phantom slots if 0)
		var blade_slots: Array = [
			[16, 28, 1],
			[72, 28, 1],
			[22, 54, -1],
			[66, 54, -1],
			[11, 41, 1],
			[77, 41, 1],
		]
		var show_count: int = blades if blades > 0 else 2
		for bi in show_count:
			var bs: Array = blade_slots[bi]
			_draw_spirit_blade(int(bs[0]), int(bs[1]), int(bs[2]), blades == 0)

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
		var dst_pos := (sz - dst_sz) * 0.5
		_last_dst = Rect2(dst_pos.floor(), dst_sz.floor())
		draw_texture_rect(_tex, _last_dst, false)


var ui_theme
var sim: XianluSim
var panel: PanelContainer
var title_lbl: Label
var path_scroll: ThreePathsScroll
var node_lbl: Label
var left_bar: ProgressBar
var left_lbl: Label
var tab_row: HBoxContainer
var right_scroll: ScrollContainer
var right_vbox: VBoxContainer
var feedback_panel: PanelContainer
var feedback_lbl: Label

var active_tab := "qi" # "qi" | "body" | "soul" | "arts"
var _tab_buttons: Dictionary = {}
var _last_data: Dictionary = {}
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1, -1)
var _emblem_cache: Dictionary = {}

# Option B — Landscape Split-Seal Plaque Ceremony Popup (`z_index = 48`)
var scene_overlay: CenterContainer
var scene_panel: PanelContainer
var scene_seal_box: PanelContainer
var scene_emblem_rect: TextureRect
var scene_badge_row: VBoxContainer
var scene_title_lbl: Label
var scene_sub_lbl: Label
var scene_flavor_lbl: Label
var scene_stats_grid: GridContainer
var scene_ok_btn: Button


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
	panel.visible = false
	add_child(panel)

	var root := VBoxContainer.new()
	root.add_theme_constant_override("separation", 6)
	panel.add_child(root)

	var hdr := HBoxContainer.new()
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.gui_input.connect(_on_hdr_input)
	root.add_child(hdr)

	title_lbl = ui_theme.make_label(14)
	title_lbl.text = ui_theme.with_drag_grip("Three-Paths Cultivation Studio")
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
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
	for t in [
		["qi", "Qi & 14 Meridians"],
		["body", "Body (Ti Xiu)"],
		["soul", "Soul & Mind-Sea"],
		["arts", "Scriptures & Arts"],
	]:
		var tid: String = str(t[0])
		var tb: Button = ui_theme.make_button(str(t[1]), 10, tid == active_tab)
		tb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		tb.clip_text = true
		tb.pressed.connect(func() -> void:
			active_tab = tid
			_clear_feedback()
			_update_tabs()
			refresh()
		)
		tab_row.add_child(tb)
		_tab_buttons[tid] = tb

	# Physical inline status / error alert bar inside the studio window (replaces floating toast!)
	feedback_panel = ui_theme.make_panel(6, true)
	feedback_panel.visible = false
	root.add_child(feedback_panel)
	feedback_lbl = ui_theme.make_label(10)
	feedback_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	feedback_panel.add_child(feedback_lbl)

	var split := HBoxContainer.new()
	split.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_theme_constant_override("separation", 8)
	root.add_child(split)

	var left_col := VBoxContainer.new()
	left_col.size_flags_vertical = Control.SIZE_EXPAND_FILL
	left_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_col.size_flags_stretch_ratio = 0.36
	left_col.add_theme_constant_override("separation", 4)
	split.add_child(left_col)

	path_scroll = ThreePathsScroll.new()
	path_scroll.ui_theme_ref = ui_theme
	path_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	path_scroll.custom_minimum_size = Vector2(170, 174)
	path_scroll.node_focused.connect(func(txt: String, status_kind: String) -> void:
		if node_lbl != null:
			node_lbl.text = txt
			var c: Color = Color.html("#8da6ad")
			if status_kind == "healthy":
				c = Color.html("#6ee8c2")
			elif status_kind == "blocked":
				c = Color.html("#f2c85b")
			elif status_kind == "damaged" or status_kind == "severed":
				c = Color.html("#f2795e")
			elif status_kind == "dormant":
				c = Color.html("#a3897f")
			node_lbl.add_theme_color_override("font_color", c)
	)
	left_col.add_child(path_scroll)

	node_lbl = ui_theme.make_label(10)
	node_lbl.text = path_scroll.idle_hint()
	node_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	node_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	node_lbl.add_theme_color_override("font_color", Color.html("#8da6ad"))
	left_col.add_child(node_lbl)

	left_lbl = ui_theme.make_label(10)
	left_lbl.text = "Tribulation Readiness"
	left_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	left_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	left_col.add_child(left_lbl)

	left_bar = ui_theme.make_bar(Color.html("#35dbae"), 10)
	left_bar.min_value = 0
	left_bar.max_value = 100
	left_col.add_child(left_bar)

	var rp: PanelContainer = ui_theme.make_panel(8, false)
	rp.size_flags_vertical = Control.SIZE_EXPAND_FILL
	rp.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rp.size_flags_stretch_ratio = 0.64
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
	right_vbox.add_theme_constant_override("separation", 6)
	right_scroll.add_child(right_vbox)

	apply_layout()


func _clear_feedback() -> void:
	if feedback_panel != null:
		feedback_panel.visible = false
	if feedback_lbl != null:
		feedback_lbl.text = ""


func _show_feedback(msg: String, ok: bool) -> void:
	if feedback_panel == null or feedback_lbl == null:
		return
	var trimmed := msg.strip_edges()
	if trimmed.is_empty():
		_clear_feedback()
		return
	feedback_panel.visible = true
	if ok:
		ui_theme.set_panel_bg(feedback_panel, Color.html("#0e201f"), Color.html("#2b6359"))
		feedback_lbl.text = "✓ " + trimmed
		feedback_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8"))
	else:
		ui_theme.set_panel_bg(feedback_panel, Color.html("#2b1514"), Color.html("#eb5e3c"))
		feedback_lbl.text = "⚠ " + trimmed
		feedback_lbl.add_theme_color_override("font_color", Color.html("#ffb4a1"))


func _make_emblem_texture(icon_kind: String) -> ImageTexture:
	var key: String = icon_kind
	if key != "body" and key != "soul" and key != "sect":
		key = "qi"
	if _emblem_cache.has(key):
		return _emblem_cache[key] as ImageTexture

	var size_p := 48
	var img := Image.create(size_p, size_p, false, Image.FORMAT_RGBA8)
	var cx := 24
	var cy := 24

	var bg_c := Color.html("#0a1c22")
	var sub_c := Color.html("#205957")
	var ring_c := Color.html("#35dbae")
	var rim_c := Color.html("#f2da8c")
	var core_c := Color.html("#eafff6")
	if key == "body":
		bg_c = Color.html("#210d09")
		sub_c = Color.html("#7a2614")
		ring_c = Color.html("#eb5e3c")
		rim_c = Color.html("#f2cf7e")
		core_c = Color.html("#fff1cc")
	elif key == "soul":
		bg_c = Color.html("#161029")
		sub_c = Color.html("#3e276b")
		ring_c = Color.html("#a87bf5")
		rim_c = Color.html("#7ce5ff")
		core_c = Color.html("#f6edff")
	elif key == "sect":
		bg_c = Color.html("#0d1e20")
		sub_c = Color.html("#214a44")
		ring_c = Color.html("#caa95c")
		rim_c = Color.html("#f2da8c")
		core_c = Color.html("#ebfff5")

	var set_p := func(x: int, y: int, c: Color) -> void:
		if x >= 0 and x < size_p and y >= 0 and y < size_p:
			img.set_pixel(x, y, c)

	var fill_r := func(x0: int, y0: int, x1: int, y1: int, c: Color) -> void:
		for yy in range(y0, y1 + 1):
			for xx in range(x0, x1 + 1):
				set_p.call(xx, yy, c)

	var draw_ring := func(r: int, c: Color, step_i: int) -> void:
		var n: int = maxi(16, r * 6)
		var i := 0
		while i < n:
			var ang: float = TAU * float(i) / float(n)
			set_p.call(cx + int(round(cos(ang) * float(r))), cy + int(round(sin(ang) * float(r))), c)
			i += step_i

	# Circular medallion bevel
	for y in size_p:
		for x in size_p:
			var d: float = Vector2(float(x - cx), float(y - cy)).length()
			if d <= 22.0:
				if d >= 20.4:
					set_p.call(x, y, rim_c)
				elif d >= 18.8:
					set_p.call(x, y, Color.html("#0c0c10"))
				elif d >= 17.6:
					set_p.call(x, y, ring_c)
				else:
					set_p.call(x, y, sub_c if d < 9.0 else bg_c)
	for i in 8:
		var a: float = TAU * float(i) / 8.0
		set_p.call(cx + int(round(cos(a) * 21.0)), cy + int(round(sin(a) * 21.0)), core_c)

	if key == "qi":
		draw_ring.call(13, Color.html("#35dbae"), 2)
		draw_ring.call(9, Color.html("#f2da8c"), 2)
		var q_petals := [-10, -5, 0, 5, 10]
		for idx in q_petals.size():
			var pc: int = int(q_petals[idx])
			var top: int = 12 if idx == 2 else (16 if (idx == 1 or idx == 3) else 20)
			for y in range(top, 32):
				var hw: int = maxi(1, int(round(1.0 + sin(float(y - top) / float(maxi(1, 31 - top)) * PI) * 3.2)))
				for dx in range(-hw, hw + 1):
					set_p.call(cx + pc + dx, y, Color.html("#eafff6") if y <= top + 2 else (Color.html("#1d695b") if absi(dx) == hw else Color.html("#35dbae")))
		for dy in range(-3, 4):
			for dx in range(-3, 4):
				var m: int = absi(dx) + absi(dy)
				if m <= 3:
					set_p.call(cx + dx, 26 + dy, Color.html("#f2da8c") if m >= 2 else Color.html("#ffffff"))
	elif key == "body":
		for i in 16:
			var a: float = TAU * float(i) / 16.0
			var ray_c: Color = Color.html("#f2cf7e") if i % 2 == 0 else Color.html("#eb5e3c")
			for s in range(9, 16):
				set_p.call(cx + int(round(cos(a) * float(s))), cy + int(round(sin(a) * float(s))), ray_c)
		fill_r.call(20, 28, 28, 36, Color.html("#140806"))
		fill_r.call(21, 28, 27, 35, Color.html("#8c3c26"))
		fill_r.call(22, 29, 25, 34, Color.html("#c46437"))
		fill_r.call(21, 32, 27, 32, Color.html("#f2cf7e"))
		fill_r.call(16, 16, 32, 28, Color.html("#140806"))
		fill_r.call(17, 17, 31, 27, Color.html("#c46437"))
		fill_r.call(18, 18, 29, 23, Color.html("#f2cf7e"))
		for kx_v in [19, 22, 25, 28]:
			var kx: int = int(kx_v)
			fill_r.call(kx, 17, kx + 1, 21, Color.html("#fff1cc"))
			set_p.call(kx + 2, 18, Color.html("#7a2614"))
			set_p.call(kx + 2, 21, Color.html("#7a2614"))
		fill_r.call(18, 24, 27, 26, Color.html("#eb5e3c"))
		fill_r.call(19, 24, 26, 24, Color.html("#fff1cc"))
	elif key == "soul":
		draw_ring.call(11, Color.html("#7ce5ff"), 2)
		for y in range(9, 32):
			var w: int = maxi(0, y - 9) if y < 13 else 2
			for dx in range(-w, w + 1):
				set_p.call(cx + dx, y, Color.html("#ffffff") if dx == 0 else Color.html("#7ce5ff"))
		fill_r.call(17, 27, 31, 27, Color.html("#f2da8c"))
		fill_r.call(18, 26, 30, 26, Color.html("#caa95c"))
		fill_r.call(23, 28, 25, 32, Color.html("#a87bf5"))
		var s_petals := [-8, -4, 0, 4, 8]
		for idx in s_petals.size():
			var pc: int = int(s_petals[idx])
			var top: int = 29 if idx == 2 else 31
			for y in range(top, 38):
				var hw: int = maxi(1, int(round(1.0 + sin(float(y - top) / float(maxi(1, 37 - top)) * PI) * 2.5)))
				for dx in range(-hw, hw + 1):
					set_p.call(cx + pc + dx, y, Color.html("#f6edff") if y <= top + 1 else Color.html("#a87bf5"))
	else:
		# Sect mountain-gate crest
		for y in range(15, 34):
			var hw: int = maxi(1, int((y - 14) * 0.72))
			fill_r.call(cx - hw, y, cx + hw, y, Color.html("#214a44") if y > 22 else Color.html("#3b736d"))
		fill_r.call(15, 22, 33, 23, Color.html("#f2da8c"))
		fill_r.call(17, 24, 31, 24, Color.html("#caa95c"))
		fill_r.call(18, 25, 19, 34, Color.html("#a8382c"))
		fill_r.call(29, 25, 30, 34, Color.html("#a8382c"))
		fill_r.call(22, 29, 26, 34, Color.html("#0a1417"))
		fill_r.call(21, 18, 27, 20, Color.html("#f2da8c"))

	var tex := ImageTexture.create_from_image(img)
	_emblem_cache[key] = tex
	return tex


func _build_scene_popup() -> void:
	# Option B: Landscape Split-Seal Plaque Ceremony Modal (compact vertically for desktop & mobile 800x360)
	scene_overlay = CenterContainer.new()
	scene_overlay.set_anchors_preset(Control.PRESET_FULL_RECT)
	scene_overlay.mouse_filter = Control.MOUSE_FILTER_IGNORE
	scene_overlay.z_index = 48
	scene_overlay.visible = false
	add_child(scene_overlay)

	scene_panel = ui_theme.make_panel(12, true)
	scene_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	scene_panel.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	scene_panel.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	scene_panel.z_index = 48
	scene_panel.visible = false
	scene_overlay.add_child(scene_panel)

	var hbox := HBoxContainer.new()
	hbox.add_theme_constant_override("separation", 12)
	scene_panel.add_child(hbox)

	# Left Seal Column
	scene_seal_box = ui_theme.make_panel(10, true)
	scene_seal_box.custom_minimum_size = Vector2(142, 0)
	scene_seal_box.size_flags_vertical = Control.SIZE_EXPAND_FILL
	hbox.add_child(scene_seal_box)

	var seal_vb := VBoxContainer.new()
	seal_vb.alignment = BoxContainer.ALIGNMENT_CENTER
	seal_vb.add_theme_constant_override("separation", 8)
	scene_seal_box.add_child(seal_vb)

	scene_emblem_rect = TextureRect.new()
	scene_emblem_rect.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	scene_emblem_rect.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	scene_emblem_rect.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	scene_emblem_rect.custom_minimum_size = Vector2(92, 92)
	scene_emblem_rect.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	seal_vb.add_child(scene_emblem_rect)

	scene_badge_row = VBoxContainer.new()
	scene_badge_row.alignment = BoxContainer.ALIGNMENT_CENTER
	scene_badge_row.add_theme_constant_override("separation", 4)
	seal_vb.add_child(scene_badge_row)

	# Right Ledger Column
	var vb := VBoxContainer.new()
	vb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	vb.alignment = BoxContainer.ALIGNMENT_CENTER
	vb.add_theme_constant_override("separation", 6)
	hbox.add_child(vb)

	scene_title_lbl = ui_theme.make_label(16)
	scene_title_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	vb.add_child(scene_title_lbl)

	scene_sub_lbl = ui_theme.make_label(11)
	scene_sub_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	vb.add_child(scene_sub_lbl)

	scene_flavor_lbl = ui_theme.make_label(10)
	scene_flavor_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	vb.add_child(scene_flavor_lbl)

	scene_stats_grid = GridContainer.new()
	scene_stats_grid.columns = 2
	scene_stats_grid.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scene_stats_grid.add_theme_constant_override("h_separation", 6)
	scene_stats_grid.add_theme_constant_override("v_separation", 5)
	vb.add_child(scene_stats_grid)

	scene_ok_btn = ui_theme.make_button("★ Continue on the Dao", 11, true)
	scene_ok_btn.pressed.connect(func() -> void:
		scene_panel.visible = false
		scene_overlay.visible = false
		if !panel.visible:
			visible = false
	)
	vb.add_child(scene_ok_btn)


func _infer_scene_icon(scene: Dictionary) -> String:
	var raw_icon: String = str(scene.get("icon", "")).to_lower()
	if raw_icon in ["qi", "body", "soul", "sect"]:
		return raw_icon
	var low_title: String = str(scene.get("title", "")).to_lower()
	var low_kind: String = str(scene.get("kind", "")).to_lower()
	if low_kind == "sect_induction":
		return "sect"
	if low_title.contains("soul") or low_title.contains("divine sense"):
		return "soul"
	if low_title.contains("body forged") or low_title.contains("ti xiu") or low_title.contains("marrow"):
		return "body"
	return "qi"


func show_scene_popup(scene: Dictionary) -> void:
	visible = true
	scene_overlay.visible = true
	scene_panel.visible = true
	scene_overlay.move_to_front()

	var icon_kind: String = _infer_scene_icon(scene)
	var accent: Color = Color.html("#35dbae")
	if icon_kind == "body":
		accent = Color.html("#eb5e3c")
	elif icon_kind == "soul":
		accent = Color.html("#a87bf5")
	elif icon_kind == "sect":
		accent = Color.html("#caa95c")

	# Explicit post-palette styling so magenta fallback can never occur
	ui_theme.set_panel_bg(scene_panel, Color.html("#0a151b"), Color.html("#caa95c"))
	ui_theme.set_panel_bg(scene_seal_box, Color.html("#071015"), Color.html("#2a4852"))
	scene_emblem_rect.texture = _make_emblem_texture(icon_kind)

	scene_title_lbl.text = str(scene.get("title", "Breakthrough"))
	scene_title_lbl.add_theme_color_override("font_color", Color.html("#f2da8c"))
	scene_sub_lbl.text = str(scene.get("subtitle", ""))
	scene_sub_lbl.add_theme_color_override("font_color", accent)
	scene_flavor_lbl.text = "“%s”" % str(scene.get("flavor", ""))
	scene_flavor_lbl.add_theme_color_override("font_color", Color.html("#b8cdd3"))
	ui_theme.restyle_button(
		scene_ok_btn,
		Color.html("#0a151b"),
		Color.html("#21362e"),
		Color.html("#caa95c"),
		Color.html("#f2da8c"),
		Color.html("#8da6ad"),
		true,
		11
	)

	for ch in scene_badge_row.get_children():
		scene_badge_row.remove_child(ch)
		ch.queue_free()
	var badges: Array = scene.get("badges", [])
	for btxt_v in badges:
		var chip := PanelContainer.new()
		chip.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
		var sb := StyleBoxFlat.new()
		sb.bg_color = Color.html("#16282e")
		sb.border_color = accent
		sb.set_border_width_all(1)
		sb.set_corner_radius_all(8)
		sb.content_margin_left = 8
		sb.content_margin_right = 8
		sb.content_margin_top = 2
		sb.content_margin_bottom = 2
		chip.add_theme_stylebox_override("panel", sb)
		var bl: Label = ui_theme.make_label(9)
		bl.text = str(btxt_v)
		bl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		bl.autowrap_mode = TextServer.AUTOWRAP_OFF
		bl.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
		bl.add_theme_color_override("font_color", Color.html("#f2da8c"))
		chip.add_child(bl)
		scene_badge_row.add_child(chip)

	for ch in scene_stats_grid.get_children():
		scene_stats_grid.remove_child(ch)
		ch.queue_free()
	var lines: Array = scene.get("lines", [])
	for line_v in lines:
		var raw_line: String = str(line_v)
		var card := PanelContainer.new()
		card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		var csb := StyleBoxFlat.new()
		csb.bg_color = Color.html("#0e1d24")
		csb.border_color = Color.html("#264550")
		csb.set_border_width_all(1)
		csb.set_corner_radius_all(5)
		csb.content_margin_left = 7
		csb.content_margin_right = 7
		csb.content_margin_top = 4
		csb.content_margin_bottom = 4
		card.add_theme_stylebox_override("panel", csb)
		var cvb := VBoxContainer.new()
		cvb.add_theme_constant_override("separation", 1)
		card.add_child(cvb)
		var colon_idx := raw_line.find(":")
		if colon_idx > 0 and colon_idx < 28:
			var kl: Label = ui_theme.make_label(9)
			kl.text = raw_line.substr(0, colon_idx).strip_edges()
			kl.autowrap_mode = TextServer.AUTOWRAP_OFF
			kl.add_theme_color_override("font_color", Color.html("#8da6ad"))
			cvb.add_child(kl)
			var vl: Label = ui_theme.make_label(10)
			vl.text = raw_line.substr(colon_idx + 1).strip_edges()
			vl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			vl.add_theme_color_override("font_color", Color.html("#eef6f8"))
			cvb.add_child(vl)
		else:
			var ll: Label = ui_theme.make_label(10)
			ll.text = raw_line
			ll.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			ll.add_theme_color_override("font_color", Color.html("#cfe2e6"))
			cvb.add_child(ll)
		scene_stats_grid.add_child(card)

	var vp: Vector2 = get_viewport_rect().size
	scene_overlay.anchor_left = 0.0
	scene_overlay.anchor_top = 0.0
	scene_overlay.anchor_right = 1.0
	scene_overlay.anchor_bottom = 1.0
	scene_overlay.offset_left = 0.0
	scene_overlay.offset_top = 0.0
	scene_overlay.offset_right = 0.0
	scene_overlay.offset_bottom = 0.0
	scene_overlay.size = vp
	var pw: float = clampf(vp.x * 0.78, 380.0, 560.0)
	scene_panel.custom_minimum_size = Vector2(pw, 0)
	scene_panel.size = Vector2.ZERO
	scene_panel.reset_size()


func _update_tabs() -> void:
	var bg_col: Color = ui_theme.role("ui_background")
	var pan_col: Color = ui_theme.role("ui_panel")
	var hi_col: Color = ui_theme.role("ui_highlight")
	var txt_col: Color = ui_theme.role("ui_text")
	var dim_col: Color = ui_theme.role("ui_text_dim")
	for tid_v in _tab_buttons.keys():
		var tid: String = str(tid_v)
		var b: Button = _tab_buttons[tid] as Button
		ui_theme.restyle_button(b, bg_col, pan_col, hi_col, txt_col, dim_col, tid == active_tab)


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


func open_tab(tab_id: String) -> void:
	if tab_id in ["qi", "body", "soul", "arts"]:
		active_tab = tab_id
	_clear_feedback()
	visible = true
	panel.visible = true
	apply_layout()
	_update_tabs()
	refresh()


func apply_layout() -> void:
	var vp: Vector2 = get_viewport_rect().size
	if vp.x <= 10.0 or vp.y <= 10.0:
		return
	if scene_overlay != null:
		scene_overlay.size = vp
	var w: float = clampf(vp.x * 0.90, 520.0, 900.0)
	var h: float = clampf(vp.y * 0.85, 290.0, 610.0)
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
		var ok: bool = bool(parsed.get("ok", false))
		var msg: String = str(parsed.get("message", ""))
		_show_feedback(msg, ok)
		action_performed.emit(parsed)
		if act == "open_custom_arts" and ok:
			panel.visible = false
			visible = false
			custom_arts_requested.emit()
			return
	refresh()


func _set_bar_color(bar: ProgressBar, col: Color) -> void:
	var fill_sb := bar.get_theme_stylebox("fill") as StyleBoxFlat
	if fill_sb != null:
		fill_sb.bg_color = col


func refresh() -> void:
	if sim == null or !panel.visible:
		return
	var raw: String = sim.cultivation_studio_json()
	var parsed = JSON.parse_string(raw)
	if !(parsed is Dictionary) or !bool(parsed.get("ok", false)):
		return
	_last_data = parsed

	var bg_col: Color = ui_theme.role("ui_background")
	var hi_col: Color = ui_theme.role("ui_highlight")
	ui_theme.set_panel_bg(panel, Color(bg_col.r, bg_col.g, bg_col.b, 0.98), hi_col)
	if title_lbl != null:
		title_lbl.add_theme_color_override("font_color", hi_col)
	_update_tabs()

	var target_mode: String = "body" if active_tab == "body" else ("soul" if active_tab == "soul" else "qi")
	if path_scroll.path_mode != target_mode:
		path_scroll.path_mode = target_mode
		path_scroll.active_idx = -1
	path_scroll.meridians = parsed.get("meridians", [])
	path_scroll.qi_cap_pct = int(parsed.get("qi_capacity_pct", 100))
	path_scroll.body_data = parsed.get("tixiu", {})
	path_scroll.soul_data = parsed.get("soul", {})
	path_scroll.heart_demon = int(parsed.get("heart_demon", 0))
	path_scroll.is_xinmo = bool(parsed.get("is_xinmo", false))
	path_scroll.mark_dirty()
	if node_lbl != null and path_scroll.active_idx < 0:
		node_lbl.text = path_scroll.idle_hint()
		node_lbl.add_theme_color_override("font_color", Color.html("#8da6ad"))

	# Update bottom-left path-specific gauge
	if target_mode == "body":
		var tx: Dictionary = parsed.get("tixiu", {})
		var cp: int = int(tx.get("crucible", 0))
		var req: int = int(tx.get("required", 60))
		var bt: int = int(tx.get("tier", 0))
		left_bar.max_value = maxi(1, req if req > 0 else 1)
		left_bar.value = req if req == 0 else mini(cp, req)
		_set_bar_color(left_bar, Color.html("#eb5e3c"))
		left_lbl.text = "Crucible Progress: %d / %d · Tier %d/9" % [cp, req, bt] if req > 0 else "Peak Body God (Tier 9/9)"
		left_lbl.add_theme_color_override("font_color", Color.html("#f2cf7e"))
	elif target_mode == "soul":
		var sl: Dictionary = parsed.get("soul", {})
		var se: int = int(sl.get("exp", 0))
		var sreq: int = int(sl.get("required", 70))
		var st: int = int(sl.get("tier", 0))
		left_bar.max_value = maxi(1, sreq if sreq > 0 else 1)
		left_bar.value = sreq if sreq == 0 else mini(se, sreq)
		_set_bar_color(left_bar, Color.html("#a87bf5"))
		left_lbl.text = "Soul Sovereign EXP: %d / %d · Tier %d/6" % [se, sreq, st] if sreq > 0 else "Peak Soul Sovereign (6/6)"
		left_lbl.add_theme_color_override("font_color", Color.html("#dec8ff"))
	else:
		var tread: int = int(parsed.get("tribulation_readiness", 0))
		left_bar.max_value = 100
		left_bar.value = tread
		_set_bar_color(left_bar, Color.html("#35dbae"))
		left_lbl.text = "Tribulation Readiness: %d%% (Qi Flow %d%%)" % [tread, int(parsed.get("qi_capacity_pct", 100))]
		left_lbl.add_theme_color_override("font_color", hi_col)

	for ch in right_vbox.get_children():
		ch.queue_free()

	if active_tab == "qi":
		_build_qi_tab(parsed)
	elif active_tab == "body":
		_build_body_tab(parsed)
	elif active_tab == "soul":
		_build_soul_tab(parsed)
	else:
		_build_arts_tab(parsed)
	ui_theme.configure_touch_scroll(right_scroll)


func _build_qi_tab(d: Dictionary) -> void:
	var h: Label = ui_theme.make_label(14)
	h.text = str(d.get("stage_label", "Mortal"))
	h.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(h)

	var sub: Label = ui_theme.make_label(11)
	sub.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	sub.text = "Spirit Root: %s  |  Method: %s" % [str(d.get("spirit_root", "Unknown")), str(d.get("method", "None"))]
	right_vbox.add_child(sub)

	var gc: String = str(d.get("golden_core", ""))
	if !gc.is_empty():
		var gcl: Label = ui_theme.make_label(11)
		gcl.text = "Golden Core: " + gc
		gcl.add_theme_color_override("font_color", Color.html("#f2d566"))
		right_vbox.add_child(gcl)

	var qbar: ProgressBar = ui_theme.make_bar(Color.html("#26d1db"), 9)
	qbar.max_value = maxi(1, int(d.get("max_qi", 1)))
	qbar.value = int(d.get("qi", 0))
	right_vbox.add_child(qbar)

	var ql: Label = ui_theme.make_label(10)
	ql.text = "Qi Pool: %d / %d" % [int(d.get("qi", 0)), int(d.get("max_qi", 0))]
	right_vbox.add_child(ql)

	var prog: int = int(d.get("progress", 0))
	var preq: int = maxi(1, int(d.get("progress_required", 1)))
	var pbar: ProgressBar = ui_theme.make_bar(Color.html("#35dbae"), 10)
	pbar.max_value = preq
	pbar.value = mini(prog, preq)
	right_vbox.add_child(pbar)

	var pl: Label = ui_theme.make_label(10)
	pl.text = "Stage Progress: %d / %d" % [prog, preq]
	pl.add_theme_color_override("font_color", Color.html("#8cdcd2"))
	right_vbox.add_child(pl)

	var mhdr: Label = ui_theme.make_label(11)
	mhdr.text = "Chunked Qi Meditation (auto-stops on hostile or bottleneck):"
	mhdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(mhdr)

	var mrow := HFlowContainer.new()
	mrow.add_theme_constant_override("h_separation", 4)
	mrow.add_theme_constant_override("v_separation", 4)
	for spec in [["1 Turn", 1], ["1 Day", 96], ["7 Days", 672], ["Until Bottleneck", 2500]]:
		var b: Button = ui_theme.make_button(str(spec[0]), 10, false)
		var n: int = int(spec[1])
		b.pressed.connect(func() -> void: _do_act("meditate_chunk", "", n))
		mrow.add_child(b)
	right_vbox.add_child(mrow)

	if bool(d.get("can_breakthrough", false)):
		var chance: int = int(d.get("breakthrough_chance", 0))
		var bbtn: Button = ui_theme.make_button("★ Attempt Realm Breakthrough (%d%%)" % chance, 12, true)
		bbtn.pressed.connect(func() -> void: _do_act("breakthrough", "", 0))
		right_vbox.add_child(bbtn)
	else:
		var blocked_why: String = str(d.get("breakthrough_blocked", ""))
		if !blocked_why.is_empty():
			var bwl: Label = ui_theme.make_label(10)
			bwl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			bwl.text = "Breakthrough: " + blocked_why
			bwl.add_theme_color_override("font_color", Color.html("#8da6ad"))
			right_vbox.add_child(bwl)

	var ml: Label = ui_theme.make_label(10)
	ml.text = "Meridian Legend: ● Teal=Healthy  ◆ Gold=Blocked  ✖ Red=Damaged"
	ml.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	ml.add_theme_color_override("font_color", Color.html("#8da6ad"))
	right_vbox.add_child(ml)

	var mlist: Array = d.get("meridians", [])
	for m_v in mlist:
		if m_v is Dictionary:
			var m: Dictionary = m_v
			if str(m.get("condition", "healthy")) != "healthy":
				var il: Label = ui_theme.make_label(10)
				il.text = "• %s: %s" % [str(m.get("name", "")), str(m.get("condition", "")).capitalize()]
				il.add_theme_color_override("font_color", Color.html("#f2996a"))
				right_vbox.add_child(il)


func _build_body_tab(d: Dictionary) -> void:
	var tx: Dictionary = d.get("tixiu", {})
	var tier: int = int(tx.get("tier", 0))
	var cp: int = int(tx.get("crucible", 0))
	var req: int = int(tx.get("required", 60))
	var vit: int = int(tx.get("vitality", 0))
	var max_vit: int = maxi(1, int(tx.get("max_vitality", 35)))
	var shackles: bool = bool(tx.get("shackles", false))
	var burst: int = int(tx.get("burst_turns", 0))

	var h: Label = ui_theme.make_label(14)
	h.text = "Body Tempering (Ti Xiu): %s" % str(tx.get("realm", "Untempered"))
	h.add_theme_color_override("font_color", Color.html("#f2cf7e"))
	right_vbox.add_child(h)

	var c_bar: ProgressBar = ui_theme.make_bar(Color.html("#eb5e3c"), 10)
	c_bar.max_value = maxi(1, req if req > 0 else 1)
	c_bar.value = req if req == 0 else mini(cp, req)
	right_vbox.add_child(c_bar)

	var cl: Label = ui_theme.make_label(10)
	cl.text = "Crucible: %d / %d  ·  Blood-Vitality: %d / %d" % [cp, req, vit, max_vit]
	cl.add_theme_color_override("font_color", Color.html("#f0a888"))
	right_vbox.add_child(cl)

	var v_bar: ProgressBar = ui_theme.make_bar(Color.html("#c93c24"), 8)
	v_bar.max_value = max_vit
	v_bar.value = mini(vit, max_vit)
	right_vbox.add_child(v_bar)

	var meta: Label = ui_theme.make_label(10)
	meta.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	meta.text = "Beast Food/Cores: %d · Blood-Bath Catalysts: %d · Crucible CD: %dt%s%s" % [
		int(tx.get("food_count", 0)),
		int(tx.get("bath_count", 0)),
		int(tx.get("temper_cd", 0)),
		" · 500kg Shackles ON" if shackles else "",
		" · Kinetic Burst %dt" % burst if burst > 0 else "",
	]
	meta.add_theme_color_override("font_color", Color.html("#a7bcc2"))
	right_vbox.add_child(meta)

	var bhdr: Label = ui_theme.make_label(11)
	bhdr.text = "Body Stance Cultivation (+bonus w/ Shackles or Forge/Bath):"
	bhdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(bhdr)

	var brow := HFlowContainer.new()
	brow.add_theme_constant_override("h_separation", 4)
	brow.add_theme_constant_override("v_separation", 4)
	for spec in [["1 Turn", 1], ["1 Day", 96], ["7 Days", 672], ["Until Bottleneck", 2500]]:
		var b: Button = ui_theme.make_button(str(spec[0]), 10, false)
		var n: int = int(spec[1])
		b.pressed.connect(func() -> void: _do_act("cultivate_body_chunk", "", n))
		brow.add_child(b)
	right_vbox.add_child(brow)

	var rhdr: Label = ui_theme.make_label(11)
	rhdr.text = "Tempering Rituals & Primordial Crucibles:"
	rhdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(rhdr)

	var tf := HFlowContainer.new()
	tf.add_theme_constant_override("h_separation", 4)
	tf.add_theme_constant_override("v_separation", 4)
	var sh_lbl: String = "Unlatch Shackles" if shackles else "Lock 500kg Shackles"
	for pair in [
		["Feast Beast Meat", "FeastBeastMeat"],
		["Boiling Blood Bath", "BoilingYaoBloodBath"],
		[sh_lbl, "ToggleWeightedShackles"],
		["Lava Crucible", "LavaCrucible"],
		["Glacier Abyss", "GlacierAbyss"],
		["Titan Gravity", "TitanGravity"],
	]:
		var act_id: String = str(pair[1])
		var b: Button = ui_theme.make_button(str(pair[0]), 10, act_id == "ToggleWeightedShackles" and shackles)
		b.pressed.connect(func() -> void: _do_act("ascension_act", act_id, 0))
		tf.add_child(b)
	right_vbox.add_child(tf)

	if tier < 9:
		var can_bt: bool = bool(tx.get("can_breakthrough", false))
		var bbtn: Button = ui_theme.make_button("★ Body Realm Breakthrough (%d/%d)" % [cp, req], 11, can_bt)
		bbtn.pressed.connect(func() -> void: _do_act("ascension_act", "BreakthroughBodyRealm", 0))
		right_vbox.add_child(bbtn)

	if bool(tx.get("can_punch_thunder", false)):
		var pbtn: Button = ui_theme.make_button("⚡ Punch Ascension Sky-Thunder!", 11, true)
		pbtn.pressed.connect(func() -> void: _do_act("ascension_act", "PunchAscensionThunder", 0))
		right_vbox.add_child(pbtn)


func _build_soul_tab(d: Dictionary) -> void:
	var sl: Dictionary = d.get("soul", {})
	var xm: Dictionary = d.get("xinmo", {})
	var tier: int = int(sl.get("tier", 0))
	var exp_v: int = int(sl.get("exp", 0))
	var req: int = int(sl.get("required", 70))
	var force_v: int = int(sl.get("force", 0))
	var max_f: int = maxi(1, int(sl.get("max_force", 30)))
	var blades: int = int(sl.get("blades", 0))
	var sanity: int = int(d.get("sanity", 100))
	var hd: int = int(d.get("heart_demon", 0))
	var is_xm: bool = bool(d.get("is_xinmo", false))
	var in_ms: bool = bool(xm.get("in_mind_sea", false))

	var h: Label = ui_theme.make_label(14)
	h.text = "Pure Soul Sovereign: Tier %d / 6" % tier
	h.add_theme_color_override("font_color", Color.html("#dec8ff"))
	right_vbox.add_child(h)

	var e_bar: ProgressBar = ui_theme.make_bar(Color.html("#a87bf5"), 10)
	e_bar.max_value = maxi(1, req if req > 0 else 1)
	e_bar.value = req if req == 0 else mini(exp_v, req)
	right_vbox.add_child(e_bar)

	var el: Label = ui_theme.make_label(10)
	el.text = "Soul EXP: %d / %d  ·  Soul-Force: %d / %d" % [exp_v, req, force_v, max_f]
	el.add_theme_color_override("font_color", Color.html("#b9dfff"))
	right_vbox.add_child(el)

	var f_bar: ProgressBar = ui_theme.make_bar(Color.html("#5bd2eb"), 8)
	f_bar.max_value = max_f
	f_bar.value = mini(force_v, max_f)
	right_vbox.add_child(f_bar)

	var meta: Label = ui_theme.make_label(10)
	meta.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	meta.text = "Sanity: %d%% · Incense/Stones: %d · Blades: %d · Refine CD: %dt · Heart Demon: %d" % [
		sanity,
		int(sl.get("catalyst_count", 0)),
		blades,
		int(sl.get("refine_cd", 0)),
		hd,
	]
	meta.add_theme_color_override("font_color", Color.html("#a7bcc2"))
	right_vbox.add_child(meta)

	var shdr: Label = ui_theme.make_label(11)
	shdr.text = "Soul Contemplation (+bonus at Sanctum/Spirit Vein):"
	shdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(shdr)

	var srow := HFlowContainer.new()
	srow.add_theme_constant_override("h_separation", 4)
	srow.add_theme_constant_override("v_separation", 4)
	for spec in [["1 Turn", 1], ["1 Day", 96], ["7 Days", 672], ["Until Bottleneck", 2500]]:
		var b: Button = ui_theme.make_button(str(spec[0]), 10, false)
		var n: int = int(spec[1])
		b.pressed.connect(func() -> void: _do_act("cultivate_soul_chunk", "", n))
		srow.add_child(b)
	right_vbox.add_child(srow)

	if tier < 6 and bool(sl.get("can_breakthrough", false)):
		var bts: Button = ui_theme.make_button("★ Soul Sovereign Breakthrough (%d/%d)" % [exp_v, req], 11, true)
		bts.pressed.connect(func() -> void: _do_act("ascension_act", "BreakthroughSoulTier", 0))
		right_vbox.add_child(bts)

	var ahdr: Label = ui_theme.make_label(11)
	ahdr.text = "Divine-Sense & Mind-Sea Arts:"
	ahdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(ahdr)

	var sf := HFlowContainer.new()
	sf.add_theme_constant_override("h_separation", 4)
	sf.add_theme_constant_override("v_separation", 4)
	for pair in [
		["Refine Soul Sense", "RefineSoulSense"],
		["Astral Projection", "AstralNightProjection"],
		["Illusion Domain", "CastIllusionDomain"],
		["Telekinetic Blades", "FormTelekineticBladeArray"],
		["Conquer / Exit Mind-Sea" if in_ms else "Enter Mind-Sea Arena", "ConquerOrExitMindSea" if in_ms else "EnterMindSea"],
	]:
		var act_id: String = str(pair[1])
		var b: Button = ui_theme.make_button(str(pair[0]), 10, act_id == "RefineSoulSense" or in_ms and act_id == "ConquerOrExitMindSea")
		b.pressed.connect(func() -> void: _do_act("ascension_act", act_id, 0))
		sf.add_child(b)
	right_vbox.add_child(sf)

	if is_xm or in_ms or hd >= 25:
		var xhdr: Label = ui_theme.make_label(11)
		xhdr.text = "Heart-Demon (Xinmo) · Host: %s · Erosion %d%% · Seeds %d/5" % [
			str(xm.get("host_name", "Unknown")),
			int(xm.get("erosion", 0)),
			int(xm.get("demon_seeds", 0)),
		]
		xhdr.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		xhdr.add_theme_color_override("font_color", Color.html("#ff8da1"))
		right_vbox.add_child(xhdr)

		var xf := HFlowContainer.new()
		xf.add_theme_constant_override("h_separation", 4)
		xf.add_theme_constant_override("v_separation", 4)
		for pair in [
			["Whisper Host Flaw", "WhisperHostFlaw"],
			["Maintain Masquerade", "MaintainMasquerade"],
			["Plant Demon-Seed", "PlantDemonSeed"],
			["Body-Hop Seed", "BodyHopDemonSeed"],
		]:
			var act_id: String = str(pair[1])
			var b: Button = ui_theme.make_button(str(pair[0]), 10, false)
			b.pressed.connect(func() -> void: _do_act("ascension_act", act_id, 0))
			xf.add_child(b)
		right_vbox.add_child(xf)


func _build_arts_tab(d: Dictionary) -> void:
	var mh: Label = ui_theme.make_label(12)
	mh.text = "Carried Scriptures & Cultivation Manuals"
	mh.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(mh)

	var manuals: Array = d.get("manuals", [])
	if manuals.is_empty():
		var el: Label = ui_theme.make_label(10)
		el.text = "(No unstudied manuals carried in inventory.)"
		el.add_theme_color_override("font_color", Color.html("#8da6ad"))
		right_vbox.add_child(el)
	else:
		for man_v in manuals:
			if man_v is Dictionary:
				var man: Dictionary = man_v
				var sid: String = str(man.get("sid", 0))
				var b: Button = ui_theme.make_button("Study: " + str(man.get("name", "")), 10, false)
				b.alignment = HORIZONTAL_ALIGNMENT_LEFT
				b.pressed.connect(func() -> void: _do_act("use_manual", sid, 0))
				right_vbox.add_child(b)

	var th: Label = ui_theme.make_label(12)
	th.text = "Slotted Techniques"
	th.add_theme_color_override("font_color", Color.html("#f2da8c"))
	right_vbox.add_child(th)

	var techs: Array = d.get("techniques", [])
	for t_v in techs:
		if t_v is Dictionary:
			var t: Dictionary = t_v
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
