-- Interactive Aseprite script: opens a non-destructive biome palette preview tab.

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local base_dir = this_dir()
local lib = dofile(base_dir .. "/xianlu_lib.lua")
local palettes = lib.load_palettes(base_dir)

local spr = app.sprite
if not spr then
  if app.isUIAvailable then
    app.alert("Open a sprite before previewing a biome palette.")
  end
  return
end

local biomes = palettes.biomes or {}
if #biomes == 0 then
  if app.isUIAvailable then
    app.alert("No biomes found in xianlu_palettes.lua.")
  end
  return
end

local options = {}
local by_label = {}
for _, b in ipairs(biomes) do
  local label = b.name .. " (" .. b.id .. ")"
  table.insert(options, label)
  by_label[label] = b
end

local dlg = Dialog("Preview Biome Palette")
dlg:combobox{
  id = "biome",
  label = "Biome:",
  option = options[1],
  options = options,
}
dlg:button{ id = "ok", text = "Open Preview", focus = true }
dlg:button{ id = "cancel", text = "Cancel" }
dlg:show()

local data = dlg.data
if not data.ok then
  return
end

local chosen = by_label[data.biome] or biomes[1]
local frame_num = (app.frame and app.frame.frameNumber) or 1
local merged = lib.composite_visible(spr, frame_num, true)
local recolored = lib.recolor_biome(merged, palettes.reference, chosen.colors)

local preview_spr = Sprite(spr.width, spr.height, ColorMode.RGB)
preview_spr:setPalette(lib.build_palette(chosen.colors))
preview_spr.filename = lib.stem(spr.filename or "sprite") .. "_preview_" .. chosen.id .. ".aseprite"
local cel = preview_spr.layers[1]:cel(1)
if cel then
  cel.image = recolored
  cel.position = Point(0, 0)
else
  preview_spr:newCel(preview_spr.layers[1], 1, recolored, Point(0, 0))
end
app.activeSprite = preview_spr
app.refresh()
