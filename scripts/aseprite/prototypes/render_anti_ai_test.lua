-- Renders the 3-column "Less-AI / Hand-Pixeled Craft" comparison sheet:
--   Col 1: Current Batch 1/2 Hybrid
--   Col 2: De-Noised Cel-Cluster Hybrid (color cap + despeckle + outline cleanup)
--   Col 3: 100% Pure Hand-Crafted Aseprite Pixel Art (zero AI)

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
  error("render_anti_ai_test.lua: missing required --script-param out_dir=<path>")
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
    local glyph = FONT[s:sub(i, i)] or FONT[" "]
    for r = 1, 5 do
      local row = glyph[r]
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

local function load_img(path)
  local s = app.open(path)
  if not s then error("cannot open " .. tostring(path)) end
  local img = lib.composite_visible(s, 1, true)
  s:close()
  return img
end

local function count_unique_colors(img)
  local seen = {}
  local n = 0
  for y = 0, img.height - 1 do
    for x = 0, img.width - 1 do
      local p = img:getPixel(x, y)
      if pc.rgbaA(p) >= 128 then
        local k = pc.rgbaR(p) * 65536 + pc.rgbaG(p) * 256 + pc.rgbaB(p)
        if not seen[k] then seen[k] = true; n = n + 1 end
      end
    end
  end
  return n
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

local items = {
  { id = "wanderer", label = "WANDERER", size = 48, zoom = 3 },
  { id = "herbalist", label = "HERBALIST", size = 48, zoom = 3 },
  { id = "corpse_king", label = "CORPSE KING", size = 72, zoom = 2 },
  { id = "dragon_scale_war_robe", label = "DRAGON ROBE", size = 48, zoom = 3 },
}

local bg = rgba(20, 23, 35)
local card = rgba(33, 38, 56)
local inset = rgba(44, 50, 72)
local border_old = rgba(76, 84, 114)
local border_cel = rgba(127, 216, 232)
local border_hand = rgba(242, 200, 91)
local text_hi = rgba(244, 239, 224)
local text_sub = rgba(154, 174, 198)

local cell_w = 228
local cell_h = 198
local label_w = 166
local pad = 14
local header_h = 84
local cols = 3
local W = pad + label_w + cols * (cell_w + pad)
local H = header_h + #items * (cell_h + pad) + pad

local canvas = Image(W, H, ColorMode.RGB)
canvas:clear(bg)
draw_text(canvas, "ANTI-AI PIXEL ART STYLE COMPARISON", pad, 16, 3, border_hand)
draw_text(canvas, "EXACT COLOR COUNTS + 1X ACTUAL SIZE PREVIEW IN CORNER", pad, 40, 2, text_sub)

local headers = {
  { text = "CURRENT HYBRID", col = text_sub },
  { text = "CEL-DENOISED", col = border_cel },
  { text = "100% HANDCRAFTED", col = border_hand },
}
for c, h in ipairs(headers) do
  local cx = pad + label_w + (c - 1) * (cell_w + pad)
  draw_text(canvas, h.text, cx + 8, header_h - 18, 2, h.col)
end

for r, item in ipairs(items) do
  local ry = header_h + (r - 1) * (cell_h + pad)
  draw_text(canvas, item.label, pad + 4, ry + 84, 2, text_hi)
  draw_text(canvas, string.format("%dX%d", item.size, item.size), pad + 4, ry + 102, 2, text_sub)

  local paths = {
    lib.join_path(palettes.repo_root, "mods/core/sprites/" .. item.id .. ".png"),
    lib.join_path(palettes.repo_root, "art/aseprite/_style_test/" .. item.id .. "_cel.aseprite"),
    lib.join_path(palettes.repo_root, "art/aseprite/_style_test/" .. item.id .. "_hand.aseprite"),
  }
  local borders = { border_old, border_cel, border_hand }

  for c = 1, cols do
    local cx = pad + label_w + (c - 1) * (cell_w + pad)
    fill_box(canvas, cx, ry, cell_w, cell_h, card)
    draw_border(canvas, cx, ry, cell_w, cell_h, borders[c])

    local img = load_img(paths[c])
    local ncols = count_unique_colors(img)
    local col_label = string.format("%d COLS", ncols)
    draw_text(canvas, col_label, cx + cell_w - (#col_label * 8) - 8, ry + 8, 2, borders[c])

    local sw = img.width * item.zoom
    local sh = img.height * item.zoom
    local ox = cx + math.floor((cell_w - sw - 28) / 2)
    local oy = ry + math.floor((cell_h - sh + 16) / 2)
    blit_scaled(canvas, img, ox, oy, item.zoom)

    -- 1x actual-size inset preview in bottom-right corner
    local iw = img.width + 6
    local ih = img.height + 6
    local bx = cx + cell_w - iw - 6
    local by = ry + cell_h - ih - 6
    fill_box(canvas, bx, by, iw, ih, inset)
    draw_border(canvas, bx, by, iw, ih, border_old)
    blit_scaled(canvas, img, bx + 3, by + 3, 1)
  end
end

save_png(canvas, lib.join_path(out_dir, "anti_ai_sprite_comparison.png"))
