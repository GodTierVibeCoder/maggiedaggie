-- Renders 3 crisp studio showcase sheets covering ALL 55 handcrafted sprites + live cloth_ramp dye check:
--   1. handcrafted_bosses_8.png           (4x 96x96 apex + 4x 72x72 major bosses at 2x zoom + 1x badge)
--   2. handcrafted_humanoids_35.png       (all 35 humanoids/origins/NPCs at 2x zoom in 7x5 grid)
--   3. handcrafted_creatures_relics_12.png (12 creatures/cart/relics at 3x zoom + cloth_ramp strip)

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local base_dir = this_dir()
local lib = dofile(base_dir .. "/../xianlu_lib.lua")
local palettes = lib.load_palettes(base_dir)
local ref = palettes.reference
local pc = app.pixelColor

local out_dir = app.params["out_dir"]
if not out_dir or out_dir == "" then
  error("render_handcrafted_sheets.lua: missing --script-param out_dir=<path>")
end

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
  ["("] = { "001", "010", "010", "010", "001" }, [")"] = { "100", "010", "010", "010", "100" },
  ["+"] = { "000", "010", "111", "010", "000" }, ["%"] = { "101", "001", "010", "100", "101" },
  [" "] = { "000", "000", "000", "000", "000" },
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
  print("RENDERED: " .. lib.normalize_path(path) .. string.format(" (%dx%d)", img.width, img.height))
end

local bg = rgba(20, 23, 35)
local card = rgba(33, 38, 56)
local inset = rgba(44, 50, 72)
local border_col = rgba(76, 84, 114)
local border_gold = rgba(242, 200, 91)
local border_cyan = rgba(127, 216, 232)
local text_hi = rgba(244, 239, 224)
local text_sub = rgba(154, 174, 198)

-- 1. handcrafted_bosses_8.png
do
  local bosses = {
    { id = "nine_plume_astral_roc", label = "ASTRAL ROC" },
    { id = "star_iron_void_behemoth", label = "VOID BEHEMOTH" },
    { id = "abyssal_nether_qilin", label = "NETHER QILIN" },
    { id = "primordial_jade_horn_dragon", label = "JADE DRAGON" },
    { id = "corpse_king", label = "CORPSE KING" },
    { id = "elder_spirit_boar", label = "SPIRIT BOAR" },
    { id = "astral_fiend", label = "ASTRAL FIEND" },
    { id = "fallen_star_monarch", label = "FALLEN MONARCH" },
  }
  local cols, pad, cell_w, cell_h, header_h = 4, 14, 228, 226, 76
  local rows = math.ceil(#bosses / cols)
  local W = pad + cols * (cell_w + pad)
  local H = header_h + rows * (cell_h + pad) + pad
  local img = Image(W, H, ColorMode.RGB); img:clear(bg)
  draw_text(img, "100% HANDCRAFTED BOSSES (ZERO AI)", pad, 16, 3, border_gold)
  draw_text(img, "4X 96X96 APEX BOSSES + 4X 72X72 GUARDIANS (2X ZOOM)", pad, 40, 2, text_sub)
  for i, b in ipairs(bosses) do
    local col = (i - 1) % cols; local row = math.floor((i - 1) / cols)
    local cx = pad + col * (cell_w + pad); local cy = header_h + row * (cell_h + pad)
    fill_box(img, cx, cy, cell_w, cell_h, card); draw_border(img, cx, cy, cell_w, cell_h, (row == 0) and border_gold or border_cyan)
    local sp = load_sp(b.id)
    local sw, sh = sp.width * 2, sp.height * 2
    blit_scaled(img, sp, cx + math.floor((cell_w - sw) / 2), cy + 16 + math.floor((cell_h - 32 - sh) / 2), 2)
    draw_text(img, b.label, cx + 8, cy + 8, 2, text_hi)
    draw_text(img, string.format("%dX%d", sp.width, sp.height), cx + cell_w - 48, cy + cell_h - 14, 1, text_sub)
  end
  save_png(img, lib.join_path(out_dir, "handcrafted_bosses_8.png"))
end

-- 2. handcrafted_humanoids_35.png (7x5 grid at 2x zoom)
do
  local hums = {
    { "wanderer", "WANDERER" }, { "player_yao_beast", "YAO BEAST" }, { "player_sword_spirit", "SWORD SPIRIT" },
    { "player_jiangshi", "JIANGSHI" }, { "player_plant_spirit", "PLANT SPIRIT" }, { "player_automaton", "AUTOMATON" },
    { "player_heart_demon", "HEART DEMON" },
    { "villager", "VILLAGER" }, { "village_elder", "V. ELDER" }, { "herbalist", "HERBALIST" },
    { "blacksmith", "BLACKSMITH" }, { "merchant", "MERCHANT" }, { "tavern_innkeeper", "INNKEEPER" },
    { "wandering_physician", "PHYSICIAN" },
    { "roving_caravan", "CARAVAN" }, { "sect_disciple", "DISCIPLE" }, { "sect_elder", "SECT ELDER" },
    { "monastic_monk", "MONK ABBOT" }, { "monastic_disciple", "MONK DISC." }, { "beggar_gaibang", "GAIBANG" },
    { "beggar_disciple", "BEGGAR" },
    { "jade_sovereign_haotian", "HAOTIAN" }, { "heavenly_enforcer", "ENFORCER" }, { "tianbing_soldier", "TIANBING" },
    { "censorate_inquisitor", "INQUISITOR" }, { "imperial_guard", "IMP. GUARD" }, { "constable_catcher", "CONSTABLE" },
    { "bandit_chief", "BANDIT CH." },
    { "jackal_bandit", "JACKAL" }, { "masked_cutthroat", "CUTTHROAT" }, { "masked_elder_assassin", "ASSASSIN" },
    { "shadow_broker", "BROKER" }, { "jianghu_impostor", "IMPOSTOR" }, { "sealed_ancient_cultivator", "ANCIENT" },
    { "natal_soul_avatar", "SOUL AVATAR" },
  }
  local cols, pad, cell_w, cell_h, header_h = 7, 10, 118, 126, 72
  local rows = math.ceil(#hums / cols)
  local W = pad + cols * (cell_w + pad)
  local H = header_h + rows * (cell_h + pad) + pad
  local img = Image(W, H, ColorMode.RGB); img:clear(bg)
  draw_text(img, "100% HANDCRAFTED HUMANOIDS, ORIGINS, AND NPCS (35)", pad, 16, 3, border_cyan)
  draw_text(img, "48X48 CURVED CHIBI-RPG RIG (2X ZOOM) - ZERO AI", pad, 40, 2, text_sub)
  for i, h in ipairs(hums) do
    local col = (i - 1) % cols; local row = math.floor((i - 1) / cols)
    local cx = pad + col * (cell_w + pad); local cy = header_h + row * (cell_h + pad)
    fill_box(img, cx, cy, cell_w, cell_h, card); draw_border(img, cx, cy, cell_w, cell_h, (i <= 7) and border_gold or border_col)
    local sp = load_sp(h[1])
    blit_scaled(img, sp, cx + 11, cy + 16, 2)
    draw_text(img, h[2], cx + 6, cy + 6, 1, text_hi)
  end
  save_png(img, lib.join_path(out_dir, "handcrafted_humanoids_35.png"))
end

-- 3. handcrafted_creatures_relics_12.png (12 sprites at 3x zoom + cloth_ramp strip)
do
  local list = {
    { "bronze_puppet", "BRONZE PUPPET" }, { "bronze_spider", "BRONZE SPIDER" }, { "lantern_moth", "LANTERN MOTH" },
    { "moss_jiangshi", "MOSS JIANGSHI" }, { "sword_spirit_sentinel", "SWORD SPIRIT" }, { "tribulation_spirit", "TRIB. SPIRIT" },
    { "heart_demon_shadow", "HEART DEMON" }, { "sentient_pill", "SENTIENT PILL" }, { "spirit_ox_cart", "SPIRIT OX CART" },
    { "starfall_heaven_jian", "STARFALL JIAN" }, { "dragon_scale_war_robe", "DRAGON ROBE" }, { "yama_soul_judge_staff", "YAMA STAFF" },
  }
  local cols, pad, cell_w, cell_h, header_h = 4, 12, 168, 174, 72
  local rows = math.ceil(#list / cols)
  local strip_h = 160
  local W = pad + cols * (cell_w + pad)
  local H = header_h + rows * (cell_h + pad) + strip_h + pad
  local img = Image(W, H, ColorMode.RGB); img:clear(bg)
  draw_text(img, "100% HANDCRAFTED CREATURES, CART, AND RELICS (12)", pad, 16, 3, border_gold)
  draw_text(img, "48X48 LAYERED ASEPRITE ART (3X ZOOM) + LIVE DYE CHECK", pad, 40, 2, text_sub)
  for i, it in ipairs(list) do
    local col = (i - 1) % cols; local row = math.floor((i - 1) / cols)
    local cx = pad + col * (cell_w + pad); local cy = header_h + row * (cell_h + pad)
    fill_box(img, cx, cy, cell_w, cell_h, card); draw_border(img, cx, cy, cell_w, cell_h, (i >= 10) and border_gold or border_cyan)
    local sp = load_sp(it[1])
    blit_scaled(img, sp, cx + 12, cy + 20, 3)
    draw_text(img, it[2], cx + 8, cy + 8, 2, text_hi)
  end

  -- Bottom strip: cloth_ramp_* check for wanderer & sect_elder
  local sy = header_h + rows * (cell_h + pad) + 6
  draw_text(img, "LIVE SECT DYE CHECK (SLOTS 12-15 -> WHITE HAIR/EYES PROTECTED IN SLOT 31)", pad, sy, 2, border_cyan)
  local ramps = {
    { "BASE", { 12, 13, 14, 15 } },
    { "INDIGO", { 5, 6, 7, 14 } },
    { "CRIMSON", { 24, 25, 26, 27 } },
    { "EMERALD", { 16, 17, 18, 19 } },
    { "GOLD", { 10, 28, 29, 31 } },
  }
  local function dye(src, slots)
    local o = Image(src.width, src.height, ColorMode.RGB); o:clear(rgba(0, 0, 0, 0))
    for y = 0, src.height - 1 do
      for x = 0, src.width - 1 do
        local p = src:getPixel(x, y)
        if pc.rgbaA(p) >= 128 then
          local s0 = lib.nearest_slot(pc.rgbaR(p), pc.rgbaG(p), pc.rgbaB(p), ref) - 1
          if s0 >= 12 and s0 <= 15 then
            local rep = ref[slots[s0 - 11] + 1]
            o:drawPixel(x, y, rgba(rep.r, rep.g, rep.b, 255))
          else
            o:drawPixel(x, y, rgba(pc.rgbaR(p), pc.rgbaG(p), pc.rgbaB(p), 255))
          end
        end
      end
    end
    return o
  end
  local w_sp = load_sp("wanderer")
  local e_sp = load_sp("sect_elder")
  for idx, r in ipairs(ramps) do
    local rx = pad + (idx - 1) * 142
    fill_box(img, rx, sy + 20, 132, 120, inset); draw_border(img, rx, sy + 20, 132, 120, border_col)
    draw_text(img, r[1], rx + 8, sy + 26, 1, text_hi)
    blit_scaled(img, dye(w_sp, r[2]), rx - 14, sy + 36, 2)
    blit_scaled(img, dye(e_sp, r[2]), rx + 46, sy + 36, 2)
  end
  save_png(img, lib.join_path(out_dir, "handcrafted_creatures_relics_12.png"))
end
