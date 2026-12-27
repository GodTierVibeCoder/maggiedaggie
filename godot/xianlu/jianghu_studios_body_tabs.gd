extends RefCounted
## Extracted Fabao/Cauldron (natal) and Physician/Dianxue (physician) tabs for JianghuStudiosUI.

const WorldDepthCardsScript = preload("res://world_depth_cards.gd")
const DianxueBodyChartScript = preload("res://dianxue_body_chart.gd")


static func render_natal(host, d: Dictionary) -> void:
	var fb: Dictionary = d.get("fabao", {})
	var cd: Dictionary = d.get("cauldron", {})

	# Left: Benming Fabao Pedestal
	var fcard: VBoxContainer = host._section(host.left_vbox, "Benming Fabao Pedestal (Lower Dantian)")
	var tier := int(fb.get("tier", 0))
	var stars := ""
	for i in 9:
		stars += "★" if i < tier else "☆"
	fcard.add_child(host._lbl(str(fb.get("name", "Unforged Embryo")), 15, Color.html("#f2d891"), false))
	fcard.add_child(host._lbl("Evolution: %s  (%d/9)" % [stars, tier], 13, Color.html("#f2c86b"), false))
	var nour := int(fb.get("nourishment", 0))
	var nbar: ProgressBar = host._bar(Color.html("#52c9b2"), 14)
	nbar.max_value = maxf(100.0, float(nour))
	nbar.value = float(nour)
	fcard.add_child(nbar)
	fcard.add_child(host._lbl("Dantian Nourishment: %d · Spirit: %s (Loyalty %d%%)" % [
		nour, str(fb.get("spirit_name", "")), int(fb.get("spirit_loyalty", 0))
	], 11, Color.html("#b7cbd6"), true))
	var flags_row := HFlowContainer.new()
	flags_row.add_theme_constant_override("h_separation", 6)
	fcard.add_child(flags_row)
	if bool(fb.get("avatar_active", false)):
		flags_row.add_child(host._pill("✦ Spirit Avatar Manifested", Color.html("#52c9b2")))
	if bool(fb.get("shattered", false)):
		flags_row.add_child(host._pill("⚠ SHATTERED", Color.html("#e06c6c")))
	if bool(fb.get("rogue", false)):
		flags_row.add_child(host._pill("⚠ ROGUE SPIRIT", Color.html("#e08850")))

	var fbtns := HFlowContainer.new()
	fbtns.add_theme_constant_override("h_separation", 6)
	fbtns.add_theme_constant_override("v_separation", 4)
	fcard.add_child(fbtns)
	var nurture_mats: Array = d.get("nurture_mats", [])
	if not nurture_mats.is_empty():
		var mat_found := false
		for nm_entry in nurture_mats:
			if int(nm_entry.get("sid", 0)) == host._selected_nurture_mat_sid:
				mat_found = true
				break
		if not mat_found:
			host._selected_nurture_mat_sid = int(nurture_mats[0].get("sid", 0))
		for nm_entry in nurture_mats:
			var msid := int(nm_entry.get("sid", 0))
			var mb: Button = host._btn("Mat: %s" % str(nm_entry.get("name", "")), 9, msid == host._selected_nurture_mat_sid)
			mb.pressed.connect(func() -> void:
				host._selected_nurture_mat_sid = msid
				host.refresh()
			)
			fbtns.add_child(mb)
	var nb: Button = host._btn("Nurture w/ Material", 11, true)
	nb.disabled = nurture_mats.is_empty()
	nb.pressed.connect(func() -> void: host._do_action("nurture_fabao", host._selected_nurture_mat_sid, ""))
	fbtns.add_child(nb)
	var avb: Button = host._btn("Recall Spirit Avatar" if bool(fb.get("avatar_active", false)) else "Manifest Spirit Avatar", 11, bool(fb.get("avatar_active", false)))
	avb.pressed.connect(func() -> void: host._do_action("toggle_avatar", 0, ""))
	fbtns.add_child(avb)

	# Bind / Quench Carried Gear
	var bindable: Array = fb.get("bindable_items", [])
	var bcard: VBoxContainer = host._section(host.left_vbox, "Bind, Quench & Repair Relics")
	if bindable.is_empty():
		bcard.add_child(host._lbl("Carry or equip a weapon/relic to bind or quench.", 11, Color.html("#8da0ad"), true))
	else:
		var sel_cracked := false
		var bind_found := false
		for g in bindable:
			if int(g.get("sid", 0)) == host._selected_bind_sid:
				bind_found = true
				sel_cracked = bool(g.get("cracked", false))
				break
		if not bind_found:
			host._selected_bind_sid = int(bindable[0].get("sid", 0))
			sel_cracked = bool(bindable[0].get("cracked", false))
		var gflow := HFlowContainer.new()
		gflow.add_theme_constant_override("h_separation", 5)
		gflow.add_theme_constant_override("v_separation", 4)
		bcard.add_child(gflow)
		for g in bindable:
			var gsid := int(g.get("sid", 0))
			var gb: Button = host._btn(str(g.get("name", "")), 10, gsid == host._selected_bind_sid)
			gb.pressed.connect(func() -> void:
				host._selected_bind_sid = gsid
				host.refresh()
			)
			gflow.add_child(gb)
		var qrow := HFlowContainer.new()
		qrow.add_theme_constant_override("h_separation", 5)
		qrow.add_theme_constant_override("v_separation", 4)
		bcard.add_child(qrow)
		var bnd: Button = host._btn("Bind as Natal Fabao", 10, true)
		bnd.pressed.connect(func() -> void: host._do_action("bind_item", host._selected_bind_sid, ""))
		qrow.add_child(bnd)
		for qm in [["spring", "Quench: Spring"], ["blood", "Quench: Yao Blood"], ["lightning", "Quench: Lightning"]]:
			var qcode: String = qm[0]
			var qb: Button = host._btn(qm[1], 10, false)
			qb.pressed.connect(func() -> void: host._do_action("quench_item", host._selected_bind_sid, qcode))
			qrow.add_child(qb)
		if sel_cracked:
			var rep_b: Button = host._btn("Repair Cracked Relic (Ore)", 10, true)
			rep_b.pressed.connect(func() -> void: host._do_action("repair_relic", host._selected_bind_sid, ""))
			qrow.add_child(rep_b)
		var ss: Dictionary = d.get("sword_spirit", {})
		var ss_bound := str(ss.get("bound_name", ""))
		var ss_j := int(ss.get("jealousy", 0))
		var ss_h := int(ss.get("harmony_turns", 0))
		var ss_reb := bool(ss.get("rebellious", false))
		var ss_rods := int(ss.get("planted_rods", 0))
		var ss_status := "Sword Spirit: Unbound | Rods planted: %d" % ss_rods if ss_bound == "" else "Sword Spirit: %s | Jealousy %d/100%s | Harmony %dt | Rods: %d" % [ss_bound, ss_j, " [REBELLIOUS]" if ss_reb else "", ss_h, ss_rods]
		var ss_col := Color.html("#e06c6c") if ss_reb else (Color.html("#6cd4b8") if ss_h > 0 else Color.html("#c4d2dc"))
		var bnd_ss: Button = host._btn("Bind Sword Spirit", 10, false)
		bnd_ss.pressed.connect(func() -> void: host._do_action("bind_sword_spirit", host._selected_bind_sid, ""))
		qrow.add_child(bnd_ss)
		var app_ss: Button = host._btn("Appease Spirit (2 Stones)", 10, ss_reb)
		app_ss.pressed.connect(func() -> void: host._do_action("appease_sword_spirit", 0, ""))
		qrow.add_child(app_ss)
		var rod_b: Button = host._btn("Plant Lightning Rod", 10, bool(ss.get("has_rod_flag", false)))
		rod_b.pressed.connect(func() -> void: host._do_action("plant_rod", 0, ""))
		qrow.add_child(rod_b)
		bcard.add_child(host._lbl(ss_status, 10, ss_col, true))
		bcard.add_child(host._lbl("High-tier quench failures (+4 to +9) crack and drop +1 instead of deleting the relic. Repair with ore.", 10, Color.html("#98b0be"), true))

	# Runaway Pill Chaos Chain (Overhaul #7)
	var rp: Dictionary = d.get("runaway_pills", {})
	if not rp.is_empty():
		var rp_card: VBoxContainer = host._section(host.left_vbox, "Runaway Pill Chaos Chain")
		var rp_pills := HFlowContainer.new()
		rp_pills.add_theme_constant_override("h_separation", 5)
		rp_pills.add_theme_constant_override("v_separation", 4)
		rp_card.add_child(rp_pills)
		rp_pills.add_child(host._pill("Caught: %d" % int(rp.get("pills_caught", 0)), Color.html("#52c9b2")))
		rp_pills.add_child(host._pill("Escaped: %d" % int(rp.get("pills_escaped", 0)), Color.html("#e0a870")))
		rp_pills.add_child(host._pill("Chaos: %s" % str(rp.get("chaos_label", "Calm")), Color.html("#d45b78") if int(rp.get("chaos_stage", 0)) >= 2 else Color.html("#f2d891")))
		var rumor := str(rp.get("chaos_rumor", ""))
		if rumor != "":
			rp_card.add_child(host._lbl("\"%s\"" % rumor, 10, Color.html("#e6d5aa"), true))
		var apills: Array = rp.get("active_pills", [])
		if apills.is_empty():
			rp_card.add_child(host._lbl("No fleeing elixirs nearby. Brew high-grade alchemy outside a Sealing Array to witness one bolt!", 10, Color.html("#8da0ad"), true))
		else:
			for pill in apills:
				var psid := int(pill.get("sid", 0))
				var pdist := int(pill.get("dist", 0))
				var adj := bool(pill.get("adjacent", false))
				var can_lure := bool(pill.get("can_lure", false))
				var p_card: PanelContainer = host._card(Color(0.08, 0.095, 0.075, 1.0), Color.html("#f2d891"), 5, 6)
				rp_card.add_child(p_card)
				var pv := VBoxContainer.new()
				pv.add_theme_constant_override("separation", 4)
				p_card.add_child(pv)
				pv.add_child(host._lbl("%s (%dt away · %d turns left)" % [
					str(pill.get("name", "awakened heaven elixir")),
					pdist,
					int(pill.get("turns_left", 0)),
				], 11, Color.html("#f2e4b0"), true))
				var pflow := HFlowContainer.new()
				pflow.add_theme_constant_override("h_separation", 5)
				pflow.add_theme_constant_override("v_separation", 4)
				pv.add_child(pflow)
				var lb: Button = host._btn("Spirit-Scent Lure (15 Qi)", 10, can_lure)
				lb.set_meta("tut_id", "btn:lure_pill")
				lb.disabled = not can_lure
				if not can_lure:
					lb.tooltip_text = "Requires 15 Qi and distance <= 6 tiles."
				lb.pressed.connect(func() -> void: host._do_action("lure_pill", psid, ""))
				pflow.add_child(lb)
				var sb: Button = host._btn("Snatch Elixir", 10, adj)
				sb.set_meta("tut_id", "btn:snatch_pill")
				sb.disabled = not adj
				if not adj:
					sb.tooltip_text = "Stand adjacent (1 tile) or lure closer to snatch."
				sb.pressed.connect(func() -> void: host._do_action("snatch_pill", psid, ""))
				pflow.add_child(sb)

	# Gu Jar & Aperture Card (Reverend Insanity inspired)
	var has_gu_jar: bool = bool(d.get("has_gu_jar", false))
	var ap_used: int = int(d.get("aperture_used", 0))
	var ap_cap: int = int(d.get("aperture_cap", 2))
	var gu_card: VBoxContainer = host._section(host.left_vbox, "Gu Jar & Aperture (%d / %d Hosted)" % [ap_used, ap_cap])
	var gu_hdr := HFlowContainer.new()
	gu_hdr.add_theme_constant_override("h_separation", 6)
	gu_hdr.add_theme_constant_override("v_separation", 4)
	gu_card.add_child(gu_hdr)
	gu_hdr.add_child(host._pill("Gu Jar: %s" % ("Owned" if has_gu_jar else "Missing"), Color.html("#52c9b2") if has_gu_jar else Color.html("#e06c6c")))
	gu_hdr.add_child(host._pill("Gu King: Rank %d/5" % int(d.get("gu_rank", 0)), Color.html("#9c7de0")))
	if not has_gu_jar:
		gu_card.add_child(host._lbl("Craft or buy a Hundred Venom Gu Jar (Ghost Market at night or Crafting Studio) to refine new Gu.", 10, Color.html("#e0a090"), true))

	var ref_r1 = host._cauldron_slots[0]
	var ref_r2 = host._cauldron_slots[1]
	var refine_b: Button = host._btn("Refine Gu (Cauldron Slots 1+2)", 10, has_gu_jar)
	refine_b.disabled = not has_gu_jar or ref_r1 == 0 or ref_r2 == 0
	refine_b.pressed.connect(func() -> void: host._do_action("gu_refine", 0, "%d,%d" % [ref_r1, ref_r2]))
	gu_hdr.add_child(refine_b)

	var gu_roster: Array = d.get("gu_roster", [])
	if gu_roster.is_empty():
		gu_card.add_child(host._lbl("No Gu worms raised yet. Load 2 reagents in Slots 1 and 2 on the right and click Refine Gu.", 10, Color.html("#8da0ad"), true))
	else:
		var sel_gu: Dictionary = {}
		for gw in gu_roster:
			if int(gw.get("id", 0)) == host._selected_gu_id:
				sel_gu = gw
				break
		if sel_gu.is_empty():
			sel_gu = gu_roster[0]
			host._selected_gu_id = int(sel_gu.get("id", 0))
		for gw in gu_roster:
			var gid := int(gw.get("id", 0))
			var is_sel = (gid == host._selected_gu_id)
			var g_col := Color.html("#e06c6c") if bool(gw.get("dormant", false)) else (Color.html("#f2c86b") if bool(gw.get("is_vital", false)) else Color.html("#9c7de0"))
			var gbox: PanelContainer = host._card(Color(0.11, 0.14, 0.18, 1.0) if is_sel else Color(0.055, 0.08, 0.10, 1.0), Color.html("#fff0aa") if is_sel else g_col, 5, 5)
			gu_card.add_child(gbox)
			var gv := VBoxContainer.new()
			gv.add_theme_constant_override("separation", 3)
			gbox.add_child(gv)
			var flags: PackedStringArray = []
			if bool(gw.get("is_vital", false)):
				flags.append("★ Vital")
			if bool(gw.get("in_aperture", false)):
				flags.append("Hosted")
			else:
				flags.append("Stored")
			if bool(gw.get("dormant", false)):
				flags.append("Dormant")
			if bool(gw.get("injured", false)):
				flags.append("Injured")
			gv.add_child(host._lbl("Rank %d %s [%s]" % [int(gw.get("rank", 1)), str(gw.get("species", "")), " · ".join(flags)], 11, g_col.lightened(0.25), true))
			gv.add_child(host._lbl("Auto-Eats: %s · %dd left · %s" % [str(gw.get("diet", "")), int(gw.get("hunger_days", 0)), str(gw.get("role", ""))], 10, Color.html("#a4b8c4"), true))
			var gbtns := HFlowContainer.new()
			gbtns.add_theme_constant_override("h_separation", 4)
			gbtns.add_theme_constant_override("v_separation", 3)
			gv.add_child(gbtns)
			var sel_b: Button = host._btn("Select", 9, is_sel)
			sel_b.pressed.connect(func() -> void:
				host._selected_gu_id = gid
				host.refresh()
			)
			gbtns.add_child(sel_b)
			var feed_b: Button = host._btn("Feed", 9, false)
			feed_b.pressed.connect(func() -> void: host._do_action("feed_gu", gid, ""))
			gbtns.add_child(feed_b)
			var host_b: Button = host._btn("Store" if bool(gw.get("in_aperture", false)) else "Host", 9, false)
			host_b.pressed.connect(func() -> void: host._do_action("gu_host", gid, ""))
			gbtns.add_child(host_b)
			var vital_b: Button = host._btn("Bind Vital", 9, false)
			vital_b.disabled = bool(gw.get("is_vital", false))
			vital_b.pressed.connect(func() -> void: host._do_action("gu_vital", gid, ""))
			gbtns.add_child(vital_b)
			if bool(gw.get("is_active_moon", false)):
				var cast_b: Button = host._btn("Cast Moonlight Slash", 9, true)
				cast_b.pressed.connect(func() -> void: host._do_action("gu_cast", gid, ""))
				gbtns.add_child(cast_b)
			if not is_sel and int(sel_gu.get("rank", 0)) == int(gw.get("rank", -1)) and str(sel_gu.get("species", "")) == str(gw.get("species", "")):
				var sel_id_cap := int(sel_gu.get("id", 0))
				var fuse_b: Button = host._btn("Fuse w/ Selected", 9, true)
				fuse_b.pressed.connect(func() -> void: host._do_action("gu_fuse", host._selected_nurture_mat_sid, "%d,%d" % [sel_id_cap, gid]))
				gbtns.add_child(fuse_b)

	# Corpse Puppets & Banquets (Wine Cellar & Guqin Scores live in dedicated right-pane cards)
	var pcard: VBoxContainer = host._section(host.left_vbox, "Corpse Puppets & Banquets")
	var info_flow := HFlowContainer.new()
	info_flow.add_theme_constant_override("h_separation", 6)
	info_flow.add_theme_constant_override("v_separation", 4)
	pcard.add_child(info_flow)
	info_flow.add_child(host._pill("Wine: %d" % int(d.get("wine_count", 0)), Color.html("#d4af5c")))
	info_flow.add_child(host._pill("3-Corpse Pill: %d" % int(d.get("pill_3c_count", 0)), Color.html("#e06c6c")))
	info_flow.add_child(host._pill("Talisman: %d" % int(d.get("talisman_count", 0)), Color.html("#b7cbd6")))
	var abtns := HFlowContainer.new()
	abtns.add_theme_constant_override("h_separation", 5)
	abtns.add_theme_constant_override("v_separation", 4)
	pcard.add_child(abtns)
	for pair in [
		["banquet_ally", "Alliance Banquet"],
		["banquet_poison", "Poisoned Banquet"],
	]:
		var pa: String = pair[0]
		var ab: Button = host._btn(pair[1], 10, false)
		ab.pressed.connect(func() -> void: host._do_action(pa, 0, ""))
		abtns.add_child(ab)
	var corpses: Array = d.get("nearby_corpses", [])
	if corpses.is_empty():
		var np_b: Button = host._btn("Refine Puppet (Need Adjacent Corpse + Talisman)", 10, false)
		np_b.disabled = true
		abtns.add_child(np_b)
	else:
		for cp in corpses:
			var csid := int(cp.get("sid", 0))
			var cpb: Button = host._btn("Refine Corpse: %s" % str(cp.get("name", "Body")), 10, true)
			cpb.pressed.connect(func() -> void: host._do_action("refine_puppet", csid, ""))
			abtns.add_child(cpb)
	var cellar_jars: Array = d.get("cellar_jars", [])
	if not cellar_jars.is_empty():
		pcard.add_child(host._lbl("Buried Wine Cellar (%d jars):" % cellar_jars.size(), 10, Color.html("#d4af5c"), false))
		var cflow := HFlowContainer.new()
		cflow.add_theme_constant_override("h_separation", 5)
		cflow.add_theme_constant_override("v_separation", 4)
		pcard.add_child(cflow)
		for j in cellar_jars:
			var jidx := int(j.get("idx", 0))
			var jb: Button = host._btn("Unearth %s (%dd)" % [str(j.get("reagent", "Wine")), int(j.get("aged_days", 0))], 9, false)
			jb.pressed.connect(func() -> void: host._do_action("unearth_wine", jidx, ""))
			cflow.add_child(jb)
	for p in d.get("puppets", []):
		pcard.add_child(host._lbl("• Puppet [%s]: %s (%s)" % [str(p.get("name", "")), str(p.get("technique", "")), str(p.get("memory", ""))], 10, Color.html("#cfd9df"), true))

	# Right: 3-Slot Five-Element Cauldron Synthesis (E2)
	var near_cauldron: bool = bool(cd.get("near_cauldron", false))
	var ccard: VBoxContainer = host._section(host.right_vbox, "3-Slot Five-Element Cauldron (%s)" % ("Cauldron Nearby +8" if near_cauldron else "Field Brazier -10"))
	var reagents: Array = cd.get("reagents", [])
	var elems: Array = cd.get("harmony_elements", ["Empty", "Empty", "Empty"])
	var srow := HBoxContainer.new()
	srow.add_theme_constant_override("separation", 6)
	ccard.add_child(srow)
	for si in 3:
		var chosen_name := "(Empty Slot)"
		for r in reagents:
			if int(r.get("sid", 0)) == host._cauldron_slots[si]:
				chosen_name = str(r.get("name", ""))
		var scol: Color = host._elem_color(str(elems[si]))
		var slot_box: PanelContainer = host._card(Color(0.05, 0.07, 0.095, 1.0), scol, 6, 6)
		slot_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		srow.add_child(slot_box)
		var sv := VBoxContainer.new()
		slot_box.add_child(sv)
		sv.add_child(host._lbl("Slot %d · %s" % [si + 1, str(elems[si])], 10, scol.lightened(0.2), false))
		var slbl: Label = host._lbl(chosen_name, 11, Color.html("#f4eedf"), false)
		slbl.clip_text = true
		sv.add_child(slbl)
		var cap_si := si
		var clb: Button = host._btn("Clear", 9, false)
		clb.pressed.connect(func() -> void:
			host._cauldron_slots[cap_si] = 0
			host.refresh()
		)
		sv.add_child(clb)

	var hscore := int(cd.get("harmony_score", 0))
	var hcol := Color.html("#52c9b2") if hscore >= 75 else (Color.html("#d4af5c") if hscore >= 45 else Color.html("#e06060"))
	ccard.add_child(host._lbl("Harmony: %d · %s" % [hscore, str(cd.get("harmony_verdict", ""))], 11, hcol, true))
	var hbar: ProgressBar = host._bar(hcol, 12)
	hbar.max_value = 120.0
	hbar.value = clampf(float(hscore), 0.0, 120.0)
	ccard.add_child(hbar)

	var frow := HFlowContainer.new()
	frow.add_theme_constant_override("h_separation", 5)
	ccard.add_child(frow)
	for fr in [["gentle", "Gentle"], ["steady", "Steady"], ["fierce", "Fierce Yang"], ["overdrive", "Overdrive!"]]:
		var fk: String = fr[0]
		var fb_btn: Button = host._btn(fr[1], 10, host._cauldron_fire == fk)
		fb_btn.pressed.connect(func() -> void:
			host._cauldron_fire = fk
			host.refresh()
		)
		frow.add_child(fb_btn)

	var brew_btn: Button = host._btn("Ignite 3-Slot Cauldron Synthesis", 12, true)
	brew_btn.custom_minimum_size = Vector2(0, 32)
	brew_btn.pressed.connect(func() -> void:
		var arg = "%d,%d,%d|%s" % [host._cauldron_slots[0], host._cauldron_slots[1], host._cauldron_slots[2], host._cauldron_fire]
		host._do_action("brew_three_slot", 0, arg)
	)
	ccard.add_child(brew_btn)
	var lb := str(cd.get("last_brew", ""))
	if lb != "":
		ccard.add_child(host._lbl("Last Result: %s (Blasts: %d)" % [lb, int(cd.get("explosions", 0))], 10, Color.html("#b0c0ca"), true))

	ccard.add_child(host._lbl("Tap carried reagents to load into next free slot (real items consumed):", 10, Color.html("#96a8b5"), false))
	var rflow := HFlowContainer.new()
	rflow.add_theme_constant_override("h_separation", 5)
	rflow.add_theme_constant_override("v_separation", 4)
	ccard.add_child(rflow)
	var grouped_reagents: Dictionary = {}
	var group_order: Array[String] = []
	for r in reagents:
		var gkey := "%s|%s" % [str(r.get("kind", "")), str(r.get("name", ""))]
		if not grouped_reagents.has(gkey):
			grouped_reagents[gkey] = {
				"name": str(r.get("name", "")),
				"element": str(r.get("element", "Wood")),
				"sids": [],
			}
			group_order.append(gkey)
		(grouped_reagents[gkey]["sids"] as Array).append(int(r.get("sid", 0)))
	for gkey in group_order:
		var grp: Dictionary = grouped_reagents[gkey]
		var sids: Array = grp["sids"]
		var rel := str(grp["element"])
		var used_cnt := 0
		for sv_id in sids:
			if host._cauldron_slots.has(int(sv_id)):
				used_cnt += 1
		var lbl_txt := "[%s] %s" % [rel, str(grp["name"])]
		if sids.size() > 1:
			lbl_txt += " x%d" % sids.size()
		var rb: Button = host._btn(lbl_txt, 10, used_cnt > 0)
		rb.add_theme_color_override("font_color", host._elem_color(rel).lightened(0.25))
		rb.pressed.connect(func() -> void:
			var free_sid := 0
			for sv_id in sids:
				var sid_i := int(sv_id)
				if not host._cauldron_slots.has(sid_i):
					free_sid = sid_i
					break
			if free_sid == 0:
				return
			for j in 3:
				if host._cauldron_slots[j] == 0:
					host._cauldron_slots[j] = free_sid
					break
			host.refresh()
		)
		rflow.add_child(rb)

	# Alchemy Recipe Notebook
	var ncard: VBoxContainer = host._section(host.right_vbox, "Alchemy Recipe Notebook (1-Click Re-Brew)")
	var nb_list: Array = cd.get("notebook", [])
	if nb_list.is_empty():
		ncard.add_child(host._lbl("Synthesize harmonious formulas above to record them permanently.", 11, Color.html("#8da0ad"), true))
	else:
		for f in nb_list:
			var fidx := int(f.get("index", 0))
			var nrow := HBoxContainer.new()
			nrow.add_theme_constant_override("separation", 6)
			ncard.add_child(nrow)
			var info_l: Label = host._lbl("%s · %s (H%d ×%d)" % [
				str(f.get("result_name", "")), ", ".join(f.get("slots", [])), int(f.get("harmony", 0)), int(f.get("times_brewed", 1))
			], 10, Color.html("#e4decb"), true)
			info_l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			nrow.add_child(info_l)
			var reb: Button = host._btn("Re-Brew", 10, true)
			reb.pressed.connect(func() -> void: host._do_action("rebrew_notebook", fidx, ""))
			nrow.add_child(reb)

	if host.ui_theme != null:
		WorldDepthCardsScript.add_guqin_wine_cards(host.right_vbox, host.ui_theme, host.sim, host._on_world_depth_done)



static func render_physician(host, d: Dictionary) -> void:
	var crisis := str(d.get("crisis_wakeup_alert", ""))
	if crisis != "":
		host.top_alert_lbl.text = "⚠ %s" % crisis
		host.top_alert_panel.visible = true

	var ac_card: VBoxContainer = host._section(host.left_vbox, "Dianxue Acupoint Chart & Needles")
	var top_h := HBoxContainer.new()
	top_h.add_theme_constant_override("separation", 10)
	ac_card.add_child(top_h)

	var chart_col := VBoxContainer.new()
	chart_col.add_theme_constant_override("separation", 5)
	top_h.add_child(chart_col)

	var chart := DianxueBodyChartScript.new()
	var sealed_arr: Array[String] = []
	for s in d.get("sealed_acupoints", []):
		var low := str(s).to_lower()
		if low.contains("mute"): sealed_arr.append("mute")
		elif low.contains("root"): sealed_arr.append("root")
		elif low.contains("disarm"): sealed_arr.append("disarm")
		elif low.contains("rupture"): sealed_arr.append("rupture")
	chart.configure(host._selected_acupoint, sealed_arr, bool(d.get("delayed_pending", false)))
	chart.point_selected.connect(func(k: String) -> void:
		host._selected_acupoint = k
		host.refresh()
	)
	chart_col.add_child(chart)

	var caption_lbl: Label = host._lbl("", 10, Color.html("#f2d891"), true)
	caption_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	caption_lbl.custom_minimum_size = Vector2(216, 0)
	chart_col.add_child(caption_lbl)

	var update_caption := func(key_name: String) -> void:
		var use_k: String = key_name if key_name != "" else host._selected_acupoint
		for nd in host.ACUPOINT_NODES:
			if str(nd[0]) == use_k:
				var is_sealed_cap: bool = sealed_arr.has(use_k)
				var is_sel_cap: bool = (use_k == host._selected_acupoint)
				var sym: String = "✦" if is_sel_cap else ("✖" if is_sealed_cap else "●")
				caption_lbl.text = "%s %s · %s" % [sym, str(nd[1]), str(nd[3])]
				caption_lbl.add_theme_color_override("font_color", Color.html("#f2d891") if is_sel_cap else (Color.html("#f08080") if is_sealed_cap else Color.html("#7edfd4")))
				return
	update_caption.call("")
	chart.point_hovered.connect(func(hk: String) -> void:
		update_caption.call(hk)
	)

	var pt_grid := GridContainer.new()
	pt_grid.columns = 2
	pt_grid.add_theme_constant_override("h_separation", 4)
	pt_grid.add_theme_constant_override("v_separation", 4)
	chart_col.add_child(pt_grid)
	for nd in host.ACUPOINT_NODES:
		var pk: String = str(nd[0])
		var pname: String = str(nd[1])
		var is_sel_p: bool = (pk == host._selected_acupoint)
		var is_sealed_p: bool = sealed_arr.has(pk)
		var p_sym: String = "✦" if is_sel_p else ("✖" if is_sealed_p else "●")
		var pb: Button = host._btn("%s %s" % [p_sym, pname], 10, is_sel_p)
		pb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		pb.pressed.connect(func() -> void:
			host._selected_acupoint = pk
			host.refresh()
		)
		pt_grid.add_child(pb)

	var ctrl_v := VBoxContainer.new()
	ctrl_v.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	ctrl_v.add_theme_constant_override("separation", 5)
	top_h.add_child(ctrl_v)

	var ap_desc := ""
	for nd in host.ACUPOINT_NODES:
		if nd[0] == host._selected_acupoint:
			ap_desc = "%s, %s" % [nd[1], nd[3]]
	ctrl_v.add_child(host._lbl("Selected Point: %s" % ap_desc, 11, Color.html("#f2d891"), true))
	ctrl_v.add_child(host._lbl("Cures: %d · Flaws: %d · Detonations: %d" % [
		int(d.get("diagnoses_cured", 0)), int(d.get("flaws_planted", 0)), int(d.get("delayed_detonations", 0))
	], 10, Color.html("#98b0be"), true))

	var stock_row := HFlowContainer.new()
	stock_row.add_theme_constant_override("h_separation", 5)
	stock_row.add_theme_constant_override("v_separation", 3)
	ctrl_v.add_child(stock_row)
	stock_row.add_child(host._pill("Needle Rolls: %d" % int(d.get("needle_rolls", 0)), Color.html("#52c9b2")))
	stock_row.add_child(host._pill("Flying Needles: %d" % int(d.get("flying_needles", 0)), Color.html("#6cc7d9")))
	stock_row.add_child(host._pill("3-Corpse Pills: %d" % int(d.get("brain_pills", 0)), Color.html("#e06c6c")))
	stock_row.add_child(host._pill("Bloodline Essences: %d" % int(d.get("bloodline_essences", 0)), Color.html("#d45b78")))

	ctrl_v.add_child(host._lbl("Target (Self or nearby NPC):", 10, Color.html("#c8d0d6"), false))
	var tflow := HFlowContainer.new()
	tflow.add_theme_constant_override("h_separation", 4)
	tflow.add_theme_constant_override("v_separation", 4)
	ctrl_v.add_child(tflow)
	var self_b: Button = host._btn("Self / Nearest", 10, host._selected_med_target_sid == 0)
	self_b.pressed.connect(func() -> void:
		host._selected_med_target_sid = 0
		host.refresh()
	)
	tflow.add_child(self_b)
	var sel_target_info := ""
	for nt in d.get("nearby_targets", []):
		var nsid := int(nt.get("sid", 0))
		var nm := str(nt.get("name", ""))
		var hp_cur := int(nt.get("hp", 0))
		var hp_max := int(nt.get("max_hp", 0))
		var db_str := str(nt.get("debuff", ""))
		var btn_label := "%s (%dt %d/%d)" % [nm, int(nt.get("dist", 0)), hp_cur, hp_max]
		if db_str != "":
			btn_label += " [%s]" % db_str
		var tb: Button = host._btn(btn_label, 10, host._selected_med_target_sid == nsid)
		tb.tooltip_text = str(nt.get("title_tag", ""))
		tb.pressed.connect(func() -> void:
			host._selected_med_target_sid = nsid
			host.refresh()
		)
		tflow.add_child(tb)
		if host._selected_med_target_sid == nsid:
			sel_target_info = "Target: %s · HP %d/%d%s" % [nm, hp_cur, hp_max, (" · Status: " + db_str) if db_str != "" else ""]
	if sel_target_info != "":
		ctrl_v.add_child(host._lbl(sel_target_info, 10, Color.html("#7edfd4"), true))

	var strike_b: Button = host._btn("Strike Acupoint (%s)" % host._selected_acupoint.capitalize(), 11, true)
	strike_b.set_meta("tut_id", "btn:acupoint_strike")
	strike_b.pressed.connect(func() -> void: host._do_action("acupoint", host._selected_med_target_sid, host._selected_acupoint))
	ctrl_v.add_child(strike_b)
	var cure_b: Button = host._btn("Silver-Needle Cure / Extract Gu", 11, false)
	cure_b.pressed.connect(func() -> void: host._do_action("silver_needle", host._selected_med_target_sid, ""))
	ctrl_v.add_child(cure_b)
	var flaw_b: Button = host._btn("Gold-Needle Covert Meridian Flaw", 10, false)
	flaw_b.pressed.connect(func() -> void: host._do_action("gold_flaw", host._selected_med_target_sid, ""))
	ctrl_v.add_child(flaw_b)
	var leash_b: Button = host._btn("Implant 30-Day Three-Corpse Leash", 10, false)
	leash_b.pressed.connect(func() -> void: host._do_action("implant_leash", host._selected_med_target_sid, ""))
	ctrl_v.add_child(leash_b)

	# Active Three-Corpse Leashes
	var lcard: VBoxContainer = host._section(host.left_vbox, "Three-Corpse Brain Pill Leashes")
	var leashes: Array = d.get("leashes", [])
	if leashes.is_empty():
		lcard.add_child(host._lbl("No active 30-day antidote leashes.", 11, Color.html("#8da0ad"), false))
	else:
		for l in leashes:
			var lidx := int(l.get("index", 0))
			var lrow := HBoxContainer.new()
			lrow.add_theme_constant_override("separation", 6)
			lcard.add_child(lrow)
			var dl := int(l.get("days_remaining", 0))
			var ll: Label = host._lbl("%s, %d days remaining" % [str(l.get("name", "")), dl], 11, Color.html("#e0a870") if dl <= 7 else Color.html("#e4decb"), true)
			ll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			lrow.add_child(ll)
			var ren: Button = host._btn("Antidote +30d", 10, true)
			ren.pressed.connect(func() -> void: host._do_action("renew_leash", lidx, ""))
			lrow.add_child(ren)

	# Right: Organic Five-Phase Field Chemistry Reference, Bloodline & Spirit-Ice
	var fc: Dictionary = d.get("field_chemistry", {})
	var chem_card: VBoxContainer = host._section(host.right_vbox, "Five-Phase Field Chemistry (Organic Combat)")
	var fc_pills := HFlowContainer.new()
	fc_pills.add_theme_constant_override("h_separation", 5)
	fc_pills.add_theme_constant_override("v_separation", 4)
	chem_card.add_child(fc_pills)
	fc_pills.add_child(host._pill("Weather: %s" % str(fc.get("weather", "Clear Skies")), Color.html("#6cc7d9") if bool(fc.get("outdoor", true)) else Color.html("#8da0ad")))
	fc_pills.add_child(host._pill("Underfoot: %s" % str(fc.get("standing_surface", "Dry Ground")), Color.html("#f2d891")))
	if bool(fc.get("surface_alchemist", false)):
		fc_pills.add_child(host._pill("Surface Alchemist +35%", Color.html("#52c9b2")))
	chem_card.add_child(host._lbl(str(fc.get("weather_note", "Cast elemental arts, smash wine jars, or fight in storms to react tiles naturally.")), 10, Color.html("#b4c8d4"), true))
	var ssum := str(fc.get("surface_summary", ""))
	if ssum != "":
		chem_card.add_child(host._lbl("Active Floor Surfaces: %s" % ssum, 10, Color.html("#7edfd4"), true))
	for ch in fc.get("combos", []):
		chem_card.add_child(host._lbl("• %s: %s" % [str(ch.get("name", "")), str(ch.get("desc", ""))], 10, Color.html("#d4e0e6"), true))

	var bl_card: VBoxContainer = host._section(host.right_vbox, "Bloodline Purity & Atavism")
	var pur := int(d.get("bloodline_purity", 25))
	bl_card.add_child(host._lbl("Purity: %d%% %s %s" % [
		pur,
		"· [Atavism Awakened]" if bool(d.get("atavism_awakened", false)) else "",
		"· [Dual-Physique]" if bool(d.get("dual_physique", false)) else "",
	], 11, Color.html("#f2c86b"), false))
	var bbar: ProgressBar = host._bar(Color.html("#d45b78"), 14)
	bbar.max_value = 100.0
	bbar.value = float(pur)
	bl_card.add_child(bbar)
	var bbtns := HFlowContainer.new()
	bbtns.add_theme_constant_override("h_separation", 6)
	bl_card.add_child(bbtns)
	var bt: Button = host._btn("Temper Bloodline (+25%)", 10, false)
	bt.pressed.connect(func() -> void: host._do_action("bloodline_temper", 0, ""))
	bbtns.add_child(bt)
	var ba: Button = host._btn("Cast Ancestral Secret Art", 10, true)
	ba.pressed.connect(func() -> void: host._do_action("bloodline_art", 0, ""))
	bbtns.add_child(ba)

	var ice_card: VBoxContainer = host._section(host.right_vbox, "Spirit-Ice Self-Entombment (E6 Crisis Wakeup)")
	ice_card.add_child(host._lbl("Total Years Frozen: %d yr (halts Five Decays)" % int(d.get("entombed_years_total", 0)), 11, Color.html("#8cdaf0"), false))
	var rep := str(d.get("last_hibernation_report", ""))
	if rep != "":
		ice_card.add_child(host._lbl(rep, 10, Color.html("#cfd9df"), true))
	var iflow := HFlowContainer.new()
	iflow.add_theme_constant_override("h_separation", 6)
	ice_card.add_child(iflow)
	for yrs in [10, 30, 60]:
		var yv: int = yrs
		var ib: Button = host._btn("Hibernate %d yr" % yv, 10, false)
		ib.pressed.connect(func() -> void: host._do_action("spirit_ice", yv, ""))
		iflow.add_child(ib)

	# Forbidden Organ Alchemy, Chimera Roots & Corpse Thralls (Overhaul #4)
	var fo: Dictionary = d.get("forbidden_organs", {})
	var fo_card: VBoxContainer = host._section(host.left_vbox, "Forbidden Organ Alchemy & Chimera Vessel")
	var fo_pills := HFlowContainer.new()
	fo_pills.add_theme_constant_override("h_separation", 5)
	fo_pills.add_theme_constant_override("v_separation", 4)
	fo_card.add_child(fo_pills)
	fo_pills.add_child(host._pill("Organ Butchery Lv %d" % int(fo.get("organ_butchery_lv", 0)), Color.html("#d45b78")))
	fo_pills.add_child(host._pill("Breath Stealth Lv %d" % int(fo.get("breath_stealth_lv", 0)), Color.html("#6cc7d9")))
	fo_pills.add_child(host._pill("Meridian Risk %d%%" % int(fo.get("meridian_risk_pct", 55)), Color.html("#e0a870")))
	fo_pills.add_child(host._pill("Corpse Talismans: %d" % int(fo.get("talismans", 0)), Color.html("#b888e0")))

	var prim_name := str(fo.get("primary_root_name", "No Spirit Root"))
	var chim_name := str(fo.get("chimera_root_name", ""))
	var root_col := Color.html("#f2d891") if chim_name != "" else Color.html("#b8c8d4")
	fo_card.add_child(host._lbl("Primary Root: %s · Chimera Root: %s" % [
		prim_name,
		chim_name if chim_name != "" else "None",
	], 11, root_col, true))

	if bool(fo.get("unbound_hybrid_warning", false)):
		var warn_p: PanelContainer = host._card(Color(0.24, 0.06, 0.06, 1.0), Color.html("#e06c6c"), 5, 6)
		fo_card.add_child(warn_p)
		warn_p.add_child(host._lbl("WARNING: Unbound Flesh active. Grafting a Spirit Root triggers Hybrid Backlash (marrow scar, -40% HP, 3 torn meridians, +45 Heart Demon).", 10, Color.html("#ffaaaa"), true))

	fo_card.add_child(host._lbl("Carried Organ Specimens", 11, Color.html("#e8c882"), false))
	var carried: Array = fo.get("carried_organs", [])
	if carried.is_empty():
		fo_card.add_child(host._lbl("Harvest Spirit Roots, Bloodlines, Golden Cores, or Nascent Souls from corpses or captives.", 10, Color.html("#8da0ad"), true))
	else:
		for sp in carried:
			var isid := int(sp.get("sid", 0))
			var locked := bool(sp.get("locked", false))
			var sp_card: PanelContainer = host._card(Color(0.06, 0.085, 0.11, 1.0), Color.html("#6e5a44") if locked else Color.html("#b86b7a"), 5, 6)
			fo_card.add_child(sp_card)
			var sr := HBoxContainer.new()
			sr.add_theme_constant_override("separation", 6)
			sp_card.add_child(sr)
			var sv := VBoxContainer.new()
			sv.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			sv.add_theme_constant_override("separation", 2)
			sr.add_child(sv)
			sv.add_child(host._lbl("%s (G%d · %s)" % [
				str(sp.get("payload_name", sp.get("item_name", "Organ"))),
				int(sp.get("grade", 1)),
				str(sp.get("kind_label", "")),
			], 11, Color.html("#f4eedf"), true))
			var dfac := str(sp.get("donor_faction", ""))
			var prov := "Donor: %s%s" % [str(sp.get("donor_name", "Unknown")), (" (" + dfac + ")") if dfac != "" else ""]
			sv.add_child(host._lbl(prov, 10, Color.html("#98b0be"), true))
			var gb: Button = host._btn("Locked" if locked else "Graft Organ", 10, not locked)
			gb.set_meta("tut_id", "btn:graft_organ")
			gb.disabled = locked
			if locked:
				gb.tooltip_text = "Unlock this organ specimen in inventory before grafting."
			gb.pressed.connect(func() -> void: host._do_action("graft_organ", isid, ""))
			sr.add_child(gb)

	fo_card.add_child(host._lbl("Grafted Provenance & Stolen-Qi Veil", 11, Color.html("#e8c882"), false))
	fo_card.add_child(host._lbl("Aura Conceal: %d (Sense %d + 3xStealth)" % [
		int(fo.get("conceal_threshold", 0)),
		int(fo.get("bearer_sense", 0)),
	], 10, Color.html("#8cdaf0"), true))
	var grecs: Array = fo.get("grafted_records", [])
	if grecs.is_empty():
		fo_card.add_child(host._lbl("No stolen organs grafted yet. Your aura is unstained.", 10, Color.html("#8da0ad"), true))
	else:
		for gr in grecs:
			var gfac := str(gr.get("donor_faction", ""))
			fo_card.add_child(host._lbl("· %s (G%d %s) from %s%s" % [
				str(gr.get("payload_name", "")),
				int(gr.get("grade", 1)),
				str(gr.get("kind_label", "")),
				str(gr.get("donor_name", "Unknown")),
				(" [" + gfac + "]") if gfac != "" else "",
			], 10, Color.html("#d8cfd4"), true))

	fo_card.add_child(host._lbl("Nearby Veil Watchers", 11, Color.html("#f09090"), false))
	var watchers: Array = fo.get("watchers", [])
	if watchers.is_empty():
		fo_card.add_child(host._lbl("No donor kin nearby watching your aura.", 10, Color.html("#8da0ad"), true))
	else:
		for w in watchers:
			var wr := HBoxContainer.new()
			wr.add_theme_constant_override("separation", 6)
			fo_card.add_child(wr)
			var winfo: Label = host._lbl("%s (%dt) · Kin of %s" % [
				str(w.get("name", "")),
				int(w.get("dist", 0)),
				str(w.get("donor_name", "")),
			], 10, Color.html("#e4decb"), true)
			winfo.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			wr.add_child(winfo)
			var status_txt := "Veil Held"
			var status_col := Color.html("#52c9b2")
			if bool(w.get("already_knows", false)):
				status_txt = "EXPOSED"
				status_col = Color.html("#e05c5c")
			elif bool(w.get("via_puppet", false)):
				status_txt = "THRALL SIGHTED"
				status_col = Color.html("#e05c5c")
			elif bool(w.get("pierces_veil", false)):
				status_txt = "PIERCES VEIL"
				status_col = Color.html("#e08050")
			wr.add_child(host._pill(status_txt, status_col))

	var ct_card: VBoxContainer = host._section(host.right_vbox, "Corpse Dissection & Corpse Thralls")
	ct_card.add_child(host._lbl("Nearby Corpses & Shackled Captives", 11, Color.html("#e8c882"), false))
	var bodies: Array = fo.get("nearby_bodies", [])
	if bodies.is_empty():
		ct_card.add_child(host._lbl("Slay named cultivators or beasts, or shackle captives, within 6 tiles to harvest organs or raise thralls.", 10, Color.html("#8da0ad"), true))
	else:
		for bd in bodies:
			var bsid := int(bd.get("sid", 0))
			var is_corpse := bool(bd.get("is_corpse", false))
			var adj := bool(bd.get("adjacent", false))
			var bdist := int(bd.get("dist", 0))
			var can_raise := bool(bd.get("can_raise_thrall", false))
			var b_card: PanelContainer = host._card(Color(0.06, 0.08, 0.105, 1.0), Color.html("#b86b7a") if is_corpse else Color.html("#d49b5c"), 5, 6)
			ct_card.add_child(b_card)
			var bv := VBoxContainer.new()
			bv.add_theme_constant_override("separation", 4)
			b_card.add_child(bv)
			var bh := HBoxContainer.new()
			bh.add_theme_constant_override("separation", 6)
			bv.add_child(bh)
			var bn: Label = host._lbl(str(bd.get("name", "Body")), 11, Color.html("#f4eedf"), true)
			bn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			bh.add_child(bn)
			if is_corpse:
				bh.add_child(host._pill("Corpse · %dd left" % int(bd.get("decay_days", 0)), Color.html("#988aa8")))
			else:
				bh.add_child(host._pill("Captive · LIVE", Color.html("#e0a870")))
			bh.add_child(host._pill("Adj" if adj else "%dt" % bdist, Color.html("#52c9b2") if adj else Color.html("#7c8f9e")))

			var bflow := HFlowContainer.new()
			bflow.add_theme_constant_override("h_separation", 4)
			bflow.add_theme_constant_override("v_separation", 4)
			bv.add_child(bflow)
			for ex in bd.get("extractable", []):
				var okey := str(ex.get("key", ""))
				var olabel := str(ex.get("label", okey))
				var fatal := bool(ex.get("fatal_live", false))
				var eb: Button = host._btn("Extract %s%s" % [olabel, " (FATAL)" if fatal else ""], 10, fatal)
				eb.set_meta("tut_id", "btn:harvest_organ")
				eb.disabled = not adj
				if not adj:
					eb.tooltip_text = "Stand beside body to harvest"
				eb.pressed.connect(func() -> void: host._do_action("harvest_organ", bsid, okey))
				bflow.add_child(eb)
			if is_corpse:
				var rb: Button = host._btn("Raise Thrall", 10, can_raise)
				rb.set_meta("tut_id", "btn:raise_thrall")
				rb.disabled = not can_raise
				if not adj:
					rb.tooltip_text = "Stand beside corpse"
				elif int(fo.get("talismans", 0)) <= 0:
					rb.tooltip_text = "Needs Corpse-Refining Talisman"
				rb.pressed.connect(func() -> void: host._do_action("raise_corpse_thrall", bsid, ""))
				bflow.add_child(rb)

	ct_card.add_child(host._lbl("Active Corpse Thralls", 11, Color.html("#e8c882"), false))
	var thralls: Array = fo.get("corpse_thralls", [])
	if thralls.is_empty():
		ct_card.add_child(host._lbl("No Corpse Thralls bound to your banner.", 10, Color.html("#8da0ad"), true))
	else:
		for tr in thralls:
			var t_card: PanelContainer = host._card(Color(0.065, 0.07, 0.10, 1.0), Color.html("#8a588c"), 5, 6)
			ct_card.add_child(t_card)
			var th := HBoxContainer.new()
			th.add_theme_constant_override("separation", 6)
			t_card.add_child(th)
			var tv := VBoxContainer.new()
			tv.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			tv.add_theme_constant_override("separation", 2)
			th.add_child(tv)
			tv.add_child(host._lbl("%s · %s · HP %d/%d (%dt)" % [
				str(tr.get("name", "Thrall")),
				str(tr.get("realm", "")),
				int(tr.get("hp", 0)),
				int(tr.get("max_hp", 0)),
				int(tr.get("dist", 0)),
			], 11, Color.html("#f4eedf"), true))
			var tfac := str(tr.get("donor_faction", ""))
			tv.add_child(host._lbl("Former: %s%s" % [
				str(tr.get("donor_name", "Unknown")),
				(" (" + tfac + ")") if tfac != "" else "",
			], 10, Color.html("#a8b4be"), true))
			th.add_child(host._pill("Kin Auto-Hostile", Color.html("#d45b78")))


