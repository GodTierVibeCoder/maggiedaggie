extends RefCounted
## Extracted Nemeses, Tianji, Almanac, and Clan tabs for JianghuStudiosUI.


static func render_nemeses(host, d: Dictionary) -> void:
	var tiers: Array = d.get("tiers", [])
	var found_sel: Dictionary = {}
	var first_card: Dictionary = {}

	var pcard: VBoxContainer = host._section(host.left_vbox, "Jianghu Nemesis Hierarchy (Copper: %dc)" % int(d.get("player_copper", 0)))
	for t in tiers:
		var rk := int(t.get("rank", 0))
		var rlbl := str(t.get("label", ""))
		var cards: Array = t.get("cards", [])
		pcard.add_child(host._lbl("Tier %d, %s" % [rk + 1, rlbl], 11, Color.html("#f2d891"), false))
		var row := HFlowContainer.new()
		row.add_theme_constant_override("h_separation", 6)
		row.add_theme_constant_override("v_separation", 6)
		pcard.add_child(row)
		if cards.is_empty():
			row.add_child(host._lbl("(Vacant)", 10, Color.html("#697d8a"), false))
			continue
		for c in cards:
			if first_card.is_empty():
				first_card = c
			var cid := int(c.get("id", 0))
			if cid == host._selected_nemesis_id:
				found_sel = c
			var id_st := str(c.get("identity_state", "known"))
			var border := Color.html("#e06c6c") if id_st == "masked" else (Color.html("#6e8496") if id_st == "silhouette" else Color.html("#d4af5c"))
			var is_sel = (cid == host._selected_nemesis_id)
			var card_p: PanelContainer = host._card(Color(0.11, 0.14, 0.18, 1.0) if is_sel else Color(0.055, 0.08, 0.10, 1.0), border if not is_sel else Color.html("#fff0aa"), 6, 5)
			card_p.custom_minimum_size = Vector2(180, 0)
			row.add_child(card_p)
			var hb := HBoxContainer.new()
			hb.add_theme_constant_override("separation", 6)
			card_p.add_child(hb)
			var tex: PanelContainer = host._portrait_rect("nemesis", cid, Vector2(52, 52), border)
			hb.add_child(tex)
			var vb := VBoxContainer.new()
			vb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			hb.add_child(vb)
			var nm_l: Label = host._lbl(str(c.get("name", "???")), 11, Color.html("#f4eedf"), false)
			nm_l.clip_text = true
			vb.add_child(nm_l)
			var bb_id := int(c.get("blood_brother_id", 0))
			var sub_txt := "Grudge %d · Lv.%d%s" % [int(c.get("grudge", 0)), int(c.get("level", 1)), " · [Sworn]" if bb_id > 0 else ""]
			vb.add_child(host._lbl(sub_txt, 10, Color.html("#d98b6c") if int(c.get("grudge", 0)) >= 50 else Color.html("#98b0be"), false))
			var sel_b: Button = host._btn("Inspect", 9, is_sel)
			sel_b.pressed.connect(func() -> void:
				host._selected_nemesis_id = cid
				host.refresh()
			)
			vb.add_child(sel_b)

	# Overhaul #3: Captives & Stronghold Cells Dashboard
	var cp: Dictionary = d.get("captives_panel", {})
	var cap_list: Array = cp.get("captives", [])
	var shk_list: Array = cp.get("shackleable", [])
	var chains_n := int(cp.get("chains_carried", 0))
	var ccard: VBoxContainer = host._section(host.left_vbox, "Captives & Stronghold Cells")
	var cmeta := HBoxContainer.new()
	cmeta.add_theme_constant_override("separation", 6)
	ccard.add_child(cmeta)
	cmeta.add_child(host._pill("Chains: %d" % chains_n, Color.html("#d4af5c")))
	cmeta.add_child(host._pill("Captives: %d" % cap_list.size(), Color.html("#7edfd4")))
	if bool(cp.get("near_sealing_cage", false)):
		cmeta.add_child(host._pill("Sealing Cage", Color.html("#6ee7a8")))
	if bool(cp.get("near_guard_post", false)):
		cmeta.add_child(host._pill("Guard Post", Color.html("#6ee7a8")))

	if not shk_list.is_empty():
		ccard.add_child(host._lbl("Weakened Targets Ready to Shackle:", 10, Color.html("#f2a66b"), false))
		for raw_s in shk_list:
			var sk: Dictionary = raw_s
			var ssid := int(sk.get("sid", 0))
			var can_sk := bool(sk.get("can_shackle", false))
			var sbox: PanelContainer = host._card(Color(0.07, 0.06, 0.055, 1.0), Color.html("#f2a66b"), 6, 5)
			ccard.add_child(sbox)
			var shb := HBoxContainer.new()
			shb.add_theme_constant_override("separation", 6)
			sbox.add_child(shb)
			var slbl: Label = host._lbl("%s · %s · HP %d/%d" % [str(sk.get("name", "")), str(sk.get("realm", "")), int(sk.get("hp", 0)), int(sk.get("max_hp", 0))], 10, Color.html("#f4eedf"), true)
			slbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			shb.add_child(slbl)
			var skb: Button = host._btn("Shackle Captive", 10, can_sk)
			skb.set_meta("tut_id", "btn:shackle_captive")
			skb.disabled = not can_sk
			skb.pressed.connect(func() -> void: host._do_action("shackle_captive", ssid, ""))
			shb.add_child(skb)

	if cap_list.is_empty():
		ccard.add_child(host._lbl("No shackled captives on this floor. Weaken a foe below 25% HP and clamp meridian-sealing chains.", 10, Color.html("#8da0ad"), true))
	else:
		for raw_c in cap_list:
			var cap: Dictionary = raw_c
			var csid := int(cap.get("sid", 0))
			var c_adj := bool(cap.get("adjacent", false))
			var r_cop := int(cap.get("ransom_copper", 0))
			var i_pct := int(cap.get("indoctrinate_pct", 0))
			var cbox: PanelContainer = host._card(Color(0.055, 0.075, 0.10, 1.0), Color.html("#7edfd4") if c_adj else Color.html("#8a7e6e"), 6, 5)
			ccard.add_child(cbox)
			var cv := VBoxContainer.new()
			cv.add_theme_constant_override("separation", 4)
			cbox.add_child(cv)
			var ctop := HBoxContainer.new()
			ctop.add_theme_constant_override("separation", 6)
			cv.add_child(ctop)
			var cnm: Label = host._lbl("%s · %s (%s)" % [str(cap.get("name", "")), str(cap.get("realm", "")), str(cap.get("orig_faction", ""))], 11, Color.html("#f4eedf"), true)
			cnm.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			ctop.add_child(cnm)
			ctop.add_child(host._pill("Beside You" if c_adj else "Step Beside", Color.html("#6ee7a8") if c_adj else Color.html("#ff968a")))
			cv.add_child(host._lbl("HP %d/%d · Interrogations: %d" % [int(cap.get("hp", 0)), int(cap.get("max_hp", 0)), int(cap.get("interrogations", 0))], 10, Color.html("#a4b8c4"), false))
			var grid_c := GridContainer.new()
			grid_c.columns = 2
			grid_c.add_theme_constant_override("h_separation", 5)
			grid_c.add_theme_constant_override("v_separation", 4)
			cv.add_child(grid_c)
			var b_int: Button = host._btn("Interrogate", 10, c_adj)
			b_int.set_meta("tut_id", "btn:interrogate_captive")
			b_int.disabled = not c_adj
			b_int.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			b_int.pressed.connect(func() -> void: host._do_action("captive_interrogate", csid, ""))
			grid_c.add_child(b_int)
			var b_ran: Button = host._btn("Ransom (+%dc)" % r_cop, 10, c_adj)
			b_ran.disabled = not c_adj
			b_ran.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			b_ran.pressed.connect(func() -> void: host._do_action("captive_ransom", csid, ""))
			grid_c.add_child(b_ran)
			var b_ind: Button = host._btn("Indoctrinate (%d%%)" % i_pct, 10, c_adj)
			b_ind.disabled = not c_adj
			b_ind.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			b_ind.pressed.connect(func() -> void: host._do_action("captive_indoctrinate", csid, ""))
			grid_c.add_child(b_ind)
			var b_rel: Button = host._btn("Release (Mercy)", 10, false)
			b_rel.disabled = not c_adj
			b_rel.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			b_rel.pressed.connect(func() -> void: host._do_action("captive_release", csid, ""))
			grid_c.add_child(b_rel)

	if found_sel.is_empty():
		found_sel = first_card
		if not found_sel.is_empty():
			host._selected_nemesis_id = int(found_sel.get("id", 0))

	# Right: Rival Dossier
	var dcard: VBoxContainer = host._section(host.right_vbox, "Rival Dossier")
	if found_sel.is_empty():
		dcard.add_child(host._lbl("No rivals recorded on the Nemesis Board yet.", 11, Color.html("#8da0ad"), true))
		return
	var rid := int(found_sel.get("id", 0))
	var id_state := str(found_sel.get("identity_state", "known"))
	var bcol := Color.html("#e06c6c") if id_state == "masked" else (Color.html("#6e8496") if id_state == "silhouette" else Color.html("#d4af5c"))
	var top := HBoxContainer.new()
	top.add_theme_constant_override("separation", 10)
	dcard.add_child(top)
	top.add_child(host._portrait_rect("nemesis", rid, Vector2(116, 116), bcol))
	var info_v := VBoxContainer.new()
	info_v.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	info_v.add_theme_constant_override("separation", 4)
	top.add_child(info_v)
	info_v.add_child(host._lbl("%s" % str(found_sel.get("name", "???")), 16, Color.html("#f4eedf"), false))
	info_v.add_child(host._lbl("« %s » · %s (Lv.%d)" % [str(found_sel.get("epithet", "")), str(found_sel.get("rank_label", "")), int(found_sel.get("level", 1))], 11, Color.html("#f2c86b"), true))
	info_v.add_child(host._pill(id_state.capitalize() + " · " + str(found_sel.get("status", "")), bcol))
	info_v.add_child(host._lbl("Faction: %s · Wins: %d · Fled: %d" % [str(found_sel.get("faction", "")), int(found_sel.get("wins", 0)), int(found_sel.get("escapes", 0))], 10, Color.html("#9bb0bc"), true))
	var grudge := int(found_sel.get("grudge", 0))
	dcard.add_child(host._lbl("Grudge Meter: %d / 100" % grudge, 11, Color.html("#e08870"), false))
	var gbar: ProgressBar = host._bar(Color.html("#d95353"), 14)
	gbar.max_value = 100.0
	gbar.value = float(grudge)
	dcard.add_child(gbar)

	var bb_name := str(found_sel.get("blood_brother_name", ""))
	if bb_name != "":
		var bbid := int(found_sel.get("blood_brother_id", 0))
		var bbb: Button = host._btn("✦ Blood-Brother: %s (Jump)" % bb_name, 10, false)
		bbb.pressed.connect(func() -> void:
			host._selected_nemesis_id = bbid
			host.refresh()
		)
		dcard.add_child(bbb)
	var tr := str(found_sel.get("stolen_trophy", ""))
	if tr != "":
		dcard.add_child(host._lbl("Stolen Trophy: %s" % tr, 10, Color.html("#f2c86b"), true))
	for sc in found_sel.get("scars", []):
		dcard.add_child(host._lbl("Scar: %s" % str(sc), 10, Color.html("#e0a090"), true))
	var ad := str(found_sel.get("adapted_element", ""))
	if ad != "":
		dcard.add_child(host._lbl("Adapted Element: %s (-50%% dmg)" % ad, 10, Color.html("#7edfd4"), false))
	for tk in found_sel.get("traits_known", []):
		dcard.add_child(host._lbl("• %s" % str(tk), 10, Color.html("#d4e0e6"), true))
	var hid := int(found_sel.get("traits_hidden", 0))
	if hid > 0:
		dcard.add_child(host._lbl("(%d unprobed trait(s) hidden)" % hid, 10, Color.html("#7a8d9a"), false))

	var acts := HFlowContainer.new()
	acts.add_theme_constant_override("h_separation", 6)
	dcard.add_child(acts)
	var pin_b: Button = host._btn("Pin on World Atlas", 11, true)
	pin_b.pressed.connect(func() -> void: host._do_action("pin_atlas", rid, ""))
	acts.add_child(pin_b)
	var ctr_b: Button = host._btn("Shadow Contract (85c)", 11, false)
	ctr_b.tooltip_text = "Spends 85 copper to hire underworld assassins; leaves bounty trail if exposed."
	ctr_b.pressed.connect(func() -> void: host._do_action("shadow_contract", rid, ""))
	acts.add_child(ctr_b)

	var hcard: VBoxContainer = host._section(host.right_vbox, "Feud Chronicle")
	for hline in found_sel.get("history", []):
		hcard.add_child(host._lbl("• %s" % str(hline), 10, Color.html("#c4d0d8"), true))




static func render_tianji(host, d: Dictionary) -> void:
	# Left: 4 Roll Tabs + #1..#10 Portrait Cards
	var rflow := HBoxContainer.new()
	rflow.add_theme_constant_override("separation", 4)
	host.left_vbox.add_child(rflow)
	for br in [["heaven", "Heaven"], ["prodigy", "Prodigy"], ["bounty", "Scarlet Bounty"], ["relics", "Divine Relics"]]:
		var bk: String = br[0]
		var bb: Button = host._btn(br[1], 10, host._tianji_board == bk)
		bb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		bb.pressed.connect(func() -> void:
			host._tianji_board = bk
			host.refresh()
		)
		rflow.add_child(bb)

	var rcard: VBoxContainer = host._section(host.left_vbox, "%s (Hidden: %d)" % [str(d.get("board_label", "")), int(d.get("hidden_count", 0))])
	for e in d.get("entries", []):
		var rk := int(e.get("rank", 1))
		var gidx := int(e.get("global_idx", 0))
		var id_st := str(e.get("identity_state", "silhouette"))
		var bcol := Color.html("#d4af5c") if bool(e.get("is_player", false)) else (Color.html("#e06c6c") if id_st == "masked" else (Color.html("#6e8496") if id_st == "silhouette" else Color.html("#52c9b2")))
		var card_p: PanelContainer = host._card(Color(0.055, 0.08, 0.105, 1.0), bcol, 6, 6)
		rcard.add_child(card_p)
		var hb := HBoxContainer.new()
		hb.add_theme_constant_override("separation", 8)
		card_p.add_child(hb)
		if host._tianji_board != "relics":
			hb.add_child(host._portrait_rect("tianji_%s" % host._tianji_board, rk, Vector2(60, 60), bcol))
		else:
			var rbox: PanelContainer = host._card(Color(0.10, 0.16, 0.17, 1.0), Color.html("#52c9b2"), 4, 4)
			rbox.custom_minimum_size = Vector2(60, 60)
			var rl: Label = host._lbl("炎\n#%d" % rk, 14, Color.html("#f2c86b"), false)
			rl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
			rl.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
			rbox.add_child(rl)
			hb.add_child(rbox)
		var vb := VBoxContainer.new()
		vb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		hb.add_child(vb)
		vb.add_child(host._lbl("#%d  %s%s" % [rk, str(e.get("name", "???")), " [YOU]" if bool(e.get("is_player", false)) else (" [SLAIN]" if bool(e.get("eliminated", false)) else "")], 12, Color.html("#f4eedf"), false))
		vb.add_child(host._lbl("%s · %s · Score %d" % [str(e.get("epithet", "")), str(e.get("realm", "")), int(e.get("power", 0))], 10, Color.html("#b0c4d0"), true))
		if not bool(e.get("is_player", false)) and not bool(e.get("eliminated", false)):
			var ebtns := HFlowContainer.new()
			ebtns.add_theme_constant_override("h_separation", 4)
			vb.add_child(ebtns)
			if host._tianji_board == "prodigy":
				var chb: Button = host._btn("Challenge", 9, true)
				chb.pressed.connect(func() -> void: host._do_action("challenge", rk - 1, ""))
				ebtns.add_child(chb)
			var shb: Button = host._btn("Shadow Hit (35c)", 9, false)
			shb.pressed.connect(func() -> void: host._do_action("shadow_hit", gidx, ""))
			ebtns.add_child(shb)
			var rmb: Button = host._btn("False Rumor (20c)", 9, false)
			rmb.pressed.connect(func() -> void: host._do_action("plant_rumor", gidx, ""))
			ebtns.add_child(rmb)

	# Right: Dual-Identity Desk (True Face vs. Masked Alias)
	var di: Dictionary = d.get("dual_identity", {})
	var scard: VBoxContainer = host._section(host.right_vbox, "Jianghu Forgery & Impostor Desk")
	scard.add_child(host._lbl("Bribe scribes for #1 Prodigy discounts, or wear the Thousand-Faces Mask to skim stipends or spark Nemesis civil wars.", 10, Color.html("#a9c0c9"), true))
	var sflow := HFlowContainer.new()
	sflow.add_theme_constant_override("h_separation", 5)
	sflow.add_theme_constant_override("v_separation", 4)
	scard.add_child(sflow)
	var fgb: Button = host._btn("Forge #1 Prodigy (50c)", 10, true)
	fgb.pressed.connect(func() -> void: host._do_action("forge_rank", 0, ""))
	sflow.add_child(fgb)
	var ist: Button = host._btn("Skim Nemesis Stipend", 10, false)
	ist.pressed.connect(func() -> void: host._do_action("impersonate_stipend", 0, ""))
	sflow.add_child(ist)
	var icw: Button = host._btn("Spark Rival Civil War", 10, false)
	icw.pressed.connect(func() -> void: host._do_action("impersonate_war", 0, ""))
	sflow.add_child(icw)
	var dcard: VBoxContainer = host._section(host.right_vbox, "Dual-Identity Desk (True Face vs. Masked Alias)")
	var cols := HBoxContainer.new()
	cols.add_theme_constant_override("separation", 8)
	dcard.add_child(cols)

	var mask_on := bool(di.get("mask_active", false))
	var d_tier := str(di.get("disguise_tier", "none"))
	var d_label := str(di.get("disguise_label", "No Disguise Owned"))
	var mask_locked := (d_tier == "none" and not mask_on)
	# True Face card
	var tc: PanelContainer = host._card(Color(0.08, 0.115, 0.14, 1.0), Color.html("#d4af5c") if not mask_on else Color(0.32, 0.38, 0.44, 0.6), 6, 8)
	tc.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cols.add_child(tc)
	var tv := VBoxContainer.new()
	tc.add_child(tv)
	tv.add_child(host._lbl("TRUE FACE" + (" [ACTIVE]" if not mask_on else ""), 10, Color.html("#f2d891"), false))
	var tw := CenterContainer.new()
	tw.add_child(host._portrait_rect("player_true", 0, Vector2(96, 96), Color.html("#d4af5c")))
	tv.add_child(tw)
	tv.add_child(host._lbl(str(di.get("true_name", "")), 12, Color.html("#f4eedf"), false))
	tv.add_child(host._lbl("%s" % str(di.get("true_title", "")), 10, Color.html("#7edfd4"), true))
	tv.add_child(host._lbl("%s« %s »" % ["🔒 " if bool(di.get("true_sticky", false)) else "", str(di.get("true_epithet", ""))], 10, Color.html("#f2c86b"), true))
	tv.add_child(host._lbl("Bounty: %dc · Fame: %d" % [int(di.get("true_bounty", 0)), int(di.get("street_fame", 0))], 10, Color.html("#e0a090"), false))

	# Masked Alias card (locked when no disguise item is carried)
	var mc: PanelContainer = host._card(Color(0.08, 0.08, 0.095, 1.0) if mask_locked else Color(0.11, 0.08, 0.10, 1.0), Color(0.36, 0.40, 0.45, 0.7) if mask_locked else (Color.html("#e06c6c") if mask_on else Color(0.32, 0.38, 0.44, 0.6)), 6, 8)
	mc.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cols.add_child(mc)
	var mv := VBoxContainer.new()
	mc.add_child(mv)
	if mask_locked:
		mv.add_child(host._lbl("MASKED ALIAS [LOCKED]", 10, Color.html("#a0aab4"), false))
		var mw_lock := CenterContainer.new()
		mw_lock.add_child(host._portrait_rect("nemesis", 0, Vector2(96, 96), Color(0.36, 0.40, 0.45, 0.9)))
		mv.add_child(mw_lock)
		mv.add_child(host._lbl("No Disguise Owned", 12, Color.html("#cfd9df"), false))
		mv.add_child(host._lbl("Acquire a disguise first:\n• Tier 1: Silk Veil (Loom)\n• Tier 2: Porcelain Fox Mask (Ghost Market at night, cracks on 25% HP hit)\n• Tier 3: Thousand Faces Mask (Mirage Silk + Beast Core)", 10, Color.html("#98b0be"), true))
	else:
		mv.add_child(host._lbl("MASKED ALIAS" + (" [ACTIVE]" if mask_on else "") + " · " + d_label, 10, Color.html("#f09898"), false))
		var mw := CenterContainer.new()
		mw.add_child(host._portrait_rect("player_masked", 0, Vector2(96, 96), Color.html("#e06c6c")))
		mv.add_child(mw)
		mv.add_child(host._lbl(str(di.get("masked_alias", "")), 12, Color.html("#f4eedf"), false))
		mv.add_child(host._lbl("%s« %s »" % ["🔒 " if bool(di.get("masked_sticky", false)) else "", str(di.get("masked_epithet", ""))], 10, Color.html("#f0b090"), true))
		mv.add_child(host._lbl("Masked Bounty: %dc" % int(di.get("masked_bounty", 0)), 10, Color.html("#e07070"), false))

	var tacts := HFlowContainer.new()
	tacts.add_theme_constant_override("h_separation", 6)
	tacts.add_theme_constant_override("v_separation", 5)
	dcard.add_child(tacts)
	var mask_btn_lbl := "Remove Mask" if mask_on else ("Wear Mask (Locked)" if mask_locked else "Wear %s" % d_label)
	var mask_b: Button = host._btn(mask_btn_lbl, 11, mask_on)
	mask_b.disabled = mask_locked
	mask_b.pressed.connect(func() -> void: host._do_action("toggle_mask", 0, ""))
	tacts.add_child(mask_b)
	var erase_b: Button = host._btn("Erase Wanted Alias (60c/2S) [E4]", 10, false)
	erase_b.pressed.connect(func() -> void: host._do_action("erase_alias", 0, ""))
	tacts.add_child(erase_b)
	var bcnt := int(di.get("booklet_count", 0))
	var rd_b: Button = host._btn("Unroll Carried Booklet (%d) [E4]" % bcnt, 10, bcnt > 0)
	rd_b.pressed.connect(func() -> void: host._do_action("read_booklet", 0, ""))
	tacts.add_child(rd_b)
	var buy_b: Button = host._btn("Buy Tianji Booklet (12c)", 10, false)
	buy_b.pressed.connect(func() -> void: host._do_action("buy_booklet", 0, ""))
	tacts.add_child(buy_b)
	var ins_b: Button = host._btn("Inspect Bounty Board", 10, false)
	ins_b.pressed.connect(func() -> void: host._do_action("inspect_board", 0, ""))
	tacts.add_child(ins_b)
	var spin_b: Button = host._btn("Spin Legend (%dc)" % int(di.get("spin_cost", 25)), 10, false)
	spin_b.pressed.connect(func() -> void: host._do_action("spin_legend", 0, ""))
	tacts.add_child(spin_b)
	var cru_b: Button = host._btn("Righteous Crusade", 10, false)
	cru_b.pressed.connect(func() -> void: host._do_action("crusade", 0, ""))
	tacts.add_child(cru_b)
	var tour_b: Button = host._btn("Enter Grand Tournament", 10, true)
	tour_b.pressed.connect(func() -> void: host._do_action("tournament", 0, ""))
	tacts.add_child(tour_b)

	var champ := str(di.get("tournament_champion", ""))
	if champ != "":
		dcard.add_child(host._lbl("Current #1 Tianjiao Champion: %s" % champ, 11, Color.html("#f2c86b"), false))




static func render_almanac(host, d: Dictionary) -> void:
	# Top Desk (Overhaul #5): Honor Duels, Lei-Tai, Qi Mishaps, 3-Year Duel Pacts & Impostors
	var dd: Dictionary = d.get("duel_desk", {})
	if not dd.is_empty():
		var hcard: VBoxContainer = host._section(host.left_vbox, "Honor Duels, Lei-Tai & Qi Mishaps")
		var hpills := HFlowContainer.new()
		hpills.add_theme_constant_override("h_separation", 4)
		hpills.add_theme_constant_override("v_separation", 3)
		hcard.add_child(hpills)
		hpills.add_child(host._pill("%s (%s)" % [str(dd.get("site_name", "Wilderness")), str(dd.get("site_kind", "Wilds"))], Color.html("#6cc7d9")))
		hpills.add_child(host._pill("Gate Ladder %d/4" % int(dd.get("gate_rung_cleared", 0)), Color.html("#f2d891")))
		hpills.add_child(host._pill("Copper: %dc" % int(dd.get("player_copper", 0)), Color.html("#8ee8c8")))
		if str(dd.get("sore_loser_ambush_faction", "")) != "":
			hpills.add_child(host._pill("Ambush Armed", Color.html("#e06c6c")))
		if bool(dd.get("has_impostor_decoy", false)):
			hpills.add_child(host._pill("Decoy Ready", Color.html("#52c9b2")))

		var qm_d: Dictionary = dd.get("qi_mishap", {})
		var rev_t := int(qm_d.get("reversed_turns", 0))
		var leak_t := int(qm_d.get("leaky_sword_turns", 0))
		if rev_t > 0 or leak_t > 0:
			var qcard: PanelContainer = host._card(Color(0.20, 0.07, 0.12, 1.0), Color.html("#ff85c0"), 5, 6)
			hcard.add_child(qcard)
			var qv := VBoxContainer.new()
			qv.add_theme_constant_override("separation", 2)
			qcard.add_child(qv)
			var parts: Array[String] = []
			if rev_t > 0:
				parts.append("Reversed Meridians %dt (+35%% Art)" % rev_t)
			if leak_t > 0:
				parts.append("Leaky Sword-Qi %dt" % leak_t)
			qv.add_child(host._lbl("Active Qi Mishap: " + " · ".join(parts), 10, Color.html("#ffbad8"), true))
			qv.add_child(host._lbl("Purge in Profile [f] or Silver-Needle Cure in Physician [Shift+P].", 10, Color.html("#d4bfc8"), true))

		var ad_v: Variant = dd.get("active_duel", null)
		if ad_v is Dictionary:
			var foul := bool(ad_v.get("foul", false))
			var acard: PanelContainer = host._card(Color(0.18, 0.12, 0.05, 1.0), Color.html("#e06c6c") if foul else Color.html("#f2d891"), 5, 6)
			hcard.add_child(acard)
			var av := VBoxContainer.new()
			av.add_theme_constant_override("separation", 4)
			acard.add_child(av)
			av.add_child(host._lbl("⚔ %s · %s (HP %d/%d)%s" % [
				str(ad_v.get("label", "Honor Duel")),
				str(ad_v.get("opponent_name", "Rival")),
				int(ad_v.get("opponent_hp", 0)),
				int(ad_v.get("opponent_max_hp", 1)),
				" [FOUL COMMITTED]" if foul else "",
			], 11, Color.html("#f07f73") if foul else Color.html("#f2d891"), true))
			var at_v: Variant = dd.get("active_tournament", null)
			if at_v is Dictionary:
				var bnames: Array = at_v.get("bracket_names", [])
				if not bnames.is_empty():
					av.add_child(host._lbl("Tournament R%d/3: %s" % [int(at_v.get("round", 1)), ", ".join(bnames)], 10, Color.html("#e4decb"), true))
			var cb_duel: Button = host._btn("Concede Duel (Cup Fists)", 10, not foul)
			cb_duel.disabled = foul
			if foul:
				cb_duel.tooltip_text = "Honor was already broken in this fight."
			cb_duel.pressed.connect(func() -> void: host._do_action("concede_duel", 0, ""))
			av.add_child(cb_duel)

		var aflow := HFlowContainer.new()
		aflow.add_theme_constant_override("h_separation", 5)
		aflow.add_theme_constant_override("v_separation", 4)
		hcard.add_child(aflow)
		var can_gate := bool(dd.get("can_gate_challenge", false))
		var gb_gate: Button = host._btn("Mountain Gate Rung %d/4" % int(dd.get("next_gate_rung", 1)), 10, can_gate)
		gb_gate.set_meta("tut_id", "btn:gate_challenge")
		gb_gate.disabled = not can_gate
		if not can_gate:
			gb_gate.tooltip_text = "Stand on a Sect surface courtyard with no active duel."
		gb_gate.pressed.connect(func() -> void: host._do_action("gate_challenge", 0, ""))
		aflow.add_child(gb_gate)

		var can_tourn := bool(dd.get("can_enter_tournament", false))
		var tb_tourn: Button = host._btn("8-Fighter Tournament", 10, false)
		tb_tourn.disabled = not can_tourn
		if not can_tourn:
			tb_tourn.tooltip_text = "Stand on a Market Town, Capital, or Sect square with no active duel."
		tb_tourn.pressed.connect(func() -> void: host._do_action("enter_tournament", 0, ""))
		aflow.add_child(tb_tourn)

		var can_tea := bool(dd.get("can_visit_teahouse", false))
		var vb_tea: Button = host._btn("Visit Teahouse (5c)", 10, false)
		vb_tea.disabled = not can_tea
		if not can_tea:
			vb_tea.tooltip_text = "Visit a Village, Market Town, Capital, or Sect surface map."
		vb_tea.pressed.connect(func() -> void: host._do_action("visit_teahouse", 0, ""))
		aflow.add_child(vb_tea)

		var pcard: VBoxContainer = host._section(host.right_vbox, "3-Year Duel Pacts, Wagers & Impostors")
		var bet_v: Variant = dd.get("active_duel_bet", null)
		if bet_v is Dictionary:
			var b_on_self := bool(bet_v.get("bet_on_self", true))
			var b_mult := int(bet_v.get("payout_mult", 2))
			var b_txt := "Active Wager: %dc on %s (%d:1 payout%s)" % [
				int(bet_v.get("wager", 0)),
				"Your Victory" if b_on_self else "Taking a Dive",
				b_mult,
				", Masked!" if bool(bet_v.get("masked", false)) and not b_on_self else "",
			]
			pcard.add_child(host._lbl(b_txt, 10, Color.html("#f2c86b"), true))

		var pacts_d: Array = dd.get("duel_pacts", [])
		var mask_on := bool(dd.get("mask_active", false))
		if pacts_d.is_empty():
			pcard.add_child(host._lbl("Break an engagement or swear a martial rivalry to bind a Three-Year Duel Pact.", 10, Color.html("#8da0ad"), true))
		else:
			for pk in pacts_d:
				var pidx := int(pk.get("idx", 0))
				var done := bool(pk.get("resolved", false))
				var won := bool(pk.get("won", false))
				var overdue := bool(pk.get("overdue", false))
				var dleft := int(pk.get("days_left", 0))
				var pk_card: PanelContainer = host._card(Color(0.06, 0.085, 0.11, 1.0), Color.html("#8ee8c8") if won else (Color.html("#e06c6c") if overdue else Color.html("#d4a45c")), 5, 6)
				pcard.add_child(pk_card)
				var pkv := VBoxContainer.new()
				pkv.add_theme_constant_override("separation", 4)
				pk_card.add_child(pkv)
				var pkh := HBoxContainer.new()
				pkh.add_theme_constant_override("separation", 6)
				pkv.add_child(pkh)
				var pnl: Label = host._lbl("%s (%s · Due D%d)" % [
					str(pk.get("rival_name", "Rival")),
					str(pk.get("faction_name", "")),
					int(pk.get("due_day", 0)),
				], 10, Color.html("#f4eedf"), true)
				pnl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
				pkh.add_child(pnl)
				if done:
					pkh.add_child(host._pill("Won" if won else "Lost", Color.html("#52c9b2") if won else Color.html("#e06c6c")))
				elif overdue:
					pkh.add_child(host._pill("OVERDUE", Color.html("#e06c6c")))
				else:
					pkh.add_child(host._pill("%dd left" % dleft, Color.html("#f2c86b")))
				if not done:
					var pflow := HFlowContainer.new()
					pflow.add_theme_constant_override("h_separation", 4)
					pflow.add_theme_constant_override("v_separation", 3)
					pkv.add_child(pflow)
					var fb: Button = host._btn("Fight Live Duel", 10, true)
					fb.pressed.connect(func() -> void: host._do_action("live_duel_pact", pidx, ""))
					pflow.add_child(fb)
					var bs: Button = host._btn("Bet Self (50c)", 10, false)
					bs.set_meta("tut_id", "btn:duel_bet_self")
					bs.pressed.connect(func() -> void: host._do_action("duel_bet_self", 50, ""))
					pflow.add_child(bs)
					var bd: Button = host._btn("Bet Dive (50c · 4:1)" if mask_on else "Bet Dive (50c)", 10, false)
					bd.pressed.connect(func() -> void: host._do_action("duel_bet_dive", 50, ""))
					pflow.add_child(bd)

		var imps: Array = dd.get("nearby_impostors", [])
		if not imps.is_empty():
			pcard.add_child(host._lbl("Swaggering Impostors Nearby", 10, Color.html("#f09090"), false))
			for imp in imps:
				var isid := int(imp.get("sid", 0))
				var icard: PanelContainer = host._card(Color(0.11, 0.07, 0.09, 1.0), Color.html("#d47868"), 5, 6)
				pcard.add_child(icard)
				var iv := VBoxContainer.new()
				iv.add_theme_constant_override("separation", 3)
				icard.add_child(iv)
				iv.add_child(host._lbl("%s (%dt) · \"%s\"" % [
					str(imp.get("name", "Impostor")),
					int(imp.get("dist", 0)),
					str(imp.get("boast", "")),
				], 10, Color.html("#f4eedf"), true))
				var iflow := HFlowContainer.new()
				iflow.add_theme_constant_override("h_separation", 4)
				iflow.add_theme_constant_override("v_separation", 3)
				iv.add_child(iflow)
				var sb: Button = host._btn("Expose & Slap (+45c)", 10, true)
				sb.pressed.connect(func() -> void: host._do_action("impostor_act", isid, "slap"))
				iflow.add_child(sb)
				var eb: Button = host._btn("Extort (35c)", 10, false)
				eb.pressed.connect(func() -> void: host._do_action("impostor_act", isid, "extort"))
				iflow.add_child(eb)
				var db: Button = host._btn("Recruit Decoy", 10, false)
				db.pressed.connect(func() -> void: host._do_action("impostor_act", isid, "decoy"))
				iflow.add_child(db)

	# Left Pane: Season/Weather Forecast, Imperial Decree, Crises, Rumor Chains, Secret Realm
	var season: Dictionary = d.get("season", {})
	var weather: Dictionary = d.get("weather", {})
	var wc: VBoxContainer = host._section(host.left_vbox, "Season & 7-Day Weather Almanac (Day %d)" % int(d.get("day", 1)))
	wc.add_child(host._lbl("%s · %s (%s)" % [
		str(season.get("label", "Spring")),
		str(weather.get("label", "Clear Skies")),
		str(weather.get("province", "")),
	], 11, Color.html("#f2d891"), true))
	wc.add_child(host._lbl(str(weather.get("summary", "")), 10, Color.html("#b7cbd6"), true))
	wc.add_child(host._lbl(str(season.get("monsoon", "")), 10, Color.html("#8ee8c8"), true))
	var fflow := HFlowContainer.new()
	fflow.add_theme_constant_override("h_separation", 4)
	fflow.add_theme_constant_override("v_separation", 3)
	wc.add_child(fflow)
	for fe in weather.get("forecast", []):
		if fe is Dictionary:
			fflow.add_child(host._pill("D%d: %s" % [int(fe.get("day", 1)), str(fe.get("label", "Clear"))], Color.html("#6cc7d9")))

	var dec: Dictionary = d.get("decree", {})
	var dc: VBoxContainer = host._section(host.left_vbox, "Imperial Decree & Court Edicts")
	dc.add_child(host._lbl(str(dec.get("label", "Peaceful Edict")), 11, Color.html("#e6c36a"), true))
	dc.add_child(host._lbl(str(dec.get("summary", "")), 10, Color.html("#c4d0d8"), true))
	for ed in dec.get("recent_edicts", []):
		dc.add_child(host._lbl("· " + str(ed), 10, Color.html("#a9c0c9"), true))

	var crisis_v: Variant = d.get("crisis", null)
	if crisis_v is Dictionary:
		var cc: VBoxContainer = host._section(host.left_vbox, "Active World Crisis: %s" % str(crisis_v.get("title", "")))
		cc.add_child(host._lbl("%s · Stage %d · %s (Expires D%d)" % [
			str(crisis_v.get("province", "")),
			int(crisis_v.get("stage", 0)),
			str(crisis_v.get("summary", "")),
			int(crisis_v.get("expires_day", 0)),
		], 10, Color.html("#ff9e85"), true))
		var cx := int(crisis_v.get("x", 0))
		var cy := int(crisis_v.get("y", 0))
		if cx != 0 or cy != 0:
			var cp: Button = host._btn("Pin on Atlas", 10, true)
			cp.tooltip_text = "Read-only spotlight on the Continental Atlas."
			var ctitle := str(crisis_v.get("title", "World Crisis"))
			cp.pressed.connect(func() -> void:
				host.close_panel()
				host.atlas_spotlight_requested.emit(cx, cy, ctitle)
			)
			cc.add_child(cp)

	var chains: Array = d.get("rumor_chains", [])
	var rc: VBoxContainer = host._section(host.left_vbox, "Active Rumor Chains (%d)" % chains.size())
	if chains.is_empty():
		rc.add_child(host._lbl("No multi-stage rumor chains are active yet. Explore towns, inns, and ruins to hear leads.", 10, Color.html("#98b0be"), true))
	else:
		for ch in chains:
			if ch is Dictionary:
				rc.add_child(host._lbl("[%s · Stage %d/%d] %s" % [
					str(ch.get("kind", "")),
					int(ch.get("stage", 1)),
					int(ch.get("max_stage", 3)),
					str(ch.get("title", "")),
				], 10, Color.html("#f2d891"), true))
				rc.add_child(host._lbl(str(ch.get("summary", "")), 10, Color.html("#b7cbd6"), true))
				var chx := int(ch.get("x", 0))
				var chy := int(ch.get("y", 0))
				if chx != 0 or chy != 0:
					var bp: Button = host._btn("Pin on Atlas", 10, false)
					bp.tooltip_text = "Read-only spotlight on the Continental Atlas."
					var cht := str(ch.get("title", "Rumor"))
					bp.pressed.connect(func() -> void:
						host.close_panel()
						host.atlas_spotlight_requested.emit(chx, chy, cht)
					)
					rc.add_child(bp)

	var sr_v: Variant = d.get("secret_realm", null)
	if sr_v is Dictionary:
		var sc: VBoxContainer = host._section(host.left_vbox, "Active Secret Realm Profile")
		sc.add_child(host._lbl("Theme: %s" % str(sr_v.get("epoch", "")), 10, Color.html("#f2d891"), true))
		sc.add_child(host._lbl("Law: %s" % str(sr_v.get("law", "")), 10, Color.html("#ff9e85"), true))
		sc.add_child(host._lbl("Puzzle: %s · Guardian: %s" % [str(sr_v.get("puzzle", "")), str(sr_v.get("guardian_mutator", ""))], 10, Color.html("#c4d0d8"), true))
		sc.add_child(host._lbl("Focus Reward: %s" % str(sr_v.get("reward_focus", "")), 10, Color.html("#8ee8c8"), true))

	# Phase 5 (READ-ONLY): Calendar Festivals & Grand Wulin Dahui Five Greats
	var fest: Dictionary = d.get("festival", {})
	if not fest.is_empty():
		var fc5: VBoxContainer = host._section(host.left_vbox, "Calendar Festivals (120-Day Year)")
		var af: Variant = fest.get("active", null)
		if af is Dictionary:
			var p_txt := " · Yearly Gift Ready" if bool(af.get("yearly_prize_ready", false)) else " · Yearly Gift Claimed"
			fc5.add_child(host._lbl("ACTIVE NOW: %s (%s)%s" % [str(af.get("label", "")), str(af.get("days", "")), p_txt], 11, Color.html("#f2c86b"), true))
			fc5.add_child(host._lbl(str(af.get("summary", "")), 10, Color.html("#e4decb"), true))
		else:
			fc5.add_child(host._lbl("Lantern (D14-15) · Qingming (D44-45) · Mid-Autumn (D74-75) · Ghost (D104-105)", 10, Color.html("#b7cbd6"), true))
		fc5.add_child(host._lbl("Year %d · Ghost Market Stock: %d/3 · Refreshes every 120d" % [
			int(fest.get("year", 1)),
			int(fest.get("ghost_stock_left", 3)),
		], 10, Color.html("#d4af5c"), true))
		fc5.add_child(host._lbl("Lanterns: %d · Offerings: %d · Moon Toasts: %d · Ghost Barters: %d" % [
			int(fest.get("lanterns_released", 0)),
			int(fest.get("qingming_offerings", 0)),
			int(fest.get("mid_autumn_toasts", 0)),
			int(fest.get("ghost_trades_made", 0)),
		], 10, Color.html("#8ee8c8"), true))

	var wulin: Dictionary = d.get("wulin_assembly", {})
	if not wulin.is_empty():
		var wc5: VBoxContainer = host._section(host.left_vbox, "Grand Wulin Dahui & Five Greats")
		wc5.add_child(host._lbl("Assemblies Won: %d · Next Peak Summit: Day %d%s" % [
			int(wulin.get("assemblies_won", 0)),
			int(wulin.get("next_assembly_day", 360)),
			" [Road Pursuit Armed]" if bool(wulin.get("pursuit_ambush_armed", false)) else "",
		], 10, Color.html("#f2d891"), true))
		var fg: Dictionary = wulin.get("five_greats", {})
		if fg.is_empty():
			wc5.add_child(host._lbl("All Five Greats seats await a new summit at a Wulin Dahui Summons Stele.", 10, Color.html("#98b0be"), true))
		else:
			for tk in fg.keys():
				wc5.add_child(host._lbl("★ %s: %s" % [str(tk), str(fg[tk])], 10, Color.html("#f2c86b"), true))

	# Right Pane: Standing & Law Summary, Tabloid/Chronicles, Faction Quirks, Entanglements (100% READ-ONLY)
	var st: Dictionary = d.get("standing", {})
	if not st.is_empty():
		var sc: VBoxContainer = host._section(host.right_vbox, "Jianghu Standing & Law")
		var epi := str(st.get("title_epithet", ""))
		if not epi.is_empty():
			sc.add_child(host._lbl("Title / Epithet: %s" % epi, 10, Color.html("#f2c86b"), true))
		var mask_lbl := "Unmasked Hypocrite" if bool(st.get("unmasked_hypocrite", false)) else ("Weijunzi Facade Active" if bool(st.get("weijunzi_active", false)) else "Standard")
		var mask_col := Color.html("#f28b82") if bool(st.get("unmasked_hypocrite", false)) else (Color.html("#f2c86b") if bool(st.get("weijunzi_active", false)) else Color.html("#b7cbd6"))
		sc.add_child(host._lbl("Face: %d (%s) · Renown: %d · Secret Karma: %d" % [
			int(st.get("face", 50)),
			str(st.get("face_tier", "")),
			int(st.get("public_renown", 0)),
			int(st.get("secret_karma", 0)),
		], 10, Color.html("#e6d5aa"), true))
		sc.add_child(host._lbl("Mask: %s · Evidence: %d · Debts: %d · Feuds: %d" % [
			mask_lbl,
			int(st.get("active_evidence", 0)),
			int(st.get("unpaid_debts", 0)),
			int(st.get("active_feuds", 0)),
		], 10, mask_col, true))
		var alert_lbl := str(st.get("alert_label", "Calm"))
		var b_tag := " [BOUNTY POSTED]" if bool(st.get("bounty_posted", false)) else ""
		sc.add_child(host._lbl("Local Watch: %s · Heat: %dc%s" % [alert_lbl, int(st.get("local_heat", 0)), b_tag], 10, Color.html("#8ee8c8"), true))
		var wr = st.get("active_warrant", null)
		if wr is Dictionary:
			sc.add_child(host._lbl("Jinyiwei Warrant: %s @ %s [%d,%d] (%dc)" % [
				str(wr.get("target_name", "")),
				str(wr.get("target_site", "")),
				int(wr.get("x", 0)),
				int(wr.get("y", 0)),
				int(wr.get("reward_copper", 0)),
			], 10, Color.html("#f28b82"), true))
		var uc := int(st.get("unclaimed_caves", 0))
		if uc > 0:
			sc.add_child(host._lbl("Unclaimed Inheritance Caves: %d (%s)" % [uc, str(st.get("first_cave_loc", ""))], 10, Color.html("#a9e5c5"), true))

	var tc: VBoxContainer = host._section(host.right_vbox, "Jianghu Tabloid & World Chronicles")
	var rumors: Array = d.get("rumors", [])
	for rm in rumors:
		tc.add_child(host._lbl("\"%s\"" % str(rm), 10, Color.html("#e6d5aa"), true))
	var chrons: Array = d.get("chronicles", [])
	for ce in chrons:
		if ce is Dictionary:
			tc.add_child(host._lbl("[D%d · %s] %s" % [int(ce.get("day", 0)), str(ce.get("category", "")), str(ce.get("text", ""))], 10, Color.html("#b7cbd6"), true))
	if rumors.is_empty() and chrons.is_empty():
		tc.add_child(host._lbl("The realm is quiet for now. Deeds and wars will fill these scrolls.", 10, Color.html("#98b0be"), true))

	var fc: VBoxContainer = host._section(host.right_vbox, "Discovered Faction Quirks & Taboos")
	var quirks: Array = d.get("faction_quirks", [])
	if quirks.is_empty():
		fc.add_child(host._lbl("No sect peculiarities catalogued yet.", 10, Color.html("#98b0be"), true))
	else:
		for q in quirks:
			if q is Dictionary:
				fc.add_child(host._lbl(str(q.get("faction_name", "")), 10, Color.html("#f2d891"), true))
				fc.add_child(host._lbl("Taboo: %s · Economy: %s" % [str(q.get("taboo", "")), str(q.get("econ_quirk", ""))], 10, Color.html("#8ee8c8"), true))
				fc.add_child(host._lbl("Lore: %s" % str(q.get("eccentricity", "")), 10, Color.html("#a9c0c9"), true))

	# Phase 5 (READ-ONLY): Four Scholarly Arts, Carved Cliff Poems & Inheritance Caves
	var leg: Dictionary = d.get("legacy", {})
	if not leg.is_empty():
		var lc5: VBoxContainer = host._section(host.right_vbox, "Four Arts, Cliff Poems (Tishi) & Inheritance Caves")
		lc5.add_child(host._lbl("Weiqi Wins: %d · Guqin Duets: %d · Sweeper Epiphanies: %d · Chuan Gong: %d" % [
			int(leg.get("weiqi_matches_won", 0)),
			int(leg.get("guqin_duets_played", 0)),
			int(leg.get("sweeper_epiphanies", 0)),
			int(leg.get("chuan_gong_count", 0)),
		], 10, Color.html("#8ee8c8"), true))
		for pm in leg.get("carved_poems", []):
			if pm is Dictionary:
				lc5.add_child(host._lbl("「%s」 by %s (%s) : %s" % [
					str(pm.get("title", "")),
					str(pm.get("author", "")),
					str(pm.get("site_name", "")),
					str(pm.get("verse", "")),
				], 10, Color.html("#f2d891"), true))
		for cv in leg.get("carved_caves", []):
			if cv is Dictionary:
				var st_lbl := "Claimed by %s" % str(cv.get("claimed_by", "")) if cv.get("claimed_by", null) != null else "Sealed & Waiting"
				lc5.add_child(host._lbl("Cave #%d (%s · %s): %s [%s]" % [
					int(cv.get("id", 0)),
					str(cv.get("founder_name", "")),
					str(cv.get("site_name", "")),
					str(cv.get("epitaph", "")),
					st_lbl,
				], 10, Color.html("#d4e4ed"), true))

	var ent: Dictionary = d.get("entanglements", {})
	var ec: VBoxContainer = host._section(host.right_vbox, "Personal Entanglements Ledger (Read-Only)")
	var eflow := HFlowContainer.new()
	eflow.add_theme_constant_override("h_separation", 6)
	eflow.add_theme_constant_override("v_separation", 4)
	ec.add_child(eflow)
	var debt := int(ent.get("estate_debt_copper", 0))
	eflow.add_child(host._pill("Estate Debt: %dc" % debt, Color.html("#e06c6c") if debt > 0 else Color.html("#52c9b2")))
	eflow.add_child(host._pill("Oaths: %d" % int(ent.get("active_oaths", 0)), Color.html("#d4af5c")))
	eflow.add_child(host._pill("Leashes: %d" % int(ent.get("active_leashes", 0)), Color.html("#c49bff")))
	eflow.add_child(host._pill("MLM Downline: %d" % int(ent.get("mlm_recruits", 0)), Color.html("#6cc7d9")))
	eflow.add_child(host._pill("Weather Bets: %d" % int(ent.get("weather_bets", 0)), Color.html("#f2a66b")))
	for al in ent.get("nemesis_alerts", []):
		ec.add_child(host._lbl("⚠ " + str(al), 10, Color.html("#ff9e85"), true))




static func render_clan(host, d: Dictionary) -> void:
	var pc: Dictionary = d.get("player_card", {})
	var hdr: VBoxContainer = host._section(host.left_vbox, "%s · Generation %d · Rep %d" % [
		str(d.get("clan_name", "Unnamed Lineage")), int(d.get("generation", 1)), int(d.get("reputation", 0))
	])
	var first_entry: Dictionary = {}
	var first_kind := "player"

	# 1. Ancestral Spirit Hall (sepia memorial 96x96 portraits)
	hdr.add_child(host._lbl("I. Ancestral Spirit Hall", 11, Color.html("#d4af5c"), false))
	var af := HFlowContainer.new()
	af.add_theme_constant_override("h_separation", 6)
	af.add_theme_constant_override("v_separation", 6)
	hdr.add_child(af)
	var ancestors: Array = d.get("ancestors", [])
	if ancestors.is_empty():
		af.add_child(host._lbl("(No enshrined ancestors yet)", 10, Color.html("#788b97"), false))
	else:
		for a in ancestors:
			var aid := int(a.get("id", 0))
			if first_entry.is_empty():
				first_entry = a
				first_kind = "ancestor"
			af.add_child(_clan_card(host, "clan_ancestor", aid, str(a.get("name", "")), "%s · Age %d" % [str(a.get("realm", "")), int(a.get("age", 0))], Color.html("#b8955c"), "ancestor", a))

	# 2. Elders & Masters
	var elders: Array = d.get("elders", [])
	if not elders.is_empty():
		hdr.add_child(host._lbl("II. Elders & Masters", 11, Color.html("#7edfd4"), false))
		var ef := HFlowContainer.new()
		ef.add_theme_constant_override("h_separation", 6)
		hdr.add_child(ef)
		for m in elders:
			ef.add_child(_clan_card(host, "clan_member", int(m.get("id", 0)), str(m.get("name", "")), str(m.get("bond", "")), Color.html("#52c9b2"), "member", m))

	# 3. Current Generation: You, Spouse & Sworn Kin
	hdr.add_child(host._lbl("III. Current Generation (You, Spouse & Sworn Kin)", 11, Color.html("#f2d891"), false))
	var pf := HFlowContainer.new()
	pf.add_theme_constant_override("h_separation", 6)
	pf.add_theme_constant_override("v_separation", 6)
	hdr.add_child(pf)
	var pid := int(pc.get("id", 0))
	pf.add_child(_clan_card(host, "player_true", pid, "%s (YOU)" % str(pc.get("name", "")), str(pc.get("realm", "")), Color.html("#f2c86b"), "player", pc))
	for m in d.get("peers", []):
		if first_entry.is_empty():
			first_entry = m
			first_kind = "member"
		pf.add_child(_clan_card(host, "clan_member", int(m.get("id", 0)), str(m.get("name", "")), "%s · %s" % [str(m.get("bond", "")), str(m.get("stage", ""))], Color.html("#52c9b2"), "member", m))

	# 4. Children & Personal Disciples
	hdr.add_child(host._lbl("IV. Heirs & Personal Disciples", 11, Color.html("#98e0a8"), false))
	var cf := HFlowContainer.new()
	cf.add_theme_constant_override("h_separation", 6)
	cf.add_theme_constant_override("v_separation", 6)
	hdr.add_child(cf)
	var kids: Array = d.get("children", [])
	if kids.is_empty():
		cf.add_child(host._lbl("(No heirs or disciples yet)", 10, Color.html("#788b97"), false))
	else:
		for m in kids:
			cf.add_child(_clan_card(host, "clan_member", int(m.get("id", 0)), str(m.get("name", "")), "%s · Age %d" % [str(m.get("bond", "")), int(m.get("age", 0))], Color.html("#7fd49a"), "member", m))

	# Overhaul #1 (Left): Personal Disciples (0/3)
	var pd: Dictionary = d.get("personal_disciples", {})
	var d_count := int(pd.get("count", 0))
	var d_max := int(pd.get("max", 3))
	var d_qi := int(pd.get("player_qi", 0))
	var dcard: VBoxContainer = host._section(host.left_vbox, "Personal Disciples (%d/%d) · Qi %d" % [d_count, d_max, d_qi])
	var dlist: Array = pd.get("list", [])
	if dlist.is_empty():
		dcard.add_child(host._lbl("No accepted inner disciples yet. Stand beside a worthy villager or ally and accept them as a disciple.", 10, Color.html("#8da0ad"), true))
	else:
		for raw_ds in dlist:
			var ds: Dictionary = raw_ds
			var dsid := int(ds.get("sid", 0))
			var row_box: PanelContainer = host._card(Color(0.055, 0.08, 0.10, 1.0), Color.html("#52c9b2"), 6, 5)
			dcard.add_child(row_box)
			var rv := VBoxContainer.new()
			rv.add_theme_constant_override("separation", 4)
			row_box.add_child(rv)
			var top_d := HBoxContainer.new()
			top_d.add_theme_constant_override("separation", 6)
			rv.add_child(top_d)
			var nm_d: Label = host._lbl("%s · %s S%d" % [str(ds.get("name", "")), str(ds.get("realm", "Mortal")), int(ds.get("stage", 1))], 11, Color.html("#f4eedf"), false)
			nm_d.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			top_d.add_child(nm_d)
			var ready_d := bool(ds.get("can_impart_today", false))
			var trained_d := bool(ds.get("trained_today", false))
			var adj_d := bool(ds.get("adjacent", false))
			var status_txt := "Dao Ready" if ready_d else ("Digesting" if trained_d else ("Stand Beside" if not adj_d else "Need 5 Qi"))
			var status_col := Color.html("#6ee7a8") if ready_d else (Color.html("#d4af5c") if trained_d else Color.html("#ff968a"))
			var dp: PanelContainer = host._pill(status_txt, status_col)
			top_d.add_child(dp)
			rv.add_child(host._lbl("Method: %s · Breakthrough Aid: +%d%%" % [str(ds.get("method", "None")), int(ds.get("breakthrough_aid", 0))], 10, Color.html("#a4b8c4"), false))
			var imp_b: Button = host._btn("Impart Dao (5 Qi)", 10, ready_d)
			imp_b.disabled = not ready_d
			imp_b.tooltip_text = "Pass scripture, technique, Dao progress, and +20%% breakthrough aid to your inner disciple."
			imp_b.pressed.connect(func() -> void: host._do_action("impart_dao", dsid, ""))
			rv.add_child(imp_b)

	# Overhaul #1 (Left): Ancestral Spirit Hall (Enshrined Tablets)
	var st_info: Dictionary = d.get("spirit_tablets", {})
	var carried_tabs := int(st_info.get("carried_tablets", 0))
	var carried_inc := int(st_info.get("carried_incense", 0))
	var p_cop := int(st_info.get("player_copper", 0))
	var altar_drops := int(st_info.get("pending_altar_drops", 0))
	var tcard: VBoxContainer = host._section(host.left_vbox, "Ancestral Spirit Hall · Tablets")
	var tmeta := HBoxContainer.new()
	tmeta.add_theme_constant_override("separation", 6)
	tcard.add_child(tmeta)
	tmeta.add_child(host._pill("Carried Tablets: %d" % carried_tabs, Color.html("#d4af5c")))
	tmeta.add_child(host._pill("Incense: %d" % carried_inc, Color.html("#7edfd4")))
	tmeta.add_child(host._pill("Copper: %dc" % p_cop, Color.html("#f2d891")))
	if altar_drops > 0:
		tmeta.add_child(host._pill("Altar Drops: %d" % altar_drops, Color.html("#ff96e0")))
	if carried_tabs > 0:
		var en_b: Button = host._btn("Enshrine Spirit Tablet Here", 10, true)
		en_b.set_meta("tut_id", "btn:enshrine_tablet")
		en_b.tooltip_text = "Consume one carried Ancestral Spirit Tablet and enshrine your highest-realm ancestor underfoot."
		en_b.pressed.connect(func() -> void: host._do_action("enshrine_tablet", 0, ""))
		tcard.add_child(en_b)
	var tabs: Array = st_info.get("tablets", [])
	if tabs.is_empty():
		tcard.add_child(host._lbl("(No Spirit Tablets placed on this floor yet.)", 10, Color.html("#8da0ad"), true))
	else:
		for raw_tb in tabs:
			var tb: Dictionary = raw_tb
			var tsid := int(tb.get("sid", 0))
			var tbox: PanelContainer = host._card(Color(0.055, 0.08, 0.10, 1.0), Color.html("#b8955c"), 6, 5)
			tcard.add_child(tbox)
			var tv := VBoxContainer.new()
			tv.add_theme_constant_override("separation", 4)
			tbox.add_child(tv)
			var thb := HBoxContainer.new()
			thb.add_theme_constant_override("separation", 6)
			tv.add_child(thb)
			var tnm: Label = host._lbl("%s (%s)" % [str(tb.get("ancestor_name", "Ancestor")), str(tb.get("ancestor_realm", ""))], 11, Color.html("#f2d891"), false)
			tnm.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			thb.add_child(tnm)
			thb.add_child(host._pill("Incense: %dt (Guard %d dmg)" % [int(tb.get("incense_turns", 0)), int(tb.get("guard_dmg", 0))], Color.html("#7edfd4")))
			var t_adj := bool(tb.get("adjacent", false))
			var t_counsel := bool(tb.get("counsel_ready_today", false))
			var tbtn_row := HBoxContainer.new()
			tbtn_row.add_theme_constant_override("separation", 6)
			tv.add_child(tbtn_row)
			tbtn_row.add_child(host._pill("Counsel Ready" if t_counsel else "Counseled Today", Color.html("#6ee7a8") if t_counsel else Color.html("#8da0ad")))
			var inc_b: Button = host._btn("Offer Incense", 10, t_adj and (carried_inc > 0 or p_cop >= 20))
			inc_b.disabled = not (t_adj and (carried_inc > 0 or p_cop >= 20))
			inc_b.tooltip_text = "Burns 1 Soul-Cleansing Incense (+120t) or 20c (+80t) to guard nearby tiles and receive daily ancestor counsel."
			inc_b.pressed.connect(func() -> void: host._do_action("offer_incense", tsid, ""))
			tbtn_row.add_child(inc_b)

	# Resolve selected relative/ancestor inspector
	var sel_data: Dictionary = pc
	var sel_kind := "player"
	if host._selected_clan_kind == "ancestor":
		for a in ancestors:
			if int(a.get("id", 0)) == host._selected_clan_id:
				sel_data = a
				sel_kind = "ancestor"
				break
	elif host._selected_clan_kind == "member":
		for arr in [elders, d.get("peers", []), kids]:
			for m in arr:
				if int(m.get("id", 0)) == host._selected_clan_id:
					sel_data = m
					sel_kind = "member"
					break
	elif not first_entry.is_empty() and host._selected_clan_kind == "":
		sel_data = first_entry
		sel_kind = first_kind
		host._selected_clan_id = int(first_entry.get("id", 0))
		host._selected_clan_kind = first_kind

	# Right: Selected Relative Inspector + Heirloom Vault
	var icard: VBoxContainer = host._section(host.right_vbox, "Spirit Tablet & Kin Inspector")
	var pkind := "clan_ancestor" if sel_kind == "ancestor" else ("player_true" if sel_kind == "player" else "clan_member")
	var sid := int(sel_data.get("id", 0))
	var top := HBoxContainer.new()
	top.add_theme_constant_override("separation", 10)
	icard.add_child(top)
	top.add_child(host._portrait_rect(pkind, sid, Vector2(108, 108), Color.html("#d4af5c")))
	var iv := VBoxContainer.new()
	iv.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	iv.add_theme_constant_override("separation", 4)
	top.add_child(iv)
	iv.add_child(host._lbl(str(sel_data.get("name", "")), 15, Color.html("#f4eedf"), false))
	var ep := str(sel_data.get("epithet", ""))
	if ep != "":
		iv.add_child(host._lbl("« %s »" % ep, 11, Color.html("#f2c86b"), true))
	if sel_kind == "ancestor":
		iv.add_child(host._lbl("Realm: %s · Age %d · %s" % [str(sel_data.get("realm", "")), int(sel_data.get("age", 0)), str(sel_data.get("cause", ""))], 11, Color.html("#c8b692"), true))
	else:
		iv.add_child(host._lbl("Bond: %s · Stage: %s" % [str(sel_data.get("bond", "Patriarch")), str(sel_data.get("stage", sel_data.get("realm", "Mortal")))], 11, Color.html("#7edfd4"), true))
	if sel_kind == "member" and bool(sel_data.get("can_succeed", false)):
		var suc_b: Button = host._btn("Continue Lineage as This Heir", 11, true)
		suc_b.pressed.connect(func() -> void: host._do_action("succeed_as", sid, ""))
		icard.add_child(suc_b)
	if sel_kind == "member" and int(sel_data.get("age", 0)) >= 16:
		var hrow := HFlowContainer.new()
		hrow.add_theme_constant_override("h_separation", 4)
		hrow.add_theme_constant_override("v_separation", 4)
		for hp_spec in [["party", "Keep in Party"], ["sect", "Assign to Sect"], ["roam", "Send to Roam Jianghu"]]:
			var hp_key := str(hp_spec[0])
			var hb: Button = host._btn(str(hp_spec[1]), 10, hp_key == "roam")
			hb.pressed.connect(func() -> void: host._do_action("heir_path", sid, hp_key))
			hrow.add_child(hb)
		icard.add_child(hrow)

	var rom_b: Button = host._btn("Romance Preference: %s (Cycle)" % str(d.get("romance_pref", "all")).capitalize(), 10, false)
	rom_b.pressed.connect(func() -> void: host._do_action("cycle_romance", 0, ""))
	icard.add_child(rom_b)

	# Overhaul #1 (Right): Heart-Demon Oaths & Fine-Print Loopholes
	var lawyer_ready := bool(d.get("oath_lawyer_ready", false))
	if not lawyer_ready:
		host._clan_oath_clause = "standard"
	var p_wit := int(d.get("player_wit", 50))
	var p_st := int(d.get("player_silver_tongue", 0))
	var ocard: VBoxContainer = host._section(host.right_vbox, "Heart-Demon Oaths & Fine-Print Loopholes")
	var lbar := HBoxContainer.new()
	lbar.add_theme_constant_override("separation", 6)
	ocard.add_child(lbar)
	lbar.add_child(host._pill(
		"Oath-Lawyer Ready (Wit %d · ST Lv.%d)" % [p_wit, p_st] if lawyer_ready else "Standard Oaths Only (Need Wit 55+ or ST Lv.5+)",
		Color.html("#6ee7a8") if lawyer_ready else Color.html("#d4af5c")
	))
	var oaths_list: Array = d.get("oaths_ledger", [])
	if oaths_list.is_empty():
		ocard.add_child(host._lbl("(No sworn Heart-Demon Oaths yet.)", 10, Color.html("#8da0ad"), true))
	else:
		for raw_o in oaths_list:
			var o: Dictionary = raw_o
			var broken := bool(o.get("broken", false))
			var binds := bool(o.get("currently_binds", true))
			var dleft := int(o.get("days_left", -1))
			var dur_s := "Lifelong" if dleft < 0 else "%dd left" % dleft
			var obox: PanelContainer = host._card(Color(0.055, 0.08, 0.10, 1.0), Color.html("#ff736a") if broken else (Color.html("#d4af5c") if binds else Color.html("#6ee7a8")), 6, 5)
			ocard.add_child(obox)
			var ov := VBoxContainer.new()
			ov.add_theme_constant_override("separation", 3)
			obox.add_child(ov)
			ov.add_child(host._lbl("%s · %s (%s)" % [str(o.get("kind_label", "")), str(o.get("partner_name", "Unknown")), dur_s], 10, Color.html("#f4eedf"), true))
			var obadges := HBoxContainer.new()
			obadges.add_theme_constant_override("separation", 6)
			ov.add_child(obadges)
			obadges.add_child(host._pill(str(o.get("clause_label", "Standard")), Color.html("#7edfd4") if bool(o.get("is_loophole", false)) else Color.html("#a4b8c4")))
			var state_txt := "BROKEN" if broken else ("BINDS NOW" if binds else "LOOPHOLE OPEN")
			var state_col := Color.html("#ff736a") if (broken or binds) else Color.html("#6ee7a8")
			obadges.add_child(host._pill(state_txt, state_col))

	var adj_targets: Array = d.get("adjacent_oath_targets", [])
	if not adj_targets.is_empty():
		var valid_t := false
		for raw_at in adj_targets:
			if int(raw_at.get("sid", 0)) == host._clan_oath_target_sid:
				valid_t = true
				break
		if not valid_t:
			host._clan_oath_target_sid = int(adj_targets[0].get("sid", 0))
		ocard.add_child(host._lbl("Swear with adjacent person:", 10, Color.html("#c8d0d6"), false))
		var trow := HBoxContainer.new()
		trow.add_theme_constant_override("separation", 4)
		ocard.add_child(trow)
		for raw_at in adj_targets:
			var tsid := int(raw_at.get("sid", 0))
			var tb: Button = host._btn(str(raw_at.get("name", "NPC")), 9, tsid == host._clan_oath_target_sid)
			tb.pressed.connect(func() -> void:
				host._clan_oath_target_sid = tsid
				host.refresh()
			)
			trow.add_child(tb)
		var krow := HBoxContainer.new()
		krow.add_theme_constant_override("separation", 4)
		ocard.add_child(krow)
		for ks in [["non_aggression", "Non-Aggr"], ["spare_on_surrender", "Mercy"], ["blood_trade_pact", "Trade"], ["fidelity_vow", "Fidelity"]]:
			var kkey := str(ks[0])
			var kb: Button = host._btn(str(ks[1]), 9, host._clan_oath_kind == kkey)
			kb.pressed.connect(func() -> void:
				host._clan_oath_kind = kkey
				host.refresh()
			)
			krow.add_child(kb)
		var crow_o := HBoxContainer.new()
		crow_o.add_theme_constant_override("separation", 4)
		ocard.add_child(crow_o)
		for cs in [["standard", "Standard"], ["footwear", "Footwear"], ["unmasked", "Unmasked"], ["open_sky", "Open Sky"]]:
			var ckey := str(cs[0])
			var cb: Button = host._btn(str(cs[1]), 9, host._clan_oath_clause == ckey)
			if ckey != "standard" and not lawyer_ready:
				cb.disabled = true
			cb.pressed.connect(func() -> void:
				host._clan_oath_clause = ckey
				host.refresh()
			)
			crow_o.add_child(cb)
		var sw_b: Button = host._btn("Swear Heart-Demon Oath", 10, true)
		sw_b.set_meta("tut_id", "btn:swear_oath")
		var sw_sid = host._clan_oath_target_sid
		var sw_arg = "%s|%s" % [host._clan_oath_kind, host._clan_oath_clause]
		sw_b.pressed.connect(func() -> void: host._do_action("swear_oath_clause", sw_sid, sw_arg))
		ocard.add_child(sw_b)

	# Overhaul #1 (Right): Unveiled Obsessions
	var obs_list: Array = d.get("unveiled_obsessions", [])
	if not obs_list.is_empty():
		var obscard: VBoxContainer = host._section(host.right_vbox, "Unveiled Obsessions")
		for raw_ob in obs_list:
			var ob: Dictionary = raw_ob
			var osid := int(ob.get("sid", 0))
			var res_s := str(ob.get("resolution", "unresolved"))
			var res_lbl := "Unresolved" if res_s == "unresolved" else res_s.replace("_", " ").capitalize()
			var obox2: PanelContainer = host._card(Color(0.065, 0.055, 0.08, 1.0), Color.html("#ff7ea8"), 6, 5)
			obscard.add_child(obox2)
			var ov2 := VBoxContainer.new()
			ov2.add_theme_constant_override("separation", 4)
			obox2.add_child(ov2)
			var otop := HBoxContainer.new()
			otop.add_theme_constant_override("separation", 6)
			ov2.add_child(otop)
			var onm: Label = host._lbl("%s · Obsession %d/100" % [str(ob.get("name", "")), int(ob.get("obsession", 0))], 10, Color.html("#f4eedf"), false)
			onm.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			otop.add_child(onm)
			otop.add_child(host._pill(res_lbl, Color.html("#6ee7a8") if res_s == "ride_or_die" else (Color.html("#d4af5c") if res_s == "tempered" else Color.html("#ff7ea8"))))
			var stolen: Array = ob.get("stolen_keepsakes", [])
			if not stolen.is_empty():
				ov2.add_child(host._lbl("Keepsakes taken: %s" % ", ".join(stolen), 9, Color.html("#ff9eb8"), true))
			if bool(ob.get("can_resolve", false)):
				var act_row := HBoxContainer.new()
				act_row.add_theme_constant_override("separation", 6)
				ov2.add_child(act_row)
				var em_b: Button = host._btn("Embrace Devotion", 10, true)
				em_b.pressed.connect(func() -> void: host._do_action("embrace_obsession", osid, ""))
				act_row.add_child(em_b)
				var rb_b: Button = host._btn("Rebuke Obsession", 10, false)
				rb_b.pressed.connect(func() -> void: host._do_action("rebuke_obsession", osid, ""))
				act_row.add_child(rb_b)

	# Phase 12: Proactive Family & Companion Events
	var evs: Array = d.get("pending_events", [])
	if not evs.is_empty():
		var ecard: VBoxContainer = host._section(host.right_vbox, "Active Family & Companion Matters")
		for ev in evs:
			var eid := int(ev.get("id", 0))
			ecard.add_child(host._lbl("◆ %s (Day %d)" % [str(ev.get("title", "")), int(ev.get("day", 0))], 11, Color.html("#f2d06b"), true))
			ecard.add_child(host._lbl(str(ev.get("summary", "")), 10, Color.html("#cfd8de"), true))
			var crow := HFlowContainer.new()
			crow.add_theme_constant_override("h_separation", 4)
			crow.add_theme_constant_override("v_separation", 4)
			var choices: Array = ev.get("choices", [])
			for ci in choices.size():
				var cidx := ci
				var cb: Button = host._btn(str(choices[ci]), 10, ci == 0)
				cb.pressed.connect(func() -> void: host._do_action("bond_event", eid, str(cidx)))
				crow.add_child(cb)
			ecard.add_child(crow)

	# Phase 12: Roaming Heirs, 3-Year Duel Pacts & Jade-Slip Letters
	var r_heirs: Array = d.get("roaming_heirs", [])
	var pacts: Array = d.get("duel_pacts", [])
	var letters: Array = d.get("jade_letters", [])
	if not r_heirs.is_empty() or not pacts.is_empty() or not letters.is_empty():
		var lcard: VBoxContainer = host._section(host.right_vbox, "Roaming Heirs, Duel Pacts & Jade-Slip Letters")
		for rh in r_heirs:
			var tag := " [Tianji Prodigy]" if bool(rh.get("tianji_ranked", false)) else ""
			lcard.add_child(host._lbl("• %s (Age %d · Tier %d · %s)%s" % [str(rh.get("name", "")), int(rh.get("age", 0)), int(rh.get("realm_idx", 1)), str(rh.get("current_region", "")), tag], 10, Color.html("#98e0a8"), true))
		var c_bet: Variant = d.get("active_duel_bet", null)
		if c_bet is Dictionary:
			var cb_self := bool(c_bet.get("bet_on_self", true))
			lcard.add_child(host._lbl("Active Wager: %dc on %s (%d:1 payout)" % [
				int(c_bet.get("wager", 0)),
				"Victory" if cb_self else "Dive",
				int(c_bet.get("payout_mult", 2)),
			], 10, Color.html("#f2c86b"), true))
		for pk in pacts:
			var pidx := int(pk.get("idx", 0))
			var done := bool(pk.get("resolved", false))
			var won := bool(pk.get("won", false))
			var overdue := bool(pk.get("overdue", false))
			var p_status := (" [Won]" if won else " [Lost]") if done else (" [OVERDUE]" if overdue else " (%dd left)" % int(pk.get("days_left", 0)))
			lcard.add_child(host._lbl("⚔ %s (Due Day %d)%s" % [str(pk.get("rival_name", "")), int(pk.get("due_day", 0)), p_status], 10, Color.html("#f2a66b"), true))
			if not done:
				var dflow := HFlowContainer.new()
				dflow.add_theme_constant_override("h_separation", 4)
				dflow.add_theme_constant_override("v_separation", 3)
				lcard.add_child(dflow)
				var lb_b: Button = host._btn("Fight Live Duel", 10, true)
				lb_b.tooltip_text = "Enter the lei-tai duel arena against this rival."
				lb_b.pressed.connect(func() -> void: host._do_action("live_duel_pact", pidx, ""))
				dflow.add_child(lb_b)
				var bs_b: Button = host._btn("Bet Self (50c)", 10, false)
				bs_b.tooltip_text = "Risk 50 copper wagering on your own victory."
				bs_b.pressed.connect(func() -> void: host._do_action("duel_bet_self", 50, ""))
				dflow.add_child(bs_b)
				var bd_b: Button = host._btn("Bet Dive (50c)", 10, false)
				bd_b.tooltip_text = "Risk 50 copper and sect standing betting on your own defeat."
				bd_b.pressed.connect(func() -> void: host._do_action("duel_bet_dive", 50, ""))
				dflow.add_child(bd_b)
		for lt in letters:
			var lid := int(lt.get("id", 0))
			var gift := int(lt.get("gift_copper", 0))
			var claimed := bool(lt.get("claimed", false))
			lcard.add_child(host._lbl("✉ %s: %s" % [str(lt.get("title", "")), str(lt.get("body", ""))], 10, Color.html("#ff968a") if bool(lt.get("is_distress", false)) else Color.html("#d4e4ed"), true))
			if gift > 0 and not claimed:
				var gb: Button = host._btn("Claim Gift (+%dc)" % gift, 10, true)
				gb.pressed.connect(func() -> void: host._do_action("claim_letter", lid, ""))
				lcard.add_child(gb)

	var vcard: VBoxContainer = host._section(host.right_vbox, "Clan Heirloom Vault")
	var hlist: Array = d.get("heirlooms", [])
	if hlist.is_empty():
		vcard.add_child(host._lbl("No consecrated heirlooms yet.", 10, Color.html("#8da0ad"), false))
	else:
		for hn in hlist:
			vcard.add_child(host._lbl("✦ %s" % str(hn), 11, Color.html("#f2d891"), true))
	vcard.add_child(host._lbl("Consecrate / unmark carried item:", 10, Color.html("#c8d0d6"), false))
	var iflow := HFlowContainer.new()
	iflow.add_theme_constant_override("h_separation", 5)
	iflow.add_theme_constant_override("v_separation", 4)
	vcard.add_child(iflow)
	for it in d.get("consecratable", []):
		var isid := int(it.get("sid", 0))
		var ish := bool(it.get("is_heirloom", false))
		var ib: Button = host._btn("%s%s" % ["✦ " if ish else "", str(it.get("name", ""))], 10, ish)
		ib.pressed.connect(func() -> void: host._do_action("toggle_heirloom", isid, ""))
		iflow.add_child(ib)
	var cave_btn: Button = host._btn("Carve Sealed Inheritance Cave", 10, true)
	cave_btn.tooltip_text = "Seal your epitaph, sword marks, and best relic inside a persistent Inheritance Cave for future heirs."
	cave_btn.pressed.connect(func() -> void: host._do_action("carve_inheritance_cave", 0, ""))
	vcard.add_child(cave_btn)




static func _clan_card(host, pkind: String, pid: int, title_s: String, sub_s: String, border: Color, sel_kind: String, _data: Dictionary) -> PanelContainer:
	var is_sel = (host._selected_clan_kind == sel_kind and host._selected_clan_id == pid)
	var cp: PanelContainer = host._card(Color(0.11, 0.14, 0.18, 1.0) if is_sel else Color(0.055, 0.08, 0.10, 1.0), Color.html("#fff0aa") if is_sel else border, 6, 5)
	cp.custom_minimum_size = Vector2(198, 0)
	var hb := HBoxContainer.new()
	hb.add_theme_constant_override("separation", 6)
	cp.add_child(hb)
	hb.add_child(host._portrait_rect(pkind, pid, Vector2(48, 48), border))
	var vb := VBoxContainer.new()
	vb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hb.add_child(vb)
	var nl: Label = host._lbl(title_s, 10, Color.html("#f4eedf"), false)
	nl.clip_text = true
	nl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	vb.add_child(nl)
	var sl: Label = host._lbl(sub_s, 10, Color.html("#a4b8c4"), false)
	sl.clip_text = true
	sl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	vb.add_child(sl)
	var b: Button = host._btn("View", 9, is_sel)
	b.pressed.connect(func() -> void:
		host._selected_clan_kind = sel_kind
		host._selected_clan_id = pid
		host.refresh()
	)
	vb.add_child(b)
	return cp


