-- Renders crisp pixel-exact comparison sheets for Xianlu Aseprite sprite prototypes:
--   1. proto_before_after_grid.png (Old vs Proto A Layered vs Proto B Hybrid, 4x + 1x)
--   2. proto_biome_recolors.png    (Proto A recolored across 4 Xianlu biomes)
--   3. proto_anim_strip.png        (4 animation frames of animated Proto A sprites)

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
  error("render_comparison_sheets.lua: missing required --script-param out_dir=<path>")
end

local function hex_px(r, g, b, a)
  return pc.rgba(r, g, b, a or 255)
end

-- Tiny crisp 3x5 pixel bitmap font (uppercase, digits, punctuation).
local FONT = {
  ["A"] = { "010", "101", "111", "101", "101" },
  ["B"] = { "110", "101", "110", "101", "110" },
  ["C"] = { "011", "100", "100", "100", "011" },
  ["D"] = { "110", "101", "101", "101", "110" },
  ["E"] = { "111", "100", "110", "100", "111" },
  ["F"] = { "111", "100", "110", "100", "100" },
  ["G"] = { "011", "100", "101", "101", "011" },
  ["H"] = { "101", "101", "111", "101", "101" },
  ["I"] = { "111", "010", "010", "010", "111" },
  ["J"] = { "001", "001", "001", "101", "010" },
  ["K"] = { "101", "101", "110", "101", "101" },
  ["L"] = { "100", "100", "100", "100", "111" },
  ["M"] = { "101", "111", "111", "101", "101" },
  ["N"] = { "111", "101", "101", "101", "101" },
  ["O"] = { "010", "101", "101", "101", "010" },
  ["P"] = { "110", "101", "110", "100", "100" },
  ["Q"] = { "010", "101", "101", "111", "011" },
  ["R"] = { "110", "101", "110", "101", "101" },
  ["S"] = { "011", "100", "010", "001", "110" },
  ["T"] = { "111", "010", "010", "010", "010" },
  ["U"] = { "101", "101", "101", "101", "111" },
  ["V"] = { "101", "101", "101", "101", "010" },
  ["W"] = { "101", "101", "111", "111", "101" },
  ["X"] = { "101", "101", "010", "101", "101" },
  ["Y"] = { "101", "101", "010", "010", "010" },
  ["Z"] = { "111", "001", "010", "100", "111" },
  ["0"] = { "111", "101", "101", "101", "111" },
  ["1"] = { "010", "110", "010", "010", "111" },
  ["2"] = { "110", "001", "010", "100", "111" },
  ["3"] = { "110", "001", "010", "001", "110" },
  ["4"] = { "101", "101", "111", "001", "001" },
  ["5"] = { "111", "100", "110", "001", "110" },
  ["6"] = { "011", "100", "111", "101", "111" },
  ["7"] = { "111", "001", "010", "010", "010" },
  ["8"] = { "111", "101", "111", "101", "111" },
  ["9"] = { "111", "101", "111", "001", "110" },
  [":"] = { "000", "010", "000", "010", "000" },
  ["-"] = { "000", "000", "111", "000", "000" },
  ["_"] = { "000", "000", "000", "000", "111" },
  ["/"] = { "001", "001", "010", "100", "100" },
  ["("] = { "001", "010", "010", "010", "001" },
  [")"] = { "100", "010", "010", "010", "100" },
  ["+"] = { "000", "010", "111", "010", "000" },
  ["."] = { "000", "000", "000", "000", "010" },
  [" "] = { "000", "000", "000", "000", "000" },
}

local function draw_text(img, text, x, y, scale, color_px)
  local s = text:upper()
  local cx = x
  for i = 1, #s do
    local ch = s:sub(i, i)
    local glyph = FONT[ch] or FONT[" "]
    for row = 1, 5 do
      local line = glyph[row]
      for col = 1, 3 do
        if line:sub(col, col) == "1" then
          for sy = 0, scale - 1 do
            for sx = 0, scale - 1 do
              local px = cx + (col - 1) * scale + sx
              local py = y + (row - 1) * scale + sy
              if px >= 0 and py >= 0 and px < img.width and py < img.height then
                img:drawPixel(px, py, color_px)
              end
            end
          end
        end
      end
    end
    cx = cx + 4 * scale
  end
end

local function fill_box(img, x, y, w, h, color_px)
  for py = y, y + h - 1 do
    if py >= 0 and py < img.height then
      for px = x, x + w - 1 do
        if px >= 0 and px < img.width then
          img:drawPixel(px, py, color_px)
        end
      end
    end
  end
end

local function draw_border(img, x, y, w, h, color_px)
  fill_box(img, x, y, w, 1, color_px)
  fill_box(img, x, y + h - 1, w, 1, color_px)
  fill_box(img, x, y, 1, h, color_px)
  fill_box(img, x + w - 1, y, 1, h, color_px)
end

local function blit_scaled(dst, src, ox, oy, scale)
  for y = 0, src.height - 1 do
    for x = 0, src.width - 1 do
      local px = src:getPixel(x, y)
      if pc.rgbaA(px) >= 128 then
        local out_px = hex_px(pc.rgbaR(px), pc.rgbaG(px), pc.rgbaB(px), 255)
        for sy = 0, scale - 1 do
          for sx = 0, scale - 1 do
            local dx = ox + x * scale + sx
            local dy = oy + y * scale + sy
            if dx >= 0 and dy >= 0 and dx < dst.width and dy < dst.height then
              dst:drawPixel(dx, dy, out_px)
            end
          end
        end
      end
    end
  end
end

local function load_frame(path, frame_num)
  local s = app.open(path)
  if not s then
    error("Failed to open " .. tostring(path))
  end
  local img = lib.composite_visible(s, frame_num or 1, true)
  local nf = #s.frames
  s:close()
  return img, nf
end

local function save_png(img, path)
  lib.ensure_dir(lib.dirname(path))
  local s = Sprite(img.width, img.height, ColorMode.RGB)
  local cel = s.layers[1]:cel(1)
  if cel then
    cel.image = img
    cel.position = Point(0, 0)
  else
    s:newCel(s.layers[1], 1, img, Point(0, 0))
  end
  s:saveAs(path)
  s:close()
  print("RENDERED: " .. lib.normalize_path(path) .. string.format(" (%dx%d)", img.width, img.height))
end

local items = {
  { id = "starfall_heaven_jian", label = "STARFALL JIAN" },
  { id = "dragon_scale_war_robe", label = "DRAGON ROBE" },
  { id = "yama_soul_judge_staff", label = "YAMA STAFF" },
  { id = "bronze_puppet", label = "BRONZE PUPPET" },
}

local bg_dark = hex_px(20, 23, 35)
local card_bg = hex_px(33, 38, 56)
local card_inset = hex_px(44, 50, 72)
local border_col = hex_px(69, 77, 108)
local border_gold = hex_px(214, 178, 92)
local text_hi = hex_px(244, 239, 224)
local text_sub = hex_px(150, 176, 198)
local text_cyan = hex_px(127, 216, 232)

-- ----------------------------------------------------------------------------
-- 1. proto_before_after_grid.png
-- ----------------------------------------------------------------------------
do
  local zoom = 4
  local cell_w = 228
  local cell_h = 224
  local label_w = 180
  local pad = 16
  local header_h = 84
  local cols = 3
  local W = pad + label_w + cols * (cell_w + pad)
  local H = header_h + #items * (cell_h + pad) + pad

  local canvas = Image(W, H, ColorMode.RGB)
  canvas:clear(bg_dark)

  draw_text(canvas, "XIANLU SPRITE PROTOTYPES: OLD VS ASEPRITE", pad, 16, 3, border_gold)
  draw_text(canvas, "4X ZOOM + 1X ACTUAL SIZE CORNER PREVIEW", pad, 38, 2, text_sub)

  local col_headers = { "CURRENT (OLD)", "PROTO A: LAYERED", "PROTO B: HYBRID" }
  local col_colors = { text_sub, text_cyan, border_gold }
  for c = 1, cols do
    local cx = pad + label_w + (c - 1) * (cell_w + pad)
    draw_text(canvas, col_headers[c], cx + 8, header_h - 18, 2, col_colors[c])
  end

  for r, item in ipairs(items) do
    local ry = header_h + (r - 1) * (cell_h + pad)
    draw_text(canvas, item.label, pad + 4, ry + 96, 2, text_hi)
    draw_text(canvas, "48X48", pad + 4, ry + 114, 2, text_sub)

    local paths = {
      lib.join_path(palettes.repo_root, "mods/core/sprites/" .. item.id .. ".png"),
      lib.join_path(palettes.repo_root, "art/aseprite/_prototypes/" .. item.id .. "_v2.aseprite"),
      lib.join_path(palettes.repo_root, "art/aseprite/_prototypes/" .. item.id .. "_hybrid.aseprite"),
    }

    for c = 1, cols do
      local cx = pad + label_w + (c - 1) * (cell_w + pad)
      fill_box(canvas, cx, ry, cell_w, cell_h, card_bg)
      draw_border(canvas, cx, ry, cell_w, cell_h, (c == 1) and border_col or ((c == 2) and text_cyan or border_gold))

      local spr_img = load_frame(paths[c], 1)
      -- 4x zoomed sprite centered slightly left to leave room for 1x corner badge
      blit_scaled(canvas, spr_img, cx + 10, ry + 16, zoom)

      -- 1x actual-size preview pill in bottom-right corner
      local bx = cx + cell_w - 58
      local by = ry + cell_h - 60
      fill_box(canvas, bx, by, 52, 54, card_inset)
      draw_border(canvas, bx, by, 52, 54, border_col)
      blit_scaled(canvas, spr_img, bx + 2, by + 2, 1)
    end
  end

  save_png(canvas, lib.join_path(out_dir, "proto_before_after_grid.png"))
end

-- ----------------------------------------------------------------------------
-- 2. proto_biome_recolors.png
-- ----------------------------------------------------------------------------
do
  local target_biomes = {
    { id = "weeping_jade_caverns", label = "WEEPING JADE" },
    { id = "azure_cloud_sect", label = "AZURE CLOUD" },
    { id = "empyrean_palace", label = "EMPYREAN" },
    { id = "yellow_springs_diyu", label = "DIYU SPRINGS" },
  }
  local biome_map = {}
  for _, b in ipairs(palettes.biomes) do
    biome_map[b.id] = b
  end

  local zoom = 3
  local cell = 160
  local pad = 14
  local header_h = 80
  local label_w = 166
  local W = pad + label_w + #target_biomes * (cell + pad)
  local H = header_h + #items * (cell + pad) + pad

  local canvas = Image(W, H, ColorMode.RGB)
  canvas:clear(bg_dark)

  draw_text(canvas, "LIVE BIOME PALETTE RECOLOR CHECK (PROTO A)", pad, 16, 3, text_cyan)
  draw_text(canvas, "EXACT 32-COLOR SLOT MAPPING ON REAL BIOME BACKGROUNDS", pad, 38, 2, text_sub)

  for c, tb in ipairs(target_biomes) do
    local cx = pad + label_w + (c - 1) * (cell + pad)
    draw_text(canvas, tb.label, cx + 6, header_h - 16, 2, text_hi)
  end

  for r, item in ipairs(items) do
    local ry = header_h + (r - 1) * (cell + pad)
    draw_text(canvas, item.label, pad + 4, ry + 72, 2, text_hi)
    local src_img = load_frame(lib.join_path(palettes.repo_root, "art/aseprite/_prototypes/" .. item.id .. "_v2.aseprite"), 1)

    for c, tb in ipairs(target_biomes) do
      local biome = biome_map[tb.id]
      if not biome then
        error("Biome not found: " .. tb.id)
      end
      local cx = pad + label_w + (c - 1) * (cell + pad)
      local bcol = biome.colors[2]
      fill_box(canvas, cx, ry, cell, cell, hex_px(bcol.r, bcol.g, bcol.b))
      local rim = biome.colors[7]
      draw_border(canvas, cx, ry, cell, cell, hex_px(rim.r, rim.g, rim.b))
      local recolored = lib.recolor_biome(src_img, ref, biome.colors)
      blit_scaled(canvas, recolored, cx + 8, ry + 8, zoom)
    end
  end

  save_png(canvas, lib.join_path(out_dir, "proto_biome_recolors.png"))
end

-- ----------------------------------------------------------------------------
-- 3. proto_anim_strip.png
-- ----------------------------------------------------------------------------
do
  local anim_items = {
    { id = "starfall_heaven_jian", label = "STARFALL JIAN" },
    { id = "yama_soul_judge_staff", label = "YAMA STAFF" },
    { id = "bronze_puppet", label = "BRONZE PUPPET" },
  }
  local zoom = 3
  local cell = 160
  local pad = 14
  local header_h = 80
  local label_w = 166
  local frames_n = 4
  local W = pad + label_w + frames_n * (cell + pad)
  local H = header_h + #anim_items * (cell + pad) + pad

  local canvas = Image(W, H, ColorMode.RGB)
  canvas:clear(bg_dark)

  draw_text(canvas, "PROTOTYPE A: 4-FRAME IDLE GLOW ANIMATION", pad, 16, 3, border_gold)
  draw_text(canvas, "SEPARATE GLOW LAYER OVER LOCKED CORE PIXEL ART", pad, 38, 2, text_sub)

  for f = 1, frames_n do
    local cx = pad + label_w + (f - 1) * (cell + pad)
    draw_text(canvas, "FRAME " .. tostring(f), cx + 38, header_h - 16, 2, text_cyan)
  end

  for r, item in ipairs(anim_items) do
    local ry = header_h + (r - 1) * (cell + pad)
    draw_text(canvas, item.label, pad + 4, ry + 72, 2, text_hi)
    local path = lib.join_path(palettes.repo_root, "art/aseprite/_prototypes/" .. item.id .. "_v2.aseprite")
    for f = 1, frames_n do
      local cx = pad + label_w + (f - 1) * (cell + pad)
      fill_box(canvas, cx, ry, cell, cell, card_bg)
      draw_border(canvas, cx, ry, cell, cell, border_col)
      local frame_img = load_frame(path, f)
      blit_scaled(canvas, frame_img, cx + 8, ry + 8, zoom)
    end
  end

  save_png(canvas, lib.join_path(out_dir, "proto_anim_strip.png"))
end
