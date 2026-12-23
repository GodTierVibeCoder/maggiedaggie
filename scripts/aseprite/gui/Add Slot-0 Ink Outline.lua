-- Interactive Aseprite script: adds a crisp 4-neighbor Slot-0 (#0b0a12) ink outline layer.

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
    app.alert("Open a sprite before adding an outline.")
  end
  return
end

local frame_num = (app.frame and app.frame.frameNumber) or 1
local slot0 = palettes.reference[1]
local merged = lib.composite_visible(spr, frame_num, true)
local outline_img = lib.add_outline_image(merged, slot0)
local outline_px = lib.count_opaque(outline_img)

app.transaction("Add Slot-0 Ink Outline", function()
  local outline_layer = lib.find_layer(spr, "Outline")
  if not outline_layer then
    outline_layer = spr:newLayer()
    outline_layer.name = "Outline"
    local base_layer = lib.find_layer(spr, "Base")
    if base_layer and base_layer.stackIndex then
      outline_layer.stackIndex = math.max(1, base_layer.stackIndex - 1)
    else
      outline_layer.stackIndex = 1
    end
  end

  local cel = outline_layer:cel(frame_num)
  if cel then
    cel.image = outline_img
    cel.position = Point(0, 0)
  else
    spr:newCel(outline_layer, frame_num, outline_img, Point(0, 0))
  end
end)

app.refresh()
if app.isUIAvailable then
  app.alert{
    title = "Outline Added",
    text = string.format("Added %d Slot-0 (#0b0a12) outline pixel(s) on layer 'Outline'.", outline_px),
  }
end
