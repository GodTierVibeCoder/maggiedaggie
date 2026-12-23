-- Headless CLI importer: converts an existing PNG into a layered Xianlu .aseprite file.
-- Usage (note: --script-param must precede --script in Aseprite CLI):
--   Aseprite.exe -b \
--     --script-param in=mods/core/sprites/foo.png \
--     --script-param out=art/aseprite/foo.aseprite \
--     [--script-param mode=reference|portrait] \
--     [--script-param split_outline=true|false] \
--     --script scripts/aseprite/cli/import_png_to_aseprite.lua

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
  error("import_png_to_aseprite.lua: missing required --script-param in=<path>")
end
if not out_path or out_path == "" then
  error("import_png_to_aseprite.lua: missing required --script-param out=<path>")
end

local colors, resolved_mode = lib.get_palette_colors(palettes, app.params["mode"] or "reference")
local split_outline = lib.parse_bool(app.params["split_outline"], true)

local src_spr = app.open(in_path)
if not src_spr then
  error("import_png_to_aseprite.lua: failed to open input image: " .. tostring(in_path))
end

local w = src_spr.width
local h = src_spr.height
local merged = lib.composite_visible(src_spr, 1, false)
src_spr:close()

local opaque_count, changed_count = lib.snap_image(merged, colors, 128)
local grid_size = (w <= 16 and h <= 16) and 8 or 16
local dst_spr, layers = lib.new_layered_sprite(w, h, colors, grid_size)

if split_outline then
  local pc = app.pixelColor
  local slot0 = colors[1]
  local outline_img = Image(w, h, ColorMode.RGB)
  local base_img = Image(w, h, ColorMode.RGB)
  outline_img:clear(pc.rgba(0, 0, 0, 0))
  base_img:clear(pc.rgba(0, 0, 0, 0))

  for y = 0, h - 1 do
    for x = 0, w - 1 do
      local px = merged:getPixel(x, y)
      if pc.rgbaA(px) >= 128 then
        if pc.rgbaR(px) == slot0.r and pc.rgbaG(px) == slot0.g and pc.rgbaB(px) == slot0.b then
          outline_img:drawPixel(x, y, px)
        else
          base_img:drawPixel(x, y, px)
        end
      end
    end
  end
  dst_spr:newCel(layers["Outline"], 1, outline_img, Point(0, 0))
  dst_spr:newCel(layers["Base"], 1, base_img, Point(0, 0))
else
  dst_spr:newCel(layers["Base"], 1, merged, Point(0, 0))
end

lib.ensure_dir(lib.dirname(out_path))
dst_spr:saveAs(out_path)
dst_spr:close()

print(string.format(
  "IMPORTED %s -> %s (%dx%d, mode=%s, split_outline=%s, opaque=%d, snapped_px=%d)",
  lib.normalize_path(in_path),
  lib.normalize_path(out_path),
  w,
  h,
  resolved_mode,
  tostring(split_outline),
  opaque_count,
  changed_count
))
