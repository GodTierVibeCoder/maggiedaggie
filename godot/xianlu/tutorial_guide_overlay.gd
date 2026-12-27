extends Control
class_name TutorialGuideOverlay
## Reusable non-blocking In-Window Tutorial Spotlight & Callout Overlay (`v0.5.30`).
## Draws a pulsing warm-gold spotlight frame + viewport-clamped floating callout pill
## directly over the exact tab, item/recipe row, or action button needed for the active step.
## Every node uses MOUSE_FILTER_IGNORE so clicks pass straight through!

var _theme = null
var _window_roots: Dictionary = {}
var _guide: Dictionary = {}
var _active_target: Control = null
var _active_rect: Rect2 = Rect2()
var _active_callout := ""
var _active_id := ""
var _pulse_t := 0.0
var _last_scrolled_sig := ""

var _callout_panel: PanelContainer
var _callout_lbl: Label


func setup(p_theme, roots: Dictionary) -> void:
	_theme = p_theme
	_window_roots = roots
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)
	z_index = 95

	_callout_panel = PanelContainer.new()
	_callout_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_callout_panel.visible = false
	var sb := StyleBoxFlat.new()
	sb.bg_color = Color(0.08, 0.09, 0.13, 0.96)
	sb.border_color = Color(0.95, 0.79, 0.34, 1.0)
	sb.set_border_width_all(2)
	sb.set_corner_radius_all(5)
	sb.content_margin_left = 8
	sb.content_margin_right = 8
	sb.content_margin_top = 3
	sb.content_margin_bottom = 3
	_callout_panel.add_theme_stylebox_override("panel", sb)
	add_child(_callout_panel)

	_callout_lbl = Label.new()
	_callout_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_callout_lbl.add_theme_font_size_override("font_size", 11)
	_callout_lbl.add_theme_color_override("font_color", Color(1.0, 0.91, 0.56))
	if _theme != null and _theme.has_method("get_ui_font"):
		var f: Font = _theme.get_ui_font()
		if f != null:
			_callout_lbl.add_theme_font_override("font", f)
	_callout_panel.add_child(_callout_lbl)


func set_guide(active: bool, window_id: String, tab_id: String, control_id: String, callout: String) -> void:
	if not active or window_id == "":
		if not _guide.is_empty():
			_guide.clear()
			_clear_active()
		return
	var next := {
		"window": window_id,
		"tab": tab_id,
		"control": control_id,
		"callout": callout,
	}
	if next != _guide:
		_guide = next
		_last_scrolled_sig = ""
		_clear_active()


func _clear_active() -> void:
	var had := (_active_target != null)
	_active_target = null
	_active_callout = ""
	_active_id = ""
	_active_rect = Rect2()
	if _callout_panel != null:
		_callout_panel.visible = false
	if had:
		queue_redraw()


func tick(delta: float) -> void:
	if _guide.is_empty():
		_clear_active()
		return
	var win_id := str(_guide.get("window", ""))
	var root_v: Variant = _window_roots.get(win_id, null)
	if not (root_v is Control):
		_clear_active()
		return
	var root_ctrl := root_v as Control
	if not is_instance_valid(root_ctrl) or not root_ctrl.is_visible_in_tree():
		_clear_active()
		return

	var tab_id := str(_guide.get("tab", ""))
	var ctrl_id := str(_guide.get("control", ""))
	var callout := str(_guide.get("callout", ""))
	var resolved := _resolve_target(root_ctrl, win_id, tab_id, ctrl_id, callout)
	var tgt_v: Variant = resolved.get("node", null)
	if not (tgt_v is Control) or not is_instance_valid(tgt_v):
		_clear_active()
		return

	var target := tgt_v as Control
	_active_target = target
	_active_callout = str(resolved.get("callout", ""))
	_active_id = str(target.get_meta("tut_id", ""))
	_ensure_visible_in_scroll(target, "%s|%s|%s" % [win_id, tab_id, _active_id])

	var g_rect := target.get_global_rect().grow(3.0)
	var clip_rect := _ancestor_scroll_clip(target)
	if clip_rect.size.x > 0.0 and clip_rect.size.y > 0.0:
		g_rect = g_rect.intersection(clip_rect.grow(2.0))
	if g_rect.size.x < 4.0 or g_rect.size.y < 4.0:
		_clear_active()
		return

	_active_rect = g_rect
	_pulse_t += delta
	_position_callout(g_rect)
	queue_redraw()


func _resolve_target(
	root_ctrl: Control,
	win_id: String,
	tab_id: String,
	control_id: String,
	callout: String,
) -> Dictionary:
	# 1. Expanded follow-up: if player already expanded the target item or recipe, spotlight Use/Equip or Craft!
	if win_id == "inventory" and control_id.begins_with("item:"):
		var wanted_defs := PackedStringArray()
		for tok in control_id.split("|"):
			if tok.begins_with("item:"):
				wanted_defs.append(tok.substr(5))
		var act_btn := _find_inventory_action_btn(root_ctrl, wanted_defs)
		if act_btn != null:
			return {"node": act_btn, "callout": "▸ Click %s!" % act_btn.text}

	if win_id == "crafting" and control_id.begins_with("recipe:"):
		var wanted_rid := control_id.split("|")[0].substr(7)
		var cur_sel := str(root_ctrl.get("selected_id")) if root_ctrl.get("selected_id") != null else ""
		if cur_sel == wanted_rid:
			var craft_btn := _find_by_tut_id(root_ctrl, "btn:craft_1")
			if craft_btn != null:
				return {"node": craft_btn, "callout": "▸ Click Craft ×1!"}

	# 2. Direct control tag match (supports pipe-separated fallback IDs).
	var cur_tab_v: Variant = root_ctrl.get("active_tab")
	var cur_tab := str(cur_tab_v) if cur_tab_v != null else ""
	for cand in control_id.split("|"):
		var trimmed := cand.strip_edges()
		if trimmed == "":
			continue
		if cur_tab != "" and trimmed == "tab:" + cur_tab:
			continue
		var hit := _find_by_tut_id(root_ctrl, trimmed)
		if hit != null:
			return {"node": hit, "callout": "▸ " + callout}

	# 3. Tab fallback when user is currently on another tab inside that studio.
	if tab_id != "" and tab_id != cur_tab:
		var tab_hit := _find_by_tut_id(root_ctrl, "tab:" + tab_id)
		if tab_hit != null:
			var tlbl: String = (tab_hit as Button).text if tab_hit is Button else tab_id.capitalize()
			return {"node": tab_hit, "callout": "▸ Open '%s' tab" % tlbl}

	return {}


func _find_by_tut_id(node: Node, wanted_id: String) -> Control:
	if node is Control:
		var ctrl := node as Control
		if not ctrl.is_visible_in_tree():
			return null
		if ctrl.has_meta("tut_id") and str(ctrl.get_meta("tut_id")) == wanted_id:
			return ctrl
	for ch in node.get_children():
		var found := _find_by_tut_id(ch, wanted_id)
		if found != null:
			return found
	return null


func _find_inventory_action_btn(node: Node, wanted_defs: PackedStringArray) -> Button:
	if node is Control and not (node as Control).is_visible_in_tree():
		return null
	if node is Button and node.has_meta("tut_id") and node.has_meta("tut_item_def"):
		var tid := str(node.get_meta("tut_id"))
		var def_s := str(node.get_meta("tut_item_def"))
		if (tid == "act:use_or_equip" or tid == "act:equip") and wanted_defs.has(def_s):
			return node as Button
	for ch in node.get_children():
		var found := _find_inventory_action_btn(ch, wanted_defs)
		if found != null:
			return found
	return null


func _ancestor_scroll_clip(ctrl: Control) -> Rect2:
	var p := ctrl.get_parent()
	while p != null:
		if p is ScrollContainer:
			return (p as ScrollContainer).get_global_rect()
		p = p.get_parent()
	return Rect2()


func _ensure_visible_in_scroll(ctrl: Control, sig: String) -> void:
	if sig == _last_scrolled_sig:
		return
	var p := ctrl.get_parent()
	while p != null:
		if p is ScrollContainer:
			var sc := p as ScrollContainer
			var sc_rect := sc.get_global_rect()
			var c_rect := ctrl.get_global_rect()
			if c_rect.position.y < sc_rect.position.y + 4.0 or c_rect.end.y > sc_rect.end.y - 4.0:
				var rel_y := (c_rect.position.y - sc_rect.position.y) + float(sc.scroll_vertical)
				var target_v := int(maxf(0.0, rel_y - sc_rect.size.y * 0.35))
				sc.scroll_vertical = target_v
			_last_scrolled_sig = sig
			return
		p = p.get_parent()
	_last_scrolled_sig = sig


func _position_callout(rect: Rect2) -> void:
	if _callout_panel == null or _callout_lbl == null:
		return
	_callout_lbl.text = _active_callout
	_callout_panel.visible = true
	var vp := get_viewport_rect().size
	var min_sz := _callout_panel.get_combined_minimum_size()
	var pw := maxf(min_sz.x, 84.0)
	var ph := maxf(min_sz.y, 22.0)
	var px := clampf(rect.position.x, 6.0, maxf(6.0, vp.x - pw - 6.0))
	var py := rect.position.y - ph - 6.0
	if py < 6.0:
		py = rect.end.y + 6.0
	if py + ph > vp.y - 6.0:
		py = maxf(6.0, vp.y - ph - 6.0)
	_callout_panel.position = Vector2(px, py)
	_callout_panel.size = Vector2(pw, ph)


func _draw() -> void:
	if _active_target == null or not is_instance_valid(_active_target):
		return
	if _active_rect.size.x < 4.0 or _active_rect.size.y < 4.0:
		return
	var w := 0.5 + 0.5 * sin(_pulse_t * 6.0)
	var glow_a := lerpf(0.16, 0.40, w)
	var border_col := Color(1.0, 0.84, 0.30).lerp(Color(1.0, 0.98, 0.78), w)
	draw_rect(_active_rect.grow(3.0), Color(1.0, 0.82, 0.25, glow_a), false, 3.0)
	draw_rect(_active_rect, border_col, false, 2.5)
	# Crisp corner accents
	var r := _active_rect
	var c_len := minf(10.0, minf(r.size.x, r.size.y) * 0.35)
	for corner in [
		[Vector2(r.position.x, r.position.y), Vector2(1, 1)],
		[Vector2(r.end.x, r.position.y), Vector2(-1, 1)],
		[Vector2(r.position.x, r.end.y), Vector2(1, -1)],
		[Vector2(r.end.x, r.end.y), Vector2(-1, -1)],
	]:
		var pt: Vector2 = corner[0]
		var d: Vector2 = corner[1]
		draw_line(pt, pt + Vector2(d.x * c_len, 0.0), Color(1.0, 0.98, 0.82), 3.0)
		draw_line(pt, pt + Vector2(0.0, d.y * c_len), Color(1.0, 0.98, 0.82), 3.0)


func get_debug_state() -> Dictionary:
	return {
		"visible": _active_target != null and is_instance_valid(_active_target),
		"target_id": _active_id,
		"callout": _active_callout,
		"rect_pos": _active_rect.position,
		"rect_size": _active_rect.size,
	}
