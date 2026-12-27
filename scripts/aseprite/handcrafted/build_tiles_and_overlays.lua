-- Generates ALL 58 remaining handcrafted tile, prop & humanoid overlay sprites (48x48).
-- ZERO AI image generation.
-- Full-bleed seamless floor/wall/arch tiles use `no_outline=true`.
-- Overlays align strictly to `draw_kit.lua` humanoid rig (head y=7..20, torso y=20..30, hands y=29..33).

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local K = dofile(this_dir() .. "/draw_kit.lua")

-- Seamless low-noise stone/earth/plank floor builder
local function make_floor(name, base, seam, hi, speckle, style, seed)
  local c = K.new(48, 48)
  for y = 0, 47 do
    for x = 0, 47 do
      local r = K.hash2(x, y, seed)
      local col = base
      if r < 0.06 then col = speckle
      elseif r > 0.94 then col = hi end
      K.px(c, x, y, col)
    end
  end
  if style == "flagstone" then
    for row = 0, 2 do
      local y = row * 16
      local off = (row % 2) * 12
      K.line(c, 0, y, 47, y, seam)
      K.line(c, 0, y + 1, 47, y + 1, hi)
      for col = -1, 2 do
        local x = (col * 24 + off) % 48
        K.line(c, x, y, x, y + 15, seam)
      end
    end
  elseif style == "wood" then
    for y = 0, 47, 8 do
      K.line(c, 0, y, 47, y, seam)
      K.line(c, 0, y + 1, 47, y + 1, hi)
      local jx = ((y / 8) * 17 + 9) % 48
      K.line(c, jx, y, jx, y + 7, seam)
    end
  elseif style == "cave" then
    for _, p in ipairs({ { 11, 14 }, { 32, 10 }, { 22, 28 }, { 39, 36 }, { 8, 40 } }) do
      K.ellipse(c, p[1], p[2], 3.5, 2.0, seam)
      K.px(c, p[1] - 1, p[2] - 1, hi)
    end
  elseif style == "rune" then
    K.rect_bevel(c, 1, 1, 46, 46, hi, base, seam)
    -- Subtle inlaid Chinese corner fret brackets & tiny center diamond medallion
    for _, cr in ipairs({ { 5, 5, 1, 1 }, { 42, 5, -1, 1 }, { 5, 42, 1, -1 }, { 42, 42, -1, -1 } }) do
      K.line(c, cr[1], cr[2], cr[1] + cr[3] * 6, cr[2], seam)
      K.line(c, cr[1], cr[2], cr[1], cr[2] + cr[4] * 6, seam)
    end
    K.line(c, 24, 18, 30, 24, seam); K.line(c, 30, 24, 24, 30, seam)
    K.line(c, 24, 30, 18, 24, seam); K.line(c, 18, 24, 24, 18, hi)
    K.px(c, 24, 24, speckle)
  elseif style == "earth" then
    for _, p in ipairs({ { 7, 9 }, { 19, 17 }, { 35, 11 }, { 12, 31 }, { 29, 38 }, { 42, 26 } }) do
      K.px(c, p[1], p[2], hi); K.px(c, p[1] + 1, p[2] + 1, seam)
    end
  end
  K.save_sprite(c, name, { no_outline = true })
end

-- Crisp top-down 3/4 wall builder (top cornice ridge + shaded vertical masonry face)
local function make_wall(name, top_hi, top_mid, face_hi, face_mid, face_shd, trim, style, seed)
  local c = K.new(48, 48)
  -- Top cap (y=0..15)
  K.rect(c, 0, 0, 48, 16, top_mid)
  K.line(c, 0, 0, 47, 0, top_hi)
  K.line(c, 0, 14, 47, 14, top_hi)
  K.line(c, 0, 15, 47, 15, trim)
  -- Vertical wall face (y=16..47)
  K.rect(c, 0, 16, 48, 32, face_mid)
  for y = 16, 47 do
    for x = 0, 47 do
      local r = K.hash2(x, y, seed)
      if r < 0.08 then K.px(c, x, y, face_shd)
      elseif r > 0.93 then K.px(c, x, y, face_hi) end
    end
  end
  if style == "brick" then
    for row = 0, 3 do
      local y = 16 + row * 8
      local off = (row % 2) * 8
      K.line(c, 0, y, 47, y, face_shd)
      for bx = -8, 47, 16 do
        local x = bx + off
        if x >= 0 and x < 48 then K.line(c, x, y, x, y + 7, face_shd) end
      end
    end
  elseif style == "cliff" then
    for _, cx in ipairs({ 8, 22, 37 }) do
      K.line(c, cx, 16, cx - 2, 32, face_shd)
      K.line(c, cx - 2, 32, cx + 1, 47, face_shd)
      K.line(c, cx + 1, 16, cx + 1, 30, face_hi)
    end
  elseif style == "palisade" then
    for px = 0, 44, 6 do
      K.rect_bevel(c, px, 6, 6, 42, face_hi, face_mid, face_shd)
      K.line(c, px + 1, 18, px + 4, 18, trim)
    end
  elseif style == "jade" then
    for _, px in ipairs({ 0, 24 }) do
      K.rect_bevel(c, px + 1, 17, 22, 29, face_hi, face_mid, face_shd)
      K.line(c, px + 5, 22, px + 18, 22, trim)
    end
  end
  K.line(c, 0, 46, 47, 46, 0) -- crisp ground contact shadow line
  K.line(c, 0, 47, 47, 47, 1)
  K.save_sprite(c, name, { no_outline = true })
end

-- ============================================================================
-- 1. GENERIC + 13 BIOME FLOOR & WALL PAIRS (28 sprites)
-- ============================================================================
make_floor("floor", 9, 8, 11, 10, "flagstone", 201)
make_wall("wall", 14, 13, 14, 4, 2, 1, "brick", 202)

make_floor("weeping_jade_caverns_floor", 17, 16, 19, 18, "cave", 203)
make_wall("weeping_jade_caverns_wall", 20, 18, 21, 17, 16, 30, "cliff", 204)

make_floor("fallen_immortal_ruins_floor", 13, 4, 14, 15, "rune", 205)
make_wall("fallen_immortal_ruins_wall", 15, 13, 14, 5, 2, 28, "brick", 206)

make_floor("river_village_floor", 10, 8, 11, 9, "earth", 207)
make_wall("river_village_wall", 15, 13, 15, 11, 8, 9, "brick", 208)

make_floor("market_town_floor", 11, 9, 15, 10, "flagstone", 209)
make_wall("market_town_wall", 26, 24, 15, 13, 8, 28, "brick", 210)

make_floor("azure_cloud_sect_floor", 14, 5, 15, 30, "rune", 211)
make_wall("azure_cloud_sect_wall", 20, 18, 31, 15, 13, 29, "jade", 212)

make_floor("black_wind_stronghold_floor", 8, 1, 9, 2, "earth", 213)
make_wall("black_wind_stronghold_wall", 11, 9, 10, 8, 1, 24, "palisade", 214)

make_floor("misty_bamboo_forest_floor", 17, 16, 18, 19, "earth", 215)
make_wall("misty_bamboo_forest_wall", 21, 19, 20, 18, 16, 16, "palisade", 216)

make_floor("jade_cloud_terrace_floor", 22, 18, 23, 30, "rune", 217)
make_wall("jade_cloud_terrace_wall", 31, 23, 23, 20, 17, 29, "jade", 218)

make_floor("empyrean_palace_floor", 30, 14, 31, 29, "rune", 219)
make_wall("empyrean_palace_wall", 31, 29, 27, 25, 24, 29, "jade", 220)

make_floor("star_ruin_abyss_floor", 2, 1, 4, 3, "cave", 221)
make_wall("star_ruin_abyss_wall", 6, 4, 5, 3, 1, 30, "cliff", 222)

make_floor("jade_imperial_capital_floor", 14, 4, 15, 28, "flagstone", 223)
make_wall("jade_imperial_capital_wall", 31, 29, 26, 25, 24, 29, "brick", 224)

make_floor("mind_sea_arena_floor", 5, 3, 14, 30, "rune", 225)
make_wall("mind_sea_arena_wall", 30, 14, 6, 4, 2, 30, "jade", 226)

make_floor("yellow_springs_diyu_floor", 8, 1, 9, 24, "cave", 227)
make_wall("yellow_springs_diyu_wall", 4, 2, 5, 3, 1, 25, "cliff", 228)

-- ============================================================================
-- 2. 8 ARCHITECTURAL TILES (48x48, no_outline=true)
-- ============================================================================
-- tile_window
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 0, 0, 48, 48, 11, 9, 8)
  K.rect(c, 6, 6, 36, 36, 30)
  K.rect(c, 6, 6, 36, 12, 31)
  for lx = 18, 30, 12 do K.line(c, lx, 6, lx, 41, 8); K.line(c, lx + 1, 6, lx + 1, 41, 10) end
  for ly = 18, 30, 12 do K.line(c, 6, ly, 41, ly, 8); K.line(c, 6, ly + 1, 41, ly + 1, 10) end
  K.save_sprite(c, "tile_window", { no_outline = true })
end
make_floor("tile_paved_road", 10, 8, 15, 11, "flagstone", 301)
make_floor("tile_wood_floor", 10, 8, 11, 9, "wood", 302)
make_floor("tile_jade_floor", 20, 17, 23, 30, "rune", 303)
-- tile_bridge
do
  local c = K.new(48, 48)
  K.rect(c, 0, 0, 48, 48, 9)
  for x = 0, 47, 8 do
    K.rect_bevel(c, x, 5, 7, 38, 11, 10, 8)
  end
  K.rect_bevel(c, 0, 0, 48, 5, 29, 28, 24)
  K.rect_bevel(c, 0, 43, 48, 5, 29, 28, 24)
  K.save_sprite(c, "tile_bridge", { no_outline = true })
end
-- tile_canal_water, tile_swift_river, tile_hot_spring
for _, wt in ipairs({
  { "tile_canal_water", 5, 14, 4, 30, 31, 401 },
  { "tile_swift_river", 14, 30, 5, 31, 31, 402 },
  { "tile_hot_spring", 19, 30, 17, 31, 31, 403 },
}) do
  local c = K.new(48, 48)
  for y = 0, 47 do
    for x = 0, 47 do
      local r = K.hash2(x, y, wt[7])
      K.px(c, x, y, (r < 0.14) and wt[3] or ((r > 0.88) and wt[4] or wt[2]))
    end
  end
  for _, wv in ipairs({ { 5, 10 }, { 24, 18 }, { 8, 28 }, { 28, 38 } }) do
    K.bezier_ribbon(c, { wv[1], wv[2] }, { wv[1] + 6, wv[2] - 2 }, { wv[1] + 12, wv[2] }, 0.8, 0.5, wt[6], wt[5], wt[4], 10)
  end
  if wt[1] == "tile_hot_spring" then
    K.bezier_ribbon(c, { 14, 24 }, { 12, 14 }, { 16, 6 }, 1.1, 0.5, 31, 30, 23, 12)
    K.bezier_ribbon(c, { 34, 30 }, { 36, 20 }, { 32, 12 }, 1.1, 0.5, 31, 30, 23, 12)
  end
  K.save_sprite(c, wt[1], { no_outline = true })
end

-- ============================================================================
-- 3. 5 SHARED MAP SPRITES (48x48, transparent bg + 1px outline)
-- ============================================================================
-- stairs_up
do
  local c = K.new(48, 48)
  for i = 0, 4 do
    local y = 36 - i * 7
    local w = 36 - i * 4
    K.rect_bevel(c, 24 - w / 2, y, w, 7, 15, 13, 4)
  end
  K.star_mote(c, 24, 6, false, 31, 30)
  K.save_sprite(c, "stairs_up", { outline_glow = false })
end
-- stairs_down
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 6, 8, 36, 32, 14, 4, 2)
  for i = 0, 3 do
    K.rect(c, 10 + i * 2, 12 + i * 6, 28 - i * 4, 5, (i == 3) and 0 or (i == 2 and 1 or (i == 1 and 2 or 3)))
  end
  K.save_sprite(c, "stairs_down")
end
-- dongfu_door
do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 6, 44 }, { 8, 10 }, { 24, 4 }, { 40, 10 }, { 42, 44 } }, 13)
  K.rect_bevel(c, 12, 16, 24, 28, 29, 28, 24)
  K.rect(c, 15, 19, 18, 25, 1)
  K.ellipse(c, 24, 30, 5.5, 6.5, 30, true)
  K.ellipse(c, 24, 30, 2.5, 3.5, 31, true)
  K.save_sprite(c, "dongfu_door", { outline_glow = false })
end
-- corpse
do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 8, 32 }, { 16, 22 }, { 38, 24 }, { 42, 34 }, { 28, 38 }, { 10, 36 } }, 13)
  K.fill_poly(c, { { 12, 26 }, { 26, 25 }, { 24, 35 }, { 10, 35 } }, 14)
  K.dither_ellipse(c, 13, 27, 4.5, 4.5, 31, 15, 13) -- skull/head
  K.px(c, 11, 27, 1); K.px(c, 14, 27, 1)
  K.ellipse(c, 26, 33, 5.5, 2.6, 25) -- blood pool
  K.save_sprite(c, "corpse")
end
-- commander_cursor
do
  local c = K.new(48, 48)
  for _, cr in ipairs({ { 3, 3, 1, 1 }, { 44, 3, -1, 1 }, { 3, 44, 1, -1 }, { 44, 44, -1, -1 } }) do
    K.thick_line(c, cr[1], cr[2], cr[1] + cr[3] * 10, cr[2], 1.3, 29, true)
    K.thick_line(c, cr[1], cr[2], cr[1], cr[2] + cr[4] * 10, 1.3, 29, true)
    K.px(c, cr[1], cr[2], 31, true)
  end
  K.save_sprite(c, "commander_cursor", { outline_glow = false })
end

-- ============================================================================
-- 4. 5 REMAINING WORLD PROPS (48x48, transparent bg + 1px outline)
-- ============================================================================
-- formation_flag
do
  local c = K.new(48, 48)
  K.line(c, 14, 7, 14, 42, 28); K.line(c, 13, 7, 13, 42, 29)
  K.fill_poly(c, { { 15, 9 }, { 40, 18 }, { 15, 27 } }, 20)
  K.line(c, 15, 27, 40, 18, 29)
  K.star_mote(c, 23, 18, false, 31, 30)
  K.save_sprite(c, "formation_flag", { outline_glow = false })
end
-- meridian_sealing_chains
do
  local c = K.new(48, 48)
  for i = 0, 5 do
    local cx = 8 + i * 6.5
    local cy = 38 - i * 5.6
    K.ellipse(c, cx, cy, 4.0, 2.8, (i % 2 == 0) and 14 or 29)
    K.erase(c, cx, cy)
  end
  K.star_mote(c, 24, 24, false, 31, 26)
  K.save_sprite(c, "meridian_sealing_chains", { outline_glow = false })
end
-- spirit_crop_sprout
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 36, 12, 4.5, 9)
  K.bezier_ribbon(c, { 24, 35 }, { 23, 25 }, { 24, 16 }, 1.6, 1.0, 20, 18, 16, 14)
  K.fill_poly(c, { { 23, 24 }, { 13, 17 }, { 16, 13 }, { 23, 21 } }, 20)
  K.fill_poly(c, { { 25, 22 }, { 35, 16 }, { 32, 12 }, { 25, 19 } }, 22)
  K.px(c, 24, 14, 30, true)
  K.save_sprite(c, "spirit_crop_sprout", { outline_glow = false })
end
-- talisman
do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 15, 7 }, { 33, 6 }, { 35, 41 }, { 13, 42 } }, 29)
  K.line(c, 15, 7, 33, 6, 31); K.line(c, 15, 7, 13, 42, 31)
  K.line(c, 24, 10, 24, 36, 25); K.line(c, 18, 14, 30, 14, 25)
  K.ellipse(c, 24, 23, 4.2, 4.0, 25); K.ellipse(c, 24, 23, 2.2, 2.0, 29)
  K.save_sprite(c, "talisman")
end
-- technique_scroll
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 10, 13, 28, 22, 31, 29, 28)
  K.rect_bevel(c, 7, 10, 5, 28, 23, 20, 17)
  K.rect_bevel(c, 36, 10, 5, 28, 23, 20, 17)
  K.line(c, 15, 19, 32, 19, 5); K.line(c, 15, 24, 29, 24, 5); K.line(c, 15, 29, 26, 29, 30, true)
  K.save_sprite(c, "technique_scroll", { outline_glow = false })
end

-- ============================================================================
-- 5. 12 CHARACTER OVERLAYS (48x48, ALIGNED TO `draw_kit.lua` HUMANOID RIG!)
-- Head: y=7..20, x=16..31 | Torso: y=20..30 | Hands: x=14..16, 30..32 y=30..32
-- ============================================================================
-- 4 Auras (glow ring + floating wisps, outline_glow=false so faces stay clear!)
for _, au in ipairs({
  { "overlay_aura_demonic", 26, 24, 25 },
  { "overlay_aura_golden", 31, 29, 28 },
  { "overlay_aura_immortal", 31, 30, 14 },
  { "overlay_aura_mad", 27, 26, 14 },
}) do
  local c = K.new(48, 48)
  for a = 0, 359, 12 do
    if (a < 65 or a > 115) and (a < 245 or a > 295) then
      local rad = math.rad(a)
      local ax = 23.5 + math.cos(rad) * 17.5
      local ay = 23.5 + math.sin(rad) * 19.5
      K.px(c, ax, ay, au[3], true)
      if a % 36 == 0 then K.px(c, ax, ay - 2, au[2], true) end
    end
  end
  K.star_mote(c, 7, 13, false, au[2], au[3])
  K.star_mote(c, 40, 15, false, au[2], au[3])
  K.wisp(c, 8, 35, au[2], au[4])
  K.wisp(c, 39, 34, au[2], au[4])
  K.save_sprite(c, au[1], { no_outline = true })
end

-- overlay_extra_arm (extra pair of arms sprouting from flanks y=24..33)
do
  local c = K.new(48, 48)
  K.bezier_ribbon(c, { 15, 29 }, { 9, 28 }, { 6, 22 }, 2.2, 1.8, 29, 28, 24, 14)
  K.ellipse(c, 6, 21, 2.5, 2.5, 29)
  K.bezier_ribbon(c, { 32, 29 }, { 38, 28 }, { 41, 22 }, 2.2, 1.8, 29, 28, 24, 14)
  K.ellipse(c, 41, 21, 2.5, 2.5, 29)
  K.save_sprite(c, "overlay_extra_arm")
end

-- overlay_hat_bamboo (conical douli hat sitting cleanly atop head y=4..14)
do
  local c = K.new(48, 48)
  for y = 4, 13 do
    local t = (y - 4) / 9.0
    local half = 1.5 + t * 14.5
    for x = math.floor(23.5 - half), math.ceil(23.5 + half) do
      local nx = (x - 23.5) / math.max(half, 1)
      local col = (y == 13) and 8 or ((nx < -0.25 and y < 11) and 29 or (nx > 0.35 and 10 or 28))
      if y >= 6 and y <= 11 and ((x - 23) % 4 == 0) then col = (col == 29) and 28 or 10 end
      K.px(c, x, y, col)
    end
  end
  K.px(c, 23, 4, 31)
  K.save_sprite(c, "overlay_hat_bamboo")
end

-- overlay_mask_fox (covers face y=9..18, x=17..30)
do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 17, 11 }, { 18, 6 }, { 21, 10 } }, 31)
  K.fill_poly(c, { { 30, 11 }, { 29, 6 }, { 26, 10 } }, 31)
  K.ellipse(c, 23.5, 13.5, 5.8, 5.2, 31)
  K.rect(c, 19, 13, 2, 2, 26, true); K.rect(c, 26, 13, 2, 2, 26, true)
  K.line(c, 18, 16, 21, 17, 26); K.line(c, 29, 16, 26, 17, 26)
  K.save_sprite(c, "overlay_mask_fox", { outline_glow = false })
end

-- overlay_mask_veil (lower face silk veil y=14..19, x=17..30)
do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 17, 14 }, { 30, 14 }, { 29, 19 }, { 23.5, 20 }, { 18, 19 } }, 14)
  K.line(c, 17, 14, 30, 14, 30, true)
  K.line(c, 19, 17, 28, 17, 15)
  K.save_sprite(c, "overlay_mask_veil", { outline_glow = false })
end

-- overlay_severed_arm (bandaged stump wrap at right sleeve cuff x=30..35, y=28..33)
do
  local c = K.new(48, 48)
  K.dither_ellipse(c, 32, 30.5, 3.0, 2.5, 31, 15, 13)
  K.line(c, 30, 29, 34, 31, 13)
  K.line(c, 30, 32, 34, 30, 26)
  K.px(c, 32, 31, 24)
  K.save_sprite(c, "overlay_severed_arm")
end

-- overlay_wep_sword (gleaming cyan-edged jian held at right hand x=34..42, y=10..36)
do
  local c = K.new(48, 48)
  K.rect(c, 37, 10, 2, 20, 30, true)
  K.line(c, 37, 10, 37, 29, 31, true)
  K.px(c, 38, 9, 31, true)
  K.line(c, 34, 29, 41, 29, 29)
  K.line(c, 37, 30, 37, 35, 25); K.px(c, 37, 36, 29)
  K.save_sprite(c, "overlay_wep_sword", { outline_glow = false })
end

-- overlay_wep_sabre (curved broad dao held at right hand x=33..43, y=12..36)
do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 36, 29 }, { 39, 12 }, { 42, 16 }, { 40, 29 } }, 15)
  K.line(c, 39, 12, 42, 16, 31); K.line(c, 42, 16, 40, 29, 31)
  K.line(c, 35, 29, 41, 29, 29)
  K.line(c, 37, 30, 37, 35, 25); K.px(c, 37, 36, 29)
  K.save_sprite(c, "overlay_wep_sabre")
end

-- overlay_wep_spear (tall crimson-tasseled spear at right hand x=36..41, y=4..42)
do
  local c = K.new(48, 48)
  K.line(c, 38, 10, 38, 42, 10); K.line(c, 37, 10, 37, 42, 11)
  K.fill_poly(c, { { 37.5, 3 }, { 40, 10 }, { 35, 10 } }, 31)
  K.line(c, 36, 11, 34, 15, 26); K.line(c, 39, 11, 41, 15, 25)
  K.save_sprite(c, "overlay_wep_spear")
end

print("BUILT ALL 58 TILE, PROP & OVERLAY SPRITES.")
