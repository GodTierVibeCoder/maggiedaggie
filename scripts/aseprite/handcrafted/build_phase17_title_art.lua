-- Phase 17: Handcrafted 320x180 (16:9) Xianxia Title Screen Panorama.
-- Twilight indigo sky, crescent moon, drifting sea of clouds, misty mountain peaks,
-- floating jade spirit-isle with waterfall, crimson-gold hilltop pagoda with lantern windows,
-- and dark framing pine silhouettes. 100% pure Aseprite pixel art (zero AI generation).

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local repo_root = this_dir():gsub("/scripts/aseprite/handcrafted$", "")
local out_path = repo_root .. "/godot/xianlu/assets/ui/title_panorama.png"
app.fs.makeAllDirectories(repo_root .. "/godot/xianlu/assets/ui")
local pc = app.pixelColor

local W, H = 320, 180
local img = Image(W, H, ColorMode.RGB)

local function C(hex, a)
  hex = hex:gsub("#", "")
  return pc.rgba(
    tonumber(hex:sub(1, 2), 16),
    tonumber(hex:sub(3, 4), 16),
    tonumber(hex:sub(5, 6), 16),
    a or 255
  )
end

local function px(x, y, col)
  local ix, iy = math.floor(x + 0.5), math.floor(y + 0.5)
  if ix >= 0 and iy >= 0 and ix < W and iy < H then
    img:drawPixel(ix, iy, col)
  end
end

local function rect(x0, y0, w, h, col)
  for y = y0, y0 + h - 1 do
    for x = x0, x0 + w - 1 do
      px(x, y, col)
    end
  end
end

local function ellipse(cx, cy, rx, ry, col)
  for y = math.floor(cy - ry), math.ceil(cy + ry) do
    for x = math.floor(cx - rx), math.ceil(cx + rx) do
      local nx = (x - cx) / math.max(rx, 0.01)
      local ny = (y - cy) / math.max(ry, 0.01)
      if nx * nx + ny * ny <= 1.0 then
        px(x, y, col)
      end
    end
  end
end

local function fill_poly(pts, col)
  local min_y, max_y = math.huge, -math.huge
  for _, p in ipairs(pts) do
    if p[2] < min_y then min_y = p[2] end
    if p[2] > max_y then max_y = p[2] end
  end
  min_y = math.max(0, math.floor(min_y))
  max_y = math.min(H - 1, math.ceil(max_y))
  local n = #pts
  for y = min_y, max_y do
    local sy = y + 0.5
    local xs = {}
    for i = 1, n do
      local a, b = pts[i], pts[(i % n) + 1]
      if (a[2] <= sy and b[2] > sy) or (b[2] <= sy and a[2] > sy) then
        local t = (sy - a[2]) / (b[2] - a[2])
        table.insert(xs, a[1] + t * (b[1] - a[1]))
      end
    end
    table.sort(xs)
    for i = 1, #xs - 1, 2 do
      local x0 = math.max(0, math.floor(xs[i] + 0.5))
      local x1 = math.min(W - 1, math.floor(xs[i + 1] + 0.5))
      for x = x0, x1 do px(x, y, col) end
    end
  end
end

local function hash2(x, y, seed)
  local h = (x * 0x27d4eb2d) ~ (y * 0x165667b1) ~ (seed * 0x9e3779b1)
  h = ((h ~ (h >> 15)) * 0x2c1b3c6d) & 0xffffffff
  h = ((h ~ (h >> 12)) * 0x297a2d39) & 0xffffffff
  return ((h ~ (h >> 15)) & 0xffffffff) % 10007 / 10007.0
end

local BAYER4 = {
  { 0, 8, 2, 10 },
  { 12, 4, 14, 6 },
  { 3, 11, 1, 9 },
  { 15, 7, 13, 5 },
}

-- 1. Twilight indigo-to-jade-dusk sky gradient with crisp 4x4 Bayer dithering
local sky_ramp = {
  C("#090d1a"), C("#0e1528"), C("#152038"), C("#1c2b45"), C("#243952"), C("#2f4b5e"),
}
for y = 0, H - 1 do
  local t = math.min(1.0, (y / 118.0))
  local scaled = t * (#sky_ramp - 1)
  local lo = math.floor(scaled) + 1
  local hi = math.min(#sky_ramp, lo + 1)
  local frac = scaled - math.floor(scaled)
  for x = 0, W - 1 do
    local th = (BAYER4[(y % 4) + 1][(x % 4) + 1] + 0.5) / 16.0
    px(x, y, (frac > th) and sky_ramp[hi] or sky_ramp[lo])
  end
end

-- Distant stars (subtle sparkle)
for i = 1, 95 do
  local sx = math.floor(hash2(i, 17, 301) * W)
  local sy = math.floor(hash2(i, 53, 302) * 86)
  local bright = hash2(i, 91, 303)
  local col = (bright > 0.85) and C("#fff0c4") or ((bright > 0.55) and C("#c7e2f5") or C("#526c8c"))
  px(sx, sy, col)
  if bright > 0.93 then
    px(sx - 1, sy, C("#6e8fb0")); px(sx + 1, sy, C("#6e8fb0"))
    px(sx, sy - 1, C("#6e8fb0")); px(sx, sy + 1, C("#6e8fb0"))
  end
end

-- Crescent Moon with soft stepped halo (upper left sky clear of pagoda spire!)
ellipse(104, 28, 17, 17, C("#1b2a47"))
ellipse(104, 28, 13, 13, C("#2a3f61"))
ellipse(104, 28, 9.5, 9.5, C("#f5e8ba"))
ellipse(108, 26, 8.2, 8.2, C("#141e35"))
px(97, 23, C("#fff9e0"))

-- 2. Far misty mountain silhouettes (blue-slate haze)
local function mountain_range(base_y, amp, freq, phase, col_body, col_rim, seed)
  for x = 0, W - 1 do
    local n1 = math.sin(x * freq + phase) * amp
    local n2 = math.sin(x * freq * 2.3 + phase * 1.7 + seed) * (amp * 0.42)
    local n3 = math.abs(math.sin(x * freq * 0.65 - phase)) * (amp * 0.55)
    local peak_y = math.floor(base_y - math.abs(n1 + n2) - n3 * 0.45)
    for y = peak_y, H - 1 do
      if y <= peak_y + 1 then
        px(x, y, col_rim)
      else
        px(x, y, col_body)
      end
    end
  end
end

mountain_range(108, 22, 0.022, 0.4, C("#1a263b"), C("#3a526e"), 11)
-- Soft mist band 1
for y = 96, 118 do
  local alpha = math.max(0.0, 1.0 - math.abs(y - 108) / 11.0)
  for x = 0, W - 1 do
    local wave = math.sin(x * 0.04 + y * 0.25) * 0.2
    if alpha + wave > 0.62 then
      local th = (BAYER4[(y % 4) + 1][(x % 4) + 1] + 0.5) / 16.0
      if alpha > th * 1.25 then px(x, y, C("#2c4157")) end
    end
  end
end

mountain_range(122, 26, 0.019, 2.2, C("#131d2e"), C("#2c445c"), 23)

-- 3. Floating Jade Spirit-Isle (upper right) with hanging glowing waterfall!
fill_poly({ { 234, 62 }, { 290, 62 }, { 282, 74 }, { 268, 88 }, { 261, 95 }, { 253, 84 }, { 241, 74 } }, C("#162333"))
fill_poly({ { 236, 62 }, { 262, 62 }, { 260, 88 }, { 252, 82 }, { 242, 73 } }, C("#253a4d"))
-- Emerald moss cap on floating isle
fill_poly({ { 232, 62 }, { 292, 62 }, { 288, 66 }, { 276, 65 }, { 264, 67 }, { 250, 65 }, { 236, 66 } }, C("#2a695c"))
rect(236, 60, 50, 2, C("#54a892"))
-- Tiny spirit shrine silhouette on floating isle
rect(256, 51, 14, 10, C("#261c22"))
fill_poly({ { 251, 51 }, { 263, 44 }, { 275, 51 } }, C("#8c2d31"))
rect(261, 54, 4, 4, C("#f5c869")) -- warm lantern window
-- Small pine on floating isle
fill_poly({ { 240, 60 }, { 245, 48 }, { 250, 60 } }, C("#0d2424"))
fill_poly({ { 241, 54 }, { 245, 44 }, { 249, 54 } }, C("#163d39"))
-- Hanging silver-cyan spirit waterfall plunging into mist!
for y = 65, 114 do
  local drift = (y > 90) and ((y - 90) % 2) or 0
  px(268, y, (y % 4 == 0) and C("#d9fff9") or C("#78d6cc"))
  px(269, y, (y % 3 == 0) and C("#78d6cc") or C("#41948e"))
  if y < 106 or (hash2(270, y, 7) > 0.35) then px(270 + drift, y, C("#326f73")) end
end
ellipse(269, 113, 8, 3, C("#5c8c96"))

-- 4. Dramatic Mid-Left Cliff Peak crowned by a 4-Tier Vermilion-and-Gold Sect Pagoda
fill_poly({ { 12, 168 }, { 34, 108 }, { 56, 98 }, { 80, 98 }, { 98, 120 }, { 114, 168 } }, C("#101824"))
fill_poly({ { 24, 168 }, { 42, 105 }, { 58, 98 }, { 64, 168 } }, C("#1f2e40"))
fill_poly({ { 32, 99 }, { 82, 99 }, { 84, 103 }, { 30, 103 } }, C("#224f49"))
-- 4-tier curved-eave pagoda
local function pagoda_tier(cx, y_base, w, h)
  -- Pillars & timber core
  rect(cx - math.floor(w / 2) + 3, y_base - h, w - 6, h, C("#38181c"))
  rect(cx - math.floor(w / 2) + 4, y_base - h, 2, h, C("#6e2329"))
  -- Warm glowing lantern windows
  rect(cx - 2, y_base - h + 2, 4, math.max(3, h - 4), C("#f2bc5a"))
  px(cx - 1, y_base - h + 3, C("#fff2c2"))
  -- Upturned vermilion-slate tiled roof + gold finials
  local rw = math.floor(w / 2) + 5
  fill_poly({
    { cx - rw, y_base - h },
    { cx - rw + 4, y_base - h - 4 },
    { cx + rw - 4, y_base - h - 4 },
    { cx + rw, y_base - h },
  }, C("#692229"))
  fill_poly({
    { cx - rw + 2, y_base - h - 1 },
    { cx - rw + 5, y_base - h - 4 },
    { cx + rw - 5, y_base - h - 4 },
    { cx + rw - 2, y_base - h - 1 },
  }, C("#9e3136"))
  px(cx - rw, y_base - h - 1, C("#f0c869"))
  px(cx + rw, y_base - h - 1, C("#f0c869"))
end

pagoda_tier(58, 99, 34, 11)
pagoda_tier(58, 84, 28, 10)
pagoda_tier(58, 70, 22, 9)
pagoda_tier(58, 57, 16, 8)
-- Golden pagoda spire
rect(57, 41, 2, 10, C("#e8be5a"))
px(58, 39, C("#fff4c9"))

-- 5. Swirling Sea of Clouds along the bottom third (soft atmospheric foundation)
local cloud_defs = {
  { 28, 146, 48, 16 }, { 88, 152, 54, 18 }, { 158, 156, 68, 20 },
  { 230, 148, 56, 17 }, { 295, 144, 52, 18 },
}
for _, cl in ipairs(cloud_defs) do
  ellipse(cl[1], cl[2] + 6, cl[3], cl[4], C("#182436"))
end
for _, cl in ipairs(cloud_defs) do
  ellipse(cl[1], cl[2], cl[3] - 4, cl[4] - 3, C("#24364c"))
  ellipse(cl[1] - 4, cl[2] - 4, cl[3] - 12, cl[4] - 7, C("#344e66"))
end

-- Lower rocky foreground corners + dark pine silhouettes framing menu cleanly
local function draw_pine(bx, by, h)
  rect(bx - 1, by - h, 3, h + 10, C("#090e14"))
  for tier = 0, 3 do
    local ty = by - h + tier * math.floor(h * 0.24)
    local tw = 8 + tier * 5
    fill_poly({ { bx, ty - 6 }, { bx - tw, ty + 7 }, { bx + tw, ty + 7 } }, (tier % 2 == 0) and C("#0a141c") or C("#0f1e26"))
    fill_poly({ { bx, ty - 6 }, { bx - tw + 2, ty + 6 }, { bx - 1, ty + 6 } }, C("#162c33"))
  end
end

fill_poly({ { 0, 180 }, { 0, 140 }, { 42, 154 }, { 78, 180 } }, C("#090d14"))
fill_poly({ { 320, 180 }, { 320, 134 }, { 270, 150 }, { 238, 180 } }, C("#090d14"))
draw_pine(18, 162, 52)
draw_pine(38, 168, 38)
draw_pine(302, 158, 56)
draw_pine(280, 166, 40)

-- Soft warm sky-lanterns floating over the sea of clouds
for _, lp in ipairs({ { 104, 118 }, { 126, 94 }, { 216, 108 }, { 232, 128 }, { 196, 82 }, { 82, 126 } }) do
  ellipse(lp[1], lp[2], 3, 3, C("#5c3a1e"))
  rect(lp[1] - 1, lp[2] - 1, 2, 2, C("#f5c25b"))
  px(lp[1], lp[2] - 1, C("#fff5cc"))
end

local spr = Sprite(W, H, ColorMode.RGB)
local cel = spr.layers[1]:cel(1)
if cel then cel.image = img; cel.position = Point(0, 0) else spr:newCel(spr.layers[1], 1, img, Point(0, 0)) end
spr:saveAs(out_path)
spr:close()
print("TITLE_PANORAMA: " .. out_path .. string.format(" (%dx%d)", W, H))
