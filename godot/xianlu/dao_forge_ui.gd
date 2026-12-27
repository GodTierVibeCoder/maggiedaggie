extends RefCounted
## Extracted Phase 18 5-Layer Modular Dao Art Forge card builder, live VFX preview,
## and 7x7 tactical AoE / 6-node meridian circulation wheel preview.

class VfxPreviewWidget extends Control:
	var motif: String = "sword_crescent"
	var accent: Color = Color.html("#45d9e8")
	var _t: float = 0.0
	var _accum: float = 0.0
	func _ready() -> void:
		custom_minimum_size = Vector2(80, 48)
		mouse_filter = Control.MOUSE_FILTER_IGNORE
	func _process(delta: float) -> void:
		if not is_visible_in_tree():
			return
		_t += delta
		_accum += delta
		if _accum >= 0.04:
			_accum = 0.0
			queue_redraw()
	func _draw() -> void:
		var w := size.x
		var h := size.y
		draw_rect(Rect2(0, 0, w, h), Color.html("#0e131b"), true)
		draw_rect(Rect2(0, 0, w, h), Color.html("#c4a256"), false, 1.0)
		var c := Vector2(w * 0.5, h * 0.5)
		var phase := fposmod(_t * 1.4, 1.0)
		var a := 1.0 - phase * 0.65
		match motif:
			"jagged_lightning":
				var p0 := Vector2(8, h * 0.5)
				var p1 := Vector2(w - 8, h * 0.5)
				var prev := p0
				for si in range(1, 6):
					var pt := p0.lerp(p1, float(si) / 5.0)
					if si < 5:
						pt.y += sin(float(si) * 3.1 + _t * 9.0) * 8.0
					draw_line(prev, pt, Color(accent.r, accent.g, accent.b, a), 3.0)
					draw_line(prev, pt, Color(1, 1, 1, a), 1.2)
					prev = pt
			"lotus_bloom":
				var rad := 5.0 + phase * 12.0
				draw_arc(c, rad, 0.0, TAU, 20, Color(accent.r, accent.g, accent.b, a), 2.0)
				for pi in 8:
					var ang := float(pi) * (TAU / 8.0) + _t
					draw_circle(c + Vector2(cos(ang), sin(ang)) * rad * 0.9, 2.8, Color(accent.r, accent.g, accent.b, a))
			"flame_wave":
				for fi in 6:
					var fx := 10.0 + float(fi) * 10.5
					var fy := h * 0.65 - absf(sin(_t * 5.0 + float(fi))) * 16.0
					draw_rect(Rect2(fx, fy, 6, 12), Color(accent.r, accent.g, accent.b, a), true)
					draw_rect(Rect2(fx + 1.5, fy + 2, 3, 6), Color(1, 0.96, 0.72, a), true)
			"phantom_dash":
				for gi in 4:
					var gx := 10.0 + float(gi) * 15.0 + phase * 5.0
					draw_rect(Rect2(gx, h * 0.25, 9, h * 0.5), Color(accent.r, accent.g, accent.b, 0.2 + float(gi) * 0.2), true)
			"void_shockwave":
				var vr := 4.0 + phase * 20.0
				draw_arc(c, vr, 0.0, TAU, 24, Color(accent.r, accent.g, accent.b, a), 2.5)
				draw_arc(c, vr * 0.6, 0.0, TAU, 20, Color(1, 1, 1, a * 0.7), 1.5)
			"frost_lance":
				var lx := 8.0 + phase * (w - 26.0)
				draw_line(Vector2(8, h * 0.5), Vector2(lx + 14, h * 0.5), Color(accent.r, accent.g, accent.b, a), 4.0)
				draw_line(Vector2(8, h * 0.5), Vector2(lx + 14, h * 0.5), Color(1, 1, 1, a), 1.5)
			"blood_slash":
				draw_arc(c, 15.0, -1.1, 1.3, 18, Color(accent.r, accent.g, accent.b, a), 4.5)
				draw_arc(c, 15.0, -1.0, 1.1, 18, Color(1, 0.85, 0.85, a), 1.5)
			"ink_seal":
				draw_rect(Rect2(c.x - 11, c.y - 11, 22, 22), Color(accent.r, accent.g, accent.b, a), false, 2.0)
				draw_line(c + Vector2(-7, -7), c + Vector2(7, 7), Color(accent.r, accent.g, accent.b, a), 1.8)
				draw_line(c + Vector2(7, -7), c + Vector2(-7, 7), Color(accent.r, accent.g, accent.b, a), 1.8)
			_:
				var ang0 := -1.2 + phase * 0.8
				draw_arc(c, 14.0, ang0, ang0 + 2.0, 16, Color(accent.r, accent.g, accent.b, a), 4.0)
				draw_arc(c, 14.0, ang0 + 0.1, ang0 + 1.9, 16, Color(1, 1, 1, a), 1.5)


class TacticalGridPreview extends Control:
	var is_scripture: bool = false
	var delivery: String = "single_strike"
	var preview_cells: Array = []
	var preview_target: Vector2i = Vector2i(1, 0)
	var meridians: Array = []
	var reverse_circulated: bool = false
	var accent: Color = Color.html("#45d9e8")
	var compact: bool = false
	var _t: float = 0.0
	var _accum: float = 0.0
	const NODE_ORDER := ["ren_vessel", "heart", "lung", "du_vessel", "kidney", "liver"]
	const NODE_SHORT := ["Ren", "Hrt", "Lng", "Du", "Kdn", "Lvr"]
	func _ready() -> void:
		var side := 72.0 if compact else 88.0
		custom_minimum_size = Vector2(side, side)
		mouse_filter = Control.MOUSE_FILTER_IGNORE
	func _process(delta: float) -> void:
		if not is_visible_in_tree():
			return
		_t += delta
		_accum += delta
		if _accum >= 0.05:
			_accum = 0.0
			queue_redraw()
	func _draw() -> void:
		var w := size.x
		var h := size.y
		draw_rect(Rect2(0, 0, w, h), Color.html("#0e131b"), true)
		draw_rect(Rect2(0, 0, w, h), Color.html("#c4a256"), false, 1.0)
		var pulse := 0.55 + 0.35 * sin(_t * 4.0)
		if is_scripture:
			var c := Vector2(w * 0.5, h * 0.5)
			var r := minf(w, h) * 0.34
			var ring_col := Color.html("#e84a48") if reverse_circulated else Color(accent.r, accent.g, accent.b, 0.7)
			draw_arc(c, r, 0.0, TAU, 28, Color(ring_col.r, ring_col.g, ring_col.b, 0.35), 1.5)
			var spin := (-_t * 2.2) if reverse_circulated else (_t * 1.4)
			var orb := c + Vector2(cos(spin), sin(spin)) * r
			draw_circle(orb, 3.0, ring_col)
			if reverse_circulated:
				draw_arc(c, r * 0.62, spin, spin + PI * 1.2, 16, Color(0.95, 0.32, 0.30, pulse * 0.8), 1.4)
			for i in range(NODE_ORDER.size()):
				var ang := -PI * 0.5 + float(i) * (TAU / 6.0)
				var pt := c + Vector2(cos(ang), sin(ang)) * r
				var active := meridians.has(NODE_ORDER[i])
				var fill := Color(accent.r, accent.g, accent.b, 0.95) if active else Color.html("#273440")
				var rad := 5.5 if active else 3.8
				draw_circle(pt, rad, fill)
				if active:
					draw_arc(pt, rad + 2.0, 0.0, TAU, 12, Color(1, 0.92, 0.62, pulse), 1.1)
			draw_circle(c, 4.0, Color.html("#f2da8c"))
			return

		var pad := 4.0
		var cell := (minf(w, h) - pad * 2.0) / 7.0
		var ox := (w - cell * 7.0) * 0.5
		var oy := (h - cell * 7.0) * 0.5
		for gy in range(7):
			for gx in range(7):
				var rx := ox + float(gx) * cell
				var ry := oy + float(gy) * cell
				draw_rect(Rect2(rx + 0.5, ry + 0.5, cell - 1.0, cell - 1.0), Color.html("#15202b"), true)
		var prev_chain := Vector2(ox + 3.5 * cell, oy + 3.5 * cell)
		for idx in range(preview_cells.size()):
			var pt_raw = preview_cells[idx]
			if pt_raw is Array and pt_raw.size() >= 2:
				var dx := int(pt_raw[0])
				var dy := int(pt_raw[1])
				var gx := 3 + dx
				var gy := 3 + dy
				if gx >= 0 and gx < 7 and gy >= 0 and gy < 7:
					var rect := Rect2(ox + float(gx) * cell + 0.5, oy + float(gy) * cell + 0.5, cell - 1.0, cell - 1.0)
					draw_rect(rect, Color(accent.r, accent.g, accent.b, 0.28 + pulse * 0.35), true)
					draw_rect(rect, Color(accent.r, accent.g, accent.b, 0.9), false, 1.0)
					if delivery == "chain_arc":
						var cur := rect.get_center()
						draw_line(prev_chain, cur, Color(1.0, 0.96, 0.72, 0.85), 1.4)
						prev_chain = cur
		# Caster cell at (3, 3)
		var caster_c := Vector2(ox + 3.5 * cell, oy + 3.5 * cell)
		draw_circle(caster_c, cell * 0.34, Color.html("#f2da8c"))
		# Directional arrow for Dash / Piercing Line
		if delivery == "dash_through" or delivery == "piercing_line":
			var tx := ox + (3.5 + float(preview_target.x)) * cell
			var ty := oy + (3.5 + float(preview_target.y)) * cell
			draw_line(caster_c, Vector2(tx, ty), Color(1, 1, 1, 0.85), 1.5)
		# Target crosshair
		var tgx := 3 + preview_target.x
		var tgy := 3 + preview_target.y
		if tgx >= 0 and tgx < 7 and tgy >= 0 and tgy < 7 and !(preview_target.x == 0 and preview_target.y == 0):
			var tc := Vector2(ox + (float(tgx) + 0.5) * cell, oy + (float(tgy) + 0.5) * cell)
			var hr := cell * 0.35
			draw_line(tc + Vector2(-hr, 0), tc + Vector2(hr, 0), Color(1, 0.95, 0.7, 0.95), 1.2)
			draw_line(tc + Vector2(0, -hr), tc + Vector2(0, hr), Color(1, 0.95, 0.7, 0.95), 1.2)


static func _build_spec_dict(host, is_scripture: bool) -> Dictionary:
	return {
		"name": host._forge_name_text.strip_edges(),
		"kind": host._forge_kind,
		"dao": host._forge_dao,
		"element": null if host._forge_element == "auto" else host._forge_element,
		"delivery": null if is_scripture else host._forge_delivery,
		"payloads": [] if is_scripture else host._forge_payloads,
		"vows": [] if is_scripture else host._forge_vows,
		"power_scale": host._forge_power_scale,
		"bonus_range": host._forge_bonus_range,
		"extra_qi_cost": host._forge_extra_qi,
		"meridian_focus": host._forge_meridians if is_scripture else [],
		"dao_law": host._forge_dao_law if is_scripture else "balanced",
		"reverse_circulated": is_scripture and host._forge_reverse,
		"vfx_motif": host._forge_vfx_motif,
		"vfx_color": host._forge_vfx_color,
		"callout": host._forge_callout.strip_edges(),
	}


static func build_forge_card(host, d: Dictionary) -> Dictionary:
	var forge: Dictionary = d.get("custom_arts_forge", {})
	var can_martial: bool = bool(forge.get("can_forge_martial", false))
	var can_method: bool = bool(forge.get("can_forge_method", false))
	var qi_cur: int = int(forge.get("qi_cur", int(d.get("qi", 0))))
	var qi_max: int = int(d.get("max_qi", qi_cur))
	var forge_cost: int = int(forge.get("forge_cost", 6))
	var revise_cost: int = int(forge.get("revise_cost", 5))
	var blank_slips: int = int(forge.get("blank_slips", 0))
	var art_kinds: Array = forge.get("art_kinds", [])
	var elements: Array = forge.get("elements", [])
	var daos: Array = forge.get("daos", [])
	var founded: Array = forge.get("founded", [])
	var presets: Array = forge.get("presets", [])

	if host._forge_dao.is_empty() and !daos.is_empty() and daos[0] is Dictionary:
		host._forge_dao = str(daos[0].get("id", "sword"))

	var sel_dao: Dictionary = {}
	for dv in daos:
		if dv is Dictionary and str(dv.get("id", "")) == host._forge_dao:
			sel_dao = dv
			break
	if sel_dao.is_empty() and !daos.is_empty() and daos[0] is Dictionary:
		sel_dao = daos[0]
		host._forge_dao = str(sel_dao.get("id", "sword"))

	var sel_kind_label := "Martial Strike"
	var sel_requires_core := false
	for kv in art_kinds:
		if kv is Dictionary and str(kv.get("id", "")) == host._forge_kind:
			sel_kind_label = str(kv.get("label", sel_kind_label))
			sel_requires_core = bool(kv.get("requires_core", false))
			break
	host._forge_kind_label_cur = sel_kind_label
	host._forge_cost_cur = forge_cost

	var compact_vp: bool = host.get_viewport_rect().size.y < 440.0

	# 1. Custom Dao Art Synthesis Forge Card
	var fcard: PanelContainer = host.ui_theme.make_card("jade", 8, 8)
	fcard.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	host.right_vbox.add_child(fcard)

	var fv := VBoxContainer.new()
	fv.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	fv.add_theme_constant_override("separation", 5)
	fcard.add_child(fv)

	var fhdr := VBoxContainer.new()
	fhdr.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	fhdr.add_theme_constant_override("separation", 1)
	fv.add_child(fhdr)

	var ftitle: Label = host.ui_theme.make_label(13)
	ftitle.autowrap_mode = TextServer.AUTOWRAP_OFF
	ftitle.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	ftitle.text = "5-Layer Modular Dao Art Forge"
	ftitle.add_theme_color_override("font_color", Color.html("#f2da8c"))
	fhdr.add_child(ftitle)

	var founded_count: int = int(forge.get("founded_count", founded.size()))
	var founded_cap: int = int(forge.get("founded_cap", 2))
	var cooldown_days: int = int(forge.get("cooldown_days_left", 0))
	var max_overflow: int = int(forge.get("max_overflow", 45))
	var cd_txt: String = "Ready" if cooldown_days <= 0 else ("%dd" % cooldown_days)

	var fmeta: Label = host.ui_theme.make_label(10)
	fmeta.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	fmeta.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	fmeta.text = "Qi: %d/%d | Founded: %d/%d | Cooldown: %s | Slips: %d" % [qi_cur, qi_max, founded_count, founded_cap, cd_txt, blank_slips]
	fmeta.add_theme_color_override("font_color", Color.html("#8cdcd2"))
	fhdr.add_child(fmeta)

	# Quick Archetype Presets strip
	if !presets.is_empty():
		var pr_hdr: Label = host.ui_theme.make_label(10)
		pr_hdr.text = "Quick Archetype Presets:"
		pr_hdr.add_theme_color_override("font_color", Color.html("#8cdcd2"))
		fv.add_child(pr_hdr)
		var pr_flow := HFlowContainer.new()
		pr_flow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		pr_flow.add_theme_constant_override("h_separation", 4)
		pr_flow.add_theme_constant_override("v_separation", 4)
		for pv_item in presets:
			if pv_item is Dictionary:
				var pdict: Dictionary = pv_item
				var pr_btn: Button = host.ui_theme.make_button(str(pdict.get("label", "Preset")), 9, false, "jade")
				pr_btn.focus_mode = Control.FOCUS_NONE
				pr_btn.tooltip_text = str(pdict.get("summary", ""))
				pr_btn.pressed.connect(func() -> void:
					host._release_forge_focus()
					host._forge_kind = str(pdict.get("kind", "martial_strike"))
					host._forge_delivery = str(pdict.get("delivery", "single_strike"))
					host._forge_dao = str(pdict.get("dao", "sword"))
					host._forge_element = str(pdict.get("element", "auto"))
					host._forge_payloads.clear()
					for x in pdict.get("payloads", []):
						host._forge_payloads.append(str(x))
					host._forge_vows.clear()
					for x in pdict.get("vows", []):
						host._forge_vows.append(str(x))
					host._forge_power_scale = int(pdict.get("power_scale", 100))
					host._forge_bonus_range = int(pdict.get("bonus_range", 0))
					host._forge_extra_qi = int(pdict.get("extra_qi_cost", 0))
					host._forge_meridians.clear()
					for x in pdict.get("meridian_focus", []):
						host._forge_meridians.append(str(x))
					host._forge_dao_law = str(pdict.get("dao_law", "balanced"))
					host._forge_reverse = bool(pdict.get("reverse_circulated", false))
					host._forge_vfx_motif = str(pdict.get("vfx_motif", "sword_crescent"))
					host._forge_vfx_color = int(pdict.get("vfx_color", 30))
					host._forge_name_text = ""
					host._forge_callout = ""
					host._last_raw_key = ""
					host.refresh()
				)
				pr_flow.add_child(pr_btn)
		fv.add_child(pr_flow)

	var deliveries: Array = forge.get("deliveries", [])
	var payloads: Array = forge.get("payloads", [])
	var vows: Array = forge.get("vows", [])
	var dao_laws: Array = forge.get("dao_laws", [])
	var meridians: Array = forge.get("meridians", [])
	var vfx_motifs: Array = forge.get("vfx_motifs", [])
	var vfx_colors: Array = forge.get("vfx_colors", [])
	var is_scripture: bool = (host._forge_kind == "cultivation_method")

	var khdr: Label = host.ui_theme.make_label(10)
	khdr.text = "Layer 1: Delivery Shape (or Scripture):"
	khdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	fv.add_child(khdr)

	var kflow := HFlowContainer.new()
	kflow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	kflow.add_theme_constant_override("h_separation", 4)
	kflow.add_theme_constant_override("v_separation", 4)
	for dv_item in deliveries:
		if dv_item is Dictionary:
			var did_s: String = str(dv_item.get("id", "single_strike"))
			var d_lbl: String = "%s (%d)" % [str(dv_item.get("label", did_s)), int(dv_item.get("cost", 15))]
			var active_d: bool = (!is_scripture and host._forge_delivery == did_s)
			var kb: Button = host.ui_theme.make_button(d_lbl, 10, active_d, "jade")
			kb.focus_mode = Control.FOCUS_NONE
			kb.tooltip_text = str(dv_item.get("summary", ""))
			kb.pressed.connect(func() -> void:
				host._release_forge_focus()
				host._forge_delivery = did_s
				if did_s == "single_strike" or did_s == "cleave_arc" or did_s == "nova_ring":
					host._forge_kind = "martial_strike"
				elif did_s == "dash_through":
					host._forge_kind = "footwork_leap"
				elif did_s == "self_pulse":
					host._forge_kind = "guard_heal"
					# Prune payloads incompatible with Self Pulse
					var keep: Array[String] = []
					for pid_k in host._forge_payloads:
						for pchk in payloads:
							if pchk is Dictionary and str(pchk.get("id", "")) == pid_k and pchk.get("self_pulse_summary", null) != null:
								keep.append(pid_k)
								break
					host._forge_payloads = keep
				else:
					host._forge_kind = "qi_bolt"
				host._last_raw_key = ""
				host.refresh()
			)
			kflow.add_child(kb)
	var m_lbl: String = "Scripture" + ("" if can_method else " [Core+]")
	var mbtn: Button = host.ui_theme.make_button(m_lbl, 10, is_scripture, "jade")
	mbtn.focus_mode = Control.FOCUS_NONE
	mbtn.tooltip_text = "Original idle cultivation scripture (requires Core Formation+)."
	mbtn.pressed.connect(func() -> void:
		host._release_forge_focus()
		host._forge_kind = "cultivation_method"
		host._last_raw_key = ""
		host.refresh()
	)
	kflow.add_child(mbtn)
	fv.add_child(kflow)

	var dhdr: Label = host.ui_theme.make_label(10)
	dhdr.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	dhdr.text = "2. Dao Path (sorted by comprehension):"
	dhdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	fv.add_child(dhdr)

	var dflow := HFlowContainer.new()
	dflow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	dflow.add_theme_constant_override("h_separation", 4)
	dflow.add_theme_constant_override("v_separation", 4)
	for dv in daos:
		if dv is Dictionary:
			var did: String = str(dv.get("id", ""))
			var dlbl: String = "%s (%d)" % [str(dv.get("short_label", did)), int(dv.get("points", 0))]
			var db: Button = host.ui_theme.make_button(dlbl, 10, did == host._forge_dao, "jade")
			db.focus_mode = Control.FOCUS_NONE
			db.tooltip_text = str(dv.get("name", did))
			db.pressed.connect(func() -> void:
				host._release_forge_focus()
				host._forge_dao = did
				host._last_raw_key = ""
				host.refresh()
			)
			dflow.add_child(db)
	fv.add_child(dflow)

	var ehdr: Label = host.ui_theme.make_label(10)
	ehdr.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	ehdr.text = "3. Five-Element Affinity:"
	ehdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	fv.add_child(ehdr)

	var eflow := HFlowContainer.new()
	eflow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	eflow.add_theme_constant_override("h_separation", 4)
	eflow.add_theme_constant_override("v_separation", 4)
	for ev in elements:
		if ev is Dictionary:
			var eid: String = str(ev.get("id", "auto"))
			var eb: Button = host.ui_theme.make_button(str(ev.get("label", eid)), 10, eid == host._forge_element, "jade")
			eb.focus_mode = Control.FOCUS_NONE
			eb.pressed.connect(func() -> void:
				host._release_forge_focus()
				host._forge_element = eid
				host._last_raw_key = ""
				host.refresh()
			)
			eflow.add_child(eb)
	fv.add_child(eflow)

	if !is_scripture:
		var is_self_pulse: bool = (host._forge_delivery == "self_pulse")
		var phdr: Label = host.ui_theme.make_label(10)
		phdr.text = "Layer 2: Self-Pulse Riders (up to 3):" if is_self_pulse else "Layer 2: Combat & Terrain Payloads (up to 3):"
		phdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
		fv.add_child(phdr)
		var pflow := HFlowContainer.new()
		pflow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		pflow.add_theme_constant_override("h_separation", 4)
		pflow.add_theme_constant_override("v_separation", 4)
		for pv in payloads:
			if pv is Dictionary:
				var sp_tip = pv.get("self_pulse_summary", null)
				if is_self_pulse and sp_tip == null:
					continue
				var pid: String = str(pv.get("id", ""))
				var plbl: String = "%s (%d)" % [str(pv.get("label", pid)), int(pv.get("cost", 16))]
				var psel: bool = host._forge_payloads.has(pid)
				var pb: Button = host.ui_theme.make_button(plbl, 9, psel, "jade")
				pb.focus_mode = Control.FOCUS_NONE
				pb.tooltip_text = str(sp_tip) if is_self_pulse else str(pv.get("summary", ""))
				pb.pressed.connect(func() -> void:
					host._release_forge_focus()
					if host._forge_payloads.has(pid):
						host._forge_payloads.erase(pid)
					elif host._forge_payloads.size() < 3:
						host._forge_payloads.append(pid)
					host._last_raw_key = ""
					host.refresh()
				)
				pflow.add_child(pb)
		fv.add_child(pflow)

		var vhdr: Label = host.ui_theme.make_label(10)
		vhdr.text = "Layer 3: Power Tuning & Dao Vows (up to 2, +Budget):"
		vhdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
		fv.add_child(vhdr)
		var tflow := HFlowContainer.new()
		tflow.add_theme_constant_override("h_separation", 4)
		tflow.add_theme_constant_override("v_separation", 4)
		for sc in [80, 100, 120, 140, 160]:
			var sc_i: int = sc
			var sb: Button = host.ui_theme.make_button("%d%%" % sc_i, 9, host._forge_power_scale == sc_i, "jade")
			sb.focus_mode = Control.FOCUS_NONE
			sb.pressed.connect(func() -> void:
				host._forge_power_scale = sc_i; host._last_raw_key = ""; host.refresh()
			)
			tflow.add_child(sb)
		for rng_b in [0, 1, 2, 3]:
			var rb_i: int = rng_b
			var rbtn: Button = host.ui_theme.make_button("+%dRng" % rb_i, 9, host._forge_bonus_range == rb_i, "jade")
			rbtn.focus_mode = Control.FOCUS_NONE
			rbtn.pressed.connect(func() -> void:
				host._forge_bonus_range = rb_i; host._last_raw_key = ""; host.refresh()
			)
			tflow.add_child(rbtn)
		for xqi in [0, 2, 4, 6]:
			var xqi_i: int = xqi
			var qbtn: Button = host.ui_theme.make_button("+%dQi" % xqi_i, 9, host._forge_extra_qi == xqi_i, "jade")
			qbtn.focus_mode = Control.FOCUS_NONE
			qbtn.pressed.connect(func() -> void:
				host._forge_extra_qi = xqi_i; host._last_raw_key = ""; host.refresh()
			)
			tflow.add_child(qbtn)
		fv.add_child(tflow)

		var vflow := HFlowContainer.new()
		vflow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		vflow.add_theme_constant_override("h_separation", 4)
		vflow.add_theme_constant_override("v_separation", 4)
		for vv in vows:
			if vv is Dictionary:
				var vid: String = str(vv.get("id", ""))
				var vconflicts: Array = vv.get("conflicts", [])
				var vlbl: String = "%s (+%d)" % [str(vv.get("label", vid)), int(vv.get("bonus", 20))]
				var vsel: bool = host._forge_vows.has(vid)
				var vb: Button = host.ui_theme.make_button(vlbl, 9, vsel, "vermilion")
				vb.focus_mode = Control.FOCUS_NONE
				vb.tooltip_text = str(vv.get("summary", ""))
				vb.pressed.connect(func() -> void:
					host._release_forge_focus()
					if host._forge_vows.has(vid):
						host._forge_vows.erase(vid)
					else:
						# Auto-clear any conflicting vows so invalid combos cannot be selected.
						for cid in vconflicts:
							host._forge_vows.erase(str(cid))
						if host._forge_vows.size() < 2:
							host._forge_vows.append(vid)
					host._last_raw_key = ""
					host.refresh()
				)
				vflow.add_child(vb)
		fv.add_child(vflow)
	else:
		var mhdr: Label = host.ui_theme.make_label(10)
		mhdr.text = "Layer 4: Meridian Focus (up to 2) & Core Dao Law:"
		mhdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
		fv.add_child(mhdr)
		var mflow := HFlowContainer.new()
		mflow.add_theme_constant_override("h_separation", 4)
		mflow.add_theme_constant_override("v_separation", 4)
		for mv in meridians:
			if mv is Dictionary:
				var mid_s: String = str(mv.get("id", ""))
				var msel: bool = host._forge_meridians.has(mid_s)
				var mb: Button = host.ui_theme.make_button(str(mv.get("label", mid_s)), 9, msel, "jade")
				mb.focus_mode = Control.FOCUS_NONE
				mb.tooltip_text = str(mv.get("summary", ""))
				mb.pressed.connect(func() -> void:
					if host._forge_meridians.has(mid_s):
						host._forge_meridians.erase(mid_s)
					elif host._forge_meridians.size() < 2:
						host._forge_meridians.append(mid_s)
					host._last_raw_key = ""
					host.refresh()
				)
				mflow.add_child(mb)
		fv.add_child(mflow)
		var lflow := HFlowContainer.new()
		lflow.add_theme_constant_override("h_separation", 4)
		lflow.add_theme_constant_override("v_separation", 4)
		for lv in dao_laws:
			if lv is Dictionary:
				var lid_s: String = str(lv.get("id", "balanced"))
				var lb: Button = host.ui_theme.make_button(str(lv.get("label", lid_s)), 9, host._forge_dao_law == lid_s, "jade")
				lb.focus_mode = Control.FOCUS_NONE
				lb.tooltip_text = str(lv.get("summary", ""))
				lb.pressed.connect(func() -> void:
					host._forge_dao_law = lid_s; host._last_raw_key = ""; host.refresh()
				)
				lflow.add_child(lb)
		var rev_b: Button = host.ui_theme.make_button("Reverse-Circulate (+35% Spd / +HD)", 9, host._forge_reverse, "vermilion")
		rev_b.focus_mode = Control.FOCUS_NONE
		rev_b.tooltip_text = "Inverts qi flow: +35% speed and +25 budget, but -12% odds and Heart Demon risk."
		rev_b.pressed.connect(func() -> void:
			host._forge_reverse = !host._forge_reverse; host._last_raw_key = ""; host.refresh()
		)
		lflow.add_child(rev_b)
		fv.add_child(lflow)

	# Build spec dict and query Rust single-source-of-truth forecast (no ui.revision bump).
	var spec_dict: Dictionary = _build_spec_dict(host, is_scripture)
	var fc: Dictionary = {}
	if host.sim != null:
		var fc_raw: String = host.sim.cultivation_studio_action("preview_custom_art", JSON.stringify(spec_dict), 0)
		var fc_parsed = JSON.parse_string(fc_raw)
		if fc_parsed is Dictionary and bool(fc_parsed.get("ok", false)) and fc_parsed.get("forecast") is Dictionary:
			fc = fc_parsed.get("forecast")

	var accent_col := Color.html("#45d9e8")
	for vc in vfx_colors:
		if vc is Dictionary and int(vc.get("slot", -1)) == host._forge_vfx_color:
			accent_col = Color.html(str(vc.get("hex", "#45d9e8")))
			break

	# Layer 5: Signature VFX Motif, Tactical Grid / Meridian Wheel Preview, Color & Callout
	var vfx_hdr: Label = host.ui_theme.make_label(10)
	vfx_hdr.text = "Layer 5: Signature VFX, %s & Callout:" % ("Meridian Wheel" if is_scripture else "7x7 AoE Preview")
	vfx_hdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	fv.add_child(vfx_hdr)

	var vfx_row := HBoxContainer.new()
	vfx_row.add_theme_constant_override("separation", 6)

	var prev_stack := HBoxContainer.new()
	prev_stack.add_theme_constant_override("separation", 4)
	var grid_w := TacticalGridPreview.new()
	grid_w.compact = compact_vp
	grid_w.is_scripture = is_scripture
	grid_w.delivery = host._forge_delivery
	grid_w.preview_cells = fc.get("preview_cells", [])
	var pt_arr = fc.get("preview_target", [1, 0])
	if pt_arr is Array and pt_arr.size() >= 2:
		grid_w.preview_target = Vector2i(int(pt_arr[0]), int(pt_arr[1]))
	grid_w.meridians = host._forge_meridians
	grid_w.reverse_circulated = host._forge_reverse
	grid_w.accent = accent_col
	prev_stack.add_child(grid_w)

	var prev_w := VfxPreviewWidget.new()
	prev_w.motif = host._forge_vfx_motif
	prev_w.accent = accent_col
	prev_stack.add_child(prev_w)
	vfx_row.add_child(prev_stack)

	var vfx_col_v := VBoxContainer.new()
	vfx_col_v.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	vfx_col_v.add_theme_constant_override("separation", 3)
	var mo_flow := HFlowContainer.new()
	mo_flow.add_theme_constant_override("h_separation", 3)
	mo_flow.add_theme_constant_override("v_separation", 3)
	for mo in vfx_motifs:
		if mo is Dictionary:
			var moid: String = str(mo.get("id", "sword_crescent"))
			var mob: Button = host.ui_theme.make_button(str(mo.get("label", moid)), 9, host._forge_vfx_motif == moid, "jade")
			mob.focus_mode = Control.FOCUS_NONE
			mob.pressed.connect(func() -> void:
				host._forge_vfx_motif = moid; host._last_raw_key = ""; host.refresh()
			)
			mo_flow.add_child(mob)
	vfx_col_v.add_child(mo_flow)
	var co_flow := HFlowContainer.new()
	co_flow.add_theme_constant_override("h_separation", 3)
	co_flow.add_theme_constant_override("v_separation", 3)
	for vc in vfx_colors:
		if vc is Dictionary:
			var cslot: int = int(vc.get("slot", 0))
			var cb: Button = host.ui_theme.make_button(str(vc.get("label", "Auto")), 9, host._forge_vfx_color == cslot, "jade")
			cb.focus_mode = Control.FOCUS_NONE
			cb.pressed.connect(func() -> void:
				host._forge_vfx_color = cslot; host._last_raw_key = ""; host.refresh()
			)
			co_flow.add_child(cb)
	vfx_col_v.add_child(co_flow)
	vfx_row.add_child(vfx_col_v)
	fv.add_child(vfx_row)

	host._forge_callout_edit = LineEdit.new()
	host.ui_theme.style_input(host._forge_callout_edit, "jade")
	host._forge_callout_edit.placeholder_text = "Optional battle callout on cast (e.g. HEAVEN CLEAVE!)"
	host._forge_callout_edit.max_length = 24
	host._forge_callout_edit.text = host._forge_callout
	host._forge_callout_edit.text_changed.connect(func(nt: String) -> void: host._forge_callout = nt)
	fv.add_child(host._forge_callout_edit)

	# Projected stats, budget bar, Lore/Manual bonuses, and synthesis odds from Rust forecast.
	var base_sc: int = int(fc.get("score", int(sel_dao.get("leap_score" if host._forge_kind == "footwork_leap" else "base_score", 0))))
	var min_sc: int = int(fc.get("min_score", 75 if is_scripture else 25))
	var cap_est: int = int(fc.get("budget_cap", 38))
	var used_est: int = int(fc.get("budget_used", 15))
	var over_est: int = int(fc.get("overflow", 0))
	var over_blocked: bool = bool(fc.get("overflow_blocked", false))
	var dyn_qi_cost: int = int(fc.get("forge_qi_cost", 16))
	var secl_days: int = int(fc.get("seclusion_days", 5 if is_scripture else 3))
	var odds_pct: int = int(fc.get("success_chance_pct", 70))
	var fc_grade: String = str(fc.get("grade", "mortal")).capitalize()
	var fc_perf: int = int(fc.get("perfection", 42))
	var fc_flaws: int = int(fc.get("flaw_count", 0))
	var lore_cap_b: int = int(fc.get("lore_budget_bonus", 0))
	var man_cap_b: int = int(fc.get("manual_budget_bonus", 0))
	var disc_saved: int = int(fc.get("discount_saved", 0))
	var vow_conflict = fc.get("vow_conflict", null)
	host._forge_cost_cur = dyn_qi_cost

	# Projected Output Card
	var scard: PanelContainer = host.ui_theme.make_card("jade", 6, 5)
	scard.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	fv.add_child(scard)
	var sv := VBoxContainer.new()
	sv.add_theme_constant_override("separation", 2)
	scard.add_child(sv)
	var slbl: Label = host.ui_theme.make_label(10)
	slbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	if is_scripture:
		var m_realm: String = str(fc.get("est_scripture_max_realm", "foundation_establishment")).replace("_", " ").capitalize()
		slbl.text = "Projected: Speed %d%% | +%d Qi/med | +%d%% BT | Cap: %s | %s-Grade (%d%%) | Flaws: %d" % [
			int(fc.get("est_scripture_speed_pct", 100)),
			int(fc.get("est_scripture_qi_bonus", 2)),
			int(fc.get("est_scripture_bt_bonus", 0)),
			m_realm,
			fc_grade,
			fc_perf,
			fc_flaws,
		]
	elif host._forge_delivery == "self_pulse":
		slbl.text = "Projected: Heal +%d HP | Cast %d Qi | %s-Grade (%d%%) | Est. Flaws: %d" % [
			int(fc.get("est_heal", 8)),
			int(fc.get("est_qi_cost", 5)),
			fc_grade,
			fc_perf,
			fc_flaws,
		]
	else:
		slbl.text = "Projected: Dmg %d-%d | Rng %d | Cast %d Qi | %s-Grade (%d%%) | Est. Flaws: %d" % [
			int(fc.get("est_min_dmg", 5)),
			int(fc.get("est_max_dmg", 9)),
			int(fc.get("est_range", 1)),
			int(fc.get("est_qi_cost", 4)),
			fc_grade,
			fc_perf,
			fc_flaws,
		]
	slbl.add_theme_color_override("font_color", Color.html("#f2f4f0"))
	sv.add_child(slbl)
	if lore_cap_b > 0 or man_cap_b > 0 or disc_saved > 0:
		var bonus_lbl: Label = host.ui_theme.make_label(9)
		bonus_lbl.text = "Codex/Manuals Bonus: +%d Cap (Lore +%d, Manuals +%d) | -%d Cost Discount" % [
			lore_cap_b + man_cap_b,
			lore_cap_b,
			man_cap_b,
			disc_saved,
		]
		bonus_lbl.add_theme_color_override("font_color", Color.html("#6ee8c2"))
		sv.add_child(bonus_lbl)
	var syn_lbl_val = fc.get("synergy_label", null)
	if syn_lbl_val != null and !str(syn_lbl_val).is_empty():
		var syn_l: Label = host.ui_theme.make_label(10)
		syn_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		syn_l.text = "Synergy: %s (-8 Budget) | %s" % [str(syn_lbl_val), str(fc.get("synergy_summary", ""))]
		syn_l.add_theme_color_override("font_color", Color.html("#f2da8c"))
		sv.add_child(syn_l)

	var b_bar: ProgressBar = host.ui_theme.make_bar(Color.html("#4ed99a") if over_est == 0 else (Color.html("#f2c85b") if not over_blocked else Color.html("#e84a48")), 10, "jade")
	b_bar.max_value = maxi(cap_est, used_est)
	b_bar.value = used_est
	fv.add_child(b_bar)
	var blbl: Label = host.ui_theme.make_label(10)
	var ov_note: String = "Clean" if over_est == 0 else ("+%d overflow (max +%d)" % [over_est, max_overflow] if not over_blocked else ("BLOCKED +%d > +%d max!" % [over_est, max_overflow]))
	blbl.text = "Dao Budget: %d / %d (%s)" % [used_est, cap_est, ov_note]
	blbl.add_theme_color_override("font_color", Color.html("#6ee8c2") if over_est == 0 else (Color.html("#f2c85b") if not over_blocked else Color.html("#ff6e6e")))
	fv.add_child(blbl)

	var olbl: Label = host.ui_theme.make_label(10)
	olbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	var odds_tag: String = "Safe" if odds_pct >= 75 else ("Risky: backlash hurts HP/HD" if odds_pct >= 45 else "Perilous: high backlash risk!")
	olbl.text = "Synthesis Odds: %d%% · Cost: %d Qi · Seclusion: %dd · Score: %d/%d (%s)" % [odds_pct, dyn_qi_cost, secl_days, base_sc, min_sc, odds_tag]
	olbl.add_theme_color_override("font_color", Color.html("#6ee8c2") if odds_pct >= 75 else (Color.html("#f2c85b") if odds_pct >= 45 else Color.html("#ff6e6e")))
	fv.add_child(olbl)

	var nhdr: Label = host.ui_theme.make_label(10)
	nhdr.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	nhdr.text = "Custom Name (Optional, or Roll a Xianxia Title):"
	nhdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	fv.add_child(nhdr)

	var nrow := HBoxContainer.new()
	nrow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	nrow.add_theme_constant_override("separation", 4)
	host._forge_name_edit = LineEdit.new()
	host.ui_theme.style_input(host._forge_name_edit, "jade")
	host._forge_name_edit.placeholder_text = "Optional custom name (blank = auto)"
	host._forge_name_edit.max_length = 40
	host._forge_name_edit.text = host._forge_name_text
	host._forge_name_edit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	host._forge_name_edit.add_theme_font_size_override("font_size", host.ui_theme.scaled_font(11))
	host._forge_name_edit.text_changed.connect(func(new_txt: String) -> void:
		host._forge_name_text = new_txt
		if host._forge_btn != null and is_instance_valid(host._forge_btn):
			var disp: String = str(host._forge_name_text).strip_edges()
			var label_target: String = disp if !disp.is_empty() else str(host._forge_kind_label_cur)
			host._forge_btn.text = "Forge %s (-%d Qi · %dd · %d%%)" % [label_target, dyn_qi_cost, secl_days, odds_pct]
	)
	nrow.add_child(host._forge_name_edit)

	var roll_btn: Button = host.ui_theme.make_button("Roll", 10, false, "jade")
	roll_btn.focus_mode = Control.FOCUS_NONE
	roll_btn.tooltip_text = "Generate a poetic Xianxia name and matching battle callout."
	roll_btn.pressed.connect(func() -> void:
		if host.sim == null:
			return
		host._forge_name_roll += 1
		var r_raw: String = host.sim.cultivation_studio_action("roll_custom_art_name", JSON.stringify(_build_spec_dict(host, is_scripture)), host._forge_name_roll)
		var r_parsed = JSON.parse_string(r_raw)
		if r_parsed is Dictionary and bool(r_parsed.get("ok", false)):
			var rn: String = str(r_parsed.get("name", ""))
			var rc: String = str(r_parsed.get("callout", ""))
			host._forge_name_text = rn
			host._forge_callout = rc
			if host._forge_name_edit != null and is_instance_valid(host._forge_name_edit):
				host._forge_name_edit.text = rn
			if host._forge_callout_edit != null and is_instance_valid(host._forge_callout_edit):
				host._forge_callout_edit.text = rc
			if host._forge_btn != null and is_instance_valid(host._forge_btn):
				host._forge_btn.text = "Forge %s (-%d Qi · %dd · %d%%)" % [rn, dyn_qi_cost, secl_days, odds_pct]
	)
	nrow.add_child(roll_btn)

	var clr_btn: Button = host.ui_theme.make_button("Clear", 10, false, "jade")
	clr_btn.focus_mode = Control.FOCUS_NONE
	clr_btn.pressed.connect(func() -> void:
		host._forge_name_text = ""
		if host._forge_name_edit != null and is_instance_valid(host._forge_name_edit):
			host._forge_name_edit.text = ""
		if host._forge_btn != null and is_instance_valid(host._forge_btn):
			host._forge_btn.text = "Forge %s (-%d Qi · %dd · %d%%)" % [host._forge_kind_label_cur, dyn_qi_cost, secl_days, odds_pct]
	)
	nrow.add_child(clr_btn)
	fv.add_child(nrow)

	var gate_ok: bool = can_method if sel_requires_core else can_martial
	var block_msgs: Array[String] = []
	if !gate_ok:
		block_msgs.append("Requires Core Formation+ to found Cultivation Scriptures." if sel_requires_core else "Requires Foundation Establishment+ to forge Martial Arts.")
	if founded_count >= founded_cap:
		block_msgs.append("Realm custom art cap reached (%d/%d). Seal/forget an art or advance your realm." % [founded_count, founded_cap])
	if cooldown_days > 0:
		block_msgs.append("Spiritual sea settling from prior creation (ready in %d day(s))." % cooldown_days)
	if vow_conflict != null:
		block_msgs.append(str(vow_conflict))
	if base_sc < min_sc:
		block_msgs.append("Need %d Dao comprehension score (currently %d)." % [min_sc, base_sc])
	if over_blocked:
		block_msgs.append("Budget overflow +%d exceeds hard ceiling +%d. Add Dao Vows or trim layers." % [over_est, max_overflow])
	if qi_cur < dyn_qi_cost:
		block_msgs.append("Need %d Qi (currently %d)." % [dyn_qi_cost, qi_cur])
	var can_forge_now: bool = block_msgs.is_empty()
	if !block_msgs.is_empty():
		var gl: Label = host.ui_theme.make_label(10)
		gl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		gl.text = " · ".join(block_msgs)
		gl.add_theme_color_override("font_color", Color.html("#ffb46e"))
		fv.add_child(gl)

	var disp_target: String = str(host._forge_name_text).strip_edges()
	var btn_target: String = disp_target if !disp_target.is_empty() else sel_kind_label
	host._forge_btn = host.ui_theme.make_button("Forge %s (-%d Qi · %dd · %d%%)" % [btn_target, dyn_qi_cost, secl_days, odds_pct], 11, can_forge_now, "jade")
	host._forge_btn.focus_mode = Control.FOCUS_NONE
	host._forge_btn.custom_minimum_size = Vector2(0, 32)
	host._forge_btn.pressed.connect(func() -> void:
		host._release_forge_focus()
		host._do_act("create_custom_art", JSON.stringify(_build_spec_dict(host, is_scripture)), 0)
	)
	fv.add_child(host._forge_btn)

	return {
		"revise_cost": revise_cost,
		"founded": founded,
		"qi_cur": qi_cur,
		"blank_slips": blank_slips,
		"can_fuse": can_method,
		"payloads": payloads,
		"sect_founded": bool(forge.get("sect_founded", false)),
		"engraved_art_ids": forge.get("engraved_art_ids", []),
		"teachable_allies": forge.get("teachable_allies", []),
	}
