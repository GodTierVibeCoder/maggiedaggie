-- Headless CLI generator for layered Xianlu .aseprite template files.
-- Usage (note: --script-param must precede --script in Aseprite CLI):
--   Aseprite.exe -b \
--     --script-param out=art/aseprite/_template_48x48.aseprite \
--     [--script-param width=48] [--script-param height=48] [--script-param mode=reference|portrait] \
--     --script scripts/aseprite/cli/create_template.lua

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local base_dir = this_dir()
local lib = dofile(base_dir .. "/../xianlu_lib.lua")
local palettes = lib.load_palettes(base_dir)

local out_path = app.params["out"]
if not out_path or out_path == "" then
  error("create_template.lua: missing required --script-param out=<path>")
end

local width = tonumber(app.params["width"] or "48") or 48
local height = tonumber(app.params["height"] or "48") or 48
local colors, resolved_mode = lib.get_palette_colors(palettes, app.params["mode"] or "reference")
local grid_size = (width <= 16 and height <= 16) and 8 or 16

lib.ensure_dir(lib.dirname(out_path))
local spr = lib.new_layered_sprite(width, height, colors, grid_size)
spr:saveAs(out_path)
spr:close()

print(string.format(
  "CREATED TEMPLATE %s (%dx%d, mode=%s, grid=%d)",
  lib.normalize_path(out_path),
  width,
  height,
  resolved_mode,
  grid_size
))
