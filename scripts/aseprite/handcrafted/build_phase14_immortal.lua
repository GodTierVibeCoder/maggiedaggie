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
  float = true,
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
  robe_style = "imperial",
  torso_style = "crossed",
  back_prop = "floating_swords",
  face = "stern",
  hair_hat = "topknot",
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

-- imm_cloud_crane (V2 graceful 3/4 soaring/striding red-crowned crane facing left)
do
  local c = K.new(48, 48)
  -- Soft drifting cloud puff below crane
  K.ellipse(c, 24, 43, 12.0, 2.0, 14)
  K.ellipse(c, 22, 42, 7.5, 1.4, 31)
  K.ellipse(c, 29, 42.5, 4.5, 1.2, 15)
  -- Far wing raised back behind body
  K.fill_poly(c, { { 25, 22 }, { 37, 9 }, { 43, 15 }, { 39, 24 }, { 28, 26 } }, 14)
  K.fill_poly(c, { { 26, 21 }, { 37, 11 }, { 41, 16 }, { 36, 22 }, { 28, 24 } }, 15)
  K.line(c, 37, 10, 42, 16, 2); K.line(c, 39, 17, 36, 24, 2)
  -- Crisp dark tail plumes & long articulated golden-bronze legs (one tucked!)
  K.fill_poly(c, { { 31, 26 }, { 41, 27 }, { 43, 33 }, { 37, 33 }, { 32, 30 } }, 2)
  K.line(c, 31, 26, 39, 27, 4); K.px(c, 36, 31, 14)
  -- Standing far leg
  K.line(c, 26, 30, 28, 37, 24); K.line(c, 28, 37, 27, 42, 24)
  K.line(c, 25, 42, 29, 42, 24)
  -- Near graceful leg slightly raised/tucked forward
  K.line(c, 23, 30, 24, 36, 28); K.line(c, 24, 36, 19, 39, 28)
  K.line(c, 18, 39, 21, 40, 29)
  -- Sculpted oval feathered torso facing 3/4 left
  K.fill_poly(c, { { 16, 23 }, { 24, 19 }, { 33, 23 }, { 34, 29 }, { 27, 32 }, { 18, 30 }, { 15, 26 } }, 15)
  K.fill_poly(c, { { 17, 22 }, { 24, 19 }, { 31, 23 }, { 27, 28 }, { 18, 27 } }, 31)
  K.line(c, 18, 30, 29, 31, 13)
  -- Near sweeping layered wing arched gracefully up-left
  K.fill_poly(c, { { 22, 23 }, { 10, 10 }, { 5, 16 }, { 9, 25 }, { 19, 28 } }, 15)
  K.fill_poly(c, { { 21, 22 }, { 11, 12 }, { 8, 17 }, { 12, 24 }, { 19, 25 } }, 31)
  K.line(c, 10, 11, 6, 17, 2); K.line(c, 6, 17, 9, 24, 2)
  K.line(c, 11, 16, 16, 22, 14); K.line(c, 14, 15, 19, 21, 14)
  -- Slender curved S-neck facing left
  K.bezier_ribbon(c, { 18, 23 }, { 15, 16 }, { 17, 10 }, 2.2, 1.5, 31, 15, 13, 22)
  -- Elegant crane head, black cheek stripe, vivid crimson crown & golden beak
  K.ellipse(c, 16.5, 8.8, 3.0, 2.5, 31)
  K.line(c, 15, 9, 17, 12, 2); K.px(c, 16, 11, 1)
  K.ellipse(c, 17.0, 6.4, 2.1, 1.2, 26); K.px(c, 16.5, 6, 27)
  K.fill_poly(c, { { 14, 8.5 }, { 6, 10.5 }, { 14, 10.5 } }, 28)
  K.line(c, 7, 10, 14, 9, 29)
  K.px(c, 15.5, 8.5, 1); K.px(c, 15, 8, 31, true)
  K.star_mote(c, 34, 6, false, 31, 30)
  K.save_sprite(c, "imm_cloud_crane")
end

-- imm_star_golem (V2 heroic 3/4 meteor-iron astral colossus)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 44, 13.0, 2.0, 1)
  -- Small orbiting basalt shards behind shoulders
  K.fill_poly(c, { { 5, 11 }, { 9, 8 }, { 11, 13 }, { 7, 14 } }, 9); K.px(c, 8, 10, 13)
  K.fill_poly(c, { { 39, 14 }, { 43, 12 }, { 44, 17 }, { 40, 18 } }, 8); K.px(c, 41, 14, 30, true)
  -- Far striding armored leg (right)
  K.fill_poly(c, { { 26, 30 }, { 32, 30 }, { 35, 38 }, { 34, 44 }, { 28, 44 }, { 27, 36 } }, 8)
  K.line(c, 28, 31, 29, 43, 10); K.rect_bevel(c, 27, 42, 8, 2, 12, 9, 3)
  -- Near striding armored leg (left)
  K.fill_poly(c, { { 15, 30 }, { 21, 30 }, { 19, 44 }, { 13, 44 }, { 14, 36 } }, 10)
  K.line(c, 16, 31, 15, 43, 13); K.rect_bevel(c, 13, 42, 7, 2, 14, 10, 4)
  K.line(c, 15, 36, 19, 36, 28); K.line(c, 28, 36, 33, 36, 24)
  -- Tapered riveted meteor-iron torso
  K.fill_poly(c, { { 13, 16 }, { 34, 16 }, { 31, 31 }, { 16, 31 } }, 9)
  K.fill_poly(c, { { 13, 16 }, { 22, 16 }, { 21, 31 }, { 16, 31 } }, 11)
  K.line(c, 14, 16, 33, 16, 29); K.line(c, 16, 30, 31, 30, 28)
  K.px(c, 16, 18, 28); K.px(c, 31, 18, 28); K.px(c, 18, 28, 28); K.px(c, 29, 28, 28)
  -- Recessed octagonal cyan astral heart core
  K.fill_poly(c, { { 21, 20 }, { 26, 20 }, { 28, 24 }, { 26, 28 }, { 21, 28 }, { 19, 24 } }, 1)
  K.dither_ellipse(c, 23.5, 24, 3.0, 3.0, 31, 30, 18, true)
  K.px(c, 23.5, 24, 31, true)
  -- Floating cyan energy joints & broad beveled pauldrons
  K.ellipse(c, 11, 20, 2.2, 2.2, 30, true)
  K.ellipse(c, 36, 20, 2.2, 2.2, 30, true)
  K.rivet_plate(c, 5, 14, 9, 9, 14, 10, 4, 29)
  K.rivet_plate(c, 33, 15, 9, 9, 13, 9, 3, 28)
  -- Left raised poised heavy gauntlet fist
  K.fill_poly(c, { { 5, 23 }, { 11, 23 }, { 10, 32 }, { 4, 31 } }, 10)
  K.rect_bevel(c, 4, 29, 7, 5, 13, 9, 3); K.line(c, 5, 30, 9, 30, 30, true)
  -- Right forward gauntleted arm
  K.fill_poly(c, { { 35, 24 }, { 41, 24 }, { 43, 33 }, { 37, 34 } }, 9)
  K.rect_bevel(c, 37, 32, 7, 5, 12, 8, 2); K.line(c, 38, 33, 42, 33, 28)
  -- Horned meteor-iron war-mask helm facing 3/4 left
  K.fill_poly(c, { { 17, 7 }, { 29, 7 }, { 31, 15 }, { 26, 17 }, { 18, 17 }, { 16, 13 } }, 10)
  K.fill_poly(c, { { 17, 7 }, { 24, 7 }, { 23, 16 }, { 18, 16 }, { 16, 13 } }, 13)
  K.fill_poly(c, { { 17, 9 }, { 13, 4 }, { 19, 6 } }, 28); K.px(c, 14, 5, 31)
  K.fill_poly(c, { { 28, 9 }, { 33, 4 }, { 27, 6 } }, 28); K.px(c, 32, 5, 29)
  K.rect(c, 17, 11, 10, 3, 1)
  K.line(c, 18, 12, 25, 12, 30, true); K.px(c, 20, 12, 31, true)
  K.save_sprite(c, "imm_star_golem")
end

-- imm_void_stalker (V2 lean hunched 3/4 predatory rift-assassin)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 44, 10.0, 1.6, 1)
  -- Elongated angled void-mantle body with jagged floating cloak-tails
  K.fill_poly(c, {
    { 19, 13 }, { 29, 13 }, { 33, 25 }, { 36, 38 },
    { 31, 35 }, { 28, 43 }, { 24, 35 }, { 20, 42 },
    { 17, 34 }, { 13, 39 }, { 16, 26 },
  }, 2)
  K.fill_poly(c, { { 19, 13 }, { 26, 13 }, { 27, 27 }, { 22, 31 }, { 17, 26 } }, 4)
  K.line(c, 21, 15, 18, 34, 5); K.line(c, 27, 16, 31, 34, 1)
  -- Jagged rift-sash trim across chest
  K.line(c, 18, 18, 28, 27, 25); K.line(c, 20, 19, 26, 25, 26)
  -- Twin asymmetric crescent void-mantis scythe arms (high-left slash, low-right sweep!)
  K.fill_poly(c, { { 18, 17 }, { 10, 11 }, { 13, 16 }, { 18, 22 } }, 4)
  K.bezier_ribbon(c, { 11, 12 }, { 4, 18 }, { 6, 31 }, 2.0, 0.5, 30, 14, 5, 22)
  K.line(c, 5, 19, 6, 30, 31, true)
  K.fill_poly(c, { { 29, 18 }, { 38, 22 }, { 35, 27 }, { 28, 23 } }, 3)
  K.bezier_ribbon(c, { 37, 23 }, { 43, 30 }, { 37, 40 }, 1.9, 0.5, 30, 14, 5, 22)
  K.line(c, 41, 31, 37, 39, 31, true)
  -- Horned angular shadow-mask head facing 3/4 left
  K.fill_poly(c, { { 17, 8 }, { 27, 7 }, { 30, 13 }, { 24, 18 }, { 17, 15 }, { 15, 11 } }, 1)
  K.fill_poly(c, { { 18, 8 }, { 24, 7 }, { 25, 14 }, { 19, 15 }, { 16, 12 } }, 4)
  K.fill_poly(c, { { 19, 7 }, { 16, 2 }, { 22, 6 } }, 5); K.px(c, 17, 3, 26)
  K.fill_poly(c, { { 26, 7 }, { 31, 2 }, { 28, 8 } }, 4); K.px(c, 30, 3, 26)
  -- Piercing crimson eye-slit + 3 glowing eyes
  K.line(c, 17, 12, 25, 12, 25, true)
  K.px(c, 18, 12, 31, true); K.px(c, 22, 12, 31, true); K.px(c, 20, 9, 30, true)
  K.px(c, 11, 39, 26, true); K.px(c, 28, 44, 30, true); K.px(c, 42, 16, 26, true)
  K.save_sprite(c, "imm_void_stalker")
end

-- imm_yin_fox_demon (V2 sleek 3/4 perched nine-tailed silver-white yin fox facing left)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 43, 12.0, 1.8, 1)
  -- Cascading fan of 5 layered curved silver-white tails on BASE (tips glow softly)
  K.bezier_ribbon(c, { 28, 29 }, { 34, 11 }, { 27, 4 }, 2.8, 1.0, 31, 15, 13, 24)
  K.bezier_ribbon(c, { 29, 30 }, { 42, 17 }, { 38, 7 }, 3.0, 1.0, 31, 15, 12, 24)
  K.bezier_ribbon(c, { 30, 31 }, { 45, 25 }, { 44, 15 }, 2.8, 0.9, 31, 14, 5, 24)
  K.bezier_ribbon(c, { 29, 33 }, { 44, 33 }, { 45, 25 }, 2.6, 0.9, 15, 13, 5, 22)
  K.bezier_ribbon(c, { 24, 31 }, { 14, 10 }, { 19, 5 }, 2.4, 0.9, 31, 15, 13, 22)
  -- Subtle yin-spirit tips on Glow layer
  for _, tp in ipairs({ { 27, 4 }, { 38, 7 }, { 44, 15 }, { 45, 25 }, { 19, 5 } }) do
    K.px(c, tp[1], tp[2], 30, true)
  end
  -- Back-right haunch & tucked hind paw
  K.fill_poly(c, { { 23, 28 }, { 32, 29 }, { 33, 39 }, { 26, 42 }, { 22, 39 } }, 14)
  K.ellipse(c, 27, 41, 3.2, 1.8, 15)
  -- Slender arched silver-white seated fox body
  K.fill_poly(c, { { 15, 23 }, { 23, 21 }, { 30, 29 }, { 27, 40 }, { 19, 41 }, { 14, 33 } }, 15)
  K.fill_poly(c, { { 15, 23 }, { 21, 22 }, { 22, 38 }, { 16, 37 } }, 31)
  -- Slim graceful forelegs & seated forepaws
  K.fill_poly(c, { { 15, 29 }, { 18, 29 }, { 17, 42 }, { 13, 42 } }, 31)
  K.fill_poly(c, { { 19, 30 }, { 22, 30 }, { 22, 42 }, { 18, 42 } }, 15)
  K.line(c, 13, 41, 16, 41, 13); K.line(c, 18, 41, 22, 41, 12)
  -- Fluffy chest ruff
  K.fill_poly(c, { { 13, 22 }, { 20, 20 }, { 21, 27 }, { 15, 28 } }, 31)
  -- Tapered 3/4 fox head, tall tufted ears, narrow snout & dark nose
  K.fill_poly(c, { { 14, 14 }, { 22, 13 }, { 24, 19 }, { 19, 23 }, { 13, 21 }, { 12, 17 } }, 15)
  K.fill_poly(c, { { 14, 14 }, { 20, 14 }, { 20, 20 }, { 14, 21 } }, 31)
  K.fill_poly(c, { { 12, 18 }, { 6, 20 }, { 12, 22 }, { 16, 21 } }, 31)
  K.px(c, 6, 20, 1); K.line(c, 8, 21, 13, 21, 13)
  K.fill_poly(c, { { 14, 15 }, { 12, 7 }, { 18, 13 } }, 15); K.line(c, 14, 13, 13, 9, 26)
  K.fill_poly(c, { { 19, 14 }, { 22, 6 }, { 24, 14 } }, 31); K.line(c, 21, 12, 21, 8, 26)
  -- Fierce slanted crimson-gold fox eyes
  K.line(c, 13, 17, 16, 18, 26, true); K.px(c, 14, 17, 29, true)
  K.line(c, 19, 17, 21, 16, 26, true); K.px(c, 19, 17, 29, true)
  K.save_sprite(c, "imm_yin_fox_demon")
end

-- imm_bone_dragon (V2 sinuous S-coiled Eastern skeletal lung-dragon facing left)
do
  local c = K.new(48, 48)
  K.ellipse(c, 25, 44, 13.0, 1.8, 1)
  -- Looping dramatic S-curve vertebral spine
  K.bezier_ribbon(c, { 41, 41 }, { 45, 29 }, { 33, 24 }, 2.6, 2.2, 31, 15, 11, 24)
  K.bezier_ribbon(c, { 33, 24 }, { 17, 29 }, { 23, 39 }, 2.5, 2.0, 31, 15, 11, 24)
  K.bezier_ribbon(c, { 23, 39 }, { 32, 44 }, { 41, 41 }, 2.0, 0.8, 15, 13, 5, 18)
  -- Ascending skeletal neck curve to skull
  K.bezier_ribbon(c, { 29, 24 }, { 30, 14 }, { 21, 11 }, 2.3, 1.8, 31, 15, 12, 20)
  -- Articulated dorsal vertebrae & curved ribcage arcs along upper coil
  for _, p in ipairs({ { 38, 33 }, { 35, 26 }, { 29, 24 }, { 23, 27 }, { 20, 33 }, { 26, 40 } }) do
    K.line(c, p[1] - 2, p[2] - 2, p[1] + 2, p[2] + 3, 1)
    K.line(c, p[1] - 1, p[2] - 2, p[1] + 1, p[2] - 4, 31)
    K.px(c, p[1] + 1, p[2], 14)
  end
  -- Skeletal clawed forelimbs gripping a pale-cyan spirit orb!
  K.line(c, 26, 24, 14, 24, 15); K.line(c, 14, 24, 11, 28, 31)
  K.px(c, 9, 27, 31); K.px(c, 10, 30, 31)
  K.line(c, 24, 29, 15, 34, 14); K.line(c, 15, 34, 11, 32, 15)
  K.ellipse(c, 10, 31, 2.8, 2.8, 30, true); K.px(c, 9.5, 30.5, 31, true)
  -- Fierce 3/4 horned dragon skull facing LEFT (open jaw + fangs + stag antlers)
  K.fill_poly(c, { { 15, 7 }, { 24, 7 }, { 26, 13 }, { 19, 15 }, { 13, 13 } }, 31)
  K.fill_poly(c, { { 5, 10 }, { 15, 8 }, { 16, 13 }, { 6, 13 } }, 15)
  K.line(c, 6, 10, 14, 9, 31); K.px(c, 6, 10, 1)
  -- Open hinged lower jaw + crisp fangs
  K.fill_poly(c, { { 7, 16 }, { 19, 15 }, { 18, 18 }, { 8, 18 } }, 14)
  K.px(c, 8, 13, 31); K.px(c, 11, 13, 31); K.px(c, 9, 16, 31); K.px(c, 13, 16, 31)
  -- Sweeping stag antlers & blazing pale-cyan eye socket
  K.line(c, 21, 7, 29, 2, 14); K.line(c, 25, 5, 27, 1, 31); K.line(c, 27, 3, 32, 4, 15)
  K.line(c, 19, 7, 22, 2, 15)
  K.rect(c, 15, 10, 3, 2, 1); K.px(c, 16, 10, 30, true); K.px(c, 16, 11, 31, true)
  K.wisp(c, 40, 12, 31, 30)
  K.save_sprite(c, "imm_bone_dragon")
end

-- imm_crimson_phoenix_chick (V2 proud 3/4 vermilion fledgling facing left)
do
  local c = K.new(48, 48)
  K.ellipse(c, 23, 43, 9.0, 1.6, 1)
  -- 3 sweeping fiery tail streamers on BASE (so bird stays razor-clean!)
  K.bezier_ribbon(c, { 28, 30 }, { 40, 34 }, { 44, 21 }, 2.0, 0.7, 29, 26, 24, 22)
  K.bezier_ribbon(c, { 29, 32 }, { 43, 38 }, { 45, 31 }, 1.8, 0.6, 29, 27, 25, 20)
  K.bezier_ribbon(c, { 27, 32 }, { 37, 42 }, { 42, 40 }, 1.5, 0.5, 28, 25, 24, 18)
  -- Far spread feathered wing raised back
  K.fill_poly(c, { { 25, 22 }, { 36, 9 }, { 42, 16 }, { 37, 24 }, { 28, 26 } }, 25)
  K.line(c, 36, 10, 41, 16, 29); K.line(c, 38, 17, 34, 23, 28)
  -- Articulated golden avian legs & talons
  K.line(c, 21, 32, 20, 40, 28); K.line(c, 18, 41, 22, 41, 29)
  K.line(c, 26, 32, 28, 40, 28); K.line(c, 26, 41, 30, 41, 29)
  -- Plump sculpted crimson-gold chest & body
  K.fill_poly(c, { { 15, 24 }, { 23, 20 }, { 31, 25 }, { 30, 32 }, { 22, 34 }, { 16, 30 } }, 25)
  K.fill_poly(c, { { 16, 23 }, { 23, 20 }, { 26, 27 }, { 18, 29 } }, 27)
  K.fill_poly(c, { { 17, 24 }, { 22, 23 }, { 21, 30 }, { 17, 29 } }, 29)
  -- Near flared crimson-and-gold layered wing
  K.fill_poly(c, { { 22, 23 }, { 10, 11 }, { 5, 19 }, { 10, 27 }, { 21, 29 } }, 26)
  K.fill_poly(c, { { 21, 22 }, { 11, 13 }, { 8, 19 }, { 12, 24 }, { 20, 25 } }, 27)
  K.line(c, 10, 12, 6, 19, 29); K.line(c, 6, 19, 10, 26, 29)
  K.line(c, 11, 17, 16, 23, 24); K.line(c, 15, 16, 19, 22, 24)
  -- Curved neck, noble crested head, trailing plumes, golden beak & bright eye
  K.bezier_ribbon(c, { 20, 22 }, { 19, 16 }, { 20, 12 }, 2.6, 2.0, 27, 26, 24, 14)
  K.ellipse(c, 20, 11, 3.8, 3.4, 26); K.ellipse(c, 19, 10, 2.5, 2.2, 27)
  K.bezier_ribbon(c, { 22, 8 }, { 27, 3 }, { 31, 6 }, 1.4, 0.5, 31, 29, 26, 16)
  K.bezier_ribbon(c, { 22, 9 }, { 28, 6 }, { 33, 9 }, 1.2, 0.5, 29, 27, 25, 16)
  K.fill_poly(c, { { 17, 10.5 }, { 10, 12.5 }, { 17, 13 } }, 29); K.line(c, 11, 12.5, 17, 11.5, 31)
  K.rect(c, 18, 10, 2, 2, 1); K.px(c, 18, 10, 31, true)
  K.px(c, 44, 20, 29, true); K.px(c, 45, 30, 31, true)
  K.save_sprite(c, "imm_crimson_phoenix_chick")
end

-- imm_jade_qilin_calf (V2 true 3/4 prancing quadruped Jade Qilin calf facing left)
do
  local c = K.new(48, 48)
  K.ellipse(c, 25, 43, 13.0, 1.8, 1)
  -- Curling golden-tipped qilin tail arching high on right
  K.bezier_ribbon(c, { 35, 26 }, { 44, 22 }, { 41, 14 }, 1.8, 1.0, 29, 28, 17, 20)
  K.ellipse(c, 40.5, 13, 2.2, 2.0, 31); K.px(c, 40, 12.5, 29)
  -- Back-right far leg
  K.fill_poly(c, { { 32, 28 }, { 35, 28 }, { 37, 36 }, { 36, 42 }, { 33, 42 }, { 34, 36 } }, 16)
  K.rect(c, 33, 41, 4, 2, 28)
  -- Front-right prancing leg hovering atop a tiny white cloud puff!
  K.fill_poly(c, { { 18, 28 }, { 21, 29 }, { 14, 34 }, { 11, 33 }, { 14, 30 } }, 18)
  K.rect(c, 10, 33, 3, 2, 29)
  K.ellipse(c, 11, 36.5, 3.8, 1.5, 31); K.ellipse(c, 11, 37.5, 2.5, 1.0, 15)
  -- Arched emerald-jade scaled torso
  K.fill_poly(c, { { 17, 22 }, { 26, 20 }, { 35, 23 }, { 36, 29 }, { 29, 31 }, { 18, 30 } }, 19)
  K.fill_poly(c, { { 18, 22 }, { 26, 20 }, { 34, 23 }, { 31, 26 }, { 20, 26 } }, 21)
  K.scale_arc(c, 24, 25, 2.6, 22, 19, 16)
  K.scale_arc(c, 29, 26, 2.4, 22, 19, 16)
  K.line(c, 20, 30, 32, 30, 16)
  -- Back-left near leg
  K.fill_poly(c, { { 30, 25 }, { 34, 25 }, { 33, 35 }, { 34, 42 }, { 30, 42 }, { 29, 35 } }, 19)
  K.rect_bevel(c, 30, 41, 4, 2, 31, 29, 24)
  -- Front-left near grounded leg
  K.fill_poly(c, { { 19, 28 }, { 23, 28 }, { 22, 42 }, { 19, 42 } }, 20)
  K.line(c, 19, 29, 19, 41, 22); K.rect_bevel(c, 18, 41, 4, 2, 31, 29, 24)
  -- Golden mane ruff behind neck
  K.fill_poly(c, { { 15, 17 }, { 21, 13 }, { 24, 19 }, { 21, 26 }, { 16, 25 } }, 28)
  K.line(c, 19, 14, 22, 18, 29); K.line(c, 21, 20, 23, 23, 29)
  -- Noble 3/4 dragon-deer head, snout, antlers & spirit eye
  K.fill_poly(c, { { 12, 14 }, { 19, 12 }, { 21, 18 }, { 17, 22 }, { 11, 21 } }, 20)
  K.fill_poly(c, { { 13, 14 }, { 18, 13 }, { 18, 19 }, { 12, 19 } }, 22)
  K.fill_poly(c, { { 8, 17 }, { 13, 16 }, { 13, 21 }, { 8, 21 } }, 22)
  K.px(c, 8, 17, 1); K.line(c, 8, 20, 12, 20, 16)
  -- Branching golden antlers
  K.line(c, 16, 12, 13, 5, 29); K.line(c, 14, 8, 10, 7, 31)
  K.line(c, 19, 12, 21, 4, 28); K.line(c, 20, 7, 24, 6, 29)
  K.rect(c, 13, 16, 2, 2, 1); K.px(c, 13, 16, 30, true)
  K.wisp(c, 37, 12, 31, 22)
  K.save_sprite(c, "imm_jade_qilin_calf")
end

-- imm_astral_sentinel (V2 celestial armillary-sphere guardian with front/back ring depth)
do
  local c = K.new(48, 48)
  -- BACK half of tilted brass-and-jade armillary rings (drawn first!)
  for a = 180, 359, 6 do
    local rad = math.rad(a)
    local rx = 24 + math.cos(rad) * 16.5
    local ry = 23 + math.sin(rad) * 6.5
    K.px(c, rx, ry, 28, false)
    local rx2 = 24 + math.cos(rad) * 12.0 - math.sin(rad) * 5.0
    local ry2 = 23 + math.sin(rad) * 12.0 + math.cos(rad) * 5.0
    K.px(c, rx2, ry2, 18, false)
  end
  -- 4 sweeping seraph energy wing-blades (upper & lower pairs)
  K.fill_poly(c, { { 14, 15 }, { 3, 9 }, { 8, 20 }, { 14, 20 } }, 14)
  K.line(c, 4, 10, 13, 16, 30, true)
  K.fill_poly(c, { { 34, 15 }, { 45, 9 }, { 40, 20 }, { 34, 20 } }, 13)
  K.line(c, 44, 10, 35, 16, 30, true)
  K.fill_poly(c, { { 15, 27 }, { 6, 35 }, { 13, 36 }, { 17, 29 } }, 14)
  K.line(c, 7, 34, 14, 29, 30, true)
  K.fill_poly(c, { { 33, 27 }, { 42, 35 }, { 35, 36 }, { 31, 29 } }, 13)
  K.line(c, 41, 34, 34, 29, 30, true)
  -- Faceted floating jade-gold pagoda-monolith core
  K.fill_poly(c, { { 24, 5 }, { 32, 16 }, { 33, 29 }, { 24, 41 }, { 15, 29 }, { 16, 16 } }, 13)
  K.fill_poly(c, { { 24, 5 }, { 24, 41 }, { 15, 29 }, { 16, 16 } }, 15)
  K.fill_poly(c, { { 24, 8 }, { 30, 17 }, { 30, 28 }, { 24, 37 }, { 18, 28 }, { 18, 17 } }, 28)
  K.fill_poly(c, { { 24, 9 }, { 24, 36 }, { 18, 28 }, { 18, 17 } }, 29)
  -- Dark recessed aperture framing luminous cyan-gold star-eye lens
  K.ellipse(c, 24, 22, 4.4, 4.8, 1)
  K.dither_ellipse(c, 24, 22, 3.0, 3.2, 31, 30, 18, true)
  K.star_mote(c, 24, 22, true, 31, 30)
  -- FRONT half of tilted brass armillary ring (drawn OVER monolith for true 3D depth!)
  for a = 0, 180, 5 do
    local rad = math.rad(a)
    local rx = 24 + math.cos(rad) * 16.5
    local ry = 23 + math.sin(rad) * 6.5
    K.px(c, rx, ry, 29, false)
    K.px(c, rx, ry + 1, 24, false)
  end
  K.px(c, 24, 5, 31, true); K.px(c, 24, 42, 30, true)
  K.save_sprite(c, "imm_astral_sentinel")
end

print("PHASE14_DONE: 24 sprites exported.")
