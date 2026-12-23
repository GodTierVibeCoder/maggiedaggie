extends CanvasLayer
class_name HeavenCourtDiyuUI

## Phase 9A (v0.5.30): Split-Pane Pixel-Map Heaven, Court & Diyu Studio.
## Left pane renders high-detail 136x152 pixel-art scrolls (Map A Cosmology, Map B Empyrean Court,
## Map C Ten-Hall Diyu) onto a nearest-neighbor ImageTexture with clickable/hoverable gemstone
## hotspots and a 2-column landmark selector grid (zero in-canvas draw_string).
## Right pane provides 5 interactive tabs covering all 16 Mystical Clans, Exams, Ministries,
## Faith Shrines, Avatar Descent, Yaochi Heist, Lingxiao Gauntlet, and Reincarnation.

signal closed
signal action_performed(result: Dictionary)

var theme
var sim: XianluSim
var is_touch_mode := false
var active_tab := "planes"
var _last_data: Dictionary = {}
var _last_raw_key := ""

var backdrop: ColorRect
var panel: PanelContainer
var title_lbl: Label
var status_lbl: Label
var feedback_lbl: Label
var map_frame: PanelContainer
var map_canvas: Control
var close_btn: Button
var _cur_mat: String = "vermilion"
var selected_title_lbl: Label
var selected_sub_lbl: Label
var landmark_grid: GridContainer
var right_scroll: ScrollContainer
var right_box: VBoxContainer
var tab_btns: Dictionary = {}
var _landmark_btns: Dictionary = {}
var _last_landmark_mode := ""

const TABS := [
	["planes", "Planes & Clans"],
	["court", "Court & Exam"],
	["ministries", "Ministries & Raid"],
	["fiefs", "Faith & Descent"],
	["diyu", "Diyu & Cycle"],
]


class HeavenPixelMapCanvas extends Control:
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


func setup(ui_theme, sim_ref: XianluSim) -> void:
	layer = 58
	visible = false
	theme = ui_theme
	sim = sim_ref

	backdrop = ColorRect.new()
	backdrop.color = Color(0.03, 0.04, 0.07, 0.78)
	backdrop.set_anchors_preset(Control.PRESET_FULL_RECT)
	backdrop.gui_input.connect(func(ev: InputEvent) -> void:
		if ev is InputEventMouseButton and ev.pressed and ev.button_index == MOUSE_BUTTON_LEFT:
			close_panel()
	)
	add_child(backdrop)

	panel = PanelContainer.new()
	if ui_theme != null:
		ui_theme.apply_panel_material(panel, _cur_mat, 12)
	else:
		var sb := StyleBoxFlat.new()
		sb.bg_color = Color.html("#131a26")
		sb.border_color = Color.html("#d4b46c")
		sb.set_border_width_all(2)
		sb.set_corner_radius_all(0)
		sb.set_content_margin_all(12)
		panel.add_theme_stylebox_override("panel", sb)
	add_child(panel)

	var root := VBoxContainer.new()
	root.add_theme_constant_override("separation", 8)
	panel.add_child(root)

	# Header
	var hdr := HBoxContainer.new()
	hdr.add_theme_constant_override("separation", 10)
	root.add_child(hdr)

	title_lbl = Label.new()
	title_lbl.text = "Immortal Planes, Empyrean Court & Diyu Studio (U)"
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_lbl.add_theme_font_size_override("font_size", 17)
	title_lbl.add_theme_color_override("font_color", Color.html("#f0d38c"))
	hdr.add_child(title_lbl)

	close_btn = ui_theme.make_button("Close (Esc)", 11, false, _cur_mat) if ui_theme != null else Button.new()
	close_btn.text = "Close (Esc)"
	close_btn.pressed.connect(close_panel)
	hdr.add_child(close_btn)

	# Tabs row
	var tab_row := HFlowContainer.new()
	tab_row.add_theme_constant_override("h_separation", 6)
	tab_row.add_theme_constant_override("v_separation", 4)
	root.add_child(tab_row)
	for td in TABS:
		var tid: String = td[0]
		var btn: Button = ui_theme.make_button(td[1], 11, tid == active_tab, _cur_mat) if ui_theme != null else Button.new()
		btn.text = td[1]
		btn.toggle_mode = true
		btn.pressed.connect(func() -> void: open_tab(tid))
		tab_row.add_child(btn)
		tab_btns[tid] = btn

	status_lbl = Label.new()
	status_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	status_lbl.add_theme_font_size_override("font_size", 12)
	status_lbl.add_theme_color_override("font_color", Color.html("#a9c4d8"))
	root.add_child(status_lbl)

	feedback_lbl = Label.new()
	feedback_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	feedback_lbl.visible = false
	feedback_lbl.add_theme_font_size_override("font_size", 12)
	root.add_child(feedback_lbl)

	# Split body: Left pixel-art scroll + selector grid | Right scrollable cards
	var split := HBoxContainer.new()
	split.size_flags_vertical = Control.SIZE_EXPAND_FILL
	split.add_theme_constant_override("separation", 12)
	root.add_child(split)

	var left_col := VBoxContainer.new()
	left_col.custom_minimum_size = Vector2(320, 0)
	left_col.add_theme_constant_override("separation", 6)
	split.add_child(left_col)

	map_frame = PanelContainer.new()
	map_frame.size_flags_vertical = Control.SIZE_EXPAND_FILL
	if ui_theme != null:
		ui_theme.apply_card_material(map_frame, _cur_mat, 4, 4)
	else:
		var msb := StyleBoxFlat.new()
		msb.bg_color = Color.html("#070b12")
		msb.border_color = Color.html("#6e5f3d")
		msb.set_border_width_all(2)
		msb.set_content_margin_all(4)
		map_frame.add_theme_stylebox_override("panel", msb)
	left_col.add_child(map_frame)

	map_canvas = HeavenPixelMapCanvas.new()
	map_canvas.custom_minimum_size = Vector2(272, 304)
	map_canvas.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	map_canvas.size_flags_vertical = Control.SIZE_EXPAND_FILL
	map_canvas.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	map_canvas.landmark_selected.connect(_on_landmark_selected)
	map_frame.add_child(map_canvas)

	selected_title_lbl = Label.new()
	selected_title_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	selected_title_lbl.add_theme_font_size_override("font_size", 12)
	selected_title_lbl.add_theme_color_override("font_color", Color.html("#f0d38c"))
	left_col.add_child(selected_title_lbl)

	selected_sub_lbl = Label.new()
	selected_sub_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	selected_sub_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	selected_sub_lbl.add_theme_font_size_override("font_size", 11)
	selected_sub_lbl.add_theme_color_override("font_color", Color.html("#b8cedf"))
	left_col.add_child(selected_sub_lbl)

	landmark_grid = GridContainer.new()
	landmark_grid.columns = 2
	landmark_grid.add_theme_constant_override("h_separation", 6)
	landmark_grid.add_theme_constant_override("v_separation", 4)
	left_col.add_child(landmark_grid)

	right_scroll = ScrollContainer.new()
	right_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	split.add_child(right_scroll)

	right_box = VBoxContainer.new()
	right_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right_box.add_theme_constant_override("separation", 8)
	right_scroll.add_child(right_box)

	apply_layout()


func apply_layout() -> void:
	var vp := get_viewport().get_visible_rect().size
	var pw := clampf(vp.x - 36.0, 600.0, 1160.0)
	var ph := clampf(vp.y - 36.0, 440.0, 676.0)
	panel.position = (vp - Vector2(pw, ph)) * 0.5
	panel.size = Vector2(pw, ph)


func open_tab(tab: String) -> void:
	if tab in ["planes", "court", "ministries", "fiefs", "diyu"]:
		active_tab = tab
	else:
		active_tab = "planes"
	_last_raw_key = ""
	visible = true
	apply_layout()
	refresh()


func toggle_tab(tab: String) -> void:
	if visible and active_tab == tab:
		close_panel()
	else:
		open_tab(tab)


func close_panel() -> void:
	visible = false
	closed.emit()


func _on_landmark_selected(key: String) -> void:
	_update_landmark_readout()
	for k in _landmark_btns.keys():
		var b: Button = _landmark_btns[k]
		b.button_pressed = (k == key)
		if theme != null:
			theme.style_button(b, _cur_mat, k == key, 11)


func _rebuild_landmark_grid() -> void:
	var map_kind: String = map_canvas.active_map_kind()
	if map_kind == _last_landmark_mode and _landmark_btns.size() > 0:
		_on_landmark_selected(map_canvas.selected_key)
		return
	_last_landmark_mode = map_kind
	for c in landmark_grid.get_children():
		c.queue_free()
	_landmark_btns.clear()
	var nodes: Array = map_canvas.current_nodes()
	for nd in nodes:
		var k := str(nd[0])
		var short_lbl := str(nd[4])
		var btn: Button = theme.make_button(short_lbl, 11, k == map_canvas.selected_key, _cur_mat) if theme != null else Button.new()
		btn.text = short_lbl
		btn.toggle_mode = true
		btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		btn.custom_minimum_size = Vector2(0, 26 if is_touch_mode else 24)
		btn.add_theme_font_size_override("font_size", 11)
		btn.pressed.connect(func() -> void: map_canvas.select_landmark(k))
		landmark_grid.add_child(btn)
		_landmark_btns[k] = btn
	_on_landmark_selected(map_canvas.selected_key)


func _update_landmark_readout() -> void:
	var info: Array = map_canvas.selected_node_info()
	selected_title_lbl.text = "Selected: %s" % str(info[1])
	selected_sub_lbl.text = str(info[2])


func _clear_right() -> void:
	for c in right_box.get_children():
		c.queue_free()


func _card(title: String, body: String = "") -> VBoxContainer:
	var pc: PanelContainer
	if theme != null:
		pc = theme.make_card(_cur_mat, 10, 8)
	else:
		pc = PanelContainer.new()
		var sb := StyleBoxFlat.new()
		sb.bg_color = Color.html("#1a2333")
		sb.border_color = Color.html("#3c4f6b")
		sb.set_border_width_all(1)
		sb.set_corner_radius_all(0)
		sb.set_content_margin_all(8)
		pc.add_theme_stylebox_override("panel", sb)
	right_box.add_child(pc)

	var vb := VBoxContainer.new()
	vb.add_theme_constant_override("separation", 5)
	pc.add_child(vb)

	var tl := Label.new()
	tl.text = title
	tl.add_theme_font_size_override("font_size", 13)
	tl.add_theme_color_override("font_color", Color.html("#f0d38c"))
	vb.add_child(tl)
	if body != "":
		var bl := Label.new()
		bl.text = body
		bl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		bl.add_theme_font_size_override("font_size", 11)
		bl.add_theme_color_override("font_color", Color.html("#c4d0df"))
		vb.add_child(bl)
	return vb


func _chip_row(parent: VBoxContainer) -> HFlowContainer:
	var fr := HFlowContainer.new()
	fr.add_theme_constant_override("h_separation", 6)
	fr.add_theme_constant_override("v_separation", 5)
	parent.add_child(fr)
	return fr


func _chip_label(parent: Container, text: String, hex: String = "#b8d6c9") -> void:
	var l := Label.new()
	l.text = text
	l.autowrap_mode = TextServer.AUTOWRAP_OFF
	l.add_theme_font_size_override("font_size", 11)
	l.add_theme_color_override("font_color", Color.html(hex))
	parent.add_child(l)


func _act_btn(parent: Container, text: String, act: String, arg1: int = 0, arg2: String = "") -> Button:
	var accent := act in ["travel_plane", "start_clan_trial", "complete_clan_trial", "claim_heritage", "reincarnate", "deliver_decree"]
	var b: Button = theme.make_button(text, 11, accent, _cur_mat) if theme != null else Button.new()
	b.text = text
	b.custom_minimum_size = Vector2(0, 30 if is_touch_mode else 26)
	b.pressed.connect(func() -> void: _do_action(act, arg1, arg2))
	parent.add_child(b)
	return b


func _do_action(act: String, arg1: int, arg2: String) -> void:
	if sim == null:
		return
	var raw: String = sim.heaven_court_studio_action(active_tab, act, arg1, arg2)
	var parsed: Variant = JSON.parse_string(raw)
	if parsed is Dictionary:
		var ok := bool(parsed.get("ok", false))
		var msg := str(parsed.get("message", ""))
		feedback_lbl.visible = msg != ""
		feedback_lbl.text = msg
		feedback_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8") if ok else Color.html("#ff9e96"))
		action_performed.emit(parsed)
		if bool(parsed.get("close_into_map", false)) and ok:
			close_panel()
			return
	refresh()


func refresh() -> void:
	if sim == null or not visible:
		return
	var next_mat := "obsidian" if active_tab == "diyu" else "vermilion"
	if next_mat != _cur_mat:
		_cur_mat = next_mat
		if theme != null:
			theme.apply_panel_material(panel, _cur_mat, 12)
			if map_frame != null:
				theme.apply_card_material(map_frame, _cur_mat, 4, 4)
			if close_btn != null:
				theme.style_button(close_btn, _cur_mat, false, 11)
	for tid in tab_btns.keys():
		var b: Button = tab_btns[tid]
		b.button_pressed = (tid == active_tab)
		if theme != null:
			theme.style_button(b, _cur_mat, tid == active_tab, 11)

	var raw: String = sim.heaven_court_studio_json(active_tab, "")
	var rk := "%s|%s" % [active_tab, raw]
	if rk == _last_raw_key:
		return
	var parsed: Variant = JSON.parse_string(raw)
	if not (parsed is Dictionary):
		return
	_last_raw_key = rk
	_last_data = parsed

	var cur_world := str(parsed.get("current_world", "mortal_jianghu"))
	map_canvas.mode = active_tab
	map_canvas.current_world = cur_world
	map_canvas.faith_fiefdoms = int(parsed.get("faith_fiefdoms", 0))
	map_canvas.ensure_valid_selection()
	map_canvas.mark_dirty()
	_rebuild_landmark_grid()

	status_lbl.text = "Plane: %s (%s) | Qi %d%% | Dilation 1:%d | Merit %d | Jade %d | Incense %d | Heat %d%% | Evidence %d%%" % [
		str(parsed.get("current_world_name", "")),
		str(parsed.get("world_grid_dims", "")),
		int(parsed.get("qi_density_percent", 100)),
		int(parsed.get("configured_dilation", 12)),
		int(parsed.get("merit", 0)),
		int(parsed.get("immortal_jade", 0)),
		int(parsed.get("incense_power", 0)),
		int(parsed.get("purge_heat", 0)),
		int(parsed.get("corruption_evidence", 0)),
	]

	_clear_right()
	match active_tab:
		"planes":
			_build_planes_tab(parsed)
		"court":
			_build_court_tab(parsed)
		"ministries":
			_build_ministries_tab(parsed)
		"fiefs":
			_build_fiefs_tab(parsed)
		"diyu":
			_build_diyu_tab(parsed)


func _build_planes_tab(d: Dictionary) -> void:
	var c1 := _card(
		"Four Immortal Continents & Planar Laws",
		"Each plane scales to your Mortal Continent size (%s). Total Mystical Clans across Heaven: %d." % [
			str(d.get("mortal_continent_size", "")),
			int(d.get("total_immortal_clans", 16)),
		]
	)
	for p in d.get("planes", []):
		if not (p is Dictionary):
			continue
		var row := _chip_row(c1)
		var tag := "[HERE] " if bool(p.get("current", false)) else ""
		_chip_label(row, "%s%s | Qi %d%% | 1:%d | %s" % [
			tag,
			str(p.get("name", "")),
			int(p.get("qi_pct", 250)),
			int(p.get("time_ratio", 12)),
			str(p.get("law", "")),
		], "#f0d38c" if bool(p.get("current", false)) else "#a9c4d8")
		if not bool(p.get("current", false)):
			_act_btn(row, "Travel", "travel_plane", 0, str(p.get("id", "")))

	var c2 := _card(
		"Mystical Clans, Bloodline Trials & Jade Treasury",
		"Challenge each Sovereign Clan's Bloodline Trial for its permanent heritage art and spend Immortal Spirit Jade in the clan treasury."
	)
	var clans: Array = d.get("plane_clans", [])
	var act_trial: Variant = d.get("active_clan_trial", null)
	if act_trial is Dictionary and not bool(act_trial.get("completed", true)):
		var trow_active := _chip_row(c2)
		_chip_label(trow_active, "Active Bloodline Trial: %s" % str(act_trial.get("clan_id", "")), "#ffd97d")
		_act_btn(trow_active, "Complete Active Trial", "complete_clan_trial")
	if clans.is_empty():
		_chip_label(c2, "Ascend to an Immortal plane to meet its 4 Sovereign Clans.", "#9fb3c8")
	for cl in clans:
		if not (cl is Dictionary):
			continue
		var cid := str(cl.get("id", ""))
		var crow := _chip_row(c2)
		var col := str(cl.get("color", "#f0d38c"))
		var claimed := bool(cl.get("claimed", false))
		var trial_done := bool(cl.get("trial_done", false))
		_chip_label(crow, "%s (%s): %s" % [str(cl.get("name", "")), str(cl.get("hq_name", "")), str(cl.get("heritage_name", ""))], col)
		if claimed or trial_done:
			_chip_label(crow, "[Mastered]", "#8ee8c8")
		else:
			_act_btn(crow, "Start Trial", "start_clan_trial", 0, cid)
			_act_btn(crow, "Claim Heritage", "claim_heritage", 0, cid)
		var shop_row := _chip_row(c2)
		for ti in cl.get("treasury", []):
			if ti is Dictionary:
				_act_btn(
					shop_row,
					"Buy %s (%dJ)" % [str(ti.get("label", "")), int(ti.get("cost", 1))],
					"buy_clan_treasury",
					int(ti.get("idx", 0)),
					cid
				)

	var branch_plane: String = str(d.get("immortal_branch_sect_plane", "")) if d.get("immortal_branch_sect_plane", null) != null else ""
	var relayed: Array = d.get("relayed_mortal_roster", [])
	var c_sect := _card(
		"Immortal Branch Sect & Ascension Relay Altar",
		"Branch Plane: %s | Relayed Mortal Kin/Heirs: %d" % [
			branch_plane if branch_plane != "" else "Not Founded",
			relayed.size(),
		]
	)
	var srow_imm := _chip_row(c_sect)
	_act_btn(srow_imm, "Found Immortal Branch Sect (2 Jade)", "found_immortal_sect", 0, "")
	_act_btn(srow_imm, "Pull Mortal Kin/Heirs Upward", "relay_mortal_roster")
	if not relayed.is_empty():
		_chip_label(c_sect, "Relayed: %s" % ", ".join(relayed), "#8ee8c8")

	var c3 := _card(
		"Feisheng Quota, Ascension Pool & 2x2 Apex Boss",
		"Quota Due Day %d | Paid: %d | Quota Heat: %d%% | Planar Apex: %s" % [
			int(d.get("quota_due_day", 30)),
			int(d.get("quota_paid", 0)),
			int(d.get("quota_heat", 0)),
			str(d.get("apex_boss_id", "")),
		]
	)
	var qrow := _chip_row(c3)
	_act_btn(qrow, "Pay Feisheng Jade Quota", "pay_quota")
	_act_btn(qrow, "Defy Tax (Summon Enforcer)", "defy_quota")
	_act_btn(qrow, "Open Ascension Pool Arrivals", "spawn_pool")
	_act_btn(qrow, "Summon 2x2 Apex Boss", "spawn_apex")
	for arr in d.get("pool_arrivals", []):
		if not (arr is Dictionary) or bool(arr.get("resolved", false)):
			continue
		var arow := _chip_row(c3)
		_chip_label(arow, "%s (%s)" % [str(arr.get("name", "")), str(arr.get("relation", ""))], "#ff9e96" if bool(arr.get("is_nemesis", false)) else "#8ee8c8")
		if bool(arr.get("is_nemesis", false)):
			_act_btn(arow, "Confront Rival", "confront_rival", int(arr.get("id", 0)))
		else:
			_act_btn(arow, "Recruit Kin", "recruit_kin", int(arr.get("id", 0)))


func _build_court_tab(d: Dictionary) -> void:
	var c1 := _card(
		"Office, Faction & 2-Stage Celestial Examination",
		"Office: %s | Faction: %s | Exam Stage: %d | Score: %d/3" % [
			str(d.get("office_label", "")),
			str(d.get("faction_label", "")),
			int(d.get("exam_stage", 0)),
			int(d.get("exam_score", 0)),
		]
	)
	var erow := _chip_row(c1)
	_act_btn(erow, "Start 2-Stage Exam", "start_exam")
	if int(d.get("exam_stage", 0)) == 2:
		_act_btn(erow, "Complete Exam Duel", "complete_duel")
	_act_btn(erow, "Pledge Orthodox Court", "pledge_faction", 0, "orthodox_court")
	_act_btn(erow, "Pledge Censorate", "pledge_faction", 0, "censorate_clique")
	_act_btn(erow, "Join Void Rebels", "pledge_faction", 0, "void_rebel_host")

	var disp: Variant = d.get("disputation", null)
	if disp is Dictionary:
		var dc := _card("Stage 1 Dao Disputation", str(disp.get("question", "")))
		var drow := _chip_row(dc)
		var opts: Array = disp.get("options", [])
		for i in range(opts.size()):
			_act_btn(drow, str(opts[i]), "answer_exam", i)

	var c2 := _card("Imperial Censorate Lord Dossiers", "Inspect scandals, launch Field Ledger Raids (+2 Jade), extort silence jade, or impeach and seize offices.")
	for ds in d.get("dossiers", []):
		if not (ds is Dictionary):
			continue
		var idx := int(ds.get("idx", 0))
		var drow := _chip_row(c2)
		_chip_label(drow, "%s (%s): %s" % [str(ds.get("lord_name", "")), str(ds.get("ministry", "")), str(ds.get("scandal", ""))], "#e8d29c" if bool(ds.get("inspected", false)) else "#9fb3c8")
		if not bool(ds.get("inspected", false)):
			_act_btn(drow, "Inspect", "inspect_dossier", idx)
			_act_btn(drow, "Field Ledger Raid", "start_censor_raid", idx)
		elif not bool(ds.get("impeached", false)):
			_act_btn(drow, "Field Ledger Raid", "start_censor_raid", idx)
			if not bool(ds.get("extorted", false)):
				_act_btn(drow, "Extort Jade", "extort_lord", idx)
			_act_btn(drow, "Impeach & Seize", "impeach_lord", idx)

	var c3 := _card("Fengshen Kin Appointments", "Bestow Court posts onto ascended mortal descendants for +5 Merit/day each.")
	var frow := _chip_row(c3)
	_act_btn(frow, "Appoint Kin #1 (Thunder Envoy)", "appoint_fengshen", 0, "thunder_patrol_envoy")
	_act_btn(frow, "Appoint Kin #2 (Jade Scribe)", "appoint_fengshen", 1, "jade_ledger_scribe")
	for fa in d.get("fengshen", []):
		if fa is Dictionary:
			_chip_label(c3, "%s -> %s (+%d Merit/day)" % [str(fa.get("appointee_name", "")), str(fa.get("office_id", "")), int(fa.get("daily_merit_bonus", 5))], "#8ee8c8")


func _build_ministries_tab(d: Dictionary) -> void:
	var c1 := _card(
		"Six-Ministry Lower-World Decrees",
		"Strike mortal foes with Extinction Thunder, bless or curse spirit-veins, or summon Tianbing escorts."
	)
	var mrow := _chip_row(c1)
	_act_btn(mrow, "Extinction Thunder", "ministry_thunder", 0, "Black Wind Stronghold")
	_act_btn(mrow, "Bless Central Vein", "ministry_vein_bless", 0)
	_act_btn(mrow, "Curse Central Vein", "ministry_vein_curse", 0)
	_act_btn(mrow, "Summon Tianbing Escort", "summon_tianbing")
	_act_btn(mrow, "Bribe Censor Auditor", "bribe_censor")

	var c2 := _card(
		"Yaochi Peach Heist & Lingxiao Throne Gauntlet",
		"Active Raid: %s | Heists Won: %d | Sovereign Crowned: %s" % [
			str(d.get("active_raid", "")) if str(d.get("active_raid", "")) != "" else "None",
			int(d.get("yaochi_heists_won", 0)),
			"YES" if bool(d.get("sovereign_crowned", false)) else "No",
		]
	)
	var rrow := _chip_row(c2)
	_act_btn(rrow, "Attend Peach Banquet", "peach_banquet")
	_act_btn(rrow, "Enter Yaochi/Bagua Heist Map", "enter_yaochi_heist")
	_act_btn(rrow, "Enter Lingxiao Throne Gauntlet", "enter_lingxiao_gauntlet")
	if str(d.get("active_raid", "")) != "":
		_act_btn(rrow, "Loot Vault Fixture", "loot_vault")
		_act_btn(rrow, "Exit Raid Map", "exit_raid")


func _build_fiefs_tab(d: Dictionary) -> void:
	var c1 := _card(
		"Mortal Faith Shrines (Xianghuo)",
		"Incense Power: %d | Faith Shield: %d/%d | Shrines: %d" % [
			int(d.get("incense_power", 0)),
			int(d.get("faith_shield_hp", 0)),
			int(d.get("faith_shield_max", 0)),
			int(d.get("faith_fiefdoms", 0)),
		]
	)
	var srow := _chip_row(c1)
	_act_btn(srow, "Consecrate Shrine #0", "consecrate_shrine", 0)
	_act_btn(srow, "Consecrate Shrine #1", "consecrate_shrine", 1)
	_act_btn(srow, "Condense Golden-Body Shield (20)", "spend_xianghuo", 0)
	_act_btn(srow, "Breakthrough Clarity (20)", "spend_xianghuo", 1)
	_act_btn(srow, "Bless Clan Rep (20)", "spend_xianghuo", 2)
	for sh in d.get("faith_shrines", []):
		if sh is Dictionary:
			var shrow := _chip_row(c1)
			var crisis := str(sh.get("crisis", ""))
			_chip_label(shrow, "%s (%d devotees)%s" % [
				str(sh.get("site_name", "")),
				int(sh.get("devotees", 0)),
				" [CRISIS: " + crisis + "]" if crisis != "" else "",
			], "#ff9e96" if crisis != "" else "#8ee8c8")
			_act_btn(shrow, "Miracle (10)", "miracle_shrine", int(sh.get("site_id", 0)))

	var c2 := _card(
		"Mortal Descent & Time Dilation",
		"Mode: %s | Rejection Strikes: %d | Current Dilation: 1:%d" % [
			str(d.get("descent_label", "")),
			int(d.get("rejection_strikes", 0)),
			int(d.get("configured_dilation", 12)),
		]
	)
	var drow := _chip_row(c2)
	_act_btn(drow, "Descend as Avatar (Safe)", "descend_avatar")
	_act_btn(drow, "Descend True Body (Risk!)", "descend_true_body")
	_act_btn(drow, "Ascend Back to Heaven", "ascend_return")
	_act_btn(drow, "Dilation 1:12", "set_dilation", 12)
	_act_btn(drow, "Dilation 1:36", "set_dilation", 36)
	_act_btn(drow, "Dilation 1:60", "set_dilation", 60)


func _build_diyu_tab(d: Dictionary) -> void:
	var c1 := _card(
		"Ten-Hall Diyu & Six-Paths Reincarnation",
		"In Yellow Springs: %s | Souls Rescued: %d | Reincarnation Cycle: %d | Memory Awakened: %d%%" % [
			"Yes" if bool(d.get("in_diyu", false)) else "No",
			int(d.get("souls_rescued", 0)),
			int(d.get("reincarnation_cycle", 0)),
			int(d.get("awakened_memory_pct", 0)),
		]
	)
	var rrow := _chip_row(c1)
	_act_btn(rrow, "Rescue Ancestor from Book of Life", "diyu_rescue")
	_act_btn(rrow, "Reincarnate (Sealed Memories)", "diyu_reincarnate")
