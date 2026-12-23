-- Headless CLI Hybrid concept processor for Xianlu.
-- Converts an isolated pixel-art concept PNG/JPG on a flat solid background into a crisp
-- 48x48, 72x72, or 96x96 layered .aseprite file quantized strictly to Xianlu's 32-color `reference` palette.
--
-- Usage (note: --script-param must precede --script in Aseprite CLI):
--   Aseprite.exe -b \
--     --script-param in=concept.jpg \
--     --script-param out=art/aseprite/foo.aseprite \
--     [--script-param size=48|72|96] \
--     [--script-param max_dim=44] \
--     [--script-param work_max=256] \
--     [--script-param bg_thresh=52] \
--     [--script-param strip_inner_white=true|false] \
--     [--script-param warm_boost=0] \
--     [--script-param min_component_px=6] \
--     --script scripts/aseprite/cli/process_hybrid_concept.lua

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
  error("process_hybrid_concept.lua: missing required --script-param in=<path>")
end
if not out_path or out_path == "" then
  error("process_hybrid_concept.lua: missing required --script-param out=<path>")
end

local target_size = tonumber(app.params["size"] or "48") or 48
local default_margin = math.max(4, math.floor(target_size * 0.08))
local max_dim = tonumber(app.params["max_dim"] or tostring(target_size - default_margin)) or (target_size - default_margin)
local default_work = (target_size >= 96) and 320 or 256
local work_max = tonumber(app.params["work_max"] or tostring(default_work)) or default_work
local bg_thresh = tonumber(app.params["bg_thresh"] or "52") or 52
local strip_inner_white = lib.parse_bool(app.params["strip_inner_white"], true)
local warm_boost = tonumber(app.params["warm_boost"] or "0") or 0
local min_component_px = tonumber(app.params["min_component_px"] or "6") or 6

local spr = app.open(in_path)
if not spr then
  error("process_hybrid_concept.lua: failed to open " .. tostring(in_path))
end

-- Downscale huge generated images before BFS flood-fill so processing stays instant & clean.
if spr.width > work_max or spr.height > work_max then
  local scale = work_max / math.max(spr.width, spr.height)
  local nw = math.max(1, math.floor(spr.width * scale + 0.5))
  local nh = math.max(1, math.floor(spr.height * scale + 0.5))
  spr:resize(nw, nh)
end

local w = spr.width
local h = spr.height
local src = lib.composite_visible(spr, 1, false)
spr:close()

-- Sample background color from the 4 corners (average).
local corners = {
  src:getPixel(0, 0),
  src:getPixel(w - 1, 0),
  src:getPixel(0, h - 1),
  src:getPixel(w - 1, h - 1),
}
local br, bg, bb = 0, 0, 0
for _, cp in ipairs(corners) do
  br = br + pc.rgbaR(cp)
  bg = bg + pc.rgbaG(cp)
  bb = bb + pc.rgbaB(cp)
end
br, bg, bb = br / 4.0, bg / 4.0, bb / 4.0

local function color_dist_bg(px)
  local dr = pc.rgbaR(px) - br
  local dg = pc.rgbaG(px) - bg
  local db = pc.rgbaB(px) - bb
  return math.sqrt(dr * dr + dg * dg + db * db)
end

-- BFS flood-fill from all 4 image edges to remove flat background safely.
local is_bg = {}
local qx = {}
local qy = {}
local head = 1
local tail = 0

local function try_push(x, y)
  if x < 0 or y < 0 or x >= w or y >= h then
    return
  end
  local idx = y * w + x + 1
  if is_bg[idx] then
    return
  end
  local px = src:getPixel(x, y)
  if pc.rgbaA(px) < 128 or color_dist_bg(px) <= bg_thresh then
    is_bg[idx] = true
    tail = tail + 1
    qx[tail] = x
    qy[tail] = y
  end
end

for x = 0, w - 1 do
  try_push(x, 0)
  try_push(x, h - 1)
end
for y = 1, h - 2 do
  try_push(0, y)
  try_push(w - 1, y)
end

while head <= tail do
  local x = qx[head]
  local y = qy[head]
  head = head + 1
  try_push(x - 1, y)
  try_push(x + 1, y)
  try_push(x, y - 1)
  try_push(x, y + 1)
end

-- Second pass: strip near-background edge fringe pixels to avoid white halos.
local fringe_kill = {}
for y = 0, h - 1 do
  for x = 0, w - 1 do
    local idx = y * w + x + 1
    if not is_bg[idx] then
      local px = src:getPixel(x, y)
      if color_dist_bg(px) <= bg_thresh * 1.45 then
        local adj_bg = false
        for _, off in ipairs({ { -1, 0 }, { 1, 0 }, { 0, -1 }, { 0, 1 } }) do
          local nx, ny = x + off[1], y + off[2]
          if nx >= 0 and ny >= 0 and nx < w and ny < h then
            if is_bg[ny * w + nx + 1] then
              adj_bg = true
              break
            end
          end
        end
        if adj_bg then
          fringe_kill[idx] = true
        end
      end
    end
  end
end
for idx, _ in pairs(fringe_kill) do
  is_bg[idx] = true
end

-- Smart interior white-hole cleanup:
-- Removes pure-white (>=242) trapped regions with >= 6 connected pixels at work resolution,
-- preserving tiny 1-5px white eye/gem highlights!
if strip_inner_white then
  local visited_w = {}
  for y = 0, h - 1 do
    for x = 0, w - 1 do
      local start_idx = y * w + x + 1
      if not is_bg[start_idx] and not visited_w[start_idx] then
        local spx = src:getPixel(x, y)
        if pc.rgbaR(spx) >= 242 and pc.rgbaG(spx) >= 242 and pc.rgbaB(spx) >= 242 then
          local comp = { start_idx }
          local wx = { x }
          local wy = { y }
          visited_w[start_idx] = true
          local wh = 1
          while wh <= #wx do
            local cx, cy = wx[wh], wy[wh]
            wh = wh + 1
            for _, off in ipairs({ { -1, 0 }, { 1, 0 }, { 0, -1 }, { 0, 1 } }) do
              local nx, ny = cx + off[1], cy + off[2]
              if nx >= 0 and ny >= 0 and nx < w and ny < h then
                local nidx = ny * w + nx + 1
                if not is_bg[nidx] and not visited_w[nidx] then
                  local npx = src:getPixel(nx, ny)
                  if pc.rgbaR(npx) >= 242 and pc.rgbaG(npx) >= 242 and pc.rgbaB(npx) >= 242 then
                    visited_w[nidx] = true
                    table.insert(wx, nx)
                    table.insert(wy, ny)
                    table.insert(comp, nidx)
                  end
                end
              end
            end
          end
          if #comp >= 6 then
            for _, cidx in ipairs(comp) do
              is_bg[cidx] = true
            end
          end
        end
      end
    end
  end
end

-- Find tight opaque bounding box.
local min_x, min_y = w, h
local max_x, max_y = -1, -1
for y = 0, h - 1 do
  for x = 0, w - 1 do
    if not is_bg[y * w + x + 1] then
      if x < min_x then min_x = x end
      if x > max_x then max_x = x end
      if y < min_y then min_y = y end
      if y > max_y then max_y = y end
    end
  end
end

if max_x < min_x or max_y < min_y then
  error("process_hybrid_concept.lua: entire image removed as background for " .. tostring(in_path))
end

local cw = max_x - min_x + 1
local ch = max_y - min_y + 1
local scale = max_dim / math.max(cw, ch)
local tw = math.max(1, math.floor(cw * scale + 0.5))
local th = math.max(1, math.floor(ch * scale + 0.5))
local pad_x = math.floor((target_size - tw) / 2)
local pad_y = math.floor((target_size - th) / 2)

-- Box-averaged crisp resampling into target_size + exact Xianlu 32-color palette snap.
local base_img = Image(target_size, target_size, ColorMode.RGB)
base_img:clear(pc.rgba(0, 0, 0, 0))
local opaque_grid = {}

for dy = 0, th - 1 do
  local sy0 = min_y + math.floor(dy * ch / th)
  local sy1 = min_y + math.max(math.floor(dy * ch / th), math.floor((dy + 1) * ch / th) - 1)
  for dx = 0, tw - 1 do
    local sx0 = min_x + math.floor(dx * cw / tw)
    local sx1 = min_x + math.max(math.floor(dx * cw / tw), math.floor((dx + 1) * cw / tw) - 1)
    local total = 0
    local fg = 0
    local sr, sg, sb = 0, 0, 0
    local dark_fg = 0
    local dr_acc, dg_acc, db_acc = 0, 0, 0
    for sy = sy0, sy1 do
      for sx = sx0, sx1 do
        total = total + 1
        if not is_bg[sy * w + sx + 1] then
          local px = src:getPixel(sx, sy)
          local pr, pg, pb = pc.rgbaR(px), pc.rgbaG(px), pc.rgbaB(px)
          fg = fg + 1
          sr = sr + pr
          sg = sg + pg
          sb = sb + pb
          if (pr + pg + pb) < 165 then
            dark_fg = dark_fg + 1
            dr_acc = dr_acc + pr
            dg_acc = dg_acc + pg
            db_acc = db_acc + pb
          end
        end
      end
    end
    if total > 0 and (fg / total) >= 0.42 then
      local r, g, b
      if dark_fg > 0 and (dark_fg / fg) >= 0.45 then
        r = dr_acc / dark_fg
        g = dg_acc / dark_fg
        b = db_acc / dark_fg
      else
        r = sr / fg
        g = sg / fg
        b = sb / fg
      end
      if warm_boost > 0 and r > b + 12 and g > b + 6 and (r + g + b) > 120 then
        r = math.min(255, r + warm_boost)
        g = math.min(255, g + warm_boost * 0.65)
        b = math.max(0, b - warm_boost * 0.35)
      end
      local _, snapped = lib.nearest_slot(r, g, b, ref)
      local tx = pad_x + dx
      local ty = pad_y + dy
      if tx >= 0 and ty >= 0 and tx < target_size and ty < target_size then
        base_img:drawPixel(tx, ty, pc.rgba(snapped.r, snapped.g, snapped.b, 255))
        opaque_grid[ty * target_size + tx + 1] = true
      end
    end
  end
end

-- Remove tiny detached floating noise blobs via 8-connected component filtering.
if min_component_px > 1 then
  local visited = {}
  for y = 0, target_size - 1 do
    for x = 0, target_size - 1 do
      local start_idx = y * target_size + x + 1
      if opaque_grid[start_idx] and not visited[start_idx] then
        local comp = { start_idx }
        local cxq = { x }
        local cyq = { y }
        visited[start_idx] = true
        local ch_head = 1
        while ch_head <= #cxq do
          local cx, cy = cxq[ch_head], cyq[ch_head]
          ch_head = ch_head + 1
          for oy = -1, 1 do
            for ox = -1, 1 do
              if ox ~= 0 or oy ~= 0 then
                local nx, ny = cx + ox, cy + oy
                if nx >= 0 and ny >= 0 and nx < target_size and ny < target_size then
                  local nidx = ny * target_size + nx + 1
                  if opaque_grid[nidx] and not visited[nidx] then
                    visited[nidx] = true
                    table.insert(cxq, nx)
                    table.insert(cyq, ny)
                    table.insert(comp, nidx)
                  end
                end
              end
            end
          end
        end
        if #comp < min_component_px then
          for _, cidx in ipairs(comp) do
            local py = math.floor((cidx - 1) / target_size)
            local px = (cidx - 1) % target_size
            base_img:drawPixel(px, py, pc.rgba(0, 0, 0, 0))
            opaque_grid[cidx] = false
          end
        end
      end
    end
  end
end

-- Split slot-0 pixels onto Outline layer and ensure crisp 4-neighbor outer Slot-0 ink outline.
local slot0 = ref[1]
local outline_img = Image(target_size, target_size, ColorMode.RGB)
outline_img:clear(pc.rgba(0, 0, 0, 0))
local interior_img = Image(target_size, target_size, ColorMode.RGB)
interior_img:clear(pc.rgba(0, 0, 0, 0))

for y = 0, target_size - 1 do
  for x = 0, target_size - 1 do
    local px = base_img:getPixel(x, y)
    if pc.rgbaA(px) >= 128 then
      if pc.rgbaR(px) == slot0.r and pc.rgbaG(px) == slot0.g and pc.rgbaB(px) == slot0.b then
        outline_img:drawPixel(x, y, px)
      else
        interior_img:drawPixel(x, y, px)
      end
    end
  end
end

local auto_out = lib.add_outline_image(interior_img, slot0)
local final_outline = Image(target_size, target_size, ColorMode.RGB)
final_outline:clear(pc.rgba(0, 0, 0, 0))
final_outline:drawImage(auto_out, Point(0, 0))
final_outline:drawImage(outline_img, Point(0, 0))

local grid_size = (target_size <= 16) and 8 or 16
local dst_spr, layers = lib.new_layered_sprite(target_size, target_size, ref, grid_size)
dst_spr:newCel(layers["Outline"], 1, final_outline, Point(0, 0))
dst_spr:newCel(layers["Base"], 1, interior_img, Point(0, 0))

lib.ensure_dir(lib.dirname(out_path))
dst_spr:saveAs(out_path)
dst_spr:close()

local final_count = lib.count_opaque(interior_img) + lib.count_opaque(final_outline)
print(string.format(
  "HYBRID OK: %s -> %s (%dx%d, crop=%dx%d -> %dx%d, opaque=%d, warm=%d, min_comp=%d)",
  lib.normalize_path(in_path),
  lib.normalize_path(out_path),
  target_size, target_size, cw, ch, tw, th, final_count, warm_boost, min_component_px
))
