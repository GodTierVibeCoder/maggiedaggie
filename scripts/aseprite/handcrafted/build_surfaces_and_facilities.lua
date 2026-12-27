-- Batch B: 18 handcrafted 48x48 ground overlay sprites (11 SurfaceKind + 7 FacilityKind)
-- using Xianlu's 32-color indexed reference palette. Transparent backgrounds so biome floors
-- show underneath; low-profile facility emblems avoid clashing with placed furniture.

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local K = dofile(this_dir() .. "/draw_kit.lua")

-- 1. surf_fire (layered lingering flame tongues + floating ember sparks)
do
  local c = K.new(48, 48)
  -- Charred warm base pool
  K.ellipse(c, 24, 34, 15, 7, 24)
  K.ellipse(c, 24, 34, 11, 5, 25)
  -- Outer crimson-orange flame tongues
  local tongues = {
    { 13, 35, 11, 20, 17, 34, 26 },
    { 20, 36, 17, 13, 25, 34, 26 },
    { 27, 36, 25, 10, 33, 34, 27 },
    { 34, 35, 36, 19, 39, 34, 26 },
  }
  for _, t in ipairs(tongues) do
    K.fill_poly(c, { { t[1], t[2] }, { t[3], t[4] }, { t[5], t[6] } }, t[7])
  end
  -- Mid bright amber-orange core
  K.fill_poly(c, { { 15, 35 }, { 19, 17 }, { 26, 35 } }, 28)
  K.fill_poly(c, { { 22, 35 }, { 27, 15 }, { 33, 35 } }, 28)
  K.fill_poly(c, { { 29, 35 }, { 34, 22 }, { 37, 35 } }, 27)
  -- Inner gold-cream hottest flames
  K.fill_poly(c, { { 19, 35 }, { 23, 21 }, { 29, 35 } }, 29)
  K.fill_poly(c, { { 21, 35 }, { 24, 26 }, { 27, 35 } }, 31, true)
  -- Rising sparks
  for _, sp in ipairs({ { 15, 14, 28 }, { 22, 8, 29 }, { 31, 12, 31 }, { 38, 15, 28 }, { 12, 26, 29 }, { 33, 20, 29 } }) do
    K.px(c, sp[1], sp[2], sp[3], true)
    if sp[3] == 31 then K.px(c, sp[1], sp[2] + 1, 29, true) end
  end
  K.save_sprite(c, "surf_fire", { no_outline = true })
end

-- 2. surf_water (shallow translucent puddle with crisp concentric ripples)
do
  local c = K.new(48, 48)
  K.ellipse(c, 23, 26, 17, 11, 5)
  K.ellipse(c, 29, 29, 12, 8, 5)
  K.ellipse(c, 18, 23, 12, 7, 6)
  K.ellipse(c, 24, 26, 15, 9, 6)
  -- Cool shallow cyan-blue fill streaks
  for y = 18, 35 do
    for x = 9, 39 do
      local dx = (x - 24) / 15.5
      local dy = (y - 26) / 9.2
      if dx * dx + dy * dy <= 0.92 then
        local r = K.hash2(x, y, 2002)
        if r > 0.72 then K.px(c, x, y, 30)
        elseif r < 0.22 then K.px(c, x, y, 4) end
      end
    end
  end
  -- Crisp ripple arcs
  K.ellipse(c, 21, 24, 7, 4, 30)
  K.ellipse(c, 21, 24, 6, 3, 6)
  K.line(c, 13, 28, 22, 28, 30)
  K.line(c, 26, 22, 33, 22, 31)
  K.line(c, 28, 31, 35, 31, 30)
  K.px(c, 17, 21, 31)
  K.px(c, 18, 21, 31)
  K.px(c, 32, 28, 31)
  -- Small satellite droplet puddles
  K.ellipse(c, 10, 34, 3, 2, 6); K.px(c, 9, 33, 30)
  K.ellipse(c, 39, 19, 3, 2, 6); K.px(c, 38, 18, 30)
  K.save_sprite(c, "surf_water", { no_outline = true })
end

-- 3. surf_poison_mist (billowing low miasma clouds + rising toxic bubbles)
do
  local c = K.new(48, 48)
  local puffs = {
    { 15, 29, 9, 7, 16 },
    { 25, 31, 11, 8, 16 },
    { 34, 28, 8, 6, 16 },
    { 19, 22, 9, 7, 17 },
    { 30, 21, 9, 7, 17 },
    { 24, 17, 8, 6, 18 },
  }
  for _, p in ipairs(puffs) do
    K.ellipse(c, p[1], p[2], p[3], p[4], p[5])
  end
  -- Lighter drifting miasma wisps
  for _, p in ipairs({ { 16, 26, 6, 4, 19 }, { 25, 24, 7, 4, 20 }, { 32, 24, 5, 3, 19 }, { 22, 16, 5, 3, 20 } }) do
    K.ellipse(c, p[1], p[2], p[3], p[4], p[5])
  end
  -- Subtle speckled fade around bottom so floor peeks through
  for y = 13, 37 do
    for x = 7, 41 do
      if (x + y) % 3 == 0 and K.hash2(x, y, 2003) > 0.72 then
        K.erase(c, x, y)
      end
    end
  end
  -- Toxic bubbling highlights
  for _, b in ipairs({ { 16, 23, 22 }, { 27, 20, 22 }, { 33, 27, 21 }, { 22, 30, 21 } }) do
    K.ellipse(c, b[1], b[2], 2, 2, 18)
    K.px(c, b[1] - 1, b[2] - 1, b[3], true)
  end
  K.save_sprite(c, "surf_poison_mist", { no_outline = true })
end

-- 4. surf_spirit_spring (jade-cyan healing pool with stone rim + sparkle)
do
  local c = K.new(48, 48)
  -- Soft mossy stone rim
  K.ellipse(c, 24, 26, 19, 13, 8)
  K.ellipse(c, 24, 25, 18, 12, 10)
  K.ellipse(c, 24, 26, 15, 10, 17)
  K.ellipse(c, 24, 26, 13, 8, 19)
  K.ellipse(c, 24, 26, 10, 6, 30)
  K.ellipse(c, 24, 25, 7, 4, 21)
  -- Luminous rising spirit flecks & lotus rim buds
  K.line(c, 16, 24, 23, 24, 31, true)
  K.line(c, 27, 27, 33, 27, 30, true)
  K.ellipse(c, 13, 20, 2, 1.5, 29); K.px(c, 13, 19, 31, true)
  K.ellipse(c, 35, 31, 2, 1.5, 29); K.px(c, 35, 30, 31, true)
  -- Vertical qi shimmer motes
  for _, m in ipairs({ { 20, 14, 31 }, { 25, 10, 30 }, { 30, 16, 31 }, { 19, 20, 22 } }) do
    K.px(c, m[1], m[2], m[3], true)
    K.px(c, m[1], m[2] + 1, 30, true)
  end
  K.save_sprite(c, "surf_spirit_spring", { no_outline = true })
end

-- 5. surf_spirit_vein (glowing dragon-vein ley-lines etched into ground)
do
  local c = K.new(48, 48)
  -- Dark stone cracks radiating from a bright jade-gold heart
  K.line(c, 6, 24, 42, 24, 12)
  K.line(c, 24, 6, 24, 42, 12)
  K.line(c, 10, 12, 38, 36, 12)
  K.line(c, 38, 12, 10, 36, 12)
  -- Cyan/gold energy coursing along the fissures
  K.line(c, 8, 24, 40, 24, 30, true)
  K.line(c, 24, 8, 24, 40, 30, true)
  K.line(c, 13, 14, 35, 34, 14, true)
  K.line(c, 35, 14, 13, 34, 14, true)
  -- Central dragon-vein node crystal
  K.ellipse(c, 24, 24, 6, 6, 12)
  K.ellipse(c, 24, 24, 5, 5, 30, true)
  K.ellipse(c, 24, 24, 3, 3, 29, true)
  K.px(c, 23, 23, 31, true)
  K.px(c, 24, 23, 31, true)
  -- Node tips
  for _, tip in ipairs({ { 8, 24 }, { 40, 24 }, { 24, 8 }, { 24, 40 } }) do
    K.ellipse(c, tip[1], tip[2], 2, 2, 29, true)
    K.px(c, tip[1], tip[2], 31, true)
  end
  K.save_sprite(c, "surf_spirit_vein", { no_outline = true })
end

-- 6. surf_steam_fog (pale billowing steam curls)
do
  local c = K.new(48, 48)
  local clouds = {
    { 15, 29, 8, 6, 13 }, { 26, 30, 10, 7, 13 }, { 34, 27, 7, 5, 13 },
    { 18, 21, 9, 6, 14 }, { 29, 20, 9, 6, 14 }, { 23, 15, 7, 5, 15 },
    { 21, 24, 5, 4, 22 }, { 29, 23, 5, 3, 31 },
  }
  for _, p in ipairs(clouds) do
    K.ellipse(c, p[1], p[2], p[3], p[4], p[5])
  end
  for y = 10, 38 do
    for x = 6, 42 do
      if (x + y * 2) % 2 == 0 and K.hash2(x, y, 2006) > 0.52 then
        K.erase(c, x, y)
      end
    end
  end
  K.save_sprite(c, "surf_steam_fog", { no_outline = true })
end

-- 7. surf_ice_sheet (cracked translucent spirit-ice slab)
do
  local c = K.new(48, 48)
  local poly = { { 10, 16 }, { 24, 10 }, { 38, 15 }, { 41, 28 }, { 32, 38 }, { 14, 37 }, { 7, 27 } }
  K.fill_poly(c, poly, 5)
  K.fill_poly(c, { { 12, 18 }, { 24, 12 }, { 36, 17 }, { 38, 27 }, { 30, 35 }, { 15, 34 }, { 10, 26 } }, 15)
  -- Bright glacial facets
  K.fill_poly(c, { { 14, 18 }, { 24, 13 }, { 29, 21 }, { 17, 25 } }, 30)
  K.line(c, 16, 16, 26, 15, 31)
  K.line(c, 13, 21, 18, 21, 31)
  -- Sharp frost fractures
  K.line(c, 22, 14, 24, 25, 31)
  K.line(c, 24, 25, 35, 30, 31)
  K.line(c, 24, 25, 16, 33, 7)
  K.line(c, 24, 25, 32, 18, 7)
  K.line(c, 22, 14, 23, 25, 6)
  K.px(c, 33, 20, 31, true)
  K.px(c, 18, 30, 31, true)
  K.save_sprite(c, "surf_ice_sheet", { no_outline = true })
end

-- 8. surf_blood_puddle (organic dark crimson splatter with wet glint)
do
  local c = K.new(48, 48)
  K.ellipse(c, 23, 27, 14, 9, 24)
  K.ellipse(c, 29, 24, 9, 6, 24)
  K.ellipse(c, 17, 30, 8, 5, 24)
  K.ellipse(c, 24, 26, 11, 7, 25)
  K.ellipse(c, 22, 25, 7, 4, 26)
  -- Wet sheen highlight
  K.line(c, 17, 23, 22, 23, 27)
  K.px(c, 23, 24, 27)
  K.px(c, 29, 23, 27)
  -- Splatter droplets
  K.ellipse(c, 9, 24, 2, 2, 25)
  K.ellipse(c, 39, 29, 2.5, 1.8, 25)
  K.ellipse(c, 27, 38, 2, 1.5, 24)
  K.px(c, 13, 17, 26)
  K.px(c, 35, 16, 25)
  K.save_sprite(c, "surf_blood_puddle", { no_outline = true })
end

-- 9. surf_alcohol_spill (amber-gold spirit wine puddle)
do
  local c = K.new(48, 48)
  K.ellipse(c, 22, 26, 14, 9, 9)
  K.ellipse(c, 30, 29, 10, 6, 9)
  K.ellipse(c, 24, 26, 11, 7, 10)
  K.ellipse(c, 23, 25, 8, 5, 28)
  K.ellipse(c, 21, 24, 5, 3, 29)
  K.line(c, 18, 23, 22, 23, 31)
  K.px(c, 31, 28, 29)
  K.ellipse(c, 10, 31, 2.5, 1.8, 28); K.px(c, 10, 30, 31)
  K.ellipse(c, 37, 21, 2, 1.5, 28)
  K.save_sprite(c, "surf_alcohol_spill", { no_outline = true })
end

-- 10. surf_magma_pool (cooled basalt crust with glowing molten fissures)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 26, 19, 13, 1)
  K.ellipse(c, 24, 26, 17, 11, 24)
  K.ellipse(c, 24, 26, 14, 9, 27)
  K.ellipse(c, 24, 25, 10, 6, 28, true)
  K.ellipse(c, 24, 25, 6, 4, 29, true)
  -- Cooled dark basalt floating plates
  K.fill_poly(c, { { 12, 20 }, { 19, 18 }, { 20, 24 }, { 13, 26 } }, 2)
  K.fill_poly(c, { { 29, 18 }, { 36, 21 }, { 34, 27 }, { 27, 25 } }, 2)
  K.fill_poly(c, { { 17, 29 }, { 27, 30 }, { 25, 35 }, { 16, 33 } }, 1)
  -- Glowing lava cracks between plates
  K.line(c, 19, 24, 28, 23, 29, true)
  K.line(c, 21, 26, 25, 26, 31, true)
  K.px(c, 23, 24, 31, true)
  K.px(c, 32, 31, 28, true)
  K.px(c, 15, 28, 29, true)
  K.save_sprite(c, "surf_magma_pool", { no_outline = true })
end

-- 11. surf_frost_vent (dark jagged ice chasm exhaling cold cyan-white vapor)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 28, 16, 10, 4)
  K.ellipse(c, 24, 28, 12, 7, 2)
  K.ellipse(c, 24, 28, 8, 4, 0)
  -- Sharp crystal ice teeth rimming the vent
  local teeth = {
    { 11, 28, 15, 20, 19, 26 },
    { 19, 24, 24, 15, 28, 24 },
    { 28, 26, 33, 19, 36, 28 },
    { 14, 32, 18, 37, 23, 33 },
    { 26, 33, 31, 37, 35, 31 },
  }
  for _, t in ipairs(teeth) do
    K.fill_poly(c, { { t[1], t[2] }, { t[3], t[4] }, { t[5], t[6] } }, 30)
    K.px(c, t[3], t[4], 31, true)
  end
  -- Rising icy breath motes
  for _, m in ipairs({ { 18, 14, 31 }, { 24, 9, 30 }, { 29, 13, 31 }, { 22, 19, 31 } }) do
    K.px(c, m[1], m[2], m[3], true)
    K.px(c, m[1] + 1, m[2] + 1, 30, true)
  end
  K.save_sprite(c, "surf_frost_vent", { no_outline = true })
end

-- Helper: crisp corner brackets for low-profile Sect Facility floor markers
local function draw_corner_frame(c, col, hi)
  local d = 3
  local len = 9
  -- Top-left
  K.line(c, d, d, d + len, d, col); K.line(c, d, d, d, d + len, col); K.px(c, d, d, hi)
  -- Top-right
  K.line(c, 47 - d, d, 47 - d - len, d, col); K.line(c, 47 - d, d, 47 - d, d + len, col); K.px(c, 47 - d, d, hi)
  -- Bottom-left
  K.line(c, d, 47 - d, d + len, 47 - d, col); K.line(c, d, 47 - d, d, 47 - d - len, col); K.px(c, d, 47 - d, hi)
  -- Bottom-right
  K.line(c, 47 - d, 47 - d, 47 - d - len, 47 - d, col); K.line(c, 47 - d, 47 - d, 47 - d, 47 - d - len, col); K.px(c, 47 - d, 47 - d, hi)
end

-- 12. fac_spirit_field (bamboo corner markers + neat tilled jade soil rows)
do
  local c = K.new(48, 48)
  draw_corner_frame(c, 18, 22)
  for _, ry in ipairs({ 14, 22, 30, 38 }) do
    K.line(c, 9, ry, 39, ry, 9)
    K.line(c, 10, ry - 1, 38, ry - 1, 10)
    for sx = 12, 36, 6 do
      K.line(c, sx, ry - 1, sx - 1, ry - 4, 20)
      K.line(c, sx, ry - 1, sx + 1, ry - 4, 21)
      K.px(c, sx + 1, ry - 4, 22)
    end
  end
  K.save_sprite(c, "fac_spirit_field", { no_outline = true })
end

-- 13. fac_alchemy_hall (copper-gold bagua furnace floor seal)
do
  local c = K.new(48, 48)
  draw_corner_frame(c, 25, 29)
  K.ellipse(c, 24, 24, 15, 15, 25)
  K.ellipse(c, 24, 24, 13, 13, 0)
  K.erase(c, 24, 24)
  for y = 10, 38 do
    for x = 10, 38 do
      local dx = x - 24
      local dy = y - 24
      if dx * dx + dy * dy <= 12.5 * 12.5 then K.erase(c, x, y) end
    end
  end
  -- Glowing alchemy flame sigil at center
  K.fill_poly(c, { { 19, 30 }, { 24, 16 }, { 29, 30 } }, 27)
  K.fill_poly(c, { { 21, 30 }, { 24, 21 }, { 27, 30 } }, 29, true)
  K.px(c, 24, 25, 31, true)
  K.save_sprite(c, "fac_alchemy_hall", { no_outline = true })
end

-- 14. fac_forge_hall (iron-ember anvil floor emblem)
do
  local c = K.new(48, 48)
  draw_corner_frame(c, 28, 31)
  -- Anvil silhouette
  K.rect(c, 15, 20, 18, 5, 14)
  K.fill_poly(c, { { 11, 20 }, { 15, 20 }, { 15, 24 } }, 15)
  K.rect(c, 20, 25, 8, 5, 13)
  K.rect(c, 16, 30, 16, 4, 12)
  K.line(c, 15, 20, 32, 20, 31)
  -- Ember sparks
  for _, s in ipairs({ { 16, 15, 28 }, { 24, 13, 29 }, { 32, 16, 27 } }) do
    K.px(c, s[1], s[2], s[3], true)
  end
  K.save_sprite(c, "fac_forge_hall", { no_outline = true })
end

-- 15. fac_talisman_desk (vermilion talisman strip + ink brush sigil)
do
  local c = K.new(48, 48)
  draw_corner_frame(c, 30, 31)
  K.rect(c, 17, 10, 14, 28, 29)
  K.rect(c, 19, 12, 10, 24, 28)
  K.line(c, 24, 14, 24, 33, 25)
  K.line(c, 20, 17, 28, 17, 25)
  K.line(c, 21, 22, 27, 22, 25)
  K.line(c, 20, 28, 28, 28, 25)
  K.px(c, 24, 16, 31, true)
  K.save_sprite(c, "fac_talisman_desk", { no_outline = true })
end

-- 16. fac_protective_array (cyan-gold octagonal ward circle)
do
  local c = K.new(48, 48)
  draw_corner_frame(c, 29, 31)
  local pts = {
    { 24, 8 }, { 35, 13 }, { 40, 24 }, { 35, 35 },
    { 24, 40 }, { 13, 35 }, { 8, 24 }, { 13, 13 },
  }
  for i = 1, #pts do
    local a = pts[i]
    local b = pts[(i % #pts) + 1]
    K.line(c, a[1], a[2], b[1], b[2], 30, true)
    K.px(c, a[1], a[2], 29, true)
  end
  -- Inner diamond rune
  K.line(c, 24, 14, 34, 24, 29, true)
  K.line(c, 34, 24, 24, 34, 29, true)
  K.line(c, 24, 34, 14, 24, 29, true)
  K.line(c, 14, 24, 24, 14, 29, true)
  K.px(c, 24, 24, 31, true)
  K.save_sprite(c, "fac_protective_array", { no_outline = true })
end

-- 17. fac_guard_post (crossed bronze spears/halberds emblem)
do
  local c = K.new(48, 48)
  draw_corner_frame(c, 14, 31)
  K.line(c, 12, 36, 36, 12, 10)
  K.line(c, 13, 36, 37, 12, 28)
  K.line(c, 36, 36, 12, 12, 10)
  K.line(c, 35, 36, 11, 12, 28)
  -- Spearheads
  K.fill_poly(c, { { 36, 12 }, { 39, 9 }, { 33, 10 } }, 31)
  K.fill_poly(c, { { 12, 12 }, { 9, 9 }, { 15, 10 } }, 31)
  -- Center bronze medallion
  K.ellipse(c, 24, 24, 4, 4, 28)
  K.ellipse(c, 24, 24, 2, 2, 29)
  K.save_sprite(c, "fac_guard_post", { no_outline = true })
end

-- 18. fac_scripture_hall (unrolled jade scripture scroll emblem)
do
  local c = K.new(48, 48)
  draw_corner_frame(c, 22, 31)
  -- Scroll rollers
  K.rect(c, 9, 14, 4, 20, 28)
  K.rect(c, 35, 14, 4, 20, 28)
  K.rect(c, 13, 16, 22, 16, 31)
  K.rect(c, 14, 17, 20, 14, 22)
  -- Vertical ink brushwork columns
  for _, cx in ipairs({ 17, 21, 25, 29 }) do
    K.line(c, cx, 19, cx, 29, 16)
  end
  K.px(c, 11, 14, 29); K.px(c, 37, 14, 29)
  K.save_sprite(c, "fac_scripture_hall", { no_outline = true })
end
