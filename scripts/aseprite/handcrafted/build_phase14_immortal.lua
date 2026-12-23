-- Phase 14: 24 pure handcrafted 48x48 Immortal biome tiles, NPCs, and beasts.
-- ZERO AI image generation. Biome tiles use `no_outline = true`.

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local K = dofile(this_dir() .. "/draw_kit.lua")

-- ============================================================================
-- 1. FOUR BIOME TILES (48x48, full-bleed seamless, no_outline = true)
-- ============================================================================

-- star_iron_warfront_floor: cracked astral basalt slabs with bronze rivets & ember/star flecks
do
  local c = K.new(48, 48)
  for y = 0, 47 do
    for x = 0, 47 do
      local r = K.hash2(x, y, 1401)
      K.px(c, x, y, (r < 0.22) and 8 or ((r > 0.88) and 11 or 9))
    end
  end
  local slabs = {
    { 0, 0, 24, 16 }, { 24, 0, 24, 16 },
    { 0, 16, 16, 16 }, { 16, 16, 32, 16 },
    { 0, 32, 28, 16 }, { 28, 32, 20, 16 },
  }
  for i, s in ipairs(slabs) do
    local x0, y0, w, h = s[1], s[2], s[3], s[4]
    K.rect_bevel(c, x0, y0, w, h, 11, (i % 2 == 0) and 9 or 10, 8)
    K.px(c, x0 + 2, y0 + 2, 12)
    K.px(c, x0 + w - 3, y0 + h - 3, 12)
  end
  -- Battle fracture cracks & subtle glowing star-iron seams
  K.line(c, 7, 4, 19, 13, 2)
  K.line(c, 19, 13, 25, 22, 2)
  K.line(c, 20, 14, 24, 20, 28, true)
  K.line(c, 34, 20, 42, 30, 2)
  K.line(c, 35, 21, 41, 29, 30, true)
  K.line(c, 6, 36, 14, 43, 2)
  K.px(c, 10, 40, 29, true)
  K.px(c, 31, 9, 30, true)
  K.save_sprite(c, "star_iron_warfront_floor", { no_outline = true })
end

-- star_iron_warfront_wall: riveted meteor-iron bastion wall with glowing astral rune slit
do
  local c = K.new(48, 48)
  for y = 0, 47 do
    for x = 0, 47 do
      local r = K.hash2(x, y, 1402)
      K.px(c, x, y, (r < 0.25) and 2 or ((r > 0.88) and 6 or 4))
    end
  end
  K.rivet_plate(c, 0, 0, 48, 12, 13, 11, 8, 28)
  K.rivet_plate(c, 0, 12, 24, 18, 10, 6, 3, 12)
  K.rivet_plate(c, 24, 12, 24, 18, 10, 5, 3, 12)
  K.rivet_plate(c, 0, 30, 48, 18, 9, 5, 2, 11)
  -- Glowing astral slit & top battlement trim
  K.rect(c, 17, 17, 14, 4, 1)
  K.line(c, 18, 18, 29, 18, 30, true)
  K.line(c, 19, 19, 28, 19, 28, true)
  K.line(c, 0, 11, 47, 11, 29)
  K.line(c, 0, 47, 47, 47, 1)
  K.save_sprite(c, "star_iron_warfront_wall", { no_outline = true })
end

-- nether_moon_dominion_floor: obsidian moonlit flagstones with faint silver-frost moss
do
  local c = K.new(48, 48)
  for y = 0, 47 do
    for x = 0, 47 do
      local r = K.hash2(x, y, 1403)
      K.px(c, x, y, (r < 0.28) and 2 or ((r > 0.90) and 5 or 3))
    end
  end
  local tiles = {
    { 0, 0, 24, 24 }, { 24, 0, 24, 24 },
    { 0, 24, 18, 24 }, { 18, 24, 30, 24 },
  }
  for _, t in ipairs(tiles) do
    K.rect_bevel(c, t[1], t[2], t[3], t[4], 5, 3, 1)
  end
  -- Lunar crescent inlay and pale yin-frost wisps
  for a = 200, 340, 12 do
    local rad = math.rad(a)
    K.px(c, 23 + math.cos(rad) * 7, 23 + math.sin(rad) * 7, 14)
    K.px(c, 23 + math.cos(rad) * 6, 23 + math.sin(rad) * 6, 30)
  end
  K.px(c, 8, 9, 16); K.px(c, 9, 10, 17); K.px(c, 10, 9, 18)
  K.px(c, 37, 36, 16); K.px(c, 38, 37, 17); K.px(c, 39, 36, 30)
  K.px(c, 12, 38, 30, true)
  K.px(c, 35, 11, 31, true)
  K.save_sprite(c, "nether_moon_dominion_floor", { no_outline = true })
end

-- nether_moon_dominion_wall: carved dark basalt monolith wall with glowing pale-moon seal
do
  local c = K.new(48, 48)
  for y = 0, 47 do
    for x = 0, 47 do
      local r = K.hash2(x, y, 1404)
      K.px(c, x, y, (r < 0.28) and 1 or ((r > 0.88) and 4 or 2))
    end
  end
  K.rect_bevel(c, 0, 0, 48, 10, 6, 4, 2)
  K.rect_bevel(c, 0, 10, 24, 22, 5, 3, 1)
  K.rect_bevel(c, 24, 10, 24, 22, 5, 3, 1)
  K.rect_bevel(c, 0, 32, 48, 16, 4, 2, 1)
  -- Vertical carved pillars and glowing silver-violet yin talisman seal
  K.line(c, 23, 10, 23, 31, 14)
  K.ellipse(c, 23.5, 21, 5.5, 6.0, 1)
  K.ellipse(c, 23.5, 21, 4.0, 4.5, 30, true)
  K.ellipse(c, 24.8, 20.5, 3.0, 3.6, 2)
  K.line(c, 0, 9, 47, 9, 14)
  K.line(c, 0, 32, 47, 32, 13)
  K.save_sprite(c, "nether_moon_dominion_wall", { no_outline = true })
end

-- ============================================================================
-- 2. TEN IMMORTAL NPCS (48x48 via modular K.draw_humanoid)
-- ============================================================================

K.draw_humanoid({
  id = "imm_phoenix_guard",
  robe = { 26, 25, 24 },
  sleeve = { 27, 25, 24 },
  trim = { 29, 28 },
  sash = { 29, 28, 24 },
  boot = { 24, 2, 1 },
  hair = { 26, 24, 1 },
  eye_col = 29,
  eye_glow = true,
  robe_style = "armor",
  torso_style = "armor",
  chest_core = 29,
  back_prop = "cape_crimson",
  face = "stern",
  hair_hat = "tianbing_helm",
  front_prop = "halberd",
  pendant = "gold",
})

K.draw_humanoid({
  id = "imm_taiyi_swordsman",
  robe = { 31, 15, 13 },
  sleeve = { 31, 14, 12 },
  trim = { 30, 14 },
  sash = { 30, 13, 5 },
  boot = { 5, 3, 1 },
  hair = { 5, 2, 1 },
  eye_col = 30,
  eye_glow = true,
  wide_sleeves = true,
  trim_cuffs = true,
  robe_style = "hanfu",
  torso_style = "crossed",
  back_prop = "floating_swords",
  face = "stern",
  hair_hat = "topknot",
  front_prop = "jade_blade",
  pendant = "jade",
})

K.draw_humanoid({
  id = "imm_crane_alchemist",
  robe = { 22, 20, 17 },
  sleeve = { 31, 21, 18 },
  trim = { 29, 28 },
  sash = { 21, 18, 16 },
  boot = { 17, 16, 1 },
  hair = { 31, 22, 14 },
  eye_col = 18,
  wide_sleeves = true,
  robe_style = "hanfu",
  torso_style = "crossed",
  back_prop = "ribbon_cyan",
  face = "bearded_white",
  hair_hat = "topknot_white",
  front_prop = "medicine_gourd",
  pendant = "gourd",
})

K.draw_humanoid({
  id = "imm_star_titan",
  robe = { 12, 9, 4 },
  sleeve = { 11, 8, 3 },
  trim = { 29, 28 },
  sash = { 28, 12, 4 },
  boot = { 4, 2, 1 },
  hair = { 10, 4, 1 },
  skin = { 14, 12 },
  eye_col = 29,
  eye_glow = true,
  robe_style = "armor",
  torso_style = "armor",
  chest_core = 30,
  back_prop = "aura_chains",
  face = "scarred",
  hair_hat = "guard_helm",
  front_prop = "forge_hammer",
  pendant = "gold",
})

K.draw_humanoid({
  id = "imm_baihu_marshal",
  robe = { 31, 15, 11 },
  sleeve = { 31, 14, 10 },
  trim = { 29, 24 },
  sash = { 26, 25, 24 },
  boot = { 4, 2, 1 },
  hair = { 31, 15, 13 },
  eye_col = 26,
  eye_glow = true,
  robe_style = "armor",
  torso_style = "tiger",
  back_prop = "cape_dark",
  face = "scarred",
  hair_hat = "wild_hair",
  front_prop = "broad_dao",
  pendant = "gold",
})

K.draw_humanoid({
  id = "imm_fox_courtesan",
  robe = { 27, 25, 24 },
  sleeve = { 31, 27, 25 },
  trim = { 29, 28 },
  sash = { 31, 29, 28 },
  boot = { 25, 24, 1 },
  hair = { 31, 22, 14 },
  eye_col = 26,
  eye_glow = true,
  wide_sleeves = true,
  trim_cuffs = true,
  robe_style = "lotus",
  torso_style = "crossed",
  back_prop = "fox_tail",
  face = "friendly",
  hair_hat = "fox_ears",
  front_prop = "ruyi_scepter",
  pendant = "jade",
})

K.draw_humanoid({
  id = "imm_nether_ghost_lord",
  robe = { 5, 3, 1 },
  sleeve = { 6, 3, 1 },
  trim = { 30, 14 },
  sash = { 14, 5, 2 },
  boot = { 2, 1, 0 },
  hair = { 14, 4, 1 },
  skin = { 15, 13 },
  eye_col = 30,
  eye_glow = true,
  float = true,
  wide_sleeves = true,
  robe_style = "imperial",
  torso_style = "mandarin",
  back_prop = "aura_chains",
  face = "undead_jade",
  hair_hat = "emperor_mian",
  front_prop = "lantern_staff",
  pendant = "jade",
})

K.draw_humanoid({
  id = "imm_celestial_auctioneer",
  robe = { 29, 28, 12 },
  sleeve = { 31, 29, 28 },
  trim = { 26, 25 },
  sash = { 26, 25, 24 },
  boot = { 10, 8, 2 },
  hair = { 4, 2, 1 },
  eye_col = 2,
  wide_sleeves = true,
  robe_style = "imperial",
  torso_style = "mandarin",
  back_prop = "halo_gold",
  face = "jovial",
  hair_hat = "inquisitor_hat",
  front_prop = "scroll_ledger",
  pendant = "gold",
})

K.draw_humanoid({
  id = "imm_loose_hermit",
  robe = { 19, 17, 16 },
  sleeve = { 20, 18, 16 },
  trim = { 14, 11 },
  sash = { 11, 9, 8 },
  boot = { 9, 8, 2 },
  hair = { 31, 22, 14 },
  eye_col = 30,
  eye_glow = true,
  wide_sleeves = true,
  robe_style = "patched",
  torso_style = "crossed",
  back_prop = "back_jian",
  face = "bearded_white",
  hair_hat = "douli_hat",
  front_prop = "fuchen_whisk",
  pendant = "gourd",
})

K.draw_humanoid({
  id = "imm_fresh_ascendant",
  robe = { 31, 22, 14 },
  sleeve = { 31, 30, 14 },
  trim = { 29, 28 },
  sash = { 30, 14, 6 },
  boot = { 14, 6, 2 },
  hair = { 4, 2, 1 },
  eye_col = 30,
  eye_glow = true,
  wide_sleeves = true,
  robe_style = "hanfu",
  torso_style = "crossed",
  back_prop = "ribbon_cyan",
  face = "friendly",
  hair_hat = "scholar_bun",
  front_prop = "hip_jian",
  pendant = "jade",
})

-- ============================================================================
-- 3. TEN IMMORTAL BEASTS & THREATS (bespoke 48x48 handcrafted silhouettes)
-- ============================================================================

-- imm_cloud_crane
do
  local c = K.new(48, 48)
  -- Sweeping wings
  K.fill_poly(c, { { 22, 23 }, { 6, 12 }, { 9, 23 }, { 19, 29 } }, 15)
  K.fill_poly(c, { { 21, 22 }, { 8, 14 }, { 11, 22 }, { 19, 26 } }, 31)
  K.fill_poly(c, { { 26, 23 }, { 42, 12 }, { 39, 23 }, { 29, 29 } }, 14)
  K.fill_poly(c, { { 27, 22 }, { 40, 14 }, { 36, 22 }, { 29, 26 } }, 31)
  -- Wingtip dark feathers
  K.line(c, 6, 12, 11, 23, 2); K.line(c, 42, 12, 37, 23, 2)
  -- Legs & tail plumes
  K.line(c, 22, 31, 20, 42, 28); K.line(c, 26, 31, 28, 42, 28)
  K.fill_poly(c, { { 20, 29 }, { 28, 29 }, { 31, 37 }, { 24, 34 }, { 17, 37 } }, 15)
  -- Body, curved neck, red crown & beak
  K.dither_ellipse(c, 24, 26, 6.2, 7.0, 31, 15, 13)
  K.bezier_ribbon(c, { 24, 21 }, { 22, 13 }, { 25, 9 }, 2.4, 1.8, 31, 15, 13, 24)
  K.ellipse(c, 25, 8.5, 3.0, 2.5, 31)
  K.ellipse(c, 24.5, 6.2, 2.0, 1.2, 26)
  K.fill_poly(c, { { 27, 8 }, { 34, 9 }, { 27, 10 } }, 28)
  K.px(c, 25, 8, 1)
  K.star_mote(c, 12, 9, false, 31, 30)
  K.save_sprite(c, "imm_cloud_crane")
end

-- imm_star_golem
do
  local c = K.new(48, 48)
  -- Heavy floating meteor-iron shoulders & torso
  K.rivet_plate(c, 12, 16, 24, 18, 13, 9, 4, 28)
  K.rivet_plate(c, 5, 18, 9, 14, 12, 8, 3, 28)
  K.rivet_plate(c, 34, 18, 9, 14, 12, 8, 3, 28)
  K.rivet_plate(c, 15, 34, 7, 10, 11, 8, 3)
  K.rivet_plate(c, 26, 34, 7, 10, 11, 8, 3)
  -- Crown monolith head
  K.rivet_plate(c, 17, 7, 14, 10, 14, 10, 5, 29)
  K.rect(c, 19, 10, 10, 3, 1)
  K.line(c, 20, 11, 27, 11, 30, true)
  -- Glowing astral heart core
  K.ellipse(c, 24, 25, 4.5, 4.5, 1)
  K.dither_ellipse(c, 24, 25, 3.2, 3.2, 31, 30, 28, true)
  K.star_mote(c, 24, 25, false, 31, 29)
  K.save_sprite(c, "imm_star_golem")
end

-- imm_void_stalker
do
  local c = K.new(48, 48)
  -- Shadowy drifting cloak tendrils
  K.fill_poly(c, { { 12, 16 }, { 24, 9 }, { 36, 16 }, { 39, 34 }, { 31, 42 }, { 25, 34 }, { 20, 42 }, { 12, 38 }, { 8, 28 } }, 2)
  K.fill_poly(c, { { 15, 17 }, { 24, 11 }, { 32, 17 }, { 33, 31 }, { 24, 28 }, { 16, 32 } }, 4)
  -- Crescent void scythe claws
  K.bezier_ribbon(c, { 12, 23 }, { 5, 28 }, { 9, 38 }, 2.2, 0.8, 30, 14, 5, 24)
  K.bezier_ribbon(c, { 36, 23 }, { 43, 28 }, { 39, 38 }, 2.2, 0.8, 30, 14, 5, 24)
  -- Hooded rift eye cluster
  K.ellipse(c, 24, 17, 4.2, 3.6, 1)
  K.px(c, 21, 16, 26, true); K.px(c, 22, 16, 31, true)
  K.px(c, 27, 16, 26, true); K.px(c, 26, 16, 31, true)
  K.px(c, 24, 14, 30, true)
  K.wisp(c, 15, 39, 31, 30)
  K.wisp(c, 33, 38, 31, 26)
  K.save_sprite(c, "imm_void_stalker")
end

-- imm_yin_fox_demon
do
  local c = K.new(48, 48)
  -- Fan of ethereal yin fox tails
  K.bezier_ribbon(c, { 26, 30 }, { 42, 28 }, { 40, 12 }, 3.2, 1.4, 31, 30, 14, 28)
  K.bezier_ribbon(c, { 25, 31 }, { 38, 34 }, { 43, 22 }, 2.8, 1.2, 31, 15, 6, 28)
  K.bezier_ribbon(c, { 22, 30 }, { 7, 26 }, { 10, 12 }, 3.0, 1.4, 31, 30, 14, 28)
  -- Seated sleek fox body & paws
  K.dither_ellipse(c, 24, 29, 7.5, 8.5, 31, 15, 5)
  K.rect(c, 19, 35, 3, 6, 15); K.rect(c, 26, 35, 3, 6, 14)
  -- Head, pointed ears & glowing amber-red eyes
  K.dither_ellipse(c, 24, 17, 6.2, 5.2, 31, 15, 13)
  K.fill_poly(c, { { 17, 14 }, { 16, 5 }, { 22, 12 } }, 15); K.px(c, 18, 10, 26)
  K.fill_poly(c, { { 26, 12 }, { 32, 5 }, { 31, 14 } }, 15); K.px(c, 30, 10, 26)
  K.line(c, 20, 17, 22, 18, 26, true); K.line(c, 28, 17, 26, 18, 26, true)
  K.px(c, 24, 20, 1)
  K.save_sprite(c, "imm_yin_fox_demon")
end

-- imm_thunder_lion (V2 TRUE 3/4 roaring quadruped Guardian Lion facing left, mane on BASE!)
do
  local c = K.new(48, 48)
  K.ellipse(c, 25, 43, 15, 2.0, 1)
  K.bezier_ribbon(c, { 35, 26 }, { 44, 24 }, { 41, 14 }, 1.6, 1.1, 30, 14, 5, 22)
  K.flame_tuft(c, 40, 12, 6, 7, 24, 29, 31, false)
  K.px(c, 40, 8, 30, true)
  K.fill_poly(c, { { 32, 29 }, { 36, 29 }, { 39, 36 }, { 38, 42 }, { 34, 42 }, { 35, 36 } }, 5)
  K.rect(c, 33, 41, 4, 2, 12)
  K.fill_poly(c, { { 18, 28 }, { 21, 29 }, { 14, 34 }, { 11, 33 }, { 13, 30 } }, 13)
  K.px(c, 10, 32, 31); K.px(c, 10, 34, 31)
  K.ellipse(c, 11, 39, 2.8, 2.8, 30, true)
  K.px(c, 11, 39, 31, true)
  K.fill_poly(c, {
    { 17, 21 }, { 27, 20 }, { 36, 23 }, { 38, 29 },
    { 32, 31 }, { 24, 29 }, { 17, 30 },
  }, 14)
  K.fill_poly(c, { { 18, 21 }, { 27, 20 }, { 35, 23 }, { 33, 26 }, { 21, 25 } }, 30)
  K.line(c, 21, 29, 32, 30, 5)
  K.fill_poly(c, { { 31, 24 }, { 37, 25 }, { 35, 35 }, { 36, 42 }, { 31, 42 }, { 30, 35 } }, 14)
  K.line(c, 32, 26, 31, 35, 30)
  K.rect_bevel(c, 30, 41, 5, 2, 15, 13, 5)
  K.fill_poly(c, { { 19, 28 }, { 23, 28 }, { 22, 42 }, { 18, 42 } }, 15)
  K.line(c, 19, 29, 19, 41, 30)
  K.rect_bevel(c, 17, 41, 5, 2, 31, 14, 5)
  K.fill_poly(c, {
    { 13, 14 }, { 19, 10 }, { 26, 13 }, { 28, 20 },
    { 25, 27 }, { 18, 29 }, { 12, 26 }, { 11, 19 },
  }, 28)
  K.fill_poly(c, { { 16, 11 }, { 22, 11 }, { 26, 16 }, { 23, 21 }, { 16, 19 } }, 29)
  K.fill_poly(c, { { 22, 12 }, { 28, 11 }, { 26, 16 } }, 29)
  K.fill_poly(c, { { 25, 16 }, { 30, 19 }, { 26, 22 } }, 24)
  K.fill_poly(c, { { 21, 24 }, { 25, 29 }, { 19, 28 } }, 24)
  K.fill_poly(c, { { 14, 12 }, { 16, 8 }, { 19, 12 } }, 29)
  K.ellipse(c, 16, 12.5, 2.0, 2.0, 28); K.px(c, 16, 12, 24)
  K.fill_poly(c, { { 10, 16 }, { 15, 13 }, { 20, 15 }, { 19, 21 }, { 12, 21 } }, 29)
  K.line(c, 10, 16, 16, 14, 31)
  K.fill_poly(c, { { 6, 18 }, { 11, 16 }, { 12, 21 }, { 6, 21 } }, 31)
  K.px(c, 6, 18, 1); K.px(c, 7, 18, 1)
  K.fill_poly(c, { { 7, 23 }, { 14, 22 }, { 16, 25 }, { 9, 26 } }, 28)
  K.fill_poly(c, { { 7, 21 }, { 13, 21 }, { 13, 23 }, { 7, 23 } }, 25)
  K.px(c, 8, 21, 31); K.px(c, 10, 21, 31); K.px(c, 8, 23, 31)
  K.px(c, 10, 23, 26)
  K.line(c, 11, 16, 15, 17, 24)
  K.rect(c, 12, 17, 2, 2, 1)
  K.px(c, 12, 17, 30, true)
  K.line(c, 28, 10, 32, 7, 30, true); K.px(c, 32, 7, 31, true)
  K.line(c, 6, 29, 3, 27, 30, true)
  K.save_sprite(c, "imm_thunder_lion")
end

-- imm_bone_dragon
do
  local c = K.new(48, 48)
  -- Coiled pale-jade spine serpent
  K.bezier_ribbon(c, { 34, 39 }, { 42, 28 }, { 30, 22 }, 3.4, 2.8, 31, 15, 12, 28)
  K.bezier_ribbon(c, { 30, 22 }, { 14, 28 }, { 10, 39 }, 3.0, 1.8, 31, 15, 11, 28)
  -- Ribcage segments along coil
  for _, p in ipairs({ { 34, 34 }, { 35, 29 }, { 31, 24 }, { 24, 24 }, { 18, 27 }, { 13, 32 } }) do
    K.line(c, p[1] - 2, p[2] - 2, p[1] + 2, p[2] + 2, 1)
    K.px(c, p[1], p[2] - 1, 31)
  end
  -- Horned skeletal dragon skull
  K.bezier_ribbon(c, { 24, 22 }, { 18, 12 }, { 25, 10 }, 2.6, 2.2, 31, 15, 12, 20)
  K.fill_poly(c, { { 19, 10 }, { 29, 8 }, { 34, 13 }, { 29, 16 }, { 20, 15 } }, 31)
  K.line(c, 22, 15, 32, 14, 2)
  K.line(c, 21, 9, 16, 3, 14); K.line(c, 26, 8, 24, 2, 14)
  K.px(c, 26, 11, 30, true); K.px(c, 27, 11, 31, true)
  K.wisp(c, 12, 15, 31, 30)
  K.save_sprite(c, "imm_bone_dragon")
end

-- imm_crimson_phoenix_chick
do
  local c = K.new(48, 48)
  -- Fiery fanned tail & raised fledgling wings
  K.flame_tuft(c, 24, 34, 14, 16, 24, 26, 29, true)
  K.fill_poly(c, { { 19, 24 }, { 7, 15 }, { 10, 27 }, { 18, 30 } }, 25)
  K.fill_poly(c, { { 18, 24 }, { 9, 18 }, { 12, 25 }, { 18, 28 } }, 27)
  K.fill_poly(c, { { 29, 24 }, { 41, 15 }, { 38, 27 }, { 30, 30 } }, 25)
  K.fill_poly(c, { { 30, 24 }, { 39, 18 }, { 36, 25 }, { 30, 28 } }, 27)
  -- Round golden-red body & crest
  K.dither_ellipse(c, 24, 26, 7.2, 6.8, 29, 26, 24)
  K.dither_ellipse(c, 24, 16, 5.2, 4.8, 29, 27, 25)
  K.fill_poly(c, { { 22, 11 }, { 24, 4 }, { 26, 11 } }, 29, true)
  K.fill_poly(c, { { 27, 15 }, { 33, 17 }, { 27, 18 } }, 29)
  K.rect(c, 23, 15, 2, 2, 1); K.px(c, 23, 15, 31, true)
  K.line(c, 21, 32, 20, 40, 28); K.line(c, 27, 32, 28, 40, 28)
  K.save_sprite(c, "imm_crimson_phoenix_chick")
end

-- imm_jade_qilin_calf
do
  local c = K.new(48, 48)
  -- Cloud-hooved nimble legs
  K.rect_bevel(c, 15, 32, 4, 10, 22, 20, 17)
  K.rect_bevel(c, 29, 32, 4, 10, 22, 20, 17)
  K.ellipse(c, 16, 41, 3.2, 1.8, 31); K.ellipse(c, 31, 41, 3.2, 1.8, 31)
  -- Scaled jade torso & golden mane
  K.dither_ellipse(c, 24, 28, 9.5, 6.8, 22, 19, 16)
  K.scale_arc(c, 21, 27, 3, 23, 20, 17)
  K.scale_arc(c, 27, 28, 3, 23, 20, 17)
  -- Head, deer antler horn & cheerful spirit eye
  K.dither_ellipse(c, 24, 17, 6.0, 5.2, 23, 20, 17)
  K.bezier_ribbon(c, { 21, 12 }, { 19, 5 }, { 16, 6 }, 1.6, 0.8, 31, 29, 28, 16)
  K.bezier_ribbon(c, { 27, 12 }, { 29, 5 }, { 32, 6 }, 1.6, 0.8, 31, 29, 28, 16)
  K.rect(c, 21, 16, 2, 2, 1); K.px(c, 21, 16, 31, true)
  K.rect(c, 26, 16, 2, 2, 1); K.px(c, 26, 16, 31, true)
  K.wisp(c, 35, 22, 31, 22)
  K.save_sprite(c, "imm_jade_qilin_calf")
end

-- imm_eclipse_wraith (V2 tall gaunt slender wraith, thin eclipse ring on BASE behind weeping mask!)
do
  local c = K.new(48, 48)
  for a = 0, 359, 4 do
    local rad = math.rad(a)
    local rx = 24 + math.cos(rad) * 9.5
    local ry = 13 + math.sin(rad) * 9.5
    K.px(c, rx, ry, (a > 200 and a < 340) and 27 or 25, false)
  end
  K.ellipse(c, 24, 13, 8.2, 8.2, 1, false)
  K.px(c, 24, 3, 29, true)
  K.px(c, 14, 13, 27, true)
  K.px(c, 34, 13, 27, true)
  K.fill_poly(c, {
    { 19, 20 }, { 29, 20 }, { 31, 29 }, { 33, 39 },
    { 30, 35 }, { 27, 45 }, { 24, 37 }, { 21, 44 },
    { 18, 36 }, { 16, 40 }, { 17, 29 },
  }, 2)
  K.fill_poly(c, { { 20, 20 }, { 27, 20 }, { 28, 31 }, { 24, 35 }, { 20, 32 } }, 4)
  K.line(c, 21, 22, 20, 39, 5)
  K.line(c, 24, 21, 25, 36, 1)
  K.line(c, 27, 22, 29, 34, 1)
  K.line(c, 18, 19, 21, 22, 14); K.line(c, 30, 19, 27, 22, 14)
  K.bezier_ribbon(c, { 19, 21 }, { 13, 24 }, { 11, 35 }, 1.5, 0.5, 14, 4, 2, 20)
  K.bezier_ribbon(c, { 29, 21 }, { 35, 25 }, { 38, 36 }, 1.5, 0.5, 14, 4, 2, 20)
  K.line(c, 20, 25, 21, 28, 31); K.px(c, 19, 29, 15); K.px(c, 21, 29, 15)
  K.line(c, 28, 25, 27, 28, 31); K.px(c, 27, 29, 15); K.px(c, 29, 29, 15)
  K.fill_poly(c, {
    { 21, 10 }, { 27, 10 }, { 28, 14 }, { 26, 18 }, { 24, 19 }, { 22, 18 }, { 20, 14 },
  }, 31)
  K.line(c, 26, 11, 27, 17, 15)
  K.line(c, 22, 18, 26, 18, 14)
  K.line(c, 21, 13, 22, 13, 1); K.line(c, 26, 13, 27, 13, 1)
  K.line(c, 22, 14, 22, 17, 26); K.line(c, 26, 14, 26, 17, 26)
  K.px(c, 24, 11, 26)
  K.px(c, 16, 42, 26, true); K.px(c, 27, 46, 30, true); K.px(c, 37, 38, 26, true)
  K.save_sprite(c, "imm_eclipse_wraith")
end

-- imm_astral_sentinel
do
  local c = K.new(48, 48)
  -- Orbiting floating brass star-rings
  for a = 0, 359, 10 do
    local rad = math.rad(a)
    local rx = 24 + math.cos(rad) * 15
    local ry = 24 + math.sin(rad) * 6.5
    K.px(c, rx, ry, (ry > 24) and 29 or 28, true)
  end
  -- Geometric jade-gold hovering construct body
  K.fill_poly(c, { { 24, 6 }, { 34, 22 }, { 24, 40 }, { 14, 22 } }, 12)
  K.fill_poly(c, { { 24, 7 }, { 24, 39 }, { 14, 22 } }, 14)
  K.fill_poly(c, { { 24, 9 }, { 31, 22 }, { 24, 35 }, { 17, 22 } }, 28)
  -- Winged sentinel blades
  K.fill_poly(c, { { 12, 14 }, { 4, 22 }, { 12, 30 }, { 10, 22 } }, 30, true)
  K.fill_poly(c, { { 36, 14 }, { 44, 22 }, { 36, 30 }, { 38, 22 } }, 30, true)
  -- Central cyan star-eye
  K.ellipse(c, 24, 22, 4.0, 4.0, 1)
  K.dither_ellipse(c, 24, 22, 2.8, 2.8, 31, 30, 18, true)
  K.star_mote(c, 24, 22, true, 31, 30)
  K.save_sprite(c, "imm_astral_sentinel")
end

print("PHASE14_DONE: 24 sprites exported.")
