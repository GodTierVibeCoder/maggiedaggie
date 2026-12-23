-- Renders high-res Before vs After showcase sheet + cloth_ramp tint verification for Batch 2.
-- Outputs:
--   batch2_player_origins_npcs.png (18 pairs at 3x zoom, 3 cols x 6 rows)
--   batch2_cloth_ramp_check.png    (4 humanoid sprites under 5 cloth_ramp_* dye palettes)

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
local old_dir = app.params["old_dir"]
if not out_dir or out_dir == "" or not old_dir or old_dir == "" then
  error("render_batch2_showcase.lua: requires --script-param out_dir=<p> and old_dir=<p>")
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
  ["+"] = { "000", "010", "111", "010", "000" }, [" "] = { "000", "000", "000", "000", "000" },
}

local function draw_text(img, text, x, y, scale, col)
  local s = text:upper()
  local cx = x
  for i = 1, #s do
    local glyph = FONT[s:sub(i, i)] or FONT[" "]
    for r = 1, 5 do
      local row = glyph[r]
      for c = 1, 3 do
        if row:sub(c, c) == "1" then
          for sy = 0, scale - 1 do
            for sx = 0, scale - 1 do
              local px, py = cx + (c - 1) * scale + sx, y + (r - 1) * scale + sy
              if px >= 0 and py >= 0 and px < img.width and py < img.height then
                img:drawPixel(px, py, col)
              end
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
            if dx >= 0 and dy >= 0 and dx < dst.width and dy < dst.height then
              dst:drawPixel(dx, dy, out_p)
            end
          end
        end
      end
    end
  end
end

local function load_img(path)
  local s = app.open(path)
  if not s then error("cannot open " .. tostring(path)) end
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
local card = rgba(32, 37, 54)
local border_old = rgba(74, 82, 114)
local border_new = rgba(224, 184, 96)
local text_gold = rgba(242, 200, 91)
local text_cyan = rgba(127, 216, 232)
local text_sub = rgba(154, 174, 198)
local text_hi = rgba(244, 239, 224)

-- ----------------------------------------------------------------------------
-- 1. batch2_player_origins_npcs.png (18 pairs, 3 cols x 6 rows, 3x zoom)
-- ----------------------------------------------------------------------------
local entries = {
  { id = "wanderer", label = "WANDERER" },
  { id = "player_yao_beast", label = "YAO BEAST" },
  { id = "player_sword_spirit", label = "SWORD SPIRIT" },
  { id = "player_jiangshi", label = "JIANGSHI" },
  { id = "player_plant_spirit", label = "PLANT SPIRIT" },
  { id = "player_automaton", label = "AUTOMATON" },
  { id = "player_heart_demon", label = "HEART DEMON" },
  { id = "villager", label = "VILLAGER" },
  { id = "village_elder", label = "VILLAGE ELDER" },
  { id = "merchant", label = "MERCHANT" },
  { id = "herbalist", label = "HERBALIST" },
  { id = "blacksmith", label = "BLACKSMITH" },
  { id = "tavern_innkeeper", label = "INNKEEPER" },
  { id = "wandering_physician", label = "PHYSICIAN" },
  { id = "sect_disciple", label = "SECT DISCIPLE" },
  { id = "sect_elder", label = "SECT ELDER" },
  { id = "monastic_monk", label = "MONASTIC MONK" },
  { id = "beggar_gaibang", label = "GAIBANG ELDER" },
}

do
  local cols = 3
  local zoom = 3
  local box_size = 154
  local pair_w = box_size * 2 + 10
  local card_h = box_size + 32
  local pad = 14
  local header_h = 72
  local rows = math.ceil(#entries / cols)
  local W = pad + cols * (pair_w + pad)
  local H = header_h + rows * (card_h + pad) + pad
  local canvas = Image(W, H, ColorMode.RGB)
  canvas:clear(bg)
  draw_text(canvas, "BATCH 2: PLAYER, ORIGINS, AND NPCS (OLD VS HYBRID)", pad, 16, 3, text_gold)
  draw_text(canvas, "18 SPRITES AT 48X48 (3X ZOOM) WITH LIVE CLOTH RAMP SUPPORT", pad, 40, 2, text_sub)

  for idx, entry in ipairs(entries) do
    local col = (idx - 1) % cols
    local row = math.floor((idx - 1) / cols)
    local cx = pad + col * (pair_w + pad)
    local cy = header_h + row * (card_h + pad)

    draw_text(canvas, entry.label, cx + 2, cy, 2, text_hi)
    local old_img = load_img(lib.join_path(old_dir, entry.id .. ".png"))
    local new_img = load_img(lib.join_path(palettes.repo_root, "mods/core/sprites/" .. entry.id .. ".png"))

    local by = cy + 16
    fill_box(canvas, cx, by, box_size, box_size, card)
    draw_border(canvas, cx, by, box_size, box_size, border_old)
    blit_scaled(canvas, old_img, cx + 5, by + 5, zoom)
    draw_text(canvas, "OLD", cx + 6, by + box_size - 12, 1, text_sub)

    local nx = cx + box_size + 10
    fill_box(canvas, nx, by, box_size, box_size, card)
    draw_border(canvas, nx, by, box_size, box_size, border_new)
    blit_scaled(canvas, new_img, nx + 5, by + 5, zoom)
    draw_text(canvas, "NEW", nx + 6, by + box_size - 12, 1, text_gold)
  end

  save_png(canvas, lib.join_path(out_dir, "batch2_player_origins_npcs.png"))
end

-- ----------------------------------------------------------------------------
-- 2. batch2_cloth_ramp_check.png (simulates crates/frontend/src/sprites.rs cloth_ramp_*)
-- ----------------------------------------------------------------------------
do
  local ramp_targets = {
    { label = "BASE (12-15)", slots = { 12, 13, 14, 15 } },
    { label = "INDIGO (0)", slots = { 5, 6, 7, 14 } },
    { label = "CRIMSON (1)", slots = { 24, 25, 26, 27 } },
    { label = "EMERALD (2)", slots = { 16, 17, 18, 19 } },
    { label = "GOLD (5)", slots = { 10, 28, 29, 31 } },
  }
  local tint_sprites = {
    { id = "wanderer", label = "WANDERER" },
    { id = "villager", label = "VILLAGER" },
    { id = "sect_disciple", label = "SECT DISCIPLE" },
    { id = "sect_elder", label = "SECT ELDER" },
  }
  local zoom = 3
  local cell = 152
  local pad = 12
  local label_w = 154
  local header_h = 70
  local W = pad + label_w + #ramp_targets * (cell + pad)
  local H = header_h + #tint_sprites * (cell + pad) + pad
  local canvas = Image(W, H, ColorMode.RGB)
  canvas:clear(bg)
  draw_text(canvas, "LIVE CLOTH RAMP TINT CHECK (SLOTS 12-15)", pad, 16, 3, text_cyan)
  draw_text(canvas, "MATCHES CRATES/FRONTEND/SRC/SPRITES.RS CLOTH_RAMP LOGIC", pad, 40, 2, text_sub)

  for c, rt in ipairs(ramp_targets) do
    local cx = pad + label_w + (c - 1) * (cell + pad)
    draw_text(canvas, rt.label, cx + 6, header_h - 16, 2, text_hi)
  end

  local function apply_cloth_ramp(img, target_slots)
    local out = Image(img.width, img.height, ColorMode.RGB)
    out:clear(rgba(0, 0, 0, 0))
    for y = 0, img.height - 1 do
      for x = 0, img.width - 1 do
        local p = img:getPixel(x, y)
        if pc.rgbaA(p) >= 128 then
          local slot1 = lib.nearest_slot(pc.rgbaR(p), pc.rgbaG(p), pc.rgbaB(p), ref)
          local slot0 = slot1 - 1
          if slot0 >= 12 and slot0 <= 15 then
            local rep = ref[target_slots[slot0 - 11] + 1]
            out:drawPixel(x, y, rgba(rep.r, rep.g, rep.b, 255))
          else
            out:drawPixel(x, y, rgba(pc.rgbaR(p), pc.rgbaG(p), pc.rgbaB(p), 255))
          end
        end
      end
    end
    return out
  end

  for r, sp in ipairs(tint_sprites) do
    local ry = header_h + (r - 1) * (cell + pad)
    draw_text(canvas, sp.label, pad + 4, ry + 68, 2, text_hi)
    local src_img = load_img(lib.join_path(palettes.repo_root, "mods/core/sprites/" .. sp.id .. ".png"))
    for c, rt in ipairs(ramp_targets) do
      local cx = pad + label_w + (c - 1) * (cell + pad)
      fill_box(canvas, cx, ry, cell, cell, card)
      draw_border(canvas, cx, ry, cell, cell, border_old)
      blit_scaled(canvas, apply_cloth_ramp(src_img, rt.slots), cx + 4, ry + 4, zoom)
    end
  end

  save_png(canvas, lib.join_path(out_dir, "batch2_cloth_ramp_check.png"))
end
