-- Pure layered Aseprite pixel art for Wave 4 dungeon creatures (Hybrid Mix):
--   - moss_jiangshi.aseprite (48x48, 5 layers)
--   - bronze_spider.aseprite (48x48, 5 layers)
-- Follows the exact 32-color `reference` palette from mods/core/palettes.toml.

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

local function C(slot) return lib.slot_rgba(ref, slot) end
local function make_img(w, h)
  local i = Image(w, h, ColorMode.RGB)
  i:clear(pc.rgba(0, 0, 0, 0))
  return i
end
local function setpx(img, x, y, slot)
  local ix, iy = math.floor(x + 0.5), math.floor(y + 0.5)
  if ix >= 0 and iy >= 0 and ix < img.width and iy < img.height then
    img:drawPixel(ix, iy, C(slot))
  end
end
local function rect(img, x0, y0, w, h, slot)
  for y = y0, y0 + h - 1 do
    for x = x0, x0 + w - 1 do
      setpx(img, x, y, slot)
    end
  end
end
local function ellipse(img, cx, cy, rx, ry, slot)
  for y = math.floor(cy - ry), math.ceil(cy + ry) do
    for x = math.floor(cx - rx), math.ceil(cx + rx) do
      local nx, ny = (x - cx) / rx, (y - cy) / ry
      if nx * nx + ny * ny <= 1.0 then
        setpx(img, x, y, slot)
      end
    end
  end
end
local function line(img, x0, y0, x1, y1, slot)
  local ix0, iy0 = math.floor(x0 + 0.5), math.floor(y0 + 0.5)
  local ix1, iy1 = math.floor(x1 + 0.5), math.floor(y1 + 0.5)
  local dx, dy = math.abs(ix1 - ix0), -math.abs(iy1 - iy0)
  local sx = ix0 < ix1 and 1 or -1
  local sy = iy0 < iy1 and 1 or -1
  local err = dx + dy
  while true do
    setpx(img, ix0, iy0, slot)
    if ix0 == ix1 and iy0 == iy1 then break end
    local e2 = 2 * err
    if e2 >= dy then err = err + dy; ix0 = ix0 + sx end
    if e2 <= dx then err = err + dx; iy0 = iy0 + sy end
  end
end
local function save_layered(out_path, shd, base, hi, glow)
  local w, h = 48, 48
  local merged = make_img(w, h)
  merged:drawImage(shd, Point(0, 0))
  merged:drawImage(base, Point(0, 0))
  merged:drawImage(hi, Point(0, 0))
  local outline = lib.add_outline_image(merged, ref[1])
  local spr, layers = lib.new_layered_sprite(w, h, ref, 16)
  spr:newCel(layers["Outline"], 1, outline, Point(0, 0))
  spr:newCel(layers["Shadows"], 1, shd, Point(0, 0))
  spr:newCel(layers["Base"], 1, base, Point(0, 0))
  spr:newCel(layers["Highlights"], 1, hi, Point(0, 0))
  spr:newCel(layers["Glow"], 1, glow, Point(0, 0))
  lib.ensure_dir(lib.dirname(out_path))
  spr:saveAs(out_path)
  spr:close()
  print("SAVED LAYERED: " .. lib.normalize_path(out_path))
end

-- ---------------------------------------------------------------------------
-- MOSS JIANGSHI (48x48)
-- ---------------------------------------------------------------------------
local function build_moss_jiangshi()
  local w, h = 48, 48
  local shd, base, hi, glow = make_img(w, h), make_img(w, h), make_img(w, h), make_img(w, h)

  -- Back robe skirt hem (tattered Qing funeral robe)
  for y = 22, 40 do
    local spread = math.floor((y - 22) * 0.25)
    for x = 15 - spread, 32 + spread do
      local tear = (y == 40 and ((x + 1) % 4 == 0))
      if not tear then
        if x < 19 then
          setpx(base, x, y, 4)
        elseif x > 28 then
          setpx(shd, x, y, 2)
        else
          setpx(base, x, y, 3)
        end
      end
    end
  end
  -- Gold robe collar trim & chest Qing rank square (mandarin badge)
  rect(base, 19, 26, 10, 8, 2)
  line(hi, 19, 26, 28, 26, 29)
  line(base, 19, 33, 28, 33, 28)
  line(hi, 19, 26, 19, 33, 28)
  line(shd, 28, 26, 28, 33, 24)
  -- Gold embroidered crane/sigil in badge
  rect(base, 22, 28, 4, 4, 28)
  setpx(hi, 23, 29, 29)
  setpx(shd, 24, 31, 24)
  -- Vertical front lapel gold trim + frog buttons
  line(hi, 23, 21, 23, 39, 28)
  line(shd, 24, 21, 24, 39, 24)
  setpx(hi, 22, 23, 29); setpx(hi, 25, 23, 28)
  setpx(hi, 22, 36, 29); setpx(hi, 25, 36, 28)

  -- Tattered robe boots peeking out
  rect(shd, 17, 40, 5, 3, 1); setpx(base, 18, 41, 3)
  rect(shd, 26, 40, 5, 3, 1); setpx(base, 27, 41, 3)

  -- Stiff outstretched Qing funeral sleeves + necrotic jade clawed hands!
  -- Left arm reaching left-forward
  for y = 21, 27 do
    for x = 8, 17 do
      if y == 21 then setpx(hi, x, y, 5)
      elseif y == 27 then setpx(shd, x, y, 1)
      else setpx(base, x, y, 3) end
    end
  end
  -- Right arm reaching right-forward
  for y = 21, 27 do
    for x = 30, 39 do
      if y == 21 then setpx(base, x, y, 4)
      elseif y == 27 then setpx(shd, x, y, 1)
      else setpx(shd, x, y, 2) end
    end
  end
  -- Pale necrotic jade hands + curved dark claws
  rect(base, 5, 22, 4, 4, 19); setpx(hi, 6, 22, 21); setpx(shd, 8, 25, 17)
  line(shd, 4, 22, 3, 24, 0); line(shd, 4, 24, 3, 26, 0); setpx(shd, 5, 26, 0)
  rect(base, 39, 22, 4, 4, 18); setpx(hi, 40, 22, 20); setpx(shd, 42, 25, 16)
  line(shd, 43, 22, 44, 24, 0); line(shd, 43, 24, 44, 26, 0); setpx(shd, 42, 26, 0)

  -- Neck & pale sunken corpse head
  rect(shd, 20, 19, 8, 3, 17)
  ellipse(base, 23.5, 15.5, 6.2, 6.0, 19)
  -- Cheek & jaw shading
  for y = 13, 21 do
    for x = 18, 29 do
      if x >= 26 and y >= 15 then setpx(shd, x, y, 17) end
      if x <= 20 and y >= 14 and y <= 17 then setpx(hi, x, y, 21) end
    end
  end
  -- Glowing eerie crimson eyes + dark sockets
  rect(shd, 19, 15, 3, 2, 1); setpx(glow, 20, 16, 26); setpx(glow, 20, 15, 27)
  rect(shd, 25, 15, 3, 2, 1); setpx(glow, 26, 16, 26); setpx(glow, 26, 15, 27)
  -- Grim corpse mouth with tiny white fangs
  line(shd, 21, 19, 26, 19, 1)
  setpx(hi, 22, 20, 31); setpx(hi, 25, 20, 31)

  -- Classic round Qing mandarin funeral cap + crimson silk knot finial
  ellipse(base, 23.5, 9.5, 7.6, 3.8, 2)
  ellipse(hi, 22.0, 8.2, 4.5, 1.8, 4)
  ellipse(base, 23.5, 11.2, 8.2, 1.5, 3)
  line(hi, 17, 11, 24, 11, 5)
  -- Red button finial on top of hat
  ellipse(base, 23.5, 5.5, 2.0, 1.6, 25)
  setpx(hi, 23, 5, 27)

  -- Iconic yellow Daoist paper sealing talisman hanging down over brow!
  rect(base, 22, 11, 4, 8, 29)
  line(hi, 22, 11, 22, 18, 31)
  line(shd, 25, 12, 25, 18, 28)
  -- Cinnabar red seal runes drawn on talisman
  setpx(shd, 23, 12, 25); setpx(shd, 24, 13, 25)
  setpx(shd, 23, 14, 26); setpx(shd, 24, 15, 25)
  setpx(shd, 23, 16, 26); setpx(shd, 24, 17, 25)

  -- Lush bright emerald cavern moss patches & hanging vines across hat, shoulders & hem!
  local moss_clusters = {
    { 16, 9, 2.4, 1.6 }, { 19, 7, 1.8, 1.3 }, { 28, 10, 2.2, 1.4 },
    { 14, 21, 3.0, 1.8 }, { 11, 22, 2.2, 1.5 }, { 33, 21, 2.6, 1.7 },
    { 35, 23, 1.8, 1.3 }, { 16, 36, 2.5, 1.6 }, { 30, 34, 2.2, 1.6 },
    { 21, 39, 1.9, 1.3 },
  }
  for _, mc in ipairs(moss_clusters) do
    ellipse(base, mc[1], mc[2], mc[3], mc[4], 18)
    setpx(hi, mc[1] - 1, mc[2] - 1, 20)
    setpx(hi, mc[1], mc[2] - 1, 21)
    setpx(shd, mc[1] + 1, mc[2] + 1, 16)
  end
  -- Hanging moss tendrils
  line(base, 16, 11, 16, 14, 19); setpx(shd, 16, 15, 17)
  line(base, 13, 23, 13, 27, 18); setpx(hi, 13, 24, 20)
  line(base, 34, 23, 34, 26, 17)
  -- Tiny glowing cave spore dots
  setpx(glow, 19, 6, 22); setpx(glow, 12, 21, 23); setpx(glow, 31, 33, 22)

  return shd, base, hi, glow
end

-- ---------------------------------------------------------------------------
-- BRONZE SPIDER (48x48)
-- ---------------------------------------------------------------------------
local function build_bronze_spider()
  local w, h = 48, 48
  local shd, base, hi, glow = make_img(w, h), make_img(w, h), make_img(w, h), make_img(w, h)

  -- Helper for articulated clockwork bronze leg: hip -> knee -> ankle -> sharp foot
  local function draw_leg(hx, hy, kx, ky, ax, ay, fx, fy, lit)
    local c_main = lit and 28 or 10
    local c_shd = lit and 24 or 8
    local c_hi = lit and 29 or 28
    -- Segment 1 (coxa -> knee)
    line(shd, hx, hy + 1, kx, ky + 1, c_shd)
    line(base, hx, hy, kx, ky, c_main)
    line(hi, hx, hy - 1, kx, ky - 1, c_hi)
    -- Segment 2 (knee -> ankle)
    line(shd, kx + (kx < 24 and -1 or 1), ky, ax + (ax < 24 and -1 or 1), ay, c_shd)
    line(base, kx, ky, ax, ay, c_main)
    setpx(hi, kx, ky - 1, 31)
    -- Segment 3 (sharp tapered tip -> floor)
    line(base, ax, ay, fx, fy, c_main)
    setpx(shd, fx, fy, 8)
    -- Brass clockwork joint rivet at knee & ankle
    ellipse(base, kx, ky, 1.5, 1.5, 29)
    setpx(hi, kx - 0.5, ky - 0.5, 31)
    setpx(base, ax, ay, 18) -- verdigris joint ring
  end

  -- 8 articulated legs splayed symmetrically in top-down 3/4 pose
  -- Back pair
  draw_leg(18, 19, 11, 12, 6, 17, 4, 24, true)
  draw_leg(29, 19, 36, 12, 41, 17, 43, 24, false)
  -- Mid-back pair
  draw_leg(17, 23, 9, 19, 4, 25, 3, 33, true)
  draw_leg(30, 23, 38, 19, 43, 25, 44, 33, false)
  -- Mid-front pair
  draw_leg(17, 26, 10, 27, 6, 33, 6, 40, true)
  draw_leg(30, 26, 37, 27, 41, 33, 41, 40, false)
  -- Front pincer-legs
  draw_leg(18, 29, 13, 33, 12, 39, 14, 43, true)
  draw_leg(29, 29, 34, 33, 35, 39, 33, 43, false)

  -- Large rear carved bronze abdomen carapace (Shang taotie shell)
  ellipse(base, 23.5, 16.5, 10.5, 8.8, 28)
  -- Dark bronze lower shading & top-left specular dome
  for y = 8, 25 do
    for x = 13, 34 do
      local nx, ny = (x - 23.5) / 10.5, (y - 16.5) / 8.8
      local d = nx * nx + ny * ny
      if d <= 1.0 then
        if ny > 0.35 or nx > 0.55 then
          setpx(shd, x, y, d > 0.72 and 8 or 24)
        elseif ny < -0.25 and nx < 0.25 then
          setpx(hi, x, y, d < 0.45 and 31 or 29)
        end
      end
    end
  end
  -- Verdigris jade patina geometric bands carved on abdomen
  line(base, 17, 13, 30, 13, 18)
  line(hi, 17, 12, 26, 12, 20)
  line(base, 15, 18, 32, 18, 17)
  line(base, 23, 9, 23, 22, 18); setpx(hi, 23, 10, 20)
  -- Glowing cyan spirit-core medallion set into abdomen crest
  ellipse(shd, 23.5, 15.5, 3.0, 2.5, 0)
  ellipse(glow, 23.5, 15.5, 2.0, 1.6, 30)
  setpx(glow, 23, 15, 31)

  -- Segmented armored waist collar
  rect(shd, 19, 23, 10, 3, 8)
  line(base, 19, 24, 28, 24, 29)

  -- Sculpted bronze cephalothorax head casing
  ellipse(base, 23.5, 29.0, 7.6, 5.6, 28)
  for y = 24, 34 do
    for x = 16, 31 do
      local nx, ny = (x - 23.5) / 7.6, (y - 29.0) / 5.6
      if nx * nx + ny * ny <= 1.0 then
        if nx < -0.1 and ny < -0.1 then setpx(hi, x, y, 29)
        elseif ny > 0.4 or nx > 0.5 then setpx(shd, x, y, 24) end
      end
    end
  end
  -- Verdigris brow chevron inlay
  line(base, 18, 27, 23, 26, 18)
  line(base, 24, 26, 29, 27, 18)

  -- Recessed dark eye faceplate + glowing cyan spirit-stone eye cluster (6 eyes!)
  rect(shd, 18, 29, 11, 3, 0)
  setpx(glow, 19, 30, 30); setpx(glow, 21, 30, 31); setpx(glow, 22, 31, 30)
  setpx(glow, 25, 31, 30); setpx(glow, 26, 30, 31); setpx(glow, 28, 30, 30)

  -- Curved sharp bronze clockwork mandibles / fangs
  line(base, 20, 33, 19, 37, 29); line(shd, 21, 33, 20, 37, 24); setpx(hi, 19, 37, 31)
  line(base, 27, 33, 28, 37, 29); line(shd, 26, 33, 27, 37, 24); setpx(hi, 28, 37, 31)

  return shd, base, hi, glow
end

-- ---------------------------------------------------------------------------
-- LANTERN MOTH (48x48)
-- ---------------------------------------------------------------------------
local function build_lantern_moth()
  local w, h = 48, 48
  local shd, base, hi, glow = make_img(w, h), make_img(w, h), make_img(w, h), make_img(w, h)

  -- Sweeping upper forewings (velvet indigo-violet + emerald border + golden eye-spots)
  for y = 11, 29 do
    for x = 4, 43 do
      local dx = math.abs(x - 23.5)
      if dx >= 3.0 then
        local span = 20.0 - math.abs(y - 17.0) * 0.72
        if y < 14 then span = span - (14 - y) * 1.4 end
        if y > 24 then span = span - (y - 24) * 1.2 end
        if dx <= span then
          local is_left = (x < 24)
          local edge = (dx >= span - 1.8) or (y <= 13)
          local inner_band = (dx >= span - 4.0 and dx < span - 1.8)
          if edge then
            setpx(is_left and base or shd, x, y, is_left and 18 or 17)
          elseif inner_band then
            setpx(is_left and hi or base, x, y, is_left and 20 or 18)
          else
            setpx(is_left and base or shd, x, y, is_left and 5 or 3)
          end
        end
      end
    end
  end
  -- Luminous golden eye-spots on upper wings
  for _, cx in ipairs({ 13, 34 }) do
    ellipse(shd, cx, 19, 3.8, 3.4, 24)
    ellipse(base, cx, 19, 2.8, 2.4, 28)
    ellipse(hi, cx, 19, 1.8, 1.5, 29)
    setpx(glow, cx - 0.5, 18.5, 31)
    setpx(glow, cx + 0.5, 19.5, 30)
  end
  -- Lower hindwings with graceful emerald scalloped tails
  for y = 26, 39 do
    for x = 10, 37 do
      local dx = math.abs(x - 23.5)
      if dx >= 3.5 then
        local hw = 13.5 - (y - 26) * 0.65
        if dx <= hw then
          local is_left = (x < 24)
          if y >= 35 or dx >= hw - 1.5 then
            setpx(is_left and base or shd, x, y, is_left and 19 or 17)
          else
            setpx(is_left and base or shd, x, y, is_left and 4 or 2)
          end
        end
      end
    end
  end
  -- Wing trailing swallow-tails
  line(base, 14, 37, 12, 42, 18); setpx(hi, 12, 41, 20)
  line(shd, 33, 37, 35, 42, 17); setpx(base, 35, 41, 18)
  -- Tiny cyan star dust on forewing tips
  setpx(glow, 8, 14, 30); setpx(glow, 39, 14, 30)
  setpx(hi, 10, 15, 15); setpx(base, 37, 15, 14)

  -- Fuzzy indigo thorax & warm glowing paper-lantern abdomen!
  ellipse(base, 23.5, 18.0, 3.8, 4.2, 4)
  ellipse(hi, 22.5, 16.5, 2.0, 2.0, 6)
  -- Glowing amber-to-cyan lantern abdomen segments
  ellipse(shd, 23.5, 29.0, 4.2, 7.2, 24)
  ellipse(base, 23.5, 29.0, 3.4, 6.2, 28)
  ellipse(hi, 23.0, 28.0, 2.2, 4.4, 29)
  -- Bright glowing lantern core
  ellipse(glow, 23.5, 30.0, 1.8, 2.6, 30)
  setpx(glow, 23, 29, 31); setpx(glow, 24, 30, 31)
  -- Horizontal dark lantern rib bands across abdomen
  line(shd, 20, 26, 27, 26, 24)
  line(shd, 20, 31, 27, 31, 24)
  line(shd, 21, 34, 26, 34, 24)

  -- Head, glowing eyes & sweeping feathery golden antennae
  ellipse(base, 23.5, 13.0, 2.8, 2.4, 3)
  setpx(glow, 22, 13, 30); setpx(glow, 25, 13, 30)
  line(base, 21, 11, 15, 6, 28); line(hi, 20, 10, 15, 5, 29); setpx(hi, 16, 8, 29); setpx(hi, 18, 7, 29)
  line(base, 26, 11, 32, 6, 28); line(hi, 27, 10, 32, 5, 29); setpx(hi, 31, 8, 29); setpx(hi, 29, 7, 29)

  return shd, base, hi, glow
end

local out_dir = lib.join_path(palettes.repo_root, "art/aseprite")
do
  local s, b, h, g = build_moss_jiangshi()
  save_layered(lib.join_path(out_dir, "moss_jiangshi.aseprite"), s, b, h, g)
end
do
  local s, b, h, g = build_bronze_spider()
  save_layered(lib.join_path(out_dir, "bronze_spider.aseprite"), s, b, h, g)
end
do
  local s, b, h, g = build_lantern_moth()
  save_layered(lib.join_path(out_dir, "lantern_moth.aseprite"), s, b, h, g)
end
