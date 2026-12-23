-- Headless CLI quantizer: converts any external RGB PNG into crisp Xianlu palette pixel art.
-- Usage (note: --script-param must precede --script in Aseprite CLI):
--   Aseprite.exe -b \
--     --script-param in=concept.png \
--     --script-param out=result.aseprite|result.png \
--     [--script-param width=48] [--script-param height=48] \
--     [--script-param mode=reference|portrait] \
--     [--script-param outline=false|true] \
--     --script scripts/aseprite/cli/quantize_to_xianlu.lua

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local base_dir = this_dir()
local lib = dofile(base_dir .. "/../xianlu_lib.lua")
local palettes = lib.load_palettes(base_dir)

local in_path = app.params["in"]
local out_path = app.params["out"]
if not in_path or in_path == "" then
  error("quantize_to_xianlu.lua: missing required --script-param in=<path>")
end
if not out_path or out_path == "" then
  error("quantize_to_xianlu.lua: missing required --script-param out=<path>")
end

local colors, resolved_mode = lib.get_palette_colors(palettes, app.params["mode"] or "reference")
local target_w = tonumber(app.params["width"] or "")
local target_h = tonumber(app.params["height"] or "")
local add_outline = lib.parse_bool(app.params["outline"], false)

local src_spr = app.open(in_path)
if not src_spr then
  error("quantize_to_xianlu.lua: failed to open input image: " .. tostring(in_path))
end

if target_w and target_h and target_w > 0 and target_h > 0 then
  src_spr:resize(target_w, target_h)
elseif target_w and target_w > 0 then
  local aspect_h = math.max(1, math.floor(src_spr.height * (target_w / src_spr.width) + 0.5))
  src_spr:resize(target_w, aspect_h)
elseif target_h and target_h > 0 then
  local aspect_w = math.max(1, math.floor(src_spr.width * (target_h / src_spr.height) + 0.5))
  src_spr:resize(aspect_w, target_h)
end

local w = src_spr.width
local h = src_spr.height
local img = lib.composite_visible(src_spr, 1, false)
src_spr:close()

local opaque_count, changed_count = lib.snap_image(img, colors, 128)
local outline_img = add_outline and lib.add_outline_image(img, colors[1]) or nil

lib.ensure_dir(lib.dirname(out_path))
local ext = (lib.normalize_path(out_path):match("%.([^%.]+)$") or ""):lower()

if ext == "png" then
  local out_img = Image(w, h, ColorMode.RGB)
  out_img:clear(app.pixelColor.rgba(0, 0, 0, 0))
  if outline_img then
    out_img:drawImage(outline_img, Point(0, 0))
  end
  out_img:drawImage(img, Point(0, 0))

  local out_spr = Sprite(w, h, ColorMode.RGB)
  out_spr:setPalette(lib.build_palette(colors))
  local cel = out_spr.layers[1]:cel(1)
  if cel then
    cel.image = out_img
    cel.position = Point(0, 0)
  else
    out_spr:newCel(out_spr.layers[1], 1, out_img, Point(0, 0))
  end
  out_spr:saveAs(out_path)
  out_spr:close()
else
  local grid_size = (w <= 16 and h <= 16) and 8 or 16
  local dst_spr, layers = lib.new_layered_sprite(w, h, colors, grid_size)
  if outline_img then
    dst_spr:newCel(layers["Outline"], 1, outline_img, Point(0, 0))
  end
  dst_spr:newCel(layers["Base"], 1, img, Point(0, 0))
  dst_spr:saveAs(out_path)
  dst_spr:close()
end

print(string.format(
  "QUANTIZED %s -> %s (%dx%d, mode=%s, outline=%s, opaque=%d, snapped_px=%d)",
  lib.normalize_path(in_path),
  lib.normalize_path(out_path),
  w,
  h,
  resolved_mode,
  tostring(add_outline),
  opaque_count,
  changed_count
))
