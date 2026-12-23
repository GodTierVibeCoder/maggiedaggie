-- Shared 100% Handcrafted Pixel-Art Drawing Kit for Xianlu (ZERO AI image generation).
-- Uses strict painter's order (single Base canvas + separate Glow canvas + crisp 1px Slot-0 Outline)
-- so eyes, bangs, mouths, collars, and talismans are never overwritten by earlier highlights.

local function this_dir()
  local info = debug.getinfo(2, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local lib = dofile(this_dir() .. "/../xianlu_lib.lua")
local palettes = lib.load_palettes(this_dir())
local ref = palettes.reference
local pc = app.pixelColor

local K = {
  lib = lib,
  palettes = palettes,
  ref = ref,
  pc = pc,
}

local BAYER2 = {
  { 0, 2 },
  { 3, 1 },
}

function K.C(slot)
  return lib.slot_rgba(ref, slot)
end

function K.new(w, h)
  local img = Image(w, h, ColorMode.RGB)
  local glow = Image(w, h, ColorMode.RGB)
  img:clear(pc.rgba(0, 0, 0, 0))
  glow:clear(pc.rgba(0, 0, 0, 0))
  return { w = w, h = h, img = img, glow = glow }
end

function K.px(ctx, x, y, slot, to_glow)
  if slot == nil then return end
  local ix = math.floor(x + 0.5)
  local iy = math.floor(y + 0.5)
  if ix >= 0 and iy >= 0 and ix < ctx.w and iy < ctx.h then
    local target = to_glow and ctx.glow or ctx.img
    target:drawPixel(ix, iy, K.C(slot))
  end
end

function K.erase(ctx, x, y, from_glow)
  local ix = math.floor(x + 0.5)
  local iy = math.floor(y + 0.5)
  if ix >= 0 and iy >= 0 and ix < ctx.w and iy < ctx.h then
    local target = from_glow and ctx.glow or ctx.img
    target:drawPixel(ix, iy, pc.rgba(0, 0, 0, 0))
  end
end

function K.bayer2(x, y, frac, lo, hi)
  local ix = math.floor(x) % 2
  local iy = math.floor(y) % 2
  local th = (BAYER2[iy + 1][ix + 1] + 0.5) / 4.0
  return (frac > th) and hi or lo
end

function K.rect(ctx, x0, y0, w, h, slot, to_glow)
  for y = y0, y0 + h - 1 do
    for x = x0, x0 + w - 1 do
      K.px(ctx, x, y, slot, to_glow)
    end
  end
end

function K.ellipse(ctx, cx, cy, rx, ry, slot, to_glow)
  for y = math.floor(cy - ry), math.ceil(cy + ry) do
    for x = math.floor(cx - rx), math.ceil(cx + rx) do
      local nx = (x - cx) / math.max(rx, 0.01)
      local ny = (y - cy) / math.max(ry, 0.01)
      if nx * nx + ny * ny <= 1.0 then
        K.px(ctx, x, y, slot, to_glow)
      end
    end
  end
end

function K.shaded_ellipse(ctx, cx, cy, rx, ry, c_hi, c_mid, c_shd)
  for y = math.floor(cy - ry), math.ceil(cy + ry) do
    for x = math.floor(cx - rx), math.ceil(cx + rx) do
      local nx = (x - cx) / math.max(rx, 0.01)
      local ny = (y - cy) / math.max(ry, 0.01)
      local d = nx * nx + ny * ny
      if d <= 1.0 then
        local light = nx * 0.65 + ny * 0.75
        local c = (light < -0.22) and c_hi or ((light > 0.35 or d > 0.85) and c_shd or c_mid)
        K.px(ctx, x, y, c)
      end
    end
  end
end

function K.line(ctx, x0, y0, x1, y1, slot, to_glow)
  local ix0, iy0 = math.floor(x0 + 0.5), math.floor(y0 + 0.5)
  local ix1, iy1 = math.floor(x1 + 0.5), math.floor(y1 + 0.5)
  local dx, dy = math.abs(ix1 - ix0), -math.abs(iy1 - iy0)
  local sx = ix0 < ix1 and 1 or -1
  local sy = iy0 < iy1 and 1 or -1
  local err = dx + dy
  while true do
    K.px(ctx, ix0, iy0, slot, to_glow)
    if ix0 == ix1 and iy0 == iy1 then break end
    local e2 = 2 * err
    if e2 >= dy then err = err + dy; ix0 = ix0 + sx end
    if e2 <= dx then err = err + dx; iy0 = iy0 + sy end
  end
end

function K.thick_line(ctx, x0, y0, x1, y1, r, slot, to_glow)
  local dx, dy = x1 - x0, y1 - y0
  local steps = math.max(1, math.ceil(math.max(math.abs(dx), math.abs(dy)) * 1.5))
  for i = 0, steps do
    local t = i / steps
    K.ellipse(ctx, x0 + dx * t, y0 + dy * t, r, r, slot, to_glow)
  end
end

function K.fill_poly(ctx, pts, slot, to_glow)
  local min_y, max_y = math.huge, -math.huge
  for _, p in ipairs(pts) do
    if p[2] < min_y then min_y = p[2] end
    if p[2] > max_y then max_y = p[2] end
  end
  min_y = math.max(0, math.floor(min_y))
  max_y = math.min(ctx.h - 1, math.ceil(max_y))
  local n = #pts
  for y = min_y, max_y do
    local sy = y + 0.5
    local xs = {}
    for i = 1, n do
      local a = pts[i]
      local b = pts[(i % n) + 1]
      if (a[2] <= sy and b[2] > sy) or (b[2] <= sy and a[2] > sy) then
        local t = (sy - a[2]) / (b[2] - a[2])
        table.insert(xs, a[1] + t * (b[1] - a[1]))
      end
    end
    table.sort(xs)
    for i = 1, #xs - 1, 2 do
      local x0 = math.max(0, math.floor(xs[i] + 0.5))
      local x1 = math.min(ctx.w - 1, math.floor(xs[i + 1] + 0.5))
      for x = x0, x1 do
        K.px(ctx, x, y, slot, to_glow)
      end
    end
  end
end

-- Tapered quadratic Bezier ribbon with top-left directional bevel shading.
function K.bezier_ribbon(ctx, p0, p1, p2, w0, w1, c_hi, c_mid, c_shd, steps)
  local n = steps or 48
  -- Pass 1: shaded body
  for i = 0, n do
    local t = i / n
    local mt = 1 - t
    local x = mt * mt * p0[1] + 2 * mt * t * p1[1] + t * t * p2[1]
    local y = mt * mt * p0[2] + 2 * mt * t * p1[2] + t * t * p2[2]
    local r = w0 + (w1 - w0) * t
    if c_shd then K.ellipse(ctx, x + 0.6, y + 0.7, r, r, c_shd) end
  end
  -- Pass 2: midtone body
  for i = 0, n do
    local t = i / n
    local mt = 1 - t
    local x = mt * mt * p0[1] + 2 * mt * t * p1[1] + t * t * p2[1]
    local y = mt * mt * p0[2] + 2 * mt * t * p1[2] + t * t * p2[2]
    local r = math.max(0.5, (w0 + (w1 - w0) * t) * 0.85)
    if c_mid then K.ellipse(ctx, x, y, r, r, c_mid) end
  end
  -- Pass 3: crisp top-left highlight ridge
  if c_hi then
    for i = 0, n do
      local t = i / n
      local mt = 1 - t
      local x = mt * mt * p0[1] + 2 * mt * t * p1[1] + t * t * p2[1]
      local y = mt * mt * p0[2] + 2 * mt * t * p1[2] + t * t * p2[2]
      local r = math.max(0.4, (w0 + (w1 - w0) * t) * 0.42)
      K.ellipse(ctx, x - r * 0.45, y - r * 0.55, r * 0.7, r * 0.7, c_hi)
    end
  end
end

function K.star_mote(ctx, cx, cy, big, c_core, c_arm)
  K.px(ctx, cx, cy, c_core or 31, true)
  K.px(ctx, cx - 1, cy, c_arm or 30, true)
  K.px(ctx, cx + 1, cy, c_arm or 30, true)
  K.px(ctx, cx, cy - 1, c_arm or 30, true)
  K.px(ctx, cx, cy + 1, c_arm or 30, true)
  if big then
    K.px(ctx, cx - 2, cy, c_arm or 30, true)
    K.px(ctx, cx + 2, cy, c_arm or 30, true)
    K.px(ctx, cx, cy - 2, c_arm or 30, true)
    K.px(ctx, cx, cy + 2, c_arm or 30, true)
  end
end

function K.wisp(ctx, cx, cy, c_core, c_outer)
  K.ellipse(ctx, cx, cy, 2.0, 2.4, c_outer or 30, true)
  K.px(ctx, cx, cy - 1, c_core or 31, true)
  K.px(ctx, cx, cy - 3, c_outer or 30, true)
end

-- Deterministic stripe-free hash for crisp organic seamless textures (no AI/RNG).
function K.hash2(x, y, seed)
  local ix = math.floor(x) & 0xffffffff
  local iy = math.floor(y) & 0xffffffff
  local s = math.floor(seed or 0) & 0xffffffff
  local h = (ix * 0x27d4eb2d) ~ (iy * 0x165667b1) ~ (s * 0x9e3779b1)
  h = ((h ~ (h >> 15)) * 0x2c1b3c6d) & 0xffffffff
  h = ((h ~ (h >> 12)) * 0x297a2d39) & 0xffffffff
  h = (h ~ (h >> 15)) & 0xffffffff
  return (h % 10007) / 10007.0
end

-- Directional ellipse with selective 2x2 Bayer dithering between shading bands.
function K.dither_ellipse(ctx, cx, cy, rx, ry, c_hi, c_mid, c_shd, to_glow)
  for y = math.floor(cy - ry), math.ceil(cy + ry) do
    for x = math.floor(cx - rx), math.ceil(cx + rx) do
      local nx = (x - cx) / math.max(rx, 0.01)
      local ny = (y - cy) / math.max(ry, 0.01)
      local d = nx * nx + ny * ny
      if d <= 1.0 then
        local light = nx * 0.62 + ny * 0.72 + d * 0.18
        local c = c_mid
        if light < -0.28 then
          c = c_hi
        elseif light < -0.02 then
          local frac = (-light - 0.02) / 0.26
          c = K.bayer2(x, y, frac, c_mid, c_hi)
        elseif light > 0.56 or d > 0.88 then
          c = c_shd
        elseif light > 0.28 then
          local frac = (light - 0.28) / 0.28
          c = K.bayer2(x, y, frac, c_mid, c_shd)
        end
        K.px(ctx, x, y, c, to_glow)
      end
    end
  end
end

-- Overlapping scalloped dragon/qilin/armor scale motif.
function K.scale_arc(ctx, cx, cy, r, c_hi, c_mid, c_shd)
  local ir = math.max(1, math.floor(r + 0.5))
  for dy = -ir, ir do
    for dx = -ir, ir do
      local dist = math.sqrt(dx * dx + dy * dy)
      if dist <= ir + 0.2 then
        if dy >= 0 and dist >= ir - 1.05 then
          K.px(ctx, cx + dx, cy + dy, c_shd)
        elseif dy < 0 and dx < 0 and dist >= ir - 1.1 then
          K.px(ctx, cx + dx, cy + dy, c_hi)
        else
          K.px(ctx, cx + dx, cy + dy, c_mid)
        end
      end
    end
  end
end

-- Beveled 3D rectangular block (top-left lit, bottom-right shaded).
function K.rect_bevel(ctx, x0, y0, w, h, c_hi, c_mid, c_shd, to_glow)
  if w <= 0 or h <= 0 then return end
  K.rect(ctx, x0, y0, w, h, c_mid, to_glow)
  if c_hi then
    K.line(ctx, x0, y0, x0 + w - 1, y0, c_hi, to_glow)
    K.line(ctx, x0, y0, x0, y0 + h - 1, c_hi, to_glow)
  end
  if c_shd then
    K.line(ctx, x0, y0 + h - 1, x0 + w - 1, y0 + h - 1, c_shd, to_glow)
    K.line(ctx, x0 + w - 1, y0, x0 + w - 1, y0 + h - 1, c_shd, to_glow)
  end
end

-- Riveted metallic armor/chest plate with optional rim trim and corner studs.
function K.rivet_plate(ctx, x0, y0, w, h, c_hi, c_mid, c_shd, c_rim)
  K.rect_bevel(ctx, x0, y0, w, h, c_hi, c_mid, c_shd)
  if c_rim then
    K.line(ctx, x0 + 1, y0 + 1, x0 + w - 2, y0 + 1, c_rim)
    K.line(ctx, x0 + 1, y0 + h - 2, x0 + w - 2, y0 + h - 2, c_rim)
  end
  if w >= 6 and h >= 5 then
    local rv = c_rim or c_hi
    K.px(ctx, x0 + 1, y0 + 1, rv)
    K.px(ctx, x0 + w - 2, y0 + 1, rv)
    K.px(ctx, x0 + 1, y0 + h - 2, rv)
    K.px(ctx, x0 + w - 2, y0 + h - 2, rv)
  end
end

-- Sculpted curved flame tongue with bright inner core.
function K.flame_tuft(ctx, cx, cy, w, h, c_outer, c_mid, c_core, to_glow)
  local hw = w * 0.5
  K.fill_poly(ctx, {
    { cx - hw, cy + h * 0.2 },
    { cx - hw * 0.75, cy - h * 0.35 },
    { cx - hw * 0.1, cy - h * 0.95 },
    { cx + hw * 0.55, cy - h * 0.3 },
    { cx + hw, cy + h * 0.25 },
    { cx, cy + h * 0.5 },
  }, c_outer, to_glow)
  if c_mid then
    K.fill_poly(ctx, {
      { cx - hw * 0.55, cy + h * 0.15 },
      { cx - hw * 0.2, cy - h * 0.62 },
      { cx + hw * 0.45, cy - h * 0.1 },
      { cx, cy + h * 0.36 },
    }, c_mid, to_glow)
  end
  if c_core then
    K.ellipse(ctx, cx - hw * 0.05, cy + h * 0.05, math.max(0.8, hw * 0.3), math.max(0.9, h * 0.24), c_core, to_glow)
  end
end

-- Robust save wrapper to survive transient Windows Defender/indexer locks.
local function save_with_retry(fn, label)
  local last_err = nil
  for attempt = 1, 3 do
    local ok, err = pcall(fn)
    if ok then
      return true
    end
    last_err = err
    local t0 = os.clock()
    while os.clock() - t0 < (0.06 * attempt) do end
  end
  error("Failed to save " .. label .. " after 3 attempts: " .. tostring(last_err))
end

-- Build crisp 1px outer Slot-0 outline, save layered .aseprite, and optionally export snapped PNG.
function K.save(ctx, out_path, opts)
  local o = opts or {}
  local outline = Image(ctx.w, ctx.h, ColorMode.RGB)
  outline:clear(pc.rgba(0, 0, 0, 0))
  if not o.no_outline then
    local merged = Image(ctx.w, ctx.h, ColorMode.RGB)
    merged:clear(pc.rgba(0, 0, 0, 0))
    merged:drawImage(ctx.img, Point(0, 0))
    if o.outline_glow ~= false then
      merged:drawImage(ctx.glow, Point(0, 0))
    end
    outline = lib.add_outline_image(merged, ref[1])
  end

  local grid = (ctx.w <= 16) and 8 or 16
  local spr, layers = lib.new_layered_sprite(ctx.w, ctx.h, ref, grid)
  spr:newCel(layers["Outline"], 1, outline, Point(0, 0))
  spr:newCel(layers["Base"], 1, ctx.img, Point(0, 0))
  spr:newCel(layers["Glow"], 1, ctx.glow, Point(0, 0))
  lib.ensure_dir(lib.dirname(out_path))
  save_with_retry(function() spr:saveAs(out_path) end, out_path)
  spr:close()

  local should_export_png = (o.export_png ~= false) and (app.params and app.params.skip_png ~= "1" or not app.params)
  if should_export_png then
    local stem = lib.stem(out_path)
    local png_path = o.png_path or lib.join_path(palettes.repo_root, "mods/core/sprites/" .. stem .. ".png")
    lib.ensure_dir(lib.dirname(png_path))
    local flat = Image(ctx.w, ctx.h, ColorMode.RGB)
    flat:clear(pc.rgba(0, 0, 0, 0))
    if not o.no_outline then
      flat:drawImage(outline, Point(0, 0))
    end
    flat:drawImage(ctx.img, Point(0, 0))
    flat:drawImage(ctx.glow, Point(0, 0))
    if o.snap ~= false then
      lib.snap_image(flat, ref, 128)
    end
    save_with_retry(function() flat:saveAs(png_path) end, png_path)
  end

  print("HANDCRAFTED: " .. lib.normalize_path(out_path) .. string.format(" (%dx%d)", ctx.w, ctx.h))
end

function K.save_sprite(ctx, name, opts)
  local out_path = lib.join_path(palettes.repo_root, "art/aseprite/" .. name .. ".aseprite")
  K.save(ctx, out_path, opts)
end

-- ============================================================================
-- MODULAR 48x48 CURVED CHIBI-RPG HUMANOID BUILDER
-- Strict painter's order:
--   1. back_prop -> 2. boots -> 3. robe -> 4. sleeves -> 5. torso -> 6. head
--   -> 7. face (eyes/brows/mouth/beard/mask) -> 8. hair_hat -> 9. front_prop
-- ============================================================================
function K.draw_humanoid(spec)
  local ctx = K.new(48, 48)
  local robe = spec.robe or { 14, 13, 12 }       -- { hi, mid, shd }
  local sleeve = spec.sleeve or robe
  local skin = spec.skin or { 29, 28 }           -- { hi, mid }
  local hair = spec.hair or { 4, 2, 1 }          -- { hi, mid, shd }
  local trim = spec.trim or { 29, 28 }           -- { hi, mid }
  local sash = spec.sash or { 26, 25, 24 }       -- { hi, mid, shd }
  local boot = spec.boot or { 4, 2, 1 }
  local eye_col = spec.eye_col or 1
  local eye_glow = spec.eye_glow
  local y_off = spec.float and -2 or 0

  -- 1. BACK PROPS
  local bp = spec.back_prop or "none"
  if bp == "back_jian" then
    K.line(ctx, 12, 13 + y_off, 17, 20 + y_off, 24)
    K.line(ctx, 13, 13 + y_off, 18, 20 + y_off, 25)
    K.ellipse(ctx, 12, 12 + y_off, 1.4, 1.4, 28); K.px(ctx, 11, 11 + y_off, 29)
    K.line(ctx, 14, 20 + y_off, 18, 17 + y_off, 28); K.px(ctx, 15, 19 + y_off, 29)
    K.line(ctx, 30, 31 + y_off, 35, 38 + y_off, 2)
    K.line(ctx, 31, 31 + y_off, 36, 38 + y_off, 4)
    K.px(ctx, 35, 38 + y_off, 28); K.px(ctx, 36, 38 + y_off, 29)
  elseif bp == "herb_basket" then
    K.rect(ctx, 29, 17, 10, 13, 10)
    for y = 19, 28, 3 do K.line(ctx, 30, y, 38, y, 8) end
    for x = 31, 37, 3 do K.line(ctx, x, 18, x, 29, 9) end
    K.line(ctx, 29, 17, 38, 17, 28)
    K.ellipse(ctx, 32, 15, 3.2, 2.2, 18); K.px(ctx, 31, 14, 20); K.px(ctx, 32, 14, 21)
    K.ellipse(ctx, 36, 16, 2.4, 2.0, 19); K.px(ctx, 36, 15, 22)
    K.ellipse(ctx, 34, 13, 2.5, 1.5, 26); K.px(ctx, 33, 12, 27); K.line(ctx, 34, 14, 34, 16, 25)
  elseif bp == "halo_gold" then
    for a = 0, 359, 6 do
      local rad = math.rad(a)
      local hx = 23.5 + math.cos(rad) * 10.5
      local hy = 13.5 + y_off + math.sin(rad) * 10.5
      local c = (hy < 12 + y_off) and 29 or 28
      K.px(ctx, hx, hy, c)
      K.px(ctx, hx + math.cos(rad) * 0.8, hy + math.sin(rad) * 0.8, 28)
    end
  elseif bp == "floating_swords" then
    for _, sx in ipairs({ 9, 38 }) do
      K.line(ctx, sx, 11 + y_off, sx, 29 + y_off, 14)
      K.line(ctx, sx - 1, 13 + y_off, sx - 1, 27 + y_off, 30, true)
      K.px(ctx, sx, 10 + y_off, 31, true)
      K.line(ctx, sx - 2, 29 + y_off, sx + 2, 29 + y_off, 28)
      K.line(ctx, sx, 30 + y_off, sx, 33 + y_off, 25)
    end
  elseif bp == "fox_tail" then
    K.bezier_ribbon(ctx, { 29, 32 }, { 40, 29 }, { 37, 17 }, 3.4, 2.0, 29, 28, 24, 32)
    K.ellipse(ctx, 37, 17, 2.4, 2.2, 31)
    K.px(ctx, 36, 16, 29)
  elseif bp == "cape_crimson" or bp == "cape_dark" or bp == "cape_emerald" then
    local cc = (bp == "cape_crimson") and { 26, 25, 24 } or ((bp == "cape_emerald") and { 19, 17, 16 } or { 4, 2, 1 })
    K.fill_poly(ctx, { { 14, 20 }, { 33, 20 }, { 39, 39 }, { 31, 41 }, { 16, 41 }, { 8, 39 } }, cc[2])
    K.fill_poly(ctx, { { 14, 20 }, { 19, 20 }, { 14, 40 }, { 8, 39 } }, cc[1])
    K.fill_poly(ctx, { { 29, 20 }, { 33, 20 }, { 39, 39 }, { 33, 40 } }, cc[3])
  elseif bp == "pack_caravan" then
    K.rect(ctx, 29, 18, 10, 14, 10)
    K.line(ctx, 29, 18, 38, 18, 28); K.line(ctx, 29, 23, 38, 23, 28)
    K.ellipse(ctx, 34, 16, 4.0, 2.2, 14); K.px(ctx, 32, 15, 15)
    K.line(ctx, 37, 8, 37, 20, 10) -- small guild banner pole
    K.rect(ctx, 38, 9, 6, 5, 26); K.px(ctx, 40, 11, 29)
  elseif bp == "aura_chains" then
    K.line(ctx, 11, 18, 11, 34, 14); K.line(ctx, 36, 18, 36, 34, 13)
    for cy = 20, 32, 4 do K.px(ctx, 10, cy, 15); K.px(ctx, 37, cy, 12) end
  elseif bp == "ribbon_cyan" then
    K.bezier_ribbon(ctx, { 16, 19 + y_off }, { 8, 13 + y_off }, { 9, 28 + y_off }, 1.6, 0.8, 31, 30, 14, 28)
    K.bezier_ribbon(ctx, { 31, 19 + y_off }, { 39, 13 + y_off }, { 38, 28 + y_off }, 1.6, 0.8, 30, 14, 5, 28)
  elseif bp == "ribbon_red" then
    K.bezier_ribbon(ctx, { 28, 7 + y_off }, { 35, 9 + y_off }, { 33, 18 + y_off }, 1.4, 0.8, 27, 25, 24, 24)
  elseif bp == "wing_spear" then
    K.line(ctx, 12, 8, 34, 38, 8)
    K.fill_poly(ctx, { { 9, 5 }, { 14, 9 }, { 11, 12 } }, 15)
  end

  -- 2. BOOTS OR FLOATING WISPS (V2 heroic stride + grounded shadow)
  if spec.float then
    K.fill_poly(ctx, { { 16, 33 }, { 31, 33 }, { 29, 41 }, { 24, 37 }, { 19, 42 }, { 17, 37 } }, robe[3])
    K.px(ctx, 20, 41, 30, true); K.px(ctx, 28, 40, 30, true)
  else
    K.ellipse(ctx, 23.5, 44, 10.0, 1.8, 1)
    K.fill_poly(ctx, { { 17, 36 }, { 21, 36 }, { 20, 44 }, { 15, 44 } }, boot[2])
    K.line(ctx, 17, 37, 16, 43, boot[1]); K.line(ctx, 15, 43, 20, 43, boot[3])
    K.fill_poly(ctx, { { 25, 36 }, { 29, 36 }, { 31, 44 }, { 26, 44 } }, boot[2])
    K.line(ctx, 26, 37, 27, 43, boot[1]); K.line(ctx, 26, 43, 31, 43, boot[3])
  end

  -- 3. ROBE / SKIRT / TROUSERS (V2 tapered waist, parted flowing coat-tails)
  local rstyle = spec.robe_style or "hanfu"
  local ry0 = 28 + y_off
  local ry1 = spec.float and 36 or 40
  if not spec.float and rstyle ~= "armor" then
    -- Subtle dark trousers between parted coat-tails
    K.rect(ctx, 18, ry0 + 2, 10, 7, boot[2])
    K.line(ctx, 23, ry0 + 3, 23, ry0 + 8, boot[3])
  end
  for y = ry0, ry1 do
    local t = y - ry0
    local sp = (rstyle == "tunic") and math.floor(t * 0.14) or math.floor(t * 0.42)
    for x = 17 - sp, 30 + sp do
      local gap = (not spec.float and (rstyle == "hanfu" or rstyle == "tunic" or rstyle == "tattered") and y >= ry0 + 7 and x >= 22 and x <= 25)
      local skip = gap or (rstyle == "tattered" and y >= ry1 - 1 and ((x + y) % 4 == 0))
      if not skip then
        local col = robe[2]
        if x >= 27 + math.floor(sp * 0.45) then col = robe[3]
        elseif x <= 19 - math.floor(sp * 0.25) then col = robe[1] end
        if y == ry1 then col = robe[3] end
        if rstyle == "tunic" and y >= 34 and x >= 22 and x <= 25 then col = boot[2] end
        K.px(ctx, x, y, col)
      end
    end
  end
  if rstyle == "hanfu" or rstyle == "imperial" then
    K.line(ctx, 22, ry0 + 1, 21, ry1 - 1, robe[1])
    K.line(ctx, 25, ry0 + 1, 26, ry1 - 1, robe[3])
    K.line(ctx, 16, ry0 + 2, 13, ry1 - 1, robe[3])
    K.line(ctx, 30, ry0 + 2, 33, ry1 - 1, robe[3])
  elseif rstyle == "armor" then
    K.rect(ctx, 21, ry0, 6, 9, sash[2])
    K.line(ctx, 21, ry0, 26, ry0, trim[1]); K.line(ctx, 21, ry0 + 8, 26, ry0 + 8, trim[2])
    K.line(ctx, 16, ry0 + 4, 20, ry0 + 4, robe[3]); K.line(ctx, 27, ry0 + 4, 31, ry0 + 4, robe[3])
  elseif rstyle == "lotus" then
    for _, px in ipairs({ 16, 21, 26, 30 }) do
      K.fill_poly(ctx, { { px - 2, ry0 + 3 }, { px + 2, ry0 + 3 }, { px, ry1 + 1 } }, (px < 24) and 27 or 26)
      K.px(ctx, px, ry1, 31)
    end
  elseif rstyle == "patched" then
    K.rect(ctx, 17, 33, 4, 4, 10); K.px(ctx, 18, 34, 11)
    K.rect(ctx, 26, 34, 4, 3, 18); K.px(ctx, 27, 34, 19)
  end
  if rstyle == "imperial" then
    K.line(ctx, 13, ry1 - 1, 34, ry1 - 1, trim[2])
    K.line(ctx, 22, ry0 + 1, 22, ry1 - 1, trim[1])
    K.line(ctx, 25, ry0 + 1, 25, ry1 - 1, trim[2])
  end

  -- 4. SLEEVES & HANDS (V2 sloped dynamic sleeves, NO cyan rim-light!)
  local wide = spec.wide_sleeves
  for y = 19 + y_off, 29 + y_off do
    local flare = (wide and y > 22 + y_off) and math.floor((y - (22 + y_off)) * 0.52) or ((y > 23 + y_off and y < 29 + y_off) and 1 or 0)
    for x = 13 - flare, 17 do
      K.px(ctx, x, y, (x <= 14 - flare) and sleeve[1] or (x == 17 and sleeve[3] or sleeve[2]))
    end
    for x = 30, 34 + flare do
      K.px(ctx, x, y, (x >= 33 + flare or x == 30) and sleeve[3] or sleeve[2])
    end
  end
  K.line(ctx, 13, 28 + y_off, 17, 28 + y_off, sleeve[3])
  K.line(ctx, 30, 28 + y_off, 34, 28 + y_off, sleeve[3])
  if spec.trim_cuffs then
    K.line(ctx, 11, 27 + y_off, 16, 27 + y_off, trim[1])
    K.line(ctx, 31, 27 + y_off, 36, 27 + y_off, trim[2])
  end
  local hand_col = spec.hand_col or skin
  K.rect(ctx, 13, 28 + y_off, 3, 2, hand_col[2]); K.px(ctx, 13, 28 + y_off, hand_col[1])
  K.rect(ctx, 31, 28 + y_off, 3, 2, hand_col[2]); K.px(ctx, 33, 29 + y_off, 24)

  -- 5. TORSO, COLLAR, SASH & BADGE (V2 tapered waist & crisp neck)
  for y = 18 + y_off, 28 + y_off do
    local inset = (y >= 24 + y_off) and 1 or 0
    for x = 17 + inset, 30 - inset do
      K.px(ctx, x, y, (x < 21) and robe[1] or (x > 27 and robe[3] or robe[2]))
    end
  end
  local tstyle = spec.torso_style or "crossed"
  if tstyle == "crossed" then
    K.rect(ctx, 22, 17 + y_off, 4, 3, skin[2]); K.px(ctx, 23, 17 + y_off, skin[1])
    local inner = spec.collar_inner or 31
    local outer = spec.collar_outer or (spec.cloth_ramp and 15 or trim[1])
    K.line(ctx, 20, 18 + y_off, 24, 23 + y_off, inner); K.line(ctx, 27, 18 + y_off, 24, 22 + y_off, inner)
    K.line(ctx, 19, 18 + y_off, 24, 25 + y_off, outer); K.line(ctx, 28, 18 + y_off, 24, 24 + y_off, trim[2] == 28 and not spec.cloth_ramp and 28 or 14)
  elseif tstyle == "kasaya" then
    K.rect(ctx, 22, 19 + y_off, 4, 2, skin[2])
    K.fill_poly(ctx, { { 17, 20 + y_off }, { 22, 20 + y_off }, { 30, 28 + y_off }, { 17, 28 + y_off } }, 25)
    K.line(ctx, 22, 20 + y_off, 30, 28 + y_off, 29)
    -- Dark prayer beads around neck
    for _, pt in ipairs({ { 19, 20 }, { 21, 22 }, { 23, 23 }, { 25, 23 }, { 27, 22 }, { 28, 20 } }) do
      K.px(ctx, pt[1], pt[2] + y_off, 8); K.px(ctx, pt[1], pt[2] + y_off - 1, 10)
    end
  elseif tstyle == "apron" then
    K.rect(ctx, 19, 21 + y_off, 10, 12, 9)
    K.line(ctx, 19, 21 + y_off, 19, 32, 10); K.line(ctx, 28, 21 + y_off, 28, 32, 8)
    K.line(ctx, 19, 20 + y_off, 21, 22 + y_off, 10); K.line(ctx, 28, 20 + y_off, 26, 22 + y_off, 10)
  elseif tstyle == "armor" then
    K.rect(ctx, 18, 21 + y_off, 12, 6, trim[2])
    K.line(ctx, 18, 21 + y_off, 29, 21 + y_off, trim[1])
    K.ellipse(ctx, 15, 21 + y_off, 3.0, 2.2, trim[2]); K.px(ctx, 14, 20 + y_off, trim[1])
    K.ellipse(ctx, 32, 21 + y_off, 3.0, 2.2, trim[2]); K.px(ctx, 31, 20 + y_off, trim[1])
    if spec.chest_core then
      K.ellipse(ctx, 23.5, 24 + y_off, 2.2, 2.2, 0)
      K.ellipse(ctx, 23.5, 24 + y_off, 1.4, 1.4, spec.chest_core, true)
    end
  elseif tstyle == "mandarin" then
    K.rect(ctx, 21, 22 + y_off, 6, 5, 25)
    K.line(ctx, 21, 22 + y_off, 26, 22 + y_off, 29); K.line(ctx, 21, 26 + y_off, 26, 26 + y_off, 28)
    K.px(ctx, 23, 24 + y_off, 29); K.px(ctx, 24, 24 + y_off, 28)
  elseif tstyle == "vest" then
    K.rect(ctx, 21, 20 + y_off, 6, 8, 31)
    K.line(ctx, 23, 21 + y_off, 23, 27 + y_off, 14)
    K.fill_poly(ctx, { { 17, 20 + y_off }, { 21, 20 + y_off }, { 21, 28 + y_off }, { 17, 28 + y_off } }, sash[2])
    K.fill_poly(ctx, { { 27, 20 + y_off }, { 30, 20 + y_off }, { 30, 28 + y_off }, { 27, 28 + y_off } }, sash[3])
  elseif tstyle == "tiger" then
    K.fill_poly(ctx, { { 15, 20 }, { 26, 20 }, { 21, 26 }, { 14, 25 } }, 28)
    K.line(ctx, 17, 21, 18, 24, 1); K.line(ctx, 21, 21, 20, 24, 1); K.line(ctx, 24, 21, 23, 23, 1)
  end

  -- Waist sash + pendant/buckle/gourd (neatly tailored inside torso width x=17..30!)
  K.rect(ctx, 17, 27 + y_off, 14, 3, sash[2])
  K.line(ctx, 17, 27 + y_off, 26, 27 + y_off, sash[1])
  K.line(ctx, 17, 29 + y_off, 30, 29 + y_off, sash[3])
  if spec.pendant == "jade" then
    K.line(ctx, 21, 30 + y_off, 20, 34 + y_off, sash[2])
    K.ellipse(ctx, 25, 32 + y_off, 1.8, 1.8, 18); K.px(ctx, 24, 31 + y_off, 20); K.px(ctx, 25, 32 + y_off, 22, true)
  elseif spec.pendant == "gold" then
    K.rect(ctx, 22, 27 + y_off, 4, 3, 29); K.px(ctx, 23, 28 + y_off, 28)
  elseif spec.pendant == "gourd" then
    K.ellipse(ctx, 28, 32 + y_off, 2.2, 2.6, 28); K.px(ctx, 27, 31 + y_off, 29)
    K.ellipse(ctx, 28, 29 + y_off, 1.5, 1.5, 29); K.px(ctx, 28, 29 + y_off, 24)
  elseif spec.pendant == "rope" then
    K.line(ctx, 16, 28 + y_off, 31, 28 + y_off, 11); K.px(ctx, 23, 29 + y_off, 28)
  end

  -- 6. HEAD (V2 slimmer sculpted oval jawline + subtle ears)
  local hy = 12.5 + y_off
  K.rect(ctx, 17, 12 + y_off, 2, 3, skin[2]); K.px(ctx, 17, 12 + y_off, skin[1])
  K.rect(ctx, 29, 12 + y_off, 2, 3, skin[2])
  K.ellipse(ctx, 23.5, hy, 5.6, 5.6, skin[2])
  K.ellipse(ctx, 22.8, hy - 0.5, 4.4, 4.3, skin[1])

  -- 7. FACE (strictly drawn OVER skin!)
  local fs = spec.face or "friendly"
  local ey = 13 + y_off
  if fs == "porcelain_mask" or fs == "cracked_mask" then
    K.ellipse(ctx, 23.5, hy + 0.2, 5.8, 5.6, 14)
    K.ellipse(ctx, 22.8, hy - 0.2, 4.8, 4.6, 31)
    K.rect(ctx, 19, ey, 2, 2, 26, true); K.px(ctx, 19, ey, 31, true)
    if fs == "cracked_mask" then
      K.line(ctx, 25, 9 + y_off, 26, 13 + y_off, 1)
      K.line(ctx, 26, 13 + y_off, 28, 17 + y_off, 1)
      K.rect(ctx, 26, ey, 2, 2, 1)
    else
      K.rect(ctx, 26, ey, 2, 2, 26, true); K.px(ctx, 26, ey, 31, true)
    end
  elseif fs == "visor_cyan" then
    K.rect(ctx, 18, ey - 1, 11, 4, 1)
    K.rect(ctx, 19, ey, 3, 2, 30, true); K.px(ctx, 20, ey, 31, true)
    K.rect(ctx, 25, ey, 3, 2, 30, true); K.px(ctx, 26, ey, 31, true)
  elseif fs == "masked_veil" then
    K.rect(ctx, 18, ey + 2, 11, 5, 2)
    K.line(ctx, 18, ey + 2, 28, ey + 2, 4)
    K.rect(ctx, 19, ey - 1, 2, 2, eye_col, eye_glow); K.px(ctx, 19, ey - 1, 31, true)
    K.rect(ctx, 26, ey - 1, 2, 2, eye_col, eye_glow); K.px(ctx, 26, ey - 1, 31, true)
    K.line(ctx, 18, ey - 2, 21, ey - 1, 2); K.line(ctx, 26, ey - 1, 29, ey - 2, 2)
  else
    -- Standard crisp 2x3 or 2x2 eyes + white catchlight!
    local eh = (fs == "jovial" or fs == "bearded_white" or fs == "spirit_cyan") and 2 or 3
    K.rect(ctx, 19, ey, 2, eh, eye_col, eye_glow)
    K.rect(ctx, 26, ey, 2, eh, eye_col, eye_glow)
    K.px(ctx, 19, ey, 31, true)
    K.px(ctx, 26, ey, 31, true)
    if fs == "stern" or fs == "scarred" then
      K.line(ctx, 18, ey - 2, 21, ey - 1, hair[2])
      K.line(ctx, 26, ey - 1, 29, ey - 2, hair[2])
    else
      K.line(ctx, 19, ey - 2, 21, ey - 2, hair[2])
      K.line(ctx, 26, ey - 2, 28, ey - 2, hair[2])
    end
    if fs == "scarred" then
      K.line(ctx, 27, ey - 1, 28, ey + 3, 25)
    end
    if fs == "friendly" or fs == "jovial" then
      K.px(ctx, 19, ey + 3, 27); K.px(ctx, 28, ey + 3, 27)
      K.line(ctx, 23, ey + 4, 24, ey + 4, 24)
    elseif fs == "fox_snout" then
      K.px(ctx, 23, ey + 3, 24); K.px(ctx, 24, ey + 3, 24)
      K.px(ctx, 22, ey + 4, 25); K.px(ctx, 25, ey + 4, 25)
    elseif fs == "undead_jade" then
      K.line(ctx, 22, ey + 4, 25, ey + 4, 1); K.px(ctx, 22, ey + 5, 31); K.px(ctx, 25, ey + 5, 31)
    elseif fs == "bearded_white" then
      K.fill_poly(ctx, { { 19, 17 + y_off }, { 28, 17 + y_off }, { 26, 26 + y_off }, { 23.5, 29 + y_off }, { 21, 26 + y_off } }, 31)
      K.line(ctx, 26, 18 + y_off, 25, 26 + y_off, 22)
      K.line(ctx, 20, 17 + y_off, 22, 18 + y_off, 31); K.line(ctx, 27, 17 + y_off, 25, 18 + y_off, 31)
    elseif fs == "bearded_dark" then
      K.fill_poly(ctx, { { 20, 17 + y_off }, { 27, 17 + y_off }, { 25, 22 + y_off }, { 22, 22 + y_off } }, hair[2])
    else
      K.line(ctx, 23, ey + 4, 24, ey + 4, 24)
    end
  end

  -- 8. HAIR / HAT
  local hh = spec.hair_hat or "topknot"
  if hh == "topknot" or hh == "topknot_white" or hh == "scholar_bun" then
    local hc = (hh == "topknot_white") and { 31, 31, 22 } or hair
    for y = 6 + y_off, 11 + y_off do
      for x = 16, 31 do
        local dx = (x - 23.5) / 7.8; local dy = (y - (10.5 + y_off)) / 4.8
        if dx * dx + dy * dy <= 1.0 then
          K.px(ctx, x, y, (y <= 8 + y_off and x < 26) and hc[1] or (x > 27 and hc[3] or hc[2]))
        end
      end
    end
    K.line(ctx, 16, 9 + y_off, 16, 16 + y_off, hc[2]); K.line(ctx, 31, 9 + y_off, 31, 16 + y_off, hc[3])
    K.line(ctx, 18, 10 + y_off, 19, 12 + y_off, hc[2]); K.line(ctx, 21, 9 + y_off, 23, 12 + y_off, hc[2])
    K.line(ctx, 25, 9 + y_off, 26, 11 + y_off, hc[2]); K.line(ctx, 28, 9 + y_off, 29, 12 + y_off, hc[3])
    K.ellipse(ctx, 23.5, 4.5 + y_off, 3.2, 2.4, hc[2]); K.px(ctx, 22, 3 + y_off, hc[1]); K.px(ctx, 23, 3 + y_off, hc[1])
    K.line(ctx, 20, 6 + y_off, 27, 6 + y_off, trim[2]); K.line(ctx, 21, 6 + y_off, 24, 6 + y_off, trim[1])
    if hh ~= "scholar_bun" then
      K.line(ctx, 18, 5 + y_off, 29, 4 + y_off, trim[1]); K.px(ctx, 18, 5 + y_off, 31)
    end
  elseif hh == "douli_hat" then
    K.line(ctx, 17, 15, 17, 21, 2); K.line(ctx, 29, 15, 29, 21, 2)
    for y = 5, 14 do
      local t = (y - 5) / 9.0
      local half = 1.5 + t * 14.5
      for x = math.floor(23.5 - half), math.ceil(23.5 + half) do
        local nx = (x - 23.5) / math.max(half, 1)
        local c = (y == 14) and 8 or ((nx < -0.25 and y < 12) and 29 or (nx > 0.35 and 10 or 28))
        if y >= 7 and y <= 12 and ((x - 23) % 4 == 0) and nx > -0.6 and nx < 0.7 then
          c = (c == 29) and 28 or 10
        end
        K.px(ctx, x, y, c)
      end
    end
    K.px(ctx, 23, 5, 31)
  elseif hh == "qing_cap_talisman" then
    K.ellipse(ctx, 23.5, 9 + y_off, 7.6, 3.6, 2)
    K.ellipse(ctx, 22, 8 + y_off, 4.4, 1.8, 4)
    K.line(ctx, 16, 11 + y_off, 31, 11 + y_off, 18)
    K.ellipse(ctx, 23.5, 5 + y_off, 2.0, 1.6, 25); K.px(ctx, 23, 5 + y_off, 27)
    K.rect(ctx, 26, 9 + y_off, 3, 7, 29); K.px(ctx, 27, 11 + y_off, 25); K.px(ctx, 27, 13 + y_off, 26)
  elseif hh == "emperor_mian" then
    K.rect(ctx, 17, 6, 14, 4, 2); K.line(ctx, 17, 9, 30, 9, 28)
    K.rect(ctx, 13, 4, 22, 3, 29); K.line(ctx, 13, 6, 34, 6, 24)
    for _, bx in ipairs({ 14, 18, 29, 33 }) do
      K.px(ctx, bx, 8, 31); K.px(ctx, bx, 10, 29); K.px(ctx, bx, 12, 31)
    end
  elseif hh == "hood_dark" or hh == "assassin_hood" then
    -- Wrap hood arch OVER top and AROUND sides so masks & glowing eyes stay completely visible!
    local hc = (hh == "assassin_hood") and { 4, 2, 1 } or { 25, 2, 1 }
    K.fill_poly(ctx, { { 15, 11 + y_off }, { 17, 5 + y_off }, { 23.5, 4 + y_off }, { 30, 5 + y_off }, { 32, 11 + y_off }, { 29, 10 + y_off }, { 23.5, 8 + y_off }, { 18, 10 + y_off } }, hc[2])
    K.line(ctx, 17, 5 + y_off, 23.5, 4 + y_off, hc[1])
    K.rect(ctx, 15, 10 + y_off, 3, 8, hc[2]); K.line(ctx, 15, 10 + y_off, 15, 17 + y_off, hc[1])
    K.rect(ctx, 29, 10 + y_off, 3, 8, hc[3])
  elseif hh == "bald_monk" then
    K.ellipse(ctx, 23.5, 8.5, 4.0, 1.5, skin[1])
    K.px(ctx, 21, 9, 24); K.px(ctx, 23, 8, 24); K.px(ctx, 25, 9, 24)
  elseif hh == "wild_hair" then
    K.fill_poly(ctx, { { 14, 15 }, { 15, 7 }, { 19, 4 }, { 23, 6 }, { 26, 3 }, { 31, 6 }, { 33, 14 }, { 31, 11 }, { 24, 9 }, { 17, 11 } }, hair[2])
    K.line(ctx, 17, 10, 30, 10, sash[2])
    K.line(ctx, 19, 6, 21, 8, hair[1]); K.line(ctx, 26, 5, 28, 8, hair[1])
  elseif hh == "merchant_cap" then
    K.ellipse(ctx, 23.5, 9.0, 7.2, 3.6, 2)
    K.ellipse(ctx, 22.0, 7.8, 4.2, 1.6, 4)
    K.line(ctx, 17, 10, 30, 10, 28)
    K.ellipse(ctx, 23.5, 5.4, 1.8, 1.6, 26); K.px(ctx, 23, 5, 27)
  elseif hh == "headband" or hh == "straw_band" then
    local bc = (hh == "straw_band") and 28 or 25
    K.fill_poly(ctx, { { 16, 12 }, { 16, 7 }, { 21, 5 }, { 27, 5 }, { 31, 8 }, { 31, 12 }, { 26, 9 }, { 20, 9 } }, hair[2])
    K.line(ctx, 16, 10, 31, 10, bc); K.line(ctx, 16, 9, 24, 9, (hh == "straw_band") and 29 or 26)
  elseif hh == "fox_ears" then
    K.fill_poly(ctx, { { 16, 10 }, { 17, 4 }, { 21, 8 } }, 28); K.px(ctx, 18, 7, 27)
    K.fill_poly(ctx, { { 26, 8 }, { 30, 4 }, { 31, 10 } }, 28); K.px(ctx, 29, 7, 27)
    K.ellipse(ctx, 23.5, 8.8, 6.2, 3.4, 31); K.line(ctx, 19, 8, 26, 8, 28)
  elseif hh == "lotus_crown" then
    K.ellipse(ctx, 23.5, 9.5 + y_off, 7.4, 4.2, 17)
    K.line(ctx, 16, 10 + y_off, 16, 18 + y_off, 16); K.line(ctx, 31, 10 + y_off, 31, 18 + y_off, 16)
    K.fill_poly(ctx, { { 19, 7 + y_off }, { 23.5, 2 + y_off }, { 28, 7 + y_off } }, 26)
    K.fill_poly(ctx, { { 21, 7 + y_off }, { 23.5, 3 + y_off }, { 26, 7 + y_off } }, 27)
    K.px(ctx, 23, 4 + y_off, 31); K.px(ctx, 24, 4 + y_off, 31)
  elseif hh == "automaton_crest" then
    K.ellipse(ctx, 23.5, 9.5, 6.8, 3.8, 28)
    K.line(ctx, 18, 8, 24, 8, 29)
    K.rect(ctx, 21, 4, 5, 4, 28); K.px(ctx, 22, 4, 31)
    K.line(ctx, 18, 10, 29, 10, 18)
  elseif hh == "inquisitor_hat" then
    K.rect(ctx, 17, 6, 14, 5, 2); K.line(ctx, 17, 10, 30, 10, 28)
    K.rect(ctx, 9, 8, 8, 2, 2); K.rect(ctx, 31, 8, 8, 2, 2) -- classic Song winged official hat!
    K.px(ctx, 23, 7, 29)
  elseif hh == "guard_helm" or hh == "tianbing_helm" then
    local hc = (hh == "tianbing_helm") and { 29, 28, 24 } or { 15, 13, 4 }
    K.ellipse(ctx, 23.5, 9.0, 7.2, 4.0, hc[2])
    K.line(ctx, 18, 7, 25, 7, hc[1])
    K.line(ctx, 16, 11, 31, 11, 28)
    K.fill_poly(ctx, { { 22, 5 }, { 24, 2 }, { 27, 4 }, { 25, 6 } }, 26) -- red plume
  elseif hh == "constable_hat" then
    K.rect(ctx, 16, 7, 15, 4, 2); K.line(ctx, 16, 10, 30, 10, 26)
    K.rect(ctx, 19, 5, 9, 3, 4); K.px(ctx, 23, 8, 29)
  end

  -- 9. FRONT PROPS
  local fp = spec.front_prop or "none"
  if fp == "hip_jian" then
    K.line(ctx, 29, 29, 37, 39, 3); K.line(ctx, 30, 29, 38, 39, 5)
    K.line(ctx, 28, 29, 32, 27, 28); K.px(ctx, 29, 28, 29); K.px(ctx, 37, 39, 28)
  elseif fp == "walking_cane" then
    K.line(ctx, 11, 23, 11, 42, 10); K.line(ctx, 10, 23, 10, 41, 11)
    K.bezier_ribbon(ctx, { 11, 23 }, { 9, 19 }, { 14, 21 }, 1.2, 1.0, 29, 28, 10, 16)
  elseif fp == "herb_sprig" then
    K.line(ctx, 13, 29, 10, 25, 18); K.ellipse(ctx, 9, 24, 2.2, 1.5, 20); K.px(ctx, 9, 24, 22, true)
  elseif fp == "abacus_pouch" then
    K.rect(ctx, 7, 23, 8, 6, 10); K.line(ctx, 7, 23, 14, 23, 28); K.line(ctx, 7, 28, 14, 28, 28)
    for ax = 9, 13, 2 do K.px(ctx, ax, 25, 29); K.px(ctx, ax, 26, 28) end
    K.ellipse(ctx, 34, 31, 3.0, 3.0, 28); K.px(ctx, 33, 30, 29); K.px(ctx, 34, 28, 25)
  elseif fp == "forge_hammer" then
    K.line(ctx, 31, 29, 38, 12, 10); K.line(ctx, 32, 29, 39, 12, 11)
    K.rect(ctx, 34, 8, 9, 6, 4); K.line(ctx, 34, 8, 41, 8, 14); K.line(ctx, 34, 13, 42, 13, 2)
  elseif fp == "wine_jug" then
    K.ellipse(ctx, 11, 30, 3.6, 3.8, 25); K.px(ctx, 10, 29, 27); K.rect(ctx, 9, 25, 4, 2, 28)
  elseif fp == "medicine_gourd" then
    K.ellipse(ctx, 11, 30, 3.0, 3.2, 28); K.px(ctx, 10, 29, 29)
    K.ellipse(ctx, 11, 26, 1.8, 1.8, 29); K.px(ctx, 11, 26, 24)
  elseif fp == "fuchen_whisk" then
    K.line(ctx, 12, 29, 15, 21, 10); K.line(ctx, 11, 29, 14, 21, 28)
    K.bezier_ribbon(ctx, { 15, 20 }, { 8, 17 }, { 8, 26 }, 2.2, 1.0, 31, 31, 22, 24)
  elseif fp == "monk_staff" then
    K.line(ctx, 36, 10, 36, 42, 28); K.line(ctx, 35, 10, 35, 41, 29)
    K.ellipse(ctx, 35.5, 8.0, 3.4, 3.4, 29); K.ellipse(ctx, 35.5, 8.0, 1.8, 1.8, 0)
    K.px(ctx, 33, 6, 31); K.px(ctx, 38, 9, 24)
  elseif fp == "bamboo_staff" then
    K.line(ctx, 36, 7, 36, 42, 18); K.line(ctx, 35, 7, 35, 41, 20)
    for gy = 11, 38, 6 do K.line(ctx, 35, gy, 36, gy, 16) end
    K.px(ctx, 35, 7, 22)
  elseif fp == "halberd" then
    K.line(ctx, 37, 6, 37, 42, 9); K.line(ctx, 36, 6, 36, 42, 10)
    K.fill_poly(ctx, { { 36, 3 }, { 38, 7 }, { 35, 7 } }, 30)
    K.line(ctx, 38, 9, 42, 12, 28); K.line(ctx, 38, 10, 41, 14, 29)
  elseif fp == "spear" then
    K.line(ctx, 37, 9, 37, 42, 10)
    K.fill_poly(ctx, { { 37, 4 }, { 39, 10 }, { 35, 10 } }, 15)
    K.line(ctx, 36, 11, 34, 15, 26)
  elseif fp == "broad_dao" then
    K.line(ctx, 32, 28, 41, 16, 13); K.fill_poly(ctx, { { 32, 27 }, { 40, 14 }, { 43, 17 }, { 34, 29 } }, 14)
    K.line(ctx, 33, 27, 40, 15, 31); K.line(ctx, 31, 27, 35, 30, 28)
  elseif fp == "ruyi_scepter" then
    K.bezier_ribbon(ctx, { 12, 30 }, { 10, 24 }, { 13, 19 }, 1.2, 1.0, 22, 20, 18, 20)
    K.ellipse(ctx, 13, 18, 2.5, 1.8, 30, true); K.px(ctx, 12, 18, 31, true)
  elseif fp == "twin_daggers" then
    K.line(ctx, 12, 29, 7, 22, 14); K.px(ctx, 7, 22, 31); K.line(ctx, 10, 28, 13, 26, 25)
    K.line(ctx, 34, 29, 39, 22, 14); K.px(ctx, 39, 22, 31); K.line(ctx, 33, 26, 36, 28, 25)
  elseif fp == "scroll_ledger" then
    K.rect(ctx, 8, 23, 6, 9, 29); K.line(ctx, 8, 23, 13, 23, 24); K.line(ctx, 8, 31, 13, 31, 24)
    K.line(ctx, 10, 25, 11, 29, 25)
  elseif fp == "iron_chains" then
    for cy = 22, 36, 3 do K.ellipse(ctx, 11, cy, 1.5, 1.2, 14); K.px(ctx, 11, cy, 2) end
    K.rect(ctx, 34, 26, 5, 5, 14); K.px(ctx, 36, 28, 2)
  elseif fp == "lantern_staff" then
    K.line(ctx, 36, 12, 36, 42, 10)
    K.ellipse(ctx, 38, 16, 3.0, 3.5, 29, true); K.px(ctx, 38, 15, 31, true)
    K.line(ctx, 36, 12, 39, 13, 28)
  elseif fp == "jade_blade" then
    K.line(ctx, 33, 28, 41, 14, 20); K.line(ctx, 34, 28, 42, 14, 30, true)
    K.px(ctx, 42, 14, 31, true); K.line(ctx, 31, 27, 36, 29, 28)
  end

  local out_path = lib.join_path(palettes.repo_root, "art/aseprite/" .. spec.id .. ".aseprite")
  K.save(ctx, out_path, { outline_glow = spec.outline_glow })
end

return K
