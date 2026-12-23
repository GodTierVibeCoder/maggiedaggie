-- Phase 16: 10 pure handcrafted 9-slice pixel-art UI frames, buttons & cinnabar seal
-- for Xianlu's Option A Dark-Mode 5-Material UI system. Zero AI generation.

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local repo_root = this_dir():gsub("/scripts/aseprite/handcrafted$", "")
local out_dir = repo_root .. "/godot/xianlu/assets/ui"
local pc = app.pixelColor

app.fs.makeAllDirectories(out_dir)

local function C(hex, a)
  hex = hex:gsub("#", "")
  local r = tonumber(hex:sub(1, 2), 16)
  local g = tonumber(hex:sub(3, 4), 16)
  local b = tonumber(hex:sub(5, 6), 16)
  return pc.rgba(r, g, b, a or 255)
end

local function px(img, x, y, col)
  if x >= 0 and y >= 0 and x < img.width and y < img.height then
    img:drawPixel(x, y, col)
  end
end

local function rect(img, x, y, w, h, col)
  for py = y, y + h - 1 do
    for pxx = x, x + w - 1 do
      px(img, pxx, py, col)
    end
  end
end

local function rect_outline(img, x, y, w, h, col)
  rect(img, x, y, w, 1, col)
  rect(img, x, y + h - 1, w, 1, col)
  rect(img, x, y, 1, h, col)
  rect(img, x + w - 1, y, 1, h, col)
end

local function stepped_fill(img, x, y, w, h, fill, outer_hi, outer_shd, inner_rim)
  rect(img, x + 2, y, w - 4, h, fill)
  rect(img, x, y + 2, w, h - 4, fill)
  rect(img, x + 1, y + 1, w - 2, h - 2, fill)
  rect(img, x + 2, y, w - 4, 1, outer_hi)
  rect(img, x, y + 2, 1, h - 4, outer_hi)
  px(img, x + 1, y + 1, outer_hi)
  rect(img, x + 2, y + h - 1, w - 4, 1, outer_shd)
  rect(img, x + w - 1, y + 2, 1, h - 4, outer_shd)
  px(img, x + w - 2, y + h - 2, outer_shd)
  px(img, x + w - 2, y + 1, outer_shd)
  px(img, x + 1, y + h - 2, outer_shd)
  if inner_rim then
    rect_outline(img, x + 2, y + 2, w - 4, h - 4, inner_rim)
  end
end

local function draw_brass_corner(img, ox, oy, sx, sy, hi, mid, shd)
  for i = 0, 7 do
    px(img, ox + i * sx, oy, hi)
    px(img, ox + i * sx, oy + sy, mid)
    px(img, ox, oy + i * sy, hi)
    px(img, ox + sx, oy + i * sy, mid)
  end
  px(img, ox + 2 * sx, oy + 2 * sy, shd)
  px(img, ox + 3 * sx, oy + 2 * sy, hi)
  px(img, ox + 2 * sx, oy + 3 * sy, mid)
end

local function draw_huiwen_corner(img, ox, oy, sx, sy, gold, dark)
  local pts = {
    {0,0},{1,0},{2,0},{3,0},{4,0},{5,0},{6,0},{7,0},{8,0},
    {0,1},{0,2},{0,3},{0,4},{0,5},{0,6},{0,7},{0,8},
    {2,2},{3,2},{4,2},{5,2},{6,2},
    {2,3},{2,4},{2,5},{2,6},
    {6,3},{6,4},{6,5},{6,6},
    {3,6},{4,6},{5,6},
    {4,4},
  }
  for _, p in ipairs(pts) do
    local col = (p[1] == 0 or p[2] == 0 or (p[1] == 4 and p[2] == 4)) and gold or dark
    px(img, ox + p[1] * sx, oy + p[2] * sy, col)
  end
end

local function save_png(img, name)
  local path = out_dir .. "/" .. name .. ".png"
  local spr = Sprite(img.width, img.height, ColorMode.RGB)
  local cel = spr.layers[1]:cel(1)
  if cel then cel.image = img; cel.position = Point(0, 0) else spr:newCel(spr.layers[1], 1, img, Point(0, 0)) end
  spr:saveAs(path)
  spr:close()
  print("UI_FRAME: " .. path .. string.format(" (%dx%d)", img.width, img.height))
end

-- 1. frame_lacquer (48x48, 12px 9-slice margins): Black Lacquer & Bolted Brass
do
  local img = Image(48, 48, ColorMode.RGB)
  img:clear(pc.rgba(0, 0, 0, 0))
  stepped_fill(img, 0, 0, 48, 48, C("#0d121a", 238), C("#c9a050"), C("#4d391b"), C("#2b3648"))
  draw_brass_corner(img, 2, 2, 1, 1, C("#f0d38c"), C("#b58c3e"), C("#5c441e"))
  draw_brass_corner(img, 45, 2, -1, 1, C("#f0d38c"), C("#b58c3e"), C("#5c441e"))
  draw_brass_corner(img, 2, 45, 1, -1, C("#f0d38c"), C("#b58c3e"), C("#5c441e"))
  draw_brass_corner(img, 45, 45, -1, -1, C("#f0d38c"), C("#b58c3e"), C("#5c441e"))
  save_png(img, "frame_lacquer")
end

-- 2. frame_silk (48x48, 12px 9-slice margins): Dark-Indigo Woven Silk Scroll with Ebony Rollers
do
  local img = Image(48, 48, ColorMode.RGB)
  img:clear(pc.rgba(0, 0, 0, 0))
  -- Dark-indigo twill weave interior
  for y = 1, 46 do
    for x = 4, 43 do
      local weave = ((x + y * 2) % 4 == 0)
      px(img, x, y, weave and C("#161b29", 240) or C("#121724", 240))
    end
  end
  rect_outline(img, 6, 3, 36, 42, C("#4d6b75"))
  rect_outline(img, 8, 5, 32, 38, C("#2a3948"))
  -- Outer dark-ebony scroll rollers + gold end-bands + jade finials
  for _, rx in ipairs({ 0, 42 }) do
    rect(img, rx, 2, 6, 44, C("#2e201b"))
    rect(img, rx + 1, 2, 1, 44, C("#5c4237"))
    rect(img, rx + 4, 2, 1, 44, C("#1a110e"))
    rect(img, rx, 5, 6, 2, C("#c9a050"))
    rect(img, rx, 41, 6, 2, C("#c9a050"))
    rect(img, rx + 1, 0, 4, 3, C("#2e7d73"))
    rect(img, rx + 2, 0, 2, 1, C("#7ef0dc"))
    rect(img, rx + 1, 45, 4, 3, C("#2e7d73"))
    rect(img, rx + 2, 47, 2, 1, C("#7ef0dc"))
  end
  rect(img, 6, 0, 36, 1, C("#4f6578"))
  rect(img, 6, 47, 36, 1, C("#1c2432"))
  save_png(img, "frame_silk")
end

-- 3. frame_jade (48x48, 12px 9-slice margins): Carved Spirit-Jade Slab with Cyan Runes
do
  local img = Image(48, 48, ColorMode.RGB)
  img:clear(pc.rgba(0, 0, 0, 0))
  stepped_fill(img, 0, 0, 48, 48, C("#0e1a1c", 240), C("#6ee0cf"), C("#1d4542"), C("#2d6e68"))
  for _, pt in ipairs({ {4,4}, {41,4}, {4,41}, {41,41} }) do
    rect(img, pt[1], pt[2], 3, 3, C("#7ef5e3"))
    px(img, pt[1] + 1, pt[2] + 1, C("#ffffff"))
  end
  -- Recessed inner etched jade hairlines
  rect(img, 10, 4, 28, 1, C("#2e7d73"))
  rect(img, 10, 43, 28, 1, C("#1f5952"))
  save_png(img, "frame_jade")
end

-- 4. frame_vermilion (48x48, 12px 9-slice margins): Vermilion Lacquer & Gold Huiwen Frets
do
  local img = Image(48, 48, ColorMode.RGB)
  img:clear(pc.rgba(0, 0, 0, 0))
  stepped_fill(img, 0, 0, 48, 48, C("#1b1214", 242), C("#e6be5a"), C("#5e1a22"), C("#8f2430"))
  draw_huiwen_corner(img, 2, 2, 1, 1, C("#f5d273"), C("#a67928"))
  draw_huiwen_corner(img, 45, 2, -1, 1, C("#f5d273"), C("#a67928"))
  draw_huiwen_corner(img, 2, 45, 1, -1, C("#f5d273"), C("#a67928"))
  draw_huiwen_corner(img, 45, 45, -1, -1, C("#f5d273"), C("#a67928"))
  save_png(img, "frame_vermilion")
end

-- 5. frame_obsidian (48x48, 12px 9-slice margins): Chipped Obsidian & Ghost-Flame Sparks
do
  local img = Image(48, 48, ColorMode.RGB)
  img:clear(pc.rgba(0, 0, 0, 0))
  stepped_fill(img, 0, 0, 48, 48, C("#110f17", 242), C("#6e6087"), C("#07050a"), C("#3a324a"))
  -- Subtle chipped notches strictly in the stretchable middle edge segments
  rect(img, 0, 22, 1, 3, pc.rgba(0, 0, 0, 0))
  rect(img, 47, 24, 1, 3, pc.rgba(0, 0, 0, 0))
  rect(img, 23, 47, 3, 1, pc.rgba(0, 0, 0, 0))
  -- Corner spirit sparks (ghost cyan & ember crimson)
  rect(img, 4, 4, 2, 3, C("#76f2d8")); px(img, 4, 3, C("#ffffff"))
  rect(img, 42, 4, 2, 3, C("#e04f58")); px(img, 43, 3, C("#ffd6a8"))
  rect(img, 4, 42, 2, 2, C("#3a2a54"))
  rect(img, 42, 42, 2, 2, C("#591c2b"))
  save_png(img, "frame_obsidian")
end

-- 6..10. 32x24 9-slice Buttons & Cinnabar Chop Seal (6px margins)
local function make_btn(name, fill, hi, shd, inner)
  local img = Image(32, 24, ColorMode.RGB)
  img:clear(pc.rgba(0, 0, 0, 0))
  stepped_fill(img, 0, 0, 32, 24, fill, hi, shd, inner)
  rect(img, 2, 1, 28, 1, hi)
  rect(img, 2, 22, 28, 1, shd)
  save_png(img, name)
end

make_btn("btn_normal",  C("#18202e", 240), C("#4b5b73"), C("#0c1017"), C("#283548"))
make_btn("btn_hover",   C("#253247", 248), C("#c9a050"), C("#121924"), C("#435b78"))
make_btn("btn_accent",  C("#8c2426", 248), C("#f0d38c"), C("#420d12"), C("#b3373d"))
make_btn("btn_pressed", C("#0f1520", 248), C("#283548"), C("#c9a050"), C("#0a0d14"))
make_btn("chop_seal",   C("#9e242a", 250), C("#e06868"), C("#521015"), C("#bd373e"))

-- 11..15. 32x32 Material-Matched Inner Sub-Cards (6px 9-slice margins, stepped pixel rim + top hairline)
local function make_card(name, fill, rim, top_hi, bot_shd, corner_tick)
  local img = Image(32, 32, ColorMode.RGB)
  img:clear(pc.rgba(0, 0, 0, 0))
  stepped_fill(img, 0, 0, 32, 32, fill, rim, bot_shd, nil)
  rect(img, 2, 0, 28, 1, top_hi)
  rect(img, 2, 1, 28, 1, rim)
  rect(img, 2, 30, 28, 1, bot_shd)
  -- Subtle 2px inner corner ticks matching approved Prototypes 1-3
  for _, pt in ipairs({ {2,2}, {29,2}, {2,29}, {29,29} }) do
    px(img, pt[1], pt[2], corner_tick)
  end
  save_png(img, name)
end

make_card("card_lacquer",   C("#0d131d", 244), C("#3b4b5e"), C("#5b6e82"), C("#070a10"), C("#c9a050"))
make_card("card_silk",      C("#141a2b", 244), C("#4a6475"), C("#7392a6"), C("#0c101a"), C("#7ef0dc"))
make_card("card_jade",      C("#0c1b1d", 244), C("#2b6e68"), C("#55b5ab"), C("#061012"), C("#7ef5e3"))
make_card("card_vermilion", C("#1c0e10", 244), C("#805532"), C("#c9964f"), C("#100708"), C("#f5d273"))
make_card("card_obsidian",  C("#120d19", 244), C("#543a63"), C("#7f5678"), C("#09060d"), C("#e06372"))

-- 16..35. 32x24 Material-Matched Pixel Buttons (6px 9-slice margins, crisp 1px top bevel + 2px bottom shadow lip)
local function make_mat_btn(name, fill, top_hi, side_rim, lip_shd, inner_hi)
  local img = Image(32, 24, ColorMode.RGB)
  img:clear(pc.rgba(0, 0, 0, 0))
  stepped_fill(img, 0, 0, 32, 24, fill, side_rim, lip_shd, nil)
  rect(img, 2, 0, 28, 1, top_hi)
  rect(img, 2, 1, 28, 1, inner_hi)
  rect(img, 2, 21, 28, 2, lip_shd)
  rect(img, 2, 23, 28, 1, C("#05070b", 220))
  save_png(img, name)
end

local btn_mats = {
  lacquer = {
    normal  = { "#18202e", "#4b5b73", "#364559", "#0b0f17", "#232f42" },
    accent  = { "#8c2426", "#f0d38c", "#c9a050", "#420e10", "#b03235" },
    hover   = { "#253247", "#c9a050", "#8a703b", "#121a26", "#354761" },
    pressed = { "#0f1520", "#222c3c", "#1b2433", "#c9a050", "#0b1018" },
  },
  silk = {
    normal  = { "#1a2336", "#5c7991", "#3e556b", "#0d121f", "#26334d" },
    accent  = { "#1c5450", "#7ef0dc", "#3fa699", "#0c2b29", "#29756f" },
    hover   = { "#24324c", "#a9cce0", "#6889a3", "#121a2b", "#334566" },
    pressed = { "#101624", "#27354c", "#1d2738", "#7ef0dc", "#0b101a" },
  },
  jade = {
    normal  = { "#132c2e", "#3f8f87", "#28615d", "#091718", "#1d4043" },
    accent  = { "#1f6a63", "#7ef5e3", "#46b8a8", "#0d3330", "#2b8a80" },
    hover   = { "#1b4245", "#6ee0cf", "#3f968b", "#0d2224", "#265a5e" },
    pressed = { "#0b1b1d", "#1c3f42", "#132c2e", "#7ef5e3", "#071214" },
  },
  vermilion = {
    normal  = { "#2b1d17", "#9e723d", "#6e4b28", "#140c09", "#3f2b22" },
    accent  = { "#8c2226", "#f2d68d", "#c9964f", "#400d10", "#b33036" },
    hover   = { "#422a20", "#e0b865", "#9c6d3a", "#1f120e", "#59392b" },
    pressed = { "#1a0e0c", "#422a20", "#2e1c16", "#f2d68d", "#120908" },
  },
  obsidian = {
    normal  = { "#1d182b", "#5fa8a6", "#423859", "#0c0914", "#2b243f" },
    accent  = { "#6e1b26", "#e06372", "#a63847", "#330b12", "#8f2634" },
    hover   = { "#2b2340", "#9e7bb8", "#6f5385", "#141021", "#3b3057" },
    pressed = { "#100c18", "#2d2440", "#1f192e", "#e06372", "#0a0812" },
  },
}

for _, mat in ipairs({ "lacquer", "silk", "jade", "vermilion", "obsidian" }) do
  local cfg = btn_mats[mat]
  for _, st in ipairs({ "normal", "accent", "hover", "pressed" }) do
    local p = cfg[st]
    make_mat_btn("btn_" .. mat .. "_" .. st, C(p[1], 246), C(p[2]), C(p[3]), C(p[4]), C(p[5]))
  end
end

print("PHASE16_UI_FRAMES_DONE")
