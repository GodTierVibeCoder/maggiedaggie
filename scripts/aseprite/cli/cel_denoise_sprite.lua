-- Cel-Cluster De-Noiser for Xianlu sprites.
-- Turns noisy downscaled concept pixel art into crisp, hand-pixeled cel-shaded color clusters:
--   1. Softens harsh interior black blobs into hue-shifted darkest neighbor shadows.
--   2. Caps non-outline palette colors per sprite (keeping top N frequent slots + key sparkles).
--   3. Runs iterative majority-cluster despeckling to eliminate 1px pixel confetti.
--   4. Rebuilds a clean 1px 4-neighbor Slot-0 outer outline (with gentle L-corner thinning).
--
-- Usage (note: --script-param must precede --script in Aseprite CLI):
--   Aseprite.exe -b \
--     --script-param in=art/aseprite/wanderer.aseprite \
--     --script-param out=art/aseprite/_style_test/wanderer_cel.aseprite \
--     [--script-param max_colors=10] \
--     [--script-param passes=2] \
--     [--script-param soften_inner_ink=true] \
--     --script scripts/aseprite/cli/cel_denoise_sprite.lua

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

local in_path = app.params["in"]
local out_path = app.params["out"]
if not in_path or in_path == "" then
  error("cel_denoise_sprite.lua: missing required --script-param in=<path>")
end
if not out_path or out_path == "" then
  error("cel_denoise_sprite.lua: missing required --script-param out=<path>")
end

local src_spr = app.open(in_path)
if not src_spr then
  error("cel_denoise_sprite.lua: failed to open " .. tostring(in_path))
end

local w = src_spr.width
local h = src_spr.height
local merged = lib.composite_visible(src_spr, 1, true)
src_spr:close()

local default_max = (w >= 72 or h >= 72) and 16 or 14
local max_colors = tonumber(app.params["max_colors"] or tostring(default_max)) or default_max
local passes = tonumber(app.params["passes"] or "1") or 1
local soften_inner_ink = lib.parse_bool(app.params["soften_inner_ink"], true)

-- Convert image to 0-based slot grid (-1 = transparent, 0..31 = reference slot).
local grid = {}
local orig_colors = {}
local orig_color_count = 0
for y = 0, h - 1 do
  for x = 0, w - 1 do
    local p = merged:getPixel(x, y)
    local idx = y * w + x + 1
    if pc.rgbaA(p) < 128 then
      grid[idx] = -1
    else
      local s1 = lib.nearest_slot(pc.rgbaR(p), pc.rgbaG(p), pc.rgbaB(p), ref)
      local s0 = s1 - 1
      grid[idx] = s0
      if not orig_colors[s0] then
        orig_colors[s0] = true
        orig_color_count = orig_color_count + 1
      end
    end
  end
end

local function get_slot(x, y)
  if x < 0 or y < 0 or x >= w or y >= h then
    return -1
  end
  return grid[y * w + x + 1]
end

local function is_outer_outline(x, y)
  if get_slot(x, y) ~= 0 then
    return false
  end
  return get_slot(x - 1, y) == -1 or get_slot(x + 1, y) == -1 or get_slot(x, y - 1) == -1 or get_slot(x, y + 1) == -1
end

local function is_face_like(s)
  return s == 28 or s == 29 or s == 31 or s == 19 or s == 21
end

local function slot_luma(s)
  local c = ref[s + 1]
  return 0.299 * c.r + 0.587 * c.g + 0.114 * c.b
end

local function slot_dist(s_a, s_b)
  local ca = ref[s_a + 1]
  local cb = ref[s_b + 1]
  local dr = ca.r - cb.r
  local dg = ca.g - cb.g
  local db = ca.b - cb.b
  return 2 * dr * dr + 4 * dg * dg + 3 * db * db
end

-- Step 1: Remove outer slot-0 pixels into a clean silhouette pass; interior slot-0 blobs are softened.
local interior = {}
for i = 1, w * h do interior[i] = -1 end

for y = 0, h - 1 do
  for x = 0, w - 1 do
    local idx = y * w + x + 1
    local s = grid[idx]
    if s >= 0 then
      if is_outer_outline(x, y) then
        interior[idx] = -1
      else
        interior[idx] = s
      end
    end
  end
end

if soften_inner_ink then
  local replacements = {}
  for y = 0, h - 1 do
    for x = 0, w - 1 do
      local idx = y * w + x + 1
      if interior[idx] == 0 then
        -- Keep compact eye dots surrounded primarily by face/skin slots.
        local face_n = 0
        local dark_n = 0
        local darkest_slot = nil
        local darkest_luma = math.huge
        for _, off in ipairs({ { -1, 0 }, { 1, 0 }, { 0, -1 }, { 0, 1 } }) do
          local ns = get_slot(x + off[1], y + off[2])
          if ns == 0 then
            dark_n = dark_n + 1
          elseif ns > 0 then
            if is_face_like(ns) then face_n = face_n + 1 end
            local lu = slot_luma(ns)
            if lu < darkest_luma then
              darkest_luma = lu
              darkest_slot = ns
            end
          end
        end
        local is_eye_dot = (face_n >= 2 and dark_n <= 1)
        if not is_eye_dot and darkest_slot ~= nil then
          replacements[idx] = darkest_slot
        else
          replacements[idx] = 1
        end
      end
    end
  end
  for idx, ns in pairs(replacements) do
    interior[idx] = ns
  end
end

-- Step 2: Per-sprite color cap (keep top `max_colors` frequent non-zero slots + key sparkles).
local counts = {}
for i = 1, w * h do
  local s = interior[i]
  if s > 0 then
    counts[s] = (counts[s] or 0) + 1
  end
end

local ranked = {}
for s, cnt in pairs(counts) do
  table.insert(ranked, { slot = s, count = cnt })
end
table.sort(ranked, function(a, b)
  if a.count == b.count then return a.slot < b.slot end
  return a.count > b.count
end)

local kept = {}
local kept_list = {}
-- First protect high-contrast semantic accents (eyes, skin, crimson sashes, jade gems, cyan qi, ivory)
-- if they occupy a real feature (>= 3 px), so cel-capping never wipes out small focal details!
local function keep_slot(s)
  if not kept[s] then
    kept[s] = true
    table.insert(kept_list, s)
  end
end
for _, acc in ipairs({ 1, 18, 20, 25, 26, 28, 29, 30, 31 }) do
  if (counts[acc] or 0) >= 3 and #kept_list < max_colors then
    keep_slot(acc)
  end
end
for i = 1, #ranked do
  if #kept_list >= max_colors then break end
  keep_slot(ranked[i].slot)
end
-- Always preserve tiny crisp specular sparkles (30 cyan, 31 ivory) if used at least twice.
for _, sp in ipairs({ 30, 31 }) do
  if (counts[sp] or 0) >= 2 then
    keep_slot(sp)
  end
end

if #kept_list > 0 then
  for i = 1, w * h do
    local s = interior[i]
    if s > 0 and not kept[s] then
      local best_s = kept_list[1]
      local best_d = math.huge
      for _, ks in ipairs(kept_list) do
        local d = slot_dist(s, ks)
        if d < best_d then
          best_d = d
          best_s = ks
        end
      end
      interior[i] = best_s
    end
  end
end

-- Step 3: Iterative majority-cluster despeckle to fuse 1px pixel confetti into flat cel blocks.
local function get_int(x, y)
  if x < 0 or y < 0 or x >= w or y >= h then
    return -1
  end
  return interior[y * w + x + 1]
end

for _ = 1, passes do
  local next_int = {}
  for i = 1, w * h do next_int[i] = interior[i] end

  for y = 0, h - 1 do
    for x = 0, w - 1 do
      local idx = y * w + x + 1
      local cur = interior[idx]
      -- Protect rare specular sparkles (30/31) and tiny eye dots (1) from being erased.
      if cur > 1 and cur ~= 30 and cur ~= 31 then
        local same4 = 0
        local hist4 = {}
        local best4_s, best4_c = cur, 0
        for _, off in ipairs({ { -1, 0 }, { 1, 0 }, { 0, -1 }, { 0, 1 } }) do
          local ns = get_int(x + off[1], y + off[2])
          if ns > 0 then
            if ns == cur then same4 = same4 + 1 end
            local c = (hist4[ns] or 0) + 1
            hist4[ns] = c
            if c > best4_c then
              best4_c = c
              best4_s = ns
            end
          end
        end

        local same8 = 0
        local hist8 = {}
        local best8_s, best8_c = cur, 0
        for oy = -1, 1 do
          for ox = -1, 1 do
            if ox ~= 0 or oy ~= 0 then
              local ns = get_int(x + ox, y + oy)
              if ns > 0 then
                if ns == cur then same8 = same8 + 1 end
                local c = (hist8[ns] or 0) + 1
                hist8[ns] = c
                if c > best8_c then
                  best8_c = c
                  best8_s = ns
                end
              end
            end
          end
        end

        if same4 == 0 and best4_s ~= cur and best4_c >= 2 then
          next_int[idx] = best4_s
        elseif same8 <= 1 and best8_s ~= cur and (best4_c >= 3 or best8_c >= 5) then
          next_int[idx] = best8_s
        end
      end
    end
  end
  interior = next_int
end

-- Step 4: Build clean Base & crisp 1px outer Outline layers.
local base_img = Image(w, h, ColorMode.RGB)
base_img:clear(pc.rgba(0, 0, 0, 0))
local final_colors = {}
local final_count = 0

for y = 0, h - 1 do
  for x = 0, w - 1 do
    local s = interior[y * w + x + 1]
    if s >= 0 then
      local c = ref[s + 1]
      base_img:drawPixel(x, y, pc.rgba(c.r, c.g, c.b, 255))
      if not final_colors[s] then
        final_colors[s] = true
        final_count = final_count + 1
      end
    end
  end
end

local outline_img = lib.add_outline_image(base_img, ref[1])
-- Count slot 0 in final color total.
if lib.count_opaque(outline_img) > 0 and not final_colors[0] then
  final_colors[0] = true
  final_count = final_count + 1
end

-- Gentle L-corner thinning on outer outline: drop corner pixel only if two orthogonal outline neighbors exist
-- AND the diagonal corner faces empty background outside and interior diagonally inside.
local thin_drop = {}
for y = 1, h - 2 do
  for x = 1, w - 2 do
    if pc.rgbaA(outline_img:getPixel(x, y)) >= 128 then
      local up_o = pc.rgbaA(outline_img:getPixel(x, y - 1)) >= 128
      local dn_o = pc.rgbaA(outline_img:getPixel(x, y + 1)) >= 128
      local lt_o = pc.rgbaA(outline_img:getPixel(x - 1, y)) >= 128
      local rt_o = pc.rgbaA(outline_img:getPixel(x + 1, y)) >= 128
      local up_i = pc.rgbaA(base_img:getPixel(x, y - 1)) >= 128
      local dn_i = pc.rgbaA(base_img:getPixel(x, y + 1)) >= 128
      local lt_i = pc.rgbaA(base_img:getPixel(x - 1, y)) >= 128
      local rt_i = pc.rgbaA(base_img:getPixel(x + 1, y)) >= 128
      -- Only thin protruding outer corner if it touches NO interior pixel orthogonally.
      if not up_i and not dn_i and not lt_i and not rt_i then
        if (up_o and lt_o) or (up_o and rt_o) or (dn_o and lt_o) or (dn_o and rt_o) then
          table.insert(thin_drop, { x, y })
        end
      end
    end
  end
end
for _, pt in ipairs(thin_drop) do
  outline_img:drawPixel(pt[1], pt[2], pc.rgba(0, 0, 0, 0))
end

local grid_size = (w <= 16) and 8 or 16
local dst_spr, layers = lib.new_layered_sprite(w, h, ref, grid_size)
dst_spr:newCel(layers["Outline"], 1, outline_img, Point(0, 0))
dst_spr:newCel(layers["Base"], 1, base_img, Point(0, 0))
lib.ensure_dir(lib.dirname(out_path))
dst_spr:saveAs(out_path)
dst_spr:close()

print(string.format(
  "CEL-DENOISED %s -> %s (%dx%d, colors %d -> %d, passes=%d, thinned=%d)",
  lib.normalize_path(in_path),
  lib.normalize_path(out_path),
  w, h, orig_color_count, final_count, passes, #thin_drop
))
