-- Pure layered Aseprite pixel-art prototypes (Prototype A).
-- Generates 4 animated 48x48 .aseprite files inside art/aseprite/_prototypes/
-- with 5 clean layers (Outline, Shadows, Base, Highlights, Glow) and 4 frames.
-- Zero modifications to mods/core/sprites/.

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

local function C(slot)
  return lib.slot_rgba(ref, slot)
end

local function make_img(w, h)
  local img = Image(w, h, ColorMode.RGB)
  img:clear(pc.rgba(0, 0, 0, 0))
  return img
end

local function is_opaque(img, x, y)
  if x < 0 or y < 0 or x >= img.width or y >= img.height then
    return false
  end
  return pc.rgbaA(img:getPixel(x, y)) >= 128
end

local function setpx(img, x, y, slot)
  if slot == nil then
    return
  end
  local ix = math.floor(x)
  local iy = math.floor(y)
  if ix >= 0 and iy >= 0 and ix < img.width and iy < img.height then
    img:drawPixel(ix, iy, C(slot))
  end
end

local function erasepx(img, x, y)
  local ix = math.floor(x)
  local iy = math.floor(y)
  if ix >= 0 and iy >= 0 and ix < img.width and iy < img.height then
    img:drawPixel(ix, iy, pc.rgba(0, 0, 0, 0))
  end
end

-- 2x2 Bayer matrix values in [0..3]
local BAYER2 = {
  { 0, 2 },
  { 3, 1 },
}

local function bayer_pick(x, y, frac, slot_low, slot_high)
  local ix = math.floor(x)
  local iy = math.floor(y)
  local threshold = (BAYER2[(iy % 2) + 1][(ix % 2) + 1] + 0.5) / 4.0
  if frac > threshold then
    return slot_high
  end
  return slot_low
end

-- Bresenham-clean line
local function draw_line(img, x0, y0, x1, y1, slot)
  local ix0, iy0 = math.floor(x0 + 0.5), math.floor(y0 + 0.5)
  local ix1, iy1 = math.floor(x1 + 0.5), math.floor(y1 + 0.5)
  local dx = math.abs(ix1 - ix0)
  local dy = -math.abs(iy1 - iy0)
  local sx = ix0 < ix1 and 1 or -1
  local sy = iy0 < iy1 and 1 or -1
  local err = dx + dy
  while true do
    setpx(img, ix0, iy0, slot)
    if ix0 == ix1 and iy0 == iy1 then
      break
    end
    local e2 = 2 * err
    if e2 >= dy then
      err = err + dy
      ix0 = ix0 + sx
    end
    if e2 <= dx then
      err = err + dx
      iy0 = iy0 + sy
    end
  end
end

local function fill_rect(img, x0, y0, w, h, slot)
  for y = y0, y0 + h - 1 do
    for x = x0, x0 + w - 1 do
      setpx(img, x, y, slot)
    end
  end
end

local function fill_ellipse(img, cx, cy, rx, ry, slot)
  for y = math.floor(cy - ry), math.ceil(cy + ry) do
    for x = math.floor(cx - rx), math.ceil(cx + rx) do
      local nx = (x - cx) / rx
      local ny = (y - cy) / ry
      if nx * nx + ny * ny <= 1.0 then
        setpx(img, x, y, slot)
      end
    end
  end
end

-- Merge multiple RGBA images (bottom-to-top) for silhouette outline calculation.
local function merge_images(w, h, list)
  local out = make_img(w, h)
  for _, img in ipairs(list) do
    if img then
      out:drawImage(img, Point(0, 0))
    end
  end
  return out
end

local function save_animated_prototype(out_path, frame_data_list, duration_sec)
  local spr, layers = lib.new_layered_sprite(48, 48, ref, 16)
  local num_frames = #frame_data_list
  for f = 2, num_frames do
    spr:newEmptyFrame()
  end
  for f = 1, num_frames do
    spr.frames[f].duration = duration_sec or 0.18
    local fd = frame_data_list[f]
    for _, lname in ipairs({ "Outline", "Shadows", "Base", "Highlights", "Glow" }) do
      local img = fd[lname]
      if img then
        local cel = layers[lname]:cel(f)
        if cel then
          cel.image = img
          cel.position = Point(0, 0)
        else
          spr:newCel(layers[lname], f, img, Point(0, 0))
        end
      end
    end
  end
  lib.ensure_dir(lib.dirname(out_path))
  spr:saveAs(out_path)
  spr:close()
  print("SAVED PROTOTYPE A: " .. lib.normalize_path(out_path) .. string.format(" (%d frames)", num_frames))
end

local function draw_star_mote(img, cx, cy, phase, slot_core, slot_arm)
  if phase == 0 then
    setpx(img, cx, cy, slot_arm)
  elseif phase == 1 then
    setpx(img, cx, cy, slot_core)
    setpx(img, cx - 1, cy, slot_arm)
    setpx(img, cx + 1, cy, slot_arm)
    setpx(img, cx, cy - 1, slot_arm)
    setpx(img, cx, cy + 1, slot_arm)
  elseif phase == 2 then
    setpx(img, cx, cy, slot_core)
    setpx(img, cx - 1, cy, slot_core)
    setpx(img, cx + 1, cy, slot_core)
    setpx(img, cx, cy - 1, slot_core)
    setpx(img, cx, cy + 1, slot_core)
    setpx(img, cx - 2, cy, slot_arm)
    setpx(img, cx + 2, cy, slot_arm)
    setpx(img, cx, cy - 2, slot_arm)
    setpx(img, cx, cy + 2, slot_arm)
  else
    setpx(img, cx, cy, slot_core)
    setpx(img, cx - 1, cy, slot_arm)
    setpx(img, cx + 1, cy, slot_arm)
  end
end

-- ============================================================================
-- 1. STARFALL HEAVEN JIAN (48x48, 4 frames)
-- ============================================================================
local function build_starfall_jian()
  local w, h = 48, 48
  local base = make_img(w, h)
  local shd = make_img(w, h)
  local hi = make_img(w, h)

  -- Diagonal unit vectors:
  -- axis from pommel (10,38) -> tip (43,5): (+1, -1)/sqrt(2)
  -- perp toward lower-right: (+1, +1)/sqrt(2)
  local ox, oy = 17.0, 31.0
  local inv_s2 = 0.70710678

  -- Flowing crimson silk tassel curling from pommel (8, 40)
  local tassel_pts = {
    { 7, 40, 25 }, { 6, 41, 25 }, { 5, 42, 24 },
    { 8, 41, 26 }, { 7, 42, 25 }, { 6, 43, 24 },
    { 9, 42, 26 }, { 10, 42, 27 }, { 11, 43, 26 }, { 12, 43, 25 }, { 13, 44, 24 },
    { 10, 43, 25 }, { 11, 44, 24 }, { 14, 44, 24 },
  }
  for _, p in ipairs(tassel_pts) do
    if p[3] >= 26 then
      setpx(base, p[1], p[2], p[3])
    else
      setpx(shd, p[1], p[2], p[3])
    end
  end
  -- Gold tassel ring cap
  setpx(base, 8, 39, 28)
  setpx(hi, 7, 39, 29)
  setpx(shd, 8, 40, 24)

  -- Golden pommel (faceted lotus knob at 9,38)
  fill_ellipse(base, 9.5, 38.5, 2.5, 2.5, 28)
  setpx(shd, 11, 39, 24)
  setpx(shd, 10, 40, 24)
  setpx(shd, 11, 40, 8)
  setpx(hi, 8, 37, 29)
  setpx(hi, 9, 37, 31)
  setpx(hi, 8, 38, 29)
  -- Tiny recessed star gem inside pommel
  setpx(hi, 9, 38, 30)

  -- Wrapped crimson silk hilt (11,36 -> 16,31)
  for s = 0, 5 do
    local hx = 11 + s
    local hy = 36 - s
    local odd = (s % 2 == 1)
    -- Diagonal grip thickness ~3px
    setpx(shd, hx + 1, hy + 1, odd and 24 or 1)
    setpx(base, hx, hy, odd and 26 or 25)
    setpx(base, hx - 1, hy, odd and 25 or 24)
    setpx(base, hx, hy + 1, odd and 24 or 25)
    setpx(hi, hx - 1, hy - 1, odd and 27 or 29)
  end

  -- Ornate winged golden cloud-scroll crossguard
  -- Sweeps symmetrically perpendicular to blade and arcs slightly up toward blade!
  for u = -8.5, 8.5, 0.5 do
    local au = math.abs(u)
    local sweep = 0.0
    if au > 2.5 then
      sweep = (au - 2.5) * 0.45
    end
    if au > 6.5 then
      sweep = sweep + (au - 6.5) * 0.55
    end
    local thick = (au < 2.2) and 2.2 or ((au < 6.0) and 1.45 or 0.9)
    for t = -thick + sweep, thick + sweep, 0.5 do
      local px = ox + (t + u) * inv_s2
      local py = oy + (-t + u) * inv_s2
      if t < sweep - 0.35 or u > 2.8 then
        setpx(shd, px, py, au > 5.5 and 24 or 24)
        setpx(base, px, py, 28)
      elseif t > sweep + 0.35 and u < -0.5 then
        setpx(hi, px, py, au > 6.0 and 31 or 29)
      else
        setpx(base, px, py, u < 0 and 29 or 28)
      end
    end
  end
  -- Clean sculpted border accents on guard shoulders (attached to guard silhouette)
  setpx(hi, 12, 24, 29)
  setpx(hi, 21, 33, 29)
  -- Central cyan star core gem nestled in crossguard
  setpx(shd, 17, 31, 3)
  setpx(base, 17, 30, 30)
  setpx(hi, 16, 30, 31)
  setpx(base, 18, 30, 14)

  -- Razor-sharp tapered double-edged starlight steel blade
  -- Scan every pixel (x, y) in bounding box for zero gaps & exact beveled edges!
  for y = 4, 33 do
    for x = 15, 44 do
      local dx = x - ox
      local dy = y - oy
      local t = (dx - dy) * inv_s2
      local u = (dx + dy) * inv_s2
      if t >= 1.2 and t <= 36.2 then
        local half_w
        if t < 4.5 then
          -- slight flared ricasso collar
          half_w = 3.25 - (t - 1.2) * 0.12
        elseif t < 27.5 then
          half_w = 2.85 - (t - 4.5) * 0.022
        else
          -- crisp diamond point taper
          half_w = math.max(0.0, 2.34 * (1.0 - (t - 27.5) / 8.7))
        end
        local au = math.abs(u)
        if au <= half_w then
          local norm_u = (half_w > 0.01) and (au / half_w) or 0.0
          -- Subtle fuller ridge along center
          if au < 0.62 and t < 31.0 then
            if t < 7.0 then
              setpx(base, x, y, 3)
            elseif (math.floor(t) % 5 == 0) then
              setpx(hi, x, y, 30)
            else
              setpx(base, x, y, bayer_pick(x, y, (t - 6) / 30.0, 2, 5))
            end
          elseif u < 0 then
            -- Upper-left lit bevel (crisp cool metallic sheen)
            if norm_u > 0.72 then
              setpx(hi, x, y, t > 26 and 31 or 15)
            elseif norm_u > 0.35 then
              setpx(base, x, y, bayer_pick(x, y, 0.35 + t / 48.0, 12, 14))
            else
              setpx(base, x, y, 6)
            end
          else
            -- Lower-right shaded bevel (deep indigo-steel -> violet edge)
            if norm_u > 0.78 then
              setpx(shd, x, y, bayer_pick(x, y, t / 36.0, 2, 6))
            elseif norm_u > 0.38 then
              setpx(shd, x, y, bayer_pick(x, y, t / 40.0, 3, 5))
            else
              setpx(shd, x, y, 2)
            end
          end
        end
      end
    end
  end
  -- Crisp needle tip highlight
  setpx(hi, 42, 6, 31)
  setpx(hi, 41, 7, 30)
  setpx(hi, 40, 8, 15)

  -- Subtle star engraving notches on the ricasso
  setpx(hi, 19, 28, 30)
  setpx(hi, 23, 24, 30)
  setpx(hi, 28, 19, 30)

  local merged_body = merge_images(w, h, { shd, base, hi })
  local outline = lib.add_outline_image(merged_body, ref[1])
  -- Erase stray detached crimson specks inside Starfall Jian glow region if any
  for y = 0, h - 1 do
    for x = 0, w - 1 do
      if is_opaque(merged_body, x, y) then
        local n8 = 0
        for oy = -1, 1 do
          for ox = -1, 1 do
            if (ox ~= 0 or oy ~= 0) and is_opaque(merged_body, x + ox, y + oy) then
              n8 = n8 + 1
            end
          end
        end
        if n8 == 0 then
          erasepx(shd, x, y)
          erasepx(base, x, y)
          erasepx(hi, x, y)
        end
      end
    end
  end
  merged_body = merge_images(w, h, { shd, base, hi })
  outline = lib.add_outline_image(merged_body, ref[1])

  local frames = {}
  local motes = {
    { { 33, 9 }, { 40, 15 }, { 26, 16 } },
    { { 33, 8 }, { 41, 14 }, { 26, 15 } },
    { { 34, 8 }, { 41, 15 }, { 25, 16 } },
    { { 33, 9 }, { 40, 14 }, { 26, 17 } },
  }
  for f = 1, 4 do
    local glow = make_img(w, h)
    -- Traveling cyan starlight pulse down the fuller
    local pulse_t = 8 + (f - 1) * 7
    for dt = 0, 3 do
      local px = math.floor(ox + (pulse_t + dt) * inv_s2 + 0.5)
      local py = math.floor(oy - (pulse_t + dt) * inv_s2 + 0.5)
      setpx(glow, px, py, (dt == 1 or dt == 2) and 31 or 30)
    end
    -- Twinkling tip star
    local tip_phase = (f % 2 == 1) and 1 or 2
    draw_star_mote(glow, 42, 6, tip_phase, 31, 30)
    -- Orbiting starlight motes
    local m = motes[f]
    draw_star_mote(glow, m[1][1], m[1][2], (f + 0) % 4, 31, 30)
    draw_star_mote(glow, m[2][1], m[2][2], (f + 2) % 4, 31, 30)
    draw_star_mote(glow, m[3][1], m[3][2], (f + 1) % 4, 30, 15)

    frames[f] = {
      Outline = outline:clone(),
      Shadows = shd:clone(),
      Base = base:clone(),
      Highlights = hi:clone(),
      Glow = glow,
    }
  end
  return frames
end

-- ============================================================================
-- 2. DRAGON SCALE WAR ROBE (48x48, 4 frames)
-- ============================================================================
local function build_dragon_robe()
  local w, h = 48, 48
  local base = make_img(w, h)
  local shd = make_img(w, h)
  local hi = make_img(w, h)

  -- Flared dark-emerald martial sleeves under pauldrons
  for y = 13, 27 do
    local flare = math.floor((y - 13) * 0.25)
    local lx0 = 8 - flare
    local lx1 = 15
    local rx0 = 32
    local rx1 = 39 + flare
    for x = lx0, lx1 do
      if x == lx0 then
        setpx(base, x, y, 18)
      elseif x >= lx1 - 1 then
        setpx(shd, x, y, 16)
      else
        setpx(base, x, y, bayer_pick(x, y, (x - lx0) / 8.0, 18, 17))
      end
    end
    for x = rx0, rx1 do
      if x == rx1 then
        setpx(shd, x, y, 16)
      elseif x <= rx0 + 1 then
        setpx(shd, x, y, 16)
      else
        setpx(shd, x, y, bayer_pick(x, y, (x - rx0) / 8.0, 17, 16))
      end
    end
    -- Sleeve gold cuff trim at bottom
    if y == 25 or y == 26 then
      for x = lx0, lx1 - 1 do
        setpx(y == 25 and hi or base, x, y, y == 25 and 29 or 28)
      end
      for x = rx0 + 1, rx1 do
        setpx(y == 25 and base or shd, x, y, y == 25 and 28 or 24)
      end
    end
  end

  -- Flared armored battle skirt / tassets (y = 29..42)
  for y = 29, 42 do
    local spread = math.floor((y - 29) * 0.36)
    local x0 = 13 - spread
    local x1 = 34 + spread
    for x = x0, x1 do
      local in_center_apron = (x >= 19 and x <= 28)
      local dist_center = math.abs(x - 23.5)
      if in_center_apron then
        -- Imperial emerald/indigo central banner apron with gold border
        if x == 19 or x == 28 or y == 41 then
          setpx(x == 19 and hi or base, x, y, x == 19 and 29 or 28)
        elseif y == 42 then
          setpx(shd, x, y, 24)
        elseif x == 20 or x == 27 then
          setpx(shd, x, y, 16)
        else
          setpx(base, x, y, dist_center < 2.2 and 19 or 17)
        end
        -- Gold chevron rune motif on apron
        if (y == 33 and math.abs(x - 23.5) < 2) or (y == 35 and (x == 21 or x == 26)) or (y == 37 and (x == 22 or x == 25)) or (y == 38 and (x == 23 or x == 24)) then
          setpx(hi, x, y, 29)
        end
      else
        -- Lamellar crimson + emerald side tassets
        local side_edge = (x == x0 or x == x1)
        if side_edge or y == 42 then
          setpx(shd, x, y, 24)
        elseif y == 40 or y == 41 then
          setpx(x < 24 and hi or base, x, y, x < 24 and 29 or 28)
        elseif y == 32 or y == 36 then
          -- Horizontal lamellar plate crease
          setpx(shd, x, y, 16)
          setpx(base, x, y + 1, x < 24 and 20 or 18)
        else
          local is_crimson_trim = (x == 18 or x == 29 or x == x0 + 1 or x == x1 - 1)
          if is_crimson_trim then
            setpx(x < 24 and base or shd, x, y, x < 24 and 26 or 25)
          else
            setpx(x < 24 and base or shd, x, y, x < 24 and 18 or 17)
          end
        end
      end
    end
  end

  -- Torso dragon-scale cuirass (y = 10..27)
  for y = 10, 27 do
    local half = 9
    if y < 13 then
      half = 6 + (y - 10)
    end
    for x = math.floor(24 - half), math.floor(23 + half) do
      -- Empty neck opening
      if y <= 13 and math.abs(x - 23.5) <= (3.2 - (y - 10) * 0.4) then
        setpx(shd, x, y, y == 10 and 0 or 1)
      else
        -- Base armor emerald tone
        local shade = (x < 23) and 18 or 17
        if x >= 30 then shade = 16 end
        setpx(base, x, y, shade)
        -- Staggered diamond dragon scales across chest
        if y >= 15 and y <= 25 and x >= 16 and x <= 31 then
          local row = math.floor((y - 15) / 2)
          local ox = (row % 2 == 0) and 0 or 2
          local sx = (x + ox) % 4
          local sy = (y - 15) % 2
          if sy == 0 and sx == 1 then
            setpx(hi, x, y, x < 25 and 21 or 19)
          elseif sy == 0 and sx == 2 then
            setpx(base, x, y, x < 26 and 20 or 18)
          elseif sy == 1 and (sx == 0 or sx == 3) then
            setpx(shd, x, y, 16)
          end
        end
      end
    end
  end

  -- Layered Hanfu crossed lapel collar (crimson under-layer + bright gold outer lapel)
  for i = 0, 8 do
    local y = 10 + i
    -- Left lapel sweeping down-right across chest
    local lx = 18 + math.floor(i * 0.72)
    setpx(shd, lx - 1, y, 24)
    setpx(base, lx, y, 26)
    setpx(hi, lx + 1, y, i < 5 and 31 or 29)
    setpx(base, lx + 2, y, 28)
    -- Right lapel tucking cleanly behind left lapel
    if i < 5 then
      local rx = 29 - math.floor(i * 0.75)
      setpx(shd, rx + 1, y, 24)
      setpx(base, rx, y, 25)
      setpx(hi, rx - 1, y, 29)
      setpx(base, rx - 2, y, 28)
    end
  end
  -- Clean collar neck rim back
  for x = 20, 27 do
    setpx(base, x, 9, 28)
    setpx(hi, x, 10, x < 24 and 29 or 28)
  end

  -- Sculpted golden dragon shoulder pauldrons (winged curved lames)
  local function draw_pauldron(cx, side)
    -- side = -1 (left lit), +1 (right slightly shaded)
    for dy = -4, 5 do
      for dx = -5, 5 do
        local dist = (dx / 5.2) ^ 2 + (dy / 4.4) ^ 2
        if dist <= 1.0 then
          local px = cx + dx
          local py = 14 + dy
          local is_edge = dist > 0.72
          local lame = (dy % 2 == 0)
          if side == -1 then
            if is_edge and dx < 0 then
              setpx(hi, px, py, dy < 0 and 31 or 29)
            elseif dy == -2 or dy == 1 then
              setpx(shd, px, py, 24)
            elseif lame then
              setpx(hi, px, py, dy < 1 and 29 or 28)
            else
              setpx(base, px, py, 28)
            end
          else
            if is_edge and dx > 0 then
              setpx(shd, px, py, 24)
            elseif dy == -2 or dy == 1 then
              setpx(shd, px, py, 24)
            elseif lame then
              setpx(base, px, py, dy < 0 and 29 or 28)
            else
              setpx(shd, px, py, 28)
            end
          end
        end
      end
    end
    -- Upturned dragon wing tip horn
    setpx(side == -1 and hi or base, cx + side * 5, 11, side == -1 and 31 or 29)
    setpx(side == -1 and hi or base, cx + side * 6, 10, side == -1 and 29 or 28)
    -- Jade rivet gem in center of pauldron
    setpx(hi, cx, 13, side == -1 and 22 or 20)
    setpx(shd, cx, 14, 16)
  end
  draw_pauldron(11, -1)
  draw_pauldron(36, 1)

  -- Broad imperial crimson waist sash + ornate jade/gold buckle
  for y = 26, 29 do
    for x = 13, 34 do
      if y == 26 then
        setpx(x < 24 and hi or base, x, y, x < 24 and 29 or 28)
      elseif y == 29 then
        setpx(shd, x, y, 24)
      elseif y == 27 then
        setpx(base, x, y, x < 25 and 27 or 26)
      else
        setpx(shd, x, y, x < 25 and 25 or 24)
      end
    end
  end
  -- Gold buckle housing around glowing jade dragon clasp
  fill_rect(base, 20, 25, 8, 5, 28)
  fill_rect(hi, 20, 25, 7, 1, 29)
  setpx(hi, 20, 25, 31)
  fill_rect(shd, 21, 29, 7, 1, 24)
  fill_rect(shd, 27, 26, 1, 4, 24)
  fill_rect(base, 22, 26, 4, 3, 20)
  setpx(hi, 22, 26, 23)
  setpx(hi, 23, 26, 30)
  setpx(shd, 25, 28, 16)

  -- Clear hollow interior pixels at top neck slit before outline so outline hugs cleanly
  local merged = merge_images(w, h, { shd, base, hi })
  local outline = lib.add_outline_image(merged, ref[1])

  local frames = {}
  for f = 1, 4 do
    local glow = make_img(w, h)
    -- Subtle jade scale glint sweeping diagonally + breathing buckle gem
    local sx = 17 + (f - 1) * 4
    local sy = 17 + (f - 1) * 2
    setpx(glow, sx, sy, 23)
    setpx(glow, sx + 1, sy, 21)
    setpx(glow, 22, 26, (f % 2 == 0) and 31 or 30)
    setpx(glow, 23, 27, (f == 2) and 31 or 22)
    if f == 3 then
      setpx(glow, 11, 13, 23)
    end
    frames[f] = {
      Outline = outline:clone(),
      Shadows = shd:clone(),
      Base = base:clone(),
      Highlights = hi:clone(),
      Glow = glow,
    }
  end
  return frames
end

-- ============================================================================
-- 3. YAMA SOUL JUDGE STAFF (48x48, 4 frames)
-- ============================================================================
local function build_yama_staff()
  local w, h = 48, 48
  local base = make_img(w, h)
  local shd = make_img(w, h)
  local hi = make_img(w, h)

  local inv_s2 = 0.70710678

  -- Diagonal carved obsidian-iron shaft from (8, 40) to (30, 18)
  for t = 0, 32, 0.5 do
    local cx = 8 + t * inv_s2
    local cy = 40 - t * inv_s2
    -- Width ~2.8px perpendicular
    for u = -1.2, 1.2, 0.5 do
      local px = cx + u * inv_s2
      local py = cy + u * inv_s2
      if u < -0.35 then
        setpx(hi, px, py, 6)
      elseif u < 0.45 then
        setpx(base, px, py, 3)
      else
        setpx(shd, px, py, 1)
      end
    end
  end

  -- Ornate bronze/gold collar bands along shaft
  for _, ct in ipairs({ 9.5, 19.5, 29.0 }) do
    local cx = 8 + ct * inv_s2
    local cy = 40 - ct * inv_s2
    for u = -2.2, 2.2, 0.5 do
      for dt = -0.8, 0.8, 0.5 do
        local px = cx + (dt + u) * inv_s2
        local py = cy + (-dt + u) * inv_s2
        if u < -0.5 then
          setpx(hi, px, py, dt > 0 and 31 or 29)
        elseif u > 0.8 then
          setpx(shd, px, py, 24)
        else
          setpx(base, px, py, 28)
        end
      end
    end
  end

  -- Sharp golden diamond butt-cap finial at bottom-left (6, 42)
  for dy = -3, 3 do
    for dx = -3, 3 do
      if math.abs(dx) + math.abs(dy) <= 3 then
        local px, py = 7 + dx, 41 + dy
        if dx < 0 and dy < 0 then
          setpx(hi, px, py, 31)
        elseif dx + dy <= 0 then
          setpx(hi, px, py, 29)
        elseif dx + dy >= 2 then
          setpx(shd, px, py, 24)
        else
          setpx(base, px, py, 28)
        end
      end
    end
  end

  -- Fluttering crimson underworld silk ribbons streaming from upper collar (28, 19)
  local rib1 = {
    { 26, 20, 26 }, { 25, 21, 26 }, { 24, 22, 25 }, { 24, 23, 25 },
    { 23, 24, 26 }, { 22, 25, 25 }, { 22, 26, 24 }, { 21, 27, 24 },
  }
  local rib2 = {
    { 29, 21, 25 }, { 29, 22, 25 }, { 30, 23, 24 }, { 29, 24, 25 },
    { 28, 25, 24 }, { 27, 26, 24 }, { 26, 27, 24 },
  }
  for _, r in ipairs(rib1) do
    setpx(r[3] >= 26 and base or shd, r[1], r[2], r[3])
    setpx(shd, r[1] - 1, r[2], 24)
  end
  for _, r in ipairs(rib2) do
    setpx(shd, r[1], r[2], r[3])
  end

  -- Grand arched golden Khakkhara halo ring centered at (34.5, 13.5)
  local hcx, hcy = 34.5, 13.5
  for y = 3, 24 do
    for x = 24, 45 do
      local dx = x - hcx
      local dy = y - hcy
      local r = math.sqrt(dx * dx + dy * dy)
      -- Pointed lotus flame peak at top-right corner
      local angle = math.atan(dy, dx)
      local is_ring = (r >= 6.4 and r <= 8.8)
      local is_crown_peak = (dx >= 4 and dx <= 9 and dy >= -10 and dy <= -4 and (dx - dy) >= 12.5 and (dx - dy) <= 15.5)
      if is_ring or is_crown_peak then
        local lit = (dx + dy) < 0
        local outer = r > 7.9
        if is_crown_peak then
          setpx(lit and hi or base, x, y, lit and 31 or 29)
        elseif outer and lit then
          setpx(hi, x, y, (dx < -4 and dy < -4) and 31 or 29)
        elseif outer and not lit then
          setpx(shd, x, y, 24)
        elseif r < 7.0 and not lit then
          setpx(shd, x, y, 24)
        else
          setpx(base, x, y, lit and 29 or 28)
        end
      end
    end
  end

  -- Small golden arch cradle arms linking shaft tip (29, 19) to halo base
  draw_line(base, 29, 19, 31, 17, 28)
  draw_line(hi, 28, 18, 30, 16, 29)
  draw_line(shd, 30, 20, 32, 18, 24)

  -- 6 tiny dangling jingling golden rings on left & bottom-right of halo
  local rings = {
    { 26, 12 }, { 25, 16 }, { 27, 20 },
    { 36, 23 }, { 40, 21 }, { 43, 17 },
  }
  for _, rc in ipairs(rings) do
    local rx, ry = rc[1], rc[2]
    setpx(hi, rx - 1, ry - 1, 29)
    setpx(hi, rx, ry - 1, 31)
    setpx(base, rx + 1, ry, 28)
    setpx(base, rx - 1, ry, 28)
    setpx(shd, rx, ry + 1, 24)
    setpx(shd, rx + 1, ry + 1, 24)
    -- Open dark ring center
    erasepx(base, rx, ry)
    erasepx(shd, rx, ry)
    erasepx(hi, rx, ry)
  end

  -- Central floating Karma Lantern / Soul Eye inside the golden halo
  for dy = -4, 4 do
    for dx = -4, 4 do
      local m = math.abs(dx) + math.abs(dy)
      if m <= 3 then
        local px, py = 35 + dx, 13 + dy
        if m == 3 then
          setpx((dx + dy < 0) and base or shd, px, py, (dx + dy < 0) and 26 or 24)
        elseif m == 2 then
          setpx(base, px, py, 27)
        else
          setpx(hi, px, py, 30)
        end
      end
    end
  end
  setpx(hi, 34, 12, 31)
  setpx(hi, 35, 13, 31)
  -- Vertical soul eye slit + top/bottom lantern caps
  setpx(base, 35, 10, 28)
  setpx(shd, 35, 16, 24)

  local merged = merge_images(w, h, { shd, base, hi })
  local outline = lib.add_outline_image(merged, ref[1])

  local frames = {}
  for f = 1, 4 do
    local glow = make_img(w, h)
    -- Pulsing Karma Eye radiance + golden peak sparkle
    if f == 2 or f == 3 then
      setpx(glow, 35, 13, 31)
      setpx(glow, 34, 13, 30)
      setpx(glow, 36, 13, 30)
      setpx(glow, 35, 12, 30)
      setpx(glow, 35, 14, 30)
    end
    if f == 3 then
      setpx(glow, 33, 11, 27)
      setpx(glow, 37, 15, 27)
      setpx(glow, 37, 11, 27)
      setpx(glow, 33, 15, 27)
    end
    draw_star_mote(glow, 42, 6, f % 4, 31, 29)
    draw_star_mote(glow, 30, 7, (f + 2) % 4, 30, 27)
    frames[f] = {
      Outline = outline:clone(),
      Shadows = shd:clone(),
      Base = base:clone(),
      Highlights = hi:clone(),
      Glow = glow,
    }
  end
  return frames
end

-- ============================================================================
-- 4. BRONZE AUTOMATON PUPPET (48x48, 4 frames)
-- ============================================================================
local function build_bronze_puppet()
  local w, h = 48, 48
  local base = make_img(w, h)
  local shd = make_img(w, h)
  local hi = make_img(w, h)

  -- Grounded floor contact shadow ellipse (no harsh outline on shadow!)
  fill_ellipse(shd, 22, 42, 11, 2.5, 1)
  fill_ellipse(shd, 22, 42, 7, 1.5, 0)

  -- Sweeping curved crimson horsehair plume behind helmet
  local plume_pts = {
    { 20, 4, 26 }, { 21, 4, 27 }, { 22, 4, 26 }, { 23, 4, 25 }, { 24, 5, 25 },
    { 22, 5, 27 }, { 23, 5, 26 }, { 24, 6, 25 }, { 25, 6, 25 }, { 26, 7, 24 },
    { 25, 7, 26 }, { 26, 8, 25 }, { 27, 8, 24 }, { 27, 9, 25 }, { 28, 9, 24 },
    { 28, 10, 25 }, { 29, 10, 24 }, { 29, 11, 24 }, { 30, 12, 24 }, { 28, 11, 25 },
    { 27, 10, 25 }, { 26, 9, 26 }, { 25, 8, 25 },
  }
  for _, p in ipairs(plume_pts) do
    setpx(p[3] >= 26 and base or shd, p[1], p[2], p[3])
  end
  setpx(hi, 21, 4, 27)
  setpx(hi, 22, 5, 27)

  -- Articulated legs & heavy bronze greaves (planted stance)
  local function draw_leg(x0, side)
    -- Dark iron knee joint
    fill_rect(shd, x0 + 1, 34, 4, 2, 8)
    -- Bronze shin greave
    for y = 36, 40 do
      for x = x0, x0 + 5 do
        if x == x0 and side == -1 then
          setpx(hi, x, y, 29)
        elseif x == x0 + 5 then
          setpx(shd, x, y, 24)
        elseif y == 36 then
          setpx(hi, x, y, 29)
        else
          setpx(base, x, y, x < x0 + 3 and 28 or 28)
        end
      end
    end
    -- Verdigris band on greave
    draw_line(base, x0 + 1, 38, x0 + 4, 38, 18)
    -- Sabaton foot
    fill_rect(shd, x0 - (side == -1 and 1 or 0), 41, 7, 2, 9)
    draw_line(base, x0, 41, x0 + 4, 41, 28)
  end
  draw_leg(15, -1)
  draw_leg(23, 1)

  -- Crimson waist battle tassets & hanging front loin banner
  for y = 29, 36 do
    for x = 13, 30 do
      local is_center = (x >= 20 and x <= 23)
      if is_center then
        if y == 36 then
          setpx(shd, x, y, 24)
        elseif y == 35 then
          setpx(hi, x, y, 29)
        elseif x == 20 then
          setpx(hi, x, y, 29)
        elseif x == 23 then
          setpx(shd, x, y, 24)
        else
          setpx(base, x, y, 28)
        end
      else
        if x == 13 or x == 30 or y == 36 then
          setpx(shd, x, y, 24)
        elseif y == 35 then
          setpx(base, x, y, 28)
        elseif x == 19 or x == 24 then
          setpx(shd, x, y, 24)
        else
          setpx(x < 22 and base or shd, x, y, x < 22 and 26 or 25)
        end
      end
    end
  end
  -- Waist bronze belt with verdigris clasp
  fill_rect(base, 14, 28, 16, 2, 28)
  fill_rect(hi, 14, 28, 10, 1, 29)
  setpx(shd, 29, 28, 24)
  setpx(shd, 29, 29, 24)
  fill_rect(base, 20, 28, 4, 3, 29)
  setpx(hi, 21, 29, 20)
  setpx(shd, 22, 29, 17)

  -- Ribbed bronze torso cuirass (tapering toward waist)
  for y = 18, 27 do
    local half = (y < 23) and 8 or (y < 26 and 7 or 6)
    for x = 22 - half, 21 + half do
      local is_edge_l = (x == 22 - half)
      local is_edge_r = (x == 21 + half)
      if is_edge_l then
        setpx(hi, x, y, 29)
      elseif is_edge_r then
        setpx(shd, x, y, 24)
      elseif y == 21 or y == 25 then
        setpx(shd, x, y, 8)
      elseif x < 22 then
        setpx(base, x, y, bayer_pick(x, y, 0.35, 28, 29))
      else
        setpx(base, x, y, bayer_pick(x, y, 0.25, 28, 10))
      end
    end
  end
  -- Verdigris chest collar inlays
  draw_line(base, 16, 19, 19, 19, 19)
  draw_line(base, 24, 19, 27, 19, 18)

  -- Octagonal glowing cyan Spirit-Core furnace in chest
  fill_ellipse(shd, 21.5, 22.5, 3.6, 3.6, 0)
  fill_ellipse(base, 21.5, 22.5, 2.8, 2.8, 17)
  fill_ellipse(base, 21.5, 22.5, 2.0, 2.0, 30)
  setpx(hi, 21, 21, 31)
  setpx(hi, 20, 22, 31)
  -- Gold furnace bezel corners
  setpx(hi, 19, 20, 29)
  setpx(hi, 24, 20, 29)
  setpx(shd, 19, 25, 24)
  setpx(shd, 24, 25, 24)

  -- Sculpted lamellar bronze shoulder pauldrons with jade verdigris trim
  local function draw_pauldron(cx, side)
    for dy = -3, 4 do
      for dx = -4, 4 do
        local d = (dx / 4.3) ^ 2 + (dy / 3.5) ^ 2
        if d <= 1.0 then
          local px, py = cx + dx, 19 + dy
          if dy == 3 then
            setpx(base, px, py, 18)
          elseif dy == 0 then
            setpx(shd, px, py, 24)
          elseif side == -1 and dy < 0 then
            setpx(hi, px, py, dx < 0 and 31 or 29)
          elseif side == 1 and dx > 1 then
            setpx(shd, px, py, 24)
          else
            setpx(base, px, py, 28)
          end
        end
      end
    end
  end
  draw_pauldron(11, -1)
  draw_pauldron(32, 1)

  -- Articulated armored arms & gauntlets
  -- Left arm (viewer's left) resting ready
  fill_rect(shd, 9, 23, 4, 4, 8)
  fill_rect(base, 8, 27, 5, 5, 28)
  draw_line(hi, 8, 27, 8, 31, 29)
  draw_line(base, 9, 28, 12, 28, 18)
  -- Right arm (viewer's right) gripping halberd shaft at x=37
  fill_rect(shd, 31, 23, 4, 3, 8)
  fill_rect(base, 32, 25, 6, 4, 28)
  draw_line(hi, 32, 25, 36, 25, 29)
  draw_line(shd, 33, 28, 37, 28, 24)
  -- Gauntlet knuckles gripping shaft
  setpx(hi, 36, 26, 29)
  setpx(hi, 37, 26, 29)

  -- Qin/Shang crested bronze war helm & automaton face
  -- Cheek & brow dome (y = 8..17, x = 16..27)
  for y = 8, 17 do
    for x = 16, 27 do
      if (y == 8 and (x < 18 or x > 25)) or (y == 9 and (x == 16 or x == 27)) then
        -- rounded dome top
      else
        if x == 16 then
          setpx(hi, x, y, 29)
        elseif x == 27 then
          setpx(shd, x, y, 24)
        elseif y == 8 or y == 9 then
          setpx(hi, x, y, x < 23 and 31 or 29)
        else
          setpx(base, x, y, x < 22 and 29 or 28)
        end
      end
    end
  end
  -- Top vertical crest ridge
  fill_rect(base, 20, 5, 4, 4, 28)
  fill_rect(hi, 20, 5, 2, 3, 29)
  setpx(hi, 20, 5, 31)
  setpx(shd, 23, 6, 24)
  setpx(shd, 23, 7, 24)
  -- Taotie brow bar + verdigris forehead seal
  draw_line(hi, 16, 11, 27, 11, 29)
  setpx(hi, 21, 9, 30)
  setpx(hi, 22, 9, 30)
  setpx(base, 20, 10, 18)
  setpx(base, 23, 10, 18)
  -- Recessed dark visor slit + fierce cyan automaton eyes
  fill_rect(shd, 17, 12, 10, 3, 0)
  fill_rect(base, 18, 13, 2, 1, 30)
  fill_rect(base, 24, 13, 2, 1, 30)
  setpx(hi, 18, 13, 31)
  setpx(hi, 24, 13, 31)
  -- Bronze chin guard & jaw vents
  draw_line(shd, 19, 16, 24, 16, 8)
  setpx(shd, 20, 15, 24)
  setpx(shd, 23, 15, 24)

  -- Upright ornate bronze halberd (Ji) at x=37..38
  for y = 10, 41 do
    setpx(shd, 38, y, 8)
    setpx(base, 37, y, 9)
  end
  -- Re-draw right gauntlet fingers wrapping in front of shaft
  fill_rect(base, 36, 26, 3, 3, 28)
  draw_line(hi, 36, 26, 38, 26, 29)
  -- Gold halberd collar
  fill_rect(base, 36, 12, 4, 2, 28)
  setpx(hi, 36, 12, 31)
  -- Keen vertical spear tip (y = 3..11)
  for y = 3, 11 do
    local hw = (y < 6) and 0 or ((y < 9) and 1 or 1)
    if y == 3 then
      setpx(hi, 37, y, 31)
    else
      for x = 37 - hw, 38 + (y >= 9 and 0 or 0) do
        setpx(x < 38 and hi or base, x, y, x < 38 and 30 or 14)
      end
      setpx(hi, 37, y, y < 7 and 31 or 29)
    end
  end
  -- Crescent bronze side blade (Ji wing)
  draw_line(base, 39, 12, 42, 10, 28)
  draw_line(hi, 39, 11, 43, 9, 29)
  draw_line(base, 39, 13, 42, 15, 28)
  draw_line(hi, 42, 11, 43, 13, 30)
  draw_line(shd, 40, 14, 42, 16, 24)
  -- Fluttering cyan Daoist talisman pennant hanging from collar
  for y = 14, 22 do
    local wave = (y >= 17 and y <= 20) and 1 or 0
    for x = 39, 41 + wave do
      if x == 39 then
        setpx(base, x, y, 18)
      elseif y == 22 and x > 40 then
        -- notched swallow-tail
      else
        setpx(base, x, y, 30)
      end
    end
  end
  setpx(hi, 40, 15, 31)
  setpx(shd, 41, 17, 17)
  setpx(shd, 41, 19, 17)

  -- Build crisp Slot-0 outer outline while keeping soft contact shadow un-outlined!
  local body_without_floor_shadow = make_img(w, h)
  for y = 0, 40 do
    for x = 0, w - 1 do
      local p = shd:getPixel(x, y)
      if pc.rgbaA(p) >= 128 then
        body_without_floor_shadow:drawPixel(x, y, p)
      end
    end
  end
  body_without_floor_shadow:drawImage(base, Point(0, 0))
  body_without_floor_shadow:drawImage(hi, Point(0, 0))
  local outline = lib.add_outline_image(body_without_floor_shadow, ref[1])
  -- Cleanly remove outline pixels that sit underneath the bottom of feet inside shadow only? Keep feet grounded!

  local frames = {}
  for f = 1, 4 do
    local glow = make_img(w, h)
    -- Pulsing spirit-core & automaton eyes
    if f == 2 or f == 3 then
      setpx(glow, 21, 22, 31)
      setpx(glow, 22, 22, 31)
      setpx(glow, 21, 23, 30)
      setpx(glow, 22, 23, 30)
      setpx(glow, 18, 13, 31)
      setpx(glow, 19, 13, 30)
      setpx(glow, 24, 13, 31)
      setpx(glow, 25, 13, 30)
    end
    -- Halberd cyan spark shimmer
    if f == 1 then
      setpx(glow, 37, 3, 31)
    elseif f == 2 then
      draw_star_mote(glow, 37, 3, 1, 31, 30)
    elseif f == 4 then
      setpx(glow, 43, 12, 30)
    end
    -- Subtle pennant tail flicker
    if f == 2 or f == 3 then
      setpx(glow, 42, 19, 30)
      setpx(glow, 42, 20, 31)
    end
    frames[f] = {
      Outline = outline:clone(),
      Shadows = shd:clone(),
      Base = base:clone(),
      Highlights = hi:clone(),
      Glow = glow,
    }
  end
  return frames
end

local out_dir = lib.join_path(palettes.repo_root, "art/aseprite/_prototypes")
lib.ensure_dir(out_dir)

save_animated_prototype(lib.join_path(out_dir, "starfall_heaven_jian_v2.aseprite"), build_starfall_jian(), 0.20)
save_animated_prototype(lib.join_path(out_dir, "dragon_scale_war_robe_v2.aseprite"), build_dragon_robe(), 0.22)
save_animated_prototype(lib.join_path(out_dir, "yama_soul_judge_staff_v2.aseprite"), build_yama_staff(), 0.20)
save_animated_prototype(lib.join_path(out_dir, "bronze_puppet_v2.aseprite"), build_bronze_puppet(), 0.22)
