-- Phase 17: 15 pure handcrafted 48x48 transparent Equipment, Mutation & Prosthetic overlays
-- fitted precisely to Xianlu's V2 lean 3/4 humanoid anatomy (cx=23, hy0=7).
-- Zero AI generation. Exported directly to mods/core/sprites/overlay_*.png.

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local K = dofile(this_dir() .. "/draw_kit.lua")
local out_dir = K.lib.join_path(K.palettes.repo_root, "mods/core/sprites")

local function save_ov(ctx, name, opts)
  local flat = Image(ctx.w, ctx.h, ColorMode.RGB)
  flat:clear(K.pc.rgba(0, 0, 0, 0))
  if opts and opts.outline then
    local ol = K.lib.add_outline_image(ctx.img, K.ref[1])
    flat:drawImage(ol, Point(0, 0))
  end
  flat:drawImage(ctx.img, Point(0, 0))
  flat:drawImage(ctx.glow, Point(0, 0))
  K.lib.snap_image(flat, K.ref, 128)
  local p = K.lib.join_path(out_dir, "overlay_" .. name .. ".png")
  local spr = Sprite(ctx.w, ctx.h, ColorMode.RGB)
  local cel = spr.layers[1]:cel(1)
  if cel then cel.image = flat; cel.position = Point(0, 0) else spr:newCel(spr.layers[1], 1, flat, Point(0, 0)) end
  spr:saveAs(p)
  spr:close()
  print("OVERLAY: " .. p)
end

-- === 5 Weapon Overlays (hand-anchored to right hand x=31..33, y=25..26; wide-sleeve 32..34, 27..28) ===
do
  local c = K.new(48, 48)
  K.line(c, 30, 29, 33, 25, 25); K.px(c, 30, 29, 29)
  K.line(c, 34, 24, 43, 10, 14)
  K.line(c, 35, 24, 44, 10, 31)
  K.line(c, 36, 23, 44, 10, 30, true); K.px(c, 44, 9, 31, true)
  K.line(c, 31, 23, 36, 27, 29); K.px(c, 36, 27, 28)
  save_ov(c, "eq_jian", { outline = true })
end

do
  local c = K.new(48, 48)
  K.line(c, 30, 29, 33, 25, 25); K.px(c, 30, 29, 29)
  K.fill_poly(c, { { 33, 24 }, { 41, 11 }, { 45, 14 }, { 36, 26 } }, 14)
  K.line(c, 36, 26, 45, 14, 31); K.line(c, 41, 11, 45, 14, 31)
  K.line(c, 34, 23, 41, 13, 15)
  K.line(c, 31, 23, 36, 26, 29); K.px(c, 36, 26, 28)
  save_ov(c, "eq_dao", { outline = true })
end

do
  local c = K.new(48, 48)
  K.line(c, 33, 9, 33, 43, 11); K.line(c, 34, 9, 34, 43, 9)
  K.line(c, 33, 42, 34, 42, 14); K.line(c, 33, 43, 34, 43, 14)
  K.fill_poly(c, { { 33, 2 }, { 36, 9 }, { 31, 9 } }, 15)
  K.line(c, 33, 3, 33, 8, 31)
  K.line(c, 32, 9, 35, 9, 29)
  K.line(c, 32, 10, 30, 14, 26); K.line(c, 35, 10, 36, 13, 25)
  save_ov(c, "eq_spear", { outline = true })
end

do
  local c = K.new(48, 48)
  K.line(c, 33, 10, 33, 43, 28); K.line(c, 34, 10, 34, 43, 24)
  K.line(c, 33, 15, 34, 15, 29); K.line(c, 33, 38, 34, 38, 29)
  K.ellipse(c, 33.5, 7, 3.0, 3.0, 29); K.px(c, 32.5, 6, 31)
  K.ellipse(c, 33.5, 7, 1.3, 1.3, 30, true)
  save_ov(c, "eq_staff", { outline = true })
end

do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 32, 26 }, { 40, 17 }, { 45, 24 }, { 37, 30 } }, 31)
  K.line(c, 32, 26, 40, 17, 29); K.line(c, 40, 17, 45, 24, 26)
  K.line(c, 34, 25, 41, 20, 18); K.line(c, 35, 27, 42, 23, 18)
  K.px(c, 32, 26, 28)
  save_ov(c, "eq_fan", { outline = true })
end

-- === 4 Headgear Overlays (fitted to lean V2 head cx=23, hy0=7) ===
do
  local c = K.new(48, 48)
  for y = 3, 11 do
    local t = (y - 3) / 8.0
    local half = 1.5 + t * 13.0
    for x = math.floor(23 - half), math.ceil(23 + half) do
      local nx = (x - 23) / math.max(half, 1)
      local col = (y == 11) and 8 or ((nx < -0.25 and y < 9) and 29 or (nx > 0.35 and 10 or 28))
      K.px(c, x, y, col)
    end
  end
  K.px(c, 23, 3, 31)
  save_ov(c, "hat_douli")
end

do
  local c = K.new(48, 48)
  K.rect_bevel(c, 18, 3, 11, 4, 31, 29, 24)
  K.line(c, 15, 5, 31, 5, 29); K.px(c, 23, 4, 30, true)
  K.px(c, 15, 5, 31); K.px(c, 31, 5, 31)
  save_ov(c, "hat_crown")
end

do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 16, 12 }, { 18, 4 }, { 23, 3 }, { 29, 5 }, { 30, 12 }, { 27, 9 }, { 23, 7 }, { 19, 9 } }, 2)
  K.line(c, 18, 4, 23, 3, 5)
  K.rect(c, 16, 9, 2, 7, 2); K.rect(c, 28, 9, 2, 7, 1)
  save_ov(c, "hat_hood")
end

do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 19, 10 }, { 27, 10 }, { 28, 14 }, { 25, 17 }, { 21, 17 }, { 18, 14 } }, 31)
  K.line(c, 20, 12, 21, 12, 1); K.line(c, 25, 12, 26, 12, 1)
  K.px(c, 23, 11, 26); K.line(c, 21, 16, 25, 16, 14)
  save_ov(c, "hat_mask")
end

-- === 2 Cloak Overlays (shoulder drape & side trim so torso details stay visible) ===
do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 14, 18 }, { 18, 18 }, { 13, 38 }, { 9, 36 } }, 25)
  K.line(c, 14, 18, 9, 36, 27)
  K.fill_poly(c, { { 29, 18 }, { 33, 18 }, { 37, 36 }, { 33, 38 } }, 24)
  K.line(c, 14, 18, 33, 18, 29)
  save_ov(c, "cloak_crimson")
end

do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 14, 18 }, { 18, 18 }, { 13, 38 }, { 9, 36 } }, 18)
  K.line(c, 14, 18, 9, 36, 21)
  K.fill_poly(c, { { 29, 18 }, { 33, 18 }, { 37, 36 }, { 33, 38 } }, 17)
  K.line(c, 14, 18, 33, 18, 22)
  save_ov(c, "cloak_jade")
end

-- === 4 Mutation & Prosthetic Overlays ===
do
  local c = K.new(48, 48)
  for a = 190, 350, 8 do
    local rad = math.rad(a)
    local hx = 23 + math.cos(rad) * 12.0
    local hy = 13 + math.sin(rad) * 11.5
    K.px(c, hx, hy, (a % 24 == 0) and 31 or 29, true)
  end
  K.star_mote(c, 23, 2, false, 31, 30)
  save_ov(c, "mut_qi_halo")
end

do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 19, 8 }, { 15, 2 }, { 18, 3 }, { 21, 7 } }, 26)
  K.px(c, 15, 2, 29)
  K.fill_poly(c, { { 27, 8 }, { 31, 2 }, { 28, 3 }, { 25, 7 } }, 25)
  K.px(c, 31, 2, 29)
  save_ov(c, "mut_demon_horns")
end

do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 11, 25 }, { 14, 24 }, { 15, 29 }, { 11, 30 } }, 30, true)
  K.px(c, 12, 25, 31, true)
  K.fill_poly(c, { { 31, 25 }, { 35, 24 }, { 34, 29 }, { 30, 29 } }, 30, true)
  K.px(c, 33, 25, 31, true)
  save_ov(c, "mut_crystal_arms")
end

do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 12, 24 }, { 16, 24 }, { 15, 30 }, { 11, 29 } }, 28)
  K.line(c, 12, 24, 15, 24, 29); K.px(c, 13, 27, 30, true)
  K.line(c, 11, 29, 14, 29, 18)
  save_ov(c, "prosthetic_bronze")
end

print("PHASE17_OVERLAYS_DONE: 15 overlays exported.")
