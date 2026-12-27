-- Generates ALL 42 handcrafted overworld sprites (ZERO AI image generation).
-- 15 Opaque full-bleed terrain tiles (48x48, no_outline=true, (0,0) alpha=255)
-- 27 Transparent landmarks & units (no_outline=false, (0,0) alpha=0) with EXACT native heights:
--   48x54: ow_capital_gate, ow_capital_tower, ow_sect_hall
--   48x56: ow_forbidden_ground
--   48x64: ow_capital_palace, ow_monastery
--   48x72: ow_immortal_palace, ow_sect_gate

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local K = dofile(this_dir() .. "/draw_kit.lua")

-- Helper: fill full opaque tile with subtle deterministic speckling
local function fill_terrain_base(c, base, alt1, alt2, seed, thresh1, thresh2)
  for y = 0, c.h - 1 do
    for x = 0, c.w - 1 do
      local r = K.hash2(x, y, seed)
      local col = base
      if r < (thresh1 or 0.08) then col = alt1
      elseif r > (thresh2 or 0.92) then col = alt2 end
      K.px(c, x, y, col)
    end
  end
end

-- Helper: draw curved upturned Chinese pagoda roof tier
local function roof_tier(c, cx, y_top, half_w, h, col_hi, col_mid, col_shd, eave_trim)
  K.fill_poly(c, {
    { cx - half_w - 3, y_top + h },
    { cx - half_w + 2, y_top + h - 3 },
    { cx - math.floor(half_w * 0.45), y_top },
    { cx + math.floor(half_w * 0.45), y_top },
    { cx + half_w - 2, y_top + h - 3 },
    { cx + half_w + 3, y_top + h },
  }, col_mid)
  K.fill_poly(c, {
    { cx - half_w - 3, y_top + h },
    { cx - math.floor(half_w * 0.45), y_top },
    { cx, y_top },
    { cx, y_top + h },
  }, col_hi)
  K.line(c, cx - half_w - 3, y_top + h, cx + half_w + 3, y_top + h, eave_trim or 29)
  K.px(c, cx - half_w - 3, y_top + h - 1, eave_trim or 29)
  K.px(c, cx + half_w + 3, y_top + h - 1, eave_trim or 29)
  -- Ridge cap
  K.line(c, cx - math.floor(half_w * 0.45), y_top, cx + math.floor(half_w * 0.45), y_top, eave_trim or 29)
  if col_shd then
    for rx = cx - half_w + 4, cx + half_w - 4, 4 do
      K.line(c, rx, y_top + h - 1, rx + ((rx < cx) and 1 or -1), y_top + 2, col_shd)
    end
  end
end

-- ============================================================================
-- PART 1: 15 OPAQUE FULL-BLEED OVERWORLD TERRAIN TILES (48x48, no_outline=true)
-- ============================================================================
-- 1. ow_plains
do
  local c = K.new(48, 48)
  fill_terrain_base(c, 17, 18, 16, 101, 0.14, 0.90)
  for _, g in ipairs({ { 9, 13 }, { 26, 9 }, { 38, 18 }, { 14, 29 }, { 32, 34 }, { 7, 41 }, { 40, 41 } }) do
    K.line(c, g[1], g[2], g[1] - 1, g[2] - 3, 20)
    K.line(c, g[1] + 2, g[2], g[1] + 3, g[2] - 2, 19)
  end
  K.px(c, 21, 21, 29); K.px(c, 35, 25, 22) -- tiny wildflowers
  K.save_sprite(c, "ow_plains", { no_outline = true })
end

-- 2. ow_bamboo_forest
do
  local c = K.new(48, 48)
  fill_terrain_base(c, 16, 17, 16, 102, 0.18, 0.95)
  for _, b in ipairs({ { 8, 22 }, { 16, 14 }, { 25, 24 }, { 34, 15 }, { 41, 26 }, { 12, 38 }, { 30, 40 } }) do
    K.rect(c, b[1], b[2], 3, 18, 18)
    K.line(c, b[1], b[2], b[1], b[2] + 16, 20)
    K.line(c, b[1], b[2] + 5, b[1] + 2, b[2] + 5, 16)
    K.line(c, b[1], b[2] + 11, b[1] + 2, b[2] + 11, 16)
    K.fill_poly(c, { { b[1], b[2] + 3 }, { b[1] - 5, b[2] - 2 }, { b[1] + 1, b[2] - 3 }, { b[1] + 6, b[2] - 1 } }, 20)
    K.px(c, b[1] + 2, b[2] - 2, 22)
  end
  K.save_sprite(c, "ow_bamboo_forest", { no_outline = true })
end

-- 3. ow_spirit_marsh
do
  local c = K.new(48, 48)
  fill_terrain_base(c, 16, 8, 17, 103, 0.16, 0.86)
  K.dither_ellipse(c, 16, 18, 10, 6, 30, 14, 5)
  K.dither_ellipse(c, 34, 34, 11, 6, 30, 14, 5)
  for _, rd in ipairs({ { 8, 36 }, { 24, 14 }, { 40, 18 }, { 14, 42 } }) do
    K.line(c, rd[1], rd[2], rd[1] - 1, rd[2] - 7, 19)
    K.line(c, rd[1] + 2, rd[2], rd[1] + 3, rd[2] - 6, 10)
  end
  K.save_sprite(c, "ow_spirit_marsh", { no_outline = true })
end

-- 4. ow_river
do
  local c = K.new(48, 48)
  fill_terrain_base(c, 5, 14, 4, 104, 0.12, 0.90)
  for _, wv in ipairs({ { 4, 10 }, { 22, 16 }, { 10, 26 }, { 28, 32 }, { 6, 40 }, { 30, 42 } }) do
    K.bezier_ribbon(c, { wv[1], wv[2] }, { wv[1] + 6, wv[2] - 2 }, { wv[1] + 12, wv[2] }, 0.8, 0.6, 31, 30, 14, 10)
  end
  K.save_sprite(c, "ow_river", { no_outline = true })
end

-- 5. ow_deep_water
do
  local c = K.new(48, 48)
  fill_terrain_base(c, 2, 3, 1, 105, 0.16, 0.88)
  for _, wv in ipairs({ { 6, 12 }, { 26, 20 }, { 10, 32 }, { 28, 40 } }) do
    K.bezier_ribbon(c, { wv[1], wv[2] }, { wv[1] + 5, wv[2] - 2 }, { wv[1] + 10, wv[2] }, 0.7, 0.5, 14, 5, 3, 8)
  end
  K.save_sprite(c, "ow_deep_water", { no_outline = true })
end

-- 6. ow_hills
do
  local c = K.new(48, 48)
  fill_terrain_base(c, 17, 18, 9, 106, 0.12, 0.90)
  for _, h in ipairs({ { 16, 22, 14, 9 }, { 34, 30, 13, 8 }, { 14, 40, 14, 8 } }) do
    K.dither_ellipse(c, h[1], h[2], h[3], h[4], 20, 18, 16)
  end
  K.save_sprite(c, "ow_hills", { no_outline = true })
end

-- 7. ow_high_peaks
do
  local c = K.new(48, 48)
  fill_terrain_base(c, 8, 9, 2, 107, 0.12, 0.92)
  local peaks = { { 14, 34, 15, 24 }, { 33, 36, 14, 22 }, { 24, 44, 17, 26 } }
  for _, pk in ipairs(peaks) do
    K.fill_poly(c, { { pk[1] - pk[3], pk[2] }, { pk[1], pk[2] - pk[4] }, { pk[1] + pk[3], pk[2] } }, 4)
    K.fill_poly(c, { { pk[1] - pk[3], pk[2] }, { pk[1], pk[2] - pk[4] }, { pk[1], pk[2] } }, 13)
    K.line(c, pk[1], pk[2] - pk[4], pk[1] - 3, pk[2] - 8, 15)
  end
  K.save_sprite(c, "ow_high_peaks", { no_outline = true })
end

-- 8. ow_snow_peaks
do
  local c = K.new(48, 48)
  fill_terrain_base(c, 13, 14, 4, 108, 0.14, 0.90)
  local peaks = { { 14, 34, 15, 25 }, { 33, 36, 14, 23 }, { 24, 44, 18, 28 } }
  for _, pk in ipairs(peaks) do
    K.fill_poly(c, { { pk[1] - pk[3], pk[2] }, { pk[1], pk[2] - pk[4] }, { pk[1] + pk[3], pk[2] } }, 5)
    K.fill_poly(c, { { pk[1] - pk[3], pk[2] }, { pk[1], pk[2] - pk[4] }, { pk[1], pk[2] } }, 14)
    K.fill_poly(c, { { pk[1] - 7, pk[2] - pk[4] + 10 }, { pk[1], pk[2] - pk[4] }, { pk[1] + 7, pk[2] - pk[4] + 10 }, { pk[1] + 2, pk[2] - pk[4] + 7 }, { pk[1] - 3, pk[2] - pk[4] + 8 } }, 31)
  end
  K.save_sprite(c, "ow_snow_peaks", { no_outline = true })
end

-- 9. ow_spirit_valley
do
  local c = K.new(48, 48)
  fill_terrain_base(c, 18, 19, 17, 109, 0.22, 0.88)
  K.dither_ellipse(c, 24, 24, 16, 13, 23, 20, 18)
  K.ellipse(c, 24, 24, 8, 5, 30, true)
  K.star_mote(c, 16, 16, false, 31, 30)
  K.star_mote(c, 33, 31, false, 31, 30)
  K.save_sprite(c, "ow_spirit_valley", { no_outline = true })
end

-- 10. ow_road
do
  local c = K.new(48, 48)
  fill_terrain_base(c, 10, 11, 9, 110, 0.16, 0.88)
  for row = 0, 5 do
    local y = row * 8
    local off = (row % 2) * 6
    for col = -1, 4 do
      local x = col * 12 + off
      K.rect_bevel(c, x + 1, y + 1, 10, 6, 11, 10, 8)
    end
  end
  K.save_sprite(c, "ow_road", { no_outline = true })
end

-- 11. ow_badlands_ash
do
  local c = K.new(48, 48)
  fill_terrain_base(c, 8, 2, 9, 111, 0.18, 0.90)
  K.line(c, 6, 14, 22, 22, 1); K.line(c, 22, 22, 34, 16, 1)
  K.line(c, 14, 38, 30, 32, 1); K.line(c, 30, 32, 42, 40, 24)
  K.px(c, 24, 21, 26, true); K.px(c, 38, 36, 26, true)
  K.save_sprite(c, "ow_badlands_ash", { no_outline = true })
end

-- 12. ow_coastal_sand
do
  local c = K.new(48, 48)
  fill_terrain_base(c, 29, 28, 11, 112, 0.16, 0.85)
  for _, s in ipairs({ { 10, 14 }, { 28, 10 }, { 18, 32 }, { 36, 38 } }) do
    K.bezier_ribbon(c, { s[1], s[2] }, { s[1] + 5, s[2] - 2 }, { s[1] + 10, s[2] }, 0.7, 0.5, 31, 29, 28, 8)
  end
  K.px(c, 32, 26, 31); K.px(c, 12, 36, 27)
  K.save_sprite(c, "ow_coastal_sand", { no_outline = true })
end

-- 13. ow_desert_dunes
do
  local c = K.new(48, 48)
  fill_terrain_base(c, 28, 29, 10, 113, 0.20, 0.86)
  for _, d in ipairs({ { 18, 16 }, { 36, 26 }, { 14, 38 } }) do
    K.fill_poly(c, { { 0, d[2] + 8 }, { d[1], d[2] }, { 48, d[2] + 9 }, { 48, 48 }, { 0, 48 } }, 28)
    K.line(c, 0, d[2] + 8, d[1], d[2], 31)
    K.line(c, d[1], d[2], 48, d[2] + 9, 24)
  end
  K.save_sprite(c, "ow_desert_dunes", { no_outline = true })
end

-- 14. ow_frozen_tundra
do
  local c = K.new(48, 48)
  fill_terrain_base(c, 15, 31, 14, 114, 0.16, 0.86)
  K.dither_ellipse(c, 16, 16, 12, 7, 31, 30, 14)
  K.dither_ellipse(c, 34, 34, 12, 7, 31, 15, 13)
  K.line(c, 8, 34, 18, 40, 13)
  K.save_sprite(c, "ow_frozen_tundra", { no_outline = true })
end

-- 15. ow_miasma_jungle
do
  local c = K.new(48, 48)
  fill_terrain_base(c, 16, 12, 17, 115, 0.20, 0.86)
  for _, tr in ipairs({ { 12, 16 }, { 30, 12 }, { 22, 28 }, { 38, 34 }, { 10, 38 } }) do
    K.dither_ellipse(c, tr[1], tr[2], 8, 6.5, 19, 17, 16)
  end
  K.ellipse(c, 30, 26, 4.5, 3.0, 14, true)
  K.save_sprite(c, "ow_miasma_jungle", { no_outline = true })
end

-- ============================================================================
-- PART 2: 27 TRANSPARENT OVERWORLD LANDMARKS & UNITS ((0,0) alpha == 0!)
-- ============================================================================
-- 16. ow_market_town (48x48)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 8, 28, 16, 14, 31, 15, 13)
  roof_tier(c, 16, 19, 10, 9, 27, 25, 24, 29)
  K.rect_bevel(c, 25, 26, 16, 16, 31, 15, 13)
  roof_tier(c, 33, 16, 10, 10, 20, 18, 16, 29)
  K.rect(c, 14, 35, 5, 7, 1); K.rect(c, 31, 35, 5, 7, 1)
  K.px(c, 24, 32, 26, true) -- lantern
  K.save_sprite(c, "ow_market_town", { outline_glow = false })
end

-- 17. ow_secret_realm (48x48)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 43, 16, 3.2, 1)
  K.rect_bevel(c, 9, 35, 30, 8, 15, 4, 2)
  K.line(c, 19, 35, 29, 35, 31) -- jade step lip
  K.fill_poly(c, { { 7, 35 }, { 13, 10 }, { 24, 5 }, { 35, 10 }, { 41, 35 } }, 4)
  K.fill_poly(c, { { 7, 35 }, { 13, 10 }, { 24, 5 }, { 24, 35 } }, 13)
  K.rect_bevel(c, 13, 16, 3, 19, 15, 13, 2)
  K.rect_bevel(c, 32, 16, 3, 19, 14, 4, 1)
  K.ellipse(c, 24, 24, 10, 11, 30, true)
  K.ellipse(c, 24, 24, 5, 6, 31, true)
  K.px(c, 24, 4, 29); K.star_mote(c, 24, 9, true, 31, 30)
  K.star_mote(c, 12, 18, false, 31, 30); K.star_mote(c, 36, 18, false, 31, 30)
  K.save_sprite(c, "ow_secret_realm", { outline_glow = false })
end

-- 18. ow_beggar_camp (48x48)
do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 6, 38 }, { 18, 19 }, { 30, 38 } }, 11)
  K.fill_poly(c, { { 18, 19 }, { 30, 38 }, { 23, 38 } }, 9)
  K.fill_poly(c, { { 24, 38 }, { 33, 24 }, { 42, 38 } }, 10)
  K.rect(c, 15, 29, 6, 9, 1)
  K.flame_tuft(c, 34, 40, 8, 8, 25, 27, 29, true)
  K.save_sprite(c, "ow_beggar_camp", { outline_glow = false })
end

-- 19. ow_village (48x48)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 42, 18, 3.5, 1)
  K.rect_bevel(c, 9, 26, 30, 15, 31, 15, 11)
  K.line(c, 9, 39, 38, 39, 13) -- stone foundation plinth
  K.rect(c, 10, 26, 2, 15, 9); K.rect(c, 36, 26, 2, 15, 8) -- timber corner posts
  roof_tier(c, 24, 14, 17, 12, 29, 28, 10, 11)
  K.ellipse(c, 24, 13, 2, 1.5, 29) -- ridge finial
  K.rect(c, 21, 32, 6, 9, 8); K.line(c, 24, 32, 24, 40, 1)
  K.rect(c, 13, 30, 5, 5, 29, true); K.rect(c, 30, 30, 5, 5, 29, true)
  K.line(c, 15, 30, 15, 34, 8); K.line(c, 32, 30, 32, 34, 8) -- window lattice
  K.px(c, 19, 30, 26, true); K.px(c, 29, 30, 26, true) -- door lanterns
  K.save_sprite(c, "ow_village", { outline_glow = false })
end

-- 20. ow_bandit_stronghold (48x48)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 43, 19, 3.4, 1)
  for px = 6, 38, 6 do
    K.fill_poly(c, { { px, 42 }, { px, 22 }, { px + 3, 16 }, { px + 5, 22 }, { px + 5, 42 } }, (px % 12 == 0) and 11 or 9)
    K.line(c, px, 22, px, 41, 10)
  end
  K.line(c, 6, 26, 42, 26, 8); K.line(c, 6, 36, 42, 36, 8) -- lashed crossbeams
  K.rect_bevel(c, 18, 29, 12, 13, 10, 8, 1)
  K.rect(c, 20, 31, 8, 11, 1)
  K.line(c, 13, 21, 13, 7, 10); K.px(c, 13, 6, 29)
  K.rect(c, 14, 8, 11, 6, 25); K.line(c, 14, 8, 24, 8, 27); K.px(c, 19, 11, 29)
  K.px(c, 17, 30, 26, true); K.px(c, 30, 30, 26, true) -- gate torches
  K.save_sprite(c, "ow_bandit_stronghold")
end

-- 21. ow_dongfu_estate (48x48)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 43, 19, 3.5, 1)
  K.fill_poly(c, { { 5, 42 }, { 10, 14 }, { 24, 7 }, { 38, 14 }, { 43, 42 } }, 14)
  K.fill_poly(c, { { 5, 42 }, { 10, 14 }, { 24, 7 }, { 24, 42 } }, 15)
  K.line(c, 10, 14, 24, 7, 31); K.line(c, 24, 7, 38, 14, 13)
  K.rect_bevel(c, 15, 23, 18, 19, 29, 28, 24)
  K.rect_bevel(c, 17, 19, 14, 5, 23, 20, 17) -- jade plaque lintel
  K.line(c, 20, 21, 28, 21, 29)
  K.rect(c, 19, 27, 10, 15, 1)
  K.ellipse(c, 24, 34, 3.2, 4.2, 30, true)
  K.px(c, 14, 27, 29, true); K.px(c, 34, 27, 29, true)
  K.save_sprite(c, "ow_dongfu_estate", { outline_glow = false })
end

-- 22. ow_herb_valley (48x48)
do
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 30, 18, 11, 22, 19, 16)
  for _, h in ipairs({ { 15, 25, 27 }, { 24, 21, 29 }, { 33, 26, 30 }, { 20, 32, 27 }, { 30, 33, 29 } }) do
    K.line(c, h[1], h[2] + 6, h[1], h[2], 18)
    K.ellipse(c, h[1], h[2], 3.0, 3.0, h[3], true)
  end
  K.save_sprite(c, "ow_herb_valley", { outline_glow = false })
end

-- 23. ow_dragon_vein (48x48)
do
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 34, 16, 8, 23, 20, 17)
  K.bezier_ribbon(c, { 12, 34 }, { 24, 18 }, { 36, 32 }, 4.2, 2.8, 31, 30, 18, 22)
  K.star_mote(c, 24, 16, true, 31, 30)
  K.star_mote(c, 14, 24, false, 31, 29)
  K.save_sprite(c, "ow_dragon_vein", { outline_glow = false })
end

-- 24. ow_ancient_tomb (48x48)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 42, 19, 3.5, 1)
  K.fill_poly(c, { { 5, 40 }, { 14, 17 }, { 34, 17 }, { 43, 40 } }, 9)
  K.fill_poly(c, { { 5, 40 }, { 14, 17 }, { 24, 17 }, { 24, 40 } }, 10)
  K.line(c, 14, 17, 34, 17, 11)
  K.rect_bevel(c, 14, 25, 20, 15, 15, 13, 2)
  K.rect_bevel(c, 17, 22, 14, 4, 14, 4, 1)
  K.rect(c, 20, 29, 8, 11, 1)
  K.line(c, 18, 11, 24, 11, 28); K.line(c, 21, 9, 21, 16, 28) -- cracked stone marker
  K.wisp(c, 12, 18, 31, 30); K.wisp(c, 36, 16, 31, 30)
  K.save_sprite(c, "ow_ancient_tomb", { outline_glow = false })
end

-- 25. ow_qiyu_stele (48x48)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 43, 15, 3.0, 1)
  K.rect_bevel(c, 11, 36, 26, 7, 31, 29, 24)
  K.line(c, 11, 39, 36, 39, 28)
  K.fill_poly(c, { { 15, 36 }, { 15, 12 }, { 24, 5 }, { 33, 12 }, { 33, 36 } }, 19)
  K.rect_bevel(c, 17, 13, 14, 23, 23, 20, 17)
  K.rect(c, 19, 15, 10, 19, 18)
  for _, sy in ipairs({ 18, 23, 28, 32 }) do K.line(c, 21, sy, 27, sy, 29) end
  K.ellipse(c, 24, 9, 2.5, 2.0, 29)
  K.star_mote(c, 24, 9, true, 31, 30)
  K.save_sprite(c, "ow_qiyu_stele", { outline_glow = false })
end

-- 26. ow_sealed_ruin (48x48)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 43, 18, 3.2, 1)
  K.rect_bevel(c, 7, 36, 34, 7, 15, 13, 2)
  K.rect_bevel(c, 10, 13, 8, 23, 15, 13, 4)
  K.rect_bevel(c, 30, 17, 8, 19, 14, 4, 2)
  K.rect_bevel(c, 9, 11, 10, 3, 29, 28, 24) -- capstones
  K.rect_bevel(c, 29, 15, 10, 3, 29, 28, 24)
  K.line(c, 11, 14, 36, 32, 29); K.line(c, 11, 32, 36, 18, 29) -- sealing chains
  K.ellipse(c, 24, 25, 3.5, 3.5, 26, true)
  K.star_mote(c, 24, 25, true, 31, 26)
  K.save_sprite(c, "ow_sealed_ruin", { outline_glow = false })
end

-- 27. ow_bandit_raiders (48x48)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 41, 15, 3.5, 1)
  for _, fig in ipairs({ { 17, 22, 26, 24 }, { 29, 20, 4, 2 } }) do
    local fx, fy = fig[1], fig[2]
    K.rect_bevel(c, fx - 5, fy + 6, 10, 12, fig[3], fig[4], 1)
    K.line(c, fx - 5, fy + 11, fx + 4, fy + 11, 29)
    K.dither_ellipse(c, fx, fy, 5.2, 5.0, 29, 28, 24)
    K.line(c, fx - 5, fy - 2, fx + 5, fy - 2, 25) -- bandit headband
    K.px(c, fx - 2, fy + 1, 1); K.px(c, fx + 2, fy + 1, 1)
    K.rect(c, fx - 4, fy + 18, 3, 2, 1); K.rect(c, fx + 1, fy + 18, 3, 2, 1)
  end
  K.line(c, 36, 9, 36, 37, 15) -- banner spear
  K.fill_poly(c, { { 37, 9 }, { 45, 12 }, { 37, 15 } }, 26)
  K.save_sprite(c, "ow_bandit_raiders")
end

-- 28. ow_sect_patrol (48x48)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 41, 15, 3.5, 1)
  for _, fig in ipairs({ { 17, 22, 31, 30, 14 }, { 29, 20, 23, 20, 17 } }) do
    local fx, fy = fig[1], fig[2]
    K.rect_bevel(c, fx - 5, fy + 6, 10, 12, fig[3], fig[4], fig[5])
    K.line(c, fx - 5, fy + 11, fx + 4, fy + 11, 29)
    K.dither_ellipse(c, fx, fy, 5.0, 4.8, 31, 29, 28)
    K.rect(c, fx - 4, fy - 5, 8, 3, 1); K.px(c, fx, fy - 6, 29) -- topknot
    K.px(c, fx - 2, fy + 1, 1); K.px(c, fx + 2, fy + 1, 1)
    K.rect(c, fx - 4, fy + 18, 3, 2, 1); K.rect(c, fx + 1, fy + 18, 3, 2, 1)
  end
  K.line(c, 37, 8, 37, 37, 30, true)
  K.fill_poly(c, { { 38, 8 }, { 45, 11 }, { 38, 14 } }, 20)
  K.save_sprite(c, "ow_sect_patrol", { outline_glow = false })
end

-- 29. ow_nemesis_hunter (48x48)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 40, 12, 4, 1)
  K.fill_poly(c, { { 14, 39 }, { 19, 17 }, { 29, 17 }, { 34, 39 } }, 2)
  K.dither_ellipse(c, 24, 15, 6.2, 6.2, 4, 2, 1)
  K.px(c, 22, 15, 26, true); K.px(c, 26, 15, 26, true)
  K.line(c, 34, 10, 15, 36, 26, true) -- blood blade
  K.save_sprite(c, "ow_nemesis_hunter", { outline_glow = false })
end

-- 30. ow_biaoju_caravan (48x48)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 40, 16, 4, 1)
  K.rect_bevel(c, 10, 20, 24, 14, 11, 10, 8)
  K.fill_poly(c, { { 8, 22 }, { 14, 13 }, { 30, 13 }, { 36, 22 } }, 26)
  K.dither_ellipse(c, 16, 36, 5, 5, 11, 9, 8); K.px(c, 16, 36, 29)
  K.dither_ellipse(c, 29, 36, 5, 5, 11, 9, 8); K.px(c, 29, 36, 29)
  K.line(c, 38, 9, 38, 34, 10); K.rect(c, 39, 10, 7, 6, 29)
  K.save_sprite(c, "ow_biaoju_caravan")
end

-- 31. ow_capital_ministry (48x48)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 6, 36, 36, 6, 31, 15, 13)
  K.rect_bevel(c, 9, 22, 30, 15, 26, 25, 24)
  roof_tier(c, 24, 11, 18, 11, 31, 29, 28, 24)
  K.rect(c, 20, 29, 8, 8, 1)
  K.save_sprite(c, "ow_capital_ministry")
end

-- 32. ow_sect_forge_pill (48x48)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 8, 24, 32, 18, 14, 4, 2)
  roof_tier(c, 24, 13, 18, 11, 20, 18, 16, 29)
  K.flame_tuft(c, 24, 35, 10, 10, 25, 27, 29, true)
  K.save_sprite(c, "ow_sect_forge_pill", { outline_glow = false })
end

-- 33. ow_sect_quarters (48x48)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 7, 25, 34, 17, 31, 15, 13)
  roof_tier(c, 24, 15, 18, 10, 22, 19, 16, 29)
  K.rect(c, 12, 30, 6, 6, 29, true); K.rect(c, 30, 30, 6, 6, 29, true)
  K.rect(c, 21, 33, 6, 9, 10)
  K.save_sprite(c, "ow_sect_quarters", { outline_glow = false })
end

-- 34. ow_bandit_bastion (48x48)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 6, 18, 36, 24, 5, 3, 1)
  for bx = 6, 36, 8 do K.rect_bevel(c, bx, 13, 5, 6, 14, 4, 2) end
  K.rect(c, 19, 28, 10, 14, 1)
  K.rect(c, 12, 23, 5, 5, 26, true); K.rect(c, 31, 23, 5, 5, 26, true)
  K.save_sprite(c, "ow_bandit_bastion", { outline_glow = false })
end

-- ============================================================================
-- TALL OVERWORLD LANDMARKS (EXACT NATIVE DIMENSIONS!)
-- ============================================================================
-- 35. ow_capital_gate (48x54)
do
  local c = K.new(48, 54)
  K.rect_bevel(c, 3, 28, 42, 23, 15, 13, 4)
  K.ellipse(c, 24, 43, 8, 9, 1); K.rect(c, 16, 43, 16, 8, 1)
  K.rect_bevel(c, 9, 18, 30, 11, 27, 25, 24)
  roof_tier(c, 24, 5, 18, 13, 31, 29, 28, 24)
  K.save_sprite(c, "ow_capital_gate")
end

-- 36. ow_capital_tower (48x54)
do
  local c = K.new(48, 54)
  K.rect_bevel(c, 12, 36, 24, 15, 26, 25, 24)
  roof_tier(c, 24, 28, 15, 8, 31, 29, 28, 24)
  K.rect_bevel(c, 15, 18, 18, 10, 26, 25, 24)
  roof_tier(c, 24, 7, 13, 11, 31, 29, 28, 24)
  K.line(c, 24, 3, 24, 7, 31)
  K.save_sprite(c, "ow_capital_tower")
end

-- 37. ow_sect_hall (48x54)
do
  local c = K.new(48, 54)
  K.rect_bevel(c, 6, 44, 36, 7, 31, 15, 13)
  K.rect_bevel(c, 8, 27, 32, 17, 26, 25, 24)
  roof_tier(c, 24, 16, 18, 11, 23, 20, 16, 29)
  roof_tier(c, 24, 5, 14, 10, 23, 20, 17, 29)
  K.rect(c, 20, 34, 8, 10, 1)
  K.save_sprite(c, "ow_sect_hall")
end

-- 38. ow_forbidden_ground (48x56)
do
  local c = K.new(48, 56)
  K.fill_poly(c, { { 6, 52 }, { 14, 12 }, { 24, 6 }, { 34, 12 }, { 42, 52 } }, 3)
  K.ellipse(c, 24, 36, 11, 13, 25, true)
  K.ellipse(c, 24, 36, 6, 8, 26, true)
  K.line(c, 10, 22, 38, 44, 29); K.line(c, 10, 44, 38, 22, 29)
  K.star_mote(c, 24, 10, false, 31, 26)
  K.save_sprite(c, "ow_forbidden_ground", { outline_glow = false })
end

-- 39. ow_capital_palace (48x64)
do
  local c = K.new(48, 64)
  K.ellipse(c, 24, 61, 21, 3.2, 1)
  K.rect_bevel(c, 4, 51, 40, 10, 31, 15, 13)
  K.rect_bevel(c, 18, 53, 12, 8, 15, 13, 4) -- marble imperial steps
  K.line(c, 18, 56, 29, 56, 4); K.line(c, 18, 59, 29, 59, 4)
  K.rect_bevel(c, 7, 33, 34, 18, 26, 25, 24)
  for _, px in ipairs({ 10, 16, 31, 37 }) do K.line(c, px, 33, px, 50, 29) end -- crimson-gold pillars
  roof_tier(c, 24, 22, 20, 11, 31, 29, 28, 24)
  K.rect_bevel(c, 12, 14, 24, 9, 26, 25, 24)
  roof_tier(c, 24, 4, 15, 10, 31, 29, 28, 24)
  K.line(c, 24, 1, 24, 4, 31); K.px(c, 24, 1, 29) -- dragon spire finial
  K.rect(c, 19, 41, 10, 10, 1); K.px(c, 24, 37, 29)
  K.save_sprite(c, "ow_capital_palace")
end

-- 40. ow_monastery (48x64)
do
  local c = K.new(48, 64)
  K.ellipse(c, 24, 61, 17, 3.0, 1)
  K.rect_bevel(c, 9, 45, 30, 16, 29, 28, 24)
  K.line(c, 12, 46, 12, 60, 24); K.line(c, 35, 46, 35, 60, 24)
  roof_tier(c, 24, 36, 17, 9, 27, 25, 24, 29)
  K.rect_bevel(c, 14, 26, 20, 10, 29, 28, 24)
  K.px(c, 24, 30, 26, true) -- meditation lantern
  roof_tier(c, 24, 18, 14, 8, 27, 25, 24, 29)
  K.rect_bevel(c, 18, 10, 12, 8, 29, 28, 24)
  roof_tier(c, 24, 3, 10, 7, 31, 29, 28, 24)
  K.line(c, 24, 1, 24, 3, 31); K.px(c, 24, 0, 29) -- lotus finial
  K.rect(c, 21, 52, 6, 9, 25); K.line(c, 24, 52, 24, 60, 29)
  K.save_sprite(c, "ow_monastery", { outline_glow = false })
end

-- 41. ow_immortal_palace (48x72)
do
  local c = K.new(48, 72)
  -- Floating jade cloud base
  K.dither_ellipse(c, 24, 62, 20, 7.5, 31, 30, 14, true)
  K.rect_bevel(c, 8, 43, 32, 18, 31, 30, 14)
  for _, px in ipairs({ 12, 17, 30, 35 }) do K.line(c, px, 43, px, 60, 29) end -- celestial pillars
  roof_tier(c, 24, 32, 19, 11, 31, 29, 28, 30)
  K.rect_bevel(c, 12, 22, 24, 10, 31, 23, 18)
  roof_tier(c, 24, 12, 15, 10, 31, 29, 28, 30)
  K.rect_bevel(c, 18, 6, 12, 6, 31, 29, 28)
  K.line(c, 24, 2, 24, 6, 31)
  K.star_mote(c, 24, 3, true, 31, 30)
  K.star_mote(c, 8, 32, false, 31, 30); K.star_mote(c, 40, 32, false, 31, 30)
  K.rect(c, 20, 50, 8, 11, 30, true)
  K.save_sprite(c, "ow_immortal_palace", { outline_glow = false })
end

-- 42. ow_sect_gate (48x72)
do
  local c = K.new(48, 72)
  K.ellipse(c, 24, 69, 20, 3.0, 1)
  K.rect_bevel(c, 5, 62, 38, 7, 31, 15, 13)
  K.rect_bevel(c, 9, 28, 6, 34, 26, 25, 24)
  K.rect_bevel(c, 33, 28, 6, 34, 26, 25, 24)
  K.line(c, 11, 28, 11, 61, 29); K.line(c, 35, 28, 35, 61, 29) -- gilt pillar ribs
  K.rect_bevel(c, 11, 24, 26, 6, 29, 28, 24)
  roof_tier(c, 24, 15, 19, 9, 23, 20, 16, 29)
  roof_tier(c, 24, 5, 13, 9, 23, 20, 17, 29)
  K.line(c, 24, 2, 24, 5, 29); K.px(c, 24, 2, 31) -- gate finial
  K.rect_bevel(c, 17, 22, 14, 7, 31, 29, 24) -- sect plaque
  K.px(c, 24, 25, 25)
  K.px(c, 15, 32, 29, true); K.px(c, 33, 32, 29, true) -- gate lanterns
  K.star_mote(c, 24, 42, true, 31, 30)
  K.save_sprite(c, "ow_sect_gate", { outline_glow = false })
end

print("BUILT ALL 42 OVERWORLD SPRITES.")
