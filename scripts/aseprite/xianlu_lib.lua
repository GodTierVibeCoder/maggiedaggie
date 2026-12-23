-- Shared helper library for Xianlu Aseprite CLI and GUI scripts.
-- Uses ColorMode.RGB (with binary alpha for clean engine quantization).

local M = {}

local pc = app.pixelColor

function M.normalize_path(path)
  if not path then
    return ""
  end
  return (path:gsub("\\", "/"))
end

function M.script_dir()
  local info = debug.getinfo(2, "S")
  local src = info and info.source or ""
  if src:sub(1, 1) == "@" then
    src = src:sub(2)
  end
  src = M.normalize_path(src)
  local dir = src:match("^(.*)/[^/]+$")
  if dir and dir ~= "" then
    return dir
  end
  return "."
end

function M.dirname(path)
  local norm = M.normalize_path(path)
  return norm:match("^(.*)/[^/]+$") or "."
end

function M.basename(path)
  local norm = M.normalize_path(path)
  return norm:match("([^/]+)$") or norm
end

function M.stem(path)
  local base = M.basename(path)
  return (base:gsub("%.[^%.]+$", ""))
end

function M.join_path(a, b)
  local left = M.normalize_path(a):gsub("/+$", "")
  local right = M.normalize_path(b):gsub("^/+", "")
  if left == "" then
    return right
  end
  return left .. "/" .. right
end

function M.file_exists(path)
  local f = io.open(path, "rb")
  if f then
    f:close()
    return true
  end
  return false
end

function M.ensure_dir(path)
  local norm = M.normalize_path(path)
  if norm == "" or norm == "." then
    return
  end
  if app.fs and app.fs.makeAllDirectories then
    pcall(function()
      app.fs.makeAllDirectories(path)
    end)
  end
end

function M.parse_bool(value, default)
  if value == nil or value == "" then
    return default
  end
  local s = tostring(value):lower()
  if s == "1" or s == "true" or s == "yes" or s == "on" then
    return true
  end
  if s == "0" or s == "false" or s == "no" or s == "off" then
    return false
  end
  return default
end

function M.load_palettes(base_dir)
  local candidates = {}
  if base_dir and base_dir ~= "" then
    table.insert(candidates, M.join_path(base_dir, "xianlu_palettes.lua"))
    table.insert(candidates, M.join_path(base_dir, "../xianlu_palettes.lua"))
    table.insert(candidates, M.join_path(base_dir, "../../art/palettes/xianlu_palettes.lua"))
    table.insert(candidates, M.join_path(base_dir, "../../../art/palettes/xianlu_palettes.lua"))
  end
  table.insert(candidates, "art/palettes/xianlu_palettes.lua")
  local appdata = os.getenv("APPDATA")
  if appdata and appdata ~= "" then
    table.insert(candidates, M.join_path(appdata, "Aseprite/scripts/Xianlu/xianlu_palettes.lua"))
  end

  for _, path in ipairs(candidates) do
    if M.file_exists(path) then
      local data = dofile(path)
      if type(data) == "table" and data.reference and data.portrait then
        return data, path
      end
    end
  end
  error("Could not locate xianlu_palettes.lua. Run scripts/aseprite_setup.ps1 or python scripts/aseprite_sync_palettes.py first.")
end

function M.get_palette_colors(palettes, mode)
  local m = (mode or "reference"):lower()
  if m == "portrait" or m == "portraits" or m == "64" then
    return palettes.portrait, "portrait"
  end
  return palettes.reference, "reference"
end

function M.build_palette(colors)
  local pal = Palette(#colors)
  for i = 1, #colors do
    local c = colors[i]
    -- Aseprite Palette indices are 0-based; Lua tables are 1-based.
    pal:setColor(i - 1, Color{ r = c.r, g = c.g, b = c.b, a = 255 })
  end
  return pal
end

-- Exact perceptual RGB distance used in crates/frontend/src/sprites.rs::quantize.
function M.nearest_slot(r, g, b, colors)
  local best_idx = 1
  local best_dist = math.huge
  for i = 1, #colors do
    local c = colors[i]
    local dr = c.r - r
    local dg = c.g - g
    local db = c.b - b
    local dist = 2 * dr * dr + 4 * dg * dg + 3 * db * db
    if dist < best_dist then
      best_dist = dist
      best_idx = i
      if dist == 0 then
        break
      end
    end
  end
  return best_idx, colors[best_idx]
end

function M.slot_rgba(colors, slot_zero_based)
  local c = colors[slot_zero_based + 1]
  if not c then
    error("Palette slot out of range: " .. tostring(slot_zero_based))
  end
  return pc.rgba(c.r, c.g, c.b, 255)
end

local function is_guide_layer(layer)
  local name = (layer.name or ""):lower()
  return name:sub(1, 6) == "sketch" or name:sub(1, 5) == "guide"
end

local function alpha_over(dst_px, src_r, src_g, src_b, src_a_norm)
  local da = pc.rgbaA(dst_px) / 255.0
  local out_a = src_a_norm + da * (1.0 - src_a_norm)
  if out_a <= 0.0 then
    return pc.rgba(0, 0, 0, 0)
  end
  local dr = pc.rgbaR(dst_px)
  local dg = pc.rgbaG(dst_px)
  local db = pc.rgbaB(dst_px)
  local out_r = math.floor((src_r * src_a_norm + dr * da * (1.0 - src_a_norm)) / out_a + 0.5)
  local out_g = math.floor((src_g * src_a_norm + dg * da * (1.0 - src_a_norm)) / out_a + 0.5)
  local out_b = math.floor((src_b * src_a_norm + db * da * (1.0 - src_a_norm)) / out_a + 0.5)
  local out_a_byte = math.floor(out_a * 255.0 + 0.5)
  if out_r > 255 then out_r = 255 elseif out_r < 0 then out_r = 0 end
  if out_g > 255 then out_g = 255 elseif out_g < 0 then out_g = 0 end
  if out_b > 255 then out_b = 255 elseif out_b < 0 then out_b = 0 end
  if out_a_byte > 255 then out_a_byte = 255 elseif out_a_byte < 0 then out_a_byte = 0 end
  return pc.rgba(out_r, out_g, out_b, out_a_byte)
end

local function image_pixel_to_rgba(img, px)
  local cm = img.colorMode
  if cm == ColorMode.RGB then
    return pc.rgbaR(px), pc.rgbaG(px), pc.rgbaB(px), pc.rgbaA(px)
  elseif cm == ColorMode.GRAY then
    local v = pc.grayaV(px)
    return v, v, v, pc.grayaA(px)
  elseif cm == ColorMode.INDEXED then
    local idx = px
    if idx == img.spec.transparentColor then
      return 0, 0, 0, 0
    end
    local col = img.spec.sprite and img.spec.sprite.palettes[1] and img.spec.sprite.palettes[1]:getColor(idx)
    if col then
      return col.red, col.green, col.blue, col.alpha
    end
    return 0, 0, 0, 0
  end
  return 0, 0, 0, 0
end

local function draw_cel_onto(dst, cel, spr_pal, transparent_idx, layer_opacity_norm)
  local src = cel.image
  if not src then
    return
  end
  local ox = cel.position.x
  local oy = cel.position.y
  local dw = dst.width
  local dh = dst.height
  local cm = src.colorMode
  local cel_opacity_norm = layer_opacity_norm * ((cel.opacity or 255) / 255.0)
  if cel_opacity_norm <= 0.0 then
    return
  end

  for y = 0, src.height - 1 do
    local dy = oy + y
    if dy >= 0 and dy < dh then
      for x = 0, src.width - 1 do
        local dx = ox + x
        if dx >= 0 and dx < dw then
          local spx = src:getPixel(x, y)
          local sr, sg, sb, sa = 0, 0, 0, 0
          if cm == ColorMode.RGB then
            sr = pc.rgbaR(spx)
            sg = pc.rgbaG(spx)
            sb = pc.rgbaB(spx)
            sa = pc.rgbaA(spx)
          elseif cm == ColorMode.GRAY then
            local v = pc.grayaV(spx)
            sr, sg, sb, sa = v, v, v, pc.grayaA(spx)
          elseif cm == ColorMode.INDEXED then
            if spx ~= transparent_idx and spr_pal and spx >= 0 and spx < #spr_pal then
              local col = spr_pal:getColor(spx)
              sr, sg, sb, sa = col.red, col.green, col.blue, col.alpha
            end
          end
          if sa > 0 then
            local a_norm = (sa / 255.0) * cel_opacity_norm
            if a_norm >= 0.999 then
              dst:drawPixel(dx, dy, pc.rgba(sr, sg, sb, 255))
            else
              local dpx = dst:getPixel(dx, dy)
              dst:drawPixel(dx, dy, alpha_over(dpx, sr, sg, sb, a_norm))
            end
          end
        end
      end
    end
  end
end

local function composite_layers_recursive(dst, layers, frame_num, skip_guides, spr_pal, transparent_idx, parent_opacity)
  for i = 1, #layers do
    local layer = layers[i]
    if layer.isVisible and (not skip_guides or not is_guide_layer(layer)) then
      local op = parent_opacity * ((layer.opacity or 255) / 255.0)
      if layer.isGroup then
        composite_layers_recursive(dst, layer.layers, frame_num, skip_guides, spr_pal, transparent_idx, op)
      else
        local cel = layer:cel(frame_num)
        if cel then
          draw_cel_onto(dst, cel, spr_pal, transparent_idx, op)
        end
      end
    end
  end
end

function M.composite_visible(spr, frame_num, skip_guides)
  if skip_guides == nil then
    skip_guides = true
  end
  local dst = Image(spr.width, spr.height, ColorMode.RGB)
  dst:clear(pc.rgba(0, 0, 0, 0))
  local pal = spr.palettes[1]
  local transparent_idx = spr.spec.transparentColor
  composite_layers_recursive(dst, spr.layers, frame_num or 1, skip_guides, pal, transparent_idx, 1.0)
  return dst
end

function M.snap_image(img, colors, alpha_cutoff)
  local cutoff = alpha_cutoff or 128
  local opaque_count = 0
  local changed_count = 0
  local w = img.width
  local h = img.height
  for y = 0, h - 1 do
    for x = 0, w - 1 do
      local px = img:getPixel(x, y)
      local a = pc.rgbaA(px)
      if a < cutoff then
        if a ~= 0 or pc.rgbaR(px) ~= 0 or pc.rgbaG(px) ~= 0 or pc.rgbaB(px) ~= 0 then
          changed_count = changed_count + 1
        end
        img:drawPixel(x, y, pc.rgba(0, 0, 0, 0))
      else
        opaque_count = opaque_count + 1
        local r = pc.rgbaR(px)
        local g = pc.rgbaG(px)
        local b = pc.rgbaB(px)
        local _, snapped = M.nearest_slot(r, g, b, colors)
        if r ~= snapped.r or g ~= snapped.g or b ~= snapped.b or a ~= 255 then
          changed_count = changed_count + 1
        end
        img:drawPixel(x, y, pc.rgba(snapped.r, snapped.g, snapped.b, 255))
      end
    end
  end
  return opaque_count, changed_count
end

function M.recolor_biome(img, ref_colors, biome_colors)
  local out = Image(img.width, img.height, ColorMode.RGB)
  out:clear(pc.rgba(0, 0, 0, 0))
  for y = 0, img.height - 1 do
    for x = 0, img.width - 1 do
      local px = img:getPixel(x, y)
      if pc.rgbaA(px) >= 128 then
        local slot = M.nearest_slot(pc.rgbaR(px), pc.rgbaG(px), pc.rgbaB(px), ref_colors)
        local c = biome_colors[slot]
        out:drawPixel(x, y, pc.rgba(c.r, c.g, c.b, 255))
      end
    end
  end
  return out
end

function M.add_outline_image(src_img, outline_color)
  local w = src_img.width
  local h = src_img.height
  local out = Image(w, h, ColorMode.RGB)
  out:clear(pc.rgba(0, 0, 0, 0))
  local out_px = pc.rgba(outline_color.r, outline_color.g, outline_color.b, 255)
  local function is_opaque(x, y)
    if x < 0 or y < 0 or x >= w or y >= h then
      return false
    end
    return pc.rgbaA(src_img:getPixel(x, y)) >= 128
  end
  for y = 0, h - 1 do
    for x = 0, w - 1 do
      if not is_opaque(x, y) then
        if is_opaque(x - 1, y) or is_opaque(x + 1, y) or is_opaque(x, y - 1) or is_opaque(x, y + 1) then
          out:drawPixel(x, y, out_px)
        end
      end
    end
  end
  return out
end

function M.find_layer(spr, name)
  local target = name:lower()
  for i = 1, #spr.layers do
    local layer = spr.layers[i]
    if (layer.name or ""):lower() == target then
      return layer
    end
  end
  return nil
end

function M.new_layered_sprite(w, h, colors, grid_size)
  local spr = Sprite(w, h, ColorMode.RGB)
  spr:setPalette(M.build_palette(colors))
  local g = grid_size or ((w <= 16 and h <= 16) and 8 or 16)
  spr.gridBounds = Rectangle(0, 0, g, g)

  local sketch = spr.layers[1]
  sketch.name = "Sketch (Hidden)"
  sketch.isVisible = false

  local layer_names = { "Outline", "Shadows", "Base", "Highlights", "Glow" }
  local layers_by_name = {}
  for _, lname in ipairs(layer_names) do
    local lyr = spr:newLayer()
    lyr.name = lname
    layers_by_name[lname] = lyr
  end
  app.activeLayer = layers_by_name["Base"]
  return spr, layers_by_name
end

function M.count_opaque(img)
  local n = 0
  for y = 0, img.height - 1 do
    for x = 0, img.width - 1 do
      if pc.rgbaA(img:getPixel(x, y)) >= 128 then
        n = n + 1
      end
    end
  end
  return n
end

-- Simple procedural pixel-art primitives for headless Lua sprite generators.
function M.plot(img, x, y, color_px)
  local ix = math.floor(x + 0.5)
  local iy = math.floor(y + 0.5)
  if ix >= 0 and iy >= 0 and ix < img.width and iy < img.height then
    img:drawPixel(ix, iy, color_px)
  end
end

function M.rect(img, x, y, w, h, color_px)
  for py = y, y + h - 1 do
    for px = x, x + w - 1 do
      M.plot(img, px, py, color_px)
    end
  end
end

function M.disc(img, cx, cy, rx, ry, color_px)
  local min_x = math.floor(cx - rx)
  local max_x = math.ceil(cx + rx)
  local min_y = math.floor(cy - ry)
  local max_y = math.ceil(cy + ry)
  local inv_rx2 = 1.0 / (rx * rx)
  local inv_ry2 = 1.0 / (ry * ry)
  for py = min_y, max_y do
    for px = min_x, max_x do
      local dx = px - cx
      local dy = py - cy
      if dx * dx * inv_rx2 + dy * dy * inv_ry2 <= 1.0 then
        M.plot(img, px, py, color_px)
      end
    end
  end
end

function M.line(img, x0, y0, x1, y1, color_px)
  local dx = x1 - x0
  local dy = y1 - y0
  local steps = math.max(math.abs(dx), math.abs(dy))
  if steps == 0 then
    M.plot(img, x0, y0, color_px)
    return
  end
  for i = 0, steps do
    local t = i / steps
    M.plot(img, x0 + dx * t, y0 + dy * t, color_px)
  end
end

return M
