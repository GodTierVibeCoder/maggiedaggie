extends RefCounted
## Detailed 3-Tier Fog-of-Intel Continental World Atlas (`M` / `Shift+M`) & Searchable Dao Compendium (`?` / `F1`).

var _host

var world_atlas_panel: PanelContainer
var world_atlas_title: Label
var world_atlas_search: LineEdit
var world_atlas_close_btn: Button
var world_atlas_tab_btns: Array[Button] = []
var world_atlas_zoom_btns: Array[Button] = []
var world_atlas_layer_btns: Dictionary = {}
var world_atlas_layers_toggle_btn: Button
var world_atlas_layer_row: HFlowContainer
var world_atlas_ticker_row: HFlowContainer
var world_atlas_scroll: ScrollContainer
var world_atlas_map_wrap: Control
var world_atlas_minimap_inset: AtlasMinimapInset
var world_atlas_arr_scroll: ScrollContainer
var world_atlas_side_panel: PanelContainer
var world_atlas_card_toggle_btn: Button
var world_atlas_tex: TextureRect
var world_atlas_overlay: AtlasOverlayCanvas
var _world_atlas_cache := []
var world_atlas_inspector_box: VBoxContainer
var world_atlas_info_lbl: Label
var world_atlas_footer_lbl: Label
var world_atlas_factions_box: VBoxContainer
var world_atlas_waypoints_box: VBoxContainer
var world_atlas_arrays_box: VBoxContainer

var world_atlas_overlay_mode := 1
var world_atlas_spotlight_faction := ""
var world_atlas_spotlight_coord := Vector2i(-1, -1)
var world_atlas_spotlight_label := ""
var world_atlas_zoom := 1
var _world_atlas_w := 220
var _world_atlas_h := 140
var _world_atlas_base_title := "Continental World Atlas"
var _atlas_layers := {
	"icons": true,
	"labels": true,
	"roads": true,
	"intel": true,
	"pins": true,
	"wars": true,
	"fog": true,
}
var _overlay_data: Dictionary = {}
var _sel_kind := "tile"
var _sel_id := 0
var _sel_x := -1
var _sel_y := -1
var _card_collapsed := false
var _atlas_press_pos := Vector2.ZERO
var _atlas_has_press := false
var _atlas_pan_dragging := false
var _atlas_pan_start := Vector2.ZERO
var _atlas_scroll_start := Vector2.ZERO
var _last_click_ms := 0
var _last_click_tc := Vector2i(-99, -99)
var _last_hover_tc := Vector2i(-999, -999)
var _last_raster_key := ""
var _last_raster_data: Dictionary = {}
var _last_ticker_key := ""
var _last_factions_key := ""
var _last_waypoints_key := ""
var _last_arrays_key := ""
var _atlas_pending_tile := Vector2i(-1, -1)
var _atlas_pending_array_id := -1

var compendium_panel: PanelContainer
var compendium_title_lbl: Label
var compendium_search: LineEdit
var compendium_clear_btn: Button
var compendium_close_btn: Button
var compendium_tab_btns: Array[Button] = []
var compendium_rich: RichTextLabel
var controls_scroll: ScrollContainer
var controls_vbox: VBoxContainer
var compendium_footer_lbl: Label
var compendium_category := 0


class AtlasOverlayCanvas extends Control:
	var owner_ctrl
	var font: Font
	var _anim_t := 0.0
	var _anim_accum := 0.0

	func _process(delta: float) -> void:
		if not is_visible_in_tree() or owner_ctrl == null or owner_ctrl.world_atlas_panel == null or not owner_ctrl.world_atlas_panel.visible:
			return
		_anim_t += delta
		_anim_accum += delta
		if _anim_accum >= 0.10:
			_anim_accum = 0.0
			queue_redraw()

	func _draw() -> void:
		if owner_ctrl == null:
			return
		var d: Dictionary = owner_ctrl._overlay_data
		if d.is_empty():
			return
		var w: int = maxi(1, int(d.get("width", 1)))
		var h: int = maxi(1, int(d.get("height", 1)))
		var sx: float = size.x / float(w)
		var sy: float = size.y / float(h)
		var zoom: int = int(owner_ctrl.world_atlas_zoom)
		var layers: Dictionary = owner_ctrl._atlas_layers
		var show_icons: bool = bool(layers.get("icons", true))
		var show_labels: bool = bool(layers.get("labels", true))
		var show_intel: bool = bool(layers.get("intel", true))
		var show_pins: bool = bool(layers.get("pins", true))
		var show_wars: bool = bool(layers.get("wars", true))
		var f: Font = font if font != null else ThemeDB.fallback_font
		var pt := func(gx: float, gy: float) -> Vector2:
			return Vector2((gx + 0.5) * sx, (gy + 0.5) * sy)

		# 0. Subtle tile gridlines in Region close-up view
		if zoom >= 4:
			var gcol := Color(1.0, 1.0, 1.0, 0.06)
			for gx in range(w + 1):
				var lx: float = float(gx) * sx
				draw_line(Vector2(lx, 0.0), Vector2(lx, size.y), gcol, 1.0)
			for gy in range(h + 1):
				var ly: float = float(gy) * sy
				draw_line(Vector2(0.0, ly), Vector2(size.x, ly), gcol, 1.0)

		# 1. Province Watermarks (1x–2x)
		if show_labels and zoom <= 2:
			var provs: Array = d.get("provinces", [])
			for raw_pr in provs:
				if not (raw_pr is Dictionary):
					continue
				var pr: Dictionary = raw_pr
				var pr_p: Vector2 = pt.call(float(pr.get("x", 0)), float(pr.get("y", 0)))
				var pname: String = str(pr.get("name", "")).to_upper()
				var tide: bool = bool(pr.get("beast_tide", false))
				var tsz: Vector2 = f.get_string_size(pname, HORIZONTAL_ALIGNMENT_LEFT, -1, 10)
				draw_string(f, pr_p - Vector2(tsz.x * 0.5, 0), pname, HORIZONTAL_ALIGNMENT_LEFT, -1, 10, Color(0.88, 0.92, 0.95, 0.25))
				if tide and show_wars:
					var tr: float = maxf(24.0, 10.0 * sx)
					draw_circle(pr_p, tr, Color(0.9, 0.25, 0.25, 0.16))
					draw_arc(pr_p, tr, 0.0, TAU, 32, Color("#ff625c"), 1.8)
					_draw_pill(f, pr_p, "BEAST TIDE", 8, Color("#ffd4d4"), Color(0.28, 0.05, 0.05, 0.92), Color("#ff625c"))

		# 2. Player Overworld Divine Sense Sweep Ring
		var pinfo: Dictionary = d.get("player", {}) if d.get("player", null) is Dictionary else {}
		var px: float = float(pinfo.get("x", 0))
		var py: float = float(pinfo.get("y", 0))
		var sense_r: float = float(pinfo.get("sense_radius", 3))
		var p_vec: Vector2 = pt.call(px, py)
		if show_intel:
			var rad_px: float = maxf(18.0, sense_r * sx)
			draw_circle(p_vec, rad_px, Color(0.35, 0.90, 0.96, 0.06))
			_draw_dashed_circle(p_vec, rad_px, Color(0.35, 0.90, 0.96, 0.62), 1.4, 32)
			if show_labels:
				_draw_pill(f, p_vec + Vector2(0, rad_px + 8.0), "Sense: %dT" % int(sense_r), 8, Color("#9ef2fc"), Color(0.03, 0.09, 0.13, 0.86), Color("#58e6f5", 0.65))

		# 3. Dashed Biaoju Active Escort Route
		var bj_raw: Variant = d.get("active_biaoju", null)
		if show_pins and bj_raw is Dictionary:
			var bj: Dictionary = bj_raw
			var dst: Vector2 = pt.call(float(bj.get("dest_x", px)), float(bj.get("dest_y", py)))
			_draw_dashed_line(p_vec, dst, Color("#f2c85b"), 2.2, 6.0, 4.0)
			var mid: Vector2 = (p_vec + dst) * 0.5
			if show_icons:
				_draw_sprite(owner_ctrl._get_sprite("ow_biaoju_caravan"), mid, 22.0, Color("#f2c85b"))
			if show_labels:
				_draw_pill(f, mid + Vector2(0, -16), "Biaoju Escort", 8, Color("#ffe7a0"), Color(0.14, 0.10, 0.04, 0.92), Color("#f2c85b"))

		# 4. Cyan Dotted Route Preview Path to Selected Target
		var pr_raw: Variant = d.get("preview_route", null)
		if show_pins and pr_raw is Dictionary:
			var pr_d: Dictionary = pr_raw
			var rpts: Array = pr_d.get("points", [])
			if rpts.size() >= 2:
				for i in range(rpts.size() - 1):
					var a_arr: Array = rpts[i]
					var b_arr: Array = rpts[i + 1]
					_draw_dashed_line(pt.call(float(a_arr[0]), float(a_arr[1])), pt.call(float(b_arr[0]), float(b_arr[1])), Color("#58e6f5"), 2.2, 5.0, 5.0)
				if show_labels and int(pr_d.get("tiles", 0)) > 0:
					var mid_idx: int = rpts.size() / 2
					var mp_arr: Array = rpts[mid_idx]
					var rpill := "%s · %s · %d%%" % [str(pr_d.get("eta_days_str", "")), str(pr_d.get("road_summary", "")), int(pr_d.get("ambush_risk_pct", 0))]
					var wnote: String = str(pr_d.get("weather_note", ""))
					if wnote != "":
						rpill += " ☼"
					_draw_pill(f, pt.call(float(mp_arr[0]), float(mp_arr[1])) + Vector2(0, -10), rpill, 8, Color("#b6fbff"), Color(0.03, 0.11, 0.15, 0.92), Color("#58e6f5"))

		# 4b. Subtle directional monsoon/wind chevrons on Terrain/Roads layer
		if bool(layers.get("roads", true)):
			var wlanes: Array = d.get("wind_lanes", [])
			for raw_wl in wlanes:
				if raw_wl is Dictionary:
					var wl: Dictionary = raw_wl
					var wp: Vector2 = pt.call(float(wl.get("x", 0)), float(wl.get("y", 0)))
					var wdir := Vector2(float(wl.get("wx", 0.5)), float(wl.get("wy", 0.0))).normalized()
					var shift: float = fmod(_anim_t * 14.0, 22.0) - 11.0
					var cp: Vector2 = wp + wdir * shift
					var perp: Vector2 = wdir.orthogonal() * 5.0
					var wcol := Color(0.68, 0.90, 0.96, 0.42)
					draw_line(cp - wdir * 6.0 + perp, cp, wcol, 1.5)
					draw_line(cp - wdir * 6.0 - perp, cp, wcol, 1.5)

		# 4c. Animated caravan/war column trails
		if show_intel:
			var trails: Array = d.get("caravan_trails", [])
			for raw_tr in trails:
				if raw_tr is Dictionary:
					var tr: Dictionary = raw_tr
					var fa: Vector2 = pt.call(float(tr.get("from_x", 0)), float(tr.get("from_y", 0)))
					var tb: Vector2 = pt.call(float(tr.get("to_x", 0)), float(tr.get("to_y", 0)))
					var tc := Color.html(str(tr.get("color_hex", "#5ee3a3")))
					_draw_dashed_line(fa, tb, Color(tc.r, tc.g, tc.b, 0.55), 1.6, 5.0, 5.0)
					var prog: float = fmod(_anim_t * 0.35, 1.0)
					var pip: Vector2 = fa.lerp(tb, prog)
					draw_circle(pip, 3.2, tc.lightened(0.25))

		# 4d. Animated active siege arcs & sparks
		if show_wars:
			var clashes: Array = d.get("siege_clashes", [])
			for raw_cl in clashes:
				if raw_cl is Dictionary:
					var cl: Dictionary = raw_cl
					var def_p: Vector2 = pt.call(float(cl.get("x", 0)), float(cl.get("y", 0)))
					var atk_p: Vector2 = pt.call(float(cl.get("attacker_x", 0)), float(cl.get("attacker_y", 0)))
					var prog_s: float = fmod(_anim_t * 0.9, 1.0)
					var ctrl_p: Vector2 = (atk_p + def_p) * 0.5 + Vector2(0.0, -28.0)
					var bolt_p: Vector2 = atk_p.lerp(ctrl_p, prog_s).lerp(ctrl_p.lerp(def_p, prog_s), prog_s)
					draw_line(atk_p, def_p, Color(1.0, 0.32, 0.28, 0.35), 1.4)
					draw_circle(bolt_p, 4.0, Color("#ffd859"))
					var pulse_r: float = 10.0 + sin(_anim_t * 6.0) * 4.0
					draw_arc(def_p, pulse_r, 0.0, TAU, 20, Color(1.0, 0.36, 0.30, 0.72), 2.0)

		# 4e. Pulsing amber Divination Omen Pins
		if show_pins or show_intel:
			var omens: Array = d.get("omen_pins", [])
			for raw_om in omens:
				if raw_om is Dictionary:
					var om: Dictionary = raw_om
					var op: Vector2 = pt.call(float(om.get("x", 0)), float(om.get("y", 0)))
					var pulse: float = 8.0 + sin(_anim_t * 4.2) * 2.2
					var ocol := Color("#ff6e66") if str(om.get("kind", "")) == "warrant" else Color("#ffb83c")
					var diam := PackedVector2Array([
						op + Vector2(0, -pulse),
						op + Vector2(pulse, 0),
						op + Vector2(0, pulse),
						op + Vector2(-pulse, 0),
					])
					draw_colored_polygon(diam, Color(ocol.r, ocol.g, ocol.b, 0.28))
					draw_polyline(PackedVector2Array([diam[0], diam[1], diam[2], diam[3], diam[0]]), ocol, 1.8)
					if show_labels:
						var otag := "Warrant: %s" % str(om.get("label", "Target")).trim_prefix("Jinyiwei Warrant: ") if str(om.get("kind", "")) == "warrant" else "Omen: %s (%dd)" % [str(om.get("label", "Omen")), int(om.get("days_left", 0))]
						_draw_pill(f, op + Vector2(0, -pulse - 9.0), otag, 7, Color("#ffe9e6") if str(om.get("kind", "")) == "warrant" else Color("#ffe9a6"), Color(0.18, 0.05, 0.04, 0.92) if str(om.get("kind", "")) == "warrant" else Color(0.14, 0.09, 0.02, 0.92), ocol)

		# 5. Tier-1 Fuzzy `?` Rumor Zones (NEVER reveal true pos/sprite/cargo!)
		if show_intel:
			var rumors: Array = d.get("rumor_zones", [])
			for raw_r in rumors:
				if not (raw_r is Dictionary):
					continue
				var rm: Dictionary = raw_r
				var rc: Vector2 = pt.call(float(rm.get("cx", 0)), float(rm.get("cy", 0)))
				var rr: float = maxf(22.0, float(rm.get("radius", 4)) * sx)
				var col := Color.html(str(rm.get("color_hex", "#f2c85b")))
				draw_circle(rc, rr, Color(col.r, col.g, col.b, 0.14))
				_draw_dashed_circle(rc, rr, col, 2.0, 26)
				var is_rumor_sel: bool = (owner_ctrl._sel_kind == "rumor" and owner_ctrl._sel_id == int(rm.get("id", -1)))
				if is_rumor_sel:
					draw_arc(rc, rr + 5.0, 0.0, TAU, 32, Color("#58e6f5"), 2.2)
				draw_circle(rc, 13.0, Color(0.07, 0.06, 0.04, 0.92))
				draw_arc(rc, 13.0, 0.0, TAU, 20, col, 1.8)
				draw_string(f, rc + Vector2(-5, 6), "?", HORIZONTAL_ALIGNMENT_LEFT, -1, 15, col.lightened(0.25))
				if show_labels and (zoom >= 2 or is_rumor_sel):
					_draw_pill(f, rc + Vector2(0, -21), str(rm.get("title", "? Rumor")), 8, col.lightened(0.25), Color(0.06, 0.06, 0.08, 0.92), col)

		# 6. Sites & Smart Zoom LOD (multi-tile districts at 3x–4x!)
		var sites: Array = d.get("sites", [])
		for raw_s in sites:
			if not (raw_s is Dictionary):
				continue
			var s: Dictionary = raw_s
			var sp: Vector2 = pt.call(float(s.get("x", 0)), float(s.get("y", 0)))
			var is_sel: bool = (owner_ctrl._sel_kind == "site" and owner_ctrl._sel_id == int(s.get("id", -1)))
			var major: bool = bool(s.get("major", false))
			var is_arr: bool = bool(s.get("is_array", false))
			var dimmed: bool = bool(s.get("dimmed", false))
			var scol := Color.html(str(s.get("color_hex", "#e0b862")))
			if dimmed:
				scol.a = 0.38
			var icon_sz: float = (26.0 if major else 18.0) if zoom <= 2 else clampf(minf(sx, sy) * 0.86, 13.0, 26.0)
			if zoom >= 3:
				var dists: Array = s.get("districts", [])
				for raw_dt in dists:
					if not (raw_dt is Dictionary):
						continue
					var dt: Dictionary = raw_dt
					var dp: Vector2 = pt.call(float(dt.get("x", 0)), float(dt.get("y", 0)))
					if show_icons:
						_draw_sprite(owner_ctrl._get_sprite(str(dt.get("sprite", "ow_sect_hall"))), dp, icon_sz, Color(0, 0, 0, 0))
					if show_labels and zoom >= 4 and str(dt.get("label", "")) != "":
						_draw_pill(f, dp + Vector2(0, icon_sz * 0.56 + 4.0), str(dt.get("label", "")), 7, scol.lightened(0.25))
			if is_sel:
				draw_arc(sp, icon_sz * 0.72, 0.0, TAU, 24, Color("#58e6f5"), 2.4)
			if show_icons:
				if is_arr:
					var dm := PackedVector2Array([sp + Vector2(0, -7), sp + Vector2(7, 0), sp + Vector2(0, 7), sp + Vector2(-7, 0)])
					draw_colored_polygon(dm, Color("#ffd859"))
					draw_polyline(PackedVector2Array([dm[0], dm[1], dm[2], dm[3], dm[0]]), Color.WHITE, 1.2)
				else:
					_draw_sprite(owner_ctrl._get_sprite(str(s.get("sprite", "ow_village"))), sp, icon_sz, scol)
			if show_labels and (major or is_sel or zoom >= 3):
				var nm: String = str(s.get("name", ""))
				var span: int = int(s.get("tile_span", 1))
				if span > 1:
					nm += " [%dT]" % span
				_draw_pill(f, sp + Vector2(0, icon_sz * 0.62 + 4.0), nm, 8, scol.lightened(0.32), Color(0.04, 0.07, 0.11, 0.88), Color(scol.r, scol.g, scol.b, 0.65))
			var sw: int = int(s.get("siege_wave", 0))
			if show_wars and sw > 0:
				_draw_pill(f, sp + Vector2(0, -icon_sz * 0.65 - 6.0), "⚔ W%d/%d" % [sw, int(s.get("siege_max", 4))], 8, Color("#ffe2e2"), Color(0.32, 0.06, 0.06, 0.94), Color("#ff5b54"))
			var qcnt: int = int(s.get("quest_count", 0))
			if show_pins and qcnt > 0:
				_draw_pill(f, sp + Vector2(icon_sz * 0.65, -icon_sz * 0.55), "★%d" % qcnt, 7, Color("#8eeef8"), Color(0.03, 0.11, 0.15, 0.92), Color("#58e6f5"))

		# 7. Player Dongfu Estates
		var dongfus: Array = d.get("dongfu", [])
		for raw_df in dongfus:
			if not (raw_df is Dictionary):
				continue
			var df: Dictionary = raw_df
			var dfp: Vector2 = pt.call(float(df.get("x", 0)), float(df.get("y", 0)))
			if show_icons:
				_draw_sprite(owner_ctrl._get_sprite("ow_dongfu_estate"), dfp, 20.0, Color("#f2c85b"))
			if show_labels:
				_draw_pill(f, dfp + Vector2(0, 15.0), "Dongfu", 7, Color("#ffe38a"))

		# 8. Tier-2 Pinpointed Moving Parties (In Sense or Confirmed Intel!)
		if show_intel:
			var parties: Array = d.get("pinpointed_parties", [])
			for raw_pt in parties:
				if not (raw_pt is Dictionary):
					continue
				var party: Dictionary = raw_pt
				var pp: Vector2 = pt.call(float(party.get("x", 0)), float(party.get("y", 0)))
				var gp: Vector2 = pt.call(float(party.get("goal_x", party.get("x", 0))), float(party.get("goal_y", party.get("y", 0))))
				var pcol := Color.html(str(party.get("color_hex", "#5ee3a3")))
				if pp.distance_to(gp) > 6.0:
					var dir: Vector2 = (gp - pp).normalized()
					var tip: Vector2 = pp + dir * minf(34.0, pp.distance_to(gp))
					draw_line(pp, tip, Color(pcol.r, pcol.g, pcol.b, 0.85), 2.0)
					draw_colored_polygon(PackedVector2Array([tip, tip - dir * 6 + dir.orthogonal() * 3.5, tip - dir * 6 - dir.orthogonal() * 3.5]), pcol)
				if owner_ctrl._sel_kind == "party" and owner_ctrl._sel_id == int(party.get("id", -1)):
					draw_arc(pp, 18.0, 0.0, TAU, 24, Color("#58e6f5"), 2.2)
				if show_icons:
					_draw_sprite(owner_ctrl._get_sprite(str(party.get("sprite", "ow_sect_patrol"))), pp, 24.0, pcol)
				if show_labels:
					_draw_pill(f, pp + Vector2(0, -17.0), str(party.get("name", "Party")), 8, Color.WHITE, Color(0.05, 0.08, 0.12, 0.92), pcol)

		# 9. Pinned Route Crosshair, Quest Pins, Corpse Pins & Retired PC Pins
		if show_pins:
			var pin_raw: Variant = d.get("pinned_route", null)
			if pin_raw is Dictionary:
				var pin_d: Dictionary = pin_raw
				var pv: Vector2 = pt.call(float(pin_d.get("x", 0)), float(pin_d.get("y", 0)))
				draw_line(pv + Vector2(-9, 0), pv + Vector2(9, 0), Color("#58f6ff"), 1.8)
				draw_line(pv + Vector2(0, -9), pv + Vector2(0, 9), Color("#58f6ff"), 1.8)
				draw_arc(pv, 7.0, 0.0, TAU, 16, Color("#ffd859"), 1.5)
			var c_pins: Array = d.get("corpse_pins", [])
			for raw_cp in c_pins:
				if raw_cp is Dictionary:
					var cp: Dictionary = raw_cp
					var cv: Vector2 = pt.call(float(cp.get("x", 0)), float(cp.get("y", 0)))
					draw_arc(cv, 10.0, 0.0, TAU, 16, Color("#f2c85b"), 2.0)
					_draw_pill(f, cv + Vector2(0, -14), "✝ " + str(cp.get("label", "Corpse")), 8, Color("#ffeaa0"))
			var r_pins: Array = d.get("retired_pins", [])
			for raw_rp in r_pins:
				if raw_rp is Dictionary:
					var rp: Dictionary = raw_rp
					var rv: Vector2 = pt.call(float(rp.get("x", 0)), float(rp.get("y", 0)))
					draw_arc(rv, 8.0, 0.0, TAU, 16, Color("#b984ea"), 1.8)
					if show_labels:
						_draw_pill(f, rv + Vector2(0, -12), str(rp.get("name", "Retired")), 7, Color("#e4cbff"))

		# 10. Selected tile fallback halo, Coordinate Spotlight pin & Player Beacon
		if owner_ctrl._sel_kind == "tile" and owner_ctrl._sel_x >= 0:
			var sp_t: Vector2 = pt.call(float(owner_ctrl._sel_x), float(owner_ctrl._sel_y))
			draw_arc(sp_t, 8.0, 0.0, TAU, 18, Color("#58e6f5"), 1.8)
		if owner_ctrl.world_atlas_spotlight_coord.x >= 0 and owner_ctrl.world_atlas_spotlight_coord.y >= 0:
			var sc_pt: Vector2 = pt.call(float(owner_ctrl.world_atlas_spotlight_coord.x), float(owner_ctrl.world_atlas_spotlight_coord.y))
			draw_arc(sc_pt, 14.0, 0.0, TAU, 24, Color("#ffd859"), 2.4)
			draw_arc(sc_pt, 9.0, 0.0, TAU, 20, Color("#58f6ff"), 1.6)
			draw_line(sc_pt + Vector2(-18, 0), sc_pt + Vector2(-6, 0), Color("#ffd859"), 1.8)
			draw_line(sc_pt + Vector2(6, 0), sc_pt + Vector2(18, 0), Color("#ffd859"), 1.8)
			draw_line(sc_pt + Vector2(0, -18), sc_pt + Vector2(0, -6), Color("#ffd859"), 1.8)
			draw_line(sc_pt + Vector2(0, 6), sc_pt + Vector2(0, 18), Color("#ffd859"), 1.8)
			var sc_lbl: String = str(owner_ctrl.world_atlas_spotlight_label)
			if sc_lbl == "":
				sc_lbl = "Pin"
			_draw_pill(f, sc_pt + Vector2(0, -21.0), "★ %s [%d,%d]" % [sc_lbl, owner_ctrl.world_atlas_spotlight_coord.x, owner_ctrl.world_atlas_spotlight_coord.y], 9, Color("#fff3b8"), Color(0.14, 0.10, 0.02, 0.94), Color("#ffd859"))
		draw_circle(p_vec, 6.0, Color("#ff4c4c"))
		draw_circle(p_vec, 2.5, Color.WHITE)

	func _draw_dashed_circle(center: Vector2, rad: float, rim_col: Color, width := 1.6, segs := 28) -> void:
		var step := TAU / float(segs)
		for i in segs:
			if i % 2 == 0:
				draw_arc(center, rad, float(i) * step, float(i + 1) * step, 5, rim_col, width)

	func _draw_dashed_line(a: Vector2, b: Vector2, col: Color, width := 2.0, dash := 5.0, gap := 4.0) -> void:
		var dv: Vector2 = b - a
		var length: float = dv.length()
		if length <= 0.5:
			return
		var dir: Vector2 = dv / length
		var s := 0.0
		while s < length:
			var e := minf(length, s + dash)
			draw_line(a + dir * s, a + dir * e, col, width, false)
			s += dash + gap

	func _draw_sprite(tex: Texture2D, center: Vector2, px_sz: float, ring_col: Color) -> void:
		if ring_col.a > 0.0:
			draw_circle(center, px_sz * 0.58, Color(0.03, 0.05, 0.08, 0.80))
			draw_arc(center, px_sz * 0.58, 0.0, TAU, 18, ring_col, 1.4)
		if tex != null:
			draw_texture_rect(tex, Rect2(center.x - px_sz * 0.5, center.y - px_sz * 0.5, px_sz, px_sz), false)

	func _draw_pill(f: Font, center: Vector2, txt: String, fsize: int, text_col := Color.WHITE, bg_col := Color(0.04, 0.07, 0.11, 0.88), bd_col := Color(0.65, 0.56, 0.36, 0.72)) -> void:
		var tsz: Vector2 = f.get_string_size(txt, HORIZONTAL_ALIGNMENT_LEFT, -1, fsize)
		var pw: float = tsz.x + 8.0
		var ph: float = float(fsize) + 4.0
		var rx: float = clampf(center.x - pw * 0.5, 2.0, maxf(2.0, size.x - pw - 2.0))
		var ry: float = clampf(center.y - ph * 0.5, 2.0, maxf(2.0, size.y - ph - 2.0))
		var r := Rect2(rx, ry, pw, ph)
		draw_rect(r, bg_col, true)
		draw_rect(r, bd_col, false, 1.0)
		draw_string(f, Vector2(rx + 4.0, ry + ph - 3.0), txt, HORIZONTAL_ALIGNMENT_LEFT, -1, fsize, text_col)


class AtlasMinimapInset extends Control:
	var owner_ctrl
	var _dragging := false

	func _draw() -> void:
		if owner_ctrl == null or owner_ctrl.world_atlas_tex == null:
			return
		var tex: Texture2D = owner_ctrl.world_atlas_tex.texture
		if tex == null:
			return
		var map_rect := Rect2(Vector2(2.0, 14.0), Vector2(maxf(4.0, size.x - 4.0), maxf(4.0, size.y - 16.0)))
		draw_rect(Rect2(Vector2.ZERO, size), Color(0.03, 0.05, 0.08, 0.94), true)
		draw_rect(Rect2(Vector2.ZERO, size), Color("#58e6f5", 0.72), false, 1.4)
		var f: Font = ThemeDB.fallback_font
		draw_string(f, Vector2(5.0, 10.5), "CONTINENT (Click/Drag)", HORIZONTAL_ALIGNMENT_LEFT, -1, 8, Color("#9ef2fc"))
		draw_texture_rect(tex, map_rect, false)
		var d: Dictionary = owner_ctrl._overlay_data
		var w: float = maxf(1.0, float(d.get("width", owner_ctrl._world_atlas_w)))
		var h: float = maxf(1.0, float(d.get("height", owner_ctrl._world_atlas_h)))
		var sites: Array = d.get("sites", [])
		for raw_s in sites:
			if raw_s is Dictionary and str(raw_s.get("faction", "")).begins_with("custom_"):
				var sx_n: float = (float(raw_s.get("x", 0)) + 0.5) / w
				var sy_n: float = (float(raw_s.get("y", 0)) + 0.5) / h
				draw_circle(map_rect.position + Vector2(sx_n * map_rect.size.x, sy_n * map_rect.size.y), 2.5, Color("#4ceec6"))
		var pinfo: Dictionary = d.get("player", {}) if d.get("player", null) is Dictionary else {}
		if not pinfo.is_empty():
			var px_n: float = (float(pinfo.get("x", 0)) + 0.5) / w
			var py_n: float = (float(pinfo.get("y", 0)) + 0.5) / h
			var pp := map_rect.position + Vector2(px_n * map_rect.size.x, py_n * map_rect.size.y)
			draw_circle(pp, 3.0, Color("#ff4c4c"))
			draw_circle(pp, 1.3, Color.WHITE)
		var sc: ScrollContainer = owner_ctrl.world_atlas_scroll
		var tsz: Vector2 = owner_ctrl.world_atlas_tex.custom_minimum_size
		if sc != null and tsz.x > 1.0 and tsz.y > 1.0:
			var rx: float = clampf(float(sc.scroll_horizontal) / tsz.x, 0.0, 1.0)
			var ry: float = clampf(float(sc.scroll_vertical) / tsz.y, 0.0, 1.0)
			var rw: float = clampf(sc.size.x / tsz.x, 0.04, 1.0 - rx)
			var rh: float = clampf(sc.size.y / tsz.y, 0.04, 1.0 - ry)
			var vr := Rect2(
				map_rect.position.x + rx * map_rect.size.x,
				map_rect.position.y + ry * map_rect.size.y,
				maxf(6.0, rw * map_rect.size.x),
				maxf(6.0, rh * map_rect.size.y)
			)
			draw_rect(vr, Color(0.35, 0.90, 0.96, 0.14), true)
			draw_rect(vr, Color("#58e6f5"), false, 1.6)

	func _pan_to_local(pos: Vector2) -> void:
		if owner_ctrl == null:
			return
		var map_rect := Rect2(Vector2(2.0, 14.0), Vector2(maxf(4.0, size.x - 4.0), maxf(4.0, size.y - 16.0)))
		var nx: float = clampf((pos.x - map_rect.position.x) / map_rect.size.x, 0.0, 1.0)
		var ny: float = clampf((pos.y - map_rect.position.y) / map_rect.size.y, 0.0, 1.0)
		var tx := clampi(int(nx * float(owner_ctrl._world_atlas_w)), 0, maxi(0, owner_ctrl._world_atlas_w - 1))
		var ty := clampi(int(ny * float(owner_ctrl._world_atlas_h)), 0, maxi(0, owner_ctrl._world_atlas_h - 1))
		owner_ctrl._center_on_tile(tx, ty)
		queue_redraw()

	func _gui_input(ev: InputEvent) -> void:
		if ev is InputEventMouseButton and ev.button_index == MOUSE_BUTTON_LEFT and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
			_dragging = ev.pressed
			if ev.pressed:
				_pan_to_local(ev.position)
			accept_event()
		elif ev is InputEventMouseMotion and _dragging and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
			_pan_to_local(ev.position)
			accept_event()
		elif ev is InputEventScreenTouch and ev.index == 0:
			_dragging = ev.pressed
			if ev.pressed:
				_pan_to_local(ev.position)
			accept_event()
		elif ev is InputEventScreenDrag and ev.index == 0:
			_pan_to_local(ev.position)
			accept_event()


func _get_sprite(key: String) -> Texture2D:
	if _host == null or _host.sim == null or _host.theme == null:
		return null
	return _host.theme.get_sprite_icon(_host.sim, key)


func build_world_atlas(host, theme) -> PanelContainer:
	_host = host
	world_atlas_panel = theme.make_panel(8, true, "silk")
	world_atlas_panel.visible = false
	world_atlas_panel.anchor_left = 0.02
	world_atlas_panel.anchor_right = 0.98
	world_atlas_panel.anchor_top = 0.03
	world_atlas_panel.anchor_bottom = 0.97
	host.add_child(world_atlas_panel)

	var vbox := VBoxContainer.new()
	vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	vbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	vbox.add_theme_constant_override("separation", 5)
	world_atlas_panel.add_child(vbox)

	# Row 1a: Title + Search + ◎ Me + Hide + Close (never overflows 800px mobile!)
	var hdr := HBoxContainer.new()
	hdr.add_theme_constant_override("separation", 5)
	host._bind_panel_drag(hdr, world_atlas_panel, "world_atlas")
	vbox.add_child(hdr)

	world_atlas_title = theme.make_label(13)
	world_atlas_title.autowrap_mode = TextServer.AUTOWRAP_OFF
	world_atlas_title.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	world_atlas_title.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	world_atlas_title.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	hdr.add_child(world_atlas_title)

	world_atlas_search = LineEdit.new()
	theme.style_input(world_atlas_search, "silk")
	world_atlas_search.placeholder_text = "Search site, sect, rumor..."
	world_atlas_search.custom_minimum_size = Vector2(120, 26)
	world_atlas_search.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	world_atlas_search.text_submitted.connect(_on_search_submitted)
	world_atlas_search.gui_input.connect(func(ev: InputEvent) -> void:
		if ev is InputEventKey and ev.pressed and not ev.echo and ev.keycode == KEY_ESCAPE:
			world_atlas_search.release_focus()
			world_atlas_search.accept_event()
	)
	hdr.add_child(world_atlas_search)

	var me_btn: Button = theme.make_button("◎ Me", 10, false, "silk")
	me_btn.focus_mode = Control.FOCUS_NONE
	me_btn.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	me_btn.pressed.connect(_center_on_player)
	hdr.add_child(me_btn)

	world_atlas_card_toggle_btn = theme.make_button("Hide ▸", 10, false, "silk")
	world_atlas_card_toggle_btn.focus_mode = Control.FOCUS_NONE
	world_atlas_card_toggle_btn.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	world_atlas_card_toggle_btn.pressed.connect(func() -> void:
		_card_collapsed = not _card_collapsed
		if world_atlas_side_panel != null:
			world_atlas_side_panel.visible = not _card_collapsed
		world_atlas_card_toggle_btn.text = "◂ Card" if _card_collapsed else "Hide ▸"
		call_deferred("_fit_map_and_redraw")
	)
	hdr.add_child(world_atlas_card_toggle_btn)

	world_atlas_close_btn = theme.make_button("✕ Close", 10, false, "silk")
	world_atlas_close_btn.focus_mode = Control.FOCUS_NONE
	world_atlas_close_btn.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	world_atlas_close_btn.pressed.connect(func() -> void:
		if world_atlas_search != null:
			world_atlas_search.release_focus()
		if _host.sim != null:
			_host.sim.trigger_ui_action("world_atlas")
	)
	hdr.add_child(world_atlas_close_btn)

	# Row 1b: Modes + Zoom + Layers toggle (wraps cleanly on 800x360 mobile)
	var nav_flow := HFlowContainer.new()
	nav_flow.add_theme_constant_override("h_separation", 4)
	nav_flow.add_theme_constant_override("v_separation", 3)
	vbox.add_child(nav_flow)

	var tabs := ["Terrain", "Factions", "Veins", "Fog"]
	for i in tabs.size():
		var tidx := i
		var b: Button = theme.make_button(tabs[i], 10, i == world_atlas_overlay_mode, "silk")
		b.focus_mode = Control.FOCUS_NONE
		b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		b.pressed.connect(func() -> void:
			world_atlas_overlay_mode = tidx
			refresh_world_atlas(_world_atlas_base_title)
		)
		nav_flow.add_child(b)
		world_atlas_tab_btns.append(b)

	var zoom_caps := ["1x", "2x", "4x", "Region"]
	for zi in zoom_caps.size():
		var zval: int = zi + 1
		var zb: Button = theme.make_button(zoom_caps[zi], 10, zval == world_atlas_zoom, "silk")
		zb.focus_mode = Control.FOCUS_NONE
		zb.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		zb.pressed.connect(func() -> void:
			world_atlas_zoom = zval
			refresh_world_atlas(_world_atlas_base_title)
			if zval >= 2:
				if _sel_kind in ["site", "rumor", "party"] and _sel_x >= 0:
					_center_on_tile(_sel_x, _sel_y)
				else:
					_center_on_player()
		)
		nav_flow.add_child(zb)
		world_atlas_zoom_btns.append(zb)

	world_atlas_layers_toggle_btn = theme.make_button("Layers ▾", 10, false, "silk")
	world_atlas_layers_toggle_btn.focus_mode = Control.FOCUS_NONE
	world_atlas_layers_toggle_btn.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	world_atlas_layers_toggle_btn.pressed.connect(func() -> void:
		if world_atlas_layer_row != null:
			world_atlas_layer_row.visible = not world_atlas_layer_row.visible
			world_atlas_layers_toggle_btn.text = "Layers ▾" if world_atlas_layer_row.visible else "Layers ▸"
		call_deferred("_fit_map_and_redraw")
	)
	nav_flow.add_child(world_atlas_layers_toggle_btn)

	# Row 2: Toggleable Activity Layer Chips
	world_atlas_layer_row = HFlowContainer.new()
	world_atlas_layer_row.add_theme_constant_override("h_separation", 4)
	world_atlas_layer_row.add_theme_constant_override("v_separation", 3)
	vbox.add_child(world_atlas_layer_row)
	var layer_specs := [
		["icons", "Icons"],
		["labels", "Labels"],
		["roads", "Roads & Rivers"],
		["intel", "Rumors & Intel"],
		["pins", "Quests & Pins"],
		["wars", "Wars & Calamities"],
		["fog", "Fog Shade"],
	]
	for spec in layer_specs:
		var lkey := str(spec[0])
		var lcap := str(spec[1])
		var lb: Button = theme.make_button("✓ " + lcap, 10, true, "silk")
		lb.focus_mode = Control.FOCUS_NONE
		lb.pressed.connect(func() -> void:
			_atlas_layers[lkey] = not bool(_atlas_layers.get(lkey, true))
			refresh_world_atlas(_world_atlas_base_title)
		)
		world_atlas_layer_row.add_child(lb)
		world_atlas_layer_btns[lkey] = lb

	# Row 3: Live Clickable Jianghu Event & Rumor Ticker
	world_atlas_ticker_row = HFlowContainer.new()
	world_atlas_ticker_row.add_theme_constant_override("h_separation", 6)
	world_atlas_ticker_row.add_theme_constant_override("v_separation", 3)
	vbox.add_child(world_atlas_ticker_row)

	# Main Split Body: Map Canvas + Right-Sidebar Intelligence Card
	var body := HBoxContainer.new()
	body.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 8)
	vbox.add_child(body)

	world_atlas_map_wrap = Control.new()
	world_atlas_map_wrap.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	world_atlas_map_wrap.size_flags_vertical = Control.SIZE_EXPAND_FILL
	world_atlas_map_wrap.clip_contents = true
	body.add_child(world_atlas_map_wrap)

	world_atlas_scroll = ScrollContainer.new()
	world_atlas_scroll.set_anchors_preset(Control.PRESET_FULL_RECT)
	world_atlas_scroll.clip_contents = true
	world_atlas_map_wrap.add_child(world_atlas_scroll)

	world_atlas_tex = TextureRect.new()
	world_atlas_tex.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	world_atlas_tex.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	world_atlas_tex.stretch_mode = TextureRect.STRETCH_SCALE
	world_atlas_tex.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	world_atlas_tex.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	world_atlas_tex.mouse_filter = Control.MOUSE_FILTER_STOP
	world_atlas_tex.gui_input.connect(_on_world_atlas_input)
	world_atlas_scroll.add_child(world_atlas_tex)

	world_atlas_overlay = AtlasOverlayCanvas.new()
	world_atlas_overlay.owner_ctrl = self
	world_atlas_overlay.mouse_filter = Control.MOUSE_FILTER_IGNORE
	world_atlas_overlay.set_anchors_preset(Control.PRESET_FULL_RECT)
	world_atlas_tex.add_child(world_atlas_overlay)

	world_atlas_minimap_inset = AtlasMinimapInset.new()
	world_atlas_minimap_inset.owner_ctrl = self
	world_atlas_minimap_inset.visible = false
	world_atlas_minimap_inset.mouse_filter = Control.MOUSE_FILTER_STOP
	world_atlas_minimap_inset.anchor_left = 0.0
	world_atlas_minimap_inset.anchor_right = 0.0
	world_atlas_minimap_inset.anchor_top = 1.0
	world_atlas_minimap_inset.anchor_bottom = 1.0
	world_atlas_minimap_inset.offset_left = 10.0
	world_atlas_minimap_inset.offset_right = 178.0
	world_atlas_minimap_inset.offset_top = -116.0
	world_atlas_minimap_inset.offset_bottom = -10.0
	world_atlas_map_wrap.add_child(world_atlas_minimap_inset)
	var hsb := world_atlas_scroll.get_h_scroll_bar()
	var vsb := world_atlas_scroll.get_v_scroll_bar()
	if hsb != null:
		hsb.value_changed.connect(func(_v: float) -> void:
			if world_atlas_minimap_inset != null and world_atlas_minimap_inset.visible:
				world_atlas_minimap_inset.queue_redraw()
		)
	if vsb != null:
		vsb.value_changed.connect(func(_v: float) -> void:
			if world_atlas_minimap_inset != null and world_atlas_minimap_inset.visible:
				world_atlas_minimap_inset.queue_redraw()
		)

	world_atlas_side_panel = theme.make_card("silk", 8, 8)
	world_atlas_side_panel.custom_minimum_size = Vector2(296, 0)
	world_atlas_side_panel.size_flags_vertical = Control.SIZE_EXPAND_FILL
	world_atlas_side_panel.clip_contents = true
	body.add_child(world_atlas_side_panel)

	var arr_scroll := ScrollContainer.new()
	arr_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	arr_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	arr_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	world_atlas_side_panel.add_child(arr_scroll)
	world_atlas_arr_scroll = arr_scroll

	var side_list_vb := VBoxContainer.new()
	side_list_vb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	side_list_vb.add_theme_constant_override("separation", 5)
	arr_scroll.add_child(side_list_vb)

	world_atlas_inspector_box = VBoxContainer.new()
	world_atlas_inspector_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	world_atlas_inspector_box.add_theme_constant_override("separation", 5)
	side_list_vb.add_child(world_atlas_inspector_box)

	side_list_vb.add_child(HSeparator.new())

	world_atlas_info_lbl = theme.make_label(10)
	world_atlas_info_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	side_list_vb.add_child(world_atlas_info_lbl)

	world_atlas_factions_box = VBoxContainer.new()
	world_atlas_factions_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	world_atlas_factions_box.add_theme_constant_override("separation", 3)
	side_list_vb.add_child(world_atlas_factions_box)
	world_atlas_waypoints_box = VBoxContainer.new()
	world_atlas_waypoints_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	world_atlas_waypoints_box.add_theme_constant_override("separation", 3)
	side_list_vb.add_child(world_atlas_waypoints_box)
	world_atlas_arrays_box = VBoxContainer.new()
	world_atlas_arrays_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	world_atlas_arrays_box.add_theme_constant_override("separation", 3)
	side_list_vb.add_child(world_atlas_arrays_box)
	theme.configure_touch_scroll(arr_scroll)

	world_atlas_footer_lbl = theme.make_label(10)
	world_atlas_footer_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	world_atlas_footer_lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	vbox.add_child(world_atlas_footer_lbl)
	return world_atlas_panel


func _deferred_center_on_tile(tx: int, ty: int) -> void:
	if _host == null:
		return
	await _host.get_tree().process_frame
	await _host.get_tree().process_frame
	_fit_map_and_redraw()
	_center_on_tile(tx, ty)


func select_demo_item(zoom_level: int) -> void:
	if _overlay_data.is_empty():
		return
	if zoom_level >= 3:
		var rumors: Array = _overlay_data.get("rumor_zones", [])
		if not rumors.is_empty() and rumors[0] is Dictionary:
			var rm: Dictionary = rumors[0]
			_sel_kind = "rumor"
			_sel_id = int(rm.get("id", 0))
			_sel_x = int(rm.get("cx", -1))
			_sel_y = int(rm.get("cy", -1))
			refresh_world_atlas(_world_atlas_base_title)
			call_deferred("_deferred_center_on_tile", _sel_x, _sel_y)
			return
	var sites: Array = _overlay_data.get("sites", [])
	for raw_s in sites:
		if raw_s is Dictionary and int(raw_s.get("siege_wave", 0)) > 0:
			_sel_kind = "site"
			_sel_id = int(raw_s.get("id", 0))
			_sel_x = int(raw_s.get("x", -1))
			_sel_y = int(raw_s.get("y", -1))
			refresh_world_atlas(_world_atlas_base_title)
			var pinfo: Dictionary = _overlay_data.get("player", {}) if _overlay_data.get("player", null) is Dictionary else {}
			call_deferred("_deferred_center_on_tile", int(pinfo.get("x", _world_atlas_w / 2)), int(pinfo.get("y", _world_atlas_h / 2)))
			return


func _on_search_submitted(q: String) -> void:
	var needle := q.strip_edges().to_lower()
	if needle == "" or _overlay_data.is_empty():
		return
	var sites: Array = _overlay_data.get("sites", [])
	for raw_s in sites:
		if raw_s is Dictionary and str(raw_s.get("name", "")).to_lower().contains(needle):
			_sel_kind = "site"
			_sel_id = int(raw_s.get("id", 0))
			_sel_x = int(raw_s.get("x", 0))
			_sel_y = int(raw_s.get("y", 0))
			refresh_world_atlas(_world_atlas_base_title)
			_center_on_tile(_sel_x, _sel_y)
			return
	var rumors: Array = _overlay_data.get("rumor_zones", [])
	for raw_r in rumors:
		if raw_r is Dictionary and str(raw_r.get("title", "")).to_lower().contains(needle):
			_sel_kind = "rumor"
			_sel_id = int(raw_r.get("id", 0))
			_sel_x = int(raw_r.get("cx", 0))
			_sel_y = int(raw_r.get("cy", 0))
			refresh_world_atlas(_world_atlas_base_title)
			_center_on_tile(_sel_x, _sel_y)
			return
	var parties: Array = _overlay_data.get("pinpointed_parties", [])
	for raw_p in parties:
		if raw_p is Dictionary and str(raw_p.get("name", "")).to_lower().contains(needle):
			_sel_kind = "party"
			_sel_id = int(raw_p.get("id", 0))
			_sel_x = int(raw_p.get("x", 0))
			_sel_y = int(raw_p.get("y", 0))
			refresh_world_atlas(_world_atlas_base_title)
			_center_on_tile(_sel_x, _sel_y)
			return
	world_atlas_footer_lbl.text = "No discovered site, rumor, or sensed party matches '%s'." % q.strip_edges()


func _center_on_player() -> void:
	var pinfo: Dictionary = _overlay_data.get("player", {}) if _overlay_data.get("player", null) is Dictionary else {}
	_center_on_tile(int(pinfo.get("x", _world_atlas_w / 2)), int(pinfo.get("y", _world_atlas_h / 2)))


func _center_on_tile(tx: int, ty: int) -> void:
	if world_atlas_scroll == null or world_atlas_tex == null or _world_atlas_w <= 0 or _world_atlas_h <= 0:
		return
	var sz: Vector2 = world_atlas_tex.custom_minimum_size
	var fx: float = (float(tx) + 0.5) / float(_world_atlas_w) * sz.x
	var fy: float = (float(ty) + 0.5) / float(_world_atlas_h) * sz.y
	world_atlas_scroll.scroll_horizontal = maxi(0, int(fx - world_atlas_scroll.size.x * 0.5))
	world_atlas_scroll.scroll_vertical = maxi(0, int(fy - world_atlas_scroll.size.y * 0.5))


func _atlas_coords_from_pos(pos: Vector2) -> Vector2i:
	var sz: Vector2 = world_atlas_tex.size
	if sz.x <= 0.0 or sz.y <= 0.0:
		return Vector2i(-1, -1)
	var tx := clampi(int(floor(pos.x * float(_world_atlas_w) / sz.x)), 0, _world_atlas_w - 1)
	var ty := clampi(int(floor(pos.y * float(_world_atlas_h) / sz.y)), 0, _world_atlas_h - 1)
	return Vector2i(tx, ty)


func _needs_two_tap() -> bool:
	return _host != null and _host.is_atlas_two_tap_confirm()


func _select_hit_at(tc: Vector2i, pos: Vector2) -> void:
	if _overlay_data.is_empty():
		_sel_kind = "tile"
		_sel_id = 0
		_sel_x = tc.x
		_sel_y = tc.y
		return
	var sx: float = world_atlas_tex.size.x / float(maxi(1, _world_atlas_w))
	var sy: float = world_atlas_tex.size.y / float(maxi(1, _world_atlas_h))
	var px_dist := func(gx: float, gy: float) -> float:
		return pos.distance_to(Vector2((gx + 0.5) * sx, (gy + 0.5) * sy))

	# Priority 1: Tier-2 pinpointed moving parties
	if bool(_atlas_layers.get("intel", true)):
		var parties: Array = _overlay_data.get("pinpointed_parties", [])
		for raw_pt in parties:
			if raw_pt is Dictionary and px_dist.call(float(raw_pt.get("x", 0)), float(raw_pt.get("y", 0))) <= 18.0:
				_sel_kind = "party"
				_sel_id = int(raw_pt.get("id", 0))
				_sel_x = int(raw_pt.get("x", 0))
				_sel_y = int(raw_pt.get("y", 0))
				return

	# Priority 2: Sites (including multi-tile districts)
	var sites: Array = _overlay_data.get("sites", [])
	for raw_s in sites:
		if not (raw_s is Dictionary):
			continue
		var s: Dictionary = raw_s
		var hit: bool = px_dist.call(float(s.get("x", 0)), float(s.get("y", 0))) <= 20.0
		if not hit and world_atlas_zoom >= 3:
			var dists: Array = s.get("districts", [])
			for raw_dt in dists:
				if raw_dt is Dictionary and px_dist.call(float(raw_dt.get("x", 0)), float(raw_dt.get("y", 0))) <= maxf(16.0, sx * 0.65):
					hit = true
					break
		if hit:
			_sel_kind = "site"
			_sel_id = int(s.get("id", 0))
			_sel_x = int(s.get("x", 0))
			_sel_y = int(s.get("y", 0))
			return

	# Priority 3: Tier-1 fuzzy `?` Rumor Zones
	if bool(_atlas_layers.get("intel", true)):
		var rumors: Array = _overlay_data.get("rumor_zones", [])
		for raw_r in rumors:
			if not (raw_r is Dictionary):
				continue
			var rm: Dictionary = raw_r
			var rad_px: float = maxf(24.0, float(rm.get("radius", 4)) * sx)
			if px_dist.call(float(rm.get("cx", 0)), float(rm.get("cy", 0))) <= rad_px:
				_sel_kind = "rumor"
				_sel_id = int(rm.get("id", 0))
				_sel_x = int(rm.get("cx", 0))
				_sel_y = int(rm.get("cy", 0))
				return

	_sel_kind = "tile"
	_sel_id = 0
	_sel_x = tc.x
	_sel_y = tc.y


func _on_world_atlas_input(ev: InputEvent) -> void:
	if _host.sim == null:
		return
	if ev is InputEventMouseMotion and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
		if _atlas_pan_dragging:
			var delta: Vector2 = ev.global_position - _atlas_pan_start
			world_atlas_scroll.scroll_horizontal = maxi(0, int(_atlas_scroll_start.x - delta.x))
			world_atlas_scroll.scroll_vertical = maxi(0, int(_atlas_scroll_start.y - delta.y))
		else:
			var tc := _atlas_coords_from_pos(ev.position)
			if tc.x >= 0 and tc != _last_hover_tc:
				_last_hover_tc = tc
				world_atlas_footer_lbl.text = _host.sim.atlas_tile_info(tc.x, tc.y) + "   |   Click to inspect · Double-click or press Travel Here"
	elif ev is InputEventScreenDrag and ev.index == 0:
		var d2: Vector2 = ev.position - _atlas_press_pos
		if d2.length() > 10.0:
			_atlas_pan_dragging = true
			world_atlas_scroll.scroll_horizontal = maxi(0, int(world_atlas_scroll.scroll_horizontal - ev.relative.x))
			world_atlas_scroll.scroll_vertical = maxi(0, int(world_atlas_scroll.scroll_vertical - ev.relative.y))
	elif ev is InputEventScreenTouch and ev.index == 0:
		if ev.pressed:
			_atlas_press_pos = ev.position
			_atlas_has_press = true
			_atlas_pan_dragging = false
		elif _atlas_has_press:
			_atlas_has_press = false
			if not _atlas_pan_dragging and ev.position.distance_to(_atlas_press_pos) < 16.0:
				var tc := _atlas_coords_from_pos(ev.position)
				_select_hit_at(tc, ev.position)
				refresh_world_atlas(_world_atlas_base_title)
			_atlas_pan_dragging = false
	elif ev is InputEventMouseButton and int(ev.device) != InputEvent.DEVICE_ID_EMULATION:
		if ev.button_index == MOUSE_BUTTON_WHEEL_UP and ev.pressed:
			var focus_tc := _atlas_coords_from_pos(ev.position)
			world_atlas_zoom = clampi(world_atlas_zoom + 1, 1, 4)
			world_atlas_tex.accept_event()
			refresh_world_atlas(_world_atlas_base_title)
			if focus_tc.x >= 0:
				_center_on_tile(focus_tc.x, focus_tc.y)
		elif ev.button_index == MOUSE_BUTTON_WHEEL_DOWN and ev.pressed:
			var focus_tc := _atlas_coords_from_pos(ev.position)
			world_atlas_zoom = clampi(world_atlas_zoom - 1, 1, 4)
			world_atlas_tex.accept_event()
			refresh_world_atlas(_world_atlas_base_title)
			if focus_tc.x >= 0:
				_center_on_tile(focus_tc.x, focus_tc.y)
		elif ev.button_index == MOUSE_BUTTON_LEFT:
			if ev.pressed:
				_atlas_press_pos = ev.position
				_atlas_pan_start = ev.global_position
				_atlas_scroll_start = Vector2(world_atlas_scroll.scroll_horizontal, world_atlas_scroll.scroll_vertical)
				_atlas_has_press = true
				_atlas_pan_dragging = false
			elif _atlas_has_press:
				_atlas_has_press = false
				if not _atlas_pan_dragging and ev.position.distance_to(_atlas_press_pos) < 12.0:
					var tc := _atlas_coords_from_pos(ev.position)
					var now_ms := Time.get_ticks_msec()
					var dbl: bool = (not _needs_two_tap()) and (now_ms - _last_click_ms < 360) and _last_click_tc == tc
					_last_click_ms = now_ms
					_last_click_tc = tc
					if dbl and tc.x >= 0 and _sel_kind != "rumor":
						world_atlas_footer_lbl.text = _host.sim.atlas_travel_to(tc.x, tc.y)
						refresh_world_atlas(_world_atlas_base_title)
					else:
						_select_hit_at(tc, ev.position)
						refresh_world_atlas(_world_atlas_base_title)
				_atlas_pan_dragging = false


func _fit_map_and_redraw() -> void:
	if world_atlas_scroll == null or world_atlas_tex == null:
		return
	var vp_fallback: Vector2 = _host.get_viewport_rect().size
	var is_cmp: bool = vp_fallback.x <= 860.0 or vp_fallback.y <= 440.0
	var side_w: float = 0.0 if _card_collapsed else (220.0 if is_cmp else 296.0)
	var avail_w: float = world_atlas_scroll.size.x - 10.0 if world_atlas_scroll.size.x >= 120.0 else maxf(280.0, vp_fallback.x - side_w - 60.0)
	var avail_h: float = world_atlas_scroll.size.y - 10.0 if world_atlas_scroll.size.y >= 100.0 else maxf(180.0, vp_fallback.y - (110.0 if is_cmp else 160.0))
	var fit_px: float = maxf(2.0, minf(avail_w / float(maxi(1, _world_atlas_w)), avail_h / float(maxi(1, _world_atlas_h))))
	var tile_px: float = fit_px
	if world_atlas_zoom == 2:
		tile_px = maxf(fit_px * 2.2, 6.5)
	elif world_atlas_zoom == 3:
		tile_px = maxf(fit_px * 4.5, 14.0)
	elif world_atlas_zoom >= 4:
		tile_px = 28.0
	world_atlas_tex.custom_minimum_size = Vector2(_world_atlas_w, _world_atlas_h) * tile_px
	if world_atlas_minimap_inset != null:
		world_atlas_minimap_inset.visible = (world_atlas_zoom >= 2)
		var mw := 118.0 if is_cmp else 168.0
		var mh := 74.0 if is_cmp else 106.0
		world_atlas_minimap_inset.offset_left = 10.0
		world_atlas_minimap_inset.offset_right = 10.0 + mw
		world_atlas_minimap_inset.offset_bottom = -10.0
		world_atlas_minimap_inset.offset_top = -10.0 - mh
		world_atlas_minimap_inset.queue_redraw()
	if world_atlas_overlay != null:
		world_atlas_overlay.queue_redraw()


func spotlight_coord(x: int, y: int, label_s: String) -> void:
	world_atlas_spotlight_coord = Vector2i(x, y)
	world_atlas_spotlight_label = label_s
	_sel_kind = "tile"
	_sel_id = 0
	_sel_x = x
	_sel_y = y
	if world_atlas_info_lbl != null:
		world_atlas_info_lbl.text = "Pinned Spotlight: %s [%d, %d]\nUse Clear to dismiss this marker." % [label_s, x, y]
	if world_atlas_zoom >= 2:
		call_deferred("_deferred_center_on_tile", x, y)
	if world_atlas_overlay != null:
		world_atlas_overlay.queue_redraw()
	if world_atlas_minimap_inset != null:
		world_atlas_minimap_inset.queue_redraw()


func refresh_world_atlas(title_s: String) -> void:
	if _host.sim == null or world_atlas_panel == null:
		return
	var sim = _host.sim
	var theme = _host._theme
	var just_opened := not world_atlas_panel.visible
	world_atlas_panel.visible = true
	if just_opened:
		_atlas_pending_tile = Vector2i(-1, -1)
		_atlas_pending_array_id = -1
		var vp_now: Vector2 = _host.get_viewport_rect().size
		var is_cmp_now: bool = vp_now.x <= 860.0 or vp_now.y <= 440.0
		if world_atlas_side_panel != null:
			world_atlas_side_panel.custom_minimum_size = Vector2(215 if is_cmp_now else 296, 0)
		if world_atlas_search != null:
			world_atlas_search.custom_minimum_size = Vector2(96 if is_cmp_now else 150, 26)
		if world_atlas_layer_row != null:
			world_atlas_layer_row.visible = not is_cmp_now
		if world_atlas_layers_toggle_btn != null:
			world_atlas_layers_toggle_btn.text = "Layers ▸" if is_cmp_now else "Layers ▾"
	var hi_col: Color = theme.role("ui_highlight")
	var text_col: Color = theme.role("ui_text")
	var dim_col: Color = theme.role("ui_text_dim")
	var bg_col: Color = theme.role("ui_background")
	bg_col.a = 0.96
	var panel_col: Color = theme.role("ui_panel")
	theme.set_panel_bg(world_atlas_panel, bg_col, hi_col)
	theme.set_panel_bg(world_atlas_side_panel, Color(panel_col.r * 0.55 + 0.03, panel_col.g * 0.55 + 0.04, panel_col.b * 0.55 + 0.06, 0.94), hi_col)
	var clean_title: String = theme.strip_drag_grip(title_s)
	if clean_title != "":
		_world_atlas_base_title = clean_title
	world_atlas_title.text = theme.with_drag_grip(_world_atlas_base_title)
	world_atlas_title.add_theme_color_override("font_color", hi_col)
	theme.restyle_button(world_atlas_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 10)
	for i in world_atlas_tab_btns.size():
		theme.restyle_button(world_atlas_tab_btns[i], bg_col, panel_col, hi_col, text_col, dim_col, i == world_atlas_overlay_mode, 10)
	for i in world_atlas_zoom_btns.size():
		theme.restyle_button(world_atlas_zoom_btns[i], bg_col, panel_col, Color("#58e6f5"), text_col, dim_col, (i + 1) == world_atlas_zoom, 10)

	var layer_caps := {
		"icons": "Icons", "labels": "Labels", "roads": "Roads & Rivers",
		"intel": "Rumors & Intel", "pins": "Quests & Pins", "wars": "Wars & Calamities", "fog": "Fog Shade",
	}
	for lkey in world_atlas_layer_btns.keys():
		var on: bool = bool(_atlas_layers.get(lkey, true))
		var lb: Button = world_atlas_layer_btns[lkey]
		lb.text = ("✓ " if on else "  ") + str(layer_caps.get(lkey, lkey))
		theme.restyle_button(lb, bg_col, panel_col, hi_col if on else dim_col, text_col, dim_col, on, 10)

	var show_roads := bool(_atlas_layers.get("roads", true))
	var show_fog := bool(_atlas_layers.get("fog", true))
	var raster_key := "%d|%d|%s|%s|%s" % [sim.sim_revision(), world_atlas_overlay_mode, world_atlas_spotlight_faction, str(show_roads), str(show_fog)]
	if just_opened or raster_key != _last_raster_key or _world_atlas_cache.is_empty() or _last_raster_data.is_empty():
		var rd: Dictionary = sim.world_atlas_render(
			world_atlas_overlay_mode,
			world_atlas_spotlight_faction,
			show_roads,
			show_fog,
		)
		if not rd.has("width"):
			return
		_last_raster_data = rd
		_world_atlas_w = int(rd.width)
		_world_atlas_h = int(rd.height)
		theme.update_rgba_texture(world_atlas_tex, _world_atlas_cache, _world_atlas_w, _world_atlas_h, rd.rgba)
		_last_raster_key = raster_key
	var d: Dictionary = _last_raster_data

	var ov_raw: String = sim.atlas_overlay_json(world_atlas_overlay_mode, world_atlas_spotlight_faction, _sel_kind, _sel_id, _sel_x, _sel_y)
	var ov_parsed: Variant = JSON.parse_string(ov_raw)
	_overlay_data = ov_parsed if ov_parsed is Dictionary else {}
	if just_opened and _sel_x < 0:
		var pinfo0: Dictionary = _overlay_data.get("player", {}) if _overlay_data.get("player", null) is Dictionary else {}
		_sel_x = int(pinfo0.get("x", 0))
		_sel_y = int(pinfo0.get("y", 0))
	_fit_map_and_redraw()
	if just_opened and world_atlas_zoom > 1:
		var pinfo_c: Dictionary = _overlay_data.get("player", {}) if _overlay_data.get("player", null) is Dictionary else {}
		call_deferred("_deferred_center_on_tile", int(pinfo_c.get("x", _world_atlas_w / 2)), int(pinfo_c.get("y", _world_atlas_h / 2)))

	# Row 3: Live Clickable Ticker (diff-cached)
	var ticker: Array = _overlay_data.get("ticker", [])
	var ticker_key := "%s|%s|%s" % [JSON.stringify(ticker), str(bg_col), str(hi_col)]
	if just_opened or ticker_key != _last_ticker_key:
		_last_ticker_key = ticker_key
		for c in world_atlas_ticker_row.get_children():
			world_atlas_ticker_row.remove_child(c)
			c.queue_free()
		var t_lbl: Label = theme.make_label(10)
		t_lbl.text = "LIVE:"
		t_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
		t_lbl.add_theme_color_override("font_color", hi_col)
		t_lbl.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		world_atlas_ticker_row.add_child(t_lbl)
		if ticker.is_empty():
			var q_lbl: Label = theme.make_label(10)
			q_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
			q_lbl.text = "All quiet within your Divine Sense, visit teahouses, boards, or Gaibang informants for rumors."
			q_lbl.add_theme_color_override("font_color", dim_col)
			world_atlas_ticker_row.add_child(q_lbl)
		else:
			for raw_tk in ticker:
				if not (raw_tk is Dictionary):
					continue
				var tk: Dictionary = raw_tk
				var tb: Button = theme.make_button(str(tk.get("label", "")), 9, false, "silk")
				tb.focus_mode = Control.FOCUS_NONE
				var tcol := Color.html(str(tk.get("color", "#e0b862")))
				var tkind := str(tk.get("kind", "tile"))
				var tid := int(tk.get("id", 0))
				var tx := int(tk.get("x", 0))
				var ty := int(tk.get("y", 0))
				tb.pressed.connect(func() -> void:
					_sel_kind = tkind
					_sel_id = tid
					_sel_x = tx
					_sel_y = ty
					refresh_world_atlas(_world_atlas_base_title)
					_center_on_tile(tx, ty)
				)
				theme.restyle_button(tb, bg_col, panel_col, tcol, text_col, dim_col, true, 9)
				world_atlas_ticker_row.add_child(tb)

	# Right-Sidebar Intelligence Card
	_rebuild_inspector_card(theme, sim, bg_col, panel_col, hi_col, text_col, dim_col)

	var pinfo: Dictionary = _overlay_data.get("player", {}) if _overlay_data.get("player", null) is Dictionary else {}
	world_atlas_info_lbl.text = "You: [%d,%d] · %s · Sense: %s" % [
		int(pinfo.get("x", 0)), int(pinfo.get("y", 0)),
		str(pinfo.get("province", "")), str(pinfo.get("sense_label", "3 Tiles (Mortal)")),
	]
	world_atlas_info_lbl.add_theme_color_override("font_color", dim_col)
	world_atlas_footer_lbl.add_theme_color_override("font_color", hi_col)
	if world_atlas_footer_lbl.text == "":
		world_atlas_footer_lbl.text = "Click any site, rumor ring, or party to inspect  ·  Scroll to zoom  ·  Drag to pan"

	# Faction Legend (diff-cached)
	if world_atlas_factions_box != null:
		var facs: Array = d.get("factions", [])
		var fac_key := "%d|%s|%d|%s|%s" % [world_atlas_overlay_mode, world_atlas_spotlight_faction, facs.size(), _last_raster_key, str(bg_col)]
		if just_opened or fac_key != _last_factions_key:
			_last_factions_key = fac_key
			for c in world_atlas_factions_box.get_children():
				world_atlas_factions_box.remove_child(c)
				c.queue_free()
			if world_atlas_overlay_mode == 1 and not facs.is_empty():
				var fhdr_row := HBoxContainer.new()
				fhdr_row.add_theme_constant_override("separation", 4)
				var fhdr: Label = theme.make_label(10)
				fhdr.text = "Factions (Tap to Spotlight):"
				fhdr.size_flags_horizontal = Control.SIZE_EXPAND_FILL
				fhdr.autowrap_mode = TextServer.AUTOWRAP_OFF
				fhdr.add_theme_color_override("font_color", hi_col)
				fhdr_row.add_child(fhdr)
				if world_atlas_spotlight_faction != "" or world_atlas_spotlight_coord.x >= 0:
					var clr_btn: Button = theme.make_button("Clear", 9, false, "silk")
					clr_btn.focus_mode = Control.FOCUS_NONE
					clr_btn.pressed.connect(func() -> void:
						world_atlas_spotlight_faction = ""
						world_atlas_spotlight_coord = Vector2i(-1, -1)
						world_atlas_spotlight_label = ""
						refresh_world_atlas(_world_atlas_base_title)
					)
					theme.restyle_button(clr_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 9)
					fhdr_row.add_child(clr_btn)
				world_atlas_factions_box.add_child(fhdr_row)
				for raw_f in facs:
					if not (raw_f is Dictionary):
						continue
					var f: Dictionary = raw_f
					var fid := str(f.get("id", ""))
					var fname := str(f.get("name", fid))
					var fcol := Color8(int(f.get("r", 120)), int(f.get("g", 120)), int(f.get("b", 120)))
					var fstat := str(f.get("status", "NEUTRAL"))
					var hx := int(f.get("hq_x", 0))
					var hy := int(f.get("hq_y", 0))
					var is_spot := (fid == world_atlas_spotlight_faction)
					var frow := HBoxContainer.new()
					frow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
					frow.add_theme_constant_override("separation", 4)
					var swatch := ColorRect.new()
					swatch.color = fcol
					swatch.custom_minimum_size = Vector2(12, 12)
					swatch.size_flags_vertical = Control.SIZE_SHRINK_CENTER
					frow.add_child(swatch)
					var ftier := str(f.get("tier", "Great Power"))
					var tier_tag := "P" if ftier == "Player Sect" else ("C" if ftier == "Custom Sect" else ("R" if ftier == "Regional Power" else "G"))
					var fb: Button = theme.make_button("[%s] %s [%s] P%d" % [tier_tag, fname, fstat, int(f.get("power", 0))], 9, is_spot, "silk")
					fb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
					fb.alignment = HORIZONTAL_ALIGNMENT_LEFT
					fb.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
					fb.focus_mode = Control.FOCUS_NONE
					fb.pressed.connect(func() -> void:
						world_atlas_spotlight_faction = "" if is_spot else fid
						refresh_world_atlas(_world_atlas_base_title)
					)
					theme.restyle_button(fb, bg_col, panel_col, fcol if is_spot else hi_col, text_col, dim_col, is_spot, 9)
					frow.add_child(fb)
					var hqb: Button = theme.make_button("HQ", 9, false, "silk")
					hqb.focus_mode = Control.FOCUS_NONE
					hqb.pressed.connect(func() -> void:
						world_atlas_footer_lbl.text = sim.atlas_chart_route(hx, hy, false)
						_center_on_tile(hx, hy)
						refresh_world_atlas(_world_atlas_base_title)
					)
					theme.restyle_button(hqb, bg_col, panel_col, hi_col, text_col, dim_col, false, 9)
					frow.add_child(hqb)
					world_atlas_factions_box.add_child(frow)

	# Waypoints & Teleport Arrays (diff-cached)
	if world_atlas_waypoints_box != null:
		var wp_raw: String = sim.atlas_waypoints_json() if sim.has_method("atlas_waypoints_json") else "{}"
		var wp_key := "%s|%s" % [wp_raw, str(bg_col)]
		if just_opened or wp_key != _last_waypoints_key:
			_last_waypoints_key = wp_key
			for c in world_atlas_waypoints_box.get_children():
				world_atlas_waypoints_box.remove_child(c)
				c.queue_free()
			var wp_parsed: Variant = JSON.parse_string(wp_raw)
			var wps: Array = wp_parsed.get("waypoints", []) if wp_parsed is Dictionary and wp_parsed.get("waypoints", null) is Array else []
			if not wps.is_empty():
				var whdr: Label = theme.make_label(10)
				whdr.text = "Waypoints & Arrays:"
				whdr.add_theme_color_override("font_color", hi_col)
				world_atlas_waypoints_box.add_child(whdr)
				for raw_wp in wps.slice(0, 6):
					if not (raw_wp is Dictionary):
						continue
					var wp: Dictionary = raw_wp
					var wp_pos: Dictionary = wp.get("pos", {}) if wp.get("pos", null) is Dictionary else {}
					var wx := int(wp_pos.get("x", 0))
					var wy := int(wp_pos.get("y", 0))
					var wlabel := str(wp.get("label", "Waypoint"))
					var wb: Button = theme.make_button("%s [%d,%d]" % [wlabel, wx, wy], 9, false, "silk")
					wb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
					wb.alignment = HORIZONTAL_ALIGNMENT_LEFT
					wb.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
					wb.focus_mode = Control.FOCUS_NONE
					wb.pressed.connect(func() -> void:
						_sel_kind = "tile"
						_sel_id = 0
						_sel_x = wx
						_sel_y = wy
						world_atlas_footer_lbl.text = sim.atlas_chart_route(wx, wy, false)
						_center_on_tile(wx, wy)
						refresh_world_atlas(_world_atlas_base_title)
					)
					theme.restyle_button(wb, bg_col, panel_col, hi_col, text_col, dim_col, false, 9)
					world_atlas_waypoints_box.add_child(wb)

	var arrays_key := "%s|%s" % [_last_raster_key, str(bg_col)]
	if just_opened or arrays_key != _last_arrays_key:
		_last_arrays_key = arrays_key
		for c in world_atlas_arrays_box.get_children():
			world_atlas_arrays_box.remove_child(c)
			c.queue_free()
		var sites_a: Array = d.get("sites", [])
		for raw_sa in sites_a:
			if not (raw_sa is Dictionary):
				continue
			var s: Dictionary = raw_sa
			if str(s.get("tag", "")) != "provincial_teleport_array":
				continue
			var sid := int(s.id)
			var sx := int(s.x)
			var sy := int(s.y)
			var btn: Button = theme.make_button("[ARRAY] %s [%d,%d]" % [str(s.name), sx, sy], 9, true, "silk")
			btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			btn.alignment = HORIZONTAL_ALIGNMENT_LEFT
			btn.focus_mode = Control.FOCUS_NONE
			btn.pressed.connect(func() -> void:
				world_atlas_footer_lbl.text = sim.atlas_teleport_array(sid)
				refresh_world_atlas(_world_atlas_base_title)
			)
			theme.restyle_button(btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 9)
			world_atlas_arrays_box.add_child(btn)
		theme.configure_touch_scroll(world_atlas_arr_scroll)


func _rebuild_inspector_card(theme, sim, bg_col: Color, panel_col: Color, hi_col: Color, text_col: Color, dim_col: Color) -> void:
	for c in world_atlas_inspector_box.get_children():
		world_atlas_inspector_box.remove_child(c)
		c.queue_free()
	var ins: Dictionary = _overlay_data.get("inspector", {}) if _overlay_data.get("inspector", null) is Dictionary else {}
	if ins.is_empty():
		return
	var ikind := str(ins.get("kind", "tile"))
	var tx := int(ins.get("tx", 0))
	var ty := int(ins.get("ty", 0))

	var head := HBoxContainer.new()
	head.add_theme_constant_override("separation", 8)
	world_atlas_inspector_box.add_child(head)
	if ikind == "rumor":
		var seal: PanelContainer = theme.make_panel(0, true)
		seal.custom_minimum_size = Vector2(36, 36)
		seal.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		var ql: Label = theme.make_label(18)
		ql.text = "?"
		ql.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		ql.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
		ql.add_theme_color_override("font_color", Color("#ffe38a"))
		seal.add_child(ql)
		head.add_child(seal)
	else:
		var sp_key := str(ins.get("sprite", ""))
		if sp_key != "":
			var ico := TextureRect.new()
			ico.texture = _get_sprite(sp_key)
			ico.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
			ico.custom_minimum_size = Vector2(34, 34)
			ico.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
			ico.size_flags_vertical = Control.SIZE_SHRINK_CENTER
			head.add_child(ico)

	var hvb := VBoxContainer.new()
	hvb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hvb.add_theme_constant_override("separation", 1)
	var t_l: Label = theme.make_label(12)
	t_l.text = str(ins.get("title", "Location"))
	t_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	t_l.add_theme_color_override("font_color", Color("#ffe38a") if ikind == "rumor" else hi_col)
	hvb.add_child(t_l)
	var sub_l: Label = theme.make_label(10)
	sub_l.text = str(ins.get("subtitle", ""))
	sub_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	sub_l.add_theme_color_override("font_color", Color("#f2a64c") if ikind == "rumor" else text_col)
	hvb.add_child(sub_l)
	var meta_l: Label = theme.make_label(9)
	meta_l.text = str(ins.get("meta", ""))
	meta_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	meta_l.add_theme_color_override("font_color", dim_col)
	hvb.add_child(meta_l)
	head.add_child(hvb)

	if ikind == "rumor":
		var src_l: Label = theme.make_label(9)
		src_l.text = "Source: %s\n\"%s\"" % [str(ins.get("source", "")), str(ins.get("quote", ""))]
		src_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		src_l.add_theme_color_override("font_color", Color("#f2e4c4"))
		world_atlas_inspector_box.add_child(src_l)
		var sn_l: Label = theme.make_label(9)
		sn_l.text = str(ins.get("sense_note", ""))
		sn_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		sn_l.add_theme_color_override("font_color", Color("#9ef2fc"))
		world_atlas_inspector_box.add_child(sn_l)
	else:
		var lines: Array = ins.get("lines", [])
		for raw_ln in lines:
			var ln: Label = theme.make_label(10)
			ln.text = str(raw_ln)
			ln.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			ln.add_theme_color_override("font_color", Color("#ffaaaa") if str(raw_ln).begins_with("⚔") else text_col)
			world_atlas_inspector_box.add_child(ln)

	var trav_btn: Button = theme.make_button(str(ins.get("travel_label", "★ Travel Here")), 10, true, "silk")
	trav_btn.focus_mode = Control.FOCUS_NONE
	trav_btn.pressed.connect(func() -> void:
		if _needs_two_tap():
			var tc := Vector2i(tx, ty)
			if _atlas_pending_tile == tc:
				_atlas_pending_tile = Vector2i(-1, -1)
				world_atlas_footer_lbl.text = sim.atlas_travel_to(tx, ty)
			else:
				_atlas_pending_tile = tc
				world_atlas_footer_lbl.text = "Tap Travel again to confirm march to [%d,%d]." % [tx, ty]
		else:
			world_atlas_footer_lbl.text = sim.atlas_travel_to(tx, ty)
		refresh_world_atlas(_world_atlas_base_title)
	)
	theme.restyle_button(trav_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 10)
	world_atlas_inspector_box.add_child(trav_btn)

	var act_row := HFlowContainer.new()
	act_row.add_theme_constant_override("h_separation", 4)
	act_row.add_theme_constant_override("v_separation", 3)
	world_atlas_inspector_box.add_child(act_row)

	var pin_btn: Button = theme.make_button("Pin Route", 9, false, "silk")
	pin_btn.focus_mode = Control.FOCUS_NONE
	pin_btn.pressed.connect(func() -> void:
		world_atlas_footer_lbl.text = sim.atlas_chart_route(tx, ty, false)
		refresh_world_atlas(_world_atlas_base_title)
	)
	theme.restyle_button(pin_btn, bg_col, panel_col, Color("#58e6f5"), text_col, dim_col, false, 9)
	act_row.add_child(pin_btn)

	if ikind == "rumor":
		var rid := int(ins.get("id", 0))
		var inf_b: Button = theme.make_button("Informant (%s)" % str(ins.get("informant_cost", "35c")), 9, false, "silk")
		inf_b.focus_mode = Control.FOCUS_NONE
		inf_b.pressed.connect(func() -> void:
			var resp: Variant = JSON.parse_string(sim.atlas_intel_act("buy_informant", rid))
			if resp is Dictionary:
				world_atlas_footer_lbl.text = str(resp.get("message", ""))
			refresh_world_atlas(_world_atlas_base_title)
		)
		theme.restyle_button(inf_b, bg_col, panel_col, Color("#f2c85b"), text_col, dim_col, false, 9)
		act_row.add_child(inf_b)
		var div_b: Button = theme.make_button("Divine (25 Qi)", 9, false, "silk")
		div_b.focus_mode = Control.FOCUS_NONE
		div_b.pressed.connect(func() -> void:
			var resp: Variant = JSON.parse_string(sim.atlas_intel_act("divine_rumor", rid))
			if resp is Dictionary:
				world_atlas_footer_lbl.text = str(resp.get("message", ""))
			refresh_world_atlas(_world_atlas_base_title)
		)
		theme.restyle_button(div_b, bg_col, panel_col, Color("#7cf2dc"), text_col, dim_col, false, 9)
		act_row.add_child(div_b)
	elif ikind == "site":
		var fac := str(ins.get("faction", ""))
		if fac != "":
			var sp_b: Button = theme.make_button("Spotlight", 9, false, "silk")
			sp_b.focus_mode = Control.FOCUS_NONE
			sp_b.pressed.connect(func() -> void:
				world_atlas_spotlight_faction = "" if world_atlas_spotlight_faction == fac else fac
				refresh_world_atlas(_world_atlas_base_title)
			)
			theme.restyle_button(sp_b, bg_col, panel_col, Color("#7cf2dc"), text_col, dim_col, false, 9)
			act_row.add_child(sp_b)
		if bool(ins.get("is_array", false)):
			var sid := int(ins.get("id", 0))
			var tp_b: Button = theme.make_button("Use Array", 9, true, "silk")
			tp_b.focus_mode = Control.FOCUS_NONE
			tp_b.pressed.connect(func() -> void:
				world_atlas_footer_lbl.text = sim.atlas_teleport_array(sid)
				refresh_world_atlas(_world_atlas_base_title)
			)
			theme.restyle_button(tp_b, bg_col, panel_col, hi_col, text_col, dim_col, true, 9)
			act_row.add_child(tp_b)
	elif ikind == "tile":
		if bool(ins.get("can_establish_outpost", false)):
			var out_b: Button = theme.make_button("Establish Outpost (80c)", 9, true, "silk")
			out_b.focus_mode = Control.FOCUS_NONE
			out_b.pressed.connect(func() -> void:
				var resp: Variant = JSON.parse_string(sim.atlas_establish_outpost(tx, ty))
				if resp is Dictionary:
					world_atlas_footer_lbl.text = str(resp.get("message", ""))
				refresh_world_atlas(_world_atlas_base_title)
			)
			theme.restyle_button(out_b, bg_col, panel_col, Color("#40dac4"), text_col, dim_col, true, 9)
			act_row.add_child(out_b)
		if not bool(ins.get("province_charted", true)):
			var p_idx := int(ins.get("province_idx", 0))
			var ch_b: Button = theme.make_button("Buy Chart (65c)", 9, false, "silk")
			ch_b.focus_mode = Control.FOCUS_NONE
			ch_b.tooltip_text = "Buy a Cartographer's chart revealing public landmarks in this province"
			ch_b.pressed.connect(func() -> void:
				var resp: Variant = JSON.parse_string(sim.atlas_intel_act("buy_province_chart", p_idx))
				if resp is Dictionary:
					world_atlas_footer_lbl.text = str(resp.get("message", ""))
				refresh_world_atlas(_world_atlas_base_title)
			)
			theme.restyle_button(ch_b, bg_col, panel_col, Color("#f2c85b"), text_col, dim_col, false, 9)
			act_row.add_child(ch_b)
		var om_b: Button = theme.make_button("Divine Omens", 9, false, "silk")
		om_b.focus_mode = Control.FOCUS_NONE
		om_b.tooltip_text = "Project active meteors, mirages, ghost markets & beast tides as amber pins"
		om_b.pressed.connect(func() -> void:
			var resp: Variant = JSON.parse_string(sim.atlas_intel_act("divine_omens", 0))
			if resp is Dictionary:
				world_atlas_footer_lbl.text = str(resp.get("message", ""))
			refresh_world_atlas(_world_atlas_base_title)
		)
		theme.restyle_button(om_b, bg_col, panel_col, Color("#ffb83c"), text_col, dim_col, false, 9)
		act_row.add_child(om_b)


func build_compendium(host, theme) -> PanelContainer:
	_host = host
	compendium_panel = theme.make_panel(14, true, "silk")
	compendium_panel.visible = false
	compendium_panel.anchor_left = 0.05
	compendium_panel.anchor_right = 0.95
	compendium_panel.anchor_top = 0.06
	compendium_panel.anchor_bottom = 0.94
	host.add_child(compendium_panel)

	var vbox := VBoxContainer.new()
	vbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	vbox.add_theme_constant_override("separation", 8)
	compendium_panel.add_child(vbox)

	var hdr := HBoxContainer.new()
	hdr.add_theme_constant_override("separation", 8)
	host._bind_panel_drag(hdr, compendium_panel, "compendium")
	vbox.add_child(hdr)
	compendium_title_lbl = theme.make_label(20)
	compendium_title_lbl.text = theme.with_drag_grip("Dao Compendium & Controls Encyclopedia (? / F1)")
	compendium_title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hdr.add_child(compendium_title_lbl)

	compendium_search = LineEdit.new()
	theme.style_input(compendium_search, "silk")
	compendium_search.placeholder_text = "Search mechanics, hotkeys, Feng Shui, alchemy, Ti Xiu..."
	compendium_search.custom_minimum_size = Vector2(320, 0)
	compendium_search.text_changed.connect(func(_new_t: String) -> void: refresh_compendium())
	compendium_search.gui_input.connect(func(ev: InputEvent) -> void:
		if ev is InputEventKey and ev.pressed and ev.keycode == KEY_ESCAPE:
			compendium_search.release_focus()
			_host._callbacks.close_modal.call()
			compendium_panel.visible = false
			_host.get_viewport().set_input_as_handled()
	)
	hdr.add_child(compendium_search)

	compendium_clear_btn = theme.make_button("Clear", 12, false, "silk")
	compendium_clear_btn.focus_mode = Control.FOCUS_NONE
	compendium_clear_btn.pressed.connect(func() -> void:
		compendium_search.text = ""
		refresh_compendium()
	)
	hdr.add_child(compendium_clear_btn)

	compendium_close_btn = theme.make_button("Close (Esc)", 13, false, "silk")
	compendium_close_btn.focus_mode = Control.FOCUS_NONE
	compendium_close_btn.pressed.connect(func() -> void:
		compendium_search.release_focus()
		compendium_panel.visible = false
		_host._callbacks.close_modal.call()
	)
	hdr.add_child(compendium_close_btn)

	var tabs_row := HFlowContainer.new()
	tabs_row.add_theme_constant_override("h_separation", 6)
	tabs_row.add_theme_constant_override("v_separation", 4)
	vbox.add_child(tabs_row)
	var cat_names := [
		"All & Controls", "1. Survival", "2. Cultivation",
		"3. Craft & Alchemy", "4. Feng Shui", "5. Jianghu & Atlas", "6. Alt Paths", "7. Mythos & Lore", "Controls (F1 / ?)"
	]
	for ci in cat_names.size():
		var cid := ci
		var tb: Button = theme.make_button(cat_names[ci], 12, ci == 0, "silk")
		tb.focus_mode = Control.FOCUS_NONE
		tb.pressed.connect(func() -> void:
			compendium_category = cid
			refresh_compendium()
		)
		tabs_row.add_child(tb)
		compendium_tab_btns.append(tb)

	compendium_rich = RichTextLabel.new()
	compendium_rich.bbcode_enabled = true
	compendium_rich.scroll_following = false
	compendium_rich.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	compendium_rich.size_flags_vertical = Control.SIZE_EXPAND_FILL
	compendium_rich.add_theme_font_size_override("normal_font_size", theme.scaled_font(14))
	vbox.add_child(compendium_rich)

	controls_scroll = ScrollContainer.new()
	controls_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	controls_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	controls_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	controls_scroll.visible = false
	theme.configure_touch_scroll(controls_scroll)
	vbox.add_child(controls_scroll)

	controls_vbox = VBoxContainer.new()
	controls_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	controls_vbox.add_theme_constant_override("separation", 8)
	controls_scroll.add_child(controls_vbox)

	compendium_footer_lbl = theme.make_label(12)
	compendium_footer_lbl.text = "Switch chapter tabs, press F1 / ? for Controls, or search any keyword   |   Esc to close"
	vbox.add_child(compendium_footer_lbl)
	return compendium_panel


func open_compendium(cat := 0, query := "") -> void:
	if compendium_panel == null:
		return
	compendium_category = clampi(cat, 0, 8)
	if query != "":
		compendium_search.text = query
	_host.title_modal_kind = "controls_direct"
	_host.modal_panel.visible = false
	compendium_panel.visible = true
	refresh_compendium()


func refresh_compendium() -> void:
	if _host.sim == null or compendium_panel == null:
		return
	var theme = _host._theme
	var hi_col: Color = theme.role("ui_highlight")
	var text_col: Color = theme.role("ui_text")
	var dim_col: Color = theme.role("ui_text_dim")
	var bg_col: Color = theme.role("ui_background")
	bg_col.a = 0.97
	var panel_col: Color = theme.role("ui_panel")
	theme.set_panel_bg(compendium_panel, bg_col, hi_col)
	compendium_title_lbl.add_theme_color_override("font_color", hi_col)
	compendium_footer_lbl.add_theme_color_override("font_color", dim_col)
	compendium_close_btn.text = theme.strip_keybind("Close (Esc)")
	theme.restyle_button(compendium_clear_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
	theme.restyle_button(compendium_close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 13)
	for i in compendium_tab_btns.size():
		theme.restyle_button(compendium_tab_btns[i], bg_col, panel_col, hi_col, text_col, dim_col, i == compendium_category, 12)

	var d: Dictionary = _host._parse_json_dict(_host.sim.dao_compendium_json(compendium_category, compendium_search.text))
	if compendium_category == 8 and controls_scroll != null and controls_vbox != null:
		compendium_rich.visible = false
		controls_scroll.visible = true
		for ch in controls_vbox.get_children():
			controls_vbox.remove_child(ch)
			ch.queue_free()
		var groups: Array = d.get("control_groups", [])
		if groups.is_empty():
			var empty_l: Label = theme.make_label(13)
			empty_l.text = "No controls match '%s'. Clear the search box to view all bindings." % compendium_search.text
			empty_l.add_theme_color_override("font_color", dim_col)
			empty_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			controls_vbox.add_child(empty_l)
		else:
			for grp in groups:
				if not (grp is Dictionary):
					continue
				var gcard := PanelContainer.new()
				var gsb := StyleBoxFlat.new()
				gsb.bg_color = Color(0.055, 0.08, 0.105, 0.96)
				gsb.border_color = Color(hi_col.r, hi_col.g, hi_col.b, 0.55)
				gsb.set_border_width_all(1)
				gsb.set_corner_radius_all(6)
				gsb.content_margin_left = 10
				gsb.content_margin_right = 10
				gsb.content_margin_top = 8
				gsb.content_margin_bottom = 8
				gcard.add_theme_stylebox_override("panel", gsb)
				controls_vbox.add_child(gcard)

				var gv := VBoxContainer.new()
				gv.add_theme_constant_override("separation", 5)
				gcard.add_child(gv)

				var glbl: Label = theme.make_label(14)
				glbl.text = str(grp.get("title", "Controls"))
				glbl.add_theme_color_override("font_color", hi_col)
				gv.add_child(glbl)

				for item in grp.get("entries", []):
					if not (item is Dictionary):
						continue
					var row := HBoxContainer.new()
					row.add_theme_constant_override("separation", 10)
					gv.add_child(row)

					var kbox := PanelContainer.new()
					var ksb := StyleBoxFlat.new()
					ksb.bg_color = Color(0.11, 0.13, 0.16, 1.0)
					ksb.border_color = Color(hi_col.r, hi_col.g, hi_col.b, 0.45)
					ksb.set_border_width_all(1)
					ksb.set_corner_radius_all(4)
					ksb.content_margin_left = 8
					ksb.content_margin_right = 8
					ksb.content_margin_top = 4
					ksb.content_margin_bottom = 4
					kbox.add_theme_stylebox_override("panel", ksb)
					kbox.custom_minimum_size = Vector2(215, 0)
					kbox.size_flags_vertical = Control.SIZE_SHRINK_CENTER
					row.add_child(kbox)

					var klbl: Label = theme.make_label(12)
					klbl.text = str(item.get("keys", ""))
					klbl.add_theme_color_override("font_color", hi_col)
					klbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
					kbox.add_child(klbl)

					var dlbl: Label = theme.make_label(12)
					dlbl.text = str(item.get("desc", ""))
					dlbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
					dlbl.size_flags_vertical = Control.SIZE_SHRINK_CENTER
					dlbl.add_theme_color_override("font_color", text_col)
					dlbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
					row.add_child(dlbl)
		controls_scroll.scroll_vertical = 0
		return

	if controls_scroll != null:
		controls_scroll.visible = false
	compendium_rich.visible = true
	var entries: Array = d.get("entries", [])
	var controls: Array = d.get("controls", [])
	var hi_hex := "#" + hi_col.to_html(false)
	var txt_hex := "#" + text_col.to_html(false)
	var dim_hex := "#" + dim_col.to_html(false)
	var blocks: PackedStringArray = PackedStringArray()
	for e in entries:
		var t_s := str(e.get("title", "")).replace("[", "[lb]")
		var k_s := str(e.get("hotkeys", "")).replace("[", "[lb]")
		var s_s := str(e.get("summary", "")).replace("[", "[lb]")
		var ex_s := str(e.get("worked_example", "")).replace("[", "[lb]")
		blocks.append("[color=%s][b]%s[/b][/color]  [color=%s][lb]%s[rb][/color]\n[color=%s]%s[/color]\n[color=#8fd49e]Worked Example: %s[/color]\n" % [
			hi_hex, t_s, dim_hex, k_s, txt_hex, s_s, ex_s
		])
	if not controls.is_empty():
		blocks.append("[color=%s][b]─── Keyboard & Mouse Controls Reference ───[/b][/color]" % hi_hex)
		for cl in controls:
			var ct := str(cl.get("text", "")).replace("[", "[lb]")
			var ccol: Color = theme.slot_color(int(cl.get("slot", int(theme.roles.get("ui_text", 31)))))
			var chex: String = "#" + ccol.to_html(false)
			blocks.append("[color=%s]%s[/color]" % [chex, ct])
	if blocks.is_empty():
		blocks.append("[color=%s]No entries match '%s'. Clear the filter or switch chapter tabs.[/color]" % [dim_hex, compendium_search.text.replace("[", "[lb]")])
	compendium_rich.text = "\n".join(blocks)
	compendium_rich.add_theme_font_size_override("normal_font_size", theme.scaled_font(14))
	compendium_rich.scroll_to_line(0)


func cleanup_refs() -> void:
	if world_atlas_overlay != null:
		world_atlas_overlay.owner_ctrl = null
		world_atlas_overlay.font = null
	if world_atlas_minimap_inset != null:
		world_atlas_minimap_inset.owner_ctrl = null
	_world_atlas_cache.clear()
	_last_raster_data.clear()
	_overlay_data.clear()
	_host = null
