extends RefCounted
## Landscape Split-Seal Plaque Ceremony Popup (`z_index = 48`) for Breakthroughs, Limit Breaks & Sect Induction.

var host_ctrl: Control
var ui_theme
var on_dismissed: Callable

const MAX_EMBLEM_CACHE := 24
var _emblem_cache: Dictionary = {}
var scene_overlay: ColorRect
var scene_panel: PanelContainer
var scene_seal_box: PanelContainer
var scene_emblem_rect: TextureRect
var scene_badge_row: VBoxContainer
var scene_title_lbl: Label
var scene_sub_lbl: Label
var scene_flavor_lbl: Label
var scene_stats_grid: GridContainer
var scene_tail_box: VBoxContainer
var scene_ok_btn: Button
var _scene_card_labels: Array = []


func setup(p_host: Control, p_theme, p_on_dismissed: Callable) -> void:
	host_ctrl = p_host
	ui_theme = p_theme
	on_dismissed = p_on_dismissed
	_build_scene_popup()


func is_open() -> bool:
	return scene_panel != null and scene_panel.visible


func bring_to_front() -> void:
	if scene_overlay != null:
		scene_overlay.move_to_front()
	if scene_panel != null:
		scene_panel.move_to_front()


func _make_emblem_texture(icon_kind: String) -> ImageTexture:
	var key: String = icon_kind
	if key != "body" and key != "soul" and key != "sect" and key != "limit_break" and key != "scroll":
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
	elif key == "limit_break":
		bg_c = Color.html("#260b06")
		sub_c = Color.html("#7a1d10")
		ring_c = Color.html("#ff8c3b")
		rim_c = Color.html("#ffd97d")
		core_c = Color.html("#fff7dc")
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
	elif key == "scroll":
		bg_c = Color.html("#240d0c")
		sub_c = Color.html("#6e221e")
		ring_c = Color.html("#f0805c")
		rim_c = Color.html("#f2da8c")
		core_c = Color.html("#fff5dc")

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
	elif key == "limit_break":
		# Shattered dark-iron shackles bursting outward from a radiant golden-bronze Asura fist
		for i in 20:
			var a: float = TAU * float(i) / 20.0
			var ray_c: Color = Color.html("#ffd97d") if i % 2 == 0 else Color.html("#ff5e2b")
			for s in range(9, 17):
				set_p.call(cx + int(round(cos(a) * float(s))), cy + int(round(sin(a) * float(s))), ray_c)
		# Four flying broken iron chain fragments at diagonals
		for diag in [Vector2(-1, -1), Vector2(1, -1), Vector2(-1, 1), Vector2(1, 1)]:
			var bx: int = cx + int(round(diag.x * 11.0))
			var by: int = cy + int(round(diag.y * 11.0))
			fill_r.call(bx - 2, by - 1, bx + 2, by + 1, Color.html("#232930"))
			fill_r.call(bx - 1, by - 1, bx + 1, by, Color.html("#7d8994"))
			set_p.call(bx - int(diag.x), by - int(diag.y), Color.html("#fff7dc"))
		# Shatter shock ring
		draw_ring.call(12, Color.html("#ffd97d"), 3)
	elif key == "scroll":
		# Crimson storyteller clapper & ivory scroll medallion
		fill_r.call(16, 15, 32, 33, Color.html("#f2da8c"))
		fill_r.call(18, 17, 30, 31, Color.html("#fff3d4"))
		fill_r.call(14, 14, 34, 16, Color.html("#8c3c26"))
		fill_r.call(14, 32, 34, 34, Color.html("#8c3c26"))
		fill_r.call(20, 20, 28, 21, Color.html("#5c241b"))
		fill_r.call(20, 23, 27, 24, Color.html("#8c3c26"))
		fill_r.call(20, 26, 28, 27, Color.html("#5c241b"))
		fill_r.call(30, 12, 32, 26, Color.html("#e04f3e"))
		set_p.call(31, 13, Color.html("#fff5dc"))
		# Radiant golden-bronze Asura fist
		fill_r.call(19, 28, 29, 36, Color.html("#1a0704"))
		fill_r.call(20, 28, 28, 35, Color.html("#a33a1a"))
		fill_r.call(21, 29, 27, 34, Color.html("#ff8c3b"))
		fill_r.call(20, 32, 28, 32, Color.html("#ffd97d"))
		fill_r.call(15, 14, 33, 28, Color.html("#1a0704"))
		fill_r.call(16, 15, 32, 27, Color.html("#e05e28"))
		fill_r.call(17, 16, 30, 23, Color.html("#ffd97d"))
		for kx_v in [18, 21, 24, 27]:
			var kx: int = int(kx_v)
			fill_r.call(kx, 15, kx + 1, 20, Color.html("#fff7dc"))
			set_p.call(kx + 2, 16, Color.html("#7a1d10"))
			set_p.call(kx + 2, 20, Color.html("#7a1d10"))
		fill_r.call(17, 23, 28, 26, Color.html("#ff5e2b"))
		fill_r.call(18, 23, 27, 24, Color.html("#fff7dc"))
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
	if _emblem_cache.size() >= MAX_EMBLEM_CACHE:
		var oldest := str(_emblem_cache.keys()[0])
		_emblem_cache.erase(oldest)
	_emblem_cache[key] = tex
	return tex


func _build_scene_popup() -> void:
	# Option B: Landscape Split-Seal Plaque Ceremony Modal (explicit positioning; zero CenterContainer anchor bugs)
	scene_overlay = ColorRect.new()
	scene_overlay.color = Color(0.01, 0.03, 0.05, 0.56)
	scene_overlay.mouse_filter = Control.MOUSE_FILTER_STOP
	scene_overlay.z_index = 48
	scene_overlay.visible = false
	host_ctrl.add_child(scene_overlay)

	scene_panel = ui_theme.make_panel(12, true, "vermilion")
	scene_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	scene_panel.z_index = 49
	scene_panel.visible = false
	scene_overlay.add_child(scene_panel)

	var hbox := HBoxContainer.new()
	hbox.add_theme_constant_override("separation", 12)
	scene_panel.add_child(hbox)

	# Left Seal Column
	scene_seal_box = ui_theme.make_card("vermilion", 10, 10)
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

	var body_scroll := ScrollContainer.new()
	body_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	body_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(body_scroll)
	vb.add_child(body_scroll)
	var body_vb := VBoxContainer.new()
	body_vb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	body_vb.add_theme_constant_override("separation", 6)
	body_scroll.add_child(body_vb)

	scene_flavor_lbl = ui_theme.make_label(10)
	scene_flavor_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	body_vb.add_child(scene_flavor_lbl)

	scene_stats_grid = GridContainer.new()
	scene_stats_grid.columns = 2
	scene_stats_grid.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scene_stats_grid.add_theme_constant_override("h_separation", 6)
	scene_stats_grid.add_theme_constant_override("v_separation", 5)
	body_vb.add_child(scene_stats_grid)

	scene_tail_box = VBoxContainer.new()
	scene_tail_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scene_tail_box.add_theme_constant_override("separation", 4)
	body_vb.add_child(scene_tail_box)

	scene_ok_btn = ui_theme.make_button("★ Continue on the Dao", 11, true, "vermilion")
	scene_ok_btn.pressed.connect(dismiss)
	vb.add_child(scene_ok_btn)


func dismiss() -> void:
	if scene_panel != null:
		scene_panel.visible = false
	if scene_overlay != null:
		scene_overlay.visible = false
	if on_dismissed.is_valid():
		on_dismissed.call()


func _infer_scene_icon(scene: Dictionary) -> String:
	var raw_icon: String = str(scene.get("icon", "")).to_lower()
	if raw_icon in ["qi", "body", "soul", "sect", "limit_break", "scroll"]:
		return raw_icon
	var low_title: String = str(scene.get("title", "")).to_lower()
	var low_kind: String = str(scene.get("kind", "")).to_lower()
	if low_kind in ["storyteller_chapter", "biguan_chronicle", "manual_assembled"]:
		return "scroll"
	if low_kind == "limit_break" or low_title.contains("limit shattered"):
		return "limit_break"
	if low_kind == "sect_induction":
		return "sect"
	if low_title.contains("soul") or low_title.contains("divine sense"):
		return "soul"
	if low_title.contains("body forged") or low_title.contains("ti xiu") or low_title.contains("marrow"):
		return "body"
	return "qi"


func layout() -> void:
	if scene_overlay == null or scene_panel == null:
		return
	var vp: Vector2 = host_ctrl.get_viewport_rect().size
	if vp.x <= 10.0 or vp.y <= 10.0:
		return
	# Pin host and backdrop explicitly with anchor=0 so Godot never doubles offsets on resize/show.
	host_ctrl.anchor_left = 0.0
	host_ctrl.anchor_top = 0.0
	host_ctrl.anchor_right = 0.0
	host_ctrl.anchor_bottom = 0.0
	host_ctrl.offset_left = 0.0
	host_ctrl.offset_top = 0.0
	host_ctrl.offset_right = vp.x
	host_ctrl.offset_bottom = vp.y
	host_ctrl.position = Vector2.ZERO
	host_ctrl.size = vp

	scene_overlay.anchor_left = 0.0
	scene_overlay.anchor_top = 0.0
	scene_overlay.anchor_right = 0.0
	scene_overlay.anchor_bottom = 0.0
	scene_overlay.offset_left = 0.0
	scene_overlay.offset_top = 0.0
	scene_overlay.offset_right = vp.x
	scene_overlay.offset_bottom = vp.y
	scene_overlay.position = Vector2.ZERO
	scene_overlay.size = vp

	var pw: float = clampf(vp.x * 0.78, 380.0, 560.0)
	pw = minf(pw, vp.x - 16.0)
	var right_w: float = maxf(180.0, pw - 142.0 - 40.0)
	var card_w: float = maxf(88.0, (right_w - 26.0) * 0.5)
	if scene_title_lbl != null:
		scene_title_lbl.custom_minimum_size.x = right_w
	if scene_sub_lbl != null:
		scene_sub_lbl.custom_minimum_size.x = right_w
	if scene_flavor_lbl != null:
		scene_flavor_lbl.custom_minimum_size.x = right_w
	for entry in _scene_card_labels:
		if entry is Dictionary:
			var lbl: Label = entry.get("lbl") as Label
			if is_instance_valid(lbl):
				var is_tail: bool = bool(entry.get("tail", false))
				lbl.custom_minimum_size.x = maxf(120.0, right_w - 18.0) if is_tail else card_w

	scene_panel.anchor_left = 0.0
	scene_panel.anchor_top = 0.0
	scene_panel.anchor_right = 0.0
	scene_panel.anchor_bottom = 0.0
	scene_panel.custom_minimum_size = Vector2(pw, 0.0)
	var ps: Vector2 = scene_panel.get_combined_minimum_size()
	ps.x = maxf(ps.x, pw)
	ps.x = minf(ps.x, vp.x - 12.0)
	ps.y = minf(ps.y, vp.y - 12.0)
	var ppos := Vector2(floorf((vp.x - ps.x) * 0.5), floorf(maxf(6.0, (vp.y - ps.y) * 0.5)))
	scene_panel.offset_left = ppos.x
	scene_panel.offset_top = ppos.y
	scene_panel.offset_right = ppos.x + ps.x
	scene_panel.offset_bottom = ppos.y + ps.y
	scene_panel.position = ppos
	scene_panel.size = ps


func show_scene(scene: Dictionary) -> void:
	host_ctrl.visible = true
	scene_overlay.visible = true
	scene_panel.visible = true
	host_ctrl.move_to_front()
	scene_overlay.move_to_front()
	scene_panel.move_to_front()

	var icon_kind: String = _infer_scene_icon(scene)
	var accent: Color = Color.html("#35dbae")
	var border_c: Color = Color.html("#caa95c")
	var bg_c: Color = Color.html("#0a151b")
	var seal_bg: Color = Color.html("#071015")
	if icon_kind == "body":
		accent = Color.html("#eb5e3c")
	elif icon_kind == "limit_break":
		accent = Color.html("#ff8c3b")
		border_c = Color.html("#ffd97d")
		bg_c = Color.html("#1a0a07")
		seal_bg = Color.html("#120503")
	elif icon_kind == "soul":
		accent = Color.html("#a87bf5")
	elif icon_kind == "sect":
		accent = Color.html("#caa95c")
	elif icon_kind == "scroll":
		accent = Color.html("#f0805c")
		border_c = Color.html("#f2da8c")
		bg_c = Color.html("#1b0c0c")
		seal_bg = Color.html("#120707")

	# Explicit post-palette styling so magenta fallback can never occur
	ui_theme.set_panel_bg(scene_panel, bg_c, border_c)
	ui_theme.set_panel_bg(scene_seal_box, seal_bg, accent if icon_kind == "limit_break" else Color.html("#2a4852"))
	scene_emblem_rect.texture = _make_emblem_texture(icon_kind)

	scene_title_lbl.text = str(scene.get("title", "Breakthrough"))
	scene_title_lbl.add_theme_color_override("font_color", Color.html("#ffd97d") if icon_kind == "limit_break" else Color.html("#f2da8c"))
	scene_sub_lbl.text = str(scene.get("subtitle", ""))
	scene_sub_lbl.add_theme_color_override("font_color", accent)
	scene_flavor_lbl.text = "“%s”" % str(scene.get("flavor", ""))
	scene_flavor_lbl.add_theme_color_override("font_color", Color.html("#d8c8be") if icon_kind == "limit_break" else Color.html("#b8cdd3"))
	ui_theme.restyle_button(
		scene_ok_btn,
		bg_c,
		Color.html("#3a1b12") if icon_kind == "limit_break" else Color.html("#21362e"),
		border_c,
		Color.html("#fff3cc") if icon_kind == "limit_break" else Color.html("#f2da8c"),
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
		sb.bg_color = Color.html("#2e130c") if icon_kind == "limit_break" else Color.html("#16282e")
		sb.border_color = accent
		sb.set_border_width_all(1)
		sb.set_corner_radius_all(0)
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
		bl.add_theme_color_override("font_color", Color.html("#ffd97d") if icon_kind == "limit_break" else Color.html("#f2da8c"))
		chip.add_child(bl)
		scene_badge_row.add_child(chip)

	for ch in scene_stats_grid.get_children():
		scene_stats_grid.remove_child(ch)
		ch.queue_free()
	if scene_tail_box != null:
		for ch in scene_tail_box.get_children():
			scene_tail_box.remove_child(ch)
			ch.queue_free()
	_scene_card_labels.clear()
	var lines: Array = scene.get("lines", [])
	var odd_tail: bool = lines.size() >= 3 and (lines.size() % 2 == 1)
	for li in lines.size():
		var raw_line: String = str(lines[li])
		var is_tail: bool = odd_tail and li == lines.size() - 1 and scene_tail_box != null
		var card := PanelContainer.new()
		card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		var csb := StyleBoxFlat.new()
		csb.bg_color = Color.html("#220e09") if icon_kind == "limit_break" else Color.html("#0e1d24")
		csb.border_color = Color.html("#7a371e") if icon_kind == "limit_break" else Color.html("#264550")
		csb.set_border_width_all(1)
		csb.set_corner_radius_all(0)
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
			kl.add_theme_color_override("font_color", Color.html("#d4a485") if icon_kind == "limit_break" else Color.html("#8da6ad"))
			cvb.add_child(kl)
			var vl: Label = ui_theme.make_label(10)
			vl.text = raw_line.substr(colon_idx + 1).strip_edges()
			vl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			vl.add_theme_color_override("font_color", Color.html("#fff5e6") if icon_kind == "limit_break" else Color.html("#eef6f8"))
			cvb.add_child(vl)
			_scene_card_labels.append({"lbl": vl, "tail": is_tail})
		else:
			var ll: Label = ui_theme.make_label(10)
			ll.text = raw_line
			ll.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			ll.add_theme_color_override("font_color", Color.html("#f5dfd0") if icon_kind == "limit_break" else Color.html("#cfe2e6"))
			cvb.add_child(ll)
			_scene_card_labels.append({"lbl": ll, "tail": is_tail})
		if is_tail:
			scene_tail_box.add_child(card)
		else:
			scene_stats_grid.add_child(card)

	layout()
	host_ctrl.call_deferred("_layout_scene_popup")


func cleanup_refs() -> void:
	_emblem_cache.clear()
	_scene_card_labels.clear()
	host_ctrl = null
	ui_theme = null
	on_dismissed = Callable()
