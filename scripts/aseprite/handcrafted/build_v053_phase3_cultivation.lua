-- Phase 3 (v0.5.30): 4 handcrafted 48x48 sprites for Authentic Cultivation Rituals.
-- Exports directly to mods/core/sprites/ via draw_kit K.save_sprite:
--   1. manual_fragment_upper.png  (Torn pale-jade & gold upper scripture scroll)
--   2. manual_fragment_middle.png (Weathered bamboo-slip middle manual bound in crimson cord)
--   3. manual_fragment_lower.png  (Charred-edge indigo final fragment with vermilion wax seal)
--   4. heaven_mending_elixir.png  (Radiant white-jade lotus gourd brimming with golden-azure elixir)

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local K = dofile(this_dir() .. "/draw_kit.lua")

-- 1. manual_fragment_upper (48x48 torn pale-jade scroll fragment)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 41, 12, 2.5, 1)

  -- Upper wooden roller rod with gilded end caps
  K.rect(c, 10, 10, 28, 4, 8)
  K.rect(c, 11, 10, 26, 1, 28)
  K.rect(c, 8, 9, 3, 6, 28)
  K.rect(c, 37, 9, 3, 6, 28)
  K.px(c, 8, 9, 29, true)
  K.px(c, 38, 9, 29, true)

  -- Torn pale-jade & ivory parchment body with jagged lower tear
  for y = 14, 34 do
    for x = 13, 35 do
      local tear_y = 30 + ((x * 7) % 5)
      if y <= tear_y then
        local col = 29
        if x == 13 or x == 35 then col = 18
        elseif x == 14 or x == 34 then col = 20
        elseif y == 14 then col = 22
        elseif y >= tear_y - 1 then col = 28
        elseif x < 20 then col = 31
        end
        K.px(c, x, y, col)
      end
    end
  end

  -- Crisp vertical Dao calligraphy columns
  for _, cx in ipairs({ 19, 24, 29 }) do
    for y = 17, 27 do
      if (y + cx) % 3 ~= 0 then
        K.px(c, cx, y, 2)
        if y % 2 == 0 then K.px(c, cx + 1, y, 4) end
      end
    end
  end
  -- Corner jade border glow
  K.px(c, 16, 16, 30, true)
  K.px(c, 32, 16, 30, true)

  -- Small crimson ribbon tie on top roller
  K.line(c, 11, 14, 9, 21, 25)
  K.px(c, 9, 22, 26)

  K.save_sprite(c, "manual_fragment_upper", { no_outline = false })
end

-- 2. manual_fragment_middle (48x48 bamboo-slip middle manual bound in crimson silk)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 41, 13, 2.5, 1)

  -- 5 vertical weathered bamboo slips slightly fanned
  local slips = { 12, 17, 22, 27, 32 }
  for idx, sx in ipairs(slips) do
    local y0 = (idx == 1 or idx == 5) and 13 or 11
    local y1 = (idx == 3) and 38 or ((idx == 2 or idx == 4) and 36 or 34)
    for y = y0, y1 do
      for dx = 0, 3 do
        local col = (dx == 0) and 29 or ((dx == 3) and 16 or 22)
        if y == y0 then col = 31 elseif y == y1 then col = 8 end
        K.px(c, sx + dx, y, col)
      end
    end
    -- Vertical ink brush glyphs
    for y = y0 + 3, y1 - 3, 2 do
      if y ~= 19 and y ~= 20 and y ~= 29 and y ~= 30 then
        K.px(c, sx + 1, y, 1)
        if (y + idx) % 4 == 0 then K.px(c, sx + 2, y, 2) end
      end
    end
  end

  -- Two horizontal crimson silk binding cords
  K.rect(c, 11, 19, 26, 2, 25)
  K.rect(c, 12, 19, 24, 1, 26)
  K.rect(c, 11, 29, 26, 2, 25)
  K.rect(c, 12, 29, 24, 1, 26)
  -- Knotted gold bead center
  K.px(c, 24, 19, 29, true)
  K.px(c, 24, 29, 29, true)

  K.save_sprite(c, "manual_fragment_middle", { no_outline = false })
end

-- 3. manual_fragment_lower (48x48 charred-edge indigo fragment with vermilion wax seal)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 41, 12, 2.5, 1)

  -- Jagged top edge indigo scroll section + lower wooden roller
  for y = 13, 33 do
    for x = 13, 35 do
      local top_y = 13 + ((x * 5) % 5)
      if y >= top_y then
        local col = 4
        if y <= top_y + 1 then col = 1
        elseif x == 13 or x == 35 then col = 28
        elseif x < 20 then col = 6
        elseif x > 30 then col = 3
        end
        K.px(c, x, y, col)
      end
    end
  end
  -- Glowing pale-gold reversed meridian ink lines
  for _, cx in ipairs({ 18, 22 }) do
    for y = 18, 29 do
      if (y + cx) % 3 ~= 1 then
        K.px(c, cx, y, 29, true)
      end
    end
  end

  -- Lower wooden roller rod
  K.rect(c, 10, 33, 28, 4, 8)
  K.rect(c, 11, 33, 26, 1, 28)
  K.rect(c, 8, 32, 3, 6, 28)
  K.rect(c, 37, 32, 3, 6, 28)

  -- Glowing vermilion wax seal stamped at lower-right
  K.shaded_ellipse(c, 29.5, 25.5, 4.4, 4.4, 27, 25, 24)
  K.px(c, 28, 24, 29, true)
  K.px(c, 29, 25, 31, true)
  K.px(c, 30, 26, 29, true)

  K.save_sprite(c, "manual_fragment_lower", { no_outline = false })
end

-- 4. heaven_mending_elixir (48x48 luminous white-jade lotus gourd bottle)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 42, 10, 2.5, 1)

  -- Lower gourd bulb (radiant jade-white & gold shimmer)
  K.shaded_ellipse(c, 24, 30, 9.8, 9.5, 31, 23, 18)
  -- Liquid amber-gold elixir core glow inside
  K.ellipse(c, 24, 31, 5.2, 4.5, 28, false)
  K.ellipse(c, 23, 30, 2.8, 2.2, 29, true)
  K.px(c, 22, 29, 31, true)

  -- Golden lotus-petal cradle around base
  for dx = -7, 7, 3 do
    K.ellipse(c, 24 + dx, 37, 2.6, 2.4, (dx == 0) and 29 or 28)
  end

  -- Waist neck & red silk tassel cord
  K.rect(c, 20, 20, 8, 4, 22)
  K.rect(c, 19, 21, 10, 2, 25)
  K.px(c, 24, 21, 29, true)
  K.line(c, 28, 22, 32, 28, 25)
  K.px(c, 32, 29, 26)
  K.px(c, 33, 29, 24)

  -- Upper gourd bulb
  K.shaded_ellipse(c, 24, 16, 6.2, 5.5, 31, 22, 18)
  K.px(c, 21, 14, 31, true)
  K.px(c, 22, 13, 31, true)

  -- Gold crown stopper & floating qi sparkles
  K.rect(c, 21, 8, 6, 4, 28)
  K.rect(c, 22, 7, 4, 2, 29)
  K.px(c, 23, 6, 31, true)
  K.px(c, 13, 17, 31, true)
  K.px(c, 35, 19, 29, true)
  K.px(c, 15, 33, 30, true)

  K.save_sprite(c, "heaven_mending_elixir", { no_outline = false })
end
