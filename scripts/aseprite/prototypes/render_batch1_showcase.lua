-- Renders high-res Before vs After showcase contact sheets for Batch 1 (20 revamped sprites).
-- Outputs:
--   batch1_apex_and_bosses.png        (4x 96x96 apex bosses + 4x 72x72 major bosses)
--   batch1_creatures_and_promoted.png (8x 48x48 guardians/creatures + 4 promoted prototypes)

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
local old_dir = app.params["old_dir"]
if not out_dir or out_dir == "" or not old_dir or old_dir == "" then
  error("render_batch1_showcase.lua: requires --script-param out_dir=<p> and old_dir=<p>")
end

local function rgba(r, g, b, a)
  return pc.rgba(r, g, b, a or 255)
end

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
        if px >= 0 and px < img.width then
          img:drawPixel(px, py, col)
        end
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

local function render_pair_sheet(title, subtitle, entries, cols, zoom, box_size, out_file)
  local pair_w = box_size * 2 + 12
  local card_h = box_size + 42
  local pad = 16
  local header_h = 74
  local rows = math.ceil(#entries / cols)
  local W = pad + cols * (pair_w + pad)
  local H = header_h + rows * (card_h + pad) + pad
  local canvas = Image(W, H, ColorMode.RGB)
  canvas:clear(bg)
  draw_text(canvas, title, pad, 16, 3, text_gold)
  draw_text(canvas, subtitle, pad, 40, 2, text_sub)

  for idx, entry in ipairs(entries) do
    local col = (idx - 1) % cols
    local row = math.floor((idx - 1) / cols)
    local cx = pad + col * (pair_w + pad)
    local cy = header_h + row * (card_h + pad)

    draw_text(canvas, entry.label, cx + 2, cy, 2, text_hi)
    local old_img = load_img(lib.join_path(old_dir, entry.id .. ".png"))
    local new_img = load_img(lib.join_path(palettes.repo_root, "mods/core/sprites/" .. entry.id .. ".png"))
    local dim_text = string.format("%dX%d", new_img.width, new_img.height)
    draw_text(canvas, dim_text, cx + pair_w - (#dim_text * 8), cy, 2, text_cyan)

    local by = cy + 16
    fill_box(canvas, cx, by, box_size, box_size, card)
    draw_border(canvas, cx, by, box_size, box_size, border_old)
    local oox = cx + math.floor((box_size - old_img.width * zoom) / 2)
    local ooy = by + math.floor((box_size - old_img.height * zoom) / 2)
    blit_scaled(canvas, old_img, oox, ooy, zoom)
    draw_text(canvas, "OLD", cx + 6, by + box_size - 14, 1, text_sub)

    local nx = cx + box_size + 12
    fill_box(canvas, nx, by, box_size, box_size, card)
    draw_border(canvas, nx, by, box_size, box_size, border_new)
    local nox = nx + math.floor((box_size - new_img.width * zoom) / 2)
    local noy = by + math.floor((box_size - new_img.height * zoom) / 2)
    blit_scaled(canvas, new_img, nox, noy, zoom)
    draw_text(canvas, "NEW", nx + 6, by + box_size - 14, 1, text_gold)
  end

  save_png(canvas, lib.join_path(out_dir, out_file))
end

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
render_pair_sheet(
  "BATCH 1: APEX AND MAJOR BOSSES (OLD VS HYBRID)",
  "96X96 APEX BOSSES + 72X72 REALM GUARDIANS (2X ZOOM)",
  bosses,
  2,
  2,
  204,
  "batch1_apex_and_bosses.png"
)

local creatures_and_promoted = {
  { id = "jade_sovereign_haotian", label = "JADE SOVEREIGN" },
  { id = "sword_spirit_sentinel", label = "SWORD SPIRIT" },
  { id = "bandit_chief", label = "BANDIT CHIEF" },
  { id = "tribulation_spirit", label = "TRIB SPIRIT" },
  { id = "heart_demon_shadow", label = "HEART DEMON" },
  { id = "moss_jiangshi", label = "MOSS JIANGSHI" },
  { id = "lantern_moth", label = "LANTERN MOTH" },
  { id = "bronze_spider", label = "BRONZE SPIDER" },
  { id = "starfall_heaven_jian", label = "STARFALL JIAN" },
  { id = "dragon_scale_war_robe", label = "DRAGON ROBE" },
  { id = "yama_soul_judge_staff", label = "YAMA STAFF" },
  { id = "bronze_puppet", label = "BRONZE PUPPET" },
}
render_pair_sheet(
  "BATCH 1: CREATURES AND PROMOTED GEAR (OLD VS HYBRID)",
  "48X48 GUARDIANS, CREATURES, AND RELICS (3X ZOOM)",
  creatures_and_promoted,
  3,
  3,
  156,
  "batch1_creatures_and_promoted.png"
)
