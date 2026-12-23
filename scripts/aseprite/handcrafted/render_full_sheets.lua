-- Renders crisp nearest-neighbor contact sheets via Aseprite CLI for ALL 423 handcrafted sprites.
-- Usage:
--   Aseprite.exe -b --script-param out_dir=<path> --script-param mode=<bosses|gear|consumables|furniture|overworld|tiles|all> --script render_full_sheets.lua

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local base_dir = this_dir()
local lib = dofile(base_dir .. "/../xianlu_lib.lua")
local palettes = lib.load_palettes(base_dir)
local pc = app.pixelColor

local out_dir = app.params["out_dir"]
if not out_dir or out_dir == "" then
  error("render_full_sheets.lua: missing --script-param out_dir=<path>")
end
local mode = (app.params["mode"] or "all"):lower()

local function rgba(r, g, b, a) return pc.rgba(r, g, b, a or 255) end

local FONT = {
  ["A"] = { "010", "101", "111", "101", "101" }, ["B"] = { "110", "101", "110", "101", "110" },
  ["C"] = { "011", "100", "100", "100", "011" }, ["D"] = { "110", "101", "101", "101", "110" },
  ["E"] = { "111", "100", "110", "100", "111" }, ["F"] = { "111", "100", "110", "100", "100" },
  ["G"] = { "011", "100", "101", "101", "011" }, ["H"] = { "101", "101", "111", "101", "101" },
  ["I"] = { "111", "010", "010", "010", "111" }, ["J"] = { "001", "001", "001", "101", "010" },
  ["K"] = { "101", "101", "110", "101", "101" }, ["L"] = { "100", "100", "100", "100", "111" },
  ["M"] = { "101", "111", "111", "101", "101" }, ["N"] = { "111", "101", "101", "101", "101" },
  ["O"] = { "010", "101", "101", "101", "010" }, ["P"] = { "110", "101", "110", "100", "100" },
  ["Q"] = { "010", "101", "101", "111", "011" }, ["R"] = { "110", "101", "110", "101", "101" },
  ["S"] = { "011", "100", "010", "001", "110" }, ["T"] = { "111", "010", "010", "010", "010" },
  ["U"] = { "101", "101", "101", "101", "111" }, ["V"] = { "101", "101", "101", "101", "010" },
  ["W"] = { "101", "101", "111", "111", "101" }, ["X"] = { "101", "101", "010", "101", "101" },
  ["Y"] = { "101", "101", "010", "010", "010" }, ["Z"] = { "111", "001", "010", "100", "111" },
  ["0"] = { "111", "101", "101", "101", "111" }, ["1"] = { "010", "110", "010", "010", "111" },
  ["2"] = { "110", "001", "010", "100", "111" }, ["3"] = { "110", "001", "010", "001", "110" },
  ["4"] = { "101", "101", "111", "001", "001" }, ["5"] = { "111", "100", "110", "001", "110" },
  ["6"] = { "011", "100", "111", "101", "111" }, ["7"] = { "111", "001", "010", "010", "010" },
  ["8"] = { "111", "101", "111", "101", "111" }, ["9"] = { "111", "101", "111", "001", "110" },
  [":"] = { "000", "010", "000", "010", "000" }, ["-"] = { "000", "000", "111", "000", "000" },
  ["_"] = { "000", "000", "000", "000", "111" }, ["("] = { "001", "010", "010", "010", "001" },
  [")"] = { "100", "010", "010", "010", "100" }, ["+"] = { "000", "010", "111", "010", "000" },
  ["/"] = { "001", "001", "010", "100", "100" }, [" "] = { "000", "000", "000", "000", "000" },
}

local function draw_text(img, text, x, y, scale, col)
  local s = text:upper()
  local cx = x
  for i = 1, #s do
    local g = FONT[s:sub(i, i)] or FONT[" "]
    for r = 1, 5 do
      local row = g[r]
      for c = 1, 3 do
        if row:sub(c, c) == "1" then
          for sy = 0, scale - 1 do
            for sx = 0, scale - 1 do
              local px, py = cx + (c - 1) * scale + sx, y + (r - 1) * scale + sy
              if px >= 0 and py >= 0 and px < img.width and py < img.height then img:drawPixel(px, py, col) end
            end
          end
        end
      end
    end
    cx = cx + 4 * scale
  end
end

local function fill_box(img, x, y, w, h, col)
  for py = y, y + h - 1 do
    if py >= 0 and py < img.height then
      for px = x, x + w - 1 do
        if px >= 0 and px < img.width then img:drawPixel(px, py, col) end
      end
    end
  end
end

local function draw_border(img, x, y, w, h, col)
  fill_box(img, x, y, w, 1, col)
  fill_box(img, x, y + h - 1, w, 1, col)
  fill_box(img, x, y, 1, h, col)
  fill_box(img, x + w - 1, y, 1, h, col)
end

local function blit_scaled(dst, src, ox, oy, scale)
  for y = 0, src.height - 1 do
    for x = 0, src.width - 1 do
      local p = src:getPixel(x, y)
      if pc.rgbaA(p) >= 128 then
        local out_p = rgba(pc.rgbaR(p), pc.rgbaG(p), pc.rgbaB(p), 255)
        for sy = 0, scale - 1 do
          for sx = 0, scale - 1 do
            local dx, dy = ox + x * scale + sx, oy + y * scale + sy
            if dx >= 0 and dy >= 0 and dx < dst.width and dy < dst.height then dst:drawPixel(dx, dy, out_p) end
          end
        end
      end
    end
  end
end

local function load_sp(id)
  local p = lib.join_path(palettes.repo_root, "mods/core/sprites/" .. id .. ".png")
  local s = app.open(p)
  if not s then error("cannot open " .. p) end
  local img = lib.composite_visible(s, 1, true)
  s:close()
  return img
end

local function save_png(img, path)
  lib.ensure_dir(lib.dirname(path))
  local s = Sprite(img.width, img.height, ColorMode.RGB)
  local cel = s.layers[1]:cel(1)
  if cel then cel.image = img; cel.position = Point(0, 0) else s:newCel(s.layers[1], 1, img, Point(0, 0)) end
  s:saveAs(path)
  s:close()
  print("SHEET: " .. lib.normalize_path(path) .. string.format(" (%dx%d)", img.width, img.height))
end

local function short_label(s, max_chars)
  if #s <= max_chars then return s end
  return s:sub(1, max_chars)
end

local function render_grid(filename, title, items, cols, cell_w, cell_h, scale, opts)
  local o = opts or {}
  local rows = math.ceil(#items / cols)
  local pad = 12
  local hdr = 34
  local W = pad * 2 + cols * cell_w
  local H = hdr + pad + rows * cell_h + pad
  local img = Image(W, H, ColorMode.RGB)
  local bg = rgba(22, 20, 32)
  local cell_bg = o.cell_bg or rgba(40, 37, 54)
  local cell_bdr = rgba(78, 70, 102)
  local gold = rgba(242, 200, 91)
  local text_col = rgba(225, 220, 240)
  img:clear(bg)
  draw_text(img, title, pad, 10, 2, gold)

  for i, entry in ipairs(items) do
    local id = type(entry) == "table" and entry.id or entry
    local lbl = type(entry) == "table" and (entry.label or id) or id
    local r = math.floor((i - 1) / cols)
    local c = (i - 1) % cols
    local x0 = pad + c * cell_w + 3
    local y0 = hdr + r * cell_h + 3
    local cw = cell_w - 6
    local ch = cell_h - 6
    fill_box(img, x0, y0, cw, ch, cell_bg)
    draw_border(img, x0, y0, cw, ch, cell_bdr)

    local sp = load_sp(id)
    local sw = sp.width * scale
    local sh = sp.height * scale
    local sx = x0 + math.floor((cw - sw) / 2)
    local sy = y0 + math.floor((ch - 14 - sh) / 2)
    if o.composite_on then
      blit_scaled(img, o.composite_on, sx, sy, scale)
    end
    blit_scaled(img, sp, sx, sy, scale)
    local max_c = math.floor((cw - 6) / 4)
    draw_text(img, short_label(lbl, max_c), x0 + 4, y0 + ch - 9, 1, text_col)
  end
  save_png(img, lib.join_path(out_dir, filename))
end

local BOSSES = {
  { id = "nine_plume_astral_roc", label = "astral_roc 96" },
  { id = "star_iron_void_behemoth", label = "void_behemoth 96" },
  { id = "abyssal_nether_qilin", label = "nether_qilin 96" },
  { id = "primordial_jade_horn_dragon", label = "jade_dragon 96" },
  { id = "yao_king_herald", label = "yao_king_herald 96" },
  { id = "corpse_king", label = "corpse_king 72" },
  { id = "elder_spirit_boar", label = "spirit_boar 72" },
  { id = "astral_fiend", label = "astral_fiend 72" },
  { id = "fallen_star_monarch", label = "star_monarch 72" },
}

local GEAR_ITEMS = {
  "rusted_jian","ironwood_jian","spirit_iron_jian","azure_cloud_jian","frost_jade_jian","haotian_celestial_jian","nine_heavens_immortal_jian",
  "notched_dao","crimson_tiger_dao","black_wind_blood_dao","asura_cleaver_dao","demon_sovereign_dao","nether_shatter_dao",
  "bamboo_beating_staff","green_jade_dog_staff","arhat_zen_staff","constable_iron_spear","imperial_dragon_spear","heavy_iron_halberd","marshal_heaven_halberd","tianbing_star_halberd","bamboo_fishing_rod",
  "iron_rib_scholar_fan","phoenix_plume_fan","flying_needle","starlight_flying_needles","immortal_sword_pin_needles","throwing_stone","iron_palm_bracer_claws","void_behemoth_gauntlets","bronze_auxiliary_arm","prosthetic_limb","spirit_wood_leg","sword_box",
  "bamboo_hat","azure_cloud_coronet","celestial_jade_diadem","imperial_black_iron_helm","primordial_dragon_crown","vajra_monk_crown","yama_nether_crown","porcelain_fox_mask","silk_face_veil","thousand_faces_mask",
  "padded_robe","patched_beggar_coat","monastic_kasaya_robe","azure_cloud_dao_robe","black_wind_scale_coat","imperial_brigandine","empyrean_cloud_armor","nether_soul_shroud",
  "hemp_fist_wraps","leather_bracers","azure_sword_bracers","black_wind_spike_vambraces","imperial_iron_vambraces","vajra_copper_gauntlets","dragon_claw_armguards","celestial_gold_vambraces",
  "beggar_straw_shinwraps","cloth_travel_leggings","imperial_steel_greaves","vajra_bronze_greaves","qilin_scale_greaves",
  "straw_sandals","beggar_wind_sandals","cloud_step_boots","black_wind_raider_boots","astral_roc_feather_boots","nine_heavens_tread_boots",
  "hemp_rope_sash","vajra_prayer_sash","black_wind_skull_belt","imperial_tiger_tally_belt","haotian_jade_seal_sash","yama_karma_mirror_belt",
  "jade_clarity_pendant","dragon_pearl_waist_jade","tribulation_ward_jade","bodhi_prayer_beads",
  "copper_ward_ring","jade_storage_ring","cosmos_storage_ring","blood_jade_signet","ancient_soul_ring","nether_bone_ring","sword_heart_jade_ring","thunder_marrow_ring","spirit_gathering_band","primordial_dragon_band","empyrean_dao_sovereign_ring",
}

local CONSUMABLE_ITEMS = {
  "minor_healing_pill","qi_gathering_pill","marrow_pill","blood_tempering_pill","meridian_mending_pill","huaxing_veil_pill","crimson_core_elixir","crimson_dantian_usurper_pill","jade_lotus_rebirth_pill","heaven_opening_pill","nine_turn_nirvana_pill","hallucinogenic_pill_slag","captured_sentient_pill","bone_knitting_salve","jade_bone_sculpting_salve",
  "dried_spirit_herb","golden_mutant_spirit_herb","spirit_herb_seed","blood_ginseng","lingzhi","frost_lotus","thousand_year_lotus","meat_bun","braised_spirit_carp","spirit_carp","golden_whisker_catfish","ginseng_beast_broth","aged_spirit_wine","water_gourd","jade_pill_gourd","knotted_beggar_gourd","yao_blood_tub_essence",
  "rustic_breathing_manual","azure_cloud_manual","blood_furnace_manual","blood_roar_manual","crimson_slaughter_manual","dragon_elephant_manual","eight_extremities_manual","empyrean_canon_manual","star_plucking_manual","vajra_bell_manual","vajra_step_manual","weeping_jade_sutra","cloud_step_scroll","frost_needle_scroll","renewal_scroll","sword_qi_scroll","thunder_palm_scroll","tianji_jade_scroll","inscribed_jade_slip","jade_slip_manual","land_deed","item_ticket",
  "beast_contract_talisman","cloud_step_talisman","corpse_refining_talisman","lifespan_blood_curse_talisman","thunder_talisman","veil_cloak_talisman","fire_array_flag","water_array_flag","ward_array_flag","spirit_array_flag","sealing_array_flag","sealing_cage_flag","teleport_array_flag","trap_array_flag","lightning_rod_flag","illusion_banner","nine_chain_seal_banner","god_slaying_array_plate",
  "copper_cash","spirit_stone","mid_spirit_stone","high_spirit_stone","immortal_spirit_jade","spirit_iron_ore","heavenfall_star_iron","raw_bamboo_culm","raw_jade_boulder","raw_spirit_silk","raw_stone_chunk","raw_timber_log","polished_jade_slab","item_cloth_bolt","item_ingot","item_plank","item_stone_block","item_furniture_kit","whetstone","beast_core","golden_core","bloodline_essence","earth_fire_essence","sentient_beast_flame_seed","captive_nascent_soul","harvested_organ","bronze_puppet_core","cracked_alms_bowl","herb_satchel","storage_pouch","spirit_beast_bag","hundred_venom_gu_jar","jade_guqin_zither","pill_furnace","folding_spirit_skiff","wind_steed_bridle","black_iron_shackles","sealing_chains","blood_pit_tally","soul_cleansing_incense","sword_scar_stele","ancestral_spirit_tablet",
}

local FURN_NODES = {
  "furn_alarm_gong","furn_alchemy_tripod","furn_altar","furn_anvil","furn_armor_stand","furn_ascension_pool","furn_bagua_pill_furnace","furn_bath_tub","furn_bed","furn_biaoju_desk","furn_bonsai","furn_bookshelf","furn_brazier","furn_bulletin_board","furn_cage","furn_carpentry","furn_celestial_gate","furn_chest","furn_cooking_hearth","furn_door","furn_door_open","furn_drying_rack","furn_heart_mirror","furn_incense_brazier","furn_inscription_desk","furn_jade_bed","furn_kang_bed","furn_lantern","furn_lattice_door","furn_lion","furn_loom","furn_lotus_basin","furn_market_stall","furn_medicine_cabinet","furn_pedestal","furn_sawhorse","furn_screen","furn_sect_task_stele","furn_shop_sign","furn_smelter","furn_spirit_pillar","furn_step_debris","furn_stone_lock","furn_stonecutter","furn_straw_bed","furn_tea_table","furn_town_signpost","furn_trapdoor","furn_vanity_mirror","furn_vault_chest","furn_weapon_rack","furn_wine_rack","furn_wine_vat","furn_yaochi_peach_tree",
  "node_bamboo","node_fishing_spot","node_herb_patch","node_jade","node_ore","node_rock","node_tree",
}

local OVERWORLD = {
  "ow_plains","ow_bamboo_forest","ow_spirit_marsh","ow_river","ow_deep_water","ow_hills","ow_high_peaks","ow_snow_peaks","ow_spirit_valley","ow_road","ow_badlands_ash","ow_coastal_sand","ow_desert_dunes","ow_frozen_tundra","ow_miasma_jungle",
  "ow_market_town","ow_secret_realm","ow_beggar_camp","ow_village","ow_bandit_stronghold","ow_dongfu_estate","ow_herb_valley","ow_dragon_vein","ow_ancient_tomb","ow_qiyu_stele","ow_sealed_ruin","ow_bandit_raiders","ow_sect_patrol","ow_nemesis_hunter","ow_biaoju_caravan","ow_capital_ministry","ow_sect_forge_pill","ow_sect_quarters","ow_bandit_bastion",
  "ow_capital_gate","ow_capital_tower","ow_sect_hall","ow_forbidden_ground","ow_capital_palace","ow_monastery","ow_immortal_palace","ow_sect_gate",
}

local TILES_PROPS = {
  "floor","wall","stairs_up","stairs_down","dongfu_door","corpse","commander_cursor",
  "weeping_jade_caverns_floor","weeping_jade_caverns_wall","fallen_immortal_ruins_floor","fallen_immortal_ruins_wall",
  "river_village_floor","river_village_wall","market_town_floor","market_town_wall",
  "azure_cloud_sect_floor","azure_cloud_sect_wall","black_wind_stronghold_floor","black_wind_stronghold_wall",
  "misty_bamboo_forest_floor","misty_bamboo_forest_wall","jade_cloud_terrace_floor","jade_cloud_terrace_wall",
  "empyrean_palace_floor","empyrean_palace_wall","star_ruin_abyss_floor","star_ruin_abyss_wall",
  "jade_imperial_capital_floor","jade_imperial_capital_wall","mind_sea_arena_floor","mind_sea_arena_wall",
  "yellow_springs_diyu_floor","yellow_springs_diyu_wall",
  "tile_window","tile_paved_road","tile_wood_floor","tile_jade_floor","tile_bridge","tile_canal_water","tile_swift_river","tile_hot_spring",
  "formation_flag","meridian_sealing_chains","spirit_crop_sprout","talisman","technique_scroll",
}

local OVERLAYS = {
  "overlay_aura_demonic","overlay_aura_golden","overlay_aura_immortal","overlay_aura_mad",
  "overlay_extra_arm","overlay_hat_bamboo","overlay_mask_fox","overlay_mask_veil",
  "overlay_severed_arm","overlay_wep_sword","overlay_wep_sabre","overlay_wep_spear",
}

if mode == "bosses" or mode == "all" then
  render_grid("handcrafted_bosses_v2_9.png", "XIANLU 9 ENHANCED HANDCRAFTED BOSSES (2X)", BOSSES, 3, 218, 224, 2)
end
if mode == "gear" or mode == "all" then
  render_grid("handcrafted_items_gear_100.png", "XIANLU GEAR ITEMS (" .. #GEAR_ITEMS .. ") (2X)", GEAR_ITEMS, 10, 118, 122, 2)
end
if mode == "consumables" or mode == "all" then
  render_grid("handcrafted_items_consumables_106.png", "XIANLU CONSUMABLES & RELICS (" .. #CONSUMABLE_ITEMS .. ") (2X)", CONSUMABLE_ITEMS, 11, 114, 162, 2)
end
if mode == "furniture" or mode == "all" then
  render_grid("handcrafted_furniture_nodes_61.png", "XIANLU FURNITURE & NODES (" .. #FURN_NODES .. ") (2X)", FURN_NODES, 9, 118, 122, 2)
end
if mode == "overworld" or mode == "all" then
  render_grid("handcrafted_overworld_42.png", "XIANLU OVERWORLD TILES & LANDMARKS (" .. #OVERWORLD .. ") (2X)", OVERWORLD, 7, 124, 168, 2)
end
if mode == "tiles" or mode == "all" then
  local wanderer = load_sp("wanderer")
  -- Combined sheet: 46 tiles/props in top grid + 12 overlays composited on wanderer below
  local cols = 10
  local cell_w, cell_h = 114, 118
  local rows_t = math.ceil(#TILES_PROPS / cols)
  local rows_o = math.ceil(#OVERLAYS / cols)
  local pad, hdr = 12, 34
  local W = pad * 2 + cols * cell_w
  local H = hdr + rows_t * cell_h + 26 + rows_o * cell_h + pad
  local img = Image(W, H, ColorMode.RGB)
  img:clear(rgba(22, 20, 32))
  draw_text(img, "XIANLU TILES, PROPS (46) & HUMANOID OVERLAYS (12) (2X)", pad, 10, 2, rgba(242, 200, 91))
  for i, id in ipairs(TILES_PROPS) do
    local r = math.floor((i - 1) / cols)
    local c = (i - 1) % cols
    local x0 = pad + c * cell_w + 3
    local y0 = hdr + r * cell_h + 3
    fill_box(img, x0, y0, cell_w - 6, cell_h - 6, rgba(40, 37, 54))
    draw_border(img, x0, y0, cell_w - 6, cell_h - 6, rgba(78, 70, 102))
    local sp = load_sp(id)
    blit_scaled(img, sp, x0 + math.floor((cell_w - 6 - 96) / 2), y0 + 2, 2)
    draw_text(img, short_label(id, 24), x0 + 4, y0 + cell_h - 15, 1, rgba(225, 220, 240))
  end
  local oy_base = hdr + rows_t * cell_h + 6
  draw_text(img, "OVERLAYS COMPOSITED ON WANDERER (RIG CHECK)", pad, oy_base, 2, rgba(127, 216, 232))
  for i, id in ipairs(OVERLAYS) do
    local r = math.floor((i - 1) / cols)
    local c = (i - 1) % cols
    local x0 = pad + c * cell_w + 3
    local y0 = oy_base + 22 + r * cell_h + 3
    fill_box(img, x0, y0, cell_w - 6, cell_h - 6, rgba(40, 37, 54))
    draw_border(img, x0, y0, cell_w - 6, cell_h - 6, rgba(78, 70, 102))
    local sp = load_sp(id)
    local sx = x0 + math.floor((cell_w - 6 - 96) / 2)
    blit_scaled(img, wanderer, sx, y0 + 2, 2)
    blit_scaled(img, sp, sx, y0 + 2, 2)
    draw_text(img, short_label(id:gsub("^overlay_", ""), 24), x0 + 4, y0 + cell_h - 15, 1, rgba(225, 220, 240))
  end
  save_png(img, lib.join_path(out_dir, "handcrafted_tiles_overlays_58.png"))
end
