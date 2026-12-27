-- Phase 5 (v0.5.30): 6 handcrafted 48x48 sprites for Wulin Dahui, Four Arts, Festivals & Legacy.
-- Exports directly to mods/core/sprites/ via draw_kit K.save_sprite:
--   1. furn_weiqi_board.png          (Carved stone Weiqi board on cypress legs w/ black & white stones)
--   2. furn_guqin_stand.png          (Rosewood stand w/ 7-string frost-jade Guqin & bronze incense burner)
--   3. furn_sky_lantern.png          (Warm amber Kongming sky lantern over timber stand)
--   4. furn_ghost_market_stall.png   (Obsidian-indigo Ghost Market stall w/ spectral jade lanterns)
--   5. furn_inheritance_cave_gate.png (Mossy cliffside stone gate w/ sword marks & jade seal)
--   6. hidden_sweeper_monk.png       (Lean 3/4 humble gray-robed sweeper monk leaning on bamboo broom)

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local K = dofile(this_dir() .. "/draw_kit.lua")

-- 1. furn_weiqi_board (48x48 carved stone Weiqi/Go board on cypress legs)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 42, 16, 3.0, 1)

  -- Four stout cypress table legs
  K.rect(c, 10, 31, 4, 11, 8)
  K.rect(c, 11, 31, 2, 10, 9)
  K.rect(c, 34, 31, 4, 11, 7)
  K.rect(c, 35, 31, 1, 10, 8)
  K.rect(c, 16, 35, 3, 5, 7)
  K.rect(c, 29, 35, 3, 5, 7)
  -- Lower cross-brace
  K.rect(c, 13, 35, 22, 2, 8)

  -- Thick carved stone slab edge (front face)
  K.rect(c, 7, 25, 34, 7, 16)
  K.rect(c, 8, 26, 32, 5, 6)
  K.rect(c, 8, 30, 32, 1, 4)

  -- Top isometric-ish stone Go board surface
  for y = 13, 25 do
    local inset = math.floor((25 - y) * 0.4)
    for x = 7 + inset, 40 - inset do
      local col = (y < 16) and 22 or ((x < 22) and 21 or 16)
      if x == 7 + inset or x == 40 - inset or y == 13 or y == 25 then
        col = 5
      end
      K.px(c, x, y, col)
    end
  end
  -- Grid lines carved in dark ink
  for _, gy in ipairs({ 16, 19, 22 }) do
    local inset = math.floor((25 - gy) * 0.4)
    K.line(c, 9 + inset, gy, 38 - inset, gy, 3)
  end
  for _, gx in ipairs({ 16, 20, 24, 28, 32 }) do
    K.line(c, gx, 14, gx, 24, 3)
  end

  -- Black & white jade Go stones scattered in a crisp tactical shape
  local white_stones = { {17, 16}, {21, 19}, {28, 16}, {24, 22}, {30, 22} }
  local black_stones = { {20, 16}, {24, 19}, {27, 19}, {18, 22}, {31, 18} }
  for _, s in ipairs(white_stones) do
    K.rect(c, s[1], s[2], 2, 2, 31)
    K.px(c, s[1], s[2], 31, true)
  end
  for _, s in ipairs(black_stones) do
    K.rect(c, s[1], s[2], 2, 2, 1)
    K.px(c, s[1], s[2], 5)
  end

  -- Two tiny lacquer stone bowls beside corners
  K.ellipse(c, 8, 21, 2.5, 2.0, 24)
  K.px(c, 8, 20, 31)
  K.ellipse(c, 40, 21, 2.5, 2.0, 8)
  K.px(c, 40, 20, 2)

  K.save_sprite(c, "furn_weiqi_board", { no_outline = false })
end

-- 2. furn_guqin_stand (48x48 rosewood table holding 7-string frost-jade Guqin)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 42, 18, 2.8, 1)

  -- Rosewood trestle legs
  K.rect(c, 9, 27, 3, 15, 24)
  K.rect(c, 10, 27, 1, 14, 25)
  K.rect(c, 36, 27, 3, 15, 24)
  K.rect(c, 37, 27, 1, 14, 8)
  K.rect(c, 11, 35, 26, 2, 8)

  -- Long scholar's table top
  K.rect(c, 5, 22, 38, 6, 24)
  K.rect(c, 6, 22, 36, 2, 9)
  K.rect(c, 6, 26, 36, 1, 7)

  -- Frost-jade 7-string Guqin zither body resting on top
  K.rect(c, 7, 17, 31, 5, 19)
  K.rect(c, 8, 17, 29, 2, 21)
  K.rect(c, 10, 17, 24, 1, 30)
  -- Curved waist notches
  K.px(c, 31, 17, 0)
  K.px(c, 32, 17, 0)
  K.px(c, 37, 18, 18)
  -- Gold fret studs (hui)
  for _, fx in ipairs({ 11, 15, 19, 23, 27, 31, 34 }) do
    K.px(c, fx, 18, 29, true)
  end
  -- 3 crisp horizontal silk strings
  K.line(c, 8, 19, 36, 19, 31)
  K.line(c, 8, 20, 36, 20, 22)

  -- Crimson silk tassel hanging from left end
  K.line(c, 8, 22, 7, 32, 25)
  K.px(c, 7, 33, 26, true)

  -- Small bronze incense burner on right corner + rising wisp
  K.rect(c, 39, 17, 5, 5, 28)
  K.rect(c, 40, 18, 3, 2, 24)
  K.px(c, 41, 15, 31, true)
  K.px(c, 42, 13, 22)
  K.px(c, 41, 11, 31)

  K.save_sprite(c, "furn_guqin_stand", { no_outline = false })
end

-- 3. furn_sky_lantern (48x48 warm amber-gold Kongming lantern over timber stand)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 43, 10, 2.2, 1)

  -- Slender bamboo stand base below floating lantern
  K.rect(c, 19, 40, 10, 3, 8)
  K.rect(c, 23, 30, 2, 11, 8)
  K.line(c, 20, 41, 23, 35, 9)
  K.line(c, 28, 41, 25, 35, 9)

  -- Floating paper Kongming sky lantern dome (y = 6..27, x = 14..34)
  for y = 6, 27 do
    local t = (y - 6) / 21.0
    local half_w = 5.5 + math.sin(t * 2.15) * 6.0
    local x0 = math.floor(24 - half_w + 0.5)
    local x1 = math.floor(24 + half_w + 0.5)
    for x = x0, x1 do
      local dx = math.abs(x - 24)
      local col = 28
      if y <= 8 then
        col = 25
      elseif y >= 25 then
        col = 24
      elseif dx <= 3 and y >= 15 and y <= 23 then
        col = 31
      elseif dx <= 6 and y >= 12 and y <= 24 then
        col = 29
      elseif x == x0 or x == x1 then
        col = 26
      end
      K.px(c, x, y, col)
    end
  end
  -- Bamboo vertical ribs on lantern
  K.line(c, 19, 9, 19, 24, 24)
  K.line(c, 29, 9, 29, 24, 24)
  -- Warm ember core glints (small crisp pixels only)
  K.px(c, 24, 20, 31, true)
  K.px(c, 23, 21, 29, true)
  K.px(c, 25, 21, 29, true)
  -- Tiny floating spark wisps around lantern
  K.px(c, 12, 14, 29, true)
  K.px(c, 36, 12, 29, true)
  K.px(c, 15, 7, 28, true)

  -- Vermilion silk wish tag dangling beneath lantern
  K.line(c, 24, 27, 24, 34, 25)
  K.rect(c, 22, 31, 4, 4, 25)
  K.px(c, 23, 32, 29, true)

  K.save_sprite(c, "furn_sky_lantern", { no_outline = false })
end

-- 4. furn_ghost_market_stall (48x48 obsidian-indigo midnight stall w/ spectral jade lanterns)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 43, 18, 2.8, 1)

  -- Dark wooden stall posts
  K.rect(c, 8, 15, 3, 27, 3)
  K.rect(c, 37, 15, 3, 27, 3)
  K.rect(c, 9, 15, 1, 27, 5)

  -- Lacquered relic counter
  K.rect(c, 7, 29, 34, 12, 2)
  K.rect(c, 8, 28, 32, 3, 5)
  K.rect(c, 9, 32, 30, 7, 3)
  -- Draped midnight indigo cloth banner w/ faint jade sigil
  K.rect(c, 16, 31, 16, 9, 13)
  K.rect(c, 22, 33, 4, 5, 19)
  K.px(c, 24, 34, 30, true)

  -- Curved pagoda canopy roof (obsidian & indigo slate)
  for y = 7, 16 do
    local flare = (y >= 13) and (y - 12) * 2 or 0
    local x0 = 10 - flare
    local x1 = 38 + flare
    for x = x0, x1 do
      local col = (y <= 9) and 5 or ((y % 2 == 0) and 2 or 13)
      if y == 16 then col = 18 end
      K.px(c, x, y, col)
    end
  end
  -- Upturned spectral roof eaves
  K.px(c, 3, 14, 19, true)
  K.px(c, 44, 14, 19, true)

  -- Two hanging spectral jade lanterns flanking the stall
  for _, lx in ipairs({ 11, 36 }) do
    K.line(c, lx, 16, lx, 19, 5)
    K.rect(c, lx - 2, 19, 5, 6, 19)
    K.rect(c, lx - 1, 20, 3, 4, 30)
    K.px(c, lx, 21, 31, true)
  end

  -- Relic phial & jade mask on counter
  K.rect(c, 16, 25, 3, 3, 25)
  K.px(c, 17, 24, 29, true)
  K.rect(c, 29, 25, 4, 3, 31)
  K.px(c, 30, 26, 26)

  K.save_sprite(c, "furn_ghost_market_stall", { no_outline = false })
end

-- 5. furn_inheritance_cave_gate (48x48 mossy cliffside gate w/ glowing sword marks & jade keystone)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 43, 19, 2.8, 1)

  -- Rugged mossy cliff stone arch surrounding dark sealed cavern
  for y = 6, 42 do
    local inset = (y < 14) and math.floor((14 - y) * 0.9) or 0
    for x = 5 + inset, 42 - inset do
      local dx = x - 24
      local dy = y - 27
      local in_door = (math.abs(dx) <= 9 and y >= 22) or (dx * dx + dy * dy * 1.4 <= 90 and y < 27 and y >= 17)
      if in_door then
        K.px(c, x, y, (y > 35 or math.abs(dx) > 7) and 1 or 2)
      else
        local col = ((x * 3 + y * 5) % 11 == 0) and 18 or (((x + y) % 5 == 0) and 5 or 6)
        if y <= 9 then col = 19 end
        if x < 14 and y > 18 then col = 4 end
        K.px(c, x, y, col)
      end
    end
  end

  -- Engraved lintel beam with golden sword-scar marks
  K.rect(c, 13, 12, 22, 4, 4)
  K.line(c, 16, 13, 21, 14, 28)
  K.line(c, 26, 14, 32, 13, 28)
  -- Glowing jade keystone seal
  K.rect(c, 22, 11, 4, 5, 20)
  K.px(c, 23, 12, 30, true)
  K.px(c, 24, 13, 31, true)

  -- Diagonal sword-intent scars glowing faintly across the sealed stone mouth
  K.line(c, 18, 25, 29, 36, 30)
  K.px(c, 21, 28, 31, true)
  K.px(c, 26, 33, 31, true)
  K.line(c, 28, 24, 19, 33, 20)

  -- Hanging mossy vines
  K.line(c, 11, 10, 10, 21, 19)
  K.line(c, 37, 11, 38, 23, 18)

  K.save_sprite(c, "furn_inheritance_cave_gate", { no_outline = false })
end

-- 6. hidden_sweeper_monk (48x48 lean 3/4 humble gray-robed sweeper monk w/ bamboo broom)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 43, 10, 2.2, 1)

  -- Simple cloth sandals peeking below hem
  K.rect(c, 18, 40, 4, 2, 8)
  K.rect(c, 25, 40, 4, 2, 8)

  -- Lean humble ash-gray monastic robe (deliberately unassuming, zero glow aura)
  for y = 20, 40 do
    local w = 5 + math.floor((y - 20) * 0.25)
    for x = 23 - w, 24 + w do
      local col = 6
      if x < 21 then col = 16
      elseif x > 26 then col = 5 end
      if y == 28 or y == 29 then col = 4 end
      K.px(c, x, y, col)
    end
  end
  -- Crossed patched collar lapel
  K.line(c, 20, 20, 26, 26, 4)
  K.line(c, 27, 20, 23, 24, 5)
  -- Simple hemp sash
  K.rect(c, 17, 28, 14, 2, 8)
  K.px(c, 24, 28, 9)

  -- Humble weathered shaved head slightly bowed
  K.ellipse(c, 23, 14, 5.2, 5.6, 22)
  K.ellipse(c, 22, 12, 3.8, 3.2, 31)
  -- Serene closed eyes & faint kind smile
  K.line(c, 20, 15, 22, 15, 2)
  K.line(c, 25, 15, 27, 15, 2)
  K.line(c, 22, 18, 25, 18, 8)
  -- Tiny prayer beads at neck
  K.px(c, 21, 20, 8)
  K.px(c, 23, 21, 8)
  K.px(c, 25, 20, 8)

  -- Hands gripping a tall worn bamboo broom leaning diagonally
  K.line(c, 34, 8, 29, 36, 9)
  K.line(c, 35, 8, 30, 36, 8)
  K.rect(c, 28, 24, 4, 3, 22)
  -- Broom bristle fan touching courtyard floor
  for dy = 0, 6 do
    local spread = 2 + math.floor(dy * 0.8)
    for dx = -spread, spread do
      local bx = 29 + dx
      local by = 36 + dy
      local col = ((dx + dy) % 2 == 0) and 28 or 9
      K.px(c, bx, by, col)
    end
  end

  K.save_sprite(c, "hidden_sweeper_monk", { no_outline = false })
end
