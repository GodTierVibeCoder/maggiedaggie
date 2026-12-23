-- Phase 10: 8 pure handcrafted 48x48 terrain tiles using Xianlu's 32-color indexed palette.
-- ZERO AI image generation. Full-bleed seamless tiles use `no_outline=true`.

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local K = dofile(this_dir() .. "/draw_kit.lua")

-- 1. tile_bamboo_grove (dense layered jade/emerald bamboo culms & leafy canopy)
do
  local c = K.new(48, 48)
  for y = 0, 47 do
    for x = 0, 47 do
      local r = K.hash2(x, y, 1001)
      K.px(c, x, y, (r < 0.25) and 16 or ((r > 0.85) and 18 or 17))
    end
  end
  -- Soft ground shadows behind stalks
  for _, sx in ipairs({ 6, 15, 25, 34, 42 }) do
    K.rect(c, sx + 2, 0, 4, 48, 16)
  end
  -- Segmented bamboo stalks
  for _, st in ipairs({
    { 5, 3, 18, 20, 21 },
    { 14, 4, 19, 21, 22 },
    { 24, 3, 18, 20, 22 },
    { 33, 4, 19, 21, 23 },
    { 41, 3, 18, 20, 21 },
  }) do
    local sx, sw, shd, mid, hi = st[1], st[2], st[3], st[4], st[5]
    K.rect(c, sx, 0, sw, 48, mid)
    K.line(c, sx, 0, sx, 47, shd)
    if sw >= 4 then K.line(c, sx + 1, 0, sx + 1, 47, hi) else K.line(c, sx + 1, 0, sx + 1, 47, hi) end
    for ny = 6, 44, 12 do
      local oy = ny + (sx % 5)
      if oy < 47 then
        K.line(c, sx - 1, oy, sx + sw, oy, 16)
        K.line(c, sx, oy + 1, sx + sw - 1, oy + 1, 23)
      end
    end
  end
  -- Diagonal layered bamboo leaf sprays
  local leaves = {
    { 9, 8, 22, 20 }, { 20, 14, 21, 19 }, { 32, 6, 23, 21 },
    { 7, 26, 20, 18 }, { 27, 28, 22, 20 }, { 39, 22, 21, 19 },
    { 15, 38, 21, 18 }, { 36, 40, 22, 19 },
  }
  for _, lf in ipairs(leaves) do
    local lx, ly, lhi, lmid = lf[1], lf[2], lf[3], lf[4]
    K.line(c, lx - 5, ly + 2, lx + 5, ly - 2, lmid)
    K.line(c, lx - 4, ly + 1, lx + 4, ly - 2, lhi)
    K.line(c, lx - 2, ly - 1, lx + 5, ly + 4, lmid)
    K.line(c, lx - 1, ly, lx + 4, ly + 3, 18)
  end
  K.save_sprite(c, "tile_bamboo_grove", { no_outline = true })
end

-- 2. tile_tall_grass (lush swaying meadow grass with subtle spirit-dew flecks)
do
  local c = K.new(48, 48)
  for y = 0, 47 do
    for x = 0, 47 do
      local r = K.hash2(x, y, 1002)
      local col = 17
      if r < 0.18 then col = 16
      elseif r > 0.86 then col = 18
      elseif r > 0.97 then col = 19 end
      K.px(c, x, y, col)
    end
  end
  local tufts = {
    { 6, 10 }, { 19, 8 }, { 34, 12 }, { 42, 7 },
    { 11, 23 }, { 26, 21 }, { 39, 25 },
    { 5, 37 }, { 17, 35 }, { 30, 39 }, { 43, 36 },
  }
  for i, t in ipairs(tufts) do
    local tx, ty = t[1], t[2]
    K.line(c, tx, ty, tx - 2, ty - 5, 19)
    K.line(c, tx, ty, tx + 1, ty - 6, 20)
    K.line(c, tx + 1, ty, tx + 3, ty - 4, 18)
    if i % 3 == 0 then
      K.px(c, tx + 1, ty - 6, 22)
    end
    if i % 4 == 1 then
      K.px(c, tx - 2, ty - 5, 30)
    end
    K.line(c, tx - 1, ty + 1, tx + 2, ty + 1, 16)
  end
  K.save_sprite(c, "tile_tall_grass", { no_outline = true })
end

-- 3. tile_spirit_paddy (terraced irrigated jade herb/rice rows with timber dikes)
do
  local c = K.new(48, 48)
  -- Irrigated water base
  for y = 0, 47 do
    for x = 0, 47 do
      local r = K.hash2(x, y, 1003)
      K.px(c, x, y, (r < 0.16) and 14 or ((r > 0.90) and 30 or 18))
    end
  end
  -- Timber dike rim along top & bottom edges
  K.rect_bevel(c, 0, 0, 48, 4, 11, 9, 8)
  K.rect_bevel(c, 0, 44, 48, 4, 11, 9, 8)
  -- Shallow horizontal water reflection lines
  for _, wy in ipairs({ 10, 20, 30, 40 }) do
    K.line(c, 4, wy, 18, wy, 30)
    K.line(c, 26, wy + 1, 43, wy + 1, 22)
  end
  -- Neat spirit-rice / herb seedling rows
  for _, ry in ipairs({ 8, 16, 24, 32, 39 }) do
    for sx = 5, 42, 7 do
      local jx = sx + ((ry / 8) % 2) * 2
      K.line(c, jx, ry + 2, jx - 1, ry - 2, 20)
      K.line(c, jx, ry + 2, jx + 1, ry - 3, 21)
      K.line(c, jx + 1, ry + 2, jx + 2, ry - 1, 19)
      if ((sx + ry) % 14) == 0 then
        K.px(c, jx + 1, ry - 3, 29)
      else
        K.px(c, jx + 1, ry - 3, 23)
      end
    end
  end
  K.save_sprite(c, "tile_spirit_paddy", { no_outline = true })
end

-- 4. tile_lotus_pond (tranquil teal water, lily pads, blossoms & tiny gold koi)
do
  local c = K.new(48, 48)
  for y = 0, 47 do
    for x = 0, 47 do
      local r = K.hash2(x, y, 1004)
      K.px(c, x, y, (r < 0.20) and 4 or ((r > 0.90) and 30 or 14))
    end
  end
  K.bezier_ribbon(c, { 4, 18 }, { 12, 16 }, { 20, 18 }, 0.7, 0.4, 30, 14, 5, 10)
  K.bezier_ribbon(c, { 26, 36 }, { 34, 34 }, { 44, 36 }, 0.7, 0.4, 30, 14, 5, 10)
  -- Tiny swimming gold koi fish
  K.ellipse(c, 35, 14, 4.0, 1.8, 28)
  K.ellipse(c, 36, 13, 2.2, 1.0, 29)
  K.px(c, 31, 14, 29); K.px(c, 30, 13, 28); K.px(c, 30, 15, 28)
  -- Lily pads
  for _, pad in ipairs({ { 13, 14, 6.2, 4.6 }, { 25, 28, 7.0, 5.2 }, { 11, 36, 4.8, 3.6 } }) do
    K.ellipse(c, pad[1], pad[2] + 1, pad[3], pad[4], 16)
    K.ellipse(c, pad[1], pad[2], pad[3], pad[4], 19)
    K.ellipse(c, pad[1] - 1, pad[2] - 1, pad[3] * 0.55, pad[4] * 0.55, 21)
    K.line(c, pad[1], pad[2], pad[1] + pad[3], pad[2], 14)
  end
  -- Pale pink/cream lotus blossoms
  for _, fl in ipairs({ { 25, 27 }, { 13, 13 } }) do
    K.ellipse(c, fl[1], fl[2], 3.4, 2.4, 26)
    K.ellipse(c, fl[1], fl[2] - 1, 2.6, 1.8, 27)
    K.ellipse(c, fl[1], fl[2] - 1, 1.4, 1.0, 31)
    K.px(c, fl[1], fl[2] - 1, 29)
  end
  K.save_sprite(c, "tile_lotus_pond", { no_outline = true })
end

-- 5. tile_cliff_edge (sheer dark-slate cliff rim dropping into misty clouds)
do
  local c = K.new(48, 48)
  -- Lower misty cloud chasm
  for y = 0, 47 do
    for x = 0, 47 do
      local r = K.hash2(x, y, 1005)
      local col = 1
      if y >= 30 then
        col = (r < 0.25) and 2 or ((r > 0.78) and 14 or 4)
      elseif y >= 14 then
        col = (r < 0.30) and 0 or ((r > 0.80) and 3 or 2)
      else
        col = (r < 0.16) and 8 or ((r > 0.84) and 11 or 9)
      end
      K.px(c, x, y, col)
    end
  end
  -- Jagged upper cliff rim lip
  for x = 0, 47 do
    local edge = 12 + math.floor(math.sin(x * 0.28) * 2.5)
    K.line(c, x, 0, x, edge - 2, 10)
    K.px(c, x, edge - 1, 12)
    K.px(c, x, edge, 8)
    K.line(c, x, edge + 1, x, edge + 4, 3)
  end
  -- Vertical rock striations down the drop face
  for _, rx in ipairs({ 6, 14, 21, 30, 38, 44 }) do
    K.line(c, rx, 15, rx + 1, 31, 4)
    K.line(c, rx + 2, 16, rx + 2, 29, 0)
  end
  -- Swirling pale cloud bank in the abyss
  K.ellipse(c, 13, 39, 10, 4.5, 13)
  K.ellipse(c, 31, 37, 12, 5.2, 14)
  K.ellipse(c, 18, 41, 13, 4.0, 23)
  K.ellipse(c, 35, 42, 11, 3.8, 30)
  K.save_sprite(c, "tile_cliff_edge", { no_outline = true })
end

-- 6. tile_dirt_trail (warm packed earth trail with pebbles & grassy border flecks)
do
  local c = K.new(48, 48)
  for y = 0, 47 do
    for x = 0, 47 do
      local r = K.hash2(x, y, 1006)
      local dist = math.abs(x - 24)
      local col = 10
      if dist > 19 and r < 0.55 then
        col = (r < 0.25) and 17 or 18
      elseif r < 0.14 then
        col = 8
      elseif r < 0.34 then
        col = 9
      elseif r > 0.88 then
        col = 11
      end
      K.px(c, x, y, col)
    end
  end
  -- Scattered stepping pebbles & subtle cart wheel ruts
  for _, p in ipairs({ { 9, 8 }, { 18, 15 }, { 32, 11 }, { 13, 27 }, { 28, 31 }, { 37, 22 }, { 22, 41 } }) do
    K.ellipse(c, p[1], p[2], 2.0, 1.3, 12)
    K.px(c, p[1] - 1, p[2] - 1, 15)
    K.px(c, p[1] + 1, p[2] + 1, 8)
  end
  for y = 0, 47 do
    if K.hash2(14, y, 1016) > 0.25 then K.px(c, 14, y, 8) end
    if K.hash2(33, y, 1026) > 0.25 then K.px(c, 33, y, 8) end
  end
  K.save_sprite(c, "tile_dirt_trail", { no_outline = true })
end

-- 7. tile_timber_fence (3/4 Chinese lattice-post timber fence over soft earth/grass)
do
  local c = K.new(48, 48)
  for y = 0, 47 do
    for x = 0, 47 do
      local r = K.hash2(x, y, 1007)
      K.px(c, x, y, (r < 0.22) and 16 or ((r > 0.82) and 18 or 17))
    end
  end
  -- Soft ground shadow under rails
  K.rect(c, 0, 34, 48, 5, 16)
  -- Horizontal timber rails
  K.rect_bevel(c, 0, 14, 48, 5, 11, 9, 8)
  K.rect_bevel(c, 0, 26, 48, 5, 11, 9, 8)
  -- Vertical pickets / lattice slats
  for px = 2, 46, 10 do
    K.rect_bevel(c, px, 10, 4, 26, 11, 10, 8)
    K.line(c, px, 9, px + 3, 9, 12)
  end
  -- Heavy corner/anchor post caps
  for _, hx in ipairs({ 0, 22, 42 }) do
    K.rect_bevel(c, hx, 6, 6, 32, 28, 9, 8)
    K.rect(c, hx, 5, 6, 3, 12)
    K.line(c, hx, 5, hx + 5, 5, 15)
  end
  K.save_sprite(c, "tile_timber_fence", { no_outline = true })
end

-- 8. tile_stone_steps (carved horizontal Chinese temple stairs with side shadow rails)
do
  local c = K.new(48, 48)
  for step = 0, 3 do
    local y0 = step * 12
    -- Tread (sunlit flat stone)
    K.rect(c, 0, y0, 48, 8, 13)
    K.line(c, 0, y0, 47, y0, 15)
    K.line(c, 0, y0 + 1, 47, y0 + 1, 14)
    -- Riser (vertical darker shadow face)
    K.rect(c, 0, y0 + 8, 48, 4, 9)
    K.line(c, 0, y0 + 8, 47, y0 + 8, 10)
    K.line(c, 0, y0 + 11, 47, y0 + 11, 8)
    -- Individual block joints staggered per stair
    local off = (step % 2) * 8
    for bx = 12 + off, 44, 16 do
      K.line(c, bx, y0, bx, y0 + 11, 8)
      K.line(c, bx + 1, y0, bx + 1, y0 + 7, 14)
    end
  end
  -- Subtle side stone curb railings
  K.rect(c, 0, 0, 4, 48, 11)
  K.line(c, 3, 0, 3, 47, 8)
  K.rect(c, 44, 0, 4, 48, 11)
  K.line(c, 44, 0, 44, 47, 8)
  -- Sparse stone grain
  for y = 0, 47 do
    for x = 4, 43 do
      local r = K.hash2(x, y, 1008)
      if r < 0.04 then K.px(c, x, y, 8) end
    end
  end
  K.save_sprite(c, "tile_stone_steps", { no_outline = true })
end

print("Exported 8 Phase 10 terrain tiles successfully.")
