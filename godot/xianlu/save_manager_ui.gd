extends RefCounted
## Draggable Cross-Version Save Manager modal (Load, Quicksave, Protected [LOCKED] Copies, JSON import/export).

var _host
var panel: PanelContainer
var title_lbl: Label
var close_btn: Button
var dir_lbl: Label
var status_lbl: Label
var label_row: HBoxContainer
var label_edit: LineEdit
var quicksave_btn: Button
var new_locked_btn: Button
var new_slot_btn: Button
var import_btn: Button
var retire_btn: Button
var list_scroll: ScrollContainer
var list_vbox: VBoxContainer
var mods_dir := ""
var is_playing := false


func build(host, theme) -> PanelContainer:
	_host = host
	panel = theme.make_panel(14, true)
	panel.visible = false
	panel.anchor_left = 0.11
	panel.anchor_right = 0.89
	panel.anchor_top = 0.07
	panel.anchor_bottom = 0.92
	host.add_child(panel)

	var vbox := VBoxContainer.new()
	vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	vbox.size_flags_vertical = Control.SIZE_EXPAND_FILL
	vbox.add_theme_constant_override("separation", 8)
	panel.add_child(vbox)

	var hdr := HBoxContainer.new()
	hdr.add_theme_constant_override("separation", 8)
	host._bind_panel_drag(hdr, panel, "save_mgr")
	vbox.add_child(hdr)
	title_lbl = theme.make_label(20)
	title_lbl.text = theme.with_drag_grip("Save Manager, Cross-Version Saves & Protected Copies")
	title_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hdr.add_child(title_lbl)

	close_btn = theme.make_button("Close (Esc)", 13, false, "lacquer")
	close_btn.focus_mode = Control.FOCUS_NONE
	close_btn.pressed.connect(close_modal)
	hdr.add_child(close_btn)

	label_row = HBoxContainer.new()
	label_row.add_theme_constant_override("separation", 6)
	vbox.add_child(label_row)
	label_edit = LineEdit.new()
	theme.style_input(label_edit, "lacquer")
	label_edit.placeholder_text = "Optional slot label (e.g. Before Foundation Tribulation)"
	label_edit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	label_edit.gui_input.connect(func(ev: InputEvent) -> void:
		if ev is InputEventKey and ev.pressed and not ev.echo and ev.keycode == KEY_ESCAPE:
			close_modal()
			label_edit.accept_event()
	)
	label_row.add_child(label_edit)

	var actions_flow := HFlowContainer.new()
	actions_flow.add_theme_constant_override("h_separation", 8)
	actions_flow.add_theme_constant_override("v_separation", 6)
	vbox.add_child(actions_flow)

	quicksave_btn = theme.make_button("Quicksave (F2)", 13, false, "lacquer")
	quicksave_btn.focus_mode = Control.FOCUS_NONE
	quicksave_btn.pressed.connect(func() -> void:
		if _host.sim == null:
			return
		var res: Dictionary = _host.sim.save_to_slot(mods_dir, "quicksave", "Quicksave", false, true)
		status_lbl.text = str(res.get("message", "Quicksave complete."))
		refresh()
	)
	actions_flow.add_child(quicksave_btn)

	new_locked_btn = theme.make_button("+ Save Protected Copy [LOCKED]", 13, true, "lacquer")
	new_locked_btn.focus_mode = Control.FOCUS_NONE
	new_locked_btn.pressed.connect(func() -> void:
		if _host.sim == null:
			return
		var lbl := label_edit.text.strip_edges() if label_edit != null else ""
		var res: Dictionary = _host.sim.save_to_slot(mods_dir, "new_copy", lbl, true, false)
		status_lbl.text = str(res.get("message", "Protected copy saved."))
		if bool(res.get("ok", false)) and label_edit != null:
			label_edit.text = ""
		refresh()
	)
	actions_flow.add_child(new_locked_btn)

	new_slot_btn = theme.make_button("+ Save Unlocked Slot", 13, false, "lacquer")
	new_slot_btn.focus_mode = Control.FOCUS_NONE
	new_slot_btn.pressed.connect(func() -> void:
		if _host.sim == null:
			return
		var lbl := label_edit.text.strip_edges() if label_edit != null else ""
		var res: Dictionary = _host.sim.save_to_slot(mods_dir, "new_copy", lbl, false, false)
		status_lbl.text = str(res.get("message", "Save slot written."))
		if bool(res.get("ok", false)) and label_edit != null:
			label_edit.text = ""
		refresh()
	)
	actions_flow.add_child(new_slot_btn)

	import_btn = theme.make_button("Import Save from Clipboard", 13, false, "lacquer")
	import_btn.focus_mode = Control.FOCUS_NONE
	import_btn.pressed.connect(func() -> void:
		if _host._callbacks.has("import_save_clip"):
			status_lbl.text = str(_host._callbacks.import_save_clip.call())
		refresh()
	)
	actions_flow.add_child(import_btn)

	retire_btn = theme.make_button("Retire Cultivator (New Char)", 13, false, "lacquer")
	retire_btn.focus_mode = Control.FOCUS_NONE
	retire_btn.pressed.connect(func() -> void:
		if not is_playing:
			return
		close_modal()
		if _host._callbacks.has("open_retire_wizard"):
			_host._callbacks.open_retire_wizard.call()
	)
	actions_flow.add_child(retire_btn)

	status_lbl = theme.make_label(12)
	status_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	status_lbl.text = "Protected [LOCKED] copies are never overwritten by Quicksave (F2) or Region-Travel Autosave."
	vbox.add_child(status_lbl)

	var scroll := ScrollContainer.new()
	list_scroll = scroll
	scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	vbox.add_child(scroll)

	list_vbox = VBoxContainer.new()
	list_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	list_vbox.add_theme_constant_override("separation", 8)
	scroll.add_child(list_vbox)
	theme.configure_touch_scroll(scroll)

	dir_lbl = theme.make_label(11)
	dir_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	vbox.add_child(dir_lbl)
	return panel


func open_modal(p_mods_dir: String, p_is_playing: bool) -> void:
	if panel == null:
		return
	mods_dir = p_mods_dir
	is_playing = p_is_playing
	if status_lbl != null:
		status_lbl.text = "Protected [LOCKED] copies are never overwritten by Quicksave (F2) or Region-Travel Autosave."
	var vp: Vector2 = _host.get_viewport_rect().size
	var is_cmp := vp.x < 900.0 or vp.y < 500.0
	panel.anchor_left = 0.03 if is_cmp else 0.11
	panel.anchor_right = 0.97 if is_cmp else 0.89
	panel.anchor_top = 0.02 if is_cmp else 0.07
	panel.anchor_bottom = 0.98 if is_cmp else 0.92
	title_lbl.add_theme_font_size_override("font_size", 14 if is_cmp else 20)
	panel.visible = true
	panel.move_to_front()
	_host.apply_layout(_host.get_viewport_rect().size)
	refresh()


func close_modal() -> void:
	if label_edit != null:
		label_edit.release_focus()
	if panel != null:
		panel.visible = false
	if _host._callbacks.has("refresh_title_if_idle"):
		_host._callbacks.refresh_title_if_idle.call()


func refresh() -> void:
	if _host.sim == null or panel == null:
		return
	var sim = _host.sim
	var theme = _host._theme
	var hi_col: Color = theme.role("ui_highlight")
	var text_col: Color = theme.role("ui_text")
	var dim_col: Color = theme.role("ui_text_dim")
	var danger_col: Color = theme.role("ui_danger")
	var bg_col: Color = theme.role("ui_background")
	bg_col.a = 0.97
	var panel_col: Color = theme.role("ui_panel")
	theme.set_panel_bg(panel, bg_col, hi_col)
	title_lbl.add_theme_color_override("font_color", hi_col)
	status_lbl.add_theme_color_override("font_color", hi_col)
	dir_lbl.add_theme_color_override("font_color", dim_col)
	close_btn.text = theme.strip_keybind("Close (Esc)")
	theme.restyle_button(close_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 13)

	var can_save_live := is_playing
	label_row.visible = can_save_live
	quicksave_btn.visible = can_save_live
	new_locked_btn.visible = can_save_live
	new_slot_btn.visible = can_save_live
	if retire_btn != null:
		retire_btn.visible = can_save_live
		theme.restyle_button(retire_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 13)
	theme.restyle_button(quicksave_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 13)
	theme.restyle_button(new_locked_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 13)
	theme.restyle_button(new_slot_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 13)
	theme.restyle_button(import_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 13)

	var sdir: String = sim.saves_directory_path(mods_dir) if sim.has_method("saves_directory_path") else "user://saves"
	dir_lbl.text = "Cross-Version Save Folder: %s  (older saves auto-migrate across updates; Android APKs upgrade in-place)" % sdir

	for ch in list_vbox.get_children():
		list_vbox.remove_child(ch)
		ch.queue_free()

	var slots: Array = sim.list_saves(mods_dir) if sim.has_method("list_saves") else []
	if slots.is_empty():
		var empty_lbl: Label = theme.make_label(14)
		empty_lbl.text = "No saves found yet. Start a New Journey or click 'Import Save from Clipboard'."
		empty_lbl.add_theme_color_override("font_color", dim_col)
		empty_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		list_vbox.add_child(empty_lbl)
		return

	for sdict in slots:
		var slot_id := str(sdict.get("slot_id", ""))
		var kind := str(sdict.get("kind", "copy"))
		var is_locked := bool(sdict.get("locked", false))
		var is_legacy := bool(sdict.get("is_legacy", false))
		var ver_str := str(sdict.get("game_version", "v0.5.12"))
		var kind_badge := "[QUICKSAVE]" if kind == "quicksave" else ("[AUTOSAVE · TRAVEL]" if kind == "autosave" else ("[LOCKED COPY]" if is_locked else "[SAVED SLOT]"))
		var ver_badge := "[%s · Legacy Migrated]" % ver_str if is_legacy else "[%s]" % ver_str

		var card: PanelContainer = theme.make_card("lacquer", 10, 8)
		card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		theme.set_panel_bg(card, panel_col, hi_col if is_locked else dim_col)
		list_vbox.add_child(card)

		var cv := VBoxContainer.new()
		cv.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		cv.add_theme_constant_override("separation", 4)
		card.add_child(cv)

		var top_line := HBoxContainer.new()
		top_line.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		top_line.add_theme_constant_override("separation", 8)
		cv.add_child(top_line)
		var name_lbl: Label = theme.make_label(15)
		name_lbl.text = str(sdict.get("label", slot_id))
		name_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
		name_lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		name_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		name_lbl.add_theme_color_override("font_color", hi_col if is_locked else text_col)
		top_line.add_child(name_lbl)

		var badges_lbl: Label = theme.make_label(12)
		badges_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
		badges_lbl.text = "%s  %s" % [kind_badge, ver_badge]
		badges_lbl.add_theme_color_override("font_color", hi_col if (is_locked or is_legacy) else dim_col)
		top_line.add_child(badges_lbl)

		var detail_lbl: Label = theme.make_label(13)
		detail_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		detail_lbl.text = "%s   |   Seed %s   |   %s" % [
			str(sdict.get("summary_line", "")),
			str(sdict.get("seed", 1)),
			str(sdict.get("formatted_time", "")),
		]
		detail_lbl.add_theme_color_override("font_color", dim_col)
		cv.add_child(detail_lbl)

		var brow := HFlowContainer.new()
		brow.add_theme_constant_override("h_separation", 6)
		brow.add_theme_constant_override("v_separation", 4)
		cv.add_child(brow)

		var sid := slot_id
		var load_btn: Button = theme.make_button("Load Save", 12, true, "lacquer")
		load_btn.focus_mode = Control.FOCUS_NONE
		load_btn.pressed.connect(func() -> void:
			if _host._callbacks.has("load_save_slot"):
				var lres: Dictionary = _host._callbacks.load_save_slot.call(sid)
				if not bool(lres.get("ok", false)):
					status_lbl.text = str(lres.get("message", "Load failed."))
		)
		theme.restyle_button(load_btn, bg_col, panel_col, hi_col, text_col, dim_col, true, 12)
		brow.add_child(load_btn)

		if not is_playing:
			var ret_slot_btn: Button = theme.make_button("Retire Into World", 12, false, "lacquer")
			ret_slot_btn.focus_mode = Control.FOCUS_NONE
			ret_slot_btn.tooltip_text = "Load this save and retire its protagonist into the living world to start a new character."
			ret_slot_btn.pressed.connect(func() -> void:
				if _host._callbacks.has("load_save_slot"):
					var lres: Dictionary = _host._callbacks.load_save_slot.call(sid)
					if bool(lres.get("ok", false)):
						close_modal()
						if _host._callbacks.has("open_retire_wizard"):
							_host._callbacks.open_retire_wizard.call()
					else:
						status_lbl.text = str(lres.get("message", "Load failed."))
			)
			theme.restyle_button(ret_slot_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
			brow.add_child(ret_slot_btn)

		if is_playing and kind != "autosave" and not is_locked:
			var cur_lbl := str(sdict.get("label", sid))
			var ov_btn: Button = theme.make_button("Overwrite Here", 12, false, "lacquer")
			ov_btn.focus_mode = Control.FOCUS_NONE
			ov_btn.pressed.connect(func() -> void:
				var res: Dictionary = sim.save_to_slot(mods_dir, sid, cur_lbl, false, false)
				status_lbl.text = str(res.get("message", "Saved."))
				refresh()
			)
			theme.restyle_button(ov_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
			brow.add_child(ov_btn)

		var cp_btn: Button = theme.make_button("Copy & Lock", 12, false, "lacquer")
		cp_btn.focus_mode = Control.FOCUS_NONE
		cp_btn.pressed.connect(func() -> void:
			var note := label_edit.text.strip_edges() if (label_edit != null and is_playing) else ""
			var res: Dictionary = sim.duplicate_save_slot(mods_dir, sid, note, true)
			status_lbl.text = str(res.get("message", "Protected copy created."))
			refresh()
		)
		theme.restyle_button(cp_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
		brow.add_child(cp_btn)

		if kind == "copy":
			var lock_btn: Button = theme.make_button("Unlock" if is_locked else "Lock Copy", 12, false, "lacquer")
			lock_btn.focus_mode = Control.FOCUS_NONE
			lock_btn.pressed.connect(func() -> void:
				var res: Dictionary = sim.set_save_slot_locked(mods_dir, sid, not is_locked)
				status_lbl.text = str(res.get("message", "Updated lock."))
				refresh()
			)
			theme.restyle_button(lock_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
			brow.add_child(lock_btn)

		var exp_btn: Button = theme.make_button("Copy JSON", 12, false, "lacquer")
		exp_btn.focus_mode = Control.FOCUS_NONE
		exp_btn.pressed.connect(func() -> void:
			var js: String = sim.export_save_slot_json(mods_dir, sid)
			if js != "":
				DisplayServer.clipboard_set(js)
				status_lbl.text = "Copied JSON for '%s' to clipboard." % sid
			else:
				status_lbl.text = "Could not export save JSON."
		)
		theme.restyle_button(exp_btn, bg_col, panel_col, hi_col, text_col, dim_col, false, 12)
		brow.add_child(exp_btn)

		var del_btn: Button = theme.make_button("Locked (Safe)" if is_locked else "Delete", 12, false, "lacquer")
		del_btn.focus_mode = Control.FOCUS_NONE
		del_btn.disabled = is_locked
		if is_locked:
			del_btn.tooltip_text = "Unlock this protected copy first to allow deleting."
		del_btn.pressed.connect(func() -> void:
			var res: Dictionary = sim.delete_save_slot(mods_dir, sid)
			status_lbl.text = str(res.get("message", "Deleted."))
			refresh()
		)
		theme.restyle_button(del_btn, bg_col, panel_col, hi_col, text_col if not is_locked else danger_col, dim_col, false, 12)
		brow.add_child(del_btn)
	theme.configure_touch_scroll(list_scroll)
