-- Interactive Aseprite script: snaps active cel or all visible cels to Xianlu's 32-color palette.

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
    app.alert("Open a sprite before snapping to the Xianlu 32-color palette.")
  end
  return
end

local dlg = Dialog("Snap to Xianlu 32-Color Palette")
dlg:radio{ id = "scope_active", text = "Active cel only", selected = true }
dlg:radio{ id = "scope_visible", text = "All visible cels on current frame", selected = false }
dlg:button{ id = "ok", text = "Snap Colors", focus = true }
dlg:button{ id = "cancel", text = "Cancel" }
dlg:show()

local data = dlg.data
if not data.ok then
  return
end

local ref_colors = palettes.reference
local total_changed = 0
local total_cels = 0

local function snap_cel(cel)
  if not cel or not cel.image then
    return
  end
  local src = cel.image
  local img = src
  if src.colorMode ~= ColorMode.RGB then
    local rgb = Image(src.width, src.height, ColorMode.RGB)
    rgb:clear(app.pixelColor.rgba(0, 0, 0, 0))
    rgb:drawImage(src, Point(0, 0))
    img = rgb
  else
    img = src:clone()
  end
  local _, changed = lib.snap_image(img, ref_colors, 128)
  cel.image = img
  total_changed = total_changed + changed
  total_cels = total_cels + 1
end

local function collect_visible_cels(layers, frame_num, out_list)
  for i = 1, #layers do
    local layer = layers[i]
    if layer.isVisible then
      if layer.isGroup then
        collect_visible_cels(layer.layers, frame_num, out_list)
      else
        local cel = layer:cel(frame_num)
        if cel then
          table.insert(out_list, cel)
        end
      end
    end
  end
end

app.transaction("Snap to Xianlu 32-Color Palette", function()
  spr:setPalette(lib.build_palette(ref_colors))
  if data.scope_visible then
    local frame_num = (app.frame and app.frame.frameNumber) or 1
    local cels = {}
    collect_visible_cels(spr.layers, frame_num, cels)
    for _, cel in ipairs(cels) do
      snap_cel(cel)
    end
  else
    snap_cel(app.activeCel)
  end
end)

app.refresh()
if app.isUIAvailable then
  app.alert{
    title = "Palette Snap Complete",
    text = string.format("Snapped %d pixel(s) across %d cel(s) to Xianlu 32 Reference.", total_changed, total_cels),
  }
end
