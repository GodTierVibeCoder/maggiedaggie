-- Interactive Aseprite script: creates a new layered sprite with Xianlu palette and grid.

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local base_dir = this_dir()
local lib = dofile(base_dir .. "/xianlu_lib.lua")
local palettes = lib.load_palettes(base_dir)

local presets = {
  ["48x48 Item / Entity"] = { w = 48, h = 48, grid = 16, mode = "reference" },
  ["16x16 Tile"] = { w = 16, h = 16, grid = 8, mode = "reference" },
  ["96x96 Boss"] = { w = 96, h = 96, grid = 16, mode = "reference" },
  ["96x96 Portrait Part"] = { w = 96, h = 96, grid = 16, mode = "portrait" },
}

local dlg = Dialog("New Xianlu Sprite")
dlg:combobox{
  id = "preset",
  label = "Size Preset:",
  option = "48x48 Item / Entity",
  options = {
    "48x48 Item / Entity",
    "16x16 Tile",
    "96x96 Boss",
    "96x96 Portrait Part",
  },
}
dlg:combobox{
  id = "palette",
  label = "Palette:",
  option = "32-Color Reference",
  options = {
    "32-Color Reference",
    "64-Color Portrait",
  },
}
dlg:entry{
  id = "name",
  label = "Sprite Name:",
  text = "",
}
dlg:button{ id = "ok", text = "Create", focus = true }
dlg:button{ id = "cancel", text = "Cancel" }
dlg:show()

local data = dlg.data
if not data.ok then
  return
end

local preset = presets[data.preset] or presets["48x48 Item / Entity"]
local mode = (data.palette == "64-Color Portrait") and "portrait" or "reference"
if data.preset == "96x96 Portrait Part" and data.palette == "32-Color Reference" then
  mode = "portrait"
end
local colors = lib.get_palette_colors(palettes, mode)
local spr = lib.new_layered_sprite(preset.w, preset.h, colors, preset.grid)

local clean_name = (data.name or ""):gsub("^%s+", ""):gsub("%s+$", "")
if clean_name ~= "" then
  clean_name = clean_name:gsub("%.aseprite$", ""):gsub("%.png$", "")
  spr.filename = clean_name .. ".aseprite"
end
app.refresh()
