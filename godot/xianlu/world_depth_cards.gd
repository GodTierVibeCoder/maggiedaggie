extends RefCounted
## Phase 19 (v0.5.30): Modular Studio UI cards for Living Depth & World Cohesion:
## - Lucid Dream-Cultivation (Soul tab)
## - Playable Guqin Sonic Scores & Multi-Year Wine Cellar (Jianghu Natal tab)
## - Regional Weather / Seasons, Mount Stable & Active Fishing (Ecology tab)
## - Active Imperial Decrees, Dragon-Throne Hall, Biaoju Mercenaries & Checkpoints (Empire tab)

static func _fetch(sim: XianluSim) -> Dictionary:
	if sim == null:
		return {}
	var raw: String = sim.world_depth_json()
	var parsed: Variant = JSON.parse_string(raw)
	return parsed if parsed is Dictionary else {}


static func _call_act(sim: XianluSim, act: String, arg1: int, arg2: String, on_done: Callable) -> void:
	if sim == null:
		return
	var raw: String = sim.world_depth_action(act, arg1, arg2)
	var parsed: Variant = JSON.parse_string(raw)
	if on_done.is_valid():
		on_done.call(parsed if parsed is Dictionary else {"ok": false, "message": "Action failed."})


static func add_dream_card(parent: VBoxContainer, ui_theme, sim: XianluSim, on_done: Callable) -> void:
	var d := _fetch(sim)
	if d.is_empty():
		return
	var card: PanelContainer = ui_theme.make_card("jade", 8, 6)
	card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var vb := VBoxContainer.new()
	vb.add_theme_constant_override("separation", 4)
	card.add_child(vb)

	var hdr: Label = ui_theme.make_label(11)
	hdr.text = "Lucid Dream-Cultivation  (Dream Lv.%d  ·  %s)" % [
		int(d.get("dream_level", 0)),
		"Ready Today" if bool(d.get("can_dream_today", true)) else "Rested Today",
	]
	hdr.add_theme_color_override("font_color", Color.html("#a87bf5"))
	vb.add_child(hdr)

	var last_s := str(d.get("last_dream_summary", ""))
	if last_s != "":
		var sl: Label = ui_theme.make_label(10)
		sl.text = last_s
		sl.add_theme_color_override("font_color", Color.html("#a9c4d8"))
		vb.add_child(sl)

	var row := HFlowContainer.new()
	row.add_theme_constant_override("h_separation", 4)
	row.add_theme_constant_override("v_separation", 4)
	for spec in [
		["past_life_echo", "Past-Life Echo (+Dao)"],
		["heart_demon_purge", "Purge Heart Demon"],
		["prophetic_vision", "Prophetic Vision (Atlas Pin)"],
	]:
		var fid := str(spec[0])
		var b: Button = ui_theme.make_button(str(spec[1]), 10, fid == "past_life_echo", "jade")
		b.focus_mode = Control.FOCUS_NONE
		b.pressed.connect(func() -> void: _call_act(sim, "dream", 0, fid, on_done))
		row.add_child(b)
	vb.add_child(row)
	parent.add_child(card)


static func add_guqin_wine_cards(parent: VBoxContainer, ui_theme, sim: XianluSim, on_done: Callable) -> void:
	var d := _fetch(sim)
	if d.is_empty():
		return

	# Guqin Sonic Scores Card
	var gcard: PanelContainer = ui_theme.make_card("jade", 8, 6)
	gcard.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var gv := VBoxContainer.new()
	gv.add_theme_constant_override("separation", 4)
	gcard.add_child(gv)
	var gh: Label = ui_theme.make_label(11)
	gh.text = "Guqin Sonic Scores  (Music Lv.%d  ·  %s)" % [
		int(d.get("guqin_level", 0)),
		"Guqin Ready" if bool(d.get("has_guqin", false)) else "Whistle (60%)",
	]
	gh.add_theme_color_override("font_color", Color.html("#f2da8c"))
	gv.add_child(gh)
	var grow := HFlowContainer.new()
	grow.add_theme_constant_override("h_separation", 4)
	grow.add_theme_constant_override("v_separation", 4)
	for spec in [
		["ambush", "Ambush 10 Sides (8 Qi)"],
		["mountains", "Flowing Water (6 Qi)"],
		["lullaby", "Soul Lullaby (5 Qi)"],
	]:
		var sid := str(spec[0])
		var b: Button = ui_theme.make_button(str(spec[1]), 10, sid == "ambush", "jade")
		b.focus_mode = Control.FOCUS_NONE
		b.pressed.connect(func() -> void: _call_act(sim, "guqin", 0, sid, on_done))
		grow.add_child(b)
	gv.add_child(grow)
	parent.add_child(gcard)

	# Multi-Year Wine Cellar Card
	var wcard: PanelContainer = ui_theme.make_card("jade", 8, 6)
	wcard.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var wv := VBoxContainer.new()
	wv.add_theme_constant_override("separation", 4)
	wcard.add_child(wv)
	var wh: Label = ui_theme.make_label(11)
	wh.text = "Dongfu Wine Cellar  (Carried Wine: %d)" % int(d.get("carried_wine_count", 0))
	wh.add_theme_color_override("font_color", Color.html("#e6c36a"))
	wv.add_child(wh)
	var bury_b: Button = ui_theme.make_button("Bury Aged Spirit Wine (10d = 1 Cellar Yr)", 10, int(d.get("carried_wine_count", 0)) > 0, "jade")
	bury_b.focus_mode = Control.FOCUS_NONE
	bury_b.pressed.connect(func() -> void: _call_act(sim, "bury_wine", 0, "", on_done))
	wv.add_child(bury_b)
	var jars: Array = d.get("buried_wines", [])
	for jv in jars:
		if jv is Dictionary:
			var jid := int(jv.get("id", 0))
			var jrow := HBoxContainer.new()
			jrow.add_theme_constant_override("separation", 6)
			var jl: Label = ui_theme.make_label(10)
			jl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			jl.text = "%s · %d yrs (%s)" % [str(jv.get("label", "Jar")), int(jv.get("years_aged", 0)), str(jv.get("tier_label", "Young"))]
			jrow.add_child(jl)
			var ub: Button = ui_theme.make_button("Unearth", 10, int(jv.get("years_aged", 0)) >= 30, "jade")
			ub.focus_mode = Control.FOCUS_NONE
			ub.pressed.connect(func() -> void: _call_act(sim, "unearth_wine", jid, "", on_done))
			jrow.add_child(ub)
			wv.add_child(jrow)
	parent.add_child(wcard)


static func add_weather_mounts_cards(parent: VBoxContainer, ui_theme, sim: XianluSim, on_done: Callable) -> void:
	var d := _fetch(sim)
	if d.is_empty():
		return
	var wcard: PanelContainer = ui_theme.make_card("vermilion", 8, 6)
	wcard.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var wv := VBoxContainer.new()
	wv.add_theme_constant_override("separation", 3)
	wcard.add_child(wv)
	var wh: Label = ui_theme.make_label(12)
	wh.text = "%s · %s  (Fishing Lv.%d)" % [str(d.get("season", "Spring")), str(d.get("weather_label", "Clear")), int(d.get("fishing_level", 0))]
	wh.add_theme_color_override("font_color", Color.html("#7ae8ff"))
	wv.add_child(wh)
	var we: Label = ui_theme.make_label(10)
	we.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	we.text = "%s\n%s  |  Active SteamFog cells: %d" % [str(d.get("weather_effect", "")), str(d.get("monsoon_note", "")), int(d.get("steam_fog_cells", 0))]
	we.add_theme_color_override("font_color", Color.html("#c4dce6"))
	wv.add_child(we)
	var wc: Dictionary = d.get("weather_cartel", {})
	if not wc.is_empty():
		var winfo: Label = ui_theme.make_label(10)
		winfo.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		var bet_txt := ""
		var ab: Variant = wc.get("active_bet", null)
		if ab is Dictionary:
			bet_txt = " | Bet: %dc on %s (D%d)" % [int(ab.get("wager", 0)), str(ab.get("target", "")), int(ab.get("settle_day", 0))]
		winfo.text = "Almanac (Day %d): %s · W/L %d/%d · Storm Demand: %s%s" % [
			int(wc.get("forecast_day", 7)), str(wc.get("forecast_label", "Clear")),
			int(wc.get("bets_won", 0)), int(wc.get("bets_lost", 0)),
			"300% SURGE" if bool(wc.get("cartel_active", false)) else "Normal", bet_txt,
		]
		winfo.add_theme_color_override("font_color", Color.html("#f2d06b"))
		wv.add_child(winfo)
	parent.add_child(wcard)

	var mcard: PanelContainer = ui_theme.make_card("vermilion", 8, 6)
	mcard.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var mv := VBoxContainer.new()
	mv.add_theme_constant_override("separation", 4)
	mcard.add_child(mv)
	var mh: Label = ui_theme.make_label(12)
	var act_m := str(d.get("active_mount_label", ""))
	mh.text = "Rideable Mount Stable" + (("  [Riding: %s]" % act_m) if act_m != "" else "")
	mh.add_theme_color_override("font_color", Color.html("#e6c36a"))
	mv.add_child(mh)
	var mounts: Array = d.get("mounts", [])
	if mounts.is_empty():
		var el: Label = ui_theme.make_label(10)
		el.text = "(Tame a beast or evolve your familiar to unlock rideable mounts.)"
		el.add_theme_color_override("font_color", Color.html("#8da6ad"))
		mv.add_child(el)
	else:
		var mflow := HFlowContainer.new()
		mflow.add_theme_constant_override("h_separation", 4)
		mflow.add_theme_constant_override("v_separation", 4)
		for mval in mounts:
			if mval is Dictionary:
				var mid := str(mval.get("id", ""))
				var is_act := bool(mval.get("active", false))
				var fl := " [Fly]" if bool(mval.get("flying", false)) else ""
				var b: Button = ui_theme.make_button("%s%s (%d%%)%s" % [str(mval.get("name", mid)), fl, int(mval.get("speed_pct", 70)), " ON" if is_act else ""], 10, is_act, "vermilion")
				b.focus_mode = Control.FOCUS_NONE
				b.pressed.connect(func() -> void: _call_act(sim, "toggle_mount", 0, mid, on_done))
				mflow.add_child(b)
		mv.add_child(mflow)
	parent.add_child(mcard)


static func add_decree_merc_cards(parent: VBoxContainer, ui_theme, sim: XianluSim, on_done: Callable) -> void:
	var d := _fetch(sim)
	if d.is_empty():
		return
	var dec: Dictionary = d.get("active_decree", {})
	var dcard: PanelContainer = ui_theme.make_card("vermilion", 8, 6)
	dcard.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var dv := VBoxContainer.new()
	dv.add_theme_constant_override("separation", 4)
	dcard.add_child(dv)
	var dh: Label = ui_theme.make_label(12)
	dh.text = "Imperial Decree: %s" % str(dec.get("label", "Peaceful Edict"))
	dh.add_theme_color_override("font_color", Color.html("#e6c36a"))
	dv.add_child(dh)
	var ds: Label = ui_theme.make_label(10)
	ds.text = str(dec.get("summary", ""))
	dv.add_child(ds)
	var drow := HFlowContainer.new()
	drow.add_theme_constant_override("h_separation", 4)
	drow.add_theme_constant_override("v_separation", 4)
	var can_en := bool(dec.get("can_enact", false))
	for spec in [
		["imperial_amnesty", "Amnesty (-10%)"],
		["war_tax_hike", "War Tax (+18%)"],
		["demonic_purge", "Demonic Purge"],
		["sect_conscription", "Sect Levy (+10%)"],
	]:
		var did := str(spec[0])
		var b: Button = ui_theme.make_button(str(spec[1]), 10, str(dec.get("id", "")) == did, "vermilion")
		b.focus_mode = Control.FOCUS_NONE
		b.disabled = not can_en
		b.pressed.connect(func() -> void: _call_act(sim, "enact_decree", 0, did, on_done))
		drow.add_child(b)
	var in_th := bool(d.get("in_throne_hall", false))
	var thb: Button = ui_theme.make_button("Exit Jade Palace" if in_th else "Enter 3-Wing Jade Palace", 10, true, "vermilion")
	thb.focus_mode = Control.FOCUS_NONE
	thb.pressed.connect(func() -> void: _call_act(sim, "exit_throne_hall" if in_th else "enter_throne_hall", 0, "", on_done))
	drow.add_child(thb)
	dv.add_child(drow)
	parent.add_child(dcard)

	# Highway checkpoints are resolved in the physical world when encountered on the road.
	# Biaoju Mercenary Escorts + Nemesis Alerts
	var mcard: PanelContainer = ui_theme.make_card("vermilion", 8, 6)
	var mv := VBoxContainer.new()
	mv.add_theme_constant_override("separation", 4)
	mcard.add_child(mv)
	var mercs: Array = d.get("mercenaries", [])
	var mh: Label = ui_theme.make_label(11)
	mh.text = "Biaoju Mercenary Escorts (%d / 2, separate from sworn party)" % mercs.size()
	mh.add_theme_color_override("font_color", Color.html("#e6c36a"))
	mv.add_child(mh)
	var hrow := HFlowContainer.new()
	hrow.add_theme_constant_override("h_separation", 4)
	for hs in [[1, "Hire Iron (30c, 15/d)"], [2, "Hire Silver (70c, 35/d)"], [3, "Hire Captain (150c, 75/d)"]]:
		var tier_i := int(hs[0])
		var hb: Button = ui_theme.make_button(str(hs[1]), 10, false, "vermilion")
		hb.focus_mode = Control.FOCUS_NONE
		hb.disabled = mercs.size() >= 2
		hb.pressed.connect(func() -> void: _call_act(sim, "hire_merc", tier_i, "", on_done))
		hrow.add_child(hb)
	mv.add_child(hrow)
	for m in mercs:
		if m is Dictionary:
			var msid := int(m.get("sid", 0))
			var mr := HBoxContainer.new()
			var ml: Label = ui_theme.make_label(10)
			ml.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			ml.text = "%s (T%d · %dc/day)" % [str(m.get("name", "")), int(m.get("tier", 1)), int(m.get("daily_copper", 15))]
			mr.add_child(ml)
			var db: Button = ui_theme.make_button("Dismiss", 10, false, "vermilion")
			db.focus_mode = Control.FOCUS_NONE
			db.pressed.connect(func() -> void: _call_act(sim, "dismiss_merc", msid, "", on_done))
			mr.add_child(db)
			mv.add_child(mr)
	var alerts: Array = d.get("nemesis_alerts", [])
	for al in alerts:
		var al_l: Label = ui_theme.make_label(10)
		al_l.text = "⚠ " + str(al)
		al_l.add_theme_color_override("font_color", Color.html("#ff9e85"))
		mv.add_child(al_l)
	parent.add_child(mcard)
