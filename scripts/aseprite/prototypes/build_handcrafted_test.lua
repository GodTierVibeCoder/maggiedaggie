-- 100% Pure Hand-Crafted Layered Aseprite Pixel Art Style Test (ZERO AI image generation).
-- Uses true painter's order so eyes, bangs, mouths, talismans, and shadows never get overwritten!
-- Builds 4 crisp sprites inside art/aseprite/_style_test/:
--   - wanderer_hand.aseprite              (48x48, cloth_ramp 12..15 compatible)
--   - herbalist_hand.aseprite             (48x48)
--   - corpse_king_hand.aseprite           (72x72)
--   - dragon_scale_war_robe_hand.aseprite (48x48)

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
    for x = x0, x0 + w - 1 do setpx(img, x, y, slot) end
  end
end
local function ellipse(img, cx, cy, rx, ry, slot)
  for y = math.floor(cy - ry), math.ceil(cy + ry) do
    for x = math.floor(cx - rx), math.ceil(cx + rx) do
      local nx, ny = (x - cx) / rx, (y - cy) / ry
      if nx * nx + ny * ny <= 1.0 then setpx(img, x, y, slot) end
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

local function save_hand(out_path, w, h, base, glow)
  local merged = make_img(w, h)
  merged:drawImage(base, Point(0, 0))
  merged:drawImage(glow, Point(0, 0))
  local outline = lib.add_outline_image(merged, ref[1])
  local spr, layers = lib.new_layered_sprite(w, h, ref, 16)
  spr:newCel(layers["Outline"], 1, outline, Point(0, 0))
  spr:newCel(layers["Base"], 1, base, Point(0, 0))
  spr:newCel(layers["Glow"], 1, glow, Point(0, 0))
  lib.ensure_dir(lib.dirname(out_path))
  spr:saveAs(out_path)
  spr:close()
  print("SAVED HANDCRAFTED: " .. lib.normalize_path(out_path) .. string.format(" (%dx%d)", w, h))
end

-- ============================================================================
-- 1. WANDERER (48x48, cloth_ramp 12..15 compatible, crisp cel-shaded RPG style)
-- ============================================================================
local function build_wanderer()
  local w, h = 48, 48
  local img, glow = make_img(w, h), make_img(w, h)

  -- Back-slung Jian sword hilt (top-left) & scabbard (bottom-right)
  line(img, 12, 13, 17, 20, 24)
  line(img, 13, 13, 18, 20, 25)
  ellipse(img, 12, 12, 1.5, 1.5, 28); setpx(img, 11, 11, 29)
  line(img, 14, 20, 18, 17, 28); setpx(img, 15, 19, 29)
  line(img, 30, 31, 35, 38, 2)
  line(img, 31, 31, 36, 38, 4)
  setpx(img, 35, 38, 28); setpx(img, 36, 38, 29)

  -- Flowing crimson hair ribbon behind right side of head
  line(img, 28, 7, 32, 12, 24); line(img, 29, 7, 33, 11, 25)
  line(img, 31, 11, 32, 16, 24); setpx(img, 30, 10, 26)

  -- Boots (clean planted stance)
  rect(img, 17, 39, 5, 4, 2); rect(img, 17, 39, 4, 2, 4); line(img, 17, 42, 21, 42, 1)
  rect(img, 26, 39, 5, 4, 2); rect(img, 26, 39, 4, 2, 4); line(img, 26, 42, 30, 42, 1)

  -- Lower layered Hanfu skirt (exact cloth_ramp slots 12..15!)
  for y = 30, 39 do
    local sp = math.floor((y - 30) * 0.35)
    for x = 16 - sp, 31 + sp do
      local col = 13
      if x >= 27 + math.floor(sp * 0.4) then col = 12
      elseif x <= 18 then col = 14 end
      if y == 39 then col = 12 end
      setpx(img, x, y, col)
    end
  end
  -- Clean center split & subtle inner fold
  line(img, 23, 31, 23, 39, 12)
  line(img, 22, 32, 22, 38, 14)
  line(img, 17, 33, 16, 38, 12)

  -- Draped martial sleeves
  for y = 21, 31 do
    local flare = (y > 24 and y < 30) and 1 or 0
    for x = 13 - flare, 17 do
      setpx(img, x, y, (x <= 14 - flare) and 14 or (x == 17 and 12 or 13))
    end
    for x = 30, 34 + flare do
      setpx(img, x, y, (x >= 33 + flare or x == 30) and 12 or 13)
    end
  end
  -- Dark sleeve cuff lining + warm hands
  line(img, 13, 29, 17, 29, 12); line(img, 30, 29, 34, 29, 12)
  rect(img, 14, 30, 3, 3, 28); setpx(img, 14, 30, 29)
  rect(img, 30, 30, 3, 3, 28); setpx(img, 32, 32, 24)

  -- Upper torso Hanfu robe (slots 12..15)
  for y = 20, 28 do
    for x = 17, 30 do
      setpx(img, x, y, (x < 21) and 14 or (x > 27 and 12 or 13))
    end
  end
  -- Neck & crisp crossed V-collar (ivory inner + folded lavender outer lapel)
  rect(img, 22, 19, 4, 2, 28); setpx(img, 23, 19, 29)
  line(img, 20, 20, 24, 24, 31); line(img, 27, 20, 24, 23, 31)
  line(img, 19, 20, 24, 26, 15); line(img, 28, 20, 24, 25, 14)

  -- Bold crimson waist sash + hanging ribbon & glowing jade disc pendant
  rect(img, 16, 27, 16, 3, 25)
  line(img, 16, 27, 27, 27, 26)
  line(img, 16, 29, 31, 29, 24)
  rect(img, 21, 27, 5, 3, 24); line(img, 22, 27, 24, 27, 26)
  line(img, 21, 30, 20, 34, 25); line(img, 22, 30, 22, 33, 24)
  ellipse(img, 25, 32, 1.8, 1.8, 18); setpx(img, 24, 31, 20); setpx(glow, 25, 32, 22)

  -- Rounded heroic chibi-RPG head (clean warm peach cel-shading!)
  rect(img, 16, 13, 2, 3, 28); setpx(img, 16, 13, 29) -- left ear
  rect(img, 30, 13, 2, 3, 28) -- right ear
  ellipse(img, 23.5, 13.5, 6.8, 6.2, 28)
  ellipse(img, 22.8, 13.0, 5.2, 4.6, 29)
  -- Soft warm cheeks & tiny determined smile
  setpx(img, 19, 16, 27); setpx(img, 28, 16, 27)
  line(img, 23, 17, 24, 17, 24)

  -- Crisp iconic 2x3 dark eyes + white catchlights (drawn OVER face!)
  rect(img, 19, 13, 2, 3, 1); setpx(glow, 19, 13, 31)
  rect(img, 26, 13, 2, 3, 1); setpx(glow, 26, 13, 31)
  -- Expressive angled eyebrows
  line(img, 18, 11, 21, 12, 2)
  line(img, 26, 12, 29, 11, 2)

  -- Sweeping dark-indigo hair + asymmetrical bangs + high topknot & gold hairpin
  for y = 6, 11 do
    for x = 16, 31 do
      local dx = (x - 23.5) / 7.8
      local dy = (y - 10.5) / 4.8
      if dx * dx + dy * dy <= 1.0 then
        local c = (y <= 8 and x < 26) and 4 or (x > 27 and 1 or 2)
        setpx(img, x, y, c)
      end
    end
  end
  -- Sweeping side framing locks
  line(img, 16, 9, 16, 16, 2); line(img, 17, 9, 17, 13, 3)
  line(img, 31, 9, 31, 16, 1); line(img, 30, 9, 30, 13, 2)
  -- Asymmetrical bangs sweeping down onto forehead
  line(img, 18, 10, 19, 12, 2); setpx(img, 19, 10, 4)
  line(img, 21, 9, 23, 12, 2); setpx(img, 22, 10, 4)
  line(img, 25, 9, 26, 11, 2)
  line(img, 28, 9, 29, 12, 1)
  -- High Daoist topknot + gold crown ring & horizontal hairpin
  ellipse(img, 23.5, 4.5, 3.2, 2.4, 2)
  setpx(img, 22, 3, 4); setpx(img, 23, 3, 4)
  line(img, 20, 6, 27, 6, 28); line(img, 21, 6, 24, 6, 29)
  line(img, 18, 5, 29, 4, 29); setpx(img, 18, 5, 31); setpx(img, 29, 4, 28)

  return img, glow
end

-- ============================================================================
-- 2. HERBALIST (48x48, pure crisp cel-shaded douli hat + herb basket)
-- ============================================================================
local function build_herbalist()
  local w, h = 48, 48
  local img, glow = make_img(w, h), make_img(w, h)

  -- Woven wicker herb basket behind right shoulder
  rect(img, 29, 17, 10, 13, 10)
  for y = 19, 28, 3 do line(img, 30, y, 38, y, 8) end
  for x = 31, 37, 3 do line(img, x, 18, x, 29, 9) end
  line(img, 29, 17, 38, 17, 28)
  -- Lush bright emerald herbs & crimson lingzhi overflowing!
  ellipse(img, 32, 15, 3.2, 2.4, 18); setpx(img, 31, 14, 20); setpx(img, 32, 14, 21)
  ellipse(img, 36, 16, 2.5, 2.2, 19); setpx(img, 36, 15, 22)
  ellipse(img, 34, 13, 2.6, 1.5, 26); setpx(img, 33, 12, 27); line(img, 34, 14, 34, 16, 25)

  -- Boots
  rect(img, 17, 39, 5, 4, 8); line(img, 17, 39, 20, 39, 10)
  rect(img, 25, 39, 5, 4, 8); line(img, 25, 39, 28, 39, 10)

  -- Forest-emerald mountain tunic & skirt (clean 3-tone cel shading)
  for y = 21, 39 do
    local sp = (y > 28) and math.floor((y - 28) * 0.3) or 0
    for x = 15 - sp, 31 + sp do
      local c = (x <= 18) and 19 or (x >= 27 + math.floor(sp * 0.4) and 16 or 18)
      if y == 39 then c = 16 end
      setpx(img, x, y, c)
    end
  end
  -- Cream-gold tunic lapel trim
  line(img, 19, 21, 24, 27, 28); line(img, 27, 21, 24, 26, 28)
  line(img, 20, 21, 24, 25, 29)
  -- Wide dark emerald sleeves + hands
  for y = 22, 31 do
    for x = 12, 16 do setpx(img, x, y, x == 12 and 19 or 17) end
    for x = 30, 34 do setpx(img, x, y, x == 34 and 16 or 17) end
  end
  rect(img, 12, 30, 4, 3, 28); setpx(img, 12, 30, 29)
  rect(img, 31, 30, 4, 3, 28)
  -- Cute green spirit-herb sprig held in left hand
  line(img, 13, 29, 10, 25, 18); ellipse(img, 9, 24, 2.2, 1.5, 20); setpx(glow, 9, 24, 22)

  -- Warm amber leather waist belt & stitched medicine pouch
  rect(img, 14, 28, 18, 3, 10)
  line(img, 14, 28, 28, 28, 28)
  line(img, 14, 30, 31, 30, 8)
  rect(img, 26, 30, 5, 4, 28); setpx(img, 27, 30, 29); setpx(img, 28, 32, 24)

  -- Clean warm face under wide bamboo Douli hat
  ellipse(img, 23, 18.5, 5.8, 4.8, 28)
  ellipse(img, 22.6, 18.8, 4.4, 3.6, 29)
  -- Side hair locks
  line(img, 17, 15, 17, 21, 2); line(img, 29, 15, 29, 21, 2)
  -- Crisp under-brim shadow across forehead (drawn before eyes!)
  line(img, 18, 15, 28, 15, 10)
  line(img, 18, 16, 28, 16, 24)
  -- Crisp 2x2 dark eyes + white catchlights + gentle smile
  rect(img, 19, 17, 2, 2, 1); setpx(glow, 19, 17, 31)
  rect(img, 25, 17, 2, 2, 1); setpx(glow, 25, 17, 31)
  setpx(img, 20, 20, 27); setpx(img, 26, 20, 27)
  line(img, 22, 21, 24, 21, 24)

  -- Iconic wide woven golden-bamboo conical Douli hat (smooth curved cone!)
  for y = 5, 15 do
    local t = (y - 5) / 10.0
    local half = 1.5 + t * 14.5
    local cx = 23
    for x = math.floor(cx - half), math.ceil(cx + half) do
      local nx = (x - cx) / math.max(half, 1)
      local c = 28
      if y == 15 then c = 8
      elseif y == 14 then c = 10
      elseif nx < -0.25 and y < 13 then c = 29
      elseif nx > 0.35 then c = 10 end
      if y >= 7 and y <= 13 and ((x - cx) % 4 == 0) and nx > -0.6 and nx < 0.7 then
        c = (c == 29) and 28 or 10
      end
      setpx(img, x, y, c)
    end
  end
  setpx(img, 22, 5, 31); setpx(img, 23, 5, 29)

  return img, glow
end

-- ============================================================================
-- 3. CORPSE KING (72x72, crisp SNES/GBA boss pixel art!)
-- ============================================================================
local function build_corpse_king()
  local w, h = 72, 72
  local img, glow = make_img(w, h), make_img(w, h)

  -- Flowing tattered imperial purple-and-gold Qing court robe
  for y = 38, 65 do
    local sp = math.floor((y - 38) * 0.45)
    for x = 22 - sp, 49 + sp do
      local tattered = (y >= 62 and ((x * 3 + y) % 7 == 0))
      if not tattered then
        local col = (x <= 26) and 4 or (x >= 44 and 2 or 3)
        if y >= 63 then col = 1 end
        setpx(img, x, y, col)
      end
    end
  end
  -- Bold imperial gold front robe trim + dark indigo under-robe
  for y = 40, 62 do
    setpx(img, 31, y, 24); setpx(img, 32, y, 25); setpx(img, 39, y, 25); setpx(img, 40, y, 24)
    setpx(img, 33, y, 29); setpx(img, 38, y, 28)
    for x = 34, 37 do setpx(img, x, y, 1) end
  end
  -- Gold cloud hem motif
  for x = 14, 57, 4 do
    if x < 30 or x > 41 then
      setpx(img, x, 60, 28); setpx(img, x + 1, 59, 29); setpx(img, x + 2, 60, 28)
    end
  end

  -- Upper torso robe + ornate Qing shoulder collar
  for y = 27, 42 do
    for x = 21, 50 do
      setpx(img, x, y, (x < 28) and 4 or (x > 44 and 2 or 3))
    end
  end
  -- Crimson-and-gold Mandarin chest rank square
  rect(img, 29, 34, 14, 11, 24)
  rect(img, 30, 35, 12, 9, 25)
  line(img, 29, 34, 42, 34, 29); line(img, 29, 44, 42, 44, 28)
  line(img, 29, 34, 29, 44, 28); line(img, 42, 34, 42, 44, 24)
  ellipse(img, 35.5, 39.5, 3.6, 2.8, 28)
  setpx(img, 35, 38, 29); setpx(img, 36, 39, 31); setpx(img, 36, 41, 24)

  -- Rounded gold-trimmed cloud collar capelet
  for y = 26, 33 do
    local half = 16 - (y - 26) * 0.5
    for x = math.floor(36 - half), math.ceil(35 + half) do
      if y == 33 or y == 32 then setpx(img, x, y, x < 36 and 29 or 28)
      elseif math.abs(x - 35.5) > 5 then setpx(img, x, y, x < 36 and 25 or 24) end
    end
  end

  -- Wide billowing Qing funeral sleeves + clawed necrotic hands
  for y = 29, 44 do
    local reach = (y < 36) and (y - 29) or 7
    local x0 = 13 - math.floor(reach * 0.5)
    for x = x0, 23 do
      local c = (y <= 31) and 4 or (y >= 41 and 1 or 3)
      if x <= x0 + 1 and y >= 33 and y <= 41 then c = 28 end
      setpx(img, x, y, c)
    end
    local x1 = 58 + math.floor(reach * 0.5)
    for x = 48, x1 do
      local c = (y <= 31) and 3 or (y >= 41 and 1 or 2)
      if x >= x1 - 1 and y >= 33 and y <= 41 then c = 28 end
      setpx(img, x, y, c)
    end
  end
  ellipse(img, 11, 36, 4.5, 3.6, 19); setpx(img, 10, 35, 21); setpx(img, 13, 38, 17)
  line(img, 7, 34, 4, 36, 1); line(img, 6, 36, 3, 39, 1); line(img, 8, 39, 6, 42, 1)
  ellipse(img, 60, 36, 4.5, 3.6, 18); setpx(img, 59, 35, 20); setpx(img, 62, 38, 16)
  line(img, 64, 34, 67, 36, 1); line(img, 65, 36, 68, 39, 1); line(img, 63, 39, 65, 42, 1)

  -- Necrotic jade skull/face of the Corpse King
  ellipse(img, 35.5, 22.0, 8.2, 7.6, 19)
  ellipse(img, 34.2, 20.6, 5.4, 4.6, 21)
  ellipse(img, 30.0, 24.5, 2.2, 1.8, 17)
  ellipse(img, 41.0, 24.5, 2.2, 1.8, 17)
  -- Deep dark eye sockets + blazing crimson eyes! (drawn OVER face!)
  rect(img, 28, 19, 6, 4, 1); rect(glow, 29, 20, 4, 2, 26); setpx(glow, 31, 20, 31)
  rect(img, 38, 19, 6, 4, 1); rect(glow, 39, 20, 4, 2, 26); setpx(glow, 40, 20, 31)
  -- Grim snarling mouth with sharp ivory fangs!
  rect(img, 31, 25, 10, 3, 1)
  line(img, 32, 25, 39, 25, 31)
  setpx(img, 32, 26, 31); setpx(img, 39, 26, 31)

  -- Crooked golden beaded imperial Qing crown!
  rect(img, 25, 11, 22, 6, 3)
  line(img, 25, 11, 46, 11, 28)
  line(img, 20, 9, 51, 11, 28)
  line(img, 20, 8, 51, 10, 29)
  line(img, 20, 10, 51, 12, 24)
  for _, bx in ipairs({ 22, 25, 46, 49 }) do
    for by = 11, 17, 2 do
      setpx(img, bx, by, by % 4 == 1 and 31 or 29)
    end
  end
  ellipse(img, 36, 7, 3.0, 2.4, 25); setpx(img, 35, 6, 27); setpx(glow, 35, 6, 31)

  -- Iconic yellow Daoist paper sealing talisman hanging down over brow!
  rect(img, 34, 11, 5, 10, 29)
  line(img, 34, 11, 34, 20, 31)
  line(img, 38, 12, 38, 20, 28)
  line(img, 35, 13, 37, 13, 25)
  setpx(img, 36, 14, 26); line(img, 35, 16, 37, 15, 25)
  setpx(img, 36, 17, 26); line(img, 35, 19, 37, 19, 25)

  -- Floating cyan corpse-fire soul wisps on Glow layer!
  local function wisp(cx, cy)
    ellipse(glow, cx, cy, 2.2, 2.6, 30)
    setpx(glow, cx, cy - 1, 31)
    setpx(glow, cx, cy - 3, 30)
  end
  wisp(15, 21); wisp(56, 20); wisp(12, 50); wisp(59, 49)

  return img, glow
end

-- ============================================================================
-- 4. DRAGON SCALE WAR ROBE (48x48, sculpted RPG armor icon, pure cel clusters)
-- ============================================================================
local function build_dragon_robe()
  local w, h = 48, 48
  local img, glow = make_img(w, h), make_img(w, h)

  -- Swept dark emerald flared sleeves
  for y = 14, 28 do
    local sp = math.floor((y - 14) * 0.35)
    for x = 8 - sp, 15 do setpx(img, x, y, x == 8 - sp and 19 or (x >= 14 and 16 or 17)) end
    for x = 32, 39 + sp do setpx(img, x, y, x >= 38 + sp and 16 or (x <= 33 and 16 or 17)) end
    if y == 26 or y == 27 then
      for x = 8 - sp, 14 do setpx(img, x, y, y == 26 and 29 or 28) end
      for x = 33, 39 + sp do setpx(img, x, y, y == 26 and 28 or 24) end
    end
  end

  -- Flared armored battle skirt tassets
  for y = 28, 42 do
    local sp = math.floor((y - 28) * 0.42)
    for x = 14 - sp, 33 + sp do
      local is_center = (x >= 20 and x <= 27)
      if is_center then
        if x == 20 or x == 27 or y == 41 then setpx(img, x, y, x == 20 and 29 or 28)
        elseif y == 42 then setpx(img, x, y, 24)
        else setpx(img, x, y, (x < 24) and 19 or 18) end
      else
        if x == 14 - sp or x == 33 + sp or y == 42 then setpx(img, x, y, 24)
        elseif y == 40 or y == 41 then setpx(img, x, y, x < 24 and 29 or 28)
        elseif y == 34 or y == 38 then setpx(img, x, y, 16)
        elseif x == 19 or x == 28 then setpx(img, x, y, x == 19 and 26 or 25)
        else setpx(img, x, y, x < 24 and 18 or 17) end
      end
    end
  end
  -- Gold diamond crest on center apron
  line(img, 23, 33, 21, 36, 29); line(img, 24, 33, 26, 36, 28)
  line(img, 21, 36, 23, 39, 28); line(img, 26, 36, 24, 39, 28)
  setpx(glow, 23, 36, 30); setpx(glow, 24, 36, 22)

  -- Sculpted emerald dragon-scale torso cuirass
  for y = 11, 27 do
    local half = (y < 14) and (7 + (y - 11)) or 9
    for x = 24 - half, 23 + half do
      if y <= 14 and math.abs(x - 23.5) <= 3.0 then
        setpx(img, x, y, 1)
      else
        setpx(img, x, y, (x < 22) and 19 or (x > 29 and 16 or 18))
      end
    end
  end
  -- Crisp staggered 2-tone dragon scales
  for row = 0, 3 do
    local sy = 16 + row * 3
    local off = (row % 2 == 0) and 0 or 2
    for sx = 17 + off, 29, 4 do
      setpx(img, sx, sy, 21); setpx(img, sx + 1, sy, 19)
      setpx(img, sx, sy + 1, 16); setpx(img, sx + 1, sy + 1, 16)
    end
  end

  -- Crossed gold-and-ivory Hanfu lapel collar
  for i = 0, 8 do
    local y = 10 + i
    local lx = 18 + math.floor(i * 0.7)
    setpx(img, lx - 1, y, 24); setpx(img, lx, y, 26); setpx(img, lx + 1, y, i < 5 and 31 or 29); setpx(img, lx + 2, y, 28)
    if i < 5 then
      local rx = 29 - math.floor(i * 0.7)
      setpx(img, rx + 1, y, 24); setpx(img, rx, y, 25); setpx(img, rx - 1, y, 29); setpx(img, rx - 2, y, 28)
    end
  end
  line(img, 20, 9, 27, 9, 28); line(img, 20, 10, 24, 10, 29)

  -- Swept winged golden dragon pauldrons (cleanly attached!)
  local function pauldron(cx, side)
    for dy = -4, 4 do
      for dx = -5, 5 do
        local dist = (dx / 5.4) ^ 2 + (dy / 4.2) ^ 2
        if dist <= 1.0 then
          local px, py = cx + dx, 14 + dy
          if dy == 1 then setpx(img, px, py, 24)
          elseif side == -1 and dy < 0 then setpx(img, px, py, dx < 0 and 31 or 29)
          elseif side == 1 and dx > 1 then setpx(img, px, py, 24)
          else setpx(img, px, py, 28) end
        end
      end
    end
    line(img, cx + side * 4, 11, cx + side * 6, 9, side == -1 and 31 or 29)
    setpx(img, cx + side * 5, 11, 28)
    setpx(img, cx, 13, 22); setpx(img, cx, 14, 16)
  end
  pauldron(11, -1); pauldron(36, 1)

  -- Broad imperial crimson sash + gleaming jade dragon clasp
  rect(img, 14, 26, 20, 4, 25)
  line(img, 14, 26, 26, 26, 29); line(img, 27, 26, 33, 26, 28)
  line(img, 14, 29, 33, 29, 24)
  rect(img, 20, 25, 8, 5, 28)
  line(img, 20, 25, 26, 25, 29); setpx(img, 20, 25, 31)
  line(img, 21, 29, 27, 29, 24)
  rect(img, 22, 26, 4, 3, 20)
  setpx(glow, 22, 26, 31); setpx(glow, 23, 26, 30)

  return img, glow
end

local out_dir = lib.join_path(palettes.repo_root, "art/aseprite/_style_test")
lib.ensure_dir(out_dir)

do local b, g = build_wanderer(); save_hand(lib.join_path(out_dir, "wanderer_hand.aseprite"), 48, 48, b, g) end
do local b, g = build_herbalist(); save_hand(lib.join_path(out_dir, "herbalist_hand.aseprite"), 48, 48, b, g) end
do local b, g = build_corpse_king(); save_hand(lib.join_path(out_dir, "corpse_king_hand.aseprite"), 72, 72, b, g) end
do local b, g = build_dragon_robe(); save_hand(lib.join_path(out_dir, "dragon_scale_war_robe_hand.aseprite"), 48, 48, b, g) end
