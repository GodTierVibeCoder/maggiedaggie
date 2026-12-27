extends Control
class_name HeavenPixelMapCanvas

signal landmark_selected(key: String)

const PW := 136
const PH := 152

const MAP_A_NODES := [
	["empyrean_court_capital", "33rd Empyrean Court", "1:36 Time | 500% Qi | Imperial Decree Law", Vector2i(68, 22), "Empyrean"],
	["star_iron_battlefield", "Shattered Star Wastes", "1:24 Time | 350% Qi | 10x Titan-Gravity", Vector2i(34, 52), "Star Wastes"],
	["eternal_night_nether_heaven", "Eternal-Night Nether", "1:30 Time | 420% Qi | Eclipse Yin Law", Vector2i(95, 55), "Nether Sky"],
	["jade_cloud_heaven", "Jade Cloud Heaven", "1:12 Time | 250% Qi | Ascension Pool", Vector2i(68, 83), "Jade Cloud"],
	["mortal_jianghu", "The Lower Jianghu", "1:1 Base | Mortal Faith Shrines", Vector2i(68, 108), "Lower World"],
	["diyu_springs", "Ten-Hall Diyu", "Yellow Springs & Six-Paths Wheel", Vector2i(68, 137), "Ten-Hall Diyu"],
]

const MAP_B_NODES := [
	["lingxiao", "Lingxiao Throne Hall", "Jade Sovereign Seat & 3-Stage Gauntlet", Vector2i(68, 26), "Lingxiao Hall"],
	["fengshen", "Fengshen Jade Stele", "Appoint Ascended Kin for Daily Merit", Vector2i(68, 50), "Fengshen Stele"],
	["ministries", "Six Ministries", "Thunder, Star-Veins & Tianbing Decrees", Vector2i(36, 43), "Six Ministries"],
	["censorate", "Censorate Tower", "Audit Dossiers, Extortion & Impeachment", Vector2i(100, 44), "Censorate"],
	["yaochi", "Yaochi Peach Orchard", "3k/6k/9k-Yr Peaches & Jade Pond", Vector2i(38, 84), "Peach Orchard"],
	["bagua", "Bagua Pill Vault", "Laozi Eight-Trigram Furnace & Elixirs", Vector2i(98, 86), "Bagua Vault"],
]

const MAP_C_NODES := [
	["guimenguan", "Ghost Gate Pass", "Guimenguan Fortress & Soul-Lanterns", Vector2i(68, 18), "Ghost Gate"],
	["naihe", "Naihe Bridge & Meng Po", "Arched Stone Crossing & Oblivion Pavilion", Vector2i(78, 46), "Naihe Bridge"],
	["sin_mirror", "Karmic Sin-Mirror", "NieJingtai Obsidian Judgment Altar", Vector2i(68, 72), "Sin-Mirror"],
	["yama_halls", "Ten-Hall Yama Courts", "Crimson Judicial Palaces of the Ten Kings", Vector2i(24, 86), "Yama Courts"],
	["book_of_life", "Book of Life & Death", "Jade Pedestal Soul-Rescue Ledger", Vector2i(34, 112), "Life & Death"],
	["six_paths", "Six-Paths Wheel", "Same-World Reincarnation at Age 16", Vector2i(92, 124), "6-Paths Wheel"],
]

var mode: String = "planes"
var current_world: String = "mortal_jianghu"
var selected_key: String = ""
var faith_fiefdoms: int = 0
var _hover_key: String = ""
var _img: Image
var _base_img: Image
var _base_mode: String = ""
var _base_fiefs: int = -1
var _tex: ImageTexture
var _dirty: bool = true
var _last_dst: Rect2 = Rect2()
var _last_rendered_mode: String = ""
var _last_rendered_world: String = ""
var _last_rendered_sel: String = ""
var _last_rendered_hover: String = ""
var _last_rendered_fiefs: int = -1

func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_STOP
	texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST

func active_map_kind() -> String:
	if mode == "diyu":
		return "diyu"
	if mode == "court" or mode == "ministries":
		return "court"
	return "planes"

func current_nodes() -> Array:
	var kind := active_map_kind()
	if kind == "diyu":
		return MAP_C_NODES
	if kind == "court":
		return MAP_B_NODES
	return MAP_A_NODES

func ensure_valid_selection() -> void:
	var nodes := current_nodes()
	for nd in nodes:
		if str(nd[0]) == selected_key:
			return
	if active_map_kind() == "planes":
		for nd in nodes:
			if str(nd[0]) == current_world:
				selected_key = current_world
				return
		selected_key = "jade_cloud_heaven"
	elif active_map_kind() == "court":
		selected_key = "lingxiao"
	else:
		selected_key = "book_of_life"

func selected_node_info() -> Array:
	ensure_valid_selection()
	for nd in current_nodes():
		if str(nd[0]) == selected_key:
			return nd
	return current_nodes()[0]

func select_landmark(key: String) -> void:
	selected_key = key
	_dirty = true
	queue_redraw()
	landmark_selected.emit(key)

func mark_dirty() -> void:
	_dirty = true
	queue_redraw()

func _px(x: int, y: int, col: Color) -> void:
	if x < 0 or y < 0 or x >= PW or y >= PH or col.a <= 0.0:
		return
	if col.a >= 0.999:
		_img.set_pixel(x, y, Color(col.r, col.g, col.b, 1.0))
		return
	var dst: Color = _img.get_pixel(x, y)
	var a: float = col.a
	var da: float = dst.a
	var oa: float = a + da * (1.0 - a)
	if oa <= 0.0001:
		return
	var r: float = (col.r * a + dst.r * da * (1.0 - a)) / oa
	var g: float = (col.g * a + dst.g * da * (1.0 - a)) / oa
	var b: float = (col.b * a + dst.b * da * (1.0 - a)) / oa
	_img.set_pixel(x, y, Color(r, g, b, oa))

func _rect(x0: int, y0: int, x1: int, y1: int, col: Color) -> void:
	var lx := mini(x0, x1)
	var rx := maxi(x0, x1)
	var ty := mini(y0, y1)
	var by := maxi(y0, y1)
	for y in range(ty, by + 1):
		for x in range(lx, rx + 1):
			_px(x, y, col)

func _rect_outline(x0: int, y0: int, x1: int, y1: int, col: Color) -> void:
	_hline(x0, x1, y0, col)
	_hline(x0, x1, y1, col)
	_vline(x0, y0, y1, col)
	_vline(x1, y0, y1, col)

func _hline(x0: int, x1: int, y: int, col: Color) -> void:
	var lx := mini(x0, x1)
	var rx := maxi(x0, x1)
	for x in range(lx, rx + 1):
		_px(x, y, col)

func _vline(x: int, y0: int, y1: int, col: Color) -> void:
	var ty := mini(y0, y1)
	var by := maxi(y0, y1)
	for y in range(ty, by + 1):
		_px(x, y, col)

func _line(x0: int, y0: int, x1: int, y1: int, col: Color, dashed: bool = false, step_mod: int = 2) -> void:
	var cx := x0
	var cy := y0
	var dx := absi(x1 - x0)
	var dy := -absi(y1 - y0)
	var sx := 1 if x0 < x1 else -1
	var sy := 1 if y0 < y1 else -1
	var err := dx + dy
	var step := 0
	while true:
		if not dashed or (step % step_mod == 0):
			_px(cx, cy, col)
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

func _ellipse_fill(cx: int, cy: int, rx: int, ry: int, col: Color) -> void:
	if rx <= 0 or ry <= 0:
		return
	var inv_rx2 := 1.0 / float(rx * rx)
	var inv_ry2 := 1.0 / float(ry * ry)
	for y in range(cy - ry, cy + ry + 1):
		var dy := float(y - cy)
		var dy2 := dy * dy * inv_ry2
		for x in range(cx - rx, cx + rx + 1):
			var dx := float(x - cx)
			if dx * dx * inv_rx2 + dy2 <= 1.0:
				_px(x, y, col)

func _circle_ring(cx: int, cy: int, r: int, col: Color, step: int = 1) -> void:
	var n := maxi(24, r * 8)
	for i in range(0, n, step):
		var a := TAU * float(i) / float(n)
		_px(cx + int(round(cos(a) * float(r))), cy + int(round(sin(a) * float(r))), col)

func _glow(cx: int, cy: int, r: int, rgb: Color, max_alpha: float) -> void:
	var fr := float(r)
	for y in range(cy - r, cy + r + 1):
		for x in range(cx - r, cx + r + 1):
			var d := sqrt(float((x - cx) * (x - cx) + (y - cy) * (y - cy)))
			if d < fr:
				var t := pow(1.0 - d / fr, 1.7)
				_px(x, y, Color(rgb.r, rgb.g, rgb.b, max_alpha * t))

func _draw_corner_fret(ox: int, oy: int, sx: int, sy: int, gold: Color, gold_hi: Color) -> void:
	var pts := [
		Vector2i(0, 0), Vector2i(1, 0), Vector2i(2, 0), Vector2i(3, 0), Vector2i(4, 0), Vector2i(5, 0), Vector2i(6, 0), Vector2i(7, 0),
		Vector2i(0, 1), Vector2i(0, 2), Vector2i(0, 3), Vector2i(0, 4), Vector2i(0, 5), Vector2i(0, 6), Vector2i(0, 7),
		Vector2i(2, 2), Vector2i(3, 2), Vector2i(4, 2), Vector2i(5, 2),
		Vector2i(2, 3), Vector2i(2, 4), Vector2i(2, 5),
		Vector2i(5, 3), Vector2i(5, 4), Vector2i(5, 5),
		Vector2i(3, 5), Vector2i(4, 5),
	]
	for pt in pts:
		var hi: bool = (pt.x == 0 and pt.y == 0) or (pt.x == 2 and pt.y == 2) or (pt.x == 5 and pt.y == 2)
		_px(ox + pt.x * sx, oy + pt.y * sy, gold_hi if hi else gold)

func _draw_scroll_frame(bg_in: Color, bg_out: Color, gold: Color, gold_hi: Color, trim: Color) -> void:
	var hw := float(PW) * 0.5
	var hh := float(PH) * 0.5
	for y in range(PH):
		var dy := (float(y) - hh) / (float(PH) * 0.62)
		var dy2 := dy * dy
		for x in range(PW):
			var dx := (float(x) - hw) / (float(PW) * 0.6)
			var t := clampf(dx * dx + dy2, 0.0, 1.0)
			_img.set_pixel(x, y, bg_in.lerp(bg_out, t))
	for x in range(PW):
		_px(x, 0, gold)
		_px(x, PH - 1, gold)
		if x >= 2 and x <= PW - 3:
			_px(x, 2, trim)
			_px(x, PH - 3, trim)
	for y in range(PH):
		_px(0, y, gold)
		_px(PW - 1, y, gold)
		if y >= 2 and y <= PH - 3:
			_px(2, y, trim)
			_px(PW - 3, y, trim)
	_draw_corner_fret(2, 2, 1, 1, gold, gold_hi)
	_draw_corner_fret(PW - 3, 2, -1, 1, gold, gold_hi)
	_draw_corner_fret(2, PH - 3, 1, -1, gold, gold_hi)
	_draw_corner_fret(PW - 3, PH - 3, -1, -1, gold, gold_hi)

func _draw_cloud_band(x0: int, x1: int, y_base: int, amp: float, seed_off: float, c_dark: Color, c_mid: Color, c_hi: Color) -> void:
	for x in range(x0, x1 + 1):
		var fx := float(x)
		var wave := sin((fx + seed_off) * 0.16) * amp + cos((fx + seed_off * 1.7) * 0.37) * (amp * 0.55)
		var top := int(round(float(y_base) - absf(wave) - 1.0))
		var bot := int(round(float(y_base) + 2.0 + sin((fx + seed_off) * 0.24)))
		for y in range(top, bot + 1):
			if y == top:
				_px(x, y, c_hi)
			elif y >= bot:
				_px(x, y, c_dark)
			else:
				_px(x, y, c_mid)

func _draw_pagoda_roof(cx: int, y: int, half_w: int, h_roof: int, c_out: Color, c_dark: Color, c_mid: Color, c_hi: Color, upturn: bool = true) -> void:
	var denom := float(maxi(1, h_roof - 1))
	for row in range(h_roof):
		var t := float(row) / denom
		var hw := int(round(2.0 + float(half_w - 2) * pow(t, 0.85)))
		var ry := y + row
		_px(cx - hw - 1, ry, c_out)
		_px(cx + hw + 1, ry, c_out)
		for dx in range(-hw, hw + 1):
			var col: Color
			if row == 0:
				col = c_hi
			elif row == h_roof - 1:
				col = c_dark
			elif (dx % 3) == 0:
				col = c_dark
			elif dx < 0 and row < int(h_roof / 2) + 1:
				col = c_hi
			else:
				col = c_mid
			_px(cx + dx, ry, col)
	if upturn:
		_px(cx - half_w - 2, y + h_roof - 2, c_hi)
		_px(cx + half_w + 2, y + h_roof - 2, c_hi)
		_px(cx - half_w - 3, y + h_roof - 3, c_hi)
		_px(cx + half_w + 3, y + h_roof - 3, c_hi)

func _draw_stars(x0: int, y0: int, x1: int, y1: int, count: int, col: Color, bright: Color) -> void:
	var wspan := maxi(1, x1 - x0)
	var hspan := maxi(1, y1 - y0)
	for i in range(count):
		var sx := x0 + ((i * 37 + 13) * 17) % wspan
		var sy := y0 + ((i * 53 + 29) * 11) % hspan
		_px(sx, sy, bright if (i % 4) == 0 else col)

func _draw_jewel(cx: int, cy: int, col: Color, core: Color, active: bool = false, hovered: bool = false, big: bool = false) -> void:
	var r := 3 if big else 2
	_glow(cx, cy, r * 3 + (3 if active else 0), col, 0.72 if active else 0.48)
	if active:
		_circle_ring(cx, cy, r + 2, Color.html("#fff4cce6"), 1)
	elif hovered:
		_circle_ring(cx, cy, r + 2, Color.html("#ffd97dc8"), 2)
	var outline := Color.html("#120f17")
	for dy in range(-r, r + 1):
		for dx in range(-r, r + 1):
			var m := absi(dx) + absi(dy)
			if m <= r:
				if m == r:
					_px(cx + dx, cy + dy, outline)
				elif m == 0:
					_px(cx + dx, cy + dy, core)
				else:
					_px(cx + dx, cy + dy, col)
	_px(cx - 1, cy - 1, core)
	if active or hovered:
		var rc := Color.html("#fff8d6") if active else Color.html("#ecd084")
		var br := r + 4
		for s in [-1, 1]:
			_px(cx + s * br, cy - br, rc)
			_px(cx + s * (br - 1), cy - br, rc)
			_px(cx + s * br, cy - br + 1, rc)
			_px(cx + s * br, cy + br, rc)
			_px(cx + s * (br - 1), cy + br, rc)
			_px(cx + s * br, cy + br - 1, rc)

func _draw_map_a_cosmology() -> void:
	_draw_scroll_frame(Color.html("#121a2a"), Color.html("#060910"), Color.html("#9a7e44"), Color.html("#ecd084"), Color.html("#263d4a"))

	# 1. 33rd Empyrean Jade Capital (y = 4..36)
	var emp_top := Color.html("#241b36")
	var emp_bot := Color.html("#4a315e")
	for y in range(4, 37):
		_hline(4, 131, y, emp_top.lerp(emp_bot, float(y - 4) / 32.0))
	_draw_stars(6, 5, 130, 32, 34, Color.html("#9c8cb5"), Color.html("#fff3c2"))

	# Connected 7-star Beidou (Big Dipper) constellation
	var beidou := [
		Vector2i(14, 12), Vector2i(20, 10), Vector2i(26, 12), Vector2i(31, 10),
		Vector2i(34, 15), Vector2i(40, 15), Vector2i(42, 10),
	]
	for i in range(beidou.size() - 1):
		_line(beidou[i].x, beidou[i].y, beidou[i + 1].x, beidou[i + 1].y, Color.html("#ecd08466"), false)
	for st in beidou:
		_px(st.x, st.y, Color.html("#fff8d6"))
		_px(st.x + 1, st.y, Color.html("#ecd08488"))

	# Multi-ring solar halo behind Lingxiao
	_glow(68, 20, 26, Color.html("#fad56b"), 0.36)
	_circle_ring(68, 20, 19, Color.html("#ecd084b8"), 2)
	_circle_ring(68, 20, 14, Color.html("#fff4cc9e"), 3)

	# Flanking floating cloud-islets with miniature golden pavilions
	for ix in [24, 112]:
		_ellipse_fill(ix, 27, 11, 3, Color.html("#3a4e66"))
		_ellipse_fill(ix, 25, 11, 2, Color.html("#94b5a9"))
		_hline(ix - 8, ix + 8, 24, Color.html("#d8ece8"))
		_rect(ix - 4, 21, ix + 4, 24, Color.html("#d9d5c5"))
		_vline(ix - 2, 21, 24, Color.html("#8f2230"))
		_vline(ix + 2, 21, 24, Color.html("#8f2230"))
		_draw_pagoda_roof(ix, 17, 7, 4, Color.html("#211821"), Color.html("#8c6b2e"), Color.html("#d9b452"), Color.html("#fae18c"))
		_px(ix, 16, Color.html("#fff4cc"))

	# Central 2-roof Lingxiao Golden Palace
	_ellipse_fill(68, 31, 30, 4, Color.html("#5b6b80"))
	_rect(44, 26, 92, 30, Color.html("#d9e3eb"))
	_hline(44, 92, 26, Color.html("#ffffff"))
	for bx in range(46, 91, 4):
		_vline(bx, 27, 29, Color.html("#8fa4b5"))
	_rect(49, 20, 87, 25, Color.html("#8f2230"))
	for px_x in [51, 57, 63, 68, 73, 79, 85]:
		_vline(px_x, 20, 25, Color.html("#e6c064"))
	_draw_pagoda_roof(68, 13, 24, 7, Color.html("#24151e"), Color.html("#9e6b22"), Color.html("#e6b84c"), Color.html("#fff0a8"))
	_rect(57, 10, 79, 13, Color.html("#8f2230"))
	_draw_pagoda_roof(68, 5, 15, 5, Color.html("#24151e"), Color.html("#9e6b22"), Color.html("#f2c85b"), Color.html("#fff8d6"))
	_vline(68, 4, 5, Color.html("#fff4cc"))

	_draw_cloud_band(4, 131, 35, 2.4, 5.0, Color.html("#433c5c"), Color.html("#a399bd"), Color.html("#f0e8c8"))

	# 2. Split Middle Stratum (y = 38..68)
	var star_top := Color.html("#1a151c")
	var star_bot := Color.html("#3d2222")
	var night_top := Color.html("#0d0c1f")
	var night_bot := Color.html("#241842")
	for y in range(38, 69):
		var t := float(y - 38) / 30.0
		_hline(4, 66, y, star_top.lerp(star_bot, t))
		_hline(69, 131, y, night_top.lerp(night_bot, t))
	_vline(67, 38, 68, Color.html("#3c3048"))
	_vline(68, 38, 68, Color.html("#594670"))

	# Left: Shattered Star Battlefield
	_draw_stars(6, 39, 64, 64, 16, Color.html("#755f6e"), Color.html("#f5a962"))
	# Floating asteroid crags with stalactites
	for crag in [[19, 51, 10, 4], [50, 56, 12, 4]]:
		var cx: int = crag[0]
		var cy: int = crag[1]
		var rx: int = crag[2]
		var ry: int = crag[3]
		_ellipse_fill(cx, cy + 2, rx, ry, Color.html("#3e3a42"))
		_ellipse_fill(cx, cy, rx - 1, 2, Color.html("#696370"))
		_vline(cx - 4, cy + ry + 1, cy + ry + 4, Color.html("#2f2a33"))
		_vline(cx + 2, cy + ry + 1, cy + ry + 5, Color.html("#2f2a33"))
	# Molten star-core magma crater
	_glow(34, 60, 14, Color.html("#eb6e34"), 0.38)
	_ellipse_fill(34, 61, 13, 4, Color.html("#5c241b"))
	_ellipse_fill(34, 60, 9, 2, Color.html("#eb6e34"))
	_ellipse_fill(34, 60, 4, 1, Color.html("#ffe17d"))
	# Twin diagonal flaming meteor trails
	_line(8, 39, 27, 56, Color.html("#ff9c54"), true, 2)
	_line(9, 39, 28, 56, Color.html("#fff0b0"), true, 3)
	_line(22, 39, 36, 51, Color.html("#ff7340"), true, 2)
	_line(23, 39, 37, 51, Color.html("#ffe17d"), true, 4)
	# Embedded broken war-halberd + tattered red banner
	_line(14, 48, 22, 42, Color.html("#cfd8e3"), false)
	_px(23, 42, Color.html("#ffffff"))
	_vline(49, 43, 55, Color.html("#b8a99a"))
	_rect(50, 44, 58, 49, Color.html("#b5333d"))
	_px(59, 45, Color.html("#e35252"))
	_px(59, 48, Color.html("#7d1f28"))

	# Right: Eternal-Night Nether Heaven
	_draw_stars(71, 39, 129, 64, 20, Color.html("#635c8f"), Color.html("#c8b8ff"))
	# Eclipsed crescent moon
	_glow(112, 47, 12, Color.html("#b06cf5"), 0.42)
	_ellipse_fill(112, 47, 7, 7, Color.html("#d4b4ff"))
	_ellipse_fill(114, 46, 6, 6, Color.html("#15112c"))
	# Drifting ghost wisps
	for wisp in [Vector2i(78, 48), Vector2i(82, 43), Vector2i(121, 56)]:
		_glow(wisp.x, wisp.y, 4, Color.html("#76f2d8"), 0.35)
		_px(wisp.x, wisp.y, Color.html("#b8fff0"))
	# Obsidian peak & 3-tier horned Eclipse Demon Pagoda
	_ellipse_fill(95, 62, 18, 4, Color.html("#261c3d"))
	_rect(88, 55, 102, 62, Color.html("#1d162e"))
	_rect(93, 56, 97, 61, Color.html("#b5334f"))
	# Twin violet braziers
	_px(84, 59, Color.html("#b875ff"))
	_px(106, 59, Color.html("#b875ff"))
	_glow(84, 59, 3, Color.html("#b875ff"), 0.45)
	_glow(106, 59, 3, Color.html("#b875ff"), 0.45)
	_draw_pagoda_roof(95, 51, 13, 4, Color.html("#0e0914"), Color.html("#3a1b47"), Color.html("#6e3380"), Color.html("#b875d9"))
	_draw_pagoda_roof(95, 46, 10, 4, Color.html("#0e0914"), Color.html("#3a1b47"), Color.html("#7c3d94"), Color.html("#d8b4ff"))
	_draw_pagoda_roof(95, 42, 7, 3, Color.html("#0e0914"), Color.html("#3a1b47"), Color.html("#944db0"), Color.html("#f0d8ff"))
	_vline(95, 39, 42, Color.html("#e6648c"))

	_draw_cloud_band(4, 131, 67, 2.2, 17.0, Color.html("#2e455c"), Color.html("#7ea6bd"), Color.html("#dff2fa"))

	# 3. Jade Cloud Lower Heaven (y = 70..98)
	var jc_top := Color.html("#1c3a4f")
	var jc_bot := Color.html("#316378")
	for y in range(70, 99):
		_hline(4, 131, y, jc_top.lerp(jc_bot, float(y - 70) / 28.0))
	# Wide terraced white-jade floating island + balustrade
	_ellipse_fill(68, 89, 52, 7, Color.html("#7999a8"))
	_ellipse_fill(68, 86, 49, 5, Color.html("#c8e3e6"))
	_ellipse_fill(68, 84, 44, 3, Color.html("#eefbfa"))
	# Spirit-waterfall pouring over the island rim
	_rect(40, 86, 44, 98, Color.html("#2da8b8"))
	_rect(41, 86, 43, 98, Color.html("#76f2d8"))
	_hline(39, 45, 97, Color.html("#eefbfa"))
	# Left spirit-jade crystal peak with glowing turquoise veins
	for r in range(14):
		var hw := 3 + r
		_hline(maxi(4, 22 - hw), mini(131, 22 + hw), 74 + r, Color.html("#2a5452") if r > 6 else Color.html("#3b736c"))
	_line(19, 77, 23, 84, Color.html("#76f2d8"), false)
	_px(21, 79, Color.html("#c4fff2"))
	_px(17, 83, Color.html("#5bd2eb"))
	# Central multi-ringed Immortal Ascension Pool
	_glow(68, 83, 18, Color.html("#5bd2eb"), 0.50)
	_ellipse_fill(68, 84, 18, 5, Color.html("#9ab5bd"))
	_ellipse_fill(68, 84, 15, 4, Color.html("#2da8b8"))
	_ellipse_fill(68, 84, 10, 2, Color.html("#76f2d8"))
	_ellipse_fill(68, 84, 5, 1, Color.html("#fff4cc"))
	for sp in [Vector2i(61, 78), Vector2i(71, 76), Vector2i(66, 73), Vector2i(75, 79), Vector2i(68, 71), Vector2i(63, 75)]:
		_px(sp.x, sp.y, Color.html("#ffe48c"))
	# Right celadon-roofed Jade-Crane Pavilion
	_rect(99, 77, 113, 83, Color.html("#d8ece8"))
	_vline(101, 77, 83, Color.html("#3b736c"))
	_vline(111, 77, 83, Color.html("#3b736c"))
	_draw_pagoda_roof(106, 72, 11, 5, Color.html("#14282e"), Color.html("#2d6e66"), Color.html("#4ba696"), Color.html("#9ef2dc"))

	_draw_cloud_band(4, 131, 98, 2.1, 29.0, Color.html("#2d473b"), Color.html("#6d9986"), Color.html("#d8f0e4"))

	# 4. The Lower Jianghu (y = 101..126)
	var lj_top := Color.html("#12241f")
	var lj_bot := Color.html("#1e3d30")
	for y in range(101, 127):
		_hline(4, 131, y, lj_top.lerp(lj_bot, float(y - 101) / 25.0))
	# Distant misty ridges
	for dp in [[12, 106, 10], [56, 105, 11], [84, 106, 12], [122, 105, 10]]:
		var dpx: int = dp[0]
		var dpy: int = dp[1]
		var dspan: int = dp[2]
		for r in range(16):
			var hw := int(float(r * dspan) / 16.0) + 1
			if dpy + r <= 125:
				_hline(maxi(4, dpx - hw), mini(131, dpx + hw), dpy + r, Color.html("#1a362c"))
	# Foreground emerald karst peaks
	for fp in [[24, 105, 15], [48, 103, 13], [90, 104, 14], [112, 106, 13]]:
		var fpx: int = fp[0]
		var fpy: int = fp[1]
		var fspan: int = fp[2]
		for r in range(20):
			var hw := int(float(r * fspan) / 20.0) + 1
			if fpy + r <= 126:
				_hline(maxi(4, fpx - hw), mini(131, fpx + hw), fpy + r, Color.html("#214732") if r > 5 else Color.html("#3a734f"))
				_px(maxi(4, fpx - hw), fpy + r, Color.html("#60a36f"))
	# Winding azure river + tiny stone bridge
	for y in range(105, 126):
		var rx := 68 + int(sin(float(y - 105) * 0.35) * 10.0)
		_hline(rx - 3, rx + 3, y, Color.html("#2c6f8c"))
		_hline(rx - 1, rx + 1, y, Color.html("#6dc4db"))
	_hline(64, 72, 117, Color.html("#cfd8e3"))
	_hline(65, 71, 116, Color.html("#ffffff"))
	# Summit Golden Celestial Gate arch
	_rect(64, 102, 65, 108, Color.html("#f2c85b"))
	_rect(71, 102, 72, 108, Color.html("#f2c85b"))
	_hline(63, 73, 101, Color.html("#fff4cc"))
	# Glowing Mortal Faith Shrines sending Xianghuo threads upward
	var shrine_xs := [34, 102]
	if faith_fiefdoms >= 3:
		shrine_xs.append(50)
	for sx in shrine_xs:
		_rect(sx - 2, 116, sx + 2, 121, Color.html("#d9a959"))
		_hline(sx - 3, sx + 3, 115, Color.html("#ffe18c"))
		_glow(sx, 116, 6, Color.html("#ffc65c"), 0.45)
		_line(sx, 114, 68, 86, Color.html("#ffd97da0"), true, 3)

	# Earth crust divider with stalactites
	for x in range(4, 132):
		_px(x, 126, Color.html("#4d3f36"))
		_px(x, 127, Color.html("#2e241f"))
		if (x % 9) == 0:
			_px(x, 128, Color.html("#3d3029"))
			_px(x, 129, Color.html("#241b17"))

	# 5. Ten-Hall Diyu preview (y = 128..148)
	var dy_top := Color.html("#0b0f17")
	var dy_bot := Color.html("#05070d")
	for y in range(128, 149):
		_hline(4, 131, y, dy_top.lerp(dy_bot, float(y - 128) / 20.0))
	for x in range(10, 126):
		var ry := 139 + int(sin(float(x) * 0.13) * 3.0)
		_px(x, ry, Color.html("#5bd2eb"))
		_px(x, ry + 1, Color.html("#2a8fa3"))
		if (x % 14) == 0:
			_px(x, ry - 2, Color.html("#e03c52"))
	_hline(58, 78, 136, Color.html("#a3adb8"))
	_hline(60, 76, 135, Color.html("#d4dce3"))
	_rect(26, 132, 34, 138, Color.html("#382c38"))
	_hline(25, 35, 131, Color.html("#96293d"))
	_px(28, 134, Color.html("#ff5c77"))
	_px(32, 134, Color.html("#ff5c77"))
	_circle_ring(102, 137, 4, Color.html("#76f2d8"), 2)

func _draw_map_b_court() -> void:
	_draw_scroll_frame(Color.html("#1a132b"), Color.html("#080612"), Color.html("#b5924a"), Color.html("#fae196"), Color.html("#3b2c59"))
	_draw_stars(6, 6, 130, 146, 48, Color.html("#594d78"), Color.html("#f2dfa0"))

	# 8 swirling multi-toned cloud banks surrounding the citadel
	var clouds := [
		[14, 24, 14, 7], [122, 24, 14, 7],
		[12, 68, 12, 7], [124, 68, 12, 7],
		[13, 112, 14, 8], [123, 112, 14, 8],
		[22, 137, 18, 7], [114, 137, 18, 7],
	]
	for cl in clouds:
		var cx: int = cl[0]
		var cy: int = cl[1]
		var rx: int = cl[2]
		var ry: int = cl[3]
		_ellipse_fill(cx, cy + 2, rx, ry, Color.html("#3e365c"))
		_ellipse_fill(cx, cy, rx - 1, ry - 1, Color.html("#a89ec2"))
		_ellipse_fill(cx, cy - 1, maxi(2, rx - 4), maxi(2, ry - 3), Color.html("#ede6d5"))

	# Checkered white-jade imperial citadel
	_rect(14, 18, 122, 132, Color.html("#3c3b52"))
	_rect(16, 20, 120, 130, Color.html("#cfc9bf"))
	_rect(18, 22, 118, 128, Color.html("#e3ddd1"))
	var light_tile := Color.html("#d4ccc0")
	for y in range(22, 129):
		for x in range(18, 119):
			if ((x / 6) + (y / 6)) % 2 == 0:
				_img.set_pixel(x, y, light_tile)

	# Double vermilion & gold palace perimeter walls
	_rect_outline(17, 21, 119, 129, Color.html("#82212e"))
	_rect_outline(16, 20, 120, 130, Color.html("#c9a04e"))
	# 4 corner watch-turrets
	for corner in [Vector2i(17, 21), Vector2i(119, 21), Vector2i(17, 129), Vector2i(119, 129)]:
		_rect(corner.x - 4, corner.y - 4, corner.x + 4, corner.y + 4, Color.html("#82212e"))
		_rect(corner.x - 3, corner.y - 3, corner.x + 3, corner.y + 3, Color.html("#d9b452"))
		_px(corner.x, corner.y, Color.html("#fff4cc"))
	# Open South Gate gap
	_rect(54, 127, 82, 133, Color.html("#e3ddd1"))

	# East-West inner spirit canal with lotus pads
	_rect(19, 63, 117, 67, Color.html("#287c8f"))
	_hline(19, 117, 64, Color.html("#5bd2eb"))
	_hline(19, 117, 65, Color.html("#76f2d8"))
	for lx in [28, 44, 52, 84, 96, 108]:
		_ellipse_fill(lx, 65, 2, 1, Color.html("#3c8c58"))
		if (lx % 2) == 0:
			_px(lx, 65, Color.html("#ffa6c4"))

	# Central crimson-gold dragon stair causeway
	_rect(59, 31, 77, 128, Color.html("#d9e3e8"))
	_rect(63, 31, 73, 128, Color.html("#8f2434"))
	_hline(63, 73, 31, Color.html("#f2c85b"))
	for sy in range(36, 126, 6):
		_hline(62, 74, sy, Color.html("#c9a04e"))
	# 3 white-jade bridges crossing the canal
	for bx in [38, 68, 98]:
		_rect(bx - 5, 61, bx + 5, 69, Color.html("#e3edf2"))
		_hline(bx - 5, bx + 5, 61, Color.html("#f2c85b"))
		_hline(bx - 5, bx + 5, 69, Color.html("#f2c85b"))

	# 1. Lingxiao Jade Throne Hall (North)
	_glow(68, 22, 22, Color.html("#fad56b"), 0.36)
	_rect(41, 14, 95, 36, Color.html("#696275"))
	_rect(43, 22, 93, 33, Color.html("#8f2230"))
	for px_x in range(46, 91, 5):
		_vline(px_x, 22, 33, Color.html("#e6c064"))
	_draw_pagoda_roof(68, 14, 27, 8, Color.html("#24151e"), Color.html("#9e6b22"), Color.html("#e6b84c"), Color.html("#fff2ad"))
	_draw_pagoda_roof(68, 7, 17, 6, Color.html("#24151e"), Color.html("#9e6b22"), Color.html("#f5ce62"), Color.html("#fffbe0"))
	_rect(65, 4, 71, 7, Color.html("#ffe48c"))

	# 2. Fengshen Investiture Stele (Center Plaza)
	_ellipse_fill(68, 52, 9, 5, Color.html("#82699c"))
	_ellipse_fill(68, 51, 7, 3, Color.html("#d9c2f2"))
	_rect(65, 42, 71, 51, Color.html("#f2c85b"))
	_rect_outline(65, 42, 71, 51, Color.html("#47301c"))
	_vline(68, 44, 49, Color.html("#fff8d6"))

	# 3. Six-Ministry Compound (Upper-West twin azure halls)
	for hy in [34, 46]:
		_rect(23, hy, 49, hy + 8, Color.html("#cfd4db"))
		_vline(29, hy, hy + 8, Color.html("#52667a"))
		_vline(43, hy, hy + 8, Color.html("#52667a"))
		_draw_pagoda_roof(36, hy - 3, 14, 5, Color.html("#121f2b"), Color.html("#1d4f6e"), Color.html("#347ca6"), Color.html("#7ec8e8"))

	# 4. Imperial Censorate Tower (Upper-East 3-story jade pagoda)
	_rect(92, 34, 108, 55, Color.html("#264a47"))
	_draw_pagoda_roof(100, 44, 11, 4, Color.html("#0d1c1b"), Color.html("#1a4742"), Color.html("#30786f"), Color.html("#78d4c4"))
	_draw_pagoda_roof(100, 36, 9, 4, Color.html("#0d1c1b"), Color.html("#1a4742"), Color.html("#3c9488"), Color.html("#9ef2e0"))
	_draw_pagoda_roof(100, 28, 7, 4, Color.html("#0d1c1b"), Color.html("#1a4742"), Color.html("#4db0a0"), Color.html("#c4fff2"))
	_rect(98, 40, 102, 43, Color.html("#f2c85b"))

	# 5. Yaochi Peach Orchard (Mid-West)
	_rect(22, 72, 54, 103, Color.html("#346142"))
	_rect_outline(22, 72, 54, 103, Color.html("#8a6838"))
	_ellipse_fill(38, 94, 12, 5, Color.html("#2a8fa3"))
	_ellipse_fill(38, 94, 8, 3, Color.html("#76f2d8"))
	for tp in [Vector2i(29, 79), Vector2i(45, 78), Vector2i(30, 88), Vector2i(46, 87)]:
		_rect(tp.x - 1, tp.y + 3, tp.x + 1, tp.y + 6, Color.html("#593a28"))
		_ellipse_fill(tp.x, tp.y, 6, 5, Color.html("#2d6338"))
		_ellipse_fill(tp.x, tp.y - 1, 5, 4, Color.html("#e36b92"))
		_ellipse_fill(tp.x - 1, tp.y - 2, 3, 2, Color.html("#ffa6c4"))
		_px(tp.x + 2, tp.y + 1, Color.html("#ffe17d"))
		_px(tp.x - 2, tp.y + 2, Color.html("#ffd97d"))

	# 6. Eight-Trigram Bagua Pill Vault (Mid-East)
	_rect(82, 72, 114, 103, Color.html("#3b3042"))
	_rect_outline(82, 72, 114, 103, Color.html("#9a7e44"))
	_ellipse_fill(98, 87, 13, 12, Color.html("#634c29"))
	_ellipse_fill(98, 87, 11, 10, Color.html("#c99d42"))
	_ellipse_fill(98, 87, 7, 6, Color.html("#261a36"))
	_draw_pagoda_roof(98, 77, 11, 5, Color.html("#1f1512"), Color.html("#7d4f22"), Color.html("#d99c3b"), Color.html("#ffe894"))
	_glow(98, 74, 9, Color.html("#ff8a42"), 0.50)
	_ellipse_fill(97, 73, 2, 1, Color.html("#ff8c42"))
	_ellipse_fill(99, 71, 2, 1, Color.html("#c875ff"))
	_ellipse_fill(98, 69, 2, 1, Color.html("#ffe4a8"))

	# 7. South Forecourt: Nantianmen Gate + SW Guard Tower + SE Ascension Pool
	_rect(54, 115, 60, 133, Color.html("#9e2634"))
	_rect(76, 115, 82, 133, Color.html("#9e2634"))
	_rect(56, 117, 58, 131, Color.html("#f2c85b"))
	_rect(78, 117, 80, 131, Color.html("#f2c85b"))
	_draw_pagoda_roof(68, 110, 20, 6, Color.html("#24151e"), Color.html("#9e6b22"), Color.html("#f2c85b"), Color.html("#fff4cc"))
	_draw_jewel(68, 124, Color.html("#f2c85b"), Color.html("#ffffff"), false, false, false)

	_rect(28, 112, 42, 122, Color.html("#cfd4db"))
	_draw_pagoda_roof(35, 108, 10, 4, Color.html("#121f2b"), Color.html("#1d4f6e"), Color.html("#347ca6"), Color.html("#7ec8e8"))

	_glow(100, 118, 12, Color.html("#5bd2eb"), 0.45)
	_ellipse_fill(100, 118, 11, 6, Color.html("#94b0ba"))
	_ellipse_fill(100, 118, 9, 4, Color.html("#2da8b8"))
	_ellipse_fill(100, 118, 5, 2, Color.html("#76f2d8"))
	_draw_jewel(100, 118, Color.html("#76f2d8"), Color.html("#ffffff"), false, false, false)

func _draw_map_c_diyu() -> void:
	_draw_scroll_frame(Color.html("#111724"), Color.html("#05070c"), Color.html("#5e7885"), Color.html("#8ce0eb"), Color.html("#1f3b47"))

	# Obsidian rock fissures & side cliff shadows
	for y in range(6, 146):
		for x in range(6, 130):
			if ((x * 23 + y * 37) % 19) == 0 and absi(x - 68) > 10:
				_img.set_pixel(x, y, Color.html("#172133"))
	for y in range(8, 144):
		var edge_shade := Color(0.02, 0.03, 0.05, 0.35)
		_px(6, y, edge_shade)
		_px(7, y, edge_shade)
		_px(129, y, edge_shade)
		_px(128, y, edge_shade)

	# Winding luminous cyan Yellow Springs river
	for y in range(8, 144):
		var cx := int(round(68.0 + sin(float(y) * 0.052) * 30.0 + cos(float(y) * 0.105) * 8.0))
		var rw := 8 + (2 if (y >= 38 and y <= 55) else 0)
		for dx in range(-rw - 2, rw + 3):
			var ad := absi(dx)
			if ad > rw:
				_px(cx + dx, y, Color.html("#202a38"))
			elif ad >= rw - 1:
				_px(cx + dx, y, Color.html("#1c5966"))
			elif ad >= rw - 3:
				_px(cx + dx, y, Color.html("#2da8b8"))
			else:
				var wave := sin(float(y) * 0.58 + float(dx) * 0.72) > 0.55
				_px(cx + dx, y, Color.html("#9efaf0") if wave else Color.html("#58d6de"))

	# 14 crimson Spider-Lily (Bianhua) clusters along riverbanks
	var lily_ys := [18, 28, 38, 56, 66, 78, 92, 106, 120, 134]
	for ly in lily_ys:
		var cx := int(round(68.0 + sin(float(ly) * 0.052) * 30.0 + cos(float(ly) * 0.105) * 8.0))
		for side in [-1, 1]:
			var fx: int = cx + side * 12
			if fx > 9 and fx < 126:
				_px(fx, ly, Color.html("#e03c52"))
				_px(fx + 1, ly - 1, Color.html("#ff6b7d"))
				_px(fx - 1, ly - 1, Color.html("#b52236"))
				_px(fx, ly + 1, Color.html("#245238"))

	# 1. Ghost Gate Pass (Guimenguan) at Top
	_rect(44, 14, 92, 29, Color.html("#292b36"))
	_rect(58, 20, 78, 29, Color.html("#07090f"))
	_draw_pagoda_roof(68, 9, 27, 6, Color.html("#06080d"), Color.html("#38232d"), Color.html("#752436"), Color.html("#c23b52"))
	_glow(51, 22, 6, Color.html("#76f2d8"), 0.52)
	_glow(85, 22, 6, Color.html("#76f2d8"), 0.52)
	_rect(50, 20, 52, 24, Color.html("#76f2d8"))
	_rect(84, 20, 86, 24, Color.html("#76f2d8"))

	# 2. Naihe Bridge & Meng Po Pavilion (Upper-Mid)
	var br_y := 47
	var br_cx := int(round(68.0 + sin(float(br_y) * 0.052) * 30.0 + cos(float(br_y) * 0.105) * 8.0))
	for bx in range(br_cx - 20, br_cx + 21):
		var arch := int(round((1.0 - pow(float(bx - br_cx) / 20.0, 2.0)) * 5.0))
		_vline(bx, br_y - arch, br_y - arch + 4, Color.html("#8c99a8"))
		_px(bx, br_y - arch, Color.html("#dbe6ed"))
		_px(bx, br_y - arch + 4, Color.html("#47515e"))
	var mx := maxi(16, br_cx - 38)
	_rect(mx - 7, 43, mx + 7, 51, Color.html("#302c3d"))
	_draw_pagoda_roof(mx, 38, 10, 5, Color.html("#080a0f"), Color.html("#214f52"), Color.html("#39858a"), Color.html("#76e3db"))
	_ellipse_fill(mx, 48, 3, 2, Color.html("#1a1a24"))
	_px(mx, 47, Color.html("#9ef2c4"))

	# 3. Background distant Yama hall silhouettes
	for bhx in [24, 112]:
		_rect(bhx - 9, 59, bhx + 9, 67, Color.html("#1f1620"))
		_draw_pagoda_roof(bhx, 55, 11, 4, Color.html("#08060b"), Color.html("#33121c"), Color.html("#5e1c2b"), Color.html("#9e3346"))

	# 4. Karmic Sin-Mirror Terrace (Center)
	_glow(68, 74, 18, Color.html("#c23b52"), 0.30)
	_ellipse_fill(68, 78, 18, 9, Color.html("#2a3242"))
	_ellipse_fill(68, 76, 15, 7, Color.html("#485569"))
	_rect(59, 63, 77, 77, Color.html("#9a7e44"))
	_rect(61, 65, 75, 75, Color.html("#1d2b3b"))
	_line(62, 73, 72, 66, Color.html("#76f2d8"), false)
	_line(64, 74, 74, 68, Color.html("#ff6b7d"), false)

	# 5. Twin Foreground Ten-Hall Yama Courts
	for hx in [24, 112]:
		_rect(hx - 13, 81, hx + 13, 95, Color.html("#2e212b"))
		_rect(hx - 3, 86, hx + 3, 95, Color.html("#6e1c2b"))
		_draw_pagoda_roof(hx, 76, 16, 5, Color.html("#09060a"), Color.html("#4d1722"), Color.html("#8f2436"), Color.html("#db4b5e"))
		_px(hx - 8, 86, Color.html("#f2c85b"))
		_px(hx + 8, 86, Color.html("#f2c85b"))

	# 6. Book of Life & Death Pedestal (Lower-Left)
	_glow(34, 115, 15, Color.html("#f2c85b"), 0.44)
	_ellipse_fill(34, 121, 13, 5, Color.html("#264f47"))
	_ellipse_fill(34, 119, 11, 4, Color.html("#478c7d"))
	_rect(25, 110, 33, 118, Color.html("#f2ebd9"))
	_rect(35, 110, 43, 118, Color.html("#e3d8bf"))
	_vline(34, 110, 119, Color.html("#9a7e44"))
	for ty in [112, 114, 116]:
		_hline(27, 32, ty, Color.html("#475563"))
		_hline(36, 41, ty, Color.html("#475563"))
	_line(26, 112, 32, 112, Color.html("#e03c52"), false)

	# 7. Six-Paths Reincarnation Wheel (Bottom-Right)
	var wx := 92
	var wy := 124
	_glow(wx, wy, 20, Color.html("#76f2d8"), 0.40)
	_circle_ring(wx, wy, 16, Color.html("#9a7e44"), 1)
	_circle_ring(wx, wy, 15, Color.html("#f2c85b"), 1)
	_circle_ring(wx, wy, 11, Color.html("#4ba696"), 1)
	_circle_ring(wx, wy, 5, Color.html("#ecd084"), 1)
	var realm_cols := ["#ffd97d", "#ff6b7d", "#b875ff", "#5bd2eb", "#5cd48b", "#f2995e"]
	for i in range(6):
		var a := TAU * float(i) / 6.0 - PI * 0.5
		_line(wx, wy, wx + int(round(cos(a) * 15.0)), wy + int(round(sin(a) * 15.0)), Color.html("#ecd084"), false)
		var rx := wx + int(round(cos(a) * 12.5))
		var ry := wy + int(round(sin(a) * 12.5))
		_ellipse_fill(rx, ry, 2, 2, Color.html(realm_cols[i]))

func _draw_hotspots() -> void:
	var kind := active_map_kind()
	var nodes := current_nodes()
	for nd in nodes:
		var k: String = str(nd[0])
		var pt: Vector2i = nd[3]
		var is_sel: bool = (k == selected_key)
		var is_hov: bool = (k == _hover_key)
		var is_here: bool = (kind == "planes" and k == current_world)
		var col := Color.html("#76f2d8")
		if kind == "planes":
			if k == "empyrean_court_capital":
				col = Color.html("#ffd97d")
			elif k == "star_iron_battlefield":
				col = Color.html("#ff595e")
			elif k == "eternal_night_nether_heaven":
				col = Color.html("#b875ff")
			elif k == "jade_cloud_heaven":
				col = Color.html("#5bd2eb")
			elif k == "mortal_jianghu":
				col = Color.html("#5cd48b")
		elif kind == "court":
			if k == "lingxiao":
				col = Color.html("#ffd97d")
			elif k == "fengshen":
				col = Color.html("#b875ff")
			elif k == "ministries":
				col = Color.html("#5bd2eb")
			elif k == "censorate":
				col = Color.html("#f2a65a")
			elif k == "yaochi":
				col = Color.html("#ff85ad")
			elif k == "bagua":
				col = Color.html("#ff8243")
		else:
			if k == "sin_mirror" or k == "yama_halls":
				col = Color.html("#ff5c77")
			elif k == "book_of_life":
				col = Color.html("#ffd97d")
		_draw_jewel(pt.x, pt.y, col, Color.html("#ffffff"), is_sel or is_here, is_hov, is_sel or is_here or k == "lingxiao" or k == "book_of_life")

func _rebuild_image() -> void:
	_dirty = false
	_last_rendered_mode = active_map_kind()
	_last_rendered_world = current_world
	_last_rendered_sel = selected_key
	_last_rendered_hover = _hover_key
	_last_rendered_fiefs = faith_fiefdoms
	if _img == null:
		_img = Image.create(PW, PH, false, Image.FORMAT_RGBA8)
	if _base_img == null or _base_mode != _last_rendered_mode or _base_fiefs != faith_fiefdoms:
		match _last_rendered_mode:
			"diyu":
				_draw_map_c_diyu()
			"court":
				_draw_map_b_court()
			_:
				_draw_map_a_cosmology()
		_base_img = _img.duplicate()
		_base_mode = _last_rendered_mode
		_base_fiefs = faith_fiefdoms
	else:
		_img.copy_from(_base_img)
	_draw_hotspots()
	if _tex == null:
		_tex = ImageTexture.create_from_image(_img)
	else:
		_tex.update(_img)

func _draw() -> void:
	var sz := size
	if sz.x < 24.0 or sz.y < 24.0:
		return
	ensure_valid_selection()
	var kind := active_map_kind()
	if _dirty or _tex == null or kind != _last_rendered_mode or current_world != _last_rendered_world or selected_key != _last_rendered_sel or _hover_key != _last_rendered_hover or faith_fiefdoms != _last_rendered_fiefs:
		_rebuild_image()
	draw_rect(Rect2(Vector2.ZERO, sz), Color.html("#070b12"), true)
	var sc := minf(sz.x / float(PW), sz.y / float(PH))
	if sc >= 2.0:
		sc = floorf(sc)
	var dst_sz := Vector2(float(PW) * sc, float(PH) * sc)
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
	for nd in current_nodes():
		var pt: Vector2i = nd[3]
		var d := Vector2(px - float(pt.x), py - float(pt.y)).length()
		if d < best_d:
			best_d = d
			best_k = str(nd[0])
	if is_tap:
		if best_k != "":
			select_landmark(best_k)
	else:
		if best_k != _hover_key:
			_hover_key = best_k
			_dirty = true
			queue_redraw()


func _exit_tree() -> void:
	cleanup_refs()


func cleanup_refs() -> void:
	_img = null
	_base_img = null
	_tex = null


