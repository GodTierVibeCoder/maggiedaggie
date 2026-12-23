-- Interactive Aseprite script: exports the active sprite directly into Xianlu.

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
    app.alert("Open a sprite before exporting to Xianlu.")
  end
  return
end

local default_name = lib.stem(spr.filename or "untitled_sprite")
if default_name == "" then
  default_name = "untitled_sprite"
end

local dlg = Dialog("Export to Xianlu Game")
dlg:entry{
  id = "name",
  label = "Sprite Name:",
  text = default_name,
}
dlg:combobox{
  id = "target",
  label = "Export Target:",
  option = "Game Sprite -> mods/core/sprites/<name>.png",
  options = {
    "Game Sprite -> mods/core/sprites/<name>.png",
    "Portrait Part -> mods/core/portraits/<name>.png",
  },
}
dlg:check{
  id = "snap",
  text = "Snap to exact Xianlu palette",
  selected = true,
}
dlg:check{
  id = "save_ase",
  text = "Save editable .aseprite copy in art/aseprite/",
  selected = true,
}
dlg:button{ id = "ok", text = "Export", focus = true }
dlg:button{ id = "cancel", text = "Cancel" }
dlg:show()

local data = dlg.data
if not data.ok then
  return
end

local name = (data.name or ""):gsub("^%s+", ""):gsub("%s+$", "")
name = name:gsub("%.png$", ""):gsub("%.aseprite$", "")
if name == "" then
  if app.isUIAvailable then
    app.alert("Sprite name cannot be empty.")
  end
  return
end

local repo_root = palettes.repo_root
if not repo_root or repo_root == "" then
  if app.isUIAvailable then
    app.alert("repo_root missing from xianlu_palettes.lua. Re-run scripts/aseprite_sync_palettes.py.")
  end
  return
end

local is_portrait = data.target:find("portraits", 1, true) ~= nil
local mode = is_portrait and "portrait" or "reference"
local colors = lib.get_palette_colors(palettes, mode)
local out_rel = is_portrait and ("mods/core/portraits/" .. name .. ".png") or ("mods/core/sprites/" .. name .. ".png")
local out_png = lib.join_path(repo_root, out_rel)
local ase_path = lib.join_path(repo_root, "art/aseprite/" .. name .. ".aseprite")

local frame_num = (app.frame and app.frame.frameNumber) or 1
local merged = lib.composite_visible(spr, frame_num, true)
if data.snap then
  lib.snap_image(merged, colors, 128)
end

if lib.count_opaque(merged) == 0 then
  if app.isUIAvailable then
    app.alert("Nothing visible to export (all pixels are transparent).")
  end
  return
end

lib.ensure_dir(lib.dirname(out_png))
local tmp = Sprite(spr.width, spr.height, ColorMode.RGB)
tmp:setPalette(lib.build_palette(colors))
local cel = tmp.layers[1]:cel(1)
if cel then
  cel.image = merged
  cel.position = Point(0, 0)
else
  tmp:newCel(tmp.layers[1], 1, merged, Point(0, 0))
end
tmp:saveAs(out_png)
tmp:close()

if data.save_ase then
  lib.ensure_dir(lib.dirname(ase_path))
  spr:saveCopyAs(ase_path)
end

if app.isUIAvailable then
  local msg = "Exported PNG:\n" .. out_png
  if data.save_ase then
    msg = msg .. "\n\nSaved editable copy:\n" .. ase_path
  end
  app.alert{ title = "Xianlu Export Complete", text = msg }
end
