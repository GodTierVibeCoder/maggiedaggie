-- Headless CLI exporter for Xianlu sprites (.aseprite -> .png).
-- Usage (note: --script-param must precede --script in Aseprite CLI):
--   Aseprite.exe -b input.aseprite \
--     --script-param out=mods/core/sprites/foo.png \
--     [--script-param mode=reference|portrait] \
--     [--script-param frame=1] \
--     [--script-param snap=true|false] \
--     [--script-param require_transparent_corner=true|false] \
--     [--script-param sheet=true|false] \
--     --script scripts/aseprite/cli/export_sprite.lua

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local base_dir = this_dir()
local lib = dofile(base_dir .. "/../xianlu_lib.lua")
local palettes = lib.load_palettes(base_dir)

local spr = app.sprite
if not spr then
  error("export_sprite.lua: no input sprite opened.")
end

local out_path = app.params["out"]
if not out_path or out_path == "" then
  error("export_sprite.lua: missing required --script-param out=<path>")
end

local colors, resolved_mode = lib.get_palette_colors(palettes, app.params["mode"] or "reference")
local do_snap = lib.parse_bool(app.params["snap"], true)
local req_trans_corner = lib.parse_bool(app.params["require_transparent_corner"], false)
local as_sheet = lib.parse_bool(app.params["sheet"], false)
local frame_num = tonumber(app.params["frame"] or "1") or 1

if not as_sheet and (frame_num < 1 or frame_num > #spr.frames) then
  error("export_sprite.lua: frame out of range: " .. tostring(frame_num) .. " (1.." .. tostring(#spr.frames) .. ")")
end

local out_w = as_sheet and (spr.width * #spr.frames) or spr.width
local out_h = spr.height
local out_img = Image(out_w, out_h, ColorMode.RGB)
out_img:clear(app.pixelColor.rgba(0, 0, 0, 0))

if as_sheet then
  for f = 1, #spr.frames do
    local frame_img = lib.composite_visible(spr, f, true)
    if do_snap then
      lib.snap_image(frame_img, colors, 128)
    end
    out_img:drawImage(frame_img, Point((f - 1) * spr.width, 0))
  end
else
  local frame_img = lib.composite_visible(spr, frame_num, true)
  if do_snap then
    lib.snap_image(frame_img, colors, 128)
  end
  out_img = frame_img
end

local opaque_count = lib.count_opaque(out_img)
if opaque_count == 0 then
  error("export_sprite.lua: exported image is completely transparent: " .. tostring(out_path))
end

if req_trans_corner then
  local corner_a = app.pixelColor.rgbaA(out_img:getPixel(0, 0))
  if corner_a ~= 0 then
    error("export_sprite.lua: top-left pixel (0,0) must be transparent, got alpha=" .. tostring(corner_a))
  end
end

lib.ensure_dir(lib.dirname(out_path))

local out_spr = Sprite(out_w, out_h, ColorMode.RGB)
out_spr:setPalette(lib.build_palette(colors))
local cel = out_spr.layers[1]:cel(1)
if cel then
  cel.image = out_img
  cel.position = Point(0, 0)
else
  out_spr:newCel(out_spr.layers[1], 1, out_img, Point(0, 0))
end
local ok_save, save_err = pcall(function()
  out_spr:saveAs(out_path)
end)
out_spr:close()
if not ok_save then
  error("export_sprite.lua: saveAs failed for " .. tostring(out_path) .. ": " .. tostring(save_err))
end

print(string.format(
  "EXPORTED %s (%dx%d, mode=%s, snap=%s, sheet=%s, opaque=%d)",
  lib.normalize_path(out_path),
  out_w,
  out_h,
  resolved_mode,
  tostring(do_snap),
  tostring(as_sheet),
  opaque_count
))
