extends Control
class_name TradeStudioUI
## Adaptive Split-Pane Merchant Trade, Batch Cart, Live Haggle & 3-Round Auction Studio (v0.5.20).
## Desktop (>= 1040x520): Full 3-column layout (Vendor | Cart & Compact Haggle | Pack).
## Mobile / Compact (800x360, touch, or Full Cart toggle): Spacious 2-column switcher where the
## Cart Basket gets full vertical height with zero Haggle-box squeezing!

signal action_performed(res: Dictionary)
signal closed()

var ui_theme
var sim: XianluSim
var top_safe_margin: float = 0.0
var panel: Panel
var title_lbl: Label
var vendor_portrait: TextureRect
var _portrait_cache: Array = []
var sub_badge_lbl: Label
var pouch_lbl: Label
var layout_toggle_btn: Button
var mode_shop_btn: Button
var mode_auc_btn: Button
var feedback_panel: PanelContainer
var feedback_lbl: Label

# Compact / Mobile 2-column sub-view switcher (0=Stall, 1=Pack, 2=Cart & Haggle)
var compact_switch_row: HBoxContainer
var cmp_btn_buy: Button
var cmp_btn_sell: Button
var cmp_btn_cart: Button

var shop_split: HBoxContainer
var col_vendor: PanelContainer
var col_cart: PanelContainer
var col_pack: PanelContainer
var col_haggle_side: PanelContainer

var vendor_filter_row: HFlowContainer
var vendor_scroll: ScrollContainer
var vendor_vbox: VBoxContainer
var pack_filter_row: HFlowContainer
var pack_scroll: ScrollContainer
var pack_vbox: VBoxContainer
var cart_hdr_lbl: Label
var cart_scroll: ScrollContainer
var cart_vbox: VBoxContainer
var cart_inline_haggle: VBoxContainer
var cart_footer_box: VBoxContainer

var haggle_side_vbox: VBoxContainer
var auc_split: HBoxContainer
var auc_left_vbox: VBoxContainer
var auc_right_vbox: VBoxContainer

var vendor_sid: int = 0
var active_mode: String = "shop"  # "shop" | "auction"
var compact_view: int = 0  # 0=Stall+Cart, 1=Pack+Cart, 2=Full Cart+Haggle
var force_compact_cart: bool = false
var is_touch_mode: bool = false
var vendor_cat: String = "all"
var pack_cat: String = "all"

# group_key -> Array[int] of queued item StableIds
var buy_cart: Dictionary = {}
var sell_cart: Dictionary = {}
var _last_data: Dictionary = {}
var _dragging := false
var _drag_offset := Vector2.ZERO
var _custom_pos := Vector2(-1.0, -1.0)
var _vendor_cat_btns: Dictionary = {}
var _pack_cat_btns: Dictionary = {}
var _last_portrait_sid: int = -1


func setup(p_theme, p_sim: XianluSim) -> void:
	ui_theme = p_theme
	sim = p_sim
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)
	z_index = 42
	visible = false
	_build_ui()


func _build_ui() -> void:
	panel = ui_theme.make_fixed_panel(10, true)
	panel.mouse_filter = Control.MOUSE_FILTER_STOP
	panel.clip_contents = true
	add_child(panel)

	var root := VBoxContainer.new()
	root.anchor_left = 0.0
	root.anchor_top = 0.0
	root.anchor_right = 1.0
	root.anchor_bottom = 1.0
	root.offset_left = 8.0
	root.offset_top = 8.0
	root.offset_right = -8.0
	root.offset_bottom = -8.0
	root.add_theme_constant_override("separation", 5)
	panel.add_child(root)

	# Header
	var hdr := HBoxContainer.new()
	hdr.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	hdr.add_theme_constant_override("separation", 6)
	hdr.mouse_filter = Control.MOUSE_FILTER_STOP
	hdr.gui_input.connect(_on_hdr_input)
	root.add_child(hdr)

	vendor_portrait = TextureRect.new()
	vendor_portrait.custom_minimum_size = Vector2(36, 36)
	vendor_portrait.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	vendor_portrait.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	vendor_portrait.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	vendor_portrait.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	vendor_portrait.mouse_filter = Control.MOUSE_FILTER_IGNORE
	hdr.add_child(vendor_portrait)

	var title_col := VBoxContainer.new()
	title_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_col.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	title_col.add_theme_constant_override("separation", 0)
	title_col.mouse_filter = Control.MOUSE_FILTER_IGNORE
	hdr.add_child(title_col)

	title_lbl = ui_theme.make_label(13)
	title_lbl.text = ui_theme.with_drag_grip("Trade & Bargaining Studio")
	title_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	title_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	title_lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	title_lbl.add_theme_color_override("font_color", Color.html("#e6c36a"))
	title_col.add_child(title_lbl)

	sub_badge_lbl = ui_theme.make_label(10)
	sub_badge_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	sub_badge_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	sub_badge_lbl.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	sub_badge_lbl.add_theme_color_override("font_color", Color.html("#a9c0c9"))
	title_col.add_child(sub_badge_lbl)

	pouch_lbl = ui_theme.make_label(11)
	pouch_lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	pouch_lbl.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	pouch_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	pouch_lbl.add_theme_color_override("font_color", Color.html("#e6c36a"))
	hdr.add_child(pouch_lbl)

	mode_shop_btn = ui_theme.make_button("Cart Shop", 10, true, "lacquer")
	mode_shop_btn.focus_mode = Control.FOCUS_NONE
	mode_shop_btn.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	mode_shop_btn.pressed.connect(func() -> void:
		active_mode = "shop"
		_set_feedback("Queue items from Stall Stock or Your Pack to haggle and settle as one net batch.")
		refresh()
	)
	hdr.add_child(mode_shop_btn)

	mode_auc_btn = ui_theme.make_button("Auction", 10, false, "lacquer")
	mode_auc_btn.focus_mode = Control.FOCUS_NONE
	mode_auc_btn.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	mode_auc_btn.pressed.connect(func() -> void:
		active_mode = "auction"
		_set_feedback("Bid on rare black-market lots, unleash Weiya to fold rivals, or consign unlocked items.")
		refresh()
	)
	hdr.add_child(mode_auc_btn)

	layout_toggle_btn = ui_theme.make_button("⇄ Full Cart", 10, false, "lacquer")
	layout_toggle_btn.focus_mode = Control.FOCUS_NONE
	layout_toggle_btn.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	layout_toggle_btn.pressed.connect(func() -> void:
		force_compact_cart = not force_compact_cart
		if force_compact_cart:
			compact_view = 2
		refresh()
	)
	hdr.add_child(layout_toggle_btn)

	var close_btn: Button = ui_theme.make_button("✕", 11, false, "lacquer")
	close_btn.focus_mode = Control.FOCUS_NONE
	close_btn.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	close_btn.custom_minimum_size = Vector2(30, 26)
	close_btn.pressed.connect(close_panel)
	hdr.add_child(close_btn)

	# Inline feedback bar
	feedback_panel = ui_theme.make_card("lacquer", 6, 4)
	root.add_child(feedback_panel)
	feedback_lbl = ui_theme.make_label(10)
	feedback_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	feedback_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	feedback_lbl.text = "Queue items from Stall Stock or Your Pack to haggle and settle as one net batch."
	feedback_lbl.add_theme_color_override("font_color", Color.html("#8ee8c8"))
	feedback_panel.add_child(feedback_lbl)

	# Mobile / Compact sub-view switcher (keeps cart tall & spacious on 800x360!)
	compact_switch_row = HBoxContainer.new()
	compact_switch_row.add_theme_constant_override("separation", 4)
	compact_switch_row.visible = false
	root.add_child(compact_switch_row)
	cmp_btn_buy = ui_theme.make_button("1. Stall Stock", 11, true, "lacquer")
	cmp_btn_buy.focus_mode = Control.FOCUS_NONE
	cmp_btn_buy.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cmp_btn_buy.pressed.connect(func() -> void:
		compact_view = 0
		_render_all()
	)
	compact_switch_row.add_child(cmp_btn_buy)
	cmp_btn_sell = ui_theme.make_button("2. Your Pack", 11, false, "lacquer")
	cmp_btn_sell.focus_mode = Control.FOCUS_NONE
	cmp_btn_sell.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cmp_btn_sell.pressed.connect(func() -> void:
		compact_view = 1
		_render_all()
	)
	compact_switch_row.add_child(cmp_btn_sell)
	cmp_btn_cart = ui_theme.make_button("3. Cart & Haggle (0)", 11, false, "lacquer")
	cmp_btn_cart.focus_mode = Control.FOCUS_NONE
	cmp_btn_cart.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cmp_btn_cart.pressed.connect(func() -> void:
		compact_view = 2
		_render_all()
	)
	compact_switch_row.add_child(cmp_btn_cart)

	# Shop Split Body
	shop_split = HBoxContainer.new()
	shop_split.size_flags_vertical = Control.SIZE_EXPAND_FILL
	shop_split.add_theme_constant_override("separation", 6)
	root.add_child(shop_split)

	# Column 1: Vendor Stall Stock
	col_vendor = ui_theme.make_card("lacquer", 8, 6)
	col_vendor.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	col_vendor.size_flags_vertical = Control.SIZE_EXPAND_FILL
	col_vendor.size_flags_stretch_ratio = 1.15
	col_vendor.clip_contents = true
	shop_split.add_child(col_vendor)
	var vv := VBoxContainer.new()
	vv.add_theme_constant_override("separation", 4)
	vv.size_flags_vertical = Control.SIZE_EXPAND_FILL
	col_vendor.add_child(vv)
	var vh: Label = ui_theme.make_label(10)
	vh.text = "VENDOR STALL STOCK"
	vh.add_theme_color_override("font_color", Color.html("#e6c36a"))
	vv.add_child(vh)
	vendor_filter_row = HFlowContainer.new()
	vendor_filter_row.add_theme_constant_override("h_separation", 3)
	vendor_filter_row.add_theme_constant_override("v_separation", 2)
	vv.add_child(vendor_filter_row)
	for vc in [["all", "All"], ["pills", "Pills"], ["gear", "Gear"], ["manuals", "Manuals"], ["mats", "Mats"]]:
		var vcid: String = str(vc[0])
		var vb: Button = ui_theme.make_button(str(vc[1]), 9, vcid == "all", "lacquer")
		vb.focus_mode = Control.FOCUS_NONE
		vb.pressed.connect(func() -> void:
			vendor_cat = vcid
			_render_all()
		)
		vendor_filter_row.add_child(vb)
		_vendor_cat_btns[vcid] = vb
	vendor_scroll = ScrollContainer.new()
	vendor_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	vendor_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(vendor_scroll)
	vv.add_child(vendor_scroll)
	vendor_vbox = VBoxContainer.new()
	vendor_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	vendor_vbox.add_theme_constant_override("separation", 3)
	vendor_scroll.add_child(vendor_vbox)

	# Column 2: Cart Basket (full-height in mobile/compact; includes compact haggle on wide desktop)
	col_cart = ui_theme.make_card("lacquer", 8, 6)
	col_cart.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	col_cart.size_flags_vertical = Control.SIZE_EXPAND_FILL
	col_cart.size_flags_stretch_ratio = 1.0
	col_cart.clip_contents = true
	shop_split.add_child(col_cart)
	var cv := VBoxContainer.new()
	cv.add_theme_constant_override("separation", 4)
	cv.size_flags_vertical = Control.SIZE_EXPAND_FILL
	col_cart.add_child(cv)
	var ch_row := HBoxContainer.new()
	cv.add_child(ch_row)
	cart_hdr_lbl = ui_theme.make_label(10)
	cart_hdr_lbl.text = "TRADE CART (0)"
	cart_hdr_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cart_hdr_lbl.add_theme_color_override("font_color", Color.html("#e6c36a"))
	ch_row.add_child(cart_hdr_lbl)
	var clr_btn: Button = ui_theme.make_button("Clear", 9, false, "lacquer")
	clr_btn.focus_mode = Control.FOCUS_NONE
	clr_btn.pressed.connect(func() -> void:
		buy_cart.clear()
		sell_cart.clear()
		_render_all()
	)
	ch_row.add_child(clr_btn)

	cart_scroll = ScrollContainer.new()
	cart_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	cart_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(cart_scroll)
	cv.add_child(cart_scroll)
	cart_vbox = VBoxContainer.new()
	cart_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cart_vbox.add_theme_constant_override("separation", 3)
	cart_scroll.add_child(cart_vbox)

	cart_inline_haggle = VBoxContainer.new()
	cart_inline_haggle.add_theme_constant_override("separation", 3)
	cv.add_child(cart_inline_haggle)

	cart_footer_box = VBoxContainer.new()
	cart_footer_box.add_theme_constant_override("separation", 3)
	cv.add_child(cart_footer_box)

	# Column 3 (Desktop): Your Pack & Spatial Rings
	col_pack = ui_theme.make_panel(6, false)
	col_pack.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	col_pack.size_flags_vertical = Control.SIZE_EXPAND_FILL
	col_pack.size_flags_stretch_ratio = 1.15
	col_pack.clip_contents = true
	shop_split.add_child(col_pack)
	var pv := VBoxContainer.new()
	pv.add_theme_constant_override("separation", 4)
	pv.size_flags_vertical = Control.SIZE_EXPAND_FILL
	col_pack.add_child(pv)
	var ph: Label = ui_theme.make_label(10)
	ph.text = "YOUR PACK & LOCKED ITEMS"
	ph.add_theme_color_override("font_color", Color.html("#59c9a5"))
	pv.add_child(ph)
	pack_filter_row = HFlowContainer.new()
	pack_filter_row.add_theme_constant_override("h_separation", 3)
	pack_filter_row.add_theme_constant_override("v_separation", 2)
	pv.add_child(pack_filter_row)
	for pc in [["all", "All"], ["unlocked", "Sellable"], ["gear", "Gear"], ["mats", "Mats"]]:
		var pcid: String = str(pc[0])
		var pb: Button = ui_theme.make_button(str(pc[1]), 9, pcid == "all", "lacquer")
		pb.focus_mode = Control.FOCUS_NONE
		pb.pressed.connect(func() -> void:
			pack_cat = pcid
			_render_all()
		)
		pack_filter_row.add_child(pb)
		_pack_cat_btns[pcid] = pb
	pack_scroll = ScrollContainer.new()
	pack_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	pack_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(pack_scroll)
	pv.add_child(pack_scroll)
	pack_vbox = VBoxContainer.new()
	pack_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	pack_vbox.add_theme_constant_override("separation", 3)
	pack_scroll.add_child(pack_vbox)

	# Column 4 (Compact View 2): Dedicated Spacious Haggle & Checkout Card beside Full-Height Cart!
	col_haggle_side = ui_theme.make_panel(6, true)
	col_haggle_side.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	col_haggle_side.size_flags_vertical = Control.SIZE_EXPAND_FILL
	col_haggle_side.size_flags_stretch_ratio = 0.72
	col_haggle_side.visible = false
	shop_split.add_child(col_haggle_side)
	var hs_scroll := ScrollContainer.new()
	hs_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	hs_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(hs_scroll)
	col_haggle_side.add_child(hs_scroll)
	haggle_side_vbox = VBoxContainer.new()
	haggle_side_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	haggle_side_vbox.add_theme_constant_override("separation", 5)
	hs_scroll.add_child(haggle_side_vbox)

	# Auction Split Body
	auc_split = HBoxContainer.new()
	auc_split.size_flags_vertical = Control.SIZE_EXPAND_FILL
	auc_split.add_theme_constant_override("separation", 8)
	auc_split.visible = false
	root.add_child(auc_split)

	var al_pan: PanelContainer = ui_theme.make_panel(8, true)
	al_pan.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	al_pan.size_flags_vertical = Control.SIZE_EXPAND_FILL
	al_pan.size_flags_stretch_ratio = 1.05
	auc_split.add_child(al_pan)
	var al_scr := ScrollContainer.new()
	al_scr.size_flags_vertical = Control.SIZE_EXPAND_FILL
	al_scr.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(al_scr)
	al_pan.add_child(al_scr)
	auc_left_vbox = VBoxContainer.new()
	auc_left_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	auc_left_vbox.add_theme_constant_override("separation", 5)
	al_scr.add_child(auc_left_vbox)

	var ar_pan: PanelContainer = ui_theme.make_panel(8, false)
	ar_pan.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	ar_pan.size_flags_vertical = Control.SIZE_EXPAND_FILL
	ar_pan.size_flags_stretch_ratio = 0.95
	auc_split.add_child(ar_pan)
	var ar_scr := ScrollContainer.new()
	ar_scr.size_flags_vertical = Control.SIZE_EXPAND_FILL
	ar_scr.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	ui_theme.configure_touch_scroll(ar_scr)
	ar_pan.add_child(ar_scr)
	auc_right_vbox = VBoxContainer.new()
	auc_right_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	auc_right_vbox.add_theme_constant_override("separation", 4)
	ar_scr.add_child(auc_right_vbox)

	apply_layout()


func open_for_vendor(p_vendor_sid: int, tab: String = "shop") -> void:
	vendor_sid = p_vendor_sid
	active_mode = "auction" if tab == "auction" else "shop"
	if tab == "auction":
		_set_feedback("Bid on rare black-market lots, unleash Weiya to fold rivals, or consign unlocked items.")
	else:
		_set_feedback("Queue items from Stall Stock or Your Pack to haggle and settle as one net batch.")
	if tab == "cart":
		compact_view = 2
	elif active_mode == "shop" and _is_compact_layout():
		compact_view = 0
	buy_cart.clear()
	sell_cart.clear()
	_last_portrait_sid = -1
	visible = true
	panel.move_to_front()
	apply_layout()
	refresh()


func close_panel() -> void:
	visible = false
	closed.emit()


func _is_compact_layout() -> bool:
	var vp := get_viewport().get_visible_rect().size
	return force_compact_cart or is_touch_mode or vp.x < 1040.0 or vp.y < 520.0


func apply_layout() -> void:
	if panel == null:
		return
	var vp := get_viewport().get_visible_rect().size
	var avail_h := maxf(180.0, vp.y - top_safe_margin - 10.0)
	var w: float = clampf(vp.x - 20.0, 480.0, 1180.0)
	var h: float = clampf(avail_h - 8.0, minf(avail_h, 240.0), 650.0)
	if vp.x <= 840.0 or vp.y <= 420.0:
		w = maxf(460.0, vp.x - 10.0)
		h = minf(avail_h, maxf(240.0, vp.y - top_safe_margin - 8.0))
	panel.custom_minimum_size = Vector2(w, h)
	panel.size = Vector2(w, h)
	if _custom_pos.x < 0.0:
		panel.position = Vector2(maxf(4.0, (vp.x - w) * 0.5), top_safe_margin + maxf(2.0, (vp.y - top_safe_margin - h) * 0.5))
	else:
		panel.position = Vector2(clampf(_custom_pos.x, 2.0, maxf(2.0, vp.x - w)), clampf(_custom_pos.y, top_safe_margin + 2.0, maxf(top_safe_margin + 2.0, vp.y - h)))


func seed_demo_cart() -> void:
	refresh()
	var v_items: Array = _last_data.get("vendor_items", [])
	for it in v_items:
		if buy_cart.size() >= 3:
			break
		var sids: Array = it.get("sids", [])
		if sids.size() > 0:
			var gkey := str(it.get("group_key", ""))
			buy_cart[gkey] = sids.slice(0, mini(2, sids.size()))
	var p_items: Array = _last_data.get("player_items", [])
	for it in p_items:
		if sell_cart.size() >= 3:
			break
		if bool(it.get("sellable", false)):
			var sids: Array = it.get("sids", [])
			if sids.size() > 0:
				var gkey := str(it.get("group_key", ""))
				sell_cart[gkey] = sids.slice(0, mini(2, sids.size()))
	_render_all()


var _last_raw_key := ""


func refresh() -> void:
	if sim == null or not visible:
		return
	var raw: String = sim.trade_studio_json(vendor_sid)
	var buy_qty := 0
	for gk in buy_cart:
		buy_qty += (buy_cart[gk] as Array).size()
	var sell_qty := 0
	for gk in sell_cart:
		sell_qty += (sell_cart[gk] as Array).size()
	var rk := "%d|%s|%d|%s|%s|%d|%d|%d|%d|%d|%s" % [vendor_sid, active_mode, compact_view, vendor_cat, pack_cat, buy_cart.size(), sell_cart.size(), buy_qty, sell_qty, int(is_touch_mode), raw]
	if rk == _last_raw_key:
		return
	_last_raw_key = rk
	var parsed: Variant = JSON.parse_string(raw)
	if parsed is Dictionary:
		_last_data = parsed
		if int(parsed.get("vendor_sid", 0)) > 0:
			vendor_sid = int(parsed.get("vendor_sid", 0))
	_prune_carts()
	_render_all()


func _prune_carts() -> void:
	var valid_v := {}
	for it in _last_data.get("vendor_items", []):
		var gkey := str(it.get("group_key", ""))
		valid_v[gkey] = it.get("sids", [])
	for gk in buy_cart.keys().duplicate():
		if not valid_v.has(gk):
			buy_cart.erase(gk)
		else:
			var avail: Array = valid_v[gk]
			var kept: Array = []
			for sid in buy_cart[gk]:
				if avail.has(sid):
					kept.append(sid)
			if kept.is_empty():
				buy_cart.erase(gk)
			else:
				buy_cart[gk] = kept

	var valid_p := {}
	for it in _last_data.get("player_items", []):
		if bool(it.get("sellable", false)):
			valid_p[str(it.get("group_key", ""))] = it.get("sids", [])
	for gk in sell_cart.keys().duplicate():
		if not valid_p.has(gk):
			sell_cart.erase(gk)
		else:
			var avail: Array = valid_p[gk]
			var kept: Array = []
			for sid in sell_cart[gk]:
				if avail.has(sid):
					kept.append(sid)
			if kept.is_empty():
				sell_cart.erase(gk)
			else:
				sell_cart[gk] = kept


func _set_feedback(msg: String, is_err: bool = false) -> void:
	feedback_lbl.text = msg
	feedback_lbl.add_theme_color_override("font_color", Color.html("#ff9e96") if is_err else Color.html("#8ee8c8"))


func _calc_cart_totals() -> Dictionary:
	var buy_tot := 0
	var sell_tot := 0
	var buy_n := 0
	var sell_n := 0
	var buy_wt := 0.0
	var sell_wt := 0.0
	var v_map := {}
	for it in _last_data.get("vendor_items", []):
		v_map[str(it.get("group_key", ""))] = it
	var p_map := {}
	for it in _last_data.get("player_items", []):
		p_map[str(it.get("group_key", ""))] = it
	for gk in buy_cart:
		if v_map.has(gk):
			var cnt: int = (buy_cart[gk] as Array).size()
			buy_tot += int(v_map[gk].get("unit_price", 0)) * cnt
			buy_wt += float(v_map[gk].get("weight", 0.0)) * cnt
			buy_n += cnt
	for gk in sell_cart:
		if p_map.has(gk):
			var cnt: int = (sell_cart[gk] as Array).size()
			sell_tot += int(p_map[gk].get("unit_price", 0)) * cnt
			sell_wt += float(p_map[gk].get("weight", 0.0)) * cnt
			sell_n += cnt
	return {
		"buy_tot": buy_tot,
		"sell_tot": sell_tot,
		"net": buy_tot - sell_tot,
		"buy_n": buy_n,
		"sell_n": sell_n,
		"total_lines": buy_cart.size() + sell_cart.size(),
		"total_items": buy_n + sell_n,
		"wt_delta": buy_wt - sell_wt,
	}


func _render_all() -> void:
	if _last_data.is_empty():
		return
	var vname := str(_last_data.get("vendor_name", "Merchant"))
	var vrole := str(_last_data.get("vendor_role", "Stall"))
	var restock := int(_last_data.get("restock_days", 3))
	var op := int(_last_data.get("opinion", 0))
	var mood := str(_last_data.get("mood", "Neutral"))
	var pouch := str(_last_data.get("player_pouch", "0c"))
	var p_c := int(_last_data.get("player_copper", 0))
	var vp := get_viewport().get_visible_rect().size
	var is_short_vp := vp.y <= 420.0
	vendor_portrait.custom_minimum_size = Vector2(28, 28) if is_short_vp else Vector2(36, 36)
	sub_badge_lbl.visible = not is_short_vp
	title_lbl.text = ui_theme.with_drag_grip(("%s · %s" % [vname, vrole]) if is_short_vp else ("%s, Trade & Bargaining Studio" % vname))
	sub_badge_lbl.text = "%s · %s (%+d) · Restock %dd" % [vrole, mood, op, restock]
	pouch_lbl.text = "Pouch: %s (%dc)" % [pouch, p_c]

	if vendor_sid != _last_portrait_sid and sim != null:
		_last_portrait_sid = vendor_sid
		var rgba: PackedByteArray = sim.entity_portrait_rgba(vendor_sid)
		vendor_portrait.visible = rgba.size() == 96 * 96 * 4
		if vendor_portrait.visible:
			ui_theme.update_rgba_texture(vendor_portrait, _portrait_cache, 96, 96, rgba)

	var bg_c: Color = ui_theme.role("ui_background")
	var pan_c: Color = ui_theme.role("ui_panel")
	var hi_c: Color = ui_theme.role("ui_highlight")
	var txt_c: Color = ui_theme.role("ui_text")
	var dim_c: Color = ui_theme.role("ui_text_dim")
	ui_theme.restyle_button(mode_shop_btn, bg_c, pan_c, hi_c, txt_c, dim_c, active_mode == "shop", 10)
	ui_theme.restyle_button(mode_auc_btn, bg_c, pan_c, hi_c, txt_c, dim_c, active_mode == "auction", 10)
	var is_cmp := _is_compact_layout()
	layout_toggle_btn.text = "⇄ 3-Pane" if force_compact_cart else "⇄ Full Cart"
	layout_toggle_btn.visible = get_viewport().get_visible_rect().size.x >= 1040.0 and not is_touch_mode

	var is_shop := active_mode == "shop"
	shop_split.visible = is_shop
	auc_split.visible = not is_shop
	compact_switch_row.visible = is_shop and is_cmp

	if is_shop:
		var tot := _calc_cart_totals()
		var net := int(tot.net)
		var net_str := "%dc" % net if net >= 0 else "+%dc" % (-net)
		cmp_btn_buy.text = "1. Stall Stock"
		cmp_btn_sell.text = "2. Your Pack"
		cmp_btn_cart.text = "3. Cart & Haggle (%d · %s)" % [int(tot.total_items), net_str]
		ui_theme.restyle_button(cmp_btn_buy, bg_c, pan_c, hi_c, txt_c, dim_c, compact_view == 0, 11)
		ui_theme.restyle_button(cmp_btn_sell, bg_c, pan_c, hi_c, txt_c, dim_c, compact_view == 1, 11)
		ui_theme.restyle_button(cmp_btn_cart, bg_c, pan_c, hi_c, txt_c, dim_c, compact_view == 2 or int(tot.total_items) > 0, 11)

		if is_cmp:
			col_vendor.visible = (compact_view == 0)
			col_pack.visible = (compact_view == 1)
			col_cart.visible = true
			col_haggle_side.visible = (compact_view == 2)
			col_vendor.size_flags_stretch_ratio = 1.25
			col_pack.size_flags_stretch_ratio = 1.25
			col_cart.size_flags_stretch_ratio = 1.30 if compact_view == 2 else 0.95
			col_haggle_side.size_flags_stretch_ratio = 0.85
			cart_inline_haggle.visible = false
		else:
			col_vendor.visible = true
			col_pack.visible = true
			col_cart.visible = true
			col_haggle_side.visible = false
			col_vendor.size_flags_stretch_ratio = 1.15
			col_cart.size_flags_stretch_ratio = 1.0
			col_pack.size_flags_stretch_ratio = 1.15
			cart_inline_haggle.visible = true

		for k in _vendor_cat_btns:
			ui_theme.restyle_button(_vendor_cat_btns[k], bg_c, pan_c, hi_c, txt_c, dim_c, k == vendor_cat, 9)
		for k in _pack_cat_btns:
			ui_theme.restyle_button(_pack_cat_btns[k], bg_c, pan_c, hi_c, txt_c, dim_c, k == pack_cat, 9)

		_render_vendor_list()
		_render_pack_list()
		_render_cart_list(tot, is_cmp)
	else:
		_render_auction()


func _clear_children(n: Node) -> void:
	for c in n.get_children():
		n.remove_child(c)
		c.queue_free()


func _render_vendor_list() -> void:
	_clear_children(vendor_vbox)
	var items: Array = _last_data.get("vendor_items", [])
	var shown := 0
	for it in items:
		if vendor_cat != "all" and str(it.get("cat", "")) != vendor_cat:
			continue
		shown += 1
		var gkey := str(it.get("group_key", ""))
		var sids: Array = it.get("sids", [])
		var queued: int = (buy_cart.get(gkey, []) as Array).size()
		var unit := int(it.get("unit_price", 0))
		var row: PanelContainer = ui_theme.make_panel(4, false)
		vendor_vbox.add_child(row)
		var hb := HBoxContainer.new()
		hb.add_theme_constant_override("separation", 6)
		row.add_child(hb)
		var v_icon: TextureRect = ui_theme.make_sprite_icon(sim, str(it.get("sprite", it.get("def_id", ""))), 24, str(it.get("sprite_tags", "")))
		hb.add_child(v_icon)
		var info := VBoxContainer.new()
		info.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		info.add_theme_constant_override("separation", 0)
		hb.add_child(info)
		var nm_lbl: Label = ui_theme.make_label(11)
		var dlt := str(it.get("delta", ""))
		var vtags := ""
		if bool(it.get("counterfeit_exposed", false)):
			vtags += "[FAKE] "
		elif bool(it.get("unappraised", false)):
			vtags += "[? MYSTERY] "
		if bool(it.get("curio_hidden", false)):
			vtags += "[?CURIO] "
		elif bool(it.get("has_curio", false)):
			vtags += "[CURIO] "
		nm_lbl.text = "%s%s%s" % [vtags, str(it.get("name", "")), (" " + dlt if dlt != "" else "")]
		if bool(it.get("counterfeit_exposed", false)):
			nm_lbl.add_theme_color_override("font_color", Color.html("#f07f73"))
		elif bool(it.get("has_curio", false)):
			nm_lbl.add_theme_color_override("font_color", Color.html("#f2d06b"))
		elif bool(it.get("unappraised", false)):
			nm_lbl.add_theme_color_override("font_color", Color.html("#e6c36a"))
		nm_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		info.add_child(nm_lbl)
		var meta_lbl: Label = ui_theme.make_label(9)
		meta_lbl.text = "Stock ×%d · %dc · %.1f wt%s" % [sids.size(), unit, float(it.get("weight", 0.0)), (" · In cart: %d" % queued if queued > 0 else "")]
		meta_lbl.add_theme_color_override("font_color", Color.html("#e6c36a"))
		info.add_child(meta_lbl)
		if bool(it.get("has_curio", false)):
			var c_ep := str(it.get("curio_epithet", ""))
			var c_pwr := str(it.get("curio_power", ""))
			var c_drw := str(it.get("curio_drawback", ""))
			var c_ori := str(it.get("curio_origin", ""))
			var curio_lbl: Label = ui_theme.make_label(9)
			curio_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			curio_lbl.text = "%s · %s%s" % [c_ep, c_pwr, (" | Quirk: " + c_drw if c_drw != "" else "")]
			curio_lbl.add_theme_color_override("font_color", Color.html("#7ae8ff"))
			info.add_child(curio_lbl)
			var ctt := "Curio: %s\nPower: %s%s%s" % [
				c_ep, c_pwr,
				("\nQuirk: " + c_drw if c_drw != "" else ""),
				("\nOrigin: " + c_ori if c_ori != "" else ""),
			]
			nm_lbl.tooltip_text = ctt
			curio_lbl.tooltip_text = ctt
			row.tooltip_text = ctt
		elif bool(it.get("curio_hidden", false)):
			row.tooltip_text = "Unappraised Curio: appraise to reveal its anomalous power & quirk."

		var btn_box := HBoxContainer.new()
		btn_box.add_theme_constant_override("separation", 2)
		btn_box.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		hb.add_child(btn_box)
		var btn_h := 30.0 if _is_compact_layout() else 24.0
		var b_app: Button = ui_theme.make_button("🔍", 10, false, "lacquer")
		b_app.focus_mode = Control.FOCUS_NONE
		b_app.custom_minimum_size = Vector2(26, btn_h)
		var first_sid: int = int(sids[0]) if sids.size() > 0 else 0
		b_app.pressed.connect(func() -> void: _do_action("appraise", {"sid": first_sid}))
		btn_box.add_child(b_app)
		var b1: Button = ui_theme.make_button("+1", 10, false, "lacquer")
		b1.focus_mode = Control.FOCUS_NONE
		b1.custom_minimum_size = Vector2(30, btn_h)
		b1.disabled = queued >= sids.size()
		b1.pressed.connect(func() -> void: _add_to_cart(buy_cart, gkey, sids, 1))
		btn_box.add_child(b1)
		var b5: Button = ui_theme.make_button("+5", 10, false, "lacquer")
		b5.focus_mode = Control.FOCUS_NONE
		b5.custom_minimum_size = Vector2(30, btn_h)
		b5.disabled = queued >= sids.size()
		b5.pressed.connect(func() -> void: _add_to_cart(buy_cart, gkey, sids, 5))
		btn_box.add_child(b5)
	if shown == 0:
		var empty: Label = ui_theme.make_label(10)
		empty.text = "No wares match this filter."
		empty.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
		vendor_vbox.add_child(empty)


func _render_pack_list() -> void:
	_clear_children(pack_vbox)
	var items: Array = _last_data.get("player_items", [])
	var shown := 0
	for it in items:
		var locked := bool(it.get("locked", false))
		var stolen := bool(it.get("stolen", false))
		var refused_st := bool(it.get("refused_stolen", false))
		var is_fake := bool(it.get("counterfeit", false))
		var is_fake_exp := bool(it.get("counterfeit_exposed", false))
		var launder_cost := int(it.get("launder_cost", 0))
		var is_fence := bool(_last_data.get("is_fence", false))
		var sellable := bool(it.get("sellable", false))
		if pack_cat == "unlocked" and not sellable:
			continue
		if pack_cat in ["gear", "mats"] and str(it.get("cat", "")) != pack_cat:
			continue
		shown += 1
		var gkey := str(it.get("group_key", ""))
		var sids: Array = it.get("sids", [])
		var queued: int = (sell_cart.get(gkey, []) as Array).size()
		var unit := int(it.get("unit_price", 0))
		var row: PanelContainer = ui_theme.make_panel(4, false)
		pack_vbox.add_child(row)
		var hb := HBoxContainer.new()
		hb.add_theme_constant_override("separation", 6)
		row.add_child(hb)
		var p_icon: TextureRect = ui_theme.make_sprite_icon(sim, str(it.get("sprite", it.get("def_id", ""))), 24, str(it.get("sprite_tags", "")))
		hb.add_child(p_icon)
		var info := VBoxContainer.new()
		info.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		info.add_theme_constant_override("separation", 0)
		hb.add_child(info)
		var nm_lbl: Label = ui_theme.make_label(11)
		var ptags := ""
		if locked:
			ptags += "[LOCK] "
		if stolen:
			ptags += "[STOLEN] "
		if is_fake_exp:
			ptags += "[EXPOSED FAKE] "
		elif is_fake:
			ptags += "[FORGED 2.4×] "
		if bool(it.get("curio_hidden", false)):
			ptags += "[?CURIO] "
		elif bool(it.get("has_curio", false)):
			ptags += "[CURIO] "
		nm_lbl.text = "%s%s" % [ptags, str(it.get("name", ""))]
		nm_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		if stolen or is_fake_exp:
			nm_lbl.add_theme_color_override("font_color", Color.html("#f07f73"))
		elif bool(it.get("has_curio", false)):
			nm_lbl.add_theme_color_override("font_color", Color.html("#f2d06b"))
		elif locked or is_fake:
			nm_lbl.add_theme_color_override("font_color", Color.html("#e6c36a"))
		info.add_child(nm_lbl)
		var meta_lbl: Label = ui_theme.make_label(9)
		var price_txt := ("Refused [Stolen]" if refused_st else ("Sell %dc" % unit if unit > 0 else "Untradeable"))
		meta_lbl.text = "×%d · %s · %.1f wt%s" % [sids.size(), price_txt, float(it.get("weight", 0.0)), (" · In cart: %d" % queued if queued > 0 else "")]
		meta_lbl.add_theme_color_override("font_color", Color.html("#f07f73") if refused_st else (Color.html("#59c9a5") if sellable else ui_theme.role("ui_text_dim")))
		info.add_child(meta_lbl)
		if bool(it.get("has_curio", false)):
			var p_ep := str(it.get("curio_epithet", ""))
			var p_pwr := str(it.get("curio_power", ""))
			var p_drw := str(it.get("curio_drawback", ""))
			var p_ori := str(it.get("curio_origin", ""))
			var pcur_lbl: Label = ui_theme.make_label(9)
			pcur_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			pcur_lbl.text = "%s · %s%s" % [p_ep, p_pwr, (" | Quirk: " + p_drw if p_drw != "" else "")]
			pcur_lbl.add_theme_color_override("font_color", Color.html("#7ae8ff"))
			info.add_child(pcur_lbl)
			var ptt := "Curio: %s\nPower: %s%s%s" % [
				p_ep, p_pwr,
				("\nQuirk: " + p_drw if p_drw != "" else ""),
				("\nOrigin: " + p_ori if p_ori != "" else ""),
			]
			nm_lbl.tooltip_text = ptt
			pcur_lbl.tooltip_text = ptt
			row.tooltip_text = ptt
		elif bool(it.get("curio_hidden", false)):
			row.tooltip_text = "Unappraised Curio: appraise to reveal its anomalous power & quirk."

		var btn_box := HBoxContainer.new()
		btn_box.add_theme_constant_override("separation", 2)
		btn_box.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		hb.add_child(btn_box)
		var btn_h := 30.0 if _is_compact_layout() else 24.0
		var lock_sid: int = int(sids[0]) if sids.size() > 0 else 0
		if stolen and is_fence and launder_cost > 0:
			var bln: Button = ui_theme.make_button("Wash %dc" % launder_cost, 9, true, "lacquer")
			bln.focus_mode = Control.FOCUS_NONE
			bln.custom_minimum_size = Vector2(54, btn_h)
			bln.pressed.connect(func() -> void: _do_action("launder_item", {"sid": lock_sid}))
			btn_box.add_child(bln)
		elif refused_st:
			var bped: Button = ui_theme.make_button("Risk!", 9, false, "lacquer")
			bped.focus_mode = Control.FOCUS_NONE
			bped.custom_minimum_size = Vector2(40, btn_h)
			bped.pressed.connect(func() -> void: _do_action("peddle_stolen", {"sid": lock_sid}))
			btn_box.add_child(bped)
		var bl: Button = ui_theme.make_button("🔒" if locked else "🔓", 10, false, "lacquer")
		bl.focus_mode = Control.FOCUS_NONE
		bl.custom_minimum_size = Vector2(26, btn_h)
		bl.pressed.connect(func() -> void: _do_action("toggle_lock", {"sid": lock_sid}))
		btn_box.add_child(bl)
		var b1: Button = ui_theme.make_button("+1", 10, false, "lacquer")
		b1.focus_mode = Control.FOCUS_NONE
		b1.custom_minimum_size = Vector2(30, btn_h)
		b1.disabled = (not sellable) or queued >= sids.size()
		b1.pressed.connect(func() -> void: _add_to_cart(sell_cart, gkey, sids, 1))
		btn_box.add_child(b1)
		var ball: Button = ui_theme.make_button("All", 10, false, "lacquer")
		ball.focus_mode = Control.FOCUS_NONE
		ball.custom_minimum_size = Vector2(32, btn_h)
		ball.disabled = (not sellable) or queued >= sids.size()
		ball.pressed.connect(func() -> void: _add_to_cart(sell_cart, gkey, sids, sids.size()))
		btn_box.add_child(ball)
	if shown == 0:
		var empty: Label = ui_theme.make_label(10)
		empty.text = "No pack items match this filter."
		empty.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
		pack_vbox.add_child(empty)


func _render_cart_list(tot: Dictionary, is_cmp: bool) -> void:
	_clear_children(cart_vbox)
	_clear_children(cart_inline_haggle)
	_clear_children(cart_footer_box)
	_clear_children(haggle_side_vbox)
	cart_hdr_lbl.text = "TRADE CART (%d items · %d lines)" % [int(tot.total_items), int(tot.total_lines)]

	var v_map := {}
	for it in _last_data.get("vendor_items", []):
		v_map[str(it.get("group_key", ""))] = it
	var p_map := {}
	for it in _last_data.get("player_items", []):
		p_map[str(it.get("group_key", ""))] = it

	var btn_h := (26.0 if get_viewport().get_visible_rect().size.y <= 420.0 else 30.0) if is_cmp else 24.0
	for gk in buy_cart:
		var it: Dictionary = v_map.get(gk, {})
		var arr: Array = buy_cart[gk]
		var avail: Array = it.get("sids", [])
		_append_cart_row(true, gk, str(it.get("name", "?")), arr.size(), int(it.get("unit_price", 0)), avail, btn_h)
	for gk in sell_cart:
		var it: Dictionary = p_map.get(gk, {})
		var arr: Array = sell_cart[gk]
		var avail: Array = it.get("sids", [])
		_append_cart_row(false, gk, str(it.get("name", "?")), arr.size(), int(it.get("unit_price", 0)), avail, btn_h)

	if buy_cart.is_empty() and sell_cart.is_empty():
		var e: Label = ui_theme.make_label(10)
		e.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		e.text = "Cart is empty.\nAdd wares from Stall Stock or items from Your Pack to bargain as one batch."
		e.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
		cart_vbox.add_child(e)

	# On Desktop 3-column mode, show compact Haggle + Summary right under the Cart list.
	# On Mobile/Compact View 0 & 1, keep the Cart FULL HEIGHT with ONLY a 1-line Net + Checkout bar!
	# On Mobile/Compact View 2, show the full Haggle & Checkout Card in the dedicated right column!
	if not is_cmp:
		_populate_haggle_widget(cart_inline_haggle, tot, true)
	elif compact_view == 2:
		_populate_haggle_widget(haggle_side_vbox, tot, false)
	else:
		var net := int(tot.net)
		var net_txt := "Net: %dc" % net if net >= 0 else "Credit: +%dc" % (-net)
		var sum_lbl: Label = ui_theme.make_label(10)
		sum_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		sum_lbl.text = "%s (Buy %dc · Sell %dc)" % [net_txt, int(tot.buy_tot), int(tot.sell_tot)]
		sum_lbl.add_theme_color_override("font_color", Color.html("#e6c36a"))
		cart_footer_box.add_child(sum_lbl)
		var brow := HBoxContainer.new()
		brow.add_theme_constant_override("separation", 4)
		cart_footer_box.add_child(brow)
		var go_btn: Button = ui_theme.make_button("Haggle (%d) →" % int(tot.total_items), 10, true, "lacquer")
		go_btn.focus_mode = Control.FOCUS_NONE
		go_btn.custom_minimum_size = Vector2(0, 32)
		go_btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		go_btn.pressed.connect(func() -> void:
			compact_view = 2
			_render_all()
		)
		brow.add_child(go_btn)
		var ok_btn: Button = ui_theme.make_button("✓ Trade", 10, false, "lacquer")
		ok_btn.focus_mode = Control.FOCUS_NONE
		ok_btn.custom_minimum_size = Vector2(0, 32)
		ok_btn.disabled = int(tot.total_items) == 0
		ok_btn.pressed.connect(_confirm_cart)
		brow.add_child(ok_btn)


func _append_cart_row(is_buy: bool, gkey: String, item_name: String, qty: int, unit: int, avail_sids: Array, btn_h: float) -> void:
	var row: PanelContainer = ui_theme.make_panel(2 if get_viewport().get_visible_rect().size.y <= 420.0 else 4, false)
	cart_vbox.add_child(row)
	var hb := HBoxContainer.new()
	hb.add_theme_constant_override("separation", 4)
	row.add_child(hb)
	var info := VBoxContainer.new()
	info.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	info.add_theme_constant_override("separation", 0)
	hb.add_child(info)
	var title: Label = ui_theme.make_label(11)
	title.text = "%s ×%d %s" % [("BUY" if is_buy else "SELL"), qty, item_name]
	title.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	title.add_theme_color_override("font_color", Color.html("#58d2ec") if is_buy else Color.html("#59c9a5"))
	info.add_child(title)
	var sub: Label = ui_theme.make_label(9)
	sub.text = "%dc ea · %s%dc" % [unit, ("-" if is_buy else "+"), unit * qty]
	sub.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
	info.add_child(sub)

	var acts := HBoxContainer.new()
	acts.add_theme_constant_override("separation", 2)
	acts.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	hb.add_child(acts)
	var bm: Button = ui_theme.make_button("-1", 10, false, "lacquer")
	bm.focus_mode = Control.FOCUS_NONE
	bm.custom_minimum_size = Vector2(26, btn_h)
	bm.pressed.connect(func() -> void: _remove_from_cart(buy_cart if is_buy else sell_cart, gkey, 1))
	acts.add_child(bm)
	var bp: Button = ui_theme.make_button("+1", 10, false, "lacquer")
	bp.focus_mode = Control.FOCUS_NONE
	bp.custom_minimum_size = Vector2(26, btn_h)
	bp.disabled = qty >= avail_sids.size()
	bp.pressed.connect(func() -> void: _add_to_cart(buy_cart if is_buy else sell_cart, gkey, avail_sids, 1))
	acts.add_child(bp)
	var bx: Button = ui_theme.make_button("✕", 10, false, "lacquer")
	bx.focus_mode = Control.FOCUS_NONE
	bx.custom_minimum_size = Vector2(26, btn_h)
	bx.pressed.connect(func() -> void:
		(buy_cart if is_buy else sell_cart).erase(gkey)
		_render_all()
	)
	acts.add_child(bx)


func _populate_haggle_widget(target: VBoxContainer, tot: Dictionary, compact_style: bool) -> void:
	var h: Dictionary = _last_data.get("haggle", {})
	var disc := int(h.get("discount_pct", 0))
	var pat := int(h.get("patience", 100))
	var silver := int(h.get("silver_tongue", 0))
	var app := int(h.get("appraisal", 0))
	var pres := int(h.get("presence", 50))

	var box: PanelContainer = ui_theme.make_panel(6, true)
	target.add_child(box)
	var vb := VBoxContainer.new()
	vb.add_theme_constant_override("separation", 3)
	box.add_child(vb)

	var hdr: Label = ui_theme.make_label(10)
	hdr.text = "LIVE HAGGLE · %s" % (("-%d%% Discount" % disc) if disc > 0 else (("+%d%% Surcharge" % (-disc)) if disc < 0 else "Standard Rate"))
	hdr.add_theme_color_override("font_color", Color.html("#e6c36a"))
	vb.add_child(hdr)

	var stats: Label = ui_theme.make_label(9)
	stats.text = "Silver Tongue %d · Appraisal %d · Presence %d" % [silver, app, pres]
	stats.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	stats.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
	vb.add_child(stats)

	var pat_lbl: Label = ui_theme.make_label(9)
	pat_lbl.text = "Merchant Patience: %d%%" % pat
	vb.add_child(pat_lbl)
	var bar: ProgressBar = ui_theme.make_bar(Color.html("#e6c36a") if pat > 35 else Color.html("#e0645a"), 8, "lacquer")
	bar.max_value = 100.0
	bar.value = float(pat)
	vb.add_child(bar)

	var hbtn: Button = ui_theme.make_button("Roll Haggle (Daily Bargaining)", 11, true, "lacquer")
	hbtn.set_meta("tut_id", "btn:haggle")
	hbtn.focus_mode = Control.FOCUS_NONE
	hbtn.custom_minimum_size = Vector2(0, 28 if compact_style else 34)
	hbtn.disabled = pat <= 15
	hbtn.pressed.connect(func() -> void: _do_action("roll_haggle", {}))
	vb.add_child(hbtn)

	# Totals & Checkout
	var sbox: PanelContainer = ui_theme.make_panel(6, false)
	target.add_child(sbox)
	var svb := VBoxContainer.new()
	svb.add_theme_constant_override("separation", 3)
	sbox.add_child(svb)
	var row_bs: Label = ui_theme.make_label(10)
	row_bs.text = "Buy Total: %dc   |   Sell Credit: +%dc" % [int(tot.buy_tot), int(tot.sell_tot)]
	svb.add_child(row_bs)
	var net := int(tot.net)
	var net_lbl: Label = ui_theme.make_label(12)
	net_lbl.text = ("Net Due: %dc" % net) if net > 0 else (("Net Gain: +%dc" % (-net)) if net < 0 else "Even Barter: 0c")
	net_lbl.add_theme_color_override("font_color", Color.html("#e6c36a") if net > 0 else Color.html("#59c9a5"))
	svb.add_child(net_lbl)
	var wt_lbl: Label = ui_theme.make_label(9)
	wt_lbl.text = "Pack Weight: %.1f -> %.1f / %.1f wt" % [float(_last_data.get("carried_wt", 0.0)), float(_last_data.get("carried_wt", 0.0)) + float(tot.wt_delta), float(_last_data.get("max_wt", 40.0))]
	wt_lbl.add_theme_color_override("font_color", ui_theme.role("ui_text_dim"))
	svb.add_child(wt_lbl)
	var cbtn: Button = ui_theme.make_button("✓ Confirm Batch Trade (%d)" % int(tot.total_items), 11, true, "lacquer")
	cbtn.focus_mode = Control.FOCUS_NONE
	cbtn.custom_minimum_size = Vector2(0, 30 if compact_style else 36)
	cbtn.disabled = int(tot.total_items) == 0
	cbtn.pressed.connect(_confirm_cart)
	svb.add_child(cbtn)


func _render_auction() -> void:
	_clear_children(auc_left_vbox)
	_clear_children(auc_right_vbox)
	var av: Dictionary = _last_data.get("auction", {})
	var in_hall := bool(av.get("in_auction_hall", false))
	var can_auc := bool(av.get("can_auction", false))
	if in_hall:
		var hbox: PanelContainer = ui_theme.make_panel(6, false)
		auc_left_vbox.add_child(hbox)
		var hvb := VBoxContainer.new()
		hvb.add_theme_constant_override("separation", 4)
		hbox.add_child(hvb)
		var hinfo: Label = ui_theme.make_label(10)
		hinfo.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		hinfo.text = "Inside Grand Velvet Auction Hall: mingle with seated rivals to Case Pockets or Ply Wine, or bid here."
		hinfo.add_theme_color_override("font_color", Color.html("#e6c36a"))
		hvb.add_child(hinfo)
		var exb: Button = ui_theme.make_button("Step Back Outside Hall", 11, false, "lacquer")
		exb.focus_mode = Control.FOCUS_NONE
		exb.custom_minimum_size = Vector2(0, 30)
		exb.pressed.connect(func() -> void:
			_do_action("exit_auction_hall", {})
			close_panel()
		)
		hvb.add_child(exb)
	elif can_auc:
		var enb: Button = ui_theme.make_button("Step Inside Grand Velvet Auction Hall", 11, true, "lacquer")
		enb.focus_mode = Control.FOCUS_NONE
		enb.custom_minimum_size = Vector2(0, 32)
		enb.pressed.connect(func() -> void:
			_do_action("enter_auction_hall", {})
			close_panel()
		)
		auc_left_vbox.add_child(enb)
	if not bool(av.get("active", false)):
		var info: Label = ui_theme.make_label(12)
		info.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		info.text = "No black-market auction open yet today.\nVisit Green Bamboo Market, Black Wind Stronghold, or a Shadow Broker to part the velvet curtain."
		auc_left_vbox.add_child(info)
		var ob: Button = ui_theme.make_button("Open Today's 3-Round Auction", 12, true, "lacquer")
		ob.focus_mode = Control.FOCUS_NONE
		ob.custom_minimum_size = Vector2(0, 34)
		ob.disabled = not bool(av.get("can_auction", false))
		ob.pressed.connect(func() -> void: _do_action("auction_open", {}))
		auc_left_vbox.add_child(ob)
	else:
		var fin := bool(av.get("finished", false))
		var tier_lbl := str(av.get("tier_label", "Shadow Curtain Market"))
		var war_heat := int(av.get("war_heat", 0))
		var war_txt := "Calm" if war_heat <= 0 else ("Heating Up" if war_heat == 1 else ("Fierce!" if war_heat == 2 else "Frenzy!!"))
		var badge: Label = ui_theme.make_label(10)
		badge.text = "%s · Bidding War: %s" % [tier_lbl, war_txt]
		badge.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		badge.add_theme_color_override("font_color", Color.html("#ff7b70") if war_heat >= 2 else Color.html("#e6c36a"))
		auc_left_vbox.add_child(badge)
		var hdr: Label = ui_theme.make_label(13)
		hdr.text = "Lot %d/%d, %s" % [int(av.get("active_lot", 0)) + (0 if fin else 1), int(av.get("total_lots", 0)), str(av.get("lot_title", ""))]
		hdr.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		hdr.add_theme_color_override("font_color", Color.html("#e6c36a"))
		auc_left_vbox.add_child(hdr)
		var st: Label = ui_theme.make_label(11)
		st.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		st.text = "%s\nRound %d · High Bid: %dc (%s)" % [str(av.get("status_line", "")), int(av.get("round", 1)), int(av.get("high_bid", 0)), str(av.get("high_bidder_label", ""))]
		auc_left_vbox.add_child(st)
		if not fin:
			var bmin: Button = ui_theme.make_button("Raise Bid (+15%% -> %dc)" % int(av.get("min_raise", 0)), 11, true, "lacquer")
			bmin.focus_mode = Control.FOCUS_NONE
			bmin.custom_minimum_size = Vector2(0, 32)
			bmin.disabled = bool(av.get("player_leads", false))
			bmin.pressed.connect(func() -> void: _do_action("auction_bid_min", {}))
			auc_left_vbox.add_child(bmin)
			var bjmp: Button = ui_theme.make_button("Shock Jump Bid (+40%% -> %dc)" % int(av.get("jump_bid", 0)), 11, false, "lacquer")
			bjmp.focus_mode = Control.FOCUS_NONE
			bjmp.custom_minimum_size = Vector2(0, 32)
			bjmp.disabled = bool(av.get("player_leads", false))
			bjmp.pressed.connect(func() -> void: _do_action("auction_bid_jump", {}))
			auc_left_vbox.add_child(bjmp)
			var bint: Button = ui_theme.make_button("Unleash Weiya Intimidation (-5 Karma)", 11, false, "lacquer")
			bint.focus_mode = Control.FOCUS_NONE
			bint.custom_minimum_size = Vector2(0, 32)
			bint.pressed.connect(func() -> void: _do_action("auction_intimidate", {}))
			auc_left_vbox.add_child(bint)
			var bgross: Button = ui_theme.make_button("Unmask / Exude Stench (Gross-Out)", 11, false, "lacquer")
			bgross.focus_mode = Control.FOCUS_NONE
			bgross.custom_minimum_size = Vector2(0, 32)
			bgross.pressed.connect(func() -> void: _do_action("auction_gross_out", {}))
			auc_left_vbox.add_child(bgross)
			var bpass: Button = ui_theme.make_button("Pass / Settle Hammer", 11, false, "lacquer")
			bpass.focus_mode = Control.FOCUS_NONE
			bpass.custom_minimum_size = Vector2(0, 32)
			bpass.pressed.connect(func() -> void: _do_action("auction_pass", {}))
			auc_left_vbox.add_child(bpass)

		# Consign panel
		var chdr: Label = ui_theme.make_label(10)
		chdr.text = "CONSIGN UNLOCKED ITEM:"
		chdr.add_theme_color_override("font_color", Color.html("#59c9a5"))
		auc_left_vbox.add_child(chdr)
		for ci in av.get("consignable_items", []):
			var csid := int(ci.get("sid", 0))
			var cb: Button = ui_theme.make_button("Consign: %s" % str(ci.get("name", "")), 10, false, "lacquer")
			cb.focus_mode = Control.FOCUS_NONE
			cb.pressed.connect(func() -> void: _do_action("auction_consign", {"sid": csid}))
			auc_left_vbox.add_child(cb)

	# Right pane: Rivals & NPC-Won Lots
	var rh: Label = ui_theme.make_label(11)
	rh.text = "RIVAL BIDDERS & WON LOTS"
	rh.add_theme_color_override("font_color", Color.html("#e6c36a"))
	auc_right_vbox.add_child(rh)
	for b in av.get("bidders", []):
		var bl: Label = ui_theme.make_label(10)
		bl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		bl.text = "• %s (%s), %s" % [str(b.get("name", "")), str(b.get("rank_note", "")), ("FOLDED" if bool(b.get("folded", false)) else "Active")]
		bl.add_theme_color_override("font_color", ui_theme.role("ui_text_dim") if bool(b.get("folded", false)) else ui_theme.role("ui_text"))
		auc_right_vbox.add_child(bl)
	var won: Array = av.get("won_by_npcs", [])
	if not won.is_empty():
		var wh: Label = ui_theme.make_label(10)
		wh.text = "Claimed by Rivals (Track outside town):"
		wh.add_theme_color_override("font_color", Color.html("#ff9e96"))
		auc_right_vbox.add_child(wh)
		for w in won:
			var widx := int(w.get("idx", 0))
			var wb: Button = ui_theme.make_button("%s: %s (%dc)" % [str(w.get("winner_name", "")), str(w.get("item_name", "")), int(w.get("price_paid", 0))], 10, false, "lacquer")
			wb.focus_mode = Control.FOCUS_NONE
			wb.disabled = bool(w.get("stalked", false))
			wb.pressed.connect(func() -> void: _do_action("auction_stalk", {"idx": widx}))
			auc_right_vbox.add_child(wb)


func _add_to_cart(cart: Dictionary, gkey: String, avail_sids: Array, count: int) -> void:
	var cur: Array = cart.get(gkey, []).duplicate()
	var added := 0
	for sid in avail_sids:
		if added >= count:
			break
		if not cur.has(sid):
			cur.append(sid)
			added += 1
	if not cur.is_empty():
		cart[gkey] = cur
	_render_all()


func _remove_from_cart(cart: Dictionary, gkey: String, count: int) -> void:
	if not cart.has(gkey):
		return
	var cur: Array = cart[gkey].duplicate()
	for _i in count:
		if cur.is_empty():
			break
		cur.pop_back()
	if cur.is_empty():
		cart.erase(gkey)
	else:
		cart[gkey] = cur
	_render_all()


func _confirm_cart() -> void:
	var buy_sids: Array = []
	for gk in buy_cart:
		for s in buy_cart[gk]:
			buy_sids.append(int(s))
	var sell_sids: Array = []
	for gk in sell_cart:
		for s in sell_cart[gk]:
			sell_sids.append(int(s))
	_do_action("confirm_cart", {"buy_sids": buy_sids, "sell_sids": sell_sids})


func _do_action(act: String, payload: Dictionary) -> void:
	if sim == null:
		return
	var raw: String = sim.trade_studio_action(vendor_sid, act, JSON.stringify(payload))
	var parsed: Variant = JSON.parse_string(raw)
	if parsed is Dictionary:
		var ok := bool(parsed.get("ok", false))
		var msg := str(parsed.get("message", ""))
		if msg != "":
			_set_feedback(msg, not ok)
		if ok and act == "confirm_cart":
			buy_cart.clear()
			sell_cart.clear()
		action_performed.emit(parsed)
	refresh()


func _on_hdr_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		if event.pressed:
			_dragging = true
			_drag_offset = event.global_position - panel.global_position
			panel.move_to_front()
		else:
			_dragging = false
	elif event is InputEventMouseMotion and _dragging:
		_custom_pos = event.global_position - _drag_offset
		apply_layout()
