extends RefCounted
## Phase 20A/20B (v0.5.30): Dedicated Species & Kin Studio tab inside CultivationStudioUI.
## Displays anatomy, veil safety, full racial evolution trees, hotbar racial skill binding,
## 1-click racial abilities, 5 hidden non-human enclaves, allies, and revealed disguised kin.

static func _fetch(sim: XianluSim) -> Dictionary:
	if sim == null:
		return {}
	var raw: String = sim.species_studio_json()
	var parsed: Variant = JSON.parse_string(raw)
	return parsed if parsed is Dictionary else {}


static func _call_act(sim: XianluSim, act: String, arg1: int, arg2: String, on_done: Callable) -> void:
	if sim == null:
		return
	var raw: String = sim.species_studio_action(act, arg1, arg2)
	var parsed: Variant = JSON.parse_string(raw)
	if on_done.is_valid():
		on_done.call(parsed if parsed is Dictionary else {"ok": false, "message": "Species action failed."})


static func _mk_btn(ui_theme, parent: Control, text: String, accent: bool, sim: XianluSim, act: String, arg1: int, arg2: String, on_done: Callable) -> Button:
	var b: Button = ui_theme.make_button(text, 10, accent, "jade")
	b.focus_mode = Control.FOCUS_NONE
	b.pressed.connect(func() -> void: _call_act(sim, act, arg1, arg2, on_done))
	parent.add_child(b)
	return b


static func build_species_tab(parent: VBoxContainer, ui_theme, sim: XianluSim, on_done: Callable) -> void:
	var d := _fetch(sim)
	if d.is_empty() or not bool(d.get("ok", false)):
		var err: Label = ui_theme.make_label(11)
		err.text = "Unable to load Species & Kin data."
		parent.add_child(err)
		return

	var sp_id := str(d.get("species_id", "human"))
	var disguised := bool(d.get("disguised", true))
	var in_enclave := bool(d.get("in_enclave", false))
	var metrics: Dictionary = d.get("metrics", {})

	# Card 1: Species Identity, Veil Status, Evolution Tree & Active Mechanics
	var c1: PanelContainer = ui_theme.make_card("jade", 8, 6)
	c1.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var v1 := VBoxContainer.new()
	v1.add_theme_constant_override("separation", 4)
	c1.add_child(v1)

	var hdr: Label = ui_theme.make_label(13)
	var badge := str(d.get("hud_badge", ""))
	hdr.text = str(d.get("species_label", "Human Cultivator")) + (("  " + badge) if badge != "" else "")
	hdr.add_theme_color_override("font_color", Color.html("#f2da8c"))
	v1.add_child(hdr)

	var veil_lbl: Label = ui_theme.make_label(10)
	if in_enclave:
		veil_lbl.text = "SAFE HAVEN: Inside %s (no disguise needed)" % str(d.get("enclave_name", "Enclave"))
		veil_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8"))
	elif sp_id == "human":
		veil_lbl.text = "Orthodox Standing: Mortal Cultivator (can probe & recruit hidden non-humans)"
		veil_lbl.add_theme_color_override("font_color", Color.html("#b9d4df"))
	elif disguised:
		veil_lbl.text = "VEIL SAFE: Aura concealed in orthodox settlements"
		veil_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8"))
	else:
		veil_lbl.text = "WARNING: Undisguised in orthodox lands (equip Veil Cloak / Bamboo Hat or shift form!)"
		veil_lbl.add_theme_color_override("font_color", Color.html("#ff8e86"))
	v1.add_child(veil_lbl)

	var desc: Label = ui_theme.make_label(10)
	desc.text = str(d.get("description", ""))
	desc.add_theme_color_override("font_color", Color.html("#cddde3"))
	v1.add_child(desc)

	var anat: Label = ui_theme.make_label(10)
	anat.text = "Anatomy: " + str(d.get("anatomy_summary", ""))
	anat.add_theme_color_override("font_color", Color.html("#8fc4be"))
	v1.add_child(anat)

	var act_flow := HFlowContainer.new()
	act_flow.add_theme_constant_override("h_separation", 4)
	act_flow.add_theme_constant_override("v_separation", 4)
	v1.add_child(act_flow)

	if sp_id != "human":
		var bound := bool(metrics.get("racial_skill_bound", false))
		var bb := _mk_btn(ui_theme, act_flow, "Racial Skill Bound" if bound else "Bind Racial Skill to [1]-[8]", not bound, sim, "bind_racial_skill", 0, "", on_done)
		bb.disabled = bound

	match sp_id:
		"spirit_beast":
			var lin_lbl := str(metrics.get("yao_lineage_label", "Unawakened Cub"))
			var lin_id := str(metrics.get("yao_lineage", "unawakened"))
			var tr_ok := bool(metrics.get("huaxing_cleared", false))
			var il: Label = ui_theme.make_label(10)
			il.text = "Bloodline: %s  ·  Huaxing Tribulation: %s" % [lin_lbl, "CONQUERED (Free Shift)" if tr_ok else "Unattempted"]
			il.add_theme_color_override("font_color", Color.html("#f2da8c"))
			v1.add_child(il)
			var hf := bool(metrics.get("human_form", false))
			_mk_btn(ui_theme, act_flow, "Release Huaxing -> Feral" if hf else "Shift Huaxing Human Form", true, sim, "toggle_form", 0, "", on_done)
			if not tr_ok:
				_mk_btn(ui_theme, act_flow, "Face Huaxing Tribulation", true, sim, "huaxing_tribulation", 0, "", on_done)
			_mk_btn(ui_theme, act_flow, "Parley Wild Beasts", false, sim, "parley_beasts", 0, "", on_done)
			var lflow := HFlowContainer.new()
			lflow.add_theme_constant_override("h_separation", 4)
			lflow.add_theme_constant_override("v_separation", 3)
			v1.add_child(lflow)
			for lp in [
				["nine_tail_fox", "Nine-Tail Fox"],
				["flood_dragon", "Flood Dragon"],
				["spirit_ape", "Spirit Ape"],
				["jade_crane", "Jade Crane"],
				["white_tiger", "White Tiger"],
				["void_serpent", "Void Serpent"],
			]:
				_mk_btn(ui_theme, lflow, str(lp[1]), lin_id == str(lp[0]), sim, "yao_lineage", 0, str(lp[0]), on_done)
		"plant_spirit":
			var inc := int(metrics.get("shrine_incense", 0))
			var next_c: Variant = metrics.get("plant_ring_next_cost", null)
			var pl: Label = ui_theme.make_label(10)
			pl.text = "Ring: %s  ·  Shrine Incense: %d  ·  Seed-Clone: %s" % [
				str(metrics.get("plant_ring", "Sapling")), inc,
				"ANCHORED" if bool(metrics.get("has_seed_clone", false)) else "None",
			]
			pl.add_theme_color_override("font_color", Color.html("#8ee8c8"))
			v1.add_child(pl)
			var rt := bool(metrics.get("rooted", false))
			_mk_btn(ui_theme, act_flow, "Uproot / Shift" if rt else "Root into Soil (2x Herbs)", true, sim, "toggle_form", 0, "", on_done)
			_mk_btn(ui_theme, act_flow, "Claim Shrine (+Incense)", not bool(metrics.get("shrine_claimed", false)), sim, "claim_shrine", 0, "", on_done)
			if next_c != null:
				_mk_btn(ui_theme, act_flow, "Grow Wood Ring (%dc Incense)" % int(next_c), inc >= int(next_c), sim, "ascend_ring", 0, "", on_done)
			_mk_btn(ui_theme, act_flow, "Plant Seed-Clone (15)", false, sim, "plant_seed", 0, "", on_done)
			if bool(metrics.get("has_seed_clone", false)):
				_mk_btn(ui_theme, act_flow, "Revive from Seed", true, sim, "seed_revive", 0, "", on_done)
			_mk_btn(ui_theme, act_flow, "Vine-Snare (5 Qi)", false, sim, "vine_snare", 0, "", on_done)
			_mk_btn(ui_theme, act_flow, "Spore-Cloud (5 Qi)", false, sim, "spore_cloud", 0, "", on_done)
		"sword_spirit":
			var bi := int(metrics.get("blade_integrity", 100))
			var btier := int(metrics.get("blade_tier", 1))
			var bar: ProgressBar = ui_theme.make_bar(Color.html("#58d2ec"), 8, "jade")
			bar.max_value = 100.0
			bar.value = float(bi)
			v1.add_child(bar)
			var runes: Array = metrics.get("blade_inscriptions", [])
			var ml: Label = ui_theme.make_label(10)
			ml.text = "Living Blade Tier %d/9  ·  Integrity: %d%%  ·  Metal: %d  ·  Runes: %s" % [
				btier, bi, int(metrics.get("metal_absorbed", 0)),
				", ".join(runes) if not runes.is_empty() else "None",
			]
			v1.add_child(ml)
			_mk_btn(ui_theme, act_flow, "Self-Quench Tier+1 (20 Metal)", int(metrics.get("metal_absorbed", 0)) >= 20, sim, "self_quench", 0, "", on_done)
			_mk_btn(ui_theme, act_flow, "Thousand-Sword Clones (10 Qi)", false, sim, "sword_clones", 0, "", on_done)
			_mk_btn(ui_theme, act_flow, "Sign Mohist Accord", false, sim, "sign_mohist_accord", 0, "", on_done)
			_mk_btn(ui_theme, act_flow, "Bolt into Automaton", false, sim, "bolt_into_automaton", 0, "", on_done)
			if bool(metrics.get("has_wielder", false)):
				var rw := bool(metrics.get("riding_wielder", false))
				_mk_btn(ui_theme, act_flow, "Detach Solo Flight" if rw else "Ride Wielder Grip", true, sim, "toggle_form", 0, "", on_done)
				_mk_btn(ui_theme, act_flow, "Whisper Sword-Dao (3 Qi)", false, sim, "whisper_wielder", 0, "", on_done)
			for rn in [["thunder_edge", "Thunder Edge"], ["soul_drink", "Soul Drink"], ["armor_rend", "Armor Rend"], ["frost_gleam", "Frost Gleam"]]:
				var has_r := runes.has(str(rn[0]))
				var rb := _mk_btn(ui_theme, act_flow, "Etch " + str(rn[1]), false, sim, "carve_rune", 0, str(rn[0]), on_done)
				rb.disabled = has_r or runes.size() >= 3
			for mi in d.get("metal_items", []):
				if mi is Dictionary:
					_mk_btn(ui_theme, act_flow, "Devour %s" % str(mi.get("name", "Ore")), false, sim, "devour_metal", int(mi.get("sid", 0)), "", on_done)
		"yin_ghost":
			var shp := int(metrics.get("stitched_hp", 0))
			var bq := int(metrics.get("blood_qi", 0))
			var jnext: Variant = metrics.get("jiangshi_next_cost", null)
			var sbar: ProgressBar = ui_theme.make_bar(Color.html("#a87bf5"), 8, "jade")
			sbar.max_value = 24.0
			sbar.value = float(shp)
			v1.add_child(sbar)
			var sl: Label = ui_theme.make_label(10)
			sl.text = "Rank: %s  ·  Blood-Qi: %d  ·  Stitched HP: +%d/24  ·  Thralls: %d/2" % [
				str(metrics.get("jiangshi_rank", "White-Hair Jiangshi")), bq, shp, int(metrics.get("thralls_count", 0)),
			]
			v1.add_child(sl)
			var has_c := bool(d.get("has_nearby_corpse", false))
			_mk_btn(ui_theme, act_flow, "Drink Blood-Qi (+25)", has_c, sim, "feed_blood", 0, "", on_done)
			_mk_btn(ui_theme, act_flow, "Stitch Corpse (+3 Max)", has_c, sim, "stitch_nearby", 0, "", on_done)
			_mk_btn(ui_theme, act_flow, "Raise Corpse-Thrall", has_c, sim, "raise_thrall", 0, "", on_done)
			if jnext != null:
				_mk_btn(ui_theme, act_flow, "Evolve Rank (%d BQ)" % int(jnext), bq >= int(jnext), sim, "evolve_jiangshi", 0, "", on_done)
			for pair in [["n", "Phase N"], ["s", "Phase S"], ["w", "Phase W"], ["e", "Phase E"]]:
				_mk_btn(ui_theme, act_flow, str(pair[1]), false, sim, "phase_step", 0, str(pair[0]), on_done)
		"bronze_automaton":
			var fuel := int(metrics.get("furnace_fuel", 0))
			var mods: Array = metrics.get("automaton_modules", [])
			var oc := int(metrics.get("overclock_turns", 0))
			var fbar: ProgressBar = ui_theme.make_bar(Color.html("#e6a84c"), 8, "jade")
			fbar.max_value = 120.0
			fbar.value = minf(120.0, float(fuel))
			v1.add_child(fbar)
			var fl: Label = ui_theme.make_label(10)
			fl.text = "Furnace Fuel: %d  ·  Arms: %d/6  ·  Modules: %d/4%s" % [
				fuel, int(metrics.get("arms_count", 4)), mods.size(),
				("  [OVERCLOCK %dt]" % oc) if oc > 0 else "",
			]
			v1.add_child(fl)
			_mk_btn(ui_theme, act_flow, "Stoke Pouch (1 Stone)", true, sim, "stoke_pouch", 0, "", on_done)
			_mk_btn(ui_theme, act_flow, "Repair Chassis (Ore)", false, sim, "repair_ore", 0, "", on_done)
			if mods.has("steam_overclock"):
				_mk_btn(ui_theme, act_flow, "Steam Overclock (12 Fuel)", fuel >= 12, sim, "overclock", 0, "", on_done)
			if mods.has("chest_spirit_cannon"):
				_mk_btn(ui_theme, act_flow, "Fire Chest Cannon (8 Fuel)", fuel >= 8, sim, "chest_cannon", 0, "", on_done)
			var mflow := HFlowContainer.new()
			mflow.add_theme_constant_override("h_separation", 4)
			mflow.add_theme_constant_override("v_separation", 3)
			v1.add_child(mflow)
			for mp in [
				["rune_plating", "+Rune Plating"],
				["chest_spirit_cannon", "+Chest Cannon"],
				["formation_ward_core", "+Ward Core"],
				["steam_overclock", "+Steam Overclock"],
			]:
				var has_m := mods.has(str(mp[0]))
				var mb := _mk_btn(ui_theme, mflow, str(mp[1]) + (" [ON]" if has_m else " (20 Fuel)"), has_m, sim, "install_module", 0, str(mp[0]), on_done)
				mb.disabled = has_m
			for fi in d.get("fuel_items", []):
				if fi is Dictionary:
					_mk_btn(ui_theme, act_flow, "Burn %s" % str(fi.get("name", "Fuel")), false, sim, "stoke_item", int(fi.get("sid", 0)), "", on_done)
		"heart_demon":
			var riding := bool(metrics.get("xinmo_riding_host", false))
			var seized := bool(metrics.get("xinmo_seized_body", false))
			var in_ms := bool(metrics.get("xinmo_in_mind_sea", false))
			var hname := str(metrics.get("xinmo_host_name", ""))
			var hrealm := str(metrics.get("xinmo_host_realm", ""))
			var ero := int(metrics.get("xinmo_erosion", 0))
			var masq := int(metrics.get("xinmo_masquerade", 0))
			var obs := int(metrics.get("xinmo_host_obsession", 0))
			var claimed := int(metrics.get("xinmo_vessels_claimed", 0))
			var impulse := str(metrics.get("xinmo_impulse", "observe"))
			var seeds: Array = metrics.get("xinmo_seeded_hosts", [])
			var vessels: Array = metrics.get("xinmo_nearby_vessels", [])
			var state_tag := "RIDING INSIDE HOST" if riding else ("WEARING STOLEN VESSEL" if seized else "UNBOUND SHADE")
			var banner_l: Label = ui_theme.make_label(10)
			banner_l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			banner_l.text = "[%s]  Host: %s (%s)  ·  Obsession %d%%  ·  Claimed: %d" % [
				state_tag,
				hname if hname != "" else "None",
				hrealm if hrealm != "" else "Mortal",
				obs,
				claimed,
			]
			banner_l.add_theme_color_override("font_color", Color.html("#ff96ab"))
			v1.add_child(banner_l)
			var bars_row := HBoxContainer.new()
			bars_row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			bars_row.add_theme_constant_override("separation", 8)
			var ero_box := VBoxContainer.new()
			ero_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			var ero_lbl: Label = ui_theme.make_label(10)
			ero_lbl.text = "Mind-Sea Erosion: %d%%" % ero
			ero_box.add_child(ero_lbl)
			var ebar: ProgressBar = ui_theme.make_bar(Color.html("#e85d75"), 8, "jade")
			ebar.max_value = 100.0
			ebar.value = float(ero)
			ero_box.add_child(ebar)
			bars_row.add_child(ero_box)
			var masq_box := VBoxContainer.new()
			masq_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			var masq_lbl: Label = ui_theme.make_label(10)
			masq_lbl.text = "Social Masquerade: %d%%" % masq
			masq_box.add_child(masq_lbl)
			var mbar: ProgressBar = ui_theme.make_bar(Color.html("#8ee8c8") if masq >= 35 else Color.html("#ff7b6b"), 8, "jade")
			mbar.max_value = 100.0
			mbar.value = float(masq)
			masq_box.add_child(mbar)
			bars_row.add_child(masq_box)
			v1.add_child(bars_row)
			if riding:
				_mk_btn(ui_theme, act_flow, "Detach Shadow", false, sim, "detach_host", 0, "", on_done)
			else:
				_mk_btn(ui_theme, act_flow, "Slip Inside Nearest Host", true, sim, "anchor_host", 0, "", on_done)
			_mk_btn(ui_theme, act_flow, "Whisper Temptation (+Erosion)", hname != "", sim, "tempt_host", 0, "", on_done)
			_mk_btn(ui_theme, act_flow, "Conquer Vessel" if in_ms else "Enter Mind-Sea Duel", in_ms or ero >= 85, sim, "conquer_mind_sea" if in_ms else "enter_mind_sea", 0, "", on_done)
			_mk_btn(ui_theme, act_flow, "Maintain Masquerade", seized and masq < 80, sim, "maintain_masquerade", 0, "", on_done)
			_mk_btn(ui_theme, act_flow, "Mass Whisper Aura (8 Qi)", false, sim, "mass_whisper", 0, "", on_done)
			if riding:
				var imp_hdr: Label = ui_theme.make_label(10)
				imp_hdr.text = "Host Daily Impulse (steers NPC schedule & weakens Natal Soul):"
				imp_hdr.add_theme_color_override("font_color", Color.html("#e6c36a"))
				v1.add_child(imp_hdr)
				var imp_flow := HFlowContainer.new()
				imp_flow.add_theme_constant_override("h_separation", 4)
				imp_flow.add_theme_constant_override("v_separation", 3)
				v1.add_child(imp_flow)
				for ipair in [
					["observe", "Observe"],
					["provoke_rival", "Provoke Wrath"],
					["seek_solitude", "Seek Solitude"],
					["hoard_greed", "Feed Greed"],
				]:
					_mk_btn(ui_theme, imp_flow, str(ipair[1]), impulse == str(ipair[0]), sim, "set_impulse", 0, str(ipair[0]), on_done)
			var nv_hdr: Label = ui_theme.make_label(10)
			nv_hdr.text = "Nearby Living Vessels (%d)" % vessels.size()
			nv_hdr.add_theme_color_override("font_color", Color.html("#e6c36a"))
			v1.add_child(nv_hdr)
			if vessels.is_empty():
				var no_v: Label = ui_theme.make_label(10)
				no_v.text = "Visit a settlement or sect to find living mortal vessels."
				no_v.add_theme_color_override("font_color", Color.html("#9ab0b8"))
				v1.add_child(no_v)
			for vv in vessels:
				if vv is Dictionary:
					var vsid := int(vv.get("sid", 0))
					var is_h := bool(vv.get("is_host", false))
					var is_s := bool(vv.get("is_seeded", false))
					var vrow := HBoxContainer.new()
					vrow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
					vrow.add_theme_constant_override("separation", 5)
					var vl: Label = ui_theme.make_label(10)
					vl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
					vl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
					vl.text = "%s (%s)%s%s" % [
						str(vv.get("name", "Wayfarer")),
						str(vv.get("realm", "Mortal")),
						" [HOST]" if is_h else "",
						" [SEED]" if is_s else "",
					]
					vrow.add_child(vl)
					_mk_btn(ui_theme, vrow, "Riding" if (is_h and riding) else "Slip Inside", is_h and riding, sim, "anchor_host_sid", vsid, "", on_done)
					var sbtn := _mk_btn(ui_theme, vrow, "Seeded" if is_s else "Plant Seed", false, sim, "plant_seed_sid", vsid, "", on_done)
					sbtn.disabled = is_s or seeds.size() >= 5
					v1.add_child(vrow)
			var sd_hdr: Label = ui_theme.make_label(10)
			sd_hdr.text = "Planted Demon-Seeds (%d/5 · Death Escape & Body-Hop)" % seeds.size()
			sd_hdr.add_theme_color_override("font_color", Color.html("#8ee8c8"))
			v1.add_child(sd_hdr)
			if seeds.is_empty():
				var no_s: Label = ui_theme.make_label(10)
				no_s.text = "No dormant Demon-Seeds planted yet. Seed living NPCs to body-hop or cheat death."
				no_s.add_theme_color_override("font_color", Color.html("#9ab0b8"))
				v1.add_child(no_s)
			for sv in seeds:
				if sv is Dictionary:
					var ssid := int(sv.get("sid", 0))
					var srow := HBoxContainer.new()
					srow.size_flags_horizontal = Control.SIZE_EXPAND_FILL
					srow.add_theme_constant_override("separation", 5)
					var sl: Label = ui_theme.make_label(10)
					sl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
					sl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
					sl.text = "%s (%s) · Ripeness %d%% · %s" % [
						str(sv.get("name", "Vessel")),
						str(sv.get("realm", "Mortal")),
						int(sv.get("ripeness", 0)),
						str(sv.get("site_name", "Jianghu")),
					]
					srow.add_child(sl)
					_mk_btn(ui_theme, srow, "Body-Hop", int(sv.get("ripeness", 0)) >= 60, sim, "body_hop_sid", ssid, "", on_done)
					v1.add_child(srow)
	parent.add_child(c1)

	# Card 2: Hidden Non-Human Enclaves (5 World Sanctuaries)
	var c2: PanelContainer = ui_theme.make_card("jade", 8, 6)
	c2.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var v2 := VBoxContainer.new()
	v2.add_theme_constant_override("separation", 4)
	c2.add_child(v2)
	var h2: Label = ui_theme.make_label(12)
	h2.text = "Hidden Non-Human Enclaves (5 Sanctuaries)"
	h2.add_theme_color_override("font_color", Color.html("#e6c36a"))
	v2.add_child(h2)
	for ev in d.get("enclaves", []):
		if ev is Dictionary:
			var eid := str(ev.get("id", ""))
			var disc := bool(ev.get("discovered", false))
			var cost := int(ev.get("chart_cost", 25))
			var erow := HBoxContainer.new()
			erow.add_theme_constant_override("separation", 6)
			var el: Label = ui_theme.make_label(10)
			el.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			var loc := ("[%d,%d]" % [int(ev.get("x", 0)), int(ev.get("y", 0))]) if disc else "Hidden in Fog"
			el.text = "%s (%s) · %s · Rep %d" % [str(ev.get("name", "")), str(ev.get("species_label", "")), loc, int(ev.get("rep", 0))]
			erow.add_child(el)
			if not disc and cost == 0:
				_mk_btn(ui_theme, erow, "Sense Kinship", true, sim, "chart_enclave", 0, eid, on_done)
			v2.add_child(erow)
	parent.add_child(c2)

	# Card 3: Non-Human Allies & Revealed Disguised Kin
	var c3: PanelContainer = ui_theme.make_card("jade", 8, 6)
	c3.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var v3 := VBoxContainer.new()
	v3.add_theme_constant_override("separation", 4)
	c3.add_child(v3)
	var h3: Label = ui_theme.make_label(12)
	h3.text = "Non-Human Allies & Revealed Kin"
	h3.add_theme_color_override("font_color", Color.html("#8ee8c8"))
	v3.add_child(h3)
	var allies: Array = d.get("non_human_allies", [])
	var rev_npcs: Array = d.get("revealed_npcs", [])
	if allies.is_empty() and rev_npcs.is_empty():
		var empty_l: Label = ui_theme.make_label(10)
		empty_l.text = "Visit a non-human enclave or use Probe True Form (Divine Sense) on town NPCs to uncover hidden kin."
		empty_l.add_theme_color_override("font_color", Color.html("#9ab0b8"))
		v3.add_child(empty_l)
	for av in allies:
		if av is Dictionary:
			var al: Label = ui_theme.make_label(10)
			al.text = "★ %s · %s [%s · %s]" % [
				str(av.get("name", "")),
				str(av.get("species_label", "")),
				str(av.get("role", "Ally")),
				"Veiled" if bool(av.get("disguised", true)) else "Undisguised",
			]
			al.add_theme_color_override("font_color", Color.html("#8ee8c8"))
			v3.add_child(al)
	for rv in rev_npcs:
		if rv is Dictionary:
			var rsid := int(rv.get("sid", 0))
			var rrow := HBoxContainer.new()
			rrow.add_theme_constant_override("separation", 6)
			var rl: Label = ui_theme.make_label(10)
			rl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			rl.text = "%s (%s)%s" % [
				str(rv.get("name", "")),
				str(rv.get("species_label", "")),
				" · Secret Kept" if bool(rv.get("secret_kept", false)) else "",
			]
			rrow.add_child(rl)
			_mk_btn(ui_theme, rrow, "Recruit Ally", true, sim, "recruit_npc", rsid, "", on_done)
			v3.add_child(rrow)
	parent.add_child(c3)
