-- Phase 17: 16 pure handcrafted 48x48 V2 sprites:
--   5 Ambient Wildlife (spirit_deer, wild_boar, canal_koi, cave_bat, mountain_crane)
--   6 Homestead & Roadside Fixtures (furn_herb_bed, furn_koi_pond, furn_relic_rack,
--       furn_sparring_dummy, furn_wayside_shrine, furn_campfire)
--   5 Tools & Chaos Items (woodcutter_axe, spirit_pickaxe, jade_sickle,
--       spirit_gourd_item, lightning_rod_flag)
-- Zero AI generation.

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local K = dofile(this_dir() .. "/draw_kit.lua")

-- ============================================================================
-- 1. FIVE AMBIENT WILDLIFE CREATURES (3/4 V2 silhouettes)
-- ============================================================================

-- spirit_deer (graceful silver-jade stag facing left)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 43, 12.0, 1.8, 1)
  -- Far legs
  K.line(c, 19, 30, 18, 42, 13); K.line(c, 20, 30, 19, 42, 13); K.px(c, 17, 42, 2)
  K.line(c, 31, 30, 33, 42, 13); K.line(c, 32, 30, 34, 42, 13); K.px(c, 33, 42, 2)
  -- Slender dappled body
  K.fill_poly(c, { { 15, 22 }, { 25, 20 }, { 34, 22 }, { 35, 29 }, { 27, 31 }, { 16, 29 } }, 15)
  K.fill_poly(c, { { 16, 22 }, { 25, 20 }, { 32, 23 }, { 28, 27 }, { 17, 26 } }, 31)
  K.px(c, 24, 24, 30, true); K.px(c, 28, 25, 22); K.px(c, 26, 27, 22)
  -- Short fluffy tail
  K.ellipse(c, 36, 23, 2.2, 2.6, 31)
  -- Near slender legs
  K.line(c, 16, 29, 15, 42, 31); K.line(c, 17, 29, 16, 42, 15); K.px(c, 15, 42, 2)
  K.line(c, 28, 29, 29, 42, 31); K.line(c, 29, 29, 30, 42, 15); K.px(c, 29, 42, 2)
  -- Slender neck & noble head facing left
  K.bezier_ribbon(c, { 16, 24 }, { 13, 18 }, { 14, 13 }, 2.6, 1.8, 31, 15, 13, 16)
  K.fill_poly(c, { { 9, 13 }, { 16, 11 }, { 17, 16 }, { 10, 17 }, { 6, 15 } }, 31)
  K.px(c, 6, 15, 1); K.px(c, 12, 13, 1); K.px(c, 12, 12, 30, true)
  -- Branching glowing jade-gold antlers
  K.line(c, 14, 11, 11, 4, 29); K.line(c, 12, 7, 8, 6, 20)
  K.line(c, 16, 11, 19, 3, 28); K.line(c, 18, 6, 22, 5, 20)
  K.star_mote(c, 19, 3, false, 31, 30)
  K.save_sprite(c, "spirit_deer")
end

-- wild_boar (stocky bristled tusked boar facing left)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 42, 14.0, 2.0, 1)
  -- Far legs
  K.rect(c, 16, 33, 4, 8, 8); K.rect(c, 30, 33, 4, 8, 8)
  -- Barrel bristled umber body
  K.fill_poly(c, { { 12, 22 }, { 24, 18 }, { 36, 21 }, { 38, 31 }, { 32, 35 }, { 15, 34 }, { 11, 29 } }, 10)
  K.fill_poly(c, { { 14, 21 }, { 25, 18 }, { 33, 21 }, { 29, 27 }, { 14, 27 } }, 11)
  -- Dorsal dark bristle ridge
  K.line(c, 16, 19, 31, 19, 2); K.px(c, 18, 17, 2); K.px(c, 22, 16, 2); K.px(c, 27, 17, 2)
  -- Curling tail
  K.bezier_ribbon(c, { 38, 25 }, { 42, 24 }, { 41, 20 }, 1.1, 0.5, 11, 9, 8, 12)
  -- Near sturdy legs
  K.rect(c, 14, 32, 4, 10, 11); K.line(c, 14, 41, 18, 41, 1)
  K.rect(c, 28, 32, 4, 10, 10); K.line(c, 28, 41, 32, 41, 1)
  -- Heavy head, snout, ears & curved ivory tusks!
  K.fill_poly(c, { { 6, 25 }, { 14, 20 }, { 18, 28 }, { 12, 33 }, { 6, 31 } }, 11)
  K.rect(c, 4, 27, 3, 4, 24); K.px(c, 4, 28, 1)
  K.fill_poly(c, { { 12, 20 }, { 15, 15 }, { 17, 21 } }, 10)
  K.px(c, 11, 25, 1); K.px(c, 11, 24, 26)
  K.line(c, 6, 30, 3, 25, 31); K.line(c, 8, 32, 5, 27, 15)
  K.save_sprite(c, "wild_boar")
end

-- canal_koi (graceful orange-gold-white rippling koi)
do
  local c = K.new(48, 48)
  -- Water ripple rings underneath
  K.ellipse(c, 24, 28, 17.0, 8.0, 14)
  K.ellipse(c, 24, 28, 13.0, 6.0, 30)
  -- Sinuous fan tail & flowing pectoral fins
  K.fill_poly(c, { { 33, 25 }, { 43, 18 }, { 41, 26 }, { 44, 34 }, { 33, 29 } }, 27)
  K.line(c, 34, 26, 42, 20, 31); K.line(c, 34, 28, 42, 32, 31)
  K.fill_poly(c, { { 19, 21 }, { 24, 13 }, { 28, 20 } }, 31)
  K.fill_poly(c, { { 18, 30 }, { 23, 38 }, { 27, 31 } }, 31)
  -- Curved pearl-and-vermilion koi body
  K.dither_ellipse(c, 22, 26, 12.5, 6.2, 31, 15, 13)
  K.fill_poly(c, { { 13, 23 }, { 21, 21 }, { 20, 29 }, { 12, 28 } }, 26)
  K.ellipse(c, 27, 25, 3.6, 2.8, 29); K.px(c, 26, 24, 26)
  K.px(c, 13, 25, 1); K.px(c, 13, 24, 31)
  K.line(c, 10, 27, 7, 29, 29); K.line(c, 10, 25, 7, 23, 29)
  K.save_sprite(c, "canal_koi")
end

-- cave_bat (leathery twilight cavern bat with sharp fangs)
do
  local c = K.new(48, 48)
  -- Spread scalloped leathery wings
  K.fill_poly(c, { { 21, 23 }, { 4, 12 }, { 6, 26 }, { 12, 24 }, { 16, 29 }, { 21, 27 } }, 3)
  K.line(c, 21, 22, 5, 12, 6); K.line(c, 12, 17, 12, 24, 5)
  K.fill_poly(c, { { 27, 23 }, { 44, 12 }, { 42, 26 }, { 36, 24 }, { 32, 29 }, { 27, 27 } }, 2)
  K.line(c, 27, 22, 43, 12, 5); K.line(c, 36, 17, 36, 24, 4)
  -- Compact furry body, pointed ears & red eyes
  K.dither_ellipse(c, 24, 25, 5.2, 6.2, 5, 3, 1)
  K.fill_poly(c, { { 20, 20 }, { 19, 13 }, { 23, 18 } }, 4)
  K.fill_poly(c, { { 25, 18 }, { 29, 13 }, { 28, 20 } }, 3)
  K.px(c, 22, 22, 26, true); K.px(c, 26, 22, 26, true)
  K.px(c, 23, 25, 31); K.px(c, 25, 25, 31)
  K.save_sprite(c, "cave_bat")
end

-- mountain_crane (perched slate-and-white pine crane)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 43, 8.0, 1.5, 1)
  K.line(c, 22, 31, 21, 42, 28); K.line(c, 26, 31, 27, 42, 28)
  K.line(c, 19, 42, 23, 42, 24); K.line(c, 25, 42, 29, 42, 24)
  K.fill_poly(c, { { 17, 24 }, { 24, 20 }, { 32, 25 }, { 30, 32 }, { 19, 32 } }, 15)
  K.fill_poly(c, { { 18, 23 }, { 24, 20 }, { 28, 27 }, { 19, 28 } }, 31)
  K.fill_poly(c, { { 27, 26 }, { 35, 28 }, { 36, 34 }, { 29, 33 } }, 2)
  K.bezier_ribbon(c, { 21, 23 }, { 19, 15 }, { 21, 10 }, 2.0, 1.5, 31, 15, 13, 18)
  K.ellipse(c, 21, 9, 2.8, 2.3, 31); K.ellipse(c, 21, 7, 1.8, 1.0, 26)
  K.fill_poly(c, { { 18, 9 }, { 11, 10 }, { 18, 11 } }, 28)
  K.px(c, 20, 8.5, 1)
  K.save_sprite(c, "mountain_crane")
end

-- ============================================================================
-- 2. SIX HOMESTEAD & ROADSIDE MICRO-LIFE FIXTURES (48x48)
-- ============================================================================

-- furn_herb_bed (timber planter box with lush soil & glowing spirit herbs)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 41, 19.0, 2.5, 1)
  K.rect_bevel(c, 6, 20, 36, 20, 11, 10, 8)
  K.rect_bevel(c, 9, 23, 30, 14, 9, 8, 1)
  -- Furrowed dark soil rows
  for _, ry in ipairs({ 26, 30, 34 }) do K.line(c, 10, ry, 37, ry, 2) end
  -- 3 sprouting glowing spirit herbs!
  for _, hx in ipairs({ 16, 24, 32 }) do
    K.line(c, hx, 32, hx, 21, 18)
    K.ellipse(c, hx - 3, 24, 2.8, 1.6, 20); K.ellipse(c, hx + 3, 22, 2.8, 1.6, 21)
    K.ellipse(c, hx, 18, 2.5, 2.5, 22, true); K.px(c, hx, 17, 31, true)
  end
  K.save_sprite(c, "furn_herb_bed")
end

-- furn_koi_pond (carved stone lotus pond with swimming orange/white koi)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 26, 21.0, 16.0, 11)
  K.ellipse(c, 24, 26, 18.0, 13.0, 13)
  K.ellipse(c, 24, 27, 15.5, 10.5, 5)
  K.ellipse(c, 23, 26, 13.5, 8.5, 17)
  K.line(c, 14, 24, 20, 24, 30); K.line(c, 26, 31, 32, 31, 30)
  -- Swimming koi + floating lotus pad & pink blossom
  K.ellipse(c, 19, 29, 4.2, 2.0, 26); K.px(c, 16, 28, 31); K.px(c, 23, 29, 29)
  K.ellipse(c, 30, 22, 4.0, 3.0, 19); K.px(c, 32, 21, 17)
  K.ellipse(c, 31, 20, 2.4, 2.0, 27); K.px(c, 31, 19, 31)
  K.save_sprite(c, "furn_koi_pond")
end

-- furn_relic_rack (crimson lacquer display stand with glowing jade sword)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 42, 16.0, 2.0, 1)
  K.rect_bevel(c, 10, 36, 28, 6, 26, 25, 24)
  K.rect_bevel(c, 14, 20, 4, 17, 26, 25, 24)
  K.rect_bevel(c, 30, 20, 4, 17, 26, 25, 24)
  K.line(c, 13, 24, 35, 24, 29)
  -- Displayed radiant heirloom jian resting horizontally!
  K.line(c, 7, 21, 41, 21, 30, true)
  K.line(c, 8, 22, 40, 22, 14)
  K.line(c, 13, 18, 13, 25, 29)
  K.rect(c, 8, 20, 5, 3, 25)
  K.star_mote(c, 35, 19, false, 31, 30)
  K.save_sprite(c, "furn_relic_rack")
end

-- furn_sparring_dummy (winged-chun wooden training dummy)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 43, 12.0, 2.0, 1)
  K.rect_bevel(c, 12, 38, 24, 5, 11, 10, 8)
  K.rect_bevel(c, 20, 10, 8, 30, 11, 10, 8)
  K.ellipse(c, 24, 10, 4.5, 2.2, 28)
  -- 3 projecting wooden peg arms + angled wooden leg
  K.rect_bevel(c, 10, 18, 11, 3, 28, 10, 8)
  K.rect_bevel(c, 27, 21, 11, 3, 28, 10, 8)
  K.line(c, 22, 30, 14, 37, 10); K.line(c, 23, 30, 15, 37, 28)
  K.line(c, 20, 16, 27, 16, 25); K.line(c, 20, 26, 27, 26, 25)
  K.save_sprite(c, "furn_sparring_dummy")
end

-- furn_wayside_shrine (mossy stone Earth-God shrine with warm candle glow)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 43, 14.0, 2.0, 1)
  K.rect_bevel(c, 12, 34, 24, 9, 14, 11, 8)
  K.rect_bevel(c, 15, 19, 18, 16, 15, 12, 9)
  -- Sloped stone roof
  K.fill_poly(c, { { 8, 20 }, { 24, 9 }, { 40, 20 } }, 12)
  K.fill_poly(c, { { 9, 20 }, { 24, 10 }, { 24, 20 } }, 14)
  K.line(c, 8, 20, 40, 20, 28)
  -- Recessed warm glowing niche & red incense burner
  K.rect(c, 20, 24, 8, 10, 1)
  K.ellipse(c, 24, 28, 2.2, 3.0, 29, true); K.px(c, 24, 27, 31, true)
  K.ellipse(c, 16, 35, 3.0, 2.0, 18); K.px(c, 15, 34, 21)
  K.save_sprite(c, "furn_wayside_shrine")
end

-- furn_campfire (ring of stones + crossed logs + crackling warm flame)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 34, 15.0, 6.0, 1)
  for _, pt in ipairs({ { 12, 34 }, { 17, 38 }, { 24, 39 }, { 31, 38 }, { 36, 34 }, { 15, 30 }, { 33, 30 } }) do
    K.ellipse(c, pt[1], pt[2], 3.2, 2.4, 11); K.px(c, pt[1] - 1, pt[2] - 1, 14)
  end
  K.line(c, 15, 35, 33, 29, 10); K.line(c, 15, 29, 33, 35, 9)
  K.flame_tuft(c, 24, 30, 14, 18, 25, 27, 29, true)
  K.px(c, 24, 25, 31, true); K.px(c, 21, 15, 29, true); K.px(c, 28, 13, 27, true)
  K.save_sprite(c, "furn_campfire")
end

-- ============================================================================
-- 3. FIVE TOOLS & CHAOS ITEMS (48x48 crisp diagonal icons)
-- ============================================================================

-- woodcutter_axe
do
  local c = K.new(48, 48)
  K.line(c, 11, 41, 35, 11, 10); K.line(c, 12, 41, 36, 11, 11)
  K.fill_poly(c, { { 29, 13 }, { 38, 17 }, { 40, 27 }, { 27, 26 }, { 24, 18 } }, 13)
  K.line(c, 38, 17, 40, 27, 31); K.line(c, 37, 18, 38, 26, 15)
  K.px(c, 32, 16, 28)
  K.save_sprite(c, "woodcutter_axe")
end

-- spirit_pickaxe
do
  local c = K.new(48, 48)
  K.line(c, 11, 41, 34, 14, 10); K.line(c, 12, 41, 35, 14, 11)
  K.bezier_ribbon(c, { 21, 10 }, { 34, 12 }, { 41, 25 }, 2.2, 0.7, 31, 30, 13, 20)
  K.px(c, 34, 14, 29)
  K.save_sprite(c, "spirit_pickaxe")
end

-- jade_sickle
do
  local c = K.new(48, 48)
  K.line(c, 12, 40, 23, 28, 28); K.line(c, 13, 40, 24, 28, 29)
  K.bezier_ribbon(c, { 22, 29 }, { 16, 11 }, { 37, 11 }, 2.8, 0.7, 31, 21, 17, 24)
  K.px(c, 37, 11, 22, true)
  K.save_sprite(c, "jade_sickle")
end

-- spirit_gourd_item (pocket-dimension jade-gold gourd)
do
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 30, 10.5, 11.5, 29, 28, 24)
  K.dither_ellipse(c, 24, 16, 6.2, 6.5, 29, 28, 24)
  K.rect_bevel(c, 20, 20, 8, 3, 26, 25, 24)
  K.bezier_ribbon(c, { 28, 21 }, { 36, 22 }, { 37, 31 }, 1.2, 0.6, 27, 25, 24, 14)
  K.ellipse(c, 24, 30, 3.8, 3.8, 30, true); K.px(c, 23, 29, 31, true)
  K.rect_bevel(c, 22, 7, 4, 4, 26, 25, 24)
  K.save_sprite(c, "spirit_gourd_item")
end

-- lightning_rod_flag (deployable bronze-and-azure tribulation redirection banner)
do
  local c = K.new(48, 48)
  K.line(c, 20, 42, 20, 7, 28); K.line(c, 21, 42, 21, 7, 29)
  K.fill_poly(c, { { 17, 9 }, { 20.5, 2 }, { 24, 9 } }, 30, true)
  K.px(c, 20.5, 3, 31, true)
  K.fill_poly(c, { { 22, 10 }, { 38, 12 }, { 35, 26 }, { 22, 24 } }, 25)
  K.line(c, 26, 13, 31, 18, 30, true); K.line(c, 31, 18, 27, 19, 31, true); K.line(c, 27, 19, 32, 24, 30, true)
  K.rect_bevel(c, 15, 38, 11, 4, 28, 24, 8)
  K.save_sprite(c, "lightning_rod_flag")
end

print("PHASE17_WILDLIFE_AND_PROPS_DONE: 16 sprites exported.")
