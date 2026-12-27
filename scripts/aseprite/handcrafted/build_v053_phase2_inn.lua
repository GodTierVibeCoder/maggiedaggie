-- Phase 2 (v0.5.30): 4 handcrafted 48x48 sprites for the Rainy Inn, Teahouse Theater & Live Storyteller.
-- Exports directly to mods/core/sprites/ via draw_kit K.save_sprite:
--   1. storyteller.png           (Lean 3/4 Jianghu shuoshu storyteller with fan & xingmu clapper)
--   2. furn_storyteller_drum.png (Crimson-draped speaking table, flat story drum, clapper & tea cup)
--   3. furn_tavern_stool.png     (Classic square mortise-and-tenon oak tavern stool)
--   4. furn_clay_wine_jar.png    (Round earthenware spirit-wine jar with red cloth seal & calligraphy slip)

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local K = dofile(this_dir() .. "/draw_kit.lua")

-- 1. storyteller (48x48 lean 3/4 Jianghu scholar-storyteller)
do
  local c = K.new(48, 48)

  -- Ground shadow
  K.ellipse(c, 24, 42, 9.5, 2.5, 1)

  -- Boots
  K.rect(c, 19, 39, 4, 3, 2)
  K.rect(c, 25, 39, 4, 3, 2)
  K.px(c, 20, 40, 8)
  K.px(c, 26, 40, 8)

  -- Flowing scholar robe (lean 3/4 indigo-slate silhouette)
  for y = 21, 39 do
    local t = (y - 21) / 18.0
    local half_w = 5.5 + t * 3.8
    local cx = 24
    for x = math.floor(cx - half_w), math.ceil(cx + half_w) do
      local nx = (x - cx) / math.max(half_w, 1)
      local col = 4
      if nx < -0.35 then col = 6
      elseif nx > 0.45 then col = 2
      elseif (x + y) % 5 == 0 and y > 28 then col = 3
      end
      K.px(c, x, y, col)
    end
  end
  -- Cream inner lapel & crossed scholar collar
  K.line(c, 21, 20, 25, 27, 29)
  K.line(c, 22, 20, 26, 26, 31)
  K.line(c, 27, 20, 24, 25, 29)
  -- Bottom robe hem trim
  for x = 16, 32 do
    K.px(c, x, 39, 3)
    if x % 2 == 0 then K.px(c, x, 38, 14) end
  end

  -- Jade waist sash & hanging knot
  K.rect(c, 18, 27, 12, 3, 18)
  K.rect(c, 19, 27, 10, 1, 20)
  K.px(c, 23, 28, 28)
  K.px(c, 24, 28, 29)
  K.line(c, 23, 30, 22, 34, 18)
  K.px(c, 22, 35, 20)

  -- Left sleeve raised holding crisp half-open ivory paper folding fan
  K.thick_line(c, 19, 22, 13, 24, 2.2, 6)
  K.thick_line(c, 13, 24, 12, 20, 1.7, 4)
  -- Hand
  K.ellipse(c, 12, 19, 1.5, 1.5, 29)
  -- Classic pale ivory folding fan wedge with bamboo ribs and dark ink mountain stroke
  for a = -2.25, -1.05, 0.06 do
    for r = 3, 10 do
      local fx = 12 + math.cos(a) * r
      local fy = 19 + math.sin(a) * r
      local col = 31
      if r >= 9.3 then col = 29
      elseif r <= 4.0 then col = 8
      end
      K.px(c, fx, fy, col)
    end
  end
  -- Outer bamboo frame edges & crisp radial fan ribs
  K.line(c, 12, 19, 12 + math.cos(-2.25) * 10, 19 + math.sin(-2.25) * 10, 8)
  K.line(c, 12, 19, 12 + math.cos(-1.05) * 10, 19 + math.sin(-1.05) * 10, 8)
  K.line(c, 12, 19, 12 + math.cos(-1.65) * 9, 19 + math.sin(-1.65) * 9, 14)
  K.px(c, 11, 13, 2)
  K.px(c, 12, 12, 2)
  K.px(c, 13, 13, 2)

  -- Right sleeve holding rosewood xingmu clapper block
  K.thick_line(c, 29, 22, 34, 26, 2.2, 4)
  K.thick_line(c, 34, 26, 35, 29, 1.7, 2)
  K.ellipse(c, 35, 29, 1.6, 1.6, 29)
  -- Rosewood clapper tilted up
  K.thick_line(c, 35, 29, 38, 22, 1.3, 24)
  K.line(c, 35, 28, 37, 22, 26)
  K.px(c, 38, 21, 29, true)

  -- Head & neck
  K.rect(c, 22, 18, 4, 3, 28)
  K.shaded_ellipse(c, 24, 14, 4.6, 4.8, 31, 29, 28)
  -- Distinguished scholar brows, eyes & small goatee
  K.px(c, 22, 13, 1)
  K.px(c, 23, 13, 1)
  K.px(c, 26, 13, 1)
  K.px(c, 22, 14, 0)
  K.px(c, 26, 14, 0)
  K.px(c, 24, 16, 25)
  -- Wispy silver-slate goatee
  K.line(c, 24, 18, 24, 21, 14)
  K.px(c, 23, 18, 13)
  K.px(c, 25, 18, 13)

  -- Scholar hair bun & traditional gauze cap (guan) with jade hairpin
  K.shaded_ellipse(c, 24, 10, 5.2, 2.4, 3, 2, 1)
  K.shaded_ellipse(c, 24, 7.5, 2.6, 2.4, 4, 2, 1)
  K.line(c, 19, 8, 29, 8, 20)
  K.px(c, 29, 8, 30, true)
  K.px(c, 20, 8, 22)

  K.save_sprite(c, "storyteller", { no_outline = false })
end

-- 2. furn_storyteller_drum (48x48 crimson-draped shuoshu speaking table & drum)
do
  local c = K.new(48, 48)

  -- Ground shadow
  K.ellipse(c, 24, 40, 17, 4, 1)

  -- Table legs behind cloth
  K.rect(c, 9, 34, 3, 7, 2)
  K.rect(c, 36, 34, 3, 7, 2)

  -- Draped crimson brocade cloth skirt
  K.rect(c, 9, 23, 30, 15, 24)
  for y = 24, 36 do
    for x = 10, 37 do
      local col = 25
      if x < 14 then col = 26
      elseif x > 33 then col = 24
      elseif (x == 16 or x == 31) then col = 24
      end
      K.px(c, x, y, col)
    end
  end
  -- Gold cloud-frame embroidery & diamond medallion
  K.rect(c, 11, 25, 26, 1, 28)
  K.rect(c, 11, 35, 26, 1, 28)
  K.rect(c, 11, 25, 1, 11, 28)
  K.rect(c, 36, 25, 1, 11, 28)
  K.ellipse(c, 24, 30, 4.2, 3.2, 24)
  K.ellipse(c, 24, 30, 3.0, 2.2, 28)
  K.ellipse(c, 24, 30, 1.8, 1.2, 26)
  K.px(c, 24, 30, 29, true)

  -- Lacquered mahogany tabletop (3/4 angled top)
  K.rect(c, 7, 17, 34, 7, 8)
  K.rect(c, 8, 18, 32, 4, 10)
  K.rect(c, 9, 18, 30, 1, 28)
  K.rect(c, 7, 23, 34, 1, 2)

  -- Flat wooden story drum (shuoshu gu) resting on angled tripod frame
  K.line(c, 13, 21, 17, 13, 2)
  K.line(c, 24, 21, 20, 13, 2)
  K.shaded_ellipse(c, 18.5, 14, 6.2, 4.5, 26, 24, 2)
  K.shaded_ellipse(c, 18.5, 13, 4.8, 3.4, 31, 29, 28)
  -- Taiji / swirl drum emblem
  K.px(c, 18, 12, 25)
  K.px(c, 19, 13, 25)
  K.px(c, 17, 14, 2)
  -- Drumstick resting across rim
  K.line(c, 13, 18, 23, 11, 8)
  K.px(c, 23, 11, 29)

  -- Rosewood xingmu clapper block on right side of table
  K.rect(c, 26, 17, 7, 3, 24)
  K.rect(c, 26, 16, 7, 1, 26)
  K.px(c, 27, 16, 28)

  -- Celadon teacup with faint steam wisp
  K.rect(c, 34, 16, 4, 4, 18)
  K.rect(c, 34, 16, 4, 1, 22)
  K.px(c, 35, 17, 20)
  K.px(c, 35, 13, 31, true)
  K.px(c, 36, 11, 30, true)

  K.save_sprite(c, "furn_storyteller_drum", { no_outline = false })
end

-- 3. furn_tavern_stool (48x48 classic square mortise-and-tenon oak stool)
do
  local c = K.new(48, 48)

  -- Ground shadow
  K.ellipse(c, 24, 39, 12, 3.2, 1)

  -- Back legs
  K.rect(c, 16, 24, 3, 13, 2)
  K.rect(c, 29, 24, 3, 13, 2)

  -- Side horizontal stretchers (classic Chinese tenon joinery)
  K.rect(c, 15, 32, 18, 2, 8)
  K.rect(c, 16, 32, 16, 1, 10)
  K.rect(c, 17, 28, 14, 2, 2)

  -- Front legs (brighter warm oak bevel)
  K.rect(c, 13, 23, 4, 16, 8)
  K.rect(c, 13, 23, 1, 15, 10)
  K.rect(c, 31, 23, 4, 16, 8)
  K.rect(c, 31, 23, 1, 15, 10)

  -- Apron rail under seat
  K.rect(c, 13, 22, 22, 3, 2)
  K.rect(c, 14, 22, 20, 1, 8)

  -- Square beveled wooden seat (3/4 perspective)
  for y = 14, 22 do
    local t = (y - 14) / 8.0
    local pad = math.floor((1.0 - t) * 2.5)
    for x = 11 + pad, 36 - pad do
      local col = 10
      if y == 14 then col = 29
      elseif y == 15 then col = 28
      elseif y == 22 then col = 2
      elseif y == 21 then col = 8
      elseif (x == 19 or x == 28) then col = 8
      elseif x < 16 then col = 28
      end
      K.px(c, x, y, col)
    end
  end
  -- Carved finger-lift slot in center of seat
  K.rect(c, 22, 17, 4, 2, 1)
  K.px(c, 23, 17, 2)

  K.save_sprite(c, "furn_tavern_stool", { no_outline = false })
end

-- 4. furn_clay_wine_jar (48x48 sealed earthenware Nuerhong spirit-wine jar)
do
  local c = K.new(48, 48)

  -- Ground shadow
  K.ellipse(c, 24, 40, 11.5, 3.2, 1)

  -- Rounded glazed earthenware belly
  K.shaded_ellipse(c, 24, 28, 11.5, 12.0, 28, 10, 2)
  -- Subtle horizontal lathe throwing grooves
  for x = 15, 33 do
    if (x % 2 == 0) then K.px(c, x, 24, 8) end
    if (x % 3 == 0) then K.px(c, x, 32, 8) end
  end
  -- Crisp ceramic specular highlight crescent on upper left belly
  K.line(c, 16, 22, 15, 27, 29)
  K.line(c, 17, 21, 16, 24, 31)
  K.px(c, 18, 20, 31)

  -- Flat dark stoneware base ring
  K.rect(c, 17, 38, 14, 2, 2)
  K.rect(c, 18, 39, 12, 1, 1)

  -- Tapered jar neck & rolled lip
  K.rect(c, 18, 14, 12, 5, 8)
  K.rect(c, 19, 15, 10, 3, 10)
  K.shaded_ellipse(c, 24, 13, 7.2, 2.8, 26, 25, 24)

  -- Red celebratory cloth cap draped over neck
  for y = 12, 18 do
    local w = 6 + math.floor((y - 12) * 0.65)
    for x = 24 - w, 24 + w do
      local wave = ((x + y) % 3 == 0) and (y > 15)
      if y <= 16 or wave then
        K.px(c, x, y, (x < 22) and 26 or ((x > 27) and 24 or 25))
      end
    end
  end

  -- Hemp cord knot tying the red cloth seal
  K.rect(c, 17, 16, 14, 2, 28)
  K.px(c, 18, 16, 29)
  K.px(c, 29, 16, 8)
  K.line(c, 24, 18, 21, 21, 28)
  K.line(c, 24, 18, 27, 20, 28)

  -- Hanging cream paper calligraphy slip (diamond seal label)
  for i = -4, 4 do
    local span = 4 - math.abs(i)
    for dx = -span, span do
      local col = (math.abs(i) + math.abs(dx) == 4) and 25 or ((dx < 0) and 31 or 29)
      K.px(c, 24 + dx, 29 + i, col)
    end
  end
  -- Tiny ink brush character "Jiu" (wine)
  K.px(c, 24, 27, 1)
  K.px(c, 23, 28, 1)
  K.px(c, 24, 28, 1)
  K.px(c, 25, 28, 1)
  K.px(c, 24, 29, 1)
  K.px(c, 23, 30, 1)
  K.px(c, 25, 30, 1)
  K.px(c, 24, 31, 1)

  K.save_sprite(c, "furn_clay_wine_jar", { no_outline = false })
end
